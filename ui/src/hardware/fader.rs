//! Hardware faders and sliders: deep slots with catch-lights, a machined
//! saddle cap for channel faders, and a compact cap for horizontal sliders.
use super::super::theme::{HARDWARE_LEGEND, HARDWARE_LIT};
use super::lamp::{box_normal, facing, rounded_box, smooth};
use super::panel::{Edge, paint_edge_width, pixel_center, snap};
use super::texture::{self, Key, over};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};

/// Dimensions of the channel fader cap and horizontal slider cap, in points.
pub(in super::super) const FADER_CAP_SIZE: Vec2 = Vec2::new(28.0, 40.0);
pub(in super::super) const SLIDER_CAP_SIZE: Vec2 = Vec2::new(10.0, 16.0);

const FADER_RIDGES: [f32; 6] = [-15.0, -12.0, -9.0, 9.0, 12.0, 15.0];
const WHITE_LINE: [f32; 3] = [240.0, 243.0, 242.0];
const BLACK: [f32; 3] = [0.0, 0.0, 0.0];
const WHITE: [f32; 3] = [255.0, 255.0, 255.0];
const SLOT_DARK: Color32 = Color32::from_rgb(5, 6, 7);
const SLOT_BEVEL: Color32 = Color32::from_rgb(46, 49, 53);

/// Paints a recessed vertical slot for a channel gain fader.
pub(in super::super) fn vertical_slot(painter: &egui::Painter, rect: Rect, scale: f32) {
    let center = rect.center();
    let outer = snap(
        painter,
        Rect::from_center_size(
            center,
            Vec2::new(10.0 * scale, rect.height() + 16.0 * scale),
        ),
    );
    if !painter.clip_rect().intersects(outer.expand(2.0)) {
        return;
    }
    painter.rect_filled(outer, 4.0 * scale, SLOT_BEVEL);
    paint_edge_width(
        painter,
        outer,
        4.0 * scale,
        1.0,
        Edge {
            toward: Color32::TRANSPARENT,
            away: Color32::from_black_alpha(77),
        },
    );
    let slot = snap(
        painter,
        Rect::from_center_size(center, Vec2::new(5.0 * scale, rect.height() + 12.0 * scale)),
    );
    painter.rect_filled(slot, 2.5 * scale, SLOT_DARK);
    let edge_x = pixel_center(painter, center.x + 3.2 * scale);
    painter.line_segment(
        [
            Pos2::new(edge_x, rect.top() - 4.0 * scale),
            Pos2::new(edge_x, rect.bottom() + 4.0 * scale),
        ],
        Stroke::new(0.8 * scale, Color32::from_white_alpha(36)),
    );
}

/// Paints a recessed horizontal slot for a pan, continuous, or stepped slider.
pub(in super::super) fn horizontal_slot(
    painter: &egui::Painter,
    left: f32,
    right: f32,
    center_y: f32,
    scale: f32,
) {
    let slot = snap(
        painter,
        Rect::from_min_max(
            Pos2::new(left - 4.0 * scale, center_y - 2.0 * scale),
            Pos2::new(right + 4.0 * scale, center_y + 2.0 * scale),
        ),
    );
    if !painter.clip_rect().intersects(slot.expand(3.0)) {
        return;
    }
    painter.rect_filled(slot, 2.0 * scale, SLOT_DARK);
    let edge_y = pixel_center(painter, center_y + 2.6 * scale);
    painter.line_segment(
        [
            Pos2::new(left - 2.0 * scale, edge_y),
            Pos2::new(right + 2.0 * scale, edge_y),
        ],
        Stroke::new(0.8 * scale, Color32::from_white_alpha(36)),
    );
}

/// Alpha of major (L, C, R) horizontal pan ticks in Studio hardware.
pub(in super::super) const PAN_MAJOR_TICK_ALPHA: f32 = 0.38;

/// Paints 9 scale ticks below a horizontal pan slot (majors at L, C, R).
pub(in super::super) fn pan_ticks(
    painter: &egui::Painter,
    left: f32,
    right: f32,
    top_y: f32,
    scale: f32,
) {
    if !painter.clip_rect().intersects(Rect::from_min_max(
        Pos2::new(left - 1.0, top_y - 1.0),
        Pos2::new(right + 1.0, top_y + 6.0 * scale),
    )) {
        return;
    }
    for step in 0..=8 {
        let x = pixel_center(painter, egui::lerp(left..=right, step as f32 / 8.0));
        let major = matches!(step, 0 | 4 | 8);
        let len = if major { 5.0 } else { 3.0 } * scale;
        let alpha = if major { PAN_MAJOR_TICK_ALPHA } else { 0.14 };
        painter.vline(
            x,
            top_y..=(top_y + len),
            Stroke::new(1.0 * scale, HARDWARE_LEGEND.gamma_multiply(alpha)),
        );
    }
}

/// Paints the machined saddle fader cap centered at `center`.
pub(in super::super) fn paint_fader_cap(painter: &egui::Painter, center: Pos2, scale: f32) {
    let pixels = painter.ctx().pixels_per_point();
    let size = fader_cap_image_size(scale, pixels);
    let key = Key {
        part: "fader-cap",
        size,
        variant: 0,
    };
    paint_cap_texture(painter, center, size, key, Color32::WHITE, |_| {
        fader_cap_image(scale, pixels)
    });
}

/// Paints a compact slider cap centered at `center`.
pub(in super::super) fn paint_slider_cap(
    painter: &egui::Painter,
    center: Pos2,
    scale: f32,
    enabled: bool,
) {
    let pixels = painter.ctx().pixels_per_point();
    let size = slider_cap_image_size(scale, pixels);
    let key = Key {
        part: "slider-cap",
        size,
        variant: 0,
    };
    let tint = if enabled {
        Color32::WHITE
    } else {
        Color32::from_gray(165)
    };
    paint_cap_texture(painter, center, size, key, tint, |_| {
        slider_cap_image(scale, pixels)
    });
}

/// Paints focus or hover chrome around a slider cap.
pub(in super::super) fn paint_slider_focus(
    painter: &egui::Painter,
    center: Pos2,
    scale: f32,
    focused: bool,
    hovered: bool,
) {
    if !focused && !hovered {
        return;
    }
    let outline = Rect::from_center_size(center, SLIDER_CAP_SIZE * scale).expand(1.5 * scale);
    let (width, color) = if focused {
        (2.0 * scale, HARDWARE_LIT)
    } else {
        (1.0 * scale, HARDWARE_LEGEND.gamma_multiply(0.55))
    };
    painter.rect_stroke(
        outline,
        3.0 * scale,
        Stroke::new(width, color),
        egui::StrokeKind::Outside,
    );
}

/// Hides egui's built-in slider rail and handle so the hardware slot and cap paint cleanly.
pub(in super::super) fn hide_slider_visuals(ui: &mut egui::Ui) {
    let widgets = &mut ui.visuals_mut().widgets;
    for visual in [
        &mut widgets.noninteractive,
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
    ] {
        visual.bg_fill = Color32::TRANSPARENT;
        visual.weak_bg_fill = Color32::TRANSPARENT;
        visual.bg_stroke = Stroke::NONE;
        visual.fg_stroke = Stroke::NONE;
    }
}

fn paint_cap_texture(
    painter: &egui::Painter,
    center: Pos2,
    size: [usize; 2],
    key: Key,
    tint: Color32,
    make: impl FnOnce(Key) -> egui::ColorImage,
) {
    let ctx = painter.ctx();
    let pixels = ctx.pixels_per_point();
    let half = Vec2::new(size[0] as f32 / 2.0, size[1] as f32 / 2.0);
    let min = ((center.to_vec2() * pixels - half).round() / pixels).to_pos2();
    let rect = Rect::from_min_size(min, half * 2.0 / pixels);
    if !painter.clip_rect().intersects(rect) {
        return;
    }
    let handle = texture::texture(ctx, key, egui::TextureOptions::LINEAR, make);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    painter.image(handle.id(), rect, uv, tint);
}

/// Pixel size of the channel fader cap image (symmetric around cap center).
pub(super) fn fader_cap_image_size(scale: f32, pixels_per_point: f32) -> [usize; 2] {
    cap_image_size(Vec2::new(14.0 + 12.0, 20.0 + 17.0), scale, pixels_per_point)
}

/// Pixel size of the horizontal slider cap image (symmetric around cap center).
pub(super) fn slider_cap_image_size(scale: f32, pixels_per_point: f32) -> [usize; 2] {
    cap_image_size(Vec2::new(5.0 + 5.0, 8.0 + 6.0), scale, pixels_per_point)
}

fn cap_image_size(half_reach: Vec2, scale: f32, pixels_per_point: f32) -> [usize; 2] {
    let factor = scale * pixels_per_point;
    let half_w = (half_reach.x * factor).ceil().max(1.0) as usize;
    let half_h = (half_reach.y * factor).ceil().max(1.0) as usize;
    [half_w * 2, half_h * 2]
}

fn sample_cap(
    size: [usize; 2],
    pixels_per_point: f32,
    sample: impl Fn(Pos2, f32) -> [f32; 4],
) -> egui::ColorImage {
    let middle = Vec2::new(size[0] as f32 / 2.0, size[1] as f32 / 2.0);
    let sharpness = pixels_per_point * 3.0;
    texture::sampled(size, |at| {
        let point = ((at.to_vec2() - middle) / pixels_per_point).to_pos2();
        sample(point, sharpness)
    })
}

/// Renders the machined saddle fader cap with shadows, ridges, and index line.
pub(super) fn fader_cap_image(scale: f32, pixels_per_point: f32) -> egui::ColorImage {
    let size = fader_cap_image_size(scale, pixels_per_point);
    sample_cap(size, pixels_per_point, |point, sharpness| {
        fader_cap_sample(point, scale, sharpness)
    })
}

/// Renders the compact horizontal slider cap with cast shadow, lamp slope, and index line.
pub(super) fn slider_cap_image(scale: f32, pixels_per_point: f32) -> egui::ColorImage {
    let size = slider_cap_image_size(scale, pixels_per_point);
    sample_cap(size, pixels_per_point, |point, sharpness| {
        slider_cap_sample(point, scale, sharpness)
    })
}

fn fader_cap_sample(point: Pos2, scale: f32, sharpness: f32) -> [f32; 4] {
    let rect = Rect::from_center_size(Pos2::ZERO, FADER_CAP_SIZE * scale);
    let radius = 2.5 * scale;
    let mut color = [0.0; 4];
    let contact = rect_shadow(
        point,
        rect,
        radius,
        Vec2::new(2.5, 4.0) * scale,
        2.0 * scale,
        0.80,
    );
    over(&mut color, BLACK, contact);
    let wide = rect_shadow(
        point,
        rect,
        radius,
        Vec2::new(5.0, 10.0) * scale,
        6.0 * scale,
        0.60,
    );
    over(&mut color, BLACK, wide);
    over(
        &mut color,
        saddle_shade(point, scale),
        cover(rounded_box(point, rect, radius), sharpness),
    );
    paint_fader_markings(&mut color, point, scale, sharpness);
    paint_rim(&mut color, point, rect, radius, 0.9 * scale, sharpness);
    color
}

fn saddle_shade(point: Pos2, scale: f32) -> [f32; 3] {
    let half_w = 14.0 * scale;
    let half_h = 20.0 * scale;
    let t = point.y / half_h;
    let scoop = smooth(0.0, 0.42, t) * (1.0 - smooth(0.42, 0.55, t))
        - smooth(0.0, 0.42, -t) * (1.0 - smooth(0.42, 0.55, -t));
    let mut level = 62.0 + 44.0 * smooth(0.45, 1.0, -t) - 26.0 * smooth(0.5, 1.0, t) + 16.0 * scoop;
    level -= 6.0 * (point.x / half_w).clamp(-1.0, 1.0);
    [level * 0.98, level, level * 1.03]
}

fn paint_fader_markings(color: &mut [f32; 4], point: Pos2, scale: f32, sharpness: f32) {
    let ridge_half = 12.0 * scale;
    for k in FADER_RIDGES {
        let dark = segment_cover(
            point,
            Pos2::new(-ridge_half, k * scale),
            Pos2::new(ridge_half, k * scale),
            1.0 * scale,
            sharpness,
        );
        over(color, BLACK, dark * 0.45);
        let lit = segment_cover(
            point,
            Pos2::new(-ridge_half, (k + 1.0) * scale),
            Pos2::new(ridge_half, (k + 1.0) * scale),
            0.8 * scale,
            sharpness,
        );
        over(color, WHITE, lit * 0.12);
    }
    let line_half = 13.0 * scale;
    let index = segment_cover(
        point,
        Pos2::new(-line_half, 0.0),
        Pos2::new(line_half, 0.0),
        1.8 * scale,
        sharpness,
    );
    over(color, WHITE_LINE, index);
}

fn slider_cap_sample(point: Pos2, scale: f32, sharpness: f32) -> [f32; 4] {
    let rect = Rect::from_center_size(Pos2::ZERO, SLIDER_CAP_SIZE * scale);
    let radius = 2.0 * scale;
    let mut color = [0.0; 4];
    let shadow = rect_shadow(
        point,
        rect,
        radius,
        Vec2::new(2.0, 3.0) * scale,
        2.0 * scale,
        0.80,
    );
    over(&mut color, BLACK, shadow);
    let across = ((point.x - rect.left()) / rect.width().max(1e-6)).clamp(0.0, 1.0);
    let down = ((point.y - rect.top()) / rect.height().max(1e-6)).clamp(0.0, 1.0);
    let share = (0.35 * across + 0.65 * down).clamp(0.0, 1.0);
    let shade = [
        112.0 * (1.0 - share) + 50.0 * share,
        116.0 * (1.0 - share) + 53.0 * share,
        121.0 * (1.0 - share) + 57.0 * share,
    ];
    over(
        &mut color,
        shade,
        cover(rounded_box(point, rect, radius), sharpness),
    );
    paint_rim(&mut color, point, rect, radius, 0.9 * scale, sharpness);
    let index = segment_cover(
        point,
        Pos2::new(0.0, -7.0 * scale),
        Pos2::new(0.0, 7.0 * scale),
        1.4 * scale,
        sharpness,
    );
    over(&mut color, WHITE_LINE, index);
    color
}

fn cover(distance: f32, sharpness: f32) -> f32 {
    (0.5 - distance * sharpness).clamp(0.0, 1.0)
}

fn rect_shadow(point: Pos2, rect: Rect, radius: f32, offset: Vec2, blur: f32, alpha: f32) -> f32 {
    let distance = rounded_box(point - offset, rect, radius);
    alpha * (0.5 - distance / (2.0 * blur)).clamp(0.0, 1.0).powf(1.6)
}

fn segment_cover(point: Pos2, start: Pos2, end: Pos2, width: f32, sharpness: f32) -> f32 {
    let span = end - start;
    let length_sq = span.length_sq();
    let t = if length_sq > 1e-9 {
        ((point - start).dot(span) / length_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let distance = (point - (start + span * t)).length() - width / 2.0;
    cover(distance, sharpness)
}

fn paint_rim(
    color: &mut [f32; 4],
    point: Pos2,
    rect: Rect,
    radius: f32,
    width: f32,
    sharpness: f32,
) {
    let distance = rounded_box(point, rect, radius);
    let face = facing(box_normal(point, rect, radius));
    let ring = cover(distance, sharpness) * (0.5 + (distance + width) * sharpness).clamp(0.0, 1.0);
    over(color, WHITE, ring * face.max(0.0) * 0.5);
    over(color, BLACK, ring * (-face).max(0.0) * 0.5);
}
