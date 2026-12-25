//! Application settings and their validation.

use std::str::FromStr;

use serde::Serialize;

use crate::apk::is_package_name;
use crate::errors::EmulatorError;
use crate::storage::Database;

const THEME_KEY: &str = "theme";
const START_KEY: &str = "start_last_device";
const CONTINUE_KEY: &str = "continue_android";
const PAUSE_KEY: &str = "pause_when_minimized";
const DEVELOPER_KEY: &str = "developer_mode";
const ECO_KEY: &str = "eco_mode";
const SHARED_KEY: &str = "shared_folder";
const NOTES_KEY: &str = "notifications";
const NOTE_APPS_KEY: &str = "notification_apps";
const SLEEP_KEY: &str = "sleep_after_minutes";
/// What the person can choose. 0 is never.
const SLEEP_CHOICES: [u8; 4] = [0, 5, 10, 30];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    /// The window theme, where `None` follows the operating system.
    pub fn for_window(self) -> Option<tauri::Theme> {
        match self {
            Self::System => None,
            Self::Light => Some(tauri::Theme::Light),
            Self::Dark => Some(tauri::Theme::Dark),
        }
    }
}

impl FromStr for Theme {
    type Err = EmulatorError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "system" => Ok(Self::System),
            "light" => Ok(Self::Light),
            "dark" => Ok(Self::Dark),
            _ => Err(EmulatorError::InvalidSetting {
                key: THEME_KEY,
                value: value.to_owned(),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: Theme,
    /// Whether opening ThabiPhone starts the device that was used last.
    pub start_last_device: bool,
    /// Whether Android rests while nobody can see its window. Its sound and
    /// downloads rest too, so the person has to want this.
    pub pause_when_minimized: bool,
    /// Whether closing ThabiPhone saves Android as it is, and does not shut it
    /// down. The state takes disk space.
    pub continue_android: bool,
    /// Whether other Android tools on this computer can control the running
    /// device.
    pub developer_mode: bool,
    /// Whether Android runs on the computer's economical cores while the
    /// person works in another app.
    pub eco_mode: bool,
    /// After how long without use Android pauses. 0 is never.
    pub sleep_after_minutes: u8,
    /// Whether a folder of the computer and one of Android have the same files.
    pub shared_folder: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            start_last_device: true,
            pause_when_minimized: false,
            continue_android: true,
            developer_mode: false,
            eco_mode: true,
            sleep_after_minutes: 10,
            shared_folder: false,
        }
    }
}

impl AppSettings {
    /// Refuses a time that the interface does not offer.
    pub fn check(self) -> Result<Self, EmulatorError> {
        if SLEEP_CHOICES.contains(&self.sleep_after_minutes) {
            return Ok(self);
        }
        Err(EmulatorError::InvalidSetting {
            key: SLEEP_KEY,
            value: self.sleep_after_minutes.to_string(),
        })
    }

    pub fn load(database: &Database) -> Result<Self, EmulatorError> {
        let theme = match database.setting(THEME_KEY)? {
            Some(value) => value.parse()?,
            None => Theme::default(),
        };
        let usual = Self::default();
        Ok(Self {
            theme,
            start_last_device: load(database, START_KEY, usual.start_last_device)?,
            pause_when_minimized: load(database, PAUSE_KEY, usual.pause_when_minimized)?,
            continue_android: load(database, CONTINUE_KEY, usual.continue_android)?,
            developer_mode: load(database, DEVELOPER_KEY, usual.developer_mode)?,
            eco_mode: load(database, ECO_KEY, usual.eco_mode)?,
            sleep_after_minutes: load(database, SLEEP_KEY, usual.sleep_after_minutes)?,
            shared_folder: load(database, SHARED_KEY, usual.shared_folder)?,
        })
    }

    pub fn save(&self, database: &Database) -> Result<(), EmulatorError> {
        database.set_setting(THEME_KEY, self.theme.as_str())?;
        database.set_setting(START_KEY, &self.start_last_device.to_string())?;
        database.set_setting(PAUSE_KEY, &self.pause_when_minimized.to_string())?;
        database.set_setting(CONTINUE_KEY, &self.continue_android.to_string())?;
        database.set_setting(DEVELOPER_KEY, &self.developer_mode.to_string())?;
        database.set_setting(ECO_KEY, &self.eco_mode.to_string())?;
        database.set_setting(SHARED_KEY, &self.shared_folder.to_string())?;
        database.set_setting(SLEEP_KEY, &self.sleep_after_minutes.to_string())
    }
}

/// Which apps of Android show their notifications on this computer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct NoteSettings {
    pub on: bool,
    /// Their package names. They stay while it is off.
    pub apps: Vec<String>,
}

impl NoteSettings {
    pub fn check(self) -> Result<Self, EmulatorError> {
        let wrong = self
            .apps
            .iter()
            .find(|name| !is_package_name(name))
            .cloned();
        match wrong {
            None => Ok(self),
            Some(value) => Err(EmulatorError::InvalidSetting {
                key: NOTE_APPS_KEY,
                value,
            }),
        }
    }

    pub fn load(database: &Database) -> Result<Self, EmulatorError> {
        let apps = database.setting(NOTE_APPS_KEY)?.unwrap_or_default();
        Ok(Self {
            on: load(database, NOTES_KEY, false)?,
            apps: apps.split_whitespace().map(str::to_owned).collect(),
        })
    }

    pub fn save(&self, database: &Database) -> Result<(), EmulatorError> {
        database.set_setting(NOTE_APPS_KEY, &self.apps.join(" "))?;
        database.set_setting(NOTES_KEY, &self.on.to_string())
    }
}

fn load<T: FromStr>(database: &Database, key: &'static str, usual: T) -> Result<T, EmulatorError> {
    match database.setting(key)? {
        None => Ok(usual),
        Some(value) => value
            .parse()
            .map_err(|_| EmulatorError::InvalidSetting { key, value }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn database() -> (tempfile::TempDir, Database) {
        let folder = tempfile::tempdir().unwrap();
        let database = Database::open(&folder.path().join("test.db")).unwrap();
        (folder, database)
    }

    #[test]
    fn a_new_installation_follows_the_system_theme() {
        let (_folder, database) = database();

        assert_eq!(AppSettings::load(&database).unwrap().theme, Theme::System);
    }

    #[test]
    fn every_theme_can_be_saved_and_loaded() {
        let (_folder, database) = database();

        for theme in [Theme::Dark, Theme::Light, Theme::System] {
            let settings = AppSettings {
                theme,
                start_last_device: theme == Theme::Dark,
                pause_when_minimized: theme == Theme::Light,
                continue_android: theme == Theme::System,
                developer_mode: theme == Theme::Dark,
                eco_mode: theme == Theme::Light,
                sleep_after_minutes: if theme == Theme::Dark { 0 } else { 30 },
                shared_folder: theme == Theme::System,
            };
            settings.save(&database).unwrap();
            assert_eq!(AppSettings::load(&database).unwrap(), settings);
        }
    }

    #[test]
    fn a_damaged_stored_value_is_reported_not_hidden() {
        let (_folder, database) = database();
        database.set_setting(THEME_KEY, "purple").unwrap();

        let error = AppSettings::load(&database).unwrap_err();

        assert_eq!(error.code(), "invalid_setting");

        database.set_setting(THEME_KEY, "dark").unwrap();
        database.set_setting(PAUSE_KEY, "maybe").unwrap();
        let error = AppSettings::load(&database).unwrap_err();
        assert!(error.to_string().contains("maybe"), "{error}");
    }

    #[test]
    fn notifications_are_off_until_somebody_chooses_them() {
        let (_folder, database) = database();
        let none = NoteSettings::load(&database).unwrap();
        assert_eq!((none.on, none.apps.len()), (false, 0));

        let chosen = NoteSettings {
            on: true,
            apps: vec!["org.chat".into(), "org.mail".into()],
        };
        chosen.save(&database).unwrap();
        assert_eq!(NoteSettings::load(&database).unwrap(), chosen);

        let wrong = NoteSettings {
            on: true,
            apps: vec!["a; reboot".into()],
        };
        assert_eq!(wrong.check().unwrap_err().code(), "invalid_setting");
    }

    #[test]
    fn only_the_offered_times_are_taken() {
        let after = |sleep_after_minutes| AppSettings {
            sleep_after_minutes,
            ..Default::default()
        };
        assert!(after(0).check().is_ok());
        assert!(after(30).check().is_ok());
        assert_eq!(after(7).check().unwrap_err().code(), "invalid_setting");
    }
}
