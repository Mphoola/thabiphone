//! Combines the image library with what the database remembers about it.

use serde::Serialize;

use super::AppState;
use super::devices::choices;
use crate::device::profile::disk_bytes;
use crate::errors::EmulatorError;
use crate::image::AndroidImage;
use crate::image::library::{AvailableImage, Progress};

const SELECTED_KEY: &str = "selected_image";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageOverview {
    pub installed: Vec<AndroidImage>,
    pub available: Vec<AvailableImage>,
    /// The image new devices start with.
    pub selected: Option<String>,
    pub free_bytes: Option<u64>,
}

impl AppState {
    pub fn images(&self) -> Result<ImageOverview, EmulatorError> {
        let (registered, selected) = {
            let database = self.database()?;
            (database.images()?, database.setting(SELECTED_KEY)?)
        };
        let mut installed = self.images.installed(&registered);
        if let Some(engine) = &self.engine {
            for image in &mut installed {
                image.problem = image.problem.take().or_else(|| engine.image_problem(image));
            }
        }
        Ok(ImageOverview {
            available: self
                .images
                .available(&installed, disk_bytes(choices()?.defaults.storage_mb)),
            free_bytes: self.space_for_disks(),
            // An image can disappear, for example through Android Studio.
            selected: selected.filter(|id| usable(&installed, id).is_ok()),
            installed,
        })
    }

    pub async fn download_image(
        &self,
        id: &str,
        license_accepted: bool,
        progress: impl Fn(Progress),
    ) -> Result<ImageOverview, EmulatorError> {
        if !license_accepted {
            return Err(EmulatorError::LicenseNotAccepted);
        }
        if self.images()?.installed.iter().any(|image| image.id == id) {
            return self.images();
        }
        self.images
            .install(id, progress)
            .await
            .inspect_err(|error| tracing::error!(%error, id, "image not installed"))?;
        self.database()?.add_image(id)?;
        self.images()
    }

    pub fn cancel_image_download(&self) {
        self.images.cancel();
    }

    pub fn discard_image_download(&self, id: &str) -> Result<ImageOverview, EmulatorError> {
        self.images.discard_download(id)?;
        self.images()
    }

    pub fn select_image(&self, id: &str) -> Result<ImageOverview, EmulatorError> {
        usable(&self.images()?.installed, id)?;
        self.database()?.set_setting(SELECTED_KEY, id)?;
        self.images()
    }

    pub fn remove_image(&self, id: &str) -> Result<ImageOverview, EmulatorError> {
        let installed = self.images()?.installed;
        let image = find(&installed, id)?;
        let devices = self.devices_with_image(id)?;
        if !devices.is_empty() {
            return Err(EmulatorError::ImageInUse(devices.join(", ")));
        }
        self.images
            .remove(image, || self.database()?.remove_image(id))?;
        self.images()
    }
}

fn find<'a>(installed: &'a [AndroidImage], id: &str) -> Result<&'a AndroidImage, EmulatorError> {
    installed
        .iter()
        .find(|image| image.id == id)
        .ok_or(EmulatorError::ImageNotFound)
}

fn usable(installed: &[AndroidImage], id: &str) -> Result<(), EmulatorError> {
    match &find(installed, id)?.problem {
        Some(problem) => Err(EmulatorError::InvalidImage(problem.clone())),
        None => Ok(()),
    }
}
