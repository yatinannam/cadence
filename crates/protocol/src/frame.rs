//! Binary audio frames (`docs/protocol.md`, "Audio frame").

use std::fmt;

/// Frame magic, `b"CDNC"`.
pub const MAGIC: [u8; 4] = *b"CDNC";
/// Current wire format version.
pub const VERSION: u8 = 1;
/// Header length in bytes. The payload starts here.
pub const HEADER_LEN: usize = 28;
/// Sample rate of every v1 stream.
pub const SAMPLE_RATE: u32 = 48_000;
/// Channel count of every v1 stream (interleaved L, R).
pub const CHANNELS: u8 = 2;
/// Samples per channel in one frame: 20 ms at 48 kHz.
pub const FRAME_SAMPLES: u16 = 960;
/// Duration of one frame in microseconds.
pub const FRAME_DURATION_US: u64 = 20_000;
/// Default host buffer between capture and playback.
pub const DEFAULT_BUFFER_MS: u32 = 250;
/// Largest `play_at_us` allowed: 2^53 - 1, so it is exact as a JavaScript number.
pub const MAX_TIMESTAMP_US: u64 = (1 << 53) - 1;

/// Payload codec.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Codec {
    /// Interleaved signed 16-bit little-endian PCM.
    Pcm16 = 0,
    /// Opus packet (v0.2).
    Opus = 1,
}

/// Every header field except the constants (magic, version, reserved) and `payload_len`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameHeader {
    pub codec: Codec,
    pub channels: u8,
    pub sample_rate: u32,
    pub seq: u32,
    /// When the first sample must be heard, on the host's monotonic clock, in microseconds.
    pub play_at_us: u64,
    /// Samples per channel.
    pub frame_samples: u16,
}

impl FrameHeader {
    /// A standard v1 PCM frame header: 2 channels, 48 kHz, 960 samples per channel.
    pub fn pcm16(seq: u32, play_at_us: u64) -> FrameHeader {
        FrameHeader {
            codec: Codec::Pcm16,
            channels: CHANNELS,
            sample_rate: SAMPLE_RATE,
            seq,
            play_at_us,
            frame_samples: FRAME_SAMPLES,
        }
    }

    fn pcm_payload_len(&self) -> usize {
        self.frame_samples as usize * self.channels as usize * 2
    }
}

/// A decoded frame. The payload borrows from the input bytes.
#[derive(Debug, PartialEq, Eq)]
pub struct Frame<'a> {
    pub header: FrameHeader,
    pub payload: &'a [u8],
}

/// Why a frame could not be encoded or decoded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrameError {
    TooShort { len: usize },
    BadMagic,
    UnsupportedVersion(u8),
    UnsupportedCodec(u8),
    LengthMismatch { declared: usize, actual: usize },
    PcmSizeMismatch { expected: usize, actual: usize },
    PayloadTooLarge { len: usize },
    TimestampOutOfRange(u64),
}

impl FrameError {
    /// Stable machine-readable name, shared with the TypeScript decoder and the test vectors.
    pub fn kind(&self) -> &'static str {
        match self {
            FrameError::TooShort { .. } => "too_short",
            FrameError::BadMagic => "bad_magic",
            FrameError::UnsupportedVersion(_) => "unsupported_version",
            FrameError::UnsupportedCodec(_) => "unsupported_codec",
            FrameError::LengthMismatch { .. } => "length_mismatch",
            FrameError::PcmSizeMismatch { .. } => "pcm_size_mismatch",
            FrameError::PayloadTooLarge { .. } => "payload_too_large",
            FrameError::TimestampOutOfRange(_) => "timestamp_out_of_range",
        }
    }
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FrameError::TooShort { len } => {
                write!(
                    f,
                    "frame is {len} bytes, shorter than the {HEADER_LEN}-byte header"
                )
            }
            FrameError::BadMagic => write!(f, "frame does not start with CDNC"),
            FrameError::UnsupportedVersion(v) => write!(f, "unsupported frame version {v}"),
            FrameError::UnsupportedCodec(c) => write!(f, "unsupported codec {c}"),
            FrameError::LengthMismatch { declared, actual } => write!(
                f,
                "payload_len says {declared} bytes but {actual} bytes follow the header"
            ),
            FrameError::PcmSizeMismatch { expected, actual } => {
                write!(f, "PCM payload should be {expected} bytes, got {actual}")
            }
            FrameError::PayloadTooLarge { len } => {
                write!(f, "payload of {len} bytes does not fit in a u16 length")
            }
            FrameError::TimestampOutOfRange(t) => {
                write!(f, "play_at_us {t} is above 2^53 - 1")
            }
        }
    }
}

impl std::error::Error for FrameError {}

/// Encode a frame. Writes 0 to the reserved byte.
pub fn encode_frame(header: &FrameHeader, payload: &[u8]) -> Result<Vec<u8>, FrameError> {
    let payload_len = u16::try_from(payload.len())
        .map_err(|_| FrameError::PayloadTooLarge { len: payload.len() })?;
    if header.play_at_us > MAX_TIMESTAMP_US {
        return Err(FrameError::TimestampOutOfRange(header.play_at_us));
    }
    if header.codec == Codec::Pcm16 && payload.len() != header.pcm_payload_len() {
        return Err(FrameError::PcmSizeMismatch {
            expected: header.pcm_payload_len(),
            actual: payload.len(),
        });
    }

    let mut out = Vec::with_capacity(HEADER_LEN + payload.len());
    out.extend_from_slice(&MAGIC);
    out.push(VERSION);
    out.push(header.codec as u8);
    out.push(header.channels);
    out.push(0); // reserved
    out.extend_from_slice(&header.sample_rate.to_le_bytes());
    out.extend_from_slice(&header.seq.to_le_bytes());
    out.extend_from_slice(&header.play_at_us.to_le_bytes());
    out.extend_from_slice(&header.frame_samples.to_le_bytes());
    out.extend_from_slice(&payload_len.to_le_bytes());
    out.extend_from_slice(payload);
    Ok(out)
}

/// Decode and validate a frame, in the order listed in `docs/protocol.md`
/// ("Validation (receiver)"). The reserved byte is ignored.
pub fn decode_frame(bytes: &[u8]) -> Result<Frame<'_>, FrameError> {
    let Some((head, payload)) = bytes.split_first_chunk::<HEADER_LEN>() else {
        return Err(FrameError::TooShort { len: bytes.len() });
    };
    if head[0..4] != MAGIC {
        return Err(FrameError::BadMagic);
    }
    if head[4] != VERSION {
        return Err(FrameError::UnsupportedVersion(head[4]));
    }
    let codec = match head[5] {
        0 => Codec::Pcm16,
        1 => Codec::Opus,
        other => return Err(FrameError::UnsupportedCodec(other)),
    };
    let u16_at = |i: usize| u16::from_le_bytes([head[i], head[i + 1]]);
    let u32_at = |i: usize| u32::from_le_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]);
    let mut play_at = [0u8; 8];
    play_at.copy_from_slice(&head[16..24]);

    let declared = u16_at(26) as usize;
    if declared != payload.len() {
        return Err(FrameError::LengthMismatch {
            declared,
            actual: payload.len(),
        });
    }
    let header = FrameHeader {
        codec,
        channels: head[6],
        sample_rate: u32_at(8),
        seq: u32_at(12),
        play_at_us: u64::from_le_bytes(play_at),
        frame_samples: u16_at(24),
    };
    if header.play_at_us > MAX_TIMESTAMP_US {
        return Err(FrameError::TimestampOutOfRange(header.play_at_us));
    }
    if codec == Codec::Pcm16 && payload.len() != header.pcm_payload_len() {
        return Err(FrameError::PcmSizeMismatch {
            expected: header.pcm_payload_len(),
            actual: payload.len(),
        });
    }
    Ok(Frame { header, payload })
}
