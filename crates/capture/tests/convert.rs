//! Sample conversion and format checks (pure; runs on every platform).

use cadence_capture::{CaptureError, check_format, stereo_from_f32, stereo_from_i16};

#[test]
fn f32_stereo_scales_and_clamps() {
    let mut out = Vec::new();
    stereo_from_f32(&[0.0, 1.0, -1.0, 0.5, 2.0, -2.0], 2, &mut out);
    assert_eq!(out, vec![0, 32767, -32767, 16384, 32767, -32767]);
}

#[test]
fn mono_is_duplicated() {
    let mut out = Vec::new();
    stereo_from_f32(&[0.5, -0.5], 1, &mut out);
    assert_eq!(out, vec![16384, 16384, -16384, -16384]);
}

#[test]
fn surround_takes_first_two_channels() {
    let mut out = Vec::new();
    stereo_from_i16(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12], 6, &mut out);
    assert_eq!(out, vec![1, 2, 7, 8]);
}

#[test]
fn appends_without_clearing() {
    let mut out = vec![9, 9];
    stereo_from_i16(&[1, 2], 2, &mut out);
    assert_eq!(out, vec![9, 9, 1, 2]);
}

#[test]
fn rejects_non_48k() {
    let err = check_format(44_100, 2).unwrap_err();
    assert_eq!(err, CaptureError::UnsupportedSampleRate(44_100));
    assert!(err.to_string().contains("48000 Hz"), "{err}");
    assert_eq!(check_format(48_000, 2), Ok(()));
    assert!(matches!(
        check_format(48_000, 0),
        Err(CaptureError::UnsupportedFormat(_))
    ));
}
