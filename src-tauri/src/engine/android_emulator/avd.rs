//! Writes an Android Virtual Device definition: an `.ini` file that points to
//! a folder with a `config.ini`.
//!
//! Each device gets its own AVD home inside its ThabiPhone folder, so the
//! devices of Android Studio are never listed, used or changed.

use std::path::Path;

use super::sdk::Sdk;
use crate::engine::LaunchConfig;
use crate::errors::EmulatorError;
use crate::image::{Description, host_abi};

/// The name inside the device's own AVD home, where it cannot clash.
pub const NAME: &str = "thabiphone";
/// Holds the disks, inside the device's folder.
pub const FOLDER: &str = "thabiphone.avd";

pub fn write(sdk: &Sdk, config: &LaunchConfig) -> Result<(), EmulatorError> {
    let definition = definition(sdk, config)?;
    let image = Description::read(&config.system_image)?;
    if image.abi != host_abi() {
        return Err(EmulatorError::InvalidImage(format!(
            "it is made for {}, but this computer needs {}",
            image.abi,
            host_abi()
        )));
    }

    let folder = config.device_folder.join(FOLDER);

    std::fs::create_dir_all(&folder)
        .map_err(EmulatorError::io(format!("Creating {}", folder.display())))?;

    for (path, text) in [
        (
            config.device_folder.join(format!("{NAME}.ini")),
            format!(
                "avd.ini.encoding=UTF-8\npath={}\ntarget=android-{}\n",
                folder.display(),
                image.api
            ),
        ),
        (folder.join("config.ini"), definition),
    ] {
        std::fs::write(&path, text)
            .map_err(EmulatorError::io(format!("Writing {}", path.display())))?;
    }
    Ok(())
}

/// The image's folder as the emulator expects it: relative inside the SDK, and
/// in full anywhere else.
fn image_folder(sdk: &Sdk, folder: &Path) -> String {
    let path = folder.strip_prefix(sdk.root()).unwrap_or(folder);
    let path = path.display().to_string();
    // Windows takes both, and only one way of writing keeps saved states valid.
    let path = if cfg!(windows) {
        path.replace('\\', "/")
    } else {
        path
    };
    format!("{path}/")
}

/// Who draws Android's screen: the computer's own graphics chip, or the processor
/// where that chip cannot. Only a debug build can choose another way.
pub fn graphics(sdk: &Sdk, device_folder: &Path) -> String {
    let chosen = std::env::var("THABIPHONE_GPU").ok();
    let chosen = chosen.filter(|_| cfg!(debug_assertions));
    let way = if draws_with_processor(sdk, device_folder) {
        "swiftshader_indirect"
    } else {
        "host"
    };
    chosen.unwrap_or_else(|| way.into())
}

/// Written when the engine has found that the graphics chip is not enough.
const PROCESSOR_DRAWS: &str = "processor-draws";

/// Holds for one engine only, because the next one may know another way.
pub fn draws_with_processor(sdk: &Sdk, device_folder: &Path) -> bool {
    cfg!(windows)
        && std::fs::read_to_string(device_folder.join(PROCESSOR_DRAWS))
            .is_ok_and(|engine| engine_name(sdk).is_ok_and(|now| engine == now))
}

pub fn let_processor_draw(sdk: &Sdk, device_folder: &Path) -> Result<(), EmulatorError> {
    let path = device_folder.join(PROCESSOR_DRAWS);
    std::fs::write(&path, engine_name(sdk)?)
        .map_err(EmulatorError::io(format!("Writing {}", path.display())))
}

fn engine_name(sdk: &Sdk) -> Result<String, EmulatorError> {
    Ok(format!(
        "{} {}",
        sdk.emulator_version()?,
        sdk.emulator_build()?
    ))
}

/// The device's virtual hardware.
pub fn definition(sdk: &Sdk, config: &LaunchConfig) -> Result<String, EmulatorError> {
    let image_folder = image_folder(sdk, &config.system_image);
    let image = Description::read(&config.system_image)?;
    let architecture = if image.abi == "arm64-v8a" {
        "arm64"
    } else {
        &image.abi
    };
    // The computer's first camera. The engine uses it once, for the back, which
    // many apps insist on.
    let camera = if config.camera { "webcam0" } else { "none" };
    let microphone = if config.microphone { "yes" } else { "no" };
    let lines = [
        ("avd.ini.encoding", "UTF-8".to_owned()),
        ("AvdId", NAME.to_owned()),
        ("image.sysdir.1", image_folder),
        ("abi.type", image.abi.clone()),
        ("tag.id", image.tag.clone()),
        ("hw.cpu.arch", architecture.to_owned()),
        ("hw.cpu.ncore", config.cpu_cores.to_string()),
        ("hw.ramSize", config.memory_mb.to_string()),
        ("disk.dataPartition.size", format!("{}M", config.storage_mb)),
        ("hw.lcd.width", config.display_width.to_string()),
        ("hw.lcd.height", config.display_height.to_string()),
        ("hw.lcd.density", config.display_density.to_string()),
        ("hw.lcd.vsync", config.frame_rate.to_string()),
        ("hw.gpu.enabled", "yes".to_owned()),
        ("hw.gpu.mode", graphics(sdk, &config.device_folder)),
        ("hw.keyboard", "yes".to_owned()),
        // Unused hardware costs memory and, for the camera and microphone,
        // would make macOS ask the user for permission.
        ("hw.camera.back", camera.to_owned()),
        ("hw.camera.front", camera.to_owned()),
        ("hw.audioInput", microphone.to_owned()),
        ("hw.audioOutput", "yes".to_owned()),
        ("hw.sdCard", "no".to_owned()),
    ];
    Ok(lines
        .iter()
        .map(|(key, value)| format!("{key}={value}\n"))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::DeviceId;
    use crate::image::property;

    /// An SDK folder with an empty emulator file and one image description.
    fn sdk_with_image(folder: &Path, abi: &str) -> (Sdk, LaunchConfig) {
        let emulator = folder.join("emulator");
        let image = folder
            .join("system-images/android-34/google_apis")
            .join(abi);
        std::fs::create_dir_all(&emulator).unwrap();
        std::fs::create_dir_all(&image).unwrap();
        std::fs::write(
            emulator.join(format!("emulator{}", std::env::consts::EXE_SUFFIX)),
            "",
        )
        .unwrap();
        std::fs::write(
            image.join("source.properties"),
            format!(
                "AndroidVersion.ApiLevel=34\nSystemImage.Abi={abi}\nSystemImage.TagId=google_apis\nPkg.Revision=14\n"
            ),
        )
        .unwrap();

        let config = LaunchConfig {
            device_id: DeviceId("test".into()),
            cpu_cores: 2,
            memory_mb: 2048,
            display_width: 720,
            display_height: 1280,
            display_density: 320,
            frame_rate: 30,
            vulkan: false,
            camera: false,
            microphone: false,
            storage_mb: 8192,
            system_image: image,
            device_folder: folder.join("device"),
        };
        (Sdk::at(folder.into(), "adb".into(), false).unwrap(), config)
    }

    #[test]
    fn writes_the_chosen_configuration() {
        let folder = tempfile::tempdir().unwrap();
        let (sdk, config) = sdk_with_image(folder.path(), host_abi());

        write(&sdk, &config).unwrap();

        let pointer = std::fs::read_to_string(config.device_folder.join("thabiphone.ini")).unwrap();
        let avd = Path::new(property(&pointer, "path").unwrap());
        let text = std::fs::read_to_string(avd.join("config.ini")).unwrap();
        for (key, value) in [
            ("hw.ramSize", "2048"),
            ("hw.cpu.ncore", "2"),
            ("hw.lcd.width", "720"),
            ("hw.lcd.height", "1280"),
            ("hw.lcd.vsync", "30"),
            ("disk.dataPartition.size", "8192M"),
            ("abi.type", host_abi()),
        ] {
            assert_eq!(property(&text, key), Some(value), "{key}");
        }
        assert_eq!(
            sdk.root().join(property(&text, "image.sysdir.1").unwrap()),
            config.system_image
        );
    }

    /// A saved state only fits the very same text.
    #[test]
    fn without_camera_and_microphone_the_definition_stays_as_it_was() {
        let folder = tempfile::tempdir().unwrap();
        let (sdk, config) = sdk_with_image(folder.path(), host_abi());
        let abi = host_abi();
        let architecture = if abi == "arm64-v8a" { "arm64" } else { abi };

        assert_eq!(
            definition(&sdk, &config).unwrap(),
            format!(
                "avd.ini.encoding=UTF-8\n\
                 AvdId=thabiphone\n\
                 image.sysdir.1=system-images/android-34/google_apis/{abi}/\n\
                 abi.type={abi}\n\
                 tag.id=google_apis\n\
                 hw.cpu.arch={architecture}\n\
                 hw.cpu.ncore=2\n\
                 hw.ramSize=2048\n\
                 disk.dataPartition.size=8192M\n\
                 hw.lcd.width=720\n\
                 hw.lcd.height=1280\n\
                 hw.lcd.density=320\n\
                 hw.lcd.vsync=30\n\
                 hw.gpu.enabled=yes\n\
                 hw.gpu.mode=host\n\
                 hw.keyboard=yes\n\
                 hw.camera.back=none\n\
                 hw.camera.front=none\n\
                 hw.audioInput=no\n\
                 hw.audioOutput=yes\n\
                 hw.sdCard=no\n"
            )
        );
    }

    /// The definition is a part of what a saved state must fit.
    #[test]
    fn camera_and_microphone_each_change_the_definition() {
        let folder = tempfile::tempdir().unwrap();
        let (sdk, config) = sdk_with_image(folder.path(), host_abi());
        let values = |camera, microphone| {
            let config = LaunchConfig {
                camera,
                microphone,
                ..config.clone()
            };
            let text = definition(&sdk, &config).unwrap();
            ["hw.camera.back", "hw.camera.front", "hw.audioInput"]
                .map(|key| property(&text, key).unwrap().to_owned())
        };

        assert_eq!(values(true, false), ["webcam0", "webcam0", "no"]);
        assert_eq!(values(false, true), ["none", "none", "yes"]);
    }

    #[test]
    fn refuses_an_image_for_another_processor() {
        let folder = tempfile::tempdir().unwrap();
        let (sdk, config) = sdk_with_image(folder.path(), "armeabi-v7a");

        let error = write(&sdk, &config).unwrap_err();

        assert_eq!(error.code(), "invalid_image");
        assert!(!config.device_folder.exists());
    }

    #[test]
    fn an_image_can_be_outside_the_engine() {
        let folder = tempfile::tempdir().unwrap();
        let (_, config) = sdk_with_image(folder.path(), host_abi());
        let (engine, _) = sdk_with_image(&folder.path().join("engine"), host_abi());

        let text = definition(&engine, &config).unwrap();

        assert_eq!(
            Path::new(property(&text, "image.sysdir.1").unwrap()),
            config.system_image
        );
    }
}
