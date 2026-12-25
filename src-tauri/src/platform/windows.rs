//! Windows: Windows Hypervisor Platform (WHPX).

use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::Console::{AttachConsole, GetConsoleProcessList};
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, OpenProcess, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
    PROCESS_SET_INFORMATION, ProcessPowerThrottling, SetProcessInformation,
};
use windows_sys::w;

pub const OS_NAME: &str = "Windows";
pub const HYPERVISOR: &str = "Windows Hypervisor Platform (WHPX)";

/// Asks the platform itself. Its library is missing until the person switches
/// "Windows Hypervisor Platform" on, so it is not linked but looked for.
pub fn hypervisor_available() -> Option<bool> {
    /// `WHvGetCapability`, and its question `WHvCapabilityCodeHypervisorPresent`.
    type GetCapability = unsafe extern "system" fn(i32, *mut c_void, u32, *mut u32) -> i32;
    const HYPERVISOR_PRESENT: i32 = 0;

    // SAFETY: the name is a constant, and only Windows' own folder is searched.
    let library = unsafe {
        LoadLibraryExW(
            w!("WinHvPlatform.dll"),
            std::ptr::null_mut(),
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        )
    };
    if library.is_null() {
        return Some(false);
    }
    // SAFETY: the library stays loaded, and the name ends with a zero.
    let function = unsafe { GetProcAddress(library, c"WHvGetCapability".as_ptr().cast()) }?;
    // SAFETY: this is how Microsoft declares the function.
    let get = unsafe {
        std::mem::transmute::<unsafe extern "system" fn() -> isize, GetCapability>(function)
    };
    // The answer is a BOOL in a union of eight bytes.
    let mut answer = [0_u32; 2];
    let mut written = 0;
    // SAFETY: `answer` has the size that the call is told, and both outlive it.
    let result = unsafe {
        get(
            HYPERVISOR_PRESENT,
            answer.as_mut_ptr().cast(),
            size_of_val(&answer) as u32,
            &raw mut written,
        )
    };
    if result == 0 {
        Some(answer[0] != 0)
    } else {
        tracing::warn!(result, "the hypervisor platform did not answer");
        None
    }
}

/// Windows opens a black window for every console program that an app without a
/// console starts, such as adb. With an invisible console of its own, ThabiPhone
/// hands that one on instead. A program started without a window brings it.
pub fn use_hidden_console() {
    let mut processes = [0_u32; 1];
    // SAFETY: the list has room for the one number that the call is told.
    if unsafe { GetConsoleProcessList(processes.as_mut_ptr(), 1) } != 0 {
        return; // Started from a terminal.
    }
    let Some(system) = std::env::var_os("SystemRoot") else {
        return;
    };
    // It waits for input until it is ended below.
    let helper = Command::new(Path::new(&system).join("System32").join("cmd.exe"))
        .args(["/d", "/q"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
    let Ok(mut helper) = helper else {
        return;
    };
    for _ in 0..100 {
        // SAFETY: it only takes a number. It fails until the helper is ready.
        if unsafe { AttachConsole(helper.id()) } != 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let _ = helper.kill();
    let _ = helper.wait();
}

/// Windows calls this efficiency mode. Without it, Windows decides by itself.
pub fn use_economical_cores(process: u32, on: bool) -> std::io::Result<()> {
    let speed = PROCESS_POWER_THROTTLING_EXECUTION_SPEED;
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: if on { speed } else { 0 },
        StateMask: if on { speed } else { 0 },
    };
    // SAFETY: Windows refuses processes of others.
    let handle = unsafe { OpenProcess(PROCESS_SET_INFORMATION, 0, process) };
    if handle.is_null() {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: the handle is open, and `state` outlives the call.
    let done = unsafe {
        SetProcessInformation(
            handle,
            ProcessPowerThrottling,
            (&raw const state).cast(),
            size_of_val(&state) as u32,
        )
    };
    let result = if done != 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    };
    // SAFETY: it was opened above and is not used again.
    unsafe { CloseHandle(handle) };
    result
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hypervisor_question_has_an_answer() {
        println!("hypervisor: {:?}", hypervisor_available());
        assert!(hypervisor_available().is_some());
    }

    #[test]
    fn the_own_process_can_save_energy() {
        use_economical_cores(std::process::id(), true).unwrap();
        use_economical_cores(std::process::id(), false).unwrap();
    }
}
