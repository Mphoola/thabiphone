//! Saves real Android, continues it, and recovers from damaged states.
//!
//! It takes about five minutes, so it only runs on request:
//!
//! ```bash
//! npm run test:saved
//! ```
//!
//! `THABIPHONE_TEST_IMAGE` selects an image folder inside the Android SDK.

mod common;

use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use common::{config, serial, wait_until_running};
use thabiphone_lib::engine::android_emulator::AndroidEmulator;
use thabiphone_lib::engine::input::Input;
use thabiphone_lib::engine::{LaunchConfig, StopMode, VirtualizationBackend};

/// Android's clock stands still for this long, and ThabiPhone corrects it.
const AWAY: Duration = Duration::from_secs(60);
const CLOCK_LIMIT: Duration = Duration::from_secs(5);

#[tokio::test(flavor = "multi_thread")]
#[ignore = "boots real Android; run with npm run test:saved"]
async fn android_continues_where_it_was_and_survives_a_damaged_state() {
    let sdk = common::engine();
    let adb = sdk.adb();
    let folder = tempfile::tempdir().unwrap();
    let mut config = config(folder.path());
    let id = config.device_id.clone();
    let emulator = common::emulator(sdk);
    let state = config
        .device_folder
        .join("thabiphone.avd/snapshots/thabiphone");

    start(&emulator, &config, "first boot").await;
    let name = serial(&adb, &config.device_folder);
    let shell = |command: &str| common::shell(&adb, &name, command);
    shell("svc power stayon true");
    shell("input keyevent WAKEUP; wm dismiss-keyguard");
    // Android ignores Home until then.
    common::wait_for_setup(&adb, &name).await;
    shell("am start -W -a android.settings.SETTINGS");
    shell("settings put global thabiphone_test saved");
    let packages = shell("pm list packages | sort");
    // Android gets a new one each time it boots, while a process can get the
    // same number again.
    let boot_id = || shell("cat /proc/sys/kernel/random/boot_id");
    let boot = boot_id();

    // Android continues: the same boot goes on, and the same app is open.
    save(&emulator, &config).await;
    println!("size of the state: {} MB", size(&state) / 1_000_000);
    tokio::time::sleep(AWAY).await;
    start(&emulator, &config, "continued").await;
    assert_eq!(boot_id(), boot, "Android has booted");
    assert_eq!(shell("getprop sys.boot_completed"), "1");
    assert_eq!(shell("settings get global thabiphone_test"), "saved");
    assert_eq!(shell("pm list packages | sort"), packages);
    let front = || shell("dumpsys activity activities | grep -m1 ResumedActivity");
    assert!(front().contains("com.android.settings"), "{}", front());
    clock_is_right(&shell).await;

    // The screen and the input work.
    let mut frames = emulator.frames(&id, 360, 640).await.unwrap();
    let frame = tokio::time::timeout(Duration::from_secs(10), frames.recv()).await;
    assert!(frame.unwrap().is_some_and(|frame| frame.width == 360));
    drop(frames);
    let home = |down| Input::Key {
        key: "GoHome".into(),
        down,
    };
    emulator
        .send(&id, vec![home(true), home(false)])
        .await
        .unwrap();
    // Without a graphics chip Android takes longer to change the screen.
    let pressed = Instant::now();
    while front().contains("com.android.settings") && pressed.elapsed() < Duration::from_secs(20) {
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    println!("home after {:.1} s", pressed.elapsed().as_secs_f32());
    if front().contains("com.android.settings") {
        // Tells whether Android is only slow, or the key never reached it.
        emulator
            .send(&id, vec![home(true), home(false)])
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_secs(5)).await;
        println!("after a second press: {}", front());
        println!("{}", shell("dumpsys input | grep -A12 RecentQueue || true"));
        println!(
            "setup complete: {}",
            shell("settings get secure user_setup_complete")
        );
        shell("input keyevent HOME");
        tokio::time::sleep(Duration::from_secs(5)).await;
        panic!("Home did nothing; after Android's own key: {}", front());
    }

    // A used state never comes back, and a normal shutdown keeps new data.
    shell("settings put global thabiphone_test later");
    let stopped = emulator.stop(&id, StopMode::Graceful).await;
    if let Err(error) = &stopped {
        println!("DIAGNOSIS {error}, status {:?}", emulator.status(&id).await);
        for command in [
            "cat /proc/uptime; date",
            "cat /sys/devices/system/clocksource/clocksource0/current_clocksource",
            "getprop | grep -E 'sys.shutdown|sys.powerctl|init.svc.*(stopping|restarting)'",
            "ps -A -o PID,STAT,WCHAN,NAME | grep -E ' D|system_server|svc|power'",
            "logcat -d -t 400",
            "dmesg | tail -60",
        ] {
            let mut run = std::process::Command::new(&adb);
            run.args(["-s", &name, "shell", command]);
            let run = tokio::task::spawn_blocking(move || run.output());
            let output = tokio::time::timeout(Duration::from_secs(30), run).await;
            println!("DIAGNOSIS $ {command}");
            match output {
                Ok(Ok(Ok(output))) => println!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)),
                other => println!("no answer: {}", other.is_err()),
            }
        }
        let log = std::fs::read_to_string(config.device_folder.join("engine.log")).unwrap_or_default();
        println!("DIAGNOSIS engine.log\n{log}");
    }
    stopped.unwrap();
    assert!(!emulator.has_saved_state(&config.device_folder).await);
    assert!(!state.exists());
    start(&emulator, &config, "boot after a shutdown").await;
    assert_eq!(shell("settings get global thabiphone_test"), "later");
    let boot = boot_id();

    // Paused, as in a minimized window.
    emulator.pause(&id).await.unwrap();
    save(&emulator, &config).await;

    // Half of the memory is lost, but every file has its size. The emulator
    // notices it and boots by itself. It crashed only on a file that was cut
    // short, which ThabiPhone notices before the start.
    let memory = std::fs::OpenOptions::new()
        .write(true)
        .open(state.join("ram.bin"))
        .unwrap();
    let length = memory.metadata().unwrap().len();
    memory.set_len(length / 2).unwrap();
    memory.set_len(length).unwrap();
    drop(memory);
    start(&emulator, &config, "after damage").await;
    assert_ne!(boot_id(), boot, "it was loaded");
    assert_eq!(shell("settings get global thabiphone_test"), "later");

    // Other hardware than the saved one.
    save(&emulator, &config).await;
    config.cpu_cores = 1;
    start(&emulator, &config, "after a change").await;
    assert_eq!(shell("nproc"), "1");
    assert_eq!(shell("settings get global thabiphone_test"), "later");
    emulator.stop(&id, StopMode::Graceful).await.unwrap();
    emulator.close().await;
}

async fn start(emulator: &AndroidEmulator, config: &LaunchConfig, what: &str) {
    let begin = Instant::now();
    emulator.start(config).await.unwrap();
    wait_until_running(emulator, config).await;
    println!("{what}: {:.1} s", begin.elapsed().as_secs_f32());
    // The screen can be there first: on a slow computer adb needs longer.
    serial(&common::engine().adb(), &config.device_folder);
}

async fn save(emulator: &AndroidEmulator, config: &LaunchConfig) {
    let begin = Instant::now();
    emulator
        .stop(&config.device_id, StopMode::Save)
        .await
        .unwrap();
    println!("saved and closed: {:.1} s", begin.elapsed().as_secs_f32());
    assert!(emulator.has_saved_state(&config.device_folder).await);
}

async fn clock_is_right(shell: &impl Fn(&str) -> String) {
    let begin = Instant::now();
    loop {
        let android: i64 = shell("date +%s").parse().unwrap();
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let behind = now.as_secs() as i64 - android;
        if behind.abs() <= 5 {
            println!("clock right after {:.1} s", begin.elapsed().as_secs_f32());
            return;
        }
        assert!(begin.elapsed() < CLOCK_LIMIT, "{behind} s behind");
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

fn size(folder: &Path) -> u64 {
    std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().metadata().unwrap().len())
        .sum()
}
