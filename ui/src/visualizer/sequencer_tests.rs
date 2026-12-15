use super::*;

/// A sequencer that is driven by a song position in bars.
struct Rig {
    seq: PartySequencer,
    preset: usize,
    changed: bool,
    auto: AutoAdvanceConfig,
    playing: bool,
}

impl Rig {
    fn new(preset: usize, cadence: u32) -> Self {
        let mut seq = PartySequencer::default();
        seq.jump_to(preset);
        Self {
            seq,
            preset,
            changed: false,
            auto: AutoAdvanceConfig {
                enabled: true,
                cadence: PartyCadence::Fixed(cadence),
                excluded_mask: 0,
                semantic: false,
            },
            playing: true,
        }
    }

    fn at(&mut self, bar: f32) {
        let beat = BeatClock {
            bar_index: bar.floor() as u32,
            bar_phase: bar.fract(),
            beat_phase: (bar * 4.0).fract(),
            ..BeatClock::default()
        };
        self.seq.update_beat(
            &mut self.preset,
            self.auto,
            &mut self.changed,
            &beat,
            self.playing,
            None,
        );
    }

    /// Play from `from` to `to` in steps of a 64th of a bar.
    fn play(&mut self, from: f32, to: f32, mut each: impl FnMut(f32, &PartySequencer)) {
        let steps = ((to - from) * 64.0).round() as u32;
        for step in 0..=steps {
            let bar = from + step as f32 / 64.0;
            self.at(bar);
            each(bar, &self.seq);
        }
    }
}

#[test]
fn every_auto_swap_has_its_midpoint_on_the_half_cadence_grid() {
    for (cadence, dissolve) in [(8, 0.5), (16, 1.0), (32, 1.0)] {
        // The song starts in the middle of a phrase.
        let mut rig = Rig::new(6, cadence);
        let mut starts = Vec::new();
        let mut ends = Vec::new();
        let mut outgoing = None;
        rig.play(3.5, 3.5 + cadence as f32 * 8.0, |bar, seq| {
            if seq.outgoing != outgoing {
                match seq.outgoing {
                    Some(_) => starts.push(bar),
                    None => ends.push(bar),
                }
                outgoing = seq.outgoing;
            }
        });
        assert!(starts.len() >= 4, "cadence {cadence}: {starts:?}");
        let grid = cadence as f32 / 2.0;
        for (start, end) in starts.iter().zip(&ends) {
            assert!((end - start - dissolve).abs() < 0.05, "{start}..{end}");
            let middle = start + dissolve * 0.5;
            assert!(
                (middle / grid - (middle / grid).round()).abs() * grid < 0.05,
                "cadence {cadence}: midpoint {middle}"
            );
        }
    }
}

#[test]
fn the_trip_alternates_cadence_landscapes_and_half_cadence_tunnels() {
    let mut rig = Rig::new(6, 16);
    rig.at(0.1);
    let mut bar = 0_u32;
    let mut landscapes = vec![6];
    let mut tunnels = Vec::new();
    for step in 0..(LANDSCAPE_CYCLE.len() * 2) {
        let hold = hold_bars_for(rig.preset, 16);
        assert_eq!(hold, if step % 2 == 0 { 16 } else { 8 }, "step {step}");
        for _ in 0..hold {
            bar += 1;
            rig.at(bar as f32 + 0.1);
        }
        match kind_of(rig.preset) {
            PresetKind::Gate => tunnels.push(rig.preset),
            PresetKind::Landscape => landscapes.push(rig.preset),
        }
        assert_eq!(kind_of(rig.preset) == PresetKind::Gate, step % 2 == 0);
    }
    for id in LANDSCAPE_CYCLE {
        assert!(landscapes.contains(&id), "missed landscape {id}");
    }
    for id in GATE_CYCLE {
        assert!(tunnels.contains(&id), "missed tunnel {id}");
    }
    assert!(tunnels.iter().all(|id| GATE_CYCLE.contains(id)));
}

#[test]
fn a_seek_counts_as_one_bar_toward_the_next_preset() {
    let mut rig = Rig::new(6, 8);
    for bar in [0.0, 100.0, 4.0, 200.0, 60.0, 300.0, 1.0, 400.0] {
        rig.at(bar);
        assert_eq!(rig.preset, 6, "at {bar}");
    }
    // Seven bars are held; the swap waits for the grid at bar 404.
    for bar in [401.0, 402.0, 403.0] {
        rig.at(bar);
        assert_eq!(rig.preset, 6, "at {bar}");
    }
    rig.at(404.0);
    assert_eq!(rig.preset, GATE_CYCLE[0]);
    assert!(rig.changed);
}

#[test]
fn a_frame_stall_past_the_swap_does_not_wait_for_another_grid_step() {
    let mut rig = Rig::new(14, 8);
    rig.play(0.0, 7.7, |_, _| {});
    assert_eq!(rig.preset, 14);
    rig.at(8.35);
    assert_eq!(rig.preset, GATE_CYCLE[0]);
    assert_eq!(rig.seq.outgoing, Some(14));
}

#[test]
fn a_switch_by_hand_out_of_a_tunnel_pulls_back_from_the_gate() {
    let mut rig = Rig::new(10, 16);
    rig.auto.enabled = false;
    rig.at(0.0);
    rig.preset = 14;
    rig.at(0.1);
    rig.at(0.25);
    assert_eq!(rig.seq.passage(), Passage::OutOfTunnel);
    assert!(rig.seq.shot.push > 1.5);
    assert!(rig.seq.light.lit > 0.9);
    rig.at(1.25);
    assert!((rig.seq.shot.push - 1.0).abs() < 1e-4);
    rig.at(2.25);
    assert_eq!(rig.seq.outgoing, None);
    assert!(rig.seq.shot.push < 0.05);
}

#[test]
fn a_switch_by_hand_while_playing_starts_on_the_next_beat() {
    let mut rig = Rig::new(14, 16);
    rig.auto.enabled = false;
    rig.at(4.3);
    rig.preset = 15;
    rig.at(4.4);
    assert_eq!(rig.seq.outgoing, None, "waits for the beat");
    assert_eq!(rig.seq.upcoming(), Some(15));
    rig.at(4.51);
    assert_eq!(rig.seq.current, 15);
    assert_eq!(rig.seq.outgoing, Some(14));
    // Eight beats long, from the beat at 4.5.
    rig.at(5.5);
    assert!((rig.seq.blend - 0.5).abs() < 1e-4, "{}", rig.seq.blend);
    rig.at(6.5);
    assert_eq!(rig.seq.outgoing, None);

    // Choosing the shown preset again before the beat cancels the switch.
    rig.preset = 16;
    rig.at(7.05);
    rig.preset = 15;
    rig.at(7.1);
    rig.at(7.6);
    assert_eq!(rig.seq.current, 15);
    assert_eq!(rig.seq.outgoing, None);
}

#[test]
fn a_switch_by_hand_into_a_tunnel_goes_through_the_gate() {
    let mut rig = Rig::new(14, 16);
    rig.auto.enabled = false;
    rig.at(0.0);
    rig.preset = 10;
    rig.at(0.1);
    rig.at(0.25);
    assert_eq!(rig.seq.passage(), Passage::IntoGate);
    rig.at(1.25);
    assert!((rig.seq.outgoing_shot.push - 1.0).abs() < 1e-4);
    assert!(rig.seq.outgoing_light.lit > 0.9);
}

#[test]
fn a_non_tunnel_preset_morphs_without_a_gate_passage() {
    for (from, to) in [(14, 1), (1, 14)] {
        let mut rig = Rig::new(from, 16);
        rig.auto.enabled = false;
        rig.at(0.0);
        rig.preset = to;
        rig.at(0.1);
        rig.at(0.25);
        assert_eq!(rig.seq.passage(), Passage::Morph);
        rig.at(1.25);
        assert_eq!(rig.seq.outgoing_shot.push, 0.0);
    }
}

#[test]
fn a_switch_by_hand_while_stopped_takes_six_seconds() {
    let mut seq = PartySequencer {
        last_dt: 1.5,
        last_elapsed_dt: 1.5,
        ..PartySequencer::default()
    };
    let mut preset = 14;
    let auto = AutoAdvanceConfig {
        enabled: false,
        cadence: PartyCadence::Fixed(16),
        excluded_mask: 0,
        semantic: false,
    };
    let beat = BeatClock::default();

    seq.update_beat(&mut preset, auto, &mut false, &beat, false, None);
    assert_eq!(seq.current, 14);
    assert_eq!(seq.outgoing, Some(0));
    assert_eq!(seq.blend, 0.0);

    seq.update_beat(&mut preset, auto, &mut false, &beat, false, None);
    assert!((seq.blend - 0.25).abs() < 1e-4);

    seq.update_beat(&mut preset, auto, &mut false, &beat, false, None);
    seq.update_beat(&mut preset, auto, &mut false, &beat, false, None);
    assert!((seq.blend - 0.75).abs() < 1e-4);

    seq.update_beat(&mut preset, auto, &mut false, &beat, false, None);
    assert_eq!(seq.outgoing, None);
    assert!((seq.blend - 1.0).abs() < 1e-4);
}

#[test]
fn a_timed_morph_uses_elapsed_time_when_a_frame_is_stalled() {
    let now = Instant::now();
    let mut seq = PartySequencer {
        last_frame: Some(now),
        ..PartySequencer::default()
    };
    let mut preset = 1;
    let auto = AutoAdvanceConfig {
        enabled: false,
        cadence: PartyCadence::Fixed(16),
        excluded_mask: 0,
        semantic: false,
    };
    let beat = BeatClock::default();

    seq.update_beat(&mut preset, auto, &mut false, &beat, false, None);
    let time = seq.advance_live_motion(
        now + std::time::Duration::from_secs(8),
        0.0,
        1.0,
        0.0,
        &beat,
        false,
    );
    assert_eq!(seq.last_dt, 0.1, "shader time remains frame-clamped");
    assert!(
        (time - 0.02).abs() < 1e-6,
        "shader integrator uses clamped dt"
    );

    seq.update_beat(&mut preset, auto, &mut false, &beat, false, None);
    assert_eq!(seq.outgoing, None, "timed morph follows real elapsed time");
    assert_eq!(seq.blend, 1.0);
}

#[test]
fn a_new_timed_morph_does_not_consume_a_stall_before_the_pick() {
    let mut seq = PartySequencer {
        last_elapsed_dt: 8.0,
        ..PartySequencer::default()
    };
    let mut preset = 1;
    let auto = AutoAdvanceConfig {
        enabled: false,
        cadence: PartyCadence::Fixed(16),
        excluded_mask: 0,
        semantic: false,
    };
    seq.update_beat(
        &mut preset,
        auto,
        &mut false,
        &BeatClock::default(),
        false,
        None,
    );
    assert_eq!(seq.outgoing, Some(0));
    assert_eq!(seq.blend, 0.0);
}

#[test]
fn an_interrupted_morph_catches_up_from_a_snapshot_in_one_second() {
    let mut seq = PartySequencer {
        last_elapsed_dt: 0.30,
        ..PartySequencer::default()
    };
    let auto = AutoAdvanceConfig {
        enabled: false,
        cadence: PartyCadence::Fixed(16),
        excluded_mask: 0,
        semantic: false,
    };
    let beat = BeatClock::default();
    let mut preset = 1;

    seq.update_beat(&mut preset, auto, &mut false, &beat, false, None);
    assert_eq!(seq.outgoing, Some(0));
    assert_eq!(seq.blend, 0.0);
    assert_eq!(seq.outgoing_snapshot_id, None);

    preset = 2;
    seq.update_beat(&mut preset, auto, &mut false, &beat, false, None);
    assert_eq!(seq.current, 2);
    assert_eq!(seq.outgoing, Some(1));
    assert_eq!(seq.outgoing_snapshot_id, Some(1));
    assert_eq!(seq.blend, 0.0);
    seq.update_beat(&mut preset, auto, &mut false, &beat, false, None);
    assert!((seq.blend - 0.30).abs() < 1e-4);

    // While the song plays, an interrupting switch does not wait for a beat.
    preset = 3;
    seq.update_beat(&mut preset, auto, &mut false, &beat, true, None);
    assert_eq!(seq.outgoing, Some(2));
    assert_eq!(seq.outgoing_snapshot_id, Some(2));
    assert_eq!(seq.passage(), Passage::Morph);
}

#[test]
fn pausing_relaxes_the_push_and_the_gate_light() {
    let mut rig = Rig::new(14, 16);
    rig.play(0.0, 15.0, |_, _| {});
    let (push, lit) = (rig.seq.shot.push, rig.seq.light.lit);
    assert!(push > 0.4 && lit > 0.5);
    rig.seq.last_dt = 0.1;
    rig.playing = false;
    rig.at(15.0);
    assert!(rig.seq.shot.push < push);
    assert!(rig.seq.light.lit < lit);
    assert_eq!(rig.seq.upcoming(), None);
}

#[test]
fn a_tunnel_goes_from_the_departed_realm_to_the_next_one_in_color() {
    let red = LANDSCAPE_CYCLE[0];
    let color = |preset: usize| {
        if preset == red {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 0.0, 1.0]
        }
    };
    let mut rig = Rig::new(red, 16);
    let mut tints = Vec::new();
    rig.play(0.0, 23.0, |_, seq| {
        if kind_of(seq.current) == PresetKind::Gate {
            tints.push(seq.tunnel_tint(color));
        }
    });
    let first = tints.first().unwrap();
    let last = tints.last().unwrap();
    assert!(first[0] > 0.95 && first[2] < 0.05, "{first:?}");
    assert!(last[2] > 0.85 && last[0] < 0.15, "{last:?}");
    assert!(tints.windows(2).all(|pair| pair[1][0] <= pair[0][0] + 1e-5));
}

#[test]
fn sections_mode_arrives_on_each_section_downbeat_and_holds_last_section() {
    use mixjam_techno::application::{Section, TICKS_PER_BAR};

    let sections = vec![
        Section {
            start_tick: 0,
            name: "Intro".into(),
        },
        Section {
            start_tick: 16 * TICKS_PER_BAR,
            name: "Madness".into(),
        },
        Section {
            start_tick: 48 * TICKS_PER_BAR,
            name: "Bridge".into(),
        },
        Section {
            start_tick: 56 * TICKS_PER_BAR,
            name: "Outro".into(),
        },
    ];
    let mut seq = PartySequencer::default();
    let mut preset = 6;
    seq.jump_to(preset);
    let auto = AutoAdvanceConfig {
        enabled: true,
        cadence: PartyCadence::Sections,
        excluded_mask: 0,
        semantic: false,
    };
    let mut arrivals = Vec::new();
    let mut departures = Vec::new();
    let mut prev_preset = preset;
    for step in 0..=(80 * 32) {
        let bar = step as f32 / 32.0;
        let beat =
            BeatClock::from_ticks(f64::from(bar) * f64::from(TICKS_PER_BAR), 140.0, &sections)
                .with_song_bounds(Some(80.0), 0.0, 0.0);
        seq.update_beat(&mut preset, auto, &mut false, &beat, true, None);
        if preset != prev_preset {
            match kind_of(preset) {
                PresetKind::Gate => departures.push(bar),
                PresetKind::Landscape => arrivals.push((bar, seq.passage())),
            }
            prev_preset = preset;
        }
    }
    // Departures lead into each section boundary by the section's wormhole length
    // (16-bar -> 4-bar wormhole at 12, 32-bar -> 8-bar at 40, 8-bar -> 2-bar at 54).
    assert_eq!(departures.len(), 3, "departures={departures:?}");
    assert!((departures[0] - 11.5).abs() < 0.05, "{departures:?}");
    assert!((departures[1] - 39.5).abs() < 0.05, "{departures:?}");
    assert!((departures[2] - 53.75).abs() < 0.05, "{departures:?}");

    // Arrivals open each new landscape right on the section boundary (16, 48, 56),
    // and the final Outro section holds its single landscape to bar 80.
    assert_eq!(arrivals.len(), 3, "arrivals={arrivals:?}");
    assert!((arrivals[0].0 - 15.5).abs() < 0.05, "{arrivals:?}");
    assert!((arrivals[1].0 - 47.5).abs() < 0.05, "{arrivals:?}");
    assert!((arrivals[2].0 - 55.75).abs() < 0.05, "{arrivals:?}");
    assert!(arrivals.iter().all(|(_, p)| *p == Passage::OutOfTunnel));
    assert_eq!(kind_of(preset), PresetKind::Landscape);
}

#[test]
fn sections_mode_falls_back_to_16_bars_without_sections() {
    let mut rig = Rig::new(6, 8);
    rig.auto.cadence = PartyCadence::Sections;
    let mut swapped_at = None;
    rig.play(0.0, 20.0, |bar, seq| {
        if seq.outgoing.is_some() && swapped_at.is_none() {
            swapped_at = Some(bar);
        }
    });
    // Fallback is 16 bars (dissolve starts at 15.5), not the unused 8-bar setting.
    let bar = swapped_at.expect("fallback swap must trigger");
    assert!((bar - 15.5).abs() < 0.05, "swapped at {bar}");
}

#[test]
fn sections_mode_morphs_cleanly_across_very_short_sections() {
    use mixjam_techno::application::{Section, TICKS_PER_BAR};

    let sections = vec![
        Section {
            start_tick: 0,
            name: "Tag".into(),
        },
        Section {
            start_tick: 4 * TICKS_PER_BAR,
            name: "Drop".into(),
        },
    ];
    let mut seq = PartySequencer::default();
    let mut preset = 6;
    seq.jump_to(preset);
    let auto = AutoAdvanceConfig {
        enabled: true,
        cadence: PartyCadence::Sections,
        excluded_mask: 0,
        semantic: false,
    };
    let mut saw_morph = false;
    for step in 0..=(8 * 32) {
        let bar = step as f32 / 32.0;
        let beat =
            BeatClock::from_ticks(f64::from(bar) * f64::from(TICKS_PER_BAR), 140.0, &sections);
        seq.update_beat(&mut preset, auto, &mut false, &beat, true, None);
        if seq.outgoing == Some(6) {
            saw_morph = true;
            assert_eq!(seq.passage(), Passage::Morph);
            assert_eq!(kind_of(preset), PresetKind::Landscape);
        }
    }
    assert!(saw_morph);
    assert_ne!(preset, 6);
}

#[test]
fn a_single_realm_stays_on_screen_across_a_short_section() {
    use mixjam_techno::application::{Section, TICKS_PER_BAR};

    let sections = [0, 4].map(|bar| Section {
        start_tick: bar * TICKS_PER_BAR,
        name: format!("Section {bar}"),
    });
    let mut rig = Rig::new(8, 16);
    rig.auto.cadence = PartyCadence::Sections;
    rig.auto.excluded_mask = LANDSCAPE_CYCLE
        .iter()
        .copied()
        .filter(|&id| id != 8)
        .fold(0_u128, |mask, id| mask | (1_u128 << id));
    for step in 0..=8 * 32 {
        let bar = step as f32 / 32.0;
        let beat =
            BeatClock::from_ticks(f64::from(bar) * f64::from(TICKS_PER_BAR), 140.0, &sections);
        rig.seq.update_beat(
            &mut rig.preset,
            rig.auto,
            &mut rig.changed,
            &beat,
            rig.playing,
            None,
        );
        assert_eq!(rig.seq.outgoing, None, "self-transition at bar {bar}");
    }
    assert_eq!(rig.preset, 8);
    assert!(!rig.changed);
    assert!(rig.seq.shot.drift_bars > 7.9);
}

#[test]
fn excluded_mask_skips_new_town_and_updates_upcoming_and_tunnel_tint() {
    // Aurora (6) sits right before New Town (8), which leads into Neon Grove (23).
    let mask = 1_u128 << 8;
    let mut rig = Rig::new(6, 8);
    rig.auto.excluded_mask = mask;
    let mut visited = Vec::new();
    rig.play(0.0, 13.0, |_, seq| {
        if visited.last().copied() != Some(seq.current) {
            visited.push(seq.current);
        }
        if kind_of(seq.current) == PresetKind::Gate {
            assert_eq!(seq.upcoming(), Some(23));
            let tint = seq.tunnel_tint(|p| {
                if p == 8 {
                    [1.0, 0.0, 0.0]
                } else if p == 23 {
                    [0.0, 0.0, 1.0]
                } else {
                    [0.0, 1.0, 0.0]
                }
            });
            assert_eq!(
                tint[0], 0.0,
                "tunnel tint must not blend toward excluded preset"
            );
        }
    });
    assert!(
        !visited.contains(&8),
        "New Town must be skipped: {visited:?}"
    );
    assert!(
        visited.contains(&23),
        "Neon Grove must follow tunnel: {visited:?}"
    );
}

#[test]
fn excluded_mask_skips_excluded_tunnel_and_falls_back_when_all_excluded() {
    let tunnel_skip = 1_u128 << GATE_CYCLE[0];
    assert_eq!(next_in_cycle(&GATE_CYCLE, None, tunnel_skip), GATE_CYCLE[1]);
    assert_eq!(next_in_cycle(&LANDSCAPE_CYCLE, Some(6), 1_u128 << 8), 23);

    let all_landscapes = LANDSCAPE_CYCLE
        .iter()
        .fold(0_u128, |acc, &id| acc | (1_u128 << id));
    assert_eq!(
        next_in_cycle(&LANDSCAPE_CYCLE, Some(LANDSCAPE_CYCLE[0]), all_landscapes),
        LANDSCAPE_CYCLE[1]
    );

    let high_mask = 1_u128 << 80 | (1_u128 << 100);
    assert!(is_excluded(high_mask, 80));
    assert!(is_excluded(high_mask, 100));
    assert!(!is_excluded(high_mask, 79));
}

#[test]
fn each_voyage_tours_only_its_own_landscapes_in_narrative_order() {
    use super::super::shaders::{voyage_excluded_mask, voyage_landscapes};
    use mixjam_techno::application::options::PartyVoyage;

    for voyage in PartyVoyage::ALL {
        let expected = voyage_landscapes(voyage);
        if expected.is_empty() {
            continue;
        }
        let mask = voyage_excluded_mask(voyage);
        let mut rig = Rig::new(expected[0], 8);
        rig.auto.excluded_mask = mask;
        let mut seen_landscapes = Vec::new();
        let bars = (expected.len() as f32 + 1.0) * 12.0;
        rig.play(0.0, bars, |_, seq| {
            let cur = seq.current;
            if kind_of(cur) == PresetKind::Landscape && seen_landscapes.last().copied() != Some(cur)
            {
                assert!(
                    expected.contains(&cur),
                    "voyage {voyage:?} leaked landscape {cur}"
                );
                seen_landscapes.push(cur);
            }
        });
        assert!(
            seen_landscapes.starts_with(expected),
            "voyage {voyage:?}: expected prefix {expected:?}, got {seen_landscapes:?}"
        );
    }
}

#[test]
fn abstract_voyage_starts_without_a_saved_landscape_even_in_the_last_section() {
    let mut rig = Rig::new(27, 8);
    rig.auto.excluded_mask = super::super::shaders::LANDSCAPE_MASK;
    rig.auto.cadence = PartyCadence::Sections;
    let beat = BeatClock {
        has_sections: true,
        section_start_bar: Some(0.0),
        ..Default::default()
    };
    for playing in [false, true] {
        rig.seq.update_beat(
            &mut rig.preset,
            rig.auto,
            &mut rig.changed,
            &beat,
            playing,
            None,
        );
        assert_eq!(rig.preset, if playing { ABSTRACT_3D_CYCLE[0] } else { 27 });
        assert_eq!(rig.seq.current, rig.preset);
        assert!(rig.seq.outgoing.is_none());
    }
    assert!(rig.changed);
}

#[test]
fn abstract_3d_voyage_tours_all_pure_shaders_without_landscapes() {
    use super::super::shaders::{ABSTRACT_3D_CYCLE, voyage_excluded_mask};
    use mixjam_techno::application::options::PartyVoyage;

    let mask = voyage_excluded_mask(PartyVoyage::Abstract3d);
    let mut rig = Rig::new(ABSTRACT_3D_CYCLE[0], 8);
    rig.auto.excluded_mask = mask;
    let mut seen = Vec::new();
    let bars = (ABSTRACT_3D_CYCLE.len() as f32 + 1.0) * 8.0;
    rig.play(0.0, bars, |_, seq| {
        let cur = seq.current;
        assert_eq!(
            kind_of(cur),
            PresetKind::Gate,
            "Abstract3d leaked landscape {cur}"
        );
        if seen.last().copied() != Some(cur) {
            seen.push(cur);
        }
    });
    assert!(
        seen.starts_with(&ABSTRACT_3D_CYCLE),
        "expected prefix {ABSTRACT_3D_CYCLE:?}, got {seen:?}"
    );
}

#[test]
fn disabled_auto_advance_does_not_apply_voyage_tint_to_a_manual_gate() {
    use super::super::shaders::voyage_excluded_mask;
    use mixjam_techno::application::options::PartyVoyage;

    let mut rig = Rig::new(GATE_CYCLE[0], 16);
    rig.auto.excluded_mask = voyage_excluded_mask(PartyVoyage::NeonFuture);
    let tint = |id| {
        if id == 8 {
            [0.0, 0.0, 1.0]
        } else {
            [1.0, 0.0, 0.0]
        }
    };
    rig.auto.enabled = false;
    rig.at(0.0);
    assert_eq!(rig.seq.tunnel_tint(tint), [1.0, 0.0, 0.0]);

    rig.auto.enabled = true;
    rig.at(0.25);
    assert_eq!(rig.seq.tunnel_tint(tint), [0.0, 0.0, 1.0]);
}

#[path = "sequencer/camera_tests.rs"]
mod camera_tests;
