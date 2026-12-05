//! The spun knob of the hardware: a fluted skirt with its shadows, a dark gap,
//! and a spun cap with a chamfer, as two kept images. The printed scale and
//! the pointer are drawn as lines over them, so they stay sharp at each value.
use super::super::grain::Random;
use super::super::theme::{HARDWARE_LEGEND, KnobStyle};
use super::lamp::{LAMP, facing, smooth};
use super::texture::{self, Key, over};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};
use std::f32::consts::{FRAC_PI_2, PI};

/// A knob to draw.
pub(in super::super) struct Knob {
    pub(in super::super) center: Pos2,
    pub(in super::super) diameter: f32,
    /// Turns the pointer through 270 degrees from lower left.
    pub(in super::super) fraction: f32,
    pub(in super::super) enabled: bool,
    /// Painted onto a light enamel face (uses dark scale ticks instead of light print).
    pub(in super::super) on_light: bool,
    /// The widget, which keeps its grain variant.
    pub(in super::super) id: egui::Id,
    /// A pedal or unit can set its own cap and pointer colors.
    pub(in super::super) style: KnobStyle,
}

/// The finish of a cap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum Finish {
    Black,
    Silver,
}

/// Knobs this wide and wider have a silver cap and 11 scale marks.
const SILVER_FROM: f32 = 40.0;
/// Knobs this wide and wider have 7 scale marks and a mark on the skirt.
const MARKED_FROM: f32 = 28.0;
/// How strongly a disabled knob shows its scale and pointer.
const FADED: f32 = 0.45;
/// The pointer paint on a black cap, and on a silver one.
const WHITE_PAINT: Color32 = Color32::from_rgb(238, 241, 240);
const DARK_PAINT: Color32 = Color32::from_rgb(20, 22, 24);
const SEED: u64 = 0x6b6e_6f62;

/// The finish of a knob without its own style: silver from 40 points.
pub(in super::super) fn finish(diameter: f32) -> Finish {
    if diameter >= SILVER_FROM {
        Finish::Silver
    } else {
        Finish::Black
    }
}

/// The number of marks on the printed scale: 11, 7, or none.
pub(in super::super) fn tick_count(diameter: f32) -> usize {
    if diameter >= SILVER_FROM {
        11
    } else if diameter >= MARKED_FROM {
        7
    } else {
        0
    }
}

/// The radius of the cap inside the skirt.
pub(super) fn cap_radius(diameter: f32) -> f32 {
    diameter / 2.0 * if diameter >= MARKED_FROM { 0.74 } else { 0.78 }
}

/// The direction of a turn: 0 to the lower left, 0.5 up, 1 to the lower
/// right.
pub(in super::super) fn direction(fraction: f32) -> Vec2 {
    let angle = (-135.0 + 270.0 * fraction.clamp(0.0, 1.0)).to_radians();
    Vec2::new(angle.sin(), -angle.cos())
}

/// The painted pointer line on the cap, from its inner to its outer end.
pub(in super::super) fn pointer(center: Pos2, diameter: f32, fraction: f32) -> [Pos2; 2] {
    let along = direction(fraction) * cap_radius(diameter);
    [center + along * 0.30, center + along * 0.88]
}

/// The side of the knob images in pixels: the knob and its shadows, which
/// fall to the lower right.
pub(in super::super) fn image_side(diameter: f32, pixels_per_point: f32) -> usize {
    let reach = diameter / 2.0 + 0.21 * diameter + (0.11 * diameter).max(3.0) + 1.0;
    (2.0 * reach * pixels_per_point).ceil() as usize
}

/// The cap finish, its tint, and the pointer paint of a style.
struct Look {
    finish: Finish,
    tint: Color32,
    paint: Color32,
}

fn rgb([red, green, blue]: [u8; 3]) -> Color32 {
    Color32::from_rgb(red, green, blue)
}

fn look(diameter: f32, style: KnobStyle) -> Look {
    let plain = |finish| Look {
        finish,
        tint: Color32::WHITE,
        paint: match finish {
            Finish::Black => WHITE_PAINT,
            Finish::Silver => DARK_PAINT,
        },
    };
    match style {
        KnobStyle::Default => plain(finish(diameter)),
        KnobStyle::Anodized(color) => {
            let tint = rgb(color).lerp_to_gamma(Color32::WHITE, 0.3);
            let [red, green, blue, _] = tint.to_array().map(u32::from);
            let light = red * 299 + green * 587 + blue * 114 > 140_000;
            Look {
                finish: Finish::Silver,
                tint,
                paint: if light { DARK_PAINT } else { WHITE_PAINT },
            }
        }
        KnobStyle::DarkPhenolic(paint) => Look {
            paint: rgb(paint),
            ..plain(Finish::Black)
        },
        KnobStyle::BrushedChrome(paint) => Look {
            paint: rgb(paint),
            ..plain(Finish::Silver)
        },
    }
}

/// Draw a knob: its scale, its body and cap, and its pointer.
pub(in super::super) fn paint(painter: &egui::Painter, knob: &Knob) {
    let ctx = painter.ctx();
    let pixels = ctx.pixels_per_point();
    let look = look(knob.diameter, knob.style);
    let side = image_side(knob.diameter, pixels);
    // One texel on each pixel: the image starts on a pixel edge, and the
    // knob moves less than half a pixel to its center.
    let half = Vec2::splat(side as f32 / 2.0);
    let min = ((knob.center.to_vec2() * pixels - half).round() / pixels).to_pos2();
    let rect = Rect::from_min_size(min, half * 2.0 / pixels);
    let center = rect.center();
    let reach = (knob.diameter / 2.0 + 8.0).max(rect.width() * 0.5);
    if !painter
        .clip_rect()
        .intersects(Rect::from_center_size(center, Vec2::splat(reach * 2.0)))
    {
        return;
    }
    let fade = if knob.enabled { 1.0 } else { FADED };
    paint_scale(painter, center, knob.diameter, knob.on_light, fade);
    let diameter = knob.diameter;
    let body = Key {
        part: "knob-body",
        size: [side, side],
        variant: 0,
    };
    let cap = Key {
        part: match look.finish {
            Finish::Black => "knob-cap-black",
            Finish::Silver => "knob-cap-silver",
        },
        variant: texture::variant(knob.id),
        ..body
    };
    let full = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let options = egui::TextureOptions::LINEAR;
    let body = texture::texture(ctx, body, options, |_| body_image(diameter, pixels));
    painter.image(body.id(), rect, full, Color32::WHITE);
    let cap = texture::texture(ctx, cap, options, |key| {
        cap_image(diameter, pixels, look.finish, key.variant)
    });
    painter.image(cap.id(), rect, full, look.tint);
    paint_pointer(painter, center, knob, &look, fade);
}

/// The printed scale around the skirt. The marks at both stops and at the
/// center are longer and brighter.
fn paint_scale(painter: &egui::Painter, center: Pos2, diameter: f32, on_light: bool, fade: f32) {
    let count = tick_count(diameter);
    let radius = diameter / 2.0;
    let base = if on_light {
        DARK_PAINT
    } else {
        HARDWARE_LEGEND
    };
    for index in 0..count {
        let along = direction(index as f32 / (count - 1) as f32);
        let major = index == 0 || index == count - 1 || index == count / 2;
        let (length, strength) = if major { (6.6, 0.75) } else { (5.2, 0.38) };
        painter.line_segment(
            [
                center + along * (radius + 3.2),
                center + along * (radius + length),
            ],
            Stroke::new(1.0_f32, base.gamma_multiply(strength * fade)),
        );
    }
}

/// The pointer: paint in an engraved line, with its relief to the lower
/// right. Larger knobs also have a white mark on the skirt.
fn paint_pointer(painter: &egui::Painter, center: Pos2, knob: &Knob, look: &Look, fade: f32) {
    let diameter = knob.diameter;
    let [inner, outer] = pointer(center, diameter, knob.fraction);
    let width = (diameter * 0.052).max(1.6);
    let relief = match look.finish {
        Finish::Black => Color32::BLACK,
        Finish::Silver => Color32::WHITE,
    };
    let offset = Vec2::new(0.5, 0.6);
    painter.line_segment(
        [inner + offset, outer + offset],
        Stroke::new(width, relief.gamma_multiply(0.45 * fade)),
    );
    painter.line_segment(
        [inner, outer],
        Stroke::new(width, look.paint.gamma_multiply(fade)),
    );
    if diameter >= MARKED_FROM {
        let along = direction(knob.fraction) * diameter / 2.0;
        painter.line_segment(
            [center + along * 0.86, center + along * 0.97],
            Stroke::new(
                (diameter * 0.04).max(1.4),
                WHITE_PAINT.gamma_multiply(0.9 * fade),
            ),
        );
    }
}

/// The measures of one knob image, in points from the knob's center.
struct Shape {
    radius: f32,
    cap: f32,
    teeth: f32,
    /// Samples for each point: edges blend over one sample.
    sharpness: f32,
    /// The center of the image, in texels.
    middle: f32,
    pixels_per_point: f32,
}

impl Shape {
    fn new(diameter: f32, pixels_per_point: f32) -> Self {
        Self {
            radius: diameter / 2.0,
            cap: cap_radius(diameter),
            teeth: (diameter * 1.25).floor().max(18.0),
            sharpness: pixels_per_point * 3.0,
            middle: image_side(diameter, pixels_per_point) as f32 / 2.0,
            pixels_per_point,
        }
    }

    fn point(&self, at: Pos2) -> Vec2 {
        (at.to_vec2() - Vec2::splat(self.middle)) / self.pixels_per_point
    }

    /// How much of a sample a shape covers at `distance` outside its edge.
    fn cover(&self, distance: f32) -> f32 {
        (0.5 - distance * self.sharpness).clamp(0.0, 1.0)
    }

    /// A soft round shadow, moved by `offset`, that fades over `blur`.
    fn shadow(&self, point: Vec2, offset: Vec2, blur: f32, strength: f32) -> f32 {
        let distance = (point - offset).length() - self.radius;
        strength * (0.5 - distance / (2.0 * blur)).clamp(0.0, 1.0).powf(1.6)
    }

    /// The shadows, the fluted skirt, and the gap around the cap.
    fn body(&self, point: Vec2) -> [f32; 4] {
        let diameter = self.radius * 2.0;
        let mut color = [0.0; 4];
        let contact = self.shadow(
            point,
            Vec2::new(0.05, 0.08) * diameter,
            (0.03 * diameter).max(1.2),
            0.75,
        );
        over(&mut color, [0.0; 3], contact);
        let wide = self.shadow(
            point,
            Vec2::new(0.14, 0.21) * diameter,
            (0.11 * diameter).max(3.0),
            0.60,
        );
        over(&mut color, [0.0; 3], wide);
        let distance = point.length();
        over(
            &mut color,
            self.skirt(point),
            self.cover(distance - self.radius),
        );
        let gap = self.cover(distance - self.cap - 0.9) * 0.85;
        over(&mut color, [6.0, 7.0, 8.0], gap);
        color
    }

    /// The skirt rounds down from the cap, with flutes that catch the lamp.
    fn skirt(&self, point: Vec2) -> [f32; 3] {
        let distance = point.length();
        let lit = facing(point);
        let toward = lit.max(0.0);
        let across = ((distance - self.cap) / (self.radius - self.cap)).clamp(0.0, 1.0);
        let flute = (point.y.atan2(point.x) * self.teeth).cos() * smooth(0.15, 0.6, across);
        let mut level = 27.0
            + 30.0 * toward.powf(1.5) * (across * PI * 0.62).sin()
            + flute * (5.0 + 11.0 * toward)
            - 13.0 * (-lit).max(0.0) * across;
        if distance > self.radius - 1.0 {
            level *= 0.62;
        }
        [level * 0.97, level, level * 1.04]
    }

    /// The spun cap: two soft bright fans along the lamp, fine rings, and a
    /// chamfer that is bright toward the lamp and dark away from it.
    fn cap(&self, point: Vec2, finish: Finish, spin: &Spin) -> [f32; 4] {
        let distance = point.length();
        let angle = point.y.atan2(point.x);
        let lit = facing(point);
        let fan = (angle - spin.turn).cos().abs().powi(7) * smooth(0.0, self.cap * 0.5, distance);
        let cross = (angle - spin.turn - FRAC_PI_2).cos().abs().powi(14)
            * smooth(0.0, self.cap * 0.6, distance);
        let rings = (distance * 5.2 + spin.phase).sin() * 0.5 + (distance * 8.7).sin() * 0.5;
        let slope = lit * distance / self.cap;
        let (shade, chamfer) = match finish {
            Finish::Silver => {
                let level =
                    124.0 + 78.0 * fan * spin.gloss + 20.0 * cross + rings * 3.0 + slope * 14.0;
                ([level * 0.985, level, level * 1.005], 0.75)
            }
            Finish::Black => {
                let level =
                    46.0 + 36.0 * fan * spin.gloss + 9.0 * cross + rings * 1.5 + slope * 8.0;
                ([level * 0.97, level, level * 1.045], 0.38)
            }
        };
        let mut color = [0.0; 4];
        over(&mut color, shade, self.cover(distance - self.cap));
        let ring =
            (0.5 - ((distance - self.cap + 0.7).abs() - 0.6) * self.sharpness).clamp(0.0, 1.0);
        over(&mut color, [255.0; 3], ring * lit.max(0.0) * chamfer);
        over(&mut color, [0.0; 3], ring * (-lit).max(0.0) * 0.5);
        color
    }
}

/// How a cap was spun: the turn of its fans, their gloss, and the phase of
/// its rings.
struct Spin {
    turn: f32,
    gloss: f32,
    phase: f32,
}

fn spin(variant: u8) -> Spin {
    let mut random = Random(SEED + u64::from(variant));
    Spin {
        turn: LAMP.y.atan2(LAMP.x) + random.normal() * 0.10,
        gloss: 0.9 + random.unit() * 0.2,
        phase: random.unit() * 6.0,
    }
}

/// The shadows, skirt, and gap of a knob of `diameter` points.
pub(in super::super) fn body_image(diameter: f32, pixels_per_point: f32) -> egui::ColorImage {
    let shape = Shape::new(diameter, pixels_per_point);
    let side = image_side(diameter, pixels_per_point);
    texture::sampled([side, side], |at| shape.body(shape.point(at)))
}

/// The cap of a knob of `diameter` points in one finish and seed variant.
pub(in super::super) fn cap_image(
    diameter: f32,
    pixels_per_point: f32,
    finish: Finish,
    variant: u8,
) -> egui::ColorImage {
    let shape = Shape::new(diameter, pixels_per_point);
    let spin = spin(variant);
    let side = image_side(diameter, pixels_per_point);
    texture::sampled([side, side], |at| shape.cap(shape.point(at), finish, &spin))
}
