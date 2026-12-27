//! A power assertion of macOS, as video players use it. macOS ends it by itself
//! when ThabiPhone ends. Closing the lid or choosing Sleep works as always.

use objc2_core_foundation::CFString;

use crate::errors::EmulatorError;

pub const SUPPORTED: bool = true;

/// `kIOPMAssertPreventUserIdleDisplaySleep`: neither the screen nor the screen
/// saver nor sleep comes because nobody touches the computer.
const KIND: &str = "PreventUserIdleDisplaySleep";
/// `pmset -g assertions` shows it.
const REASON: &str = "ThabiPhone shows a video";
/// `kIOPMAssertionLevelOn`
const ON: u32 = 255;

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOPMAssertionCreateWithName(
        kind: &CFString,
        level: u32,
        reason: &CFString,
        id: *mut u32,
    ) -> i32;
    fn IOPMAssertionRelease(id: u32) -> i32;
}

/// The screen stays on until this is dropped.
pub struct ScreenOn(u32);

impl ScreenOn {
    pub fn hold() -> Result<Self, EmulatorError> {
        let mut id = 0;
        // SAFETY: both texts live during the call, which copies them, and `id`
        // is a place for one number.
        let result = unsafe {
            IOPMAssertionCreateWithName(
                &CFString::from_str(KIND),
                ON,
                &CFString::from_str(REASON),
                &mut id,
            )
        };
        match result {
            0 => Ok(Self(id)),
            code => Err(EmulatorError::Platform(format!(
                "macOS does not keep the screen on ({code:#x})"
            ))),
        }
    }
}

impl Drop for ScreenOn {
    fn drop(&mut self) {
        // SAFETY: the number came from macOS and is given back only once.
        let result = unsafe { IOPMAssertionRelease(self.0) };
        if result != 0 {
            tracing::warn!(code = result, "macOS keeps the screen on");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What macOS itself says about this process.
    fn is_held() -> bool {
        let output = std::process::Command::new("/usr/bin/pmset")
            .args(["-g", "assertions"])
            .output()
            .unwrap();
        let process = format!("pid {}(", std::process::id());
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .any(|line| line.contains(&process) && line.contains(KIND) && line.contains(REASON))
    }

    #[test]
    fn macos_keeps_the_screen_on_until_the_end() {
        assert!(!is_held());
        let screen = ScreenOn::hold().unwrap();
        assert!(is_held());
        drop(screen);
        assert!(!is_held());
    }
}
