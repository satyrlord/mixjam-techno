use super::super::controls::{self, contrast};
use super::super::theme::{
    self, HARDWARE_AMBER, HARDWARE_CORAL, HARDWARE_LIT, HARDWARE_VALUE, Theme, with_hardware,
};
use super::display::{self, SCOPE_RADIUS, WELL_RADIUS};
use super::lamp::rounded_box;
use super::raster::render_ui;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Vec2};

const PANEL: Color32 = Color32::from_rgb(47, 50, 54);
const SIZE: [usize; 2] = [420, 200];

fn at(image: &egui::ColorImage, index: usize) -> Pos2 {
    Pos2::new(
        (index % image.width()) as f32 + 0.5,
        (index / image.width()) as f32 + 0.5,
    )
}

/// A value window and a scope display, with `text` filling each face where
/// a value or trace would be: before the glass, as a tool draws it.
fn displays(text: Option<Color32>) -> egui::ColorImage {
    let well = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(168.0, 40.0));
    let scope = Rect::from_min_size(Pos2::new(20.0, 80.0), Vec2::new(380.0, 104.0));
    render_ui(SIZE, PANEL, |ui| {
        with_hardware(|| {
            controls::well(ui, well);
            display::recess(ui.painter(), scope, SCOPE_RADIUS);
            display::glass(ui, scope, SCOPE_RADIUS);
            if let Some(color) = text {
                ui.painter().rect_filled(well, 0.0, color);
                ui.painter().rect_filled(scope, 0.0, color);
            }
        });
    })
}

#[test]
fn display_text_keeps_its_contrast_under_the_glass() {
    let faces = [
        (
            Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(168.0, 40.0)),
            WELL_RADIUS,
        ),
        (
            Rect::from_min_size(Pos2::new(20.0, 80.0), Vec2::new(380.0, 104.0)),
            SCOPE_RADIUS,
        ),
    ];
    let inside = |point: Pos2| {
        faces
            .iter()
            .any(|(rect, radius)| rounded_box(point, *rect, *radius) < -1.0)
    };
    let face = displays(None);
    for color in [HARDWARE_VALUE, HARDWARE_AMBER, HARDWARE_CORAL, HARDWARE_LIT] {
        let text = displays(Some(color));
        let mut glazed = 0;
        for (index, (ink, ground)) in text.pixels.iter().zip(&face.pixels).enumerate() {
            if !inside(at(&text, index)) {
                continue;
            }
            let ratio = contrast(*ink, *ground);
            assert!(
                ratio >= 4.5,
                "{color:?} as {ink:?} on {ground:?}: {ratio:.2}:1"
            );
            glazed += usize::from(*ink != color);
        }
        assert!(
            glazed > 1000,
            "the glass lies over the text: {glazed} texels"
        );
    }
    // The face is black, darkest under the bezel at its top.
    let pixel = |x: usize, y: usize| face.pixels[y * SIZE[0] + x];
    assert!(pixel(100, 21).r() < pixel(100, 30).r() + 2);
    assert!(pixel(100, 50).r() < 24, "{:?}", pixel(100, 50));
}

/// The first text shape that shows `text`.
fn text_shape(output: &egui::FullOutput, text: &str) -> egui::epaint::TextShape {
    output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(shape) if shape.galley.job.text == text => Some(shape.clone()),
            _ => None,
        })
        .expect("the value shows")
}

fn studio_context() -> egui::Context {
    let ctx = egui::Context::default();
    theme::adopt(&ctx, Theme::Studio);
    let _ = ctx.run(input(vec![], egui::Modifiers::NONE), |_| {});
    ctx
}

fn input(events: Vec<egui::Event>, modifiers: egui::Modifiers) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 200.0))),
        events,
        modifiers,
        ..Default::default()
    }
}

#[test]
fn display_glass_inherits_panel_opacity() {
    let ctx = studio_context();
    let rect = Rect::from_min_size(Pos2::new(30.0, 30.0), Vec2::new(80.0, 32.0));
    let highlight = |opacity| {
        let output = ctx.run(input(vec![], egui::Modifiers::NONE), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.multiply_opacity(opacity);
                display::glass(ui, rect, WELL_RADIUS);
            });
        });
        output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Mesh(mesh) if mesh.calc_bounds() == rect => {
                    mesh.vertices.iter().map(|vertex| vertex.color.a()).max()
                }
                _ => None,
            })
            .max()
            .expect("display glass mesh")
    };
    let normal = highlight(1.0);
    assert!(normal > 0);
    assert_eq!(
        highlight(0.45),
        Color32::from_black_alpha(normal).gamma_multiply(0.45).a()
    );
}

#[test]
fn hardware_surfaces_skip_clipped_paint_and_keep_the_display_bezel() {
    let ctx = studio_context();
    let clip = Rect::from_min_max(Pos2::new(8.0, 8.0), Pos2::new(190.0, 180.0));
    let draw = |x: f32| {
        let frame = ctx.run(input(vec![], egui::Modifiers::NONE), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.set_clip_rect(clip);
                let panel = Rect::from_min_size(Pos2::new(x, 20.0), Vec2::new(80.0, 120.0));
                let display = Rect::from_min_size(Pos2::new(x, 40.0), Vec2::new(72.0, 30.0));
                super::panel::panel(ui.painter(), panel, super::panel::PANEL_RADIUS);
                display::well(ui, display);
            });
        });
        frame
            .shapes
            .into_iter()
            .filter(|shape| shape.clip_rect == clip)
            .map(|shape| shape.shape)
            .collect::<Vec<_>>()
    };
    assert!(
        draw(210.0).is_empty(),
        "Fully clipped hardware emitted shapes.",
    );
    assert!(
        draw(180.0).iter().any(|shape| {
            matches!(shape, egui::Shape::Mesh(mesh)
                if mesh.calc_bounds().size() == Vec2::new(72.0, 30.0))
        }),
        "A partly visible display must still draw its glass mesh.",
    );
    assert!(
        draw(191.0).iter().any(|shape| {
            matches!(shape, egui::Shape::Path(_))
                && shape.visual_bounding_rect().left() < clip.right()
        }),
        "The bezel can be visible while the display face is clipped.",
    );
}

/// One frame with a value window in or out of the scope. Gives the frame and
/// the id of the value.
fn value_frame(
    ctx: &egui::Context,
    events: Vec<egui::Event>,
    modifiers: egui::Modifiers,
    hardware: bool,
    value: &mut f64,
) -> (egui::FullOutput, egui::Id) {
    let mut id = egui::Id::NULL;
    let output = ctx.run(input(events, modifiers), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let mut number = || controls::number(ui, value, 0.0..=100.0, "Gain").id;
            id = if hardware {
                with_hardware(number)
            } else {
                number()
            };
        });
    });
    (output, id)
}

#[test]
fn value_wells_use_the_value_font_and_hardware_color_in_scope() {
    for (theme, hardware, hardware_color) in [
        (Theme::Studio, true, true),
        (Theme::Studio, false, false),
        (Theme::Aero, true, false),
        (Theme::Vintage, true, false),
    ] {
        let ctx = egui::Context::default();
        theme::adopt(&ctx, theme);
        let mut value = 42.0;
        let _ = value_frame(&ctx, vec![], egui::Modifiers::NONE, hardware, &mut value);
        let (output, _) = value_frame(&ctx, vec![], egui::Modifiers::NONE, hardware, &mut value);
        let shape = text_shape(&output, "42");
        let format = &shape.galley.job.sections[0].format;
        assert_eq!(
            format.font_id.family,
            theme::value_family(),
            "{theme:?}, scope {hardware}"
        );
        assert_eq!(
            shape.fallback_color == HARDWARE_VALUE,
            hardware_color,
            "{theme:?}, scope {hardware}"
        );
    }
    theme::paint_as(Theme::Studio);
}

#[test]
fn typed_entry_still_works_in_a_display() {
    let key = |key, modifiers| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    for hardware in [true, false] {
        let ctx = studio_context();
        let mut value = 10.0;
        let none = egui::Modifiers::NONE;
        let (_, id) = value_frame(&ctx, vec![], none, hardware, &mut value);
        ctx.memory_mut(|memory| memory.request_focus(id));
        let _ = value_frame(&ctx, vec![], none, hardware, &mut value);
        let command = egui::Modifiers::COMMAND;
        let typed = vec![key(egui::Key::A, command), egui::Event::Text("42".into())];
        let _ = value_frame(&ctx, typed, command, hardware, &mut value);
        let enter = vec![key(egui::Key::Enter, none)];
        let _ = value_frame(&ctx, enter, none, hardware, &mut value);
        assert_eq!(value, 42.0, "scope {hardware}: the typed value applies");
    }
}

/// Draws displays on a panel into one image to look at. Run it by name; it
/// writes `MIXJAM_DISPLAY_SHEET` or `display-sheet.bmp` in the temp folder.
#[test]
#[ignore = "writes an image to look at"]
fn display_sheet() {
    let panel = Rect::from_min_size(Pos2::new(12.0, 12.0), Vec2::new(436.0, 236.0));
    let image = render_ui([460, 260], Color32::from_rgb(18, 20, 23), |ui| {
        with_hardware(|| {
            controls::panel(ui, panel);
            let name = Rect::from_min_size(Pos2::new(40.0, 32.0), Vec2::new(168.0, 20.0));
            controls::well(ui, name);
            ui.painter().text(
                name.center(),
                Align2::CENTER_CENTER,
                "Track 1",
                FontId::new(12.0, theme::value_family()),
                HARDWARE_VALUE,
            );
            let mut gain = -9.5;
            let gain_rect = Rect::from_min_size(Pos2::new(232.0, 30.0), Vec2::new(104.0, 24.0));
            controls::well(ui, gain_rect);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(gain_rect));
            controls::value_style(&mut child);
            child.put(gain_rect, egui::DragValue::new(&mut gain).suffix(" dB"));
            let status = Rect::from_min_size(Pos2::new(352.0, 32.0), Vec2::new(76.0, 20.0));
            controls::status_well(ui, status, true);
            let points: Vec<f32> = (0..=64)
                .map(|i| (f32::from(u8::try_from(i).unwrap_or(0)) / 32.0 - 1.0) * 2.0)
                .map(f32::tanh)
                .collect();
            let scope = Rect::from_min_size(Pos2::new(40.0, 80.0), Vec2::new(388.0, 140.0));
            controls::instrument::scope_frame(ui, scope, "Drive curve", &points, HARDWARE_LIT);
        });
    });
    let path = std::env::var_os("MIXJAM_DISPLAY_SHEET").map_or_else(
        || std::env::temp_dir().join("display-sheet.bmp"),
        Into::into,
    );
    super::super::write_bmp(&path, &image).expect("the sheet is written");
    eprintln!("display sheet: {}", path.display());
}
