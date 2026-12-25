//! A folder that the computer and Android share. Each side has its own copy.
//! What is new or changed on one side goes to the other. Nothing is deleted
//! because the other side deleted it, and when both sides changed a file, both
//! versions stay.

use std::collections::{BTreeMap, HashMap};
use std::io::{ErrorKind, Read};
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sha1::{Digest, Sha1};
use tokio::sync::Notify;

use super::AppState;
use crate::adb::Adb;
use crate::adb::shared::{Listing, Mark};
use crate::device::{DeviceId, DeviceStatus};
use crate::errors::EmulatorError;
use crate::platform::watching::Watcher;

/// What both sides had after the last copy, in the folder of the device.
const MEMORY: &str = "shared.json";
/// Android tells every file by itself, and many come together.
const SETTLE: Duration = Duration::from_millis(700);
/// Each round copies everything that differs. More than one is needed when
/// both sides changed a file, or something changes meanwhile.
const ROUNDS: usize = 5;

/// Android's index of files refuses everything in its first seconds.
const AGAIN: Duration = Duration::from_secs(3);
const TRIES: u8 = 5;
/// A file that changed this short ago may still be written, such as a download.
const CALM: Duration = Duration::from_secs(1);

#[derive(Default)]
pub struct Shared {
    changed: Notify,
    copying: AtomicBool,
}

impl Shared {
    pub fn look_again(&self) {
        self.changed.notify_one();
    }

    pub fn is_copying(&self) -> bool {
        self.copying.load(Ordering::Relaxed)
    }
}

type Files = BTreeMap<String, Mark>;
/// The file on the computer and the one in Android.
type Memory = BTreeMap<String, (Mark, Mark)>;

#[derive(Debug, PartialEq, Eq)]
enum Step {
    ToAndroid,
    ToComputer,
    /// Both have it, and nothing tells whether it is the same.
    Compare,
}

/// What has to be done, by file.
fn plan(computer: &Files, android: &Files, memory: &Memory) -> Vec<(String, Step)> {
    let names = computer
        .keys()
        .chain(android.keys().filter(|name| !computer.contains_key(*name)));
    names
        .filter_map(|name| {
            let (here, there) = (computer.get(name), android.get(name));
            let known = memory.get(name);
            let new_here = here.is_some() && here != known.map(|(here, _)| here);
            let new_there = there.is_some() && there != known.map(|(_, there)| there);
            let step = match (new_here, new_there) {
                (false, false) => return None,
                (true, true) => Step::Compare,
                (true, false) => Step::ToAndroid,
                (false, true) => Step::ToComputer,
            };
            Some((name.clone(), step))
        })
        .collect()
}

impl AppState {
    /// Runs as long as ThabiPhone, and rests while the folder is not wanted.
    /// `tell` gets what the person should know.
    pub async fn follow_shared(&self, folder: PathBuf, tell: impl Fn(String)) {
        loop {
            let changed = self.shared.changed.notified();
            let Some(id) = self.shares_with().await else {
                changed.await;
                continue;
            };
            let work = self.share(&id, &folder, &tell);
            tokio::pin!(work);
            loop {
                tokio::select! {
                    // Much changes that has nothing to do with the folder.
                    () = self.shared.changed.notified() => {
                        if self.shares_with().await.as_ref() != Some(&id) {
                            break;
                        }
                    }
                    result = &mut work => {
                        if let Err(error) = result {
                            tracing::warn!(%error, "the shared folder rests");
                            tell(error.to_string());
                        }
                        // The next change of the device or the settings
                        // begins anew.
                        self.shared.changed.notified().await;
                        break;
                    }
                }
            }
            self.shared.copying.store(false, Ordering::Relaxed);
        }
    }

    /// The running device, if the person wants the folder.
    async fn shares_with(&self) -> Option<DeviceId> {
        if !self.settings().ok()?.shared_folder {
            return None;
        }
        let id = self.active_device().await?;
        let status = self.device_status(&id).await.ok()?;
        (status == DeviceStatus::Running).then_some(id)
    }

    async fn share(
        &self,
        id: &DeviceId,
        folder: &Path,
        tell: &impl Fn(String),
    ) -> Result<(), EmulatorError> {
        std::fs::create_dir_all(folder)
            .map_err(EmulatorError::io(format!("Creating {}", folder.display())))?;
        let folder = folder
            .canonicalize()
            .map_err(EmulatorError::io(format!("Opening {}", folder.display())))?;
        let adb = self.engine()?.adb(id).await?;
        if !adb.is_opened().await? {
            // `unlock` begins anew.
            return Ok(());
        }
        let (_watcher, mut here) = Watcher::new(&folder)?;
        let mut copies = Copies {
            adb: &adb,
            folder: &folder,
            place: self.device_folder(id).join(MEMORY),
            refused: HashMap::new(),
            is_growing: false,
            tell,
        };
        loop {
            // Android watches only the folders that it was told about.
            let watched = shown(adb.shared_files().await?).folders;
            let mut there = adb.shared_changes().await?;
            // Nothing says when Android really watches, so there is one more
            // look for what came before that.
            let mut is_new = true;
            loop {
                self.shared.copying.store(true, Ordering::Relaxed);
                let folders = copies.level().await?;
                self.shared.copying.store(false, Ordering::Relaxed);
                if folders != watched {
                    break;
                }
                let is_waiting = copies.refused.values().any(|one| one.tries < TRIES);
                tokio::select! {
                    () = tokio::time::sleep(CALM), if copies.is_growing => {}
                    () = tokio::time::sleep(AGAIN), if is_new || is_waiting => is_new = false,
                    changed = here.recv() => if changed.is_none() { return Ok(()) },
                    changed = there.recv() => if changed.is_none() { return Ok(()) },
                }
                tokio::time::sleep(SETTLE).await;
                let _ = (here.try_recv(), there.try_recv());
            }
        }
    }
}

/// A file that could not be copied, as it was then.
struct Refused {
    marks: (Option<Mark>, Option<Mark>),
    tries: u8,
}

struct Copies<'a, Tell> {
    adb: &'a Adb,
    folder: &'a Path,
    place: PathBuf,
    refused: HashMap<String, Refused>,
    /// Whether a file on the computer was left for later, because it may not
    /// be complete.
    is_growing: bool,
    tell: &'a Tell,
}

impl<Tell: Fn(String)> Copies<'_, Tell> {
    /// Copies until both sides have everything. Returns Android's folders.
    async fn level(&mut self) -> Result<std::collections::BTreeSet<String>, EmulatorError> {
        let mut memory = remembered(&self.place);
        let mut folders = Default::default();
        // One try in each call.
        let mut tried = Vec::new();
        self.is_growing = false;
        for _ in 0..ROUNDS {
            let computer = files_in(self.folder)?;
            let android = shown(self.adb.shared_files().await?);
            folders = android.folders;
            let mut steps = plan(&computer, &android.files, &memory);
            steps.retain(|(name, _)| {
                let now = (
                    computer.get(name).copied(),
                    android.files.get(name).copied(),
                );
                if now.0.is_some_and(|here| is_fresh(here, SystemTime::now())) {
                    self.is_growing = true;
                    return false;
                }
                let refused = self.refused.get(name).filter(|one| one.marks == now);
                !tried.contains(name) && refused.is_none_or(|one| one.tries < TRIES)
            });
            if steps.is_empty() {
                break;
            }
            for (name, step) in steps {
                let begin = std::time::Instant::now();
                tracing::debug!(name, ?step, "a file is on its way");
                let (here, there) = (
                    computer.get(&name).copied(),
                    android.files.get(&name).copied(),
                );
                let taken =
                    |name: &str| computer.contains_key(name) || android.files.contains_key(name);
                match self
                    .copy(&name, step, here, there, taken, &mut memory)
                    .await
                {
                    Ok(()) => {
                        tracing::debug!(
                            name,
                            seconds = begin.elapsed().as_secs_f32(),
                            "it is there"
                        );
                        self.refused.remove(&name);
                    }
                    Err(error) => {
                        let marks = (here, there);
                        let refused = self.refused.get(&name).filter(|one| one.marks == marks);
                        let tries = refused.map_or(1, |one| one.tries + 1);
                        tracing::warn!(%error, name, tries, "a file is not shared");
                        if tries == TRIES {
                            (self.tell)(format!("“{name}” is not in both shared folders: {error}"));
                        }
                        (self.refused).insert(name.clone(), Refused { marks, tries });
                        tried.push(name);
                    }
                }
            }
            memory
                .retain(|name, _| computer.contains_key(name) || android.files.contains_key(name));
            remember(&self.place, &memory)?;
        }
        Ok(folders)
    }

    async fn copy(
        &self,
        name: &str,
        step: Step,
        here: Option<Mark>,
        there: Option<Mark>,
        taken: impl Fn(&str) -> bool,
        memory: &mut Memory,
    ) -> Result<(), EmulatorError> {
        let path = self.folder.join(name);
        match (step, here, there) {
            (Step::ToAndroid, Some(here), there) => {
                let seconds = here.time.div_euclid(1_000_000_000);
                let there = self.adb.write_shared(name, &path, seconds, there).await?;
                // A change during the copy is seen in the next round.
                memory.insert(name.into(), (here, there));
            }
            (Step::ToComputer, here, Some(there)) => {
                let here = self.fetch(name, &path, here, there).await?;
                memory.insert(name.into(), (here, there));
            }
            (Step::Compare, Some(here), Some(there)) => {
                if here.size == there.size && sum(&path).await? == self.adb.shared_sum(name).await?
                {
                    memory.insert(name.into(), (here, there));
                } else {
                    let other = other_name(name, taken);
                    self.adb.rename_shared(name, &other).await?;
                    memory.remove(name);
                }
            }
            // A plan never has these.
            _ => {}
        }
        Ok(())
    }

    /// Replaces only the version that was there when both sides were compared.
    async fn fetch(
        &self,
        name: &str,
        path: &Path,
        old: Option<Mark>,
        there: Mark,
    ) -> Result<Mark, EmulatorError> {
        let failed = || EmulatorError::io(format!("Saving {}", path.display()));
        let parent = safe_parent(self.folder, name)?;
        let part = tempfile::Builder::new()
            .prefix(".thabiphone-part")
            .tempfile_in(parent)
            .map_err(failed())?;
        let file = part.as_file().try_clone().map_err(failed())?;
        self.adb.read_shared(name, file).await?;
        let size = part.as_file().metadata().map_err(failed())?.len();
        if size != there.size {
            return Err(EmulatorError::Adb(
                "it has changed in Android meanwhile".into(),
            ));
        }
        let time = UNIX_EPOCH + Duration::from_secs(there.time.max(0).unsigned_abs());
        part.as_file().set_modified(time).map_err(failed())?;
        // Only the person could read it otherwise, unlike their other files.
        let rights = std::os::unix::fs::PermissionsExt::from_mode(0o644);
        part.as_file().set_permissions(rights).map_err(failed())?;
        let saved = match old {
            Some(old) if mark(path).map_err(failed())? == old => part.persist(path),
            Some(_) => {
                return Err(EmulatorError::Platform(
                    "it has changed on the computer meanwhile".into(),
                ));
            }
            // Never replaces a name that differs only in capital letters.
            None => part.persist_noclobber(path),
        };
        saved.map_err(|error| failed()(error.error))?;
        mark(path).map_err(failed())
    }
}

/// Creates the folder of the file, and never goes through a link, which could
/// lead out of the shared folder.
fn safe_parent(folder: &Path, name: &str) -> Result<PathBuf, EmulatorError> {
    let mut place = folder.to_owned();
    let parent = Path::new(name).parent().unwrap_or(Path::new(""));
    for part in parent.components() {
        let Component::Normal(part) = part else {
            return Err(EmulatorError::Platform("its name leads elsewhere".into()));
        };
        place.push(part);
        match std::fs::create_dir(&place) {
            Err(error) if error.kind() != ErrorKind::AlreadyExists => {
                return Err(EmulatorError::io(format!("Creating {}", place.display()))(
                    error,
                ));
            }
            _ => {}
        }
        if !std::fs::symlink_metadata(&place).is_ok_and(|found| found.is_dir()) {
            return Err(EmulatorError::Platform("a link is in its way".into()));
        }
    }
    Ok(place)
}

/// Hidden files stay where they are, on both sides.
fn is_hidden(name: &str) -> bool {
    name.split('/').any(|part| part.starts_with('.'))
}

fn shown(mut listing: Listing) -> Listing {
    listing.files.retain(|name, _| !is_hidden(name));
    listing
}

/// A time in the future, which a copied file can have, is not fresh.
fn is_fresh(here: Mark, now: SystemTime) -> bool {
    let now = now.duration_since(UNIX_EPOCH).unwrap_or_default();
    let age = i128::try_from(now.as_nanos()).unwrap_or(i128::MAX) - i128::from(here.time);
    (0..CALM.as_nanos().cast_signed()).contains(&age)
}

fn mark(path: &Path) -> std::io::Result<Mark> {
    let found = std::fs::symlink_metadata(path)?;
    Ok(Mark {
        size: found.len(),
        time: found.mtime() * 1_000_000_000 + found.mtime_nsec(),
    })
}

fn files_in(folder: &Path) -> Result<Files, EmulatorError> {
    let mut files = Files::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(next) = folders.pop() {
        let reading = || EmulatorError::io(format!("Reading {}", next.display()));
        for entry in std::fs::read_dir(&next).map_err(reading())? {
            let entry = entry.map_err(reading())?;
            let path = entry.path();
            // A name that is no text cannot be told to Android.
            let Some(name) = path.strip_prefix(folder).ok().and_then(Path::to_str) else {
                continue;
            };
            let kind = entry.file_type().map_err(reading())?;
            if is_hidden(name) {
                continue;
            }
            if kind.is_dir() {
                folders.push(path);
            } else if kind.is_file() {
                match mark(&path) {
                    Ok(mark) => drop(files.insert(name.into(), mark)),
                    // It went away meanwhile.
                    Err(error) if error.kind() == ErrorKind::NotFound => {}
                    Err(error) => return Err(reading()(error)),
                }
            }
        }
    }
    Ok(files)
}

/// `notes.txt` becomes `notes (Android).txt`, or gets a number if that is taken.
fn other_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let start = name.rfind('/').map_or(0, |slash| slash + 1);
    let dot = match name[start..].rfind('.') {
        Some(dot) if dot > 0 => start + dot,
        _ => name.len(),
    };
    let (stem, ending) = name.split_at(dot);
    std::iter::once(format!("{stem} (Android){ending}"))
        .chain((2..).map(|number| format!("{stem} (Android {number}){ending}")))
        .find(|name| !taken(name))
        .expect("there is always a next number")
}

async fn sum(path: &Path) -> Result<String, EmulatorError> {
    let path = path.to_owned();
    let work = move || {
        let mut file = std::fs::File::open(path)?;
        let mut sum = Sha1::new();
        let mut piece = vec![0; 256 * 1024];
        loop {
            match file.read(&mut piece)? {
                0 => break,
                length => sum.update(&piece[..length]),
            }
        }
        Ok(sum
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect())
    };
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| EmulatorError::Platform(error.to_string()))?
        .map_err(EmulatorError::io("Comparing a file"))
}

/// Without a readable memory, equal files are found by comparing them.
fn remembered(place: &Path) -> Memory {
    (std::fs::read(place).ok())
        .and_then(|text| serde_json::from_slice(&text).ok())
        .unwrap_or_default()
}

fn remember(place: &Path, memory: &Memory) -> Result<(), EmulatorError> {
    let saving = || EmulatorError::io(format!("Saving {}", place.display()));
    let text = serde_json::to_vec(memory).map_err(|error| saving()(error.into()))?;
    let part = place.with_extension("part");
    std::fs::write(&part, text).map_err(saving())?;
    std::fs::rename(&part, place).map_err(saving())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(size: u64, time: i64) -> Mark {
        Mark { size, time }
    }

    #[test]
    fn a_file_that_may_still_grow_waits() {
        let now = UNIX_EPOCH + Duration::from_secs(1000);
        assert!(is_fresh(at(1, 999_500_000_000), now));
        assert!(!is_fresh(at(1, 999_000_000_000), now));
        assert!(
            !is_fresh(at(1, 2_000_000_000_000), now),
            "it is in the future"
        );
    }

    #[test]
    fn a_plan_copies_news_and_never_deletes() {
        let known = (at(1, 1), at(1, 1));
        let memory: Memory = [
            "same",
            "edited here",
            "edited there",
            "both",
            "gone here",
            "gone there",
        ]
        .map(|name| (name.into(), known))
        .into();
        let computer: Files = [
            ("same", at(1, 1)),
            ("edited here", at(2, 2)),
            ("edited there", at(1, 1)),
            ("both", at(2, 2)),
            ("gone there", at(1, 1)),
            ("new here", at(1, 1)),
        ]
        .map(|(name, mark)| (name.into(), mark))
        .into();
        let android: Files = [
            ("same", at(1, 1)),
            ("edited here", at(1, 1)),
            ("edited there", at(3, 3)),
            ("both", at(3, 3)),
            ("gone here", at(1, 1)),
            ("new there", at(1, 1)),
        ]
        .map(|(name, mark)| (name.into(), mark))
        .into();
        let steps: BTreeMap<_, _> = plan(&computer, &android, &memory).into_iter().collect();
        let expected = [
            ("edited here", Step::ToAndroid),
            ("edited there", Step::ToComputer),
            ("both", Step::Compare),
            ("new here", Step::ToAndroid),
            ("new there", Step::ToComputer),
        ];
        assert_eq!(
            steps,
            expected.map(|(name, step)| (name.into(), step)).into()
        );
        // A file that changed after the other side deleted it is news again.
        let edited = [("gone there".into(), at(9, 9))].into();
        let steps = plan(&edited, &Files::new(), &memory);
        assert_eq!(steps, [("gone there".into(), Step::ToAndroid)]);
    }

    #[test]
    fn the_second_version_gets_a_name_of_its_own() {
        let none = |_: &str| false;
        assert_eq!(other_name("a/notes.txt", none), "a/notes (Android).txt");
        assert_eq!(
            other_name("my.files/notes", none),
            "my.files/notes (Android)"
        );
        let first = |name: &str| name == "notes (Android).txt";
        assert_eq!(other_name("notes.txt", first), "notes (Android 2).txt");
    }

    #[test]
    fn links_and_hidden_files_are_not_shared() {
        let folder = tempfile::tempdir().unwrap();
        let place = folder.path().join("shared");
        std::fs::create_dir_all(place.join("photos")).unwrap();
        for name in ["a.txt", ".DS_Store", "photos/b.jpg", "../secret"] {
            std::fs::write(place.join(name), "x").unwrap();
        }
        std::os::unix::fs::symlink(folder.path().join("secret"), place.join("link")).unwrap();
        std::os::unix::fs::symlink(folder.path(), place.join("out")).unwrap();
        let names: Vec<_> = files_in(&place).unwrap().into_keys().collect();
        assert_eq!(names, ["a.txt", "photos/b.jpg"]);

        assert!(safe_parent(&place, "new/deep/c.txt").unwrap().is_dir());
        assert!(safe_parent(&place, "out/c.txt").is_err());
        assert!(safe_parent(&place, "../c.txt").is_err());
    }
}
