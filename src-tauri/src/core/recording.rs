//! Records the screen of a running device, with its sound, into a film.

use std::path::{Path, PathBuf};

use std::time::Duration;

use tokio::sync::watch;

use super::{AppState, screen::new_file};
use crate::device::DeviceId;
use crate::errors::EmulatorError;
use crate::platform::recorder::Recorder;

/// `true` while a recording goes on and nobody has asked it to end.
pub struct Recording(watch::Sender<State>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Off,
    On,
    Ending,
}

/// How often the film is kept complete while nothing happens.
const STEP: Duration = Duration::from_millis(250);

impl Default for Recording {
    fn default() -> Self {
        Self(watch::Sender::new(State::Off))
    }
}

/// Whatever happens to a recording, the next one can begin.
struct Running<'a>(&'a Recording);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.0.send_replace(State::Off);
    }
}

impl Recording {
    pub fn is_on(&self) -> bool {
        *self.0.borrow() != State::Off
    }

    fn begin(&self) -> Result<Running<'_>, EmulatorError> {
        let began = self.0.send_if_modified(|state| {
            let free = *state == State::Off;
            if free {
                *state = State::On;
            }
            free
        });
        if began {
            Ok(Running(self))
        } else {
            Err(EmulatorError::Recording("one is running already".into()))
        }
    }

    fn ask_to_end(&self) {
        self.0.send_if_modified(|state| {
            let on = *state == State::On;
            if on {
                *state = State::Ending;
            }
            on
        });
    }

    /// Returns when the film is complete.
    pub async fn end(&self) {
        self.ask_to_end();
        let mut state = self.0.subscribe();
        // It cannot fail while this exists.
        let _ = state.wait_for(|state| *state == State::Off).await;
    }
}

impl AppState {
    pub fn stop_recording(&self) {
        self.recording.ask_to_end();
    }

    /// Goes on until [`Self::stop_recording`] or the end of the device.
    pub async fn record_screen(
        &self,
        id: &DeviceId,
        folder: &Path,
    ) -> Result<PathBuf, EmulatorError> {
        let running = self.recording.begin()?;
        self.wake_device(id).await?;
        self.look_again();
        let result = self.film(id, folder).await;
        drop(running);
        self.look_again();
        result
    }

    async fn film(&self, id: &DeviceId, folder: &Path) -> Result<PathBuf, EmulatorError> {
        let settings = self.database()?.device(id)?.device.settings;
        let (width, height, _) = settings.resolution.display(self.desktop_height);
        let engine = self.engine()?;
        // The engine sends the present picture first.
        let mut frames = engine.frames(id, width, height).await?;
        let mut sound = engine.sound(id).await?;
        let mut asked = self.recording.0.subscribe();

        let mut recorder: Option<(PathBuf, Recorder)> = None;
        let mut is_silent = false;
        let mut step = tokio::time::interval(STEP);
        loop {
            tokio::select! {
                frame = frames.recv() => {
                    let Some(mut frame) = frame else { break };
                    // The desktop can change its shape meanwhile.
                    if let Some(shown) = self.lower(id) {
                        frame.keep_middle(shown, self.desktop_height);
                    }
                    if frame.width == 0 {
                        continue;
                    }
                    let (_, recorder) = match &mut recorder {
                        Some(recorder) => recorder,
                        none => {
                            // The recorder wants to create the file itself.
                            let (path, file) = new_file(folder, &settings.name, "mp4")?;
                            drop(file);
                            std::fs::remove_file(&path)
                                .map_err(EmulatorError::io("Beginning the film"))?;
                            let size = (frame.width, frame.height);
                            let begun = Recorder::begin(&path, size, settings.frame_rate)?;
                            tracing::info!(film = %path.display(), ?size, "recording");
                            none.insert((path, begun))
                        }
                    };
                    recorder.picture(&frame)?;
                }
                packet = sound.recv(), if !is_silent => match packet {
                    Some(packet) => {
                        if let Some((_, recorder)) = &mut recorder {
                            recorder.sound(&packet)?;
                        }
                    }
                    // The film goes on without.
                    None => is_silent = true,
                },
                _ = step.tick() => {
                    if let Some((_, recorder)) = &mut recorder {
                        recorder.keep_up()?;
                    }
                }
                _ = asked.wait_for(|state| *state == State::Ending) => break,
            }
        }
        let Some((path, recorder)) = recorder else {
            return Err(EmulatorError::ScreenOff);
        };
        let seconds = tokio::task::spawn_blocking(move || recorder.end())
            .await
            .map_err(|error| EmulatorError::Recording(error.to_string()))??;
        tracing::info!(?seconds, "recording ended");
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn one_recording_at_a_time_and_the_next_one_after_it() {
        let recording = Recording::default();
        // Nothing to wait for.
        recording.end().await;
        let running = recording.begin().unwrap();
        assert!(recording.is_on());
        assert!(recording.begin().is_err());
        let ended = async {
            tokio::time::sleep(Duration::from_millis(20)).await;
            assert_eq!(*recording.0.borrow(), State::Ending);
            drop(running);
        };
        tokio::join!(recording.end(), ended);
        assert!(!recording.is_on());
        assert!(recording.begin().is_ok());
    }
}
