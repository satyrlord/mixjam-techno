//! Pattern tools use a flat popup on the bar strip. Only Apply and the
//! immediate actions commit an edit. Preview sends the same operation to
//! the host, which renders a copy of the pattern.

use super::*;
use pattern::Transform;

const POPUP: &str = "step-synth-pattern-tools";
const WIDTH: f32 = 456.0;
const KEY: f32 = 88.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Generator {
    Euclidean,
    Humanize,
    Variation,
    Randomise,
    Stretch,
}

#[derive(Clone, Debug)]
pub(super) struct Tools {
    generator: Generator,
    steps: u8,
    pulses: u8,
    rotation: u8,
    timing: u8,
    velocity: u8,
    similarity: u8,
    strength: u8,
    length: u8,
    focus_first: bool,
}

impl Default for Tools {
    fn default() -> Self {
        Self {
            generator: Generator::Euclidean,
            steps: BAR as u8,
            pulses: 4,
            rotation: 0,
            timing: 50,
            velocity: 50,
            similarity: 50,
            strength: 50,
            length: 2 * BAR as u8,
            focus_first: true,
        }
    }
}

enum Request {
    None,
    Preview(Transform),
    Commit(Transform),
    Cancel,
    Changed,
}

impl Request {
    fn playback(self, was_open: bool, open: bool) -> Action {
        match (open, self) {
            (false, _) if was_open => Action::CancelToolPreview,
            (true, Self::Preview(op)) => Action::PreviewTool(op),
            (_, Self::Changed) => Action::CancelToolPreview,
            _ => Action::None,
        }
    }
}

pub(super) fn close_tools(ctx: &egui::Context) {
    egui::Popup::close_id(ctx, egui::Id::new(POPUP));
}

pub(super) fn show(
    ui: &mut egui::Ui,
    rect: Rect,
    state: &mut StepSynthState,
    editor: &mut Editor,
    available: bool,
) -> Action {
    let anchor = key(ui, rect, Key::new("Pattern tools", "Tools"))
        .hover_hint("Transform the selection or loop, or preview a generator.");
    let was_open = editor.tools_open();
    let request = if open_requested(ui, &anchor, editor) {
        popup(&anchor, state, editor, available)
    } else {
        Request::None
    };
    if let Request::Commit(op) = request {
        editor.apply_tool(state, op);
    }
    if matches!(request, Request::Commit(_) | Request::Cancel) {
        close_tools(ui.ctx());
        anchor.request_focus();
    }
    if !egui::Popup::is_id_open(ui.ctx(), egui::Id::new(POPUP)) {
        editor.tool_target = None;
    }
    ui.ctx().accesskit_node_builder(anchor.id, |node| {
        node.set_expanded(editor.tools_open());
    });
    request.playback(was_open, editor.tools_open())
}

fn open_requested(ui: &egui::Ui, anchor: &Response, editor: &mut Editor) -> bool {
    let id = egui::Id::new(POPUP);
    let requested = std::mem::take(&mut editor.show_tools);
    if !controls::layer_allows_input(ui) {
        close_tools(ui.ctx());
    } else if requested {
        egui::Popup::open_id(ui.ctx(), id);
    } else if anchor.clicked() {
        egui::Popup::toggle_id(ui.ctx(), id);
    }
    egui::Popup::is_id_open(ui.ctx(), id)
}

fn popup(
    anchor: &Response,
    state: &StepSynthState,
    editor: &mut Editor,
    available: bool,
) -> Request {
    let ctx = &anchor.ctx;
    // The floating windows draw after the board. Consume Escape here so
    // the same key cannot dismiss a second surface.
    if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        return Request::Cancel;
    }
    if editor.tools_changed(state) {
        return Request::Cancel;
    }
    if !editor.tools_open() {
        let target = Target::new(state, editor);
        editor.tools = Tools {
            steps: target.span,
            pulses: target.span.min(4),
            length: if 2 * target.span > target.max_length {
                (target.span / 2).max(1)
            } else {
                2 * target.span
            },
            ..Tools::default()
        };
        editor.tool_target = Some(Box::new(target));
    }
    let Some(target) = editor.tool_target.as_deref() else {
        return Request::Cancel;
    };
    cycle_focus(ctx, POPUP);
    theme::without_hardware(|| {
        egui::Popup::from_response(anchor)
            .id(egui::Id::new(POPUP))
            .open_memory(None)
            // Keep the ruler, selected steps and playback marker in view.
            .align(egui::RectAlign::TOP_END)
            .gap(4.0)
            .width(WIDTH + 22.0)
            .frame(egui::Frame::popup(&ctx.style()).inner_margin(10))
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| editor.tools.panel(ui, target, available))
            .map_or(Request::None, |popup| popup.inner)
    })
}

pub(super) fn end_popup_scope(ui: &egui::Ui) {
    form::ring::end(ui.ctx());
    name_accesskit_bounds(
        ui.ctx(),
        ui.unique_id(),
        egui::accesskit::Role::Toolbar,
        "Step synth",
        ui.min_rect(),
    );
}

pub(super) fn cycle_focus(ctx: &egui::Context, popup: &str) {
    let reverse = ctx.input(|input| input.modifiers.shift);
    let modifiers = if reverse {
        egui::Modifiers::SHIFT
    } else {
        egui::Modifiers::NONE
    };
    if ctx.input_mut(|input| input.consume_key(modifiers, egui::Key::Tab)) {
        form::ring::cycle(ctx, popup, reverse);
    }
}

/// The popup keeps one baseline. A change to the grid, selection or
/// voice outside the popup invalidates the displayed preview.
#[derive(Clone, Debug)]
pub(super) struct Target {
    original: StepSynthState,
    selection: Option<(usize, usize)>,
    voice: usize,
    octave: i8,
    label: String,
    pitched: bool,
    span: u8,
    max_length: u8,
}

impl Target {
    pub(super) fn matches(&self, state: &StepSynthState, editor: &Editor) -> bool {
        self.selection == editor.selection
            && self.voice == editor.drum_voice
            && self.octave == editor.octave
            && self.original == *state
    }

    fn new(state: &StepSynthState, editor: &Editor) -> Self {
        let drums = state.active_drums();
        let voice = drums.and_then(|kit| kit.voices.get(editor.drum_voice));
        let cycle = voice.and_then(|voice| voice.cycle_length);
        let name = drums.map_or("Notes", |kit| kit.kit.voice_name(editor.drum_voice));
        let (label, span, max_length) = if let Some((a, b)) = editor.selection {
            let span = (a.abs_diff(b) + 1).min(STEPS) as u8;
            let span = span.min(cycle.unwrap_or(span));
            let label = if a == b {
                format!("{name}  ·  Step {}", a + 1)
            } else {
                format!("{name}  ·  Steps {}–{}", a.min(b) + 1, a.max(b) + 1)
            };
            (label, span, span)
        } else {
            let span = cycle.unwrap_or(state.length);
            let unit = if span == 1 { "step" } else { "steps" };
            (format!("{name}  ·  {span} {unit}"), span, STEPS as u8)
        };
        Self {
            original: state.clone(),
            selection: editor.selection,
            voice: editor.drum_voice,
            octave: editor.octave,
            label,
            pitched: drums.is_none(),
            span,
            max_length,
        }
    }
}

fn section_heading(ui: &mut egui::Ui, title: &str, detail: &str) {
    ui.horizontal(|ui| {
        ui.label(heading(title, 15.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.colored_label(roles().muted, detail);
        });
    });
}

impl Tools {
    fn panel(&mut self, ui: &mut egui::Ui, target: &Target, available: bool) -> Request {
        ui.set_width(WIDTH);
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 6.0);
        ui.spacing_mut().button_padding = Vec2::new(5.0, 4.0);
        form::ring::begin(ui.ctx(), POPUP);
        section_heading(ui, "Apply now", &target.label);
        let mut edit = None;
        self.rhythm_keys(ui, &mut edit);
        if target.pitched {
            pitch_keys(ui, &mut edit);
        }
        ui.separator();
        section_heading(ui, "Generate", "Preview keeps the pattern unchanged.");
        let before = self.operation();
        self.tabs(ui);
        self.parameters(ui, target);
        let op = self.operation();
        let action = footer(ui, op, available);
        end_popup_scope(ui);
        match (edit, action) {
            (Some(op), _) => Request::Commit(op),
            (_, Request::None) if before != op => Request::Changed,
            (_, request) => request,
        }
    }

    fn rhythm_keys(&mut self, ui: &mut egui::Ui, edit: &mut Option<Transform>) {
        use Transform::*;
        ui.horizontal(|ui| {
            for (op, name, text, hint) in [
                (
                    Shift(-1),
                    "Shift left",
                    "Shift ←",
                    "Move one step earlier. Wrap the first step to the end.",
                ),
                (
                    Shift(1),
                    "Shift right",
                    "Shift →",
                    "Move one step later. Wrap the last step to the start.",
                ),
                (
                    Reverse,
                    "Reverse",
                    "Reverse",
                    "Reverse the order and keep each note with its ties.",
                ),
                (
                    DoubleTime,
                    "Double time",
                    "Double time",
                    "Play twice as fast and keep the loop length.",
                ),
                (
                    HalfTime,
                    "Half time",
                    "Half time",
                    "Play at half speed. Drop hits beyond the end.",
                ),
            ] {
                let response = immediate_button(ui, KEY, name, text, hint);
                if self.focus_first && response.enabled() {
                    response.request_focus();
                    self.focus_first = false;
                }
                if response.clicked() {
                    *edit = Some(op);
                }
            }
        });
    }

    fn tabs(&mut self, ui: &mut egui::Ui) {
        use Generator::*;
        ui.horizontal(|ui| {
            for (kind, name, text, hint) in [
                (
                    Euclidean,
                    "Euclidean",
                    "Euclidean",
                    "Space hits evenly over a cycle.",
                ),
                (
                    Humanize,
                    "Humanize",
                    "Humanize",
                    "Vary hit timing and velocity.",
                ),
                (
                    Variation,
                    "Variation",
                    "Variation",
                    "Vary rhythm and expression. Pitched notes follow the scale.",
                ),
                (
                    Randomise,
                    "Vary expression",
                    "Vary expression",
                    "Vary expression without moving hits or changing pitch.",
                ),
                (
                    Stretch,
                    "Stretch pattern",
                    "Stretch",
                    "Fit the events to a new length in steps.",
                ),
            ] {
                let active = self.generator == kind;
                // Give the longer expression label the space saved on the other tabs.
                let width = if kind == Randomise { 120.0 } else { 80.0 };
                let tab = egui::Button::new(text)
                    .selected(active)
                    .min_size(Vec2::new(width, 28.0));
                let response = control(ui.add(tab), name, hint);
                ui.ctx().accesskit_node_builder(response.id, |node| {
                    node.set_toggled(active.into());
                });
                if response.clicked() {
                    self.generator = kind;
                }
            }
        });
    }

    fn operation(&self) -> Transform {
        match self.generator {
            Generator::Euclidean => Transform::Euclidean {
                cycle_len: self.steps,
                pulses: self.pulses,
                rotation: i32::from(self.rotation),
            },
            Generator::Humanize => Transform::Humanize {
                timing: f32::from(self.timing) / 100.0,
                velocity: f32::from(self.velocity) / 100.0,
            },
            Generator::Variation => Transform::Variation {
                similarity: f32::from(self.similarity) / 100.0,
            },
            Generator::Randomise => Transform::Randomise {
                strength: f32::from(self.strength) / 100.0,
            },
            Generator::Stretch => Transform::Stretch(self.length),
        }
    }

    fn parameters(&mut self, ui: &mut egui::Ui, target: &Target) {
        ui.horizontal(|ui| match self.generator {
            Generator::Euclidean => {
                number(
                    ui,
                    "Steps",
                    "Euclidean steps",
                    &mut self.steps,
                    1..=target.span,
                    "Set the number of steps in one cycle.",
                );
                number(
                    ui,
                    "Pulses",
                    "Euclidean pulses",
                    &mut self.pulses,
                    0..=self.steps,
                    "Set the number of hits in one cycle.",
                );
                number(
                    ui,
                    "Rotation",
                    "Euclidean rotation",
                    &mut self.rotation,
                    0..=self.steps - 1,
                    "Move the first hit later by this many steps.",
                );
            }
            Generator::Humanize => {
                number(
                    ui,
                    "Timing %",
                    "Humanize timing",
                    &mut self.timing,
                    0..=100,
                    "At 100%, move each hit by up to a quarter step.",
                );
                number(
                    ui,
                    "Velocity %",
                    "Humanize velocity",
                    &mut self.velocity,
                    0..=100,
                    "At 100%, vary each velocity by up to 20 points.",
                );
            }
            Generator::Variation => number(
                ui,
                "Similarity %",
                "Variation similarity",
                &mut self.similarity,
                0..=100,
                "At 100%, keep the original pattern.",
            ),
            Generator::Randomise => number(
                ui,
                "Strength %",
                "Expression strength",
                &mut self.strength,
                0..=100,
                "At 0%, keep the original expression.",
            ),
            Generator::Stretch => number(
                ui,
                "Steps",
                "Stretch length",
                &mut self.length,
                1..=target.max_length,
                "Set the new loop or voice length. A selection keeps its boundaries.",
            ),
        });
    }
}

fn pitch_keys(ui: &mut egui::Ui, edit: &mut Option<Transform>) {
    ui.horizontal(|ui| {
        if immediate_button(
            ui,
            KEY,
            "Invert",
            "Invert",
            "Mirror pitches around the middle of the pitch range.",
        )
        .clicked()
        {
            *edit = Some(Transform::Invert {
                pivot: None,
                snap: false,
            });
        }
        if immediate_button(
            ui,
            KEY,
            "Legato",
            "Legato",
            "Hold notes to the next attack or to the end.",
        )
        .clicked()
        {
            *edit = Some(Transform::Legato);
        }
        ui.add_space(8.0);
        ui.label("Transpose");
        for semitones in [-12_i8, -1, 1, 12] {
            let text = format!("{semitones:+}");
            let name = format!("Transpose {text}");
            let unit = if semitones.abs() == 1 {
                "semitone"
            } else {
                "semitones"
            };
            let hint = format!("Shift all pitches by {text} {unit}.");
            if immediate_button(ui, 43.0, &name, &text, &hint).clicked() {
                *edit = Some(Transform::Transpose(semitones));
            }
        }
    });
}

fn number(
    ui: &mut egui::Ui,
    label: &str,
    name: &str,
    value: &mut u8,
    range: std::ops::RangeInclusive<u8>,
    hint: &str,
) {
    ui.label(label);
    ui.push_id(name, |ui| {
        ui.spacing_mut().interact_size.x = 56.0;
        let field = egui::DragValue::new(value).speed(1.0).range(range.clone());
        control(ui.add(field), name, hint);
        // Increment actions can move a DragValue past its limit for one frame.
        *value = (*value).clamp(*range.start(), *range.end());
    });
    ui.add_space(12.0);
}

fn immediate_button(ui: &mut egui::Ui, width: f32, name: &str, text: &str, hint: &str) -> Response {
    let button = egui::Button::new(text).min_size(Vec2::new(width, 28.0));
    control(ui.add(button), name, &format!("Apply now. {hint}"))
}

fn control(response: Response, name: &str, hint: &str) -> Response {
    form::register(&response);
    name_control(response, name).hover_hint(hint)
}

fn footer(ui: &mut egui::Ui, op: Transform, available: bool) -> Request {
    ui.horizontal(|ui| {
        let preview = ui.add_enabled(
            available,
            egui::Button::new("Preview").min_size(Vec2::new(KEY, 28.0)),
        );
        let preview = control(
            preview,
            "Preview pattern",
            "Listen to the result without editing the pattern.",
        )
        .disabled_hint(NO_SOURCE);
        ui.add_space(WIDTH - 3.0 * KEY - 12.0);
        let apply = egui::Button::new(egui::RichText::new("Apply").color(roles().on_light))
            .fill(roles().accent)
            .min_size(Vec2::new(KEY, 28.0));
        let apply = control(
            ui.add(apply),
            "Apply pattern",
            "Apply the generator as one edit. Ctrl+Z takes it back.",
        );
        focus_outline(ui, &apply, roles().on_light);
        let cancel = control(
            ui.add(egui::Button::new("Cancel").min_size(Vec2::new(KEY, 28.0))),
            "Cancel pattern tools",
            "Stop the preview and keep the original pattern.",
        );
        if apply.clicked() {
            Request::Commit(op)
        } else if cancel.clicked() {
            Request::Cancel
        } else if preview.clicked() {
            Request::Preview(op)
        } else {
            Request::None
        }
    })
    .inner
}
