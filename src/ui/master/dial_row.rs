//! Dial rows with one shared readout strip in the Studio hardware scope,
//! keeping separate value wells outside it and separate editable controls per
//! dial in every theme.
use super::super::hardware;
use super::dials::{Dial, dial_hint, dial_label_color, dial_rotary, value_window};
use super::*;

/// One dial column inside a `DialRow`.
pub(crate) struct DialCell<'a> {
    pub x: f32,
    pub cell_width: f32,
    pub value: &'a mut f64,
    pub spec: Dial<'a>,
    pub enabled: bool,
}

/// Row geometry shared by all dials in `dial_row`.
pub(crate) struct DialRow {
    pub knob_y: f32,
    pub label_y: f32,
    pub strip: Rect,
    pub label_size: f32,
}

/// Paints a row of dials with labels and a shared hardware readout strip.
/// Outside the hardware scope each cell keeps its own well; every cell remains
/// an independent editable control with its own accessible name.
pub(crate) fn dial_row(ui: &mut egui::Ui, row: &DialRow, cells: &mut [DialCell<'_>]) -> bool {
    let is_hw = theme::hardware();
    if is_hw {
        hardware::display::recess(ui.painter(), row.strip, hardware::display::WELL_RADIUS);
    }
    let mut changed = false;
    for cell in cells {
        paint_cell_label(
            ui,
            cell.x,
            row.label_y,
            &cell.spec,
            row.label_size,
            cell.enabled,
        );
        let width = (cell.cell_width - 2.0).max(20.0);
        let item_well = Rect::from_center_size(
            Pos2::new(cell.x, row.strip.center().y),
            Vec2::new(width, row.strip.height()),
        );
        if !is_hw {
            controls::well(ui, item_well);
        }
        changed |= dial_cell_controls(ui, Pos2::new(cell.x, row.knob_y), item_well, cell);
    }
    if is_hw {
        hardware::display::glass(ui, row.strip, hardware::display::WELL_RADIUS);
    }
    changed
}

fn paint_cell_label(
    ui: &egui::Ui,
    x: f32,
    y: f32,
    spec: &Dial<'_>,
    label_size: f32,
    enabled: bool,
) {
    let at = Pos2::new(x, y);
    if theme::hardware() {
        let color = if enabled {
            theme::HARDWARE_LEGEND
        } else {
            theme::HARDWARE_LEGEND_DIM.gamma_multiply(0.6)
        };
        hardware::panel::print(ui.painter(), at, Align2::CENTER_CENTER, spec.label, color);
        return;
    }
    ui.painter().text(
        at,
        Align2::CENTER_CENTER,
        spec.label,
        FontId::proportional(label_size),
        dial_label_color(ui, enabled),
    );
}

fn dial_cell_controls(
    ui: &mut egui::Ui,
    center: Pos2,
    item_well: Rect,
    cell: &mut DialCell<'_>,
) -> bool {
    let before = *cell.value;
    let hint = dial_hint(&cell.spec);
    ui.add_enabled_ui(cell.enabled, |ui| {
        dial_rotary(ui, center, cell.value, &cell.spec, &hint);
        ui.scope(|ui| value_window(ui, item_well, cell.value, &cell.spec, &hint));
    });
    before != *cell.value
}

/// Paints a labeled bracket spanning `x` above a grouped set of dials.
pub(crate) fn dial_group(ui: &egui::Ui, x: impl Into<egui::Rangef>, y: f32, label: &str) {
    let x = x.into();
    if theme::hardware() {
        hardware::panel::bracket(ui.painter(), x, y, label);
        return;
    }
    let color = dial_label_color(ui, true).gamma_multiply(0.78);
    let galley = ui
        .painter()
        .layout_no_wrap(label.into(), FontId::proportional(10.0), color);
    let label_rect = Align2::CENTER_CENTER.anchor_size(Pos2::new(x.center(), y), galley.size());
    ui.painter().galley(label_rect.min, galley, color);
    let stroke = Stroke::new(1.0_f32, roles().bay_edge.gamma_multiply(0.7));
    if x.min < label_rect.left() - 6.0 {
        ui.painter()
            .hline(x.min..=label_rect.left() - 6.0, y, stroke);
    }
    if label_rect.right() + 6.0 < x.max {
        ui.painter()
            .hline(label_rect.right() + 6.0..=x.max, y, stroke);
    }
    for end in [x.min, x.max] {
        ui.painter().vline(end, y..=y + 5.0, stroke);
    }
}

/// Whether a dial's short printed `label` repeats any word from its `group` heading.
#[cfg(test)]
pub(crate) fn label_repeats_group(label: &str, group: &str) -> bool {
    let group_words = split_words(group);
    let label_words = split_words(label);
    let trimmed_group = group.trim().to_ascii_lowercase();
    let trimmed_label = label.trim().to_ascii_lowercase();
    if !trimmed_group.is_empty() && trimmed_label.starts_with(&trimmed_group) {
        return true;
    }
    group_words
        .iter()
        .filter(|word| word.len() >= 2)
        .any(|word| label_words.contains(word))
}

#[cfg(test)]
fn split_words(text: &str) -> Vec<String> {
    text.split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::super::hardware::raster::render_ui;
    use super::*;
    use eframe::egui::accesskit::{Action, ActionRequest};

    fn test_range(low: f32, high: f32, default: f32, step: f32) -> KnobRange {
        KnobRange {
            low,
            high,
            default,
            step,
            logarithmic: false,
        }
    }

    fn mid_specs<'a>() -> [(&'a str, &'a str, KnobRange, Format); 3] {
        [
            (
                "Track 1 EQ mid frequency",
                "Hz",
                test_range(100.0, 10000.0, 1000.0, 10.0),
                Format::Hertz,
            ),
            (
                "Track 1 EQ mid gain",
                "Gain",
                test_range(-18.0, 18.0, 0.0, 0.5),
                Format::db(true),
            ),
            (
                "Track 1 EQ mid Q",
                "Q",
                test_range(0.3, 12.0, 1.0, 0.1),
                Format::tenths(""),
            ),
        ]
    }

    fn paint_test_row(ui: &mut egui::Ui, values: &mut [f64; 3], with_group: bool) -> bool {
        controls::panel(ui, Rect::from_min_size(Pos2::ZERO, Vec2::new(240.0, 124.0)));
        if with_group {
            dial_group(ui, 16.0..=224.0, 14.0, "Mid");
        }
        let specs = mid_specs();
        let [v0, v1, v2] = values;
        let mut cells = [
            DialCell {
                x: 42.0,
                cell_width: 64.0,
                value: v0,
                spec: Dial {
                    name: specs[0].0,
                    label: specs[0].1,
                    hint: "",
                    range: specs[0].2,
                    format: specs[0].3,
                    choices: &[],
                    size: controls::DialSize::Medium(28.0),
                },
                enabled: true,
            },
            DialCell {
                x: 120.0,
                cell_width: 64.0,
                value: v1,
                spec: Dial {
                    name: specs[1].0,
                    label: specs[1].1,
                    hint: "",
                    range: specs[1].2,
                    format: specs[1].3,
                    choices: &[],
                    size: controls::DialSize::Large(40.0),
                },
                enabled: true,
            },
            DialCell {
                x: 198.0,
                cell_width: 64.0,
                value: v2,
                spec: Dial {
                    name: specs[2].0,
                    label: specs[2].1,
                    hint: "",
                    range: specs[2].2,
                    format: specs[2].3,
                    choices: &[],
                    size: controls::DialSize::Medium(28.0),
                },
                enabled: true,
            },
        ];
        let row = DialRow {
            knob_y: 44.0,
            label_y: 78.0,
            strip: Rect::from_min_size(Pos2::new(14.0, 90.0), Vec2::new(212.0, 18.0)),
            label_size: 10.5,
        };
        dial_row(ui, &row, &mut cells)
    }

    fn run_row_frame(
        ctx: &egui::Context,
        hardware: bool,
        values: &mut [f64; 3],
        with_group: bool,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(240.0, 124.0))),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    if hardware {
                        theme::with_hardware(|| paint_test_row(ui, values, with_group));
                    } else {
                        paint_test_row(ui, values, with_group);
                    }
                });
            },
        )
    }

    fn luma(color: Color32) -> f32 {
        let [r, g, b, _] = color.to_array().map(f32::from);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    fn pixel_at(image: &egui::ColorImage, x: usize, y: usize) -> Color32 {
        image.pixels[y * image.width() + x]
    }

    fn accesskit_node(output: &egui::FullOutput, label: &str) -> (egui::accesskit::NodeId, Rect) {
        let update = output
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("accesskit");
        update
            .nodes
            .iter()
            .find_map(|(id, node)| {
                if node.label() != Some(label) {
                    return None;
                }
                let b = node.bounds()?;
                Some((
                    *id,
                    Rect::from_min_max(
                        Pos2::new(b.x0 as f32, b.y0 as f32),
                        Pos2::new(b.x1 as f32, b.y1 as f32),
                    ),
                ))
            })
            .unwrap_or_else(|| panic!("missing accesskit node `{label}`"))
    }

    #[test]
    fn a_row_of_dials_shares_one_readout_strip() {
        let draw_pixels = |hardware: bool| {
            render_ui([240, 124], Color32::from_rgb(18, 20, 23), |ui| {
                let mut values = [1000.0, 0.0, 1.0];
                if hardware {
                    theme::with_hardware(|| paint_test_row(ui, &mut values, false));
                } else {
                    paint_test_row(ui, &mut values, false);
                }
            })
        };
        let hw_img = draw_pixels(true);
        let flat_img = draw_pixels(false);
        // Midpoint x=81 between dial 0 (x=42) and dial 1 (x=120) on strip y=94.
        let hw_gap = luma(pixel_at(&hw_img, 81, 94));
        assert!(
            hw_gap < 22.0,
            "hardware strip gap is black display face: {hw_gap}"
        );
        let flat_gap = luma(pixel_at(&flat_img, 81, 94));
        let flat_well_bg = luma(pixel_at(&flat_img, 42, 92));
        assert!(
            flat_gap > flat_well_bg + 8.0,
            "outside scope keeps separate wells: gap {flat_gap:.1} vs well {flat_well_bg:.1}"
        );

        let ctx = egui::Context::default();
        theme::adopt(&ctx, theme::Theme::Studio);
        let mut values = [1000.0, 0.0, 1.0];
        let hw_out = run_row_frame(&ctx, true, &mut values, false, vec![]);
        let is_display = |shape: &egui::Shape| matches!(shape, egui::Shape::Rect(rect) if rect.fill == theme::HARDWARE_DISPLAY);
        let display_rects = hw_out
            .shapes
            .iter()
            .filter(|clipped| is_display(&clipped.shape))
            .count();
        assert_eq!(display_rects, 1, "one shared recess display per row");
    }

    #[test]
    fn row_values_stay_separate_controls() {
        let key = |key, modifiers| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        for hardware in [false, true] {
            let ctx = egui::Context::default();
            theme::adopt(&ctx, theme::Theme::Studio);
            ctx.enable_accesskit();
            let mut values = [1000.0, 0.0, 1.0];
            let _ = run_row_frame(&ctx, hardware, &mut values, false, vec![]);
            let out = run_row_frame(&ctx, hardware, &mut values, false, vec![]);
            let mut value_rects = Vec::new();
            for (knob, val) in [
                ("Track 1 EQ mid frequency", "Track 1 EQ mid frequency value"),
                ("Track 1 EQ mid gain", "Track 1 EQ mid gain value"),
                ("Track 1 EQ mid Q", "Track 1 EQ mid Q value"),
            ] {
                let _ = accesskit_node(&out, knob);
                let (_, vrect) = accesskit_node(&out, val);
                value_rects.push(vrect);
            }
            for (i, a) in value_rects.iter().enumerate() {
                for b in &value_rects[i + 1..] {
                    assert!(
                        !a.intersects(*b),
                        "hw={hardware}: value rects overlap {a:?} vs {b:?}"
                    );
                }
            }
            if hardware {
                let (target, _) = accesskit_node(&out, "Track 1 EQ mid gain value");
                let _ = run_row_frame(
                    &ctx,
                    true,
                    &mut values,
                    false,
                    vec![egui::Event::AccessKitActionRequest(ActionRequest {
                        action: Action::Focus,
                        target,
                        data: None,
                    })],
                );
                let _ = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(240.0, 124.0))),
                        events: vec![
                            key(egui::Key::A, egui::Modifiers::COMMAND),
                            egui::Event::Text("-4.5".into()),
                        ],
                        modifiers: egui::Modifiers::COMMAND,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            theme::with_hardware(|| paint_test_row(ui, &mut values, false));
                        });
                    },
                );
                let _ = run_row_frame(
                    &ctx,
                    true,
                    &mut values,
                    false,
                    vec![key(egui::Key::Enter, egui::Modifiers::NONE)],
                );
                assert_eq!(values[0], 1000.0);
                assert_eq!(values[1], -4.5);
                assert_eq!(values[2], 1.0);
            }
        }
    }

    #[test]
    fn labels_do_not_repeat_their_group() {
        assert!(!label_repeats_group("Hz", "Mid"));
        assert!(!label_repeats_group("Gain", "Mid"));
        assert!(!label_repeats_group("Q", "Mid"));
        assert!(label_repeats_group("Mid Hz", "Mid"));
        assert!(label_repeats_group("Mid Q", "Mid"));
        assert!(label_repeats_group("Mid", "Mid"));
        for (name, short, _, _) in mid_specs() {
            assert!(!label_repeats_group(short, "Mid"), "{short}");
            assert!(name.to_ascii_lowercase().contains("mid"), "{name}");
        }
        for (hardware, expected_group) in [(true, "MID"), (false, "Mid")] {
            let ctx = egui::Context::default();
            theme::adopt(&ctx, theme::Theme::Studio);
            let mut values = [1000.0, 0.0, 1.0];
            let out = run_row_frame(&ctx, hardware, &mut values, true, vec![]);
            let texts: Vec<_> = out
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) => Some(t.galley.job.text.as_str()),
                    _ => None,
                })
                .collect();
            assert!(
                texts.contains(&expected_group),
                "hw={hardware}: missing `{expected_group}` in {texts:?}"
            );
        }
    }
}
