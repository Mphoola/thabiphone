//! What a person does with a running device, independent of the engine.

use serde::{Deserialize, Serialize};

/// How the device is held. The numbers are quarter turns to the left.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[repr(u8)]
pub enum Rotation {
    #[default]
    Portrait = 0,
    Landscape = 1,
    ReversePortrait = 2,
    ReverseLandscape = 3,
}

impl Rotation {
    pub fn from_quarter_turns(turns: i32) -> Self {
        match turns {
            1 => Self::Landscape,
            2 => Self::ReversePortrait,
            3 => Self::ReverseLandscape,
            _ => Self::Portrait,
        }
    }

    /// Finds the place on the device's own, unturned screen for a place on the
    /// picture the person sees. Both count from 0 to 1, from the top left.
    pub fn to_device(self, x: f32, y: f32) -> (f32, f32) {
        match self {
            Self::Portrait => (x, y),
            Self::Landscape => (1.0 - y, x),
            Self::ReversePortrait => (1.0 - x, 1.0 - y),
            Self::ReverseLandscape => (y, 1.0 - x),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Input {
    /// A finger that touches, moves or lets go. `x` and `y` count from 0 to 1
    /// on the picture, which was shown in this `rotation`.
    Touch {
        finger: u8,
        x: f32,
        y: f32,
        down: bool,
        rotation: Rotation,
    },
    /// A key by its name in the web's `KeyboardEvent.key`.
    Key { key: String, down: bool },
    /// Characters as a keyboard would type them, ASCII only.
    Text { text: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The corners of the picture, when the device is turned to the left: its
    /// own top right corner is then at the top left.
    #[test]
    fn a_turned_picture_leads_to_the_right_place_on_the_device() {
        assert_eq!(Rotation::Portrait.to_device(0.2, 0.7), (0.2, 0.7));
        assert_eq!(Rotation::Landscape.to_device(0.0, 0.0), (1.0, 0.0));
        assert_eq!(Rotation::Landscape.to_device(1.0, 0.0), (1.0, 1.0));
        assert_eq!(Rotation::Landscape.to_device(0.0, 1.0), (0.0, 0.0));
        assert_eq!(Rotation::ReversePortrait.to_device(0.0, 0.0), (1.0, 1.0));
        assert_eq!(Rotation::ReverseLandscape.to_device(0.0, 0.0), (0.0, 1.0));
        assert_eq!(Rotation::ReverseLandscape.to_device(1.0, 0.0), (0.0, 0.0));
    }
}
