use super::super::controls;
use super::super::mixer;
use super::super::theme::{self, Theme, with_hardware};
use super::fader::{fader_cap_image, slider_cap_image};
use super::panel::PANEL_RADIUS;
use super::raster::render_ui;
use eframe::egui::{self, Color32, Pos2, Rect, Vec2};
use mixjam_techno::application::db_to_amplitude;

const ROOM: Color32 = Color32::from_rgb(18, 20, 23);

fn luminance(color: Color32) -> f32 {
    let [red, green, blue, _] = color.to_array().map(f32::from);
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

fn pixel(image: &egui::ColorImage, x: f32, y: f32) -> Color32 {
    let col = (x.round() as usize).min(image.width() - 1);
    let row = (y.round() as usize).min(image.height() - 1);
    image.pixels[row * image.width() + col]
}

fn max_luma_in_row(image: &egui::ColorImage, x0: usize, x1: usize, y: usize) -> (usize, f32) {
    (x0..=x1)
        .map(|x| (x, luminance(image.pixels[y * image.width() + x])))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or((x0, 0.0))
}

fn drag_horizontal(ctx: &egui::Context, hardware: bool, target_x: f32) -> (f64, f32) {
    let (mut slider_val, mut pan_val) = (0.5_f64, 0.0_f32);
    let slider_rect = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(140.0, 20.0));
    let pan_rect = Rect::from_min_size(Pos2::new(20.0, 60.0), Vec2::new(100.0, 16.0));
    let mut step = |events| {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(200.0, 120.0))),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let mut draw = |ui: &mut egui::Ui| {
                    ui.scope_builder(egui::UiBuilder::new().max_rect(slider_rect), |ui| {
                        ui.spacing_mut().slider_width = slider_rect.width();
                        controls::slider(ui, &mut slider_val, 0.0..=1.0, "Drag slider");
                    });
                    mixer::pan_slider(ui, pan_rect, 1.0, "Track 1", &mut pan_val, false);
                };
                if hardware {
                    with_hardware(|| draw(ui));
                } else {
                    draw(ui);
                }
            });
        });
    };
    step(vec![]);
    let press = |pos: Pos2, pressed: bool| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    for y in [slider_rect.center().y, pan_rect.center().y] {
        let start = Pos2::new(70.0, y);
        let end = Pos2::new(target_x, y);
        step(vec![egui::Event::PointerMoved(start), press(start, true)]);
        step(vec![egui::Event::PointerMoved(end), press(end, false)]);
    }
    (slider_val, pan_val)
}

#[test]
fn the_continuous_slider_cap_matches_native_endpoints() {
    let ctx = egui::Context::default();
    theme::adopt(&ctx, Theme::Studio);
    for mut value in [0.0, 1.0] {
        let mut slider = Rect::NOTHING;
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                with_hardware(|| {
                    ui.visuals_mut().handle_shape =
                        egui::style::HandleShape::Rect { aspect_ratio: 0.75 };
                    slider = controls::slider(ui, &mut value, 0.0..=1.0, "Pitch").rect;
                });
            });
        });
        let cap = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Mesh(mesh) if mesh.texture_id != egui::TextureId::default() => {
                    Some(mesh.calc_bounds().center().x)
                }
                _ => None,
            })
            .expect("The hardware slider paints a cap texture.");
        let native_inset = slider.height() * 0.3;
        let endpoint = if value == 0.0 {
            slider.left() + native_inset
        } else {
            slider.right() - native_inset
        };
        assert!(
            (cap - endpoint).abs() <= 0.51,
            "The cap at {value} sits at {cap:.2} instead of the native endpoint {endpoint:.2}."
        );
    }
}

#[test]
fn the_fader_cap_stays_in_its_slot_at_both_ends() {
    let rail = Rect::from_min_max(Pos2::new(40.0, 40.0), Pos2::new(72.0, 160.0));
    let draw_gain = |gain_value: f32| {
        render_ui([120, 220], ROOM, |ui| {
            with_hardware(|| {
                let painter = ui.painter().clone();
                super::panel::panel(
                    &painter,
                    Rect::from_min_max(Pos2::new(8.0, 8.0), Pos2::new(112.0, 212.0)),
                    PANEL_RADIUS,
                );
                let mut gain = gain_value;
                mixer::gain_rail(ui, 1.0, rail, "Track 1", &mut gain);
            });
        })
    };
    let bottom = draw_gain(0.0);
    let top = draw_gain(db_to_amplitude(12.0));
    assert!(
        luminance(pixel(&bottom, rail.center().x, rail.bottom())) > 215.0,
        "white index sits at the bottom end of the slot"
    );
    assert!(
        luminance(pixel(&bottom, rail.center().x, rail.top())) < 18.0,
        "dark slot remains visible at the top when at silence"
    );
    assert!(
        luminance(pixel(&top, rail.center().x, rail.top())) > 215.0,
        "white index sits at the top end of the slot"
    );
    assert!(
        luminance(pixel(&top, rail.center().x, rail.bottom())) < 18.0,
        "dark slot remains visible at the bottom when at +12 dB"
    );

    let draw_sliders = |fraction: f64| {
        render_ui([220, 160], ROOM, |ui| {
            with_hardware(|| {
                let painter = ui.painter().clone();
                super::panel::panel(
                    &painter,
                    Rect::from_min_max(Pos2::new(8.0, 8.0), Pos2::new(212.0, 152.0)),
                    PANEL_RADIUS,
                );
                let mut pan = (fraction as f32) * 2.0 - 1.0;
                mixer::pan_slider(
                    ui,
                    Rect::from_min_size(Pos2::new(24.0, 24.0), Vec2::new(140.0, 16.0)),
                    1.0,
                    "Track 1",
                    &mut pan,
                    false,
                );
                let mut slider = fraction;
                ui.scope_builder(
                    egui::UiBuilder::new().max_rect(Rect::from_min_size(
                        Pos2::new(24.0, 60.0),
                        Vec2::new(140.0, 20.0),
                    )),
                    |ui| {
                        ui.spacing_mut().slider_width = 140.0;
                        controls::slider(ui, &mut slider, 0.0..=1.0, "Pitch");
                    },
                );
                let mut stepped = if fraction < 0.5 { 2.0 } else { 8.0 };
                controls::stepped_slider(
                    ui,
                    Rect::from_min_size(Pos2::new(24.0, 100.0), Vec2::new(164.0, 24.0)),
                    &mut stepped,
                    &[2.0, 4.0, 8.0],
                    "Speed",
                    false,
                    Some(4.0),
                );
            });
        })
    };
    let low = draw_sliders(0.0);
    let high = draw_sliders(1.0);
    for row in [32usize, 70, 112] {
        let (low_x, low_luma) = max_luma_in_row(&low, 24, 164, row);
        let (high_x, high_luma) = max_luma_in_row(&high, 24, 164, row);
        assert!(low_luma > 180.0, "row {row} low index missing: {low_luma}");
        assert!(
            high_luma > 180.0,
            "row {row} high index missing: {high_luma}"
        );
        assert!(
            (28..=45).contains(&low_x),
            "row {row} low index x={low_x} out of left end"
        );
        assert!(
            (132..=160).contains(&high_x),
            "row {row} high index x={high_x} out of right end"
        );
    }

    let flat_ctx = egui::Context::default();
    theme::adopt(&flat_ctx, Theme::Studio);
    let hw_ctx = egui::Context::default();
    theme::adopt(&hw_ctx, Theme::Studio);
    assert_eq!(
        drag_horizontal(&hw_ctx, true, 105.0),
        drag_horizontal(&flat_ctx, false, 105.0)
    );
}

#[test]
fn the_fader_cap_is_lit_from_above() {
    let fader = fader_cap_image(1.0, 1.0);
    let (fc_x, fc_y) = (fader.width() as f32 / 2.0, fader.height() as f32 / 2.0);
    let top_slope = luminance(pixel(&fader, fc_x, fc_y - 17.5));
    let bottom_slope = luminance(pixel(&fader, fc_x, fc_y + 17.5));
    assert!(
        top_slope > bottom_slope + 20.0,
        "fader upper slope {top_slope:.1} should be lighter than lower {bottom_slope:.1}"
    );
    let white_line = luminance(pixel(&fader, fc_x, fc_y));
    let beside_line = luminance(pixel(&fader, fc_x, fc_y + 4.0));
    assert!(
        white_line > beside_line + 100.0,
        "fader index {white_line:.1} vs body {beside_line:.1}"
    );
    let ridge_x = fc_x as usize;
    let ridge_top = fc_y as usize - 16;
    let ridge_bottom = fc_y as usize - 8;
    let ridge_lumas: Vec<f32> = (ridge_top..=ridge_bottom)
        .map(|row| luminance(fader.pixels[row * fader.width() + ridge_x]))
        .collect();
    let min_ridge = ridge_lumas.iter().copied().fold(f32::INFINITY, f32::min);
    let max_ridge = ridge_lumas
        .iter()
        .copied()
        .fold(f32::NEG_INFINITY, f32::max);
    assert!(
        max_ridge > min_ridge + 12.0,
        "fader ridge contrast {max_ridge:.1} vs {min_ridge:.1}"
    );
    let shadow_px = pixel(&fader, fc_x + 16.0, fc_y + 22.0);
    let clear_px = pixel(&fader, fc_x - 18.0, fc_y - 23.0);
    assert!(shadow_px.a() > 20, "fader shadow should appear lower-right");
    assert_eq!(
        clear_px.a(),
        0,
        "fader upper-left outside should stay clear"
    );

    let slider = slider_cap_image(1.0, 1.0);
    let (sc_x, sc_y) = (slider.width() as f32 / 2.0, slider.height() as f32 / 2.0);
    let upper = luminance(pixel(&slider, sc_x - 3.0, sc_y - 5.0));
    let lower = luminance(pixel(&slider, sc_x + 3.0, sc_y + 5.0));
    assert!(
        upper > lower + 20.0,
        "slider top {upper:.1} should be lighter than bottom {lower:.1}"
    );
    let center_line = luminance(pixel(&slider, sc_x, sc_y));
    let shoulder = luminance(pixel(&slider, sc_x + 3.0, sc_y));
    assert!(
        center_line > shoulder + 100.0,
        "slider index {center_line:.1} vs body {shoulder:.1}"
    );
    assert!(pixel(&slider, sc_x + 6.0, sc_y + 8.0).a() > 20);
    assert_eq!(pixel(&slider, sc_x - 7.0, sc_y - 9.0).a(), 0);
}

#[test]
#[ignore = "writes an image to look at"]
fn fader_sheet() {
    let image = render_ui([520, 260], ROOM, |ui| {
        with_hardware(|| {
            let painter = ui.painter().clone();
            super::panel::panel(
                &painter,
                Rect::from_min_max(Pos2::new(14.0, 14.0), Pos2::new(506.0, 246.0)),
                PANEL_RADIUS,
            );
            for (idx, mut gain) in [0.0_f32, 1.0, db_to_amplitude(12.0)]
                .into_iter()
                .enumerate()
            {
                let x = 44.0 + idx as f32 * 56.0;
                let rail = Rect::from_min_max(Pos2::new(x, 42.0), Pos2::new(x + 32.0, 184.0));
                mixer::gain_rail(ui, 1.0, rail, &format!("Fader {idx}"), &mut gain);
            }
            for (idx, mut pan) in [-1.0_f32, 0.0, 1.0].into_iter().enumerate() {
                let y = 40.0 + idx as f32 * 28.0;
                mixer::pan_slider(
                    ui,
                    Rect::from_min_size(Pos2::new(236.0, y), Vec2::new(110.0, 16.0)),
                    1.0,
                    &format!("Pan {idx}"),
                    &mut pan,
                    idx == 1,
                );
            }
            for (idx, mut val) in [0.0_f64, 0.5, 1.0].into_iter().enumerate() {
                let y = 132.0 + idx as f32 * 26.0;
                ui.scope_builder(
                    egui::UiBuilder::new().max_rect(Rect::from_min_size(
                        Pos2::new(236.0, y),
                        Vec2::new(110.0, 20.0),
                    )),
                    |ui| {
                        ui.spacing_mut().slider_width = 110.0;
                        let resp = controls::slider(ui, &mut val, 0.0..=1.0, &format!("S {idx}"));
                        if idx == 1 {
                            resp.request_focus();
                        }
                    },
                );
            }
            let choices = [80.0, 100.0, 120.0, 140.0];
            for (idx, (mut val, labels, enabled)) in [
                (120.0, true, true),
                (100.0, false, true),
                (140.0, false, false),
            ]
            .into_iter()
            .enumerate()
            {
                let y = 40.0 + idx as f32 * 56.0;
                ui.scope_builder(
                    egui::UiBuilder::new().max_rect(Rect::from_min_size(
                        Pos2::new(370.0, y),
                        Vec2::new(120.0, 36.0),
                    )),
                    |ui| {
                        if !enabled {
                            ui.disable();
                        }
                        controls::stepped_slider(
                            ui,
                            Rect::from_min_size(Pos2::new(370.0, y), Vec2::new(120.0, 32.0)),
                            &mut val,
                            &choices,
                            &format!("Step {idx}"),
                            labels,
                            Some(120.0),
                        );
                    },
                );
            }
        });
    });
    let path = std::env::var_os("MIXJAM_FADER_SHEET")
        .map_or_else(|| std::env::temp_dir().join("fader-sheet.bmp"), Into::into);
    super::super::write_bmp(&path, &image).expect("the sheet is written");
    eprintln!("fader sheet: {}", path.display());
}
