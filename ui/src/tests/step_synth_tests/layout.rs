//! The compact board in a short lower panel: every control stays on the
//! board and reachable, and panes, scrolling, and folding keep the draft.

use super::*;

/// Wheel the settings column until `label` is on the board, then check that
/// its `text` has clear space inside the button.
fn scroll_to_button(ctx: &egui::Context, app: &mut MixJamApp, size: Vec2, label: &str, text: &str) {
    let mut output = settle_at(ctx, app, 1, size);
    for _ in 0..12 {
        let board = step_synth_board_rect(&output)
            .with_max_y(step_synth_control_rect(&output, "Save sound").top() - 6.0);
        let control = step_synth_control_rect(&output, label);
        if board.contains_rect(control) {
            break;
        }
        let down = control.bottom() > board.bottom();
        frame_at_size(
            ctx,
            app,
            vec![
                egui::Event::PointerMoved(Pos2::new(control.center().x, board.center().y)),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0.0, if down { -80.0 } else { 80.0 }),
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            egui::Modifiers::NONE,
            size,
        );
        output = settle_at(ctx, app, 1, size);
    }
    let glyphs = step_synth_text_mesh_bounds(&output, text);
    let button = step_synth_control_rect(&output, label);
    assert!(
        screen(&output).within(button).text(text).whole(),
        "{label} must scroll into view."
    );
    assert!(
        button.shrink(2.0).contains_rect(glyphs),
        "{label} must have clear space inside its button."
    );
}

pub(super) fn save_footer(output: &egui::FullOutput) -> Rect {
    let panel = screen(output);
    let [pattern, sound] = ["Save pattern", "Save sound"].map(|name| {
        assert_eq!(panel.named_count(name), 1);
        let key = panel.node(name).rect();
        assert!(step_synth_board_rect(output).contains_rect(key));
        assert!(
            panel.within(key).text(name).whole(),
            "{name} must be visible."
        );
        key
    });
    assert!(pattern.right() < sound.left());
    pattern.union(sound)
}

#[test]
fn both_save_actions_stay_visible_across_source_and_pane_changes() {
    use mixjam_techno::application::pattern::SourceMode;
    each_theme(|_| {
        for size in [
            Vec2::new(960.0, 720.0),
            Vec2::new(1024.0, 768.0),
            Vec2::new(1440.0, 1000.0),
        ] {
            let (ctx, mut app) = board_fixture();
            no_animation(&ctx);
            app.selection.sample = Some(1);
            let mut footer = None;
            for mode in [SourceMode::Sample, SourceMode::Synth, SourceMode::Drums] {
                app.step_synth.state.set_source_mode(mode);
                for effects in [false, true] {
                    app.step_synth.effects_expanded = effects;
                    let output = settle_at(&ctx, &mut app, 3, size);
                    let rect = save_footer(&output);
                    assert_eq!(rect, *footer.get_or_insert(rect));
                }
            }
        }
    });
}

/// Press the rail's Step synth button, which folds or opens the board.
fn press_rail(ctx: &egui::Context, app: &mut MixJamApp, output: &egui::FullOutput, size: Vec2) {
    frame_at_size(
        ctx,
        app,
        vec![access_request(
            step_synth_rail_button(output),
            egui::accesskit::Action::Click,
        )],
        egui::Modifiers::NONE,
        size,
    );
}

#[test]
fn step_synth_loop_source_label_fits_its_clip_at_supported_sizes() {
    each_theme(|theme| {
        for size in [
            Vec2::new(1440.0, 1000.0),
            Vec2::new(1024.0, 768.0),
            Vec2::new(960.0, 720.0),
        ] {
            let (ctx, mut app) = board_fixture();
            no_animation(&ctx);
            app.selection.sample = Some(1);
            let output = settle_at(&ctx, &mut app, 4, size);
            let label = screen(&output)
                .find("Loop source")
                .map(|text| {
                    let shape = text.shape();
                    (
                        shape.galley.mesh_bounds.translate(shape.pos.to_vec2()),
                        text.clip(),
                    )
                })
                .expect("The board must paint its Loop source label.");
            assert!(
                label.1.contains_rect(label.0),
                "Loop source text {:?} must fit clip {:?}: {theme:?}, {size:?}.",
                label.0,
                label.1
            );
            let toggle = step_synth_control_rect(&output, "Loop source");
            let start = step_synth_control_rect(&output, "Start value");
            assert!(
                !toggle.intersects(start),
                "Loop source must not overlap the Start value control: {theme:?}, {size:?}."
            );
        }
    });
}

#[test]
fn step_synth_compact_layout_preserves_the_draft_and_keeps_both_panes_reachable() {
    each_theme(|_| {
        let size = Vec2::new(960.0, 720.0);
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        no_animation(&ctx);
        settle_at(&ctx, &mut app, 2, size);
        app.selection.sample = Some(1);
        app.boards.module = BottomModule::StepSynth;
        app.step_synth.state.steps[63] = Step::note(-48);
        app.step_synth.state.effects.echo.enabled = true;
        let before = app.step_synth.state.clone();
        let viewport = Rect::from_min_size(Pos2::ZERO, size);
        let output = settle_at(&ctx, &mut app, 4, size);
        let window = step_synth_board_rect(&output);
        assert_hardware_chassis(&output, "Olive");
        assert!(viewport.contains_rect(window));
        // The pane switch sits in the top row, above the board.
        let notes = step_synth_control_rect(&output, "Notes pane");
        assert!(
            viewport.contains_rect(notes) && notes.bottom() <= window.top(),
            "Notes pane {notes:?} must sit in the top row above {window:?}"
        );
        assert!(
            !has_control(&output, "Step synth status"),
            "The board has no status line of its own; the status bar has it."
        );
        assert_eq!(
            accessible_node(&output, "Step synth source sound")
                .1
                .value(),
            Some("warm pulse 2")
        );
        for label in [
            "Source file…",
            "Palette sound",
            "View bar 1",
            "View bar 4",
            "Length",
            "Gate",
            "Loop source",
            "Step synth BPM",
            "Clear bar",
            "Listen",
            "Save sound",
            "Save pattern",
            "Load pattern",
        ] {
            let bounds = step_synth_control_rect(&output, label);
            assert!(
                bounds.left() >= window.left() && bounds.top() >= window.top(),
                "{label} must start on the board."
            );
            assert!(
                !bounds.intersects(notes),
                "{label} must not overlap the board's top row."
            );
        }
        // A short lower panel scrolls the settings column: the wheel over
        // the control's column brings it in.
        for (label, text) in [
            ("Source file…", "Source file…"),
            ("Palette sound", "Palette sound"),
            ("Clear bar", "Clear bar"),
            ("Load pattern", "Load"),
        ] {
            scroll_to_button(&ctx, &mut app, size, label, text);
        }
        // A narrow grid shows Listen as its icon alone, before the bars.
        let listen = step_synth_control_rect(&output, "Listen");
        assert!(
            listen.width() <= 40.0
                && listen.right() < step_synth_control_rect(&output, "View bar 1").left(),
            "Listen {listen:?} must fold to its icon and lead the bar strip."
        );
        let caption = step_synth_text_mesh_bounds(&output, "Length");
        assert!(
            step_synth_control_rect(&output, "Length").left() - caption.right() >= 4.0,
            "The Length caption needs clear space before its well."
        );
        let caption = step_synth_text_mesh_bounds(&output, "Gate");
        assert!(
            caption.left() >= step_synth_control_rect(&output, "Gate").right()
                && caption.bottom() <= step_synth_control_rect(&output, "Gate value").top(),
            "A dial's name sits beside its knob, over its value."
        );
        // The scale group sits between the bars and the bar actions, in gaps.
        let scale = step_synth_control_rect(&output, "Scale");
        let randomise = step_synth_control_rect(&output, "New line");
        let tools = step_synth_control_rect(&output, "Pattern tools");
        let bar = step_synth_control_rect(&output, "View bar 4");
        let copy = step_synth_control_rect(&output, "Copy to 2");
        assert!(
            scale.left() - bar.right() >= 12.0 && copy.left() - tools.right() >= 12.0,
            "The scale group {scale:?}..{tools:?} needs a gap on both sides: {bar:?}, {copy:?}."
        );
        assert!(tools.left() - randomise.right() >= 4.0);
        assert!(
            tools
                .shrink(2.0)
                .contains_rect(step_synth_text_mesh_bounds(&output, "Tools"))
        );
        assert!(
            randomise.width() <= 32.0,
            "A narrow strip shows New line as its icon."
        );
        let bottom_note = "Step 16, -12 semitones";
        frame_at_size(
            &ctx,
            &mut app,
            vec![access_request(
                step_synth_accessible_node(&output, bottom_note).0,
                egui::accesskit::Action::Focus,
            )],
            egui::Modifiers::NONE,
            size,
        );
        let output = settle_at(&ctx, &mut app, 5, size);
        let cell = step_synth_control_rect(&output, bottom_note);
        assert!(
            step_synth_board_rect(&output).contains_rect(cell),
            "Keyboard focus must scroll the lowest pitch into view."
        );
        assert!(!cell.intersects(step_synth_control_rect(&output, "Load pattern")));
        let output = activate_control(&ctx, &mut app, &output, "Effects pane");
        assert!(app.step_synth.effects_expanded);
        assert_eq!(
            accessible_node(&output, "Effects pane").1.toggled(),
            Some(egui::accesskit::Toggled::True)
        );
        assert_eq!(
            accessible_node(&output, "Notes pane").1.toggled(),
            Some(egui::accesskit::Toggled::False)
        );
        // Listen keeps its place over the effects.
        step_synth_control_rect(&output, "Listen");
        text_rect(
            &output,
            if theme::current() == theme::Theme::Studio {
                "ECHO"
            } else {
                "Echo"
            },
        );
        let echo = step_synth_control_rect(&output, "Echo");
        if theme::current() == theme::Theme::Studio {
            assert!(
                output.shapes.iter().any(|shape| match &shape.shape {
                    egui::Shape::Rect(filled) => {
                        let [r, g, b, _] = filled.fill.to_array();
                        echo.expand(2.0).contains_rect(filled.rect)
                            && g > r.saturating_add(15)
                            && g > b.saturating_add(40)
                    }
                    _ => false,
                }),
                "Enabled pattern effects must light lime in Studio hardware mode."
            );
        } else {
            assert!(
                output.shapes.iter().any(|shape| matches!(
                    &shape.shape,
                    egui::Shape::Rect(track) if echo.contains_rect(track.rect)
                        && track.fill == controls::Palette::Olive.accent()
                )),
                "Enabled pattern effects must retain the board's olive accent."
            );
        }
        let row_y = step_synth_control_rect(&output, "Cutoff").center().y;
        for name in ["Cutoff", "Resonance", "Overdrive", "Filter volume"] {
            let dial = step_synth_control_rect(&output, name);
            let value = step_synth_control_rect(&output, &format!("{name} value"));
            assert!(
                (dial.center().y - row_y).abs() < 0.1,
                "Shared effect dials must align in a row: {name} {dial:?}, row {row_y}."
            );
            assert!(
                value.top() > dial.bottom(),
                "Numeric value must sit below its dial."
            );
            assert!(
                (value.center().x - dial.center().x).abs() < 2.0,
                "Numeric value must align below {name}."
            );
        }
        // The rail folds the lower panel; the board's controls hide and
        // come back with the chosen pane and the draft.
        press_rail(&ctx, &mut app, &output, size);
        let output = settle_at(&ctx, &mut app, 1, size);
        assert!(
            !app.session.layout().boards,
            "A second rail press folds the board."
        );
        // Folded, the lower panel goes with its top row.
        for hidden in ["Step synth source sound", "Notes pane", "Load pattern"] {
            assert!(
                !has_control(&output, hidden),
                "{hidden} must hide when folded."
            );
        }
        press_rail(&ctx, &mut app, &output, size);
        let output = settle_at(&ctx, &mut app, 3, size);
        assert!(app.board_shown(BottomModule::StepSynth));
        assert!(
            app.step_synth.effects_expanded,
            "Folding must preserve the chosen pane."
        );
        assert_eq!(
            app.step_synth.state, before,
            "Pane changes, scrolling, and folding must preserve the draft."
        );
        let output = activate_control(&ctx, &mut app, &output, "Notes pane");
        assert!(!app.step_synth.effects_expanded);
        accessible_node(&output, "Step 16, -12 semitones");
        activate_control(&ctx, &mut app, &output, "Step synth help");
        assert!(app.help.step_synth);
        assert_eq!(app.step_synth.state, before);
    });
}

#[test]
fn focusing_a_rack_control_scrolls_it_into_the_short_step_synth_pane() {
    let (ctx, mut app) = board_fixture();
    no_animation(&ctx);
    app.step_synth.effects_expanded = true;
    app.step_synth.state.effects.filter.enabled = true;
    let size = Vec2::new(960.0, 720.0);
    let mut output = settle_at(&ctx, &mut app, 4, size);
    for label in [
        "Output volume",
        "Filter",
        "Distortion shape Fuzz",
        "Cutoff value",
    ] {
        let node = step_synth_accessible_node(&output, label).0;
        frame_at_size(
            &ctx,
            &mut app,
            vec![access_request(node, egui::accesskit::Action::Focus)],
            egui::Modifiers::NONE,
            size,
        );
        output = settle_at(&ctx, &mut app, 4, size);
        let control = step_synth_control_rect(&output, label);
        let board = step_synth_board_rect(&output);
        assert!(
            board.contains_rect(control),
            "Focused {label} {control:?} must scroll inside {board:?}."
        );
    }
}

#[test]
fn voice_envelope_controls_scroll_into_view_and_stay_valid() {
    let (ctx, mut app) = board_fixture();
    no_animation(&ctx);
    let size = Vec2::new(960.0, 720.0);
    let mut output = settle_at(&ctx, &mut app, 4, size);
    for label in ["Amp decay", "Filter env", "Env decay"] {
        let node = step_synth_accessible_node(&output, label).0;
        frame_at_size(
            &ctx,
            &mut app,
            vec![access_request(node, egui::accesskit::Action::Focus)],
            egui::Modifiers::NONE,
            size,
        );
        output = settle_at(&ctx, &mut app, 4, size);
        let control = step_synth_control_rect(&output, label);
        let board = step_synth_board_rect(&output);
        assert!(
            board.contains_rect(control),
            "Focused {label} {control:?} must scroll inside {board:?}."
        );
    }
    assert!(app.step_synth.state.validate().is_ok());
}

pub(super) fn assert_board_materials(output: &egui::FullOutput, theme: theme::Theme) {
    let board = step_synth_board_rect(output);
    let has_grain = output.shapes.iter().any(|shape| match &shape.shape {
        egui::Shape::Rect(rect) => {
            rect.fill_texture_id() != egui::TextureId::default()
                && board.expand(2.0).contains_rect(rect.rect)
                && rect.rect.width() > 300.0
        }
        _ => false,
    });
    let value_font = screen(output).texts().any(|text| {
        text.label() == "16"
            && board.contains_rect(text.rect())
            && text
                .shape()
                .galley
                .job
                .sections
                .iter()
                .any(|s| s.format.font_id.family == theme::value_family())
    });
    assert_eq!(has_grain, theme == theme::Theme::Studio, "{theme:?}");
    assert!(value_font, "{theme:?}");
}

#[test]
fn step_synth_opts_in_to_hardware() {
    let mut loop_source_rect = None;
    each_theme(|theme| {
        let (ctx, mut app) = board_fixture();
        let output = settle(&ctx, &mut app, 3);
        let loop_source = step_synth_control_rect(&output, "Loop source");
        assert_eq!(
            loop_source,
            *loop_source_rect.get_or_insert(loop_source),
            "{theme:?} must keep the same Loop source hit area."
        );
        assert_board_materials(&output, theme);
    });
}

#[test]
fn synth_root_shows_sounding_and_relative_notes_in_the_compact_strip() {
    each_theme(|_| {
        let (ctx, mut app) = board_fixture();
        app.step_synth
            .state
            .set_source_mode(mixjam_techno::application::pattern::SourceMode::Synth);
        for (root, text) in [(0, "C2 (A)"), (6, "F#2 (D#)")] {
            app.step_synth.state.root = root;
            let output = settle_at(&ctx, &mut app, 3, Vec2::new(960.0, 720.0));
            let panel = screen(&output);
            let cell = panel.node("Scale root").rect();
            assert!(panel.within(cell).text(text).whole(), "{text}");
            assert_eq!(panel.node("Scale root").value(), Some(text));
        }
    });
}

#[test]
fn wide_strip_shows_every_scale_in_full() {
    each_theme(|_| {
        let (ctx, mut app) = board_fixture();
        no_animation(&ctx);
        for scale in mixjam_techno::application::pattern::Scale::ALL {
            app.step_synth.state.scale = scale;
            let output = settle(&ctx, &mut app, 3);
            let panel = screen(&output);
            let field = panel.node("Scale").rect();
            assert!(panel.within(field).text(scale.label()).whole(), "{scale:?}");
            assert!(field.right() < panel.node("Scale root").rect().left());
        }
    });
}

#[test]
fn long_scales_and_sharp_roots_leave_the_strip_and_the_ruler_clear() {
    use mixjam_techno::application::pattern::{ROOTS, Scale};
    each_theme(|_| {
        let (ctx, mut app) = board_fixture();
        no_animation(&ctx);
        let size = Vec2::new(960.0, 720.0);
        settle_at(&ctx, &mut app, 3, size);
        for scale in [
            Scale::MinorPentatonic,
            Scale::MajorPentatonic,
            Scale::HarmonicMinor,
        ] {
            for root in [1, 4, 6, 9, 11] {
                app.step_synth.state.root = root;
                app.step_synth.state.scale = scale;
                let output = settle_at(&ctx, &mut app, 1, size);
                let panel = screen(&output);
                let name = ROOTS[usize::from(root)];
                let scale_cell = panel.node("Scale").rect();
                let caption = match scale {
                    Scale::MinorPentatonic => "Min pent",
                    Scale::MajorPentatonic => "Maj pent",
                    Scale::HarmonicMinor => "Harm m",
                    _ => unreachable!(),
                };
                assert!(panel.within(scale_cell).text(caption).whole(), "{caption}");
                let root_cell = panel.node("Scale root").rect();
                assert_eq!(panel.node("Scale").value(), Some(scale.label()));
                assert_eq!(panel.node("Scale root").value(), Some(name));
                assert!(panel.within(root_cell).text(name).whole(), "{name}");
                assert!(scale_cell.right() < root_cell.left());
                assert!(root_cell.right() < panel.node("New line").rect().left());
                assert!(root_cell.bottom() < panel.node("Step ruler").rect().top());
                let tools = panel.node("Pattern tools").rect();
                assert!(tools.right() + 8.0 <= panel.node("Copy to 2").rect().left());
            }
        }
    });
}

#[test]
fn step_synth_controls_do_not_overlap() {
    each_theme(|theme| {
        for size in [Vec2::new(960.0, 720.0), Vec2::new(1440.0, 1000.0)] {
            let (ctx, mut app) = board_fixture();
            no_animation(&ctx);
            app.selection.sample = Some(1);
            let output = settle_at(&ctx, &mut app, 4, size);
            let viewport = Rect::from_min_size(Pos2::ZERO, size).expand(0.5);
            let board = step_synth_board_rect(&output).expand(0.5);
            let mut toolbar_rects: Vec<_> = [
                "Notes pane",
                "Effects pane",
                "Undo pattern edit",
                "Redo pattern edit",
            ]
            .into_iter()
            .map(|name| (name, step_synth_control_rect(&output, name)))
            .collect();
            for (name, rect) in &toolbar_rects {
                assert!(
                    viewport.contains_rect(*rect),
                    "{theme:?} {size:?} {name}: {rect:?}"
                );
            }
            toolbar_rects.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
            for pair in toolbar_rects.windows(2) {
                assert!(
                    pair[0].1.right() <= pair[1].1.left() + 0.5,
                    "{theme:?} {size:?}: {} overlaps {}",
                    pair[0].0,
                    pair[1].0
                );
            }
            let mut strip_rects: Vec<_> = [
                "Listen",
                "View bar 1",
                "View bar 2",
                "View bar 3",
                "View bar 4",
                "Scale",
                "Scale root",
                "New line",
                "Pattern tools",
                "Copy to 2",
                "Fill",
                "Clear bar",
            ]
            .into_iter()
            .map(|name| (name, step_synth_control_rect(&output, name)))
            .collect();
            for (name, rect) in &strip_rects {
                assert!(
                    board.contains_rect(*rect),
                    "{theme:?} {size:?} {name}: {rect:?}"
                );
            }
            strip_rects.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
            for pair in strip_rects.windows(2) {
                assert!(
                    pair[0].1.right() <= pair[1].1.left() + 0.5,
                    "{theme:?} {size:?}: {} ({:?}) overlaps {} ({:?})",
                    pair[0].0,
                    pair[0].1,
                    pair[1].0,
                    pair[1].1
                );
            }
            let scroll_bar = screen(&output)
                .node("Step synth settings vertical scroll bar")
                .rect();
            let listen = step_synth_control_rect(&output, "Listen");
            assert!(
                scroll_bar.right() + 2.0 <= listen.left(),
                "{theme:?} {size:?}: settings scroll bar {scroll_bar:?} must stay clear of the plate edge"
            );
        }
    });
}

#[test]
fn dense_step_synth_toolbar_controls_fit_without_overlap_across_themes() {
    each_theme(|theme| {
        for size in [Vec2::new(960.0, 720.0), Vec2::new(1440.0, 1000.0)] {
            let (ctx, mut app) = missing_fixture();
            app.session.set_theme_fixture(theme);
            ctx.enable_accesskit();
            no_animation(&ctx);
            app.select_clip(1, false);
            app.boards.module = BottomModule::StepSynth;
            app.step_synth.state.length = 48;
            app.step_synth.bar = 3;
            app.step_synth.grid.selection = Some((48, 63));
            let mut output = settle_at(&ctx, &mut app, 3, size);
            output = activate_control(&ctx, &mut app, &output, "View bar 4");
            output = settle_at(&ctx, &mut app, 2, size);
            let panel = screen(&output);
            let warning = panel.text("Outside loop · 48");
            assert!(
                warning.whole() && warning.rows() == 1,
                "{theme:?} {size:?}: Outside loop label wrapped or clipped"
            );
            let viewport = Rect::from_min_size(Pos2::ZERO, size).expand(0.5);
            let names = [
                "Notes pane",
                "Effects pane",
                "Undo pattern edit",
                "Redo pattern edit",
                "Extend to 64",
                "Go to selected steps",
                "Clear step selection",
                "Import details",
                "Step synth help",
            ];
            let mut rects: Vec<_> = names
                .into_iter()
                .map(|name| (name, step_synth_accessible_node(&output, name).1))
                .map(|(name, _)| (name, panel.node(name).rect()))
                .collect();
            for (name, rect) in &rects {
                assert!(
                    viewport.contains_rect(*rect),
                    "{theme:?} {size:?} {name}: {rect:?}"
                );
            }
            assert!(
                warning.rect().right() <= panel.node("Extend to 64").rect().left() + 0.5,
                "{theme:?} {size:?}: warning {:?} overlaps Extend to 64",
                warning.rect()
            );
            rects.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
            for pair in rects.windows(2) {
                assert!(
                    pair[0].1.right() <= pair[1].1.left() + 0.5,
                    "{theme:?} {size:?}: {} ({:?}) overlaps {} ({:?})",
                    pair[0].0,
                    pair[0].1,
                    pair[1].0,
                    pair[1].1
                );
            }
            for (control, expected) in [
                ("Extend to 64", "Extend to 64"),
                ("Clear step selection", "Deselect"),
            ] {
                let text = panel.within(panel.node(control).rect()).text(expected);
                assert!(
                    text.whole() && text.rows() == 1,
                    "{theme:?} {size:?} {control}"
                );
            }
        }
    });
}
