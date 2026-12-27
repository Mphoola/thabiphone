//! The boundary between ThabiPhone and whatever runs Android.
//!
//! The rest of the application only knows [`VirtualizationBackend`]. Nothing
//! outside this folder may depend on a specific engine.

pub mod android_emulator;
pub mod input;

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use serde::Serialize;
use tokio::sync::{mpsc, watch};

use self::input::{Input, Rotation};
use crate::adb::Adb;
use crate::device::{DeviceId, DeviceStatus};
use crate::errors::EmulatorError;
use crate::image::AndroidImage;

#[async_trait]
pub trait VirtualizationBackend: Send + Sync {
    /// Reports what this engine can do on this computer, checked at runtime.
    async fn capabilities(&self) -> Result<EngineCapabilities, EmulatorError>;
    /// Starts the engine process and returns while Android is still booting.
    /// `status` changes to `Running` once Android has finished.
    /// Whether this computer and the engine have all that Android needs.
    async fn ready(&self) -> Result<(), EmulatorError> {
        Ok(())
    }
    /// Why the engine cannot run this Android, in words for people.
    fn image_problem(&self, _image: &AndroidImage) -> Option<String> {
        None
    }
    /// Why the engine must not open this device, in words for people.
    fn device_problem(&self, _device_folder: &Path) -> Option<String> {
        None
    }
    async fn start(&self, config: &LaunchConfig) -> Result<(), EmulatorError>;
    /// Returns once the engine process has ended.
    async fn stop(&self, id: &DeviceId, mode: StopMode) -> Result<(), EmulatorError>;
    /// Whether the next start continues where [`StopMode::Save`] stopped.
    async fn has_saved_state(&self, _device_folder: &Path) -> bool {
        false
    }
    /// Whether the processor draws Android's screen, because the graphics chip
    /// cannot. Android works then, but slower.
    fn draws_with_processor(&self, _device_folder: &Path) -> bool {
        false
    }
    /// Why the engine ended before Android ran, in the engine's own words.
    async fn start_failure(&self, _id: &DeviceId) -> Option<String> {
        None
    }
    async fn pause(&self, id: &DeviceId) -> Result<(), EmulatorError>;
    async fn resume(&self, id: &DeviceId) -> Result<(), EmulatorError>;
    async fn status(&self, id: &DeviceId) -> Result<DeviceStatus, EmulatorError>;
    /// Follows the status of a started device without polling.
    async fn watch(&self, id: &DeviceId) -> Result<watch::Receiver<DeviceStatus>, EmulatorError>;
    /// The device whose engine process may still exist, if any.
    async fn active(&self) -> Option<DeviceId>;
    /// Shuts down devices below `devices_folder` that an earlier ThabiPhone
    /// left running when it crashed. Devices started meanwhile wait for this.
    async fn stop_leftovers(&self, devices_folder: &Path);
    /// Ends what the engine keeps running besides the devices.
    async fn close(&self) {}
    /// Streams the screen, scaled to fit `width` and `height`. A slow reader
    /// receives fewer frames, not older ones piled up in memory.
    async fn frames(
        &self,
        id: &DeviceId,
        width: u32,
        height: u32,
    ) -> Result<mpsc::Receiver<Frame>, EmulatorError>;
    /// Everything that Android plays from now on, as [`SOUND_RATE`] describes.
    async fn sound(&self, _id: &DeviceId) -> Result<mpsc::Receiver<Vec<u8>>, EmulatorError> {
        Err(EmulatorError::Engine("this engine gives no sound".into()))
    }
    /// Passes input on in the given order.
    async fn send(&self, id: &DeviceId, inputs: Vec<Input>) -> Result<(), EmulatorError>;
    /// Turns the device, as a hand would.
    async fn rotate(&self, id: &DeviceId, rotation: Rotation) -> Result<(), EmulatorError>;
    /// The screen as a PNG file.
    async fn screenshot(&self, id: &DeviceId) -> Result<Vec<u8>, EmulatorError>;
    /// Every text copied inside Android from now on.
    async fn clipboard(&self, id: &DeviceId) -> Result<mpsc::Receiver<String>, EmulatorError>;
    async fn set_clipboard(&self, id: &DeviceId, text: String) -> Result<(), EmulatorError>;
    /// The number of the engine's process, to measure what it uses.
    async fn process(&self, id: &DeviceId) -> Result<u32, EmulatorError>;
    /// The way to Android's own tools, once it has booted.
    async fn adb(&self, id: &DeviceId) -> Result<Adb, EmulatorError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineCapabilities {
    pub name: String,
    pub version: String,
    /// The hypervisor in use, such as HVF or WHPX. `None` means the engine
    /// would have to emulate the processor in software.
    pub acceleration: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchConfig {
    pub device_id: DeviceId,
    pub cpu_cores: u8,
    pub memory_mb: u32,
    pub display_width: u32,
    pub display_height: u32,
    pub display_density: u32,
    /// How often per second Android draws at most.
    pub frame_rate: u8,
    /// Whether apps may use Vulkan besides OpenGL ES.
    pub vulkan: bool,
    /// Whether apps may use the computer's camera.
    pub camera: bool,
    /// Whether apps may use the computer's microphone.
    pub microphone: bool,
    pub storage_mb: u32,
    /// Folder of the read-only Android image.
    pub system_image: PathBuf,
    /// Folder that belongs to this device alone. The engine keeps the
    /// device's disks, configuration and log there.
    pub device_folder: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopMode {
    /// Ask Android to shut down cleanly.
    Graceful,
    /// Keep everything as it is, so that the next start continues there. When
    /// this fails, Android runs on.
    Save,
    /// End the engine process.
    Force,
}

/// Sound has this many samples per second, each with 16 bits for the left and
/// for the right side.
pub const SOUND_RATE: u32 = 44_100;

/// One upright picture of the device's screen, four bytes per pixel: RGBA. An
/// engine may send one without size and pixels while the screen is off.
#[derive(Clone, PartialEq, Eq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rotation: Rotation,
    /// Grows with each frame. A gap means the engine skipped frames.
    pub sequence: u32,
    pub pixels: Vec<u8>,
    /// How many bytes of `pixels` lie above the picture and are not a part of it.
    pub skipped: usize,
}

impl Frame {
    /// The pixels of the picture alone.
    pub fn picture(&self) -> &[u8] {
        let length = self.width as usize * self.height as usize * 4;
        (self.pixels.get(self.skipped..))
            .and_then(|pixels| pixels.get(..length))
            .unwrap_or_default()
    }

    /// Keeps only the middle, as large as `shown` is of `whole`. Copies nothing.
    pub fn keep_middle(&mut self, shown: u32, whole: u32) {
        let height = f64::from(self.height) * f64::from(shown) / f64::from(whole);
        let above = (f64::from(self.height) - height) / 2.0;
        // A row that is a part of both would be a dark line.
        let (above, height) = (above.ceil() as u32, height.floor() as u32);
        if above + height <= self.height {
            self.skipped = above as usize * self.width as usize * 4;
            self.height = height;
        }
    }
}

/// What the interface is told about the engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum EngineStatus {
    NotInstalled,
    Ready {
        name: String,
        version: String,
        acceleration: String,
    },
    /// Installed, but unusable: ThabiPhone never falls back to software
    /// processor emulation.
    NoAcceleration {
        name: String,
        version: String,
    },
}

impl EngineStatus {
    pub async fn of(backend: Option<&dyn VirtualizationBackend>) -> Result<Self, EmulatorError> {
        let Some(backend) = backend else {
            return Ok(Self::NotInstalled);
        };

        let EngineCapabilities {
            name,
            version,
            acceleration,
        } = backend.capabilities().await?;

        Ok(match acceleration {
            Some(acceleration) => Self::Ready {
                name,
                version,
                acceleration,
            },
            None => Self::NoAcceleration { name, version },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Answers capability questions only. It never claims to run Android.
    struct CapabilityProbe(Option<&'static str>);

    #[async_trait]
    impl VirtualizationBackend for CapabilityProbe {
        async fn capabilities(&self) -> Result<EngineCapabilities, EmulatorError> {
            Ok(EngineCapabilities {
                name: "probe".into(),
                version: "1".into(),
                acceleration: self.0.map(String::from),
            })
        }
        async fn start(&self, _: &LaunchConfig) -> Result<(), EmulatorError> {
            unreachable!("the probe cannot start a device")
        }
        async fn stop(&self, _: &DeviceId, _: StopMode) -> Result<(), EmulatorError> {
            unreachable!("the probe cannot stop a device")
        }
        async fn pause(&self, _: &DeviceId) -> Result<(), EmulatorError> {
            unreachable!("the probe cannot pause a device")
        }
        async fn resume(&self, _: &DeviceId) -> Result<(), EmulatorError> {
            unreachable!("the probe cannot resume a device")
        }
        async fn status(&self, _: &DeviceId) -> Result<DeviceStatus, EmulatorError> {
            unreachable!("the probe has no devices")
        }
        async fn watch(
            &self,
            _: &DeviceId,
        ) -> Result<watch::Receiver<DeviceStatus>, EmulatorError> {
            unreachable!("the probe has no devices")
        }
        async fn active(&self) -> Option<DeviceId> {
            None
        }
        async fn stop_leftovers(&self, _: &Path) {}
        async fn frames(
            &self,
            _: &DeviceId,
            _: u32,
            _: u32,
        ) -> Result<mpsc::Receiver<Frame>, EmulatorError> {
            unreachable!("the probe has no display")
        }
        async fn send(&self, _: &DeviceId, _: Vec<Input>) -> Result<(), EmulatorError> {
            unreachable!("the probe has no display")
        }
        async fn rotate(&self, _: &DeviceId, _: Rotation) -> Result<(), EmulatorError> {
            unreachable!("the probe has no display")
        }
        async fn screenshot(&self, _: &DeviceId) -> Result<Vec<u8>, EmulatorError> {
            unreachable!("the probe has no display")
        }
        async fn clipboard(&self, _: &DeviceId) -> Result<mpsc::Receiver<String>, EmulatorError> {
            unreachable!("the probe has no clipboard")
        }
        async fn set_clipboard(&self, _: &DeviceId, _: String) -> Result<(), EmulatorError> {
            unreachable!("the probe has no clipboard")
        }
        async fn process(&self, _: &DeviceId) -> Result<u32, EmulatorError> {
            unreachable!("not asked in these tests")
        }

        async fn adb(&self, _: &DeviceId) -> Result<Adb, EmulatorError> {
            unreachable!("the probe has no adb")
        }
    }

    #[tokio::test]
    async fn no_backend_means_not_installed() {
        let status = EngineStatus::of(None).await.unwrap();

        assert_eq!(
            serde_json::to_value(status).unwrap(),
            serde_json::json!({ "state": "notInstalled" })
        );
    }

    #[tokio::test]
    async fn an_accelerated_backend_is_ready() {
        let backend: Box<dyn VirtualizationBackend> = Box::new(CapabilityProbe(Some("HVF")));

        assert_eq!(
            EngineStatus::of(Some(backend.as_ref())).await.unwrap(),
            EngineStatus::Ready {
                name: "probe".into(),
                version: "1".into(),
                acceleration: "HVF".into(),
            }
        );
    }

    #[tokio::test]
    async fn a_backend_without_acceleration_is_never_ready() {
        let status = EngineStatus::of(Some(&CapabilityProbe(None)))
            .await
            .unwrap();

        assert!(matches!(status, EngineStatus::NoAcceleration { .. }));
    }
}
