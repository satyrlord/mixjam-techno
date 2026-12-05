use super::super::controls::{self, contrast};
use super::super::grain;
use super::super::theme::{
    self, DialFace, HARDWARE_GRAIN, HARDWARE_LEGEND, HARDWARE_LEGEND_DIM, with_hardware,
};
use super::lamp::rounded_box;
use super::panel::{self, PANEL_RADIUS, TILE, body_color, grain_levels, grain_texel, pool, relief};
use super::raster::{render, render_ui};
use eframe::egui::{self, Color32, Pos2, Rangef, Rect, Vec2};

const PANEL: Color32 = Color32::from_rgb(47, 50, 54);
const ROOM: Color32 = Color32::from_rgb(18, 20, 23);

fn at(image: &egui::ColorImage, index: usize) -> Pos2 {
    Pos2::new(
        (index % image.width()) as f32 + 0.5,
        (index / image.width()) as f32 + 0.5,
    )
}

/// The tile moved 5 texels left and 3 up, wrapping around.
fn shifted(values: &[f32]) -> Vec<f32> {
    (0..TILE * TILE)
        .map(|index| {
            let (x, y) = ((index % TILE + 5) % TILE, (index / TILE + 3) % TILE);
            values[y * TILE + x]
        })
        .collect()
}

#[test]
fn the_panel_grain_tiles_without_a_seam() {
    // The relief of moved noise is the moved relief only when the neighbours
    // of the edge texels wrap to the far edge.
    let white = grain::field([TILE, TILE], 99, |random, _| random.normal());
    assert_eq!(
        relief(&shifted(&white), [TILE, TILE]),
        shifted(&relief(&white, [TILE, TILE])),
        "the grain wraps at the tile edges"
    );

    // The steps across the seam are as large as the steps inside the tile.
    let levels = grain_levels();
    let step = |pairs: &[(usize, usize)]| {
        pairs
            .iter()
            .map(|(a, b)| (levels[*a] - levels[*b]).abs())
            .sum::<f32>()
            / pairs.len() as f32
    };
    let row = |index: usize, x: usize| index * TILE + x;
    let column = |index: usize, y: usize| y * TILE + index;
    let seam: Vec<_> = (0..TILE)
        .flat_map(|i| {
            [
                (row(i, TILE - 1), row(i, 0)),
                (column(i, TILE - 1), column(i, 0)),
            ]
        })
        .collect();
    let inside: Vec<_> = (0..TILE)
        .flat_map(|i| [(row(i, 60), row(i, 61)), (column(i, 60), column(i, 61))])
        .collect();
    let (seam, inside) = (step(&seam), step(&inside));
    assert!(
        (seam - inside).abs() < inside * 0.2,
        "steps across the seam {seam}, inside {inside}"
    );

    let bound = f32::from(HARDWARE_GRAIN);
    assert!(levels.iter().all(|level| level.abs() <= bound));
    assert!(
        levels.iter().any(|level| level.abs() >= 1.5),
        "the grain shows"
    );
    assert_eq!(
        grain_texel(2.2),
        Color32::from_rgba_premultiplied(2, 2, 2, 0)
    );
    assert_eq!(grain_texel(-2.2).r(), 0, "a dark texel only darkens");
}

#[test]
fn legends_keep_their_contrast_on_every_panel_texel() {
    let rect = Rect::from_min_size(Pos2::new(8.0, 8.0), Vec2::new(360.0, 240.0));
    let image = render([376, 256], ROOM, |painter| {
        panel::panel(painter, rect, PANEL_RADIUS)
    });
    let mut checked = 0;
    for (index, fill) in image.pixels.iter().enumerate() {
        // Print keeps 2 points from the edge, inside the lit rim.
        if rounded_box(at(&image, index), rect, PANEL_RADIUS) > -2.0 {
            continue;
        }
        checked += 1;
        let (legend, dim) = (
            contrast(HARDWARE_LEGEND, *fill),
            contrast(HARDWARE_LEGEND_DIM, *fill),
        );
        assert!(legend >= 4.5, "legend on {fill:?}: {legend:.2}:1");
        assert!(dim >= 3.0, "dim legend on {fill:?}: {dim:.2}:1");
    }
    assert!(checked > 70_000, "only {checked} texels inside");

    // The lamp lights the upper left: the body and its pool.
    let corner = |point: Pos2| body_color(rect, point).r() as f32 + pool(rect, point);
    assert!(corner(rect.left_top()) > corner(rect.right_bottom()) + 20.0);
    assert!(pool(rect, rect.left_top()) > 6.0 * pool(rect, rect.right_bottom()));
}

#[test]
fn disabled_print_is_readable_on_a_lit_panel() {
    let panel_color = Color32::from_rgb(68, 71, 76);
    let image = render_ui([180, 90], panel_color, |ui| {
        let bay = Rect::from_min_size(Pos2::ZERO, Vec2::new(180.0, 90.0));
        panel::bay_title(ui.painter(), bay, "Modulation", false);
        panel::print_legend(ui.painter(), Pos2::new(50.0, 50.0), "Rate", false);
    });
    for (name, rows) in [("bay title", 0..30), ("knob legend", 30..90)] {
        let brightest = image.pixels[rows.start * image.width()..rows.end * image.width()]
            .iter()
            .map(|&pixel| contrast(pixel, panel_color))
            .fold(0.0_f32, f32::max);
        assert!(brightest >= 3.0, "{name}: {brightest:.2}:1");
    }
}

#[test]
fn a_hardware_bay_has_no_box() {
    let rect = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(200.0, 120.0));
    let draw = |hardware: bool| {
        render_ui([220, 140], PANEL, |ui| {
            let bay = || controls::instrument::bay(ui, rect, "Drive", Color32::GOLD, false);
            if hardware { with_hardware(bay) } else { bay() }
        })
    };
    let title = Rect::from_min_size(rect.min, Vec2::new(120.0, 20.0));
    let outside_title = |image: &egui::ColorImage| {
        image
            .pixels
            .iter()
            .enumerate()
            .filter(|(index, _)| !title.contains(at(image, *index)))
            .map(|(_, pixel)| *pixel)
            .collect::<Vec<_>>()
    };
    let (hardware, flat) = (draw(true), draw(false));
    assert!(
        outside_title(&hardware).iter().all(|pixel| *pixel == PANEL),
        "a hardware bay paints no box, stripe, or lamp"
    );
    assert!(
        hardware.pixels.iter().any(|pixel| *pixel != PANEL),
        "its title prints"
    );
    assert!(
        outside_title(&flat).iter().any(|pixel| *pixel != PANEL),
        "a flat bay keeps its box"
    );
}

#[test]
fn rack_rail_is_lit_from_the_upper_left() {
    let rect = Rect::from_min_size(Pos2::new(10.0, 7.0), Vec2::new(100.0, 5.0));
    let image = render([120, 20], PANEL, |painter| panel::rack_rail(painter, rect));
    let luma = |x: usize, y: usize| -> u16 {
        let px = image[(x, y)];
        u16::from(px.r()) + u16::from(px.g()) + u16::from(px.b())
    };
    assert!(
        luma(60, 7) < luma(60, 11),
        "top channel wall must be darker than bottom catch-light"
    );
    assert!(
        luma(10, 9) < luma(109, 9),
        "left end-wall must be darker than right end-wall"
    );
    assert!(
        luma(60, 9) > luma(60, 8) && luma(60, 9) > luma(60, 10),
        "center machined ridge must be brighter than channel floor above and shadow below"
    );
}

#[test]
fn enamel_hardware_enclosure_casts_shadow_and_lights_upper_left() {
    let rect = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(80.0, 60.0));
    let fill = Color32::from_rgb(80, 110, 140);
    let luma = |image: &egui::ColorImage, x: usize, y: usize| -> u16 {
        let px = image[(x, y)];
        u16::from(px.r()) + u16::from(px.g()) + u16::from(px.b())
    };
    let raised = render([120, 100], PANEL, |painter| {
        panel::enamel_body(painter, rect, 5.0, fill, false);
        panel::enamel_rim(painter, rect, 5.0, false);
    });
    assert!(
        luma(&raised, 25, 25) > luma(&raised, 94, 74),
        "raised enamel face must be lighter toward the upper-left lamp"
    );
    assert!(
        luma(&raised, 103, 83) < luma(&raised, 16, 16),
        "raised enamel must cast shadow below-right while leaving above-left clear"
    );
    assert_eq!(raised[(16, 16)], PANEL);

    let recessed = render([120, 100], PANEL, |painter| {
        panel::enamel_body(painter, rect, 5.0, fill, true);
        panel::enamel_rim(painter, rect, 5.0, true);
    });
    assert!(
        luma(&recessed, 60, 21) < luma(&recessed, 60, 78),
        "recessed bay top wall must be darker than bottom catch-light"
    );
    assert_eq!(recessed[(103, 83)], PANEL);
}

/// Draws a panel with its grooves, brackets, sections, an inset, and knobs
/// into one image to look at. Run it by name; it writes `MIXJAM_PANEL_SHEET`
/// or `panel-sheet.bmp` in the temp folder.
#[test]
#[ignore = "writes an image to look at"]
fn panel_sheet() {
    let rect = Rect::from_min_size(Pos2::new(20.0, 18.0), Vec2::new(420.0, 300.0));
    let image = render_ui([460, 336], ROOM, |ui| {
        with_hardware(|| {
            let painter = ui.painter();
            controls::panel(ui, rect);
            panel::groove_h(painter, rect.left() + 8.0..=rect.right() - 8.0, 62.0);
            // Knobs 58 points apart, as in the mock, centered under their bracket.
            let (low, step) = (Rangef::new(44.0, 296.0), 58.0);
            panel::bracket(painter, low, 82.0, "Low");
            panel::bracket(painter, (316.0..=420.0).into(), 82.0, "Mid");
            panel::groove_v(painter, 230.0, 180.0..=310.0);
            controls::section(
                ui,
                Rect::from_min_size(Pos2::new(40.0, 150.0), Vec2::new(170.0, 20.0)),
                "Voice",
            );
            controls::inset(
                ui,
                Rect::from_min_size(Pos2::new(250.0, 190.0), Vec2::new(170.0, 100.0)),
            );
            for (column, diameter) in [28.0, 30.0, 44.0, 30.0].into_iter().enumerate() {
                let face = DialFace {
                    center: Pos2::new(low.center() + (column as f32 - 1.5) * step, 118.0),
                    radius: diameter / 2.0,
                    fraction: 0.3 + 0.15 * column as f32,
                    accent: Color32::WHITE,
                    on_light: false,
                    enabled: true,
                    id: egui::Id::new(("sheet", column)),
                };
                theme::dial(painter, &face);
            }
        });
    });
    let path = std::env::var_os("MIXJAM_PANEL_SHEET")
        .map_or_else(|| std::env::temp_dir().join("panel-sheet.bmp"), Into::into);
    super::super::write_bmp(&path, &image).expect("the sheet is written");
    eprintln!("panel sheet: {}", path.display());
}
