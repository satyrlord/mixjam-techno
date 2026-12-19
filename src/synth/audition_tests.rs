use super::*;

fn voice() -> StepSynthState {
    StepSynthState {
        source_mode: SourceMode::Synth,
        osc_waveform: OscWaveform::Triangle,
        ..Default::default()
    }
}

#[test]
fn second_oscillator_settings_are_validated_stored_and_reset_by_presets() {
    let mut state = voice();
    for (mix, cents) in [(0.01, -50.0), (1.0, 50.0), (0.5, 12.5)] {
        state.osc2_mix = mix;
        state.osc2_detune_cents = cents;
        state.validate().unwrap();
        let data = serde_json::to_vec(&state).unwrap();
        assert_eq!(
            serde_json::from_slice::<StepSynthState>(&data).unwrap(),
            state
        );
    }
    for (mix, cents) in [
        (f32::NAN, 0.0),
        (-0.01, 0.0),
        (1.01, 0.0),
        (0.5, f32::INFINITY),
        (0.0, -50.1),
        (0.5, 50.1),
    ] {
        state.osc2_mix = mix;
        state.osc2_detune_cents = cents;
        assert!(state.validate().is_err());
    }
    let preset = &step_synth_presets()[1];
    preset.apply(&mut state);
    assert_eq!((state.osc2_mix, state.osc2_detune_cents), (0.0, 0.0));
    assert_eq!(matching_step_synth_preset(&state), Some("303 Acid Saw"));
    state.osc2_detune_cents = 1.0;
    assert_eq!(matching_step_synth_preset(&state), None);
}

#[test]
fn detuned_oscillators_beat_and_reset_together_on_every_attack() {
    let mut state = voice();
    state.bpm = 120.0;
    state.steps[0] = Step::note(24);
    state.steps[1..4].fill(Step::tie());
    state.steps[4..8].copy_from_slice(&[Step::note(24), Step::tie(), Step::tie(), Step::tie()]);
    let reference = render_standalone(&state).unwrap();
    state.osc2_detune_cents = 33.0;
    let muted = render_standalone(&state).unwrap();
    assert!(reference.samples == muted.samples);
    state.osc2_mix = 0.5;
    let output = render_standalone(&state).unwrap();
    output.validate().unwrap();
    let phrase = output.sample_rate as usize;
    assert!(output.samples[..phrase] == output.samples[phrase..2 * phrase]);
    // At C4, 33 cents gives a difference of about 5 Hz. The two
    // triangles nearly cancel at 100 ms and reinforce at 200 ms.
    let rms = |ms: usize| {
        let start = 2 * (ms - 5) * phrase / 1000;
        let window = &output.samples[start..start + phrase / 50];
        (window.iter().map(|x| x * x).sum::<f32>() / window.len() as f32).sqrt()
    };
    assert!(rms(200) > 0.3 && rms(100) < 0.15 * rms(200));
}

fn check_preview(pcm: &Pcm, rate: u32, channels: u16) {
    pcm.validate().unwrap();
    assert_eq!(pcm.sample_rate, rate);
    assert_eq!(pcm.channels, channels);
    assert_eq!(pcm.frames(), u64::from(rate) * 35 / 100);
    let channels = usize::from(channels);
    assert!(pcm.samples[..channels].iter().all(|&x| x == 0.0));
    assert!(
        pcm.samples[pcm.samples.len() - channels..]
            .iter()
            .all(|&x| x == 0.0)
    );
    assert!(pcm.samples.iter().any(|x| x.abs() > 0.01));
}

#[test]
fn audition_uses_the_voice_and_effects_but_ignores_the_sequence() {
    for rate in [44_100, 48_000] {
        let mut state = voice();
        let first = render_audition_note(None, &state, 7, rate).unwrap();
        check_preview(&first, rate, 2);
        state.steps.fill(Step {
            probability: 0,
            filter_mod: 100,
            ..Step::note(-20)
        });
        state.length = 63;
        let before = state.clone();
        let same = render_audition_note(None, &state, 7, rate).unwrap();
        assert!(same.samples == first.samples);
        let other = render_audition_note(None, &state, 8, rate).unwrap();
        assert!(other.samples != first.samples);
        assert_eq!(state, before);
        state.effects.volume = 0.5;
        let wet = render_audition_note(None, &state, 7, rate).unwrap();
        assert!(
            first
                .samples
                .iter()
                .zip(wet.samples)
                .all(|(&x, y)| (x * 0.5 - y).abs() < 1e-6)
        );
    }
}

#[test]
fn sample_audition_respects_start_loop_rate_and_pitch_and_fades_both_edges() {
    let mut state = StepSynthState {
        start_ms: 10.0,
        loop_source: true,
        ..Default::default()
    };
    let mut source = Pcm {
        sample_rate: 8000,
        channels: 1,
        samples: vec![0.0; 160],
    };
    source.samples[80..120].fill(0.5);
    source.samples[120..].fill(-0.5);
    let pcm = render_audition_note(Some(&source), &state, 12, 16_000).unwrap();
    check_preview(&pcm, 16_000, 1);
    // Twice the source rate and one octave up yield one input frame per output frame.
    assert!((pcm.samples[24] - 0.25).abs() < 1e-6);
    assert_eq!(pcm.samples[60], -0.5);
    assert_eq!(pcm.samples[80], 0.5);
    state.loop_source = false;
    let short = render_audition_note(Some(&source), &state, 12, 16_000).unwrap();
    assert!(short.samples[80..].iter().all(|&x| x == 0.0));
    assert!(render_audition_note(None, &state, 0, 8000).is_err());
    assert!(render_audition_note(None, &voice(), 49, 8000).is_err());
    assert!(render_audition_note(None, &voice(), 0, u32::MAX).is_err());
}
