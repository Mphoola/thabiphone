//! Measures what a running device uses. Every value comes from the operating
//! system or from Android at that moment. What cannot be read is `None`.

pub mod gauge;
pub mod load;

use std::path::Path;

use serde::Serialize;
use sysinfo::{Pid, System};

use self::gauge::Reading;
use crate::errors::EmulatorError;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    #[serde(flatten)]
    pub reading: Reading,
    /// What the device takes on the disk, not what it may grow to.
    pub storage_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AndroidMemory {
    pub total_bytes: u64,
    /// What apps can still get without closing others.
    pub available_bytes: u64,
}

impl AndroidMemory {
    /// Reads Linux's `/proc/meminfo`.
    pub fn parse(text: &str) -> Option<Self> {
        let value = |name: &str| {
            let line = text.lines().find_map(|line| line.strip_prefix(name))?;
            let kilobytes: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
            Some(kilobytes * 1024)
        };
        Some(Self {
            total_bytes: value("MemTotal:")?,
            available_bytes: value("MemAvailable:")?,
        })
    }
}

fn started_by(system: &System, mut parent: Option<Pid>, engine: Pid) -> bool {
    // The limit guards against a circle of reused numbers.
    for _ in 0..16 {
        match parent {
            Some(pid) if pid == engine => return true,
            Some(pid) => parent = system.process(pid).and_then(|found| found.parent()),
            None => return false,
        }
    }
    false
}

/// The space that a folder really takes. Android's disks grow with their use,
/// so their nominal size says little.
pub fn disk_use(folder: &Path) -> Result<u64, EmulatorError> {
    let reading = || EmulatorError::io(format!("Reading {}", folder.display()));
    let mut total = 0;
    for entry in std::fs::read_dir(folder).map_err(reading())? {
        let entry = entry.map_err(reading())?;
        let data = match entry.metadata() {
            Ok(data) => data,
            // Android deletes temporary files while it runs.
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(reading()(error)),
        };
        total += if data.is_dir() {
            disk_use(&entry.path())?
        } else {
            occupied(&data)
        };
    }
    Ok(total)
}

#[cfg(unix)]
fn occupied(data: &std::fs::Metadata) -> u64 {
    std::os::unix::fs::MetadataExt::blocks(data) * 512
}

#[cfg(not(unix))]
fn occupied(data: &std::fs::Metadata) -> u64 {
    data.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_androids_own_memory() {
        let text =
            "MemTotal:        2015460 kB\nMemFree:   60000 kB\nMemAvailable:     812004 kB\n";
        assert_eq!(
            AndroidMemory::parse(text),
            Some(AndroidMemory {
                total_bytes: 2_015_460 * 1024,
                available_bytes: 812_004 * 1024,
            })
        );
        assert_eq!(AndroidMemory::parse("MemTotal: 5 kB"), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_sparse_disk_counts_only_what_it_takes() {
        let folder = tempfile::tempdir().unwrap();
        let inner = folder.path().join("inner");
        std::fs::create_dir(&inner).unwrap();
        let disk = std::fs::File::create(inner.join("disk")).unwrap();
        disk.set_len(1 << 30).unwrap();
        std::fs::write(folder.path().join("log"), vec![1; 100_000]).unwrap();

        let size = disk_use(folder.path()).unwrap();
        assert!((100_000..1_000_000).contains(&size), "{size}");
    }
}
