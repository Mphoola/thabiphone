//! File System Events, the service of macOS that Spotlight uses too.

use std::ffi::{CStr, c_void};
use std::path::Path;
use std::ptr::{null, null_mut};

use objc2_core_foundation::CFString;
use tokio::sync::mpsc;

use crate::errors::EmulatorError;

/// Seconds in which changes are collected.
const COLLECT: f64 = 0.7;
/// From now on.
const SINCE_NOW: u64 = u64::MAX;
/// Without what this process does itself.
const IGNORE_SELF: u32 = 8;

type Callback =
    extern "C" fn(*const c_void, *mut c_void, usize, *const c_void, *const u32, *const u64);

/// FSEventStreamContext
#[repr(C)]
struct Context {
    version: isize,
    info: *mut c_void,
    retain: *const c_void,
    release: *const c_void,
    description: *const c_void,
}

#[link(name = "CoreServices", kind = "framework")]
unsafe extern "C" {
    fn FSEventStreamCreate(
        allocator: *const c_void,
        callback: Callback,
        context: *const Context,
        paths: *const c_void,
        since: u64,
        latency: f64,
        flags: u32,
    ) -> *mut c_void;
    fn FSEventStreamSetDispatchQueue(stream: *mut c_void, queue: *mut c_void);
    fn FSEventStreamStart(stream: *mut c_void) -> u8;
    fn FSEventStreamStop(stream: *mut c_void);
    fn FSEventStreamInvalidate(stream: *mut c_void);
    fn FSEventStreamRelease(stream: *mut c_void);
    fn CFArrayCreate(
        allocator: *const c_void,
        values: *const *const c_void,
        count: isize,
        callbacks: *const c_void,
    ) -> *mut c_void;
    fn CFRelease(object: *mut c_void);
}

unsafe extern "C" {
    fn dispatch_queue_create(label: *const std::ffi::c_char, kind: *const c_void) -> *mut c_void;
    fn dispatch_sync_f(queue: *mut c_void, context: *mut c_void, work: extern "C" fn(*mut c_void));
    fn dispatch_release(object: *mut c_void);
}

pub struct Watcher {
    stream: *mut c_void,
    queue: *mut c_void,
    /// What the callback gets. Freed when no callback can come any more.
    sender: *mut mpsc::Sender<()>,
}

// SAFETY: the stream may be ended from any thread, and only `drop` uses it.
unsafe impl Send for Watcher {}
unsafe impl Sync for Watcher {}

extern "C" fn changed(
    _: *const c_void,
    sender: *mut c_void,
    _: usize,
    _: *const c_void,
    _: *const u32,
    _: *const u64,
) {
    // SAFETY: `Watcher` keeps the sender as long as callbacks can come.
    let sender = unsafe { &*sender.cast::<mpsc::Sender<()>>() };
    // A full channel says already that something has changed.
    let _ = sender.try_send(());
}

extern "C" fn nothing(_: *mut c_void) {}

impl Watcher {
    pub fn new(folder: &Path) -> Result<(Self, mpsc::Receiver<()>), EmulatorError> {
        const LABEL: &CStr = c"thabiphone.shared-folder";
        let failed = || EmulatorError::Platform("macOS does not watch the folder".into());
        let path = CFString::from_str(&folder.display().to_string());
        let (sender, receiver) = mpsc::channel(1);
        let sender = Box::into_raw(Box::new(sender));
        let context = Context {
            version: 0,
            info: sender.cast(),
            retain: null(),
            release: null(),
            description: null(),
        };
        // SAFETY: `path` and the array outlive the creation, which copies them.
        // The queue and the sender live until `drop`.
        unsafe {
            let value: *const c_void = (&raw const *path).cast();
            let paths = CFArrayCreate(null(), &raw const value, 1, null());
            let stream = FSEventStreamCreate(
                null(),
                changed,
                &raw const context,
                paths,
                SINCE_NOW,
                COLLECT,
                IGNORE_SELF,
            );
            CFRelease(paths);
            if stream.is_null() {
                drop(Box::from_raw(sender));
                return Err(failed());
            }
            let queue = dispatch_queue_create(LABEL.as_ptr(), null_mut());
            FSEventStreamSetDispatchQueue(stream, queue);
            let watcher = Self {
                stream,
                queue,
                sender,
            };
            if FSEventStreamStart(stream) == 0 {
                return Err(failed());
            }
            Ok((watcher, receiver))
        }
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        // SAFETY: after the stream is invalid and the queue is empty, nothing
        // uses the sender.
        unsafe {
            FSEventStreamStop(self.stream);
            FSEventStreamInvalidate(self.stream);
            FSEventStreamRelease(self.stream);
            dispatch_sync_f(self.queue, null_mut(), nothing);
            dispatch_release(self.queue);
            drop(Box::from_raw(self.sender));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::process::Command;
    use std::time::Duration;

    use super::*;

    #[tokio::test]
    async fn what_others_change_in_the_folder_or_below_is_told() {
        let folder = tempfile::tempdir().unwrap();
        let place = folder.path().canonicalize().unwrap();
        std::fs::create_dir(place.join("below")).unwrap();
        // The service still has this one to tell.
        tokio::time::sleep(Duration::from_millis(300)).await;
        let (_watcher, mut changes) = Watcher::new(&place).unwrap();
        let mut next = async |time| {
            tokio::time::timeout(Duration::from_millis(time), changes.recv())
                .await
                .is_ok()
        };
        // Old news may still come.
        while next(1500).await {}
        Command::new("/usr/bin/touch")
            .arg(place.join("below/new.txt"))
            .status()
            .unwrap();
        assert!(next(10_000).await, "nothing was told");
    }
}
