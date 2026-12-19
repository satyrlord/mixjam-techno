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
    x = bar_keys(ui, rect, x, &strip, state.length, view_bar, bars, playing) + gap;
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
) -> f32 {
    let bar_width = if strip.wide { 36.0 } else { 24.0 };
    for bar in 0..pattern::BARS {
        let cell = Rect::from_min_size(
            Pos2::new(x + bar as f32 * (bar_width + 4.0), rect.top()),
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
        }
    }
    x + pattern::BARS as f32 * bar_width + 12.0
}

fn scale_combo(ui: &mut egui::Ui, rect: Rect, state: &mut StepSynthState, editor: &mut Editor) {
    choice_at(
        ui,
        rect,
        "Scale",
        state.scale.label(),
        f32::INFINITY,
        |ui| {
            for scale in pattern::Scale::ALL {
                if ui
                    .selectable_value(&mut state.scale, scale, scale.label())
                    .clicked()
                {
                    editor.edit("the scale change");
                    ui.close();
                }
            }
        },
    )
    .hover_hint(format!(
        "Scale: {}. It shades the pitch rows, and New line writes in it. \
         Every note stays playable.",
        state.scale.label()
    ));
}

fn root_combo(ui: &mut egui::Ui, rect: Rect, state: &mut StepSynthState, editor: &mut Editor) {
    let selected = pattern::ROOTS[usize::from(state.root % 12)];
    choice_at(ui, rect, "Scale root", selected, f32::INFINITY, |ui| {
        for (root, name) in pattern::ROOTS.iter().enumerate() {
            if ui
                .selectable_value(&mut state.root, root as u8, *name)
                .clicked()
            {
                editor.edit("the root change");
                ui.close();
            }
        }
    })
    .hover_hint(if state.source_mode == pattern::SourceMode::Synth {
        format!(
            "Relative root {selected} sounds {}. A is the oscillator's base pitch.",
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
        (136.0, 52.0)
    } else {
        (68.0, 44.0)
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
            "Replace the active cycle of every voice now, even with steps selected. Ctrl+Z undoes it.",
        )
    } else {
        (
            "New line",
            "Replace the whole loop in this scale now, even with steps selected. Ctrl+Z undoes it.",
        )
    };
    if key(
        ui,
        Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(width, 28.0)),
        Key {
            glyph: Glyph::Dice,
            ..Key::new(name, if wide { name } else { "" })
        },
    )
    .hover_hint(hint)
    .clicked()
    {
        editor.randomise(state);
    }
    x + width + 4.0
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
        (72.0, 44.0, 64.0)
    };
    let fill_left = right - clear_width - 4.0 - fill_width;
    let copy_left = fill_left - 4.0 - copy_width;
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
    let copy = target.map_or("Copy bar".to_owned(), |target| {
        format!("Copy to {}", target + 1)
    });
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
