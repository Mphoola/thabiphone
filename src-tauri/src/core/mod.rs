//! Application state shared by all commands.

pub mod applications;
pub mod attention;
pub mod awake;
pub mod desktop;
pub mod developer;
pub mod devices;
pub mod files;
pub mod first_phone;
pub mod images;
pub mod lock;
pub mod logging;
pub mod notes;
pub mod power;
pub mod recording;
pub mod resources;
pub mod screen;
#[cfg(unix)]
pub mod shared;

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::config::AppSettings;
use crate::device::DeviceId;
use crate::device::profile::DESKTOP_HEIGHT;
use crate::engine::{EngineStatus, VirtualizationBackend};
use crate::errors::EmulatorError;
use crate::image::library::ImageLibrary;
use crate::storage::Database;

pub struct AppState {
    /// Holds the reason when the database cannot be opened, so the window
    /// still appears and can explain the problem.
    database: Result<Mutex<Database>, EmulatorError>,
    engine: Option<Arc<dyn VirtualizationBackend>>,
    images: ImageLibrary,
    devices_folder: PathBuf,
    /// Held while a device is created, changed, started or deleted.
    device_changes: tokio::sync::Mutex<()>,
    /// The lock that shows this is the only ThabiPhone using the devices.
    instance: Option<File>,
    quitting: AtomicBool,
    /// The screen that the window shows now.
    screen: Mutex<Option<screen::Shown>>,
    applications: applications::Applications,
    developer: developer::Developer,
    attention: attention::Attention,
    recording: recording::Recording,
    #[cfg(unix)]
    shared: shared::Shared,
    /// Created with the first reading.
    gauge: tokio::sync::Mutex<Option<crate::resources::gauge::Gauge>>,
    /// The app that shows the desktop inside Android.
    home_app: Option<PathBuf>,
    /// The folder of the photos that can become a wallpaper.
    photos: Option<PathBuf>,
    desktop_height: u32,
    /// How high each desktop is now, if that is less than it could be.
    lower: Mutex<HashMap<DeviceId, u32>>,
}

impl AppState {
    pub fn new(
        database_path: &Path,
        engine: Option<Arc<dyn VirtualizationBackend>>,
        images: ImageLibrary,
        devices_folder: PathBuf,
    ) -> Self {
        let database = Database::open(database_path).map(Mutex::new);
        if let Err(error) = &database {
            tracing::error!(%error, path = %database_path.display(), "database unavailable");
        }
        Self {
            database,
            engine,
            images,
            device_changes: Default::default(),
            instance: lock(&devices_folder),
            devices_folder,
            quitting: AtomicBool::new(false),
            screen: Mutex::new(None),
            applications: Default::default(),
            developer: Default::default(),
            attention: Default::default(),
            recording: Default::default(),
            #[cfg(unix)]
            shared: Default::default(),
            gauge: Default::default(),
            home_app: None,
            photos: None,
            desktop_height: DESKTOP_HEIGHT,
            lower: Default::default(),
        }
    }

    pub fn with_home_app(mut self, home_app: Option<PathBuf>) -> Self {
        self.home_app = home_app;
        self
    }

    pub fn with_photos(mut self, photos: Option<PathBuf>) -> Self {
        self.photos = photos;
        self
    }

    /// The most that a desktop can have. It stays the same while ThabiPhone is
    /// open, because a running Android cannot get a larger screen.
    pub fn with_desktop_height(mut self, height: u32) -> Self {
        self.desktop_height = height;
        self
    }

    pub fn desktop_height(&self) -> u32 {
        self.desktop_height
    }

    pub fn settings(&self) -> Result<AppSettings, EmulatorError> {
        AppSettings::load(&*self.database()?)
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), EmulatorError> {
        settings.save(&*self.database()?)?;
        tracing::info!(?settings, "settings saved");
        self.developer.look_again();
        self.look_again();
        Ok(())
    }

    pub async fn engine_status(&self) -> Result<EngineStatus, EmulatorError> {
        EngineStatus::of(self.engine.as_deref()).await
    }

    fn database(&self) -> Result<MutexGuard<'_, Database>, EmulatorError> {
        match &self.database {
            // A panic elsewhere cannot leave SQLite half-written, so the
            // connection stays usable.
            Ok(database) => Ok(database.lock().unwrap_or_else(PoisonError::into_inner)),
            Err(EmulatorError::StorageTooNew { found, supported }) => {
                Err(EmulatorError::StorageTooNew {
                    found: *found,
                    supported: *supported,
                })
            }
            Err(error) => Err(EmulatorError::StorageUnavailable(error.to_string())),
        }
    }
}

/// `None` when another ThabiPhone holds the lock. The system frees it when the
/// app ends, however it ends.
fn lock(devices_folder: &Path) -> Option<File> {
    let locked = std::fs::create_dir_all(devices_folder)
        .and_then(|()| File::create(devices_folder.join(".lock")))
        .and_then(|file| Ok(file.try_lock().map(|()| file)?));
    locked
        .inspect_err(|error| tracing::error!(%error, "devices cannot be locked"))
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unusable_database_becomes_a_readable_error() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("thabiphone.db");
        std::fs::write(&path, "this is not a database").unwrap();

        let error = AppState::new(
            &path,
            None,
            ImageLibrary::new(folder.path().into(), None, vec![]),
            folder.path().join("devices"),
        )
        .settings()
        .unwrap_err();

        assert_eq!(error.code(), "storage_unavailable");
    }
}
