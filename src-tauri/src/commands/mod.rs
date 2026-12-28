//! What the interface may ask of Rust. Commands stay thin: logic lives in the
//! modules they call.

pub mod applications;
pub mod connection;
pub mod desktop;
pub mod devices;
pub mod launchers;
pub mod lock;
pub mod notes;
pub mod power;
pub mod recording;
pub mod resources;
pub mod screen;
pub mod windows;

use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use crate::config::AppSettings;
use crate::core::AppState;
use crate::core::images::ImageOverview;
use crate::engine::EngineStatus;
use crate::errors::EmulatorError;
use crate::image::library::Progress;
use crate::licences::{Licence, Licences};
use crate::platform::{self, PlatformInfo};
use crate::windows::theme_of;

#[tauri::command(async)]
pub fn get_platform_info() -> Result<PlatformInfo, EmulatorError> {
    PlatformInfo::detect()
}

/// Windows asks the person first. Answers whether the computer has to restart.
#[tauri::command(async)]
pub fn switch_on_virtualization() -> Result<bool, EmulatorError> {
    platform::virtualization::switch_on().map_err(EmulatorError::Windows)
}

/// Restarts the computer into its BIOS or UEFI settings.
#[tauri::command(async)]
pub fn open_firmware_settings() -> Result<(), EmulatorError> {
    platform::virtualization::open_firmware_settings().map_err(EmulatorError::Windows)
}

#[tauri::command(async)]
pub fn restart_computer() -> Result<(), EmulatorError> {
    platform::restart_computer().map_err(EmulatorError::Windows)
}

#[tauri::command(async)]
pub fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, EmulatorError> {
    state.settings()
}

/// Tells every window that the settings are different now.
const SETTINGS_CHANGED: &str = "settings-changed";
/// Tells the phone what the shared folder could not do.
pub const SHARED_PROBLEM: &str = "shared-problem";

/// Takes the theme as text so that a wrong value gets a typed error.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)] // Each is one setting of the page.
pub fn update_settings<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    theme: String,
    start_last_device: bool,
    pause_when_minimized: bool,
    continue_android: bool,
    developer_mode: bool,
    eco_mode: bool,
    sleep_after_minutes: u8,
    shared_folder: bool,
) -> Result<AppSettings, EmulatorError> {
    let settings = AppSettings {
        theme: theme.parse()?,
        start_last_device,
        pause_when_minimized,
        continue_android,
        developer_mode,
        eco_mode,
        sleep_after_minutes,
        shared_folder,
    }
    .check()?;
    state.save_settings(&settings)?;
    // The setting is saved and the page follows it, so a title bar that keeps
    // its old colour is not worth failing for.
    for (label, window) in app.webview_windows() {
        if let Err(error) = window.set_theme(theme_of(&label, settings.theme)) {
            tracing::warn!(%error, "window theme unchanged");
        }
    }
    settings_changed(&app);
    Ok(settings)
}

fn settings_changed<R: Runtime>(app: &AppHandle<R>) {
    if let Err(error) = app.emit(SETTINGS_CHANGED, ()) {
        tracing::warn!(%error, "the windows were not told about the settings");
    }
}

/// Switches the shared folder on and shows it.
#[tauri::command(async)]
pub fn open_shared_folder<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> Result<(), EmulatorError> {
    let folder = shared_folder(&app)?;
    std::fs::create_dir_all(&folder)
        .map_err(EmulatorError::io(format!("Creating {}", folder.display())))?;
    let settings = state.settings()?;
    if !settings.shared_folder {
        state.save_settings(&AppSettings {
            shared_folder: true,
            ..settings
        })?;
        settings_changed(&app);
    }
    platform::show_folder(&folder)
        .map_err(EmulatorError::io(format!("Opening {}", folder.display())))
}

pub fn shared_folder<R: Runtime>(app: &AppHandle<R>) -> Result<std::path::PathBuf, EmulatorError> {
    let home =
        (app.path().home_dir()).map_err(|error| EmulatorError::Platform(error.to_string()))?;
    Ok(home.join("ThabiPhone"))
}

#[tauri::command]
pub async fn get_engine_status(state: State<'_, AppState>) -> Result<EngineStatus, EmulatorError> {
    state.engine_status().await
}

#[tauri::command(async)]
pub fn get_licences(licences: State<'_, Licences>) -> Result<Vec<Licence>, EmulatorError> {
    licences.read()
}

#[tauri::command(async)]
pub fn get_images(state: State<'_, AppState>) -> Result<ImageOverview, EmulatorError> {
    state.images()
}

/// Answers when the image is installed. Progress arrives through the channel.
#[tauri::command]
pub async fn download_image(
    state: State<'_, AppState>,
    id: String,
    license_accepted: bool,
    progress: Channel<Progress>,
) -> Result<ImageOverview, EmulatorError> {
    state
        .download_image(&id, license_accepted, |update| {
            // The download goes on when the page no longer listens.
            if let Err(error) = progress.send(update) {
                tracing::debug!(%error, "download progress not shown");
            }
        })
        .await
}

#[tauri::command]
pub fn cancel_image_download(state: State<'_, AppState>) {
    state.cancel_image_download();
}

/// Deletes what an unfinished download left.
#[tauri::command(async)]
pub fn discard_image_download(
    state: State<'_, AppState>,
    id: String,
) -> Result<ImageOverview, EmulatorError> {
    state.discard_image_download(&id)
}

#[tauri::command(async)]
pub fn select_image(
    state: State<'_, AppState>,
    id: String,
) -> Result<ImageOverview, EmulatorError> {
    state.select_image(&id)
}

#[tauri::command(async)]
pub fn remove_image(
    state: State<'_, AppState>,
    id: String,
) -> Result<ImageOverview, EmulatorError> {
    state.remove_image(&id)
}
