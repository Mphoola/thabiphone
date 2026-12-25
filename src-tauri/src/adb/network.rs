//! The network between Android, the internet and this computer.

use serde::{Deserialize, Serialize};

use super::{Adb, answer, finish};
use crate::errors::EmulatorError;

/// What Android itself found out about its connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Internet {
    Works,
    /// There is a network, but Android could not reach the internet with it.
    Unreachable,
    NoNetwork,
}

/// Which side opens the connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    /// Programs on this computer reach a server in Android.
    ToAndroid,
    /// Apps reach a server on this computer, as `localhost`.
    ToComputer,
}

/// Lasts until it is removed or the device stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Port {
    pub direction: Direction,
    pub computer: u16,
    pub android: u16,
}

impl Adb {
    pub async fn internet(&self) -> Result<Internet, EmulatorError> {
        Ok(internet(&self.shell("dumpsys connectivity").await?))
    }

    pub async fn ports(&self) -> Result<Vec<Port>, EmulatorError> {
        let mut ports = vec![];
        for direction in [Direction::ToAndroid, Direction::ToComputer] {
            let list = self.port(direction, &["--list"]).await?;
            ports.extend(list.lines().filter_map(|line| self.listed(direction, line)));
        }
        Ok(ports)
    }

    pub async fn add_port(&self, port: Port) -> Result<(), EmulatorError> {
        if port.computer == 0 || port.android == 0 {
            return Err(EmulatorError::InvalidPort);
        }
        let (listens, answers) = port.sides();
        // Without this, adb would silently replace another connection.
        self.port(port.direction, &["--no-rebind", &listens, &answers])
            .await?;
        Ok(())
    }

    pub async fn remove_port(&self, port: Port) -> Result<(), EmulatorError> {
        self.port(port.direction, &["--remove", &port.sides().0])
            .await?;
        Ok(())
    }

    async fn port(
        &self,
        direction: Direction,
        arguments: &[&str],
    ) -> Result<String, EmulatorError> {
        let command = match direction {
            Direction::ToAndroid => "forward",
            Direction::ToComputer => "reverse",
        };
        answer(finish(self.command().arg(command).args(arguments)).await?)
    }

    /// Reads `emulator-5554 tcp:8080 tcp:80`. The list for connections to
    /// Android has those of all devices. For the other direction, adb writes a
    /// different first word and lists only this device.
    fn listed(&self, direction: Direction, line: &str) -> Option<Port> {
        let mut words = line.split_whitespace();
        let device = words.next()?;
        if direction == Direction::ToAndroid && device != self.serial() {
            return None;
        }
        let mut number = || words.next()?.strip_prefix("tcp:")?.parse().ok();
        let (listens, answers) = (number()?, number()?);
        Some(match direction {
            Direction::ToAndroid => Port {
                direction,
                computer: listens,
                android: answers,
            },
            Direction::ToComputer => Port {
                direction,
                computer: answers,
                android: listens,
            },
        })
    }
}

impl Port {
    /// First the side that listens, as adb wants it.
    fn sides(&self) -> (String, String) {
        let computer = format!("tcp:{}", self.computer);
        let android = format!("tcp:{}", self.android);
        match self.direction {
            Direction::ToAndroid => (computer, android),
            Direction::ToComputer => (android, computer),
        }
    }
}

/// Android tries to reach the internet with every network, and marks the ones
/// where it worked as validated.
fn internet(report: &str) -> Internet {
    let default = report
        .lines()
        .find_map(|line| line.trim().strip_prefix("Active default network: "));
    let Some(id) = default.filter(|id| *id != "none") else {
        return Internet::NoNetwork;
    };
    let name = format!("network{{{id}}}");
    let validated = report
        .lines()
        .any(|line| line.contains(&name) && line.contains("&VALIDATED"));
    if validated {
        Internet::Works
    } else {
        Internet::Unreachable
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::super::script;
    use super::*;

    #[test]
    fn only_a_network_that_reached_the_internet_works() {
        let report = |capabilities: &str| {
            format!(
                "Active default network: 101\n  NetworkAgentInfo{{network{{100}} nc{{[ Capabilities: INTERNET&VALIDATED ]}}}}\n  NetworkAgentInfo{{network{{101}} nc{{[ Capabilities: {capabilities} ]}}}}"
            )
        };
        assert_eq!(
            internet(&report("INTERNET&VALIDATED&TRUSTED")),
            Internet::Works
        );
        assert_eq!(internet(&report("INTERNET&TRUSTED")), Internet::Unreachable);
        assert_eq!(
            internet("Active default network: none"),
            Internet::NoNetwork
        );
        assert_eq!(internet(""), Internet::NoNetwork);
    }

    #[tokio::test]
    async fn lists_the_ports_of_this_device_in_both_directions() {
        let folder = tempfile::tempdir().unwrap();
        let adb = script::adb(
            folder.path(),
            r#"case "$3" in
forward) printf 'emulator-5554 tcp:8080 tcp:80\nemulator-5556 tcp:9 tcp:9\n';;
reverse) echo 'host-12 tcp:3000 tcp:5173';;
esac"#,
        );

        assert_eq!(
            adb.ports().await.unwrap(),
            [
                Port {
                    direction: Direction::ToAndroid,
                    computer: 8080,
                    android: 80
                },
                Port {
                    direction: Direction::ToComputer,
                    computer: 5173,
                    android: 3000
                },
            ]
        );
    }

    #[tokio::test]
    async fn the_listening_side_comes_first() {
        let folder = tempfile::tempdir().unwrap();
        let adb = script::adb(folder.path(), "echo \"$@\" >> \"$0.log\"");
        let port = |direction| Port {
            direction,
            computer: 5173,
            android: 3000,
        };

        adb.add_port(port(Direction::ToAndroid)).await.unwrap();
        adb.add_port(port(Direction::ToComputer)).await.unwrap();
        adb.remove_port(port(Direction::ToComputer)).await.unwrap();

        let log = std::fs::read_to_string(folder.path().join("adb.log")).unwrap();
        assert_eq!(
            log.lines().collect::<Vec<_>>(),
            [
                "-s emulator-5554 forward --no-rebind tcp:5173 tcp:3000",
                "-s emulator-5554 reverse --no-rebind tcp:3000 tcp:5173",
                "-s emulator-5554 reverse --remove tcp:3000",
            ]
        );
    }
}
