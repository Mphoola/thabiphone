//! Remembers whether a device has a saved state that fits it.
//!
//! The emulator writes the state itself. A state goes with the disks of the
//! same moment, so it is used once: Android writes to its disks right after it
//! continues, and going back again would lose that.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio::process::Command;
use tokio::time::timeout;

use super::avd;
use super::process::features;
use super::sdk::Sdk;
use crate::engine::LaunchConfig;
use crate::errors::EmulatorError;
use crate::image::Description;

/// The emulator's name for the state.
pub const NAME: &str = "thabiphone";
/// Written after the state is complete, so half a state is never used.
pub const MARKER: &str = "saved-state";
/// It writes as much as Android uses of its memory.
const SAVE_LIMIT: Duration = Duration::from_secs(60);
pub const ADB_LIMIT: Duration = Duration::from_secs(10);
/// A slow computer can need longer than anybody should wait for the screen.
pub const LATE_ADB_LIMIT: Duration = Duration::from_secs(120);

pub fn exists(device_folder: &Path) -> bool {
    device_folder.join(MARKER).is_file()
}

/// Everything that must be the same for Android to continue.
pub fn conditions(sdk: &Sdk, config: &LaunchConfig) -> Result<String, EmulatorError> {
    let image = Description::read(&config.system_image)?;
    Ok(format!(
        "emulator={}\nemulator.build={}\nfeatures={}\nimage.revision={}\n{}",
        sdk.emulator_version()?,
        sdk.emulator_build()?,
        features(config.vulkan),
        image.revision,
        avd::definition(sdk, config)?,
    ))
}

/// Saves Android while it runs. The emulator answers with `OK` once everything
/// is on the disk.
pub async fn save(adb: &Path, console_port: u16) -> Result<(), EmulatorError> {
    let answer = console(adb, console_port, &["avd", "snapshot", "save", NAME]);
    let answer = timeout(SAVE_LIMIT, answer).await.map_err(|_| {
        let limit = SAVE_LIMIT.as_secs();
        EmulatorError::Engine(format!("Android was not saved within {limit} seconds"))
    })??;
    if answer.lines().any(|line| line.trim() == "OK") {
        return Ok(());
    }
    Err(EmulatorError::Engine(format!(
        "Android was not saved: {}",
        answer.trim()
    )))
}

/// Makes the emulator let go of the state it continued from. Otherwise it saves
/// by changing that state's file in ever smaller pieces, which takes about two
/// seconds longer each time. Without such a state there is nothing to do.
pub async fn forget(adb: &Path, console_port: u16) {
    let answer = console(adb, console_port, &["avd", "snapshot", "delete", NAME]);
    match timeout(ADB_LIMIT, answer).await {
        Ok(Ok(answer)) => tracing::debug!(answer = answer.trim(), "used state forgotten"),
        // Saving still works, only slower.
        problem => tracing::warn!(?problem, "used state not forgotten"),
    }
}

/// Ends the emulator and leaves Android no time to write anything more.
pub async fn end(adb: &Path, console_port: u16) -> Result<(), EmulatorError> {
    console(adb, console_port, &["kill"]).await.map(drop)
}

/// Returns once adb reaches Android again. The screen works without adb, so a
/// failure is only noted.
pub async fn wait_for_adb(adb: &Path, console_port: u16, limit: Duration) -> bool {
    let answer = Command::new(adb)
        .args(["-s", &format!("emulator-{console_port}"), "wait-for-device"])
        .kill_on_drop(true)
        .output();
    match timeout(limit, answer).await {
        Ok(Ok(output)) if output.status.success() => true,
        result => {
            tracing::warn!(?result, "adb does not reach the continued Android yet");
            false
        }
    }
}

async fn console(adb: &Path, console_port: u16, command: &[&str]) -> Result<String, EmulatorError> {
    let output = Command::new(adb)
        .args(["-s", &format!("emulator-{console_port}"), "emu"])
        .args(command)
        .kill_on_drop(true)
        .output()
        .await
        .map_err(EmulatorError::io("Starting adb"))?;
    let text = [output.stdout, output.stderr].concat();
    Ok(String::from_utf8_lossy(&text).into_owned())
}

pub fn keep(device_folder: &Path, conditions: &str) -> Result<(), EmulatorError> {
    let marker = device_folder.join(MARKER);
    let text = format!("{conditions}{}", files(device_folder)?);
    std::fs::write(&marker, text)
        .map_err(EmulatorError::io(format!("Writing {}", marker.display())))
}

/// Whether Android can continue. The state counts as used from now on, so a
/// state that cannot be loaded is not tried twice.
pub fn take(device_folder: &Path, conditions: &str) -> Result<bool, EmulatorError> {
    let marker = device_folder.join(MARKER);
    let saved = match std::fs::read_to_string(&marker) {
        Ok(saved) => saved,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        // A damaged file fits nothing.
        Err(error) => {
            tracing::warn!(%error, "saved state not readable");
            String::new()
        }
    };
    std::fs::remove_file(&marker)
        .map_err(EmulatorError::io(format!("Deleting {}", marker.display())))?;
    // The emulator crashes when it loads an incomplete state.
    let fits = files(device_folder).is_ok_and(|files| saved == format!("{conditions}{files}"));
    if !fits {
        tracing::warn!("the saved state does not fit any more, so Android boots");
    }
    Ok(fits)
}

/// Frees the space of a state, which can be as large as Android's memory.
pub fn discard(device_folder: &Path) {
    // First, so that an interruption leaves no state that seems complete.
    let marker = device_folder.join(MARKER);
    if let Err(error) = std::fs::remove_file(&marker)
        && error.kind() != ErrorKind::NotFound
    {
        tracing::warn!(%error, marker = %marker.display(), "state not deleted");
        return;
    }
    let folder = folder(device_folder);
    match std::fs::remove_dir_all(&folder) {
        Ok(()) => tracing::info!("used state deleted"),
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => tracing::warn!(%error, folder = %folder.display(), "state not deleted"),
    }
}

/// The files of the state with their sizes.
fn files(device_folder: &Path) -> Result<String, EmulatorError> {
    let folder = folder(device_folder);
    let reading = || EmulatorError::io(format!("Reading {}", folder.display()));
    let mut files = Vec::new();
    for entry in std::fs::read_dir(&folder).map_err(reading())? {
        let entry = entry.map_err(reading())?;
        let size = entry.metadata().map_err(reading())?.len();
        files.push(format!("{}={size}\n", entry.file_name().display()));
    }
    files.sort();
    Ok(files.concat())
}

fn folder(device_folder: &Path) -> PathBuf {
    device_folder.join(avd::FOLDER).join("snapshots").join(NAME)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_state_is_used_once_and_only_when_it_fits() {
        let device = tempfile::tempdir().unwrap();
        let device = device.path();
        let memory = folder(device).join("ram.bin");
        std::fs::create_dir_all(folder(device)).unwrap();
        std::fs::write(&memory, "memory").unwrap();
        assert!(!take(device, "2 GB").unwrap());

        keep(device, "2 GB").unwrap();
        assert!(exists(device));
        assert!(take(device, "2 GB").unwrap());
        assert!(!exists(device));
        assert!(!take(device, "2 GB").unwrap());

        keep(device, "2 GB").unwrap();
        assert!(!take(device, "3 GB").unwrap());
        assert!(!take(device, "2 GB").unwrap());

        // A part of the state is lost.
        keep(device, "2 GB").unwrap();
        std::fs::write(&memory, "mem").unwrap();
        assert!(!take(device, "2 GB").unwrap());
        keep(device, "2 GB").unwrap();
        discard(device);
        assert!(!take(device, "2 GB").unwrap());

        std::fs::write(device.join(MARKER), [0xff, 0xfe]).unwrap();
        assert!(!take(device, "2 GB").unwrap());
    }

    #[test]
    fn only_the_state_is_deleted() {
        let device = tempfile::tempdir().unwrap();
        let state = folder(device.path());
        std::fs::create_dir_all(&state).unwrap();
        std::fs::write(state.join("ram.bin"), "memory").unwrap();
        let disk = device.path().join("thabiphone.avd/userdata-qemu.img");
        std::fs::write(&disk, "disk").unwrap();

        discard(device.path());
        discard(device.path());

        assert!(!state.exists());
        assert!(disk.exists());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn saving_goes_on_when_the_used_state_cannot_be_forgotten() {
        forget(Path::new("/no/adb"), 5580).await;
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn only_ok_means_saved() {
        use std::os::unix::fs::PermissionsExt;

        let folder = tempfile::tempdir().unwrap();
        let adb = folder.path().join("adb");
        for (answer, saved) in [("OK", true), ("KO: disk is full", false), ("", false)] {
            let script = format!("#!/bin/sh\necho \"$@\" > \"$0.args\"\necho '{answer}'\n");
            std::fs::write(&adb, script).unwrap();
            std::fs::set_permissions(&adb, std::fs::Permissions::from_mode(0o755)).unwrap();

            let result = save(&adb, 5580).await;

            assert_eq!(result.is_ok(), saved, "{answer}");
            if let Err(error) = result {
                assert!(error.to_string().contains(answer), "{error}");
            }
        }
        assert_eq!(
            std::fs::read_to_string(folder.path().join("adb.args"))
                .unwrap()
                .trim(),
            "-s emulator-5580 emu avd snapshot save thabiphone"
        );
    }
}
