//! Turns Android into a desktop: ThabiPhone's own home app, and apps in windows
//! that Android draws itself.

use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::{Adb, answer, finish};
use crate::apk::is_package_name;
use crate::errors::EmulatorError;

pub(super) const HOME: &str = "com.thabiphone.home";
/// Android reads these two only while it starts.
const WINDOWS_ON: &str = "settings put global enable_freeform_support 1
settings put global force_resizable_activities 1";
const WINDOWS_OFF: &str = "settings delete global enable_freeform_support
settings delete global force_resizable_activities";
/// ThabiPhone's bar shows the time and the network, so Android does not. The
/// first two are hidden by Android itself as long as nobody sets this.
const SIGNS_OFF: &str =
    "settings put secure icon_blacklist rotate,headset,clock,wifi,mobile,airplane,battery";
const SIGNS_ON: &str = "settings delete secure icon_blacklist";
/// The dock has Android's three buttons, so a phone that shows its own takes
/// gestures instead. On a screen this wide, Android's plain home screen also
/// keeps a bar with apps at the lower edge as long as it exists.
const BAR_OFF: &str =
    "cmd overlay list | grep -q '\\[x\\] com.android.internal.systemui.navbar.gestural$' || \
{ settings put global thabiphone_buttons 1; \
cmd overlay enable-exclusive --category com.android.internal.systemui.navbar.gestural; }
pm disable-user --user 0 com.android.launcher3 2>/dev/null || true";
const BAR_ON: &str = "[ \"$(settings get global thabiphone_buttons)\" != 1 ] || \
{ settings delete global thabiphone_buttons; \
cmd overlay enable-exclusive --category com.android.internal.systemui.navbar.threebutton; }
pm enable --user 0 com.android.launcher3 2>/dev/null || true";
/// How often a new desktop is asked to show the lake, every half second.
const LAKE_TRIES: u32 = 60;
/// As long as the first start may take. A slow computer needs two minutes.
const BOOT_LIMIT: Duration = Duration::from_secs(300);
/// Different after every start of Android.
const BOOT_ID: &str = "cat /proc/sys/kernel/random/boot_id";
/// The home app copies the person's own wallpaper for ThabiPhone's start screen.
const PICTURES_ON: &str = "for p in READ_MEDIA_IMAGES READ_EXTERNAL_STORAGE; do \
pm grant com.thabiphone.home android.permission.$p || true; done";

/// An app that the person can open, as the home app reports it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Launchable {
    pub package: String,
    pub activity: String,
    pub name: String,
    /// A PNG as a `data:` address.
    pub icon: String,
    /// Whether it has an icon on the desktop.
    pub desktop: bool,
    /// Its place in the dock, if the person keeps it there.
    pub dock: Option<u32>,
}

/// Where the person can keep an app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    Desktop,
    Dock,
}

impl Adb {
    /// Installs the home app and starts Android again, so that apps open in
    /// windows. Everything in the phone stays.
    pub async fn make_desktop(&self, home: &Path) -> Result<(), EmulatorError> {
        self.install(home, |_| {}).await?;
        self.shell(&format!(
            "{WINDOWS_ON}
{SIGNS_OFF}
{PICTURES_ON}
cmd window set-ignore-orientation-request true
cmd package set-home-activity {HOME}/.Desktop
{BAR_OFF}"
        ))
        .await?;
        self.boot_again().await?;
        self.show_lake().await;
        Ok(())
    }

    /// Android can give its first wallpaper another number after the start,
    /// which looks to the home app as if the person had chosen one.
    async fn show_lake(&self) {
        for _ in 0..LAKE_TRIES {
            match self.update("wallpaper", "choice:s:auto").await {
                Ok(()) => return,
                Err(error) => tracing::debug!(%error, "the home app does not answer yet"),
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        tracing::warn!("the new desktop may not show the lake");
    }

    /// Gives a desktop a newer home app, which works at once.
    pub async fn update_desktop(&self, home: &Path) -> Result<(), EmulatorError> {
        self.install(home, |_| {}).await?;
        // Android ends the old one for this and shows Google's screen instead.
        self.shell(&format!(
            "{SIGNS_OFF}\n{PICTURES_ON}\ninput keyevent KEYCODE_HOME"
        ))
        .await
        .map(drop)
    }

    /// Android's own home screen comes back with the home app gone.
    pub async fn undo_desktop(&self) -> Result<(), EmulatorError> {
        self.shell(&format!(
            "{WINDOWS_OFF}
{SIGNS_ON}
{BAR_ON}
cmd window set-ignore-orientation-request reset
wm size reset
pm uninstall {HOME} || true"
        ))
        .await?;
        self.boot_again().await
    }

    async fn boot_again(&self) -> Result<(), EmulatorError> {
        let before = self.shell(BOOT_ID).await?;
        // The connection breaks with Android, which looks like a failure. What
        // counts is that another Android comes.
        if let Err(error) = self.shell("sync; svc power reboot").await {
            tracing::debug!(%error, "Android ended while it was asked to");
        }
        let booted = async {
            loop {
                tokio::time::sleep(Duration::from_millis(500)).await;
                // Every question fails until Android is back.
                let state = self
                    .shell(&format!("{BOOT_ID}; getprop sys.boot_completed"))
                    .await
                    .unwrap_or_default();
                if let Some((id, "1")) = state.trim().split_once('\n')
                    && id.trim() != before.trim()
                {
                    break;
                }
            }
        };
        tokio::time::timeout(BOOT_LIMIT, booted)
            .await
            .map_err(|_| EmulatorError::Adb("Android did not start again in time".into()))
    }

    /// Makes the desktop so high, and apps that fill it too. `whole` is all that
    /// Android's screen has.
    pub async fn set_height(
        &self,
        width: u32,
        height: u32,
        whole: u32,
    ) -> Result<(), EmulatorError> {
        let size = if height == whole {
            "reset".to_owned()
        } else {
            format!("{width}x{height}")
        };
        let filling: Vec<_> = (self.windows().await?.into_iter())
            .filter(|window| window.framed && window.maximized)
            .collect();
        let mut commands = vec![format!("wm size {size}")];
        // Android changes only those without a title bar by itself.
        for window in filling {
            let (task, top) = (window.task, window.bounds[1]);
            commands.push(format!("am task resize {task} 0 {top} {width} {height}"));
        }
        self.shell(&commands.join("\n")).await.map(drop)
    }

    /// A PNG of the desktop.
    pub async fn screenshot(&self) -> Result<Vec<u8>, EmulatorError> {
        let output = finish(self.command().args(["exec-out", "screencap -p"])).await?;
        if output.status.success() {
            return Ok(output.stdout);
        }
        answer(output).map(|_| Vec::new())
    }

    /// Whether Android has lost the home app. It then says nothing at all, which
    /// differs from a problem.
    pub async fn has_lost_home(&self) -> Result<bool, EmulatorError> {
        let said = self.shell(&format!("pm path {HOME} 2>&1; true")).await?;
        Ok(said.trim().is_empty())
    }

    /// Android otherwise writes a new app to its disk some time later, and
    /// loses it if the engine ends before.
    pub async fn write_disk(&self) -> Result<(), EmulatorError> {
        self.shell("sync").await.map(drop)
    }

    pub async fn launchables(&self) -> Result<Vec<Launchable>, EmulatorError> {
        let question = format!("content read --uri content://{HOME}/apps");
        let output = finish(self.command().args(["exec-out", &question])).await?;
        let text = answer(output)?;
        serde_json::from_str(&text).map_err(|error| {
            let said: String = text.chars().take(200).collect();
            tracing::warn!(%error, said, "the home app's list is not readable");
            EmulatorError::Adb("The desktop does not answer yet".into())
        })
    }

    /// The home app remembers this in the phone.
    pub async fn keep(&self, package: &str, place: Place, kept: bool) -> Result<(), EmulatorError> {
        if !is_package_name(package) {
            return Err(EmulatorError::AppNotFound);
        }
        let place = match place {
            Place::Desktop => "desktop",
            Place::Dock => "dock",
        };
        self.update(&format!("{place}/{package}"), &format!("kept:b:{kept}"))
            .await
    }

    /// Puts the apps that are in the dock already into this order.
    pub async fn arrange_dock(&self, packages: &[String]) -> Result<(), EmulatorError> {
        if packages.is_empty() || !packages.iter().all(|name| is_package_name(name)) {
            return Err(EmulatorError::AppNotFound);
        }
        self.update("dock", &format!("order:s:{}", packages.join(",")))
            .await
    }

    /// Changes something that the home app remembers.
    pub(super) async fn update(&self, address: &str, value: &str) -> Result<(), EmulatorError> {
        let said = self
            .shell(&format!(
                "content update --uri content://{HOME}/{address} --bind {value} 2>&1"
            ))
            .await?;
        match said.lines().find(|line| line.contains("rror")) {
            Some(problem) => Err(EmulatorError::Adb(problem.trim().to_owned())),
            None => Ok(()),
        }
    }

    /// Whether Android has a connection, as its home app sees it.
    pub async fn is_online(&self) -> Result<bool, EmulatorError> {
        let question = format!("content read --uri content://{HOME}/network");
        let output = finish(self.command().args(["exec-out", &question])).await?;
        Ok(answer(output)?.trim() == "online")
    }

    /// Opens Android's own panel for the Wi-Fi.
    pub async fn show_network(&self) -> Result<(), EmulatorError> {
        self.shell("am start -a android.settings.panel.action.INTERNET_CONNECTIVITY")
            .await
            .map(drop)
    }

    pub async fn show_notifications(&self) -> Result<(), EmulatorError> {
        self.shell("cmd statusbar expand-notifications")
            .await
            .map(drop)
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use super::*;

    #[cfg(unix)]
    #[tokio::test]
    async fn an_app_is_kept_in_one_place() {
        let folder = tempfile::tempdir().unwrap();
        let adb = super::super::script::adb(
            folder.path(),
            r#"case "$4" in
*/dock/org.app*kept:b:true*) ;;
*/dock\ *order:s:org.b,org.a*) ;;
*) echo "Error while accessing provider";;
esac"#,
        );
        assert!(adb.keep("org.app", Place::Dock, true).await.is_ok());
        assert!(adb.keep("org.app", Place::Desktop, true).await.is_err());
        assert!(adb.keep("a; reboot", Place::Dock, true).await.is_err());

        let order = |names: [&str; 2]| names.map(str::to_owned);
        assert!(adb.arrange_dock(&order(["org.b", "org.a"])).await.is_ok());
        assert!(adb.arrange_dock(&order(["org.b", "a; id"])).await.is_err());
        assert!(adb.arrange_dock(&[]).await.is_err());
    }
}
