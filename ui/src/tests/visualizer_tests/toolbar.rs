use super::*;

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
            video_export_active: Some(false),
            unavailable_scenes: 0,
        };
        match opts.mode {
            VisualizerMode::Analyzer => {
                let stage = visualizer::analyzer::AnalyzerStageState {
                    snapshot: &snap,
                    frozen: false,
                    playing_mix: false,
                    fullscreen,
                    export_active: Some(false),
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

/// The list opens with the current scene in view, also one far down the list.
#[test]
fn the_scene_list_opens_at_the_current_scene() {
    each_theme(|theme| {
        let size = Vec2::new(1120.0, 680.0);
        let mut opts = VisualizerOptions {
            mode: VisualizerMode::Party,
            party_preset: 30,
            party_auto_advance: false,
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
