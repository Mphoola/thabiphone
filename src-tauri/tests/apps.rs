//! Installs, uses and removes a real app in real Android. Like `boot.rs`, it
//! only runs with `npm run test:apps`.
//!
//! `THABIPHONE_TEST_APKS` names a folder with two versions of Fossify
//! Calculator, `org.fossify.math_9.apk` and `org.fossify.math_10.apk`.

mod common;

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use common::{config, serial, shell, wait_until_running};
use sha1::{Digest, Sha1};
use thabiphone_lib::adb::network::{Direction, Internet, Port};
use thabiphone_lib::adb::packages::Progress;
use thabiphone_lib::apk::AppInfo;
use thabiphone_lib::bundle::{Opened, choice};
use thabiphone_lib::engine::input::{Input, Rotation};
use thabiphone_lib::engine::{StopMode, VirtualizationBackend};

const LIMIT: Duration = Duration::from_secs(30);
const APP: &str = "org.fossify.math";
const READER: &str = "com.thabiphone.reader";

/// The middle of the element with this id, from `bounds="[l,t][r,b]"`.
fn centre(layout: &str, id: &str) -> Option<(f32, f32)> {
    let element = &layout[layout.find(&format!("resource-id=\"{APP}:id/{id}\""))?..];
    let bounds = &element[element.find("bounds=\"")? + 8..];
    let numbers: Vec<f32> = bounds[..bounds.find('"')?]
        .split(|letter: char| !letter.is_ascii_digit())
        .filter_map(|number| number.parse().ok())
        .collect();
    Some((
        (numbers[0] + numbers[2]) / 2.0,
        (numbers[1] + numbers[3]) / 2.0,
    ))
}

/// Also saves the picture, so that a person can look at it.
fn check_icon(source: &str, app: &AppInfo) {
    let icon = app.icon.as_deref().expect("the calculator has an icon");
    let picture = icon.strip_prefix("data:image/").expect(icon);
    let (kind, content) = picture.split_once(";base64,").expect(icon);
    println!("icon of the {source}: {kind}, {} characters", icon.len());
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/phase7b-checks");
    std::fs::create_dir_all(&folder).unwrap();
    let ending = kind.split('+').next().unwrap();
    let content = BASE64_STANDARD.decode(content).unwrap();
    std::fs::write(folder.join(format!("icon-{source}.{ending}")), content).unwrap();
}

async fn wait_for(what: &str, layout: impl Fn() -> String, done: impl Fn(&str) -> bool) -> String {
    let begin = Instant::now();
    loop {
        let now = layout();
        if done(&now) {
            return now;
        }
        assert!(begin.elapsed() < LIMIT, "{what} is not in {now}");
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "boots real Android; run with npm run test:apps"]
async fn a_real_app_is_installed_used_replaced_and_removed() {
    let folder = std::env::var_os("THABIPHONE_TEST_APKS")
        .map(PathBuf::from)
        .expect("THABIPHONE_TEST_APKS is not set");
    let (old, new) = (
        folder.join("org.fossify.math_9.apk"),
        folder.join("org.fossify.math_10.apk"),
    );
    let sdk = common::engine();
    let program = sdk.adb();
    let device = tempfile::tempdir().unwrap();
    let config = config(device.path());
    let engine = common::emulator(sdk);
    let id = &config.device_id;
    engine.start(&config).await.unwrap();
    wait_until_running(&engine, &config).await;
    let serial = serial(&program, &config.device_folder);
    let shell = |command: &str| shell(&program, &serial, command);
    // While a window opens there is no layout yet, only an error. The old file
    // goes first, so that an earlier screen is never read again.
    let layout = || {
        shell(
            "cd /sdcard; rm -f screen.xml; uiautomator dump /sdcard/screen.xml 2>&1; cat screen.xml 2>&1 || true",
        )
    };
    let adb = engine.adb(id).await.unwrap();
    println!("adb: {} {}", adb.serial(), adb.version().await.unwrap());
    assert_eq!(adb.serial(), serial);

    // The file itself says what it is.
    let file = Opened::describe(&old).unwrap();
    println!("file: {:?}, version {:?}", file.file_name, file.app.version);
    check_icon("file", &file.app);
    assert_eq!((file.app.package.as_str(), file.app.version_code), (APP, 9));
    assert!(adb.packages().await.unwrap().is_empty());
    assert_eq!(adb.open(APP).await.unwrap_err().code(), "app_cannot_open");

    // Install, open and use it.
    let install = |file: &Path| {
        let (adb, file) = (adb.clone(), file.to_owned());
        async move {
            let begin = Instant::now();
            let copied = std::sync::Mutex::new(0);
            let result = adb
                .install(&file, |step| {
                    if let Progress::Copying { done, .. } = step {
                        *copied.lock().unwrap() = done;
                    }
                })
                .await;
            println!(
                "install: {:.1} s, {} bytes, {result:?}",
                begin.elapsed().as_secs_f32(),
                copied.into_inner().unwrap()
            );
            result
        }
    };
    install(&old).await.unwrap();
    let packages = adb.packages().await.unwrap();
    assert_eq!(packages.len(), 1);
    let installed = adb.app_info(&packages[0]).await.unwrap();
    assert_eq!(installed, file.app);
    check_icon("installed", &installed);
    shell("svc power stayon true; input keyevent WAKEUP; wm dismiss-keyguard");
    let begin = Instant::now();
    adb.open(APP).await.unwrap();
    wait_for("the calculator", layout, |now| {
        centre(now, "btn_1").is_some()
    })
    .await;
    println!("opened: {:.1} s", begin.elapsed().as_secs_f32());
    for key in ["btn_4", "btn_0", "btn_plus", "btn_2", "btn_equals"] {
        let now = wait_for(key, layout, |now| centre(now, key).is_some()).await;
        let (x, y) = centre(&now, key).unwrap();
        for down in [true, false] {
            let touch = Input::Touch {
                finger: 0,
                x: x / 720.0,
                y: y / 1280.0,
                down,
                rotation: Rotation::Portrait,
            };
            engine.send(id, vec![touch]).await.unwrap();
            tokio::time::sleep(Duration::from_millis(60)).await;
        }
    }
    wait_for("the result of 40 + 2", layout, |now| {
        now.contains("text=\"42\"")
    })
    .await;

    // A newer version replaces it. An older one, and a file without a
    // signature, are refused.
    install(&new).await.unwrap();
    let packages = adb.packages().await.unwrap();
    assert_eq!(adb.app_info(&packages[0]).await.unwrap().version_code, 10);
    let error = install(&old).await.unwrap_err();
    assert_eq!(error.code(), "app_not_installed");
    assert!(error.to_string().contains("newer version"), "{error}");
    let unsigned = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny.apk");
    let error = install(&unsigned).await.unwrap_err();
    assert_eq!(error.code(), "app_not_installed", "{error}");

    // Remove it, and install it again.
    adb.uninstall(APP).await.unwrap();
    assert!(adb.packages().await.unwrap().is_empty());
    assert_eq!(
        adb.uninstall(APP).await.unwrap_err().code(),
        "app_not_removed"
    );
    install(&new).await.unwrap();
    adb.open(APP).await.unwrap();
    wait_for("the calculator", layout, |now| {
        centre(now, "btn_1").is_some()
    })
    .await;

    // Android's own check of the internet depends on this computer's network.
    let begin = Instant::now();
    let mut internet = adb.internet().await.unwrap();
    while internet != Internet::Works && begin.elapsed() < LIMIT {
        tokio::time::sleep(Duration::from_secs(1)).await;
        internet = adb.internet().await.unwrap();
    }
    println!("internet: {internet:?}");
    println!(
        "{}",
        shell("dumpsys connectivity | grep -m3 -E 'Active default|NetworkAgentInfo'")
    );
    assert_ne!(internet, Internet::NoNetwork);

    // From this computer to Android.
    let computer = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let to_android = Port {
        direction: Direction::ToAndroid,
        computer,
        android: 7070,
    };
    adb.add_port(to_android).await.unwrap();
    assert_eq!(adb.ports().await.unwrap(), [to_android]);
    assert!(adb.add_port(to_android).await.is_err(), "taken twice");
    let mut server = std::process::Command::new(&program)
        .args(["-s", &serial, "shell", "echo muli bwanji | nc -l -p 7070"])
        .spawn()
        .unwrap();
    let begin = Instant::now();
    let mut text = String::new();
    while text.is_empty() && begin.elapsed() < LIMIT {
        tokio::time::sleep(Duration::from_millis(300)).await;
        let mut stream = TcpStream::connect(("127.0.0.1", computer)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        // The connection closes without a word while nobody listens there.
        let _ = stream.read_to_string(&mut text);
    }
    assert_eq!(text.trim(), "muli bwanji");
    let _ = server.kill();
    server.wait().unwrap();

    // And from Android to a server on this computer.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let to_computer = Port {
        direction: Direction::ToComputer,
        computer: listener.local_addr().unwrap().port(),
        android: 3000,
    };
    adb.add_port(to_computer).await.unwrap();
    assert_eq!(adb.ports().await.unwrap(), [to_android, to_computer]);
    let answer = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream.write_all(b"zikomo").unwrap();
    });
    // Without open input, nc ends before the answer arrives.
    assert_eq!(shell("sleep 2 | nc -w 5 127.0.0.1 3000"), "zikomo");
    answer.join().unwrap();
    for port in [to_android, to_computer] {
        adb.remove_port(port).await.unwrap();
    }
    assert!(adb.ports().await.unwrap().is_empty());

    // A paused Android does not leave anybody waiting.
    engine.pause(id).await.unwrap();
    assert_eq!(
        engine.adb(id).await.unwrap_err().code(),
        "device_not_running"
    );
    engine.resume(id).await.unwrap();
    engine.stop(id, StopMode::Graceful).await.unwrap();
    engine.close().await;
}

/// `calculator.xapk` and `reader.apk` come from `make-bundle.sh`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "boots real Android; run with npm run test:apps"]
async fn an_app_in_several_parts_and_other_files_reach_android() {
    let folder = std::env::var_os("THABIPHONE_TEST_APKS")
        .map(PathBuf::from)
        .expect("THABIPHONE_TEST_APKS is not set");
    let opened = Opened::open(&folder.join("calculator.xapk")).unwrap();
    let sdk = common::engine();
    let program = sdk.adb();
    let device = tempfile::tempdir().unwrap();
    let config = config(device.path());
    let engine = common::emulator(sdk);
    let id = &config.device_id;
    engine.start(&config).await.unwrap();
    wait_until_running(&engine, &config).await;
    let serial = serial(&program, &config.device_folder);
    let shell = |command: &str| shell(&program, &serial, command);
    let adb = engine.adb(id).await.unwrap();

    let phone = adb.phone().await.unwrap();
    println!("{phone:?}");
    let api = common::description(&config.system_image).api;
    assert_eq!(api.split('.').next().unwrap(), phone.api.to_string());
    assert_eq!(phone.density, 320);
    let parts = choice::fitting(&opened.parts, &phone).unwrap();
    let names: Vec<_> = parts
        .iter()
        .filter_map(|part| Some(part.split.as_ref()?.name.as_str()))
        .collect();
    println!("parts: {names:?}");
    assert_eq!(names.len(), 3, "{names:?}");
    for name in ["config.arm64_v8a", "config.xhdpi", "config.en"] {
        assert!(names.contains(&name), "{names:?}");
    }

    // Without its main part Android refuses, and nothing is half there.
    let error = adb.install_parts(&parts[1..], |_| {}).await.unwrap_err();
    assert_eq!(error.code(), "app_not_installed", "{error}");
    assert!(adb.packages().await.unwrap().is_empty());

    let begin = Instant::now();
    adb.install_parts(&parts, |_| {}).await.unwrap();
    println!("installed: {:.1} s", begin.elapsed().as_secs_f32());
    let packages = adb.packages().await.unwrap();
    assert_eq!(adb.app_info(&packages[0]).await.unwrap(), opened.file.app);
    let paths = shell(&format!("pm path {APP}"));
    assert_eq!(paths.lines().count(), 4, "{paths}");

    let data = &opened.data[0];
    adb.send_app_data(APP, &data.name, &data.path, |_| {})
        .await
        .unwrap();
    let place = format!("/sdcard/Android/obb/{APP}/{}", data.name);
    println!("{}", shell(&format!("ls -l {place}")));
    shell("svc power stayon true; input keyevent WAKEUP; wm dismiss-keyguard");
    adb.open(APP).await.unwrap();
    let layout = || {
        shell(
            "cd /sdcard; rm -f screen.xml; uiautomator dump /sdcard/screen.xml 2>&1; cat screen.xml 2>&1 || true",
        )
    };
    let notice = |now: &str| now.contains("text=\"Android App Compatibility\"");
    let shown = wait_for("the calculator", layout, |now| {
        notice(now) || centre(now, "btn_1").is_some()
    })
    .await;
    // Android with 16 KB memory pages tells once that an app was made for
    // smaller ones, and then runs it. A person presses OK.
    if notice(&shown) {
        println!("Android's notice about 16 KB pages was shown");
        shell("input keyevent TAB TAB ENTER");
        wait_for("the calculator", layout, |now| {
            !notice(now) && centre(now, "btn_1").is_some()
        })
        .await;
    }

    // An app must be able to read its data, and not only adb. The calculator
    // has none, so a small app looks for it and writes down what it read.
    adb.install(&folder.join("reader.apk"), |_| {})
        .await
        .unwrap();
    adb.send_app_data(READER, &data.name, &data.path, |_| {})
        .await
        .unwrap();
    adb.open(READER).await.unwrap();
    let log = || shell("logcat -d -s ThabiPhoneReader:I");
    let seen = wait_for("the reader's answer", log, |now| now.contains(&data.name)).await;
    println!("the app read: {seen}");
    let sum: String = Sha1::digest(std::fs::read(&data.path).unwrap())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert!(seen.contains(&sum), "the app cannot read its data file");

    // Other files, twice under the same name.
    let file = device.path().join("Zanga's $(id) 写真 é.txt");
    std::fs::write(&file, "muli bwanji").unwrap();
    let first = adb.send_to_downloads(&file, |_| {}).await.unwrap();
    std::fs::write(&file, "zikomo").unwrap();
    let second = adb.send_to_downloads(&file, |_| {}).await.unwrap();
    println!("{first:?}, {second:?}");
    assert_eq!(second, "Zanga's $(id) 写真 é (1).txt");
    assert_eq!(shell("cat /sdcard/Download/*é.txt"), "muli bwanji");
    assert_eq!(shell("cat /sdcard/Download/*1*.txt"), "zikomo");
    // What the Files app and other apps are told.
    let known = shell(
        "content query --uri content://media/external/downloads --projection _display_name:_size",
    );
    println!("{known}");
    assert_eq!(known.matches("Zanga").count(), 2, "{known}");
    assert!(known.contains("_size=11") && known.contains("_size=6"));

    engine.stop(id, StopMode::Graceful).await.unwrap();
    engine.close().await;
}
