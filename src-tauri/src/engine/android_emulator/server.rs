//! Keeps ThabiPhone's adb apart from the one of other Android tools.
//!
//! adb works through a server in the background. The usual one belongs to
//! Android Studio and to the person's own phones, so ThabiPhone never uses,
//! changes or stops it. Its own server listens on another port and only knows
//! the devices that ThabiPhone names. Keys and settings go into ThabiPhone's
//! folder and not into `~/.android`.

use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;
use tokio::process::Command;
use tokio::time::timeout;

use crate::errors::EmulatorError;

/// adb's usual port is 5037.
pub const PORT: u16 = 15037;
const LIMIT: Duration = Duration::from_secs(10);

/// Sends every adb and engine that ThabiPhone starts to its own server.
///
/// # Safety
///
/// No other thread may exist yet, because this changes the environment.
pub unsafe fn separate() {
    // SAFETY: promised by the caller.
    unsafe {
        std::env::set_var("ANDROID_ADB_SERVER_PORT", PORT.to_string());
        // Two servers cannot share a phone on a USB cable.
        std::env::set_var("ADB_USB", "0");
        std::env::set_var("ADB_MDNS", "0");
        // Below the first emulator, so the server looks for none by itself.
        std::env::set_var("ADB_LOCAL_TRANSPORT_MAX_PORT", "5553");
        // These would win over the port.
        std::env::remove_var("ADB_SERVER_SOCKET");
        std::env::remove_var("ANDROID_ADB_SERVER_ADDRESS");
    }
}

#[derive(Debug, Clone)]
pub struct Server {
    adb: PathBuf,
    home: PathBuf,
}

impl Server {
    /// `home` takes the place of the person's home folder.
    pub fn new(adb: PathBuf, home: PathBuf) -> Self {
        Self { adb, home }
    }

    /// Where the engine keeps its settings and finds adb's key.
    pub fn engine_home(&self) -> PathBuf {
        self.home.join(".android")
    }

    /// Does nothing when the server runs already.
    pub async fn start(&self) -> Result<(), EmulatorError> {
        let folder = self.engine_home();
        std::fs::create_dir_all(&folder)
            .map_err(EmulatorError::io(format!("Creating {}", folder.display())))?;
        #[cfg(windows)]
        self.make_key().await?;
        let output = Command::new(&self.adb)
            .arg("start-server")
            // The only thing adb asks for the place of its key.
            .env("HOME", &self.home)
            // Windows' adb ignores that and takes this key as well as its own.
            .env("ADB_VENDOR_KEYS", self.engine_home().join("adbkey"))
            .env("ANDROID_ADB_LOG_PATH", self.home.join("adb.log"))
            .kill_on_drop(true)
            .output();
        let output = timeout(LIMIT, output)
            .await
            .map_err(|_| EmulatorError::Adb("adb did not start in time".into()))?
            .map_err(EmulatorError::io("Starting adb"))?;
        if output.status.success() {
            return Ok(());
        }
        let reason = String::from_utf8_lossy(&output.stderr);
        Err(EmulatorError::Adb(format!(
            "adb did not start: {}",
            reason.trim()
        )))
    }

    /// On Windows adb always keeps its own key in the person's folder. The
    /// engine looks into ThabiPhone's, so that one gets a key too.
    #[cfg(windows)]
    async fn make_key(&self) -> Result<(), EmulatorError> {
        let key = self.engine_home().join("adbkey");
        if key.is_file() {
            return Ok(());
        }
        let output = Command::new(&self.adb)
            .arg("keygen")
            .arg(&key)
            .kill_on_drop(true)
            .output();
        let output = timeout(LIMIT, output)
            .await
            .map_err(|_| EmulatorError::Adb("adb did not make its key in time".into()))?
            .map_err(EmulatorError::io("Starting adb"))?;
        if output.status.success() && key.is_file() {
            return Ok(());
        }
        let reason = String::from_utf8_lossy(&output.stderr);
        Err(EmulatorError::Adb(format!(
            "adb did not make its key: {}",
            reason.trim()
        )))
    }

    /// Makes sure that the server knows a device that runs already. The engine
    /// does this once by itself, but the server may be a new one.
    pub async fn reach(&self, console_port: u16) {
        let announced = async {
            self.start().await?;
            announce(PORT, console_port)
                .await
                .map_err(EmulatorError::io("Reaching adb"))
        };
        if let Err(error) = announced.await {
            tracing::warn!(%error, console_port, "adb was not told about the device");
        }
    }

    /// Ends the server, unless another ThabiPhone still runs Android with it.
    pub async fn stop(&self) {
        // Without this check adb would start a server to answer.
        if TcpStream::connect((Ipv4Addr::LOCALHOST, PORT))
            .await
            .is_err()
        {
            return;
        }
        match self.ask("devices").await {
            Some(list) if in_use(&list) => tracing::info!("adb stays for another ThabiPhone"),
            _ => {
                self.ask("kill-server").await;
                tracing::info!("adb ended");
            }
        }
    }

    async fn ask(&self, command: &str) -> Option<String> {
        let output = Command::new(&self.adb)
            .arg(command)
            .kill_on_drop(true)
            .output();
        let output = timeout(LIMIT, output).await.ok()?.ok()?;
        Some(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    pub fn adb(&self) -> &Path {
        &self.adb
    }
}

/// The message with which an emulator reports to the server. Every message to
/// adb begins with its length in four hexadecimal digits.
async fn announce(server_port: u16, console_port: u16) -> std::io::Result<()> {
    let message = format!("host:emulator:{}", console_port + 1);
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, server_port)).await?;
    stream
        .write_all(format!("{:04x}{message}", message.len()).as_bytes())
        .await?;
    stream.shutdown().await
}

fn in_use(devices: &str) -> bool {
    devices.lines().any(|line| line.ends_with("\tdevice"))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::adb::script;

    #[tokio::test]
    async fn the_key_goes_into_thabiphones_folder() {
        let folder = tempfile::tempdir().unwrap();
        let home = folder.path().join("engine home");
        let adb = script::adb(
            folder.path(),
            "echo \"$1 $HOME $ANDROID_ADB_LOG_PATH\" > \"$0.out\"",
        );
        let server = Server::new(adb.program().into(), home.clone());

        server.start().await.unwrap();

        assert!(home.join(".android").is_dir());
        assert_eq!(
            std::fs::read_to_string(folder.path().join("adb.out")).unwrap(),
            format!("start-server {0} {0}/adb.log\n", home.display())
        );
    }

    #[tokio::test]
    async fn a_server_that_does_not_start_gives_its_reason() {
        let folder = tempfile::tempdir().unwrap();
        let adb = script::adb(folder.path(), "echo 'port is taken' >&2; exit 1");

        let error = Server::new(adb.program().into(), folder.path().into())
            .start()
            .await
            .unwrap_err();

        assert_eq!(error.code(), "adb");
        assert!(error.to_string().contains("port is taken"), "{error}");
    }

    #[tokio::test]
    async fn announces_a_device_as_an_emulator_does() {
        use tokio::io::AsyncReadExt;

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        announce(port, 5586).await.unwrap();

        let mut text = String::new();
        let (mut stream, _) = listener.accept().await.unwrap();
        stream.read_to_string(&mut text).await.unwrap();
        assert_eq!(text, "0012host:emulator:5587");
    }

    #[test]
    fn only_a_running_android_keeps_the_server() {
        let list = |state| format!("List of devices attached\nemulator-5586\t{state}\n\n");
        assert!(in_use(&list("device")));
        assert!(!in_use(&list("offline")));
        assert!(!in_use("List of devices attached\n\n"));
    }
}
