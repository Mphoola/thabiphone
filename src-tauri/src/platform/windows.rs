//! Windows: Windows Hypervisor Platform (WHPX).

use std::path::{Path, PathBuf};

pub const OS_NAME: &str = "Windows";
pub const HYPERVISOR: &str = "Windows Hypervisor Platform (WHPX)";

/// Not checked yet, so the answer is "unknown" and not a guess. The check
/// belongs to the Windows work that follows the macOS release.
pub fn hypervisor_available() -> Option<bool> {
    None
}

/// Where Android Studio installs the SDK.
pub fn default_android_sdk() -> Option<PathBuf> {
    Some(local_app_data()?.join("Android").join("Sdk"))
}

/// Where running Android emulators describe themselves.
pub fn emulator_discovery_folder() -> Option<PathBuf> {
    Some(local_app_data()?.join("Temp").join("avd").join("running"))
}

/// The resident size is used here. It has not been checked on Windows yet.
pub fn memory_of(_: u32) -> Option<u64> {
    None
}

pub fn memory_of_engine(_: u32) -> Option<u64> {
    None
}

/// WebView2 is not looked for yet.
pub fn draws_window_of(_: u32, _: &str, _: u32) -> bool {
    false
}

/// The usual question is enough: Windows counts nothing that it would first
/// have to delete.
pub fn free_space_now(_: &Path) -> Option<u64> {
    None
}

/// Not measured on Windows yet.
pub fn full_screen_area() -> Option<(f64, f64)> {
    None
}

fn local_app_data() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
}
