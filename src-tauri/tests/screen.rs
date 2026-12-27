//! Uses the screen of real Android: pictures, touches, keys, rotation and the
//! clipboard. Like `boot.rs`, it only runs with `npm run test:boot`.

mod common;

use std::time::{Duration, Instant};

use common::{config, serial, shell, wait_until_running};
use thabiphone_lib::device::DeviceId;
use thabiphone_lib::engine::android_emulator::AndroidEmulator;
use thabiphone_lib::engine::input::{Input, Rotation};
use thabiphone_lib::engine::{Frame, StopMode, VirtualizationBackend};
use tokio::sync::mpsc;

const LIMIT: Duration = Duration::from_secs(20);
const MOVE_TIME: Duration = Duration::from_secs(8);
const STILL_TIME: Duration = Duration::from_millis(500);
const BLACK: [u8; 4] = [0, 0, 0, 255];
const ENTRY: &str = "Connected devices";
/// The list of Settings that has the entry.
const LIST: &str = "com.android.settings:id/recycler_view";
/// Only on the first page of Settings.
const HOME_PAGE: &str = "com.android.settings:id/homepage_container";
/// Parts of the launcher that are only there while it shows Recent apps.
const RECENT_APPS: [&str; 3] = ["id/overview_panel", "id/snapshot", "id/overview_actions"];

struct Phone {
    engine: AndroidEmulator,
    id: DeviceId,
    adb: std::path::PathBuf,
    serial: String,
}

impl Phone {
    fn shell(&self, command: &str) -> String {
        shell(&self.adb, &self.serial, command)
    }

    async fn touch(&self, x: f32, y: f32, down: bool, rotation: Rotation) {
        let touch = Input::Touch {
            finger: 0,
            x,
            y,
            down,
            rotation,
        };
        self.engine.send(&self.id, vec![touch]).await.unwrap();
    }

    async fn press(&self, keys: &[(&str, bool)]) {
        let keys = keys.iter().map(|(key, down)| Input::Key {
            key: (*key).into(),
            down: *down,
        });
        self.engine.send(&self.id, keys.collect()).await.unwrap();
    }

    /// The app that is in front. While Android changes from one to the next,
    /// there is none for a moment; that is no answer, so it waits for one.
    async fn front(&self) -> String {
        let begin = Instant::now();
        loop {
            let front = self.shell(
                "dumpsys activity activities | grep -m1 topResumedActivity=ActivityRecord || true",
            );
            if !front.is_empty() {
                return front;
            }
            assert!(begin.elapsed() < LIMIT, "no app is in front");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    /// Waits until the app in front is another one, or has this name.
    async fn wait_for_front(&self, what: &str, done: impl Fn(&str) -> bool) {
        let begin = Instant::now();
        loop {
            let front = self.front().await;
            if done(&front) {
                return;
            }
            assert!(begin.elapsed() < LIMIT, "{what}: {front}");
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
    }

    /// What Android itself says is on the screen, as XML.
    fn layout(&self) -> String {
        self.shell("uiautomator dump /sdcard/screen.xml >/dev/null; cat /sdcard/screen.xml")
    }

    async fn wait_for_text(&self, text: &str) -> String {
        let begin = Instant::now();
        loop {
            let layout = self.layout();
            if layout.contains(text) {
                return layout;
            }
            assert!(begin.elapsed() < LIMIT, "{text:?} is not in {layout}");
        }
    }

    /// The frames tell how the device is held. Android turns some time later,
    /// and on a slow computer that takes seconds.
    async fn wait_until_turned(&self, name: &str) {
        let begin = Instant::now();
        loop {
            let said = self.shell("dumpsys window displays | grep -m1 mCurrentRotation || true");
            if said.trim().ends_with(&format!("mCurrentRotation={name}")) {
                println!("{name} after {:.1} s", begin.elapsed().as_secs_f32());
                break;
            }
            if begin.elapsed() > LIMIT {
                let state = "date; dumpsys window displays | grep -iE 'mCurrentAppOrientation|mRotation=|mLastOrientation|mUserRotation|mDeferred|Fixed|mWaiting|mCurrentFocus|mFocusedApp|proposed|mSupportAuto|WindowOrientationListener|mEnabled|mCurrentRotation|OrientationSource|mLastOrientationSource|frozen'; dumpsys window policy | grep -iE 'orient|rotat|awake|screenOn'; dumpsys sensorservice | grep -A14 -iE 'goldfish 3-axis Accelerometer:|Device Orientation|active connections|Recent Sensor events' | head -90; dumpsys window | grep -iE 'mDisplayFrozen|transition|mAnimat' | head; settings get system accelerometer_rotation";
                println!("STATE1 {}", self.shell(state));
                tokio::time::sleep(Duration::from_secs(40)).await;
                println!("STATE2 {}", self.shell(state));
                println!("LOG {}", self.shell("logcat -d -t 400 | grep -iE 'orient|rotat|transition|sensor|WindowManager' | tail -60"));
                self.shell("am start -W -a android.settings.SETTINGS");
                tokio::time::sleep(Duration::from_secs(10)).await;
                println!("STATE3 after another start {}", self.shell(state));
                panic!("Android did not turn: {said}");
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        // Until the picture has turned as well.
        tokio::time::sleep(Duration::from_secs(2)).await;
    }

    async fn open_settings(&self) {
        self.shell("am force-stop com.android.settings");
        self.shell("am start -W -a android.settings.SETTINGS");
        self.show_entry().await;
    }

    /// A turned screen is too low for the entry, so the list has to move up.
    async fn show_entry(&self) {
        let begin = Instant::now();
        loop {
            let layout = self.layout();
            if layout.contains(ENTRY) {
                return;
            }
            assert!(begin.elapsed() < LIMIT, "{ENTRY:?} is not in {layout}");
            if layout.contains(LIST) {
                // Slow and short, so that the list does not run past it.
                self.shell("input swipe 360 600 360 350 1000");
            }
        }
    }

    /// The launcher shows Recent apps inside its own activity, so the app in
    /// front stays the same. What is on the screen tells the difference.
    async fn open_recent_apps(&self) {
        let before = self.layout();
        self.press(&[("AppSwitch", true), ("AppSwitch", false)])
            .await;
        let begin = Instant::now();
        loop {
            let layout = self.layout();
            if RECENT_APPS
                .iter()
                .any(|part| layout.contains(part) && !before.contains(part))
            {
                return;
            }
            assert!(begin.elapsed() < LIMIT, "no Recent apps in {layout}");
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
    }

    /// Taps an entry where Android says it is, on a picture of this size.
    async fn open_entry(&self, size: (f32, f32), rotation: Rotation) {
        let layout = self.wait_for_text(ENTRY).await;
        let (x, y) = centre(&layout, ENTRY);
        let before = self.front().await;
        self.touch(x / size.0, y / size.1, true, rotation).await;
        tokio::time::sleep(Duration::from_millis(60)).await;
        self.touch(x / size.0, y / size.1, false, rotation).await;
        self.wait_for_front("the tap opened nothing", |front| front != before)
            .await;
        // The page has the name of the entry as its title.
        let begin = Instant::now();
        loop {
            let layout = self.layout();
            if layout.contains(ENTRY) && !layout.contains(HOME_PAGE) {
                return;
            }
            assert!(
                begin.elapsed() < LIMIT,
                "the tap opened another page: {layout}"
            );
        }
    }
}

/// The middle of the element with this text, from `bounds="[l,t][r,b]"`.
fn centre(layout: &str, text: &str) -> (f32, f32) {
    let element = &layout[layout.find(&format!("text=\"{text}\"")).unwrap()..];
    let bounds = &element[element.find("bounds=\"").unwrap() + 8..];
    let numbers: Vec<f32> = bounds[..bounds.find('"').unwrap()]
        .split(|letter: char| !letter.is_ascii_digit())
        .filter_map(|number| number.parse().ok())
        .collect();
    (
        (numbers[0] + numbers[2]) / 2.0,
        (numbers[1] + numbers[3]) / 2.0,
    )
}

async fn wait_for_frame(
    frames: &mut mpsc::Receiver<Frame>,
    what: &str,
    done: impl Fn(&Frame) -> bool,
) -> Frame {
    tokio::time::timeout(LIMIT, async {
        loop {
            let frame = frames.recv().await.expect("the screen stream has ended");
            if done(&frame) {
                return frame;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no frame: {what}"))
}

/// Receives frames until the picture has stopped changing, so that a frame that
/// was already on its way is not taken for an answer to what comes next.
async fn wait_until_still(frames: &mut mpsc::Receiver<Frame>) {
    let begin = Instant::now();
    while let Ok(frame) = tokio::time::timeout(STILL_TIME, frames.recv()).await {
        frame.expect("the screen stream has ended");
        assert!(begin.elapsed() < LIMIT, "the picture does not stand still");
    }
}

/// Drags a list without a pause, so that every frame of Android is different.
async fn measure_frames(phone: &Phone, frames: &mut mpsc::Receiver<Frame>, rate: u8) {
    phone.open_settings().await;
    while frames.try_recv().is_ok() {}
    let begin = Instant::now();
    let drag = async {
        let mut step = 0u32;
        phone.touch(0.5, 0.8, true, Rotation::Portrait).await;
        while begin.elapsed() < MOVE_TIME {
            // Down and up again, once a second.
            let place = (step % 120) as f32 / 60.0;
            let y = 0.8 - 0.5 * (1.0 - (place - 1.0).abs());
            phone.touch(0.5, y, true, Rotation::Portrait).await;
            step += 1;
            tokio::time::sleep(Duration::from_millis(8)).await;
        }
        phone.touch(0.5, 0.8, false, Rotation::Portrait).await;
    };
    let count = async {
        let (mut count, mut new, mut first, mut last) = (0u32, 0u32, None, 0);
        let mut pixels = Vec::new();
        while let Ok(Some(frame)) =
            tokio::time::timeout_at((begin + MOVE_TIME).into(), frames.recv()).await
        {
            count += 1;
            first.get_or_insert(frame.sequence);
            last = frame.sequence;
            if frame.pixels != pixels {
                new += 1;
                pixels = frame.pixels;
            }
        }
        let made = last - first.unwrap_or(last) + 1;
        println!(
            "frame rate {rate}: {:.1} frames per second arrived, {:.1} of them new, {:.1} were made",
            count as f32 / MOVE_TIME.as_secs_f32(),
            new as f32 / MOVE_TIME.as_secs_f32(),
            made as f32 / MOVE_TIME.as_secs_f32(),
        );
    };
    tokio::join!(drag, count);

    // How long a touch takes to change the picture.
    phone.open_settings().await;
    // A list only shows a touch after a delay of its own. With this setting,
    // Android draws a dot under the finger at once.
    phone.shell("settings put system show_touches 1");
    let mut times = Vec::new();
    for step in 0..10u8 {
        let x = 0.2 + 0.06 * f32::from(step);
        let y = if step % 2 == 0 { 0.7 } else { 0.5 };
        wait_until_still(frames).await;
        let begin = Instant::now();
        phone.touch(x, y, true, Rotation::Portrait).await;
        wait_for_frame(frames, "after a touch", |_| true).await;
        times.push(begin.elapsed().as_millis());
        // Moves the list a little, up and down in turn, because lifting the
        // finger in the same place would open an entry.
        let end = if step % 2 == 0 { y - 0.1 } else { y + 0.1 };
        phone.touch(x, end, true, Rotation::Portrait).await;
        tokio::time::sleep(Duration::from_millis(60)).await;
        phone.touch(x, end, false, Rotation::Portrait).await;
    }
    phone.shell("settings put system show_touches 0");
    println!("touch to picture, each: {times:?} ms");
    times.sort_unstable();
    println!(
        "touch to picture: median {} ms, slowest {} ms",
        times[times.len() / 2],
        times[times.len() - 1]
    );
}

async fn start(frame_rate: u8, folder: &std::path::Path) -> Phone {
    let sdk = common::engine();
    let adb = sdk.adb();
    let mut config = config(folder);
    config.frame_rate = frame_rate;
    let engine = common::emulator(sdk);
    engine.start(&config).await.unwrap();
    wait_until_running(&engine, &config).await;
    let phone = Phone {
        serial: serial(&adb, &config.device_folder),
        id: config.device_id,
        engine,
        adb,
    };
    phone.shell("svc power stayon true");
    phone.shell("input keyevent WAKEUP; wm dismiss-keyguard");
    phone
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "boots real Android; run with npm run test:boot"]
async fn the_screen_answers_to_touch_keys_and_rotation() {
    let folder = tempfile::tempdir().unwrap();
    let phone = start(30, folder.path()).await;
    let (engine, id) = (&phone.engine, &phone.id);
    let mut frames = engine.frames(id, 720, 1280).await.unwrap();
    wait_for_frame(&mut frames, "in portrait", |frame| {
        (frame.width, frame.height) == (720, 1280)
    })
    .await;

    measure_frames(&phone, &mut frames, 30).await;

    // A tap, and the three buttons of Android.
    phone.open_settings().await;
    phone.open_entry((720.0, 1280.0), Rotation::Portrait).await;
    phone.press(&[("GoBack", true), ("GoBack", false)]).await;
    phone.wait_for_text(ENTRY).await;
    phone.press(&[("GoHome", true), ("GoHome", false)]).await;
    phone
        .wait_for_front("Home", |front| !front.contains("com.android.settings"))
        .await;
    phone.open_recent_apps().await;

    // Rotation: the picture turns, and touches still land where they should.
    phone.open_settings().await;
    for (rotation, size, name) in [
        (Rotation::Landscape, (1280.0, 720.0), "ROTATION_90"),
        (Rotation::ReverseLandscape, (1280.0, 720.0), "ROTATION_270"),
        (Rotation::Portrait, (720.0, 1280.0), "ROTATION_0"),
    ] {
        engine.rotate(id, rotation).await.unwrap();
        wait_for_frame(&mut frames, "turned", |frame| frame.rotation == rotation).await;
        phone.wait_until_turned(name).await;
        phone.open_settings().await;
        phone.open_entry(size, rotation).await;
    }

    // Typing, pasting, and copying back out.
    phone.shell("am start -W -a android.intent.action.INSERT -t vnd.android.cursor.dir/contact");
    tokio::time::sleep(Duration::from_secs(3)).await;
    let layout = phone.layout();
    if layout.contains("First name") {
        let (x, y) = centre(&layout, "First name");
        for down in [true, false] {
            phone
                .touch(x / 720.0, y / 1280.0, down, Rotation::Portrait)
                .await;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    let text = Input::Text {
        text: "Moni A1".into(),
    };
    engine.send(id, vec![text]).await.unwrap();
    phone.wait_for_text("Moni A1").await;
    let mut copied = engine.clipboard(id).await.unwrap();
    // The emulator needs the call before the copy.
    tokio::time::sleep(Duration::from_secs(1)).await;
    let control = |key: &'static str| {
        [
            ("Control", true),
            (key, true),
            (key, false),
            ("Control", false),
        ]
    };
    phone.press(&control("a")).await;
    phone.press(&control("c")).await;
    let copy = async {
        while let Some(text) = copied.recv().await {
            if text == "Moni A1" {
                return;
            }
        }
        panic!("the clipboard stream has ended");
    };
    tokio::time::timeout(LIMIT, copy)
        .await
        .expect("nothing was copied");
    // Without a pause before the keys, as in the app.
    phone.press(&control("a")).await;
    engine.set_clipboard(id, "Zikomo ŵ".into()).await.unwrap();
    phone.press(&control("v")).await;
    phone.wait_for_text("Zikomo ŵ").await;

    let picture = engine.screenshot(id).await.unwrap();
    assert_eq!(picture[..8], *b"\x89PNG\r\n\x1a\n");
    assert_eq!(picture[16..24], [0, 0, 2, 0xD0, 0, 0, 5, 0], "720 x 1280");

    // Off and on again.
    phone.shell("svc power stayon false");
    phone.press(&[("Power", true), ("Power", false)]).await;
    // The emulator sends no sign of it, only a last picture that is black.
    wait_for_frame(&mut frames, "dark", |frame| {
        let pixels = frame.pixels.as_chunks::<4>().0;
        !pixels.is_empty() && pixels.iter().all(|pixel| *pixel == BLACK)
    })
    .await;
    phone.press(&[("Power", true), ("Power", false)]).await;
    wait_for_frame(&mut frames, "lit", |frame| {
        let pixels = frame.pixels.as_chunks::<4>().0;
        pixels.iter().any(|pixel| *pixel != pixels[0])
    })
    .await;

    engine.stop(id, StopMode::Graceful).await.unwrap();
    engine.close().await;
}

/// Only measures. The other test covers what has to work.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "boots real Android; run with npm run test:boot"]
async fn frames_at_60_per_second() {
    let folder = tempfile::tempdir().unwrap();
    let phone = start(60, folder.path()).await;
    let mut frames = phone.engine.frames(&phone.id, 720, 1280).await.unwrap();
    measure_frames(&phone, &mut frames, 60).await;
    phone
        .engine
        .stop(&phone.id, StopMode::Graceful)
        .await
        .unwrap();
}
