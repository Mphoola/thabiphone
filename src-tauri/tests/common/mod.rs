//! Helpers for tests with real Android.
#![allow(dead_code)] // Each test file uses a part of them.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use thabiphone_lib::device::{DeviceId, DeviceStatus};
use thabiphone_lib::engine::android_emulator::{AndroidEmulator, locate::Places, sdk::Sdk, server};
use thabiphone_lib::engine::{LaunchConfig, VirtualizationBackend};
use thabiphone_lib::image::Description;

pub const BOOT_LIMIT: Duration = Duration::from_secs(300);
/// As long as ThabiPhone itself goes on trying.
const ADB_LIMIT: Duration = Duration::from_secs(120);
const SETUP_LIMIT: Duration = Duration::from_secs(60);

/// The first call of every test with real Android.
pub fn engine() -> Sdk {
    static SEPARATE: std::sync::Once = std::sync::Once::new();
    // SAFETY: these tests run one at a time, and this comes before anything
    // that reads the environment. Other threads are still idle.
    SEPARATE.call_once(|| {
        unsafe { server::separate() };
        // Fails when a test has its own, which is as good.
        let _ = tracing_subscriber::fmt().with_test_writer().try_init();
    });
    // Release builds know only the engine of a finished app.
    let resources = std::env::var_os("THABIPHONE_TEST_RESOURCES").map(PathBuf::from);
    Places::new(resources)
        .engine()
        .expect("the engine is missing; npm run engine prepares it")
}

/// One home for all tests, because they share the adb server. Every test closes
/// it at the end: its key is not the one of ThabiPhone, and an Android with the
/// Play Store accepts only the key it was started with.
pub fn emulator(sdk: Sdk) -> AndroidEmulator {
    AndroidEmulator::new(sdk, std::env::temp_dir().join("thabiphone test engine"))
}

/// The images of the installed Android SDK.
pub fn images() -> PathBuf {
    Places::new(None).images().unwrap()
}

pub fn description(image: &Path) -> Description {
    Description::read(image).unwrap()
}

pub fn config(folder: &Path) -> LaunchConfig {
    let architecture = if cfg!(target_arch = "aarch64") {
        "arm64-v8a"
    } else {
        "x86_64"
    };
    let system_image = std::env::var_os("THABIPHONE_TEST_IMAGE").map_or_else(
        || images().join("android-34/google_apis").join(architecture),
        PathBuf::from,
    );
    LaunchConfig {
        device_id: DeviceId("boot-test".into()),
        cpu_cores: 2,
        memory_mb: description(&system_image).minimum_memory_mb().max(2048),
        display_width: 720,
        display_height: 1280,
        display_density: 320,
        frame_rate: 30,
        vulkan: false,
        camera: false,
        microphone: false,
        storage_mb: 8192,
        system_image,
        // macOS reaches its temporary folder through a link; adb reports the
        // real path.
        device_folder: thabiphone_lib::platform::real_path(folder).unwrap(),
    }
}

pub async fn wait_until_running(emulator: &AndroidEmulator, config: &LaunchConfig) {
    let begin = Instant::now();
    loop {
        match emulator.status(&config.device_id).await.unwrap() {
            DeviceStatus::Running => return,
            DeviceStatus::Starting if begin.elapsed() < BOOT_LIMIT => {
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            status => {
                let log = std::fs::read_to_string(config.device_folder.join("engine.log"));
                panic!(
                    "device is {status}. Engine log:\n{}",
                    log.unwrap_or_default()
                );
            }
        }
    }
}

/// Finds the device by the folder the engine reports, never by guessing, so
/// that the test cannot send commands to another emulator.
pub fn serial(adb: &Path, device_folder: &Path) -> String {
    let list = run(Command::new(adb).arg("devices"));
    let serial = list
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .filter(|name| name.starts_with("emulator-"))
        .find(|serial| {
            let path = run(Command::new(adb).args(["-s", serial, "emu", "avd", "path"]));
            path.lines()
                .next()
                .is_some_and(|path| Path::new(path.trim()).starts_with(device_folder))
        })
        .expect("adb does not list the test device")
        .to_owned();
    // Android 17 answers adb only some seconds after it has booted.
    let begin = Instant::now();
    while !Command::new(adb)
        .args(["-s", &serial, "shell", "true"])
        .output()
        .unwrap()
        .status
        .success()
    {
        assert!(begin.elapsed() < ADB_LIMIT, "adb is offline");
        std::thread::sleep(Duration::from_millis(300));
    }
    println!("adb answers after {:.1} s", begin.elapsed().as_secs_f32());
    serial
}

/// Android's own setup can end later than its boot on a slow computer. It also
/// lets the screen turn, which `uiautomator` undoes when it runs at that moment.
pub async fn wait_for_setup(adb: &Path, serial: &str) {
    let begin = Instant::now();
    while shell(adb, serial, "settings get secure user_setup_complete") != "1" {
        assert!(
            begin.elapsed() < SETUP_LIMIT,
            "Android's setup has not ended"
        );
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    println!("setup ended after {:.1} s", begin.elapsed().as_secs_f32());
}

pub fn shell(adb: &Path, serial: &str, command: &str) -> String {
    run(Command::new(adb).args(["-s", serial, "shell", command]))
}

pub fn run(command: &mut Command) -> String {
    let output = command.output().unwrap();
    assert!(output.status.success(), "{command:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}
