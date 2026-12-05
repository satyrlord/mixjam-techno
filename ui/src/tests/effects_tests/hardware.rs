use super::*;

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
