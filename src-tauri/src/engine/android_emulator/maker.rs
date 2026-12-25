//! Which engine a device was last started with.
//!
//! An older engine can damage the disks of a newer one, so it must not open
//! them.

use std::path::Path;

use super::sdk::Sdk;
use super::{avd, log, snapshot};
use crate::errors::EmulatorError;
use crate::image::property;

/// Holds the version, inside the device's folder.
const RECORD: &str = "engine-version";
const DISK: &str = "userdata-qemu.img";

#[derive(Debug, PartialEq, Eq)]
enum Maker {
    /// It has no disks yet.
    Nobody,
    Engine(Vec<u32>),
    Unknown,
}

pub fn record(device_folder: &Path, version: &str) -> Result<(), EmulatorError> {
    let path = device_folder.join(RECORD);
    std::fs::write(&path, version).map_err(EmulatorError::io(format!("Writing {}", path.display())))
}

/// Why this engine must not open the device, in words for people.
pub fn problem(sdk: &Sdk, device_folder: &Path) -> Option<String> {
    let own = sdk.emulator_version().ok()?;
    match find(device_folder) {
        Maker::Engine(maker) if maker > numbers(&own)? => {
            let maker = maker.iter().map(u32::to_string).collect::<Vec<_>>();
            Some(format!(
                "This phone was made with a newer engine ({}, and this one is {own}). Start it with that engine, or create a new phone.",
                maker.join(".")
            ))
        }
        Maker::Unknown if sdk.is_own() => Some(
            "ThabiPhone cannot tell which engine made this phone, so it leaves it closed. Create a new phone."
                .into(),
        ),
        _ => None,
    }
}

fn find(device_folder: &Path) -> Maker {
    if !device_folder.join(avd::FOLDER).join(DISK).exists() {
        return Maker::Nobody;
    }
    // ThabiPhone's own record, then what older versions of it left behind.
    let read = |name| std::fs::read_to_string(device_folder.join(name)).ok();
    read(RECORD)
        .and_then(|text| numbers(&text))
        .or_else(|| numbers(property(&read(snapshot::MARKER)?, "emulator")?))
        .or_else(|| numbers(log::version(&log::read(device_folder))?))
        .map_or(Maker::Unknown, Maker::Engine)
}

/// The first three numbers. The log adds a fourth that says nothing.
fn numbers(version: &str) -> Option<Vec<u32>> {
    let numbers = version
        .trim()
        .split('.')
        .take(3)
        .map(|part| part.parse().ok())
        .collect::<Option<Vec<_>>>()?;
    (numbers.len() == 3).then_some(numbers)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine(folder: &Path, own: bool) -> Sdk {
        let emulator = folder.join("emulator");
        std::fs::create_dir_all(&emulator).unwrap();
        let name = format!("emulator{}", std::env::consts::EXE_SUFFIX);
        std::fs::write(emulator.join(name), "").unwrap();
        std::fs::write(emulator.join("source.properties"), "Pkg.Revision=35.3.8\n").unwrap();
        Sdk::at(folder.into(), "adb".into(), own).unwrap()
    }

    #[test]
    fn a_device_of_a_newer_engine_stays_closed() {
        let folder = tempfile::tempdir().unwrap();
        let sdk = engine(&folder.path().join("engine"), true);
        let device = folder.path().join("device");
        std::fs::create_dir_all(device.join(avd::FOLDER)).unwrap();
        let log = |version: &str| {
            let text = format!("INFO         | Android emulator version {version} (build_id 1)\n");
            std::fs::write(device.join(log::FILE), text).unwrap();
        };
        // Without disks there is nothing to damage.
        log("36.6.11.0");
        assert_eq!(problem(&sdk, &device), None);

        std::fs::write(device.join(avd::FOLDER).join(DISK), "disk").unwrap();
        let text = problem(&sdk, &device).unwrap();
        assert!(text.contains("newer engine (36.6.11"), "{text}");
        log("35.3.8.0");
        assert_eq!(problem(&sdk, &device), None);
        log("35.3.10.0");
        assert!(problem(&sdk, &device).is_some(), "10 is more than 8");

        // The saved state knows better than the log, and the record best.
        std::fs::write(device.join(snapshot::MARKER), "emulator=34.1.2\n").unwrap();
        assert_eq!(problem(&sdk, &device), None);
        record(&device, "36.6.11").unwrap();
        assert!(problem(&sdk, &device).is_some());
        record(&device, "35.3.8").unwrap();
        assert_eq!(problem(&sdk, &device), None);
    }

    #[test]
    fn an_unknown_maker_is_refused_by_our_own_engine_only() {
        let folder = tempfile::tempdir().unwrap();
        let device = folder.path().join("device");
        std::fs::create_dir_all(device.join(avd::FOLDER)).unwrap();
        std::fs::write(device.join(avd::FOLDER).join(DISK), "disk").unwrap();

        let root = folder.path().join("engine");
        assert!(problem(&engine(&root, true), &device).is_some());
        assert_eq!(problem(&engine(&root, false), &device), None);
    }
}
