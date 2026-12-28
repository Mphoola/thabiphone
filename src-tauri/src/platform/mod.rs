//! Facts about the host computer, read from the operating system at runtime.
//!
//! Anything specific to one operating system belongs in its own file here.

pub mod awake;
pub mod glass;
pub mod notes;
pub mod picture;
#[cfg(target_os = "macos")]
#[path = "quitting_macos.rs"]
pub mod quitting;
pub mod recorder;
pub mod virtualization;
pub mod watching;

use std::path::Path;

use serde::Serialize;
use sysinfo::{Disks, System};

use crate::errors::EmulatorError;

#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod host;

#[cfg(target_os = "windows")]
#[path = "windows.rs"]
mod host;

/// Other systems are not supported, but the core still builds there so its
/// tests can run on any machine.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod host {
    pub const OS_NAME: &str = std::env::consts::OS;
    pub const HYPERVISOR: &str = "None supported";

    pub fn hypervisor_available() -> Option<bool> {
        None
    }

    pub fn default_android_sdk() -> Option<std::path::PathBuf> {
        None
    }

    pub fn emulator_discovery_folder() -> Option<std::path::PathBuf> {
        None
    }

    pub fn memory_of(_: u32) -> Option<u64> {
        None
    }

    pub fn memory_of_engine(_: u32) -> Option<u64> {
        None
    }

    pub fn use_economical_cores(_: u32, _: bool) -> std::io::Result<()> {
        Ok(())
    }

    pub fn free_space_now(_: &std::path::Path) -> Option<u64> {
        None
    }

    pub fn full_screen_area() -> Option<(f64, f64)> {
        None
    }

    pub fn draws_window_of(_: u32, _: &str, _: u32) -> bool {
        false
    }
}

/// A folder's real place, as other programs write it. Windows itself answers in
/// a longer form, which begins with `\\?\` and equals no usual path.
pub fn real_path(folder: &Path) -> std::io::Result<std::path::PathBuf> {
    let path = folder.canonicalize()?;
    #[cfg(windows)]
    if let Some(usual) = path.to_str().and_then(|path| path.strip_prefix(r"\\?\"))
        && !usual.starts_with("UNC")
    {
        return Ok(usual.into());
    }
    Ok(path)
}

/// A process with all that it starts from now on. Only Windows needs that: there
/// the engine runs in a second process, which would outlive the first.
#[cfg(not(windows))]
pub struct Family;

#[cfg(not(windows))]
impl Family {
    pub fn of(_: u32) -> Self {
        Self
    }

    pub fn end(&self) {}
}

#[cfg(windows)]
pub use host::{Family, use_hidden_console};
pub use host::{default_android_sdk, emulator_discovery_folder, hypervisor_available};

/// The memory that these processes cost this computer, where the system can
/// tell it better than their resident size does.
pub fn memory_of(process: u32) -> Option<u64> {
    host::memory_of(process)
}

/// Shows a folder in Finder, or in what the system has for it.
pub fn show_folder(folder: &std::path::Path) -> std::io::Result<()> {
    let program = if cfg!(target_os = "macos") {
        "/usr/bin/open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program)
        .arg(folder)
        .spawn()
        .map(drop)
}

/// Moves a process to the cores that need little energy, or back to all cores.
/// Takes effect at once. Systems without a way to do that ignore it.
pub fn use_economical_cores(process: u32, on: bool) -> std::io::Result<()> {
    host::use_economical_cores(process, on)
}

/// Restarts the computer as the Start menu does: an app with unsaved work can
/// still hold it back.
pub fn restart_computer() -> std::io::Result<()> {
    if !cfg!(windows) {
        return Err(std::io::ErrorKind::Unsupported.into());
    }
    std::process::Command::new("shutdown")
        .args(["/r", "/t", "0"])
        .spawn()
        .map(drop)
}

/// Counts Android's memory once.
pub fn memory_of_engine(process: u32) -> Option<u64> {
    host::memory_of_engine(process)
}

/// Whether a process called `name` draws the page of ThabiPhone's windows.
pub fn draws_window_of(process: u32, name: &str, thabiphone: u32) -> bool {
    host::draws_window_of(process, name, thabiphone)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformInfo {
    pub os_name: &'static str,
    pub os_version: String,
    pub architecture: String,
    pub chip: String,
    pub cpu_cores: usize,
    pub total_memory_bytes: u64,
    pub hypervisor: Hypervisor,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hypervisor {
    pub name: &'static str,
    /// `None` when ThabiPhone could not find out.
    pub available: Option<bool>,
    /// What the person can do when it is not available.
    pub obstacle: Option<virtualization::Obstacle>,
}

impl PlatformInfo {
    pub fn detect() -> Result<Self, EmulatorError> {
        let mut system =
            System::new().map_err(|error| EmulatorError::Platform(error.to_string()))?;
        system.refresh_memory();
        system.refresh_cpu_list(sysinfo::CpuRefreshKind::nothing());

        let total_memory_bytes = system.total_memory();
        if total_memory_bytes == 0 {
            return Err(unreadable("total memory"));
        }

        Ok(Self {
            os_name: host::OS_NAME,
            os_version: System::os_version().map_err(|_| unreadable("system version"))?,
            architecture: System::cpu_arch(),
            chip: system
                .cpus()
                .first()
                .map(|cpu| cpu.brand().trim().to_owned())
                .filter(|brand| !brand.is_empty())
                .ok_or_else(|| unreadable("processor name"))?,
            cpu_cores: System::physical_core_count().map_err(|_| unreadable("core count"))?,
            total_memory_bytes,
            hypervisor: Hypervisor {
                name: host::HYPERVISOR,
                available: host::hypervisor_available(),
                obstacle: virtualization::obstacle(),
            },
        })
    }
}

/// Free space on the disk that holds `folder`, or `None` when it is unknown.
pub fn free_space(folder: &Path) -> Option<u64> {
    let folder = real_path(folder).ok()?;
    let disks = Disks::new_with_refreshed_list().ok()?;
    disks
        .iter()
        .filter(|disk| folder.starts_with(disk.mount_point()))
        .max_by_key(|disk| disk.mount_point().components().count())
        .map(|disk| disk.available_space())
}

/// What a window in full screen gets of the main screen, without the part
/// beside the camera. Only the main thread knows it.
pub fn full_screen_area() -> Option<(f64, f64)> {
    host::full_screen_area()
}

/// The space that is free at this moment. macOS otherwise counts files that it
/// could delete first, but the engine does not wait for that.
pub fn free_space_now(folder: &Path) -> Option<u64> {
    host::free_space_now(folder).or_else(|| free_space(folder))
}

fn unreadable(what: &str) -> EmulatorError {
    EmulatorError::Platform(format!("the {what} is not available"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_plausible_values_from_this_computer() {
        let info = PlatformInfo::detect().unwrap();

        assert!(!info.os_version.is_empty());
        assert!(info.cpu_cores >= 1);
        assert!(info.total_memory_bytes > 512 * 1024 * 1024);
    }

    /// Compares each value with what macOS's own `sysctl` tool prints.
    #[cfg(target_os = "macos")]
    #[test]
    fn matches_what_macos_reports() {
        let sysctl = |name: &str| {
            let output = std::process::Command::new("/usr/sbin/sysctl")
                .args(["-n", name])
                .output()
                .unwrap();
            String::from_utf8(output.stdout).unwrap().trim().to_owned()
        };
        let info = PlatformInfo::detect().unwrap();

        assert_eq!(info.chip, sysctl("machdep.cpu.brand_string"));
        assert_eq!(info.total_memory_bytes.to_string(), sysctl("hw.memsize"));
        assert_eq!(info.cpu_cores.to_string(), sysctl("hw.physicalcpu"));
        assert_eq!(info.os_version, sysctl("kern.osproductversion"));
        // A Mac that is a virtual machine itself may not have this value.
        let hypervisor = sysctl("kern.hv_support");
        assert_eq!(
            info.hypervisor.available,
            (!hypervisor.is_empty()).then_some(hypervisor == "1")
        );
    }
}
