//! Controls rendered inside the lower half of a 108pt mixer Lane Group strip.

use super::strips::{StatusTone, paint_status_display, panel_groove};
use super::*;

pub(super) fn group_controls(
    ui: &mut egui::Ui,
    scale: f32,
    height: f32,
    rect: Rect,
    group: &mut LaneGroup,
    solo_elsewhere: bool,
    select_group: &mut bool,
) -> bool {
    let foot = height / scale;
    let at = |x: f32, y: f32| rect.min + Vec2::new(x, y) * scale;
    let strip_name = format!("Group {}", group.name);
    if theme::hardware() {
        panel_groove(ui, rect, foot - 136.0, scale);
    }
    paint_role_plate(ui, scale, rect, foot, group);
    let (message, tone) = group_status(group, solo_elsewhere);
    let status_y = if theme::hardware() {
        foot - 69.0
    } else {
        foot - 72.0
    };
    paint_status_display(ui, rect, scale, status_y, &message, tone);
    let (key_h, row1_y, row2_y) = if theme::hardware() {
        (18.0, foot - 48.0, foot - 25.0)
    } else {
        (24.0, foot - 56.0, foot - 28.0)
    };
    let mut changed = false;
    for (switch, x, on) in [
        (TrackSwitch::Mute, 18.0, &mut group.muted),
        (TrackSwitch::Solo, 62.0, &mut group.solo),
    ] {
        changed |= switch_button(
            ui,
            Rect::from_min_size(at(x, row1_y), Vec2::new(28.0, key_h) * scale),
            scale,
            &strip_name,
            switch,
            on,
        );
    }
    let inspect = buttons::button(
        ui,
        Rect::from_min_size(at(14.0, row2_y), Vec2::new(80.0, key_h) * scale),
        "Group",
        &format!("Inspect group {}", group.name),
        scale,
        None,
    );
    inspect.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            ui.is_enabled(),
            format!("Inspect group {}", group.name),
        )
    });
    if inspect
        .hover_hint("Show this lane group in the Inspector")
        .clicked()
    {
        *select_group = true;
    }
    changed
}

fn paint_role_plate(ui: &egui::Ui, scale: f32, rect: Rect, foot: f32, group: &LaneGroup) {
    let accent = super::super::view::group_color(group.role.name());
    let badge_rect = Rect::from_min_size(
        rect.min + Vec2::new(14.0, foot - 122.0) * scale,
        Vec2::new(80.0, 22.0) * scale,
    );
    ui.painter().rect_filled(
        badge_rect,
        roles().corner(3.0),
        roles().raised.lerp_to_gamma(accent, 0.14),
    );
    ui.painter().rect_stroke(
        badge_rect,
        roles().corner(3.0),
        Stroke::new(1.0 * scale, accent.gamma_multiply(0.65)),
        egui::StrokeKind::Inside,
    );
    text(
        ui,
        badge_rect.center(),
        &format!("{} · {}", group.role.badge(), group.tracks.len()),
        10.5 * scale,
        roles().strip_text,
    );
}

fn group_status(group: &LaneGroup, solo_elsewhere: bool) -> (String, StatusTone) {
    if group.muted {
        ("Group muted".into(), StatusTone::Alert)
    } else if group.solo {
        ("Soloed".into(), StatusTone::Normal)
    } else if solo_elsewhere {
        ("Solo elsewhere".into(), StatusTone::Passive)
    } else {
        (format!("{} lanes", group.tracks.len()), StatusTone::Normal)
    }
}
