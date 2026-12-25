//! How Android itself is turned. An app can turn the screen, for example to
//! play a video, while the device is still held upright.

use std::process::Stdio;

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::mpsc;

use super::Adb;
use crate::engine::input::Rotation;
use crate::errors::EmulatorError;

const STATE: &str = "dumpsys window displays | grep -E '^ *(mCurrentAppOrientation|mRotation)='";
/// Android writes this event whenever its screen has changed. `-T 1` leaves
/// out the old ones.
const CHANGES: &str = "logcat -b events -v brief -T 1 configuration_changed:I '*:S'";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Turning {
    pub rotation: Rotation,
    /// The app in front, such as the home screen, does not turn with the
    /// device.
    pub stays_upright: bool,
}

impl Adb {
    pub async fn turning(&self) -> Result<Turning, EmulatorError> {
        let text = self.shell(STATE).await?;
        turning(&text)
            .ok_or_else(|| EmulatorError::Adb("Android's rotation is not readable".into()))
    }

    /// Reports the rotation now and after every change, until Android ends.
    pub async fn rotations(&self) -> Result<mpsc::Receiver<Rotation>, EmulatorError> {
        let mut child = self
            .command()
            .args(["shell", CHANGES])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(EmulatorError::io("Starting adb"))?;
        let output = child.stdout.take().expect("the output is piped");
        let (sender, rotations) = mpsc::channel(1);
        let adb = self.clone();
        tokio::spawn(async move {
            // Ends with this task.
            let _child = child;
            let mut lines = BufReader::new(output).lines();
            let mut last = None;
            loop {
                match adb.turning().await {
                    Ok(Turning { rotation, .. }) if last != Some(rotation) => {
                        last = Some(rotation);
                        if sender.send(rotation).await.is_err() {
                            return;
                        }
                    }
                    Ok(_) => {}
                    Err(error) => tracing::debug!(%error, "Android's rotation is unknown"),
                }
                tokio::select! {
                    line = lines.next_line() => if !matches!(line, Ok(Some(_))) { return },
                    () = sender.closed() => return,
                }
            }
        });
        Ok(rotations)
    }
}

fn turning(text: &str) -> Option<Turning> {
    let value = |name: &str| {
        text.lines()
            .find_map(|line| line.trim_start().strip_prefix(name))
            .and_then(|value| value.split_whitespace().next())
    };
    let app = value("mCurrentAppOrientation=")?;
    Some(Turning {
        rotation: match value("mRotation=")? {
            "0" => Rotation::Portrait,
            "1" => Rotation::Landscape,
            "2" => Rotation::ReversePortrait,
            "3" => Rotation::ReverseLandscape,
            _ => return None,
        },
        stays_upright: app.contains("PORTRAIT") || app.ends_with("NOSENSOR"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_how_android_is_turned() {
        let read = |app: &str, rotation: &str| {
            turning(&format!(
                "  overrideConfig={{mRotation=undefined}}\n    mCurrentAppOrientation=SCREEN_ORIENTATION_{app}\n    mRotation={rotation} mDeferredRotationPauseCount=0"
            ))
        };
        let state = |rotation, stays_upright| {
            Some(Turning {
                rotation,
                stays_upright,
            })
        };
        assert_eq!(read("NOSENSOR", "0"), state(Rotation::Portrait, true));
        assert_eq!(
            read("SENSOR_PORTRAIT", "2"),
            state(Rotation::ReversePortrait, true)
        );
        assert_eq!(read("UNSPECIFIED", "1"), state(Rotation::Landscape, false));
        assert_eq!(
            read("SENSOR_LANDSCAPE", "3"),
            state(Rotation::ReverseLandscape, false)
        );
        assert_eq!(turning("error"), None);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn reports_only_real_changes_and_ends_with_android() {
        let folder = tempfile::tempdir().unwrap();
        // The first two answers are upright, and later ones are turned.
        let adb = super::super::script::adb(
            folder.path(),
            r#"case "$4" in
logcat*) echo one; sleep 0.3; echo two; sleep 0.3;;
*) echo x >> "$0.count"
echo mCurrentAppOrientation=SCREEN_ORIENTATION_UNSPECIFIED
[ $(wc -l < "$0.count") -gt 2 ] && echo mRotation=1 || echo mRotation=0;;
esac"#,
        );
        let mut rotations = adb.rotations().await.unwrap();

        assert_eq!(rotations.recv().await, Some(Rotation::Portrait));
        assert_eq!(rotations.recv().await, Some(Rotation::Landscape));
        assert_eq!(rotations.recv().await, None);
    }
}
