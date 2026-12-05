//! 3-theme code-painted instrument kit shared by the FX rack and Deep Edit.
//! Branches strictly on `Material` (`Flat`, `Plastic`, `Metal`) via `theme::roles()`.
use super::super::material::metal;
use super::{HoverHints, Material, buttons::toggle_at_named, roles, theme};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Response, Stroke, Vec2,
};
use mixjam_techno::application::FxBusMeterReading;
use mixjam_techno::application::fx::ReverbProfile;

#[path = "instrument_scopes.rs"]
mod scopes;
pub(in super::super) use scopes::*;

#[cfg(test)]
#[path = "instrument_tests.rs"]
mod tests;

/// Text face for numeric readouts inside graphical scope displays across all themes.
pub(in super::super) fn scope_value_font(size: f32) -> FontId {
    FontId::new(size, theme::value_family())
}

pub(in super::super) fn paint_metal_top_and_led(
    painter: &egui::Painter,
    rect: Rect,
    active: bool,
    show_led: bool,
) {
    let r = roles();
    painter.line_segment(
        [
            Pos2::new(rect.left() + 6.0, rect.top() + 2.0),
            Pos2::new(rect.right() - 6.0, rect.top() + 2.0),
        ],
        Stroke::new(1.0_f32, Color32::from_white_alpha(54)),
    );
    if !show_led {
        return;
    }
    let led = Pos2::new(rect.left() + 16.5, rect.top() + 11.5);
    painter.circle_filled(led, 3.0, r.ink);
    if active {
        painter.circle_filled(led, 2.1, r.lamp_on);
        painter.circle_filled(
            led - Vec2::splat(0.7),
            0.7,
            Color32::from_rgb(255, 244, 210),
        );
    } else {
        painter.circle_filled(led, 2.1, r.lamp_off);
    }
}

fn paint_metal_bay_accents(painter: &egui::Painter, rect: Rect, active: bool, show_led: bool) {
    let r = roles();
    painter.rect_stroke(
        rect.shrink(1.5),
        5.0,
        Stroke::new(1.0_f32, Color32::from_rgb(108, 122, 110)),
        egui::StrokeKind::Inside,
    );
    for corner in [
        rect.left_top() + Vec2::new(6.0, 6.0),
        rect.right_top() + Vec2::new(-6.0, 6.0),
    ] {
        painter.circle_filled(corner, 2.0, r.well_edge);
        painter.circle_stroke(corner, 2.0, Stroke::new(0.7_f32, r.ink));
        painter.line_segment(
            [corner - Vec2::new(1.1, 0.8), corner + Vec2::new(1.1, 0.8)],
            Stroke::new(0.8_f32, r.ink),
        );
    }
    if rect.height() >= 84.0 {
        for corner in [
            rect.left_bottom() + Vec2::new(6.0, -6.0),
            rect.right_bottom() + Vec2::new(-6.0, -6.0),
        ] {
            painter.circle_filled(corner, 2.0, r.well_edge);
            painter.line_segment(
                [corner - Vec2::new(1.1, 0.8), corner + Vec2::new(1.1, 0.8)],
                Stroke::new(0.8_f32, r.ink),
            );
        }
    }
    paint_metal_top_and_led(painter, rect, active, show_led);
}

pub(in super::super) fn paint_bay_header(
    painter: &egui::Painter,
    rect: Rect,
    title: &str,
    title_x: f32,
    text_color: Color32,
    rule_color: Color32,
    is_metal: bool,
) {
    painter.text(
        Pos2::new(title_x, rect.top() + 11.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(10.5),
        text_color,
    );
    let rule_y = rect.top() + 19.0;
    if theme::hardware() && rule_color != Color32::TRANSPARENT {
        super::super::hardware::panel::groove_h(
            painter,
            (rect.left() + 10.0)..=(rect.right() - 10.0),
            rule_y,
        );
        return;
    }
    painter.line_segment(
        [
            Pos2::new(rect.left() + 10.0, rule_y),
            Pos2::new(rect.right() - 10.0, rule_y),
        ],
        Stroke::new(1.1_f32, rule_color),
    );
    if is_metal {
        // Modular silk-screen bracket end-ticks.
        for x in [rect.left() + 10.0, rect.right() - 10.0] {
            painter.line_segment(
                [Pos2::new(x, rule_y), Pos2::new(x, rule_y + 3.5)],
                Stroke::new(1.1_f32, rule_color),
            );
        }
    }
}

struct BaySpec<'a> {
    title: &'a str,
    accent: Color32,
    ink_on_light: bool,
    active: bool,
    show_led: bool,
}

fn paint_bay(ui: &egui::Ui, rect: Rect, spec: BaySpec<'_>) {
    let r = roles();
    let painter = ui.painter();
    if theme::hardware() {
        super::super::hardware::panel::bay_title(painter, rect, spec.title, spec.active);
        return;
    }
    let is_metal = r.material == Material::Metal;
    paint_bay_shell(painter, rect, spec.active, spec.show_led);
    let base_text = if spec.ink_on_light { r.ink } else { r.legend };
    let text_color = if spec.active {
        base_text
    } else {
        base_text.gamma_multiply(0.76)
    };
    let rule_color = if is_metal {
        let base = Color32::from_rgb(236, 136, 48);
        if spec.active {
            base
        } else {
            base.gamma_multiply(0.38)
        }
    } else if spec.active {
        spec.accent.gamma_multiply(0.55)
    } else {
        spec.accent.gamma_multiply(0.28)
    };
    let title_x = if is_metal && spec.show_led {
        rect.left() + 21.5
    } else {
        rect.left() + 14.0
    };
    paint_bay_header(
        painter, rect, spec.title, title_x, text_color, rule_color, is_metal,
    );
}

/// Draw a static recessed chassis bay with material-aware framing and title legend.
pub(in super::super) fn bay(
    ui: &egui::Ui,
    rect: Rect,
    title: &str,
    accent: Color32,
    ink_on_light: bool,
) {
    paint_bay(
        ui,
        rect,
        BaySpec {
            title,
            accent,
            ink_on_light,
            active: true,
            show_led: false,
        },
    );
}

/// Draw a switchable recessed chassis bay with active/dimmed status LED.
pub(in super::super) fn bay_with_state(
    ui: &egui::Ui,
    rect: Rect,
    title: &str,
    accent: Color32,
    ink_on_light: bool,
    active: bool,
) {
    paint_bay(
        ui,
        rect,
        BaySpec {
            title,
            accent,
            ink_on_light,
            active,
            show_led: true,
        },
    );
}

fn paint_bay_shell(painter: &egui::Painter, rect: Rect, active: bool, show_led: bool) {
    let r = roles();
    if r.material == Material::Metal {
        painter.rect_filled(rect, 6.0, r.ink);
        let (top, bottom) = if active {
            (Color32::from_rgb(86, 98, 88), Color32::from_rgb(68, 79, 70))
        } else {
            (Color32::from_rgb(64, 72, 66), Color32::from_rgb(52, 60, 54))
        };
        theme::gradient(painter, rect.shrink(1.5), 5.0, top, bottom);
        paint_metal_bay_accents(painter, rect, active, show_led);
        return;
    }
    let (radius, fill) = match r.material {
        Material::Flat => (
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(r.ink.r(), r.ink.g(), r.ink.b(), 18),
        ),
        _ => (
            CornerRadius::same(8),
            Color32::from_rgba_unmultiplied(r.face.r(), r.face.g(), r.face.b(), 30),
        ),
    };
    painter.rect_filled(rect, radius, fill);
    let alpha = if active { 0.75 } else { 0.45 };
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0_f32, r.bay_edge.gamma_multiply(alpha)),
        egui::StrokeKind::Inside,
    );
}

fn metal_slide_colors(value: bool, enabled: bool) -> (Color32, Color32) {
    let r = roles();
    let tab_fill = match (value, enabled) {
        (true, true) => Color32::from_rgb(218, 224, 218),
        (true, false) => Color32::from_rgb(162, 168, 162),
        (false, true) => Color32::from_rgb(136, 142, 136),
        (false, false) => Color32::from_rgb(96, 102, 96),
    };
    let lamp_color = match (value, enabled) {
        (true, true) => r.lamp_on,
        (true, false) => r.lamp_on.gamma_multiply(0.45),
        (false, _) => r.lamp_off,
    };
    (tab_fill, lamp_color)
}

fn paint_metal_slide_switch(
    painter: &egui::Painter,
    switch_rect: Rect,
    value: bool,
    enabled: bool,
) {
    let r = roles();
    // Modular recessed slide-switch bezel with machined actuator tab.
    let slot = Rect::from_center_size(switch_rect.center(), Vec2::new(26.0, 14.0));
    painter.rect_filled(slot, 2.0, r.ink);
    painter.rect_stroke(
        slot,
        2.0,
        Stroke::new(
            1.0_f32,
            r.well_edge
                .gamma_multiply(if enabled { 0.75 } else { 0.35 }),
        ),
        egui::StrokeKind::Inside,
    );
    let tab_x = if value {
        slot.right() - 7.5
    } else {
        slot.left() + 7.5
    };
    let tab = Rect::from_center_size(Pos2::new(tab_x, slot.center().y), Vec2::new(12.0, 11.0));
    let (tab_fill, lamp_color) = metal_slide_colors(value, enabled);
    painter.rect_filled(tab, 1.5, tab_fill);
    painter.line_segment(
        [
            Pos2::new(tab.center().x, tab.top() + 2.0),
            Pos2::new(tab.center().x, tab.bottom() - 2.0),
        ],
        Stroke::new(1.6_f32, r.ink),
    );
    let lamp_x = if value {
        slot.left() + 5.0
    } else {
        slot.right() - 5.0
    };
    painter.circle_filled(Pos2::new(lamp_x, slot.center().y), 2.3, lamp_color);
}

fn bat_label_width(ui: &egui::Ui, label: &str) -> f32 {
    if label.is_empty() {
        return 0.0;
    }
    ui.fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(label.into(), FontId::proportional(11.0), Color32::WHITE)
            .size()
            .x
    }) + 8.0
}

fn paint_bat_switch_chrome(
    ui: &egui::Ui,
    switch_rect: Rect,
    label: &str,
    value: bool,
    enabled: bool,
    ink_on_light: bool,
) {
    let r = roles();
    if r.material == Material::Metal {
        paint_metal_slide_switch(ui.painter(), switch_rect, value, enabled);
    }
    if !label.is_empty() {
        let base = if ink_on_light { r.ink } else { r.legend };
        let color = if enabled {
            base
        } else {
            base.gamma_multiply(if ink_on_light { 0.58 } else { 0.65 })
        };
        ui.painter().text(
            Pos2::new(switch_rect.right() + 4.0, switch_rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(11.0),
            color,
        );
    }
}

/// Toggle switch styled cleanly for chassis hardware across all three themes.
pub(in super::super) fn bat_toggle(
    ui: &mut egui::Ui,
    rect: Rect,
    name: &str,
    label: &str,
    value: &mut bool,
    hint: &str,
    ink_on_light: bool,
) -> Response {
    let enabled = ui.is_enabled();
    let switch_rect = Rect::from_min_size(rect.min, Vec2::new(28.0, 20.0));
    let label_w = bat_label_width(ui, label);
    let hardware = theme::hardware();
    let hit_rect = if hardware {
        rect
    } else {
        Rect::from_min_size(
            rect.min,
            Vec2::new(
                rect.width().max(switch_rect.width() + label_w),
                switch_rect.height(),
            ),
        )
    };
    let toggle_label = if hardware { label } else { "" };
    let response = toggle_at_named(ui, hit_rect, name, toggle_label, name, value);
    super::reveal_focus(ui, &response);
    if !hardware {
        paint_bat_switch_chrome(ui, switch_rect, label, *value, enabled, ink_on_light);
    }
    let hint_text = format!("{name}: {}. {hint}", if *value { "on" } else { "off" });
    response.hover_hint(&hint_text).disabled_hint(hint_text)
}

#[path = "instrument/key_strip.rs"]
mod key_strip;
pub(in super::super) use key_strip::{KeyStrip, key_strip};

#[path = "instrument/meter_bar.rs"]
mod meter_bar;
pub(in super::super) use meter_bar::{
    ScopeState, ScopeSurface, meter_bar, meter_bar_in_display, meter_bar_no_tail_dot,
};

#[path = "instrument/scope_chrome.rs"]
mod scope_chrome;
use key_strip::strip_well;
#[cfg(test)]
pub(crate) use scope_chrome::scope_colors;
use scope_chrome::scope_glow_active;
pub(crate) use scope_chrome::{
    delay_scope_frame_state, draw_glow_trace, draw_horiz_fractions, draw_scope_chrome,
    draw_scope_status, hover_access_label, reduction_text, reverb_scope_frame_state, scope_frame,
    scope_frame_state, scope_well, transfer_summary_text,
};
