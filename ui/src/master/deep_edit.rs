//! Floating Mastering Deep Edit window with the signal-order ribbon, pedal
//! controls, saturation curves, and master meter readings.
use super::*;

use mixjam_techno::application::LimiterStyle;

pub(in super::super) const DEEP_EDIT_TITLE: &str = "Mastering deep edit";
/// The workspace inside the window's inset. The window takes its size.
const WORKSPACE: Vec2 = Vec2::new(744.0, 432.0);
/// The height of one compact dial group, from the knob's top to the label's
/// foot, with the knob centre 24 points and the label 77 points below its top.
const DEEP_DIAL_H: f32 = 86.0;
const GR_HISTORY_LEN: usize = 96;
/// Seconds between two points of a gain-reduction history.
const GR_HISTORY_STEP: f64 = 0.06;

pub(in super::super) struct DeepEditOutcome {
    pub(in super::super) chain: Option<MasterChain>,
    pub(in super::super) help: bool,
    pub(in super::super) discrete: bool,
}

pub(in super::super) fn show_deep_edit(
    ctx: &egui::Context,
    open: &mut bool,
    active: &mut PedalKind,
    chain: &MasterChain,
    metering: &Metering,
    generation: u64,
) -> DeepEditOutcome {
    if metering.playing {
        ctx.request_repaint_after(metering.repaint_delay());
    }
    let mut draft = *chain;
    let mut help = false;
    let mut discrete = false;
    let mut bounds = ctx.viewport_rect().shrink(12.0);
    bounds.min.y = bounds.min.y.max(68.0);
    dialog::window(DEEP_EDIT_TITLE)
        .open(open)
        .help(&mut help)
        .hardware()
        .palette(controls::Palette::Indigo)
        .default_width(WORKSPACE.x + 36.0)
        .default_height(WORKSPACE.y + 12.0)
        .fixed()
        .constrain_to(bounds)
        .show(ctx, |ui| {
            // The window takes the extent of the painted controls.
            let (full, _) = ui.allocate_exact_size(WORKSPACE, Sense::hover());
            controls::panel(ui, full);
            let inner = full.shrink(10.0);
            let mut child =
                ui.new_child(egui::UiBuilder::new().id_salt(generation).max_rect(inner));
            discrete = workspace(&mut child, inner, active, &mut draft, metering);
        });
    DeepEditOutcome {
        chain: (draft != *chain).then_some(draft),
        help,
        discrete,
    }
}

fn step_pedal_key(ui: &egui::Ui, active: &mut PedalKind, chain: &MasterChain) {
    let idx = chain.order.iter().position(|k| *k == *active).unwrap_or(0);
    let alt = egui::Modifiers::ALT;
    let delta = ui.input_mut(|input| {
        if input.consume_key(alt, egui::Key::ArrowLeft) {
            -1_isize
        } else if input.consume_key(alt, egui::Key::ArrowRight) {
            1_isize
        } else {
            0
        }
    });
    if delta != 0 {
        let next = (idx as isize + delta).rem_euclid(chain.order.len() as isize) as usize;
        *active = chain.order[next];
    }
}

fn workspace(
    ui: &mut egui::Ui,
    rect: Rect,
    active: &mut PedalKind,
    chain: &mut MasterChain,
    metering: &Metering,
) -> bool {
    step_pedal_key(ui, active, chain);
    let header = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 30.0));
    let discrete = header_bar(ui, *active, chain, header);
    let ribbon = Rect::from_min_size(
        rect.min + Vec2::new(0.0, 34.0),
        Vec2::new(rect.width(), 28.0),
    );
    chain_ribbon(ui, ribbon, active, chain);

    let top = ribbon.bottom() + 8.0;
    let left_w = (rect.width() - 270.0).clamp(400.0, 476.0);
    let mut bay = Rect::from_min_max(
        Pos2::new(rect.left(), top),
        Pos2::new(rect.left() + left_w, rect.bottom()),
    );
    if has_deep_scope(*active) {
        let two_rows = *active == PedalKind::BusCompressor || *active == PedalKind::BoosterEq;
        let scope_h = if two_rows {
            (bay.height() - 224.0).clamp(96.0, 124.0)
        } else {
            (bay.height() - 210.0).min(152.0)
        };
        let scope = Rect::from_min_size(bay.min, Vec2::new(left_w, scope_h));
        scope_panel(ui, scope, *active, chain, metering);
        bay.min.y += scope_h + 8.0;
    }
    let telemetry = Rect::from_min_max(Pos2::new(bay.right() + 10.0, top), rect.max);
    parameter_bays(ui, bay, *active, chain);
    telemetry_column(ui, telemetry, *active, chain, metering);
    discrete
}

fn master_undo_cue_id() -> egui::Id {
    egui::Id::new("master-deep-undo-cue")
}

fn bypass_all_control(ui: &mut egui::Ui, bypass: &mut bool) {
    if theme::hardware() {
        let (bypass_rect, _) = ui.allocate_exact_size(Vec2::new(78.0, 22.0), Sense::hover());
        let mut resp = ui.interact(bypass_rect, ui.id().with("deep-bypass-all"), Sense::click());
        controls::reveal_focus(ui, &resp);
        if resp.clicked() {
            *bypass = !*bypass;
            resp.mark_changed();
        }
        let lit = (*bypass).then_some(super::super::hardware::key::Lit::Amber);
        let painted =
            super::super::hardware::key::paint_control(ui.painter(), bypass_rect, &resp, lit);
        super::super::hardware::key::label(ui, painted.face, "Bypass all", 11.0, painted.ink);
        resp.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::Checkbox,
                resp.enabled(),
                *bypass,
                "Deep edit bypass all",
            )
        });
        name_control(resp, "Deep edit bypass all")
            .hover_hint("Skip the whole mastering board, trim included, for playback and export.");
        return;
    }
    let (bypass_rect, _) = ui.allocate_exact_size(Vec2::new(94.0, 20.0), Sense::hover());
    ui.scope(|ui| {
        ui.visuals_mut().selection.bg_fill = roles().lamp_warn;
        controls::instrument::bat_toggle(
            ui,
            bypass_rect,
            "Deep edit bypass all",
            "Bypass all",
            bypass,
            "Skip the whole mastering board, trim included, for playback and export.",
            false,
        );
    });
}

fn header_bar(ui: &mut egui::Ui, active: PedalKind, chain: &mut MasterChain, rect: Rect) -> bool {
    let mut discrete = false;
    let mut row = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    row.horizontal(|ui| {
        if let Some(chosen) =
            theme::without_hardware(|| preset_selector(ui, chain, "Deep edit preset"))
        {
            *chain = chosen;
            controls::set_timed_cue(ui.ctx(), master_undo_cue_id(), "Ctrl+Z to undo");
            discrete = true;
        }
        ui.add_space(6.0);
        bypass_all_control(ui, &mut chain.bypass);
        if let Some(text) = controls::timed_cue_text(ui.ctx(), master_undo_cue_id()) {
            ui.add_space(6.0);
            let cue_color = if theme::hardware() {
                theme::HARDWARE_LEGEND.gamma_multiply(0.82)
            } else {
                roles().legend.gamma_multiply(0.8)
            };
            ui.label(egui::RichText::new(text).size(10.5).color(cue_color));
        }
    });
    discrete | header_reorder_and_power(ui, active, chain, rect)
}

fn move_follow_id() -> egui::Id {
    egui::Id::new("deep-edit-move-follow")
}

fn reset_pedal_to_default(chain: &mut MasterChain, kind: PedalKind) {
    let defaults = MasterChain::default();
    for knob in kind.knobs() {
        knob.set(chain, knob.get(&defaults));
    }
    if kind == PedalKind::Tape {
        chain.tape.speed = defaults.tape.speed;
    }
    if kind == PedalKind::Limiter {
        chain.limiter.style = defaults.limiter.style;
    }
}

fn pedal_matches_default(chain: &MasterChain, kind: PedalKind) -> bool {
    let mut reset = *chain;
    reset_pedal_to_default(&mut reset, kind);
    *chain == reset
}

fn follow_move_focus(ui: &egui::Ui, active: PedalKind, left: bool, resp: &egui::Response) {
    let follow = ui.data(|data| data.get_temp::<(PedalKind, bool, bool)>(move_follow_id()));
    if let Some((target, target_left, focus)) = follow
        && (target, target_left) == (active, left)
    {
        ui.ctx()
            .data_mut(|data| data.remove::<(PedalKind, bool, bool)>(move_follow_id()));
        if focus {
            resp.request_focus();
        }
    }
}

fn move_button_slot(
    ui: &mut egui::Ui,
    active: PedalKind,
    chain: &mut MasterChain,
    rect: Rect,
    index: usize,
    left: bool,
    enabled: bool,
) {
    let move_hint = if active.movable() {
        "Reorder the selected pedal in the mastering chain."
    } else {
        "The limiter always runs last in the mastering chain."
    };
    let (btn_label, arrow_dir, step) = if left {
        ("Deep edit move left", -1.0, -1_isize)
    } else {
        ("Deep edit move right", 1.0, 1_isize)
    };
    let x = rect.right() - if left { 174.0 } else { 144.0 };
    let btn_rect = Rect::from_min_size(Pos2::new(x, rect.center().y - 12.0), Vec2::new(26.0, 24.0));
    let resp = controls::button_at(
        ui,
        btn_rect,
        btn_label,
        "",
        controls::ButtonRole::Secondary,
        enabled,
    );
    arrow(ui, btn_rect.center(), arrow_dir, enabled);
    follow_move_focus(ui, active, left, &resp);
    if name_control(resp.clone(), btn_label)
        .hover_hint(move_hint)
        .disabled_hint(move_hint)
        .clicked()
    {
        let target = (index as isize + step) as usize;
        let keep_left = if left {
            target != 0
        } else {
            !chain.order.get(target + 1).is_some_and(|n| n.movable())
        };
        let focused = resp.has_focus();
        ui.data_mut(|data| data.insert_temp(move_follow_id(), (active, keep_left, focused)));
        chain.move_pedal(index, target);
    }
}

fn header_move_buttons(ui: &mut egui::Ui, active: PedalKind, chain: &mut MasterChain, rect: Rect) {
    let index = chain.order.iter().position(|k| *k == active).unwrap_or(0);
    let can_left = active.movable() && index > 0;
    let can_right = active.movable()
        && chain
            .order
            .get(index + 1)
            .is_some_and(|next| next.movable());
    move_button_slot(ui, active, chain, rect, index, true, can_left);
    move_button_slot(ui, active, chain, rect, index, false, can_right);
}

fn header_reorder_and_power(
    ui: &mut egui::Ui,
    active: PedalKind,
    chain: &mut MasterChain,
    rect: Rect,
) -> bool {
    let cy = rect.center().y;
    let label = name(active);
    let hardware = theme::hardware();
    let (label_font, label_ink) = if hardware {
        (
            FontId::new(11.5, theme::print_family()),
            theme::HARDWARE_LEGEND,
        )
    } else {
        (
            FontId::proportional(11.5),
            roles().legend.gamma_multiply(0.92),
        )
    };
    let label_w = ui
        .painter()
        .layout_no_wrap(label.into(), label_font.clone(), roles().legend)
        .size()
        .x
        .min(116.0);
    let div_x = rect.right() - 190.0 - label_w - 8.0;
    if hardware {
        super::super::hardware::panel::groove_v(
            ui.painter(),
            div_x,
            (rect.top() + 5.0)..=(rect.bottom() - 5.0),
        );
    } else {
        ui.painter().line_segment(
            [
                Pos2::new(div_x, rect.top() + 5.0),
                Pos2::new(div_x, rect.bottom() - 5.0),
            ],
            Stroke::new(1.0_f32, roles().legend.gamma_multiply(0.24)),
        );
    }
    ui.painter().text(
        Pos2::new(rect.right() - 182.0, cy),
        Align2::RIGHT_CENTER,
        label,
        label_font,
        label_ink,
    );
    header_move_buttons(ui, active, chain, rect);
    let mut on = chain.is_on(active);
    let sw_rect = Rect::from_min_size(
        Pos2::new(rect.right() - 112.0, cy - 10.0),
        Vec2::new(56.0, 20.0),
    );
    controls::instrument::bat_toggle(
        ui,
        sw_rect,
        "Deep edit pedal power",
        if on { "On" } else { "Off" },
        &mut on,
        "Switch the active mastering pedal in or out of the chain.",
        false,
    );
    chain.set_on(active, on);
    let can_reset = !pedal_matches_default(chain, active);
    let reset_rect = Rect::from_min_size(
        Pos2::new(rect.right() - 50.0, cy - 12.0),
        Vec2::new(50.0, 24.0),
    );
    let reset_resp = name_control(
        controls::button_at(
            ui,
            reset_rect,
            "Deep edit reset pedal",
            "Reset",
            controls::ButtonRole::Secondary,
            can_reset,
        ),
        "Deep edit reset pedal",
    );
    if reset_resp
        .hover_hint("Restore this pedal's settings to default. Undo restores it.")
        .disabled_hint("This pedal is already at its default settings.")
        .clicked()
    {
        reset_pedal_to_default(chain, active);
        controls::set_timed_cue(ui.ctx(), master_undo_cue_id(), "Ctrl+Z to undo");
        true
    } else {
        false
    }
}

fn chip_arrow_step(response: &egui::Response, index: usize, count: usize) -> Option<usize> {
    if !response.has_focus() || count == 0 {
        return None;
    }
    response.ctx.input_mut(|input| {
        if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) {
            Some((index + count - 1) % count)
        } else if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) {
            Some((index + 1) % count)
        } else if input.consume_key(egui::Modifiers::NONE, egui::Key::Home) {
            Some(0)
        } else if input.consume_key(egui::Modifiers::NONE, egui::Key::End) {
            Some(count - 1)
        } else {
            None
        }
    })
}

fn chain_ribbon(ui: &mut egui::Ui, rect: Rect, active: &mut PedalKind, chain: &MasterChain) {
    controls::well(ui, rect);
    let count = chain.order.len();
    let gap = 4.0;
    let pad = 6.0;
    let chip_w = ((rect.width() - 2.0 * pad - gap * (count as f32 - 1.0)) / count as f32).max(32.0);
    let mut focus_target: Option<usize> = None;
    let mut chip_ids = Vec::with_capacity(count);
    for (i, kind) in chain.order.iter().enumerate() {
        let chip = Rect::from_min_size(
            Pos2::new(
                rect.left() + pad + i as f32 * (chip_w + gap),
                rect.top() + 3.0,
            ),
            Vec2::new(chip_w, rect.height() - 6.0),
        );
        let on = chain.is_on(*kind);
        let selected = *kind == *active;
        let label = format!("Deep edit select {}", name(*kind));
        let resp = signal_chip(ui, chip, *kind, on, selected, &label);
        chip_ids.push(resp.id);
        let state = format!(
            "Slot {} of {}, {}",
            i + 1,
            count,
            if on { "on" } else { "off" }
        );
        resp.ctx.accesskit_node_builder(resp.id, |node| {
            node.set_selected(selected);
            node.set_value(state);
        });
        if let Some(target_idx) = chip_arrow_step(&resp, i, count) {
            *active = chain.order[target_idx];
            focus_target = Some(target_idx);
        }
        if resp
            .hover_hint(format!(
                "{} ({}, slot {} of {}). Inspect and edit in Mastering deep edit.",
                name(*kind),
                if on { "on" } else { "off" },
                i + 1,
                count
            ))
            .clicked()
        {
            *active = *kind;
        }
    }
    if let Some(target) = focus_target {
        // The ribbon took the arrow, so egui must not move focus again.
        ui.ctx().memory_mut(|m| {
            m.request_focus(chip_ids[target]);
            m.move_focus(egui::FocusDirection::None);
        });
    }
}

fn has_deep_scope(kind: PedalKind) -> bool {
    matches!(
        kind,
        PedalKind::BoosterEq
            | PedalKind::SoftClip
            | PedalKind::Tube
            | PedalKind::TrimEq
            | PedalKind::Maximizer
            | PedalKind::LiftEq
            | PedalKind::Tape
            | PedalKind::Imaging
            | PedalKind::BusCompressor
            | PedalKind::Multiband
            | PedalKind::Limiter
    )
}

/// The measured gain reductions of one playback, oldest first.
#[derive(Clone)]
struct GrTrace {
    samples: [f32; GR_HISTORY_LEN],
    run: u32,
    last_t: Option<f64>,
}

impl Default for GrTrace {
    fn default() -> Self {
        Self {
            samples: [0.0; GR_HISTORY_LEN],
            run: 0,
            last_t: None,
        }
    }
}

impl GrTrace {
    /// Add the current reduction once per step. A new playback starts empty.
    fn record(&mut self, run: u32, current_db: f32, now: f64) {
        if self.run != run {
            *self = Self {
                run,
                ..Self::default()
            };
        }
        if self.last_t.is_none_or(|last| now - last >= GR_HISTORY_STEP) {
            self.samples.copy_within(1.., 0);
            self.samples[GR_HISTORY_LEN - 1] = current_db;
            self.last_t = Some(now);
        }
    }
}

fn update_gr_history(
    ui: &egui::Ui,
    kind: PedalKind,
    current_db: f32,
    metering: &Metering,
) -> [f32; GR_HISTORY_LEN] {
    let now = ui.ctx().input(|input| input.time);
    let id = ui.id().with(("deep-gr-history", kind));
    let mut trace: GrTrace = ui.ctx().data(|data| data.get_temp(id)).unwrap_or_default();
    if metering.playing {
        trace.record(metering.reading.run, current_db, now);
    } else {
        trace = GrTrace::default();
    }
    ui.ctx()
        .data_mut(|data| data.insert_temp(id, trace.clone()));
    trace.samples
}

fn deep_scope_state(
    kind: PedalKind,
    chain: &MasterChain,
    accent: Color32,
) -> controls::instrument::ScopeState<'static> {
    let active = chain.runs(kind);
    let status = if chain.bypass {
        Some("CHAIN BYPASSED")
    } else if !chain.is_on(kind) {
        Some("OFF")
    } else {
        None
    };
    controls::instrument::ScopeState {
        active,
        status,
        accent,
        surface: controls::instrument::ScopeSurface::Recessed,
    }
}

fn draw_gr_history_scope(
    ui: &egui::Ui,
    rect: Rect,
    kind: PedalKind,
    state: controls::instrument::ScopeState<'static>,
    metering: &Metering,
) {
    let current = if !state.active || !metering.playing {
        0.0
    } else if kind == PedalKind::BusCompressor {
        metering.reading.compressor_reduction
    } else {
        metering.reading.limiter_reduction
    };
    let history = update_gr_history(ui, kind, current, metering);
    controls::instrument::gr_history_scope_state(
        ui,
        rect,
        &format!("{} GR history", name(kind)),
        &history,
        12.0,
        current,
        state,
    );
}

fn draw_imaging_scope(
    ui: &egui::Ui,
    rect: Rect,
    chain: &MasterChain,
    metering: &Metering,
    accent: Color32,
) {
    // The meters measure the correlation after the whole board, so it is
    // valid with Imaging off, as the vectorscope points and telemetry are.
    let corr = if metering.playing {
        metering.reading.stereo_correlation
    } else {
        0.0
    };
    controls::instrument::stereo_vectorscope(
        ui,
        rect,
        "Stereo imaging scope",
        &metering.vectorscope,
        corr,
        chain.imaging.mono_below,
        accent,
    );
}

fn eq_scope(
    ui: &egui::Ui,
    rect: Rect,
    kind: PedalKind,
    chain: &MasterChain,
    state: controls::instrument::ScopeState<'_>,
) {
    let mut curve = [0.0_f32; 65];
    mixjam_techno::application::sample_master_eq_curve(chain, kind, &mut curve);
    let (title, range_db) = match kind {
        PedalKind::BoosterEq => ("Booster EQ response", 18.0),
        PedalKind::TrimEq => ("Trim EQ response", 6.0),
        _ => ("Lift EQ response", 6.0),
    };
    controls::instrument::eq_response_scope_state(ui, rect, title, &curve, range_db, state);
}

fn scope_panel(
    ui: &egui::Ui,
    rect: Rect,
    kind: PedalKind,
    chain: &MasterChain,
    metering: &Metering,
) {
    let accent = master_motif(kind).scope_accent();
    let state = deep_scope_state(kind, chain, accent);
    match kind {
        PedalKind::BoosterEq | PedalKind::TrimEq | PedalKind::LiftEq => {
            eq_scope(ui, rect, kind, chain, state);
        }
        PedalKind::SoftClip | PedalKind::Tube | PedalKind::Maximizer | PedalKind::Tape => {
            let mut points = [0.0_f32; 65];
            mixjam_techno::application::sample_saturation_curve(chain, kind, &mut points);
            controls::instrument::scope_frame_state(
                ui,
                rect,
                &format!("{} transfer curve", name(kind)),
                &points,
                state,
            );
        }
        PedalKind::Imaging => draw_imaging_scope(ui, rect, chain, metering, accent),
        PedalKind::BusCompressor | PedalKind::Limiter => {
            draw_gr_history_scope(ui, rect, kind, state, metering);
        }
        PedalKind::Multiband => {
            let bands = if state.active && metering.playing {
                metering.reading.multiband_reduction
            } else {
                [0.0; 3]
            };
            controls::instrument::multiband_gr_scope_state(
                ui,
                rect,
                "Multiband 3-band GR",
                bands,
                12.0,
                state,
            );
        }
        _ => {}
    }
}

#[path = "deep_edit/pedals.rs"]
mod pedals;
use pedals::*;

#[cfg(test)]
mod gr_trace_tests {
    use super::{GR_HISTORY_LEN, GR_HISTORY_STEP, GrTrace};

    #[test]
    fn the_gain_reduction_history_holds_only_measured_points() {
        let mut trace = GrTrace::default();
        trace.record(1, 3.0, 0.0);
        // Only the reading appears; the older points stay empty.
        assert_eq!(trace.samples[GR_HISTORY_LEN - 1], 3.0);
        assert!(
            trace.samples[..GR_HISTORY_LEN - 1]
                .iter()
                .all(|db| *db == 0.0)
        );
        // A redraw within one step adds no point.
        trace.record(1, 5.0, GR_HISTORY_STEP / 2.0);
        assert_eq!(trace.samples[GR_HISTORY_LEN - 2..], [0.0, 3.0]);
        trace.record(1, 1.5, GR_HISTORY_STEP);
        assert_eq!(trace.samples[GR_HISTORY_LEN - 3..], [0.0, 3.0, 1.5]);
        // The next playback starts empty.
        trace.record(2, 0.5, 2.0 * GR_HISTORY_STEP);
        assert_eq!(trace.samples[GR_HISTORY_LEN - 1], 0.5);
        assert!(
            trace.samples[..GR_HISTORY_LEN - 1]
                .iter()
                .all(|db| *db == 0.0)
        );
    }

    #[test]
    fn a_gap_in_scope_draws_keeps_the_same_playback_history() {
        let mut trace = GrTrace::default();
        trace.record(1, 3.0, 0.0);
        trace.record(1, 1.5, 1.0);
        assert_eq!(trace.samples[GR_HISTORY_LEN - 2..], [3.0, 1.5]);
    }
}
