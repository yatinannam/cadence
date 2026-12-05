//! System-audio capture for the Cadence host (docs/host-audio.md).
//!
//! v0.1 supports WASAPI loopback on Windows only, at a 48 kHz mix format (D-0021).
//! The callback receives 48 kHz interleaved stereo i16 and the capture lag: how long
//! ago (µs) the first sample was captured, so the caller can stamp it on its own clock.

use std::fmt;

mod convert;
#[cfg(windows)]
mod windows;

pub use convert::{stereo_from_f32, stereo_from_i16};

/// Why capture could not start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaptureError {
    NoOutputDevice,
    UnsupportedSampleRate(u32),
    UnsupportedFormat(String),
    Unsupported(&'static str),
    Backend(String),
}

impl fmt::Display for CaptureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CaptureError::NoOutputDevice => write!(f, "no audio output device found"),
            CaptureError::UnsupportedSampleRate(rate) => write!(
                f,
                "output device runs at {rate} Hz; Cadence v0.1 needs 48000 Hz. Set it in \
                 Settings > System > Sound > (your output device) > Format, then restart."
            ),
            CaptureError::UnsupportedFormat(what) => write!(f, "unsupported output format: {what}"),
            CaptureError::Unsupported(why) => write!(f, "{why}"),
            CaptureError::Backend(why) => write!(f, "audio backend error: {why}"),
        }
    }
}

impl std::error::Error for CaptureError {}

/// Accept only what v0.1 handles: 48 kHz, at least one channel.
pub fn check_format(sample_rate: u32, channels: u16) -> Result<(), CaptureError> {
    if sample_rate != 48_000 {
        return Err(CaptureError::UnsupportedSampleRate(sample_rate));
    }
    if channels == 0 {
        return Err(CaptureError::UnsupportedFormat("0 channels".into()));
    }
    Ok(())
}

/// What is being captured.
#[derive(Clone, Debug)]
pub struct LoopbackInfo {
    pub device_name: String,
    pub sample_rate: u32,
    pub channels: u16,
}

/// A running capture. Keep it alive on the thread that created it; drop it to stop.
pub struct LoopbackStream {
    #[cfg(windows)]
    _stream: cpal::Stream,
}

/// Start loopback capture of the default output device. `on_audio` runs on the audio
/// thread with 48 kHz interleaved stereo i16 and the capture lag in µs.
pub fn start_loopback<F>(on_audio: F) -> Result<(LoopbackStream, LoopbackInfo), CaptureError>
where
    F: FnMut(&[i16], u64) + Send + 'static,
{
    #[cfg(windows)]
    {
        let (stream, info) = windows::start(on_audio)?;
        Ok((LoopbackStream { _stream: stream }, info))
    }
    #[cfg(not(windows))]
    {
        let _ = on_audio;
        Err(CaptureError::Unsupported(
            "loopback capture is Windows-only in v0.1",
        ))
    }
}
