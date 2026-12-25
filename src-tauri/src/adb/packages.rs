//! Installs, lists, opens and removes apps with Android's package manager.

use std::path::Path;

use super::sessions::accepted;
use super::transfer::quoted;
use super::{Adb, answer, finish};
use crate::apk::{self, AppInfo, is_package_name};
use crate::errors::EmulatorError;
use crate::icon::{Files, Step};
use serde::Serialize;

/// How far an installation is. Only the copying can be measured.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "step", rename_all = "camelCase")]
pub enum Progress {
    Copying { done: u64, total: u64 },
    Installing,
}

/// An installed app as the package manager lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    /// The app's main file in Android. Every installation gets a new one.
    pub path: String,
}

impl Adb {
    /// The apps that were installed later, without those of Android itself.
    pub async fn packages(&self) -> Result<Vec<Package>, EmulatorError> {
        let list = self.shell("pm list packages -3 -f").await?;
        Ok(list.lines().filter_map(package).collect())
    }

    /// Reads name, version and icon from the installed file, as Android's launcher
    /// does. The package manager has no command for them.
    pub async fn app_info(&self, package: &Package) -> Result<AppInfo, EmulatorError> {
        let manifest = self.part(&package.path, apk::MANIFEST).await?;
        let resources = match self.part(&package.path, apk::RESOURCES).await {
            Ok(resources) => resources,
            Err(error) => {
                tracing::warn!(%error, package = package.name, "app has no readable resources");
                Vec::new()
            }
        };
        let table = apk::table(&resources);
        let mut app = AppInfo::parse(&manifest, table.as_ref())?;
        if let Some(table) = &table {
            let mut files = Files::default();
            app.icon = loop {
                match files.icon(&manifest, table) {
                    Step::Done(icon) => break icon,
                    Step::Read(name) => {
                        let content = self.part(&package.path, &name).await;
                        let content = content.unwrap_or_else(|error| {
                            tracing::debug!(%error, name, "part of the icon not readable");
                            Vec::new()
                        });
                        files.add(name, content);
                    }
                }
            };
        }
        Ok(app)
    }

    async fn part(&self, path: &str, name: &str) -> Result<Vec<u8>, EmulatorError> {
        let command = format!("unzip -p {} {}", quoted(path), quoted(name));
        let output = finish(self.command().args(["exec-out", &command])).await?;
        if output.status.success() && !output.stdout.is_empty() {
            return Ok(output.stdout);
        }
        answer(output)?;
        Err(EmulatorError::Adb(format!("{name} is missing in {path}")))
    }

    /// Installs an APK, also over an older version of the same app, whose data
    /// stays. Test builds of developers are accepted too.
    pub async fn install(
        &self,
        file: &Path,
        on_progress: impl Fn(Progress),
    ) -> Result<(), EmulatorError> {
        let total = std::fs::metadata(file)
            .map_err(EmulatorError::io(format!("Reading {}", file.display())))?
            .len();
        let done = std::sync::atomic::AtomicU64::new(0);
        let output = self
            .send(
                &format!("cmd package install -r -t -S {total}"),
                file,
                |bytes| {
                    let before = done.fetch_add(bytes, std::sync::atomic::Ordering::Relaxed);
                    let done = before + bytes;
                    on_progress(Progress::Copying { done, total });
                    if done == total {
                        on_progress(Progress::Installing);
                    }
                },
            )
            .await?;
        accepted(&output).map(|_| ())
    }

    /// Opens the app as a tap on its icon would.
    pub async fn open(&self, package: &str) -> Result<(), EmulatorError> {
        let package = checked(package)?;
        let found = self
            .shell(&format!(
                "cmd package resolve-activity --brief -c android.intent.category.LAUNCHER {package}"
            ))
            .await?;
        let activity = found
            .lines()
            .map(str::trim)
            .find(|line| line.starts_with(&format!("{package}/")))
            .ok_or(EmulatorError::AppCannotOpen)?;
        let started = self
            .shell(&format!("am start -n {} 2>&1", quoted(activity)))
            .await?;
        match started.lines().find(|line| line.starts_with("Error")) {
            Some(problem) => Err(EmulatorError::Adb(problem.to_owned())),
            None => Ok(()),
        }
    }

    /// Removes the app and its data.
    pub async fn uninstall(&self, package: &str) -> Result<(), EmulatorError> {
        let package = checked(package)?;
        // The command fails with a readable text, so its exit code is left out.
        let text = self
            .shell(&format!("pm uninstall {package} 2>&1 || true"))
            .await?;
        if text.lines().any(|line| line.trim() == "Success") {
            return Ok(());
        }
        Err(EmulatorError::AppNotRemoved(text))
    }
}

/// Reads `package:/data/app/~~x==/org.app-y==/base.apk=org.app`. The path can
/// hold the sign that ends it.
fn package(line: &str) -> Option<Package> {
    let (path, name) = line.trim().strip_prefix("package:")?.rsplit_once('=')?;
    is_package_name(name).then(|| Package {
        name: name.into(),
        path: path.into(),
    })
}

fn checked(package: &str) -> Result<&str, EmulatorError> {
    if is_package_name(package) {
        Ok(package)
    } else {
        Err(EmulatorError::AppNotFound)
    }
}

/// Finds Android's reason in `Failure [INSTALL_FAILED_X: details]`.
pub(super) fn refusal(text: &str) -> Option<EmulatorError> {
    let start = text.find("INSTALL_")?;
    let code: String = text[start..]
        .chars()
        .take_while(|letter| {
            letter.is_ascii_uppercase() || letter.is_ascii_digit() || *letter == '_'
        })
        .collect();
    let reason = match code.as_str() {
        "INSTALL_FAILED_NO_MATCHING_ABIS" => {
            "It was made for another type of processor than this Android device has."
        }
        "INSTALL_FAILED_OLDER_SDK" => "It needs a newer Android version than this device has.",
        "INSTALL_FAILED_DEPRECATED_SDK_VERSION" => {
            "It was made for an Android version that is too old for this device."
        }
        "INSTALL_FAILED_VERSION_DOWNGRADE" => {
            "A newer version is installed already. Uninstall it first, which also deletes its data."
        }
        "INSTALL_FAILED_UPDATE_INCOMPATIBLE" => {
            "The installed app with the same name comes from another publisher. Uninstall it first, which also deletes its data."
        }
        "INSTALL_FAILED_INSUFFICIENT_STORAGE" => "Android has not enough free storage.",
        "INSTALL_FAILED_MISSING_SPLIT" => {
            "It is only one part of an app. Get the complete APK, often called \"universal\"."
        }
        "INSTALL_FAILED_VERIFICATION_FAILURE" => "Android's safety check rejected it.",
        "INSTALL_FAILED_INVALID_APK" | "INSTALL_PARSE_FAILED_NOT_APK" => "The file is damaged.",
        "INSTALL_PARSE_FAILED_NO_CERTIFICATES" => {
            "It has no valid signature, so Android cannot trust it. The file may be damaged."
        }
        _ => "Android rejected it.",
    };
    tracing::warn!(output = text.trim(), "app not installed");
    Some(EmulatorError::AppNotInstalled {
        reason: reason.into(),
        code,
    })
}

#[cfg(all(test, unix))]
mod tests {
    use super::super::{script, transfer::PIECE};
    use super::*;

    const LIST: &str = "package:/data/app/~~Zk1==/org.fossify.math-Qw==/base.apk=org.fossify.math
package:/data/app/~~b==/com.example.two-c==/base.apk=com.example.two";

    #[tokio::test]
    async fn lists_packages_whose_path_has_the_separator() {
        let folder = tempfile::tempdir().unwrap();
        let adb = script::adb(folder.path(), &format!("cat <<'END'\n{LIST}\nEND"));

        let packages = adb.packages().await.unwrap();

        assert_eq!(packages.len(), 2);
        assert_eq!(packages[0].name, "org.fossify.math");
        assert_eq!(
            packages[0].path,
            "/data/app/~~Zk1==/org.fossify.math-Qw==/base.apk"
        );
    }

    #[tokio::test]
    async fn sends_the_whole_file_and_counts_it() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("My app.apk");
        std::fs::write(&file, vec![7; PIECE + 10]).unwrap();
        let received = folder.path().join("received");
        let adb = script::adb(
            folder.path(),
            &format!(
                "echo \"$@\" > \"$0.args\"; cat > '{}'; echo Success",
                received.display()
            ),
        );
        let steps = std::sync::Mutex::new(vec![]);

        adb.install(&file, |step| steps.lock().unwrap().push(step))
            .await
            .unwrap();

        assert_eq!(std::fs::read(received).unwrap(), vec![7; PIECE + 10]);
        let total = (PIECE + 10) as u64;
        assert_eq!(
            steps.into_inner().unwrap(),
            [
                Progress::Copying {
                    done: PIECE as u64,
                    total
                },
                Progress::Copying { done: total, total },
                Progress::Installing,
            ]
        );
        let arguments = std::fs::read_to_string(folder.path().join("adb.args")).unwrap();
        assert!(arguments.contains(&format!("-S {total}")), "{arguments}");
    }

    #[tokio::test]
    async fn a_refused_app_gets_a_reason() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("app.apk");
        // More than a pipe holds, so the refusal comes while copying.
        std::fs::write(&file, vec![7; 4 * PIECE]).unwrap();
        let adb = script::adb(
            folder.path(),
            "echo 'Failure [INSTALL_FAILED_VERSION_DOWNGRADE: Downgrade detected]'; exit 1",
        );

        let error = adb.install(&file, |_| {}).await.unwrap_err();

        assert_eq!(error.code(), "app_not_installed");
        let text = error.to_string();
        assert!(text.contains("A newer version is installed"), "{text}");
        assert!(text.contains("INSTALL_FAILED_VERSION_DOWNGRADE"), "{text}");
    }

    #[tokio::test]
    async fn a_lost_device_is_not_blamed_on_the_app() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("app.apk");
        std::fs::write(&file, "x").unwrap();
        let adb = script::adb(folder.path(), "echo 'error: device offline' >&2; exit 1");

        let error = adb.install(&file, |_| {}).await.unwrap_err();

        assert_eq!(error.code(), "adb");
        assert!(error.to_string().contains("device offline"), "{error}");
    }

    #[tokio::test]
    async fn opens_the_screen_that_android_names() {
        let folder = tempfile::tempdir().unwrap();
        let adb = script::adb(
            folder.path(),
            r#"echo "$4" >> "$0.log"
case "$4" in *resolve*) printf 'priority=0\norg.app/.Main$Alias\n';; esac"#,
        );

        adb.open("org.app").await.unwrap();

        let log = std::fs::read_to_string(folder.path().join("adb.log")).unwrap();
        assert!(log.contains("am start -n 'org.app/.Main$Alias'"), "{log}");

        let adb = script::adb(folder.path(), "echo 'No activity found'");
        assert_eq!(
            adb.open("org.app").await.unwrap_err().code(),
            "app_cannot_open"
        );
    }

    #[tokio::test]
    async fn a_name_that_is_a_command_never_reaches_android() {
        let folder = tempfile::tempdir().unwrap();
        let adb = script::adb(folder.path(), "touch \"$0.called\"; echo Success");

        for name in ["org.app; reboot", "$(reboot).a", "app", ""] {
            assert_eq!(
                adb.uninstall(name).await.unwrap_err().code(),
                "app_not_found"
            );
            assert_eq!(adb.open(name).await.unwrap_err().code(), "app_not_found");
        }
        assert!(!folder.path().join("adb.called").exists());
    }
}
