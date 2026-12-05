use super::*;

#[test]
fn transport_section_toggle_fits_beside_the_rail_at_supported_widths() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    for size in [
        Vec2::new(960.0, 720.0),
        Vec2::new(1024.0, 768.0),
        Vec2::new(1440.0, 1000.0),
    ] {
        for _ in 0..2 {
            frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        }
        let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        // The rail with names is on the left; the transport has an
        // 18-point inner margin.
        let content_left = rail_width(true) + 18.0;
        let content_right = size.x - 18.0;
        for name in ["Project BPM", "Zoom", "Follow", "Sections"] {
            let rect = screen(&output).node(name).rect();
            assert!(
                rect.left() >= content_left && rect.right() <= content_right,
                "{name} must fit beside the rail at {size:?}: {rect:?}, \
                 {content_left}..{content_right}"
            );
        }
    }
}

#[test]
fn sections_after_the_audio_remain_reachable_on_the_timeline() {
    let (ctx, mut app) = fixture();
    let start_tick = 128 * TICKS_PER_BAR;
    let end_tick = app.session.project().end_tick();
    app.session
        .edit(EditCommand::SetSections(vec![Section {
            start_tick,
            name: "Later".into(),
        }]))
        .unwrap();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(app.session.cursor_tick(), 0);
    assert_eq!(app.session.project().end_tick(), end_tick);
    assert!(app.score.rect.unwrap().width() > 128.0 * app.score.bar_width);
}

#[test]
fn section_drafts_end_when_the_bookmarks_or_project_change() {
    let (ctx, mut app) = fixture();
    let root = mixjam_techno::test_folder::TestFolder::new("mixjam-section-options-ui");
    app.session = app.session.with_settings_root(root.clone());
    app.add_section(0);
    app.sections.menu = (Some(0), 0);
    app.clear_selection();
    assert!(app.sections.rename.is_none());
    assert_eq!(app.sections.menu, (None, 0));

    app.add_section(0);
    app.history_step(false);
    assert!(app.sections.rename.is_none());

    app.add_section(0);
    for _ in 0..2 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    app.sections.rename.as_mut().unwrap().name = "Unfinished".into();
    app.session.remember_section_bookmarks(false).unwrap();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(app.sections.rename.is_none());
    app.session.remember_section_bookmarks(true).unwrap();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(app.session.project().sections[0].name, "Section 1");
}

#[test]
fn section_replacement_does_not_commit_an_earlier_name_draft() {
    let (ctx, mut app, port) = agent_fixture();
    app.add_section(0);
    for _ in 0..2 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    app.sections.rename.as_mut().unwrap().name = "Old draft".into();
    let reply = agent(
        &ctx,
        &mut app,
        &port,
        &[
            "set_sections",
            r#"sections=[{"tick":0,"name":"Replacement"}]"#,
        ],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    assert_eq!(app.session.project().sections[0].name, "Replacement");
    assert!(app.sections.rename.is_none());
}

#[test]
fn a_new_section_opens_its_name_for_editing() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.add_section(4 * TICKS_PER_BAR);
    app.add_section(0);
    let names: Vec<_> = app
        .session
        .project()
        .sections
        .iter()
        .map(|section| (section.start_tick, section.name.as_str()))
        .collect();
    assert_eq!(names, [(0, "Section 2"), (4 * TICKS_PER_BAR, "Section 1")]);
    // The section added last is the one being named.
    assert_eq!(app.sections.rename.as_ref().unwrap().start_tick, 0);
    for _ in 0..2 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    accessible_node(&output, "Section name");
    app.sections.rename.as_mut().unwrap().name = "Intro ".into();
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    assert!(app.sections.rename.is_none());
    assert_eq!(app.session.project().sections[0].name, "Intro");
    // Escape keeps the earlier name, and a section that exists is renamed, not added.
    app.add_section(4 * TICKS_PER_BAR);
    assert_eq!(app.session.project().sections.len(), 2);
    for _ in 0..2 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    app.sections.rename.as_mut().unwrap().name = "Drift".into();
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Escape, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    assert!(app.sections.rename.is_none());
    assert_eq!(app.session.project().sections[1].name, "Section 1");
}

#[test]
fn adding_a_section_selects_the_default_name_so_typing_replaces_it() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.add_section(4 * TICKS_PER_BAR);
    for _ in 0..2 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    frame(
        &ctx,
        &mut app,
        vec![egui::Event::Text("B".into())],
        egui::Modifiers::NONE,
    );
    frame(
        &ctx,
        &mut app,
        vec![egui::Event::Text("reak".into())],
        egui::Modifiers::NONE,
    );
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    assert!(app.sections.rename.is_none());
    assert_eq!(app.session.project().sections[0].name, "Break");
}

#[test]
fn transport_controls_do_not_move_when_position_digits_change() {
    let (ctx, mut app) = fixture();
    let size = Vec2::new(960.0, 720.0);
    let mut positions = None;
    for bar in [1, 21, 111, 888, 999, 1000, 4096] {
        app.session
            .seek((bar - 1) * TICKS_PER_BAR + 3 * TICKS_PER_BAR / 4);
        let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        let current = ["BPM", "Zoom", "Follow"].map(|label| text_rect(&output, label));
        if let Some(expected) = positions {
            assert_eq!(current, expected);
        }
        positions = Some(current);
        assert!(
            current[2].right() <= size.x - 18.0,
            "Follow must fit in the score toolbar."
        );
        let tick = (bar - 1) * TICKS_PER_BAR + 3 * TICKS_PER_BAR / 4;
        let seconds =
            (tick as f64 * 240.0 / app.session.project().bpm / TICKS_PER_BAR as f64) as u32;
        let label = format!("{:02} : {:02}", seconds / 60, seconds % 60);
        // The position readout sits in the 64-point top bar, before the
        // tempo.
        let time = text_rect(&output, &label);
        assert!(
            time.bottom() <= 64.0 && time.right() < current[0].left(),
            "{label}: {time:?}"
        );
    }
}

#[test]
fn score_toolbar_controls_fit_with_sounds_and_both_inspector_states() {
    each_theme(|theme| {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        for track in 2..5 {
            app.session.place(1, track, 0).unwrap();
        }
        app.open_sounds_panel();
        for size in [
            Vec2::new(960.0, 720.0),
            Vec2::new(1024.0, 768.0),
            Vec2::new(1440.0, 1000.0),
        ] {
            for inspector_open in [false, true] {
                app.set_layout(|layout| layout.inspector = inspector_open);
                for _ in 0..4 {
                    frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
                }
                let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
                let panel =
                    egui::containers::panel::PanelState::load(&ctx, egui::Id::new("sounds-panel"))
                        .unwrap()
                        .rect;
                let inspector_id = if inspector_open {
                    "inspector"
                } else {
                    "inspector-folded"
                };
                let inspector_panel =
                    egui::containers::panel::PanelState::load(&ctx, egui::Id::new(inspector_id))
                        .unwrap()
                        .rect;
                let controls = [
                    "Automation lane",
                    "Follow",
                    "Sections",
                    "Zoom",
                    "Maximise the score",
                ]
                .map(|name| screen(&output).node(name).rect());
                for rect in controls {
                    assert!(
                        rect.left() >= rail_width(app.session.layout().tool_names) + 18.0
                            && rect.right() <= inspector_panel.left() - 18.0 + 0.5,
                        "{theme:?}, {size:?}, Inspector open={inspector_open}: \
                         {rect:?} must fit beside {inspector_panel:?}."
                    );
                    assert!(
                        rect.bottom() <= panel.top(),
                        "{theme:?}, {size:?}: {rect:?} must stay above the Sounds panel."
                    );
                    assert!(
                        rect.bottom() <= app.score.rect.unwrap().top(),
                        "The toolbar must stay above the lanes."
                    );
                }
                for pair in controls.windows(2) {
                    assert!(pair[0].right() <= pair[1].left(), "{pair:?}");
                }
                let lanes = app.score.drop_rect.unwrap();
                assert!(lanes.height() >= 150.0, "{theme:?}, {size:?}: {lanes:?}");
            }
        }
    });
}

/// Replace the fixture's song with one of the given name.
#[test]
fn the_song_name_stays_clear_of_the_transport_at_every_width() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    for title in ["All 64 tracks", "Night Shift", "Fades and automation"] {
        for width in (960..=1440).step_by(16) {
            let size = Vec2::new(width as f32, 768.0);
            retitle(&mut app, title);
            let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            let (name, _) = song_name_text(&output, title);
            let first = screen(&output).node(TRANSPORT_BUTTONS[0]).rect();
            assert!(
                name.right() <= first.left() - 4.0,
                "{title} at {width}: {name:?} runs into {first:?}"
            );
        }
    }
}

#[test]
fn song_name_and_position_readout_share_the_top_bar() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    let long = "Long song name ".repeat(6);
    for size in [Vec2::new(960.0, 720.0), Vec2::new(1440.0, 1000.0)] {
        for title in ["Song", long.trim_end()] {
            retitle(&mut app, title);
            let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            let context = format!("{size:?} {title}");
            let (name, _) = song_name_text(&output, title);
            let time = accessible_label(&output, "00 : 00");
            // One 64-point bar holds the brand, the name and the transport.
            assert!(name.bottom() <= 64.0 && time.bottom() <= 64.0, "{context}");
            let buttons = TRANSPORT_BUTTONS.map(|button| screen(&output).node(button).rect());
            assert!(
                name.left() > text_rect(&output, "TECHNO").right()
                    && name.right() <= buttons[0].left() - 4.0,
                "The song name follows the brand and leads the transport: {context}"
            );
            // Record, its track, the readout, the tempo, then the actions.
            let track = screen(&output).node("Recording track").rect();
            let bpm = screen(&output).node("Project BPM").rect();
            let undo = screen(&output).node("Undo").rect();
            assert!(
                buttons[7].right() <= track.left()
                    && track.right() <= time.left()
                    && time.right() <= bpm.left()
                    && bpm.right() <= undo.left(),
                "{context}: {track:?} {time:?} {bpm:?} {undo:?}"
            );
            let help = screen(&output).node("Help").rect();
            assert!(help.right() <= size.x - 18.0 + 0.5, "{context}: {help:?}");
        }
    }
}

#[test]
fn position_readout_keeps_its_place_in_the_top_bar_and_shows_bar_and_beat_when_wide() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    for width in [960.0, 1024.0, 1280.0, 1440.0, 1920.0] {
        let size = Vec2::new(width, 900.0);
        // The top bar narrows its controls below 1240 points of content.
        let compact = width - 36.0 < 1240.0;
        for title in ["Song", "Horizon (Vocal Guide, Proposals)"] {
            retitle(&mut app, title);
            let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            let readout = accessible_label(&output, "00 : 00");
            let expected = if compact {
                Vec2::new(76.0, 40.0)
            } else {
                Vec2::new(112.0, 42.0)
            };
            assert_eq!(readout.size(), expected, "{width}");
            assert!((readout.center().y - 32.0).abs() <= 0.5, "{readout:?}");
            let digits = text_rect(&output, "00 : 00");
            assert!(
                (digits.center().x - readout.center().x).abs() <= 0.5,
                "{digits:?}"
            );
            let beside = screen(&output).shows("1 . 1");
            assert_eq!(beside, !compact, "{width}: bar and beat beside the time");
        }
    }
}

#[test]
fn song_name_is_never_clipped_and_every_transport_button_fits() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    let very_long = "A very long working title for the second take of the dawn mix with \
                     extra strings and a choir";
    let absurd = "Absurd ".repeat(40);
    let titles = [
        "Song",
        "Horizon (Vocal Guide, Proposals)",
        very_long,
        absurd.trim_end(),
    ];
    for size in [Vec2::new(960.0, 720.0), Vec2::new(1440.0, 1000.0)] {
        let narrowest = size.x == 960.0;
        let right = size.x - 18.0;
        for title in titles {
            retitle(&mut app, title);
            let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            // The name and the transport follow the brand, inside the top
            // bar's 18-point margins.
            let left = text_rect(&output, "TECHNO").right();
            let (name, galley) = song_name_text(&output, title);
            let font = galley.job.sections[0].format.font_id.size;
            let context = format!("{size:?} {title}: {name:?} at {font} points");
            assert!(!galley.elided, "{context}");
            // The whole name stays in the 48-point row inside the top bar.
            assert!(name.left() >= left - 0.5, "{context}");
            assert!(
                name.top() >= 8.0 - 0.5 && name.bottom() <= 56.0 + 0.5,
                "{context}"
            );
            let buttons = TRANSPORT_BUTTONS.map(|button| screen(&output).node(button).rect());
            assert!(name.right() <= buttons[0].left() - 4.0, "{context}");
            for pair in buttons.windows(2) {
                assert!(pair[0].right() <= pair[1].left(), "{context}");
            }
            // Buttons narrow only in a compact window, and only for a name
            // that would otherwise lose its full size.
            let side = buttons[0].width();
            for button in buttons {
                assert_eq!(button.size(), Vec2::splat(side), "{context}");
                assert!(
                    button.left() >= left && button.right() <= right,
                    "{context}"
                );
            }
            // One top bar holds the brand and the transport, so the
            // narrowest window narrows the buttons for any name.
            if !narrowest {
                assert_eq!(side, 42.0, "{context}");
            } else {
                assert!(side >= 34.0, "{context}");
            }
            let bpm = screen(&output).node("Project BPM").rect();
            assert!(buttons[7].right() <= bpm.left(), "{context}");
            for control in ["Follow", "Sections", "Maximise the score", "Help"] {
                let control = screen(&output).node(control).rect();
                assert!(control.right() <= right + 0.5, "{context}: {control:?}");
            }
            // Real names keep at least the 9-point floor; a short name and
            // a working title keep the full 15-point size where they fit.
            if title != absurd.trim_end() {
                assert!(font >= 9.0, "{context}");
            }
            if title == "Song" || (!narrowest && title.len() < 40) {
                assert_eq!((font, galley.rows.len()), (15.0, 1), "{context}");
            }
            assert!(galley.rows.len() <= 2 || font <= 9.0, "{context}");
        }
    }
}

#[test]
fn song_name_has_no_tooltip_and_its_mark_does_not_move_the_transport() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    ctx.style_mut(|style| style.interaction.tooltip_delay = 0.0);
    let size = Vec2::new(960.0, 720.0);
    let title = "Horizon (Vocal Guide, Proposals)";
    retitle(&mut app, title);
    // A tooltip adds text to the frame.
    let texts = |output: &egui::FullOutput| screen(output).texts().count();
    let hover = |app: &mut MixJamApp, at: Pos2| {
        frame_at_size(
            &ctx,
            app,
            vec![egui::Event::PointerMoved(at)],
            egui::Modifiers::NONE,
            size,
        );
        frame_at_size(&ctx, app, vec![], egui::Modifiers::NONE, size)
    };
    let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
    let (name, _) = song_name_text(&output, title);
    let resting = texts(&output);
    // The readout's tooltip shows that hovering opens tooltips here.
    let readout = accessible_label(&output, "00 : 00");
    let hovered = hover(&mut app, readout.center());
    assert!(texts(&hovered) > resting);
    assert!(
        screen(&hovered)
            .texts()
            .any(|text| text.label().contains("minutes : seconds"))
    );
    let output = hover(&mut app, name.center());
    assert_eq!(
        texts(&output),
        resting,
        "The whole name shows; it needs no tooltip."
    );
    song_name_text(&output, title);

    // The slot keeps room for the unsaved mark: the first edit moves nothing.
    let controls = |output: &egui::FullOutput| {
        TRANSPORT_BUTTONS
            .map(|button| screen(output).node(button).rect())
            .into_iter()
            .chain(["Project BPM", "Follow", "Sections"].map(|c| screen(output).node(c).rect()))
            .collect::<Vec<_>>()
    };
    let saved = controls(&output);
    app.session.edit(EditCommand::SetTempo(160.0)).unwrap();
    assert!(app.session.unsaved());
    let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
    let (marked, galley) = song_name_text(&output, &format!("{title} *"));
    assert!(!galley.elided);
    assert!(marked.right() <= saved[0].left() - 4.0, "{marked:?}");
    assert_eq!(controls(&output), saved);
}
