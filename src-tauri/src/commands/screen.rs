//! Commands for the screen of a running device.

use serde::{Deserialize, Serialize};
use tauri::ipc::Response;
use tauri::{AppHandle, Manager, Runtime, State, WebviewWindow};
use tokio::sync::watch;

use crate::core::AppState;
use crate::device::DeviceId;
use crate::engine::Frame;
use crate::engine::input::{Input, Rotation};
use crate::errors::EmulatorError;
use crate::platform::glass::{self, Glass};
use crate::platform::picture::{self, Pictures, Place};

#[tauri::command]
pub async fn open_screen(
    state: State<'_, AppState>,
    id: String,
    width: u32,
    height: u32,
) -> Result<u32, EmulatorError> {
    state.open_screen(&DeviceId(id), width, height).await
}

/// Answers with raw bytes, because text would be many times slower: the
/// pixels, then width, height and rotation as three 32-bit numbers. An empty
/// answer means that the stream has ended.
#[tauri::command]
pub async fn next_frame(
    state: State<'_, AppState>,
    stream: u32,
) -> Result<Response, EmulatorError> {
    let frame = state.next_frame(stream).await;
    Ok(Response::new(frame.map(into_bytes).unwrap_or_default()))
}

fn into_bytes(frame: Frame) -> Vec<u8> {
    let length = frame.picture().len();
    let mut bytes = frame.pixels;
    if frame.skipped > 0 {
        bytes.drain(..frame.skipped);
    }
    bytes.truncate(length);
    for number in [frame.width, frame.height, frame.rotation as u32] {
        bytes.extend_from_slice(&number.to_le_bytes());
    }
    bytes
}

/// What the page must know about a picture that it does not get.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Look {
    rotation: Rotation,
    /// Nearly every pixel has the same colour. Android shows its thin
    /// navigation bar before anything else.
    plain: bool,
    /// Every pixel is black.
    black: bool,
}

/// The parts of the picture that are painted over.
#[derive(Default)]
pub struct Covers(watch::Sender<Vec<Place>>);

/// Not a divisor of any width, so that the sample is no single column.
const PIXEL_STEP: usize = 97;

impl Look {
    fn of(frame: &Frame) -> Self {
        let (pixels, _) = frame.picture().as_chunks::<4>();
        let first = pixels.first();
        // A sample is enough, because this happens for every frame.
        let sample = || pixels.iter().step_by(PIXEL_STEP);
        let same = sample().filter(|pixel| Some(*pixel) == first).count();
        let is_black = |pixel: &[u8; 4]| *pixel == [0, 0, 0, 255];
        Self {
            rotation: frame.rotation,
            plain: same * 100 >= sample().count() * 98,
            black: pixels.iter().all(is_black),
        }
    }
}

/// Draws the frames behind the page and answers once one of them looks
/// different from `known`, or is black. `None` means that the stream has ended.
#[tauri::command]
pub async fn draw_screen<R: Runtime>(
    window: WebviewWindow<R>,
    state: State<'_, AppState>,
    pictures: State<'_, tokio::sync::Mutex<Pictures>>,
    covers: State<'_, Covers>,
    stream: u32,
    known: Option<Look>,
) -> Result<Option<Look>, EmulatorError> {
    let mut pictures = pictures.lock().await;
    let mut covers = covers.0.subscribe();
    loop {
        let covered = covers.borrow_and_update().clone();
        // Android sends no picture when only this has changed.
        pictures.cover(&window, &covered).await?;
        let next = tokio::select! {
            next = state.next_frame(stream) => next,
            Ok(()) = covers.changed() => continue,
        };
        let Some(frame) = next else {
            return Ok(None);
        };
        if frame.width == 0 {
            continue;
        }
        pictures.show(&window, &frame, &covered).await.inspect_err(
            |error| tracing::warn!(%error, "Android's picture could not be shown behind the page"),
        )?;
        let look = Look::of(&frame);
        if look.black || Some(look) != known {
            return Ok(Some(look));
        }
    }
}

/// Paints over these parts of the picture from now on. Fails where the page has
/// to draw by itself.
#[tauri::command]
pub async fn cover_arrows(
    state: State<'_, Covers>,
    covers: Vec<Place>,
) -> Result<(), EmulatorError> {
    if !cfg!(target_os = "macos") {
        return Err(EmulatorError::Window(
            "this system draws in the page".into(),
        ));
    }
    state.0.send_replace(covers);
    Ok(())
}

/// Tells where the page shows the picture. It fails where the page has to draw
/// by itself.
#[tauri::command]
pub async fn place_screen<R: Runtime>(
    window: WebviewWindow<R>,
    place: Option<Place>,
) -> Result<(), EmulatorError> {
    picture::place(&window, place)
        .await
        .inspect_err(|error| tracing::warn!(%error, "the page draws Android's screen"))
}

/// Puts glass behind the dock, or takes it away. Fails where the page can do
/// that itself.
#[tauri::command]
pub async fn place_glass<R: Runtime>(
    window: WebviewWindow<R>,
    glass: Option<Glass>,
) -> Result<(), EmulatorError> {
    glass::place(&window, glass).await
}

#[tauri::command]
pub fn close_screen(state: State<'_, AppState>, stream: u32) {
    state.close_screen(stream);
}

#[tauri::command]
pub async fn send_input(
    state: State<'_, AppState>,
    id: String,
    inputs: Vec<Input>,
) -> Result<(), EmulatorError> {
    state.send_input(&DeviceId(id), inputs).await
}

#[tauri::command]
pub async fn toggle_sound(state: State<'_, AppState>, id: String) -> Result<(), EmulatorError> {
    state.toggle_sound(&DeviceId(id)).await
}

#[tauri::command]
pub async fn rotate_device(
    state: State<'_, AppState>,
    id: String,
    rotation: Rotation,
) -> Result<bool, EmulatorError> {
    state.rotate(&DeviceId(id), rotation).await
}

/// The computer's clipboard is only read here, when the person pastes.
#[tauri::command]
pub async fn paste(state: State<'_, AppState>, id: String) -> Result<(), EmulatorError> {
    let text = clipboard()?.get_text();
    match text {
        Ok(text) => state.paste(&DeviceId(id), text).await,
        // A picture or an empty clipboard: nothing that Android could take.
        Err(arboard::Error::ContentNotAvailable) => Ok(()),
        Err(error) => Err(EmulatorError::Clipboard(error.to_string())),
    }
}

/// Answers with the path of the new file.
#[tauri::command]
pub async fn take_screenshot<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    id: String,
) -> Result<String, EmulatorError> {
    let pictures = app
        .path()
        .picture_dir()
        .map_err(|error| EmulatorError::Platform(error.to_string()))?;
    let path = state
        .save_screenshot(&DeviceId(id), &pictures.join("ThabiPhone"))
        .await?;
    Ok(path.display().to_string())
}

#[tauri::command]
pub fn is_fullscreen<R: Runtime>(window: WebviewWindow<R>) -> Result<bool, EmulatorError> {
    window
        .is_fullscreen()
        .map_err(|error| EmulatorError::Window(error.to_string()))
}

#[tauri::command]
pub fn set_fullscreen<R: Runtime>(
    window: WebviewWindow<R>,
    fullscreen: bool,
) -> Result<(), EmulatorError> {
    window
        .set_fullscreen(fullscreen)
        .map_err(|error| EmulatorError::Window(error.to_string()))
}

/// Copies every text that is copied inside Android to the computer.
pub(super) async fn follow_clipboard(state: &AppState, id: &DeviceId) -> Result<(), EmulatorError> {
    let mut texts = state.copied_texts(id).await?;
    while let Some(text) = texts.recv().await {
        // Android also reports the text that was just pasted into it.
        let copied = clipboard().and_then(|mut clipboard| {
            if text.is_empty() || clipboard.get_text().is_ok_and(|current| current == text) {
                return Ok(());
            }
            clipboard
                .set_text(text)
                .map_err(|error| EmulatorError::Clipboard(error.to_string()))
        });
        if let Err(error) = copied {
            tracing::warn!(%error, "text from Android not copied");
        }
    }
    Ok(())
}

fn clipboard() -> Result<arboard::Clipboard, EmulatorError> {
    arboard::Clipboard::new().map_err(|error| EmulatorError::Clipboard(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_tells_a_black_picture_from_a_plain_and_a_real_one() {
        let look = |pixels: &[u8]| {
            let look = Look::of(&Frame {
                width: 194,
                height: 1,
                rotation: Rotation::Landscape,
                sequence: 1,
                pixels: pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(|pixel| pixel.repeat(97))
                    .collect(),
                skipped: 0,
            });
            assert_eq!(look.rotation, Rotation::Landscape);
            (look.plain, look.black)
        };
        assert_eq!(look(&[0, 0, 0, 255, 0, 0, 0, 255]), (true, true));
        assert_eq!(look(&[9, 0, 0, 255, 9, 0, 0, 255]), (true, false));
        assert_eq!(look(&[0, 0, 0, 255, 9, 0, 0, 255]), (false, false));
    }

    #[test]
    fn a_frame_ends_with_its_size_and_rotation() {
        let mut frame = Frame {
            width: 1,
            height: 4,
            rotation: Rotation::ReverseLandscape,
            sequence: 0,
            pixels: [[0; 4], [9; 4], [9; 4], [0; 4]].concat(),
            skipped: 0,
        };
        frame.keep_middle(480, 960);
        let bytes = into_bytes(frame);

        assert_eq!(bytes[..8], [9; 8]);
        assert_eq!(bytes[8..], [1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0]);
    }
}
