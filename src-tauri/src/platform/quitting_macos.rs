//! Lets ThabiPhone answer when macOS wants to end it from the Dock, so that
//! Android is saved with its window still alive. The window library has no
//! event for that and would let macOS end the app at once.

use std::sync::OnceLock;

use objc2::ffi::class_addMethod;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{class, msg_send, sel};

/// `NSApplicationTerminateReply`
const CANCEL: usize = 0;
const NOW: usize = 1;
/// Only an event from a logout, a restart or a shutdown gives a reason.
const REASON: u32 = u32::from_be_bytes(*b"why?");

type Ask = Box<dyn Fn() -> bool + Send + Sync>;
static MAY_END: OnceLock<Ask> = OnceLock::new();

/// `may_end` answers whether the app can end now. If not, it has to end the app
/// by itself soon. It is not asked at a logout, which would otherwise stop.
pub fn ask_before_quitting(may_end: impl Fn() -> bool + Send + Sync + 'static) {
    if MAY_END.set(Box::new(may_end)).is_err() {
        return;
    }
    // SAFETY: called on the main thread, once the app has its delegate. The
    // method has the signature that AppKit documents: it takes the app and
    // returns an unsigned integer. `class_addMethod` replaces nothing.
    let added = unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let delegate: *mut AnyObject = msg_send![app, delegate];
        match delegate.as_ref() {
            Some(delegate) => class_addMethod(
                std::ptr::from_ref::<AnyClass>(delegate.class()).cast_mut(),
                sel!(applicationShouldTerminate:),
                std::mem::transmute::<
                    extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> usize,
                    Imp,
                >(should_terminate),
                c"Q@:@".as_ptr(),
            )
            .as_bool(),
            None => false,
        }
    };
    if !added {
        tracing::warn!("macOS ends ThabiPhone without asking it first");
    }
}

extern "C-unwind" fn should_terminate(_: *mut AnyObject, _: Sel, _: *mut AnyObject) -> usize {
    match MAY_END.get() {
        Some(may_end) if !is_logout() && !may_end() => CANCEL,
        _ => NOW,
    }
}

fn is_logout() -> bool {
    // SAFETY: AppKit asks on the main thread. Each object may be missing, and
    // Objective-C answers a message to nothing with nothing.
    unsafe {
        let manager: *mut AnyObject =
            msg_send![class!(NSAppleEventManager), sharedAppleEventManager];
        let event: *mut AnyObject = msg_send![manager, currentAppleEvent];
        if event.is_null() {
            return false;
        }
        let reason: *mut AnyObject = msg_send![event, attributeDescriptorForKeyword: REASON];
        !reason.is_null()
    }
}
