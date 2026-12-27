//! A crash can take the home app out of a real Android. Like `lock.rs`, this
//! uses a data folder of ThabiPhone that has a desktop phone.

mod common;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use thabiphone_lib::core::AppState;
use thabiphone_lib::device::DeviceStatus;
use thabiphone_lib::engine::StopMode;
use thabiphone_lib::engine::android_emulator::AndroidEmulator;
use thabiphone_lib::image::library::ImageLibrary;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "starts real Android with the data in THABIPHONE_TEST_DATA"]
async fn a_lost_home_app_comes_back() {
    let data = PathBuf::from(std::env::var_os("THABIPHONE_TEST_DATA").expect("no data folder"));
    let sdk = common::engine();
    let adb = sdk.adb();
    let engine = Arc::new(AndroidEmulator::new(sdk, data.join("engine")));
    let home = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("home.apk");
    let state = AppState::new(
        &data.join("thabiphone.db"),
        Some(engine),
        ImageLibrary::new(data.join("images"), None, vec![]),
        data.join("devices"),
    )
    .with_home_app(Some(home))
    .with_desktop_height(960);
    let id = state.devices().await.unwrap().devices[0].profile.id.clone();
    let mut status = state.start_device(&id).await.unwrap();
    (status.wait_for(|status| *status == DeviceStatus::Running))
        .await
        .unwrap();
    let real = thabiphone_lib::platform::real_path(&data.join("devices").join(&id.0)).unwrap();
    let serial = common::serial(&adb, &real);
    let shell = |command: &str| common::shell(&adb, &serial, command);
    state.prepare(&id).await.unwrap();

    shell("pm uninstall com.thabiphone.home");
    let begin = Instant::now();
    let apps = state.launchables(&id).await.unwrap();
    println!("back after {:.1} s", begin.elapsed().as_secs_f32());
    assert!(!apps.is_empty());
    let front = shell(
        "cmd package resolve-activity --brief -a android.intent.action.MAIN -c android.intent.category.HOME",
    );
    assert!(front.contains("com.thabiphone.home/.Desktop"), "{front}");
    state.stop_device(&id, StopMode::Save).await.unwrap();
}
