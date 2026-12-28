//! Creates, starts, stops and deletes devices.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use serde::Serialize;
use tokio::sync::{MutexGuard, watch};

use super::AppState;
use crate::device::profile::{
    DeviceChoices, DeviceProfile, DeviceSettings, NewDevice, ensure_space_for_disk,
};
use crate::device::{DeviceId, DeviceStatus};
use crate::engine::{LaunchConfig, StopMode, VirtualizationBackend};
use crate::errors::EmulatorError;
use crate::image::{AndroidImage, download::ensure_space};
use crate::platform::{self, PlatformInfo};
use crate::resources::disk_use;

const LAST_KEY: &str = "last_device";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceOverview {
    pub devices: Vec<DeviceView>,
    /// The device that was started last, if it still exists.
    pub last: Option<DeviceId>,
    pub choices: DeviceChoices,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceView {
    #[serde(flatten)]
    pub profile: DeviceProfile,
    pub status: DeviceStatus,
    /// For example "Android 14". `None` when the image is gone.
    pub android: Option<String>,
    pub abi: Option<String>,
    pub play_store: bool,
    /// Width and height of Android's screen before it is turned.
    pub size: [u32; 2],
    /// What it takes on this computer's disk. `None` before its first start.
    pub storage_bytes: Option<u64>,
    /// Whether the next start continues where Android was.
    pub saved: bool,
    /// The graphics chip is too old for Android, so the processor draws.
    pub processor_draws: bool,
    /// Why the device cannot start, or why it ended.
    pub problem: Option<String>,
    /// The engine refuses it, or its Android is not on this computer. It stays
    /// in the list, but ThabiPhone brings another phone along.
    #[serde(skip)]
    pub unusable: bool,
}

impl AppState {
    pub async fn devices(&self) -> Result<DeviceOverview, EmulatorError> {
        let profiles = self.database()?.devices()?;
        let images = self.images()?.installed;
        let mut devices = Vec::with_capacity(profiles.len());
        for profile in profiles {
            devices.push(self.view(profile, &images).await?);
        }
        let last = self.database()?.setting(LAST_KEY)?.map(DeviceId);
        Ok(DeviceOverview {
            last: last.filter(|id| devices.iter().any(|device| device.profile.id == *id)),
            devices,
            choices: choices()?.within(self.space_for_disks()),
        })
    }

    /// The device that opens together with ThabiPhone, if the person wants that
    /// and it can start.
    pub async fn device_to_open(&self) -> Option<DeviceId> {
        if self.engine.is_none() || !self.settings().ok()?.start_last_device {
            return None;
        }
        // Problems are shown by the manager window, which opens instead.
        let overview = self.devices().await.ok()?;
        let last = overview.last?;
        let device = overview
            .devices
            .iter()
            .find(|device| device.profile.id == last)?;
        device.problem.is_none().then_some(last)
    }

    pub async fn create_device(
        &self,
        mut device: NewDevice,
    ) -> Result<DeviceOverview, EmulatorError> {
        {
            let _change = self.change_devices().await?;
            choices()?.check_new(&device, &self.usable_image(&device.image_id)?)?;
            ensure_space_for_disk(self.space_for_disks(), device.storage_mb)?;
            device.settings.name = device.settings.name.trim().to_owned();
            let id = self.database()?.add_device(&device)?;
            tracing::info!(device = id.0, ?device, "device created");
        }
        self.devices().await
    }

    pub async fn update_device(
        &self,
        id: &DeviceId,
        mut settings: DeviceSettings,
    ) -> Result<DeviceOverview, EmulatorError> {
        {
            let _change = self.change_devices().await?;
            self.ensure_stopped(id).await?;
            let image_id = self.database()?.device(id)?.device.image_id;
            choices()?.check(&settings, &self.usable_image(&image_id)?)?;
            settings.name = settings.name.trim().to_owned();
            self.database()?.update_device(id, &settings)?;
        }
        self.devices().await
    }

    /// Deletes the device with everything in it.
    pub async fn delete_device(&self, id: &DeviceId) -> Result<DeviceOverview, EmulatorError> {
        {
            let _change = self.change_devices().await?;
            self.ensure_stopped(id).await?;
            // The folder's name comes from the database, never from the caller.
            let id = self.database()?.device(id)?.id;
            let folder = self.device_folder(&id);
            self.database()?.remove_device(&id)?;
            match std::fs::remove_dir_all(&folder) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    let context = format!("Deleting {}", folder.display());
                    return Err(EmulatorError::io(context)(error));
                }
                _ => tracing::info!(device = id.0, "device deleted"),
            }
        }
        self.devices().await
    }

    /// Returns while Android is still booting. The receiver follows it from
    /// there until it has ended.
    pub async fn start_device(
        &self,
        id: &DeviceId,
    ) -> Result<watch::Receiver<DeviceStatus>, EmulatorError> {
        let _change = self.change_devices().await?;
        if self.quitting.load(Ordering::Relaxed) {
            return Err(EmulatorError::Quitting);
        }
        self.attention.set_asleep(false);
        let engine = self.engine()?;
        if let Some(problem) = engine.device_problem(&self.device_folder(id)) {
            return Err(EmulatorError::DeviceRefused(problem));
        }
        let NewDevice {
            image_id,
            storage_mb,
            settings,
        } = self.database()?.device(id)?.device;
        let image = self.usable_image(&image_id)?;
        choices()?.check(&settings, &image)?;

        let (display_width, display_height, display_density) =
            settings.resolution.display(self.desktop_height);
        engine
            .start(&LaunchConfig {
                device_id: id.clone(),
                cpu_cores: settings.cpu_cores,
                memory_mb: settings.memory_mb,
                display_width,
                display_height,
                display_density,
                frame_rate: settings.frame_rate,
                vulkan: settings.vulkan,
                camera: settings.camera,
                microphone: settings.microphone,
                storage_mb,
                system_image: image.folder,
                device_folder: self.device_folder(id),
            })
            .await?;
        self.database()?.set_setting(LAST_KEY, &id.0)?;
        engine.watch(id).await
    }

    /// Returns once Android has ended.
    pub async fn stop_device(&self, id: &DeviceId, mode: StopMode) -> Result<(), EmulatorError> {
        self.hurry(id).await;
        self.recording.end().await;
        self.engine()?.stop(id, mode).await
    }

    pub async fn restart_device(
        &self,
        id: &DeviceId,
    ) -> Result<watch::Receiver<DeviceStatus>, EmulatorError> {
        self.stop_device(id, StopMode::Graceful).await?;
        self.start_device(id).await
    }

    /// Pauses Android while nobody can see it, if the person wants that and
    /// Android has nothing to finish. `false` when it is worth asking again.
    /// `is_hidden` is asked last, because the window may come back meanwhile.
    pub async fn rest_device(
        &self,
        id: &DeviceId,
        is_hidden: impl Fn() -> bool,
    ) -> Result<bool, EmulatorError> {
        let settings = self.settings()?;
        if !settings.pause_when_minimized || self.device_status(id).await? != DeviceStatus::Running
        {
            return Ok(true);
        }
        if self.waits_for_notes(id)? {
            return Ok(true);
        }
        // The tools of a developer would lose a phone that does not answer.
        if settings.developer_mode || self.recording.is_on() || self.applications.is_installing() {
            return Ok(false);
        }
        let engine = self.engine()?;
        // An Android that does not answer now may play as well.
        let is_playing = engine.adb(id).await?.is_playing().await.unwrap_or(true);
        if is_playing || self.applications.is_installing() {
            return Ok(false);
        }
        if !is_hidden() {
            return Ok(true);
        }
        engine.pause(id).await?;
        if !is_hidden() {
            engine.resume(id).await?;
        }
        Ok(true)
    }

    /// Tells also that the person uses Android now.
    pub async fn wake_device(&self, id: &DeviceId) -> Result<(), EmulatorError> {
        self.attention.used();
        self.attention.set_asleep(false);
        if self.device_status(id).await? != DeviceStatus::Paused {
            return Ok(());
        }
        match self.engine()?.resume(id).await {
            // Two clicks can both find it asleep.
            Err(EmulatorError::InvalidTransition {
                from: DeviceStatus::Running,
                ..
            }) => {}
            result => result?,
        }
        self.attention.look_again();
        Ok(())
    }

    /// The device that is running or changing, if any.
    pub async fn active_device(&self) -> Option<DeviceId> {
        self.engine.as_ref()?.active().await
    }

    /// Ends Android because its window closes. It is saved as it is if the
    /// person wants that and it works, and shut down otherwise.
    pub async fn close_active_device(&self) -> Result<(), EmulatorError> {
        match self.can_save().await {
            Ok(false) => {}
            Ok(true) => match self.stop_active_device(StopMode::Save).await {
                Ok(()) => return Ok(()),
                Err(error) => tracing::warn!(%error, "Android is shut down instead"),
            },
            Err(error) => tracing::warn!(%error, "Android cannot be saved"),
        }
        self.stop_active_device(StopMode::Graceful).await
    }

    async fn can_save(&self) -> Result<bool, EmulatorError> {
        let Some(id) = self.active_device().await else {
            return Ok(false);
        };
        if !self.settings()?.continue_android || self.applications.is_installing() {
            return Ok(false);
        }
        let memory = u64::from(self.database()?.device(&id)?.device.settings.memory_mb);
        // The state needs up to this much, and the computer needs the rest.
        ensure_space(&self.devices_folder, memory * 1024 * 1024 * 2)?;
        Ok(true)
    }

    /// Ends Android because ThabiPhone quits. No device can start any more,
    /// unless this fails and ThabiPhone stays open.
    pub async fn stop_active_device(&self, mode: StopMode) -> Result<(), EmulatorError> {
        self.quitting.store(true, Ordering::Relaxed);
        // Waits for a device that is being started at this moment.
        drop(self.device_changes.lock().await);
        let result = match self.active_device().await {
            Some(id) => self.stop_device(&id, mode).await,
            None => Ok(()),
        };
        if result.is_err() {
            self.quitting.store(false, Ordering::Relaxed);
        }
        result
    }

    /// Only the phone window has closed. ThabiPhone goes on, so a device can
    /// start again.
    pub fn allow_starts(&self) {
        self.quitting.store(false, Ordering::Relaxed);
    }

    /// Ends devices that kept running after ThabiPhone itself crashed.
    pub async fn stop_leftovers(&self) {
        // Another ThabiPhone may still be using them.
        if let (Some(engine), Some(_)) = (&self.engine, &self.instance) {
            engine.stop_leftovers(&self.devices_folder).await;
        }
    }

    /// Ends the engine's helpers when ThabiPhone quits.
    pub async fn close_engine(&self) {
        self.leave_tools().await;
        if let (Some(engine), Some(_)) = (&self.engine, &self.instance) {
            engine.close().await;
        }
    }

    pub(super) fn devices_with_image(&self, image_id: &str) -> Result<Vec<String>, EmulatorError> {
        Ok(self
            .database()?
            .devices()?
            .into_iter()
            .filter(|profile| profile.device.image_id == image_id)
            .map(|profile| profile.device.settings.name)
            .collect())
    }

    async fn view(
        &self,
        profile: DeviceProfile,
        images: &[AndroidImage],
    ) -> Result<DeviceView, EmulatorError> {
        let status = self.device_status(&profile.id).await?;
        let failure = match &self.engine {
            Some(engine) => engine.start_failure(&profile.id).await,
            None => None,
        };
        let image = images
            .iter()
            .find(|image| image.id == profile.device.image_id);
        let engine = self.engine.as_ref();
        let refusal =
            engine.and_then(|engine| engine.device_problem(&self.device_folder(&profile.id)));
        let unusable = refusal.is_some()
            || image.is_none_or(|image| {
                engine.is_some_and(|engine| engine.image_problem(image).is_some())
            });
        let problem = refusal.or_else(|| match image {
            None => Some("Its Android image is no longer on this computer.".into()),
            Some(image) => image.problem.clone(),
        });
        let resolution = profile.device.settings.resolution;
        let (width, mut height, _) = resolution.display(self.desktop_height);
        if resolution.is_desktop() {
            height = self.lower(&profile.id).unwrap_or(height);
        }
        Ok(DeviceView {
            size: [width, height],
            processor_draws: engine
                .is_some_and(|engine| engine.draws_with_processor(&self.device_folder(&profile.id))),
            unusable,
            problem: problem.or_else(|| {
                (status == DeviceStatus::Failed).then(|| {
                    let folder = self.device_folder(&profile.id);
                    let folder = folder.display();
                    match failure {
                        Some(reason) => format!(
                            "Android could not start. The engine reported: {reason}. The log is in {folder}."
                        ),
                        None => format!("Android ended unexpectedly. The log is in {folder}."),
                    }
                })
            }),
            android: image.map(|image| image.name.clone()),
            abi: image.map(|image| image.abi.clone()),
            play_store: image.is_some_and(|image| image.play_store),
            storage_bytes: self.storage(&profile.id),
            saved: match &self.engine {
                Some(engine) => {
                    engine
                        .has_saved_state(&self.device_folder(&profile.id))
                        .await
                }
                None => false,
            },
            status,
            profile,
        })
    }

    pub(super) fn space_for_disks(&self) -> Option<u64> {
        platform::free_space_now(&self.devices_folder)
    }

    fn storage(&self, id: &DeviceId) -> Option<u64> {
        let folder = self.device_folder(id);
        if !folder.exists() {
            return None;
        }
        // The list is worth more than this number.
        disk_use(&folder)
            .inspect_err(|error| tracing::warn!(%error, "size of a device unknown"))
            .ok()
    }

    pub(super) async fn device_status(&self, id: &DeviceId) -> Result<DeviceStatus, EmulatorError> {
        let Some(engine) = &self.engine else {
            return Ok(DeviceStatus::Stopped);
        };
        match engine.status(id).await {
            // The engine does not know devices it has not started.
            Err(EmulatorError::DeviceNotRunning) => Ok(DeviceStatus::Stopped),
            status => status,
        }
    }

    /// One change at a time, and only from the ThabiPhone that opened first.
    async fn change_devices(&self) -> Result<MutexGuard<'_, ()>, EmulatorError> {
        if self.instance.is_none() {
            return Err(EmulatorError::AlreadyOpen);
        }
        Ok(self.device_changes.lock().await)
    }

    async fn ensure_stopped(&self, id: &DeviceId) -> Result<(), EmulatorError> {
        if self.device_status(id).await?.is_active() {
            return Err(EmulatorError::DeviceRunning);
        }
        Ok(())
    }

    fn usable_image(&self, id: &str) -> Result<AndroidImage, EmulatorError> {
        let image = self
            .images()?
            .installed
            .into_iter()
            .find(|image| image.id == id)
            .ok_or(EmulatorError::ImageNotFound)?;
        match image.problem {
            Some(problem) => Err(EmulatorError::InvalidImage(problem)),
            None => Ok(image),
        }
    }

    pub(super) fn engine(&self) -> Result<&Arc<dyn VirtualizationBackend>, EmulatorError> {
        self.engine.as_ref().ok_or(EmulatorError::EngineNotFound)
    }

    pub(super) fn device_folder(&self, id: &DeviceId) -> PathBuf {
        self.devices_folder.join(&id.0)
    }
}

pub(super) fn choices() -> Result<DeviceChoices, EmulatorError> {
    let host = PlatformInfo::detect()?;
    Ok(DeviceChoices::new(host.total_memory_bytes, host.cpu_cores))
}
