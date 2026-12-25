//! Commands for a device in the shape of a desktop.

use tauri::ipc::Channel;
use tauri::{Runtime, State, WebviewWindow};

use crate::adb::closing::Happening;
use crate::adb::desktop::{Launchable, Place};
use crate::adb::wallpaper::{self, Light, Wallpaper};
use crate::adb::windows::{Bounds, Change, Window};
use crate::core::AppState;
use crate::device::DeviceId;
use crate::errors::EmulatorError;

/// Answers when Android has the home screen and the keyboard that the device needs.
#[tauri::command]
pub async fn prepare_desktop(state: State<'_, AppState>, id: String) -> Result<(), EmulatorError> {
    state.prepare(&DeviceId(id)).await
}

#[tauri::command]
pub async fn is_keyboard_shown(
    state: State<'_, AppState>,
    id: String,
) -> Result<bool, EmulatorError> {
    Ok(state.is_keyboard_shown(&DeviceId(id)))
}

/// Shows Android's keyboard on the screen, or hides it. The phone remembers it.
#[tauri::command]
pub async fn show_keyboard(
    state: State<'_, AppState>,
    id: String,
    shown: bool,
) -> Result<(), EmulatorError> {
    state.show_keyboard(&DeviceId(id), shown).await
}

/// Gives the desktop the shape of this place in the window, and answers with its
/// new width and height.
#[tauri::command]
pub async fn shape_desktop(
    state: State<'_, AppState>,
    id: String,
    width: f64,
    height: f64,
) -> Result<[u32; 2], EmulatorError> {
    state.shape_desktop(&DeviceId(id), width, height).await
}

#[tauri::command]
pub async fn get_launchables(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<Launchable>, EmulatorError> {
    state.launchables(&DeviceId(id)).await
}

#[tauri::command]
pub async fn get_windows(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<Window>, EmulatorError> {
    state.open_windows(&DeviceId(id)).await
}

#[tauri::command]
pub async fn open_window(
    state: State<'_, AppState>,
    id: String,
    package: String,
    activity: String,
) -> Result<(), EmulatorError> {
    state.open_window(&DeviceId(id), &package, &activity).await
}

#[tauri::command]
pub async fn resize_window(
    state: State<'_, AppState>,
    id: String,
    task: u32,
    bounds: Bounds,
) -> Result<(), EmulatorError> {
    let change = Change::Resize { bounds };
    state.change_window(&DeviceId(id), task, None, change).await
}

/// `activity` is the one that opens the app, if it has one.
#[tauri::command]
pub async fn maximize_window(
    state: State<'_, AppState>,
    id: String,
    task: u32,
    activity: Option<String>,
) -> Result<(), EmulatorError> {
    state
        .change_window(&DeviceId(id), task, activity.as_deref(), Change::Maximize)
        .await
}

/// `bounds` are those from before, if the page knows them.
#[tauri::command]
pub async fn restore_window(
    state: State<'_, AppState>,
    id: String,
    task: u32,
    activity: Option<String>,
    bounds: Option<Bounds>,
) -> Result<(), EmulatorError> {
    state
        .restore_window(&DeviceId(id), task, activity.as_deref(), bounds)
        .await
}

#[tauri::command]
pub async fn minimize_window(
    state: State<'_, AppState>,
    id: String,
    task: u32,
) -> Result<(), EmulatorError> {
    state
        .change_window(&DeviceId(id), task, None, Change::Minimize)
        .await
}

/// Whether the app of this window only knows the shape of a phone.
#[tauri::command]
pub async fn stays_upright(
    state: State<'_, AppState>,
    id: String,
    task: u32,
) -> Result<bool, EmulatorError> {
    state.stays_upright(&DeviceId(id), task).await
}

/// Whether a text field waits for keys, or sound plays.
#[tauri::command]
pub async fn is_busy(state: State<'_, AppState>, id: String) -> Result<bool, EmulatorError> {
    state.is_busy(&DeviceId(id)).await
}

/// Builds an app again where it was, with the size of its window. `false` if
/// Android could not.
#[tauri::command]
pub async fn refresh_window(
    state: State<'_, AppState>,
    id: String,
    task: u32,
    activity: String,
) -> Result<bool, EmulatorError> {
    state.refresh_window(&DeviceId(id), task, &activity).await
}

/// Undoes a Back that has put an app away.
#[tauri::command]
pub async fn bring_back(
    state: State<'_, AppState>,
    id: String,
    package: String,
    activity: String,
    framed: bool,
) -> Result<(), EmulatorError> {
    state
        .bring_back(&DeviceId(id), &package, &activity, framed)
        .await
}

/// Starts an app again, in its window and with the size of that.
#[tauri::command]
pub async fn fit_window(
    state: State<'_, AppState>,
    id: String,
    task: u32,
    activity: String,
) -> Result<(), EmulatorError> {
    state.fit_window(&DeviceId(id), task, &activity).await
}

#[tauri::command]
pub async fn is_online(state: State<'_, AppState>, id: String) -> Result<bool, EmulatorError> {
    state.is_online(&DeviceId(id)).await
}

/// Opens Android's own panel for the Wi-Fi.
#[tauri::command]
pub async fn show_network(state: State<'_, AppState>, id: String) -> Result<(), EmulatorError> {
    state.show_network(&DeviceId(id)).await
}

#[tauri::command]
pub async fn arrange_dock(
    state: State<'_, AppState>,
    id: String,
    packages: Vec<String>,
) -> Result<(), EmulatorError> {
    state.arrange_dock(&DeviceId(id), &packages).await
}

#[tauri::command]
pub async fn get_wallpaper(
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<Wallpaper>, EmulatorError> {
    Ok(state.wallpaper(&DeviceId(id)))
}

#[tauri::command]
pub async fn keep_app(
    state: State<'_, AppState>,
    id: String,
    package: String,
    place: Place,
    kept: bool,
) -> Result<(), EmulatorError> {
    state.keep_app(&DeviceId(id), &package, place, kept).await
}

#[tauri::command]
pub async fn close_app(
    state: State<'_, AppState>,
    id: String,
    package: String,
) -> Result<(), EmulatorError> {
    state.close_app(&DeviceId(id), &package).await
}

#[tauri::command]
pub async fn close_all_apps(state: State<'_, AppState>, id: String) -> Result<(), EmulatorError> {
    state.close_all_apps(&DeviceId(id)).await
}

#[tauri::command]
pub async fn free_memory(state: State<'_, AppState>, id: String) -> Result<u64, EmulatorError> {
    state.free_memory(&DeviceId(id)).await
}

#[tauri::command]
pub async fn show_notifications(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), EmulatorError> {
    state.show_notifications(&DeviceId(id)).await
}

/// The lake in one light, or in the one of the hour.
#[tauri::command]
pub async fn set_wallpaper(
    state: State<'_, AppState>,
    id: String,
    light: Light,
) -> Result<(), EmulatorError> {
    state.set_lake(&DeviceId(id), light).await
}

/// One of the photos that come with ThabiPhone.
#[tauri::command]
pub async fn set_photo(
    state: State<'_, AppState>,
    id: String,
    photo: String,
) -> Result<(), EmulatorError> {
    state.set_photo(&DeviceId(id), &photo).await
}

/// Lets the person choose a picture, which becomes Android's wallpaper.
#[tauri::command]
pub async fn choose_wallpaper<R: Runtime>(
    window: WebviewWindow<R>,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), EmulatorError> {
    let picture = rfd::AsyncFileDialog::new()
        .set_parent(&window)
        .add_filter("Picture", &wallpaper::ENDINGS)
        .pick_file()
        .await;
    match picture {
        Some(picture) => state.set_wallpaper(&DeviceId(id), picture.path()).await,
        None => Ok(()),
    }
}

/// Opens Android's own choice of wallpapers.
#[tauri::command]
pub async fn more_wallpapers(state: State<'_, AppState>, id: String) -> Result<(), EmulatorError> {
    state.more_wallpapers(&DeviceId(id)).await
}

/// Tells what the person does inside the desktop. Apps that are closed with the
/// X of their window are let go meanwhile. Answers when Android has ended.
#[tauri::command]
pub async fn follow_desktop(
    state: State<'_, AppState>,
    id: String,
    happened: Channel<Happening>,
) -> Result<(), EmulatorError> {
    let id = DeviceId(id);
    let mut happenings = state.happenings(&id).await?;
    if let Err(error) = state.tell_about_notes(&id).await {
        tracing::warn!(%error, "Android does not know about the notifications");
    }
    if !state.has_wallpaper(&id) {
        state.copy_wallpaper(&id).await;
        let _ = happened.send(Happening::Wallpaper);
    }
    while let Some(happening) = happenings.recv().await {
        if happening == Happening::Sound {
            state.look_again();
            continue;
        }
        if happening == Happening::Note {
            if let Err(error) = state.show_notes(&id).await {
                tracing::warn!(%error, "a notification is not shown");
            }
            continue;
        }
        if happening == Happening::Wallpaper {
            state.copy_wallpaper(&id).await;
        }
        if happened.send(happening).is_err() {
            break;
        }
    }
    Ok(())
}
