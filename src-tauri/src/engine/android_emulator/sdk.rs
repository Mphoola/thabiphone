//! A folder with an engine, and what that engine says about this computer.

use std::path::{Path, PathBuf};

use tokio::process::Command;

use crate::errors::EmulatorError;
use crate::image::property;

/// Where adb is, seen from an SDK or from ThabiPhone's own engine.
pub const ADB: &str = if cfg!(windows) {
    "platform-tools/adb.exe"
} else {
    "platform-tools/adb"
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sdk {
    root: PathBuf,
    adb: PathBuf,
    own: bool,
}

impl Sdk {
    /// Accepts `root` only when it contains the emulator. `own` tells whether
    /// ThabiPhone brings this engine along.
    pub fn at(root: PathBuf, adb: PathBuf, own: bool) -> Option<Self> {
        let sdk = Self { root, adb, own };
        sdk.emulator().is_file().then_some(sdk)
    }

    pub fn is_own(&self) -> bool {
        self.own
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn emulator(&self) -> PathBuf {
        self.root
            .join("emulator")
            .join(format!("emulator{}", std::env::consts::EXE_SUFFIX))
    }

    pub fn adb(&self) -> PathBuf {
        self.adb.clone()
    }

    pub fn emulator_version(&self) -> Result<String, EmulatorError> {
        property(&self.about_emulator()?, "Pkg.Revision")
            .map(str::to_owned)
            .ok_or_else(|| EmulatorError::Engine("the emulator does not state its version".into()))
    }

    /// Tells apart two builds of the same version. Empty when it is not stated.
    pub fn emulator_build(&self) -> Result<String, EmulatorError> {
        let about = self.about_emulator()?;
        Ok(property(&about, "Pkg.BuildId").unwrap_or_default().into())
    }

    fn about_emulator(&self) -> Result<String, EmulatorError> {
        let path = self.root.join("emulator").join("source.properties");
        std::fs::read_to_string(&path)
            .map_err(EmulatorError::io(format!("Reading {}", path.display())))
    }

    /// The hypervisor the emulator would use, or why it cannot use one.
    pub async fn acceleration(&self) -> Result<String, EmulatorError> {
        let output = Command::new(self.emulator())
            .arg("-accel-check")
            .output()
            .await
            .map_err(EmulatorError::io("Starting the emulator's own check"))?;
        read_acceleration(
            output.status.success(),
            &String::from_utf8_lossy(&output.stdout),
        )
    }
}

/// The check prints `accel:`, a status number, an explanation and `accel`.
/// Status 0 means usable. Other lines may surround the block.
fn read_acceleration(succeeded: bool, output: &str) -> Result<String, EmulatorError> {
    let mut block = output
        .lines()
        .map(str::trim)
        .skip_while(|line| *line != "accel:")
        .skip(1);
    let status = block.next();
    let detail = block.next().unwrap_or("the emulator gave no reason");

    if succeeded && status == Some("0") {
        Ok(detail.to_owned())
    } else {
        Err(EmulatorError::AccelerationUnavailable(detail.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_hypervisor_name() {
        let output = "INFO | something\naccel:\n0\nHypervisor.Framework OS X Version 26.7\naccel\n";

        assert_eq!(
            read_acceleration(true, output).unwrap(),
            "Hypervisor.Framework OS X Version 26.7"
        );
    }

    #[test]
    fn anything_but_a_clear_yes_is_no_acceleration() {
        for (succeeded, output) in [
            (false, "accel:\n0\nLooks fine\naccel"),
            (true, "accel:\n1\nNested virtualization\naccel"),
            (true, ""),
        ] {
            let error = read_acceleration(succeeded, output).unwrap_err();
            assert_eq!(error.code(), "acceleration_unavailable", "{output:?}");
        }
    }

    #[test]
    fn a_folder_without_an_emulator_is_not_an_sdk() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(Sdk::at(folder.path().into(), "adb".into(), false), None);

        let emulator = folder.path().join("emulator");
        std::fs::create_dir(&emulator).unwrap();
        std::fs::write(
            emulator.join(format!("emulator{}", std::env::consts::EXE_SUFFIX)),
            "",
        )
        .unwrap();
        std::fs::write(
            emulator.join("source.properties"),
            "Pkg.UserSrc=false\nPkg.Revision=36.6.11\nPkg.BuildId=2",
        )
        .unwrap();

        let sdk = Sdk::at(folder.path().into(), "adb".into(), false).unwrap();
        assert_eq!(sdk.emulator_version().unwrap(), "36.6.11");
        assert_eq!(sdk.emulator_build().unwrap(), "2");
    }
}
