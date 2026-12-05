//! Generated audio for `--test-signal`: a 440 Hz tone, or a click once per second
//! (docs/testing.md: echo between devices is easiest to hear and measure on clicks).

use std::f64::consts::TAU;

const RATE: f64 = 48_000.0;
const CLICK_FRAMES: u64 = 480; // 10 ms

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalKind {
    Click,
    Tone,
}

pub struct TestSignal {
    kind: SignalKind,
    position: u64,
}

impl TestSignal {
    pub fn new(kind: SignalKind) -> TestSignal {
        TestSignal { kind, position: 0 }
    }

    /// The next `frames` frames as interleaved stereo i16 (both channels equal).
    pub fn next_chunk(&mut self, frames: usize) -> Vec<i16> {
        let mut out = Vec::with_capacity(frames * 2);
        for _ in 0..frames {
            let n = self.position;
            let value = match self.kind {
                SignalKind::Tone => (TAU * 440.0 * n as f64 / RATE).sin() * 0.25,
                SignalKind::Click => {
                    let m = n % 48_000;
                    if m < CLICK_FRAMES {
                        let envelope =
                            (std::f64::consts::PI * m as f64 / CLICK_FRAMES as f64).sin();
                        (TAU * 1000.0 * m as f64 / RATE).sin() * envelope * 0.5
                    } else {
                        0.0
                    }
                }
            };
            let sample = (value * 32767.0).round() as i16;
            out.push(sample);
            out.push(sample);
            self.position += 1;
        }
        out
    }
}
