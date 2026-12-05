//! Light wear on Vintage's tool plates: the paint has flaked off near a
//! corner or two in soft bites with a slightly ragged rim, and shows the
//! bare brushed metal under it; faint dust lies along the lower edge. The
//! wear keeps to the plate's margin, clear of print and controls, and each
//! plate keeps its own from its seed.
use super::super::grain::Random;
use super::super::master::{GRAIN, grain_texture};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};

/// A plate smaller than this has no screws and no wear.
pub(in super::super) const MIN_SIZE: Vec2 = Vec2::new(96.0, 64.0);
/// The paint face inside the plate's bevel.
pub(in super::super) const FACE_INSET: f32 = 2.0;
/// The radius of a chip: at most 10 points across.
pub(in super::super) const CHIP_RADIUS: [f32; 2] = [2.5, 5.0];
/// How far a chip sits along its edge from the corner: past the screw.
pub(in super::super) const CHIP_FROM_CORNER: [f32; 2] = [15.0, 24.0];
/// Dust lies in the lowest points of the face, clear of each lower corner.
pub(in super::super) const DUST_DEPTH: f32 = 6.0;
pub(in super::super) const DUST_CLEAR: f32 = 16.0;
/// The radius and the white alpha of a speck of dust.
pub(in super::super) const DUST_RADIUS: [f32; 2] = [0.3, 1.2];
pub(in super::super) const DUST_ALPHA: [u8; 2] = [20, 60];
/// One speck for this many points along the lower edge.
const DUST_SPACING: f32 = 5.0;
/// Points on a chip's rim, from one end on the edge to the other.
const CHIP_POINTS: usize = 9;
/// The bare metal under the paint, before its grain.
const BARE: Color32 = Color32::from_rgb(150, 155, 149);
/// The chip's rim: the wall that faces the lamp catches it.
const RIM_LIGHT: u8 = 110;
const RIM_DARK: u8 = 120;

/// One chip: a bite from the paint at `center` on the face's edge, into
/// the face as far as its `rim`.
#[derive(Clone, Debug, PartialEq)]
pub(in super::super) struct Chip {
    pub(in super::super) center: Pos2,
    pub(in super::super) rim: Vec<Pos2>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) struct Speck {
    pub(in super::super) center: Pos2,
    pub(in super::super) radius: f32,
    pub(in super::super) alpha: u8,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(in super::super) struct Wear {
    pub(in super::super) chips: Vec<Chip>,
    pub(in super::super) dust: Vec<Speck>,
}

fn between([low, high]: [f32; 2], share: f32) -> f32 {
    low + (high - low) * share
}

/// The wear of the plate `rect` from `seed`: the same on every frame.
pub(in super::super) fn wear_of(rect: Rect, seed: u64) -> Wear {
    if rect.width() < MIN_SIZE.x || rect.height() < MIN_SIZE.y {
        return Wear::default();
    }
    let face = rect.shrink(FACE_INSET);
    let mut random = Random(seed ^ 0x7765_6172_2d70_6c61);
    let chips = chips(face, &mut random);
    let dust = dust(face, &mut random);
    Wear { chips, dust }
}

/// One or two chips, each at its own corner.
fn chips(face: Rect, random: &mut Random) -> Vec<Chip> {
    let count = 1 + usize::from(random.unit() < 0.5);
    let first = (random.unit() * 4.0) as usize % 4;
    let second = (first + 1 + (random.unit() * 3.0) as usize % 3) % 4;
    [first, second]
        .into_iter()
        .take(count)
        .map(|corner| chip(face, corner, random))
        .collect()
}

/// A chip near `corner` of `face`, counted clockwise from top left.
fn chip(face: Rect, corner: usize, random: &mut Random) -> Chip {
    let (point, right, down) = match corner {
        0 => (face.left_top(), 1.0, 1.0),
        1 => (face.right_top(), -1.0, 1.0),
        2 => (face.right_bottom(), -1.0, -1.0),
        _ => (face.left_bottom(), 1.0, -1.0),
    };
    let along = between(CHIP_FROM_CORNER, random.unit());
    let radius = between(CHIP_RADIUS, random.unit());
    let (center, inward) = if random.unit() < 0.5 {
        (point + Vec2::new(right * along, 0.0), Vec2::new(0.0, down))
    } else {
        (point + Vec2::new(0.0, down * along), Vec2::new(right, 0.0))
    };
    let across = inward.rot90();
    let rim = (0..CHIP_POINTS)
        .map(|step| {
            let turn = std::f32::consts::PI * step as f32 / (CHIP_POINTS - 1) as f32;
            let ends = step == 0 || step == CHIP_POINTS - 1;
            let ragged = if ends {
                1.0
            } else {
                0.75 + 0.25 * random.unit()
            };
            center + (across * turn.cos() + inward * turn.sin()) * radius * ragged
        })
        .collect();
    Chip { center, rim }
}

/// Faint specks along the lower edge of `face`, most of them near it.
fn dust(face: Rect, random: &mut Random) -> Vec<Speck> {
    let (left, right) = (face.left() + DUST_CLEAR, face.right() - DUST_CLEAR);
    let count = ((right - left) / DUST_SPACING).max(0.0) as usize;
    let [faint, bright] = DUST_ALPHA.map(f32::from);
    (0..count)
        .map(|_| {
            let radius = between(DUST_RADIUS, random.unit());
            let x = between([left, right], random.unit());
            let up = (DUST_DEPTH - 2.0 * radius) * random.unit().powi(2);
            Speck {
                center: Pos2::new(x, face.bottom() - radius - up),
                radius,
                alpha: between([faint, bright], random.unit()).round() as u8,
            }
        })
        .collect()
}

/// Paint the wear of the plate `rect` from `seed`.
pub(in super::super) fn wear(painter: &egui::Painter, rect: Rect, seed: u64) {
    let wear = wear_of(rect, seed);
    for chip in &wear.chips {
        paint_chip(painter, chip);
    }
    for speck in &wear.dust {
        painter.circle_filled(
            speck.center,
            speck.radius,
            Color32::from_white_alpha(speck.alpha),
        );
    }
}

/// A fan over the chip's rim from its center, in `color`, with texture
/// coordinates fixed to the screen.
fn fan(
    chip: &Chip,
    texture: egui::TextureId,
    color: Color32,
    uv: impl Fn(Pos2) -> Pos2,
) -> egui::Mesh {
    let mut mesh = egui::Mesh::with_texture(texture);
    for point in std::iter::once(chip.center).chain(chip.rim.iter().copied()) {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: point,
            uv: uv(point),
            color,
        });
    }
    for index in 1..chip.rim.len() as u32 {
        mesh.add_triangle(0, index, index + 1);
    }
    mesh
}

fn paint_chip(painter: &egui::Painter, chip: &Chip) {
    let white = egui::epaint::WHITE_UV;
    painter.add(fan(chip, egui::TextureId::default(), BARE, |_| white));
    let pixels = painter.ctx().pixels_per_point();
    let grain = grain_texture(painter.ctx());
    painter.add(fan(chip, grain, Color32::WHITE, |point| {
        Pos2::new(
            point.x * pixels / GRAIN[0] as f32,
            point.y * pixels / GRAIN[1] as f32,
        )
    }));
    // The lamp is at upper left, so the wall on the far side of the bite
    // faces it.
    let toward_lamp = Vec2::new(1.0, 1.0).normalized();
    for pair in chip.rim.windows(2) {
        let middle = pair[0].lerp(pair[1], 0.5);
        let color = if (middle - chip.center).dot(toward_lamp) > 0.0 {
            Color32::from_white_alpha(RIM_LIGHT)
        } else {
            Color32::from_black_alpha(RIM_DARK)
        };
        painter.line_segment([pair[0], pair[1]], Stroke::new(1.0_f32, color));
    }
}
