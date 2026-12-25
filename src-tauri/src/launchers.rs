//! Android apps among the Mac's own apps.
//!
//! A launcher is a tiny app in the person's own Applications folder. It opens
//! the address `thabiphone://open/<package>` and ends. macOS starts ThabiPhone
//! for it or tells the one that runs, so nothing waits in the background. The
//! phone's page takes the wish once Android can open apps.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, PoisonError};

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use tauri::{AppHandle, Manager, Runtime};

use crate::apk::is_package_name;
use crate::core::AppState;
use crate::errors::EmulatorError;
use crate::{quit, windows};

/// Must match `Info.plist`.
const ADDRESS: &str = "thabiphone://open/";
/// Only an app with this key is a launcher of ThabiPhone. Its value is the package.
const MARKER: &str = "ThabiPhonePackage";
const FOLDER: &str = "Applications/ThabiPhone Apps";
const LONGEST_NAME: usize = 40;
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

/// The app whose launcher was opened, until the phone's page takes it.
#[derive(Default)]
pub struct Asked(Mutex<Option<String>>);

impl Asked {
    fn set(&self, package: String) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(package);
    }

    pub fn take(&self) -> Option<String> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }

    pub fn is_waiting(&self) -> bool {
        (self.0.lock().unwrap_or_else(PoisonError::into_inner)).is_some()
    }
}

/// macOS hands over the address of a launcher. Any other app and any web page
/// can send one too, so it can only open an app that is in the phone.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn on_opened<'a, R: Runtime>(app: &AppHandle<R>, addresses: impl Iterator<Item = &'a str>) {
    let Some(package) = addresses.filter_map(package_in).last() else {
        return;
    };
    if quit::is_closing(app) {
        return;
    }
    app.state::<Asked>().set(package.to_owned());
    // This also comes before the setup, which then opens the phone.
    if app.try_state::<AppState>().is_none() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let shown = match app.state::<AppState>().phone_for_app().await {
            Some(id) => windows::ask_phone(&app, &id),
            None => windows::open_manager(&app),
        };
        if let Err(error) = shown {
            tracing::error!(%error, "the phone could not be shown for an app");
        }
    });
}

fn package_in(address: &str) -> Option<&str> {
    (address.strip_prefix(ADDRESS)).filter(|package| is_package_name(package))
}

pub fn folder<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, EmulatorError> {
    let home =
        (app.path().home_dir()).map_err(|error| EmulatorError::Platform(error.to_string()))?;
    Ok(home.join(FOLDER))
}

/// The packages that have a launcher.
pub fn packages(folder: &Path) -> Vec<String> {
    launchers(folder)
        .into_iter()
        .map(|(package, _)| package)
        .collect()
}

fn launchers(folder: &Path) -> Vec<(String, PathBuf)> {
    // Usually there is no such folder.
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
        .flatten()
        // Not through a link, which can lead anywhere.
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ending| ending == "app"))
        .filter_map(|path| {
            let info = std::fs::read_to_string(path.join("Contents/Info.plist")).ok()?;
            Some((marked(&info)?.to_owned(), path))
        })
        .collect()
}

fn marked(info: &str) -> Option<&str> {
    let (_, rest) = info.split_once(&format!("<key>{MARKER}</key>"))?;
    let (package, _) = rest
        .trim_start()
        .strip_prefix("<string>")?
        .split_once('<')?;
    is_package_name(package).then_some(package)
}

/// Makes the launcher of an app, or makes it anew. `identifier` is ThabiPhone's
/// own, and `icon` a PNG as a `data:` address.
pub fn add(
    folder: &Path,
    identifier: &str,
    package: &str,
    name: &str,
    icon: &str,
) -> Result<(), EmulatorError> {
    if !is_package_name(package) {
        return Err(EmulatorError::AppNotFound);
    }
    let failed = || EmulatorError::io("Adding the app to the Mac");
    let name = match file_name(name) {
        name if name.is_empty() => package.to_owned(),
        name => name,
    };
    std::fs::create_dir_all(folder).map_err(failed())?;
    // Nobody sees a launcher that is only half there.
    let work = tempfile::Builder::new()
        .prefix(".new-")
        .tempdir_in(folder)
        .map_err(failed())?;
    let bundle = work.path().join("launcher");
    write(&bundle, identifier, package, &name).map_err(failed())?;
    if let Err(error) = draw(work.path(), &bundle, icon) {
        tracing::warn!(%error, package, "the launcher has no icon of its own");
    }

    remove(folder, package)?;
    // Another app can have the same name.
    let place = [format!("{name}.app"), format!("{name} ({package}).app")]
        .map(|name| folder.join(name))
        .into_iter()
        .find(|place| place.symlink_metadata().is_err())
        .ok_or_else(|| failed()(std::io::ErrorKind::AlreadyExists.into()))?;
    std::fs::rename(&bundle, &place).map_err(failed())
}

/// Deletes the launcher of an app, and nothing that ThabiPhone did not make.
pub fn remove(folder: &Path, package: &str) -> Result<(), EmulatorError> {
    for (found, path) in launchers(folder) {
        if found == package {
            std::fs::remove_dir_all(&path)
                .map_err(EmulatorError::io(format!("Deleting {}", path.display())))?;
        }
    }
    Ok(())
}

fn write(bundle: &Path, identifier: &str, package: &str, name: &str) -> std::io::Result<()> {
    let contents = bundle.join("Contents");
    std::fs::create_dir_all(contents.join("MacOS"))?;
    std::fs::create_dir_all(contents.join("Resources"))?;
    std::fs::write(contents.join("Info.plist"), info(identifier, package, name))?;
    let program = contents.join("MacOS/open");
    // The package has only letters, digits, dots and underscores.
    let script = format!("#!/bin/sh\nexec /usr/bin/open -b '{identifier}' '{ADDRESS}{package}'\n");
    std::fs::write(&program, script)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

/// Without `LSArchitecturePriority`, macOS may ask for Rosetta, because a script
/// does not say which processor it is for.
fn info(identifier: &str, package: &str, name: &str) -> String {
    let own = package.replace('_', "-");
    let name = (name.replace('&', "&amp;"))
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>{MARKER}</key>
  <string>{package}</string>
  <key>CFBundleIdentifier</key>
  <string>{identifier}.app.{own}</string>
  <key>CFBundleName</key>
  <string>{name}</string>
  <key>CFBundleDisplayName</key>
  <string>{name}</string>
  <key>CFBundleExecutable</key>
  <string>open</string>
  <key>CFBundleIconFile</key>
  <string>icon</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>1.0</string>
  <key>CFBundleVersion</key>
  <string>1</string>
  <key>LSArchitecturePriority</key>
  <array>
    <string>arm64</string>
    <string>x86_64</string>
  </array>
  <key>LSUIElement</key>
  <true/>
</dict>
</plist>
"#
    )
}

/// Turns the app's icon into one for the Mac, with a tool that macOS has.
fn draw(work: &Path, bundle: &Path, icon: &str) -> std::io::Result<()> {
    let picture = (icon.strip_prefix("data:image/png;base64,"))
        .and_then(|data| BASE64_STANDARD.decode(data).ok())
        .filter(|picture| picture.starts_with(PNG))
        .ok_or(std::io::ErrorKind::InvalidData)?;
    let file = work.join("icon.png");
    std::fs::write(&file, picture)?;
    let output = Command::new("/usr/bin/sips")
        .args(["-s", "format", "icns", "-z", "256", "256"])
        .arg(&file)
        .arg("--out")
        .arg(bundle.join("Contents/Resources/icon.icns"))
        .output()?;
    if output.status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ))
    }
}

/// The name of an app as a file name that is no path and not hidden.
fn file_name(name: &str) -> String {
    let plain: String = name
        .chars()
        // Signs without a width can turn a name around.
        .filter(|sign| !matches!(sign, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}'))
        .map(|sign| match sign {
            '/' | ':' | '\\' => ' ',
            sign if sign.is_control() => ' ',
            sign => sign,
        })
        .collect();
    let words = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    let shown = words.trim_start_matches(['.', ' ']);
    let short: String = shown.chars().take(LONGEST_NAME).collect();
    short.trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWN: &str = "com.thabiphone.desktop";

    #[test]
    fn an_address_names_one_app_and_nothing_else() {
        assert_eq!(package_in("thabiphone://open/org.App_1"), Some("org.App_1"));
        for address in [
            "thabiphone://open/",
            "thabiphone://open/app",
            "thabiphone://open/org.app/x",
            "thabiphone://open/org.app?x=1",
            "thabiphone://open/org.app';id;'",
            "thabiphone://open/org.app%20x",
            "thabiphone://close/org.app",
            "https://open/org.app",
        ] {
            assert_eq!(package_in(address), None, "{address}");
        }
    }

    #[test]
    fn a_name_becomes_a_safe_file_name() {
        assert_eq!(file_name("Google Maps"), "Google Maps");
        assert_eq!(file_name("../../etc: x"), "etc x");
        assert_eq!(file_name(".hidden\n"), "hidden");
        assert_eq!(file_name("a\u{202e}b"), "ab");
        assert_eq!(file_name("..//"), "");
        assert_eq!(file_name(&"é".repeat(300)).chars().count(), LONGEST_NAME);
    }

    /// Launchers are only for the Mac, and Windows forbids such a name.
    #[cfg(unix)]
    #[test]
    fn a_launcher_is_made_found_and_removed() {
        let place = tempfile::tempdir().unwrap();
        let folder = place.path().join("ThabiPhone Apps");
        assert!(packages(&folder).is_empty());

        add(&folder, OWN, "org.app", "Tom & <b>", "").unwrap();
        // A second time replaces it.
        add(&folder, OWN, "org.app", "Tom & <b>", "").unwrap();
        assert_eq!(packages(&folder), ["org.app"]);
        let contents = folder.join("Tom & <b>.app/Contents");
        let info = std::fs::read_to_string(contents.join("Info.plist")).unwrap();
        assert!(info.contains("<string>Tom &amp; &lt;b&gt;</string>"));
        assert_eq!(
            std::fs::read_to_string(contents.join("MacOS/open")).unwrap(),
            "#!/bin/sh\nexec /usr/bin/open -b 'com.thabiphone.desktop' 'thabiphone://open/org.app'\n"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let program = std::fs::metadata(contents.join("MacOS/open")).unwrap();
            assert_eq!(program.permissions().mode() & 0o777, 0o755);
        }

        // Another app with the same name gets its package into its own.
        add(&folder, OWN, "org.other", "Tom & <b>", "").unwrap();
        assert!(folder.join("Tom & <b> (org.other).app").exists());
        remove(&folder, "org.app").unwrap();
        assert_eq!(packages(&folder), ["org.other"]);
        // Nothing half made is left.
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    }

    #[test]
    fn an_app_of_the_person_is_neither_replaced_nor_removed() {
        let folder = tempfile::tempdir().unwrap();
        let foreign = folder.path().join("Maps.app/Contents");
        std::fs::create_dir_all(&foreign).unwrap();
        std::fs::write(foreign.join("Info.plist"), "<string>org.app</string>").unwrap();

        add(folder.path(), OWN, "org.app", "Maps", "").unwrap();
        assert_eq!(packages(folder.path()), ["org.app"]);
        remove(folder.path(), "org.app").unwrap();
        assert!(foreign.join("Info.plist").exists());
        assert!(packages(folder.path()).is_empty());
    }

    #[test]
    fn a_wrong_package_makes_nothing() {
        let folder = tempfile::tempdir().unwrap();
        assert!(add(folder.path(), OWN, "org.app'; id", "App", "").is_err());
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
    }
}
