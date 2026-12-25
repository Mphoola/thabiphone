//! Shows a phone to the usual Android tools, such as Expo and Android Studio.
//!
//! They all ask one adb server, which belongs to the person and not to
//! ThabiPhone. It is only ever asked to connect to the phone and to let it go,
//! over the connection that adb's own commands use. It is never stopped.

use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::process::Command;
use tokio::time::timeout;

use super::Adb;
use crate::errors::EmulatorError;

const USUAL_PORT: u16 = 5037;
/// Connecting waits until the phone has answered.
const LIMIT: Duration = Duration::from_secs(10);

/// What the server says about the phone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Unknown,
    /// The phone asks the person whether it may be controlled.
    Asked,
    Allowed,
    Lost,
}

#[derive(Debug, Clone)]
pub struct Tools {
    port: u16,
    /// The person's own adb, which starts the server if none runs.
    program: Option<PathBuf>,
}

impl Tools {
    pub fn usual() -> Self {
        // Without a key adb would create one, and that is not for ThabiPhone.
        let has_key =
            std::env::home_dir().is_some_and(|home| home.join(".android/adbkey").is_file());
        let program = crate::platform::default_android_sdk().map(|sdk| {
            sdk.join("platform-tools")
                .join(format!("adb{}", std::env::consts::EXE_SUFFIX))
        });
        Self {
            port: USUAL_PORT,
            program: program.filter(|program| has_key && program.is_file()),
        }
    }

    #[cfg(test)]
    pub fn at(port: u16, program: Option<PathBuf>) -> Self {
        Self { port, program }
    }

    /// Whether a server runs afterwards.
    pub async fn ready(&self) -> bool {
        if self.open().await.is_ok() {
            return true;
        }
        let Some(program) = &self.program else {
            return false;
        };
        let started = Command::new(program)
            .arg("start-server")
            // What ThabiPhone sets for its own server.
            .env_remove("ANDROID_ADB_SERVER_PORT")
            .env_remove("ADB_USB")
            .env_remove("ADB_MDNS")
            .env_remove("ADB_LOCAL_TRANSPORT_MAX_PORT")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let started = timeout(LIMIT, started).await;
        tracing::info!(?started, "the usual adb was not running");
        self.open().await.is_ok()
    }

    pub async fn access(&self, name: &str) -> Result<Access, EmulatorError> {
        let list = self.ask("host:devices").await?;
        let state = list
            .lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix('\t'));
        Ok(match state {
            None => Access::Unknown,
            Some("device") => Access::Allowed,
            Some("unauthorized" | "authorizing" | "connecting") => Access::Asked,
            Some(_) => Access::Lost,
        })
    }

    /// The answer is only text for people, so [`Self::access`] tells how it
    /// went.
    pub async fn connect(&self, name: &str) -> Result<(), EmulatorError> {
        let answer = self.ask(&format!("host:connect:{name}")).await?;
        tracing::info!(answer, "the phone was shown to the usual adb");
        Ok(())
    }

    pub async fn disconnect(&self, name: &str) -> Result<(), EmulatorError> {
        self.ask(&format!("host:disconnect:{name}")).await.map(drop)
    }

    async fn open(&self) -> std::io::Result<TcpStream> {
        TcpStream::connect((Ipv4Addr::LOCALHOST, self.port)).await
    }

    /// Every message begins with its length in four hexadecimal digits. An
    /// answer has `OKAY` or `FAIL` before that.
    async fn ask(&self, request: &str) -> Result<String, EmulatorError> {
        let talk = async {
            let mut stream = self.open().await?;
            stream
                .write_all(format!("{:04x}{request}", request.len()).as_bytes())
                .await?;
            let mut answer = Vec::new();
            stream.read_to_end(&mut answer).await?;
            Ok(answer)
        };
        let answer = timeout(LIMIT, talk)
            .await
            .map_err(|_| EmulatorError::Adb("The usual adb did not answer in time".into()))?
            .map_err(EmulatorError::io("Asking the usual adb"))?;
        let text = String::from_utf8_lossy(answer.get(8..).unwrap_or_default()).into_owned();
        if answer.starts_with(b"OKAY") {
            Ok(text)
        } else {
            Err(EmulatorError::Adb(text))
        }
    }
}

impl Adb {
    /// How another adb server reaches this phone. Its emulator listens there
    /// for this computer only.
    pub fn address(&self) -> Option<String> {
        let console: u16 = self.serial().strip_prefix("emulator-")?.parse().ok()?;
        Some(format!("127.0.0.1:{}", console.checked_add(1)?))
    }
}

/// Stands in for the usual adb server.
#[cfg(test)]
pub mod fake {
    use super::*;
    use std::sync::{Arc, Mutex};
    use tokio::net::TcpListener;

    /// What was asked, and the state that a connected phone has.
    #[derive(Default)]
    pub struct Server {
        pub asked: Mutex<Vec<String>>,
        pub phone: Mutex<Option<(String, &'static str)>>,
        pub next_state: Mutex<&'static str>,
    }

    pub async fn server() -> (Arc<Server>, Tools) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let tools = Tools::at(listener.local_addr().unwrap().port(), None);
        let server = Arc::new(Server::default());
        let own = server.clone();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut length = [0; 4];
                if stream.read_exact(&mut length).await.is_err() {
                    continue;
                }
                let length = std::str::from_utf8(&length).unwrap();
                let mut request = vec![0; usize::from_str_radix(length, 16).unwrap()];
                stream.read_exact(&mut request).await.unwrap();
                let answer = own.answer(&String::from_utf8(request).unwrap());
                let answer = format!("OKAY{:04x}{answer}", answer.len());
                stream.write_all(answer.as_bytes()).await.unwrap();
            }
        });
        (server, tools)
    }

    impl Server {
        fn answer(&self, request: &str) -> String {
            let mut phone = self.phone.lock().unwrap();
            if request == "host:devices" {
                return phone
                    .iter()
                    .map(|(name, state)| format!("R58\tdevice\n{name}\t{state}\n"))
                    .collect();
            }
            self.asked.lock().unwrap().push(request.into());
            if let Some(name) = request.strip_prefix("host:connect:") {
                *phone = Some((name.into(), *self.next_state.lock().unwrap()));
            } else {
                *phone = None;
            }
            "done".into()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_is_on_this_computer_only() {
        let adb = |serial: &str| Adb::new("adb".into(), serial.into());

        assert_eq!(
            adb("emulator-5586").address(),
            Some("127.0.0.1:5587".into())
        );
        assert_eq!(adb("R58M123").address(), None);
    }

    #[tokio::test]
    async fn every_state_of_the_phone_is_understood() {
        let (server, tools) = fake::server().await;
        let name = "127.0.0.1:5587";
        assert_eq!(tools.access(name).await.unwrap(), Access::Unknown);

        for (state, access) in [
            ("unauthorized", Access::Asked),
            ("device", Access::Allowed),
            ("offline", Access::Lost),
        ] {
            *server.phone.lock().unwrap() = Some((name.into(), state));
            assert_eq!(tools.access(name).await.unwrap(), access);
        }
        // A longer name must not count as this one.
        assert_eq!(
            tools.access("127.0.0.1:558").await.unwrap(),
            Access::Unknown
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_missing_server_is_started_with_the_usual_settings() {
        let folder = tempfile::tempdir().unwrap();
        let adb = crate::adb::script::adb(folder.path(), "echo \"$1\" > \"$0.out\"");
        // Nothing listens on port 1.
        let tools = Tools::at(1, Some(adb.program().into()));

        assert!(!tools.ready().await);

        let asked = std::fs::read_to_string(folder.path().join("adb.out")).unwrap();
        assert_eq!(asked, "start-server\n");
        assert!(!Tools::at(1, None).ready().await);
    }
}
