use super::surfaces::{cap_colors, varied};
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
            let mix = |a: u8, b: u8| (a as f32 * alpha + b as f32 * (1.0 - alpha)).round() as u8;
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
                    .layout_no_wrap(text.into(), egui::FontId::new(13.0, family), Color32::WHITE)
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
