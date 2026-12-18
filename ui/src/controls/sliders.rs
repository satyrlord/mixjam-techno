//! Horizontal sliders: the continuous slider and the stepped slider over
//! fixed choices.
use super::super::hardware;
use super::*;

fn configure_slider_visuals(ui: &mut egui::Ui) {
    if theme::hardware() {
        hardware::fader::hide_slider_visuals(ui);
        return;
    }
    // egui uses inactive.bg_fill for both the rail and idle handle. Keep
    // its native rail and interaction, then paint the shared silver cap.
    let widgets = &mut ui.visuals_mut().widgets;
    widgets.inactive.bg_fill = roles().ink;
    for visual in [
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
    ] {
        visual.bg_stroke = Stroke::new(1.0_f32, roles().ink);
        visual.fg_stroke = Stroke::new(1.0_f32, roles().ink);
    }
    widgets.hovered.bg_fill = roles().cap;
    widgets.active.bg_fill = roles().cap;
}

/// Distance between an egui horizontal slider's edge and its endpoint.
pub(in super::super) fn horizontal_slider_inset(ui: &egui::Ui, height: f32) -> f32 {
    let aspect = match ui.visuals().handle_shape {
        egui::style::HandleShape::Circle => 1.0,
        egui::style::HandleShape::Rect { aspect_ratio } => aspect_ratio,
    };
    height / 2.5 * aspect
}

fn paint_slider_visual(ui: &egui::Ui, response: &Response, value: f64, low: f64, high: f64) {
    let radius = response.rect.height() / 2.5;
    let inset = horizontal_slider_inset(ui, response.rect.height());
    let fraction = ((value - low) / (high - low)).clamp(0.0, 1.0) as f32;
    let left = response.rect.left() + inset;
    let right = response.rect.right() - inset;
    let center = Pos2::new(egui::lerp(left..=right, fraction), response.rect.center().y);
    if theme::hardware() {
        hardware::fader::horizontal_slot(ui.painter(), left, right, center.y, 1.0);
        hardware::fader::paint_slider_cap(ui.painter(), center, 1.0, response.enabled());
        hardware::fader::paint_slider_focus(
            ui.painter(),
            center,
            1.0,
            response.enabled() && response.has_focus(),
            response.enabled() && response.hovered(),
        );
        return;
    }
    ui.painter().circle_filled(center, radius, roles().cap);
    ui.painter()
        .circle_stroke(center, radius, Stroke::new(1.5_f32, roles().ink));
    if response.has_focus() {
        ui.painter()
            .circle_stroke(center, radius + 2.0, Stroke::new(2.0_f32, focus_color(ui)));
    }
}

pub(crate) fn slider(
    ui: &mut egui::Ui,
    value: &mut f64,
    range: RangeInclusive<f64>,
    name: &str,
) -> Response {
    slider_step(ui, value, range, 0.1, name)
}

pub(crate) fn slider_step(
    ui: &mut egui::Ui,
    value: &mut f64,
    range: RangeInclusive<f64>,
    step: f64,
    name: &str,
) -> Response {
    ui.scope(|ui| {
        let (low, high) = (*range.start(), *range.end());
        configure_slider_visuals(ui);
        let id_slot = ui.id().with(("slider_step_id", name));
        if let Some(prev_id) = ui.ctx().data(|data| data.get_temp::<egui::Id>(id_slot)) {
            drop_non_finite_set_value(ui, prev_id);
        }
        let response = ui.add(
            egui::Slider::new(value, range)
                .show_value(false)
                .step_by(step)
                .clamping(egui::SliderClamping::Edits),
        );
        ui.ctx()
            .data_mut(|data| data.insert_temp(id_slot, response.id));
        paint_slider_visual(ui, &response, *value, low, high);
        response.widget_info(|| egui::WidgetInfo::slider(response.enabled(), *value, name));
        response
    })
    .inner
}

/// Drop non-finite AccessKit `SetValue` requests before `egui::Slider` clamps them via
/// `total_cmp` (which turns `+NaN` into max and `-NaN` into min), matching `stepped_slider`.
fn drop_non_finite_set_value(ui: &egui::Ui, id: egui::Id) {
    let target = egui::accesskit::NodeId(id.value());
    ui.input_mut(|input| {
        input.events.retain(|event| {
            !matches!(
                event,
                egui::Event::AccessKitActionRequest(request)
                    if request.target == target
                        && request.action == egui::accesskit::Action::SetValue
                        && matches!(
                            request.data,
                            Some(egui::accesskit::ActionData::NumericValue(v)) if !v.is_finite()
                        )
            )
        });
    });
}

fn nearest_choice(choices: &[f64], target: f64) -> usize {
    (0..choices.len())
        .min_by(|a, b| {
            (choices[*a] - target)
                .abs()
                .total_cmp(&(choices[*b] - target).abs())
        })
        .unwrap_or(0)
}

fn stepped_pointer(
    ui: &egui::Ui,
    response: &Response,
    left: f32,
    right: f32,
    last: usize,
    index: &mut usize,
) {
    let held = primary_down_on(ui, response);
    if !(held || super::primary_clicked(ui, response)) {
        return;
    }
    response.request_focus();
    let pointer = if held {
        super::drag_position(ui, response)
    } else {
        response.interact_pointer_pos()
    };
    if let Some(pointer) = pointer {
        let fraction = ((pointer.x - left) / (right - left).max(1.0)).clamp(0.0, 1.0);
        *index = (fraction * last as f32).round() as usize;
    }
}

fn stepped_keys(ui: &egui::Ui, last: usize, direction: &mut i32, index: &mut usize) {
    ui.input_mut(|input| {
        let modifiers = input.modifiers;
        let inc = input.consume_key(modifiers, egui::Key::ArrowUp)
            || input.consume_key(modifiers, egui::Key::ArrowRight);
        let dec = input.consume_key(modifiers, egui::Key::ArrowDown)
            || input.consume_key(modifiers, egui::Key::ArrowLeft);
        *direction += i32::from(inc) - i32::from(dec);
        if input.consume_key(modifiers, egui::Key::Home) {
            *index = 0;
        }
        if input.consume_key(modifiers, egui::Key::End) {
            *index = last;
        }
    });
}

fn stepped_accesskit(
    ui: &egui::Ui,
    id: egui::Id,
    choices: &[f64],
    index: &mut usize,
    direction: &mut i32,
) {
    let (target, turns) = ui.input(|input| {
        use egui::accesskit::{Action, ActionData};
        let target = input
            .accesskit_action_requests(id, Action::SetValue)
            .filter_map(|req| match req.data {
                Some(ActionData::NumericValue(v)) if v.is_finite() => {
                    Some(nearest_choice(choices, v))
                }
                _ => None,
            })
            .last();
        let turns = input.num_accesskit_action_requests(id, Action::Increment) as i32
            - input.num_accesskit_action_requests(id, Action::Decrement) as i32;
        (target, turns)
    });
    if let Some(next_index) = target {
        *index = next_index;
    }
    *direction += turns;
}

fn stepped_interact(
    ui: &egui::Ui,
    response: &Response,
    value: &mut f64,
    choices: &[f64],
    left: f32,
    right: f32,
    reset: Option<f64>,
) {
    let last = choices.len().saturating_sub(1);
    let before = *value;
    let mut index = nearest_choice(choices, before);
    if response.has_focus() {
        super::lock_arrows(ui, response.id);
    }
    stepped_pointer(ui, response, left, right, last, &mut index);
    let mut direction = wheel(ui, response) as i32;
    if response.has_focus() {
        stepped_keys(ui, last, &mut direction, &mut index);
    }
    stepped_accesskit(ui, response.id, choices, &mut index, &mut direction);
    if direction != 0 && response.has_focus() {
        // Arrow keys step the slider; they must not also move focus.
        ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
    }
    index = (index as i32 + direction).clamp(0, last as i32) as usize;
    if index != nearest_choice(choices, before) {
        *value = choices[index];
    }
    if let Some(reset) = reset
        && response.double_clicked()
    {
        *value = choices[nearest_choice(choices, reset)];
    }
}

struct SteppedGeom {
    left: f32,
    right: f32,
    rail_y: f32,
    radius: f32,
    labels: bool,
}

fn paint_stepped_ticks(
    painter: &egui::Painter,
    choices: &[f64],
    current: usize,
    geom: &SteppedGeom,
    mark: Color32,
) {
    let last = choices.len().saturating_sub(1).max(1) as f32;
    let tick_stroke = Stroke::new(
        1.0_f32,
        mark.gamma_multiply(if theme::hardware() { 0.60 } else { 0.7 }),
    );
    let label_family = theme::print_family();
    for (index, choice) in choices.iter().enumerate() {
        let x = egui::lerp(geom.left..=geom.right, index as f32 / last);
        painter.line_segment(
            [
                Pos2::new(x, geom.rail_y - 6.0),
                Pos2::new(x, geom.rail_y + 6.0),
            ],
            tick_stroke,
        );
        if geom.labels {
            let tint = if index == current {
                mark
            } else {
                mark.gamma_multiply(0.6)
            };
            painter.text(
                Pos2::new(x, geom.rail_y + geom.radius + 4.0),
                egui::Align2::CENTER_TOP,
                format!("{choice:.0}"),
                FontId::new(11.0, label_family.clone()),
                tint,
            );
        }
    }
}

fn paint_stepped_ring(
    ui: &egui::Ui,
    response: &Response,
    rect: Rect,
    cap: Pos2,
    radius: f32,
    mark: Color32,
) {
    let painter = ui.painter();
    if theme::hardware() {
        if response.enabled() {
            hardware::fader::paint_slider_focus(
                painter,
                cap,
                1.0,
                response.has_focus(),
                response.hovered(),
            );
        }
        return;
    }
    if !response.enabled() {
        painter.rect_filled(rect, 2.0, Color32::from_black_alpha(100));
    } else if response.has_focus() {
        painter.circle_stroke(cap, radius + 2.0, Stroke::new(2.0_f32, focus_color(ui)));
    } else if response.hovered() {
        painter.circle_stroke(cap, radius + 1.0, Stroke::new(1.0_f32, mark));
    }
}

fn stepped_accesskit_node(
    ui: &egui::Ui,
    response: &Response,
    choices: &[f64],
    current: usize,
    last: usize,
) {
    ui.ctx().accesskit_node_builder(response.id, |builder| {
        use egui::accesskit::Action;
        if let (Some(low), Some(high)) = (choices.first(), choices.last()) {
            builder.set_min_numeric_value(*low);
            builder.set_max_numeric_value(*high);
        }
        if response.enabled() {
            builder.add_action(Action::SetValue);
            if current < last {
                builder.add_action(Action::Increment);
            }
            if current > 0 {
                builder.add_action(Action::Decrement);
            }
        }
    });
}

fn stepped_mark(ui: &egui::Ui) -> Color32 {
    if theme::hardware() {
        theme::HARDWARE_LEGEND
    } else if ui.visuals().dark_mode {
        roles().legend
    } else {
        roles().ink
    }
}

fn paint_stepped_rail(painter: &egui::Painter, geom: &SteppedGeom) {
    if theme::hardware() {
        hardware::fader::horizontal_slot(painter, geom.left, geom.right, geom.rail_y, 1.0);
    } else {
        painter.rect(
            Rect::from_min_max(
                Pos2::new(geom.left - 3.0, geom.rail_y - 2.5),
                Pos2::new(geom.right + 3.0, geom.rail_y + 2.5),
            ),
            2.5,
            roles().ink,
            Stroke::new(1.0_f32, roles().well_edge),
            egui::StrokeKind::Outside,
        );
    }
}

fn paint_stepped_body(
    ui: &egui::Ui,
    response: &Response,
    rect: Rect,
    value: f64,
    choices: &[f64],
    geom: &SteppedGeom,
) -> (usize, usize) {
    // Sliders sit on dark panels; a caller marks a light surface by turning
    // `dark_mode` off, and the scale then uses ink, as dials do.
    let mark = stepped_mark(ui);
    let last = choices.len().saturating_sub(1);
    let current = nearest_choice(choices, value);
    let painter = ui.painter();
    paint_stepped_rail(painter, geom);
    paint_stepped_ticks(painter, choices, current, geom, mark);
    if !geom.labels {
        let (family, color) = if theme::hardware() {
            (theme::value_family(), theme::HARDWARE_VALUE)
        } else {
            (egui::FontFamily::Proportional, mark)
        };
        painter.text(
            Pos2::new(rect.right(), rect.center().y),
            egui::Align2::RIGHT_CENTER,
            format!("{value:.0}"),
            FontId::new(13.0, family),
            color,
        );
    }
    let cap_x = egui::lerp(geom.left..=geom.right, current as f32 / last.max(1) as f32);
    let cap = Pos2::new(cap_x, geom.rail_y);
    paint_stepped_cap(painter, cap, geom.radius, response.enabled());
    paint_stepped_ring(ui, response, rect, cap, geom.radius, mark);
    (current, last)
}

fn stepped_hint(name: &str, choices: &[f64], reset: Option<f64>) -> String {
    let joined = choices
        .iter()
        .map(|choice| format!("{choice:.0}"))
        .collect::<Vec<_>>()
        .join(", ");
    match reset {
        Some(reset) => format!(
            "{name}: {joined}. Drag, click a notch, or use the arrow keys. Double-click to reset \
             to {reset:.0}."
        ),
        None => format!("{name}: {joined}. Drag, click a notch, or use the arrow keys."),
    }
}

/// A stepped slider over fixed choices, after the original products' speed
/// slider. Notches sit at even spacing whatever their values. With `labels`, each notch is
/// named below the rail; otherwise the value reads at the right end.
pub(crate) fn stepped_slider(
    ui: &mut egui::Ui,
    rect: Rect,
    value: &mut f64,
    choices: &[f64],
    name: &str,
    labels: bool,
    reset: Option<f64>,
) -> Response {
    let mut response = ui.interact(
        rect,
        ui.id().with(("stepped_slider", name)),
        Sense::click_and_drag(),
    );
    let before = *value;
    let radius = 7.0;
    let readout = if labels { 0.0 } else { 24.0 };
    let geom = SteppedGeom {
        left: rect.left() + radius + 1.0,
        right: rect.right() - readout - radius - 1.0,
        rail_y: if labels {
            rect.top() + radius + 3.0
        } else {
            rect.center().y
        },
        radius,
        labels,
    };
    if response.enabled() && !choices.is_empty() {
        stepped_interact(ui, &response, value, choices, geom.left, geom.right, reset);
    }
    if before != *value {
        response.mark_changed();
    }
    let (current, last) = paint_stepped_body(ui, &response, rect, *value, choices, &geom);
    response.widget_info(|| egui::WidgetInfo::slider(response.enabled(), *value, name));
    stepped_accesskit_node(ui, &response, choices, current, last);
    response.hover_hint(stepped_hint(name, choices, reset))
}

fn paint_stepped_cap(painter: &egui::Painter, cap: Pos2, radius: f32, enabled: bool) {
    if theme::hardware() {
        hardware::fader::paint_slider_cap(painter, cap, 1.0, enabled);
        return;
    }
    if roles().material == Material::Metal {
        let block = Rect::from_center_size(cap, Vec2::new(11.0, radius * 2.0 + 1.0));
        painter.rect_filled(block, 2.0, roles().ink);
        theme::gradient(
            painter,
            block.shrink(1.5),
            1.0,
            Color32::from_rgb(230, 234, 228),
            Color32::from_rgb(152, 160, 154),
        );
        painter.line_segment(
            [
                Pos2::new(block.center().x, block.top() + 2.0),
                Pos2::new(block.center().x, block.bottom() - 2.0),
            ],
            Stroke::new(2.0_f32, roles().ink),
        );
    } else {
        painter.circle_filled(cap, radius, roles().cap);
        painter.circle_stroke(cap, radius, Stroke::new(1.5_f32, roles().ink));
    }
}
