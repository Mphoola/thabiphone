//! The one reading behind every display: what the phone itself uses, and what
//! ThabiPhone takes from this computer for it.

use std::time::{Duration, Instant};

use serde::Serialize;

use super::load::{Load, Meter};
use crate::adb::Adb;
use crate::adb::vitals::{Ticks, Vitals};
use crate::errors::EmulatorError;

/// Who asks this soon after another display gets the same reading.
const SAME_FOR: Duration = Duration::from_millis(1500);
/// After a longer pause, a reading would tell the average of the pause.
const PAUSE: Duration = Duration::from_secs(10);

/// As Android counts it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Phone {
    /// Of all cores of the phone, since the last reading. The first reading
    /// has nothing to compare with.
    pub cpu_percent: Option<f32>,
    /// What apps could not get without closing others.
    pub memory_used_bytes: u64,
    pub memory_total_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Reading {
    /// Missing while Android does not answer.
    pub phone: Option<Phone>,
    pub computer: Load,
}

pub struct Gauge {
    meter: Meter,
    vitals: Option<Vitals>,
    ticks: Option<Ticks>,
    last: Option<(Instant, Reading)>,
}

impl Gauge {
    pub fn new(engine: u32) -> Result<Self, EmulatorError> {
        Ok(Self {
            meter: Meter::new(engine)?,
            vitals: None,
            ticks: None,
            last: None,
        })
    }

    /// Whether it can go on measuring this engine.
    pub fn fits(&self, engine: u32) -> bool {
        self.meter.engine() == engine
            && (self.last).is_none_or(|(taken, _)| taken.elapsed() < PAUSE)
    }

    pub async fn read(&mut self, adb: Option<&Adb>) -> Result<Reading, EmulatorError> {
        if let Some((taken, reading)) = self.last
            && taken.elapsed() < SAME_FOR
            && reading.computer.cpu_percent.is_some()
        {
            return Ok(reading);
        }
        // It asks the operating system, which can take a moment.
        let computer = tokio::task::block_in_place(|| self.meter.read())?;
        let phone = match self.ask(adb).await {
            Ok(phone) => Some(phone),
            Err(error) => {
                tracing::debug!(%error, "the phone's own use is not known");
                (self.vitals, self.ticks) = (None, None);
                None
            }
        };
        let reading = Reading { phone, computer };
        self.last = Some((Instant::now(), reading));
        Ok(reading)
    }

    async fn ask(&mut self, adb: Option<&Adb>) -> Result<Phone, EmulatorError> {
        let vitals = match &mut self.vitals {
            Some(vitals) => vitals,
            none => none.insert(adb.ok_or(EmulatorError::DeviceNotRunning)?.vitals()?),
        };
        let (ticks, memory) = vitals.read().await?;
        let before = self.ticks.replace(ticks);
        Ok(Phone {
            cpu_percent: before.and_then(|before| ticks.share_since(before)),
            memory_used_bytes: memory.total_bytes.saturating_sub(memory.available_bytes),
            memory_total_bytes: memory.total_bytes,
        })
    }
}
