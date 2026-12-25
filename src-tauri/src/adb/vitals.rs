//! What the phone itself uses, as its Linux counts it.
//!
//! One shell stays open for as long as someone looks. It answers each question
//! with commands that it contains, so no reading starts a process, neither
//! here nor in the phone. A reading costs the phone about 0.4 milliseconds.

use std::process::Stdio;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout};

use super::Adb;
use crate::errors::EmulatorError;
use crate::resources::AndroidMemory;

/// Answers every line with the first line of one file and three of the other.
const ANSWER: &str = "while read -r go; do read -r c </proc/stat; \
{ read -r t; read -r f; read -r a; } </proc/meminfo; echo \"$c|$t|$f|$a\"; done";
/// A paused Android does not answer at all.
const LIMIT: Duration = Duration::from_secs(5);

/// The time of all cores together since Android started, in Linux's ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ticks {
    busy: u64,
    all: u64,
}

impl Ticks {
    /// Reads `cpu  user nice system idle iowait irq softirq steal …`. Waiting
    /// for a disk is no work. The numbers after these are parts of others.
    fn parse(line: &str) -> Option<Self> {
        let values: Vec<u64> = line
            .strip_prefix("cpu ")?
            .split_whitespace()
            .take(8)
            .map(|value| value.parse().ok())
            .collect::<Option<_>>()?;
        let all = values.iter().sum();
        let idle = values.get(3)? + values.get(4)?;
        Some(Self {
            busy: all - idle,
            all,
        })
    }

    /// The busy share of all cores since then, from 0 to 100.
    pub fn share_since(self, earlier: Self) -> Option<f32> {
        let all = self.all.checked_sub(earlier.all).filter(|all| *all > 0)?;
        // Linux can take back a little of the waiting time.
        let busy = self.busy.saturating_sub(earlier.busy).min(all);
        Some(busy as f32 / all as f32 * 100.0)
    }
}

pub struct Vitals {
    // Ends together with this.
    _shell: Child,
    questions: ChildStdin,
    answers: Lines<BufReader<ChildStdout>>,
}

impl Adb {
    pub fn vitals(&self) -> Result<Vitals, EmulatorError> {
        let mut shell = self
            .command()
            .args(["shell", ANSWER])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(EmulatorError::io("Starting adb"))?;
        let questions = shell.stdin.take().expect("the input is piped");
        let output = shell.stdout.take().expect("the output is piped");
        Ok(Vitals {
            _shell: shell,
            questions,
            answers: BufReader::new(output).lines(),
        })
    }
}

impl Vitals {
    pub async fn read(&mut self) -> Result<(Ticks, AndroidMemory), EmulatorError> {
        let asked = async {
            self.questions.write_all(b"\n").await?;
            self.answers.next_line().await
        };
        let line = tokio::time::timeout(LIMIT, asked)
            .await
            .map_err(|_| EmulatorError::Adb("Android did not answer in time".into()))?
            .map_err(EmulatorError::io("Asking Android"))?;
        line.as_deref()
            .and_then(parse)
            .ok_or_else(|| EmulatorError::Adb("Android's report is not readable".into()))
    }
}

fn parse(line: &str) -> Option<(Ticks, AndroidMemory)> {
    let (ticks, memory) = line.split_once('|')?;
    let memory = AndroidMemory::parse(&memory.replace('|', "\n"))?;
    Some((Ticks::parse(ticks)?, memory))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MEMORY: &str = "MemTotal: 2026144 kB|MemFree:  60000 kB|MemAvailable:     850520 kB";

    #[test]
    fn waiting_for_a_disk_is_no_work() {
        let read = |line: &str| parse(&format!("{line}|{MEMORY}")).unwrap();
        let (first, memory) = read("cpu  100 0 100 700 100 0 0 0 50 0");
        let (second, _) = read("cpu  130 0 110 740 120 0 0 0 80 0");
        assert_eq!(second.share_since(first), Some(40.0));
        assert_eq!(first.share_since(first), None);
        assert_eq!(first.share_since(second), None);
        assert_eq!(memory.total_bytes, 2_026_144 * 1024);
        assert_eq!(memory.available_bytes, 850_520 * 1024);
        assert!(parse("error: device offline").is_none());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn one_shell_answers_every_question() {
        let folder = tempfile::tempdir().unwrap();
        let adb = super::super::script::adb(
            folder.path(),
            &format!(
                r#"n=0; while read -r go; do n=$((n+10)); echo "cpu  $n 0 0 $((n*3)) 0 0 0 0|{MEMORY}"; done"#
            ),
        );
        let mut vitals = adb.vitals().unwrap();
        let (first, _) = vitals.read().await.unwrap();
        let (second, _) = vitals.read().await.unwrap();
        assert_eq!(second.share_since(first), Some(25.0));
    }
}
