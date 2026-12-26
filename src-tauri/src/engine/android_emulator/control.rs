//! The part of the emulator's gRPC interface that ThabiPhone uses.
//!
//! The messages mirror `emulator_controller.proto`, which ships with the
//! emulator under the Apache License 2.0. Only the fields used here are
//! declared; Protocol Buffers ignore the rest. Field numbers must match.

use prost::Message;
use tokio::sync::mpsc;
use tonic::client::Grpc;
use tonic::codegen::http::uri::PathAndQuery;
use tonic::codegen::tokio_stream::wrappers::ReceiverStream;
use tonic::metadata::{Ascii, MetadataValue};
use tonic::transport::{Channel, Endpoint};
use tonic::{Request, Status};
use tonic_prost::ProstCodec;

use super::input::InputEvent;
use crate::engine::input::Rotation;
use crate::engine::{Frame, SOUND_RATE};
use crate::errors::EmulatorError;

/// Room for one full frame of a large screen, with a margin.
const MAX_MESSAGE_BYTES: usize = 64 * 1024 * 1024;
/// More waiting input than this slows the sender down.
const INPUT_QUEUE: usize = 64;

const PNG: i32 = 0;
const RGBA: i32 = 1;
/// The device's angles, among the physical values the emulator simulates.
const PHYSICAL_ROTATION: i32 = 1;

#[derive(Clone, PartialEq, Message)]
struct Empty {}

#[derive(Clone, PartialEq, Message)]
struct EmulatorStatus {
    #[prost(bool, tag = "3")]
    booted: bool,
    #[prost(message, optional, tag = "4")]
    vm: Option<VmConfiguration>,
}

#[derive(Clone, PartialEq, Message)]
struct VmConfiguration {
    /// 0 is unknown and 1 is none. Every other value names a hypervisor.
    #[prost(int32, tag = "1")]
    hypervisor: i32,
    #[prost(int64, tag = "3")]
    memory_bytes: i64,
}

/// What the emulator says about the Android it is running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Report {
    pub booted: bool,
    pub accelerated: bool,
    /// What the engine called the hypervisor. 0 is unknown.
    pub hypervisor: i32,
    /// The memory Android was really given, which can be more than requested.
    pub memory_mb: i64,
}

impl From<EmulatorStatus> for Report {
    fn from(status: EmulatorStatus) -> Self {
        let vm = status.vm.unwrap_or_default();
        Self {
            booted: status.booted,
            accelerated: vm.hypervisor > 1,
            hypervisor: vm.hypervisor,
            memory_mb: vm.memory_bytes / (1024 * 1024),
        }
    }
}

#[derive(Clone, PartialEq, Message)]
struct VmRunState {
    #[prost(enumeration = "RunState", tag = "1")]
    state: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, prost::Enumeration)]
#[repr(i32)]
pub enum RunState {
    Unknown = 0,
    Running = 1,
    Paused = 3,
}

#[derive(Clone, PartialEq, Message)]
struct ImageFormat {
    /// 0 is PNG and 1 is RGBA8888.
    #[prost(int32, tag = "1")]
    format: i32,
    #[prost(message, optional, tag = "2")]
    rotation: Option<ImageRotation>,
    #[prost(uint32, tag = "3")]
    width: u32,
    #[prost(uint32, tag = "4")]
    height: u32,
}

#[derive(Clone, PartialEq, Message)]
struct ImageRotation {
    #[prost(int32, tag = "1")]
    quarter_turns: i32,
}

#[derive(Clone, PartialEq, Message)]
struct ClipData {
    #[prost(string, tag = "1")]
    text: String,
}

#[derive(Clone, PartialEq, Message)]
struct PhysicalModel {
    #[prost(int32, tag = "1")]
    target: i32,
    #[prost(message, optional, tag = "3")]
    value: Option<PhysicalValue>,
}

#[derive(Clone, PartialEq, Message)]
struct PhysicalValue {
    #[prost(float, repeated, tag = "1")]
    data: Vec<f32>,
}

#[derive(Clone, PartialEq, Message)]
struct Image {
    #[prost(message, optional, tag = "1")]
    format: Option<ImageFormat>,
    #[prost(bytes = "vec", tag = "4")]
    image: Vec<u8>,
    #[prost(uint32, tag = "5")]
    seq: u32,
}

#[derive(Clone, PartialEq, Message)]
struct AudioFormat {
    #[prost(uint64, tag = "1")]
    rate: u64,
    /// 1 is stereo.
    #[prost(int32, tag = "2")]
    channels: i32,
    /// 1 is signed 16 bits, the low byte first.
    #[prost(int32, tag = "3")]
    format: i32,
}

#[derive(Clone, PartialEq, Message)]
struct AudioPacket {
    #[prost(bytes = "vec", tag = "3")]
    audio: Vec<u8>,
}

/// A connection to one running emulator on this computer.
#[derive(Clone)]
pub struct Control {
    channel: Channel,
    authorization: MetadataValue<Ascii>,
}

impl Control {
    /// `token` is the secret the emulator created for this run.
    pub fn new(port: u16, token: &str) -> Result<Self, EmulatorError> {
        let endpoint =
            Endpoint::from_shared(format!("http://127.0.0.1:{port}")).map_err(connection)?;
        Ok(Self {
            channel: endpoint.connect_lazy(),
            authorization: format!("Bearer {token}")
                .parse()
                .map_err(|_| EmulatorError::Engine("the emulator's token is malformed".into()))?,
        })
    }

    pub async fn report(&self) -> Result<Report, EmulatorError> {
        let status: EmulatorStatus = self.call("getStatus", Empty {}).await?;
        Ok(status.into())
    }

    pub async fn set_state(&self, state: RunState) -> Result<(), EmulatorError> {
        let request = VmRunState {
            state: state.into(),
        };
        let Empty {} = self.call("setVmState", request).await?;
        Ok(())
    }

    pub async fn frames(
        &self,
        width: u32,
        height: u32,
    ) -> Result<mpsc::Receiver<Frame>, EmulatorError> {
        let request = self.request(ImageFormat {
            format: RGBA,
            rotation: None,
            width,
            height,
        });
        let mut client = self.client().await?;
        let mut images = client
            .server_streaming(
                request,
                method("streamScreenshot"),
                ProstCodec::<ImageFormat, Image>::default(),
            )
            .await
            .map_err(rejected)?
            .into_inner();

        // One waiting frame at most. While the reader is busy, the emulator
        // is not read from, and it skips frames instead of queueing them.
        let (sender, receiver) = mpsc::channel(1);
        tokio::spawn(async move {
            loop {
                let image = tokio::select! {
                    image = images.message() => image,
                    () = sender.closed() => return,
                };
                match image {
                    Ok(Some(image)) => {
                        let Some(frame) = into_frame(image) else {
                            continue;
                        };
                        if sender.send(frame).await.is_err() {
                            return;
                        }
                    }
                    Ok(None) => return,
                    Err(error) => {
                        tracing::warn!(%error, "screen stream ended");
                        return;
                    }
                }
            }
        });
        Ok(receiver)
    }

    /// The stream says nothing while the engine is silent.
    pub async fn sound(&self) -> Result<mpsc::Receiver<Vec<u8>>, EmulatorError> {
        let request = self.request(AudioFormat {
            rate: SOUND_RATE.into(),
            channels: 1,
            format: 1,
        });
        let mut client = self.client().await?;
        // About a second. A packet has 20 to 30 milliseconds.
        let (sender, receiver) = mpsc::channel(50);
        tokio::spawn(async move {
            let read = async {
                let mut packets = client
                    .server_streaming(
                        request,
                        method("streamAudio"),
                        ProstCodec::<AudioFormat, AudioPacket>::default(),
                    )
                    .await?
                    .into_inner();
                while let Some(AudioPacket { audio }) = packets.message().await? {
                    if sender.send(audio).await.is_err() {
                        break;
                    }
                }
                Ok::<(), Status>(())
            };
            let end = tokio::select! {
                end = read => end,
                () = sender.closed() => return,
            };
            if let Err(error) = end {
                tracing::warn!(%error, "sound stream ended");
            }
        });
        Ok(receiver)
    }

    /// The whole screen in its own size, as a PNG file.
    pub async fn screenshot(&self) -> Result<Vec<u8>, EmulatorError> {
        let format = ImageFormat {
            format: PNG,
            ..Default::default()
        };
        let image: Image = self.call("getScreenshot", format).await?;
        Ok(image.image)
    }

    /// Turns the device as a hand would. Android decides what it does with it.
    pub async fn rotate(&self, rotation: Rotation) -> Result<(), EmulatorError> {
        let angle = match rotation {
            Rotation::Portrait => 0.0,
            Rotation::Landscape => 90.0,
            Rotation::ReversePortrait => 180.0,
            Rotation::ReverseLandscape => -90.0,
        };
        let model = PhysicalModel {
            target: PHYSICAL_ROTATION,
            value: Some(PhysicalValue {
                data: vec![0.0, 0.0, angle],
            }),
        };
        let Empty {} = self.call("setPhysicalModel", model).await?;
        Ok(())
    }

    pub async fn set_clipboard(&self, text: String) -> Result<(), EmulatorError> {
        let Empty {} = self.call("setClipboard", ClipData { text }).await?;
        Ok(())
    }

    /// Every text that is copied inside Android from now on.
    pub async fn clipboard(&self) -> Result<mpsc::Receiver<String>, EmulatorError> {
        let mut client = self.client().await?;
        let request = self.request(Empty {});
        let (sender, receiver) = mpsc::channel(1);
        tokio::spawn(async move {
            let read = async {
                // The emulator only answers the call with the first text, so
                // this method does not wait for it.
                let mut clips = client
                    .server_streaming(
                        request,
                        method("streamClipboard"),
                        ProstCodec::<Empty, ClipData>::default(),
                    )
                    .await?
                    .into_inner();
                while let Some(ClipData { text }) = clips.message().await? {
                    if sender.send(text).await.is_err() {
                        break;
                    }
                }
                Ok::<(), Status>(())
            };
            let end = tokio::select! {
                end = read => end,
                () = sender.closed() => return,
            };
            if let Err(error) = end {
                tracing::warn!(%error, "clipboard stream ended");
            }
        });
        Ok(receiver)
    }

    /// One stream for all input, which keeps it in order. It closes with the
    /// sender, or when the emulator ends.
    pub async fn input(&self) -> Result<mpsc::Sender<InputEvent>, EmulatorError> {
        let (sender, receiver) = mpsc::channel(INPUT_QUEUE);
        let mut client = self.client().await?;
        let request = self.request(ReceiverStream::new(receiver));
        tokio::spawn(async move {
            let end = client
                .client_streaming(
                    request,
                    method("streamInputEvent"),
                    ProstCodec::<InputEvent, Empty>::default(),
                )
                .await;
            if let Err(error) = end {
                tracing::warn!(%error, "input stream ended");
            }
        });
        Ok(sender)
    }

    async fn call<Q, A>(&self, name: &str, message: Q) -> Result<A, EmulatorError>
    where
        Q: Message + 'static,
        A: Message + Default + 'static,
    {
        self.client()
            .await?
            .unary(
                self.request(message),
                method(name),
                ProstCodec::<Q, A>::default(),
            )
            .await
            .map(tonic::Response::into_inner)
            .map_err(rejected)
    }

    async fn client(&self) -> Result<Grpc<Channel>, EmulatorError> {
        let mut client =
            Grpc::new(self.channel.clone()).max_decoding_message_size(MAX_MESSAGE_BYTES);
        client.ready().await.map_err(connection)?;
        Ok(client)
    }

    fn request<T>(&self, message: T) -> Request<T> {
        let mut request = Request::new(message);
        request
            .metadata_mut()
            .insert("authorization", self.authorization.clone());
        request
    }
}

/// The interface allows images without any pixels while the screen is off.
fn into_frame(image: Image) -> Option<Frame> {
    let format = image.format?;
    let expected = format.width as usize * format.height as usize * 4;
    (image.image.len() == expected).then_some(Frame {
        width: format.width,
        height: format.height,
        rotation: Rotation::from_quarter_turns(format.rotation.unwrap_or_default().quarter_turns),
        sequence: image.seq,
        pixels: image.image,
        skipped: 0,
    })
}

fn method(name: &str) -> PathAndQuery {
    format!("/android.emulation.control.EmulatorController/{name}")
        .parse()
        .expect("method names are fixed and valid")
}

fn connection(error: tonic::transport::Error) -> EmulatorError {
    EmulatorError::Engine(format!("no connection to the emulator: {error}"))
}

fn rejected(status: Status) -> EmulatorError {
    EmulatorError::Engine(format!("{}: {}", status.code(), status.message()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(width: u32, height: u32, bytes: usize) -> Image {
        Image {
            format: Some(ImageFormat {
                format: RGBA,
                rotation: Some(ImageRotation { quarter_turns: 1 }),
                width,
                height,
            }),
            image: vec![0; bytes],
            seq: 7,
        }
    }

    #[test]
    fn a_complete_image_becomes_a_frame() {
        let frame = into_frame(image(2, 3, 24)).unwrap();

        assert_eq!((frame.width, frame.height, frame.sequence), (2, 3, 7));
        assert_eq!(frame.pixels.len(), 24);
        assert_eq!(frame.rotation, Rotation::Landscape);
    }

    #[test]
    fn a_dark_screen_is_an_empty_frame() {
        assert!(into_frame(image(0, 0, 0)).unwrap().pixels.is_empty());
    }

    #[test]
    fn incomplete_images_are_skipped() {
        assert!(into_frame(image(2, 3, 23)).is_none());
        assert!(into_frame(Image::default()).is_none());
    }

    /// Bytes as another Protocol Buffers program writes them: field 1 and
    /// field 2, which are not declared here, `booted = true` in field 3, and
    /// HVF with 2 cores and 2560 MB in field 4.
    #[test]
    fn reads_the_status_and_ignores_unknown_fields() {
        let bytes = [
            0x0A, 0x02, b'3', b'6', 0x10, 0x05, 0x18, 0x01, 0x22, 0x0A, 0x08, 0x04, 0x10, 0x02,
            0x18, 0x80, 0x80, 0x80, 0x80, 0x0A,
        ];

        assert_eq!(
            Report::from(EmulatorStatus::decode(&bytes[..]).unwrap()),
            Report {
                booted: true,
                accelerated: true,
                hypervisor: 4,
                memory_mb: 2560,
            }
        );
    }

    #[test]
    fn a_status_without_a_hypervisor_is_not_accelerated() {
        for hypervisor in [0, 1] {
            let status = EmulatorStatus {
                booted: true,
                vm: Some(VmConfiguration {
                    hypervisor,
                    memory_bytes: 0,
                }),
            };
            assert!(!Report::from(status).accelerated);
        }
        assert!(!Report::from(EmulatorStatus::default()).accelerated);
    }
}
