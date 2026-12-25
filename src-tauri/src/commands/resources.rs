//! Commands for the resource monitor.

use tauri::State;

use crate::core::AppState;
use crate::device::DeviceId;
use crate::errors::EmulatorError;
use crate::resources::Usage;
use crate::resources::gauge::Reading;

#[tauri::command]
pub async fn get_usage(state: State<'_, AppState>, id: String) -> Result<Usage, EmulatorError> {
    state.usage(&DeviceId(id)).await
}

#[tauri::command]
pub async fn get_load(state: State<'_, AppState>, id: String) -> Result<Reading, EmulatorError> {
    state.load(&DeviceId(id)).await
}
