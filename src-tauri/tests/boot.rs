//! Boots real Android with ThabiPhone's engine.
//!
//! It takes minutes and about 2 GB of memory, so it only runs on request:
//!
//! ```bash
//! npm run test:boot
//! ```
//!
//! `THABIPHONE_TEST_IMAGE` selects an image folder inside the Android SDK.
//! The device lives in a temporary folder and is deleted afterwards.

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use common::{BOOT_LIMIT, config, serial, shell, wait_until_running};
use thabiphone_lib::core::AppState;
use thabiphone_lib::device::DeviceStatus;
use thabiphone_lib::device::profile::{DeviceSettings, NewDevice, Resolution};
use thabiphone_lib::engine::android_emulator::server;
use thabiphone_lib::engine::{EngineStatus, StopMode, VirtualizationBackend};
use thabiphone_lib::errors::EmulatorError;
use thabiphone_lib::image::library::ImageLibrary;
use tokio::sync::watch;

const DRAW_LIMIT: Duration = Duration::from_secs(30);
const FRAME_TIME: Duration = Duration::from_secs(10);

#[tokio::test(flavor = "multi_thread")]
#[ignore = "boots real Android; run with npm run test:boot"]
async fn android_boots_shows_its_screen_and_keeps_its_data() {
    let sdk = common::engine();
    let adb = sdk.adb();
    let folder = tempfile::tempdir().unwrap();
    let config = config(folder.path());
    let id = &config.device_id;
    let images = ImageLibrary::new(folder.path().join("images"), Some(common::images()), vec![])
        .installed(&[]);
    println!("images: {images:#?}");
    let image = images
        .iter()
        .find(|image| image.folder == config.system_image)
        .expect("the image library does not list the test image");
    assert_eq!(image.problem, None);
    let emulator = common::emulator(sdk);

    let status = EngineStatus::of(Some(&emulator)).await.unwrap();
    assert!(matches!(status, EngineStatus::Ready { .. }), "{status:?}");
    println!("engine: {status:?}");

    // First boot.
    let started = Instant::now();
    emulator.start(&config).await.unwrap();
    assert_eq!(emulator.status(id).await.unwrap(), DeviceStatus::Starting);
    assert!(matches!(
        emulator.start(&config).await,
        Err(EmulatorError::EngineBusy)
    ));
    wait_until_running(&emulator, &config).await;
    println!("first boot: {:.1} s", started.elapsed().as_secs_f32());

    let serial = serial(&adb, &config.device_folder);
    let shell = |command: &str| shell(&adb, &serial, command);
    assert_eq!(shell("getprop sys.boot_completed"), "1");
    println!(
        "Android {}, {}, page size {}",
        shell("getprop ro.build.version.release"),
        shell("uname -m"),
        shell("getconf PAGE_SIZE"),
    );
    // The kernel keeps some memory for itself, so it reports less than it got.
    let memory = shell("grep MemTotal /proc/meminfo");
    println!("{memory}");
    let kilobytes: u32 = memory
        .split_whitespace()
        .nth(1)
        .and_then(|number| number.parse().ok())
        .unwrap();
    assert!(
        kilobytes <= config.memory_mb * 1024,
        "Android got more memory than requested"
    );
    if cfg!(target_arch = "aarch64") {
        assert_eq!(shell("uname -m"), "aarch64");
    }

    // The screen, while something moves on it.
    shell("svc power stayon true");
    shell("input keyevent WAKEUP; wm dismiss-keyguard; input keyevent HOME");
    let mut frames = emulator.frames(id, 720, 1280).await.unwrap();
    // Android says it has booted before it has drawn the home screen, so the
    // first frames can be blank.
    let drawing = Instant::now();
    tokio::time::timeout(DRAW_LIMIT, async {
        loop {
            let frame = frames.recv().await.expect("the screen sends no frames");
            assert_eq!((frame.width, frame.height), (720, 1280));
            let pixels = frame.pixels.as_chunks::<4>().0;
            if pixels.iter().any(|pixel| *pixel != pixels[0]) {
                return;
            }
        }
    })
    .await
    .expect("the screen shows a single colour");
    println!("first picture: {:.1} s", drawing.elapsed().as_secs_f32());
    let mover = {
        let (adb, serial) = (adb.clone(), serial.clone());
        std::thread::spawn(move || {
            let begin = Instant::now();
            while begin.elapsed() < FRAME_TIME {
                common::shell(&adb, &serial, "input swipe 360 1000 360 300 400");
                common::shell(&adb, &serial, "input swipe 360 300 360 1000 400");
            }
        })
    };
    let begin = Instant::now();
    let mut count = 0;
    while let Ok(Some(_)) =
        tokio::time::timeout_at((begin + FRAME_TIME).into(), frames.recv()).await
    {
        count += 1;
    }
    drop(frames);
    mover.join().unwrap();
    println!(
        "frames while swiping: {count} in {} s",
        FRAME_TIME.as_secs()
    );

    // Pause and resume.
    emulator.pause(id).await.unwrap();
    assert_eq!(emulator.status(id).await.unwrap(), DeviceStatus::Paused);
    emulator.resume(id).await.unwrap();
    assert_eq!(shell("getprop sys.boot_completed"), "1");

    // A clean shutdown keeps what was just written.
    shell("settings put global thabiphone_test kept");
    let stopping = Instant::now();
    emulator.stop(id, StopMode::Graceful).await.unwrap();
    assert_eq!(emulator.status(id).await.unwrap(), DeviceStatus::Stopped);
    println!("shutdown: {:.1} s", stopping.elapsed().as_secs_f32());

    let started = Instant::now();
    emulator.start(&config).await.unwrap();
    wait_until_running(&emulator, &config).await;
    println!("second boot: {:.1} s", started.elapsed().as_secs_f32());
    assert_eq!(shell("settings get global thabiphone_test"), "kept");

    // A clean shutdown also works while paused and while still starting.
    emulator.pause(id).await.unwrap();
    let stopping = Instant::now();
    emulator.stop(id, StopMode::Graceful).await.unwrap();
    assert_eq!(emulator.status(id).await.unwrap(), DeviceStatus::Stopped);
    println!(
        "shutdown while paused: {:.1} s",
        stopping.elapsed().as_secs_f32()
    );

    emulator.start(&config).await.unwrap();
    assert_eq!(emulator.status(id).await.unwrap(), DeviceStatus::Starting);
    let stopping = Instant::now();
    emulator.stop(id, StopMode::Graceful).await.unwrap();
    assert_eq!(emulator.status(id).await.unwrap(), DeviceStatus::Stopped);
    println!(
        "shutdown while starting: {:.1} s",
        stopping.elapsed().as_secs_f32()
    );

    emulator.start(&config).await.unwrap();
    emulator.stop(id, StopMode::Force).await.unwrap();
    assert_eq!(emulator.status(id).await.unwrap(), DeviceStatus::Stopped);
    assert!(matches!(
        emulator.pause(id).await,
        Err(EmulatorError::InvalidTransition { .. })
    ));
    emulator.close().await;
}

/// What the interface does with a device, with real Android: create, start,
/// restart, close and reopen ThabiPhone, and end what a crash left running.
/// GitHub's Windows machines have no graphics chip, which is as good as one that
/// is too old. `THABIPHONE_GPU` must not be set.
#[cfg(windows)]
#[tokio::test(flavor = "multi_thread")]
#[ignore = "boots real Android on a computer without a graphics chip"]
async fn the_processor_draws_where_the_graphics_chip_cannot() {
    assert!(std::env::var_os("THABIPHONE_GPU").is_none());
    let sdk = common::engine();
    let adb = sdk.adb();
    let folder = tempfile::tempdir().unwrap();
    let config = config(folder.path());
    let emulator = common::emulator(sdk);
    assert!(!emulator.draws_with_processor(&config.device_folder));

    let started = Instant::now();
    emulator.start(&config).await.unwrap();
    wait_until_running(&emulator, &config).await;
    println!("first boot: {:.1} s", started.elapsed().as_secs_f32());

    assert!(emulator.draws_with_processor(&config.device_folder));
    let serial = serial(&adb, &config.device_folder);
    assert_eq!(shell(&adb, &serial, "getprop sys.boot_completed"), "1");
    // The way to draw stays, so the state fits the next start.
    emulator
        .stop(&config.device_id, StopMode::Save)
        .await
        .unwrap();
    emulator.start(&config).await.unwrap();
    wait_until_running(&emulator, &config).await;
    let log = std::fs::read_to_string(config.device_folder.join("engine.log")).unwrap();
    assert!(!log.contains("Boot completed"), "{log}");
    emulator
        .stop(&config.device_id, StopMode::Force)
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "boots real Android; run with npm run test:boot"]
async fn a_device_works_from_creation_to_deletion() {
    let sdk = common::engine();
    let adb = sdk.adb();
    let folder = tempfile::tempdir().unwrap();
    let folder = thabiphone_lib::platform::real_path(folder.path()).unwrap();
    let test_image = config(&folder).system_image;
    let open = || {
        let sdk = common::engine();
        let images = ImageLibrary::new(folder.join("images"), Some(common::images()), vec![]);
        AppState::new(
            &folder.join("thabiphone.db"),
            Some(Arc::new(common::emulator(sdk))),
            images,
            folder.join("devices"),
        )
    };

    let state = open();
    let images = state.images().unwrap().installed;
    let image = images.iter().find(|image| image.folder == test_image);
    let device = NewDevice {
        image_id: image.unwrap().id.clone(),
        storage_mb: 8192,
        settings: DeviceSettings {
            name: "Boot test".into(),
            memory_mb: 2048,
            cpu_cores: 2,
            resolution: Resolution::Hd,
            frame_rate: 30,
            vulkan: false,
            camera: false,
            microphone: false,
        },
    };
    let created = state.create_device(device).await.unwrap().devices;
    let id = created[0].profile.id.clone();
    let device_folder = folder.join("devices").join(&id.0);

    booted(state.start_device(&id).await.unwrap()).await;
    let first = serial(&adb, &device_folder);
    shell(&adb, &first, "settings put global thabiphone_test kept");
    println!(
        "displays: {}",
        shell(&adb, &first, "dumpsys display | grep -i -m3 fps")
    );

    booted(state.restart_device(&id).await.unwrap()).await;
    let second = serial(&adb, &device_folder);
    let kept = shell(&adb, &second, "settings get global thabiphone_test");
    assert_eq!(kept, "kept");

    // ThabiPhone quits and opens again.
    state.stop_active_device(StopMode::Graceful).await.unwrap();
    assert_eq!(state.active_device().await, None);
    drop(state);
    let state = open();
    let mut kept = state.devices().await.unwrap().devices;
    // Only a device that has been started takes space.
    assert!(kept[0].storage_bytes.take() > created[0].storage_bytes);
    assert_eq!(kept, created);

    // ThabiPhone goes away without stopping Android, as in a crash.
    let mut left = state.start_device(&id).await.unwrap();
    booted(left.clone()).await;
    drop(state);
    assert!(left.borrow().is_active());
    // A new adb server does not know the device yet.
    common::run(std::process::Command::new(&adb).arg("kill-server"));
    let state = open();
    state.stop_leftovers().await;
    tokio::time::timeout(
        Duration::from_secs(10),
        left.wait_for(|status| !status.is_active()),
    )
    .await
    .expect("the leftover device still runs")
    .unwrap();

    booted(state.start_device(&id).await.unwrap()).await;
    let last = serial(&adb, &device_folder);
    let kept = shell(&adb, &last, "settings get global thabiphone_test");
    assert_eq!(kept, "kept");
    state.stop_device(&id, StopMode::Graceful).await.unwrap();
    assert!(state.delete_device(&id).await.unwrap().devices.is_empty());
    assert!(!device_folder.exists());

    let adb_runs = || std::net::TcpStream::connect(("127.0.0.1", server::PORT)).is_ok();
    assert!(adb_runs());
    state.close_engine().await;
    assert!(!adb_runs(), "adb outlives ThabiPhone");
}

async fn booted(mut status: watch::Receiver<DeviceStatus>) {
    let started = Instant::now();
    let end = tokio::time::timeout(
        BOOT_LIMIT,
        status.wait_for(|status| *status != DeviceStatus::Starting),
    );
    let end = *end.await.expect("Android does not boot").unwrap();
    assert_eq!(end, DeviceStatus::Running);
    println!("booted: {:.1} s", started.elapsed().as_secs_f32());
}
