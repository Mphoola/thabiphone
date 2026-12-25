//! Commands for Android's screen lock. A code only passes through here.

use tauri::State;

use crate::adb::lock::Kind;
use crate::core::AppState;
use crate::core::lock::{Code, Lock};
use crate::device::DeviceId;
use crate::errors::EmulatorError;

/// Whether it is worth waiting for the answer of `get_lock`.
#[tauri::command]
pub async fn expects_lock(state: State<'_, AppState>, id: String) -> Result<bool, EmulatorError> {
    Ok(state.expects_lock(&DeviceId(id)))
}

#[tauri::command]
pub async fn get_lock(
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<Kind>, EmulatorError> {
    state.lock(&DeviceId(id)).await
}

#[tauri::command]
pub async fn open_lock(
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<Lock>, EmulatorError> {
    state.open_lock(&DeviceId(id)).await
}

#[tauri::command]
pub async fn unlock(
    state: State<'_, AppState>,
    id: String,
    code: Code,
) -> Result<Option<Lock>, EmulatorError> {
    state.unlock(&DeviceId(id), code).await
}
