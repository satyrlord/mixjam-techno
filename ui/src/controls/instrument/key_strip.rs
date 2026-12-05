use super::super::*;
use super::*;

/// Where a strip of keys sits and what it is called.
pub(crate) struct KeyStrip<'a> {
    pub rect: Rect,
    /// A column of keys, not a row.
    pub vertical: bool,
    /// Each key is named "{name} {label}".
    pub name: &'a str,
    /// The chosen key's light.
    pub accent: Color32,
}

pub(crate) fn strip_arrow_delta(response: &egui::Response, vertical: bool) -> isize {
    if !response.has_focus() {
        return 0;
    }
    let (prev, next) = if vertical {
        (egui::Key::ArrowUp, egui::Key::ArrowDown)
    } else {
        (egui::Key::ArrowLeft, egui::Key::ArrowRight)
    };
    response.ctx.input_mut(|input| {
        if input.consume_key(egui::Modifiers::NONE, prev) {
            -1
        } else if input.consume_key(egui::Modifiers::NONE, next) {
            1
        } else {
            0
        }
    })
}

pub(crate) const HARDWARE_STRIP_SHRINK_H: Vec2 = Vec2::new(1.5, 1.5);
pub(crate) const HARDWARE_STRIP_SHRINK_V: Vec2 = Vec2::new(1.5, 2.0);
pub(crate) const HARDWARE_STRIP_OVERHEAD_X: f32 = 2.0 * HARDWARE_STRIP_SHRINK_H.x + 6.0;

pub(crate) struct StripKeyDraw {
    key: Rect,
    well_bg: Color32,
    radius: f32,
    index: usize,
    prev_selected: bool,
    font_size: f32,
}

pub(crate) fn paint_hardware_strip_key(
    ui: &egui::Ui,
    painter: &egui::Painter,
    response: &egui::Response,
    draw: &StripKeyDraw,
    vertical: bool,
    selected: bool,
    label: &str,
) {
    let shrink = if vertical {
        HARDWARE_STRIP_SHRINK_V
    } else {
        HARDWARE_STRIP_SHRINK_H
    };
    let rect = Rect::from_min_max(draw.key.min + shrink, draw.key.max - shrink);
    let painted = crate::hardware::key::paint_control(
        painter,
        rect,
        response,
        selected.then_some(crate::hardware::key::Lit::Lime),
    );
    crate::hardware::key::label(ui, painted.face, label, draw.font_size, painted.ink);
}

pub(crate) fn paint_strip_key_visual(
    ui: &egui::Ui,
    response: &egui::Response,
    draw: &StripKeyDraw,
    strip: &KeyStrip<'_>,
    label: &str,
    selected: bool,
) {
    let painter = ui.painter();
    let enabled = response.enabled();
    let face = KeyFace {
        rect: draw.key.shrink(1.5),
        radius: draw.radius - 1.0,
        well: draw.well_bg,
        accent: strip.accent,
    };
    let ink = paint_key_face(
        painter,
        face,
        selected,
        enabled && response.hovered(),
        enabled,
    );
    if draw.index > 0 && !selected && !draw.prev_selected {
        paint_key_seam(painter, draw.key, strip.vertical, roles().well_edge);
    }
    painter.text(
        draw.key.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.0),
        ink,
    );
    paint_key_focus(ui, painter, response, draw.key, draw.radius);
}

pub(crate) fn draw_strip_key<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    strip: &KeyStrip<'_>,
    draw: StripKeyDraw,
    item: &(T, &str, &str),
    value: &mut T,
) -> (egui::Response, isize) {
    let enabled = ui.is_enabled();
    let (option, label, hint) = *item;
    let selected = *value == option;
    let response = ui.interact(
        draw.key,
        strip_key_id(ui, strip.name, draw.index),
        egui::Sense::click(),
    );
    crate::controls::reveal_focus(ui, &response);
    name_key(
        &response,
        &format!("{} {label}", strip.name),
        label,
        (enabled, selected),
    );
    if theme::hardware() {
        paint_hardware_strip_key(
            ui,
            painter,
            &response,
            &draw,
            strip.vertical,
            selected,
            label,
        );
    } else {
        paint_strip_key_visual(ui, &response, &draw, strip, label, selected);
    }
    let step = if enabled {
        strip_arrow_delta(&response, strip.vertical)
    } else {
        0
    };
    let response = response.hover_hint(hint).disabled_hint(hint);
    (response, step)
}

pub(crate) fn apply_strip_arrow<T: Copy + PartialEq>(
    ui: &egui::Ui,
    strip_name: &str,
    arrow_target: Option<usize>,
    value: &mut T,
    options: &[(T, &str, &str)],
) -> bool {
    let Some(target) = arrow_target else {
        return false;
    };
    let changed = *value != options[target].0;
    if changed {
        *value = options[target].0;
    }
    let target_id = strip_key_id(ui, strip_name, target);
    // The strip took the arrow, so egui must not move focus again.
    ui.ctx().memory_mut(|m| {
        m.request_focus(target_id);
        m.move_focus(egui::FocusDirection::None);
    });
    changed
}

/// The id of a strip's key, the same for its interaction and its arrow focus.
pub(crate) fn strip_key_id(ui: &egui::Ui, strip_name: &str, index: usize) -> egui::Id {
    ui.id().with((strip_name, index))
}

/// One choice of a short list as a strip of keys, each option's
/// `(value, label, hint)`. The chosen key lights in the strip's accent; on a
/// disabled strip it keeps a dim accent face, so the choice still reads.
/// Returns whether the choice changed.
pub(crate) fn key_strip<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    strip: KeyStrip<'_>,
    value: &mut T,
    options: &[(T, &str, &str)],
) -> bool {
    let r = roles();
    let hardware = theme::hardware();
    let labels: Vec<&str> = options.iter().map(|(_, label, _)| *label).collect();
    let (keys, font_size) = layout_strip(ui, &strip, &labels, hardware);
    let (radius, well_bg) = strip_well(r.material, r.strip_slot);
    let painter = ui.painter().clone();
    if !hardware {
        painter.rect_filled(strip.rect, radius, well_bg);
    }
    let mut changed = false;
    let mut arrow_target: Option<usize> = None;
    let count = options.len();
    for (index, (item, key)) in options.iter().zip(&keys).enumerate() {
        let prev_selected = index > 0 && *value == options[index - 1].0;
        let (response, step) = draw_strip_key(
            ui,
            &painter,
            &strip,
            StripKeyDraw {
                key: *key,
                well_bg,
                radius,
                index,
                prev_selected,
                font_size,
            },
            item,
            value,
        );
        if response.clicked() && *value != item.0 {
            *value = item.0;
            changed = true;
        }
        if step != 0 {
            arrow_target = Some((index as isize + step).rem_euclid(count as isize) as usize);
        }
    }
    changed |= apply_strip_arrow(ui, strip.name, arrow_target, value, options);
    if !hardware {
        painter.rect_stroke(
            strip.rect,
            radius,
            Stroke::new(1.0_f32, r.well_edge.gamma_multiply(0.7)),
            egui::StrokeKind::Inside,
        );
    }
    changed
}

pub(crate) fn layout_strip(
    ui: &egui::Ui,
    strip: &KeyStrip<'_>,
    labels: &[&str],
    hardware: bool,
) -> (Vec<Rect>, f32) {
    let font = if hardware {
        FontId::new(11.0, theme::print_family())
    } else {
        FontId::proportional(11.0)
    };
    let keys = strip_keys(ui, strip, labels, &font, hardware);
    let font_size = if hardware {
        strip_hardware_font_size(ui, &keys, labels, strip.vertical)
    } else {
        11.0
    };
    (keys, font_size)
}

pub(crate) fn measure_strip_label(ui: &egui::Ui, label: &str, font: &FontId) -> f32 {
    ui.fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(label.to_owned(), font.clone(), Color32::WHITE)
            .size()
            .x
    })
}

pub(crate) fn horizontal_strip_widths(
    ui: &egui::Ui,
    total_w: f32,
    labels: &[&str],
    font: &FontId,
    hardware: bool,
) -> Vec<f32> {
    let raw: Vec<f32> = labels
        .iter()
        .map(|label| measure_strip_label(ui, label, font))
        .collect();
    if hardware {
        let overhead = HARDWARE_STRIP_OVERHEAD_X * labels.len() as f32;
        let text_total: f32 = raw.iter().sum();
        if total_w > overhead && text_total > 0.0 {
            let free = total_w - overhead;
            return raw
                .into_iter()
                .map(|w| HARDWARE_STRIP_OVERHEAD_X + free * (w / text_total))
                .collect();
        }
        return vec![total_w / labels.len().max(1) as f32; labels.len()];
    }
    let padded: Vec<f32> = raw.into_iter().map(|w| w + 10.0).collect();
    let total: f32 = padded.iter().sum();
    padded
        .into_iter()
        .map(|w| total_w * w / total.max(f32::EPSILON))
        .collect()
}

pub(crate) fn strip_hardware_font_size(
    ui: &egui::Ui,
    keys: &[Rect],
    labels: &[&str],
    vertical: bool,
) -> f32 {
    let shrink_x = if vertical {
        HARDWARE_STRIP_SHRINK_V.x
    } else {
        HARDWARE_STRIP_SHRINK_H.x
    };
    let margin = 2.0 * shrink_x + 6.0;
    for size in [11.0_f32, 10.5, 10.0, 9.5, 9.0, 8.5] {
        let font = FontId::new(size, theme::print_family());
        let fits = keys.iter().zip(labels).all(|(key, label)| {
            let avail = (key.width() - margin).max(0.0);
            measure_strip_label(ui, label, &font) + 0.5 <= avail
        });
        if fits {
            return size;
        }
    }
    8.5
}

/// The rectangle of each key of a strip: equal heights in a vertical strip,
/// widths in proportion to the labels in a horizontal one.
pub(crate) fn strip_keys(
    ui: &egui::Ui,
    strip: &KeyStrip<'_>,
    labels: &[&str],
    font: &FontId,
    hardware: bool,
) -> Vec<Rect> {
    let rect = strip.rect;
    if strip.vertical {
        let h = rect.height() / labels.len().max(1) as f32;
        return (0..labels.len())
            .map(|i| {
                Rect::from_min_size(
                    Pos2::new(rect.left(), rect.top() + i as f32 * h),
                    Vec2::new(rect.width(), h),
                )
            })
            .collect();
    }
    let widths = horizontal_strip_widths(ui, rect.width(), labels, font, hardware);
    let mut start = rect.left();
    widths
        .into_iter()
        .map(|w| {
            let key =
                Rect::from_min_size(Pos2::new(start, rect.top()), Vec2::new(w, rect.height()));
            start += w;
            key
        })
        .collect()
}

/// The corner radius and the well colour of a strip in `material`.
pub(crate) fn strip_well(material: Material, slot: Color32) -> (f32, Color32) {
    match material {
        Material::Flat => (3.0, slot),
        Material::Plastic => (5.0, slot),
        Material::Metal => (2.0, Color32::from_rgb(16, 20, 17)),
    }
}

/// Give a strip key its accessible name and state.
/// `state` is whether the strip is enabled and whether the key is chosen.
pub(crate) fn name_key(response: &egui::Response, full: &str, label: &str, state: (bool, bool)) {
    let (enabled, selected) = state;
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, enabled, selected, label)
    });
    response.ctx.accesskit_node_builder(response.id, |node| {
        node.set_label(full);
        node.set_selected(selected);
    });
}

/// The face of one strip key.
#[derive(Clone, Copy)]
pub(crate) struct KeyFace {
    rect: Rect,
    radius: f32,
    well: Color32,
    accent: Color32,
}

/// Light the chosen key, or the hovered one faintly. Returns the legend ink.
pub(crate) fn paint_key_face(
    painter: &egui::Painter,
    face: KeyFace,
    selected: bool,
    hovered: bool,
    enabled: bool,
) -> Color32 {
    let r = roles();
    if selected {
        let fill = if enabled {
            face.accent
        } else {
            face.well.lerp_to_gamma(face.accent, 0.42)
        };
        painter.rect_filled(face.rect, face.radius, fill);
        return if crate::controls::contrast(fill, r.ink)
            >= crate::controls::contrast(fill, r.legend)
        {
            r.ink
        } else {
            r.legend
        };
    }
    if hovered {
        painter.rect_filled(face.rect, face.radius, r.legend.gamma_multiply(0.10));
    }
    if enabled {
        r.legend.gamma_multiply(0.86)
    } else {
        r.disabled_text
    }
}

/// The focus ring of a strip key that holds the keyboard focus.
pub(crate) fn paint_key_focus(
    ui: &egui::Ui,
    painter: &egui::Painter,
    response: &egui::Response,
    key: Rect,
    radius: f32,
) {
    if response.has_focus() {
        painter.rect_stroke(
            key.expand(1.0),
            radius,
            Stroke::new(2.0_f32, crate::controls::focus_color(ui)),
            egui::StrokeKind::Outside,
        );
    }
}

/// The seam between two unlit keys.
pub(crate) fn paint_key_seam(painter: &egui::Painter, key: Rect, vertical: bool, edge: Color32) {
    let seam = if vertical {
        [
            Pos2::new(key.left() + 4.0, key.top()),
            Pos2::new(key.right() - 4.0, key.top()),
        ]
    } else {
        [
            Pos2::new(key.left(), key.top() + 4.0),
            Pos2::new(key.left(), key.bottom() - 4.0),
        ]
    };
    painter.line_segment(seam, Stroke::new(1.0_f32, edge.gamma_multiply(0.6)));
}
