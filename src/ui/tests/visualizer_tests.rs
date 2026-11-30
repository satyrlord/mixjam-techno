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
    separate_windows(&ctx);
    let reply = agent(
        &ctx,
        &mut app,
        &port,
        &["visualizer", "mode=party", "preset=7"],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(app.visualizer.open);
    assert_eq!(stored(&app).mode, VisualizerMode::Party);
    assert_eq!(stored(&app).party_preset, 7);
    let reply = agent(&ctx, &mut app, &port, &["visualizer", "preset=8"]);
    assert_eq!(reply["ok"], false, "{reply}");
    assert!(
        reply["error"].as_str().unwrap().contains("0 through 7"),
        "{reply}"
    );
    assert_eq!(stored(&app).party_preset, 7);
    let reply = agent(&ctx, &mut app, &port, &["visualizer", "action=close"]);
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(!app.visualizer.open);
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
