//! Device samples to interleaved stereo i16.

/// Append `input` (interleaved, `channels` per frame) to `out` as interleaved L,R i16.
/// Two or more channels: channels 0 and 1. One channel: duplicated. Values are clamped
/// to -1.0..=1.0 and scaled by 32767.
pub fn stereo_from_f32(input: &[f32], channels: usize, out: &mut Vec<i16>) {
    let scale = |x: f32| (x.clamp(-1.0, 1.0) * 32767.0).round() as i16;
    for_each_frame(input, channels, out, scale);
}

/// Same as [`stereo_from_f32`] for i16 input (no scaling).
pub fn stereo_from_i16(input: &[i16], channels: usize, out: &mut Vec<i16>) {
    for_each_frame(input, channels, out, |x| x);
}

fn for_each_frame<T: Copy>(input: &[T], channels: usize, out: &mut Vec<i16>, f: impl Fn(T) -> i16) {
    if channels == 0 {
        return;
    }
    out.reserve(input.len() / channels * 2);
    for frame in input.chunks_exact(channels) {
        let left = f(frame[0]);
        let right = if channels >= 2 { f(frame[1]) } else { left };
        out.push(left);
        out.push(right);
    }
}
