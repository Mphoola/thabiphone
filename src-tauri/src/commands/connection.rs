//! Commands for the connection to a running device.

use tauri::State;

use crate::adb::network::Port;
use crate::core::AppState;
use crate::core::applications::Connection;
use crate::core::developer::View;
use crate::device::DeviceId;
use crate::errors::EmulatorError;

#[tauri::command]
pub async fn get_connection(
    state: State<'_, AppState>,
    id: String,
) -> Result<Connection, EmulatorError> {
    state.connection(&DeviceId(id)).await
}

/// Tells the windows to ask for [`get_developer`] again.
pub const DEVELOPER_CHANGED: &str = "developer-changed";

#[tauri::command]
pub fn get_developer(state: State<'_, AppState>) -> View {
    state.developer()
}

/// Both commands answer with the ports that are connected afterwards.
#[tauri::command]
pub async fn add_port(
    state: State<'_, AppState>,
    id: String,
    port: Port,
) -> Result<Vec<Port>, EmulatorError> {
    state.add_port(&DeviceId(id), port).await
}

#[tauri::command]
pub async fn remove_port(
    state: State<'_, AppState>,
    id: String,
    port: Port,
) -> Result<Vec<Port>, EmulatorError> {
    state.remove_port(&DeviceId(id), port).await
}
