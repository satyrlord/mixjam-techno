//! Hardware bay panels, slope selectors, and dial rows for the 3-theme Channel Strip window.
use super::super::master::{Dial, DialCell, DialRow, Format, decimal, dial_group, dial_row};
use super::super::*;
use super::Channel;
use mixjam_techno::application::{
    FILTER_RESONANCE, KnobRange, TRACK_COUNT, TRACK_MONO_BELOW, TRACK_WIDTH,
    automation::FilterSlope,
    compressor::CompressorParam,
    drive::DriveParam,
    ducker::DuckerParam,
    eq::{CutSlope, EqParam},
};

const EQ_X: [f32; 12] = [
    32.0, 102.0, 158.0, 218.0, 276.0, 332.0, 390.0, 448.0, 504.0, 562.0, 620.0, 698.0,
];
const EQ_GROUPS: [(&str, f32, f32); 4] = [
    ("Low", 82.0, 184.0),
    ("Mid", 200.0, 352.0),
    ("Peak 2", 372.0, 524.0),
    ("High", 544.0, 646.0),
];
const EQ_CELL_W: f32 = 54.0;
const BAY_INSET_X: f32 = 6.0;
const STRIP_H: f32 = 17.0;
const LABEL_SIZE: f32 = 10.0;

pub(super) struct EditFlags {
    pub turned: bool,
    pub switched: bool,
}

impl EditFlags {
    pub(super) fn merge(&mut self, other: Self) {
        self.turned |= other.turned;
        self.switched |= other.switched;
    }
}

struct ParamMeta<P> {
    param: P,
    suffix: &'static str,
    label: &'static str,
    hint: &'static str,
    format: Format,
    size: controls::DialSize,
}

const EQ_META: [ParamMeta<EqParam>; 12] = [
    ParamMeta {
        param: EqParam::LowCut,
        suffix: "low cut",
        label: "Low cut",
        hint: "High-pass corner; 20 Hz lets everything through.",
        format: Format::Hertz,
        size: controls::DialSize::Medium(30.0),
    },
    ParamMeta {
        param: EqParam::LowHz,
        suffix: "low frequency",
        label: "Hz",
        hint: "Low shelf frequency.",
        format: Format::Hertz,
        size: controls::DialSize::Medium(30.0),
    },
    ParamMeta {
        param: EqParam::LowDb,
        suffix: "low gain",
        label: "Gain",
        hint: "Low shelf gain in dB.",
        format: Format::db(true),
        size: controls::DialSize::Large(44.0),
    },
    ParamMeta {
        param: EqParam::MidHz,
        suffix: "mid frequency",
        label: "Hz",
        hint: "Mid peak center frequency.",
        format: Format::Hertz,
        size: controls::DialSize::Medium(30.0),
    },
    ParamMeta {
        param: EqParam::MidDb,
        suffix: "mid gain",
        label: "Gain",
        hint: "Mid peak gain in dB.",
        format: Format::db(true),
        size: controls::DialSize::Large(44.0),
    },
    ParamMeta {
        param: EqParam::MidQ,
        suffix: "mid Q",
        label: "Q",
        hint: "Mid peak bandwidth Q.",
        format: Format::tenths(""),
        size: controls::DialSize::Medium(30.0),
    },
    ParamMeta {
        param: EqParam::Peak2Hz,
        suffix: "peak 2 frequency",
        label: "Hz",
        hint: "Second peak center frequency.",
        format: Format::Hertz,
        size: controls::DialSize::Medium(30.0),
    },
    ParamMeta {
        param: EqParam::Peak2Db,
        suffix: "peak 2 gain",
        label: "Gain",
        hint: "Second peak gain in dB.",
        format: Format::db(true),
        size: controls::DialSize::Large(44.0),
    },
    ParamMeta {
        param: EqParam::Peak2Q,
        suffix: "peak 2 Q",
        label: "Q",
        hint: "Second peak bandwidth Q.",
        format: Format::tenths(""),
        size: controls::DialSize::Medium(30.0),
    },
    ParamMeta {
        param: EqParam::HighHz,
        suffix: "high frequency",
        label: "Hz",
        hint: "High shelf frequency.",
        format: Format::Hertz,
        size: controls::DialSize::Medium(30.0),
    },
    ParamMeta {
        param: EqParam::HighDb,
        suffix: "high gain",
        label: "Gain",
        hint: "High shelf gain in dB.",
        format: Format::db(true),
        size: controls::DialSize::Large(44.0),
    },
    ParamMeta {
        param: EqParam::HighCut,
        suffix: "high cut",
        label: "High cut",
        hint: "Low-pass corner; 20 kHz lets everything through.",
        format: Format::Hertz,
        size: controls::DialSize::Medium(30.0),
    },
];

const DRIVE_META: [ParamMeta<DriveParam>; 5] = [
    ParamMeta {
        param: DriveParam::Amount,
        suffix: "amount",
        label: "Amount",
        hint: "How hard the copy is driven in dB.",
        format: Format::db(false),
        size: controls::DialSize::Large(40.0),
    },
    ParamMeta {
        param: DriveParam::Character,
        suffix: "character",
        label: "Char",
        hint: "0% odd harmonics; 100% asymmetric even.",
        format: Format::whole("%"),
        size: controls::DialSize::Medium(28.0),
    },
    ParamMeta {
        param: DriveParam::Mix,
        suffix: "mix",
        label: "Mix",
        hint: "Wet/dry blend of added harmonics.",
        format: Format::whole("%"),
        size: controls::DialSize::Medium(28.0),
    },
    ParamMeta {
        param: DriveParam::Focus,
        suffix: "focus",
        label: "Focus",
        hint: "High-pass corner on the added harmonics.",
        format: Format::Hertz,
        size: controls::DialSize::Medium(28.0),
    },
    ParamMeta {
        param: DriveParam::Output,
        suffix: "output",
        label: "Output",
        hint: "Output trim after drive.",
        format: Format::db(true),
        size: controls::DialSize::Medium(28.0),
    },
];

const COMP_META: [ParamMeta<CompressorParam>; 6] = [
    ParamMeta {
        param: CompressorParam::Threshold,
        suffix: "threshold",
        label: "Threshold",
        hint: "Level where gain reduction begins.",
        format: Format::db(true),
        size: controls::DialSize::Large(40.0),
    },
    ParamMeta {
        param: CompressorParam::Ratio,
        suffix: "ratio",
        label: "Ratio",
        hint: "Compression ratio.",
        format: Format::tenths(":1"),
        size: controls::DialSize::Medium(28.0),
    },
    ParamMeta {
        param: CompressorParam::Attack,
        suffix: "attack",
        label: "Attack",
        hint: "Attack time in ms.",
        format: Format::tenths("ms"),
        size: controls::DialSize::Medium(28.0),
    },
    ParamMeta {
        param: CompressorParam::Release,
        suffix: "release",
        label: "Release",
        hint: "Release time in ms.",
        format: Format::whole("ms"),
        size: controls::DialSize::Medium(28.0),
    },
    ParamMeta {
        param: CompressorParam::Makeup,
        suffix: "makeup",
        label: "Makeup",
        hint: "Post-compression makeup gain.",
        format: Format::db(true),
        size: controls::DialSize::Medium(28.0),
    },
    ParamMeta {
        param: CompressorParam::ScHpfHz,
        suffix: "sidechain HPF",
        label: "SC HPF",
        hint: "Sidechain high-pass cutoff; 20 Hz is off.",
        format: Format::Hertz,
        size: controls::DialSize::Medium(28.0),
    },
];

const DUCK_META: [ParamMeta<DuckerParam>; 4] = [
    ParamMeta {
        param: DuckerParam::Threshold,
        suffix: "threshold",
        label: "Threshold",
        hint: "Key level where ducking starts.",
        format: Format::db(true),
        size: controls::DialSize::Medium(28.0),
    },
    ParamMeta {
        param: DuckerParam::Depth,
        suffix: "depth",
        label: "Depth",
        hint: "Maximum gain reduction in dB.",
        format: Format::db(false),
        size: controls::DialSize::Large(40.0),
    },
    ParamMeta {
        param: DuckerParam::Attack,
        suffix: "attack",
        label: "Attack",
        hint: "Duck attack time in ms.",
        format: Format::tenths("ms"),
        size: controls::DialSize::Medium(28.0),
    },
    ParamMeta {
        param: DuckerParam::Release,
        suffix: "release",
        label: "Release",
        hint: "Duck release time in ms.",
        format: Format::whole("ms"),
        size: controls::DialSize::Medium(28.0),
    },
];

struct BayCell {
    name: String,
    label: &'static str,
    hint: &'static str,
    range: KnobRange,
    format: Format,
    size: controls::DialSize,
    enabled: bool,
}

fn meta_cell<P: Copy>(
    meta: &ParamMeta<P>,
    name: String,
    range: KnobRange,
    enabled: bool,
) -> BayCell {
    BayCell {
        name,
        label: meta.label,
        hint: meta.hint,
        range,
        format: meta.format,
        size: meta.size,
        enabled,
    }
}

fn run_bay_row(
    ui: &mut egui::Ui,
    row: &DialRow,
    geom: impl Fn(usize) -> (f32, f32),
    values: &mut [f64],
    meta: &[BayCell],
) -> [Option<f64>; 16] {
    assert!(values.len() <= 16);
    let mut before = [0.0_f64; 16];
    before[..values.len()].copy_from_slice(values);
    let mut cells: Vec<DialCell<'_>> = values
        .iter_mut()
        .zip(meta)
        .enumerate()
        .map(|(index, (value, cell))| {
            let (x, cell_width) = geom(index);
            DialCell {
                x,
                cell_width,
                value,
                spec: Dial {
                    name: &cell.name,
                    label: cell.label,
                    hint: cell.hint,
                    range: cell.range,
                    format: cell.format,
                    choices: &[],
                    size: cell.size,
                },
                enabled: cell.enabled,
            }
        })
        .collect();
    dial_row(ui, row, &mut cells);
    let mut changed = [None; 16];
    for (slot, (after, prev)) in changed.iter_mut().zip(values.iter().zip(before)) {
        if *after != prev {
            *slot = Some(*after);
        }
    }
    changed
}

fn lower_bay_row(
    ui: &mut egui::Ui,
    rect: Rect,
    columns: usize,
    row_index: usize,
    values: &mut [f64],
    cells: &[BayCell],
) -> [Option<f64>; 16] {
    let step = (rect.width() - 2.0 * BAY_INSET_X) / columns as f32;
    let left = rect.left() + BAY_INSET_X;
    let (knob_off, label_off, strip_off) = if row_index == 0 {
        (67.0, 97.0, 106.0)
    } else {
        (150.0, 178.0, 189.0)
    };
    let row = DialRow {
        knob_y: rect.top() + knob_off,
        label_y: rect.top() + label_off,
        strip: Rect::from_min_size(
            Pos2::new(left, rect.top() + strip_off),
            Vec2::new(step * cells.len() as f32, STRIP_H),
        ),
        label_size: LABEL_SIZE,
    };
    run_bay_row(
        ui,
        &row,
        |index| (left + step * (index as f32 + 0.5), step),
        values,
        cells,
    )
}

type ParamAccess<P, S> = (fn(P) -> KnobRange, fn(P, &S) -> f32, fn(P, &mut S, f32));

struct BayGrid<'a> {
    rect: Rect,
    columns: usize,
    row_index: usize,
    prefix: &'a str,
    enabled: bool,
}

fn draw_param_row<P: Copy, S>(
    ui: &mut egui::Ui,
    grid: &BayGrid<'_>,
    params: &[ParamMeta<P>],
    settings: &mut S,
    (range, get, set): ParamAccess<P, S>,
) -> bool {
    let mut values: Vec<f64> = params
        .iter()
        .map(|meta| decimal(get(meta.param, settings)))
        .collect();
    let cells: Vec<BayCell> = params
        .iter()
        .map(|meta| {
            meta_cell(
                meta,
                format!("{} {}", grid.prefix, meta.suffix),
                range(meta.param),
                grid.enabled,
            )
        })
        .collect();
    let changed = lower_bay_row(
        ui,
        grid.rect,
        grid.columns,
        grid.row_index,
        &mut values,
        &cells,
    );
    let mut turned = false;
    for (meta, next) in params.iter().zip(changed) {
        if let Some(value) = next {
            set(meta.param, settings, value as f32);
            turned = true;
        }
    }
    turned
}

struct BayHeader<'a> {
    title: &'a str,
    key_label: &'a str,
    key_w: f32,
    accent: Color32,
    power_name: &'a str,
    hint: &'a str,
}

fn bay_header(ui: &mut egui::Ui, rect: Rect, header: BayHeader<'_>, powered: &mut bool) -> bool {
    if theme::hardware() {
        let key_rect = Rect::from_min_size(
            Pos2::new(rect.left() + BAY_INSET_X, rect.top() + 8.0),
            Vec2::new(header.key_w, 20.0),
        );
        return controls::instrument::bat_toggle(
            ui,
            key_rect,
            header.power_name,
            header.key_label,
            powered,
            header.hint,
            false,
        )
        .clicked();
    }
    controls::instrument::bay(ui, rect, header.title, header.accent, false);
    let toggle_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 10.0, rect.top() + 21.0),
        Vec2::new(72.0, 18.0),
    );
    controls::instrument::bat_toggle(
        ui,
        toggle_rect,
        header.power_name,
        "Power",
        powered,
        header.hint,
        false,
    )
    .clicked()
}

fn slope_header_legend(ui: &egui::Ui, slope_rect: Rect, hw_label: &str, flat_label: &str) {
    if theme::hardware() {
        hardware::panel::print(
            ui.painter(),
            Pos2::new(slope_rect.left() - 8.0, slope_rect.center().y),
            Align2::RIGHT_CENTER,
            hw_label,
            theme::HARDWARE_LEGEND_DIM,
        );
    } else if !flat_label.is_empty() {
        ui.painter().text(
            Pos2::new(slope_rect.left() - 6.0, slope_rect.center().y),
            Align2::RIGHT_CENTER,
            flat_label,
            FontId::proportional(LABEL_SIZE),
            roles().legend,
        );
    }
}

fn slope_buttons(
    ui: &mut egui::Ui,
    bay_rect: Rect,
    prefix: &str,
    hint: &str,
    labels: (&str, &str),
    is_24db: bool,
) -> Option<bool> {
    let hw = theme::hardware();
    let (top_y, height, inset_x) = if hw {
        (bay_rect.top() + 8.0, 20.0, BAY_INSET_X)
    } else {
        (bay_rect.top() + 21.0, 18.0, 10.0)
    };
    let rect = Rect::from_min_size(
        Pos2::new(bay_rect.right() - inset_x - 112.0, top_y),
        Vec2::new(112.0, height),
    );
    slope_header_legend(ui, rect, labels.0, labels.1);
    let mut picked = None;
    let btn_w = 54.0;
    let gap = 4.0;
    for (idx, (label, target_24)) in [("12 dB", false), ("24 dB", true)].into_iter().enumerate() {
        let btn_rect = Rect::from_min_size(
            Pos2::new(rect.left() + idx as f32 * (btn_w + gap), rect.top()),
            Vec2::new(btn_w, height),
        );
        let a11y = format!("{prefix} {label}");
        let selected = is_24db == target_24;
        let role = if selected {
            controls::ButtonRole::Primary
        } else {
            controls::ButtonRole::Secondary
        };
        let resp = controls::button_at(ui, btn_rect, &a11y, label, role, true);
        resp.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, selected, &a11y)
        });
        if resp.hover_hint(hint).clicked() && !selected {
            picked = Some(target_24);
        }
    }
    picked
}

/// Top full-width bay: 6-band `ChannelEq`, group brackets, shared readout strip, and `12 / 24 dB` cut slope.
pub(super) fn eq_bay(
    ui: &mut egui::Ui,
    rect: Rect,
    name: &str,
    channel: &mut Channel,
) -> EditFlags {
    let power_name = format!("{name} power");
    let mut switched = bay_header(
        ui,
        rect,
        BayHeader {
            title: "EQ",
            key_label: "EQ",
            key_w: 38.0,
            accent: roles().sections[1],
            power_name: &power_name,
            hint: "Toggle 6-band channel EQ.",
        },
        &mut channel.eq.on,
    );

    if let Some(is_24) = slope_buttons(
        ui,
        rect,
        &format!("{name} cut slope"),
        "Select 12 dB/oct or 24 dB/oct high-pass & low-pass cut slope.",
        ("Cut slope", "Cuts"),
        channel.eq.cut_slope == CutSlope::Slope24,
    ) {
        channel.eq.cut_slope = if is_24 {
            CutSlope::Slope24
        } else {
            CutSlope::Slope12
        };
        switched = true;
    }

    for (group, x0, x1) in EQ_GROUPS {
        dial_group(
            ui,
            (rect.left() + x0)..=(rect.left() + x1),
            rect.top() + 46.0,
            group,
        );
    }

    let enabled = channel.eq.on;
    let mut values: Vec<f64> = EQ_META
        .iter()
        .map(|meta| decimal(meta.param.get(&channel.eq)))
        .collect();
    let cells: Vec<BayCell> = EQ_META
        .iter()
        .map(|meta| {
            meta_cell(
                meta,
                format!("{name} {}", meta.suffix),
                meta.param.range(),
                enabled,
            )
        })
        .collect();
    let row = DialRow {
        knob_y: rect.top() + 82.0,
        label_y: rect.top() + 112.0,
        strip: Rect::from_min_size(
            Pos2::new(rect.left() + BAY_INSET_X, rect.top() + 124.0),
            Vec2::new(rect.width() - 2.0 * BAY_INSET_X, STRIP_H),
        ),
        label_size: LABEL_SIZE,
    };
    let changed = run_bay_row(
        ui,
        &row,
        |index| (rect.left() + EQ_X[index], EQ_CELL_W),
        &mut values,
        &cells,
    );
    let mut turned = false;
    for (meta, next) in EQ_META.iter().zip(changed) {
        if let Some(value) = next {
            meta.param.set(&mut channel.eq, value as f32);
            turned = true;
        }
    }
    EditFlags { turned, switched }
}

/// Bottom-left bay: saturation `Drive` power + 5 dials across two rows.
pub(super) fn drive_bay(
    ui: &mut egui::Ui,
    rect: Rect,
    track_num: usize,
    channel: &mut Channel,
) -> EditFlags {
    let prefix = format!("Track {track_num} drive");
    let power_name = format!("{prefix} power");
    let switched = bay_header(
        ui,
        rect,
        BayHeader {
            title: "Drive",
            key_label: "DRIVE",
            key_w: 54.0,
            accent: roles().sections[5],
            power_name: &power_name,
            hint: "Toggle track saturation drive.",
        },
        &mut channel.drive.on,
    );
    let enabled = channel.drive.on;
    let access: ParamAccess<_, _> = (DriveParam::range, DriveParam::get, DriveParam::set);
    let mut turned = draw_param_row(
        ui,
        &BayGrid {
            rect,
            columns: 3,
            row_index: 0,
            prefix: &prefix,
            enabled,
        },
        &DRIVE_META[..3],
        &mut channel.drive,
        access,
    );
    turned |= draw_param_row(
        ui,
        &BayGrid {
            rect,
            columns: 3,
            row_index: 1,
            prefix: &prefix,
            enabled,
        },
        &DRIVE_META[3..],
        &mut channel.drive,
        access,
    );
    EditFlags { turned, switched }
}

/// Bottom-center bay: 6-knob `Compressor` (including `SC HPF`) + `Width` & LR4 `Mono <`.
pub(super) fn comp_stereo_bay(
    ui: &mut egui::Ui,
    rect: Rect,
    track_num: usize,
    channel: &mut Channel,
) -> EditFlags {
    let prefix = format!("Track {track_num} compressor");
    let power_name = format!("{prefix} power");
    let switched = bay_header(
        ui,
        rect,
        BayHeader {
            title: "Compressor & Stereo",
            key_label: "COMP",
            key_w: 54.0,
            accent: roles().sections[4],
            power_name: &power_name,
            hint: "Toggle track compressor.",
        },
        &mut channel.compressor.on,
    );
    if theme::hardware() {
        hardware::panel::print(
            ui.painter(),
            Pos2::new(rect.right() - BAY_INSET_X, rect.top() + 18.0),
            Align2::RIGHT_CENTER,
            "Compressor and stereo",
            theme::HARDWARE_LEGEND_DIM,
        );
    }
    let enabled = channel.compressor.on;
    let access: ParamAccess<_, _> = (
        CompressorParam::range,
        CompressorParam::get,
        CompressorParam::set,
    );
    let mut turned = draw_param_row(
        ui,
        &BayGrid {
            rect,
            columns: 4,
            row_index: 0,
            prefix: &prefix,
            enabled,
        },
        &COMP_META[..4],
        &mut channel.compressor,
        access,
    );
    turned |= comp_row_one(ui, rect, track_num, &prefix, channel);
    EditFlags { turned, switched }
}

fn comp_row_one(
    ui: &mut egui::Ui,
    rect: Rect,
    track_num: usize,
    prefix: &str,
    channel: &mut Channel,
) -> bool {
    let enabled = channel.compressor.on;
    let mut values = vec![
        decimal(COMP_META[4].param.get(&channel.compressor)),
        decimal(COMP_META[5].param.get(&channel.compressor)),
        decimal(channel.width),
        decimal(channel.mono_below_hz),
    ];
    let cells = vec![
        meta_cell(
            &COMP_META[4],
            format!("{prefix} {}", COMP_META[4].suffix),
            COMP_META[4].param.range(),
            enabled,
        ),
        meta_cell(
            &COMP_META[5],
            format!("{prefix} {}", COMP_META[5].suffix),
            COMP_META[5].param.range(),
            enabled,
        ),
        BayCell {
            name: format!("Track {track_num} width"),
            label: "Width",
            hint: "Stereo width from 0% mono to 200% wide.",
            range: TRACK_WIDTH,
            format: Format::whole("%"),
            size: controls::DialSize::Medium(28.0),
            enabled: true,
        },
        BayCell {
            name: format!("Track {track_num} mono below"),
            label: "Mono <",
            hint: "Sum low frequencies below this LR4 crossover to mono; 20 Hz is off.",
            range: TRACK_MONO_BELOW,
            format: Format::Hertz,
            size: controls::DialSize::Medium(28.0),
            enabled: true,
        },
    ];
    let changed = lower_bay_row(ui, rect, 4, 1, &mut values, &cells);
    apply_comp_row_one(channel, &changed)
}

fn apply_comp_row_one(channel: &mut Channel, changed: &[Option<f64>]) -> bool {
    let mut turned = false;
    if let Some(value) = changed[0] {
        COMP_META[4]
            .param
            .set(&mut channel.compressor, value as f32);
        turned = true;
    }
    if let Some(value) = changed[1] {
        COMP_META[5]
            .param
            .set(&mut channel.compressor, value as f32);
        turned = true;
    }
    if let Some(value) = changed[2] {
        channel.width = value as f32;
        turned = true;
    }
    if let Some(value) = changed[3] {
        channel.mono_below_hz = value as f32;
        turned = true;
    }
    turned
}

/// Bottom-right bay: `Filter` slope/resonance + `Ducker` power/key/dials
/// (keeping `"Track N ducker release value"` as the final tab stop).
pub(super) fn filter_ducker_bay(
    ui: &mut egui::Ui,
    rect: Rect,
    track: usize,
    channel: &mut Channel,
) -> EditFlags {
    let track_num = track + 1;
    let prefix = format!("Track {track_num} ducker");
    let power_name = format!("{prefix} power");
    let mut switched = bay_header(
        ui,
        rect,
        BayHeader {
            title: "Filter & Ducker",
            key_label: "DUCK",
            key_w: 54.0,
            accent: roles().sections[2],
            power_name: &power_name,
            hint: "Toggle key-triggered ducker.",
        },
        &mut channel.ducker.on,
    );
    if switched && channel.ducker.on && channel.ducker.key_track() == track {
        channel.ducker.set_key(track, f64::from(channel.ducker.key));
    }

    if let Some(is_24) = slope_buttons(
        ui,
        rect,
        &format!("Track {track_num} filter"),
        "Select Filter automation slope: 12 dB/oct or 24 dB/oct.",
        ("Filter", ""),
        channel.filter_slope == FilterSlope::Slope24,
    ) {
        channel.filter_slope = if is_24 {
            FilterSlope::Slope24
        } else {
            FilterSlope::Slope12
        };
        switched = true;
    }

    let mut turned = filter_ducker_row_zero(ui, rect, track, track_num, &prefix, channel);
    let ducker_on = channel.ducker.on;
    let access: ParamAccess<_, _> = (DuckerParam::range, DuckerParam::get, DuckerParam::set);
    turned |= draw_param_row(
        ui,
        &BayGrid {
            rect,
            columns: 4,
            row_index: 1,
            prefix: &prefix,
            enabled: ducker_on,
        },
        &DUCK_META[2..],
        &mut channel.ducker,
        access,
    );
    EditFlags { turned, switched }
}

fn filter_ducker_row_zero(
    ui: &mut egui::Ui,
    rect: Rect,
    track: usize,
    track_num: usize,
    prefix: &str,
    channel: &mut Channel,
) -> bool {
    let ducker_on = channel.ducker.on;
    let key_range = KnobRange {
        low: 1.0,
        high: TRACK_COUNT as f32,
        default: 1.0,
        step: 1.0,
        logarithmic: false,
    };
    let mut values = vec![
        decimal(channel.filter_resonance),
        decimal(f32::from(channel.ducker.key)),
        decimal(DUCK_META[0].param.get(&channel.ducker)),
        decimal(DUCK_META[1].param.get(&channel.ducker)),
    ];
    let cells = vec![
        BayCell {
            name: format!("Track {track_num} filter resonance"),
            label: "Flt Res",
            hint: "Filter lane resonance.",
            range: FILTER_RESONANCE,
            format: Format::whole("%"),
            size: controls::DialSize::Medium(28.0),
            enabled: true,
        },
        BayCell {
            name: format!("{prefix} key"),
            label: "Key",
            hint: "Key track that triggers ducking.",
            range: key_range,
            format: Format::Key,
            size: controls::DialSize::Medium(28.0),
            enabled: ducker_on,
        },
        meta_cell(
            &DUCK_META[0],
            format!("{prefix} {}", DUCK_META[0].suffix),
            DUCK_META[0].param.range(),
            ducker_on,
        ),
        meta_cell(
            &DUCK_META[1],
            format!("{prefix} {}", DUCK_META[1].suffix),
            DUCK_META[1].param.range(),
            ducker_on,
        ),
    ];
    let changed = lower_bay_row(ui, rect, 4, 0, &mut values, &cells);
    apply_filter_ducker_row_zero(track, channel, &changed)
}

fn apply_filter_ducker_row_zero(
    track: usize,
    channel: &mut Channel,
    changed: &[Option<f64>],
) -> bool {
    let mut turned = false;
    if let Some(value) = changed[0] {
        channel.filter_resonance = value as f32;
        turned = true;
    }
    if let Some(value) = changed[1] {
        channel.ducker.set_key(track, value);
        turned = true;
    }
    if let Some(value) = changed[2] {
        DUCK_META[0].param.set(&mut channel.ducker, value as f32);
        turned = true;
    }
    if let Some(value) = changed[3] {
        DUCK_META[1].param.set(&mut channel.ducker, value as f32);
        turned = true;
    }
    turned
}
