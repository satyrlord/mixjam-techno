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
        GATE_CYCLE[..17],
        [
            10, 65, 54, 0, 67, 57, 11, 71, 59, 3, 73, 55, 12, 75, 56, 13, 58
        ]
    );
}

#[test]
fn new_passages_share_trained_scores_and_respect_the_filter() {
    let catalog = SceneTagCatalog::load_runtime();
    let mut trip = direction::DirectedTrip::default();
    let mut decision = context(&catalog).direction(0.0, 8.0).unwrap();
    for (trained, passage) in [(3, 102), (11, 104)] {
        decision.gate_scores.fill(-1.0);
        let index = GATE_CYCLE.iter().position(|&id| id == trained).unwrap();
        decision.gate_scores[index] = 1.0;
        trip.travel = Some(decision);
        assert_eq!(trip.gate(None, 0, &[]), trained);
        assert_eq!(trip.gate(Some(trained), 0, &[]), passage);
        assert_eq!(trip.gate(None, 1 << trained, &[]), passage);
        assert_ne!(trip.gate(Some(trained), 1 << passage, &[]), passage);
        assert_eq!(trip.gate(Some(passage), !(1 << passage), &[]), passage);
    }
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
            // Include only the two named destinations and their passages.
            excluded_mask: GATE_CYCLE
                .iter()
                .fold(!((1_u128 << 76) | (1 << 91)), |mask, id| mask & !(1 << id)),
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
    let sections = [Section {
        start_tick: 0,
        name: "Harbor Keep".into(),
    }];
    let ctx = SemanticContext {
        sections: &sections,
        ..context(&catalog)
    };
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
    assert_eq!(PRESETS[first].name, "Harbor Keep");
    assert!(seq.is_tour_scene());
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
    assert_eq!(seq.direction.hold, Some(64));
}

fn play(seq: &mut PartySequencer, ctx: SemanticContext<'_>, auto: AutoAdvanceConfig, bar: f64) {
    let beat = BeatClock::from_ticks(bar * f64::from(TICKS_PER_BAR), ctx.bpm, ctx.sections);
    let mut preset = seq.current;
    seq.update_beat(&mut preset, auto, &mut false, &beat, true, Some(ctx));
}

fn default_tour() -> AutoAdvanceConfig {
    let opts = VisualizerOptions::default();
    let excluded_mask = super::super::shaders::voyage_excluded_mask(opts.party_voyage);
    AutoAdvanceConfig {
        enabled: opts.party_auto_advance,
        semantic: AutoAdvanceConfig::match_scenes(&opts, excluded_mask),
        cadence: opts.party_auto_advance_cadence(),
        excluded_mask,
    }
}

#[test]
fn default_director_can_reach_every_scene_without_an_explicit_start_or_filter() {
    let catalog = SceneTagCatalog::load_runtime();
    let auto = default_tour();
    for (id, preset) in PRESETS.iter().enumerate() {
        let sections = [
            Section {
                start_tick: 0,
                name: preset.name.into(),
            },
            Section {
                start_tick: 16 * TICKS_PER_BAR,
                name: "Next".into(),
            },
        ];
        let ctx = SemanticContext {
            sections: &sections,
            ..context(&catalog)
        };
        let mut seq = PartySequencer::default();
        play(&mut seq, ctx, auto, 0.0);
        let selected = if voyage::PASSAGES.contains(&id) {
            seq.upcoming()
        } else {
            Some(seq.current)
        };
        assert_eq!(selected, Some(id), "{}", preset.name);
        let slot = if voyage::PASSAGES.contains(&id) {
            seq.upcoming_slot().unwrap()
        } else {
            seq.active_slot()
        };
        let render = voyage::preset(slot);
        assert_eq!(render.name, preset.name);
        assert_eq!(render.gate.is_some(), !voyage::PASSAGES.contains(&id));
        if super::super::shaders::standalone_scenes().contains(&id) {
            assert_ne!(id, slot);
        }
    }
}

#[test]
fn ordinary_tags_reach_the_new_effects_on_live_and_measured_audio() {
    let catalog = SceneTagCatalog::load_runtime();
    let auto = default_tour();
    for (id, words) in [
        (92, "ocean water fire"),
        (93, "cosmos industrial neon drive"),
        (94, "ocean water nature night calm"),
        (95, "mist neon melancholy"),
        (96, "nature night melancholy"),
        (97, "fire cosmos epic"),
        (98, "neon night calm melancholy"),
        (99, "water ocean mist drive"),
        (100, "ancient fire night epic"),
        (101, "ancient ice epic"),
        (102, "water ocean storm drive"),
        (103, "nature fire epic"),
        (104, "nature storm drive"),
    ] {
        let profile = catalog.scene_profile(id).unwrap();
        use mixjam_techno::application::{SceneBrightnessTier, SceneEnergyTier};
        let mood = WindowMood {
            energy: match profile.energy {
                SceneEnergyTier::Calm => 0.0,
                SceneEnergyTier::Mid => 0.5,
                SceneEnergyTier::Peak => 0.98,
            },
            brightness: f32::from(profile.brightness == SceneBrightnessTier::Bright),
        };
        let bars = [mood; 32];
        let sections = [
            Section {
                start_tick: 0,
                name: words.into(),
            },
            Section {
                start_tick: 16 * TICKS_PER_BAR,
                name: "Next".into(),
            },
        ];
        for audio_bars in [None, Some(bars.as_slice())] {
            let ctx = SemanticContext {
                sections: &sections,
                audio_bars,
                live_mood: mood,
                ..context(&catalog)
            };
            let mut seq = PartySequencer::default();
            play(&mut seq, ctx, auto, 0.0);
            let selected = if voyage::PASSAGES.contains(&id) {
                seq.upcoming()
            } else {
                Some(seq.current)
            };
            assert_eq!(
                selected,
                Some(id),
                "{words} should select {}",
                PRESETS[id].name
            );
        }
    }
}

#[test]
fn adapted_destinations_use_their_own_gates_and_hold_for_the_section() {
    let catalog = SceneTagCatalog::load_runtime();
    let sections = ["Blue Shoal", "Ember Passage", "Harbor Keep"]
        .into_iter()
        .enumerate()
        .map(|(i, name)| Section {
            start_tick: i as u32 * 16 * TICKS_PER_BAR,
            name: name.into(),
        })
        .collect::<Vec<_>>();
    let ctx = SemanticContext {
        sections: &sections,
        ..context(&catalog)
    };
    let mut seq = PartySequencer::default();
    for step in 0..=36 * 4 {
        play(&mut seq, ctx, default_tour(), f64::from(step) / 4.0);
        match step {
            0 | 44 => assert_eq!(seq.current, 94),
            48 | 112 => {
                assert!(voyage::PASSAGES.contains(&seq.current));
                assert_eq!(seq.passage(), Passage::IntoGate);
                let source = if step == 48 { 94 } else { 100 };
                assert_eq!(seq.tunnel_tint(|id| [id as f32; 3]), [source as f32; 3]);
            }
            64 => {
                assert_eq!(seq.current, 100);
                assert_eq!(seq.passage(), Passage::OutOfTunnel);
            }
            108 => assert_eq!(seq.current, 100),
            128 | 144 => {
                assert_eq!(PRESETS[seq.current].name, "Harbor Keep");
                if step == 144 {
                    assert_eq!(seq.upcoming(), None);
                }
            }
            _ => {}
        }
    }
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
    assert_eq!(trip.gate(None, 0, &[]), best);
    // Solar Arc shares the top motion family's score. It remains eligible
    // when the original is cooling down.
    assert_eq!(trip.gate(Some(best), 0, &[]), 97);
    assert_eq!(trip.gate(Some(best), 1 << 97, &[]), second);
    assert_eq!(
        trip.gate(Some(second), (1 << best) | (1 << 97), &[]),
        GATE_CYCLE[7]
    );
    assert_eq!(trip.gate(Some(best), !(1 << best), &[]), best);
}

#[test]
fn gate_recency_penalty_rotates_past_recent_passages() {
    let catalog = SceneTagCatalog::load_runtime();
    let mut trip = direction::DirectedTrip::default();
    let mut decision = context(&catalog).direction(0.0, 8.0).unwrap();
    decision.gate_scores.fill(-10.0);
    let first = GATE_CYCLE[0];
    let second = GATE_CYCLE[1];
    let third = GATE_CYCLE[2];
    decision.gate_scores[0] = 2.0;
    decision.gate_scores[1] = 1.9;
    decision.gate_scores[2] = 1.5;
    trip.travel = Some(decision);

    // Restrict to the three gates so companions do not interfere.
    let excluded = !((1_u128 << first) | (1_u128 << second) | (1_u128 << third));
    assert_eq!(trip.gate(None, excluded, &[]), first);
    assert_eq!(trip.gate(Some(first), excluded, &[first]), second);
    // Without recency penalty, `first` (2.0) would beat `third` (1.5) here.
    assert_eq!(trip.gate(Some(second), excluded, &[first, second]), third);
}

#[test]
fn sequencer_tracks_recent_gates_up_to_six_and_clears_on_reset() {
    let mut seq = PartySequencer::default();
    let passages = &GATE_CYCLE[..7];
    for &gate in passages {
        seq.jump_to(gate);
        // Consecutive duplicate entries are not added twice.
        seq.jump_to(gate);
    }
    assert_eq!(seq.recent_gates, passages[1..]);
    seq.reset_semantic_trip();
    assert!(seq.recent_gates.is_empty());

    seq.jump_to(passages[0]);
    seq.jump_to(passages[1]);
    seq.jump_to(LANDSCAPE_CYCLE[0]);
    assert_eq!(seq.recent_gates, [passages[0], passages[1]]);
    seq.reset_for_song();
    assert!(seq.recent_gates.is_empty());
}

#[test]
fn sequencer_custom_repeat_cooldown_updates_repeat_interval_and_survives_reset() {
    let catalog = SceneTagCatalog::load_runtime();
    let mut ctx = context(&catalog);
    ctx.bpm = 180.0;
    let auto = AutoAdvanceConfig {
        enabled: true,
        excluded_mask: GATE_CYCLE
            .iter()
            .fold(!((1_u128 << 76) | (1 << 91)), |mask, id| mask & !(1 << id)),
        cadence: PartyCadence::Fixed(8),
        semantic: false,
    };
    let mut seq = PartySequencer::default();
    seq.set_repeat_cooldown_seconds(60);
    seq.jump_to(76);
    let mut first_repeat_sec = None;
    let mut previous = None;
    let mut seen_76 = 0;
    for step in 0..=120 * 4 {
        let bar = f64::from(step) / 4.0;
        play(&mut seq, ctx, auto, bar);
        let id = seq.current;
        if previous.replace(id) != Some(id) && id == 76 {
            seen_76 += 1;
            if seen_76 == 2 {
                first_repeat_sec = Some(bar * 240.0 / ctx.bpm);
                break;
            }
        }
    }
    let repeat_sec =
        first_repeat_sec.expect("landscape should repeat within 160 s at 60 s cooldown");
    assert!(
        (60.0..180.0).contains(&repeat_sec),
        "expected repeat between 60 s and 180 s, got {repeat_sec}"
    );

    // Raising the cooldown and resetting for a new song retains the 600 s interval.
    seq.set_repeat_cooldown_seconds(600);
    seq.jump_to(76);
    seq.reset_for_song();
    let mut previous = None;
    let mut seen_76 = 0;
    for step in 0..=200 * 4 {
        let bar = f64::from(step) / 4.0;
        play(&mut seq, ctx, auto, bar);
        let id = seq.current;
        if previous.replace(id) != Some(id) && id == 76 {
            seen_76 += 1;
        }
    }
    assert_eq!(
        seen_76, 1,
        "600 s cooldown should prevent repeating within 266 s"
    );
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
    assert_eq!(seq.swap_bar, Some(16.0));
    assert_eq!(seq.semantic_plan.as_ref().unwrap().window, [24.0, 40.0]);
    for step in 1..=24 * 16 {
        play(&mut seq, ctx, auto, f64::from(step) / 16.0);
        if step == 3 * 16 {
            assert_eq!(seq.current, opening);
        }
    }
    assert_ne!(seq.current, opening);
    assert!(seq.is_tour_scene());
    assert!(!GATE_CYCLE.contains(&seq.current));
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
    for step in 0..=24 * 16 {
        play(&mut seq, ctx, auto, f64::from(step) / 16.0);
        assert!(seq.semantic_plan.is_none());
        assert!(seq.direction.travel.is_none());
        if step == 0 {
            assert_eq!(seq.current, LANDSCAPE_CYCLE[5]);
            assert_eq!(seq.swap_bar, Some(16.0));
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
    assert_eq!(seq.swap_bar, Some(64.0));
    ctx.live_mood.energy = 0.8;
    for step in 1..=16 {
        play(&mut seq, ctx, auto, f64::from(step) / 16.0);
    }
    assert_eq!(seq.swap_bar, Some(32.0));
    assert_eq!(seq.semantic_plan.as_ref().unwrap().window[0], 48.0);
    ctx.live_mood.energy = 0.1;
    for bar in 2..32 {
        play(&mut seq, ctx, auto, f64::from(bar));
        assert_eq!(seq.swap_bar, Some(32.0));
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
        assert_eq!(seq.direction.hold, Some(64));
        ctx.live_mood.energy = 0.8;
        for step in 1..=16 {
            play(&mut seq, ctx, auto, 32.0 + f64::from(step) / 16.0);
        }
        assert_eq!(seq.direction.hold, Some(32));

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
        assert_eq!(seq.direction.hold, Some(64));
        ctx.live_mood.energy = 0.8;
        for step in 1..=16 {
            play(&mut seq, ctx, auto, 2.0 + f64::from(step) / 16.0);
        }
        assert_eq!(seq.direction.hold, Some(32));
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

    // Opening a new fast song resets held_bars so bar 0 holds for the full 16 bars.
    seq.reset_for_song();
    ctx.bpm = 180.0;
    ctx.live_mood.energy = 1.0;
    play(&mut seq, ctx, non_semantic_voyage, 0.0);
    assert_eq!(seq.current, LANDSCAPE_CYCLE[3]);
    assert_eq!(seq.swap_bar, Some(16.0));
    play(&mut seq, ctx, non_semantic_voyage, 15.0);
    assert_eq!(seq.current, LANDSCAPE_CYCLE[3]);

    // Abstract & 3D treats its shaders as full scenes under Semantic timing.
    let abstract_auto = AutoAdvanceConfig {
        excluded_mask: LANDSCAPE_MASK,
        semantic: false,
        ..semantic_timing()
    };
    for (bpm, energy, expected) in [(90.0, 0.1, 64.0), (120.0, 0.5, 32.0), (180.0, 1.0, 16.0)] {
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
    assert_eq!(seq.swap_bar, Some(16.0));
    assert_eq!(
        seq.direction.speed(),
        f64::from(ctx.measured_direction(1.0).unwrap().speed)
    );
    let mut visited = vec![opening];
    let count = ABSTRACT_3D_CYCLE.len();
    for step in 1..=count * 16 * 4 {
        play(&mut seq, ctx, auto, step as f64 / 4.0);
        assert_eq!(kind_of(seq.current), PresetKind::Gate);
        if visited.last() != Some(&seq.current) {
            visited.push(seq.current);
        }
    }
    assert_eq!(visited.len(), count + 1);
    for shader in ABSTRACT_3D_CYCLE {
        assert!(
            visited[..count].contains(&shader),
            "missing shader {shader}"
        );
    }

    ctx.bpm = 90.0;
    ctx.live_mood.energy = 0.1;
    seq.reset_for_song();
    play(&mut seq, ctx, auto, 0.0);
    assert_ne!(seq.current, opening);
    assert_eq!(seq.swap_bar, Some(64.0));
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
        trip.gate(None, 0, &[])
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
        ctx.affinities(
            &ABSTRACT_3D_CYCLE,
            [0.5, 0.5 + DEFAULT_SECTION_FALLBACK_BARS as f32],
        ),
        abstract_only.excluded_mask,
        0,
        None,
    )
    .unwrap();
    assert_ne!(expected, ABSTRACT_3D_CYCLE[0]);
    play(&mut seq, ctx, abstract_only, 0.5);
    assert_eq!(seq.current, expected);
}

#[test]
fn short_section_morphs_from_a_landscape_without_pushing_into_a_gate() {
    let catalog = SceneTagCatalog::load_runtime();
    let sections = [
        Section {
            start_tick: 0,
            name: "Harbor Keep".into(),
        },
        Section {
            start_tick: 4 * TICKS_PER_BAR,
            name: "Blue Shoal".into(),
        },
    ];
    let ctx = SemanticContext {
        sections: &sections,
        ..context(&catalog)
    };
    let mut seq = PartySequencer::default();
    for step in 0..=15 {
        play(&mut seq, ctx, default_tour(), f64::from(step) / 4.0);
    }
    assert_eq!(seq.current, 94);
    assert_eq!(PRESETS[seq.outgoing.unwrap()].name, "Harbor Keep");
    assert_eq!(seq.passage(), Passage::Morph);
    assert_eq!(seq.outgoing_shot.push, 0.0);
}

#[test]
fn ordered_abstract_export_continues_from_an_explicit_standalone_start() {
    let catalog = SceneTagCatalog::default();
    let auto = AutoAdvanceConfig {
        semantic: false,
        cadence: PartyCadence::Fixed(8),
        excluded_mask: !((1_u128 << 92) | (1 << 93)),
        ..default_tour()
    };
    let mut seq = PartySequencer::default();
    seq.jump_to(92);
    seq.keep_start_preset();
    play(&mut seq, context(&catalog), auto, 0.);
    assert_eq!(seq.upcoming(), Some(93));
    for step in 1..=34 {
        play(&mut seq, context(&catalog), auto, f64::from(step) / 4.0);
    }
    assert_eq!(seq.current, 93);
    assert_eq!(seq.upcoming(), Some(92));
}

#[test]
fn directed_passages_wait_three_minutes_even_when_the_music_never_changes() {
    let catalog = SceneTagCatalog::load_runtime();
    let bars = [WindowMood {
        energy: 1.0,
        brightness: 0.6,
    }; 512];
    let sections = (0..=63)
        .map(|i| Section {
            start_tick: i * 8 * TICKS_PER_BAR,
            name: "Water Dragon".into(),
        })
        .collect::<Vec<_>>();
    for audio_bars in [None, Some(bars.as_slice())] {
        let ctx = SemanticContext {
            bpm: 180.0,
            live_mood: bars[0],
            audio_bars,
            sections: &sections,
            ..context(&catalog)
        };
        for cadence in [
            PartyCadence::Sections,
            PartyCadence::Fixed(8),
            PartyCadence::Semantic,
        ] {
            let auto = AutoAdvanceConfig {
                cadence,
                ..semantic_timing()
            };
            let mut seq = PartySequencer::default();
            let mut starts = Vec::new();
            for step in 0..=500 * 4 {
                let bar = f64::from(step) / 4.0;
                let before = seq.current;
                play(&mut seq, ctx, auto, bar);
                if seq.current != before && voyage::PASSAGES.contains(&seq.current) {
                    starts.push((seq.current, bar * 240.0 / ctx.bpm));
                }
            }
            assert!(starts.len() >= 20, "{cadence:?}: {starts:?}");
            for (i, &(gate, at)) in starts.iter().enumerate() {
                assert!(
                    starts[..i]
                        .iter()
                        .all(|&(other, prev)| gate != other || at - prev >= 180.0),
                    "{cadence:?}: {starts:?}"
                );
            }
        }
    }
}

#[test]
fn a_single_directed_passage_gives_way_to_a_morph_at_the_planned_arrival() {
    let catalog = SceneTagCatalog::load_runtime();
    let ctx = context(&catalog);
    let auto = AutoAdvanceConfig {
        cadence: PartyCadence::Fixed(8),
        excluded_mask: voyage::PASSAGES
            .iter()
            .filter(|&&id| id != 104)
            .fold(0, |mask, id| mask | (1 << id)),
        ..semantic_timing()
    };
    let mut seq = PartySequencer::default();
    let mut starts = vec![];
    for step in 0..=108 * 4 {
        let prev = seq.current;
        let bar = f64::from(step) / 4.0;
        play(&mut seq, ctx, auto, bar);
        if seq.current != prev && voyage::PASSAGES.contains(&seq.current) {
            assert_eq!(seq.current, 104);
            starts.push(bar);
        }
        if step == 16 * 4 {
            assert_eq!(seq.swap_bar, Some(24.0));
            assert!(!GATE_CYCLE.contains(&seq.upcoming().unwrap()));
        }
        if step == 24 * 4 {
            assert!(seq.outgoing.is_some());
            assert_eq!(seq.passage(), Passage::Morph);
        }
    }
    assert_eq!(starts, [7.75, 103.75]);
}

#[test]
fn filtered_abstract_passages_hold_until_an_eligible_cadence() {
    let catalog = SceneTagCatalog::load_runtime();
    let ctx = context(&catalog);
    let auto = AutoAdvanceConfig {
        cadence: PartyCadence::Fixed(8),
        excluded_mask: !((1_u128 << 102) | (1 << 104)),
        ..semantic_timing()
    };
    let mut seq = PartySequencer::default();
    seq.jump_to(102);
    seq.keep_start_preset();
    let mut starts = Vec::new();
    for step in 0..=112 * 4 {
        let bar = f64::from(step) / 4.0;
        let before = seq.current;
        play(&mut seq, ctx, auto, bar);
        if seq.current != before {
            starts.push((seq.current, bar));
        }
        if bar == 16.0 {
            assert_eq!(seq.upcoming(), None);
        }
    }
    assert_eq!(starts, [(104, 7.75), (102, 95.75), (104, 103.75)]);
}

#[test]
fn manual_passages_bypass_the_director_and_restart_their_cooldown() {
    let catalog = SceneTagCatalog::load_runtime();
    let ctx = context(&catalog);
    let auto = AutoAdvanceConfig {
        cadence: PartyCadence::Fixed(8),
        ..semantic_timing()
    };
    let mut seq = PartySequencer::default();
    seq.jump_to(102);
    seq.keep_start_preset();
    for step in 0..=5 * 4 {
        play(&mut seq, ctx, auto, f64::from(step) / 4.);
    }
    assert!(!GATE_CYCLE.contains(&seq.current));
    let mut requested = 102;
    for bar in [5., 5.25] {
        let beat = BeatClock::from_ticks(bar * f64::from(TICKS_PER_BAR), ctx.bpm, &[]);
        seq.update_beat(&mut requested, auto, &mut false, &beat, true, Some(ctx));
    }
    assert_eq!(seq.current, 102);
    assert!(is_excluded(seq.history.passage_mask(95., 120.), 102));
    assert!(!is_excluded(seq.history.passage_mask(95.25, 120.), 102));
    seq.reset_for_song();
    assert_eq!(seq.history.passage_mask(0., 120.), 0);
}

#[test]
fn one_landscape_and_one_passage_resume_after_a_skipped_entry() {
    let catalog = SceneTagCatalog::load_runtime();
    let ctx = SemanticContext {
        bpm: 128.0,
        ..context(&catalog)
    };
    let auto = AutoAdvanceConfig {
        cadence: PartyCadence::Fixed(8),
        excluded_mask: !((1_u128 << 76) | (1 << 104)),
        ..semantic_timing()
    };
    let mut seq = PartySequencer::default();
    seq.jump_to(104);
    seq.keep_start_preset();
    let mut starts = Vec::new();
    for step in 0..=115 * 4 {
        let before = seq.current;
        let bar = f64::from(step) / 4.0;
        play(&mut seq, ctx, auto, bar);
        if before != seq.current {
            starts.push((seq.current, bar));
        }
    }
    // At 95.75 the tunnel is still blocked, even though its landscape
    // would be eligible by the planned arrival at 99.75.
    assert_eq!(starts, [(76, 3.75), (104, 107.75), (76, 111.75)]);
}

#[test]
fn an_ordered_tour_keeps_its_single_passage() {
    let catalog = SceneTagCatalog::default();
    let auto = AutoAdvanceConfig {
        semantic: false,
        cadence: PartyCadence::Fixed(8),
        excluded_mask: GATE_MASK & !(1 << 102),
        ..semantic_timing()
    };
    let mut seq = PartySequencer::default();
    seq.jump_to(76);
    let mut count = 0;
    for step in 0..=36 * 4 {
        let old = seq.current;
        play(&mut seq, context(&catalog), auto, f64::from(step) / 4.);
        if old != seq.current && GATE_CYCLE.contains(&seq.current) {
            assert_eq!(seq.current, 102);
            count += 1;
        }
    }
    assert_eq!(count, 3);
}

#[test]
fn landscape_variants_share_their_hosts_filter_and_cooldown() {
    let catalog = SceneTagCatalog::load_runtime();
    for id in voyage::DESTINATIONS {
        let sections = [Section {
            start_tick: 0,
            name: PRESETS[id].name.into(),
        }];
        let ctx = SemanticContext {
            sections: &sections,
            ..context(&catalog)
        };
        let host = voyage::host(id);
        let mut seq = PartySequencer::default();
        play(&mut seq, ctx, default_tour(), 0.0);
        assert_eq!(seq.current, id);
        assert_eq!(gate_of(seq.active_slot()), gate_of(host));
        assert!(is_excluded(seq.history.mask_at(89.99, 120.0), host));
        assert!(!is_excluded(seq.history.mask_at(90.0, 120.0), host));
        // A refresh of the current opening does not count as a repeat.
        let beat = BeatClock::from_ticks(0.0, 120.0, &sections);
        assert_eq!(
            seq.choose_opening(&beat, default_tour(), ctx, 8.0),
            Some(id)
        );
        let blocked = AutoAdvanceConfig {
            excluded_mask: 1 << host,
            ..default_tour()
        };
        let mut fresh = PartySequencer::default();
        play(&mut fresh, ctx, blocked, 0.0);
        assert_ne!(fresh.current, id);
    }
}

#[test]
fn a_saved_variant_without_its_host_uses_the_original_shader_mid_song() {
    let catalog = SceneTagCatalog::load_runtime();
    let mut seq = PartySequencer::default();
    seq.jump_to(94);
    let auto = AutoAdvanceConfig {
        excluded_mask: 1 << voyage::host(94),
        ..default_tour()
    };
    play(&mut seq, context(&catalog), auto, 4.0);
    assert_eq!(seq.active_slot(), 94);
}

#[test]
fn explicit_manual_and_abstract_starts_keep_the_original_shader() {
    let catalog = SceneTagCatalog::load_runtime();
    for &id in super::super::shaders::standalone_scenes() {
        for abstract_only in [false, true] {
            let mut seq = PartySequencer::default();
            seq.jump_to(id);
            let mut auto = default_tour();
            if abstract_only {
                auto.excluded_mask = LANDSCAPE_MASK;
                seq.keep_start_preset();
            } else {
                seq.request_original(id, true);
            }
            play(&mut seq, context(&catalog), auto, 0.0);
            assert_eq!(seq.active_slot(), id);
            assert!(seq.is_tour_scene());
            assert!(gate_of(seq.active_slot()).is_none());
        }
    }
}

#[test]
fn selecting_the_active_variant_by_hand_morphs_to_its_original() {
    let catalog = SceneTagCatalog::load_runtime();
    let sections = [Section {
        start_tick: 0,
        name: "Blue Shoal".into(),
    }];
    let ctx = SemanticContext {
        sections: &sections,
        ..context(&catalog)
    };
    let mut seq = PartySequencer::default();
    play(&mut seq, ctx, default_tour(), 0.0);
    let slot = seq.active_slot();
    seq.request_original(94, false);
    play(&mut seq, ctx, default_tour(), 0.1);
    assert_eq!(seq.active_slot(), slot);
    play(&mut seq, ctx, default_tour(), 0.25);
    assert_eq!(seq.outgoing_slot(), Some(slot));
    assert_eq!(seq.active_slot(), 94);
    assert_eq!(seq.passage(), Passage::Morph);
}

#[test]
fn emerging_into_a_landscape_variant_keeps_full_hold_camera_pull_out() {
    let catalog = SceneTagCatalog::load_runtime();
    let sections = [
        Section {
            start_tick: 0,
            name: "Prism Bridge".into(),
        },
        Section {
            start_tick: 3 * TICKS_PER_BAR,
            name: "Blue Shoal".into(),
        },
    ];
    let ctx = SemanticContext {
        sections: &sections,
        ..context(&catalog)
    };
    let auto = AutoAdvanceConfig {
        enabled: true,
        semantic: true,
        cadence: PartyCadence::Fixed(3),
        excluded_mask: 0,
    };
    let mut seq = PartySequencer::default();
    let mut arrived = false;
    let mut settled_during_pull = false;
    let mut prev_push = None;
    for step in 0..=60 {
        let bar = f64::from(step) * 0.1;
        play(&mut seq, ctx, auto, bar);
        if seq.current == 94 && !matches!(seq.incoming_pull, IncomingPull::None) {
            if !arrived {
                assert_eq!(seq.passage(), Passage::OutOfTunnel);
                assert_eq!(seq.active_push_bars, 2.0);
                arrived = true;
            }
            if seq.outgoing.is_none() {
                settled_during_pull = true;
            }
            assert_eq!(seq.active_push_bars, 2.0, "bar {bar:.1}");
            if let Some(prev) = prev_push {
                assert!(
                    seq.shot.push <= prev + 1e-5,
                    "OutOfTunnel pull-out jumped backward at bar {bar:.1}: {prev} -> {}",
                    seq.shot.push
                );
            }
            prev_push = Some(seq.shot.push);
        }
    }
    assert!(arrived, "tour never arrived at Blue Shoal");
    assert!(settled_during_pull, "pull-out did not cross dissolve end");
}

#[test]
fn scoring_stops_at_the_song_end_even_when_the_hold_crosses_it() {
    let beat = BeatClock::default().with_song_bounds(Some(80.), 0., 0.);
    assert_eq!(direction::scoring_window(&beat, [64., 128.]), [64., 80.]);
    assert_eq!(direction::scoring_window(&beat, [32., 48.]), [32., 48.]);
    assert_eq!(direction::scoring_window(&beat, [80., 96.]), [80., 96.]);

    let catalog = SceneTagCatalog::load_runtime();
    let dense_map = |bars: u32| {
        let clip = mixjam_techno::application::SampleClipTag {
            sample_id: 1,
            start_tick: 0,
            end_tick: bars * TICKS_PER_BAR,
            name: String::new(),
            group: String::new(),
            pack: String::new(),
            category: ['D', 'R'],
        };
        Arc::new(SampleTrackMap {
            tracks: vec![vec![clip]; 6],
            audible: vec![true; 6],
            ..SampleTrackMap::default()
        })
    };

    // Short 6-bar song: opening and timing-only holds score [0, 6] rather than diluting over 16 bars.
    let short_map = dense_map(6);
    let short_ctx = SemanticContext {
        sample_map: Some(&short_map),
        ..context(&catalog)
    };
    let short_beat =
        BeatClock::from_ticks(0.0, short_ctx.bpm, &[]).with_song_bounds(Some(6.), 0., 0.);
    for semantic in [true, false] {
        let auto = AutoAdvanceConfig {
            semantic,
            ..semantic_timing()
        };
        let mut seq = PartySequencer::default();
        seq.jump_to(LANDSCAPE_CYCLE[0]);
        let mut preset = seq.current;
        seq.update_beat(
            &mut preset,
            auto,
            &mut false,
            &short_beat,
            true,
            Some(short_ctx),
        );
        assert_eq!(seq.direction.hold, Some(16), "semantic={semantic}");
        assert_eq!(seq.swap_bar, Some(16.0), "semantic={semantic}");
    }

    // Arrival at bar 24 on a 30-bar song scores [24, 30] while retaining the 16-bar hold [24, 40].
    let tail_map = dense_map(30);
    let tail_ctx = SemanticContext {
        sample_map: Some(&tail_map),
        ..context(&catalog)
    };
    let tail_beat =
        BeatClock::from_ticks(0.0, tail_ctx.bpm, &[]).with_song_bounds(Some(30.), 0., 0.);
    let mut seq = PartySequencer::default();
    let mut preset = seq.current;
    seq.update_beat(
        &mut preset,
        semantic_timing(),
        &mut false,
        &tail_beat,
        true,
        Some(tail_ctx),
    );
    assert_eq!(seq.direction.arrival_hold, Some(16));
    assert_eq!(seq.semantic_plan.as_ref().unwrap().window, [24.0, 40.0]);
}
