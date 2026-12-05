use super::*;

pub(crate) fn draw_atmospheric_gradient(
    p: &egui::Painter,
    ctx: &MotifContext<'_>,
    deck: Rect,
    border_alpha: f32,
) {
    theme::gradient(p, deck, 4.0, ctx.zone_a, ctx.zone_b);
    p.rect_stroke(
        deck,
        4.0,
        Stroke::new(1.0_f32, ctx.trim.gamma_multiply(border_alpha)),
        egui::StrokeKind::Inside,
    );
}

pub(crate) fn paint_atmospheric_gradient(p: &egui::Painter, ctx: &MotifContext<'_>) {
    draw_atmospheric_gradient(p, ctx, master_deck(ctx, 4.0), 0.55);
}

pub(crate) fn paint_deep_atmospheric_gradient(p: &egui::Painter, ctx: &MotifContext<'_>) {
    draw_atmospheric_gradient(p, ctx, deep_deck(ctx), 0.42);
}

pub(crate) fn draw_tape_deck_inset(
    p: &egui::Painter,
    ctx: &MotifContext<'_>,
    deck: Rect,
    badge: Option<Rect>,
    led_step: f32,
    border_alpha: f32,
) {
    p.rect_filled(deck, 5.0, ctx.zone_b);
    p.rect_stroke(
        deck,
        5.0,
        Stroke::new(1.1_f32, ctx.trim.gamma_multiply(border_alpha)),
        egui::StrokeKind::Inside,
    );
    let Some(badge) = badge else {
        return;
    };
    p.rect_filled(badge, badge.height() * 0.5, Color32::from_rgb(36, 40, 38));
    p.rect_stroke(
        badge,
        badge.height() * 0.5,
        Stroke::new(0.9_f32, ctx.trim.gamma_multiply(0.6)),
        egui::StrokeKind::Inside,
    );
    let led_color = if ctx.on {
        Color32::from_rgb(236, 72, 58)
    } else {
        Color32::from_rgb(76, 36, 34)
    };
    for offset in [-led_step, 0.0, led_step] {
        p.circle_filled(badge.center() + Vec2::new(offset, 0.0), 2.1, led_color);
    }
}

pub(crate) fn paint_tape_deck_inset(p: &egui::Painter, ctx: &MotifContext<'_>) {
    draw_tape_deck_inset(
        p,
        ctx,
        master_deck(ctx, 5.0),
        Some(Rect::from_center_size(
            Pos2::new(ctx.rect.center().x, ctx.rect.top() + HEADER + 13.0),
            Vec2::new(42.0, 11.0),
        )),
        10.0,
        0.65,
    );
}

pub(crate) fn paint_deep_tape_deck_inset(p: &egui::Painter, ctx: &MotifContext<'_>) {
    draw_tape_deck_inset(p, ctx, deep_deck(ctx), None, 0.0, 0.48);
}

/// Where the phase wave runs and whether the plate has its own inner frame.
pub(crate) struct PhaseWave {
    /// The wave's centre line, relative to the plate centre, or absolute.
    y: WaveY,
    amp: f32,
    alpha: u8,
    inner_frame: bool,
}

pub(crate) enum WaveY {
    FromCenter(f32),
    At(f32),
}

pub(crate) fn draw_phase_bezel(
    p: &egui::Painter,
    ctx: &MotifContext<'_>,
    bezel: Rect,
    inset: f32,
    wave: PhaseWave,
) {
    let PhaseWave {
        y,
        amp: wave_amp,
        alpha,
        inner_frame,
    } = wave;
    p.rect_filled(bezel, 5.0, ctx.secondary);
    let plate = bezel.shrink(inset);
    p.rect_filled(plate, 4.0, ctx.zone_a);
    if inner_frame {
        p.rect_stroke(
            plate.shrink(2.0),
            3.0,
            Stroke::new(1.0_f32, ctx.trim.gamma_multiply(0.65)),
            egui::StrokeKind::Inside,
        );
    }
    let cy = match y {
        WaveY::FromCenter(offset) => plate.center().y + offset,
        WaveY::At(cy) => cy,
    };
    let wave: Vec<Pos2> = (0..=18)
        .map(|i| {
            let t = i as f32 / 18.0;
            Pos2::new(
                plate.left() + 8.0 + t * (plate.width() - 16.0),
                cy + (t * std::f32::consts::TAU).sin() * wave_amp,
            )
        })
        .collect();
    p.add(egui::Shape::line(
        wave,
        Stroke::new(
            1.2_f32,
            Color32::from_rgba_unmultiplied(156, 210, 250, alpha),
        ),
    ));
}

pub(crate) fn paint_phase_bezel(p: &egui::Painter, ctx: &MotifContext<'_>) {
    draw_phase_bezel(
        p,
        ctx,
        master_deck(ctx, 4.0),
        3.0,
        PhaseWave {
            y: WaveY::FromCenter(-14.0),
            amp: 8.0,
            alpha: if ctx.on { 65 } else { 30 },
            inner_frame: true,
        },
    );
}

pub(crate) fn paint_deep_phase_bezel(p: &egui::Painter, ctx: &MotifContext<'_>) {
    // On a Deep Edit bay the bay frame is the only frame, and the wave runs
    // along the knob row, behind the dials and clear of their labels.
    let y = match ctx.cells.first() {
        Some(cell) => WaveY::At(knob_center(*cell).y),
        None => WaveY::FromCenter(0.0),
    };
    draw_phase_bezel(
        p,
        ctx,
        deep_deck(ctx),
        2.5,
        PhaseWave {
            y,
            amp: 8.0,
            alpha: if ctx.on { 38 } else { 20 },
            inner_frame: false,
        },
    );
}

pub(crate) fn draw_tri_band_wells(p: &egui::Painter, ctx: &MotifContext<'_>, wells_at: [Rect; 3]) {
    let wells: [(Color32, Color32); 3] = [
        (
            dim_zone_by([24, 52, 62], ctx.dim_amount, ctx.light_face),
            to_rgb([236, 174, 82]),
        ),
        (ctx.zone_b, to_rgb([102, 212, 238])),
        (
            dim_zone_by([38, 34, 78], ctx.dim_amount, ctx.light_face),
            to_rgb([186, 152, 246]),
        ),
    ];
    for ((fill, cap), well) in wells.into_iter().zip(wells_at) {
        p.rect_filled(well, 4.0, fill);
        p.rect_stroke(
            well,
            4.0,
            Stroke::new(
                1.0_f32,
                cap.gamma_multiply(if ctx.on { 0.55 } else { 0.25 }),
            ),
            egui::StrokeKind::Inside,
        );
        p.line_segment(
            [
                Pos2::new(well.left() + 4.0, well.top() + 2.0),
                Pos2::new(well.right() - 4.0, well.top() + 2.0),
            ],
            Stroke::new(
                2.0_f32,
                if ctx.on {
                    cap
                } else {
                    cap.gamma_multiply(0.35)
                },
            ),
        );
    }
}

pub(crate) fn paint_tri_band_wells(p: &egui::Painter, ctx: &MotifContext<'_>) {
    let well_w = 60.0;
    let start_x = ctx.rect.center().x - (3.0 * well_w + 8.0) / 2.0;
    let y0 = ctx.rect.top() + HEADER + 28.0;
    let y1 = ctx.rect.top() + FOOTER_TOP - 5.0;
    draw_tri_band_wells(p, ctx, three_wells(start_x, y0, y1, well_w));
}

pub(crate) fn three_wells(start_x: f32, y0: f32, y1: f32, well_w: f32) -> [Rect; 3] {
    std::array::from_fn(|idx| {
        let x0 = start_x + idx as f32 * (well_w + 4.0);
        Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x0 + well_w, y1))
    })
}

pub(crate) fn paint_deep_tri_band_wells(p: &egui::Painter, ctx: &MotifContext<'_>) {
    let deck = deep_deck(ctx);
    // One well behind each band dial; a fourth dial (the key) stands on the
    // bare deck, so the wells read as the three bands they are.
    let wells = match ctx.cells {
        [low, mid, high, ..] => [*low, *mid, *high].map(|cell| {
            Rect::from_min_max(
                Pos2::new(cell.left() + 3.0, (cell.top() - 4.0).max(deck.top())),
                Pos2::new(cell.right() - 3.0, (cell.bottom() + 3.0).min(deck.bottom())),
            )
        }),
        _ => {
            let well_w = ((deck.width() - 8.0) / 3.0).max(40.0);
            three_wells(deck.left(), deck.top(), deck.bottom(), well_w)
        }
    };
    draw_tri_band_wells(p, ctx, wells);
}

pub(crate) fn draw_empty_bay_accents(p: &egui::Painter, bay: Rect, radius: f32) {
    let r = roles();
    match r.material {
        theme::Material::Flat => {
            p.rect_stroke(
                bay.shrink(4.0),
                (radius - 1.5).max(1.0),
                Stroke::new(1.0_f32, r.well_edge.gamma_multiply(0.28)),
                egui::StrokeKind::Inside,
            );
            for x in [bay.left() + 8.0, bay.right() - 8.0] {
                p.line_segment(
                    [
                        Pos2::new(x, bay.top() + 10.0),
                        Pos2::new(x, bay.bottom() - 10.0),
                    ],
                    Stroke::new(1.0_f32, r.well_edge.gamma_multiply(0.32)),
                );
            }
        }
        theme::Material::Plastic => {
            p.line_segment(
                [
                    Pos2::new(bay.left() + 8.0, bay.top() + 1.5),
                    Pos2::new(bay.right() - 8.0, bay.top() + 1.5),
                ],
                Stroke::new(1.0_f32, Color32::from_white_alpha(26)),
            );
        }
        theme::Material::Metal => {
            let mut y = bay.top() + 6.0;
            while y < bay.bottom() - 4.0 {
                p.line_segment(
                    [
                        Pos2::new(bay.left() + 6.0, y),
                        Pos2::new(bay.right() - 6.0, y),
                    ],
                    Stroke::new(1.0_f32, Color32::from_white_alpha(10)),
                );
                y += 4.0;
            }
            for x in [bay.left() + 8.0, bay.right() - 8.0] {
                for dy in [-18.0_f32, 18.0] {
                    let cy = (bay.center().y + dy).clamp(bay.top() + 8.0, bay.bottom() - 8.0);
                    p.circle_filled(Pos2::new(x, cy), 1.6, r.ink);
                    p.circle_stroke(
                        Pos2::new(x, cy),
                        1.6,
                        Stroke::new(0.7_f32, r.well_edge.gamma_multiply(0.5)),
                    );
                }
            }
        }
    }
}

pub(crate) fn draw_empty_bay(p: &egui::Painter, bay: Rect) {
    let r = roles();
    let (fill, radius, edge_alpha) = match r.material {
        theme::Material::Flat => (Color32::from_rgb(20, 23, 29), 5.0_f32, 0.55_f32),
        theme::Material::Plastic => (Color32::from_rgb(16, 26, 46), 8.0, 0.72),
        theme::Material::Metal => (Color32::from_rgb(21, 24, 23), 3.0, 0.65),
    };
    p.rect_filled(bay, radius, fill);
    p.rect_stroke(
        bay,
        radius,
        Stroke::new(1.0_f32, r.well_edge.gamma_multiply(edge_alpha)),
        egui::StrokeKind::Inside,
    );
    draw_empty_bay_accents(p, bay, radius);
}

pub(crate) fn paint_empty_bay(p: &egui::Painter, ctx: &MotifContext<'_>) {
    let bay = Rect::from_min_max(
        Pos2::new(ctx.inner.left() + 6.0, ctx.rect.top() + 72.0),
        Pos2::new(ctx.inner.right() - 6.0, ctx.rect.bottom() - 12.0),
    );
    draw_empty_bay(p, bay);
}

pub(crate) fn paint_deep_empty_bay(p: &egui::Painter, ctx: &MotifContext<'_>) {
    draw_empty_bay(p, deep_deck(ctx));
}

pub(crate) fn fx_deck(ctx: &MotifContext<'_>, margin_x: f32) -> Rect {
    Rect::from_min_max(
        Pos2::new(ctx.inner.left() + margin_x, ctx.rect.top() + 72.0),
        Pos2::new(ctx.inner.right() - margin_x, ctx.rect.bottom() - 48.0),
    )
}

pub(crate) fn draw_cosmic_nebula(
    p: &egui::Painter,
    ctx: &MotifContext<'_>,
    deck: Rect,
    alphas: [u8; 3],
    stars: usize,
    border_alpha: f32,
) {
    let [orb_a_alpha, orb_b_alpha, star_alpha] = alphas;
    let orb_a = deck.center() + Vec2::new(-deck.width() * 0.18, 6.0);
    let orb_b = deck.center() + Vec2::new(deck.width() * 0.20, -4.0);
    p.circle_filled(
        orb_a,
        deck.height() * 0.36,
        Color32::from_rgba_unmultiplied(
            ctx.zone_b.r(),
            ctx.zone_b.g(),
            ctx.zone_b.b(),
            orb_a_alpha,
        ),
    );
    p.circle_filled(
        orb_b,
        deck.height() * 0.28,
        Color32::from_rgba_unmultiplied(
            ctx.zone_a.r().saturating_add(10),
            ctx.zone_b.g().saturating_add(18),
            ctx.zone_b.b(),
            orb_b_alpha,
        ),
    );
    let mut rng = ctx.seed.wrapping_mul(0x9e37_79b9).wrapping_add(17);
    for _ in 0..stars {
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
        let fx = ((rng >> 16) & 0xff) as f32 / 255.0;
        let fy = ((rng >> 24) & 0xff) as f32 / 255.0;
        let pt = deck.min
            + Vec2::new(
                8.0 + fx * (deck.width() - 16.0),
                8.0 + fy * (deck.height() - 16.0),
            );
        p.circle_filled(
            pt,
            1.0,
            Color32::from_rgba_unmultiplied(ctx.trim.r(), ctx.trim.g(), ctx.trim.b(), star_alpha),
        );
    }
    p.rect_stroke(
        deck,
        4.0,
        Stroke::new(1.0_f32, ctx.trim.gamma_multiply(border_alpha)),
        egui::StrokeKind::Inside,
    );
}

pub(crate) fn paint_cosmic_nebula(p: &egui::Painter, ctx: &MotifContext<'_>) {
    let alphas = if ctx.on {
        [165, 120, 155]
    } else {
        [90, 65, 70]
    };
    draw_cosmic_nebula(p, ctx, fx_deck(ctx, 4.0), alphas, 14, 0.45);
}

pub(crate) fn paint_deep_cosmic_nebula(p: &egui::Painter, ctx: &MotifContext<'_>) {
    let alphas = if ctx.on { [110, 85, 110] } else { [70, 55, 55] };
    draw_cosmic_nebula(p, ctx, deep_deck(ctx), alphas, 16, 0.38);
}

pub(crate) fn draw_dual_sub_bays(
    p: &egui::Painter,
    ctx: &MotifContext<'_>,
    outer: Rect,
    border_alpha: f32,
    show_bridge: bool,
) {
    // On a Deep Edit bay the split falls on the dial column boundary nearest
    // the middle, so no dial straddles the two sub-bays.
    let split = column_boundaries(ctx.cells)
        .into_iter()
        .min_by(|a, b| {
            (a - outer.center().x)
                .abs()
                .total_cmp(&(b - outer.center().x).abs())
        })
        .unwrap_or(outer.center().x);
    let left_bay = Rect::from_min_max(
        outer.min,
        Pos2::new((split - 3.0).max(outer.left() + 32.0), outer.bottom()),
    );
    let right_bay = Rect::from_min_max(
        Pos2::new((split + 3.0).min(outer.right() - 32.0), outer.top()),
        outer.max,
    );
    let right_col = dim_zone_by([18, 44, 92], ctx.dim_amount, ctx.light_face);
    for (bay, col) in [(left_bay, ctx.zone_b), (right_bay, right_col)] {
        p.rect_filled(bay, 5.0, col);
        p.rect_stroke(
            bay,
            5.0,
            Stroke::new(1.0_f32, ctx.trim.gamma_multiply(border_alpha)),
            egui::StrokeKind::Inside,
        );
    }
    if show_bridge {
        let bridge =
            Rect::from_center_size(Pos2::new(split, outer.center().y), Vec2::new(16.0, 6.0));
        p.rect_filled(bridge, 3.0, ctx.trim.gamma_multiply(0.45));
    }
}

pub(crate) fn paint_dual_sub_bays(p: &egui::Painter, ctx: &MotifContext<'_>) {
    draw_dual_sub_bays(p, ctx, fx_deck(ctx, 4.0), 0.55, true);
}

pub(crate) fn paint_deep_dual_sub_bays(p: &egui::Painter, ctx: &MotifContext<'_>) {
    let deck = deep_deck(ctx);
    let top = ctx
        .cells
        .iter()
        .map(|cell| cell.top())
        .reduce(f32::min)
        .map_or(deck.top() + 34.0, |c| (c - 22.0).max(deck.top() + 34.0));
    let outer = Rect::from_min_max(Pos2::new(deck.left(), top), deck.max);
    draw_dual_sub_bays(p, ctx, outer, 0.42, false);
}

pub(crate) fn draw_drive_rail(
    p: &egui::Painter,
    ctx: &MotifContext<'_>,
    frame: Rect,
    pip_cx: f32,
    pip_y: f32,
    border_alpha: f32,
) {
    p.rect_filled(frame, 5.0, ctx.zone_b);
    p.rect_stroke(
        frame,
        5.0,
        Stroke::new(1.1_f32, ctx.trim.gamma_multiply(border_alpha)),
        egui::StrokeKind::Inside,
    );
    for (i, rgb_pip) in [[236, 94, 52], [244, 148, 56], [248, 194, 78], [244, 98, 92]]
        .into_iter()
        .enumerate()
    {
        let pip = Rect::from_center_size(
            Pos2::new(pip_cx + (i as f32 - 1.5) * 14.0, pip_y),
            Vec2::new(10.0, 2.5),
        );
        let col = if ctx.on {
            to_rgb(rgb_pip)
        } else {
            to_rgb(rgb_pip).gamma_multiply(0.35)
        };
        p.rect_filled(pip, 1.0, col);
    }
}

pub(crate) fn paint_drive_rail(p: &egui::Painter, ctx: &MotifContext<'_>) {
    let frame = fx_deck(ctx, 5.0);
    draw_drive_rail(p, ctx, frame, ctx.rect.center().x, frame.top() + 5.0, 0.6);
}

pub(crate) fn paint_deep_drive_rail(p: &egui::Painter, ctx: &MotifContext<'_>) {
    // 4 pips right-aligned across `right - 68 .. right - 16` in header.
    draw_drive_rail(
        p,
        ctx,
        deep_deck(ctx),
        ctx.rect.right() - 42.0,
        ctx.rect.top() + 11.0,
        0.48,
    );
}
