use super::encoder::{complete_video_output, nvenc_probe_args};
use super::*;
use crate::test_folder::TestFolder;
use std::sync::{Mutex, mpsc};

#[test]
fn config_validation_rejects_odd_sizes_and_bad_fps() {
    let dir = TestFolder::new("mixjam-video-cfg");
    let output = dir.as_path().join("out.mp4");
    let ok = VideoExportConfig {
        output,
        audio: None,
        width: 2560,
        height: 1440,
        fps: 60,
    };
    assert_eq!(ok.validate(), Ok(()));

    let uhd4k = VideoExportConfig {
        width: 3840,
        height: 2160,
        ..ok.clone()
    };
    assert_eq!(uhd4k.validate(), Ok(()));

    for (width, height) in [(3842, 2160), (3840, 2162), (7680, 4320)] {
        let too_large = VideoExportConfig {
            width,
            height,
            ..ok.clone()
        };
        assert!(too_large.validate().is_err(), "{width}x{height}");
    }

    let odd = VideoExportConfig {
        width: 2559,
        ..ok.clone()
    };
    assert!(odd.validate().is_err());

    let zero_fps = VideoExportConfig {
        fps: 0,
        ..ok.clone()
    };
    assert!(zero_fps.validate().is_err());

    let missing_audio = VideoExportConfig {
        audio: Some(dir.as_path().join("missing.wav")),
        ..ok
    };
    assert!(missing_audio.validate().is_err());
}

#[test]
fn config_validation_rejects_output_aliasing_external_audio() {
    let dir = TestFolder::new("mixjam-video-alias");
    let audio = dir.as_path().join("source.mp4");
    std::fs::write(&audio, b"fixture").unwrap();
    let cfg = VideoExportConfig {
        output: audio.clone(),
        audio: Some(audio),
        width: 640,
        height: 360,
        fps: 30,
    };
    assert!(cfg.validate().is_err());
}

#[test]
fn config_validation_requires_mp4_output_extension() {
    let dir = TestFolder::new("mixjam-video-extension");
    let cfg = VideoExportConfig {
        output: dir.as_path().join("out.mkv"),
        audio: None,
        width: 640,
        height: 360,
        fps: 30,
    };
    assert!(cfg.validate().is_err());
}

#[test]
fn external_analyzer_gets_original_pcm_and_can_stop_before_encoding() {
    let dir = TestFolder::new("mixjam-video-director");
    let path = dir.join("source.wav");
    let output = dir.join("out.mp4");
    Pcm {
        sample_rate: 96_000,
        channels: 2,
        samples: vec![0.5; 2048],
    }
    .write_wav(&path)
    .unwrap();
    let config = VideoExportConfig {
        audio: Some(path.clone()),
        output: output.clone(),
        width: 640,
        height: 360,
        fps: 30,
    };
    let source = AudioSource::ExternalWav {
        path: path.clone(),
        analyze: Some(Box::new(|pcm, bpm, cancel| {
            assert_eq!(bpm, 160.0);
            assert_eq!(
                (pcm.sample_rate, pcm.channels, pcm.frames()),
                (96_000, 2, 1024)
            );
            assert_eq!(pcm.samples[0], 0.5);
            assert!(!cancel.load(Ordering::Acquire));
            Err("Cancelled by analyzer.".into())
        })),
    };
    let result = prepare_plan(
        config,
        160.0,
        Vec::new(),
        source,
        false,
        &AtomicBool::new(false),
    );
    assert_eq!(result.err().as_deref(), Some("Cancelled by analyzer."));
    assert!(path.exists());
    assert!(!output.exists());
}

#[test]
fn directed_recording_keeps_the_same_frames_and_observes_cancellation() {
    let pcm = Pcm {
        sample_rate: 48_000,
        channels: 2,
        samples: vec![0.4; 32_000],
    };
    let cancel = AtomicBool::new(false);
    let run = || {
        let director: ExternalAnalysis = Box::new(|_, _, _| Ok(Vec::new()));
        analyze_directed_recording(&pcm, 60, 140.0, director, &cancel)
    };
    let (frames, events) = run().unwrap();
    assert_eq!(frames, analyze_pcm_frames(&pcm, 60));
    assert!(events.is_empty());
    cancel.store(true, Ordering::Release);
    assert_eq!(run().err().as_deref(), Some("Video export cancelled."));
}

#[test]
fn directed_recording_failure_arms_worker_stop_without_mutating_caller_cancel() {
    let pcm = Pcm {
        sample_rate: 48_000,
        channels: 2,
        samples: vec![0.25; ANALYZE_CHUNK_FRAMES * 8],
    };
    let cancel = AtomicBool::new(false);
    let director: ExternalAnalysis = Box::new(|_, _, _| Err("director failed".into()));
    let err = analyze_directed_recording(&pcm, 60, 140.0, director, &cancel).unwrap_err();
    assert_eq!(err, "director failed");
    assert!(!cancel.load(Ordering::Acquire));

    let stop = AtomicBool::new(false);
    drop(StopGuard {
        flag: &stop,
        armed: true,
    });
    assert!(stop.load(Ordering::Acquire));

    let disarmed = AtomicBool::new(false);
    let mut guard = StopGuard {
        flag: &disarmed,
        armed: true,
    };
    guard.armed = false;
    drop(guard);
    assert!(!disarmed.load(Ordering::Acquire));

    let empty = Pcm {
        sample_rate: 48_000,
        channels: 2,
        samples: Vec::new(),
    };
    assert_eq!(
        analyze_pcm_frames_cancellable(&empty, 60, &AtomicBool::new(true))
            .err()
            .as_deref(),
        Some("Video export cancelled.")
    );
}

#[test]
fn low_sample_rate_keeps_source_duration_for_frame_count() {
    let pcm = Pcm {
        sample_rate: 4000,
        channels: 1,
        samples: vec![0.0; 400],
    };
    assert_eq!(analyze_pcm_frames(&pcm, 25).len(), 3);
}

#[test]
fn frame_before_first_completed_analysis_block_uses_silence_features() {
    let pcm = Pcm {
        sample_rate: 4000,
        channels: 1,
        samples: vec![0.5; 400],
    };
    let frames = analyze_pcm_frames(&pcm, 25);
    assert_eq!(frames[0], BandFeatures::default());
    assert_eq!(frames[1], BandFeatures::default());
    assert!(frames[2].level > 0.0);
}

#[test]
fn midpoint_exactly_on_a_block_boundary_includes_the_whole_block() {
    // Frame 24 of 49 is centered at exactly 0.5 s. A rounded samples-per-frame
    // value can move its midpoint just below the end of the last block.
    let mut pcm = Pcm {
        sample_rate: 8192,
        channels: 1,
        samples: vec![0.0; 4096],
    };
    pcm.samples[3840..].fill(0.5);
    let frames = analyze_pcm_frames(&pcm, 49);
    assert_eq!(frames.len(), 25);
    assert_eq!(frames[23].level, 0.0);
    assert!(frames[24].level > 0.0);
}

#[test]
fn offline_frames_match_the_latest_completed_block_at_each_midpoint() {
    let pcm = Pcm {
        sample_rate: 44_100,
        channels: 2,
        samples: (0..100_010).map(|i| (i % 997) as f32 / 997.0).collect(),
    };
    let mut analyzer = BandAnalyzer::new(pcm.sample_rate);
    analyzer.push_interleaved(&pcm.samples, 2, pcm.frames());
    for fps in [1, 24, 30, 59, 60, 120] {
        let frames = analyze_pcm_frames(&pcm, fps);
        for (index, actual) in frames.iter().enumerate() {
            let midpoint = (2 * index as u64 + 1) * u64::from(pcm.sample_rate);
            let expected = analyzer
                .stamped()
                .iter()
                .rfind(|(end, _)| 2 * end * u64::from(fps) <= midpoint)
                .map(|(_, features)| features.clone())
                .unwrap_or_default();
            assert_eq!(actual, &expected, "frame {index} at {fps} FPS");
        }
    }
    assert!(analyze_pcm_frames_cancellable(&pcm, 1, &AtomicBool::new(true)).is_err());
}

#[test]
fn project_audio_temp_file_does_not_replace_a_colliding_user_file() {
    let dir = TestFolder::new("mixjam-video-temp");
    let output = dir.as_path().join("mix.mp4");
    let existing = dir.as_path().join(format!(
        ".mix.{}.mixjam-video-audio.wav",
        std::process::id()
    ));
    std::fs::write(&existing, b"keep me").unwrap();
    let pcm = Pcm {
        sample_rate: 48_000,
        channels: 1,
        samples: vec![0.0; 16],
    };

    let temp = write_temp_audio(&output, &pcm).unwrap();
    assert_ne!(temp, existing);
    assert_eq!(std::fs::read(&existing).unwrap(), b"keep me");
    assert!(temp.is_file());
    std::fs::remove_file(temp).unwrap();
}

#[test]
fn completed_staging_file_replaces_output_by_rename() {
    let dir = TestFolder::new("mixjam-video-publish");
    let output = dir.as_path().join("out.mp4");
    let staging = dir.as_path().join(".out.temporary.mp4");
    std::fs::write(&output, b"old complete video").unwrap();
    std::fs::write(&staging, b"new complete video").unwrap();

    complete_video_output(Ok(()), &staging, &output, true).unwrap();

    assert_eq!(std::fs::read(&output).unwrap(), b"new complete video");
    assert!(!staging.exists());
}

#[test]
fn new_video_publication_preserves_a_file_created_after_staging() {
    let dir = TestFolder::new("mixjam-video-publish-new");
    let output = dir.as_path().join("out.mp4");
    let staging = dir.as_path().join(".out.temporary.mp4");
    std::fs::write(&staging, b"new complete video").unwrap();
    std::fs::write(&output, b"other writer's video").unwrap();

    assert!(complete_video_output(Ok(()), &staging, &output, false).is_err());
    assert_eq!(std::fs::read(&output).unwrap(), b"other writer's video");
    assert!(!staging.exists());

    std::fs::remove_file(&output).unwrap();
    std::fs::write(&staging, b"new complete video").unwrap();
    complete_video_output(Ok(()), &staging, &output, false).unwrap();
    assert_eq!(std::fs::read(&output).unwrap(), b"new complete video");
    assert!(!staging.exists());
}

#[test]
fn failed_encode_discards_stage_and_preserves_existing_output() {
    let dir = TestFolder::new("mixjam-video-encode-error");
    let output = dir.as_path().join("out.mp4");
    let staging = dir.as_path().join(".out.temporary.mp4");
    std::fs::write(&output, b"old complete video").unwrap();
    std::fs::write(&staging, b"partial video").unwrap();

    assert!(complete_video_output(Err("ffmpeg failed".into()), &staging, &output, true).is_err());

    assert_eq!(std::fs::read(&output).unwrap(), b"old complete video");
    assert!(!staging.exists());
}

#[test]
fn preparation_cancellation_disconnects_the_plan_receiver_and_waits_for_cleanup() {
    let (plan_sender, receiver) = mpsc::sync_channel(0);
    let (release_worker, wait_for_release) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let worker_cancel = Arc::clone(&cancel);
    let mut prep = VideoExportPrep {
        receiver: Some(receiver),
        cancel,
        thread: Some(thread::spawn(move || {
            wait_for_release.recv().unwrap();
            assert!(worker_cancel.load(Ordering::Acquire));
            assert!(matches!(
                plan_sender.try_send(Err("Video export cancelled.".into())),
                Err(mpsc::TrySendError::Disconnected(_))
            ));
        })),
    };

    prep.request_cancel();
    assert!(!prep.poll_cancelled());
    assert!(prep.try_take().is_none());
    release_worker.send(()).unwrap();
    prep.thread.take().unwrap().join().unwrap();
    assert!(prep.poll_cancelled());
}

#[test]
fn cancelling_encoder_discards_stage_and_preserves_existing_output() {
    let dir = TestFolder::new("mixjam-video-discard");
    let output = dir.as_path().join("out.mp4");
    let staging = dir.as_path().join(".out.temporary.mp4");
    std::fs::write(&output, b"old complete video").unwrap();
    std::fs::write(&staging, b"partial video").unwrap();

    let (tx_full, _) = mpsc::sync_channel(1);
    let (_, rx_free) = mpsc::channel();
    let encoder = VideoEncoder {
        frame_bytes: 0,
        tx_full: Some(tx_full),
        rx_free,
        writer_error: Arc::new(Mutex::new(None)),
        writer: None,
        stderr: None,
        child: None,
        temp_wav: None,
        output: output.clone(),
        staging_output: staging.clone(),
        replace_existing: true,
        finished: false,
    };
    encoder.cancel();

    assert_eq!(std::fs::read(&output).unwrap(), b"old complete video");
    assert!(!staging.exists());
}

#[test]
fn analyze_pcm_frames_matches_duration_and_tracks_signal_energy() {
    let sr = 48_000_u32;
    let frames = sr as usize; // 1.0 second
    let mut samples = vec![0.0_f32; frames * 2];
    // Second half carries an 80 Hz bass tone.
    for i in (frames / 2)..frames {
        let s = (2.0 * std::f32::consts::PI * 80.0 * i as f32 / sr as f32).sin() * 0.6;
        samples[i * 2] = s;
        samples[i * 2 + 1] = s;
    }
    let pcm = Pcm {
        sample_rate: sr,
        channels: 2,
        samples,
    };
    let out = analyze_pcm_frames(&pcm, 60);
    assert_eq!(out.len(), 60);
    assert!(out[5].level < 0.01);
    assert!(out[50].level > 0.25);
    assert!(out[50].fast[0] > out[50].fast[3]);
}

#[test]
fn offline_song_end_uses_audio_duration_when_low_fps_rounds_up_a_frame() {
    let pcm = Pcm {
        sample_rate: 48_000,
        channels: 1,
        samples: vec![0.0; 4_800], // 0.1 seconds
    };

    // At 1 FPS the analyzer emits one frame, but that does not make the
    // 0.1-second source one second long.
    assert_eq!(analyze_pcm_frames(&pcm, 1).len(), 1);
    assert!((pcm_duration_bars(&pcm, 120.0) - 0.05).abs() < 1e-6);
}

#[test]
fn beat_clock_aligns_bar_boundaries_at_160_bpm() {
    // At 160 BPM, one bar is 1.5 seconds = 90 frames at 60 FPS.
    let sections = vec![
        Section {
            start_tick: 0,
            name: "Intro".into(),
        },
        Section {
            start_tick: TICKS_PER_BAR * 8,
            name: "Drop".into(),
        },
    ];
    let start = beat_at_frame(0, 60, 160.0, &sections);
    assert_eq!(start.bar_index, 0);
    assert_eq!(start.beat_phase, 0.0);
    assert_eq!(start.section_name.as_deref(), Some("Intro"));

    let bar8 = beat_at_frame(90 * 8, 60, 160.0, &sections);
    assert_eq!(bar8.bar_index, 8);
    assert!(bar8.bar_phase < 1e-4);
    assert_eq!(bar8.section_name.as_deref(), Some("Drop"));
}

#[test]
fn frame_buffers_hold_tightly_packed_nv12_at_all_supported_sizes() {
    for (width, height) in [(64, 64), (66, 70), (1920, 1080), (2560, 1440), (3840, 2160)] {
        let config = VideoExportConfig {
            output: PathBuf::from("output.mp4"),
            audio: None,
            width,
            height,
            fps: 60,
        };
        let luma = width * height;
        let chroma_pairs = (width / 2) * (height / 2);
        assert_eq!(config.frame_bytes(), (luma + 2 * chroma_pairs) as usize);
    }
}

#[test]
fn ffmpeg_consumes_nv12_directly_and_keeps_bt709_and_audio_on_both_encoders() {
    let cfg = VideoExportConfig {
        output: PathBuf::from("out.mp4"),
        audio: None,
        width: 2560,
        height: 1440,
        fps: 60,
    };
    for (hardware, codec, quality) in [(true, "h264_nvenc", "-cq"), (false, "libx264", "-crf")] {
        let args = ffmpeg_args(&cfg, Path::new("master.wav"), hardware);
        let args: Vec<_> = args.iter().map(|arg| arg.to_str().unwrap()).collect();
        let input = args.iter().position(|&arg| arg == "-i").unwrap();
        let has = |args: &[&str], pair: [&str; 2]| args.windows(2).any(|w| w == pair);
        assert!(has(&args[..input], ["-pixel_format", "nv12"]));
        assert!(has(&args[..input], ["-video_size", "2560x1440"]));
        assert!(has(&args[..input], ["-framerate", "60"]));
        assert!(!args.contains(&"-vf"));
        for pair in [
            ["-color_range", "tv"],
            ["-colorspace", "bt709"],
            ["-color_primaries", "bt709"],
            ["-color_trc", "bt709"],
        ] {
            assert!(has(&args[..input], pair) && has(&args[input..], pair));
        }
        for pair in [
            ["-c:v", codec],
            [quality, "16"],
            ["-maxrate", "60M"],
            ["-bufsize", "60M"],
            ["-c:a", "aac"],
            ["-b:a", "384k"],
            ["-ar", "48000"],
            ["-movflags", "+faststart"],
        ] {
            assert!(has(&args[input..], pair), "{pair:?}");
        }
        assert_eq!(args.last(), Some(&"out.mp4"));
    }
}

#[test]
fn nvenc_probe_checks_requested_resolution_frame_rate_and_nv12_format() {
    let cfg = VideoExportConfig {
        output: PathBuf::from("out.mp4"),
        audio: None,
        width: 3840,
        height: 2160,
        fps: 120,
    };
    let args = nvenc_probe_args(&cfg);
    let args: Vec<_> = args.iter().map(|arg| arg.to_str().unwrap()).collect();
    let has = |pair: [&str; 2]| args.windows(2).any(|w| w == pair);
    assert!(has(["-f", "lavfi"]));
    assert!(has(["-i", "color=c=black:s=3840x2160:r=120,format=nv12"]));
    assert!(has(["-frames:v", "1"]));
    assert!(has(["-c:v", "h264_nvenc"]));
    assert!(has(["-f", "null"]));
    assert_eq!(args.last(), Some(&"-"));
}

#[test]
fn dropping_prep_cancels_without_blocking_caller() {
    let (tx, _rx) = mpsc::channel();
    let (_hold_tx, hold_rx) = mpsc::channel::<()>();
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_flag = Arc::clone(&cancel);
    let started = std::time::Instant::now();
    let handle = thread::spawn(move || {
        let _ = hold_rx.recv_timeout(std::time::Duration::from_millis(500));
        let _ = tx;
    });
    let prep = VideoExportPrep {
        receiver: Some(_rx),
        cancel: cancel_flag,
        thread: Some(handle),
    };
    drop(prep);
    assert!(cancel.load(Ordering::Acquire));
    assert!(started.elapsed() < std::time::Duration::from_millis(200));
}

#[test]
fn shutting_down_prep_releases_the_worker_then_waits_for_cleanup() {
    let (plan_sender, plan_receiver) = mpsc::sync_channel(0);
    let (cleaned_sender, cleaned_receiver) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let worker_cancel = Arc::clone(&cancel);
    let mut prep = VideoExportPrep {
        receiver: Some(plan_receiver),
        cancel,
        thread: Some(thread::spawn(move || {
            assert!(plan_sender.send(Err("cancelled".into())).is_err());
            assert!(worker_cancel.load(Ordering::Acquire));
            cleaned_sender.send(()).unwrap();
        })),
    };
    prep.cancel_and_wait();
    assert!(cleaned_receiver.try_recv().is_ok());
}
