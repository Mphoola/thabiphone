//! Commands for the Android apps among the Mac's own apps.

use tauri::{AppHandle, Runtime, State};

use crate::errors::EmulatorError;
use crate::launchers::{self, Asked};

/// The packages that have a launcher. `None` where the system cannot have any.
#[tauri::command(async)]
pub fn get_mac_apps<R: Runtime>(app: AppHandle<R>) -> Result<Option<Vec<String>>, EmulatorError> {
    if !cfg!(target_os = "macos") {
        return Ok(None);
    }
    Ok(Some(launchers::packages(&launchers::folder(&app)?)))
}

/// Answers with the new packages, as removing does.
#[tauri::command(async)]
pub fn add_to_mac<R: Runtime>(
    app: AppHandle<R>,
    package: String,
    name: String,
    icon: String,
) -> Result<Option<Vec<String>>, EmulatorError> {
    let folder = launchers::folder(&app)?;
    launchers::add(&folder, &app.config().identifier, &package, &name, &icon)?;
    get_mac_apps(app)
}

#[tauri::command(async)]
pub fn remove_from_mac<R: Runtime>(
    app: AppHandle<R>,
    package: String,
) -> Result<Option<Vec<String>>, EmulatorError> {
    launchers::remove(&launchers::folder(&app)?, &package)?;
    get_mac_apps(app)
}

/// The app whose launcher was opened, only once.
#[tauri::command]
pub fn take_app(asked: State<'_, Asked>) -> Option<String> {
    asked.take()
}
