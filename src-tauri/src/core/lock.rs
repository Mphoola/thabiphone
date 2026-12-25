//! Opens Android's screen lock from the page of ThabiPhone.
//!
//! Android checks the code itself. It gets it like from a keyboard or a
//! finger, so there is no other way in, and its limit for wrong tries counts.
//! The code is never kept, written down or part of a command.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::AppState;
use crate::adb::Adb;
use crate::adb::lock::{self, Entry, Kind};
use crate::device::DeviceId;
use crate::engine::input::{Input, Rotation};
use crate::errors::EmulatorError;

const LOOK: Duration = Duration::from_millis(100);
/// How long Android checks a code.
const LOOKS: usize = 35;
/// Refused for so many looks means a wrong code.
const REFUSED: u32 = 6;
/// How long it needs to open its files after a full start.
const HOME_LOOKS: usize = 100;
/// Between two keys, or two points of a pattern.
const STEP: Duration = Duration::from_millis(15);
/// A space comes through the home app's keyboard, so other keys could overtake it.
const WITH_SPACE: Duration = Duration::from_millis(100);
const FINGER: u8 = 0;
/// Android's own first waiting time.
const USUAL_WAIT: u32 = 30;

/// Has no `Debug`, so that it cannot end up in a log.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Code {
    Text(String),
    /// The points in their order. They count from 0 at the top left, by row.
    Pattern(Vec<u8>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Lock {
    pub kind: Kind,
    /// For how many seconds Android refuses every code.
    pub wait: Option<u32>,
}

impl AppState {
    /// Whether Android had a code. Asks nobody.
    pub fn expects_lock(&self, id: &DeviceId) -> bool {
        lock::is_expected(&self.device_folder(id))
    }

    pub async fn lock(&self, id: &DeviceId) -> Result<Option<Kind>, EmulatorError> {
        let kind = self.engine()?.adb(id).await?.lock().await?;
        if kind.is_some() {
            lock::remember(&self.device_folder(id), true);
        }
        Ok(kind)
    }

    /// Lets Android wait for the code. Nothing if it is open.
    pub async fn open_lock(&self, id: &DeviceId) -> Result<Option<Lock>, EmulatorError> {
        let adb = self.engine()?.adb(id).await?;
        let Some(kind) = adb.lock().await? else {
            return Ok(None);
        };
        let page = adb.open_code_page().await?;
        let wait = match page {
            Some(page) if !page.enabled => Some(waiting_time(&adb).await?),
            _ => None,
        };
        Ok(Some(Lock { kind, wait }))
    }

    /// Gives Android a code. Answers with the lock if it is still there.
    pub async fn unlock(&self, id: &DeviceId, code: Code) -> Result<Option<Lock>, EmulatorError> {
        let adb = self.engine()?.adb(id).await?;
        if adb.lock().await?.is_none() {
            return Ok(None);
        }
        let mut page = adb.code_page().await?;
        if !page.is_some_and(|page| page.is_ready()) {
            page = adb.open_code_page().await?;
        }
        let Some(page) = page.filter(|page| page.is_ready()) else {
            return self.open_lock(id).await;
        };
        let step = match &code {
            Code::Text(text) if text.contains(' ') => WITH_SPACE,
            _ => STEP,
        };
        for inputs in inputs(code, page)? {
            self.send_input(id, inputs).await?;
            tokio::time::sleep(step).await;
        }
        let mut refused = 0;
        for _ in 0..LOOKS {
            tokio::time::sleep(LOOK).await;
            if adb.lock().await?.is_none() {
                self.opened(&adb).await?;
                return Ok(None);
            }
            // The check itself takes a moment. Without a word in the log, as
            // for a code that is too short, all looks pass.
            refused = match adb.is_refused().await? {
                true => refused + 1,
                false => 0,
            };
            if refused == REFUSED {
                break;
            }
        }
        let lock = self.open_lock(id).await?;
        // A slow computer may have opened it only now.
        if lock.is_some() && adb.lock().await?.is_none() {
            self.opened(&adb).await?;
            return Ok(None);
        }
        Ok(lock)
    }

    async fn opened(&self, adb: &Adb) -> Result<(), EmulatorError> {
        for _ in 0..HOME_LOOKS {
            if adb.is_home().await? {
                break;
            }
            tokio::time::sleep(LOOK).await;
        }
        // The shared folder waits for Android's files.
        self.look_again();
        Ok(())
    }
}

async fn waiting_time(adb: &Adb) -> Result<u32, EmulatorError> {
    Ok(adb.waiting_time().await?.unwrap_or(USUAL_WAIT))
}

/// What Android gets, in parts that need a moment between them.
fn inputs(code: Code, page: Entry) -> Result<Vec<Vec<Input>>, EmulatorError> {
    match code {
        Code::Text(text) if page.kind != Kind::Pattern => {
            let fits = |character: char| match page.kind {
                Kind::Pin => character.is_ascii_digit(),
                _ => matches!(character, ' '..='~'),
            };
            if text.is_empty() || !text.chars().all(fits) {
                return Err(EmulatorError::NotACode);
            }
            let mut inputs: Vec<_> = text
                .chars()
                .map(|character| {
                    vec![Input::Text {
                        text: character.into(),
                    }]
                })
                .collect();
            let enter = |down| Input::Key {
                key: "Enter".into(),
                down,
            };
            inputs.push(vec![enter(true), enter(false)]);
            Ok(inputs)
        }
        Code::Pattern(points) if page.kind == Kind::Pattern => {
            if points.is_empty() || points.iter().any(|point| *point > 8) {
                return Err(EmulatorError::NotACode);
            }
            let [left, top, width, height] = page.place;
            let at = |point: u8| {
                let (column, row) = (f32::from(point % 3), f32::from(point / 3));
                (
                    left + (column + 0.5) / 3.0 * width,
                    top + (row + 0.5) / 3.0 * height,
                )
            };
            let touch = |(x, y), down| {
                vec![Input::Touch {
                    finger: FINGER,
                    x,
                    y,
                    down,
                    rotation: Rotation::Portrait,
                }]
            };
            let mut inputs: Vec<_> = points.iter().map(|point| touch(at(*point), true)).collect();
            let last = points.last().expect("there is a point");
            inputs.push(touch(at(*last), false));
            Ok(inputs)
        }
        _ => Err(EmulatorError::NotACode),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(kind: Kind) -> Entry {
        Entry {
            kind,
            enabled: true,
            focused: true,
            place: [0.1, 0.4, 0.3, 0.6],
        }
    }

    #[test]
    fn a_code_is_typed_or_drawn() {
        let typed = inputs(Code::Text("25".into()), page(Kind::Pin)).unwrap();
        assert_eq!(typed.len(), 3);
        assert!(matches!(&typed[1][0], Input::Text { text } if text == "5"));
        assert!(matches!(&typed[2][1], Input::Key { key, down: false } if key == "Enter"));

        let drawn = inputs(Code::Pattern(vec![0, 5]), page(Kind::Pattern)).unwrap();
        let places: Vec<_> = drawn
            .iter()
            .map(|inputs| match inputs[0] {
                Input::Touch { x, y, down, .. } => ((x * 100.0).round(), (y * 100.0).round(), down),
                _ => panic!("not a touch"),
            })
            .collect();
        assert_eq!(
            places,
            [(15.0, 50.0, true), (35.0, 70.0, true), (35.0, 70.0, false)]
        );
    }

    #[test]
    fn what_cannot_be_the_code_does_not_cost_a_try() {
        let refused = |code, kind| inputs(code, page(kind)).is_err();
        assert!(refused(Code::Text(String::new()), Kind::Password));
        assert!(refused(Code::Text("12a".into()), Kind::Pin));
        assert!(refused(Code::Text("é".into()), Kind::Password));
        assert!(refused(Code::Text("12".into()), Kind::Pattern));
        assert!(refused(Code::Pattern(vec![1, 9]), Kind::Pattern));
        assert!(refused(Code::Pattern(vec![1, 2]), Kind::Pin));
    }
}
