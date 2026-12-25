use std::io::Write;

use prost::Message;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::choice::{Phone, fitting};
use super::toc::*;
use super::*;

const MAIN: &[u8] = include_bytes!("../../tests/fixtures/manifests/main.bin");
const ARM64: &[u8] = include_bytes!("../../tests/fixtures/manifests/arm64.bin");
const ENGLISH: &[u8] = include_bytes!("../../tests/fixtures/manifests/english.bin");
const NEWER: &[u8] = include_bytes!("../../tests/fixtures/manifests/newer.bin");
const OTHER: &[u8] = include_bytes!("../../tests/fixtures/manifests/other.bin");
const OBB: &str = "Android/obb/org.example.app/main.7.org.example.app.obb";

fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, content) in files {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(content).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn apk(manifest: &[u8], abi: Option<&str>) -> Vec<u8> {
    let library = abi.map(|abi| format!("lib/{abi}/libapp.so"));
    let mut files = vec![(MANIFEST, manifest)];
    files.extend(
        library
            .iter()
            .map(|name| (name.as_str(), b"code".as_slice())),
    );
    zip(&files)
}

struct Archive {
    _folder: TempDir,
    path: PathBuf,
}

impl Archive {
    fn new(name: &str, content: &[u8]) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(name);
        std::fs::write(&path, content).unwrap();
        Self {
            _folder: folder,
            path,
        }
    }

    fn refused(&self, reason: &str) {
        for error in [
            Opened::open(&self.path).unwrap_err(),
            Opened::describe(&self.path).unwrap_err(),
        ] {
            assert_eq!(error.code(), "invalid_apk");
            assert!(error.to_string().contains(reason), "{error}");
        }
    }
}

fn phone() -> Phone {
    Phone {
        abis: vec!["arm64-v8a".into()],
        api: 34,
        density: 320,
        languages: vec!["en".into()],
    }
}

fn part(name: &str) -> Part {
    Part {
        path: PathBuf::new(),
        bytes: 1,
        split: (!name.is_empty()).then(|| Split { name: name.into() }),
        abis: vec![],
        since: None,
    }
}

fn chosen(names: &[&str], phone: &Phone) -> Vec<String> {
    let parts: Vec<Part> = names.iter().map(|name| part(name)).collect();
    let names = fitting(&parts, phone).unwrap().into_iter();
    names
        .map(|part| part.split.as_ref().map_or("", |split| &split.name).into())
        .collect()
}

/// XAPK has its own names, SAI and APKM use `base.apk` and `split_config…`.
#[test]
fn every_kind_of_archive_is_read() {
    let (main, arm64, english) = (
        apk(MAIN, None),
        apk(ARM64, Some("arm64-v8a")),
        apk(ENGLISH, None),
    );
    for (name, files) in [
        (
            "app.xapk",
            vec![
                ("config.arm64_v8a.apk", arm64.as_slice()),
                ("manifest.json", b"{}"),
                ("icon.png", b"picture"),
                (OBB, b"data"),
                ("org.example.app.apk", &main),
                ("config.en.apk", &english),
            ],
        ),
        (
            "app.apks",
            vec![
                ("meta.sai_v2.json", b"{}".as_slice()),
                ("base.apk", &main),
                ("split_config.arm64_v8a.apk", &arm64),
                ("split_config.en.apk", &english),
            ],
        ),
        (
            "app.apkm",
            vec![
                ("info.json", b"{}".as_slice()),
                ("base.apk", &main),
                ("split_config.arm64_v8a.apk", &arm64),
                ("split_config.en.apk", &english),
            ],
        ),
    ] {
        let content = zip(&files);
        let archive = Archive::new(name, &content);

        let opened = Opened::open(&archive.path).unwrap();

        let file = &opened.file;
        assert_eq!(file.app.package, "org.example.app");
        assert_eq!(
            (file.app.name.as_str(), file.app.version_code),
            ("Example", 7)
        );
        assert_eq!(
            (file.file_name.as_str(), file.bytes),
            (name, content.len() as u64)
        );
        assert_eq!(file.abis, ["arm64-v8a"]);
        assert_eq!(*file, Opened::describe(&archive.path).unwrap());
        let fitting = fitting(&opened.parts, &phone()).unwrap();
        assert_eq!(fitting.len(), 3, "{name}");
        assert!(fitting[0].split.is_none(), "the main part goes first");
        assert_eq!(std::fs::read(&fitting[0].path).unwrap(), main);
        let data: Vec<_> = opened.data.iter().map(|data| data.name.as_str()).collect();
        assert_eq!(
            data,
            if name == "app.xapk" {
                vec!["main.7.org.example.app.obb"]
            } else {
                vec![]
            }
        );
    }
}

#[test]
fn nothing_stays_unpacked() {
    let archive = Archive::new(
        "app.xapk",
        &zip(&[("a.apk", &apk(MAIN, None)), (OBB, b"data")]),
    );
    let opened = Opened::open(&archive.path).unwrap();
    let folder = opened.parts[0].path.parent().unwrap().to_owned();
    assert_eq!(std::fs::read(&opened.data[0].path).unwrap(), b"data");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&folder).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0, "only this user can look into it");
    }
    drop(opened);
    assert!(!folder.exists());
}

#[test]
fn bundletool_archives_offer_the_edition_for_this_android() {
    let set = |paths: &[&str]| ApkSet {
        apk_description: paths
            .iter()
            .map(|path| ApkDescription {
                path: (*path).into(),
            })
            .collect(),
    };
    let variant = |since, paths: &[&str]| Variant {
        targeting: Some(VariantTargeting {
            sdk: Some(SdkVersionTargeting {
                value: vec![SdkVersion {
                    min: Some(Number { value: since }),
                }],
            }),
        }),
        apk_set: vec![set(paths)],
    };
    let table = BuildApksResult {
        variant: vec![
            variant(1, &["standalones/standalone-arm64_v8a.apk"]),
            variant(
                21,
                &[
                    "splits/base-master.apk",
                    "splits/base-en.apk",
                    "instant/base.apk",
                ],
            ),
            variant(29, &["splits/base-master_2.apk", "splits/base-en_2.apk"]),
            variant(35, &["splits/base-master_3.apk"]),
        ],
        asset_slice_set: vec![],
    }
    .encode_to_vec();
    let (main, english) = (apk(MAIN, None), apk(ENGLISH, None));
    let newest = apk(MAIN, Some("arm64-v8a"));
    let archive = Archive::new(
        "app.apks",
        &zip(&[
            ("toc.pb", &table),
            ("standalones/standalone-arm64_v8a.apk", &main),
            ("splits/base-master.apk", &main),
            ("splits/base-en.apk", &english),
            ("splits/base-master_2.apk", &newest),
            ("splits/base-en_2.apk", &english),
            ("splits/base-master_3.apk", &main),
            ("instant/base.apk", &main),
            ("not-in-the-table.apk", &apk(OTHER, None)),
        ]),
    );

    let opened = Opened::open(&archive.path).unwrap();
    assert_eq!(opened.parts.len(), 6);
    let chosen = fitting(&opened.parts, &phone()).unwrap();
    assert_eq!(chosen.len(), 2);
    assert_eq!(std::fs::read(&chosen[0].path).unwrap(), newest);

    let universal = BuildApksResult {
        variant: vec![Variant {
            targeting: None,
            apk_set: vec![set(&["universal.apk"])],
        }],
        asset_slice_set: vec![],
    };
    let archive = Archive::new(
        "app.apks",
        &zip(&[
            ("toc.pb", &universal.encode_to_vec()),
            ("universal.apk", &main),
        ]),
    );
    let opened = Opened::open(&archive.path).unwrap();
    assert_eq!(fitting(&opened.parts, &phone()).unwrap().len(), 1);
}

#[test]
fn only_the_parts_that_fit_are_chosen() {
    let all = [
        "config.armeabi_v7a",
        "config.arm64_v8a",
        "config.x86_64",
        "config.hdpi",
        "config.xhdpi",
        "config.xxhdpi",
        "config.en",
        "config.fr",
        "config.in",
        "",
        "camera",
        "camera.config.arm64_v8a",
        "camera.config.x86",
        "camera.config.xxxhdpi",
        "camera.config.mdpi",
        "textures.config.astc",
    ];
    assert_eq!(
        chosen(&all, &phone()),
        [
            "",
            "config.arm64_v8a",
            "config.xhdpi",
            "config.en",
            "camera",
            "camera.config.arm64_v8a",
            "camera.config.xxxhdpi",
            "textures.config.astc",
        ]
    );

    let other = Phone {
        abis: vec!["x86_64".into(), "x86".into()],
        density: 700,
        languages: vec!["id".into(), "fr".into()],
        ..phone()
    };
    assert_eq!(
        chosen(&all[..10], &other),
        [
            "",
            "config.x86_64",
            "config.xxhdpi",
            "config.fr",
            "config.in"
        ]
    );
}

#[test]
fn an_app_for_another_processor_is_refused_before_installing() {
    let parts = ["", "config.armeabi_v7a", "config.x86"].map(part);
    let text = fitting(&parts, &phone()).unwrap_err().to_string();
    assert!(
        text.contains("only has code for armeabi-v7a, x86"),
        "{text}"
    );
    assert!(text.contains("this phone needs arm64-v8a"), "{text}");
}

#[test]
fn unfit_archives_are_refused_with_a_reason() {
    let (main, english) = (apk(MAIN, None), apk(ENGLISH, None));
    Archive::new("app.apkm", b"not a zip").refused("Old APKM files are encrypted");
    Archive::new("app.apk", &english).refused("only one part of an app");
    for (files, reason) in [
        (vec![("readme.txt", b"text".as_slice())], "no app in it"),
        (
            vec![("config.en.apk", english.as_slice())],
            "main part of the app is missing",
        ),
        (
            vec![("base.apk", main.as_slice()), ("en.apk", &apk(NEWER, None))],
            "different versions",
        ),
        (
            vec![("base.apk", main.as_slice()), ("en.apk", &apk(OTHER, None))],
            "different apps",
        ),
        (vec![("base.apk", b"broken".as_slice())], "damaged"),
        (
            vec![("base.apk", main.as_slice()), ("../x.apk", &english)],
            "unsafe path",
        ),
        (
            vec![
                ("base.apk", main.as_slice()),
                ("a/x.obb", b"1"),
                ("b/x.obb", b"2"),
            ],
            "name of a data file",
        ),
        (
            vec![("base.apk", main.as_slice()), ("a/$(reboot).obb", b"1")],
            "name of a data file",
        ),
        (
            vec![("base.apk", main.as_slice()), ("toc.pb", b"\xff")],
            "table of contents",
        ),
    ] {
        Archive::new("app.xapk", &zip(&files)).refused(reason);
    }

    let mut link = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    link.add_symlink("base.apk", "/etc/passwd", SimpleFileOptions::default())
        .unwrap();
    Archive::new("app.xapk", &link.finish().unwrap().into_inner()).refused("unsafe path");
}

#[test]
fn the_same_part_twice_is_refused() {
    let error = fitting(&["", "camera", "camera"].map(part), &phone()).unwrap_err();
    assert!(error.to_string().contains("more than once"), "{error}");
}

/// Changes the size that the archive announces, as a zip bomb does.
#[test]
fn no_more_is_unpacked_than_announced() {
    let main = apk(MAIN, None);
    let mut content = zip(&[("base.apk", &main), (OBB, &[7; 5000])]);
    let size = 5000u32.to_le_bytes();
    let places: Vec<usize> = (0..content.len() - 4)
        .filter(|place| content[*place..place + 4] == size)
        .collect();
    assert!(!places.is_empty());
    for place in places {
        content[place..place + 4].copy_from_slice(&50u32.to_le_bytes());
    }
    let archive = Archive::new("app.xapk", &content);
    assert_eq!(
        Opened::open(&archive.path).unwrap_err().code(),
        "invalid_apk"
    );
}
