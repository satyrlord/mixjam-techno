use super::super::*;
use super::*;

#[derive(Clone, Copy)]
pub(crate) struct BaySkin {
    pub(super) motif: super::super::master::MotifSpec,
    pub(super) accent: Color32,
    pub(super) active: bool,
    pub(super) bypassed: bool,
    pub(super) seed: u64,
}

impl BaySkin {
    pub(super) fn status_tag(self) -> Option<&'static str> {
        if self.bypassed {
            Some("BYPASSED")
        } else if !self.active {
            Some("INACTIVE")
        } else {
            None
        }
    }

    pub(super) fn scope_state(self) -> ScopeState<'static> {
        ScopeState {
            active: self.active,
            status: self.status_tag(),
            accent: self.accent,
            surface: ScopeSurface::Recessed,
        }
    }
}

pub(crate) fn bus_bypassed(bus: &FxBus) -> bool {
    match &bus.module {
        Module::EchoformDelay(d) => d.bypass,
        Module::AetherformReverb(r) => r.bypass,
        Module::EmberformDrive(d) => d.bypass,
        Module::Empty => false,
    }
}

pub(crate) fn clear_legacy_bypass(module: &mut Module) {
    match module {
        Module::EchoformDelay(d) => d.bypass = false,
        Module::AetherformReverb(r) => r.bypass = false,
        Module::EmberformDrive(d) => d.bypass = false,
        Module::Empty => {}
    }
}

pub(crate) fn bus_skin_active(bus: &FxBus) -> bool {
    bus.powered && !bus.module.is_empty() && !bus_bypassed(bus)
}

pub(crate) fn bus_short_module(module: &Module) -> &'static str {
    match module {
        Module::Empty => "Empty",
        Module::EchoformDelay(_) => "Delay",
        Module::AetherformReverb(_) => "Reverb",
        Module::EmberformDrive(_) => "Drive",
    }
}

pub(crate) fn draw_badge(
    p: &egui::Painter,
    right_x: f32,
    cy: f32,
    tag: &str,
    height: f32,
    ink: (Color32, Color32),
) {
    let w = if tag.len() == 1 { 13.0 } else { 22.0 };
    let badge_rect = Rect::from_center_size(Pos2::new(right_x - w * 0.5, cy), Vec2::new(w, height));
    let (bg, fg) = ink;
    p.rect_filled(badge_rect, 2.5, bg);
    p.text(
        badge_rect.center(),
        Align2::CENTER_CENTER,
        tag,
        FontId::proportional(8.0),
        fg,
    );
}

pub(crate) fn paint_tab_status(
    p: &egui::Painter,
    rect: Rect,
    bus: &FxBus,
    trim: Color32,
    active: bool,
    solo: bool,
) {
    let cy = rect.center().y + 1.0;
    if !bus.module.is_empty() {
        let dot = Pos2::new(rect.left() + 9.0, cy);
        if active {
            p.circle_filled(dot, 2.4, trim);
        } else {
            p.circle_stroke(
                dot,
                2.2,
                Stroke::new(1.0_f32, roles().legend.gamma_multiply(0.55)),
            );
        }
    }
    let r = roles();
    paint_tab_badges(
        p,
        rect,
        cy,
        bus,
        solo,
        (r.ink, r.legend.gamma_multiply(0.76)),
        (r.lamp_warn, r.ink),
    );
}

pub(crate) fn tab_state_summary(bus: &FxBus, active: bool, solo: bool) -> String {
    let state = if bus.module.is_empty() {
        "empty"
    } else if active {
        "active"
    } else if bus_bypassed(bus) {
        "bypassed"
    } else {
        "off"
    };
    if solo && bus.is_active() {
        format!("{state}, solo")
    } else {
        state.to_owned()
    }
}

pub(crate) fn paint_tab_dot_on_lit(p: &egui::Painter, dot: Pos2, active: bool, ink: Color32) {
    if active {
        p.circle_filled(dot, 2.4, ink);
    } else {
        p.circle_stroke(dot, 2.2, Stroke::new(1.0_f32, ink.gamma_multiply(0.6)));
    }
}

pub(crate) fn paint_tab_badges(
    p: &egui::Painter,
    face: Rect,
    cy: f32,
    bus: &FxBus,
    solo: bool,
    bypass_ink: (Color32, Color32),
    solo_ink: (Color32, Color32),
) {
    let bypassed = bus_bypassed(bus);
    let solo = solo && bus.is_active();
    // Keep two badges between the top stripe and the bottom border.
    let (height, shift) = if bypassed && solo {
        (10.0, 5.5)
    } else {
        (12.0, 0.0)
    };
    let right = face.right() - 4.0;
    if bypassed {
        draw_badge(p, right, cy - shift, "BYP", height, bypass_ink);
    }
    if solo {
        draw_badge(p, right, cy + shift, "S", height, solo_ink);
    }
}

pub(crate) fn paint_hardware_bus_tab(
    ui: &mut egui::Ui,
    resp: &Response,
    bus_index: usize,
    bus: &FxBus,
    selected: bool,
    solo: bool,
) {
    let active = bus_skin_active(bus);
    let lit = selected.then_some(hardware::key::Lit::Lime);
    let painted = hardware::key::paint_control(ui.painter(), resp.rect.shrink(1.0), resp, lit);
    let p = ui.painter();
    let cy = painted.face.center().y;
    if !bus.module.is_empty() {
        let dot = Pos2::new(resp.rect.left() + 10.0, cy);
        if selected {
            paint_tab_dot_on_lit(p, dot, active, painted.ink);
        } else {
            hardware::key::led(p, dot, 2.2, hardware::key::Lit::Lime, active);
        }
    }
    let solo_ink = if selected {
        (theme::HARDWARE_KEY_INK, theme::HARDWARE_LIT)
    } else {
        (theme::HARDWARE_LIT, theme::HARDWARE_KEY_INK)
    };
    paint_tab_badges(
        p,
        painted.face,
        cy,
        bus,
        solo,
        (theme::HARDWARE_AMBER, theme::HARDWARE_KEY_INK),
        solo_ink,
    );
    let (text_x, align) = if bus.module.is_empty() {
        (painted.face.center().x, Align2::CENTER_CENTER)
    } else {
        (resp.rect.left() + 16.5, Align2::LEFT_CENTER)
    };
    p.text(
        Pos2::new(text_x, cy),
        align,
        format!("FX {} · {}", bus_index + 1, bus_short_module(&bus.module)),
        FontId::new(10.5, theme::print_family()),
        painted.ink,
    );
}

pub(crate) fn paint_flat_or_theme_bus_tab(
    ui: &mut egui::Ui,
    resp: &Response,
    rect: Rect,
    bus_index: usize,
    bus: &FxBus,
    selected: bool,
    solo: bool,
) {
    let (motif, _) = fx_motif(&bus.module);
    let active = bus_skin_active(bus);
    let ([face, _], trim) = motif.deep_zones(active);
    let p = ui.painter();
    p.rect_filled(rect, 4.0, face);
    let stripe = if active {
        trim
    } else {
        trim.gamma_multiply(0.28)
    };
    p.rect_filled(
        Rect::from_min_size(
            rect.min + Vec2::new(2.0, 1.5),
            Vec2::new(rect.width() - 4.0, 2.5),
        ),
        1.0,
        stripe,
    );
    if resp.hovered() {
        p.rect_filled(rect, 4.0, Color32::from_white_alpha(20));
    }
    let (border_w, border_c) = if selected {
        (1.8_f32, roles().legend)
    } else {
        (1.0_f32, roles().ink.gamma_multiply(0.65))
    };
    p.rect_stroke(
        rect,
        4.0,
        Stroke::new(border_w, border_c),
        egui::StrokeKind::Inside,
    );
    if resp.has_focus() {
        p.rect_stroke(
            rect.expand(1.0),
            4.5,
            Stroke::new(1.5_f32, controls::focus_color(ui)),
            egui::StrokeKind::Outside,
        );
    }
    paint_tab_status(p, rect, bus, trim, active, solo);
    let (text_x, align) = if bus.module.is_empty() {
        (rect.center().x, Align2::CENTER_CENTER)
    } else {
        (rect.left() + 15.0, Align2::LEFT_CENTER)
    };
    p.text(
        Pos2::new(text_x, rect.center().y + 1.0),
        align,
        format!("FX {} · {}", bus_index + 1, bus_short_module(&bus.module)),
        FontId::proportional(10.5),
        roles().legend,
    );
}

pub(crate) fn bus_tab_chip(
    ui: &mut egui::Ui,
    bus_index: usize,
    bus: &FxBus,
    selected: bool,
    solo: bool,
) -> Response {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(116.0, TABS_H), Sense::hover());
    let name = format!("{PREFIX} bus {}", bus_index + 1);
    let resp = ui.interact(
        rect,
        ui.id().with(("fx-deep-tab", bus_index)),
        Sense::click(),
    );
    let active = bus_skin_active(bus);
    if theme::hardware() {
        paint_hardware_bus_tab(ui, &resp, bus_index, bus, selected, solo);
    } else {
        paint_flat_or_theme_bus_tab(ui, &resp, rect, bus_index, bus, selected, solo);
    }
    let summary = tab_state_summary(bus, active, solo);
    named(&resp, egui::WidgetType::Button, &name);
    resp.ctx.accesskit_node_builder(resp.id, |node| {
        node.set_selected(selected);
        node.set_value(format!("{}, {summary}", bus_short_module(&bus.module)));
    });
    resp.hover_hint(format!(
        "Switch FX deep edit to FX {} ({}, {summary}). Alt+{} jumps here.",
        bus_index + 1,
        bus_short_module(&bus.module),
        bus_index + 1
    ))
}

pub(crate) fn tab_arrow_step(resp: &Response, index: usize) -> Option<usize> {
    if !resp.has_focus() {
        return None;
    }
    resp.ctx.input_mut(|input| {
        if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) {
            Some((index + BUSES - 1) % BUSES)
        } else if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) {
            Some((index + 1) % BUSES)
        } else {
            None
        }
    })
}

pub(crate) fn tail_status_label_and_hint(
    bus: &FxBus,
    reading: FxBusMeterReading,
) -> (&'static str, &'static str, bool) {
    if !bus.module.has_tail() {
        (
            "No tail",
            "This effect has no ringing feedback tail.",
            false,
        )
    } else if reading.tail_active {
        (
            "Tail: Active",
            "Delay or reverb tail is currently ringing out.",
            true,
        )
    } else {
        (
            "Tail: Idle",
            "No ringing delay or reverb tail is active.",
            false,
        )
    }
}

pub(crate) fn tail_status_access(ui: &egui::Ui, tail_rect: Rect, text: &str, hint: &str) {
    let resp = ui.interact(tail_rect, ui.id().with("fx-deep-tail-pill"), Sense::hover());
    named(&resp, egui::WidgetType::Label, "Deep edit tail status");
    resp.ctx.accesskit_node_builder(resp.id, |node| {
        node.set_label("Deep edit tail status");
        node.set_value(text);
    });
    resp.hover_hint(hint);
}

pub(crate) fn tail_status_pill(ui: &mut egui::Ui, bus: &FxBus, reading: FxBusMeterReading) {
    let tail_rect = ui
        .allocate_exact_size(Vec2::new(92.0, TABS_H), Sense::hover())
        .0;
    controls::well(ui, tail_rect);
    let (text, hint, lit) = tail_status_label_and_hint(bus, reading);
    let (dot_color, text_color) = if !bus.module.has_tail() {
        (roles().lamp_off, roles().legend.gamma_multiply(0.6))
    } else if lit {
        (roles().lamp_on, roles().legend)
    } else {
        (roles().lamp_off, roles().legend.gamma_multiply(0.82))
    };
    ui.painter().circle_filled(
        Pos2::new(tail_rect.left() + 10.0, tail_rect.center().y),
        2.6,
        dot_color,
    );
    ui.painter().text(
        Pos2::new(tail_rect.left() + 17.0, tail_rect.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(10.5),
        text_color,
    );
    tail_status_access(ui, tail_rect, text, hint);
}

pub(crate) fn paint_hardware_tail_status(
    ui: &mut egui::Ui,
    tail_rect: Rect,
    bus: &FxBus,
    reading: FxBusMeterReading,
) {
    let (text, hint, lit) = tail_status_label_and_hint(bus, reading);
    hardware::key::led(
        ui.painter(),
        Pos2::new(tail_rect.left() + 9.0, tail_rect.center().y),
        2.2,
        hardware::key::Lit::Lime,
        lit,
    );
    let text_color = if lit {
        theme::HARDWARE_VALUE
    } else {
        theme::HARDWARE_LEGEND_DIM
    };
    ui.painter().text(
        Pos2::new(tail_rect.left() + 17.0, tail_rect.center().y),
        Align2::LEFT_CENTER,
        text,
        controls::value_font(10.0),
        text_color,
    );
    tail_status_access(ui, tail_rect, text, hint);
}

pub(crate) fn bus_tabs(
    ui: &mut egui::Ui,
    bus_index: &mut usize,
    buses: &[FxBus; BUSES],
    meters: &[FxBusMeterReading; BUSES],
    ducks: [bool; BUSES],
    solos: [bool; BUSES],
) {
    let mut focus_target: Option<usize> = None;
    let mut tab_ids = [egui::Id::NULL; BUSES];
    ui.horizontal(|ui| {
        for (i, bus) in buses.iter().enumerate() {
            let resp = bus_tab_chip(ui, i, bus, i == *bus_index, solos[i]);
            tab_ids[i] = resp.id;
            if let Some(next) = tab_arrow_step(&resp, i) {
                *bus_index = next;
                focus_target = Some(next);
            }
            if resp.clicked() {
                *bus_index = i;
            }
        }
        let m = meters[*bus_index];
        if theme::hardware() {
            let div = ui
                .allocate_exact_size(Vec2::new(6.0, TABS_H), Sense::hover())
                .0;
            hardware::panel::groove_v(
                ui.painter(),
                div.center().x,
                (div.top() + 3.0)..=(div.bottom() - 3.0),
            );
            let shared = ui
                .allocate_exact_size(Vec2::new(248.0, TABS_H), Sense::hover())
                .0;
            let meter_rect = Rect::from_min_size(shared.min, Vec2::new(144.0, TABS_H));
            let tail_rect = Rect::from_min_size(
                Pos2::new(meter_rect.right() + 8.0, shared.top()),
                Vec2::new(96.0, TABS_H),
            );
            let radius = hardware::display::WELL_RADIUS;
            hardware::display::recess(ui.painter(), shared, radius);
            ui.painter().vline(
                meter_rect.right() + 4.0,
                (shared.top() + 4.0)..=(shared.bottom() - 4.0),
                Stroke::new(1.0_f32, Color32::from_white_alpha(26)),
            );
            meter_bar_in_display(
                ui,
                meter_rect,
                "Deep edit return meters",
                m,
                ducks[*bus_index],
            );
            paint_hardware_tail_status(ui, tail_rect, &buses[*bus_index], m);
            hardware::display::glass(ui, shared, radius);
        } else {
            ui.separator();
            let meter_rect = ui
                .allocate_exact_size(Vec2::new(148.0, TABS_H), Sense::hover())
                .0;
            meter_bar_no_tail_dot(
                ui,
                meter_rect,
                "Deep edit return meters",
                m,
                ducks[*bus_index],
            );
            tail_status_pill(ui, &buses[*bus_index], m);
        }
    });
    if let Some(target) = focus_target {
        // The tab row took the arrow, so egui must not move focus again.
        ui.ctx().memory_mut(|m| {
            m.request_focus(tab_ids[target]);
            m.move_focus(egui::FocusDirection::None);
        });
    }
}
