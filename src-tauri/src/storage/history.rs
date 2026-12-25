//! What was installed on each device and removed from it.

use rusqlite::params;
use serde::Serialize;

use super::Database;
use crate::apk::AppInfo;
use crate::device::DeviceId;
use crate::errors::EmulatorError;

const NEWEST: u32 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Installed,
    Removed,
}

/// One line of the history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub id: i64,
    /// `installed` or `removed`.
    pub action: String,
    pub package: String,
    pub name: String,
    pub version: Option<String>,
    pub version_code: u64,
    /// Seconds since 1970.
    pub time: i64,
}

impl Database {
    /// The newest event comes first.
    pub fn history(&self, id: &DeviceId) -> Result<Vec<Event>, EmulatorError> {
        let mut statement = self.connection.prepare(
            "SELECT id, action, package, name, version, version_code, time
             FROM history WHERE device_id = ?1 ORDER BY id DESC LIMIT ?2",
        )?;
        let events = statement.query_map(params![id.0, NEWEST], |row| {
            Ok(Event {
                id: row.get(0)?,
                action: row.get(1)?,
                package: row.get(2)?,
                name: row.get(3)?,
                version: row.get(4)?,
                // SQLite has no unsigned numbers.
                version_code: row.get::<_, i64>(5)? as u64,
                time: row.get(6)?,
            })
        })?;
        Ok(events.collect::<Result<_, _>>()?)
    }

    pub fn add_event(
        &self,
        id: &DeviceId,
        action: Action,
        app: &AppInfo,
    ) -> Result<(), EmulatorError> {
        let action = match action {
            Action::Installed => "installed",
            Action::Removed => "removed",
        };
        self.connection.execute(
            "INSERT INTO history (device_id, action, package, name, version, version_code)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                id.0,
                action,
                app.package,
                app.name,
                app.version,
                app.version_code as i64
            ],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::profile::{DeviceSettings, NewDevice, Resolution};

    #[test]
    fn the_history_ends_with_its_device() {
        let folder = tempfile::tempdir().unwrap();
        let database = Database::open(&folder.path().join("thabiphone.db")).unwrap();
        let device = NewDevice {
            image_id: "image".into(),
            storage_mb: 8192,
            settings: DeviceSettings {
                name: "One".into(),
                memory_mb: 2048,
                cpu_cores: 2,
                resolution: Resolution::Hd,
                frame_rate: 30,
                vulkan: false,
                camera: false,
                microphone: false,
            },
        };
        let (one, two) = (
            database.add_device(&device).unwrap(),
            database.add_device(&device).unwrap(),
        );
        let app = AppInfo::unknown("org.app");
        database.add_event(&one, Action::Installed, &app).unwrap();
        database.add_event(&two, Action::Installed, &app).unwrap();
        assert!(database.history(&one).unwrap()[0].time > 1_700_000_000);

        database.remove_device(&one).unwrap();

        assert!(database.history(&one).unwrap().is_empty());
        assert_eq!(database.history(&two).unwrap().len(), 1);
    }
}
