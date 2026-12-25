//! Commands for ThabiPhone's own windows. They are async, because creating a
//! window from another kind of command can hang on Windows.

use std::time::Duration;

use tauri::{AppHandle, Runtime, State, WebviewWindow};

use crate::core::AppState;
use crate::device::DeviceId;
use crate::errors::EmulatorError;
use crate::windows::{self, problem};

#[tauri::command]
pub async fn show_phone<R: Runtime>(app: AppHandle<R>, id: String) -> Result<(), EmulatorError> {
    windows::open_phone(&app, &DeviceId(id), false).map_err(problem)
}

#[tauri::command]
pub async fn show_manager<R: Runtime>(app: AppHandle<R>) -> Result<(), EmulatorError> {
    windows::open_manager(&app).map_err(problem)
}

/// `turned` tells whether Android's picture is wider than high. A desktop's
/// always is.
#[tauri::command]
pub async fn shape_phone<R: Runtime>(
    window: WebviewWindow<R>,
    turned: bool,
    desktop: bool,
    height: f64,
) -> Result<(), EmulatorError> {
    windows::shape_phone(&window, turned, desktop, height).map_err(problem)
}

/// Makes the phone's window small, or gives it back its former size and place.
/// `shape` is the short side of Android's picture by the long one.
#[tauri::command]
pub async fn set_mini<R: Runtime>(
    window: WebviewWindow<R>,
    mini: bool,
    turned: bool,
    desktop: bool,
    shape: f64,
    height: f64,
) -> Result<(), EmulatorError> {
    if window.is_fullscreen().map_err(problem)? {
        return Err(EmulatorError::Window("leave full screen first".into()));
    }
    if mini {
        windows::enter_mini(&window, turned, shape, height).map_err(problem)
    } else {
        windows::leave_mini(&window, desktop).map_err(problem)
    }
}

/// The system still moves the window when its page learns that it is hidden.
const MINIMIZE_TIME: Duration = Duration::from_millis(800);

/// How often Android is asked whether it has finished what kept it awake.
const ASK_AGAIN: Duration = Duration::from_secs(15);

/// The phone's page tells whether it can be seen. Another window in front of
/// it hides the page too, but only a minimized window lets Android rest.
#[tauri::command]
pub async fn phone_seen<R: Runtime>(
    window: WebviewWindow<R>,
    state: State<'_, AppState>,
    id: String,
    seen: bool,
) -> Result<(), EmulatorError> {
    let id = DeviceId(id);
    if seen {
        return state.wake_device(&id).await;
    }
    tokio::time::sleep(MINIMIZE_TIME).await;
    let is_hidden = || window.is_minimized().unwrap_or(false);
    while is_hidden() && !state.rest_device(&id, is_hidden).await? {
        tokio::time::sleep(ASK_AGAIN).await;
    }
    Ok(())
}
