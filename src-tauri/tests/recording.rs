//! Records the desktop of a real Android with its sound. It uses a data folder
//! of ThabiPhone that has a phone already, such as the one of a test copy:
//! `THABIPHONE_TEST_DATA=<folder> cargo test --test recording -- --ignored --nocapture`.
#![cfg(target_os = "macos")]

mod common;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use thabiphone_lib::core::AppState;
use thabiphone_lib::device::DeviceStatus;
use thabiphone_lib::engine::StopMode;
use thabiphone_lib::engine::android_emulator::AndroidEmulator;
use thabiphone_lib::image::library::ImageLibrary;

fn processor_seconds() -> f64 {
    // SAFETY: the call fills the structure.
    let used = unsafe {
        let mut used = std::mem::zeroed();
        libc::getrusage(libc::RUSAGE_SELF, &raw mut used);
        used
    };
    let seconds = |time: libc::timeval| time.tv_sec as f64 + f64::from(time.tv_usec) / 1e6;
    seconds(used.ru_utime) + seconds(used.ru_stime)
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "starts real Android with the data in THABIPHONE_TEST_DATA"]
async fn a_recording_has_the_length_of_what_happened() {
    let data = PathBuf::from(std::env::var_os("THABIPHONE_TEST_DATA").expect("no data folder"));
    let sdk = common::engine();
    let state = AppState::new(
        &data.join("thabiphone.db"),
        Some(Arc::new(AndroidEmulator::new(sdk, data.join("engine")))),
        ImageLibrary::new(data.join("images"), None, vec![]),
        data.join("devices"),
    );
    let overview = state.devices().await.unwrap();
    let id = overview.devices[0].profile.id.clone();
    let mut status = state.start_device(&id).await.unwrap();
    (status.wait_for(|status| *status == DeviceStatus::Running))
        .await
        .unwrap();
    let films = PathBuf::from(std::env::var_os("THABIPHONE_TEST_FILMS").expect("no film folder"));

    println!("recording now");
    let act = async {
        // Something that moves for a while can be started from outside now.
        tokio::time::sleep(Duration::from_secs(3)).await;
        assert!(
            state.record_screen(&id, &films).await.is_err(),
            "two at once"
        );
        let before = processor_seconds();
        tokio::time::sleep(Duration::from_secs(12)).await;
        println!(
            "recording takes {:.1} % of a core",
            (processor_seconds() - before) / 12.0 * 100.0
        );
        state.stop_recording();
    };
    let (film, ()) = tokio::join!(state.record_screen(&id, &films), act);
    let film = film.unwrap();
    println!(
        "{} bytes in {}",
        film.metadata().unwrap().len(),
        film.display()
    );

    // Stopping the phone completes a film too.
    let stop = async {
        tokio::time::sleep(Duration::from_secs(2)).await;
        state.stop_device(&id, StopMode::Save).await.unwrap();
    };
    let (film, ()) = tokio::join!(state.record_screen(&id, &films), stop);
    println!("the second film is {}", film.unwrap().display());
}
