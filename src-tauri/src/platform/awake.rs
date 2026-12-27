//! Keeps the computer's screen on while somebody watches something.

#[cfg(target_os = "macos")]
#[path = "awake_macos.rs"]
mod host;

/// Windows has `SetThreadExecutionState` with `ES_DISPLAY_REQUIRED`, or
/// `PowerCreateRequest`, for the same.
#[cfg(not(target_os = "macos"))]
mod host {
    use crate::errors::EmulatorError;

    /// Without support nobody asks Android what it shows.
    pub const SUPPORTED: bool = false;

    pub struct ScreenOn;

    impl ScreenOn {
        pub fn hold() -> Result<Self, EmulatorError> {
            Err(EmulatorError::Platform(
                "ThabiPhone can keep the screen on only on a Mac for now".into(),
            ))
        }
    }
}

pub use host::{SUPPORTED, ScreenOn};
