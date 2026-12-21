//! Agent control channel: requests, windows, controls, arrangement commands and quit.

use super::*;

#[test]
fn player_theme_switch_persists_without_changing_the_song() {
    let (ctx, mut app, port) = agent_fixture();
    let root = reserve_settings_folder();
    app.session = app.session.with_settings_root(root.to_path_buf());
    app.session.enter_player().unwrap();
    let before = app.session.project_change_token();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let reply = agent(
        &ctx,
        &mut app,
        &port,
        &["set", "target=Theme", "value=Vintage"],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(app.session.options().theme, theme::Theme::Vintage);
    assert_eq!(app.session.project_change_token(), before);
    let saved = std::fs::read_to_string(root.join("options.json")).unwrap();
    let saved: serde_json::Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(saved["theme"], "vintage");
    theme::paint_as(theme::Theme::Studio);
}

#[test]
fn agent_lane_group_gain_requests_are_separate_undo_steps() {
    let (ctx, mut app, port) = agent_fixture();
    for gain in [1.0, 0.75, 0.5] {
        let groups =
            format!(r#"groups=[{{"name":"Bass","role":"bass","tracks":[1],"gain":{gain}}}]"#);
        let reply = agent(&ctx, &mut app, &port, &["set_lane_groups", &groups]);
        assert_eq!(reply["ok"], true, "{reply}");
    }
    let reply = agent(
        &ctx,
        &mut app,
        &port,
        &[
            "set_lane_groups",
            r#"groups=[{"name":"Bass","role":"bass","tracks":[1],"gain_db":-1e300}]"#,
        ],
    );
    assert_eq!(reply["ok"], false, "{reply}");
    assert_eq!(app.session.project().lane_groups[0].gain, 0.5);

    assert!(app.session.history_step(false).unwrap());
    assert_eq!(app.session.project().lane_groups[0].gain, 0.75);
    assert!(app.session.history_step(false).unwrap());
    assert_eq!(app.session.project().lane_groups[0].gain, 1.0);
}

#[test]
fn agent_arrangement_rows_map_group_headers_and_keep_track_numbers() {
    let (ctx, mut app, port) = agent_fixture();
    let reply = agent(
        &ctx,
        &mut app,
        &port,
        &[
            "set_lane_groups",
            r#"groups=[{"name":"Bass","role":"bass","tracks":[1],"collapsed":true}]"#,
        ],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    let state = agent(&ctx, &mut app, &port, &["state"]);
    let arrangement = &state["arrangement"];
    assert_eq!(
        arrangement["rows"][0],
        serde_json::json!({"kind": "group", "group": 1})
    );
    assert!(
        !arrangement["tracks"]
            .as_array()
            .unwrap()
            .contains(&1.into())
    );
    assert_eq!(
        arrangement["rows"].as_array().unwrap().last().unwrap()["kind"],
        "add"
    );
}

#[test]
fn agent_scopes_step_synth_toolbar_controls_with_its_board() {
    let (ctx, mut app, port) = agent_fixture();
    let (_, missing) = missing_fixture();
    app.session = missing.session;
    app.select_clip(1, false);
    app.boards.module = BottomModule::StepSynth;
    let reply = agent(
        &ctx,
        &mut app,
        &port,
        &["ui", "all=true", "window=Step synth"],
    );
    let nodes = reply["nodes"].as_array().unwrap();
    for name in [
        "Notes pane",
        "Step synth help",
        "Import details",
        "Step synth BPM",
    ] {
        assert!(nodes.iter().any(|node| node["label"] == name), "{name}");
    }
    let reply = agent(
        &ctx,
        &mut app,
        &port,
        &["click", "target=Step synth help", "window=Step synth"],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(app.help.step_synth);
    app.help.step_synth = false;
    let reply = agent(
        &ctx,
        &mut app,
        &port,
        &["click", "target=Import details", "window=Step synth"],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(app.sample_import.details_open);
}

#[test]
fn player_reports_the_new_library_before_edit_scans_it() {
    let (ctx, mut app, port) = agent_fixture();
    let root = reserve_settings_folder();
    let folder = root.join("sounds");
    std::fs::create_dir_all(&folder).unwrap();
    app.session = app.session.with_settings_root(root.to_path_buf());
    app.session.enter_player().unwrap();
    app.set_library_one_folder(&folder);
    let reply = agent(&ctx, &mut app, &port, &["libraries"]);
    assert_eq!(reply["folders"], serde_json::json!([folder]));
    let state = agent(&ctx, &mut app, &port, &["state"]);
    assert_eq!(state["song"]["library"]["folders"], reply["folders"]);
    assert!(app.session.wave_scan().is_none());
}

#[test]
fn agent_rejected_library_request_preserves_fallback_tempo() {
    let (context, mut app, port) = agent_fixture();
    let fallback_bpm = app.libraries.fallback_bpm;
    let reply = agent(
        &context,
        &mut app,
        &port,
        &["set_libraries", "folders=[]", "fallback_bpm=160"],
    );
    assert_eq!(reply["ok"], false, "{reply}");
    assert!(app.session.wave_scan().is_none());
    assert_eq!(app.libraries.fallback_bpm, fallback_bpm);
    let reply = agent(&context, &mut app, &port, &["libraries"]);
    assert_eq!(reply["fallback_bpm"], fallback_bpm);
}

#[test]
fn agent_arrangement_requests_obey_blocking_dialogs_and_resume_when_collapsed() {
    let (context, mut app, port) = agent_fixture();
    app.files.pending_action = Some(PendingAction::New);
    let project = app.session.project().clone();
    for words in [
        &["place", "sample=1", "track=3", "bar=1"][..],
        &["move_clips", "clips=[1]", "bars=1"],
        &["delete_clips", "clips=[1]"],
        &["select", "clips=[1]"],
        &["seek", "bar=2"],
        &["set_loop", "first_bar=1", "last_bar=2"],
    ] {
        let reply = agent(&context, &mut app, &port, words);
        assert_eq!(reply["ok"], false, "{words:?}: {reply}");
        assert!(
            reply["error"]
                .as_str()
                .unwrap()
                .contains("Save your changes?"),
            "{reply}"
        );
    }
    assert_eq!(app.session.project(), &project);
    assert_eq!(app.session.cursor_tick(), 0);
    assert!(app.selection.clips.is_empty());
    let reply = agent(
        &context,
        &mut app,
        &port,
        &["click", "target=Collapse Save your changes?"],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    let reply = agent(
        &context,
        &mut app,
        &port,
        &["place", "sample=1", "track=3", "bar=1"],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(app.session.project().clips.len(), project.clips.len() + 1);
}

#[test]
fn agent_move_rejects_combined_tick_overflow_without_changing_the_song() {
    let (context, mut app, port) = agent_fixture();
    let project = app.session.project().clone();
    for (ticks, bars) in [(i64::MAX, 1), (i64::MIN, -1)] {
        let reply = agent(
            &context,
            &mut app,
            &port,
            &[
                "move_clips",
                &format!("clips=[{}]", project.clips[0].id),
                &format!("ticks={ticks}"),
                &format!("bars={bars}"),
            ],
        );
        assert_eq!(reply["ok"], false, "{reply}");
        assert_eq!(app.session.project(), &project);
    }
}

#[test]
fn agent_selects_radio_buttons_and_rejects_clearing_the_active_choice() {
    let (context, mut app, port) = agent_fixture();
    let reply = agent(
        &context,
        &mut app,
        &port,
        &["set", "target=Record on track 2", "value=true"],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(app.recording.track, 1);
    let reply = agent(
        &context,
        &mut app,
        &port,
        &["set", "target=Record on track 2", "value=true"],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    let reply = agent(
        &context,
        &mut app,
        &port,
        &["set", "target=Record on track 1", "value=false"],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    let reply = agent(
        &context,
        &mut app,
        &port,
        &["set", "target=Record on track 2", "value=false"],
    );
    assert_eq!(reply["ok"], false, "{reply}");
    assert_eq!(app.recording.track, 1);
}

#[test]
fn agent_can_set_mixed_clip_reverse_either_way() {
    let (context, mut app, port) = agent_fixture();
    let clip = app.session.project().clips[1].clone();
    app.session
        .edit_discrete(EditCommand::SetClip {
            id: clip.id,
            start_tick: clip.start_tick,
            gain: clip.gain,
            offset_frames: clip.offset_frames,
            length_ticks: clip.length_ticks,
            fades: clip.fades,
            pitch_cents: clip.pitch_cents,
            reverse: true,
        })
        .unwrap();
    let before = app.session.project().clone();
    app.open_inspector();
    app.select_clip(before.clips[0].id, false);
    app.select_clip(clip.id, true);
    let name = "Inspector clip reverse";
    let target = format!("target={name}");

    for (value, reverse) in [("value=false", false), ("value=true", true)] {
        let ui = agent(&context, &mut app, &port, &["ui"]);
        let node = ui["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|node| node["label"] == name)
            .unwrap();
        assert_eq!(node["role"], "checkbox");
        assert!(node.get("checked").is_none(), "{node}");
        assert_eq!(node["description"], "Some selected clips play backwards.");

        let reply = agent(&context, &mut app, &port, &["set", &target, value]);
        assert_eq!(reply["ok"], true, "{reply}");
        assert!(
            app.session
                .project()
                .clips
                .iter()
                .all(|clip| clip.reverse == reverse)
        );
        app.history_step(false);
        assert_eq!(app.session.project(), &before);
    }
}

#[test]
fn agent_operates_windows_sliders_toggles_text_and_combo_boxes_by_name() {
    let (context, mut app, port) = agent_fixture();
    let send = |app: &mut MixJamApp, words: &[&str]| agent(&context, app, &port, words);
    send(&mut app, &["click", "target=Show the Sounds panel"]);

    let reply = send(&mut app, &["ui"]);
    let nodes = reply["nodes"].as_array().unwrap();
    for (label, role) in [
        ("Play / pause (Space)", "button"),
        ("Project BPM", "slider"),
        ("Mixer", "button"),
        ("Zoom", "slider"),
        ("Find a sound", "text_input"),
        ("Library filter", "combo_box"),
        ("Category filter", "combo_box"),
        ("Sort order", "combo_box"),
        ("Recording track", "combo_box"),
        ("Record on track 1", "radio"),
        ("Arrangement lanes", "other"),
        ("Bar ruler", "other"),
        ("warm pulse 2", "button"),
    ] {
        assert!(
            nodes
                .iter()
                .any(|node| node["label"] == label && node["role"] == role),
            "Missing {role} {label}"
        );
    }
    assert!(
        nodes
            .iter()
            .all(|node| node["role"] != "label" && node["enabled"] == true)
    );
    let reply = send(&mut app, &["ui", "all=true", "contains=ui fixture"]);
    assert!(
        reply["nodes"].as_array().unwrap().iter().any(|node| {
            node["role"] == "button" && node["label"] == "Status" && node["text"] == "UI fixture"
        }),
        "{reply}"
    );

    let reply = send(&mut app, &["click", "target=Effects"]);
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(app.effects.open);
    assert_eq!(reply["windows"], serde_json::json!(["Effect Studio"]));
    let reply = send(
        &mut app,
        &["set", "target=Filter", "value=true", "window=Effect Studio"],
    );
    assert_eq!(reply["control"]["checked"], true, "{reply}");
    assert!(app.effects.state.filter.enabled);
    let reply = send(&mut app, &["set", "target=Cutoff", "value=1000"]);
    assert_eq!(reply["control"]["number"], 1000.0, "{reply}");
    assert_eq!(app.effects.state.filter.cutoff_hz, 1000.0);
    let reply = send(&mut app, &["set", "target=Filter", "value=false"]);
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(!app.effects.state.filter.enabled);
    assert_eq!(app.effects.state.filter.cutoff_hz, 1000.0);

    let reply = send(&mut app, &["set", "target=Project BPM", "value=160"]);
    assert_eq!(reply["control"]["number"], 160.0, "{reply}");
    assert_eq!(app.session.project().bpm, 160.0);
    // The tempo slider snaps a value between notches to the nearest one.
    let reply = send(&mut app, &["set", "target=Project BPM", "value=133"]);
    assert_eq!(reply["control"]["number"], 135.0, "{reply}");
    assert_eq!(app.session.project().bpm, 135.0);

    // The tabs, the rail and the Sounds panel actions have distinct names.
    let reply = send(&mut app, &["click", "target=Step synth"]);
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(app.board_shown(BottomModule::StepSynth) && app.sounds.group.is_none());
    // The board scopes its controls as the Step synth window did.
    let reply = send(&mut app, &["ui", "window=Step synth"]);
    assert!(
        reply["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|node| node["label"] == "Step synth BPM"),
        "{reply}"
    );
    let reply = send(&mut app, &["state"]);
    assert!(
        reply["windows"]
            .as_array()
            .unwrap()
            .iter()
            .any(|window| window == "Step synth"),
        "{reply}"
    );
    // The tall board left the Sounds list too little height, so the
    // panel folded; opening it again folds the board instead.
    assert!(!app.sounds_panel_open());
    send(&mut app, &["click", "target=Show the Sounds panel"]);
    assert!(app.sounds_panel_open() && !app.panels.room.boards);
    send(&mut app, &["click", "target=Show Step synth sounds"]);
    assert_eq!(app.sounds.group.as_deref(), Some("Step synth"));
    send(&mut app, &["click", "target=Show All sounds"]);
    let reply = send(&mut app, &["click", "target=Mixer"]);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(app.boards.module, BottomModule::Mixer);
    // A name that several controls contain needs a selector.
    let reply = send(&mut app, &["click", "target=gain"]);
    assert!(
        reply["error"].as_str().unwrap().contains("index="),
        "{reply}"
    );
    send(&mut app, &["select", "sample=1"]);
    send(&mut app, &["click", "target=Stretch"]);
    let reply = send(&mut app, &["set", "target=Target BPM", "value=180"]);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(app.stretch.target_bpm, 180.0);
    let reply = send(&mut app, &["ui", "window=Time Stretcher"]);
    assert!(
        reply["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|node| node["label"] == "Source sound"),
        "{reply}"
    );
    send(&mut app, &["click", "target=Close Time Stretcher"]);
    let reply = send(&mut app, &["set", "target=Track 1 gain", "value=0.5"]);
    assert_eq!(reply["ok"], true, "{reply}");
    assert!((app.session.project().tracks[0].gain - 10.0_f32.powf(0.5 / 20.0)).abs() < 0.000_001);
    assert!(!app.session.project().tracks[0].polarity_inverted);
    send(&mut app, &["click", "target=Undo"]);
    assert_eq!(
        app.session.project().tracks[0].gain,
        Project::default().tracks[0].gain
    );

    // The Step synth board kept its height, so the Sounds panel opens
    // again to search.
    send(&mut app, &["click", "target=Show the Sounds panel"]);
    let reply = send(&mut app, &["set", "target=Find a sound", "value=pulse"]);
    assert_eq!(reply["control"]["text"], "pulse", "{reply}");
    assert_eq!(app.sounds.search, "pulse");
    send(&mut app, &["set", "target=Find a sound", "value="]);
    assert_eq!(app.sounds.search, "");
    // A combo box choice can be named by its distinct word.
    let reply = send(&mut app, &["set", "target=Sort order", "value=BPM"]);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(reply["control"]["text"], "By BPM", "{reply}");
    assert_eq!(app.sounds.sort, PaletteSort::Bpm);

    let reply = send(&mut app, &["click", "target=No such control"]);
    assert_eq!(reply["ok"], false);
    let reply = send(&mut app, &["key", "key=Escape"]);
    assert_eq!(reply["ok"], true, "{reply}");
}

#[test]
fn agent_arranges_clips_by_command_and_by_pointer() {
    let (context, mut app, port) = agent_fixture();
    let send = |app: &mut MixJamApp, words: &[&str]| agent(&context, app, &port, words);

    let reply = send(&mut app, &["samples", "search=PULSE"]);
    assert_eq!(reply["total"], 1, "{reply}");
    assert_eq!(reply["samples"][0]["id"], 1);
    let reply = send(
        &mut app,
        &["place", "sample=warm pulse 2", "track=3", "bar=5"],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    let placed = reply["clips"][0].as_u64().unwrap();
    let clip = app
        .session
        .project()
        .clips
        .iter()
        .find(|clip| clip.id == placed)
        .unwrap();
    assert_eq!((clip.track, clip.start_tick), (2, 4 * TICKS_PER_BAR));
    assert_eq!(app.selection.clips, [placed].into_iter().collect());
    for words in [
        &["place", "sample=1", "track=0", "bar=1"][..],
        &["place", "sample=1", "track=65", "bar=1"],
        &["place", "sample=nothing", "track=1", "bar=1"],
        &["place", "sample=1", "track=3", "bar=5"],
        &["delete_clips", "clips=[999]"],
        &["select", "clips=[999]"],
    ] {
        let reply = send(&mut app, words);
        assert_eq!(reply["ok"], false, "{words:?}: {reply}");
    }
    let count = app.session.project().clips.len();
    let reply = send(
        &mut app,
        &[
            "move_clips",
            &format!("clips=[{placed}]"),
            "tracks=1",
            "bars=2",
            "copy=true",
        ],
    );
    let copy = reply["clips"][0].as_u64().unwrap();
    assert_ne!(copy, placed);
    let clip = app
        .session
        .project()
        .clips
        .iter()
        .find(|clip| clip.id == copy)
        .unwrap();
    assert_eq!((clip.track, clip.start_tick), (3, 6 * TICKS_PER_BAR));
    let reply = send(&mut app, &["delete_clips", &format!("clips=[{copy}]")]);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(app.session.project().clips.len(), count);

    send(&mut app, &["seek", "bar=3"]);
    assert_eq!(app.session.cursor_tick(), 2 * TICKS_PER_BAR);
    send(&mut app, &["set_loop", "first_bar=2", "last_bar=3"]);
    assert_eq!(
        app.session.project().loop_region,
        Some([TICKS_PER_BAR, 3 * TICKS_PER_BAR])
    );
    let state = send(&mut app, &["state"]);
    assert_eq!(state["song"]["loop_bars"], serde_json::json!([2, 3]));
    send(&mut app, &["set_loop"]);
    assert_eq!(app.session.project().loop_region, None);

    // Sections start at bars, and the state lists them in time order.
    let reply = send(
        &mut app,
        &[
            "set_sections",
            r#"sections=[{"bar":1,"name":"Intro"},{"bar":3,"name":"Drift"}]"#,
        ],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(
        app.session.project().sections,
        vec![
            Section {
                start_tick: 0,
                name: "Intro".into()
            },
            Section {
                start_tick: 2 * TICKS_PER_BAR,
                name: "Drift".into()
            },
        ]
    );
    let state = send(&mut app, &["state"]);
    assert_eq!(state["song"]["sections"][1]["name"], "Drift");
    assert_eq!(state["song"]["sections"][1]["bar"], 3.0);
    let reply = send(
        &mut app,
        &[
            "set_sections",
            r#"sections=[{"bar":3,"name":"B"},{"bar":1,"name":"A"}]"#,
        ],
    );
    assert_eq!(reply["ok"], false, "{reply}");
    assert_eq!(app.session.project().sections.len(), 2);
    send(&mut app, &["set_sections", "sections=[]"]);
    assert!(app.session.project().sections.is_empty());

    // The state gives each clip's place in the window for pointer input.
    send(&mut app, &["select"]);
    assert!(app.selection.clips.is_empty() && app.selection.sample.is_none());
    let state = send(&mut app, &["state"]);
    assert_eq!(state["song"]["tracks"].as_array().unwrap().len(), 3);
    assert_eq!(
        state["arrangement"]["tracks"],
        serde_json::json!([1, 2, 3, 4])
    );
    let second = state["song"]["clips"]
        .as_array()
        .unwrap()
        .iter()
        .find(|clip| clip["track"] == 2)
        .unwrap();
    let rect: Vec<f32> = second["rect"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_f64().unwrap() as f32)
        .collect();
    let (x, y) = (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0 + GRIP.y);
    let reply = send(
        &mut app,
        &[
            "pointer",
            "action=click",
            &format!("x={x}"),
            &format!("y={y}"),
        ],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    let id = second["id"].as_u64().unwrap();
    assert_eq!(app.selection.clips, [id].into_iter().collect());
    let state = send(&mut app, &["state"]);
    assert_eq!(
        state["selection"],
        serde_json::json!({"sample": 1, "clips": [id]})
    );
    // Dragging the clip to the Add row and two bars right moves it, as a person's drag does.
    let bar_width = state["arrangement"]["bar_width"].as_f64().unwrap() as f32;
    let row_height = state["arrangement"]["row_height"].as_f64().unwrap() as f32;
    let reply = send(
        &mut app,
        &[
            "pointer",
            "action=drag",
            &format!("x={x}"),
            &format!("y={y}"),
            &format!("to_x={}", x + 2.0 * bar_width),
            &format!("to_y={}", y + 2.0 * row_height),
        ],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    let clip = app
        .session
        .project()
        .clips
        .iter()
        .find(|clip| clip.id == id)
        .unwrap();
    assert_eq!((clip.track, clip.start_tick), (3, 3 * TICKS_PER_BAR));
    let reply = send(&mut app, &["pointer", "action=click", "x=-5", "y=10"]);
    assert_eq!(reply["ok"], false);
}

#[test]
fn agent_types_file_paths_in_the_choose_path_modal_and_resumes_a_pending_save() {
    let (context, mut app, port) = agent_fixture();
    let send = |app: &mut MixJamApp, words: &[&str]| agent(&context, app, &port, words);
    let dir = mixjam_techno::test_folder::TestFolder::new("mixjam-ui-agent");
    app.session = app.session.with_settings_root(dir.join("settings"));

    let reply = send(&mut app, &["click", "target=Export"]);
    assert_eq!(reply["modal"], "Choose path", "{reply}");
    let state = send(&mut app, &["state"]);
    assert_eq!(state["path_prompt"]["kind"], "save_file");
    assert_eq!(
        state["path_prompt"]["extensions"],
        serde_json::json!(["wav"])
    );
    let reply = send(&mut app, &["click", "target=Undo"]);
    assert!(
        reply["error"]
            .as_str()
            .unwrap()
            .contains("Choose path modal"),
        "{reply}"
    );
    let reply = send(&mut app, &["click", "target=Cancel"]);
    assert_eq!(reply["modal"], serde_json::Value::Null, "{reply}");
    assert!(!app.session.is_exporting());

    // An edit, then New: the unsaved-changes modal saves through a typed path.
    send(&mut app, &["place", "sample=1", "track=5", "bar=1"]);
    let reply = send(&mut app, &["click", "target=New"]);
    assert_eq!(reply["modal"], "Save your changes?", "{reply}");
    let reply = send(&mut app, &["click", "target=Save changes"]);
    assert_eq!(reply["modal"], "Choose path", "{reply}");
    send(&mut app, &["set", "target=Path", "value=song"]);
    let reply = send(&mut app, &["click", "target=Confirm path"]);
    assert_eq!(
        reply["modal"], "Choose path",
        "A relative path must be refused: {reply}"
    );
    let reply = send(&mut app, &["ui", "all=true", "contains=full path"]);
    assert!(reply["nodes"].as_array().unwrap().len() >= 2, "{reply}");
    // The extension of the file type is added, as a native dialog adds it.
    let song = dir.join("agent song");
    let reply = send(
        &mut app,
        &["set", "target=Path", &format!("value={}", song.display())],
    );
    assert_eq!(
        reply["control"]["text"],
        song.display().to_string(),
        "{reply}"
    );
    let reply = send(&mut app, &["click", "target=Confirm path"]);
    assert_eq!(reply["ok"], true, "{reply}");
    let song = dir.join("agent song.mixjam");
    assert!(song.is_file(), "{reply}");
    let reply = send(&mut app, &["state"]);
    assert_eq!(reply["modal"], serde_json::Value::Null, "{reply}");
    assert_eq!(reply["status"]["text"], "New mix.");
    assert!(app.session.project().clips.is_empty());

    let reply = send(&mut app, &["click", "target=Open"]);
    assert_eq!(reply["modal"], "Choose path", "{reply}");
    send(
        &mut app,
        &["set", "target=Path", &format!("value={}", song.display())],
    );
    send(&mut app, &["key", "key=Enter"]);
    assert_eq!(app.session.file(), Some(song.as_path()));
    assert_eq!(app.session.project().clips.len(), 3);
}

#[test]
fn agent_refuses_a_screenshot_of_a_minimized_window() {
    let (context, mut app, (port, key)) = agent_fixture();
    let client = std::thread::spawn(move || {
        let mut output = Vec::new();
        let words = ["screenshot", r"path=C:\Temp\window.png"].map(str::to_string);
        mixjam_techno::agent::send(
            port,
            &key,
            [mixjam_techno::agent::request_line(&words)],
            &mut output,
        )
        .unwrap();
        String::from_utf8(output).unwrap()
    });
    // The platform reports a minimized window with each frame's input.
    let started = std::time::Instant::now();
    while !client.is_finished() {
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "The window did not reply."
        );
        let info = egui::ViewportInfo {
            minimized: Some(true),
            ..Default::default()
        };
        let mut input = egui::RawInput {
            viewports: [(egui::ViewportId::ROOT, info)].into_iter().collect(),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 1000.0))),
            ..Default::default()
        };
        app.agent_frame(&context, &mut input);
        let _ = context.run(input, |ctx| app.draw(ctx));
        std::thread::sleep(Duration::from_millis(1));
    }
    let reply: serde_json::Value = serde_json::from_str(&client.join().unwrap()).unwrap();
    assert_eq!(reply["ok"], false, "{reply}");
    assert!(
        reply["error"].as_str().unwrap().contains("minimized"),
        "{reply}"
    );
}

#[test]
fn agent_quit_asks_about_unsaved_work_and_replies_before_the_window_closes() {
    let (context, mut app, port) = agent_fixture();
    let send = |app: &mut MixJamApp, words: &[&str]| agent(&context, app, &port, words);
    send(&mut app, &["place", "sample=1", "track=5", "bar=1"]);
    let reply = send(&mut app, &["quit"]);
    assert_eq!(reply["modal"], "Save your changes?", "{reply}");
    assert!(reply.get("closing").is_none() && !app.files.allow_close);
    // Controls behind the modal stay out of reach, as they are for a pointer.
    let reply = send(&mut app, &["click", "target=Undo"]);
    assert!(
        reply["error"]
            .as_str()
            .unwrap()
            .contains("Save your changes? modal"),
        "{reply}"
    );
    assert!(app.session.unsaved());
    let reply = send(&mut app, &["click", "target=Discard changes"]);
    assert_eq!(reply["closing"], true, "{reply}");
    assert!(app.files.allow_close);
}

#[test]
fn agent_click_moves_keyboard_focus_and_state_names_the_focused_control() {
    let (context, mut app, port) = agent_fixture();
    let send = |app: &mut MixJamApp, words: &[&str]| agent(&context, app, &port, words);
    app.boards.module = BottomModule::StepSynth;
    app.step_synth.state.steps.fill(Step::default());
    let note = "Step 1, +12 semitones";
    let state = send(&mut app, &["state"]);
    assert_eq!(state["focus"], serde_json::Value::Null, "{state}");

    // A click on a cell puts a note and gives the pitch grid the focus. The
    // state names the grid, and `ui` names it too.
    let reply = send(&mut app, &["click", &format!("target={note}")]);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(app.step_synth.state.steps[0], Step::note(12));
    let state = send(&mut app, &["state"]);
    assert_eq!(
        state["focus"]["label"], "Pitch grid: step 1, +12 semitones",
        "{state}"
    );
    let ui = send(&mut app, &["ui", "all=true", "window=Step synth"]);
    assert_eq!(ui["focus"], state["focus"], "{ui}");

    // With the focus in the board, Ctrl+Z undoes the board.
    send(&mut app, &["key", "key=Z", "modifiers=[\"ctrl\"]"]);
    assert_eq!(app.step_synth.state.steps[0], Step::default());

    // A click on a control outside the board takes the focus, as a click of
    // a person does, so Ctrl+Z then acts on the song and not on the board.
    send(&mut app, &["click", &format!("target={note}")]);
    assert_eq!(app.step_synth.state.steps[0], Step::note(12));
    let reply = send(&mut app, &["click", "target=Follow"]);
    assert_eq!(reply["ok"], true, "{reply}");
    let state = send(&mut app, &["state"]);
    assert_eq!(state["focus"], serde_json::Value::Null, "{state}");
    send(&mut app, &["key", "key=Z", "modifiers=[\"ctrl\"]"]);
    assert_eq!(
        app.step_synth.state.steps[0],
        Step::note(12),
        "Ctrl+Z after a click elsewhere must not undo the board."
    );

    // A click on the control that has the focus keeps it.
    send(&mut app, &["click", &format!("target={note}")]);
    let state = send(&mut app, &["state"]);
    assert_eq!(
        state["focus"]["label"], "Pitch grid: step 1, +12 semitones",
        "{state}"
    );
}

#[test]
fn agent_state_gives_the_step_synth_octave_notes_and_mixed_lanes() {
    let (context, mut app, port) = agent_fixture();
    let send = |app: &mut MixJamApp, words: &[&str]| agent(&context, app, &port, words);
    app.boards.module = BottomModule::StepSynth;
    let steps = &mut app.step_synth.state.steps;
    steps.fill(Step::default());
    for (index, step) in steps[2..6].iter_mut().enumerate() {
        *step = Step {
            accent: index == 1,
            ..Step::note(-1)
        };
    }
    app.step_synth.grid.selection = Some((2, 5));
    send(&mut app, &["state"]);
    let state = send(&mut app, &["state"]);
    let board = &state["step_synth"];
    assert_eq!(board["source_mode"], "sample");
    assert!(board["pattern"].get("source_mode").is_none());
    assert_eq!(board["preset"], "Clean Sample");
    assert_eq!(board["value_lane"], "Velocity");
    assert_eq!(board["tools_open"], false);
    assert_eq!(board.get("drums"), Some(&serde_json::Value::Null));
    assert_eq!(board["octave"], 0, "{board}");
    assert_eq!(
        board["mixed_lanes"],
        serde_json::json!(["Accent"]),
        "{board}"
    );
    // -1 semitone is G#, the note below the source pitch A.
    assert_eq!(board["notes"][0]["note"], "G#", "{board}");
    assert_eq!(board["notes"][0]["pitch"], -1, "{board}");
    assert!(
        state["windows"]
            .as_array()
            .unwrap()
            .contains(&"Step synth".into()),
        "The shown board is a window named Step synth: {state}"
    );

    // The lane control says it too. The dot has no control of its own.
    let ui = send(&mut app, &["ui", "all=true", "contains=Accent lane"]);
    let nodes = ui["nodes"].as_array().unwrap();
    assert_eq!(nodes.len(), 1, "{ui}");
    assert!(
        nodes[0]["description"]
            .as_str()
            .unwrap()
            .starts_with("Mixed"),
        "{ui}"
    );
    let ui = send(&mut app, &["ui", "all=true", "contains=Slide lane"]);
    assert_eq!(ui["nodes"][0].get("description"), None, "{ui}");
    app.step_synth.grid.selection = Some((2, 2));
    send(&mut app, &["state"]);
    let state = send(&mut app, &["state"]);
    assert_eq!(
        state["step_synth"]["mixed_lanes"],
        serde_json::json!([]),
        "One selected note has nothing to differ from."
    );

    // The octave keys change the octave in view.
    send(&mut app, &["click", "target=Step 3, -1 semitone"]);
    send(&mut app, &["key", "key=PageUp"]);
    let state = send(&mut app, &["state"]);
    assert_eq!(state["step_synth"]["octave"], 1, "{state}");
    send(&mut app, &["key", "key=PageDown"]);
    send(&mut app, &["key", "key=PageDown"]);
    let state = send(&mut app, &["state"]);
    assert_eq!(state["step_synth"]["octave"], -1, "{state}");
}

#[test]
fn agent_step_synth_reports_stored_hits_and_only_the_active_grid() {
    use mixjam_techno::application::pattern::SourceMode;
    use serde_json::json;

    let (ctx, mut app, port) = agent_fixture();
    app.boards.module = BottomModule::StepSynth;
    let board = &mut app.step_synth;
    board.state.set_source_mode(SourceMode::Drums);
    board.state.length = 12;
    board.state.steps[0] = Step::note(4);
    board.grid.drum_voice = 1;
    board.grid.selection = Some((0, 3));
    let kit = board.state.active_drums_mut().unwrap();
    kit.filter_mod[3] = 50;
    let snare = &mut kit.voices[1];
    snare.cycle_length = Some(3);
    snare.mute = true;
    snare.steps[0].trigger = true;
    snare.steps[0].probability = 0;
    snare.steps[1].trigger = true;
    snare.steps[63].trigger = true;

    let send = |app: &mut MixJamApp, words: &[&str]| agent(&ctx, app, &port, words);
    let reply = send(&mut app, &["state"]);
    let view = &reply["step_synth"];
    assert_eq!(view["source_mode"], "drums");
    assert_eq!(view["selection"], json!([1, 4]));
    assert_eq!(view["mixed_lanes"], json!(["Probability", "Filter mod"]));
    assert_eq!(view["notes"], json!([]));
    assert_eq!(view["pattern"]["steps"][0]["trig"]["note"], 4);
    let drums = &view["drums"];
    assert_eq!(drums["kit"], "Tin Soldier");
    assert_eq!(drums["voice"], 2);
    assert_eq!(drums["voice_name"], "Snare");
    assert_eq!(drums["rows"][0]["cycle_length"], 12);
    assert_eq!(
        drums["rows"][1],
        json!({
            "name": "Snare", "cycle_length": 3, "triggers": [1, 2, 64]
        })
    );

    let change = send(
        &mut app,
        &["click", "target=Source mode Synth", "window=Step synth"],
    );
    assert_eq!(change["ok"], true, "{change}");
    let reply = send(&mut app, &["state"]);
    let synth = &reply["step_synth"];
    assert_eq!(synth["source_mode"], "synth");
    assert_eq!(synth["notes"][0]["pitch"], 4);
    assert_eq!(synth.get("drums"), Some(&serde_json::Value::Null));
    assert_eq!(synth["pattern"]["drums"], view["pattern"]["drums"]);
}

fn step_synth_agent() -> impl FnMut(&[&str]) -> serde_json::Value {
    let (ctx, mut app, port) = agent_fixture();
    app.boards.module = BottomModule::StepSynth;
    ctx.enable_accesskit();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    move |words: &[&str]| {
        let reply = agent(&ctx, &mut app, &port, words);
        assert_eq!(reply["ok"], true, "{words:?} {reply}");
        reply
    }
}

#[test]
fn agent_step_synth_preset_follows_the_sound_across_modes_and_custom_edits() {
    let mut send = step_synth_agent();
    let scope = "window=Step synth";
    let preset = "target=Step synth preset";
    send(&["set", preset, "value=Dual Acid Squelch", scope]);
    let synth = send(&["state"]);
    assert_eq!(synth["step_synth"]["source_mode"], "synth");
    assert_eq!(synth["step_synth"]["preset"], "Dual Acid Squelch");

    send(&["set", preset, "value=Ghost Crushed Kit", scope]);
    let drums = send(&["state"]);
    assert_eq!(drums["step_synth"]["preset"], "Ghost Crushed Kit");
    assert_eq!(drums["step_synth"]["drums"]["kit"], "Gray Ghost");
    send(&["set", "target=Kit level", "value=31", scope]);
    let custom = send(&["state"]);
    assert_eq!(
        custom["step_synth"].get("preset"),
        Some(&serde_json::Value::Null)
    );
    assert_eq!(custom["step_synth"]["drums"], drums["step_synth"]["drums"]);
}

#[test]
fn agent_edits_one_drum_voice_through_the_value_lane_and_pattern_tools() {
    use serde_json::json;

    let mut send = step_synth_agent();
    let scope = "window=Step synth";
    send(&["click", "target=Source mode Drums", scope]);
    send(&["set", "target=Drum kit", "value=Dusty Mosaic", scope]);
    send(&["click", "target=Snare, step 1", scope]);
    send(&["set", "target=Value lane", "value=Micro-timing", scope]);
    send(&["set", "target=Micro-timing, step 1", "value=-11", scope]);
    let edited = send(&["state"]);
    let view = &edited["step_synth"];
    assert_eq!(view["drums"]["kit"], "Dusty Mosaic");
    assert_eq!(view["drums"]["voice_name"], "Snare");
    assert_eq!(view["value_lane"], "Micro-timing");
    let snare = &view["pattern"]["drums"]["voices"][1];
    assert_eq!(snare["steps"][0]["micro_timing"], -11);

    send(&["click", "target=Pattern tools", scope]);
    assert_eq!(send(&["state"])["step_synth"]["tools_open"], true);
    send(&["click", "target=Vary expression", scope]);
    send(&["click", "target=Cancel pattern tools", scope]);
    assert_eq!(send(&["state"])["step_synth"], *view);

    send(&["click", "target=Pattern tools", scope]);
    send(&["click", "target=Shift right", scope]);
    let shifted = send(&["state"]);
    let rows = &shifted["step_synth"]["drums"]["rows"];
    assert_eq!(rows[1]["triggers"], json!([2]));
    send(&["click", "target=Pattern tools", scope]);
    send(&["set", "target=Euclidean pulses", "value=2", scope]);
    send(&["click", "target=Apply pattern", scope]);
    let applied = send(&["state"]);
    let rows = &applied["step_synth"]["drums"]["rows"];
    assert_eq!(applied["step_synth"]["tools_open"], false);
    assert_eq!(rows[0]["triggers"], json!([]));
    assert_eq!(rows[1]["triggers"], json!([1, 9]));
}

#[test]
fn agent_pitch_cells_describe_their_note_and_scale_without_a_new_name() {
    let (context, mut app, port) = agent_fixture();
    let send = |app: &mut MixJamApp, words: &[&str]| agent(&context, app, &port, words);
    app.boards.module = BottomModule::StepSynth;
    app.step_synth.state.root = 0;
    app.step_synth.state.scale = mixjam_techno::synth::edit::Scale::Minor;
    send(&mut app, &["state"]);
    send(&mut app, &["state"]);
    let cell = |app: &mut MixJamApp, name: &str| {
        let ui = send(app, &["ui", "all=true", &format!("contains={name}")]);
        let found: Vec<_> = ui["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|node| node["label"] == name)
            .cloned()
            .collect();
        assert_eq!(found.len(), 1, "{name}: {ui}");
        found[0]["description"].clone()
    };
    // The name still gives the semitones only; the description has the rest.
    for (name, description) in [
        ("Step 1, +12 semitones", "Note A, in scale."),
        ("Step 1, +1 semitone", "Note A#, not in scale."),
        ("Step 1, -1 semitone", "Note G#, not in scale."),
        ("Step 16, -12 semitones", "Note A, in scale."),
        ("Step 4, +3 semitones", "Note C, in scale."),
    ] {
        assert_eq!(cell(&mut app, name), description, "{name}");
    }
    // The root moves the scale: with root C, A is out of the minor scale.
    app.step_synth.state.root = 3;
    send(&mut app, &["state"]);
    assert_eq!(
        cell(&mut app, "Step 1, +12 semitones"),
        "Note A, not in scale."
    );
    app.step_synth
        .state
        .set_source_mode(mixjam_techno::application::pattern::SourceMode::Synth);
    app.step_synth.state.root = 0;
    send(&mut app, &["state"]);
    assert_eq!(
        cell(&mut app, "Step 1, +0 semitones"),
        "Relative note A, in scale. Sounds C2."
    );
    assert_eq!(
        cell(&mut app, "Pitch grid: step 1, +0 semitones"),
        "Relative note A, in scale. Sounds C2."
    );
    assert_eq!(
        cell(&mut app, "Step 1, -1 semitone"),
        "Relative note G#, not in scale. Sounds B1."
    );
    app.step_synth.state.osc_octave = 1;
    send(&mut app, &["state"]);
    assert_eq!(
        cell(&mut app, "Step 1, +3 semitones"),
        "Relative note C, in scale. Sounds D#3."
    );
}

#[test]
fn agent_state_gives_the_inline_error_of_the_choose_path_modal() {
    let (context, mut app, port) = agent_fixture();
    let send = |app: &mut MixJamApp, words: &[&str]| agent(&context, app, &port, words);
    let reply = send(&mut app, &["click", "target=Open"]);
    assert_eq!(reply["modal"], "Choose path", "{reply}");
    let state = send(&mut app, &["state"]);
    assert_eq!(state["path_prompt"]["error"], serde_json::Value::Null);
    let missing = std::env::temp_dir().join("mixjam-no-such-file.mixjam");
    send(
        &mut app,
        &[
            "set",
            "target=Path",
            &format!("value={}", missing.display()),
        ],
    );
    let reply = send(&mut app, &["click", "target=Confirm path"]);
    assert_eq!(reply["modal"], "Choose path", "{reply}");
    let state = send(&mut app, &["state"]);
    assert_eq!(
        state["path_prompt"]["error"], "That file does not exist.",
        "{state}"
    );
    send(&mut app, &["set", "target=Path", "value=song.mixjam"]);
    send(&mut app, &["click", "target=Confirm path"]);
    let state = send(&mut app, &["state"]);
    assert!(
        state["path_prompt"]["error"]
            .as_str()
            .unwrap()
            .starts_with("Enter a full path"),
        "{state}"
    );
    // Cancel closes the modal and its error with it.
    send(&mut app, &["click", "target=Cancel"]);
    let state = send(&mut app, &["state"]);
    assert_eq!(state["path_prompt"], serde_json::Value::Null, "{state}");
}
