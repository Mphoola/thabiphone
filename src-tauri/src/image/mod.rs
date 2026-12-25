//! Android system images: which ones exist, whether this computer can use
//! them, and how they are downloaded and removed. Nothing here depends on the
//! virtualization engine.

pub mod catalog;
pub(crate) mod download;
pub mod library;

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::errors::EmulatorError;

/// Each inner list needs at least one of its files.
const REQUIRED_FILES: &[&[&str]] = &[
    &["system.img"],
    &["ramdisk.img"],
    &["kernel-ranchu", "kernel-ranchu-64"],
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    /// Installed by Android Studio. ThabiPhone uses it but never changes it.
    AndroidSdk,
    ThabiPhone,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AndroidImage {
    pub id: String,
    pub name: String,
    pub abi: String,
    pub revision: String,
    pub google_services: bool,
    pub play_store: bool,
    pub origin: Origin,
    pub size_bytes: u64,
    pub minimum_memory_mb: u32,
    /// Why this computer cannot use the image. `None` means it can.
    pub problem: Option<String>,
    /// Such as 34. `None` when the image states no number.
    pub api: Option<u32>,
    #[serde(skip)]
    pub folder: PathBuf,
}

/// What an image says about itself in `source.properties`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Description {
    pub api: String,
    pub abi: String,
    pub tag: String,
    pub revision: String,
}

impl Description {
    pub fn read(folder: &Path) -> Result<Self, EmulatorError> {
        let path = folder.join("source.properties");
        let text = std::fs::read_to_string(&path)
            .map_err(EmulatorError::io(format!("Reading {}", path.display())))?;
        let read = |key: &str| {
            property(&text, key)
                .map(str::to_owned)
                .ok_or_else(|| EmulatorError::InvalidImage(format!("{key} is missing")))
        };
        Ok(Self {
            api: read("AndroidVersion.ApiLevel")?,
            abi: read("SystemImage.Abi")?,
            tag: read("SystemImage.TagId")?,
            revision: read("Pkg.Revision")?,
        })
    }

    /// The API level without its minor number, such as 37 for "37.1".
    fn major_api(&self) -> Option<u32> {
        self.api.split('.').next()?.parse().ok()
    }

    /// The least that each version has been tested with.
    pub fn minimum_memory_mb(&self) -> u32 {
        match self.major_api() {
            Some(api) if api >= 37 => 3072,
            _ => 1536,
        }
    }

    pub fn name(&self) -> String {
        // Android 13 to 17 are API 33 to 37. Later versions keep their API
        // number until their names are known.
        match self.major_api() {
            Some(api @ 33..=37) => format!("Android {}", api - 20),
            _ => format!("Android API {}", self.api),
        }
    }

    pub fn google_services(&self) -> bool {
        self.tag.contains("google") || self.play_store()
    }

    /// Other images with Google services do not have the shop.
    pub fn play_store(&self) -> bool {
        self.tag.contains("playstore")
    }
}

impl AndroidImage {
    pub fn read(id: String, folder: PathBuf, origin: Origin) -> Result<Self, EmulatorError> {
        let description = Description::read(&folder)?;
        Ok(Self {
            id,
            name: description.name(),
            api: description.major_api(),
            google_services: description.google_services(),
            play_store: description.play_store(),
            minimum_memory_mb: description.minimum_memory_mb(),
            problem: problem(&folder, &description.abi),
            size_bytes: size(&folder)
                .map_err(EmulatorError::io(format!("Reading {}", folder.display())))?,
            abi: description.abi,
            revision: description.revision,
            origin,
            folder,
        })
    }
}

/// Android's name for this computer's processor type.
pub fn host_abi() -> &'static str {
    match std::env::consts::ARCH {
        "aarch64" => "arm64-v8a",
        other => other,
    }
}

fn problem(folder: &Path, abi: &str) -> Option<String> {
    if abi != host_abi() {
        return Some(format!(
            "It is made for {abi}, but this computer needs {}.",
            host_abi()
        ));
    }
    REQUIRED_FILES
        .iter()
        .find(|names| !names.iter().any(|name| folder.join(name).is_file()))
        .map(|names| format!("The file {} is missing.", names[0]))
}

fn size(folder: &Path) -> std::io::Result<u64> {
    let mut total = 0;
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let metadata = entry.metadata()?;
        total += if metadata.is_dir() {
            size(&entry.path())?
        } else {
            metadata.len()
        };
    }
    Ok(total)
}

/// Reads one `key=value` line, the format of all Android SDK property files.
pub(crate) fn property<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .filter_map(|line| line.split_once('='))
        .find(|(name, _)| name.trim() == key)
        .map(|(_, value)| value.trim())
}

#[cfg(test)]
pub(crate) mod fixtures {
    use super::*;

    /// The files of a very small image, as (name, content).
    pub fn files(api: &str, tag: &str, abi: &str) -> Vec<(&'static str, String)> {
        vec![
            (
                "source.properties",
                format!(
                    "Pkg.Revision=4\nAndroidVersion.ApiLevel={api}\nSystemImage.Abi={abi}\nSystemImage.TagId={tag}\n"
                ),
            ),
            ("system.img", "system".repeat(100)),
            ("ramdisk.img", "ramdisk".into()),
            ("kernel-ranchu", "kernel".into()),
        ]
    }

    pub fn write(folder: &Path, api: &str, tag: &str, abi: &str) {
        std::fs::create_dir_all(folder).unwrap();
        for (name, content) in files(api, tag, abi) {
            std::fs::write(folder.join(name), content).unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(folder: &Path) -> AndroidImage {
        AndroidImage::read("test".into(), folder.into(), Origin::AndroidSdk).unwrap()
    }

    #[test]
    fn describes_a_usable_image() {
        let folder = tempfile::tempdir().unwrap();
        fixtures::write(folder.path(), "34", "google_apis", host_abi());

        let image = read(folder.path());

        assert_eq!(image.name, "Android 14");
        assert_eq!(image.revision, "4");
        assert_eq!(image.problem, None);
        assert!(image.google_services && !image.play_store);
        assert!(image.size_bytes > 600);
    }

    #[test]
    fn knows_the_play_store_by_the_images_own_tag() {
        for (tag, google_services, play_store) in [
            ("default", false, false),
            ("google_apis", true, false),
            ("google_apis_playstore", true, true),
            ("google_apis_playstore,page_size_16kb", true, true),
        ] {
            let folder = tempfile::tempdir().unwrap();
            fixtures::write(folder.path(), "37.1", tag, host_abi());
            let image = read(folder.path());
            let found = (image.google_services, image.play_store);
            assert_eq!(found, (google_services, play_store), "{tag}");
            assert_eq!(image.minimum_memory_mb, 3072);
        }
    }

    #[test]
    fn explains_why_an_image_cannot_be_used() {
        let folder = tempfile::tempdir().unwrap();
        fixtures::write(folder.path(), "34", "default", "armeabi-v7a");
        assert!(read(folder.path()).problem.unwrap().contains("armeabi-v7a"));

        fixtures::write(folder.path(), "34", "default", host_abi());
        std::fs::remove_file(folder.path().join("system.img")).unwrap();
        assert!(read(folder.path()).problem.unwrap().contains("system.img"));
    }

    #[test]
    fn names_only_the_versions_it_knows() {
        for (api, name) in [
            ("35", "Android 15"),
            ("37.1", "Android 17"),
            ("30", "Android API 30"),
            ("99", "Android API 99"),
        ] {
            let description = Description {
                api: api.into(),
                abi: String::new(),
                tag: "default".into(),
                revision: String::new(),
            };
            assert_eq!(description.name(), name);
            assert!(!description.google_services());
        }
    }
}
