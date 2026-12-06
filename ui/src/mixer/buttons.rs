//! The small controls of a mixer strip: the send knob, the switch and text
//! buttons, the pan slider, and the buttons for EQ, polarity, and bypass.
use super::super::hardware;
use super::*;

/// How a mixer control is drawn: on a strip at the strip's scale, with
/// faces and lit labels; or quiet for FX bus mini-switches, where an off
/// switch rests dark.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Look {
    Strip(f32),
    Quiet,
}

impl Look {
    pub(crate) fn scale(self) -> f32 {
        match self {
            Self::Strip(scale) => scale,
            Self::Quiet => 1.0,
        }
    }

    fn quiet(self) -> bool {
        self == Self::Quiet
    }
}

/// A small knob for a send amount from 0 to 1: drag, the wheel or arrow keys
/// (Shift for fine steps), Home and End, or a double-click back to 0. An
/// `automated` knob is ringed: an automation lane sets its amount while the
/// song plays.
pub(super) fn send_knob(
    ui: &mut egui::Ui,
    rect: Rect,
    scale: f32,
    name: &str,
    value: &mut f32,
    automated: bool,
) -> bool {
    let response = ui.interact(rect, ui.id().with(name), Sense::click_and_drag());
    let before = *value;
    let fine = ui.input(|input| input.modifiers.shift);
    if controls::primary_dragged(ui, &response) {
        let delta = ui.input(|input| input.pointer.delta());
        *value += (delta.x - delta.y) / 120.0 * if fine { 0.1 } else { 1.0 };
    }
    if response.double_clicked() {
        *value = 0.0;
    }
    *value += controls::wheel(ui, &response) * if fine { 0.01 } else { 0.05 };
    if response.has_focus() {
        // Space still plays and stops while the knob has focus.
        controls::range_knob_keys(
            ui,
            response.id,
            0.0..=1.0,
            if fine { 0.01 } else { 0.05 },
            value,
        );
    }
    controls::apply_numeric_accesskit(ui, &response, value, 0.0..=1.0);
    // Keep saved precision and small fine-drag movements. Rounding belongs
    // only to the displayed percentage.
    *value = (*value).clamp(0.0, 1.0);
    let center = rect.center();
    let radius = rect.width() / 2.0;
    send_knob_face(ui, &response, center, radius, scale, *value, automated);
    send_knob_semantics(ui, response, name, *value, automated);
    before != *value
}

fn send_knob_semantics(ui: &egui::Ui, response: Response, name: &str, value: f32, automated: bool) {
    response.widget_info(|| egui::WidgetInfo::slider(response.enabled(), f64::from(value), name));
    controls::knob_accesskit_range(ui, &response, value, 0.0..=1.0);
    let auto_note = if automated {
        "\nAutomated: its automation lane sets it while the song plays."
    } else {
        ""
    };
    response.hover_hint(format!(
        "{name}: {:.0}%. Drag, or use the wheel or arrow keys; Shift for fine steps; \
         double-click for 0.{auto_note}",
        value * 100.0
    ));
}

/// A send knob's head: face, ring, amount arc, pointer, and the automation
/// ring.
fn send_knob_face(
    ui: &egui::Ui,
    response: &Response,
    center: Pos2,
    radius: f32,
    scale: f32,
    value: f32,
    automated: bool,
) {
    if theme::hardware() {
        hardware::knob::paint(
            ui.painter(),
            &hardware::knob::Knob {
                center,
                diameter: radius * 2.0,
                fraction: value,
                enabled: ui.is_enabled(),
                on_light: false,
                id: response.id,
                style: theme::KnobStyle::Default,
            },
        );
        if automated {
            ui.painter().circle_stroke(
                center,
                radius + 2.0 * scale,
                Stroke::new(1.0 * scale, theme::HARDWARE_LEGEND),
            );
        }
        if response.has_focus() {
            ui.painter().circle_stroke(
                center,
                radius + 2.0 * scale,
                Stroke::new(1.5 * scale, theme::HARDWARE_LIT),
            );
        }
        return;
    }
    ui.painter()
        .circle_filled(center, radius, roles().strip_face);
    ui.painter().circle_stroke(
        center,
        radius,
        Stroke::new(
            1.0 * scale,
            if response.has_focus() {
                roles().strip_lit
            } else {
                roles().strip_edge.gamma_multiply(0.75)
            },
        ),
    );
    if value > 0.0 {
        let arc: Vec<Pos2> = (0..=24)
            .map(|step| {
                let angle = (-225.0 + 270.0 * value * step as f32 / 24.0).to_radians();
                center + Vec2::angled(angle) * (radius - 2.0 * scale)
            })
            .collect();
        ui.painter().add(egui::Shape::line(
            arc,
            Stroke::new(1.75 * scale, roles().strip_lit),
        ));
    }
    let pointer = Vec2::angled((-225.0 + 270.0 * value).to_radians());
    let pointer_color = if value > 0.0 {
        roles().legend
    } else {
        roles().muted.gamma_multiply(0.65)
    };
    ui.painter().line_segment(
        [center, center + pointer * (radius - 3.0 * scale)],
        Stroke::new(1.5 * scale, pointer_color),
    );
    if automated {
        ui.painter().circle_stroke(
            center,
            radius + 2.0 * scale,
            Stroke::new(1.0 * scale, roles().legend),
        );
    }
    let rect = Rect::from_center_size(center, Vec2::splat(radius * 2.0));
    focus_ring(ui, response, rect, scale);
}

/// A bus's Input and Limiter switches, named "{name} power" and
/// "{name} limiter". Quiet, on, their usual state, is a short label with a
/// lit lamp; off, the exception, gives no light: a hollow lamp and a struck
/// label.
pub(crate) fn bus_switches(
    ui: &mut egui::Ui,
    rects: [Rect; 2],
    look: Look,
    name: &str,
    bus: &mut FxBus,
) {
    let scale = look.scale();
    for (rect, (label, short), key, on, hint) in [
        (
            rects[0],
            ("Input", "In"),
            format!("{name} power"),
            &mut bus.powered,
            "Off stops new sound into the effect; its tail rings out.",
        ),
        (
            rects[1],
            ("Limiter", "Lim"),
            format!("{name} limiter"),
            &mut bus.limiter,
            LIMITER_HINT,
        ),
    ] {
        let response = if look.quiet() {
            lamp_face(ui, rect, &key, short, *on)
        } else {
            strip_bus_switch(ui, rect, label, &key, scale, *on)
        };
        toggle(response, &key, on, hint);
    }
}

/// A return-strip Input or Limiter switch: rests on a quiet key face with an
/// inlaid status dot when on (its default state), and dims/strikes its label
/// when off so an inactive bus stands out without neon slabs across every bus.
fn strip_bus_switch(
    ui: &mut egui::Ui,
    rect: Rect,
    label: &str,
    key: &str,
    scale: f32,
    on: bool,
) -> Response {
    let response = face_lit(ui, rect, key, scale, None, None);
    let offset = hardware_pressed_offset(&response);
    let lamp = Pos2::new(rect.left() + 12.0 * scale, rect.center().y) + offset;
    let label_pos = Pos2::new(rect.left() + 21.0 * scale, rect.center().y) + offset;
    let radius = 2.2 * scale;
    let ink = if theme::hardware() {
        paint_quiet_hardware_dot(ui.painter(), lamp, radius, on);
        if on {
            theme::HARDWARE_LEGEND
        } else {
            theme::HARDWARE_LEGEND_DIM
        }
    } else if on {
        ui.painter().circle_filled(lamp, radius, roles().lamp_on);
        roles().legend
    } else {
        let dim = roles().muted.gamma_multiply(0.75);
        ui.painter()
            .circle_stroke(lamp, radius, Stroke::new(1.0 * scale, dim));
        dim
    };
    let font = if theme::hardware() {
        FontId::new(10.0 * scale, theme::print_family())
    } else {
        FontId::proportional(10.0 * scale)
    };
    let bounds = ui
        .painter()
        .text(label_pos, Align2::LEFT_CENTER, label, font, ink);
    if !on {
        ui.painter().hline(
            (bounds.left() - 1.0 * scale)..=(bounds.right() + 1.0 * scale),
            bounds.center().y,
            Stroke::new(1.0 * scale, ink.gamma_multiply(0.75)),
        );
    }
    response
}

/// An inlaid Studio hardware LED dot without a wide radial halo, keeping
/// default-on utility switches calm while preserving the lime lit-color rule.
fn paint_quiet_hardware_dot(painter: &egui::Painter, center: Pos2, radius: f32, on: bool) {
    painter.circle_filled(center, radius + 0.8, Color32::from_rgb(8, 9, 10));
    if on {
        painter.circle_filled(center, radius, theme::HARDWARE_LIT.gamma_multiply(0.88));
    } else {
        painter.circle_filled(center, radius, Color32::from_rgb(38, 41, 44));
    }
}

/// What a bus's limiter does, for every place that shows its switch.
pub(crate) const LIMITER_HINT: &str =
    "Limits return peaks to -1 dBFS during playback and -1 dBTP in exports.";

/// A quiet bus switch's face: a short label with a lamp, lit while `on`.
/// Off, the exception, gives no light: a hollow lamp and a struck label.
fn lamp_face(ui: &mut egui::Ui, rect: Rect, key: &str, short: &str, on: bool) -> Response {
    let response = face_lit(ui, rect, key, 1.0, None, None);
    let lamp = Pos2::new(rect.left() + 6.0, rect.center().y);
    let label_at = rect.center() + Vec2::new(4.0, 0.0);
    if theme::hardware() {
        paint_hardware_lamp_face(ui, &response, rect, lamp, label_at, short, on);
        return response;
    }
    if on {
        ui.painter().circle_filled(lamp, 2.0, roles().lamp_on);
        text(ui, label_at, short, 10.0, roles().muted);
    } else if !ui.is_enabled() {
        let dim = roles().muted.gamma_multiply(0.55);
        ui.painter()
            .circle_stroke(lamp, 2.0, Stroke::new(1.0_f32, dim));
        text(ui, label_at, short, 10.0, dim);
    } else {
        ui.painter()
            .circle_stroke(lamp, 2.0, Stroke::new(1.0_f32, roles().muted));
        struck_text(ui, label_at, short, 10.0, roles().muted);
    }
    response
}

fn paint_hardware_lamp_face(
    ui: &egui::Ui,
    response: &Response,
    rect: Rect,
    lamp: Pos2,
    label_at: Pos2,
    short: &str,
    on: bool,
) {
    let offset = hardware_pressed_offset(response);
    hardware::key::led(
        ui.painter(),
        lamp + offset,
        2.2,
        hardware::key::Lit::Lime,
        on,
    );
    let ink = hardware_ink(false, ui.is_enabled());
    let at = label_at + offset;
    if on || !ui.is_enabled() {
        hardware::key::label(
            ui,
            Rect::from_center_size(at, rect.size()),
            short,
            10.0,
            ink,
        );
    } else {
        struck_text(ui, at, short, 10.0, ink);
    }
}

/// A switch's checked state, its on/off hint, and its toggle on a click.
fn toggle(response: Response, key: &str, on: &mut bool, hint: &str) -> bool {
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, response.enabled(), *on, key)
    });
    let clicked = response
        .hover_hint(format!("{key}: {}. {hint}", if *on { "on" } else { "off" }))
        .clicked();
    if clicked {
        *on = !*on;
    }
    clicked
}

/// A bus's quiet Solo, "{name} solo": its letter, with its face Accent while
/// on. Returns whether it changed.
pub(crate) fn bus_solo(ui: &mut egui::Ui, rect: Rect, name: &str, on: &mut bool) -> bool {
    let key = format!("{name} solo");
    let (fill, letter) = if *on {
        (Some(roles().accent), roles().ink)
    } else {
        (None, roles().muted)
    };
    let response = face_lit(
        ui,
        rect,
        &key,
        1.0,
        fill,
        (*on).then_some(hardware::key::Lit::Lime),
    );
    if theme::hardware() {
        let color = hardware_ink(*on, ui.is_enabled());
        hardware::key::label(
            ui,
            rect.translate(hardware_pressed_offset(&response)),
            TrackSwitch::Solo.letter(),
            11.0,
            color,
        );
    } else {
        text(ui, rect.center(), TrackSwitch::Solo.letter(), 11.0, letter);
    }
    toggle(
        response,
        &key,
        on,
        "While any FX return is soloed, only soloed returns sound during playback.",
    )
}

/// "Edit {name}": shows the bus on the FX returns board. Returns whether it
/// was pressed.
pub(super) fn edit_button(ui: &mut egui::Ui, rect: Rect, scale: f32, name: &str) -> bool {
    button(ui, rect, "Edit", &format!("Edit {name}"), scale, None)
        .hover_hint(format!(
            "Show {name} on the FX returns board, with all its controls."
        ))
        .clicked()
}

/// "Master bypass": skips the master pedalboard. Outside Studio hardware, a
/// lamp bar over its label shows that it latches; on bypass the whole face fills
/// amber. In Studio hardware it lights the frosted key amber.
pub(super) fn bypass_button(ui: &mut egui::Ui, rect: Rect, scale: f32, bypass: &mut bool) -> bool {
    let response = face_lit(
        ui,
        rect,
        "Master bypass",
        scale,
        bypass.then(|| roles().strip_lit),
        (*bypass).then_some(hardware::key::Lit::Amber),
    );
    let offset = hardware_pressed_offset(&response);
    if theme::hardware() {
        hardware::key::label(
            ui,
            rect.translate(offset),
            "Bypass",
            10.0 * scale,
            hardware_ink(*bypass, ui.is_enabled()),
        );
    } else {
        paint_lamp_and_label(
            ui,
            rect,
            LampLabel {
                scale,
                offset,
                text: "Bypass",
                size: 10.0 * scale,
                lamp: bypass.then_some(roles().ink),
                ink: if *bypass { roles().ink } else { roles().legend },
            },
        );
    }
    toggle(
        response,
        "Master bypass",
        bypass,
        "Bypass skips the master pedalboard, trim included, for playback and export, so you can \
         master the exported mix elsewhere. The pedals keep their settings. Mastering's Bypass \
         all is the same switch.",
    )
}

/// "Reset {name} gain to unity". Returns whether it was pressed.
pub(super) fn unity_button(ui: &mut egui::Ui, rect: Rect, scale: f32, name: &str) -> bool {
    let key = format!("Reset {name} gain to unity");
    let response = if theme::hardware() {
        button(ui, rect, "U", &key, scale, None)
    } else {
        utility_button(ui, rect, "Unity", &key, scale)
    };
    response
        .hover_hint("Set gain to 0.0 dB (unity). Polarity stays unchanged.")
        .clicked()
}

/// "Center {name} pan". Returns whether it was pressed.
pub(super) fn center_button(ui: &mut egui::Ui, rect: Rect, scale: f32, name: &str) -> bool {
    let key = format!("Center {name} pan");
    let response = if theme::hardware() {
        button(ui, rect, "C", &key, scale, None)
    } else {
        utility_button(ui, rect, "Center", &key, scale)
    };
    response
        .hover_hint("Reset pan to center. Output routing stays unchanged.")
        .clicked()
}

/// A quiet tonal utility pill (`Unity`, `Center`) on Aero and Vintage strips:
/// recesses gently into the strip surface instead of punching a dark block.
fn utility_button(ui: &mut egui::Ui, rect: Rect, label: &str, name: &str, scale: f32) -> Response {
    let response = ui.interact(rect, ui.id().with(name), Sense::click());
    let shade = if response.hovered() { 0.24 } else { 0.14 };
    let fill = roles().strip.lerp_to_gamma(roles().strip_slot, shade);
    let edge = if response.has_focus() {
        roles().strip_lit
    } else {
        roles().strip_edge.gamma_multiply(0.8)
    };
    ui.painter().rect_filled(rect, 2.0, fill);
    ui.painter().rect_stroke(
        rect,
        2.0,
        Stroke::new(1.0 * scale, edge),
        egui::StrokeKind::Inside,
    );
    focus_ring(ui, &response, rect, scale);
    text(ui, rect.center(), label, 9.5 * scale, roles().strip_text);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, response.enabled(), name)
    });
    response
}

fn paint_pan_slider(ui: &egui::Ui, response: &Response, scale: f32, pan: f32) {
    let inset = controls::horizontal_slider_inset(ui, response.rect.height());
    let left = response.rect.left() + inset;
    let right = response.rect.right() - inset;
    let fraction = ((pan + 1.0) / 2.0).clamp(0.0, 1.0);
    let cap = Pos2::new(egui::lerp(left..=right, fraction), response.rect.center().y);
    if theme::hardware() {
        hardware::fader::horizontal_slot(ui.painter(), left, right, cap.y, scale);
        hardware::fader::pan_ticks(ui.painter(), left, right, cap.y + 6.0 * scale, scale);
        hardware::fader::paint_slider_cap(ui.painter(), cap, scale, response.enabled());
        hardware::fader::paint_slider_focus(
            ui.painter(),
            cap,
            scale,
            false,
            response.enabled() && response.hovered(),
        );
        return;
    }
    let painter = ui.painter();
    let slot = Rect::from_min_max(
        Pos2::new(left - 3.0 * scale, cap.y - 2.0 * scale),
        Pos2::new(right + 3.0 * scale, cap.y + 2.0 * scale),
    );
    painter.rect_filled(slot, 2.0 * scale, roles().strip_slot);
    let mid_x = (left + right) * 0.5;
    painter.vline(
        mid_x,
        (cap.y - 4.0 * scale)..=(cap.y + 4.0 * scale),
        Stroke::new(1.0 * scale, strip_muted().gamma_multiply(0.60)),
    );
    let cap_rect = Rect::from_center_size(cap, Vec2::new(8.0, 13.0) * scale);
    painter.rect_filled(
        cap_rect.translate(Vec2::new(0.0, 1.0 * scale)),
        2.0 * scale,
        Color32::from_black_alpha(64),
    );
    let cap_fill = if response.hovered() || response.dragged() {
        roles().cap.lerp_to_gamma(Color32::WHITE, 0.14)
    } else {
        roles().cap
    };
    painter.rect_filled(cap_rect, 2.0 * scale, cap_fill);
    painter.rect_stroke(
        cap_rect,
        2.0 * scale,
        Stroke::new(0.8 * scale, roles().strip_slot.gamma_multiply(0.8)),
        egui::StrokeKind::Inside,
    );
    painter.vline(
        cap.x,
        (cap_rect.top() + 2.5 * scale)..=(cap_rect.bottom() - 2.5 * scale),
        Stroke::new(1.2 * scale, roles().ink),
    );
}

/// A track's pan in `rect`: "{name} pan". The rail is a slim dark slot with a
/// clean solid cap handle. Returns whether it changed.
pub(in super::super) fn pan_slider(
    ui: &mut egui::Ui,
    rect: Rect,
    scale: f32,
    name: &str,
    pan: &mut f32,
    automated: bool,
) -> bool {
    let roles = roles();
    let mut changed = false;
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.spacing_mut().slider_width = rect.width();
        ui.spacing_mut().interact_size.y = 16.0 * scale;
        hardware::fader::hide_slider_visuals(ui);
        let response = pan_control(ui, name, pan, automated);
        changed = response.changed();
        paint_pan_slider(ui, &response, scale, *pan);
        // The send knob's ring, so an automated pan reads the same way.
        if automated {
            ui.painter().rect_stroke(
                rect.expand(2.0 * scale),
                3.0,
                Stroke::new(1.0 * scale, roles.legend),
                egui::StrokeKind::Outside,
            );
        }
        focus_ring(ui, &response, rect, scale);
    });
    changed
}

/// "{name} EQ", lit while `on`: opens the channel EQ window. Returns whether it
/// was pressed.
pub(super) fn eq_button(ui: &mut egui::Ui, rect: Rect, scale: f32, name: &str, on: bool) -> bool {
    let eq_name = format!("{name} EQ");
    let response = button(
        ui,
        rect,
        "EQ",
        &eq_name,
        scale,
        on.then_some((roles().strip_lit, hardware::key::Lit::Lime)),
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, response.enabled(), on, &eq_name)
    });
    response
        .hover_hint(format!(
            "{name} channel processing: {}. Open the channel strip: the EQ cuts, shelves, \
             and two peaks; the drive, which adds harmonics; the compressor, stereo width, and \
             bass mono, before the track's automation and fader; the Filter lane resonance and \
             slope; and the ducker, which lowers the track while another track sounds.",
            if on { "on" } else { "off" }
        ))
        .clicked()
}

/// "{name} polarity invert": a slashed circle on a face that lights amber while
/// inverted. Returns whether it changed.
pub(super) fn polarity_button(
    ui: &mut egui::Ui,
    rect: Rect,
    scale: f32,
    name: &str,
    inverted: &mut bool,
) -> bool {
    let key = format!("{name} polarity invert");
    let response = face_lit(
        ui,
        rect,
        &key,
        scale,
        (*inverted).then(|| roles().strip_lit),
        (*inverted).then_some(hardware::key::Lit::Amber),
    );
    let offset = hardware_pressed_offset(&response);
    let color = if theme::hardware() {
        hardware_ink(*inverted, ui.is_enabled())
    } else if *inverted {
        roles().ink
    } else {
        roles().legend
    };
    polarity_glyph(ui, rect.translate(offset), scale, color);
    polarity_response(response, name, &key, inverted)
}

/// The strip's 6-point slashed circle.
fn polarity_glyph(ui: &egui::Ui, rect: Rect, scale: f32, color: Color32) {
    let center = rect.center();
    let radius = (rect.height() / 2.0 - 2.0).min(6.0 * scale);
    let unit = radius / 6.0;
    let stroke = Stroke::new(1.5 * scale, color);
    ui.painter().circle_stroke(center, radius, stroke);
    ui.painter().line_segment(
        [
            center + Vec2::new(-5.0, 7.0) * unit,
            center + Vec2::new(5.0, -7.0) * unit,
        ],
        stroke,
    );
}

/// The polarity switch's name, state, hint, and toggle.
fn polarity_response(response: Response, name: &str, key: &str, inverted: &mut bool) -> bool {
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Checkbox,
            response.enabled(),
            *inverted,
            key,
        )
    });
    let clicked = response
        .hover_hint(format!(
            "{name} polarity: {}. Invert the sign of both output channels without changing \
             gain or pan. Negative dB values only reduce level.",
            if *inverted { "inverted" } else { "normal" }
        ))
        .clicked();
    if clicked {
        *inverted = !*inverted;
    }
    clicked
}

pub(super) fn text(ui: &egui::Ui, pos: Pos2, value: &str, size: f32, color: Color32) {
    ui.painter().text(
        pos,
        Align2::CENTER_CENTER,
        value,
        FontId::proportional(size),
        color,
    );
}

pub(super) fn button(
    ui: &mut egui::Ui,
    rect: Rect,
    label: &str,
    name: &str,
    scale: f32,
    lit: Option<(Color32, hardware::key::Lit)>,
) -> Response {
    let (flat_lit, hw_lit) = lit.unzip();
    let response = face_lit(ui, rect, name, scale, flat_lit, hw_lit);
    if theme::hardware() {
        let color = hardware_ink(hw_lit.is_some(), ui.is_enabled());
        hardware::key::label(
            ui,
            rect.translate(hardware_pressed_offset(&response)),
            label,
            10.0 * scale,
            color,
        );
    } else {
        text(
            ui,
            rect.center(),
            label,
            10.0 * scale,
            if flat_lit.is_some() {
                roles().ink
            } else {
                roles().legend
            },
        );
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, response.enabled(), name)
    });
    response
}

fn hardware_pressed_offset(response: &Response) -> Vec2 {
    if theme::hardware() && response.enabled() && response.is_pointer_button_down_on() {
        Vec2::Y
    } else {
        Vec2::ZERO
    }
}

fn hardware_ink(lit: bool, enabled: bool) -> Color32 {
    if lit {
        theme::HARDWARE_KEY_INK
    } else if enabled {
        theme::HARDWARE_LEGEND
    } else {
        theme::HARDWARE_LEGEND_DIM
    }
}

fn paint_hardware_face(
    painter: &egui::Painter,
    response: &Response,
    rect: Rect,
    scale: f32,
    lit: Option<hardware::key::Lit>,
) {
    let radius = (if rect.height() <= 16.0 { 2.0 } else { 3.0 }) * scale;
    hardware::key::paint(
        painter,
        &hardware::key::Key {
            rect,
            radius,
            lit,
            hovered: response.hovered(),
            pressed: response.is_pointer_button_down_on(),
            focused: response.has_focus(),
            enabled: response.enabled(),
            id: response.id,
        },
    );
}

/// A strip button's face, named `name`: in hardware mode `hw_lit` backlights it;
/// elsewhere `flat_lit` fills it, else it rests dark and lifts on hover.
fn face_lit(
    ui: &mut egui::Ui,
    rect: Rect,
    name: &str,
    scale: f32,
    flat_lit: Option<Color32>,
    hw_lit: Option<hardware::key::Lit>,
) -> Response {
    let response = ui.interact(rect, ui.id().with(name), Sense::click());
    if theme::hardware() {
        paint_hardware_face(ui.painter(), &response, rect, scale, hw_lit);
        return response;
    }
    let fill = flat_lit.unwrap_or(if response.hovered() {
        roles().raised
    } else {
        roles().strip_face
    });
    let resting_edge = if flat_lit.is_some() {
        roles().strip_slot.gamma_multiply(0.70)
    } else {
        roles().strip_edge.gamma_multiply(0.45)
    };
    ui.painter().rect_filled(rect, 2.0, fill);
    ui.painter().rect_stroke(
        rect,
        2.0,
        Stroke::new(
            1.0 * scale,
            if response.has_focus() {
                roles().strip_lit
            } else {
                resting_edge
            },
        ),
        egui::StrokeKind::Inside,
    );
    focus_ring(ui, &response, rect, scale);
    response
}

/// Amber is illegible on Vintage's ivory, so each theme names the ring color
/// that reads on its strips; amber remains the inner edge on dark faces.
pub(super) fn focus_ring(ui: &egui::Ui, response: &Response, rect: Rect, scale: f32) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(1.0 * scale),
            3.0,
            Stroke::new(2.0 * scale, roles().strip_focus),
            egui::StrokeKind::Outside,
        );
    }
}

/// "{name} {switch}": Mute, Solo, or an output. A lamp bar over the letter
/// lights while on. Returns whether it changed.
pub(super) fn switch_button(
    ui: &mut egui::Ui,
    rect: Rect,
    scale: f32,
    name: &str,
    switch: TrackSwitch,
    enabled: &mut bool,
) -> bool {
    let label = format!("{name} {}", switch.name());
    let response = strip_switch(ui, rect, scale, &label, switch, *enabled);
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Checkbox,
            response.enabled(),
            *enabled,
            &label,
        )
    });
    let clicked = response
        .hover_hint(switch_hint(&label, switch, *enabled))
        .clicked();
    if clicked {
        *enabled = !*enabled;
    }
    clicked
}

struct LampLabel<'a> {
    scale: f32,
    offset: Vec2,
    text: &'a str,
    size: f32,
    lamp: Option<Color32>,
    ink: Color32,
}

/// Paint a strip key's top lamp bar and centered label below it.
fn paint_lamp_and_label(ui: &egui::Ui, rect: Rect, spec: LampLabel<'_>) {
    if let Some(lamp) = spec.lamp {
        ui.painter().rect_filled(
            Rect::from_center_size(
                rect.center_top() + Vec2::new(0.0, 5.0) * spec.scale + spec.offset,
                Vec2::new(12.0, 2.0) * spec.scale,
            ),
            1.0,
            lamp,
        );
    }
    let center = rect.center() + Vec2::new(0.0, 3.0) * spec.scale + spec.offset;
    text(ui, center, spec.text, spec.size, spec.ink);
}

/// Indicator bar and letter ink for a non-hardware strip switch.
fn flat_switch_colors(
    switch: TrackSwitch,
    enabled: bool,
    routing: bool,
) -> (Option<Color32>, Color32) {
    if !enabled {
        return (None, roles().muted);
    }
    if routing {
        let lamp = roles().accent.lerp_to_gamma(roles().strip_face, 0.35);
        return (Some(lamp), roles().legend);
    }
    let color = if switch == TrackSwitch::Mute {
        roles().lamp_warn
    } else {
        roles().accent
    };
    (Some(color), color)
}

/// A strip's switch face. Mute and Solo are exception switches: full backlit
/// keys in Studio hardware (amber/lime) and vivid lamp+letter elsewhere.
/// L and R are default-on stereo routing switches: quiet indicator bar on a
/// resting dark key so active Mute/Solo/EQ stand out immediately.
fn strip_switch(
    ui: &mut egui::Ui,
    rect: Rect,
    scale: f32,
    label: &str,
    switch: TrackSwitch,
    enabled: bool,
) -> Response {
    let routing = matches!(switch, TrackSwitch::Left | TrackSwitch::Right);
    let lit = (enabled && !routing).then_some(if switch == TrackSwitch::Mute {
        hardware::key::Lit::Amber
    } else {
        hardware::key::Lit::Lime
    });
    let response = face_lit(ui, rect, label, scale, None, lit);
    let offset = hardware_pressed_offset(&response);
    if theme::hardware() {
        paint_hardware_strip_switch(ui, rect, scale, offset, switch, enabled, routing);
        return response;
    }
    let (lamp, ink) = flat_switch_colors(switch, enabled, routing);
    paint_lamp_and_label(
        ui,
        rect,
        LampLabel {
            scale,
            offset,
            text: switch.letter(),
            size: 11.0 * scale,
            lamp,
            ink,
        },
    );
    response
}

fn paint_hardware_strip_switch(
    ui: &egui::Ui,
    rect: Rect,
    scale: f32,
    offset: Vec2,
    switch: TrackSwitch,
    enabled: bool,
    routing: bool,
) {
    if !routing {
        hardware::key::label(
            ui,
            rect.translate(offset),
            switch.letter(),
            10.5 * scale,
            hardware_ink(enabled, ui.is_enabled()),
        );
        return;
    }
    let ink = if enabled {
        ui.painter().rect_filled(
            Rect::from_center_size(
                rect.center_top() + Vec2::new(0.0, 3.5) * scale + offset,
                Vec2::new(10.0, 1.8) * scale,
            ),
            0.9 * scale,
            theme::HARDWARE_LIT.gamma_multiply(0.84),
        );
        theme::HARDWARE_LEGEND
    } else {
        theme::HARDWARE_LEGEND_DIM
    };
    hardware::key::label(
        ui,
        rect.translate(Vec2::new(0.0, 2.0) * scale + offset),
        switch.letter(),
        9.5 * scale,
        ink,
    );
}

/// `text` with a line through it, for a switch that is off.
fn struck_text(ui: &egui::Ui, pos: Pos2, value: &str, size: f32, color: Color32) {
    let bounds = ui.painter().text(
        pos,
        Align2::CENTER_CENTER,
        value,
        FontId::proportional(size),
        color,
    );
    let y = bounds.center().y;
    ui.painter().hline(
        (bounds.left() - 2.0)..=(bounds.right() + 2.0),
        y,
        Stroke::new(1.0_f32, color),
    );
}
