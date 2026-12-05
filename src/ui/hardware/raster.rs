//! A small renderer for tests: it fills the triangles of one egui frame on the
//! CPU, with their textures, and blends them as egui does, in gamma space with
//! premultiplied alpha. Tests use it to look at the pixels that a painter
//! makes.
use super::super::theme::{self, Theme};
use eframe::egui::{self, Color32, Pos2, Rect, Vec2};
use std::collections::HashMap;

/// A texture as the frames set it, and whether it repeats past its edges.
struct Texture {
    image: egui::ColorImage,
    repeat: bool,
}

type Textures = HashMap<egui::TextureId, Texture>;

/// Run one frame of `size` points at 1 pixel for each point, with `paint`
/// drawing on the background layer, and give its pixels.
pub(in super::super) fn render(
    size: [usize; 2],
    background: Color32,
    mut paint: impl FnMut(&egui::Painter),
) -> egui::ColorImage {
    let ctx = egui::Context::default();
    rasterize(&ctx, size, &mut HashMap::new(), |ctx| {
        let painter = ctx.layer_painter(egui::LayerId::background());
        painter.rect_filled(screen(size), 0.0, background);
        paint(&painter);
    })
}

/// As `render`, for a painter that needs a `Ui`, with the fonts and style of
/// Studio.
pub(in super::super) fn render_ui(
    size: [usize; 2],
    background: Color32,
    mut paint: impl FnMut(&mut egui::Ui),
) -> egui::ColorImage {
    let ctx = egui::Context::default();
    theme::adopt(&ctx, Theme::Studio);
    // A first pass applies the fonts and sets the font atlas.
    let mut textures = HashMap::new();
    let warm = ctx.run(input(size), |_| {});
    update(&mut textures, &warm.textures_delta);
    rasterize(&ctx, size, &mut textures, |ctx| {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                ui.painter().rect_filled(screen(size), 0.0, background);
                paint(ui);
            });
    })
}

fn screen(size: [usize; 2]) -> Rect {
    Rect::from_min_size(Pos2::ZERO, Vec2::new(size[0] as f32, size[1] as f32))
}

fn input(size: [usize; 2]) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(screen(size)),
        ..Default::default()
    }
}

/// Run one frame and fill its triangles.
fn rasterize(
    ctx: &egui::Context,
    size: [usize; 2],
    textures: &mut Textures,
    run: impl FnMut(&egui::Context),
) -> egui::ColorImage {
    let output = ctx.run(input(size), run);
    update(textures, &output.textures_delta);
    let mut pixels = vec![[0.0_f32; 4]; size[0] * size[1]];
    for clipped in ctx.tessellate(output.shapes, output.pixels_per_point) {
        if let egui::epaint::Primitive::Mesh(mesh) = clipped.primitive {
            let texture = textures.get(&mesh.texture_id);
            let clip = clipped.clip_rect.intersect(screen(size));
            for triangle in mesh.indices.as_chunks::<3>().0 {
                let corners = [triangle[0], triangle[1], triangle[2]]
                    .map(|index| mesh.vertices[index as usize]);
                fill(&mut pixels, size, clip, &corners, texture);
            }
        }
    }
    let pixels = pixels
        .iter()
        .map(|[red, green, blue, alpha]| {
            let level = |value: f32| value.round().clamp(0.0, 255.0) as u8;
            Color32::from_rgba_premultiplied(
                level(*red),
                level(*green),
                level(*blue),
                level(*alpha),
            )
        })
        .collect();
    egui::ColorImage::new(size, pixels)
}

/// Keep the images that a frame sets: whole images, and patches of them.
fn update(textures: &mut Textures, delta: &egui::TexturesDelta) {
    for (id, change) in &delta.set {
        let egui::ImageData::Color(image) = &change.image;
        match change.pos {
            None => {
                let repeat = change.options.wrap_mode == egui::TextureWrapMode::Repeat;
                let image = (**image).clone();
                textures.insert(*id, Texture { image, repeat });
            }
            Some(at) => {
                if let Some(texture) = textures.get_mut(id) {
                    patch(&mut texture.image, image, at);
                }
            }
        }
    }
}

fn patch(target: &mut egui::ColorImage, part: &egui::ColorImage, [left, top]: [usize; 2]) {
    let width = part.width();
    for (row, pixels) in part.pixels.chunks(width).enumerate() {
        let start = (top + row) * target.width() + left;
        target.pixels[start..start + width].copy_from_slice(pixels);
    }
}

/// The color of `texture` at `uv`, from its nearest texel.
fn texel(texture: &Texture, uv: Pos2) -> [f32; 4] {
    let [width, height] = texture.image.size;
    let place = |at: f32, size: usize| {
        let at = if texture.repeat {
            at.rem_euclid(1.0)
        } else {
            at
        };
        ((at * size as f32).floor().max(0.0) as usize).min(size - 1)
    };
    let (x, y) = (place(uv.x, width), place(uv.y, height));
    texture.image.pixels[y * width + x]
        .to_array()
        .map(f32::from)
}

/// Fill one triangle: each pixel whose center is inside it. The center moves
/// a very small distance off the pixel grid, so a pixel on an edge between
/// two triangles goes to one of them only, as on a graphics card.
fn fill(
    pixels: &mut [[f32; 4]],
    size: [usize; 2],
    clip: Rect,
    corners: &[egui::epaint::Vertex; 3],
    texture: Option<&Texture>,
) {
    let [a, b, c] = corners.map(|corner| corner.pos);
    let area = cross(a, b, c);
    if area.abs() < 1e-6 {
        return;
    }
    let bounds = Rect::from_points(&[a, b, c]).intersect(clip);
    if !bounds.is_positive() {
        return;
    }
    for y in (bounds.top().floor() as usize)..(bounds.bottom().ceil() as usize).min(size[1]) {
        for x in (bounds.left().floor() as usize)..(bounds.right().ceil() as usize).min(size[0]) {
            let at = Pos2::new(x as f32 + 0.5013, y as f32 + 0.5007);
            let weights = [cross(b, c, at), cross(c, a, at), cross(a, b, at)].map(|w| w / area);
            if weights.iter().all(|weight| *weight >= 0.0) && clip.contains(at) {
                blend(
                    &mut pixels[y * size[0] + x],
                    shade(corners, weights, texture),
                );
            }
        }
    }
}

fn cross(a: Pos2, b: Pos2, c: Pos2) -> f32 {
    (b - a).x * (c - a).y - (b - a).y * (c - a).x
}

/// The premultiplied color of a point with barycentric `weights`.
fn shade(
    corners: &[egui::epaint::Vertex; 3],
    weights: [f32; 3],
    texture: Option<&Texture>,
) -> [f32; 4] {
    let mut color = [0.0; 4];
    let mut uv = Vec2::ZERO;
    for (corner, weight) in corners.iter().zip(weights) {
        for (level, value) in color.iter_mut().zip(corner.color.to_array()) {
            *level += f32::from(value) * weight;
        }
        uv += corner.uv.to_vec2() * weight;
    }
    let image = texture.map_or([255.0; 4], |texture| texel(texture, uv.to_pos2()));
    std::array::from_fn(|channel| color[channel] * image[channel] / 255.0)
}

fn blend(pixel: &mut [f32; 4], source: [f32; 4]) {
    let keep = 1.0 - source[3] / 255.0;
    for (level, value) in pixel.iter_mut().zip(source) {
        *level = value + *level * keep;
    }
}
