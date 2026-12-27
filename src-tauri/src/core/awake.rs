//! Keeps the computer's screen on while Android wants its own to stay on, as
//! it does for a video, and ThabiPhone is in front.
//!
//! Android is asked only when nobody has touched it for a moment, and then
//! about once a minute. As long as the person does something, the computer
//! stays awake by itself.

use std::time::Duration;

use super::AppState;
use crate::device::DeviceStatus;
use crate::errors::EmulatorError;
use crate::platform::awake::{SUPPORTED, ScreenOn};

/// Sooner than the shortest time after which a computer turns its screen off,
/// which is a minute.
const LOOK: Duration = Duration::from_secs(45);

impl AppState {
    /// Runs as long as ThabiPhone.
    pub async fn follow_watching(&self) {
        if !SUPPORTED {
            return;
        }
        let mut screen = None;
        loop {
            let unused = self.attention.unused_for();
            let next = self
                .watch(&mut screen, unused)
                .await
                .unwrap_or_else(|error| {
                    tracing::warn!(%error, "the computer's screen may turn off");
                    screen = None;
                    Some(LOOK)
                });
            let changed = self.attention.watching.notified();
            match next {
                Some(time) => drop(tokio::time::timeout(time, changed).await),
                None => changed.await,
            }
        }
    }

    /// Holds the screen or lets it go. Returns when to look again, even if
    /// nothing changes.
    pub async fn watch(
        &self,
        screen: &mut Option<ScreenOn>,
        unused: Duration,
    ) -> Result<Option<Duration>, EmulatorError> {
        let id = match self.active_device().await {
            Some(id) if self.attention.is_front() => id,
            _ => {
                *screen = None;
                return Ok(None);
            }
        };
        if self.device_status(&id).await? != DeviceStatus::Running {
            *screen = None;
            return Ok(None);
        }
        if unused < LOOK {
            return Ok(Some(LOOK - unused));
        }
        let wanted = self.engine()?.adb(&id).await?.keeps_screen_on().await?;
        // The person can have gone to another app during the question.
        if !wanted || !self.attention.is_front() {
            if screen.take().is_some() {
                tracing::debug!("the computer's screen may turn off again");
            }
        } else if screen.is_none() {
            *screen = Some(ScreenOn::hold()?);
            tracing::debug!("the computer's screen stays on for a video");
        }
        Ok(Some(LOOK))
    }
}
