//! The rules around starting, stopping and deleting devices.
//!
//! The engine here only records what it is asked. It runs no Android and never
//! says that Android has booted; `tests/boot.rs` covers that with the real one.

use std::path::Path;
use std::sync::{Arc, Mutex};
#[cfg(unix)]
use std::time::Duration;

use async_trait::async_trait;
use tempfile::TempDir;
use thabiphone_lib::adb::Adb;
#[cfg(unix)]
use thabiphone_lib::config::NoteSettings;
use thabiphone_lib::core::AppState;
use thabiphone_lib::core::first_phone::Opening;
use thabiphone_lib::device::profile::{DeviceSettings, NewDevice, Resolution};
use thabiphone_lib::device::{DeviceId, DeviceStatus};
use thabiphone_lib::engine::input::{Input, Rotation};
use thabiphone_lib::engine::{
    EngineCapabilities, Frame, LaunchConfig, StopMode, VirtualizationBackend,
};
use thabiphone_lib::errors::EmulatorError;
use thabiphone_lib::image::{host_abi, library::ImageLibrary};
use tokio::sync::{mpsc, watch};

#[derive(Default)]
struct Recorder {
    started: Mutex<Vec<LaunchConfig>>,
    current: Mutex<Option<(DeviceId, watch::Sender<DeviceStatus>)>>,
    refuses_shutdown: Mutex<bool>,
    refuses_saving: Mutex<bool>,
    ended: Mutex<Vec<StopMode>>,
    failure: Mutex<Option<String>>,
    refuses_devices: Mutex<bool>,
    lacks_acceleration: Mutex<bool>,
    leftovers_ended: Mutex<u32>,
    screens: Mutex<Vec<mpsc::Sender<Frame>>>,
    inputs: Mutex<Vec<Input>>,
    clipboard: Mutex<String>,
    adb: Mutex<Option<Adb>>,
}

impl Recorder {
    fn set(&self, next: DeviceStatus) {
        let current = self.current.lock().unwrap();
        current.as_ref().unwrap().1.send_replace(next);
    }
}

#[async_trait]
impl VirtualizationBackend for Recorder {
    async fn capabilities(&self) -> Result<EngineCapabilities, EmulatorError> {
        unreachable!("not asked in these tests")
    }

    async fn ready(&self) -> Result<(), EmulatorError> {
        if *self.lacks_acceleration.lock().unwrap() {
            return Err(EmulatorError::AccelerationUnavailable("none".into()));
        }
        Ok(())
    }

    /// Only devices that have been started have a folder.
    fn device_problem(&self, device_folder: &Path) -> Option<String> {
        let refuses = *self.refuses_devices.lock().unwrap() && device_folder.exists();
        refuses.then(|| "made with a newer engine".into())
    }

    async fn start(&self, config: &LaunchConfig) -> Result<(), EmulatorError> {
        if self.active().await.is_some() {
            return Err(EmulatorError::EngineBusy);
        }
        std::fs::create_dir_all(&config.device_folder).unwrap();
        std::fs::write(config.device_folder.join("disk"), "data").unwrap();
        self.started.lock().unwrap().push(config.clone());
        *self.current.lock().unwrap() = Some((
            config.device_id.clone(),
            watch::Sender::new(DeviceStatus::Starting),
        ));
        Ok(())
    }

    async fn stop(&self, id: &DeviceId, mode: StopMode) -> Result<(), EmulatorError> {
        if mode == StopMode::Graceful && *self.refuses_shutdown.lock().unwrap() {
            return Err(EmulatorError::Engine("refused".into()));
        }
        if mode == StopMode::Save && *self.refuses_saving.lock().unwrap() {
            return Err(EmulatorError::Engine("not saved".into()));
        }
        match &*self.current.lock().unwrap() {
            Some((current, status)) if current == id => {
                self.ended.lock().unwrap().push(mode);
                status.send_replace(DeviceStatus::Stopped);
                Ok(())
            }
            _ => Err(EmulatorError::DeviceNotRunning),
        }
    }

    async fn start_failure(&self, _: &DeviceId) -> Option<String> {
        self.failure.lock().unwrap().clone()
    }

    async fn pause(&self, _: &DeviceId) -> Result<(), EmulatorError> {
        self.set(DeviceStatus::Paused);
        Ok(())
    }

    async fn resume(&self, _: &DeviceId) -> Result<(), EmulatorError> {
        self.set(DeviceStatus::Running);
        Ok(())
    }

    async fn status(&self, id: &DeviceId) -> Result<DeviceStatus, EmulatorError> {
        Ok(*self.watch(id).await?.borrow())
    }

    async fn watch(&self, id: &DeviceId) -> Result<watch::Receiver<DeviceStatus>, EmulatorError> {
        match &*self.current.lock().unwrap() {
            Some((current, status)) if current == id => Ok(status.subscribe()),
            _ => Err(EmulatorError::DeviceNotRunning),
        }
    }

    async fn active(&self) -> Option<DeviceId> {
        let current = self.current.lock().unwrap();
        let (id, status) = current.as_ref()?;
        status.borrow().is_active().then(|| id.clone())
    }

    async fn stop_leftovers(&self, _: &Path) {
        *self.leftovers_ended.lock().unwrap() += 1;
    }

    async fn frames(
        &self,
        _: &DeviceId,
        _: u32,
        _: u32,
    ) -> Result<mpsc::Receiver<Frame>, EmulatorError> {
        let (sender, receiver) = mpsc::channel(1);
        self.screens.lock().unwrap().push(sender);
        Ok(receiver)
    }

    async fn send(&self, _: &DeviceId, inputs: Vec<Input>) -> Result<(), EmulatorError> {
        self.inputs.lock().unwrap().extend(inputs);
        Ok(())
    }

    async fn rotate(&self, _: &DeviceId, _: Rotation) -> Result<(), EmulatorError> {
        unreachable!("not asked in these tests")
    }

    async fn screenshot(&self, _: &DeviceId) -> Result<Vec<u8>, EmulatorError> {
        Ok(Vec::new())
    }

    async fn clipboard(&self, _: &DeviceId) -> Result<mpsc::Receiver<String>, EmulatorError> {
        unreachable!("not asked in these tests")
    }

    async fn set_clipboard(&self, _: &DeviceId, text: String) -> Result<(), EmulatorError> {
        *self.clipboard.lock().unwrap() = text;
        Ok(())
    }

    async fn process(&self, id: &DeviceId) -> Result<u32, EmulatorError> {
        self.watch(id).await?;
        // Any process that exists will do.
        Ok(std::process::id())
    }

    async fn adb(&self, _: &DeviceId) -> Result<Adb, EmulatorError> {
        let adb = self.adb.lock().unwrap().clone();
        adb.ok_or(EmulatorError::DeviceNotRunning)
    }
}

struct Setup {
    folder: TempDir,
    engine: Arc<Recorder>,
    state: AppState,
}

impl Setup {
    /// Android's only player is in this state from now on.
    #[cfg(unix)]
    fn play(&self, state: &str) {
        self.answer(&format!(
            "AudioPlaybackConfiguration piid:79 state:{state} attr:"
        ));
    }

    /// Android answers everything with this from now on.
    #[cfg(unix)]
    fn answer(&self, text: &str) {
        use std::os::unix::fs::PermissionsExt;
        let adb = self.folder.path().join("adb-sound");
        std::fs::write(&adb, format!("#!/bin/sh\necho '{text}'\n")).unwrap();
        std::fs::set_permissions(&adb, std::fs::Permissions::from_mode(0o755)).unwrap();
        *self.engine.adb.lock().unwrap() = Some(Adb::new(adb, "emulator-5554".into()));
    }

    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        add_image(folder.path(), "34", "default");
        let engine = Arc::new(Recorder::default());
        let state = open(folder.path(), engine.clone());
        Self {
            folder,
            engine,
            state,
        }
    }

    async fn create(&self, name: &str) -> DeviceId {
        let image_id = self.state.images().unwrap().installed[0].id.clone();
        let device = NewDevice {
            image_id,
            storage_mb: 8192,
            settings: settings(name),
        };
        let devices = self.state.create_device(device).await.unwrap().devices;
        devices.last().unwrap().profile.id.clone()
    }

    async fn statuses(&self) -> Vec<DeviceStatus> {
        let devices = self.state.devices().await.unwrap().devices;
        devices.iter().map(|device| device.status).collect()
    }
}

/// Puts an Android into the SDK. `tag` is its kind.
fn add_image(folder: &Path, api: &str, tag: &str) {
    let image = folder.join(format!("sdk/android-{api}/{tag}/any"));
    std::fs::create_dir_all(&image).unwrap();
    let properties = format!(
        "Pkg.Revision=4\nAndroidVersion.ApiLevel={api}\nSystemImage.Abi={}\nSystemImage.TagId={tag}\n",
        host_abi()
    );
    std::fs::write(image.join("source.properties"), properties).unwrap();
    for name in ["system.img", "ramdisk.img", "kernel-ranchu"] {
        std::fs::write(image.join(name), "").unwrap();
    }
}

fn open(folder: &Path, engine: Arc<Recorder>) -> AppState {
    AppState::new(
        &folder.join("thabiphone.db"),
        Some(engine),
        ImageLibrary::new(folder.join("images"), Some(folder.join("sdk")), vec![]),
        folder.join("devices"),
    )
}

fn settings(name: &str) -> DeviceSettings {
    DeviceSettings {
        name: name.into(),
        memory_mb: 1536,
        cpu_cores: 1,
        resolution: Resolution::FullHd,
        frame_rate: 60,
        vulkan: true,
        camera: true,
        microphone: false,
    }
}

#[tokio::test]
async fn the_engine_gets_the_saved_configuration() {
    let setup = Setup::new();
    let id = setup.create("One").await;

    let status = setup.state.start_device(&id).await.unwrap();

    assert_eq!(*status.borrow(), DeviceStatus::Starting);
    let started = setup.engine.started.lock().unwrap();
    let config = &started[0];
    assert_eq!((config.memory_mb, config.cpu_cores), (1536, 1));
    assert_eq!((config.display_width, config.display_height), (1080, 1920));
    assert_eq!((config.frame_rate, config.storage_mb), (60, 8192));
    assert!(config.vulkan);
    assert!(config.camera && !config.microphone);
    assert_eq!(
        config.device_folder,
        setup.folder.path().join("devices").join(&id.0)
    );
}

#[tokio::test]
async fn only_one_device_runs_at_a_time() {
    let setup = Setup::new();
    let one = setup.create("One").await;
    let two = setup.create("Two").await;

    setup.state.start_device(&one).await.unwrap();
    let error = setup.state.start_device(&two).await.unwrap_err();
    assert_eq!(error.code(), "engine_busy");

    setup
        .state
        .stop_device(&one, StopMode::Graceful)
        .await
        .unwrap();
    setup.state.start_device(&two).await.unwrap();
    assert_eq!(
        setup.statuses().await,
        [DeviceStatus::Stopped, DeviceStatus::Starting]
    );
}

#[tokio::test]
async fn a_restart_starts_the_same_device_again() {
    let setup = Setup::new();
    let id = setup.create("One").await;

    setup.state.start_device(&id).await.unwrap();
    setup.state.restart_device(&id).await.unwrap();

    let started = setup.engine.started.lock().unwrap();
    assert_eq!(started.len(), 2);
    assert_eq!(started[0], started[1]);
}

/// A running device that rests while its window is minimized.
#[cfg(unix)]
async fn resting_setup() -> (Setup, DeviceId) {
    let setup = Setup::new();
    let id = setup.create("One").await;
    setup.state.start_device(&id).await.unwrap();
    setup.engine.set(DeviceStatus::Running);
    setup.play("idle");
    let mut settings = setup.state.settings().unwrap();
    settings.pause_when_minimized = true;
    setup.state.save_settings(&settings).unwrap();
    (setup, id)
}

#[cfg(unix)]
#[tokio::test]
async fn android_rests_only_when_the_person_wants_that() {
    let (setup, id) = resting_setup().await;
    let mut settings = setup.state.settings().unwrap();
    settings.pause_when_minimized = false;
    setup.state.save_settings(&settings).unwrap();
    assert!(setup.state.rest_device(&id, || true).await.unwrap());
    assert_eq!(setup.statuses().await, [DeviceStatus::Running]);

    settings.pause_when_minimized = true;
    setup.state.save_settings(&settings).unwrap();
    setup.engine.set(DeviceStatus::Starting);
    assert!(setup.state.rest_device(&id, || true).await.unwrap());
    assert_eq!(setup.statuses().await, [DeviceStatus::Starting]);

    setup.engine.set(DeviceStatus::Running);
    assert!(setup.state.rest_device(&id, || true).await.unwrap());
    assert_eq!(setup.statuses().await, [DeviceStatus::Paused]);
    setup.state.wake_device(&id).await.unwrap();
    assert_eq!(setup.statuses().await, [DeviceStatus::Running]);
}

#[cfg(unix)]
#[tokio::test]
async fn android_stays_awake_while_it_plays_or_a_developer_needs_it() {
    let (setup, id) = resting_setup().await;

    setup.play("started");
    assert!(!setup.state.rest_device(&id, || true).await.unwrap());
    assert_eq!(setup.statuses().await, [DeviceStatus::Running]);

    setup.play("paused");
    let mut settings = setup.state.settings().unwrap();
    settings.developer_mode = true;
    setup.state.save_settings(&settings).unwrap();
    assert!(!setup.state.rest_device(&id, || true).await.unwrap());
    assert_eq!(setup.statuses().await, [DeviceStatus::Running]);

    settings.developer_mode = false;
    setup.state.save_settings(&settings).unwrap();
    assert!(setup.state.rest_device(&id, || true).await.unwrap());
    assert_eq!(setup.statuses().await, [DeviceStatus::Paused]);
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn android_is_economical_behind_another_app_unless_it_plays() {
    let (setup, id) = resting_setup().await;
    // The engine of these tests is their own process.
    // SAFETY: it takes and returns numbers.
    let is_eased = || unsafe { libc::getpriority(libc::PRIO_DARWIN_PROCESS, 0) } != 0;
    let long = Duration::from_secs(3);

    setup.state.tend(long).await.unwrap();
    assert!(!is_eased(), "ThabiPhone is in front");

    setup.state.set_front(false);
    let next = setup.state.tend(Duration::from_secs(1)).await.unwrap();
    assert_eq!(next, Some(Duration::from_secs(1)));
    assert!(!is_eased(), "the person may come back");
    setup.play("started");
    setup.state.tend(long).await.unwrap();
    assert!(!is_eased(), "it plays");
    setup.play("idle");
    setup.state.tend(long).await.unwrap();
    assert!(is_eased());
    setup.play("started");
    setup.state.tend(long).await.unwrap();
    assert!(!is_eased(), "it plays again");

    setup.play("idle");
    setup.state.tend(long).await.unwrap();
    assert!(is_eased());
    setup.state.set_front(true);
    setup.state.come_back().await;
    assert!(!is_eased(), "the person is back");

    setup.state.set_front(false);
    setup.state.tend(long).await.unwrap();
    assert!(is_eased());
    setup.state.stop_device(&id, StopMode::Save).await.unwrap();
    assert!(!is_eased(), "saving is quick");
}

#[cfg(unix)]
#[tokio::test]
async fn android_sleeps_after_a_while_and_wakes_with_the_first_touch() {
    let (setup, id) = resting_setup().await;
    let minutes = |minutes: u64| Duration::from_secs(60 * minutes);

    // The space of deleted files goes back once a day, before all that.
    let folder = setup.folder.path().join("devices").join(&id.0);
    std::fs::create_dir_all(&folder).unwrap();
    let next = setup.state.tend(minutes(1)).await.unwrap();
    assert_eq!(next, Some(minutes(1)));
    assert!(!folder.join("tidied").exists());
    let next = setup.state.tend(minutes(2)).await.unwrap();
    assert_eq!(next, Some(minutes(1)));
    assert!(folder.join("tidied").exists());

    // What this Android says about its work is not readable, so it may be busy.
    let next = setup.state.tend(minutes(4)).await.unwrap();
    assert_eq!(next, Some(minutes(6)));
    assert_eq!(
        setup.state.tend(minutes(10)).await.unwrap(),
        Some(minutes(1))
    );
    assert_eq!(setup.statuses().await, [DeviceStatus::Running]);

    let net = "  eth0: 1 1 0 0 0 0 0 0 1 1 0 0 0 0 0 0";
    setup.answer(&format!("Wake Locks: size=0\n{net}\n\n{net}"));
    let mut settings = setup.state.settings().unwrap();
    settings.sleep_after_minutes = 0;
    setup.state.save_settings(&settings).unwrap();
    assert_eq!(setup.state.tend(minutes(90)).await.unwrap(), None);
    assert_eq!(setup.statuses().await, [DeviceStatus::Running]);

    settings.sleep_after_minutes = 10;
    setup.state.save_settings(&settings).unwrap();
    assert_eq!(setup.state.tend(minutes(10)).await.unwrap(), None);
    assert_eq!(setup.statuses().await, [DeviceStatus::Paused]);
    setup.state.send_input(&id, Vec::new()).await.unwrap();
    assert_eq!(setup.statuses().await, [DeviceStatus::Running]);
}

#[cfg(unix)]
#[tokio::test]
async fn android_stays_awake_for_notifications_and_learns_who_may_send_them() {
    let setup = Setup::new();
    let image_id = setup.state.images().unwrap().installed[0].id.clone();
    let device = NewDevice {
        image_id,
        storage_mb: 8192,
        settings: DeviceSettings {
            resolution: Resolution::Desktop,
            ..settings("One")
        },
    };
    let devices = setup.state.create_device(device).await.unwrap().devices;
    let id = devices[0].profile.id.clone();
    setup.state.start_device(&id).await.unwrap();
    setup.engine.set(DeviceStatus::Running);
    let net = "  eth0: 1 1 0 0 0 0 0 0 1 1 0 0 0 0 0 0";
    setup.answer(&format!("Wake Locks: size=0\n{net}\n\n{net}"));
    let mut settings = setup.state.settings().unwrap();
    settings.pause_when_minimized = true;
    setup.state.save_settings(&settings).unwrap();
    let long = Duration::from_secs(90 * 60);
    let folder = setup.folder.path().join("devices").join(&id.0);
    std::fs::create_dir_all(&folder).unwrap();
    // The disk had its turn today.
    std::fs::write(folder.join("tidied"), "").unwrap();
    let allowed = folder.join("notes");

    let mut notes = NoteSettings {
        on: true,
        apps: vec!["org.chat".into()],
    };
    setup.state.save_note_settings(&notes).unwrap();
    setup.state.tell_about_notes(&id).await.unwrap();
    assert_eq!(std::fs::read_to_string(&allowed).unwrap(), "org.chat");
    assert_eq!(setup.state.tend(long).await.unwrap(), None);
    assert!(setup.state.rest_device(&id, || true).await.unwrap());
    assert_eq!(setup.statuses().await, [DeviceStatus::Running]);

    notes.on = false;
    setup.state.save_note_settings(&notes).unwrap();
    setup.state.tell_about_notes(&id).await.unwrap();
    assert!(!allowed.exists());
    setup.state.tend(long).await.unwrap();
    assert_eq!(setup.statuses().await, [DeviceStatus::Paused]);
}

#[cfg(unix)]
#[tokio::test]
async fn a_window_that_comes_back_finds_android_awake() {
    use std::sync::atomic::{AtomicU8, Ordering};
    let (setup, id) = resting_setup().await;

    assert!(setup.state.rest_device(&id, || false).await.unwrap());
    assert_eq!(setup.statuses().await, [DeviceStatus::Running]);

    // It comes back while Android is being paused.
    let asked = AtomicU8::new(0);
    let is_hidden = || asked.fetch_add(1, Ordering::Relaxed) == 0;
    assert!(setup.state.rest_device(&id, is_hidden).await.unwrap());
    assert_eq!(asked.into_inner(), 2);
    assert_eq!(setup.statuses().await, [DeviceStatus::Running]);
}

#[tokio::test]
async fn the_list_tells_what_a_device_takes_on_the_disk() {
    let setup = Setup::new();
    let id = setup.create("One").await;
    let size = async || setup.state.devices().await.unwrap().devices[0].storage_bytes;
    assert_eq!(size().await, None);

    setup.state.start_device(&id).await.unwrap();

    assert!(size().await.unwrap() > 0);
}

#[tokio::test]
async fn a_running_device_cannot_be_edited_or_deleted() {
    let setup = Setup::new();
    let id = setup.create("One").await;
    setup.state.start_device(&id).await.unwrap();

    let edited = setup.state.update_device(&id, settings("Two")).await;
    assert_eq!(edited.unwrap_err().code(), "device_running");
    let deleted = setup.state.delete_device(&id).await;
    assert_eq!(deleted.unwrap_err().code(), "device_running");
}

#[tokio::test]
async fn deleting_a_device_deletes_its_files_only() {
    let setup = Setup::new();
    let one = setup.create("One").await;
    let two = setup.create("Two").await;
    for id in [&one, &two] {
        setup.state.start_device(id).await.unwrap();
        setup
            .state
            .stop_device(id, StopMode::Graceful)
            .await
            .unwrap();
    }

    setup.state.delete_device(&one).await.unwrap();

    let devices = setup.folder.path().join("devices");
    assert!(!devices.join(&one.0).exists());
    assert!(devices.join(&two.0).join("disk").exists());

    // An id is never used as a path before the database knows it.
    let error = setup.state.delete_device(&DeviceId("..".into())).await;
    assert_eq!(error.unwrap_err().code(), "device_not_found");
    assert!(devices.exists());
}

#[tokio::test]
async fn quitting_ends_android_and_allows_no_new_start() {
    let setup = Setup::new();
    let id = setup.create("One").await;
    setup.state.start_device(&id).await.unwrap();

    // Android refuses, so ThabiPhone stays open and usable.
    *setup.engine.refuses_shutdown.lock().unwrap() = true;
    let refused = setup.state.stop_active_device(StopMode::Graceful).await;
    assert_eq!(refused.unwrap_err().code(), "engine");
    assert_eq!(setup.state.active_device().await, Some(id.clone()));

    setup
        .state
        .stop_active_device(StopMode::Force)
        .await
        .unwrap();
    assert_eq!(setup.state.active_device().await, None);
    let error = setup.state.start_device(&id).await.unwrap_err();
    assert_eq!(error.code(), "quitting");
}

#[tokio::test]
async fn a_device_starts_again_after_only_its_window_closed() {
    let setup = Setup::new();
    let id = setup.create("One").await;
    setup.state.start_device(&id).await.unwrap();
    setup.state.close_active_device().await.unwrap();

    setup.state.allow_starts();

    setup.state.start_device(&id).await.unwrap();
    assert_eq!(setup.state.active_device().await, Some(id));
}

#[tokio::test]
async fn a_failed_start_tells_the_engines_reason() {
    let setup = Setup::new();
    let id = setup.create("One").await;
    setup.state.start_device(&id).await.unwrap();
    setup.engine.set(DeviceStatus::Failed);
    let problem = async || {
        let device = setup.state.devices().await.unwrap().devices.remove(0);
        device.problem.unwrap()
    };
    assert!(problem().await.contains("ended unexpectedly"));

    *setup.engine.failure.lock().unwrap() = Some("Not enough space".into());

    let problem = problem().await;
    assert!(
        problem.contains("reported: Not enough space. "),
        "{problem}"
    );
    assert!(problem.contains(&id.0), "{problem}");
}

#[tokio::test]
async fn closing_saves_android_if_wanted_and_shuts_it_down_if_that_fails() {
    for (wanted, refused, mode) in [
        (false, false, StopMode::Graceful),
        (true, false, StopMode::Save),
        (true, true, StopMode::Graceful),
    ] {
        let setup = Setup::new();
        let id = setup.create("One").await;
        let mut settings = setup.state.settings().unwrap();
        settings.continue_android = wanted;
        setup.state.save_settings(&settings).unwrap();
        *setup.engine.refuses_saving.lock().unwrap() = refused;
        setup.state.start_device(&id).await.unwrap();

        setup.state.close_active_device().await.unwrap();

        assert_eq!(*setup.engine.ended.lock().unwrap(), [mode]);
        assert_eq!(setup.state.active_device().await, None);
    }
}

#[tokio::test]
async fn a_second_thabiphone_leaves_the_first_ones_devices_alone() {
    let setup = Setup::new();
    let id = setup.create("One").await;
    let engine = Arc::new(Recorder::default());
    let second = open(setup.folder.path(), engine.clone());

    let error = second.start_device(&id).await.unwrap_err();
    assert_eq!(error.code(), "already_open");
    let error = second.delete_device(&id).await.unwrap_err();
    assert_eq!(error.code(), "already_open");
    second.stop_leftovers().await;
    assert_eq!(*engine.leftovers_ended.lock().unwrap(), 0);

    setup.state.stop_leftovers().await;
    assert_eq!(*setup.engine.leftovers_ended.lock().unwrap(), 1);
}

#[tokio::test]
async fn the_next_thabiphone_takes_over_after_the_first_has_ended() {
    let Setup {
        folder,
        engine,
        state,
    } = Setup::new();
    let image_id = state.images().unwrap().installed[0].id.clone();
    let device = NewDevice {
        image_id,
        storage_mb: 16384,
        settings: settings("One"),
    };
    let before = state.create_device(device).await.unwrap().devices;
    drop(state);

    let next = open(folder.path(), engine);
    assert_eq!(next.devices().await.unwrap().devices, before);
    let left = next.delete_device(&before[0].profile.id).await.unwrap();
    assert!(left.devices.is_empty());
}

#[tokio::test]
async fn an_image_in_use_cannot_disappear_unnoticed() {
    let setup = Setup::new();
    let id = setup.create("One").await;
    let image = setup.state.images().unwrap().installed[0].id.clone();

    let error = setup.state.remove_image(&image).unwrap_err();
    assert_eq!(error.code(), "image_in_use");
    assert!(error.to_string().contains("One"), "{error}");

    // Android Studio can still remove it.
    std::fs::remove_dir_all(setup.folder.path().join("sdk")).unwrap();
    let device = setup.state.devices().await.unwrap().devices.remove(0);
    assert_eq!(device.android, None);
    assert!(device.problem.unwrap().contains("no longer"));
    let error = setup.state.start_device(&id).await.unwrap_err();
    assert_eq!(error.code(), "image_not_found");
}

#[tokio::test]
async fn a_new_screen_ends_requests_for_the_old_one() {
    let setup = Setup::new();
    let id = setup.create("One").await;
    let old = setup.state.open_screen(&id, 720, 1280).await.unwrap();

    // The picture stands still, so this request waits until the window is
    // resized.
    let (ended, new) = tokio::join!(setup.state.next_frame(old), async {
        tokio::task::yield_now().await;
        setup.state.open_screen(&id, 360, 640).await.unwrap()
    });
    assert!(ended.is_none());
    assert!(setup.state.next_frame(old).await.is_none());

    let engine = setup.engine.screens.lock().unwrap().clone();
    assert!(engine[0].is_closed(), "the engine still copies pictures");
    let frame = Frame {
        width: 0,
        height: 0,
        rotation: Rotation::Portrait,
        sequence: 5,
        pixels: vec![],
        skipped: 0,
    };
    engine[1].send(frame).await.unwrap();
    assert_eq!(setup.state.next_frame(new).await.unwrap().sequence, 5);

    // Closing the old one again must not close the new one.
    setup.state.close_screen(old);
    assert!(!engine[1].is_closed());
    setup.state.close_screen(new);
    assert!(engine[1].is_closed());
}

#[tokio::test]
async fn pasting_sets_the_clipboard_before_the_keys() {
    let setup = Setup::new();
    let id = setup.create("One").await;

    setup.state.paste(&id, "Moni".into()).await.unwrap();

    assert_eq!(*setup.engine.clipboard.lock().unwrap(), "Moni");
    let keys: Vec<_> = setup
        .engine
        .inputs
        .lock()
        .unwrap()
        .iter()
        .map(|input| match input {
            Input::Key { key, down } => (key.clone(), *down),
            other => panic!("not a key: {other:?}"),
        })
        .collect();
    let key = |name: &str, down| (name.to_owned(), down);
    assert_eq!(
        keys,
        [
            key("Control", true),
            key("v", true),
            key("v", false),
            key("Control", false)
        ]
    );
}

#[tokio::test]
async fn a_dark_screen_is_not_saved_as_a_picture() {
    let setup = Setup::new();
    let id = setup.create("One").await;
    let folder = setup.folder.path().join("pictures");

    let error = setup.state.save_screenshot(&id, &folder).await.unwrap_err();

    assert_eq!(error.code(), "screen_off");
    assert!(!folder.exists());
}

#[tokio::test]
async fn the_last_started_device_is_remembered() {
    let setup = Setup::new();
    let one = setup.create("One").await;
    setup.create("Two").await;
    assert_eq!(setup.state.devices().await.unwrap().last, None);
    assert_eq!(setup.state.device_to_open().await, None);

    setup.state.start_device(&one).await.unwrap();
    assert_eq!(setup.state.devices().await.unwrap().last, Some(one.clone()));
    assert_eq!(setup.state.device_to_open().await, Some(one.clone()));

    setup
        .state
        .stop_device(&one, StopMode::Graceful)
        .await
        .unwrap();
    let left = setup.state.delete_device(&one).await.unwrap();
    assert_eq!(left.last, None);
    assert_eq!(setup.state.device_to_open().await, None);
}

#[tokio::test]
async fn no_device_opens_when_the_person_turned_that_off_or_its_image_is_gone() {
    let setup = Setup::new();
    let one = setup.create("One").await;
    setup.state.start_device(&one).await.unwrap();
    let mut settings = setup.state.settings().unwrap();
    settings.start_last_device = false;
    setup.state.save_settings(&settings).unwrap();
    assert_eq!(setup.state.device_to_open().await, None);

    settings.start_last_device = true;
    setup.state.save_settings(&settings).unwrap();
    std::fs::remove_dir_all(setup.folder.path().join("sdk")).unwrap();
    assert_eq!(setup.state.device_to_open().await, None);
}

#[tokio::test]
async fn the_first_start_brings_exactly_one_phone_along() {
    let setup = Setup::new();

    let Opening::Phone(id) = setup.state.opening().await else {
        panic!("no phone");
    };
    setup.state.start_device(&id).await.unwrap();

    let devices = setup.state.devices().await.unwrap().devices;
    assert_eq!(devices.len(), 1);
    let device = &devices[0].profile.device;
    assert_eq!(device.settings.name, "ThabiPhone");
    assert_eq!(device.storage_mb, 8192);
    assert_eq!(device.settings.frame_rate, 30);
    assert!(!device.settings.vulkan);
    assert!(!device.settings.camera && !device.settings.microphone);

    // The next start of ThabiPhone, and the first window asking once more.
    assert_eq!(setup.state.opening().await, Opening::Phone(id.clone()));
    assert_eq!(setup.state.create_first_phone().await.unwrap(), id);
    assert_eq!(setup.statuses().await.len(), 1);
}

#[tokio::test]
async fn the_first_phone_has_the_play_store_if_an_installed_android_has_it() {
    let setup = Setup::new();
    let sdk = setup.folder.path();
    add_image(sdk, "37", "google_apis");
    add_image(sdk, "34", "google_apis_playstore");
    // Newer, but it needs more memory.
    add_image(sdk, "37", "google_apis_playstore");

    let id = setup.state.create_first_phone().await.unwrap();

    let devices = setup.state.devices().await.unwrap().devices;
    assert_eq!(devices[0].profile.id, id);
    assert!(devices[0].play_store);
    let image = &devices[0].profile.device.image_id;
    assert_eq!(image, "android-34/google_apis_playstore/any");
}

#[tokio::test]
async fn phones_that_the_engine_refuses_stay_and_a_new_one_is_created() {
    let setup = Setup::new();
    let old = setup.create("Old").await;
    setup.state.start_device(&old).await.unwrap();
    setup
        .state
        .stop_device(&old, StopMode::Graceful)
        .await
        .unwrap();
    *setup.engine.refuses_devices.lock().unwrap() = true;

    let error = setup.state.start_device(&old).await.unwrap_err();
    assert_eq!(error.code(), "device_refused");
    let Opening::Phone(new) = setup.state.opening().await else {
        panic!("no phone");
    };

    assert_ne!(new, old);
    let devices = setup.state.devices().await.unwrap().devices;
    assert_eq!(devices.len(), 2);
    assert!(devices[0].problem.as_ref().unwrap().contains("newer"));
    let disk = setup
        .folder
        .path()
        .join("devices")
        .join(&old.0)
        .join("disk");
    assert_eq!(std::fs::read_to_string(disk).unwrap(), "data");
    // The person can still delete it.
    setup.state.delete_device(&old).await.unwrap();
}

#[tokio::test]
async fn a_first_phone_that_cannot_run_is_not_created() {
    let setup = Setup::new();
    *setup.engine.lacks_acceleration.lock().unwrap() = true;
    assert_eq!(setup.state.opening().await, Opening::FirstPhone);
    let error = setup.state.create_first_phone().await.unwrap_err();
    assert_eq!(error.code(), "acceleration_unavailable");

    *setup.engine.lacks_acceleration.lock().unwrap() = false;
    let sdk = setup.folder.path().join("sdk");
    let hidden = setup.folder.path().join("hidden");
    std::fs::rename(&sdk, &hidden).unwrap();
    assert_eq!(setup.state.opening().await, Opening::FirstPhone);
    let error = setup.state.create_first_phone().await.unwrap_err();
    assert_eq!(error.code(), "no_android");
    assert!(setup.statuses().await.is_empty());
    assert!(
        std::fs::read_dir(setup.folder.path().join("devices"))
            .unwrap()
            .all(|entry| { entry.unwrap().file_type().unwrap().is_file() })
    );

    // Once the reason is gone, trying again is enough.
    std::fs::rename(&hidden, &sdk).unwrap();
    setup.state.create_first_phone().await.unwrap();
    assert_eq!(setup.statuses().await.len(), 1);
}

/// What the first installed ThabiPhone finds after development used an Android
/// that only Android Studio has.
#[tokio::test]
async fn a_phone_without_its_android_stays_and_a_new_one_comes_along() {
    let setup = Setup::new();
    let old = setup.create("ThabiPhone").await;
    setup.state.start_device(&old).await.unwrap();
    let stopped = setup.state.stop_device(&old, StopMode::Graceful);
    stopped.await.unwrap();
    let sdk = setup.folder.path().join("sdk/android-34");
    std::fs::remove_dir_all(sdk.join("default")).unwrap();

    // No Android at all: the first window offers it, and nothing is created.
    assert_eq!(setup.state.opening().await, Opening::FirstPhone);
    let error = setup.state.create_first_phone().await.unwrap_err();
    assert_eq!(error.code(), "no_android");
    assert_eq!(setup.statuses().await.len(), 1);

    add_image(setup.folder.path(), "34", "another");
    let new = setup.state.create_first_phone().await.unwrap();
    setup.state.start_device(&new).await.unwrap();

    let devices = setup.state.devices().await.unwrap().devices;
    let names = devices
        .iter()
        .map(|device| device.profile.device.settings.name.as_str());
    assert_eq!(names.collect::<Vec<_>>(), ["ThabiPhone", "ThabiPhone 2"]);
    assert_eq!(
        (&devices[0].profile.id, &devices[1].profile.id),
        (&old, &new)
    );
    let problem = devices[0].problem.as_ref().unwrap();
    assert!(problem.contains("no longer on this computer"), "{problem}");
    let disk = setup.folder.path().join("devices").join(&old.0);
    assert_eq!(std::fs::read_to_string(disk.join("disk")).unwrap(), "data");
    // From now on the new one opens.
    assert_eq!(setup.state.opening().await, Opening::Phone(new));
    assert_eq!(setup.statuses().await.len(), 2);
}

#[tokio::test]
async fn one_phone_with_its_android_is_enough() {
    let setup = Setup::new();
    let lost = setup.create("Lost").await;
    std::fs::remove_dir_all(setup.folder.path().join("sdk/android-34/default")).unwrap();
    add_image(setup.folder.path(), "34", "another");
    let good = setup.create("Good").await;

    // Neither has been started, so the person chooses in the manager.
    assert_eq!(setup.state.opening().await, Opening::Manager);
    setup.state.start_device(&good).await.unwrap();
    assert_eq!(setup.state.opening().await, Opening::Phone(good));
    let error = setup.state.start_device(&lost).await.unwrap_err();
    assert_eq!(error.code(), "image_not_found");
    assert_eq!(setup.statuses().await.len(), 2);
}

/// A shell script takes the place of adb, with a folder as Android's storage.
#[cfg(unix)]
#[tokio::test]
async fn a_chosen_app_is_installed_listed_and_removed() {
    use std::os::unix::fs::PermissionsExt;

    let setup = Setup::new();
    let id = setup.create("Phone").await;
    let folder = setup.folder.path();
    let apk = folder.join("tiny.apk");
    std::fs::copy("tests/fixtures/tiny.apk", &apk).unwrap();
    let adb = folder.join("adb");
    let script = r#"#!/bin/sh
cd "$(dirname "$0")"
case "$*" in
*"cmd package install"*) cat > base.apk; echo Success;;
*"pm list packages"*) [ ! -f base.apk ] || echo "package:$PWD/base.apk=android.appsecurity.cts.tinyapp";;
*"unzip -p"*) echo read >> reads; eval "$4";;
*"pm uninstall"*) mv base.apk removed.apk; echo Success;;
*) echo "unexpected: $*" >&2; exit 1;;
esac
"#;
    std::fs::write(&adb, script).unwrap();
    std::fs::set_permissions(&adb, std::fs::Permissions::from_mode(0o755)).unwrap();

    let error = setup.state.applications(&id).await.unwrap_err();
    assert_eq!(error.code(), "device_not_running");
    *setup.engine.adb.lock().unwrap() = Some(Adb::new(adb, "emulator-5554".into()));
    let error = setup
        .state
        .install_chosen("main", &id, |_| {})
        .await
        .unwrap_err();
    assert_eq!(error.code(), "no_apk_chosen");

    let file = setup.state.choose_apk("main", apk.clone()).await.unwrap();
    // What one window shows is never installed from the other.
    let error = setup
        .state
        .install_chosen("phone", &id, |_| {})
        .await
        .unwrap_err();
    assert_eq!(error.code(), "no_apk_chosen");
    let installed = setup
        .state
        .install_chosen("main", &id, |_| {})
        .await
        .unwrap();
    assert_eq!(installed, file.app);
    assert_eq!(setup.state.applications(&id).await.unwrap(), [file.app]);
    setup.state.applications(&id).await.unwrap();
    let reads = std::fs::read_to_string(folder.join("reads")).unwrap();
    assert_eq!(reads.lines().count(), 2, "an app is only read once");

    let left = setup
        .state
        .uninstall_application(&id, &installed.package)
        .await
        .unwrap();
    assert!(left.is_empty());

    // The newest event is first, and other devices have their own history.
    let history = setup.state.history(&id).unwrap();
    let actions: Vec<_> = history.iter().map(|event| event.action.as_str()).collect();
    assert_eq!(actions, ["removed", "installed"]);
    for event in &history {
        assert_eq!((&event.name, event.version_code), (&installed.name, 10));
    }
    let other = setup.create("Other").await;
    assert!(setup.state.history(&other).unwrap().is_empty());

    // Another file under the same name is not what the person agreed to.
    std::fs::write(&apk, "something else").unwrap();
    let error = setup
        .state
        .install_chosen("main", &id, |_| {})
        .await
        .unwrap_err();
    assert_eq!(error.code(), "invalid_apk");
    assert!(!folder.join("base.apk").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn usage_tells_only_what_was_measured() {
    let setup = Setup::new();
    let id = setup.create("One").await;
    let error = setup.state.usage(&id).await.unwrap_err();
    assert_eq!(error.code(), "device_not_running");

    setup.state.start_device(&id).await.unwrap();
    let folder = setup.folder.path().join("devices").join(&id.0);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("disk"), vec![1; 50_000]).unwrap();

    let first = setup.state.usage(&id).await.unwrap();
    assert!(first.reading.computer.memory_bytes > 0);
    assert!(first.storage_bytes >= 50_000);
    // There is nothing to compare with yet, and Android does not answer.
    assert_eq!(
        (first.reading.computer.cpu_percent, first.reading.phone),
        (None, None)
    );
    let second = setup.state.usage(&id).await.unwrap();
    assert!(second.reading.computer.cpu_percent.is_some());
    // The bar and the Devices page show one and the same reading.
    assert_eq!(setup.state.load(&id).await.unwrap(), second.reading);
}

/// Stands in for adb and keeps what arrives in the folder `phone`.
#[cfg(unix)]
#[tokio::test]
async fn dropped_files_are_copied_and_one_failure_does_not_stop_the_rest() {
    use std::os::unix::fs::PermissionsExt;

    let setup = Setup::new();
    let id = setup.create("Phone").await;
    let folder = setup.folder.path();
    let adb = folder.join("adb");
    std::fs::write(
        &adb,
        r#"#!/bin/sh
for last; do :; done
case "$last" in
*bad*) cat > /dev/null; echo "cat: No space left on device" >&2; exit 1;;
*"cat >"*) wc -c | tr -d ' ' > "$0.size";;
stat*) cat "$0.size";;
esac
"#,
    )
    .unwrap();
    std::fs::set_permissions(&adb, std::fs::Permissions::from_mode(0o755)).unwrap();
    let files = ["one.txt", "bad.txt", "two.txt"].map(|name| {
        let path = folder.join(name);
        std::fs::write(&path, name).unwrap();
        path
    });

    let error = setup
        .state
        .drop_files("main", vec![folder.to_owned()])
        .unwrap_err();
    assert_eq!(error.code(), "folder_dropped");
    setup.state.drop_files("main", files.to_vec()).unwrap();
    let error = setup
        .state
        .send_dropped("main", &id, |_| {})
        .await
        .unwrap_err();
    assert_eq!(error.code(), "device_not_running");
    *setup.engine.adb.lock().unwrap() = Some(Adb::new(adb, "emulator-5554".into()));
    let last = std::sync::Mutex::new(None);
    let result = setup
        .state
        .send_dropped("main", &id, |progress| {
            *last.lock().unwrap() = Some((progress.done, progress.total));
        })
        .await
        .unwrap();

    assert_eq!(result.copied, ["one.txt", "two.txt"]);
    assert_eq!(result.failed.len(), 1);
    assert_eq!(result.failed[0].name, "bad.txt");
    assert!(result.failed[0].reason.contains("No space left"));
    assert_eq!(last.into_inner().unwrap(), Some((21, 21)));
    let error = setup
        .state
        .send_dropped("main", &id, |_| {})
        .await
        .unwrap_err();
    assert_eq!(error.code(), "no_files_dropped");
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn a_video_keeps_the_computers_screen_on_only_in_front() {
    let (setup, id) = resting_setup().await;
    let video = "  SCREEN_BRIGHT_WAKE_LOCK \"WindowManager/displayId:0\" ACQ=-5s";
    let minute = Duration::from_secs(60);
    let mut screen = None;

    setup.answer(video);
    let next = setup.state.watch(&mut screen, Duration::ZERO).await;
    assert_eq!(next.unwrap(), Some(Duration::from_secs(45)));
    assert!(screen.is_none(), "the person does something");
    setup.state.watch(&mut screen, minute).await.unwrap();
    assert!(screen.is_some());

    setup.answer("");
    setup.state.watch(&mut screen, minute).await.unwrap();
    assert!(screen.is_none(), "the video has ended");

    setup.answer(video);
    setup.state.watch(&mut screen, minute).await.unwrap();
    assert!(screen.is_some());
    setup.state.set_front(false);
    let next = setup.state.watch(&mut screen, minute).await.unwrap();
    assert!(screen.is_none(), "another app is in front");
    assert_eq!(next, None, "nobody asks Android meanwhile");

    setup.state.set_front(true);
    setup.state.watch(&mut screen, minute).await.unwrap();
    assert!(screen.is_some());
    setup.engine.set(DeviceStatus::Paused);
    setup.state.watch(&mut screen, minute).await.unwrap();
    assert!(screen.is_none(), "Android sleeps");

    setup.engine.set(DeviceStatus::Running);
    setup.state.watch(&mut screen, minute).await.unwrap();
    assert!(screen.is_some());
    setup.state.stop_device(&id, StopMode::Save).await.unwrap();
    setup.state.watch(&mut screen, minute).await.unwrap();
    assert!(screen.is_none(), "Android is shut down");
}
