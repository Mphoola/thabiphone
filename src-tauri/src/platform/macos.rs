//! macOS: Hypervisor.framework (HVF).

use objc2::MainThreadMarker;
use objc2_app_kit::NSScreen;
use std::ffi::{CString, c_int};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

pub const OS_NAME: &str = "macOS";
pub const HYPERVISOR: &str = "Hypervisor.framework (HVF)";

/// Reads `kern.hv_support`, the flag macOS provides for this question.
pub fn hypervisor_available() -> Option<bool> {
    let mut value: c_int = 0;
    let mut size = size_of::<c_int>();

    // SAFETY: the name is NUL-terminated, `value` and `size` outlive the call,
    // and `size` holds the exact size of `value`.
    let result = unsafe {
        libc::sysctlbyname(
            c"kern.hv_support".as_ptr(),
            (&raw mut value).cast(),
            &raw mut size,
            std::ptr::null_mut(),
            0,
        )
    };

    if result == 0 {
        Some(value == 1)
    } else {
        let error = std::io::Error::last_os_error();
        tracing::warn!(%error, "kern.hv_support could not be read");
        None
    }
}

/// Where Android Studio installs the SDK.
pub fn default_android_sdk() -> Option<PathBuf> {
    Some(std::env::home_dir()?.join("Library/Android/sdk"))
}

/// Where running Android emulators describe themselves.
pub fn emulator_discovery_folder() -> Option<PathBuf> {
    Some(std::env::home_dir()?.join("Library/Caches/TemporaryItems/avd/running"))
}

/// The memory that Activity Monitor shows for a process. The resident size
/// would leave out what macOS compressed or swapped.
pub fn memory_of(process: u32) -> Option<u64> {
    let mut usage = std::mem::MaybeUninit::<libc::rusage_info_v2>::zeroed();
    // SAFETY: `usage` has the layout that this flavour asks for, and outlives
    // the call.
    let result = unsafe {
        libc::proc_pid_rusage(
            process as libc::c_int,
            libc::RUSAGE_INFO_V2,
            usage.as_mut_ptr().cast(),
        )
    };
    // SAFETY: zeroes are valid numbers, and macOS has filled them in.
    (result == 0).then(|| unsafe { usage.assume_init() }.ri_phys_footprint)
}

/// For the engine, that number contains Android's memory twice: a phone with
/// 2 GB then takes 4.6 GB, although its parts add up to 2.9 GB. Apple's
/// `footprint` counts it once. It takes about 0.04 seconds.
pub fn memory_of_engine(process: u32) -> Option<u64> {
    let output = std::process::Command::new("/usr/bin/footprint")
        .args(["--noCategories", "-f", "bytes", "-p", &process.to_string()])
        .output()
        .inspect_err(|error| tracing::warn!(%error, "footprint could not start"))
        .ok()?;
    footprint(&String::from_utf8_lossy(&output.stdout))
}

pub fn use_economical_cores(process: u32, on: bool) -> std::io::Result<()> {
    let state = if on { libc::PRIO_DARWIN_BG } else { 0 };
    // SAFETY: it takes three numbers. macOS refuses processes of others.
    match unsafe { libc::setpriority(libc::PRIO_DARWIN_PROCESS, process, state) } {
        0 => Ok(()),
        _ => Err(std::io::Error::last_os_error()),
    }
}

unsafe extern "C" {
    /// Which app a helper process works for. Apple's Activity Monitor groups
    /// processes with it, but its headers leave it out.
    fn responsibility_get_pid_responsible_for_pid(process: libc::pid_t) -> libc::pid_t;
}

/// WebKit draws in processes that macOS starts, and not ThabiPhone.
pub fn draws_window_of(process: u32, name: &str, thabiphone: u32) -> bool {
    // SAFETY: it only looks a number up. An unknown one gives another number.
    let app = |pid: u32| unsafe { responsibility_get_pid_responsible_for_pid(pid as libc::pid_t) };
    name.starts_with("com.apple.WebKit") && app(process) == app(thabiphone)
}

pub fn full_screen_area() -> Option<(f64, f64)> {
    let screen = NSScreen::mainScreen(MainThreadMarker::new()?)?;
    let size = screen.frame().size;
    Some((size.width, size.height - screen.safeAreaInsets().top))
}

pub fn free_space_now(folder: &Path) -> Option<u64> {
    let path = CString::new(folder.as_os_str().as_bytes()).ok()?;
    let mut disk = std::mem::MaybeUninit::<libc::statvfs>::uninit();

    // SAFETY: `path` is NUL-terminated and `disk` has room for the answer.
    // Both outlive the call.
    if unsafe { libc::statvfs(path.as_ptr(), disk.as_mut_ptr()) } != 0 {
        let error = std::io::Error::last_os_error();
        tracing::warn!(%error, folder = %folder.display(), "free disk space could not be read");
        return None;
    }
    // SAFETY: a call that succeeded has filled `disk`.
    let disk = unsafe { disk.assume_init() };
    Some(u64::from(disk.f_bavail) * disk.f_frsize)
}

/// Finds the number in `Footprint: 2207568216 B`.
fn footprint(text: &str) -> Option<u64> {
    let (_, value) = text.split_once("Footprint: ")?;
    value.split_whitespace().next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_free_space_of_a_folder() {
        assert!(free_space_now(&std::env::temp_dir()).unwrap() > 0);
        assert_eq!(free_space_now(Path::new("/no such folder")), None);
    }

    #[test]
    fn reads_the_footprint_of_a_process() {
        assert_eq!(
            footprint("x [1]: 64-bit Footprint: 2207568216 B (16384 bytes per page)"),
            Some(2_207_568_216)
        );
        assert_eq!(footprint("no such process"), None);
        assert!(memory_of(std::process::id()).unwrap() > 1024 * 1024);
        assert!(memory_of_engine(std::process::id()).unwrap() > 1024 * 1024);
        assert_eq!(memory_of(u32::MAX - 1), None);
    }
}
