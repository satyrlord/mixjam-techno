use super::*;

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

#[test]
fn fill_writes_non_finite_samples_as_silence() {
    let mut source = [0.5, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.25].into_iter();
    let mut out = [1.0_f32; 6];
    fill(&mut out, &mut source);
    assert_eq!(out, [0.5, 0.0, 0.0, 0.0, -0.25, 0.0]);
    let mut source = [f32::NAN, 1.0].into_iter();
    let mut out = [7_i16; 2];
    fill(&mut out, &mut source);
    assert_eq!(out, [0, i16::MAX]);
}

#[test]
fn requests_exact_targets_and_rejects_known_unsupported_ranges() {
    for (rate, frames20, frames40) in [
        (44_100, 882, 1764),
        (48_000, 960, 1920),
        (96_000, 1920, 3840),
    ] {
        assert_eq!(
            requested_buffer(
                rate,
                &SupportedBufferSize::Unknown,
                PlaybackBufferTarget::Ms20
            ),
            Ok(BufferSize::Fixed(frames20))
        );
        assert_eq!(
            requested_buffer(
                rate,
                &SupportedBufferSize::Unknown,
                PlaybackBufferTarget::Ms40
            ),
            Ok(BufferSize::Fixed(frames40))
        );
    }
    let limited = SupportedBufferSize::Range { min: 128, max: 512 };
    assert!(requested_buffer(48_000, &limited, PlaybackBufferTarget::Ms20).is_err());
    assert!(requested_buffer(48_000, &limited, PlaybackBufferTarget::Ms40).is_err());
    assert_eq!(
        requested_buffer(48_000, &limited, PlaybackBufferTarget::Automatic),
        Ok(BufferSize::Default)
    );
    let minimum = SupportedBufferSize::Range {
        min: 2048,
        max: 4096,
    };
    assert!(requested_buffer(48_000, &minimum, PlaybackBufferTarget::Ms40).is_err());
    let supported = SupportedBufferSize::Range {
        min: 960,
        max: 1920,
    };
    assert_eq!(
        requested_buffer(48_000, &supported, PlaybackBufferTarget::Ms20),
        Ok(BufferSize::Fixed(960))
    );
    assert_eq!(
        requested_buffer(48_000, &supported, PlaybackBufferTarget::Ms40),
        Ok(BufferSize::Fixed(1920))
    );
}

#[test]
fn a_failed_default_buffer_keeps_the_requested_buffers_error() {
    let refuse = |buffer: BufferSize| Err::<(), _>(format!("{buffer:?} refused."));
    let error = open_buffered(
        48_000,
        &SupportedBufferSize::Unknown,
        PlaybackBufferTarget::Ms40,
        refuse,
    )
    .unwrap_err();
    assert_eq!(
        error,
        "Fixed(1920) refused. The system default buffer also failed: Default refused."
    );
    // The default buffer opens, and the output says why it has it.
    let (opened, reason) = open_buffered(
        48_000,
        &SupportedBufferSize::Unknown,
        PlaybackBufferTarget::Ms20,
        |buffer| match buffer {
            BufferSize::Default => Ok(buffer),
            BufferSize::Fixed(_) => Err("The device is busy.".to_owned()),
        },
    )
    .unwrap();
    assert_eq!(opened, BufferSize::Default);
    assert_eq!(
        reason.as_deref(),
        Some(
            "The requested buffer is unavailable: The device is busy. \
                 Using the system default buffer."
        )
    );
    // A known range rejects the target without an attempt.
    let mut asked = Vec::new();
    let (_, reason) = open_buffered(
        48_000,
        &SupportedBufferSize::Range { min: 128, max: 512 },
        PlaybackBufferTarget::Ms40,
        |buffer| {
            asked.push(buffer);
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(asked, [BufferSize::Default]);
    assert!(reason.unwrap().contains("128 to 512 frames"));
    // Automatic asks for the default buffer once, and keeps its error.
    let mut asked = Vec::new();
    let error = open_buffered(
        48_000,
        &SupportedBufferSize::Unknown,
        PlaybackBufferTarget::Automatic,
        |buffer| {
            asked.push(buffer);
            Err::<(), _>("The device is gone.".to_owned())
        },
    )
    .unwrap_err();
    assert_eq!(error, "The device is gone.");
    assert_eq!(asked, [BufferSize::Default]);
    // A target that opens has no reason.
    let (opened, reason) = open_buffered(
        48_000,
        &SupportedBufferSize::Unknown,
        PlaybackBufferTarget::Ms40,
        Ok::<_, String>,
    )
    .unwrap();
    assert_eq!((opened, reason), (BufferSize::Fixed(1920), None));
}

#[test]
fn the_fallback_skips_the_failed_default_and_names_its_failure() {
    let devices = [(1, "Speakers"), (2, "Headphones"), (3, "Speakers")];
    let is_default = |device: &(i32, &str)| device.0 == 1;
    let name = |device: &(i32, &str)| Some(device.1.to_owned());
    let mut tried = Vec::new();
    let (opened, reason) = open_other(
        Some("Speakers"),
        "The device is in use.".to_owned(),
        devices,
        is_default,
        name,
        |device| {
            tried.push(device.0);
            if device.0 == 3 {
                Ok(device.0)
            } else {
                Err("Refused.".to_owned())
            }
        },
    )
    .unwrap();
    assert_eq!(opened, 3);
    assert_eq!(tried, [2, 3]);
    assert_eq!(
        reason,
        "The default output Speakers did not open: The device is in use. Using Speakers."
    );
    // No other device opens: the error is the default's.
    let mut tried = Vec::new();
    let error = open_other(
        Some("Speakers"),
        "The device is in use.".to_owned(),
        devices,
        is_default,
        name,
        |device| {
            tried.push(device.0);
            Err::<(), _>("Refused.".to_owned())
        },
    )
    .unwrap_err();
    assert_eq!(error, "The device is in use.");
    assert_eq!(tried, [2, 3]);
    // An unnamed default is skipped by identity too.
    let mut tried = Vec::new();
    let (_, reason) = open_other(
        None,
        "No name.".to_owned(),
        devices,
        is_default,
        |_| None,
        |device| {
            tried.push(device.0);
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(tried, [2]);
    assert_eq!(
        reason,
        "The default output did not open: No name. Using an unnamed device."
    );
}

#[test]
fn callback_observations_do_not_claim_negotiated_capacity() {
    let metrics = CallbackMetrics::default();
    let configuration = OutputConfiguration {
        channels: 2,
        sample_rate: 48_000,
        requested_buffer_frames: Some(1920),
        negotiated_buffer_frames: None,
        callback_frames: None,
        callback_period_micros: None,
    };
    assert_eq!(metrics.configuration(configuration), configuration);
    metrics.record(1056, None);
    let first = metrics.configuration(configuration);
    assert_eq!(first.callback_frames, Some(1056));
    assert_eq!(first.callback_period_micros, None);
    metrics.record(480, Some(10_100_000));
    let observed = metrics.configuration(configuration);
    assert_eq!(observed.requested_buffer_frames, Some(1920));
    assert_eq!(observed.negotiated_buffer_frames, None);
    assert_eq!(observed.callback_frames, Some(480));
    assert_eq!(observed.callback_period_micros, Some(10_100));
}

#[test]
fn output_conversion_keeps_samples_and_fills_device_silence() {
    let mut floats = [1.0_f32; 5];
    fill(&mut floats, &mut [-0.5, 0.0, 0.5].into_iter());
    assert_eq!(floats, [-0.5, 0.0, 0.5, 0.0, 0.0]);
    let mut signed = [1_i16; 5];
    fill(&mut signed, &mut [-0.5, 0.0, 0.5].into_iter());
    assert_eq!(signed, [-16384, 0, 16384, 0, 0]);
    let mut unsigned = [1_u16; 5];
    fill(&mut unsigned, &mut [-0.5, 0.0, 0.5].into_iter());
    assert_eq!(unsigned, [16384, 32768, 49152, 32768, 32768]);
}

#[derive(Default)]
struct Probe {
    count: AtomicUsize,
    first_frames: AtomicUsize,
    frames: AtomicU64,
    max_frames: AtomicUsize,
    min_frames: AtomicUsize,
    max_interval_ns: AtomicU64,
    interval_ns: AtomicU64,
    max_lead_ns: AtomicU64,
    min_lead_ns: AtomicU64,
    errors: AtomicUsize,
}

#[test]
#[ignore = "opens the default physical audio device for nine seconds of silence"]
fn native_output_buffer_probe() {
    let device = cpal::default_host()
        .default_output_device()
        .expect("output device");
    let format = device
        .default_output_config()
        .expect("default output format");
    println!("Device: {}", device.name().unwrap_or_default());
    for target in [
        PlaybackBufferTarget::Automatic,
        PlaybackBufferTarget::Ms20,
        PlaybackBufferTarget::Ms40,
    ] {
        let buffer = match requested_buffer(format.sample_rate().0, format.buffer_size(), target) {
            Ok(buffer) => buffer,
            Err(error) => {
                println!("{target:?}: unsupported: {error}");
                continue;
            }
        };
        let probe = Arc::new(Probe {
            min_frames: AtomicUsize::new(usize::MAX),
            min_lead_ns: AtomicU64::new(u64::MAX),
            ..Probe::default()
        });
        let observed = Arc::clone(&probe);
        let failed = Arc::clone(&probe);
        let mut previous = None;
        let output = Output::open_observed(
            &device,
            &format,
            buffer,
            move |frames, info| {
                let now = Instant::now();
                if observed.count.fetch_add(1, Ordering::Relaxed) == 0 {
                    observed.first_frames.store(frames, Ordering::Relaxed);
                }
                observed.frames.fetch_add(frames as u64, Ordering::Relaxed);
                observed.min_frames.fetch_min(frames, Ordering::Relaxed);
                observed.max_frames.fetch_max(frames, Ordering::Relaxed);
                if let Some(before) = previous {
                    let nanos = now.duration_since(before).as_nanos() as u64;
                    observed.interval_ns.fetch_add(nanos, Ordering::Relaxed);
                    observed.max_interval_ns.fetch_max(nanos, Ordering::Relaxed);
                }
                previous = Some(now);
                let time = info.timestamp();
                if let Some(lead) = time.playback.duration_since(&time.callback) {
                    let nanos = lead.as_nanos() as u64;
                    observed.min_lead_ns.fetch_min(nanos, Ordering::Relaxed);
                    observed.max_lead_ns.fetch_max(nanos, Ordering::Relaxed);
                }
            },
            move |_| {
                failed.errors.fetch_add(1, Ordering::Relaxed);
            },
        );
        let output = match output {
            Ok(output) => output,
            Err(error) if target != PlaybackBufferTarget::Automatic => {
                println!("{target:?}: rejected: {error}");
                continue;
            }
            Err(error) => panic!("Automatic output did not open: {error}"),
        };
        std::thread::sleep(Duration::from_secs(3));
        drop(output);
        let count = probe.count.load(Ordering::Relaxed);
        assert!(count > 1, "The device did not request audio.");
        assert_eq!(
            probe.errors.load(Ordering::Relaxed),
            0,
            "The device reported an error."
        );
        println!(
            "{target:?}: {buffer:?}, {} Hz: {count} callbacks; \
                 first {} frames; frames {}..{}, mean {:.1}; \
                 interval mean {:.3} ms, max {:.3} ms; timestamp lead {:.3}..{:.3} ms",
            format.sample_rate().0,
            probe.first_frames.load(Ordering::Relaxed),
            probe.min_frames.load(Ordering::Relaxed),
            probe.max_frames.load(Ordering::Relaxed),
            probe.frames.load(Ordering::Relaxed) as f64 / count as f64,
            probe.interval_ns.load(Ordering::Relaxed) as f64 / (count - 1) as f64 / 1e6,
            probe.max_interval_ns.load(Ordering::Relaxed) as f64 / 1e6,
            probe.min_lead_ns.load(Ordering::Relaxed) as f64 / 1e6,
            probe.max_lead_ns.load(Ordering::Relaxed) as f64 / 1e6,
        );
    }
}
