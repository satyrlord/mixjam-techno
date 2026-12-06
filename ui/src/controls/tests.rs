use super::*;

#[test]
fn a_timed_cue_asks_for_a_repaint_at_its_expiry() {
    let ctx = egui::Context::default();
    let id = egui::Id::new("cue");
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        set_timed_cue(ctx, id, "Ctrl+Z to undo");
    });
    // An idle frame one second on: nothing else asks for a repaint, so the
    // cue must ask for one at its expiry, or it stays on screen.
    let idle = egui::RawInput {
        time: Some(1.0),
        ..Default::default()
    };
    let output = ctx.run(idle, |ctx| {
        assert_eq!(timed_cue_text(ctx, id), Some("Ctrl+Z to undo"));
    });
    let delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
    assert!(delay <= std::time::Duration::from_secs(3), "{delay:?}");
    let later = egui::RawInput {
        time: Some(4.0),
        ..Default::default()
    };
    let _ = ctx.run(later, |ctx| assert_eq!(timed_cue_text(ctx, id), None));
}

#[test]
fn hovered_destructive_buttons_keep_text_contrast() {
    for theme in theme::Theme::ALL {
        theme::paint_as(theme);
        let ctx = egui::Context::default();
        super::super::configure_style(&ctx);
        let rect = Rect::from_min_size(Pos2::new(40.0, 40.0), Vec2::new(180.0, 30.0));
        let face = rect.shrink(2.0).translate(-Vec2::Y);
        let mut output = egui::FullOutput::default();
        let mut hovered = false;
        for _ in 0..2 {
            output = ctx.run(
                egui::RawInput {
                    events: vec![egui::Event::PointerMoved(rect.center())],
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let response = button_at(
                            ui,
                            rect,
                            "discard",
                            "Discard changes",
                            ButtonRole::Danger,
                            true,
                        );
                        hovered = response.hovered();
                    });
                },
            );
        }
        assert!(hovered);
        let mut colors = Vec::new();
        let mut gloss = Color32::TRANSPARENT;
        for shape in &output.shapes {
            match &shape.shape {
                egui::Shape::Rect(paint) if paint.rect == face => colors.push(paint.fill),
                egui::Shape::Mesh(mesh) if mesh.calc_bounds() == face => {
                    colors.extend(mesh.vertices.iter().map(|vertex| vertex.color));
                }
                egui::Shape::Rect(paint)
                    if face.contains_rect(paint.rect) && paint.fill.a() == theme::PLASTIC_GLOSS =>
                {
                    gloss = paint.fill;
                }
                _ => {}
            }
        }
        assert!(!colors.is_empty(), "The button must paint its face.");
        for color in colors {
            let ratio = contrast(roles().legend, color.blend(gloss));
            assert!(ratio >= 4.5, "{theme:?} hovered danger: {ratio:.2}:1");
        }
    }
    theme::paint_as(theme::Theme::Studio);
}

#[test]
fn loading_status_keeps_text_above_visible_rail() {
    for fraction in [None, Some(0.0), Some(0.5), Some(1.0)] {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                apply_palette(ui, Palette::Utility);
                progress(ui, "Listing files…", fraction, 180.0);
            });
        });
        let text = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == "Listing files…" => Some(text),
                _ => None,
            })
            .unwrap();
        let rail = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect)
                    if rect.fill == roles().ink && rect.rect.height() == 10.0 =>
                {
                    Some(rect.rect)
                }
                _ => None,
            })
            .expect("An empty loader still needs its full recessed track");
        assert!(text.pos.y + text.galley.size().y <= rail.top());
        assert_eq!(text.galley.job.sections[0].format.color, roles().legend);
        assert!(contrast(roles().legend, Palette::Utility.body()) >= 4.5);
        let update = output.platform_output.accesskit_update.unwrap();
        let node = update
            .nodes
            .iter()
            .find(|(_, node)| node.role() == egui::accesskit::Role::ProgressIndicator)
            .unwrap();
        assert_eq!(
            node.1.numeric_value(),
            fraction.map(|value| f64::from(value) * 100.0)
        );
    }
}

#[test]
fn long_progress_label_wraps_left_aligned_without_clipping() {
    let label = "Rendering tracks and effects until playback is ready…";
    for width in [220.0, 320.0] {
        let ctx = egui::Context::default();
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                apply_palette(ui, Palette::Utility);
                progress(ui, label, None, width);
            });
        });
        let (text, clip) = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == label => {
                    Some((text, shape.clip_rect))
                }
                _ => None,
            })
            .expect("progress label must be painted");
        let rail = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect)
                    if rect.fill == roles().ink && rect.rect.height() == 10.0 =>
                {
                    Some(rect.rect)
                }
                _ => None,
            })
            .expect("progress rail must be painted");
        assert!(
            text.pos.x >= clip.left() - 0.5,
            "left edge clipped at width {width}: pos.x={} clip.left={}",
            text.pos.x,
            clip.left()
        );
        assert!(
            text.pos.x + text.galley.size().x <= clip.right() + 0.5,
            "right edge clipped at width {width}: right={} clip.right={}",
            text.pos.x + text.galley.size().x,
            clip.right()
        );
        assert!(
            (text.pos.x - rail.left()).abs() <= 0.5,
            "progress text must align with the rail at width {width}"
        );
        assert!(
            text.pos.y + text.galley.size().y <= rail.top(),
            "wrapped progress text must stay above the rail at width {width}"
        );
    }
}

#[test]
fn spinner_paints_rotating_arc_and_requests_repaint() {
    let ctx = egui::Context::default();
    let output = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            apply_palette(ui, Palette::Utility);
            spinner(ui, 10.0);
        });
    });
    assert!(
        output
            .shapes
            .iter()
            .any(|shape| matches!(shape.shape, egui::Shape::Circle(_))),
        "Spinner must paint its recessed track circle."
    );
    assert!(
        output
            .shapes
            .iter()
            .any(|shape| matches!(shape.shape, egui::Shape::Path(_))),
        "Spinner must paint its rotating accent arc."
    );
    assert!(
        output
            .viewport_output
            .values()
            .any(|vp| vp.repaint_delay <= std::time::Duration::from_millis(50)),
        "Spinner must schedule animation repaints."
    );
}

#[test]
fn numeric_text_fits_and_centers_in_its_own_container() {
    for theme in theme::Theme::ALL {
        theme::paint_as(theme);
        for height in [18.0, 20.0, 24.0, 28.0] {
            let ctx = egui::Context::default();
            super::super::configure_style(&ctx);
            let rect = Rect::from_min_size(Pos2::new(40.0, 40.0), Vec2::new(100.0, height));
            let mut response_rect = Rect::NOTHING;
            let mut value = 2000.0_f64;
            let output = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    value_style(ui);
                    response_rect = ui
                        .put(rect, egui::DragValue::new(&mut value).fixed_decimals(0))
                        .rect;
                });
            });
            assert!(
                rect.contains_rect(response_rect),
                "Value widget {response_rect:?} must fit {rect:?}"
            );
            let text = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == "2000" => {
                        Some(text.visual_bounding_rect())
                    }
                    _ => None,
                })
                .unwrap();
            let offset = (text.center() - rect.center()).abs();
            assert!(
                offset.x <= 1.0 && offset.y <= 1.0,
                "Visible numeric text offset {offset:?} in {height}-point container in {theme:?}"
            );
        }
    }
    theme::paint_as(theme::Theme::Studio);
}

#[test]
fn folded_text_colors_stay_readable_on_their_actual_surfaces() {
    for theme in theme::Theme::ALL {
        theme::paint_as(theme);
        text_colors_stay_readable(&format!("{theme:?}"));
    }
    theme::paint_as(theme::Theme::Studio);
}

fn text_colors_stay_readable(theme: &str) {
    for (role, text, background) in [
        ("utility labels", roles().legend, Palette::Utility.body()),
        ("marine labels", roles().legend, Palette::Marine.body()),
        ("granite labels", roles().legend, Palette::Granite.body()),
        ("red labels", roles().legend, Palette::Red.body()),
        ("olive labels", roles().legend, Palette::Olive.body()),
        ("indigo labels", roles().legend, Palette::Indigo.body()),
        ("primary labels", roles().ink, roles().primary),
        ("utility selection", roles().ink, Palette::Utility.accent()),
        ("marine selection", roles().ink, Palette::Marine.accent()),
        ("granite selection", roles().ink, Palette::Granite.accent()),
        ("red selection", roles().ink, Palette::Red.accent()),
        ("olive selection", roles().ink, Palette::Olive.accent()),
        ("indigo selection", roles().ink, Palette::Indigo.accent()),
        ("value and button labels", roles().legend, roles().face),
        ("help text", roles().help, roles().face),
        (
            "disabled labels",
            roles().disabled_text,
            roles().disabled_face,
        ),
    ] {
        let ratio = contrast(text, background);
        assert!(
            ratio >= 4.5,
            "{theme} {role} contrast {ratio:.2}:1 must be at least 4.5:1"
        );
    }
}

#[test]
fn focus_rings_stay_visible_against_every_chassis() {
    for theme in theme::Theme::ALL {
        theme::paint_as(theme);
        for palette in [
            Palette::Utility,
            Palette::Marine,
            Palette::Granite,
            Palette::Red,
            Palette::Olive,
            Palette::Indigo,
        ] {
            let ratio = contrast(palette.focus(), palette.body());
            assert!(
                ratio >= 3.0,
                "{theme:?} {palette:?} focus ring contrast {ratio:.2}:1 must be at least 3:1"
            );
        }
    }
    // Vintage's red enamel is too close to its accent, so its ring is cream.
    theme::paint_as(theme::Theme::Vintage);
    assert_eq!(Palette::Red.focus(), roles().legend);
    assert_eq!(Palette::Marine.focus(), Palette::Marine.accent());
    theme::paint_as(theme::Theme::Studio);
}

fn spec() -> RotarySpec<'static> {
    RotarySpec {
        name: "Test dial",
        low: 0.0,
        high: 2.0,
        reset: 1.0,
        step: 0.01,
        decimals: 3,
        logarithmic: false,
        choices: &[],
        size: DialSize::Medium(36.0),
    }
}

#[test]
fn absolute_buttons_do_not_advance_parent_layout() {
    let ctx = egui::Context::default();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let (bounds, _) = ui.allocate_exact_size(Vec2::new(400.0, 44.0), Sense::hover());
            let cursor = ui.cursor();
            let occupied = ui.min_rect();
            for index in 0..3 {
                let rect = Rect::from_min_size(
                    bounds.min + Vec2::new(index as f32 * 34.0, 4.0),
                    Vec2::splat(28.0),
                );
                let response = button_at(
                    ui,
                    rect,
                    &format!("header-{index}"),
                    "?",
                    ButtonRole::Secondary,
                    index != 1,
                );
                assert_eq!(response.enabled(), index != 1);
            }
            assert_eq!(ui.cursor(), cursor);
            assert_eq!(ui.min_rect(), occupied);
        });
    });
}

#[test]
fn rotary_steps_boundaries_fine_and_discrete() {
    let linear = spec();
    assert_eq!(linear.stepped(2.0, 1.0, false), 2.0);
    assert_eq!(linear.stepped(0.0, -1.0, false), 0.0);
    assert_eq!(linear.stepped(1.0, 0.0, false), 1.0);
    assert_eq!(linear.stepped(1.0, 1.0, true), 1.001);
    let discrete = RotarySpec {
        low: 120.0,
        high: 180.0,
        choices: &[120.0, 140.0, 160.0, 180.0],
        ..linear
    };
    assert_eq!(discrete.bounded(150.0), 140.0);
    assert_eq!(discrete.stepped(140.0, 1.0, true), 160.0);
    assert_eq!(discrete.stepped(180.0, 1.0, false), 180.0);
    let logarithmic = RotarySpec {
        low: 20.0,
        high: 20_000.0,
        decimals: 0,
        step: 1.0,
        logarithmic: true,
        ..linear
    };
    assert_eq!(logarithmic.stepped(2000.0, 1.0, false), 2143.0);
}

#[test]
fn vintage_metal_chassis_and_dials_paint_in_code() {
    theme::paint_as(theme::Theme::Vintage);
    let ctx = egui::Context::default();
    let mut value = 1.0;
    let output = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let (bounds, _) = ui.allocate_exact_size(Vec2::new(240.0, 140.0), Sense::hover());
            apply_palette(ui, Palette::Utility);
            panel(ui, bounds);
            rotary(
                ui,
                Rect::from_center_size(bounds.center(), Vec2::splat(44.0)),
                &mut value,
                spec(),
            );
        });
    });
    // The plates share the pedals' finish, made in code, and draw its grain
    // tile; nothing else is a bitmap.
    let grain = super::super::master::grain_texture(&ctx);
    assert!(
        ctx.tex_manager()
            .read()
            .allocated()
            .all(|(id, meta)| *id == egui::TextureId::default() || meta.name.starts_with("pedal-")),
        "Vintage chassis and knobs must paint in code; only the grain tile is a texture."
    );
    assert!(
        output.shapes.iter().all(|shape| !matches!(
            &shape.shape,
            egui::Shape::Mesh(mesh)
                if mesh.texture_id != egui::TextureId::default() && mesh.texture_id != grain
        )),
        "Vintage chassis and knobs must not draw texture meshes beyond the grain tile."
    );
    assert!(
        output.shapes.iter().any(|shape| matches!(
            &shape.shape,
            egui::Shape::Mesh(mesh) if mesh.texture_id == egui::TextureId::default()
        )),
        "Vintage modular panel must emit procedural shaded mesh geometry."
    );
    theme::paint_as(theme::Theme::Studio);
}

#[test]
fn disabled_rotary_rejects_accessible_edits() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let mut value = 1.0;
    let mut response_id = egui::Id::NULL;
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_enabled_ui(false, |ui| {
                let response = rotary(
                    ui,
                    Rect::from_min_size(Pos2::new(30.0, 30.0), Vec2::splat(48.0)),
                    &mut value,
                    spec(),
                );
                assert!(!response.enabled());
                response_id = response.id;
            });
        });
    });
    let input = egui::RawInput {
        events: vec![egui::Event::AccessKitActionRequest(
            egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::SetValue,
                target: response_id.value().into(),
                data: Some(egui::accesskit::ActionData::NumericValue(2.0)),
            },
        )],
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_enabled_ui(false, |ui| {
                rotary(
                    ui,
                    Rect::from_min_size(Pos2::new(30.0, 30.0), Vec2::splat(48.0)),
                    &mut value,
                    spec(),
                );
            });
        });
    });
    assert_eq!(value, 1.0);
}

#[test]
fn palette_lookup_uses_explicit_state_when_panel_fills_match() {
    let ctx = egui::Context::default();
    let shared_fill = Color32::from_rgb(42, 42, 42);
    let mut outer_before = None;
    let mut inner_a = None;
    let mut inner_b = None;
    let mut outer_after = None;
    let mut unstyled_panel = None;
    let mut window_a = None;
    let mut window_b = None;
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::SidePanel::left("palette-test").show(ctx, |ui| {
            apply_palette(ui, Palette::Granite);
            ui.visuals_mut().panel_fill = shared_fill;
            outer_before = Some(Palette::of(ui));
            ui.scope(|ui| {
                apply_palette(ui, Palette::Marine);
                ui.visuals_mut().panel_fill = shared_fill;
                ui.scope(|ui| inner_a = Some(Palette::of(ui)));
            });
            ui.scope(|ui| {
                apply_palette(ui, Palette::Red);
                ui.visuals_mut().panel_fill = shared_fill;
                inner_b = Some(Palette::of(ui));
            });
            outer_after = Some(Palette::of(ui));
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.visuals_mut().panel_fill = shared_fill;
            unstyled_panel = Some(Palette::of(ui));
        });
        egui::Window::new("tool-a").show(ctx, |ui| {
            apply_palette(ui, Palette::Olive);
            ui.visuals_mut().panel_fill = shared_fill;
            window_a = Some(Palette::of(ui));
        });
        egui::Window::new("tool-b").show(ctx, |ui| {
            apply_palette(ui, Palette::Indigo);
            ui.visuals_mut().panel_fill = shared_fill;
            window_b = Some(Palette::of(ui));
        });
    });
    assert_eq!(outer_before, Some(Palette::Granite));
    assert_eq!(inner_a, Some(Palette::Marine));
    assert_eq!(inner_b, Some(Palette::Red));
    assert_eq!(outer_after, Some(Palette::Granite));
    assert_eq!(unstyled_panel, Some(Palette::Utility));
    assert_eq!(window_a, Some(Palette::Olive));
    assert_eq!(window_b, Some(Palette::Indigo));
}

const DIAL_SIZES: [DialSize; 8] = [
    DialSize::Large(44.0),
    DialSize::Large(40.0),
    DialSize::Medium(36.0),
    DialSize::Medium(34.0),
    DialSize::Medium(32.0),
    DialSize::Medium(30.0),
    DialSize::Medium(28.0),
    DialSize::Small(16.0),
];

#[test]
fn the_gel_scale_keeps_the_tick_count_and_lights_up_to_the_value() {
    use super::super::material::gel::{SCALE_MARKS, segments};
    // The scale that the Aero segments replace had 19 ticks.
    assert_eq!(SCALE_MARKS, 19);
    let center = Pos2::new(50.0, 50.0);
    for size in DIAL_SIZES {
        let radius = size.radius();
        let lit = |fraction: f32| {
            segments(center, radius, fraction)
                .iter()
                .filter(|segment| segment.lit)
                .count()
        };
        let scale = segments(center, radius, 0.5);
        assert_eq!(scale.len(), SCALE_MARKS, "{size:?}");
        for segment in &scale {
            let inner = (segment.inner - center).length();
            let length = (segment.outer - segment.inner).length();
            assert!((inner - radius - 2.0).abs() < 1e-3, "{size:?}");
            assert!((length - 4.0).abs() < 1e-3, "{size:?}");
        }
        assert_eq!(lit(0.0), 0, "{size:?} at zero");
        assert_eq!(lit(1.0), SCALE_MARKS, "{size:?} at one");
        let counts: Vec<usize> = (0..=100).map(|step| lit(step as f32 / 100.0)).collect();
        assert!(counts.windows(2).all(|pair| pair[0] <= pair[1]), "{size:?}");
    }
}

fn run_rotary_frame(
    ctx: &egui::Context,
    size: DialSize,
    hardware: bool,
    value: &mut f64,
    events: Vec<egui::Event>,
) -> (egui::FullOutput, Rect) {
    let mut response_rect = Rect::NOTHING;
    let center = Pos2::new(80.0, 80.0);
    let rect = Rect::from_center_size(center, Vec2::splat(size.hit_side()));
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(200.0, 200.0))),
            events,
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let mut draw = |ui: &mut egui::Ui| {
                    response_rect = rotary(
                        ui,
                        rect,
                        value,
                        RotarySpec {
                            low: 0.0,
                            high: 1.0,
                            reset: 0.5,
                            size,
                            ..spec()
                        },
                    )
                    .rect;
                };
                if hardware {
                    theme::with_hardware(|| draw(ui));
                } else {
                    draw(ui);
                }
            });
        },
    );
    (output, response_rect)
}

fn shape_dial_reach(shape: &egui::Shape, center: Pos2) -> f32 {
    match shape {
        egui::Shape::Circle(circle) => circle.radius,
        egui::Shape::Path(path) => path
            .points
            .iter()
            .map(|point| point.distance(center))
            .fold(0.0_f32, f32::max),
        egui::Shape::Mesh(mesh) => mesh.calc_bounds().width() / 2.0,
        _ => 0.0,
    }
}

fn painted_dial_extent(output: &egui::FullOutput, center: Pos2) -> f32 {
    output
        .shapes
        .iter()
        .skip(1)
        .map(|clipped| shape_dial_reach(&clipped.shape, center))
        .fold(0.0_f32, f32::max)
}

#[test]
fn every_dial_size_has_the_same_drag_travel() {
    let center = Pos2::new(80.0, 80.0);
    let press = |pos: Pos2, pressed: bool| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    for size in DIAL_SIZES {
        let ctx = egui::Context::default();
        let mut value = 0.0;
        let _ = run_rotary_frame(&ctx, size, false, &mut value, vec![]);
        let _ = run_rotary_frame(
            &ctx,
            size,
            false,
            &mut value,
            vec![egui::Event::PointerMoved(center), press(center, true)],
        );
        let half = center - Vec2::new(0.0, 75.0);
        let _ = run_rotary_frame(
            &ctx,
            size,
            false,
            &mut value,
            vec![egui::Event::PointerMoved(half)],
        );
        assert!(
            (value - 0.5).abs() < 0.02,
            "{size:?}: 75pt drag gave {value}"
        );
        let full = center - Vec2::new(0.0, 150.0);
        let _ = run_rotary_frame(
            &ctx,
            size,
            false,
            &mut value,
            vec![egui::Event::PointerMoved(full)],
        );
        let _ = run_rotary_frame(&ctx, size, false, &mut value, vec![press(full, false)]);
        assert!(
            (value - 1.0).abs() < 0.02,
            "{size:?}: 150pt drag gave {value}"
        );
    }
}

#[test]
fn a_dial_size_is_the_same_in_every_theme() {
    let modes = [
        (theme::Theme::Studio, false),
        (theme::Theme::Studio, true),
        (theme::Theme::Aero, false),
        (theme::Theme::Vintage, false),
    ];
    for (theme, hardware) in modes {
        theme::paint_as(theme);
        let mut extents = Vec::new();
        for size in DIAL_SIZES {
            assert!(size.hit_side() >= 24.0, "{size:?} hit area too small");
            let ctx = egui::Context::default();
            let mut value = 0.5;
            let (output, rect) = run_rotary_frame(&ctx, size, hardware, &mut value, vec![]);
            assert_eq!(
                rect,
                Rect::from_center_size(Pos2::new(80.0, 80.0), Vec2::splat(size.hit_side())),
                "{theme:?} {hardware} {size:?}"
            );
            extents.push(painted_dial_extent(&output, Pos2::new(80.0, 80.0)));
        }
        for pair in extents.windows(2) {
            assert!(
                pair[0] > pair[1],
                "{theme:?} hw={hardware}: dial extents not monotonic {extents:?}"
            );
        }
    }
    theme::paint_as(theme::Theme::Studio);
}
