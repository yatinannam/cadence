//! Spike 1a: WASAPI loopback capture via cpal. Throwaway code.
//!
//! Answers docs/open-questions.md:
//!   #1 Does muting the output endpoint (or volume 0) silence the loopback stream?
//!   #2 Does cpal loopback give stable 48 kHz frames? Format? Callback regularity?
//!      What happens while nothing is playing?
//!
//! Method: play a quiet 440 Hz tone on the default output device, capture the same
//! device in loopback, and step through phases (baseline, muted, volume 0, restored,
//! silence). Per phase, print callback timing and the captured level. The whole
//! capture is written to a WAV file for inspection in Audacity.
//!
//! Usage: cargo run --release -- [--phase-secs N] [--out capture.wav]

use std::f32::consts::TAU;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, StreamInstant};

const TONE_HZ: f32 = 440.0;
const TONE_AMPLITUDE: f32 = 0.05; // about -26 dBFS: audible but gentle

#[derive(Default)]
struct PhaseStats {
    callbacks: u64,
    frames: u64,
    sum_sq: f64,
    samples: u64,
    peak: f32,
    nonzero_samples: u64,
    min_frames_per_cb: Option<usize>,
    max_frames_per_cb: usize,
    min_interval: Option<Duration>,
    max_interval: Duration,
    sum_capture_lag: Duration,
    xruns: u64,
}

struct Shared {
    phase: PhaseStats,
    last_callback: Option<Instant>,
    first_capture: Option<StreamInstant>,
    last_capture: Option<StreamInstant>,
    frames_before_last_capture: u64,
    total_frames: u64,
    wav: Vec<i16>,
}

impl Shared {
    fn new() -> Self {
        Shared {
            phase: PhaseStats::default(),
            last_callback: None,
            first_capture: None,
            last_capture: None,
            frames_before_last_capture: 0,
            total_frames: 0,
            wav: Vec::new(),
        }
    }
}

fn main() {
    let mut phase_secs = 4u64;
    let mut out = String::from("capture.wav");
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--phase-secs" => {
                phase_secs = args[i + 1].parse().expect("--phase-secs takes a number");
                i += 1;
            }
            "--out" => {
                out = args[i + 1].clone();
                i += 1;
            }
            other => panic!("unknown argument {other}"),
        }
        i += 1;
    }

    let host = cpal::default_host();
    println!("host: {:?}", host.id());
    let device = host
        .default_output_device()
        .expect("no default output device");
    match device.description() {
        Ok(d) => println!("default output device: {d}"),
        Err(e) => println!("default output device: <description failed: {e}>"),
    }

    println!("supported output configs:");
    match device.supported_output_configs() {
        Ok(configs) => {
            for c in configs {
                println!(
                    "  {} ch, {}..{} Hz, {:?}",
                    c.channels(),
                    c.min_sample_rate(),
                    c.max_sample_rate(),
                    c.sample_format()
                );
            }
        }
        Err(e) => println!("  <failed: {e}>"),
    }

    let supported = device
        .default_output_config()
        .expect("no default output config");
    let config = supported.config();
    let format = supported.sample_format();
    println!(
        "default output config: {} ch, {} Hz, {:?}, buffer {:?}",
        config.channels, config.sample_rate, format, config.buffer_size
    );

    let shared = Arc::new(Mutex::new(Shared::new()));

    // Loopback: an input stream on an output device (cpal enables AUDCLNT_STREAMFLAGS_LOOPBACK).
    let capture = match format {
        SampleFormat::F32 => build_capture::<f32>(&device, config, shared.clone()),
        SampleFormat::I16 => build_capture::<i16>(&device, config, shared.clone()),
        SampleFormat::I32 => build_capture::<i32>(&device, config, shared.clone()),
        other => panic!("unhandled sample format {other:?}"),
    };
    let tone = match format {
        SampleFormat::F32 => build_tone::<f32>(&device, config),
        SampleFormat::I16 => build_tone::<i16>(&device, config),
        SampleFormat::I32 => build_tone::<i32>(&device, config),
        other => panic!("unhandled sample format {other:?}"),
    };

    #[cfg(windows)]
    let endpoint = endpoint::Endpoint::open().expect("open endpoint volume");
    #[cfg(windows)]
    {
        let (m, l) = endpoint.state();
        println!("endpoint state before test: muted={m}, volume={l:.2}");
    }

    capture.play().expect("start capture");
    tone.play().expect("start tone");
    std::thread::sleep(Duration::from_millis(500)); // let both streams settle
    reset_phase(&shared);

    let phase = Duration::from_secs(phase_secs);
    println!();
    println!(
        "{:<16} {:>5} {:>8} {:>9} {:>8} {:>7} {:>11} {:>11} {:>11} {:>8} {:>5}",
        "phase",
        "cbs",
        "frames",
        "rate_Hz",
        "rms_dB",
        "nonzero",
        "frames/cb",
        "interval_ms",
        "max_gap_ms",
        "lag_ms",
        "xrun"
    );

    run_phase("baseline", phase, &shared);

    #[cfg(windows)]
    {
        endpoint.set_mute(true).expect("mute");
        run_phase("muted", phase, &shared);
        endpoint.set_mute(false).expect("unmute");

        endpoint.set_level(0.0).expect("volume 0");
        run_phase("volume_0", phase, &shared);
        endpoint.restore();

        run_phase("restored", phase, &shared);
    }

    tone.pause().expect("pause tone");
    run_phase("silence", phase * 2, &shared);

    drop(tone);
    drop(capture);
    #[cfg(windows)]
    drop(endpoint); // restores the original mute state and volume

    let s = shared.lock().unwrap();
    if let (Some(first), Some(last)) = (s.first_capture, s.last_capture) {
        let span = last.duration_since(first).as_secs_f64();
        if span > 0.0 {
            println!();
            println!(
                "effective rate from capture timestamps: {:.2} Hz over {:.1} s ({} frames)",
                s.frames_before_last_capture as f64 / span,
                span,
                s.frames_before_last_capture
            );
        }
    }
    println!("total frames captured: {}", s.total_frames);
    write_wav(&out, &s.wav, config.channels, config.sample_rate).expect("write wav");
    println!("wrote {out}");
}

fn build_capture<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    shared: Arc<Mutex<Shared>>,
) -> cpal::Stream
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = config.channels as usize;
    let shared_err = shared.clone();
    device
        .build_input_stream(
            config,
            move |data: &[T], info: &cpal::InputCallbackInfo| {
                let now = Instant::now();
                let ts = info.timestamp();
                let frames = data.len() / channels;
                let mut s = shared.lock().unwrap();

                if let Some(prev) = s.last_callback {
                    let gap = now - prev;
                    let p = &mut s.phase;
                    p.min_interval = Some(p.min_interval.map_or(gap, |m| m.min(gap)));
                    p.max_interval = p.max_interval.max(gap);
                }
                s.last_callback = Some(now);

                if s.first_capture.is_none() {
                    s.first_capture = Some(ts.capture);
                } else {
                    s.frames_before_last_capture = s.total_frames;
                }
                s.last_capture = Some(ts.capture);
                s.total_frames += frames as u64;

                let p = &mut s.phase;
                p.callbacks += 1;
                p.frames += frames as u64;
                p.min_frames_per_cb = Some(p.min_frames_per_cb.map_or(frames, |m| m.min(frames)));
                p.max_frames_per_cb = p.max_frames_per_cb.max(frames);
                p.sum_capture_lag += ts.callback.saturating_duration_since(ts.capture);
                for &x in data {
                    let v = f32::from_sample(x);
                    p.sum_sq += (v as f64) * (v as f64);
                    p.peak = p.peak.max(v.abs());
                    if v != 0.0 {
                        p.nonzero_samples += 1;
                    }
                }
                p.samples += data.len() as u64;

                s.wav.extend(
                    data.iter()
                        .map(|&x| (f32::from_sample(x).clamp(-1.0, 1.0) * i16::MAX as f32) as i16),
                );
            },
            move |e: cpal::Error| {
                if e.kind() == cpal::ErrorKind::Xrun {
                    shared_err.lock().unwrap().phase.xruns += 1;
                } else {
                    eprintln!("capture error: {e}");
                }
            },
            None,
        )
        .expect("build loopback input stream")
}

fn build_tone<T>(device: &cpal::Device, config: cpal::StreamConfig) -> cpal::Stream
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels as usize;
    let step = TAU * TONE_HZ / config.sample_rate as f32;
    let mut phase = 0.0f32;
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                for frame in data.chunks_mut(channels) {
                    let v = T::from_sample(phase.sin() * TONE_AMPLITUDE);
                    for s in frame {
                        *s = v;
                    }
                    phase = (phase + step) % TAU;
                }
            },
            |e: cpal::Error| eprintln!("tone error: {e}"),
            None,
        )
        .expect("build tone output stream")
}

fn reset_phase(shared: &Arc<Mutex<Shared>>) {
    shared.lock().unwrap().phase = PhaseStats::default();
}

fn run_phase(name: &str, length: Duration, shared: &Arc<Mutex<Shared>>) {
    reset_phase(shared);
    let start = Instant::now();
    std::thread::sleep(length);
    let elapsed = start.elapsed().as_secs_f64();
    let mut s = shared.lock().unwrap();
    // A gap still open at the end of the phase counts too (callbacks may have stopped).
    let open_gap = s.last_callback.map_or(length, |t| t.elapsed());
    let p = std::mem::take(&mut s.phase);
    drop(s);

    let rms_db = if p.samples > 0 && p.sum_sq > 0.0 {
        format!("{:.1}", 10.0 * (p.sum_sq / p.samples as f64).log10())
    } else {
        "-inf".to_string()
    };
    let nonzero = if p.samples > 0 {
        format!("{:.0}%", 100.0 * p.nonzero_samples as f64 / p.samples as f64)
    } else {
        "-".to_string()
    };
    let frames_per_cb = match p.min_frames_per_cb {
        Some(min) => format!("{min}..{}", p.max_frames_per_cb),
        None => "-".to_string(),
    };
    let interval = match p.min_interval {
        Some(min) => format!(
            "{:.1}..{:.1}",
            min.as_secs_f64() * 1e3,
            p.max_interval.as_secs_f64() * 1e3
        ),
        None => "-".to_string(),
    };
    let max_gap = p.max_interval.max(open_gap).as_secs_f64() * 1e3;
    let lag = if p.callbacks > 0 {
        format!("{:.2}", p.sum_capture_lag.as_secs_f64() * 1e3 / p.callbacks as f64)
    } else {
        "-".to_string()
    };
    println!(
        "{:<16} {:>5} {:>8} {:>9.1} {:>8} {:>7} {:>11} {:>11} {:>11.1} {:>8} {:>5}",
        name,
        p.callbacks,
        p.frames,
        p.frames as f64 / elapsed,
        rms_db,
        nonzero,
        frames_per_cb,
        interval,
        max_gap,
        lag,
        p.xruns
    );
}

fn write_wav(path: &str, samples: &[i16], channels: u16, rate: u32) -> std::io::Result<()> {
    use std::io::Write;
    let data_len = (samples.len() * 2) as u32;
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + data_len).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?; // PCM
    f.write_all(&channels.to_le_bytes())?;
    f.write_all(&rate.to_le_bytes())?;
    f.write_all(&(rate * channels as u32 * 2).to_le_bytes())?;
    f.write_all(&(channels * 2).to_le_bytes())?;
    f.write_all(&16u16.to_le_bytes())?;
    f.write_all(b"data")?;
    f.write_all(&data_len.to_le_bytes())?;
    for s in samples {
        f.write_all(&s.to_le_bytes())?;
    }
    Ok(())
}

#[cfg(windows)]
mod endpoint {
    //! Default render endpoint mute and volume, through IAudioEndpointVolume.
    //! Restores the original state on drop, so a failed run never leaves the
    //! machine muted.

    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender};
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    };

    pub struct Endpoint {
        volume: IAudioEndpointVolume,
        original_mute: bool,
        original_level: f32,
    }

    impl Endpoint {
        pub fn open() -> windows::core::Result<Self> {
            unsafe {
                // cpal already initialized COM as STA on this thread; match it.
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let enumerator: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
                let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
                let original_mute = volume.GetMute()?.as_bool();
                let original_level = volume.GetMasterVolumeLevelScalar()?;
                Ok(Endpoint {
                    volume,
                    original_mute,
                    original_level,
                })
            }
        }

        pub fn state(&self) -> (bool, f32) {
            unsafe {
                (
                    self.volume.GetMute().map(|b| b.as_bool()).unwrap_or(false),
                    self.volume.GetMasterVolumeLevelScalar().unwrap_or(-1.0),
                )
            }
        }

        pub fn set_mute(&self, mute: bool) -> windows::core::Result<()> {
            unsafe { self.volume.SetMute(mute, std::ptr::null()) }
        }

        pub fn set_level(&self, level: f32) -> windows::core::Result<()> {
            unsafe { self.volume.SetMasterVolumeLevelScalar(level, std::ptr::null()) }
        }

        pub fn restore(&self) {
            let _ = self.set_level(self.original_level);
            let _ = self.set_mute(self.original_mute);
        }
    }

    impl Drop for Endpoint {
        fn drop(&mut self) {
            self.restore();
        }
    }
}
