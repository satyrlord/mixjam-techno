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
fn agent_video_export_rejects_conflicting_scene_filters_before_preparation() {
    let (ctx, mut app, port) = agent_fixture();
    let settings = reserve_settings_folder();
    app.session = app.session.with_settings_root(settings.to_path_buf());
    let output = settings.join("export.mp4");
    let path = format!("path={}", output.display());
    let count = mixjam_techno::application::options::VISUALIZER_PRESETS;
    let last = count - 1;
    let all_landscapes = format!(
        "[{}]",
        (6..=9)
            .chain(14..count)
            .map(|id| id.to_string())
            .collect::<Vec<_>>()
            .join(",")
    );
    let out_of_range = format!("[{count}]");
    let range_msg = format!("Use 0 through {last}");
    for (exclude, message) in [
        ("[0,3,10,11,12,13]", "Keep at least one tunnel scene"),
        (all_landscapes.as_str(), "Keep at least one landscape scene"),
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

fn run_visualizer_mode_frame(
    ctx: &egui::Context,
    size: Vec2,
    theme: theme::Theme,
    opts: &mut VisualizerOptions,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    run_visualizer_stage(ctx, size, theme, opts, events, false)
}

fn run_visualizer_stage(
    ctx: &egui::Context,
    size: Vec2,
    theme: theme::Theme,
    opts: &mut VisualizerOptions,
    events: Vec<egui::Event>,
    fullscreen: bool,
) -> egui::FullOutput {
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        events,
        ..Default::default()
    };
    let snap = mixjam_techno::application::analysis::VisualizerSnapshot::default();
    let beat = mixjam_techno::application::analysis::BeatClock::default();
    let peaks = [0.0; mixjam_techno::application::TRACK_COUNT];
    let sample_map = Arc::new(mixjam_techno::application::SampleTrackMap::default());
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
        let party = visualizer::party::PartyStageState {
            bands: &snap.band_features,
            beat: &beat,
            sample_map: Some(&sample_map),
            sections: sample_map.sections.as_ref(),
            audio_bars: None,
            generation: 1,
            playing_mix: false,
            fullscreen,
            video_export_active: false,
        };
        match opts.mode {
            VisualizerMode::Analyzer => {
                let stage = visualizer::analyzer::AnalyzerStageState {
                    snapshot: &snap,
                    frozen: false,
                    playing_mix: false,
                    fullscreen,
                    export_active: false,
                };
                visualizer::analyzer::draw(ctx, &stage, opts, &mut changed, &mut action);
            }
            VisualizerMode::Sample => {
                let stage = visualizer::sample::SampleStageState {
                    party,
                    track_peaks: &peaks,
                    sample_map: &sample_map,
                    overlay: &overlay,
                };
                visualizer::sample::draw(ctx, &stage, &host, opts, &mut changed, &mut action);
            }
            VisualizerMode::Party => {
                visualizer::party::draw(ctx, &party, &host, opts, &mut changed, &mut action);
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
                    "Export MP4…",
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
                        "Auto-advance",
                        "Play (Space)",
                        "Full (F11)",
                        "Export MP4…",
                    ],
                );
            }
        }
    });
}

#[test]
fn visualizer_backdrop_toolbar_stays_single_row_at_default_widths() {
    use mixjam_techno::application::options::PartyVoyage;
    each_theme(|theme| {
        for voyage in [PartyVoyage::Semantic, PartyVoyage::AncientRealms] {
            for size in [Vec2::new(1040.0, 660.0), Vec2::new(1120.0, 680.0)] {
                let mut opts = VisualizerOptions {
                    mode: VisualizerMode::Party,
                    party_auto_advance: true,
                    party_auto_advance_sections: true,
                    party_voyage: voyage,
                    party_preset: 12, // Chromatic Slipstream (longest preset name)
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
                        "Auto-advance",
                        "Play (Space)",
                        "Full (F11)",
                        "Export MP4…",
                    ],
                );
                let first = screen(&output).node("1 Analyzer").rect();
                for name in ["Scene", "Advance timing", "Voyage", "Export MP4…"] {
                    let rect = screen(&output).node(name).rect();
                    assert!(
                        (rect.center().y - first.center().y).abs() <= 0.01,
                        "{theme:?} {voyage:?} {size:?}: {name} left the row ({rect:?} vs {first:?})"
                    );
                }
            }
        }
    });
}

/// The places of the toolbar's controls, by name.
fn toolbar_keys(output: &egui::FullOutput, names: &[&str]) -> Vec<(String, Rect)> {
    names
        .iter()
        .map(|&name| (name.to_owned(), screen(output).node(name).rect()))
        .collect()
}

const ANALYZER_GROUPS: [&[&str]; 3] = [
    &["1 Analyzer", "2 Sample", "3 Party"],
    &["Reset (R)", "Freeze (F)", "Reset on Play"],
    &["Play (Space)", "Full (F11)", "Export MP4…"],
];
const PARTY_GROUPS: [&[&str]; 4] = [
    &["1 Analyzer", "2 Sample", "3 Party"],
    &["Previous scene", "Scene", "Next scene"],
    &["Auto-advance", "Advance timing", "Voyage"],
    &["Play (Space)", "Full (F11)", "Export MP4…"],
];

/// Every control has one height, the controls of a row share its center, and a
/// group never splits over two rows, in every theme and at every width.
#[test]
fn visualizer_toolbar_keys_align_and_groups_stay_whole() {
    each_theme(|theme| {
        for mode in VisualizerMode::ALL {
            let groups: &[&[&str]] = if mode == VisualizerMode::Analyzer {
                &ANALYZER_GROUPS
            } else {
                &PARTY_GROUPS
            };
            for width in [560.0, 640.0, 760.0, 940.0, 1040.0, 1120.0, 1440.0] {
                let mut opts = VisualizerOptions {
                    mode,
                    party_auto_advance: true,
                    ..VisualizerOptions::default()
                };
                let size = Vec2::new(width, 680.0);
                let (_, output) = mode_test_frame(size, theme, &mut opts);
                let case = format!("{theme:?} {mode:?} {width}");
                let mut rows: Vec<f32> = Vec::new();
                for group in groups {
                    let keys = toolbar_keys(&output, group);
                    let center = keys[0].1.center().y;
                    for (name, rect) in &keys {
                        assert!(
                            (rect.height() - 26.0).abs() < 0.01,
                            "{case} {name}: {rect:?}"
                        );
                        assert!(
                            (rect.center().y - center).abs() < 0.01,
                            "{case}: {name} left its group ({rect:?})"
                        );
                        assert!(rect.width() >= 24.0, "{case} {name}: {rect:?}");
                        assert!(rect.right() <= width, "{case} {name}: {rect:?}");
                    }
                    if rows.iter().all(|row| (row - center).abs() > 0.01) {
                        rows.push(center);
                    }
                }
                for pair in rows.windows(2) {
                    assert!((pair[1] - pair[0] - 30.0).abs() < 0.01, "{case}: {rows:?}");
                }
                if width >= 1120.0 {
                    assert_eq!(rows.len(), 1, "{case}: {rows:?}");
                }
            }
        }
    });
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

/// The list opens with the current scene in view, also one far down the list.
#[test]
fn the_scene_list_opens_at_the_current_scene() {
    each_theme(|theme| {
        let size = Vec2::new(1120.0, 680.0);
        let mut opts = VisualizerOptions {
            mode: VisualizerMode::Party,
            party_preset: 30,
            ..VisualizerOptions::default()
        };
        let (ctx, output) = mode_test_frame(size, theme, &mut opts);
        let click = egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target: screen(&output).node("Scene").id(),
            data: None,
        });
        let _ = run_visualizer_mode_frame(&ctx, size, theme, &mut opts, vec![click]);
        for _ in 0..2 {
            let _ = run_visualizer_mode_frame(&ctx, size, theme, &mut opts, vec![]);
        }
        let output = run_visualizer_mode_frame(&ctx, size, theme, &mut opts, vec![]);
        let row = screen(&output)
            .nodes()
            .filter(|node| node.node().label() == Some("Shadow Ruins"))
            .map(|node| node.rect())
            .next()
            .expect("the current scene has a row");
        assert!(
            row.top() >= 40.0 && row.bottom() <= 440.0,
            "{theme:?}: the current scene is out of view ({row:?})"
        );
    });
}

#[test]
fn full_screen_hides_the_toolbar_in_every_mode() {
    each_theme(|theme| {
        for mode in VisualizerMode::ALL {
            let mut opts = VisualizerOptions {
                mode,
                ..VisualizerOptions::default()
            };
            let ctx = egui::Context::default();
            configure_style(&ctx);
            ctx.enable_accesskit();
            let size = Vec2::new(960.0, 640.0);
            let output = run_visualizer_stage(&ctx, size, theme, &mut opts, vec![], true);
            assert!(
                screen(&output)
                    .nodes()
                    .all(|node| node.node().label() != Some("Export MP4…")),
                "{theme:?} {mode:?}"
            );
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

#[test]
fn export_mp4_dialog_opens_from_visualizer_request_and_browses_paths() {
    let (ctx, mut app, port) = agent_fixture();
    let temp = reserve_settings_folder();
    let wav_path = temp.join("master.wav");
    std::fs::write(&wav_path, b"RIFF").unwrap();
    let out_path = temp.join("clip.mp4");
    separate_windows(&ctx);
    app.toggle_visualizer_window(&ctx);
    shared(&app).request_open_export_video = true;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(app.visualizer.export_dialog.open);
    let reply = agent(&ctx, &mut app, &port, &["state"]);
    assert!(
        reply["windows"]
            .as_array()
            .is_some_and(|w| w.iter().any(|name| name == "Export MP4")),
        "state.windows must include Export MP4: {reply}"
    );

    let reply = agent(
        &ctx,
        &mut app,
        &port,
        &["click", "window=Export MP4", "target=Browse MP4…"],
    );
    assert_eq!(reply["modal"], "Choose path", "{reply}");
    let reply = agent(
        &ctx,
        &mut app,
        &port,
        &[
            "set",
            "target=Path",
            &format!("value={}", out_path.display()),
        ],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    let reply = agent(&ctx, &mut app, &port, &["click", "target=Confirm path"]);
    assert_eq!(reply["modal"], serde_json::Value::Null, "{reply}");
    assert_eq!(
        app.visualizer.export_dialog.output_path,
        out_path.display().to_string()
    );

    std::fs::write(&out_path, b"existing output").unwrap();
    let reply = agent(
        &ctx,
        &mut app,
        &port,
        &["click", "window=Export MP4", "target=Export MP4"],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(!app.is_video_exporting());
    let reply = agent(
        &ctx,
        &mut app,
        &port,
        &["click", "window=Export MP4", "target=Keep existing file"],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(std::fs::read(&out_path).unwrap(), b"existing output");

    let reply = agent(
        &ctx,
        &mut app,
        &port,
        &["click", "window=Export MP4", "target=External WAV file"],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    let reply = agent(
        &ctx,
        &mut app,
        &port,
        &["click", "window=Export MP4", "target=Browse WAV…"],
    );
    assert_eq!(reply["modal"], "Choose path", "{reply}");
    let _ = agent(
        &ctx,
        &mut app,
        &port,
        &[
            "set",
            "target=Path",
            &format!("value={}", wav_path.display()),
        ],
    );
    let reply = agent(&ctx, &mut app, &port, &["click", "target=Confirm path"]);
    assert_eq!(reply["modal"], serde_json::Value::Null, "{reply}");
    assert_eq!(
        app.visualizer.export_dialog.external_wav_path,
        wav_path.display().to_string()
    );
}

#[test]
fn export_mp4_dialog_excludes_scenes_safely_and_validates_inputs() {
    let mut dlg = visualizer::export_dialog::VideoExportDialog::default();
    dlg.open_with_defaults(&VisualizerOptions::default(), None);
    dlg.start_preset = 8; // New Town
    dlg.set_excluded(8, true);
    assert!(dlg.is_excluded(8));
    assert_ne!(
        dlg.start_preset, 8,
        "starting scene moves off excluded scene"
    );

    // Attempting to exclude every landscape leaves the final remaining one enabled.
    let cycle: Vec<usize> = (6..=9)
        .chain(14..mixjam_techno::application::options::VISUALIZER_PRESETS)
        .collect();
    for &id in &cycle {
        dlg.set_excluded(id, true);
    }
    assert_eq!(cycle.iter().filter(|&&id| !dlg.is_excluded(id)).count(), 1);

    // High expansion IDs work in the 64-bit exclusion mask.
    let high_id = mixjam_techno::application::options::VISUALIZER_PRESETS - 1;
    dlg.excluded_mask = 0;
    dlg.set_excluded(high_id, true);
    assert!(dlg.is_excluded(high_id));
    dlg.set_excluded(high_id, false);
    assert!(!dlg.is_excluded(high_id));

    dlg.output_path.clear();
    assert!(dlg.build_config().unwrap_err().contains("output MP4"));
    dlg.output_path = "relative.mp4".into();
    assert!(dlg.build_config().unwrap_err().contains("full output"));
    let temp = reserve_settings_folder();
    let output_folder = temp.join("existing-folder");
    std::fs::create_dir(&output_folder).unwrap();
    dlg.output_path = output_folder.display().to_string();
    assert!(dlg.build_config().unwrap_err().contains("is a folder"));
    dlg.output_path = temp.join("ok").display().to_string();
    let cfg = dlg.build_config().unwrap();
    assert_eq!(cfg.output.extension().and_then(|s| s.to_str()), Some("mp4"));
    assert_eq!((cfg.width, cfg.height, cfg.fps), (2560, 1440, 60));

    dlg.audio_source = visualizer::export_dialog::VideoAudioSource::ExternalWav;
    dlg.external_wav_path = temp.join("missing.wav").display().to_string();
    assert!(dlg.build_config().unwrap_err().contains("does not exist"));
}

#[test]
fn export_mp4_dialog_path_controls_fit_at_minimum_window_size() {
    each_theme(|theme| {
        let (ctx, mut app, _root) = isolated_fixture();
        app.session.set_theme_fixture(theme);
        app.open_video_export_dialog(&ctx);
        app.visualizer.export_dialog.audio_source =
            visualizer::export_dialog::VideoAudioSource::ExternalWav;
        let draw = |app: &mut MixJamApp| {
            frame_at_size(
                &ctx,
                app,
                vec![],
                egui::Modifiers::NONE,
                Vec2::new(960.0, 720.0),
            )
        };
        for _ in 0..12 {
            draw(&mut app);
        }
        let output = draw(&mut app);
        let window = dialog::window_rect(&ctx, "Export MP4").unwrap();
        assert!(window.height() < 600.0, "{theme:?}: {window:?}");
        for label in [
            "Mastered WAV path",
            "Browse WAV…",
            "Output MP4 path",
            "Browse MP4…",
            "Close",
        ] {
            let bounds = screen(&output).node(label).rect();
            assert!(
                window.contains_rect(bounds),
                "{theme:?}: {label} at {bounds:?} outside {window:?}"
            );
        }
        assert!(
            !has_control(&output, "Export MP4 horizontal scroll bar"),
            "{theme:?}"
        );
        assert!(
            !has_control(&output, "Export MP4 vertical scroll bar"),
            "{theme:?}: collapsed filter in {window:?} should fit without scrolling"
        );
    });
}

#[test]
fn export_mp4_suggests_a_safe_filename_and_resets_paths_on_song_open() {
    let (ctx, mut app, root) = isolated_fixture();
    let first = root.join("first.mixjam");
    let second = root.join("second.mixjam");
    for (file, title) in [(&first, r"..\Other\Song:A"), (&second, "Song B")] {
        let project = Project {
            title: title.into(),
            ..Project::default()
        };
        let mut session = Session::headless(Arc::new(Library::empty()), project)
            .unwrap()
            .with_settings_root(root.to_path_buf());
        session.save(file).unwrap();
    }

    open_export_test_song(&ctx, &mut app, &first);
    app.open_video_export_dialog(&ctx);
    let dlg = &mut app.visualizer.export_dialog;
    assert_eq!(
        PathBuf::from(&dlg.output_path),
        root.join("Visualizer - .._Other_Song_A.mp4")
    );
    dlg.set_output_path(&root.join("custom.mp4"));
    dlg.set_external_wav_path(&root.join("first.wav"));

    open_export_test_song(&ctx, &mut app, &second);
    let dlg = &app.visualizer.export_dialog;
    assert_eq!(
        PathBuf::from(&dlg.output_path),
        root.join("Visualizer - Song B.mp4")
    );
    assert!(dlg.external_wav_path.is_empty());
    assert_eq!(
        dlg.audio_source,
        visualizer::export_dialog::VideoAudioSource::SongMix
    );
}

fn open_export_test_song(ctx: &egui::Context, app: &mut MixJamApp, path: &Path) {
    app.open_path(path);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while app.session.file() != Some(path) {
        assert!(
            std::time::Instant::now() < deadline,
            "Could not open {path:?}"
        );
        frame(ctx, app, vec![], egui::Modifiers::NONE);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
fn agent_inspects_and_operates_visualizer_viewport_controls() {
    use mixjam_techno::application::options::PartyVoyage;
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

    // The list opens at the current scene, so the first scenes are out of view.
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
            "target=Arctic Fjord",
            "pointer=true",
        ],
    );
    assert_eq!(visible["ok"], true, "{visible}");
    assert_eq!(stored(&app).party_preset, 22);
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
