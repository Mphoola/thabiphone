//! macOS makes the glass, as it does for its own menus. It is drawn only when
//! something under it changes.

use std::cell::RefCell;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameVibrantDark, NSLayoutConstraint,
    NSView, NSVisualEffectBlendingMode, NSVisualEffectMaterial, NSVisualEffectState,
    NSVisualEffectView, NSWindowOrderingMode,
};
use tauri::{Runtime, WebviewWindow};
use tokio::sync::oneshot;

use super::Glass;
use crate::errors::EmulatorError;

thread_local! {
    /// Only the main thread may use views.
    static PANE: RefCell<Option<Pane>> = const { RefCell::new(None) };
}

/// Puts the glass at this place of the page, or takes it away.
pub async fn place<R: Runtime>(
    window: &WebviewWindow<R>,
    glass: Option<Glass>,
) -> Result<(), EmulatorError> {
    let failed = |reason: String| EmulatorError::Window(reason);
    let (sender, receiver) = oneshot::channel();
    window
        .with_webview(move |webview| {
            // SAFETY: Tauri hands out its web view, on the main thread.
            let page = unsafe { &*webview.inner().cast::<NSView>() };
            sender.send(put(page, glass)).ok();
        })
        .map_err(|error| failed(error.to_string()))?;
    receiver
        .await
        .map_err(|_| failed("the window is closing".into()))?
        .ok_or_else(|| failed("the page is in no window".into()))
}

fn put(page: &NSView, glass: Option<Glass>) -> Option<()> {
    PANE.with_borrow_mut(|slot| {
        let Some(glass) = glass else {
            if let Some(pane) = slot.take() {
                pane.view.removeFromSuperview();
            }
            return Some(());
        };
        // SAFETY: a view and its window live on the main thread, where this is.
        let parent = unsafe { page.superview() }?;
        // The window may be a new one.
        // SAFETY: as above.
        let is_here =
            |pane: &Pane| unsafe { pane.view.superview() }.is_some_and(|now| now == parent);
        if !slot.as_ref().is_some_and(is_here) {
            *slot = Some(Pane::behind(page, &parent)?);
        }
        slot.as_ref()?.move_to(glass);
        parent.layoutSubtreeIfNeeded();
        Some(())
    })
}

struct Pane {
    view: Retained<NSVisualEffectView>,
    /// Left, top, width and height.
    edges: [Retained<NSLayoutConstraint>; 4],
}

impl Pane {
    fn behind(page: &NSView, parent: &NSView) -> Option<Self> {
        let view = NSVisualEffectView::new(MainThreadMarker::new()?);
        view.setBlendingMode(NSVisualEffectBlendingMode::WithinWindow);
        view.setMaterial(NSVisualEffectMaterial::HUDWindow);
        // It stays glass while another program is in front.
        view.setState(NSVisualEffectState::Active);
        // SAFETY: the constant belongs to the system.
        let dark = NSAppearance::appearanceNamed(unsafe { NSAppearanceNameVibrantDark });
        view.setAppearance(dark.as_deref());
        view.setWantsLayer(true);
        parent.addSubview_positioned_relativeTo(&view, NSWindowOrderingMode::Below, Some(page));
        view.setTranslatesAutoresizingMaskIntoConstraints(false);
        // Below the title bar, as the picture.
        let visible = page.safeAreaLayoutGuide();
        let edges = [
            (view.leftAnchor()).constraintEqualToAnchor_constant(&visible.leftAnchor(), 0.0),
            (view.topAnchor()).constraintEqualToAnchor_constant(&visible.topAnchor(), 0.0),
            view.widthAnchor().constraintEqualToConstant(0.0),
            view.heightAnchor().constraintEqualToConstant(0.0),
        ];
        edges.iter().for_each(|edge| edge.setActive(true));
        Some(Self { view, edges })
    }

    fn move_to(&self, Glass { place, radius }: Glass) {
        let values = [place.x, place.y, place.width, place.height];
        for (edge, value) in self.edges.iter().zip(values) {
            edge.setConstant(value);
        }
        if let Some(layer) = self.view.layer() {
            layer.setCornerRadius(radius);
            layer.setMasksToBounds(true);
        }
    }
}
