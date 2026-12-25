//! New notifications of Android on this computer. Off until the person wants
//! it, and then for the apps that they choose.

use super::AppState;
use crate::adb::notes::shown;
use crate::config::NoteSettings;
use crate::device::{DeviceId, DeviceStatus};
use crate::errors::EmulatorError;
use crate::platform;

/// There while the home app may read notifications, with the apps it was told.
const ALLOWED: &str = "notes";
/// Between the parts of what a click opens. No name of Android has it.
const BETWEEN: char = '|';

impl AppState {
    pub fn note_settings(&self) -> Result<NoteSettings, EmulatorError> {
        NoteSettings::load(&*self.database()?)
    }

    pub fn save_note_settings(&self, settings: &NoteSettings) -> Result<(), EmulatorError> {
        settings.save(&*self.database()?)?;
        tracing::info!(on = settings.on, "notifications of Android");
        self.look_again();
        Ok(())
    }

    /// Asks macOS for its permission first, when they are switched on. A phone
    /// that does not run now learns it at its next start.
    pub async fn choose_notes(&self, settings: &NoteSettings) -> Result<(), EmulatorError> {
        let before = self.note_settings()?;
        if settings.on && !before.on {
            platform::notes::allow().await?;
        }
        self.save_note_settings(settings)?;
        if before.on && !settings.on {
            platform::notes::clear();
        }
        let Some(id) = self.active_device().await else {
            return Ok(());
        };
        match self.device_status(&id).await? {
            DeviceStatus::Running => {}
            DeviceStatus::Paused => self.wake_device(&id).await?,
            _ => return Ok(()),
        }
        self.tell_about_notes(&id).await
    }

    /// Android gets to know what the person wants. Usually it does already.
    pub async fn tell_about_notes(&self, id: &DeviceId) -> Result<(), EmulatorError> {
        if !self.is_desktop(id)? {
            return Ok(());
        }
        let settings = self.note_settings()?;
        let wanted = settings.on.then(|| settings.apps.join(" "));
        let file = self.device_folder(id).join(ALLOWED);
        if std::fs::read_to_string(&file).ok() == wanted {
            return Ok(());
        }
        let adb = self.engine()?.adb(id).await?;
        match wanted {
            Some(apps) => {
                // Written first, so that a failure in between is still undone.
                std::fs::write(&file, "?")
                    .map_err(EmulatorError::io(format!("Writing {}", file.display())))?;
                adb.allow_notes(&settings.apps).await?;
                std::fs::write(&file, apps)
                    .map_err(EmulatorError::io(format!("Writing {}", file.display())))
            }
            None => {
                adb.refuse_notes().await?;
                std::fs::remove_file(&file)
                    .map_err(EmulatorError::io(format!("Deleting {}", file.display())))
            }
        }
    }

    /// The home app is gone, and its permission with it.
    pub(super) fn forget_notes(&self, id: &DeviceId) {
        let _ = std::fs::remove_file(self.device_folder(id).join(ALLOWED));
    }

    /// Whether a message has to arrive while nobody uses Android.
    pub(super) fn waits_for_notes(&self, id: &DeviceId) -> Result<bool, EmulatorError> {
        let settings = self.note_settings()?;
        Ok(settings.on && !settings.apps.is_empty() && self.is_desktop(id)?)
    }

    /// Reads the new ones once and shows them.
    pub async fn show_notes(&self, id: &DeviceId) -> Result<(), EmulatorError> {
        let settings = self.note_settings()?;
        if !settings.on {
            return Ok(());
        }
        for note in self.engine()?.adb(id).await?.take_notes().await? {
            let Some(shown) = shown(&note, &settings.apps) else {
                continue;
            };
            let activity = note.activity.as_deref().unwrap_or_default();
            let (package, number) = (&note.package, note.number);
            let target = format!(
                "{}{BETWEEN}{package}{BETWEEN}{activity}{BETWEEN}{number}",
                id.0
            );
            platform::notes::show(&target, &note.app, shown.title, shown.text)?;
        }
        Ok(())
    }

    /// Opens the app whose notification was clicked.
    pub async fn open_note(&self, id: &DeviceId, target: &str) -> Result<(), EmulatorError> {
        let mut parts = target.split(BETWEEN).skip(1);
        let (Some(package), Some(activity)) = (parts.next(), parts.next()) else {
            return Ok(());
        };
        if activity.is_empty() {
            return Ok(());
        }
        self.come_back().await;
        self.open_window(id, package, activity).await
    }
}

/// The phone that a notification came from.
pub fn device_of(target: &str) -> Option<DeviceId> {
    let (id, _) = target.split_once(BETWEEN)?;
    Some(DeviceId(id.to_owned()))
}
