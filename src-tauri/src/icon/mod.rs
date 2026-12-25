//! Finds the icon of an app and makes a picture from it that the interface can
//! show, as a data URL.
//!
//! Android draws most icons from instructions, in two layers. They become an
//! SVG here. An icon that uses something unknown gives way to the app's older
//! bitmap, or there is none.

mod drawing;
mod resources;

use std::collections::HashMap;

use apk_info_axml::{ARSC, AXML};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;

use drawing::Artist;
use resources::{Value, reference, values};

/// An icon needs one to six files. More is a damaged or hostile app.
const MOST_FILES: usize = 24;
const LARGEST_BITMAP: usize = 512 * 1024;
const LARGEST_DRAWING: usize = 512 * 1024;

/// The files that were read so far. Reading from Android takes time, so only
/// the needed ones are asked for, one after the other.
#[derive(Default)]
pub struct Files(HashMap<String, Vec<u8>>);

#[derive(Debug, PartialEq)]
pub enum Step {
    /// This file from the APK is needed first.
    Read(String),
    Done(Option<String>),
}

impl Files {
    /// An empty content means that the file could not be read.
    pub fn add(&mut self, name: String, content: Vec<u8>) {
        self.0.insert(name, content);
    }

    pub fn icon(&self, manifest: &[u8], table: &ARSC) -> Step {
        let mut missing = None;
        let icon = self.find(manifest, table, &mut missing);
        match missing {
            Some(name) if self.0.len() < MOST_FILES => Step::Read(name),
            Some(_) => Step::Done(None),
            None => Step::Done(icon),
        }
    }

    fn find(&self, manifest: &[u8], table: &ARSC, missing: &mut Option<String>) -> Option<String> {
        // Without the table, references stay numbers.
        let manifest = AXML::new(&mut &*manifest, None).ok()?;
        let id = ["icon", "roundIcon"].iter().find_map(|name| {
            reference(&manifest.get_attribute_value("application", name, None)?)
        })?;

        for value in values(table, id) {
            let Value::File(name) = value else { continue };
            let Some(content) = self.0.get(&name) else {
                *missing = Some(name);
                return None;
            };
            if let Some(url) = bitmap(content) {
                return Some(url);
            }
            let mut artist = Artist::new(&self.0, table);
            let drawing = artist.icon(content);
            if artist.missing.is_some() {
                *missing = artist.missing;
                return None;
            }
            if let Some(svg) = drawing.filter(|svg| svg.len() <= LARGEST_DRAWING) {
                return Some(data_url("svg+xml", svg.as_bytes()));
            }
        }
        None
    }
}

/// The content tells the kind, because some apps rename their files.
fn bitmap(content: &[u8]) -> Option<String> {
    let kind = if content.starts_with(b"\x89PNG") {
        "png"
    } else if content.starts_with(b"RIFF") && content.get(8..12) == Some(b"WEBP") {
        "webp"
    } else if content.starts_with(b"\xff\xd8\xff") {
        "jpeg"
    } else {
        return None;
    };
    (content.len() <= LARGEST_BITMAP).then(|| data_url(kind, content))
}

fn data_url(kind: &str, content: &[u8]) -> String {
    format!(
        "data:image/{kind};base64,{}",
        BASE64_STANDARD.encode(content)
    )
}
