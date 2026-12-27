//! Talks to a running Android through adb, the Android Debug Bridge. It works
//! the same for every engine that offers adb.

mod busy;
pub mod closing;
pub mod desktop;
mod keyboard;
pub mod lock;
pub mod network;
pub mod notes;
pub mod packages;
mod sessions;
pub mod shared;
pub mod tools;
mod transfer;
pub mod turning;
pub mod vitals;
pub mod wallpaper;
pub mod windows;

use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::Duration;

use tokio::process::Command;

use crate::errors::EmulatorError;
use crate::resources::AndroidMemory;

/// A paused or frozen Android would otherwise never answer.
const LIMIT: Duration = Duration::from_secs(30);
/// Seconds that Android's clock may be wrong. Android corrects less by itself.
const CLOCK_ERROR: u32 = 5;
const DARKEN: &str = "cmd lock_settings get-disabled; input keyevent KEYCODE_SLEEP; sleep 0.6";

/// One device, by the exact name that adb has for it. No command can reach
/// another emulator or a connected phone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adb {
    program: PathBuf,
    serial: String,
}

impl Adb {
    pub fn new(program: PathBuf, serial: String) -> Self {
        Self { program, serial }
    }

    pub fn program(&self) -> &Path {
        &self.program
    }

    pub fn serial(&self) -> &str {
        &self.serial
    }

    /// Android 17 answers only some seconds after it says that it has booted.
    pub async fn wait_until_ready(&self) -> Result<(), EmulatorError> {
        answer(finish(self.command().arg("wait-for-device")).await?).map(drop)
    }

    pub async fn version(&self) -> Result<String, EmulatorError> {
        let output = finish(Command::new(&self.program).arg("version")).await?;
        let text = answer(output)?;
        // The second line has the version of the installed tools.
        let version = text.lines().find_map(|line| line.strip_prefix("Version "));
        Ok(version.or(text.lines().next()).unwrap_or_default().into())
    }

    pub async fn memory(&self) -> Result<AndroidMemory, EmulatorError> {
        let text = self.shell("cat /proc/meminfo").await?;
        AndroidMemory::parse(&text)
            .ok_or_else(|| EmulatorError::Adb("Android's memory report is not readable".into()))
    }

    /// Writes everything that Android still holds in memory to its disks.
    pub async fn sync(&self) -> Result<(), EmulatorError> {
        self.shell("sync").await?;
        Ok(())
    }

    /// Turns the screen off, so that apps give their pictures back, and waits
    /// until they have. A phone with a code asks for it afterwards. Tells
    /// whether it has one.
    pub async fn darken(&self) -> Result<bool, EmulatorError> {
        Ok(self.shell(DARKEN).await?.trim() != "true")
    }

    pub async fn light_up(&self) -> Result<(), EmulatorError> {
        self.shell("input keyevent KEYCODE_WAKEUP").await.map(drop)
    }

    /// Gives Android the time of this computer when its own stood still. Android
    /// asks the network for it, but not at once. A person who has turned the
    /// automatic time off keeps theirs.
    pub async fn set_clock(&self) -> Result<(), EmulatorError> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        self.shell(&clock_command(now)).await.map(drop)
    }

    /// Whether an app plays sound now, also while it is muted.
    pub async fn is_playing(&self) -> Result<bool, EmulatorError> {
        let players = self.shell("dumpsys audio").await?;
        Ok(players.lines().any(|line| {
            line.contains("AudioPlaybackConfiguration") && line.contains(" state:started ")
        }))
    }

    /// Mutes apps and videos, or turns their sound on again. The emulator's
    /// keyboard has no such key, so this one goes around it.
    pub async fn toggle_sound(&self) -> Result<(), EmulatorError> {
        self.shell("input keyevent KEYCODE_VOLUME_MUTE").await?;
        Ok(())
    }

    /// Runs a command in Android and returns what it wrote. Values inside it
    /// must be checked or quoted by the caller.
    async fn shell(&self, command: &str) -> Result<String, EmulatorError> {
        answer(finish(self.command().args(["shell", command])).await?)
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command.args(["-s", &self.serial]).kill_on_drop(true);
        command
    }
}

fn clock_command(now: Duration) -> String {
    let (seconds, milliseconds) = (now.as_secs(), now.as_millis());
    format!(
        "off=$(( {seconds} - $(date +%s) )); \
         if [ ${{off#-}} -gt {CLOCK_ERROR} ] && [ \"$(settings get global auto_time)\" = 1 ]; \
         then cmd alarm set-time {milliseconds}; fi"
    )
}

async fn finish(command: &mut Command) -> Result<Output, EmulatorError> {
    tokio::time::timeout(LIMIT, command.output())
        .await
        .map_err(|_| EmulatorError::Adb("Android did not answer in time".into()))?
        .map_err(EmulatorError::io("Starting adb"))
}

fn answer(output: Output) -> Result<String, EmulatorError> {
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if output.status.success() {
        return Ok(text);
    }
    let problem = String::from_utf8_lossy(&output.stderr);
    let problem = match problem.trim() {
        "" => text,
        problem => problem.to_owned(),
    };
    Err(EmulatorError::Adb(problem))
}

/// Stands in for adb, so that its answers can be checked without Android.
#[cfg(all(test, unix))]
pub mod script {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// `body` is a shell script. `$3` and later are the arguments after `-s`
    /// and the serial.
    pub fn adb(folder: &Path, body: &str) -> Adb {
        let path = folder.join("adb");
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        Adb::new(path, "emulator-5554".into())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[tokio::test]
    async fn every_command_names_its_device_and_reports_problems() {
        let folder = tempfile::tempdir().unwrap();

        let adb = script::adb(folder.path(), "echo \"$@\"");
        assert_eq!(adb.shell("id").await.unwrap(), "-s emulator-5554 shell id");

        let adb = script::adb(folder.path(), "echo 'device offline' >&2; exit 1");
        let error = adb.shell("id").await.unwrap_err();
        assert_eq!(error.code(), "adb");
        assert!(error.to_string().contains("device offline"), "{error}");
    }

    #[test]
    fn only_a_wrong_clock_is_set_and_only_when_android_keeps_the_time() {
        let said = |seconds, automatic| {
            let android = format!(
                "date() {{ echo {seconds}; }}; settings() {{ echo {automatic}; }}; \
                 cmd() {{ echo \"$@\"; }}; "
            );
            let command = clock_command(Duration::from_millis(1_000_500));
            let output = std::process::Command::new("sh")
                .args(["-c", &(android + &command)])
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            String::from_utf8(output.stdout).unwrap()
        };
        assert_eq!(said(935, 1), "alarm set-time 1000500\n");
        assert_eq!(said(1065, 1), "alarm set-time 1000500\n");
        assert_eq!(said(996, 1), "");
        assert_eq!(said(935, 0), "");
    }
}
