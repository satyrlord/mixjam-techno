//! Buttons: the shared button faces by role, the header icon buttons, the
//! toggle, and the keyboard focus ring they share.
use super::super::hardware;
use super::super::material::{gel, metal};
use super::*;

pub(crate) fn icon_button_surface(ui: &egui::Ui, response: &Response, active: bool) {
    if theme::hardware() {
        paint_hardware_key(
            ui.painter(),
            response,
            response.rect.shrink(1.5),
            active.then_some(hardware::key::Lit::Lime),
        );
        return;
    }
    paint_button(ui, response, "", ButtonRole::Secondary);
    if active && roles().material == Material::Plastic {
        // A lit gel key glows from its foot; with no label, a halo marks it.
        let face = key_face_rect(response);
        gel::paint_glow(ui.painter(), face, 8.0, print_color(ui));
        gel::paint_halo(ui.painter(), response.rect, 6.0, print_color(ui));
    }
    metal::paint_lamp(ui.painter(), key_face_rect(response), 3.0, active);
    if active {
        ui.painter().rect_stroke(
            response.rect.shrink(0.5),
            5.0,
            Stroke::new(1.0_f32, print_color(ui)),
            egui::StrokeKind::Inside,
        );
    }
}

fn paint_hardware_key(
    painter: &egui::Painter,
    response: &Response,
    rect: Rect,
    lit: Option<hardware::key::Lit>,
) -> hardware::key::Painted {
    hardware::key::paint_control(painter, rect, response, lit)
}

/// The palette's accent is reserved for focus, selection and active indicators.
pub(crate) fn print_color(ui: &egui::Ui) -> Color32 {
    ui.visuals().selection.bg_fill
}

fn focus(ui: &egui::Ui, response: &Response) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.expand(2.0),
            5.0,
            Stroke::new(2.0_f32, focus_color(ui)),
            egui::StrokeKind::Outside,
        );
    }
}

pub(crate) fn focus_color(ui: &egui::Ui) -> Color32 {
    Palette::of(ui).focus()
}

/// A rail tool's surface. Where the theme gives the rail keys, every tool rests
/// on a secondary key face; elsewhere a tool sits bare on the chassis until
/// hover, press, or active. In every theme, the active tool shows a 2-point
/// accent bar at its leading edge, and the interior accent outline is reserved
/// for keyboard focus.
pub(crate) fn rail_surface(ui: &egui::Ui, response: &Response, active: bool) {
    let keys = roles().rail_keys;
    let touched = response.hovered() || response.is_pointer_button_down_on();
    let raised = keys || active || (response.enabled() && touched);
    let face = key_face(ui, response, ButtonRole::Secondary, raised);
    let rect = response.rect;
    let painter = ui.painter();
    gel::paint_lit(painter, face, 8.0, roles().accent, active);
    metal::paint_lamp(painter, face, 3.0, active);
    // The active mark is a 2-point accent bar at the left in every theme, so
    // it never reads as the focus outline. Bare, it sits on the target's
    // edge; on a key, inside the key's border.
    if active {
        let inset = if keys { 3.0 } else { 1.0 };
        let bar = Rect::from_center_size(
            Pos2::new(rect.left() + inset, rect.center().y),
            Vec2::new(2.0, (rect.height() * 0.45).round()),
        );
        painter.rect_filled(bar, 1.0, roles().accent);
    }
    if response.has_focus() {
        painter.rect_stroke(
            rect,
            5.0,
            Stroke::new(2.0_f32, roles().accent),
            egui::StrokeKind::Inside,
        );
    }
}

fn paint_hardware_button(ui: &egui::Ui, response: &Response, label: &str, role: ButtonRole) {
    let touched =
        response.enabled() && (response.hovered() || response.is_pointer_button_down_on());
    if matches!(role, ButtonRole::Tertiary) && !touched {
        let color = if response.enabled() {
            theme::HARDWARE_LEGEND
        } else {
            theme::HARDWARE_LEGEND_DIM
        };
        let text = egui::RichText::new(label)
            .font(FontId::proportional(13.0))
            .color(color)
            .underline();
        let galley = egui::WidgetText::from(text).into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            (response.rect.width() - 12.0).max(0.0),
            egui::TextStyle::Button,
        );
        ui.painter()
            .with_clip_rect(response.rect.intersect(ui.clip_rect()))
            .galley(response.rect.center() - galley.size() / 2.0, galley, color);
        focus(ui, response);
        return;
    }
    let lit = match role {
        ButtonRole::Primary => Some(hardware::key::Lit::Lime),
        ButtonRole::Danger => Some(hardware::key::Lit::Coral),
        ButtonRole::Secondary | ButtonRole::Tertiary => None,
    };
    let painted = paint_hardware_key(ui.painter(), response, response.rect.shrink(1.5), lit);
    hardware::key::label(ui, painted.face, label, 12.0, painted.ink);
}

fn paint_button(ui: &egui::Ui, response: &Response, label: &str, role: ButtonRole) {
    if theme::hardware() {
        paint_hardware_button(ui, response, label, role);
    } else {
        paint_themed_button(ui, response, label, role);
    }
}

fn paint_themed_button(ui: &egui::Ui, response: &Response, label: &str, role: ButtonRole) {
    let quiet = matches!(role, ButtonRole::Tertiary);
    let down = response.is_pointer_button_down_on();
    let raised = !quiet || (response.enabled() && (response.hovered() || down));
    let face = key_face(ui, response, role, raised);
    let painter = ui.painter();
    let color = match role {
        ButtonRole::Primary => roles().ink,
        _ => roles().legend,
    };
    let color = if response.enabled() {
        color
    } else {
        roles().disabled_text
    };
    let mut text = egui::RichText::new(label)
        .font(FontId::proportional(13.0))
        .color(color);
    if quiet && !raised {
        text = text.underline();
    }
    let galley = egui::WidgetText::from(text).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        (face.width() - 12.0).max(0.0),
        egui::TextStyle::Button,
    );
    painter
        .with_clip_rect(face.intersect(ui.clip_rect()))
        .galley(face.center() - galley.size() / 2.0, galley, color);
    focus(ui, response);
}

fn paint_raised_key_face(
    painter: &egui::Painter,
    rect: Rect,
    face: Rect,
    base: Color32,
    role: ButtonRole,
    material: Material,
) {
    match material {
        Material::Flat => {
            painter.rect_filled(face, 3.0, base);
            let edge = if matches!(role, ButtonRole::Secondary | ButtonRole::Tertiary) {
                roles().widget_edge
            } else {
                base.lerp_to_gamma(roles().ink, 0.35)
            };
            painter.rect_stroke(
                face,
                3.0,
                Stroke::new(1.0_f32, edge),
                egui::StrokeKind::Inside,
            );
        }
        Material::Plastic => {
            painter.rect_filled(
                rect.translate(Vec2::new(0.0, 1.0)),
                9.0,
                Color32::from_black_alpha(60),
            );
            theme::plastic(painter, face, 8.0, base);
        }
        Material::Metal => {
            painter.rect_filled(rect, 5.0, roles().ink);
            theme::gradient(
                painter,
                face,
                3.0,
                base.lerp_to_gamma(Color32::WHITE, 0.05),
                base.lerp_to_gamma(Color32::BLACK, 0.06),
            );
            painter.rect_stroke(
                face,
                3.0,
                Stroke::new(1.0_f32, roles().widget_edge.gamma_multiply(0.7)),
                egui::StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    face.left_top() + Vec2::new(3.0, 1.0),
                    face.right_top() + Vec2::new(-3.0, 1.0),
                ],
                Stroke::new(1.0_f32, Color32::from_white_alpha(55)),
            );
        }
    }
}

/// Paint the key face for `role` in the theme's material when `raised`, and
/// return the face rectangle, where a label sits.
fn key_face(ui: &egui::Ui, response: &Response, role: ButtonRole, raised: bool) -> Rect {
    let base = match role {
        ButtonRole::Secondary | ButtonRole::Tertiary => roles().face,
        ButtonRole::Primary => roles().primary,
        ButtonRole::Danger => roles().danger,
    };
    tinted_key_face(ui, response, role, base, raised)
}

fn tinted_key_face(
    ui: &egui::Ui,
    response: &Response,
    role: ButtonRole,
    base: Color32,
    raised: bool,
) -> Rect {
    let down = response.is_pointer_button_down_on();
    let base = if !response.enabled() {
        roles().disabled_face
    } else if down {
        base.gamma_multiply(0.8)
    } else if response.hovered() {
        base.lerp_to_gamma(Color32::WHITE, 0.09)
    } else {
        base
    };
    let face = key_face_rect(response);
    if raised {
        paint_raised_key_face(
            ui.painter(),
            response.rect,
            face,
            base,
            role,
            roles().material,
        );
    }
    face
}

/// A toolbar key in the theme's material, filled with `light` while it is lit,
/// and the rectangle of its face. Its focus ring stays inside the key, because
/// the next key is near.
pub(crate) fn toolbar_key(ui: &egui::Ui, response: &Response, light: Option<Color32>) -> Rect {
    let base = light.unwrap_or(roles().face);
    let face = tinted_key_face(ui, response, ButtonRole::Secondary, base, true);
    if let Some(light) = light {
        metal::paint_glow_ring(ui.painter(), face, 3.0, light);
    }
    if response.has_focus() {
        let ring = if light.is_some() {
            roles().legend
        } else {
            focus_color(ui)
        };
        ui.painter().rect_stroke(
            response.rect,
            roles().corner(5.0),
            Stroke::new(2.0_f32, ring),
            egui::StrokeKind::Inside,
        );
    }
    face
}

/// Where the key face of `response` sits. Every theme's key face, and so
/// its label, sits in the same place.
fn key_face_rect(response: &Response) -> Rect {
    let down = response.is_pointer_button_down_on();
    response
        .rect
        .shrink(2.0)
        .translate(Vec2::new(0.0, if down { 1.0 } else { -1.0 }))
}

/// The width of a `button` with `label`.
pub(crate) fn button_width(ui: &egui::Ui, label: &str) -> f32 {
    let text = ui
        .painter()
        .layout_no_wrap(label.into(), FontId::proportional(13.0), roles().ink)
        .size()
        .x;
    (text + 26.0).max(72.0)
}

pub(crate) fn button(ui: &mut egui::Ui, label: &str, role: ButtonRole) -> Response {
    let (_, response) =
        ui.allocate_exact_size(Vec2::new(button_width(ui, label), 30.0), Sense::click());
    paint_button(ui, &response, label, role);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, response.enabled(), label)
    });
    response
}

pub(crate) fn button_at(
    ui: &mut egui::Ui,
    rect: Rect,
    key: &str,
    label: &str,
    role: ButtonRole,
    enabled: bool,
) -> Response {
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("hardware-button", key))
            .max_rect(rect),
    );
    if !enabled {
        child.disable();
    }
    let response = child.interact(rect, child.id().with(key), Sense::click());
    paint_button(&child, &response, label, role);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, response.enabled(), label)
    });
    response
}

fn paint_hardware_header_button(ui: &egui::Ui, response: &Response, rect: Rect, icon: HeaderIcon) {
    let painted = paint_hardware_key(ui.painter(), response, rect.shrink(2.0), None);
    let center = painted.face.center();
    let pen = Stroke::new(1.5_f32, painted.ink);
    match icon {
        HeaderIcon::Close => {
            ui.painter().line_segment(
                [center + Vec2::new(-4.0, -4.0), center + Vec2::new(4.0, 4.0)],
                pen,
            );
            ui.painter().line_segment(
                [center + Vec2::new(4.0, -4.0), center + Vec2::new(-4.0, 4.0)],
                pen,
            );
        }
        HeaderIcon::Collapse => {
            let points = vec![
                center + Vec2::new(-5.0, -2.5),
                center + Vec2::new(0.0, 2.5),
                center + Vec2::new(5.0, -2.5),
            ];
            ui.painter().add(egui::Shape::line(points, pen));
        }
        HeaderIcon::Expand => {
            let points = vec![
                center + Vec2::new(-2.5, -5.0),
                center + Vec2::new(2.5, 0.0),
                center + Vec2::new(-2.5, 5.0),
            ];
            ui.painter().add(egui::Shape::line(points, pen));
        }
        HeaderIcon::Help => hardware::key::label(ui, painted.face, "?", 13.0, painted.ink),
    }
}

pub(crate) fn header_button(
    ui: &mut egui::Ui,
    rect: Rect,
    key: &str,
    name: &str,
    icon: HeaderIcon,
) -> Response {
    let child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("hardware-header", key))
            .max_rect(rect),
    );
    let response = child.interact(rect, child.id().with(key), Sense::click());
    if theme::hardware() {
        paint_hardware_header_button(ui, &response, rect, icon);
    } else {
        paint_flat_header_button(ui, &response, rect, icon);
        focus(ui, &response);
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, response.enabled(), name)
    });
    response.hover_hint(name)
}

fn paint_flat_header_button(ui: &egui::Ui, response: &Response, rect: Rect, icon: HeaderIcon) {
    let center = rect.center();
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(
            rect.shrink(2.0),
            3.0,
            Color32::from_black_alpha(if response.is_pointer_button_down_on() {
                35
            } else {
                16
            }),
        );
    }
    let pen = Stroke::new(1.8_f32, roles().legend);
    match icon {
        HeaderIcon::Close => {
            ui.painter().rect_filled(rect.shrink(2.0), 4.0, roles().ink);
            ui.painter().rect_stroke(
                rect.shrink(3.0),
                3.0,
                Stroke::new(1.0_f32, roles().legend.gamma_multiply(0.35)),
                egui::StrokeKind::Inside,
            );
            ui.painter().line_segment(
                [center + Vec2::new(-6.0, -6.0), center + Vec2::new(6.0, 6.0)],
                pen,
            );
            ui.painter().line_segment(
                [center + Vec2::new(6.0, -6.0), center + Vec2::new(-6.0, 6.0)],
                pen,
            );
        }
        HeaderIcon::Collapse | HeaderIcon::Expand => {
            let vertices = if matches!(icon, HeaderIcon::Collapse) {
                vec![
                    center + Vec2::new(-5.5, -3.5),
                    center + Vec2::new(5.5, -3.5),
                    center + Vec2::new(0.0, 5.0),
                ]
            } else {
                vec![
                    center + Vec2::new(-3.5, -5.5),
                    center + Vec2::new(-3.5, 5.5),
                    center + Vec2::new(5.0, 0.0),
                ]
            };
            ui.painter().add(egui::Shape::convex_polygon(
                vertices,
                roles().legend,
                Stroke::NONE,
            ));
        }
        HeaderIcon::Help => {
            ui.painter().circle_filled(center, 11.0, roles().ink);
            ui.painter().circle_stroke(
                center,
                10.0,
                Stroke::new(1.0_f32, roles().legend.gamma_multiply(0.4)),
            );
            ui.painter().text(
                center,
                egui::Align2::CENTER_CENTER,
                "?",
                FontId::proportional(15.0),
                roles().legend,
            );
        }
    }
}

/// How long a confirmation cue shows, in seconds.
const CUE_SECONDS: f64 = 3.5;

/// Record a transient confirmation cue that expires automatically after 3.5 seconds.
pub(crate) fn set_timed_cue(ctx: &egui::Context, id: egui::Id, text: &'static str) {
    let now = ctx.input(|input| input.time);
    ctx.data_mut(|data| data.insert_temp(id, (text, now)));
}

/// Return an active confirmation cue stored by `set_timed_cue`, clearing expired ones.
/// While a cue shows, a repaint is due at its expiry, so an idle window drops it.
pub(crate) fn timed_cue_text(ctx: &egui::Context, id: egui::Id) -> Option<&'static str> {
    let now = ctx.input(|input| input.time);
    let cue = ctx.data(|data| data.get_temp::<(&'static str, f64)>(id))?;
    let left = CUE_SECONDS - (now - cue.1);
    if left >= 0.0 {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(left + 0.01));
        Some(cue.0)
    } else {
        ctx.data_mut(|data| data.remove::<(&'static str, f64)>(id));
        None
    }
}

fn toggle_thumb_color(track: Color32, on: bool, enabled: bool) -> Color32 {
    if !on {
        return roles().cap.gamma_multiply(if enabled { 0.6 } else { 0.32 });
    }
    let luma = 0.2126 * f32::from(track.r())
        + 0.7152 * f32::from(track.g())
        + 0.0722 * f32::from(track.b());
    if luma > 130.0 {
        roles().ink
    } else {
        roles().cap
    }
}

fn paint_toggle_visual(ui: &egui::Ui, rect: Rect, label: &str, on: bool, enabled: bool) {
    let center = Pos2::new(rect.left() + 14.0, rect.center().y);
    let track_rect = Rect::from_center_size(center, Vec2::new(26.0, 14.0));
    let active_track = print_color(ui);
    let (track, lit) = if !on {
        (roles().ink, false)
    } else if enabled {
        (active_track, true)
    } else {
        (active_track.gamma_multiply(0.5), false)
    };
    let thumb = toggle_thumb_color(track, on, enabled);
    ui.painter().rect_filled(track_rect, 7.0, track);
    gel::paint_lit(ui.painter(), track_rect, 7.0, track, lit);
    metal::paint_lamp(ui.painter(), track_rect, 7.0, lit);
    if !enabled && !on {
        ui.painter().rect_stroke(
            track_rect,
            7.0,
            Stroke::new(1.0_f32, roles().well_edge.gamma_multiply(0.45)),
            egui::StrokeKind::Inside,
        );
    }
    ui.painter().circle_filled(
        center + Vec2::new(if on { 6.0 } else { -6.0 }, -0.5),
        5.5,
        thumb,
    );
    ui.painter().text(
        Pos2::new(rect.left() + 34.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.0),
        if enabled {
            roles().legend
        } else {
            roles().legend.gamma_multiply(0.6)
        },
    );
}

fn paint_hardware_toggle(ui: &egui::Ui, response: &Response, rect: Rect, label: &str, on: bool) {
    let painted = paint_hardware_key(
        ui.painter(),
        response,
        rect.shrink(1.5),
        on.then_some(hardware::key::Lit::Lime),
    );
    if label.is_empty() {
        let bar = Rect::from_center_size(painted.face.center(), Vec2::new(8.0, 2.0));
        ui.painter().rect_filled(bar, 1.0, painted.ink);
    } else {
        hardware::key::label(ui, painted.face, label, 11.0, painted.ink);
    }
}

pub(crate) fn toggle_at(
    ui: &mut egui::Ui,
    rect: Rect,
    key: &str,
    label: &str,
    value: &mut bool,
) -> Response {
    toggle_at_named(ui, rect, key, label, label, value)
}

pub(super) fn toggle_at_named(
    ui: &mut egui::Ui,
    rect: Rect,
    key: &str,
    label: &str,
    name: &str,
    value: &mut bool,
) -> Response {
    let enabled = ui.is_enabled();
    let mut response = ui.interact(rect, ui.id().with(key), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    if theme::hardware() {
        paint_hardware_toggle(ui, &response, rect, label, *value);
    } else {
        paint_toggle_visual(ui, rect, label, *value, enabled);
        focus(ui, &response);
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, response.enabled(), *value, name)
    });
    response
}
