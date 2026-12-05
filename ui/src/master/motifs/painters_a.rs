use super::*;

pub(crate) fn draw_graphic_grid(
    p: &egui::Painter,
    ctx: &MotifContext<'_>,
    band: Rect,
    fill_alpha: u8,
    line_alpha: f32,
    border_alpha: f32,
) {
    p.rect_filled(
        band,
        4.0,
        Color32::from_rgba_unmultiplied(ctx.zone_b.r(), ctx.zone_b.g(), ctx.zone_b.b(), fill_alpha),
    );
    // On a Deep Edit bay the faders' grid lines run between the dial columns.
    let step = (band.width() / 8.0).max(12.0);
    let xs: Vec<f32> = if ctx.cells.is_empty() {
        (1..8).map(|col| band.left() + col as f32 * step).collect()
    } else {
        column_boundaries(ctx.cells)
    };
    for x in xs {
        p.line_segment(
            [
                Pos2::new(x, band.top() + 4.0),
                Pos2::new(x, band.bottom() - 4.0),
            ],
            Stroke::new(0.8_f32, ctx.trim.gamma_multiply(line_alpha)),
        );
    }
    p.rect_stroke(
        band,
        4.0,
        Stroke::new(1.0_f32, ctx.trim.gamma_multiply(border_alpha)),
        egui::StrokeKind::Inside,
    );
}

pub(crate) fn paint_graphic_grid(p: &egui::Painter, ctx: &MotifContext<'_>) {
    draw_graphic_grid(p, ctx, master_deck(ctx, 5.0), 85, 0.18, 0.45);
}

pub(crate) fn paint_deep_graphic_grid(p: &egui::Painter, ctx: &MotifContext<'_>) {
    draw_graphic_grid(p, ctx, deep_deck(ctx), 75, 0.14, 0.35);
}

pub(crate) fn draw_stepped_frame(
    p: &egui::Painter,
    ctx: &MotifContext<'_>,
    frame: Rect,
    shrink: f32,
    fill_alpha: u8,
    outer_alpha: f32,
    inner_alpha: f32,
) {
    p.rect_filled(
        frame.shrink(shrink),
        5.0,
        Color32::from_rgba_unmultiplied(ctx.zone_b.r(), ctx.zone_b.g(), ctx.zone_b.b(), fill_alpha),
    );
    p.rect_stroke(
        frame,
        4.0,
        Stroke::new(1.2_f32, ctx.trim.gamma_multiply(outer_alpha)),
        egui::StrokeKind::Inside,
    );
    p.rect_stroke(
        frame.shrink(shrink),
        3.0,
        Stroke::new(0.8_f32, ctx.trim.gamma_multiply(inner_alpha)),
        egui::StrokeKind::Inside,
    );
}

pub(crate) fn paint_stepped_frame(p: &egui::Painter, ctx: &MotifContext<'_>) {
    draw_stepped_frame(p, ctx, master_deck(ctx, 4.0), 3.0, 110, 0.6, 0.32);
}

pub(crate) fn paint_deep_stepped_frame(p: &egui::Painter, ctx: &MotifContext<'_>) {
    draw_stepped_frame(p, ctx, deep_deck(ctx), 3.5, 95, 0.48, 0.24);
}

pub(crate) fn draw_wood_cheek_pair(
    p: &egui::Painter,
    ctx: &MotifContext<'_>,
    left_x: f32,
    right_x: f32,
    top: f32,
    bottom: f32,
    cheek_w: f32,
) {
    for x0 in [left_x, right_x] {
        let cheek = Rect::from_min_max(Pos2::new(x0, top), Pos2::new(x0 + cheek_w, bottom));
        p.rect_filled(cheek, 2.5, ctx.secondary);
        for grain in [0.3_f32, 0.65] {
            let gx = cheek.left() + cheek.width() * grain;
            p.line_segment(
                [
                    Pos2::new(gx, cheek.top() + 3.0),
                    Pos2::new(gx, cheek.bottom() - 3.0),
                ],
                Stroke::new(0.8_f32, Color32::from_black_alpha(75)),
            );
        }
        p.rect_stroke(
            cheek,
            2.5,
            Stroke::new(0.8_f32, Color32::from_black_alpha(110)),
            egui::StrokeKind::Inside,
        );
    }
}

pub(crate) fn draw_wood_color_blocks(p: &egui::Painter, start_x: f32, top_y: f32, step: f32) {
    let blocks = [
        Color32::from_rgb(232, 166, 98),
        Color32::from_rgb(112, 206, 196),
        Color32::from_rgb(208, 152, 236),
    ];
    for (idx, col) in blocks.into_iter().enumerate() {
        p.rect_filled(
            Rect::from_min_size(
                Pos2::new(start_x + idx as f32 * step, top_y),
                Vec2::new(11.0, 4.0),
            ),
            1.0,
            col,
        );
    }
}

pub(crate) fn paint_wood_cheeks(p: &egui::Painter, ctx: &MotifContext<'_>) {
    let rect = ctx.rect;
    let cheek_w = 6.5;
    draw_wood_cheek_pair(
        p,
        ctx,
        rect.left() + 1.5,
        rect.right() - cheek_w - 1.5,
        rect.top() + 6.0,
        rect.bottom() - 6.0,
        cheek_w,
    );
    draw_wood_color_blocks(
        p,
        rect.center().x - 1.5 * 14.0 + 1.0,
        rect.top() + HEADER + 6.0,
        14.0,
    );
    p.rect_stroke(
        Rect::from_min_max(
            Pos2::new(rect.left() + cheek_w + 5.0, rect.top() + HEADER + 4.0),
            Pos2::new(rect.right() - cheek_w - 5.0, rect.top() + FOOTER_TOP - 4.0),
        ),
        3.0,
        Stroke::new(0.9_f32, ctx.trim.gamma_multiply(0.35)),
        egui::StrokeKind::Inside,
    );
}

pub(crate) fn paint_deep_wood_cheeks(p: &egui::Painter, ctx: &MotifContext<'_>) {
    let deck = deep_deck(ctx);
    let cheek_w = 6.5;
    draw_wood_cheek_pair(
        p,
        ctx,
        deck.left(),
        deck.right() - cheek_w,
        deck.top(),
        deck.bottom(),
        cheek_w,
    );
    // Right-aligned in header (`right - 56 .. right - 16`, clear of top-right screw).
    draw_wood_color_blocks(p, ctx.rect.right() - 56.0, ctx.rect.top() + 9.0, 14.5);
    p.rect_stroke(
        Rect::from_min_max(
            Pos2::new(deck.left() + cheek_w + 3.0, deck.top() + 1.0),
            Pos2::new(deck.right() - cheek_w - 3.0, deck.bottom() - 1.0),
        ),
        3.0,
        Stroke::new(0.9_f32, ctx.trim.gamma_multiply(0.25)),
        egui::StrokeKind::Inside,
    );
}

pub(crate) fn draw_diagonal_stripe(
    p: &egui::Painter,
    ctx: &MotifContext<'_>,
    deck: Rect,
    fill_alpha: u8,
    stripe_alpha: u8,
    border_alpha: f32,
) {
    let bottom_deck = Rect::from_min_max(
        Pos2::new(deck.left() + 3.0, deck.center().y + 4.0),
        deck.max - Vec2::splat(3.0),
    );
    p.rect_filled(
        bottom_deck,
        4.0,
        Color32::from_rgba_unmultiplied(ctx.zone_b.r(), ctx.zone_b.g(), ctx.zone_b.b(), fill_alpha),
    );
    p.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(deck.left() + 2.0, deck.bottom() - 26.0),
            Pos2::new(deck.right() - 2.0, deck.top() + 12.0),
            Pos2::new(deck.right() - 2.0, deck.top() + 26.0),
            Pos2::new(deck.left() + 2.0, deck.bottom() - 12.0),
        ],
        Color32::from_rgba_unmultiplied(ctx.trim.r(), ctx.trim.g(), ctx.trim.b(), stripe_alpha),
        Stroke::NONE,
    ));
    p.rect_stroke(
        deck,
        4.0,
        Stroke::new(1.0_f32, ctx.trim.gamma_multiply(border_alpha)),
        egui::StrokeKind::Inside,
    );
}

pub(crate) fn paint_diagonal_stripe(p: &egui::Painter, ctx: &MotifContext<'_>) {
    draw_diagonal_stripe(p, ctx, master_deck(ctx, 4.0), 145, 36, 0.45);
}

pub(crate) fn paint_deep_diagonal_stripe(p: &egui::Painter, ctx: &MotifContext<'_>) {
    draw_diagonal_stripe(p, ctx, deep_deck(ctx), 110, 24, 0.38);
}

pub(crate) fn draw_tube_vents(
    p: &egui::Painter,
    ctx: &MotifContext<'_>,
    body: Rect,
    slit_center: Pos2,
    slit_step: f32,
    slit_size: Vec2,
    border_alpha: f32,
) {
    p.rect_filled(body, 5.0, ctx.zone_b);
    p.rect_stroke(
        body,
        5.0,
        Stroke::new(1.0_f32, ctx.trim.gamma_multiply(border_alpha)),
        egui::StrokeKind::Inside,
    );
    let glow = if ctx.on {
        Color32::from_rgb(246, 174, 82)
    } else {
        Color32::from_rgb(56, 36, 28)
    };
    for slot in -2..=2 {
        let vx = slit_center.x + slot as f32 * slit_step;
        let slit = Rect::from_center_size(Pos2::new(vx, slit_center.y), slit_size);
        p.rect_filled(
            slit,
            1.5,
            glow.gamma_multiply(if ctx.on { 0.85 } else { 0.5 }),
        );
        p.rect_stroke(
            slit,
            1.5,
            Stroke::new(0.7_f32, roles().ink),
            egui::StrokeKind::Inside,
        );
    }
}

pub(crate) fn paint_tube_vents(p: &egui::Painter, ctx: &MotifContext<'_>) {
    draw_tube_vents(
        p,
        ctx,
        master_deck(ctx, 4.0),
        Pos2::new(ctx.rect.center().x, ctx.rect.top() + HEADER + 11.0),
        15.0,
        Vec2::new(10.0, 3.0),
        0.55,
    );
}

pub(crate) fn paint_deep_tube_vents(p: &egui::Painter, ctx: &MotifContext<'_>) {
    // 5 vents right-aligned across `right - 88 .. right - 16` in header.
    draw_tube_vents(
        p,
        ctx,
        deep_deck(ctx),
        Pos2::new(ctx.rect.right() - 52.0, ctx.rect.top() + 11.0),
        14.0,
        Vec2::new(9.0, 3.0),
        0.45,
    );
}

pub(crate) fn draw_aluminum_curve(
    p: &egui::Painter,
    ctx: &MotifContext<'_>,
    deck: Rect,
    cy: f32,
    bump_h: f32,
    curve_alpha: f32,
    border_alpha: f32,
) {
    p.rect_filled(deck, 4.0, ctx.zone_b);
    p.rect_stroke(
        deck,
        4.0,
        Stroke::new(1.0_f32, ctx.trim.gamma_multiply(border_alpha)),
        egui::StrokeKind::Inside,
    );
    let span = (deck.width() - 28.0).max(24.0);
    let curve: Vec<Pos2> = (0..=16)
        .map(|i| {
            let t = i as f32 / 16.0;
            let bump = (t * std::f32::consts::PI).sin() * bump_h;
            Pos2::new(deck.left() + 14.0 + t * span, cy - bump)
        })
        .collect();
    p.add(egui::Shape::line(
        curve,
        Stroke::new(1.2_f32, ctx.trim.gamma_multiply(curve_alpha)),
    ));
}

pub(crate) fn paint_aluminum_curve(p: &egui::Painter, ctx: &MotifContext<'_>) {
    draw_aluminum_curve(
        p,
        ctx,
        master_deck(ctx, 4.0),
        ctx.rect.top() + HEADER + 15.0,
        3.5,
        0.55,
        0.5,
    );
}

pub(crate) fn paint_deep_aluminum_curve(p: &egui::Painter, ctx: &MotifContext<'_>) {
    let deck = deep_deck(ctx);
    // The curve runs in the free band under the dials, never through them.
    // Without such a band the deck keeps its brushed plate and no curve.
    let lowest = ctx.cells.iter().map(|cell| cell.bottom()).reduce(f32::max);
    let (cy, curve_alpha) = match lowest {
        None => (deck.top() + 18.0, 0.24),
        Some(bottom) if deck.bottom() - bottom >= 20.0 => {
            ((bottom + deck.bottom()) / 2.0 + 3.0, 0.24)
        }
        Some(_) => (deck.top(), 0.0),
    };
    draw_aluminum_curve(p, ctx, deck, cy, 6.0, curve_alpha, 0.40);
}

pub(crate) fn amber_meter_bezel(p: &egui::Painter, meter_bezel: Rect, on: bool) {
    let amber = if on {
        Color32::from_rgb(76, 56, 22)
    } else {
        Color32::from_rgb(28, 30, 32)
    };
    p.rect_filled(meter_bezel, 3.0, amber);
    p.rect_stroke(
        meter_bezel,
        3.0,
        Stroke::new(1.0_f32, roles().ink),
        egui::StrokeKind::Inside,
    );
}

pub(crate) fn paint_rack_meter_deck(p: &egui::Painter, ctx: &MotifContext<'_>) {
    let (rect, inner) = (ctx.rect, ctx.inner);
    let split_y = rect.top() + HEADER + 26.0;
    let deck = Rect::from_min_max(
        Pos2::new(inner.left() + 2.0, split_y),
        Pos2::new(inner.right() - 2.0, rect.top() + FOOTER_TOP - 4.0),
    );
    p.rect_filled(deck, 4.0, ctx.zone_b);
    p.line_segment(
        [
            Pos2::new(inner.left() + 3.0, split_y),
            Pos2::new(inner.right() - 3.0, split_y),
        ],
        Stroke::new(1.2_f32, ctx.trim.gamma_multiply(0.7)),
    );
    let meter_bezel = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.top() + HEADER + 15.0),
        Vec2::new((rect.width() - 36.0).max(40.0), 15.0),
    );
    amber_meter_bezel(p, meter_bezel, ctx.on);
}

pub(crate) fn paint_deep_rack_meter_deck(p: &egui::Painter, ctx: &MotifContext<'_>) {
    let deck = deep_deck(ctx);
    p.rect_filled(deck, 4.0, ctx.zone_b);
    p.rect_stroke(
        deck,
        4.0,
        Stroke::new(1.0_f32, ctx.trim.gamma_multiply(0.42)),
        egui::StrokeKind::Inside,
    );
}

pub(crate) fn draw_radial_sunburst(
    p: &egui::Painter,
    ctx: &MotifContext<'_>,
    deck: Rect,
    center: Pos2,
    radius: f32,
    style: (u8, f32, f32),
) {
    let (halo_alpha, ray_alpha, border_alpha) = style;
    let halo =
        Color32::from_rgba_unmultiplied(ctx.zone_b.r(), ctx.zone_b.g(), ctx.zone_b.b(), halo_alpha);
    p.circle_filled(center, radius, halo);
    for ray in 0..16 {
        let dir = Vec2::angled((ray as f32 * 22.5).to_radians());
        p.line_segment(
            [
                center + dir * (radius * 0.54),
                center + dir * (radius + 2.0),
            ],
            Stroke::new(1.0_f32, ctx.trim.gamma_multiply(ray_alpha)),
        );
    }
    p.rect_stroke(
        deck,
        4.0,
        Stroke::new(1.0_f32, ctx.trim.gamma_multiply(border_alpha)),
        egui::StrokeKind::Inside,
    );
}

pub(crate) fn paint_radial_sunburst(p: &egui::Painter, ctx: &MotifContext<'_>) {
    draw_radial_sunburst(
        p,
        ctx,
        master_deck(ctx, 4.0),
        Pos2::new(ctx.rect.center().x, ctx.rect.top() + 94.0),
        44.0,
        (if ctx.on { 150 } else { 90 }, 0.24, 0.45),
    );
}

pub(crate) fn paint_deep_radial_sunburst(p: &egui::Painter, ctx: &MotifContext<'_>) {
    let deck = deep_deck(ctx);
    // The burst rings the dials' knob row, clear of the value and the label.
    let (center, radius) = if ctx.cells.is_empty() {
        (deck.center(), (deck.height() * 0.42).clamp(36.0, 68.0))
    } else {
        let sum = ctx
            .cells
            .iter()
            .fold(Vec2::ZERO, |sum, cell| sum + knob_center(*cell).to_vec2());
        (
            (sum / ctx.cells.len() as f32).to_pos2(),
            DEEP_CELL_KNOB + 20.0,
        )
    };
    draw_radial_sunburst(
        p,
        ctx,
        deck,
        center,
        radius,
        (if ctx.on { 110 } else { 70 }, 0.22, 0.38),
    );
}
