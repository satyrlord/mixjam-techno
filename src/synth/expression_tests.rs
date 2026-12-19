use super::*;
use crate::fft;
use quickcheck::{Gen, QuickCheck};
use std::f64::consts::TAU;

#[test]
fn expression_defaults_are_omitted_and_edits_round_trip() {
    let mut state = StepSynthState::default();
    assert_eq!(state.pattern_seed, DEFAULT_PATTERN_SEED);
    assert_ne!(state.pattern_seed, 0);
    let step = state.steps[0];
    assert_eq!((step.probability, step.micro_timing), (100, 0));
    assert_eq!((step.flam, step.roll, step.filter_mod), (0, 0, 0));
    let saved = serde_json::to_value(&state).unwrap();
    assert!(saved.get("pattern_seed").is_none());
    assert_eq!(saved["steps"][0], serde_json::json!({"trig": {"note": 0}}));
    assert_eq!(saved["steps"][1], serde_json::json!({}));
    assert_eq!(
        serde_json::from_value::<StepSynthState>(saved).unwrap(),
        state
    );

    state.pattern_seed = u64::MAX;
    state.steps[0] = Step {
        probability: 0,
        micro_timing: -50,
        flam: 3,
        roll: 7,
        filter_mod: 100,
        ..step
    };
    state.steps[STEPS - 1].micro_timing = 50;
    state.steps[STEPS - 1].filter_mod = -100;
    state.validate().unwrap();
    let saved = serde_json::to_value(&state).unwrap();
    assert_eq!(saved["pattern_seed"], u64::MAX);
    assert_eq!(saved["steps"][0]["probability"], 0);
    assert_eq!(saved["steps"][0]["micro_timing"], -50);
    assert_eq!(saved["steps"][0]["flam"], 3);
    assert_eq!(saved["steps"][0]["roll"], 7);
    assert_eq!(saved["steps"][0]["filter_mod"], 100);
    assert_eq!(
        serde_json::from_value::<StepSynthState>(saved).unwrap(),
        state
    );
}

#[test]
fn validation_names_the_invalid_lane_and_its_limit_even_outside_the_loop() {
    for (field, value, lane, limit) in [
        ("probability", 101, "probability", "100"),
        ("micro_timing", -51, "timing", "-50"),
        ("micro_timing", 51, "timing", "50"),
        ("flam", 4, "flam", "3"),
        ("roll", 8, "roll", "7"),
        ("filter_mod", -101, "filter", "-100"),
        ("filter_mod", 101, "filter", "100"),
    ] {
        let mut saved = serde_json::to_value(StepSynthState::default()).unwrap();
        saved["steps"][STEPS - 1][field] = value.into();
        let state: StepSynthState = serde_json::from_value(saved).unwrap();
        let error = state.validate().unwrap_err().to_lowercase();
        assert!(
            error.contains(lane) && error.contains(limit),
            "{field} = {value}, {error}"
        );
    }
}

// At 120 BPM and 8 kHz, each straight sixteenth lasts exactly 1000 frames.
fn pattern() -> StepSynthState {
    StepSynthState {
        bpm: 120.0,
        ..Default::default()
    }
}

fn mono(samples: Vec<f32>) -> Pcm {
    Pcm {
        sample_rate: 8_000,
        channels: 1,
        samples,
    }
}

fn attacks(state: &StepSynthState) -> Vec<(usize, f32)> {
    let mut pulse = mono(vec![0.0; 64]);
    pulse.samples[0] = 0.75;
    let pcm = render(&pulse, state).unwrap();
    assert_eq!(pcm.channels, 1);
    assert_eq!(pcm.frames(), 16_000);
    pcm.samples
        .into_iter()
        .enumerate()
        .filter(|(_, x)| *x != 0.0)
        .collect()
}

#[test]
fn probability_chooses_whole_hits_reproducibly_by_step_and_seed() {
    let mut state = pattern();
    state.steps[..BAR_STEPS].fill(Step::note(0));
    let full = attacks(&state);
    assert_eq!(full, (0..16).map(|i| (1000 * i, 0.75)).collect::<Vec<_>>());
    for step in &mut state.steps[..BAR_STEPS] {
        step.probability = 50;
    }
    let half = attacks(&state);
    assert!(!half.is_empty() && half.len() < full.len());
    assert_eq!(half, attacks(&state));
    state.steps[0].probability = 0;
    state.steps[0].roll = 7;
    state.steps[0].flam = 3;
    let later: Vec<_> = half.into_iter().filter(|(i, _)| *i > 0).collect();
    assert_eq!(attacks(&state), later);
    state.pattern_seed ^= 0x517c_c1b7_2722_0a95;
    assert_ne!(attacks(&state), later);
    for step in &mut state.steps[..BAR_STEPS] {
        step.probability = 0;
    }
    assert!(attacks(&state).is_empty());
}

#[test]
fn a_skipped_slide_target_keeps_the_gate_and_breaks_the_phrase() {
    let mut state = pattern();
    state.gate = 40;
    state.steps[0].slide = true;
    state.steps[1] = Step::tie();
    state.steps[2] = Step {
        probability: 0,
        slide: true,
        ..Step::note(12)
    };
    state.steps[3] = Step::note(0);
    let source = mono(vec![0.5; 2000]);
    let skipped = render(&source, &state).unwrap();
    assert_eq!(skipped.samples[1300], 0.5);
    assert!(skipped.samples[1400..3000].iter().all(|x| *x == 0.0));
    assert_eq!(skipped.samples[3000], 0.5);
    state.steps[0].slide = false;
    state.steps[2] = Step::default();
    assert_eq!(skipped.samples, render(&source, &state).unwrap().samples);
}

#[test]
fn timing_an_attack_does_not_move_the_gate_of_its_final_tie() {
    let mut state = pattern();
    state.gate = 25;
    state.steps.swap(0, 1);
    state.steps[1].slide = true;
    state.steps[2] = Step::tie();
    state.steps[3] = Step {
        probability: 0,
        ..Step::note(7)
    };
    let source = mono(vec![0.5; 3000]);
    for (offset, start) in [(-50, 500), (50, 1500)] {
        state.steps[1].micro_timing = offset;
        let output = render(&source, &state).unwrap();
        assert!(output.samples[..start].iter().all(|&x| x == 0.0));
        assert_eq!(output.samples[start], 0.5);
        assert_eq!(output.samples[2210], 0.5);
        assert!(output.samples[2250..].iter().all(|&x| x == 0.0));
        assert_eq!(state.notes()[0].end, 2.25);
    }
}

#[test]
fn timing_uses_straight_step_percent_after_swing_and_clamps_at_the_start() {
    let mut state = pattern();
    state.steps[0].micro_timing = -50;
    state.swing = 65;
    state.steps[3] = Step::note(0);
    for (offset, frame) in [(-50, 2800), (-17, 3130), (0, 3300), (23, 3530), (50, 3800)] {
        state.steps[3].micro_timing = offset;
        assert_eq!(attacks(&state), [(0, 0.75), (frame, 0.75)]);
    }
}

#[test]
fn rounding_an_offset_does_not_depend_on_the_grid_fraction() {
    let mut state = pattern();
    state.steps.swap(0, 1);
    state.bpm = 135.0;
    let mut source = mono(vec![0.5; 64]);
    source.sample_rate = 48_000;
    let onset = |s: &StepSynthState| {
        render(&source, s)
            .unwrap()
            .samples
            .iter()
            .position(|&x| x > 0.0)
            .unwrap()
    };
    let grid = onset(&state);
    state.steps[1].micro_timing = -50;
    assert_eq!(grid - onset(&state), 2667);
}

#[test]
fn the_later_step_wins_a_same_frame_collision() {
    let mut state = pattern();
    state.steps.swap(0, 3);
    state.swing = 53;
    state.steps[3].micro_timing = 45;
    state.steps[4] = Step {
        velocity: 50,
        micro_timing: -49,
        ..Step::note(0)
    };
    assert_eq!(attacks(&state), [(3510, 0.375)]);
}

#[test]
fn late_forward_flam_stays_before_the_next_step_without_a_roll() {
    let mut state = pattern();
    state.bpm = 180.0;
    state.steps[0].micro_timing = 50;
    state.steps[0].flam = 3;
    state.steps[0].roll = 0;
    let main = schedule::onset(&state, 0, state.steps[0], state.frames_per_step(8_000.0));
    let starts: Vec<f64> = schedule::attacks(&state, 0, state.steps[0], main)
        .map(|attack| attack.start)
        .collect();
    let next_step = state.step_time(1);
    assert_eq!(starts.len(), 4);
    assert!(
        starts.iter().all(|&start| start < next_step),
        "flam attacks spilled past step 1 ({next_step}): {starts:?}"
    );
}

#[test]
fn sub_frame_gates_keep_their_original_rounding_without_repeats() {
    let mut state = pattern();
    state.gate = 5;
    let mut source = mono(vec![0.5; 64]);
    source.sample_rate = 32;
    let output = render(&source, &state).unwrap();
    assert!(output.samples.iter().all(|&x| x == 0.0));
    state.steps[0].roll = 1;
    let output = render(&source, &state).unwrap();
    assert_eq!(&output.samples[..4], &[0.5, 0.0, 0.45, 0.0]);
}

#[test]
fn filter_modulation_respects_the_sample_rate_below_the_usual_cutoff_floor() {
    let mut state = pattern();
    state.effects.filter.enabled = true;
    state.steps[0].filter_mod = 100;
    let mut source = mono(vec![0.5; 64]);
    source.sample_rate = 32;
    let output = render(&source, &state).unwrap();
    assert_eq!(output.frames(), 64);
    output.validate().unwrap();
}

#[test]
fn a_low_resonant_cutoff_lane_settles_before_the_loop_starts() {
    let mut state = pattern();
    state.steps.swap(0, 15);
    let source = Pcm {
        sample_rate: 44_100,
        channels: 1,
        samples: vec![0.5; 6_000],
    };
    state.effects.filter.enabled = true;
    state.effects.filter.cutoff_hz = 80.0;
    state.effects.filter.resonance = 0.98;
    let reference = render(&source, &state).unwrap();
    state.effects.filter.cutoff_hz = 640.0;
    for step in &mut state.steps[..16] {
        step.filter_mod = -100;
    }
    let lowered = render(&source, &state).unwrap();
    let error = reference
        .samples
        .iter()
        .zip(&lowered.samples)
        .map(|(expected, sample)| (expected - sample).abs())
        .fold(0.0, f32::max);
    assert!(
        error < 1e-5,
        "Three octaves below 640 Hz must match 80 Hz, error {error}"
    );
}

#[test]
fn normalization_includes_sinc_overshoot_on_full_accents() {
    let mut state = pattern();
    state.accent_db = 12.0;
    state.steps[0] = Step {
        accent: true,
        ..Step::note(-12)
    };
    let mut input = mono(vec![1.0; 64]);
    input.samples[..32].fill(-1.0);
    let (output, attenuation) = render_measured(&input, &state).unwrap();
    output.validate().unwrap();
    assert!(attenuation > 12.0);
}

#[test]
fn rolls_evenly_subdivide_the_step_with_quieter_repeats() {
    let mut state = pattern();
    for roll in 1..=7 {
        state.steps[0].roll = roll;
        let hits = attacks(&state);
        assert_eq!(hits.len(), usize::from(roll) + 1);
        for (i, &(frame, _)) in hits.iter().enumerate() {
            let expected = (1000.0 * i as f64 / hits.len() as f64).round() as usize;
            assert_eq!(frame, expected, "roll {roll}, hit {i}");
        }
        assert!(hits.windows(2).all(|pair| pair[0].1 > pair[1].1));
    }
}

#[test]
fn a_late_roll_fits_between_its_displaced_attack_and_the_loop_boundary() {
    let mut state = pattern();
    state.steps.swap(0, 15);
    state.steps[15].micro_timing = 50;
    state.steps[15].roll = 7;
    let frames = |s: &StepSynthState| attacks(s).into_iter().map(|hit| hit.0).collect::<Vec<_>>();
    assert_eq!(
        frames(&state),
        [15500, 15563, 15625, 15688, 15750, 15813, 15875, 15938]
    );
    state.swing = 75;
    state.gate = 5;
    assert_eq!(frames(&state), (15992..16000).collect::<Vec<_>>());
}

#[test]
fn flams_add_quieter_grace_hits_spaced_by_14_to_22_ms() {
    let mut state = pattern();
    state.steps.swap(0, 2);
    for flam in 1..=3 {
        state.steps[2].flam = flam;
        let hits = attacks(&state);
        assert_eq!(hits.len(), usize::from(flam) + 1);
        assert!(hits.contains(&(2000, 0.75)));
        assert!(hits.iter().all(|&(i, x)| i == 2000 || x < 0.75));
        for pair in hits.windows(2) {
            assert!((112..=176).contains(&(pair[1].0 - pair[0].0)), "{hits:?}");
        }
    }
}

#[test]
fn a_short_gate_still_plays_every_grace_hit_after_the_first_beat() {
    let mut state = pattern();
    state.gate = 5;
    state.steps[0].flam = 3;
    let hits = attacks(&state);
    assert_eq!(hits.len(), 4, "{hits:?}");
    assert_eq!(hits[0], (0, 0.75));
    assert!(hits[3].0 < 1000);
    assert!(hits.windows(2).all(|pair| pair[0].1 > pair[1].1));
}

fn centroid_hz(samples: &[f32], rate: u32) -> f64 {
    let n = samples.len();
    let mut real = fft::hann_window(n);
    for (w, &x) in real.iter_mut().zip(samples) {
        *w *= x;
    }
    let mut imag = vec![0.0; n];
    fft::fft(&mut real, &mut imag, &fft::twiddles(n));
    let (mut moment, mut total) = (0.0, 0.0);
    for i in 0..=n / 2 {
        let magnitude = f64::from(real[i].hypot(imag[i]));
        moment += i as f64 * magnitude;
        total += magnitude;
    }
    moment / total * f64::from(rate) / n as f64
}

#[test]
fn filter_lane_moves_the_centroid_through_ties_with_or_without_the_envelope() {
    let source = mono(
        (0..3000)
            .map(|i| {
                let phase = TAU * f64::from(i) / 8000.0;
                ((125.0 * phase).sin() + (750.0 * phase).sin() + (2500.0 * phase).sin()) as f32
                    * 0.25
            })
            .collect(),
    );
    let mut state = pattern();
    state.steps[1..3].fill(Step::tie());
    state.steps[0].filter_mod = -100;
    state.steps[2].filter_mod = 100;
    state.effects.filter.enabled = true;
    state.effects.filter.cutoff_hz = 625.0;
    for depth in [0.0, 0.12] {
        state.filter_env_amount = depth;
        let output = render(&source, &state).unwrap();
        // Skip the 8 ms slew and measure 512 frames inside each step.
        let [low, base, high] = [256, 1256, 2256]
            .map(|start| centroid_hz(&output.samples[start..start + 512], output.sample_rate));
        assert!(
            base > low * 1.5 && high > base * 1.5,
            "{depth}, {low}, {base}, {high}"
        );
    }
}

fn generated_step(bits: u64) -> Step {
    let [flags, pitch, velocity, chance, timing, flam, roll, cutoff] = bits.to_le_bytes();
    Step {
        trig: match flags % 5 {
            0 => Trig::Rest,
            1 => Trig::Tie,
            _ => Trig::Note((pitch % 97) as i8 - 48),
        },
        velocity: 1 + velocity % 100,
        accent: flags & 8 != 0,
        slide: flags & 16 != 0,
        probability: chance % 101,
        micro_timing: (timing % 101) as i8 - 50,
        flam: flam % 4,
        roll: roll % 8,
        filter_mod: (i16::from(cutoff % 201) - 100) as i8,
    }
}

type Rhythm = (u8, u8, u8, u8);

fn check_render(seed: u64, synth: bool, rate: u8, rhythm: Rhythm, steps: Vec<u64>) {
    let (tempo, length, gate, swing) = rhythm;
    let mut state = StepSynthState {
        pattern_seed: seed.max(1),
        bpm: 120.0 + f64::from(tempo % 121),
        length: [1, 3, 5, 8, 12, 16, 32, 64][usize::from(length % 8)],
        gate: 5 + gate % 96,
        swing: 50 + swing % 26,
        source_mode: if synth {
            SourceMode::Synth
        } else {
            SourceMode::Sample
        },
        loop_source: seed & 1 != 0,
        ..Default::default()
    };
    for (step, bits) in state.steps.iter_mut().zip(steps.into_iter().cycle()) {
        *step = generated_step(bits);
    }
    state.effects.filter.enabled = seed & 2 != 0;
    state.filter_env_amount = f32::from(rate) / 255.0;
    let mut source = mono(vec![0.5; 256]);
    source.sample_rate = [8000, 11_025, 16_000][usize::from(rate % 3)];
    let pcm = render(&source, &state).unwrap();
    let bars = (1..=64)
        .find(|n| (n * 16) % u32::from(state.length) == 0)
        .unwrap();
    let frames =
        (f64::from(source.sample_rate) * 240.0 * f64::from(bars) / state.bpm).round() as u64;
    assert_eq!(pcm.frames(), frames);
    assert_eq!(pcm.sample_rate, source.sample_rate);
    pcm.validate().unwrap();
    assert!(pcm.samples == render(&source, &state).unwrap().samples);
}

#[test]
fn expressive_patterns_render_exact_finite_repeatable_loops() {
    QuickCheck::new()
        .rng(Gen::from_size_and_seed(BAR_STEPS + 1, 0x7d1a_930b))
        .tests(32)
        .quickcheck(check_render as fn(u64, bool, u8, Rhythm, Vec<u64>));
}
