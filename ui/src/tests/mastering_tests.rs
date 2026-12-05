//! Mastering board: pedal switches and knobs, presets, meters, the over latch and the
//! bypass switches.

use super::*;

mod board;
mod deep_edit;
mod hardware;

fn master_board_frame(size: Vec2) -> (egui::Context, MixJamApp, egui::FullOutput) {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    ctx.style_mut(|style| style.animation_time = 0.0);
    app.boards.module = BottomModule::Mastering;
    let mut output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
    for _ in 0..3 {
        output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
    }
    (ctx, app, output)
}

fn count_master_board_shapes(
    output: &egui::FullOutput,
    board_rect: Rect,
) -> (usize, usize, usize, usize) {
    let channel_fill = Color32::from_rgb(22, 24, 28);
    let mut rails = 0;
    let mut displays = 0;
    let mut knobs = 0;
    let mut outside = 0;
    for shape in &output.shapes {
        let (rect, texture_id, fill) = match &shape.shape {
            egui::Shape::Rect(rect) => (rect.rect, rect.fill_texture_id(), Some(rect.fill)),
            egui::Shape::Mesh(mesh) => (mesh.calc_bounds(), mesh.texture_id, None),
            _ => continue,
        };
        if board_rect.contains_rect(rect) {
            if fill == Some(channel_fill)
                && rect.width() >= 200.0
                && (4.0..=6.0).contains(&rect.height())
            {
                rails += 1;
            }
            if fill == Some(theme::HARDWARE_DISPLAY) {
                displays += 1;
            }
            if texture_id != egui::TextureId::default()
                && rect.width() < 100.0
                && rect.height() < 100.0
            {
                knobs += 1;
            }
        } else if fill == Some(theme::HARDWARE_DISPLAY) || texture_id != egui::TextureId::default()
        {
            outside += 1;
        }
    }
    (rails, displays, knobs, outside)
}

fn has_indigo_flat_frame(output: &egui::FullOutput, board_rect: Rect) -> bool {
    let body = controls::Palette::Indigo.body();
    let accent = controls::Palette::Indigo.accent();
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

fn is_fixed_master_control(label: &str) -> bool {
    label.starts_with("Show ")
        || label.starts_with("Input level:")
        || label.starts_with("Output loudness:")
        || matches!(label, "Trim" | "Trim value" | "Clear OVER")
}

fn mastering_board_control_rects(
    output: &egui::FullOutput,
    board_rect: Rect,
) -> Vec<(String, Rect)> {
    use egui::accesskit::Role;
    let viewport = Rect::from_min_max(
        Pos2::new(board_rect.left() + 146.0, board_rect.top()),
        Pos2::new(board_rect.right() - 190.0, board_rect.bottom() - 32.0),
    );
    screen(output)
        .nodes()
        .filter_map(|node| {
            let label = node.node().label()?;
            if label == "Mastering board"
                || matches!(
                    node.role(),
                    Role::GenericContainer | Role::ScrollBar | Role::Label | Role::Window
                )
            {
                return None;
            }
            let rect = node.rect();
            if !board_rect.expand(1.0).intersects(rect) {
                return None;
            }
            if !is_fixed_master_control(label) && !viewport.contains_rect(rect) {
                return None;
            }
            Some((label.to_owned(), rect))
        })
        .collect()
}

fn master_deep_edit_test_frame(
    size: Vec2,
    kind: PedalKind,
) -> (egui::Context, MixJamApp, egui::FullOutput) {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    ctx.style_mut(|style| style.animation_time = 0.0);
    app.set_layout(|layout| layout.boards = false);
    app.master_deep_edit = Some(kind);
    let mut output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
    for _ in 0..2 {
        output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
    }
    (ctx, app, output)
}

fn deep_edit_control_rects(output: &egui::FullOutput) -> Vec<(String, Rect)> {
    use egui::accesskit::Role;
    screen(output)
        .nodes()
        .filter_map(|node| {
            let label = node.node().label()?;
            if label == master::DEEP_EDIT_TITLE
                || matches!(
                    node.role(),
                    Role::GenericContainer
                        | Role::ScrollBar
                        | Role::Label
                        | Role::Window
                        | Role::TitleBar
                )
                || (!label.starts_with("Deep edit") && !label.contains(master::DEEP_EDIT_TITLE))
            {
                return None;
            }
            Some((label.to_owned(), node.rect()))
        })
        .collect()
}
