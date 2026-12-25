//! What a running device uses.

use super::AppState;
use crate::device::DeviceId;
use crate::errors::EmulatorError;
use crate::resources::gauge::{Gauge, Reading};
use crate::resources::{Usage, disk_use};

impl AppState {
    /// Every display gets its values from here, also when several ask at once.
    /// It is cheap enough to ask all the time.
    pub async fn load(&self, id: &DeviceId) -> Result<Reading, EmulatorError> {
        let engine = self.engine()?;
        let process = engine.process(id).await?;
        // Missing while Android starts or ends.
        let adb = engine.adb(id).await.ok();
        let mut gauge = self.gauge.lock().await;
        let gauge = match &mut *gauge {
            Some(gauge) if gauge.fits(process) => gauge,
            old => old.insert(Gauge::new(process)?),
        };
        gauge.read(adb.as_ref()).await
    }

    pub async fn usage(&self, id: &DeviceId) -> Result<Usage, EmulatorError> {
        Ok(Usage {
            reading: self.load(id).await?,
            storage_bytes: disk_use(&self.device_folder(id))?,
        })
    }
}
