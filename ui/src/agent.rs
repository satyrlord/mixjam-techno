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

pub(super) struct Driver {
    server: Server,
    job: Option<Job>,
}

/// A request that needs frames to run. It replies when its steps are done.
struct Job {
    respond: Responder,
    steps: VecDeque<Step>,
    clips: Vec<u64>,
    /// The id of the control to report.
    control: Option<String>,
    viewport: egui::ViewportId,
    started: Instant,
}

const CHILD_TIMEOUT: Duration = Duration::from_secs(10);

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
        viewport: egui::ViewportId,
    },
}

impl Start {
    fn run(steps: Vec<Step>) -> Self {
        Self::Run {
            steps,
            clips: Vec::new(),
            control: None,
            viewport: egui::ViewportId::ROOT,
        }
    }
}

/// Keep the controls and focus of each finished frame in the egui plugin.
/// The raw input hook runs before egui switches to the input's viewport.
#[derive(Default)]
struct TreeTap {
    root: Vec<UiNode>,
    root_focus: Option<accesskit::NodeId>,
    visualizer: Vec<UiNode>,
    visualizer_id: Option<egui::ViewportId>,
    capture: egui::ViewportId,
    defocus: Option<String>,
}

impl TreeTap {
    fn sync_visualizer(&mut self, viewport: Option<egui::ViewportId>) {
        if self.visualizer_id != viewport {
            self.visualizer_id = viewport;
            self.visualizer.clear();
        }
    }
}

impl egui::Plugin for TreeTap {
    fn debug_name(&self) -> &'static str {
        "mixjam-agent-tree"
    }

    fn on_begin_pass(&mut self, ctx: &egui::Context) {
        if let Some(keep) = self.defocus.take() {
            defocus_other(ctx, &keep);
        }
    }

    fn on_end_pass(&mut self, ctx: &egui::Context) {
        self.capture = ctx.viewport_id();
    }

    fn output_hook(&mut self, output: &mut egui::FullOutput) {
        let Some(update) = &output.platform_output.accesskit_update else {
            return;
        };
        if self.capture == egui::ViewportId::ROOT {
            self.root = nodes(update);
            self.root_focus = Some(update.focus);
        } else if self.visualizer_id == Some(self.capture) {
            self.visualizer = scoped_nodes(update, "Visualizer");
        }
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
        ctx.add_plugin(TreeTap::default());
        let ctx = ctx.clone();
        server.set_waker(move || ctx.request_repaint_of(egui::ViewportId::ROOT));
        self.agent = Some(Driver { server, job: None });
    }

    /// Take new requests on the main window. Only the target viewport can
    /// consume the input steps of a request in progress.
    pub(super) fn agent_frame(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        let Some(driver) = self.agent.as_mut() else {
            return;
        };
        let mut job = driver.job.take();
        // The platform adapter turns the tree off when no screen reader runs.
        ctx.enable_accesskit();
        ctx.with_plugin(|tap: &mut TreeTap| tap.sync_visualizer(self.active_visualizer_viewport()));
        while self.run_next_agent_iteration(ctx, input, &mut job) {}
        if let Some(driver) = self.agent.as_mut() {
            driver.job = job;
        }
    }

    pub(super) fn agent_keep_alive(&self, ctx: &egui::Context) {
        if let Some(job) = self.agent.as_ref().and_then(|driver| driver.job.as_ref()) {
            let predicted = ctx.input(|i| i.predicted_dt).clamp(0.0, 0.1);
            ctx.request_repaint_after_for(Duration::from_secs_f32(predicted + 0.016), job.viewport);
            if job.viewport != egui::ViewportId::ROOT {
                // A minimized or stalled child may never draw the next frame.
                let remaining = CHILD_TIMEOUT.saturating_sub(job.started.elapsed());
                ctx.request_repaint_after_for(remaining, egui::ViewportId::ROOT);
            }
        }
    }

    pub(super) fn active_visualizer_viewport(&self) -> Option<egui::ViewportId> {
        self.visualizer
            .open
            .then(|| visualizer::visualizer_viewport_id(self.visualizer.generation))
    }

    pub(super) fn target_viewport(&self, node: &UiNode) -> egui::ViewportId {
        if node.window.as_deref() == Some("Visualizer") {
            self.active_visualizer_viewport()
                .unwrap_or(egui::ViewportId::ROOT)
        } else {
            egui::ViewportId::ROOT
        }
    }

    fn child_job_error(
        &self,
        ctx: &egui::Context,
        input: &egui::RawInput,
        job: &Job,
    ) -> Option<String> {
        if self.active_visualizer_viewport() != Some(job.viewport) {
            return Some("The Visualizer window closed during the request.".into());
        }
        if let Some(modal) = self.blocking_modal(ctx) {
            return Some(format!(
                "Visualizer controls are disabled while the {modal} modal is open."
            ));
        }
        if let Some(info) = input.viewports.get(&job.viewport) {
            if info.close_requested() {
                return Some("The Visualizer window is closing.".into());
            }
            if info.minimized == Some(true) {
                return Some(
                    "Restore the minimized Visualizer window before using its controls.".into(),
                );
            }
        }
        (job.started.elapsed() >= CHILD_TIMEOUT)
            .then(|| "The Visualizer window did not finish the request in time.".into())
    }

    fn run_next_agent_iteration(
        &mut self,
        ctx: &egui::Context,
        input: &mut egui::RawInput,
        job: &mut Option<Job>,
    ) -> bool {
        let root = egui::ViewportId::ROOT;
        let Some(mut current) = job.take() else {
            if input.viewport_id == root {
                *job = self.start_next_agent_job(ctx);
            }
            return job.is_some();
        };
        if current.viewport != root
            && let Some(error) = self.child_job_error(ctx, input, &current)
        {
            current.respond.send(Err(error));
            ctx.request_repaint_of(root);
            return false;
        }
        if current.viewport != input.viewport_id {
            ctx.request_repaint_of(current.viewport);
            *job = Some(current);
            return false;
        }
        // The window closes after this frame. Reply while one still runs.
        if self.files.allow_close {
            current.steps.clear();
        }
        let Some(step) = current.steps.pop_front() else {
            return self.finish_agent_steps(ctx, current, job);
        };
        self.execute_job_step(ctx, input, current, step, job)
    }

    fn finish_agent_steps(
        &self,
        ctx: &egui::Context,
        mut current: Job,
        job: &mut Option<Job>,
    ) -> bool {
        if current.viewport != egui::ViewportId::ROOT {
            // Apply pending edits and draw any requested dialog before replying.
            current.viewport = egui::ViewportId::ROOT;
            current.steps.extend([Step::Idle, Step::Idle]);
            ctx.request_repaint_of(current.viewport);
            *job = Some(current);
            return false;
        }
        let outcome = self.agent_outcome(ctx, current.clips, current.control);
        current.respond.send(Ok(Body::Done(Box::new(outcome))));
        true
    }

    fn execute_job_step(
        &mut self,
        ctx: &egui::Context,
        input: &mut egui::RawInput,
        mut current: Job,
        step: Step,
        job: &mut Option<Job>,
    ) -> bool {
        // Text fields ignore keys while the window is in the background.
        input.focused = true;
        let flow = self.advance_agent_step(ctx, input, current.viewport, &mut current.steps, step);
        if let StepFlow::Reply(result) = flow {
            current.respond.send(*result);
            ctx.request_repaint_of(egui::ViewportId::ROOT);
            return false;
        }
        *job = Some(current);
        matches!(flow, StepFlow::Continue)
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
                    viewport,
                }) => {
                    return Some(Job {
                        respond,
                        started: Instant::now(),
                        steps: steps.into(),
                        clips,
                        control,
                        viewport,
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
        viewport: egui::ViewportId,
        steps: &mut VecDeque<Step>,
        step: Step,
    ) -> StepFlow {
        match step {
            Step::Input(events, held) => {
                input.events.extend(events);
                if held != egui::Modifiers::NONE {
                    input.modifiers = held;
                }
                ctx.request_repaint_of(viewport);
                StepFlow::Break
            }
            Step::Idle => {
                ctx.request_repaint_of(viewport);
                StepFlow::Break
            }
            Step::Pick { value, known } => self.step_pick(ctx, viewport, &value, &known, steps),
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
            Step::Defocus(keep) => {
                ctx.with_plugin(|tap: &mut TreeTap| tap.defocus = Some(keep));
            }
            _ => {}
        }
        StepFlow::Continue
    }

    fn step_pick(
        &self,
        ctx: &egui::Context,
        viewport: egui::ViewportId,
        value: &str,
        known: &BTreeSet<String>,
        steps: &mut VecDeque<Step>,
    ) -> StepFlow {
        let options: Vec<UiNode> = self
            .viewport_nodes(ctx, viewport)
            .into_iter()
            .filter(|node| {
                node.enabled
                    && node.clickable
                    && !node.label.is_empty()
                    && !known.contains(&node.id)
            })
            .collect();
        match find_pick_option(&options, value) {
            Some(option) => {
                steps.push_front(action(option, accesskit::Action::Click, None));
                StepFlow::Continue
            }
            None => {
                egui::Popup::close_all(ctx);
                ctx.request_repaint_of(viewport);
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

    fn step_until(
        &self,
        ctx: &egui::Context,
        at: Instant,
        idle: bool,
        steps: &mut VecDeque<Step>,
    ) -> StepFlow {
        let busy = self.status_busy() || self.session.editor_loading();
        let now = Instant::now();
        if (idle && !busy) || (!idle && now >= at) {
            ctx.request_repaint();
            return StepFlow::Continue;
        }
        if idle && now >= at {
            return StepFlow::Reply(Box::new(Err(
                "Loading or export did not finish in time. Send wait again.".to_string(),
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
