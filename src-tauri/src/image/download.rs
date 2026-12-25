//! Fetches, checks and unpacks one image archive.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use reqwest::header::{CONTENT_RANGE, RANGE};
use reqwest::{Client, StatusCode};
use sha1::{Digest, Sha1};
use zip::ZipArchive;

use super::catalog::CatalogImage;
use crate::errors::EmulatorError;
use crate::platform;

const CONNECT_LIMIT: Duration = Duration::from_secs(30);
/// How long a connection may stay silent. Slow is fine, silent is not.
const SILENCE_LIMIT: Duration = Duration::from_secs(60);
const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

pub fn client(https_only: bool) -> Result<Client, EmulatorError> {
    Client::builder()
        .https_only(https_only)
        .connect_timeout(CONNECT_LIMIT)
        .read_timeout(SILENCE_LIMIT)
        .build()
        .map_err(failed)
}

/// Downloads the archive to `path`. An unfinished file from an earlier attempt
/// is continued when the server allows it.
pub async fn fetch(
    client: &Client,
    image: &CatalogImage,
    path: &Path,
    progress: impl Fn(u64),
) -> Result<(), EmulatorError> {
    let context = || format!("Writing {}", path.display());
    let mut file = File::options()
        .create(true)
        // Windows does not let a file that is only added to begin again.
        .write(true)
        .truncate(false)
        .open(path)
        .map_err(EmulatorError::io(context()))?;
    let mut received = file
        .seek(SeekFrom::End(0))
        .map_err(EmulatorError::io(context()))?;
    if received == image.size_bytes {
        return Ok(());
    }
    if received > image.size_bytes {
        restart(&mut file).map_err(EmulatorError::io(context()))?;
        received = 0;
    }

    let mut request = client.get(&image.url);
    if received > 0 {
        request = request.header(RANGE, format!("bytes={received}-"));
    }
    let mut response = request
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(failed)?;

    if received > 0 && !continues_at(&response, received) {
        restart(&mut file).map_err(EmulatorError::io(context()))?;
        received = 0;
    }

    progress(received);
    let mut reported = Instant::now();
    while let Some(bytes) = response.chunk().await.map_err(failed)? {
        received += bytes.len() as u64;
        if received > image.size_bytes {
            return Err(EmulatorError::ImageDamaged);
        }
        file.write_all(&bytes)
            .map_err(EmulatorError::io(context()))?;
        if reported.elapsed() >= PROGRESS_INTERVAL {
            progress(received);
            reported = Instant::now();
        }
    }

    if received < image.size_bytes {
        return Err(EmulatorError::Download(
            "the connection ended too early".into(),
        ));
    }
    progress(received);
    file.sync_all().map_err(EmulatorError::io(context()))
}

fn restart(file: &mut File) -> io::Result<()> {
    file.set_len(0)?;
    file.seek(SeekFrom::Start(0)).map(drop)
}

fn continues_at(response: &reqwest::Response, position: u64) -> bool {
    response.status() == StatusCode::PARTIAL_CONTENT
        && response
            .headers()
            .get(CONTENT_RANGE)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.starts_with(&format!("bytes {position}-")))
}

/// Names the reason, which `reqwest` otherwise keeps inside nested errors.
fn failed(error: reqwest::Error) -> EmulatorError {
    let mut message = error.to_string();
    let mut cause = std::error::Error::source(&error);
    while let Some(inner) = cause {
        message = format!("{message}: {inner}");
        cause = inner.source();
    }
    EmulatorError::Download(message)
}

/// Compares the whole archive with its published checksum.
pub fn verify(path: &Path, image: &CatalogImage) -> Result<(), EmulatorError> {
    let context = || format!("Reading {}", path.display());
    let mut file = File::open(path).map_err(EmulatorError::io(context()))?;
    let mut hasher = Sha1::new();
    let mut buffer = vec![0; 1024 * 1024];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(EmulatorError::io(context()))?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    let found: String = hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();

    if found == image.sha1 {
        Ok(())
    } else {
        tracing::error!(found, expected = image.sha1, "image checksum differs");
        Err(EmulatorError::ImageDamaged)
    }
}

/// Unpacks a verified archive into `folder` and returns the image inside it.
pub fn unpack(archive: &Path, folder: &Path) -> Result<PathBuf, EmulatorError> {
    let damaged = |error: zip::result::ZipError| EmulatorError::InvalidImage(error.to_string());
    let file =
        File::open(archive).map_err(EmulatorError::io(format!("Reading {}", archive.display())))?;
    let mut zip = ZipArchive::new(file).map_err(damaged)?;

    let mut needed = 0;
    for index in 0..zip.len() {
        needed += zip.by_index(index).map_err(damaged)?.size();
    }
    ensure_space(folder, needed)?;

    zip.extract(folder).map_err(damaged)?;

    // Google's archives hold one folder, named after the processor type.
    std::fs::read_dir(folder)
        .map_err(EmulatorError::io(format!("Reading {}", folder.display())))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| path.join("source.properties").is_file())
        .ok_or_else(|| EmulatorError::InvalidImage("it contains no Android image".into()))
}

pub fn ensure_space(folder: &Path, needed: u64) -> Result<(), EmulatorError> {
    match platform::free_space(folder) {
        Some(free) if free < needed => Err(EmulatorError::NotEnoughSpace { needed, free }),
        Some(_) => Ok(()),
        None => {
            tracing::warn!(folder = %folder.display(), "free disk space is unknown");
            Ok(())
        }
    }
}
