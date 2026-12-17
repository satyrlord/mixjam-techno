use super::super::controls::contrast;
use super::super::hardware::raster;
use super::super::theme::{self, Theme};
use super::gel::glow_color;
use super::light::{Tile, paint_tile};
use super::water::{CAUSTIC, Caustic, caustic_tile};
use eframe::egui::{self, Color32, Pos2, Rect, Vec2};

/// The signed distance from `point` to the edge of `rect` with corners of
/// `radius`: negative inside, positive outside.
fn rounded_distance(point: Pos2, rect: Rect, radius: f32) -> f32 {
    let offset = (point - rect.center()).abs() - rect.size() / 2.0 + Vec2::splat(radius);
    offset.max(Vec2::ZERO).length() + offset.x.max(offset.y).min(0.0) - radius
}

/// One frame of `size` with `pattern` tiled over each of `rects`.
fn tiled(size: [usize; 2], pattern: egui::ColorImage, rects: &[(Rect, f32)]) -> egui::ColorImage {
    let mut kept = None;
    let image = raster::render(size, Color32::BLACK, |painter| {
        let texture = painter.ctx().load_texture(
            "material-test-tile",
            pattern.clone(),
            egui::TextureOptions::NEAREST_REPEAT,
        );
        for &(rect, radius) in rects {
            paint_tile(
                painter,
                rect,
                radius,
                Tile::fixed(texture.id(), pattern.size),
            );
        }
        kept = Some(texture);
    });
    drop(kept);
    image
}

#[test]
fn a_clipped_tile_covers_its_rounded_rect_and_nothing_outside_it() {
    let rect = Rect::from_min_max(Pos2::new(10.0, 12.0), Pos2::new(70.0, 52.0));
    let radius = 12.0;
    let white = egui::ColorImage::new([4, 4], vec![Color32::WHITE; 16]);
    let image = tiled([80, 64], white, &[(rect, radius)]);
    for (index, pixel) in image.pixels.iter().enumerate() {
        let (x, y) = (index % 80, index / 80);
        let center = Pos2::new(x as f32 + 0.5, y as f32 + 0.5);
        let distance = rounded_distance(center, rect, radius);
        if distance < -1.0 {
            assert_eq!(pixel.r(), 255, "uncovered inside at {x},{y}");
        } else if distance > 1.0 {
            assert_eq!(pixel.r(), 0, "painted outside at {x},{y}");
        }
    }
    // The corner beyond the curve stays bare.
    assert_eq!(image.pixels[13 * 80 + 11].r(), 0);
}

#[test]
fn a_tile_is_fixed_to_the_screen_not_to_its_surface() {
    // Two columns of texels: white, then black.
    let stripes = egui::ColorImage::new([2, 1], vec![Color32::WHITE, Color32::BLACK]);
    let rects = [
        (
            Rect::from_min_max(Pos2::new(3.0, 2.0), Pos2::new(30.0, 20.0)),
            4.0,
        ),
        (
            Rect::from_min_max(Pos2::new(36.0, 2.0), Pos2::new(61.0, 20.0)),
            4.0,
        ),
    ];
    let image = tiled([64, 24], stripes, &rects);
    for x in (6..27).chain(39..58) {
        let level = image.pixels[10 * 64 + x].r();
        let expected = if x % 2 == 0 { 255 } else { 0 };
        assert_eq!(level, expected, "column {x}");
    }
}

#[test]
fn a_square_tile_fills_whole_pixels_with_no_fade() {
    let rect = Rect::from_min_max(Pos2::new(4.0, 6.0), Pos2::new(20.0, 14.0));
    let white = egui::ColorImage::new([4, 4], vec![Color32::WHITE; 16]);
    let image = tiled([24, 20], white, &[(rect, 0.0)]);
    for (index, pixel) in image.pixels.iter().enumerate() {
        let (x, y) = (index % 24, index / 24);
        let inside = (4..20).contains(&x) && (6..14).contains(&y);
        assert_eq!(pixel.r(), if inside { 255 } else { 0 }, "pixel {x},{y}");
    }
}

#[test]
fn the_caustic_tile_repeats_without_a_seam() {
    let caustic = Caustic::new(0xa9e0);
    let period = CAUSTIC as f32;
    for step in 0..512 {
        let along = step as f32 * 0.5 + 0.25;
        for across in [0.25, 0.5, 0.75] {
            let pairs = [
                (Pos2::new(across, along), Pos2::new(across + period, along)),
                (Pos2::new(along, across), Pos2::new(along, across + period)),
            ];
            for (start, wrapped) in pairs {
                let gap = (caustic.light(start) - caustic.light(wrapped)).abs() * 255.0;
                assert!(gap <= 1.0, "seam at {start:?}: {gap:.2} levels");
            }
        }
    }
}

#[test]
fn the_caustic_tile_is_the_same_for_the_same_seed_and_light_only() {
    let tile = caustic_tile(7);
    assert_eq!(tile.pixels, caustic_tile(7).pixels);
    assert_ne!(tile.pixels, caustic_tile(8).pixels);
    let lit = tile.pixels.iter().filter(|texel| texel.a() > 0).count();
    let share = lit as f32 / tile.pixels.len() as f32;
    assert!((0.05..0.4).contains(&share), "lit share {share:.3}");
    for texel in &tile.pixels {
        let [red, green, blue, alpha] = texel.to_array();
        assert!(red == alpha && green == alpha && blue == alpha, "{texel:?}");
    }
}

#[test]
fn an_on_state_label_keeps_its_contrast_over_the_brightest_glow() {
    theme::paint_as(Theme::Aero);
    let r = theme::roles();
    let mut accents = vec![r.accent];
    accents.extend(r.tools.iter().map(|(_, accent)| *accent));
    for face in [r.face, r.face.lerp_to_gamma(Color32::WHITE, 0.09)] {
        // The foot of a gel key: the plastic's shade under the full glow.
        let foot = face.lerp_to_gamma(Color32::BLACK, theme::PLASTIC_SHADE);
        for &accent in &accents {
            let lit = foot.blend(glow_color(accent));
            let ratio = contrast(r.text, lit);
            assert!(
                ratio >= 4.5,
                "text over the glow of {accent:?}: {ratio:.2}:1"
            );
            let ratio = contrast(accent, lit);
            assert!(
                ratio >= 3.0,
                "an icon in {accent:?} over its glow: {ratio:.2}:1"
            );
        }
    }
    theme::paint_as(Theme::Studio);
}

#[test]
fn the_plate_sheen_only_darkens_and_its_streak_meets_the_plate() {
    use super::super::master::sheen;
    use super::metal::{SHEEN_PEAK, plate_light};
    let highest = (0..=1000)
        .map(|step| sheen(step as f32 / 1000.0))
        .fold(f32::MIN, f32::max);
    assert!(highest <= SHEEN_PEAK, "the sheen rises to {highest}");
    assert!(highest > SHEEN_PEAK - 0.001, "the sheen peaks at {highest}");
    // Away from the lamp, a plate only darkens.
    let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0));
    for step in 0..=40 {
        let point = rect.lerp_inside(Vec2::new(1.0, step as f32 / 40.0));
        assert!(plate_light(rect, point) < 0.002, "light at {point:?}");
    }
}

#[test]
fn print_reads_under_smoked_glass_and_over_the_middle_of_a_lit_key() {
    use super::super::controls::instrument::scope_colors;
    use super::metal::{under_glass, under_lamp};
    theme::paint_as(Theme::Vintage);
    let r = theme::roles();
    // A value in a well, and a scope's title and trace, under the band.
    for text in [r.text, r.legend] {
        let ratio = contrast(text, under_glass(r.ink));
        assert!(ratio >= 4.5, "value {text:?} under glass: {ratio:.2}:1");
    }
    for (_, accent) in r.tools {
        let (back, trace) = scope_colors(accent);
        let ratio = contrast(r.legend, under_glass(back));
        assert!(ratio >= 4.5, "scope title on {back:?}: {ratio:.2}:1");
        let ratio = contrast(trace, under_glass(back));
        assert!(ratio >= 3.0, "scope trace {trace:?}: {ratio:.2}:1");
    }
    // A lit key's label and icon over the lamp, on the key at rest, at its
    // light top, and hovered.
    let white = |color: Color32, share: f32| color.lerp_to_gamma(Color32::WHITE, share);
    for face in [
        r.face,
        white(r.face, 0.05),
        white(r.face, 0.09),
        white(white(r.face, 0.09), 0.05),
    ] {
        let lit = under_lamp(face);
        for (what, color, minimum) in [
            ("label", r.text, 4.5),
            ("legend", r.legend, 4.5),
            ("icon", r.accent, 3.0),
            ("switch icon", r.tools[0].1, 3.0),
        ] {
            let ratio = contrast(color, lit);
            assert!(ratio >= minimum, "{what} over a lit {face:?}: {ratio:.2}:1");
        }
    }
    theme::paint_as(Theme::Studio);
}

#[test]
fn plate_wear_is_seeded_and_keeps_to_the_corners_and_the_lower_edge() {
    use super::anodized::{
        CHIP_FROM_CORNER, CHIP_RADIUS, DUST_ALPHA, DUST_CLEAR, DUST_DEPTH, DUST_RADIUS, FACE_INSET,
        MIN_SIZE, wear_of,
    };
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;
    for size in [MIN_SIZE, Vec2::new(240.0, 140.0), Vec2::new(1100.0, 720.0)] {
        let rect = Rect::from_min_size(Pos2::new(37.0, 81.0), size);
        let face = rect.shrink(FACE_INSET);
        // The corner screws sit 7.5 points in, 2.3 points round.
        let screws = [
            rect.left_top() + Vec2::splat(7.5),
            rect.right_top() + Vec2::new(-7.5, 7.5),
            rect.left_bottom() + Vec2::new(7.5, -7.5),
            rect.right_bottom() - Vec2::splat(7.5),
        ];
        for seed in 0..60_u64 {
            let wear = wear_of(rect, seed);
            assert_eq!(wear, wear_of(rect, seed));
            assert!((1..=2).contains(&wear.chips.len()), "{seed}");
            for chip in &wear.chips {
                let on_edge = [face.left(), face.right()]
                    .iter()
                    .any(|x| near(chip.center.x, *x))
                    || [face.top(), face.bottom()]
                        .iter()
                        .any(|y| near(chip.center.y, *y));
                assert!(on_edge, "{chip:?}");
                let from_corner = [
                    face.left_top(),
                    face.right_top(),
                    face.left_bottom(),
                    face.right_bottom(),
                ]
                .iter()
                .map(|corner| chip.center.distance(*corner))
                .fold(f32::INFINITY, f32::min);
                assert!(
                    (CHIP_FROM_CORNER[0] - 0.01..=CHIP_FROM_CORNER[1] + 0.01)
                        .contains(&from_corner),
                    "{chip:?}"
                );
                for point in &chip.rim {
                    assert!(face.expand(0.01).contains(*point), "{point:?} {chip:?}");
                    assert!(chip.center.distance(*point) <= CHIP_RADIUS[1] + 0.01);
                    for screw in screws {
                        assert!(point.distance(screw) > 3.0, "{point:?} on a screw");
                    }
                }
            }
            let mut corners: Vec<_> = wear
                .chips
                .iter()
                .map(|chip| {
                    (
                        chip.center.x < face.center().x,
                        chip.center.y < face.center().y,
                    )
                })
                .collect();
            corners.dedup();
            assert_eq!(corners.len(), wear.chips.len(), "two chips at one corner");
            for speck in &wear.dust {
                assert!((DUST_RADIUS[0]..=DUST_RADIUS[1]).contains(&speck.radius));
                assert!((DUST_ALPHA[0]..=DUST_ALPHA[1]).contains(&speck.alpha));
                assert!(speck.center.y + speck.radius <= face.bottom() + 0.01);
                assert!(speck.center.y - speck.radius >= face.bottom() - DUST_DEPTH - 0.01);
                assert!(speck.center.x >= face.left() + DUST_CLEAR - 0.01);
                assert!(speck.center.x <= face.right() - DUST_CLEAR + 0.01);
            }
        }
        assert_ne!(wear_of(rect, 1), wear_of(rect, 2));
    }
    for small in [Vec2::new(95.0, 200.0), Vec2::new(300.0, 63.0)] {
        let wear = wear_of(Rect::from_min_size(Pos2::ZERO, small), 7);
        assert!(wear.chips.is_empty() && wear.dust.is_empty(), "{small:?}");
    }
}
