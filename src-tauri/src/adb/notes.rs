//! New notifications of Android, for the notifications of the computer.
//!
//! The home app holds them until ThabiPhone reads them once. Their contents
//! are never logged, so nothing here has `Debug`, and no error repeats them.

use serde::Deserialize;

use super::desktop::HOME;
use super::{Adb, finish};
use crate::apk::is_package_name;
use crate::errors::EmulatorError;

/// What stands in for contents that nobody else should see.
const HIDDEN: &str = "New notification";
/// With a number beside one of these, a text is taken for a one-time code.
/// "nambala", "khodi" and "chinsinsi" are Chichewa.
const CODE_WORDS: [&str; 9] = [
    "code",
    "otp",
    "verif",
    "password",
    "one-time",
    "2fa",
    "nambala",
    "khodi",
    "chinsinsi",
];
/// Only as whole words, because "shipping" has one of them in it.
const CODE_NAMES: [&str; 2] = ["pin", "pins"];

/// Whom the app lets see a notification while the phone is locked.
#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Audience {
    Public,
    /// Only that there is one. Android takes this for every app that says nothing.
    Private,
    Secret,
}

#[derive(Deserialize)]
pub struct Note {
    pub package: String,
    /// What opens the app, if anything does.
    pub activity: Option<String>,
    /// The name of the app.
    pub app: String,
    /// The same for a newer text of the same notification.
    pub number: i32,
    pub audience: Audience,
    pub title: String,
    pub text: String,
}

/// What the computer shows below the name of the app.
#[derive(PartialEq, Eq)]
#[cfg_attr(test, derive(Debug))]
pub struct Shown<'a> {
    pub title: &'a str,
    pub text: &'a str,
}

/// Decides what may leave Android. `None` is nothing at all.
pub fn shown<'a>(note: &'a Note, chosen: &[String]) -> Option<Shown<'a>> {
    if note.audience == Audience::Secret || !chosen.contains(&note.package) {
        return None;
    }
    let is_empty = note.title.is_empty() && note.text.is_empty();
    if note.audience == Audience::Private || is_empty || has_code(&note.title, &note.text) {
        return Some(Shown {
            title: "",
            text: HIDDEN,
        });
    }
    Some(Shown {
        title: &note.title,
        text: &note.text,
    })
}

/// Rather hides too much: the word and the number can be anywhere.
fn has_code(title: &str, text: &str) -> bool {
    let all = format!("{title}\n{text}").to_lowercase();
    let names_code = CODE_WORDS.iter().any(|word| all.contains(word))
        || all
            .split(|letter: char| !letter.is_alphanumeric())
            .any(|word| CODE_NAMES.contains(&word));
    names_code && has_number(&all)
}

/// 4 to 8 digits, also as "123 456" or "123-456".
fn has_number(text: &str) -> bool {
    let fits = |digits: usize| (4..=8).contains(&digits);
    // The digits in one piece, and those since the last other letter.
    let (mut piece, mut all, mut gap) = (0, 0, false);
    for letter in text.chars().chain(['\n']) {
        if letter.is_numeric() {
            piece += 1;
            all += 1;
            gap = false;
            continue;
        }
        if fits(piece) {
            return true;
        }
        piece = 0;
        if matches!(letter, ' ' | '-' | '\u{a0}') && !gap {
            gap = true;
            continue;
        }
        if fits(all) {
            return true;
        }
        (all, gap) = (0, false);
    }
    false
}

impl Adb {
    /// Lets the home app read the notifications of these apps. Android binds
    /// its service only from now on.
    pub async fn allow_notes(&self, apps: &[String]) -> Result<(), EmulatorError> {
        if !apps.iter().all(|name| is_package_name(name)) {
            return Err(EmulatorError::AppNotFound);
        }
        // Never empty, which the command would not take.
        self.update("notes", &format!("apps:s:,{}", apps.join(",")))
            .await?;
        self.shell(&format!("cmd notification allow_listener {HOME}/.Notes"))
            .await
            .map(drop)
    }

    pub async fn refuse_notes(&self) -> Result<(), EmulatorError> {
        self.shell(&format!("cmd notification disallow_listener {HOME}/.Notes"))
            .await
            .map(drop)
    }

    /// The new notifications. The home app forgets them with this.
    pub async fn take_notes(&self) -> Result<Vec<Note>, EmulatorError> {
        let question = format!("content read --uri content://{HOME}/notes");
        let output = finish(self.command().args(["exec-out", &question])).await?;
        // The reason could repeat a part of the text.
        serde_json::from_slice(&output.stdout)
            .map_err(|_| EmulatorError::Adb("The new notifications are not readable".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(audience: Audience, title: &str, text: &str) -> Note {
        Note {
            package: "org.chat".into(),
            activity: None,
            app: "Chat".into(),
            number: 1,
            audience,
            title: title.into(),
            text: text.into(),
        }
    }

    #[test]
    fn only_public_contents_of_chosen_apps_are_shown() {
        let chosen = ["org.chat".to_owned()];
        let hidden = Some(Shown {
            title: "",
            text: HIDDEN,
        });
        let open = note(Audience::Public, "Chisomo", "Lunch at 12:30?");
        assert_eq!(
            shown(&open, &chosen),
            Some(Shown {
                title: "Chisomo",
                text: "Lunch at 12:30?"
            })
        );
        assert_eq!(shown(&open, &["org.other".into()]), None);
        assert_eq!(shown(&open, &[]), None);

        let private = note(Audience::Private, "Chisomo", "Lunch?");
        assert_eq!(shown(&private, &chosen), hidden);
        let secret = note(Audience::Secret, "Chisomo", "Lunch?");
        assert_eq!(shown(&secret, &chosen), None);
        assert_eq!(shown(&note(Audience::Public, "", ""), &chosen), hidden);
        let code = note(Audience::Public, "Your code", "481516");
        assert_eq!(shown(&code, &chosen), hidden);
    }

    #[test]
    fn a_one_time_code_is_recognized() {
        for text in [
            "Your code is 4815",
            "G-481516 is your Google verification code",
            "OTP: 48151623",
            "Use 481 516 as your passcode",
            "481-516 is your WhatsApp code. Valid until 2026-12-25",
            "Your PIN is 4815.",
            "Nambala yanu ndi 481516",
            "Khodi yanu: 481516",
        ] {
            assert!(has_code("", text), "{text}");
        }
        for text in [
            "Your order 481516 is shipping today",
            "Your code has arrived",
            "Only 3 pins left",
            "Call 0999123456789 for the code",
            "Lunch at 12:30?",
        ] {
            assert!(!has_code("", text), "{text}");
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn notes_are_read_and_a_problem_does_not_repeat_them() {
        let folder = tempfile::tempdir().unwrap();
        let answer = r#"[{"package":"org.chat","app":"Chat","number":-7,"audience":"public","title":"Hi","text":"There"}]"#;
        let adb = super::super::script::adb(folder.path(), &format!("echo '{answer}'"));
        let notes = adb.take_notes().await.ok().unwrap();
        assert_eq!((notes.len(), notes[0].number), (1, -7));
        assert!(notes[0].activity.is_none());

        let adb = super::super::script::adb(folder.path(), "echo '\"a secret\"'");
        let error = adb.take_notes().await.err().unwrap();
        assert!(!error.to_string().contains("secret"), "{error}");
        assert!(adb.allow_notes(&["a; reboot".into()]).await.is_err());
    }
}
