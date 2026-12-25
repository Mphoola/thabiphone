//! Commands for the apps in a device.

use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, Runtime, State, WebviewWindow};

use crate::adb::packages::Progress;
use crate::apk::{ApkFile, AppInfo};
use crate::bundle;
use crate::core::{AppState, files};
use crate::device::DeviceId;
use crate::errors::EmulatorError;
use crate::storage::history::Event;

/// Tells both windows to read the list of apps again.
const CHANGED: &str = "applications-changed";

#[tauri::command]
pub async fn get_applications(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<AppInfo>, EmulatorError> {
    state.applications(&DeviceId(id)).await
}

/// Lets the person choose a file. `None` when they changed their mind.
#[tauri::command]
pub async fn choose_apk<R: Runtime>(
    window: WebviewWindow<R>,
    state: State<'_, AppState>,
) -> Result<Option<ApkFile>, EmulatorError> {
    let file = rfd::AsyncFileDialog::new()
        .set_parent(&window)
        .add_filter("Android app", &bundle::ENDINGS)
        .pick_file()
        .await;
    match file {
        Some(file) => state
            .choose_apk(window.label(), file.path().into())
            .await
            .map(Some),
        None => Ok(None),
    }
}

/// Copies the files that were dropped on this window into the phone's Download
/// folder. Progress arrives through the channel.
#[tauri::command]
pub async fn send_files<R: Runtime>(
    window: WebviewWindow<R>,
    state: State<'_, AppState>,
    id: String,
    progress: Channel<files::Progress>,
) -> Result<files::Copied, EmulatorError> {
    state
        .send_dropped(window.label(), &DeviceId(id), |update| {
            if let Err(error) = progress.send(update) {
                tracing::debug!(%error, "copying progress not shown");
            }
        })
        .await
}

/// Installs the chosen file. Progress arrives through the channel.
#[tauri::command]
pub async fn install_apk<R: Runtime>(
    app: AppHandle<R>,
    window: WebviewWindow<R>,
    state: State<'_, AppState>,
    id: String,
    progress: Channel<Progress>,
) -> Result<AppInfo, EmulatorError> {
    let installed = state
        .install_chosen(window.label(), &DeviceId(id), |update| {
            // The installation goes on when the page no longer listens.
            if let Err(error) = progress.send(update) {
                tracing::debug!(%error, "installation progress not shown");
            }
        })
        .await?;
    changed(&app);
    Ok(installed)
}

#[tauri::command]
pub async fn open_application(
    state: State<'_, AppState>,
    id: String,
    package: String,
) -> Result<(), EmulatorError> {
    state.open_application(&DeviceId(id), &package).await
}

#[tauri::command]
pub async fn uninstall_application<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    id: String,
    package: String,
) -> Result<Vec<AppInfo>, EmulatorError> {
    let left = state.uninstall_application(&DeviceId(id), &package).await?;
    changed(&app);
    Ok(left)
}

/// What was installed and removed, also while the device is not running.
#[tauri::command]
pub async fn get_history(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<Event>, EmulatorError> {
    state.history(&DeviceId(id))
}

fn changed<R: Runtime>(app: &AppHandle<R>) {
    if let Err(error) = app.emit(CHANGED, ()) {
        tracing::warn!(%error, "the windows were not told about an app");
    }
}
