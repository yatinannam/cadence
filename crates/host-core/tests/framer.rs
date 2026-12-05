//! Framer: captured samples to timestamped frames (docs/host-audio.md, D-0015).

use cadence_host_core::{Framer, HostClock};
use cadence_protocol::decode_frame;

const BUFFER_US: u64 = 250_000;

struct Chunk {
    samples: Vec<i16>,
    time_us: u64,
}

/// `count` chunks of `frames` stereo frames each, with a counting sample pattern that
/// continues across chunks, and timestamps from `time_of(k)`.
fn chunks(frames: usize, count: usize, time_of: impl Fn(usize) -> u64) -> Vec<Chunk> {
    let mut next = 0i32;
    (0..count)
        .map(|k| {
            let samples = (0..frames * 2)
                .map(|_| {
                    next = (next + 1) % 30_000;
                    next as i16
                })
                .collect();
            Chunk {
                samples,
                time_us: time_of(k),
            }
        })
        .collect()
}

struct Out {
    seq: u32,
    play_at_us: u64,
    payload: Vec<i16>,
}

fn run(framer: &mut Framer, input: &[Chunk]) -> Vec<Out> {
    input
        .iter()
        .flat_map(|c| framer.push(&c.samples, c.time_us))
        .map(|bytes| {
            let f = decode_frame(&bytes).expect("framer output decodes");
            Out {
                seq: f.header.seq,
                play_at_us: f.header.play_at_us,
                payload: f
                    .payload
                    .chunks_exact(2)
                    .map(|b| i16::from_le_bytes([b[0], b[1]]))
                    .collect(),
            }
        })
        .collect()
}

#[test]
fn clock_is_monotonic_and_starts_near_zero() {
    let clock = HostClock::new();
    let first = clock.now_us();
    assert!(first < 1_000_000, "started at {first}");
    let mut prev = first;
    for _ in 0..1000 {
        let now = clock.now_us();
        assert!(now >= prev);
        prev = now;
    }
}

#[test]
fn continuous_chunks_make_20ms_frames() {
    let input = chunks(480, 100, |k| 1_000_000 + k as u64 * 10_000);
    let out = run(&mut Framer::new(250), &input);
    assert_eq!(out.len(), 50);
    for (k, f) in out.iter().enumerate() {
        assert_eq!(f.seq, k as u32);
        assert_eq!(f.play_at_us, 1_000_000 + BUFFER_US + k as u64 * 20_000);
    }
    let all_in: Vec<i16> = input.iter().flat_map(|c| c.samples.clone()).collect();
    let all_out: Vec<i16> = out.iter().flat_map(|f| f.payload.clone()).collect();
    assert_eq!(all_out, all_in);
}

#[test]
fn odd_chunk_sizes() {
    let input = chunks(441, 200, |k| {
        500_000 + (k as f64 * 441.0 * 1e6 / 48_000.0).round() as u64
    });
    let out = run(&mut Framer::new(250), &input);
    assert_eq!(out.len(), 441 * 200 / 960);
    for (k, f) in out.iter().enumerate() {
        let true_time = 500_000.0 + (k * 960) as f64 * 1e6 / 48_000.0;
        let err = (f.play_at_us as f64 - (true_time + BUFFER_US as f64)).abs();
        assert!(err <= 1.0, "frame {k}: off by {err} us");
    }
}

#[test]
fn drift_follows_capture_timestamps() {
    let step = 10_000.0 * (1.0 - 12e-6);
    let time_of = |k: usize| 1_000_000 + (k as f64 * step).round() as u64;
    let input = chunks(480, 60_000, time_of);
    let out = run(&mut Framer::new(250), &input);
    assert_eq!(out.len(), 30_000);
    assert!(out.windows(2).all(|w| w[1].seq == w[0].seq + 1));
    let last = out.last().unwrap();
    // The last frame's first sample is the first sample of chunk 59_998.
    let expected = time_of(59_998) + BUFFER_US;
    assert!(
        last.play_at_us.abs_diff(expected) <= 2,
        "last frame at {} expected {expected}",
        last.play_at_us
    );
}

#[test]
fn jitter_does_not_trigger_gap() {
    let mut state = 0x2545_f491_u64;
    let mut noise = move || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        ((state >> 33) % 401) as i64 - 200
    };
    let times: Vec<u64> = (0..1000)
        .map(|k| (1_000_000 + k as i64 * 10_000 + noise()) as u64)
        .collect();
    let input = chunks(480, 1000, |k| times[k]);
    let out = run(&mut Framer::new(250), &input);
    assert_eq!(out.len(), 500);
    assert!(out.windows(2).all(|w| w[1].seq == w[0].seq + 1));
    assert!(out.iter().all(|f| f.payload.iter().any(|&s| s != 0)));
}

#[test]
fn gap_flushes_and_restarts() {
    let mut input = chunks(480, 3, |k| 1_000_000 + k as u64 * 10_000);
    let resume = 8_030_000;
    input.extend(chunks(480, 2, |k| resume + k as u64 * 10_000));
    let out = run(&mut Framer::new(250), &input);
    assert_eq!(out.len(), 3);
    assert_eq!(out.iter().map(|f| f.seq).collect::<Vec<_>>(), vec![0, 1, 2]);
    // Frame 1: the last 480 frames of audio before the gap, padded with 480 frames of silence.
    assert_eq!(out[1].play_at_us, 1_020_000 + BUFFER_US);
    assert_eq!(out[1].payload[..960], input[2].samples[..]);
    assert!(out[1].payload[960..].iter().all(|&s| s == 0));
    // Frame 2: a new timeline from the resumed audio.
    assert_eq!(out[2].play_at_us, resume + BUFFER_US);
}

#[test]
fn callback_jitter_without_capture_timestamps_is_not_a_gap() {
    // Endpoints that report no capture time are stamped at callback time: chunks arrive
    // late by up to ~10 ms, or two at once (a burst), without any real silence.
    let offsets_us: [i64; 6] = [0, 8_000, -9_000, 12_000, 0, -10_000];
    let input = chunks(480, 600, |k| {
        (1_000_000 + k as i64 * 10_000 + offsets_us[k % offsets_us.len()]) as u64
    });
    let out = run(&mut Framer::new(250), &input);
    assert_eq!(out.len(), 300);
    assert!(out.windows(2).all(|w| w[1].seq == w[0].seq + 1));
    assert!(
        out.iter().all(|f| f.payload.iter().any(|&s| s != 0)),
        "a padded (partly silent) frame means a false gap"
    );
}
