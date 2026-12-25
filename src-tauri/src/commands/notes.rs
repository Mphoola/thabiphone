//! Commands for the notifications of Android on this computer.

use tauri::{AppHandle, Manager, Runtime, State};

use crate::config::NoteSettings;
use crate::core::AppState;
use crate::core::notes::device_of;
use crate::errors::EmulatorError;
use crate::windows;

#[tauri::command(async)]
pub fn get_notes(state: State<'_, AppState>) -> Result<NoteSettings, EmulatorError> {
    state.note_settings()
}

/// Answers once Android knows it too. The first time, macOS asks the person.
#[tauri::command]
pub async fn choose_notes(
    state: State<'_, AppState>,
    on: bool,
    apps: Vec<String>,
) -> Result<NoteSettings, EmulatorError> {
    let settings = NoteSettings { on, apps }.check()?;
    state.choose_notes(&settings).await?;
    Ok(settings)
}

/// A notification was clicked: brings the phone forward and opens the app.
pub fn open<R: Runtime>(app: &AppHandle<R>, target: String) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        // The phone can have been stopped since.
        let Some(id) = device_of(&target) else { return };
        if state.active_device().await.as_ref() != Some(&id) {
            return;
        }
        if let Err(error) = windows::open_phone(&app, &id, false) {
            tracing::warn!(%error, "the phone does not come forward");
        }
        if let Err(error) = state.open_note(&id, &target).await {
            tracing::warn!(%error, "the app of a notification does not open");
        }
    });
}
