//! Runs Android with the Android Emulator. ThabiPhone has its own build of it
//! from the public source. Development can use Google's build instead.
//!
//! - [`locate`] decides which engine, adb and images are used.
//! - [`sdk`] is a folder with an engine.
//! - [`maker`] keeps an older engine away from the devices of a newer one.
//! - [`log`] reads what the engine wrote.
//! - [`avd`] writes the device definition the emulator reads.
//! - [`control`] talks to a running emulator.
//! - [`input`] translates touches and keys for it.
//! - [`adb`] asks Android to shut down.
//! - [`server`] keeps adb apart from the one of other tools.
//! - [`leftovers`] ends emulators that a crash left running.
//! - [`snapshot`] remembers which saved state a device can continue from.
//! - [`process`] owns the emulator process from start to exit.

mod adb;
mod avd;
mod control;
mod input;
mod leftovers;
pub mod locate;
mod log;
mod maker;
mod process;
pub mod sdk;
pub mod server;
mod snapshot;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use tokio::sync::{Mutex, mpsc, watch};

use self::process::Device;
use self::sdk::Sdk;
use self::server::Server;
use super::input::{Input, Rotation};
use super::{EngineCapabilities, Frame, LaunchConfig, StopMode, VirtualizationBackend};
use crate::adb::Adb;
use crate::device::{DeviceId, DeviceStatus};
use crate::errors::EmulatorError;
use crate::image::AndroidImage;
use crate::platform;

/// The Android versions that have been tested with ThabiPhone's own engine.
const TESTED_APIS: [u32; 2] = [34, 37];

pub struct AndroidEmulator {
    sdk: Sdk,
    server: Server,
    /// The latest device, kept after it ends so its status can be read. One
    /// device runs at a time.
    device: Mutex<Option<Arc<Device>>>,
    /// Held while a device starts and while leftovers are ended.
    starting: Mutex<()>,
}

impl AndroidEmulator {
    /// `home` is a folder for what the engine and adb keep for all devices.
    pub fn new(sdk: Sdk, home: PathBuf) -> Self {
        Self {
            server: Server::new(sdk.adb(), home),
            sdk,
            device: Mutex::new(None),
            starting: Mutex::new(()),
        }
    }

    async fn device(&self, id: &DeviceId) -> Result<Arc<Device>, EmulatorError> {
        self.device
            .lock()
            .await
            .as_ref()
            .filter(|device| device.id() == id)
            .cloned()
            .ok_or(EmulatorError::DeviceNotRunning)
    }
}

#[async_trait]
impl VirtualizationBackend for AndroidEmulator {
    async fn capabilities(&self) -> Result<EngineCapabilities, EmulatorError> {
        Ok(EngineCapabilities {
            name: if self.sdk.is_own() {
                "ThabiPhone engine"
            } else {
                "Android Emulator"
            }
            .into(),
            version: self.sdk.emulator_version()?,
            acceleration: match self.sdk.acceleration().await {
                Ok(name) => Some(name),
                Err(EmulatorError::AccelerationUnavailable(reason)) => {
                    tracing::warn!(reason, "no hardware acceleration");
                    None
                }
                Err(error) => return Err(error),
            },
        })
    }

    async fn ready(&self) -> Result<(), EmulatorError> {
        if !self.sdk.adb().is_file() {
            tracing::error!(adb = %self.sdk.adb().display(), "adb is missing");
            return Err(EmulatorError::AdbMissing);
        }
        // The emulator's own check starts all of it, which takes seconds after a
        // restart of the computer. The emulator still refuses to start without
        // a hypervisor.
        if platform::hypervisor_available() == Some(true) {
            return Ok(());
        }
        if let Some(obstacle) = platform::virtualization::obstacle() {
            return Err(EmulatorError::Virtualization(obstacle));
        }
        self.sdk.acceleration().await.map(drop)
    }

    fn image_problem(&self, image: &AndroidImage) -> Option<String> {
        let tested = image.api.is_some_and(|api| TESTED_APIS.contains(&api));
        (self.sdk.is_own() && !tested).then(|| {
            // Android 14 is API 34, and so on.
            let names = TESTED_APIS.map(|api| format!("Android {}", api - 20));
            format!(
                "ThabiPhone's engine does not support {} yet. It works with {}.",
                image.name,
                names.join(" and ")
            )
        })
    }

    fn device_problem(&self, device_folder: &Path) -> Option<String> {
        maker::problem(&self.sdk, device_folder)
    }

    async fn start(&self, config: &LaunchConfig) -> Result<(), EmulatorError> {
        let _starting = self.starting.lock().await;
        // Held until the process exists, so two calls cannot both start one.
        let mut current = self.device.lock().await;
        if current.as_ref().is_some_and(|device| device.is_active()) {
            return Err(EmulatorError::EngineBusy);
        }
        if let Some(problem) = self.device_problem(&config.device_folder) {
            return Err(EmulatorError::DeviceRefused(problem));
        }
        self.ready().await?;
        // First, so that the engine finds adb's key and reports to it.
        self.server.start().await?;
        let device = Device::launch(&self.sdk, &self.server, config).await?;
        *current = Some(Arc::new(device));
        Ok(())
    }

    async fn stop(&self, id: &DeviceId, mode: StopMode) -> Result<(), EmulatorError> {
        self.device(id).await?.stop(mode).await
    }

    async fn has_saved_state(&self, device_folder: &Path) -> bool {
        snapshot::exists(device_folder)
    }

    fn draws_with_processor(&self, device_folder: &Path) -> bool {
        avd::draws_with_processor(&self.sdk, device_folder)
    }

    async fn start_failure(&self, id: &DeviceId) -> Option<String> {
        self.device(id).await.ok()?.start_failure()
    }

    async fn pause(&self, id: &DeviceId) -> Result<(), EmulatorError> {
        self.device(id).await?.pause().await
    }

    async fn resume(&self, id: &DeviceId) -> Result<(), EmulatorError> {
        self.device(id).await?.resume().await
    }

    async fn status(&self, id: &DeviceId) -> Result<DeviceStatus, EmulatorError> {
        Ok(self.device(id).await?.status())
    }

    async fn watch(&self, id: &DeviceId) -> Result<watch::Receiver<DeviceStatus>, EmulatorError> {
        Ok(self.device(id).await?.watch())
    }

    async fn active(&self) -> Option<DeviceId> {
        let device = self.device.lock().await;
        let device = device.as_ref().filter(|device| device.is_active())?;
        Some(device.id().clone())
    }

    async fn stop_leftovers(&self, devices_folder: &Path) {
        let _starting = self.starting.lock().await;
        if let Some(discovery_folder) = platform::emulator_discovery_folder() {
            leftovers::stop(&self.server, &discovery_folder, devices_folder).await;
        }
    }

    async fn close(&self) {
        self.server.stop().await;
    }

    async fn frames(
        &self,
        id: &DeviceId,
        width: u32,
        height: u32,
    ) -> Result<mpsc::Receiver<Frame>, EmulatorError> {
        self.device(id).await?.frames(width, height).await
    }

    async fn sound(&self, id: &DeviceId) -> Result<mpsc::Receiver<Vec<u8>>, EmulatorError> {
        self.device(id).await?.sound().await
    }

    async fn send(&self, id: &DeviceId, inputs: Vec<Input>) -> Result<(), EmulatorError> {
        self.device(id).await?.send(inputs).await
    }

    async fn rotate(&self, id: &DeviceId, rotation: Rotation) -> Result<(), EmulatorError> {
        self.device(id).await?.rotate(rotation).await
    }

    async fn screenshot(&self, id: &DeviceId) -> Result<Vec<u8>, EmulatorError> {
        self.device(id).await?.screenshot().await
    }

    async fn clipboard(&self, id: &DeviceId) -> Result<mpsc::Receiver<String>, EmulatorError> {
        self.device(id).await?.clipboard().await
    }

    async fn set_clipboard(&self, id: &DeviceId, text: String) -> Result<(), EmulatorError> {
        self.device(id).await?.set_clipboard(text).await
    }

    async fn process(&self, id: &DeviceId) -> Result<u32, EmulatorError> {
        self.device(id).await?.process().await
    }

    async fn adb(&self, id: &DeviceId) -> Result<Adb, EmulatorError> {
        let adb = self.device(id).await?.adb()?;
        adb.wait_until_ready().await?;
        Ok(adb)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::{Origin, fixtures, host_abi};

    #[test]
    fn the_own_engine_accepts_only_versions_it_was_tested_with() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().join("engine");
        std::fs::create_dir_all(root.join("emulator")).unwrap();
        let name = format!("emulator{}", std::env::consts::EXE_SUFFIX);
        std::fs::write(root.join("emulator").join(name), "").unwrap();
        let problem = |own, api| {
            let sdk = Sdk::at(root.clone(), root.join("adb"), own).unwrap();
            let engine = AndroidEmulator::new(sdk, folder.path().join("home"));
            let image = folder.path().join(api);
            fixtures::write(&image, api, "google_apis", host_abi());
            let image = AndroidImage::read(api.into(), image, Origin::AndroidSdk).unwrap();
            engine.image_problem(&image)
        };

        for api in ["34", "37.0", "37.1"] {
            assert_eq!(problem(true, api), None, "{api}");
        }
        for api in ["33", "35", "36.1", "38"] {
            assert!(problem(true, api).is_some(), "{api}");
            assert_eq!(problem(false, api), None, "{api}");
        }
        assert_eq!(
            problem(true, "35").unwrap(),
            "ThabiPhone's engine does not support Android 15 yet. It works with Android 14 and Android 17."
        );
    }
}
