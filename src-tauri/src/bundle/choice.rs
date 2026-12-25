//! Picks the parts of an app that fit a phone.

use std::collections::{BTreeMap, HashSet};

use super::Part;
use crate::errors::EmulatorError;

/// What decides which parts fit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Phone {
    /// The best one first, as Android lists them.
    pub abis: Vec<String>,
    pub api: u32,
    pub density: u32,
    /// Two or three letters each, such as `en`.
    pub languages: Vec<String>,
}

const ABIS: [&str; 7] = [
    "arm64-v8a",
    "armeabi-v7a",
    "armeabi",
    "x86_64",
    "x86",
    "mips64",
    "mips",
];

const DENSITIES: [(&str, u32); 7] = [
    ("ldpi", 120),
    ("mdpi", 160),
    ("tvdpi", 213),
    ("hdpi", 240),
    ("xhdpi", 320),
    ("xxhdpi", 480),
    ("xxxhdpi", 640),
];

#[derive(Debug, Clone, PartialEq, Eq)]
enum Kind {
    Abi(String),
    Density(u32),
    Language(String),
    /// The main part, a feature, or something this does not know. Leaving out
    /// what is unknown could break the app, so it stays.
    Needed,
}

/// Splits for one kind of phone end in `config.` and what they are for. Before
/// that comes the name of the feature they belong to, if any.
fn kind(name: &str) -> (&str, Kind) {
    let Some((feature, value)) = name
        .strip_prefix("config.")
        .map(|value| ("", value))
        .or_else(|| name.split_once(".config."))
    else {
        return (name, Kind::Needed);
    };
    let abi = value.replace('_', "-");
    // Only x86_64 is written with this sign.
    let abi = if abi == "x86-64" { "x86_64" } else { &abi };
    if ABIS.contains(&abi) {
        return (feature, Kind::Abi(abi.to_owned()));
    }
    if let Some((_, density)) = DENSITIES.iter().find(|(name, _)| *name == value) {
        return (feature, Kind::Density(*density));
    }
    let language = value.split(['_', '-']).next().unwrap_or_default();
    if matches!(language.len(), 2 | 3) && language.chars().all(|c| c.is_ascii_lowercase()) {
        return (feature, Kind::Language(modern(language).to_owned()));
    }
    (feature, Kind::Needed)
}

/// Java kept old codes for three languages.
pub fn modern(language: &str) -> &str {
    match language {
        "iw" => "he",
        "in" => "id",
        "ji" => "yi",
        language => language,
    }
}

/// The main part comes first.
pub fn fitting<'a>(parts: &'a [Part], phone: &Phone) -> Result<Vec<&'a Part>, EmulatorError> {
    // The newest edition that this Android can use.
    let edition = parts
        .iter()
        .filter_map(|part| part.since.as_ref())
        .flatten()
        .copied()
        .filter(|since| *since <= phone.api)
        .max();
    let parts: Vec<&Part> = parts
        .iter()
        .filter(|part| match &part.since {
            Some(since) => edition.is_some_and(|edition| since.contains(&edition)),
            None => true,
        })
        .collect();

    let mut names = HashSet::new();
    if !parts
        .iter()
        .all(|part| names.insert(part.split.as_ref().map(|split| &split.name)))
    {
        return Err(EmulatorError::InvalidApk(
            "it holds the same part of the app more than once".into(),
        ));
    }
    if !names.contains(&None) {
        return Err(EmulatorError::InvalidApk(format!(
            "it has no edition for Android with API level {}",
            phone.api
        )));
    }

    let mut offered: BTreeMap<&str, (Vec<String>, Vec<u32>)> = BTreeMap::new();
    for part in &parts {
        let Some(split) = &part.split else { continue };
        match kind(&split.name) {
            (feature, Kind::Abi(abi)) => offered.entry(feature).or_default().0.push(abi),
            (feature, Kind::Density(density)) => {
                offered.entry(feature).or_default().1.push(density);
            }
            _ => {}
        }
    }
    let mut chosen: BTreeMap<&str, (Option<&String>, Option<u32>)> = BTreeMap::new();
    for (feature, (abis, densities)) in &offered {
        let abi = phone.abis.iter().find(|abi| abis.contains(abi));
        if abi.is_none() && !abis.is_empty() {
            return Err(other_processor(abis, &phone.abis));
        }
        // Android shrinks pictures better than it enlarges them.
        let density = densities
            .iter()
            .filter(|density| **density >= phone.density)
            .min()
            .or(densities.iter().max());
        chosen.insert(feature, (abi, density.copied()));
    }

    let mut fitting: Vec<&Part> = parts
        .into_iter()
        .filter(|part| {
            let Some(split) = &part.split else {
                return true;
            };
            match kind(&split.name) {
                (feature, Kind::Abi(abi)) => chosen[feature].0 == Some(&abi),
                (feature, Kind::Density(density)) => chosen[feature].1 == Some(density),
                (_, Kind::Language(language)) => phone.languages.contains(&language),
                (_, Kind::Needed) => true,
            }
        })
        .collect();
    fitting.sort_by_key(|part| part.split.is_some());
    Ok(fitting)
}

pub fn other_processor(app: &[String], phone: &[String]) -> EmulatorError {
    EmulatorError::InvalidApk(format!(
        "it was made for another type of processor. It only has code for {}, and this phone needs {}. Look for an \"arm64\" or \"universal\" version of the app",
        app.join(", "),
        phone.join(" or "),
    ))
}
