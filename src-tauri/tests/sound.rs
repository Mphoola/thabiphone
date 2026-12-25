//! Checks the volume keys with real Android. Like `boot.rs`, it only runs with
//! `npm run test:boot`. Whether the computer plays the sound is for a person
//! to hear.

mod common;

use std::time::{Duration, Instant};

use common::{config, serial, shell, wait_until_running};
use thabiphone_lib::engine::input::Input;
use thabiphone_lib::engine::{StopMode, VirtualizationBackend};

const LIMIT: Duration = Duration::from_secs(30);

/// The part of `dumpsys audio` about the sound of apps and videos.
fn media(dump: &str) -> &str {
    let start = dump.find("- STREAM_MUSIC:").expect("no media volume");
    let rest = &dump[start + 1..];
    &rest[..rest.find("\n- STREAM_").unwrap_or(rest.len())]
}

fn is_muted(dump: &str) -> bool {
    media(dump).contains("Muted: true")
}

/// From `volume is 5 in range [0..15]`.
fn level(answer: &str) -> u32 {
    let after = answer.split("volume is ").nth(1).expect(answer);
    after.split(' ').next().unwrap().parse().unwrap()
}

async fn wait_for(what: &str, done: impl Fn() -> bool) {
    let begin = Instant::now();
    while !done() {
        assert!(begin.elapsed() < LIMIT, "{what} did not happen");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "boots real Android; run with npm run test:boot"]
async fn the_volume_keys_work() {
    let sdk = common::engine();
    let adb = sdk.adb();
    let folder = tempfile::tempdir().unwrap();
    let config = config(folder.path());
    let id = &config.device_id;
    let engine = common::emulator(sdk);
    engine.start(&config).await.unwrap();
    wait_until_running(&engine, &config).await;
    let serial = serial(&adb, &config.device_folder);
    let android = engine.adb(id).await.unwrap();
    assert_eq!(android.serial(), serial);
    let shell = |command: &str| shell(&adb, &serial, command);
    let volume = || level(&shell("cmd media_session volume --stream 3 --get"));
    let muted = || is_muted(&shell("dumpsys audio"));
    let press = |key: &str| {
        let key = key.to_owned();
        let inputs = [true, false].map(|down| Input::Key {
            key: key.clone(),
            down,
        });
        engine.send(id, inputs.to_vec())
    };
    shell("cmd media_session volume --stream 3 --set 5");
    wait_for("volume 5", || volume() == 5).await;
    println!("media: {}", media(&shell("dumpsys audio")));

    // A press that opens the volume panel does not change the volume. Right
    // after booting, Android also holds presses back and drops most of them.
    // So a person presses again until something happens.
    let press_until = async |key: &str, done: &dyn Fn(u32) -> bool| {
        let begin = Instant::now();
        while !done(volume()) {
            assert!(begin.elapsed() < LIMIT, "{key} did not work");
            press(key).await.unwrap();
            tokio::time::sleep(Duration::from_millis(1500)).await;
        }
    };
    press_until("AudioVolumeUp", &|now| now > 5).await;
    let louder = volume();
    press_until("AudioVolumeDown", &|now| now < louder).await;
    android.toggle_sound().await.unwrap();
    wait_for("mute", muted).await;
    android.toggle_sound().await.unwrap();
    wait_for("sound again", || !muted()).await;

    engine.stop(id, StopMode::Graceful).await.unwrap();
    engine.close().await;
}
