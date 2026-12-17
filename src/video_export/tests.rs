use super::encoder::complete_video_output;
use super::*;
use crate::test_folder::TestFolder;
use std::sync::{Mutex, mpsc};

#[test]
fn config_validation_rejects_odd_sizes_and_bad_fps() {
    let dir = TestFolder::new("mixjam-video-cfg");
    let output = dir.as_path().join("out.mp4");
    let ok = VideoExportConfig {
        output: output.clone(),
        audio: None,
        width: 2560,
        height: 1440,
        fps: 60,
    };
    assert_eq!(ok.validate(), Ok(()));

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
    let future = BandFeatures {
        level: 0.75,
        ..BandFeatures::default()
    };
    let timeline = vec![(ANALYZE_CHUNK_FRAMES as u64, future)];
    let frames = sample_timeline(&timeline, 7, 48_000, 60);
    assert_eq!(frames[0].level, 0.0);
    assert_eq!(frames[1].level, 0.0);
    assert_eq!(frames[6].level, 0.75);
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
fn ffmpeg_args_sets_bt709_and_codec_flags() {
    let cfg = VideoExportConfig {
        output: PathBuf::from("out.mp4"),
        audio: None,
        width: 2560,
        height: 1440,
        fps: 60,
    };
    let nv = ffmpeg_args(&cfg, Path::new("master.wav"), true);
    let nv_str: Vec<String> = nv
        .iter()
        .map(|s| s.to_string_lossy().into_owned())
        .collect();
    assert!(nv_str.contains(&"h264_nvenc".to_string()));
    assert!(nv_str.contains(&"2560x1440".to_string()));
    assert!(nv_str.contains(&"bt709".to_string()));
    assert!(nv_str.contains(&"+faststart".to_string()));
    assert_eq!(nv_str.last().map(String::as_str), Some("out.mp4"));

    let sw = ffmpeg_args(&cfg, Path::new("master.wav"), false);
    let sw_str: Vec<String> = sw
        .iter()
        .map(|s| s.to_string_lossy().into_owned())
        .collect();
    assert!(sw_str.contains(&"libx264".to_string()));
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
