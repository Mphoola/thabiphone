//! Decides which engine runs Android, and where its adb and images are.
//!
//! The engine and adb are always ThabiPhone's own. Only a debug build can use
//! another emulator, with `THABIPHONE_SDK`. The images of the installed Android
//! SDK are read where they are, because Google does not allow copying them.

use std::path::{Path, PathBuf};

use super::sdk::{ADB, Sdk};

/// The folder that `npm run engine` prepares, also inside a packed ThabiPhone.
const ENGINE: &str = "engine";
const IMAGES: &str = "system-images";

/// Built by `npm run home`.
const HOME_APP: &str = "home.apk";
const PHOTOS: &str = "photos";

#[derive(Debug, Default)]
pub struct Places {
    /// The files that are packed with ThabiPhone.
    pub resources: Option<PathBuf>,
    /// Where Android Studio puts its SDK. It may not exist.
    pub installed_sdk: Option<PathBuf>,
    /// `None` in a release build.
    pub development: Option<Development>,
}

#[derive(Debug, Default)]
pub struct Development {
    pub project: PathBuf,
    /// `THABIPHONE_SDK`
    pub chosen_sdk: Option<PathBuf>,
    /// `THABIPHONE_ADB`
    pub chosen_adb: Option<PathBuf>,
}

impl Places {
    pub fn new(resources: Option<PathBuf>) -> Self {
        Self {
            resources,
            installed_sdk: crate::platform::default_android_sdk(),
            development: development(),
        }
    }

    /// The engine, or `None` when it is missing. Another one never takes its
    /// place without being asked for.
    pub fn engine(&self) -> Option<Sdk> {
        let development = self.development.as_ref();
        if let Some(root) = development.and_then(|places| places.chosen_sdk.as_ref()) {
            let sdk = Sdk::at(root.clone(), self.adb(root), false);
            if sdk.is_none() {
                tracing::error!(root = %root.display(), "THABIPHONE_SDK holds no emulator");
            }
            return sdk;
        }
        let packed = self.resources.iter().map(|folder| folder.join(ENGINE));
        let prepared = development
            .iter()
            .map(|places| places.project.join(ENGINE))
            .collect::<Vec<_>>();
        let sdk = packed
            .chain(prepared)
            .find_map(|root| Sdk::at(root.clone(), self.adb(&root), true));
        if sdk.is_none() {
            tracing::error!("ThabiPhone's engine is missing; npm run engine prepares it");
        }
        sdk
    }

    /// The folder of ThabiPhone's own engine, where its licences are.
    pub fn packed(&self) -> Option<PathBuf> {
        let prepared = self.development.iter().map(|places| &places.project);
        self.resources
            .iter()
            .chain(prepared)
            .map(|folder| folder.join(ENGINE))
            .find(|folder| folder.is_dir())
    }

    /// Images that ThabiPhone did not install itself.
    pub fn images(&self) -> Option<PathBuf> {
        let development = self.development.as_ref();
        let chosen = development.and_then(|places| places.chosen_sdk.as_ref());
        Some(chosen.or(self.installed_sdk.as_ref())?.join(IMAGES))
    }

    /// The app that shows the desktop inside Android, if it is there.
    pub fn home_app(&self) -> Option<PathBuf> {
        self.packed_with(HOME_APP)
    }

    /// The photos that can become a wallpaper.
    pub fn photos(&self) -> Option<PathBuf> {
        self.packed_with(PHOTOS)
    }

    fn packed_with(&self, name: &str) -> Option<PathBuf> {
        let project = self.development.as_ref().map(|places| &places.project);
        let mut folders = self.resources.iter().chain(project);
        folders
            .find(|folder| folder.join(name).exists())
            .map(|folder| folder.join(name))
    }

    /// The only place that chooses adb: the one next to the engine, or in
    /// development the one that was asked for. A missing one stays missing.
    fn adb(&self, engine: &Path) -> PathBuf {
        let development = self.development.as_ref();
        development
            .and_then(|places| places.chosen_adb.clone())
            .unwrap_or_else(|| engine.join(ADB))
    }
}

#[cfg(debug_assertions)]
fn development() -> Option<Development> {
    let variable = |name| std::env::var_os(name).map(PathBuf::from);
    Some(Development {
        project: env!("CARGO_MANIFEST_DIR").into(),
        chosen_sdk: variable("THABIPHONE_SDK"),
        chosen_adb: variable("THABIPHONE_ADB"),
    })
}

#[cfg(not(debug_assertions))]
fn development() -> Option<Development> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Puts an empty emulator into the folder.
    fn emulator(root: &Path) -> PathBuf {
        let folder = root.join("emulator");
        std::fs::create_dir_all(&folder).unwrap();
        let name = format!("emulator{}", std::env::consts::EXE_SUFFIX);
        std::fs::write(folder.join(name), "").unwrap();
        root.to_path_buf()
    }

    fn root(places: &Places) -> Option<PathBuf> {
        places.engine().map(|sdk| sdk.root().to_path_buf())
    }

    #[test]
    fn the_packed_engine_comes_first_and_another_one_only_when_asked_for() {
        let folder = tempfile::tempdir().unwrap();
        let google = emulator(&folder.path().join("google"));
        let mut places = Places {
            resources: Some(folder.path().join("packed")),
            installed_sdk: Some(google.clone()),
            development: Some(Development {
                project: folder.path().join("project"),
                ..Default::default()
            }),
        };
        // The installed SDK is there, and is still not used.
        assert_eq!(root(&places), None);

        let prepared = emulator(&folder.path().join("project/engine"));
        assert_eq!(root(&places), Some(prepared));
        let packed = emulator(&folder.path().join("packed/engine"));
        assert_eq!(root(&places), Some(packed));
        assert!(places.engine().unwrap().is_own());

        places.development.as_mut().unwrap().chosen_sdk = Some(google.clone());
        assert_eq!(root(&places), Some(google));
        assert!(!places.engine().unwrap().is_own());
        places.development.as_mut().unwrap().chosen_sdk = Some("/no such folder".into());
        assert_eq!(root(&places), None);
    }

    #[test]
    fn a_release_uses_only_the_images_of_the_installed_sdk() {
        let folder = tempfile::tempdir().unwrap();
        let google = emulator(&folder.path().join("google"));
        let mut release = Places {
            resources: Some(folder.path().into()),
            installed_sdk: Some(google.clone()),
            development: None,
        };
        assert_eq!(release.images(), Some(google.join(IMAGES)));
        // Its emulator is there, and is still not used.
        assert_eq!(root(&release), None);

        let engine = emulator(&folder.path().join("engine"));
        assert_eq!(root(&release), Some(engine.clone()));
        assert_eq!(release.engine().unwrap().adb(), engine.join(ADB));
        release.installed_sdk = None;
        assert_eq!(release.images(), None);
    }

    #[test]
    fn the_adb_of_an_installed_sdk_is_never_borrowed() {
        let folder = tempfile::tempdir().unwrap();
        let engine = emulator(&folder.path().join("engine"));
        let google = folder.path().join("sdk");
        std::fs::create_dir_all(google.join("platform-tools")).unwrap();
        std::fs::write(google.join(ADB), "").unwrap();
        let mut places = Places {
            resources: None,
            installed_sdk: Some(google),
            development: Some(Development {
                project: folder.path().into(),
                ..Default::default()
            }),
        };
        let adb = |places: &Places| places.engine().unwrap().adb();
        assert_eq!(adb(&places), engine.join(ADB));

        places.development.as_mut().unwrap().chosen_adb = Some("/my/adb".into());
        assert_eq!(adb(&places), Path::new("/my/adb"));
    }
}
