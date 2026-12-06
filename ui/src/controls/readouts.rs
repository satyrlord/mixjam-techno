//! Readouts and simple widgets: status text, progress, numbers, and the
//! disclosure header and radio button.
use super::*;

fn status_color(error: bool) -> Color32 {
    if error {
        if theme::hardware() {
            theme::HARDWARE_CORAL
        } else {
            roles().coral
        }
    } else if theme::hardware() {
        theme::HARDWARE_LEGEND_DIM
    } else {
        roles().legend
    }
}

pub(crate) fn clipped_top_down_child(ui: &mut egui::Ui, rect: Rect) -> egui::Ui {
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    child
}

/// A tool footer's status text in `rect`, centered while it fits and scrolled
/// from its top when it does not. A new message scrolls back to the top. Screen
/// readers hear each change politely, and an error with an "Error:" prefix.
pub(crate) fn status_text(
    ui: &mut egui::Ui,
    rect: Rect,
    id_salt: &str,
    text: &str,
    size: f32,
    error: bool,
    hover: &str,
) {
    let mut child = clipped_top_down_child(ui, rect);
    let previous_id = ui.id().with("previous-status");
    let changed = ui
        .ctx()
        .data(|data| data.get_temp::<String>(previous_id).as_deref() != Some(text));
    ui.ctx()
        .data_mut(|data| data.insert_temp(previous_id, text.to_owned()));
    let mut scroll = egui::ScrollArea::vertical()
        .id_salt(id_salt)
        .min_scrolled_height(0.0)
        .max_height(rect.height())
        .auto_shrink([false, false]);
    if changed {
        scroll = scroll.vertical_scroll_offset(0.0);
    }
    scroll.show(&mut child, |ui| {
        paint_status_body(ui, rect, text, size, error, hover);
    });
    super::super::view::name_scroll_area(&child, id_salt, "Readout");
}

fn paint_status_body(
    ui: &mut egui::Ui,
    rect: Rect,
    text: &str,
    size: f32,
    error: bool,
    hover: &str,
) {
    let color = status_color(error);
    let mut job = egui::text::LayoutJob::simple(
        text.into(),
        FontId::proportional(size),
        color,
        ui.available_width(),
    );
    job.halign = egui::Align::Center;
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let (area, label) = ui.allocate_exact_size(
        Vec2::new(
            ui.available_width(),
            galley.mesh_bounds.height().max(rect.height()),
        ),
        Sense::hover(),
    );
    let x = (area.center().x - galley.mesh_bounds.center().x)
        .max(area.left() - galley.mesh_bounds.left());
    let origin = if galley.mesh_bounds.height() <= rect.height() {
        Pos2::new(x, area.center().y - galley.mesh_bounds.center().y)
    } else {
        Pos2::new(x, area.top() - galley.mesh_bounds.top())
    };
    ui.painter().galley(origin, galley, color);
    let spoken = if error {
        format!("Error: {text}")
    } else {
        text.into()
    };
    label.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Label, label.enabled(), &spoken)
    });
    ui.ctx().accesskit_node_builder(label.id, |node| {
        node.set_live(egui::accesskit::Live::Polite)
    });
    label.hover_hint(hover);
}

/// Keep status text above the fill so contrast does not change with progress.
/// No numeric value is reported until the total amount of work is known.
pub(crate) fn progress(ui: &mut egui::Ui, label: &str, fraction: Option<f32>, width: f32) {
    let width = width.max(1.0);
    let job = egui::text::LayoutJob::simple(
        label.into(),
        FontId::proportional(13.0),
        roles().legend,
        width,
    );
    let text = ui.painter().layout_job(job);
    let rail_height = 10.0;
    let height = (text.size().y + 6.0 + rail_height).max(30.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    ui.painter()
        .with_clip_rect(rect.intersect(ui.clip_rect()))
        .galley(rect.left_top(), text, roles().legend);
    let rail = Rect::from_min_max(
        rect.left_bottom() - Vec2::new(0.0, rail_height),
        rect.right_bottom(),
    );
    well(ui, rail);
    let inner = rail.shrink(2.0);
    let fill = if let Some(fraction) = fraction {
        Rect::from_min_size(
            inner.min,
            Vec2::new(inner.width() * fraction.clamp(0.0, 1.0), inner.height()),
        )
    } else {
        let phase = ui.input(|input| (input.time * 1.8).sin() as f32 * 0.5 + 0.5);
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
        Rect::from_min_size(
            inner.min + Vec2::new(inner.width() * 0.75 * phase, 0.0),
            Vec2::new(inner.width() * 0.25, inner.height()),
        )
    };
    if fill.width() > 0.0 {
        ui.painter().rect_filled(fill, 1.0, print_color(ui));
    }
    response.widget_info(|| {
        let mut info =
            egui::WidgetInfo::labeled(egui::WidgetType::ProgressIndicator, ui.is_enabled(), label);
        info.value = fraction.map(|value| f64::from(value.clamp(0.0, 1.0)) * 100.0);
        info
    });
}

/// Rotating vector studio arc indicator for active loads, scans, and renders.
pub(crate) fn spinner(ui: &mut egui::Ui, radius: f32) {
    let diameter = (radius * 2.0 + 4.0).max(10.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::hover());
    let center = rect.center();
    let stroke_w = (radius * 0.24).clamp(1.75, 3.0);
    let track_col = roles().ink.gamma_multiply(0.85);
    let arc_col = print_color(ui);
    let painter = ui.painter();
    painter.circle_stroke(center, radius, Stroke::new(stroke_w, track_col));
    let time = ui.input(|input| input.time);
    let start = (time * 4.4) as f32;
    let sweep = std::f32::consts::TAU * 0.68;
    let segments = 24_usize;
    let points: Vec<Pos2> = (0..=segments)
        .map(|i| {
            let angle = start + sweep * (i as f32 / segments as f32);
            Pos2::new(
                center.x + angle.cos() * radius,
                center.y + angle.sin() * radius,
            )
        })
        .collect();
    painter.add(egui::Shape::line(points, Stroke::new(stroke_w, arc_col)));
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(25));
}

/// The font of a value of `size`: the fixed-width Value face across all themes.
pub(crate) fn value_font(size: f32) -> FontId {
    FontId::new(size, theme::value_family())
}

/// The size of values in a hardware display, as in the mock.
const DISPLAY_VALUE_SIZE: f32 = 11.0;

pub(crate) fn value_style(ui: &mut egui::Ui) {
    let hardware = theme::hardware();
    let (font, text, face) = if hardware {
        let font = value_font(DISPLAY_VALUE_SIZE);
        (font, theme::HARDWARE_VALUE, theme::HARDWARE_DISPLAY)
    } else {
        (value_font(12.0), roles().legend, roles().ink)
    };
    let style = ui.style_mut();
    style.override_font_id = Some(font);
    style.drag_value_text_style = egui::TextStyle::Body;
    style.spacing.button_padding = Vec2::new(2.0, 0.0);
    // Compact wells have an 18-point inner rectangle. A larger native minimum
    // grows the invisible value button below that rectangle and shifts its text.
    style.spacing.interact_size.y = 18.0;
    style.wrap_mode = Some(egui::TextWrapMode::Extend);
    style.visuals.override_text_color = Some(text);
    style.visuals.extreme_bg_color = face;
    for widget in [
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
    ] {
        widget.bg_fill = Color32::TRANSPARENT;
        widget.weak_bg_fill = Color32::TRANSPARENT;
        widget.bg_stroke = Stroke::NONE;
        widget.fg_stroke.color = text;
    }
    // egui paints a focused or dragged value with these visuals. The edge
    // shows keyboard focus on a field that is not yet being typed in.
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, text);
}

/// Compact editable value for ordinary dialog forms.
pub(crate) fn number(
    ui: &mut egui::Ui,
    value: &mut f64,
    range: RangeInclusive<f64>,
    name: &str,
) -> Response {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(104.0, 30.0), Sense::hover());
    well(ui, rect);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(name)
            .max_rect(rect.shrink(3.0)),
    );
    value_style(&mut child);
    let response = child.add_sized(
        rect.shrink(3.0).size(),
        egui::DragValue::new(value).range(range),
    );
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(name));
    response
}

pub(crate) fn disclosure(label: impl Into<String>) -> egui::CollapsingHeader {
    egui::CollapsingHeader::new(egui::RichText::new(label.into()).color(roles().legend))
}

pub(crate) fn radio(ui: &mut egui::Ui, selected: bool, label: &str) -> Response {
    ui.add(egui::RadioButton::new(
        selected,
        egui::RichText::new(label).color(roles().legend),
    ))
}
