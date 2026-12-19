use super::*;
use crate::synth::{DrumStep, STEPS, Step, render_standalone};

fn preset(name: &str) -> &'static StepSynthPreset {
    step_synth_presets()
        .iter()
        .find(|p| p.name == name)
        .unwrap()
}

#[test]
fn the_two_leads_and_five_kits_are_distinct_and_render_after_reloading() {
    let mut previous = Vec::new();
    for patch in &step_synth_presets()[8..] {
        let mut state = StepSynthState::default();
        for (i, note) in [(3, 7), (6, -2), (10, 12), (13, 5)] {
            state.steps[i] = Step::note(note);
        }
        let change = patch.apply(&mut state);
        assert_eq!(change.added_groove, patch.drums.is_some());
        assert_eq!(matching_step_synth_preset(&state), Some(patch.name));
        assert!(!state.effects.is_bypassed());
        if patch.source_mode == SourceMode::Synth {
            assert!(state.osc2_mix > 0.0 && state.osc2_mix < 1.0);
            assert!(state.osc2_detune_cents.abs() >= 5.0);
        }
        let pcm = render_standalone(&state).unwrap();
        assert_eq!((pcm.channels, pcm.frames()), (2, 75_600));
        assert!(pcm.samples.iter().any(|v| v.abs() > 0.05), "{}", patch.name);
        assert!(pcm.samples.iter().all(|v| v.abs() <= 1.0));
        let json = serde_json::to_vec(&state).unwrap();
        let loaded: StepSynthState = serde_json::from_slice(&json).unwrap();
        assert_eq!(loaded, state);
        assert!(pcm.samples == render_standalone(&loaded).unwrap().samples);
        assert!(!previous.contains(&pcm.samples));
        previous.push(pcm.samples);
    }
    assert_eq!(previous.len(), 7);
}

#[test]
fn a_starter_groove_stays_inside_length_and_leaves_existing_voices_alone() {
    for patch in step_synth_presets().iter().filter(|p| p.drums.is_some()) {
        for length in [1, 7, 16, 29, 64] {
            let mut state = StepSynthState {
                length,
                ..Default::default()
            };
            assert!(patch.apply(&mut state).added_groove);
            let kit = state.active_drums_mut().unwrap();
            assert!(kit.voices[0].steps[0].trigger);
            for row in &kit.voices {
                assert!(
                    row.steps[usize::from(length)..]
                        .iter()
                        .all(|s| *s == DrumStep::default())
                );
            }
            kit.voices[0].pan = -0.75;
            kit.voices[1].mute = true;
            kit.voices[1].cycle_length = Some(5);
            let before = state.clone();
            assert_eq!(patch.apply(&mut state), PresetChange::default());
            assert_eq!(state, before);
            state.validate().unwrap();
        }
    }
}

#[test]
fn stored_edits_suppress_a_starter_even_outside_the_visible_cycle() {
    let patch = preset("Twin Engine Techno");
    let mut state = StepSynthState::default();
    for edit in 0..4 {
        let mut kit = DrumState::new(DrumKitKind::TwinEngine);
        match edit {
            0 => kit.filter_mod[STEPS - 1] = -12,
            1 => kit.voices[0].cycle_length = Some(9),
            2 => kit.voices[0].steps[STEPS - 1].trigger = true,
            _ => kit.voices[0].steps[STEPS - 1].probability = 37,
        }
        kit.voices[2].sample = Some("my-layer.wav".into());
        state.drums = Some(kit.clone());
        state.source_mode = SourceMode::Synth;
        assert!(!patch.apply(&mut state).added_groove);
        let after = state.active_drums().unwrap();
        assert_eq!(after.voices, kit.voices);
        assert_eq!(after.filter_mod, kit.filter_mod);
    }
}

#[test]
fn applying_a_kit_from_a_pitched_grid_keeps_the_oscillators_and_counts_lost_hits() {
    let mut state = StepSynthState::default();
    preset("Dual Acid Squelch").apply(&mut state);
    let mut old = DrumState::new(DrumKitKind::DustyMosaic);
    old.voices[2].cycle_length = Some(7);
    old.voices[2].steps[6] = DrumStep {
        trigger: true,
        flam: 2,
        ..DrumStep::default()
    };
    old.voices[4].steps[2].trigger = true;
    old.voices[5].steps[61].trigger = true;
    old.filter_mod[4] = -77;
    state.drums = Some(old.clone());
    let saved = state.clone();
    let changes = preset("Tin Electro").apply(&mut state);
    assert_eq!(
        changes,
        PresetChange {
            added_groove: false,
            unmapped: 2
        }
    );
    assert_eq!(state.osc2_mix, saved.osc2_mix);
    assert_eq!(state.osc2_detune_cents, saved.osc2_detune_cents);
    let kit = state.active_drums().unwrap();
    assert_eq!(kit.voices[4].cycle_length, Some(7));
    assert_eq!(kit.voices[4].steps, old.voices[2].steps);
    assert_eq!(kit.filter_mod, old.filter_mod);
    assert_eq!(matching_step_synth_preset(&state), Some("Tin Electro"));
    state.active_drums_mut().unwrap().bus.level = 0.0;
    assert_eq!(matching_step_synth_preset(&state), None);
}
