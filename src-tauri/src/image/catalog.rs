//! The images ThabiPhone can download. Every entry is fixed to one file with a
//! known size and checksum, so nothing unverified is ever installed.

use super::Description;

const LICENSE: &str = "https://developer.android.com/studio/terms";

#[derive(Debug, Clone)]
pub struct CatalogImage {
    /// Also the folder below ThabiPhone's image folder.
    pub id: String,
    pub description: Description,
    pub url: String,
    pub size_bytes: u64,
    /// About what the unpacked image takes. The archive tells it exactly.
    pub unpacked_bytes: u64,
    /// Google publishes SHA-1 checksums for these files.
    pub sha1: String,
    pub license_url: String,
}

impl CatalogImage {
    /// The free space for the rest of the download and for a phone after it.
    /// The archive is deleted once it is unpacked, before the phone comes.
    pub fn needed_bytes(&self, received: u64, phone: u64) -> u64 {
        let installing = self.size_bytes.saturating_sub(received) + self.unpacked_bytes;
        let running = (self.unpacked_bytes + phone).saturating_sub(received);
        installing.max(running)
    }
}

/// Images for this computer's processor type.
pub fn for_this_computer() -> Vec<CatalogImage> {
    // The licences are `android-sdk-license` and `android-sdk-arm-dbt-license`
    // in Google's repository index, two copies of the same terms.
    let images = [
        play_store(),
        without_google(),
        play_store_for_pc(),
        without_google_for_pc(),
    ];
    images
        .into_iter()
        .filter(|image| image.description.abi == super::host_abi())
        .collect()
}

/// Android 14 with the Play Store, which needs less memory than a newer one.
fn play_store() -> CatalogImage {
    CatalogImage {
        id: "android-34-google_apis_playstore-arm64-v8a".into(),
        description: Description {
            api: "34".into(),
            abi: "arm64-v8a".into(),
            tag: "google_apis_playstore".into(),
            revision: "14".into(),
        },
        url: "https://dl.google.com/android/repository/sys-img/google_apis_playstore/arm64-v8a-34_r14.zip".into(),
        size_bytes: 1_548_905_381,
        unpacked_bytes: 3_350_000_000,
        sha1: "c307c3301dc52635ebc78b943c39b3c377856ebc".into(),
        license_url: LICENSE.into(),
    }
}

/// Android 14 without Google services.
fn without_google() -> CatalogImage {
    CatalogImage {
        id: "android-34-default-arm64-v8a".into(),
        description: Description {
            api: "34".into(),
            abi: "arm64-v8a".into(),
            tag: "default".into(),
            // What the image says about itself. Google's index and the file
            // name call the same file revision 4.
            revision: "2".into(),
        },
        url: "https://dl.google.com/android/repository/sys-img/android/arm64-v8a-34_r04.zip".into(),
        size_bytes: 705_115_396,
        unpacked_bytes: 1_800_000_000,
        sha1: "d9f2011131919abe952814e041f16f317242c3fa".into(),
        license_url: LICENSE.into(),
    }
}

/// The same Android for Intel and AMD processors. It also runs apps that are
/// made only for ARM.
fn play_store_for_pc() -> CatalogImage {
    CatalogImage {
        id: "android-34-google_apis_playstore-x86_64".into(),
        description: Description {
            api: "34".into(),
            abi: "x86_64".into(),
            tag: "google_apis_playstore".into(),
            revision: "14".into(),
        },
        url: "https://dl.google.com/android/repository/sys-img/google_apis_playstore/x86_64-34_r14.zip".into(),
        size_bytes: 1_510_752_654,
        unpacked_bytes: 3_260_000_000,
        sha1: "01d32617fd1937e540faf8731d70cf50e35af854".into(),
        license_url: LICENSE.into(),
    }
}

/// Without Google services, and without a way to run apps for ARM.
fn without_google_for_pc() -> CatalogImage {
    CatalogImage {
        id: "android-34-default-x86_64".into(),
        description: Description {
            api: "34".into(),
            abi: "x86_64".into(),
            tag: "default".into(),
            // As above: Google's index says 4.
            revision: "2".into(),
        },
        url: "https://dl.google.com/android/repository/sys-img/android/x86_64-34_r04.zip".into(),
        size_bytes: 720_747_116,
        unpacked_bytes: 1_770_000_000,
        sha1: "5f6a249f9bc3b1b4c459b13ce2eb646c9680bed1".into(),
        license_url: LICENSE.into(),
    }
}
