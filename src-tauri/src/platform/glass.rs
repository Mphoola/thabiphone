//! A piece of glass between Android's picture and the page, for the dock. The
//! page cannot blur the picture itself, because it lies outside of the page.

use serde::Deserialize;

use super::picture::Place;

/// Where the glass is, in the page's own pixels.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Glass {
    #[serde(flatten)]
    pub place: Place,
    pub radius: f64,
}

#[cfg(target_os = "macos")]
#[path = "glass_macos.rs"]
mod host;

#[cfg(not(target_os = "macos"))]
mod host {
    use tauri::{Runtime, WebviewWindow};

    use super::Glass;
    use crate::errors::EmulatorError;

    pub async fn place<R: Runtime>(
        _: &WebviewWindow<R>,
        _: Option<Glass>,
    ) -> Result<(), EmulatorError> {
        // The picture is a part of the page here.
        Err(EmulatorError::Window("the page has its own glass".into()))
    }
}

pub use host::place;
