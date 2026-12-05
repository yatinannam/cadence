//! Frame encode/decode against the shared vectors in `vectors/frames.json`.

use cadence_protocol::{Codec, FrameError, FrameHeader, decode_frame, encode_frame};
use serde::Deserialize;

#[derive(Deserialize)]
struct Vectors {
    valid: Vec<ValidVector>,
    invalid: Vec<InvalidVector>,
}

#[derive(Deserialize)]
struct ValidVector {
    name: String,
    hex: String,
    decode_only: bool,
    header: HeaderFields,
    payload_hex: String,
}

#[derive(Deserialize)]
struct HeaderFields {
    codec: u8,
    channels: u8,
    sample_rate: u32,
    seq: u32,
    play_at_us: u64,
    frame_samples: u16,
}

#[derive(Deserialize)]
struct InvalidVector {
    name: String,
    hex: String,
    error: String,
}

fn vectors() -> Vectors {
    serde_json::from_str(include_str!("../vectors/frames.json")).expect("frames.json parses")
}

fn unhex(s: &str) -> Vec<u8> {
    assert!(s.len() % 2 == 0, "odd hex length");
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex digit"))
        .collect()
}

fn header_of(f: &HeaderFields) -> FrameHeader {
    FrameHeader {
        codec: match f.codec {
            0 => Codec::Pcm16,
            1 => Codec::Opus,
            other => panic!("vector uses unknown codec {other}"),
        },
        channels: f.channels,
        sample_rate: f.sample_rate,
        seq: f.seq,
        play_at_us: f.play_at_us,
        frame_samples: f.frame_samples,
    }
}

#[test]
fn valid_vectors_decode() {
    for v in vectors().valid {
        let bytes = unhex(&v.hex);
        let frame = decode_frame(&bytes).unwrap_or_else(|e| panic!("{}: {e}", v.name));
        assert_eq!(frame.header, header_of(&v.header), "{}", v.name);
        assert_eq!(
            frame.payload,
            unhex(&v.payload_hex).as_slice(),
            "{}",
            v.name
        );
    }
}

#[test]
fn valid_vectors_encode_byte_exact() {
    for v in vectors().valid.into_iter().filter(|v| !v.decode_only) {
        let encoded = encode_frame(&header_of(&v.header), &unhex(&v.payload_hex))
            .unwrap_or_else(|e| panic!("{}: {e}", v.name));
        assert_eq!(encoded, unhex(&v.hex), "{}", v.name);
    }
}

#[test]
fn invalid_vectors_rejected() {
    for v in vectors().invalid {
        let bytes = unhex(&v.hex);
        let err = match decode_frame(&bytes) {
            Ok(_) => panic!("{}: decoded but should fail with {}", v.name, v.error),
            Err(e) => e,
        };
        assert_eq!(err.kind(), v.error, "{}", v.name);
    }
}

#[test]
fn encode_rejects_oversized_payload() {
    let header = FrameHeader {
        codec: Codec::Opus,
        ..FrameHeader::pcm16(0, 0)
    };
    let err = encode_frame(&header, &vec![0u8; 65_536]).unwrap_err();
    assert_eq!(err, FrameError::PayloadTooLarge { len: 65_536 });
}

#[test]
fn encode_rejects_wrong_pcm_size() {
    let err = encode_frame(&FrameHeader::pcm16(0, 0), &[0u8; 10]).unwrap_err();
    assert_eq!(
        err,
        FrameError::PcmSizeMismatch {
            expected: 3840,
            actual: 10
        }
    );
}

#[test]
fn encode_rejects_unsafe_timestamp() {
    let err = encode_frame(&FrameHeader::pcm16(0, 1 << 53), &[0u8; 3840]).unwrap_err();
    assert_eq!(err, FrameError::TimestampOutOfRange(9_007_199_254_740_992));
}

#[test]
fn pcm16_round_trip() {
    let header = FrameHeader::pcm16(42, 250_000);
    let payload: Vec<u8> = (0..3840u32).map(|i| (i % 251) as u8).collect();
    let bytes = encode_frame(&header, &payload).expect("encodes");
    assert_eq!(bytes.len(), 3868);
    let frame = decode_frame(&bytes).expect("decodes");
    assert_eq!(frame.header, header);
    assert_eq!(frame.payload, payload.as_slice());
}
