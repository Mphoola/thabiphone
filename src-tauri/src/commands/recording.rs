//! Commands for recording the screen.

use tauri::{AppHandle, Manager, Runtime, State};

use crate::core::AppState;
use crate::device::DeviceId;
use crate::errors::EmulatorError;

/// Answers when the recording has ended, with the path of the new film.
#[tauri::command]
pub async fn record_screen<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    id: String,
) -> Result<String, EmulatorError> {
    let films = app
        .path()
        .video_dir()
        .map_err(|error| EmulatorError::Platform(error.to_string()))?;
    let path = state
        .record_screen(&DeviceId(id), &films.join("ThabiPhone"))
        .await?;
    Ok(path.display().to_string())
}

#[tauri::command]
pub async fn stop_recording(state: State<'_, AppState>) -> Result<(), EmulatorError> {
    state.stop_recording();
    Ok(())
}
