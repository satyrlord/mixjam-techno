//! The bar strip groups Listen, the bar keys, the scale with New line and
//! Tools, and the bar actions. Hairlines separate the groups.
//! A narrow strip keeps every control and shows Listen and New line as icons.
use super::super::hardware;
use super::*;

/// The strip's measures at its width.
struct Strip {
    wide: bool,
    with_text: bool,
    gap: f32,
}

impl Strip {
    fn at(width: f32) -> Self {
        let wide = width >= STRIP_WIDE_WIDTH;
        Self {
            wide,
            with_text: width >= LISTEN_TEXT_WIDTH,
            gap: if wide { 16.0 } else { 12.0 },
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "bar strip draws directly from independent pattern and transport state"
)]
pub(super) fn bar_strip(
    ui: &mut egui::Ui,
    rect: Rect,
    state: &mut StepSynthState,
    view_bar: &mut usize,
    bars: usize,
    editor: &mut Editor,
    playing: Option<usize>,
    available: bool,
) -> Action {
    let strip = Strip::at(rect.width());
    let gap = strip.gap;
    let listen_width = if strip.with_text { LISTEN_WIDTH } else { 30.0 };
    let action = listen_key(
        ui,
        Rect::from_min_size(rect.min, Vec2::new(listen_width, 28.0)),
        available,
        playing.is_some(),
        strip.with_text,
    );
    let mut x = rect.left() + listen_width + gap;
    divider(ui, rect, x - gap / 2.0);
    x = bar_keys(
        ui,
        rect,
        x,
        &strip,
        state.length,
        view_bar,
        bars,
        playing,
        editor,
    ) + gap;
    divider(ui, rect, x - gap / 2.0);
    let drums = state.active_drums().is_some();
    if !drums {
        x = scale_group(ui, rect, x, &strip, state, editor);
    }
    x = randomise_key(ui, rect, x, strip.wide || drums, state, editor);
    let tools = Rect::from_min_size(
        Pos2::new(x, rect.top()),
        Vec2::new(if strip.wide { 56.0 } else { 44.0 }, 28.0),
    );
    let tool = transforms_ui::show(ui, tools, state, editor, available);
    bar_actions(ui, rect, &strip, state, *view_bar, editor);
    if matches!(action, Action::None) {
        tool
    } else {
        action
    }
}

/// A hairline or hardware groove between two groups, on a pixel's centre.
fn divider(ui: &egui::Ui, rect: Rect, x: f32) {
    if theme::hardware() {
        hardware::panel::groove_v(ui.painter(), x, rect.top() + 4.0..=rect.bottom() - 4.0);
        return;
    }
    let x = egui::emath::GuiRounding::round_to_pixel_center(x, ui.ctx().pixels_per_point());
    ui.painter().line_segment(
        [
            Pos2::new(x, rect.top() + 4.0),
            Pos2::new(x, rect.bottom() - 4.0),
        ],
        Stroke::new(1.0_f32, roles().tool_edge),
    );
}

fn paint_bar_markings(
    ui: &egui::Ui,
    cell: Rect,
    in_view: bool,
    selected: bool,
    looped: f32,
    playing: bool,
) {
    let hw = theme::hardware();
    let accent = if hw {
        theme::HARDWARE_LIT
    } else {
        controls::Palette::Olive.accent()
    };
    if in_view && !selected {
        // The other bars in view keep a faint outline.
        ui.painter().rect_stroke(
            cell.shrink(2.0).translate(Vec2::new(0.0, -1.0)),
            3.0,
            Stroke::new(1.0_f32, accent.gamma_multiply(0.55)),
            egui::StrokeKind::Inside,
        );
    }
    // The loop mark under the bar: full when the whole bar plays.
    if looped > 0.0 {
        let mark = Rect::from_min_size(
            cell.left_bottom() + Vec2::new(2.0, 2.0),
            Vec2::new((cell.width() - 4.0) * looped, 3.0),
        );
        ui.painter().rect_filled(mark, 1.0, accent);
    }
    if playing {
        let dot = cell.right_top() + Vec2::new(-6.0, 6.0);
        if hw {
            hardware::key::led(ui.painter(), dot, 3.0, hardware::key::Lit::Lime, true);
        } else {
            ui.painter().circle_filled(dot, 3.0, roles().coral);
        }
    }
}

/// A key per bar from `x`. Returns where the group ends.
#[expect(
    clippy::too_many_arguments,
    reason = "bar key row helper forwards strip layout and playback state"
)]
fn bar_keys(
    ui: &mut egui::Ui,
    rect: Rect,
    x: f32,
    strip: &Strip,
    length: u8,
    view_bar: &mut usize,
    bars: usize,
    playing: Option<usize>,
    editor: &mut Editor,
) -> f32 {
    let (bar_width, space) = if strip.wide { (36.0, 4.0) } else { (22.0, 2.0) };
    for bar in 0..pattern::BARS {
        let cell = Rect::from_min_size(
            Pos2::new(x + bar as f32 * (bar_width + space), rect.top()),
            Vec2::new(bar_width, 28.0),
        );
        let name = format!("View bar {}", bar + 1);
        let selected = bar == *view_bar;
        let response = key(
            ui,
            cell,
            Key {
                selected: Some(selected),
                ..Key::new(&name, &format!("{}", bar + 1))
            },
        )
        .hover_hint(&name);
        paint_bar_markings(
            ui,
            cell,
            bar / bars == *view_bar / bars,
            selected,
            pattern::bar_in_loop(length, bar),
            playing.is_some_and(|step| step / BAR == bar),
        );
        if response.clicked() {
            *view_bar = bar;
            editor.step = bar * BAR;
        }
    }
    x + pattern::BARS as f32 * (bar_width + space) - space
}

fn compact_scale(scale: pattern::Scale) -> &'static str {
    use pattern::Scale;
    match scale {
        Scale::Chromatic => "Chrom",
        Scale::Phrygian => "Phryg",
        Scale::HarmonicMinor => "Harm m",
        Scale::MinorPentatonic => "Min pent",
        Scale::MajorPentatonic => "Maj pent",
        _ => scale.label(),
    }
}

fn scale_combo(ui: &mut egui::Ui, rect: Rect, state: &mut StepSynthState, editor: &mut Editor) {
    let full = state.scale.label();
    let caption = if rect.width() < 100.0 {
        compact_scale(state.scale)
    } else {
        full
    };
    let response = choice_at(ui, rect, "Scale", caption, f32::INFINITY, |ui| {
        for scale in pattern::Scale::ALL {
            if ui
                .selectable_value(&mut state.scale, scale, scale.label())
                .clicked()
            {
                editor.edit("the scale change");
                ui.close();
            }
        }
    });
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_value(full));
    response.hover_hint(format!(
        "Scale: {}. It shades the pitch rows, and New line writes in it. \
         Every note stays playable.",
        state.scale.label()
    ));
}

fn root_combo(ui: &mut egui::Ui, rect: Rect, state: &mut StepSynthState, editor: &mut Editor) {
    let selected = pattern::ROOTS[usize::from(state.root % 12)];
    let synth = state.source_mode == pattern::SourceMode::Synth;
    let octave = state.osc_octave;
    let caption = |root: u8, name: &str| {
        if synth {
            format!("{} ({name})", synth_pitch(octave, root as i8))
        } else {
            name.to_owned()
        }
    };
    let current = caption(state.root % 12, selected);
    let response = choice_at(ui, rect, "Scale root", &current, f32::INFINITY, |ui| {
        for (root, name) in pattern::ROOTS.iter().enumerate() {
            let entry = ui.selectable_value(&mut state.root, root as u8, caption(root as u8, name));
            if entry.clicked() {
                editor.edit("the root change");
                ui.close();
            }
        }
    });
    response.hover_hint(if synth {
        format!(
            "Sounding root {}. Relative root ({selected}). A is the base pitch.",
            synth_pitch(state.osc_octave, (state.root % 12) as i8)
        )
    } else {
        "Relative scale root. A represents the sample's original pitch.".to_owned()
    });
}

/// Each list needs its own available width. A shared row lets a long
/// scale consume the root's space and push Tools over the bar commands.
fn scale_group(
    ui: &mut egui::Ui,
    rect: Rect,
    x: f32,
    strip: &Strip,
    state: &mut StepSynthState,
    editor: &mut Editor,
) -> f32 {
    let (scale_width, root_width) = if strip.wide {
        (164.0, 96.0)
    } else {
        (74.0, 74.0)
    };
    let cell =
        |x, width| Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(width, rect.height()));
    let scale = cell(x, scale_width);
    let root = cell(scale.right() + 4.0, root_width);
    scale_combo(ui, scale, state, editor);
    root_combo(ui, root, state, editor);
    root.right() + 4.0
}

fn randomise_key(
    ui: &mut egui::Ui,
    rect: Rect,
    x: f32,
    wide: bool,
    state: &mut StepSynthState,
    editor: &mut Editor,
) -> f32 {
    let width = if wide { 104.0 } else { 28.0 };
    let (name, hint) = if state.active_drums().is_some() {
        (
            "New groove",
            "Replace the active cycle of every voice. With steps selected, confirm first. Ctrl+Z undoes it.",
        )
    } else {
        (
            "New line",
            "Replace the whole loop in this scale. With steps selected, confirm first. Ctrl+Z undoes it.",
        )
    };
    let response = key(
        ui,
        Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(width, 28.0)),
        Key {
            glyph: Glyph::Dice,
            ..Key::new(name, if wide { name } else { "" })
        },
    )
    .hover_hint(hint);
    let replace = match editor.selection {
        Some((first, last)) => {
            confirm_replacement(ui, &response, first, last, state.active_drums().is_some())
        }
        None => {
            close_confirm(ui.ctx());
            response.clicked()
        }
    };
    if replace {
        editor.randomise(state);
    }
    x + width + 4.0
}

const CONFIRM_POPUP: &str = "step-synth-confirm-replace";

pub(super) fn close_confirm(ctx: &egui::Context) {
    egui::Popup::close_id(ctx, egui::Id::new(CONFIRM_POPUP));
}

pub(super) fn confirm_open(ctx: &egui::Context) -> bool {
    egui::Popup::is_id_open(ctx, egui::Id::new(CONFIRM_POPUP))
}

fn open_confirm(ui: &egui::Ui, anchor: &Response) -> Option<bool> {
    let ctx = ui.ctx();
    let id = egui::Id::new(CONFIRM_POPUP);
    if !controls::layer_allows_input(ui) {
        close_confirm(ctx);
        return None;
    }
    let just_opened = anchor.clicked() && !egui::Popup::is_id_open(ctx, id);
    if anchor.clicked() {
        egui::Popup::toggle_id(ctx, id);
    }
    if egui::Popup::is_id_open(ctx, id)
        && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        close_confirm(ctx);
        anchor.request_focus();
    }
    let open = egui::Popup::is_id_open(ctx, id);
    ctx.accesskit_node_builder(anchor.id, |node| node.set_expanded(open));
    open.then_some(just_opened)
}

fn confirm_replacement(
    ui: &egui::Ui,
    anchor: &Response,
    first: usize,
    last: usize,
    drums: bool,
) -> bool {
    let Some(just_opened) = open_confirm(ui, anchor) else {
        return false;
    };
    let ctx = ui.ctx();
    transforms_ui::cycle_focus(ctx, CONFIRM_POPUP);
    let (first, last) = (first.min(last), first.max(last));
    let heading = if first == last {
        format!("Selected step {}", first + 1)
    } else {
        format!("Selected steps {}–{}", first + 1, last + 1)
    };
    let (action, detail) = if drums {
        (
            "Replace all voices",
            "New groove replaces each voice's active cycle, including unselected steps.",
        )
    } else {
        (
            "Replace whole loop",
            "New line replaces the whole loop, including unselected steps.",
        )
    };
    theme::without_hardware(|| {
        egui::Popup::from_response(anchor)
            .id(egui::Id::new(CONFIRM_POPUP))
            .open_memory(None)
            .align(egui::RectAlign::TOP_END)
            .gap(4.0)
            .width(264.0)
            .frame(egui::Frame::popup(&ctx.style()).inner_margin(10))
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width(242.0);
                form::ring::begin(ui.ctx(), CONFIRM_POPUP);
                ui.strong(heading);
                ui.label(detail);
                let confirmed = replacement_buttons(ui, anchor, action, just_opened);
                transforms_ui::end_popup_scope(ui);
                confirmed
            })
            .is_some_and(|popup| popup.inner)
    })
}

fn replacement_buttons(
    ui: &mut egui::Ui,
    anchor: &Response,
    action: &str,
    just_opened: bool,
) -> bool {
    ui.horizontal(|ui| {
        let replace = ui
            .add_sized([150.0, 28.0], egui::Button::new(action))
            .hover_hint("Replace the pattern beyond the selection. Ctrl+Z undoes it.");
        form::register(&replace);
        let cancel = ui
            .add_sized([82.0, 28.0], egui::Button::new("Cancel"))
            .hover_hint("Keep the pattern and the selected steps.");
        form::register(&cancel);
        if just_opened {
            cancel.request_focus();
        }
        if cancel.clicked() || replace.clicked() {
            close_confirm(ui.ctx());
            anchor.request_focus();
        }
        replace.clicked()
    })
    .inner
}

/// Copy to N, Fill, and Clear bar, at the strip's right end, for the viewed
/// bar.
fn bar_actions(
    ui: &mut egui::Ui,
    rect: Rect,
    strip: &Strip,
    state: &mut StepSynthState,
    view_bar: usize,
    editor: &mut Editor,
) {
    let right = rect.right();
    let cycle_hint = if state.active_drums().is_some() {
        " Drum bar actions skip repeats and hidden cycle steps."
    } else {
        ""
    };
    let (copy_width, fill_width, clear_width) = if strip.wide {
        (80.0, 52.0, 82.0)
    } else {
        (64.0, 36.0, 64.0)
    };
    let space = if strip.wide { 4.0 } else { 2.0 };
    let fill_left = right - clear_width - space - fill_width;
    let copy_left = fill_left - space - copy_width;
    divider(ui, rect, copy_left - strip.gap / 2.0);
    copy_key(
        ui,
        Rect::from_min_size(
            Pos2::new(copy_left, rect.top()),
            Vec2::new(copy_width, 28.0),
        ),
        state,
        view_bar,
        editor,
        cycle_hint,
    );
    let response = key(
        ui,
        Rect::from_min_size(
            Pos2::new(fill_left, rect.top()),
            Vec2::new(fill_width, 28.0),
        ),
        Key::new("Fill", "Fill"),
    )
    .hover_hint(format!(
        "Copy bar {} to the other three bars. Ctrl+Z takes it back.{cycle_hint}",
        view_bar + 1
    ));
    if response.clicked() {
        let notice = if pattern::fill_bars(state, view_bar) {
            editor.selection = None;
            format!("Copied bar {} to every bar.", view_bar + 1)
        } else {
            format!("Every bar is already a copy of bar {}.", view_bar + 1)
        };
        editor.edit_saying("Fill", notice);
    }
    let empty = pattern::bar_is_empty(state, view_bar);
    let response = key(
        ui,
        Rect::from_min_size(
            Pos2::new(right - clear_width, rect.top()),
            Vec2::new(clear_width, 28.0),
        ),
        Key {
            enabled: !empty,
            ..Key::new("Clear bar", "Clear bar")
        },
    );
    let response = if empty {
        response.disabled_hint(format!("This bar is already empty.{cycle_hint}"))
    } else {
        response.hover_hint(format!(
            "Clear this bar's steps. Ctrl+Z takes it back.{cycle_hint}"
        ))
    };
    if response.clicked() {
        pattern::clear_bar(state, view_bar);
        editor.selection = None;
        editor.edit_saying("Clear bar", format!("Cleared bar {}.", view_bar + 1));
    }
}

fn copy_key(
    ui: &mut egui::Ui,
    rect: Rect,
    state: &mut StepSynthState,
    view_bar: usize,
    editor: &mut Editor,
    cycle_hint: &str,
) {
    let target = pattern::copy_target(view_bar);
    let copy = target.map_or_else(
        || "Copy bar".to_owned(),
        |target| format!("Copy to {}", target + 1),
    );
    let response = key(
        ui,
        rect,
        Key {
            enabled: target.is_some(),
            ..Key::new(&copy, &copy)
        },
    );
    let Some(target) = target else {
        response.disabled_hint("Bar 4 is the last bar, so there is no bar to copy it to.");
        return;
    };
    if response
        .hover_hint(format!(
            "Copy this bar onto bar {}. Ctrl+Z takes it back.{cycle_hint}",
            target + 1
        ))
        .clicked()
        && pattern::copy_bar(state, view_bar)
    {
        editor.edit_saying(
            "Copy bar",
            format!("Copied bar {} to bar {}.", view_bar + 1, target + 1),
        );
    }
}
