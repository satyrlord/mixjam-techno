//! The device side of returning from Editor to Player with a loop enabled.
use super::*;
use crate::{
    engine::TICKS_PER_BEAT,
    fx::{Echoform, Module, TimeMode},
};

const SECONDS: u64 = 2;
const CALLBACKS: usize = SECONDS as usize * 100;
const DRIVES: usize = 8;

fn fixture() -> (Project, Arc<Mix>) {
    let (mut project, samples) = options_fixture(64, DRIVES, true);
    for (index, track) in project.tracks.iter_mut().enumerate() {
        track.sends[index % crate::fx::BUSES] = 0.4;
        track.pan = (index % 9) as f32 * 0.2 - 0.8;
        track.eq.low_db = 2.0;
        track.compressor.threshold = -36.0;
    }
    project.fx.buses[0].module = Module::EchoformDelay(Echoform::default());
    project.fx.buses[1].module = Module::AetherformReverb(Default::default());
    project.fx.buses[2].module = Module::EmberformDrive(Default::default());
    project.fx.buses[3].module = Module::EchoformDelay(Echoform {
        mode: TimeMode::Free,
        time_ms_l: 120.0,
        time_ms_r: 180.0,
        ..Default::default()
    });
    let mix = mix_with_samples_quality(&project, &samples, PlaybackQuality::FULL).unwrap();
    assert!(mix.fed.into_iter().all(|fed| fed));
    (project, Arc::new(mix))
}

fn run(
    project: &Project,
    mix: &Arc<Mix>,
    rate: u32,
    cycles: f64,
    release: Option<usize>,
    wraps: u64,
) -> Vec<f32> {
    // At 140 BPM a beat takes about 429 ms. Start on bar 6 with every lane
    // playing. Both requests are far from the next wrap, even with read-ahead.
    let beat =
        (project.frames_per_tick(Mix::SAMPLE_RATE) * f64::from(TICKS_PER_BEAT)).round() as u64;
    let first = 20 * beat;
    let region = release.map(|_| [first, first + beat]);
    let master = control(project);
    let source = PlaybackSource::new(mix.clone(), first, region, Some(master.clone()));
    let lead = source.lead as u64;
    let frames = rate as usize / 100;
    let mut device = Device::new(rate, frames, cycles);
    let playback = device.play(source, None);
    let cursor = playback.cursor();
    let mut pcm = Vec::with_capacity(CALLBACKS * frames * 2);
    let mut times = Times {
        wall: Vec::with_capacity(CALLBACKS),
        cpu: Vec::with_capacity(CALLBACKS),
    };
    for callback in 0..CALLBACKS {
        if release == Some(callback) {
            playback.release_loop();
        }
        device.callback(&mut times);
        pcm.extend_from_slice(&device.buffer);
    }
    let label = match release {
        None => "unlooped reference".to_owned(),
        Some(at) => format!("release at {} ms after {wraps} wraps", at * 10),
    };
    times.report(
        &format!("{rate} Hz, {frames} frames, {label}"),
        SECONDS as f64,
    );
    let missed: Vec<_> = times
        .wall
        .iter()
        .enumerate()
        .filter_map(|(index, &ms)| (ms > PERIOD_MS).then_some(index))
        .collect();
    println!(
        "  first callback {:.3} ms, over-budget indices (zero based) {missed:?}",
        times.wall[0]
    );
    if let Some(index) = release {
        println!("  release callback {:.3} ms", times.wall[index]);
    }
    assert!(playback.is_playing());
    assert!(pcm.iter().all(|value| value.is_finite()));
    // The test signal is sustained. Checking only the cursor would miss a
    // silent tail from a voice that stopped mixing when its loop ended.
    for (index, block) in pcm.chunks_exact(2 * frames).enumerate() {
        assert!(
            block.iter().any(|value| value.abs() > 0.001),
            "{label} went silent in callback {index}"
        );
    }
    if release.is_some() {
        assert_eq!(cursor.loop_exit(), first + (wraps + 1) * beat);
    }
    // Resampling may hold one extra source frame. Verify the actual rendered
    // song position independently using the end of track 1's last DSP block.
    let played = cursor.played_frames();
    assert!(played.abs_diff(SECONDS * u64::from(Mix::SAMPLE_RATE)) <= 1);
    let expected = first + played + lead - wraps * beat;
    let (_, rendered) = master.kept_compressor(0).unwrap();
    assert!((expected..expected + PlaybackSource::BLOCK_FRAMES as u64).contains(&rendered));
    pcm
}

#[test]
#[ignore = "release benchmark; use a quiet machine"]
fn mode_switch_audio_bench() {
    let (project, mix) = fixture();
    let cycles = cycles_per_ms();
    SYSTEM_PRIORITY.with(|system| system.set(true));
    println!("64 tracks, {DRIVES} Drives, 4 FX buses, heavy master, full quality, 10 ms callbacks");
    for rate in [44_100, 48_000] {
        let reference = run(&project, &mix, rate, cycles, None, 0);
        let early = run(&project, &mix, rate, cycles, Some(20), 0);
        let late = run(&project, &mix, rate, cycles, Some(110), 2);
        // Every pass starts a fresh device voice and independent DSP state.
        // Releasing before the first wrap must yield exactly the same samples.
        let mismatch = reference.iter().zip(&early).position(|(a, b)| a != b);
        assert_eq!(mismatch, None, "{rate} Hz: first differing sample");
        assert!(reference != late, "The late pass did not loop");
        println!(
            "{rate} Hz: {} stereo frames matched and late exit verified",
            early.len() / 2
        );
    }
    if let Some(failure) = priority_failure() {
        println!("{failure}");
    }
}
