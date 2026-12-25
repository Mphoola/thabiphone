//! What the user chooses for a device, and what this computer allows.

use serde::{Deserialize, Serialize};

use super::DeviceId;
use crate::errors::EmulatorError;
use crate::image::AndroidImage;

const MEMORY_MB: &[u32] = &[1536, 2048, 3072, 4096, 6144, 8192];
const CPU_CORES: &[u8] = &[1, 2, 4, 6, 8];
/// The disk file grows with use, so this is a limit and not space taken.
const STORAGE_MB: &[u32] = &[8192, 16384, 32768, 65536];
const FRAME_RATES: &[u8] = &[30, 60];
/// The only Android that was seen to give an app's window a title bar.
const DESKTOP_API: u32 = 34;
/// Of a desktop, whose height follows the computer's screen.
pub const DESKTOP_WIDTH: u32 = 1600;
/// Where the screen is unknown.
pub const DESKTOP_HEIGHT: u32 = 900;
const NAME_LENGTH: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Resolution {
    #[serde(rename = "720p")]
    Hd,
    #[serde(rename = "1080p")]
    FullHd,
    /// Wide, with apps in windows.
    #[serde(rename = "desktop")]
    Desktop,
}

impl Resolution {
    pub const ALL: &[Self] = &[Self::Hd, Self::FullHd, Self::Desktop];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hd => "720p",
            Self::FullHd => "1080p",
            Self::Desktop => "desktop",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|choice| choice.as_str() == text)
    }

    pub fn is_desktop(self) -> bool {
        self == Self::Desktop
    }

    /// Width, height and density. Both phones show the same amount of content.
    /// A desktop has the shape of the computer's screen.
    pub fn display(self, desktop_height: u32) -> (u32, u32, u32) {
        match self {
            Self::Hd => (720, 1280, 320),
            Self::FullHd => (1080, 1920, 480),
            Self::Desktop => (DESKTOP_WIDTH, desktop_height, 200),
        }
    }
}

/// The height that fills this area at the full width of a desktop. Graphics
/// work with blocks of eight pixels.
pub fn desktop_height(width: f64, height: f64) -> u32 {
    let height = f64::from(DESKTOP_WIDTH) * height / width;
    if !height.is_finite() {
        return DESKTOP_HEIGHT;
    }
    // Screens from very wide to nearly square.
    (height.clamp(640.0, 1280.0) / 8.0).round() as u32 * 8
}

/// The part of a device that can be changed later.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceSettings {
    pub name: String,
    pub memory_mb: u32,
    pub cpu_cores: u8,
    pub resolution: Resolution,
    pub frame_rate: u8,
    /// Whether apps may use Vulkan. `docs/performance.md` tells why not.
    pub vulkan: bool,
    /// Whether Android may use the computer's camera.
    pub camera: bool,
    /// Whether Android may use the computer's microphone.
    pub microphone: bool,
}

/// The image and the disk size stay fixed, because Android's data depends on
/// both.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewDevice {
    pub image_id: String,
    pub storage_mb: u32,
    #[serde(flatten)]
    pub settings: DeviceSettings,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeviceProfile {
    pub id: DeviceId,
    #[serde(flatten)]
    pub device: NewDevice,
}

/// The choices this computer allows, and the recommended ones.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceChoices {
    pub memory_mb: Vec<u32>,
    pub cpu_cores: Vec<u8>,
    pub storage_mb: Vec<u32>,
    /// The sizes that this computer has the free space for.
    pub fitting_storage_mb: Vec<u32>,
    pub resolutions: Vec<Resolution>,
    pub frame_rates: Vec<u8>,
    pub defaults: Defaults,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Defaults {
    pub memory_mb: u32,
    pub cpu_cores: u8,
    pub storage_mb: u32,
    pub resolution: Resolution,
    pub frame_rate: u8,
    pub vulkan: bool,
    pub camera: bool,
    pub microphone: bool,
}

impl DeviceChoices {
    /// Half of the computer's memory is the most a device may get, so that
    /// the computer itself stays usable.
    pub fn new(host_memory_bytes: u64, host_cores: usize) -> Self {
        let most_memory = host_memory_bytes / (1024 * 1024) / 2;
        Self {
            memory_mb: MEMORY_MB
                .iter()
                .copied()
                .filter(|choice| u64::from(*choice) <= most_memory)
                .collect(),
            cpu_cores: CPU_CORES
                .iter()
                .copied()
                .filter(|choice| usize::from(*choice) <= host_cores)
                .collect(),
            storage_mb: STORAGE_MB.to_vec(),
            fitting_storage_mb: STORAGE_MB.to_vec(),
            resolutions: Resolution::ALL.to_vec(),
            frame_rates: FRAME_RATES.to_vec(),
            defaults: Defaults {
                memory_mb: 2048,
                cpu_cores: 2,
                storage_mb: 8192,
                resolution: Resolution::Desktop,
                frame_rate: 30,
                vulkan: false,
                camera: false,
                microphone: false,
            },
        }
    }

    /// Keeps the sizes that fit, or all of them when the free space is unknown.
    pub fn within(mut self, free_bytes: Option<u64>) -> Self {
        self.fitting_storage_mb
            .retain(|size| ensure_space_for_disk(free_bytes, *size).is_ok());
        self
    }

    /// A device that needs no choice of the person. A small computer gets less
    /// than the usual values.
    pub fn recommended(&self, name: &str, image: &AndroidImage) -> NewDevice {
        let Defaults {
            memory_mb,
            cpu_cores,
            storage_mb,
            resolution,
            frame_rate,
            vulkan,
            camera,
            microphone,
        } = self.defaults;
        let most = |choices: &[u32], limit| choices.iter().copied().rfind(|size| *size <= limit);
        NewDevice {
            image_id: image.id.clone(),
            storage_mb,
            settings: DeviceSettings {
                name: name.into(),
                memory_mb: most(&self.memory_mb, memory_mb)
                    .unwrap_or(memory_mb)
                    .max(image.minimum_memory_mb),
                cpu_cores: (self.cpu_cores.iter().copied())
                    .rfind(|cores| *cores <= cpu_cores)
                    .unwrap_or(cpu_cores),
                resolution: if resolution.is_desktop() && image.api != Some(DESKTOP_API) {
                    Resolution::Hd
                } else {
                    resolution
                },
                frame_rate,
                vulkan,
                camera,
                microphone,
            },
        }
    }

    pub fn check_new(&self, device: &NewDevice, image: &AndroidImage) -> Result<(), EmulatorError> {
        if !self.storage_mb.contains(&device.storage_mb) {
            return Err(refused("this storage size is not offered"));
        }
        self.check(&device.settings, image)
    }

    pub fn check(
        &self,
        settings: &DeviceSettings,
        image: &AndroidImage,
    ) -> Result<(), EmulatorError> {
        let name = settings.name.trim();
        if name.is_empty() || name.chars().count() > NAME_LENGTH {
            return Err(refused(format!(
                "the name needs 1 to {NAME_LENGTH} characters"
            )));
        }
        if !self.memory_mb.contains(&settings.memory_mb) {
            return Err(refused("this computer cannot offer that much memory"));
        }
        if settings.memory_mb < image.minimum_memory_mb {
            return Err(refused(format!(
                "{} needs at least {} MB of memory",
                image.name, image.minimum_memory_mb
            )));
        }
        if !self.cpu_cores.contains(&settings.cpu_cores) {
            return Err(refused("this computer cannot offer that many cores"));
        }
        if !self.frame_rates.contains(&settings.frame_rate) {
            return Err(refused("this frame rate is not offered"));
        }
        if settings.resolution.is_desktop() && image.api != Some(DESKTOP_API) {
            return Err(refused("the desktop needs Android 14"));
        }
        Ok(())
    }
}

/// The engine creates a disk only when its full size and a fifth more is free,
/// although the file starts small.
pub fn disk_bytes(storage_mb: u32) -> u64 {
    u64::from(storage_mb) * 1024 * 1024 * 6 / 5
}

pub fn ensure_space_for_disk(
    free_bytes: Option<u64>,
    storage_mb: u32,
) -> Result<(), EmulatorError> {
    let needed = disk_bytes(storage_mb);
    match free_bytes {
        Some(free) if free < needed => Err(EmulatorError::NotEnoughSpace { needed, free }),
        _ => Ok(()),
    }
}

fn refused(reason: impl Into<String>) -> EmulatorError {
    EmulatorError::InvalidDevice(reason.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::Origin;

    const GIGABYTE: u64 = 1024 * 1024 * 1024;

    fn image(minimum_memory_mb: u32) -> AndroidImage {
        AndroidImage {
            api: Some(34),
            id: "image".into(),
            name: "Android".into(),
            abi: String::new(),
            revision: String::new(),
            google_services: false,
            play_store: false,
            origin: Origin::AndroidSdk,
            size_bytes: 0,
            minimum_memory_mb,
            problem: None,
            folder: Default::default(),
        }
    }

    fn device() -> NewDevice {
        NewDevice {
            image_id: "image".into(),
            storage_mb: 8192,
            settings: DeviceSettings {
                name: "Test".into(),
                memory_mb: 2048,
                cpu_cores: 2,
                resolution: Resolution::Hd,
                frame_rate: 30,
                vulkan: false,
                camera: false,
                microphone: false,
            },
        }
    }

    #[test]
    fn an_8_gb_computer_offers_at_most_4_gb() {
        let choices = DeviceChoices::new(8 * GIGABYTE, 8);

        assert_eq!(choices.memory_mb, [1536, 2048, 3072, 4096]);
        assert_eq!(choices.cpu_cores, [1, 2, 4, 6, 8]);
        assert_eq!(DeviceChoices::new(8 * GIGABYTE, 4).cpu_cores, [1, 2, 4]);
    }

    #[test]
    fn the_recommended_device_is_allowed() {
        let choices = DeviceChoices::new(8 * GIGABYTE, 8);

        choices.check_new(&device(), &image(1536)).unwrap();
    }

    #[test]
    fn values_outside_the_choices_are_refused() {
        let choices = DeviceChoices::new(8 * GIGABYTE, 4);
        let changes: [fn(&mut NewDevice); 6] = [
            |device| device.settings.name = "  ".into(),
            |device| device.settings.name = "x".repeat(51),
            |device| device.settings.memory_mb = 8192,
            |device| device.settings.cpu_cores = 8,
            |device| device.settings.frame_rate = 0,
            |device| device.storage_mb = 1,
        ];

        for change in changes {
            let mut device = device();
            change(&mut device);
            let error = choices.check_new(&device, &image(1536)).unwrap_err();
            assert_eq!(error.code(), "invalid_device", "{device:?}");
        }
    }

    #[test]
    fn a_small_computer_gets_a_smaller_first_phone() {
        let values = |choices: DeviceChoices, minimum| {
            let new = choices.recommended("ThabiPhone", &image(minimum));
            choices.check_new(&new, &image(minimum)).unwrap();
            (
                new.settings.memory_mb,
                new.settings.cpu_cores,
                new.storage_mb,
            )
        };

        let usual = DeviceChoices::new(8 * GIGABYTE, 8);
        assert_eq!(values(usual.clone(), 1536), (2048, 2, 8192));
        assert_eq!(values(usual, 4096), (4096, 2, 8192));
        assert_eq!(
            values(DeviceChoices::new(3 * GIGABYTE, 1), 1536),
            (1536, 1, 8192)
        );
    }

    #[test]
    fn a_desktop_has_the_shape_of_the_computers_screen() {
        assert_eq!(desktop_height(1470.0, 880.0), 960);
        assert_eq!(desktop_height(1920.0, 1036.0), 864);
        assert_eq!(desktop_height(3440.0, 1000.0), 640);
        assert_eq!(desktop_height(0.0, 0.0), DESKTOP_HEIGHT);
        assert_eq!(Resolution::Desktop.display(960), (1600, 960, 200));
        assert_eq!(Resolution::Hd.display(960), (720, 1280, 320));
    }

    #[test]
    fn a_new_device_is_a_desktop_where_android_can_be_one() {
        let choices = DeviceChoices::new(8 * GIGABYTE, 8);
        assert_eq!(choices.defaults.resolution, Resolution::Desktop);

        for (api, resolution) in [
            (Some(DESKTOP_API), Resolution::Desktop),
            (Some(37), Resolution::Hd),
            (None, Resolution::Hd),
        ] {
            let image = AndroidImage { api, ..image(1536) };
            let new = choices.recommended("ThabiPhone", &image);
            assert_eq!(new.settings.resolution, resolution, "{api:?}");
            choices.check_new(&new, &image).unwrap();
        }
    }

    #[test]
    fn only_storage_that_the_engine_can_create_fits() {
        let choices = DeviceChoices::new(8 * GIGABYTE, 8);
        let fitting = |free| choices.clone().within(free).fitting_storage_mb;

        // The computer on which the engine refused 64 GB. 32 GB need 38.4 GB.
        assert_eq!(fitting(Some(36_290 * 1024 * 1024)), [8192, 16384]);
        assert_eq!(fitting(Some(39 * GIGABYTE)), [8192, 16384, 32768]);
        assert_eq!(fitting(Some(9 * GIGABYTE)), [0; 0]);
        assert_eq!(fitting(None), STORAGE_MB);

        let error = ensure_space_for_disk(Some(9 * GIGABYTE), 8192).unwrap_err();
        assert_eq!(error.code(), "not_enough_space");
    }

    #[test]
    fn an_image_can_need_more_memory() {
        let choices = DeviceChoices::new(8 * GIGABYTE, 8);

        let error = choices.check_new(&device(), &image(4096)).unwrap_err();

        assert!(error.to_string().contains("4096 MB"), "{error}");
    }
}
