//! A film through Apple's AVFoundation, which uses the video chip.
//!
//! The framework is loaded with the first recording, so ThabiPhone's start does
//! not pay for it. Its classes are called by their names for that reason.

use std::ffi::{c_int, c_void};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use objc2::encode::{Encode, Encoding, RefEncode};
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2_foundation::{NSNumber, NSString, ns_string};

use crate::engine::{Frame, SOUND_RATE};
use crate::errors::EmulatorError;

const FRAMEWORK: &std::ffi::CStr =
    c"/System/Library/Frameworks/AVFoundation.framework/AVFoundation";
/// What is on the disk by then can be watched, whatever happens afterwards.
const PIECE_SECONDS: i64 = 10;
/// Bits for a pixel of a picture. Text stays sharp with it.
const DETAIL: f64 = 0.1;
/// 16 bits for the left and for the right side.
const SAMPLE_BYTES: usize = 4;
/// Sound that comes later than this has had a pause before it.
const LATE: u64 = SOUND_RATE as u64 / 5;
/// Sound that has not come after this time does not come any more.
const GONE: u64 = SOUND_RATE as u64 / 2;
/// How long a picture may stand still before the film gets it again.
const STILL: Duration = Duration::from_millis(500);
const BGRA: u32 = u32::from_be_bytes(*b"BGRA");
const VIDEO: &str = "vide";
const SOUND: &str = "soun";

#[repr(C)]
struct PixelBuffer(c_void);
#[repr(C)]
struct SampleBuffer(c_void);

// SAFETY: these are the names that Apple's headers give to the types behind
// CVPixelBufferRef and CMSampleBufferRef.
unsafe impl RefEncode for PixelBuffer {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("__CVBuffer", &[]));
}
unsafe impl RefEncode for SampleBuffer {
    const ENCODING_REF: Encoding =
        Encoding::Pointer(&Encoding::Struct("opaqueCMSampleBuffer", &[]));
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Time {
    value: i64,
    scale: i32,
    flags: u32,
    epoch: i64,
}

// SAFETY: the same fields as CMTime.
unsafe impl Encode for Time {
    const ENCODING: Encoding = Encoding::Struct(
        "?",
        &[i64::ENCODING, i32::ENCODING, u32::ENCODING, i64::ENCODING],
    );
}

impl Time {
    const fn new(value: i64, scale: i32) -> Self {
        Self {
            value,
            scale,
            flags: 1, // valid
            epoch: 0,
        }
    }

    fn after(time: Duration) -> Self {
        Self::new(time.as_micros() as i64, 1_000_000)
    }
}

/// AudioStreamBasicDescription
#[repr(C)]
struct SoundFormat {
    rate: f64,
    format: u32,
    flags: u32,
    packet_bytes: u32,
    packet_frames: u32,
    frame_bytes: u32,
    channels: u32,
    channel_bits: u32,
    reserved: u32,
}

#[link(name = "CoreVideo", kind = "framework")]
unsafe extern "C" {
    fn CVPixelBufferCreate(
        allocator: *const c_void,
        width: usize,
        height: usize,
        format: u32,
        attributes: *const c_void,
        buffer: *mut *mut PixelBuffer,
    ) -> i32;
    fn CVPixelBufferLockBaseAddress(buffer: *mut PixelBuffer, flags: u64) -> i32;
    fn CVPixelBufferUnlockBaseAddress(buffer: *mut PixelBuffer, flags: u64) -> i32;
    fn CVPixelBufferGetBaseAddress(buffer: *mut PixelBuffer) -> *mut u8;
    fn CVPixelBufferGetBytesPerRow(buffer: *mut PixelBuffer) -> usize;
}

#[link(name = "CoreMedia", kind = "framework")]
unsafe extern "C" {
    fn CMAudioFormatDescriptionCreate(
        allocator: *const c_void,
        format: *const SoundFormat,
        layout_size: usize,
        layout: *const c_void,
        cookie_size: usize,
        cookie: *const c_void,
        extensions: *const c_void,
        description: *mut *mut c_void,
    ) -> i32;
    fn CMBlockBufferCreateWithMemoryBlock(
        allocator: *const c_void,
        memory: *mut c_void,
        length: usize,
        memory_allocator: *const c_void,
        source: *const c_void,
        offset: usize,
        data_length: usize,
        flags: u32,
        block: *mut *mut c_void,
    ) -> i32;
    fn CMBlockBufferReplaceDataBytes(
        source: *const c_void,
        block: *mut c_void,
        offset: usize,
        length: usize,
    ) -> i32;
    fn CMAudioSampleBufferCreateReadyWithPacketDescriptions(
        allocator: *const c_void,
        block: *mut c_void,
        description: *mut c_void,
        samples: isize,
        time: Time,
        packets: *const c_void,
        buffer: *mut *mut SampleBuffer,
    ) -> i32;
}

unsafe extern "C" {
    fn CFRelease(object: *mut c_void);
}

/// Something of Apple's C libraries, let go at the end.
struct Owned<T>(*mut T);

impl<T> Owned<T> {
    /// Calls a function that creates one and tells whether it could.
    fn made(make: impl FnOnce(*mut *mut T) -> i32) -> Result<Self, EmulatorError> {
        let mut made = null_mut();
        match make(&raw mut made) {
            0 if !made.is_null() => Ok(Self(made)),
            code => Err(failed(&format!("macOS answered {code}"))),
        }
    }
}

impl<T> Drop for Owned<T> {
    fn drop(&mut self) {
        // SAFETY: the only one that is responsible for it.
        unsafe { CFRelease(self.0.cast()) }
    }
}

pub struct Recorder {
    writer: Retained<AnyObject>,
    pictures: Retained<AnyObject>,
    /// Puts pictures into `pictures`.
    adaptor: Retained<AnyObject>,
    sounds: Retained<AnyObject>,
    sound_format: Owned<c_void>,
    begin: Instant,
    /// The last picture with its time.
    last: Option<(Owned<PixelBuffer>, Duration)>,
    /// How many samples the film has so far.
    samples: u64,
}

// SAFETY: these objects may be used from any thread, one at a time. `&mut self`
// makes sure of that.
unsafe impl Send for Recorder {}

impl Recorder {
    pub fn begin(path: &Path, size: (u32, u32), rate: u8) -> Result<Self, EmulatorError> {
        // SAFETY: a framework of macOS, whose loading has no other effect.
        if unsafe { libc::dlopen(FRAMEWORK.as_ptr(), libc::RTLD_LAZY as c_int) }.is_null() {
            return Err(failed("macOS has no AVFoundation"));
        }
        // The film's format wants even sizes.
        let size = (size.0 & !1, size.1 & !1);
        let path = NSString::from_str(&path.display().to_string());
        let bits = f64::from(size.0) * f64::from(size.1) * f64::from(rate) * DETAIL;
        // SAFETY: the messages, their arguments and results are those of
        // Apple's headers. A setting that AVFoundation does not accept would be
        // an exception, and all of them are fixed here.
        unsafe {
            let address: Retained<AnyObject> = msg_send![class(c"NSURL")?, fileURLWithPath: &*path];
            let mut error: *mut AnyObject = null_mut();
            let writer: Option<Retained<AnyObject>> = msg_send![
                class(c"AVAssetWriter")?,
                assetWriterWithURL: &*address,
                fileType: ns_string!("public.mpeg-4"),
                error: &mut error
            ];
            let writer = writer.ok_or_else(|| failed(&reason(error)))?;
            let _: () = msg_send![&writer, setMovieFragmentInterval: Time::new(PIECE_SECONDS, 1)];

            let detail = dictionary(&[
                ("AverageBitRate", &NSNumber::new_f64(bits.round())),
                ("ExpectedFrameRate", &NSNumber::new_u8(rate)),
            ])?;
            let pictures = input(
                &writer,
                VIDEO,
                &*dictionary(&[
                    ("AVVideoCodecKey", ns_string!("avc1")),
                    ("AVVideoWidthKey", &NSNumber::new_u32(size.0)),
                    ("AVVideoHeightKey", &NSNumber::new_u32(size.1)),
                    // A phone that turns keeps its shape inside the film.
                    (
                        "AVVideoScalingModeKey",
                        ns_string!("AVVideoScalingModeResizeAspect"),
                    ),
                    ("AVVideoCompressionPropertiesKey", &detail),
                ])?,
            )?;
            let adaptor: Retained<AnyObject> = msg_send![
                class(c"AVAssetWriterInputPixelBufferAdaptor")?,
                assetWriterInputPixelBufferAdaptorWithAssetWriterInput: &*pictures,
                sourcePixelBufferAttributes: null::<AnyObject>()
            ];
            let sounds = input(
                &writer,
                SOUND,
                &*dictionary(&[
                    (
                        "AVFormatIDKey",
                        &NSNumber::new_u32(u32::from_be_bytes(*b"aac ")),
                    ),
                    ("AVSampleRateKey", &NSNumber::new_u32(SOUND_RATE)),
                    ("AVNumberOfChannelsKey", &NSNumber::new_u32(2)),
                    ("AVEncoderBitRateKey", &NSNumber::new_u32(128_000)),
                ])?,
            )?;
            let begun: bool = msg_send![&writer, startWriting];
            if !begun {
                return Err(problem(&writer));
            }
            let _: () = msg_send![&writer, startSessionAtSourceTime: Time::new(0, 1)];
            Ok(Self {
                writer,
                pictures,
                adaptor,
                sounds,
                sound_format: sound_format()?,
                begin: Instant::now(),
                last: None,
                samples: 0,
            })
        }
    }

    /// The film shows it until the next one comes.
    pub fn picture(&mut self, frame: &Frame) -> Result<(), EmulatorError> {
        let time = self.begin.elapsed();
        let buffer = pixels(frame)?;
        self.put(&buffer, time)?;
        self.last = Some((buffer, time));
        Ok(())
    }

    fn put(&self, buffer: &Owned<PixelBuffer>, time: Duration) -> Result<(), EmulatorError> {
        // A computer that is too busy loses a picture and not the film.
        if !self.is_ready(&self.pictures)? {
            return Ok(());
        }
        // SAFETY: the buffer is complete, and the input is ready.
        let taken: bool = unsafe {
            msg_send![&self.adaptor, appendPixelBuffer: buffer.0, withPresentationTime: Time::after(time)]
        };
        if taken {
            Ok(())
        } else {
            Err(problem(&self.writer))
        }
    }

    /// The film's two parts must grow together, because AVFoundation keeps
    /// everything until it has both. Call it a few times in a second.
    pub fn keep_up(&mut self) -> Result<(), EmulatorError> {
        let now = self.begin.elapsed();
        if let Some((buffer, time)) = self.last.take() {
            let is_still = now > time + STILL;
            if is_still {
                self.put(&buffer, now)?;
            }
            self.last = Some((buffer, if is_still { now } else { time }));
        }
        let heard = samples_in(now).saturating_sub(GONE);
        if heard > self.samples {
            self.silence(heard)?;
        }
        Ok(())
    }

    /// Whole samples, as they come from the engine.
    pub fn sound(&mut self, packet: &[u8]) -> Result<(), EmulatorError> {
        let samples = (packet.len() / SAMPLE_BYTES) as u64;
        // The packet ends now.
        let now = samples_in(self.begin.elapsed()).saturating_sub(samples);
        if now > self.samples + LATE {
            self.silence(now)?;
        }
        self.put_sound(&packet[..samples as usize * SAMPLE_BYTES])
    }

    fn silence(&mut self, until: u64) -> Result<(), EmulatorError> {
        let nothing = [0; 4096 * SAMPLE_BYTES];
        while self.samples < until && self.is_ready(&self.sounds)? {
            let samples = (until - self.samples).min(4096) as usize;
            self.put_sound(&nothing[..samples * SAMPLE_BYTES])?;
        }
        Ok(())
    }

    fn put_sound(&mut self, bytes: &[u8]) -> Result<(), EmulatorError> {
        // What is left out now becomes silence later.
        if bytes.is_empty() || !self.is_ready(&self.sounds)? {
            return Ok(());
        }
        let samples = bytes.len() / SAMPLE_BYTES;
        let time = Time::new(self.samples as i64, SOUND_RATE as i32);
        // SAFETY: the block gets memory of its own (flag 1) as large as
        // `bytes`, which are copied into it.
        let taken: bool = unsafe {
            let block = Owned::made(|block| {
                CMBlockBufferCreateWithMemoryBlock(
                    null(),
                    null_mut(),
                    bytes.len(),
                    null(),
                    null(),
                    0,
                    bytes.len(),
                    1,
                    block,
                )
            })?;
            let copied =
                CMBlockBufferReplaceDataBytes(bytes.as_ptr().cast(), block.0, 0, bytes.len());
            if copied != 0 {
                return Err(failed("no memory for the sound"));
            }
            let buffer = Owned::made(|buffer| {
                CMAudioSampleBufferCreateReadyWithPacketDescriptions(
                    null(),
                    block.0,
                    self.sound_format.0,
                    samples as isize,
                    time,
                    null(),
                    buffer,
                )
            })?;
            msg_send![&self.sounds, appendSampleBuffer: buffer.0]
        };
        if !taken {
            return Err(problem(&self.writer));
        }
        self.samples += samples as u64;
        Ok(())
    }

    /// Completes the film and tells how long it is.
    pub fn end(mut self) -> Result<Duration, EmulatorError> {
        let end = self.begin.elapsed();
        // The screen may have stood still for a long time.
        if let Some((buffer, time)) = self.last.take()
            && end > time + Duration::from_millis(5)
        {
            self.put(&buffer, end)?;
        }
        self.silence(samples_in(end))?;
        // SAFETY: both inputs belong to this writer and get nothing afterwards.
        let complete: bool = unsafe {
            let _: () = msg_send![&self.pictures, markAsFinished];
            let _: () = msg_send![&self.sounds, markAsFinished];
            let _: () = msg_send![&self.writer, endSessionAtSourceTime: Time::after(end)];
            msg_send![&self.writer, finishWriting]
        };
        if complete {
            Ok(end)
        } else {
            Err(problem(&self.writer))
        }
    }

    fn is_ready(&self, input: &AnyObject) -> Result<bool, EmulatorError> {
        // SAFETY: AVAssetWriterStatusWriting is 1.
        let status: isize = unsafe { msg_send![&self.writer, status] };
        if status != 1 {
            return Err(problem(&self.writer));
        }
        Ok(unsafe { msg_send![input, isReadyForMoreMediaData] })
    }
}

fn samples_in(time: Duration) -> u64 {
    (time.as_secs_f64() * f64::from(SOUND_RATE)) as u64
}

fn pixels(frame: &Frame) -> Result<Owned<PixelBuffer>, EmulatorError> {
    let (width, height) = (frame.width as usize & !1, frame.height as usize & !1);
    let row = frame.width as usize * 4;
    // SAFETY: the buffer is locked while its rows are written, and each row has
    // at least `width` pixels.
    unsafe {
        let buffer =
            Owned::made(|buffer| CVPixelBufferCreate(null(), width, height, BGRA, null(), buffer))?;
        if CVPixelBufferLockBaseAddress(buffer.0, 0) != 0 {
            return Err(failed("the picture's memory is locked"));
        }
        let step = CVPixelBufferGetBytesPerRow(buffer.0);
        let start = CVPixelBufferGetBaseAddress(buffer.0);
        let target = std::slice::from_raw_parts_mut(start, step * height);
        for (from, to) in frame
            .picture()
            .chunks_exact(row)
            .zip(target.chunks_exact_mut(step))
        {
            let (from, _) = from.as_chunks::<4>();
            let (to, _) = to.as_chunks_mut::<4>();
            for (&[red, green, blue, _], to) in from.iter().zip(&mut to[..width]) {
                *to = [blue, green, red, 255];
            }
        }
        CVPixelBufferUnlockBaseAddress(buffer.0, 0);
        Ok(buffer)
    }
}

fn sound_format() -> Result<Owned<c_void>, EmulatorError> {
    let format = SoundFormat {
        rate: SOUND_RATE.into(),
        format: u32::from_be_bytes(*b"lpcm"),
        flags: 4 | 8, // signed whole numbers, without gaps
        packet_bytes: SAMPLE_BYTES as u32,
        packet_frames: 1,
        frame_bytes: SAMPLE_BYTES as u32,
        channels: 2,
        channel_bits: 16,
        reserved: 0,
    };
    // SAFETY: `format` outlives the call, and everything else is optional.
    Owned::made(|made| unsafe {
        CMAudioFormatDescriptionCreate(
            null(),
            &raw const format,
            0,
            null(),
            0,
            null(),
            null(),
            made,
        )
    })
}

/// Adds an input that takes what happens now.
///
/// # Safety
/// The settings must be right for the kind.
unsafe fn input(
    writer: &AnyObject,
    kind: &str,
    settings: &AnyObject,
) -> Result<Retained<AnyObject>, EmulatorError> {
    let kind = NSString::from_str(kind);
    unsafe {
        let input: Retained<AnyObject> = msg_send![
            class(c"AVAssetWriterInput")?,
            assetWriterInputWithMediaType: &*kind,
            outputSettings: settings
        ];
        let _: () = msg_send![&input, setExpectsMediaDataInRealTime: true];
        let fits: bool = msg_send![writer, canAddInput: &*input];
        if !fits {
            return Err(failed("this Mac cannot write such a film"));
        }
        let _: () = msg_send![writer, addInput: &*input];
        Ok(input)
    }
}

fn dictionary(entries: &[(&str, &AnyObject)]) -> Result<Retained<AnyObject>, EmulatorError> {
    // SAFETY: names are text, and the dictionary keeps both.
    unsafe {
        let all: Retained<AnyObject> = msg_send![class(c"NSMutableDictionary")?, dictionary];
        for (name, value) in entries {
            let name = NSString::from_str(name);
            let _: () = msg_send![&all, setObject: *value, forKey: &*name];
        }
        Ok(all)
    }
}

fn class(name: &std::ffi::CStr) -> Result<&'static AnyClass, EmulatorError> {
    AnyClass::get(name).ok_or_else(|| failed("macOS lacks a part for films"))
}

fn problem(writer: &AnyObject) -> EmulatorError {
    // SAFETY: the error is one of Apple's, or nothing.
    failed(&unsafe { reason(msg_send![writer, error]) })
}

/// # Safety
/// `error` must be an `NSError` or null.
unsafe fn reason(error: *mut AnyObject) -> String {
    let text: Option<Retained<NSString>> = match unsafe { error.as_ref() } {
        Some(error) => unsafe {
            let all: Retained<NSString> = msg_send![error, description];
            tracing::warn!(error = %all, "AVFoundation has a problem");
            #[cfg(test)]
            println!("{all}");
            msg_send![error, localizedDescription]
        },
        None => None,
    };
    text.map_or_else(|| "macOS gives no reason".into(), |text| text.to_string())
}

fn failed(reason: &str) -> EmulatorError {
    EmulatorError::Recording(reason.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::input::Rotation;

    fn frame(width: u32, height: u32, sequence: u32) -> Frame {
        Frame {
            width,
            height,
            rotation: Rotation::Portrait,
            sequence,
            pixels: [sequence as u8 * 20, 90, 200, 255].repeat((width * height) as usize),
            skipped: 0,
        }
    }

    #[test]
    fn a_film_has_the_pictures_and_the_sound() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("film.mp4");
        let mut recorder = Recorder::begin(&path, (321, 241), 30).unwrap();
        for sequence in 0..10 {
            // A turned phone in between.
            let size = if sequence == 5 {
                (240, 320)
            } else {
                (321, 241)
            };
            recorder.picture(&frame(size.0, size.1, sequence)).unwrap();
            recorder.sound(&[7; 5880]).unwrap();
            std::thread::sleep(Duration::from_millis(33));
        }
        // Nothing moves and nothing is heard.
        for _ in 0..8 {
            std::thread::sleep(Duration::from_millis(250));
            recorder.keep_up().unwrap();
        }
        let length = recorder.end().unwrap();
        assert!(length > Duration::from_millis(2300));

        let film = std::fs::read(&path).unwrap();
        let has = |name: &[u8]| film.windows(name.len()).any(|part| part == name);
        assert_eq!(&film[4..8], b"ftyp");
        assert!(has(b"avc1") && has(b"mp4a") && has(b"moov"));
    }

    #[test]
    fn a_place_that_cannot_be_written_is_a_problem_to_tell() {
        let result = Recorder::begin(Path::new("/no such folder/film.mp4"), (320, 240), 30);
        assert!(matches!(result, Err(EmulatorError::Recording(_))));
    }
}
