//! Copies files of this computer into the phone's Download folder.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;

use super::AppState;
use super::applications::locked;
use crate::device::DeviceId;
use crate::errors::EmulatorError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DroppedFile {
    pub name: String,
    pub bytes: u64,
    /// The interface has no use for it, and cannot name another file.
    #[serde(skip)]
    path: PathBuf,
}

/// How far the copying is, over all files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Progress {
    /// The file that is being copied.
    pub name: String,
    pub done: u64,
    pub total: u64,
}

/// One bad file does not stop the others.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct Copied {
    /// The names in the Download folder.
    pub copied: Vec<String>,
    pub failed: Vec<Failed>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Failed {
    pub name: String,
    pub reason: String,
}

impl AppState {
    /// Remembers the files for [`Self::send_dropped`].
    pub fn drop_files(
        &self,
        window: &str,
        paths: Vec<PathBuf>,
    ) -> Result<Vec<DroppedFile>, EmulatorError> {
        let files = paths
            .into_iter()
            .map(|path| {
                let about = std::fs::metadata(&path)
                    .map_err(EmulatorError::io(format!("Reading {}", path.display())))?;
                if !about.is_file() {
                    return Err(EmulatorError::FolderDropped);
                }
                Ok(DroppedFile {
                    name: path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    bytes: about.len(),
                    path,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        locked(&self.applications.dropped).insert(window.to_owned(), files.clone());
        Ok(files)
    }

    pub async fn send_dropped(
        &self,
        window: &str,
        id: &DeviceId,
        on_progress: impl Fn(Progress),
    ) -> Result<Copied, EmulatorError> {
        let _copying = self.applications.begin()?;
        let adb = self.engine()?.adb(id).await?;
        let files = locked(&self.applications.dropped)
            .remove(window)
            .ok_or(EmulatorError::NoFilesDropped)?;
        let total = files.iter().map(|file| file.bytes).sum();
        let mut result = Copied::default();
        let mut before = 0;
        for file in files {
            let done = AtomicU64::new(before);
            let tell = |bytes| {
                on_progress(Progress {
                    name: file.name.clone(),
                    done: done.fetch_add(bytes, Ordering::Relaxed) + bytes,
                    total,
                });
            };
            tell(0);
            match adb.send_to_downloads(&file.path, tell).await {
                Ok(name) => result.copied.push(name),
                Err(error) => {
                    tracing::warn!(%error, "file not copied to the phone");
                    result.failed.push(Failed {
                        name: file.name.clone(),
                        reason: error.to_string(),
                    });
                }
            }
            before += file.bytes;
        }
        Ok(result)
    }
}
