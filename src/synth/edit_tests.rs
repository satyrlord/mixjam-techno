//! Pattern edits and the board's undo, without a screen.
use super::edit::*;
use super::history::PatternHistory;
use super::*;

/// A pattern of rests, a bar long.
fn empty() -> StepSynthState {
    StepSynthState {
        steps: vec![Step::default(); STEPS],
        ..Default::default()
    }
}

/// A pattern with a note at each `(step, pitch)`.
fn with_notes(notes: &[(usize, i8)]) -> StepSynthState {
    let mut state = empty();
    for (step, pitch) in notes {
        state.steps[*step] = Step::note(*pitch);
    }
    state
}

fn trigs(state: &StepSynthState, steps: std::ops::Range<usize>) -> Vec<Trig> {
    state.steps[steps].iter().map(|step| step.trig).collect()
}

#[test]
fn covers_follow_each_note_through_its_ties() {
    let mut state = with_notes(&[(0, 3), (4, -2)]);
    state.steps[1] = Step::tie();
    state.steps[2] = Step::tie();
    let covers = covers(&state.steps);
    assert_eq!(
        &covers[..5],
        &[
            Some((0, 3)),
            Some((0, 3)),
            Some((0, 3)),
            None,
            Some((4, -2))
        ]
    );
    assert_eq!(note_end(&state.steps, 0), 2);
    assert_eq!(note_end(&state.steps, 4), 4);
    assert_eq!(note_steps(&state.steps), vec![0, 4]);
}

#[test]
fn note_edits_place_clear_and_flag_a_note() {
    let mut state = with_notes(&[(0, 0)]);
    state.steps[1] = Step::tie();
    NoteEdit::Accent(0).apply(&mut state);
    NoteEdit::Slide(0).apply(&mut state);
    assert!(state.steps[0].accent && state.steps[0].slide);
    NoteEdit::Place { step: 0, note: 7 }.apply(&mut state);
    assert_eq!(
        state.steps[0].trig,
        Trig::Note(7),
        "A new pitch replaces the note."
    );
    NoteEdit::Clear(0).apply(&mut state);
    assert_eq!(state.steps[0], Step::default());
    assert_eq!(
        state.steps[1].trig,
        Trig::Rest,
        "Clearing a note clears its ties."
    );
}

#[test]
fn clearing_a_tie_cannot_leave_a_silent_probability_or_hidden_repeats() {
    let mut state = with_notes(&[(0, 0), (1, 7)]);
    state.steps[1].probability = 0;
    state.steps[1].roll = 7;
    state.steps[1].filter_mod = 50;
    NoteEdit::Tie {
        snapshot: state.steps.clone(),
        head: 0,
        end: 2,
    }
    .apply(&mut state);
    assert_eq!(
        state.steps[1],
        Step {
            filter_mod: 50,
            ..Step::tie()
        }
    );
    NoteEdit::Clear(0).apply(&mut state);
    assert_eq!(
        state.steps[1],
        Step {
            filter_mod: 50,
            ..Step::default()
        }
    );
    NoteEdit::Place { step: 1, note: 12 }.apply(&mut state);
    assert_eq!(
        state.steps[1],
        Step {
            filter_mod: 50,
            ..Step::note(12)
        }
    );
    assert_eq!(state.notes().len(), 1);
}

#[test]
fn a_tie_extends_or_shortens_from_the_drag_snapshot_and_replaces_covered_notes() {
    let mut state = with_notes(&[(0, 0), (3, 5)]);
    state.steps[4] = Step::tie();
    let snapshot = state.steps.clone();
    NoteEdit::Tie {
        snapshot: snapshot.clone(),
        head: 0,
        end: 3,
    }
    .apply(&mut state);
    assert_eq!(
        trigs(&state, 0..6),
        vec![
            Trig::Note(0),
            Trig::Tie,
            Trig::Tie,
            Trig::Tie,
            Trig::Rest,
            Trig::Rest,
        ]
    );
    // Dragging back shortens the note from the same snapshot.
    NoteEdit::Tie {
        snapshot,
        head: 0,
        end: 1,
    }
    .apply(&mut state);
    assert_eq!(
        trigs(&state, 0..5),
        vec![
            Trig::Note(0),
            Trig::Tie,
            Trig::Rest,
            Trig::Note(5),
            Trig::Tie,
        ]
    );
    assert!(state.validate().is_ok());
}

#[test]
fn bar_actions_copy_forward_and_clear_one_bar() {
    let mut state = with_notes(&[(0, 5), (20, 1)]);
    assert_eq!(copy_target(0), Some(1));
    assert!(copy_bar(&mut state, 0));
    assert_eq!(state.steps[16], Step::note(5));
    assert_eq!(
        state.steps[20],
        Step::default(),
        "Copy replaces the target bar."
    );
    let before = state.clone();
    assert_eq!(copy_target(BARS - 1), None);
    assert!(
        !copy_bar(&mut state, BARS - 1),
        "The last bar has no bar after it."
    );
    assert_eq!(state, before);
    assert!(!bar_is_empty(&state, 1));
    clear_bar(&mut state, 1);
    assert!(bar_is_empty(&state, 1));
    assert_eq!(
        state.steps[0],
        Step::note(5),
        "Clear bar keeps the other bars."
    );
}

#[test]
fn lengths_stay_in_range_and_mark_the_bars_in_the_loop() {
    assert_eq!(doubled_length(40), 64);
    assert_eq!(doubled_length(8), 16);
    assert_eq!(halved_length(1), 1);
    assert_eq!(halved_length(9), 4);
    assert_eq!(clamp_length(-5), 1);
    assert_eq!(clamp_length(500), 64);
    assert_eq!(bar_in_loop(24, 0), 1.0);
    assert_eq!(bar_in_loop(24, 1), 0.5);
    assert_eq!(bar_in_loop(24, 2), 0.0);
}

#[test]
fn double_length_repeats_the_loop_into_empty_steps_only() {
    let mut state = with_notes(&[(0, 0), (5, 7)]);
    state.length = 12;
    assert!(double_length(&mut state));
    assert_eq!(state.length, 24);
    assert_eq!(state.steps[12], state.steps[0]);
    assert_eq!(state.steps[17], state.steps[5]);
    // At 40 steps only the first 24 fit before the longest length.
    state.length = 40;
    assert!(double_length(&mut state));
    assert_eq!(state.length, 64);
    assert_eq!(state.steps[40], state.steps[0]);
    assert!(!double_length(&mut state), "64 is the longest length.");
    // Notes that Halve length hid come back unchanged.
    let mut state = with_notes(&[(0, 0), (20, 9)]);
    state.length = 16;
    assert!(double_length(&mut state));
    assert_eq!(state.steps[16], Step::default());
    assert_eq!(state.steps[20], Step::note(9));
}

#[test]
fn lane_edits_apply_to_the_selected_notes_and_keep_level_differences() {
    let mut state = with_notes(&[(0, 0), (1, 2), (3, 4)]);
    state.steps[0].velocity = 40;
    state.steps[1].velocity = 70;
    let selection = Some((0, 2));
    let velocity = LaneTarget {
        lane: Lane::Velocity,
        voice: 0,
        selection,
    };
    let accent = LaneTarget {
        lane: Lane::Accent,
        ..velocity
    };
    assert_eq!(velocity.targets(&state, 1), vec![0, 1]);
    assert_eq!(velocity.targets(&state, 3), vec![3]);
    assert!(velocity.mixed(&state));
    assert!(!accent.mixed(&state));
    velocity.set(&mut state, 0, Some(40), 39);
    assert_eq!((state.steps[0].velocity, state.steps[1].velocity), (39, 69));
    accent.set(&mut state, 0, Some(0), 1);
    assert!(state.steps[0].accent && state.steps[1].accent && !state.steps[3].accent);
    // A level never leaves its range, and rests take no lane value.
    velocity.set(&mut state, 0, Some(1), 100);
    assert!(!velocity.set(&mut state, 2, None, 25));
    assert_eq!(state.steps[0].velocity, 100);
    assert_eq!(state.steps[2], Step::default());
    // Without a start level, every target takes the same level.
    velocity.set(&mut state, 0, None, 55);
    assert_eq!((state.steps[0].velocity, state.steps[1].velocity), (55, 55));
}

#[test]
fn repeated_drum_lane_edits_touch_each_trigger_once_and_leave_pitches_alone() {
    let mut state = with_notes(&[(0, 7), (1, -3)]);
    let pitches = state.steps.clone();
    state.set_source_mode(SourceMode::Drums);
    let kit = state.active_drums_mut().unwrap();
    let row = &mut kit.voices[1];
    row.cycle_length = Some(4);
    for (i, v) in [(0, 40), (2, 72)] {
        row.steps[i].trigger = true;
        row.steps[i].velocity = v;
    }
    let velocity = LaneTarget {
        voice: 1,
        lane: Lane::Velocity,
        selection: Some((0, 15)),
    };
    assert!(velocity.mixed(&state));
    assert!(velocity.set(&mut state, 6, Some(72), 82));
    assert_eq!(
        (velocity.value(&state, 0), velocity.value(&state, 14)),
        (50, 82)
    );
    assert!(velocity.set(&mut state, 12, None, 65));
    assert!(!velocity.mixed(&state));
    assert_eq!(velocity.value(&state, 2), 65);
    let kit = state.active_drums().unwrap();
    assert!(!kit.voices[1].steps[6].trigger);
    assert!(!kit.voices[0].steps[0].trigger);
    assert_eq!(state.steps, pitches);
}

#[test]
fn each_numeric_lane_clamps_signed_input_to_its_saved_range() {
    let mut state = with_notes(&[(0, 7), (1, -3)]);
    for lane in Lane::NUMERIC {
        let target = LaneTarget {
            lane,
            voice: 0,
            selection: Some((0, 1)),
        };
        let (low, high) = lane.range().into_inner();
        let original = target.value(&state, 0);
        assert!(!target.has_data(&state));
        target.set(&mut state, 0, Some(i32::MAX), i32::MIN);
        assert_eq!(target.value(&state, 1), low);
        target.set(&mut state, 1, Some(i32::MIN), i32::MAX);
        assert_eq!(target.value(&state, 0), high);
        assert_eq!(target.has_data(&state), original != high);
        target.set(&mut state, 1, None, original);
        assert_eq!(state, with_notes(&[(0, 7), (1, -3)]));
        assert!(!target.set(&mut state, STEPS, None, low));
    }
}

#[test]
fn filter_changes_survive_note_edits_and_follow_the_grid_through_silence() {
    let mut state = with_notes(&[(0, 0), (3, 5)]);
    state.steps[1] = Step::tie();
    let filter = LaneTarget {
        lane: Lane::FilterMod,
        voice: 0,
        selection: Some((0, 2)),
    };
    assert!(filter.set(&mut state, 1, None, -55));
    assert!(!filter.mixed(&state));
    assert_eq!(filter.value(&state, 2), -55);
    state.steps[1].filter_mod = 75;
    assert!(filter.mixed(&state));
    assert!(filter.set(&mut state, 2, Some(-55), -10));
    let cutoff = |s: &StepSynthState| [0, 1, 2, 3].map(|i| s.steps[i].filter_mod);
    assert_eq!(cutoff(&state), [-10, 100, -10, 0]);
    NoteEdit::Clear(0).apply(&mut state);
    assert_eq!(cutoff(&state), [-10, 100, -10, 0]);
    let line = Line {
        scale: state.scale,
        root: state.root,
        octave: 0,
    };
    randomise(&mut state, line, 44);
    assert_eq!(cutoff(&state), [-10, 100, -10, 0]);
    clear_bar(&mut state, 0);
    assert!(!filter.has_data(&state));
}

#[test]
fn drum_timing_uses_the_voice_cycle_and_filter_mod_uses_the_kit_grid() {
    let mut state = empty();
    state.steps[1].filter_mod = 30;
    state.set_source_mode(SourceMode::Drums);
    let voice = &mut state.active_drums_mut().unwrap().voices[1];
    voice.cycle_length = Some(3);
    for (i, timing) in [(0, -30), (1, 25)] {
        voice.steps[i].trigger = true;
        voice.steps[i].micro_timing = timing;
    }
    let timing = LaneTarget {
        lane: Lane::MicroTiming,
        voice: 1,
        selection: Some((2, 8)),
    };
    assert!(timing.has_data(&state));
    let start = timing.levels(&state);
    assert!(timing.set(&mut state, 3, Some(-30), 10));
    assert_eq!(
        [0, 1, 3, 7].map(|s| timing.value(&state, s)),
        [10, 50, 10, 50]
    );
    assert!(timing.set_from(&mut state, &start, 3, -20));
    assert_eq!([0, 1].map(|s| timing.value(&state, s)), [-20, 35]);
    assert_eq!(timing.length(&state), 3);
    assert!(!timing.set(&mut state, 2, None, 50));
    let slide = LaneTarget {
        lane: Lane::Slide,
        ..timing
    };
    assert!(!slide.set(&mut state, 3, None, 1));
    let filter = LaneTarget {
        lane: Lane::FilterMod,
        ..timing
    };
    assert_eq!(filter.length(&state), 16);
    assert!(!filter.has_data(&state));
    assert!(filter.set(&mut state, 4, None, -71));
    let other = LaneTarget { voice: 0, ..filter };
    assert_eq!(
        [0, 1, 2, 4, 8, 9].map(|i| other.value(&state, i)),
        [0, 0, -71, -71, -71, 0]
    );
    assert_eq!(timing.value(&state, 0), -20);
    assert_eq!(state.steps[1].filter_mod, 30);
    assert!(state.validate().is_ok());
}

#[test]
fn lane_indicators_include_hidden_values_only_on_the_active_grid_or_voice() {
    let mut state = empty();
    let roll = LaneTarget {
        lane: Lane::Roll,
        voice: 0,
        selection: None,
    };
    state.steps[63] = Step {
        roll: 2,
        ..Step::note(0)
    };
    assert!(roll.has_data(&state));
    state.set_source_mode(SourceMode::Drums);
    assert!(!roll.has_data(&state));
    let row = &mut state.active_drums_mut().unwrap().voices[1];
    row.cycle_length = Some(2);
    row.steps[62].trigger = true;
    row.steps[62].roll = 1;
    assert!(!roll.has_data(&state));
    let second = LaneTarget { voice: 1, ..roll };
    assert!(second.has_data(&state));
    assert!(!second.enabled(&state, 62));
    assert_eq!(second.value(&state, 62), 0);
    assert!(
        !LaneTarget {
            voice: usize::MAX,
            ..roll
        }
        .has_data(&state)
    );
}

#[test]
fn drum_bar_operations_copy_every_voice_and_cutoff_but_keep_the_other_grid() {
    let mut state = with_notes(&[(2, 3), (50, 11)]);
    let pitched = state.steps.clone();
    state.set_source_mode(SourceMode::Drums);
    assert!(pattern_is_empty(&state));
    let kit = state.active_drums_mut().unwrap();
    kit.filter_mod[5] = 77;
    kit.voices[0].steps[1].trigger = true;
    kit.voices[2].steps[5].trigger = true;
    kit.voices[2].steps[5].roll = 3;
    assert!(copy_bar(&mut state, 0));
    assert!(!bar_is_empty(&state, 1));
    assert!(fill_bars(&mut state, 1));
    assert!(!fill_bars(&mut state, 1));
    assert_eq!(state.active_drums().unwrap().filter_mod[53], 77);
    assert_eq!(state.active_drums().unwrap().voices[2].steps[37].roll, 3);
    clear_bar(&mut state, 1);
    assert!(bar_is_empty(&state, 1));
    assert!(!pattern_is_empty(&state));
    assert!(double_length(&mut state));
    assert_eq!(state.active_drums().unwrap().voices[2].steps[21].roll, 3);
    clear_pattern(&mut state);
    assert!(pattern_is_empty(&state));
    assert_eq!(state.steps, pitched);
}

#[test]
fn bar_commands_preserve_wrapped_voice_hits_and_steps_hidden_by_a_short_cycle() {
    let mut state = StepSynthState::default();
    state.set_source_mode(SourceMode::Drums);
    let kit = state.active_drums_mut().unwrap();
    kit.voices[0].cycle_length = Some(4);
    kit.voices[0].steps[0].trigger = true;
    kit.voices[0].steps[17].trigger = true;
    let original = kit.voices[0].clone();
    assert!(bar_is_empty(&state, 1));
    assert!(!fill_bars(&mut state, 1));
    clear_bar(&mut state, 1);
    assert!(copy_bar(&mut state, 0));
    assert_eq!(state.active_drums().unwrap().voices[0], original);
    clear_pattern(&mut state);
    assert!(pattern_is_empty(&state));
}

#[test]
fn a_fixed_cycle_does_not_block_or_change_when_length_doubles() {
    let mut state = StepSynthState::default();
    state.set_source_mode(SourceMode::Drums);
    let kit = state.active_drums_mut().unwrap();
    kit.filter_mod[2] = 30;
    kit.voices[0].steps[0].trigger = true;
    kit.voices[1].cycle_length = Some(32);
    kit.voices[1].steps[25].trigger = true;
    let original = kit.voices[1].clone();
    assert!(double_length(&mut state));
    let kit = state.active_drums().unwrap();
    assert_eq!(kit.filter_mod[18], 30);
    assert!(kit.voices[0].steps[16].trigger);
    assert_eq!(kit.voices[1], original);
}

#[test]
fn random_drum_grooves_are_repeatable_and_keep_hidden_hits_and_controls() {
    let mut state = StepSynthState::default();
    state.set_source_mode(SourceMode::Drums);
    let kit = state.active_drums_mut().unwrap();
    kit.voices[1].cycle_length = Some(5);
    kit.voices[1].tune = -5;
    kit.voices[1].steps[5].trigger = true;
    let mut copy = state.clone();
    let line = Line {
        scale: Scale::Major,
        root: 2,
        octave: 1,
    };
    assert_eq!(
        randomise(&mut state, line, 23),
        randomise(&mut copy, line, 23)
    );
    assert_eq!(copy, state);
    let kit = state.active_drums().unwrap();
    assert!(kit.voices[0].steps[0].trigger);
    assert!(kit.voices[1].steps[5].trigger);
    assert_eq!(kit.voices[1].tune, -5);
    state.validate().unwrap();
}

#[test]
fn fill_copies_a_bar_everywhere_and_clear_empties_the_pattern() {
    let mut state = with_notes(&[(17, 3), (20, -2)]);
    state.steps[18] = Step::tie();
    assert!(fill_bars(&mut state, 1));
    for bar in 0..BARS {
        let at = bar * BAR_STEPS;
        assert_eq!(state.steps[at + 1], Step::note(3));
        assert_eq!(state.steps[at + 2], Step::tie());
        assert_eq!(state.steps[at + 4], Step::note(-2));
    }
    assert!(!fill_bars(&mut state, 2));
    state.length = 12;
    clear_pattern(&mut state);
    assert!(pattern_is_empty(&state));
    assert_eq!(state.length, 12);
}

#[test]
fn scales_wrap_around_their_root_in_every_octave() {
    // C minor: the root C is 3 semitones above the source pitch A.
    for note in [3, 15, -9, 5, 6] {
        assert!(Scale::Minor.contains(3, note), "{note}");
    }
    assert!(!Scale::Minor.contains(3, 4));
    assert!(Scale::ALL.iter().all(|scale| scale.contains(0, 0)));
    assert_eq!(ROOTS[3], "C");
}

#[test]
fn randomise_writes_a_valid_line_in_the_scale_over_the_length_only() {
    let line = Line {
        scale: Scale::MinorPentatonic,
        root: 0,
        octave: -1,
    };
    let mut state = with_notes(&[(40, 9)]);
    state.length = 24;
    let mut again = state.clone();
    let next = randomise(&mut state, line, 7);
    randomise(&mut again, line, 7);
    assert_eq!(state, again, "The same seed writes the same line.");
    assert_ne!(next, 7);
    assert!(state.validate().is_ok());
    assert!(is_note(&state.steps[0]), "A line starts with a note.");
    for step in &state.steps[..24] {
        if let Trig::Note(note) = step.trig {
            assert!(line.scale.contains(line.root, note) && (-19..=0).contains(&note));
        }
    }
    assert_eq!(
        state.steps[40],
        Step::note(9),
        "Steps after the length keep their notes."
    );
}

#[test]
fn the_pitch_middle_counts_only_notes_within_the_length() {
    let mut state = with_notes(&[(0, -26), (8, -19), (20, 30)]);
    state.length = 16;
    assert_eq!(pitch_middle(&state), Some(-22));
    state.steps.fill(Step::default());
    assert_eq!(pitch_middle(&state), None);
}

#[test]
fn history_makes_a_held_gesture_one_named_step_and_redoes_it() {
    let mut history = PatternHistory::default();
    let mut state = with_notes(&[(0, 0)]);
    let before = state.clone();
    assert!(!history.track(&state, false, true));
    // Three frames of a drag, with the pointer held.
    for end in 1..4 {
        state.steps[end] = Step::tie();
        history.name("Tie");
        history.track(&state, true, true);
    }
    history.track(&state, false, true);
    let tied = state.clone();
    assert!(history.can_undo(false) && !history.can_undo(true));
    assert_eq!(history.undo(&mut state, false), Some("Tie"));
    assert_eq!(state, before);
    assert!(!history.can_undo(false), "The whole drag is one step.");
    assert_eq!(history.undo(&mut state, true), Some("Tie"));
    assert_eq!(state, tied);
    assert_eq!(history.undo(&mut state, true), None);
}

#[test]
fn history_reports_an_outside_change_and_undoes_an_unrecorded_edit() {
    let mut history = PatternHistory::default();
    let mut state = empty();
    history.track(&state, false, true);
    state.steps[0] = Step::note(4);
    assert!(
        history.track(&state, true, false),
        "A load is an outside change."
    );
    history.track(&state, false, true);
    // An edit made this frame is undone before the next observation.
    state.length = 32;
    history.name("the length change");
    history.track(&state, true, true);
    assert_eq!(history.undo(&mut state, false), Some("the length change"));
    assert_eq!(state.length, 16);
    assert_eq!(history.undo(&mut state, false), Some("the pattern change"));
    assert_eq!(state, empty());
}

#[test]
fn note_edits_outside_the_pattern_change_nothing_and_clamp_their_values() {
    let mut state = with_notes(&[(2, 5)]);
    let before = state.clone();
    let snapshot = state.steps.clone();
    for edit in [
        NoteEdit::Place {
            step: STEPS,
            note: 0,
        },
        NoteEdit::Clear(STEPS),
        NoteEdit::Accent(STEPS),
        NoteEdit::Slide(STEPS),
        NoteEdit::Tie {
            snapshot: snapshot.clone(),
            head: STEPS,
            end: STEPS,
        },
        NoteEdit::Tie {
            snapshot: snapshot[..BAR_STEPS].to_vec(),
            head: 2,
            end: 4,
        },
    ] {
        edit.apply(&mut state);
        assert_eq!(state, before);
    }
    NoteEdit::Place { step: 0, note: 100 }.apply(&mut state);
    assert_eq!(state.steps[0].trig, Trig::Note(*NOTE_RANGE.end()));
    // An end before the head ties nothing; one past the pattern stops at its end.
    NoteEdit::Tie {
        snapshot: snapshot.clone(),
        head: 2,
        end: 0,
    }
    .apply(&mut state);
    assert_eq!(note_end(&state.steps, 2), 2);
    NoteEdit::Tie {
        snapshot,
        head: 2,
        end: STEPS + 5,
    }
    .apply(&mut state);
    assert_eq!(note_end(&state.steps, 2), STEPS - 1);
    assert!(state.validate().is_ok());
}

#[test]
fn randomise_keeps_an_out_of_range_octave_inside_the_pitch_range() {
    for octave in [i8::MIN, -20, 20, i8::MAX] {
        let mut state = empty();
        let line = Line {
            scale: Scale::Minor,
            root: 11,
            octave,
        };
        randomise(&mut state, line, 7);
        assert!(state.validate().is_ok(), "octave {octave}");
        assert!(state.steps.iter().any(is_note));
    }
}
