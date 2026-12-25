//! Shuts Android down before ThabiPhone quits.
//!
//! Closing the last window and the Quit menu item both end in
//! [`AppHandle::exit`], which waits here until Android has ended. Closing the
//! phone while the manager is open shuts Android down as well, but ThabiPhone
//! stays. Quit in the Dock takes the same way. macOS gives no chance to wait at
//! logout. Then the last event does the same work while the app is
//! already closing.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Emitter, Manager, RunEvent, Runtime, State, WindowEvent};

use crate::core::AppState;
use crate::engine::StopMode;
use crate::errors::EmulatorError;
use crate::windows::PHONE;

/// Android is shutting down, and ThabiPhone quits afterwards.
const QUITTING: &str = "quitting";
/// Android did not shut down, so ThabiPhone stays open. Carries the error.
const QUIT_FAILED: &str = "quit-failed";

#[derive(Default)]
pub struct Quit {
    /// Set while Android is shutting down.
    waiting: AtomicBool,
    /// Whether ThabiPhone ends afterwards, and not only the phone window.
    everything: AtomicBool,
    ready: AtomicBool,
}

/// Whether Android is shutting down because ThabiPhone or its window closes.
pub fn is_closing<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.state::<Quit>().waiting.load(Ordering::Relaxed)
}

pub fn on_event<R: Runtime>(app: &AppHandle<R>, event: RunEvent) {
    match event {
        // The window has to stay to show what is happening.
        RunEvent::WindowEvent {
            label,
            event: WindowEvent::CloseRequested { api, .. },
            ..
        } => {
            if app.webview_windows().len() == 1 {
                api.prevent_close();
                app.exit(0);
            } else if label == PHONE {
                api.prevent_close();
                begin(app);
            }
        }
        RunEvent::ExitRequested { api, .. } => {
            let quit = app.state::<Quit>();
            if quit.ready.load(Ordering::Relaxed) {
                return;
            }
            api.prevent_exit();
            quit.everything.store(true, Ordering::Relaxed);
            begin(app);
        }
        // Everything has ended before. Waiting here is dangerous: the answers to
        // the page need this thread, so both could wait for each other forever.
        RunEvent::Exit if app.state::<Quit>().ready.load(Ordering::Relaxed) => {
            tracing::info!("ThabiPhone ended");
        }
        RunEvent::Exit => tauri::async_runtime::block_on(async {
            let state = app.state::<AppState>();
            if let Err(error) = state.close_active_device().await {
                tracing::error!(%error, "Android did not shut down, so it is ended");
                if let Err(error) = state.stop_active_device(StopMode::Force).await {
                    tracing::error!(%error, "Android could not be ended");
                }
            }
            state.close_engine().await;
            tracing::info!("ThabiPhone ended");
        }),
        _ => {}
    }
}

/// Answers macOS, which wants to end the app. If Android has to end first, the
/// app begins with that and ends by itself.
#[cfg(target_os = "macos")]
pub fn may_end<R: Runtime>(app: &AppHandle<R>) -> bool {
    let ready = app.state::<Quit>().ready.load(Ordering::Relaxed);
    if !ready {
        app.exit(0);
    }
    ready
}

fn begin<R: Runtime>(app: &AppHandle<R>) {
    let quit = app.state::<Quit>();
    if !quit.waiting.swap(true, Ordering::Relaxed) {
        tauri::async_runtime::spawn(shut_down(app.clone()));
    }
}

async fn shut_down<R: Runtime>(app: AppHandle<R>) {
    let state = app.state::<AppState>();
    let quit = app.state::<Quit>();
    if state.active_device().await.is_some() {
        tell(&app, QUITTING, ());
    }
    match state.close_active_device().await {
        Ok(()) => finish(&app).await,
        Err(error) => {
            tracing::error!(%error, "the windows stay open");
            quit.waiting.store(false, Ordering::Relaxed);
            tell(&app, QUIT_FAILED, &error);
            quit.everything.store(false, Ordering::Relaxed);
        }
    }
}

/// Android has ended, so the phone window or all of ThabiPhone can go.
async fn finish<R: Runtime>(app: &AppHandle<R>) {
    let quit = app.state::<Quit>();
    match app.get_webview_window(PHONE) {
        Some(phone)
            if !quit.everything.load(Ordering::Relaxed) && app.webview_windows().len() > 1 =>
        {
            quit.waiting.store(false, Ordering::Relaxed);
            app.state::<AppState>().allow_starts();
            if let Err(error) = phone.destroy() {
                tracing::error!(%error, "the phone window could not be closed");
            }
        }
        _ => {
            app.state::<AppState>().close_engine().await;
            quit.ready.store(true, Ordering::Relaxed);
            app.exit(0);
        }
    }
}

/// Ends Android without a clean shutdown, after the person has agreed to it.
#[tauri::command]
pub async fn force_quit<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> Result<(), EmulatorError> {
    state.stop_active_device(StopMode::Force).await?;
    finish(&app).await;
    Ok(())
}

fn tell<R: Runtime>(app: &AppHandle<R>, event: &str, payload: impl serde::Serialize + Clone) {
    // The manager stays when only the phone closes, so it is not told.
    let told = if app.state::<Quit>().everything.load(Ordering::Relaxed)
        || app.get_webview_window(PHONE).is_none()
    {
        app.emit(event, payload)
    } else {
        app.emit_to(PHONE, event, payload)
    };
    if let Err(error) = told {
        tracing::warn!(%error, event, "the interface was not told");
    }
}

/// Replaces the standard Quit item, which ends the app without asking it.
#[cfg(target_os = "macos")]
pub fn menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<tauri::menu::Menu<R>> {
    use tauri::menu::{Menu, MenuItem};

    let menu = Menu::default(app)?;
    if let Some(item) = menu.items()?.first()
        && let Some(app_menu) = item.as_submenu()
    {
        let last = app_menu.items()?.len().saturating_sub(1);
        app_menu.remove_at(last)?;
        let title = format!("Quit {}", app.package_info().name);
        app_menu.append(&MenuItem::with_id(app, "quit", title, true, Some("Cmd+Q"))?)?;
    }
    app.on_menu_event(|app, event| {
        if event.id() == "quit" {
            app.exit(0);
        }
    });
    Ok(menu)
}
