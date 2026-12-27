//! Lets a real Android send notifications to ThabiPhone. macOS shows none of
//! them here, because only a person may allow that. Like `lock.rs`, it uses a
//! data folder of ThabiPhone that has a desktop phone.

mod common;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use thabiphone_lib::adb::closing::Happening;
use thabiphone_lib::adb::notes::shown;
use thabiphone_lib::config::NoteSettings;
use thabiphone_lib::core::AppState;
use thabiphone_lib::device::DeviceStatus;
use thabiphone_lib::engine::StopMode;
use thabiphone_lib::engine::VirtualizationBackend;
use thabiphone_lib::engine::android_emulator::AndroidEmulator;
use thabiphone_lib::image::library::ImageLibrary;
use tokio::time::timeout;

/// Android's own shell sends them.
const SENDER: &str = "com.android.shell";

#[tokio::test(flavor = "multi_thread")]
#[ignore = "starts real Android with the data in THABIPHONE_TEST_DATA"]
async fn only_chosen_apps_get_through_and_only_while_it_is_on() {
    let data = PathBuf::from(std::env::var_os("THABIPHONE_TEST_DATA").expect("no data folder"));
    let sdk = common::engine();
    let adb = sdk.adb();
    let engine = Arc::new(AndroidEmulator::new(sdk, data.join("engine")));
    let home = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("home.apk");
    let state = AppState::new(
        &data.join("thabiphone.db"),
        Some(engine.clone()),
        ImageLibrary::new(data.join("images"), None, vec![]),
        data.join("devices"),
    )
    .with_home_app(Some(home))
    .with_desktop_height(960);
    let state = Arc::new(state);
    let id = state.devices().await.unwrap().devices[0].profile.id.clone();
    let mut status = state.start_device(&id).await.unwrap();
    (status.wait_for(|status| *status == DeviceStatus::Running))
        .await
        .unwrap();
    state.prepare(&id).await.unwrap();
    let real = thabiphone_lib::platform::real_path(&data.join("devices").join(&id.0)).unwrap();
    let serial = common::serial(&adb, &real);
    let shell = |command: &str| common::shell(&adb, &serial, command);
    let listeners = || shell("dumpsys notification | sed -n '/listeners (.*enabled/,/Live/p'");
    let post = |tag: &str, text: &str| {
        shell(&format!(
            "cmd notification post -t 'A title' {tag} '{text}' >/dev/null"
        ))
    };
    let mut happenings = state.happenings(&id).await.unwrap();
    let mut told = async |time: u64| {
        let news = async {
            while let Some(happening) = happenings.recv().await {
                if matches!(happening, Happening::Note) {
                    return true;
                }
            }
            false
        };
        timeout(Duration::from_secs(time), news)
            .await
            .unwrap_or(false)
    };
    let phone = engine.adb(&id).await.unwrap();

    assert!(!listeners().contains("thabiphone"), "it is off at first");
    post("off", "nobody listens");
    assert!(!told(2).await);

    let mut notes = NoteSettings {
        on: true,
        apps: vec!["org.other".into()],
    };
    state.save_note_settings(&notes).unwrap();
    state.tell_about_notes(&id).await.unwrap();
    assert!(listeners().contains("com.thabiphone.home"));
    tokio::time::sleep(Duration::from_secs(1)).await;
    post("other", "not from a chosen app");
    assert!(!told(2).await);

    notes.apps = vec![SENDER.into()];
    state.save_note_settings(&notes).unwrap();
    state.tell_about_notes(&id).await.unwrap();
    let begin = Instant::now();
    post("chosen", "Your code is 482913");
    assert!(told(5).await, "Android tells nothing");
    let taken = phone.take_notes().await.unwrap();
    println!("there after {:.1} s", begin.elapsed().as_secs_f32());
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0].package, SENDER);
    // The shell does not call them public, so nothing of them leaves Android.
    assert_eq!((&*taken[0].title, &*taken[0].text), ("", ""));
    assert_eq!(
        shown(&taken[0], &notes.apps).unwrap().text,
        "New notification"
    );
    assert!(phone.take_notes().await.unwrap().is_empty(), "read twice");
    assert!(
        !shell("logcat -d -b all | grep -v notification_ | grep -v 'cmd notification' || true")
            .contains("482913")
    );

    // It goes on after a quick start.
    state.stop_device(&id, StopMode::Save).await.unwrap();
    let mut status = state.start_device(&id).await.unwrap();
    (status.wait_for(|status| *status == DeviceStatus::Running))
        .await
        .unwrap();
    state.tell_about_notes(&id).await.unwrap();
    let phone = engine.adb(&id).await.unwrap();
    post("again", "after a quick start");
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(phone.take_notes().await.unwrap().len(), 1);

    notes.on = false;
    state.save_note_settings(&notes).unwrap();
    state.tell_about_notes(&id).await.unwrap();
    assert!(!listeners().contains("thabiphone"));
    post("late", "it is off again");
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(phone.take_notes().await.unwrap().is_empty());
    for tag in ["off", "other", "chosen", "again", "late"] {
        shell(&format!("cmd notification cancel {tag} 2>/dev/null; true"));
    }
    state.stop_device(&id, StopMode::Save).await.unwrap();
}
