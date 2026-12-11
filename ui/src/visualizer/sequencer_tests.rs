use super::*;

#[test]
fn offline_clock_keeps_one_second_frame_step() {
    let mut seq = PartySequencer::default();
    let time = seq.advance_time_dt(1.0, 0.0);

    assert!((time - 0.2).abs() < 1e-12);
    assert_eq!(seq.last_dt, 1.0);
}

#[test]
fn live_clock_caps_shader_step_but_keeps_elapsed_suspension_time() {
    let mut seq = PartySequencer::default();
    let start = std::time::Instant::now();
    seq.advance_time(start, 0.0);
    seq.advance_time(start + std::time::Duration::from_secs(2), 0.0);

    assert_eq!(seq.last_dt, 0.1);
    assert_eq!(seq.last_elapsed_dt, 2.0);
}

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
                sections: false,
                bars: cadence,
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
fn the_push_is_one_curve_that_goes_on_through_the_swap() {
    for cadence in [8, 16] {
        let mut rig = Rig::new(14, cadence);
        let swap = cadence as f32;
        let gate = gate_of(14);
        let size = [1920.0, 1080.0];
        let mut last_zoom = 0.0;
        let mut zoom_at_swap = 0.0;
        let mut steps = Vec::new();
        rig.play(
            0.0,
            swap + dissolve_bars(cadence) * 0.5 - 0.05,
            |bar, seq| {
                let shot = match seq.outgoing {
                    Some(_) => seq.outgoing_shot,
                    None => seq.shot,
                };
                if bar < swap - GATE_PUSH_BARS {
                    assert_eq!(shot.push, 0.0, "bar {bar}");
                    return;
                }
                let zoom = camera(gate, size, size, shot).zoom;
                assert!(zoom >= last_zoom - 1e-4, "bar {bar}: {last_zoom} -> {zoom}");
                // Past the zoom's ceiling there is nothing left to speed up.
                if last_zoom > 0.0 && zoom < 15.9 {
                    steps.push(zoom.ln() - last_zoom.ln());
                }
                last_zoom = zoom;
                if (bar - swap).abs() < 0.001 {
                    zoom_at_swap = zoom;
                }
            },
        );
        // The zoom's logarithm speeds up: no stall on the swap's downbeat.
        assert!(
            steps.windows(2).all(|pair| pair[1] >= pair[0] - 1e-4),
            "cadence {cadence}"
        );
        let on_screen = screen_gate(
            gate.unwrap(),
            camera(
                gate,
                size,
                size,
                Shot {
                    push: 1.0,
                    ..Shot::default()
                },
            ),
            size,
            size,
        );
        assert!(zoom_at_swap > 6.0, "{zoom_at_swap}");
        assert!(on_screen.half[1] * 2.0 > 0.6, "{on_screen:?}");
        assert_eq!(rig.seq.passage(), Passage::IntoGate);
    }
}

#[test]
fn every_gate_fills_most_of_the_frame_at_the_swap() {
    let view = [1920.0, 1080.0];
    let backdrop = [1376.0, 768.0];
    for preset in LANDSCAPE_CYCLE {
        let gate = gate_of(preset).unwrap();
        let shot = Shot {
            push: 1.0,
            ..Shot::default()
        };
        let cam = camera(Some(gate), view, backdrop, shot);
        let on_screen = screen_gate(gate, cam, view, backdrop);
        let share = on_screen.bounds_half[1] * 2.0;
        assert!((0.7..=1.01).contains(&share), "{}: {share}", preset);
        // The camera never looks past the painting.
        let span = cover(view, backdrop);
        for (center, span) in cam.center.iter().zip(span) {
            let half = span / cam.zoom / 2.0;
            assert!(center - half >= -1e-4 && center + half <= 1.0001);
        }
    }
}

#[test]
fn prism_bridge_camera_zoom_accounts_for_its_rotated_gate_height() {
    let view = [1920.0, 1080.0];
    let backdrop = [1376.0, 768.0];
    let gate = gate_of(27).unwrap();
    assert_ne!(gate.tilt, 0.0);
    let cam = camera(
        Some(gate),
        view,
        backdrop,
        Shot {
            push: 1.0,
            ..Shot::default()
        },
    );
    let on_screen = screen_gate(gate, cam, view, backdrop);
    assert!(
        (on_screen.bounds_half[1] * 2.0 - GATE_FILL).abs() < 1e-4,
        "Prism Bridge rotated opening height was {}, expected {GATE_FILL}",
        on_screen.bounds_half[1] * 2.0
    );
    // The local aperture size remains available for the compose shader.
    assert!((on_screen.half[1] - gate.half[1] * cam.zoom / cover(view, backdrop)[1]).abs() < 1e-5);
}

#[test]
fn a_narrow_window_keeps_each_resting_gate_on_screen() {
    let view = [900.0, 700.0];
    let backdrop = [1376.0, 768.0];
    for preset in LANDSCAPE_CYCLE {
        let gate = gate_of(preset).unwrap();
        let cam = camera(Some(gate), view, backdrop, Shot::default());
        let on_screen = screen_gate(gate, cam, view, backdrop);
        assert!(
            on_screen.center.iter().all(|c| (0.05..=0.95).contains(c)),
            "{preset}: {on_screen:?}"
        );
    }
    // A wide window shows the painting as it is.
    let cam = camera(gate_of(14), [1376.0, 768.0], backdrop, Shot::default());
    assert_eq!(cam.center, [0.5, 0.5]);
    assert_eq!(cam.zoom, 1.0);
}

#[test]
fn the_gate_shimmers_then_ignites_on_the_downbeat_before_the_push() {
    let mut rig = Rig::new(14, 16);
    let mut first_shimmer = None;
    let mut ignition = None;
    rig.play(0.0, 15.0, |bar, seq| {
        if seq.light.shimmer > 0.0 {
            first_shimmer.get_or_insert(bar);
        }
        if seq.light.burst_age >= 0.0 {
            ignition.get_or_insert(bar);
        }
    });
    assert_eq!(first_shimmer, Some(8.0));
    // The swap is at 16, the push starts at 14, and the ignition leads it.
    assert_eq!(ignition, Some(13.0));
    assert!(rig.seq.light.lit > 0.8);
}

#[test]
fn the_camera_exits_through_the_new_town_gate_and_pulls_back() {
    for cadence in [8, 16] {
        let mut rig = Rig::new(10, cadence);
        let swap = (cadence / 2) as f32;
        let size = [1920.0, 1080.0];
        let mut saw_passage = false;
        let mut zoom_at_swap = 0.0;
        let mut lit_at_swap = 0.0;
        let mut prev_zoom = f32::INFINITY;
        let mut max_pull_rate = 0.0_f32;
        let mut zoom_after_pull = 0.0;
        let mut lit_after_cool = 1.0;

        rig.play(0.0, swap + GATE_PUSH_BARS + 1.5, |bar, seq| {
            if kind_of(seq.current) != PresetKind::Landscape {
                return;
            }
            if seq.outgoing.is_some() {
                assert_eq!(seq.passage(), Passage::OutOfTunnel);
                saw_passage = true;
            }
            let zoom = camera(gate_of(seq.current), size, size, seq.shot).zoom;
            if bar <= swap + GATE_PUSH_BARS {
                assert!(
                    zoom <= prev_zoom + 1e-4,
                    "cadence {cadence} bar {bar}: {prev_zoom} -> {zoom}"
                );
                prev_zoom = zoom;
                max_pull_rate = max_pull_rate.max(seq.shot.push_rate);
            }
            if (bar - swap).abs() < 0.001 {
                zoom_at_swap = zoom;
                lit_at_swap = seq.light.lit;
            }
            if (bar - (swap + GATE_PUSH_BARS)).abs() < 0.001 {
                zoom_after_pull = zoom;
            }
            if (bar - (swap + GATE_PUSH_BARS + 0.5)).abs() < 0.001 {
                assert!((seq.light.lit - 0.5).abs() < 0.001);
            }
            if (bar - (swap + GATE_PUSH_BARS + 1.25)).abs() < 0.001 {
                lit_after_cool = seq.light.lit;
            }
        });

        assert!(saw_passage, "cadence {cadence}");
        assert!(zoom_at_swap > 4.0, "cadence {cadence}: {zoom_at_swap}");
        assert!(lit_at_swap > 0.8, "cadence {cadence}: {lit_at_swap}");
        assert!(max_pull_rate > 0.1, "cadence {cadence}: {max_pull_rate}");
        assert!(
            (zoom_after_pull - 1.0).abs() < 0.02,
            "cadence {cadence}: {zoom_after_pull}"
        );
        assert_eq!(lit_after_cool, 0.0, "cadence {cadence}");
    }
}

#[test]
fn short_cadences_hand_the_arrival_pull_into_the_next_departure_continuously() {
    for cadence in [1, 2, 3] {
        let mut rig = Rig::new(10, cadence);
        let arrival = 1.0; // Each tunnel lasts one bar at these cadences.
        let departure = arrival + cadence as f32;
        let span = push_bars_for_hold(hold_bars_for(LANDSCAPE_CYCLE[0], cadence) as f32);
        rig.play(0.0, departure, |bar, seq| {
            if bar < arrival {
                return;
            }
            let shot = if seq.passage() == Passage::IntoGate {
                seq.outgoing_shot
            } else {
                seq.shot
            };
            let pulling_back = (arrival + span - bar) / span;
            let pushing_in = (bar - (departure - span)) / span;
            let expected = pulling_back.max(pushing_in).max(0.0);
            assert!(
                (shot.push - expected).abs() < 1e-4,
                "cadence {cadence}, bar {bar}: {} != {expected}",
                shot.push
            );
        });
        assert_eq!(rig.seq.passage(), Passage::IntoGate);
    }
}

#[test]
fn stopping_and_resetting_the_beat_does_not_snap_an_arriving_camera() {
    let mut rig = Rig::new(10, 16);
    rig.play(0.0, 8.0, |_, _| {});
    assert_eq!(rig.seq.passage(), Passage::OutOfTunnel);
    let before_push = rig.seq.shot.push;
    let before_blend = rig.seq.blend;
    let expected_push = relaxed(before_push, 1.0 / 60.0);
    rig.seq.last_dt = 1.0 / 60.0;
    rig.playing = false;
    rig.at(0.0);

    assert!((rig.seq.shot.push - expected_push).abs() < 1e-5);
    assert!((rig.seq.blend - before_blend).abs() < 1e-5);
    assert!(rig.seq.outgoing.is_some());
    assert_eq!(rig.seq.passage(), Passage::OutOfTunnel);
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
        sections: false,
        bars: 16,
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
        sections: false,
        bars: 16,
        excluded_mask: 0,
        semantic: false,
    };
    let beat = BeatClock::default();

    seq.update_beat(&mut preset, auto, &mut false, &beat, false, None);
    let time = seq.advance_time(now + std::time::Duration::from_secs(8), 0.0);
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
        sections: false,
        bars: 16,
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
        sections: false,
        bars: 16,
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
        sections: true,
        bars: 16,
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
    rig.auto.sections = true;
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
        sections: true,
        bars: 16,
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
    rig.auto.sections = true;
    rig.auto.excluded_mask = LANDSCAPE_CYCLE
        .iter()
        .copied()
        .filter(|&id| id != 8)
        .fold(0_u64, |mask, id| mask | (1_u64 << id));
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
fn smooth_pads_glide_slower_than_percussive_drops() {
    use super::super::drivers::Drivers;
    use mixjam_techno::application::analysis::BandFeatures;

    let pad = Drivers::of(&BandFeatures {
        fast: [0.35, 0.45, 0.40, 0.25],
        slow: [0.35, 0.45, 0.40, 0.25],
        punch: [0.02, 0.02, 0.01, 0.01],
        level: 0.55,
        flux: 0.04,
        spectrum_64: vec![0.3; 64],
    });
    let drop = Drivers::of(&BandFeatures {
        fast: [0.90, 0.65, 0.70, 0.75],
        slow: [0.70, 0.55, 0.50, 0.55],
        punch: [0.88, 0.55, 0.60, 0.70],
        level: 0.85,
        flux: 0.82,
        spectrum_64: vec![0.7; 64],
    });
    assert!(pad.smoothness() > 0.85);
    assert!(drop.smoothness() < 0.30);
    assert!(pad.motion_drive() * 2.0 < drop.motion_drive());

    let beat = BeatClock::default().with_song_bounds(Some(64.0), 0.0, 0.0);
    let mid_beat = BeatClock {
        bar_index: 20,
        ..beat.clone()
    };
    let mut seq_pad = PartySequencer::default();
    let mut seq_drop = PartySequencer::default();
    for _ in 0..120 {
        seq_pad.advance_offline_motion(
            1.0 / 60.0,
            pad.motion_drive(),
            pad.smoothness(),
            pad.level,
            &mid_beat,
            true,
        );
        seq_drop.advance_offline_motion(
            1.0 / 60.0,
            drop.motion_drive(),
            drop.smoothness(),
            drop.level,
            &mid_beat,
            true,
        );
    }
    assert!(
        seq_pad.last_speed * 1.8 < seq_drop.last_speed,
        "pad={} drop={}",
        seq_pad.last_speed,
        seq_drop.last_speed
    );
}

#[test]
fn fades_open_from_black_and_close_to_black_while_mid_song_breaks_stay_visible() {
    use mixjam_techno::application::{Section, TICKS_PER_BAR};

    let sections = vec![
        Section {
            start_tick: 0,
            name: "Fade In".into(),
        },
        Section {
            start_tick: 8 * TICKS_PER_BAR,
            name: "Breakdown".into(),
        },
        Section {
            start_tick: 16 * TICKS_PER_BAR,
            name: "Fade Out".into(),
        },
    ];
    let mut seq = PartySequencer::default();
    let step_at = |seq: &mut PartySequencer, bar: f32, level: f32, playing: bool| {
        let beat =
            BeatClock::from_ticks(f64::from(bar) * f64::from(TICKS_PER_BAR), 120.0, &sections)
                .with_song_bounds(Some(24.0), 8.0, 8.0);
        seq.advance_offline_motion(1.0 / 30.0, level * 0.4, 0.9, level, &beat, playing);
    };

    // Opening frame in Fade In starts at black and slow speed.
    step_at(&mut seq, 0.0, 0.0, true);
    assert!(seq.fade_visibility < 0.05, "start={}", seq.fade_visibility);
    assert!(seq.last_speed < 0.10, "start_speed={}", seq.last_speed);

    // Ramp through the 8-bar Fade In.
    for i in 1..=240 {
        let p = i as f32 / 240.0;
        step_at(&mut seq, p * 8.0, p * 0.6, true);
    }
    assert!(
        seq.fade_visibility > 0.85,
        "after_in={}",
        seq.fade_visibility
    );

    // Mid-song quiet Breakdown (zero level) slows down gently without blacking out.
    for i in 0..180 {
        step_at(&mut seq, 8.0 + (i as f32 / 180.0) * 7.5, 0.0, true);
    }
    assert!(
        seq.fade_visibility > 0.95,
        "mid_break={}",
        seq.fade_visibility
    );

    // Explicit Fade Out section glides smoothly to black and near-still speed.
    for i in 0..240 {
        let p = i as f32 / 240.0;
        step_at(&mut seq, 16.0 + p * 8.0, (1.0 - p) * 0.5, true);
    }
    assert!(seq.fade_visibility < 0.12, "end={}", seq.fade_visibility);
    assert!(seq.last_speed < 0.10, "end_speed={}", seq.last_speed);

    // Stopping live playback restores full visibility for browsing presets.
    for _ in 0..90 {
        step_at(&mut seq, 24.0, 0.0, false);
    }
    assert!(
        seq.fade_visibility > 0.98,
        "stopped={}",
        seq.fade_visibility
    );
}

#[test]
fn long_closing_clip_fade_uses_its_full_declared_span() {
    use mixjam_techno::application::{Section, TICKS_PER_BAR};

    let sections = [Section {
        start_tick: 0,
        name: "Outro".into(),
    }];
    let beat = |bar: f32| {
        BeatClock::from_ticks(f64::from(bar) * f64::from(TICKS_PER_BAR), 120.0, &sections)
            .with_song_bounds(Some(100.0), 0.0, 40.0)
    };
    assert_eq!(super::closing_fade_target(&beat(59.0), 59.0, 0.0), None);
    assert_eq!(
        super::closing_fade_target(&beat(60.0), 60.0, 0.0),
        Some(1.0)
    );
    let middle = super::closing_fade_target(&beat(80.0), 80.0, 1.0).unwrap();
    assert!((middle - 0.5).abs() < 1e-5, "middle={middle}");
    let quiet = super::closing_fade_target(&beat(80.0), 80.0, 0.0).unwrap();
    assert!(quiet > 0.0 && quiet < middle);
    assert_eq!(
        super::closing_fade_target(&beat(100.0), 100.0, 1.0),
        Some(0.0)
    );
}

#[test]
fn a_short_quiet_song_finishes_its_opening_before_the_closing_clip_fade() {
    let mut seq = PartySequencer::default();
    let beat = BeatClock::default().with_song_bounds(Some(8.0), 0.0, 4.0);
    assert_eq!(seq.fade_target(&beat, 4.0), 1.0);
    assert!(seq.fade_target(&beat, 6.0) < 0.5);
    assert_eq!(seq.fade_target(&beat, 8.0), 0.0);
}

#[test]
fn opening_fade_progress_is_not_reset_for_each_frame_in_the_first_quarter_bar() {
    use mixjam_techno::application::{Section, TICKS_PER_BAR};

    let sections = [Section {
        start_tick: 0,
        name: "Fade In".into(),
    }];
    let mut seq = PartySequencer::default();
    let mut visibility = Vec::new();
    for bar in [0.0_f32, 0.1, 0.2] {
        let beat =
            BeatClock::from_ticks(f64::from(bar) * f64::from(TICKS_PER_BAR), 120.0, &sections);
        seq.advance_offline_motion(1.0 / 30.0, 0.0, 1.0, 0.0, &beat, true);
        visibility.push(seq.fade_visibility);
    }
    assert!(visibility[1] > visibility[0], "{visibility:?}");
    assert!(visibility[2] > visibility[1], "{visibility:?}");
}

#[test]
fn seeking_back_to_the_opening_rearms_the_fade_once() {
    use mixjam_techno::application::{Section, TICKS_PER_BAR};

    let sections = [Section {
        start_tick: 0,
        name: "Fade In".into(),
    }];
    let auto = AutoAdvanceConfig {
        enabled: false,
        sections: false,
        bars: 16,
        excluded_mask: 0,
        semantic: false,
    };
    let mut seq = PartySequencer::default();
    let mut preset = 0;
    let mut changed = false;
    let mut step_at = |bar: f32| {
        let beat =
            BeatClock::from_ticks(f64::from(bar) * f64::from(TICKS_PER_BAR), 120.0, &sections);
        seq.advance_offline_motion(1.0 / 30.0, 0.0, 1.0, 0.0, &beat, true);
        seq.update_beat(&mut preset, auto, &mut changed, &beat, true, None);
        seq.fade_visibility
    };
    let before_seek = step_at(4.0);
    assert!(before_seek > 0.5, "before seek={before_seek}");
    let after_seek = step_at(0.1);
    assert!(after_seek < 0.1, "after seek={after_seek}");

    // At the same position, the fade target stays fixed. The second frame
    // moves closer only if it keeps the progress made on the seek frame.
    let next_frame = step_at(0.1);
    assert!(next_frame > after_seek, "{after_seek} -> {next_frame}");
    let advancing = step_at(0.2);
    assert!(advancing > next_frame, "{next_frame} -> {advancing}");
}

#[test]
fn excluded_mask_skips_new_town_and_updates_upcoming_and_tunnel_tint() {
    // Aurora (6) sits right before New Town (8), which leads into Neon Grove (23).
    let mask = 1_u64 << 8;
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
    let tunnel_skip = 1_u64 << GATE_CYCLE[0];
    assert_eq!(next_in_cycle(&GATE_CYCLE, None, tunnel_skip), GATE_CYCLE[1]);
    assert_eq!(next_in_cycle(&LANDSCAPE_CYCLE, Some(6), 1_u64 << 8), 23);

    let all_landscapes = LANDSCAPE_CYCLE
        .iter()
        .fold(0_u64, |acc, &id| acc | (1_u64 << id));
    assert_eq!(
        next_in_cycle(&LANDSCAPE_CYCLE, Some(LANDSCAPE_CYCLE[0]), all_landscapes),
        LANDSCAPE_CYCLE[1]
    );
}

#[test]
fn each_voyage_tours_only_its_own_landscapes_in_narrative_order() {
    use super::super::shaders::{voyage_excluded_mask, voyage_landscapes};
    use mixjam_techno::application::options::PartyVoyage;

    for voyage in PartyVoyage::ALL {
        let expected = voyage_landscapes(voyage);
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

#[test]
fn ambient_camera_drift_stays_within_overscan_and_centers_during_portal_push() {
    let view = [2560.0, 1440.0];
    let backdrop = [3840.0, 2160.0];
    let gate = gate_of(6).unwrap();
    let span = cover(view, backdrop);
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut prev_center: Option<[f32; 2]> = None;
    let period = 2.0 * std::f32::consts::TAU;
    for step in 0..=240 {
        let phase = (step as f32 / 240.0) * period;
        let shot = Shot {
            push: 0.0,
            push_rate: 0.0,
            drift_bars: 6.0,
            ambient: 1.0,
            drift_phase: phase,
            bass_breath: 0.65,
        };
        let cam = camera(Some(gate), view, backdrop, shot);
        assert!(cam.zoom > 1.08 && cam.zoom < 1.14, "zoom={}", cam.zoom);
        assert!(cam.parallax[2] > 0.99);
        for (axis, &extent) in span.iter().enumerate() {
            let half = extent / cam.zoom * 0.5;
            let shift = cam.parallax[axis].abs();
            assert!(
                cam.center[axis] - half - shift >= -1e-4
                    && cam.center[axis] + half + shift <= 1.0001,
                "axis {axis} overflow: center={} half={half} shift={shift}",
                cam.center[axis]
            );
        }
        if let Some(prev) = prev_center {
            let jump = ((cam.center[0] - prev[0]).hypot(cam.center[1] - prev[1])).abs();
            assert!(jump < 0.002, "phase step {step} jumped by {jump}");
        }
        prev_center = Some(cam.center);
        min_x = min_x.min(cam.center[0]);
        max_x = max_x.max(cam.center[0]);
    }
    assert!(
        max_x - min_x > 0.02,
        "camera sway too small: {min_x}..{max_x}"
    );

    // Pushing into the portal attenuates lateral parallax back to zero.
    let pushed = camera(
        Some(gate),
        view,
        backdrop,
        Shot {
            push: 0.75,
            push_rate: 0.5,
            drift_bars: 8.0,
            ambient: 1.0,
            drift_phase: 1.2,
            bass_breath: 0.8,
        },
    );
    assert_eq!(pushed.parallax[0], 0.0);
    assert_eq!(pushed.parallax[1], 0.0);
    assert_eq!(pushed.parallax[2], 0.0);
}

#[test]
fn tunnel_exit_hands_off_smoothly_into_ambient_lateral_motion() {
    let mut rig = Rig::new(10, 16);
    rig.seq.last_dt = 1.0 / 60.0;
    rig.seq.last_speed = 1.0;
    let size = [2560.0, 1440.0];
    let mut parallax_before_rest = 0.0_f32;
    let mut zoom_before = 0.0_f32;
    let mut zoom_at_rest = 0.0_f32;
    let mut zoom_after = 0.0_f32;

    rig.play(0.0, 12.0, |bar, seq| {
        if kind_of(seq.current) != PresetKind::Landscape {
            return;
        }
        let cam = camera(gate_of(seq.current), size, size, seq.shot);
        if (bar - 9.75).abs() < 0.01 {
            parallax_before_rest = cam.parallax[2];
            zoom_before = cam.zoom;
        }
        if (bar - 10.0).abs() < 0.01 {
            zoom_at_rest = cam.zoom;
        }
        if (bar - 10.25).abs() < 0.01 {
            zoom_after = cam.zoom;
        }
    });

    assert!(
        parallax_before_rest > 0.5,
        "sway should already blend in before push reaches zero: {parallax_before_rest}"
    );
    assert!(
        zoom_before > zoom_at_rest,
        "{zoom_before} -> {zoom_at_rest}"
    );
    assert!(
        (zoom_after - zoom_at_rest).abs() < 0.01,
        "arrival handoff should glide without a snap: {zoom_at_rest} -> {zoom_after}"
    );
}

#[test]
fn tunnel_travel_slows_for_ambient_caps_at_peak_and_splits_bands_cleanly() {
    use super::super::drivers::Drivers;
    use mixjam_techno::application::analysis::BandFeatures;

    let ambient = BandFeatures {
        fast: [0.16, 0.22, 0.18, 0.10],
        slow: [0.16, 0.22, 0.18, 0.10],
        punch: [0.01, 0.01, 0.01, 0.01],
        level: 0.24,
        flux: 0.03,
        spectrum_64: vec![0.15; 64],
    };
    let peak = BandFeatures {
        fast: [0.95, 0.85, 0.90, 0.92],
        slow: [0.90, 0.80, 0.82, 0.85],
        punch: [0.95, 0.78, 0.85, 0.90],
        level: 0.96,
        flux: 0.90,
        spectrum_64: vec![0.85; 64],
    };
    let bass_only = BandFeatures {
        fast: [1.0, 0.0, 0.0, 0.0],
        slow: [1.0, 0.0, 0.0, 0.0],
        punch: [1.0, 0.0, 0.0, 0.0],
        level: 0.80,
        flux: 0.45,
        spectrum_64: vec![0.0; 64],
    };
    let high_mid_only = BandFeatures {
        fast: [0.0, 0.0, 0.9, 0.0],
        slow: [0.0, 0.0, 0.8, 0.0],
        punch: [0.0, 0.0, 0.9, 0.0],
        level: 0.55,
        flux: 0.50,
        spectrum_64: vec![0.0; 64],
    };

    let bass_split = Drivers::of(&bass_only).split_bands(bass_only.slow);
    assert!(
        bass_split[0] > 0.60 && bass_split[0] < 0.92,
        "bass should compress cleanly: {bass_split:?}"
    );
    assert_eq!(bass_split[1], 0.0);
    assert_eq!(bass_split[2], 0.0);
    assert_eq!(bass_split[3], 0.0);

    let mid_split = Drivers::of(&high_mid_only).split_bands(high_mid_only.slow);
    assert_eq!(mid_split[0], 0.0);
    assert_eq!(mid_split[1], 0.0);
    assert!(mid_split[2] > 0.70, "high-mid split too low: {mid_split:?}");
    assert_eq!(mid_split[3], 0.0);

    let mid_beat = BeatClock {
        bar_index: 20,
        ..BeatClock::default().with_song_bounds(Some(64.0), 0.0, 0.0)
    };
    let step_seq = |seq: &mut PartySequencer, feat: &BandFeatures, playing: bool| {
        let d = Drivers::of(feat);
        let b = if playing {
            d.split_bands(feat.slow)
        } else {
            [0.0; 4]
        };
        seq.advance_offline_motion(
            1.0 / 60.0,
            d.motion_drive(),
            d.smoothness(),
            d.level,
            &mid_beat,
            playing,
        );
        seq.update_tunnel_motion(b, d.balanced_activity(), d.smoothness(), playing);
    };

    let mut seq_ambient = PartySequencer::default();
    let mut seq_peak = PartySequencer::default();
    let mut seq_bass = PartySequencer::default();
    for _ in 0..180 {
        step_seq(&mut seq_ambient, &ambient, true);
        step_seq(&mut seq_peak, &peak, true);
        step_seq(&mut seq_bass, &bass_only, true);
    }

    assert!(
        seq_ambient.travel_rate * 3.5 < seq_peak.travel_rate,
        "ambient={} peak={}",
        seq_ambient.travel_rate,
        seq_peak.travel_rate
    );
    assert!(
        seq_peak.travel_rate <= MAX_TRAVEL_RATE + 1e-6,
        "peak exceeded cap: {} > {}",
        seq_peak.travel_rate,
        MAX_TRAVEL_RATE
    );
    assert!(
        seq_bass.band_phase[0] > seq_bass.band_phase[2] * 3.0,
        "bass phase did not isolate cleanly: {:?}",
        seq_bass.band_phase
    );

    // Dropping straight from peak techno to silence must keep all tunnel clocks monotonic.
    let mut prev_travel = seq_peak.travel_sec;
    let mut prev_bands = seq_peak.band_phase;
    for _ in 0..60 {
        step_seq(&mut seq_peak, &BandFeatures::default(), true);
        assert!(seq_peak.travel_sec >= prev_travel);
        for (&curr, &prev) in seq_peak.band_phase.iter().zip(prev_bands.iter()) {
            assert!(curr >= prev);
        }
        prev_travel = seq_peak.travel_sec;
        prev_bands = seq_peak.band_phase;
    }
}
