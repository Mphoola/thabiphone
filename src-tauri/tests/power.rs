//! Locks a real Android, sends it to sleep and starts it again, with and
//! without an invented code. Like `lock.rs`, it uses a data folder of
//! ThabiPhone that has a phone without a code.

mod common;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use thabiphone_lib::adb::lock::Kind;
use thabiphone_lib::core::AppState;
use thabiphone_lib::core::lock::Code;
use thabiphone_lib::device::DeviceStatus;
use thabiphone_lib::engine::StopMode;
use thabiphone_lib::engine::android_emulator::AndroidEmulator;
use thabiphone_lib::image::library::ImageLibrary;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "starts real Android with the data in THABIPHONE_TEST_DATA"]
async fn it_locks_and_sleeps_until_the_person_wakes_it() {
    let data = PathBuf::from(std::env::var_os("THABIPHONE_TEST_DATA").expect("no data folder"));
    let sdk = common::engine();
    let adb = sdk.adb();
    let state = Arc::new(AppState::new(
        &data.join("thabiphone.db"),
        Some(Arc::new(AndroidEmulator::new(sdk, data.join("engine")))),
        ImageLibrary::new(data.join("images"), None, vec![]),
        data.join("devices"),
    ));
    let id = state.devices().await.unwrap().devices[0].profile.id.clone();
    let mut status = state.start_device(&id).await.unwrap();
    (status.wait_for(|status| *status == DeviceStatus::Running))
        .await
        .unwrap();
    let real = thabiphone_lib::platform::real_path(&data.join("devices").join(&id.0)).unwrap();
    let serial = common::serial(&adb, &real);
    let shell = |command: &str| common::shell(&adb, &serial, command);
    let begin = Instant::now();
    let say = |what: &str| println!("{what}: at {:.1} s", begin.elapsed().as_secs_f32());
    let is = |wanted: DeviceStatus, now: DeviceStatus| assert_eq!(now, wanted);

    assert!(!state.lock_device(&id).await.unwrap(), "it has a code");
    say("nothing to lock");
    let playing = state.is_working(&id).await.unwrap();
    println!("something runs: {playing}");
    state.sleep_device(&id).await.unwrap();
    is(DeviceStatus::Paused, *status.borrow());
    // The window got the focus, which is no wish to wake it.
    state.come_back().await;
    is(DeviceStatus::Paused, *status.borrow());
    state.wake_device(&id).await.unwrap();
    is(DeviceStatus::Running, *status.borrow());
    assert_eq!(state.lock(&id).await.unwrap(), None);
    say("slept without a code");

    shell(
        "while ! service list | grep -q android.service.gatekeeper; do sleep 0.1; done; \
         am start -W -a android.settings.SETTINGS; locksettings set-pin 2580",
    );
    let open = || shell("dumpsys activity activities | grep -c 'Task{.*settings'");
    let before = open();
    let now = Instant::now();
    assert!(state.lock_device(&id).await.unwrap());
    println!("locking took {:.1} s", now.elapsed().as_secs_f32());
    assert_eq!(state.lock(&id).await.unwrap(), Some(Kind::Pin));
    let pin = || Code::Text("2580".into());
    assert!(state.unlock(&id, pin()).await.unwrap().is_none());
    assert_eq!(open(), before, "an open app is gone");
    say("locked and opened");

    let now = Instant::now();
    state.sleep_device(&id).await.unwrap();
    println!("falling asleep took {:.1} s", now.elapsed().as_secs_f32());
    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    state.wake_device(&id).await.unwrap();
    // It was locked before, so there is no moment without the lock.
    assert_eq!(state.lock(&id).await.unwrap(), Some(Kind::Pin));
    assert!(state.unlock(&id, pin()).await.unwrap().is_none());
    say("slept with a code");

    // Closing a sleeping phone saves it, and it is still locked afterwards.
    state.sleep_device(&id).await.unwrap();
    state.stop_device(&id, StopMode::Save).await.unwrap();
    say("saved while it slept");
    let mut status = state.start_device(&id).await.unwrap();
    (status.wait_for(|status| *status == DeviceStatus::Running))
        .await
        .unwrap();
    assert_eq!(state.lock(&id).await.unwrap(), Some(Kind::Pin));
    assert!(state.unlock(&id, pin()).await.unwrap().is_none());
    say("started again");

    let mut status = state.restart_device(&id).await.unwrap();
    (status.wait_for(|status| *status == DeviceStatus::Running))
        .await
        .unwrap();
    say("restarted from the beginning");
    let mut lock = None;
    while lock.is_none() && begin.elapsed().as_secs() < 170 {
        lock = state.lock(&id).await.unwrap();
    }
    assert_eq!(lock, Some(Kind::Pin));
    assert!(state.unlock(&id, pin()).await.unwrap().is_none());
    shell("locksettings clear --old 2580");
    state.stop_device(&id, StopMode::Save).await.unwrap();
    say("closed");
}
