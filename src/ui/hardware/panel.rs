//! The coated panel of the hardware: a graphite body that darkens away from
//! the lamp, the lamp's pool at the upper left, a fine seeded grain, and a
//! lit edge. Also the marks cut and printed on a panel: grooves, brackets,
//! section titles, and a shallow inset.
use super::super::grain;
use super::super::theme::{
    HARDWARE_GRAIN, HARDWARE_LEGEND, HARDWARE_LEGEND_DIM, HARDWARE_PANEL_BOTTOM,
    HARDWARE_PANEL_POOL, HARDWARE_PANEL_TOP, print_family,
};
use super::lamp::{box_normal, facing};
use super::texture::{self, Key};
use eframe::egui::epaint::tessellator::{Path, path};
use eframe::egui::epaint::{PathShape, PathStroke, RectShape};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rangef, Rect, Stroke};
use std::f32::consts::FRAC_PI_2;

/// Corner radius of a tool panel.
pub(in super::super) const PANEL_RADIUS: f32 = 6.0;
/// Subtle upper-left lamp brightening and lower-right shading across hardware enamel.
pub(in super::super) const ENAMEL_LIGHT: f32 = 0.04;
pub(in super::super) const ENAMEL_SHADE: f32 = 0.08;
/// The side of the grain tile, in pixels. It repeats without a seam.
pub(super) const TILE: usize = 128;
const GRAIN_SEED: u64 = 0x7061_6e6c;
/// Levels of grain for one unit of noise.
const GRAIN_DEPTH: f32 = 1.1;
/// The panel level from which a dark grain texel takes its levels.
const GRAIN_BASE: f32 = 47.0;
/// The width of the lit and shaded edge.
const EDGE_WIDTH: f32 = 1.2;
/// The size and tracking of print.
const PRINT_SIZE: f32 = 10.0;
const TRACKING: f32 = 0.5;
/// Disabled print stays legible in the brightest part of the panel.
const DISABLED_PRINT: Color32 = Color32::from_rgb(151, 155, 158);
/// The pool of the lamp is a smooth bump: these many columns and middle rows
/// of a mesh follow it, and these many rows follow each rounded corner.
const POOL_COLUMNS: u32 = 10;
const POOL_ROWS: usize = 10;
const CORNER_ROWS: usize = 4;

/// The light on an edge where it faces the lamp, and where it faces away.
#[derive(Clone, Copy)]
pub(super) struct Edge {
    pub(super) toward: Color32,
    pub(super) away: Color32,
}

/// A raised panel: lit toward the lamp, shaded away from it.
const PANEL_EDGE: Edge = Edge {
    toward: Color32::from_rgba_premultiplied(51, 51, 51, 51),
    away: Color32::from_black_alpha(140),
};

/// A sunken area: its far wall catches the light.
const INSET_EDGE: Edge = Edge {
    toward: Color32::from_black_alpha(115),
    away: Color32::from_rgba_premultiplied(26, 26, 26, 26),
};

/// A raised enamel unit bevel: bright edge toward the upper-left lamp, shaded away.
const ENAMEL_EDGE: Edge = Edge {
    toward: Color32::from_rgba_premultiplied(58, 58, 58, 58),
    away: Color32::from_black_alpha(145),
};

/// Paint a shaded enamel body in `rect`: raised cards cast an upper-left-lamp shadow;
/// recessed slots reverse the vertical gradient with no drop shadow.
pub(in super::super) fn enamel_body(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    fill: Color32,
    recessed: bool,
) {
    let rect = snap(painter, rect);
    if !rect.is_positive() || !painter.clip_rect().intersects(rect.expand(12.0)) {
        return;
    }
    let light = fill.lerp_to_gamma(Color32::WHITE, ENAMEL_LIGHT);
    let shade = fill.lerp_to_gamma(Color32::BLACK, ENAMEL_SHADE);
    if recessed {
        paint_shaded_rect(painter, rect, radius, [shade, light]);
        return;
    }
    let cr = egui::CornerRadius::same(radius.round() as u8);
    for (offset, blur, alpha) in [([3, 5], 8, 125), ([1, 2], 3, 145)] {
        painter.add(
            egui::epaint::Shadow {
                offset,
                blur,
                spread: 0,
                color: Color32::from_black_alpha(alpha),
            }
            .as_shape(rect, cr),
        );
    }
    paint_shaded_rect(painter, rect, radius, [light, shade]);
}

/// Paint the outer seam and One-Lamp inner bevel rim over an enamel enclosure.
pub(in super::super) fn enamel_rim(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    recessed: bool,
) {
    let rect = snap(painter, rect);
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0_f32, Color32::from_rgb(12, 14, 13)),
        egui::StrokeKind::Inside,
    );
    let edge = if recessed { INSET_EDGE } else { ENAMEL_EDGE };
    paint_edge_width(
        painter,
        rect.shrink(1.0),
        (radius - 1.0).max(0.0),
        1.2,
        edge,
    );
}

/// Paint a hardware panel in `rect`.
pub(in super::super) fn panel(painter: &egui::Painter, rect: Rect, radius: f32) {
    let rect = snap(painter, rect);
    let feathering = 1.0 / painter.ctx().pixels_per_point();
    if !painter.clip_rect().intersects(rect.expand(feathering)) {
        return;
    }
    let radius = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
    paint_body(painter, rect, radius);
    paint_pool(painter, rect, radius);
    paint_grain(painter, rect, radius);
    paint_edge(painter, rect, radius, PANEL_EDGE);
}

/// Paint a shallow area sunk into a panel.
pub(in super::super) fn inset(painter: &egui::Painter, rect: Rect, radius: f32) {
    let rect = snap(painter, rect);
    painter.rect_filled(rect, radius, Color32::from_black_alpha(46));
    paint_edge(painter, rect, radius, INSET_EDGE);
}

/// A groove cut across a panel: a dark line with a faint lit line below it.
pub(in super::super) fn groove_h(painter: &egui::Painter, x: impl Into<Rangef>, y: f32) {
    let (x, y) = (x.into(), pixel_center(painter, y));
    if !painter.clip_rect().intersects(Rect::from_min_max(
        Pos2::new(x.min, y - 1.0),
        Pos2::new(x.max, y + 2.0),
    )) {
        return;
    }
    painter.hline(x, y, Stroke::new(1.0_f32, groove_dark()));
    painter.hline(x, y + 1.0, Stroke::new(1.0_f32, groove_lit()));
}

/// A groove cut down a panel: a dark line with a faint lit line to its right.
pub(in super::super) fn groove_v(painter: &egui::Painter, x: f32, y: impl Into<Rangef>) {
    let x = pixel_center(painter, x);
    let y = y.into();
    if !painter.clip_rect().intersects(Rect::from_min_max(
        Pos2::new(x - 1.0, y.min),
        Pos2::new(x + 2.0, y.max),
    )) {
        return;
    }
    painter.vline(x, y, Stroke::new(1.0_f32, groove_dark()));
    painter.vline(x + 1.0, y, Stroke::new(1.0_f32, groove_lit()));
}

fn groove_dark() -> Color32 {
    Color32::from_black_alpha(128)
}

fn groove_lit() -> Color32 {
    Color32::from_white_alpha(15)
}

/// Paint a recessed hardware mounting rail across `rect`, lit from above-left.
pub(in super::super) fn rack_rail(painter: &egui::Painter, rect: Rect) {
    let rect = snap(painter, rect);
    if !rect.is_positive() || !painter.clip_rect().intersects(rect) {
        return;
    }
    let left = pixel_center(painter, rect.left());
    let right = pixel_center(painter, rect.right() - 1.0);
    let top = pixel_center(painter, rect.top());
    let bottom = pixel_center(painter, rect.bottom() - 1.0);
    painter.rect_filled(rect, 0.0, Color32::from_rgb(22, 24, 28));
    painter.hline(
        left..=right,
        top,
        Stroke::new(1.0_f32, Color32::from_black_alpha(145)),
    );
    painter.vline(
        left,
        top..=bottom,
        Stroke::new(1.0_f32, Color32::from_black_alpha(115)),
    );
    painter.hline(
        left..=right,
        bottom,
        Stroke::new(1.0_f32, Color32::from_white_alpha(26)),
    );
    painter.vline(
        right,
        top..=bottom,
        Stroke::new(1.0_f32, Color32::from_white_alpha(20)),
    );
    if rect.height() >= 5.0 && right - left >= 4.0 {
        let mid = pixel_center(painter, rect.center().y);
        let span = (left + 2.0)..=(right - 2.0);
        painter.hline(
            span.clone(),
            mid,
            Stroke::new(1.0_f32, Color32::from_rgb(72, 76, 82)),
        );
        painter.hline(
            span,
            mid + 1.0,
            Stroke::new(1.0_f32, Color32::from_black_alpha(120)),
        );
    }
}

/// A printed bracket over a group of controls: a dim label at the middle of a
/// thin line with a short end mark down at each side.
pub(in super::super) fn bracket(painter: &egui::Painter, x: Rangef, y: f32, label: &str) {
    let label = print(
        painter,
        Pos2::new(x.center(), y),
        Align2::CENTER_CENTER,
        label,
        HARDWARE_LEGEND_DIM,
    );
    let stroke = Stroke::new(
        1.0_f32,
        super::super::theme::HARDWARE_LEGEND.gamma_multiply(0.28),
    );
    let y = pixel_center(painter, y);
    let [left, right] = [x.min, x.max].map(|end| pixel_center(painter, end));
    painter.hline(left..=label.left() - 6.0, y, stroke);
    painter.hline(label.right() + 6.0..=right, y, stroke);
    for end in [left, right] {
        painter.vline(end, y..=y + 5.0, stroke);
    }
}

/// A section title: dim print with a groove after it to the right edge.
pub(in super::super) fn section(painter: &egui::Painter, rect: Rect, label: &str) {
    let y = rect.center().y;
    let right = rect.right() - 8.0;
    let mut left = rect.left() + 8.0;
    if !label.is_empty() {
        let at = Pos2::new(left, y);
        left = print(painter, at, Align2::LEFT_CENTER, label, HARDWARE_LEGEND_DIM).right() + 10.0;
    }
    if left < right {
        groove_h(painter, left..=right, y);
    }
}

/// The title of a bay, printed at its upper left. A bay has no box: the tool
/// sets it apart with grooves and brackets.
pub(in super::super) fn bay_title(painter: &egui::Painter, rect: Rect, title: &str, active: bool) {
    if title.is_empty() {
        return;
    }
    let color = if active {
        HARDWARE_LEGEND_DIM
    } else {
        DISABLED_PRINT
    };
    let at = Pos2::new(rect.left() + 14.0, rect.top() + 11.0);
    print(painter, at, Align2::LEFT_CENTER, title, color);
}

/// Print `text` on a panel: uppercase, tracked, in the Print face. Gives the
/// rect of the print.
pub(in super::super) fn print(
    painter: &egui::Painter,
    anchor: Pos2,
    align: Align2,
    text: &str,
    color: Color32,
) -> Rect {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        &text.to_uppercase(),
        0.0,
        egui::TextFormat {
            font_id: FontId::new(PRINT_SIZE, print_family()),
            color,
            extra_letter_spacing: TRACKING,
            ..Default::default()
        },
    );
    let galley = painter.layout_job(job);
    let rect = align.anchor_size(anchor, galley.size());
    painter.galley(rect.min, galley, color);
    rect
}

/// Center-aligned control legend printed directly on a hardware panel, dimmed when disabled.
pub(in super::super) fn print_legend(
    painter: &egui::Painter,
    anchor: Pos2,
    text: &str,
    enabled: bool,
) -> Rect {
    let color = if enabled {
        HARDWARE_LEGEND
    } else {
        DISABLED_PRINT
    };
    print(painter, anchor, Align2::CENTER_CENTER, text, color)
}

/// `rect` with its corners on pixel edges, so each grain texel is one pixel.
pub(super) fn snap(painter: &egui::Painter, rect: Rect) -> Rect {
    let pixels = painter.ctx().pixels_per_point();
    let round = |point: Pos2| ((point.to_vec2() * pixels).round() / pixels).to_pos2();
    Rect::from_min_max(round(rect.min), round(rect.max))
}

/// The center of the pixel that holds `at`, so a 1-point line is sharp.
pub(super) fn pixel_center(painter: &egui::Painter, at: f32) -> f32 {
    let pixels = painter.ctx().pixels_per_point();
    ((at * pixels).floor() + 0.5) / pixels
}

/// The color at `point` on a surface shaded along the lamp direction.
fn shaded_color(rect: Rect, point: Pos2, [top, bottom]: [Color32; 2]) -> Color32 {
    let across = (point.x - rect.left()) / rect.width().max(1e-6);
    let down = (point.y - rect.top()) / rect.height().max(1e-6);
    let share = (0.35 * across + 0.65 * down).clamp(0.0, 1.0);
    top.lerp_to_gamma(bottom, share)
}

/// The body color at `point`: lighter toward the lamp, along the panel.
#[cfg(test)]
pub(super) fn body_color(rect: Rect, point: Pos2) -> Color32 {
    shaded_color(rect, point, [HARDWARE_PANEL_TOP, HARDWARE_PANEL_BOTTOM])
}

/// Paint a rounded rectangle with smooth edges, shaded along the lamp between `shades`.
pub(super) fn paint_shaded_rect(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    shades: [Color32; 2],
) {
    if !rect.is_positive() {
        return;
    }
    let mut points = Vec::new();
    path::rounded_rectangle(&mut points, rect, radius.into());
    let mut outline = Path::default();
    outline.add_line_loop(&points);
    let mut mesh = egui::Mesh::default();
    let feathering = 1.0 / painter.ctx().pixels_per_point();
    outline.fill(feathering, Color32::WHITE, &mut mesh);
    for vertex in &mut mesh.vertices {
        vertex.color = shaded_color(rect, vertex.pos, shades).gamma_multiply_u8(vertex.color.a());
    }
    painter.add(mesh);
}

/// The body: the rounded outline with smooth edges, shaded by position. The
/// shade is linear, so the corners of the outline carry it exactly.
fn paint_body(painter: &egui::Painter, rect: Rect, radius: f32) {
    paint_shaded_rect(
        painter,
        rect,
        radius,
        [HARDWARE_PANEL_TOP, HARDWARE_PANEL_BOTTOM],
    );
}

/// How much the lamp's pool lightens the panel at `point`, in levels.
pub(in super::super) fn pool(rect: Rect, point: Pos2) -> f32 {
    let x = (point.x - rect.left() - rect.width() * 0.16) / (rect.width() * 0.62);
    let y = (point.y - rect.top() + rect.height() * 0.06) / (rect.height() * 0.75);
    f32::from(HARDWARE_PANEL_POOL) * (-(x * x + y * y)).exp()
}

/// The pool, added to the body on a mesh whose rows follow the outline.
fn paint_pool(painter: &egui::Painter, rect: Rect, radius: f32) {
    let rows = pool_rows(rect, radius, POOL_ROWS);
    painter.add(rounded_mesh(rect, radius, &rows, POOL_COLUMNS, |point| {
        let level = pool(rect, point).round() as u8;
        Color32::from_rgba_premultiplied(level, level, level, 0)
    }));
}

/// A mesh over the rounded outline at the heights of `rows`, with `columns`
/// even steps across each row, colored by position.
pub(in super::super) fn rounded_mesh(
    rect: Rect,
    radius: f32,
    rows: &[f32],
    columns: u32,
    color: impl Fn(Pos2) -> Color32,
) -> egui::Mesh {
    let mut mesh = egui::Mesh::default();
    mesh.vertices.reserve(rows.len() * (columns as usize + 1));
    mesh.indices
        .reserve(rows.len().saturating_sub(1) * columns as usize * 6);
    for (row, y) in rows.iter().copied().enumerate() {
        let (left, right) = span(rect, radius, y);
        for column in 0..=columns {
            let share = column as f32 / columns as f32;
            let point = Pos2::new(egui::lerp(left..=right, share), y);
            mesh.colored_vertex(point, color(point));
        }
        if let Some(row) = u32::try_from(row).ok().filter(|row| *row > 0) {
            join_rows(&mut mesh, row, columns);
        }
    }
    mesh
}

/// The heights of the rows of a rounded-rect mesh: close together where a
/// corner rounds, and even between.
pub(in super::super) fn pool_rows(rect: Rect, radius: f32, middle_rows: usize) -> Vec<f32> {
    let middle_rows = middle_rows.max(1);
    let arc = (0..CORNER_ROWS)
        .map(|step| radius * (1.0 - (step as f32 / CORNER_ROWS as f32 * FRAC_PI_2).cos()));
    let middle = (rect.height() - 2.0 * radius).max(0.0);
    let mut rows: Vec<f32> = arc.clone().map(|drop| rect.top() + drop).collect();
    rows.extend(
        (0..=middle_rows)
            .map(|step| rect.top() + radius + middle * step as f32 / middle_rows as f32),
    );
    rows.extend(arc.rev().map(|rise| rect.bottom() - rise));
    rows
}

/// The left and right ends of the rounded outline at height `y`.
pub(in super::super) fn span(rect: Rect, radius: f32, y: f32) -> (f32, f32) {
    let depth = (y - rect.top()).min(rect.bottom() - y);
    let inset = if depth >= radius {
        0.0
    } else {
        radius - (radius * radius - (radius - depth).powi(2)).max(0.0).sqrt()
    };
    (rect.left() + inset, rect.right() - inset)
}

/// Two triangles for each column between `row` and the row above it.
pub(in super::super) fn join_rows(mesh: &mut egui::Mesh, row: u32, columns: u32) {
    let width = columns + 1;
    let (above, below) = ((row - 1) * width, row * width);
    for column in 0..columns {
        mesh.add_triangle(above + column, above + column + 1, below + column);
        mesh.add_triangle(above + column + 1, below + column + 1, below + column);
    }
}

/// The grain, one texel on each pixel, repeated from `offset_texels` with `tint`.
pub(super) fn paint_grain_tinted(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    tint: Color32,
    offset_texels: [usize; 2],
) {
    let ctx = painter.ctx();
    let key = Key {
        part: "panel-grain",
        size: [TILE, TILE],
        variant: 0,
    };
    let options = egui::TextureOptions::NEAREST_REPEAT;
    let tile = texture::texture(ctx, key, options, |_| grain_image());
    let repeats = rect.size() * ctx.pixels_per_point() / TILE as f32;
    let min = Pos2::new(
        offset_texels[0] as f32 / TILE as f32,
        offset_texels[1] as f32 / TILE as f32,
    );
    let uv = Rect::from_min_size(min, repeats);
    let shape = RectShape::filled(rect, radius, tint).with_texture(tile.id(), uv);
    painter.add(shape);
}

/// The grain, one texel on each pixel, repeated from the panel's corner.
fn paint_grain(painter: &egui::Painter, rect: Rect, radius: f32) {
    paint_grain_tinted(painter, rect, radius, Color32::WHITE, [0, 0]);
}

/// The lit and shaded edge: a thin line of `width` inside the outline, colored
/// by the way that each part of it faces the lamp.
pub(super) fn paint_edge_width(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    width: f32,
    edge: Edge,
) {
    let half = width / 2.0;
    let mut points = Vec::new();
    path::rounded_rectangle(
        &mut points,
        rect.shrink(half),
        (radius - half).max(0.0).into(),
    );
    let stroke = PathStroke::new_uv(width, move |_, point| {
        let face = facing(box_normal(point, rect, radius));
        if face >= 0.0 {
            edge.toward.gamma_multiply(face)
        } else {
            edge.away.gamma_multiply(-face)
        }
    });
    painter.add(PathShape::closed_line(points, stroke));
}

/// The lit and shaded edge with the default panel width.
fn paint_edge(painter: &egui::Painter, rect: Rect, radius: f32, edge: Edge) {
    paint_edge_width(painter, rect, radius, EDGE_WIDTH, edge);
}

/// The grain tile: seeded noise, softened, then given a relief lit from the
/// upper left, in levels and within the grain bound.
pub(super) fn grain_levels() -> Vec<f32> {
    let white = grain::field([TILE, TILE], GRAIN_SEED, |random, _| random.normal());
    let bound = f32::from(HARDWARE_GRAIN);
    relief(&white, [TILE, TILE])
        .into_iter()
        .map(|level| (level * GRAIN_DEPTH).clamp(-bound, bound))
        .collect()
}

/// Noise softened by the texels above and to the left, then less the texel
/// up and to the left, so each speck has a lit and a shaded side. Neighbours
/// wrap around the edges, so the tile repeats without a seam.
pub(super) fn relief(white: &[f32], [width, height]: [usize; 2]) -> Vec<f32> {
    let at = |values: &[f32], index: usize, [dx, dy]: [usize; 2]| {
        let x = (index % width + width - dx) % width;
        let y = (index / width + height - dy) % height;
        values[y * width + x]
    };
    let soft: Vec<f32> = (0..width * height)
        .map(|index| {
            let near = |step| at(white, index, step);
            (2.0 * near([0, 0]) + near([0, 1]) + near([1, 0]) + 0.5 * near([1, 1])) / 2.5
        })
        .collect();
    (0..width * height)
        .map(|index| at(&soft, index, [0, 0]) - 0.55 * at(&soft, index, [1, 1]))
        .collect()
}

/// One grain texel: a light texel adds its levels, and a dark one takes away
/// about as many from a panel.
pub(super) fn grain_texel(level: f32) -> Color32 {
    if level >= 0.0 {
        let add = level.round() as u8;
        Color32::from_rgba_premultiplied(add, add, add, 0)
    } else {
        Color32::from_black_alpha((-level / GRAIN_BASE * 255.0).round() as u8)
    }
}

fn grain_image() -> egui::ColorImage {
    let pixels = grain_levels().into_iter().map(grain_texel).collect();
    egui::ColorImage::new([TILE, TILE], pixels)
}
