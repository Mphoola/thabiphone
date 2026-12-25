//! Device commands. The interface learns about status changes from the
//! `devices-changed` event and then asks for the list again.

use tauri::{AppHandle, Emitter, Manager, Runtime, State};
use tokio::sync::watch;

use super::screen;
use crate::core::AppState;
use crate::core::devices::DeviceOverview;
use crate::device::profile::{DeviceSettings, NewDevice};
use crate::device::{DeviceId, DeviceStatus};
use crate::engine::StopMode;
use crate::errors::EmulatorError;

pub const CHANGED: &str = "devices-changed";

#[tauri::command]
pub async fn get_devices(state: State<'_, AppState>) -> Result<DeviceOverview, EmulatorError> {
    state.devices().await
}

#[tauri::command]
pub async fn create_device(
    state: State<'_, AppState>,
    device: NewDevice,
) -> Result<DeviceOverview, EmulatorError> {
    state.create_device(device).await
}

/// Creates the phone that ThabiPhone brings along and answers with its id.
#[tauri::command]
pub async fn create_first_phone(state: State<'_, AppState>) -> Result<DeviceId, EmulatorError> {
    state.create_first_phone().await
}

#[tauri::command]
pub async fn update_device(
    state: State<'_, AppState>,
    id: String,
    settings: DeviceSettings,
) -> Result<DeviceOverview, EmulatorError> {
    state.update_device(&DeviceId(id), settings).await
}

#[tauri::command]
pub async fn delete_device(
    state: State<'_, AppState>,
    id: String,
) -> Result<DeviceOverview, EmulatorError> {
    state.delete_device(&DeviceId(id)).await
}

/// Answers while Android is still booting.
#[tauri::command]
pub async fn start_device<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    id: String,
) -> Result<DeviceOverview, EmulatorError> {
    let id = DeviceId(id);
    let status = state.start_device(&id).await?;
    follow(app, id, status);
    state.devices().await
}

/// Answers once Android has ended.
#[tauri::command]
pub async fn stop_device(
    state: State<'_, AppState>,
    id: String,
    force: bool,
) -> Result<DeviceOverview, EmulatorError> {
    let mode = if force {
        StopMode::Force
    } else {
        StopMode::Graceful
    };
    state.stop_device(&DeviceId(id), mode).await?;
    state.devices().await
}

/// Answers while Android is booting again.
#[tauri::command]
pub async fn restart_device<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    id: String,
) -> Result<DeviceOverview, EmulatorError> {
    let id = DeviceId(id);
    let status = state.restart_device(&id).await?;
    follow(app, id, status);
    state.devices().await
}

/// Tells the interface about every status change until the device has ended,
/// and follows the clipboard and the rotation once Android has booted.
fn follow<R: Runtime>(app: AppHandle<R>, id: DeviceId, mut status: watch::Receiver<DeviceStatus>) {
    tauri::async_runtime::spawn(async move {
        // A paused device runs again later, but one follower is enough.
        let mut follows = false;
        while status.changed().await.is_ok() {
            let current = *status.borrow_and_update();
            if let Err(error) = app.emit(CHANGED, ()) {
                tracing::warn!(%error, "the interface was not told about a device");
            }
            app.state::<AppState>().look_again();
            if current == DeviceStatus::Running && !follows {
                follows = true;
                let (app, id) = (app.clone(), id.clone());
                tauri::async_runtime::spawn(async move {
                    let state = app.state::<AppState>();
                    let clipboard = async {
                        if let Err(error) = screen::follow_clipboard(&state, &id).await {
                            tracing::warn!(%error, "the clipboard of Android is not shared");
                        }
                    };
                    let rotation = async {
                        if let Err(error) = state.follow_rotation(&id).await {
                            tracing::warn!(%error, "the picture does not turn with apps");
                        }
                    };
                    tokio::join!(clipboard, rotation);
                });
            }
            if !current.is_active() {
                return;
            }
        }
    });
}
