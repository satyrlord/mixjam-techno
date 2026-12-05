use super::*;

pub(crate) struct BayControls<'a> {
    kind: PedalKind,
    knobs: &'a [Knob],
    anchors: &'a [(f32, f32)],
    cell_w: f32,
    body: Rect,
    knob_area: Rect,
}

pub(crate) fn deep_knob_size(total: usize, slot: usize) -> controls::DialSize {
    if total <= 3 && slot == 0 {
        controls::DialSize::Medium(32.0)
    } else {
        controls::DialSize::Medium(28.0)
    }
}

pub(crate) fn bay_row_readout_strips(anchors: &[(f32, f32)], well_w: f32) -> Vec<Rect> {
    let mut strips: Vec<(f32, f32, f32)> = Vec::new();
    for &(cx, top) in anchors {
        if let Some((_, min_x, max_x)) =
            strips.last_mut().filter(|(y, _, _)| (*y - top).abs() < 1.0)
        {
            *min_x = (*min_x).min(cx);
            *max_x = (*max_x).max(cx);
        } else {
            strips.push((top, cx, cx));
        }
    }
    strips
        .into_iter()
        .map(|(top, min_x, max_x)| {
            Rect::from_min_max(
                Pos2::new(min_x - well_w / 2.0, top + 58.0 - WELL.y / 2.0),
                Pos2::new(max_x + well_w / 2.0, top + 58.0 + WELL.y / 2.0),
            )
        })
        .collect()
}

pub(crate) fn paint_bay_strip_surfaces(ui: &egui::Ui, strips: Option<&[Rect]>, glass: bool) {
    let Some(strips) = strips else {
        return;
    };
    let radius = super::super::hardware::display::WELL_RADIUS;
    for &strip in strips {
        if glass {
            super::super::hardware::display::glass(ui, strip, radius);
        } else {
            super::super::hardware::display::recess(ui.painter(), strip, radius);
        }
    }
}

pub(crate) fn draw_bay_grid_controls(
    ui: &mut egui::Ui,
    chain: &mut MasterChain,
    bay: &BayControls<'_>,
) {
    let total = bay.anchors.len();
    for (slot, (knob, &(cx, top))) in bay.knobs.iter().zip(bay.anchors).enumerate() {
        let spec = DeepKnobPos {
            cx,
            top,
            cell_w: bay.cell_w,
            size: deep_knob_size(total, slot),
        };
        draw_deep_knob(ui, *knob, spec, chain);
    }
    if bay.kind == PedalKind::Tape
        && let Some(&(cx, top)) = bay.anchors.get(bay.knobs.len())
    {
        draw_deep_tape_speed(ui, cx, top, bay.cell_w, chain);
    }
    if bay.kind == PedalKind::Limiter {
        let style_row = Rect::from_min_max(
            Pos2::new(bay.body.left(), bay.knob_area.bottom() + 4.0),
            bay.body.max,
        );
        limiter_style_selector(ui, style_row, &mut chain.limiter.style);
    }
}

pub(crate) fn draw_bay_controls(ui: &mut egui::Ui, chain: &mut MasterChain, bay: BayControls<'_>) {
    let motif = master_motif(bay.kind);
    let strips =
        theme::hardware().then(|| bay_row_readout_strips(bay.anchors, deep_well(bay.cell_w)));
    ui.scope(|ui| {
        ui.visuals_mut().dark_mode = !motif.light_face;
        ui.visuals_mut().selection.bg_fill = motif.scope_accent();
        paint_bay_strip_surfaces(ui, strips.as_deref(), false);
        theme::with_knob_style(motif.knob, || draw_bay_grid_controls(ui, chain, &bay));
        paint_bay_strip_surfaces(ui, strips.as_deref(), true);
    });
}

pub(crate) fn bay_grid_geometry(
    rect: Rect,
    kind: PedalKind,
    total: usize,
) -> (Rect, Rect, f32, Vec<(f32, f32)>, Vec<Rect>) {
    let cols = if kind == PedalKind::BusCompressor {
        4
    } else {
        total.clamp(1, 5)
    };
    let rows = total.div_ceil(cols).max(1);
    let body = if kind == PedalKind::Limiter {
        Rect::from_min_max(
            rect.min + Vec2::new(16.0, 22.0),
            rect.max - Vec2::new(16.0, 14.0),
        )
    } else {
        Rect::from_min_max(
            rect.min + Vec2::new(10.0, if rows > 1 { 26.0 } else { 22.0 }),
            rect.max - Vec2::splat(10.0),
        )
    };
    let knob_area = if kind == PedalKind::Limiter {
        Rect::from_min_max(body.min, body.max - Vec2::new(0.0, 36.0))
    } else {
        body
    };
    let cell_w = knob_area.width() / cols as f32;
    let cell_h = knob_area.height() / rows as f32;
    // Each dial group sits in the middle of its row, not under the title.
    let inset = ((cell_h - DEEP_DIAL_H) / 2.0).max(0.0);
    let anchors: Vec<(f32, f32)> = (0..total)
        .map(|slot| {
            let (col, row) = (slot % cols, slot / cols);
            (
                knob_area.left() + (col as f32 + 0.5) * cell_w,
                knob_area.top() + row as f32 * cell_h + inset,
            )
        })
        .collect();
    let cells = anchors
        .iter()
        .map(|&(cx, top)| deep_cell(Pos2::new(cx, top + 24.0), top + 77.0, cell_w))
        .collect();
    (body, knob_area, cell_w, anchors, cells)
}

/// The bay's title, with the reason it is silent after it. The status sits
/// beside the title, because the motif art fills the right of the header.
pub(crate) fn bay_title(chain: &MasterChain, kind: PedalKind) -> String {
    if chain.bypass {
        format!("{} · Chain bypassed", name(kind))
    } else if !chain.is_on(kind) {
        format!("{} · Pedal off", name(kind))
    } else {
        name(kind).to_owned()
    }
}

pub(crate) fn parameter_bays(
    ui: &mut egui::Ui,
    rect: Rect,
    kind: PedalKind,
    chain: &mut MasterChain,
) {
    let motif = master_motif(kind);
    let bay_active = chain.runs(kind);
    let knobs = kind.knobs();
    let total = knobs.len() + usize::from(kind == PedalKind::Tape);
    let (body, knob_area, cell_w, anchors, cells) = bay_grid_geometry(rect, kind, total);
    paint_deep_edit_bay(
        ui,
        rect,
        &bay_title(chain, kind),
        motif,
        bay_active,
        kind as u64 + 1,
        Some(&cells),
    );
    draw_bay_controls(
        ui,
        chain,
        BayControls {
            kind,
            knobs,
            anchors: &anchors,
            cell_w,
            body,
            knob_area,
        },
    );
}

pub(crate) fn limiter_style_selector(ui: &mut egui::Ui, rect: Rect, style: &mut LimiterStyle) {
    let text_color = if ui.visuals().dark_mode {
        roles().legend
    } else {
        roles().ink
    };
    let style_font = if theme::hardware() {
        FontId::new(11.0, theme::print_family())
    } else {
        FontId::proportional(11.0)
    };
    ui.painter().text(
        Pos2::new(rect.left() + 6.0, rect.center().y),
        Align2::LEFT_CENTER,
        "Style",
        style_font,
        text_color,
    );
    let strip = Rect::from_min_max(
        Pos2::new(rect.left() + 50.0, rect.center().y - 12.0),
        Pos2::new(rect.right() - 6.0, rect.center().y + 12.0),
    );
    controls::instrument::key_strip(
        ui,
        controls::instrument::KeyStrip {
            rect: strip,
            vertical: false,
            name: "Deep edit Limiter style",
            accent: master_motif(PedalKind::Limiter).scope_accent(),
        },
        style,
        &[
            (
                LimiterStyle::Transparent,
                "Transparent",
                "Clean dual-stage limiting without pre-clipping.",
            ),
            (
                LimiterStyle::Punchy,
                "Punchy",
                "Fast transient recovery with light soft shaving to keep drum snap.",
            ),
            (
                LimiterStyle::Modern,
                "Modern",
                "Tightly linked release and soft micro-shave for dense club loudness.",
            ),
        ],
    );
}

#[derive(Clone, Copy)]
pub(crate) struct DeepKnobPos {
    cx: f32,
    top: f32,
    cell_w: f32,
    size: controls::DialSize,
}

pub(crate) fn draw_deep_knob(
    ui: &mut egui::Ui,
    knob: Knob,
    pos: DeepKnobPos,
    chain: &mut MasterChain,
) {
    let (label, knob_name, hint, format) = face(knob);
    let deep_name = format!("Deep edit {knob_name}");
    let before = decimal(knob.get(chain));
    let mut value = before;
    let positions = [
        Pos2::new(pos.cx, pos.top + 24.0),
        Pos2::new(pos.cx, pos.top + 58.0),
        Pos2::new(pos.cx, pos.top + 77.0),
    ];
    let spec = Dial {
        name: &deep_name,
        label: &label,
        hint,
        range: knob.range(),
        format,
        choices: &[],
        size: pos.size,
    };
    let well_w = deep_well(pos.cell_w);
    if theme::hardware() {
        dial_in_readout(
            ui,
            positions,
            &mut value,
            spec,
            true,
            Vec2::new(well_w, WELL.y),
            10.0,
        );
    } else {
        compact_dial(ui, positions, &mut value, spec, true, well_w);
    }
    if value != before {
        knob.set(chain, value as f32);
    }
}

/// The value well of each compact dial in a Deep Edit grid of `cell_w` columns.
pub(crate) fn deep_well(cell_w: f32) -> f32 {
    (cell_w - 8.0).clamp(44.0, COMPACT_WELL + 10.0)
}

pub(crate) fn draw_deep_tape_speed(
    ui: &mut egui::Ui,
    cx: f32,
    top: f32,
    cell_w: f32,
    chain: &mut MasterChain,
) {
    tape_speed_dial(
        ui,
        [
            Pos2::new(cx, top + 24.0),
            Pos2::new(cx, top + 58.0),
            Pos2::new(cx, top + 77.0),
        ],
        chain,
        "Deep edit Tape speed",
        true,
        Some(deep_well(cell_w)),
    );
}

pub(crate) fn paint_hardware_telemetry_rows(
    ui: &mut egui::Ui,
    rect: Rect,
    rows: &[(&'static str, f32, &'static str)],
) {
    let row_h = 24.0;
    let display = Rect::from_min_max(
        Pos2::new(rect.left() + 12.0, rect.top() + 128.0),
        Pos2::new(
            rect.right() - 12.0,
            rect.top() + 128.0 + rows.len() as f32 * row_h + 4.0,
        ),
    );
    let radius = super::super::hardware::display::WELL_RADIUS;
    super::super::hardware::display::recess(ui.painter(), display, radius);
    let label_font = FontId::new(11.0, theme::print_family());
    let value_font = FontId::new(11.0, theme::value_family());
    for (index, &(label, value, unit)) in rows.iter().enumerate() {
        let top = display.top() + 2.0 + index as f32 * row_h;
        if index > 0 {
            ui.painter().line_segment(
                [
                    Pos2::new(display.left() + 6.0, top),
                    Pos2::new(display.right() - 6.0, top),
                ],
                Stroke::new(1.0_f32, Color32::from_white_alpha(18)),
            );
        }
        let y = top + row_h * 0.5;
        ui.painter().text(
            Pos2::new(display.left() + 8.0, y),
            Align2::LEFT_CENTER,
            label,
            label_font.clone(),
            theme::HARDWARE_LEGEND.gamma_multiply(0.84),
        );
        let text = format_telemetry(label, value, unit);
        let hot = unit == "dBTP" && value > OVER_DBTP;
        ui.painter().text(
            Pos2::new(display.right() - 8.0, y),
            Align2::RIGHT_CENTER,
            &text,
            value_font.clone(),
            if hot {
                theme::HARDWARE_CORAL
            } else {
                theme::HARDWARE_VALUE
            },
        );
        let row_rect = Rect::from_min_size(
            Pos2::new(display.left(), top),
            Vec2::new(display.width(), row_h),
        );
        name_telemetry_readout(ui, row_rect, label, &text);
    }
    super::super::hardware::display::glass(ui, display, radius);
}

pub(crate) fn name_telemetry_readout(ui: &egui::Ui, row_rect: Rect, label: &str, text: &str) {
    let readout = ui.interact(
        row_rect,
        ui.id().with(("deep-meter", label)),
        Sense::hover(),
    );
    named(
        &readout,
        egui::WidgetType::Label,
        &format!("{label}: {text}"),
    );
    readout.hover_hint(telemetry_hint(label));
}

pub(crate) fn telemetry_column(
    ui: &mut egui::Ui,
    rect: Rect,
    kind: PedalKind,
    chain: &mut MasterChain,
    metering: &Metering,
) {
    controls::instrument::bay(
        ui,
        rect,
        "Master telemetry",
        master_motif(kind).scope_accent(),
        false,
    );
    trim_dial(
        ui,
        [54.0, 94.0, 115.0].map(|y| Pos2::new(rect.center().x, rect.top() + y)),
        chain,
        "Deep edit Trim",
    );
    let rows: Vec<_> = telemetry_rows(kind, metering).collect();
    if theme::hardware() {
        paint_hardware_telemetry_rows(ui, rect, &rows);
    } else {
        for (index, (label, value, unit)) in rows.into_iter().enumerate() {
            let y = rect.top() + 140.0 + index as f32 * 24.0;
            telemetry_readout(ui, rect, y, label, value, unit);
        }
    }
    let over = Rect::from_min_size(
        Pos2::new(rect.left() + 14.0, rect.bottom() - 34.0),
        Vec2::new(rect.width() - 28.0, 24.0),
    );
    controls::well(ui, over);
    let mut lamps = Lamps::load(ui.ctx());
    over_control(
        ui,
        over,
        "Deep edit Clear OVER",
        &metering.reading,
        &mut lamps,
        roles().legend,
    );
    let (hint_font, hint_color) = if theme::hardware() {
        (
            FontId::new(9.5, theme::print_family()),
            theme::HARDWARE_LEGEND.gamma_multiply(0.72),
        )
    } else {
        (
            FontId::proportional(9.5),
            roles().legend.gamma_multiply(0.65),
        )
    };
    ui.painter().text(
        over.right_center() - Vec2::new(8.0, 0.0),
        Align2::RIGHT_CENTER,
        if lamps.over {
            "Click to clear"
        } else {
            "Clear"
        },
        hint_font,
        hint_color,
    );
    lamps.store(ui.ctx());
}

pub(crate) fn format_telemetry(label: &str, value: f32, unit: &str) -> String {
    if unit.is_empty() {
        if value.is_finite() {
            format!("{value:+.2}")
        } else {
            "-".to_owned()
        }
    } else if label == "Gain reduction" || label == "Band GR" {
        if value.is_finite() {
            controls::instrument::reduction_text(value)
        } else {
            format!("- {unit}")
        }
    } else {
        format!("{} {unit}", show_level(value))
    }
}

pub(crate) const TELEMETRY_HINTS: [(&str, &str); 8] = [
    (
        "Input VU",
        "Pre-board mix loudness where 0 VU equals -18 dBFS.",
    ),
    (
        "Gain reduction",
        "Current gain reduction applied by the active dynamics pedal.",
    ),
    (
        "Band GR",
        "Peak gain reduction across the Low, Mid, and High bands.",
    ),
    (
        "Correlation",
        "Stereo phase correlation (-1 out of phase to +1 mono).",
    ),
    (
        "Momentary",
        "Short-window output loudness over the last 400 ms.",
    ),
    (
        "Short-term",
        "Output loudness integrated over the last 3 s.",
    ),
    (
        "Integrated",
        "Cumulative playback loudness across the current playback run.",
    ),
    (
        "True peak",
        "Maximum inter-sample true peak measured since playback started.",
    ),
];

pub(crate) fn telemetry_hint(label: &str) -> &'static str {
    TELEMETRY_HINTS
        .iter()
        .find(|&&(k, _)| k == label)
        .map_or("Master meter reading.", |&(_, hint)| hint)
}

pub(crate) fn telemetry_readout(
    ui: &egui::Ui,
    column: Rect,
    y: f32,
    label: &str,
    value: f32,
    unit: &str,
) {
    let pos = Pos2::new(column.left() + 14.0, y);
    ui.painter().text(
        pos,
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(11.5),
        roles().legend,
    );
    let well = Rect::from_center_size(Pos2::new(column.right() - 46.0, y), Vec2::new(72.0, 20.0));
    controls::well(ui, well);
    let text = format_telemetry(label, value, unit);
    ui.painter().text(
        well.center(),
        Align2::CENTER_CENTER,
        &text,
        FontId::proportional(11.5),
        if unit == "dBTP" && value > OVER_DBTP {
            roles().lamp_peak
        } else {
            roles().legend
        },
    );
    name_telemetry_readout(
        ui,
        Rect::from_min_max(Pos2::new(pos.x, well.top()), well.max),
        label,
        &text,
    );
}

pub(crate) fn pedal_telemetry_row(
    kind: PedalKind,
    reading: &MeterReading,
) -> Option<(&'static str, f32, &'static str)> {
    match kind {
        PedalKind::Imaging => Some(("Correlation", reading.stereo_correlation, "")),
        PedalKind::BusCompressor => Some(("Gain reduction", reading.compressor_reduction, "dB")),
        PedalKind::Multiband => {
            let peak = reading
                .multiband_reduction
                .into_iter()
                .fold(0.0_f32, f32::max);
            Some(("Band GR", peak, "dB"))
        }
        PedalKind::Limiter => Some(("Gain reduction", reading.limiter_reduction, "dB")),
        _ => None,
    }
}

pub(crate) fn telemetry_rows(
    kind: PedalKind,
    metering: &Metering,
) -> impl Iterator<Item = (&'static str, f32, &'static str)> {
    let reading = &metering.reading;
    let live = |v| {
        if metering.playing && reading.run > 0 {
            v
        } else {
            f32::NEG_INFINITY
        }
    };
    [("Input VU", live(reading.input_vu), "VU")]
        .into_iter()
        .chain(pedal_telemetry_row(kind, reading).map(|(label, gr, unit)| (label, live(gr), unit)))
        .chain([
            ("Momentary", live(reading.momentary), "LUFS"),
            ("Short-term", live(reading.short_term), "LUFS"),
            ("Integrated", reading.integrated, "LUFS"),
            ("True peak", reading.true_peak_max, "dBTP"),
        ])
}
