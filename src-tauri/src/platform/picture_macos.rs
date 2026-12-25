//! Android's picture as a layer of its own, behind the page of its window.
//!
//! The page is see-through where the picture is. Everything else of the page
//! stays in front of it, and so does the mouse. Pictures go to the graphics
//! chip as shared memory (`IOSurface`), so the page never copies them.

use std::cell::RefCell;
use std::ptr::NonNull;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, MainThreadOnly, msg_send};
use objc2_app_kit::{NSLayoutConstraint, NSView, NSWindowOrderingMode};
use objc2_core_foundation::{CFDictionary, CFNumber, CFRetained, CFString, CFType};
use objc2_core_graphics::{CGColorSpace, kCGColorSpaceSRGB};
use objc2_foundation::{NSNumber, NSRect, ns_string};
use objc2_io_surface::{
    IOSurfaceLockOptions, IOSurfaceRef, kIOSurfaceBytesPerElement, kIOSurfaceColorSpace,
    kIOSurfaceHeight, kIOSurfacePixelFormat, kIOSurfaceWidth,
};
use objc2_quartz_core::{CATransaction, kCAGravityResize};
use tauri::{Runtime, WebviewWindow};
use tokio::sync::oneshot;

use super::Place;
use crate::engine::Frame;
use crate::errors::EmulatorError;

/// One is shown, one waits for the graphics chip and one is being filled. The
/// fourth is a reserve.
const SURFACES: usize = 4;
/// How much two pixels of a title bar may differ.
const LIKE: u8 = 6;
const BGRA: i32 = i32::from_be_bytes(*b"BGRA");

thread_local! {
    /// Only the main thread may use views.
    static PICTURE: RefCell<Option<Picture>> = const { RefCell::new(None) };
}

#[derive(Clone)]
struct Surface(CFRetained<IOSurfaceRef>);

// SAFETY: IOSurface is made to be shared between threads and even processes.
// `Pictures` alone writes to it, under the surface's own lock.
unsafe impl Send for Surface {}
unsafe impl Sync for Surface {}

impl Surface {
    /// What a layer takes as its picture.
    fn as_contents(&self) -> &AnyObject {
        self.0.as_ref()
    }
}

/// The surfaces of one size.
#[derive(Default)]
pub struct Pictures {
    size: (u32, u32),
    surfaces: Vec<Surface>,
    next: usize,
    /// The one on show, what is to be covered on it, and what lies below.
    shown: Option<Surface>,
    covers: Vec<Place>,
    covered: Vec<Covered>,
}

impl Pictures {
    /// Shows the frame and returns once the system has it.
    pub async fn show<R: Runtime>(
        &mut self,
        window: &WebviewWindow<R>,
        frame: &Frame,
        covers: &[Place],
    ) -> Result<(), EmulatorError> {
        let surface = self.fill(frame, covers)?;
        put_on_show(window, surface).await
    }

    /// Covers other parts of the picture that is on show, if they are others.
    pub async fn cover<R: Runtime>(
        &mut self,
        window: &WebviewWindow<R>,
        covers: &[Place],
    ) -> Result<(), EmulatorError> {
        if self.covers == covers {
            return Ok(());
        }
        match self.fill_again(covers)? {
            Some(surface) => put_on_show(window, surface).await,
            None => Ok(()),
        }
    }

    fn fill(&mut self, frame: &Frame, covers: &[Place]) -> Result<Surface, EmulatorError> {
        let size = (frame.width, frame.height);
        if self.size != size || self.surfaces.is_empty() {
            self.surfaces = (0..SURFACES)
                .map(|_| new_surface(size))
                .collect::<Option<_>>()
                .ok_or_else(|| failed("no memory for the picture"))?;
            self.size = size;
            self.shown = None;
        }
        let surface = self.free();
        copy(frame, &surface.0)?;
        self.paint(&surface, covers)?;
        Ok(surface)
    }

    fn fill_again(&mut self, covers: &[Place]) -> Result<Option<Surface>, EmulatorError> {
        let Some(last) = self.shown.clone() else {
            self.covers = covers.to_vec();
            return Ok(None);
        };
        let surface = self.free();
        let before = std::mem::take(&mut self.covered);
        let pixels = locked(&last.0, |pixels, _| pixels.to_vec())?;
        locked(&surface.0, |target, step| {
            target.copy_from_slice(&pixels);
            before
                .iter()
                .for_each(|covered| covered.uncover(target, step));
        })?;
        self.paint(&surface, covers)?;
        Ok(Some(surface))
    }

    fn paint(&mut self, surface: &Surface, covers: &[Place]) -> Result<(), EmulatorError> {
        self.covered.clear();
        if !covers.is_empty() {
            let size = (self.size.0 as usize, self.size.1 as usize);
            self.covered = locked(&surface.0, |pixels, step| {
                (covers.iter())
                    .filter_map(|cover| Covered::paint(pixels, step, size, cover))
                    .collect()
            })?;
        }
        self.covers = covers.to_vec();
        self.shown = Some(surface.clone());
        Ok(())
    }

    /// A surface that nobody looks at.
    fn free(&mut self) -> Surface {
        // If the system still uses all of them, one picture could be torn. That
        // is better than a picture that does not appear.
        let free = (0..SURFACES)
            .map(|step| (self.next + step) % SURFACES)
            .find(|&index| !self.surfaces[index].0.is_in_use())
            .unwrap_or(self.next);
        self.next = (free + 1) % SURFACES;
        self.surfaces[free].clone()
    }
}

/// A part of the picture that was painted over with the colour around it.
struct Covered {
    left: usize,
    top: usize,
    width: usize,
    /// The rows from before, one after the other.
    before: Vec<u8>,
}

impl Covered {
    /// Does nothing unless one colour goes all around. It is no part of a title
    /// bar then, such as when a window has just moved.
    fn paint(
        pixels: &mut [u8],
        step: usize,
        (width, height): (usize, usize),
        place: &Place,
    ) -> Option<Self> {
        let at = |part: f64, whole: usize| (part * whole as f64).round() as usize;
        let (left, top) = (at(place.x, width), at(place.y, height));
        let right = at(place.x + place.width, width).min(width);
        let bottom = at(place.y + place.height, height).min(height);
        if right < left + 3 || bottom < top + 3 {
            return None;
        }
        let start = |x: usize, y: usize| y * step + x * 4;
        let colour: [u8; 4] = pixels[start(right - 1, top)..][..4].try_into().ok()?;
        let is_same = |x: usize, y: usize| {
            (pixels[start(x, y)..][..4].iter().zip(colour))
                .all(|(one, other)| one.abs_diff(other) <= LIKE)
        };
        let around = (left..right).all(|x| is_same(x, top) && is_same(x, bottom - 1))
            && (top..bottom).all(|y| is_same(left, y) && is_same(right - 1, y));
        if !around {
            return None;
        }
        let width = right - left;
        let mut before = Vec::with_capacity(width * 4 * (bottom - top));
        for y in top..bottom {
            let row = &mut pixels[start(left, y)..][..width * 4];
            before.extend_from_slice(row);
            row.as_chunks_mut::<4>().0.fill(colour);
        }
        Some(Self {
            left,
            top,
            width,
            before,
        })
    }

    fn uncover(&self, pixels: &mut [u8], step: usize) {
        for (index, row) in self.before.chunks(self.width * 4).enumerate() {
            let start = (self.top + index) * step + self.left * 4;
            pixels[start..][..row.len()].copy_from_slice(row);
        }
    }
}

/// Works on the pixels of a surface and the length of its rows.
fn locked<T>(
    surface: &IOSurfaceRef,
    work: impl FnOnce(&mut [u8], usize) -> T,
) -> Result<T, EmulatorError> {
    let options = IOSurfaceLockOptions::empty();
    let step = surface.bytes_per_row();
    // SAFETY: the surface is locked meanwhile, and holds its height times `step`
    // bytes.
    unsafe {
        if surface.lock(options, std::ptr::null_mut()) != 0 {
            return Err(failed("the picture's memory is locked"));
        }
        let start: NonNull<u8> = surface.base_address().cast();
        let pixels = std::slice::from_raw_parts_mut(start.as_ptr(), step * surface.height());
        let done = work(pixels, step);
        surface.unlock(options, std::ptr::null_mut());
        Ok(done)
    }
}

async fn put_on_show<R: Runtime>(
    window: &WebviewWindow<R>,
    surface: Surface,
) -> Result<(), EmulatorError> {
    on_main(window, move || {
        PICTURE.with_borrow(|picture| {
            let Some(layer) = picture.as_ref().and_then(|picture| picture.view.layer()) else {
                return;
            };
            let contents = surface.as_contents();
            still(|| unsafe { layer.setContents(Some(contents)) });
        });
    })
    .await
}

fn new_surface((width, height): (u32, u32)) -> Option<Surface> {
    let number = |value: i32| CFNumber::new_i32(value);
    // SAFETY: these keys belong to IOSurface and take numbers.
    unsafe {
        let keys: [&CFString; 4] = [
            kIOSurfaceWidth,
            kIOSurfaceHeight,
            kIOSurfaceBytesPerElement,
            kIOSurfacePixelFormat,
        ];
        let values = [
            number(width as i32),
            number(height as i32),
            number(4),
            number(BGRA),
        ];
        let values: Vec<&CFNumber> = values.iter().map(|value| &**value).collect();
        let properties = CFDictionary::from_slices(&keys, &values);
        let surface = IOSurfaceRef::new(properties.as_opaque())?;
        // The colours look the same as in a canvas.
        if let Some(space) = CGColorSpace::with_name(Some(kCGColorSpaceSRGB))
            && let Some(space) = space.property_list()
        {
            let space: &CFType = &space;
            surface.set_value(kIOSurfaceColorSpace, space);
        }
        Some(Surface(surface))
    }
}

fn copy(frame: &Frame, surface: &IOSurfaceRef) -> Result<(), EmulatorError> {
    let row = frame.width as usize * 4;
    let step = surface.bytes_per_row();
    let height = frame.height as usize;
    if frame.picture().len() != row * height || step < row || surface.height() != height {
        return Err(failed("the picture has another size"));
    }
    locked(surface, |target, step| {
        for (from, to) in frame
            .picture()
            .chunks_exact(row)
            .zip(target.chunks_mut(step))
        {
            let (from, _) = from.as_chunks::<4>();
            let (to, _) = to.as_chunks_mut::<4>();
            for (&[red, green, blue, _], to) in from.iter().zip(to) {
                *to = [blue, green, red, 255];
            }
        }
    })
}

/// Puts the picture at this place of the page, or takes it away.
pub async fn place<R: Runtime>(
    window: &WebviewWindow<R>,
    place: Option<Place>,
) -> Result<(), EmulatorError> {
    let (sender, receiver) = oneshot::channel();
    window
        .with_webview(move |webview| {
            // SAFETY: Tauri hands out its web view, on the main thread.
            let page = unsafe { &*webview.inner().cast::<NSView>() };
            sender.send(put(page, place)).ok();
        })
        .map_err(|error| failed(&error.to_string()))?;
    receiver
        .await
        .map_err(|_| failed("the window is closing"))?
        .ok_or_else(|| failed("the page is in no window"))
}

fn put(page: &NSView, place: Option<Place>) -> Option<()> {
    PICTURE.with_borrow_mut(|slot| {
        let Some(place) = place else {
            if let Some(picture) = slot.take() {
                picture.view.removeFromSuperview();
            }
            return Some(());
        };
        // SAFETY: a view and its window live on the main thread, where this is.
        let parent = unsafe { page.superview() }?;
        // The window may be a new one.
        let is_here = |picture: &Picture| {
            // SAFETY: as above.
            unsafe { picture.view.superview() }.is_some_and(|now| now == parent)
        };
        if !slot.as_ref().is_some_and(is_here) {
            *slot = Some(Picture::behind(page, &parent)?);
        }
        let picture = slot.as_ref()?;
        still(|| {
            picture.move_to(place);
            parent.layoutSubtreeIfNeeded();
        });
        Some(())
    })
}

/// The view with the picture, and what holds it at its place.
struct Picture {
    view: Retained<NSView>,
    left: Retained<NSLayoutConstraint>,
    top: Retained<NSLayoutConstraint>,
    width: Retained<NSLayoutConstraint>,
    height: Retained<NSLayoutConstraint>,
}

impl Picture {
    fn behind(page: &NSView, parent: &NSView) -> Option<Self> {
        let view = NSView::initWithFrame(NSView::alloc(MainThreadMarker::new()?), NSRect::ZERO);
        view.setWantsLayer(true);
        let layer = view.layer()?;
        // SAFETY: the constant belongs to the system.
        layer.setContentsGravity(unsafe { kCAGravityResize });
        // Nothing behind it has to be drawn.
        layer.setOpaque(true);
        // Below everything, also below the glass of the dock.
        parent.addSubview_positioned_relativeTo(&view, NSWindowOrderingMode::Below, None);

        // The page would cover the picture with its background. Tauri does the
        // same for a window with a colour.
        let no = NSNumber::numberWithBool(false);
        // SAFETY: WKWebView has this property.
        unsafe {
            let _: () = msg_send![page, setValue: &*no, forKey: ns_string!("drawsBackground")];
        }

        // The title bar lies over the page's view, and the page begins below
        // it. macOS moves the page when the title bar comes and goes in full
        // screen and does not tell the page, so the picture holds on to it.
        view.setTranslatesAutoresizingMaskIntoConstraints(false);
        let visible = page.safeAreaLayoutGuide();
        let picture = Self {
            left: (view.leftAnchor()).constraintEqualToAnchor_constant(&visible.leftAnchor(), 0.0),
            top: (view.topAnchor()).constraintEqualToAnchor_constant(&visible.topAnchor(), 0.0),
            width: view.widthAnchor().constraintEqualToConstant(0.0),
            height: view.heightAnchor().constraintEqualToConstant(0.0),
            view,
        };
        for rule in [&picture.left, &picture.top, &picture.width, &picture.height] {
            rule.setActive(true);
        }
        Some(picture)
    }

    fn move_to(&self, place: Place) {
        self.left.setConstant(place.x);
        self.top.setConstant(place.y);
        self.width.setConstant(place.width);
        self.height.setConstant(place.height);
    }
}

/// Changes a layer at once instead of fading.
fn still(change: impl FnOnce()) {
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    change();
    CATransaction::commit();
}

async fn on_main<R: Runtime>(
    window: &WebviewWindow<R>,
    work: impl FnOnce() + Send + 'static,
) -> Result<(), EmulatorError> {
    let (sender, receiver) = oneshot::channel();
    window
        .run_on_main_thread(move || {
            work();
            sender.send(()).ok();
        })
        .map_err(|error| failed(&error.to_string()))?;
    receiver.await.map_err(|_| failed("the window is closing"))
}

fn failed(reason: &str) -> EmulatorError {
    EmulatorError::Window(reason.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::input::Rotation;

    fn frame(width: u32, height: u32) -> Frame {
        let pixels = (0..width * height)
            .flat_map(|pixel| [pixel as u8, 2, 3, 0])
            .collect();
        Frame {
            width,
            height,
            rotation: Rotation::Portrait,
            sequence: 1,
            pixels,
            skipped: 0,
        }
    }

    #[test]
    fn a_surface_holds_the_picture_in_the_order_of_the_graphics_chip() {
        let mut pictures = Pictures::default();
        // The system makes the rows of such a width longer.
        let surface = pictures.fill(&frame(5, 3), &[]).unwrap().0;
        let step = surface.bytes_per_row();
        let start = surface.base_address().cast::<u8>();
        // SAFETY: the surface is this large and nobody writes to it now.
        let bytes = unsafe { std::slice::from_raw_parts(start.as_ptr(), step * 3) };
        assert_eq!(bytes[..4], [3, 2, 0, 255]);
        assert_eq!(bytes[2 * step + 16..][..4], [3, 2, 14, 255]);
    }

    #[test]
    fn what_lies_above_and_below_the_picture_is_left_out() {
        let mut frame = frame(4, 8);
        frame.keep_middle(4, 8);
        let surface = Pictures::default().fill(&frame, &[]).unwrap().0;
        assert_eq!(surface.height(), 4);
        let start = surface.base_address().cast::<u8>();
        // SAFETY: as above.
        let first = unsafe { std::slice::from_raw_parts(start.as_ptr(), 4) };
        assert_eq!(first, [3, 2, 8, 255]);
    }

    #[test]
    fn an_arrow_is_covered_and_comes_back() {
        let part = |x, y, width, height| Place {
            x: x / 20.0,
            y: y / 20.0,
            width: width / 20.0,
            height: height / 20.0,
        };
        let mut frame = frame(20, 20);
        frame.pixels = [9, 9, 9, 255].repeat(400);
        frame.pixels[(6 * 20 + 6) * 4] = 200;
        let red = |surface: &Surface| {
            locked(&surface.0, |pixels, step| pixels[6 * step + 6 * 4 + 2]).unwrap()
        };
        let mut pictures = Pictures::default();
        let arrow = part(4.0, 4.0, 5.0, 5.0);
        assert_eq!(red(&pictures.fill(&frame, &[arrow]).unwrap()), 9);
        // Without a new picture of Android.
        assert_eq!(red(&pictures.fill_again(&[]).unwrap().unwrap()), 200);
        assert_eq!(red(&pictures.fill_again(&[arrow]).unwrap().unwrap()), 9);
        // Something else goes through its edge, or it lies outside.
        for other in [part(6.0, 4.0, 5.0, 5.0), part(19.0, 25.0, 5.0, 5.0)] {
            assert_eq!(red(&pictures.fill(&frame, &[other]).unwrap()), 200);
        }
    }

    #[test]
    fn each_picture_gets_another_surface_and_a_wrong_size_is_refused() {
        let mut pictures = Pictures::default();
        let first = pictures.fill(&frame(4, 4), &[]).unwrap().0;
        let second = pictures.fill(&frame(4, 4), &[]).unwrap().0;
        assert_ne!(first.id(), second.id());
        assert_eq!(pictures.fill(&frame(8, 2), &[]).unwrap().0.width(), 8);

        let mut broken = frame(4, 4);
        broken.pixels.pop();
        assert!(pictures.fill(&broken, &[]).is_err());
    }
}
