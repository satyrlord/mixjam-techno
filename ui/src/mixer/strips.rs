//! The strips: the track strip, the return strip, the row that lays them out,
//! and the state text each announces.
use super::super::hardware;
use super::*;

pub(crate) fn show(
    ui: &mut egui::Ui,
    project: &Project,
    summaries: &[(String, String)],
    master: &mut f32,
    fx: &mut FxBuses,
    state: MasterState<'_>,
) -> Changes {
    theme::with_hardware(|| show_mixer(ui, project, summaries, master, fx, state))
}

fn show_mixer(
    ui: &mut egui::Ui,
    project: &Project,
    summaries: &[(String, String)],
    master: &mut f32,
    fx: &mut FxBuses,
    state: MasterState<'_>,
) -> Changes {
    // Strips are measured in whole physical pixels, as Vintage's grain and
    // fader cap are, so every theme keeps the same layout.
    let scale = 1.0 / ui.ctx().pixels_per_point();
    let width = 108.0 * scale;
    let whole = ui.available_rect_before_wrap();
    floor(ui.painter(), whole);
    // A 400-point panel gives the physical gain rail 96 points. A short
    // window can reduce the panel to 370 points and the rail to 68. Its
    // interactive area also includes the cap's 16-point overhang at each end.
    let height = (ui.available_height() - 14.0).max(304.0 * scale);
    let bank_width = (ui.available_width() - width - 12.0 * scale).max(width);
    let occupied = project.occupied_tracks();
    let mut result = Changes::default();
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(bank_width, height + 14.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(bank_width);
                ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
                egui::ScrollArea::horizontal()
                    .id_salt("mixer_scroll")
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .auto_shrink([false, false])
                    .max_height(height + 14.0)
                    .show(ui, |ui| {
                        if occupied.is_empty() {
                            empty_bank_notice(ui, scale);
                        } else {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = 2.0 * scale;
                                track_strips(
                                    ui,
                                    project,
                                    &occupied,
                                    summaries,
                                    [scale, height],
                                    &mut result,
                                );
                                // The returns follow the tracks that feed them.
                                return_strips(ui, project, fx, [scale, height], &mut result);
                            });
                        }
                    });
                super::super::view::name_scroll_area(ui, "mixer_scroll", "Mixer");
            },
        );
        ui.scope_builder(egui::UiBuilder::new().id_salt("mixer_master"), |ui| {
            let summary = master_summary(*state.bypass, state.pedals);
            let mut bypassed = false;
            result.master |= strip(
                ui,
                scale,
                height,
                (
                    "Master",
                    summary.as_str(),
                    "The master pedalboard, after the mix. Mastering edits its pedals; \
                     Bypass skips them.",
                ),
                master,
                None,
                Controls::Master {
                    state,
                    bypassed: &mut bypassed,
                },
            );
            result.bypass = bypassed;
        });
    });
    result
}

/// Padded empty-state notice inside the track bank when no track holds clips.
fn empty_bank_notice(ui: &mut egui::Ui, scale: f32) {
    ui.add_space(20.0 * scale);
    ui.horizontal(|ui| {
        ui.add_space(18.0 * scale);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0 * scale;
            ui.label(heading("No tracks", 15.0));
            ui.label(egui::RichText::new("Place a sound in the arrangement.").color(roles().muted));
        });
    });
}

/// Ordered occupied track strips and preceding lane group strips.
fn track_strips(
    ui: &mut egui::Ui,
    project: &Project,
    occupied: &OccupiedTracks,
    summaries: &[(String, String)],
    [scale, height]: [f32; 2],
    result: &mut Changes,
) {
    let any_solo = project.any_solo();
    let ordered = project.ordered_occupied_tracks(occupied);
    let mut updated_groups: Option<Vec<LaneGroup>> = None;
    for index in ordered {
        let status = project.group_status(index);
        if let Some(status) = status
            && status.first_in_group
        {
            render_group_strip(
                ui,
                project,
                status.index,
                any_solo,
                [scale, height],
                &mut updated_groups,
                result,
            );
        }
        render_track_strip(
            ui,
            project,
            index,
            summaries,
            any_solo,
            [scale, height],
            result,
        );
    }
    if updated_groups.is_some() {
        result.lane_groups = updated_groups;
    }
}

fn render_group_strip(
    ui: &mut egui::Ui,
    project: &Project,
    group_index: usize,
    any_solo: bool,
    [scale, height]: [f32; 2],
    updated_groups: &mut Option<Vec<LaneGroup>>,
    result: &mut Changes,
) {
    let source = updated_groups
        .as_ref()
        .and_then(|list| list.get(group_index))
        .or_else(|| project.lane_groups.get(group_index))
        .cloned();
    let Some(mut group) = source else {
        return;
    };
    let subtitle = format!("{} · {}", group.role.name(), group.tracks.len());
    let hint = format!(
        "Lane group {} ({}). Adjusts shared gain, Mute, and Solo across {} lanes.",
        group.name,
        group.role.name(),
        group.tracks.len(),
    );
    let mut select = false;
    let mut gain = group.gain;
    let accent = super::super::view::group_color(group.role.name());
    let strip_name = format!("Group {}", group.name);
    let changed = ui
        .scope_builder(
            egui::UiBuilder::new().id_salt(("mixer_group", group_index)),
            |ui| {
                strip(
                    ui,
                    scale,
                    height,
                    (&strip_name, subtitle.as_str(), hint.as_str()),
                    &mut gain,
                    Some(accent),
                    Controls::Group {
                        group: &mut group,
                        solo_elsewhere: any_solo && !project.group_has_solo_member(group_index),
                        select_group: &mut select,
                    },
                )
            },
        )
        .inner;
    group.gain = gain;
    if changed {
        let list = updated_groups.get_or_insert_with(|| project.lane_groups.clone());
        list[group_index] = group;
    }
    if select {
        result.select_group = Some(group_index);
    }
}

fn render_track_strip(
    ui: &mut egui::Ui,
    project: &Project,
    index: usize,
    summaries: &[(String, String)],
    any_solo: bool,
    [scale, height]: [f32; 2],
    result: &mut Changes,
) {
    let accent = project
        .group_status(index)
        .map(|s| super::super::view::group_color(s.role.name()));
    ui.scope_builder(
        egui::UiBuilder::new().id_salt(("mixer_track", index)),
        |ui| {
            let (summary, detail) = &summaries[index];
            let track = &project.tracks[index];
            let mut mix = track.mix();
            let mut gain = mix.gain;
            let mut open_eq = false;
            let changed = strip(
                ui,
                scale,
                height,
                (
                    &format!("Track {}", index + 1),
                    summary.as_str(),
                    detail.as_str(),
                ),
                &mut gain,
                accent,
                Controls::Track(TrackControls {
                    mix: &mut mix,
                    silence: project.track_silence(index, any_solo),
                    automated: std::array::from_fn(|bus| !track.automation.sends[bus].is_empty()),
                    pan_automated: !track.automation.pan.is_empty(),
                    eq_on: track.processing_on(),
                    open_eq: &mut open_eq,
                }),
            );
            mix.gain = gain;
            if changed {
                result.tracks.push((index, mix));
            }
            if open_eq {
                result.eq = Some(index);
            }
        },
    );
}

/// The return strips of the four FX buses, at the strip scale and height.
fn return_strips(
    ui: &mut egui::Ui,
    project: &Project,
    fx: &mut FxBuses,
    [scale, height]: [f32; 2],
    result: &mut Changes,
) {
    for (index, bus) in fx.buses.iter_mut().enumerate() {
        ui.scope_builder(
            egui::UiBuilder::new().id_salt(("mixer_return", index)),
            |ui| {
                let automated = !project.return_automation[index].is_empty();
                let (edited, open) = return_strip(ui, scale, height, index, bus, automated);
                result.fx |= edited;
                if open {
                    result.open = Some(index);
                }
            },
        );
    }
}

/// Lays out a strip of `height` and paints its body and edge. A return strip
/// has the return material.
fn strip_frame(ui: &mut egui::Ui, scale: f32, height: f32, is_return: bool) -> Rect {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(108.0 * scale, height), Sense::hover());
    strip_body(ui.painter(), rect, is_return);
    if !theme::hardware() {
        ui.painter().rect_stroke(
            rect.shrink(0.5 * scale),
            roles().corner(3.0),
            Stroke::new(1.0 * scale, roles().strip_edge),
            egui::StrokeKind::Inside,
        );
    }
    rect
}

/// What the Mixer's Master strip shows besides its level: the master
/// pedalboard's bypass, how many of its pedals are on, and the output meters.
pub(crate) struct MasterState<'a> {
    pub bypass: &'a mut bool,
    pub pedals: usize,
    pub metering: &'a super::super::master::Metering,
}

/// The Master strip's summary line: the state of the master pedalboard.
fn master_summary(bypass: bool, pedals: usize) -> String {
    match (bypass, pedals) {
        (true, _) => "Bypassed".into(),
        (false, 0) => "No pedals on".into(),
        (false, 1) => "1 pedal on".into(),
        (false, count) => format!("{count} pedals on"),
    }
}

/// What a strip holds under its fader: a track's sends, pan, and switches,
/// or the Master strip's meter and Bypass.
enum Controls<'a> {
    Track(TrackControls<'a>),
    Group {
        group: &'a mut LaneGroup,
        solo_elsewhere: bool,
        select_group: &'a mut bool,
    },
    Master {
        state: MasterState<'a>,
        /// Whether Bypass was pressed.
        bypassed: &'a mut bool,
    },
}

struct TrackControls<'a> {
    /// The track's mix; the strip edits its gain through its own argument.
    mix: &'a mut TrackMix,
    /// Precomputed silence cause (including owning lane group mute/solo).
    silence: Option<Silence>,
    /// Which sends an automation lane moves instead of the knob.
    automated: [bool; BUSES],
    /// Whether the pan lane moves the pan instead of the knob.
    pan_automated: bool,
    /// Whether the track's channel EQ, drive, compressor, or ducker is on or
    /// its width is not 100%, and whether its EQ button was pressed.
    eq_on: bool,
    open_eq: &'a mut bool,
}

/// Alpha of major (labelled) fader scale ticks in Studio hardware.
pub(in super::super) const FADER_MAJOR_TICK_ALPHA: f32 = 0.36;

/// Urgency of a strip's status line: direct silence (Muted / No output),
/// passive silence (Solo elsewhere), or neutral readout (pan / return level).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum StatusTone {
    Normal,
    Passive,
    Alert,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StripKind {
    Track,
    Group,
    Master,
}

impl Controls<'_> {
    fn kind(&self) -> StripKind {
        match self {
            Self::Track(_) => StripKind::Track,
            Self::Group { .. } => StripKind::Group,
            Self::Master { .. } => StripKind::Master,
        }
    }
}

fn strip_header(
    ui: &mut egui::Ui,
    rect: Rect,
    scale: f32,
    identity: (&str, &str, &str),
    kind: StripKind,
    gain: &mut f32,
) -> bool {
    if theme::hardware() {
        return strip_header_display(ui, rect, scale, identity, kind, gain);
    }
    let at = |x: f32, y: f32| rect.min + Vec2::new(x, y) * scale;
    let (name, summary, detail) = identity;
    // Master ends the signal chain: its name takes the heading face at the
    // section size, which holds its rank even in Aero's light, wide face.
    if kind == StripKind::Master {
        ui.painter().text(
            at(54.0, 14.0),
            Align2::CENTER_CENTER,
            name,
            FontId::new(theme::type_size::SECTION * scale, theme::heading_family()),
            roles().strip_text,
        );
    } else if kind == StripKind::Group {
        let galley = ui.painter().layout_job(super::super::view::elided(
            name.strip_prefix("Group ").unwrap_or(name),
            13.0 * scale,
            roles().strip_text,
            96.0 * scale,
            1,
        ));
        let pos = at(54.0, 14.0) - galley.size() / 2.0;
        ui.painter().galley(pos, galley, roles().strip_text);
    } else {
        text(ui, at(54.0, 14.0), name, 13.0 * scale, roles().strip_text);
    }
    let summary_rect = Rect::from_min_size(at(6.0, 23.0), Vec2::new(96.0, 16.0) * scale);
    ui.put(
        summary_rect,
        egui::Label::new(
            egui::RichText::new(summary)
                .size(11.0 * scale)
                .color(strip_muted()),
        )
        .truncate(),
    )
    .hover_hint(detail);
    let value_rect = Rect::from_min_size(at(8.0, 42.0), Vec2::new(92.0, 22.0) * scale);
    gain_value(ui, value_rect, scale, name, gain)
}

fn strip_header_display(
    ui: &mut egui::Ui,
    rect: Rect,
    scale: f32,
    identity: (&str, &str, &str),
    kind: StripKind,
    gain: &mut f32,
) -> bool {
    let at = |x: f32, y: f32| rect.min + Vec2::new(x, y) * scale;
    let (name, mut summary, detail) = identity;
    let (title, title_x, title_size, value_x, value_w) = match kind {
        StripKind::Master => (name, 11.5, 9.5, 47.0, 50.0),
        StripKind::Group => {
            summary = name.strip_prefix("Group ").unwrap_or(name);
            ("Grp", 11.5, 9.5, 34.0, 63.0)
        }
        StripKind::Track => (
            name.strip_prefix("Track ").unwrap_or(name),
            13.0,
            11.0,
            34.0,
            63.0,
        ),
    };
    let title_color = if kind == StripKind::Master {
        theme::HARDWARE_LIT
    } else {
        theme::HARDWARE_LEGEND
    };
    let display = open_strip_display(
        ui,
        rect,
        scale,
        title,
        title_x,
        title_size * scale,
        title_color,
    );
    let value_rect = Rect::from_min_size(at(value_x, 8.5), Vec2::new(value_w, 17.0) * scale);
    let changed = gain_value(ui, value_rect, scale, name, gain);
    let summary_color = if kind == StripKind::Master && summary == "Bypassed" {
        theme::HARDWARE_AMBER
    } else {
        theme::HARDWARE_LEGEND_DIM
    };
    paint_display_subtitle(ui, rect, [scale, 9.0], summary_color, summary, Some(detail));
    hardware::display::glass(ui, display, hardware::display::WELL_RADIUS * scale);
    changed
}

fn open_strip_display(
    ui: &egui::Ui,
    rect: Rect,
    scale: f32,
    title: &str,
    title_x: f32,
    title_size: f32,
    title_color: Color32,
) -> Rect {
    let at = |x: f32, y: f32| rect.min + Vec2::new(x, y) * scale;
    let display = Rect::from_min_size(at(8.0, 8.0), Vec2::new(92.0, 36.0) * scale);
    hardware::display::recess(
        ui.painter(),
        display,
        hardware::display::WELL_RADIUS * scale,
    );
    ui.painter().text(
        at(title_x, 17.0),
        Align2::LEFT_CENTER,
        title,
        FontId::new(title_size, theme::value_family()),
        title_color,
    );
    display
}

fn paint_display_subtitle(
    ui: &mut egui::Ui,
    rect: Rect,
    [scale, size]: [f32; 2],
    color: Color32,
    text: &str,
    hint: Option<&str>,
) {
    let subtitle_rect = Rect::from_min_size(
        rect.min + Vec2::new(12.0, 26.0) * scale,
        Vec2::new(84.0, 15.0) * scale,
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(subtitle_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            let response = ui.add(
                egui::Label::new(
                    egui::RichText::new(text)
                        .font(FontId::new(size * scale, theme::value_family()))
                        .color(color),
                )
                .truncate(),
            );
            if let Some(hint) = hint {
                response.hover_hint(hint);
            }
        },
    );
}

pub(super) fn panel_groove(ui: &egui::Ui, rect: Rect, y: f32, scale: f32) {
    hardware::panel::groove_h(
        ui.painter(),
        (rect.left() + 8.0 * scale)..=(rect.right() - 8.0 * scale),
        rect.top() + y * scale,
    );
}

fn strip(
    ui: &mut egui::Ui,
    scale: f32,
    height: f32,
    identity: (&str, &str, &str),
    gain: &mut f32,
    accent: Option<Color32>,
    controls: Controls<'_>,
) -> bool {
    let name = identity.0;
    let rect = strip_frame(ui, scale, height, false);
    paint_strip_accent(ui.painter(), rect, scale, accent);
    let at = |x: f32, y: f32| rect.min + Vec2::new(x, y) * scale;
    let mut changed = strip_header(ui, rect, scale, identity, controls.kind(), gain);
    let hardware = theme::hardware();
    // Leave room for the cap at silence above the send knobs.
    let top = if hardware { 68.0 } else { 84.0 };
    let bottom = height / scale - if hardware { 160.0 } else { 152.0 };
    let [left, right] = if hardware { [26.0, 54.0] } else { [18.0, 50.0] };
    let rail = Rect::from_min_max(at(left, top), at(right, bottom));
    changed |= gain_rail(ui, scale, rail, name, gain);
    let zero_y = egui::lerp(rail.bottom()..=rail.top(), gain_fraction(1.0));
    paint_fader_scale(ui, rail, zero_y, scale);
    let unity_rect = unity_button_rect(rect, zero_y, scale, hardware);
    if unity_button(ui, unity_rect, scale, name) {
        changed |= *gain != 1.0;
        *gain = 1.0;
    }
    strip_controls_footer(ui, scale, height, rect, name, controls) || changed
}

fn paint_strip_accent(painter: &egui::Painter, rect: Rect, scale: f32, accent: Option<Color32>) {
    if let Some(accent) = accent {
        painter.rect_filled(
            Rect::from_min_max(
                rect.min + Vec2::new(6.0, 2.0) * scale,
                Pos2::new(rect.right() - 6.0 * scale, rect.top() + 4.5 * scale),
            ),
            1.0 * scale,
            accent.gamma_multiply(0.85),
        );
    }
}

fn strip_controls_footer(
    ui: &mut egui::Ui,
    scale: f32,
    height: f32,
    rect: Rect,
    name: &str,
    controls: Controls<'_>,
) -> bool {
    match controls {
        Controls::Master { state, bypassed } => {
            master_footer(ui, rect, scale, height / scale, state, bypassed);
            false
        }
        Controls::Group {
            group,
            solo_elsewhere,
            select_group,
        } => super::group_strip::group_controls(
            ui,
            scale,
            height,
            rect,
            group,
            solo_elsewhere,
            select_group,
        ),
        Controls::Track(track) => track_controls(ui, scale, height, rect, name, track),
    }
}

fn unity_button_rect(rect: Rect, zero_y: f32, scale: f32, hardware: bool) -> Rect {
    let (x, size) = if hardware {
        (91.0, Vec2::new(18.0, 14.0))
    } else {
        (79.0, Vec2::new(44.0, 16.0))
    };
    Rect::from_center_size(Pos2::new(rect.left() + x * scale, zero_y), size * scale)
}

fn master_footer(
    ui: &mut egui::Ui,
    rect: Rect,
    scale: f32,
    foot: f32,
    state: MasterState<'_>,
    bypassed: &mut bool,
) {
    let at = |x: f32, y: f32| rect.min + Vec2::new(x, y) * scale;
    if theme::hardware() {
        panel_groove(ui, rect, foot - 136.0, scale);
    }
    // Where a track has its sends, pan, and state, Master meters the output:
    // the true-peak bar, the highest peak, and the OVER lamp.
    super::super::master::strip_meter(
        ui,
        [
            Rect::from_min_size(at(8.0, foot - 124.0), Vec2::new(92.0, 10.0) * scale),
            Rect::from_min_size(at(8.0, foot - 106.0), Vec2::new(92.0, 16.0) * scale),
            Rect::from_center_size(at(54.0, foot - 74.0), Vec2::new(54.0, 22.0) * scale),
        ],
        state.metering,
        roles().strip_text,
    );
    // Bottom-aligned with the Edit buttons on return strips and the lower
    // switch row on track strips.
    let footer_y = foot - if theme::hardware() { 31.0 } else { 28.0 };
    *bypassed = bypass_button(
        ui,
        Rect::from_min_size(at(14.0, footer_y), Vec2::new(80.0, 24.0) * scale),
        scale,
        state.bypass,
    );
}

/// A track strip's sends, pan, state, and switches under its fader. Returns
/// whether the track's mix changed.
fn track_controls(
    ui: &mut egui::Ui,
    scale: f32,
    height: f32,
    rect: Rect,
    name: &str,
    controls: TrackControls<'_>,
) -> bool {
    let mut changed = false;
    let foot = height / scale;
    let TrackControls {
        mix,
        silence,
        automated,
        pan_automated,
        eq_on,
        open_eq,
    } = controls;
    changed |= track_sends(ui, rect, scale, foot, name, mix, automated);
    changed |= track_pan(ui, rect, scale, foot, name, mix, pan_automated);
    let tone = match silence {
        Some(Silence::Muted | Silence::NoOutput) => StatusTone::Alert,
        Some(Silence::SoloElsewhere | Silence::GroupMuted) => StatusTone::Passive,
        None => StatusTone::Normal,
    };
    let status_y = if theme::hardware() {
        foot - 69.0
    } else {
        foot - 72.0
    };
    paint_status_display(
        ui,
        rect,
        scale,
        status_y,
        &track_state(silence, pan_automated, mix.pan),
        tone,
    );
    changed | track_switches(ui, rect, [scale, foot], name, mix, eq_on, open_eq)
}

fn track_switches(
    ui: &mut egui::Ui,
    rect: Rect,
    [scale, foot]: [f32; 2],
    name: &str,
    mix: &mut TrackMix,
    eq_on: bool,
    open_eq: &mut bool,
) -> bool {
    let at = |x: f32, y: f32| rect.min + Vec2::new(x, y) * scale;
    let (side_w, key_h, row1_y, row2_y) = if theme::hardware() {
        (28.0, 18.0, foot - 48.0, foot - 25.0)
    } else {
        (26.0, 24.0, foot - 56.0, foot - 28.0)
    };
    let mut changed = false;
    // The EQ button completes the row of Mute and Solo, above polarity.
    if eq_button(
        ui,
        Rect::from_min_size(at(8.0, row1_y), Vec2::new(side_w, key_h) * scale),
        scale,
        name,
        eq_on,
    ) {
        *open_eq = true;
    }
    for (switch, x, on) in [
        (TrackSwitch::Mute, 40.0, &mut mix.muted),
        (TrackSwitch::Solo, 72.0, &mut mix.solo),
    ] {
        changed |= switch_button(
            ui,
            Rect::from_min_size(at(x, row1_y), Vec2::new(28.0, key_h) * scale),
            scale,
            name,
            switch,
            on,
        );
    }
    changed |= polarity_button(
        ui,
        Rect::from_min_size(at(8.0, row2_y), Vec2::new(side_w, key_h) * scale),
        scale,
        name,
        &mut mix.polarity_inverted,
    );
    for (switch, x, on) in [
        (TrackSwitch::Left, 40.0, &mut mix.left_enabled),
        (TrackSwitch::Right, 72.0, &mut mix.right_enabled),
    ] {
        changed |= switch_button(
            ui,
            Rect::from_min_size(at(x, row2_y), Vec2::new(28.0, key_h) * scale),
            scale,
            name,
            switch,
            on,
        );
    }
    changed
}

/// The return of one FX bus: its effect, return level, input and limiter
/// switches, and a button that opens it on the FX returns board. An
/// `automated` return has a return lane, which sets the level while the
/// song plays; its knob is ringed. Returns whether the bus changed and
/// whether Edit was pressed.
fn return_strip(
    ui: &mut egui::Ui,
    scale: f32,
    height: f32,
    index: usize,
    bus: &mut FxBus,
    automated: bool,
) -> (bool, bool) {
    let name = format!("FX {}", index + 1);
    let rect = strip_frame(ui, scale, height, true);
    let at = |x: f32, y: f32| rect.min + Vec2::new(x, y) * scale;
    let hardware = theme::hardware();
    if hardware {
        return_header_display(ui, rect, scale, &name, bus, automated);
    } else {
        text(ui, at(54.0, 14.0), &name, 13.0 * scale, roles().legend);
        text(
            ui,
            at(54.0, 31.0),
            bus.module.label(),
            11.0 * scale,
            roles().muted,
        );
    }
    let before = *bus;
    let mut level = bus.return_level;
    let dial_size = controls::DialSize::Large(44.0).diameter() * scale;
    send_knob(
        ui,
        Rect::from_center_size(at(54.0, 82.0), Vec2::splat(dial_size)),
        scale,
        &format!("{name} return level"),
        &mut level,
        automated,
    );
    bus.return_level = level;
    if hardware {
        paint_status_display(
            ui,
            rect,
            scale,
            125.0,
            &return_state(bus, automated),
            StatusTone::Normal,
        );
        panel_groove(ui, rect, 144.0, scale);
    } else {
        text(
            ui,
            at(54.0, 116.0),
            &return_state(bus, automated),
            11.0 * scale,
            roles().muted,
        );
    }
    let [y1, y2] = if hardware {
        [156.0, 186.0]
    } else {
        [136.0, 164.0]
    };
    bus_switches(
        ui,
        [
            Rect::from_min_size(at(14.0, y1), Vec2::new(80.0, 22.0) * scale),
            Rect::from_min_size(at(14.0, y2), Vec2::new(80.0, 22.0) * scale),
        ],
        Look::Strip(scale),
        &name,
        bus,
    );
    let footer_y = height / scale - if hardware { 31.0 } else { 28.0 };
    let edit = edit_button(
        ui,
        Rect::from_min_size(at(14.0, footer_y), Vec2::new(80.0, 24.0) * scale),
        scale,
        &name,
    );
    (*bus != before, edit)
}

fn return_header_display(
    ui: &mut egui::Ui,
    rect: Rect,
    scale: f32,
    name: &str,
    bus: &FxBus,
    automated: bool,
) {
    let at = |x: f32, y: f32| rect.min + Vec2::new(x, y) * scale;
    let display = open_strip_display(
        ui,
        rect,
        scale,
        name,
        13.0,
        11.0 * scale,
        theme::HARDWARE_LEGEND,
    );
    let level = if automated {
        "Auto".to_owned()
    } else {
        format!("{:.0}%", bus.return_level * 100.0)
    };
    ui.painter().text(
        at(95.0, 17.0),
        Align2::RIGHT_CENTER,
        &level,
        FontId::new(10.5 * scale, theme::value_family()),
        theme::HARDWARE_VALUE,
    );
    paint_display_subtitle(
        ui,
        rect,
        [scale, 9.0],
        theme::HARDWARE_LEGEND_DIM,
        bus.module.label(),
        None,
    );
    hardware::display::glass(ui, display, hardware::display::WELL_RADIUS * scale);
}

pub(super) fn paint_status_display(
    ui: &mut egui::Ui,
    rect: Rect,
    scale: f32,
    y: f32,
    message: &str,
    tone: StatusTone,
) {
    let center = rect.min + Vec2::new(54.0, y) * scale;
    if !theme::hardware() {
        let ink = if tone == StatusTone::Alert {
            roles().strip_text
        } else {
            strip_muted()
        };
        text(ui, center, message, 11.0 * scale, ink);
        return;
    }
    let display = Rect::from_center_size(center, Vec2::new(92.0, 15.0) * scale);
    hardware::display::recess(
        ui.painter(),
        display,
        hardware::display::WELL_RADIUS * scale,
    );
    let ink = match tone {
        StatusTone::Alert => theme::HARDWARE_AMBER,
        StatusTone::Passive => theme::HARDWARE_AMBER.gamma_multiply(0.68),
        StatusTone::Normal => theme::HARDWARE_LEGEND_DIM,
    };
    ui.painter().text(
        display.center(),
        Align2::CENTER_CENTER,
        message,
        FontId::new(9.0 * scale, theme::value_family()),
        ink,
    );
    hardware::display::glass(ui, display, hardware::display::WELL_RADIUS * scale);
}

fn paint_fader_scale(ui: &egui::Ui, rail: Rect, zero_y: f32, scale: f32) {
    if theme::hardware() {
        paint_hardware_fader_scale(ui, rail, scale);
        return;
    }
    let muted = strip_muted();
    // Each label is centred on its level. The labels carry no ticks: a tick
    // before a minus sign read as a second minus.
    for (db, label) in [(12.0, "+12"), (-12.0, "−12"), (-24.0, "−24")] {
        let y = egui::lerp(
            rail.bottom()..=rail.top(),
            gain_fraction(db_to_amplitude(db)),
        );
        ui.painter().text(
            Pos2::new(rail.right() + 4.0 * scale, y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(9.5 * scale),
            muted,
        );
    }
    ui.painter().text(
        Pos2::new(rail.right() + 4.0 * scale, rail.bottom()),
        Align2::LEFT_CENTER,
        "−inf",
        FontId::proportional(9.5 * scale),
        muted,
    );
    ui.painter().text(
        Pos2::new(rail.left() - 4.0 * scale, zero_y),
        Align2::RIGHT_CENTER,
        "0",
        FontId::proportional(9.5 * scale),
        roles().strip_text,
    );
}

/// The labelled gains of the fader scale, as rail fractions from its bottom.
fn fader_marks() -> [(f32, &'static str); 5] {
    [
        (gain_fraction(db_to_amplitude(12.0)), "+12"),
        (gain_fraction(1.0), "0"),
        (gain_fraction(db_to_amplitude(-12.0)), "−12"),
        (gain_fraction(db_to_amplitude(-24.0)), "−24"),
        (0.0, "−inf"),
    ]
}

fn paint_hardware_fader_scale(ui: &egui::Ui, rail: Rect, scale: f32) {
    let painter = ui.painter();
    let fx = rail.center().x;
    let marks = fader_marks();
    for step in 0..=20 {
        let even = step as f32 / 20.0;
        let mark = marks.iter().find(|(at, _)| (even - at).abs() < 0.025);
        let major = mark.is_some();
        // A labelled tick moves to its label's exact gain.
        let fraction = mark.map_or(even, |(at, _)| *at);
        let y = egui::lerp(rail.bottom()..=rail.top(), fraction);
        let outer = if major { 16.5 } else { 13.5 } * scale;
        let inner = 9.0 * scale;
        let alpha = if major { FADER_MAJOR_TICK_ALPHA } else { 0.13 };
        let stroke = Stroke::new(1.0 * scale, theme::HARDWARE_LEGEND.gamma_multiply(alpha));
        painter.hline((fx - outer)..=(fx - inner), y, stroke);
        painter.hline((fx + inner)..=(fx + outer), y, stroke);
    }
    let label_x = fx + 20.0 * scale;
    for (fraction, label) in marks {
        let y = egui::lerp(rail.bottom()..=rail.top(), fraction);
        let ink = if label == "0" {
            theme::HARDWARE_LEGEND
        } else {
            theme::HARDWARE_LEGEND_DIM
        };
        painter.text(
            Pos2::new(label_x, y),
            Align2::LEFT_CENTER,
            label,
            FontId::new(9.5 * scale, theme::print_family()),
            ink,
        );
    }
}

fn track_sends(
    ui: &mut egui::Ui,
    rect: Rect,
    scale: f32,
    foot: f32,
    name: &str,
    mix: &mut TrackMix,
    automated: [bool; BUSES],
) -> bool {
    let at = |x: f32, y: f32| rect.min + Vec2::new(x, y) * scale;
    let mut changed = false;
    if !theme::hardware() {
        for (bus, send) in mix.sends.iter_mut().enumerate() {
            let x = 15.0 + bus as f32 * 26.0;
            changed |= send_knob(
                ui,
                Rect::from_center_size(at(x, foot - 123.0), Vec2::splat(13.0 * scale)),
                scale,
                &format!("{name} send FX {}", bus + 1),
                send,
                automated[bus],
            );
        }
        return changed;
    }
    panel_groove(ui, rect, foot - 136.0, scale);
    let side = controls::DialSize::Small(16.0).diameter() * scale;
    for (bus, send) in mix.sends.iter_mut().enumerate() {
        let x = 18.0 + bus as f32 * 24.0;
        changed |= send_knob(
            ui,
            Rect::from_center_size(at(x, foot - 122.0), Vec2::splat(side)),
            scale,
            &format!("{name} send FX {}", bus + 1),
            send,
            automated[bus],
        );
        let color = if *send > 0.0 {
            theme::HARDWARE_LEGEND
        } else {
            theme::HARDWARE_LEGEND_DIM
        };
        ui.painter().text(
            at(x, foot - 107.0),
            Align2::CENTER_CENTER,
            format!("{}", bus + 1),
            FontId::new(10.0 * scale, theme::print_family()),
            color,
        );
    }
    changed
}

fn track_pan(
    ui: &mut egui::Ui,
    rect: Rect,
    scale: f32,
    foot: f32,
    name: &str,
    mix: &mut TrackMix,
    pan_automated: bool,
) -> bool {
    let at = |x: f32, y: f32| rect.min + Vec2::new(x, y) * scale;
    let (pan_rect, center_rect) = if theme::hardware() {
        (
            Rect::from_min_size(at(8.0, foot - 100.0), Vec2::new(70.0, 16.0) * scale),
            Rect::from_center_size(at(91.0, foot - 92.0), Vec2::new(18.0, 14.0) * scale),
        )
    } else {
        (
            Rect::from_min_size(at(8.0, foot - 116.0), Vec2::new(92.0, 16.0) * scale),
            Rect::from_center_size(at(54.0, foot - 90.0), Vec2::new(40.0, 14.0) * scale),
        )
    };
    let mut changed = pan_slider(ui, pan_rect, scale, name, &mut mix.pan, pan_automated);
    if center_button(ui, center_rect, scale, name) {
        changed |= mix.pan != 0.0;
        mix.pan = 0.0;
    }
    changed
}

/// A return's state: "Return automated" while its lane sets the level, else
/// the level.
fn return_state(bus: &FxBus, automated: bool) -> String {
    if automated {
        "Return automated".to_string()
    } else {
        format!("Return {:.0}%", bus.return_level * 100.0)
    }
}

/// A track's state: why it is silent, else its pan: Muted, No output,
/// Solo elsewhere, Pan automated, or the pan position.
fn track_state(silence: Option<Silence>, pan_automated: bool, pan: f32) -> String {
    match silence {
        Some(Silence::Muted) => "Muted".into(),
        Some(Silence::GroupMuted) => "Group muted".into(),
        Some(Silence::NoOutput) => "No output".into(),
        Some(Silence::SoloElsewhere) => "Solo elsewhere".into(),
        None if pan_automated => "Pan automated".into(),
        None => pan_description(pan),
    }
}
