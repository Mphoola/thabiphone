//! Shows Android's picture without sending it through the page, where the
//! system offers a way.

use serde::Deserialize;

/// Where the picture is, in the page's own pixels from its top left corner, or a
/// part of the picture, whose size is 1 then.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[cfg(target_os = "macos")]
#[path = "picture_macos.rs"]
mod host;

#[cfg(not(target_os = "macos"))]
mod host {
    use tauri::{Runtime, WebviewWindow};

    use super::Place;
    use crate::engine::Frame;
    use crate::errors::EmulatorError;

    #[derive(Default)]
    pub struct Pictures {
        // Nothing to keep, but the same shape as on a Mac.
        _nothing: (),
    }

    impl Pictures {
        pub async fn show<R: Runtime>(
            &mut self,
            _: &WebviewWindow<R>,
            _: &Frame,
            _: &[Place],
        ) -> Result<(), EmulatorError> {
            Err(missing())
        }

        pub async fn cover<R: Runtime>(
            &mut self,
            _: &WebviewWindow<R>,
            _: &[Place],
        ) -> Result<(), EmulatorError> {
            Err(missing())
        }
    }

    pub async fn place<R: Runtime>(
        _: &WebviewWindow<R>,
        _: Option<Place>,
    ) -> Result<(), EmulatorError> {
        Err(missing())
    }

    fn missing() -> EmulatorError {
        EmulatorError::Window("this system draws in the page".into())
    }
}

pub use host::{Pictures, place};
