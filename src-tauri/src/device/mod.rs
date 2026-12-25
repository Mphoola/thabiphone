//! Virtual device identity, settings and run state.

pub mod profile;

use std::fmt;

use serde::Serialize;

use crate::errors::EmulatorError;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct DeviceId(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DeviceStatus {
    Stopped,
    /// The engine process exists, but Android has not finished booting.
    Starting,
    /// Android itself has reported that it finished booting.
    Running,
    Paused,
    Stopping,
    Failed,
}

impl DeviceStatus {
    /// Whether the engine process may still exist.
    pub fn is_active(self) -> bool {
        !matches!(self, Self::Stopped | Self::Failed)
    }

    /// Moves to `next`, or explains why that move is not allowed.
    pub fn transition(self, next: Self) -> Result<Self, EmulatorError> {
        use DeviceStatus::*;

        let allowed = matches!(
            (self, next),
            (Stopped | Failed, Starting)
                | (Starting, Running | Stopping | Failed)
                | (Running, Paused | Stopping | Failed)
                | (Paused, Running | Stopping | Failed)
                | (Stopping, Stopped | Failed)
        );

        if allowed {
            Ok(next)
        } else {
            Err(EmulatorError::InvalidTransition {
                from: self,
                to: next,
            })
        }
    }
}

impl fmt::Display for DeviceStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Stopped => "stopped",
            Self::Starting => "starting",
            Self::Running => "running",
            Self::Paused => "paused",
            Self::Stopping => "stopping",
            Self::Failed => "failed",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::DeviceStatus::{self, *};

    const ALL: [DeviceStatus; 6] = [Stopped, Starting, Running, Paused, Stopping, Failed];

    #[test]
    fn allows_exactly_the_documented_moves() {
        let documented = [
            (Stopped, Starting),
            (Starting, Running),
            (Starting, Stopping),
            (Starting, Failed),
            (Running, Paused),
            (Running, Stopping),
            (Running, Failed),
            (Paused, Running),
            (Paused, Stopping),
            (Paused, Failed),
            (Stopping, Stopped),
            (Stopping, Failed),
            (Failed, Starting),
        ];

        for from in ALL {
            for to in ALL {
                assert_eq!(
                    from.transition(to).is_ok(),
                    documented.contains(&(from, to)),
                    "{from} to {to}"
                );
            }
        }
    }

    #[test]
    fn a_device_cannot_run_without_booting_first() {
        let error = Stopped.transition(Running).unwrap_err();

        assert_eq!(error.code(), "invalid_transition");
        assert_eq!(
            error.to_string(),
            "The device cannot go from stopped to running"
        );
    }
}
