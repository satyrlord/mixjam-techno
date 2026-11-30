use super::super::controls::{self, ButtonRole, HeaderIcon, contrast};
use super::super::mixer::{Look, bus_solo, bus_switches};
use super::super::theme::{self, HARDWARE_KEY_INK, HARDWARE_LEGEND, HARDWARE_LIT, with_hardware};
use super::key::{self, DEFAULT_RADIUS, Key, Lit};
use super::panel;
use super::raster::{render, render_ui};
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Vec2};
use mixjam_techno::application::fx::FxBus;

const PANEL: Color32 = Color32::from_rgb(47, 50, 54);
const ROOM: Color32 = Color32::from_rgb(18, 20, 23);

fn luminance(color: Color32) -> f32 {
    let [red, green, blue, _] = color.to_array().map(f32::from);
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

fn at(image: &egui::ColorImage, point: Pos2) -> Color32 {
    image.pixels[point.y as usize * image.width() + point.x as usize]
}

fn mean_luminance(image: &egui::ColorImage, rect: Rect) -> f32 {
    let mut total = 0.0_f32;
    let mut count = 0usize;
    for y in (rect.top().ceil() as usize)..(rect.bottom().floor() as usize) {
        for x in (rect.left().ceil() as usize)..(rect.right().floor() as usize) {
            total += luminance(image.pixels[y * image.width() + x]);
            count += 1;
        }
    }
    total / count.max(1) as f32
}

fn key_spec(rect: Rect, lit: Option<Lit>, hovered: bool, pressed: bool, enabled: bool) -> Key {
    Key {
        rect,
        radius: DEFAULT_RADIUS,
        lit,
        hovered,
        pressed,
        focused: false,
        enabled,
        id: egui::Id::new("key-test"),
    }
}

#[test]
fn a_lit_key_differs_from_an_unlit_key_without_color() {
    let rect = Rect::from_min_size(Pos2::new(24.0, 24.0), Vec2::new(58.0, 20.0));
    let interior = rect.shrink(3.0);
    for enabled in [true, false] {
        let unlit = render([106, 68], PANEL, |painter| {
            key::paint(painter, &key_spec(rect, None, false, false, enabled));
        });
        let unlit_luma = mean_luminance(&unlit, interior);
        for lit in [Lit::Lime, Lit::Amber, Lit::Coral] {
            let lit_img = render([106, 68], PANEL, |painter| {
                key::paint(painter, &key_spec(rect, Some(lit), false, false, enabled));
            });
            let lit_luma = mean_luminance(&lit_img, interior);
            let min_gap = if enabled { 80.0 } else { 50.0 };
            assert!(
                lit_luma > unlit_luma + min_gap,
                "enabled={enabled} {lit:?}: lit {lit_luma:.1} vs unlit {unlit_luma:.1}"
            );
            if enabled {
                let halo_at = Pos2::new(rect.right() + 4.0, rect.center().y);
                assert!(
                    luminance(at(&lit_img, halo_at)) > luminance(at(&unlit, halo_at)) + 4.0,
                    "{lit:?}: halo must lift panel outside the cut-out"
                );
            }
        }
    }

    let led_center = Pos2::new(20.0, 20.0);
    let off_led = render([40, 40], PANEL, |painter| {
        key::led(painter, led_center, 2.6, Lit::Lime, false);
    });
    let off_luma = luminance(at(&off_led, led_center));
    for color in [Lit::Lime, Lit::Amber, Lit::Coral] {
        let on_led = render([40, 40], PANEL, |painter| {
            key::led(painter, led_center, 2.6, color, true);
        });
        let on_luma = luminance(at(&on_led, led_center));
        assert!(
            on_luma > off_luma + 100.0,
            "{color:?} LED: on {on_luma:.1} vs off {off_luma:.1}"
        );
    }
}

#[test]
fn key_ink_keeps_its_contrast_in_every_state() {
    let rect = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(60.0, 22.0));
    let states = [
        ("resting", false, false, true),
        ("hovered", true, false, true),
        ("pressed", false, true, true),
        ("disabled", false, false, false),
    ];
    for lit in [None, Some(Lit::Lime), Some(Lit::Amber), Some(Lit::Coral)] {
        for (state_name, hovered, pressed, enabled) in states {
            let mut painted = None;
            let image = render([100, 62], PANEL, |painter| {
                painted = Some(key::paint(
                    painter,
                    &key_spec(rect, lit, hovered, pressed, enabled),
                ));
            });
            let painted = painted.expect("key painted");
            if lit.is_some() {
                assert_eq!(painted.ink, HARDWARE_KEY_INK);
            }
            let safe = painted.face.shrink(2.0);
            for y in (safe.top().ceil() as usize)..(safe.bottom().floor() as usize) {
                for x in (safe.left().ceil() as usize)..(safe.right().floor() as usize) {
                    let pixel = image.pixels[y * image.width() + x];
                    let ratio = contrast(painted.ink, pixel);
                    assert!(
                        ratio >= 4.5,
                        "lit={lit:?} {state_name} at ({x},{y}) {pixel:?}: {ratio:.2}:1"
                    );
                }
            }
        }
    }

    let mut rest_face = Rect::NOTHING;
    let rest_img = render([100, 62], PANEL, |painter| {
        rest_face = key::paint(painter, &key_spec(rect, None, false, false, true)).face;
    });
    let mut press_face = Rect::NOTHING;
    let press_img = render([100, 62], PANEL, |painter| {
        press_face = key::paint(painter, &key_spec(rect, None, false, true, true)).face;
    });
    let hover_img = render([100, 62], PANEL, |painter| {
        key::paint(painter, &key_spec(rect, None, true, false, true));
    });
    assert_eq!(press_face.top(), rest_face.top() + 1.0);
    let top_row = Rect::from_min_size(
        Pos2::new(press_face.left() + 4.0, press_face.top()),
        Vec2::new(press_face.width() - 8.0, 1.0),
    );
    let rest_top = Rect::from_min_size(
        Pos2::new(rest_face.left() + 4.0, rest_face.top()),
        Vec2::new(rest_face.width() - 8.0, 1.0),
    );
    assert!(mean_luminance(&press_img, top_row) < mean_luminance(&rest_img, rest_top));
    assert!(
        mean_luminance(&hover_img, rest_face.shrink(3.0))
            > mean_luminance(&rest_img, rest_face.shrink(3.0))
    );
}

fn focus_ring_has_lit_color(lit: Option<Lit>, focused: bool) -> bool {
    let rect = Rect::from_min_size(Pos2::new(24.0, 24.0), Vec2::new(54.0, 20.0));
    let image = render([102, 68], PANEL, |painter| {
        key::paint(
            painter,
            &Key {
                focused,
                ..key_spec(rect, lit, false, false, true)
            },
        );
    });
    let ring_point = Pos2::new(rect.center().x, rect.top() - 2.5);
    at(&image, ring_point) == HARDWARE_LIT
}

#[derive(Debug, PartialEq)]
struct AccessKitState {
    nodes: Vec<(String, egui::accesskit::Role, Option<bool>)>,
    toggle: bool,
    solo: bool,
}

fn collect_accesskit_state(hardware: bool) -> AccessKitState {
    let ctx = egui::Context::default();
    theme::adopt(&ctx, theme::Theme::Studio);
    ctx.enable_accesskit();
    let toggle_rect = Rect::from_min_size(Pos2::new(10.0, 44.0), Vec2::new(60.0, 20.0));
    let click_target = toggle_rect.center();
    let mut toggle_val = false;
    let mut bat_val = true;
    let mut strip_val = 12_u8;
    let mut fx_bus = FxBus::default();
    let mut solo = false;
    let mut run_frame = |events: Vec<egui::Event>| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 300.0))),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let mut paint_all = |ui: &mut egui::Ui| {
                        controls::button_at(
                            ui,
                            Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(64.0, 22.0)),
                            "reset",
                            "Reset",
                            ButtonRole::Secondary,
                            true,
                        );
                        controls::toggle_at(ui, toggle_rect, "eq-toggle", "EQ", &mut toggle_val);
                        controls::instrument::bat_toggle(
                            ui,
                            Rect::from_min_size(Pos2::new(10.0, 76.0), Vec2::new(72.0, 20.0)),
                            "Drive power",
                            "Power",
                            &mut bat_val,
                            "Enable drive.",
                            false,
                        );
                        controls::instrument::key_strip(
                            ui,
                            controls::instrument::KeyStrip {
                                rect: Rect::from_min_size(
                                    Pos2::new(10.0, 108.0),
                                    Vec2::new(124.0, 20.0),
                                ),
                                vertical: false,
                                name: "Cut slope",
                                accent: HARDWARE_LIT,
                            },
                            &mut strip_val,
                            &[(12, "12 dB", "12 dB slope"), (24, "24 dB", "24 dB slope")],
                        );
                        bus_switches(
                            ui,
                            [
                                Rect::from_min_size(Pos2::new(10.0, 140.0), Vec2::new(38.0, 20.0)),
                                Rect::from_min_size(Pos2::new(54.0, 140.0), Vec2::new(38.0, 20.0)),
                            ],
                            Look::Quiet,
                            "FX 1",
                            &mut fx_bus,
                        );
                        bus_solo(
                            ui,
                            Rect::from_min_size(Pos2::new(98.0, 140.0), Vec2::new(22.0, 20.0)),
                            "FX 1",
                            &mut solo,
                        );
                    };
                    if hardware {
                        with_hardware(|| paint_all(ui));
                    } else {
                        paint_all(ui);
                    }
                });
            },
        )
    };
    let first = run_frame(vec![]);
    let update = first.platform_output.accesskit_update.expect("accesskit");
    let mut nodes: Vec<_> = update
        .nodes
        .iter()
        .filter_map(|(_, node)| {
            let label = node.label()?.to_owned();
            let toggled = node
                .toggled()
                .map(|state| matches!(state, egui::accesskit::Toggled::True));
            Some((label, node.role(), toggled))
        })
        .collect();
    nodes.sort_by(|a, b| a.0.cmp(&b.0));

    run_frame(vec![
        egui::Event::PointerMoved(click_target),
        egui::Event::PointerButton {
            pos: click_target,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
        egui::Event::PointerButton {
            pos: click_target,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        },
    ]);
    AccessKitState {
        nodes,
        toggle: toggle_val,
        solo,
    }
}

#[test]
fn a_focused_key_shows_its_ring() {
    for lit in [None, Some(Lit::Lime)] {
        assert!(focus_ring_has_lit_color(lit, true), "focused {lit:?}");
        assert!(!focus_ring_has_lit_color(lit, false), "unfocused {lit:?}");
    }
    let flat = collect_accesskit_state(false);
    let hw = collect_accesskit_state(true);
    assert_eq!(hw.nodes, flat.nodes);
    assert!(hw.toggle && flat.toggle);
    assert!(!hw.solo && !flat.solo);
}

#[test]
#[ignore = "writes an image to look at"]
fn key_sheet() {
    let panel_rect = Rect::from_min_size(Pos2::new(20.0, 18.0), Vec2::new(460.0, 260.0));
    let image = render_ui([500, 296], ROOM, |ui| {
        with_hardware(|| {
            let painter = ui.painter().clone();
            controls::panel(ui, panel_rect);
            let unlit_states = [
                ("REST", false, false, false, true),
                ("HOVER", true, false, false, true),
                ("PRESS", false, true, false, true),
                ("FOCUS", false, false, true, true),
                ("OFF", false, false, false, false),
            ];
            for (col, (name, hovered, pressed, focused, enabled)) in
                unlit_states.into_iter().enumerate()
            {
                let r = Rect::from_min_size(
                    Pos2::new(44.0 + col as f32 * 82.0, 38.0),
                    Vec2::new(66.0, 20.0),
                );
                let painted = key::paint(
                    &painter,
                    &Key {
                        rect: r,
                        radius: DEFAULT_RADIUS,
                        lit: None,
                        hovered,
                        pressed,
                        focused,
                        enabled,
                        id: egui::Id::new(("u", col)),
                    },
                );
                key::label(ui, painted.face, name, 12.0, painted.ink);
            }
            for (col, (name, lit, hovered, pressed, enabled)) in [
                ("EQ", Lit::Lime, false, false, true),
                ("HOVER", Lit::Lime, true, false, true),
                ("DRIVE", Lit::Amber, false, false, true),
                ("REC", Lit::Coral, false, true, true),
                ("DIM", Lit::Lime, false, false, false),
            ]
            .into_iter()
            .enumerate()
            {
                let r = Rect::from_min_size(
                    Pos2::new(44.0 + col as f32 * 82.0, 82.0),
                    Vec2::new(66.0, 20.0),
                );
                let painted = key::paint(
                    &painter,
                    &Key {
                        rect: r,
                        radius: DEFAULT_RADIUS,
                        lit: Some(lit),
                        hovered,
                        pressed,
                        focused: false,
                        enabled,
                        id: egui::Id::new(("l", col)),
                    },
                );
                key::label(ui, painted.face, name, 12.0, painted.ink);
            }
            let mut slope = 12_u8;
            controls::instrument::key_strip(
                ui,
                controls::instrument::KeyStrip {
                    rect: Rect::from_min_size(Pos2::new(44.0, 132.0), Vec2::new(124.0, 21.0)),
                    vertical: false,
                    name: "Cut slope",
                    accent: HARDWARE_LIT,
                },
                &mut slope,
                &[(12, "12 dB", "12 dB"), (24, "24 dB", "24 dB")],
            );
            let mut power_on = true;
            let mut power_off = false;
            controls::instrument::bat_toggle(
                ui,
                Rect::from_min_size(Pos2::new(186.0, 132.0), Vec2::new(54.0, 20.0)),
                "Power on",
                "Power",
                &mut power_on,
                "On",
                false,
            );
            controls::instrument::bat_toggle(
                ui,
                Rect::from_min_size(Pos2::new(264.0, 132.0), Vec2::new(54.0, 20.0)),
                "Power off",
                "Power",
                &mut power_off,
                "Off",
                false,
            );
            for (idx, icon) in [
                HeaderIcon::Collapse,
                HeaderIcon::Expand,
                HeaderIcon::Help,
                HeaderIcon::Close,
            ]
            .into_iter()
            .enumerate()
            {
                let r = Rect::from_min_size(
                    Pos2::new(342.0 + idx as f32 * 30.0, 130.0),
                    Vec2::new(26.0, 24.0),
                );
                controls::header_button(ui, r, &format!("hdr-{idx}"), "hdr", icon);
            }
            for (idx, (name, color, on)) in [
                ("EQ", Lit::Lime, true),
                ("DRIVE", Lit::Lime, true),
                ("COMP", Lit::Amber, true),
                ("WIDTH", Lit::Lime, false),
                ("FILTER", Lit::Coral, true),
                ("DUCK", Lit::Lime, true),
            ]
            .into_iter()
            .enumerate()
            {
                let x = 52.0 + idx as f32 * 66.0;
                key::led(&painter, Pos2::new(x, 198.0), 2.6, color, on);
                panel::print(
                    &painter,
                    Pos2::new(x + 8.0, 198.0),
                    Align2::LEFT_CENTER,
                    name,
                    HARDWARE_LEGEND,
                );
            }
        });
    });
    let path = std::env::var_os("MIXJAM_KEY_SHEET")
        .map_or_else(|| std::env::temp_dir().join("key-sheet.bmp"), Into::into);
    super::super::write_bmp(&path, &image).expect("the sheet is written");
    eprintln!("key sheet: {}", path.display());
}
