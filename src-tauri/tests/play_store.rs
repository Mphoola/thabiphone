//! Opens Google's Play Store in real Android, up to its sign-in, then saves
//! Android and continues it. Nobody signs in here.
//!
//! It needs an image with the Play Store and one start of Android:
//!
//! ```bash
//! THABIPHONE_TEST_IMAGE=<image folder> npm run test:play
//! ```

mod common;

use std::path::Path;
use std::time::{Duration, Instant};

use common::{config, serial, wait_until_running};
use thabiphone_lib::device::DeviceId;
use thabiphone_lib::engine::android_emulator::AndroidEmulator;
use thabiphone_lib::engine::{StopMode, VirtualizationBackend};

const SHOP: &str = "com.android.vending";
const LIMIT: Duration = Duration::from_secs(90);

#[tokio::test(flavor = "multi_thread")]
#[ignore = "boots real Android; run with npm run test:play"]
async fn the_play_store_opens_and_android_continues_with_it() {
    let sdk = common::engine();
    let program = sdk.adb();
    let folder = tempfile::tempdir().unwrap();
    let config = config(folder.path());
    let image = common::description(&config.system_image);
    assert!(image.play_store(), "{image:?} has no Play Store");
    let engine = common::emulator(sdk);
    let id = &config.device_id;
    let begin = Instant::now();
    engine.start(&config).await.unwrap();
    wait_until_running(&engine, &config).await;
    println!("boot: {:.1} s", begin.elapsed().as_secs_f32());
    let serial = serial(&program, &config.device_folder);
    let shell = |command: &str| common::shell(&program, &serial, command);
    shell("svc power stayon true; input keyevent WAKEUP; wm dismiss-keyguard");

    engine.adb(id).await.unwrap().open(SHOP).await.unwrap();
    let begin = Instant::now();
    loop {
        let screen = shell(
            "cd /sdcard; rm -f screen.xml; uiautomator dump /sdcard/screen.xml 2>&1; cat screen.xml 2>&1 || true",
        );
        if screen.contains(SHOP) && screen.to_lowercase().contains("sign in") {
            break;
        }
        assert!(begin.elapsed() < LIMIT, "no sign-in in {screen}");
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    println!("sign-in: {:.1} s", begin.elapsed().as_secs_f32());
    let picture = engine.screenshot(id).await.unwrap();
    let checks = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/play-store-checks");
    std::fs::create_dir_all(&checks).unwrap();
    std::fs::write(checks.join("sign-in.png"), picture).unwrap();
    shows_a_picture(&engine, id).await;

    // Android continues: the same boot goes on, with the shop in front.
    let boot_id = || shell("cat /proc/sys/kernel/random/boot_id");
    let boot = boot_id();
    let begin = Instant::now();
    engine.stop(id, StopMode::Save).await.unwrap();
    assert!(engine.has_saved_state(&config.device_folder).await);
    println!("saved: {:.1} s", begin.elapsed().as_secs_f32());
    let begin = Instant::now();
    engine.start(&config).await.unwrap();
    wait_until_running(&engine, &config).await;
    println!("continued: {:.1} s", begin.elapsed().as_secs_f32());
    assert_eq!(boot_id(), boot, "Android has booted");
    let front = shell("dumpsys activity activities | grep -m1 ResumedActivity");
    assert!(front.contains(SHOP), "{front}");
    shows_a_picture(&engine, id).await;

    let crashes = shell("logcat -d -b crash");
    assert!(!crashes.contains("FATAL EXCEPTION"), "{crashes}");
    engine.stop(id, StopMode::Graceful).await.unwrap();
    engine.close().await;
}

/// More than one colour, so neither black nor blank.
async fn shows_a_picture(engine: &AndroidEmulator, id: &DeviceId) {
    let mut frames = engine.frames(id, 360, 640).await.unwrap();
    let picture = async {
        while let Some(frame) = frames.recv().await {
            let pixels = frame.pixels.as_chunks::<4>().0;
            if pixels.iter().any(|pixel| *pixel != pixels[0]) {
                return;
            }
        }
        panic!("the screen sends no frames");
    };
    let shown = tokio::time::timeout(Duration::from_secs(30), picture).await;
    shown.expect("the screen shows a single colour");
}
