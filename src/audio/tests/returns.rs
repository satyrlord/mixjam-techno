use super::*;

#[test]
fn a_short_keyed_song_exports_through_the_fx_tail() {
    let mut editor = crate::engine::Editor::new(Project::default());
    editor.place(1, 0, 0, 1).unwrap();
    let mut project = editor.project().clone();
    project.tracks[0].sends[0] = 1.0;
    project.fx.buses[0].module = crate::fx::Module::EchoformDelay(crate::fx::Echoform::default());
    project.master.bus_compressor.on = true;
    project.master.bus_compressor.key = 1;
    project.master.bus_compressor.threshold = -30.0;
    project.master.bus_compressor.attack = 0.1;
    let mix = mix_with_samples(&project, &HashMap::from([(1, steady(1024))])).unwrap();
    assert!(mix.frames() < Mix::TAIL_BLOCK);
    let rendered = mix.to_pcm(&project.master, &project.fx).unwrap();
    assert!(rendered.frames() > mix.frames());
    assert!(
        rendered.samples[mix.frames() as usize * 2..]
            .iter()
            .any(|&s| s != 0.0)
    );

    let dry = mix.to_pcm(&project.master, &FxBuses::default()).unwrap();
    project.fx.buses[0].return_level = 0.0;
    let compensated = mix.to_pcm(&project.master, &project.fx).unwrap();
    assert_eq!(&compensated.samples[..dry.samples.len()], &dry.samples);
}

#[test]
fn playback_and_export_stop_at_the_same_tail_limit() {
    let mut project = song();
    project.clips[0].start_tick = 0;
    project.clips[0].offset_frames = 0;
    project.tracks[0].sends[0] = 1.0;
    project.fx.buses[0].module = crate::fx::Module::EchoformDelay(crate::fx::Echoform {
        mode: crate::fx::TimeMode::Free,
        time_ms_l: 10.0,
        time_ms_r: 10.0,
        feedback: 110.0,
        character: crate::fx::DelayCharacter::Digital,
        mod_depth: 0.0,
        duck_amount: 0.0,
        ..crate::fx::Echoform::default()
    });
    let samples = HashMap::from([(
        5,
        Pcm {
            sample_rate: 44_100,
            channels: 1,
            samples: (0..4410).map(|i| (i as f32 * 0.05).sin() * 0.5).collect(),
        },
    )]);
    let mix = Arc::new(mix_with_samples(&project, &samples).unwrap());
    let exported = mix.to_pcm(&project.master, &project.fx).unwrap();
    let control = MasterControl::new(&project.master);
    control.set_returns(&project.fx);
    let mix: Arc<dyn Frames> = mix;
    let played: Vec<_> = PlaybackSource::new(mix.clone(), 0, None, Some(control)).collect();
    assert_eq!(played.len(), exported.samples.len());
    assert!(
        rms_db_delta(&played, &exported.samples).abs() <= 0.5,
        "playback RMS drifted {:.2} dB from export",
        rms_db_delta(&played, &exported.samples)
    );
    let control_small = MasterControl::new(&project.master);
    control_small.set_returns(&project.fx);
    let played_small: Vec<_> =
        PlaybackSource::with_block(mix, 0, None, Some(control_small), 100).collect();
    assert_eq!(played, played_small);
}

#[test]
fn zero_level_returns_have_identical_playback_and_export_duration() {
    let mut project = song();
    project.clips[0].start_tick = 0;
    project.clips[0].offset_frames = 0;
    project.tracks[0].sends[0] = 1.0;
    project.fx.buses[0].return_level = 0.0;
    project.fx.buses[0].module = crate::fx::Module::EchoformDelay(crate::fx::Echoform {
        feedback: 0.0,
        mod_depth: 0.0,
        ..crate::fx::Echoform::default()
    });
    let samples = HashMap::from([(
        5,
        Pcm {
            sample_rate: 44_100,
            channels: 1,
            samples: vec![0.5; 100],
        },
    )]);
    let mix = Arc::new(mix_with_samples(&project, &samples).unwrap());
    let exported = mix.to_pcm(&project.master, &project.fx).unwrap();
    let control = MasterControl::new(&project.master);
    control.set_returns(&project.fx);
    let played: Vec<_> = PlaybackSource::new(mix, 0, None, Some(control)).collect();
    assert_eq!(played.len(), exported.samples.len());
    assert!(played == exported.samples);
}

/// A one-bar song at 140 BPM: a 0.1 s tone on track 1 that sends to a
/// half-second echo on FX 1, whose Return knob is at `level` and whose
/// return lane is `lane`. The bus's safety limiter is off, so the return
/// is linear.
fn thrown_song(level: f32, lane: &[(u32, f32)]) -> (Project, HashMap<u32, Pcm>) {
    let source = Pcm {
        sample_rate: 44_100,
        channels: 1,
        samples: (0..4410).map(|i| ((i as f32) * 0.05).sin() * 0.5).collect(),
    };
    let mut editor = crate::engine::Editor::new(Project::default());
    editor.place(1, 0, 0, 256).unwrap();
    let mut project = editor.project().clone();
    project.fx.buses[0].module = crate::fx::Module::EchoformDelay(crate::fx::Echoform {
        mode: crate::fx::TimeMode::Free,
        time_ms_l: 500.0,
        time_ms_r: 500.0,
        feedback: 40.0,
        duck_amount: 0.0,
        ..crate::fx::Echoform::default()
    });
    project.fx.buses[0].return_level = level;
    project.fx.buses[0].limiter = false;
    project.tracks[0].sends[0] = 0.8;
    project.return_automation[0] = lane
        .iter()
        .map(|&(tick, value)| crate::automation::Point { tick, value })
        .collect();
    (project, HashMap::from([(1, source)]))
}

#[test]
fn return_automation_wraps_with_the_playback_loop() {
    let (mut project, samples) = thrown_song(1.0, &[]);
    let frames_per_tick = project.frames_per_tick(Mix::SAMPLE_RATE);
    let frame = |tick: u32| (f64::from(tick) * frames_per_tick).round() as u64;
    let region = [frame(80), frame(155)];
    let render = |project: &Project| {
        let control = MasterControl::new(&project.master);
        control.set_returns(&project.fx);
        let mix: Arc<dyn Frames> = Arc::new(mix_with_samples(project, &samples).unwrap());
        PlaybackSource::new(mix, 0, Some(region), Some(control))
            .take((region[1] as usize + 200) * 2)
            .collect::<Vec<_>>()
    };
    let full = render(&project);
    project.return_automation[0] = [(80, 0.0), (81, 0.0), (154, 1.0), (155, 1.0)]
        .map(|(tick, value)| crate::automation::Point { tick, value })
        .to_vec();
    let automated = render(&project);
    let after_wrap = region[1] as usize * 2;
    let full = &full[after_wrap..after_wrap + 400];
    let automated = &automated[after_wrap..after_wrap + 400];
    assert!(full.iter().any(|sample| sample.abs() > 1e-4));
    assert!(automated.iter().all(|sample| sample.abs() < 1e-7));
}

#[test]
fn a_return_lane_replaces_the_return_knob() {
    let (project, samples) = thrown_song(0.5, &[]);
    let knob = render_with_samples(&project, &samples).unwrap();
    // A lane held at the knob's value sounds exactly like the knob, so
    // the knob's own value no longer counts.
    for level in [0.0, 1.0] {
        let (project, samples) = thrown_song(level, &[(0, 0.5)]);
        assert_eq!(
            render_with_samples(&project, &samples).unwrap().samples,
            knob.samples
        );
    }
    let (silent, samples) = thrown_song(0.0, &[]);
    let silent = render_with_samples(&silent, &samples).unwrap();
    assert_ne!(silent.samples, knob.samples);
}

#[test]
fn a_return_lane_glides_at_every_frame_without_steps() {
    // The first echo arrives at 0.5 s, tick 74.7 at 140 BPM, and lasts
    // 0.1 s. The lane rises from silence to full over ticks 70 to 90.
    let lane = [(70, 0.0), (90, 1.0)];
    let (project, samples) = thrown_song(1.0, &lane);
    let moving = render_with_samples(&project, &samples).unwrap().samples;
    let (dry, samples) = thrown_song(0.0, &[]);
    let dry = render_with_samples(&dry, &samples).unwrap().samples;
    let (full, samples) = thrown_song(1.0, &[]);
    let full = render_with_samples(&full, &samples).unwrap().samples;
    let frames_per_tick = project.frames_per_tick(Mix::SAMPLE_RATE);
    let points = lane.map(|(tick, value)| crate::automation::Point { tick, value });
    let (first, last) = (
        (70.0 * frames_per_tick) as usize,
        (90.0 * frames_per_tick) as usize,
    );
    let mut checked = 0;
    for at in first..last {
        // The return is the full one scaled by the lane at this very
        // frame, a straight line from frame to frame.
        let gain = crate::automation::value_at(&points, at as f64 / frames_per_tick).unwrap();
        let wet = full[at * 2] - dry[at * 2];
        let got = moving[at * 2] - dry[at * 2];
        assert!(
            (got - wet * gain).abs() < 2e-3 * (1.0 + wet.abs()),
            "frame {at}"
        );
        if wet.abs() > 0.05 {
            assert!((got / wet - gain).abs() < 0.02, "frame {at}: {}", got / wet);
            checked += 1;
        }
    }
    assert!(checked > 1000, "{checked}");
    // Within one block of 256 frames the gain still rises at each frame.
    let block = (80.0 * frames_per_tick) as usize;
    let ratios: Vec<f32> = (block..block + 256)
        .filter(|at| (full[at * 2] - dry[at * 2]).abs() > 0.1)
        .map(|at| (moving[at * 2] - dry[at * 2]) / (full[at * 2] - dry[at * 2]))
        .collect();
    assert!(ratios.len() > 20);
    assert!(ratios.first().unwrap() < ratios.last().unwrap());
}

#[test]
fn a_return_throw_rings_an_echo_tail_after_the_dry_sound_stops() {
    // The return is shut, then thrown to 200% from the end of the tone's
    // bar onward, after the tone itself has stopped.
    let throw = [(200, 0.0), (240, 2.0)];
    let (project, samples) = thrown_song(0.0, &throw);
    let thrown = render_with_samples(&project, &samples).unwrap().samples;
    let (shut, samples) = thrown_song(0.0, &[]);
    let shut = render_with_samples(&shut, &samples).unwrap().samples;
    let (open, samples) = thrown_song(1.0, &[]);
    let open = render_with_samples(&open, &samples).unwrap().samples;
    let frames_per_tick = project.frames_per_tick(Mix::SAMPLE_RATE);
    let after = (240.0 * frames_per_tick) as usize;
    let rms = |samples: &[f32]| -> f64 {
        let tail = &samples[after * 2..];
        (tail.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / tail.len() as f64).sqrt()
    };
    // The dry tone has long stopped: the shut return leaves silence.
    assert_eq!(rms(&shut), 0.0);
    // The throw rings on as an echo tail, twice the full return.
    assert!(rms(&thrown) > 1e-3, "{}", rms(&thrown));
    let ratio = rms(&thrown) / rms(&open);
    assert!((ratio - 2.0).abs() < 0.01, "{ratio}");
    assert!(thrown.len() > 2 * (after + 44_100), "the tail lasts");
}

#[test]
fn a_return_lane_plays_and_exports_alike_through_the_tail() {
    // The lane keeps moving past the song's end, into the tail.
    let (project, samples) = thrown_song(1.0, &[(0, 1.0), (256, 0.2), (700, 1.5)]);
    let exported = render_with_samples(&project, &samples).unwrap();
    let control = MasterControl::new(&project.master);
    control.set_returns(&project.fx);
    let mix: Arc<dyn Frames> = Arc::new(mix_with_samples(&project, &samples).unwrap());
    let played: Vec<f32> = PlaybackSource::new(mix.clone(), 0, None, Some(control)).collect();
    assert_eq!(played.len(), exported.samples.len());
    assert!(
        rms_db_delta(&played, &exported.samples).abs() <= 0.5,
        "live vs offline RMS delta {:.2} dB",
        rms_db_delta(&played, &exported.samples)
    );
    let control_small = MasterControl::new(&project.master);
    control_small.set_returns(&project.fx);
    let played_small: Vec<f32> =
        PlaybackSource::with_block(mix, 0, None, Some(control_small), 100).collect();
    assert_eq!(played, played_small);
    let (still, samples) = thrown_song(1.0, &[(0, 1.0), (256, 0.2)]);
    assert_ne!(
        render_with_samples(&still, &samples).unwrap().samples,
        exported.samples
    );
}

#[test]
fn sends_feed_the_fx_buses_whose_tails_ring_past_the_song_in_export_and_playback() {
    let source = Pcm {
        sample_rate: 44_100,
        channels: 1,
        samples: (0..4410).map(|i| ((i as f32) * 0.05).sin() * 0.5).collect(),
    };
    let mut editor = crate::engine::Editor::new(Project::default());
    editor.place(1, 0, 0, 256).unwrap();
    let mut project = editor.project().clone();
    let samples = HashMap::from([(1, source)]);
    let dry = render_with_samples(&project, &samples).unwrap();
    // A bus with an effect but no sends changes nothing.
    project.fx.buses[0].module = crate::fx::Module::EchoformDelay(crate::fx::Echoform {
        mode: crate::fx::TimeMode::Free,
        time_ms_l: 500.0,
        time_ms_r: 500.0,
        feedback: 40.0,
        duck_amount: 0.0,
        ..crate::fx::Echoform::default()
    });
    assert_eq!(
        render_with_samples(&project, &samples).unwrap().samples,
        dry.samples
    );
    project.tracks[0].sends[0] = 0.8;
    let wet = render_with_samples(&project, &samples).unwrap();
    // The song is one bar at 140 BPM; the echoes ring on after it.
    assert!(wet.samples.len() > dry.samples.len() + 44_100);
    let echo = &wet.samples[2 * 22_050..2 * 26_460];
    assert!(
        echo.iter().any(|v| v.abs() > 0.05),
        "the first echo is half a second in"
    );
    let end = &wet.samples[wet.samples.len() - 2048..];
    assert!(
        end.iter().all(|v| v.abs() < 1e-3),
        "the tail dies out before the end"
    );

    let control = MasterControl::new(&project.master);
    control.set_returns(&project.fx);
    let mix: Arc<dyn Frames> = Arc::new(mix_with_samples(&project, &samples).unwrap());
    let played: Vec<f32> = PlaybackSource::new(mix, 0, None, Some(control)).collect();
    assert_eq!(played.len(), wet.samples.len());
    assert!(
        played[2 * 22_050..2 * 26_460]
            .iter()
            .any(|v| v.abs() > 0.05)
    );
    assert!(played[played.len() - 2048..].iter().all(|v| v.abs() < 1e-3));
    assert!(
        rms_db_delta(&played, &wet.samples).abs() <= 0.5,
        "live vs offline RMS delta {:.2} dB",
        rms_db_delta(&played, &wet.samples)
    );
}

#[test]
fn four_live_fx_buses_run_without_heap_allocations_across_256_frame_blocks() {
    let control = MasterControl::new(&crate::master::MasterChain::default());
    control.set_returns(&four_bus_load());
    let mut processor = crate::fx::ReturnsProcessor::live(control, 128.0);
    let mut block = vec![0.1_f32; 256 * 2];
    let mut sends = vec![0.0_f32; 256 * 2 * crate::fx::BUSES];
    for i in 0..256 {
        let s = 0.25 * (i as f32 * 0.1).sin();
        for bus in 0..crate::fx::BUSES {
            let at = i * 2 * crate::fx::BUSES + bus * 2;
            sends[at] = s;
            sends[at + 1] = s;
        }
    }
    let use_count = crate::audio::flight::tests::heap_use(|| {
        for _ in 0..10 {
            block.fill(0.1);
            processor.process(&mut block, Some(&sends));
        }
    });
    assert_eq!(use_count.allocations, 0);
    assert_eq!(use_count.frees, 0);
}

/// Four active buses: a foldback drive, the default delay, and two
/// reverbs with the shimmer on.
fn four_bus_load() -> FxBuses {
    let mut fx = FxBuses::default();
    fx.buses[0].module = crate::fx::Module::EmberformDrive(crate::fx::Emberform {
        shape: crate::fx::DistortionShape::Foldback,
        drive_db: 18.0,
        ..crate::fx::Emberform::default()
    });
    fx.buses[1].module = crate::fx::Module::EchoformDelay(crate::fx::Echoform::default());
    let shimmering = crate::fx::Module::AetherformReverb(crate::fx::Aetherform {
        shimmer_enabled: true,
        bass_mult: 1.25,
        treble_mult: 0.7,
        ..crate::fx::Aetherform::default()
    });
    fx.buses[2].module = shimmering;
    fx.buses[3].module = shimmering;
    fx
}

/// Time the return stage alone, with all four buses active.
#[test]
#[ignore = "timing needs a release build and a quiet machine"]
fn live_four_bus_p99_block_budget_benchmark() {
    use crate::audio::realtime_bench::{cycles_per_ms, percentile, thread_cycles};

    const FRAMES: usize = 256;
    const BLOCKS: usize = 1000;
    let control = MasterControl::new(&crate::master::MasterChain::default());
    control.set_returns(&four_bus_load());
    let mut processor = crate::fx::ReturnsProcessor::live(control, 128.0);
    let mut block = [0.1_f32; FRAMES * 2];
    let sends: Vec<f32> = (0..FRAMES * crate::fx::BUSES)
        .flat_map(|slot| {
            let x = 0.25 * ((slot / crate::fx::BUSES) as f32 * 0.1).sin();
            [x, x]
        })
        .collect();
    let cycles_per_ms = cycles_per_ms();
    assert!(
        cycles_per_ms > 0.0,
        "This benchmark needs a thread cycle counter."
    );
    let mut wall_ms = Vec::with_capacity(BLOCKS);
    let mut cpu_ms = Vec::with_capacity(BLOCKS);
    for n in 0..64 + BLOCKS {
        block.fill(0.1);
        let (start, cycles) = (std::time::Instant::now(), thread_cycles());
        processor.process(&mut block, Some(&sends));
        std::hint::black_box(&block);
        if n >= 64 {
            let elapsed = start.elapsed();
            cpu_ms.push((thread_cycles() - cycles) as f64 / cycles_per_ms);
            wall_ms.push(elapsed.as_secs_f64() * 1000.0);
        }
    }
    wall_ms.sort_by(f64::total_cmp);
    let rate = Mix::SAMPLE_RATE;
    let cadence = FRAMES as f64 * 1000.0 / f64::from(rate);
    let mean = wall_ms.iter().sum::<f64>() / BLOCKS as f64;
    let p99 = wall_ms[BLOCKS * 99 / 100 - 1];
    let max = wall_ms[BLOCKS - 1];
    let cpu_p99 = percentile(&mut cpu_ms, 0.99);
    let late = wall_ms.iter().filter(|&&ms| ms > cadence).count();
    println!(
        "FX returns only, {rate} Hz, {FRAMES} frames, {BLOCKS} blocks. \
         Wall time: mean {mean:.3} ms, p99 {p99:.3} ms, max {max:.3} ms. \
         Estimated thread CPU p99 {cpu_p99:.3} ms. \
         {late} blocks over the {cadence:.3} ms block duration."
    );
    if !cfg!(debug_assertions) {
        assert!(
            p99 <= 1.0 && cpu_p99 <= 1.0,
            "FX p99 exceeded 1.0 ms: wall {p99:.3} ms, estimated thread CPU {cpu_p99:.3} ms"
        );
    }
}
