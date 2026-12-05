//! The three application themes. A theme is one set of roles that the shared
//! renderers read, the material that they paint, and the theme's type faces.
//! Studio paints flat matte surfaces, Aero molded plastic, and Vintage anodized
//! modular metal plates in a dark rack cabinet. Layout, control positions,
//! behavior, and features never depend on the theme. Shared painters draw
//! surfaces in code, the Vintage Mixer's grained strips and fader cap too.
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Stroke, Vec2};
pub(super) use mixjam_techno::application::options::Theme;
use std::cell::Cell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Material {
    /// Matte paint: flat fills, hairline edges, small radii.
    Flat,
    /// Molded plastic: soft vertical shading, restrained rims, round shapes.
    Plastic,
    /// Painted metal: procedural brushed plates, bevels, screws, and motifs.
    Metal,
}

/// Every color that a renderer chooses by meaning. Renderers never name a
/// theme; they ask for a role and, where shape differs, for the material.
pub(super) struct Roles {
    pub material: Material,
    /// Rail tools rest on key faces. Otherwise they sit bare on the chassis
    /// and gain a face on hover, on press, and while active.
    pub rail_keys: bool,
    // The workspace: top bar, score, side panels, lower panel, and menus.
    pub canvas: Color32,
    pub panel: Color32,
    pub raised: Color32,
    pub hover: Color32,
    /// Sound rows, at rest and hovered or selected. They carry small text
    /// under a category tint, so plastic needs them darker than `raised`.
    pub tile: Color32,
    pub tile_hover: Color32,
    pub line: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub coral: Color32,
    pub warning: Color32,
    pub selection: Color32,
    pub drag_label: Color32,
    pub row_alternate: Color32,
    pub bar_line: Color32,
    /// Text on light fills such as clips and the accent.
    pub on_light: Color32,
    pub sections: [Color32; 6],
    // Tool chassis, floating windows, and boards.
    pub ink: Color32,
    /// Printed text on a chassis.
    pub legend: Color32,
    /// Bays, value faces, and secondary button faces.
    pub face: Color32,
    pub help: Color32,
    pub primary: Color32,
    pub disabled_face: Color32,
    pub disabled_text: Color32,
    /// Slider caps and switch knobs.
    pub cap: Color32,
    pub danger: Color32,
    pub bay_edge: Color32,
    pub well_edge: Color32,
    pub widget_edge: Color32,
    pub widget_hover: Color32,
    /// Chassis body and accent per tool palette: Utility, Marine, Granite,
    /// Red, Olive, and Indigo.
    pub tools: [(Color32, Color32); 6],
    // The mixer.
    pub strip: Color32,
    pub return_strip: Color32,
    pub mixer_floor: Color32,
    /// Printed text and scale marks on a track strip.
    pub strip_text: Color32,
    pub strip_edge: Color32,
    pub strip_face: Color32,
    /// A selected strip button.
    pub strip_lit: Color32,
    pub strip_slot: Color32,
    /// The empty part of a clip rail on a strip, and its filled part.
    pub strip_well: Color32,
    pub strip_fill: Color32,
    /// The keyboard focus ring on a track strip.
    pub strip_focus: Color32,
    // Lamps and meters.
    pub lamp_on: Color32,
    pub lamp_warn: Color32,
    pub lamp_peak: Color32,
    pub lamp_good: Color32,
    pub lamp_off: Color32,
    pub meter_face: Color32,
    // Editing grids.
    pub grid_line: Color32,
    pub cell_edge: Color32,
    pub cell_hover: Color32,
    pub cell_alternate: Color32,
    pub tool_edge: Color32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// Section bookmark colors, in section order. They name sections, so every
/// theme keeps them.
const SECTIONS: [Color32; 6] = [
    rgb(242, 190, 92),
    rgb(110, 205, 214),
    rgb(196, 150, 245),
    rgb(240, 132, 180),
    rgb(130, 176, 250),
    rgb(236, 150, 104),
];

static STUDIO: Roles = Roles {
    material: Material::Flat,
    rail_keys: false,
    canvas: rgb(21, 23, 26),
    panel: rgb(28, 31, 35),
    raised: rgb(40, 44, 49),
    hover: rgb(52, 57, 63),
    tile: rgb(40, 44, 49),
    tile_hover: rgb(52, 57, 63),
    line: rgb(60, 66, 73),
    text: rgb(236, 239, 241),
    muted: rgb(164, 174, 182),
    accent: rgb(190, 232, 96),
    coral: rgb(255, 130, 130),
    warning: rgb(232, 197, 133),
    selection: rgb(62, 82, 40),
    drag_label: rgb(245, 220, 146),
    row_alternate: rgb(25, 28, 31),
    bar_line: rgb(36, 40, 45),
    on_light: rgb(21, 23, 26),
    sections: SECTIONS,
    ink: rgb(12, 13, 15),
    legend: rgb(234, 237, 239),
    face: rgb(30, 33, 37),
    help: rgb(170, 178, 185),
    primary: rgb(190, 232, 96),
    disabled_face: rgb(46, 49, 53),
    disabled_text: rgb(176, 182, 188),
    cap: rgb(205, 209, 213),
    danger: rgb(160, 54, 44),
    bay_edge: rgb(56, 61, 67),
    well_edge: rgb(98, 105, 113),
    widget_edge: rgb(76, 82, 89),
    widget_hover: rgb(48, 52, 57),
    tools: [
        (rgb(42, 46, 51), rgb(236, 152, 58)),
        (rgb(34, 47, 52), rgb(92, 192, 202)),
        (rgb(45, 47, 50), rgb(180, 190, 194)),
        (rgb(54, 39, 39), rgb(240, 126, 112)),
        (rgb(41, 47, 35), rgb(170, 198, 100)),
        (rgb(39, 41, 58), rgb(158, 172, 240)),
    ],
    strip: rgb(36, 39, 44),
    return_strip: rgb(29, 32, 36),
    mixer_floor: rgb(24, 26, 30),
    strip_text: rgb(232, 235, 237),
    strip_edge: rgb(62, 68, 75),
    strip_face: rgb(22, 24, 27),
    strip_lit: rgb(236, 152, 58),
    strip_slot: rgb(10, 11, 13),
    strip_well: rgb(10, 11, 13),
    strip_fill: rgb(164, 174, 182),
    strip_focus: rgb(190, 232, 96),
    lamp_on: rgb(190, 232, 96),
    lamp_warn: rgb(246, 178, 64),
    lamp_peak: rgb(232, 72, 56),
    lamp_good: rgb(110, 196, 112),
    lamp_off: rgb(46, 50, 54),
    meter_face: rgb(226, 229, 231),
    grid_line: rgb(96, 104, 112),
    cell_edge: rgb(86, 94, 102),
    cell_hover: rgb(52, 58, 64),
    cell_alternate: rgb(30, 33, 37),
    tool_edge: rgb(98, 105, 113),
};

static AERO: Roles = Roles {
    material: Material::Plastic,
    rail_keys: false,
    canvas: rgb(20, 64, 132),
    panel: rgb(11, 36, 80),
    raised: rgb(30, 82, 156),
    hover: rgb(44, 102, 180),
    tile: rgb(20, 56, 114),
    tile_hover: rgb(26, 66, 130),
    line: rgb(62, 118, 190),
    text: rgb(242, 248, 255),
    muted: rgb(188, 212, 240),
    accent: rgb(150, 236, 90),
    coral: rgb(255, 146, 146),
    warning: rgb(255, 214, 140),
    selection: rgb(28, 104, 150),
    drag_label: rgb(255, 230, 150),
    row_alternate: rgb(14, 42, 90),
    bar_line: rgb(24, 56, 108),
    on_light: rgb(8, 28, 62),
    sections: SECTIONS,
    ink: rgb(3, 14, 34),
    legend: rgb(246, 250, 255),
    face: rgb(10, 36, 82),
    help: rgb(190, 214, 242),
    primary: rgb(120, 214, 250),
    disabled_face: rgb(50, 76, 116),
    disabled_text: rgb(196, 210, 228),
    cap: rgb(232, 240, 250),
    danger: rgb(172, 40, 50),
    bay_edge: rgb(40, 92, 160),
    well_edge: rgb(100, 154, 218),
    widget_edge: rgb(72, 128, 198),
    widget_hover: rgb(26, 70, 132),
    tools: [
        (rgb(24, 70, 140), rgb(255, 196, 84)),
        (rgb(14, 106, 132), rgb(128, 234, 242)),
        (rgb(52, 98, 148), rgb(196, 218, 242)),
        (rgb(170, 56, 50), rgb(255, 184, 164)),
        (rgb(52, 112, 42), rgb(196, 242, 126)),
        (rgb(62, 64, 168), rgb(184, 190, 255)),
    ],
    strip: rgb(28, 78, 152),
    return_strip: rgb(20, 58, 120),
    mixer_floor: rgb(14, 44, 96),
    strip_text: rgb(240, 246, 255),
    strip_edge: rgb(76, 136, 210),
    strip_face: rgb(9, 32, 74),
    strip_lit: rgb(150, 236, 90),
    strip_slot: rgb(4, 16, 40),
    strip_well: rgb(4, 16, 40),
    strip_fill: rgb(188, 212, 240),
    strip_focus: rgb(128, 234, 255),
    lamp_on: rgb(150, 236, 90),
    lamp_warn: rgb(255, 196, 84),
    lamp_peak: rgb(255, 86, 86),
    lamp_good: rgb(120, 222, 124),
    lamp_off: rgb(22, 50, 92),
    meter_face: rgb(226, 240, 255),
    grid_line: rgb(70, 122, 192),
    cell_edge: rgb(62, 112, 182),
    cell_hover: rgb(36, 84, 152),
    cell_alternate: rgb(14, 44, 92),
    tool_edge: rgb(100, 154, 218),
};

static VINTAGE: Roles = Roles {
    material: Material::Metal,
    rail_keys: true,
    canvas: rgb(11, 13, 12),
    panel: rgb(20, 24, 21),
    raised: rgb(42, 49, 44),
    hover: rgb(56, 65, 58),
    tile: rgb(36, 43, 38),
    tile_hover: rgb(48, 57, 50),
    line: rgb(78, 90, 80),
    text: rgb(244, 240, 228),
    muted: rgb(208, 214, 202),
    accent: rgb(248, 158, 62),
    coral: rgb(250, 134, 110),
    warning: rgb(246, 200, 118),
    selection: rgb(98, 62, 26),
    drag_label: rgb(248, 218, 142),
    row_alternate: rgb(16, 19, 17),
    bar_line: rgb(32, 38, 34),
    on_light: rgb(12, 14, 13),
    sections: SECTIONS,
    ink: rgb(12, 14, 13),
    legend: rgb(248, 244, 232),
    face: rgb(24, 28, 26),
    help: rgb(200, 206, 194),
    primary: rgb(218, 222, 214),
    disabled_face: rgb(46, 53, 48),
    disabled_text: rgb(198, 204, 194),
    cap: rgb(224, 228, 222),
    danger: rgb(138, 48, 36),
    bay_edge: rgb(96, 108, 98),
    well_edge: rgb(134, 146, 136),
    widget_edge: rgb(104, 116, 106),
    widget_hover: rgb(58, 67, 62),
    tools: [
        (rgb(68, 79, 70), rgb(248, 158, 62)),
        (rgb(38, 62, 66), rgb(104, 206, 214)),
        (rgb(64, 72, 68), rgb(216, 224, 214)),
        (rgb(146, 44, 38), rgb(236, 120, 106)),
        (rgb(80, 94, 82), rgb(246, 154, 58)),
        (rgb(26, 30, 28), rgb(246, 154, 58)),
    ],
    strip: rgb(201, 194, 175),
    return_strip: rgb(29, 33, 34),
    mixer_floor: rgb(29, 33, 34),
    strip_text: rgb(28, 29, 26),
    strip_edge: rgb(108, 106, 97),
    strip_face: rgb(29, 33, 34),
    strip_lit: rgb(245, 193, 86),
    strip_slot: rgb(11, 14, 14),
    strip_well: rgb(176, 168, 147),
    strip_fill: rgb(44, 46, 42),
    strip_focus: rgb(28, 29, 26),
    lamp_on: rgb(246, 128, 52),
    lamp_warn: rgb(246, 182, 64),
    lamp_peak: rgb(236, 68, 52),
    lamp_good: rgb(106, 204, 116),
    lamp_off: rgb(38, 44, 41),
    meter_face: rgb(244, 236, 208),
    grid_line: rgb(106, 118, 110),
    cell_edge: rgb(94, 106, 98),
    cell_hover: rgb(58, 68, 62),
    cell_alternate: rgb(28, 33, 29),
    tool_edge: rgb(108, 120, 110),
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum KnobStyle {
    Default,
    Anodized([u8; 3]),
    DarkPhenolic([u8; 3]),
    BrushedChrome([u8; 3]),
}

thread_local! {
    /// The theme that this thread paints. The UI paints on one thread; each
    /// test thread starts in Studio, the default.
    static CURRENT: Cell<Theme> = const { Cell::new(Theme::Studio) };
    static KNOB_STYLE: Cell<KnobStyle> = const { Cell::new(KnobStyle::Default) };
}

struct KnobStyleGuard(KnobStyle);

impl Drop for KnobStyleGuard {
    fn drop(&mut self) {
        KNOB_STYLE.with(|cell| cell.set(self.0));
    }
}

/// Temporarily override rotary knob hardware cap styling for a pedal or unit scope.
pub(super) fn with_knob_style<R>(style: KnobStyle, f: impl FnOnce() -> R) -> R {
    let previous = KNOB_STYLE.with(|cell| cell.replace(style));
    let _guard = KnobStyleGuard(previous);
    f()
}

fn current_knob_style() -> KnobStyle {
    KNOB_STYLE.with(Cell::get)
}

thread_local! {
    /// Whether this thread paints inside a tool that opted in to Studio's
    /// hardware material.
    static HARDWARE: Cell<bool> = const { Cell::new(false) };
}

/// Restores the hardware scope that was open before, also on unwind.
struct HardwareGuard(bool);

impl Drop for HardwareGuard {
    fn drop(&mut self) {
        HARDWARE.with(|cell| cell.set(self.0));
    }
}

fn hardware_scope<R>(open: bool, f: impl FnOnce() -> R) -> R {
    let _guard = HardwareGuard(HARDWARE.with(|cell| cell.replace(open)));
    f()
}

/// Paint `f` with Studio's hardware material: a tool opens this scope around
/// its body, and the shared painters branch on `hardware`.
pub(super) fn with_hardware<R>(f: impl FnOnce() -> R) -> R {
    hardware_scope(true, f)
}

/// Paint `f` flat inside a hardware tool. Menus and tooltips use it, because
/// they open from a tool but stay flat.
pub(super) fn without_hardware<R>(f: impl FnOnce() -> R) -> R {
    hardware_scope(false, f)
}

/// Whether to paint the hardware material: only inside `with_hardware`, and
/// only in a flat theme. Aero and Vintage keep their own materials.
pub(super) fn hardware() -> bool {
    HARDWARE.with(Cell::get) && roles().material == Material::Flat
}

/// The colors of Studio's hardware material: printed legends, lit keys,
/// display values, and the graphite of panels, keys, and displays.
#[cfg(test)]
pub(super) struct HardwareRoles {
    pub legend: Color32,
    /// Secondary print, such as the numbers of a scale.
    pub legend_dim: Color32,
    pub lit: Color32,
    pub value: Color32,
    pub amber: Color32,
    /// Record and errors only.
    pub coral: Color32,
    /// Print on a lit key.
    pub key_ink: Color32,
    pub panel_top: Color32,
    pub panel_bottom: Color32,
    /// The most that the lamp's pool lightens a panel, per channel.
    pub panel_pool: u8,
    /// The most that the grain moves a panel or key, per channel, either way.
    pub grain: u8,
    pub key_top: Color32,
    pub key_bottom: Color32,
    pub display: Color32,
}

/// The print of Studio's hardware, such as the scale of a knob.
pub(super) const HARDWARE_LEGEND: Color32 = rgb(206, 209, 208);
/// Secondary print of Studio's hardware, such as a section title.
pub(super) const HARDWARE_LEGEND_DIM: Color32 = rgb(170, 175, 178);
/// Lit key and LED colors of Studio's hardware.
pub(super) const HARDWARE_LIT: Color32 = rgb(190, 232, 96);
pub(super) const HARDWARE_AMBER: Color32 = rgb(246, 178, 64);
pub(super) const HARDWARE_CORAL: Color32 = rgb(255, 130, 130);
/// Print on a lit key.
pub(super) const HARDWARE_KEY_INK: Color32 = rgb(18, 21, 14);
/// Unlit key top and bottom shades.
pub(super) const HARDWARE_KEY_TOP: Color32 = rgb(63, 67, 72);
pub(super) const HARDWARE_KEY_BOTTOM: Color32 = rgb(40, 43, 47);
/// The coated graphite of a hardware panel, at its top and at its bottom.
pub(super) const HARDWARE_PANEL_TOP: Color32 = rgb(57, 60, 65);
pub(super) const HARDWARE_PANEL_BOTTOM: Color32 = rgb(37, 39, 43);
/// The most that the lamp's pool lightens a panel, in levels.
pub(super) const HARDWARE_PANEL_POOL: u8 = 7;
/// The most that the grain moves a panel, in levels, either way.
pub(super) const HARDWARE_GRAIN: u8 = 4;
/// Values in a hardware display, and the black face of the display.
pub(super) const HARDWARE_VALUE: Color32 = rgb(214, 226, 196);
pub(super) const HARDWARE_DISPLAY: Color32 = rgb(9, 11, 12);

#[cfg(test)]
pub(super) static HARDWARE_ROLES: HardwareRoles = HardwareRoles {
    legend: HARDWARE_LEGEND,
    legend_dim: HARDWARE_LEGEND_DIM,
    lit: HARDWARE_LIT,
    value: HARDWARE_VALUE,
    amber: HARDWARE_AMBER,
    coral: HARDWARE_CORAL,
    key_ink: HARDWARE_KEY_INK,
    panel_top: HARDWARE_PANEL_TOP,
    panel_bottom: HARDWARE_PANEL_BOTTOM,
    panel_pool: HARDWARE_PANEL_POOL,
    grain: HARDWARE_GRAIN,
    key_top: HARDWARE_KEY_TOP,
    key_bottom: HARDWARE_KEY_BOTTOM,
    display: HARDWARE_DISPLAY,
};

pub(super) fn current() -> Theme {
    CURRENT.with(Cell::get)
}

pub(super) fn roles() -> &'static Roles {
    of(current())
}

/// Paint `theme` on this thread without restyling a context. `adopt` uses it,
/// and tests that only paint or compare colors.
pub(super) fn paint_as(theme: Theme) {
    CURRENT.with(|current| current.set(theme));
}

pub(super) fn of(theme: Theme) -> &'static Roles {
    match theme {
        Theme::Studio => &STUDIO,
        Theme::Aero => &AERO,
        Theme::Vintage => &VINTAGE,
    }
}

/// Paint `theme` from now on. The style and fonts change once, when the theme
/// differs from the one that `ctx` last adopted; painting stays static.
pub(super) fn adopt(ctx: &egui::Context, theme: Theme) {
    let id = egui::Id::new("adopted-theme");
    paint_as(theme);
    if ctx.data(|data| data.get_temp::<Theme>(id)) != Some(theme) {
        super::configure_style(ctx);
        ctx.data_mut(|data| data.insert_temp(id, theme));
        ctx.request_repaint();
    }
}

impl Roles {
    /// A corner radius in the theme's shape language for a `base` radius:
    /// tight on Studio, round on Aero, and as drawn on Vintage.
    pub fn corner(&self, base: f32) -> f32 {
        match self.material {
            Material::Flat => (base * 0.5).min(4.0),
            Material::Plastic => (base * 1.6).min(14.0),
            Material::Metal => base,
        }
    }
}

/// The family of headings and window titles in the current theme.
pub(super) fn heading_family() -> egui::FontFamily {
    egui::FontFamily::Name(HEADING.into())
}

/// The family of the product name, the same in every theme.
pub(super) fn brand_family() -> egui::FontFamily {
    egui::FontFamily::Name(BRAND.into())
}

/// The family of legends printed on hardware panels: the theme's normal text
/// face, keeping each theme at three UI fonts.
pub(super) fn print_family() -> egui::FontFamily {
    egui::FontFamily::Proportional
}

/// The family of values in graphical displays across every theme.
pub(super) fn value_family() -> egui::FontFamily {
    egui::FontFamily::Name(VALUE.into())
}

/// The type scale of the design's text roles, in points (DESIGN.md
/// `typography`). The faces come from the theme; the sizes are the same in
/// every theme.
pub(super) mod type_size {
    /// Section titles in a tool window's form.
    pub(crate) const SECTION: f32 = 15.0;
    /// Fields and explanatory text, and action labels.
    pub(crate) const BODY: f32 = 13.0;
    /// Sample and clip names.
    pub(crate) const CLIP: f32 = 12.0;
}

/// Every heading row is this many ems high in every theme: the line box of
/// Syncopate, which the shared layout was measured with. Heading faces have
/// taller natural line boxes, which would move the layout.
pub(super) const HEADING_LINE: f32 = 1.041;

const HEADING: &str = "Heading";
const BRAND: &str = "Brand";
const VALUE: &str = "Value";

struct Face {
    name: &'static str,
    bytes: &'static [u8],
    /// Scales the face so its headings fill the room that the original title
    /// face was measured for.
    scale: f32,
    /// Raises the glyphs, in ems, so figures and capitals center in their
    /// row: for a text face its natural row, as Inter's do, and for a heading
    /// face the pinned `HEADING_LINE` row. Each value is measured from the
    /// face's line metrics and the bounds of its "0" or "H".
    rise: f32,
}

const fn face(name: &'static str, bytes: &'static [u8], scale: f32, rise: f32) -> Face {
    Face {
        name,
        bytes,
        scale,
        rise,
    }
}

const SYNCOPATE: Face = face(
    "Syncopate Bold",
    include_bytes!("../../assets/fonts/Syncopate-Bold.ttf"),
    1.0,
    0.0,
);
const INTER: Face = face(
    "Inter Medium",
    include_bytes!("../../assets/fonts/Inter-Medium.ttf"),
    1.0,
    0.0,
);
const BARLOW_CONDENSED: &[u8] = include_bytes!("../../assets/fonts/BarlowCondensed-SemiBold.ttf");

/// Fixed-width display face used for graphical displays in every theme.
const CASCADIA_MONO: Face = face(
    "Cascadia Mono",
    include_bytes!("../../assets/fonts/CascadiaMono-Regular.ttf"),
    1.0,
    0.0,
);

/// The text face and the heading face of `theme`.
fn faces(theme: Theme) -> [Face; 2] {
    match theme {
        // Plex Sans text would need a 1.3 em line box; Inter keeps the shared
        // layout's 1.21 em rows.
        Theme::Studio => [
            INTER,
            face(
                "IBM Plex Sans SemiBold",
                include_bytes!("../../assets/fonts/IBMPlexSans-SemiBold.ttf"),
                1.0,
                0.1555,
            ),
        ],
        Theme::Aero => [
            face(
                "Fira Sans Medium",
                include_bytes!("../../assets/fonts/FiraSans-Medium.ttf"),
                1.0,
                0.0,
            ),
            face(
                "Michroma",
                include_bytes!("../../assets/fonts/Michroma-Regular.ttf"),
                0.86,
                0.176,
            ),
        ],
        Theme::Vintage => [
            face(
                "Barlow Medium",
                include_bytes!("../../assets/fonts/Barlow-Medium.ttf"),
                1.0,
                0.05,
            ),
            face("Barlow Condensed SemiBold", BARLOW_CONDENSED, 1.2, 0.2162),
        ],
    }
}
/// Embed only the current theme's heading and text faces, the fixed-width
/// display face, the brand face, and Inter fallback for symbols.
pub(super) fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let fallback = fonts.families[&egui::FontFamily::Proportional].clone();
    let mut add = |face: &Face| {
        fonts.font_data.insert(
            face.name.into(),
            egui::FontData::from_static(face.bytes)
                .tweak(egui::FontTweak {
                    scale: face.scale,
                    y_offset_factor: -face.rise,
                    ..Default::default()
                })
                .into(),
        );
        face.name.to_owned()
    };
    let [text, heading] = faces(current());
    let chain = |first: String, inter: &str| {
        let mut names = vec![first];
        if names[0] != inter {
            names.push(inter.to_owned());
        }
        names.extend(fallback.iter().cloned());
        names
    };
    let inter = add(&INTER);
    let text = chain(add(&text), &inter);
    let heading = chain(add(&heading), &inter);
    let brand = chain(add(&SYNCOPATE), &inter);
    let value = chain(add(&CASCADIA_MONO), &inter);
    fonts
        .families
        .insert(egui::FontFamily::Name(VALUE.into()), value);
    fonts
        .families
        .insert(egui::FontFamily::Proportional, text.clone());
    fonts.families.insert(egui::FontFamily::Monospace, text);
    fonts
        .families
        .insert(egui::FontFamily::Name(HEADING.into()), heading);
    fonts
        .families
        .insert(egui::FontFamily::Name(BRAND.into()), brand);
    ctx.set_fonts(fonts);
}

/// The segments in each corner of `rounded_outline`.
const OUTLINE_STEPS: usize = 6;
/// The number of points in `rounded_outline`.
pub(super) const OUTLINE_POINTS: usize = 4 * (OUTLINE_STEPS + 1);

/// Points around a rounded rectangle, clockwise from its top edge, each with
/// its outward unit normal.
pub(super) fn rounded_outline(rect: Rect, radius: f32) -> [(Pos2, Vec2); OUTLINE_POINTS] {
    let radius = radius
        .min(rect.width() / 2.0)
        .min(rect.height() / 2.0)
        .max(0.0);
    let corners = [
        (rect.right_top() + Vec2::new(-radius, radius), -90.0_f32),
        (rect.right_bottom() + Vec2::new(-radius, -radius), 0.0),
        (rect.left_bottom() + Vec2::new(radius, -radius), 90.0),
        (rect.left_top() + Vec2::new(radius, radius), 180.0),
    ];
    let mut points = [(Pos2::ZERO, Vec2::ZERO); OUTLINE_POINTS];
    for (corner, (center, start)) in corners.into_iter().enumerate() {
        for step in 0..=OUTLINE_STEPS {
            let normal =
                Vec2::angled((start + 90.0 * step as f32 / OUTLINE_STEPS as f32).to_radians());
            points[corner * (OUTLINE_STEPS + 1) + step] = (center + normal * radius, normal);
        }
    }
    points
}

/// A rounded rectangle shaded from `top` to `bottom`. A vertical gradient is
/// linear in y, so the fan's interpolation reproduces it exactly. Like egui's
/// own shapes, the silhouette fades over one physical pixel; a hard mesh
/// edge would show its stairs through the antialiased rim drawn over it.
pub(super) fn gradient(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    top: Color32,
    bottom: Color32,
) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let shade = |point: Pos2| {
        top.lerp_to_gamma(
            bottom,
            ((point.y - rect.top()) / rect.height()).clamp(0.0, 1.0),
        )
    };
    let feather = 0.5 / painter.pixels_per_point();
    painter.add(feathered_fan(rect, radius, feather, |point, edge| {
        egui::epaint::Vertex {
            pos: point,
            uv: egui::epaint::WHITE_UV,
            color: if edge {
                Color32::TRANSPARENT
            } else {
                shade(point)
            },
        }
    }));
}

/// A fan over a rounded rectangle whose silhouette fades over `feather`:
/// a centre, then an inner and an outer vertex for each outline point.
/// `vertex` makes each one from its position, and from whether it is on the
/// faded outer edge. The fan has three triangles for each outline point, so
/// the mesh never grows while it is filled.
pub(super) fn feathered_fan(
    rect: Rect,
    radius: f32,
    feather: f32,
    vertex: impl Fn(Pos2, bool) -> egui::epaint::Vertex,
) -> egui::Mesh {
    let mut mesh = egui::Mesh {
        vertices: Vec::with_capacity(1 + 2 * OUTLINE_POINTS),
        indices: Vec::with_capacity(9 * OUTLINE_POINTS),
        ..Default::default()
    };
    mesh.vertices.push(vertex(rect.center(), false));
    let count = OUTLINE_POINTS as u32;
    for (point, normal) in rounded_outline(rect, radius) {
        mesh.vertices.push(vertex(point - normal * feather, false));
        mesh.vertices.push(vertex(point + normal * feather, true));
    }
    for index in 0..count {
        let next = (index + 1) % count;
        let (inner, outer) = (1 + 2 * index, 2 + 2 * index);
        let (next_inner, next_outer) = (1 + 2 * next, 2 + 2 * next);
        mesh.add_triangle(0, inner, next_inner);
        mesh.add_triangle(inner, outer, next_outer);
        mesh.add_triangle(inner, next_outer, next_inner);
    }
    mesh
}

/// How far molded plastic lightens toward its top and darkens toward its foot.
/// Printed ink keeps its contrast at the foot.
pub(super) const PLASTIC_LIGHT: f32 = 0.06;
pub(super) const PLASTIC_SHADE: f32 = 0.10;
/// The white of the gloss band over a plastic surface's upper part.
pub(super) const PLASTIC_GLOSS: u8 = 10;

/// Molded plastic: broad soft shading, a quiet highlight across the upper
/// part, and a restrained rim. The finish is the owner's softer gloss.
pub(super) fn plastic(painter: &egui::Painter, rect: Rect, radius: f32, fill: Color32) {
    // egui snaps the rim strokes below to whole pixels; the fill snaps with
    // them and ends under the rim, as egui's own filled and stroked shapes
    // do. A fill reaching the rim's outer edge tints its antialiased pixels.
    let rect = egui::emath::GuiRounding::round_to_pixels(rect, painter.pixels_per_point());
    gradient(
        painter,
        rect.shrink(0.5),
        (radius - 0.5).max(0.0),
        fill.lerp_to_gamma(Color32::WHITE, PLASTIC_LIGHT),
        fill.lerp_to_gamma(Color32::BLACK, PLASTIC_SHADE),
    );
    let gloss = Rect::from_min_max(
        rect.min + Vec2::new(2.0, 1.5),
        Pos2::new(rect.right() - 2.0, rect.top() + rect.height() * 0.45),
    );
    if gloss.height() > 2.0 && gloss.width() > 4.0 {
        let round = (radius - 1.5).max(0.0) as u8;
        painter.rect_filled(
            gloss,
            CornerRadius {
                nw: round,
                ne: round,
                sw: 2,
                se: 2,
            },
            Color32::from_white_alpha(PLASTIC_GLOSS),
        );
    }
    painter.rect_stroke(
        rect.shrink(1.0),
        (radius - 1.0).max(0.0),
        Stroke::new(
            1.0_f32,
            fill.lerp_to_gamma(Color32::WHITE, 0.3).gamma_multiply(0.6),
        ),
        egui::StrokeKind::Inside,
    );
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0_f32, fill.lerp_to_gamma(Color32::BLACK, 0.5)),
        egui::StrokeKind::Inside,
    );
}

/// A raised surface in the theme's material, for buttons, clips, and strips.
pub(super) fn surface(painter: &egui::Painter, rect: Rect, radius: f32, fill: Color32) {
    match roles().material {
        Material::Flat => {
            painter.rect_filled(rect, radius, fill);
        }
        Material::Plastic => plastic(painter, rect, radius, fill),
        Material::Metal => {
            painter.rect_filled(rect, radius, fill);
            // Painted sheet metal: light catches the top fold, the lower
            // edge falls into shade.
            painter.line_segment(
                [
                    rect.left_top() + Vec2::new(radius.max(2.0), 1.0),
                    rect.right_top() + Vec2::new(-radius.max(2.0), 1.0),
                ],
                Stroke::new(1.0_f32, Color32::from_white_alpha(40)),
            );
            painter.line_segment(
                [
                    rect.left_bottom() + Vec2::new(radius.max(2.0), -1.0),
                    rect.right_bottom() + Vec2::new(-radius.max(2.0), -1.0),
                ],
                Stroke::new(1.0_f32, Color32::from_black_alpha(60)),
            );
        }
    }
}

/// An arc around `center` from `from` to `to` degrees, clockwise from east.
pub(super) fn arc(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    from: f32,
    to: f32,
    stroke: Stroke,
) {
    let steps = (((to - from).abs() / 8.0).ceil() as usize).max(2);
    let points = (0..=steps)
        .map(|step| {
            let angle = (from + (to - from) * step as f32 / steps as f32).to_radians();
            center + Vec2::angled(angle) * radius
        })
        .collect();
    painter.add(egui::Shape::line(points, stroke));
}

fn contrast_pointer(fill: Color32, roles: &Roles) -> Color32 {
    let luma =
        0.2126 * f32::from(fill.r()) + 0.7152 * f32::from(fill.g()) + 0.0722 * f32::from(fill.b());
    if luma > 118.0 {
        roles.ink
    } else {
        roles.legend
    }
}

struct DialGeom {
    center: Pos2,
    radius: f32,
    start: f32,
    end: f32,
    pointer: Vec2,
    accent: Color32,
    on_light: bool,
}

fn flat_dial(painter: &egui::Painter, g: &DialGeom, roles: &Roles) {
    let mark = if g.on_light { roles.ink } else { roles.legend };
    let value = if g.on_light { roles.ink } else { g.accent };
    arc(
        painter,
        g.center,
        g.radius - 2.0,
        g.start,
        g.start + 270.0,
        Stroke::new(3.0_f32, mark.gamma_multiply(0.22)),
    );
    if g.end > g.start {
        arc(
            painter,
            g.center,
            g.radius - 2.0,
            g.start,
            g.end,
            Stroke::new(3.0_f32, value),
        );
    }
    let (cap_fill, ptr_color) = match current_knob_style() {
        KnobStyle::Default => (roles.face, roles.legend),
        KnobStyle::Anodized(c) => {
            let tint = rgb(c[0], c[1], c[2]).lerp_to_gamma(roles.face, 0.32);
            (tint, contrast_pointer(tint, roles))
        }
        KnobStyle::DarkPhenolic(p) => (rgb(22, 24, 28), rgb(p[0], p[1], p[2])),
        KnobStyle::BrushedChrome(p) => (rgb(198, 204, 210), rgb(p[0], p[1], p[2])),
    };
    painter.circle_filled(g.center, g.radius * 0.62, cap_fill);
    painter.circle_stroke(
        g.center,
        g.radius * 0.62,
        Stroke::new(1.0_f32, roles.bay_edge),
    );
    painter.line_segment(
        [
            g.center + g.pointer * g.radius * 0.12,
            g.center + g.pointer * g.radius * 0.56,
        ],
        Stroke::new(2.0_f32, ptr_color),
    );
}

fn plastic_dial(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    pointer: Vec2,
    accent: Color32,
    roles: &Roles,
) {
    let (dome, ptr_color) = match current_knob_style() {
        KnobStyle::Default => (accent.lerp_to_gamma(roles.ink, 0.14), roles.ink),
        KnobStyle::Anodized(c) => {
            let tint = rgb(c[0], c[1], c[2]);
            let hi = tint
                .lerp_to_gamma(Color32::BLACK, 0.28)
                .lerp_to_gamma(Color32::WHITE, 0.32);
            (tint, contrast_pointer(hi, roles))
        }
        KnobStyle::DarkPhenolic(p) => (rgb(28, 30, 34), rgb(p[0], p[1], p[2])),
        KnobStyle::BrushedChrome(p) => (rgb(208, 214, 220), rgb(p[0], p[1], p[2])),
    };
    painter.circle_filled(
        center + Vec2::new(0.0, 1.5),
        radius,
        Color32::from_black_alpha(70),
    );
    painter.circle_filled(center, radius, roles.ink);
    let cap = radius - 2.5;
    for step in 0..6 {
        let share = step as f32 / 5.0;
        painter.circle_filled(
            center - Vec2::new(0.0, cap * 0.18 * share),
            cap * (1.0 - 0.45 * share),
            dome.lerp_to_gamma(Color32::BLACK, 0.28)
                .lerp_to_gamma(Color32::WHITE, 0.32 * share),
        );
    }
    painter.circle_stroke(
        center,
        cap,
        Stroke::new(1.0_f32, dome.lerp_to_gamma(Color32::BLACK, 0.5)),
    );
    painter.circle_filled(
        center + Vec2::new(-cap * 0.3, -cap * 0.38),
        cap * 0.22,
        Color32::from_white_alpha(70),
    );
    painter.line_segment(
        [center + pointer * cap * 0.25, center + pointer * cap * 0.88],
        Stroke::new(2.5_f32, ptr_color),
    );
}

/// A rotary face to draw in code.
pub(super) struct DialFace {
    pub center: Pos2,
    pub radius: f32,
    /// Turns the pointer through 270 degrees from lower left.
    pub fraction: f32,
    /// Marks the value on Studio and colors the cap on Aero.
    pub accent: Color32,
    /// A light surface is under the control.
    pub on_light: bool,
    /// A disabled hardware knob fades its scale and pointer.
    pub enabled: bool,
    /// The widget, which keeps the grain of its hardware knob.
    pub id: egui::Id,
}

/// Draw a rotary face in the current material. Inside the hardware scope it
/// is a spun knob with a printed scale, and it has no value arc.
pub(super) fn dial(painter: &egui::Painter, face: &DialFace) {
    if hardware() {
        let knob = super::hardware::knob::Knob {
            center: face.center,
            diameter: face.radius * 2.0,
            fraction: face.fraction,
            enabled: face.enabled,
            on_light: face.on_light,
            id: face.id,
            style: current_knob_style(),
        };
        super::hardware::knob::paint(painter, &knob);
        return;
    }
    let DialFace {
        center,
        radius,
        fraction,
        accent,
        on_light,
        ..
    } = *face;
    let roles = roles();
    let start = -225.0;
    let end = start + 270.0 * fraction.clamp(0.0, 1.0);
    let pointer = Vec2::angled(end.to_radians());
    match roles.material {
        Material::Flat => flat_dial(
            painter,
            &DialGeom {
                center,
                radius,
                start,
                end,
                pointer,
                accent,
                on_light,
            },
            roles,
        ),
        Material::Plastic => plastic_dial(painter, center, radius, pointer, accent, roles),
        Material::Metal => {
            let knob = super::material::metal::knob(face.id);
            metal_dial(painter, center, radius, pointer, accent, roles, &knob);
        }
    }
}

fn metal_dial_skirt(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    pointer: Vec2,
    colors: &CapColors,
    roles: &Roles,
) {
    painter.circle_filled(
        center + Vec2::new(0.0, 1.8),
        radius,
        Color32::from_black_alpha(110),
    );
    painter.circle_filled(center, radius, colors.skirt);
    for step in 0..12 {
        let dir = Vec2::angled((step as f32 * 30.0).to_radians());
        painter.line_segment(
            [center + dir * (radius - 2.6), center + dir * (radius - 0.5)],
            Stroke::new(1.3_f32, rgb(66, 72, 68)),
        );
    }
    painter.circle_stroke(center, radius - 0.4, Stroke::new(1.0_f32, roles.ink));
    painter.circle_stroke(
        center,
        radius - 3.2,
        Stroke::new(0.9_f32, rgb(98, 106, 100)),
    );
    painter.line_segment(
        [
            center + pointer * (radius * 0.68 + 0.5),
            center + pointer * (radius - 0.6),
        ],
        Stroke::new(2.0_f32, colors.skirt_mark),
    );
}

#[derive(Clone, Copy, Debug)]
struct CapColors {
    lo: Color32,
    hi: Color32,
    ptr: Color32,
    skirt_mark: Color32,
    /// The skirt's black.
    skirt: Color32,
}

/// The skirt of every Vintage knob before its own shift.
const METAL_SKIRT: Color32 = rgb(18, 20, 19);

fn metal_dial_cap(
    painter: &egui::Painter,
    center: Pos2,
    cap: f32,
    pointer: Vec2,
    colors: &CapColors,
    knob: &super::material::metal::Knob,
) {
    let cap_steps = 5;
    for step in 0..cap_steps {
        let share = step as f32 / (cap_steps - 1) as f32;
        painter.circle_filled(
            center - Vec2::new(cap * 0.06 * share, cap * 0.14 * share),
            cap * (1.0 - 0.34 * share),
            colors.lo.lerp_to_gamma(colors.hi, share),
        );
    }
    painter.circle_stroke(center, cap, Stroke::new(1.1_f32, roles().ink));
    painter.circle_filled(
        center + Vec2::new(-cap * 0.28, -cap * 0.32),
        cap * 0.18,
        Color32::from_white_alpha(48),
    );
    super::material::metal::paint_wear(painter, center, cap, knob);
    painter.line_segment(
        [center + pointer * cap * 0.14, center + pointer * cap * 0.92],
        Stroke::new(2.3_f32, colors.ptr),
    );
}

/// The colors of a Vintage knob in `style`, before its own variation.
fn cap_colors(style: KnobStyle, accent: Color32, roles: &Roles) -> CapColors {
    match style {
        KnobStyle::Default => CapColors {
            lo: rgb(154, 162, 156),
            hi: rgb(240, 244, 240),
            ptr: roles.ink,
            skirt_mark: accent,
            skirt: METAL_SKIRT,
        },
        KnobStyle::Anodized(c) => {
            let base = rgb(c[0], c[1], c[2]);
            let hi = base.lerp_to_gamma(Color32::WHITE, 0.34);
            CapColors {
                lo: base.lerp_to_gamma(Color32::BLACK, 0.26),
                hi,
                ptr: contrast_pointer(hi, roles),
                skirt_mark: base.lerp_to_gamma(Color32::WHITE, 0.45),
                skirt: METAL_SKIRT,
            }
        }
        KnobStyle::DarkPhenolic(p) => {
            let mark = rgb(p[0], p[1], p[2]);
            CapColors {
                lo: rgb(22, 24, 26),
                hi: rgb(56, 62, 66),
                ptr: mark,
                skirt_mark: mark,
                skirt: METAL_SKIRT,
            }
        }
        KnobStyle::BrushedChrome(p) => CapColors {
            lo: rgb(166, 174, 180),
            hi: rgb(246, 248, 250),
            ptr: rgb(p[0], p[1], p[2]),
            skirt_mark: rgb(212, 218, 224),
            skirt: METAL_SKIRT,
        },
    }
}

/// `colors` shifted to the knob's own skirt and cap tint. The pointer keeps
/// its color.
fn varied(colors: CapColors, knob: &super::material::metal::Knob) -> CapColors {
    CapColors {
        lo: knob.cap(colors.lo),
        hi: knob.cap(colors.hi),
        skirt: knob.skirt(colors.skirt),
        ..colors
    }
}

/// Procedural fluted dark phenolic skirt + machined metal inner cap dial for
/// Vintage, varied for each knob.
fn metal_dial(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    pointer: Vec2,
    accent: Color32,
    roles: &Roles,
    knob: &super::material::metal::Knob,
) {
    let cap = radius * 0.68;
    let colors = varied(cap_colors(current_knob_style(), accent, roles), knob);
    metal_dial_skirt(painter, center, radius, pointer, &colors, roles);
    metal_dial_cap(painter, center, cap, pointer, &colors, knob);
}

#[cfg(test)]
mod tests {
    use super::*;

    use super::super::controls::contrast;

    /// The lightest and darkest colors a surface of `fill` shows. Plastic
    /// lightens its top, glosses its upper part, and shades its foot; the
    /// other materials keep text on the flat fill.
    fn painted(r: &Roles, fill: Color32) -> Vec<Color32> {
        if r.material != Material::Plastic {
            return vec![fill];
        }
        let top = fill.lerp_to_gamma(Color32::WHITE, PLASTIC_LIGHT);
        let gloss = |c: u8| c + ((255 - c) as u32 * PLASTIC_GLOSS as u32 / 255) as u8;
        vec![
            Color32::from_rgb(gloss(top.r()), gloss(top.g()), gloss(top.b())),
            fill.lerp_to_gamma(Color32::BLACK, PLASTIC_SHADE),
        ]
    }

    /// The lowest contrast of `text` across a painted surface of `fill`.
    fn painted_contrast(r: &Roles, text: Color32, fill: Color32) -> f32 {
        painted(r, fill)
            .into_iter()
            .map(|shade| contrast(text, shade))
            .fold(f32::INFINITY, f32::min)
    }

    /// The lowest contrast of `text` across a tool chassis of `fill`: on
    /// plastic, the caustics and ribs too.
    fn chassis_contrast(r: &Roles, text: Color32, fill: Color32) -> f32 {
        let mut points = painted(r, fill);
        if r.material == Material::Plastic {
            points.extend(super::super::material::water::chassis_points(fill));
        }
        if r.material == Material::Metal {
            // The brushed plate: its gradient, grain, sheen and pool.
            points.extend(super::super::material::metal::plate_points(
                fill.lerp_to_gamma(Color32::WHITE, 0.06),
                fill.lerp_to_gamma(Color32::BLACK, 0.08),
            ));
        }
        points
            .into_iter()
            .map(|shade| contrast(text, shade))
            .fold(f32::INFINITY, f32::min)
    }

    #[test]
    fn a_vintage_knob_is_seeded_and_keeps_its_pointer_contrast_at_every_shift() {
        use super::super::material::metal::{self, Knob, SKIRT_SHIFT, TINT_SHIFT, WEAR_ALPHA};
        let knobs: Vec<Knob> = (0..400)
            .map(|index| metal::knob(egui::Id::new(("knob", index))))
            .collect();
        for (index, knob) in knobs.iter().enumerate() {
            assert_eq!(*knob, metal::knob(egui::Id::new(("knob", index))));
            assert!(knob.skirt.abs() <= SKIRT_SHIFT, "{knob:?}");
            assert!(knob.tint.abs() <= TINT_SHIFT, "{knob:?}");
            assert!(
                knob.wear
                    .iter()
                    .all(|alpha| (WEAR_ALPHA[0]..=WEAR_ALPHA[1]).contains(alpha)),
                "{knob:?}"
            );
        }
        // Every skirt shift turns up, and the tints spread both ways.
        for shift in -SKIRT_SHIFT..=SKIRT_SHIFT {
            assert!(knobs.iter().any(|knob| knob.skirt == shift), "{shift}");
        }
        assert!(knobs.iter().any(|knob| knob.tint > TINT_SHIFT * 0.8));
        assert!(knobs.iter().any(|knob| knob.tint < -TINT_SHIFT * 0.8));
        // The pointer runs over the cap from its second ring to its middle.
        let r = of(Theme::Vintage);
        let mut styles = super::super::master::knob_styles();
        styles.push(KnobStyle::Default);
        for style in styles {
            for tint in [-TINT_SHIFT, 0.0, TINT_SHIFT] {
                let knob = Knob {
                    skirt: SKIRT_SHIFT,
                    tint,
                    angle: 0.0,
                    wear: WEAR_ALPHA,
                };
                let colors = varied(cap_colors(style, r.tools[0].1, r), &knob);
                let ratio = contrast(colors.ptr, colors.lo.lerp_to_gamma(colors.hi, 0.25))
                    .min(contrast(colors.ptr, colors.hi));
                assert!(ratio >= 3.0, "{style:?} at tint {tint}: {ratio:.2}:1");
            }
        }
    }

    #[test]
    fn text_on_painted_surfaces_keeps_its_contrast() {
        for theme in Theme::ALL {
            let r = of(theme);
            let name = format!("{theme:?}");
            for (what, text, fill) in [
                ("text on a raised widget", r.text, r.raised),
                ("legend on danger", r.legend, r.danger),
                ("strip text", r.strip_text, r.strip),
            ] {
                let ratio = painted_contrast(r, text, fill);
                assert!(ratio >= 4.5, "{name} {what} {fill:?}: {ratio:.2}:1");
            }
            // Album Review's secondary text sits on the Utility chassis.
            let mut chassis = vec![("muted on the Utility chassis", r.muted, r.tools[0].0, 4.5)];
            for (body, _) in r.tools {
                chassis.push(("legend on a tool body", r.legend, body, 4.5));
                chassis.push(("help on a tool body", r.help, body, 3.0));
            }
            for (what, text, fill, minimum) in chassis {
                let ratio = chassis_contrast(r, text, fill);
                assert!(ratio >= minimum, "{name} {what} {fill:?}: {ratio:.2}:1");
            }
            // A sound row adds its category tint, and its details line is
            // translucent.
            let over = |top: Color32, bottom: Color32, alpha: f32| {
                let mix =
                    |a: u8, b: u8| (a as f32 * alpha + b as f32 * (1.0 - alpha)).round() as u8;
                Color32::from_rgb(
                    mix(top.r(), bottom.r()),
                    mix(top.g(), bottom.g()),
                    mix(top.b(), bottom.b()),
                )
            };
            let categories = mixjam_techno::application::categories();
            let groups: Vec<(&str, Color32)> = categories
                .categories
                .iter()
                .map(|c| {
                    let [red, green, blue] = c.color;
                    (c.name.as_str(), Color32::from_rgb(red, green, blue))
                })
                .chain({
                    let [red, green, blue] = categories.other;
                    [("other", Color32::from_rgb(red, green, blue))]
                })
                .collect();
            for fill in [r.tile, r.tile_hover] {
                for shade in painted(r, fill) {
                    for &(group, category_color) in &groups {
                        let [red, green, blue, alpha] =
                            super::super::view::tile_tint(category_color).to_srgba_unmultiplied();
                        let tile = over(
                            Color32::from_rgb(red, green, blue),
                            shade,
                            alpha as f32 / 255.0,
                        );
                        let details = over(r.text, tile, super::super::view::TILE_DETAIL_ALPHA);
                        for (what, text) in [("name", r.text), ("details", details)] {
                            let ratio = contrast(text, tile);
                            assert!(ratio >= 4.5, "{name} {group} tile {what}: {ratio:.2}:1");
                        }
                    }
                }
            }
            // Arrangement clips paint dark text on the category fill, and on a
            // 20-point lane's 82% waveform tone behind the name.
            for &(group, category_color) in &groups {
                let ratio = painted_contrast(r, r.on_light, category_color);
                assert!(ratio >= 4.5, "{name} {group} clip: {ratio:.2}:1");
                let scale = |channel: u8| (f32::from(channel) * 0.82).round() as u8;
                let wave_20pt = Color32::from_rgb(
                    scale(category_color.r()),
                    scale(category_color.g()),
                    scale(category_color.b()),
                );
                let wave_ratio = contrast(r.on_light, wave_20pt);
                assert!(
                    wave_ratio >= 4.5,
                    "{name} {group} 20pt clip wave: {wave_ratio:.2}:1"
                );
            }
        }
    }

    #[test]
    fn every_theme_keeps_text_and_state_contrast() {
        for theme in Theme::ALL {
            let r = of(theme);
            let name = format!("{theme:?}");
            for (what, text, fill, minimum) in [
                ("text on canvas", r.text, r.canvas, 7.0),
                ("text on panel", r.text, r.panel, 7.0),
                ("text on raised", r.text, r.raised, 4.5),
                ("muted on panel", r.muted, r.panel, 4.5),
                ("muted on canvas", r.muted, r.canvas, 4.5),
                ("accent on panel", r.accent, r.panel, 3.0),
                // The rail marks its active tool and focus in the accent.
                ("accent on rail", r.accent, r.tools[0].0, 3.0),
                ("accent on rail face", r.accent, r.face, 3.0),
                ("ink on accent", r.on_light, r.accent, 4.5),
                ("coral on panel", r.coral, r.panel, 4.5),
                ("legend on face", r.legend, r.face, 4.5),
                ("help on face", r.help, r.face, 4.5),
                ("ink on primary", r.ink, r.primary, 4.5),
                ("disabled text", r.disabled_text, r.disabled_face, 4.5),
                ("legend on danger", r.legend, r.danger, 4.5),
                ("strip text", r.strip_text, r.strip, 4.5),
                ("strip legend on face", r.legend, r.strip_face, 4.5),
                ("lit strip button", r.ink, r.strip_lit, 4.5),
                ("strip focus", r.strip_focus, r.strip, 3.0),
                (
                    "strip rail fill on its well",
                    r.strip_fill,
                    r.strip_well,
                    3.0,
                ),
                ("lamp on against off", r.lamp_on, r.lamp_off, 3.0),
                ("ink on meter", r.ink, r.meter_face, 7.0),
            ] {
                let ratio = contrast(text, fill);
                assert!(ratio >= minimum, "{name} {what}: {ratio:.2}:1");
            }
            for (index, (body, accent)) in r.tools.iter().enumerate() {
                assert!(
                    contrast(r.legend, *body) >= 4.5,
                    "{name} tool {index} legend"
                );
                assert!(
                    contrast(r.ink, *accent) >= 4.5,
                    "{name} tool {index} selection"
                );
                assert!(contrast(r.help, *body) >= 3.0, "{name} tool {index} help");
            }
        }
    }

    #[test]
    fn tool_bodies_name_their_palette_within_a_theme() {
        // The shared controls find a window's palette from its body color.
        for theme in Theme::ALL {
            let r = of(theme);
            for (index, (body, _)) in r.tools.iter().enumerate() {
                for (other, (next, _)) in r.tools.iter().enumerate() {
                    assert!(index == other || body != next, "{theme:?}");
                }
                assert!(
                    index == 0 || (*body != r.canvas && *body != r.panel),
                    "{theme:?}"
                );
            }
        }
    }

    #[test]
    fn the_hardware_scope_is_studio_only() {
        for theme in Theme::ALL {
            paint_as(theme);
            assert!(!hardware(), "{theme:?} outside the scope");
            with_hardware(|| assert_eq!(hardware(), theme == Theme::Studio, "{theme:?}"));
        }
        paint_as(Theme::Studio);
    }

    #[test]
    fn the_hardware_scope_ends_with_its_closure() {
        with_hardware(|| {
            with_hardware(|| assert!(hardware()));
            assert!(hardware(), "a nested scope keeps the outer one");
            without_hardware(|| {
                assert!(!hardware());
                with_hardware(|| assert!(hardware()));
                assert!(!hardware());
            });
            assert!(hardware(), "a flat popup returns to the tool");
            let caught = std::panic::catch_unwind(|| without_hardware(|| panic!("painter")));
            assert!(caught.is_err());
            assert!(hardware(), "a panic in a popup restores the tool's scope");
        });
        assert!(!hardware());
        let caught = std::panic::catch_unwind(|| with_hardware(|| panic!("painter")));
        assert!(caught.is_err());
        assert!(!hardware(), "a panic in a tool closes the scope");
    }

    #[test]
    fn tooltips_and_menus_leave_the_hardware_scope() {
        use super::super::view::HoverHints;
        let ctx = egui::Context::default();
        ctx.style_mut(|style| style.interaction.tooltip_delay = 0.0);
        let seen = Cell::new(None);
        let mut center = Pos2::ZERO;
        for frame in 0..6 {
            let events = if frame > 0 {
                vec![egui::Event::PointerMoved(center)]
            } else {
                vec![]
            };
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    with_hardware(|| {
                        let response = ui.button("Hardware key");
                        center = response.rect.center();
                        response.hover_details(|_| seen.set(Some(hardware())));
                        // Popup rows, as a menu or a choice list paints them.
                        without_hardware(|| assert!(!hardware()));
                        assert!(hardware());
                    });
                });
            });
        }
        assert_eq!(seen.get(), Some(false), "the tooltip must show, flat");
    }

    #[test]
    fn hardware_colors_keep_their_contrast() {
        let h = &HARDWARE_ROLES;
        let shift = |c: Color32, by: i16| {
            let channel = |v: u8| (v as i16 + by).clamp(0, 255) as u8;
            Color32::from_rgb(channel(c.r()), channel(c.g()), channel(c.b()))
        };
        let scale = |c: Color32, k: f32| {
            let channel = |v: u8| (v as f32 * k).round().min(255.0) as u8;
            Color32::from_rgb(channel(c.r()), channel(c.g()), channel(c.b()))
        };
        let grain = h.grain as i16;
        let panel = [
            shift(h.panel_top, h.panel_pool as i16 + grain),
            shift(h.panel_bottom, -grain),
        ];
        let key = [shift(h.key_top, grain), shift(h.key_bottom, -grain)];
        // Faint glass lightens the top of a display by about 6% of white.
        let display = [h.display.lerp_to_gamma(Color32::WHITE, 0.06), h.display];
        // A lit key is brightest at its core and darkest at its rim.
        let lit = |color: Color32| [shift(scale(color, 1.04), 8), scale(color, 0.70)];
        let checks = [
            ("legend on panel", h.legend, panel, 4.5),
            ("dim legend on panel", h.legend_dim, panel, 3.0),
            ("legend on key", h.legend, key, 4.5),
            ("value on display", h.value, display, 4.5),
            ("amber on display", h.amber, display, 4.5),
            ("coral on display", h.coral, display, 4.5),
            ("lit lime on display", h.lit, display, 4.5),
            ("ink on lit lime", h.key_ink, lit(h.lit), 4.5),
            ("ink on lit amber", h.key_ink, lit(h.amber), 4.5),
        ];
        for (what, text, fills, minimum) in checks {
            for fill in fills {
                let ratio = contrast(text, fill);
                assert!(ratio >= minimum, "{what} {fill:?}: {ratio:.2}:1");
            }
        }
    }

    #[test]
    fn print_and_value_fonts_have_every_needed_glyph() {
        let ascii: String = (' '..='~').collect();
        let needed = format!("{ascii}ĂăÂâÎîȘșȚț∞Ø−·");
        let ctx = egui::Context::default();
        for theme in [Theme::Aero, Theme::Vintage, Theme::Studio] {
            adopt(&ctx, theme);
            // A pass applies the fonts that the adoption set.
            let _ = ctx.run(egui::RawInput::default(), |_| {});
            let width = |family: egui::FontFamily, text: &str| {
                ctx.fonts_mut(|fonts| {
                    fonts
                        .layout_no_wrap(
                            text.into(),
                            egui::FontId::new(13.0, family),
                            Color32::WHITE,
                        )
                        .size()
                        .x
                })
            };
            for family in [print_family(), value_family()] {
                let font = egui::FontId::new(13.0, family.clone());
                assert!(
                    ctx.fonts_mut(|fonts| fonts.has_glyphs(&font, &needed)),
                    "{theme:?} {family:?}"
                );
            }
            // Values are monospaced in every theme, and hardware print uses
            // the theme's normal text face.
            assert_eq!(width(value_family(), "iiii"), width(value_family(), "MMMM"));
            assert_eq!(print_family(), egui::FontFamily::Proportional);
        }
        paint_as(Theme::Studio);
    }

    #[test]
    fn studio_is_the_default_and_adoption_restyles_only_on_change() {
        assert_eq!(current(), Theme::Studio);
        let ctx = egui::Context::default();
        for theme in [Theme::Aero, Theme::Aero, Theme::Vintage, Theme::Studio] {
            adopt(&ctx, theme);
            assert_eq!(current(), theme);
            assert_eq!(ctx.style().visuals.panel_fill, of(theme).canvas);
        }
    }
}
