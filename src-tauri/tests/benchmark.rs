//! Measures ThabiPhone's engine with real Android. Run it with
//! `npm run bench`, with other apps closed. `docs/performance.md` explains the
//! method and keeps the results.
//!
//! `THABIPHONE_TEST_APKS` names a folder with `org.fossify.math_10.apk`.
//! `THABIPHONE_BENCH_MEMORY` changes Android's memory in MB, to compare.

mod common;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::{config, serial, shell, wait_until_running};
use thabiphone_lib::engine::{StopMode, VirtualizationBackend};
use thabiphone_lib::resources::disk_use;
use thabiphone_lib::resources::load::Meter;

const BOOTS: usize = 3;
const LAUNCHES: usize = 5;
const INSTALLS: usize = 3;
/// Android works in the background for about six minutes after it has booted.
const SETTLE: Duration = Duration::from_secs(360);
const IDLE: Duration = Duration::from_secs(60);
const APP: &str = "org.fossify.math";

fn mb(bytes: u64) -> u64 {
    bytes / 1_000_000
}

fn report(what: &str, unit: &str, mut values: Vec<f32>) {
    let all: Vec<String> = values.iter().map(|value| format!("{value:.1}")).collect();
    values.sort_by(f32::total_cmp);
    println!(
        "RESULT {what}: median {:.1} {unit} of {}",
        values[values.len() / 2],
        all.join(", ")
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "boots real Android and takes about fifteen minutes; run with npm run bench"]
async fn baseline() {
    let apk = std::env::var_os("THABIPHONE_TEST_APKS")
        .map(|folder| PathBuf::from(folder).join("org.fossify.math_10.apk"))
        .expect("THABIPHONE_TEST_APKS is not set");
    let sdk = common::engine();
    let program = sdk.adb();
    let folder = tempfile::tempdir().unwrap();
    let mut config = config(folder.path());
    if let Ok(memory) = std::env::var("THABIPHONE_BENCH_MEMORY") {
        config.memory_mb = memory.parse().unwrap();
    }
    println!(
        "RESULT device: {} MB, {} cores, {} x {} at {}, {}",
        config.memory_mb,
        config.cpu_cores,
        config.display_width,
        config.display_height,
        config.frame_rate,
        config.system_image.display()
    );
    let engine = common::emulator(sdk);
    let id = &config.device_id;
    let boot = async || {
        let begin = Instant::now();
        engine.start(&config).await.unwrap();
        wait_until_running(&engine, &config).await;
        begin.elapsed().as_secs_f32()
    };
    let stop = async || {
        let begin = Instant::now();
        engine.stop(id, StopMode::Graceful).await.unwrap();
        begin.elapsed().as_secs_f32()
    };

    // Android sets itself up during the first boot, so it is on its own.
    report("first boot", "s", vec![boot().await]);
    let mut stops = vec![stop().await];
    let mut boots = Vec::new();
    for round in 0..BOOTS {
        boots.push(boot().await);
        if round + 1 < BOOTS {
            stops.push(stop().await);
        }
    }
    report("later boots", "s", boots);

    let serial = serial(&program, &config.device_folder);
    let shell = |command: &str| shell(&program, &serial, command);
    let adb = engine.adb(id).await.unwrap();
    shell("svc power stayon true; input keyevent WAKEUP; wm dismiss-keyguard");

    let process = engine.process(id).await.unwrap();
    let mut meter = Meter::new(process).unwrap();
    let mut idle = async |what: &str| {
        meter.read().unwrap();
        tokio::time::sleep(IDLE).await;
        let reading = meter.read().unwrap();
        let android = adb.memory().await.unwrap();
        println!(
            "RESULT {what}: {:.1}% of one core, {} MB on this computer, {} of {} MB used in Android",
            reading.cpu_percent.unwrap(),
            mb(reading.memory_bytes),
            mb(android.total_bytes - android.available_bytes),
            mb(android.total_bytes)
        );
    };
    tokio::time::sleep(SETTLE).await;
    idle("idle, nobody looks").await;
    // As the phone window does: the next picture after the last one is there.
    let mut frames = engine.frames(id, 720, 1280).await.unwrap();
    let counter = tokio::spawn(async move {
        let mut count = 0;
        while frames.recv().await.is_some() {
            count += 1;
        }
        count
    });
    idle("idle, screen shown").await;
    counter.abort();

    let mut installs = Vec::new();
    for _ in 0..INSTALLS {
        let begin = Instant::now();
        adb.install(&apk, |_| {}).await.unwrap();
        installs.push(begin.elapsed().as_secs_f32());
    }
    report("app installation", "s", installs);

    let mut launches = Vec::new();
    for _ in 0..LAUNCHES {
        shell(&format!("am force-stop {APP}; input keyevent HOME"));
        tokio::time::sleep(Duration::from_secs(2)).await;
        let answer = shell(&format!(
            "am start -W $(cmd package resolve-activity --brief -c android.intent.category.LAUNCHER {APP} | tail -n 1)"
        ));
        let time = answer
            .lines()
            .find_map(|line| line.trim().strip_prefix("TotalTime: "))
            .unwrap_or_else(|| panic!("no launch time in {answer}"));
        launches.push(time.parse().unwrap());
    }
    report("app launch, counted by Android", "ms", launches);

    println!(
        "RESULT storage of the device: {} MB",
        mb(disk_use(&config.device_folder).unwrap())
    );
    stops.push(stop().await);
    report("shutdown", "s", stops);
    engine.close().await;
}
