//! What Android does while the person does not use it. It moves to the
//! computer's economical cores when they work in another app, and pauses after
//! a longer time, unless it waits for notifications. Both end at once when they
//! come back.
//!
//! One task looks when something changes, and otherwise only when the time for
//! the pause has come.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use tokio::sync::Notify;

use super::AppState;
use crate::device::{DeviceId, DeviceStatus};
use crate::errors::EmulatorError;
use crate::platform;

/// Going back and forth between two apps changes nothing.
const SETTLE: Duration = Duration::from_secs(2);
/// How long something that keeps Android awake is left alone.
const LATER: Duration = Duration::from_secs(60);
/// The disk is tidied when Android was not used for a moment, once a day.
const TIDY_AFTER: Duration = Duration::from_secs(120);
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
/// In the folder of the device. Its time tells when that was.
const TIDIED: &str = "tidied";

pub struct Attention {
    /// Whether a window of ThabiPhone is in front of all others.
    front: AtomicBool,
    /// Whether the person has sent Android to sleep. Then a look at the window
    /// does not wake it.
    asleep: AtomicBool,
    used: Mutex<Instant>,
    changed: Notify,
    /// The same for the task that keeps the computer's screen on.
    pub(super) watching: Notify,
    /// The engine's process that is on the economical cores. Held while that
    /// changes, so that coming back always wins.
    eased: tokio::sync::Mutex<Option<u32>>,
}

impl Default for Attention {
    fn default() -> Self {
        Self {
            front: AtomicBool::new(true),
            asleep: AtomicBool::new(false),
            used: Mutex::new(Instant::now()),
            changed: Notify::new(),
            watching: Notify::new(),
            eased: Default::default(),
        }
    }
}

impl Attention {
    pub fn look_again(&self) {
        self.changed.notify_one();
        self.watching.notify_one();
    }

    pub fn used(&self) {
        *self.used.lock().unwrap_or_else(PoisonError::into_inner) = Instant::now();
    }

    pub(super) fn unused_for(&self) -> Duration {
        let used = *self.used.lock().unwrap_or_else(PoisonError::into_inner);
        used.elapsed()
    }

    pub(super) fn set_asleep(&self, asleep: bool) {
        self.asleep.store(asleep, Ordering::Relaxed);
    }

    pub(super) fn is_front(&self) -> bool {
        self.front.load(Ordering::Relaxed)
    }
}

impl AppState {
    pub fn look_again(&self) {
        self.attention.look_again();
        #[cfg(unix)]
        self.shared.look_again();
    }

    pub fn set_front(&self, front: bool) {
        self.attention.front.store(front, Ordering::Relaxed);
        self.attention.used();
        self.attention.look_again();
    }

    /// The person is back, so Android gets everything and wakes up.
    pub async fn come_back(&self) {
        let Some(id) = self.active_device().await else {
            return;
        };
        self.hurry(&id).await;
        if self.attention.asleep.load(Ordering::Relaxed) {
            return;
        }
        if let Err(error) = self.wake_device(&id).await {
            tracing::warn!(%error, "Android stays paused");
        }
    }

    /// Whether an app or a file is on its way into Android or out of it.
    pub(super) fn is_copying(&self) -> bool {
        #[cfg(unix)]
        if self.shared.is_copying() {
            return true;
        }
        self.applications.is_installing()
    }

    /// Runs as long as ThabiPhone.
    pub async fn follow_attention(&self) {
        loop {
            let unused = self.attention.unused_for();
            let next = self.tend(unused).await.unwrap_or_else(|error| {
                tracing::debug!(%error, "Android stays as it is");
                None
            });
            let changed = self.attention.changed.notified();
            match next {
                Some(time) => drop(tokio::time::timeout(time, changed).await),
                None => changed.await,
            }
        }
    }

    /// Does what the time without use asks for. Returns when to look again,
    /// even if nothing changes.
    pub async fn tend(&self, unused: Duration) -> Result<Option<Duration>, EmulatorError> {
        let Some(id) = self.active_device().await else {
            return Ok(None);
        };
        if self.device_status(&id).await? != DeviceStatus::Running {
            return Ok(None);
        }
        let settings = self.settings()?;
        // The tools of a developer expect a phone that answers quickly, and a
        // recording needs every picture.
        if settings.developer_mode || self.recording.is_on() {
            self.hurry(&id).await;
            return Ok(None);
        }
        let begin = Instant::now();
        let mut next = None;
        if !settings.eco_mode || self.attention.is_front() {
            self.hurry(&id).await;
        } else if unused < SETTLE {
            next = Some(SETTLE - unused);
        } else if self.is_copying() {
            self.hurry(&id).await;
            next = Some(LATER);
        } else {
            self.ease(&id).await?;
        }

        if !self.is_tidied(&id) {
            if unused < TIDY_AFTER {
                let rest = TIDY_AFTER - unused;
                next = Some(next.map_or(rest, |next| next.min(rest)));
            } else if !self.is_copying() {
                std::fs::write(self.device_folder(&id).join(TIDIED), "")
                    .map_err(EmulatorError::io("Noting that the disk is tidied"))?;
                self.engine()?.adb(&id).await?.tidy_disk().await?;
                tracing::debug!("Android gives back the space of deleted files");
                return Ok(Some(LATER));
            }
        }

        let limit = Duration::from_secs(60 * u64::from(settings.sleep_after_minutes));
        if limit.is_zero() || self.waits_for_notes(&id)? {
            return Ok(next);
        }
        if unused < limit {
            let rest = limit - unused;
            return Ok(Some(next.map_or(rest, |next| next.min(rest))));
        }
        if self.is_copying() || self.engine()?.adb(&id).await?.is_working(3).await? {
            return Ok(Some(LATER));
        }
        // The person can have come back during the question.
        let is_back = || self.attention.unused_for() < begin.elapsed();
        if is_back() {
            return Ok(Some(SETTLE));
        }
        self.engine()?.pause(&id).await?;
        tracing::info!("Android sleeps, because nobody uses it");
        if is_back() {
            self.wake_device(&id).await?;
        }
        Ok(None)
    }

    fn is_tidied(&self, id: &DeviceId) -> bool {
        std::fs::metadata(self.device_folder(id).join(TIDIED))
            .and_then(|marker| marker.modified())
            .is_ok_and(|time| time.elapsed().is_ok_and(|age| age < DAY))
    }

    /// Android goes on economically, unless it plays something.
    async fn ease(&self, id: &DeviceId) -> Result<(), EmulatorError> {
        let engine = self.engine()?;
        if engine.adb(id).await?.is_playing().await? {
            self.hurry(id).await;
            return Ok(());
        }
        let process = engine.process(id).await?;
        let mut eased = self.attention.eased.lock().await;
        if *eased != Some(process) && !self.attention.is_front() {
            platform::use_economical_cores(process, true)
                .map_err(EmulatorError::io("Moving Android to the economical cores"))?;
            *eased = Some(process);
            tracing::debug!("Android runs on the economical cores");
        }
        Ok(())
    }

    /// Android gets all cores again. Costs nothing when it has them already.
    pub(super) async fn hurry(&self, id: &DeviceId) {
        let Some(process) = self.attention.eased.lock().await.take() else {
            return;
        };
        // An engine that has ended meanwhile needs nothing.
        let runs = match self.engine() {
            Ok(engine) => engine.process(id).await.is_ok_and(|now| now == process),
            Err(_) => false,
        };
        if runs && let Err(error) = platform::use_economical_cores(process, false) {
            tracing::warn!(%error, "Android stays on the economical cores");
        }
    }
}
