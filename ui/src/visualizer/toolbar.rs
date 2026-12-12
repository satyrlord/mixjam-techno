//! The Visualizer's toolbar: one key in every theme's material, at one height,
//! for its actions, options, toggles, and choice boxes. A group of keys stays
//! on one row.

use super::super::hardware::{self, key::Lit};
use super::super::theme::{self, Material, roles};
use super::super::{controls, form, named};
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Response, Sense, Stroke, Vec2};

/// The height of every toolbar control.
pub(super) const KEY_HEIGHT: f32 = 26.0;
/// What a key's label leaves free on its left and right together.
const KEY_PADDING: f32 = 15.0;
const KEY_SPACING: f32 = 2.0;
const ROW_SPACING: f32 = 4.0;
const DIVIDER_WIDTH: f32 = 4.0;
/// The room of a choice key's chevron, beside its text.
const CHEVRON_ROOM: f32 = 16.0;
const MENU_HEIGHT: f32 = 380.0;
/// The rows of an open list, which the pointer needs room for.
const MENU_ROW: f32 = 26.0;

/// What a key shows about its state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mark {
    Off,
    /// A setting that is on: lit print over a lit foot. It stays quieter
    /// than the mode, because several settings are on at once.
    Set,
    /// The mode of the window, or something that runs: a lit key.
    On,
    /// A held or busy state that the user must not forget: a warning light.
    Alert,
}

impl Mark {
    pub(super) fn when(self, on: bool) -> Self {
        if on { self } else { Self::Off }
    }
}

/// What a key shows on its face.
enum Print<'a> {
    Text(&'a str),
    /// A chevron that points along this unit vector.
    Chevron(Vec2),
    /// The value of a choice box, with a chevron that points down.
    Choice(&'a str),
}

/// Show the toolbar in the theme's panel material.
pub(super) fn show(
    ctx: &egui::Context,
    id: &'static str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    const MARGIN: f32 = 8.0;
    theme::with_hardware(|| {
        egui::TopBottomPanel::top(id)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(roles().canvas)
                    .inner_margin(egui::Margin::same(MARGIN as i8)),
            )
            .show(ctx, |ui| {
                let bar = ui.max_rect().expand(MARGIN);
                paint_bar(ui, bar);
                ui.spacing_mut().item_spacing = Vec2::new(KEY_SPACING, ROW_SPACING);
                ui.spacing_mut().interact_size.y = KEY_HEIGHT;
                ui.horizontal_wrapped(add_contents);
            });
    });
}

fn paint_bar(ui: &egui::Ui, bar: Rect) {
    if theme::hardware() {
        hardware::panel::panel(ui.painter(), bar, 0.0);
        hardware::panel::groove_h(ui.painter(), bar.left()..=bar.right(), bar.bottom() - 1.5);
    } else {
        controls::rail_panel(ui, bar);
    }
}

/// Keep a group of keys on one row: start a new row when its `widths` do not
/// fit in this one, else set it off with a divider.
pub(super) fn group(ui: &mut egui::Ui, widths: &[f32]) {
    if ui.cursor().left() <= ui.max_rect().left() + 0.5 {
        return;
    }
    let keys = widths.iter().sum::<f32>() + KEY_SPACING * widths.len().saturating_sub(1) as f32;
    let divider = DIVIDER_WIDTH + KEY_SPACING;
    if divider + keys > ui.available_size_before_wrap().x {
        ui.end_row();
        return;
    }
    let (rect, _) = ui.allocate_exact_size(Vec2::new(DIVIDER_WIDTH, KEY_HEIGHT), Sense::hover());
    let (top, bottom) = (rect.top() + 4.0, rect.bottom() - 4.0);
    if theme::hardware() {
        hardware::panel::groove_v(ui.painter(), rect.center().x, top..=bottom);
        return;
    }
    let x = rect.center().x.floor() + 0.5;
    let dark = Stroke::new(1.0_f32, roles().ink.gamma_multiply(0.7));
    let light = Stroke::new(1.0_f32, Color32::from_white_alpha(45));
    ui.painter().vline(x, top..=bottom, dark);
    ui.painter().vline(x + 1.0, top..=bottom, light);
}

fn key_font() -> FontId {
    if theme::hardware() {
        FontId::new(11.0, theme::print_family())
    } else {
        FontId::proportional(12.0)
    }
}

/// The width of a key with `label`.
pub(super) fn key_width(ui: &egui::Ui, label: &str) -> f32 {
    let text = ui
        .painter()
        .layout_no_wrap(label.to_owned(), key_font(), Color32::WHITE);
    (text.size().x.ceil() + KEY_PADDING).max(KEY_HEIGHT)
}

/// The width of a choice box that shows `selected` and is at least `min` wide.
pub(super) fn choice_width(ui: &egui::Ui, selected: &str, min: f32) -> f32 {
    (key_width(ui, selected) + CHEVRON_ROOM).max(min)
}

fn place(ui: &mut egui::Ui, id: &str, width: f32) -> Response {
    let (_, rect) = ui.allocate_space(Vec2::new(width, KEY_HEIGHT));
    // An id of its own keeps the focus on a key that moves to another row.
    let id = egui::Id::new(("visualizer-toolbar", id));
    let response = ui.interact(rect, id, Sense::click());
    controls::reveal_focus(ui, &response);
    response
}

/// Paint the key of `response`, and return its face and the ink on it.
fn paint_key(ui: &egui::Ui, response: &Response, mark: Mark) -> (Rect, Color32) {
    if theme::hardware() {
        let lit = match mark {
            Mark::On => Some(Lit::Lime),
            Mark::Alert => Some(Lit::Amber),
            Mark::Set | Mark::Off => None,
        };
        let rect = response.rect.shrink(1.5);
        let painted = hardware::key::paint_control(ui.painter(), rect, response, lit);
        let ink = if mark == Mark::Set {
            theme::HARDWARE_LIT
        } else {
            painted.ink
        };
        return (painted.face, ink);
    }
    let light = match mark {
        Mark::On => Some(roles().accent),
        Mark::Alert => Some(roles().lamp_warn),
        Mark::Set | Mark::Off => None,
    };
    let face = controls::toolbar_key(ui, response, light);
    let ink = match mark {
        Mark::On | Mark::Alert => roles().on_light,
        Mark::Set => roles().accent,
        Mark::Off => roles().legend,
    };
    (face, ink)
}

fn paint_foot(ui: &egui::Ui, face: Rect, ink: Color32) {
    let inset = if roles().material == Material::Plastic {
        7.0
    } else {
        5.0
    };
    let foot = Rect::from_min_max(
        Pos2::new(face.left() + inset, face.bottom() - 4.0),
        Pos2::new(face.right() - inset, face.bottom() - 2.0),
    );
    ui.painter().rect_filled(foot, 1.0, ink);
}

fn paint_chevron(ui: &egui::Ui, at: Pos2, direction: Vec2, ink: Color32) {
    let tip = at + direction * 2.0;
    let back = tip - direction * 4.0;
    let side = direction.rot90() * 4.0;
    ui.painter().add(egui::Shape::line(
        vec![back - side, tip, back + side],
        Stroke::new(1.5_f32, ink),
    ));
}

fn paint(ui: &egui::Ui, response: &Response, print: &Print<'_>, mark: Mark) {
    if !ui.is_rect_visible(response.rect) {
        return;
    }
    let (face, ink) = paint_key(ui, response, mark);
    if mark == Mark::Set {
        paint_foot(ui, face, ink);
    }
    let text = match *print {
        Print::Chevron(direction) => {
            paint_chevron(ui, face.center(), direction, ink);
            return;
        }
        Print::Text(text) | Print::Choice(text) => text,
    };
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), key_font(), ink);
    let middle = face.center().y - galley.size().y / 2.0;
    let left = if matches!(print, Print::Choice(_)) {
        let chevron = Pos2::new(face.right() - 11.0, face.center().y);
        paint_chevron(ui, chevron, Vec2::DOWN, ink);
        face.left() + 7.0
    } else {
        face.center().x - galley.size().x / 2.0
    };
    ui.painter().galley(Pos2::new(left, middle), galley, ink);
}

/// An action. `id` keeps the key's focus when its label changes, and `width`
/// keeps the keys beside it in place.
pub(super) fn action(ui: &mut egui::Ui, id: &str, label: &str, width: f32, mark: Mark) -> Response {
    let response = place(ui, id, width);
    paint(ui, &response, &Print::Text(label), mark);
    named(&response, egui::WidgetType::Button, label);
    response
}

/// An action whose label never changes.
pub(super) fn button(ui: &mut egui::Ui, label: &str, mark: Mark) -> Response {
    let width = key_width(ui, label);
    action(ui, label, label, width, mark)
}

/// A square key with a chevron that points along `direction`.
pub(super) fn arrow(ui: &mut egui::Ui, name: &str, direction: Vec2) -> Response {
    let response = place(ui, name, KEY_HEIGHT);
    paint(ui, &response, &Print::Chevron(direction), Mark::Off);
    named(&response, egui::WidgetType::Button, name);
    response
}

/// One option of several, or a state that another part of the window owns.
/// `mark` shows it while it is selected.
pub(super) fn option(ui: &mut egui::Ui, label: &str, selected: bool, mark: Mark) -> Response {
    let width = key_width(ui, label);
    let response = place(ui, label, width);
    paint(ui, &response, &Print::Text(label), mark.when(selected));
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            response.enabled(),
            selected,
            label,
        )
    });
    response
        .ctx
        .accesskit_node_builder(response.id, |node| node.set_selected(selected));
    response
}

/// A setting that each press turns on or off.
pub(super) fn toggle(ui: &mut egui::Ui, label: &str, value: &mut bool) -> Response {
    let width = key_width(ui, label);
    let mut response = place(ui, label, width);
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    paint(ui, &response, &Print::Text(label), Mark::Set.when(*value));
    let value = *value;
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, response.enabled(), value, label)
    });
    response
}

/// A choice box named `name`. `menu` draws its open list, and learns whether
/// the list has just opened, so it can bring its current row into view.
pub(super) fn choice(
    ui: &mut egui::Ui,
    name: &str,
    selected: &str,
    width: f32,
    menu: impl FnOnce(&mut egui::Ui, bool),
) -> Response {
    let response = place(ui, name, width);
    paint(ui, &response, &Print::Choice(selected), Mark::Off);
    form::choice_named(&response, name, selected);
    let room = ui.ctx().content_rect().bottom() - response.rect.bottom() - 16.0;
    egui::Popup::menu(&response)
        .id(response.id.with("popup"))
        .width(response.rect.width())
        .style(egui::style::StyleModifier::default())
        .show(|ui| {
            let opened = just_opened(ui);
            theme::without_hardware(|| {
                ui.set_min_width(ui.available_width());
                // Room for the scroll bar, so it does not cover the rows.
                ui.spacing_mut().scroll.floating_allocated_width = 8.0;
                egui::ScrollArea::vertical()
                    .max_height(room.clamp(MENU_ROW * 3.0, MENU_HEIGHT))
                    .show(ui, |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        ui.spacing_mut().interact_size.y = MENU_ROW;
                        menu(ui, opened);
                    });
            });
        });
    response
}

/// Whether the list in `ui` opened in this pass or the one before: egui
/// measures a new list in its first pass and shows it in the next.
fn just_opened(ui: &egui::Ui) -> bool {
    let pass = ui.ctx().cumulative_pass_nr();
    ui.data_mut(|data| {
        let (first, last) = data.get_temp_mut_or(ui.id().with("shown"), (pass, pass));
        if pass > *last + 1 {
            *first = pass;
        }
        *last = pass;
        pass - *first <= 2
    })
}

/// A row of a choice's list. The current row comes into view as it opens.
pub(super) fn menu_row(ui: &mut egui::Ui, label: &str, current: bool, opened: bool) -> bool {
    let response = ui.selectable_label(current, label);
    if current && opened {
        ui.scroll_to_rect_animation(
            response.rect,
            Some(egui::Align::Center),
            egui::style::ScrollAnimation::none(),
        );
    }
    if response.clicked() {
        ui.close();
        return !current;
    }
    false
}

/// The heading of a part of a choice's list: smaller, dimmer print over a
/// rule, so it does not read as a row.
pub(super) fn menu_heading(ui: &mut egui::Ui, heading: &str, first: bool) {
    if !first {
        ui.add_space(4.0);
        ui.separator();
    }
    ui.add_space(2.0);
    ui.label(
        egui::RichText::new(heading)
            .font(FontId::new(11.0, theme::heading_family()))
            .color(roles().muted),
    );
}
