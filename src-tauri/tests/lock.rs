//! Opens the screen lock of a real Android with invented codes. Like
//! `recording.rs`, it uses a data folder of ThabiPhone that has a phone
//! without a code.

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
async fn only_the_right_code_opens_the_lock() {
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
    let start = async || {
        let mut status = state.start_device(&id).await.unwrap();
        (status.wait_for(|status| *status == DeviceStatus::Running))
            .await
            .unwrap();
    };
    start().await;
    let real = thabiphone_lib::platform::real_path(&data.join("devices").join(&id.0)).unwrap();
    let serial = common::serial(&adb, &real);
    let shell = |command: &str| common::shell(&adb, &serial, command);
    let shut = "input keyevent KEYCODE_SLEEP; sleep 1; input keyevent KEYCODE_WAKEUP; sleep 1";
    let text = |code: &str| Code::Text(code.into());
    let timed = async |what: &str, code: Code| {
        let begin = Instant::now();
        let answer = state.unlock(&id, code).await.unwrap();
        println!("{what}: {:.1} s, {answer:?}", begin.elapsed().as_secs_f32());
        answer
    };
    assert_eq!(
        state.lock(&id).await.unwrap(),
        None,
        "it has a code already"
    );

    println!(
        "{}",
        shell(&format!(
            "while ! service list | grep -q android.service.gatekeeper; do sleep 0.1; done; \
             for code in 2580 14789 'Kwa cha~7'; do locksettings clear --old \"$code\"; done; \
             locksettings set-pin 2580; {shut}"
        ))
    );
    assert_eq!(state.lock(&id).await.unwrap(), Some(Kind::Pin));
    assert_eq!(state.open_lock(&id).await.unwrap().unwrap().kind, Kind::Pin);
    assert!(timed("wrong PIN", text("1111")).await.is_some());
    assert!(timed("wrong PIN again", text("2222")).await.is_some());
    assert!(timed("right PIN", text("2580")).await.is_none());

    // A quick start has to ask for it too.
    state.stop_device(&id, StopMode::Save).await.unwrap();
    assert!(state.expects_lock(&id));
    start().await;
    assert_eq!(state.lock(&id).await.unwrap(), Some(Kind::Pin));
    assert!(
        timed("PIN after a quick start", text("2580"))
            .await
            .is_none()
    );

    shell(&format!(
        "locksettings clear --old 2580; locksettings set-password 'Kwa cha~7'; {shut}"
    ));
    assert!(timed("wrong password", text("nothing")).await.is_some());
    assert!(timed("right password", text("Kwa cha~7")).await.is_none());

    shell(&format!(
        "locksettings clear --old 'Kwa cha~7'; locksettings set-pattern 14789; {shut}"
    ));
    let drawn = |points: &[u8]| Code::Pattern(points.into());
    assert!(timed("wrong pattern", drawn(&[0, 1, 2, 5])).await.is_some());
    assert!(
        timed("right pattern", drawn(&[0, 3, 6, 7, 8]))
            .await
            .is_none()
    );

    if std::env::var_os("THABIPHONE_TEST_LIMIT").is_some() {
        shell(shut);
        let mut wait = None;
        for last in [3, 4, 6, 7, 8] {
            let answer = timed("wrong pattern", drawn(&[0, 1, 2, 5, last])).await;
            wait = answer.expect("still shut").wait;
        }
        let wait = wait.expect("Android makes one wait after five tries");
        assert!((20..=30).contains(&wait), "{wait}");
        let answer = timed("right pattern too early", drawn(&[0, 3, 6, 7, 8])).await;
        assert!(answer.expect("still shut").wait.is_some());
        tokio::time::sleep(std::time::Duration::from_secs(wait.into())).await;
        assert!(
            timed("right pattern after it", drawn(&[0, 3, 6, 7, 8]))
                .await
                .is_none()
        );
    }
    shell("locksettings clear --old 14789");
    state.stop_device(&id, StopMode::Save).await.unwrap();
}
