//! The kit and voice controls share the pattern's scrolling settings column.
use super::*;
use pattern::{DrumBus, DrumKitKind, DrumState, DrumVoiceState};

const ROW_PITCH: f32 = 54.0;

/// Keep each bank's value editors local to one kit or voice. Count the
/// actual cells so the following section starts below the last pair.
struct Dials<'a> {
    ui: egui::Ui,
    grid: &'a mut Editor,
    at: Place,
    cells: usize,
}

impl<'a> Dials<'a> {
    fn new(ui: &mut egui::Ui, at: Place, editor: &'a mut Editor, id: impl std::hash::Hash) -> Self {
        Self {
            ui: ui.new_child(egui::UiBuilder::new().id_salt(id)),
            grid: editor,
            at,
            cells: 0,
        }
    }

    fn next_row(&self) -> Place {
        self.at.down(self.cells.div_ceil(2) as f32 * ROW_PITCH)
    }

    fn knob(
        &mut self,
        mut value: f64,
        spec: controls::RotarySpec<'_>,
        caption: &str,
        hint: &str,
    ) -> f64 {
        let half = self.at.half();
        let x = (self.cells % 2) as f32 * (half + 6.0);
        let y = (self.cells / 2) as f32 * ROW_PITCH;
        self.cells += 1;
        let before = value;
        dial_with_caption(
            &mut self.ui,
            self.at.rect(x, y, half, 48.0),
            &mut value,
            spec,
            caption,
            hint,
        );
        if self.ui.is_enabled() && value.is_finite() {
            value.clamp(spec.low, spec.high)
        } else {
            before
        }
    }

    fn scaled(
        &mut self,
        spec: controls::RotarySpec<'_>,
        value: &mut f32,
        scale: f64,
        hint: &str,
        change: &'static str,
    ) {
        let caption = match spec.name {
            "Voice level" | "Kit level" => "Level",
            "Compression" => "Comp",
            "Distortion" => "Distort",
            other => other,
        };
        let before = *value;
        let display = self.knob(f64::from(before) * scale, spec, caption, hint);
        *value = (display / scale) as f32;
        named_change(self.grid, before, *value, change);
    }

    fn percent(
        &mut self,
        name: &'static str,
        value: &mut f32,
        reset: f32,
        hint: &str,
        change: &'static str,
    ) {
        let spec = controls::RotarySpec {
            reset: f64::from(reset) * 100.0,
            ..dial_spec(name)
        };
        self.scaled(spec, value, 100.0, hint, change);
    }
}

fn kit_choice(ui: &mut egui::Ui, at: Place, drums: &mut DrumState, editor: &mut Editor) {
    left_text(ui, at.point(2.0, 67.0), "Kit", 13.0, roles().legend);
    let rect = at.rect(52.0, 54.0, at.width - 52.0, 26.0);
    let mut next = drums.kit;
    settings_combo(ui, rect, "Drum kit", drums.kit.name(), |ui| {
        for kind in DrumKitKind::ALL {
            if ui.selectable_value(&mut next, kind, kind.name()).clicked() {
                ui.close();
            }
        }
    })
    .hover_hint(
        "Change the kit. Matching voices keep their steps and cycle lengths. \
        The new kit supplies the sounds. Use Ctrl+Z to restore the previous kit.",
    );
    if next != drums.kit {
        editor.map_voice(drums.kit, next);
        let lost = drums.switch_kit(next);
        editor.edit_saying(
            "the drum kit change",
            format!("Selected {}. {}", next.name(), unmapped_notice(lost)),
        );
    }
}

fn bus_heading(ui: &mut egui::Ui, at: Place, drums: &mut DrumState, editor: &mut Editor) {
    let digital = matches!(drums.kit, DrumKitKind::GrayGhost | DrumKitKind::DustyMosaic);
    let width = if digital { at.width - 82.0 } else { at.width };
    controls::section(ui, at.rect(0.0, 2.0, width, 20.0), "Kit Bus");
    if digital {
        let rect = at.rect(width + 6.0, 0.0, 76.0, 24.0);
        let response = controls::toggle_at(ui, rect, "Lo-Fi", "Lo-Fi", &mut drums.bus.lofi_enabled)
            .hover_hint("Reduce bit depth and sample rate. Turning Lo-Fi off keeps Bits and Rate.");
        controls::reveal_focus(ui, &response);
        if response.changed() {
            editor.edit("the Lo-Fi change");
        }
    }
}

fn bus_sound(dials: &mut Dials<'_>, kind: DrumKitKind, bus: &mut DrumBus) {
    let reset = &kind.defaults().bus;
    dials.percent(
        "Kit level",
        &mut bus.level,
        reset.level,
        "Set the output level of all voices in percent.",
        "the kit level change",
    );
    match kind {
        DrumKitKind::TinSoldier | DrumKitKind::SoftThunder => dials.percent(
            "Tone",
            &mut bus.tone,
            reset.tone,
            "Raise the cutoff to brighten the kit.",
            "the tone change",
        ),
        DrumKitKind::TwinEngine | DrumKitKind::DustyMosaic => dials.percent(
            "Filter",
            &mut bus.filter,
            reset.filter,
            "Set the kit's low-pass cutoff.",
            "the kit filter change",
        ),
        DrumKitKind::GrayGhost => {}
    }
    match kind {
        DrumKitKind::TinSoldier => dials.percent(
            "Drive",
            &mut bus.drive,
            reset.drive,
            "Increase gain before soft clipping.",
            "the kit drive change",
        ),
        DrumKitKind::SoftThunder | DrumKitKind::GrayGhost => dials.percent(
            "Compression",
            &mut bus.compression,
            reset.compression,
            "Reduce the level difference between soft and loud hits.",
            "the compression change",
        ),
        _ => {}
    }
}

fn lo_fi(dials: &mut Dials<'_>, bus: &mut DrumBus, reset: &DrumBus) {
    let off = "Turn on Lo-Fi to adjust Bits and Rate.";
    if !bus.lofi_enabled {
        dials.ui.disable();
    }
    dials.percent(
        "Bits",
        &mut bus.bits,
        reset.bits,
        if bus.lofi_enabled {
            "Raise Bits to reduce the bit depth."
        } else {
            off
        },
        "the Bits change",
    );
    dials.percent(
        "Rate",
        &mut bus.rate,
        reset.rate,
        if bus.lofi_enabled {
            "Raise Rate to hold each sample longer."
        } else {
            off
        },
        "the Rate change",
    );
}

/// Returns the top of the Pattern section.
pub(super) fn kit_section(
    ui: &mut egui::Ui,
    at: Place,
    drums: &mut DrumState,
    editor: &mut Editor,
) -> Place {
    kit_choice(ui, at, drums, editor);
    bus_heading(ui, at.down(84.0), drums, editor);
    let kind = drums.kit;
    let mut dials = Dials::new(ui, at.down(112.0), editor, ("kit-bus", kind));
    bus_sound(&mut dials, kind, &mut drums.bus);
    let next = dials.next_row();
    if matches!(kind, DrumKitKind::GrayGhost | DrumKitKind::DustyMosaic) {
        let mut pair = Dials::new(ui, next, editor, ("lo-fi", kind));
        lo_fi(&mut pair, &mut drums.bus, &kind.defaults().bus);
        return pair.next_row();
    }
    next
}

fn voice_heading(ui: &mut egui::Ui, at: Place, voice: &str) {
    let split = at.width - 84.0;
    controls::section(ui, at.rect(0.0, 2.0, split - 4.0, 20.0), "Selected Voice");
    let rect = at.rect(split, 0.0, 84.0, 24.0);
    controls::well(ui, rect);
    let (font, color) = well_text_style(11.0);
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, voice, font, color);
    let response = ui.interact(rect, ui.id().with("selected-voice"), Sense::hover());
    named(&response, egui::WidgetType::Label, "Selected voice");
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_label("Selected voice");
        node.set_value(voice);
    });
    response.hover_hint("Select a voice name in the grid to edit that voice.");
}

fn voice_mix(
    dials: &mut Dials<'_>,
    voice: &mut DrumVoiceState,
    reset: &DrumVoiceState,
    max_decay: f32,
) {
    dials.percent(
        "Voice level",
        &mut voice.level,
        reset.level,
        "Set the output level of this voice in percent.",
        "the voice level change",
    );
    dials.scaled(
        controls::RotarySpec {
            low: -100.0,
            reset: f64::from(reset.pan) * 100.0,
            ..dial_spec("Pan")
        },
        &mut voice.pan,
        100.0,
        "Position this voice from −100 at the left to +100 at the right.",
        "the pan change",
    );
    let tune = controls::RotarySpec {
        low: -24.0,
        high: 24.0,
        decimals: 0,
        ..dial_spec("Tune")
    };
    let before = voice.tune;
    voice.tune = dials
        .knob(
            f64::from(before),
            tune,
            "Tune",
            "Tune this voice in semitones.",
        )
        .round() as i8;
    named_change(dials.grid, before, voice.tune, "the tuning change");
    let decay = controls::RotarySpec {
        low: 10.0,
        high: f64::from(max_decay) * 1000.0,
        reset: f64::from(reset.decay) * 1000.0,
        decimals: 0,
        logarithmic: true,
        ..dial_spec("Decay")
    };
    dials.scaled(
        decay,
        &mut voice.decay,
        1000.0,
        "Set the decay time in milliseconds.",
        "the decay change",
    );
}

fn voice_sound(
    dials: &mut Dials<'_>,
    kind: DrumKitKind,
    voice: &mut DrumVoiceState,
    reset: &DrumVoiceState,
) {
    dials.percent(
        "Distortion",
        &mut voice.distortion,
        reset.distortion,
        "Mix in distortion before the voice level control.",
        "the voice distortion change",
    );
    match kind {
        DrumKitKind::TinSoldier => dials.percent(
            "Snap",
            &mut voice.snap,
            reset.snap,
            "Adjust the initial snap of each hit.",
            "the snap change",
        ),
        DrumKitKind::SoftThunder => dials.percent(
            "Punch",
            &mut voice.punch,
            reset.punch,
            "Adjust the punch of each hit.",
            "the punch change",
        ),
        DrumKitKind::DustyMosaic => dials.percent(
            "Noise",
            &mut voice.noise,
            reset.noise,
            "Add noise to this voice.",
            "the noise change",
        ),
        DrumKitKind::TwinEngine => {
            dials.percent(
                "Blend",
                &mut voice.blend,
                reset.blend,
                "Mix from synth only at 0 to sample only at 100.",
                "the blend change",
            );
            dials.percent(
                "Start",
                &mut voice.start,
                reset.start,
                "Set where the sample layer starts, in percent of its length.",
                "the layer start change",
            );
            dials.percent(
                "Attack",
                &mut voice.attack,
                reset.attack,
                "Increase the fade-in time of both layers.",
                "the attack change",
            );
        }
        DrumKitKind::GrayGhost => {}
    }
}

fn cycle_row(dials: &mut Dials<'_>, length: u8, cycle: &mut Option<u8>) {
    let at = dials.next_row();
    dials.cells = dials.cells.next_multiple_of(2);
    let before = *cycle;
    let current = before.unwrap_or(length);
    let spec = controls::RotarySpec {
        low: f64::from(*pattern::LENGTH_RANGE.start()),
        high: f64::from(*pattern::LENGTH_RANGE.end()),
        reset: f64::from(length),
        decimals: 0,
        ..dial_spec("Cycle length")
    };
    let steps = dials.knob(
        f64::from(current),
        spec,
        "Cycle",
        "Set the number of steps before this voice repeats. Editing Cycle turns off Follow length.",
    );
    let steps = steps.round() as u8;
    if steps != current {
        *cycle = Some(steps);
    }
    let rect = at.rect(at.half() + 6.0, 10.0, at.half(), 28.0);
    let response = settings_key(
        &mut dials.ui,
        rect,
        Key {
            selected: Some(cycle.is_none()),
            ..Key::new("Follow length", "Follow length")
        },
    )
    .hover_hint("Follow the pattern length. Turn this off to keep the current number of steps.");
    if response.clicked() {
        *cycle = cycle.is_none().then_some(length);
    }
    named_change(dials.grid, before, *cycle, "the voice cycle change");
}

fn layer_key(ui: &mut egui::Ui, rect: Rect, name: &str, enabled: bool, hint: &str) -> bool {
    let response = settings_key(
        ui,
        rect,
        Key {
            enabled,
            ..Key::new(name, name)
        },
    )
    .hover_hint(hint)
    .disabled_hint("Choose a voice sample first.");
    response.clicked()
}

fn layer_controls(
    ui: &mut egui::Ui,
    at: Place,
    voice: &mut DrumVoiceState,
    editor: &mut Editor,
) -> Option<Action> {
    let rect = at.rect(0.0, 0.0, at.width, 28.0);
    if let Some(path) = &voice.sample {
        let file = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy();
        sample_readout(
            ui,
            rect,
            "Voice sample file",
            &file,
            &path.to_string_lossy(),
        );
    } else {
        sample_readout(
            ui,
            rect,
            "Voice sample file",
            "Built-in sample",
            "Built-in sample",
        );
    }
    let choose = layer_key(
        ui,
        at.rect(0.0, 34.0, at.width, 28.0),
        "Voice sample…",
        true,
        "Choose a WAV or PXD file for the sample layer of this voice.",
    );
    let half = at.half();
    let loaded = voice.sample.is_some();
    let find = layer_key(
        ui,
        at.rect(0.0, 68.0, half, 28.0),
        "Find start",
        loaded,
        "Set Start to the first hit in the selected sample.",
    );
    if layer_key(
        ui,
        at.rect(half + 6.0, 68.0, half, 28.0),
        "Clear sample",
        loaded,
        "Return to the built-in sample and reset Start.",
    ) {
        voice.sample = None;
        voice.start = 0.0;
        editor.edit("the voice sample change");
    }
    if choose {
        Some(Action::ChooseVoiceSample(editor.drum_voice))
    } else {
        find.then_some(Action::FindVoiceStart(editor.drum_voice))
    }
}

pub(super) fn voice_section(
    ui: &mut egui::Ui,
    at: Place,
    state: &mut StepSynthState,
    editor: &mut Editor,
) -> Option<Action> {
    let length = state.length;
    let drums = state.active_drums_mut()?;
    let kind = drums.kit;
    let index = editor.drum_voice;
    let voice = drums.voices.get_mut(index)?;
    let reset = &kind.defaults().voices[index];
    voice_heading(ui, at, kind.voice_name(index));
    let mut dials = Dials::new(ui, at.down(30.0), editor, ("voice", kind, index));
    voice_mix(&mut dials, voice, reset, kind.max_decay());
    voice_sound(&mut dials, kind, voice, reset);
    cycle_row(&mut dials, length, &mut voice.cycle_length);
    let after_dials = dials.next_row();
    let (action, tempo_at) = if kind == DrumKitKind::TwinEngine {
        (
            layer_controls(ui, after_dials, voice, editor),
            after_dials.down(110.0),
        )
    } else {
        (None, after_dials.down(8.0))
    };
    if std::mem::take(&mut editor.reveal_drum_voice) {
        let section = at.rect(0.0, 0.0, at.width, tempo_at.origin.y - at.origin.y);
        if !ui.clip_rect().contains_rect(section) {
            ui.scroll_to_rect(section, Some(egui::Align::Min));
        }
    }
    tempo_section(ui, tempo_at, state, editor);
    preset_row(ui, tempo_at.down(118.0), state, editor);
    ui.expand_to_include_y(tempo_at.origin.y + 156.0);
    action
}
