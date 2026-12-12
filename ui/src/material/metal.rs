//! Vintage's plates are brushed metal: the pedals' fine grain along the
//! rows, a broad sheen down the plate, and the lamp's pool at upper left.
//! Print on a plate is light, so the sheen only darkens: its bright streak
//! keeps the plate's own tone and the rest of the plate falls darker. The
//! contrast tests set each strength.
use super::super::hardware::{display, panel};
use super::super::master::{GRAIN, grain_texture, sheen};
use super::super::theme::{Material, roles};
use super::light::{Tile, light_texel, paint_tile};
use eframe::egui::{self, Pos2, Rect};

/// The sheen runs down a plate at 0.4 of the pedals' strength.
const SHEEN_SHARE: f32 = 0.4;
/// The highest value of the pedals' sheen, at its bright streak.
pub(in super::super) const SHEEN_PEAK: f32 = 0.2175;
/// The lamp's pool on a plate, as a share of the hardware panel's pool.
const POOL_SHARE: f32 = 0.25;
/// Multiplies the grain texels: the plates keep half the pedals' grain.
const GRAIN_TINT: u8 = 128;
/// Rows down the plate: the sheen's narrowest streak spans several.
const SHEEN_ROWS: usize = 64;
/// Columns across the plate, for the pool.
const POOL_COLUMNS: u32 = 16;

/// The light that the sheen and the pool add at `point` of a plate, as a
/// share of full white: negative where the sheen darkens it.
pub(in super::super) fn plate_light(rect: Rect, point: Pos2) -> f32 {
    let down = ((point.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
    SHEEN_SHARE * (sheen(down) - SHEEN_PEAK) + POOL_SHARE * panel::pool(rect, point) / 255.0
}

/// Brush the plate `rect`, whose corners have `radius`: the grain fixed to
/// the screen, then the sheen and the pool.
pub(in super::super) fn paint_plate(painter: &egui::Painter, rect: Rect, radius: f32) {
    if !rect.is_positive() {
        return;
    }
    let tint =
        egui::Color32::from_rgba_premultiplied(GRAIN_TINT, GRAIN_TINT, GRAIN_TINT, GRAIN_TINT);
    paint_tile(
        painter,
        rect,
        radius,
        Tile {
            tint,
            ..Tile::fixed(grain_texture(painter.ctx()), GRAIN)
        },
    );
    let rows = panel::pool_rows(rect, radius, SHEEN_ROWS);
    painter.add(panel::rounded_mesh(
        rect,
        radius,
        &rows,
        POOL_COLUMNS,
        |point| light_texel(plate_light(rect, point)),
    ));
}

/// `color` under a light texel of `amount`, as the painter blends it.
#[cfg(test)]
pub(in super::super) fn lit_by(color: egui::Color32, amount: f32) -> egui::Color32 {
    let texel = light_texel(amount);
    if amount > 0.0 {
        egui::Color32::from_rgb(
            color.r().saturating_add(texel.r()),
            color.g().saturating_add(texel.g()),
            color.b().saturating_add(texel.b()),
        )
    } else {
        color.blend(texel)
    }
}

/// Every shade of a plate whose gradient runs from `top` to `bottom`, at its
/// darkest and lightest grain, over a grid of sample points: where print on
/// the plate has its least contrast.
#[cfg(test)]
pub(in super::super) fn plate_points(
    top: egui::Color32,
    bottom: egui::Color32,
) -> Vec<egui::Color32> {
    use super::super::master::GRAIN_DIP;
    let rect = Rect::from_min_size(Pos2::ZERO, egui::Vec2::new(600.0, 400.0));
    let mut points = Vec::new();
    for row in 0..=80 {
        let share = row as f32 / 80.0;
        let base = top.lerp_to_gamma(bottom, share);
        for column in 0..=24 {
            let point = rect.lerp_inside(egui::Vec2::new(column as f32 / 24.0, share));
            let light = plate_light(rect, point);
            let dip = GRAIN_DIP * f32::from(GRAIN_TINT) / 255.0;
            for grain in [-dip, dip] {
                points.push(lit_by(lit_by(base, grain), light));
            }
        }
    }
    points
}

/// No two Vintage knobs are the same: each is a shade warmer or cooler, its
/// skirt a level or so lighter or darker, and its cap rim worn smooth at two
/// opposite points, where a thumb and a finger turn it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) struct Knob {
    /// Levels added to the skirt's black, from -`SKIRT_SHIFT` to
    /// `SKIRT_SHIFT`.
    pub(in super::super) skirt: i16,
    /// The cap's tint: toward warm above zero and toward cool below, up to
    /// `TINT_SHIFT` each way.
    pub(in super::super) tint: f32,
    /// The angle of the first worn patch, in radians; the second is
    /// opposite.
    pub(in super::super) angle: f32,
    /// The white alpha of each worn patch.
    pub(in super::super) wear: [u8; 2],
}

/// The most levels by which a skirt's black moves.
pub(in super::super) const SKIRT_SHIFT: i16 = 3;
/// The largest share of warm or cool in a cap.
pub(in super::super) const TINT_SHIFT: f32 = 0.04;
/// The faintest and the brightest worn patch.
pub(in super::super) const WEAR_ALPHA: [u8; 2] = [10, 18];
const WARM: egui::Color32 = egui::Color32::from_rgb(255, 150, 40);
const COOL: egui::Color32 = egui::Color32::from_rgb(40, 130, 255);
/// The span of a worn patch, in radians.
const WEAR_SPAN: f32 = 0.9;
/// A worn patch is this many points wide.
const WEAR_WIDTH: f32 = 2.0;

/// The knob of the widget `id`: the same knob on every frame and run.
pub(in super::super) fn knob(id: egui::Id) -> Knob {
    let mut random = super::super::grain::Random(id.value() ^ 0x6b6e_6f62_7761_7273);
    let steps = f32::from(SKIRT_SHIFT * 2 + 1);
    let skirt = ((random.unit() * steps).floor() as i16 - SKIRT_SHIFT).min(SKIRT_SHIFT);
    let tint = (random.unit() * 2.0 - 1.0) * TINT_SHIFT;
    let angle = random.unit() * std::f32::consts::TAU;
    let [low, high] = WEAR_ALPHA;
    let mut alpha = || low + ((random.unit() * f32::from(high - low + 1)) as u8).min(high - low);
    let wear = [alpha(), alpha()];
    Knob {
        skirt,
        tint,
        angle,
        wear,
    }
}

impl Knob {
    /// The skirt's `black`, moved by this knob's levels.
    pub(in super::super) fn skirt(&self, black: egui::Color32) -> egui::Color32 {
        let shift = |level: u8| (i16::from(level) + self.skirt).clamp(0, 255) as u8;
        egui::Color32::from_rgb(shift(black.r()), shift(black.g()), shift(black.b()))
    }

    /// A cap `color` in this knob's tint.
    pub(in super::super) fn cap(&self, color: egui::Color32) -> egui::Color32 {
        let toward = if self.tint > 0.0 { WARM } else { COOL };
        color.lerp_to_gamma(toward, self.tint.abs())
    }
}

/// Paint the two worn patches on the rim of a cap of `cap` radius.
pub(in super::super) fn paint_wear(painter: &egui::Painter, center: Pos2, cap: f32, knob: &Knob) {
    let radius = cap - 1.2;
    if radius <= 0.0 {
        return;
    }
    for (side, alpha) in knob.wear.into_iter().enumerate() {
        let middle = knob.angle + side as f32 * std::f32::consts::PI;
        let points = (0..=8)
            .map(|step| {
                let angle = middle + WEAR_SPAN * (step as f32 / 8.0 - 0.5);
                center + egui::Vec2::angled(angle) * radius
            })
            .collect();
        painter.add(egui::Shape::line(
            points,
            egui::Stroke::new(WEAR_WIDTH, egui::Color32::from_white_alpha(alpha)),
        ));
    }
}

/// The brightest white in the smoked glass of a display, where its band of
/// the room crosses the sheen at the top.
pub(in super::super) const SMOKE_PEAK: u8 = 12;
/// The largest share that the display glass gives, band and sheen together.
const GLASS_SHARE_TOP: f32 = 0.058;
/// The shadow under the bezel along the top of the glass.
const SMOKE_SHADOW: f32 = 90.0;
const SMOKE_SHADOW_DEPTH: f32 = 2.0;
/// Rows and columns of the glass mesh.
const SMOKE_STEPS: u32 = 24;

/// A display's white in the glass at `point`, of `rect`.
fn smoke(rect: Rect, point: Pos2) -> egui::Color32 {
    let share = (display::glass_share(rect, point) / GLASS_SHARE_TOP).min(1.0);
    egui::Color32::from_white_alpha((f32::from(SMOKE_PEAK) * share).round() as u8)
}

/// Lay smoked glass over a Vintage display `rect` with corners of `radius`:
/// a faint diagonal band of the room, and the bezel's shadow 2 points deep
/// along the top. Other materials do not change.
pub(in super::super) fn paint_smoked_glass(painter: &egui::Painter, rect: Rect, radius: f32) {
    if roles().material != Material::Metal || !rect.is_positive() {
        return;
    }
    let rows = panel::pool_rows(rect, radius, SMOKE_STEPS as usize);
    painter.add(panel::rounded_mesh(
        rect,
        radius,
        &rows,
        SMOKE_STEPS,
        |point| smoke(rect, point),
    ));
    let depth = SMOKE_SHADOW_DEPTH.min(rect.height());
    let band = Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.top() + depth));
    let rows = panel::pool_rows(band, radius, 2);
    painter.add(panel::rounded_mesh(rect, radius, &rows, 1, |point| {
        let below = ((point.y - rect.top()) / depth).clamp(0.0, 1.0);
        egui::Color32::from_black_alpha((SMOKE_SHADOW * (1.0 - below)).round() as u8)
    }));
}

/// `color` under the brightest part of the smoked glass.
#[cfg(test)]
pub(in super::super) fn under_glass(color: egui::Color32) -> egui::Color32 {
    color.blend(egui::Color32::from_white_alpha(SMOKE_PEAK))
}

/// The lamp under a lit rubber key, at the middle of its cap. Above about
/// 96, the accent icon on a hovered lit key falls below 3:1.
pub(in super::super) const LAMP_PEAK: u8 = 88;
/// The lamp's glow on the plate round a lit key: 4 points wide, from this
/// alpha at the cap to nothing.
pub(in super::super) const LAMP_GLOW: u8 = 30;
/// Rows and columns of the lamp mesh.
const LAMP_STEPS: u32 = 12;

/// The lamp light at `point` of a key's `face`: brightest at the middle,
/// gone at the rim.
fn lamp_light(face: Rect, point: Pos2, lamp: egui::Color32) -> egui::Color32 {
    let offset = point - face.center();
    let distance = egui::Vec2::new(
        offset.x / (face.width() / 2.0),
        offset.y / (face.height() / 2.0),
    )
    .length()
    .min(1.0);
    let alpha = f32::from(LAMP_PEAK) * (1.0 - distance).powi(2);
    egui::Color32::from_rgba_unmultiplied(lamp.r(), lamp.g(), lamp.b(), alpha.round() as u8)
}

/// The glow of a lit Vintage key on the plate round it, in the color of its
/// `lamp`. Other materials do not change.
pub(in super::super) fn paint_glow_ring(
    painter: &egui::Painter,
    face: Rect,
    radius: f32,
    lamp: egui::Color32,
) {
    if roles().material != Material::Metal {
        return;
    }
    let glow =
        |alpha: u8| egui::Color32::from_rgba_unmultiplied(lamp.r(), lamp.g(), lamp.b(), alpha);
    painter.rect_stroke(
        face,
        radius,
        egui::Stroke::new(2.0_f32, glow(LAMP_GLOW)),
        egui::StrokeKind::Outside,
    );
    painter.rect_stroke(
        face.expand(2.0),
        radius + 2.0,
        egui::Stroke::new(2.0_f32, glow(LAMP_GLOW / 3)),
        egui::StrokeKind::Outside,
    );
}

/// Light a Vintage rubber key whose cap is `face`, with corners of `radius`,
/// from a lamp under it when `lit`: an amber light through the cap from its
/// middle, and a glow on the plate round it. Other materials and an unlit
/// key do not change.
pub(in super::super) fn paint_lamp(painter: &egui::Painter, face: Rect, radius: f32, lit: bool) {
    if !lit || roles().material != Material::Metal || !face.is_positive() {
        return;
    }
    let lamp = roles().lamp_on;
    paint_glow_ring(painter, face, radius, lamp);
    let rows = panel::pool_rows(face, radius, LAMP_STEPS as usize);
    painter.add(panel::rounded_mesh(
        face,
        radius,
        &rows,
        LAMP_STEPS,
        |point| lamp_light(face, point, lamp),
    ));
}

/// `color` under the middle of a lit key, where the lamp is brightest.
#[cfg(test)]
pub(in super::super) fn under_lamp(color: egui::Color32) -> egui::Color32 {
    let lamp = roles().lamp_on;
    color.blend(egui::Color32::from_rgba_unmultiplied(
        lamp.r(),
        lamp.g(),
        lamp.b(),
        LAMP_PEAK,
    ))
}
