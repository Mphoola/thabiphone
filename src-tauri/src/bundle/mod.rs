//! Opens what an app is installed from: one APK, or an archive with several.
//!
//! XAPK, APKS and APKM files are zip archives that hold one main APK, further
//! APKs called splits, and sometimes large data files (OBB). Their makers
//! describe them in different ways, so this trusts what every APK says about
//! itself, as Android does. Only bundletool's table of contents is read,
//! because its archives can hold the same app more than once.

pub mod choice;
#[cfg(test)]
mod tests;
mod toc;

use std::collections::{BTreeSet, HashSet};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use zip::ZipArchive;
use zip::result::ZipError;

use crate::apk::{Apk, ApkFile, MANIFEST, Split};
use crate::errors::EmulatorError;
use crate::image::download::ensure_space;

/// The file endings that are treated as apps.
pub const ENDINGS: [&str; 4] = ["apk", "xapk", "apks", "apkm"];

const TABLE: &str = "toc.pb";
const LARGEST_TABLE: u64 = 16 * 1024 * 1024;
/// The zip format of an APK allows no more.
const LARGEST_APK: u64 = 4 * 1024 * 1024 * 1024;
/// Google Play allows two of 2 GB. Some shops go beyond that.
const LARGEST_DATA: u64 = 16 * 1024 * 1024 * 1024;
const MOST_APKS: usize = 1000;

/// One APK that can be a part of an app.
#[derive(Debug)]
pub struct Part {
    pub path: PathBuf,
    pub bytes: u64,
    /// `None` for the main part.
    pub split: Option<Split>,
    pub abis: Vec<String>,
    /// The Android versions from which on this part is meant, when the archive
    /// holds the app more than once.
    pub since: Option<Vec<u32>>,
}

/// A large file that belongs in the app's own folder on the phone.
#[derive(Debug)]
pub struct Data {
    pub path: PathBuf,
    pub name: String,
    pub bytes: u64,
}

#[derive(Debug)]
pub struct Opened {
    pub file: ApkFile,
    pub parts: Vec<Part>,
    pub data: Vec<Data>,
    /// Private to this user, and deleted together with this value.
    _folder: Option<TempDir>,
}

impl Opened {
    /// Only reads what the file is. Nothing stays unpacked.
    pub fn describe(path: &Path) -> Result<ApkFile, EmulatorError> {
        open(path, false).map(|opened| opened.file)
    }

    /// Unpacks everything that an installation needs.
    pub fn open(path: &Path) -> Result<Self, EmulatorError> {
        open(path, true)
    }
}

fn open(path: &Path, with_data: bool) -> Result<Opened, EmulatorError> {
    let reading = || EmulatorError::io(format!("Reading {}", path.display()));
    let file = File::open(path).map_err(reading())?;
    let bytes = file.metadata().map_err(reading())?.len();
    let mut archive = ZipArchive::new(BufReader::new(file)).map_err(|_| {
        invalid("this is not an app file, or it is damaged. Old APKM files are encrypted and cannot be opened")
    })?;
    if archive.index_for_name(MANIFEST).is_some() {
        return single(path);
    }

    let contents = Contents::read(&mut archive)?;
    let table = contents
        .table
        .map(|index| {
            part_of_archive(&mut archive, index).and_then(|content| toc::Table::read(&content))
        })
        .transpose()?;
    let apks: Vec<(usize, Option<Vec<u32>>)> = contents
        .apks
        .into_iter()
        .filter_map(|(index, name)| match &table {
            Some(table) => table.since(&name).map(|since| (index, since)),
            None => Some((index, None)),
        })
        .collect();
    if apks.is_empty() {
        return Err(invalid("there is no app in it"));
    }

    let folder = private_folder().map_err(EmulatorError::io("Making a temporary folder"))?;
    let mut needed = 0;
    for (index, _) in &apks {
        needed += entry(&mut archive, *index)?.size();
    }
    if with_data {
        needed += contents.data.iter().map(|(_, _, size)| size).sum::<u64>();
    }
    ensure_space(folder.path(), needed)?;

    let mut parts = Vec::with_capacity(apks.len());
    let mut main: Option<ApkFile> = None;
    let mut same: Option<(String, u64)> = None;
    let mut abis = BTreeSet::new();
    for (number, (index, since)) in apks.into_iter().enumerate() {
        let path = folder.path().join(format!("{number}.apk"));
        let bytes = extract(&mut archive, index, &path)?;
        let Apk { file, split } = Apk::read(&path)?;
        let app = (file.app.package.clone(), file.app.version_code);
        if *same.get_or_insert_with(|| app.clone()) != app {
            return Err(invalid(
                "its parts belong to different apps or to different versions of an app",
            ));
        }
        abis.extend(file.abis.iter().cloned());
        parts.push(Part {
            path,
            bytes,
            abis: file.abis.clone(),
            since,
            split: split.clone(),
        });
        if split.is_none() && main.is_none() {
            main = Some(file);
        }
    }
    let main = main.ok_or_else(|| invalid("the main part of the app is missing"))?;

    let mut data = Vec::new();
    if with_data {
        for (index, name, _) in contents.data {
            let path = folder.path().join(&name);
            let bytes = extract(&mut archive, index, &path)?;
            data.push(Data { path, name, bytes });
        }
    }
    Ok(Opened {
        file: ApkFile {
            file_name: file_name(path),
            bytes,
            abis: abis.into_iter().collect(),
            app: main.app,
        },
        parts,
        data,
        _folder: Some(folder),
    })
}

fn single(path: &Path) -> Result<Opened, EmulatorError> {
    let Apk { file, split } = Apk::read(path)?;
    if split.is_some() {
        return Err(invalid(
            "it is only one part of an app. Get the complete app, as an APK, XAPK, APKS or APKM file",
        ));
    }
    Ok(Opened {
        parts: vec![Part {
            path: path.into(),
            bytes: file.bytes,
            split: None,
            abis: file.abis.clone(),
            since: None,
        }],
        data: Vec::new(),
        file,
        _folder: None,
    })
}

/// Where the interesting files are in the archive.
#[derive(Default)]
struct Contents {
    table: Option<usize>,
    apks: Vec<(usize, String)>,
    /// With the name and size.
    data: Vec<(usize, String, u64)>,
}

impl Contents {
    fn read(archive: &mut ZipArchive<BufReader<File>>) -> Result<Self, EmulatorError> {
        let mut contents = Self::default();
        let mut names = HashSet::new();
        for index in 0..archive.len() {
            let entry = entry(archive, index)?;
            let name = entry
                .name()
                .map_err(|_| invalid("a name in it is not readable"))?
                .into_owned();
            // Files are never written under these names. Whoever adds such an
            // entry still means harm.
            if entry.enclosed_name().is_none() || entry.is_symlink() {
                return Err(invalid("it holds an unsafe path"));
            }
            // macOS adds such copies when it packs a folder.
            if entry.is_dir() || name.starts_with("__MACOSX/") {
                continue;
            }
            let last = name.rsplit('/').next().unwrap_or_default().to_owned();
            if name == TABLE {
                contents.table = Some(index);
            } else if last.ends_with(".apk") {
                if entry.size() > LARGEST_APK || contents.apks.len() == MOST_APKS {
                    return Err(invalid("a part of it is too large"));
                }
                contents.apks.push((index, name));
            } else if last.ends_with(".obb") {
                if !is_data_name(&last) || !names.insert(last.clone()) {
                    return Err(invalid("the name of a data file in it is not allowed"));
                }
                if entry.size() > LARGEST_DATA {
                    return Err(invalid("a part of it is too large"));
                }
                contents.data.push((index, last, entry.size()));
            }
        }
        Ok(contents)
    }
}

/// `main.10.org.example.app.obb`. Such a name is also safe in a command.
fn is_data_name(name: &str) -> bool {
    !name.starts_with(['.', '-'])
        && name
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || "._-".contains(letter))
}

fn entry(
    archive: &mut ZipArchive<BufReader<File>>,
    index: usize,
) -> Result<zip::read::ZipFile<'_, BufReader<File>>, EmulatorError> {
    archive.by_index(index).map_err(|error| match error {
        ZipError::UnsupportedArchive(ZipError::PASSWORD_REQUIRED) => {
            invalid("it is encrypted, so only the program it was made for can open it")
        }
        error => invalid(&error.to_string()),
    })
}

fn part_of_archive(
    archive: &mut ZipArchive<BufReader<File>>,
    index: usize,
) -> Result<Vec<u8>, EmulatorError> {
    let mut content = Vec::new();
    entry(archive, index)?
        .take(LARGEST_TABLE + 1)
        .read_to_end(&mut content)
        .map_err(|error| invalid(&error.to_string()))?;
    if content.len() as u64 > LARGEST_TABLE {
        return Err(invalid("a part of it is too large"));
    }
    Ok(content)
}

fn private_folder() -> std::io::Result<TempDir> {
    let mut folder = tempfile::Builder::new();
    folder.prefix("thabiphone-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        folder.permissions(std::fs::Permissions::from_mode(0o700));
    }
    folder.tempdir()
}

/// Never writes more than the archive announced, for which there is space.
fn extract(
    archive: &mut ZipArchive<BufReader<File>>,
    index: usize,
    target: &Path,
) -> Result<u64, EmulatorError> {
    let entry = entry(archive, index)?;
    let size = entry.size();
    let mut file = File::create_new(target)
        .map_err(EmulatorError::io(format!("Writing {}", target.display())))?;
    let written = std::io::copy(&mut entry.take(size + 1), &mut file).map_err(|error| {
        match error.raw_os_error() {
            Some(_) => EmulatorError::io("Unpacking the app")(error),
            // It comes from the archive and not from the disk.
            None => invalid("it is damaged"),
        }
    })?;
    if written != size {
        return Err(invalid("it is damaged"));
    }
    Ok(size)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn invalid(reason: &str) -> EmulatorError {
    EmulatorError::InvalidApk(reason.into())
}
