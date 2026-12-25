//! Writes pictures and sound into a film, with the computer's own video chip.

#[cfg(target_os = "macos")]
#[path = "recorder_macos.rs"]
mod host;

#[cfg(not(target_os = "macos"))]
mod host {
    use std::path::Path;
    use std::time::Duration;

    use crate::engine::Frame;
    use crate::errors::EmulatorError;

    pub struct Recorder;

    impl Recorder {
        pub fn begin(_: &Path, _: (u32, u32), _: u8) -> Result<Self, EmulatorError> {
            Err(EmulatorError::Recording(
                "ThabiPhone can do that only on a Mac for now".into(),
            ))
        }
        pub fn picture(&mut self, _: &Frame) -> Result<(), EmulatorError> {
            Ok(())
        }
        pub fn sound(&mut self, _: &[u8]) -> Result<(), EmulatorError> {
            Ok(())
        }
        pub fn keep_up(&mut self) -> Result<(), EmulatorError> {
            Ok(())
        }
        pub fn end(self) -> Result<Duration, EmulatorError> {
            Ok(Duration::ZERO)
        }
    }
}

pub use host::Recorder;
