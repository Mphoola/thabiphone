//! Finds emulators that outlived a crashed ThabiPhone and shuts them down.

use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio::process::Command;
use tokio::time::{sleep, timeout};

use super::adb;
use super::server::Server;
use crate::image::property;

const SHUTDOWN_LIMIT: Duration = Duration::from_secs(60);
const ANSWER_LIMIT: Duration = Duration::from_secs(5);
const EXIT_POLL: Duration = Duration::from_millis(500);

#[derive(Debug, PartialEq, Eq)]
struct Leftover {
    /// Written by the emulator, and deleted by it when it ends.
    file: PathBuf,
    console_port: u16,
}

pub async fn stop(server: &Server, discovery_folder: &Path, devices_folder: &Path) {
    let adb = server.adb();
    let Ok(devices_folder) = crate::platform::real_path(devices_folder) else {
        return; // No device has ever been started.
    };
    for Leftover { file, console_port } in find(discovery_folder, &devices_folder) {
        // A crashed emulator leaves its file behind, and another emulator may
        // use the port by now. So the emulator itself has to confirm.
        let ours = device_folder(adb, console_port)
            .await
            .is_some_and(|folder| folder.starts_with(&devices_folder));
        if !ours {
            continue;
        }

        tracing::warn!(console_port, "shutting down a device left by a crash");
        server.reach(console_port).await;
        let ended = timeout(SHUTDOWN_LIMIT, async {
            adb::shut_down(adb, console_port).await?;
            while file.exists() {
                sleep(EXIT_POLL).await;
            }
            Ok::<_, crate::errors::EmulatorError>(())
        });
        match ended.await {
            Ok(Ok(())) => tracing::info!(console_port, "leftover device ended"),
            Ok(Err(error)) => tracing::error!(%error, console_port, "leftover device still runs"),
            Err(_) => tracing::error!(console_port, "leftover device did not end in time"),
        }
    }
}

/// Where the emulator on this port keeps its device, or `None` when nothing
/// answers there.
async fn device_folder(adb: &Path, console_port: u16) -> Option<PathBuf> {
    let output = Command::new(adb)
        .args(["-s", &format!("emulator-{console_port}")])
        .args(["emu", "avd", "path"])
        .kill_on_drop(true)
        .output();
    let output = timeout(ANSWER_LIMIT, output).await.ok()?.ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let path = text.lines().next()?.trim();
    (output.status.success() && !path.is_empty()).then(|| path.into())
}

fn find(discovery_folder: &Path, devices_folder: &Path) -> Vec<Leftover> {
    let Ok(entries) = std::fs::read_dir(discovery_folder) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|end| end == "ini"))
        .filter_map(|file| {
            let text = std::fs::read_to_string(&file).ok()?;
            Path::new(property(&text, "avd.dir")?)
                .starts_with(devices_folder)
                .then_some(())?;
            Some(Leftover {
                console_port: property(&text, "port.serial")?.parse().ok()?,
                file,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_only_emulators_in_thabiphones_folder() {
        let folder = tempfile::tempdir().unwrap();
        for (name, avd) in [
            ("pid_1.ini", "/data/devices/one/thabiphone.avd"),
            ("pid_2.ini", "/home/user/.android/avd/Pixel.avd"),
            ("pid_3.ini", "/data/devices-of-someone-else/x.avd"),
        ] {
            std::fs::write(
                folder.path().join(name),
                format!("port.serial=5556\navd.dir={avd}\n"),
            )
            .unwrap();
        }

        assert_eq!(
            find(folder.path(), Path::new("/data/devices")),
            [Leftover {
                file: folder.path().join("pid_1.ini"),
                console_port: 5556
            }]
        );
    }
}
