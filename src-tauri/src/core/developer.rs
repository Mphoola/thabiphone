//! Developer mode: the running phone is also there for the usual Android
//! tools, until the person turns it off or the phone stops.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tokio::sync::Notify;

use super::AppState;
use crate::adb::Adb;
use crate::adb::network::{Direction, Port};
use crate::adb::tools::{Access, Tools};
use crate::device::DeviceStatus;
use crate::errors::EmulatorError;

/// Where React Native and Expo offer an app while it is being made.
const METRO: Port = Port {
    direction: Direction::ToComputer,
    computer: 8081,
    android: 8081,
};
const PAUSE: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    #[default]
    Off,
    NoPhone,
    /// The usual adb does not run and cannot be started.
    NoTools,
    /// Android asks on its screen whether this computer may control it.
    Asking,
    Ready,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct View {
    pub state: State,
    /// What the tools call the phone.
    pub name: Option<String>,
}

/// The phone that the tools were told about.
struct Shown {
    adb: Adb,
    name: String,
    state: State,
    /// Whether ThabiPhone connected the port, and so also removes it.
    metro: bool,
}

pub struct Developer {
    tools: Tools,
    shown: tokio::sync::Mutex<Option<Shown>>,
    view: Mutex<View>,
    changed: Notify,
}

impl Default for Developer {
    fn default() -> Self {
        Self::with(Tools::usual())
    }
}

impl Developer {
    fn with(tools: Tools) -> Self {
        Self {
            tools,
            shown: Default::default(),
            view: Default::default(),
            changed: Notify::new(),
        }
    }

    pub fn look_again(&self) {
        self.changed.notify_one();
    }

    /// Brings the tools in line with what is wanted now.
    async fn follow(&self, on: bool, phone: Option<Adb>) -> Result<View, EmulatorError> {
        let mut shown = self.shown.lock().await;
        let name = phone.as_ref().and_then(Adb::address);
        if let Some(before) = shown.take_if(|before| name.as_ref() != Some(&before.name)) {
            self.tools.disconnect(&before.name).await.ok();
            // Fails when the phone has stopped, and its ports with it.
            if before.metro {
                before.adb.remove_port(METRO).await.ok();
            }
        }
        let (Some(adb), Some(name)) = (phone, name) else {
            let state = if on { State::NoPhone } else { State::Off };
            return Ok(View { state, name: None });
        };
        if !self.tools.ready().await {
            return Ok(View {
                state: State::NoTools,
                name: None,
            });
        }
        let phone = shown.get_or_insert_with(|| Shown {
            adb,
            name: name.clone(),
            state: State::NoPhone,
            metro: false,
        });
        let mut access = self.tools.access(&name).await?;
        if access == Access::Lost {
            self.tools.disconnect(&name).await?;
        }
        if matches!(access, Access::Lost | Access::Unknown) {
            self.tools.connect(&name).await?;
            access = self.tools.access(&name).await?;
        }
        let state = if access == Access::Allowed {
            State::Ready
        } else {
            State::Asking
        };
        // Android forgets its ports when it starts again.
        if phone.state != state {
            match phone.adb.add_port(METRO).await {
                Ok(()) => phone.metro = true,
                Err(error) => tracing::debug!(%error, "port 8081 is not new"),
            }
            phone.state = state;
        }
        Ok(View {
            state,
            name: Some(name),
        })
    }
}

impl AppState {
    pub fn developer(&self) -> View {
        self.shown_view().clone()
    }

    /// Goes on until ThabiPhone ends. While the mode is off it only waits.
    pub async fn follow_developer(&self, on_change: impl Fn()) {
        loop {
            let on = self
                .settings()
                .is_ok_and(|settings| settings.developer_mode);
            if self.look(on).await {
                on_change();
            }
            let changed = self.developer.changed.notified();
            if on {
                tokio::time::timeout(PAUSE, changed).await.ok();
            } else {
                changed.await;
            }
        }
    }

    /// Takes the phone away from the tools because ThabiPhone quits.
    pub(super) async fn leave_tools(&self) {
        let leave = self.developer.follow(false, None);
        if tokio::time::timeout(PAUSE, leave).await.is_err() {
            tracing::warn!("the usual adb may still list the phone");
        }
    }

    async fn look(&self, on: bool) -> bool {
        let phone = if on { self.running_phone().await } else { None };
        let view = match self.developer.follow(on, phone).await {
            Ok(view) => view,
            // The next look may go better, and until then nothing is certain.
            Err(error) => {
                tracing::warn!(%error, "the usual adb was not told about the phone");
                return false;
            }
        };
        let mut current = self.shown_view();
        let changed = *current != view;
        if changed {
            tracing::info!(?view, "developer mode");
            *current = view;
        }
        changed
    }

    async fn running_phone(&self) -> Option<Adb> {
        let id = self.active_device().await?;
        let status = self.device_status(&id).await.ok()?;
        if status != DeviceStatus::Running {
            return None;
        }
        self.engine().ok()?.adb(&id).await.ok()
    }

    fn shown_view(&self) -> std::sync::MutexGuard<'_, View> {
        let view = self.developer.view.lock();
        view.unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::adb::{script, tools::fake};

    const NAME: &str = "127.0.0.1:5555";

    #[tokio::test]
    async fn the_phone_is_shown_allowed_and_taken_away() {
        let folder = tempfile::tempdir().unwrap();
        let phone = script::adb(folder.path(), "echo \"$@\" >> \"$0.out\"");
        let asked_phone = || std::fs::read_to_string(folder.path().join("adb.out"));
        let (server, tools) = fake::server().await;
        let developer = Developer::with(tools);

        // Off means that nothing is asked at all.
        let view = developer.follow(false, None).await.unwrap();
        assert_eq!(view, View::default());
        assert!(server.asked.lock().unwrap().is_empty());
        let view = developer.follow(true, None).await.unwrap();
        assert_eq!(view.state, State::NoPhone);

        *server.next_state.lock().unwrap() = "unauthorized";
        let view = developer.follow(true, Some(phone.clone())).await.unwrap();
        assert_eq!(view.state, State::Asking);
        assert_eq!(view.name.as_deref(), Some(NAME));
        assert_eq!(
            asked_phone().unwrap(),
            "-s emulator-5554 reverse --no-rebind tcp:8081 tcp:8081\n"
        );

        // The person allows it in Android. No second question may appear.
        *server.phone.lock().unwrap() = Some((NAME.into(), "device"));
        let view = developer.follow(true, Some(phone.clone())).await.unwrap();
        assert_eq!(view.state, State::Ready);
        assert_eq!(
            *server.asked.lock().unwrap(),
            [format!("host:connect:{NAME}")]
        );

        let view = developer.follow(false, None).await.unwrap();
        assert_eq!(view, View::default());
        assert!(server.phone.lock().unwrap().is_none());
        assert!(
            asked_phone()
                .unwrap()
                .ends_with("reverse --remove tcp:8081\n")
        );
    }

    #[tokio::test]
    async fn a_connection_from_before_a_restart_is_made_again() {
        let folder = tempfile::tempdir().unwrap();
        let phone = script::adb(folder.path(), "exit 0");
        let (server, tools) = fake::server().await;
        *server.phone.lock().unwrap() = Some((NAME.into(), "offline"));
        *server.next_state.lock().unwrap() = "device";

        let view = Developer::with(tools).follow(true, Some(phone)).await;

        assert_eq!(view.unwrap().state, State::Ready);
        assert_eq!(
            *server.asked.lock().unwrap(),
            [
                format!("host:disconnect:{NAME}"),
                format!("host:connect:{NAME}")
            ]
        );
    }

    #[tokio::test]
    async fn missing_tools_are_a_state_and_not_an_error() {
        let folder = tempfile::tempdir().unwrap();
        let phone = script::adb(folder.path(), "exit 0");

        let developer = Developer::with(Tools::at(1, None));

        let view = developer.follow(true, Some(phone)).await.unwrap();
        assert_eq!(view.state, State::NoTools);
    }
}
