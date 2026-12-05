//! The displays of the hardware: a window cut into the panel with a dark
//! bezel, a black face with the bezel's shadow along its top, and a faint
//! glass over the values and traces.
use super::super::theme::HARDWARE_DISPLAY;
use super::lamp::smooth;
use super::panel::{pool_rows, rounded_mesh, snap};
use eframe::egui::epaint::tessellator::path;
use eframe::egui::epaint::{PathShape, PathStroke};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};

/// The corner radius of a value window.
pub(in super::super) const WELL_RADIUS: f32 = 2.0;
/// The corner radius of a scope display.
pub(in super::super) const SCOPE_RADIUS: f32 = 4.0;
/// The bezel around the face: its width and color.
const BEZEL: f32 = 2.0;
const BEZEL_COLOR: Color32 = Color32::from_rgb(14, 15, 17);
/// The bezel's shadow on the face fades over these points, and stops below
/// the last one.
const SHADOW_FADE: f32 = 3.0;
const SHADOW_DEPTH: f32 = 12.0;
/// The tint of the glass: the lamp, a little cool.
const GLASS: [f32; 3] = [235.0, 242.0, 255.0];
/// Mesh steps of the glass, in points (clamped so vertex counts stay small
/// while smooth vertex interpolation preserves the sheen and slant band).
const GLASS_STEP: f32 = 16.0;
const GLASS_MIN_COLUMNS: u32 = 12;
const GLASS_MAX_COLUMNS: u32 = 32;
const GLASS_MIN_ROWS: usize = 4;
const GLASS_MAX_ROWS: usize = 10;

/// A value window in the panel: the recess, then glass over what the caller
/// draws in it.
pub(in super::super) fn well(ui: &egui::Ui, rect: Rect) {
    recess(ui.painter(), rect, WELL_RADIUS);
    glass(ui, rect, WELL_RADIUS);
}

/// The window cut into the panel: the bezel and its cut edge, the black face,
/// and the bezel's shadow on the top of the face.
pub(in super::super) fn recess(painter: &egui::Painter, rect: Rect, radius: f32) {
    let rect = snap(painter, rect);
    let bevel_margin = BEZEL + 1.0 + 1.0 / painter.ctx().pixels_per_point();
    if !painter.clip_rect().intersects(rect.expand(bevel_margin)) {
        return;
    }
    let bezel = rect.expand(BEZEL);
    painter.rect_filled(bezel, radius + BEZEL, BEZEL_COLOR);
    paint_cut(painter, rect, radius);
    painter.rect_filled(rect, radius, HARDWARE_DISPLAY);
    paint_shadow(painter, rect, radius);
}

/// The glass of a display, on a layer just above the caller's, so that it
/// lies over the values and traces drawn after it.
pub(in super::super) fn glass(ui: &egui::Ui, rect: Rect, radius: f32) {
    let rect = snap(ui.painter(), rect);
    if !ui.clip_rect().intersects(rect) {
        return;
    }
    let parent = ui.layer_id();
    let layer = egui::LayerId::new(parent.order, parent.id.with("hardware-glass"));
    ui.ctx().set_sublayer(parent, layer);
    let painter = ui.painter().clone().with_layer_id(layer);
    paint_glass(&painter, rect, radius);
}

/// A trace on a scope: a soft wide line, and one bright core over it.
pub(in super::super) fn trace(painter: &egui::Painter, points: Vec<Pos2>, color: Color32) {
    painter.add(egui::Shape::line(
        points.clone(),
        Stroke::new(5.0_f32, color.gamma_multiply(0.18)),
    ));
    painter.add(egui::Shape::line(points, Stroke::new(1.4_f32, core(color))));
}

/// The core of a trace: its color, nearer to white, at the same opacity.
fn core(color: Color32) -> Color32 {
    let [red, green, blue, alpha] = color.to_srgba_unmultiplied();
    Color32::from_rgb(red, green, blue)
        .lerp_to_gamma(Color32::WHITE, 0.3)
        .gamma_multiply_u8(alpha)
}

/// The cut edge around the bezel: shaded on the top and left, where it
/// faces away from the lamp, and lit along the bottom.
fn paint_cut(painter: &egui::Painter, face: Rect, radius: f32) {
    let ring = BEZEL + 0.4;
    let mut points = Vec::new();
    path::rounded_rectangle(&mut points, face.expand(ring), (radius + ring).into());
    let stroke = PathStroke::new_uv(1.0_f32, move |_, point| {
        let down = (point.y - face.top()) / face.height().max(1.0);
        let across = (point.x - face.left()) / face.width().max(1.0);
        let low = smooth(0.0, 1.0, 0.75 * down + 0.25 * across);
        let lit = (51.0 * low).round() as u8;
        let alpha = (153.0 - 102.0 * low).round() as u8;
        Color32::from_rgba_premultiplied(lit, lit, lit, alpha)
    });
    painter.add(PathShape::closed_line(points, stroke));
}

/// The bezel's shadow: dark at the top of the face, gone a few points down.
fn paint_shadow(painter: &egui::Painter, face: Rect, radius: f32) {
    let depth = SHADOW_DEPTH.min(face.height());
    let band = Rect::from_min_max(face.min, Pos2::new(face.right(), face.top() + depth));
    // Sample rows across the exponential decay; vertex colors blend between them.
    let rows = pool_rows(band, radius, 6);
    painter.add(rounded_mesh(face, radius, &rows, 1, |point| {
        let below = (point.y - face.top()).max(0.0);
        Color32::from_black_alpha((140.0 * (-below / SHADOW_FADE).exp()).round() as u8)
    }));
}

/// The glass: a faint sheen on the top half, and one slanted reflection of
/// the lamp near the left.
fn paint_glass(painter: &egui::Painter, rect: Rect, radius: f32) {
    let middle_rows =
        ((rect.height() / GLASS_STEP).ceil() as usize).clamp(GLASS_MIN_ROWS, GLASS_MAX_ROWS);
    let rows = pool_rows(rect, radius, middle_rows);
    let columns =
        ((rect.width() / GLASS_STEP).ceil() as u32).clamp(GLASS_MIN_COLUMNS, GLASS_MAX_COLUMNS);
    painter.add(rounded_mesh(rect, radius, &rows, columns, |point| {
        let share = glass_share(rect, point);
        let [red, green, blue] = GLASS.map(|level| (level * share).round() as u8);
        Color32::from_rgba_premultiplied(red, green, blue, (255.0 * share).round() as u8)
    }));
}

/// How much of the glass tint covers `point`.
pub(in super::super) fn glass_share(rect: Rect, point: Pos2) -> f32 {
    let (width, height) = (rect.width(), rect.height());
    let (x, y) = (point.x - rect.left(), point.y - rect.top());
    let slant = x + 0.9 * y;
    let band = smooth(0.06 * width, 0.10 * width, slant)
        * (1.0 - smooth(0.20 * width, 0.34 * width, slant));
    let sheen = 1.0 - smooth(0.0, height / 2.0, y);
    0.028 * band + 0.030 * sheen
}
