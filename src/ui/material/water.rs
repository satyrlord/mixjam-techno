//! Aero's water: the net of light that a pool lays on its floor, and the
//! ribs inside a translucent case. Both lie very faint over the plastic,
//! below its gloss band.
use super::super::grain::{Random, soft_field};
use super::super::hardware::{panel, texture};
use eframe::egui::{self, Color32, Pos2, Rect, Vec2};

/// The side of the caustic tile, in texels.
pub(in super::super) const CAUSTIC: usize = 256;
/// The cells of seeded points along each side of the tile.
const CELLS: usize = 8;
/// How far the low field moves a sample point, in texels.
const WARP: f32 = 7.0;
/// The width of a line of light: where F2 - F1 is below this, in texels.
const LINE: f32 = 2.4;
/// The alpha of the brightest caustic texel.
pub(in super::super) const CAUSTIC_ALPHA: u8 = 16;
/// The light line of a rib: 2 pixels wide.
pub(in super::super) const RIB_LIGHT_ALPHA: u8 = 6;
/// The dark line of a rib: 1 pixel wide.
pub(in super::super) const RIB_DARK_ALPHA: u8 = 8;
/// The rib pitch, in physical pixels.
const RIB_STEP: f32 = 6.0;
/// The share of the height where the light starts to show: the foot of the
/// gloss band.
const LIFT_START: f32 = 0.45;
/// The share of the height where the light is at full strength.
const LIFT_FULL: f32 = 0.75;

/// How strong the caustics and the light rib line are at `share` of a
/// surface's height, from 0 to 1. Light settles toward the floor; the gloss
/// band above keeps clear, so text there keeps its contrast.
pub(in super::super) fn lift(share: f32) -> f32 {
    ((share - LIFT_START) / (LIFT_FULL - LIFT_START)).clamp(0.0, 1.0)
}

/// Seeded points scattered on a wrapped grid, and a low smooth field that
/// bends the space between them so the cells look liquid.
pub(super) struct Caustic {
    points: Vec<Vec2>,
    warp: [Vec<f32>; 2],
}

impl Caustic {
    pub(super) fn new(seed: u64) -> Self {
        let mut random = Random(seed);
        let points = (0..CELLS * CELLS)
            .map(|_| Vec2::new(random.unit(), random.unit()))
            .collect();
        let warp = [
            soft_field([CELLS, CELLS], seed ^ 0x5a17),
            soft_field([CELLS, CELLS], seed ^ 0x0ca5),
        ];
        Self { points, warp }
    }

    /// The low field at `at`, in cells, smoothly between the grid values.
    fn bend(&self, values: &[f32], at: Pos2) -> f32 {
        let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
        let (x, y) = (at.x.floor(), at.y.floor());
        let (u, v) = (smooth(at.x - x), smooth(at.y - y));
        let value = |dx: f32, dy: f32| {
            let column = (x + dx).rem_euclid(CELLS as f32) as usize;
            let row = (y + dy).rem_euclid(CELLS as f32) as usize;
            values[row * CELLS + column]
        };
        let top = egui::lerp(value(0.0, 0.0)..=value(1.0, 0.0), u);
        let bottom = egui::lerp(value(0.0, 1.0)..=value(1.0, 1.0), u);
        egui::lerp(top..=bottom, v)
    }

    /// The distances from `at`, in cells, to the nearest and the second
    /// nearest point, across the wrapped edges.
    fn nearest(&self, at: Pos2) -> (f32, f32) {
        let (x, y) = (at.x.floor(), at.y.floor());
        let mut best = (f32::INFINITY, f32::INFINITY);
        for index in 0..9 {
            let cell = Vec2::new(x + (index % 3) as f32 - 1.0, y + (index / 3) as f32 - 1.0);
            let column = cell.x.rem_euclid(CELLS as f32) as usize;
            let row = cell.y.rem_euclid(CELLS as f32) as usize;
            let distance = (cell + self.points[row * CELLS + column] - at.to_vec2()).length();
            if distance < best.0 {
                best = (distance, best.0);
            } else if distance < best.1 {
                best.1 = distance;
            }
        }
        best
    }

    /// The light at `at`, in texels of the tile: 1 on a line, 0 between.
    pub(super) fn light(&self, at: Pos2) -> f32 {
        let scale = CAUSTIC as f32 / CELLS as f32;
        let cells = Pos2::new(at.x / scale, at.y / scale);
        let shift = Vec2::new(
            self.bend(&self.warp[0], cells),
            self.bend(&self.warp[1], cells),
        );
        let (first, second) = self.nearest(cells + shift * (WARP / scale));
        let gap = (second - first) * scale;
        (1.0 - gap / LINE).max(0.0).powi(2)
    }
}

/// The caustic tile for `seed`: white light in premultiplied texels, alpha
/// only, that repeats without a seam.
pub(in super::super) fn caustic_tile(seed: u64) -> egui::ColorImage {
    let caustic = Caustic::new(seed);
    texture::sampled([CAUSTIC, CAUSTIC], |at| [caustic.light(at) * 255.0; 4])
}

/// The caustics and ribs over a plastic surface that `theme::plastic`
/// painted on `rect` with corners of `radius`. They stay inside its rim.
pub(in super::super) fn paint_water(painter: &egui::Painter, rect: Rect, radius: f32) {
    let rect = egui::emath::GuiRounding::round_to_pixels(rect, painter.pixels_per_point());
    let face = rect.shrink(0.5);
    let inner = rect.shrink(2.0);
    if inner.width() < 4.0 || inner.height() < 4.0 {
        return;
    }
    let radius = (radius - 2.0).max(0.0);
    let share = |y: f32| (y - face.top()) / face.height();
    let mut rows = panel::pool_rows(inner, radius, 1);
    rows.extend([LIFT_START, LIFT_FULL].map(|at| face.top() + face.height() * at));
    rows.retain(|y| (inner.top()..=inner.bottom()).contains(y));
    rows.sort_by(f32::total_cmp);
    rows.dedup();
    let strength = |point: Pos2| {
        let alpha = f32::from(CAUSTIC_ALPHA) * lift(share(point.y));
        Color32::from_white_alpha(alpha.round() as u8)
    };
    painter.add(caustics(painter, inner, radius, &rows, strength));
    painter.add(ribs(painter, inner, radius, &rows, share));
}

/// The caustic tile over `inner`, fixed to the screen, at the `strength`
/// of each point.
fn caustics(
    painter: &egui::Painter,
    inner: Rect,
    radius: f32,
    rows: &[f32],
    strength: impl Fn(Pos2) -> Color32,
) -> egui::Mesh {
    let tile = texture::texture(
        painter.ctx(),
        texture::Key {
            part: "aero-caustic",
            size: [CAUSTIC, CAUSTIC],
            variant: 0,
        },
        egui::TextureOptions::NEAREST_REPEAT,
        |_| caustic_tile(0xa9e0),
    );
    let mut mesh = panel::rounded_mesh(inner, radius, rows, 1, strength);
    let pixels = painter.pixels_per_point();
    for vertex in &mut mesh.vertices {
        vertex.uv = (vertex.pos.to_vec2() * pixels / CAUSTIC as f32).to_pos2();
    }
    mesh.texture_id = tile.id();
    mesh
}

/// Vertical ribs over `inner`, fixed to the screen every `RIB_STEP` pixels:
/// a light line that fades in by `lift`, then a dark line the full height.
fn ribs(
    painter: &egui::Painter,
    inner: Rect,
    radius: f32,
    rows: &[f32],
    share: impl Fn(f32) -> f32,
) -> egui::Mesh {
    let pixels = painter.pixels_per_point();
    let pixel = 1.0 / pixels;
    // The outline across: `span` of the rect turned on its side.
    let turned = Rect::from_min_max(
        Pos2::new(inner.top(), inner.left()),
        Pos2::new(inner.bottom(), inner.right()),
    );
    let mut mesh = egui::Mesh::default();
    let first = (inner.left() * pixels / RIB_STEP).ceil() * RIB_STEP;
    let mut column = first;
    while (column + 3.0) / pixels <= inner.right() {
        let left = column / pixels;
        let (top, bottom) = {
            let (a_top, a_bottom) = panel::span(turned, radius, left);
            let (b_top, b_bottom) = panel::span(turned, radius, left + 3.0 * pixel);
            (a_top.max(b_top), a_bottom.min(b_bottom))
        };
        if bottom > top {
            let light = |y: f32| {
                let alpha = f32::from(RIB_LIGHT_ALPHA) * lift(share(y));
                Color32::from_white_alpha(alpha.round() as u8)
            };
            let heights: Vec<f32> = std::iter::once(top)
                .chain(rows.iter().copied().filter(|y| (top..=bottom).contains(y)))
                .chain(std::iter::once(bottom))
                .collect();
            strip(&mut mesh, left..=left + 2.0 * pixel, &heights, light);
            let dark = Color32::from_black_alpha(RIB_DARK_ALPHA);
            strip(
                &mut mesh,
                left + 2.0 * pixel..=left + 3.0 * pixel,
                &[top, bottom],
                |_| dark,
            );
        }
        column += RIB_STEP;
    }
    mesh
}

/// A vertical strip across `x`, through `heights`, colored by height.
fn strip(
    mesh: &mut egui::Mesh,
    x: std::ops::RangeInclusive<f32>,
    heights: &[f32],
    color: impl Fn(f32) -> Color32,
) {
    let start = mesh.vertices.len() as u32;
    for (row, y) in heights.iter().copied().enumerate() {
        mesh.colored_vertex(Pos2::new(*x.start(), y), color(y));
        mesh.colored_vertex(Pos2::new(*x.end(), y), color(y));
        if row > 0 {
            panel::join_rows(mesh, start / 2 + row as u32, 1);
        }
    }
}

/// The colors a plastic chassis of `fill` shows down its height, with the
/// caustics' brightest texel and the ribs: the points where text on it has
/// its least contrast.
#[cfg(test)]
pub(in super::super) fn chassis_points(fill: Color32) -> Vec<Color32> {
    use super::super::theme::{PLASTIC_GLOSS, PLASTIC_LIGHT, PLASTIC_SHADE};
    let top = fill.lerp_to_gamma(Color32::WHITE, PLASTIC_LIGHT);
    let bottom = fill.lerp_to_gamma(Color32::BLACK, PLASTIC_SHADE);
    let dark = Color32::from_black_alpha(RIB_DARK_ALPHA);
    let mut points = Vec::new();
    for step in 0..=60 {
        let share = step as f32 / 60.0;
        let mut base = top.lerp_to_gamma(bottom, share);
        if share <= LIFT_START {
            base = base.blend(Color32::from_white_alpha(PLASTIC_GLOSS));
        }
        let light =
            |alpha: u8| Color32::from_white_alpha((f32::from(alpha) * lift(share)).round() as u8);
        points.push(
            base.blend(light(RIB_LIGHT_ALPHA))
                .blend(light(CAUSTIC_ALPHA)),
        );
        points.push(base.blend(dark));
    }
    points
}
