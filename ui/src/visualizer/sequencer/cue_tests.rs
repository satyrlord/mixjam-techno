use super::*;
use crate::visualizer::semantic::{SceneTagCatalog, WindowMood};
use mixjam_techno::application::{TICKS_PER_BAR, replay_fixture};

fn source(start: u32) -> Arc<SampleTrackMap> {
    replay_fixture::cue_map(
        start * TICKS_PER_BAR,
        (start + 4) * TICKS_PER_BAR,
        [0.98, 0.0, 0.0],
    )
}

fn timing() -> AutoAdvanceConfig {
    AutoAdvanceConfig {
        enabled: true,
        semantic: true,
        cadence: PartyCadence::Semantic,
        excluded_mask: 0,
    }
}

fn play(
    seq: &mut PartySequencer,
    map: &Arc<SampleTrackMap>,
    auto: AutoAdvanceConfig,
    steps: std::ops::RangeInclusive<u32>,
) {
    let catalog = SceneTagCatalog::load_runtime();
    let bars = [WindowMood::default(); 144];
    let ctx = SemanticContext {
        catalog: &catalog,
        sample_map: Some(map),
        sections: &[],
        audio_bars: Some(&bars),
        bpm: 120.0,
        live_mood: WindowMood::default(),
    };
    for step in steps {
        let tick = f64::from(step * TICKS_PER_BAR) / 16.0;
        let beat = BeatClock::from_ticks(tick, ctx.bpm, &[]).with_song_bounds(Some(144.), 0., 0.);
        let mut preset = seq.current;
        seq.update_beat(&mut preset, auto, &mut false, &beat, true, Some(ctx));
    }
}

#[test]
fn cue_extends_the_prior_trip_and_lands_on_the_sound_without_grid_drift() {
    let map = source(102);
    let mut seq = PartySequencer::default();
    play(&mut seq, &map, timing(), 0..=50 * 16);
    let plan = seq.semantic_plan.as_ref().unwrap();
    let destination = plan.preset;
    assert_eq!(plan.window, [102., 134.]);
    assert_eq!(seq.swap_bar, Some(84.));
    play(&mut seq, &map, timing(), 50 * 16 + 1..=85 * 16);
    assert_eq!(kind_of(seq.current), PresetKind::Gate);
    assert_eq!(seq.swap_bar, Some(102.));
    assert_eq!(seq.upcoming(), Some(destination));
    play(&mut seq, &map, timing(), 85 * 16 + 1..=103 * 16);
    assert_eq!(seq.current, destination);
    assert_eq!(seq.swap_bar, Some(134.));
    assert_eq!(seq.semantic_plan.as_ref().unwrap().window[0], 150.);
}

#[test]
fn evidence_can_reschedule_before_ignition_but_cannot_change_a_committed_gate() {
    let mut seq = PartySequencer::default();
    let empty = Arc::new(SampleTrackMap::default());
    play(&mut seq, &empty, timing(), 0..=16);
    assert_eq!(seq.swap_bar, Some(32.));
    let map = source(18);
    play(&mut seq, &map, timing(), 17..=9 * 16);
    let expected = seq.semantic_plan.as_ref().unwrap().preset;
    let gate = seq.upcoming();
    assert_eq!(seq.swap_bar, Some(12.));
    play(&mut seq, &empty, timing(), 9 * 16 + 1..=11 * 16);
    assert_eq!(seq.swap_bar, Some(12.));
    assert_eq!(seq.upcoming(), gate);
    play(&mut seq, &source(22), timing(), 11 * 16 + 1..=14 * 16);
    assert_eq!(seq.swap_bar, Some(18.));
    assert_eq!(seq.upcoming(), Some(expected));
    play(&mut seq, &empty, timing(), 14 * 16 + 1..=18 * 16);
    assert_eq!(seq.current, expected);
}

#[test]
fn stopped_seek_discards_the_old_entry_and_destination_but_pause_keeps_them() {
    let map = source(18);
    let catalog = SceneTagCatalog::default();
    let ctx = SemanticContext {
        catalog: &catalog,
        sample_map: Some(&map),
        sections: &[],
        audio_bars: None,
        bpm: 120.0,
        live_mood: WindowMood::default(),
    };
    for stop in [4, 14] {
        for seek_while_stopped in [false, true] {
            let mut seq = PartySequencer::default();
            play(&mut seq, &map, timing(), 0..=stop * 16);
            let current = seq.current;
            let pause = |seq: &mut PartySequencer, bar| {
                let beat = BeatClock::from_tick(bar * TICKS_PER_BAR, ctx.bpm, &[]);
                let mut preset = seq.current;
                seq.update_beat(&mut preset, timing(), &mut false, &beat, false, Some(ctx));
            };
            pause(&mut seq, stop);
            play(&mut seq, &map, timing(), stop * 16..=stop * 16);
            assert_eq!(seq.direction.cue.arrival(), Some(18.));
            pause(&mut seq, stop);
            if seek_while_stopped {
                pause(&mut seq, 40);
                assert!(seq.semantic_plan.is_none());
            }
            play(&mut seq, &map, timing(), 40 * 16..=41 * 16);
            assert_eq!(seq.current, current);
            assert_eq!(seq.direction.cue.arrival(), None);
            assert!(seq.swap_bar.unwrap() > 41.0);
            assert!(seq.semantic_plan.as_ref().unwrap().window[0] > 41.0);
        }
    }
}

#[test]
fn a_late_first_cue_does_not_hide_a_reachable_second_cue() {
    let mut seq = PartySequencer::default();
    play(
        &mut seq,
        &Arc::new(SampleTrackMap::default()),
        timing(),
        0..=6 * 16 - 1,
    );
    let t = TICKS_PER_BAR;
    let sources = replay_fixture::cue_sequence(&[
        // A bar 14 arrival needs entry at bar 9. There is too little time left.
        ([14 * t, 16 * t], [0.98, 0., 0.]),
        ([18 * t, 20 * t], [0.98, 0., 0.]),
    ]);
    play(&mut seq, &sources, timing(), 6 * 16..=6 * 16);
    assert_eq!(seq.direction.cue.arrival(), Some(18.));
}

#[test]
fn short_trips_respect_exclusions_and_the_last_landscapes_cooldown() {
    let cue = source(12);
    let mut seq = PartySequencer::default();
    let first = LANDSCAPE_CYCLE[0];
    let second = LANDSCAPE_CYCLE[1];
    let mask = super::super::super::shaders::LANDSCAPE_MASK & !(1 << first) & !(1 << second);
    let auto = AutoAdvanceConfig {
        excluded_mask: mask,
        ..timing()
    };
    play(&mut seq, &cue, auto, 0..=16);
    let opening = seq.current;
    assert_eq!(seq.swap_bar, Some(8.0));
    play(&mut seq, &cue, auto, 17..=12 * 16);
    assert_ne!(seq.current, opening);
    assert!([first, second].contains(&seq.current));
    play(&mut seq, &source(24), auto, 12 * 16 + 1..=14 * 16);
    assert_eq!(seq.direction.cue.arrival(), None);
    assert_eq!(seq.swap_bar, None);
}

#[test]
fn fractional_cue_rounds_to_nearest_downbeat_and_manual_scene_cancels_the_trip() {
    let mut seq = PartySequencer::default();
    let cue = replay_fixture::cue_map(
        14 * TICKS_PER_BAR + TICKS_PER_BAR / 4,
        18 * TICKS_PER_BAR,
        [0.98, 0.0, 0.0],
    );
    play(&mut seq, &cue, timing(), 0..=16);
    assert_eq!(seq.direction.cue.arrival(), Some(14.0));
    let mut preset = LANDSCAPE_CYCLE
        .iter()
        .copied()
        .find(|&id| id != seq.current)
        .unwrap();
    let catalog = SceneTagCatalog::default();
    let ctx = SemanticContext {
        catalog: &catalog,
        sample_map: Some(&cue),
        sections: &[],
        audio_bars: None,
        bpm: 120.0,
        live_mood: WindowMood::default(),
    };
    let beat = BeatClock::from_tick(TICKS_PER_BAR + 1, 120.0, &[]);
    seq.update_beat(&mut preset, timing(), &mut false, &beat, true, Some(ctx));
    assert_eq!(seq.direction.cue.arrival(), None);
    assert_eq!(seq.upcoming(), Some(preset));
}

#[test]
fn overrides_and_unsafe_cues_leave_the_regular_hold_alone() {
    let cue = source(18);
    for auto in [
        AutoAdvanceConfig {
            cadence: PartyCadence::Sections,
            ..timing()
        },
        AutoAdvanceConfig {
            cadence: PartyCadence::Fixed(16),
            ..timing()
        },
        AutoAdvanceConfig {
            semantic: false,
            ..timing()
        },
    ] {
        let mut seq = PartySequencer::default();
        seq.jump_to(LANDSCAPE_CYCLE[0]);
        play(&mut seq, &cue, auto, 0..=4 * 16);
        let expected = if auto.cadence == PartyCadence::Semantic {
            32.
        } else {
            16.
        };
        assert_eq!(seq.swap_bar, Some(expected));
        assert_eq!(seq.direction.cue.arrival(), None);
    }
    let mut seq = PartySequencer::default();
    play(&mut seq, &source(11), timing(), 0..=16);
    assert_eq!(seq.swap_bar, Some(32.));
    play(&mut seq, &source(18), timing(), 17..=2 * 16);
    assert_eq!(seq.swap_bar, Some(12.));
    play(
        &mut seq,
        &Arc::new(SampleTrackMap::default()),
        timing(),
        33..=3 * 16,
    );
    assert_eq!(seq.swap_bar, Some(32.));
}

#[test]
fn pickup_cues_and_non_dyadic_frame_steps_land_on_the_earliest_downbeat() {
    let t = TICKS_PER_BAR;
    let map = replay_fixture::cue_sequence(&[
        ([12 * t - t / 4, 14 * t], [0.98, 0.0, 0.0]),
        ([24 * t - t / 4, 27 * t], [0.98, 0.0, 0.0]),
    ]);
    let catalog = SceneTagCatalog::load_runtime();
    let bars = [WindowMood::default(); 32];
    let ctx = SemanticContext {
        catalog: &catalog,
        sample_map: Some(&map),
        sections: &[],
        audio_bars: Some(&bars),
        bpm: 130.0,
        live_mood: WindowMood::default(),
    };
    let mut seq = PartySequencer::default();
    let total_frames = 1500;
    for frame in 0..=total_frames {
        let ticks = (frame as f64 / 30.0) * (ctx.bpm / 240.0) * f64::from(t);
        let beat =
            BeatClock::from_ticks(ticks, ctx.bpm, &[]).with_song_bounds(Some(32.0), 0.0, 0.0);
        let mut preset = seq.current;
        seq.update_beat(&mut preset, timing(), &mut false, &beat, true, Some(ctx));
        let bar = beat.bar_index as f32 + beat.bar_phase;
        if (0.0..1.0).contains(&bar) {
            assert_eq!(seq.direction.cue.arrival(), Some(12.0));
            assert_eq!(seq.swap_bar, Some(8.0));
        } else if (12.3..13.0).contains(&bar) {
            assert_eq!(kind_of(seq.current), PresetKind::Landscape);
            assert_eq!(seq.direction.cue.arrival(), Some(24.0));
            assert_eq!(seq.swap_bar, Some(20.0));
        } else if (24.3..25.0).contains(&bar) {
            assert_eq!(kind_of(seq.current), PresetKind::Landscape);
        }
    }
}
