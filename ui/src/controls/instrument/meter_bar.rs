use super::super::*;
use super::*;

/// Whether a scope paints a recess or uses a shared hardware display.
#[derive(Clone, Copy)]
pub(crate) enum ScopeSurface {
    Recessed,
    SharedDisplay,
}

/// State and presentation of an oscilloscope view.
#[derive(Clone, Copy)]
pub(crate) struct ScopeState<'a> {
    pub active: bool,
    pub status: Option<&'a str>,
    pub accent: Color32,
    pub surface: ScopeSurface,
}

impl<'a> ScopeState<'a> {
    pub(crate) const fn active(accent: Color32) -> Self {
        Self {
            active: true,
            status: None,
            accent,
            surface: ScopeSurface::Recessed,
        }
    }
}

/// Compact stereo peak and gain-reduction meters with a numeric readout.
/// The ducker's lane shows only on a bus that `ducks`.
pub(crate) fn meter_bar(
    ui: &egui::Ui,
    rect: Rect,
    name: &str,
    reading: FxBusMeterReading,
    ducks: bool,
) {
    paint_meter_bar(ui, rect, name, reading, ducks, true);
}

/// Compact meter bar without the trailing tail dot (used alongside a dedicated Tail pill).
pub(crate) fn meter_bar_no_tail_dot(
    ui: &egui::Ui,
    rect: Rect,
    name: &str,
    reading: FxBusMeterReading,
    ducks: bool,
) {
    paint_meter_bar(ui, rect, name, reading, ducks, false);
}

pub(crate) fn meter_bar_response(
    ui: &egui::Ui,
    rect: Rect,
    name: &str,
    reading: FxBusMeterReading,
) {
    let response = ui.interact(rect, ui.id().with(name), egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, name));
    response.ctx.accesskit_node_builder(response.id, |node| {
        node.set_label(name);
        node.set_value(meter_readout(reading));
    });
    if response.hovered() {
        response.hover_hint(meter_readout(reading));
    }
}

/// Paint a meter bar inside a display recess and glass already drawn by the caller.
pub(crate) fn meter_bar_in_display(
    ui: &egui::Ui,
    rect: Rect,
    name: &str,
    reading: FxBusMeterReading,
    ducks: bool,
) {
    meter_bar_response(ui, rect, name, reading);
    let painter = ui.painter();
    let inner = rect.shrink(2.5);
    meter_lanes(painter, inner, reading, theme::HARDWARE_DISPLAY, ducks);
    meter_end(&painter.with_clip_rect(rect), inner, reading, false);
}

pub(crate) fn paint_meter_bar(
    ui: &egui::Ui,
    rect: Rect,
    name: &str,
    reading: FxBusMeterReading,
    ducks: bool,
    show_tail_dot: bool,
) {
    meter_bar_response(ui, rect, name, reading);

    let r = roles();
    let painter = ui.painter();
    let hw = theme::hardware();
    let well_bg = if hw {
        crate::hardware::display::recess(painter, rect, crate::hardware::display::WELL_RADIUS);
        theme::HARDWARE_DISPLAY
    } else {
        let (radius, bg) = super::strip_well(r.material, r.strip_slot);
        painter.rect_filled(rect, radius, bg);
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0_f32, r.well_edge.gamma_multiply(0.7)),
            egui::StrokeKind::Inside,
        );
        bg
    };

    let inner = rect.shrink(2.5);
    meter_lanes(painter, inner, reading, well_bg, ducks);
    meter_end(&painter.with_clip_rect(rect), inner, reading, show_tail_dot);
    if hw {
        crate::hardware::display::glass(ui, rect, crate::hardware::display::WELL_RADIUS);
    }
}

pub(crate) struct MeterPalette {
    good: Color32,
    peak: Color32,
    warn: Color32,
    track: Color32,
    letter_font: FontId,
    letter_color: Color32,
}

pub(crate) fn meter_palette(r: &theme::Roles) -> MeterPalette {
    if theme::hardware() {
        MeterPalette {
            good: theme::HARDWARE_LIT,
            peak: theme::HARDWARE_AMBER,
            warn: theme::HARDWARE_AMBER,
            track: Color32::from_white_alpha(20),
            letter_font: FontId::new(8.5, theme::value_family()),
            letter_color: theme::HARDWARE_VALUE.gamma_multiply(0.9),
        }
    } else {
        MeterPalette {
            good: r.lamp_good,
            peak: r.lamp_peak,
            warn: r.lamp_warn,
            track: r.well_edge.gamma_multiply(0.35),
            letter_font: FontId::proportional(8.5),
            letter_color: r.legend.gamma_multiply(0.85),
        }
    }
}

/// How far a peak of amplitude `amp` fills its lane, from -48 to 0 dBFS.
pub(crate) fn peak_fraction(amp: f32) -> f32 {
    if amp <= 1e-5 {
        return 0.0;
    }
    ((20.0 * amp.log10() + 48.0) / 48.0).clamp(0.0, 1.0)
}

/// How far a gain reduction of `db` fills its lane: all of it at 24 dB.
pub(crate) fn reduction_fraction(db: f32) -> f32 {
    (db / 24.0).clamp(0.0, 1.0)
}

/// The meter's lanes, each behind its letter: the L and R peaks over -48 to
/// 0 dBFS, then, on a bus that `ducks`, D, the ducker's gain reduction.
pub(crate) fn meter_lanes(
    painter: &egui::Painter,
    inner: Rect,
    reading: FxBusMeterReading,
    well_bg: Color32,
    ducks: bool,
) {
    let r = roles();
    let palette = meter_palette(r);
    let lanes = Rect::from_min_max(Pos2::new(inner.left() + 10.0, inner.top()), inner.max);
    let count = if ducks { 3 } else { 2 };
    let lane_h = ((lanes.height() - 2.0 * (count - 1) as f32) / count as f32).max(2.5);
    // A peak lane turns to the peak colour over 92% of its length.
    let peak = |amp: f32| {
        let fill = peak_fraction(amp);
        (
            fill,
            if fill > 0.92 {
                palette.peak
            } else {
                palette.good
            },
        )
    };
    let ((l, l_color), (r_fill, r_color)) = (peak(reading.peak_l), peak(reading.peak_r));
    let levels = [
        ("L", l, l_color),
        ("R", r_fill, r_color),
        ("D", reduction_fraction(reading.ducker_gr_db), palette.warn),
    ];
    let track_at = |row: usize| {
        let y0 = lanes.top() + row as f32 * (lane_h + 2.0);
        Rect::from_min_max(
            Pos2::new(lanes.left(), y0),
            Pos2::new(lanes.right() - 8.0, y0 + lane_h),
        )
    };
    for (row, (letter, fill_frac, color)) in levels.into_iter().take(count).enumerate() {
        let track = track_at(row);
        // A silent lane still shows its track, so the meter reads as one.
        painter.rect_filled(track, 1.0, palette.track);
        painter.text(
            Pos2::new(inner.left() + 4.5, track.center().y),
            Align2::CENTER_CENTER,
            letter,
            palette.letter_font.clone(),
            palette.letter_color,
        );
        if fill_frac > 0.0 {
            let fill = Rect::from_min_max(
                track.min,
                Pos2::new(track.left() + track.width() * fill_frac, track.max.y),
            );
            painter.rect_filled(fill, 1.0, color);
        }
    }
    // Breaks at -24 and -12 dB split the peak lanes into segments.
    let (top, bottom) = (track_at(0), track_at(1));
    for db in [-24.0, -12.0] {
        let x = top.left() + top.width() * (db + 48.0) / 48.0;
        painter.line_segment(
            [Pos2::new(x, top.top()), Pos2::new(x, bottom.bottom())],
            Stroke::new(1.0_f32, well_bg),
        );
    }
}

/// The meter's right end: the limiter's gain reduction while it acts, else
/// optionally a dot lit while the tail rings.
pub(crate) fn meter_end(
    painter: &egui::Painter,
    inner: Rect,
    reading: FxBusMeterReading,
    show_tail_dot: bool,
) {
    let r = roles();
    let hw = theme::hardware();
    if reading.limiter_gr_db > 0.1 {
        let lim_frac = reduction_fraction(reading.limiter_gr_db);
        let lim_rect = Rect::from_min_max(
            Pos2::new(
                inner.right() - 6.0,
                inner.bottom() - inner.height() * lim_frac,
            ),
            Pos2::new(inner.right(), inner.bottom()),
        );
        let color = if hw {
            theme::HARDWARE_AMBER
        } else {
            r.lamp_peak
        };
        painter.rect_filled(lim_rect, 1.0, color);
    } else if show_tail_dot {
        if hw {
            crate::hardware::key::led(
                painter,
                Pos2::new(inner.right() - 3.0, inner.center().y),
                2.2,
                crate::hardware::key::Lit::Lime,
                reading.tail_active,
            );
            return;
        }
        let dot_color = if reading.tail_active {
            r.lamp_on
        } else {
            r.lamp_off
        };
        painter.circle_filled(
            Pos2::new(inner.right() - 3.0, inner.center().y),
            2.5,
            dot_color,
        );
    }
}

pub(crate) fn meter_readout(reading: FxBusMeterReading) -> String {
    let dbfs = |amplitude: f32| {
        if amplitude > 0.0 {
            format!("{:.1} dBFS", 20.0 * amplitude.log10())
        } else {
            "silent".to_owned()
        }
    };
    format!(
        "Left peak {}, RMS {}. Right peak {}, RMS {}. Ducker reduction {:.1} dB. \
         Limiter reduction {:.1} dB. Tail {}.",
        dbfs(reading.peak_l),
        dbfs(reading.rms_l),
        dbfs(reading.peak_r),
        dbfs(reading.rms_r),
        reading.ducker_gr_db,
        reading.limiter_gr_db,
        if reading.tail_active {
            "active"
        } else {
            "idle"
        },
    )
}
