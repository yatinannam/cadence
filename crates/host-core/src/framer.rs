//! Captured samples to timestamped CDNC frames (docs/host-audio.md, "Timestamps"; D-0015).
//!
//! Every sample's time comes from the capture callback that delivered it (an "anchor"),
//! so drift between the device clock and the host clock never accumulates. A jump in
//! capture time (WASAPI stops delivering during silence) ends the run: the partial frame
//! is padded with silence and sent, and a new timeline starts.

use std::collections::VecDeque;

use cadence_protocol::{FRAME_SAMPLES, FrameHeader, SAMPLE_RATE, encode_frame};

/// A capture timestamp further than this from where the previous chunk predicts ends the run.
/// Real silence gaps last hundreds of ms or more (WASAPI stops delivering), while endpoints
/// without capture timestamps are stamped at callback time and jitter by ~10-20 ms.
pub const GAP_THRESHOLD_US: u64 = 30_000;

const FRAME_VALUES: usize = FRAME_SAMPLES as usize * 2; // interleaved stereo

pub struct Framer {
    buffer_us: u64,
    /// Interleaved stereo samples not yet sent.
    pending: Vec<i16>,
    /// Run-relative frame index of `pending[0]`.
    pending_first: u64,
    /// Frames pushed in the current run.
    total: u64,
    /// (run-relative frame index, capture time in µs) for each chunk still needed.
    anchors: VecDeque<(u64, u64)>,
    next_seq: u32,
}

impl Framer {
    pub fn new(buffer_ms: u32) -> Framer {
        Framer {
            buffer_us: buffer_ms as u64 * 1000,
            pending: Vec::with_capacity(FRAME_VALUES * 4),
            pending_first: 0,
            total: 0,
            anchors: VecDeque::new(),
            next_seq: 0,
        }
    }

    /// Sequence number the next frame will carry.
    pub fn next_seq(&self) -> u32 {
        self.next_seq
    }

    /// Add a captured chunk: interleaved L,R at 48 kHz, whose first sample was captured at
    /// `capture_time_us` (host clock). Returns the encoded frames that are now complete.
    pub fn push(&mut self, stereo: &[i16], capture_time_us: u64) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        if let Some(&(index, time)) = self.anchors.back() {
            let expected = time as f64 + frames_to_us(self.total - index);
            if (capture_time_us as f64 - expected).abs() > GAP_THRESHOLD_US as f64 {
                if !self.pending.is_empty() {
                    self.pending.resize(FRAME_VALUES, 0);
                    out.push(self.emit());
                }
                self.pending.clear();
                self.anchors.clear();
                self.total = 0;
                self.pending_first = 0;
            }
        }

        self.anchors.push_back((self.total, capture_time_us));
        self.pending.extend_from_slice(stereo);
        self.total += (stereo.len() / 2) as u64;

        while self.pending.len() >= FRAME_VALUES {
            out.push(self.emit());
            self.pending.drain(..FRAME_VALUES);
            self.pending_first += FRAME_SAMPLES as u64;
        }
        while self.anchors.len() >= 2 && self.anchors[1].0 <= self.pending_first {
            self.anchors.pop_front();
        }
        out
    }

    /// Encode the first frame of `pending` (which must hold at least one frame).
    fn emit(&mut self) -> Vec<u8> {
        let (index, time) = self
            .anchors
            .iter()
            .rev()
            .find(|(index, _)| *index <= self.pending_first)
            .copied()
            .expect("an anchor covers every pending sample");
        let first_sample_us = time + frames_to_us(self.pending_first - index).round() as u64;
        let header = FrameHeader::pcm16(self.next_seq, first_sample_us + self.buffer_us);
        let bytes: Vec<u8> = self.pending[..FRAME_VALUES]
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect();
        self.next_seq = self.next_seq.wrapping_add(1);
        encode_frame(&header, &bytes).expect("a full PCM frame always encodes")
    }
}

fn frames_to_us(frames: u64) -> f64 {
    frames as f64 * 1e6 / SAMPLE_RATE as f64
}
