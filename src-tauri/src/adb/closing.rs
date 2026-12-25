//! Apps that the person closes with the X of their window.
//!
//! Android 14 takes away only the window then: the app stays among the recent
//! ones and keeps running. ThabiPhone lets it go completely, as if it had been
//! swiped away there. Its messages and alarms still come.

use std::collections::HashSet;
use std::process::Stdio;

use serde::Serialize;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::mpsc;

use super::Adb;
use crate::errors::EmulatorError;

/// Android writes these events by itself, so nothing is asked at intervals.
const EVENTS: &str = "logcat -b events -v brief -T 1 wm_finish_activity:I wm_task_removed:I wm_focused_root_task:I wm_set_keyguard_shown:I '[7411401]:I' '[7411402]:I' '[7411403]:I' '[7411404]:I' '*:S'";
/// ThabiPhone's home app writes these events when it shows another wallpaper,
/// when a connection comes or goes, when apps begin or end to play, and when
/// there is a new notification. The numbers are also in its Desktop.java and Notes.java.
const WALLPAPER: &str = "[7411401]";
const NETWORK: &str = "[7411402]";
const SOUND: &str = "[7411403]";
const NOTE: &str = "[7411404]";
/// Why the X ends an app. An app that ends by itself, or with Back, has
/// another reason and stays among the recent ones.
const CLOSED: &str = "Applying remove task Hierarchy Op";

/// Android puts an app away when Back finds nothing in it to go back to. Its
/// window button for that has another reason.
const LEFT: &str = "moveTaskToBackInner";

/// What the person did inside the desktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Happening {
    /// The X of an app was pressed, and the app is gone.
    Closed,
    /// Back has put the front app away.
    Left,
    /// The desktop shows another wallpaper.
    Wallpaper,
    /// Android has a connection now, or has lost it.
    Network,
    /// Android has shut its screen lock.
    Locked,
    /// An app plays sound now, or the last one has ended.
    Sound,
    /// A new notification waits in the home app. Android's log can be read by
    /// others, so it says no more than that.
    Note,
}

impl Adb {
    /// Lets go of every app that is closed with its X, and tells what happens
    /// in the desktop. Goes on until Android ends or nobody listens any more.
    pub async fn happenings(&self) -> Result<mpsc::Receiver<Happening>, EmulatorError> {
        let mut child = self
            .command()
            .args(["shell", EVENTS])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(EmulatorError::io("Starting adb"))?;
        let output = child.stdout.take().expect("the output is piped");
        let (sender, happenings) = mpsc::channel(8);
        let adb = self.clone();
        tokio::spawn(async move {
            // Ends with this task.
            let _child = child;
            let mut lines = BufReader::new(output).lines();
            let mut closing = Closing::default();
            loop {
                let line = tokio::select! {
                    line = lines.next_line() => line,
                    () = sender.closed() => return,
                };
                let Ok(Some(line)) = line else { return };
                let happening = if line.contains(WALLPAPER) {
                    Happening::Wallpaper
                } else if line.contains(LEFT) {
                    Happening::Left
                } else if line.contains(NETWORK) {
                    Happening::Network
                } else if line.contains(SOUND) {
                    Happening::Sound
                } else if line.contains(NOTE) {
                    Happening::Note
                } else if has_locked(&line) {
                    Happening::Locked
                } else if let Some(task) = closing.read(&line) {
                    if let Err(error) = adb.forget(task).await {
                        tracing::warn!(%error, task, "a closed app stays among the recent ones");
                    }
                    Happening::Closed
                } else {
                    continue;
                };
                if sender.send(happening).await.is_err() {
                    return;
                }
            }
        });
        Ok(happenings)
    }

    /// The same as swiping an app away from the recent ones.
    pub(super) async fn forget(&self, task: u32) -> Result<(), EmulatorError> {
        self.shell(&format!("am stack remove {task}"))
            .await
            .map(drop)
    }
}

/// `[display, shown, always on, going away, ...]`
fn has_locked(line: &str) -> bool {
    let Some((event, values)) = line.split_once(": [") else {
        return false;
    };
    let mut values = values.split(',');
    event.contains("wm_set_keyguard_shown")
        && values.nth(1) == Some("1")
        && values.nth(1) == Some("0")
}

/// The apps whose X was pressed and whose window is still going away.
#[derive(Default)]
struct Closing(HashSet<u32>);

impl Closing {
    /// The number of an app once its window is gone.
    fn read(&mut self, line: &str) -> Option<u32> {
        let (event, values) = line.split_once(": [")?;
        let mut values = values.split(',');
        if event.contains("wm_finish_activity") {
            if line.contains(CLOSED) {
                self.0.insert(values.nth(2)?.trim().parse().ok()?);
            }
            return None;
        }
        let task = values.next()?.trim().parse().ok()?;
        self.0.remove(&task).then_some(task)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const X: &str = "I/wm_finish_activity(  511): [0,166670215,53,org.app/.Main,Applying remove task Hierarchy Op]";
    const BACK: &str = "I/wm_finish_activity(  511): [0,166670216,54,org.other/.Main,app-request]";

    #[test]
    fn only_the_x_closes_an_app_completely() {
        let mut closing = Closing::default();
        let gone = |task| {
            format!("I/wm_task_removed(  511): [{task},{task},0,removeChild, last child = x]")
        };
        assert_eq!(closing.read(&gone(53)), None);
        assert_eq!(closing.read(X), None);
        assert_eq!(closing.read(X), None);
        assert_eq!(closing.read(BACK), None);
        assert_eq!(closing.read(&gone(54)), None);
        assert_eq!(closing.read(&gone(53)), Some(53));
        assert_eq!(closing.read(&gone(53)), None);
        assert_eq!(closing.read("--------- beginning of events"), None);
    }

    #[test]
    fn only_a_shut_lock_counts() {
        let line = |values| format!("I/wm_set_keyguard_shown(  503): [{values},x]");
        assert!(has_locked(&line("0,1,0,0,0")));
        assert!(!has_locked(&line("0,1,0,1,0")));
        assert!(!has_locked(&line("0,0,0,0,0")));
        assert!(!has_locked(X));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_closed_app_leaves_the_recent_ones() {
        let folder = tempfile::tempdir().unwrap();
        let adb = super::super::script::adb(
            folder.path(),
            &format!(
                r#"case "$4" in
logcat*) echo '{X}'; echo '{BACK}'; echo 'I/wm_task_removed(  511): [54,54,0,x]'; echo 'I/wm_task_removed(  511): [53,53,0,x]'; echo 'I/wm_focused_root_task(  511): [0,0,8,7,moveTaskToBackInner]'; echo 'I/wm_focused_root_task(  511): [0,0,8,7,x]'; echo 'I/[7411401](  900): dusk'; echo 'I/[7411402](  900): offline'; echo 'I/[7411404](  900): new';;
*) echo "$4" >> "$0.asked";;
esac"#
            ),
        );
        let mut happenings = adb.happenings().await.unwrap();

        assert_eq!(happenings.recv().await, Some(Happening::Closed));
        assert_eq!(happenings.recv().await, Some(Happening::Left));
        assert_eq!(happenings.recv().await, Some(Happening::Wallpaper));
        assert_eq!(happenings.recv().await, Some(Happening::Network));
        assert_eq!(happenings.recv().await, Some(Happening::Note));
        assert_eq!(happenings.recv().await, None);
        let asked = std::fs::read_dir(folder.path())
            .unwrap()
            .filter_map(|entry| std::fs::read_to_string(entry.unwrap().path()).ok())
            .find(|text| text.starts_with("am "))
            .unwrap();
        assert_eq!(asked, "am stack remove 53\n");
    }
}
