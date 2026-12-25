//! What ThabiPhone and its Android take from this computer. A display of it is
//! always there, so it has to cost next to nothing. The slow questions are
//! asked rarely.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde::Serialize;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

use super::started_by;
use crate::errors::EmulatorError;
use crate::platform;

/// How long the list of processes and the engine's memory count as known.
const KNOWN_FOR: Duration = Duration::from_secs(6);

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Load {
    /// Since the last reading. 100 is one core, as in Apple's Activity Monitor.
    /// The first reading has nothing to compare with.
    pub cpu_percent: Option<f32>,
    /// The cores of this computer.
    pub cores: usize,
    /// Memory of this computer that is occupied now.
    pub memory_bytes: u64,
}

pub struct Meter {
    system: System,
    engine: u32,
    listed: Option<Instant>,
    processes: Vec<Pid>,
    engine_memory: u64,
    /// The processor time of each process so far, in milliseconds.
    busy: HashMap<Pid, u64>,
    read: Instant,
}

impl Meter {
    pub fn new(engine: u32) -> Result<Self, EmulatorError> {
        Ok(Self {
            system: System::new().map_err(|error| EmulatorError::Platform(error.to_string()))?,
            engine,
            listed: None,
            processes: Vec::new(),
            engine_memory: 0,
            busy: HashMap::new(),
            read: Instant::now(),
        })
    }

    pub fn engine(&self) -> u32 {
        self.engine
    }

    pub fn read(&mut self) -> Result<Load, EmulatorError> {
        let is_old = (self.listed).is_none_or(|listed| listed.elapsed() > KNOWN_FOR);
        if is_old {
            self.list()?;
        }
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&self.processes),
            true,
            ProcessRefreshKind::nothing()
                .with_cpu()
                .with_memory()
                .without_tasks(),
        );
        let busy: HashMap<Pid, u64> = (self.processes.iter())
            .filter_map(|pid| Some((*pid, self.system.process(*pid)?.accumulated_cpu_time())))
            .collect();
        if !busy.contains_key(&Pid::from_u32(self.engine)) {
            return Err(EmulatorError::DeviceNotRunning);
        }
        // A process that has just come or gone does not count this time.
        let spent: u64 = (busy.iter())
            .filter_map(|(pid, now)| now.checked_sub(*self.busy.get(pid)?))
            .sum();
        let passed = self.read.elapsed().as_secs_f32() * 1000.0;
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        let is_first = self.busy.is_empty();
        self.read = Instant::now();
        self.busy = busy;
        Ok(Load {
            cpu_percent: (!is_first).then(|| spent as f32 / passed * 100.0),
            cores,
            memory_bytes: self.engine_memory + self.memory_of_others(),
        })
    }

    /// The engine with what it started, and ThabiPhone with its window.
    fn list(&mut self) -> Result<(), EmulatorError> {
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_memory().without_tasks(),
        );
        let engine = Pid::from_u32(self.engine);
        let own = std::process::id();
        self.processes = (self.system.processes().values())
            .filter(|process| {
                let pid = process.pid();
                pid == engine
                    || pid.as_u32() == own
                    || started_by(&self.system, process.parent(), engine)
                    || platform::draws_window_of(
                        pid.as_u32(),
                        &process.name().to_string_lossy(),
                        own,
                    )
            })
            .map(|process| process.pid())
            .collect();
        self.engine_memory =
            platform::memory_of_engine(self.engine).unwrap_or_else(|| self.resident(engine));
        self.listed = Some(Instant::now());
        Ok(())
    }

    fn memory_of_others(&self) -> u64 {
        (self.processes.iter())
            .filter(|pid| pid.as_u32() != self.engine)
            .map(|pid| platform::memory_of(pid.as_u32()).unwrap_or_else(|| self.resident(*pid)))
            .sum()
    }

    fn resident(&self, pid: Pid) -> u64 {
        self.system.process(pid).map_or(0, |found| found.memory())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_one_busy_core_as_a_hundred() {
        let mut meter = Meter::new(std::process::id()).unwrap();
        let first = meter.read().unwrap();
        assert_eq!(first.cpu_percent, None);
        assert!(first.memory_bytes > 1024 * 1024, "{}", first.memory_bytes);

        let begin = Instant::now();
        while begin.elapsed().as_millis() < 400 {
            std::hint::spin_loop();
        }
        let share = meter.read().unwrap().cpu_percent.unwrap();
        // Other tests use the other cores meanwhile.
        assert!(share > 30.0, "{share}");
    }

    #[test]
    fn an_engine_that_ended_has_no_load() {
        let error = Meter::new(u32::MAX - 1).unwrap().read().err().unwrap();
        assert_eq!(error.code(), "device_not_running");
    }
}
