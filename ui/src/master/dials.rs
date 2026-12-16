//! Dials: how a knob's value reads in its window, the printed face of each
//! knob, and the rotary with its value window and label.
use super::*;

/// Bands 0 and 9 are shelves with a 12 dB range; the others reach 18 dB.
fn band_range_db(band: usize) -> f64 {
    if band == 0 || band == 9 { 12.0 } else { 18.0 }
}

fn band_db(band: usize, value: f64) -> f64 {
    let range = band_range_db(band);
    value / f64::from(EQ_BAND_MAX) * 2.0 * range - range
}

fn read_band(band: usize, text: &str, high: f64) -> Option<f64> {
    let number = read_number(text, "dB")?;
    let range = band_range_db(band);
    Some(((number + range) / (2.0 * range) * high).round())
}

fn band_label(hz: f64) -> String {
    if hz >= 1000.0 {
        format!("{} kHz", hz / 1000.0)
    } else {
        format!("{hz} Hz")
    }
}

fn show_number(value: f64, unit: &str, decimals: usize, signed: bool) -> String {
    let number = if signed {
        format!("{value:+.decimals$}")
    } else {
        format!("{value:.decimals$}")
    };
    match unit {
        "" => number,
        "%" | ":1" => format!("{number}{unit}"),
        _ => format!("{number} {unit}"),
    }
}

fn read_number(text: &str, unit: &str) -> Option<f64> {
    let number = if !unit.is_empty() && text.to_lowercase().ends_with(&unit.to_lowercase()) {
        &text[..text.len() - unit.len()]
    } else {
        text
    };
    number.trim().parse().ok()
}

fn show_frequency(hz: f64) -> String {
    if hz >= 10_000.0 {
        format!("{:.1} kHz", hz / 1000.0)
    } else if hz >= 1000.0 {
        format!("{:.2} kHz", hz / 1000.0)
    } else {
        format!("{hz:.0} Hz")
    }
}

fn read_frequency(text: &str) -> Option<f64> {
    let lower = text.to_lowercase();
    let (number, scale) = match lower.strip_suffix("khz").or(lower.strip_suffix('k')) {
        Some(number) => (number, 1000.0),
        None => (lower.strip_suffix("hz").unwrap_or(&lower), 1.0),
    };
    Some(number.trim().parse::<f64>().ok()? * scale)
}

fn show_limiter_gain(db: f64) -> String {
    if db <= decimal(Knob::LimiterGain.range().low) {
        "Mute".into()
    } else {
        show_number(db, "dB", 1, true)
    }
}

fn read_limiter_gain(text: &str) -> Option<f64> {
    if text.eq_ignore_ascii_case("mute") || text.eq_ignore_ascii_case("-inf") {
        Some(decimal(Knob::LimiterGain.range().low))
    } else {
        read_number(text, "dB")
    }
}

/// How a dial's value reads in its window.
#[derive(Clone, Copy)]
pub(crate) enum Format {
    /// Signed dB with silence at the limiter's minimum setting.
    LimiterGain,
    /// The Booster pedals' 0 to 1000 positions.
    Plain,
    /// The gain of a Booster equaliser band, shown in decibels.
    Band(usize),
    /// A number in a unit.
    Unit {
        unit: &'static str,
        decimals: usize,
        signed: bool,
    },
    /// The tape speed, in inches per second.
    Speed,
    /// A frequency: hertz below 1 kHz, kilohertz from there.
    Hertz,
    /// A dynamics pedal's key: Own at 0, else the track's number.
    Key,
}
impl Format {
    pub(crate) const fn db(signed: bool) -> Self {
        Self::Unit {
            unit: "dB",
            decimals: 1,
            signed,
        }
    }
    pub(crate) const fn tenths(unit: &'static str) -> Self {
        Self::Unit {
            unit,
            decimals: 1,
            signed: false,
        }
    }
    pub(crate) const fn whole(unit: &'static str) -> Self {
        Self::Unit {
            unit,
            decimals: 0,
            signed: false,
        }
    }
    pub(crate) fn show(self, value: f64) -> String {
        // Rounding can leave a negative zero.
        let value = value + 0.0;
        match self {
            Self::LimiterGain => show_limiter_gain(value),
            Self::Key if value < 0.5 => "Own".into(),
            Self::Plain | Self::Key => format!("{value:.0}"),
            Self::Band(band) => format!("{:+.1}", band_db(band, value) + 0.0),
            Self::Speed => format!("{value:.0} ips"),
            Self::Hertz => show_frequency(value),
            Self::Unit {
                unit,
                decimals,
                signed,
            } => show_number(value, unit, decimals, signed),
        }
    }
    /// A typed value, with or without its unit.
    pub(super) fn read(self, text: &str, high: f64) -> Option<f64> {
        let text = text.trim();
        match self {
            Self::LimiterGain => read_limiter_gain(text),
            Self::Key if text.eq_ignore_ascii_case("own") => Some(0.0),
            Self::Hertz => read_frequency(text),
            Self::Band(band) => read_band(band, text, high),
            Self::Plain | Self::Key => text.parse().ok(),
            Self::Speed => read_number(text, "ips"),
            Self::Unit { unit, .. } => read_number(text, unit),
        }
    }
}

/// Everything a dial shows besides its value.
pub(crate) struct Dial<'a> {
    pub name: &'a str,
    pub label: &'a str,
    pub hint: &'a str,
    pub range: KnobRange,
    pub format: Format,
    pub choices: &'a [f64],
    pub size: controls::DialSize,
}

/// A knob's printed label, accessible name, description, and value format.
type Lettering = (&'static str, &'static str, &'static str, Format);

/// The printed label, accessible name, description, and value format of a knob.
pub(super) fn face(knob: Knob) -> (String, String, &'static str, Format) {
    let (label, name, hint, format) = match knob {
        Knob::BoosterBand(band) => {
            let hz = EQ_FREQUENCIES[band];
            return (
                band_label(hz),
                format!("Booster EQ {hz} Hz"),
                "The middle position is flat.",
                Format::Band(band),
            );
        }
        Knob::Trim
        | Knob::BoosterDrive
        | Knob::BoosterSpeed
        | Knob::BoosterGain
        | Knob::BoosterSpread
        | Knob::BoosterKey => booster_face(knob),
        Knob::SoftClipAmount
        | Knob::SoftClipCeiling
        | Knob::TubeDrive
        | Knob::TubeMix
        | Knob::TapeDrive => saturation_face(knob),
        Knob::TrimEqHighPass
        | Knob::TrimEqMud
        | Knob::TrimEqHarsh
        | Knob::LiftLow
        | Knob::LiftAir => eq_face(knob),
        Knob::MaximizerBoost
        | Knob::MultibandLow
        | Knob::MultibandMid
        | Knob::MultibandHigh
        | Knob::MultibandKey => loudness_face(knob),
        Knob::ImagingWidth
        | Knob::ImagingMonoBelow
        | Knob::LimiterGain
        | Knob::LimiterCeiling
        | Knob::LimiterKey => output_face(knob),
        Knob::CompressorThreshold
        | Knob::CompressorRatio
        | Knob::CompressorMix
        | Knob::CompressorMakeup => compressor_level_face(knob),
        Knob::CompressorAttack
        | Knob::CompressorRelease
        | Knob::CompressorScHpf
        | Knob::CompressorKey => compressor_timing_face(knob),
    };
    (label.into(), name.into(), hint, format)
}

/// The lettering of the bus compressor level knobs.
fn compressor_level_face(knob: Knob) -> Lettering {
    match knob {
        Knob::CompressorThreshold => (
            "Threshold",
            "Bus compressor threshold",
            "Compression starts above this level.",
            Format::db(false),
        ),
        Knob::CompressorRatio => (
            "Ratio",
            "Bus compressor ratio",
            "How strongly the level above the threshold comes down.",
            Format::tenths(":1"),
        ),
        Knob::CompressorMix => (
            "Mix",
            "Bus compressor mix",
            "Parallel blend between dry signal and compressed mix.",
            Format::whole("%"),
        ),
        Knob::CompressorMakeup => (
            "Makeup",
            "Bus compressor makeup",
            "Output gain after compression.",
            Format::db(true),
        ),
        _ => unreachable!("{knob:?} is not in this group"),
    }
}

/// The lettering of the bus compressor timing and key knobs.
fn compressor_timing_face(knob: Knob) -> Lettering {
    match knob {
        Knob::CompressorAttack => (
            "Attack",
            "Bus compressor attack",
            "How fast compression starts.",
            Format::tenths("ms"),
        ),
        Knob::CompressorRelease => (
            "Release",
            "Bus compressor release",
            "How fast compression lets go.",
            Format::whole("ms"),
        ),
        Knob::CompressorScHpf => (
            "SC HPF",
            "Bus compressor sidechain high-pass",
            "Filters sub bass out of the detector sidechain so the kick does not pump the highs.",
            Format::whole("Hz"),
        ),
        Knob::CompressorKey => (
            "Key",
            "Bus compressor key",
            "The track the compressor listens to, as it sounds after its fader: the mix ducks \
             while that track sounds. Own listens to the mix.",
            Format::Key,
        ),
        _ => unreachable!("{knob:?} is not in this group"),
    }
}

/// The lettering of the trim and the Booster knobs.
fn booster_face(knob: Knob) -> Lettering {
    match knob {
        Knob::Trim => (
            "Trim",
            "Trim",
            "Gain into the board. The meter reads 0 VU at -18 dBFS, where the mastering pedals work best.",
            Format::db(true),
        ),
        Knob::BoosterDrive => (
            "Drive",
            "Booster compressor drive",
            "Input drive into the Booster compressor saturation and compression stage.",
            Format::Plain,
        ),
        Knob::BoosterSpeed => (
            "Speed",
            "Booster compressor speed",
            "Recovery speed of the Booster compressor envelope.",
            Format::Plain,
        ),
        Knob::BoosterGain => (
            "Gain",
            "Booster compressor gain",
            "Output make-up gain after Booster compression.",
            Format::Plain,
        ),
        Knob::BoosterSpread => (
            "Width",
            "Booster width",
            "Stereo width expansion applied by the Booster wide unit.",
            Format::Plain,
        ),
        Knob::BoosterKey => (
            "Key",
            "Booster compressor key",
            "The track the compression follows, as it sounds after its fader. Own follows the mix.",
            Format::Key,
        ),
        _ => unreachable!("{knob:?} is not in this group"),
    }
}

/// The lettering of the soft clip, tube, and tape knobs.
fn saturation_face(knob: Knob) -> Lettering {
    match knob {
        Knob::SoftClipAmount => (
            "Amount",
            "Soft clip amount",
            "How far below the ceiling the curve starts to round peaks off.",
            Format::db(false),
        ),
        Knob::SoftClipCeiling => (
            "Ceiling",
            "Soft clip ceiling",
            "The level that rounded peaks approach.",
            Format::db(false),
        ),
        Knob::TubeDrive => (
            "Drive",
            "Tube drive",
            "How hard the mix drives the tube curve.",
            Format::tenths(""),
        ),
        Knob::TubeMix => (
            "Mix",
            "Tube mix",
            "The saturated share of the output.",
            Format::whole("%"),
        ),
        Knob::TapeDrive => (
            "Drive",
            "Tape drive",
            "How hard the mix hits the tape: saturation, a low-end bump, and a softer top.",
            Format::tenths(""),
        ),
        _ => unreachable!("{knob:?} is not in this group"),
    }
}

/// The lettering of the Trim EQ and Lift EQ knobs.
fn eq_face(knob: Knob) -> Lettering {
    match knob {
        Knob::TrimEqHighPass => (
            "High-pass",
            "Trim EQ high-pass",
            "Removes rumble below this frequency.",
            Format::whole("Hz"),
        ),
        Knob::TrimEqMud => (
            "Mud 250",
            "Trim EQ mud",
            "A narrow cut at 250 Hz.",
            Format::db(false),
        ),
        Knob::TrimEqHarsh => (
            "Harsh 3.5k",
            "Trim EQ harsh",
            "A narrow cut at 3.5 kHz.",
            Format::db(false),
        ),
        Knob::LiftLow => (
            "Low 90",
            "Lift EQ low",
            "A wide shelf of weight at 90 Hz.",
            Format::db(true),
        ),
        Knob::LiftAir => (
            "Air 12k",
            "Lift EQ air",
            "A wide shelf of air at 12 kHz.",
            Format::db(true),
        ),
        _ => unreachable!("{knob:?} is not in this group"),
    }
}

/// The lettering of the maximizer and multiband knobs.
fn loudness_face(knob: Knob) -> Lettering {
    match knob {
        Knob::MaximizerBoost => (
            "Boost",
            "Maximizer boost",
            "Louder, with peaks held below -1 dBFS. Each percent adds a quarter decibel.",
            Format::whole("%"),
        ),
        Knob::MultibandLow => (
            "Low",
            "Multiband low",
            "Below 200 Hz: holds the peaks and lifts the sound under them.",
            Format::whole("%"),
        ),
        Knob::MultibandMid => (
            "Mid",
            "Multiband mid",
            "From 200 Hz to 3 kHz: holds the peaks and lifts the sound under them.",
            Format::whole("%"),
        ),
        Knob::MultibandHigh => (
            "High",
            "Multiband high",
            "Above 3 kHz: holds the peaks and lifts the sound under them.",
            Format::whole("%"),
        ),
        Knob::MultibandKey => (
            "Key",
            "Multiband key",
            "A track whose bands each band also holds under its ceiling, so the mix gives way \
             band by band while that track sounds. Own: the mix alone.",
            Format::Key,
        ),
        _ => unreachable!("{knob:?} is not in this group"),
    }
}

/// The lettering of the stereo imaging and limiter knobs.
fn output_face(knob: Knob) -> Lettering {
    match knob {
        Knob::ImagingWidth => (
            "Width",
            "Stereo imaging width",
            "The side signal: below 100% narrows the image, above widens it.",
            Format::whole("%"),
        ),
        Knob::ImagingMonoBelow => (
            "Mono below",
            "Stereo imaging mono below",
            "The image is mono below this frequency.",
            Format::whole("Hz"),
        ),
        Knob::LimiterGain => (
            "Gain",
            "Limiter gain",
            "Gain into the limiter. Enter Mute for silence.",
            Format::LimiterGain,
        ),
        Knob::LimiterCeiling => (
            "Ceiling",
            "Limiter ceiling",
            "The highest true peak out, in dBTP.",
            Format::db(false),
        ),
        Knob::LimiterKey => (
            "Key",
            "Limiter key",
            "A track the limiter also holds under the ceiling, so the mix gives way while that \
             track peaks. Own: the mix alone.",
            Format::Key,
        ),
        _ => unreachable!("{knob:?} is not in this group"),
    }
}

/// A setting as the decimal it was written as: `0.1_f32` is 0.1, not the
/// binary value just above it, so grid steps count true.
pub(crate) fn decimal(value: f32) -> f64 {
    (f64::from(value) * 1e6).round() / 1e6
}

/// The value on the knob's grid nearest to `value`, or one step on in the
/// direction it moved from `before`, so a fine step still moves one.
pub(super) fn on_grid(value: f64, before: Option<f64>, range: &KnobRange) -> f64 {
    let (low, high, step) = (decimal(range.low), decimal(range.high), decimal(range.step));
    let steps = (value - low) / step;
    let steps = match before {
        Some(before) if value > before => (steps - 1e-4).ceil(),
        Some(before) if value < before => (steps + 1e-4).floor(),
        _ => steps.round(),
    };
    let decimals = if step < 1.0 { 10f64.powi(2) } else { 1.0 };
    ((low + steps * step).clamp(low, high) * decimals).round() / decimals
}

/// A rotary with its value window and label. The value moves on the knob's
/// grid; the window takes typed values with or without the unit.
pub(crate) fn dial(
    ui: &mut egui::Ui,
    positions: [Pos2; 3],
    value: &mut f64,
    spec: Dial<'_>,
    enabled: bool,
) {
    draw_dial(ui, positions, value, spec, enabled, WELL, 11.5);
}

/// The value well of a compact dial where its column has the room.
pub(crate) const COMPACT_WELL: f32 = 46.0;

/// A small-lettered dial whose value well is `well_width` points wide, so a
/// row of dials fits the width its columns have.
pub(crate) fn compact_dial(
    ui: &mut egui::Ui,
    positions: [Pos2; 3],
    value: &mut f64,
    spec: Dial<'_>,
    enabled: bool,
    well_width: f32,
) {
    draw_dial(
        ui,
        positions,
        value,
        spec,
        enabled,
        Vec2::new(well_width, WELL.y),
        10.0,
    );
}

fn draw_dial(
    ui: &mut egui::Ui,
    positions: [Pos2; 3],
    value: &mut f64,
    spec: Dial<'_>,
    enabled: bool,
    well_size: Vec2,
    label_size: f32,
) {
    controls::well(ui, Rect::from_center_size(positions[1], well_size));
    dial_in_readout(ui, positions, value, spec, enabled, well_size, label_size);
}

/// Paint a dial and its editable value over a display already drawn by the caller.
pub(crate) fn dial_in_readout(
    ui: &mut egui::Ui,
    positions: [Pos2; 3],
    value: &mut f64,
    spec: Dial<'_>,
    enabled: bool,
    well_size: Vec2,
    label_size: f32,
) {
    let [center, well, label] = positions;
    let label_color = dial_label_color(ui, enabled);
    ui.painter().text(
        label,
        Align2::CENTER_CENTER,
        spec.label,
        FontId::proportional(label_size),
        label_color,
    );
    let hint = dial_hint(&spec);
    ui.add_enabled_ui(enabled, |ui| {
        dial_rotary(ui, center, value, &spec, &hint);
        ui.scope(|ui| {
            value_window(
                ui,
                Rect::from_center_size(well, well_size),
                value,
                &spec,
                &hint,
            )
        });
    });
}

/// Foreground color for a dial's printed label on a dark or light bay.
pub(super) fn dial_label_color(ui: &egui::Ui, enabled: bool) -> Color32 {
    let dark = ui.visuals().dark_mode;
    let base = if dark { roles().legend } else { roles().ink };
    if enabled {
        base
    } else {
        base.gamma_multiply(if dark { 0.66 } else { 0.58 })
    }
}

/// Tooltip and status description of a dial from its spec and range.
pub(super) fn dial_hint(spec: &Dial<'_>) -> String {
    let range = spec.range;
    let (low, high) = (decimal(range.low), decimal(range.high));
    let suffix = if spec.hint.is_empty() {
        "Drag, or click the value to enter one."
    } else {
        spec.hint
    };
    format!(
        "{}: {} to {}. {}",
        spec.name,
        spec.format.show(low),
        spec.format.show(high),
        suffix
    )
}

/// A dial's rotary at `center`; its value moves on the knob's grid.
pub(super) fn dial_rotary(
    ui: &mut egui::Ui,
    center: Pos2,
    value: &mut f64,
    spec: &Dial<'_>,
    hint: &str,
) {
    let range = spec.range;
    let before = *value;
    let response = controls::rotary(
        ui,
        Rect::from_center_size(center, Vec2::splat(spec.size.hit_side())),
        value,
        controls::RotarySpec {
            name: spec.name,
            low: decimal(range.low),
            high: decimal(range.high),
            reset: decimal(range.default),
            step: decimal(range.step),
            decimals: if range.step < 1.0 { 1 } else { 0 },
            logarithmic: range.logarithmic,
            choices: spec.choices,
            size: spec.size,
        },
    );
    // A drag, a reset, or a value set by assistive technology names a
    // place on the dial, which takes the nearest step. Only a key, wheel,
    // or increment step rounds on in its direction. A drag names its
    // place again every frame, so rounding it by direction would flip
    // between the two steps around it.
    let absolute = response.dragged()
        || response.double_clicked()
        || ui.input(|input| {
            input.num_accesskit_action_requests(response.id, egui::accesskit::Action::SetValue) > 0
        });
    reveal(response).hover_hint(hint).disabled_hint(hint);
    if spec.choices.is_empty() && *value != before {
        *value = on_grid(*value, (!absolute).then_some(before), &range);
    }
}

/// A dial's value window in its `well`: it shows the value and takes a
/// typed one, with or without the unit.
pub(super) fn value_window(
    ui: &mut egui::Ui,
    well: Rect,
    value: &mut f64,
    spec: &Dial<'_>,
    hint: &str,
) {
    let range = spec.range;
    let (low, high) = (decimal(range.low), decimal(range.high));
    controls::value_style(ui);
    if !ui.is_enabled() {
        ui.style_mut().visuals.override_text_color = Some(roles().legend.gamma_multiply(0.62));
    }
    let typed = *value;
    let format = spec.format;
    let formatted = format.show(typed);
    override_well_font(ui, well, &formatted);
    let level = shortening(ui, well, &formatted);
    let show = move |value: f64| shorten(&format.show(value), level);
    // Leaving the window parses the text it shows. Unchanged text is no
    // edit, so a saved value between the shown digits stays.
    let entry = egui::DragValue::new(value)
        .range(low..=high)
        .speed(decimal(range.step))
        .update_while_editing(false)
        .custom_formatter(move |value, _| show(value))
        .custom_parser(move |text| {
            if text.trim() == show(typed).trim() {
                Some(typed)
            } else {
                format.read(text, high)
            }
        });
    let response = ui.put(
        Rect::from_center_size(well.center(), well.size() + Vec2::new(-2.0, 4.0)),
        entry,
    );
    reveal(name_control(response, &format!("{} value", spec.name)))
        .hover_hint(hint)
        .disabled_hint(hint);
    if *value != typed {
        *value = typed_onto_dial(*value, spec);
    }
}

/// Selects compact font overrides for narrow wells and tight values.
fn override_well_font(ui: &mut egui::Ui, well: Rect, formatted: &str) {
    if theme::hardware() {
        if well.width() < WELL.x {
            ui.style_mut().override_font_id = Some(controls::value_font(10.0));
        }
        return;
    }
    if well.width() < WELL.x {
        ui.style_mut().override_font_id = Some(controls::value_font(10.5));
    } else if shortening(ui, well, formatted) > 0 {
        ui.style_mut().override_font_id = Some(controls::value_font(11.5));
    }
}

/// How far a value window in `well` shortens `text` so that it keeps 3
/// points clear of the well's frame, in the font the window uses. See
/// `shorten` for the levels.
fn shortening(ui: &mut egui::Ui, well: Rect, text: &str) -> u8 {
    let font = ui
        .style()
        .override_font_id
        .clone()
        .unwrap_or_else(|| FontId::proportional(13.0));
    let room = well.width() - 6.0;
    (0..2)
        .find(|&level| {
            let shown = shorten(text, level);
            ui.fonts_mut(|fonts| fonts.layout_no_wrap(shown, font.clone(), Color32::WHITE))
                .size()
                .x
                <= room
        })
        .unwrap_or(2)
}

/// A value's text at shortening `level`: 0 keeps it, 1 writes kilohertz as
/// "k" ("7.80k"), 2 also drops the space before a unit ("12.0dB").
fn shorten(text: &str, level: u8) -> String {
    match level {
        0 => text.to_owned(),
        1 => text.replace(" kHz", "k"),
        _ => text.replace(" kHz", "k").replace(' ', ""),
    }
}

/// A typed value on the knob's grid, or, for a dial of two choices, the
/// nearer end.
fn typed_onto_dial(value: f64, spec: &Dial<'_>) -> f64 {
    let (low, high) = (decimal(spec.range.low), decimal(spec.range.high));
    if spec.choices.is_empty() {
        on_grid(value, None, &spec.range)
    } else if value < (low + high) / 2.0 {
        low
    } else {
        high
    }
}
