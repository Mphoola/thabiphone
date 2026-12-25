//! ThabiPhone brings a phone along, so that nobody has to create one first.

use std::cmp::Reverse;

use super::AppState;
use super::devices::{DeviceView, choices};
use crate::device::DeviceId;
use crate::errors::EmulatorError;
use crate::image::AndroidImage;

const NAME: &str = "ThabiPhone";

/// What the person sees when ThabiPhone opens.
#[derive(Debug, PartialEq, Eq)]
pub enum Opening {
    Phone(DeviceId),
    /// There is no phone, and none could be created. The phone window asks for
    /// one again and shows what is missing.
    FirstPhone,
    Manager,
}

impl AppState {
    pub async fn opening(&self) -> Opening {
        if let Some(id) = self.device_to_open().await {
            return Opening::Phone(id);
        }
        match self.has_a_phone().await {
            Ok(false) => {}
            // The manager also shows why the devices cannot be read.
            Ok(true) | Err(_) => return Opening::Manager,
        }
        match self.create_first_phone().await {
            Ok(id) => Opening::Phone(id),
            Err(error) => {
                tracing::error!(%error, "the first phone could not be created");
                Opening::FirstPhone
            }
        }
    }

    /// Creates a phone with the usual values. If there is one by now, such as
    /// from the manager, that one is used.
    pub async fn create_first_phone(&self) -> Result<DeviceId, EmulatorError> {
        let devices = self.devices().await?.devices;
        if let Some(device) = devices.iter().find(|device| device.problem.is_none()) {
            return Ok(device.profile.id.clone());
        }
        // Everything that can be missing is found before anything is created.
        self.engine()?.ready().await?;
        let choices = choices()?;
        let installed = self.images()?.installed;
        let most_memory = choices.memory_mb.last().copied().unwrap_or(0);
        let image = best(&installed, most_memory).ok_or(EmulatorError::NoAndroid)?;
        let created = self
            .create_device(choices.recommended(&free_name(&devices), image))
            .await?
            .devices;
        let new = created.into_iter().find(|device| {
            !devices
                .iter()
                .any(|old| old.profile.id == device.profile.id)
        });
        new.map(|device| device.profile.id)
            .ok_or(EmulatorError::DeviceNotFound)
    }

    /// The phone that opens an app from its launcher: the one that runs, or else
    /// the last one, or any that can start.
    pub async fn phone_for_app(&self) -> Option<DeviceId> {
        if let Some(id) = self.active_device().await {
            return Some(id);
        }
        let overview = self.devices().await.ok()?;
        let usable = || overview.devices.iter().filter(|device| !device.unusable);
        usable()
            .find(|device| Some(&device.profile.id) == overview.last.as_ref())
            .or_else(|| usable().next())
            .map(|device| device.profile.id.clone())
    }

    /// A phone without its Android, or one that this engine refuses, does not
    /// count.
    async fn has_a_phone(&self) -> Result<bool, EmulatorError> {
        let devices = self.devices().await?.devices;
        Ok(devices.iter().any(|device| !device.unusable))
    }
}

/// Old phones that cannot start may have the usual name already.
fn free_name(devices: &[DeviceView]) -> String {
    let taken = |name: &String| {
        devices
            .iter()
            .any(|device| device.profile.device.settings.name == *name)
    };
    std::iter::once(NAME.to_owned())
        .chain((2..).map(|number| format!("{NAME} {number}")))
        .find(|name| !taken(name))
        .expect("there is always another number")
}

/// An Android with the Play Store that can run here. Without one, or among
/// several, the one that needs the least memory, and of those the newest.
fn best(installed: &[AndroidImage], most_memory: u32) -> Option<&AndroidImage> {
    installed
        .iter()
        .filter(|image| image.problem.is_none() && image.minimum_memory_mb <= most_memory)
        .max_by_key(|image| {
            (
                image.play_store,
                Reverse(image.minimum_memory_mb),
                image.api,
                Reverse(image.size_bytes),
            )
        })
}
