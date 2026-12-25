//! Calls the commands through Tauri's message layer, as the interface does.

use std::path::Path;

use serde_json::{Value, json};
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{
    INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
};
use tauri::webview::InvokeRequest;
use tauri::{App, WebviewWindow, WebviewWindowBuilder};
use thabiphone_lib::commands;
use thabiphone_lib::core::AppState;
use thabiphone_lib::image::host_abi;
use thabiphone_lib::image::library::ImageLibrary;

fn open(database: &Path) -> (App<MockRuntime>, WebviewWindow<MockRuntime>) {
    let app = mock_builder()
        .manage(AppState::new(
            database,
            None,
            ImageLibrary::new(
                database.with_file_name("images"),
                Some(database.with_file_name("sdk")),
                vec![],
            ),
            database.with_file_name("devices"),
        ))
        .invoke_handler(tauri::generate_handler![
            commands::get_platform_info,
            commands::get_settings,
            commands::update_settings,
            commands::get_engine_status,
            commands::get_images,
            commands::select_image,
            commands::devices::get_devices,
            commands::devices::create_device,
            commands::devices::update_device,
            commands::devices::start_device,
        ])
        .build(mock_context(noop_assets()))
        .unwrap();
    let window = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    (app, window)
}

fn call(window: &WebviewWindow<MockRuntime>, command: &str, body: Value) -> Result<Value, Value> {
    let url = if cfg!(windows) {
        "http://tauri.localhost"
    } else {
        "tauri://localhost"
    };
    get_ipc_response(
        window,
        InvokeRequest {
            cmd: command.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: url.parse().unwrap(),
            body: InvokeBody::Json(body),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        },
    )
    .map(|response| response.deserialize().unwrap())
}

#[test]
fn a_changed_theme_is_still_there_after_a_restart() {
    let folder = tempfile::tempdir().unwrap();
    let database = folder.path().join("thabiphone.db");

    {
        let (_app, window) = open(&database);
        assert_eq!(
            call(&window, "get_settings", json!({})),
            Ok(
                json!({ "theme": "system", "startLastDevice": true, "pauseWhenMinimized": false, "continueAndroid": true, "developerMode": false, "ecoMode": true, "sleepAfterMinutes": 10, "sharedFolder": false })
            )
        );
        assert_eq!(
            call(
                &window,
                "update_settings",
                json!({ "theme": "dark", "startLastDevice": false, "pauseWhenMinimized": true, "continueAndroid": true, "developerMode": true, "ecoMode": false, "sleepAfterMinutes": 30, "sharedFolder": false })
            ),
            Ok(
                json!({ "theme": "dark", "startLastDevice": false, "pauseWhenMinimized": true, "continueAndroid": true, "developerMode": true, "ecoMode": false, "sleepAfterMinutes": 30, "sharedFolder": false })
            )
        );
    }

    let (_app, window) = open(&database);
    assert_eq!(
        call(&window, "get_settings", json!({})),
        Ok(
            json!({ "theme": "dark", "startLastDevice": false, "pauseWhenMinimized": true, "continueAndroid": true, "developerMode": true, "ecoMode": false, "sleepAfterMinutes": 30, "sharedFolder": false })
        )
    );
}

#[test]
fn a_rejected_value_returns_a_typed_error_and_changes_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let (_app, window) = open(&folder.path().join("thabiphone.db"));

    let error = call(
        &window,
        "update_settings",
        json!({ "theme": "purple", "startLastDevice": true, "pauseWhenMinimized": false, "continueAndroid": true, "developerMode": false, "ecoMode": true, "sleepAfterMinutes": 10, "sharedFolder": false }),
    )
    .unwrap_err();

    assert_eq!(error["code"], "invalid_setting");
    assert!(error["message"].as_str().unwrap().contains("purple"));
    assert_eq!(
        call(&window, "get_settings", json!({})),
        Ok(
            json!({ "theme": "system", "startLastDevice": true, "pauseWhenMinimized": false, "continueAndroid": true, "developerMode": false, "ecoMode": true, "sleepAfterMinutes": 10, "sharedFolder": false })
        )
    );
}

#[test]
fn platform_and_engine_answers_have_the_shape_the_interface_reads() {
    let folder = tempfile::tempdir().unwrap();
    let (_app, window) = open(&folder.path().join("thabiphone.db"));

    let platform = call(&window, "get_platform_info", json!({})).unwrap();
    for text in ["osName", "osVersion", "architecture", "chip"] {
        assert!(platform[text].is_string(), "{text}");
    }
    assert!(platform["cpuCores"].is_u64());
    assert!(platform["totalMemoryBytes"].is_u64());
    assert!(platform["hypervisor"]["name"].is_string());

    assert_eq!(
        call(&window, "get_engine_status", json!({})),
        Ok(json!({ "state": "notInstalled" }))
    );
}

#[test]
fn a_created_and_edited_device_is_still_there_after_a_restart() {
    let folder = tempfile::tempdir().unwrap();
    let database = folder.path().join("thabiphone.db");
    let image = folder.path().join("sdk/android-34/default/any");
    std::fs::create_dir_all(&image).unwrap();
    for (name, text) in [
        (
            "source.properties",
            format!(
                "Pkg.Revision=4\nAndroidVersion.ApiLevel=34\nSystemImage.Abi={}\nSystemImage.TagId=default\n",
                host_abi()
            ),
        ),
        ("system.img", String::new()),
        ("ramdisk.img", String::new()),
        ("kernel-ranchu", String::new()),
    ] {
        std::fs::write(image.join(name), text).unwrap();
    }

    let id = {
        let (_app, window) = open(&database);
        let images = call(&window, "get_images", json!({})).unwrap();
        let mut device = json!({
            "name": " My phone ",
            "imageId": images["installed"][0]["id"],
            "memoryMb": 1536,
            "cpuCores": 1,
            "storageMb": 8192,
            "resolution": "720p",
            "frameRate": 30, "vulkan": false, "camera": false, "microphone": false,
        });
        let created = call(&window, "create_device", json!({ "device": device })).unwrap();
        let listed = &created["devices"][0];
        assert_eq!(listed["name"], "My phone");
        assert_eq!(listed["status"], "stopped");
        assert_eq!(listed["android"], "Android 14");
        assert_eq!(listed["abi"], host_abi());
        assert_eq!(created["choices"]["defaults"]["resolution"], "desktop");

        device["memoryMb"] = json!(1_000_000);
        let error = call(&window, "create_device", json!({ "device": device })).unwrap_err();
        assert_eq!(error["code"], "invalid_device");

        let id = listed["id"].clone();
        let settings = json!({
            "name": "Work", "memoryMb": 1536, "cpuCores": 1, "resolution": "1080p", "frameRate": 60, "vulkan": true,
            "camera": false, "microphone": true,
        });
        call(
            &window,
            "update_device",
            json!({ "id": id, "settings": settings }),
        )
        .unwrap();

        let error = call(&window, "start_device", json!({ "id": id })).unwrap_err();
        assert_eq!(error["code"], "engine_not_found");
        id
    };

    let (_app, window) = open(&database);
    let devices = call(&window, "get_devices", json!({})).unwrap()["devices"].clone();
    assert_eq!(devices.as_array().unwrap().len(), 1);
    assert_eq!(devices[0]["id"], id);
    assert_eq!(devices[0]["name"], "Work");
    assert_eq!(devices[0]["resolution"], "1080p");
    assert_eq!(devices[0]["frameRate"], 60);
    assert_eq!(devices[0]["vulkan"], true);
    assert_eq!(devices[0]["camera"], false);
    assert_eq!(devices[0]["microphone"], true);
}
