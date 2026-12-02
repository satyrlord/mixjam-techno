use super::super::theme::{self, DialFace, KnobStyle, with_hardware, with_knob_style};
use super::fader::{fader_cap_image_size, slider_cap_image_size};
use super::knob::{
    Finish, body_image, cap_image, cap_radius, direction, finish, image_side, pointer, tick_count,
};
use super::panel::TILE;
use super::raster::render;
use super::texture::VARIANTS;
use eframe::egui::{self, Color32, Pos2, Vec2};

/// Every knob diameter that the tools use, in points.
const DIAMETERS: [f32; 8] = [16.0, 28.0, 30.0, 32.0, 34.0, 36.0, 40.0, 44.0];
const PANEL: Color32 = Color32::from_rgb(47, 50, 54);

fn luminance(color: Color32) -> f32 {
    let [red, green, blue, _] = color.to_array().map(f32::from);
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

fn at(image: &egui::ColorImage, point: Pos2) -> Color32 {
    image.pixels[point.y as usize * image.width() + point.x as usize]
}

/// Paint one hardware knob through the shared dial painter.
fn knob(painter: &egui::Painter, center: Pos2, diameter: f32, fraction: f32, enabled: bool) {
    let face = DialFace {
        center,
        radius: diameter / 2.0,
        fraction,
        accent: Color32::WHITE,
        on_light: false,
        enabled,
        id: egui::Id::new(("knob", diameter.to_bits())),
    };
    with_hardware(|| theme::dial(painter, &face));
}

/// The mean luminance of the cap's chamfer where it faces toward the lamp,
/// and where it faces away.
fn chamfer_light(image: &egui::ColorImage, diameter: f32) -> (f32, f32) {
    let middle = image.width() as f32 / 2.0;
    let cap = cap_radius(diameter);
    let (mut toward, mut away) = (Vec::new(), Vec::new());
    for (index, texel) in image.pixels.iter().enumerate() {
        let offset = Vec2::new(
            (index % image.width()) as f32 + 0.5 - middle,
            (index / image.width()) as f32 + 0.5 - middle,
        );
        let distance = offset.length();
        if !(cap - 1.3..=cap - 0.1).contains(&distance) {
            continue;
        }
        let side = offset.normalized().dot(Vec2::new(-1.0, -1.0).normalized());
        if side > 0.5 {
            toward.push(luminance(*texel));
        } else if side < -0.5 {
            away.push(luminance(*texel));
        }
    }
    let mean = |values: &[f32]| values.iter().sum::<f32>() / values.len() as f32;
    (mean(&toward), mean(&away))
}

#[test]
fn a_knob_is_brighter_toward_the_lamp() {
    for diameter in DIAMETERS {
        for cap in [Finish::Black, Finish::Silver] {
            let (toward, away) = chamfer_light(&cap_image(diameter, 1.0, cap, 0), diameter);
            assert!(
                toward > away + 25.0,
                "{diameter} {cap:?}: upper left {toward}, lower right {away}"
            );
        }
    }
}

#[test]
fn knob_variants_differ_only_a_little() {
    for cap in [Finish::Black, Finish::Silver] {
        let images: Vec<_> = (0..VARIANTS)
            .map(|variant| cap_image(40.0, 1.0, cap, variant))
            .collect();
        let mean = |image: &egui::ColorImage| {
            image
                .pixels
                .iter()
                .map(|texel| luminance(*texel))
                .sum::<f32>()
                / image.pixels.len() as f32
        };
        for (index, first) in images.iter().enumerate() {
            for second in &images[index + 1..] {
                assert_ne!(
                    first.pixels, second.pixels,
                    "{cap:?}: two variants are the same"
                );
                let change = first
                    .pixels
                    .iter()
                    .zip(&second.pixels)
                    .map(|(a, b)| (luminance(*a) - luminance(*b)).abs())
                    .sum::<f32>()
                    / first.pixels.len() as f32;
                assert!(
                    change < 8.0,
                    "{cap:?}: variants differ by {change} on average"
                );
                let shift = (mean(first) - mean(second)).abs();
                assert!(
                    shift < 3.0,
                    "{cap:?}: variants differ in brightness by {shift}"
                );
            }
        }
    }
}

#[test]
fn the_knob_pointer_follows_the_value() {
    let center = Pos2::new(40.0, 40.0);
    let [_, low] = pointer(center, 36.0, 0.0);
    let [_, middle] = pointer(center, 36.0, 0.5);
    let [_, high] = pointer(center, 36.0, 1.0);
    assert!(
        low.x < center.x && low.y > center.y,
        "0 points to the lower left"
    );
    assert!(
        (middle.x - center.x).abs() < 1e-4 && middle.y < center.y,
        "0.5 points up"
    );
    assert!(
        high.x > center.x && high.y > center.y,
        "1 points to the lower right"
    );
    assert!(
        (low.x - center.x + (high.x - center.x)).abs() < 1e-4,
        "the stops are mirrored"
    );

    for fraction in [0.0, 0.5, 1.0] {
        let image = render([80, 80], PANEL, |painter| {
            knob(painter, center, 36.0, fraction, true)
        });
        let reach = cap_radius(36.0) * 0.6;
        let paint = luminance(at(&image, center + direction(fraction) * reach));
        let opposite = luminance(at(&image, center - direction(fraction) * reach));
        assert!(paint > 150.0, "{fraction}: the pointer paint is {paint}");
        assert!(
            opposite < 90.0,
            "{fraction}: the cap across from it is {opposite}"
        );
    }
}

#[test]
fn a_disabled_knob_fades_its_scale_and_pointer() {
    let center = Pos2::new(50.0, 50.0);
    let mark = center + direction(0.5) * (20.0 + 4.5);
    let tip = pointer(center, 40.0, 0.5)[1] - Vec2::new(0.0, -1.0);
    let draw = |enabled| {
        render([100, 100], PANEL, |painter| {
            knob(painter, center, 40.0, 0.5, enabled)
        })
    };
    let (on, off) = (draw(true), draw(false));
    // Each mark against the surface 4 points to its side: panel or cap.
    let aside = Vec2::new(4.0, 0.0);
    let contrast = |image: &egui::ColorImage, point: Pos2| {
        (luminance(at(image, point)) - luminance(at(image, point + aside))).abs()
    };
    for (name, point) in [("scale", mark), ("pointer", tip)] {
        let lit = contrast(&on, point);
        let faded = contrast(&off, point);
        assert!(
            faded < lit * 0.7,
            "{name}: enabled {lit}, disabled {faded} from the panel"
        );
    }
    assert_eq!(tick_count(40.0), 11);
    assert_eq!(tick_count(28.0), 7);
    assert_eq!(tick_count(16.0), 0, "small knobs have no scale");
}

#[test]
fn hardware_textures_stay_below_their_budget() {
    const BUDGET: usize = 4 << 20;
    let mut sides: Vec<usize> = DIAMETERS
        .iter()
        .map(|diameter| image_side(*diameter, 1.0))
        .collect();
    // A body and a cap for each finish and variant, at 4 bytes a texel, plus
    // the panel grain tile and the fader/slider caps.
    let fader_caps = [
        fader_cap_image_size(1.0, 1.0),
        slider_cap_image_size(1.0, 1.0),
    ]
    .into_iter()
    .map(|[width, height]| width * height * 4)
    .sum::<usize>();
    let bytes: usize = sides
        .iter()
        .map(|side| side * side * 4 * (1 + 2 * usize::from(VARIANTS)))
        .sum::<usize>()
        + TILE * TILE * 4
        + fader_caps;
    assert!(bytes < BUDGET, "hardware textures take {bytes} bytes");
    sides.dedup();
    assert_eq!(
        sides.len(),
        DIAMETERS.len(),
        "each diameter has its own image size"
    );
    assert_eq!(finish(36.0), Finish::Black);
    assert_eq!(finish(40.0), Finish::Silver);
    let body = body_image(44.0, 1.0);
    assert_eq!(body.size, [image_side(44.0, 1.0); 2]);
}

/// Draws every knob size and style into one image to look at. Run it by
/// name; it writes `MIXJAM_KNOB_SHEET` or `knob-sheet.bmp` in the temp folder.
#[test]
#[ignore = "writes an image to look at"]
fn knob_sheet() {
    const CELL: f32 = 96.0;
    let styles = [
        ("plain", KnobStyle::Default, true),
        ("disabled", KnobStyle::Default, false),
        ("phenolic", KnobStyle::DarkPhenolic([246, 178, 64]), true),
        ("anodized", KnobStyle::Anodized([196, 64, 52]), true),
        ("chrome", KnobStyle::BrushedChrome([20, 22, 24]), true),
    ];
    let size = [
        (CELL as usize) * DIAMETERS.len(),
        (CELL as usize) * styles.len(),
    ];
    let image = render(size, PANEL, |painter| {
        for (row, (_, style, enabled)) in styles.iter().enumerate() {
            for (column, diameter) in DIAMETERS.iter().enumerate() {
                let center = Pos2::new(column as f32 + 0.5, row as f32 + 0.45) * CELL;
                let fraction = column as f32 / (DIAMETERS.len() - 1) as f32;
                with_knob_style(*style, || {
                    knob(painter, center, *diameter, fraction, *enabled)
                });
            }
        }
    });
    let path = std::env::var_os("MIXJAM_KNOB_SHEET")
        .map_or_else(|| std::env::temp_dir().join("knob-sheet.bmp"), Into::into);
    super::super::write_bmp(&path, &image).expect("the sheet is written");
    eprintln!("knob sheet: {}", path.display());
}
