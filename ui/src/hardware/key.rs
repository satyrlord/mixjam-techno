//! The backlit keys and small status LEDs of Studio hardware: a frosted key
//! set into a dark cut-out well, lit from inside in lime, amber, or coral,
//! with hover, pressed, focused, and disabled states.
use super::super::theme::{
    HARDWARE_AMBER, HARDWARE_CORAL, HARDWARE_KEY_BOTTOM, HARDWARE_KEY_INK, HARDWARE_KEY_TOP,
    HARDWARE_LEGEND, HARDWARE_LEGEND_DIM, HARDWARE_LIT, print_family,
};
use super::panel::{self, Edge, TILE};
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Stroke, Vec2};
use std::f32::consts::TAU;

/// Default corner radius of a hardware key face.
pub(in super::super) const DEFAULT_RADIUS: f32 = 3.0;
/// Dark cut-out well around keys and LEDs.
const CUTOUT: Color32 = Color32::from_rgb(8, 9, 10);

/// The interior glow color of a lit key or LED.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum Lit {
    Lime,
    Amber,
    Coral,
}

impl Lit {
    /// Base RGB color of this light.
    pub(in super::super) fn color(self) -> Color32 {
        match self {
            Self::Lime => HARDWARE_LIT,
            Self::Amber => HARDWARE_AMBER,
            Self::Coral => HARDWARE_CORAL,
        }
    }

    /// Rim scaling factor that keeps ink contrast >= 4.5:1 around the key edge.
    fn edge_scale(self) -> f32 {
        match self {
            Self::Lime | Self::Amber => 0.70,
            Self::Coral => 0.76,
        }
    }
}

/// Geometry and state needed to paint a hardware key.
pub(in super::super) struct Key {
    /// Resting rectangle of the key face (excluding its 1.5pt cut-out margin).
    pub(in super::super) rect: Rect,
    pub(in super::super) radius: f32,
    pub(in super::super) lit: Option<Lit>,
    pub(in super::super) hovered: bool,
    pub(in super::super) pressed: bool,
    pub(in super::super) focused: bool,
    pub(in super::super) enabled: bool,
    pub(in super::super) id: egui::Id,
}

/// Result of painting a key: the final face rectangle (shifted when pressed)
/// and the ink color that preserves contrast on it.
pub(in super::super) struct Painted {
    pub(in super::super) face: Rect,
    pub(in super::super) ink: Color32,
}

/// Paint a frosted hardware key in its cut-out well and return where its label
/// sits and what ink color to print it in.
pub(in super::super) fn paint(painter: &egui::Painter, key: &Key) -> Painted {
    let rect = panel::snap(painter, key.rect);
    let radius = key
        .radius
        .min(rect.width() / 2.0)
        .min(rect.height() / 2.0)
        .max(0.0);
    let pressed = key.enabled && key.pressed;
    let face = if pressed {
        rect.translate(Vec2::Y)
    } else {
        rect
    };
    let ink = key_ink(key.lit.is_some(), key.enabled);
    let margin = if key.enabled && key.lit.is_some() {
        13.0
    } else {
        4.5
    };
    if !painter.clip_rect().intersects(rect.expand(margin)) {
        return Painted { face, ink };
    }
    let cutout = paint_cutout(painter, rect, radius);
    if key.enabled
        && let Some(lit) = key.lit
    {
        let strength = halo_strength(key.hovered, key.pressed);
        paint_halo(painter, rect, radius, lit.color(), strength);
    }
    paint_face_body(painter, face, radius, key, pressed);
    panel::paint_edge_width(
        painter,
        face,
        radius,
        1.0,
        bevel_edge(key.enabled, key.hovered, pressed),
    );
    if key.focused {
        painter.rect_stroke(
            cutout.expand(0.5),
            radius + 2.0,
            Stroke::new(2.0_f32, HARDWARE_LIT),
            egui::StrokeKind::Outside,
        );
    }
    Painted { face, ink }
}

/// Paint a frosted hardware key driven by an interactive egui `response`.
pub(in super::super) fn paint_control(
    painter: &egui::Painter,
    rect: Rect,
    response: &egui::Response,
    lit: Option<Lit>,
) -> Painted {
    paint(
        painter,
        &Key {
            rect,
            radius: DEFAULT_RADIUS,
            lit,
            hovered: response.hovered(),
            pressed: response.is_pointer_button_down_on(),
            focused: response.has_focus(),
            enabled: response.enabled(),
            id: response.id,
        },
    )
}

/// Paint a single-line print label centered on `face`.
pub(in super::super) fn label(ui: &egui::Ui, face: Rect, text: &str, size: f32, color: Color32) {
    if text.is_empty() || !ui.clip_rect().intersects(face) {
        return;
    }
    let mut job = egui::text::LayoutJob::default();
    job.append(
        text,
        0.0,
        egui::TextFormat {
            font_id: FontId::new(size, print_family()),
            color,
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width((face.width() - 6.0).max(0.0));
    let painter = ui.painter();
    let galley = painter.layout_job(job);
    let pos = face.center() - galley.size() / 2.0;
    painter
        .with_clip_rect(face.intersect(ui.clip_rect()))
        .galley(pos, galley, color);
}

/// Paint a small round status LED in its bezel.
pub(in super::super) fn led(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    color: Lit,
    on: bool,
) {
    let pixels = painter.ctx().pixels_per_point();
    let center = ((center.to_vec2() * pixels).round() / pixels).to_pos2();
    let reach = if on {
        13.0_f32.max(radius + 2.0)
    } else {
        radius + 2.0
    };
    if !painter
        .clip_rect()
        .intersects(Rect::from_center_size(center, Vec2::splat(reach * 2.0)))
    {
        return;
    }
    painter.circle_filled(center, radius + 1.0, CUTOUT);
    if on {
        let base = color.color();
        paint_led_glow(painter, center, base);
        painter.circle_filled(center, radius, base);
        painter.circle_filled(
            center - Vec2::splat(0.4),
            radius * 0.5,
            Color32::from_white_alpha(140),
        );
    } else {
        painter.circle_filled(center, radius, Color32::from_rgb(38, 41, 44));
        painter.circle_filled(
            center - Vec2::splat(radius * 0.25),
            radius * 0.35,
            Color32::from_white_alpha(36),
        );
    }
}

fn paint_cutout(painter: &egui::Painter, rect: Rect, radius: f32) -> Rect {
    let cutout = rect.expand(1.5);
    painter.rect_filled(cutout, radius + 1.5, CUTOUT);
    let left = rect.left() + radius;
    let right = rect.right() - radius;
    if right > left {
        let lip_y = panel::pixel_center(painter, cutout.bottom() + 0.5);
        painter.hline(
            left..=right,
            lip_y,
            Stroke::new(1.0_f32, Color32::from_white_alpha(26)),
        );
    }
    cutout
}

fn halo_strength(hovered: bool, pressed: bool) -> f32 {
    if pressed {
        0.13
    } else if hovered {
        0.23
    } else {
        0.17
    }
}

fn key_ink(lit: bool, enabled: bool) -> Color32 {
    if lit {
        HARDWARE_KEY_INK
    } else if enabled {
        HARDWARE_LEGEND
    } else {
        HARDWARE_LEGEND_DIM
    }
}

fn paint_face_body(painter: &egui::Painter, face: Rect, radius: f32, key: &Key, pressed: bool) {
    match (key.lit, key.enabled) {
        (Some(lit), true) => paint_lit_face(painter, face, radius, lit, key.hovered && !pressed),
        (Some(lit), false) => paint_disabled_lit_face(painter, face, radius, lit, key.id),
        (None, _) => paint_unlit_face(painter, face, radius, key, pressed),
    }
}

fn paint_lit_face(painter: &egui::Painter, face: Rect, radius: f32, lit: Lit, hovered: bool) {
    let base = lit.color();
    let mut edge = scale_rgb(base, lit.edge_scale());
    let mut hot = boost_rgb(base, 1.04, 8.0);
    if hovered {
        edge = edge.lerp_to_gamma(Color32::WHITE, 0.08);
        hot = hot.lerp_to_gamma(Color32::WHITE, 0.08);
    }
    painter.rect_filled(face, radius, edge);
    paint_lit_core_mesh(painter, face, radius, hot);
}

fn paint_disabled_lit_face(
    painter: &egui::Painter,
    face: Rect,
    radius: f32,
    lit: Lit,
    id: egui::Id,
) {
    let top = lit
        .color()
        .lerp_to_gamma(Color32::from_rgb(155, 160, 158), 0.45);
    let bottom = scale_rgb(top, 0.86);
    panel::paint_shaded_rect(painter, face, radius, [top, bottom]);
    panel::paint_grain_tinted(
        painter,
        face,
        radius,
        Color32::WHITE.gamma_multiply(0.35),
        grain_offset(id),
    );
}

fn paint_unlit_face(painter: &egui::Painter, face: Rect, radius: f32, key: &Key, pressed: bool) {
    let (top, bottom) = unlit_shades(key.enabled, key.hovered, pressed);
    panel::paint_shaded_rect(painter, face, radius, [top, bottom]);
    panel::paint_grain_tinted(
        painter,
        face,
        radius,
        Color32::WHITE.gamma_multiply(0.64),
        grain_offset(key.id),
    );
}

fn unlit_shades(enabled: bool, hovered: bool, pressed: bool) -> (Color32, Color32) {
    if !enabled {
        (Color32::from_rgb(49, 52, 56), Color32::from_rgb(36, 39, 43))
    } else if pressed {
        (
            HARDWARE_KEY_TOP.lerp_to_gamma(Color32::BLACK, 0.12),
            HARDWARE_KEY_BOTTOM.lerp_to_gamma(Color32::BLACK, 0.12),
        )
    } else if hovered {
        (
            HARDWARE_KEY_TOP.lerp_to_gamma(Color32::WHITE, 0.06),
            HARDWARE_KEY_BOTTOM.lerp_to_gamma(Color32::WHITE, 0.06),
        )
    } else {
        (HARDWARE_KEY_TOP, HARDWARE_KEY_BOTTOM)
    }
}

fn bevel_edge(enabled: bool, hovered: bool, pressed: bool) -> Edge {
    if pressed {
        Edge {
            toward: Color32::from_black_alpha(140),
            away: Color32::from_white_alpha(36),
        }
    } else if !enabled {
        Edge {
            toward: Color32::from_white_alpha(41),
            away: Color32::from_black_alpha(77),
        }
    } else if hovered {
        Edge {
            toward: Color32::from_white_alpha(107),
            away: Color32::from_black_alpha(115),
        }
    } else {
        Edge {
            toward: Color32::from_white_alpha(87),
            away: Color32::from_black_alpha(115),
        }
    }
}

fn grain_offset(id: egui::Id) -> [usize; 2] {
    let value = id.value() as usize;
    [value % TILE, (value >> 7) % TILE]
}

fn paint_lit_core_mesh(painter: &egui::Painter, face: Rect, radius: f32, hot: Color32) {
    const COLUMNS: u32 = 8;
    const ROWS: usize = 8;
    let center = face.center();
    let half_w = (face.width() * 0.50).max(1.0);
    let half_h = (face.height() * 0.55).max(1.0);
    let mut mesh = egui::Mesh::default();
    for (row, y) in panel::pool_rows(face, radius, ROWS).into_iter().enumerate() {
        let (left, right) = panel::span(face, radius, y);
        for column in 0..=COLUMNS {
            let share = column as f32 / COLUMNS as f32;
            let point = Pos2::new(egui::lerp(left..=right, share), y);
            let dx = (point.x - center.x) / half_w;
            let dy = (point.y - center.y) / half_h;
            let core = (-(dx * dx + dy * dy)).exp();
            mesh.colored_vertex(point, hot.gamma_multiply(core));
        }
        if let Some(row) = u32::try_from(row).ok().filter(|row| *row > 0) {
            panel::join_rows(&mut mesh, row, COLUMNS);
        }
    }
    painter.add(mesh);
}

fn paint_halo(painter: &egui::Painter, rect: Rect, radius: f32, color: Color32, strength: f32) {
    let rings = [
        (0.0_f32, 1.0_f32),
        (2.5, (-2.5 / 3.6_f32).exp()),
        (5.5, (-5.5 / 3.6_f32).exp()),
        (9.0, (-9.0 / 3.6_f32).exp()),
        (12.0, 0.0),
    ];
    let outline = super::super::theme::rounded_outline(rect, radius);
    let mut mesh = egui::Mesh::default();
    for (ring_index, (offset, decay)) in rings.into_iter().enumerate() {
        let tint = color.gamma_multiply(strength * decay);
        for (point, normal) in outline {
            mesh.colored_vertex(point + normal * offset, tint);
        }
        if ring_index > 0 {
            join_halo_rings(&mut mesh, ring_index as u32, outline.len() as u32);
        }
    }
    painter.add(mesh);
}

fn join_halo_rings(mesh: &mut egui::Mesh, ring_index: u32, ring_points: u32) {
    let inner = (ring_index - 1) * ring_points;
    let outer = ring_index * ring_points;
    for index in 0..ring_points {
        let next = (index + 1) % ring_points;
        mesh.add_triangle(inner + index, inner + next, outer + index);
        mesh.add_triangle(inner + next, outer + next, outer + index);
    }
}

fn paint_led_glow(painter: &egui::Painter, center: Pos2, base: Color32) {
    const SEGMENTS: u32 = 24;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, base.gamma_multiply(0.24));
    for (ring_index, dist) in [2.5_f32, 5.0, 8.0, 12.0].into_iter().enumerate() {
        let alpha = if dist >= 12.0 {
            0.0
        } else {
            0.24 * (-(dist / 5.0).powi(2)).exp()
        };
        let tint = base.gamma_multiply(alpha);
        for step in 0..SEGMENTS {
            let angle = step as f32 / SEGMENTS as f32 * TAU;
            mesh.colored_vertex(center + Vec2::angled(angle) * dist, tint);
        }
        join_led_ring(&mut mesh, ring_index as u32, SEGMENTS);
    }
    painter.add(mesh);
}

fn join_led_ring(mesh: &mut egui::Mesh, ring_index: u32, segments: u32) {
    if ring_index == 0 {
        for step in 0..segments {
            let next = (step + 1) % segments;
            mesh.add_triangle(0, 1 + step, 1 + next);
        }
        return;
    }
    let inner = 1 + (ring_index - 1) * segments;
    let outer = 1 + ring_index * segments;
    for step in 0..segments {
        let next = (step + 1) % segments;
        mesh.add_triangle(inner + step, outer + step, outer + next);
        mesh.add_triangle(inner + step, outer + next, inner + next);
    }
}

fn scale_rgb(color: Color32, factor: f32) -> Color32 {
    boost_rgb(color, factor, 0.0)
}

fn boost_rgb(color: Color32, factor: f32, add: f32) -> Color32 {
    let channel = |value: u8| (f32::from(value) * factor + add).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(channel(color.r()), channel(color.g()), channel(color.b()))
}
