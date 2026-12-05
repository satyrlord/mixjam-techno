//! Lit gel on Aero: an on-state key glows from its foot, an unlabeled lit
//! key has a halo, and a dial's scale lights up to its value.
use super::super::theme;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};

/// How far the glow lightens the accent toward white.
pub(in super::super) const GLOW_LIGHTEN: f32 = 0.25;
/// The glow's alpha at the foot of the key. It is zero at the middle. The
/// label contrast over the foot sets it: above about 90, light text on the
/// bright green tool accent falls below 4.5:1.
pub(in super::super) const GLOW_ALPHA: u8 = 88;
/// The halo around an unlabeled lit key, in points, and its alpha.
pub(in super::super) const HALO_WIDTH: f32 = 2.0;
pub(in super::super) const HALO_ALPHA: u8 = 90;

/// The marks of a dial's scale: one every 15 degrees through 270.
pub(in super::super) const SCALE_MARKS: usize = 19;
/// A scale segment is 4 points long, 2 points out from the dial. A lit one
/// is 2 points wide; an unlit one keeps the 1-point weight of a tick, so the
/// scale at rest stays quiet.
const SEGMENT_WIDTH: f32 = 2.0;
const UNLIT_WIDTH: f32 = 1.0;
const SEGMENT_LENGTH: f32 = 4.0;
const SEGMENT_GAP: f32 = 2.0;
/// The soft light behind a lit segment.
const SEGMENT_GLOW_WIDTH: f32 = 5.0;
const SEGMENT_GLOW_ALPHA: u8 = 60;

/// The color at the brightest point of the glow, the foot of the key.
pub(in super::super) fn glow_color(accent: Color32) -> Color32 {
    let light = accent.lerp_to_gamma(Color32::WHITE, GLOW_LIGHTEN);
    Color32::from_rgba_unmultiplied(light.r(), light.g(), light.b(), GLOW_ALPHA)
}

/// Light the lower half of the key `face`, whose corners have `radius`,
/// from transparent at the middle to the glow at the foot.
pub(in super::super) fn paint_glow(
    painter: &egui::Painter,
    face: Rect,
    radius: f32,
    accent: Color32,
) {
    let lower = Rect::from_min_max(Pos2::new(face.left(), face.center().y), face.max);
    theme::gradient(
        painter,
        lower,
        radius.min(lower.height() / 2.0),
        Color32::TRANSPARENT,
        glow_color(accent),
    );
}

/// On Aero, light the key `face` of a control when it is `lit`; see
/// `paint_glow`. Other materials keep their on-state.
pub(in super::super) fn paint_lit(
    painter: &egui::Painter,
    face: Rect,
    radius: f32,
    accent: Color32,
    lit: bool,
) {
    if lit && theme::roles().material == theme::Material::Plastic {
        paint_glow(painter, face, radius, accent);
    }
}

/// A soft ring just outside the key `rect`, whose corners have `radius`.
pub(in super::super) fn paint_halo(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    accent: Color32,
) {
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(
            HALO_WIDTH,
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), HALO_ALPHA),
        ),
        egui::StrokeKind::Outside,
    );
}

/// One mark of a dial's scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) struct Segment {
    pub(in super::super) inner: Pos2,
    pub(in super::super) outer: Pos2,
    pub(in super::super) lit: bool,
}

/// The scale segments of a dial at `center` with `radius`, set at the
/// value `fraction`. A segment is lit when the value reaches into its
/// share of the scale, so none is lit at zero and every one is lit at one.
pub(in super::super) fn segments(center: Pos2, radius: f32, fraction: f32) -> Vec<Segment> {
    let reach = fraction.clamp(0.0, 1.0) * SCALE_MARKS as f32;
    (0..SCALE_MARKS)
        .map(|index| {
            let vector = Vec2::angled((-225.0 + index as f32 * 15.0).to_radians());
            Segment {
                inner: center + vector * (radius + SEGMENT_GAP),
                outer: center + vector * (radius + SEGMENT_GAP + SEGMENT_LENGTH),
                lit: (index as f32) < reach,
            }
        })
        .collect()
}

/// Paint the scale: lit segments in `accent` over a soft glow, the others
/// in `unlit`.
pub(in super::super) fn paint_scale(
    painter: &egui::Painter,
    scale: &[Segment],
    accent: Color32,
    unlit: Color32,
) {
    let glow =
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), SEGMENT_GLOW_ALPHA);
    for segment in scale.iter().filter(|segment| segment.lit) {
        painter.line_segment(
            [segment.inner, segment.outer],
            Stroke::new(SEGMENT_GLOW_WIDTH, glow),
        );
    }
    for segment in scale {
        let stroke = if segment.lit {
            Stroke::new(SEGMENT_WIDTH, accent)
        } else {
            Stroke::new(UNLIT_WIDTH, unlit)
        };
        painter.line_segment([segment.inner, segment.outer], stroke);
    }
}
