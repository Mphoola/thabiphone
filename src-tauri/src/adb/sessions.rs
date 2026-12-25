//! Installs apps that consist of several APKs. Android takes them in one
//! session, so either the whole app is installed or nothing.

use std::process::Output;

use super::packages::{Progress, refusal};
use super::{Adb, transfer::quoted};
use crate::bundle::Part;
use crate::bundle::choice::{Phone, modern};
use crate::errors::EmulatorError;

const FACTS: &str = "echo abis=$(getprop ro.product.cpu.abilist)
echo api=$(getprop ro.build.version.sdk)
echo density=$(wm density | tail -n 1)
echo languages=$(settings get system system_locales),$(getprop persist.sys.locale),$(getprop ro.product.locale)";

impl Adb {
    /// What decides which parts of an app fit.
    pub async fn phone(&self) -> Result<Phone, EmulatorError> {
        let text = self.shell(FACTS).await?;
        phone(&text)
            .ok_or_else(|| EmulatorError::Adb("Android's description is not readable".into()))
    }

    /// Like [`Self::install`], for all parts together.
    pub async fn install_parts(
        &self,
        parts: &[&Part],
        on_progress: impl Fn(Progress),
    ) -> Result<(), EmulatorError> {
        let total: u64 = parts.iter().map(|part| part.bytes).sum();
        let made = self
            .package(&format!("install-create -r -t -S {total}"))
            .await?;
        let session: u32 = made
            .split_once('[')
            .and_then(|(_, rest)| rest.split_once(']')?.0.parse().ok())
            .ok_or_else(|| EmulatorError::Adb(made.clone()))?;

        let result = self.fill(session, parts, total, &on_progress).await;
        if result.is_err() {
            // Otherwise Android keeps the copied parts for days. A session
            // that has ended already is no problem.
            if let Err(error) = self.package(&format!("install-abandon {session}")).await {
                tracing::debug!(%error, session, "installation session not abandoned");
            }
        }
        result
    }

    async fn fill(
        &self,
        session: u32,
        parts: &[&Part],
        total: u64,
        on_progress: &impl Fn(Progress),
    ) -> Result<(), EmulatorError> {
        let done = std::sync::atomic::AtomicU64::new(0);
        for (number, part) in parts.iter().enumerate() {
            let command = format!(
                "cmd package install-write -S {} {session} {} -",
                part.bytes,
                quoted(&format!("{number}.apk")),
            );
            let output = self
                .send(&command, &part.path, |bytes| {
                    let before = done.fetch_add(bytes, std::sync::atomic::Ordering::Relaxed);
                    on_progress(Progress::Copying {
                        done: before + bytes,
                        total,
                    });
                })
                .await?;
            accepted(&output)?;
        }
        on_progress(Progress::Installing);
        self.package(&format!("install-commit {session}")).await?;
        Ok(())
    }

    /// Without a time limit, because Android prepares large apps for minutes.
    async fn package(&self, command: &str) -> Result<String, EmulatorError> {
        let output = self
            .command()
            .args(["shell", &format!("cmd package {command}")])
            .output()
            .await
            .map_err(EmulatorError::io("Starting adb"))?;
        accepted(&output)
    }
}

/// The package manager can fail without an exit code that says so.
pub(super) fn accepted(output: &Output) -> Result<String, EmulatorError> {
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    if output.status.success() && text.lines().any(|line| line.trim().starts_with("Success")) {
        return Ok(text);
    }
    let all = format!("{text}\n{}", String::from_utf8_lossy(&output.stderr));
    Err(refusal(&all).unwrap_or_else(|| EmulatorError::Adb(all.trim().to_owned())))
}

fn phone(text: &str) -> Option<Phone> {
    let value = |name: &str| {
        text.lines()
            .find_map(|line| line.trim().strip_prefix(name)?.strip_prefix('='))
    };
    let mut languages: Vec<String> = Vec::new();
    for locale in value("languages")?.split(',') {
        let language = locale.split(['-', '_']).next().unwrap_or_default().trim();
        let language = modern(language).to_owned();
        if matches!(language.len(), 2 | 3) && !languages.contains(&language) {
            languages.push(language);
        }
    }
    Some(Phone {
        abis: value("abis")?
            .split(',')
            .filter(|abi| !abi.is_empty())
            .map(str::to_owned)
            .collect(),
        api: value("api")?.parse().ok()?,
        // `Physical density: 320`, or `Override density: 240` below it.
        density: value("density")?.rsplit(' ').next()?.parse().ok()?,
        languages,
    })
}

#[cfg(all(test, unix))]
mod tests {
    use std::path::Path;

    use super::super::script;
    use super::*;

    fn parts(folder: &Path) -> Vec<Part> {
        ["base", "more"]
            .map(|name| {
                let path = folder.join(name);
                std::fs::write(&path, name).unwrap();
                Part {
                    path,
                    bytes: 4,
                    split: None,
                    abis: vec![],
                    since: None,
                }
            })
            .into()
    }

    #[test]
    fn reads_what_android_says_about_itself() {
        let text = "abis=arm64-v8a,armeabi-v7a\napi=34\ndensity=Physical density: 320\nlanguages=iw-IL,en-US,null,en-GB,";
        assert_eq!(
            phone(text),
            Some(Phone {
                abis: vec!["arm64-v8a".into(), "armeabi-v7a".into()],
                api: 34,
                density: 320,
                languages: vec!["he".into(), "en".into()],
            })
        );
        assert_eq!(phone("abis=\napi=\ndensity=\nlanguages="), None);
    }

    #[tokio::test]
    async fn all_parts_go_into_one_session() {
        let folder = tempfile::tempdir().unwrap();
        let adb = script::adb(
            folder.path(),
            r#"for last; do :; done
echo "$last" >> "$0.log"
case "$last" in
*create*) echo 'Success: created install session [77]';;
*write*) cat >> "$0.log"; echo >> "$0.log"; echo 'Success: streamed 4 bytes';;
*) echo Success;;
esac"#,
        );
        let parts = parts(folder.path());
        let steps = std::sync::Mutex::new(vec![]);

        adb.install_parts(&parts.iter().collect::<Vec<_>>(), |step| {
            steps.lock().unwrap().push(step);
        })
        .await
        .unwrap();

        let log = std::fs::read_to_string(folder.path().join("adb.log")).unwrap();
        assert_eq!(
            log.lines().collect::<Vec<_>>(),
            [
                "cmd package install-create -r -t -S 8",
                "cmd package install-write -S 4 77 '0.apk' -",
                "base",
                "cmd package install-write -S 4 77 '1.apk' -",
                "more",
                "cmd package install-commit 77",
            ]
        );
        assert_eq!(
            steps.into_inner().unwrap(),
            [
                Progress::Copying { done: 4, total: 8 },
                Progress::Copying { done: 8, total: 8 },
                Progress::Installing,
            ]
        );
    }

    #[tokio::test]
    async fn a_refused_app_leaves_no_session_behind() {
        let folder = tempfile::tempdir().unwrap();
        let adb = script::adb(
            folder.path(),
            r#"for last; do :; done
echo "$last" >> "$0.log"
case "$last" in
*create*) echo 'Success: created install session [77]';;
*write*) cat > /dev/null; echo Success;;
*commit*) echo 'Failure [INSTALL_FAILED_INVALID_APK: signatures are inconsistent]'; exit 1;;
esac"#,
        );
        let parts = parts(folder.path());

        let error = adb
            .install_parts(&parts.iter().collect::<Vec<_>>(), |_| {})
            .await
            .unwrap_err();

        assert_eq!(error.code(), "app_not_installed");
        let log = std::fs::read_to_string(folder.path().join("adb.log")).unwrap();
        assert!(log.ends_with("install-abandon 77\n"), "{log}");
    }
}
