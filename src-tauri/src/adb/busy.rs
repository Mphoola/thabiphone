//! Whether Android has something to finish, and what it can do without.

use super::Adb;
use crate::errors::EmulatorError;

/// Apps that play, call, copy or keep the screen on hold a lock. A download
/// shows in the network, so that is counted twice.
const LOCKS: &str = "dumpsys power | grep -m 1 '^Wake Locks: size='";
const NETWORK: &str = "grep -E '^ *(eth|wlan)0:' /proc/net/dev; echo";
/// Chats and mail keep in touch with much less than this in a second.
const DOWNLOAD: u64 = 33_000;
/// Tells the computer which parts of the disk nobody uses any more.
const TIDY: &str = "sm fstrim";

const FREE: &str = "m() { grep MemAvailable: /proc/meminfo; }; m; am kill-all; sleep 1; m";

impl Adb {
    /// Looks for that many seconds. What cannot be read counts as busy.
    pub async fn is_working(&self, seconds: u32) -> Result<bool, EmulatorError> {
        if self.is_playing().await? {
            return Ok(true);
        }
        let work = format!("{LOCKS}; {NETWORK}; sleep {seconds}; {NETWORK}");
        Ok(works(&self.shell(&work).await?, seconds).unwrap_or(true))
    }

    /// Gives the space of deleted files back to the computer. Android goes on
    /// with that by itself for some seconds.
    pub async fn tidy_disk(&self) -> Result<(), EmulatorError> {
        self.shell(TIDY).await.map(drop)
    }

    /// Ends the apps that Android only keeps for a faster return. An app that
    /// is open, plays or works goes on. Returns how many bytes that freed.
    pub async fn free_memory(&self) -> Result<u64, EmulatorError> {
        let text = self.shell(FREE).await?;
        let mut free = text
            .lines()
            .filter_map(|line| line.split_whitespace().nth(1)?.parse::<u64>().ok());
        match (free.next(), free.next()) {
            (Some(before), Some(after)) => Ok(after.saturating_sub(before) * 1024),
            _ => Err(EmulatorError::Adb(
                "Android's memory report is not readable".into(),
            )),
        }
    }
}

fn works(text: &str, seconds: u32) -> Option<bool> {
    let (locks, network) = text.split_once('\n')?;
    let locks: u32 = locks.trim().rsplit('=').next()?.parse().ok()?;
    let (before, after) = network.split_once("\n\n")?;
    Some(locks > 0 || bytes(after)?.saturating_sub(bytes(before)?) > DOWNLOAD * u64::from(seconds))
}

/// Received and sent, over all connections.
fn bytes(text: &str) -> Option<u64> {
    let mut all = 0;
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let mut values = line.split_once(':')?.1.split_whitespace();
        let mut next = |at| values.nth(at)?.parse::<u64>().ok();
        all += next(0)? + next(7)?;
    }
    Some(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(locks: u32, received: u64, sent: u64) -> String {
        let line = |received, sent| {
            format!(
                "  eth0: {received} 14916 0 0 0 0 0 0 {sent} 9 0 0 0 0 0 0\n wlan0: 5 1 0 0 0 0 0 0 5 1 0 0 0 0 0 0\n"
            )
        };
        format!(
            "Wake Locks: size={locks}\n{}\n{}",
            line(1000, 1000),
            line(1000 + received, 1000 + sent)
        )
    }

    #[test]
    fn locks_and_downloads_keep_android_awake() {
        assert_eq!(works(&report(0, 2_000, 1_000), 3), Some(false));
        assert_eq!(works(&report(1, 0, 0), 3), Some(true));
        assert_eq!(works(&report(0, 90_000, 20_000), 3), Some(true));
        assert_eq!(works(&report(0, 30_000, 10_000), 1), Some(true));
        assert_eq!(works("something else", 3), None);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn tells_how_much_became_free() {
        let folder = tempfile::tempdir().unwrap();
        let answer = "echo 'MemAvailable:     849128 kB'; echo 'MemAvailable:    1181580 kB'";
        let adb = super::super::script::adb(folder.path(), answer);
        assert_eq!(adb.free_memory().await.unwrap(), 332_452 * 1024);
    }
}
