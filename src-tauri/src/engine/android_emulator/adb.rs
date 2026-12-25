//! Asks Android to shut down, through the SDK's own adb.
//!
//! Two shorter ways lose data that was written just before. The emulator's
//! gRPC `SHUTDOWN` closes the emulator without telling Android, and
//! `reboot -p` skips Android's own services, which save a little later.

use std::path::Path;

use tokio::process::Command;

use crate::errors::EmulatorError;

/// What adb exits with when the connection ends before the command does.
const CONNECTION_ENDED: i32 = 255;

pub fn check(adb: &Path) -> Result<(), EmulatorError> {
    if adb.is_file() {
        Ok(())
    } else {
        Err(EmulatorError::Engine(format!(
            "Android cannot be shut down cleanly because adb is missing. Install the Android SDK Platform-Tools. Expected: {}",
            adb.display()
        )))
    }
}

/// Returns once Android is going down; the emulator then ends by itself.
/// Waits for a device that cannot be reached yet, so the caller sets the time
/// limit.
pub async fn shut_down(adb: &Path, console_port: u16) -> Result<(), EmulatorError> {
    let output = Command::new(adb)
        // The exact serial, so that no other emulator or phone is reached.
        .args(["-s", &format!("emulator-{console_port}")])
        .args(["wait-for-device", "shell", "svc", "power", "shutdown"])
        .kill_on_drop(true)
        .output()
        .await
        .map_err(EmulatorError::io("Starting adb"))?;
    let reason = String::from_utf8_lossy(&output.stderr);
    let reason = reason.trim();

    // On success the command never returns: Android takes the connection down
    // with it, and adb has nothing to complain about.
    let went_down = output.status.code() == Some(CONNECTION_ENDED) && reason.is_empty();
    if went_down || output.status.success() {
        Ok(())
    } else {
        Err(EmulatorError::Engine(format!(
            "Android did not accept the request to shut down ({}) {reason}",
            output.status,
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_adb_is_a_readable_error() {
        let folder = tempfile::tempdir().unwrap();

        let error = check(&folder.path().join("adb")).unwrap_err();

        assert_eq!(error.code(), "engine");
        assert!(error.to_string().contains("adb is missing"), "{error}");
    }

    /// Stands in for adb: records its arguments, then ends as told.
    #[cfg(unix)]
    fn script(folder: &Path, ending: &str) -> std::path::PathBuf {
        use std::os::unix::fs::PermissionsExt;

        let path = folder.join("adb");
        std::fs::write(
            &path,
            format!("#!/bin/sh\necho \"$@\" > \"$0.args\"\n{ending}\n"),
        )
        .unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_dropped_connection_means_android_goes_down() {
        let folder = tempfile::tempdir().unwrap();
        let adb = script(folder.path(), "exit 255");

        shut_down(&adb, 5580).await.unwrap();

        assert_eq!(
            std::fs::read_to_string(folder.path().join("adb.args"))
                .unwrap()
                .trim(),
            "-s emulator-5580 wait-for-device shell svc power shutdown"
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_refused_request_gives_the_reason() {
        for ending in [
            "echo 'device unauthorized' >&2; exit 1",
            "echo 'device unauthorized' >&2; exit 255",
        ] {
            let folder = tempfile::tempdir().unwrap();
            let adb = script(folder.path(), ending);

            let error = shut_down(&adb, 5580).await.unwrap_err();

            assert_eq!(error.code(), "engine");
            assert!(error.to_string().contains("device unauthorized"), "{error}");
        }
    }

    /// Android kills the command while its services are not there yet.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_killed_command_is_not_a_shutdown() {
        let folder = tempfile::tempdir().unwrap();
        let adb = script(folder.path(), "exit 137");

        assert!(shut_down(&adb, 5580).await.is_err());
    }
}
