//! A small renderer for tests: it fills the triangles of one egui frame on the
//! CPU, with their textures, and blends them as egui does, in gamma space with
//! premultiplied alpha. Tests use it to look at the pixels that a painter
//! makes.
use eframe::egui::{self, Color32, Pos2, Rect, Vec2};
use std::collections::HashMap;

/// Run one frame of `size` points at 1 pixel for each point, with `paint`
/// drawing on the background layer, and give its pixels.
pub(super) fn render(
    size: [usize; 2],
    background: Color32,
    paint: impl FnMut(&egui::Painter),
) -> egui::ColorImage {
    let ctx = egui::Context::default();
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(size[0] as f32, size[1] as f32));
    let input = egui::RawInput {
        screen_rect: Some(screen),
        ..Default::default()
    };
    let mut paint = paint;
    let output = ctx.run(input, |ctx| {
        let painter = ctx.layer_painter(egui::LayerId::background());
        painter.rect_filled(screen, 0.0, background);
        paint(&painter);
    });
    let textures = textures(&output.textures_delta);
    let mut pixels = vec![[0.0_f32; 4]; size[0] * size[1]];
    for clipped in ctx.tessellate(output.shapes, output.pixels_per_point) {
        if let egui::epaint::Primitive::Mesh(mesh) = clipped.primitive {
            let texture = textures.get(&mesh.texture_id);
            let clip = clipped.clip_rect.intersect(screen);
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

/// The full images that the frame sets, by texture.
fn textures(delta: &egui::TexturesDelta) -> HashMap<egui::TextureId, egui::ColorImage> {
    let mut images = HashMap::new();
    for (id, change) in &delta.set {
        let egui::ImageData::Color(image) = &change.image;
        if change.pos.is_none() {
            images.insert(*id, (**image).clone());
        }
    }
    images
}

/// The color of `image` at `uv`, from its nearest texel.
fn texel(image: &egui::ColorImage, uv: Pos2) -> [f32; 4] {
    let [width, height] = image.size;
    let x = ((uv.x * width as f32).floor().max(0.0) as usize).min(width - 1);
    let y = ((uv.y * height as f32).floor().max(0.0) as usize).min(height - 1);
    image.pixels[y * width + x].to_array().map(f32::from)
}

/// Fill one triangle: each pixel whose center is inside it.
fn fill(
    pixels: &mut [[f32; 4]],
    size: [usize; 2],
    clip: Rect,
    corners: &[egui::epaint::Vertex; 3],
    texture: Option<&egui::ColorImage>,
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
            let at = Pos2::new(x as f32 + 0.5, y as f32 + 0.5);
            let weights = [cross(b, c, at), cross(c, a, at), cross(a, b, at)].map(|w| w / area);
            if weights.iter().all(|weight| *weight >= -1e-4) && clip.contains(at) {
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
    texture: Option<&egui::ColorImage>,
) -> [f32; 4] {
    let mut color = [0.0; 4];
    let mut uv = Vec2::ZERO;
    for (corner, weight) in corners.iter().zip(weights) {
        for (level, value) in color.iter_mut().zip(corner.color.to_array()) {
            *level += f32::from(value) * weight;
        }
        uv += corner.uv.to_vec2() * weight;
    }
    let image = texture.map_or([255.0; 4], |image| texel(image, uv.to_pos2()));
    std::array::from_fn(|channel| color[channel] * image[channel] / 255.0)
}

fn blend(pixel: &mut [f32; 4], source: [f32; 4]) {
    let keep = 1.0 - source[3] / 255.0;
    for (level, value) in pixel.iter_mut().zip(source) {
        *level = value + *level * keep;
    }
}
