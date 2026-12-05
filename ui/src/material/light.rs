//! Light texels and the ways to lay a texture over a surface: over a mesh
//! that a painter already made, or as a tile clipped to a rounded rectangle.
use super::super::theme;
use eframe::egui::{self, Color32, Pos2, Rect, Vec2};

/// A texel that lightens what lies under it by a positive amount, adding
/// light, or darkens it by a negative one.
pub(in super::super) fn light_texel(amount: f32) -> Color32 {
    let level = (amount.abs().min(1.0) * 255.0).round() as u8;
    if amount > 0.0 {
        Color32::from_rgba_premultiplied(level, level, level, 0)
    } else {
        Color32::from_rgba_premultiplied(0, 0, 0, level)
    }
}

/// The face's mesh again, painted with a texture laid across it.
pub(in super::super) fn overlay(
    face: &egui::Mesh,
    texture: egui::TextureId,
    uv: impl Fn(Pos2) -> Pos2,
) -> egui::Mesh {
    let mut mesh = egui::Mesh::with_texture(texture);
    mesh.indices.clone_from(&face.indices);
    mesh.vertices = face
        .vertices
        .iter()
        .map(|vertex| egui::epaint::Vertex {
            pos: vertex.pos,
            uv: uv(vertex.pos),
            color: Color32::WHITE,
        })
        .collect();
    mesh
}

/// A repeating tile laid over a rounded rectangle.
#[derive(Clone, Copy)]
pub(in super::super) struct Tile {
    pub(in super::super) texture: egui::TextureId,
    /// The size of the tile in texels.
    pub(in super::super) size: [usize; 2],
    /// Multiplies every texel, so one tile serves at several strengths.
    pub(in super::super) tint: Color32,
    /// Moves the tile on the screen, in texels. Zero fixes the tile to the
    /// screen, so the pattern stays in place while a window moves.
    pub(in super::super) shift: Vec2,
}

impl Tile {
    /// The whole of `texture`, of `size` texels, fixed to the screen.
    pub(in super::super) fn fixed(texture: egui::TextureId, size: [usize; 2]) -> Self {
        Self {
            texture,
            size,
            tint: Color32::WHITE,
            shift: Vec2::ZERO,
        }
    }
}

/// `tile` clipped to `rect` with corners of `radius`, at one texel for each
/// physical pixel. Like egui's shapes, a rounded outline fades over one
/// physical pixel; square corners give a plain rectangle with no fade.
pub(in super::super) fn tile_mesh(
    rect: Rect,
    radius: f32,
    pixels_per_point: f32,
    tile: Tile,
) -> egui::Mesh {
    let uv = |point: Pos2| {
        let texel = point.to_vec2() * pixels_per_point + tile.shift;
        Pos2::new(texel.x / tile.size[0] as f32, texel.y / tile.size[1] as f32)
    };
    if radius <= 0.0 {
        let mut mesh = egui::Mesh::with_texture(tile.texture);
        let span = Rect::from_min_max(uv(rect.min), uv(rect.max));
        mesh.add_rect_with_uv(rect, span, tile.tint);
        return mesh;
    }
    let feather = 0.5 / pixels_per_point;
    let mut mesh =
        theme::feathered_fan(rect, radius, feather, |point, edge| egui::epaint::Vertex {
            pos: point,
            uv: uv(point),
            color: if edge {
                Color32::TRANSPARENT
            } else {
                tile.tint
            },
        });
    mesh.texture_id = tile.texture;
    mesh
}

/// Paint `tile` over `rect` with corners of `radius`; see `tile_mesh`.
pub(in super::super) fn paint_tile(painter: &egui::Painter, rect: Rect, radius: f32, tile: Tile) {
    if !rect.is_positive() {
        return;
    }
    painter.add(tile_mesh(rect, radius, painter.pixels_per_point(), tile));
}
