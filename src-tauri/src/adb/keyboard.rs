//! Android's keyboard on the screen. The person types on the computer's, so it
//! only takes room.

use super::Adb;
use crate::errors::EmulatorError;

/// In the home app of a desktop. It shows nothing. Google's keyboard leaves a
/// black strip at the lower edge while it is hidden.
const NOTHING: &str = "com.thabiphone.home/.Keys";
/// ThabiPhone's own note in Android's settings: the person's own keyboard.
const NOTE: &str = "thabiphone_keyboard";

impl Adb {
    /// Works at once, also in an app that waits for text now.
    pub async fn show_keyboard(&self, shown: bool, desktop: bool) -> Result<(), EmulatorError> {
        let mut script = format!(
            "settings put secure show_ime_with_hard_keyboard {}",
            u8::from(shown)
        );
        if desktop {
            script += &if shown {
                format!(
                    "
was=$(settings get global {NOTE})
case \"$was\" in */*) ime set \"$was\";; esac
ime disable {NOTHING}"
                )
            } else {
                format!(
                    "
now=$(settings get secure default_input_method)
case \"$now\" in com.thabiphone.home/*) ;; */*) settings put global {NOTE} \"$now\";; esac
# Android notices a new home app only after a moment.
for try in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do
ime enable {NOTHING} && ime set {NOTHING} && exit 0
sleep 0.2
done
exit 1"
                )
            };
        }
        self.shell(&script).await.map(drop)
    }
}

#[cfg(all(test, unix))]
mod tests {
    #[tokio::test]
    async fn a_desktop_gets_a_keyboard_without_a_picture_and_its_own_one_back() {
        let folder = tempfile::tempdir().unwrap();
        // Runs what Android would, with stand-ins for its programs.
        let adb = super::super::script::adb(
            folder.path(),
            r#"cd "$(dirname "$0")"
settings() { case "$1 $3" in
"get default_input_method") echo org.keys/.Own;;
"get thabiphone_keyboard") cat note;;
"put thabiphone_keyboard") echo "$4" > note;;
*) echo "settings $*" >> asked;; esac; }
ime() { echo "ime $*" >> asked; [ -e known ] || { touch known; return 1; }; }
sleep() { :; }
eval "$4""#,
        );
        adb.show_keyboard(false, true).await.unwrap();
        adb.show_keyboard(true, true).await.unwrap();
        adb.show_keyboard(false, false).await.unwrap();
        let asked = std::fs::read_to_string(folder.path().join("asked")).unwrap();
        let hard = "settings put secure show_ime_with_hard_keyboard";
        assert_eq!(
            asked.lines().collect::<Vec<_>>(),
            [
                format!("{hard} 0").as_str(),
                "ime enable com.thabiphone.home/.Keys",
                "ime enable com.thabiphone.home/.Keys",
                "ime set com.thabiphone.home/.Keys",
                &format!("{hard} 1"),
                "ime set org.keys/.Own",
                "ime disable com.thabiphone.home/.Keys",
                &format!("{hard} 0"),
            ]
        );
    }
}
