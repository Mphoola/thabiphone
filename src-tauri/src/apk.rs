//! Reads what an APK says about itself, without installing it.

use std::collections::BTreeSet;
use std::io::Read;
use std::path::Path;

use apk_info_axml::{ARSC, AXML};
use serde::Serialize;

use crate::errors::EmulatorError;
use crate::icon::{Files, Step};

pub const MANIFEST: &str = "AndroidManifest.xml";
pub const RESOURCES: &str = "resources.arsc";
/// Larger than in any ordinary app. A damaged file must not fill the memory.
const LARGEST_PART: u64 = 128 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub package: String,
    /// The name people see, or the package name when the app gives none.
    pub name: String,
    pub version: Option<String>,
    pub version_code: u64,
    /// The oldest Android version it runs on, as an API level.
    pub minimum_api: Option<u32>,
    pub target_api: Option<u32>,
    /// A picture as a data URL, if the app has one that can be shown.
    pub icon: Option<String>,
}

/// An APK file on this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApkFile {
    #[serde(flatten)]
    pub app: AppInfo,
    pub file_name: String,
    pub bytes: u64,
    /// The processors it has native code for. Empty means any processor.
    pub abis: Vec<String>,
}

/// Marks an APK that is one part of an app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Split {
    pub name: String,
}

/// One APK file, which can be a part of an app.
#[derive(Debug)]
pub struct Apk {
    pub file: ApkFile,
    pub split: Option<Split>,
}

impl Apk {
    pub fn read(path: &Path) -> Result<Self, EmulatorError> {
        let file = std::fs::File::open(path)
            .map_err(EmulatorError::io(format!("Opening {}", path.display())))?;
        let bytes = file
            .metadata()
            .map_err(EmulatorError::io(format!("Reading {}", path.display())))?
            .len();
        let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file))
            .map_err(|_| invalid("this is not an APK file, or it is damaged"))?;

        // Names that are not text are none of those looked for here.
        let names: Vec<String> = archive
            .file_names()
            .filter_map(|name| name.ok().map(|name| name.into_owned()))
            .collect();
        if !names.iter().any(|name| name == MANIFEST) {
            return Err(invalid("this is not an APK file"));
        }
        let mut part = |name: &str| -> Result<Vec<u8>, EmulatorError> {
            let mut content = Vec::new();
            archive
                .by_name(name)
                .map_err(|error| invalid(&error.to_string()))?
                .take(LARGEST_PART + 1)
                .read_to_end(&mut content)
                .map_err(|error| invalid(&error.to_string()))?;
            if content.len() as u64 > LARGEST_PART {
                return Err(invalid("a part of it is too large"));
            }
            Ok(content)
        };
        let manifest = part(MANIFEST)?;
        let split = Split::parse(&manifest)?;
        // An app without any resources is allowed.
        let resources = match part(RESOURCES) {
            Ok(content) => content,
            Err(error) => {
                tracing::debug!(%error, "no resources in the APK");
                Vec::new()
            }
        };
        let abis: BTreeSet<&str> = names
            .iter()
            .filter_map(|name| name.strip_prefix("lib/")?.split_once('/'))
            .map(|(abi, _)| abi)
            .collect();

        let table = table(&resources);
        let mut app = AppInfo::parse(&manifest, table.as_ref())?;
        if let Some(table) = &table {
            let mut files = Files::default();
            app.icon = loop {
                match files.icon(&manifest, table) {
                    Step::Done(icon) => break icon,
                    Step::Read(name) => {
                        let content = part(&name).unwrap_or_else(|error| {
                            tracing::debug!(%error, name, "part of the icon not readable");
                            Vec::new()
                        });
                        files.add(name, content);
                    }
                }
            };
        }

        let file = ApkFile {
            app,
            file_name: path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            bytes,
            abis: abis.into_iter().map(str::to_owned).collect(),
        };
        Ok(Self { file, split })
    }
}

impl Split {
    fn parse(mut manifest: &[u8]) -> Result<Option<Self>, EmulatorError> {
        let manifest =
            AXML::new(&mut manifest, None).map_err(|error| invalid(&error.to_string()))?;
        Ok(manifest
            .get_attribute_value("manifest", "split", None)
            .filter(|name| !name.is_empty())
            .map(|name| Self { name }))
    }
}

/// Reads the app's names, colours and files. `None` when it has none.
pub fn table(mut resources: &[u8]) -> Option<ARSC> {
    if resources.is_empty() {
        return None;
    }
    ARSC::new(&mut resources)
        .inspect_err(|error| tracing::warn!(%error, "app resources not readable"))
        .ok()
}

impl AppInfo {
    /// Without `resources`, names that are kept there are missing. The icon is
    /// not here, because it takes more files.
    pub fn parse(manifest: &[u8], resources: Option<&ARSC>) -> Result<Self, EmulatorError> {
        let mut bytes = manifest;
        let manifest =
            AXML::new(&mut bytes, resources).map_err(|error| invalid(&error.to_string()))?;
        let value = |tag: &str, name: &str| {
            manifest
                .get_attribute_value(tag, name, resources)
                // A reference that could not be resolved helps nobody.
                .filter(|value| !value.is_empty() && !value.starts_with('@'))
        };
        let number = |tag: &str, name: &str| value(tag, name)?.parse::<u32>().ok();

        let package = value("manifest", "package")
            .filter(|package| is_package_name(package))
            .ok_or_else(|| invalid("it does not say which app it is"))?;
        let major = number("manifest", "versionCodeMajor").unwrap_or(0);
        let minor = number("manifest", "versionCode").unwrap_or(0);
        Ok(Self {
            name: value("application", "label").unwrap_or_else(|| package.clone()),
            version: value("manifest", "versionName"),
            version_code: (u64::from(major) << 32) | u64::from(minor),
            minimum_api: number("uses-sdk", "minSdkVersion"),
            target_api: number("uses-sdk", "targetSdkVersion"),
            icon: None,
            package,
        })
    }

    /// For an installed app whose file cannot be read.
    pub fn unknown(package: &str) -> Self {
        Self {
            package: package.into(),
            name: package.into(),
            version: None,
            version_code: 0,
            minimum_api: None,
            target_api: None,
            icon: None,
        }
    }
}

/// Android's own rule. Such a name is also safe inside a shell command.
pub fn is_package_name(name: &str) -> bool {
    let part = |part: &str| {
        part.starts_with(|first: char| first.is_ascii_alphabetic())
            && part
                .chars()
                .all(|letter| letter.is_ascii_alphanumeric() || letter == '_')
    };
    name.contains('.') && name.split('.').all(part)
}

fn invalid(reason: &str) -> EmulatorError {
    EmulatorError::InvalidApk(reason.into())
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn only_real_package_names_are_accepted() {
        for name in ["org.fossify.math", "com.example.App_2"] {
            assert!(is_package_name(name), "{name}");
        }
        for name in [
            "",
            "app",
            "a..b",
            "a.2b",
            "a.b;reboot",
            "a.b c",
            "a.$(id)",
            "a.b/",
        ] {
            assert!(!is_package_name(name), "{name}");
        }
    }

    #[test]
    fn an_apk_tells_its_name_and_versions() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/tiny.apk");

        let file = Apk::read(Path::new(path)).unwrap().file;

        assert_eq!(
            file,
            ApkFile {
                app: AppInfo {
                    package: "android.appsecurity.cts.tinyapp".into(),
                    name: "Tiny App for CTS".into(),
                    version: Some("1.0".into()),
                    version_code: 10,
                    minimum_api: Some(23),
                    target_api: Some(23),
                    icon: None,
                },
                file_name: "tiny.apk".into(),
                bytes: 2643,
                abis: vec![],
            }
        );
    }

    #[test]
    fn other_files_are_refused_with_a_reason() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("file.apk");
        let refused = |reason: &str| {
            let error = Apk::read(&path).unwrap_err();
            assert_eq!(error.code(), "invalid_apk");
            assert!(error.to_string().contains(reason), "{error}");
        };

        std::fs::write(&path, "text").unwrap();
        refused("not an APK file, or it is damaged");

        for (entry, reason) in [
            ("notes.txt", "this is not an APK file"),
            (MANIFEST, "cannot be installed"),
        ] {
            let mut archive = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            archive
                .start_file(entry, zip::write::SimpleFileOptions::default())
                .unwrap();
            archive.write_all(b"content").unwrap();
            archive.finish().unwrap();
            refused(reason);
        }
    }
}
