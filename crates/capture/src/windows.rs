//! WASAPI loopback through cpal: an input stream on an output device (D-0013).

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, SizedSample};

use crate::{CaptureError, LoopbackInfo, check_format, stereo_from_f32, stereo_from_i16};

pub(crate) fn start<F>(on_audio: F) -> Result<(cpal::Stream, LoopbackInfo), CaptureError>
where
    F: FnMut(&[i16], u64) + Send + 'static,
{
    let device = cpal::default_host()
        .default_output_device()
        .ok_or(CaptureError::NoOutputDevice)?;
    let device_name = device
        .description()
        .map(|d| d.name().to_string())
        .unwrap_or_else(|_| "unknown output device".to_string());
    let supported = device
        .default_output_config()
        .map_err(|e| CaptureError::Backend(e.to_string()))?;
    check_format(supported.sample_rate(), supported.channels())?;
    let config = supported.config();
    let stream = match supported.sample_format() {
        SampleFormat::F32 => build::<f32, F>(&device, config, on_audio, stereo_from_f32)?,
        SampleFormat::I16 => build::<i16, F>(&device, config, on_audio, stereo_from_i16)?,
        other => return Err(CaptureError::UnsupportedFormat(format!("{other:?}"))),
    };
    stream
        .play()
        .map_err(|e| CaptureError::Backend(e.to_string()))?;
    let info = LoopbackInfo {
        device_name,
        sample_rate: config.sample_rate,
        channels: config.channels,
    };
    Ok((stream, info))
}

fn build<T, F>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mut on_audio: F,
    convert: fn(&[T], usize, &mut Vec<i16>),
) -> Result<cpal::Stream, CaptureError>
where
    T: SizedSample + 'static,
    F: FnMut(&[i16], u64) + Send + 'static,
{
    let channels = config.channels as usize;
    let mut stereo = Vec::new();
    device
        .build_input_stream(
            config,
            move |data: &[T], info: &cpal::InputCallbackInfo| {
                let ts = info.timestamp();
                let lag_us = ts
                    .callback
                    .saturating_duration_since(ts.capture)
                    .as_micros() as u64;
                stereo.clear();
                convert(data, channels, &mut stereo);
                on_audio(&stereo, lag_us);
            },
            |e: cpal::Error| {
                if e.kind() != cpal::ErrorKind::Xrun {
                    eprintln!("capture error: {e}");
                }
            },
            None,
        )
        .map_err(|e| CaptureError::Backend(e.to_string()))
}
