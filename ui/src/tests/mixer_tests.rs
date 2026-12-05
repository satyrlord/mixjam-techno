//! Mixer: strips, summaries, master visibility, switches, wheel input and FX sends.

use super::*;

mod fx_deep_edit;
mod hardware;
mod labels_and_export;
mod mixer_strip;
fn seed_fx_demo_buses(app: &mut MixJamApp) {
    use mixjam_techno::application::fx::{Aetherform, Echoform, Emberform, Module};
    let mut buses = app.session.project().fx;
    buses.buses[0].module = Module::EchoformDelay(Echoform::default());
    buses.buses[1].module = Module::AetherformReverb(Aetherform::default());
    buses.buses[2].module = Module::EmberformDrive(Emberform::default());
    app.session.edit(EditCommand::SetEffects(buses)).unwrap();
}

fn fx_rack_test_frame(size: Vec2) -> (egui::Context, MixJamApp, egui::FullOutput) {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.boards.module = BottomModule::FxReturns;
    seed_fx_demo_buses(&mut app);
    ctx.data_mut(|data| {
        data.remove::<egui::containers::panel::PanelState>(egui::Id::new("sounds"));
    });
    let mut output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
    for _ in 0..3 {
        output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
    }
    (ctx, app, output)
}

fn fx_deep_edit_test_frame(
    size: Vec2,
    bus_index: usize,
) -> (egui::Context, MixJamApp, egui::FullOutput) {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    ctx.style_mut(|style| style.animation_time = 0.0);
    app.set_layout(|layout| layout.boards = false);
    seed_fx_demo_buses(&mut app);
    app.fx_deep_edit = Some(bus_index);
    let mut output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
    for _ in 0..2 {
        output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
    }
    (ctx, app, output)
}

fn count_fx_rack_rails(output: &egui::FullOutput, board_rect: Rect) -> usize {
    let channel_fill = Color32::from_rgb(22, 24, 28);
    output
        .shapes
        .iter()
        .filter(|s| {
            matches!(
                &s.shape,
                egui::Shape::Rect(rect)
                    if rect.fill == channel_fill
                        && board_rect.contains_rect(rect.rect)
                        && rect.rect.width() > 500.0
                        && (4.0..=6.0).contains(&rect.rect.height())
            )
        })
        .count()
}

fn has_marine_flat_frame(output: &egui::FullOutput, board_rect: Rect) -> bool {
    let body = controls::Palette::Marine.body();
    let accent = controls::Palette::Marine.accent();
    output.shapes.iter().any(|s| match &s.shape {
        egui::Shape::Rect(rect) => {
            rect.fill == body && rect.rect.width() > 500.0 && board_rect.contains_rect(rect.rect)
        }
        egui::Shape::LineSegment { points, stroke } => {
            stroke.color == accent
                && (points[1].x - points[0].x).abs() > 500.0
                && board_rect.contains(points[0])
                && board_rect.contains(points[1])
        }
        _ => false,
    })
}

fn container_control_rects(
    output: &egui::FullOutput,
    container: Rect,
    surface_name: &str,
) -> Vec<(String, Rect)> {
    use egui::accesskit::Role;
    screen(output)
        .nodes()
        .filter_map(|node| {
            let label = node.node().label()?;
            if label == surface_name
                || matches!(
                    node.role(),
                    Role::GenericContainer | Role::ScrollBar | Role::Label | Role::Window
                )
            {
                return None;
            }
            let rect = node.rect();
            container
                .expand(1.0)
                .intersects(rect)
                .then(|| (label.to_owned(), rect))
        })
        .collect()
}

fn assert_controls_contained_and_disjoint(
    container: Rect,
    controls: &[(String, Rect)],
    context: &str,
) {
    let outer = container.expand(1.0);
    for (name, rect) in controls {
        assert!(outer.contains_rect(*rect), "{context} {name}: {rect:?}");
    }
    for i in 0..controls.len() {
        for j in (i + 1)..controls.len() {
            assert!(
                !controls[i]
                    .1
                    .shrink(0.5)
                    .intersects(controls[j].1.shrink(0.5)),
                "{context}: {} ({:?}) overlaps {} ({:?})",
                controls[i].0,
                controls[i].1,
                controls[j].0,
                controls[j].1,
            );
        }
    }
}

fn fx_deep_edit_control_rects(output: &egui::FullOutput) -> Vec<(String, Rect)> {
    use egui::accesskit::Role;
    screen(output)
        .nodes()
        .filter_map(|node| {
            let label = node.node().label()?;
            let opener = label
                .strip_prefix("Deep edit FX ")
                .is_some_and(|bus| bus.parse::<usize>().is_ok());
            if label == fx::DEEP_EDIT_TITLE
                || opener
                || matches!(
                    node.role(),
                    Role::GenericContainer | Role::ScrollBar | Role::Label | Role::Window
                )
                || (!label.starts_with("Deep edit") && !label.contains(fx::DEEP_EDIT_TITLE))
            {
                return None;
            }
            Some((label.to_owned(), node.rect()))
        })
        .collect()
}

fn fx_hardware_shape_counts(output: &egui::FullOutput, board_rect: Rect) -> (usize, usize, usize) {
    let mut displays_in_board = 0;
    let mut knobs_in_board = 0;
    let mut textured_outside_board = 0;
    for shape in &output.shapes {
        let (rect, texture_id, fill) = match &shape.shape {
            egui::Shape::Rect(rect) => (rect.rect, rect.fill_texture_id(), Some(rect.fill)),
            egui::Shape::Mesh(mesh) => (mesh.calc_bounds(), mesh.texture_id, None),
            _ => continue,
        };
        if board_rect.contains_rect(rect) {
            if fill == Some(theme::HARDWARE_DISPLAY) {
                displays_in_board += 1;
            }
            if texture_id != egui::TextureId::default()
                && rect.width() < 100.0
                && rect.height() < 100.0
            {
                knobs_in_board += 1;
            }
        } else if texture_id != egui::TextureId::default() {
            textured_outside_board += 1;
        }
    }
    (displays_in_board, knobs_in_board, textured_outside_board)
}
