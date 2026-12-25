//! What the person asks for with the power button: lock and sleep. Restart and
//! shut down are the same as anywhere else.

use super::AppState;
use crate::adb::lock;
use crate::device::DeviceId;
use crate::errors::EmulatorError;

impl AppState {
    /// `false` if Android has no code, because nothing would be locked then.
    pub async fn lock_device(&self, id: &DeviceId) -> Result<bool, EmulatorError> {
        let adb = self.engine()?.adb(id).await?;
        if !adb.has_code().await? {
            return Ok(false);
        }
        adb.shut_lock().await?;
        lock::remember(&self.device_folder(id), true);
        Ok(true)
    }

    pub async fn choose_code(&self, id: &DeviceId) -> Result<(), EmulatorError> {
        self.engine()?.adb(id).await?.choose_code().await
    }

    /// Whether a pause would interrupt something: sound, a download, an
    /// installation, a copy or a recording.
    pub async fn is_working(&self, id: &DeviceId) -> Result<bool, EmulatorError> {
        Ok(self.recording.is_on()
            || self.is_copying()
            || self.engine()?.adb(id).await?.is_working(1).await?)
    }

    /// Pauses Android until the person wakes it. It is locked before, if it has
    /// a code, so that nothing of it shows afterwards.
    pub async fn sleep_device(&self, id: &DeviceId) -> Result<(), EmulatorError> {
        // The film is saved.
        self.recording.end().await;
        self.lock_device(id).await?;
        self.attention.set_asleep(true);
        let result = self.engine()?.pause(id).await;
        match &result {
            Ok(()) => tracing::info!("Android sleeps, because the person wants it"),
            Err(_) => self.attention.set_asleep(false),
        }
        result
    }
}
