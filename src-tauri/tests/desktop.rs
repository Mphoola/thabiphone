//! Turns a new real Android into a desktop with ThabiPhone's home app, and
//! copies a file into it. `npm run home` builds the home app.

mod common;

use std::time::Instant;

use common::{config, serial, shell, wait_until_running};
use thabiphone_lib::adb::Adb;
use thabiphone_lib::engine::{StopMode, VirtualizationBackend};

#[tokio::test(flavor = "multi_thread")]
#[ignore = "starts real Android and needs home.apk"]
async fn a_new_phone_becomes_a_desktop_and_takes_files() {
    let sdk = common::engine();
    let program = sdk.adb();
    let folder = tempfile::tempdir().unwrap();
    let config = config(folder.path());
    let emulator = common::emulator(sdk);
    emulator.start(&config).await.unwrap();
    wait_until_running(&emulator, &config).await;
    let serial = serial(&program, &config.device_folder);
    let adb = Adb::new(program.clone(), serial.clone());

    let begin = Instant::now();
    let home = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("home.apk");
    adb.make_desktop(&home).await.unwrap();
    println!("a desktop after {:.1} s", begin.elapsed().as_secs_f32());
    let mut apps = adb.launchables().await;
    while apps.is_err() && begin.elapsed() < common::BOOT_LIMIT {
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        apps = adb.launchables().await;
    }
    println!("apps after {:.1} s", begin.elapsed().as_secs_f32());
    assert!(!apps.unwrap().is_empty());
    let front = shell(
        &program,
        &serial,
        "cmd package resolve-activity --brief -a android.intent.action.MAIN -c android.intent.category.HOME",
    );
    assert!(front.contains("com.thabiphone.home/.Desktop"), "{front}");

    let buttons = shell(&program, &serial, "cmd overlay list | grep navbar");
    assert!(
        (buttons.lines()).any(|line| line == "[x] com.android.internal.systemui.navbar.gestural"),
        "{buttons}"
    );

    let bar = shell(
        &program,
        &serial,
        "dumpsys window windows | grep -c Taskbar || true",
    );
    assert_eq!(bar, "0", "Android shows a bar of its own");
    let light = shell(
        &program,
        &serial,
        "content read --uri content://com.thabiphone.home/wallpaper",
    );
    assert_eq!(light, "auto");

    // Has every byte, also those that end a line or a file on Windows.
    let content: Vec<u8> = (0..3_000_001_u32).map(|at| (at * 7 / 3) as u8).collect();
    let file = folder.path().join("every byte.bin");
    std::fs::write(&file, &content).unwrap();
    let name = adb.send_to_downloads(&file, |_| {}).await.unwrap();
    let copy = std::process::Command::new(&program)
        .args(["-s", &serial, "exec-out"])
        .arg(format!("cat '/sdcard/Download/{name}'"))
        .output()
        .unwrap();
    assert!(copy.stdout == content, "the file has changed on its way");

    adb.undo_desktop().await.unwrap();
    let buttons = shell(&program, &serial, "cmd overlay list | grep navbar");
    assert!(
        buttons.contains("[x] com.android.internal.systemui.navbar.threebutton"),
        "{buttons}"
    );
    let front = shell(
        &program,
        &serial,
        "pm list packages -e com.android.launcher3",
    );
    assert!(front.contains("launcher3"), "Android's home screen is gone");
    emulator
        .stop(&config.device_id, StopMode::Graceful)
        .await
        .unwrap();
    emulator.close().await;
}
