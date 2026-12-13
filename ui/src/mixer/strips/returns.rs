//! FX return strips and their automation readouts.
use super::*;

/// The return strips of the four FX buses, at the strip scale and height.
pub(super) fn return_strips(
    ui: &mut egui::Ui,
    project: &Project,
    fx: &mut FxBuses,
    [scale, height]: [f32; 2],
    result: &mut Changes,
) {
    for (index, bus) in fx.buses.iter_mut().enumerate() {
        ui.scope_builder(
            egui::UiBuilder::new().id_salt(("mixer_return", index)),
            |ui| {
                let automated = !project.return_automation[index].is_empty();
                let (edited, open) = return_strip(ui, scale, height, index, bus, automated);
                result.fx |= edited;
                if open {
                    result.open = Some(index);
                }
            },
        );
    }
}

/// The return of one FX bus: its effect, return level, input and limiter
/// switches, and a button that opens it on the FX returns board. An
/// `automated` return has a return lane, which sets the level while the
/// song plays; its knob is ringed. Returns whether the bus changed and
/// whether Edit was pressed.
fn return_strip(
    ui: &mut egui::Ui,
    scale: f32,
    height: f32,
    index: usize,
    bus: &mut FxBus,
    automated: bool,
) -> (bool, bool) {
    let name = format!("FX {}", index + 1);
    let rect = strip_frame(ui, scale, height, true);
    let at = |x: f32, y: f32| rect.min + Vec2::new(x, y) * scale;
    let hardware = theme::hardware();
    if hardware {
        return_header_display(ui, rect, scale, &name, bus, automated);
    } else {
        text(ui, at(54.0, 14.0), &name, 13.0 * scale, roles().legend);
        text(
            ui,
            at(54.0, 31.0),
            bus.module.label(),
            11.0 * scale,
            roles().muted,
        );
    }
    let before = *bus;
    let mut level = bus.return_level;
    let dial_size = controls::DialSize::Large(44.0).diameter() * scale;
    send_knob(
        ui,
        Rect::from_center_size(at(54.0, 82.0), Vec2::splat(dial_size)),
        scale,
        &format!("{name} return level"),
        &mut level,
        automated,
    );
    bus.return_level = level;
    if hardware {
        paint_status_display(
            ui,
            rect,
            scale,
            125.0,
            &return_state(bus, automated),
            StatusTone::Normal,
        );
        panel_groove(ui, rect, 144.0, scale);
    } else {
        text(
            ui,
            at(54.0, 116.0),
            &return_state(bus, automated),
            11.0 * scale,
            roles().muted,
        );
    }
    let [y1, y2] = if hardware {
        [156.0, 186.0]
    } else {
        [136.0, 164.0]
    };
    bus_switches(
        ui,
        [
            Rect::from_min_size(at(14.0, y1), Vec2::new(80.0, 22.0) * scale),
            Rect::from_min_size(at(14.0, y2), Vec2::new(80.0, 22.0) * scale),
        ],
        Look::Strip(scale),
        &name,
        bus,
    );
    let footer_y = height / scale - if hardware { 31.0 } else { 28.0 };
    let edit = edit_button(
        ui,
        Rect::from_min_size(at(14.0, footer_y), Vec2::new(80.0, 24.0) * scale),
        scale,
        &name,
    );
    (*bus != before, edit)
}

fn return_header_display(
    ui: &mut egui::Ui,
    rect: Rect,
    scale: f32,
    name: &str,
    bus: &FxBus,
    automated: bool,
) {
    let at = |x: f32, y: f32| rect.min + Vec2::new(x, y) * scale;
    let display = open_strip_display(
        ui,
        rect,
        scale,
        name,
        13.0,
        11.0 * scale,
        theme::HARDWARE_LEGEND,
    );
    let level = if automated {
        "Auto".to_owned()
    } else {
        format!("{:.0}%", bus.return_level * 100.0)
    };
    ui.painter().text(
        at(95.0, 17.0),
        Align2::RIGHT_CENTER,
        &level,
        FontId::new(10.5 * scale, theme::value_family()),
        theme::HARDWARE_VALUE,
    );
    paint_display_subtitle(
        ui,
        rect,
        [scale, 9.0],
        theme::HARDWARE_LEGEND_DIM,
        bus.module.label(),
        None,
    );
    hardware::display::glass(ui, display, hardware::display::WELL_RADIUS * scale);
}

/// A return's state: "Return automated" while its lane sets the level, else
/// the level.
fn return_state(bus: &FxBus, automated: bool) -> String {
    if automated {
        "Return automated".to_string()
    } else {
        format!("Return {:.0}%", bus.return_level * 100.0)
    }
}
