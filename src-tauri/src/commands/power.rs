//! Commands of the power button.

use tauri::{AppHandle, Manager, Runtime, State};

use crate::core::AppState;
use crate::device::DeviceId;
use crate::errors::EmulatorError;
use crate::windows::{PHONE, problem};

/// `false` if Android has no code.
#[tauri::command]
pub async fn lock_device(state: State<'_, AppState>, id: String) -> Result<bool, EmulatorError> {
    state.lock_device(&DeviceId(id)).await
}

/// Opens Android's page for a new code.
#[tauri::command]
pub async fn choose_code(state: State<'_, AppState>, id: String) -> Result<(), EmulatorError> {
    state.choose_code(&DeviceId(id)).await
}

/// Whether sleep would interrupt something.
#[tauri::command]
pub async fn is_working(state: State<'_, AppState>, id: String) -> Result<bool, EmulatorError> {
    state.is_working(&DeviceId(id)).await
}

#[tauri::command]
pub async fn sleep_device(state: State<'_, AppState>, id: String) -> Result<(), EmulatorError> {
    state.sleep_device(&DeviceId(id)).await
}

/// The same as the window's own button for closing.
#[tauri::command]
pub async fn close_phone<R: Runtime>(app: AppHandle<R>) -> Result<(), EmulatorError> {
    match app.get_webview_window(PHONE) {
        Some(window) => window.close().map_err(problem),
        None => Ok(()),
    }
}
