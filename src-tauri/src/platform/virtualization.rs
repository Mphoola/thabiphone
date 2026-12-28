//! What keeps Android from using the processor's virtualization, and how to
//! remove it. Only Windows needs that: macOS always lets apps use it.

use serde::ser::{Serialize, SerializeStruct, Serializer};

#[cfg(windows)]
#[path = "virtualization_windows.rs"]
mod host;

#[cfg(windows)]
pub use host::{answer, obstacle, open_firmware_settings, switch_on};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Obstacle {
    /// "Windows Hypervisor Platform" is not switched on.
    FeatureOff,
    /// It is, but Windows has not started with it yet.
    RestartNeeded,
    /// The computer itself does not allow it.
    FirmwareOff,
}

impl Obstacle {
    pub fn code(self) -> &'static str {
        match self {
            Self::FeatureOff => "windows_feature_off",
            Self::RestartNeeded => "restart_needed",
            Self::FirmwareOff => "virtualization_off",
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            Self::FeatureOff => {
                "Android needs a part of Windows that is switched off: Windows Hypervisor Platform."
            }
            Self::RestartNeeded => {
                "Restart this computer once, so that Windows can start with what Android needs."
            }
            Self::FirmwareOff => {
                "Virtualization is switched off in this computer's BIOS or UEFI settings. Only you can switch it on there: it is called Intel Virtualization Technology, VT-x or SVM Mode."
            }
        }
    }
}

impl Serialize for Obstacle {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("Obstacle", 2)?;
        state.serialize_field("code", self.code())?;
        state.serialize_field("message", self.text())?;
        state.end()
    }
}

#[cfg(not(windows))]
pub fn obstacle() -> Option<Obstacle> {
    None
}

/// Tells whether the computer has to restart.
#[cfg(not(windows))]
pub fn switch_on() -> std::io::Result<bool> {
    Err(std::io::ErrorKind::Unsupported.into())
}

#[cfg(not(windows))]
pub fn open_firmware_settings() -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}
