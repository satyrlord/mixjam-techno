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
    let settings = reserve_settings_folder();
    app.session = app.session.with_settings_root(settings.to_path_buf());
    separate_windows(&ctx);
    for preset in 0..31 {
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
    assert_eq!(stored(&app).party_preset, 30);
    let reply = agent(&ctx, &mut app, &port, &["visualizer", "preset=31"]);
    assert_eq!(reply["ok"], false, "{reply}");
    assert!(
        reply["error"].as_str().unwrap().contains("0 through 30"),
        "{reply}"
    );
    assert_eq!(stored(&app).party_preset, 30);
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

fn run_visualizer_mode_frame(
    ctx: &egui::Context,
    size: Vec2,
    theme: theme::Theme,
    opts: &mut VisualizerOptions,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        events,
        ..Default::default()
    };
    let snap = mixjam_techno::application::analysis::VisualizerSnapshot::default();
    let beat = mixjam_techno::application::analysis::BeatClock::default();
    let peaks = [0.0; mixjam_techno::application::TRACK_COUNT];
    let sample_map = mixjam_techno::application::SampleTrackMap::default();
    let overlay = Arc::new(std::sync::Mutex::new(
        visualizer::sample::SampleOverlayState::default(),
    ));
    let host = Arc::new(std::sync::Mutex::new(
        visualizer::party::PartyGlHost::default(),
    ));
    let mut changed = false;
    let mut action = visualizer::VisualizerAction::default();
    ctx.run(input, |ctx| {
        theme::adopt(ctx, theme);
        match opts.mode {
            VisualizerMode::Analyzer => visualizer::analyzer::draw(
                ctx,
                &snap,
                opts,
                false,
                false,
                &mut changed,
                &mut action,
            ),
            VisualizerMode::Sample => {
                let stage = visualizer::sample::SampleStageState {
                    bands: &snap.band_features,
                    beat: &beat,
                    track_peaks: &peaks,
                    sample_map: &sample_map,
                    overlay: &overlay,
                    generation: 1,
                    playing_mix: false,
                    fullscreen: false,
                };
                visualizer::sample::draw(ctx, &stage, &host, opts, &mut changed, &mut action);
            }
            VisualizerMode::Party => {
                let stage = visualizer::party::PartyStageState {
                    bands: &snap.band_features,
                    beat: &beat,
                    generation: 1,
                    playing_mix: false,
                    fullscreen: false,
                };
                visualizer::party::draw(ctx, &stage, &host, opts, &mut changed, &mut action);
            }
        }
    })
}

fn mode_test_frame(
    size: Vec2,
    theme: theme::Theme,
    opts: &mut VisualizerOptions,
) -> (egui::Context, egui::FullOutput) {
    let ctx = egui::Context::default();
    configure_style(&ctx);
    ctx.enable_accesskit();
    ctx.style_mut(|style| style.animation_time = 0.0);
    let _ = run_visualizer_mode_frame(&ctx, size, theme, opts, vec![]);
    let output = run_visualizer_mode_frame(&ctx, size, theme, opts, vec![]);
    (ctx, output)
}

fn assert_toggle_announces_once(
    mode: VisualizerMode,
    label: &str,
    read_value: fn(&VisualizerOptions) -> bool,
) {
    let size = Vec2::new(960.0, 720.0);
    each_theme(|theme| {
        let mut opts = VisualizerOptions {
            mode,
            ..VisualizerOptions::default()
        };
        let (ctx, mut output) = mode_test_frame(size, theme, &mut opts);
        for _ in 0..2 {
            let before = read_value(&opts);
            let click = egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target: screen(&output).node(label).id(),
                data: None,
            });
            output = run_visualizer_mode_frame(&ctx, size, theme, &mut opts, vec![click]);
            let after = read_value(&opts);
            assert_ne!(before, after, "{theme:?} {label}");
            let announced: Vec<_> = output
                .platform_output
                .events
                .iter()
                .filter_map(|event| match event {
                    egui::output::OutputEvent::Clicked(info)
                        if info.label.as_deref() == Some(label) =>
                    {
                        Some(info.selected)
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(announced, [Some(after)], "{theme:?} {label}");
            assert_eq!(screen(&output).node(label).toggled(), after);
        }
    });
}

#[test]
fn analyzer_reset_on_play_announces_the_new_state_once() {
    assert_toggle_announces_once(VisualizerMode::Analyzer, "Reset on Play", |o| {
        o.reset_on_play
    });
}

#[test]
fn party_toggles_announce_their_new_states_once() {
    assert_toggle_announces_once(VisualizerMode::Party, "Auto-advance", |o| {
        o.party_auto_advance
    });
}

fn count_cutout_rects(output: &egui::FullOutput, max_y: f32) -> (usize, usize) {
    let cutout = Color32::from_rgb(8, 9, 10);
    let mut in_toolbar = 0;
    let mut in_body = 0;
    for shape in &output.shapes {
        let egui::Shape::Rect(rect) = &shape.shape else {
            continue;
        };
        if rect.fill == cutout && rect.rect.height() <= 32.0 {
            if rect.rect.bottom() <= max_y {
                in_toolbar += 1;
            } else {
                in_body += 1;
            }
        }
    }
    (in_toolbar, in_body)
}

#[test]
fn visualizer_toolbars_opt_in_to_hardware() {
    each_theme(|theme| {
        let size = Vec2::new(1000.0, 640.0);
        for mode in VisualizerMode::ALL {
            let mut opts = VisualizerOptions {
                mode,
                ..VisualizerOptions::default()
            };
            let (_, output) = mode_test_frame(size, theme, &mut opts);
            assert!(
                !theme::hardware(),
                "{theme:?} {mode:?} hardware scope leaked"
            );
            let (toolbar_cutouts, body_cutouts) = count_cutout_rects(&output, 80.0);
            assert_eq!(body_cutouts, 0, "{theme:?} {mode:?} body must stay flat");
            if theme == theme::Theme::Studio {
                assert!(
                    toolbar_cutouts >= 8,
                    "Studio {mode:?} toolbar must render frosted keys (got {toolbar_cutouts})"
                );
            } else {
                assert_eq!(
                    toolbar_cutouts, 0,
                    "{theme:?} {mode:?} keeps standard toolbar without Studio cutouts"
                );
            }
        }
    });
}

fn assert_toolbar_controls_fit_and_do_not_overlap(
    output: &egui::FullOutput,
    theme: theme::Theme,
    size: Vec2,
    expected_labels: &[&str],
) {
    use egui::accesskit::Role;
    let viewport = Rect::from_min_size(Pos2::ZERO, size).expand(1.0);
    let controls: Vec<(String, Rect)> = screen(output)
        .nodes()
        .filter_map(|node| {
            let label = node.node().label()?;
            if matches!(
                node.role(),
                Role::GenericContainer
                    | Role::ScrollBar
                    | Role::Label
                    | Role::Window
                    | Role::TitleBar
            ) {
                return None;
            }
            Some((label.to_owned(), node.rect()))
        })
        .collect();
    assert!(
        controls.len() >= 8,
        "{theme:?} {size:?}: too few toolbar controls ({})",
        controls.len()
    );
    for (name, rect) in &controls {
        assert!(
            viewport.contains_rect(*rect),
            "{theme:?} {size:?} {name}: {rect:?}"
        );
    }
    for i in 0..controls.len() {
        for j in (i + 1)..controls.len() {
            assert!(
                !controls[i]
                    .1
                    .shrink(0.5)
                    .intersects(controls[j].1.shrink(0.5)),
                "{theme:?} {size:?}: {} ({:?}) overlaps {} ({:?})",
                controls[i].0,
                controls[i].1,
                controls[j].0,
                controls[j].1,
            );
        }
    }
    if theme == theme::Theme::Studio {
        let toolbar_texts =
            screen(output).within(Rect::from_min_size(Pos2::ZERO, Vec2::new(size.x, 120.0)));
        for &label in expected_labels {
            let rendered = toolbar_texts.text(label).shape();
            assert!(
                !rendered.galley.elided,
                "Visualizer key {label:?} truncated in Studio {size:?}"
            );
        }
    }
}

#[test]
fn visualizer_analyzer_controls_do_not_overlap() {
    each_theme(|theme| {
        for size in [
            Vec2::new(640.0, 480.0),
            Vec2::new(960.0, 720.0),
            Vec2::new(1440.0, 1000.0),
        ] {
            let mut opts = VisualizerOptions {
                mode: VisualizerMode::Analyzer,
                ..VisualizerOptions::default()
            };
            let (_, output) = mode_test_frame(size, theme, &mut opts);
            assert_toolbar_controls_fit_and_do_not_overlap(
                &output,
                theme,
                size,
                &[
                    "1 Analyzer",
                    "2 Sample",
                    "3 Party",
                    "Reset (R)",
                    "Freeze (F)",
                    "Reset on Play",
                    "Full (F11)",
                ],
            );
        }
    });
}

#[test]
fn visualizer_backdrop_controls_do_not_overlap() {
    each_theme(|theme| {
        for auto_advance in [false, true] {
            for size in [
                Vec2::new(640.0, 480.0),
                Vec2::new(960.0, 720.0),
                Vec2::new(1440.0, 1000.0),
            ] {
                let mut opts = VisualizerOptions {
                    mode: VisualizerMode::Party,
                    party_auto_advance: auto_advance,
                    ..VisualizerOptions::default()
                };
                let (_, output) = mode_test_frame(size, theme, &mut opts);
                assert_toolbar_controls_fit_and_do_not_overlap(
                    &output,
                    theme,
                    size,
                    &[
                        "1 Analyzer",
                        "2 Sample",
                        "3 Party",
                        "<",
                        ">",
                        "Auto-advance",
                        "Play (Space)",
                        "Full (F11)",
                    ],
                );
            }
        }
    });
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
        visualizer::next_frame_due(Some(due), due - ms(1), gap),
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
