use super::*;

pub(super) fn header_key(header: Rect, from_right: f32) -> Rect {
    Rect::from_center_size(
        Pos2::new(header.right() - from_right, header.center().y),
        Vec2::splat(28.0),
    )
}

/// The title bar: drag, collapse, the title, and the help and close keys.
pub(super) fn shell_header(
    ui: &mut egui::Ui,
    frame: &Frame,
    header: Rect,
    geometry: &mut Geometry,
) -> ShellResponse {
    drag_title(ui, frame, header, geometry);
    collapse_key(ui, frame, header);
    paint_title(ui, frame.spec.title, header, frame.spec.help);
    ShellResponse {
        help: frame.spec.help && help_key(ui, frame.spec.identity, header),
        close: frame.spec.close && close_key(ui, frame, header),
    }
}

pub(super) fn drag_title(ui: &mut egui::Ui, frame: &Frame, header: Rect, geometry: &mut Geometry) {
    let drag_rect = Rect::from_min_max(
        header.min + Vec2::new(44.0, 2.0),
        header.max - Vec2::new(84.0, 3.0),
    );
    let drag = ui.interact(drag_rect, frame.key("title-drag"), Sense::DRAG);
    if drag.dragged() && !drag.drag_started() {
        geometry.position += frame.ctx.input(|i| i.pointer.delta());
    }
}

pub(super) fn collapse_key(ui: &mut egui::Ui, frame: &Frame, header: Rect) {
    let left = Rect::from_center_size(
        Pos2::new(header.left() + 24.0, header.center().y),
        Vec2::splat(28.0),
    );
    let (verb, icon) = if frame.collapsed {
        ("Expand", controls::HeaderIcon::Expand)
    } else {
        ("Collapse", controls::HeaderIcon::Collapse)
    };
    let label = format!("{verb} {}", frame.spec.identity);
    let collapse = controls::header_button(ui, left, "collapse", &label, icon);
    if let Some(focus) = frame.spec.focus_controls {
        focus(&collapse);
    }
    if collapse.clicked() {
        set_collapsed(frame.ctx, frame.spec.identity, !frame.collapsed);
    }
}

pub(super) fn paint_title(ui: &mut egui::Ui, title: &str, header: Rect, has_help: bool) {
    let right_inset = if has_help { 88.0 } else { 48.0 };
    let title_rect = Rect::from_min_max(
        header.min + Vec2::new(48.0, 0.0),
        header.max - Vec2::new(right_inset, 0.0),
    );
    let (size, color, tracking) = if theme::hardware() {
        (17.0, Color32::from_rgb(228, 231, 231), 1.2)
    } else {
        (18.0, roles().legend, 0.0)
    };
    let mut job = egui::text::LayoutJob::simple_singleline(
        title_text(title),
        FontId::new(size, theme::heading_family()),
        color,
    );
    job.sections[0].format.line_height = Some(size * theme::HEADING_LINE);
    job.sections[0].format.extra_letter_spacing = tracking;
    job.wrap = egui::text::TextWrapping::truncate_at_width(title_rect.width().max(1.0));
    let galley = ui.painter().layout_job(job);
    let max_left = (title_rect.right() - galley.size().x).max(title_rect.left());
    let x = (header.center().x - galley.size().x / 2.0).clamp(title_rect.left(), max_left);
    ui.painter().with_clip_rect(title_rect).galley(
        Pos2::new(x, header.center().y - galley.size().y / 2.0),
        galley,
        color,
    );
}

pub(super) fn help_key(ui: &mut egui::Ui, identity: &str, header: Rect) -> bool {
    controls::header_button(
        ui,
        header_key(header, 61.0),
        "help",
        &format!("{identity} help"),
        controls::HeaderIcon::Help,
    )
    .clicked()
}

pub(super) fn close_key(ui: &mut egui::Ui, frame: &Frame, header: Rect) -> bool {
    let close_button = controls::header_button(
        ui,
        header_key(header, 24.0),
        "close",
        &format!("Close {}", frame.spec.identity),
        controls::HeaderIcon::Close,
    );
    if let Some(focus) = frame.spec.focus_controls {
        focus(&close_button);
    }
    close_button.clicked()
}

pub(super) fn paint_header_divider(painter: &egui::Painter, bounds: Rect, header_bottom: f32) {
    if theme::hardware() {
        hardware::panel::groove_h(
            painter,
            bounds.left() + 8.0..=bounds.right() - 8.0,
            header_bottom,
        );
    } else {
        painter.line_segment(
            [
                Pos2::new(bounds.left() + 10.0, header_bottom),
                Pos2::new(bounds.right() - 10.0, header_bottom),
            ],
            Stroke::new(1.0_f32, Color32::from_black_alpha(150)),
        );
    }
}

pub(super) fn body_bounds(ui: &egui::Ui, bounds: Rect, inset_body: bool) -> Rect {
    let body = Rect::from_min_max(
        bounds.min + Vec2::new(12.0, HEADER + 12.0),
        bounds.max - Vec2::splat(12.0),
    );
    if inset_body && !theme::hardware() {
        controls::inset(ui, body.expand(4.0));
    }
    // Text in a bay keeps clear of its edge.
    body.shrink(if inset_body { 6.0 } else { 0.0 })
}

/// The body under the header: the content, then the fitted height and the
/// resize handles. `sizes` holds the window's geometry and its smallest size.
pub(super) fn shell_body<R>(
    ui: &mut egui::Ui,
    frame: &Frame,
    bounds: Rect,
    sizes: (&mut Geometry, &mut Vec2),
    contents: impl FnOnce(&mut egui::Ui) -> R,
) {
    let (geometry, min) = sizes;
    let spec = frame.spec;
    let header_bottom = bounds.top() + HEADER;
    paint_header_divider(ui.painter(), bounds, header_bottom);
    let body = body_bounds(ui, bounds, spec.inset_body);
    let mut content = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("hardware-content")
            .max_rect(body),
    );
    content.set_clip_rect(body.intersect(spec.viewport));
    let chrome = bounds.size() - body.size();
    if spec.fixed {
        fixed_body(frame, &mut content, chrome, geometry, contents);
        return;
    }
    let scrolled = scrolled_body(&mut content, spec, contents);
    let resized_id = frame.key("hardware-resized");
    let resized = frame
        .ctx
        .data(|d| d.get_temp::<bool>(resized_id).unwrap_or(false));
    if spec.fit && !resized {
        fit_height(frame, &content, &scrolled, chrome.y, (geometry, min));
    }
    let before = geometry.size;
    resize_handles(ui, bounds, geometry, *min);
    if geometry.size != before {
        frame.ctx.data_mut(|d| d.insert_temp(resized_id, true));
    }
}

/// Draw the content of a fixed window, which takes the size of what its
/// content drew.
pub(super) fn fixed_body<R>(
    frame: &Frame,
    content: &mut egui::Ui,
    chrome: Vec2,
    geometry: &mut Geometry,
    contents: impl FnOnce(&mut egui::Ui) -> R,
) {
    contents(content);
    let measured = (content.min_rect().size() + chrome).round();
    if measured != geometry.size {
        geometry.size = measured;
        *geometry = place(*geometry, frame.spec.viewport, frame.collapsed);
        frame
            .ctx
            .data_mut(|d| d.insert_temp(frame.key("hardware-measured"), measured));
        frame.ctx.request_repaint();
    }
}

/// Draw the content in a scroll area. Solid bars show whenever the body
/// overflows; floating bars stay hidden until hovered. The handle takes the
/// cream text colour, because its default fill is the bay's own face. The
/// content keeps its own style.
pub(super) fn scrolled_body<R>(
    content: &mut egui::Ui,
    spec: &Shell,
    contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::scroll_area::ScrollAreaOutput<R> {
    let inherited = content.spacing().scroll;
    content.spacing_mut().scroll = egui::style::ScrollStyle {
        foreground_color: true,
        ..egui::style::ScrollStyle::solid()
    };
    let scrolled = egui::ScrollArea::new(spec.scroll)
        .id_salt("hardware-scroll")
        .auto_shrink([false, false])
        .min_scrolled_height(0.0)
        .show(content, |ui| {
            ui.spacing_mut().scroll = inherited;
            contents(ui)
        });
    view::name_scroll_area(content, "hardware-scroll", spec.title);
    scrolled
}

/// A short dialog has no empty bay below its last control.
pub(super) fn fit_height<R>(
    frame: &Frame,
    content: &egui::Ui,
    scrolled: &egui::scroll_area::ScrollAreaOutput<R>,
    chrome: f32,
    sizes: (&mut Geometry, &mut Vec2),
) {
    let (geometry, min) = sizes;
    let horizontal_bar =
        if frame.spec.scroll[0] && scrolled.content_size.x > scrolled.inner_rect.width() {
            content.spacing().scroll.allocated_width()
        } else {
            0.0
        };
    let fitted =
        (scrolled.content_size.y + chrome + horizontal_bar).min(frame.spec.viewport.height());
    geometry.size.y = fitted;
    min.y = fitted.min(MIN_SIZE.y);
    frame
        .ctx
        .data_mut(|d| d.insert_temp(frame.key("hardware-fitted"), fitted));
}

/// Whether the window is the top one of its kind.
pub(super) fn shell_on_top(ctx: &egui::Context, layer: egui::LayerId, blocking: bool) -> bool {
    ctx.memory(|m| {
        if blocking {
            m.top_modal_layer() == Some(layer)
        } else {
            m.top_modal_layer().is_none()
                && m.layer_ids()
                    .filter(|other| other.order == layer.order && m.areas().is_visible(other))
                    .last()
                    == Some(layer)
        }
    })
}

/// A popup that closed on this frame gives up the focus it held.
pub(super) fn release_popup_focus(ctx: &egui::Context, popup_open: bool) {
    if popup_open
        && !egui::Popup::is_any_open(ctx)
        && let Some(focused) = ctx.memory(|m| m.focused())
    {
        ctx.memory_mut(|m| m.surrender_focus(focused));
    }
}

/// Whether Escape closes the window: it must be the top window, and no popup
/// or text field may hold the key.
pub(super) fn escape_pressed(frame: &Frame, state: &ShellState, top: bool) -> bool {
    let spec = frame.spec;
    spec.close
        && !frame.collapsed
        && top
        && !state.popup_open
        && (spec.blocking || !state.guarded)
        && frame
            .ctx
            .input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
}

/// Whether Escape or a click on the backdrop closes the window.
pub(super) fn shell_dismissed(frame: &Frame, state: &ShellState, backdrop_clicked: bool) -> bool {
    let top = shell_on_top(frame.ctx, state.layer, state.blocking);
    release_popup_focus(frame.ctx, state.popup_open);
    let escaped = escape_pressed(frame, state, top);
    escaped || (state.blocking && backdrop_clicked && !state.popup_open)
}

/// Keep the window's geometry, and whether a text field held the keyboard.
pub(super) fn store_shell(frame: &Frame, geometry: Geometry, min: Vec2) {
    let ctx = frame.ctx;
    let wants_keyboard = ctx
        .memory(|m| m.focused())
        .is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some());
    let stored = settle(frame, geometry, min);
    ctx.data_mut(|d| {
        d.insert_temp(frame.key("hardware-geometry"), stored);
        d.insert_temp(frame.key("hardware-escape-guard"), wants_keyboard);
    });
}

pub(super) fn edge_range(lo: f32, hi: f32, edge: f32, dir: i32) -> std::ops::RangeInclusive<f32> {
    match dir {
        -1 => lo..=lo + edge,
        1 => hi - edge..=hi,
        _ => lo + edge..=hi - edge,
    }
}

pub(super) fn resize_cursor(h: i32, v: i32) -> egui::CursorIcon {
    if h == 0 {
        egui::CursorIcon::ResizeVertical
    } else if v == 0 {
        egui::CursorIcon::ResizeHorizontal
    } else if h == v {
        egui::CursorIcon::ResizeNwSe
    } else {
        egui::CursorIcon::ResizeNeSw
    }
}

pub(super) fn apply_resize_drag(
    ui: &egui::Ui,
    response: &Response,
    g: &mut Geometry,
    min: Vec2,
    dirs: (i32, i32),
) {
    let (h, v) = dirs;
    if !response.dragged() || response.drag_started() {
        return;
    }
    let delta = ui.input(|i| i.pointer.delta());
    let before = g.size;
    if h != 0 {
        g.size.x = (before.x + delta.x * h as f32).max(min.x);
    }
    if v != 0 {
        g.size.y = (before.y + delta.y * v as f32).max(min.y);
    }
    if h < 0 {
        g.position.x += before.x - g.size.x;
    }
    if v < 0 {
        g.position.y += before.y - g.size.y;
    }
    ui.ctx().request_repaint();
}

pub(super) fn resize_handles(ui: &mut egui::Ui, rect: Rect, g: &mut Geometry, min: Vec2) {
    let edge = 6.0;
    for (index, h, v) in [
        (0, -1, -1),
        (1, 0, -1),
        (2, 1, -1),
        (3, -1, 0),
        (4, 1, 0),
        (5, -1, 1),
        (6, 0, 1),
        (7, 1, 1),
    ] {
        let x = edge_range(rect.left(), rect.right(), edge, h);
        let y = edge_range(rect.top(), rect.bottom(), edge, v);
        let response = ui
            .interact(
                Rect::from_x_y_ranges(x, y),
                ui.id().with(("resize", index)),
                Sense::DRAG,
            )
            .on_hover_cursor(resize_cursor(h, v));
        apply_resize_drag(ui, &response, g, min, (h, v));
    }
    let grip_color = if theme::hardware() {
        theme::HARDWARE_LEGEND.gamma_multiply(0.5)
    } else {
        roles().legend
    };
    for offset in [0.0, 4.0, 8.0] {
        ui.painter().line_segment(
            [
                rect.right_bottom() - Vec2::new(7.0 + offset, 7.0),
                rect.right_bottom() - Vec2::new(7.0, 7.0 + offset),
            ],
            Stroke::new(1.0_f32, grip_color),
        );
    }
}
