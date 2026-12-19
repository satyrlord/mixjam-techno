use super::{
    edit::{Line, Scale},
    transforms::{Transform, apply_drum_transform, apply_transform},
    *,
};
use quickcheck::{Gen, QuickCheck};

const LINE: Line = Line {
    scale: Scale::Chromatic,
    root: 0,
    octave: 0,
};

// Each tuple is a start, a duration in steps and a pitch relative to the source.
type Event = (usize, usize, i8);

fn phrase(length: u8, notes: &[Event]) -> StepSynthState {
    let mut state = StepSynthState {
        length,
        steps: vec![Step::default(); STEPS],
        ..Default::default()
    };
    for &(start, duration, pitch) in notes {
        state.steps[start] = Step::note(pitch);
        state.steps[start + 1..start + duration].fill(Step::tie());
    }
    state
}

fn events(state: &StepSynthState) -> Vec<Event> {
    let steps = &state.steps[..usize::from(state.length)];
    steps
        .iter()
        .enumerate()
        .filter_map(|(i, step)| {
            let Trig::Note(pitch) = step.trig else {
                return None;
            };
            Some((i, edit::note_end(steps, i) + 1 - i, pitch))
        })
        .collect()
}

fn assert_valid(state: &StepSynthState) {
    state.validate().unwrap();
    let covered = edit::covers(&state.steps);
    for (i, step) in state.steps.iter().enumerate() {
        assert!(
            step.trig != Trig::Tie || covered[i].is_some(),
            "orphan tie at {i}"
        );
    }
}

fn apply(state: &mut StepSynthState, op: Transform) -> bool {
    apply_transform(state, None, op, LINE, 42)
}

#[test]
fn fixed_transforms_map_whole_notes_and_clip_at_the_loop_end() {
    use Transform::*;
    let original = phrase(16, &[(0, 2, 0), (4, 2, 4), (8, 4, 7)]);
    let compressed = vec![(0, 1, 0), (2, 1, 4), (4, 2, 7)];
    for (op, length, expected) in [
        (Reverse, 16, vec![(4, 4, 7), (10, 2, 4), (14, 2, 0)]),
        (
            Invert {
                pivot: None,
                snap: false,
            },
            16,
            vec![(0, 2, 8), (4, 2, 4), (8, 4, 1)],
        ),
        (Transpose(80), 16, vec![(0, 2, 48), (4, 2, 48), (8, 4, 48)]),
        (Shift(-2), 16, vec![(2, 2, 4), (6, 4, 7), (14, 2, 0)]),
        (Legato, 16, vec![(0, 4, 0), (4, 4, 4), (8, 8, 7)]),
        (DoubleTime, 16, compressed.clone()),
        (HalfTime, 16, vec![(0, 4, 0), (8, 4, 4)]),
        (Stretch(8), 8, compressed),
        (Stretch(11), 11, vec![(0, 1, 0), (2, 1, 4), (5, 2, 7)]),
    ] {
        let mut state = original.clone();
        assert!(apply(&mut state, op));
        assert_eq!(state.length, length);
        assert_eq!(events(&state), expected);
        assert_valid(&state);
    }
}

#[test]
fn reverse_carries_the_attack_and_shift_wraps_only_the_start() {
    let mut state = phrase(16, &[(0, 4, -5)]);
    let head = Step {
        velocity: 37,
        accent: true,
        slide: true,
        probability: 43,
        micro_timing: -21,
        roll: 4,
        flam: 2,
        ..state.steps[0]
    };
    state.steps[0] = head;
    state.steps[63] = Step::note(7);
    assert!(apply(&mut state, Transform::Reverse));
    assert_eq!(state.steps[12], head);
    assert!(apply(&mut state, Transform::Shift(3)));
    assert_eq!(events(&state), [(15, 1, -5)]);
    assert_eq!(state.steps[15], head);
    assert_eq!(state.steps[63], Step::note(7));
    assert_valid(&state);
}

#[test]
fn collisions_keep_the_lower_note_and_its_own_velocity() {
    let mut state = phrase(8, &[(0, 1, 6), (1, 3, -2), (6, 1, 0)]);
    state.steps[1].velocity = 19;
    assert!(apply(&mut state, Transform::DoubleTime));
    assert_eq!(events(&state), [(0, 1, -2), (3, 1, 0)]);
    assert_eq!(state.steps[0].velocity, 19);
    assert!(apply(&mut state, Transform::Stretch(1)));
    assert_eq!(events(&state), [(0, 1, -2)]);
    assert!(apply(&mut state, Transform::Stretch(64)));
    assert_eq!(events(&state), [(0, 64, -2)]);
    assert_valid(&state);
}

#[test]
fn pitch_edits_saturate_and_inversion_can_follow_a_nonzero_scale_root() {
    let mut state = phrase(3, &[(0, 1, -48), (1, 1, 0), (2, 1, 48)]);
    let line = Line {
        scale: Scale::MinorPentatonic,
        root: 3,
        octave: 0,
    };
    let invert = Transform::Invert {
        pivot: Some(2),
        snap: true,
    };
    assert!(apply_transform(&mut state, None, invert, line, 0));
    assert_eq!(state.steps[1].trig, Trig::Note(3));
    for (_, _, pitch) in events(&state) {
        assert!(line.scale.contains(line.root, pitch));
    }
    for (offset, pitch) in [(i8::MIN, -48), (i8::MAX, 48)] {
        assert!(apply(&mut state, Transform::Transpose(offset)));
        assert!(state.steps[..3].iter().all(|s| s.trig == Trig::Note(pitch)));
    }
    let mut negative = phrase(2, &[(0, 1, -7), (1, 1, 0)]);
    assert!(apply(
        &mut negative,
        Transform::Invert {
            pivot: None,
            snap: false
        }
    ));
    assert_eq!(events(&negative), [(0, 1, 1), (1, 1, -6)]);
}

#[test]
fn selection_has_its_own_origin_and_includes_both_ends() {
    let mut state = phrase(12, &[(1, 1, 1), (2, 1, 2), (7, 1, 7), (8, 1, 8)]);
    let selection = Some((2, 7));
    assert!(apply_transform(
        &mut state,
        selection,
        Transform::Transpose(3),
        LINE,
        1
    ));
    assert!(apply_transform(
        &mut state,
        selection,
        Transform::Shift(1),
        LINE,
        1
    ));
    assert_eq!(
        events(&state),
        [(1, 1, 1), (2, 1, 10), (3, 1, 5), (8, 1, 8)]
    );
    assert_eq!(state.length, 12);
}

#[test]
fn selected_stretch_clears_the_spare_steps_and_keeps_the_loop_length() {
    let mut state = phrase(12, &[(1, 1, 1), (2, 2, 2), (6, 4, 6), (10, 1, 10)]);
    let selection = Some((2, 9));
    assert!(apply_transform(
        &mut state,
        selection,
        Transform::Stretch(4),
        LINE,
        0
    ));
    assert_eq!(state.length, 12);
    assert_eq!(
        events(&state),
        [(1, 1, 1), (2, 1, 2), (4, 2, 6), (10, 1, 10)]
    );
    assert_eq!(state.steps[6..10], [Step::default(); 4]);
    assert!(!apply_transform(
        &mut state,
        selection,
        Transform::Stretch(64),
        LINE,
        0
    ));
}

#[test]
fn selections_clip_to_the_stored_steps_and_can_address_hidden_notes() {
    let mut state = phrase(8, &[(0, 1, 1), (63, 1, 3)]);
    let op = Transform::Transpose(1);
    assert!(!apply_transform(
        &mut state,
        Some((64, usize::MAX)),
        op,
        LINE,
        0
    ));
    assert!(apply_transform(
        &mut state,
        Some((usize::MAX, 63)),
        op,
        LINE,
        0
    ));
    assert_eq!(state.steps[63], Step::note(4));
    assert_eq!(events(&state), [(0, 1, 1)]);
}

#[test]
fn shifting_a_selection_does_not_transfer_an_incoming_tie_to_another_note() {
    let mut state = phrase(8, &[(0, 3, -4), (3, 2, 7)]);
    let selection = Some((1, 4));
    assert!(!apply_transform(
        &mut state,
        selection,
        Transform::Shift(4),
        LINE,
        0
    ));
    assert_eq!(events(&state), [(0, 3, -4), (3, 2, 7)]);
    assert!(apply_transform(
        &mut state,
        selection,
        Transform::Shift(2),
        LINE,
        0
    ));
    assert_eq!(events(&state), [(0, 1, -4), (1, 2, 7)]);
}

#[test]
fn timing_changes_only_detach_tails_that_lose_their_attack() {
    let original = phrase(8, &[(0, 1, 1), (1, 3, 2)]);
    for op in [Transform::Reverse, Transform::Shift(1)] {
        let mut state = original.clone();
        state.steps[62] = Step::tie();
        assert!(apply_transform(&mut state, Some((0, 1)), op, LINE, 0));
        assert_eq!(events(&state), [(0, 1, 2), (1, 1, 1)]);
        assert_eq!(state.steps[62], Step::tie());
    }
    let mut state = original.clone();
    assert!(!apply_transform(
        &mut state,
        Some((2, 2)),
        Transform::Reverse,
        LINE,
        0
    ));
    assert_eq!(state, original);
    assert!(apply_transform(
        &mut state,
        Some((0, 1)),
        Transform::Transpose(1),
        LINE,
        0
    ));
    assert_eq!(events(&state), [(0, 1, 2), (1, 3, 3)]);
}

#[test]
fn tools_leave_filter_automation_on_the_original_grid() {
    let mut source = phrase(12, &[(1, 4, 0), (7, 1, 3)]);
    for (i, step) in source.steps.iter_mut().enumerate() {
        step.filter_mod = i as i8 - 30;
    }
    for op in operations(2, 0.5, 8) {
        let mut s = source.clone();
        apply(&mut s, op);
        for (old, new) in source.steps.iter().zip(&s.steps) {
            assert_eq!(old.filter_mod, new.filter_mod, "{op:?}");
        }
    }
}

#[test]
fn a_selection_cut_through_two_held_notes_never_leaves_a_detached_tie() {
    let original = phrase(16, &[(2, 4, 3), (6, 5, -2), (13, 1, 9)]);
    for op in operations(2, 0.5, 3) {
        let mut state = original.clone();
        apply_transform(&mut state, Some((4, 7)), op, LINE, 42);
        assert_valid(&state);
        assert_eq!(state.steps[..4], original.steps[..4]);
        assert_eq!(state.steps[11..], original.steps[11..]);
    }
}

fn euclidean(cycle_len: u8, pulses: u8, rotation: i32) -> Transform {
    Transform::Euclidean {
        cycle_len,
        pulses,
        rotation,
    }
}

#[test]
fn euclidean_masks_repeat_from_the_selection_and_stop_after_a_partial_cycle() {
    let mut state = phrase(16, &[]);
    assert!(apply(&mut state, euclidean(8, 3, 0)));
    assert_eq!(edit::note_steps(&state.steps), [0, 3, 6, 8, 11, 14]);
    assert!(apply(&mut state, euclidean(8, 3, 1)));
    assert_eq!(edit::note_steps(&state.steps), [1, 4, 7, 9, 12, 15]);
    let mut selected = phrase(16, &[(0, 1, 6), (8, 1, -9), (13, 1, 0)]);
    let range = Some((1, 10));
    let line = Line {
        root: 5,
        octave: -1,
        ..LINE
    };
    selected.steps[2].filter_mod = -19;
    assert!(apply_transform(
        &mut selected,
        range,
        euclidean(8, 3, -7),
        line,
        1
    ));
    assert_eq!(edit::note_steps(&selected.steps), [0, 2, 5, 8, 10, 13]);
    assert_eq!(
        selected.steps[2],
        Step {
            velocity: 80,
            filter_mod: -19,
            ..Step::note(-7)
        }
    );
    assert_eq!(selected.steps[8].trig, Trig::Note(-9));
    assert!(apply_transform(
        &mut selected,
        range,
        euclidean(8, 0, 0),
        LINE,
        1
    ));
    assert_eq!(edit::note_steps(&selected.steps), [0, 13]);
    assert!(apply(&mut selected, euclidean(255, 255, 0)));
    assert_eq!(
        edit::note_steps(&selected.steps),
        (0..16).collect::<Vec<_>>()
    );
}

#[test]
fn randomise_blends_the_note_lanes_without_moving_attacks_or_filter_modulation() {
    let mut original = phrase(8, &[(2, 3, -4)]);
    original.steps[2].velocity = 80;
    original.steps[2].filter_mod = 79;
    for (strength, velocity, flags, probability, micro_timing, roll) in
        [(0.5, 57, false, 92, -7, 1), (1.0, 34, true, 84, -15, 2)]
    {
        let mut state = original.clone();
        assert!(apply(&mut state, Transform::Randomise { strength }));
        assert_eq!(events(&state), [(2, 3, -4)]);
        assert_eq!(
            state.steps[2],
            Step {
                velocity,
                accent: flags,
                slide: flags,
                probability,
                micro_timing,
                flam: 1,
                roll,
                ..original.steps[2]
            }
        );
    }
}

#[test]
fn humanize_has_independent_amounts_and_saturates_both_lanes() {
    for (seed, timing, velocity, before, expected) in [
        (42, 0.0, 1.0, (0, 51), (0, 62)),
        (42, 1.0, 0.0, (0, 51), (-8, 51)),
        (42, 1.0, 1.0, (-49, 99), (-50, 100)),
        (3, 1.0, 1.0, (49, 2), (50, 1)),
    ] {
        let mut state = phrase(1, &[(0, 1, 5)]);
        (state.steps[0].micro_timing, state.steps[0].velocity) = before;
        let op = Transform::Humanize { timing, velocity };
        assert!(apply_transform(&mut state, None, op, LINE, seed));
        let head = state.steps[0];
        assert_eq!((head.micro_timing, head.velocity), expected);
        assert_eq!(events(&state), [(0, 1, 5)]);
    }
}

#[test]
fn variation_moves_a_held_note_clips_it_and_obeys_the_scale() {
    let mut state = phrase(16, &[(0, 3, 0)]);
    let op = Transform::Variation { similarity: 0.0 };
    let line = Line {
        scale: Scale::MinorPentatonic,
        root: 2,
        octave: 0,
    };
    assert!(apply_transform(&mut state, None, op, line, 42));
    assert_eq!(events(&state), [(15, 1, -3)]);
    assert_eq!(
        state.steps[15],
        Step {
            velocity: 78,
            accent: true,
            slide: true,
            probability: 20,
            micro_timing: -3,
            flam: 1,
            roll: 5,
            ..Step::note(-3)
        }
    );
    assert_valid(&state);
}

#[test]
fn identity_settings_preserve_every_cell_and_report_no_change() {
    let mut state = phrase(16, &[(1, 3, 1), (8, 1, -3)]);
    state.steps[0].filter_mod = -37;
    state.steps[1].roll = 6;
    state.steps[2].velocity = 38;
    let original = state.clone();
    for op in [
        Transform::Randomise { strength: 0.0 },
        Transform::Humanize {
            timing: 0.0,
            velocity: 0.0,
        },
        Transform::Variation { similarity: 1.0 },
        Transform::Transpose(0),
        Transform::Shift(-32),
        Transform::Stretch(16),
    ] {
        assert!(!apply(&mut state, op));
        assert_eq!(state, original);
    }
}

fn operations(shift: i32, amount: f32, target: u8) -> [Transform; 12] {
    use Transform::*;
    [
        euclidean(7, 3, shift),
        Randomise { strength: amount },
        Humanize {
            timing: amount,
            velocity: amount,
        },
        Variation { similarity: amount },
        Reverse,
        Invert {
            pivot: Some(shift as i8),
            snap: true,
        },
        Transpose(shift as i8),
        DoubleTime,
        HalfTime,
        Shift(shift),
        Legato,
        Stretch(target),
    ]
}

#[test]
fn only_euclidean_creates_notes_in_an_empty_pattern() {
    for length in [1, 64] {
        for op in operations(i32::MIN, 0.5, length) {
            let mut state = phrase(length, &[]);
            let fills = matches!(op, Transform::Euclidean { .. });
            assert_eq!(apply(&mut state, op), fills);
            assert_eq!(events(&state).is_empty(), !fills);
            assert_valid(&state);
        }
    }
}

fn generated(length: u8, data: &[u16], ties: bool) -> StepSynthState {
    let mut state = phrase(length % 64 + 1, &[]);
    for (i, &word) in data
        .iter()
        .cycle()
        .take(usize::from(state.length))
        .enumerate()
    {
        state.steps[i] = match word % 5 {
            0 => Step::default(),
            1 if ties && i > 0 && state.steps[i - 1].trig != Trig::Rest => Step::tie(),
            _ => Step {
                velocity: (word % 100 + 1) as u8,
                slide: word & 8 != 0,
                ..Step::note((word % 97) as i8 - 48)
            },
        };
    }
    state
}

fn check_edits(seed: u64, length: u8, data: Vec<u16>, shift: i32, amount: u8, target: u8) {
    let original = generated(length, &data, true);
    let start = usize::from(target % original.length);
    let end = usize::from(amount % original.length);
    let line = Line {
        scale: Scale::ALL[usize::from(amount) % Scale::ALL.len()],
        root: target % 12,
        octave: 1,
    };
    for range in [None, Some((start.min(end), start.max(end)))] {
        for op in operations(shift, f32::from(amount) / 255.0, target % 64 + 1) {
            let mut state = original.clone();
            let changed = apply_transform(&mut state, range, op, line, seed);
            assert_eq!(changed, state != original);
            assert_valid(&state);
            let mut replay = original.clone();
            apply_transform(&mut replay, range, op, line, seed);
            assert_eq!(state, replay);
        }
    }
}

fn check_shift(length: u8, data: Vec<u16>, shift: i16) {
    let original = generated(length, &data, false);
    let mut state = original.clone();
    apply(&mut state, Transform::Shift(i32::from(shift)));
    apply(&mut state, Transform::Shift(-i32::from(shift)));
    assert_eq!(state, original);
}

fn check_pulses(cycle: u8, pulses: u8, rotation: i32) {
    let cycle = cycle % 64 + 1;
    let pulses = pulses % (cycle + 1);
    let mut state = phrase(64, &[]);
    apply(&mut state, euclidean(cycle, pulses, rotation));
    for chunk in state.steps.chunks_exact(usize::from(cycle)) {
        assert_eq!(edit::note_steps(chunk).len(), usize::from(pulses));
    }
}

#[test]
fn seeded_transforms_preserve_valid_patterns_shift_round_trips_and_cycle_counts() {
    let mut checks = QuickCheck::new().rng(Gen::from_size_and_seed(STEPS + 1, 0x5e3d_1a71));
    checks.quickcheck(check_edits as fn(u64, u8, Vec<u16>, i32, u8, u8));
    checks.quickcheck(check_shift as fn(u8, Vec<u16>, i16));
    checks.quickcheck(check_pulses as fn(u8, u8, i32));
}

fn drum_grid() -> StepSynthState {
    let mut state = StepSynthState::default();
    state.set_source_mode(SourceMode::Drums);
    let kit = state.drums.as_mut().unwrap();
    kit.voices[0].cycle_length = Some(8);
    for row in [0, 1] {
        kit.voices[row].steps[0].trigger = true;
        kit.voices[row].steps[0].velocity = 43;
        kit.voices[row].steps[4].trigger = true;
    }
    kit.filter_mod[0] = 45;
    state
}

#[test]
fn a_loop_tool_without_named_voices_leaves_a_drum_pattern_alone() {
    let mut state = drum_grid();
    state.steps[0] = Step::note(5);
    let before = state.clone();
    for op in [
        Transform::Reverse,
        Transform::Shift(3),
        Transform::Stretch(state.length * 2),
    ] {
        assert!(!apply_transform(&mut state, None, op, LINE, 42));
        assert_eq!(state, before);
    }
}

#[test]
fn stretching_a_fixed_cycle_to_length_keeps_it_independent_of_later_edits() {
    let mut state = drum_grid();
    let stretch = Transform::Stretch(state.length);
    assert!(apply_drum_transform(&mut state, &[0], None, stretch, 42));
    assert!(!apply_drum_transform(&mut state, &[1], None, stretch, 42));
    state.length = 32;
    let rows = &state.active_drums().unwrap().voices;
    assert_eq!(rows[0].cycle_length, Some(16));
    assert_eq!(rows[0].step_index(16), 0);
    assert_eq!(rows[1].cycle_length, None);
    assert_eq!(rows[1].step_index(16), 16);
}

#[test]
fn drum_selections_wrap_over_the_cycle_without_writing_hidden_hits() {
    let mut state = drum_grid();
    let kick = &mut state.active_drums_mut().unwrap().voices[0];
    kick.cycle_length = Some(4);
    kick.steps[4].velocity = 77;
    assert!(apply_drum_transform(
        &mut state,
        &[0],
        Some((0, 15)),
        Transform::Reverse,
        42
    ));
    assert!(state.active_drums().unwrap().voices[0].steps[3].trigger);
    assert!(apply_drum_transform(
        &mut state,
        &[0],
        Some((7, 8)),
        Transform::Shift(1),
        42
    ));
    let lane = &state.active_drums().unwrap().voices[0].steps;
    assert_eq!(lane[0].velocity, 43);
    assert!(lane[4].trigger && lane[4].velocity == 77);
    assert!(lane[5..].iter().all(|hit| !hit.trigger));
}

#[test]
fn drum_edits_respect_each_cycle_and_selected_rows() {
    let mut state = drum_grid();
    let original = state.clone();
    assert!(apply_drum_transform(
        &mut state,
        &[0, 1, 1],
        None,
        Transform::Reverse,
        7
    ));
    let kit = state.active_drums().unwrap();
    assert_eq!(kit.voices[0].steps[7].velocity, 43);
    assert_eq!(kit.voices[1].steps[15].velocity, 43);
    assert!(apply_drum_transform(
        &mut state,
        &[0],
        None,
        Transform::Stretch(4),
        7
    ));
    let kit = state.active_drums().unwrap();
    assert_eq!(kit.voices[0].cycle_length, Some(4));
    assert!(kit.voices[0].steps[3].trigger);
    assert_eq!(kit.voices[1].cycle_length, None);
    assert_eq!(state.length, original.length);
    assert_eq!(state.steps, original.steps);
}

#[test]
fn all_rhythm_tools_apply_to_a_drum_selection_without_editing_pitch_or_the_bus() {
    let original = drum_grid();
    for op in operations(1, 0.5, 4) {
        let mut state = original.clone();
        let edited = apply_drum_transform(&mut state, &[0], Some((0, 5)), op, 42);
        assert_eq!(edited, state != original);
        let kit = state.active_drums().unwrap();
        let before = original.active_drums().unwrap();
        assert_eq!(kit.filter_mod, before.filter_mod);
        assert_eq!(kit.voices[1..], before.voices[1..]);
        assert_eq!(kit.voices[0].steps[6..], before.voices[0].steps[6..]);
        assert_eq!(state.steps, original.steps);
        assert_eq!(edited, !op.pitched_only(), "{op:?}");
        state.validate().unwrap();
    }
}
