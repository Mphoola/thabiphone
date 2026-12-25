//! Copies files between a folder and a real Android, both ways. Like
//! `recording.rs`, it uses a data folder of ThabiPhone that has a phone.
#![cfg(unix)]

mod common;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use thabiphone_lib::config::AppSettings;
use thabiphone_lib::core::AppState;
use thabiphone_lib::device::DeviceStatus;
use thabiphone_lib::engine::StopMode;
use thabiphone_lib::engine::android_emulator::AndroidEmulator;
use thabiphone_lib::image::library::ImageLibrary;

const THERE: &str = "/sdcard/ThabiPhone";

async fn until(what: &str, done: impl Fn() -> bool) {
    let begin = Instant::now();
    while !done() {
        assert!(
            begin.elapsed() < Duration::from_secs(12),
            "{what} did not happen"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    println!("{what}: {:.1} s", begin.elapsed().as_secs_f32());
}

fn text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// ThabiPhone does not listen to what it writes itself, so the changes on the
/// computer come from another program, as they do for a person.
fn elsewhere(folder: &Path, command: &str) {
    let done = std::process::Command::new("/bin/sh")
        .args(["-c", command])
        .current_dir(folder)
        .status();
    assert!(done.unwrap().success());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "starts real Android with the data in THABIPHONE_TEST_DATA"]
async fn files_go_both_ways_and_none_is_lost() {
    // Tells why something did not happen.
    tracing_subscriber::fmt()
        .with_env_filter("thabiphone_lib=debug")
        .init();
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
    let real = data.join("devices").join(&id.0).canonicalize().unwrap();
    let serial = common::serial(&adb, &real);
    let shell = |command: &str| common::shell(&adb, &serial, command);
    // Android's storage refuses this in its first seconds.
    until("the storage is ready", || {
        shell(&format!(
            "rm -rf {THERE} 2>/dev/null; [ -e {THERE} ] || echo ready"
        )) == "ready"
    })
    .await;
    let _ = std::fs::remove_file(real.join("shared.json"));

    let folder = tempfile::tempdir().unwrap();
    let here = folder.path().join("ThabiPhone");
    std::fs::create_dir(&here).unwrap();
    std::fs::write(here.join("before.txt"), "it's from before").unwrap();
    let before = state.settings().unwrap();
    state
        .save_settings(&AppSettings {
            shared_folder: true,
            ..before.clone()
        })
        .unwrap();
    let told = Arc::new(Mutex::new(Vec::new()));
    let work = {
        let (state, here, told) = (state.clone(), here.clone(), told.clone());
        tokio::spawn(async move {
            let tell = |problem| told.lock().unwrap().push(problem);
            state.follow_shared(here, tell).await;
        })
    };
    let there = |name: &str| shell(&format!("cat \"{THERE}/{name}\" 2>/dev/null || true"));

    until("what was there before", || {
        there("before.txt") == "it's from before"
    })
    .await;
    elsewhere(&here, "printf one > 'Ndalama za June.txt'");
    until("a new file for Android", || {
        there("Ndalama za June.txt") == "one"
    })
    .await;
    shell(&format!(
        "mkdir -p {THERE}/Photos; echo two > '{THERE}/Photos/b c.txt'"
    ));
    until("a new folder from Android", || {
        text(&here.join("Photos/b c.txt")) == "two\n"
    })
    .await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    shell(&format!("echo three > {THERE}/Photos/later.txt"));
    until("a file in the new folder", || {
        text(&here.join("Photos/later.txt")) == "three\n"
    })
    .await;
    shell(&format!("echo changed > '{THERE}/Ndalama za June.txt'"));
    until("a change in Android", || {
        text(&here.join("Ndalama za June.txt")) == "changed\n"
    })
    .await;

    elsewhere(&here, "rm before.txt");
    tokio::time::sleep(Duration::from_secs(4)).await;
    assert!(!here.join("before.txt").exists(), "it came back");
    assert_eq!(there("before.txt"), "it's from before");

    let size = 300 << 20;
    elsewhere(&here, "head -c 314572800 /dev/zero > film.bin");
    until("300 MB for Android", || {
        shell(&format!("stat -c %s {THERE}/film.bin 2>/dev/null || true")) == size.to_string()
    })
    .await;

    // Both change the same file while nobody copies.
    tokio::time::sleep(Duration::from_secs(2)).await;
    let mut off = state.settings().unwrap();
    off.shared_folder = false;
    state.save_settings(&off).unwrap();
    until("the end of the watching", || {
        shell("ps -A -o PID,ARGS | grep [i]notifyd || true").is_empty()
    })
    .await;
    std::fs::write(here.join("Ndalama za June.txt"), "mine").unwrap();
    shell(&format!("echo yours > '{THERE}/Ndalama za June.txt'"));
    off.shared_folder = true;
    state.save_settings(&off).unwrap();
    let second = "Ndalama za June (Android).txt";
    until("both versions on both sides", || {
        text(&here.join(second)) == "yours\n"
            && there(second) == "yours"
            && there("Ndalama za June.txt") == "mine"
    })
    .await;
    assert_eq!(text(&here.join("Ndalama za June.txt")), "mine");
    let left: Vec<_> = std::fs::read_dir(&here)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.starts_with('.'))
        .collect();
    assert!(left.is_empty(), "left behind: {left:?}");
    assert!(
        told.lock().unwrap().is_empty(),
        "{:?}",
        told.lock().unwrap()
    );

    work.abort();
    state.save_settings(&before).unwrap();
    shell(&format!("rm -rf {THERE}"));
    let _ = std::fs::remove_file(real.join("shared.json"));
    state.stop_device(&id, StopMode::Save).await.unwrap();
}
