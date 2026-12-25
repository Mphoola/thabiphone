//! The licence texts that came with the engine and adb.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::errors::EmulatorError;

/// The engine's folder, or `None` when it is missing.
#[derive(Debug)]
pub struct Licences(pub Option<PathBuf>);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Licence {
    pub name: String,
    pub text: String,
}

impl Licences {
    pub fn read(&self) -> Result<Vec<Licence>, EmulatorError> {
        let root = self.0.as_ref().ok_or(EmulatorError::EngineNotFound)?;
        let emulator = root.join("emulator");
        let mut licences = vec![
            read("Android Emulator".into(), &emulator.join("LICENSE"))?,
            read(
                "Parts of the Android Emulator, with QEMU".into(),
                &emulator.join("NOTICE.txt"),
            )?,
        ];
        let folder = root.join("platform-tools/licences");
        let mut files = fs::read_dir(&folder)
            .and_then(|entries| {
                entries
                    .map(|entry| entry.map(|entry| entry.path()))
                    .collect::<Result<Vec<_>, _>>()
            })
            .map_err(EmulatorError::io(format!("Reading {}", folder.display())))?;
        files.sort();
        for file in files {
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            licences.push(read(format!("adb: {name}"), &file)?);
        }
        Ok(licences)
    }
}

fn read(name: String, path: &Path) -> Result<Licence, EmulatorError> {
    let bytes = fs::read(path).map_err(EmulatorError::io(format!("Reading {}", path.display())))?;
    // Some notices name people in an old encoding.
    let text = String::from_utf8_lossy(&bytes).into_owned();
    Ok(Licence { name, text })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_text_and_names_a_missing_engine() {
        let root = tempfile::tempdir().unwrap();
        let adb = root.path().join("platform-tools/licences");
        fs::create_dir_all(root.path().join("emulator")).unwrap();
        fs::create_dir_all(&adb).unwrap();
        fs::write(root.path().join("emulator/LICENSE"), "Apache").unwrap();
        fs::write(root.path().join("emulator/NOTICE.txt"), b"GPL \xe9").unwrap();
        fs::write(adb.join("zstd-LICENSE"), "BSD").unwrap();
        fs::write(adb.join("brotli-LICENSE"), "MIT").unwrap();

        let licences = Licences(Some(root.path().into())).read().unwrap();
        let names: Vec<_> = licences.iter().map(|licence| &*licence.name).collect();
        assert_eq!(names[2..], ["adb: brotli-LICENSE", "adb: zstd-LICENSE"]);
        assert!(licences[1].text.starts_with("GPL"));

        assert!(matches!(
            Licences(None).read(),
            Err(EmulatorError::EngineNotFound)
        ));
    }
}
