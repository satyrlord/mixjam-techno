use super::super::*;
use super::*;

/// The recessed scope's `(bg, trace)` colors for `accent` in the current theme.
pub(crate) fn scope_colors(accent: Color32) -> (Color32, Color32) {
    if theme::hardware() {
        return (theme::HARDWARE_DISPLAY, accent);
    }
    let r = roles();
    match r.material {
        Material::Metal => (
            Color32::from_rgb(12, 18, 15).lerp_to_gamma(accent, 0.05),
            accent.lerp_to_gamma(Color32::from_rgb(236, 248, 232), 0.14),
        ),
        Material::Plastic => (
            Color32::from_rgb(8, 22, 48).lerp_to_gamma(accent, 0.07),
            accent.lerp_to_gamma(Color32::from_rgb(230, 248, 255), 0.16),
        ),
        Material::Flat => (r.strip_slot, accent),
    }
}

/// Recessed scope box and theme colors (`bg`, `trace`, `grid`, `secondary_trace`).
pub(crate) fn scope_well(
    ui: &egui::Ui,
    rect: Rect,
    accent: Color32,
) -> (Color32, Color32, Color32, Color32) {
    if theme::hardware() {
        return hardware_scope_well(ui, rect, accent);
    }
    let r = roles();
    let painter = ui.painter();
    let (bg, trace) = scope_colors(accent);
    let grid = match r.material {
        Material::Metal | Material::Plastic => {
            Color32::from_rgba_unmultiplied(trace.r(), trace.g(), trace.b(), 44)
        }
        Material::Flat => {
            Color32::from_rgba_unmultiplied(r.grid_line.r(), r.grid_line.g(), r.grid_line.b(), 64)
        }
    };
    let radius = CornerRadius::same(if r.material == Material::Plastic {
        7
    } else {
        4
    });
    painter.rect_filled(rect, radius, bg);
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0_f32, r.well_edge.lerp_to_gamma(accent, 0.25)),
        egui::StrokeKind::Inside,
    );
    metal::paint_smoked_glass(painter, rect.shrink(1.0), 3.0);
    painter.line_segment(
        [
            Pos2::new(rect.left() + 8.0, rect.top() + 1.5),
            Pos2::new(rect.right() - 8.0, rect.top() + 1.5),
        ],
        Stroke::new(1.5_f32, accent.gamma_multiply(0.55)),
    );
    let warm_primary = trace.r() > trace.b().saturating_add(24);
    let right_color = match (r.material, warm_primary) {
        (Material::Flat, true) => Color32::from_rgb(104, 196, 236),
        (Material::Flat, false) => Color32::from_rgb(232, 174, 84),
        (_, true) => Color32::from_rgb(112, 214, 246),
        (_, false) => Color32::from_rgb(242, 182, 88),
    };
    (bg, trace, grid, right_color)
}

/// A scope as one hardware display: the recess, faint grid lines, and glass
/// over what the scope draws. A second trace is amber, or cyan beside a warm
/// one.
pub(crate) fn hardware_scope_well(
    ui: &egui::Ui,
    rect: Rect,
    trace: Color32,
) -> (Color32, Color32, Color32, Color32) {
    use crate::hardware::display;
    display::recess(ui.painter(), rect, display::SCOPE_RADIUS);
    display::glass(ui, rect, display::SCOPE_RADIUS);
    hardware_scope_colors(trace)
}

pub(crate) fn hardware_scope_colors(trace: Color32) -> (Color32, Color32, Color32, Color32) {
    let grid = Color32::from_rgba_unmultiplied(150, 170, 160, 40);
    let second = if trace.r() > trace.b().saturating_add(24) {
        Color32::from_rgb(104, 196, 236)
    } else {
        theme::HARDWARE_AMBER
    };
    (theme::HARDWARE_DISPLAY, trace, grid, second)
}

pub(crate) fn draw_scope_chrome(
    ui: &egui::Ui,
    rect: Rect,
    title: &str,
    state: ScopeState<'_>,
) -> (Rect, Color32, Color32, Color32) {
    let r = roles();
    let (_, trace, grid, right_color) = match state.surface {
        ScopeSurface::Recessed => scope_well(ui, rect, state.accent),
        ScopeSurface::SharedDisplay => hardware_scope_colors(state.accent),
    };
    let plot = rect.shrink2(Vec2::new(8.0, 18.0));
    ui.painter().text(
        Pos2::new(rect.left() + 8.0, rect.top() + 9.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(10.0),
        r.legend,
    );
    (plot, trace, grid, right_color)
}

/// Recessed oscilloscope plotting `points` (`y(x)` over `[-1, 1]`).
pub(crate) fn scope_frame(ui: &egui::Ui, rect: Rect, title: &str, points: &[f32], accent: Color32) {
    scope_frame_state(ui, rect, title, points, ScopeState::active(accent));
}

pub(crate) fn draw_scope_status(painter: &egui::Painter, rect: Rect, state: ScopeState<'_>) {
    if let Some(status) = state.status.filter(|_| !state.active) {
        painter.text(
            Pos2::new(rect.right() - 8.0, rect.top() + 9.0),
            Align2::RIGHT_CENTER,
            status,
            FontId::proportional(9.0),
            roles().legend.gamma_multiply(0.76),
        );
    }
}

/// Transfer-curve oscilloscope with explicit active/off status and AccessKit label.
pub(crate) fn scope_frame_state(
    ui: &egui::Ui,
    rect: Rect,
    title: &str,
    points: &[f32],
    state: ScopeState<'_>,
) {
    let r = roles();
    let painter = ui.painter();
    let (plot, trace, grid, _) = draw_scope_chrome(ui, rect, title, state);
    draw_scope_status(painter, rect, state);
    let y = |val: f32| plot.center().y - val.clamp(-1.2, 1.2) * (plot.height() * 0.4);
    // Center axes & linear reference line y = x.
    painter.line_segment(
        [plot.left_center(), plot.right_center()],
        Stroke::new(1.0_f32, grid),
    );
    painter.line_segment(
        [plot.center_top(), plot.center_bottom()],
        Stroke::new(1.0_f32, grid),
    );
    painter.line_segment(
        [
            Pos2::new(plot.left(), y(-1.0)),
            Pos2::new(plot.right(), y(1.0)),
        ],
        Stroke::new(1.0_f32, grid),
    );

    if points.len() >= 2 {
        let denom = (points.len() - 1) as f32;
        let poly: Vec<Pos2> = points
            .iter()
            .enumerate()
            .map(|(i, &v)| Pos2::new(plot.left() + (i as f32 / denom) * plot.width(), y(v)))
            .collect();
        let color = if state.active {
            trace
        } else {
            trace.gamma_multiply(0.45)
        };
        draw_glow_trace(
            painter,
            poly,
            color,
            scope_glow_active(state.active, r.material),
        );
    }
    let summary = transfer_summary_text(state.active, state.status);
    hover_access_label(ui, rect, title, summary);
}

/// Summary string describing the transfer-curve state.
pub(crate) fn transfer_summary_text(active: bool, status: Option<&str>) -> String {
    match status {
        Some(tag) if !active => format!("Non-linear transfer curve ({tag})"),
        _ => "Non-linear transfer curve (Active)".to_owned(),
    }
}

pub(crate) fn draw_glow_trace(
    painter: &egui::Painter,
    poly: Vec<Pos2>,
    trace: Color32,
    glow: bool,
) {
    if glow && theme::hardware() {
        crate::hardware::display::trace(painter, poly, trace);
        return;
    }
    if glow {
        painter.add(egui::Shape::line(
            poly.clone(),
            Stroke::new(3.5_f32, trace.gamma_multiply(0.28)),
        ));
    }
    painter.add(egui::Shape::line(poly, Stroke::new(1.8_f32, trace)));
}

pub(crate) fn draw_horiz_fractions(
    painter: &egui::Painter,
    plot: Rect,
    fractions: &[f32],
    grid: Color32,
) {
    for &frac in fractions {
        let y = plot.top() + frac * plot.height();
        painter.line_segment(
            [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
            Stroke::new(1.0_f32, grid.gamma_multiply(0.7)),
        );
    }
}

pub(crate) fn hover_access_label(ui: &egui::Ui, rect: Rect, title: &str, value: String) {
    let response = ui.interact(rect, ui.id().with(title), egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, title));
    let hint = format!("{title}: {value}");
    response.ctx.accesskit_node_builder(response.id, |node| {
        node.set_label(title);
        node.set_value(value);
    });
    response.hover_hint(hint);
}

pub(crate) fn draw_quarter_grid(painter: &egui::Painter, plot: Rect, grid: Color32) {
    for frac in [0.25_f32, 0.5, 0.75] {
        let gx = plot.left() + plot.width() * frac;
        painter.line_segment(
            [Pos2::new(gx, plot.top()), Pos2::new(gx, plot.bottom())],
            Stroke::new(1.0_f32, grid.gamma_multiply(0.65)),
        );
    }
}

pub(crate) fn paint_delay_legend(
    painter: &egui::Painter,
    rect: Rect,
    left_color: Color32,
    right_color: Color32,
    tag: &str,
    tag_color: Color32,
) {
    let y = rect.top() + 9.0;
    let tag_w = painter
        .layout_no_wrap(tag.to_owned(), scope_value_font(9.0), tag_color)
        .size()
        .x;
    painter.text(
        Pos2::new(rect.right() - 8.0, y),
        Align2::RIGHT_CENTER,
        tag,
        scope_value_font(9.0),
        tag_color,
    );
    painter.text(
        Pos2::new(rect.right() - 14.0 - tag_w, y),
        Align2::RIGHT_CENTER,
        "R",
        scope_value_font(9.0),
        right_color,
    );
    painter.text(
        Pos2::new(rect.right() - 24.0 - tag_w, y),
        Align2::RIGHT_CENTER,
        "L",
        scope_value_font(9.0),
        left_color,
    );
}

pub(crate) fn scope_glow_active(active: bool, material: Material) -> bool {
    active && (material != Material::Flat || theme::hardware())
}

/// Delay tap scope with explicit active/inactive status and AccessKit readout.
pub(crate) fn delay_scope_frame_state(
    ui: &egui::Ui,
    rect: Rect,
    title: &str,
    taps: &[(f32, f32, f32)],
    ping_pong: bool,
    state: ScopeState<'_>,
) {
    let r = roles();
    let painter = ui.painter();
    let (plot, raw_left, grid, raw_right) = draw_scope_chrome(ui, rect, title, state);
    let dim = if state.active { 1.0 } else { 0.45 };
    let left_color = raw_left.gamma_multiply(dim);
    let right_color = raw_right.gamma_multiply(dim);
    let mode_tag = if ping_pong { "L/R PING" } else { "L/R DUAL" };
    let header_tag = match state.status {
        Some(status) if !state.active => format!("{mode_tag} · {status}"),
        _ => mode_tag.to_owned(),
    };
    paint_delay_legend(
        painter,
        rect,
        left_color,
        right_color,
        &header_tag,
        r.legend
            .gamma_multiply(if state.active { 0.85 } else { 0.72 }),
    );
    let mid_y = plot.center().y;
    let half_h = plot.height() * 0.46;
    painter.line_segment(
        [
            Pos2::new(plot.left(), mid_y),
            Pos2::new(plot.right(), mid_y),
        ],
        Stroke::new(1.0_f32, grid),
    );
    draw_quarter_grid(painter, plot, grid);

    let glow = scope_glow_active(state.active, r.material);
    for &(t, l_amp, r_amp) in taps {
        let x = plot.left() + t.clamp(0.0, 1.0) * (plot.width() - 4.0) + 2.0;
        let base = Pos2::new(x, mid_y);
        draw_delay_stem(painter, base, l_amp, -1.0, half_h, left_color, glow);
        draw_delay_stem(painter, base, r_amp, 1.0, half_h, right_color, glow);
    }
    hover_access_label(
        ui,
        rect,
        title,
        format!("{header_tag}, {} plotted taps", taps.len()),
    );
}

pub(crate) fn draw_delay_stem(
    painter: &egui::Painter,
    base: Pos2,
    amp: f32,
    dir: f32,
    half_h: f32,
    color: Color32,
    glow: bool,
) {
    let norm = amp.abs().min(1.25) / 1.25;
    if norm <= 0.005 {
        return;
    }
    let tip = Pos2::new(base.x, base.y + dir * norm * half_h);
    if glow {
        painter.line_segment(
            [base, tip],
            Stroke::new(4.0_f32, color.gamma_multiply(0.26)),
        );
    }
    painter.line_segment([base, tip], Stroke::new(2.0_f32, color));
    painter.circle_filled(tip, 2.2, color);
}

/// The color of the high band's curve, apart from the middle and low bands.
pub(crate) fn high_band_color(material: Material) -> Color32 {
    match material {
        Material::Metal => Color32::from_rgb(196, 226, 168),
        Material::Plastic => Color32::from_rgb(232, 240, 255),
        Material::Flat => Color32::from_rgb(214, 220, 232),
    }
}

/// Plot one decay curve over the scope's plot area, with a soft glow under
/// it when `glow` is set.
pub(crate) fn draw_decay_curve(
    ui: &egui::Ui,
    plot: Rect,
    curve: &[f32],
    color: Color32,
    width: f32,
    glow: bool,
) {
    let denom = (curve.len() - 1) as f32;
    let poly: Vec<Pos2> = curve
        .iter()
        .enumerate()
        .map(|(i, v)| {
            Pos2::new(
                plot.left() + i as f32 / denom * plot.width(),
                plot.bottom() - v.clamp(0.0, 1.0) * plot.height(),
            )
        })
        .collect();
    if theme::hardware() && glow {
        crate::hardware::display::trace(ui.painter(), poly, color);
        return;
    }
    if glow {
        let stroke = Stroke::new(2.0 * width, color.gamma_multiply(0.28));
        ui.painter().add(egui::Shape::line(poly.clone(), stroke));
    }
    ui.painter()
        .add(egui::Shape::line(poly, Stroke::new(width, color)));
}

/// A gain reduction as a level change: `-2.1 dB`, or `0.0 dB` below a twentieth of a dB.
pub(crate) fn reduction_text(db: f32) -> String {
    if db >= 0.05 {
        format!("-{db:.1} dB")
    } else {
        "0.0 dB".to_owned()
    }
}

pub(crate) fn paint_reverb_band_legend(
    painter: &egui::Painter,
    right_x: f32,
    y: f32,
    bands: [f32; 3],
    colors: [Color32; 3],
) {
    let items = [
        (format!("T {:.1}s", bands[2]), colors[2]),
        (format!("M {:.1}s", bands[1]), colors[1]),
        (format!("B {:.1}s", bands[0]), colors[0]),
    ];
    let mut cursor = right_x;
    for (text, color) in items {
        let w = painter
            .layout_no_wrap(text.clone(), scope_value_font(9.0), color)
            .size()
            .x;
        painter.text(
            Pos2::new(cursor, y),
            Align2::RIGHT_CENTER,
            text,
            scope_value_font(9.0),
            color,
        );
        cursor -= w + 8.0;
    }
}

/// Reverb decay scope with explicit active/inactive dimming and color-coded footer legend.
pub(crate) fn reverb_scope_frame_state(
    ui: &egui::Ui,
    rect: Rect,
    title: &str,
    tag: &str,
    profile: &ReverbProfile,
    state: ScopeState<'_>,
) {
    let r = roles();
    let painter = ui.painter();
    let (mut plot, raw_mid, grid, raw_low) = draw_scope_chrome(ui, rect, title, state);
    let dim = if state.active { 1.0 } else { 0.45 };
    let low_color = raw_low.gamma_multiply(dim);
    let mid_color = raw_mid.gamma_multiply(dim);
    let high_color = high_band_color(r.material).gamma_multiply(dim);
    let header_tag = match state.status {
        Some(status) if !state.active => format!("{tag} · {status}"),
        _ => tag.to_owned(),
    };
    painter.text(
        Pos2::new(rect.right() - 8.0, rect.top() + 9.0),
        Align2::RIGHT_CENTER,
        &header_tag,
        FontId::proportional(9.0),
        r.legend
            .gamma_multiply(if state.active { 0.85 } else { 0.72 }),
    );
    if profile.er_count > 0 {
        let early = Rect::from_min_max(plot.left_bottom() - Vec2::new(0.0, 44.0), plot.max);
        if theme::hardware() {
            painter.hline(
                early.left()..=early.right(),
                early.top() - 3.0,
                Stroke::new(1.0_f32, Color32::from_white_alpha(26)),
            );
        }
        draw_early_reflections(ui, early, profile, low_color, grid);
        plot.max.y = early.top() - 6.0;
    }
    // -20 and -40 dB; the bottom edge is -60 dB.
    draw_horiz_fractions(painter, plot, &[1.0 / 3.0, 2.0 / 3.0], grid);
    let pre_x = plot.left() + profile.pre_delay_norm * plot.width();
    painter.line_segment(
        [
            Pos2::new(pre_x, plot.top()),
            Pos2::new(pre_x, plot.bottom()),
        ],
        Stroke::new(1.0_f32, grid),
    );
    plot.min.x = pre_x;
    let [low, mid, high] = &profile.decay_curves;
    let glow = scope_glow_active(state.active, r.material);
    draw_decay_curve(ui, plot, low, low_color, 1.4, false);
    draw_decay_curve(ui, plot, high, high_color, 1.4, false);
    draw_decay_curve(ui, plot, mid, mid_color, 1.8, glow);
    let [b, m, t] = profile.rt60_bands;
    let horizon = profile.horizon_seconds;
    painter.text(
        Pos2::new(rect.left() + 8.0, rect.bottom() - 9.0),
        Align2::LEFT_CENTER,
        format!("0–{horizon:.2} s"),
        scope_value_font(9.0),
        r.legend,
    );
    paint_reverb_band_legend(
        painter,
        rect.right() - 8.0,
        rect.bottom() - 9.0,
        profile.rt60_bands,
        [low_color, mid_color, high_color],
    );
    let pre_ms = profile.pre_delay_norm * horizon * 1000.0;
    hover_access_label(
        ui,
        rect,
        title,
        format!(
            "{title}. {header_tag}. Pre-delay {pre_ms:.0} ms. RT60 in seconds. \
             Bass {b:.2}. Middle {m:.2}. Treble {t:.2}. \
             Left-channel early reflections {}. Decay plot 0 to {horizon:.2} seconds.",
            profile.er_count
        ),
    );
}

/// Expand the reflection times on their own scale, starting after the pre-delay.
pub(crate) fn draw_early_reflections(
    ui: &egui::Ui,
    rect: Rect,
    profile: &ReverbProfile,
    trace: Color32,
    grid: Color32,
) {
    let painter = ui.painter();
    let taps = &profile.er_taps[..profile.er_count];
    let after_pre_ms = |t: f32| (t - profile.pre_delay_norm) * profile.horizon_seconds * 1000.0;
    let span = (after_pre_ms(taps[taps.len() - 1].0) / 10.0)
        .ceil()
        .max(1.0)
        * 10.0;
    painter.text(
        rect.left_top(),
        Align2::LEFT_TOP,
        format!("Early L · 0–{span:.0} ms after pre-delay"),
        FontId::proportional(9.0),
        roles().legend,
    );
    let axis = rect.center().y + 5.0;
    painter.line_segment(
        [Pos2::new(rect.left(), axis), Pos2::new(rect.right(), axis)],
        Stroke::new(1.0_f32, grid),
    );
    for &(time, strength) in taps {
        let x = rect.left() + after_pre_ms(time) / span * rect.width();
        let tip = Pos2::new(x, axis - 15.0 * strength);
        painter.line_segment([Pos2::new(x, axis), tip], Stroke::new(1.4_f32, trace));
        painter.circle_filled(tip, 1.6, trace);
    }
}
