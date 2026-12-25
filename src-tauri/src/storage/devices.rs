//! The saved devices.

use rusqlite::{OptionalExtension, Row, params, types::Type};

use super::Database;
use crate::device::DeviceId;
use crate::device::profile::{DeviceProfile, DeviceSettings, NewDevice, Resolution};
use crate::errors::EmulatorError;

const COLUMNS: &str = "id, name, image_id, memory_mb, cpu_cores, storage_mb, resolution, \
     frame_rate, vulkan, camera, microphone";

impl Database {
    pub fn devices(&self) -> Result<Vec<DeviceProfile>, EmulatorError> {
        let mut statement = self.connection.prepare(&format!(
            "SELECT {COLUMNS} FROM devices ORDER BY created_at, rowid"
        ))?;
        let devices = statement.query_map([], read)?;
        Ok(devices.collect::<Result<_, _>>()?)
    }

    pub fn device(&self, id: &DeviceId) -> Result<DeviceProfile, EmulatorError> {
        self.connection
            .query_row(
                &format!("SELECT {COLUMNS} FROM devices WHERE id = ?1"),
                [&id.0],
                read,
            )
            .optional()?
            .ok_or(EmulatorError::DeviceNotFound)
    }

    pub fn add_device(&self, device: &NewDevice) -> Result<DeviceId, EmulatorError> {
        let settings = &device.settings;
        Ok(self.connection.query_row(
            "INSERT INTO devices
                 (name, image_id, memory_mb, cpu_cores, storage_mb, resolution, frame_rate, vulkan,
                  camera, microphone)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             RETURNING id",
            params![
                settings.name,
                device.image_id,
                settings.memory_mb,
                settings.cpu_cores,
                device.storage_mb,
                settings.resolution.as_str(),
                settings.frame_rate,
                settings.vulkan,
                settings.camera,
                settings.microphone,
            ],
            |row| row.get(0).map(DeviceId),
        )?)
    }

    pub fn update_device(
        &self,
        id: &DeviceId,
        settings: &DeviceSettings,
    ) -> Result<(), EmulatorError> {
        let changed = self.connection.execute(
            "UPDATE devices
             SET name = ?2, memory_mb = ?3, cpu_cores = ?4, resolution = ?5, frame_rate = ?6,
                 vulkan = ?7, camera = ?8, microphone = ?9
             WHERE id = ?1",
            params![
                id.0,
                settings.name,
                settings.memory_mb,
                settings.cpu_cores,
                settings.resolution.as_str(),
                settings.frame_rate,
                settings.vulkan,
                settings.camera,
                settings.microphone,
            ],
        )?;
        if changed == 0 {
            return Err(EmulatorError::DeviceNotFound);
        }
        Ok(())
    }

    pub fn remove_device(&self, id: &DeviceId) -> Result<(), EmulatorError> {
        self.connection
            .execute("DELETE FROM devices WHERE id = ?1", [&id.0])?;
        Ok(())
    }
}

fn read(row: &Row) -> rusqlite::Result<DeviceProfile> {
    let resolution: String = row.get(6)?;
    Ok(DeviceProfile {
        id: DeviceId(row.get(0)?),
        device: NewDevice {
            image_id: row.get(2)?,
            storage_mb: row.get(5)?,
            settings: DeviceSettings {
                name: row.get(1)?,
                memory_mb: row.get(3)?,
                cpu_cores: row.get(4)?,
                resolution: Resolution::parse(&resolution)
                    .ok_or_else(|| rusqlite::Error::InvalidColumnType(6, resolution, Type::Text))?,
                frame_rate: row.get(7)?,
                vulkan: row.get(8)?,
                camera: row.get(9)?,
                microphone: row.get(10)?,
            },
        },
    })
}
