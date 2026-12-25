//! The table of contents (`toc.pb`) in archives of Google's bundletool.
//!
//! Only the fields used here are named. The numbers come from bundletool's
//! `commands.proto` and `targeting.proto`.

use std::collections::HashMap;

use prost::Message;

use crate::errors::EmulatorError;

#[derive(Clone, PartialEq, Message)]
pub(super) struct BuildApksResult {
    #[prost(message, repeated, tag = "1")]
    pub variant: Vec<Variant>,
    #[prost(message, repeated, tag = "3")]
    pub asset_slice_set: Vec<ApkSet>,
}

#[derive(Clone, PartialEq, Message)]
pub(super) struct Variant {
    #[prost(message, optional, tag = "1")]
    pub targeting: Option<VariantTargeting>,
    #[prost(message, repeated, tag = "2")]
    pub apk_set: Vec<ApkSet>,
}

#[derive(Clone, PartialEq, Message)]
pub(super) struct VariantTargeting {
    #[prost(message, optional, tag = "1")]
    pub sdk: Option<SdkVersionTargeting>,
}

#[derive(Clone, PartialEq, Message)]
pub(super) struct SdkVersionTargeting {
    #[prost(message, repeated, tag = "1")]
    pub value: Vec<SdkVersion>,
}

#[derive(Clone, PartialEq, Message)]
pub(super) struct SdkVersion {
    #[prost(message, optional, tag = "1")]
    pub min: Option<Number>,
}

#[derive(Clone, PartialEq, Message)]
pub(super) struct Number {
    #[prost(int32, tag = "1")]
    pub value: i32,
}

/// Also stands for `AssetSliceSet`, whose files have the same number.
#[derive(Clone, PartialEq, Message)]
pub(super) struct ApkSet {
    #[prost(message, repeated, tag = "2")]
    pub apk_description: Vec<ApkDescription>,
}

#[derive(Clone, PartialEq, Message)]
pub(super) struct ApkDescription {
    #[prost(string, tag = "2")]
    pub path: String,
}

/// From which Android version on each file is meant. Asset packs fit all.
pub(super) struct Table(HashMap<String, Option<Vec<u32>>>);

impl Table {
    pub fn read(content: &[u8]) -> Result<Self, EmulatorError> {
        let result = BuildApksResult::decode(content).map_err(|_| {
            EmulatorError::InvalidApk("its table of contents is not readable".into())
        })?;
        let mut files = HashMap::new();
        for set in result.asset_slice_set {
            for apk in set.apk_description {
                files.insert(apk.path, None);
            }
        }
        for variant in result.variant {
            let since = variant
                .targeting
                .and_then(|targeting| targeting.sdk)
                .and_then(|sdk| sdk.value.into_iter().next()?.min)
                .map_or(0, |min| u32::try_from(min.value).unwrap_or(0));
            for apk in variant
                .apk_set
                .into_iter()
                .flat_map(|set| set.apk_description)
            {
                // Instant apps run without being installed.
                if apk.path.starts_with("instant/") {
                    continue;
                }
                files
                    .entry(apk.path)
                    .or_insert_with(|| Some(Vec::new()))
                    .get_or_insert_default()
                    .push(since);
            }
        }
        Ok(Self(files))
    }

    /// `None` for a file that the table does not name.
    pub fn since(&self, name: &str) -> Option<Option<Vec<u32>>> {
        self.0.get(name).cloned()
    }
}
