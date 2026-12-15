use super::super::semantic::{SceneTagCatalog, WindowMood};
use super::*;
use mixjam_techno::application::{Section, TICKS_PER_BAR};

fn context(catalog: &SceneTagCatalog) -> SemanticContext<'_> {
    SemanticContext {
        catalog,
        sections: &[],
        sample_map: None,
        audio_bars: None,
        live_mood: WindowMood::default(),
        bpm: 120.0,
    }
}

fn semantic_timing() -> AutoAdvanceConfig {
    AutoAdvanceConfig {
        enabled: true,
        cadence: PartyCadence::Semantic,
        excluded_mask: 0,
        semantic: true,
    }
}

#[test]
fn trained_gate_order_matches_the_renderer() {
    assert_eq!(
        GATE_CYCLE,
        [
            10, 65, 54, 0, 67, 57, 11, 71, 59, 3, 73, 55, 12, 75, 56, 13, 58
        ]
    );
}

#[test]
fn narrow_tours_hold_until_an_eligible_return_in_ordered_and_directed_playback() {
    let catalog = SceneTagCatalog::load_runtime();
    let mut ctx = context(&catalog);
    ctx.bpm = 180.0;
    for semantic in [false, true] {
        let mut seq = PartySequencer::default();
        seq.jump_to(76);
        let auto = AutoAdvanceConfig {
            enabled: true,
            excluded_mask: super::super::shaders::LANDSCAPE_MASK & !((1 << 76) | (1 << 91)),
            cadence: PartyCadence::Fixed(8),
            semantic,
        };
        let mut starts = Vec::new();
        let mut previous = None;
        for step in 0..=320 * 4 {
            let bar = f64::from(step) / 4.0;
            play(&mut seq, ctx, auto, bar);
            let id = seq.current;
            if previous.replace(id) != Some(id) && kind_of(id) == PresetKind::Landscape {
                assert!(matches!(id, 76 | 91));
                let seconds = bar * 240.0 / ctx.bpm;
                for &(other, start) in &starts {
                    if id == other {
                        assert!(seconds - start >= 180.0, "{starts:?} -> {seconds}");
                    }
                }
                starts.push((id, seconds));
            }
        }
        assert!(starts.len() >= 4, "tour did not resume: {starts:?}");
    }
}

#[test]
fn automatic_change_cannot_use_grid_slack_to_repeat_a_landscape_early() {
    let catalog = SceneTagCatalog::default();
    let mut ctx = context(&catalog);
    ctx.bpm = 128.0;
    let auto = AutoAdvanceConfig {
        enabled: true,
        cadence: PartyCadence::Fixed(8),
        excluded_mask: LANDSCAPE_CYCLE[8..]
            .iter()
            .fold(0, |mask, id| mask | (1 << id)),
        semantic: false,
    };
    let mut seq = PartySequencer::default();
    seq.jump_to(GATE_CYCLE[0]);
    for step in 0..=398 {
        play(&mut seq, ctx, auto, f64::from(step) / 4.0);
    }
    play(&mut seq, ctx, auto, 99.7495);
    assert_eq!(kind_of(seq.current), PresetKind::Gate);
    play(&mut seq, ctx, auto, 99.75);
    assert_eq!(seq.current, LANDSCAPE_CYCLE[0]);
}

#[test]
fn changing_voyage_in_the_opening_bar_cannot_recall_the_first_landscape() {
    let catalog = SceneTagCatalog::load_runtime();
    let ctx = context(&catalog);
    let mut seq = PartySequencer::default();
    play(&mut seq, ctx, semantic_timing(), 0.0);
    let first = seq.current;
    let abstract_only = AutoAdvanceConfig {
        excluded_mask: super::super::shaders::LANDSCAPE_MASK,
        ..semantic_timing()
    };
    play(&mut seq, ctx, abstract_only, 0.25);
    assert_eq!(kind_of(seq.current), PresetKind::Gate);
    play(&mut seq, ctx, semantic_timing(), 0.5);
    assert_eq!(kind_of(seq.current), PresetKind::Landscape);
    assert_ne!(seq.current, first);
    play(&mut seq, ctx, semantic_timing(), 1.5);
    let mut preset = seq.current;
    seq.update_beat(
        &mut preset,
        semantic_timing(),
        &mut false,
        &BeatClock::default(),
        false,
        Some(ctx),
    );
    assert_eq!(seq.current, first, "a stopped rewind starts a fresh tour");
}

#[test]
fn the_director_distinguishes_silence_from_a_missing_live_frame() {
    let catalog = SceneTagCatalog::load_runtime();
    let mut ctx = context(&catalog);
    ctx.live_mood.energy = 0.0;
    let mut seq = PartySequencer::default();
    play(&mut seq, ctx, semantic_timing(), 0.0);
    assert_eq!(
        seq.direction.speed(),
        f64::from(ctx.measured_direction(0.).unwrap().speed)
    );
    assert_eq!(seq.direction.hold, Some(32));
}

fn play(seq: &mut PartySequencer, ctx: SemanticContext<'_>, auto: AutoAdvanceConfig, bar: f64) {
    let beat = BeatClock::from_ticks(bar * f64::from(TICKS_PER_BAR), ctx.bpm, ctx.sections);
    let mut preset = seq.current;
    seq.update_beat(&mut preset, auto, &mut false, &beat, true, Some(ctx));
}

#[test]
fn gate_choice_obeys_exclusions_and_repeats_only_the_sole_gate() {
    let catalog = SceneTagCatalog::load_runtime();
    let mut trip = direction::DirectedTrip::default();
    let mut decision = context(&catalog).direction(0.0, 8.0).unwrap();
    decision.gate_scores.fill(-1.0);
    decision.gate_scores[13] = 3.0;
    decision.gate_scores[12] = 2.0;
    decision.gate_scores[7] = 1.0;
    trip.travel = Some(decision);
    let best = GATE_CYCLE[13];
    let second = GATE_CYCLE[12];
    assert_eq!(trip.gate(None, 0), best);
    assert_eq!(trip.gate(Some(best), 0), second);
    assert_eq!(trip.gate(Some(second), 1 << best), GATE_CYCLE[7]);
    assert_eq!(trip.gate(Some(best), !(1 << best)), best);
}

#[test]
fn directed_speed_modulates_travel_within_the_existing_cap() {
    let catalog = SceneTagCatalog::load_runtime();
    let decision = context(&catalog).direction(0.0, 8.0).unwrap();
    let advance = |speed, energy| {
        let mut seq = PartySequencer::default();
        let mut d = decision;
        d.speed = speed;
        seq.direction.travel = Some(d);
        for _ in 0..180 {
            seq.update_tunnel_motion([energy; 4], energy, 0.3, true);
        }
        assert!(seq.travel_rate <= MAX_TRAVEL_RATE);
        assert!(seq.travel_rate >= TRAVEL_IDLE_NORM * MAX_TRAVEL_RATE);
        seq.travel_sec
    };
    assert!(advance(0.65, 0.5) < advance(1.35, 0.5));
    assert!(advance(1.35, 1.0) > advance(1.35, 0.5));
}

#[test]
fn section_travel_uses_the_outgoing_music_then_arrives_on_the_bookmark() {
    let catalog = SceneTagCatalog::load_runtime();
    let sections = [0, 16].map(|bar| Section {
        start_tick: bar * TICKS_PER_BAR,
        name: String::new(),
    });
    let mut bars = [WindowMood::default(); 32];
    for (i, mood) in bars.iter_mut().enumerate() {
        mood.energy = if i < 16 { 0.9 } else { 0.1 };
    }
    let ctx = SemanticContext {
        sections: &sections,
        audio_bars: Some(&bars),
        ..context(&catalog)
    };
    let mut seq = PartySequencer::default();
    let auto = AutoAdvanceConfig {
        cadence: PartyCadence::Sections,
        ..semantic_timing()
    };
    play(&mut seq, ctx, auto, 0.0);
    let expected = ctx.direction(0.0, 16.0).unwrap();
    assert_eq!(seq.direction.speed(), f64::from(expected.speed));
    assert_eq!(seq.direction.hold, None);
    let gate = seq.upcoming().unwrap();
    let arrival = seq.semantic_plan.as_ref().unwrap().preset;
    let departure = seq.swap_bar.unwrap();
    assert_eq!(departure, 16.0 - section_wormhole_bars(16.0));
    for step in 1..=16 * 16 {
        let bar = f64::from(step) / 16.0;
        play(&mut seq, ctx, auto, bar);
        if bar == f64::from(departure) {
            assert_eq!(seq.current, gate);
            assert_eq!(seq.upcoming(), Some(arrival));
        }
    }
    assert_eq!(seq.current, arrival);
    assert_eq!(seq.direction.speed(), 1.0);
}

#[test]
fn semantic_timing_can_cross_bookmarks_and_leave_the_final_section() {
    let catalog = SceneTagCatalog::load_runtime();
    let sections = [0, 3].map(|bar| Section {
        start_tick: bar * TICKS_PER_BAR,
        name: String::new(),
    });
    let bars = [WindowMood {
        energy: 1.0,
        brightness: 0.6,
    }; 48];
    let ctx = SemanticContext {
        sections: &sections,
        audio_bars: Some(&bars),
        ..context(&catalog)
    };
    let mut seq = PartySequencer::default();
    let auto = semantic_timing();
    play(&mut seq, ctx, auto, 0.0);
    let opening = seq.current;
    assert_eq!(seq.swap_bar, Some(8.0));
    assert_eq!(seq.semantic_plan.as_ref().unwrap().window, [12.0, 20.0]);
    for step in 1..=12 * 16 {
        play(&mut seq, ctx, auto, f64::from(step) / 16.0);
        if step == 3 * 16 {
            assert_eq!(seq.current, opening);
        }
    }
    assert_ne!(seq.current, opening);
    assert_eq!(kind_of(seq.current), PresetKind::Landscape);
}

#[test]
fn timing_only_keeps_the_selected_voyage_and_its_starting_scene() {
    let catalog = SceneTagCatalog::load_runtime();
    let mut ctx = context(&catalog);
    ctx.live_mood.energy = 1.0;
    let auto = AutoAdvanceConfig {
        semantic: false,
        ..semantic_timing()
    };
    let mut seq = PartySequencer::default();
    seq.jump_to(LANDSCAPE_CYCLE[5]);
    for step in 0..=12 * 16 {
        play(&mut seq, ctx, auto, f64::from(step) / 16.0);
        assert!(seq.semantic_plan.is_none());
        assert!(seq.direction.travel.is_none());
        if step == 0 {
            assert_eq!(seq.current, LANDSCAPE_CYCLE[5]);
            assert_eq!(seq.swap_bar, Some(8.0));
            assert_eq!(seq.upcoming(), Some(GATE_CYCLE[0]));
        }
    }
    assert_eq!(seq.current, LANDSCAPE_CYCLE[6]);
}

#[test]
fn each_section_without_bookmarks_always_uses_sixteen_bars() {
    let catalog = SceneTagCatalog::load_runtime();
    let mut ctx = context(&catalog);
    let auto = AutoAdvanceConfig {
        cadence: PartyCadence::Sections,
        ..semantic_timing()
    };
    for energy in [0.0, 1.0] {
        ctx.live_mood.energy = energy;
        let mut seq = PartySequencer::default();
        for bar in 0..=10 {
            play(&mut seq, ctx, auto, f64::from(bar));
            assert_eq!(seq.swap_bar, Some(16.0));
            assert_eq!(seq.direction.hold, None);
            assert_eq!(seq.semantic_plan.as_ref().unwrap().window, [24.0, 40.0]);
        }
    }
}

#[test]
fn adaptive_holds_rank_the_arrival_window_and_fixed_timing_overrides_them() {
    let catalog = SceneTagCatalog::load_runtime();
    let ctx = context(&catalog);
    let mut seq = PartySequencer::default();
    let auto = semantic_timing();
    play(&mut seq, ctx, auto, 0.0);
    let bars = ctx.direction(0.0, 16.0).unwrap().hold_bars as f32;
    let arrival = bars * 1.5;
    let end = arrival + ctx.direction(arrival, arrival + 16.0).unwrap().hold_bars as f32;
    assert_eq!(seq.swap_bar, Some(bars));
    assert_eq!(seq.semantic_plan.as_ref().unwrap().window, [arrival, end]);
    for step in 1..=(arrival as u32 + 1) * 16 {
        play(&mut seq, ctx, auto, f64::from(step) / 16.0);
    }
    assert_eq!(seq.swap_bar, Some(end));
    let fixed = AutoAdvanceConfig {
        cadence: PartyCadence::Fixed(32),
        ..auto
    };
    play(&mut seq, ctx, fixed, f64::from(arrival) + 1.5);
    assert_eq!(seq.active_hold_bars, 32.0);
    assert_eq!(seq.direction.hold, None);
}

#[test]
fn live_hold_refines_once_before_ignition_and_replans_the_arrival() {
    let catalog = SceneTagCatalog::load_runtime();
    let mut ctx = context(&catalog);
    ctx.bpm = 90.0;
    let mut seq = PartySequencer::default();
    let auto = semantic_timing();
    ctx.live_mood.energy = 0.1;
    play(&mut seq, ctx, auto, 0.0);
    assert_eq!(seq.swap_bar, Some(32.0));
    ctx.live_mood.energy = 0.8;
    for step in 1..=16 {
        play(&mut seq, ctx, auto, f64::from(step) / 16.0);
    }
    assert_eq!(seq.swap_bar, Some(16.0));
    assert_eq!(seq.semantic_plan.as_ref().unwrap().window[0], 24.0);
    ctx.live_mood.energy = 0.1;
    for bar in 2..16 {
        play(&mut seq, ctx, auto, f64::from(bar));
        assert_eq!(seq.swap_bar, Some(16.0));
    }
}

#[test]
fn live_gate_uses_mean_energy_once_per_bar_and_forgets_it_on_seek() {
    let catalog = SceneTagCatalog::load_runtime();
    let mut ctx = context(&catalog);
    let mut seq = PartySequencer::default();
    let auto = AutoAdvanceConfig {
        cadence: PartyCadence::Fixed(16),
        ..semantic_timing()
    };
    ctx.live_mood.energy = 0.125;
    play(&mut seq, ctx, auto, 0.0);
    let initial = seq.direction.travel.unwrap();
    ctx.live_mood.energy = 0.875;
    play(&mut seq, ctx, auto, 0.5);
    assert_eq!(
        seq.direction.travel.unwrap().gate_scores,
        initial.gate_scores
    );
    play(&mut seq, ctx, auto, 1.0);
    ctx.live_mood.energy = 0.625;
    let expected = ctx.direction(0.0, 16.0).unwrap();
    assert_eq!(
        seq.direction.travel.unwrap().gate_scores,
        expected.gate_scores
    );
    assert_eq!(seq.direction.speed(), f64::from(expected.speed));

    ctx.live_mood.energy = 0.25;
    play(&mut seq, ctx, auto, 32.0);
    let expected = ctx.direction(32.0, 48.0).unwrap();
    assert_eq!(
        seq.direction.travel.unwrap().gate_scores,
        expected.gate_scores
    );
}

#[test]
fn late_analysis_can_refresh_a_preview_but_does_not_replace_a_playing_opening() {
    let opening = SemanticOpening::Matched(None, 2);
    assert!(!opening.needs_match(None, 2, true));
    assert!(opening.needs_match(None, 3, true));
    assert!(!opening.needs_match(None, 3, false));
    assert!(!SemanticOpening::Explicit.needs_match(None, 3, true));

    let catalog = SceneTagCatalog::load_runtime();
    let ctx = context(&catalog);
    let mut seq = PartySequencer::default();
    let auto = AutoAdvanceConfig {
        cadence: PartyCadence::Fixed(16),
        ..semantic_timing()
    };
    play(&mut seq, ctx, auto, 0.0);
    seq.direction.revision = usize::MAX;
    play(&mut seq, ctx, auto, 0.5);
    assert_eq!(seq.direction.revision, ctx.audio_revision());
    for bar in 1..=13 {
        play(&mut seq, ctx, auto, f64::from(bar));
    }
    seq.direction.revision = usize::MAX;
    play(&mut seq, ctx, auto, 13.5);
    assert_eq!(seq.direction.revision, usize::MAX);
    seq.reset_semantic_trip();
    assert!(seq.direction.travel.is_none());
}

#[test]
fn live_hold_refines_after_a_seek_or_mid_hold_switch_to_semantic_timing() {
    let catalog = SceneTagCatalog::load_runtime();
    for semantic in [true, false] {
        let mut ctx = context(&catalog);
        ctx.bpm = 90.0;
        let auto = AutoAdvanceConfig {
            semantic,
            ..semantic_timing()
        };
        let mut seq = PartySequencer::default();
        seq.jump_to(LANDSCAPE_CYCLE[0]);
        ctx.live_mood.energy = 0.1;
        for step in 0..=32 {
            play(&mut seq, ctx, auto, f64::from(step) / 16.0);
        }
        // Seek past bar 32 once held_bars >= 2.0, then raise live energy over one bar.
        play(&mut seq, ctx, auto, 32.0);
        assert_eq!(seq.direction.hold, Some(32));
        ctx.live_mood.energy = 0.8;
        for step in 1..=16 {
            play(&mut seq, ctx, auto, 32.0 + f64::from(step) / 16.0);
        }
        assert_eq!(seq.direction.hold, Some(16));

        // Switch from Fixed(32) to Semantic timing mid-hold and refine after one live bar.
        let mut seq = PartySequencer::default();
        seq.jump_to(LANDSCAPE_CYCLE[0]);
        let fixed = AutoAdvanceConfig {
            cadence: PartyCadence::Fixed(32),
            ..auto
        };
        ctx.live_mood.energy = 0.1;
        for step in 0..=32 {
            play(&mut seq, ctx, fixed, f64::from(step) / 16.0);
        }
        play(&mut seq, ctx, auto, 2.0);
        assert_eq!(seq.direction.hold, Some(32));
        ctx.live_mood.energy = 0.8;
        for step in 1..=16 {
            play(&mut seq, ctx, auto, 2.0 + f64::from(step) / 16.0);
        }
        assert_eq!(seq.direction.hold, Some(16));
    }
}

#[test]
fn song_reset_and_abstract_voyage_keep_full_semantic_holds() {
    use super::super::shaders::LANDSCAPE_MASK;
    let catalog = SceneTagCatalog::load_runtime();
    let mut ctx = context(&catalog);
    let non_semantic_voyage = AutoAdvanceConfig {
        semantic: false,
        ..semantic_timing()
    };
    let mut seq = PartySequencer::default();
    seq.jump_to(LANDSCAPE_CYCLE[3]);
    ctx.live_mood.energy = 0.1;
    for step in 0..=14 * 16 {
        play(&mut seq, ctx, non_semantic_voyage, f64::from(step) / 16.0);
    }
    assert!(seq.held_bars >= 14.0);

    // Opening a new fast song resets held_bars so bar 0 holds for the full 8 bars.
    seq.reset_for_song();
    ctx.bpm = 180.0;
    ctx.live_mood.energy = 1.0;
    play(&mut seq, ctx, non_semantic_voyage, 0.0);
    assert_eq!(seq.current, LANDSCAPE_CYCLE[3]);
    assert_eq!(seq.swap_bar, Some(8.0));
    play(&mut seq, ctx, non_semantic_voyage, 7.0);
    assert_eq!(seq.current, LANDSCAPE_CYCLE[3]);

    // Abstract & 3D treats its shaders as full scenes under Semantic timing.
    let abstract_auto = AutoAdvanceConfig {
        excluded_mask: LANDSCAPE_MASK,
        semantic: false,
        ..semantic_timing()
    };
    for (bpm, energy, expected) in [(90.0, 0.1, 32.0), (120.0, 0.5, 16.0), (180.0, 1.0, 8.0)] {
        let mut seq = PartySequencer::default();
        ctx.bpm = bpm;
        ctx.live_mood.energy = energy;
        play(&mut seq, ctx, abstract_auto, 0.0);
        assert_eq!(seq.swap_bar, Some(expected));
    }
}

#[test]
fn directed_abstract_tour_uses_tempo_and_energy_and_visits_every_shader() {
    let catalog = SceneTagCatalog::default();
    let auto = AutoAdvanceConfig {
        excluded_mask: super::super::shaders::LANDSCAPE_MASK,
        ..semantic_timing()
    };
    let mut ctx = context(&catalog);
    ctx.bpm = 180.0;
    ctx.live_mood.energy = 1.0;
    let mut seq = PartySequencer::default();
    seq.jump_to(LANDSCAPE_CYCLE[0]);
    play(&mut seq, ctx, auto, 0.0);
    let opening = seq.current;
    assert_eq!(seq.swap_bar, Some(8.0));
    assert_eq!(
        seq.direction.speed(),
        f64::from(ctx.measured_direction(1.0).unwrap().speed)
    );
    let mut visited = vec![opening];
    for step in 1..=32 * 8 * 4 {
        play(&mut seq, ctx, auto, f64::from(step) / 4.0);
        assert_eq!(kind_of(seq.current), PresetKind::Gate);
        if visited.last() != Some(&seq.current) {
            visited.push(seq.current);
        }
    }
    assert_eq!(visited.len(), 33);
    for shader in ABSTRACT_3D_CYCLE {
        assert!(visited[..32].contains(&shader), "missing shader {shader}");
    }

    ctx.bpm = 90.0;
    ctx.live_mood.energy = 0.1;
    seq.reset_for_song();
    play(&mut seq, ctx, auto, 0.0);
    assert_ne!(seq.current, opening);
    assert_eq!(seq.swap_bar, Some(32.0));
}

#[test]
fn abstract_export_looks_ahead_and_respects_explicit_start_and_exclusions() {
    let catalog = SceneTagCatalog::default();
    let mut bars = [WindowMood::default(); 16];
    for (i, mood) in bars.iter_mut().enumerate() {
        mood.energy = if i < 8 { 0.0 } else { 1.0 };
    }
    let ctx = SemanticContext {
        bpm: 180.0,
        audio_bars: Some(&bars),
        ..context(&catalog)
    };
    let mut auto = AutoAdvanceConfig {
        excluded_mask: super::super::shaders::LANDSCAPE_MASK,
        cadence: PartyCadence::Fixed(8),
        ..semantic_timing()
    };
    let mut seq = PartySequencer::default();
    let start = 1;
    seq.jump_to(start);
    seq.keep_start_preset();
    play(&mut seq, ctx, auto, 0.0);
    assert_eq!(seq.current, start);
    let trained = |energy| {
        let mut trip = direction::DirectedTrip::default();
        trip.travel = ctx.measured_direction(energy);
        trip.gate(None, 0)
    };
    assert_ne!(trained(0.0), trained(1.0));
    assert_eq!(seq.upcoming(), Some(trained(1.0)));
    auto.excluded_mask = !((1_u128 << start) | (1_u128 << 2));
    play(&mut seq, ctx, auto, 0.25);
    assert_eq!(seq.upcoming(), Some(2));
    auto.excluded_mask = !(1_u128 << start);
    for step in 2..=64 {
        play(&mut seq, ctx, auto, f64::from(step) / 4.0);
        assert_eq!(seq.current, start);
        assert!(seq.upcoming().is_none());
        assert!(seq.outgoing.is_none());
    }
}

#[test]
fn switching_to_directed_abstract_in_bar_zero_after_manual_pick_uses_direction() {
    let catalog = SceneTagCatalog::load_runtime();
    let mut ctx = context(&catalog);
    ctx.bpm = 90.0;
    ctx.live_mood.energy = 0.1;
    let mut seq = PartySequencer::default();
    play(&mut seq, ctx, semantic_timing(), 0.0);

    // A manual landscape selection in bar 0 moves opening state to Synced.
    let mut preset = LANDSCAPE_CYCLE[3];
    for bar in [0.1, 0.25] {
        let beat = BeatClock::from_ticks(bar * f64::from(TICKS_PER_BAR), ctx.bpm, ctx.sections);
        seq.update_beat(
            &mut preset,
            semantic_timing(),
            &mut false,
            &beat,
            true,
            Some(ctx),
        );
    }
    assert_eq!(seq.current, LANDSCAPE_CYCLE[3]);

    // Switching Voyage to Abstract & 3D later in bar 0 must still direct the jump.
    let abstract_only = AutoAdvanceConfig {
        excluded_mask: super::super::shaders::LANDSCAPE_MASK,
        ..semantic_timing()
    };
    let expected = abstract_tour::choose(
        ctx.direction(0.5, 0.5 + DEFAULT_SECTION_FALLBACK_BARS as f32),
        abstract_only.excluded_mask,
        0,
        None,
    );
    assert_ne!(expected, ABSTRACT_3D_CYCLE[0]);
    play(&mut seq, ctx, abstract_only, 0.5);
    assert_eq!(seq.current, expected);
}
