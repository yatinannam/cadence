//! Generated test signals (`--test-signal`), used instead of capture for sync tests.

use cadence_cli::{SignalKind, TestSignal};

#[test]
fn tone_is_continuous_across_chunks() {
    let mut split = TestSignal::new(SignalKind::Tone);
    let mut whole = TestSignal::new(SignalKind::Tone);
    let mut a = split.next_chunk(480);
    a.extend(split.next_chunk(480));
    assert_eq!(a, whole.next_chunk(960));
    assert_eq!(a.len(), 960 * 2);
    assert!(a.iter().any(|&s| s != 0));
    assert!(a.chunks_exact(2).all(|lr| lr[0] == lr[1]));
}

#[test]
fn click_once_per_second() {
    let mut signal = TestSignal::new(SignalKind::Click);
    let second: Vec<i16> = (0..100).flat_map(|_| signal.next_chunk(480)).collect();
    assert_eq!(second.len(), 48_000 * 2);
    let loud = |s: &[i16]| s.iter().any(|&v| v.abs() > 1000);
    assert!(loud(&second[..480 * 2]), "click in the first 10 ms");
    assert!(
        second[480 * 2..].iter().all(|&v| v == 0),
        "silence for the rest of the second"
    );
    let next = signal.next_chunk(480);
    assert!(loud(&next), "next second clicks again");
}
