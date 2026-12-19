//! The choice of lane belongs to the board. Only Reseed edits the pattern.
use super::*;

pub(super) fn flag_label(ui: &egui::Ui, rect: Rect, lane: Lane, reseed: bool) {
    let text = if lane == Lane::Accent && reseed && rect.width() < 96.0 {
        "Acc."
    } else {
        lane.label()
    };
    left_text(
        ui,
        rect.left_center() + Vec2::new(2.0, 0.0),
        text,
        11.0,
        roles().legend,
    );
}

pub(super) fn show(
    ui: &mut egui::Ui,
    heading: Rect,
    accent: Rect,
    state: &mut StepSynthState,
    editor: &mut Editor,
) {
    let rect = Rect::from_center_size(heading.center(), Vec2::new(heading.width(), 26.0));
    let mut picker = ui.new_child(egui::UiBuilder::new().id_salt("lane-picker").max_rect(rect));
    form_style(&mut picker);
    picker.style_mut().override_font_id = Some(FontId::proportional(11.0));
    picker.spacing_mut().button_padding = Vec2::new(4.0, 2.0);
    picker.spacing_mut().icon_width = 11.0;
    picker.spacing_mut().icon_spacing = 2.0;
    let text = if editor.lane == Lane::MicroTiming && rect.width() < 90.0 {
        "Timing"
    } else {
        editor.lane.label()
    };
    let response = egui::ComboBox::from_id_salt("value-lane")
        .selected_text(text)
        .width(rect.width())
        .truncate()
        .height(f32::INFINITY)
        .show_ui(&mut picker, |ui| {
            theme::without_hardware(|| choices(ui, state, editor));
        })
        .response;
    form::choice_named(&response, "Value lane", editor.lane.label());
    response.hover_hint(format!(
        "Edit {}. A dot marks a lane with non-default values.",
        editor.lane.label()
    ));
    if editor.lane == Lane::Probability {
        reseed(ui, accent, state, editor);
    }
}

fn choices(ui: &mut egui::Ui, state: &StepSynthState, editor: &mut Editor) {
    ui.style_mut().override_font_id = Some(FontId::proportional(13.0));
    for lane in Lane::NUMERIC {
        let target = LaneTarget {
            lane,
            voice: editor.drum_voice,
            selection: None,
        };
        let option = ui.add(
            egui::Button::selectable(editor.lane == lane, lane.label())
                .min_size(Vec2::new(128.0, 24.0)),
        );
        let hint = if target.has_data(state) {
            let dot = option.rect.right_center() - Vec2::new(9.0, 0.0);
            ui.painter().circle_filled(dot, 2.5, roles().accent);
            format!("Non-default values. {}", lane_hint(lane))
        } else {
            lane_hint(lane).to_owned()
        };
        if option.hover_hint(hint).clicked() {
            editor.lane = lane;
            ui.close();
        }
    }
}

fn reseed(ui: &mut egui::Ui, accent: Rect, state: &mut StepSynthState, editor: &mut Editor) {
    let rect = accent.with_min_x(accent.right() - 52.0);
    if key(ui, rect, Key::new("Reseed", "Reseed"))
        .hover_hint("Change which notes and hits play. Keep their probability settings.")
        .clicked()
    {
        state.pattern_seed = pattern::next_pattern_seed(state.pattern_seed);
        editor.edit("Reseed");
    }
}
