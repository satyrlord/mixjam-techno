//! The light of the hardware: one lamp at the upper left of the panel, and
//! the shape math that the parts share. Distances are in the units of the
//! caller, usually physical pixels.
use eframe::egui::Vec2;
#[cfg(test)]
use eframe::egui::{Pos2, Rect};

/// The direction from a surface toward the lamp, in screen axes (y down):
/// to the left and more steeply up.
pub(super) const LAMP: Vec2 = Vec2::new(-0.55, -0.835);

/// A smooth step: 0 at or below `low`, 1 at or above `high`, with a flat
/// start and end.
pub(super) fn smooth(low: f32, high: f32, value: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The signed distance from `point` to the edge of `rect` with corners of
/// `radius`: negative inside, positive outside.
#[cfg(test)] // Until the panel uses it.
pub(super) fn rounded_box(point: Pos2, rect: Rect, radius: f32) -> f32 {
    let offset = (point - rect.center()).abs() - rect.size() / 2.0 + Vec2::splat(radius);
    offset.max(Vec2::ZERO).length() + offset.x.max(offset.y).min(0.0) - radius
}

/// The outward direction of the edge of a rounded box near `point`, from the
/// change of its distance over 0.4 units. It is zero where the distance does
/// not change, such as at the center.
#[cfg(test)] // Until the panel uses it.
pub(super) fn box_normal(point: Pos2, rect: Rect, radius: f32) -> Vec2 {
    const STEP: f32 = 0.4;
    let distance = |dx: f32, dy: f32| rounded_box(point + Vec2::new(dx, dy), rect, radius);
    let slope = Vec2::new(
        distance(STEP, 0.0) - distance(-STEP, 0.0),
        distance(0.0, STEP) - distance(0.0, -STEP),
    );
    slope.normalized()
}

/// How much a surface with the outward `normal` faces the lamp: 1 toward it,
/// -1 away from it, and 0 for a zero normal.
pub(super) fn facing(normal: Vec2) -> f32 {
    let length = normal.length();
    if length <= f32::EPSILON {
        return 0.0;
    }
    normal.dot(LAMP) / (length * LAMP.length())
}
