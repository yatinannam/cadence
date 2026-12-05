//! JSON control messages on WebSocket text frames (`docs/protocol.md`, "Control messages").

use std::fmt;

use serde::{Deserialize, Serialize};

/// Largest text frame the host accepts from a receiver, in bytes.
pub const MAX_CONTROL_MESSAGE_BYTES: usize = 4096;
/// Longest receiver display name, in characters.
pub const MAX_NAME_CHARS: usize = 64;
/// Longest receiver `client_id`, in characters.
pub const MAX_CLIENT_ID_CHARS: usize = 64;

/// Messages a receiver sends to the host.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ReceiverMessage {
    Hello {
        client_id: String,
        name: String,
        kind: ReceiverKind,
    },
    /// `t0` is the receiver's `performance.now()` in milliseconds.
    TimePing { t0: f64 },
    /// Optional diagnostics (counters, offsets) for the host log. Free-form, flat values.
    Stats {
        stats: serde_json::Map<String, serde_json::Value>,
    },
    /// Any `type` this version does not know. Ignored, so newer receivers keep working.
    #[serde(other)]
    Unknown,
}

/// What kind of receiver sent `hello`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReceiverKind {
    Browser,
    Android,
    #[serde(other)]
    Other,
}

/// Messages the host sends to a receiver.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HostMessage {
    Welcome {
        host_name: String,
        buffer_ms: u32,
    },
    /// `t0` is echoed in receiver milliseconds; `t1` and `t2` are host microseconds.
    TimePong {
        t0: f64,
        t1: u64,
        t2: u64,
    },
    /// 0.0 ..= 1.0
    SetVolume {
        value: f32,
    },
    /// Positive = this receiver plays later (D-0011).
    SetDelayOffset {
        ms: f64,
    },
    SetBuffer {
        ms: u32,
    },
}

impl HostMessage {
    /// Serialize for a WebSocket text frame.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("HostMessage always serializes")
    }
}

/// Why a control message was rejected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ControlError {
    TooLarge { len: usize },
    Malformed(String),
    FieldOutOfRange(&'static str),
}

impl ControlError {
    /// Stable machine-readable name, shared with the TypeScript receiver and the test vectors.
    pub fn kind(&self) -> &'static str {
        match self {
            ControlError::TooLarge { .. } => "too_large",
            ControlError::Malformed(_) => "malformed",
            ControlError::FieldOutOfRange(_) => "field_out_of_range",
        }
    }
}

impl fmt::Display for ControlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ControlError::TooLarge { len } => write!(
                f,
                "control message is {len} bytes, limit is {MAX_CONTROL_MESSAGE_BYTES}"
            ),
            ControlError::Malformed(why) => write!(f, "malformed control message: {why}"),
            ControlError::FieldOutOfRange(field) => write!(f, "field `{field}` is out of range"),
        }
    }
}

impl std::error::Error for ControlError {}

/// Parse a text frame from a receiver. Checks the size before parsing.
/// Returns `Ok(None)` for an unknown `type`, which the host ignores.
pub fn parse_receiver_message(text: &str) -> Result<Option<ReceiverMessage>, ControlError> {
    if text.len() > MAX_CONTROL_MESSAGE_BYTES {
        return Err(ControlError::TooLarge { len: text.len() });
    }
    let msg: ReceiverMessage =
        serde_json::from_str(text).map_err(|e| ControlError::Malformed(e.to_string()))?;
    match msg {
        ReceiverMessage::Unknown => Ok(None),
        ReceiverMessage::Hello {
            ref client_id,
            ref name,
            ..
        } => {
            if client_id.chars().count() > MAX_CLIENT_ID_CHARS {
                return Err(ControlError::FieldOutOfRange("client_id"));
            }
            if name.chars().count() > MAX_NAME_CHARS {
                return Err(ControlError::FieldOutOfRange("name"));
            }
            Ok(Some(msg))
        }
        ReceiverMessage::TimePing { .. } | ReceiverMessage::Stats { .. } => Ok(Some(msg)),
    }
}
