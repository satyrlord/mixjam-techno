//! Layer 2 floating FX deep edit window (`816x544 pt` compact / `816x624 pt`
//! expanded) with unified bays, collapsible ducker, live scopes, and meters.
use super::super::controls::instrument::{
    KeyStrip, ScopeState, ScopeSurface, delay_scope_frame_state, key_strip, meter_bar_in_display,
    meter_bar_no_tail_dot, reverb_scope_frame_state, scope_frame_state,
};
use super::super::master::{WELL, deep_cell};
use super::super::*;
use super::faces::{DialPlacement, Slot, dial_slot};
use super::unit::{
    Side, SyncedTime, bus_switch, choice, effect_keys, module_and_preset_combos, synced_time_dial,
};
use super::{DEEP_EDIT_TITLE, fx_motif};
use mixjam_techno::application::fx::{
    Aetherform, BUSES, DelayCharacter, DelayParam, DistortionParam, DistortionShape, Echoform,
    FxBus, FxBuses, Module, ReverbCharacter, ReverbParam, SHIMMER_INTERVALS, SpaceModel, TimeMode,
};

const WINDOW_W: f32 = 816.0;
const WORKSPACE_W: f32 = 780.0;
const LEFT_BAY_W: f32 = 500.0;
const BAY_GAP: f32 = 8.0;
const TABS_H: f32 = 28.0;
const HEADER_H: f32 = 28.0;
const TOP_ROW_H: f32 = 240.0;
const MID_ROW_H: f32 = 108.0;
const DUCKER_FOLDED_H: f32 = 28.0;
const DUCKER_OPEN_H: f32 = 108.0;
const DIVISION_WELL_W: f32 = 68.0;
const PREFIX: &str = "Deep edit";

#[derive(Clone, Copy)]
struct DialGrid {
    cols: usize,
    cell_w: f32,
    start_y: f32,
    well_offset: f32,
    label_offset: f32,
    row_h: f32,
}

impl DialGrid {
    const fn row(cols: usize, cell_w: f32, start_y: f32) -> Self {
        Self {
            cols,
            cell_w,
            start_y,
            well_offset: 38.0,
            label_offset: 58.0,
            row_h: 92.0,
        }
    }

    const fn mid_row(cols: usize, cell_w: f32) -> Self {
        Self {
            cols,
            cell_w,
            start_y: 44.0,
            well_offset: 33.0,
            label_offset: 50.0,
            row_h: 88.0,
        }
    }

    const fn two_row(cols: usize, cell_w: f32, start_y: f32, row_h: f32) -> Self {
        Self {
            cols,
            cell_w,
            start_y,
            well_offset: 33.0,
            label_offset: 50.0,
            row_h,
        }
    }
}

fn paint_row_readouts(ui: &egui::Ui, rect: Rect, grid: DialGrid, count: usize, first_well_w: f32) {
    if !theme::hardware() {
        return;
    }
    for first in (0..count).step_by(grid.cols) {
        let last = (first + grid.cols).min(count) - 1;
        let [_, first_well, _] = grid_positions(rect, grid, first, count);
        let [_, last_well, _] = grid_positions(rect, grid, last, count);
        let strip = Rect::from_min_max(
            Pos2::new(
                first_well.x - first_well_w * 0.5,
                first_well.y - WELL.y * 0.5,
            ),
            Pos2::new(last_well.x + WELL.x * 0.5, first_well.y + WELL.y * 0.5),
        );
        controls::well(ui, strip);
    }
}

fn draw_dial_grid(ui: &mut egui::Ui, rect: Rect, grid: DialGrid, bus: &mut FxBus, slots: &[Slot]) {
    paint_row_readouts(ui, rect, grid, slots.len(), WELL.x);
    for (i, slot) in slots.iter().enumerate() {
        let positions = grid_positions(rect, grid, i, slots.len());
        dial_slot(ui, positions, PREFIX, bus, slot, DialPlacement::DeepEdit);
    }
}

/// The knob, value well, and label centres of dial `index` of `count`.
fn grid_positions(rect: Rect, grid: DialGrid, index: usize, count: usize) -> [Pos2; 3] {
    let (offset, row) = grid_cell(index, count, grid.cols);
    let x = rect.center().x + offset * grid.cell_w;
    let y = rect.top() + grid.start_y + row as f32 * grid.row_h;
    [
        Pos2::new(x, y),
        Pos2::new(x, y + grid.well_offset),
        Pos2::new(x, y + grid.label_offset),
    ]
}

/// The cells of a grid of `count` dials, for the bay's motif art to follow.
fn grid_cells(rect: Rect, grid: DialGrid, count: usize) -> Vec<Rect> {
    (0..count)
        .map(|index| {
            let [knob, _, label] = grid_positions(rect, grid, index, count);
            deep_cell(knob, label.y, grid.cell_w)
        })
        .collect()
}

/// The column offset of dial `index` from the bay's center, in cells, and its
/// row. Each row centers on its own dial count, so a short last row stays
/// centered under the full rows.
fn grid_cell(index: usize, count: usize, cols: usize) -> (f32, usize) {
    let cols = cols.max(1);
    let row = index / cols;
    let in_row = (count - row * cols).min(cols);
    let col = index % cols;
    (col as f32 + 0.5 - in_row as f32 / 2.0, row)
}

fn top_and_mid_bays(area: Rect) -> (Rect, Rect, Rect) {
    let right_w = (area.width() - LEFT_BAY_W - BAY_GAP).max(220.0);
    let top_left = Rect::from_min_size(area.min, Vec2::new(LEFT_BAY_W, TOP_ROW_H));
    let scope = Rect::from_min_size(
        area.min + Vec2::new(LEFT_BAY_W + BAY_GAP, 0.0),
        Vec2::new(right_w, TOP_ROW_H),
    );
    let mid = Rect::from_min_size(
        area.min + Vec2::new(0.0, TOP_ROW_H + BAY_GAP),
        Vec2::new(area.width(), MID_ROW_H),
    );
    (top_left, scope, mid)
}

fn ducker_rect(area: Rect, expanded: bool) -> Rect {
    let h = if expanded {
        DUCKER_OPEN_H
    } else {
        DUCKER_FOLDED_H
    };
    Rect::from_min_size(
        area.min + Vec2::new(0.0, TOP_ROW_H + BAY_GAP + MID_ROW_H + BAY_GAP),
        Vec2::new(area.width(), h),
    )
}

fn fx_undo_cue_id() -> egui::Id {
    egui::Id::new("fx-deep-undo-cue")
}

fn fx_workspace_height(empty: bool, ducker_open: bool) -> f32 {
    let ducker_h = if !empty && ducker_open {
        DUCKER_OPEN_H
    } else {
        DUCKER_FOLDED_H
    };
    TOP_ROW_H + BAY_GAP + MID_ROW_H + BAY_GAP + ducker_h
}

fn bus_reset_candidate(bus: &FxBus) -> Option<FxBus> {
    let (first_preset, _) = bus.module.presets().first()?;
    let mut candidate = *bus;
    if candidate.load_preset(first_preset) && candidate != *bus {
        Some(candidate)
    } else {
        None
    }
}

fn bus_header_switches(ui: &mut egui::Ui, top_rect: Rect, bus: &mut FxBus, mut solo: bool) -> bool {
    let empty = bus.module.is_empty();
    let active = bus.is_active();
    let mut idle = (false, false);
    let (powered, limited) = if empty {
        (&mut idle.0, &mut idle.1)
    } else {
        (&mut bus.powered, &mut bus.limiter)
    };
    let was_powered = *powered;
    ui.add_enabled_ui(!empty, |ui| {
        let resp = bus_switch(
            ui,
            top_rect.min + Vec2::new(326.0, 4.0),
            &format!("{PREFIX} power"),
            "Active",
            powered,
            "Switch this FX bus on or off.",
            false,
        );
        resp.disabled_hint("Load an effect before switching this bus on.");
    });
    if !empty && *powered && !was_powered {
        clear_legacy_bypass(&mut bus.module);
    }
    let solo_toggled = ui
        .add_enabled_ui(active, |ui| {
            let resp = bus_switch(
                ui,
                top_rect.min + Vec2::new(400.0, 4.0),
                &format!("{PREFIX} solo"),
                "Solo",
                &mut solo,
                "Monitor only soloed FX returns during playback.",
                false,
            );
            resp.disabled_hint("Load and activate this bus before soloing.")
        })
        .inner
        .changed();
    ui.add_enabled_ui(!empty, |ui| {
        let resp = bus_switch(
            ui,
            top_rect.min + Vec2::new(466.0, 4.0),
            &format!("{PREFIX} limiter"),
            "Limiter",
            limited,
            super::super::mixer::LIMITER_HINT,
            false,
        );
        resp.disabled_hint("Load an effect before enabling the bus limiter.");
    });
    solo_toggled
}

fn header_actions(ui: &mut egui::Ui, top_rect: Rect, bus: &mut FxBus) -> (bool, bool) {
    let reset_target = bus_reset_candidate(bus);
    let reset_rect = Rect::from_min_size(
        Pos2::new(top_rect.right() - 140.0, top_rect.top() + 2.0),
        Vec2::new(50.0, 24.0),
    );
    let reset_name = format!("{PREFIX} reset effect");
    let reset_resp = name_control(
        controls::button_at(
            ui,
            reset_rect,
            &reset_name,
            "Reset",
            controls::ButtonRole::Secondary,
            reset_target.is_some(),
        ),
        &reset_name,
    );
    let mut reset_clicked = false;
    if reset_resp
        .hover_hint("Restore this effect's parameters to default (keeps Active, Limiter, and Key).")
        .disabled_hint(if bus.module.is_empty() {
            "Load an effect first."
        } else {
            "Effect parameters are already at default."
        })
        .clicked()
        && let Some(candidate) = reset_target
    {
        *bus = candidate;
        controls::set_timed_cue(ui.ctx(), fx_undo_cue_id(), "Ctrl+Z to undo");
        reset_clicked = true;
    }

    let has_tail = bus.module.has_tail();
    let clear_rect = Rect::from_min_size(
        Pos2::new(top_rect.right() - 84.0, top_rect.top() + 2.0),
        Vec2::new(84.0, 24.0),
    );
    let clear_name = format!("{PREFIX} clear tail");
    let resp = controls::button_at(
        ui,
        clear_rect,
        &clear_name,
        "Clear tail",
        controls::ButtonRole::Secondary,
        has_tail,
    );
    let clear_tail = name_control(resp, &clear_name)
        .hover_hint("Cut the effect's ringing tail now. Not an edit.")
        .disabled_hint("Only Delay and Reverb produce a ringing tail.")
        .clicked();
    (clear_tail, reset_clicked)
}

fn header_bar(ui: &mut egui::Ui, bus: &mut FxBus, solo: bool) -> (bool, bool, bool) {
    let top_rect = ui
        .allocate_exact_size(Vec2::new(WORKSPACE_W, HEADER_H), Sense::hover())
        .0;
    let before_kind = bus_short_module(&bus.module);
    let before_preset = bus.matching_preset();
    module_and_preset_combos(
        ui,
        Rect::from_min_size(top_rect.min + Vec2::new(0.0, 2.0), Vec2::new(172.0, 24.0)),
        Rect::from_min_size(top_rect.min + Vec2::new(180.0, 2.0), Vec2::new(136.0, 24.0)),
        PREFIX,
        bus,
        false,
    );
    let discrete_combo =
        bus_short_module(&bus.module) != before_kind || bus.matching_preset() != before_preset;
    if discrete_combo {
        controls::set_timed_cue(ui.ctx(), fx_undo_cue_id(), "Ctrl+Z to undo");
    }
    let solo_toggled = bus_header_switches(ui, top_rect, bus, solo);
    if let Some(text) = controls::timed_cue_text(ui.ctx(), fx_undo_cue_id()) {
        ui.painter().text(
            Pos2::new(top_rect.left() + 544.0, top_rect.center().y),
            Align2::LEFT_CENTER,
            text,
            FontId::proportional(10.5),
            roles().legend.gamma_multiply(0.8),
        );
    }
    let (clear_tail, reset_clicked) = header_actions(ui, top_rect, bus);
    (clear_tail, solo_toggled, discrete_combo || reset_clicked)
}

fn draw_bay_dials(
    ui: &mut egui::Ui,
    rect: Rect,
    title: &str,
    skin: BaySkin,
    grid: DialGrid,
    bus: &mut FxBus,
    slots: &[Slot],
) {
    super::super::master::paint_deep_edit_bay(
        ui,
        rect,
        title,
        skin.motif,
        skin.active,
        skin.seed,
        None,
    );
    draw_dial_grid(ui, rect, grid, bus, slots);
}

fn paint_inactive_bay_tag(ui: &egui::Ui, rect: Rect, skin: BaySkin) {
    if let Some(tag) = skin.status_tag() {
        ui.painter().text(
            Pos2::new(rect.right() - 14.0, rect.top() + 11.0),
            Align2::RIGHT_CENTER,
            tag,
            FontId::proportional(9.5),
            skin.motif.face_ink().gamma_multiply(0.85),
        );
    }
}

fn ducker_expanded_id() -> egui::Id {
    egui::Id::new("fx-deep-ducker-expanded")
}

fn ducker_is_expanded(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<bool>(ducker_expanded_id()))
        .unwrap_or_else(|| ctx.viewport_rect().height() >= 760.0)
}

fn format_duck_key(key: u8) -> String {
    if key == 0 {
        "Own".to_owned()
    } else {
        format!("Trk {key}")
    }
}

fn ducker_summary(bus: &FxBus) -> Option<(String, &'static [Slot])> {
    match &bus.module {
        Module::EmberformDrive(d) => Some((
            format!(
                "{} · {:.0} dB · {:.0}% · {:.0} ms",
                format_duck_key(d.duck_key),
                d.duck_threshold_db,
                d.duck_amount_percent,
                d.duck_release_ms
            ),
            &[
                Slot::Drive(DistortionParam::DuckKey),
                Slot::Drive(DistortionParam::DuckThreshold),
                Slot::Drive(DistortionParam::DuckAmount),
                Slot::Drive(DistortionParam::DuckRelease),
            ],
        )),
        Module::EchoformDelay(d) => Some((
            format!(
                "{} · {:.0} dB · {:.0}% · {:.0} ms",
                format_duck_key(d.duck_key),
                d.duck_threshold_db,
                d.duck_amount,
                d.duck_release
            ),
            &[
                Slot::Delay(DelayParam::DuckKey),
                Slot::Delay(DelayParam::DuckThreshold),
                Slot::Delay(DelayParam::DuckAmount),
                Slot::Delay(DelayParam::DuckRelease),
            ],
        )),
        Module::AetherformReverb(r) => Some((
            format!(
                "{} · {:.0} dB · {:.0}% · {:.0} ms",
                format_duck_key(r.duck_key),
                r.duck_threshold_db,
                r.duck_amount_percent,
                r.duck_release_ms
            ),
            &[
                Slot::Reverb(ReverbParam::DuckKey),
                Slot::Reverb(ReverbParam::DuckThreshold),
                Slot::Reverb(ReverbParam::DuckAmount),
                Slot::Reverb(ReverbParam::DuckRelease),
            ],
        )),
        Module::Empty => None,
    }
}

fn ducker_bay(ui: &mut egui::Ui, area: Rect, bus: &mut FxBus, skin: BaySkin, expanded: bool) {
    let Some((summary, slots)) = ducker_summary(bus) else {
        return;
    };
    let rect = ducker_rect(area, expanded);
    let (label, hint, openness) = if expanded {
        ("Fold", "Fold Post-Limiter Ducker controls.", 1.0)
    } else {
        (
            summary.as_str(),
            "Expand Post-Limiter Ducker controls.",
            0.0,
        )
    };
    super::super::master::paint_deep_edit_bay(
        ui,
        rect,
        "Post-Limiter Ducker",
        skin.motif,
        skin.active,
        skin.seed,
        None,
    );
    let header_bar = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 22.0));
    let summary_font = if !expanded && theme::hardware() {
        controls::value_font(10.0)
    } else {
        FontId::proportional(10.0)
    };
    ui.painter().text(
        Pos2::new(rect.right() - 24.0, rect.top() + 11.0),
        Align2::RIGHT_CENTER,
        label,
        summary_font,
        skin.motif.face_ink().gamma_multiply(0.82),
    );
    let toggle_name = format!("{PREFIX} toggle ducker");
    let resp = ui.interact(header_bar, ui.id().with(&toggle_name), Sense::click());
    named(&resp, egui::WidgetType::Button, &toggle_name);
    resp.ctx.accesskit_node_builder(resp.id, |node| {
        node.set_expanded(expanded);
    });
    let mut icon = resp.clone();
    icon.rect = Rect::from_center_size(
        header_bar.right_center() - Vec2::new(13.0, 0.0),
        Vec2::splat(10.0),
    );
    egui::collapsing_header::paint_default_icon(ui, openness, &icon);
    if resp.has_focus() {
        ui.painter().rect_stroke(
            header_bar.shrink(1.0),
            3.0,
            Stroke::new(1.5_f32, controls::focus_color(ui)),
            egui::StrokeKind::Inside,
        );
    }
    if resp.hover_hint(hint).clicked() {
        ui.ctx()
            .data_mut(|data| data.insert_temp(ducker_expanded_id(), !expanded));
    }
    if expanded {
        draw_dial_grid(ui, rect, DialGrid::mid_row(4, 176.0), bus, slots);
    }
}

fn draw_module_workspace(
    ui: &mut egui::Ui,
    area: Rect,
    bus_index: usize,
    bus: &mut FxBus,
    bpm: f64,
    ducker_open: bool,
) {
    let ui = &mut ui.new_child(egui::UiBuilder::new().id_salt("fx-bays").max_rect(area));
    let (motif, _) = fx_motif(&bus.module);
    let skin = BaySkin {
        motif,
        accent: motif.scope_accent(),
        active: bus_skin_active(bus),
        bypassed: bus_bypassed(bus),
        seed: bus_index as u64 + 21,
    };
    ui.scope(|ui| {
        ui.visuals_mut().selection.bg_fill = skin.accent;
        theme::with_knob_style(motif.knob, || match bus.module {
            Module::Empty => {
                super::super::master::paint_deep_edit_bay(
                    ui,
                    area,
                    "Empty bus",
                    skin.motif,
                    skin.active,
                    skin.seed,
                    Some(&[]),
                );
                effect_keys(ui, area.shrink2(Vec2::new(16.0, 26.0)), PREFIX, bus, false);
            }
            Module::EmberformDrive(_) => drive_workspace(ui, area, bus, skin, ducker_open),
            Module::EchoformDelay(_) => delay_workspace(ui, area, bus, bpm, skin, ducker_open),
            Module::AetherformReverb(_) => reverb_workspace(ui, area, bus, skin, ducker_open),
        });
    });
}

fn check_fx_tab_shortcut(ctx: &egui::Context, bus_index: &mut usize) {
    let alt = egui::Modifiers::ALT;
    let keys = [
        egui::Key::Num1,
        egui::Key::Num2,
        egui::Key::Num3,
        egui::Key::Num4,
    ];
    ctx.input_mut(|input| {
        for (idx, key) in keys.into_iter().enumerate() {
            if input.consume_key(alt, key) {
                *bus_index = idx;
                break;
            }
        }
    });
}

impl MixJamApp {
    fn commit_fx_draft(&mut self, draft: &FxBuses, discrete: bool) {
        let cmd = EditCommand::SetEffects(*draft);
        let result = if discrete {
            self.session.edit_discrete(cmd)
        } else {
            self.session.edit(cmd)
        };
        self.apply(result);
    }

    /// Floating Layer 2 FX deep edit workspace showing all parameters, live curves, and meters.
    pub(in super::super) fn fx_deep_edit_window(&mut self, ctx: &egui::Context) {
        let Some(mut bus_index) = self.fx_deep_edit else {
            return;
        };
        check_fx_tab_shortcut(ctx, &mut bus_index);
        let mut open = true;
        let buses = self.session.project().fx;
        let bpm = self.session.project().bpm;
        let mut draft = buses;
        let solos: [bool; BUSES] = std::array::from_fn(|index| self.session.fx_solo(index));
        let meters = self.boards.fx_meter_display.read();
        let generation = self.boards.view_generation;
        let mut clear_tail = false;
        let mut solo_toggled = false;
        let mut discrete = false;
        let ducker_open = ducker_is_expanded(ctx);
        let window_h = TABS_H
            + BAY_GAP
            + HEADER_H
            + BAY_GAP
            + fx_workspace_height(draft.buses[bus_index].module.is_empty(), ducker_open)
            + 12.0;

        let mut help = false;
        let mut bounds = ctx.viewport_rect().shrink(12.0);
        bounds.min.y = bounds.min.y.max(68.0);
        dialog::window(DEEP_EDIT_TITLE)
            .hardware()
            .open(&mut open)
            .help(&mut help)
            .palette(controls::Palette::Marine)
            .default_width(WINDOW_W)
            .default_height(window_h)
            .fixed()
            .constrain_to(bounds)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = BAY_GAP;
                let ducks = draft.buses.map(|bus| bus.module.ducks());
                bus_tabs(ui, &mut bus_index, &draft.buses, &meters, ducks, solos);
                ui.push_id((generation, bus_index), |ui| {
                    let bus = &mut draft.buses[bus_index];
                    let (cleared, toggled, disc) = header_bar(ui, bus, solos[bus_index]);
                    clear_tail = cleared;
                    solo_toggled = toggled;
                    discrete = disc;
                    // The tabs and the effect selector above can change the
                    // bus on this frame, so its height follows them.
                    let workspace_h = fx_workspace_height(bus.module.is_empty(), ducker_open);
                    let area = ui
                        .allocate_exact_size(Vec2::new(WORKSPACE_W, workspace_h), Sense::hover())
                        .0;
                    draw_module_workspace(ui, area, bus_index, bus, bpm, ducker_open);
                });
            });

        self.fx_deep_edit = open.then_some(bus_index);
        if help {
            self.help.open_tool(help::Topic::FxReturns);
        }
        if clear_tail {
            self.session.clear_fx_tail(bus_index);
        }
        if solo_toggled {
            self.session.toggle_fx_solo(bus_index);
        }
        if draft != buses {
            self.commit_fx_draft(&draft, discrete);
        }
    }
}

#[cfg(test)]
mod grid_tests {
    use super::grid_cell;

    #[test]
    fn a_short_last_row_centers_under_the_full_row() {
        let offsets: Vec<_> = (0..9).map(|i| grid_cell(i, 9, 5)).collect();
        assert_eq!(
            offsets,
            [
                (-2.0, 0),
                (-1.0, 0),
                (0.0, 0),
                (1.0, 0),
                (2.0, 0),
                (-1.5, 1),
                (-0.5, 1),
                (0.5, 1),
                (1.5, 1),
            ]
        );
    }

    #[test]
    fn full_rows_and_single_rows_center_on_the_bay() {
        let offsets: Vec<_> = (0..4).map(|i| grid_cell(i, 4, 2)).collect();
        assert_eq!(offsets, [(-0.5, 0), (0.5, 0), (-0.5, 1), (0.5, 1)]);
        let offsets: Vec<_> = (0..3).map(|i| grid_cell(i, 3, 4)).collect();
        assert_eq!(offsets, [(-1.0, 0), (0.0, 0), (1.0, 0)]);
    }
}

#[path = "deep_edit/tabs.rs"]
mod tabs;
use tabs::*;

#[path = "deep_edit/bays.rs"]
mod bays;
use bays::*;
