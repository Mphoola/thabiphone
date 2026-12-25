//! ThabiPhone's two windows. The phone shows Android and nothing else. The
//! manager has the devices, apps, images and settings. Either one can be open
//! alone, and ThabiPhone quits with the last.

use std::sync::{Mutex, MutexGuard, PoisonError};

use tauri::webview::{Color, PageLoadEvent};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Runtime, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::config::Theme;
use crate::core::AppState;
use crate::device::{DeviceId, profile};
use crate::errors::EmulatorError;
use crate::platform;

/// The names must match `capabilities/default.json`.
pub const MANAGER: &str = "main";
pub const PHONE: &str = "phone";
/// Tells the phone's page to show another device.
const SHOW: &str = "show-device";
/// Tells the phone's page to take the app that a launcher asked for.
const OPEN_APP: &str = "open-app";

/// What lies beside a phone's picture, as in `ScreenToolbar.vue`, and above the
/// picture of a desktop, as in `DesktopBar.vue`.
const TOOLBAR: Size = Size {
    width: 48.0,
    height: 0.0,
};
const DESKTOP_BAR: Size = Size {
    width: 0.0,
    height: 44.0,
};
/// The mini window has nothing beside the picture.
const NO_BAR: Size = Size {
    width: 0.0,
    height: 0.0,
};
/// The long side of the picture in a new mini window.
const MINI: f64 = 400.0;
/// Of the mini window, on both sides, because Android can turn meanwhile.
const MINI_SMALLEST: f64 = 120.0;
/// Between a new mini window and the edges of the computer's screen.
const MINI_GAP: f64 = 16.0;
/// Every phone is 9:16.
const SHORT_BY_LONG: f64 = 9.0 / 16.0;
/// How much of the computer's screen a new phone window takes.
const FIRST_SHARE: f64 = 0.85;
/// The same for the width of a desktop. A larger page takes more memory.
const DESKTOP_SHARE: f64 = 0.65;
const SMALLEST: Size = Size {
    width: 252.0,
    height: 448.0,
};

#[derive(Debug, Clone, Copy, PartialEq)]
struct Size {
    width: f64,
    height: f64,
}

/// The size of Android's picture in the window after the last change, which
/// shows afterwards which side the person dragged.
#[derive(Default)]
pub struct PhoneShape {
    last: Mutex<Option<Size>>,
    /// There while the window is the mini window.
    mini: Mutex<Option<Mini>>,
}

/// What the mini window goes back to, and the shape that it keeps.
#[derive(Debug, Clone, Copy)]
struct Mini {
    size: Size,
    place: LogicalPosition<f64>,
    picture: Option<Size>,
    short_by_long: f64,
}

impl PhoneShape {
    fn last(&self) -> Option<Size> {
        *self.last.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn mini(&self) -> MutexGuard<'_, Option<Mini>> {
        self.mini.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub fn open_manager<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(MANAGER) {
        return focus(&window);
    }
    build(app, MANAGER, "index.html", |window| {
        window.inner_size(960.0, 640.0).min_inner_size(720.0, 480.0)
    })
}

/// The ground of the start screen, as in `SplashScreen.vue`.
const DUSK: Color = Color(43, 45, 58, 255);

/// Shows the device in the phone window. `start` also starts it.
pub fn open_phone<R: Runtime>(app: &AppHandle<R>, id: &DeviceId, start: bool) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(PHONE) {
        app.emit_to(PHONE, SHOW, id)?;
        return focus(&window);
    }
    let start = if start { "?start" } else { "" };
    let desktop = app.state::<AppState>().is_desktop(id).unwrap_or(false);
    build_phone(
        app,
        &format!("index.html#/devices/{}{start}", id.0),
        desktop,
    )
}

/// Lets the phone's page open an app. An open window keeps its phone, and
/// otherwise `id` starts.
pub fn ask_phone<R: Runtime>(app: &AppHandle<R>, id: &DeviceId) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(PHONE) {
        app.emit_to(PHONE, OPEN_APP, ())?;
        return focus(&window);
    }
    open_phone(app, id, true)
}

/// The phone window without a phone. Its page creates one or shows what is
/// missing.
pub fn open_first_phone<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    build_phone(app, "index.html#/first-phone", false)
}

/// Of the desktop inside Android, so that it fills the whole screen below the bar.
pub fn desktop_height() -> u32 {
    match platform::full_screen_area() {
        Some((width, height)) => profile::desktop_height(width, height - DESKTOP_BAR.height),
        None => profile::DESKTOP_HEIGHT,
    }
}

fn short_by_long<R: Runtime>(app: &AppHandle<R>, desktop: bool) -> f64 {
    if desktop {
        f64::from(app.state::<AppState>().desktop_height()) / f64::from(profile::DESKTOP_WIDTH)
    } else {
        SHORT_BY_LONG
    }
}

fn bar(desktop: bool) -> Size {
    if desktop { DESKTOP_BAR } else { TOOLBAR }
}

fn build_phone<R: Runtime>(app: &AppHandle<R>, address: &str, desktop: bool) -> tauri::Result<()> {
    let bar = bar(desktop);
    let room = match app.primary_monitor()? {
        Some(monitor) => {
            let area = monitor
                .work_area()
                .size
                .to_logical::<f64>(monitor.scale_factor());
            // A phone's height decides, and a desktop's width.
            let share = if desktop { DESKTOP_SHARE } else { 1.0 };
            Size {
                width: area.width * share - bar.width,
                height: area.height * FIRST_SHARE - bar.height,
            }
        }
        None => Size {
            width: 960.0,
            height: 640.0,
        },
    };
    let picture = shaped(room, None, desktop, short_by_long(app, desktop), room);
    remember(app, picture);
    *app.state::<PhoneShape>().mini() = None;
    let least = smallest(bar);
    build(app, PHONE, address, |window| {
        window
            .inner_size(picture.width + bar.width, picture.height + bar.height)
            .min_inner_size(least.width, least.height)
            // Seen until the page draws. White would flash before the photo.
            .background_color(DUSK)
    })
}

/// A phone can be turned, so its short side counts twice.
fn smallest(bar: Size) -> Size {
    Size {
        width: SMALLEST.width + bar.width,
        height: SMALLEST.width + bar.height,
    }
}

/// Makes the phone's window small and keeps it above all others. The title bar
/// stays, because it moves the window: the picture belongs to Android.
pub fn enter_mini<R: Runtime>(
    window: &WebviewWindow<R>,
    turned: bool,
    short_by_long: f64,
    page_height: f64,
) -> tauri::Result<()> {
    let state = window.state::<PhoneShape>();
    if window.label() != PHONE || state.mini().is_some() {
        return Ok(());
    }
    let Some(monitor) = window.current_monitor()? else {
        return Ok(());
    };
    let scale = window.scale_factor()?;
    let inner = window.inner_size()?.to_logical::<f64>(scale);
    let outer = window.outer_size()?.to_logical::<f64>(scale);
    let title_bar = (outer.height - page_height).max(0.0);
    let counted = (inner.height - page_height).max(0.0);
    let mini = Mini {
        size: Size {
            width: inner.width,
            height: inner.height,
        },
        place: window.outer_position()?.to_logical(scale),
        picture: state.last(),
        short_by_long: short_by_long.clamp(0.3, 1.0),
    };
    let picture = mini_picture(turned, mini.short_by_long);
    *state.mini() = Some(mini);
    remember(window.app_handle(), picture);

    window.set_min_size(Some(LogicalSize::new(MINI_SMALLEST, MINI_SMALLEST)))?;
    window.set_maximizable(false)?;
    window.set_always_on_top(true)?;
    window.set_size(LogicalSize::new(picture.width, picture.height + counted))?;
    // The lower right corner, where it covers the least.
    let area = monitor.work_area();
    let size = area.size.to_logical::<f64>(scale);
    let corner = area.position.to_logical::<f64>(scale);
    window.set_position(LogicalPosition::new(
        corner.x + size.width - picture.width - MINI_GAP,
        corner.y + size.height - picture.height - title_bar - MINI_GAP,
    ))
}

/// Gives the window the size and the place from before.
pub fn leave_mini<R: Runtime>(window: &WebviewWindow<R>, desktop: bool) -> tauri::Result<()> {
    let state = window.state::<PhoneShape>();
    let Some(mini) = state.mini().take() else {
        return Ok(());
    };
    *state.last.lock().unwrap_or_else(PoisonError::into_inner) = mini.picture;
    window.set_always_on_top(false)?;
    window.set_maximizable(true)?;
    window.set_size(LogicalSize::new(mini.size.width, mini.size.height))?;
    window.set_position(mini.place)?;
    let least = smallest(bar(desktop));
    window.set_min_size(Some(LogicalSize::new(least.width, least.height)))
}

fn mini_picture(turned: bool, short_by_long: f64) -> Size {
    let short = (MINI * short_by_long).round();
    let (width, height) = if turned { (MINI, short) } else { (short, MINI) };
    Size { width, height }
}

/// Gives the phone window the shape of the screen again, after Android turned
/// or the person dragged an edge. `page_height` comes from the page, because
/// newer versions of macOS count the title bar as a part of the window's inside.
pub fn shape_phone<R: Runtime>(
    window: &WebviewWindow<R>,
    turned: bool,
    desktop: bool,
    page_height: f64,
) -> tauri::Result<()> {
    let shape = window.state::<PhoneShape>();
    let mini = shape.mini().map(|mini| mini.short_by_long);
    let bar = if mini.is_some() { NO_BAR } else { bar(desktop) };
    if window.label() != PHONE || window.is_fullscreen()? || window.is_maximized()? {
        return Ok(());
    }
    let Some(monitor) = window.current_monitor()? else {
        return Ok(());
    };
    let scale = window.scale_factor()?;
    let inner = window.inner_size()?.to_logical::<f64>(scale);
    let outer = window.outer_size()?.to_logical::<f64>(scale);
    let area = monitor.work_area();
    let area_size = area.size.to_logical::<f64>(scale);
    let title_bar = (outer.height - page_height).max(0.0);
    let counted = (inner.height - page_height).max(0.0);

    let now = Size {
        width: inner.width - bar.width,
        height: page_height - bar.height,
    };
    let limit = Size {
        width: area_size.width - bar.width,
        height: area_size.height - title_bar - bar.height,
    };
    let last = shape.last();
    let share = mini.unwrap_or_else(|| short_by_long(window.app_handle(), desktop));
    let next = shaped(now, last, turned, share, limit);
    remember(window.app_handle(), next);
    if (next.width - now.width).abs() < 1.0 && (next.height - now.height).abs() < 1.0 {
        return Ok(());
    }
    let size = LogicalSize::new(next.width + bar.width, next.height + bar.height + counted);
    window.set_size(size)?;

    // Android turns around the middle of the window, which must not reach beyond
    // the edge of the computer's screen.
    let mut place = window.outer_position()?.to_logical::<f64>(scale);
    if last.is_some_and(|last| (last.width > last.height) != turned) {
        place.x += (inner.width - size.width) / 2.0;
        place.y += (inner.height - size.height) / 2.0;
    }
    let corner = area.position.to_logical::<f64>(scale);
    let x = place
        .x
        .min(corner.x + area_size.width - size.width)
        .max(corner.x);
    let y = place
        .y
        .min(corner.y + area_size.height - size.height - title_bar + counted)
        .max(corner.y);
    let before = window.outer_position()?.to_logical::<f64>(scale);
    if (x, y) != (before.x, before.y) {
        window.set_position(LogicalPosition::new(x, y))?;
    }
    Ok(())
}

/// The size of the picture that fits what the person or Android did.
fn shaped(now: Size, last: Option<Size>, turned: bool, short_by_long: f64, limit: Size) -> Size {
    let ratio = if turned {
        1.0 / short_by_long
    } else {
        short_by_long
    };
    let was_turned = |size: Size| size.width > size.height;
    let from_width = Size {
        width: now.width,
        height: now.width / ratio,
    };
    let from_height = Size {
        width: now.height * ratio,
        height: now.height,
    };
    let mut next = match last {
        // The long side stays as long when Android turns.
        Some(last) if was_turned(last) != turned => {
            let long = last.width.max(last.height);
            let short = long * short_by_long;
            if turned {
                Size {
                    width: long,
                    height: short,
                }
            } else {
                Size {
                    width: short,
                    height: long,
                }
            }
        }
        // The other side follows the one that was dragged further.
        Some(last) => {
            let wider = (now.width / last.width - 1.0).abs();
            let higher = (now.height / last.height - 1.0).abs();
            if wider > higher {
                from_width
            } else {
                from_height
            }
        }
        None => from_height,
    };
    let fit = (limit.width / next.width).min(limit.height / next.height);
    if fit < 1.0 {
        next = Size {
            width: next.width * fit,
            height: next.height * fit,
        };
    }
    Size {
        width: next.width.round(),
        height: next.height.round(),
    }
}

fn remember<R: Runtime>(app: &AppHandle<R>, size: Size) {
    let shape = app.state::<PhoneShape>();
    *shape.last.lock().unwrap_or_else(PoisonError::into_inner) = Some(size);
}

fn focus<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<()> {
    window.unminimize()?;
    window.set_focus()
}

/// The phone's own bar is dark in every look, and a light title bar above it
/// hides its buttons while another window is in front.
pub fn theme_of(label: &str, theme: Theme) -> Option<tauri::Theme> {
    if label == PHONE {
        Some(tauri::Theme::Dark)
    } else {
        theme.for_window()
    }
}

/// Each window has the saved theme from the start and stays hidden until its
/// page has loaded, which avoids a blank flash.
fn build<R: Runtime>(
    app: &AppHandle<R>,
    label: &str,
    address: &str,
    shape: impl for<'a> FnOnce(
        WebviewWindowBuilder<'a, R, AppHandle<R>>,
    ) -> WebviewWindowBuilder<'a, R, AppHandle<R>>,
) -> tauri::Result<()> {
    // A settings failure is shown in the interface, which asks for them again.
    let settings = app.state::<AppState>().settings().unwrap_or_default();
    let window = WebviewWindowBuilder::new(app, label, WebviewUrl::App(address.into()))
        .title(&app.package_info().name)
        .theme(theme_of(label, settings.theme))
        .center()
        .visible(false)
        .on_page_load(|window, page| {
            if page.event() == PageLoadEvent::Finished
                && let Err(error) = window.show()
            {
                tracing::error!(%error, "window could not be shown");
            }
        });
    shape(window).build()?;
    Ok(())
}

pub fn problem(error: tauri::Error) -> EmulatorError {
    EmulatorError::Window(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_phone_has_a_dark_title_bar_in_every_look() {
        for theme in [Theme::System, Theme::Light, Theme::Dark] {
            assert_eq!(theme_of(PHONE, theme), Some(tauri::Theme::Dark));
            assert_eq!(theme_of(MANAGER, theme), theme.for_window());
        }
    }

    const ROOM: Size = Size {
        width: 1400.0,
        height: 800.0,
    };

    fn size(width: f64, height: f64) -> Size {
        Size { width, height }
    }

    #[test]
    fn a_new_window_is_as_high_as_it_may_be() {
        assert_eq!(
            shaped(size(1400.0, 640.0), None, false, SHORT_BY_LONG, ROOM),
            size(360.0, 640.0)
        );
    }

    #[test]
    fn the_other_side_follows_the_dragged_one() {
        let last = Some(size(360.0, 640.0));
        assert_eq!(
            shaped(size(405.0, 640.0), last, false, SHORT_BY_LONG, ROOM),
            size(405.0, 720.0)
        );
        assert_eq!(
            shaped(size(360.0, 480.0), last, false, SHORT_BY_LONG, ROOM),
            size(270.0, 480.0)
        );
        assert_eq!(
            shaped(size(360.0, 640.0), last, false, SHORT_BY_LONG, ROOM),
            size(360.0, 640.0)
        );
    }

    #[test]
    fn turning_keeps_the_long_side_and_comes_back_to_the_same_size() {
        let upright = size(360.0, 640.0);
        let turned = shaped(upright, Some(upright), true, SHORT_BY_LONG, ROOM);
        assert_eq!(turned, size(640.0, 360.0));
        assert_eq!(
            shaped(turned, Some(turned), false, SHORT_BY_LONG, ROOM),
            upright
        );
    }

    #[test]
    fn it_never_grows_beyond_the_screen() {
        let last = Some(size(1200.0, 675.0));
        assert_eq!(
            shaped(size(1200.0, 675.0), last, false, SHORT_BY_LONG, ROOM),
            size(450.0, 800.0)
        );
    }

    #[test]
    fn a_mini_window_keeps_the_shape_of_the_picture() {
        assert_eq!(mini_picture(false, SHORT_BY_LONG), size(225.0, 400.0));
        let wide = mini_picture(true, 0.6);
        assert_eq!(wide, size(400.0, 240.0));
        assert_eq!(
            shaped(size(500.0, 240.0), Some(wide), true, 0.6, ROOM),
            size(500.0, 300.0)
        );
    }

    #[test]
    fn a_desktop_keeps_the_shape_of_the_computers_screen() {
        let last = Some(size(800.0, 480.0));
        assert_eq!(
            shaped(size(1000.0, 480.0), last, true, 0.6, ROOM),
            size(1000.0, 600.0)
        );
    }
}
