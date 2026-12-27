//! Sends the content of files into Android.

use std::path::Path;
use std::process::{Output, Stdio};

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::{Adb, answer};
use crate::errors::EmulatorError;

/// Whole groups of three bytes, so that base64 puts no end between two pieces.
pub(super) const PIECE: usize = 255 * 1024;
/// On Windows, `adb shell` reads its input as text: it drops bytes that look
/// like the end of a line, and stops at one that looks like the end of a file.
/// So files travel as base64 there.
const AS_TEXT: bool = cfg!(windows);
const DOWNLOADS: &str = "/storage/emulated/0/Download";
const APP_DATA: &str = "/storage/emulated/0/Android/obb";
/// Android allows 255 bytes. A number may be added.
const LONGEST_NAME: usize = 240;

impl Adb {
    /// Runs a command in Android that reads the file. `on_bytes` gets the
    /// size of every piece.
    pub(super) async fn send(
        &self,
        command: &str,
        file: &Path,
        on_bytes: impl Fn(u64),
    ) -> Result<Output, EmulatorError> {
        let reading = || EmulatorError::io(format!("Reading {}", file.display()));
        let mut source = tokio::fs::File::open(file).await.map_err(reading())?;
        let mut child = self
            .command()
            .args(["shell", "-T", &reader(command, AS_TEXT)])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(EmulatorError::io("Starting adb"))?;
        let mut target = child.stdin.take().expect("stdin is piped");

        let mut piece = Vec::with_capacity(PIECE);
        loop {
            piece.clear();
            let mut next = (&mut source).take(PIECE as u64);
            let length = next.read_to_end(&mut piece).await.map_err(reading())?;
            if length == 0 {
                break;
            }
            let sent = if AS_TEXT {
                let text = BASE64_STANDARD.encode(&piece);
                target.write_all(text.as_bytes()).await
            } else {
                target.write_all(&piece).await
            };
            // Android can refuse before it has everything. Its answer says
            // why, which the broken connection does not.
            if let Err(error) = sent {
                tracing::debug!(%error, "Android stopped reading the file");
                break;
            }
            on_bytes(length as u64);
        }
        drop(target);
        child
            .wait_with_output()
            .await
            .map_err(EmulatorError::io("Waiting for adb"))
    }

    /// Puts a file into the phone's Download folder and returns its name
    /// there. Nothing that is there already is replaced.
    pub async fn send_to_downloads(
        &self,
        file: &Path,
        on_bytes: impl Fn(u64),
    ) -> Result<String, EmulatorError> {
        let size = std::fs::metadata(file)
            .map_err(EmulatorError::io(format!("Reading {}", file.display())))?
            .len();
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let list = self
            .shell(&format!("mkdir -p {DOWNLOADS}; ls -A1 {DOWNLOADS}"))
            .await?;
        // Android does not tell upper and lower case apart here.
        let taken: Vec<String> = list.lines().map(str::to_lowercase).collect();
        let name = free_name(&safe_name(&name), &taken);
        let target = quoted(&format!("{DOWNLOADS}/{name}"));
        // With -C, a file that appeared meanwhile is not overwritten either.
        self.write(
            &format!("set -C; cat > {target}"),
            &target,
            file,
            size,
            on_bytes,
        )
        .await?;
        self.scan(&target).await;
        Ok(name)
    }

    /// Otherwise other apps see the file only after a restart. The path must be
    /// quoted.
    pub(super) async fn scan(&self, target: &str) {
        let scan = format!("content call --uri content://media --method scan_file --arg {target}");
        if let Err(error) = self.shell(&scan).await {
            tracing::warn!(%error, "Android was not told about a new file");
        }
    }

    /// Puts a large file of an app where the app looks for it. It belongs to
    /// adb there, so the app may only read it when everybody may. Nobody else
    /// may change it, which includes the app.
    pub async fn send_app_data(
        &self,
        package: &str,
        name: &str,
        file: &Path,
        on_bytes: impl Fn(u64),
    ) -> Result<(), EmulatorError> {
        let size = std::fs::metadata(file)
            .map_err(EmulatorError::io(format!("Reading {}", file.display())))?
            .len();
        let folder = quoted(&format!("{APP_DATA}/{package}"));
        self.shell(&format!("mkdir -p {folder} && chmod 755 {folder}"))
            .await?;
        let target = quoted(&format!("{APP_DATA}/{package}/{name}"));
        let command = format!("cat > {target} && chmod 644 {target}");
        self.write(&command, &target, file, size, on_bytes).await
    }

    /// Leaves no half of a file behind.
    pub(super) async fn write(
        &self,
        command: &str,
        target: &str,
        file: &Path,
        size: u64,
        on_bytes: impl Fn(u64),
    ) -> Result<(), EmulatorError> {
        let output = self.send(command, file, on_bytes).await?;
        let refused = String::from_utf8_lossy(&output.stderr).contains("File exists");
        let written = match answer(output) {
            Ok(_) => self.shell(&format!("stat -c %s {target}")).await,
            Err(error) => Err(error),
        };
        let error = match written {
            Ok(written) if written == size.to_string() => return Ok(()),
            Ok(written) => {
                EmulatorError::Adb(format!("only {written} of {size} bytes have arrived"))
            }
            Err(error) => error,
        };
        if !refused && let Err(error) = self.shell(&format!("rm -f {target}")).await {
            tracing::warn!(%error, "half of a file may be left in Android");
        }
        Err(error)
    }
}

/// The command as Android gets it, with its input as it was.
fn reader(command: &str, as_text: bool) -> String {
    if as_text {
        format!("base64 -d | {{ {command}; }}")
    } else {
        command.to_owned()
    }
}

/// Android's shared storage does not take these signs.
pub(super) fn safe_name(name: &str) -> String {
    let name: String = name
        .chars()
        .map(|letter| {
            if letter.is_control() || "\"*/:<>?\\|\u{fffd}".contains(letter) {
                '_'
            } else {
                letter
            }
        })
        .collect();
    let (stem, ending) = parts(&name);
    let mut stem = stem.to_owned();
    // An ending that long is none.
    while stem.len() + ending.len() > LONGEST_NAME && stem.pop().is_some() {}
    let mut name = stem + ending;
    while name.len() > LONGEST_NAME {
        name.pop();
    }
    name
}

/// `photo.jpg`, then `photo (1).jpg`.
fn free_name(name: &str, taken: &[String]) -> String {
    let (stem, ending) = parts(name);
    std::iter::once(name.to_owned())
        .chain((1..).map(|number| format!("{stem} ({number}){ending}")))
        .find(|name| !taken.contains(&name.to_lowercase()))
        .expect("there is always a next number")
}

fn parts(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(dot) if dot > 0 => name.split_at(dot),
        _ => (name, ""),
    }
}

pub(super) fn quoted(value: &str) -> String {
    format!("'{}'", value.replace('\'', r"'\''"))
}

#[cfg(all(test, unix))]
mod tests {
    use super::super::script;
    use super::*;

    #[test]
    fn a_taken_name_gets_a_number() {
        let taken = ["photo.jpg".into(), "photo (1).jpg".into(), "notes".into()];
        for (name, free) in [
            ("Photo.JPG", "Photo (2).JPG"),
            ("Notes", "Notes (1)"),
            ("new.tar.gz", "new.tar.gz"),
            (".hidden", ".hidden"),
        ] {
            assert_eq!(free_name(name, &taken), free);
        }
    }

    #[test]
    fn names_stay_readable_and_become_safe() {
        assert_eq!(safe_name("Ndalama za June.pdf"), "Ndalama za June.pdf");
        assert_eq!(safe_name("写真 été's.png"), "写真 été's.png");
        assert_eq!(safe_name("a:b?\n.txt"), "a_b__.txt");
        let long = safe_name(&format!("{}.pdf", "é".repeat(200)));
        assert!(
            long.len() <= LONGEST_NAME && long.ends_with("é.pdf"),
            "{long}"
        );
        assert!(safe_name(&"x".repeat(300)).len() <= LONGEST_NAME);
    }

    #[test]
    fn text_becomes_the_file_again() {
        use std::io::Write;
        let content: Vec<u8> = (0..PIECE * 2 + 10).map(|at| at as u8).collect();
        let mut child = std::process::Command::new("sh")
            .args(["-c", &reader("set -C; cat", true)])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut target = child.stdin.take().unwrap();
        let text: String = (content.chunks(PIECE))
            .map(|piece| BASE64_STANDARD.encode(piece))
            .collect();
        let writer = std::thread::spawn(move || target.write_all(text.as_bytes()).unwrap());
        let output = child.wait_with_output().unwrap();
        writer.join().unwrap();
        assert!(output.status.success());
        assert!(output.stdout == content, "the file has changed");
    }

    /// Runs the commands on this computer, with the phone's folder in `folder`.
    fn phone(folder: &Path) -> Adb {
        let root = folder.join("phone");
        script::adb(
            folder,
            &format!(
                r#"for last; do :; done
case "$last" in content*) echo "$last" >> "$0.scans"; exit 0;; esac
case "$last" in stat*) file=$(echo "$last" | sed "s|/storage|{0}/storage|"); eval "wc -c < ${{file#stat -c %s }}" | tr -d ' '; exit;; esac
sh -c "$(echo "$last" | sed "s|/storage|{0}/storage|g")""#,
                root.display()
            ),
        )
    }

    #[tokio::test]
    async fn a_file_arrives_whole_and_replaces_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let adb = phone(folder.path());
        let file = folder.path().join("Zanga's $(touch x) 写.txt");
        std::fs::write(&file, vec![7; PIECE + 10]).unwrap();
        let copied = std::sync::atomic::AtomicU64::new(0);
        let count = |bytes| {
            copied.fetch_add(bytes, std::sync::atomic::Ordering::Relaxed);
        };

        let first = adb.send_to_downloads(&file, count).await.unwrap();
        std::fs::write(&file, "second").unwrap();
        let second = adb.send_to_downloads(&file, |_| {}).await.unwrap();

        assert_eq!(first, "Zanga's $(touch x) 写.txt");
        assert_eq!(second, "Zanga's $(touch x) 写 (1).txt");
        let downloads = folder.path().join(format!("phone{DOWNLOADS}"));
        assert_eq!(
            std::fs::read(downloads.join(&first)).unwrap(),
            vec![7; PIECE + 10]
        );
        assert_eq!(std::fs::read(downloads.join(&second)).unwrap(), b"second");
        assert_eq!(copied.into_inner(), (PIECE + 10) as u64);
        let scans = std::fs::read_to_string(folder.path().join("adb.scans")).unwrap();
        assert_eq!(scans.lines().count(), 2, "{scans}");
    }

    #[tokio::test]
    async fn half_a_file_is_an_error_and_is_removed() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("film.mp4");
        std::fs::write(&file, "12345").unwrap();
        let adb = script::adb(
            folder.path(),
            r#"for last; do :; done
echo "$last" >> "$0.log"
case "$last" in stat*) echo 3;; *cat*) cat > /dev/null;; esac"#,
        );

        let error = adb.send_to_downloads(&file, |_| {}).await.unwrap_err();

        assert!(error.to_string().contains("only 3 of 5 bytes"), "{error}");
        let log = std::fs::read_to_string(folder.path().join("adb.log")).unwrap();
        assert!(
            log.contains(&format!("rm -f '{DOWNLOADS}/film.mp4'")),
            "{log}"
        );
    }
}
