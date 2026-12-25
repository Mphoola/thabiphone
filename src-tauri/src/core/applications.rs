//! The apps in a running device.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;

use super::{AppState, files::DroppedFile};
use crate::adb::network::{Internet, Port};
use crate::adb::packages::Progress;
use crate::apk::{ApkFile, AppInfo};
use crate::bundle::{Opened, choice};
use crate::device::DeviceId;
use crate::errors::EmulatorError;
use crate::image::host_abi;
use crate::storage::history::{Action, Event};

#[derive(Default)]
pub struct Applications {
    /// What was read from installed apps, by their file in Android. A new
    /// version gets a new file, so an entry never becomes wrong.
    known: Mutex<HashMap<String, AppInfo>>,
    /// The file the person chose in each window. The interface cannot name
    /// another one.
    chosen: Mutex<HashMap<String, (PathBuf, ApkFile)>>,
    /// Files for the Download folder, dropped on each window.
    pub(super) dropped: Mutex<HashMap<String, Vec<DroppedFile>>>,
    installing: tokio::sync::Mutex<()>,
}

impl Applications {
    pub(super) fn is_installing(&self) -> bool {
        self.installing.try_lock().is_err()
    }

    /// One transfer at a time. It lasts as long as the returned value.
    pub(super) fn begin(&self) -> Result<tokio::sync::MutexGuard<'_, ()>, EmulatorError> {
        self.installing
            .try_lock()
            .map_err(|_| EmulatorError::InstallBusy)
    }
}

/// How this computer reaches a running device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    pub adb: String,
    pub adb_version: String,
    pub serial: String,
    pub internet: Internet,
    pub ports: Vec<Port>,
}

impl AppState {
    pub async fn applications(&self, id: &DeviceId) -> Result<Vec<AppInfo>, EmulatorError> {
        let adb = self.engine()?.adb(id).await?;
        let packages = adb.packages().await?;
        let mut apps = Vec::with_capacity(packages.len());
        let mut known = HashMap::with_capacity(packages.len());
        for package in packages {
            let before = locked(&self.applications.known).get(&package.path).cloned();
            let info = match before {
                Some(info) => info,
                // One unreadable app must not hide the others.
                None => adb.app_info(&package).await.unwrap_or_else(|error| {
                    tracing::warn!(%error, package = package.name, "app not readable");
                    AppInfo::unknown(&package.name)
                }),
            };
            known.insert(package.path, info.clone());
            apps.push(info);
        }
        *locked(&self.applications.known) = known;
        apps.sort_by_key(|app| (app.name.to_lowercase(), app.package.clone()));
        Ok(apps)
    }

    /// Reads the file and remembers it for [`Self::install_chosen`].
    pub async fn choose_apk(&self, window: &str, path: PathBuf) -> Result<ApkFile, EmulatorError> {
        let from = path.clone();
        let file = apart(move || Opened::describe(&from)).await?;
        let abi = host_abi().to_owned();
        if !file.abis.is_empty() && !file.abis.contains(&abi) {
            return Err(choice::other_processor(&file.abis, &[abi]));
        }
        locked(&self.applications.chosen).insert(window.to_owned(), (path, file.clone()));
        Ok(file)
    }

    /// Returns the app that Android has now.
    pub async fn install_chosen(
        &self,
        window: &str,
        id: &DeviceId,
        on_progress: impl Fn(Progress),
    ) -> Result<AppInfo, EmulatorError> {
        let _installing = self.applications.begin()?;
        let (path, chosen) = locked(&self.applications.chosen)
            .get(window)
            .cloned()
            .ok_or(EmulatorError::NoApkChosen)?;
        let adb = self.engine()?.adb(id).await?;
        // What was unpacked is deleted at the end of this function.
        let opened = apart(move || Opened::open(&path)).await?;
        // The file can have been replaced since it was shown.
        if opened.file != chosen {
            return Err(EmulatorError::InvalidApk(
                "it has changed since you chose it. Choose it again".into(),
            ));
        }
        match opened.parts.as_slice() {
            [only] if only.since.is_none() => adb.install(&only.path, &on_progress).await?,
            parts => {
                let phone = adb.phone().await?;
                let fitting = choice::fitting(parts, &phone)?;
                tracing::info!(
                    ?phone,
                    parts = ?fitting.iter().map(|part| &part.split).collect::<Vec<_>>(),
                    "parts of the app chosen"
                );
                adb.install_parts(&fitting, &on_progress).await?;
            }
        }
        let app = &opened.file.app;
        tracing::info!(
            package = app.package,
            version = app.version_code,
            "app installed"
        );
        self.record(id, Action::Installed, app);
        // Android refuses these files for an app it does not have.
        let total = opened.data.iter().map(|data| data.bytes).sum();
        let done = AtomicU64::new(0);
        for data in &opened.data {
            adb.send_app_data(&app.package, &data.name, &data.path, |bytes| {
                let done = done.fetch_add(bytes, Ordering::Relaxed) + bytes;
                on_progress(Progress::Copying { done, total });
            })
            .await
            .map_err(|error| EmulatorError::AppDataNotCopied(error.to_string()))?;
        }
        Ok(opened.file.app)
    }

    pub async fn open_application(
        &self,
        id: &DeviceId,
        package: &str,
    ) -> Result<(), EmulatorError> {
        self.engine()?.adb(id).await?.open(package).await
    }

    pub async fn uninstall_application(
        &self,
        id: &DeviceId,
        package: &str,
    ) -> Result<Vec<AppInfo>, EmulatorError> {
        self.engine()?.adb(id).await?.uninstall(package).await?;
        tracing::info!(package, "app removed");
        let app = locked(&self.applications.known)
            .values()
            .find(|app| app.package == package)
            .cloned();
        let app = app.unwrap_or_else(|| AppInfo::unknown(package));
        self.record(id, Action::Removed, &app);
        self.applications(id).await
    }

    pub fn history(&self, id: &DeviceId) -> Result<Vec<Event>, EmulatorError> {
        self.database()?.history(id)
    }

    /// The app is on the device or gone from it, so a history that cannot be
    /// saved must not look like a failed installation.
    fn record(&self, id: &DeviceId, action: Action, app: &AppInfo) {
        let saved = self
            .database()
            .and_then(|database| database.add_event(id, action, app));
        if let Err(error) = saved {
            tracing::error!(%error, "history not saved");
        }
    }

    pub async fn connection(&self, id: &DeviceId) -> Result<Connection, EmulatorError> {
        let adb = self.engine()?.adb(id).await?;
        Ok(Connection {
            adb: adb.program().display().to_string(),
            adb_version: adb.version().await?,
            serial: adb.serial().to_owned(),
            internet: adb.internet().await?,
            ports: adb.ports().await?,
        })
    }

    pub async fn add_port(&self, id: &DeviceId, port: Port) -> Result<Vec<Port>, EmulatorError> {
        let adb = self.engine()?.adb(id).await?;
        adb.add_port(port).await?;
        adb.ports().await
    }

    pub async fn remove_port(&self, id: &DeviceId, port: Port) -> Result<Vec<Port>, EmulatorError> {
        let adb = self.engine()?.adb(id).await?;
        adb.remove_port(port).await?;
        adb.ports().await
    }
}

/// Large files take seconds, which must not hold up anything else.
async fn apart<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, EmulatorError> + Send + 'static,
) -> Result<T, EmulatorError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| EmulatorError::InvalidApk(error.to_string()))?
}

pub(super) fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
