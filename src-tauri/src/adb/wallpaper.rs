//! What lies behind the icons of a desktop.

use std::path::Path;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde::{Deserialize, Serialize};

use super::desktop::HOME;
use super::{Adb, answer, finish};
use crate::errors::EmulatorError;

/// The pictures that Android reads itself.
pub const ENDINGS: [&str; 6] = ["jpg", "jpeg", "png", "heic", "heif", "webp"];
/// Far more than a photo has.
const LARGEST: u64 = 100 * 1024 * 1024;

/// The light of the lake.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Light {
    /// The one of the hour.
    Auto,
    Dawn,
    Day,
    Dusk,
    Night,
}

impl Light {
    fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Dawn => "dawn",
            Self::Day => "day",
            Self::Dusk => "dusk",
            Self::Night => "night",
        }
    }
}

/// What the desktop shows, for the time when Android does not show it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Wallpaper {
    Lake(Light),
    /// A JPEG as a `data:` address.
    Picture(String),
}

impl Wallpaper {
    /// The home app answers with a picture or the name of a light. A wallpaper
    /// that moves has neither.
    pub fn read(copy: &[u8]) -> Option<Self> {
        if copy.starts_with(&[0xff, 0xd8, 0xff]) {
            let picture = BASE64_STANDARD.encode(copy);
            return Some(Self::Picture(format!("data:image/jpeg;base64,{picture}")));
        }
        let name = std::str::from_utf8(copy).ok()?.trim();
        [
            Light::Auto,
            Light::Dawn,
            Light::Day,
            Light::Dusk,
            Light::Night,
        ]
        .into_iter()
        .find(|light| light.name() == name)
        .map(Self::Lake)
    }
}

impl Adb {
    /// The home app's own copy of what it shows, for `Wallpaper::read`.
    pub async fn wallpaper(&self) -> Result<Vec<u8>, EmulatorError> {
        let question = format!("content read --uri content://{HOME}/wallpaper");
        let output = finish(self.command().args(["exec-out", &question])).await?;
        Ok(output.stdout)
    }

    pub async fn set_lake(&self, light: Light) -> Result<(), EmulatorError> {
        self.choose_wallpaper(light.name()).await
    }

    /// Android fills its screen with the picture and keeps only that copy.
    pub async fn set_wallpaper(&self, picture: &Path) -> Result<(), EmulatorError> {
        let size = std::fs::metadata(picture)
            .map_err(EmulatorError::io(format!("Reading {}", picture.display())))?
            .len();
        if size > LARGEST {
            return Err(EmulatorError::Adb("This picture is too large.".into()));
        }
        let command = format!("content write --uri content://{HOME}/wallpaper");
        answer(self.send(&command, picture, |_| {}).await?)?;
        self.choose_wallpaper("picture").await
    }

    async fn choose_wallpaper(&self, choice: &str) -> Result<(), EmulatorError> {
        let said = self
            .shell(&format!(
                "content update --uri content://{HOME}/wallpaper --bind choice:s:{choice} 2>&1"
            ))
            .await?;
        match said.lines().find(|line| line.contains("rror")) {
            None => Ok(()),
            Some(problem) => {
                tracing::warn!(problem, choice, "wallpaper not changed");
                Err(EmulatorError::Adb(if choice == "picture" {
                    "Android cannot use this picture.".into()
                } else {
                    problem.trim().to_owned()
                }))
            }
        }
    }

    /// Opens what this Android has for choosing a wallpaper.
    pub async fn more_wallpapers(&self) -> Result<(), EmulatorError> {
        let said = self
            .shell("am start --windowingMode 5 -a android.intent.action.SET_WALLPAPER 2>&1")
            .await?;
        match said.lines().find(|line| line.starts_with("Error")) {
            Some(problem) => Err(EmulatorError::Adb(problem.to_owned())),
            None => Ok(()),
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_copy_is_a_picture_or_a_light() {
        assert_eq!(
            Wallpaper::read(b"dusk\n"),
            Some(Wallpaper::Lake(Light::Dusk))
        );
        assert_eq!(
            Wallpaper::read(&[0xff, 0xd8, 0xff, 0xe0]),
            Some(Wallpaper::Picture("data:image/jpeg;base64,/9j/4A==".into()))
        );
        assert_eq!(Wallpaper::read(b""), None);
        assert_eq!(Wallpaper::read(b"Error while accessing provider"), None);
    }

    #[tokio::test]
    async fn a_picture_arrives_before_it_is_chosen() {
        let folder = tempfile::tempdir().unwrap();
        let picture = folder.path().join("lake.jpg");
        std::fs::write(&picture, "a picture").unwrap();
        let adb = super::super::script::adb(
            folder.path(),
            r#"case "$*" in
*"content write"*/wallpaper) cat > "$0.picture";;
*choice:s:picture*) grep -q "a picture" "$0.picture" || echo "Error while accessing provider";;
*choice:s:dusk*) ;;
*) echo "Error";;
esac"#,
        );
        assert!(adb.set_wallpaper(&picture).await.is_ok());
        std::fs::write(&picture, "text").unwrap();
        assert!(adb.set_wallpaper(&picture).await.is_err());
        assert!(adb.set_lake(Light::Dusk).await.is_ok());
        assert!(adb.set_lake(Light::Night).await.is_err());
    }
}
