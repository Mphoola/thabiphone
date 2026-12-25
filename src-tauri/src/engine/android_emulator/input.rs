//! Turns input into the messages of the emulator's `streamInputEvent`. They
//! mirror `emulator_controller.proto`, like those in [`super::control`].

use prost::Message;

use crate::engine::input::Input;

const KEY_DOWN: i32 = 0;
const KEY_UP: i32 = 1;
/// Any value above zero means that the finger touches the screen.
const PRESSED: i32 = 1024;
/// The finger stays down until it is lifted, however long that takes.
const NEVER_EXPIRE: i32 = 1;

#[derive(Clone, PartialEq, Message)]
pub struct InputEvent {
    #[prost(oneof = "Event", tags = "1, 2")]
    event: Option<Event>,
}

#[derive(Clone, PartialEq, prost::Oneof)]
enum Event {
    #[prost(message, tag = "1")]
    Key(KeyboardEvent),
    #[prost(message, tag = "2")]
    Touch(TouchEvent),
}

#[derive(Clone, PartialEq, Message)]
struct KeyboardEvent {
    #[prost(int32, tag = "2")]
    event_type: i32,
    #[prost(string, tag = "4")]
    key: String,
    #[prost(string, tag = "5")]
    text: String,
}

#[derive(Clone, PartialEq, Message)]
struct TouchEvent {
    #[prost(message, repeated, tag = "1")]
    touches: Vec<Touch>,
}

#[derive(Clone, PartialEq, Message)]
struct Touch {
    #[prost(int32, tag = "1")]
    x: i32,
    #[prost(int32, tag = "2")]
    y: i32,
    #[prost(int32, tag = "3")]
    identifier: i32,
    #[prost(int32, tag = "4")]
    pressure: i32,
    #[prost(int32, tag = "7")]
    expiration: i32,
}

impl InputEvent {
    /// `display` is the size of the device's unturned screen.
    pub fn new(input: Input, display: (u32, u32)) -> Self {
        let event = match input {
            Input::Touch {
                finger,
                x,
                y,
                down,
                rotation,
            } => {
                let (x, y) = rotation.to_device(x, y);
                Event::Touch(TouchEvent {
                    touches: vec![Touch {
                        x: pixel(x, display.0),
                        y: pixel(y, display.1),
                        identifier: finger.into(),
                        pressure: if down { PRESSED } else { 0 },
                        expiration: NEVER_EXPIRE,
                    }],
                })
            }
            Input::Key { key, down } => Event::Key(KeyboardEvent {
                event_type: if down { KEY_DOWN } else { KEY_UP },
                key,
                text: String::new(),
            }),
            Input::Text { text } => Event::Key(KeyboardEvent {
                event_type: KEY_DOWN,
                key: String::new(),
                text,
            }),
        };
        Self { event: Some(event) }
    }
}

/// Stays on the screen, also for a finger that left the picture.
fn pixel(position: f32, size: u32) -> i32 {
    let last = size.saturating_sub(1) as f32;
    (position * size as f32).clamp(0.0, last) as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::input::Rotation;

    fn touch(x: f32, y: f32, rotation: Rotation) -> (i32, i32) {
        let input = Input::Touch {
            finger: 0,
            x,
            y,
            down: true,
            rotation,
        };
        match InputEvent::new(input, (720, 1280)).event {
            Some(Event::Touch(event)) => (event.touches[0].x, event.touches[0].y),
            other => panic!("not a touch: {other:?}"),
        }
    }

    #[test]
    fn touches_use_the_pixels_of_the_unturned_screen() {
        assert_eq!(touch(0.5, 0.25, Rotation::Portrait), (360, 320));
        assert_eq!(touch(0.25, 0.5, Rotation::Landscape), (360, 320));
        assert_eq!(touch(2.0, -1.0, Rotation::Portrait), (719, 0));
    }

    /// Bytes as another Protocol Buffers program writes them.
    #[test]
    fn a_key_has_the_expected_bytes() {
        let input = Input::Key {
            key: "Tab".into(),
            down: false,
        };

        assert_eq!(
            InputEvent::new(input, (720, 1280)).encode_to_vec(),
            [0x0A, 0x07, 0x10, 0x01, 0x22, 0x03, b'T', b'a', b'b']
        );
    }
}
