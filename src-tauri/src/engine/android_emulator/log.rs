//! Reads what the engine wrote into its log.

use std::path::Path;

pub const FILE: &str = "engine.log";
/// Of the start before.
pub const PREVIOUS: &str = "engine-before.log";

/// The engine goes on after these, so they never explain an end.
const HARMLESS: &[&str] = &["Failed to find ColorBuffer"];
/// Names of programs that draw with the processor.
const SOFTWARE: &[&str] = &["swiftshader", "llvmpipe", "software", "gdi generic"];

/// Empty when there is no log.
pub fn read(device_folder: &Path) -> String {
    match std::fs::read(device_folder.join(FILE)) {
        Ok(log) => String::from_utf8_lossy(&log).into_owned(),
        Err(error) => {
            tracing::warn!(%error, "engine log not readable");
            String::new()
        }
    }
}

/// Finds the message of the last `ERROR        | message`.
pub fn last_error(log: &str) -> Option<String> {
    log.lines()
        .rev()
        .filter_map(|line| line.split_once('|'))
        .filter(|(level, _)| level.trim() == "ERROR")
        .map(|(_, message)| message.trim().trim_end_matches('.'))
        .find(|message| {
            !message.is_empty() && !HARMLESS.iter().any(|start| message.starts_with(start))
        })
        .map(str::to_owned)
}

/// The version of the engine that wrote the log, such as "35.3.8.0".
pub fn version(log: &str) -> Option<&str> {
    let (_, rest) = log.split_once("Android emulator version ")?;
    rest.split_whitespace().next()
}

/// Whether the engine names a graphics adapter that is not a graphics chip.
pub fn draws_in_software(log: &str) -> bool {
    log.lines()
        .filter_map(|line| line.split_once("Graphics Adapter "))
        .map(|(_, name)| name.to_lowercase())
        .any(|name| SOFTWARE.iter().any(|software| name.contains(software)))
}

/// Whether the graphics chip is not enough for Android. `None` as long as the
/// engine has not looked at it. Android 14 draws its screen with OpenGL ES 3:
/// with ES 2, on an Intel HD Graphics 2000, it ended again and again.
pub fn chip_is_too_old(log: &str) -> Option<bool> {
    let (_, version) = log.split_once("Graphics API Version OpenGL ES ")?;
    let (major, _) = version.split_once('.')?;
    Some(major.parse::<u32>().is_ok_and(|major| major < 3) || draws_in_software(log))
}

/// The engine writes this once it has a virtual machine from Windows.
pub fn uses_windows_hypervisor(log: &str) -> bool {
    log.lines()
        .any(|line| line.trim() == "Windows Hypervisor Platform accelerator is operational")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_last_error_that_matters() {
        let log = "ERROR        | An earlier one\n\
            ERROR        | Not enough space to create userdata partition. Available: 36290.9 MB, need 78643.2 MB.\n\
            ERROR        | Failed to find ColorBuffer:100\n\
            INFO         | Not an ERROR | at all\n";

        assert_eq!(
            last_error(log).as_deref(),
            Some(
                "Not enough space to create userdata partition. Available: 36290.9 MB, need 78643.2 MB"
            )
        );
        assert_eq!(last_error("INFO         | Boot completed in 5 ms\n"), None);
    }

    #[test]
    fn finds_the_version() {
        let log =
            "INFO         | Android emulator version 36.6.11.0 (build_id 15507667) (CL:N/A)\n";
        assert_eq!(version(log), Some("36.6.11.0"));
        assert_eq!(version(""), None);
    }

    #[test]
    fn tells_a_graphics_chip_from_software() {
        let vendor = "INFO         | Graphics Adapter Vendor Google (Apple)\n";
        let chip =
            "INFO         | Graphics Adapter Android Emulator OpenGL ES Translator (Apple M2)\n";
        let software = "INFO         | Graphics Adapter Android Emulator OpenGL ES Translator (Google SwiftShader)\n";
        assert!(!draws_in_software(&format!("{vendor}{chip}")));
        assert!(draws_in_software(&format!("{vendor}{software}")));
    }

    #[test]
    fn an_old_graphics_chip_is_noticed() {
        let old = "INFO         | Graphics Adapter Android Emulator OpenGL ES Translator (Intel(R) HD Graphics 2000)\n\
            INFO         | Graphics API Version OpenGL ES 2.0 (3.1.0 - Build 9.17.10.4459)\n";
        let new = "INFO         | Graphics API Version OpenGL ES 3.0 (4.1 Metal - 89.4)\n";
        assert_eq!(chip_is_too_old(old), Some(true));
        assert_eq!(chip_is_too_old(new), Some(false));
        assert_eq!(
            chip_is_too_old("INFO         | Graphics Adapter Vendor"),
            None
        );
    }
}
