//! Apple's UserNotifications. The framework is loaded when it is needed, so its
//! classes are called by their names.

use std::ffi::{CStr, c_int, c_void};
use std::ptr::null;
use std::sync::{Mutex, OnceLock, PoisonError};

use objc2::encode::{Encoding, RefEncode};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, Sel};
use objc2::{class, msg_send, sel};
use objc2_foundation::NSString;
use tokio::sync::oneshot;

use crate::errors::EmulatorError;

const FRAMEWORK: &CStr =
    c"/System/Library/Frameworks/UserNotifications.framework/UserNotifications";
/// `UNAuthorizationOptionAlert`. Android plays its own sound already.
const ALERT: usize = 1 << 2;
const REFUSED: &str = "macOS does not let ThabiPhone show notifications. Allow it in System Settings, under Notifications.";

/// A function that Apple calls back, as its compiler lays it out.
#[repr(C)]
struct Block {
    class: *const c_void,
    flags: c_int,
    reserved: c_int,
    call: extern "C-unwind" fn(*mut Block, Bool, *mut AnyObject),
    description: &'static Description,
}

#[repr(C)]
struct Description {
    reserved: usize,
    size: usize,
}

// SAFETY: this is what stands for a block in the signature of a method.
unsafe impl RefEncode for Block {
    const ENCODING_REF: Encoding = Encoding::Block;
}
// SAFETY: the only one that ThabiPhone makes holds nothing and never changes.
unsafe impl Sync for Block {}

unsafe extern "C" {
    static _NSConcreteGlobalBlock: c_void;
}

/// `BLOCK_IS_GLOBAL`: nobody copies it or lets it go.
const GLOBAL: c_int = 1 << 28;
static ANSWERED: Block = Block {
    class: &raw const _NSConcreteGlobalBlock,
    flags: GLOBAL,
    reserved: 0,
    call: answered,
    description: &Description {
        reserved: 0,
        size: size_of::<Block>(),
    },
};
/// Waits for the person's answer to macOS.
static ANSWER: Mutex<Option<oneshot::Sender<bool>>> = Mutex::new(None);

extern "C-unwind" fn answered(_: *mut Block, granted: Bool, _: *mut AnyObject) {
    let waiting = ANSWER.lock().unwrap_or_else(PoisonError::into_inner).take();
    if let Some(waiting) = waiting {
        let _ = waiting.send(granted.as_bool());
    }
}

type Click = Box<dyn Fn(String) + Send + Sync>;
static CLICKED: OnceLock<Click> = OnceLock::new();

/// `open` gets what `show` was given for the notification. Loads nothing yet.
pub fn when_clicked(open: impl Fn(String) + Send + Sync + 'static) {
    let _ = CLICKED.set(Box::new(open));
}

/// Tells macOS what to do with a click. macOS does not keep it alive itself.
struct Delegate(Retained<AnyObject>);

// SAFETY: it has no contents, and macOS calls it from any thread.
unsafe impl Send for Delegate {}
unsafe impl Sync for Delegate {}

fn delegate() -> Option<&'static Delegate> {
    static DELEGATE: OnceLock<Option<Delegate>> = OnceLock::new();
    DELEGATE
        .get_or_init(|| {
            let mut builder = ClassBuilder::new(c"ThabiPhoneNotes", class!(NSObject))?;
            // SAFETY: the signature is the one of
            // UNUserNotificationCenterDelegate, and `new` makes an object.
            unsafe {
                builder.add_method(
                    sel!(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:),
                    clicked as extern "C-unwind" fn(_, _, _, _, _),
                );
                Some(Delegate(msg_send![builder.register(), new]))
            }
        })
        .as_ref()
}

extern "C-unwind" fn clicked(
    _: *mut AnyObject,
    _: Sel,
    _: *mut AnyObject,
    response: *mut AnyObject,
    done: *mut Block,
) {
    // SAFETY: macOS gives a response, which always has these parts.
    let target: Retained<NSString> = unsafe {
        let notification: Retained<AnyObject> = msg_send![response, notification];
        let request: Retained<AnyObject> = msg_send![&notification, request];
        msg_send![&request, identifier]
    };
    if let Some(open) = CLICKED.get() {
        open(target.to_string());
    }
    // SAFETY: every block begins with the fields of `Block`, and this one takes
    // nothing but itself.
    unsafe {
        let call = std::mem::transmute::<
            extern "C-unwind" fn(*mut Block, Bool, *mut AnyObject),
            extern "C-unwind" fn(*mut Block),
        >((*done).call);
        call(done);
    }
}

fn center() -> Result<Retained<AnyObject>, EmulatorError> {
    // SAFETY: the messages and results are those of Apple's headers. Loading a
    // framework of macOS has no other effect.
    unsafe {
        // macOS ends a program that asks for it without being an app, such as a
        // test or `tauri dev`.
        let bundle: Retained<AnyObject> = msg_send![class!(NSBundle), mainBundle];
        let path: Retained<NSString> = msg_send![&bundle, bundlePath];
        if !path.to_string().ends_with(".app") {
            return Err(EmulatorError::Notifications(
                "Notifications work only in the installed ThabiPhone.",
            ));
        }
        if libc::dlopen(FRAMEWORK.as_ptr(), libc::RTLD_LAZY as c_int).is_null() {
            return Err(missing());
        }
        let center: Retained<AnyObject> = msg_send![
            named(c"UNUserNotificationCenter")?,
            currentNotificationCenter
        ];
        let delegate = delegate().ok_or_else(missing)?;
        let _: () = msg_send![&center, setDelegate: &*delegate.0];
        Ok(center)
    }
}

fn named(name: &CStr) -> Result<&'static AnyClass, EmulatorError> {
    AnyClass::get(name).ok_or_else(missing)
}

fn missing() -> EmulatorError {
    EmulatorError::Notifications("This macOS lacks the part for notifications.")
}

/// macOS asks the person the first time, and remembers the answer.
pub async fn allow() -> Result<(), EmulatorError> {
    match ask()?.await {
        Ok(true) => Ok(()),
        _ => Err(EmulatorError::Notifications(REFUSED)),
    }
}

fn ask() -> Result<oneshot::Receiver<bool>, EmulatorError> {
    autoreleasepool(|_| {
        let center = center()?;
        let (sender, answer) = oneshot::channel();
        *ANSWER.lock().unwrap_or_else(PoisonError::into_inner) = Some(sender);
        let answered = &raw const ANSWERED;
        // SAFETY: as in Apple's headers. The block lives as long as ThabiPhone.
        let _: () = unsafe {
            msg_send![&center, requestAuthorizationWithOptions: ALERT, completionHandler: answered]
        };
        Ok(answer)
    })
}

/// A later one with the same `target` takes the place of the one before.
/// macOS shows none while ThabiPhone is in front, where Android does it itself.
pub fn show(target: &str, app: &str, title: &str, text: &str) -> Result<(), EmulatorError> {
    autoreleasepool(|_| {
        let center = center()?;
        let words = NSString::from_str;
        // SAFETY: as in Apple's headers, and nothing is missing that has to be there.
        unsafe {
            let content: Retained<AnyObject> =
                msg_send![named(c"UNMutableNotificationContent")?, new];
            let _: () = msg_send![&content, setTitle: &*words(app)];
            let _: () = msg_send![&content, setSubtitle: &*words(title)];
            let _: () = msg_send![&content, setBody: &*words(text)];
            let request: Retained<AnyObject> = msg_send![
                named(c"UNNotificationRequest")?,
                requestWithIdentifier: &*words(target),
                content: &*content,
                trigger: null::<AnyObject>()
            ];
            let _: () = msg_send![
                &center,
                addNotificationRequest: &*request,
                withCompletionHandler: null::<Block>()
            ];
        }
        Ok(())
    })
}

/// Takes away what is still in macOS's list.
pub fn clear() {
    autoreleasepool(|_| {
        if let Ok(center) = center() {
            // SAFETY: as in Apple's headers.
            let _: () = unsafe { msg_send![&center, removeAllDeliveredNotifications] };
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_program_that_is_no_app_gets_an_error() {
        assert_eq!(allow().await.unwrap_err().code(), "notifications");
        assert!(show("one", "Chat", "Hi", "There").is_err());
    }

    #[tokio::test]
    async fn the_answer_of_macos_arrives() {
        let (sender, answer) = oneshot::channel();
        *ANSWER.lock().unwrap() = Some(sender);
        (ANSWERED.call)(
            (&raw const ANSWERED).cast_mut(),
            Bool::YES,
            std::ptr::null_mut(),
        );
        assert!(answer.await.unwrap());
    }

    #[test]
    fn a_click_reaches_thabiphone() {
        assert!(delegate().is_some());
    }
}
