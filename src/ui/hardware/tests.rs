use super::lamp::{LAMP, box_normal, facing, rounded_box, smooth};
use super::texture::{Key, VARIANTS, sampled, texture, variant};
use eframe::egui::{self, Pos2, Rect, Vec2};
use std::cell::Cell;

/// A small lit tile: a rounded box with grain, and an edge that faces the
/// lamp. It uses each piece that a part recipe uses.
fn sample_image(key: Key) -> egui::ColorImage {
    let [width, height] = key.size;
    let grain = super::super::grain::soft_field(key.size, u64::from(key.variant) + 7);
    let rect = Rect::from_min_size(
        Pos2::new(1.0, 1.0),
        Vec2::new(width as f32, height as f32) - Vec2::splat(2.0),
    );
    sampled(key.size, |at| {
        let distance = rounded_box(at, rect, 3.0);
        let cover = smooth(0.5, -0.5, distance);
        let light = facing(box_normal(at, rect, 3.0)) * smooth(-1.5, 0.0, distance);
        let column = (at.x as usize).min(width - 1);
        let row = (at.y as usize).min(height - 1);
        let level = 50.0 + 30.0 * light + 4.0 * grain[row * width + column];
        [level * cover, level * cover, level * cover, 255.0 * cover]
    })
}

fn key(variant: u8) -> Key {
    Key {
        part: "sample",
        size: [16, 12],
        variant,
    }
}

#[test]
fn a_hardware_texture_is_made_once() {
    let ctx = egui::Context::default();
    let made = Cell::new(0);
    let get = |key: Key| {
        texture(&ctx, key, egui::TextureOptions::LINEAR, |key| {
            made.set(made.get() + 1);
            sample_image(key)
        })
    };
    let first = get(key(0));
    let again = get(key(0));
    assert_eq!(made.get(), 1, "the second call makes no new image");
    assert_eq!(first.id(), again.id());

    let other_variant = get(key(1));
    let other_size = get(Key {
        size: [20, 12],
        ..key(0)
    });
    let other_part = get(Key {
        part: "other",
        ..key(0)
    });
    assert_eq!(
        made.get(),
        4,
        "each part, size, and variant has its own texture"
    );
    let ids = [
        first.id(),
        other_variant.id(),
        other_size.id(),
        other_part.id(),
    ];
    for (index, id) in ids.iter().enumerate() {
        assert!(!ids[index + 1..].contains(id), "texture {index} is shared");
    }
    assert_eq!(first.size(), [16, 12], "one texel for each pixel");

    let fresh = egui::Context::default();
    let own = texture(&fresh, key(0), egui::TextureOptions::LINEAR, |key| {
        made.set(made.get() + 1);
        sample_image(key)
    });
    assert_eq!(made.get(), 5, "each context keeps its own textures");
    assert_eq!(own.size(), first.size());
}

#[test]
fn hardware_textures_are_the_same_on_every_run() {
    let first = sample_image(key(2));
    let again = sample_image(key(2));
    assert_eq!(
        first.pixels, again.pixels,
        "the same seed gives the same texels"
    );
    assert_ne!(
        first.pixels,
        sample_image(key(3)).pixels,
        "the variant changes the grain"
    );

    for id in [
        egui::Id::new("knob"),
        egui::Id::new(("knob", 7)),
        egui::Id::NULL,
    ] {
        assert!(variant(id) < VARIANTS);
        assert_eq!(variant(id), variant(id), "a widget keeps its variant");
    }
    let spread: std::collections::BTreeSet<u8> = (0..64)
        .map(|index| variant(egui::Id::new(("knob", index))))
        .collect();
    assert_eq!(
        spread.len(),
        usize::from(VARIANTS),
        "widgets use every variant"
    );
}

#[test]
fn the_lamp_is_at_the_upper_left() {
    const {
        assert!(
            LAMP.x < 0.0 && LAMP.y < 0.0,
            "the lamp is up and to the left"
        );
        assert!(
            LAMP.y.abs() > LAMP.x.abs(),
            "the lamp is higher than it is to the left"
        );
    }
    assert!(
        (LAMP.length() - 1.0).abs() < 1e-3,
        "the direction has unit length"
    );

    assert!(facing(Vec2::new(-1.0, -1.0)) > 0.9);
    assert!(facing(Vec2::new(1.0, 1.0)) < -0.9);
    assert_eq!(facing(Vec2::ZERO), 0.0);

    let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(40.0, 20.0));
    assert!(
        rounded_box(rect.center(), rect, 4.0) < 0.0,
        "inside is negative"
    );
    assert!(
        rounded_box(Pos2::new(45.0, 10.0), rect, 4.0) > 0.0,
        "outside is positive"
    );
    assert!(
        rounded_box(Pos2::new(20.0, 0.0), rect, 4.0).abs() < 1e-4,
        "the top edge is zero"
    );
    let corner = rounded_box(Pos2::ZERO, rect, 4.0);
    assert!(
        (corner - (2.0_f32.sqrt() * 4.0 - 4.0)).abs() < 1e-4,
        "the corner is round"
    );

    let lit = facing(box_normal(Pos2::new(1.0, 1.0), rect, 4.0));
    let shaded = facing(box_normal(Pos2::new(39.0, 19.0), rect, 4.0));
    assert!(
        lit > 0.9 && shaded < -0.9,
        "the upper-left edge faces the lamp: {lit}, {shaded}"
    );
    assert!(
        facing(box_normal(Pos2::new(20.0, 0.5), rect, 4.0)) > 0.8,
        "the top edge is lit"
    );
    assert!(
        facing(box_normal(Pos2::new(20.0, 19.5), rect, 4.0)) < -0.8,
        "the foot is in shade"
    );

    assert_eq!(smooth(0.0, 2.0, -1.0), 0.0);
    assert_eq!(smooth(0.0, 2.0, 1.0), 0.5);
    assert_eq!(smooth(0.0, 2.0, 3.0), 1.0);
    assert_eq!(smooth(1.0, -1.0, 2.0), 0.0, "a reversed step falls");
}
