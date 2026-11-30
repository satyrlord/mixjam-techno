//! EQ window: channel EQ, compressor, ducker, drive and width.

use super::*;

#[test]
fn the_eq_window_edits_its_track_and_each_dial_turn_is_an_undo_step() {
    let (context, mut app, port) = agent_fixture();
    let send = |app: &mut MixJamApp, words: &[&str]| agent(&context, app, &port, words);
    app.boards.module = BottomModule::Mixer;
    let reply = send(&mut app, &["ui", "contains=Track 1 EQ"]);
    let button = &reply["nodes"][0];
    assert_eq!(button["label"], "Track 1 EQ", "{reply}");
    assert_eq!(button["checked"], false, "{reply}");
    let reply = send(&mut app, &["click", "target=Track 1 EQ"]);
    assert_eq!(
        reply["windows"],
        serde_json::json!(["Track 1 EQ"]),
        "{reply}"
    );
    // The dials wait for the power switch.
    let reply = send(&mut app, &["ui", "all=true", "window=Track 1 EQ"]);
    let nodes = reply["nodes"].as_array().unwrap();
    let named = |label: &str| {
        nodes
            .iter()
            .find(|node| node["label"] == label)
            .unwrap_or_else(|| panic!("Missing {label}: {reply}"))
    };
    for param in [
        "low cut",
        "low frequency",
        "low gain",
        "mid frequency",
        "mid gain",
        "mid Q",
        "peak 2 frequency",
        "peak 2 gain",
        "peak 2 Q",
        "high frequency",
        "high gain",
        "high cut",
    ] {
        assert_eq!(named(&format!("Track 1 EQ {param}"))["enabled"], false);
    }
    named("Track 1 EQ response curve");
    named("Reset Track 1 EQ");
    let reply = send(&mut app, &["set", "target=Track 1 EQ power", "value=true"]);
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(app.session.project().tracks[0].eq.on);
    assert!(app.session.unsaved());
    // An accessibility SetValue names a place on the dial.
    let reply = send(
        &mut app,
        &["set", "target=Track 1 EQ high gain", "value=-9"],
    );
    assert_eq!(reply["control"]["number"], -9.0, "{reply}");
    assert_eq!(app.session.project().tracks[0].eq.high_db, -9.0);
    send(
        &mut app,
        &["set", "target=Track 1 EQ high frequency", "value=6500"],
    );
    assert_eq!(app.session.project().tracks[0].eq.high_hz, 6500.0);
    let state = send(&mut app, &["state"]);
    assert_eq!(state["song"]["tracks"][0]["eq_on"], true, "{state}");
    assert_eq!(state["song"]["tracks"][1]["eq_on"], false, "{state}");
    let reply = send(&mut app, &["ui", "contains=Track 1 EQ"]);
    assert_eq!(reply["nodes"][0]["checked"], true, "{reply}");
    app.history_step(false);
    assert_eq!(app.session.project().tracks[0].eq.high_hz, 8000.0);
    assert_eq!(app.session.project().tracks[0].eq.high_db, -9.0);
    app.history_step(false);
    assert_eq!(app.session.project().tracks[0].eq.high_db, 0.0);
    assert!(app.session.project().tracks[0].eq.on);
    // Reset flattens every band and keeps the switch.
    app.history_step(true);
    send(&mut app, &["click", "target=Reset Track 1 EQ"]);
    let eq = app.session.project().tracks[0].eq;
    assert!(eq.on && eq.high_db == 0.0);
    // Another track's button switches the window to that track.
    let reply = send(&mut app, &["click", "target=Track 2 EQ"]);
    assert_eq!(
        reply["windows"],
        serde_json::json!(["Track 2 EQ"]),
        "{reply}"
    );
    let reply = send(&mut app, &["click", "target=Close Track 2 EQ"]);
    assert_eq!(reply["windows"], serde_json::json!([]), "{reply}");
}

#[test]
fn the_eq_window_default_width_fits_beside_its_vertical_scrollbar() {
    for size in [
        Vec2::new(960.0, 720.0),
        Vec2::new(1024.0, 768.0),
        Vec2::new(1440.0, 1000.0),
    ] {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        ctx.style_mut(|style| style.animation_time = 0.0);
        app.eq_track = Some(1);
        for _ in 0..12 {
            frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        }
        let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        let bounds = accessible_node(&output, "Track 2 EQ response curve")
            .1
            .bounds()
            .unwrap();
        let curve = Rect::from_min_max(
            Pos2::new(bounds.x0 as f32, bounds.y0 as f32),
            Pos2::new(bounds.x1 as f32, bounds.y1 as f32),
        );
        let horizontal_bar = output.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Rect(rect)
                if rect.fill == roles().legend
                    && rect.rect.width() > 100.0
                    && rect.rect.height() < 16.0
                    && rect.rect.top() > curve.bottom()
                    && rect.rect.left() >= curve.left()
                    && rect.rect.right() <= curve.right())
        });
        assert!(
            !horizontal_bar,
            "The EQ content must fit beside its vertical scrollbar at {size:?}."
        );
    }
}

#[test]
fn compressor_and_ducker_labels_are_visible_at_the_bottom_of_the_eq_window() {
    for size in [
        Vec2::new(960.0, 720.0),
        Vec2::new(1024.0, 768.0),
        Vec2::new(1440.0, 1000.0),
    ] {
        let (ctx, mut app) = fixture();
        app.eq_track = Some(1);
        for _ in 0..4 {
            frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        }
        let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        for label in [
            "EQ",
            "DRIVE",
            "COMP",
            "COMPRESSOR AND STEREO",
            "DUCK",
            "FILTER",
            "Cut slope",
            "Low cut",
            "Low",
            "Mid",
            "Peak 2",
            "High",
            "Hz",
            "Gain",
            "Q",
            "High cut",
            "Amount",
            "Char",
            "Mix",
            "Focus",
            "Output",
            "Threshold",
            "Ratio",
            "Attack",
            "Release",
            "Makeup",
            "SC HPF",
            "Width",
            "Mono <",
            "Flt Res",
            "Key",
            "Depth",
        ] {
            assert!(
                screen(&output).texts().any(|text| {
                    text.label().eq_ignore_ascii_case(label)
                        && text
                            .clip()
                            .contains_rect(text.shape().visual_bounding_rect())
                }),
                "{label} is clipped or missing at {size:?}"
            );
        }
    }
}

#[test]
fn a_short_channel_strip_scrolls_to_its_bottom_controls() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    ctx.style_mut(|style| style.scroll_animation = egui::style::ScrollAnimation::none());
    app.eq_track = Some(0);
    for _ in 0..4 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    let before = dialog::window_rect(&ctx, "Track 1 EQ").unwrap();
    let grip = before.center_bottom() - Vec2::new(0.0, 3.0);
    let smaller = grip - Vec2::new(0.0, 210.0);
    pointer(&ctx, &mut app, grip, true, egui::Modifiers::NONE);
    frame(
        &ctx,
        &mut app,
        vec![egui::Event::PointerMoved(smaller)],
        egui::Modifiers::NONE,
    );
    pointer(&ctx, &mut app, smaller, false, egui::Modifiers::NONE);
    let window = dialog::window_rect(&ctx, "Track 1 EQ").unwrap();
    assert!(window.height() < before.height() - 100.0);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let name = "Track 1 ducker release value";
    assert!(screen(&output).node(name).rect().bottom() > window.bottom());
    frame(
        &ctx,
        &mut app,
        vec![
            egui::Event::PointerMoved(window.min + Vec2::new(25.0, 65.0)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, -1400.0),
                modifiers: egui::Modifiers::NONE,
            },
        ],
        egui::Modifiers::NONE,
    );
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(
        window
            .shrink(18.0)
            .contains_rect(screen(&output).node(name).rect())
    );
}

#[test]
fn the_track_switcher_keeps_the_window_in_place() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.set_layout(|layout| layout.boards = true);
    app.boards.module = BottomModule::Mixer;
    frame_at_size(
        &ctx,
        &mut app,
        vec![],
        egui::Modifiers::NONE,
        Vec2::new(1440.0, 1000.0),
    );
    click_named(&ctx, &mut app, "Track 2 EQ");
    let before = dialog::window_rect(&ctx, "Track 2 EQ").unwrap();
    click_named(&ctx, &mut app, "Track 2 EQ next track");
    assert_eq!(app.eq_track, Some(2));
    for _ in 0..2 {
        frame_at_size(
            &ctx,
            &mut app,
            vec![],
            egui::Modifiers::NONE,
            Vec2::new(1440.0, 1000.0),
        );
    }
    let after = dialog::window_rect(&ctx, "Track 3 EQ").unwrap();
    assert_eq!(after, before);
}

#[test]
fn clicking_the_power_caption_switches_the_eq() {
    each_theme(|theme| {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        app.eq_track = Some(0);
        for _ in 0..4 {
            frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        }
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        let caption = if theme == theme::Theme::Studio {
            let scope = screen(&output).node("Track 1 EQ response curve").rect();
            screen(&output)
                .texts()
                .filter(|text| text.label() == "EQ" && text.rect().top() > scope.bottom())
                .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
                .expect("EQ section key caption")
        } else {
            screen(&output)
                .texts()
                .filter(|text| text.label() == "Power")
                .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
                .expect("Power caption")
        };
        click(
            &ctx,
            &mut app,
            caption.rect().center(),
            egui::Modifiers::NONE,
        );
        assert!(app.session.project().tracks[0].eq.on);
    });
}

#[test]
fn track_switcher_buttons_move_between_tracks_cleanly() {
    let (context, mut app, port) = agent_fixture();
    let send = |app: &mut MixJamApp, words: &[&str]| agent(&context, app, &port, words);
    app.boards.module = BottomModule::Mixer;
    send(&mut app, &["click", "target=Track 1 EQ"]);
    let reply = send(&mut app, &["click", "target=Track 1 EQ next track"]);
    assert_eq!(
        reply["windows"],
        serde_json::json!(["Track 2 EQ"]),
        "{reply}"
    );
    assert_eq!(app.eq_track, Some(1));
    let reply = send(&mut app, &["click", "target=Track 2 EQ previous track"]);
    assert_eq!(
        reply["windows"],
        serde_json::json!(["Track 1 EQ"]),
        "{reply}"
    );
    assert_eq!(app.eq_track, Some(0));
}

#[test]
fn v29_channel_strip_controls_edit_and_undo_cleanly() {
    use mixjam_techno::application::{automation::FilterSlope, eq::CutSlope};
    let (context, mut app, port) = agent_fixture();
    let send = |app: &mut MixJamApp, words: &[&str]| agent(&context, app, &port, words);
    app.boards.module = BottomModule::Mixer;
    send(&mut app, &["click", "target=Track 1 EQ"]);
    let initial = frame(&context, &mut app, vec![], egui::Modifiers::NONE);
    for label in ["Track 1 EQ cut slope 12 dB", "Track 1 filter 12 dB"] {
        let (_, node) = accessible_node(&initial, label);
        assert_eq!(node.role(), egui::accesskit::Role::RadioButton);
        assert_eq!(node.toggled(), Some(egui::accesskit::Toggled::True));
    }
    accessible_node(&initial, "Track 1 drive transfer curve");
    for processor in ["compressor", "ducker"] {
        let (_, node) = accessible_node(&initial, &format!("Track 1 {processor} gain reduction"));
        assert_eq!(node.role(), egui::accesskit::Role::Meter);
        assert_eq!(node.numeric_value(), Some(0.0));
    }
    send(&mut app, &["set", "target=Track 1 EQ power", "value=true"]);
    send(&mut app, &["click", "target=Track 1 EQ cut slope 24 dB"]);
    send(
        &mut app,
        &["set", "target=Track 1 compressor power", "value=true"],
    );
    send(
        &mut app,
        &[
            "set",
            "target=Track 1 compressor sidechain HPF",
            "value=110",
        ],
    );
    send(&mut app, &["set", "target=Track 1 mono below", "value=120"]);
    send(&mut app, &["click", "target=Track 1 filter 24 dB"]);
    send(
        &mut app,
        &["set", "target=Track 1 filter resonance", "value=40"],
    );

    let track = &app.session.project().tracks[0];
    assert_eq!(track.eq.cut_slope, CutSlope::Slope24);
    assert_eq!(track.compressor.sc_hpf_hz, 110.0);
    assert_eq!(track.mono_below_hz, 120.0);
    assert_eq!(track.filter_slope, FilterSlope::Slope24);
    assert_eq!(track.filter_resonance, 40.0);
    let updated = frame(&context, &mut app, vec![], egui::Modifiers::NONE);
    for stem in ["Track 1 EQ cut slope", "Track 1 filter"] {
        for (slope, checked) in [(12, false), (24, true)] {
            let (_, node) = accessible_node(&updated, &format!("{stem} {slope} dB"));
            let toggled = if checked {
                egui::accesskit::Toggled::True
            } else {
                egui::accesskit::Toggled::False
            };
            assert_eq!(node.toggled(), Some(toggled));
        }
    }

    let state = send(&mut app, &["state"]);
    assert_eq!(
        state["song"]["tracks"][0]["mono_below_hz"], 120.0,
        "{state}"
    );
    assert_eq!(
        state["song"]["tracks"][0]["filter_resonance"], 40.0,
        "{state}"
    );
    assert_eq!(
        state["song"]["tracks"][0]["filter_slope"], "24db",
        "{state}"
    );
    assert_eq!(
        state["song"]["tracks"][0]["eq_cut_slope"], "24db",
        "{state}"
    );

    app.history_step(false);
    assert_eq!(app.session.project().tracks[0].filter_resonance, 0.0);
    app.history_step(false);
    assert_eq!(
        app.session.project().tracks[0].filter_slope,
        FilterSlope::Slope12
    );
}

#[test]
fn channel_strip_renders_across_all_three_themes_with_accessible_contrast() {
    each_theme(|theme_kind| {
        let r = roles();
        let face_contrast = controls::contrast(r.panel, r.legend);
        assert!(
            face_contrast >= 5.0,
            "{theme_kind:?} panel/legend contrast {face_contrast:.2}:1 < 5.0:1"
        );
        // The lit processing tags in the strip header print legend on a slot.
        let tag_contrast = controls::contrast(r.strip_slot, r.legend);
        assert!(
            tag_contrast >= 4.5,
            "{theme_kind:?} strip tag contrast {tag_contrast:.2}:1 < 4.5:1"
        );

        let (ctx, mut app) = fixture();
        let mut tracks = app.session.project().tracks.clone();
        tracks[0].eq.on = true;
        tracks[0].drive.on = true;
        tracks[0].compressor.on = true;
        tracks[0].ducker.on = true;
        tracks[0].ducker.key = 2;
        let master_gain = app.session.project().master_gain;
        app.session
            .edit(EditCommand::SetMixer {
                tracks,
                master_gain,
            })
            .unwrap();
        app.eq_track = Some(0);
        for _ in 0..4 {
            frame_at_size(
                &ctx,
                &mut app,
                vec![],
                egui::Modifiers::NONE,
                Vec2::new(960.0, 720.0),
            );
        }
        let output = frame_at_size(
            &ctx,
            &mut app,
            vec![],
            egui::Modifiers::NONE,
            Vec2::new(960.0, 720.0),
        );
        if theme_kind == theme::Theme::Studio {
            assert!(screen(&output).shows("DUCK") && screen(&output).shows("FILTER"));
        } else {
            assert!(
                screen(&output)
                    .texts()
                    .any(|t| t.label() == "Filter & Ducker"),
                "missing Filter & Ducker under {theme_kind:?}"
            );
        }
    });
}

#[test]
fn opening_eq_preserves_an_off_ducker_with_its_own_track_as_key() {
    let (context, mut app, port) = agent_fixture();
    let mut project = Project::default();
    project.tracks[1].ducker.key = 2;
    app.session = Session::headless(Arc::new(Library::empty()), project.clone()).unwrap();
    app.eq_track = Some(1);
    agent(&context, &mut app, &port, &["ui", "all=true"]);
    assert_eq!(app.session.project(), &project);
    assert!(!app.session.unsaved());
    assert!(!app.session.has_history_step(false));
}

#[test]
fn inspector_preserves_an_off_ducker_key_until_the_ducker_turns_on() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    let mut project = app.session.project().clone();
    project.tracks[1].ducker.key = 2;
    let library = Library::fixture(app.session.library().samples.to_vec());
    app.session = Session::headless(Arc::new(library), project.clone()).unwrap();
    app.open_inspector();
    app.select_track(1);
    for _ in 0..4 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    assert_eq!(app.session.project(), &project);
    assert!(!app.session.has_history_step(false));
    click_named(&ctx, &mut app, "Inspector track ducker power");
    let ducker = app.session.project().tracks[1].ducker;
    assert!(ducker.on);
    assert_eq!(ducker.key, 1);
    app.history_step(false);
    assert_eq!(
        app.session.project().tracks[1].ducker,
        project.tracks[1].ducker
    );
}

#[test]
fn the_eq_window_holds_the_ducker_whose_key_steps_over_its_own_track() {
    let (context, mut app, port) = agent_fixture();
    let send = |app: &mut MixJamApp, words: &[&str]| agent(&context, app, &port, words);
    app.boards.module = BottomModule::Mixer;
    send(&mut app, &["click", "target=Track 1 EQ"]);
    // The ducker's dials wait for its switch.
    let reply = send(&mut app, &["ui", "all=true", "window=Track 1 EQ"]);
    let nodes = reply["nodes"].as_array().unwrap();
    for control in ["key", "threshold", "depth", "attack", "release"] {
        let label = format!("Track 1 ducker {control}");
        let node = nodes
            .iter()
            .find(|node| node["label"] == label.as_str())
            .unwrap_or_else(|| panic!("Missing {label}: {reply}"));
        assert_eq!(node["enabled"], false, "{label}");
    }
    let reply = send(
        &mut app,
        &["set", "target=Track 1 ducker power", "value=true"],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    // On, it keys from another track than its own.
    let ducker = app.session.project().tracks[0].ducker;
    assert!(ducker.on);
    assert_eq!(ducker.key, 2);
    send(&mut app, &["set", "target=Track 1 ducker depth", "value=9"]);
    assert_eq!(app.session.project().tracks[0].ducker.depth, 9.0);
    send(&mut app, &["set", "target=Track 1 ducker key", "value=1"]);
    assert_eq!(app.session.project().tracks[0].ducker.key, 2);
    send(&mut app, &["set", "target=Track 1 ducker key", "value=5"]);
    assert_eq!(app.session.project().tracks[0].ducker.key, 5);
    // The strip's EQ button lights for the ducker as for the EQ.
    assert!(!app.session.project().tracks[0].eq.on);
    let reply = send(&mut app, &["ui", "contains=Track 1 EQ"]);
    assert_eq!(reply["nodes"][0]["checked"], true, "{reply}");
    app.history_step(false);
    assert_eq!(app.session.project().tracks[0].ducker.key, 2);
}

#[test]
fn the_eq_window_holds_the_compressor_and_the_width() {
    let (context, mut app, port) = agent_fixture();
    let send = |app: &mut MixJamApp, words: &[&str]| agent(&context, app, &port, words);
    app.boards.module = BottomModule::Mixer;
    send(&mut app, &["click", "target=Track 1 EQ"]);
    // The compressor's dials wait for its switch; the width has none.
    let reply = send(&mut app, &["ui", "all=true", "window=Track 1 EQ"]);
    let nodes = reply["nodes"].as_array().unwrap();
    let named = |label: &str| {
        nodes
            .iter()
            .find(|node| node["label"] == label)
            .unwrap_or_else(|| panic!("Missing {label}: {reply}"))
    };
    for control in ["threshold", "ratio", "attack", "release", "makeup"] {
        let label = format!("Track 1 compressor {control}");
        assert_eq!(named(&label)["enabled"], false, "{label}");
    }
    assert_eq!(named("Track 1 width")["enabled"], true);
    named("Track 1 compressor power");
    let reply = send(
        &mut app,
        &["set", "target=Track 1 compressor power", "value=true"],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(app.session.project().tracks[0].compressor.on);
    let reply = send(
        &mut app,
        &["set", "target=Track 1 compressor ratio", "value=8"],
    );
    assert_eq!(reply["control"]["number"], 8.0, "{reply}");
    assert_eq!(app.session.project().tracks[0].compressor.ratio, 8.0);
    send(&mut app, &["set", "target=Track 1 width", "value=40"]);
    assert_eq!(app.session.project().tracks[0].width, 40.0);
    let state = send(&mut app, &["state"]);
    assert_eq!(state["song"]["tracks"][0]["compressor_on"], true, "{state}");
    assert_eq!(state["song"]["tracks"][0]["width"], 40.0, "{state}");
    // The strip's EQ button lights for the compressor and the width.
    assert!(!app.session.project().tracks[0].eq.on);
    let reply = send(&mut app, &["ui", "contains=Track 1 EQ"]);
    assert_eq!(reply["nodes"][0]["checked"], true, "{reply}");
    // Each control is an undo step of its own.
    app.history_step(false);
    assert_eq!(app.session.project().tracks[0].width, 100.0);
    app.history_step(false);
    assert_eq!(app.session.project().tracks[0].compressor.ratio, 4.0);
    app.history_step(false);
    assert!(!app.session.project().tracks[0].compressor.on);
}

#[test]
fn the_eq_window_holds_the_drive() {
    let (context, mut app, port) = agent_fixture();
    let send = |app: &mut MixJamApp, words: &[&str]| agent(&context, app, &port, words);
    app.boards.module = BottomModule::Mixer;
    send(&mut app, &["click", "target=Track 1 EQ"]);
    // The drive's dials wait for its switch.
    let reply = send(&mut app, &["ui", "all=true", "window=Track 1 EQ"]);
    let nodes = reply["nodes"].as_array().unwrap();
    let named = |label: &str| {
        nodes
            .iter()
            .find(|node| node["label"] == label)
            .unwrap_or_else(|| panic!("Missing {label}: {reply}"))
    };
    for control in ["amount", "character", "mix", "focus", "output"] {
        let label = format!("Track 1 drive {control}");
        assert_eq!(named(&label)["enabled"], false, "{label}");
    }
    named("Track 1 drive power");
    let reply = send(
        &mut app,
        &["set", "target=Track 1 drive power", "value=true"],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(app.session.project().tracks[0].drive.on);
    let reply = send(
        &mut app,
        &["set", "target=Track 1 drive amount", "value=18"],
    );
    assert_eq!(reply["control"]["number"], 18.0, "{reply}");
    send(&mut app, &["set", "target=Track 1 drive focus", "value=98"]);
    send(&mut app, &["set", "target=Track 1 drive mix", "value=40"]);
    let drive = app.session.project().tracks[0].drive;
    assert_eq!((drive.amount, drive.focus, drive.mix), (18.0, 98.0, 40.0));
    // The state reports the drive with its settings.
    let state = send(&mut app, &["state"]);
    assert_eq!(
        state["song"]["tracks"][0]["drive"],
        serde_json::json!({
            "on": true, "amount": 18.0, "character": 25.0, "mix": 40.0, "focus": 98.0,
            "output": 0.0
        }),
        "{state}"
    );
    // The strip's EQ button lights for the drive.
    assert!(!app.session.project().tracks[0].eq.on);
    let reply = send(&mut app, &["ui", "contains=Track 1 EQ"]);
    assert_eq!(reply["nodes"][0]["checked"], true, "{reply}");
    // Each control is an undo step of its own; the switch is one too.
    app.history_step(false);
    assert_eq!(app.session.project().tracks[0].drive.mix, 50.0);
    app.history_step(false);
    assert_eq!(app.session.project().tracks[0].drive.focus, 100.0);
    app.history_step(false);
    assert_eq!(app.session.project().tracks[0].drive.amount, 12.0);
    assert!(app.session.project().tracks[0].drive.on);
    app.history_step(false);
    assert!(!app.session.project().tracks[0].drive.on);
}

#[test]
fn the_strip_eq_button_names_channel_processing_not_the_eq_alone() {
    let (context, mut app, port) = agent_fixture();
    let send = |app: &mut MixJamApp, words: &[&str]| agent(&context, app, &port, words);
    app.boards.module = BottomModule::Mixer;
    send(&mut app, &["click", "target=Track 1 EQ"]);
    send(
        &mut app,
        &["set", "target=Track 1 compressor power", "value=true"],
    );
    app.eq_track = None;
    assert!(!app.session.project().tracks[0].eq.on);
    context.enable_accesskit();
    context.style_mut(|style| style.interaction.tooltip_delay = 0.0);
    frame(&context, &mut app, vec![], egui::Modifiers::NONE);
    let output = frame(&context, &mut app, vec![], egui::Modifiers::NONE);
    let center = screen(&output).node("Track 1 EQ").rect().center();
    frame(
        &context,
        &mut app,
        vec![egui::Event::PointerMoved(center)],
        egui::Modifiers::NONE,
    );
    let mut tooltip = None;
    for _ in 0..4 {
        let output = frame(&context, &mut app, vec![], egui::Modifiers::NONE);
        tooltip = tooltip.or_else(|| {
            screen(&output)
                .texts()
                .find(|text| text.label().contains("Open the channel strip"))
                .map(|text| text.label().to_owned())
        });
    }
    let tooltip = tooltip.expect("The EQ button must explain itself on hover.");
    // The button lights for the compressor, so the hover must not say the EQ is on.
    assert!(
        tooltip.starts_with("Track 1 channel processing: on."),
        "{tooltip}"
    );
}

fn eq_window_frame(size: Vec2) -> (egui::Context, egui::FullOutput) {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    ctx.style_mut(|style| style.animation_time = 0.0);
    app.set_layout(|layout| {
        layout.boards = false;
        layout.sounds = false;
        layout.inspector = false;
    });
    let mut track = app.session.project().tracks[0].clone();
    track.eq.on = true;
    track.drive.on = true;
    track.compressor.on = true;
    track.ducker.on = true;
    track.ducker.key = 2;
    app.session
        .edit(EditCommand::SetTrack {
            index: 0,
            track: Box::new(track),
        })
        .unwrap();
    app.eq_track = Some(0);
    for _ in 0..8 {
        frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
    }
    let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
    (ctx, output)
}

#[test]
fn the_eq_window_fits_the_smallest_viewport() {
    let viewport_size = Vec2::new(960.0, 720.0);
    let viewport = Rect::from_min_size(Pos2::ZERO, viewport_size);
    each_theme(|theme| {
        let (ctx, output) = eq_window_frame(viewport_size);
        let window = dialog::window_rect(&ctx, "Track 1 EQ").expect("EQ window open");
        assert!(
            viewport.contains_rect(window),
            "{theme:?}: window {window:?} leaves viewport {viewport:?}"
        );
        for name in [
            "Track 1 EQ previous track",
            "Track 1 EQ response curve",
            "Track 1 drive output value",
            "Track 1 ducker release value",
        ] {
            let bounds = accessible_node(&output, name)
                .1
                .bounds()
                .expect("control bounds");
            let rect = Rect::from_min_max(
                Pos2::new(bounds.x0 as f32, bounds.y0 as f32),
                Pos2::new(bounds.x1 as f32, bounds.y1 as f32),
            );
            assert!(
                window.expand(0.5).contains_rect(rect),
                "{theme:?}: {name} {rect:?} falls outside {window:?}"
            );
        }
        assert_fixed_window_holds_controls(&ctx, &output, "Track 1 EQ", "Track 1 ");
    });
}

fn interactive_eq_controls(output: &egui::FullOutput) -> Vec<(String, Rect)> {
    use egui::accesskit::Role;
    let update = output
        .platform_output
        .accesskit_update
        .as_ref()
        .expect("accesskit");
    let map: std::collections::HashMap<_, _> =
        update.nodes.iter().map(|(id, node)| (*id, node)).collect();
    let root = update
        .nodes
        .iter()
        .find_map(|(id, node)| {
            (node.role() == Role::Dialog
                && node
                    .label()
                    .is_some_and(|label| label.eq_ignore_ascii_case("Track 1 EQ")))
            .then_some(*id)
        })
        .expect("Track 1 EQ dialog node");
    let mut stack = vec![root];
    let mut controls = Vec::new();
    while let Some(id) = stack.pop() {
        let Some(node) = map.get(&id) else {
            continue;
        };
        stack.extend_from_slice(node.children());
        let interactive = matches!(
            node.role(),
            Role::Button
                | Role::CheckBox
                | Role::RadioButton
                | Role::Slider
                | Role::SpinButton
                | Role::TextInput
        );
        if interactive && let (Some(label), Some(b)) = (node.label(), node.bounds()) {
            controls.push((
                label.to_owned(),
                Rect::from_min_max(
                    Pos2::new(b.x0 as f32, b.y0 as f32),
                    Pos2::new(b.x1 as f32, b.y1 as f32),
                ),
            ));
        }
    }
    controls
}

#[test]
fn eq_controls_do_not_overlap() {
    each_theme(|theme| {
        for size in [Vec2::new(960.0, 720.0), Vec2::new(1440.0, 1000.0)] {
            let (_ctx, output) = eq_window_frame(size);
            let controls = interactive_eq_controls(&output);
            assert!(
                controls.len() >= 40,
                "{theme:?} {size:?}: too few controls ({})",
                controls.len()
            );
            for (i, (name_a, rect_a)) in controls.iter().enumerate() {
                for (name_b, rect_b) in &controls[i + 1..] {
                    assert!(
                        !rect_a.intersects(*rect_b),
                        "{theme:?} {size:?}: `{name_a}` {rect_a:?} overlaps `{name_b}` {rect_b:?}"
                    );
                }
            }
        }
        for group in ["Low", "Mid", "Peak 2", "High"] {
            for label in ["Hz", "Gain", "Q"] {
                assert!(!master::dial_row::label_repeats_group(label, group));
            }
        }
    });
}

#[test]
fn channel_strip_header_and_value_controls_keep_bounds_across_themes() {
    let names = [
        "Track 1 EQ previous track",
        "Track 1 EQ next track",
        "Reset Track 1 EQ",
        "Track 1 EQ low cut value",
        "Track 1 EQ mid gain value",
        "Track 1 drive output value",
        "Track 1 width value",
        "Track 1 ducker release value",
    ];
    let mut baseline: Option<[Rect; 8]> = None;
    each_theme(|theme| {
        let (ctx, output) = eq_window_frame(Vec2::new(960.0, 720.0));
        let offset = dialog::window_rect(&ctx, "Track 1 EQ")
            .expect("EQ window")
            .min
            .to_vec2();
        let screen = screen(&output);
        let bounds = names.map(|name| screen.node(name).rect().translate(-offset));
        if let Some(studio) = baseline {
            for ((name, actual), expected) in names.into_iter().zip(bounds).zip(studio) {
                assert!(
                    (actual.min - expected.min).length() <= 1.0
                        && (actual.size() - expected.size()).length() <= 0.5,
                    "{theme:?} {name}: {actual:?} differs from Studio {expected:?}",
                );
            }
        } else {
            baseline = Some(bounds);
        }
    });
}

#[test]
fn the_eq_window_opts_in_to_hardware() {
    each_theme(|theme| {
        let (ctx, output) = eq_window_frame(Vec2::new(1440.0, 1000.0));
        assert!(
            !theme::hardware(),
            "{theme:?}: hardware scope must close after draw"
        );
        let window = dialog::window_rect(&ctx, "Track 1 EQ").expect("EQ window open");
        let hardware_displays: Vec<Rect> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect)
                    if rect.fill == theme::HARDWARE_DISPLAY && rect.rect.top() > TOP_BAR_HEIGHT =>
                {
                    Some(rect.rect)
                }
                _ => None,
            })
            .collect();
        if theme == theme::Theme::Studio {
            assert!(
                !hardware_displays.is_empty(),
                "Studio EQ window must paint hardware displays"
            );
            assert!(
                hardware_displays
                    .iter()
                    .all(|rect| window.expand(2.0).contains_rect(*rect)),
                "Hardware display leaked outside EQ window: {hardware_displays:?} vs {window:?}"
            );
            assert!(screen(&output).within(window).shows("RESET"));
            assert!(screen(&output).within(window).shows("FILTER"));
        } else {
            assert!(
                hardware_displays.is_empty(),
                "{theme:?} must keep its native material instead of Studio hardware"
            );
            assert!(screen(&output).within(window).shows("Reset"));
        }
    });
}

#[test]
fn the_eq_scopes_share_one_display() {
    let scope_names = [
        "Track 1 EQ response curve",
        "Track 1 drive transfer curve",
        "Track 1 compressor gain reduction",
        "Track 1 ducker gain reduction",
    ];
    each_theme(|theme| {
        let (_ctx, output) = eq_window_frame(Vec2::new(1440.0, 1000.0));
        let mut scope_rects = Vec::new();
        for name in scope_names {
            let bounds = accessible_node(&output, name).1.bounds().expect(name);
            scope_rects.push(Rect::from_min_max(
                Pos2::new(bounds.x0 as f32, bounds.y0 as f32),
                Pos2::new(bounds.x1 as f32, bounds.y1 as f32),
            ));
        }
        let shared_displays: Vec<Rect> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect)
                    if rect.fill == theme::HARDWARE_DISPLAY
                        && rect.rect.width() > 700.0
                        && rect.rect.height() > 50.0 =>
                {
                    Some(rect.rect)
                }
                _ => None,
            })
            .collect();
        for name in &scope_names[2..] {
            let node = screen(&output).node(name);
            assert_eq!(
                node.value(),
                Some("Current reduction 0.0 dB"),
                "{theme:?} {name} must state its reading"
            );
        }
        if theme == theme::Theme::Studio {
            assert_eq!(
                shared_displays.len(),
                1,
                "Studio EQ must draw one 736x104 shared display: {shared_displays:?}"
            );
            let display = shared_displays[0];
            assert!((display.height() - 104.0).abs() <= 2.0, "{display:?}");
            let dividers = output
                .shapes
                .iter()
                .filter(|shape| match &shape.shape {
                    egui::Shape::LineSegment { points: [a, b], .. } => {
                        (a.x - b.x).abs() < 0.5
                            && (b.y - a.y).abs() > 80.0
                            && display.contains(*a)
                            && display.contains(*b)
                    }
                    _ => false,
                })
                .count();
            assert_eq!(dividers, 3, "shared display must draw 3 divider lines");
            let value_texts = screen(&output)
                .within(display)
                .texts()
                .filter(|text| {
                    text.shape()
                        .galley
                        .job
                        .sections
                        .iter()
                        .any(|s| s.format.font_id.family == theme::value_family())
                })
                .count();
            assert!(value_texts >= 8, "values in display must use Value font");
        } else {
            assert!(
                shared_displays.is_empty(),
                "{theme:?} must keep separate scope recesses"
            );
            for (i, a) in scope_rects.iter().enumerate() {
                for b in &scope_rects[i + 1..] {
                    assert!(
                        !a.intersects(*b),
                        "{theme:?} scopes must remain separate: {a:?} vs {b:?}"
                    );
                }
            }
        }
    });
}

#[test]
fn section_keys_keep_their_power_names() {
    let power_names = [
        "Track 1 EQ power",
        "Track 1 drive power",
        "Track 1 compressor power",
        "Track 1 ducker power",
    ];
    each_theme(|theme| {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        app.eq_track = Some(0);
        for _ in 0..4 {
            frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        }
        for power in power_names {
            let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
            assert_eq!(
                accessible_node(&output, power).1.role(),
                egui::accesskit::Role::CheckBox,
                "{theme:?}: missing checkbox {power}"
            );
            click_named(&ctx, &mut app, power);
        }
        let track = &app.session.project().tracks[0];
        assert!(track.eq.on && track.drive.on && track.compressor.on && track.ducker.on);
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        let window = dialog::window_rect(&ctx, "Track 1 EQ").expect("EQ window");
        if theme == theme::Theme::Studio {
            let scope = screen(&output).node("Track 1 EQ response curve").rect();
            for key in ["EQ", "DRIVE", "COMP", "DUCK"] {
                assert!(
                    screen(&output)
                        .within(window)
                        .texts()
                        .any(|text| text.label() == key && text.rect().top() > scope.bottom()),
                    "missing Studio section key label {key}"
                );
            }
            assert!(
                !screen(&output).within(window).shows("Power"),
                "Studio EQ bays must use section keys instead of Power switches"
            );
        } else {
            assert!(screen(&output).within(window).shows("Power"));
        }
    });
}

#[test]
fn studio_drive_scope_announces_its_power_state() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.eq_track = Some(0);
    let mods = egui::Modifiers::NONE;
    for _ in 0..4 {
        frame(&ctx, &mut app, vec![], mods);
    }
    let output = frame(&ctx, &mut app, vec![], mods);
    assert_eq!(
        accessible_node(&output, "Drive Curve").1.value(),
        Some("Non-linear transfer curve (Off)"),
    );
    click_named(&ctx, &mut app, "Track 1 drive power");
    let output = frame(&ctx, &mut app, vec![], mods);
    assert_eq!(
        accessible_node(&output, "Drive Curve").1.value(),
        Some("Non-linear transfer curve (Active)"),
    );
}

#[test]
fn switching_themes_back_to_studio_with_eq_open_keeps_print_and_value_fonts() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.eq_track = Some(0);
    for _ in 0..4 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    for next in [
        theme::Theme::Aero,
        theme::Theme::Vintage,
        theme::Theme::Studio,
    ] {
        app.session.set_theme_fixture(next);
        let transition = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        let settled = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        if next == theme::Theme::Studio {
            let window = dialog::window_rect(&ctx, "Track 1 EQ").expect("EQ window open");
            for output in [&transition, &settled] {
                let texts = screen(output).within(window);
                let reset = texts.text("RESET").format();
                assert_eq!(reset.font_id.family, theme::print_family());
                let reduction = texts.text("0.0 dB").format();
                assert_eq!(reduction.font_id.family, theme::value_family());
            }
        }
    }
    theme::paint_as(theme::Theme::Studio);
}
