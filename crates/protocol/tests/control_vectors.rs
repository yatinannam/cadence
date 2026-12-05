//! Control messages against the shared vectors in `vectors/control.json`.

use cadence_protocol::{
    ControlError, HostMessage, MAX_CONTROL_MESSAGE_BYTES, ReceiverKind, ReceiverMessage,
    parse_receiver_message,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Vectors {
    receiver_to_host: Direction,
    host_to_receiver: Direction,
}

#[derive(Deserialize)]
struct Direction {
    valid: Vec<Valid>,
    ignored: Vec<Valid>,
    invalid: Vec<Invalid>,
}

#[derive(Deserialize)]
struct Valid {
    json: String,
}

#[derive(Deserialize)]
struct Invalid {
    json: String,
    error: String,
}

fn vectors() -> Vectors {
    serde_json::from_str(include_str!("../vectors/control.json")).expect("control.json parses")
}

#[test]
fn receiver_valid_vectors_parse() {
    let v = vectors().receiver_to_host.valid;
    assert_eq!(
        parse_receiver_message(&v[0].json).unwrap(),
        Some(ReceiverMessage::Hello {
            client_id: "0e127f6b-3c4d-4e5f-8a9b-0c1d2e3f4a5b".into(),
            name: "Pixel 8".into(),
            kind: ReceiverKind::Browser,
        })
    );
    assert_eq!(
        parse_receiver_message(&v[1].json).unwrap(),
        Some(ReceiverMessage::TimePing { t0: 123456.789 })
    );
    match parse_receiver_message(&v[2].json).unwrap() {
        Some(ReceiverMessage::Stats { stats }) => {
            assert_eq!(stats.len(), 2);
            assert_eq!(stats["late"], 0);
            assert_eq!(stats["underruns"], 1);
        }
        other => panic!("expected stats, got {other:?}"),
    }
}

#[test]
fn receiver_unknown_type_ignored() {
    for v in vectors().receiver_to_host.ignored {
        assert_eq!(parse_receiver_message(&v.json).unwrap(), None, "{}", v.json);
    }
}

#[test]
fn receiver_invalid_vectors_rejected() {
    for v in vectors().receiver_to_host.invalid {
        let err = parse_receiver_message(&v.json).unwrap_err();
        assert_eq!(err.kind(), v.error, "{}: {err}", v.json);
    }
}

#[test]
fn rejects_hostile_input() {
    let huge = format!(
        "{{\"type\":\"time_ping\",\"t0\":1,\"pad\":\"{}\"}}",
        "x".repeat(MAX_CONTROL_MESSAGE_BYTES)
    );
    let exactly_over = &huge[..MAX_CONTROL_MESSAGE_BYTES + 1];
    assert_eq!(
        parse_receiver_message(exactly_over).unwrap_err(),
        ControlError::TooLarge { len: 4097 }
    );
    assert_eq!(
        parse_receiver_message(r#"{"type":"hello"}"#)
            .unwrap_err()
            .kind(),
        "malformed"
    );
    assert_eq!(
        parse_receiver_message(r#"{"type":"time_ping","t0":1e999}"#)
            .unwrap_err()
            .kind(),
        "malformed"
    );
}

#[test]
fn host_messages_round_trip() {
    for v in vectors().host_to_receiver.valid {
        let msg: HostMessage =
            serde_json::from_str(&v.json).unwrap_or_else(|e| panic!("{}: {e}", v.json));
        let again: HostMessage =
            serde_json::from_str(&msg.to_json()).expect("to_json output parses");
        assert_eq!(msg, again, "{}", v.json);
    }
}

#[test]
fn host_message_json_uses_snake_case_type() {
    let json = HostMessage::SetDelayOffset { ms: -150.0 }.to_json();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["type"], "set_delay_offset");
    assert_eq!(value["ms"], -150.0);
}
