//! The cards of the clip pages: the fade and sound cards that one clip and
//! several clips share, and the row layout of every card.
use super::sound::{FadeFields, Fields, Sound};
use super::*;
use crate::controls::{FadeEdge, NumberField, curve_field, gain_field, number_field};
use crate::mixer::card_surface;
use egui::accesskit::{Action, ActionData, Toggled};
use mixjam_techno::application::{Fade, MAX_PITCH_CENTS, TICKS_PER_BEAT};

/// The field order is also the keyboard order. A discrete edit starts a new
/// undo step even when a previous drag used the same field.
pub(super) fn sound_cards(
    ui: &mut egui::Ui,
    sound: &mut Sound,
    mixed: Fields,
    rooms: [u32; 2],
) -> (Fields, bool) {
    let mut discrete = false;
    section_heading(ui, "Fades (beats)");
    let rows = card(ui, 2);
    let fade_in = fade_row(
        ui,
        row(rows, 0),
        FadeEdge::In,
        &mut sound.fades.fade_in,
        mixed.fade_in,
        rooms[0],
        &mut discrete,
    );
    let fade_out = fade_row(
        ui,
        row(rows, 1),
        FadeEdge::Out,
        &mut sound.fades.fade_out,
        mixed.fade_out,
        rooms[1],
        &mut discrete,
    );

    section_heading(ui, "Sound");
    let rows = card(ui, 3);
    let gain = gain_row(ui, row(rows, 0), &mut sound.gain, mixed.gain, &mut discrete);
    let (semitones, cents) = pitch_row(ui, row(rows, 1), sound, mixed, &mut discrete);
    let reverse = reverse_row(ui, row(rows, 2), &mut sound.reverse, mixed.reverse);
    let touched = Fields {
        fade_in,
        fade_out,
        gain,
        semitones,
        cents,
        reverse,
    };
    (touched, discrete || touched.discrete())
}

fn split_values(field: Rect, split: f32) -> [Rect; 2] {
    [
        Rect::from_x_y_ranges(field.left()..=split - 2.0, field.y_range()),
        Rect::from_x_y_ranges(split + 2.0..=field.right(), field.y_range()),
    ]
}

fn fade_row(
    ui: &mut egui::Ui,
    at: Rect,
    edge: FadeEdge,
    fade: &mut Fade,
    mixed: FadeFields,
    room: u32,
    discrete: &mut bool,
) -> FadeFields {
    let (label, hint) = match edge {
        FadeEdge::In => (
            "Fade in",
            "Fade in from the clip's start, in beats. 0 is no fade.",
        ),
        FadeEdge::Out => (
            "Fade out",
            "Fade out to the end of the clip's sound, in beats: the clip's end, or \
             earlier where the sound runs out. 0 is no fade.",
        ),
    };
    row_label(ui, at, label);
    let mut field = values(at);
    field.min.x -= 8.0;
    let [beats_rect, curve_rect] = split_values(field, field.left() + 78.0);
    let edge = edge.label();
    let mut beats = f64::from(fade.ticks) / f64::from(TICKS_PER_BEAT);
    let ticks = number_field(
        ui,
        beats_rect,
        NumberField {
            name: &format!("{CLIP} fade {edge} (beats)"),
            range: 0.0..=f64::from(room) / f64::from(TICKS_PER_BEAT),
            speed: 1.0 / 16.0,
            affixes: ("", ""),
            mixed: mixed.ticks,
            hint,
        },
        &mut beats,
        discrete,
    );
    if ticks {
        fade.ticks = ((beats * f64::from(TICKS_PER_BEAT)).round() as u32).min(room);
    }
    let name = format!("{CLIP} fade {edge} curve");
    let picked = curve_field(ui, curve_rect, &name, fade.curve, mixed.curve);
    if let Some(curve) = picked {
        fade.curve = curve;
    }
    FadeFields {
        ticks,
        curve: picked.is_some(),
    }
}

fn gain_row(
    ui: &mut egui::Ui,
    at: Rect,
    current: &mut f32,
    mixed: bool,
    discrete: &mut bool,
) -> bool {
    row_label(ui, at, "Gain");
    let field = values(at);
    let fader = Rect::from_x_y_ranges(field.left()..=field.right() - 70.0, field.y_range());
    let value = Rect::from_x_y_ranges(field.right() - 66.0..=field.right(), field.y_range());
    let mut gain = *current;
    let mut fader_ui = ui.new_child(egui::UiBuilder::new().id_salt("gain-fader").max_rect(fader));
    if mixed {
        fader_ui.multiply_opacity(0.45);
    }
    let set_gain = lanes::clip_fader(&mut fader_ui, fader, CLIP, &mut gain);
    let moved = set_gain && (mixed || gain != *current);
    if moved {
        *current = gain;
    }
    let edited = gain_field(
        ui,
        value,
        &format!("{CLIP} gain value"),
        current,
        mixed && !set_gain,
        discrete,
    );
    moved || edited
}

fn pitch_row(
    ui: &mut egui::Ui,
    at: Rect,
    sound: &mut Sound,
    mixed: Fields,
    discrete: &mut bool,
) -> (bool, bool) {
    row_label(ui, at, "Pitch");
    let field = values(at);
    let [coarse, fine] = split_values(field, field.center().x);
    let semitones = number_field(
        ui,
        coarse,
        NumberField {
            name: &format!("{CLIP} pitch (semitones)"),
            range: -MAX_PITCH_CENTS / 100..=MAX_PITCH_CENTS / 100,
            speed: 0.1,
            affixes: ("", " st"),
            mixed: mixed.semitones,
            hint: "Transpose the clip in semitones. Its length and timing stay the same.",
        },
        &mut sound.semitones,
        discrete,
    );
    let cents = number_field(
        ui,
        fine,
        NumberField {
            name: &format!("{CLIP} pitch (cents)"),
            range: -99..=99,
            speed: 0.5,
            affixes: ("", " ct"),
            mixed: mixed.cents,
            hint: "Fine-tune the clip in cents, hundredths of a semitone.",
        },
        &mut sound.cents,
        discrete,
    );
    (semitones, cents)
}

fn requested_reverse(ui: &egui::Ui, id: egui::Id) -> Option<bool> {
    if !controls::layer_allows_input(ui) {
        return None;
    }
    ui.input(|input| {
        input
            .accesskit_action_requests(id, Action::SetValue)
            .filter_map(|request| match request.data {
                Some(ActionData::NumericValue(0.0)) => Some(false),
                Some(ActionData::NumericValue(1.0)) => Some(true),
                _ => None,
            })
            .last()
    })
}

fn next_reverse(
    current: bool,
    mixed: bool,
    clicked: bool,
    requested: Option<bool>,
) -> Option<bool> {
    let next = requested.or_else(|| clicked.then_some(!(current && !mixed)))?;
    (mixed || next != current).then_some(next)
}

fn reverse_row(ui: &mut egui::Ui, at: Rect, current: &mut bool, mixed: bool) -> bool {
    row_label(ui, at, "Reverse");
    let field = values(at);
    let name = format!("{CLIP} reverse");
    let requested = requested_reverse(ui, ui.id().with(name.as_str()));
    let mut shown = requested.unwrap_or(*current && !mixed);
    let response = controls::toggle_at(
        ui,
        Rect::from_x_y_ranges(field.left()..=field.left() + 30.0, field.y_range()),
        &name,
        "",
        &mut shown,
    );
    let next = next_reverse(*current, mixed, response.clicked(), requested);
    if let Some(reverse) = next {
        *current = reverse;
    }
    let state = if mixed && next.is_none() {
        Toggled::Mixed
    } else {
        (*current).into()
    };
    show_direction(ui, &response, field, state);
    name_control(response, &name).hover_hint(
        "Play the clip's sound backwards within the clip, for reversed swells and risers. \
         Its fades, pitch, and gain stay where they are.",
    );
    next.is_some()
}

/// Use the same state for the visible direction and the accessible switch.
fn show_direction(ui: &egui::Ui, response: &Response, field: Rect, state: Toggled) {
    let allowed = controls::control_allows_input(ui, response);
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_toggled(state);
        if state == Toggled::Mixed {
            node.set_description("Some selected clips play backwards.");
        }
        if allowed {
            node.add_action(Action::SetValue);
        }
    });
    let direction = match state {
        Toggled::Mixed => "Some play backwards",
        Toggled::True => "Plays backwards",
        Toggled::False => "Plays forwards",
    };
    ui.painter().text(
        Pos2::new(field.left() + 38.0, field.center().y),
        Align2::LEFT_CENTER,
        direction,
        FontId::proportional(12.0),
        roles().strip_text,
    );
}

/// A card of `rows` field rows on the strip surface, at the page's width.
pub(super) fn card(ui: &mut egui::Ui, rows: usize) -> Rect {
    let width = ui.available_width();
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(width, rows as f32 * ROW + 8.0), Sense::hover());
    card_surface(ui, rect);
    rect
}

/// The field row `index` of a card.
pub(super) fn row(card: Rect, index: usize) -> Rect {
    Rect::from_min_size(
        card.min + Vec2::new(0.0, 4.0 + index as f32 * ROW),
        Vec2::new(card.width(), ROW),
    )
}

/// A row's value column: every field starts at the same place.
pub(super) fn values(row: Rect) -> Rect {
    Rect::from_x_y_ranges(
        row.left() + VALUES..=row.right() - 8.0,
        row.center().y - 11.0..=row.center().y + 11.0,
    )
}

pub(super) fn row_label(ui: &egui::Ui, row: Rect, text: &str) {
    ui.painter().text(
        row.left_center() + Vec2::new(10.0, 0.0),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(12.0),
        roles().strip_text,
    );
}
