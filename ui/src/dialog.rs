//! The shared tool chassis, in the current theme, and window lifecycle for every in-app surface.
use super::*;

const HEADER: f32 = 44.0;
const MIN_SIZE: Vec2 = Vec2::new(300.0, 160.0);

#[derive(Clone, Copy)]
struct Geometry {
    position: Pos2,
    size: Vec2,
}

pub(super) fn is_collapsed(ctx: &egui::Context, identity: &str) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::new(("hardware-collapsed", identity))))
        .unwrap_or(false)
}
pub(super) fn expand(ctx: &egui::Context, identity: &str) {
    set_collapsed(ctx, identity, false);
}
/// The user resized the window, so it no longer follows its content.
pub(super) fn user_resized(ctx: &egui::Context, identity: &str) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::new(identity).with("hardware-resized")))
        .unwrap_or(false)
}
/// Where the window `identity` shows, or last showed.
pub(super) fn window_rect(ctx: &egui::Context, identity: &str) -> Option<Rect> {
    let geometry =
        ctx.data(|d| d.get_temp::<Geometry>(egui::Id::new(identity).with("hardware-geometry")))?;
    let height = if is_collapsed(ctx, identity) {
        HEADER
    } else {
        geometry.size.y
    };
    Some(Rect::from_min_size(
        geometry.position,
        Vec2::new(geometry.size.x, height),
    ))
}
/// Drop the place and the size of the window `identity`, so that it opens
/// at its default place again.
pub(super) fn forget_geometry(ctx: &egui::Context, identity: &str) {
    let id = egui::Id::new(identity);
    ctx.data_mut(|d| {
        d.remove::<Geometry>(id.with("hardware-geometry"));
        d.remove::<bool>(id.with("hardware-resized"));
    });
}
/// Give the window `to` the place, size, and collapse state of the window
/// `from`, for a window that changes its title while it stays open.
pub(super) fn carry_geometry(ctx: &egui::Context, from: &str, to: &str) {
    let (old, new) = (egui::Id::new(from), egui::Id::new(to));
    let collapsed = is_collapsed(ctx, from);
    ctx.data_mut(|d| {
        if let Some(geometry) = d.get_temp::<Geometry>(old.with("hardware-geometry")) {
            d.insert_temp(new.with("hardware-geometry"), geometry);
        }
        if let Some(resized) = d.get_temp::<bool>(old.with("hardware-resized")) {
            d.insert_temp(new.with("hardware-resized"), resized);
        }
        if let Some(fitted) = d.get_temp::<f32>(old.with("hardware-fitted")) {
            d.insert_temp(new.with("hardware-fitted"), fitted);
        }
    });
    set_collapsed(ctx, to, collapsed);
}
/// A window of `size` beside `anchor`: at its right or left when there is
/// room, else above or below it, made shorter to fit when needed.
fn beside(anchor: Rect, size: Vec2, viewport: Rect, min_height: f32) -> Geometry {
    const GAP: f32 = 8.0;
    let top = anchor.top().clamp(
        viewport.top(),
        (viewport.bottom() - size.y).max(viewport.top()),
    );
    if viewport.right() - anchor.right() - GAP >= size.x {
        return Geometry {
            position: Pos2::new(anchor.right() + GAP, top),
            size,
        };
    }
    if anchor.left() - viewport.left() - GAP >= size.x {
        return Geometry {
            position: Pos2::new(anchor.left() - GAP - size.x, top),
            size,
        };
    }
    let left = (anchor.right() - size.x).clamp(
        viewport.left(),
        (viewport.right() - size.x).max(viewport.left()),
    );
    let above = anchor.top() - viewport.top() - GAP;
    let below = viewport.bottom() - anchor.bottom() - GAP;
    if above >= below && above >= min_height {
        let height = size.y.min(above);
        return Geometry {
            position: Pos2::new(left, anchor.top() - GAP - height),
            size: Vec2::new(size.x, height),
        };
    }
    if below >= min_height {
        return Geometry {
            position: Pos2::new(left, anchor.bottom() + GAP),
            size: Vec2::new(size.x, size.y.min(below)),
        };
    }
    Geometry {
        position: viewport.center() - size / 2.0,
        size,
    }
}
pub(super) fn top_window(ctx: &egui::Context, identity: &str) -> bool {
    shell_on_top(
        ctx,
        egui::LayerId::new(egui::Order::Middle, egui::Id::new(identity)),
        false,
    )
}
pub(super) fn set_collapsed(ctx: &egui::Context, identity: &str, value: bool) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(("hardware-collapsed", identity)), value));
    if value && let Some(id) = ctx.memory(|m| m.focused()) {
        ctx.memory_mut(|m| m.surrender_focus(id));
    }
    ctx.request_repaint();
}

/// The type, spacing, and widget colours of painted hardware in `palette`.
pub(super) fn hardware_style(ui: &mut egui::Ui, palette: controls::Palette) {
    let s = ui.style_mut();
    s.text_styles
        .insert(egui::TextStyle::Body, FontId::proportional(13.0));
    s.text_styles
        .insert(egui::TextStyle::Button, FontId::proportional(13.0));
    s.text_styles
        .insert(egui::TextStyle::Small, FontId::proportional(11.0));
    s.text_styles.insert(
        egui::TextStyle::Heading,
        FontId::new(18.0, theme::heading_family()),
    );
    s.spacing.item_spacing = Vec2::new(10.0, 10.0);
    s.spacing.button_padding = Vec2::new(12.0, 6.0);
    s.spacing.interact_size.y = 28.0;
    s.wrap_mode = Some(egui::TextWrapMode::Wrap);
    // Components communicate disabled state with their face/indicator. Keep
    // labels readable instead of applying a second opacity fade to the text.
    s.visuals.disabled_alpha = 1.0;
    s.visuals.extreme_bg_color = roles().face;
    s.visuals.faint_bg_color = Color32::from_black_alpha(12);
    s.visuals.widgets.noninteractive.fg_stroke.color = roles().legend;
    s.visuals.widgets.noninteractive.bg_stroke.color = Color32::from_black_alpha(70);
    for w in [
        &mut s.visuals.widgets.inactive,
        &mut s.visuals.widgets.hovered,
        &mut s.visuals.widgets.active,
    ] {
        w.bg_fill = roles().face;
        w.weak_bg_fill = roles().face;
        w.bg_stroke = Stroke::new(1.0_f32, roles().widget_edge);
        w.fg_stroke = Stroke::new(1.0_f32, roles().legend);
        w.corner_radius = egui::CornerRadius::same(roles().corner(3.0) as u8);
    }
    s.visuals.widgets.hovered.bg_fill = roles().widget_hover;
    s.visuals.widgets.hovered.weak_bg_fill = s.visuals.widgets.hovered.bg_fill;
    s.visuals.widgets.active.bg_stroke.color = roles().tools[0].1;
    controls::apply_palette(ui, palette);
}

struct Shell<'a> {
    identity: &'a str,
    title: &'a str,
    size: Vec2,
    viewport: Rect,
    help: bool,
    close: bool,
    blocking: bool,
    palette: controls::Palette,
    inset_body: bool,
    /// Follow the height of the content until the user resizes the window.
    fit: bool,
    scroll: [bool; 2],
    /// The window takes the size of its content on every frame. It has no
    /// resize handles and no scroll bars, and it can extend past the
    /// viewport: only its header must stay in reach.
    fixed: bool,
    focus_controls: Option<fn(&Response)>,
    /// The window opens beside this rectangle, not at the centre.
    anchor: Option<Rect>,
    /// Opt this window into Studio's painted-hardware look.
    hardware: bool,
}
struct ShellResponse {
    help: bool,
    close: bool,
}

fn constrain(mut g: Geometry, viewport: Rect, collapsed: bool, min: Vec2) -> Geometry {
    g.size = g.size.max(min).min(viewport.size());
    place(g, viewport, collapsed)
}

/// Keep the window's top-left corner in `viewport`, and all of the window
/// when it fits.
fn place(mut g: Geometry, viewport: Rect, collapsed: bool) -> Geometry {
    let visible = Vec2::new(g.size.x, if collapsed { HEADER } else { g.size.y });
    g.position.x = g.position.x.clamp(
        viewport.left(),
        (viewport.right() - visible.x).max(viewport.left()),
    );
    g.position.y = g.position.y.clamp(
        viewport.top(),
        (viewport.bottom() - visible.y).max(viewport.top()),
    );
    g
}

/// One shell window on this frame: its spec, its memory id, and whether it
/// is collapsed.
struct Frame<'s, 'a> {
    ctx: &'s egui::Context,
    spec: &'s Shell<'a>,
    id: egui::Id,
    collapsed: bool,
}

impl Frame<'_, '_> {
    fn key(&self, name: &str) -> egui::Id {
        self.id.with(name)
    }
}

/// The layer of a shell window, and what it knew when the frame started.
struct ShellState {
    blocking: bool,
    layer: egui::LayerId,
    popup_open: bool,
    guarded: bool,
}

fn show_shell<R>(
    ctx: &egui::Context,
    spec: Shell<'_>,
    contents: impl FnOnce(&mut egui::Ui) -> R,
) -> ShellResponse {
    let frame = Frame {
        ctx,
        spec: &spec,
        id: egui::Id::new(spec.identity),
        collapsed: is_collapsed(ctx, spec.identity),
    };
    let mut min = shell_min(&frame);
    let mut geometry = shell_geometry(&frame, min);
    let state = shell_state(&frame);
    let mut backdrop_clicked = false;
    let mut buttons = ShellResponse {
        help: false,
        close: false,
    };
    let fixed_pos = geometry.position;
    egui::Area::new(frame.id)
        .kind(egui::UiKind::Window)
        .order(state.layer.order)
        .fixed_pos(fixed_pos)
        .movable(false)
        .sense(Sense::CLICK | Sense::DRAG)
        .fade_in(false)
        .show(ctx, |ui| {
            let area_ui = || {
                paint_shell_area(
                    ui,
                    &frame,
                    &state,
                    (&mut geometry, &mut min),
                    (&mut backdrop_clicked, &mut buttons),
                    contents,
                );
            };
            if spec.hardware {
                theme::with_hardware(area_ui);
            } else {
                area_ui();
            }
        });
    if shell_dismissed(&frame, &state, backdrop_clicked) {
        buttons.close = true;
    }
    if buttons.close {
        expand(ctx, spec.identity);
    }
    store_shell(&frame, geometry, min);
    buttons
}

/// Paint one frame inside the shell area, after any hardware scope is opened.
fn paint_shell_area<R>(
    ui: &mut egui::Ui,
    frame: &Frame,
    state: &ShellState,
    sizes: (&mut Geometry, &mut Vec2),
    out: (&mut bool, &mut ShellResponse),
    contents: impl FnOnce(&mut egui::Ui) -> R,
) {
    let (geometry, min) = sizes;
    let (backdrop_clicked, buttons) = out;
    hardware_style(ui, frame.spec.palette);
    *backdrop_clicked = state.blocking && backdrop(ui);
    let bounds = shell_frame(ui, frame, geometry.size);
    let header = Rect::from_min_size(bounds.min, Vec2::new(bounds.width(), HEADER));
    *buttons = shell_header(ui, frame, header, geometry);
    if !frame.collapsed {
        shell_body(ui, frame, bounds, (geometry, min), contents);
    }
}

/// The smallest size of the window on this frame. A window that follows its
/// content can be shorter than MIN_SIZE: its floor is the height that its
/// content last needed.
fn shell_min(frame: &Frame) -> Vec2 {
    let mut min = MIN_SIZE;
    if frame.spec.anchor.is_some() {
        // Help can use a short scrolling page above a tool in a compact
        // viewport. Keep the header, body margins, and 44 points of text.
        min.y = HEADER + 80.0;
    }
    if frame.spec.fit
        && let Some(fitted) = frame
            .ctx
            .data(|d| d.get_temp::<f32>(frame.key("hardware-fitted")))
    {
        min.y = fitted.min(MIN_SIZE.y);
    }
    min
}

/// Keep `g` in reach: a fixed window keeps the size of its content, another
/// window also fits its size to the viewport.
fn settle(frame: &Frame, g: Geometry, min: Vec2) -> Geometry {
    if frame.spec.fixed {
        place(g, frame.spec.viewport, frame.collapsed)
    } else {
        constrain(g, frame.spec.viewport, frame.collapsed, min)
    }
}

/// The stored geometry of the window, or where a new window opens.
fn shell_geometry(frame: &Frame, min: Vec2) -> Geometry {
    let spec = frame.spec;
    let mut geometry = frame
        .ctx
        .data(|d| d.get_temp::<Geometry>(frame.key("hardware-geometry")))
        .unwrap_or_else(|| {
            let size = spec.size.max(min).min(spec.viewport.size());
            match spec.anchor {
                Some(anchor) => beside(anchor, size, spec.viewport, min.y),
                None => Geometry {
                    position: spec.viewport.center() - size / 2.0,
                    size,
                },
            }
        });
    if spec.fixed {
        geometry.size = frame
            .ctx
            .data(|d| d.get_temp::<Vec2>(frame.key("hardware-measured")))
            .unwrap_or(spec.size);
    }
    settle(frame, geometry, min)
}

/// The window's layer, raised above the others while it blocks them.
fn shell_state(frame: &Frame) -> ShellState {
    let ctx = frame.ctx;
    let blocking = frame.spec.blocking && !frame.collapsed;
    let order = if frame.spec.blocking {
        egui::Order::Foreground
    } else {
        egui::Order::Middle
    };
    let layer = egui::LayerId::new(order, frame.id);
    if blocking {
        ctx.memory_mut(|m| m.set_modal_layer(layer));
        ctx.move_to_top(layer);
    }
    ShellState {
        blocking,
        layer,
        popup_open: egui::Popup::is_any_open(ctx),
        guarded: ctx
            .data(|d| d.get_temp::<bool>(frame.key("hardware-escape-guard")))
            .unwrap_or(false),
    }
}

/// Dim everything behind a blocking window. Returns whether the user clicked
/// the dimmed area.
fn backdrop(ui: &mut egui::Ui) -> bool {
    let rect = ui.ctx().content_rect();
    let mut backdrop = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("backdrop")
            .sense(Sense::CLICK | Sense::DRAG)
            .max_rect(rect),
    );
    backdrop.set_min_size(rect.size());
    backdrop
        .painter()
        .rect_filled(rect, 0.0, Color32::from_black_alpha(85));
    backdrop.response().clicked()
}

/// Name the window, take its space, and paint its shadow and panel. Returns
/// the window's bounds.
fn shell_frame(ui: &mut egui::Ui, frame: &Frame, size: Vec2) -> Rect {
    let spec = frame.spec;
    let display_title = title_text(spec.title);
    name_dialog(
        ui,
        if spec.blocking {
            spec.identity
        } else {
            &display_title
        },
    );
    let visible = Vec2::new(size.x, if frame.collapsed { HEADER } else { size.y });
    let (bounds, _) = ui.allocate_exact_size(visible, Sense::CLICK | Sense::DRAG);
    frame.ctx.accesskit_node_builder(ui.unique_id(), |node| {
        node.set_bounds(egui::accesskit::Rect {
            x0: bounds.left().into(),
            y0: bounds.top().into(),
            x1: bounds.right().into(),
            y1: bounds.bottom().into(),
        })
    });
    ui.set_clip_rect(spec.viewport);
    let (shadow_radius, shadow) = if theme::hardware() {
        (
            hardware::panel::PANEL_RADIUS as u8,
            egui::epaint::Shadow {
                offset: [7, 12],
                blur: 14,
                spread: 0,
                color: Color32::from_black_alpha(191),
            },
        )
    } else {
        (
            roles().corner(9.0) as u8,
            egui::epaint::Shadow {
                offset: [0, 5],
                blur: 12,
                spread: 0,
                color: Color32::from_black_alpha(85),
            },
        )
    };
    ui.painter()
        .add(shadow.as_shape(bounds, egui::CornerRadius::same(shadow_radius)));
    controls::panel(ui, bounds);
    bounds
}

/// A header key's square, `from_right` points from the header's right edge
/// to its centre.
pub(super) struct Window<'a> {
    title: &'a str,
    open: Option<&'a mut bool>,
    help: Option<&'a mut bool>,
    size: Vec2,
    max_height: f32,
    viewport: Option<Rect>,
    scroll: [bool; 2],
    fit: bool,
    fixed: bool,
    focus_controls: Option<fn(&Response)>,
    palette: controls::Palette,
    anchor: Option<Rect>,
    hardware: bool,
    inset_body: bool,
}
pub(super) fn window(title: &str) -> Window<'_> {
    Window {
        title,
        open: None,
        help: None,
        size: Vec2::new(460.0, 280.0),
        max_height: f32::INFINITY,
        viewport: None,
        scroll: [true; 2],
        fit: false,
        fixed: false,
        focus_controls: None,
        palette: controls::Palette::Utility,
        anchor: None,
        hardware: false,
        inset_body: true,
    }
}
impl<'a> Window<'a> {
    /// Use Studio's painted hardware panel and controls in this window.
    pub(super) fn hardware(mut self) -> Self {
        self.hardware = true;
        self
    }
    /// Match the common tool shell around a body of `size` without extra inset chrome.
    pub(super) fn tool_body(mut self, size: Vec2) -> Self {
        self.size = size + Vec2::new(24.0, HEADER + 24.0);
        self.inset_body = false;
        self
    }
    /// Show `?` in the header and set `requested` when the user clicks it.
    pub(super) fn help(mut self, requested: &'a mut bool) -> Self {
        self.help = Some(requested);
        self
    }
    /// The chassis palette: a tool's own, for its Help.
    pub(super) fn palette(mut self, palette: controls::Palette) -> Self {
        self.palette = palette;
        self
    }
    /// Open beside `rect` instead of at the centre, until moved.
    pub(super) fn anchor(mut self, rect: Option<Rect>) -> Self {
        self.anchor = rect;
        self
    }
    pub(super) fn focus_controls(mut self, register: fn(&Response)) -> Self {
        self.focus_controls = Some(register);
        self
    }
    /// Let a surface provide its own scrolling body and fixed action row.
    pub(super) fn scroll(mut self, enabled: bool) -> Self {
        self.scroll = [enabled; 2];
        self
    }

    pub(super) fn scroll_vertically(mut self) -> Self {
        self.scroll = [false, true];
        self
    }
    /// Follow the height of the content until the user resizes the window.
    pub(super) fn fit(mut self, enabled: bool) -> Self {
        self.fit = enabled;
        self
    }
    /// Take the size of the content on every frame, with no resize handles
    /// and no scroll bars. The window can extend past the screen.
    pub(super) fn fixed(mut self) -> Self {
        self.fixed = true;
        self
    }
    pub(super) fn open(mut self, open: &'a mut bool) -> Self {
        self.open = Some(open);
        self
    }
    pub(super) fn default_width(mut self, value: f32) -> Self {
        self.size.x = value;
        self
    }
    pub(super) fn default_height(mut self, value: f32) -> Self {
        self.size.y = value + HEADER + 24.0;
        self
    }
    pub(super) fn max_height(mut self, value: f32) -> Self {
        self.max_height = value;
        self
    }
    pub(super) fn constrain_to(mut self, value: Rect) -> Self {
        self.viewport = Some(value);
        self
    }
    pub(super) fn show<R>(self, ctx: &egui::Context, contents: impl FnOnce(&mut egui::Ui) -> R) {
        if self.open.as_deref() == Some(&false) {
            return;
        }
        let result = show_shell(
            ctx,
            Shell {
                identity: self.title,
                title: self.title,
                size: Vec2::new(self.size.x, self.size.y.min(self.max_height)),
                viewport: self
                    .viewport
                    .unwrap_or_else(|| ctx.content_rect().shrink(8.0)),
                help: self.help.is_some(),
                close: self.open.is_some(),
                blocking: false,
                palette: self.palette,
                inset_body: self.inset_body,
                fit: self.fit,
                scroll: self.scroll,
                fixed: self.fixed,
                focus_controls: self.focus_controls,
                anchor: self.anchor,
                hardware: self.hardware,
            },
            contents,
        );
        if result.help
            && let Some(requested) = self.help
        {
            *requested = true;
        }
        if result.close
            && let Some(open) = self.open
        {
            *open = false;
        }
    }
}
pub(super) struct ModalResponse {
    close: bool,
}
impl ModalResponse {
    pub(super) fn should_close(&self) -> bool {
        self.close
    }
}
pub(super) fn modal<R>(
    ctx: &egui::Context,
    identity: &str,
    title: &str,
    contents: impl FnOnce(&mut egui::Ui) -> R,
) -> ModalResponse {
    let size = match identity {
        "Sample conflicts" => Vec2::new(760.0, 520.0),
        "Choose path" => Vec2::new(700.0, 330.0),
        "Save your changes?" => Vec2::new(470.0, 160.0),
        "Recent files" => Vec2::new(560.0, 520.0),
        _ => Vec2::new(470.0, 190.0),
    };
    let result = show_shell(
        ctx,
        Shell {
            identity,
            title,
            size,
            viewport: ctx.content_rect().shrink(8.0),
            help: false,
            close: true,
            blocking: true,
            palette: controls::Palette::Utility,
            inset_body: true,
            fit: true,
            scroll: [true; 2],
            fixed: false,
            focus_controls: None,
            anchor: None,
            hardware: false,
        },
        contents,
    );
    ModalResponse {
        close: result.close,
    }
}

#[path = "dialog/chrome.rs"]
mod chrome;
use chrome::*;

#[cfg(test)]
#[path = "dialog/tests.rs"]
mod tests;
