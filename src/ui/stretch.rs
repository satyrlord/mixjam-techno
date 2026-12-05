//! Time Stretcher body. Rendering and file operations stay in Session.
use super::*;

/// The original tempos that the Time Stretcher offers, in BPM: a view range
/// inside the engine's `TEMPO_RANGE`.
const STRETCH_BPM: std::ops::RangeInclusive<f64> = 30.0..=300.0;
const WINDOW_SIZE: Vec2 = Vec2::new(640.0, 308.0);
const PAD_X: f32 = 12.0;
const INNER_W: f32 = 616.0;
const BAY_W: f32 = 303.0;
const LEFT_ACCENT: Color32 = Color32::from_rgb(96, 206, 232);
const RIGHT_ACCENT: Color32 = Color32::from_rgb(238, 168, 72);
/// The status of a missing source, the same in every tool.
pub(super) const MISSING: &str =
    "This sound is missing and plays silence. Open Import details to resolve it.";

/// A tempo held to the Time Stretcher's range.
pub(super) fn clamp_bpm(bpm: f64) -> f64 {
    bpm.clamp(*STRETCH_BPM.start(), *STRETCH_BPM.end())
}
pub(super) struct Source<'a> {
    pub name: &'a str,
    pub id: Option<u32>,
    pub samples: &'a [Sample],
    pub catalog_revision: u64,
    pub missing: bool,
    pub bpm: f64,
}

pub(super) struct Feedback<'a> {
    pub processing: bool,
    pub listening: bool,
    pub saved: bool,
    pub audition: Option<(u32, f64, f64)>,
    pub message: Option<&'a str>,
    pub error: bool,
}

pub(super) enum Action {
    None,
    Select(u32),
    Listen,
    Stop,
    Save,
    Details,
    Help,
}

pub(super) fn show(
    ctx: &egui::Context,
    open: &mut bool,
    source: Source<'_>,
    feedback: Feedback<'_>,
    original: &mut f64,
    target: &mut f64,
) -> Action {
    let mut action = Action::None;
    let mut help = false;
    dialog::window("Time Stretcher")
        .hardware()
        .tool_body(WINDOW_SIZE)
        .palette(controls::Palette::Marine)
        .open(open)
        .help(&mut help)
        .show(ctx, |ui| {
            action = draw_body(ui, &source, &feedback, original, target);
        });
    if help { Action::Help } else { action }
}

fn draw_body(
    ui: &mut egui::Ui,
    source: &Source<'_>,
    feedback: &Feedback<'_>,
    original: &mut f64,
    target: &mut f64,
) -> Action {
    let mut action = Action::None;
    let (bounds, _) = ui.allocate_exact_size(WINDOW_SIZE, Sense::hover());
    if let Some(id) = draw_source_selector(ui, bounds, source) {
        action = Action::Select(id);
    }
    draw_original_bay(ui, bounds, source, original);
    if theme::hardware() {
        hardware::panel::groove_v(
            ui.painter(),
            bounds.left() + 319.5,
            bounds.top() + 62.0..=bounds.top() + 202.0,
        );
    }
    draw_target_bay(ui, bounds, feedback, source.id.is_some(), *original, target);
    let previewed = feedback
        .audition
        .is_some_and(|(id, audition_original, audition_target)| {
            source.id == Some(id) && *original == audition_original && *target == audition_target
        });
    let (status, idle) = status_message(source, feedback, *original, *target, previewed);
    if let Some(next) = draw_action_row(ui, bounds, source, feedback) {
        action = next;
    }
    if draw_status_footer(ui, bounds, source, feedback, &status, idle) {
        action = Action::Details;
    }
    action
}

fn draw_source_selector(ui: &mut egui::Ui, bounds: Rect, source: &Source<'_>) -> Option<u32> {
    source_picker::show(
        ui,
        rect_in(bounds, PAD_X, 6.0, INNER_W, 40.0),
        "stretch-source",
        &source_picker::Picker {
            name: source.name,
            id: source.id,
            samples: source.samples,
            catalog_revision: source.catalog_revision,
        },
    )
}

/// A tempo as the library states it: whole BPM without decimals.
fn bpm_text(bpm: f64) -> String {
    if (bpm - bpm.round()).abs() < 0.005 {
        format!("{bpm:.0}")
    } else {
        format!("{bpm:.2}")
    }
}

/// The detected tempo of the source, editable for the rare sound whose
/// detection fails: a value field with steppers, the detected value beside
/// it, and a reset when the two differ.
fn draw_original_bay(ui: &mut egui::Ui, bounds: Rect, source: &Source<'_>, original: &mut f64) {
    let bay = rect_in(bounds, PAD_X, 56.0, BAY_W, 152.0);
    controls::instrument::bay(ui, bay, "Original BPM", LEFT_ACCENT, false);
    let selected = source.id.is_some();
    ui.add_enabled_ui(selected, |ui| {
        tool_fields::show(
            ui,
            rect_in(bounds, 74.0, 92.0, 180.0, 48.0),
            original,
            &tool_fields::Field {
                name: "Original BPM",
                step_name: "Original BPM",
                range: STRETCH_BPM,
                speed: 0.5,
                step: 1.0,
                big_step: 10.0,
                decimals: if (*original - original.round()).abs() < 0.005 {
                    0
                } else {
                    2
                },
                hint: "The tempo the sound was recorded at, detected from the library. Correct \
                       it only if the detection is wrong: click for exact entry, or drag.",
                step_hint: "Change one BPM. Hold Shift to change 10 BPM.",
            },
        );
    });
    if !selected {
        return;
    }
    let hw = theme::hardware();
    let dim = if hw {
        theme::HARDWARE_LEGEND_DIM
    } else {
        roles().legend.gamma_multiply(0.75)
    };
    ui.painter().text(
        bounds.min + Vec2::new(30.0, 175.0),
        Align2::LEFT_CENTER,
        format!("Detected {} BPM", bpm_text(source.bpm)),
        FontId::proportional(12.0),
        dim,
    );
    if (*original - source.bpm).abs() >= 0.005 {
        let reset = controls::button_at(
            ui,
            rect_in(bounds, 197.0, 162.0, 104.0, 26.0),
            "use-detected",
            "Use detected",
            controls::ButtonRole::Secondary,
            true,
        );
        if name_control(reset, "Use detected tempo")
            .hover_hint(format!(
                "Set Original BPM back to the detected {} BPM.",
                bpm_text(source.bpm)
            ))
            .clicked()
        {
            *original = clamp_bpm(source.bpm);
        }
    }
}

fn paint_saved_badge(ui: &egui::Ui, bounds: Rect) {
    let badge = rect_in(bounds, 552.0, 60.0, 58.0, 14.0);
    let led_center = Pos2::new(badge.left() + 7.5, badge.center().y);
    let text_pos = Pos2::new(badge.left() + 14.0, badge.center().y);
    if theme::hardware() {
        hardware::display::recess(ui.painter(), badge, 2.0);
        hardware::key::led(
            ui.painter(),
            led_center,
            2.3,
            hardware::key::Lit::Lime,
            true,
        );
        ui.painter().text(
            text_pos,
            Align2::LEFT_CENTER,
            "Saved",
            FontId::new(10.0, theme::print_family()),
            theme::HARDWARE_LEGEND,
        );
        return;
    }
    ui.painter().rect_filled(badge, 3.0, roles().ink);
    ui.painter().rect_stroke(
        badge,
        3.0,
        Stroke::new(1.0_f32, roles().lamp_good.gamma_multiply(0.85)),
        egui::StrokeKind::Inside,
    );
    ui.painter()
        .circle_filled(led_center, 2.3, roles().lamp_good);
    ui.painter().text(
        text_pos,
        Align2::LEFT_CENTER,
        "Saved",
        FontId::proportional(10.5),
        roles().legend,
    );
}

/// The length change of a stretch, in words: "Same length", or how much
/// longer or shorter the result is.
fn length_text(original: f64, target: f64) -> String {
    if (original - target).abs() < 0.05 {
        return "Same length".to_owned();
    }
    let delta = (original / target - 1.0) * 100.0;
    let word = if delta > 0.0 { "longer" } else { "shorter" };
    if delta.abs() < 0.5 {
        format!("<1% {word}")
    } else {
        format!("{:.0}% {word}", delta.abs())
    }
}

fn paint_ratio_well(ui: &egui::Ui, ratio_well: Rect, original: f64, target: f64) {
    controls::readout(ui, ratio_well);
    let hw = theme::hardware();
    let mid_x = ratio_well.center().x.round() + 0.5;
    let divider = if hw {
        theme::HARDWARE_LEGEND_DIM.gamma_multiply(0.35)
    } else {
        roles().legend.gamma_multiply(0.25)
    };
    ui.painter().line_segment(
        [
            Pos2::new(mid_x, ratio_well.top() + 7.0),
            Pos2::new(mid_x, ratio_well.bottom() - 7.0),
        ],
        Stroke::new(1.0_f32, divider),
    );
    let speed = target / original;
    let changed = (original - target).abs() >= 0.05;
    let length_text = length_text(original, target);
    let base = if hw {
        theme::HARDWARE_VALUE
    } else {
        roles().legend
    };
    let accent = if hw {
        theme::HARDWARE_AMBER
    } else {
        Color32::from_rgb(244, 198, 118)
    };
    let font = controls::value_font(12.0);
    let length_color = if changed { accent } else { base };
    ui.painter().text(
        Pos2::new(
            ratio_well.left() + ratio_well.width() * 0.25,
            ratio_well.center().y,
        ),
        Align2::CENTER_CENTER,
        format!("Speed {speed:.2}x"),
        font.clone(),
        base,
    );
    ui.painter().text(
        Pos2::new(
            ratio_well.left() + ratio_well.width() * 0.75,
            ratio_well.center().y,
        ),
        Align2::CENTER_CENTER,
        length_text,
        font,
        length_color,
    );
}

fn draw_target_bay(
    ui: &mut egui::Ui,
    bounds: Rect,
    feedback: &Feedback<'_>,
    selected: bool,
    original: f64,
    target: &mut f64,
) {
    let bay = rect_in(bounds, 325.0, 56.0, BAY_W, 152.0);
    controls::instrument::bay(ui, bay, "Target BPM", RIGHT_ACCENT, false);
    if feedback.saved {
        paint_saved_badge(ui, bounds);
    }
    ui.add_enabled_ui(selected, |ui| {
        name_control(
            controls::stepped_slider(
                ui,
                rect_in(bounds, 345.0, 96.0, 263.0, 40.0),
                target,
                &SUPPORTED_BPMS,
                "Target BPM",
                true,
                Some(140.0),
            ),
            "Target BPM",
        );
    });
    paint_ratio_well(
        ui,
        rect_in(bounds, 345.0, 160.0, 263.0, 30.0),
        original,
        *target,
    );
}

fn status_message(
    source: &Source<'_>,
    feedback: &Feedback<'_>,
    original: f64,
    target: f64,
    previewed: bool,
) -> (String, bool) {
    if source.missing {
        return (MISSING.to_owned(), false);
    }
    if let Some(message) = feedback.message {
        return (message.to_owned(), false);
    }
    if feedback.processing {
        return ("Processing sound...".to_owned(), false);
    }
    if feedback.listening {
        let (_, audition_original, audition_target) =
            feedback.audition.unwrap_or((0, original, target));
        return (
            format!(
                "Playing {audition_original:.0} to {audition_target:.0} BPM.{}",
                if previewed {
                    ""
                } else {
                    " Settings changed since this preview."
                }
            ),
            false,
        );
    }
    if source.id.is_none() {
        return ("Select a source sound to begin.".to_owned(), false);
    }
    if original == target {
        return ("No tempo change.".to_owned(), false);
    }
    (
        if previewed {
            "Previewed · approximate pitch."
        } else {
            "Approximate pitch · listen before saving."
        }
        .to_owned(),
        true,
    )
}

fn listen_button_copy(feedback: &Feedback<'_>) -> (&'static str, &'static str) {
    match (feedback.listening, feedback.processing) {
        (true, _) => ("Stop listening", "Stop listening"),
        (false, true) => ("Listen to stretched sound", "Processing..."),
        (false, false) => ("Listen to stretched sound", "Listen"),
    }
}

fn draw_action_row(
    ui: &mut egui::Ui,
    bounds: Rect,
    source: &Source<'_>,
    feedback: &Feedback<'_>,
) -> Option<Action> {
    let enabled = source.id.is_some() && !source.missing && !feedback.processing;
    let unavailable = if feedback.processing {
        "Wait for sound processing to finish."
    } else {
        "Select an available sound to process it."
    };
    let (listen_name, listen_text) = listen_button_copy(feedback);
    let listen = controls::button_at(
        ui,
        rect_in(bounds, PAD_X, 220.0, BAY_W, 36.0),
        "listen",
        listen_text,
        controls::ButtonRole::Secondary,
        enabled || feedback.listening,
    );
    let listen_clicked = name_control(listen, listen_name)
        .disabled_hint(unavailable)
        .clicked();
    // Draw Save in every frame, also in the frame of a Listen click.
    let save_clicked = controls::button_at(
        ui,
        rect_in(bounds, 325.0, 220.0, BAY_W, 36.0),
        "save",
        "Save stretched sound",
        controls::ButtonRole::Primary,
        enabled,
    )
    .disabled_hint(unavailable)
    .clicked();
    if save_clicked {
        Some(Action::Save)
    } else if listen_clicked {
        Some(if feedback.listening {
            Action::Stop
        } else {
            Action::Listen
        })
    } else {
        None
    }
}

fn draw_status_footer(
    ui: &mut egui::Ui,
    bounds: Rect,
    source: &Source<'_>,
    feedback: &Feedback<'_>,
    status: &str,
    idle: bool,
) -> bool {
    let footer_rect = rect_in(bounds, PAD_X, 266.0, INNER_W, 34.0);
    controls::status_well(ui, footer_rect, feedback.error || source.missing);
    let footer = ui.interact(footer_rect, ui.id().with("status-footer"), Sense::hover());
    footer.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Panel, true, "Time Stretcher status")
    });
    let text_rect = rect_in(
        bounds,
        22.0,
        269.0,
        if source.missing { 460.0 } else { 596.0 },
        28.0,
    );
    let hover = if idle {
        format!(
            "{status}\nPitch preservation is approximate and can change transients or add audible \
             artifacts. Open Help for details."
        )
    } else {
        status.to_owned()
    };
    controls::status_text(
        ui,
        text_rect,
        "stretch-status",
        status,
        12.0,
        feedback.error,
        &hover,
    );
    source.missing
        && controls::button_at(
            ui,
            rect_in(bounds, 490.0, 269.0, 128.0, 28.0),
            "Import details",
            "Import details",
            controls::ButtonRole::Secondary,
            true,
        )
        .clicked()
}
