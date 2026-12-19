//! The settings column at the left of the board, and the effects pane that
//! takes the grid's place.
use super::super::hardware;
use super::*;

#[path = "settings/drums.rs"]
mod drums;

/// Preset and the save actions frame the scrolling settings.
pub(super) fn settings(
    ui: &mut egui::Ui,
    rect: Rect,
    mut source: Source<'_>,
    state: &mut StepSynthState,
    editor: &mut Editor,
    icons: Option<&RailIcons>,
) -> Action {
    let footer = rect.with_min_y(rect.bottom() - 28.0);
    preset_row(
        ui,
        Place {
            origin: rect.min,
            width: rect.width(),
        },
        state,
        editor,
    );
    // Use the plate's right inset for a wider wheel and drag target,
    // keeping 2 points clear of the plate edge and bevel.
    let width = rect.width() - 12.0;
    let rect = rect
        .with_min_y(rect.top() + 34.0)
        .with_max_y(footer.top() - 6.0)
        .with_max_x(rect.right() + 4.0);
    let mut column = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("step-synth-settings")
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    column.set_clip_rect(rect.intersect(ui.clip_rect()));
    scroll_style(&mut column);
    let scroll = &mut column.style_mut().spacing.scroll;
    scroll.bar_inner_margin = 2.0;
    scroll.bar_width = 14.0;
    let panel = egui::ScrollArea::vertical()
        .id_salt("step-synth-scroll")
        .auto_shrink([false, false])
        .max_height(rect.height())
        .show(&mut column, |ui| {
            let (bounds, _) = ui.allocate_exact_size(Vec2::new(width, 48.0), Sense::hover());
            let at = Place {
                origin: bounds.min,
                width,
            };
            controls::section(ui, at.rect(0.0, 0.0, width, 20.0), "Source");
            source_mode_keys(ui, at, state, editor);
            source.mode = state.source_mode;
            if let Some(kit) = state.active_drums_mut() {
                let pattern_at = drums::kit_section(ui, at, kit, editor);
                let action = pattern_section(ui, pattern_at, state, editor, icons);
                let layer = drums::voice_section(ui, pattern_at.down(102.0), state, editor);
                return layer.or(action).unwrap_or(Action::None);
            }
            let (action, offset) = if source.mode == pattern::SourceMode::Synth {
                synth_source_controls(ui, at, state, editor);
                (None, OSCILLATOR_ROW_PITCH)
            } else {
                (sample_source_controls(ui, at, &source, state, editor), 0.0)
            };
            let at = at.down(offset);
            let pattern = pattern_section(ui, at.down(186.0), state, editor, icons);
            tempo_section(ui, at.down(288.0), state, editor);
            voice_section(ui, at, state, editor);
            ui.expand_to_include_y(at.origin.y + SETTINGS_HEIGHT);
            pattern.or(action).unwrap_or(Action::None)
        });
    super::super::view::name_scroll_area(&column, "step-synth-scroll", "Step synth settings");
    save_keys(ui, footer, icons, source.available_for(state.source_mode)).unwrap_or(panel.inner)
}

/// Where the column's content sits: its top left and its width.
#[derive(Clone, Copy)]
struct Place {
    origin: Pos2,
    width: f32,
}

impl Place {
    fn down(self, y: f32) -> Self {
        Self {
            origin: self.point(0.0, y),
            ..self
        }
    }

    fn point(self, x: f32, y: f32) -> Pos2 {
        self.origin + Vec2::new(x, y)
    }

    fn rect(self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.point(x, y), Vec2::new(w, h))
    }

    /// The width of a key in a row of two.
    fn half(self) -> f32 {
        (self.width - 6.0) / 2.0
    }
}

/// Name the edit when a setting changed, for the undo message.
fn named_change<T: PartialEq>(editor: &mut Editor, before: T, after: T, what: &'static str) {
    if before != after {
        editor.edit(what);
    }
}

fn settings_key(ui: &mut egui::Ui, rect: Rect, spec: Key<'_>) -> Response {
    let response = key(ui, rect, spec);
    controls::reveal_focus(ui, &response);
    response
}

fn source_mode_keys(ui: &mut egui::Ui, at: Place, state: &mut StepSynthState, editor: &mut Editor) {
    let width = (at.width - 12.0) / 3.0;
    for (index, (text, mode, hint)) in [
        (
            "Sample",
            pattern::SourceMode::Sample,
            "Play the chosen WAV or PXD file, or the selected palette sound.",
        ),
        (
            "Synth",
            pattern::SourceMode::Synth,
            "Play the built-in oversampled oscillator without an audio sample.",
        ),
        (
            "Drums",
            pattern::SourceMode::Drums,
            "Play a drum kit. Switching sources keeps both grids.",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let selected = state.source_mode == mode;
        let response = settings_key(
            ui,
            at.rect(index as f32 * (width + 6.0), 24.0, width, 24.0),
            Key {
                selected: Some(selected),
                ..Key::new(&format!("Source mode {text}"), text)
            },
        )
        .hover_hint(hint);
        if response.clicked() && !selected {
            state.set_source_mode(mode);
            editor.edit("the source mode change");
        }
    }
}

fn sample_readout(ui: &mut egui::Ui, rect: Rect, name: &str, text: &str, full: &str) {
    controls::well(ui, rect);
    let (source_font, source_color) = well_text_style(12.5);
    let label = ui.put(
        rect.shrink2(Vec2::new(8.0, 4.0)),
        egui::Label::new(
            egui::RichText::new(text)
                .font(source_font)
                .color(source_color),
        )
        .truncate(),
    );
    named(&label, egui::WidgetType::Label, name);
    ui.ctx().accesskit_node_builder(label.id, |node| {
        node.set_label(name);
        node.set_value(full);
    });
    label.hover_hint(full);
}

fn sample_source_controls(
    ui: &mut egui::Ui,
    at: Place,
    source: &Source<'_>,
    state: &mut StepSynthState,
    editor: &mut Editor,
) -> Option<Action> {
    let (width, half) = (at.width, at.half());
    sample_readout(
        ui,
        at.rect(0.0, 54.0, width, 28.0),
        "Step synth source sound",
        source.name,
        source.name,
    );
    let mut action = None;
    for (x, text, selected, next, hint) in [
        (
            0.0,
            "Palette sound",
            !source.explicit_file,
            Action::PaletteSource,
            "Play the sound selected in the palette.",
        ),
        (
            half + 6.0,
            "Source file…",
            source.explicit_file,
            Action::ChooseSource,
            "Choose a WAV or PXD file to play instead of the palette sound. \
             The pattern file keeps the choice.",
        ),
    ] {
        if settings_key(
            ui,
            at.rect(x, 88.0, half, 28.0),
            Key {
                selected: Some(selected),
                ..Key::new(text, text)
            },
        )
        .hover_hint(hint)
        .clicked()
        {
            action = Some(next);
        }
    }
    let before = state.start_ms;
    let high = source
        .length_ms
        .map_or(*pattern::START_MS_RANGE.end(), |ms| {
            (ms - 1.0).floor().clamp(
                *pattern::START_MS_RANGE.start(),
                *pattern::START_MS_RANGE.end(),
            )
        });
    dial(
        ui,
        at.rect(0.0, 122.0, half, 48.0),
        &mut state.start_ms,
        controls::RotarySpec {
            name: "Start",
            low: *pattern::START_MS_RANGE.start(),
            high,
            reset: 0.0,
            step: 1.0,
            decimals: 0,
            logarithmic: false,
            choices: &[],
            size: controls::DialSize::Medium(36.0),
        },
        "Start is where each note starts to read the source, in ms. Raise it to \
         cut the silence before the sound's first hit, so notes play on the beat.",
    );
    named_change(editor, before, state.start_ms, "the start change");
    let response = settings_key(
        ui,
        at.rect(half + 6.0, 122.0, half, 28.0),
        Key {
            enabled: source.playable(),
            ..Key::new("Find start", "Find start")
        },
    );
    let response = if source.playable() {
        response.hover_hint("Set Start to the source's first hit.")
    } else {
        response.disabled_hint(NO_SOURCE)
    };
    if response.clicked() {
        action = Some(Action::FindStart);
    }
    let looped = state.loop_source;
    loop_source_toggle(ui, at, half, &mut state.loop_source);
    named_change(editor, looped, state.loop_source, "the loop source change");
    action
}

fn loop_source_toggle(ui: &mut egui::Ui, at: Place, half: f32, value: &mut bool) {
    let hit = at.rect(half, 150.0, 110.0, 26.0);
    let response = if theme::hardware() {
        controls::toggle_at(ui, hit, "Loop source", "Loop source", value)
    } else {
        let label_at = at.point(half + 30.0, 163.0);
        // The compact source row places its label separately from the switch,
        // so the full text fits before the settings column's scroll bar.
        let response = controls::toggle_at(ui, hit, "Loop source", "", value);
        left_text(ui, label_at, "Loop source", 13.0, roles().legend);
        response
    };
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Checkbox,
            response.enabled(),
            *value,
            "Loop source",
        )
    });
    let status = format!("Loop source: {}", if *value { "on" } else { "off" });
    let tooltip = format!(
        "{status}\n\n\
         On: Repeats the entire source audio from its beginning whenever it reaches the end, \
         for as long as the current note is allowed to play. It does not use embedded loop \
         points.\n\n\
         Off: Plays the source once per note. If it ends before the next note, the remaining \
         interval has no source audio.\n\n\
         Every new note restarts the source, unless the note before it slides into it. \
         Repetition lasts through the note's ties and its gate. \
         Loop source does not repeat the pattern or lengthen the sound."
    );
    response.hover_hint(tooltip);
}

fn synth_source_controls(
    ui: &mut egui::Ui,
    at: Place,
    state: &mut StepSynthState,
    editor: &mut Editor,
) {
    let (width, half) = (at.width, at.half());
    let third = (width - 12.0) / 3.0;
    for (i, (text, name, wave)) in [
        ("Saw", "Oscillator Saw", pattern::OscWaveform::Saw),
        ("Sq", "Oscillator Square", pattern::OscWaveform::Square),
        ("Tri", "Oscillator Triangle", pattern::OscWaveform::Triangle),
    ]
    .into_iter()
    .enumerate()
    {
        let selected = state.osc_waveform == wave;
        if settings_key(
            ui,
            at.rect(i as f32 * (third + 6.0), 54.0, third, 28.0),
            Key {
                selected: Some(selected),
                ..Key::new(name, text)
            },
        )
        .hover_hint("Built-in oscillator waveform.")
        .clicked()
            && !selected
        {
            state.osc_waveform = wave;
            editor.edit("the waveform change");
        }
    }
    left_text(ui, at.point(2.0, 102.0), "Octave", 13.0, roles().legend);
    let (min_oct, max_oct) = (
        *pattern::OSC_OCTAVE_RANGE.start(),
        *pattern::OSC_OCTAVE_RANGE.end(),
    );
    let before_oct = state.osc_octave;
    if settings_key(
        ui,
        at.rect(width - 108.0, 88.0, 28.0, 28.0),
        Key {
            enabled: state.osc_octave > min_oct,
            ..Key::new("Synth octave down", "−")
        },
    )
    .hover_hint("Play the oscillator one octave lower.")
    .disabled_hint("The oscillator is at its lowest octave.")
    .clicked()
    {
        state.osc_octave = (state.osc_octave - 1).max(min_oct);
    }
    let oct_well = at.rect(width - 76.0, 90.0, 44.0, 24.0);
    controls::well(ui, oct_well);
    let oct_label = if state.osc_octave > 0 {
        format!("+{}", state.osc_octave)
    } else {
        format!("{}", state.osc_octave)
    };
    let (well_font, well_color) = well_text_style(12.5);
    ui.painter().text(
        oct_well.center(),
        Align2::CENTER_CENTER,
        &oct_label,
        well_font,
        well_color,
    );
    if settings_key(
        ui,
        at.rect(width - 28.0, 88.0, 28.0, 28.0),
        Key {
            enabled: state.osc_octave < max_oct,
            ..Key::new("Synth octave up", "+")
        },
    )
    .hover_hint("Play the oscillator one octave higher.")
    .disabled_hint("The oscillator is at its highest octave.")
    .clicked()
    {
        state.osc_octave = (state.osc_octave + 1).min(max_oct);
    }
    named_change(editor, before_oct, state.osc_octave, "the octave change");

    let before_sub = state.osc_sub;
    oscillator_dial(
        ui,
        at.rect(0.0, 122.0, half, 48.0),
        &mut state.osc_sub,
        100.0,
        controls::RotarySpec {
            step: 2.0,
            decimals: 0,
            ..dial_spec("Sub")
        },
        "Sub mixes a square oscillator one octave below the primary waveform.",
    );
    named_change(editor, before_sub, state.osc_sub, "the sub level change");

    let pitch_well = at.rect(half + 6.0, 132.0, half, 28.0);
    controls::well(ui, pitch_well);
    let hz = 65.406 * 2.0_f64.powi(i32::from(state.osc_octave));
    let pitch_text = format!("C{} · {:.0} Hz", 2 + state.osc_octave, hz);
    let (pitch_font, pitch_color) = well_text_style(12.0);
    ui.painter().text(
        pitch_well.center(),
        Align2::CENTER_CENTER,
        &pitch_text,
        pitch_font,
        pitch_color,
    );
    second_oscillator(ui, at, state, editor);
}

fn dial_spec(name: &str) -> controls::RotarySpec<'_> {
    controls::RotarySpec {
        name,
        low: 0.0,
        high: 100.0,
        reset: 0.0,
        step: 1.0,
        decimals: 1,
        logarithmic: false,
        choices: &[],
        size: controls::DialSize::Medium(36.0),
    }
}

fn oscillator_dial(
    ui: &mut egui::Ui,
    rect: Rect,
    value: &mut f32,
    scale: f64,
    spec: controls::RotarySpec<'_>,
    hint: &str,
) {
    let mut display = f64::from(*value) * scale;
    dial(ui, rect, &mut display, spec, hint);
    if display.is_finite() {
        *value = (display.clamp(spec.low, spec.high) / scale) as f32;
    }
}

fn second_oscillator(
    ui: &mut egui::Ui,
    at: Place,
    state: &mut StepSynthState,
    editor: &mut Editor,
) {
    let y = 122.0 + OSCILLATOR_ROW_PITCH;
    let half = at.half();
    let mix = state.osc2_mix;
    oscillator_dial(
        ui,
        at.rect(0.0, y, half, 48.0),
        &mut state.osc2_mix,
        100.0,
        dial_spec("Osc 2"),
        "Set the second oscillator level in percent. At 0, the second oscillator is silent.",
    );
    named_change(editor, mix, state.osc2_mix, "the Osc 2 mix change");
    let detune = state.osc2_detune_cents;
    oscillator_dial(
        ui,
        at.rect(half + 6.0, y, half, 48.0),
        &mut state.osc2_detune_cents,
        1.0,
        controls::RotarySpec {
            low: f64::from(*pattern::OSC2_DETUNE_RANGE.start()),
            high: f64::from(*pattern::OSC2_DETUNE_RANGE.end()),
            ..dial_spec("Detune")
        },
        "Adjust the pitch of Osc 2 in cents relative to the first oscillator.",
    );
    named_change(editor, detune, state.osc2_detune_cents, "the Detune change");
}

fn pattern_length_row(
    ui: &mut egui::Ui,
    at: Place,
    state: &mut StepSynthState,
    editor: &mut Editor,
) {
    let width = at.width;
    let before = state.length;
    left_text(ui, at.point(2.0, 40.0), "Length", 13.0, roles().legend);
    length_control(
        ui,
        at.rect(width - 132.0, 28.0, 52.0, 24.0),
        &mut state.length,
    );
    for (x, text, name, double, next, hint, disabled) in [
        (
            width - 72.0,
            "×2",
            "Double length",
            true,
            pattern::doubled_length(state.length),
            "Double length: the new steps repeat the loop when they are empty.",
            "The pattern is at its longest length, 64 steps.",
        ),
        (
            width - 34.0,
            "÷2",
            "Halve length",
            false,
            pattern::halved_length(state.length),
            "Halve the pattern length. Steps past the new end keep their contents.",
            "The pattern is at its shortest length, 1 step.",
        ),
    ] {
        let enabled = next != state.length;
        let response = settings_key(
            ui,
            at.rect(x, 26.0, 34.0, 28.0),
            Key {
                enabled,
                ..Key::new(name, text)
            },
        );
        let response = if enabled {
            response.hover_hint(hint)
        } else {
            response.disabled_hint(disabled)
        };
        if controls::primary_clicked(ui, &response) {
            if double {
                pattern::double_length(state);
            } else {
                state.length = next;
            }
        }
    }
    if state.length != before {
        editor.edit("the length change");
    }
}

fn pattern_section(
    ui: &mut egui::Ui,
    at: Place,
    state: &mut StepSynthState,
    editor: &mut Editor,
    icons: Option<&RailIcons>,
) -> Option<Action> {
    controls::section(ui, at.rect(0.0, 0.0, at.width, 20.0), "Pattern");
    pattern_length_row(ui, at, state, editor);
    let half = at.half();
    let load = settings_key(
        ui,
        at.rect(0.0, 60.0, half, 28.0),
        Key {
            glyph: Glyph::rail(icons, RailIcon::Open),
            ..Key::new("Load pattern", "Load")
        },
    )
    .hover_hint("Load an editable pattern from a JSON file.")
    .clicked();
    let empty = pattern::pattern_is_empty(state);
    let response = settings_key(
        ui,
        at.rect(half + 6.0, 60.0, half, 28.0),
        Key {
            enabled: !empty,
            ..Key::new("Clear pattern", "Clear")
        },
    );
    let response = if empty {
        response.disabled_hint("The active grid is empty.")
    } else {
        response.hover_hint(
            "Clear pattern: empty all four bars. The settings and effects stay. \
             Ctrl+Z over the board takes it back.",
        )
    };
    if response.clicked() {
        pattern::clear_pattern(state);
        editor.selection = None;
        editor.edit_saying("Clear pattern", "Cleared the pattern.".into());
    }
    load.then_some(Action::LoadPattern)
}

/// The wider pattern key includes the rail's Save icon.
fn save_keys(
    ui: &mut egui::Ui,
    rect: Rect,
    icons: Option<&RailIcons>,
    available: bool,
) -> Option<Action> {
    let pattern = key(
        ui,
        rect.with_max_x(rect.left() + 116.0),
        Key {
            glyph: Glyph::rail(icons, RailIcon::Save),
            ..Key::new("Save pattern", "Save pattern")
        },
    )
    .hover_hint(
        "Save the editable pattern as a JSON file with both grids, settings, \
         effects, and source paths.",
    );
    let response = key(
        ui,
        rect.with_min_x(pattern.rect.right() + 6.0),
        Key {
            enabled: available,
            primary: true,
            ..Key::new("Save sound", "Save sound")
        },
    );
    let response = if available {
        response.hover_hint(
            "Add the WAV to Step synth and save the editable .pattern.json file beside it.",
        )
    } else {
        response.disabled_hint(NO_SOURCE)
    };
    if response.clicked() {
        Some(Action::SaveSound)
    } else {
        pattern.clicked().then_some(Action::SavePattern)
    }
}

/// BPM and Swing for both grids. Only pitched notes have a gate.
fn tempo_section(ui: &mut egui::Ui, at: Place, state: &mut StepSynthState, editor: &mut Editor) {
    let (width, half) = (at.width, at.half());
    let before = (state.bpm, state.swing, state.gate);
    controls::section(ui, at.rect(0.0, 0.0, width, 20.0), "Tempo");
    left_text(ui, at.point(2.0, 38.0), "BPM", 13.0, roles().legend);
    ui.scope_builder(
        egui::UiBuilder::new().max_rect(at.rect(44.0, 26.0, width - 44.0, 24.0)),
        |ui| {
            form_style(ui);
            let response = name_control(
                bpm_picker(ui, "Step synth BPM", &mut state.bpm, width - 44.0),
                "Step synth BPM",
            );
            controls::reveal_focus(ui, &response);
        },
    );
    let mut swing = f64::from(state.swing);
    dial(
        ui,
        at.rect(0.0, 60.0, half, 48.0),
        &mut swing,
        controls::RotarySpec {
            name: "Swing",
            low: 50.0,
            high: 75.0,
            reset: 50.0,
            step: 1.0,
            decimals: 0,
            logarithmic: false,
            choices: &[],
            size: controls::DialSize::Medium(36.0),
        },
        "Swing delays every second sixteenth, in percent of the eighth: \
         50 is straight, 67 a triplet feel, and 75 a dotted feel.",
    );
    state.swing = swing.round() as u8;
    named_change(editor, before.0, state.bpm, "the BPM change");
    named_change(editor, before.1, state.swing, "the swing change");
    if state.active_drums().is_some() {
        return;
    }
    let mut gate = f64::from(state.gate);
    dial(
        ui,
        at.rect(half + 6.0, 60.0, half, 48.0),
        &mut gate,
        controls::RotarySpec {
            name: "Gate",
            low: 5.0,
            high: 100.0,
            reset: 100.0,
            step: 5.0,
            decimals: 0,
            logarithmic: false,
            choices: &[],
            size: controls::DialSize::Medium(36.0),
        },
        "Gate is how much of its last step a note sounds for, in percent. \
         A note that slides into the next one ignores it.",
    );
    state.gate = gate.round() as u8;
    named_change(editor, before.2, state.gate, "the gate change");
}

fn settings_combo(
    ui: &mut egui::Ui,
    rect: Rect,
    name: &str,
    current: &str,
    menu: impl FnOnce(&mut egui::Ui),
) -> Response {
    // A fast click can arrive with the last pointer move. Give the
    // control the drag hit so the column cannot claim that earlier
    // movement and scroll the menu anchor out of view.
    choice_at(ui, rect, name, current, 340.0, menu).interact(Sense::DRAG)
}

fn unmapped_notice(count: usize) -> String {
    let noun = if count == 1 { "trigger" } else { "triggers" };
    format!("{count} unmapped {noun}.")
}

fn apply_preset(
    preset: &pattern::StepSynthPreset,
    state: &mut StepSynthState,
    editor: &mut Editor,
) {
    let from = state.drums.as_ref().map(|kit| kit.kit);
    let change = preset.apply(state);
    let mut notice = format!("Applied {}.", preset.name);
    if let Some(kit) = state.active_drums() {
        if let Some(previous) = from {
            editor.map_voice(previous, kit.kit);
        }
        if change.added_groove {
            notice.push_str(" Added a groove to the empty kit.");
        } else if from != Some(kit.kit) {
            notice.push(' ');
            notice.push_str(&unmapped_notice(change.unmapped));
        }
    }
    editor.edit_saying("the preset change", notice);
}

fn preset_row(ui: &mut egui::Ui, at: Place, state: &mut StepSynthState, editor: &mut Editor) {
    left_text(ui, at.point(2.0, 13.0), "Preset", 13.0, roles().legend);
    let rect = at.rect(52.0, 0.0, at.width - 52.0, 26.0);
    let current = pattern::matching_step_synth_preset(state).unwrap_or("Custom");
    settings_combo(ui, rect, "Step synth preset", current, |ui| {
        use pattern::SourceMode::{Drums, Sample, Synth};
        for (mode, label) in [(Sample, "Sample"), (Synth, "Synth"), (Drums, "Drums")] {
            ui.label(egui::RichText::new(label).size(12.0).color(roles().muted));
            let hint = if mode == Drums {
                "Set the kit, bus and effects. Keep matching hits. \
                 Add a groove on an empty grid."
            } else {
                "Set the source mode, voice and effects. Keep both grids."
            };
            for preset in pattern::step_synth_presets()
                .iter()
                .filter(|preset| preset.source_mode == mode)
            {
                let choice = egui::Button::selectable(preset.name == current, preset.name)
                    .sense(Sense::click_and_drag());
                if ui.add(choice).hover_hint(hint).clicked() {
                    apply_preset(preset, state, editor);
                    ui.close();
                }
            }
        }
    })
    .hover_hint(format!(
        "Preset {current}. Choose a voice or kit and its effects. Ctrl+Z restores the pattern."
    ));
}

fn snap_amp_decay(before: f64, raw: f64) -> f64 {
    let min = *pattern::AMP_DECAY_MS_RANGE.start();
    let max = *pattern::AMP_DECAY_MS_RANGE.end();
    if raw <= 0.0 || (before >= min && raw < min) {
        0.0
    } else if before == 0.0 && raw > 0.0 && raw < min {
        min
    } else if raw < min * 0.5 {
        0.0
    } else {
        raw.clamp(min, max)
    }
}

/// Accent, Slide time, Amp decay, Filter envelope depth, and Env decay.
fn voice_section(ui: &mut egui::Ui, at: Place, state: &mut StepSynthState, editor: &mut Editor) {
    let (width, half) = (at.width, at.half());
    controls::section(ui, at.rect(0.0, 410.0, width, 20.0), "Voice");
    let at = at.down(436.0);

    let before = (
        state.accent_db,
        state.slide_ms,
        state.amp_decay_ms,
        state.filter_env_amount,
        state.filter_env_decay_ms,
    );
    dial(
        ui,
        at.rect(0.0, 0.0, half, 48.0),
        &mut state.accent_db,
        controls::RotarySpec {
            name: "Accent",
            low: 0.0,
            high: 12.0,
            reset: 6.0,
            step: 0.5,
            decimals: 1,
            logarithmic: false,
            choices: &[],
            size: controls::DialSize::Medium(36.0),
        },
        "Accent is how much louder an accented note plays, in dB.",
    );
    dial(
        ui,
        at.rect(half + 6.0, 0.0, half, 48.0),
        &mut state.slide_ms,
        controls::RotarySpec {
            name: "Slide time",
            low: 1.0,
            high: 1000.0,
            reset: 60.0,
            step: 1.0,
            decimals: 0,
            logarithmic: true,
            choices: &[],
            size: controls::DialSize::Medium(36.0),
        },
        "Slide time is how long a slide takes to reach the next note's pitch, in ms.",
    );
    let mut amp_decay = state.amp_decay_ms;
    dial(
        ui,
        at.rect(0.0, 54.0, half, 48.0),
        &mut amp_decay,
        controls::RotarySpec {
            name: "Amp decay",
            low: 0.0,
            high: *pattern::AMP_DECAY_MS_RANGE.end(),
            reset: 0.0,
            step: 5.0,
            decimals: 0,
            logarithmic: false,
            choices: &[],
            size: controls::DialSize::Medium(36.0),
        },
        "Exponential volume decay per phrase in ms; 0 keeps full note gate sustain.",
    );
    state.amp_decay_ms = snap_amp_decay(before.2, amp_decay);
    let mut env_pct = f64::from(state.filter_env_amount) * 100.0;
    dial(
        ui,
        at.rect(half + 6.0, 54.0, half, 48.0),
        &mut env_pct,
        controls::RotarySpec {
            name: "Filter env",
            low: -100.0,
            high: 100.0,
            reset: 0.0,
            step: 2.0,
            decimals: 0,
            logarithmic: false,
            choices: &[],
            size: controls::DialSize::Medium(36.0),
        },
        "Bipolar filter envelope depth in percent; accented notes boost the sweep.",
    );
    state.filter_env_amount = (env_pct / 100.0).clamp(-1.0, 1.0) as f32;
    dial(
        ui,
        at.rect(0.0, 108.0, half, 48.0),
        &mut state.filter_env_decay_ms,
        controls::RotarySpec {
            name: "Env decay",
            low: *pattern::FILTER_ENV_DECAY_MS_RANGE.start(),
            high: *pattern::FILTER_ENV_DECAY_MS_RANGE.end(),
            reset: pattern::DEFAULT_FILTER_ENV_DECAY_MS,
            step: 5.0,
            decimals: 0,
            logarithmic: true,
            choices: &[],
            size: controls::DialSize::Medium(36.0),
        },
        "Filter envelope sweep decay time in ms.",
    );
    named_change(editor, before.0, state.accent_db, "the accent level change");
    named_change(editor, before.1, state.slide_ms, "the slide time change");
    named_change(editor, before.2, state.amp_decay_ms, "the amp decay change");
    named_change(
        editor,
        before.3,
        state.filter_env_amount,
        "the filter env change",
    );
    named_change(
        editor,
        before.4,
        state.filter_env_decay_ms,
        "the env decay change",
    );
}

/// The pattern effects in place of the note grid. Listen keeps its place at
/// the top, so the effects can be heard as they change.
pub(super) fn effects_pane(
    ui: &mut egui::Ui,
    rect: Rect,
    state: &mut StepSynthState,
    editor: &mut Editor,
    available: bool,
    playing: Option<usize>,
) -> Action {
    let action = listen_key(
        ui,
        Rect::from_min_size(rect.min, Vec2::new(LISTEN_WIDTH, 28.0)),
        available,
        playing.is_some(),
        true,
    );
    play_strip(
        ui,
        Rect::from_min_max(
            rect.min + Vec2::new(LISTEN_WIDTH + 12.0, 6.0),
            Pos2::new(rect.right() - 10.0, rect.top() + 22.0),
        ),
        usize::from(state.playback_steps()),
        playing,
    );
    let effects_rect = Rect::from_min_max(rect.min + Vec2::new(0.0, 36.0), rect.max);
    let mut form = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(effects_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    form.set_clip_rect(effects_rect.intersect(ui.clip_rect()));
    form_style(&mut form);
    scroll_style(&mut form);
    egui::ScrollArea::vertical()
        .id_salt("step-synth-effects")
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .auto_shrink([false, false])
        .max_height(effects_rect.height())
        .show(&mut form, |ui| {
            let before = state.effects.clone();
            super::super::effects_rack::draw_rack_scrolling(ui, &mut state.effects, true);
            named_change(editor, before, state.effects.clone(), "the effect change");
        });
    super::super::view::name_scroll_area(&form, "step-synth-effects", "Step synth effects");
    action
}

fn play_strip_fill(hw: bool, playing: bool, beat_start: bool) -> Color32 {
    if playing {
        if hw {
            theme::HARDWARE_LIT
        } else {
            roles().coral
        }
    } else if beat_start {
        roles().cell_edge
    } else {
        roles().face
    }
}

fn play_strip_label(length: usize, playing: Option<usize>) -> String {
    match playing {
        Some(step) => format!(
            "Playing step {} of {length}, bar {}",
            step + 1,
            step / BAR + 1
        ),
        None => format!("Pattern steps: {length}, not playing"),
    }
}

/// One cell for each step of the pattern beside Listen, so the playing step
/// shows while the effects hide the grid. A taller cell starts each bar.
fn play_strip(ui: &mut egui::Ui, rect: Rect, length: usize, playing: Option<usize>) {
    if length == 0 || rect.width() <= 0.0 {
        return;
    }
    let hw = theme::hardware();
    let painter = ui.painter();
    if hw {
        hardware::display::recess(painter, rect.expand(2.0), hardware::display::WELL_RADIUS);
    }
    let width = rect.width() / length as f32;
    for step in 0..length {
        let left = rect.left() + step as f32 * width;
        let top = if step % BAR == 0 {
            rect.top()
        } else {
            rect.top() + 4.0
        };
        let cell = Rect::from_min_max(Pos2::new(left, top), Pos2::new(left + width, rect.bottom()))
            .shrink2(Vec2::new((width * 0.15).min(1.0), 0.0));
        let fill = play_strip_fill(hw, playing == Some(step), step % 4 == 0);
        painter.rect_filled(cell, 1.0, fill);
    }
    let response = ui.interact(rect, ui.id().with("play-strip"), Sense::hover());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Label,
            true,
            play_strip_label(length, playing),
        )
    });
}
