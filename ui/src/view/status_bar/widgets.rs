use super::*;

/// The width of the right-hand group, from the heading to the version. It
/// changes only with the theme and the display scale, so it is measured once
/// for each.
pub(crate) fn right_group_width(
    ui: &egui::Ui,
    panels: &egui::RichText,
    version: &str,
    gap: f32,
) -> f32 {
    cached_theme_width(ui, ("status-group-width", gap.to_bits()), || {
        let heading = egui::WidgetText::from(panels.clone())
            .into_galley(
                ui,
                Some(egui::TextWrapMode::Extend),
                f32::INFINITY,
                egui::TextStyle::Body,
            )
            .size()
            .x;
        heading
            + PANEL_SWITCHES
                .iter()
                .map(|(_, label, _)| gap + panel_switch_width(ui, label))
                .sum::<f32>()
            + gap
            + STATUS_VERSION_GAP
            + text_width(ui, version)
    })
}

impl StatusLog {
    /// The status popup: the message shown now in full, if any, then the
    /// earlier ones with their age. `shown` says the newest entry is the one
    /// shown. Give true when the user clears the message shown now with
    /// Clear. Escape only closes the popup.
    pub(super) fn show_recent(
        &self,
        ui: &mut egui::Ui,
        current: Option<(&str, bool)>,
        shown: bool,
        now: Instant,
    ) -> bool {
        ui.spacing_mut().item_spacing.y = 4.0;
        let mut clear = false;
        if let Some((status, error)) = current {
            let color = if error { roles().coral } else { roles().text };
            ui.add(
                egui::Label::new(egui::RichText::new(status).size(STATUS_TEXT).color(color)).wrap(),
            );
            // Any logged message can be cleared; the idle text and work in
            // progress cannot.
            if shown {
                clear = notice_chip(
                    ui,
                    &[("Clear".to_owned(), roles().text)],
                    "Clear message",
                    None,
                )
                .hover_hint("The bar shows its usual hint until the next message.")
                .clicked();
                if clear {
                    ui.close();
                }
            }
        }
        let earlier: Vec<_> = self.entries.iter().skip(usize::from(shown)).collect();
        if earlier.is_empty() {
            return clear;
        }
        if current.is_some() {
            ui.add_space(4.0);
            ui.separator();
        }
        for entry in earlier {
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new(age_text(now.saturating_duration_since(entry.at)))
                    .size(10.0)
                    .color(roles().muted),
            );
            let color = if entry.error {
                roles().coral
            } else {
                roles().muted
            };
            ui.add(
                egui::Label::new(
                    egui::RichText::new(display_paths(&entry.text))
                        .size(STATUS_TEXT)
                        .color(color),
                )
                .wrap(),
            );
        }
        clear
    }
}

/// The mark of the message history: a 12-point clock face with its hands at
/// three o'clock, in the 1.5-point stroke of the bar's painted marks.
pub(crate) fn paint_clock(painter: &egui::Painter, centre: Pos2, color: Color32) {
    let stroke = egui::Stroke::new(1.5_f32, color);
    painter.circle_stroke(centre, 5.5, stroke);
    painter.line_segment([centre, centre + Vec2::new(0.0, -3.0)], stroke);
    painter.line_segment([centre, centre + Vec2::new(2.5, 0.0)], stroke);
}

pub(crate) fn repaint_status_after(
    ctx: &egui::Context,
    error: bool,
    settles: bool,
    age: Option<Duration>,
) {
    let deadline = if error {
        Some(STATUS_ERROR_FADE)
    } else if settles {
        Some(STATUS_SETTLE)
    } else {
        None
    };
    if let Some((limit, age)) = deadline.zip(age)
        && age < limit
    {
        ctx.request_repaint_after(limit.saturating_sub(age));
    }
}

/// The unread-error count in the clock's place: a Coral disc as wide as the
/// clock face, with the count in Canvas. The log holds at most
/// `STATUS_HISTORY` messages, so the count is one digit.
pub(crate) fn paint_count(ui: &egui::Ui, centre: Pos2, count: usize) {
    let galley = ui.painter().layout_no_wrap(
        count.to_string(),
        egui::FontId::proportional(9.0),
        roles().canvas,
    );
    ui.painter().circle_filled(centre, 6.0, roles().coral);
    let at = centre - galley.mesh_bounds.center().to_vec2();
    ui.painter().galley(at, galley, roles().canvas);
}

/// How long ago a message came, in its largest whole unit.
pub(crate) fn age_text(age: Duration) -> String {
    let seconds = age.as_secs();
    match seconds {
        0..5 => "Just now".to_owned(),
        5..60 => format!("{seconds} s ago"),
        60..3600 => format!("{} min ago", seconds / 60),
        _ => format!("{} h ago", seconds / 3600),
    }
}

pub(crate) fn plural_samples(count: usize) -> String {
    if count == 1 {
        "1 missing sample".to_owned()
    } else {
        format!("{count} missing samples")
    }
}

/// The status bar's panel switches with their hover hints.
pub(crate) const PANEL_SWITCHES: [(commands::Command, &str, &str); 5] = [
    (
        commands::Command::ToolNames,
        "Tools",
        "Tool rail: names under the icons, or icons only",
    ),
    (
        commands::Command::Boards,
        "Boards",
        "Lower panel: open with its board, or folded away",
    ),
    (
        commands::Command::Sounds,
        "Sounds",
        "Sounds panel below the score, or its folded bar",
    ),
    (
        commands::Command::Overview,
        "Overview",
        "Song overview above the score, or its named bar",
    ),
    (
        commands::Command::Inspector,
        "Inspector",
        "Inspector beside the score, or its folded strip",
    ),
];

/// The width of `text` in the bar's text size.
pub(crate) fn text_width(ui: &egui::Ui, text: &str) -> f32 {
    ui.painter()
        .layout_no_wrap(
            text.to_owned(),
            egui::FontId::proportional(STATUS_TEXT),
            roles().text,
        )
        .size()
        .x
}

/// The space between the parts of one notice.
pub(crate) const NOTICE_PART_GAP: f32 = 8.0;

/// The parts of a notice, each its own text in its own color.
pub(crate) fn notice_galleys(
    ui: &egui::Ui,
    parts: &[(String, Color32)],
) -> Vec<std::sync::Arc<egui::Galley>> {
    parts
        .iter()
        .map(|(text, color)| {
            ui.painter().layout_no_wrap(
                text.clone(),
                egui::FontId::proportional(STATUS_TEXT),
                *color,
            )
        })
        .collect()
}

/// The width of `galleys` side by side, without the chip padding.
pub(crate) fn galleys_width(galleys: &[std::sync::Arc<egui::Galley>]) -> f32 {
    let text: f32 = galleys.iter().map(|galley| galley.size().x).sum();
    text + NOTICE_PART_GAP * galleys.len().saturating_sub(1) as f32
}

/// The width `notice_chip` takes for `parts`.
pub(crate) fn notice_width(ui: &egui::Ui, parts: &[(String, Color32)]) -> f32 {
    galleys_width(&notice_galleys(ui, parts)) + 2.0 * NOTICE_PAD
}

fn allocate_status_button(ui: &mut egui::Ui, size: Vec2) -> (Rect, Response) {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(
            rect,
            roles().corner(3.0),
            ui.visuals().widgets.hovered.weak_bg_fill,
        );
    }
    (rect, response)
}

/// A flat notice that opens what it reports: colored text, a fill under the
/// pointer, and the accent outline in focus. `name` is its accessible name,
/// whatever the text shows.
pub(crate) fn notice_chip(
    ui: &mut egui::Ui,
    parts: &[(String, Color32)],
    name: &str,
    value: Option<&str>,
) -> Response {
    let galleys = notice_galleys(ui, parts);
    let size = Vec2::new(galleys_width(&galleys) + 2.0 * NOTICE_PAD, 26.0);
    let (rect, response) = allocate_status_button(ui, size);
    // The parts share one baseline, and their ink, not their line box, sits
    // in the middle of the chip.
    let ink = galleys
        .iter()
        .map(|galley| galley.mesh_bounds)
        .reduce(|all, bounds| all.union(bounds))
        .unwrap_or(egui::Rect::NOTHING);
    let top = rect.center().y - ink.center().y;
    let mut left = rect.left() + NOTICE_PAD;
    for galley in galleys {
        let width = galley.size().x;
        let text = Pos2::new(left, top);
        ui.painter().galley(text, galley, roles().text);
        left += width + NOTICE_PART_GAP;
    }
    focus_outline(ui, &response, roles().accent);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
    if let Some(value) = value {
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_value(value));
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The version link: muted at rest, in the accent and underlined under the
/// pointer or in focus. It opens the repository in the system browser.
pub(crate) fn version_link(ui: &mut egui::Ui, version: &str) -> Response {
    let width = text_width(ui, version);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::click());
    let lit = response.hovered() || response.has_focus();
    let color = if lit { roles().accent } else { roles().muted };
    let galley = ui.painter().layout_no_wrap(
        version.to_owned(),
        egui::FontId::proportional(STATUS_TEXT),
        color,
    );
    let text = Pos2::new(rect.left(), rect.center().y - galley.size().y / 2.0);
    let bottom = text.y + galley.size().y;
    ui.painter().galley(text, galley, color);
    if lit {
        ui.painter().line_segment(
            [
                Pos2::new(rect.left(), bottom),
                Pos2::new(rect.right(), bottom),
            ],
            Stroke::new(1.0_f32, color),
        );
    }
    if response.clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(REPOSITORY));
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Link, true, "MixJam Techno on GitHub")
    });
    // A stable name; the version itself is the value.
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_value(version));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A bare 28 by 24-point icon button at the status bar's left end, with
/// `glyph` painted at its centre: muted like the status text, bright under
/// the pointer, and in the accent when `open` says its window is open.
pub(crate) fn status_icon_button(
    ui: &mut egui::Ui,
    label: &str,
    hint: &str,
    open: Option<bool>,
    glyph: impl FnOnce(&egui::Ui, Pos2, Color32),
) -> Response {
    let (rect, response) = allocate_status_button(ui, Vec2::new(28.0, 24.0));
    let color = if open == Some(true) {
        roles().accent
    } else if response.hovered() {
        roles().text
    } else {
        roles().muted
    };
    glyph(ui, rect.center(), color);
    focus_outline(ui, &response, roles().accent);
    response.widget_info(|| match open {
        Some(open) => {
            egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, open, label)
        }
        None => egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label),
    });
    response.hover_hint(hint)
}

/// The width `panel_switch` takes for `label`.
pub(crate) fn panel_switch_width(ui: &egui::Ui, label: &str) -> f32 {
    text_width(ui, label) + 14.0
}

/// A status-bar switch that shows or folds a panel. On, its name is bright
/// and underlined in the accent.
pub(crate) fn panel_switch(ui: &mut egui::Ui, label: &str, on: bool) -> Response {
    let color = if on { roles().text } else { roles().muted };
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        egui::FontId::proportional(STATUS_TEXT),
        color,
    );
    let size = Vec2::new(panel_switch_width(ui, label), 22.0);
    let (rect, response) = allocate_status_button(ui, size);
    let text = Pos2::new(
        rect.center().x - galley.size().x / 2.0,
        rect.center().y - galley.size().y / 2.0,
    );
    ui.painter().galley(text, galley, color);
    if on {
        ui.painter().rect_filled(
            Rect::from_min_max(
                Pos2::new(rect.left() + 4.0, rect.bottom() - 2.0),
                Pos2::new(rect.right() - 4.0, rect.bottom()),
            ),
            0.0,
            roles().accent,
        );
    }
    focus_outline(ui, &response, roles().accent);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, on, label)
    });
    response
}
