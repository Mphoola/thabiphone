//! Tells when something changes in a folder, without looking again and again.

#[cfg(target_os = "macos")]
#[path = "watching_macos.rs"]
mod host;

#[cfg(not(target_os = "macos"))]
mod host {
    use std::path::Path;

    use tokio::sync::mpsc;

    use crate::errors::EmulatorError;

    pub struct Watcher;

    impl Watcher {
        pub fn new(_: &Path) -> Result<(Self, mpsc::Receiver<()>), EmulatorError> {
            Err(EmulatorError::Platform(
                "the shared folder works only on a Mac for now".into(),
            ))
        }
    }
}

pub use host::Watcher;
