//! The single error type of the Rust core.
//!
//! Every error reaches the interface as `{ "code": ..., "message": ... }`. The
//! code is stable and safe to branch on. The message is written for people.

use serde::ser::{Serialize, SerializeStruct, Serializer};

use crate::device::DeviceStatus;
use crate::platform::virtualization::Obstacle;

#[derive(Debug, thiserror::Error)]
pub enum EmulatorError {
    #[error("The settings database reported an error: {0}")]
    Storage(#[from] rusqlite::Error),

    #[error("The settings database could not be opened: {0}")]
    StorageUnavailable(String),

    #[error(
        "The settings database is version {found}, but this ThabiPhone supports up to version {supported}. Install a newer ThabiPhone."
    )]
    StorageTooNew { found: u32, supported: u32 },

    #[error("\"{value}\" is not a valid value for the setting \"{key}\"")]
    InvalidSetting { key: &'static str, value: String },

    #[error("This computer's information could not be read: {0}")]
    Platform(String),

    #[error("The Android engine reported an error: {0}")]
    Engine(String),

    #[error("Android needs hardware acceleration, which is not available: {0}")]
    AccelerationUnavailable(String),

    #[error("{}", .0.text())]
    Virtualization(Obstacle),

    /// Windows' own reason.
    #[error("Windows could not do it: {0}")]
    Windows(std::io::Error),

    #[error("Another Android device is already running. Stop it first.")]
    EngineBusy,

    #[error("This Android device is not running")]
    DeviceNotRunning,

    #[error("The part of ThabiPhone that runs Android is missing. Install ThabiPhone again.")]
    EngineNotFound,

    #[error(
        "A part of ThabiPhone is missing: adb, which it needs to run Android. Install ThabiPhone again."
    )]
    AdbMissing,

    #[error("There is no Android on this computer yet that ThabiPhone can use.")]
    NoAndroid,

    /// Holds a whole sentence.
    #[error("{0}")]
    DeviceRefused(String),

    #[error("ThabiPhone is already open. Use the window that opened first.")]
    AlreadyOpen,

    #[error("The computer's clipboard cannot be used: {0}")]
    Clipboard(String),

    #[error("The screen is off, so there is nothing to save")]
    ScreenOff,
    #[error("This cannot be the code of this phone")]
    NotACode,
    #[error("The screen could not be recorded: {0}")]
    Recording(String),

    /// Holds a whole sentence.
    #[error("{0}")]
    Notifications(&'static str),

    #[error("The window could not be changed: {0}")]
    Window(String),

    #[error("Android could not be reached through adb: {0}")]
    Adb(String),

    #[error("This file cannot be installed: {0}")]
    InvalidApk(String),

    #[error("Choose an app file first")]
    NoApkChosen,

    #[error("Drop one app at a time, and other files separately")]
    SeveralFiles,

    #[error("A folder cannot be copied. Drop the files that are in it.")]
    FolderDropped,

    #[error("Drop the files again")]
    NoFilesDropped,

    #[error("Something else is being installed or copied. Wait until it has finished.")]
    InstallBusy,

    #[error(
        "The app is installed, but it may not work: its large data files could not be copied. {0}"
    )]
    AppDataNotCopied(String),

    #[error("The app was not installed. {reason} Android's code for this is {code}.")]
    AppNotInstalled { reason: String, code: String },

    #[error("The app was not removed: {0}")]
    AppNotRemoved(String),

    #[error("This app is not installed")]
    AppNotFound,

    #[error("This app has nothing to open. It works in the background or with other apps.")]
    AppCannotOpen,

    #[error("A port is a number from 1 to 65535")]
    InvalidPort,

    #[error("ThabiPhone is closing")]
    Quitting,

    #[error("This device no longer exists")]
    DeviceNotFound,

    #[error("Stop this device first")]
    DeviceRunning,

    #[error("The device cannot be saved: {0}")]
    InvalidDevice(String),

    #[error("This image is used by: {0}. Delete these devices first.")]
    ImageInUse(String),

    #[error("The Android image cannot be used: {0}")]
    InvalidImage(String),

    #[error("This Android image is not available")]
    ImageNotFound,

    #[error("This image belongs to the Android SDK. Remove it in Android Studio.")]
    ImageNotOurs,

    #[error("The downloaded file does not match Google's checksum, so it was deleted. Try again.")]
    ImageDamaged,

    #[error("Another image is being downloaded or removed. Wait until it has finished.")]
    ImagesBusy,

    #[error("Accept the image's licence before downloading it")]
    LicenseNotAccepted,

    #[error("The download stopped: {0}. Try again to continue where it stopped.")]
    Download(String),

    #[error("The download was cancelled")]
    DownloadCancelled,

    #[error(
        "Not enough free disk space: {} MB needed, {} MB free",
        needed.div_ceil(1_000_000),
        free / 1_000_000
    )]
    NotEnoughSpace { needed: u64, free: u64 },

    #[error("{context}: {source}")]
    Io {
        context: String,
        source: std::io::Error,
    },

    #[error("The device cannot go from {from} to {to}")]
    InvalidTransition {
        from: DeviceStatus,
        to: DeviceStatus,
    },
}

impl EmulatorError {
    /// Adds what was being attempted to an input or output error.
    pub fn io(context: impl Into<String>) -> impl FnOnce(std::io::Error) -> Self {
        let context = context.into();
        move |source| Self::Io { context, source }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::Storage(_) => "storage",
            Self::StorageUnavailable(_) => "storage_unavailable",
            Self::StorageTooNew { .. } => "storage_too_new",
            Self::InvalidSetting { .. } => "invalid_setting",
            Self::Platform(_) => "platform",
            Self::Engine(_) => "engine",
            Self::AccelerationUnavailable(_) => "acceleration_unavailable",
            Self::Virtualization(obstacle) => obstacle.code(),
            Self::Windows(_) => "windows",
            Self::EngineBusy => "engine_busy",
            Self::DeviceNotRunning => "device_not_running",
            Self::EngineNotFound => "engine_not_found",
            Self::AdbMissing => "adb_missing",
            Self::NoAndroid => "no_android",
            Self::DeviceRefused(_) => "device_refused",
            Self::AlreadyOpen => "already_open",
            Self::Clipboard(_) => "clipboard",
            Self::ScreenOff => "screen_off",
            Self::NotACode => "not_a_code",
            Self::Recording(_) => "recording",
            Self::Notifications(_) => "notifications",
            Self::Window(_) => "window",
            Self::Adb(_) => "adb",
            Self::InvalidApk(_) => "invalid_apk",
            Self::NoApkChosen => "no_apk_chosen",
            Self::SeveralFiles => "several_files",
            Self::FolderDropped => "folder_dropped",
            Self::NoFilesDropped => "no_files_dropped",
            Self::AppDataNotCopied(_) => "app_data_not_copied",
            Self::InstallBusy => "install_busy",
            Self::AppNotInstalled { .. } => "app_not_installed",
            Self::AppNotRemoved(_) => "app_not_removed",
            Self::AppNotFound => "app_not_found",
            Self::AppCannotOpen => "app_cannot_open",
            Self::InvalidPort => "invalid_port",
            Self::Quitting => "quitting",
            Self::DeviceNotFound => "device_not_found",
            Self::DeviceRunning => "device_running",
            Self::InvalidDevice(_) => "invalid_device",
            Self::ImageInUse(_) => "image_in_use",
            Self::InvalidImage(_) => "invalid_image",
            Self::ImageNotFound => "image_not_found",
            Self::ImageNotOurs => "image_not_ours",
            Self::ImageDamaged => "image_damaged",
            Self::ImagesBusy => "images_busy",
            Self::LicenseNotAccepted => "license_not_accepted",
            Self::Download(_) => "download",
            Self::DownloadCancelled => "download_cancelled",
            Self::NotEnoughSpace { .. } => "not_enough_space",
            Self::Io { .. } => "io",
            Self::InvalidTransition { .. } => "invalid_transition",
        }
    }
}

impl Serialize for EmulatorError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("EmulatorError", 2)?;
        state.serialize_field("code", self.code())?;
        state.serialize_field("message", &self.to_string())?;
        state.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_to_a_code_and_a_message() {
        let error = EmulatorError::InvalidSetting {
            key: "theme",
            value: "purple".into(),
        };

        assert_eq!(
            serde_json::to_value(&error).unwrap(),
            serde_json::json!({
                "code": "invalid_setting",
                "message": "\"purple\" is not a valid value for the setting \"theme\"",
            })
        );
    }

    #[test]
    fn keeps_the_cause_of_a_database_error() {
        let error = EmulatorError::from(rusqlite::Error::InvalidQuery);

        assert_eq!(error.code(), "storage");
        assert!(std::error::Error::source(&error).is_some());
    }
}
