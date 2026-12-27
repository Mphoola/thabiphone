//! Owns one emulator process, from launch until it has exited.

use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use tokio::process::{Child, Command};
use tokio::sync::{Mutex, OnceCell, mpsc, watch};
use tokio::time::{sleep, timeout};

use super::control::{Control, Report, RunState};
use super::input::InputEvent;
use super::sdk::Sdk;
use super::server::Server;
use super::{adb, avd, log, maker, snapshot};
use crate::adb::{Adb, lock};
use crate::device::{DeviceId, DeviceStatus};
use crate::engine::input::{Input, Rotation};
use crate::engine::{Frame, LaunchConfig, StopMode};
use crate::errors::EmulatorError;
use crate::image::property;
use crate::platform;

/// Android Emulator uses pairs of ports: an even one for its console and the
/// next one for adb. The adb of other tools looks for emulators up to 5585, so
/// it does not find ThabiPhone's.
const CONSOLE_PORTS: std::ops::RangeInclusive<u16> = 5586..=5682;
/// A slow computer needs two minutes for the first start. After this, Android
/// will not come any more, and waiting on would only hide that.
const BOOT_LIMIT: Duration = Duration::from_secs(600);
const END_LIMIT: Duration = Duration::from_secs(15);
const STOP_LIMIT: Duration = Duration::from_secs(60);
/// Continuing from a saved state is a matter of seconds, or it failed.
const CONTINUE_LIMIT: Duration = Duration::from_secs(60);
/// Only while booting. A running device is not polled.
const BOOT_POLL: Duration = Duration::from_millis(200);

/// Everything needed to start the same device again on the same ports.
struct Launcher {
    sdk: Sdk,
    engine_home: PathBuf,
    config: LaunchConfig,
    console_port: u16,
    grpc_port: u16,
}

/// The engine's current process.
#[derive(Clone, Copy)]
struct Run {
    process: Option<u32>,
    grpc_port: u16,
    launched: SystemTime,
}

pub struct Device {
    id: DeviceId,
    status: watch::Sender<DeviceStatus>,
    control: OnceCell<Control>,
    /// Opened by the first input, and again if the stream has ended.
    input: Mutex<Option<mpsc::Sender<InputEvent>>>,
    display: (u32, u32),
    adb: PathBuf,
    server: Server,
    console_port: u16,
    run: Arc<Mutex<Run>>,
    /// Set while Android is asked to shut down, so that the end of the process
    /// is not taken for a failure.
    asked_to_end: Arc<AtomicBool>,
    /// Held by the one call that shuts Android down.
    shutting_down: Mutex<()>,
    kill: mpsc::Sender<()>,
    folder: PathBuf,
    start_failure: Arc<OnceLock<String>>,
    sdk: Sdk,
    config: LaunchConfig,
}

impl Device {
    pub async fn launch(
        sdk: &Sdk,
        server: &Server,
        config: &LaunchConfig,
    ) -> Result<Self, EmulatorError> {
        let conditions = snapshot::conditions(sdk, config)?;
        let continues = snapshot::take(&config.device_folder, &conditions)?;
        if !continues {
            snapshot::discard(&config.device_folder);
        }
        let launcher = Launcher {
            sdk: sdk.clone(),
            engine_home: server.engine_home(),
            config: config.clone(),
            console_port: free_console_port()?,
            grpc_port: free_port()?,
        };
        let launched = SystemTime::now();
        let child = launcher.spawn(continues)?;
        tracing::info!(
            device = config.device_id.0,
            pid = child.id(),
            console_port = launcher.console_port,
            continues,
            "engine started"
        );

        let (kill, killed) = mpsc::channel(1);
        let status = watch::Sender::new(DeviceStatus::Starting);
        let asked_to_end = Arc::new(AtomicBool::new(false));
        let start_failure = Arc::new(OnceLock::new());
        let run = Arc::new(Mutex::new(Run {
            process: child.id(),
            grpc_port: launcher.grpc_port,
            launched,
        }));
        let device = Self {
            id: config.device_id.clone(),
            status: status.clone(),
            control: OnceCell::new(),
            input: Mutex::new(None),
            display: (config.display_width, config.display_height),
            adb: sdk.adb(),
            server: server.clone(),
            console_port: launcher.console_port,
            run: run.clone(),
            asked_to_end: asked_to_end.clone(),
            shutting_down: Mutex::new(()),
            kill: kill.clone(),
            folder: config.device_folder.clone(),
            start_failure: start_failure.clone(),
            sdk: sdk.clone(),
            config: config.clone(),
        };
        let watcher = Watcher {
            launcher,
            status,
            kill,
            run,
            asked_to_end,
            start_failure,
        };
        tokio::spawn(watcher.follow(child, killed, continues));
        Ok(device)
    }

    pub fn id(&self) -> &DeviceId {
        &self.id
    }

    pub fn status(&self) -> DeviceStatus {
        *self.status.borrow()
    }

    pub fn start_failure(&self) -> Option<String> {
        self.start_failure.get().cloned()
    }

    /// Only while Android runs, because a paused one never answers.
    pub fn adb(&self) -> Result<Adb, EmulatorError> {
        if self.status() != DeviceStatus::Running {
            return Err(EmulatorError::DeviceNotRunning);
        }
        let serial = format!("emulator-{}", self.console_port);
        Ok(Adb::new(self.adb.clone(), serial))
    }

    pub async fn process(&self) -> Result<u32, EmulatorError> {
        let Run {
            process,
            grpc_port,
            launched,
        } = *self.run.lock().await;
        // On Windows the started program starts another one, which has Android.
        let process = if cfg!(windows) {
            platform::emulator_discovery_folder()
                .and_then(|folder| find_process(&folder, grpc_port, launched))
        } else {
            process
        };
        process
            .filter(|_| self.is_active())
            .ok_or(EmulatorError::DeviceNotRunning)
    }

    pub fn watch(&self) -> watch::Receiver<DeviceStatus> {
        self.status.subscribe()
    }

    /// Whether the engine process may still exist.
    pub fn is_active(&self) -> bool {
        self.status().is_active()
    }

    pub async fn pause(&self) -> Result<(), EmulatorError> {
        self.status().transition(DeviceStatus::Paused)?;
        self.control().await?.set_state(RunState::Paused).await?;
        change(&self.status, DeviceStatus::Paused)
    }

    pub async fn resume(&self) -> Result<(), EmulatorError> {
        self.status().transition(DeviceStatus::Running)?;
        self.control().await?.set_state(RunState::Running).await?;
        change(&self.status, DeviceStatus::Running)?;
        // Nobody has to wait for it.
        let android = self.adb()?;
        tokio::spawn(async move { correct_clock(&android).await });
        Ok(())
    }

    pub async fn stop(&self, mode: StopMode) -> Result<(), EmulatorError> {
        let mut status = self.status.subscribe();
        let before = self.status();
        // A second call for a device that is already stopping waits with the
        // first. Force also works then, for a device that is stuck.
        if before != DeviceStatus::Stopping {
            before.transition(DeviceStatus::Stopping)?;
            match mode {
                StopMode::Graceful => self.shut_down().await?,
                StopMode::Save => return self.save().await,
                StopMode::Force => {}
            }
        }
        if mode == StopMode::Force {
            // Refused when it is stopping already or has just ended.
            let _ = change(&self.status, DeviceStatus::Stopping);
            // A closed channel means the process has already ended.
            let _ = self.kill.send(()).await;
        }

        match timeout(STOP_LIMIT, status.wait_for(|status| !status.is_active())).await {
            Ok(_) => {
                // Android has gone on since it was saved.
                if mode != StopMode::Save {
                    snapshot::discard(&self.folder);
                }
                Ok(())
            }
            Err(_) => Err(EmulatorError::Engine(format!(
                "Android did not stop within {} seconds",
                STOP_LIMIT.as_secs()
            ))),
        }
    }

    /// Returns once Android is going down or the process has ended. The status
    /// stays as it is until then, so a refused request does not change it.
    async fn shut_down(&self) -> Result<(), EmulatorError> {
        let _shutting_down = self.shutting_down.lock().await;
        if !self.is_active() || self.status() == DeviceStatus::Stopping {
            return Ok(()); // An earlier call has already asked.
        }
        adb::check(&self.adb)?;
        if self.status() == DeviceStatus::Paused {
            self.resume().await?;
        }
        // While Android starts, the engine reports the device itself.
        if self.status() == DeviceStatus::Running {
            self.server.reach(self.console_port).await;
        }

        // Android can shut down only once its services are there, which takes as
        // long as the boot does on a slow computer.
        let limit = if self.status() == DeviceStatus::Starting {
            BOOT_LIMIT
        } else {
            STOP_LIMIT
        };
        let request = async {
            loop {
                match adb::shut_down(&self.adb, self.console_port).await {
                    // Android's services are not there yet.
                    Err(error) if self.status() == DeviceStatus::Starting => {
                        tracing::debug!(%error, "Android cannot shut down yet");
                        sleep(BOOT_POLL).await;
                    }
                    result => return result,
                }
            }
        };
        let mut status = self.status.subscribe();

        self.asked_to_end.store(true, Ordering::Relaxed);
        let result = tokio::select! {
            result = timeout(limit, request) => result.unwrap_or_else(|_| {
                Err(EmulatorError::Engine(format!(
                    "Android did not react within {} seconds to the request to shut down",
                    limit.as_secs()
                )))
            }),
            _ = status.wait_for(|status| !status.is_active()) => Ok(()),
        };
        if result.is_err() {
            self.asked_to_end.store(false, Ordering::Relaxed);
        } else {
            // Refused only when the process has ended in the meantime.
            let _ = change(&self.status, DeviceStatus::Stopping);
        }
        result
    }

    /// Saves Android as it is and ends the engine.
    async fn save(&self) -> Result<(), EmulatorError> {
        let _shutting_down = self.shutting_down.lock().await;
        if self.status() == DeviceStatus::Paused {
            self.resume().await?;
        }
        self.server.reach(self.console_port).await;
        // If the state can never be used, Android boots from these disks.
        let android = self.adb()?;
        android.sync().await?;
        let begin = Instant::now();
        // The engine never frees the pictures that a saved state brings along,
        // so its memory would grow with every start.
        match android.darken().await {
            Ok(is_locked) => lock::remember(&self.folder, is_locked),
            Err(error) => {
                tracing::warn!(%error, "the screen stays on while Android is saved");
            }
        }
        snapshot::forget(&self.adb, self.console_port).await;
        if let Err(error) = snapshot::save(&self.adb, self.console_port).await {
            // Android goes on, so its screen has to as well.
            let _ = android.light_up().await;
            return Err(error);
        }
        // Asked now, because the start can have changed who draws.
        let conditions = snapshot::conditions(&self.sdk, &self.config)?;
        snapshot::keep(&self.folder, &conditions)?;
        let seconds = begin.elapsed().as_secs_f32();
        tracing::info!(seconds, "Android saved");

        let mut status = self.status.subscribe();
        // Refused only when the process has ended in the meantime.
        let _ = change(&self.status, DeviceStatus::Stopping);
        let mut ended = async || {
            timeout(END_LIMIT, status.wait_for(|status| !status.is_active()))
                .await
                .is_ok()
        };
        let asked = snapshot::end(&self.adb, self.console_port).await;
        if asked.is_err() || !ended().await {
            tracing::warn!(?asked, "the engine did not end by itself");
            // A closed channel means the process has already ended.
            let _ = self.kill.send(()).await;
            if !ended().await {
                snapshot::discard(&self.folder);
                return Err(EmulatorError::Engine("the engine did not end".into()));
            }
        }
        Ok(())
    }

    pub async fn frames(
        &self,
        width: u32,
        height: u32,
    ) -> Result<mpsc::Receiver<Frame>, EmulatorError> {
        self.control().await?.frames(width, height).await
    }

    pub async fn sound(&self) -> Result<mpsc::Receiver<Vec<u8>>, EmulatorError> {
        self.control().await?.sound().await
    }

    pub async fn send(&self, inputs: Vec<Input>) -> Result<(), EmulatorError> {
        // Held until everything is sent, so that two calls cannot mix.
        let mut stream = self.input.lock().await;
        if stream.as_ref().is_none_or(mpsc::Sender::is_closed) {
            *stream = Some(self.control().await?.input().await?);
        }
        let sender = stream.as_ref().expect("opened above");
        for input in inputs {
            sender
                .send(InputEvent::new(input, self.display))
                .await
                .map_err(|_| EmulatorError::Engine("Android takes no input".into()))?;
        }
        Ok(())
    }

    pub async fn rotate(&self, rotation: Rotation) -> Result<(), EmulatorError> {
        self.control().await?.rotate(rotation).await
    }

    pub async fn screenshot(&self) -> Result<Vec<u8>, EmulatorError> {
        self.control().await?.screenshot().await
    }

    pub async fn clipboard(&self) -> Result<mpsc::Receiver<String>, EmulatorError> {
        self.control().await?.clipboard().await
    }

    pub async fn set_clipboard(&self, text: String) -> Result<(), EmulatorError> {
        self.control().await?.set_clipboard(text).await
    }

    async fn control(&self) -> Result<&Control, EmulatorError> {
        if !self.is_active() {
            return Err(EmulatorError::DeviceNotRunning);
        }
        self.control
            .get_or_try_init(|| async { find_control(*self.run.lock().await) })
            .await
    }
}

/// Checks and changes the status in one step.
fn change(status: &watch::Sender<DeviceStatus>, next: DeviceStatus) -> Result<(), EmulatorError> {
    let mut result = Ok(());
    status.send_if_modified(|current| match current.transition(next) {
        Ok(next) => {
            *current = next;
            true
        }
        Err(error) => {
            result = Err(error);
            false
        }
    });
    result
}

impl Launcher {
    fn spawn(&self, continues: bool) -> Result<Child, EmulatorError> {
        let Self { sdk, config, .. } = self;
        avd::write(sdk, config)?;
        let graphics = avd::graphics(sdk, &config.device_folder);
        maker::record(&config.device_folder, &sdk.emulator_version()?)?;
        let path = config.device_folder.join(log::FILE);
        // Explains a start that failed, when the person has started again.
        if let Err(error) = std::fs::rename(&path, config.device_folder.join(log::PREVIOUS))
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(%error, "the last engine log is not kept");
        }
        let log = std::fs::File::create(&path)
            .map_err(EmulatorError::io(format!("Creating {}", path.display())))?;
        let errors = log
            .try_clone()
            .map_err(EmulatorError::io("Opening the engine log"))?;

        Command::new(sdk.emulator())
            .args(["-avd", avd::NAME])
            // `-accel on` makes the emulator refuse to start without a hypervisor.
            .args(["-accel", "on", "-gpu", &graphics])
            .args(["-feature", features(config.vulkan)])
            .args(["-no-window", "-no-boot-anim", "-no-metrics"])
            .args(snapshot_options(continues))
            .args(memory_option(config.memory_mb))
            .args(microphone_option(config.microphone))
            .args(["-port", &self.console_port.to_string()])
            .args(["-grpc", &self.grpc_port.to_string(), "-grpc-use-token"])
            .env("ANDROID_AVD_HOME", &config.device_folder)
            .env("ANDROID_EMULATOR_HOME", &self.engine_home)
            .env("ANDROID_HOME", sdk.root())
            .env_remove("ANDROID_SDK_ROOT")
            .stdin(Stdio::null())
            .stdout(log)
            .stderr(errors)
            // A safety net only. ThabiPhone shuts Android down before it quits.
            .kill_on_drop(true)
            .spawn()
            .map_err(EmulatorError::io("Starting the Android Emulator"))
    }
}

/// ThabiPhone alone decides when a state is saved. If one cannot be loaded, the
/// emulator boots Android from its disks instead.
fn snapshot_options(continues: bool) -> &'static [&'static str] {
    if continues {
        &["-snapshot", snapshot::NAME, "-no-snapshot-save"]
    } else {
        &["-no-snapshot-load", "-no-snapshot-save"]
    }
}

/// Apps get OpenGL ES in any case. When an app that used Vulkan ends, the
/// engine's MoltenVK may never finish freeing its memory. That keeps one core
/// of the computer busy until the device stops. See `docs/performance.md`.
pub fn features(vulkan: bool) -> &'static str {
    if vulkan { "Vulkan" } else { "-Vulkan" }
}

/// The emulator raises anything below this to it, unless told that the device
/// is meant to have little memory.
const EMULATOR_MINIMUM_MEMORY_MB: u32 = 2560;

fn memory_option(memory_mb: u32) -> Option<&'static str> {
    (memory_mb < EMULATOR_MINIMUM_MEMORY_MB).then_some("-lowram")
}

/// Android's microphone hears only silence without this, whatever the device's
/// definition says. The console's `avd hostmicon` does the same, but only once
/// the engine runs.
fn microphone_option(microphone: bool) -> Option<&'static str> {
    microphone.then_some("-allow-host-audio")
}

/// Follows the engine's process from start to exit, without polling.
struct Watcher {
    launcher: Launcher,
    status: watch::Sender<DeviceStatus>,
    kill: mpsc::Sender<()>,
    run: Arc<Mutex<Run>>,
    asked_to_end: Arc<AtomicBool>,
    start_failure: Arc<OnceLock<String>>,
}

impl Watcher {
    async fn follow(self, child: Child, mut kill: mpsc::Receiver<()>, continues: bool) {
        let limit = if continues {
            CONTINUE_LIMIT
        } else {
            BOOT_LIMIT
        };
        let mut exit = self.run(child, &mut kill, limit).await;

        // The emulator can crash on a saved state, which must not keep the
        // person out of Android. The state counts as used, and its disks work.
        if continues && self.status() == DeviceStatus::Starting && !self.ending() {
            tracing::warn!(?exit, "the saved state could not be used, so Android boots");
            snapshot::discard(&self.launcher.config.device_folder);
            let launched = SystemTime::now();
            match self.launcher.spawn(false) {
                Ok(child) => {
                    let mut run = self.run.lock().await;
                    (run.process, run.launched) = (child.id(), launched);
                    drop(run);
                    exit = self.run(child, &mut kill, BOOT_LIMIT).await;
                }
                Err(error) => tracing::error!(%error, "the engine did not start again"),
            }
        }

        // Nobody has seen anything of this start yet, so it begins again.
        if self.status() == DeviceStatus::Starting && !self.ending() && self.chip_failed() {
            tracing::warn!("the graphics chip is not enough for Android, so the processor draws");
            let launched = SystemTime::now();
            match self.launcher.spawn(false) {
                Ok(child) => {
                    let mut run = self.run.lock().await;
                    (run.process, run.launched) = (child.id(), launched);
                    drop(run);
                    exit = self.run(child, &mut kill, BOOT_LIMIT).await;
                }
                Err(error) => tracing::error!(%error, "the engine did not start again"),
            }
        }

        // An exit nobody asked for is a failure, whatever the exit code says.
        let expected = self.status() == DeviceStatus::Stopping || self.ending();
        let last = if expected {
            DeviceStatus::Stopped
        } else {
            DeviceStatus::Failed
        };
        match exit {
            Ok(code) => tracing::info!(%code, status = %last, "engine ended"),
            Err(error) => tracing::error!(%error, status = %last, "engine exit unknown"),
        }
        // Set before the status, so that whoever sees the failure finds it.
        if last == DeviceStatus::Failed
            && self.status() == DeviceStatus::Starting
            && let Some(reason) = log::last_error(&log::read(&self.launcher.config.device_folder))
        {
            tracing::error!(reason, "Android could not start");
            // Refused when ThabiPhone ended it and has said why.
            let _ = self.start_failure.set(reason);
        }
        self.status.send_replace(last);
    }

    /// Returns when the process has ended.
    async fn run(
        &self,
        mut child: Child,
        kill: &mut mpsc::Receiver<()>,
        limit: Duration,
    ) -> std::io::Result<ExitStatus> {
        let run = *self.run.lock().await;
        let Launcher { sdk, config, .. } = &self.launcher;
        let drawn_by_chip = avd::graphics(sdk, &config.device_folder) == "host";
        let boot = tokio::spawn(watch_boot(
            self.status.clone(),
            self.kill.clone(),
            run,
            self.launcher.config.memory_mb,
            limit,
            (self.launcher.sdk.adb(), self.launcher.console_port),
            (
                self.launcher.config.device_folder.clone(),
                self.start_failure.clone(),
                drawn_by_chip,
            ),
        ));
        let look = tokio::spawn(look_at_chip(
            cfg!(windows) && drawn_by_chip,
            self.launcher.config.device_folder.clone(),
            self.kill.clone(),
        ));
        let family = child.id().map(platform::Family::of);
        let exit = tokio::select! {
            exit = child.wait() => exit,
            Some(()) = kill.recv() => {
                if let Some(family) = &family {
                    family.end();
                }
                if let Err(error) = child.start_kill() {
                    tracing::warn!(%error, "engine could not be killed");
                }
                child.wait().await
            }
        };
        boot.abort();
        look.abort();
        exit
    }

    /// Whether the last run was drawn by the graphics chip and showed that it
    /// cannot. Then the processor draws from now on.
    fn chip_failed(&self) -> bool {
        let Launcher { sdk, config, .. } = &self.launcher;
        let folder = &config.device_folder;
        if !cfg!(windows) || avd::graphics(sdk, folder) != "host" {
            return false;
        }
        let log = log::read(folder);
        let failed = log::chip_is_too_old(&log)
            // The engine can end while it opens the chip.
            .unwrap_or_else(|| log.contains("Initializing hardware OpenGLES emulation support"));
        failed
            && avd::let_processor_draw(sdk, folder)
                .inspect_err(|error| tracing::error!(%error, "the way to draw is not kept"))
                .is_ok()
    }

    fn status(&self) -> DeviceStatus {
        *self.status.borrow()
    }

    fn ending(&self) -> bool {
        self.asked_to_end.load(Ordering::Relaxed)
    }
}

/// What a continued Android needs: its screen was turned off to save it.
async fn wake(android: &Adb) {
    if let Err(error) = android.light_up().await {
        tracing::warn!(%error, "the screen was not turned on");
    }
    correct_clock(android).await;
}

/// It stood still with Android.
async fn correct_clock(android: &Adb) {
    if let Err(error) = android.set_clock().await {
        tracing::warn!(%error, "Android's clock may be behind");
    }
}

/// Turns `Starting` into `Running` once Android reports that it has booted.
async fn watch_boot(
    status: watch::Sender<DeviceStatus>,
    kill: mpsc::Sender<()>,
    run: Run,
    requested_memory_mb: u32,
    limit: Duration,
    (adb, console_port): (PathBuf, u16),
    (folder, failure, drawn_by_chip): (PathBuf, Arc<OnceLock<String>>, bool),
) {
    let booted = async {
        loop {
            sleep(BOOT_POLL).await;
            // Errors are normal here: the emulator is not listening yet.
            if let Ok(control) = find_control(run)
                && let Ok(report) = control.report().await
                && report.booted
            {
                return report;
            }
        }
    };
    let mut changes = status.subscribe();

    let report = tokio::select! {
        result = timeout(limit, booted) => result.ok(),
        // Stopped, failed or being stopped: nothing left to wait for.
        _ = changes.wait_for(|status| *status != DeviceStatus::Starting) => return,
    };

    let Some(report) = report else {
        tracing::error!(?limit, "Android has not finished booting");
        // After a state the next start boots, because the state counts as used.
        if limit != CONTINUE_LIMIT {
            let minutes = limit.as_secs() / 60;
            let _ = failure.set(format!("it was not ready after {minutes} minutes"));
        }
        let _ = kill.send(()).await;
        return;
    };
    let Report {
        accelerated,
        hypervisor,
        memory_mb,
        ..
    } = report;
    // The engine may not know a name for Windows' hypervisor, but it writes down
    // that it uses it.
    let accelerated = accelerated
        || (cfg!(windows) && hypervisor == 0 && log::uses_windows_hypervisor(&log::read(&folder)));
    if !accelerated {
        tracing::error!(
            hypervisor,
            "Android runs without hardware acceleration, so it is stopped"
        );
        let _ = kill.send(()).await;
        return;
    }
    // Only a debug build can have chosen that, see `graphics`.
    if drawn_by_chip && log::draws_in_software(&log::read(&folder)) {
        let _ = failure.set("this computer's graphics chip cannot be used".into());
        tracing::error!("Android is drawn by the processor, so it is stopped");
        let _ = kill.send(()).await;
        return;
    }
    // A continued Android shows its screen about a second before adb has found
    // it again. Until then, an installation or the list of apps would fail.
    let mut late = None;
    if limit == CONTINUE_LIMIT {
        let reached = snapshot::wait_for_adb(&adb, console_port, snapshot::ADB_LIMIT).await;
        let android = Adb::new(adb.clone(), format!("emulator-{console_port}"));
        if reached {
            wake(&android).await;
        } else {
            late = Some((adb, android));
        }
    }
    if change(&status, DeviceStatus::Running).is_ok() {
        let seconds = run.launched.elapsed().unwrap_or_default().as_secs_f32();
        tracing::info!(seconds, memory_mb, requested_memory_mb, "Android booted");
    }
    if let Some((adb, android)) = late
        && snapshot::wait_for_adb(&adb, console_port, snapshot::LATE_ADB_LIMIT).await
        && *status.borrow() == DeviceStatus::Running
    {
        tracing::info!("adb reaches the continued Android after all");
        wake(&android).await;
    }
}

/// Ends a start that cannot succeed, instead of waiting for its limit.
async fn look_at_chip(needed: bool, folder: PathBuf, kill: mpsc::Sender<()>) {
    if !needed {
        return;
    }
    loop {
        sleep(BOOT_POLL).await;
        match log::chip_is_too_old(&log::read(&folder)) {
            None => {}
            Some(false) => return,
            Some(true) => {
                let _ = kill.send(()).await;
                return;
            }
        }
    }
}

/// Every running emulator writes a file with its ports and its secret token.
fn find_control(run: Run) -> Result<Control, EmulatorError> {
    let Run {
        grpc_port,
        launched,
        ..
    } = run;
    let token = platform::emulator_discovery_folder()
        .and_then(|folder| find_token(&folder, grpc_port, launched))
        .ok_or_else(|| EmulatorError::Engine("the emulator is not ready for commands".into()))?;
    Control::new(grpc_port, &token)
}

fn find_token(folder: &Path, grpc_port: u16, launched: SystemTime) -> Option<String> {
    let (_, text) = find_description(folder, grpc_port, launched)?;
    property(&text, "grpc.token").map(str::to_owned)
}

/// The file is called after the process, such as `pid_1234.ini`.
fn find_process(folder: &Path, grpc_port: u16, launched: SystemTime) -> Option<u32> {
    let (file, _) = find_description(folder, grpc_port, launched)?;
    file.file_stem()?
        .to_str()?
        .strip_prefix("pid_")?
        .parse()
        .ok()
}

fn find_description(
    folder: &Path,
    grpc_port: u16,
    launched: SystemTime,
) -> Option<(PathBuf, String)> {
    std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|end| end == "ini"))
        // Crashed emulators leave old files behind.
        .filter(|entry| {
            entry
                .metadata()
                .and_then(|data| data.modified())
                .is_ok_and(|modified| modified >= launched)
        })
        .filter_map(|entry| {
            let text = std::fs::read_to_string(entry.path()).ok()?;
            Some((entry.path(), text))
        })
        .find(|(_, text)| property(text, "grpc.port") == Some(&grpc_port.to_string()))
}

fn free_port() -> Result<u16, EmulatorError> {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .and_then(|listener| listener.local_addr())
        .map(|address| address.port())
        .map_err(EmulatorError::io("Finding a free network port"))
}

fn free_console_port() -> Result<u16, EmulatorError> {
    let is_free = |port| TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok();
    CONSOLE_PORTS
        .step_by(2)
        .find(|port| is_free(*port) && is_free(port + 1))
        .ok_or_else(|| EmulatorError::Engine("all emulator ports are in use".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_small_device_is_marked_as_low_memory() {
        assert_eq!(memory_option(2048), Some("-lowram"));
        assert_eq!(memory_option(2560), None);
    }

    #[test]
    fn apps_get_vulkan_only_when_the_device_allows_it() {
        assert_eq!(features(false), "-Vulkan");
        assert_eq!(features(true), "Vulkan");
    }

    #[test]
    fn the_engine_hears_the_computer_only_when_the_device_allows_it() {
        assert_eq!(microphone_option(false), None);
        assert_eq!(microphone_option(true), Some("-allow-host-audio"));
    }

    #[test]
    fn finds_the_token_of_this_run_only() {
        let folder = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &str| {
            std::fs::write(folder.path().join(name), text).unwrap();
        };
        write("pid_1.ini", "grpc.port=8001\ngrpc.token=other\n");
        write("pid_2.ini", "grpc.port=8002\ngrpc.token=mine\n");
        write("notes.txt", "grpc.port=8003\ngrpc.token=wrong\n");
        let earlier = SystemTime::now() - Duration::from_secs(60);
        let later = SystemTime::now() + Duration::from_secs(60);

        let token = |port, launched| find_token(folder.path(), port, launched);

        assert_eq!(token(8002, earlier).as_deref(), Some("mine"));
        assert_eq!(token(8003, earlier), None);
        assert_eq!(token(8002, later), None, "a file from an older run");
    }

    #[test]
    fn skips_console_ports_that_are_in_use() {
        let first = free_console_port().unwrap();
        // Occupying only the adb half of the pair must be enough.
        let _taken = TcpListener::bind((Ipv4Addr::LOCALHOST, first + 1)).unwrap();

        assert!(free_console_port().unwrap() > first);
    }

    #[test]
    fn a_refused_change_leaves_the_status_alone() {
        let status = watch::Sender::new(DeviceStatus::Stopped);

        assert!(change(&status, DeviceStatus::Running).is_err());
        assert_eq!(*status.borrow(), DeviceStatus::Stopped);
    }
}
