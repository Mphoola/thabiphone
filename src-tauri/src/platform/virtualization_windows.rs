//! The feature "Windows Hypervisor Platform". Windows changes it only with an
//! administrator's rights, so it asks the person. ThabiPhone itself never has
//! these rights: only Windows' own tool gets them.

use std::io::{Error, Result};
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_SUCCESS_REBOOT_REQUIRED};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, INFINITE, IsProcessorFeaturePresent, PF_VIRT_FIRMWARE_ENABLED,
    WaitForSingleObject,
};
use windows_sys::Win32::UI::Shell::{
    SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;
use windows_sys::core::PCWSTR;
use windows_sys::w;

use super::Obstacle;
use crate::platform::hypervisor_available;

/// What the installer asks ThabiPhone. The answer is the exit code.
const QUESTION: &str = "--virtualization";
const ORDER: &str = "--switch-on-virtualization";

pub fn obstacle() -> Option<Obstacle> {
    // Windows hides the processor's answer while its own hypervisor runs.
    // SAFETY: the call only takes a number.
    let allowed = runs_on_a_hypervisor()
        || unsafe { IsProcessorFeaturePresent(PF_VIRT_FIRMWARE_ENABLED) } != 0;
    judge(hypervisor_available(), has_feature(), allowed)
}

/// `available` is unknown when Windows gives no answer. Then the engine's own
/// check decides.
fn judge(available: Option<bool>, has_feature: bool, allowed: bool) -> Option<Obstacle> {
    if available != Some(false) {
        None
    } else if !allowed {
        Some(Obstacle::FirmwareOff)
    } else if has_feature {
        Some(Obstacle::RestartNeeded)
    } else {
        Some(Obstacle::FeatureOff)
    }
}

fn system_file(name: &str) -> PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    PathBuf::from(root).join("System32").join(name)
}

/// Its library comes with the feature.
fn has_feature() -> bool {
    system_file("WinHvPlatform.dll").is_file()
}

fn runs_on_a_hypervisor() -> bool {
    // SAFETY: every 64-bit processor has this instruction.
    #[allow(unused_unsafe)]
    let answer = unsafe { std::arch::x86_64::__cpuid(1) };
    answer.ecx & (1 << 31) != 0
}

/// Lets Windows ask the person, switches the feature on and waits for it. Tells
/// whether the computer has to restart. It never restarts by itself.
pub fn switch_on() -> Result<bool> {
    let options =
        w!("/Online /Enable-Feature /FeatureName:HypervisorPlatform /All /NoRestart /Quiet");
    match run_as_administrator("dism.exe", options)? {
        0 | ERROR_SUCCESS_REBOOT_REQUIRED => Ok(hypervisor_available() != Some(true)),
        code => Err(Error::from_raw_os_error(code.cast_signed())),
    }
}

/// Restarts the computer into its BIOS or UEFI settings. The feature is switched
/// on before, so that this is the only restart. Apps with unsaved work can hold
/// it back. An older computer cannot open the settings, which is an error.
pub fn open_firmware_settings() -> Result<()> {
    let steps = w!(
        r"/c %SystemRoot%\System32\dism.exe /Online /Enable-Feature /FeatureName:HypervisorPlatform /All /NoRestart /Quiet & %SystemRoot%\System32\shutdown.exe /r /fw /t 0"
    );
    match run_as_administrator("cmd.exe", steps)? {
        0 => Ok(()),
        _ => Err(Error::other(
            "this computer cannot open its settings by itself",
        )),
    }
}

/// Runs a program of Windows, after Windows has asked the person, and waits for
/// its exit code. `options` ends with a zero.
fn run_as_administrator(program: &str, options: PCWSTR) -> Result<u32> {
    let program: Vec<u16> = (system_file(program).as_os_str().encode_wide())
        .chain([0])
        .collect();
    let mut call = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: program.as_ptr(),
        lpParameters: options,
        nShow: SW_HIDE,
        ..Default::default()
    };
    // SAFETY: the texts end with a zero and outlive the call.
    if unsafe { ShellExecuteExW(&raw mut call) } == 0 {
        return Err(Error::last_os_error());
    }
    let mut code = 0;
    // SAFETY: the call above has opened the process, which is closed once.
    let known = unsafe {
        WaitForSingleObject(call.hProcess, INFINITE);
        let known = GetExitCodeProcess(call.hProcess, &raw mut code);
        CloseHandle(call.hProcess);
        known
    };
    if known == 0 {
        return Err(Error::last_os_error());
    }
    Ok(code)
}

/// The exit code for the installer, if it is the one who asks. `hooks.nsh`
/// knows these numbers.
pub fn answer() -> Option<i32> {
    let question = std::env::args_os().nth(1)?;
    if question == QUESTION {
        return Some(match obstacle() {
            None => 0,
            Some(Obstacle::FeatureOff) => 10,
            Some(Obstacle::RestartNeeded) => 11,
            Some(Obstacle::FirmwareOff) => 12,
        });
    }
    (question == ORDER).then(|| match switch_on() {
        Ok(false) => 0,
        Ok(true) => ERROR_SUCCESS_REBOOT_REQUIRED.cast_signed(),
        Err(error) => error.raw_os_error().unwrap_or(1),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_obstacle_has_its_own_way_out() {
        assert_eq!(judge(Some(true), true, true), None);
        assert_eq!(judge(None, false, false), None);
        assert_eq!(judge(Some(false), false, true), Some(Obstacle::FeatureOff));
        assert_eq!(
            judge(Some(false), true, true),
            Some(Obstacle::RestartNeeded)
        );
        // The feature alone would not help.
        for has_feature in [false, true] {
            assert_eq!(
                judge(Some(false), has_feature, false),
                Some(Obstacle::FirmwareOff)
            );
        }
    }

    #[test]
    fn this_computer_is_judged() {
        println!("obstacle: {:?}", obstacle());
        assert_eq!(obstacle().is_none(), hypervisor_available() != Some(false));
    }
}
