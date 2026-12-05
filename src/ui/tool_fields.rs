//! The numeric field of the tool windows: a value in a well with a pair of
//! steppers at its right edge. A click on the value opens exact entry, a
//! drag changes it, and each stepper moves it one step, or one big step with
//! Shift. Time Stretcher and Sample editor use it for every number.
use super::*;

/// One field: its name, range, steps and copy.
pub(super) struct Field<'a> {
    /// The accessible name of the value. The steppers are "Increase {step_name}"
    /// and "Decrease {step_name}".
    pub name: &'a str,
    pub step_name: &'a str,
    pub range: std::ops::RangeInclusive<f64>,
    /// Value change for each point of drag.
    pub speed: f64,
    pub step: f64,
    pub big_step: f64,
    /// Decimals shown while the field does not have focus. With focus it
    /// shows the full value, so exact entry stays exact.
    pub decimals: usize,
    pub hint: &'a str,
    pub step_hint: &'a str,
}

/// Draw `field` in `rect` and return whether the user changed `value`.
pub(super) fn show(ui: &mut egui::Ui, rect: Rect, value: &mut f64, field: &Field<'_>) -> bool {
    controls::well(ui, rect);
    let before = *value;
    entry(ui, rect, value, field);
    for (up, y) in [(true, 0.0), (false, 24.0)] {
        stepper(
            ui,
            Pos2::new(rect.right() - 25.0, rect.top() + y),
            up,
            value,
            field,
        );
    }
    *value != before
}

/// The value itself, with drag and exact entry.
fn entry(ui: &mut egui::Ui, rect: Rect, value: &mut f64, field: &Field<'_>) {
    let (low, high) = (*field.range.start(), *field.range.end());
    ui.scope_builder(
        egui::UiBuilder::new()
            .id(field.name)
            .max_rect(Rect::from_min_max(
                rect.min + Vec2::new(6.0, 10.0),
                rect.max - Vec2::new(28.0, 10.0),
            ))
            .layout(egui::Layout::centered_and_justified(
                egui::Direction::LeftToRight,
            )),
        |ui| {
            controls::value_style(ui);
            let size = ui.available_size();
            ui.spacing_mut().interact_size = size;
            let id = ui.next_auto_id();
            let context = ui.ctx().clone();
            let decimals = field.decimals;
            let response = ui.add(
                egui::DragValue::new(value)
                    .range(field.range.clone())
                    .clamp_existing_to_range(false)
                    .speed(field.speed)
                    .custom_formatter(move |shown, _| {
                        if context.memory(|memory| memory.has_focus(id)) {
                            format!("{shown}")
                        } else {
                            format!("{shown:.decimals$}")
                        }
                    })
                    .update_while_editing(false),
            );
            if response.changed() {
                *value = value.clamp(low, high);
            }
            name_control(response, field.name).hover_hint(field.hint);
        },
    );
}

/// One 24x24 stepper at `min`: up adds a step, down takes one away.
fn stepper(ui: &mut egui::Ui, min: Pos2, up: bool, value: &mut f64, field: &Field<'_>) {
    let (verb, text, sign) = if up {
        ("Increase", "+", 1.0)
    } else {
        ("Decrease", "−", -1.0)
    };
    let name = format!("{verb} {}", field.step_name);
    let button = controls::button_at(
        ui,
        Rect::from_min_size(min, Vec2::splat(24.0)),
        &name,
        text,
        controls::ButtonRole::Secondary,
        true,
    );
    if name_control(button, &name)
        .hover_hint(field.step_hint)
        .clicked()
    {
        let amount = if ui.input(|input| input.modifiers.shift) {
            field.big_step
        } else {
            field.step
        };
        *value = (*value + sign * amount).clamp(*field.range.start(), *field.range.end());
    }
}
