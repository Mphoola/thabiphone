//! Notifications of this computer. The system's part for them is loaded when
//! the person switches them on, or when the first one comes.

#[cfg(target_os = "macos")]
#[path = "notes_macos.rs"]
mod host;

#[cfg(not(target_os = "macos"))]
mod host {
    use crate::errors::EmulatorError;

    pub async fn allow() -> Result<(), EmulatorError> {
        Err(EmulatorError::Notifications(
            "ThabiPhone can show notifications only on a Mac for now.",
        ))
    }

    pub fn show(_: &str, _: &str, _: &str, _: &str) -> Result<(), EmulatorError> {
        Ok(())
    }

    pub fn clear() {}

    pub fn when_clicked(_: impl Fn(String) + Send + Sync + 'static) {}
}

pub use host::{allow, clear, show, when_clicked};
