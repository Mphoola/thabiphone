//! The images on this computer and the ones that can be downloaded.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use reqwest::Client;
use serde::Serialize;
use tokio::sync::oneshot;

use super::catalog::CatalogImage;
use super::{AndroidImage, Description, Origin, download};
use crate::errors::EmulatorError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AvailableImage {
    pub id: String,
    pub name: String,
    pub abi: String,
    pub revision: String,
    pub google_services: bool,
    pub play_store: bool,
    pub download_bytes: u64,
    /// Already on disk from an unfinished download.
    pub received_bytes: u64,
    /// The free space for Android and a first phone.
    pub needed_bytes: u64,
    pub license_url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(
    tag = "stage",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Progress {
    Downloading {
        received_bytes: u64,
        total_bytes: u64,
    },
    Verifying,
    Unpacking,
}

pub struct ImageLibrary {
    folder: PathBuf,
    /// The Android SDK's own images, which are read and never changed.
    sdk_folder: Option<PathBuf>,
    catalog: Vec<CatalogImage>,
    /// Present while something is downloading or being removed. The inner
    /// value cancels a download that is still transferring.
    busy: Mutex<Option<Option<oneshot::Sender<()>>>>,
}

impl ImageLibrary {
    pub fn new(folder: PathBuf, sdk_folder: Option<PathBuf>, catalog: Vec<CatalogImage>) -> Self {
        Self {
            folder,
            sdk_folder,
            catalog,
            busy: Mutex::new(None),
        }
    }

    /// Images in the SDK, plus the `registered` ones ThabiPhone installed. An
    /// image that cannot be read is logged and left out.
    pub fn installed(&self, registered: &[String]) -> Vec<AndroidImage> {
        let own = registered
            .iter()
            .map(|id| (id.clone(), self.folder.join(id), Origin::ThabiPhone));
        let sdk = self
            .sdk_folder
            .iter()
            .flat_map(|root| sdk_images(root))
            .map(|(id, folder)| (id, folder, Origin::AndroidSdk));

        own.chain(sdk)
            .filter_map(
                |(id, folder, origin)| match AndroidImage::read(id, folder, origin) {
                    Ok(image) => Some(image),
                    Err(error) => {
                        tracing::warn!(%error, "an Android image was left out");
                        None
                    }
                },
            )
            .collect()
    }

    pub fn available(&self, installed: &[AndroidImage], phone_bytes: u64) -> Vec<AvailableImage> {
        self.catalog
            .iter()
            .filter(|image| !installed.iter().any(|other| other.id == image.id))
            .map(|image| {
                let received =
                    std::fs::metadata(self.archive(&image.id)).map_or(0, |file| file.len());
                (image, received)
            })
            .map(|(image, received_bytes)| AvailableImage {
                id: image.id.clone(),
                name: image.description.name(),
                abi: image.description.abi.clone(),
                revision: image.description.revision.clone(),
                google_services: image.description.google_services(),
                play_store: image.description.play_store(),
                download_bytes: image.size_bytes,
                received_bytes,
                needed_bytes: image.needed_bytes(received_bytes, phone_bytes),
                license_url: image.license_url.clone(),
            })
            .collect()
    }

    /// Downloads, checks and unpacks one image. The caller registers it.
    pub async fn install(
        &self,
        id: &str,
        progress: impl Fn(Progress),
    ) -> Result<(), EmulatorError> {
        let image = self
            .catalog
            .iter()
            .find(|image| image.id == id)
            .ok_or(EmulatorError::ImageNotFound)?;
        let (cancel, cancelled) = oneshot::channel();
        let _busy = self.reserve(Some(cancel))?;

        let archive = self.archive(id);
        std::fs::create_dir_all(&self.folder).map_err(EmulatorError::io(format!(
            "Creating {}",
            self.folder.display()
        )))?;
        let received = std::fs::metadata(&archive).map_or(0, |file| file.len());
        download::ensure_space(&self.folder, image.needed_bytes(received, 0))?;

        let client: Client = download::client(image.url.starts_with("https:"))?;
        tracing::info!(id, received, "image download started");
        tokio::select! {
            result = download::fetch(&client, image, &archive, |received_bytes| {
                progress(Progress::Downloading {
                    received_bytes,
                    total_bytes: image.size_bytes,
                });
            }) => result,
            _ = cancelled => Err(EmulatorError::DownloadCancelled),
        }
        .inspect_err(|error| {
            // Too much data can never become the right file.
            if matches!(error, EmulatorError::ImageDamaged) {
                discard(&archive);
            }
        })?;

        progress(Progress::Verifying);
        let (path, expected) = (archive.clone(), image.clone());
        in_background(move || download::verify(&path, &expected))
            .await
            .inspect_err(|error| {
                if matches!(error, EmulatorError::ImageDamaged) {
                    discard(&archive);
                }
            })?;

        progress(Progress::Unpacking);
        let (path, expected) = (archive.clone(), image.description.clone());
        let (workspace, target) = (self.folder.join(".unpacking"), self.folder.join(id));
        in_background(move || {
            let result = place(&path, &expected, &workspace, &target);
            remove_folder(&workspace).and(result)
        })
        .await?;
        discard(&archive);
        tracing::info!(id, "image installed");
        Ok(())
    }

    /// Ends the transfer and keeps what has arrived. Checking and unpacking
    /// are short and cannot be cancelled.
    pub fn cancel(&self) {
        if let Some(Some(cancel)) = self.busy().as_mut().map(Option::take) {
            // The receiver is gone once the transfer has ended.
            let _ = cancel.send(());
        }
    }

    /// Deletes what an unfinished download left, to free the space.
    pub fn discard_download(&self, id: &str) -> Result<(), EmulatorError> {
        // The file's name comes from the catalog, never from the caller.
        let image = self
            .catalog
            .iter()
            .find(|image| image.id == id)
            .ok_or(EmulatorError::ImageNotFound)?;
        let _busy = self.reserve(None)?;
        let archive = self.archive(&image.id);
        match std::fs::remove_file(&archive) {
            Err(error) if error.kind() != ErrorKind::NotFound => {
                let context = format!("Deleting {}", archive.display());
                Err(EmulatorError::io(context)(error))
            }
            _ => {
                tracing::info!(id, "unfinished download deleted");
                Ok(())
            }
        }
    }

    /// Deletes an image that ThabiPhone installed. `unregister` runs first, so
    /// an interrupted removal can never leave half an image in use.
    pub fn remove(
        &self,
        image: &AndroidImage,
        unregister: impl FnOnce() -> Result<(), EmulatorError>,
    ) -> Result<(), EmulatorError> {
        if image.origin != Origin::ThabiPhone {
            return Err(EmulatorError::ImageNotOurs);
        }
        let _busy = self.reserve(None)?;
        unregister()?;
        remove_folder(&image.folder)?;
        tracing::info!(id = image.id, "image removed");
        Ok(())
    }

    fn archive(&self, id: &str) -> PathBuf {
        self.folder.join(format!("{id}.zip.part"))
    }

    fn busy(&self) -> MutexGuard<'_, Option<Option<oneshot::Sender<()>>>> {
        self.busy.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn reserve(&self, cancel: Option<oneshot::Sender<()>>) -> Result<Busy<'_>, EmulatorError> {
        let mut busy = self.busy();
        if busy.is_some() {
            return Err(EmulatorError::ImagesBusy);
        }
        *busy = Some(cancel);
        Ok(Busy(self))
    }
}

/// Frees the library again, also when a step fails.
struct Busy<'a>(&'a ImageLibrary);

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        *self.0.busy() = None;
    }
}

/// Finds `<root>/<version>/<tag>/<abi>`, the layout of the SDK.
fn sdk_images(root: &Path) -> Vec<(String, PathBuf)> {
    let mut folders = vec![root.to_path_buf()];
    for _ in 0..3 {
        folders = folders
            .iter()
            .filter_map(|folder| std::fs::read_dir(folder).ok())
            .flatten()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .collect();
    }
    folders.sort();
    folders
        .into_iter()
        .filter(|folder| folder.join("source.properties").is_file())
        .filter_map(|folder| {
            let id = folder.strip_prefix(root).ok()?.to_str()?.replace('\\', "/");
            Some((id, folder))
        })
        .collect()
}

/// Unpacks into `workspace` and moves the finished image to `target` in one
/// step, so `target` never holds half an image.
fn place(
    archive: &Path,
    expected: &Description,
    workspace: &Path,
    target: &Path,
) -> Result<(), EmulatorError> {
    remove_folder(workspace)?;
    std::fs::create_dir_all(workspace).map_err(EmulatorError::io(format!(
        "Creating {}",
        workspace.display()
    )))?;
    let unpacked = download::unpack(archive, workspace)?;

    let found = Description::read(&unpacked)?;
    if found != *expected {
        tracing::error!(?expected, ?found, "the image is not the expected one");
        return Err(EmulatorError::InvalidImage(
            "it describes a different Android image than expected".into(),
        ));
    }
    if let Some(problem) = super::problem(&unpacked, &found.abi) {
        return Err(EmulatorError::InvalidImage(problem));
    }

    // Left behind by an interrupted removal, and not registered.
    remove_folder(target)?;
    std::fs::rename(&unpacked, target)
        .map_err(EmulatorError::io(format!("Creating {}", target.display())))
}

fn remove_folder(folder: &Path) -> Result<(), EmulatorError> {
    match std::fs::remove_dir_all(folder) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(EmulatorError::io(format!(
            "Deleting {}",
            folder.display()
        ))(error)),
        _ => Ok(()),
    }
}

fn discard(archive: &Path) {
    if let Err(error) = std::fs::remove_file(archive) {
        tracing::warn!(%error, path = %archive.display(), "archive not deleted");
    }
}

async fn in_background<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, EmulatorError> + Send + 'static,
) -> Result<T, EmulatorError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| EmulatorError::Download(error.to_string()))?
}
