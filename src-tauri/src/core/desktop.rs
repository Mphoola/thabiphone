//! A device in the shape of a desktop.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{MutexGuard, PoisonError};

use tokio::sync::mpsc;

use super::AppState;
use crate::adb::closing::Happening;
use crate::adb::desktop::{Launchable, Place};
use crate::adb::wallpaper::{Light, Wallpaper};
use crate::adb::windows::{Bounds, Change, Window};
use crate::device::DeviceId;
use crate::device::profile::DESKTOP_WIDTH;
use crate::errors::EmulatorError;

/// Tells which home app the Android of a device has.
const MARKER: &str = "desktop";
/// A copy of what the desktop shows. The start screen needs it before Android runs.
const WALLPAPER: &str = "wallpaper";

/// How high the desktop is, while that is less than it could be. Android
/// remembers it too, over every kind of start.
const HEIGHT: &str = "height";
/// There while the person wants a keyboard on the screen.
const KEYBOARD: &str = "keyboard";
/// What Android has been told about it.
const KEYBOARD_DONE: &str = "keyboard-done";
/// A flatter desktop would have no room for a window.
const LOWEST: u32 = 560;
/// Not worth a change, in rows.
const NEARLY: u32 = 4;

impl AppState {
    /// Gives a desktop the shape of the window that shows it, so that nothing is
    /// left at its sides. Answers with its new size.
    pub async fn shape_desktop(
        &self,
        id: &DeviceId,
        width: f64,
        height: f64,
    ) -> Result<[u32; 2], EmulatorError> {
        let whole = self.desktop_height;
        let height = height_for(width, height, whole);
        let adb = self.engine()?.adb(id).await?;
        adb.set_height(DESKTOP_WIDTH, height, whole).await?;
        let file = self.device_folder(id).join(HEIGHT);
        if height < whole {
            std::fs::write(&file, height.to_string())
                .map_err(EmulatorError::io(format!("Writing {}", file.display())))?;
        } else {
            let _ = std::fs::remove_file(&file);
        }
        self.lowered().insert(id.clone(), height);
        Ok([DESKTOP_WIDTH, height])
    }

    /// The height of a desktop that does not have its full one now.
    pub(super) fn lower(&self, id: &DeviceId) -> Option<u32> {
        let height = *self.lowered().entry(id.clone()).or_insert_with(|| {
            (std::fs::read_to_string(self.device_folder(id).join(HEIGHT)).ok())
                .and_then(|text| text.trim().parse().ok())
                .unwrap_or(self.desktop_height)
        });
        (LOWEST..self.desktop_height)
            .contains(&height)
            .then_some(height)
    }

    fn lowered(&self) -> MutexGuard<'_, HashMap<DeviceId, u32>> {
        self.lower.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn is_desktop(&self, id: &DeviceId) -> Result<bool, EmulatorError> {
        Ok((self.database()?.device(id)?.device.settings.resolution).is_desktop())
    }

    /// Gives Android what the person wants of it, once it runs. Usually there is
    /// nothing to do.
    pub async fn prepare(&self, id: &DeviceId) -> Result<(), EmulatorError> {
        self.prepare_desktop(id).await?;
        let shown = self.is_keyboard_shown(id);
        if std::fs::read_to_string(self.device_folder(id).join(KEYBOARD_DONE)).ok()
            == Some(self.keyboard_state(id, shown)?)
        {
            return Ok(());
        }
        self.show_keyboard(id, shown).await
    }

    /// Whether Android shows its keyboard on the screen. It does not until the
    /// person wants it.
    pub fn is_keyboard_shown(&self, id: &DeviceId) -> bool {
        self.device_folder(id).join(KEYBOARD).exists()
    }

    pub async fn show_keyboard(&self, id: &DeviceId, shown: bool) -> Result<(), EmulatorError> {
        let desktop = self.is_desktop(id)?;
        let adb = self.engine()?.adb(id).await?;
        adb.show_keyboard(shown, desktop).await?;
        let folder = self.device_folder(id);
        let wish = folder.join(KEYBOARD);
        if shown {
            std::fs::write(&wish, "")
                .map_err(EmulatorError::io(format!("Writing {}", wish.display())))?;
        } else if wish.exists() {
            std::fs::remove_file(&wish)
                .map_err(EmulatorError::io(format!("Deleting {}", wish.display())))?;
        }
        let done = folder.join(KEYBOARD_DONE);
        std::fs::write(&done, self.keyboard_state(id, shown)?)
            .map_err(EmulatorError::io(format!("Writing {}", done.display())))
    }

    /// Another home app or another shape needs it to be done again.
    fn keyboard_state(&self, id: &DeviceId, shown: bool) -> Result<String, EmulatorError> {
        let home = std::fs::read_to_string(self.device_folder(id).join(MARKER)).unwrap_or_default();
        Ok(format!("{shown} {} {home}", self.is_desktop(id)?))
    }

    /// Gives Android the home screen that fits the device's shape. Only the
    /// first start after a change takes the time of another start.
    async fn prepare_desktop(&self, id: &DeviceId) -> Result<(), EmulatorError> {
        let marker = self.device_folder(id).join(MARKER);
        let present = std::fs::read_to_string(&marker).ok();
        if !self.is_desktop(id)? {
            if present.is_some() {
                self.engine()?.adb(id).await?.undo_desktop().await?;
                let _ = std::fs::remove_file(self.device_folder(id).join(HEIGHT));
                self.lowered().remove(id);
                self.forget_notes(id);
                std::fs::remove_file(&marker)
                    .map_err(EmulatorError::io(format!("Deleting {}", marker.display())))?;
                tracing::info!(device = id.0, "the desktop is a phone again");
            }
            return Ok(());
        }
        let home = self.home_app()?;
        let version = version(home)?;
        if present.as_deref() == Some(version.as_str()) {
            return Ok(());
        }
        let adb = self.engine()?.adb(id).await?;
        match present {
            Some(_) => adb.update_desktop(home).await?,
            None => adb.make_desktop(home).await?,
        }
        adb.write_disk().await?;
        // Made by the home app from before, if there is one.
        let _ = std::fs::remove_file(self.device_folder(id).join(WALLPAPER));
        std::fs::write(&marker, version)
            .map_err(EmulatorError::io(format!("Writing {}", marker.display())))?;
        tracing::info!(device = id.0, "the device is a desktop");
        Ok(())
    }

    fn home_app(&self) -> Result<&PathBuf, EmulatorError> {
        self.home_app.as_ref().ok_or_else(|| {
            EmulatorError::Engine("ThabiPhone's desktop is missing in this installation".into())
        })
    }

    pub async fn launchables(&self, id: &DeviceId) -> Result<Vec<Launchable>, EmulatorError> {
        let adb = self.engine()?.adb(id).await?;
        let list = adb.launchables().await;
        if list.is_err() && self.is_desktop(id)? && adb.has_lost_home().await? {
            self.repair_desktop(id).await?;
            return adb.launchables().await;
        }
        list
    }

    /// Makes the desktop again. Only the first one who asks does it.
    async fn repair_desktop(&self, id: &DeviceId) -> Result<(), EmulatorError> {
        if std::fs::remove_file(self.device_folder(id).join(MARKER)).is_err() {
            return Ok(());
        }
        tracing::warn!(device = id.0, "Android has lost the home app");
        self.forget_notes(id);
        self.prepare_desktop(id).await
    }

    /// Keeps an app on the desktop or in the dock, or takes it away there.
    pub async fn keep_app(
        &self,
        id: &DeviceId,
        package: &str,
        place: Place,
        kept: bool,
    ) -> Result<(), EmulatorError> {
        self.engine()?
            .adb(id)
            .await?
            .keep(package, place, kept)
            .await
    }

    pub async fn arrange_dock(
        &self,
        id: &DeviceId,
        packages: &[String],
    ) -> Result<(), EmulatorError> {
        self.engine()?.adb(id).await?.arrange_dock(packages).await
    }

    pub async fn close_app(&self, id: &DeviceId, package: &str) -> Result<(), EmulatorError> {
        self.engine()?.adb(id).await?.close_app(package).await
    }

    /// Returns how many bytes became free inside Android.
    pub async fn free_memory(&self, id: &DeviceId) -> Result<u64, EmulatorError> {
        self.engine()?.adb(id).await?.free_memory().await
    }

    pub async fn close_all_apps(&self, id: &DeviceId) -> Result<(), EmulatorError> {
        self.engine()?.adb(id).await?.close_all().await
    }

    pub async fn open_windows(&self, id: &DeviceId) -> Result<Vec<Window>, EmulatorError> {
        self.engine()?.adb(id).await?.windows_and_back().await
    }

    /// Lets go of every app that is closed with the X of its window meanwhile.
    pub async fn happenings(
        &self,
        id: &DeviceId,
    ) -> Result<mpsc::Receiver<Happening>, EmulatorError> {
        self.engine()?.adb(id).await?.happenings().await
    }

    /// What the desktop showed last. Android need not run for it.
    pub fn wallpaper(&self, id: &DeviceId) -> Option<Wallpaper> {
        Wallpaper::read(&std::fs::read(self.device_folder(id).join(WALLPAPER)).ok()?)
    }

    pub fn has_wallpaper(&self, id: &DeviceId) -> bool {
        self.device_folder(id).join(WALLPAPER).exists()
    }

    /// Copies what the desktop shows now. Only the start screen needs it, so a
    /// failure is no problem of the person's.
    pub async fn copy_wallpaper(&self, id: &DeviceId) {
        let copied = async {
            let copy = self.engine()?.adb(id).await?.wallpaper().await?;
            let file = self.device_folder(id).join(WALLPAPER);
            std::fs::write(&file, copy)
                .map_err(EmulatorError::io(format!("Writing {}", file.display())))
        };
        if let Err(error) = copied.await {
            tracing::warn!(%error, "the wallpaper is not copied");
        }
    }

    pub async fn set_lake(&self, id: &DeviceId, light: Light) -> Result<(), EmulatorError> {
        self.engine()?.adb(id).await?.set_lake(light).await
    }

    /// Makes a picture of this computer Android's own wallpaper.
    pub async fn set_wallpaper(&self, id: &DeviceId, picture: &Path) -> Result<(), EmulatorError> {
        self.engine()?.adb(id).await?.set_wallpaper(picture).await
    }

    pub async fn set_photo(&self, id: &DeviceId, name: &str) -> Result<(), EmulatorError> {
        let file = self.photos.as_ref().and_then(|folder| photo(folder, name));
        let file = file.ok_or_else(|| {
            EmulatorError::Engine("This photo is missing in this installation".into())
        })?;
        self.set_wallpaper(id, &file).await
    }

    pub async fn more_wallpapers(&self, id: &DeviceId) -> Result<(), EmulatorError> {
        self.engine()?.adb(id).await?.more_wallpapers().await
    }

    pub async fn is_online(&self, id: &DeviceId) -> Result<bool, EmulatorError> {
        self.engine()?.adb(id).await?.is_online().await
    }

    pub async fn show_network(&self, id: &DeviceId) -> Result<(), EmulatorError> {
        self.engine()?.adb(id).await?.show_network().await
    }

    pub async fn stays_upright(&self, id: &DeviceId, task: u32) -> Result<bool, EmulatorError> {
        self.engine()?.adb(id).await?.stays_upright(task).await
    }

    pub async fn is_busy(&self, id: &DeviceId) -> Result<bool, EmulatorError> {
        self.engine()?.adb(id).await?.is_busy().await
    }

    pub async fn refresh_window(
        &self,
        id: &DeviceId,
        task: u32,
        activity: &str,
    ) -> Result<bool, EmulatorError> {
        (self.engine()?.adb(id).await?)
            .refresh_window(task, activity)
            .await
    }

    pub async fn bring_back(
        &self,
        id: &DeviceId,
        package: &str,
        activity: &str,
        framed: bool,
    ) -> Result<(), EmulatorError> {
        (self.engine()?.adb(id).await?)
            .bring_back(package, activity, framed)
            .await
    }

    pub async fn fit_window(
        &self,
        id: &DeviceId,
        task: u32,
        activity: &str,
    ) -> Result<(), EmulatorError> {
        (self.engine()?.adb(id).await?)
            .fit_window(task, activity)
            .await
    }

    pub async fn show_notifications(&self, id: &DeviceId) -> Result<(), EmulatorError> {
        self.engine()?.adb(id).await?.show_notifications().await
    }

    /// Opens an app in a window, or brings its window to the front.
    pub async fn open_window(
        &self,
        id: &DeviceId,
        package: &str,
        activity: &str,
    ) -> Result<(), EmulatorError> {
        let adb = self.engine()?.adb(id).await?;
        let open = adb.windows().await?;
        let place = match open.iter().find(|window| window.package == package) {
            // An open window stays as it is.
            Some(window) if window.maximized => {
                return adb.show_whole(window, package, activity).await;
            }
            Some(window) => window.bounds,
            None => return adb.open_new(package, activity, None).await,
        };
        adb.open_in(package, activity, place).await
    }

    /// Without bounds, a window comes back to a place for a new one.
    pub async fn restore_window(
        &self,
        id: &DeviceId,
        task: u32,
        activity: Option<&str>,
        bounds: Option<Bounds>,
    ) -> Result<(), EmulatorError> {
        let bounds = match bounds {
            Some(bounds) => bounds,
            None => self.usual_place(id)?,
        };
        self.change_window(id, task, activity, Change::Restore { bounds })
            .await
    }

    pub async fn change_window(
        &self,
        id: &DeviceId,
        task: u32,
        activity: Option<&str>,
        change: Change,
    ) -> Result<(), EmulatorError> {
        self.engine()?
            .adb(id)
            .await?
            .change_window(task, activity, change)
            .await
    }

    /// Each window lies a little beside the one before.
    fn usual_place(&self, id: &DeviceId) -> Result<Bounds, EmulatorError> {
        let (width, height, _) =
            (self.database()?.device(id)?.device.settings.resolution).display(self.desktop_height);
        let (width, height) = (width as i32, height as i32);
        let left = width * 22 / 100;
        let top = height * 6 / 100;
        Ok([left, top, left + width * 40 / 100, top + height * 74 / 100])
    }
}

/// So high is a desktop in a window of this shape. A window that is higher than
/// Android's screen keeps something above and below.
fn height_for(width: f64, height: f64, whole: u32) -> u32 {
    let height = f64::from(DESKTOP_WIDTH) * height / width;
    if !height.is_finite() || height >= f64::from(whole - NEARLY) {
        return whole;
    }
    // Even, so that the strips above and below are whole rows.
    ((height / 2.0).round() as u32 * 2).max(LOWEST)
}

/// Changes with every other home app.
/// The name comes from the window, so it must stay a name.
fn photo(folder: &Path, name: &str) -> Option<PathBuf> {
    let is_name = name
        .chars()
        .all(|one| one.is_ascii_lowercase() || one == '-');
    let file = folder.join(format!("{name}.webp"));
    (is_name && file.is_file()).then_some(file)
}

fn version(home: &Path) -> Result<String, EmulatorError> {
    let content =
        std::fs::read(home).map_err(EmulatorError::io(format!("Reading {}", home.display())))?;
    let mut hasher = DefaultHasher::new();
    content.hash(&mut hasher);
    Ok(format!("{:016x}", hasher.finish()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_photo_is_known_by_its_name_only() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("photos");
        assert!(photo(&folder, "golden-lake").is_some());
        assert_eq!(photo(&folder, "unknown"), None);
        assert_eq!(photo(&folder, "../photos/golden-lake"), None);
    }

    #[test]
    fn a_desktop_takes_the_shape_of_its_window() {
        // The full screen, a normal window, a maximized one, and odd ones.
        assert_eq!(height_for(1470.0, 882.0, 960), 960);
        assert_eq!(height_for(1249.0, 749.0, 960), 960);
        assert_eq!(height_for(1470.0, 801.0, 960), 872);
        assert_eq!(height_for(1470.0, 1200.0, 960), 960);
        assert_eq!(height_for(1470.0, 100.0, 960), LOWEST);
        assert_eq!(height_for(0.0, 0.0, 960), 960);
    }
}
