//! Saves and continues Android again and again, and counts how often a
//! processor's timer stands still afterwards.

mod common;

use std::path::Path;
use std::time::{Duration, Instant};

use common::{config, serial, wait_until_running};
use thabiphone_lib::engine::{StopMode, VirtualizationBackend};

const TIME: Duration = Duration::from_secs(25 * 60);

async fn answers(adb: &Path, name: &str, command: &str, limit: u64) -> bool {
    let mut run = tokio::process::Command::new(adb);
    run.args(["-s", name, "shell", command]).kill_on_drop(true);
    let output = tokio::time::timeout(Duration::from_secs(limit), run.output()).await;
    matches!(output, Ok(Ok(output)) if output.status.success())
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "a measurement"]
async fn cycles() {
    let sdk = common::engine();
    let adb = sdk.adb();
    let folder = tempfile::tempdir().unwrap();
    let config = config(folder.path());
    let id = config.device_id.clone();
    let emulator = common::emulator(sdk);
    let begin = Instant::now();
    let (mut continued, mut frozen, mut booted) = (0, 0, 0);
    while begin.elapsed() < TIME {
        emulator.start(&config).await.unwrap();
        wait_until_running(&emulator, &config).await;
        booted += 1;
        let name = serial(&adb, &config.device_folder);
        // Timers that end all the time, on both processors.
        for processor in ["1", "2"] {
            let work = format!(
                "nohup taskset {processor} sh -c 'while true; do sleep 0.002; done' >/dev/null 2>&1 &"
            );
            println!("work: {}", answers(&adb, &name, &work, 20).await);
        }
        while begin.elapsed() < TIME {
            tokio::time::sleep(Duration::from_secs(2)).await;
            if let Err(error) = emulator.stop(&id, StopMode::Save).await {
                println!("CYCLE not saved: {error}");
                break;
            }
            emulator.start(&config).await.unwrap();
            wait_until_running(&emulator, &config).await;
            continued += 1;
            let mut fine = true;
            for processor in ["1", "2"] {
                let wait = format!("taskset {processor} sleep 0.2");
                // Once more, because adb can take a moment.
                let good = answers(&adb, &name, &wait, 20).await
                    || answers(&adb, &name, &wait, 20).await;
                if !good {
                    println!("CYCLE {continued}: processor mask {processor} stands still");
                    fine = false;
                }
            }
            if !fine {
                frozen += 1;
                break;
            }
        }
        let _ = emulator.stop(&id, StopMode::Force).await;
    }
    println!("RESULT frozen {frozen} of {continued} continued, {booted} full starts");
}
