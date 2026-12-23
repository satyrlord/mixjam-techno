//! The samples of every render path, pinned by digest: export, export
//! without the buses, the stems, and playback in its block sizes, from a
//! later start, through a loop, and of decoded audio. A refactor of the
//! block schedule must keep each digest. A change that means to change the
//! sound updates them.
use super::*;

/// FNV-1a over the bits of each sample, seeded with the count.
fn digest(samples: &[f32]) -> u64 {
    samples.iter().fold(
        0xcbf2_9ce4_8422_2325 ^ samples.len() as u64,
        |hash, sample| (hash ^ u64::from(sample.to_bits())).wrapping_mul(0x0100_0000_01b3),
    )
}

/// The busy song with a drive on the key track of track 1's ducker. With
/// `later_ducker`, track 3 ducks instead of track 1, so the first stem does
/// not duck but still measures the master pedals' key.
fn fixture(later_ducker: bool) -> (Project, HashMap<u32, Pcm>) {
    let (mut project, samples) = super::playback::busy_song();
    // Keep the reference song's mastering independent of new song defaults.
    project.master.limiter.gain = 4.0;
    project.tracks[1].drive = crate::drive::Drive {
        on: true,
        amount: 18.0,
        mix: 80.0,
        ..Default::default()
    };
    if later_ducker {
        project.tracks[2].ducker = project.tracks[0].ducker;
        project.tracks[2].ducker.key = 1;
        project.tracks[0].ducker.on = false;
    }
    (project, samples)
}

/// Live playback from `start` in blocks of `block` frames, until it ends
/// or `limit` samples have played.
fn play(
    mix: &Arc<Mix>,
    project: &Project,
    start: u64,
    loop_region: Option<[u64; 2]>,
    block: usize,
    limit: usize,
) -> Vec<f32> {
    let control = MasterControl::new(&project.master);
    control.set_returns(&project.fx);
    control.set_levels(project);
    let audio: Arc<dyn Frames> = mix.clone();
    PlaybackSource::with_block(audio, start, loop_region, Some(control), block)
        .take(limit)
        .collect()
}

/// Each part of the stems, whole.
fn stems(mix: &Mix, fx: &FxBuses) -> Vec<Vec<f32>> {
    let tracks = mix.sounding_tracks();
    let buses = mix.returning_buses(fx);
    let mut parts = vec![Vec::new(); tracks.len() + buses.len()];
    mix.render_stems(fx, &tracks, &buses, |index, block| {
        parts[index].extend_from_slice(block);
        Ok(())
    })
    .unwrap();
    parts
}

fn stems_sum_exact(mix: &Mix, project: &Project) {
    let parts = stems(mix, &project.fx);
    let raw_export = mix
        .to_pcm(&MasterChain::default(), &project.fx)
        .unwrap()
        .samples;
    let len = parts[0].len();
    assert_eq!(len, raw_export.len(), "stems length vs raw export");
    let mut sum = vec![0.0_f32; len];
    for part in &parts {
        assert_eq!(part.len(), len);
        for (dst, src) in sum.iter_mut().zip(part) {
            *dst += *src;
        }
    }
    let max_diff = sum
        .iter()
        .zip(&raw_export)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        max_diff <= 1e-5,
        "stems sum diverged from raw export by {max_diff}"
    );
}

fn check_live_offline_parity(played: &[f32], exported: &[f32]) {
    let n = played.len().min(exported.len());
    let delta_db = rms_db_delta(played, exported);
    assert!(
        delta_db.abs() <= 0.5,
        "Live vs Offline RMS delta {delta_db:.2} dB > 0.5 dB"
    );
    // Transient/onset alignment within <= 2 samples via short-lag cross-correlation.
    let window = (n / 2).min(4096);
    let best_lag = (-4_isize..=4)
        .max_by(|&a, &b| {
            let corr = |lag: isize| -> f64 {
                (8..window - 8)
                    .map(|i| {
                        let j = (i as isize + lag) as usize;
                        f64::from(played[i * 2]) * f64::from(exported[j * 2])
                    })
                    .sum()
            };
            corr(a).total_cmp(&corr(b))
        })
        .unwrap();
    assert!(best_lag.abs() <= 2, "transient skew {best_lag} > 2 samples");
}

fn digests() -> Vec<(String, u64)> {
    let mut digests = Vec::new();
    let mut add = |name: String, samples: &[f32]| digests.push((name, digest(samples)));
    for later_ducker in [false, true] {
        let (project, samples) = fixture(later_ducker);
        let mix = Arc::new(mix_with_samples(&project, &samples).unwrap());
        let live = Arc::new(
            mix_with_samples_quality(
                &project,
                &samples,
                crate::playback_quality::PlaybackQuality::FULL,
            )
            .unwrap(),
        );
        let name = |path: &str| format!("{path}, later ducker {later_ducker}");
        // The pedals delay the sound, and the buses ring on after the song.
        assert!(project.master.latency() > 0);
        let exported = mix.to_pcm(&project.master, &project.fx).unwrap().samples;
        assert!(exported.len() / 2 > mix.frames() as usize + 8 * Mix::TAIL_BLOCK as usize);
        add(name("export"), &exported);
        stems_sum_exact(&mix, &project);
        let silent = FxBuses::default();
        assert!(!silent.is_active());
        let dry = mix.to_pcm(&project.master, &silent).unwrap().samples;
        assert_eq!(dry.len(), mix.frames() as usize * 2);
        add(name("export without buses"), &dry);
        for (index, part) in stems(&mix, &project.fx).iter().enumerate() {
            add(name(&format!("stem {index}")), part);
        }
        let mut live_ref: Option<Vec<f32>> = None;
        for block in [PlaybackSource::BLOCK_FRAMES, 100] {
            let played = play(&live, &project, 0, None, block, usize::MAX);
            if let Some(first) = &live_ref {
                assert_eq!(&played, first, "{block}-frame live playback drifted");
            } else {
                check_live_offline_parity(&played, &exported);
                live_ref = Some(played.clone());
            }
            add(name(&format!("playback in {block}-frame blocks")), &played);
        }
        add(
            name("playback from a later start"),
            &play(&live, &project, 20_000, None, 256, usize::MAX),
        );
        add(
            name("playback through a loop"),
            &play(
                &live,
                &project,
                30_000,
                Some([10_000, 40_000]),
                256,
                200_000,
            ),
        );
        let mut read = vec![0.0; (mix.frames() as usize + 100) * 2];
        mix.read(0, &mut read);
        add(name("read"), &read);
    }
    // Decoded audio: through the board without buses, and alone.
    let (project, _) = fixture(false);
    let decoded: Arc<dyn Frames> = Arc::new(stereo(
        |i| (i as f32 * 0.01).sin() * 0.9,
        |i| (i as f32 * 0.017).cos() * 0.9,
    ));
    let boarded: Vec<f32> = PlaybackSource::with_block(
        Arc::clone(&decoded),
        0,
        None,
        Some(MasterControl::new(&project.master)),
        256,
    )
    .collect();
    add("decoded audio through the board".into(), &boarded);
    let alone: Vec<f32> = PlaybackSource::new(decoded, 0, None, None).collect();
    add("decoded audio alone".into(), &alone);
    digests
}

#[test]
fn every_render_path_keeps_its_samples() {
    let actual = digests();
    let expected: &[(&str, u64)] = &[
        ("export, later ducker false", 0x7135e5b772f42b23),
        (
            "export without buses, later ducker false",
            0xd6dcc8822e29e7bf,
        ),
        ("stem 0, later ducker false", 0x529f0a7d0f9eaead),
        ("stem 1, later ducker false", 0x39b5a870a0a862e5),
        ("stem 2, later ducker false", 0xbaf9536bb7dfac91),
        ("stem 3, later ducker false", 0x2e93ff705fcd6cc2),
        ("stem 4, later ducker false", 0x6921f7a04a14fa77),
        (
            "playback in 256-frame blocks, later ducker false",
            0xa784d5ae6f2d5251,
        ),
        (
            "playback in 100-frame blocks, later ducker false",
            0xa784d5ae6f2d5251,
        ),
        (
            "playback from a later start, later ducker false",
            0xf9358908d769789a,
        ),
        (
            "playback through a loop, later ducker false",
            0xb40a60850e374c26,
        ),
        ("read, later ducker false", 0xffce29dc6da5bf87),
        ("export, later ducker true", 0x9ad008baf1a759c4),
        (
            "export without buses, later ducker true",
            0x4aa818080a0af671,
        ),
        ("stem 0, later ducker true", 0xb36955a2b8f24b03),
        ("stem 1, later ducker true", 0x01fa83dc8fcbfae5),
        ("stem 2, later ducker true", 0x3e84f8e888b8756d),
        ("stem 3, later ducker true", 0xbef603809f2f9693),
        ("stem 4, later ducker true", 0xf048468a6b60d277),
        (
            "playback in 256-frame blocks, later ducker true",
            0x0d0dca6ed667531d,
        ),
        (
            "playback in 100-frame blocks, later ducker true",
            0x0d0dca6ed667531d,
        ),
        (
            "playback from a later start, later ducker true",
            0x8601ec7f8beb5461,
        ),
        (
            "playback through a loop, later ducker true",
            0xf097c6bb97284d0e,
        ),
        ("read, later ducker true", 0x8860da1bb3fa43ad),
        ("decoded audio through the board", 0xf70603c6afdbde4c),
        ("decoded audio alone", 0x91a1607d612e209f),
    ];
    let listed: String = actual
        .iter()
        .map(|(name, digest)| format!("(\"{name}\", {digest:#018x}),\n"))
        .collect();
    assert_eq!(
        actual.len(),
        expected.len(),
        "the digests are now:\n{listed}"
    );
    for ((name, digest), (expected_name, expected_digest)) in actual.iter().zip(expected) {
        assert_eq!(name, expected_name);
        assert_eq!(
            digest, expected_digest,
            "{name} changed; the digests are now:\n{listed}"
        );
    }
}

/// The export runs its stages on threads. In one pass after the other, in
/// other blocks, they give the same samples: with a drive, a delay, and a
/// shimmering reverb on the buses, an FX ducker that a track keys, a return
/// lane, and a drive on a track.
#[test]
fn an_export_on_threads_matches_one_pass_after_the_other() {
    use crate::fx::{Aetherform, Emberform, Module, ReturnsProcessor};
    let (mut project, samples) = fixture(false);
    project.master = MasterChain::default();
    project.tracks[2].sends[2] = 0.7;
    project.tracks[0].sends[2] = 0.2;
    project.fx.buses[2].module = Module::EmberformDrive(Emberform {
        drive_db: 12.0,
        duck_key: 2,
        duck_amount_percent: 80.0,
        ..Emberform::default()
    });
    project.fx.buses[1].module = Module::AetherformReverb(Aetherform {
        decay_seconds: 0.3,
        shimmer_enabled: true,
        ..Aetherform::default()
    });
    project.return_automation[0] = [(0, 0.2), (200, 0.9)]
        .map(|(tick, value)| crate::automation::Point { tick, value })
        .to_vec();
    let mix = mix_with_samples(&project, &samples).unwrap();
    assert!(mix.frames() > Mix::EXPORT_BLOCK, "more than one block");
    let exported = mix.to_pcm(&project.master, &project.fx).unwrap().samples;

    let mut returns = ReturnsProcessor::new(&project.fx, mix.bpm);
    let mut master = crate::master::MasterProcessor::new(&project.master);
    let latency = returns.latency_samples() + master.latency();
    let mut state = RenderState::default();
    let mut expected = Vec::new();
    let mut position = 0;
    while position < mix.frames() {
        let frames = (mix.frames() - position).min(5000) as usize;
        let mut block = vec![0.0; frames * 2];
        let mut sends = vec![0.0; frames * 2 * BUSES];
        assert!(mix.read_block(position, &mut block, Some(&mut sends), &mut state));
        let keys = mix.keys(&state, frames);
        returns.process_at(&mut block, Some(&sends), keys, mix.lanes(position));
        master.process_keyed(&mut block, crate::ducker::Keys::NONE);
        expected.extend(block);
        position += frames as u64;
    }
    let expected = &expected[latency * 2..];
    assert!(expected.iter().any(|sample| sample.abs() > 0.01));
    assert!(exported[..expected.len()] == *expected);
}

/// A chain does no work while its track is silent and its filters are at
/// rest. A clip of silence over the whole song makes it work all the time,
/// and changes nothing across export, stems, and live playback.
#[test]
fn a_chain_that_rests_between_its_clips_sounds_as_one_that_works() {
    use crate::fx::{Echoform, Module};
    let song = |with_silence: bool| {
        let mut editor = crate::engine::Editor::new(Project::default());
        editor.place(1, 0, 0, 100).unwrap();
        editor.place(1, 0, 1000, 100).unwrap();
        if with_silence {
            editor.place(2, 0, 100, 900).unwrap();
        }
        let mut project = editor.project().clone();
        project.fx.buses[0].module = Module::EchoformDelay(Echoform::default());
        let lane = &mut project.tracks[0];
        lane.polarity_inverted = true;
        lane.eq = crate::eq::ChannelEq {
            on: true,
            low_cut: 80.0,
            mid_db: 6.0,
            ..Default::default()
        };
        lane.compressor.on = true;
        lane.width = 140.0;
        lane.mono_below_hz = 120.0;
        lane.sends[0] = 0.5;
        lane.automation.sends[0] = [(0, 0.25), (600, 0.75), (1100, 0.5)]
            .map(|(tick, value)| crate::automation::Point { tick, value })
            .to_vec();
        project
    };
    let seconds = 7;
    let silence = Pcm {
        sample_rate: 44_100,
        channels: 1,
        samples: vec![0.0; seconds * 44_100],
    };
    let sound = stereo(
        |i| (i as f32 * 0.02).sin() * 0.5,
        |i| (i as f32 * 0.031).cos() * 0.4,
    );
    let samples = HashMap::from([(1, sound), (2, silence)]);
    let (rest_song, work_song) = (song(false), song(true));
    let rested = whole(&rest_song, &samples);
    assert!(rested.iter().any(|sample| sample.abs() > 0.01));
    assert_eq!(
        rested.iter().map(|s| s.to_bits()).collect::<Vec<_>>(),
        whole(&work_song, &samples)
            .iter()
            .map(|s| s.to_bits())
            .collect::<Vec<_>>()
    );
    let rest_mix = mix_with_samples(&rest_song, &samples).unwrap();
    let work_mix = mix_with_samples(&work_song, &samples).unwrap();
    assert_eq!(
        stems(&rest_mix, &rest_song.fx),
        stems(&work_mix, &work_song.fx)
    );
    let rest_live = Arc::new(
        mix_with_samples_quality(
            &rest_song,
            &samples,
            crate::playback_quality::PlaybackQuality::FULL,
        )
        .unwrap(),
    );
    let work_live = Arc::new(
        mix_with_samples_quality(
            &work_song,
            &samples,
            crate::playback_quality::PlaybackQuality::FULL,
        )
        .unwrap(),
    );
    assert_eq!(
        play(&rest_live, &rest_song, 0, None, 256, usize::MAX),
        play(&work_live, &work_song, 0, None, 256, usize::MAX)
    );
}
