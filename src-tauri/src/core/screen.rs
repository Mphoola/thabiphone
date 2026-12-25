//! Shows one running device and passes on what the person does with it.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, PoisonError};
use std::time::Instant;

use tokio::sync::{Mutex, mpsc, watch};

use super::AppState;
use crate::device::DeviceId;
use crate::engine::Frame;
use crate::engine::input::{Input, Rotation};
use crate::errors::EmulatorError;

/// Names each opened screen, so that a late request for an older one ends.
static NEXT_STREAM: AtomicU32 = AtomicU32::new(1);

pub struct Shown {
    stream: Arc<Stream>,
    /// Dropping it ends requests that still wait for a frame.
    _open: watch::Sender<()>,
}

struct Stream {
    id: u32,
    frames: Mutex<mpsc::Receiver<Frame>>,
    closed: watch::Receiver<()>,
    opened: Instant,
    delivered: AtomicU64,
    /// How high the desktop is, and how high the screen that it lies on.
    part: Option<(u32, u32)>,
}

impl Drop for Stream {
    fn drop(&mut self) {
        let frames = self.delivered.load(Ordering::Relaxed);
        let seconds = self.opened.elapsed().as_secs_f32();
        tracing::info!(frames, seconds, "screen closed");
    }
}

impl AppState {
    /// Starts sending the screen in at most this size. It replaces the screen
    /// that was open before, also when only the size of the window changed.
    pub async fn open_screen(
        &self,
        id: &DeviceId,
        width: u32,
        height: u32,
    ) -> Result<u32, EmulatorError> {
        let part = self.lower(id).map(|shown| (shown, self.desktop_height));
        let height = part.map_or(height, |(shown, whole)| {
            (f64::from(height) * f64::from(whole) / f64::from(shown)).round() as u32
        });
        let frames = self.engine()?.frames(id, width, height).await?;
        let (open, closed) = watch::channel(());
        let stream = Arc::new(Stream {
            id: NEXT_STREAM.fetch_add(1, Ordering::Relaxed),
            frames: Mutex::new(frames),
            closed,
            opened: Instant::now(),
            delivered: AtomicU64::new(0),
            part,
        });
        let id = stream.id;
        *self.shown() = Some(Shown {
            stream,
            _open: open,
        });
        Ok(id)
    }

    /// Waits for the next picture. `None` means that this stream has ended.
    /// The window asks for each frame, so a slow window gets fewer of them.
    pub async fn next_frame(&self, stream: u32) -> Option<Frame> {
        let stream = self
            .shown()
            .as_ref()
            .map(|shown| shown.stream.clone())
            .filter(|current| current.id == stream)?;
        let mut closed = stream.closed.clone();
        let mut frames = stream.frames.lock().await;
        let mut frame = tokio::select! {
            frame = frames.recv() => frame,
            _ = closed.changed() => None,
        };
        if let Some(frame) = &mut frame {
            stream.delivered.fetch_add(1, Ordering::Relaxed);
            if let Some((shown, whole)) = stream.part {
                frame.keep_middle(shown, whole);
            }
        }
        frame
    }

    /// Without a screen on show, the engine copies no pictures.
    pub fn close_screen(&self, stream: u32) {
        let mut shown = self.shown();
        if shown
            .as_ref()
            .is_some_and(|shown| shown.stream.id == stream)
        {
            *shown = None;
        }
    }

    pub async fn send_input(
        &self,
        id: &DeviceId,
        mut inputs: Vec<Input>,
    ) -> Result<(), EmulatorError> {
        self.wake_device(id).await?;
        if let Some(shown) = self.lower(id) {
            let share = shown as f32 / self.desktop_height as f32;
            for input in &mut inputs {
                if let Input::Touch { y, .. } = input {
                    *y = (1.0 - share) / 2.0 + *y * share;
                }
            }
        }
        self.engine()?.send(id, inputs).await
    }

    pub async fn toggle_sound(&self, id: &DeviceId) -> Result<(), EmulatorError> {
        self.engine()?.adb(id).await?.toggle_sound().await
    }

    /// Answers whether the device was turned. An app that stays upright would
    /// lie on its side in a turned device, so that is not done.
    pub async fn rotate(&self, id: &DeviceId, rotation: Rotation) -> Result<bool, EmulatorError> {
        let engine = self.engine()?;
        if rotation != Rotation::Portrait && engine.adb(id).await?.turning().await?.stays_upright {
            return Ok(false);
        }
        engine.rotate(id, rotation).await?;
        Ok(true)
    }

    /// Turns the device whenever an app has turned the screen, until the device
    /// ends. The picture would lie on its side otherwise.
    pub async fn follow_rotation(&self, id: &DeviceId) -> Result<(), EmulatorError> {
        // A desktop never turns.
        if self.is_desktop(id)? {
            return Ok(());
        }
        let engine = self.engine()?;
        let mut rotations = engine.adb(id).await?.rotations().await?;
        while let Some(rotation) = rotations.recv().await {
            engine.rotate(id, rotation).await?;
        }
        Ok(())
    }

    /// Copies the computer's clipboard into Android and pastes it there.
    pub async fn paste(&self, id: &DeviceId, text: String) -> Result<(), EmulatorError> {
        let engine = self.engine()?;
        engine.set_clipboard(id, text).await?;
        let key = |key: &str, down| Input::Key {
            key: key.into(),
            down,
        };
        let keys = vec![
            key("Control", true),
            key("v", true),
            key("v", false),
            key("Control", false),
        ];
        engine.send(id, keys).await
    }

    /// Every text copied inside Android, until the device ends.
    pub async fn copied_texts(
        &self,
        id: &DeviceId,
    ) -> Result<mpsc::Receiver<String>, EmulatorError> {
        self.engine()?.clipboard(id).await
    }

    /// Saves the screen in `folder` and returns the new file.
    pub async fn save_screenshot(
        &self,
        id: &DeviceId,
        folder: &Path,
    ) -> Result<PathBuf, EmulatorError> {
        let name = self.database()?.device(id)?.device.settings.name;
        let picture = match self.lower(id) {
            // The engine's own has strips above and below the desktop then.
            Some(_) => self.engine()?.adb(id).await?.screenshot().await?,
            None => self.engine()?.screenshot(id).await?,
        };
        if picture.is_empty() {
            return Err(EmulatorError::ScreenOff);
        }
        save_picture(folder, &name, &picture)
    }

    fn shown(&self) -> std::sync::MutexGuard<'_, Option<Shown>> {
        self.screen.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn save_picture(folder: &Path, name: &str, picture: &[u8]) -> Result<PathBuf, EmulatorError> {
    let (path, mut file) = new_file(folder, name, "png")?;
    std::io::Write::write_all(&mut file, picture)
        .map_err(EmulatorError::io(format!("Saving {}", path.display())))?;
    Ok(path)
}

/// Uses the first free number and never replaces a file.
pub(super) fn new_file(
    folder: &Path,
    name: &str,
    ending: &str,
) -> Result<(PathBuf, std::fs::File), EmulatorError> {
    let failed = |error| EmulatorError::io(format!("Saving in {}", folder.display()))(error);
    let name: String = name
        .chars()
        .map(|letter| match letter {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            letter if letter.is_control() => '-',
            letter => letter,
        })
        .collect();
    // A leading dot would hide the file.
    let name = name.trim_start_matches('.');

    std::fs::create_dir_all(folder).map_err(failed)?;
    for number in 1u32.. {
        let path = folder.join(format!("{name} {number}.{ending}"));
        match std::fs::File::create_new(&path) {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(failed(error)),
        }
    }
    unreachable!("a folder cannot hold that many files")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_get_a_new_name_each_and_stay_in_their_folder() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path().join("ThabiPhone");

        let first = save_picture(&folder, "../My: phone", b"one").unwrap();
        let second = save_picture(&folder, "../My: phone", b"two").unwrap();

        assert_eq!(first, folder.join("-My- phone 1.png"));
        assert_eq!(second, folder.join("-My- phone 2.png"));
        assert_eq!(std::fs::read(first).unwrap(), b"one");
    }
}
