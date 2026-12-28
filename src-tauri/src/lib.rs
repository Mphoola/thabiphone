pub mod adb;
pub mod apk;
pub mod bundle;
pub mod commands;
pub mod config;
pub mod core;
pub mod device;
mod dropping;
pub mod engine;
pub mod errors;
mod icon;
pub mod image;
mod launchers;
pub mod licences;
pub mod platform;
mod quit;
pub mod resources;
pub mod storage;
mod windows;

use std::path::PathBuf;
use std::sync::Arc;

use tauri::{App, Emitter, Manager, RunEvent, WindowEvent};

use crate::core::first_phone::Opening;
use crate::core::{AppState, logging};
use crate::engine::VirtualizationBackend;
use crate::engine::android_emulator::{AndroidEmulator, locate::Places, sdk::Sdk, server};
use crate::image::{catalog, library::ImageLibrary};
use crate::licences::Licences;

const DATABASE_FILE: &str = "thabiphone.db";

pub fn run() {
    #[cfg(windows)]
    if let Some(code) = platform::virtualization::answer() {
        std::process::exit(code);
    }
    // SAFETY: nothing else runs in ThabiPhone yet.
    unsafe { server::separate() };
    #[cfg(windows)]
    platform::use_hidden_console();
    tauri::Builder::default()
        .setup(setup)
        .invoke_handler(tauri::generate_handler![
            commands::get_platform_info,
            commands::switch_on_virtualization,
            commands::open_firmware_settings,
            commands::restart_computer,
            commands::get_settings,
            commands::update_settings,
            commands::open_shared_folder,
            commands::get_engine_status,
            commands::get_licences,
            commands::get_images,
            commands::download_image,
            commands::cancel_image_download,
            commands::discard_image_download,
            commands::select_image,
            commands::remove_image,
            commands::devices::get_devices,
            commands::devices::create_device,
            commands::devices::create_first_phone,
            commands::devices::update_device,
            commands::devices::delete_device,
            commands::devices::start_device,
            commands::devices::stop_device,
            commands::devices::restart_device,
            commands::screen::open_screen,
            commands::screen::next_frame,
            commands::screen::draw_screen,
            commands::screen::place_screen,
            commands::screen::cover_arrows,
            commands::screen::place_glass,
            commands::screen::close_screen,
            commands::screen::send_input,
            commands::screen::toggle_sound,
            commands::screen::rotate_device,
            commands::screen::paste,
            commands::screen::take_screenshot,
            commands::screen::is_fullscreen,
            commands::screen::set_fullscreen,
            commands::applications::get_applications,
            commands::applications::choose_apk,
            commands::applications::install_apk,
            commands::applications::send_files,
            commands::applications::open_application,
            commands::applications::uninstall_application,
            commands::applications::get_history,
            commands::desktop::prepare_desktop,
            commands::desktop::shape_desktop,
            commands::desktop::is_keyboard_shown,
            commands::desktop::show_keyboard,
            commands::desktop::get_launchables,
            commands::desktop::get_windows,
            commands::desktop::open_window,
            commands::desktop::resize_window,
            commands::desktop::maximize_window,
            commands::desktop::restore_window,
            commands::desktop::minimize_window,
            commands::desktop::stays_upright,
            commands::desktop::is_busy,
            commands::desktop::refresh_window,
            commands::desktop::bring_back,
            commands::desktop::fit_window,
            commands::desktop::is_online,
            commands::desktop::show_network,
            commands::desktop::arrange_dock,
            commands::desktop::get_wallpaper,
            commands::desktop::keep_app,
            commands::desktop::close_app,
            commands::desktop::close_all_apps,
            commands::desktop::free_memory,
            commands::desktop::follow_desktop,
            commands::desktop::set_wallpaper,
            commands::desktop::set_photo,
            commands::desktop::choose_wallpaper,
            commands::desktop::more_wallpapers,
            commands::desktop::show_notifications,
            commands::connection::get_connection,
            commands::connection::get_developer,
            commands::connection::add_port,
            commands::connection::remove_port,
            commands::launchers::get_mac_apps,
            commands::launchers::add_to_mac,
            commands::launchers::remove_from_mac,
            commands::launchers::take_app,
            commands::lock::expects_lock,
            commands::lock::get_lock,
            commands::lock::open_lock,
            commands::lock::unlock,
            commands::notes::get_notes,
            commands::notes::choose_notes,
            commands::power::lock_device,
            commands::power::choose_code,
            commands::power::is_working,
            commands::power::sleep_device,
            commands::power::close_phone,
            commands::recording::record_screen,
            commands::recording::stop_recording,
            commands::resources::get_load,
            commands::resources::get_usage,
            commands::windows::show_phone,
            commands::windows::show_manager,
            commands::windows::shape_phone,
            commands::windows::set_mini,
            commands::windows::phone_seen,
            quit::force_quit,
        ])
        .manage(quit::Quit::default())
        .manage(windows::PhoneShape::default())
        .manage(launchers::Asked::default())
        .manage(tokio::sync::Mutex::new(
            platform::picture::Pictures::default(),
        ))
        .manage(commands::screen::Covers::default())
        .build(tauri::generate_context!())
        .expect("ThabiPhone could not start")
        .run(|app, event| match event {
            RunEvent::WindowEvent {
                label,
                event: WindowEvent::DragDrop(event),
                ..
            } => dropping::on_event(app, &label, event),
            RunEvent::WindowEvent {
                event: WindowEvent::Focused(focused),
                ..
            } => attend(app, focused),
            #[cfg(target_os = "macos")]
            RunEvent::Opened { urls } => {
                launchers::on_opened(app, urls.iter().map(|url| url.as_str()));
            }
            event => quit::on_event(app, event),
        });
}

/// Android gets all of the computer's cores at once when ThabiPhone is in front.
fn attend<R: tauri::Runtime>(app: &tauri::AppHandle<R>, focused: bool) {
    let mut windows = app.webview_windows().into_values();
    let front = focused || windows.any(|window| window.is_focused().unwrap_or(false));
    app.state::<AppState>().set_front(front);
    if front {
        let app = app.clone();
        tauri::async_runtime::spawn(async move { app.state::<AppState>().come_back().await });
    }
}

fn setup(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    if let Err(error) = logging::init(&app.path().app_log_dir()?) {
        eprintln!("ThabiPhone continues without logs: {error}");
    }
    tracing::info!(version = %app.package_info().version, "ThabiPhone started");

    let data_folder = app.path().app_data_dir()?;
    // Windows' longer way of writing it is not for other programs.
    let resources = app.path().resource_dir().ok();
    let resources = resources.map(|folder| platform::real_path(&folder).unwrap_or(folder));
    let places = Places::new(resources);
    let images = ImageLibrary::new(
        data_folder.join("images"),
        places.images(),
        catalog::for_this_computer(),
    );
    let state = AppState::new(
        &data_folder.join(DATABASE_FILE),
        places
            .engine()
            .map(|sdk| engine(sdk, data_folder.join("engine"))),
        images,
        data_folder.join("devices"),
    )
    .with_home_app(places.home_app())
    .with_photos(places.photos())
    .with_desktop_height(windows::desktop_height());

    app.manage(state);
    app.manage(Licences(places.packed()));

    #[cfg(target_os = "macos")]
    {
        app.set_menu(quit::menu(app.handle())?)?;
        let handle = app.handle().clone();
        platform::quitting::ask_before_quitting(move || quit::may_end(&handle));
    }

    let handle = app.handle().clone();
    platform::notes::when_clicked(move |target| commands::notes::open(&handle, target));

    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        handle.state::<AppState>().stop_leftovers().await;
    });

    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        let tell = || {
            if let Err(error) = handle.emit(commands::connection::DEVELOPER_CHANGED, ()) {
                tracing::warn!(%error, "the windows were not told about developer mode");
            }
        };
        handle.state::<AppState>().follow_developer(tell).await;
    });

    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        handle.state::<AppState>().follow_attention().await;
    });

    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        handle.state::<AppState>().follow_watching().await;
    });

    #[cfg(unix)]
    {
        let handle = app.handle().clone();
        let folder = commands::shared_folder(&handle)?;
        tauri::async_runtime::spawn(async move {
            let tell = |problem| {
                if let Err(error) = handle.emit(commands::SHARED_PROBLEM, problem) {
                    tracing::warn!(%error, "the window was not told about the shared folder");
                }
            };
            handle.state::<AppState>().follow_shared(folder, tell).await;
        });
    }

    // The windows are created here, not from the configuration file, because
    // the settings decide which one opens.
    let handle = app.handle();
    let state = handle.state::<AppState>();
    let mut opening = tauri::async_runtime::block_on(state.opening());
    // An app needs its phone, whatever else would open.
    if opening == Opening::Manager
        && handle.state::<launchers::Asked>().is_waiting()
        && let Some(id) = tauri::async_runtime::block_on(state.phone_for_app())
    {
        opening = Opening::Phone(id);
    }
    match opening {
        Opening::Phone(id) => windows::open_phone(handle, &id, true)?,
        Opening::FirstPhone => windows::open_first_phone(handle)?,
        Opening::Manager => windows::open_manager(handle)?,
    }
    Ok(())
}

/// The only place that names a specific engine.
fn engine(sdk: Sdk, home: PathBuf) -> Arc<dyn VirtualizationBackend> {
    let version = sdk.emulator_version().unwrap_or_default();
    let own = sdk.is_own();
    tracing::info!(folder = %sdk.root().display(), version, own, "engine found");
    Arc::new(AndroidEmulator::new(sdk, home))
}
