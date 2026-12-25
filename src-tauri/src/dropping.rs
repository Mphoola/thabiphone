//! Receives files that are dropped on a window.

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, DragDropEvent, Emitter, Manager, Runtime};

use crate::apk::ApkFile;
use crate::bundle::ENDINGS;
use crate::core::AppState;
use crate::core::files::DroppedFile;
use crate::errors::EmulatorError;

/// Whether files are held over the window.
const DRAGGING: &str = "dragging";
/// What was dropped, or why it cannot be used.
const DROPPED: &str = "dropped";

/// One of these. An app waits until the person agrees to install it.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
enum Dropped {
    File(Box<ApkFile>),
    Files(Vec<DroppedFile>),
    Error(serde_json::Value),
}

pub fn on_event<R: Runtime>(app: &AppHandle<R>, window: &str, event: DragDropEvent) {
    match event {
        DragDropEvent::Enter { .. } => tell(app, window, DRAGGING, true),
        DragDropEvent::Leave => tell(app, window, DRAGGING, false),
        DragDropEvent::Drop { paths, .. } => {
            tell(app, window, DRAGGING, false);
            let (app, window) = (app.clone(), window.to_owned());
            // Reading a large file must not hold up the windows.
            tauri::async_runtime::spawn(async move {
                let dropped = read(&app, &window, paths).await.unwrap_or_else(|error| {
                    tracing::warn!(%error, "what was dropped is not accepted");
                    Dropped::Error(serde_json::to_value(&error).unwrap_or_default())
                });
                tell(&app, &window, DROPPED, dropped);
            });
        }
        _ => {}
    }
}

/// Only remembers what was dropped. The interface decides what happens next.
async fn read<R: Runtime>(
    app: &AppHandle<R>,
    window: &str,
    mut paths: Vec<PathBuf>,
) -> Result<Dropped, EmulatorError> {
    let state = app.state::<AppState>();
    if !paths.iter().any(|path| is_app(path)) {
        return state.drop_files(window, paths).map(Dropped::Files);
    }
    match (paths.pop(), paths.is_empty()) {
        (Some(path), true) => state
            .choose_apk(window, path)
            .await
            .map(|file| Dropped::File(Box::new(file))),
        _ => Err(EmulatorError::SeveralFiles),
    }
}

fn is_app(path: &Path) -> bool {
    path.extension()
        .and_then(|ending| ending.to_str())
        .is_some_and(|ending| ENDINGS.contains(&ending.to_ascii_lowercase().as_str()))
}

fn tell<R: Runtime>(
    app: &AppHandle<R>,
    window: &str,
    event: &str,
    payload: impl Serialize + Clone,
) {
    if let Err(error) = app.emit_to(window, event, payload) {
        tracing::warn!(%error, event, "the window was not told");
    }
}
