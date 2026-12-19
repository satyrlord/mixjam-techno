use crate::{synth::*, test_folder::TestFolder};
use quickcheck::{Gen, QuickCheck};
use std::path::Path;

const RATES: [u32; 2] = [44_100, 48_000];

fn pattern(kit: DrumKitKind) -> StepSynthState {
    StepSynthState {
        bpm: 120.0,
        source_mode: SourceMode::Drums,
        drums: Some(DrumState::new(kit)),
        ..Default::default()
    }
}

fn drums(state: &mut StepSynthState) -> &mut DrumState {
    state.active_drums_mut().unwrap()
}

fn hit() -> DrumStep {
    DrumStep {
        trigger: true,
        ..Default::default()
    }
}

fn round_trip(state: &StepSynthState) -> StepSynthState {
    let data = serde_json::to_vec(state).unwrap();
    let loaded: StepSynthState = serde_json::from_slice(&data).unwrap();
    assert_eq!(&loaded, state);
    loaded.validate().unwrap();
    loaded
}

fn loop_pcm(state: &StepSynthState, sample_rate: u32) -> Pcm {
    let input = Pcm {
        sample_rate,
        channels: 2,
        samples: Vec::new(),
    };
    let pcm = render(&input, state).unwrap();
    assert_eq!((pcm.sample_rate, pcm.channels), (sample_rate, 2));
    let frames = state.sequence_steps() as f64 * 15.0 * f64::from(sample_rate) / state.bpm;
    assert_eq!(pcm.frames(), frames.round() as u64);
    pcm.validate().unwrap();
    pcm
}

fn peak(pcm: &Pcm, channel: usize, from_ms: usize, to_ms: usize) -> f32 {
    let frame = |ms: usize| ms * pcm.sample_rate as usize / 1000;
    pcm.samples[2 * frame(from_ms)..2 * frame(to_ms)]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| pair[channel].abs())
        .fold(0.0, f32::max)
}

#[test]
fn all_38_voices_are_audible_distinct_and_repeatable_without_a_sample() {
    for (kit, count) in DrumKitKind::ALL.into_iter().zip([6, 8, 9, 7, 8]) {
        assert_eq!(kit.voice_count(), count);
        let state = pattern(kit);
        for rate in RATES {
            let mut previews = Vec::new();
            for index in 0..count {
                let name = kit.voice_name(index);
                let pcm = render_audition_drum_voice(&state, index, rate).unwrap();
                pcm.validate().unwrap();
                assert_eq!((pcm.sample_rate, pcm.channels), (rate, 2));
                assert!(
                    pcm.samples.iter().any(|x| x.abs() > 0.001),
                    "{kit:?} {name}"
                );
                assert!(!previews.contains(&pcm.samples), "{kit:?} {name}");
                let again = render_audition_drum_voice(&state, index, rate).unwrap();
                assert!(pcm.samples == again.samples, "{kit:?} {name} at {rate} Hz");
                previews.push(pcm.samples);
            }
        }
    }
}

#[test]
fn every_kit_renders_the_same_stereo_loop_after_reload() {
    for kit in DrumKitKind::ALL {
        let mut state = pattern(kit);
        for (i, voice) in drums(&mut state).voices.iter_mut().enumerate() {
            assert_eq!(voice.steps, vec![DrumStep::default(); STEPS]);
            assert_eq!(voice.cycle_length, None);
            voice.steps[i] = hit();
        }
        let loaded = round_trip(&state);
        for rate in RATES {
            let pcm = loop_pcm(&state, rate);
            assert!(pcm.samples.iter().any(|x| x.abs() > 0.001), "{kit:?}");
            let again = if rate == SYNTH_SAMPLE_RATE {
                render_standalone(&loaded).unwrap()
            } else {
                loop_pcm(&loaded, rate)
            };
            assert!(pcm.samples == again.samples, "{kit:?} at {rate} Hz");
        }
    }
}

#[test]
fn changing_sources_keeps_the_two_grids_separate() {
    let mut state = StepSynthState {
        source: Some("kick.wav".into()),
        length: 63,
        ..Default::default()
    };
    let original = state.clone();
    assert!(serde_json::to_value(&state).unwrap().get("drums").is_none());
    state.set_source_mode(SourceMode::Drums);
    assert_eq!(state.sequence_steps(), 64);
    assert!(state.notes().is_empty());
    drums(&mut state).voices[0].steps[0] = hit();
    assert!(!state.notes().is_empty());
    let beat = state.clone();
    state.set_source_mode(SourceMode::Synth);
    assert_eq!(state.sequence_steps(), 1008);
    assert!(state.active_drums().is_none());
    let mut loaded = round_trip(&state);
    loaded.set_source_mode(SourceMode::Drums);
    assert_eq!(loaded, beat);
    loaded.set_source_mode(SourceMode::Sample);
    assert_eq!(loaded.drums.take(), beat.drums);
    assert_eq!(loaded, original);
}

#[test]
fn missing_kit_invalid_index_wrong_mode_and_bad_audition_rates_are_rejected() {
    let mut state = pattern(DrumKitKind::TinSoldier);
    assert!(render_audition_note(None, &state, 0, 44_100).is_err());
    for (index, rate) in [(6, 44_100), (0, 0), (0, 384_001)] {
        assert!(render_audition_drum_voice(&state, index, rate).is_err());
    }
    state.set_source_mode(SourceMode::Synth);
    assert!(render_audition_drum_voice(&state, 0, 44_100).is_err());
    state.set_source_mode(SourceMode::Drums);
    state.drums = None;
    assert!(state.validate().is_err());
    assert!(render_standalone(&state).is_err());
}

#[test]
fn validation_checks_the_bus_all_rows_and_inactive_steps() {
    let corruptions: &[fn(&mut DrumState)] = &[
        |d| d.voices.truncate(5),
        |d| d.filter_mod.truncate(63),
        |d| d.filter_mod[63] = -101,
        |d| d.bus.level = f32::NAN,
        |d| d.bus.tone = 1.01,
        |d| d.bus.drive = -0.01,
        |d| d.voices[0].sample = Some("kick.wav".into()),
        |d| d.voices[0].pan = -1.01,
        |d| d.voices[0].tune = 25,
        |d| d.voices[0].snap = f32::INFINITY,
        |d| d.voices[0].distortion = 1.01,
        |d| d.voices[0].decay = 2.01,
        |d| d.voices[0].decay = 0.0,
        |d| d.voices[0].cycle_length = Some(0),
        |d| d.voices[0].cycle_length = Some(65),
        |d| d.voices[5].steps.truncate(63),
        |d| d.voices[5].steps[63].velocity = 0,
        |d| d.voices[5].steps[63].probability = 101,
        |d| d.voices[5].steps[63].micro_timing = -51,
        |d| d.voices[5].steps[63].flam = 4,
        |d| d.voices[5].steps[63].roll = 8,
    ];
    for (i, corrupt) in corruptions.iter().enumerate() {
        let mut state = pattern(DrumKitKind::TinSoldier);
        corrupt(drums(&mut state));
        assert!(state.validate().is_err(), "Accepted invalid edit {i}");
    }
}

#[test]
fn kit_switch_moves_matching_lanes_and_counts_unmapped_hits_even_outside_the_loop() {
    let mut beat = DrumState::new(DrumKitKind::SoftThunder);
    beat.voices[2].steps[3] = hit(); // Snare
    beat.voices[6].steps[4] = DrumStep {
        accent: true,
        probability: 37,
        roll: 2,
        ..hit()
    };
    beat.voices[6].cycle_length = Some(5);
    beat.voices[1].steps[1] = hit(); // Sub Kick
    beat.voices[1].steps[63] = hit();
    beat.filter_mod[4] = 100;
    let initial = beat.clone();
    assert_eq!(beat.switch_kit(DrumKitKind::SoftThunder), 0);
    assert_eq!(beat, initial);
    assert_eq!(beat.switch_kit(DrumKitKind::DustyMosaic), 2);
    assert_eq!(beat.voices[1].steps, initial.voices[2].steps);
    assert_eq!(beat.voices[2].steps, initial.voices[6].steps);
    assert_eq!(beat.voices[2].cycle_length, Some(5));
    assert_eq!(beat.filter_mod, initial.filter_mod);
    assert_eq!(beat.switch_kit(DrumKitKind::TinSoldier), 0);
    assert_eq!(beat.voices[4].steps, initial.voices[6].steps);
    assert_eq!(beat.voices[4].cycle_length, Some(5));
    beat.validate().unwrap();
}

#[test]
fn all_declared_cycles_determine_the_loop_until_the_sixteen_bar_limit() {
    let mut state = pattern(DrumKitKind::TinSoldier);
    for (length, a, b, expected) in [
        (16, 3, 4, 48),
        (12, 4, 5, 240),
        (12, 7, 11, 48),
        (17, 7, 11, 32),
        (16, 7, 32, 224),
        (16, 11, 32, 32),
        (17, 64, 1, 64),
        (63, 1, 1, 64),
    ] {
        state.length = length;
        let rows = &mut drums(&mut state).voices;
        rows[0].cycle_length = Some(a);
        rows[1].cycle_length = Some(b);
        rows[1].mute = true;
        assert_eq!(state.sequence_steps(), expected);
    }
}

#[test]
fn capped_render_includes_the_last_hit_of_a_longer_voice() {
    let mut state = pattern(DrumKitKind::TinSoldier);
    let kick = &mut drums(&mut state).voices[0];
    kick.cycle_length = Some(17);
    kick.steps[16] = hit();
    assert_eq!(state.sequence_steps(), 32);
    assert_eq!(state.playback_steps(), 32);
    assert_eq!(state.notes().len(), 1);
    assert_eq!(state.notes()[0].start, 16.0);
    assert!(peak(&loop_pcm(&state, 44_100), 0, 2000, 2010) > 0.01);
}

#[test]
fn voices_wrap_independently_in_exact_and_capped_loops() {
    for (a, b, steps) in [(3, 4, 48), (7, 11, 16)] {
        let mut state = pattern(DrumKitKind::TinSoldier);
        for (i, cycle) in [a, b].into_iter().enumerate() {
            let voice = &mut drums(&mut state).voices[i];
            voice.cycle_length = Some(cycle);
            voice.steps[i] = hit();
            voice.steps[usize::from(cycle) + 2] = hit(); // Outside this cycle.
            voice.pan = [-1.0, 1.0][i];
            voice.decay = 0.01;
        }
        assert_eq!(state.sequence_steps(), steps);
        for rate in RATES {
            let pcm = loop_pcm(&state, rate);
            for step in 0..steps {
                let at = 125 * step;
                let attacks = [0, 1].map(|ch| peak(&pcm, ch, at, at + 10) > 0.001);
                let expected = [
                    step.is_multiple_of(usize::from(a)),
                    step % usize::from(b) == 1,
                ];
                assert_eq!(attacks, expected, "Step {step} at {rate} Hz");
            }
        }
    }
}

#[test]
fn coincident_attacks_keep_the_last_hit_of_each_row_and_no_phantom_retrigger() {
    let mut state = pattern(DrumKitKind::TwinEngine);
    let rows = &mut drums(&mut state).voices;
    for row in &mut rows[..2] {
        row.decay = 0.02;
        row.steps[4] = DrumStep {
            micro_timing: -50,
            velocity: 56,
            ..hit()
        };
    }
    let expected = loop_pcm(&state, 8000);
    drums(&mut state).voices[0].steps[3] = DrumStep {
        micro_timing: 50,
        ..hit()
    };
    assert_eq!(state.notes().len(), 2);
    assert!(expected.samples == loop_pcm(&state, 8000).samples);
}

#[test]
fn a_layer_triggered_on_the_final_frame_wraps_like_a_continuous_retrigger() {
    let dir = TestFolder::new_in(Path::new("tmp"), "drum-layer-seam");
    let file = dir.join("sustained.wav");
    Pcm {
        channels: 1,
        sample_rate: 8000,
        samples: vec![0.5; 24_000],
    }
    .write_wav(&file)
    .unwrap();
    let mut state = pattern(DrumKitKind::TwinEngine);
    state.swing = 75;
    let kick = &mut drums(&mut state).voices[0];
    kick.sample = Some(file);
    kick.blend = 1.0;
    kick.steps[15] = DrumStep {
        micro_timing: 50,
        ..hit()
    };
    let pcm = loop_pcm(&state, 8000);
    let kit = state.active_drums().unwrap();
    let hits = super::hits(&state, kit, 8000);
    assert_eq!(hits[0].frame, 15999);
    let mut engine = super::Engine::new(kit, 8000, std::iter::once(0)).unwrap();
    let mut continuous = vec![0.0; pcm.samples.len()];
    for _ in 0..4 {
        engine.pass(&hits, &mut continuous);
    }
    assert!(pcm.samples[0] > 0.05);
    assert!(
        pcm.samples
            .iter()
            .zip(continuous)
            .all(|(&x, y)| (x - y).abs() < 1e-6)
    );
}

#[test]
fn a_muted_peer_chokes_a_tail_across_the_loop_boundary() {
    use DrumKitKind::*;
    for (kit, ringing, peer) in [
        (TinSoldier, 5, 4),
        (SoftThunder, 7, 6),
        (SoftThunder, 1, 0),
        (TwinEngine, 7, 6),
        (GrayGhost, 5, 4),
        (DustyMosaic, 3, 4),
    ] {
        let mut state = pattern(kit);
        let rows = &mut drums(&mut state).voices;
        rows[ringing].steps[15] = hit();
        rows[peer].mute = true;
        for rate in RATES {
            drums(&mut state).voices[peer].steps[0].trigger = false;
            let tail = loop_pcm(&state, rate);
            assert!(peak(&tail, 0, 12, 35) > 0.001, "Missing {kit:?} tail");
            drums(&mut state).voices[peer].steps[0] = hit();
            let choked = loop_pcm(&state, rate);
            assert!(peak(&choked, 0, 0, 2) > 0.0001, "Abrupt {kit:?} cut");
            assert!(peak(&choked, 0, 12, 35) < 1e-6, "Unchoked {kit:?} tail");
        }
    }
}

#[test]
fn pan_mute_and_solo_route_only_the_audible_voices() {
    let mut state = pattern(DrumKitKind::TinSoldier);
    for (i, pan) in [-1.0, 1.0].into_iter().enumerate() {
        let voice = &mut drums(&mut state).voices[i];
        voice.steps[0] = hit();
        voice.pan = pan;
    }
    for (mute, solo, expected) in [
        (false, false, [true, true]),
        (true, false, [false, true]),
        (false, true, [true, false]),
        (true, true, [false, false]),
    ] {
        let kick = &mut drums(&mut state).voices[0];
        kick.mute = mute;
        kick.solo = solo;
        for rate in RATES {
            let pcm = loop_pcm(&state, rate);
            let active = [0, 1].map(|ch| peak(&pcm, ch, 0, 40) > 1e-6);
            assert_eq!(active, expected, "Mute {mute}, Solo {solo}");
        }
        assert_eq!(
            state.notes().len(),
            expected.into_iter().filter(|x| *x).count()
        );
    }
}

#[test]
fn bypassing_lofi_retains_both_crusher_settings_without_coloring_the_sound() {
    for kit in [DrumKitKind::GrayGhost, DrumKitKind::DustyMosaic] {
        let mut state = pattern(kit);
        drums(&mut state).voices[1].steps[0] = hit();
        let bus = &mut drums(&mut state).bus;
        bus.bits = 0.8;
        bus.rate = 0.9;
        bus.lofi_enabled = false;
        for rate in RATES {
            let bypassed = loop_pcm(&state, rate);
            let mut loaded = round_trip(&state);
            let bus = &mut drums(&mut loaded).bus;
            assert_eq!((bus.bits, bus.rate), (0.8, 0.9));
            bus.lofi_enabled = true;
            assert!(bypassed.samples != loop_pcm(&loaded, rate).samples);
            let bus = &mut drums(&mut loaded).bus;
            bus.lofi_enabled = false;
            bus.bits = 0.0;
            bus.rate = 0.0;
            assert!(bypassed.samples == loop_pcm(&loaded, rate).samples);
        }
    }
}

#[test]
fn swing_timing_flam_and_roll_share_one_probability_decision() {
    let mut state = pattern(DrumKitKind::TinSoldier);
    state.swing = 60;
    let rim = &mut drums(&mut state).voices[2];
    rim.decay = 0.01;
    rim.steps[3] = DrumStep {
        micro_timing: 16,
        flam: 2,
        roll: 1,
        ..hit()
    };
    // At 120 BPM the main hit is 375 ms plus 25 ms swing and 20 ms offset.
    let times = state
        .notes()
        .iter()
        .map(|n| (n.start * 125.0).round() as usize)
        .collect::<Vec<_>>();
    assert_eq!(times, [388, 404, 420, 460]);
    for rate in RATES {
        drums(&mut state).voices[2].steps[3].probability = 100;
        let pcm = loop_pcm(&state, rate);
        assert!(peak(&pcm, 0, 0, 387) < 1e-6);
        for &ms in &times {
            let before = peak(&pcm, 0, ms - 3, ms - 1);
            assert!(peak(&pcm, 0, ms, ms + 4) > before * 1.5, "Hit at {ms} ms");
        }
        drums(&mut state).voices[2].steps[3].probability = 0;
        assert!(state.notes().is_empty());
        assert!(loop_pcm(&state, rate).samples.iter().all(|&x| x == 0.0));
    }
}

#[test]
fn a_partial_probability_keeps_or_drops_each_flam_and_roll_group_whole() {
    let mut state = pattern(DrumKitKind::TinSoldier);
    drums(&mut state).voices[2].steps[..16].fill(DrumStep {
        probability: 50,
        flam: 1,
        roll: 2,
        ..hit()
    });
    for _ in 0..4 {
        // The grace note sits 0.128 steps early and the last repeat 2/3 of
        // a step late, so a quarter-step shift puts each group on its step.
        let mut groups = [0; 16];
        for note in state.notes() {
            groups[(note.start + 0.25) as usize % 16] += 1;
        }
        assert!(groups.iter().all(|&n| n == 0 || n == 4), "{groups:?}");
        assert!(groups.contains(&0) && groups.contains(&4), "{groups:?}");
        state.pattern_seed = next_pattern_seed(state.pattern_seed);
    }
}

#[test]
fn probability_repeats_per_voice_cycle_until_the_seed_changes() {
    let mut state = pattern(DrumKitKind::TinSoldier);
    state.length = 32;
    let snare = &mut drums(&mut state).voices[1];
    snare.cycle_length = Some(16);
    snare.decay = 0.01;
    snare.steps[..16].fill(DrumStep {
        probability: 50,
        ..hit()
    });
    let trigger_map = |s: &StepSynthState, rate| {
        let pcm = loop_pcm(s, rate);
        std::array::from_fn::<_, 32, _>(|i| peak(&pcm, 0, i * 125, i * 125 + 10) > 0.001)
    };
    let first = trigger_map(&state, 44_100);
    assert!(first.contains(&true) && first.contains(&false));
    assert_eq!(first[..16], first[16..]);
    assert_eq!(first, trigger_map(&round_trip(&state), 48_000));
    state.pattern_seed = next_pattern_seed(state.pattern_seed);
    assert_ne!(first, trigger_map(&state, 44_100));
}

#[test]
fn drum_filter_automation_is_independent_of_the_pitched_grid() {
    let mut state = pattern(DrumKitKind::TinSoldier);
    state.effects.filter.enabled = true;
    state.effects.filter.cutoff_hz = 900.0;
    let kit = drums(&mut state);
    kit.voices[4].steps[0] = hit();
    kit.voices[4].steps[4] = hit();
    kit.filter_mod[0] = -100;
    kit.filter_mod[4] = 100;
    for rate in RATES {
        let pcm = loop_pcm(&state, rate);
        let low = peak(&pcm, 0, 15, 60);
        let high = peak(&pcm, 0, 515, 560);
        assert!(high > low * 3.0, "Closed hat peaks {low}, {high}");
        let mut other = state.clone();
        other.steps[0].filter_mod = 100;
        assert!(loop_pcm(&other, rate).samples == pcm.samples);
    }
}

// Two 1 kHz bursts. The left begins at 40 ms and the right at 80 ms.
fn write_layer(path: &Path) {
    let mut pcm = Pcm {
        sample_rate: 16_000,
        channels: 2,
        samples: vec![0.0; 2 * 2240],
    };
    for (channel, start) in [640, 1280].into_iter().enumerate() {
        for i in start..start + 480 {
            pcm.samples[i * 2 + channel] = if i % 16 < 8 { 0.5 } else { -0.5 };
        }
    }
    pcm.write_wav(path).unwrap();
}

#[test]
fn twin_engine_blends_a_resampled_stereo_wav_with_the_live_voice() {
    let folder = TestFolder::new_in(Path::new("tmp"), "drum-layer");
    let wav = folder.join("layer.wav");
    write_layer(&wav);
    for rate in RATES {
        let mut state = pattern(DrumKitKind::TwinEngine);
        let kick = &mut drums(&mut state).voices[0];
        kick.steps[0] = hit();
        kick.blend = 0.0;
        let synth = loop_pcm(&state, rate);
        drums(&mut state).voices[0].sample = Some(wav.clone());
        assert!(loop_pcm(&state, rate).samples == synth.samples);
        drums(&mut state).voices[0].blend = 1.0;
        let layer = loop_pcm(&round_trip(&state), rate);
        assert!(peak(&layer, 0, 0, 35) < 1e-6);
        for (left, right, start) in [(0, 1, 50), (1, 0, 90)] {
            assert!(peak(&layer, left, start, start + 10) > 0.01);
            assert!(peak(&layer, right, start, start + 10) < 1e-6);
        }
        drums(&mut state).voices[0].blend = 0.5;
        let mixed = loop_pcm(&state, rate);
        assert!(peak(&mixed, 0, 5, 25) > 0.01);
        assert!(
            mixed
                .samples
                .as_chunks::<2>()
                .0
                .iter()
                .any(|[l, r]| (l - r).abs() > 0.01)
        );
        let kick = &mut drums(&mut state).voices[0];
        kick.blend = 1.0;
        kick.tune = 12;
        let octave = render_audition_drum_voice(&state, 0, rate).unwrap();
        assert!(peak(&octave, 0, 24, 31) > 0.01);
        assert!(peak(&octave, 1, 44, 51) > 0.01);
    }
}

#[test]
fn a_missing_sample_only_blocks_a_voice_when_the_layer_is_used() {
    let folder = TestFolder::new_in(Path::new("tmp"), "missing-drum-layer");
    let mut state = pattern(DrumKitKind::TwinEngine);
    let kick = &mut drums(&mut state).voices[0];
    kick.steps[0] = hit();
    kick.sample = Some(folder.join("missing.wav"));
    assert!(render_standalone(&state).unwrap_err().contains("Kick"));
    assert!(render_audition_drum_voice(&state, 1, 44_100).is_ok());
    drums(&mut state).voices[0].blend = 0.0;
    assert!(render_standalone(&state).is_ok());
}

#[test]
fn twin_engine_reads_a_standalone_packed_pxd_voice_layer() {
    let folder = TestFolder::new_in(Path::new("tmp"), "pxd-drum-layer");
    let pxd = folder.join("layer.pxd");
    let mut bytes = b"tPxD\0T".to_vec();
    bytes.extend(1000u32.to_le_bytes());
    bytes.extend(8192u16.to_le_bytes());
    bytes.extend([255, 128].repeat(1000));
    std::fs::write(&pxd, bytes).unwrap();
    let start = crate::application::Session::drum_sample_start(&pxd).unwrap();
    assert_eq!(start, 0.0);
    let mut state = pattern(DrumKitKind::TwinEngine);
    let kick = &mut drums(&mut state).voices[0];
    kick.steps[0] = hit();
    kick.blend = 1.0;
    kick.sample = Some(pxd);
    let loop_audio = render_standalone(&state).unwrap();
    assert!(peak(&loop_audio, 0, 2, 20) > 0.01);
    let hit_audio = render_audition_drum_voice(&state, 0, 44_100).unwrap();
    assert!(peak(&hit_audio, 0, 2, 20) > 0.01);
}

#[test]
fn valid_rate_and_tempo_limits_keep_the_render_bounded() {
    let mut state = pattern(DrumKitKind::GrayGhost);
    state.bpm = 300.0;
    let row = &mut drums(&mut state).voices[4];
    row.tune = 24;
    row.steps[0] = hit();
    row.steps[15] = DrumStep {
        flam: 3,
        roll: 7,
        micro_timing: 50,
        ..hit()
    };
    for rate in [1, 32, 384_000] {
        loop_pcm(&state, rate);
    }
    state.bpm = 30.0;
    state.length = 60;
    assert_eq!(loop_pcm(&state, 8_000).frames(), 960_000);
}

fn random_hit(bits: u64) -> DrumStep {
    let [flags, velocity, chance, timing, flam, roll, ..] = bits.to_le_bytes();
    DrumStep {
        trigger: flags & 1 != 0,
        velocity: 1 + velocity % 100,
        accent: flags & 2 != 0,
        probability: chance % 101,
        micro_timing: (timing % 101) as i8 - 50,
        flam: flam % 4,
        roll: roll % 8,
    }
}

type Rhythm = (u8, u8, u8);

fn check_pattern(seed: u64, kit: u8, rhythm: Rhythm, controls: Vec<u64>, steps: Vec<u64>) {
    let (length, tempo, swing) = rhythm;
    let mut state = pattern(DrumKitKind::ALL[usize::from(kit % 5)]);
    state.length = 1 + length % 64;
    state.bpm = 120.0 + f64::from(tempo % 121);
    state.swing = 50 + swing % 26;
    state.pattern_seed = seed.max(1);
    state.effects.filter.enabled = seed & 1 != 0;
    let kit = drums(&mut state);
    let mut values = steps.into_iter().cycle();
    for (voice, bits) in kit.voices.iter_mut().zip(controls.into_iter().cycle()) {
        let [cycle, tune, pan, decay, drive, level, flags, cutoff] = bits.to_le_bytes();
        voice.cycle_length = (flags & 1 != 0).then_some(1 + cycle % 64);
        voice.tune = (tune % 49) as i8 - 24;
        voice.pan = f32::from(pan) / 127.5 - 1.0;
        voice.decay = 0.01 + f32::from(decay) / 130.0;
        voice.distortion = f32::from(drive) / 255.0;
        voice.level = f32::from(level) / 255.0;
        kit.filter_mod[usize::from(cycle % 64)] = (i16::from(cutoff % 201) - 100) as i8;
        for (step, value) in voice.steps.iter_mut().zip(&mut values) {
            *step = random_hit(value);
        }
    }
    kit.voices[0].steps[0] = hit();
    let loaded = round_trip(&state);
    let count = state.sequence_steps();
    assert!((usize::from(state.length)..=256).contains(&count));
    assert!(count.is_multiple_of(BAR_STEPS));
    let rate = [8_000, 11_025][usize::from(tempo % 2)];
    assert!(loop_pcm(&state, rate).samples == loop_pcm(&loaded, rate).samples);
}

#[test]
fn generated_drum_patterns_keep_their_pcm_after_a_json_round_trip() {
    QuickCheck::new()
        .rng(Gen::from_size_and_seed(STEPS, 0x6844_ba27))
        .tests(24)
        .quickcheck(check_pattern as fn(u64, u8, Rhythm, Vec<u64>, Vec<u64>));
}
