//! Agent requests that become input steps: a screenshot, a click, a value, a
//! key, text, a pointer gesture, a scroll, a wait, and Quit.
use super::*;
use mixjam_techno::application::options::VISUALIZER_PRESETS;

impl MixJamApp {
    /// Turn an input request into the steps a person at the window takes.
    pub(super) fn agent_input(
        &mut self,
        ctx: &egui::Context,
        request: Request,
    ) -> Result<Start, String> {
        if let Some(res) = self.agent_window_input(ctx, &request) {
            return res;
        }
        if let Some(res) = self.agent_control_input(ctx, &request) {
            return res;
        }
        self.agent_raw_input(ctx, request)
    }

    fn agent_window_input(
        &mut self,
        ctx: &egui::Context,
        request: &Request,
    ) -> Option<Result<Start, String>> {
        Some(match request {
            Request::Screenshot { path, target } => {
                self.agent_screenshot(ctx, path.clone(), target.as_deref())
            }
            Request::Visualizer {
                action,
                mode,
                fullscreen,
                preset,
            } => self.agent_visualizer(
                ctx,
                action.as_deref(),
                mode.as_deref(),
                *fullscreen,
                *preset,
            ),
            Request::ExportVideo {
                path,
                audio,
                width,
                height,
                fps,
                preset,
                exclude,
            } => self.agent_export_video(
                ctx,
                path.clone(),
                audio.clone(),
                (*width, *height, *fps),
                *preset,
                exclude,
            ),
            Request::Wait {
                ms,
                idle,
                timeout_ms,
            } => agent_wait(*ms, *idle, *timeout_ms),
            Request::Quit => {
                self.request_action(PendingAction::Close, ctx);
                // Unsaved work opens a modal instead. The loop replies at
                // once when the window closes, and after the modal shows.
                Ok(Start::run(settled(Vec::new())))
            }
            _ => return None,
        })
    }

    fn agent_control_input(
        &self,
        ctx: &egui::Context,
        request: &Request,
    ) -> Option<Result<Start, String>> {
        Some(match request {
            Request::Click {
                target,
                window,
                role,
                index,
                double,
                right,
                pointer,
                modifiers: held,
            } => {
                let pointer =
                    (*double || *right || *pointer || !held.is_empty()).then(|| PointerClick {
                        right: *right,
                        double: *double,
                        held: modifiers(held),
                    });
                self.agent_target(ctx, target, window.clone(), role.clone(), *index)
                    .and_then(|node| {
                        let viewport = self.target_viewport(&node);
                        agent_click(ctx, node, viewport, pointer)
                    })
            }
            Request::Set {
                target,
                window,
                role,
                index,
                value,
            } => self.agent_set(ctx, target, window.clone(), role.clone(), *index, value),
            _ => return None,
        })
    }

    fn agent_set(
        &self,
        ctx: &egui::Context,
        target: &str,
        window: Option<String>,
        role: Option<String>,
        index: Option<usize>,
        value: &Value,
    ) -> Result<Start, String> {
        let node = self.agent_target(ctx, target, window, role, index)?;
        let viewport = self.target_viewport(&node);
        let steps = self.set_steps(ctx, &node, viewport, value)?;
        Ok(Start::Run {
            steps: settled(steps),
            clips: Vec::new(),
            control: Some(node.id),
            viewport,
        })
    }

    fn agent_raw_input(&self, ctx: &egui::Context, request: Request) -> Result<Start, String> {
        match request {
            Request::Key {
                key,
                modifiers: held,
            } => agent_key(&key, &held),
            Request::Type { text } => Ok(Start::run(settled(vec![Step::Input(
                vec![egui::Event::Text(text)],
                egui::Modifiers::NONE,
            )]))),
            Request::Pointer {
                action,
                x,
                y,
                to_x,
                to_y,
                right,
                modifiers: held,
            } => agent_pointer(ctx, action, (x, y), (to_x, to_y), right, &held),
            Request::Scroll { x, y, dx, dy } => agent_scroll(ctx, x, y, dx, dy),
            _ => Err("That is not an input request.".into()),
        }
    }

    fn agent_screenshot(
        &self,
        ctx: &egui::Context,
        path: PathBuf,
        target: Option<&str>,
    ) -> Result<Start, String> {
        if !path.is_absolute() {
            return Err("Give the full path of the PNG file.".into());
        }
        match target {
            None | Some("main") => {
                // A minimized window has no framebuffer; the GL backend
                // panics when it reads one.
                if ctx.input(|input| input.viewport().minimized == Some(true)) {
                    return Err("The window is minimized. Restore it before a screenshot.".into());
                }
                Ok(Start::run(vec![Step::Shoot {
                    path,
                    visualizer: false,
                }]))
            }
            Some("visualizer") => {
                if let Some(blocker) = self.visualizer_screenshot_blocker(ctx) {
                    return Err(blocker.into());
                }
                Ok(Start::run(vec![Step::Shoot {
                    path,
                    visualizer: true,
                }]))
            }
            Some(other) => Err(format!(
                "Unknown screenshot target \"{other}\". Use main or visualizer."
            )),
        }
    }

    fn agent_visualizer(
        &mut self,
        ctx: &egui::Context,
        action: Option<&str>,
        mode: Option<&str>,
        fullscreen: Option<bool>,
        preset: Option<usize>,
    ) -> Result<Start, String> {
        let parsed_mode = mode.map(parse_visualizer_mode).transpose()?;
        if let Some(p) = preset
            && p >= VISUALIZER_PRESETS
        {
            let last = VISUALIZER_PRESETS - 1;
            return Err(format!("Unknown preset \"{p}\". Use 0 through {last}."));
        }
        if action.is_none_or(|a| a.eq_ignore_ascii_case("open")) {
            self.open_visualizer_window(ctx, parsed_mode, fullscreen, preset)?;
        } else if action.is_some_and(|a| a.eq_ignore_ascii_case("close")) {
            self.close_visualizer_window();
        } else {
            let other = action.unwrap_or_default();
            return Err(format!(
                "Unknown visualizer action \"{other}\". Use open or close."
            ));
        }
        Ok(Start::run(settled(Vec::new())))
    }

    fn agent_export_video(
        &mut self,
        ctx: &egui::Context,
        path: PathBuf,
        audio: Option<PathBuf>,
        format: (Option<u32>, Option<u32>, Option<u32>),
        preset: Option<usize>,
        exclude: &[usize],
    ) -> Result<Start, String> {
        if !path.is_absolute() {
            return Err("Give the full path of the output video file.".into());
        }
        if audio.as_deref().is_some_and(|p| !p.is_absolute()) {
            return Err("Give the full path of the audio WAV file.".into());
        }
        let excluded_mask = exclude_preset_mask(exclude)?;
        self.commit_visualizer_edits();
        let default_fps = self.session.options().visualizer.frame_rate.fps();
        let config = mixjam_techno::application::VideoExportConfig {
            output: path,
            audio,
            width: format.0.unwrap_or(2560),
            height: format.1.unwrap_or(1440),
            fps: format.2.unwrap_or(default_fps),
        };
        self.start_video_export_with_exclusions(ctx, config, preset, excluded_mask)?;
        Ok(Start::run(settled(Vec::new())))
    }

    /// The steps that give `node` the value of a `set` request.
    fn set_steps(
        &self,
        ctx: &egui::Context,
        node: &UiNode,
        viewport: egui::ViewportId,
        value: &Value,
    ) -> Result<Vec<Step>, String> {
        match node.role {
            "slider" | "number" => set_number_steps(node, value),
            "text_input" => Ok(set_text_steps(node, value)),
            "checkbox" | "radio" | "button" if node.checked.is_some() => {
                set_toggle_steps(node, value)
            }
            // A mixed checkbox has no single checked value. Send the requested state.
            "checkbox" => set_mixed_checkbox_steps(node, value),
            "combo_box" => Ok(self.set_combo_steps(ctx, node, viewport, value)),
            _ => Err(format!(
                "\"{}\" is a {} and has no value to set. Use click.",
                node.label, node.role
            )),
        }
    }

    fn set_combo_steps(
        &self,
        ctx: &egui::Context,
        node: &UiNode,
        viewport: egui::ViewportId,
        value: &Value,
    ) -> Vec<Step> {
        let text = value.text();
        if node.text.as_deref() == Some(text.as_str()) {
            return Vec::new();
        }
        vec![
            action(node, accesskit::Action::Click, None),
            Step::Idle,
            Step::Idle,
            Step::Pick {
                value: text,
                known: self
                    .viewport_nodes(ctx, viewport)
                    .into_iter()
                    .map(|node| node.id)
                    .collect(),
            },
            Step::Idle,
            Step::ClosePopups,
        ]
    }
}

fn set_number_steps(node: &UiNode, value: &Value) -> Result<Vec<Step>, String> {
    let number = match value {
        Value::Number(number) => Some(*number),
        Value::Text(text) => text.parse().ok(),
        Value::Bool(_) => None,
    }
    .filter(|number: &f64| number.is_finite())
    .ok_or("This control needs a number.")?;
    Ok(vec![action(
        node,
        accesskit::Action::SetValue,
        Some(accesskit::ActionData::NumericValue(number)),
    )])
}

fn set_text_steps(node: &UiNode, value: &Value) -> Vec<Step> {
    let text = value.text();
    let mut steps = vec![action(node, accesskit::Action::Focus, None)];
    steps.extend(key_steps(egui::Key::A, modifiers(&[Modifier::Ctrl])));
    if text.is_empty() {
        steps.extend(key_steps(egui::Key::Backspace, egui::Modifiers::NONE));
    } else {
        steps.push(Step::Input(
            vec![egui::Event::Text(text)],
            egui::Modifiers::NONE,
        ));
    }
    steps
}

fn set_toggle_steps(node: &UiNode, value: &Value) -> Result<Vec<Step>, String> {
    let checked = truth(value)?;
    if node.checked == Some(checked) {
        Ok(Vec::new())
    } else if node.role == "radio" && !checked {
        Err("Choose another radio button instead.".into())
    } else {
        Ok(vec![action(node, accesskit::Action::Click, None)])
    }
}

fn set_mixed_checkbox_steps(node: &UiNode, value: &Value) -> Result<Vec<Step>, String> {
    let numeric = if truth(value)? { 1.0 } else { 0.0 };
    Ok(vec![action(
        node,
        accesskit::Action::SetValue,
        Some(accesskit::ActionData::NumericValue(numeric)),
    )])
}

/// The moment a wait of `wait_ms` milliseconds from `now` ends. A wait that
/// the clock cannot hold is an error, not a panic of the window.
fn wait_deadline(now: Instant, wait_ms: u64) -> Result<Instant, String> {
    now.checked_add(Duration::from_millis(wait_ms))
        .ok_or_else(|| "Wait is too long.".to_owned())
}

/// Where a pointer click on `node` lands: the middle of the part that takes
/// the pointer. A scroll area clips its controls, but their accessibility
/// bounds are not clipped, so the middle of the bounds can be on another
/// control.
fn pointer_target(
    ctx: &egui::Context,
    node: &UiNode,
    viewport: egui::ViewportId,
) -> Result<Pos2, String> {
    let [x, y, width, height] = node.rect;
    let middle = Pos2::new(x + width / 2.0, y + height / 2.0);
    let Some(value) = node
        .id
        .strip_prefix('#')
        .and_then(|id| id.parse::<u64>().ok())
    else {
        return Ok(middle);
    };
    let interact = ctx.viewport_for(viewport, |viewport| {
        viewport
            .prev_pass
            .widgets
            .layers()
            .flat_map(|(_, widgets)| widgets.iter())
            .find(|widget| widget.id.value() == value)
            .map(|widget| widget.interact_rect)
    });
    let bounds = ctx.input_for(viewport, |input| input.viewport_rect());
    let target =
        interact.unwrap_or_else(|| Rect::from_center_size(middle, Vec2::new(width, height)));
    let hit = target.intersect(bounds);
    if hit.is_positive() {
        Ok(hit.center())
    } else {
        Err(format!(
            "\"{}\" is out of view. Scroll it into view first.",
            node.label
        ))
    }
}

/// `pos` when it is inside the window.
fn visible(ctx: &egui::Context, pos: Pos2) -> Result<Pos2, String> {
    if ctx.viewport_rect().contains(pos) {
        Ok(pos)
    } else {
        Err(format!(
            "The position ({:.0}, {:.0}) is outside the window.",
            pos.x, pos.y
        ))
    }
}

/// The steps of a `pointer` request at `pos`, which is inside the window.
fn pointer_steps(
    ctx: &egui::Context,
    action: PointerAction,
    pos: Pos2,
    (to_x, to_y): (Option<f32>, Option<f32>),
    right: bool,
    held: egui::Modifiers,
) -> Result<Vec<Step>, String> {
    Ok(match action {
        PointerAction::Move => {
            vec![Step::Input(vec![egui::Event::PointerMoved(pos)], held)]
        }
        PointerAction::Down => vec![press(pos, right, held)],
        PointerAction::Up => vec![
            Step::Input(vec![egui::Event::PointerMoved(pos)], held),
            release(pos, right, held),
        ],
        PointerAction::Click => click_steps(pos, right, false, held),
        PointerAction::DoubleClick => click_steps(pos, right, true, held),
        PointerAction::Drag => {
            let (Some(to_x), Some(to_y)) = (to_x, to_y) else {
                return Err("A drag needs to_x and to_y.".into());
            };
            let end = visible(ctx, Pos2::new(to_x, to_y))?;
            // The first short move starts the drag. The others
            // let the target under the pointer follow it.
            let moves = [
                pos + (end - pos).normalized() * 8.0,
                pos + (end - pos) / 2.0,
                end,
                end,
            ];
            // Establish the hovered edge/window before pressing.
            // Native hit testing needs the same approach frame
            // that a physical pointer supplies before a drag.
            [
                Step::Input(vec![egui::Event::PointerMoved(pos)], held),
                Step::Idle,
                press(pos, right, held),
            ]
            .into_iter()
            .chain(moves.map(|pos| Step::Input(vec![egui::Event::PointerMoved(pos)], held)))
            .chain([release(end, right, held)])
            .collect()
        }
    })
}

fn agent_key(key: &str, held: &[Modifier]) -> Result<Start, String> {
    let key = egui::Key::from_name(key).ok_or_else(|| {
        format!(
            "\"{key}\" is not a key. Use a name such as Enter, Escape, Space, Delete, \
             Tab, ArrowLeft, A, or F5."
        )
    })?;
    Ok(Start::run(settled(key_steps(key, modifiers(held)).into())))
}

fn agent_pointer(
    ctx: &egui::Context,
    action: PointerAction,
    xy: (f32, f32),
    to_xy: (Option<f32>, Option<f32>),
    right: bool,
    held: &[Modifier],
) -> Result<Start, String> {
    let pos = visible(ctx, Pos2::new(xy.0, xy.1))?;
    let steps = pointer_steps(ctx, action, pos, to_xy, right, modifiers(held))?;
    Ok(Start::run(settled(steps)))
}

fn agent_scroll(ctx: &egui::Context, x: f32, y: f32, dx: f32, dy: f32) -> Result<Start, String> {
    let pos = visible(ctx, Pos2::new(x, y))?;
    Ok(Start::run(settled(vec![
        Step::Input(vec![egui::Event::PointerMoved(pos)], egui::Modifiers::NONE),
        Step::Input(
            vec![egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(dx, dy),
                modifiers: egui::Modifiers::NONE,
            }],
            egui::Modifiers::NONE,
        ),
    ])))
}

/// How a pointer clicks a control. Without one, the control takes its own
/// action.
struct PointerClick {
    right: bool,
    double: bool,
    held: egui::Modifiers,
}

fn agent_click(
    ctx: &egui::Context,
    node: UiNode,
    viewport: egui::ViewportId,
    pointer: Option<PointerClick>,
) -> Result<Start, String> {
    let steps = if let Some(click) = pointer {
        let pos = pointer_target(ctx, &node, viewport)?;
        click_steps(pos, click.right, click.double, click.held)
    } else if node.clickable {
        // A click of a person takes focus from the control that
        // had it. The action does not, so the driver does it.
        vec![
            Step::Defocus(node.id.clone()),
            action(&node, accesskit::Action::Click, None),
        ]
    } else {
        return Err(format!(
            "\"{}\" does not take a click. Add pointer=true to click at its position.",
            node.label
        ));
    };
    Ok(Start::Run {
        steps: settled(steps),
        clips: Vec::new(),
        control: Some(node.id),
        viewport,
    })
}

fn agent_wait(ms: Option<u64>, idle: bool, timeout_ms: Option<u64>) -> Result<Start, String> {
    let wait = if idle {
        timeout_ms.unwrap_or(120_000)
    } else {
        ms.unwrap_or(0)
    };
    Ok(Start::run(vec![Step::Until {
        at: wait_deadline(Instant::now(), wait)?,
        idle,
    }]))
}

fn exclude_preset_mask(exclude: &[usize]) -> Result<u64, String> {
    let mut mask = 0_u64;
    for &preset in exclude {
        if preset >= VISUALIZER_PRESETS {
            let last = VISUALIZER_PRESETS - 1;
            return Err(format!(
                "Unknown preset \"{preset}\". Use 0 through {last}."
            ));
        }
        mask |= 1_u64 << preset;
    }
    Ok(mask)
}

fn parse_visualizer_mode(
    mode: &str,
) -> Result<mixjam_techno::application::options::VisualizerMode, String> {
    use mixjam_techno::application::options::VisualizerMode;
    const MODES: &[(&str, VisualizerMode)] = &[
        ("analyzer", VisualizerMode::Analyzer),
        ("sample", VisualizerMode::Sample),
        ("party", VisualizerMode::Party),
    ];
    MODES
        .iter()
        .find(|(name, _)| mode.eq_ignore_ascii_case(name))
        .map(|(_, val)| *val)
        .ok_or_else(|| {
            format!("Unknown visualizer mode \"{mode}\". Use analyzer, sample, or party.")
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wait_ends_at_its_deadline_and_an_unholdable_wait_is_an_error() {
        let now = Instant::now();
        assert_eq!(wait_deadline(now, 0), Ok(now));
        assert_eq!(
            wait_deadline(now, 1_500),
            Ok(now + Duration::from_millis(1_500))
        );
        // The longest wait a request can name must never panic the window.
        match wait_deadline(now, u64::MAX) {
            Ok(at) => assert!(at > now),
            Err(error) => assert_eq!(error, "Wait is too long."),
        }
    }
}
