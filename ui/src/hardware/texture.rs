//! The hardware texture cache. Each part is made once for each pixel size and
//! seed variant, and kept in egui memory for the life of the context. A
//! texture is drawn at one texel for each physical pixel and never stretched.
use eframe::egui::{self, Color32, Pos2};

/// The number of seed variants of a part. A widget keeps its variant, so a
/// row of knobs does not repeat one grain.
pub(in super::super) const VARIANTS: u8 = 4;

/// The samples along each side of a texel.
const SAMPLES: usize = 3;

/// What one texture shows: the part, its size in physical pixels, and its
/// seed variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in super::super) struct Key {
    pub(in super::super) part: &'static str,
    pub(in super::super) size: [usize; 2],
    pub(in super::super) variant: u8,
}

/// The seed variant of the widget `id`. It does not change between frames.
pub(in super::super) fn variant(id: egui::Id) -> u8 {
    (id.value() % u64::from(VARIANTS)) as u8
}

/// The texture of `key`. `make` draws it the first time; later calls give
/// the kept texture.
pub(in super::super) fn texture(
    ctx: &egui::Context,
    key: Key,
    options: egui::TextureOptions,
    make: impl FnOnce(Key) -> egui::ColorImage,
) -> egui::TextureHandle {
    let id = egui::Id::new(("hardware-texture", key));
    if let Some(handle) = ctx.data(|data| data.get_temp::<egui::TextureHandle>(id)) {
        return handle;
    }
    let image = make(key);
    debug_assert_eq!(
        image.size, key.size,
        "a {} image has the wrong size",
        key.part
    );
    let [width, height] = key.size;
    let name = format!("hardware-{}-{width}x{height}-{}", key.part, key.variant);
    let handle = ctx.load_texture(name, image, options);
    ctx.data_mut(|data| data.insert_temp(id, handle.clone()));
    handle
}

/// An image of `size` texels. Each texel is the mean of 3 by 3 samples of
/// `shade`, which gets a point in texels from the upper-left corner and gives
/// a premultiplied color in 8-bit levels: red, green, blue, and alpha.
pub(in super::super) fn sampled(
    size: [usize; 2],
    shade: impl Fn(Pos2) -> [f32; 4],
) -> egui::ColorImage {
    let [width, height] = size;
    let pixels = (0..width * height)
        .map(|index| texel(index % width, index / width, &shade))
        .collect();
    egui::ColorImage::new(size, pixels)
}

/// The mean of the samples in the texel at column `x` and row `y`.
fn texel(x: usize, y: usize, shade: &impl Fn(Pos2) -> [f32; 4]) -> Color32 {
    let mut sum = [0.0_f32; 4];
    for index in 0..SAMPLES * SAMPLES {
        let offset = |step: usize| (step as f32 + 0.5) / SAMPLES as f32;
        let at = Pos2::new(
            x as f32 + offset(index % SAMPLES),
            y as f32 + offset(index / SAMPLES),
        );
        for (total, level) in sum.iter_mut().zip(shade(at)) {
            *total += level;
        }
    }
    let [red, green, blue, alpha] = sum.map(|total| {
        (total / (SAMPLES * SAMPLES) as f32)
            .round()
            .clamp(0.0, 255.0) as u8
    });
    Color32::from_rgba_premultiplied(red, green, blue, alpha)
}

/// Lay `shade` over `color` with `alpha`. Both are premultiplied levels.
pub(in super::super) fn over(color: &mut [f32; 4], shade: [f32; 3], alpha: f32) {
    for (level, paint) in color.iter_mut().zip(shade) {
        *level = *level * (1.0 - alpha) + paint * alpha;
    }
    color[3] = color[3] * (1.0 - alpha) + 255.0 * alpha;
}
