//! The Visualizer window beside the main window: its shortcut, what it keeps in the
//! options, and the agent requests that act on it.

use super::*;
use mixjam_techno::application::options::{VisualizerMode, VisualizerOptions};
use std::sync::MutexGuard;

/// The Visualizer stays a window of its own, as the platform keeps it, so its
/// content does not run in the main window's frames.
fn separate_windows(ctx: &egui::Context) {
    ctx.set_embed_viewports(false);
}

fn shared(app: &MixJamApp) -> MutexGuard<'_, visualizer::VisualizerShared> {
    app.visualizer.shared.lock().unwrap()
}

fn stored(app: &MixJamApp) -> &VisualizerOptions {
    &app.session.options().visualizer
}

/// Change the options as the window's controls do.
fn edit(app: &MixJamApp, change: impl FnOnce(&mut VisualizerOptions)) {
    let mut shared = shared(app);
    change(&mut shared.options);
    shared.options_dirty = true;
}

#[test]
fn player_keeps_the_same_analyzer_after_the_full_visualizer_closes() {
    let (ctx, mut app, _root) = isolated_fixture();
    separate_windows(&ctx);
    app.session.enter_player().unwrap();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let worker = app.session.visualizer_live_snapshot().unwrap();
    assert!(!app.visualizer.open);
    click_named(&ctx, &mut app, "Visualizer");
    assert!(app.visualizer.open);
    click_named(&ctx, &mut app, "Visualizer");
    assert!(!app.visualizer.open);
    assert!(Arc::ptr_eq(
        &worker,
        &app.session.visualizer_live_snapshot().unwrap()
    ));
    click_named(&ctx, &mut app, "Edit");
    assert!(app.session.visualizer_live_snapshot().is_none());
}

#[test]
fn f9_opens_and_closes_the_visualizer() {
    let (ctx, mut app) = fixture();
    separate_windows(&ctx);
    press(&ctx, &mut app, egui::Key::F9, egui::Modifiers::NONE);
    assert!(app.visualizer.open);
    assert!(shared(&app).open);
    assert_eq!(shared(&app).pending_fullscreen, None);
    // The key was held: egui reports the next press as a repeat.
    press(&ctx, &mut app, egui::Key::F9, egui::Modifiers::NONE);
    assert!(app.visualizer.open);
    let release = egui::Event::Key {
        key: egui::Key::F9,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    frame(&ctx, &mut app, vec![release], egui::Modifiers::NONE);
    press(&ctx, &mut app, egui::Key::F9, egui::Modifiers::NONE);
    assert!(!app.visualizer.open);
    assert!(!shared(&app).open);
}

#[test]
fn a_close_keeps_the_windows_last_edits_and_its_place() {
    type Close = fn(&egui::Context, &mut MixJamApp);
    let button: Close = |ctx, app| {
        shared(app).request_close = true;
        frame(ctx, app, vec![], egui::Modifiers::NONE);
    };
    let command: Close = |ctx, app| app.toggle_visualizer_window(ctx);
    let exit: Close = |_, app| eframe::App::on_exit(app, None);
    let place = [12.0, 34.0, 900.0, 600.0];
    for close in [button, command, exit] {
        let (ctx, mut app, root) = isolated_fixture();
        separate_windows(&ctx);
        app.toggle_visualizer_window(&ctx);
        edit(&app, |options| options.mode = VisualizerMode::Party);
        shared(&app).window_rect = Some(place);
        close(&ctx, &mut app);
        assert_eq!(stored(&app).mode, VisualizerMode::Party);
        assert_eq!(stored(&app).window_rect, Some(place));
        // They are on the disk, not only in memory.
        let text = std::fs::read_to_string(root.join("options.json")).unwrap();
        let saved: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(saved["visualizer"]["mode"], "party");
        assert_eq!(saved["visualizer"]["windowRect"][2], 900.0);
    }
}

#[test]
fn an_open_request_keeps_the_edits_that_the_window_has_not_sent() {
    let (ctx, mut app) = fixture();
    separate_windows(&ctx);
    app.toggle_visualizer_window(&ctx);
    edit(&app, |options| options.mode = VisualizerMode::Sample);
    app.open_visualizer_window(&ctx, None, None, Some(5))
        .unwrap();
    assert_eq!(stored(&app).mode, VisualizerMode::Sample);
    assert_eq!(stored(&app).party_preset, 5);
    let shown = shared(&app).options.clone();
    assert_eq!(&shown, stored(&app), "the window shows both changes");
    assert_eq!(shared(&app).pending_fullscreen, None);
    app.open_visualizer_window(&ctx, None, Some(true), None)
        .unwrap();
    assert_eq!(shared(&app).pending_fullscreen, Some(true));
    assert_eq!(stored(&app).party_preset, 5);
}

#[test]
fn each_window_starts_without_the_last_windows_requests() {
    let (ctx, mut app) = fixture();
    separate_windows(&ctx);
    app.toggle_visualizer_window(&ctx);
    let first = app.visualizer.generation;
    {
        let mut shared = shared(&app);
        shared.pending_screenshot = true;
        shared.pending_fullscreen = Some(true);
        shared.window_rect = Some([1.0, 2.0, 700.0, 500.0]);
    }
    app.toggle_visualizer_window(&ctx);
    app.toggle_visualizer_window(&ctx);
    assert_ne!(app.visualizer.generation, first);
    let shared = shared(&app);
    assert!(!shared.pending_screenshot);
    assert_eq!(shared.pending_fullscreen, None);
    assert_eq!(shared.window_rect, None);
}

#[test]
fn analyzer_has_the_metadata_needed_for_an_immediate_party_switch() {
    let (ctx, mut app, _root) = isolated_fixture();
    let sections = vec![mixjam_techno::application::Section {
        start_tick: 0,
        name: "Desert Sunset Drive".into(),
    }];
    app.session
        .edit(mixjam_techno::application::EditCommand::SetSections(
            sections.clone(),
        ))
        .unwrap();
    app.open_visualizer_window(&ctx, Some(VisualizerMode::Analyzer), None, None)
        .unwrap();
    assert_eq!(&*shared(&app).sample_map.sections, sections);
}

#[test]
fn a_settled_place_goes_into_the_options_without_a_close() {
    let (ctx, mut app) = fixture();
    separate_windows(&ctx);
    app.toggle_visualizer_window(&ctx);
    let place = [40.0, 60.0, 900.0, 600.0];
    shared(&app).window_rect = Some(place);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(stored(&app).window_rect, None, "the window still moves");
    std::thread::sleep(Duration::from_millis(450));
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(stored(&app).window_rect, Some(place));
}

#[test]
fn agent_visualizer_takes_each_preset_and_names_the_range() {
    let (ctx, mut app, port) = agent_fixture();
    let settings = reserve_settings_folder();
    app.session = app.session.with_settings_root(settings.to_path_buf());
    separate_windows(&ctx);
    let count = mixjam_techno::application::options::VISUALIZER_PRESETS;
    let last = count - 1;
    for preset in 0..count {
        let reply = agent(
            &ctx,
            &mut app,
            &port,
            &["visualizer", "mode=party", &format!("preset={preset}")],
        );
        assert_eq!(reply["ok"], true, "{reply}");
        assert_eq!(stored(&app).party_preset, preset);
    }
    assert!(app.visualizer.open);
    assert_eq!(stored(&app).mode, VisualizerMode::Party);
    assert_eq!(stored(&app).party_preset, last);
    let reply = agent(
        &ctx,
        &mut app,
        &port,
        &["visualizer", &format!("preset={count}")],
    );
    assert_eq!(reply["ok"], false, "{reply}");
    assert!(
        reply["error"]
            .as_str()
            .unwrap()
            .contains(&format!("0 through {last}")),
        "{reply}"
    );
    assert_eq!(stored(&app).party_preset, last);
    let reply = agent(&ctx, &mut app, &port, &["visualizer", "action=close"]);
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(!app.visualizer.open);
}

#[test]
fn agent_rejects_an_unavailable_scene_without_changing_the_window() {
    let (ctx, mut app, port) = agent_fixture();
    let settings = reserve_settings_folder();
    app.session = app.session.with_settings_root(settings.to_path_buf());
    separate_windows(&ctx);
    app.open_visualizer_window(&ctx, Some(VisualizerMode::Party), None, Some(0))
        .unwrap();
    shared(&app).unavailable_scenes = 1 << 8;
    let before = stored(&app).clone();
    let reply = agent(
        &ctx,
        &mut app,
        &port,
        &["visualizer", "mode=sample", "preset=8"],
    );
    assert_eq!(reply["ok"], false, "{reply}");
    assert!(reply["error"].as_str().unwrap().contains("backdrop pack"));
    assert_eq!(stored(&app), &before);
}

#[test]
fn agent_video_export_rejects_conflicting_scene_filters_before_preparation() {
    let (ctx, mut app, port) = agent_fixture();
    let settings = reserve_settings_folder();
    app.session = app.session.with_settings_root(settings.to_path_buf());
    let output = settings.join("export.mp4");
    let path = format!("path={}", output.display());
    let count = mixjam_techno::application::options::VISUALIZER_PRESETS;
    let last = count - 1;
    let all_scenes = format!(
        "[{}]",
        (0..count)
            .map(|id| id.to_string())
            .collect::<Vec<_>>()
            .join(",")
    );
    let out_of_range = format!("[{count}]");
    let range_msg = format!("Use 0 through {last}");
    for (exclude, message) in [
        (
            "[0,1,2,3,4,10,11,12,13,54,55,56,57,58,59,61,62,63,65,67,68,70,71,73,75,93,95,97,98,99,102,104]",
            "Keep at least one tunnel scene",
        ),
        (all_scenes.as_str(), "Keep at least one Abstract & 3D scene"),
        ("[8]", "Starting preset 8 is excluded"),
        (out_of_range.as_str(), range_msg.as_str()),
    ] {
        let reply = agent(
            &ctx,
            &mut app,
            &port,
            &[
                "export_video",
                &path,
                "width=0",
                "preset=8",
                &format!("exclude={exclude}"),
            ],
        );
        assert_eq!(reply["ok"], false, "{reply}");
        assert!(
            reply["error"].as_str().unwrap().contains(message),
            "{reply}"
        );
        assert!(!app.is_video_exporting());
    }
}

#[test]
fn a_minimized_visualizer_gives_no_screenshot() {
    let (ctx, mut app) = fixture();
    separate_windows(&ctx);
    let blocker = |app: &mut MixJamApp, minimized| {
        let id = visualizer::visualizer_viewport_id(app.visualizer.generation);
        let info = egui::ViewportInfo {
            minimized: Some(minimized),
            ..Default::default()
        };
        let input = egui::RawInput {
            viewports: [(egui::ViewportId::ROOT, Default::default()), (id, info)]
                .into_iter()
                .collect(),
            ..Default::default()
        };
        let mut found = None;
        let _ = ctx.run(input, |ctx| found = app.visualizer_screenshot_blocker(ctx));
        found
    };
    assert!(blocker(&mut app, false).unwrap().contains("not open"));
    app.toggle_visualizer_window(&ctx);
    assert_eq!(blocker(&mut app, false), None);
    assert!(blocker(&mut app, true).unwrap().contains("minimized"));
}

/// A main window that waits gets one frame's time, and a minimized one, which
/// never draws, does not cost a frame again and again.
#[test]
fn the_window_leaves_out_a_frame_for_a_waiting_main_window() {
    use visualizer::main_window_waits as waits;
    let start = std::time::Instant::now();
    let at = |ms| start + std::time::Duration::from_millis(ms);
    assert!(!waits(None, None, at(5000)));
    assert!(!waits(Some(at(0)), None, at(60)));
    assert!(waits(Some(at(0)), None, at(130)));
    assert!(!waits(Some(at(0)), Some(at(130)), at(300)));
    assert!(waits(Some(at(0)), Some(at(130)), at(2200)));
    assert!(waits(Some(at(150)), Some(at(130)), at(300)));
}

#[test]
fn visualizer_frames_keep_their_rate_and_cadence() {
    use mixjam_techno::application::options::VisualizerFrameRate;
    use std::time::{Duration, Instant};
    let thirty = Duration::from_secs_f32(1.0 / 30.0);
    let sixty = Duration::from_secs_f32(1.0 / 60.0);
    assert_eq!(
        visualizer::frame_interval(VisualizerFrameRate::Fps60, false),
        sixty
    );
    assert_eq!(
        visualizer::frame_interval(VisualizerFrameRate::Fps30, false),
        thirty
    );
    // The reduced meter rate holds the window at 30 FPS at most.
    assert_eq!(
        visualizer::frame_interval(VisualizerFrameRate::Fps60, true),
        thirty
    );

    let gap = Duration::from_millis(16);
    let ms = Duration::from_millis;
    let start = Instant::now();
    let due = visualizer::next_frame_due(None, start, gap);
    assert_eq!(due, start + gap);
    // A frame on time, or a little early or late, keeps the cadence's phase.
    assert_eq!(
        visualizer::next_frame_due(Some(due), due + ms(5), gap),
        due + gap
    );
    assert_eq!(
        visualizer::next_frame_due(Some(due), due.checked_sub(ms(1)).unwrap(), gap),
        due + gap
    );
    // A frame for input between two due ones keeps the due one.
    assert_eq!(
        visualizer::next_frame_due(Some(due), start + ms(4), gap),
        due
    );
    // A frame late by more than a frame starts the cadence again.
    let late = due + ms(40);
    assert_eq!(visualizer::next_frame_due(Some(due), late, gap), late + gap);
    // A shorter gap does not wait for the due frame of a longer one.
    let idle = start + ms(250);
    assert_eq!(
        visualizer::next_frame_due(Some(idle), start, gap),
        start + gap
    );
}

#[test]
fn agent_inspects_and_operates_visualizer_viewport_controls() {
    use mixjam_techno::application::options::{PartyCadence, PartyVoyage};
    let (ctx, mut app, port) = agent_fixture();
    let settings = reserve_settings_folder();
    app.session = app.session.with_settings_root(settings.to_path_buf());
    separate_windows(&ctx);
    app.toggle_visualizer_window(&ctx);
    edit(&app, |o| {
        o.mode = VisualizerMode::Party;
        o.party_auto_advance = true;
        o.party_voyage = PartyVoyage::Semantic;
    });
    let vp_id = visualizer::visualizer_viewport_id(app.visualizer.generation);
    let run_dual = |app: &mut MixJamApp, args: &[&str]| {
        visualizer_request(&port, args, || {
            step_root_and_visualizer(&ctx, app, vp_id);
        })
    };

    // Prime both viewport trees.
    for _ in 0..3 {
        step_root_and_visualizer(&ctx, &mut app, vp_id);
    }

    let ui = run_dual(&mut app, &["ui", "window=Visualizer"]);
    assert_eq!(ui["ok"], true, "{ui}");
    let labels: Vec<&str> = ui["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|n| n["label"].as_str())
        .collect();
    for expected in [
        "1 Analyzer",
        "2 Sample",
        "3 Party",
        "Scene",
        "Previous scene",
        "Next scene",
        "Auto-advance",
        "Advance timing",
        "Voyage",
        "Export MP4…",
    ] {
        assert!(
            labels.contains(&expected),
            "Visualizer ui missing {expected:?}: {labels:?}"
        );
    }

    let timing = run_dual(
        &mut app,
        &[
            "set",
            "window=Visualizer",
            "target=Advance timing",
            "value=Semantic",
        ],
    );
    assert_eq!(timing["ok"], true, "{timing}");
    assert_eq!(
        stored(&app).party_auto_advance_cadence(),
        PartyCadence::Semantic
    );
    assert_eq!(stored(&app).party_voyage, PartyVoyage::Semantic);

    let clicked = run_dual(
        &mut app,
        &["click", "window=Visualizer", "target=Export MP4…"],
    );
    assert_eq!(clicked["ok"], true, "{clicked}");
    assert!(app.visualizer.export_dialog.open);
    assert!(
        clicked["windows"]
            .as_array()
            .is_some_and(|w| w.iter().any(|name| name == "Export MP4")),
        "{clicked}"
    );

    let set_voyage = run_dual(
        &mut app,
        &[
            "set",
            "window=Visualizer",
            "target=Voyage",
            "value=Wild Earth",
        ],
    );
    assert_eq!(set_voyage["ok"], true, "{set_voyage}");
    assert_eq!(
        app.session.options().visualizer.party_voyage,
        PartyVoyage::WildEarth
    );

    assert_eq!(
        stored(&app).party_auto_advance_cadence(),
        PartyCadence::Semantic
    );
    // The scroll test needs a known scene, independent of the director's opening.
    let positioned = run_dual(
        &mut app,
        &["set", "window=Visualizer", "target=Scene", "value=Aurora"],
    );
    assert_eq!(positioned["ok"], true, "{positioned}");
    assert_eq!(stored(&app).party_preset, 6);
    let opened = run_dual(&mut app, &["click", "window=Visualizer", "target=Scene"]);
    assert_eq!(opened["ok"], true, "{opened}");
    let clipped = run_dual(
        &mut app,
        &[
            "click",
            "window=Visualizer",
            "target=Ink Flow",
            "pointer=true",
        ],
    );
    assert_eq!(clipped["ok"], false, "{clipped}");
    assert!(clipped["error"].as_str().unwrap().contains("out of view"));
    let visible = run_dual(
        &mut app,
        &[
            "click",
            "window=Visualizer",
            "target=Aurora Inlet",
            "pointer=true",
        ],
    );
    assert_eq!(visible["ok"], true, "{visible}");
    assert_eq!(stored(&app).party_preset, 87);
}

fn visualizer_request(
    port: &(u16, String),
    args: &[&str],
    mut step: impl FnMut(),
) -> serde_json::Value {
    let (port, key) = port.clone();
    let owned: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
    let client = std::thread::spawn(move || {
        let mut output = Vec::new();
        mixjam_techno::agent::send(
            port,
            &key,
            [mixjam_techno::agent::request_line(&owned)],
            &mut output,
        )
        .unwrap();
        serde_json::from_slice::<serde_json::Value>(&output).unwrap()
    });
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while !client.is_finished() {
        assert!(
            std::time::Instant::now() < deadline,
            "agent {args:?} timed out"
        );
        step();
        std::thread::sleep(Duration::from_millis(2));
    }
    client.join().unwrap()
}

fn step_root_and_visualizer(
    ctx: &egui::Context,
    app: &mut MixJamApp,
    vp_id: egui::ViewportId,
) -> bool {
    let mut root_input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 1000.0))),
        ..Default::default()
    };
    root_input.viewports.insert(vp_id, Default::default());
    app.agent_frame(ctx, &mut root_input);
    let output = ctx.run(root_input, |ctx| app.draw(ctx));
    let Some(child) = output.viewport_output.get(&vp_id) else {
        return false;
    };
    let draw = child.viewport_ui_cb.as_ref().unwrap();
    let mut vp_input = egui::RawInput {
        viewport_id: vp_id,
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1120.0, 680.0))),
        ..Default::default()
    };
    vp_input
        .viewports
        .insert(vp_id, egui::ViewportInfo::default());
    app.agent_frame(ctx, &mut vp_input);
    let sent_input = !vp_input.events.is_empty();
    let _ = ctx.run(vp_input, |vp_ctx| draw(vp_ctx));
    sent_input
}

#[test]
fn visualizer_request_fails_when_the_window_closes_or_a_modal_interrupts_a_pick() {
    for close in [false, true] {
        let (ctx, mut app, port) = agent_fixture();
        let settings = reserve_settings_folder();
        app.session = app.session.with_settings_root(settings.to_path_buf());
        separate_windows(&ctx);
        app.open_visualizer_window(&ctx, Some(VisualizerMode::Party), None, Some(0))
            .unwrap();
        let id = visualizer::visualizer_viewport_id(app.visualizer.generation);
        for _ in 0..3 {
            step_root_and_visualizer(&ctx, &mut app, id);
        }
        let mut interrupted = false;
        let reply = visualizer_request(
            &port,
            &["set", "window=Visualizer", "target=Scene", "value=Ink Flow"],
            || {
                if step_root_and_visualizer(&ctx, &mut app, id) && !interrupted {
                    interrupted = true;
                    if close {
                        app.close_visualizer_window();
                    } else {
                        app.commands = Some(Default::default());
                    }
                }
            },
        );
        assert!(interrupted);
        assert_eq!(reply["ok"], false, "closed={close}: {reply}");
        assert_eq!(stored(&app).party_preset, 0);
        let reason = if close { "closed" } else { "All commands" };
        assert!(reply["error"].as_str().unwrap().contains(reason), "{reply}");
        if !close {
            let state = visualizer_request(&port, &["state"], || {
                step_root_and_visualizer(&ctx, &mut app, id);
            });
            assert_eq!(state["focus"]["label"], "Find a command");
        }
    }
}

#[test]
fn a_minimized_visualizer_does_not_hold_the_agent_queue() {
    let (ctx, mut app, port) = agent_fixture();
    separate_windows(&ctx);
    app.toggle_visualizer_window(&ctx);
    let id = visualizer::visualizer_viewport_id(app.visualizer.generation);
    for _ in 0..3 {
        step_root_and_visualizer(&ctx, &mut app, id);
    }
    let reply = visualizer_request(
        &port,
        &["click", "window=Visualizer", "target=Export MP4…"],
        || {
            let mut input = egui::RawInput::default();
            input.viewports.entry(id).or_default().minimized = Some(true);
            app.agent_frame(&ctx, &mut input);
            let _ = ctx.run(input, |ctx| app.draw(ctx));
        },
    );
    assert_eq!(reply["ok"], false, "{reply}");
    assert!(reply["error"].as_str().unwrap().contains("minimized"));
    let state = agent(&ctx, &mut app, &port, &["state"]);
    assert_eq!(state["ok"], true);
    assert!(!app.visualizer.export_dialog.open);
}

#[path = "visualizer_tests/export.rs"]
mod export;
#[path = "visualizer_tests/toolbar.rs"]
mod toolbar;
