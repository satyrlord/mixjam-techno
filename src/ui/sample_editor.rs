//! Sample Editor body. Session owns sample processing and saving.
use super::*;
use mixjam_techno::application::{MAX_PITCH_CENTS, PeakState};

#[path = "sample_editor/trim.rs"]
mod trim;

/// The editor's pitch range in semitones: the engine's pitch range.
const PITCH_SEMITONES: std::ops::RangeInclusive<f64> =
    -(MAX_PITCH_CENTS as f64) / 100.0..=MAX_PITCH_CENTS as f64 / 100.0;
const WINDOW_SIZE: Vec2 = Vec2::new(640.0, 398.0);
const PAD_X: f32 = 12.0;
const INNER_W: f32 = 616.0;
const TRIM_ACCENT: Color32 = Color32::from_rgb(108, 198, 224);
const PITCH_ACCENT: Color32 = Color32::from_rgb(236, 166, 76);
/// The top of the Pitch & speed bay; its contents sit relative to it.
const PITCH_TOP: f32 = 230.0;

pub(super) struct Source<'a> {
    pub name: &'a str,
    pub id: Option<u32>,
    pub samples: &'a [Sample],
    pub catalog_revision: u64,
    pub frames: u64,
    pub sample_rate: u32,
    pub available: bool,
    pub missing: bool,
    pub peaks: PeakState,
}

impl Source<'_> {
    /// Whether the editor has audio to trim and pitch.
    fn editable(&self) -> bool {
        self.available && !self.missing && self.frames > 0
    }
}

#[derive(Debug, PartialEq)]
pub(super) enum Action {
    None,
    Select(u32),
    Listen,
    Save,
    Details,
    Help,
}

/// Why Listen and Save are unavailable, and whether that is an error.
struct Reason {
    text: String,
    error: bool,
}

pub(super) fn show(
    ctx: &egui::Context,
    open: &mut bool,
    source: Source<'_>,
    start: &mut u64,
    end: &mut u64,
    pitch: &mut f64,
) -> Action {
    let mut action = Action::None;
    let mut help = false;
    dialog::window("Sample editor")
        .hardware()
        .tool_body(WINDOW_SIZE)
        .palette(controls::Palette::Granite)
        .open(open)
        .help(&mut help)
        .show(ctx, |ui| {
            action = draw_body(ui, &source, start, end, pitch);
        });
    if help { Action::Help } else { action }
}

fn draw_body(
    ui: &mut egui::Ui,
    source: &Source<'_>,
    start: &mut u64,
    end: &mut u64,
    pitch: &mut f64,
) -> Action {
    let (bounds, mut panel) = super::tool_panel(ui, WINDOW_SIZE);
    let chosen = source_picker::show(
        &mut panel,
        rect_in(bounds, PAD_X, 6.0, INNER_W, 40.0),
        "sample-editor-source",
        &source_picker::Picker {
            name: source.name,
            id: source.id,
            samples: source.samples,
            catalog_revision: source.catalog_revision,
        },
    );
    draw_trim_bay(&mut panel, bounds, source, start, end);
    if theme::hardware() {
        hardware::panel::groove_h(
            panel.painter(),
            bounds.left() + PAD_X..=bounds.left() + PAD_X + INNER_W,
            bounds.top() + PITCH_TOP - 6.0,
        );
    }
    draw_pitch_bay(&mut panel, bounds, source, pitch);
    let reason = readiness_reason(source, *start, *end, *pitch);
    let action = draw_actions(&mut panel, bounds, reason.as_ref());
    if draw_footer(
        &mut panel,
        bounds,
        source,
        *start,
        *end,
        *pitch,
        reason.as_ref(),
    ) {
        return Action::Details;
    }
    chosen.map_or(action, Action::Select)
}

fn draw_trim_bay(
    ui: &mut egui::Ui,
    bounds: Rect,
    source: &Source<'_>,
    start: &mut u64,
    end: &mut u64,
) {
    let bay = rect_in(bounds, PAD_X, 54.0, INNER_W, 164.0);
    controls::instrument::bay(ui, bay, "Trim range", TRIM_ACCENT, false);
    paint_source_meta(ui, bay, source);
    trim::editor(
        ui,
        rect_in(bounds, 26.0, 82.0, 588.0, 72.0),
        source,
        start,
        end,
    );
    label(ui, bounds.min + Vec2::new(26.0, 178.0), "Start time", 13.0);
    label(ui, bounds.min + Vec2::new(332.0, 178.0), "End time", 13.0);
    let rate = f64::from(source.sample_rate.max(1));
    let enabled = source.editable();
    if enabled {
        caption(
            ui,
            bounds.min + Vec2::new(26.0, 198.0),
            &format!("frame {start}"),
        );
        caption(
            ui,
            bounds.min + Vec2::new(332.0, 198.0),
            &format!("frame {end}"),
        );
    }
    ui.add_enabled_ui(enabled, |ui| {
        time_field(
            ui,
            rect_in(bounds, 116.0, 162.0, 186.0, 48.0),
            TimeField {
                name: "Start time",
                frames: 0..=source.frames.saturating_sub(1),
                rate,
                hint: "Where the edit starts, in seconds: the first source frame that is \
                       kept. Click for exact entry; Enter applies. The frame below is exact.",
            },
            start,
        );
        time_field(
            ui,
            rect_in(bounds, 422.0, 162.0, 186.0, 48.0),
            TimeField {
                name: "End time",
                frames: 1..=source.frames.max(1),
                rate,
                hint: "Where the edit ends, in seconds: the first source frame that is left \
                       out. The full length keeps the last frame. Click for exact entry; Enter \
                       applies.",
            },
            end,
        );
    });
}

/// The source's length and rate, at the right of the Trim range title.
fn paint_source_meta(ui: &egui::Ui, bay: Rect, source: &Source<'_>) {
    if !source.available || source.frames == 0 || source.sample_rate == 0 {
        return;
    }
    let secs = source.frames as f64 / f64::from(source.sample_rate);
    let color = if theme::hardware() {
        theme::HARDWARE_LEGEND_DIM
    } else {
        roles().legend.gamma_multiply(0.75)
    };
    ui.painter().text(
        Pos2::new(bay.right() - 14.0, bay.top() + 11.0),
        Align2::RIGHT_CENTER,
        format!("{secs:.3} s · {} Hz", source.sample_rate),
        controls::value_font(10.5),
        color,
    );
}

struct TimeField<'a> {
    name: &'a str,
    frames: std::ops::RangeInclusive<u64>,
    rate: f64,
    hint: &'a str,
}

/// A trim point edited in seconds and stored in frames. A typed time rounds
/// to the nearest frame; enough decimals reach every frame.
fn time_field(ui: &mut egui::Ui, rect: Rect, field: TimeField<'_>, frames: &mut u64) {
    let (low, high) = (*field.frames.start(), *field.frames.end());
    let mut secs = *frames as f64 / field.rate;
    let step = (1.0 / field.rate).max(0.001);
    let changed = tool_fields::show(
        ui,
        rect,
        &mut secs,
        &tool_fields::Field {
            name: field.name,
            step_name: field.name,
            range: low as f64 / field.rate..=high as f64 / field.rate,
            speed: (high as f64 / field.rate / 400.0).max(0.0005),
            step,
            big_step: step * 10.0,
            decimals: 3,
            hint: field.hint,
            step_hint: "Change 1 ms. Hold Shift to change 10 ms.",
        },
    );
    if changed {
        *frames = ((secs * field.rate).round().max(0.0) as u64).clamp(low, high);
    }
}

fn paint_pitch_scale(ui: &egui::Ui, rail_rect: Rect) {
    let mid_x = rail_rect.center().x;
    let hw = theme::hardware();
    ui.painter().line_segment(
        [
            Pos2::new(mid_x, rail_rect.bottom() - 4.0),
            Pos2::new(mid_x, rail_rect.bottom() + 1.0),
        ],
        Stroke::new(
            1.0_f32,
            if hw {
                theme::HARDWARE_LEGEND_DIM
            } else {
                roles().legend.gamma_multiply(0.45)
            },
        ),
    );
    let scale_color = if hw {
        theme::HARDWARE_LEGEND_DIM
    } else {
        roles().legend.gamma_multiply(0.65)
    };
    for (x, align, text) in [
        (
            rail_rect.left() + 4.0,
            Align2::LEFT_CENTER,
            format!("{:+}", PITCH_SEMITONES.start()),
        ),
        (mid_x, Align2::CENTER_CENTER, "0".to_owned()),
        (
            rail_rect.right() - 4.0,
            Align2::RIGHT_CENTER,
            format!("{:+}", PITCH_SEMITONES.end()),
        ),
    ] {
        ui.painter().text(
            Pos2::new(x, rail_rect.bottom() + 6.0),
            align,
            text,
            FontId::proportional(9.5),
            scale_color,
        );
    }
}

fn paint_speed(ui: &egui::Ui, readout: Rect, pitch: f64) {
    controls::readout(ui, readout);
    let speed = 2.0_f64.powf(pitch / 12.0);
    let changed = pitch.abs() > 0.05;
    let color = match (theme::hardware(), changed) {
        (true, true) => theme::HARDWARE_AMBER,
        (true, false) => theme::HARDWARE_VALUE,
        (false, true) => PITCH_ACCENT,
        (false, false) => roles().legend,
    };
    ui.painter().text(
        readout.center(),
        Align2::CENTER_CENTER,
        format!("Speed {speed:.2}x"),
        controls::value_font(12.0),
        color,
    );
}

fn draw_pitch_bay(ui: &mut egui::Ui, bounds: Rect, source: &Source<'_>, pitch: &mut f64) {
    let bay = rect_in(bounds, PAD_X, PITCH_TOP, INNER_W, 78.0);
    controls::instrument::bay(ui, bay, "Pitch & speed", PITCH_ACCENT, false);
    label(
        ui,
        bounds.min + Vec2::new(26.0, PITCH_TOP + 46.0),
        "Pitch (semitones)",
        13.0,
    );
    let rail_rect = rect_in(bounds, 148.0, PITCH_TOP + 28.0, 230.0, 36.0);
    ui.add_enabled_ui(source.editable(), |ui| {
        pitch_rail(ui, rail_rect, pitch);
        tool_fields::show(
            ui,
            rect_in(bounds, 392.0, PITCH_TOP + 22.0, 114.0, 48.0),
            pitch,
            &tool_fields::Field {
                name: "Pitch value",
                step_name: "Pitch",
                range: PITCH_SEMITONES,
                speed: 0.1,
                step: 0.1,
                big_step: 1.0,
                decimals: 1,
                hint: "Enter semitones from -24 to +24. Pitch changes playback speed and output \
                       duration together. Zero keeps the source pitch.",
                step_hint: "Change 0.1 semitone. Hold Shift for one semitone.",
            },
        );
    });
    paint_pitch_scale(ui, rail_rect);
    paint_speed(
        ui,
        rect_in(bounds, 516.0, PITCH_TOP + 31.0, 98.0, 30.0),
        *pitch,
    );
}

fn readiness_reason(source: &Source<'_>, start: u64, end: u64, pitch: f64) -> Option<Reason> {
    let (text, error) = if source.missing {
        (stretch::MISSING.to_owned(), true)
    } else if !source.available {
        ("Select a sound to edit.".to_owned(), false)
    } else if source.frames == 0 {
        ("This sound has no audio to edit.".to_owned(), true)
    } else if start >= end || end > source.frames {
        (
            "End time must be after Start time and within the sound.".to_owned(),
            true,
        )
    } else if !pitch.is_finite() || !PITCH_SEMITONES.contains(&pitch) {
        (
            format!(
                "Pitch must be from {} to {} semitones.",
                PITCH_SEMITONES.start(),
                PITCH_SEMITONES.end()
            ),
            true,
        )
    } else {
        return None;
    };
    Some(Reason { text, error })
}

fn draw_actions(ui: &mut egui::Ui, bounds: Rect, reason: Option<&Reason>) -> Action {
    let ready = reason.is_none();
    let unavailable = reason.map_or("", |reason| reason.text.as_str());
    let mut action = Action::None;
    let listen = action_button(
        ui,
        rect_in(bounds, PAD_X, 318.0, 303.0, 36.0),
        ("Listen edit", "Listen"),
        false,
        ready,
    );
    if listen
        .hover_hint("Preview the selected range at this pitch. The source stays unchanged.")
        .disabled_hint(unavailable)
        .clicked()
    {
        action = Action::Listen;
    }
    let save = action_button(
        ui,
        rect_in(bounds, 325.0, 318.0, 303.0, 36.0),
        ("Save edited sound", "Save edited sound"),
        true,
        ready,
    );
    if save
        .hover_hint(
            "Save the edit as a new sound in the Wave group of the palette. The source stays \
             unchanged.",
        )
        .disabled_hint(unavailable)
        .clicked()
    {
        action = Action::Save;
    }
    action
}

fn draw_footer(
    ui: &mut egui::Ui,
    bounds: Rect,
    source: &Source<'_>,
    start: u64,
    end: u64,
    pitch: f64,
    reason: Option<&Reason>,
) -> bool {
    let summary = reason.map_or_else(
        || {
            let selected = end - start;
            if source.sample_rate > 0 {
                format!(
                    "Output {:.3} s",
                    (selected as f64 / 2.0_f64.powf(pitch / 12.0))
                        .round()
                        .max(1.0)
                        / f64::from(source.sample_rate)
                )
            } else {
                format!("{selected} frames")
            }
        },
        |reason| reason.text.clone(),
    );
    let error = reason.is_some_and(|reason| reason.error);
    let footer_rect = rect_in(bounds, PAD_X, 360.0, INNER_W, 32.0);
    controls::status_well(ui, footer_rect, error);
    let footer = ui.interact(footer_rect, ui.id().with("status"), Sense::hover());
    named(&footer, egui::WidgetType::Panel, "Sample editor status");
    ui.ctx().accesskit_node_builder(footer.id, |node| {
        node.set_value(summary.as_str());
    });
    let width = if source.missing { 464.0 } else { 596.0 };
    let text_rect = rect_in(bounds, 22.0, 361.0, width, 30.0);
    controls::status_text(
        ui,
        text_rect,
        "sample-editor-status",
        &summary,
        12.0,
        error,
        &summary,
    );
    source.missing
        && action_button(
            ui,
            rect_in(bounds, 494.0, 362.0, 128.0, 28.0),
            ("Import details", "Import details"),
            false,
            true,
        )
        .clicked()
}

fn label(ui: &egui::Ui, at: Pos2, value: &str, size: f32) {
    let color = if theme::hardware() {
        theme::HARDWARE_LEGEND
    } else {
        roles().legend
    };
    ui.painter().text(
        at,
        Align2::LEFT_CENTER,
        value,
        FontId::proportional(size),
        color,
    );
}

/// A dim line under a field label: the exact frame behind a time.
fn caption(ui: &egui::Ui, at: Pos2, value: &str) {
    let color = if theme::hardware() {
        theme::HARDWARE_LEGEND_DIM
    } else {
        roles().legend.gamma_multiply(0.72)
    };
    ui.painter().text(
        at,
        Align2::LEFT_CENTER,
        value,
        controls::value_font(10.5),
        color,
    );
}

/// A button with an accessible `name` and a visible `text`.
fn action_button(
    ui: &mut egui::Ui,
    rect: Rect,
    (name, text): (&str, &str),
    primary: bool,
    enabled: bool,
) -> Response {
    let response = controls::button_at(
        ui,
        rect,
        name,
        text,
        if primary {
            controls::ButtonRole::Primary
        } else {
            controls::ButtonRole::Secondary
        },
        enabled,
    );
    name_control(response, name)
}

fn pitch_rail(ui: &mut egui::Ui, rect: Rect, pitch: &mut f64) {
    ui.scope_builder(
        egui::UiBuilder::new()
            .id("pitch-rail")
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            ui.spacing_mut().slider_width = rect.width();
            controls::slider(ui, pitch, PITCH_SEMITONES, "Pitch (semitones)").hover_hint(
                "Pitch changes playback speed and sample length. +12 is one octave up and half \
                 the duration; -12 is one octave down and twice the duration. Use the numeric \
                 value for exact entry.",
            );
        },
    );
}
