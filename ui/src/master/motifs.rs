//! Bespoke per-unit hardware motifs rendered underneath unified enclosure
//! finish passes (surface sheen, grain, edge rims, and corner screws) across
//! Studio, Aero, and Vintage.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MotifStyle {
    GraphicGrid,
    SteppedFrame,
    WoodCheeks,
    DiagonalStripe,
    TubeVents,
    AluminumCurve,
    RackMeterDeck,
    RadialSunburst,
    AtmosphericGradient,
    TapeDeckInset,
    PhaseBezel,
    TriBandWells,
    EmptyBay,
    CosmicNebula,
    DualSubBays,
    DriveRail,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MotifSpec {
    pub base: [u8; 3],
    pub secondary: [u8; 3],
    pub trim: [u8; 3],
    pub light_face: bool,
    pub style: MotifStyle,
    pub knob: theme::KnobStyle,
}

const DEEP_EDIT_DIM: f32 = 0.28;

fn to_rgb([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn dim_zone_by([r, g, b]: [u8; 3], amount: f32, light_face: bool) -> Color32 {
    let base = Color32::from_rgb(r, g, b);
    if amount <= 0.0 {
        return base;
    }
    let anchor = if light_face {
        Color32::from_rgb(174, 178, 182)
    } else {
        Color32::from_rgb(32, 36, 40)
    };
    base.lerp_to_gamma(anchor, amount)
}

impl MotifSpec {
    fn zones_by(self, amount: f32) -> ([Color32; 2], Color32) {
        let a = dim_zone_by(self.base, amount, self.light_face);
        let b = match self.style {
            MotifStyle::WoodCheeks | MotifStyle::PhaseBezel | MotifStyle::EmptyBay => a,
            _ => dim_zone_by(self.secondary, amount, self.light_face),
        };
        ([a, b], to_rgb(self.trim))
    }

    /// Text-bearing background colors and trim ink for automated contrast verification.
    pub(crate) fn zones(self, on: bool) -> ([Color32; 2], Color32) {
        self.zones_by(if on { 0.0 } else { 0.56 })
    }

    /// Expanded Deep Edit background zones (gentler 28% dim when off or bypassed).
    pub(crate) fn deep_zones(self, active: bool) -> ([Color32; 2], Color32) {
        let ([a, b], raw_trim) = self.zones_by(if active { 0.0 } else { DEEP_EDIT_DIM });
        let trim = if active {
            raw_trim
        } else {
            raw_trim.gamma_multiply(0.76)
        };
        ([a, b], trim)
    }

    /// High-contrast silkscreen ink matching the faceplate brightness.
    pub(crate) fn face_ink(self) -> Color32 {
        if self.light_face {
            roles().ink
        } else {
            roles().legend
        }
    }

    /// Luminous unit accent color safe to draw on dark oscilloscope glass.
    pub(crate) fn scope_accent(self) -> Color32 {
        if self.light_face {
            to_rgb(self.base)
        } else {
            to_rgb(self.trim)
        }
    }

    #[cfg(test)]
    fn extra_band_zones_by(self, amount: f32) -> Vec<Color32> {
        match self.style {
            MotifStyle::TriBandWells => vec![
                dim_zone_by([24, 52, 62], amount, self.light_face),
                dim_zone_by([38, 34, 78], amount, self.light_face),
            ],
            MotifStyle::DualSubBays => vec![dim_zone_by([18, 44, 92], amount, self.light_face)],
            _ => Vec::new(),
        }
    }

    #[cfg(test)]
    pub(crate) fn extra_band_zones(self, on: bool) -> Vec<Color32> {
        self.extra_band_zones_by(if on { 0.0 } else { 0.56 })
    }

    #[cfg(test)]
    pub(crate) fn deep_extra_band_zones(self, active: bool) -> Vec<Color32> {
        self.extra_band_zones_by(if active { 0.0 } else { DEEP_EDIT_DIM })
    }
}

struct MotifContext<'a> {
    rect: Rect,
    inner: Rect,
    zone_a: Color32,
    zone_b: Color32,
    secondary: Color32,
    trim: Color32,
    on: bool,
    dim_amount: f32,
    light_face: bool,
    seed: u64,
    /// The Deep Edit dial cells the art follows, in grid order; empty on a
    /// pedal face, whose controls sit where its art expects them.
    cells: &'a [Rect],
}

/// How far a dial cell's knob center sits below the cell's top.
const DEEP_CELL_KNOB: f32 = 22.0;

/// The rectangle a Deep Edit dial occupies: its column, from the top of the
/// knob at `knob` to the bottom of its label at `label_y`.
pub(crate) fn deep_cell(knob: Pos2, label_y: f32, width: f32) -> Rect {
    Rect::from_min_max(
        Pos2::new(knob.x - width / 2.0, knob.y - DEEP_CELL_KNOB),
        Pos2::new(knob.x + width / 2.0, label_y + 7.0),
    )
}

fn knob_center(cell: Rect) -> Pos2 {
    Pos2::new(cell.center().x, cell.top() + DEEP_CELL_KNOB)
}

type MotifPainter = fn(&egui::Painter, &MotifContext<'_>);

const STYLE_PAINTERS: [(MotifStyle, MotifPainter); 16] = [
    (MotifStyle::GraphicGrid, paint_graphic_grid),
    (MotifStyle::SteppedFrame, paint_stepped_frame),
    (MotifStyle::WoodCheeks, paint_wood_cheeks),
    (MotifStyle::DiagonalStripe, paint_diagonal_stripe),
    (MotifStyle::TubeVents, paint_tube_vents),
    (MotifStyle::AluminumCurve, paint_aluminum_curve),
    (MotifStyle::RackMeterDeck, paint_rack_meter_deck),
    (MotifStyle::RadialSunburst, paint_radial_sunburst),
    (MotifStyle::AtmosphericGradient, paint_atmospheric_gradient),
    (MotifStyle::TapeDeckInset, paint_tape_deck_inset),
    (MotifStyle::PhaseBezel, paint_phase_bezel),
    (MotifStyle::TriBandWells, paint_tri_band_wells),
    (MotifStyle::EmptyBay, paint_empty_bay),
    (MotifStyle::CosmicNebula, paint_cosmic_nebula),
    (MotifStyle::DualSubBays, paint_dual_sub_bays),
    (MotifStyle::DriveRail, paint_drive_rail),
];

const DEEP_STYLE_PAINTERS: [(MotifStyle, MotifPainter); 16] = [
    (MotifStyle::GraphicGrid, paint_deep_graphic_grid),
    (MotifStyle::SteppedFrame, paint_deep_stepped_frame),
    (MotifStyle::WoodCheeks, paint_deep_wood_cheeks),
    (MotifStyle::DiagonalStripe, paint_deep_diagonal_stripe),
    (MotifStyle::TubeVents, paint_deep_tube_vents),
    (MotifStyle::AluminumCurve, paint_deep_aluminum_curve),
    (MotifStyle::RackMeterDeck, paint_deep_rack_meter_deck),
    (MotifStyle::RadialSunburst, paint_deep_radial_sunburst),
    (
        MotifStyle::AtmosphericGradient,
        paint_deep_atmospheric_gradient,
    ),
    (MotifStyle::TapeDeckInset, paint_deep_tape_deck_inset),
    (MotifStyle::PhaseBezel, paint_deep_phase_bezel),
    (MotifStyle::TriBandWells, paint_deep_tri_band_wells),
    (MotifStyle::EmptyBay, paint_deep_empty_bay),
    (MotifStyle::CosmicNebula, paint_deep_cosmic_nebula),
    (MotifStyle::DualSubBays, paint_deep_dual_sub_bays),
    (MotifStyle::DriveRail, paint_deep_drive_rail),
];

fn run_motif_painter(
    ui: &egui::Ui,
    table: &[(MotifStyle, MotifPainter); 16],
    style: MotifStyle,
    ctx: &MotifContext<'_>,
) {
    let (_, paint) = table
        .iter()
        .find(|&&(entry_style, _)| entry_style == style)
        .expect("every MotifStyle has a painter");
    paint(ui.painter(), ctx);
}

fn build_context<'a>(
    rect: Rect,
    spec: MotifSpec,
    on: bool,
    deep: bool,
    seed: u64,
    cells: &'a [Rect],
) -> MotifContext<'a> {
    let dim_amount = if on {
        0.0
    } else if deep {
        DEEP_EDIT_DIM
    } else {
        0.56
    };
    let ([zone_a, zone_b], trim) = if deep {
        spec.deep_zones(on)
    } else {
        let (zones, raw_trim) = spec.zones(on);
        (
            zones,
            if on {
                raw_trim
            } else {
                raw_trim.gamma_multiply(0.6)
            },
        )
    };
    let inset = if roles().material == theme::Material::Metal {
        4.5
    } else {
        2.0
    };
    MotifContext {
        rect,
        inner: rect.shrink(inset),
        zone_a,
        zone_b,
        secondary: dim_zone_by(spec.secondary, dim_amount, spec.light_face),
        trim,
        on,
        dim_amount,
        light_face: spec.light_face,
        seed,
        cells,
    }
}

/// Draw bespoke hardware motif art strictly inside the enclosure's front face.
pub(super) fn paint_motif_art(ui: &egui::Ui, rect: Rect, spec: MotifSpec, on: bool, seed: u64) {
    let ctx = build_context(rect, spec, on, false, seed, &[]);
    run_motif_painter(ui, &STYLE_PAINTERS, spec.style, &ctx);
}

/// Draw a calmer expanded hardware motif inside a Deep Edit parameter bay.
/// The art that marks out controls (band wells, a halo, a split, a trace)
/// follows `cells`, the bay's dial cells.
pub(super) fn paint_deep_motif_art(
    ui: &egui::Ui,
    rect: Rect,
    spec: MotifSpec,
    active: bool,
    seed: u64,
    cells: &[Rect],
) {
    let ctx = build_context(rect, spec, active, true, seed, cells);
    run_motif_painter(ui, &DEEP_STYLE_PAINTERS, spec.style, &ctx);
}

fn master_deck(ctx: &MotifContext<'_>, margin_x: f32) -> Rect {
    Rect::from_min_max(
        Pos2::new(ctx.inner.left() + margin_x, ctx.rect.top() + HEADER + 4.0),
        Pos2::new(
            ctx.inner.right() - margin_x,
            ctx.rect.top() + FOOTER_TOP - 4.0,
        ),
    )
}

fn deep_deck(ctx: &MotifContext<'_>) -> Rect {
    Rect::from_min_max(
        Pos2::new(ctx.rect.left() + 10.0, ctx.rect.top() + 22.0),
        Pos2::new(ctx.rect.right() - 10.0, ctx.rect.bottom() - 10.0),
    )
}

/// The x of each boundary between two dial columns, left to right.
fn column_boundaries(cells: &[Rect]) -> Vec<f32> {
    let mut xs: Vec<f32> = cells
        .iter()
        .flat_map(|cell| [cell.left(), cell.right()])
        .collect();
    xs.sort_by(f32::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 1.0);
    // The outer edges of the grid are no boundaries.
    if xs.len() >= 2 {
        xs.remove(0);
        xs.pop();
    }
    xs
}

#[path = "motifs/painters_a.rs"]
mod painters_a;
use painters_a::*;

#[path = "motifs/painters_b.rs"]
mod painters_b;
use painters_b::*;
