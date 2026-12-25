//! Downloads, checks, selects and removes images through `AppState`, with a
//! real HTTP server on this computer and very small archives.

use std::cell::RefCell;
use std::io::{BufRead, BufReader, Cursor, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use sha1::{Digest, Sha1};
use tempfile::TempDir;
use thabiphone_lib::core::AppState;
use thabiphone_lib::image::catalog::CatalogImage;
use thabiphone_lib::image::library::{ImageLibrary, Progress};
use thabiphone_lib::image::{Description, Origin, host_abi};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

const ID: &str = "android-34-default";
const SDK_ID: &str = "android-34/google_apis/native";

#[derive(Clone, Copy, PartialEq)]
enum Server {
    Normal,
    /// Ignores requests for a part of the file.
    WholeFileOnly,
    /// Closes the connection halfway through the first answer.
    BreaksOnce,
    /// Sends half of the file and then stays silent.
    Stalls,
}

struct Setup {
    folder: TempDir,
    catalog: CatalogImage,
    /// The `Range` header of every request, or an empty text.
    requests: Arc<Mutex<Vec<String>>>,
}

impl Setup {
    fn new(server: Server) -> Self {
        Self::with_archive(server, archive(host_abi(), "4"))
    }

    fn with_archive(server: Server, archive: Vec<u8>) -> Self {
        let requests = Arc::new(Mutex::new(Vec::new()));
        let catalog = CatalogImage {
            id: ID.into(),
            description: Description {
                api: "34".into(),
                abi: host_abi().into(),
                tag: "default".into(),
                revision: "4".into(),
            },
            url: serve(archive.clone(), server, requests.clone()),
            size_bytes: archive.len() as u64,
            unpacked_bytes: 400_000,
            sha1: Sha1::digest(&archive)
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect(),
            license_url: "https://example.com".into(),
        };
        let folder = tempfile::tempdir().unwrap();
        write_image(&folder.path().join("sdk").join(SDK_ID), "google_apis");
        Self {
            folder,
            catalog,
            requests,
        }
    }

    /// A new `AppState` on the same files, as after a restart.
    fn open(&self) -> AppState {
        let folder = self.folder.path();
        AppState::new(
            &folder.join("thabiphone.db"),
            None,
            ImageLibrary::new(
                folder.join("images"),
                Some(folder.join("sdk")),
                vec![self.catalog.clone()],
            ),
            folder.join("devices"),
        )
    }

    fn image_folder(&self) -> PathBuf {
        self.folder.path().join("images").join(ID)
    }

    fn part(&self) -> PathBuf {
        self.folder
            .path()
            .join("images")
            .join(format!("{ID}.zip.part"))
    }

    fn requests(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}

fn properties(tag: &str, abi: &str, revision: &str) -> String {
    format!(
        "Pkg.Revision={revision}\nAndroidVersion.ApiLevel=34\nSystemImage.Abi={abi}\nSystemImage.TagId={tag}\n"
    )
}

fn write_image(folder: &Path, tag: &str) {
    std::fs::create_dir_all(folder).unwrap();
    for (name, text) in [
        ("source.properties", properties(tag, host_abi(), "14")),
        ("system.img", "system".into()),
        ("ramdisk.img", "ramdisk".into()),
        ("kernel-ranchu", "kernel".into()),
    ] {
        std::fs::write(folder.join(name), text).unwrap();
    }
}

/// An archive laid out like Google's, with one folder inside.
fn archive(abi: &str, revision: &str) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in [
        (
            "source.properties",
            properties("default", abi, revision).into_bytes(),
        ),
        ("system.img", noise(300_000)),
        ("ramdisk.img", noise(1000)),
        ("kernel-ranchu", noise(1000)),
    ] {
        zip.start_file(format!("{abi}/{name}"), SimpleFileOptions::default())
            .unwrap();
        zip.write_all(&content).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// Bytes that hardly compress, always the same.
fn noise(length: usize) -> Vec<u8> {
    let mut state = 1u32;
    std::iter::repeat_with(|| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 24) as u8
    })
    .take(length)
    .collect()
}

fn serve(file: Vec<u8>, server: Server, requests: Arc<Mutex<Vec<String>>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/image.zip", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let mut silent = Vec::new();
        for (index, stream) in listener.incoming().enumerate() {
            let mut stream = stream.unwrap();
            let range = BufReader::new(&stream)
                .lines()
                .map(Result::unwrap)
                .take_while(|line| !line.is_empty())
                .find_map(|line| {
                    line.to_lowercase()
                        .strip_prefix("range: ")
                        .map(str::to_owned)
                })
                .unwrap_or_default();
            requests.lock().unwrap().push(range.clone());

            let start = range
                .strip_prefix("bytes=")
                .and_then(|range| range.strip_suffix('-'))
                .filter(|_| server != Server::WholeFileOnly)
                .map_or(0, |start| start.parse::<usize>().unwrap());
            let status = if start > 0 {
                format!(
                    "206 Partial Content\r\nContent-Range: bytes {start}-{}/{}",
                    file.len() - 1,
                    file.len()
                )
            } else {
                "200 OK".into()
            };
            let body = &file[start..];
            let sent = match server {
                Server::BreaksOnce if index == 0 => body.len() / 2,
                Server::Stalls => body.len() / 2,
                _ => body.len(),
            };
            // A cancelled client closes the connection, which is fine.
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(&body[..sent]);
            if server == Server::Stalls {
                silent.push(stream);
            }
        }
    });
    url
}

#[tokio::test]
async fn an_image_is_downloaded_selected_and_removed() {
    let setup = Setup::new(Server::Normal);
    let state = setup.open();
    let before = state.images().unwrap();
    assert_eq!(before.available[0].id, ID);
    // The phone's disk of 8 GB and a fifth more, and Android.
    assert_eq!(before.available[0].needed_bytes, 10_307_921_510 + 400_000);
    assert!(before.free_bytes.is_some());
    assert_eq!(before.selected, None);

    let stages = RefCell::new(Vec::new());
    let after = state
        .download_image(ID, true, |progress| stages.borrow_mut().push(progress))
        .await
        .unwrap();

    let total_bytes = setup.catalog.size_bytes;
    let stages = stages.into_inner();
    assert_eq!(
        stages[stages.len() - 3..],
        [
            Progress::Downloading {
                received_bytes: total_bytes,
                total_bytes
            },
            Progress::Verifying,
            Progress::Unpacking
        ]
    );
    let image = after.installed.iter().find(|image| image.id == ID).unwrap();
    assert_eq!(image.origin, Origin::ThabiPhone);
    assert_eq!(image.problem, None);
    assert!(after.available.is_empty());
    assert_eq!(
        std::fs::read(setup.image_folder().join("system.img")).unwrap(),
        noise(300_000)
    );
    assert!(!setup.part().exists());

    state.select_image(ID).unwrap();
    drop(state);
    let state = setup.open();
    assert_eq!(state.images().unwrap().selected.as_deref(), Some(ID));

    let removed = state.remove_image(ID).unwrap();
    assert_eq!(removed.selected, None);
    assert_eq!(removed.available[0].id, ID);
    assert!(!setup.image_folder().exists());
}

#[tokio::test]
async fn an_interrupted_download_continues_where_it_stopped() {
    let setup = Setup::new(Server::BreaksOnce);

    let error = setup
        .open()
        .download_image(ID, true, |_| {})
        .await
        .unwrap_err();
    assert_eq!(error.code(), "download");
    let received = std::fs::metadata(setup.part()).unwrap().len();
    assert!(received > 0);
    let state = setup.open();
    assert_eq!(
        state.images().unwrap().available[0].received_bytes,
        received
    );

    state.download_image(ID, true, |_| {}).await.unwrap();

    assert_eq!(setup.requests(), ["".into(), format!("bytes={received}-")]);
}

#[tokio::test]
async fn a_complete_download_is_installed_without_the_internet() {
    let complete = archive(host_abi(), "4");
    let setup = Setup::with_archive(Server::WholeFileOnly, complete.clone());
    std::fs::create_dir_all(setup.folder.path().join("images")).unwrap();
    std::fs::write(setup.part(), complete).unwrap();

    let installed = setup.open().download_image(ID, true, |_| {}).await.unwrap();

    assert!(installed.installed.iter().any(|image| image.id == ID));
    assert!(setup.requests().is_empty());
}

#[tokio::test]
async fn a_server_that_cannot_continue_sends_the_whole_file_again() {
    let setup = Setup::new(Server::WholeFileOnly);
    std::fs::create_dir_all(setup.part().parent().unwrap()).unwrap();
    std::fs::write(setup.part(), "old bytes").unwrap();

    setup.open().download_image(ID, true, |_| {}).await.unwrap();

    assert_eq!(setup.requests(), ["bytes=9-"]);
}

#[tokio::test]
async fn a_changed_file_is_refused_and_deleted() {
    let mut setup = Setup::new(Server::Normal);
    setup.catalog.sha1 = "0".repeat(40);
    let state = setup.open();

    let error = state.download_image(ID, true, |_| {}).await.unwrap_err();

    assert_eq!(error.code(), "image_damaged");
    assert!(!setup.part().exists());
    assert!(!setup.image_folder().exists());
    assert_eq!(state.images().unwrap().installed.len(), 1);
}

#[tokio::test]
async fn an_archive_with_another_image_is_refused() {
    let setup = Setup::with_archive(Server::Normal, archive(host_abi(), "5"));
    let state = setup.open();

    let error = state.download_image(ID, true, |_| {}).await.unwrap_err();

    assert_eq!(error.code(), "invalid_image");
    assert!(!setup.image_folder().exists());
    assert!(!setup.folder.path().join("images/.unpacking").exists());
}

#[tokio::test]
async fn a_cancelled_download_keeps_what_arrived() {
    let setup = Setup::new(Server::Stalls);
    let state = setup.open();

    let cancel_after_some_data = async {
        while std::fs::metadata(setup.part()).map_or(0, |file| file.len()) == 0 {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        let busy = state.download_image(ID, true, |_| {}).await.unwrap_err();
        assert_eq!(busy.code(), "images_busy");
        state.cancel_image_download();
    };
    let (result, ()) = tokio::join!(
        state.download_image(ID, true, |_| {}),
        cancel_after_some_data
    );

    assert_eq!(result.unwrap_err().code(), "download_cancelled");
    assert!(state.images().unwrap().available[0].received_bytes > 0);
}

#[tokio::test]
async fn an_unfinished_download_can_be_deleted() {
    let setup = Setup::new(Server::Normal);
    let state = setup.open();
    std::fs::create_dir_all(setup.part().parent().unwrap()).unwrap();
    std::fs::write(setup.part(), "half").unwrap();
    assert_eq!(state.images().unwrap().available[0].received_bytes, 4);

    let after = state.discard_image_download(ID).unwrap();

    assert_eq!(after.available[0].received_bytes, 0);
    assert!(!setup.part().exists());
    let unknown = state.discard_image_download("../thabiphone").unwrap_err();
    assert_eq!(unknown.code(), "image_not_found");
}

#[tokio::test]
async fn nothing_is_downloaded_before_the_licence_is_accepted() {
    let setup = Setup::new(Server::Normal);

    let error = setup
        .open()
        .download_image(ID, false, |_| {})
        .await
        .unwrap_err();

    assert_eq!(error.code(), "license_not_accepted");
    assert!(setup.requests().is_empty());
}

#[test]
fn images_of_the_android_sdk_can_be_selected_but_not_removed() {
    let setup = Setup::new(Server::Normal);
    let state = setup.open();

    let image = &state.images().unwrap().installed[0];
    assert_eq!(image.id, SDK_ID);
    assert_eq!(image.origin, Origin::AndroidSdk);
    assert!(image.google_services);
    assert_eq!(
        state.select_image(SDK_ID).unwrap().selected.as_deref(),
        Some(SDK_ID)
    );

    assert_eq!(
        state.remove_image(SDK_ID).unwrap_err().code(),
        "image_not_ours"
    );
    let folder = setup.folder.path().join("sdk").join(SDK_ID);
    assert!(folder.join("system.img").is_file());

    // Removed in Android Studio: ThabiPhone notices.
    std::fs::remove_dir_all(folder).unwrap();
    assert_eq!(state.images().unwrap().selected, None);
}

#[test]
fn an_unusable_image_cannot_be_selected() {
    let setup = Setup::new(Server::Normal);
    let state = setup.open();
    std::fs::remove_file(
        setup
            .folder
            .path()
            .join("sdk")
            .join(SDK_ID)
            .join("system.img"),
    )
    .unwrap();

    assert_eq!(
        state.select_image(SDK_ID).unwrap_err().code(),
        "invalid_image"
    );
    assert_eq!(
        state.select_image("missing").unwrap_err().code(),
        "image_not_found"
    );
}
