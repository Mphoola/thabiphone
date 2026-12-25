//! Android's side of the shared folder. Every app that may see files sees it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Stdio;

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::mpsc;

use super::transfer::quoted;
use super::{Adb, answer};
use crate::errors::EmulatorError;

const FOLDER: &str = "/storage/emulated/0/ThabiPhone";
/// A copy that is not complete yet. Names with a dot are not shared. Each one
/// gets a number too: Android's index of files refuses a name that it still
/// knows from a copy that was interrupted.
const PART: &str = "/storage/emulated/0/ThabiPhone/.thabiphone-part";
/// The end shows that the list is complete.
const END: &str = "end";
/// Written and closed, moved out or in, created, deleted. Reading a folder is
/// not among them, because the list does that. `inotifyd` of Android 14 skips
/// the first letter, so that one is there twice.
const EVENTS: &str = "wwmynd";
/// `inotifyd` goes on in Android after adb ends. The brackets keep this command
/// from finding itself.
const UNWATCH: &str = "pkill -f '[i]notifyd - /storage/emulated/0/ThabiPhone'";

/// How a file was the last time. Another one means that it has changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Mark {
    pub size: u64,
    /// Seconds in Android, and nanoseconds on the computer.
    pub time: i64,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Listing {
    /// By their paths inside the folder, such as `Photos/a.jpg`.
    pub files: BTreeMap<String, Mark>,
    /// The folder itself is the empty path.
    pub folders: BTreeSet<String>,
}

impl Adb {
    pub async fn shared_files(&self) -> Result<Listing, EmulatorError> {
        let text = self
            .shell(&format!(
                "mkdir -p {FOLDER} && cd {FOLDER} && find . -type d -exec stat -c 'd 0 %n' {{}} + \
                 && find . -type f -exec stat -c '%s %Y %n' {{}} + && echo {END}"
            ))
            .await?;
        listing(&text).ok_or_else(|| EmulatorError::Adb("the list of files is not complete".into()))
    }

    /// Says when something changes in the folders that exist now.
    pub async fn shared_changes(&self) -> Result<mpsc::Receiver<()>, EmulatorError> {
        // Ends before anything is copied, because it deletes what is half done.
        self.shell(&format!(
            "{UNWATCH}; mkdir -p {FOLDER} && rm -f {PART}*; true"
        ))
        .await?;
        let mut child = self
            .command()
            .args([
                "shell",
                "-T",
                &format!(
                    "find {FOLDER} -type d | sed 's/$/:{EVENTS}/' \
                     | tr '\\n' '\\0' | xargs -0 inotifyd -"
                ),
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(EmulatorError::io("Starting adb"))?;
        let output = child.stdout.take().expect("the output is piped");
        let (sender, changes) = mpsc::channel(1);
        let adb = self.clone();
        tokio::spawn(async move {
            // Ends with this task.
            let _child = child;
            let mut lines = BufReader::new(output).lines();
            loop {
                let line = tokio::select! {
                    line = lines.next_line() => line,
                    () = sender.closed() => {
                        // Android may be gone already.
                        let _ = adb.shell(&format!("{UNWATCH}; true")).await;
                        return;
                    }
                };
                let Ok(Some(line)) = line else { return };
                if !is_ours(&line) {
                    // A full channel says already that something has changed.
                    let _ = sender.try_send(());
                }
            }
        });
        Ok(changes)
    }

    /// Writes a file of the folder into `target`.
    pub async fn read_shared(
        &self,
        name: &str,
        target: std::fs::File,
    ) -> Result<(), EmulatorError> {
        let child = self
            .command()
            .args(["exec-out", &format!("cat {}", place(name))])
            .stdin(Stdio::null())
            .stdout(target)
            .stderr(Stdio::piped())
            .spawn()
            .map_err(EmulatorError::io("Starting adb"))?;
        let output = child
            .wait_with_output()
            .await
            .map_err(EmulatorError::io("Waiting for adb"))?;
        answer(output).map(drop)
    }

    /// Puts a file into the folder, in the place of `old` or of nothing. The
    /// file there changes only when the new one is complete and nobody has
    /// changed it meanwhile.
    pub async fn write_shared(
        &self,
        name: &str,
        file: &Path,
        seconds: i64,
        old: Option<Mark>,
    ) -> Result<Mark, EmulatorError> {
        let target = place(name);
        let (folder, _) = target.rsplit_once('/').expect("every file is in a folder");
        let size = std::fs::metadata(file)
            .map_err(EmulatorError::io(format!("Reading {}", file.display())))?
            .len();
        // The quote at the end went with the name.
        self.shell(&format!("mkdir -p {folder}'")).await?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        let part = format!("{PART}-{}", now.as_micros());
        self.write(&format!("cat > {part}"), &part, file, size, |_| ())
            .await?;
        let is_same = match old {
            Some(Mark { size, time }) => {
                format!("[ \"$(stat -c '%s %Y' {target})\" = '{size} {time}' ]")
            }
            None => format!("[ ! -e {target} ]"),
        };
        let done = self
            .shell(&format!(
                "touch -m -d @{seconds} {part}; if {is_same}; then mv -f {part} {target} && \
                 stat -c '%s %Y %n' {target}; else rm -f {part}; fi"
            ))
            .await?;
        self.scan(&target).await;
        file_line(&done)
            .map(|(_, mark)| mark)
            .ok_or_else(|| EmulatorError::Adb(format!("{name} has changed in Android meanwhile")))
    }

    /// Keeps both when the new name is taken.
    pub async fn rename_shared(&self, from: &str, to: &str) -> Result<(), EmulatorError> {
        let to = place(to);
        self.shell(&format!("mv -n {} {to}", place(from))).await?;
        self.scan(&to).await;
        Ok(())
    }

    /// The SHA-1 sum, as text.
    pub async fn shared_sum(&self, name: &str) -> Result<String, EmulatorError> {
        let text = self.shell(&format!("sha1sum < {}", place(name))).await?;
        Ok(text.split_whitespace().next().unwrap_or_default().into())
    }
}

fn place(name: &str) -> String {
    quoted(&format!("{FOLDER}/{name}"))
}

/// Whether a line of `inotifyd` is about a copy of ThabiPhone's own.
fn is_ours(line: &str) -> bool {
    PART.rsplit('/')
        .next()
        .is_some_and(|part| line.contains(part))
}

fn listing(text: &str) -> Option<Listing> {
    let mut all = Listing::default();
    let lines = text.strip_suffix(END)?;
    for line in lines.lines() {
        if let Some(folder) = line.strip_prefix("d 0 .") {
            all.folders.insert(folder.trim_start_matches('/').into());
        } else if let Some((name, mark)) = file_line(line) {
            all.files.insert(name.into(), mark);
        }
    }
    Some(all)
}

fn file_line(line: &str) -> Option<(&str, Mark)> {
    let mut values = line.splitn(3, ' ');
    let mark = Mark {
        size: values.next()?.parse().ok()?,
        time: values.next()?.parse().ok()?,
    };
    let name = values.next()?;
    Some((name.strip_prefix("./").unwrap_or(name), mark))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_without_its_end_is_no_list() {
        let text = "d 0 .\nd 0 ./My photos\n12 1700000000 ./My photos/a b.jpg\n0 5 ./x\nend";
        let all = listing(text).unwrap();
        assert_eq!(all.folders, BTreeSet::from(["".into(), "My photos".into()]));
        let mark = Mark {
            size: 12,
            time: 1_700_000_000,
        };
        assert_eq!(all.files["My photos/a b.jpg"], mark);
        assert_eq!(all.files.len(), 2);
        assert_eq!(listing("d 0 .\n12 17"), None);
    }

    #[test]
    fn own_copies_are_no_news() {
        assert!(is_ours(
            "w\t/storage/emulated/0/ThabiPhone\t.thabiphone-part-17"
        ));
        assert!(!is_ours("w\t/storage/emulated/0/ThabiPhone\tletter.txt"));
    }
}
