use super::*;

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
