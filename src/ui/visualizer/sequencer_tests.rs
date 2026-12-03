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
                bars: cadence,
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
    for step in 0..42 {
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
        let share = on_screen.half[1] * 2.0;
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
        let span = push_bars(LANDSCAPE_CYCLE[0], cadence);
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
        bars: 16,
    };
    let beat = BeatClock::default();

    seq.update_beat(&mut preset, auto, &mut false, &beat, false);
    assert_eq!(seq.current, 14);
    assert_eq!(seq.outgoing, Some(0));
    assert_eq!(seq.blend, 0.0);

    seq.update_beat(&mut preset, auto, &mut false, &beat, false);
    assert!((seq.blend - 0.25).abs() < 1e-4);

    seq.update_beat(&mut preset, auto, &mut false, &beat, false);
    seq.update_beat(&mut preset, auto, &mut false, &beat, false);
    assert!((seq.blend - 0.75).abs() < 1e-4);

    seq.update_beat(&mut preset, auto, &mut false, &beat, false);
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
        bars: 16,
    };
    let beat = BeatClock::default();

    seq.update_beat(&mut preset, auto, &mut false, &beat, false);
    let time = seq.advance_time(now + std::time::Duration::from_secs(8), 0.0);
    assert_eq!(seq.last_dt, 0.1, "shader time remains frame-clamped");
    assert!(
        (time - 0.02).abs() < 1e-6,
        "shader integrator uses clamped dt"
    );

    seq.update_beat(&mut preset, auto, &mut false, &beat, false);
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
        bars: 16,
    };
    seq.update_beat(&mut preset, auto, &mut false, &BeatClock::default(), false);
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
        bars: 16,
    };
    let beat = BeatClock::default();
    let mut preset = 1;

    seq.update_beat(&mut preset, auto, &mut false, &beat, false);
    assert_eq!(seq.outgoing, Some(0));
    assert_eq!(seq.blend, 0.0);
    assert_eq!(seq.outgoing_snapshot_id, None);

    preset = 2;
    seq.update_beat(&mut preset, auto, &mut false, &beat, false);
    assert_eq!(seq.current, 2);
    assert_eq!(seq.outgoing, Some(1));
    assert_eq!(seq.outgoing_snapshot_id, Some(1));
    assert_eq!(seq.blend, 0.0);
    seq.update_beat(&mut preset, auto, &mut false, &beat, false);
    assert!((seq.blend - 0.30).abs() < 1e-4);

    // While the song plays, an interrupting switch does not wait for a beat.
    preset = 3;
    seq.update_beat(&mut preset, auto, &mut false, &beat, true);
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
