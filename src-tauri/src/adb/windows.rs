//! The windows that Android's apps have on a desktop.
//!
//! Android draws them and their title bars. Its own button for the whole
//! screen has two faults that are made good here: an app that stays upright
//! gets black strips there, and without a title bar there is no way back.

use std::time::Duration;

use serde::Serialize;

use super::Adb;
use super::desktop::HOME;
use crate::apk::is_package_name;
use crate::errors::EmulatorError;

/// Android's numbers for a window that can be moved, and for the whole screen.
const IN_WINDOW: u32 = 5;
const WHOLE_SCREEN: u32 = 1;
/// The middle of the buttons in Android's title bar, from its right edge, and
/// the middle of the bar, all in Android's units.
const MAXIMIZE: i32 = 64;
const MINIMIZE: i32 = 108;
const BAR: i32 = 21;
const TRIES: u32 = 10;
const PAUSE: Duration = Duration::from_millis(100);

/// How many pages each app has open, which windows there are, and who answers Back
/// in them. Android notes the last one whenever it changes. Together they take a
/// few hundredths of a second.
const BACK: &str = "dumpsys activity activities | grep -F '* Task{'
dumpsys window windows | grep -F 'Window #'
logcat -d -b system -v raw -s CoreBackPreview:D";
/// The answer of Android itself, which leaves the app.
const NOBODY: &str = "mPriority=-1,";

/// Left, top, right and bottom in Android's pixels.
pub type Bounds = [i32; 4];

/// An open app. The first one of a list lies on top.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Window {
    pub task: u32,
    pub package: String,
    pub visible: bool,
    pub bounds: Bounds,
    /// Fills the screen, apart from Android's signs at the upper edge.
    pub maximized: bool,
    /// Has Android's title bar.
    pub framed: bool,
    /// Whether Back would leave the app, if Android knows.
    pub leaves: Option<bool>,
}

/// What the person does with an open window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Resize {
        bounds: Bounds,
    },
    Maximize,
    /// Back to a window of this size.
    Restore {
        bounds: Bounds,
    },
    Minimize,
}

/// The windows, and the width and height of Android's screen.
#[derive(Debug, Default, PartialEq, Eq)]
struct Desk {
    windows: Vec<Window>,
    screen: [i32; 2],
}

impl Adb {
    /// Closes all windows of an app, as their X does.
    pub async fn close_app(&self, package: &str) -> Result<(), EmulatorError> {
        for window in self.windows().await? {
            if window.package == package {
                self.forget(window.task).await?;
            }
        }
        Ok(())
    }

    /// Closes every open app, also one that lies behind the others.
    pub async fn close_all(&self) -> Result<(), EmulatorError> {
        let commands: Vec<_> = (self.windows().await?.iter())
            .map(|window| format!("am stack remove {}", window.task))
            .collect();
        if commands.is_empty() {
            return Ok(());
        }
        self.shell(&commands.join("; ")).await.map(drop)
    }

    pub async fn windows(&self) -> Result<Vec<Window>, EmulatorError> {
        Ok(self.desk().await?.windows)
    }

    /// The windows, and what Back would do in them.
    pub async fn windows_and_back(&self) -> Result<Vec<Window>, EmulatorError> {
        let (windows, state) = tokio::join!(self.windows(), self.shell(BACK));
        let mut windows = windows?;
        // Nobody has to wait for windows because of this.
        let state = state.unwrap_or_default();
        for window in &mut windows {
            window.leaves = leaves(&state, window);
        }
        Ok(windows)
    }

    async fn desk(&self) -> Result<Desk, EmulatorError> {
        Ok(desk(&self.shell("am stack list").await?))
    }

    /// Opens an app in a window of its own.
    pub async fn open_in(
        &self,
        package: &str,
        activity: &str,
        bounds: Bounds,
    ) -> Result<(), EmulatorError> {
        self.start(package, activity, IN_WINDOW).await?;
        let found = self
            .wait_for(|desk| {
                (desk.windows.iter())
                    .find(|window| window.package == package)
                    .map(|window| window.task)
            })
            .await?;
        match found {
            Some(task) => self.resize(task, bounds).await,
            None => Ok(()),
        }
    }

    /// Brings a window to the front that fills the screen, and leaves it so.
    pub async fn show_whole(
        &self,
        window: &Window,
        package: &str,
        activity: &str,
    ) -> Result<(), EmulatorError> {
        let mode = if window.framed {
            IN_WINDOW
        } else {
            WHOLE_SCREEN
        };
        self.start(package, activity, mode).await?;
        if window.framed {
            self.resize(window.task, window.bounds).await?;
        }
        Ok(())
    }

    /// `activity` is the one that opens the app, if it has one.
    pub async fn change_window(
        &self,
        task: u32,
        activity: Option<&str>,
        change: Change,
    ) -> Result<(), EmulatorError> {
        let desk = self.desk().await?;
        let Some(window) = desk.windows.iter().find(|window| window.task == task) else {
            return Err(EmulatorError::AppNotFound);
        };
        match change {
            Change::Resize { bounds } => self.resize(task, bounds).await,
            Change::Maximize => self.maximize(window, activity, desk.screen).await,
            Change::Restore { bounds } => {
                if !window.framed {
                    let activity = activity.ok_or(EmulatorError::AppNotFound)?;
                    self.start(&window.package, activity, IN_WINDOW).await?;
                    // Android draws the app in a corner of the screen, without
                    // its title bar, until its window gets another size.
                    let [left, top, right, bottom] = bounds;
                    self.resize(task, [left, top, right, bottom - 2]).await?;
                }
                self.resize(task, bounds).await
            }
            Change::Minimize if window.framed => self.press(window, MINIMIZE).await,
            // Without a title bar, only the home screen takes its place.
            Change::Minimize => self.shell("input keyevent KEYCODE_HOME").await.map(drop),
        }
    }

    /// Android's own way, which lets a film hide everything else. An app that
    /// would get black strips there becomes a window as large as the screen.
    async fn maximize(
        &self,
        window: &Window,
        activity: Option<&str>,
        screen: [i32; 2],
    ) -> Result<(), EmulatorError> {
        let task = window.task;
        if window.framed {
            if self.fits(task).await? {
                self.press(window, MAXIMIZE).await?;
                let whole = self
                    .wait_for(|desk| {
                        (desk.windows.iter())
                            .any(|window| window.task == task && !window.framed)
                            .then_some(())
                    })
                    .await?;
                if whole.is_none() || self.fits(task).await? {
                    return Ok(());
                }
            } else {
                // Its window can lie behind another one.
                self.press(window, (window.bounds[2] - window.bounds[0]) / 2)
                    .await?;
            }
        } else if self.fits(task).await? {
            return Ok(());
        }
        if !self
            .windows()
            .await?
            .iter()
            .any(|window| window.task == task && window.framed)
        {
            let Some(activity) = activity else {
                return Ok(());
            };
            self.start(&window.package, activity, IN_WINDOW).await?;
        }
        let [width, height] = screen;
        self.resize(task, [0, 0, width, height]).await?;
        // Android keeps the title bar below its own signs and moves the window
        // down for that, so the window must be that much lower.
        let top = (self.windows().await?.iter())
            .find(|window| window.task == task)
            .map_or(0, |window| window.bounds[1]);
        self.resize(task, [0, top, width, height]).await
    }

    /// Whether Android shows an app on the whole screen without strips.
    /// Opens an app that has no window yet. The home app does it, because only
    /// it can tell Android the size before the app starts. Without `bounds`, it
    /// finds a place that suits the app.
    pub async fn open_new(
        &self,
        package: &str,
        activity: &str,
        bounds: Option<Bounds>,
    ) -> Result<(), EmulatorError> {
        let name = component(package, activity)?;
        let edges = bounds.map_or(String::new(), |bounds| {
            format!(
                " --bind bounds:s:{}",
                bounds.map(|edge| edge.to_string()).join(",")
            )
        });
        self.update("open", &format!("app:s:'{name}'{edges}")).await
    }

    /// Whether the app of this window only knows the shape of a phone.
    pub async fn stays_upright(&self, task: u32) -> Result<bool, EmulatorError> {
        Ok(!self.fits(task).await?)
    }

    /// Whether the person may be in the middle of something in an app: a text
    /// field waits for keys, or sound plays.
    pub async fn is_busy(&self) -> Result<bool, EmulatorError> {
        Ok(is_writing(&self.shell("dumpsys input_method").await?) || self.is_playing().await?)
    }

    /// Lets Android build an app again in its window, for one that keeps the size
    /// it had when it started. Android does the same when it needs memory, so an
    /// app comes back where it was. `false` if it had to go on, for example
    /// because it works in the background.
    pub async fn refresh_window(&self, task: u32, activity: &str) -> Result<bool, EmulatorError> {
        let windows = self.windows().await?;
        let window = (windows.iter().find(|window| window.task == task))
            .ok_or(EmulatorError::AppNotFound)?;
        let package = &window.package;
        component(package, activity)?;
        if !window.framed {
            return Ok(false);
        }
        self.press(window, MINIMIZE).await?;
        // Android ends no app that can still be seen, so this needs some tries.
        let ended = self
            .shell(&format!(
                "for try in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do
sleep 0.1
am kill {package}
pidof {package} > /dev/null || {{ echo ended; break; }}
done"
            ))
            .await;
        // Whatever happened, the window comes back.
        self.start(package, activity, IN_WINDOW).await?;
        self.resize(task, window.bounds).await?;
        Ok(ended?.contains("ended"))
    }

    /// Starts an app again in the window that it has, for one that keeps the
    /// size it had when it started.
    pub async fn fit_window(&self, task: u32, activity: &str) -> Result<(), EmulatorError> {
        let windows = self.windows().await?;
        let window = (windows.iter().find(|window| window.task == task))
            .ok_or(EmulatorError::AppNotFound)?;
        component(&window.package, activity)?;
        // Without its window, the app could live on with the old size.
        self.shell(&format!("am force-stop {}", window.package))
            .await?;
        self.forget(task).await?;
        // Android would turn a wide window for such an app, over the edge of the
        // screen. The place of a phone fits better.
        let [left, top, right, bottom] = window.bounds;
        let bounds = (right - left < bottom - top).then_some(window.bounds);
        self.open_new(&window.package, activity, bounds).await
    }

    /// Undoes a Back that has put an app away.
    pub async fn bring_back(
        &self,
        package: &str,
        activity: &str,
        framed: bool,
    ) -> Result<(), EmulatorError> {
        let mode = if framed { IN_WINDOW } else { WHOLE_SCREEN };
        self.start(package, activity, mode).await
    }

    async fn fits(&self, task: u32) -> Result<bool, EmulatorError> {
        Ok(!is_narrow(
            &self.shell("dumpsys activity activities").await?,
            task,
        ))
    }

    /// Presses in the title bar, so many units from its right edge. Android
    /// has no command for its buttons.
    async fn press(&self, window: &Window, from_right: i32) -> Result<(), EmulatorError> {
        let [_, top, right, _] = window.bounds;
        self.shell(&format!(
            "d=$(wm density | tail -n 1 | tr -dc 0-9)
input tap $(({right} - {from_right} * d / 160)) $(({top} + {BAR} * d / 160))"
        ))
        .await
        .map(drop)
    }

    async fn start(&self, package: &str, activity: &str, mode: u32) -> Result<(), EmulatorError> {
        let name = component(package, activity)?;
        let started = self
            .shell(&format!(
                "am start --windowingMode {mode} -a android.intent.action.MAIN \
                 -c android.intent.category.LAUNCHER -n '{name}' 2>&1"
            ))
            .await?;
        match started.lines().find(|line| line.starts_with("Error")) {
            Some(problem) => Err(EmulatorError::Adb(problem.to_owned())),
            None => Ok(()),
        }
    }

    /// Android answers before a window has changed. Gives up after a second.
    async fn wait_for<T>(
        &self,
        find: impl Fn(&Desk) -> Option<T>,
    ) -> Result<Option<T>, EmulatorError> {
        for _ in 0..TRIES {
            if let Some(found) = find(&self.desk().await?) {
                return Ok(Some(found));
            }
            tokio::time::sleep(PAUSE).await;
        }
        Ok(None)
    }

    async fn resize(&self, task: u32, bounds: Bounds) -> Result<(), EmulatorError> {
        let [left, top, right, bottom] = bounds;
        self.shell(&format!(
            "am task resize {task} {left} {top} {right} {bottom}"
        ))
        .await
        .map(drop)
    }
}

fn component(package: &str, activity: &str) -> Result<String, EmulatorError> {
    let plain = |letter: char| letter.is_ascii_alphanumeric() || matches!(letter, '.' | '_' | '$');
    if is_package_name(package) && !activity.is_empty() && activity.chars().all(plain) {
        Ok(format!("{package}/{activity}"))
    } else {
        Err(EmulatorError::AppNotFound)
    }
}

/// Reads `taskId=28: org.app/org.app.Main bounds=[0,0][16,9] userId=0
/// visible=true` and the mode in the line before. The home screen, which is as
/// large as the screen, and empty tasks are no windows.
fn desk(text: &str) -> Desk {
    let mut found = Desk::default();
    let mut framed = false;
    for line in text.lines() {
        if let Some((_, mode)) = line.split_once("mWindowingMode=") {
            framed = mode.starts_with("freeform");
        }
        let Some((task, name, bounds, rest)) = task(line) else {
            continue;
        };
        let Some((package, activity)) = name.split_once('/') else {
            continue;
        };
        if package == HOME || package == "com.google.android.apps.nexuslauncher" {
            found.screen = [bounds[2], bounds[3]];
        // Android shows this one for a moment before the home screen.
        } else if !activity.ends_with(".FallbackHome") {
            found.windows.push(Window {
                task,
                package: package.to_owned(),
                visible: rest.contains("visible=true"),
                bounds,
                maximized: !framed,
                framed,
                leaves: None,
            });
        }
    }
    let [width, height] = found.screen;
    for window in &mut found.windows {
        let [left, top, right, bottom] = window.bounds;
        window.maximized |=
            width > 0 && left <= 0 && top < height / 16 && right >= width && bottom >= height;
    }
    found
}

fn task(line: &str) -> Option<(u32, &str, Bounds, &str)> {
    let (task, rest) = line.trim().strip_prefix("taskId=")?.split_once(": ")?;
    let (name, rest) = rest.split_once(' ')?;
    let edges = rest.split_once("bounds=[")?.1.split_once("] ")?.0;
    let mut edges = edges
        .split(['[', ']', ','])
        .filter_map(|edge| edge.parse().ok());
    let bounds = [edges.next()?, edges.next()?, edges.next()?, edges.next()?];
    Some((task.parse().ok()?, name, bounds, rest))
}

/// Whether Back would leave the app of this window. An app that was made for an
/// older Android answers every Back itself, so nothing is known about it.
fn leaves(state: &str, window: &Window) -> Option<bool> {
    let task = format!(" #{} ", window.task);
    let pages = (state.lines())
        .find(|line| line.contains("* Task{") && line.contains(&task))?
        .rsplit_once(" sz=")?
        .1;
    if pages.trim_end_matches('}').parse::<u32>().ok()? > 1 {
        return Some(false);
    }
    let app = format!(" {}/", window.package);
    let mut nobody = None;
    for line in state.lines().filter(|line| line.contains("Window #")) {
        let Some((_, name)) = line.split_once("Window{") else {
            continue;
        };
        if !name.contains(&app) || name.contains("Splash Screen") {
            continue;
        }
        let start = format!(
            "Window{{{}: Setting back callback",
            name.trim_end().trim_end_matches(':')
        );
        let last = state.lines().rfind(|line| line.starts_with(&start))?;
        if !last.contains(NOBODY) {
            return None;
        }
        nobody = Some(true);
    }
    nobody
}

/// Whether a text field has the keyboard now, shown or not.
fn is_writing(input_method: &str) -> bool {
    let mut lines = (input_method.lines().map(str::trim))
        .skip_while(|line| !line.starts_with("mInputEditorInfo:"))
        .skip(1);
    // Zero is everything that is no text.
    lines
        .find_map(|line| line.strip_prefix("inputType=0x"))
        .is_some_and(|kind| !kind.starts_with("0 "))
}

/// Whether the front of an app stays upright, or has strips already.
fn is_narrow(activities: &str, task: u32) -> bool {
    let start = format!(" #{task} ");
    let mut lines = activities
        .lines()
        .skip_while(|line| !(line.trim_start().starts_with("* Task{") && line.contains(&start)))
        .skip(1)
        .take_while(|line| !line.trim_start().starts_with("* Task{"));
    let mut value = |name: &str| {
        lines
            .find_map(|line| line.trim_start().strip_prefix(name))
            .map(str::trim_end)
    };
    let upright = value("requestedOrientation=").is_some_and(|wish| wish.contains("PORTRAIT"));
    upright || value("areBoundsLetterboxed=").is_some_and(|strips| strips.starts_with("true"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const STACKS: &str = "RootTask id=28 bounds=[724,77][1197,991] displayId=0 userId=0
  configuration={1.0 310mcc260mnc winConfig={ mBounds=Rect(0, 0 - 1, 1) mWindowingMode=freeform mDisplayWindowingMode=fullscreen}}
  taskId=28: com.android.settings/com.android.settings.homepage.SettingsHomepageActivity bounds=[724,77][1197,991] userId=0 visible=true topActivity=ComponentInfo{x}
RootTask id=9 bounds=[0,0][1920,1080] displayId=0 userId=0
  configuration={1.0 310mcc260mnc winConfig={ mBounds=Rect(0, 0 - 1, 1) mWindowingMode=fullscreen mDisplayWindowingMode=fullscreen}}
  taskId=9: org.app/.Main bounds=[0,0][1920,1080] userId=0 visible=false
RootTask id=1 bounds=[0,0][1920,1080] displayId=0 userId=0
  taskId=24: com.thabiphone.home/com.thabiphone.home.Desktop bounds=[0,0][1920,1080] userId=0 visible=true
  taskId=5: com.android.settings/com.android.settings.FallbackHome bounds=[0,0][1920,1080] userId=0 visible=false
  taskId=3: unknown bounds=[0,0][1920,1080] userId=0 visible=false
RootTask id=12 bounds=[0,30][1920,1080] displayId=0 userId=0
  configuration={1.0 winConfig={ mWindowingMode=freeform mDisplayWindowingMode=fullscreen}}
  taskId=12: org.upright/.Main bounds=[0,30][1920,1080] userId=0 visible=false";

    #[test]
    fn open_apps_are_read_from_androids_list() {
        let Desk { windows, screen } = desk(STACKS);
        assert_eq!(screen, [1920, 1080]);
        assert_eq!(windows.len(), 3);
        assert_eq!(windows[0].task, 28);
        assert_eq!(windows[0].package, "com.android.settings");
        assert_eq!(windows[0].bounds, [724, 77, 1197, 991]);
        assert!(windows[0].visible && windows[0].framed && !windows[0].maximized);
        assert!(!windows[1].visible && !windows[1].framed && windows[1].maximized);
        assert!(windows[2].framed && windows[2].maximized);
    }

    #[test]
    fn android_knows_whether_back_leaves_an_app() {
        let windows = desk(STACKS).windows;
        let settings = &windows[0];
        let state = |pages: u32, priority: &str| {
            format!(
                "  * Task{{f4 #28 type=standard A=1000:com.android.settings.root U=0 visible=true sz={pages}}}
  Window #0 Window{{4f u0 com.android.settings/com.android.settings.Home}}:
  Window #1 Window{{5a u0 org.app/.Main}}:
Window{{4f u0 com.android.settings/com.android.settings.Home}}: Setting back callback null
Window{{4f u0 com.android.settings/com.android.settings.Home}}: Setting back callback OnBackInvokedCallbackInfo{{mCallback=a, mPriority={priority}, mIsAnimationCallback=false}}
Window{{5a u0 org.app/.Main}}: Setting back callback OnBackInvokedCallbackInfo{{mCallback=b, mPriority=0, mIsAnimationCallback=false}}"
            )
        };
        assert_eq!(leaves(&state(1, "-1"), settings), Some(true));
        assert_eq!(leaves(&state(2, "-1"), settings), Some(false));
        assert_eq!(leaves(&state(1, "0"), settings), None);
        assert_eq!(leaves("", settings), None);
        // Its note is gone, because Android keeps only the newest ones.
        let short = state(1, "-1");
        let short = short
            .split_once("Window{4f u0 com.android.settings/com.android.settings.Home}: S")
            .unwrap()
            .0;
        assert_eq!(leaves(short, settings), None);
    }

    #[test]
    fn an_app_that_stays_upright_is_narrow() {
        let app = |task: u32, wish: &str, strips: bool| {
            format!(
                "  * Task{{d0a #{task} type=standard A=1:org.app mode=freeform}}
    * Hist  #0: ActivityRecord{{c8 u0 org.app/.Main t{task}}}
      requestedOrientation=SCREEN_ORIENTATION_{wish}
      areBoundsLetterboxed={strips}\n"
            )
        };
        let text =
            app(2, "UNSPECIFIED", false) + &app(22, "PORTRAIT", false) + &app(3, "LANDSCAPE", true);
        assert!(!is_narrow(&text, 2));
        assert!(is_narrow(&text, 22));
        assert!(is_narrow(&text, 3));
        assert!(!is_narrow(&text, 4));
    }

    /// An Android with one window, which Android's own button makes whole.
    #[cfg(unix)]
    fn android(folder: &std::path::Path, wish: &str) -> Adb {
        std::fs::write(folder.join("mode"), "freeform").unwrap();
        std::fs::write(folder.join("place"), "[600,100][1100,900]").unwrap();
        super::super::script::adb(
            folder,
            &format!(
                r#"cd "$(dirname "$0")"; echo "$4" >> asked
case "$4" in
"am stack list") echo "RootTask id=1"
echo " taskId=1: {HOME}/.Desktop bounds=[0,0][1600,960] userId=0 visible=true"
echo " configuration={{ mWindowingMode=$(cat mode) }}"
echo " taskId=7: org.app/.Main bounds=$(cat place) userId=0 visible=true";;
"dumpsys activity activities") echo " * Task{{a #7 type=standard}}"
echo " requestedOrientation=SCREEN_ORIENTATION_{wish}";;
*"1100 - 64"*) echo fullscreen > mode; echo "[0,0][1600,960]" > place;;
"am task resize 7 0 0 1600 960") echo "[0,30][1600,990]" > place;;
"am task resize 7 0 30 1600 960") echo "[0,30][1600,960]" > place;;
"am start --windowingMode 5"*) echo freeform > mode;;
esac"#
            ),
        )
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn every_app_fills_the_screen_and_comes_back() {
        for (wish, framed, bounds) in [
            ("UNSPECIFIED", false, [0, 0, 1600, 960]),
            ("PORTRAIT", true, [0, 30, 1600, 960]),
        ] {
            let folder = tempfile::tempdir().unwrap();
            let adb = android(folder.path(), wish);
            adb.change_window(7, Some("a.Main"), Change::Maximize)
                .await
                .unwrap();
            let window = adb.windows().await.unwrap().remove(0);
            assert!(window.maximized);
            assert_eq!((window.framed, window.bounds), (framed, bounds));

            let before = [600, 100, 1100, 900];
            adb.change_window(7, Some("a.Main"), Change::Restore { bounds: before })
                .await
                .unwrap();
            let asked = std::fs::read_to_string(folder.path().join("asked")).unwrap();
            assert!(asked.ends_with("am task resize 7 600 100 1100 900\n"));
            assert_eq!(asked.contains("am start"), !framed);
            assert_eq!(asked.contains("resize 7 600 100 1100 898"), !framed);
            assert!(adb.change_window(8, None, Change::Minimize).await.is_err());
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn closing_everything_leaves_the_home_screen() {
        let folder = tempfile::tempdir().unwrap();
        android(folder.path(), "UNSPECIFIED")
            .close_all()
            .await
            .unwrap();
        let asked = std::fs::read_to_string(folder.path().join("asked")).unwrap();
        assert_eq!(asked, "am stack list\nam stack remove 7\n");
    }

    #[test]
    fn a_text_field_that_waits_for_keys_is_noticed() {
        let state = |kind: &str| {
            format!(
                "  History:\n    inputType=0x1 imeOptions=0x0\n  mInputEditorInfo:\n    \
                 inputType={kind} imeOptions=0x0 privateImeOptions=null\n"
            )
        };
        assert!(is_writing(&state("0x100001")));
        assert!(!is_writing(&state("0x0")));
        assert!(!is_writing("  mInputEditorInfo: null\n"));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn an_app_is_built_again_in_its_window() {
        for ends in [true, false] {
            let folder = tempfile::tempdir().unwrap();
            let adb = super::super::script::adb(
                folder.path(),
                &format!(
                    r#"case "$4" in
"am stack list") echo " configuration={{ mWindowingMode=freeform}}"
echo " taskId=7: org.app/.Main bounds=[100,60][1400,800] userId=0 visible=true";;
for*"am kill org.app"*) {ends} && echo ended; true;;
*) echo "$4" >> "$(dirname "$0")/asked";;
esac"#
                ),
            );
            assert_eq!(adb.refresh_window(7, "a.Main").await.unwrap(), ends);
            assert!(adb.refresh_window(8, "a.Main").await.is_err());
            let asked = std::fs::read_to_string(folder.path().join("asked")).unwrap();
            assert!(asked.contains("1400 - 108"), "{asked}");
            assert!(asked.contains("-n 'org.app/a.Main'"), "{asked}");
            assert!(asked.ends_with("am task resize 7 100 60 1400 800\n"));
        }
    }

    #[test]
    fn only_the_name_of_an_app_reaches_androids_shell() {
        assert_eq!(
            component("org.app", "org.app.Main$1").unwrap(),
            "org.app/org.app.Main$1"
        );
        for (package, activity) in [
            ("org.app; reboot", "a"),
            ("org.app", "a'; reboot"),
            ("org.app", ""),
        ] {
            assert!(
                component(package, activity).is_err(),
                "{package} {activity}"
            );
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn an_app_starts_with_the_size_of_its_window() {
        let folder = tempfile::tempdir().unwrap();
        let adb = super::super::script::adb(
            folder.path(),
            r#"case "$4" in
"am stack list") echo " configuration={mWindowingMode=freeform}"
echo "  taskId=7: org.wide/org.wide.Main bounds=[0,30][1600,960] userId=0 visible=true"
echo "  taskId=8: org.high/org.high.Main bounds=[10,30][400,900] userId=0 visible=true";;
*) echo "$4" >> "$0.asked";;
esac"#,
        );
        adb.open_new("org.app", "org.app.Shell$Main", None)
            .await
            .unwrap();
        adb.fit_window(7, "org.wide.Main").await.unwrap();
        adb.fit_window(8, "org.high.Main").await.unwrap();
        assert!(adb.open_new("org.app", "a'; reboot", None).await.is_err());

        let asked = std::fs::read_dir(folder.path())
            .unwrap()
            .filter_map(|entry| std::fs::read_to_string(entry.unwrap().path()).ok())
            .find(|text| text.starts_with("content "))
            .unwrap();
        let open = "content update --uri content://com.thabiphone.home/open --bind app:s:";
        assert_eq!(
            asked.lines().collect::<Vec<_>>(),
            [
                &format!("{open}'org.app/org.app.Shell$Main' 2>&1"),
                "am force-stop org.wide",
                "am stack remove 7",
                // An upright app gets the place of a phone instead of a wide one.
                &format!("{open}'org.wide/org.wide.Main' 2>&1"),
                "am force-stop org.high",
                "am stack remove 8",
                &format!("{open}'org.high/org.high.Main' --bind bounds:s:10,30,400,900 2>&1"),
            ]
        );
    }
}
