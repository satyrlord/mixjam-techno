use super::*;
use eframe::egui::{CornerRadius, Rect, Stroke, Vec2};

/// The segments in each corner of `rounded_outline`.
pub(crate) const OUTLINE_STEPS: usize = 6;
/// The number of points in `rounded_outline`.
pub(crate) const OUTLINE_POINTS: usize = 4 * (OUTLINE_STEPS + 1);

/// Points around a rounded rectangle, clockwise from its top edge, each with
/// its outward unit normal.
pub(crate) fn rounded_outline(rect: Rect, radius: f32) -> [(Pos2, Vec2); OUTLINE_POINTS] {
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
pub(crate) fn gradient(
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
pub(crate) fn feathered_fan(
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
pub(crate) const PLASTIC_LIGHT: f32 = 0.06;
pub(crate) const PLASTIC_SHADE: f32 = 0.10;
/// The white of the gloss band over a plastic surface's upper part.
pub(crate) const PLASTIC_GLOSS: u8 = 10;

/// Molded plastic: broad soft shading, a quiet highlight across the upper
/// part, and a restrained rim. The finish is the owner's softer gloss.
pub(crate) fn plastic(painter: &egui::Painter, rect: Rect, radius: f32, fill: Color32) {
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
pub(crate) fn surface(painter: &egui::Painter, rect: Rect, radius: f32, fill: Color32) {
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
pub(crate) fn arc(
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

pub(crate) fn contrast_pointer(fill: Color32, roles: &Roles) -> Color32 {
    let luma =
        0.2126 * f32::from(fill.r()) + 0.7152 * f32::from(fill.g()) + 0.0722 * f32::from(fill.b());
    if luma > 118.0 {
        roles.ink
    } else {
        roles.legend
    }
}

pub(crate) struct DialGeom {
    center: Pos2,
    radius: f32,
    start: f32,
    end: f32,
    pointer: Vec2,
    accent: Color32,
    on_light: bool,
}

pub(crate) fn flat_dial(painter: &egui::Painter, g: &DialGeom, roles: &Roles) {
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

pub(crate) fn plastic_dial(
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
pub(crate) struct DialFace {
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
pub(crate) fn dial(painter: &egui::Painter, face: &DialFace) {
    if hardware() {
        let knob = crate::hardware::knob::Knob {
            center: face.center,
            diameter: face.radius * 2.0,
            fraction: face.fraction,
            enabled: face.enabled,
            on_light: face.on_light,
            id: face.id,
            style: current_knob_style(),
        };
        crate::hardware::knob::paint(painter, &knob);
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
            let knob = crate::material::metal::knob(face.id);
            metal_dial(painter, center, radius, pointer, accent, roles, &knob);
        }
    }
}

pub(crate) fn metal_dial_skirt(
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
pub(crate) struct CapColors {
    pub(super) lo: Color32,
    pub(super) hi: Color32,
    pub(super) ptr: Color32,
    skirt_mark: Color32,
    /// The skirt's black.
    skirt: Color32,
}

/// The skirt of every Vintage knob before its own shift.
pub(crate) const METAL_SKIRT: Color32 = rgb(18, 20, 19);

pub(crate) fn metal_dial_cap(
    painter: &egui::Painter,
    center: Pos2,
    cap: f32,
    pointer: Vec2,
    colors: &CapColors,
    knob: &crate::material::metal::Knob,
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
    crate::material::metal::paint_wear(painter, center, cap, knob);
    painter.line_segment(
        [center + pointer * cap * 0.14, center + pointer * cap * 0.92],
        Stroke::new(2.3_f32, colors.ptr),
    );
}

/// The colors of a Vintage knob in `style`, before its own variation.
pub(crate) fn cap_colors(style: KnobStyle, accent: Color32, roles: &Roles) -> CapColors {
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
pub(crate) fn varied(colors: CapColors, knob: &crate::material::metal::Knob) -> CapColors {
    CapColors {
        lo: knob.cap(colors.lo),
        hi: knob.cap(colors.hi),
        skirt: knob.skirt(colors.skirt),
        ..colors
    }
}

/// Procedural fluted dark phenolic skirt + machined metal inner cap dial for
/// Vintage, varied for each knob.
pub(crate) fn metal_dial(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    pointer: Vec2,
    accent: Color32,
    roles: &Roles,
    knob: &crate::material::metal::Knob,
) {
    let cap = radius * 0.68;
    let colors = varied(cap_colors(current_knob_style(), accent, roles), knob);
    metal_dial_skirt(painter, center, radius, pointer, &colors, roles);
    metal_dial_cap(painter, center, cap, pointer, &colors, knob);
}
