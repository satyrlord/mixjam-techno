//! Agent driver. It turns requests from the control channel into the input
//! and commands that a person at the window produces, and reports what the
//! window then shows. Song changes still go through the session.
use super::*;
use eframe::egui::accesskit;
use mixjam_techno::application::agent::{
    self as wire, ArrangementView, Body, Modifier, Outcome, PathPromptView, PointerAction, Request,
    Responder, Selection, Server, StateView, Status, Tools, UiNode, Value,
};
use std::{
    collections::{HashMap, VecDeque},
    sync::Mutex,
    time::{Duration, Instant},
};
#[path = "agent/request.rs"]
mod request;
#[path = "agent/state.rs"]
mod state;
#[path = "agent/tree.rs"]
mod tree;
pub(super) use tree::nodes;
use tree::*;

/// The controls of the last finished frame, shared with the output tap.
type Tree = Arc<Mutex<Vec<UiNode>>>;

pub(super) struct Driver {
    server: Server,
    tree: Tree,
    tapped: bool,
    job: Option<Job>,
}

/// A request that needs frames to run. It replies when its steps are done.
struct Job {
    respond: Responder,
    steps: VecDeque<Step>,
    clips: Vec<u64>,
    /// The id of the control to report.
    control: Option<String>,
}

enum Step {
    /// Events for one frame, with the modifier keys held during it.
    Input(Vec<egui::Event>, egui::Modifiers),
    /// A frame without agent input, so that the window shows the result.
    Idle,
    /// Click the item that an opened combo box added to the controls.
    Pick {
        value: String,
        known: BTreeSet<String>,
    },
    ClosePopups,
    /// Take the keyboard focus from the focused control, unless it is the
    /// control with this id, as a pointer click on another control does.
    Defocus(String),
    Shoot {
        path: PathBuf,
        visualizer: bool,
    },
    Shot {
        path: PathBuf,
        deadline: Instant,
        visualizer: bool,
    },
    Until {
        at: Instant,
        idle: bool,
    },
}

enum Start {
    Reply(Body),
    Run {
        steps: Vec<Step>,
        clips: Vec<u64>,
        control: Option<String>,
    },
}

impl Start {
    fn run(steps: Vec<Step>) -> Self {
        Self::Run {
            steps,
            clips: Vec::new(),
            control: None,
        }
    }
}

/// Copies each ROOT frame's accessibility tree for the driver.
struct TreeTap {
    tree: Tree,
    capture: bool,
}

impl egui::Plugin for TreeTap {
    fn debug_name(&self) -> &'static str {
        "mixjam-agent-tree"
    }

    fn on_end_pass(&mut self, ctx: &egui::Context) {
        self.capture = ctx.viewport_id() == egui::ViewportId::ROOT;
    }

    fn output_hook(&mut self, output: &mut egui::FullOutput) {
        if self.capture
            && let Some(update) = &output.platform_output.accesskit_update
            && let Ok(mut tree) = self.tree.lock()
        {
            *tree = nodes(update);
        }
    }
}

impl Driver {
    pub(super) fn new(server: Server) -> Self {
        Self {
            server,
            tree: Tree::default(),
            tapped: false,
            job: None,
        }
    }

    fn nodes(&self) -> Vec<UiNode> {
        self.tree
            .lock()
            .map(|tree| tree.clone())
            .unwrap_or_default()
    }
}

fn modifiers(held: &[Modifier]) -> egui::Modifiers {
    let mut modifiers = egui::Modifiers::NONE;
    for modifier in held {
        match modifier {
            Modifier::Ctrl => {
                modifiers.ctrl = true;
                modifiers.command = true;
            }
            Modifier::Shift => modifiers.shift = true,
            Modifier::Alt => modifiers.alt = true,
        }
    }
    modifiers
}

fn action(node: &UiNode, action: accesskit::Action, data: Option<accesskit::ActionData>) -> Step {
    // `find` returns only ids that `nodes` wrote in this form.
    let target = accesskit::NodeId(node.id[1..].parse().unwrap_or_default());
    Step::Input(
        vec![egui::Event::AccessKitActionRequest(
            accesskit::ActionRequest {
                action,
                target,
                data,
            },
        )],
        egui::Modifiers::NONE,
    )
}

fn key_steps(key: egui::Key, modifiers: egui::Modifiers) -> [Step; 2] {
    [true, false].map(|pressed| {
        Step::Input(
            vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            }],
            modifiers,
        )
    })
}

fn button(pos: Pos2, right: bool, pressed: bool, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: if right {
            egui::PointerButton::Secondary
        } else {
            egui::PointerButton::Primary
        },
        pressed,
        modifiers,
    }
}

fn press(pos: Pos2, right: bool, held: egui::Modifiers) -> Step {
    Step::Input(
        vec![
            egui::Event::PointerMoved(pos),
            button(pos, right, true, held),
        ],
        held,
    )
}

fn release(pos: Pos2, right: bool, held: egui::Modifiers) -> Step {
    Step::Input(vec![button(pos, right, false, held)], held)
}

fn click_steps(pos: Pos2, right: bool, double: bool, held: egui::Modifiers) -> Vec<Step> {
    (0..if double { 2 } else { 1 })
        .flat_map(|_| [press(pos, right, held), release(pos, right, held)])
        .collect()
}

fn settled(mut steps: Vec<Step>) -> Vec<Step> {
    steps.extend([Step::Idle, Step::Idle]);
    steps
}

fn truth(value: &Value) -> Result<bool, String> {
    match value {
        Value::Bool(value) => Ok(*value),
        Value::Text(text) if text.eq_ignore_ascii_case("true") => Ok(true),
        Value::Text(text) if text.eq_ignore_ascii_case("false") => Ok(false),
        _ => Err("This control needs value=true or value=false.".into()),
    }
}

fn rect_view(rect: Rect) -> [f32; 4] {
    [rect.left(), rect.top(), rect.width(), rect.height()]
}

impl MixJamApp {
    /// Let agents drive this window through `server`.
    pub fn attach_agent(&mut self, server: Server, ctx: &egui::Context) {
        let ctx = ctx.clone();
        server.set_waker(move || ctx.request_repaint());
        self.agent = Some(Driver::new(server));
    }

    /// Run before each frame: take requests, and add the input of the request
    /// in progress to the frame.
    pub(super) fn agent_frame(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        if input.viewport_id != egui::ViewportId::ROOT {
            return;
        }
        let Some(driver) = self.agent.as_mut() else {
            return;
        };
        if !driver.tapped {
            ctx.add_plugin(TreeTap {
                tree: driver.tree.clone(),
                capture: true,
            });
            driver.tapped = true;
        }
        // The platform adapter turns the tree off when no screen reader runs.
        ctx.enable_accesskit();
        let mut job = driver.job.take();
        while self.run_next_agent_iteration(ctx, input, &mut job) {}
        if let Some(driver) = self.agent.as_mut() {
            driver.job = job;
        }
    }

    pub(super) fn agent_keep_alive(&self, ctx: &egui::Context) {
        if self
            .agent
            .as_ref()
            .is_some_and(|driver| driver.job.is_some())
        {
            let predicted = ctx.input(|i| i.predicted_dt).clamp(0.0, 0.1);
            ctx.request_repaint_after_for(
                Duration::from_secs_f32(predicted + 0.016),
                egui::ViewportId::ROOT,
            );
        }
    }

    fn run_next_agent_iteration(
        &mut self,
        ctx: &egui::Context,
        input: &mut egui::RawInput,
        job: &mut Option<Job>,
    ) -> bool {
        let Some(mut current) = job.take() else {
            *job = self.start_next_agent_job(ctx);
            return job.is_some();
        };
        // The window closes after this frame. Reply while one still runs.
        if self.files.allow_close {
            current.steps.clear();
        }
        let Some(step) = current.steps.pop_front() else {
            let outcome = self.agent_outcome(ctx, current.clips, current.control);
            current.respond.send(Ok(Body::Done(Box::new(outcome))));
            return true;
        };
        // Text fields ignore keys while the window is in the background.
        input.focused = true;
        match self.advance_agent_step(ctx, input, &mut current.steps, step) {
            StepFlow::Continue => {
                *job = Some(current);
                true
            }
            StepFlow::Break => {
                *job = Some(current);
                false
            }
            StepFlow::Reply(result) => {
                current.respond.send(*result);
                true
            }
        }
    }

    fn start_next_agent_job(&mut self, ctx: &egui::Context) -> Option<Job> {
        loop {
            let (request, respond) = self.agent.as_ref()?.server.next()?;
            match self.agent_start(ctx, request) {
                Ok(Start::Reply(body)) => respond.send(Ok(body)),
                Ok(Start::Run {
                    steps,
                    clips,
                    control,
                }) => {
                    return Some(Job {
                        respond,
                        steps: steps.into(),
                        clips,
                        control,
                    });
                }
                Err(error) => respond.send(Err(error)),
            }
        }
    }

    fn advance_agent_step(
        &mut self,
        ctx: &egui::Context,
        input: &mut egui::RawInput,
        steps: &mut VecDeque<Step>,
        step: Step,
    ) -> StepFlow {
        match step {
            Step::Input(events, held) => {
                input.events.extend(events);
                if held != egui::Modifiers::NONE {
                    input.modifiers = held;
                }
                ctx.request_repaint();
                StepFlow::Break
            }
            Step::Idle => {
                ctx.request_repaint();
                StepFlow::Break
            }
            Step::Pick { value, known } => self.step_pick(ctx, &value, &known, steps),
            Step::ClosePopups | Step::Defocus(..) => self.advance_simple_step(ctx, step),
            Step::Shoot { path, visualizer } => {
                self.begin_shot_step(ctx, path, visualizer, steps);
                StepFlow::Break
            }
            Step::Shot {
                path,
                deadline,
                visualizer,
            } => self.complete_shot_step(ctx, input, &path, deadline, visualizer, steps),
            Step::Until { at, idle } => self.step_until(ctx, at, idle, steps),
        }
    }

    fn advance_simple_step(&self, ctx: &egui::Context, step: Step) -> StepFlow {
        match step {
            Step::ClosePopups => egui::Popup::close_all(ctx),
            Step::Defocus(keep) => defocus_other(ctx, &keep),
            _ => {}
        }
        StepFlow::Continue
    }

    fn step_pick(
        &self,
        ctx: &egui::Context,
        value: &str,
        known: &BTreeSet<String>,
        steps: &mut VecDeque<Step>,
    ) -> StepFlow {
        let options: Vec<UiNode> = self
            .agent_nodes(ctx)
            .into_iter()
            .filter(|node| node.clickable && !node.label.is_empty() && !known.contains(&node.id))
            .collect();
        match find_pick_option(&options, value) {
            Some(option) => {
                steps.push_front(action(option, accesskit::Action::Click, None));
                StepFlow::Continue
            }
            None => {
                egui::Popup::close_all(ctx);
                ctx.request_repaint();
                let choices = options
                    .iter()
                    .map(|node| node.label.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                StepFlow::Reply(Box::new(Err(format!(
                    "This control has no choice \"{value}\". Its choices are: {choices}."
                ))))
            }
        }
    }

    fn begin_shot_step(
        &mut self,
        ctx: &egui::Context,
        path: PathBuf,
        visualizer: bool,
        steps: &mut VecDeque<Step>,
    ) {
        if visualizer {
            self.request_visualizer_screenshot(ctx);
        } else {
            ctx.send_viewport_cmd_to(
                egui::ViewportId::ROOT,
                egui::ViewportCommand::Screenshot(egui::UserData::default()),
            );
        }
        steps.push_front(Step::Shot {
            path,
            deadline: Instant::now() + Duration::from_secs(10),
            visualizer,
        });
        ctx.request_repaint_of(egui::ViewportId::ROOT);
    }

    fn complete_shot_step(
        &self,
        ctx: &egui::Context,
        input: &egui::RawInput,
        path: &Path,
        deadline: Instant,
        visualizer: bool,
        steps: &mut VecDeque<Step>,
    ) -> StepFlow {
        let image = if visualizer {
            self.take_visualizer_screenshot()
        } else {
            input.events.iter().find_map(|event| match event {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        };
        if let Some(result) = finish_shot_step(
            image,
            path,
            ctx.pixels_per_point(),
            deadline,
            visualizer,
            steps,
        ) {
            return StepFlow::Reply(Box::new(result));
        }
        ctx.request_repaint_of(egui::ViewportId::ROOT);
        StepFlow::Break
    }

    fn is_agent_busy(&self) -> bool {
        self.session.wave_scan().is_some()
            || self.session.is_exporting()
            || self.is_video_exporting()
    }

    fn step_until(
        &self,
        ctx: &egui::Context,
        at: Instant,
        idle: bool,
        steps: &mut VecDeque<Step>,
    ) -> StepFlow {
        let busy = self.is_agent_busy();
        let now = Instant::now();
        if (idle && !busy) || (!idle && now >= at) {
            ctx.request_repaint();
            return StepFlow::Continue;
        }
        if idle && now >= at {
            return StepFlow::Reply(Box::new(Err(
                "The scan or export did not finish in time. Send wait again.".to_string(),
            )));
        }
        steps.push_front(Step::Until { at, idle });
        ctx.request_repaint_after(if idle {
            Duration::from_millis(50)
        } else {
            at - now
        });
        StepFlow::Break
    }
}

enum StepFlow {
    Continue,
    Break,
    Reply(Box<Result<Body, String>>),
}

fn defocus_other(ctx: &egui::Context, keep: &str) {
    ctx.memory_mut(|memory| {
        if let Some(focused) = memory.focused()
            && format!("#{}", focused.value()) != keep
        {
            memory.surrender_focus(focused);
        }
    });
}

fn find_pick_option<'a>(options: &'a [UiNode], value: &str) -> Option<&'a UiNode> {
    let worded = || {
        let mut found = options.iter().filter(|node| {
            node.label
                .split_whitespace()
                .any(|word| word.eq_ignore_ascii_case(value))
        });
        found.next().filter(|_| found.next().is_none())
    };
    options
        .iter()
        .find(|node| node.label == value)
        .or_else(|| {
            options
                .iter()
                .find(|node| node.label.eq_ignore_ascii_case(value))
        })
        .or_else(worded)
}

fn finish_shot_step(
    image: Option<Arc<egui::ColorImage>>,
    path: &Path,
    pixels_per_point: f32,
    deadline: Instant,
    visualizer: bool,
    steps: &mut VecDeque<Step>,
) -> Option<Result<Body, String>> {
    match image {
        Some(image) => Some(capture::write_png(path, &image).map(|()| Body::Screenshot {
            width: image.width(),
            height: image.height(),
            pixels_per_point,
            path: path.to_path_buf(),
        })),
        None if Instant::now() > deadline => {
            Some(Err("The window did not return a screenshot.".into()))
        }
        None => {
            steps.push_front(Step::Shot {
                path: path.to_path_buf(),
                deadline,
                visualizer,
            });
            None
        }
    }
}

#[cfg(test)]
#[path = "agent/tests.rs"]
mod tests;
