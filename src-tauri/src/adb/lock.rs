//! Android's screen lock. Android alone knows the code and checks it. What is
//! read here only tells which code it wants, and where its page takes it.

use std::path::Path;
use std::time::Duration;

use serde::Serialize;

use super::Adb;
use crate::errors::EmulatorError;

/// The page is still there while it fades away, but the device is open then.
const STATE: &str = "dumpsys trust | grep -m 1 -o deviceLocked=.; dumpsys window policy | grep -m 2 -E ' (showing|secure)='; \
     dumpsys lock_settings | grep -m 1 CredentialType:; true";
/// Android describes the pages of its system by their parts. The name of the
/// window saves it from describing all the rest too.
const PAGE: &str = "p() { dumpsys activity service com.android.systemui/.SystemUIService $1 \
     2>/dev/null | grep -A 90 'app:id/keyguard_bouncer_container}'; }; \
     p NotificationShadeWindowControllerImpl || p; true";
/// Back leaves a message that lies over the page, or the page itself. A page
/// that has refused a code takes no keys until it opens again. What checks the
/// code starts a moment after Android, and until then it is always wrong.
const OPEN: &str = "i=0; while [ $i -lt 40 ] && \
     ! service list | grep -q android.service.gatekeeper; do i=$((i + 1)); sleep 0.1; done; \
     if dumpsys window policy | grep -q ' showing=true'; then \
     input keyevent KEYCODE_BACK; wm dismiss-keyguard; fi";
/// Which code Android has, also while it is open.
const CODE: &str = "dumpsys lock_settings | grep -m 1 CredentialType:; true";
/// Shuts the lock like the power button, and lights the screen again.
const SHUT: &str = "input keyevent KEYCODE_SLEEP; \
     for n in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do \
     dumpsys window policy | grep -q ' showing=true' && break; sleep 0.1; done; \
     input keyevent KEYCODE_WAKEUP";
const CHOOSE: &str = "am start -a android.app.action.SET_NEW_PASSWORD";
const CHECKED: &str = "logcat -d -s LockSettingsService | grep -E 'Verifying|verified' | tail -n 1";
/// Takes away Android's message about too many codes, which would lie over the
/// page also after the time is over. The page itself counts the seconds then.
const AWAY: &str = "input keyevent KEYCODE_SLEEP; sleep 0.5; \
     input keyevent KEYCODE_WAKEUP; wm dismiss-keyguard; sleep 0.5";
/// The page as text, for what is not among its parts.
const TEXT: &str = "f=/data/local/tmp/page.xml; uiautomator dump $f >/dev/null && cat $f; rm -f $f";
/// How long Android takes to show the page.
const LOOKS: usize = 12;
const LOOK: Duration = Duration::from_millis(150);

/// There while Android has a code. The page waits for the answer then, and the
/// start of every other phone takes no longer.
const MARKER: &str = "locked";

/// What the person has to enter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Pin,
    Password,
    Pattern,
}

/// The place on Android's page that takes the code.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Entry {
    pub kind: Kind,
    /// After too many tries, Android takes nothing for a while.
    pub enabled: bool,
    pub focused: bool,
    /// Left, top, width and height, as shares of the screen.
    pub place: [f32; 4],
}

impl Entry {
    pub fn is_ready(&self) -> bool {
        // A pattern is drawn, so it needs no focus.
        self.enabled && (self.focused || self.kind == Kind::Pattern)
    }
}

impl Adb {
    /// What Android asks for now, or nothing while it is open. A lock without
    /// a code, which a swipe opens, is none.
    pub async fn lock(&self) -> Result<Option<Kind>, EmulatorError> {
        Ok(kind(&self.shell(STATE).await?))
    }

    pub async fn has_code(&self) -> Result<bool, EmulatorError> {
        Ok(code(&self.shell(CODE).await?).is_some())
    }

    /// Answers with what Android asks for from now on.
    pub async fn shut_lock(&self) -> Result<Kind, EmulatorError> {
        self.shell(SHUT).await?;
        for _ in 0..LOOKS {
            if let Some(kind) = self.lock().await? {
                return Ok(kind);
            }
            tokio::time::sleep(LOOK).await;
        }
        Err(EmulatorError::Adb("Android did not lock itself".into()))
    }

    /// Android's own page for a new code.
    pub async fn choose_code(&self) -> Result<(), EmulatorError> {
        self.shell(CHOOSE).await.map(drop)
    }

    /// The page for the code, if Android shows it.
    pub async fn code_page(&self) -> Result<Option<Entry>, EmulatorError> {
        Ok(entry(&self.shell(PAGE).await?))
    }

    /// Shows the page anew, so that it is empty and takes keys.
    pub async fn open_code_page(&self) -> Result<Option<Entry>, EmulatorError> {
        self.shell(OPEN).await?;
        let mut page = None;
        for _ in 0..LOOKS {
            tokio::time::sleep(LOOK).await;
            page = self.code_page().await?;
            if page.is_some_and(|page| page.is_ready() || !page.enabled) {
                break;
            }
        }
        Ok(page)
    }

    /// How many seconds Android still refuses every code, as its page says.
    pub async fn waiting_time(&self) -> Result<Option<u32>, EmulatorError> {
        let wait = seconds(&self.shell(TEXT).await?);
        self.shell(AWAY).await?;
        Ok(wait)
    }

    /// Whether Android looked at a code last and has not accepted it, or not
    /// yet. Its log never has the code itself.
    pub async fn is_refused(&self) -> Result<bool, EmulatorError> {
        let last = self.shell(CHECKED).await?;
        Ok(last.contains("Verifying"))
    }

    /// After a full start, Android opens its files only with the first code.
    pub async fn is_opened(&self) -> Result<bool, EmulatorError> {
        Ok(self.shell("getprop sys.user.0.ce_available").await? == "true")
    }

    /// Whether the home screen is there. Android has a page of its own while it
    /// opens its files.
    pub async fn is_home(&self) -> Result<bool, EmulatorError> {
        let text = self
            .shell("dumpsys window | grep -m 1 mCurrentFocus=")
            .await?;
        Ok(text.contains('/') && !text.contains("FallbackHome"))
    }
}

/// What the device had when somebody looked last.
pub fn remember(folder: &Path, is_locked: bool) {
    let file = folder.join(MARKER);
    let done = match is_locked {
        true => std::fs::write(&file, ""),
        false if file.exists() => std::fs::remove_file(&file),
        false => return,
    };
    if let Err(error) = done {
        tracing::warn!(%error, "the next start does not know about the lock");
    }
}

pub fn is_expected(folder: &Path) -> bool {
    folder.join(MARKER).exists()
}

fn kind(text: &str) -> Option<Kind> {
    if !["showing=true", "secure=true", "deviceLocked=1"]
        .iter()
        .all(|part| text.contains(part))
    {
        return None;
    }
    code(text)
}

fn code(text: &str) -> Option<Kind> {
    match text.split_once("CredentialType:")?.1.trim() {
        "PIN" => Some(Kind::Pin),
        "PASSWORD" => Some(Kind::Password),
        "PATTERN" => Some(Kind::Pattern),
        _ => None,
    }
}

/// Every part stands below the one that it lies in, and its place counts from
/// there: `name{number VFED..... .F...... 0,247-435,682 #7f0a app:id/x}`.
fn entry(text: &str) -> Option<Entry> {
    let mut above: Vec<(usize, [f32; 4])> = Vec::new();
    let mut hidden: Option<usize> = None;
    for line in text.lines() {
        let depth = line.len() - line.trim_start().len();
        if above.first().is_some_and(|(first, _)| depth <= *first) {
            break;
        }
        if hidden.is_some_and(|hidden| depth > hidden) {
            continue;
        }
        // Some parts describe themselves in another way.
        let Some((flags, states, [x, y, right, bottom])) = part(line) else {
            continue;
        };
        hidden = (!flags.starts_with('V')).then_some(depth);
        if hidden.is_some() {
            continue;
        }
        above.retain(|(other, _)| *other < depth);
        let [left, top] = above.last().map_or([0.0; 2], |(_, [x, y, ..])| [*x, *y]);
        let place = [left + x, top + y, right - x, bottom - y];
        above.push((depth, place));
        let kind = match line.split_once("app:id/").map(|(_, name)| name) {
            Some(name) if name.starts_with("pinEntry") => Kind::Pin,
            Some(name) if name.starts_with("passwordEntry") => Kind::Password,
            Some(name) if name.starts_with("lockPatternView") => Kind::Pattern,
            _ => continue,
        };
        let [_, _, width, height] = above.first()?.1;
        return Some(Entry {
            kind,
            enabled: flags.as_bytes().get(2) == Some(&b'E'),
            focused: states.as_bytes().get(1) == Some(&b'F'),
            place: [
                place[0] / width,
                place[1] / height,
                place[2] / width,
                place[3] / height,
            ],
        });
    }
    None
}

/// Two groups of flags, and the place.
fn part(line: &str) -> Option<(&str, &str, [f32; 4])> {
    let mut words = line.split_once('{')?.1.split_whitespace().skip(1);
    let (flags, states) = (words.next()?, words.next()?);
    let place = words.next()?.trim_end_matches('}');
    Some((flags, states, numbers(place)?))
}

/// `0,247-435,682`, where a number can be negative.
fn numbers(place: &str) -> Option<[f32; 4]> {
    let split = 1 + place
        .get(1..)?
        .find('-')
        .filter(|at| place[..=*at].contains(','))?;
    let pair = |text: &str| {
        let (one, other) = text.split_once(',')?;
        Some([one.parse().ok()?, other.parse().ok()?])
    };
    let ([x, y], [right, bottom]) = (pair(&place[..split])?, pair(&place[split + 1..])?);
    Some([x, y, right, bottom])
}

/// The last number in the message of the page, in any language.
fn seconds(page: &str) -> Option<u32> {
    let message = page.split('<').find(|part| {
        ["bouncer_", "android:id/message"]
            .iter()
            .any(|name| part.contains(name))
            && text_of(part).is_some_and(|text| text.contains(|c: char| c.is_numeric()))
    })?;
    text_of(message)?
        .split(|character: char| !character.is_ascii_digit())
        .rfind(|part| !part.is_empty())?
        .parse()
        .ok()
}

fn text_of(part: &str) -> Option<&str> {
    part.split_once(" text=\"")?
        .1
        .split_once('"')
        .map(|(text, _)| text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATTERN: &str = "\
          android.widget.FrameLayout{f19 V.E...... ........ 0,0-1600,960 #7f0a03a7 app:id/keyguard_bouncer_container}
            com.android.KeyguardSecurityContainer{ef1 V.E...... ........ 0,0-1600,960 #7f app:id/keyguard_security_container}
              com.android.KeyguardSecurityViewFlipper{abf V.E...... ........ 0,55-800,885 #7f app:id/view_flipper}
                com.android.KeyguardPINView{533 G.E...... ......I. 0,0-0,0 #7f app:id/keyguard_pin_view}
                  com.android.PasswordTextView{dcf VFED..... ..S..... 0,0-0,0 #7f app:id/pinEntry}
                com.android.KeyguardPatternView{3fa V.E...... ........ 182,15-617,830 #7f app:id/keyguard_pattern_view}
                  com.android.BouncerMessageView{f4a V.E...... ........ 0,53-435,53 #7f app:id/bouncer_message_view}
                  com.android.Other[x]
                  com.android.Other{1 with words}
                  androidx.ConstraintLayout{33b V.E...... ........ 0,53-435,735 #7f app:id/pattern_container}
                    com.android.LockPatternView{269 VFED..C.. .F...... 0,247-435,682 #7f app:id/lockPatternView}
          com.android.Other{269 VFED..C.. .F...... 0,0-435,682 #7f app:id/pinEntry}";

    #[test]
    fn the_page_tells_where_the_code_goes() {
        let page = entry(PATTERN).unwrap();
        assert_eq!(page.kind, Kind::Pattern);
        assert!(page.is_ready());
        assert_eq!(
            page.place,
            [182.0 / 1600.0, 370.0 / 960.0, 435.0 / 1600.0, 435.0 / 960.0]
        );

        let password = PATTERN.replace("lockPatternView}", "passwordEntry aid=4}");
        assert_eq!(entry(&password).unwrap().kind, Kind::Password);
        let refused = password.replace(".F......", "........");
        assert!(!entry(&refused).unwrap().is_ready());
        assert!(!entry(&password.replace("VFED", "VF.D")).unwrap().enabled);
        assert_eq!(entry(""), None);
        assert_eq!(numbers("-5,10--1,20"), Some([-5.0, 10.0, -1.0, 20.0]));
    }

    #[test]
    fn only_a_lock_with_a_code_counts() {
        let text = |showing, secure, kind| {
            format!(
                "deviceLocked=1\n      showing={showing}\n      secure={secure}\n    CredentialType: {kind}"
            )
        };
        assert_eq!(kind(&text(true, true, "PIN")), Some(Kind::Pin));
        // The one that it has while it is open.
        assert_eq!(code("CredentialType: PATTERN"), Some(Kind::Pattern));
        assert_eq!(code("CredentialType: NONE"), None);
        assert_eq!(code(""), None);
        assert_eq!(kind(&text(true, true, "PATTERN")), Some(Kind::Pattern));
        assert_eq!(kind(&text(false, true, "PASSWORD")), None);
        assert_eq!(kind(&text(true, false, "NONE")), None);
        let open = text(true, true, "PIN").replace("Locked=1", "Locked=0");
        assert_eq!(kind(&open), None);
        assert_eq!(kind(""), None);
    }

    #[test]
    fn the_waiting_time_is_the_last_number() {
        let page = |id, text| {
            format!(
                "<node text=\"16:40\" resource-id=\"x\"/><node index=\"0\" text=\"{text}\" resource-id=\"{id}\"/>"
            )
        };
        let message = page(
            "android:id/message",
            "Wrong 5 times. &#10;&#10;Try again in 30 seconds.",
        );
        assert_eq!(seconds(&message), Some(30));
        let area = "com.android.systemui:id/bouncer_message_area";
        assert_eq!(seconds(&page(area, "Try again in 7 seconds.")), Some(7));
        assert_eq!(seconds(&page(area, "Enter your PIN")), None);
    }
}
