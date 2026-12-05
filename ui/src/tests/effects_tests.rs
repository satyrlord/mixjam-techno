//! Effects tool window: skin, switches, knobs, saving and missing audio.

use super::*;

fn activate_at_size(
    ctx: &egui::Context,
    app: &mut MixJamApp,
    size: Vec2,
    target: egui::accesskit::NodeId,
) {
    use egui::accesskit::{Action, ActionRequest};
    frame_at_size(
        ctx,
        app,
        vec![egui::Event::AccessKitActionRequest(ActionRequest {
            action: Action::Focus,
            target,
            data: None,
        })],
        egui::Modifiers::NONE,
        size,
    );
    frame_at_size(
        ctx,
        app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
        size,
    );
}

#[test]
fn effects_disabled_actions_explain_themselves_on_hover() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    ctx.style_mut(|style| style.interaction.tooltip_delay = 0.0);
    app.effects.open = true;
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    for label in ["Listen", "Save sound"] {
        assert!(accessible_node(&output, label).1.is_disabled());
        let center = screen(&output).node(label).rect().center();
        frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(center)],
            egui::Modifiers::NONE,
        );
        let mut shown = false;
        for _ in 0..4 {
            shown |= screen(&frame(&ctx, &mut app, vec![], egui::Modifiers::NONE))
                .shows("Select an available sound to process it.");
        }
        assert!(
            shown,
            "Disabled {label} must show why it is unavailable on hover."
        );
    }
}

#[test]
fn effects_compact_skin_fits_the_minimum_window_and_collapses_without_losing_settings() {
    each_theme(|_| {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        ctx.style_mut(|style| style.animation_time = 0.0);
        app.selection.sample = Some(1);
        app.effects.open = true;
        app.effects.state.filter = mixjam_techno::effects::Filter {
            enabled: true,
            cutoff_hz: 4567.0,
            ..Default::default()
        };
        app.effects.state.modulation.enabled = true;
        app.effects.state.echo.enabled = true;
        app.effects.state.robotize.enabled = true;
        app.effects.state.reverb.enabled = true;
        app.effects.state.dirty = 0.375;
        let before = app.effects.state.clone();
        let size = Vec2::new(960.0, 720.0);
        let viewport = Rect::from_min_size(Pos2::ZERO, size);
        let mut output = egui::FullOutput::default();
        for _ in 0..4 {
            output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        }
        let window = screen(&output).node("EFFECT STUDIO").rect();
        assert!(
            viewport.contains_rect(window),
            "The complete module must fit."
        );
        let footer = screen(&output).node("Effect Studio status").rect();
        assert!(window.contains_rect(footer));
        assert_hardware_chassis(&output, "Red");
        assert_eq!(
            accessible_node(&output, "Source sound").1.value(),
            Some("warm pulse 2")
        );
        for name in [
            "Source sound",
            "Cutoff",
            "Resonance",
            "Overdrive",
            "Filter volume",
            "Delay (beats)",
            "Feedback",
            "Echo volume",
            "Color",
            "Robotize volume",
            "Dirty distortion",
            "Noise distortion",
            "Output volume",
            "Listen",
            "Save sound",
            "Reset",
        ] {
            let bounds = screen(&output).node(name).rect();
            assert!(
                window.contains_rect(bounds),
                "{name} must fit the compact skin."
            );
            assert!(
                !bounds.intersects(footer),
                "{name} must not overlap status."
            );
        }
        let shown = |text: &str| {
            if theme::current() == theme::Theme::Studio {
                text.to_ascii_uppercase()
            } else {
                text.to_owned()
            }
        };
        for name in [
            "Cutoff",
            "Resonance",
            "Overdrive",
            "Beats",
            "Feedback",
            "Color",
            "Dirty",
            "Noise",
            "Volume",
            "Wet",
        ] {
            let text = shown(name);
            assert!(
                window.contains_rect(text_rect(&output, &text)),
                "{text} must remain readable."
            );
        }
        for button in ["Listen", "Save sound", "Reset"] {
            assert!(
                window.contains_rect(text_rect(&output, button)),
                "{button} must remain readable."
            );
        }
        for (name, cap) in [
            ("Cutoff", "Cutoff"),
            ("Resonance", "Resonance"),
            ("Overdrive", "Overdrive"),
            ("Filter volume", "Wet"),
            ("Delay (beats)", "Beats"),
            ("Feedback", "Feedback"),
            ("Echo volume", "Wet"),
            ("Color", "Color"),
            ("Robotize volume", "Wet"),
            ("Dirty distortion", "Dirty"),
            ("Noise distortion", "Noise"),
            ("Output volume", "Volume"),
        ] {
            let slot = screen(&output).node(&format!("{name} value")).rect();
            // Only the window's own text, painted from its title on: the
            // arrangement's track numbers can lie beneath the slot.
            assert!(
                screen(&output).shows("EFFECT STUDIO"),
                "The window paints its title."
            );
            let number = numeric_glyph_bounds_in(&output, slot, name);
            let caption = caption_bounds_below(&output, slot, cap, name);
            let gap = caption.top() - number.bottom();
            assert!(
                gap >= 4.0,
                "{name} needs 4 logical pixels between number and caption glyphs; measured {gap:.3}, number={number:?}, caption={caption:?}."
            );
        }
        let delay = text_rect(&output, &shown("Beats"));
        let feedback = text_rect(&output, &shown("Feedback"));
        assert!(
            delay.right() < feedback.left(),
            "Echo captions must stay separate."
        );
        for (section, controls) in [
            ("Robotize", ["Color", "Robotize volume"].as_slice()),
            (
                "Distortion / output",
                ["Dirty distortion", "Noise distortion", "Output volume"].as_slice(),
            ),
        ] {
            let heading = effects_text_mesh_bounds(&output, &shown(section));
            for name in controls {
                let knob = screen(&output).node(name).rect().expand(1.0);
                // Vintage prints tick marks and Aero gel segments 2 points
                // wide; Studio draws a value arc.
                let mut marks = 0;
                for shape in &output.shapes {
                    let bounds = match &shape.shape {
                        egui::Shape::LineSegment { points, stroke }
                            if stroke.width <= 2.1
                                && points[0].distance(points[1]) <= 4.0
                                && points.iter().all(|point| knob.contains(*point)) =>
                        {
                            Rect::from_two_pos(points[0], points[1]).expand(stroke.width / 2.0)
                        }
                        egui::Shape::Path(path)
                            if path.points.len() > 2
                                && path.points.iter().all(|point| knob.contains(*point)) =>
                        {
                            path.visual_bounding_rect()
                        }
                        _ => continue,
                    };
                    marks += 1;
                    assert!(
                        !heading.intersects(bounds),
                        "{section} heading glyphs must not touch {name} scale marks: heading={heading:?}, mark={bounds:?}."
                    );
                }
                assert!(marks > 0, "{name} must have a native scale to check.");
            }
        }
        assert!(!screen(&output).shows("Help"));
        let activate = |app: &mut MixJamApp, output, name| {
            activate_at_size(&ctx, app, size, screen(output).node(name).id());
        };
        activate(&mut app, &output, "Collapse Effect Studio");
        for _ in 0..3 {
            frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        }
        let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        let collapsed = screen(&output).node("EFFECT STUDIO").rect();
        assert_eq!(collapsed.min, window.min, "Collapse must stay in place.");
        assert!((collapsed.height() - 44.0).abs() < 0.1);
        assert_eq!(collapsed.width(), window.width());
        for hidden in ["Source sound", "Cutoff", "Listen", "Effect Studio status"] {
            assert!(
                screen(&output).find_node(hidden).is_none(),
                "{hidden} must hide when collapsed."
            );
        }
        activate(&mut app, &output, "Expand Effect Studio");
        let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        assert_eq!(screen(&output).node("EFFECT STUDIO").rect(), window);
        assert_eq!(
            app.effects.state, before,
            "Collapse must preserve processing settings."
        );
        activate(&mut app, &output, "Effect Studio help");
        assert!(
            app.help.effects,
            "The Help icon must support keyboard activation."
        );
        app.help.effects = false;
        let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        activate(&mut app, &output, "Collapse Effect Studio");
        let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        activate(&mut app, &output, "Close Effect Studio");
        assert!(!app.effects.open, "The collapsed module must still close.");
        assert_eq!(app.effects.state, before);
    });
}

#[test]
fn effects_switches_preserve_settings_and_disable_only_their_own_controls() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.effects.open = true;
    app.effects.state = EffectsState {
        filter: mixjam_techno::effects::Filter {
            enabled: true,
            cutoff_hz: 4567.0,
            ..Default::default()
        },
        modulation: mixjam_techno::effects::Modulation {
            enabled: true,
            rate_hz: 2.5,
            ..Default::default()
        },
        echo: mixjam_techno::effects::Echo {
            enabled: true,
            feedback: 0.7,
            ..Default::default()
        },
        robotize: mixjam_techno::effects::Robotize {
            enabled: true,
            frequency_hz: 333.0,
            ..Default::default()
        },
        reverb: mixjam_techno::effects::Reverb {
            enabled: true,
            decay_s: 3.5,
            ..Default::default()
        },
        dirty: 0.25,
        noise: 0.125,
        volume: 0.75,
        ..EffectsState::default()
    };
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    for name in ["Listen", "Save sound"] {
        assert!(
            accessible_node(&output, name).1.is_disabled(),
            "Processing needs a selected source."
        );
    }
    app.selection.sample = Some(1);
    for (switch, knob) in [
        ("Filter", "Cutoff"),
        ("Modulation", "Modulation rate"),
        ("Echo", "Feedback"),
        ("Robotize", "Color"),
        ("Reverb", "Reverb decay"),
    ] {
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        assert!(!accessible_node(&output, knob).1.is_disabled());
        focus_control(&ctx, &mut app, &output, switch);
        frame(
            &ctx,
            &mut app,
            vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
            egui::Modifiers::NONE,
        );
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        let (target, node) = accessible_node(&output, knob);
        assert!(node.is_disabled());
        assert!(
            accessible_node(&output, &format!("{knob} value"))
                .1
                .is_disabled()
        );
        let before = app.effects.state.clone();
        frame(
            &ctx,
            &mut app,
            vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    action: egui::accesskit::Action::SetValue,
                    target,
                    data: Some(egui::accesskit::ActionData::NumericValue(0.9)),
                },
            )],
            egui::Modifiers::NONE,
        );
        assert_eq!(
            app.effects.state, before,
            "A disabled control must not change effect state."
        );
        for name in [
            "Dirty distortion",
            "Noise distortion",
            "Output volume",
            "Listen",
            "Save sound",
            "Reset",
        ] {
            assert!(
                !accessible_node(&output, name).1.is_disabled(),
                "{name} must remain available."
            );
        }
        focus_control(&ctx, &mut app, &output, switch);
        frame(
            &ctx,
            &mut app,
            vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
            egui::Modifiers::NONE,
        );
    }
    assert!(app.effects.state.filter.enabled);
    assert_eq!(app.effects.state.filter.cutoff_hz, 4567.0);
    assert!(app.effects.state.modulation.enabled);
    assert_eq!(app.effects.state.modulation.rate_hz, 2.5);
    assert!(app.effects.state.echo.enabled);
    assert_eq!(app.effects.state.echo.feedback, 0.7);
    assert!(app.effects.state.robotize.enabled);
    assert_eq!(app.effects.state.robotize.frequency_hz, 333.0);
    assert!(app.effects.state.reverb.enabled);
    assert_eq!(app.effects.state.reverb.decay_s, 3.5);
    assert_eq!(
        (
            app.effects.state.dirty,
            app.effects.state.noise,
            app.effects.state.volume
        ),
        (0.25, 0.125, 0.75)
    );
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    focus_control(&ctx, &mut app, &output, "Reset");
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    assert_eq!(app.effects.state, EffectsState::default());
    assert_eq!(
        app.effects.feedback.message.as_deref(),
        Some("Effects reset. Filter, Modulation, Echo, Robotize, and Reverb are off.")
    );
}

#[test]
fn effects_knob_input_is_stable_bounded_and_accessible() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.effects.open = true;
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let origin = screen(&output).node("Output volume").rect().center();
    for _ in 0..12 {
        frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(origin)],
            egui::Modifiers::NONE,
        );
        assert_eq!(
            app.effects.state.volume, 1.0,
            "Hover must not change a knob."
        );
    }
    frame(
        &ctx,
        &mut app,
        vec![egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: Vec2::new(0.0, 20.0),
            modifiers: egui::Modifiers::NONE,
        }],
        egui::Modifiers::NONE,
    );
    assert!((app.effects.state.volume - 1.01).abs() < 0.0001);
    for _ in 0..20 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        assert!(
            (app.effects.state.volume - 1.01).abs() < 0.0001,
            "One wheel event must apply once."
        );
    }
    pointer(&ctx, &mut app, origin, true, egui::Modifiers::NONE);
    for offset in [15.0, 30.0, 15.0, 0.0] {
        frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(origin + Vec2::new(offset, 0.0))],
            egui::Modifiers::NONE,
        );
        let expected = 1.01 + offset / 75.0;
        assert!(
            (app.effects.state.volume - expected).abs() < 0.0001,
            "Drag must track motion and reversal."
        );
        for _ in 0..3 {
            frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
            assert!(
                (app.effects.state.volume - expected).abs() < 0.0001,
                "A stopped pointer must hold its value."
            );
        }
    }
    pointer(&ctx, &mut app, origin, false, egui::Modifiers::NONE);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let (target, node) = accessible_node(&output, "Output volume");
    assert_eq!(node.min_numeric_value(), Some(0.0));
    assert_eq!(node.max_numeric_value(), Some(2.0));
    focus_control(&ctx, &mut app, &output, "Output volume");
    for (key, modifiers, expected) in [
        (egui::Key::Home, egui::Modifiers::NONE, 0.0),
        (egui::Key::ArrowUp, egui::Modifiers::NONE, 0.01),
        (egui::Key::ArrowUp, egui::Modifiers::SHIFT, 0.011),
        (egui::Key::End, egui::Modifiers::NONE, 2.0),
        (egui::Key::ArrowRight, egui::Modifiers::NONE, 2.0),
    ] {
        frame(&ctx, &mut app, vec![key_event(key, modifiers)], modifiers);
        assert!(
            (app.effects.state.volume - expected).abs() < 0.0001,
            "Keyboard adjustment must respect the range."
        );
    }
    frame(
        &ctx,
        &mut app,
        vec![egui::Event::AccessKitActionRequest(
            egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::SetValue,
                target,
                data: Some(egui::accesskit::ActionData::NumericValue(50.0)),
            },
        )],
        egui::Modifiers::NONE,
    );
    assert_eq!(app.effects.state.volume, 2.0);
    frame(
        &ctx,
        &mut app,
        vec![egui::Event::AccessKitActionRequest(
            egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Decrement,
                target,
                data: None,
            },
        )],
        egui::Modifiers::NONE,
    );
    assert!((app.effects.state.volume - 1.99).abs() < 0.0001);
    click(&ctx, &mut app, origin, egui::Modifiers::NONE);
    click(&ctx, &mut app, origin, egui::Modifiers::NONE);
    assert_eq!(
        app.effects.state.volume, 1.0,
        "Double-click must restore the control default."
    );
}

#[test]
fn rack_double_click_resets_each_bay_to_its_audio_default() {
    for label in [
        "Resonance",
        "Modulation rate",
        "Modulation depth",
        "Modulation feedback",
        "Modulation volume",
        "Feedback",
        "Echo volume",
        "Color",
        "Robotize volume",
        "Reverb decay",
        "Reverb damping",
    ] {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        app.effects.open = true;
        let state = &mut app.effects.state;
        state.filter.enabled = true;
        state.modulation.enabled = true;
        state.echo.enabled = true;
        state.robotize.enabled = true;
        state.reverb.enabled = true;
        let defaults = state.clone();
        for _ in 0..3 {
            frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        }
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        let dial = screen(&output).node(label).rect().center();
        focus_control(&ctx, &mut app, &output, label);
        frame(
            &ctx,
            &mut app,
            vec![key_event(egui::Key::End, egui::Modifiers::NONE)],
            egui::Modifiers::NONE,
        );
        assert_ne!(app.effects.state, defaults, "{label} must first move.");
        click(&ctx, &mut app, dial, egui::Modifiers::NONE);
        click(&ctx, &mut app, dial, egui::Modifiers::NONE);
        assert_eq!(
            app.effects.state, defaults,
            "{label} must return to its default."
        );
    }
}

#[test]
fn scrolling_rack_ends_at_the_last_bay() {
    let ctx = egui::Context::default();
    configure_style(&ctx);
    let mut state = EffectsState::default();
    for width in [560.0, 1000.0] {
        let mut measured = (0.0, 0.0);
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 270.0))),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let area = egui::ScrollArea::vertical().show(ui, |ui| {
                    let height = effects_rack::rack_height(ui.available_width(), true);
                    effects_rack::draw_rack_scrolling(ui, &mut state, true);
                    height
                });
                measured = (area.content_size.y, area.inner);
            });
        });
        assert!(
            (measured.0 - measured.1).abs() < 1.0,
            "Scroll height {} must match the bottom of the rack at {}.",
            measured.0,
            measured.1
        );
    }
}

#[test]
fn echo_delay_unit_fits_in_both_rack_layouts() {
    each_theme(|theme| {
        for width in [520.0, 820.0] {
            let ctx = egui::Context::default();
            configure_style(&ctx);
            let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 600.0));
            let input = egui::RawInput {
                screen_rect: Some(bounds),
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    theme::with_hardware(|| {
                        effects_rack::draw_rack(ui, bounds, &mut EffectsState::default(), true);
                    });
                });
            });
            let shown = |name: &str| match theme {
                theme::Theme::Studio => name.to_ascii_uppercase(),
                _ => name.to_owned(),
            };
            let delay = screen(&output).text(&shown("Beats"));
            let feedback = screen(&output).text(&shown("Feedback"));
            assert!(delay.clip().contains_rect(delay.rect()));
            assert!(
                delay.rect().right() < feedback.rect().left(),
                "{theme:?} {width}"
            );
        }
    });
}

#[test]
fn rack_retains_thousandth_steps_and_exact_value_readouts() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.effects.open = true;
    app.effects.state.filter.enabled = true;
    app.effects.state.dirty = 0.375;
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    for name in [
        "Resonance",
        "Overdrive",
        "Filter volume",
        "Dirty distortion",
        "Noise distortion",
    ] {
        let step = accessible_node(&output, name)
            .1
            .numeric_value_step()
            .unwrap();
        assert!((step - 0.001).abs() < 1e-9, "{name} uses thousandths.");
    }
    assert!(screen(&output).shows("0.375"));
}

#[test]
fn effects_logarithmic_knobs_step_along_the_dial() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.effects.open = true;
    app.effects.state.filter.enabled = true;
    app.effects.state.robotize = mixjam_techno::effects::Robotize {
        enabled: true,
        frequency_hz: 1.0,
        ..Default::default()
    };
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let (target, _) = accessible_node(&output, "Cutoff");
    focus_control(&ctx, &mut app, &output, "Cutoff");
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::ArrowUp, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    assert_eq!(
        app.effects.state.filter.cutoff_hz, 2143.0,
        "A key must turn Cutoff 1% of its dial."
    );
    frame(
        &ctx,
        &mut app,
        vec![egui::Event::AccessKitActionRequest(
            egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Decrement,
                target,
                data: None,
            },
        )],
        egui::Modifiers::NONE,
    );
    assert_eq!(app.effects.state.filter.cutoff_hz, 2000.0);
    for key in [egui::Key::End, egui::Key::ArrowUp] {
        frame(
            &ctx,
            &mut app,
            vec![key_event(key, egui::Modifiers::NONE)],
            egui::Modifiers::NONE,
        );
    }
    assert_eq!(app.effects.state.filter.cutoff_hz, 20000.0);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    focus_control(&ctx, &mut app, &output, "Color");
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::ArrowUp, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    assert_eq!(
        app.effects.state.robotize.frequency_hz, 2.0,
        "Rounding must not hold the low end in place."
    );
}

#[test]
fn effects_missing_audio_keeps_processing_disabled_and_details_reachable() {
    let (ctx, mut app) = missing_fixture();
    ctx.enable_accesskit();
    app.select_clip(1, false);
    app.effects.open = true;
    let size = Vec2::new(960.0, 720.0);
    for _ in 0..3 {
        frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
    }
    let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
    for name in ["Listen", "Save sound"] {
        assert!(accessible_node(&output, name).1.is_disabled());
    }
    // The status bar has its own Import details; Effect Studio's sits in
    // the window's status line.
    let status = screen(&output).node("Effect Studio status").rect();
    let footer = screen(&output).within(status);
    let details = footer.node("Import details");
    assert!(status.contains_rect(details.rect()));
    let label = footer.text("Import details");
    assert!(!label.shape().galley.elided);
    assert!(details.rect().shrink(6.0).contains_rect(label.rect()));
    assert!(label.clip().contains_rect(label.rect()));
    assert!(
        footer.shows("This sound is missing and plays silence. Open Import details to resolve it.")
    );
    activate_at_size(&ctx, &mut app, size, details.id());
    assert!(app.sample_import.details_open);
}

#[test]
fn effects_save_feedback_preserves_source_tempo_and_selects_the_saved_effect() {
    let (ctx, mut app) = fixture();
    let dir = mixjam_techno::test_folder::TestFolder::new("mixjam-ui-effects-save");
    let mut sample = app.session.library().samples[0].clone();
    sample.source_bpm = 160.0;
    app.session = Session::headless(
        Arc::new(Library::fixture(vec![sample])),
        app.session.project().clone(),
    )
    .unwrap()
    .with_settings_root(dir.join("settings"));
    app.selection.sample = Some(1);
    app.effects.open = true;
    app.effects.state.dirty = 0.25;
    let before = app.effects.state.clone();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let source_bpm = app.source_bpm();
    let request = || FileRequest::SaveSound {
        pcm: Pcm {
            sample_rate: 1000,
            channels: 1,
            samples: vec![0.25; 1000],
        },
        name: "effect result".into(),
        group: "Effect",
        source_bpm,
        stretch: None,
    };
    app.finish_path(request(), None);
    assert_eq!(
        app.effects.feedback.message.as_deref(),
        Some("Save cancelled.")
    );
    assert!(!app.effects.feedback.error);
    assert_eq!(app.selection.sample, Some(1));
    let path = dir.join("result.wav");
    app.finish_path(request(), Some(path.clone()));
    let saved = app
        .selection
        .sample
        .expect("Saving must select the new Effect sound.");
    assert_ne!(saved, 1);
    assert_eq!(app.sounds.group.as_deref(), Some("Effect"));
    assert_eq!(app.source_bpm(), 160.0);
    assert_eq!(app.effects.state, before);
    assert_eq!(app.effects.feedback.source, Some(saved));
    assert_eq!(
        app.effects.feedback.message.as_deref(),
        Some("Saved result.wav to Effect.")
    );
    assert!(!app.effects.feedback.error);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    text_rect(&output, "Saved result.wav to Effect.");
    assert_eq!(mixjam_techno::audio::read_wav(&path).unwrap().frames(), 1000);
    app.finish_path(request(), Some(dir.join("absent-parent/result.wav")));
    assert!(app.effects.feedback.error);
    assert!(
        app.effects
            .feedback
            .message
            .as_deref()
            .unwrap()
            .starts_with("Cannot save the sound:")
    );
    assert_eq!(app.selection.sample, Some(saved));
    assert_eq!(
        app.session.library().samples.len(),
        2,
        "A failed save must not add another source."
    );
    assert_eq!(app.effects.state, before);
    app.selection.sample = Some(1);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(app.effects.feedback.source, Some(1));
    assert!(
        app.effects.feedback.message.is_none(),
        "Changing source must clear the previous save receipt."
    );
}

#[test]
fn a_secondary_drag_turns_no_knob() {
    for add_primary in [false, true] {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        app.effects.open = true;
        for _ in 0..3 {
            frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        }
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        let origin = screen(&output).node("Output volume").rect().center();
        let aside = origin + Vec2::new(30.0, 0.0);
        if add_primary {
            button_at(&ctx, &mut app, origin, egui::PointerButton::Secondary, true);
            frame(
                &ctx,
                &mut app,
                vec![egui::Event::PointerMoved(aside)],
                egui::Modifiers::NONE,
            );
            pointer(&ctx, &mut app, aside, true, egui::Modifiers::NONE);
            pointer(&ctx, &mut app, aside, false, egui::Modifiers::NONE);
            button_at(&ctx, &mut app, aside, egui::PointerButton::Secondary, false);
        } else {
            secondary_drag(&ctx, &mut app, origin, aside);
        }
        assert_eq!(
            app.effects.state.volume, 1.0,
            "Only the primary button turns a knob (add_primary={add_primary})."
        );
        drag(&ctx, &mut app, origin, aside, egui::Modifiers::NONE);
        assert!(
            app.effects.state.volume > 1.0,
            "The primary button must still turn the knob."
        );
    }
}

#[test]
fn effects_presets_tail_mode_and_scopes_update_state() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.selection.sample = Some(1);
    app.effects.open = true;
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(
        accessible_node(&output, "Effect preset").1.value(),
        Some("Clean / Init")
    );
    assert!(screen(&output).shows("Filter Curve"));
    assert_eq!(
        accessible_node(&output, "Drive Curve").1.value(),
        Some("Non-linear transfer curve (OFF)")
    );
    focus_control(&ctx, &mut app, &output, "Effect preset");
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let acid = screen(&output)
        .nodes()
        .find(|n| n.node().label() == Some("Acid Squelch"))
        .and_then(|n| n.bounds())
        .expect("Acid Squelch menu item");
    click(&ctx, &mut app, acid.center(), egui::Modifiers::NONE);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(
        app.effects.state.filter.mode,
        mixjam_techno::effects::FilterMode::Lp24
    );
    assert_eq!(
        app.effects.state.dist_shape,
        mixjam_techno::effects::DistortionShape::Acid
    );
    assert_eq!(
        accessible_node(&output, "Drive Curve").1.value(),
        Some("Non-linear transfer curve (Active)")
    );
    assert_eq!(
        accessible_node(&output, "Effect preset").1.value(),
        Some("Acid Squelch")
    );
    let ring = screen(&output).node("Tail mode Ring").rect().center();
    click(&ctx, &mut app, ring, egui::Modifiers::NONE);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(
        app.effects.state.tail_mode,
        mixjam_techno::effects::TailMode::RingOut
    );
    assert_eq!(
        accessible_node(&output, "Effect preset").1.value(),
        Some("Custom")
    );
}

fn numeric_glyph_bounds_in(output: &egui::FullOutput, slot: Rect, name: &str) -> Rect {
    screen(output)
        .texts()
        .skip_while(|text| text.label() != "EFFECT STUDIO")
        .filter(|text| text.label().trim_end_matches(" Hz").parse::<f64>().is_ok())
        .filter_map(|text| {
            let shape = text.shape();
            let bounds = shape.galley.mesh_bounds.translate(shape.pos.to_vec2());
            slot.contains(bounds.center()).then_some(bounds)
        })
        .reduce(|bounds, next| bounds.union(next))
        .unwrap_or_else(|| panic!("Missing numeric glyphs for {name}."))
}

fn caption_bounds_below(output: &egui::FullOutput, slot: Rect, cap: &str, name: &str) -> Rect {
    screen(output)
        .texts()
        .skip_while(|text| text.label() != "EFFECT STUDIO")
        .filter(|text| text.label().eq_ignore_ascii_case(cap))
        .filter_map(|text| {
            let shape = text.shape();
            let bounds = shape.galley.mesh_bounds.translate(shape.pos.to_vec2());
            let near_x =
                bounds.center().x >= slot.left() - 20.0 && bounds.center().x <= slot.right() + 20.0;
            let below = bounds.top() >= slot.bottom() && bounds.top() <= slot.bottom() + 24.0;
            (near_x && below).then_some(bounds)
        })
        .reduce(|bounds, next| bounds.union(next))
        .unwrap_or_else(|| panic!("Missing caption glyphs {cap} under {name}."))
}

fn text_uses_value_font(output: &egui::FullOutput, label: &str) -> bool {
    screen(output).texts().any(|text| {
        text.label() == label
            && text
                .shape()
                .galley
                .job
                .sections
                .iter()
                .any(|s| s.format.font_id.family == theme::value_family())
    })
}

fn studio_hardware_counts(output: &egui::FullOutput, within: Rect) -> (usize, usize) {
    let displays = output
        .shapes
        .iter()
        .filter(|s| {
            matches!(
                &s.shape,
                egui::Shape::Rect(rect)
                    if rect.fill == theme::HARDWARE_DISPLAY && within.contains_rect(rect.rect)
            )
        })
        .count();
    let grains = output
        .shapes
        .iter()
        .filter(|s| {
            matches!(
                &s.shape,
                egui::Shape::Rect(rect) if rect.fill_texture_id() != egui::TextureId::default()
            )
        })
        .count();
    (displays, grains)
}

fn assert_rects_fit_without_overlap(container: Rect, items: &[(&str, Rect)], context: &str) {
    let outer = container.expand(0.5);
    for (name, rect) in items {
        assert!(outer.contains_rect(*rect), "{context} {name}: {rect:?}");
    }
    for i in 0..items.len() {
        for j in (i + 1)..items.len() {
            assert!(
                !items[i].1.shrink(0.5).intersects(items[j].1.shrink(0.5)),
                "{context}: {} ({:?}) overlaps {} ({:?})",
                items[i].0,
                items[i].1,
                items[j].0,
                items[j].1,
            );
        }
    }
}

#[test]
fn effect_studio_opts_in_to_hardware() {
    each_theme(|theme| {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        app.set_layout(|layout| layout.boards = false);
        app.selection.sample = Some(1);
        app.effects.open = true;
        for _ in 0..3 {
            frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        }
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        assert_hardware_chassis(&output, "Red");
        assert!(text_uses_value_font(&output, "warm pulse 2"), "{theme:?}");
        assert!(text_uses_value_font(&output, "2000 Hz"), "{theme:?}");
        if theme == theme::Theme::Studio {
            let window = screen(&output).node("EFFECT STUDIO").rect();
            let before = studio_hardware_counts(&output, window);
            assert_eq!(before.0, 8, "1 source + 1 scope display + 6 bay strips");
            focus_control(&ctx, &mut app, &output, "Effect preset");
            frame(
                &ctx,
                &mut app,
                vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
                egui::Modifiers::NONE,
            );
            let popup = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
            assert!(
                screen(&popup).find_node("Acid Squelch").is_some(),
                "Effect preset list must open"
            );
            let after = studio_hardware_counts(&popup, ctx.content_rect());
            assert_eq!(after.1, before.1, "Effect list menu stays flat");
        }
    });
}

#[test]
fn effect_studio_controls_do_not_overlap() {
    let names = [
        "Source sound",
        "Effect preset",
        "Tail mode Trim",
        "Tail mode Wrap",
        "Tail mode Ring",
        "Filter",
        "Filter mode LP12",
        "Filter mode LP24",
        "Filter mode BP12",
        "Filter mode HP12",
        "Modulation",
        "Modulation mode Chorus",
        "Modulation mode Phaser",
        "Echo",
        "Echo ping-pong",
        "Robotize",
        "Robotize mode Ring",
        "Robotize mode Shift",
        "Reverb",
        "Reverb space Room",
        "Reverb space Hall",
        "Reverb space Plate",
        "Distortion shape Warm",
        "Distortion shape Acid",
        "Distortion shape Fuzz",
        "Distortion shape Crush",
        "Cutoff",
        "Cutoff value",
        "Resonance",
        "Resonance value",
        "Overdrive",
        "Overdrive value",
        "Filter volume",
        "Filter volume value",
        "Modulation rate",
        "Modulation rate value",
        "Modulation depth",
        "Modulation depth value",
        "Modulation feedback",
        "Modulation feedback value",
        "Modulation volume",
        "Modulation volume value",
        "Delay (beats)",
        "Delay (beats) value",
        "Feedback",
        "Feedback value",
        "Echo tone",
        "Echo tone value",
        "Echo volume",
        "Echo volume value",
        "Color",
        "Color value",
        "Robotize volume",
        "Robotize volume value",
        "Reverb decay",
        "Reverb decay value",
        "Reverb damping",
        "Reverb damping value",
        "Reverb volume",
        "Reverb volume value",
        "Dirty distortion",
        "Dirty distortion value",
        "Noise distortion",
        "Noise distortion value",
        "Output volume",
        "Output volume value",
        "Listen",
        "Save sound",
        "Reset",
        "Effect Studio status",
    ];
    each_theme(|theme| {
        for size in [
            Vec2::new(960.0, 720.0),
            Vec2::new(1024.0, 768.0),
            Vec2::new(1440.0, 1000.0),
        ] {
            let (ctx, mut app) = fixture();
            ctx.enable_accesskit();
            app.selection.sample = Some(1);
            app.effects.open = true;
            app.effects.state.filter.enabled = true;
            app.effects.state.modulation.enabled = true;
            app.effects.state.echo.enabled = true;
            app.effects.state.robotize.enabled = true;
            app.effects.state.reverb.enabled = true;
            for _ in 0..3 {
                frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            }
            let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            let window = screen(&output).node("EFFECT STUDIO").rect();
            let rects: Vec<_> = names
                .into_iter()
                .map(|name| (name, screen(&output).node(name).rect()))
                .collect();
            assert_rects_fit_without_overlap(window, &rects, &format!("{theme:?} {size:?}"));
        }
    });
}

#[test]
fn recorded_take_opts_in_to_hardware() {
    each_theme(|theme| {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        app.session.start_recording_fixture();
        app.session.stop();
        assert!(app.session.has_recorded_take());
        for _ in 0..3 {
            frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        }
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        assert_hardware_chassis(&output, "Utility");
        if theme == theme::Theme::Studio {
            let save = screen(&output).node("Save take").rect().expand(2.0);
            let discard = screen(&output).node("Discard take").rect().expand(2.0);
            assert!(output.shapes.iter().any(|s| matches!(
                &s.shape,
                egui::Shape::Rect(r) if save.contains_rect(r.rect)
                    && r.fill.g() > r.fill.r().saturating_add(15)
                    && r.fill.g() > r.fill.b().saturating_add(40)
            )));
            assert!(output.shapes.iter().any(|s| matches!(
                &s.shape,
                egui::Shape::Rect(r) if discard.contains_rect(r.rect)
                    && r.fill.r() > r.fill.g().saturating_add(30)
                    && r.fill.r() > r.fill.b().saturating_add(30)
            )));
        }
    });
}

#[test]
fn recorded_take_controls_do_not_overlap() {
    each_theme(|theme| {
        for size in [
            Vec2::new(960.0, 720.0),
            Vec2::new(1024.0, 768.0),
            Vec2::new(1440.0, 1000.0),
        ] {
            let (ctx, mut app) = fixture();
            ctx.enable_accesskit();
            app.session.start_recording_fixture();
            app.session.stop();
            for _ in 0..3 {
                frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            }
            let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            let window = screen(&output).node("RECORDED TAKE").rect();
            let note = text_rect(&output, "Unsaved take: stored in memory.");
            let items = [
                ("Note", note),
                ("Save take", screen(&output).node("Save take").rect()),
                ("Listen", screen(&output).node("Listen").rect()),
                ("Discard take", screen(&output).node("Discard take").rect()),
            ];
            assert_rects_fit_without_overlap(window, &items, &format!("idle {theme:?} {size:?}"));

            let pos = items[3].1.center();
            for pressed in [true, false] {
                frame_at_size(
                    &ctx,
                    &mut app,
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    egui::Modifiers::NONE,
                    size,
                );
            }
            assert!(app.recording.discard_armed);
            assert!(app.session.has_recorded_take());
            for _ in 0..3 {
                frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            }
            let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            let window = screen(&output).node("RECORDED TAKE").rect();
            let armed = [
                (
                    "Note",
                    text_rect(&output, "Unsaved take: stored in memory."),
                ),
                (
                    "Warning",
                    text_rect(
                        &output,
                        "Discarding erases this recording. It cannot be undone.",
                    ),
                ),
                ("Keep take", screen(&output).node("Keep take").rect()),
                (
                    "Confirm discard",
                    screen(&output).node("Confirm discard").rect(),
                ),
            ];
            assert_rects_fit_without_overlap(window, &armed, &format!("armed {theme:?} {size:?}"));
        }
    });
}
