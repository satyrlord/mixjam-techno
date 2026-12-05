use super::super::*;
use super::*;

pub(crate) fn drive_workspace(
    ui: &mut egui::Ui,
    area: Rect,
    bus: &mut FxBus,
    skin: BaySkin,
    ducker_open: bool,
) {
    let (drive_bay, scope_bay, tone_bay) = top_and_mid_bays(area);
    let grid = DialGrid::row(3, 136.0, 114.0);

    super::super::master::paint_deep_edit_bay(
        ui,
        drive_bay,
        "Drive & Curve",
        skin.motif,
        skin.active,
        skin.seed,
        Some(&grid_cells(drive_bay, grid, 3)),
    );
    paint_inactive_bay_tag(ui, drive_bay, skin);
    if let Module::EmberformDrive(drive) = &mut bus.module {
        let mut points = [0.0_f32; 65];
        Session::fx_drive_curve(drive, &mut points);
        scope_frame_state(ui, scope_bay, "Transfer Curve", &points, skin.scope_state());
        choice(
            ui,
            Rect::from_min_size(
                drive_bay.min + Vec2::new(14.0, 28.0),
                Vec2::new(136.0, 24.0),
            ),
            &format!("{PREFIX} drive type"),
            &mut drive.shape,
            &DistortionShape::ALL.map(|s| (s, s.label())),
            "Select wave-shaper or bitcrusher model.",
        );
        bus_switch(
            ui,
            drive_bay.min + Vec2::new(164.0, 29.0),
            &format!("{PREFIX} level match"),
            "Level match",
            &mut drive.level_match,
            "Equalize output loudness to match driven input.",
            false,
        );
    }
    draw_dial_grid(
        ui,
        drive_bay,
        grid,
        bus,
        &[
            Slot::Drive(DistortionParam::Drive),
            Slot::Drive(DistortionParam::Asymmetry),
            Slot::Drive(DistortionParam::Width),
        ],
    );

    draw_bay_dials(
        ui,
        tone_bay,
        "Tone, Bitcrush & Output",
        skin,
        DialGrid::mid_row(6, 122.0),
        bus,
        &[
            Slot::Drive(DistortionParam::LowCut),
            Slot::Drive(DistortionParam::HighCut),
            Slot::Drive(DistortionParam::Bits),
            Slot::Drive(DistortionParam::CrushRate),
            Slot::Drive(DistortionParam::Output),
            Slot::Return,
        ],
    );

    ducker_bay(ui, area, bus, skin, ducker_open);
}

pub(crate) fn delay_workspace(
    ui: &mut egui::Ui,
    area: Rect,
    bus: &mut FxBus,
    bpm: f64,
    skin: BaySkin,
    ducker_open: bool,
) {
    let (time_bay, scope_bay, tone_bay) = top_and_mid_bays(area);
    let grid = DialGrid::row(4, 112.0, 116.0);

    super::super::master::paint_deep_edit_bay(
        ui,
        time_bay,
        "Time & Feedback",
        skin.motif,
        skin.active,
        skin.seed,
        Some(&grid_cells(time_bay, grid, 4)),
    );
    paint_inactive_bay_tag(ui, time_bay, skin);
    // The timing, character, and ping-pong controls sit in one strip above the split sub-bays.
    if let Module::EchoformDelay(delay) = &mut bus.module {
        let mut sync = delay.mode == TimeMode::Sync;
        bus_switch(
            ui,
            time_bay.min + Vec2::new(12.0, 26.0),
            &format!("{PREFIX} sync"),
            "Sync",
            &mut sync,
            "Lock delay times to project tempo divisions.",
            false,
        );
        delay.mode = if sync { TimeMode::Sync } else { TimeMode::Free };
        let link_before = delay.link_times;
        bus_switch(
            ui,
            time_bay.min + Vec2::new(82.0, 26.0),
            &format!("{PREFIX} link times"),
            "Link L/R",
            &mut delay.link_times,
            "Keep left and right delay times matched.",
            false,
        );
        if delay.link_times && !link_before {
            delay.time_ms_r = delay.time_ms_l;
            delay.division_r = delay.division_l;
        }
        ui.painter().text(
            time_bay.min + Vec2::new(172.0, 36.0),
            Align2::LEFT_CENTER,
            "Mode",
            FontId::proportional(10.5),
            roles().legend.gamma_multiply(0.85),
        );
        let hint = "Feedback saturation and character.";
        key_strip(
            ui,
            KeyStrip {
                rect: Rect::from_min_size(
                    time_bay.min + Vec2::new(208.0, 26.0),
                    Vec2::new(160.0, 22.0),
                ),
                vertical: false,
                name: &format!("{PREFIX} delay character"),
                accent: skin.accent,
            },
            &mut delay.character,
            &[
                (DelayCharacter::Digital, "Digital", hint),
                (DelayCharacter::Analog, "Analog", hint),
                (DelayCharacter::Tape, "Tape", hint),
            ],
        );
        bus_switch(
            ui,
            time_bay.min + Vec2::new(380.0, 26.0),
            &format!("{PREFIX} ping-pong"),
            "Ping-pong",
            &mut delay.ping_pong,
            "Alternate echoes across stereo channels.",
            false,
        );
    }
    time_dials(ui, time_bay, grid, bus);

    draw_bay_dials(
        ui,
        tone_bay,
        "Tone, Smear, Mod & Output",
        skin,
        DialGrid::mid_row(9, 84.0),
        bus,
        &[
            Slot::Delay(DelayParam::LowCut),
            Slot::Delay(DelayParam::HighCut),
            Slot::Delay(DelayParam::FilterResonance),
            Slot::Delay(DelayParam::Smear),
            Slot::Delay(DelayParam::ModRate),
            Slot::Delay(DelayParam::ModDepth),
            Slot::Delay(DelayParam::Width),
            Slot::Delay(DelayParam::Output),
            Slot::Return,
        ],
    );

    ducker_bay(ui, area, bus, skin, ducker_open);

    if let Module::EchoformDelay(delay) = &bus.module {
        let mut taps = [(0.0_f32, 0.0_f32, 0.0_f32); 32];
        let count = Session::fx_delay_taps(delay, bpm, &mut taps);
        delay_scope_frame_state(
            ui,
            scope_bay,
            "Tap & Decay",
            &taps[..count],
            delay.ping_pong,
            skin.scope_state(),
        );
    }
}

/// Time L, Time R, Feedback, and Drive in the upper delay bay.
pub(crate) fn time_dials(ui: &mut egui::Ui, time_bay: Rect, grid: DialGrid, bus: &mut FxBus) {
    let slots = [
        Slot::Delay(DelayParam::TimeL),
        Slot::Delay(DelayParam::TimeR),
        Slot::Delay(DelayParam::Feedback),
        Slot::Delay(DelayParam::Drive),
    ];
    let sync = matches!(
        &bus.module,
        Module::EchoformDelay(delay) if delay.mode == TimeMode::Sync
    );
    let first_well_w = if sync { DIVISION_WELL_W } else { WELL.x };
    paint_row_readouts(ui, time_bay, grid, slots.len(), first_well_w);
    for (index, slot) in slots.iter().enumerate() {
        let positions = grid_positions(time_bay, grid, index, slots.len());
        time_dial_entry(ui, positions, slot, bus);
    }
}

pub(crate) fn time_dial_entry(
    ui: &mut egui::Ui,
    positions: [Pos2; 3],
    slot: &Slot,
    bus: &mut FxBus,
) {
    match (time_side(slot), &mut bus.module) {
        (Some(side), Module::EchoformDelay(delay)) if delay.mode == TimeMode::Sync => {
            synced_time_slot(ui, positions, side, delay);
        }
        _ => dial_slot(ui, positions, PREFIX, bus, slot, DialPlacement::DeepEdit),
    }
}

/// The channel whose time `slot` sets, if it is a time dial.
pub(crate) fn time_side(slot: &Slot) -> Option<Side> {
    match slot {
        Slot::Delay(DelayParam::TimeL) => Some(Side::Left),
        Slot::Delay(DelayParam::TimeR) => Some(Side::Right),
        _ => None,
    }
}

/// One channel's time dial in Sync mode.
pub(crate) fn synced_time_slot(
    ui: &mut egui::Ui,
    positions: [Pos2; 3],
    side: Side,
    delay: &mut Echoform,
) {
    let at = SyncedTime {
        positions,
        well: DIVISION_WELL_W,
        full: true,
        size: controls::DialSize::Large(40.0),
        side,
        label: if side == Side::Left {
            "Time L"
        } else {
            "Time R"
        },
    };
    // The right time follows the left while the two are linked.
    let enabled = side == Side::Left || !delay.link_times;
    ui.add_enabled_ui(enabled, |ui| synced_time_dial(ui, at, PREFIX, delay));
}

pub(crate) fn reverb_workspace(
    ui: &mut egui::Ui,
    area: Rect,
    bus: &mut FxBus,
    skin: BaySkin,
    ducker_open: bool,
) {
    let (space_bay, scope_bay, tone_bay) = top_and_mid_bays(area);
    let grid = DialGrid::two_row(5, 92.0, 74.0, 80.0);

    super::super::master::paint_deep_edit_bay(
        ui,
        space_bay,
        "Space, Damping & Shimmer",
        skin.motif,
        skin.active,
        skin.seed,
        Some(&grid_cells(space_bay, grid, 9)),
    );
    paint_inactive_bay_tag(ui, space_bay, skin);
    reverb_switches(ui, space_bay, grid, bus, skin.accent);
    draw_dial_grid(
        ui,
        space_bay,
        grid,
        bus,
        &[
            Slot::Reverb(ReverbParam::PreDelay),
            Slot::Reverb(ReverbParam::Decay),
            Slot::Reverb(ReverbParam::BassMult),
            Slot::Reverb(ReverbParam::TrebleMult),
            Slot::Reverb(ReverbParam::Size),
            Slot::Reverb(ReverbParam::LateBalance),
            Slot::Reverb(ReverbParam::Diffusion),
            Slot::Reverb(ReverbParam::Density),
            Slot::Reverb(ReverbParam::ShimmerAmount),
        ],
    );

    draw_bay_dials(
        ui,
        tone_bay,
        "Tone, Modulation & Output",
        skin,
        DialGrid::mid_row(8, 94.0),
        bus,
        &[
            Slot::Reverb(ReverbParam::LowCut),
            Slot::Reverb(ReverbParam::HighCut),
            Slot::Reverb(ReverbParam::ModRate),
            Slot::Reverb(ReverbParam::ModDepth),
            Slot::Reverb(ReverbParam::Drive),
            Slot::Reverb(ReverbParam::Width),
            Slot::Reverb(ReverbParam::Output),
            Slot::Return,
        ],
    );

    ducker_bay(ui, area, bus, skin, ducker_open);

    if let Module::AetherformReverb(reverb) = &bus.module {
        let tag = reverb_tag(reverb);
        let profile = Session::fx_reverb_profile(reverb);
        reverb_scope_frame_state(
            ui,
            scope_bay,
            "Decay & Space",
            &tag,
            &profile,
            skin.scope_state(),
        );
    }
}

/// The scope's tag: the space, the character, and the shimmer interval.
pub(crate) fn reverb_tag(reverb: &Aetherform) -> String {
    let character = match reverb.character {
        ReverbCharacter::Natural => "NATURAL",
        ReverbCharacter::Vintage => "VINTAGE",
        ReverbCharacter::Bloom => "BLOOM",
    };
    let mut tag = format!(
        "{} · {character}",
        reverb.space_model.label().to_uppercase()
    );
    if reverb.shimmer_enabled {
        tag.push_str(&format!(" +{}", reverb.shimmer_interval_semitones));
    }
    tag
}

pub(crate) struct ReverbSwitchRow {
    space_label_x: f32,
    space_x: f32,
    space_w: f32,
    tone_label_x: f32,
    tone_x: f32,
    tone_w: f32,
    early_x: f32,
    shimmer_x: f32,
}

impl ReverbSwitchRow {
    const CLASSIC: Self = Self {
        space_label_x: 12.0,
        space_x: 46.0,
        space_w: 146.0,
        tone_label_x: 200.0,
        tone_x: 228.0,
        tone_w: 120.0,
        early_x: 354.0,
        shimmer_x: 416.0,
    };

    const HARDWARE: Self = Self {
        space_label_x: 10.0,
        space_x: 42.0,
        space_w: 156.0,
        tone_label_x: 204.0,
        tone_x: 230.0,
        tone_w: 130.0,
        early_x: 366.0,
        shimmer_x: 424.0,
    };
}

/// The selectors and switches along the top of the space bay.
pub(crate) fn reverb_switches(
    ui: &mut egui::Ui,
    space_bay: Rect,
    grid: DialGrid,
    bus: &mut FxBus,
    accent: Color32,
) {
    let Module::AetherformReverb(reverb) = &mut bus.module else {
        return;
    };
    let layout = if theme::hardware() {
        ReverbSwitchRow::HARDWARE
    } else {
        ReverbSwitchRow::CLASSIC
    };
    let at = |x: f32, w: f32| {
        Rect::from_min_size(space_bay.min + Vec2::new(x, 24.0), Vec2::new(w, 22.0))
    };
    ui.painter().text(
        space_bay.min + Vec2::new(layout.space_label_x, 35.0),
        Align2::LEFT_CENTER,
        "Space",
        FontId::proportional(10.0),
        roles().legend.gamma_multiply(0.85),
    );
    let space = "Acoustic space model.";
    key_strip(
        ui,
        KeyStrip {
            rect: at(layout.space_x, layout.space_w),
            vertical: false,
            name: &format!("{PREFIX} space"),
            accent,
        },
        &mut reverb.space_model,
        &SpaceModel::ALL.map(|m| (m, m.label(), space)),
    );
    ui.painter().text(
        space_bay.min + Vec2::new(layout.tone_label_x, 35.0),
        Align2::LEFT_CENTER,
        "Tone",
        FontId::proportional(10.0),
        roles().legend.gamma_multiply(0.85),
    );
    let tail = "Tail character.";
    key_strip(
        ui,
        KeyStrip {
            rect: at(layout.tone_x, layout.tone_w),
            vertical: false,
            name: &format!("{PREFIX} reverb character"),
            accent,
        },
        &mut reverb.character,
        &[
            (ReverbCharacter::Natural, "Natural", tail),
            (ReverbCharacter::Vintage, "Vintage", tail),
            (ReverbCharacter::Bloom, "Bloom", tail),
        ],
    );
    bus_switch(
        ui,
        space_bay.min + Vec2::new(layout.early_x, 25.0),
        &format!("{PREFIX} early reflections"),
        "Early",
        &mut reverb.early_reflections_enabled,
        "Initial room reflections.",
        false,
    );
    bus_switch(
        ui,
        space_bay.min + Vec2::new(layout.shimmer_x, 25.0),
        &format!("{PREFIX} shimmer"),
        "Shimmer",
        &mut reverb.shimmer_enabled,
        "Pitch-shifted tail feedback.",
        false,
    );
    // The interval keys stand in a cleanly padded column beside row 2's Shimmer dial.
    let [knob, _, label] = grid_positions(space_bay, grid, 8, 9);
    let column_left = knob.x + grid.cell_w / 2.0 + 8.0;
    let column_right = space_bay.right() - 12.0;
    ui.painter().text(
        Pos2::new((column_left + column_right) * 0.5, knob.y - 19.0),
        Align2::CENTER_CENTER,
        "Pitch",
        FontId::proportional(9.5),
        roles()
            .legend
            .gamma_multiply(if reverb.shimmer_enabled { 0.85 } else { 0.68 }),
    );
    let column = Rect::from_min_max(
        Pos2::new(column_left, knob.y - 10.0),
        Pos2::new(column_right, (label.y + 13.0).min(space_bay.bottom() - 8.0)),
    );
    let labels: Vec<String> = SHIMMER_INTERVALS.iter().map(|s| format!("+{s}")).collect();
    let options: Vec<(u8, &str, &str)> = SHIMMER_INTERVALS
        .iter()
        .zip(&labels)
        .map(|(s, l)| (*s, l.as_str(), "Shimmer pitch interval in semitones."))
        .collect();
    ui.add_enabled_ui(reverb.shimmer_enabled, |ui| {
        key_strip(
            ui,
            KeyStrip {
                rect: column,
                vertical: true,
                name: &format!("{PREFIX} shimmer interval"),
                accent,
            },
            &mut reverb.shimmer_interval_semitones,
            &options,
        );
    });
}
