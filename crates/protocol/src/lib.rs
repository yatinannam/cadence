//! Cadence wire format, shared by the host and the docs.
//!
//! The source of truth for `docs/protocol.md`. Test vectors in `vectors/`
//! are also read by the TypeScript receiver's tests, so both decoders agree.

mod frame;

pub use frame::{
    CHANNELS, Codec, DEFAULT_BUFFER_MS, FRAME_DURATION_US, FRAME_SAMPLES, Frame, FrameError,
    FrameHeader, HEADER_LEN, MAGIC, MAX_TIMESTAMP_US, SAMPLE_RATE, VERSION, decode_frame,
    encode_frame,
};
