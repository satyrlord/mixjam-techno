//! Separate operating-system Visualizer window (Analyzer, Sample, and Party modes).

use super::*;
use mixjam_techno::application::analysis::{BeatClock, VisualizerSnapshot};
use mixjam_techno::application::options::{
    MeterDisplayRate, Theme, VisualizerMode, VisualizerOptions,
};
use mixjam_techno::application::{LiveBeatClock, LiveTrackPeaks, SampleTrackMap, TRACK_COUNT};
use std::sync::Mutex;
use std::time::Instant;

#[path = "visualizer/analyzer.rs"]
pub(super) mod analyzer;
#[path = "visualizer/flash.rs"]
mod flash;
#[path = "visualizer/keys.rs"]
mod keys;
#[path = "visualizer/party.rs"]
pub(super) mod party;
#[path = "visualizer/placement.rs"]
mod placement;
#[path = "visualizer/sample.rs"]
pub(super) mod sample;
#[path = "visualizer/shaders.rs"]
mod shaders;

pub(super) struct VisualizerWindow {
    pub(super) open: bool,
    pub(super) generation: u64,
    pub(super) shared: Arc<Mutex<VisualizerShared>>,
    party: Arc<Mutex<party::PartyGlHost>>,
    sample_overlay: Arc<Mutex<sample::SampleOverlayState>>,
    placement: placement::Placement,
    last_playing: bool,
    last_mode: VisualizerMode,
}

impl Default for VisualizerWindow {
    fn default() -> Self {
        Self {
            open: false,
            generation: 0,
            shared: Arc::new(Mutex::new(VisualizerShared::default())),
            party: Arc::new(Mutex::new(party::PartyGlHost::default())),
            sample_overlay: Arc::new(Mutex::new(sample::SampleOverlayState::default())),
            placement: placement::Placement::default(),
            last_playing: false,
            last_mode: VisualizerMode::Analyzer,
        }
    }
}

impl VisualizerWindow {
    pub(super) fn destroy_party_gl(&self, gl: &eframe::glow::Context) {
        if let Ok(mut host) = self.party.lock() {
            host.destroy(gl);
        }
    }
}

pub(super) struct VisualizerShared {
    pub(super) open: bool,
    pub(super) options: VisualizerOptions,
    pub(super) theme: Theme,
    pub(super) reduced_rate: bool,
    pub(super) playing_mix: bool,
    pub(super) frozen: bool,
    pub(super) snapshot: Arc<VisualizerSnapshot>,
    pub(super) live_snapshot: Option<Arc<Mutex<Arc<VisualizerSnapshot>>>>,
    pub(super) live_clock: Option<LiveBeatClock>,
    pub(super) live_track_peaks: Option<LiveTrackPeaks>,
    pub(super) beat_clock: BeatClock,
    pub(super) sample_map: Arc<SampleTrackMap>,
    /// The window's latest place, which the options do not hold at once.
    pub(super) window_rect: Option<[f32; 4]>,
    pub(super) pending_fullscreen: Option<bool>,
    pub(super) pending_screenshot: bool,
    pub(super) request_close: bool,
    pub(super) request_play_pause: bool,
    pub(super) request_reset: bool,
    pub(super) request_toggle_freeze: bool,
    pub(super) options_dirty: bool,
    pub(super) captured_screenshot: Option<Arc<egui::ColorImage>>,
}

impl Default for VisualizerShared {
    fn default() -> Self {
        Self {
            open: false,
            options: VisualizerOptions::default(),
            theme: Theme::Studio,
            reduced_rate: false,
            playing_mix: false,
            frozen: false,
            snapshot: Arc::new(VisualizerSnapshot::default()),
            live_snapshot: None,
            live_clock: None,
            live_track_peaks: None,
            beat_clock: BeatClock::default(),
            sample_map: Arc::new(SampleTrackMap::default()),
            window_rect: None,
            pending_fullscreen: None,
            pending_screenshot: false,
            request_close: false,
            request_play_pause: false,
            request_reset: false,
            request_toggle_freeze: false,
            options_dirty: false,
            captured_screenshot: None,
        }
    }
}

impl MixJamApp {
    pub(super) fn toggle_visualizer_window(&mut self, ctx: &egui::Context) {
        if self.visualizer.open {
            self.close_visualizer_window();
        } else if let Err(error) = self.open_visualizer_window(ctx, None, None, None) {
            self.error(error);
        }
    }

    /// Open the window, or change the open one. `None` keeps what it has.
    pub(super) fn open_visualizer_window(
        &mut self,
        ctx: &egui::Context,
        mode: Option<VisualizerMode>,
        fullscreen: Option<bool>,
        preset: Option<usize>,
    ) -> Result<(), String> {
        if !self.visualizer.open {
            self.session.open_visualizer()?;
            self.start_visualizer_window();
        }
        self.commit_visualizer_edits();
        self.apply_visualizer_open_overrides(mode, preset);
        self.sync_visualizer_shared();
        if let Ok(mut shared) = self.visualizer.shared.lock()
            && fullscreen.is_some()
        {
            shared.pending_fullscreen = fullscreen;
        }
        ctx.request_repaint();
        Ok(())
    }

    /// Give the window a new viewport at its saved place.
    fn start_visualizer_window(&mut self) {
        self.visualizer.generation = self.visualizer.generation.wrapping_add(1);
        self.visualizer.open = true;
        self.visualizer.placement.initial = self
            .session
            .options()
            .visualizer
            .window_rect
            .filter(|&rect| placement::on_a_monitor(rect));
        if let Ok(mut overlay) = self.visualizer.sample_overlay.lock() {
            *overlay = sample::SampleOverlayState::default();
        }
        if let Ok(mut shared) = self.visualizer.shared.lock() {
            *shared = VisualizerShared::default();
        }
    }

    fn apply_visualizer_open_overrides(
        &mut self,
        mode: Option<VisualizerMode>,
        preset: Option<usize>,
    ) {
        let mut opts = self.session.options().visualizer.clone();
        opts.mode = mode.unwrap_or(opts.mode);
        if let Some(preset) = preset {
            opts.party_preset = preset % shaders::PRESET_COUNT;
            if let Ok(mut host) = self.visualizer.party.lock() {
                host.jump_preset(opts.party_preset);
            }
        }
        if opts != self.session.options().visualizer {
            self.remember_visualizer(opts);
        }
    }

    pub(super) fn close_visualizer_window(&mut self) {
        self.commit_visualizer_window();
        self.visualizer.open = false;
        self.visualizer.placement = placement::Placement::default();
        self.session.close_visualizer();
        if let Ok(mut shared) = self.visualizer.shared.lock() {
            *shared = VisualizerShared::default();
        }
    }

    /// Put the window's edits and its place in the options now.
    pub(super) fn commit_visualizer_window(&mut self) {
        self.commit_visualizer_edits();
        self.commit_visualizer_rect();
    }

    /// Put what the person changed in the window in the options.
    fn commit_visualizer_edits(&mut self) {
        let edited = self.visualizer.shared.lock().ok().and_then(|mut shared| {
            std::mem::take(&mut shared.options_dirty).then(|| shared.options.clone())
        });
        if let Some(mut options) = edited {
            options.window_rect = self.session.options().visualizer.window_rect;
            self.remember_visualizer(options);
        }
    }

    fn remember_visualizer(&mut self, options: VisualizerOptions) {
        if let Err(error) = self.session.remember_visualizer_options(options) {
            self.error(error);
        }
    }

    /// Why the window cannot give a screenshot now, if it cannot.
    pub(super) fn visualizer_screenshot_blocker(
        &self,
        ctx: &egui::Context,
    ) -> Option<&'static str> {
        if !self.visualizer.open {
            return Some("The Visualizer window is not open.");
        }
        let id = visualizer_viewport_id(self.visualizer.generation);
        let minimized = ctx.input(|i| i.raw.viewports.get(&id)?.minimized);
        (minimized == Some(true))
            .then_some("The Visualizer window is minimized. Restore it before a screenshot.")
    }

    pub(super) fn request_visualizer_screenshot(&mut self, ctx: &egui::Context) {
        let vp_id = visualizer_viewport_id(self.visualizer.generation);
        if let Ok(mut shared) = self.visualizer.shared.lock() {
            shared.captured_screenshot = None;
            shared.pending_screenshot = true;
        }
        ctx.request_repaint_of(vp_id);
    }

    pub(super) fn take_visualizer_screenshot(&self) -> Option<Arc<egui::ColorImage>> {
        self.visualizer
            .shared
            .lock()
            .ok()
            .and_then(|mut shared| shared.captured_screenshot.take())
    }

    pub(super) fn draw_visualizer(&mut self, ctx: &egui::Context) {
        self.apply_visualizer_requests();
        self.cleanup_inactive_party_gl(ctx);
        if !self.visualizer.open {
            return;
        }
        self.save_settled_visualizer_rect(ctx);
        self.sync_visualizer_shared();
        let generation = self.visualizer.generation;
        let vp_id = visualizer_viewport_id(generation);
        let playing_now = self.session.playing_mix();
        let mode_now = self.session.options().visualizer.mode;
        if playing_now != self.visualizer.last_playing || mode_now != self.visualizer.last_mode {
            self.visualizer.last_playing = playing_now;
            self.visualizer.last_mode = mode_now;
            ctx.request_repaint_of(vp_id);
        }
        let builder = placement::viewport_builder(self.visualizer.placement.initial);
        let shared = Arc::clone(&self.visualizer.shared);
        let party = Arc::clone(&self.visualizer.party);
        let sample_overlay = Arc::clone(&self.visualizer.sample_overlay);
        ctx.show_viewport_deferred(vp_id, builder, move |vp_ctx, _class| {
            run_visualizer_viewport(vp_ctx, &shared, &party, &sample_overlay, generation);
        });
    }

    fn cleanup_inactive_party_gl(&self, ctx: &egui::Context) {
        let keep_gl = self.visualizer.open
            && matches!(
                self.session.options().visualizer.mode,
                VisualizerMode::Party | VisualizerMode::Sample
            );
        if keep_gl {
            return;
        }
        let has_res = self
            .visualizer
            .party
            .lock()
            .is_ok_and(|host| host.has_gl_resources());
        if !has_res {
            return;
        }
        let party = Arc::clone(&self.visualizer.party);
        let callback = eframe::egui_glow::CallbackFn::new(move |_info, painter| {
            if let Ok(mut host) = party.lock() {
                host.destroy(painter.gl());
            }
        });
        let rect = Rect::from_min_size(ctx.content_rect().min, egui::Vec2::splat(1.0));
        ctx.layer_painter(egui::LayerId::background())
            .add(egui::PaintCallback {
                rect,
                callback: Arc::new(callback),
            });
    }

    fn apply_visualizer_requests(&mut self) {
        self.commit_visualizer_edits();
        let Some(pending) = self.take_visualizer_requests() else {
            return;
        };
        if pending.reset {
            self.session.reset_visualizer_analyzer();
        }
        if pending.toggle_freeze {
            self.session
                .set_visualizer_frozen(!self.session.visualizer_frozen());
        }
        if pending.play_pause {
            self.toggle_play_pause_command();
        }
        if pending.close {
            self.close_visualizer_window();
        }
    }

    fn take_visualizer_requests(&self) -> Option<PendingVisualizerRequests> {
        let mut shared = self.visualizer.shared.lock().ok()?;
        Some(PendingVisualizerRequests {
            close: std::mem::take(&mut shared.request_close),
            play_pause: std::mem::take(&mut shared.request_play_pause),
            reset: std::mem::take(&mut shared.request_reset),
            toggle_freeze: std::mem::take(&mut shared.request_toggle_freeze),
        })
    }

    fn sync_visualizer_shared(&mut self) {
        let snapshot = self.session.visualizer_snapshot();
        let live_snapshot = self.session.visualizer_live_snapshot();
        let live_clock = self.session.live_beat_clock();
        let live_track_peaks = self.session.live_track_peaks();
        let beat_clock = self.session.beat_clock();
        let theme = self.session.options().theme;
        let reduced_rate = self.session.options().meter_display_rate == MeterDisplayRate::Reduced;
        let playing_mix = self.session.playing_mix();
        let frozen = self.session.visualizer_frozen();
        let session_opts = self.session.options().visualizer.clone();
        let sample_map =
            (session_opts.mode == VisualizerMode::Sample).then(|| self.session.sample_track_map());

        if let Ok(mut shared) = self.visualizer.shared.lock() {
            shared.open = self.visualizer.open;
            shared.theme = theme;
            shared.reduced_rate = reduced_rate;
            shared.playing_mix = playing_mix;
            shared.frozen = frozen;
            shared.snapshot = snapshot;
            shared.live_snapshot = live_snapshot;
            shared.live_clock = Some(live_clock);
            shared.live_track_peaks = Some(live_track_peaks);
            shared.beat_clock = beat_clock;
            if let Some(map) = sample_map {
                shared.sample_map = map;
            }
            if !shared.options_dirty {
                shared.options = session_opts;
            }
        }
    }
}

pub(super) fn visualizer_viewport_id(generation: u64) -> egui::ViewportId {
    egui::ViewportId::from_hash_of(("mixjam-visualizer", generation))
}

fn run_visualizer_viewport(
    vp_ctx: &egui::Context,
    shared: &Arc<Mutex<VisualizerShared>>,
    party: &Arc<Mutex<party::PartyGlHost>>,
    sample_overlay: &Arc<Mutex<sample::SampleOverlayState>>,
    generation: u64,
) {
    let frame_in = read_viewport_inputs(vp_ctx, shared);
    theme::adopt(vp_ctx, frame_in.theme);
    if let Some(fs) = frame_in.pending_fs {
        vp_ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(fs));
    }
    if frame_in.pending_shot {
        vp_ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
    }

    let mut action = VisualizerAction {
        close: frame_in.close_req,
        screenshot: frame_in.shot_img,
        ..VisualizerAction::default()
    };

    let mut guard = shared.lock().unwrap();
    if let Some(rect) = frame_in
        .rect_now
        .filter(|&rect| placement::differs(guard.window_rect, rect))
    {
        guard.window_rect = Some(rect);
        action.moved = true;
    }
    keys::handle(vp_ctx, frame_in.fs_now, &mut guard, &mut action);
    let mode = guard.options.mode;

    let snapshot = live_snapshot(&guard);
    let (beat_clock, playing_mix) = live_transport(&guard);
    let track_peaks = guard
        .live_track_peaks
        .as_ref()
        .map_or([0.0; TRACK_COUNT], LiveTrackPeaks::peaks);
    let sample_map = Arc::clone(&guard.sample_map);
    let options_snapshot = guard.options.clone();
    let frozen = guard.frozen;
    let reduced_rate = guard.reduced_rate;
    drop(guard);

    let mut edited_opts = options_snapshot;
    let mut opts_changed = false;
    match mode {
        VisualizerMode::Analyzer => {
            analyzer::draw(
                vp_ctx,
                &snapshot,
                &mut edited_opts,
                frozen,
                frame_in.fs_now,
                &mut opts_changed,
                &mut action,
            );
        }
        VisualizerMode::Sample => {
            let stage = sample::SampleStageState {
                snapshot: &snapshot,
                beat: &beat_clock,
                track_peaks: &track_peaks,
                sample_map: &sample_map,
                overlay: sample_overlay,
                generation,
                playing_mix,
                fullscreen: frame_in.fs_now,
            };
            sample::draw(
                vp_ctx,
                &stage,
                party,
                &mut edited_opts,
                &mut opts_changed,
                &mut action,
            );
        }
        VisualizerMode::Party => {
            let stage = party::PartyStageState {
                snapshot: &snapshot,
                beat: &beat_clock,
                generation,
                playing_mix,
                fullscreen: frame_in.fs_now,
            };
            party::draw(
                vp_ctx,
                &stage,
                party,
                &mut edited_opts,
                &mut opts_changed,
                &mut action,
            );
        }
    }

    commit_viewport_actions(
        vp_ctx,
        shared,
        edited_opts,
        opts_changed,
        reduced_rate,
        playing_mix,
        action,
    );
}

fn live_snapshot(guard: &VisualizerShared) -> Arc<VisualizerSnapshot> {
    guard
        .live_snapshot
        .as_ref()
        .and_then(|latest| latest.lock().ok().map(|s| Arc::clone(&s)))
        .unwrap_or_else(|| Arc::clone(&guard.snapshot))
}

fn live_transport(guard: &VisualizerShared) -> (BeatClock, bool) {
    if let Some(clock) = &guard.live_clock {
        return (clock.now(), clock.is_playing());
    }
    (guard.beat_clock.clone(), guard.playing_mix)
}

struct ViewportInputs {
    theme: Theme,
    close_req: bool,
    pending_fs: Option<bool>,
    pending_shot: bool,
    shot_img: Option<Arc<egui::ColorImage>>,
    fs_now: bool,
    rect_now: Option<[f32; 4]>,
}

#[derive(Default)]
pub(super) struct VisualizerAction {
    moved: bool,
    pub(super) close: bool,
    pub(super) play_pause: bool,
    pub(super) reset: bool,
    pub(super) toggle_freeze: bool,
    pub(super) toggle_fullscreen: bool,
    pub(super) screenshot: Option<Arc<egui::ColorImage>>,
}

fn read_viewport_inputs(
    vp_ctx: &egui::Context,
    shared: &Arc<Mutex<VisualizerShared>>,
) -> ViewportInputs {
    let (theme, pending_fs, pending_shot) = {
        let mut s = shared.lock().unwrap();
        (
            s.theme,
            s.pending_fullscreen.take(),
            std::mem::take(&mut s.pending_screenshot),
        )
    };
    vp_ctx.input(|i| {
        let viewport = i.viewport();
        let shot_img = i.events.iter().find_map(|event| match event {
            egui::Event::Screenshot { image, .. } => Some(Arc::clone(image)),
            _ => None,
        });
        ViewportInputs {
            theme,
            close_req: viewport.close_requested(),
            pending_fs,
            // A minimized window has no framebuffer; the GL backend panics
            // when it reads one.
            pending_shot: pending_shot && viewport.minimized != Some(true),
            shot_img,
            fs_now: viewport.fullscreen.unwrap_or(false),
            rect_now: placement::window_rect(viewport),
        }
    })
}

struct PendingVisualizerRequests {
    close: bool,
    play_pause: bool,
    reset: bool,
    toggle_freeze: bool,
}

fn commit_viewport_actions(
    vp_ctx: &egui::Context,
    shared: &Arc<Mutex<VisualizerShared>>,
    edited_opts: VisualizerOptions,
    opts_changed: bool,
    reduced_rate: bool,
    playing_mix: bool,
    action: VisualizerAction,
) {
    if action.toggle_fullscreen {
        let fs_now = vp_ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
        vp_ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!fs_now));
    }
    let close = action.close;
    let mode = edited_opts.mode;
    let wake_root = apply_actions_to_shared(shared, edited_opts, opts_changed, action);
    if wake_root {
        vp_ctx.request_repaint_of(egui::ViewportId::ROOT);
    }
    if close {
        return;
    }
    if let Some(gap) = next_repaint_delay(playing_mix, mode, reduced_rate) {
        let predicted = vp_ctx.input(|i| i.predicted_dt).clamp(0.0, 0.1);
        vp_ctx.request_repaint_after(Duration::from_secs_f32(predicted + gap));
    }
}

fn next_repaint_delay(playing_mix: bool, mode: VisualizerMode, reduced_rate: bool) -> Option<f32> {
    if playing_mix {
        Some(if reduced_rate { 0.033 } else { 0.017 })
    } else if matches!(mode, VisualizerMode::Party | VisualizerMode::Sample) {
        Some(if reduced_rate { 0.050 } else { 0.033 })
    } else {
        Some(0.250)
    }
}

fn has_root_actions(action: &VisualizerAction) -> bool {
    action.moved || action.close || action.play_pause || action.reset || action.toggle_freeze
}

fn apply_actions_to_shared(
    shared: &Arc<Mutex<VisualizerShared>>,
    edited_opts: VisualizerOptions,
    opts_changed: bool,
    action: VisualizerAction,
) -> bool {
    let mut guard = shared.lock().unwrap();
    let mut wake_root = opts_changed || guard.options_dirty || has_root_actions(&action);
    if opts_changed {
        guard.options = edited_opts;
        guard.options_dirty = true;
    }
    guard.request_close |= action.close;
    guard.request_play_pause |= action.play_pause;
    guard.request_reset |= action.reset;
    guard.request_toggle_freeze |= action.toggle_freeze;
    if let Some(img) = action.screenshot {
        guard.captured_screenshot = Some(img);
        wake_root = true;
    }
    wake_root
}

pub(super) fn show_toolbar_panel(
    ctx: &egui::Context,
    id: &'static str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    if theme::hardware() {
        egui::TopBottomPanel::top(id)
            .frame(
                egui::Frame::new()
                    .fill(roles().canvas)
                    .inner_margin(egui::Margin::symmetric(12, 8)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                ui.spacing_mut().interact_size.y = 22.0;
                let bar = ui.max_rect().expand2(Vec2::new(12.0, 8.0));
                hardware::panel::panel(ui.painter(), bar, 0.0);
                hardware::panel::groove_h(
                    ui.painter(),
                    bar.left()..=bar.right(),
                    bar.bottom() - 1.5,
                );
                add_contents(ui);
            });
        return;
    }
    egui::TopBottomPanel::top(id)
        .frame(
            egui::Frame::new()
                .fill(roles().panel)
                .inner_margin(egui::Margin::symmetric(12, 8))
                .stroke(Stroke::new(1.0_f32, roles().line)),
        )
        .show(ctx, add_contents);
}

pub(super) fn toolbar_divider(ui: &mut egui::Ui) {
    if theme::hardware() {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(6.0, 22.0), Sense::hover());
        hardware::panel::groove_v(
            ui.painter(),
            rect.center().x,
            (rect.top() + 2.0)..=(rect.bottom() - 2.0),
        );
    } else {
        ui.separator();
    }
}

fn toolbar_key_size(ui: &egui::Ui, label: &str) -> Vec2 {
    let text_w = ui.fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(
                label.to_owned(),
                FontId::new(11.0, theme::print_family()),
                Color32::WHITE,
            )
            .size()
            .x
    });
    Vec2::new((text_w.ceil() + 18.0).max(26.0), 22.0)
}

fn toolbar_key(
    ui: &mut egui::Ui,
    label: &str,
    lit: Option<hardware::key::Lit>,
    selected: Option<bool>,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(toolbar_key_size(ui, label), Sense::click());
    controls::reveal_focus(ui, &response);
    let painted = hardware::key::paint_control(ui.painter(), rect, &response, lit);
    hardware::key::label(ui, painted.face, label, 11.0, painted.ink);
    if let Some(checked) = selected {
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::SelectableLabel,
                response.enabled(),
                checked,
                label,
            )
        });
        response
            .ctx
            .accesskit_node_builder(response.id, |node| node.set_selected(checked));
    } else {
        named(&response, egui::WidgetType::Button, label);
    }
    response
}

pub(super) fn toolbar_button(
    ui: &mut egui::Ui,
    label: &str,
    lit: Option<hardware::key::Lit>,
) -> egui::Response {
    if theme::hardware() {
        toolbar_key(ui, label, lit, None)
    } else {
        ui.button(label)
    }
}

pub(super) fn toolbar_toggle(ui: &mut egui::Ui, label: &str, value: &mut bool) -> egui::Response {
    if theme::hardware() {
        let (_, rect) = ui.allocate_space(toolbar_key_size(ui, label) + Vec2::splat(3.0));
        let response = controls::toggle_at(ui, rect, label, label, value);
        controls::reveal_focus(ui, &response);
        response
    } else {
        ui.checkbox(value, label)
    }
}

pub(super) fn select_toolbar_option(ui: &mut egui::Ui, label: &str, selected: bool) -> bool {
    if theme::hardware() {
        toolbar_key(
            ui,
            label,
            selected.then_some(hardware::key::Lit::Lime),
            Some(selected),
        )
        .clicked()
    } else {
        ui.selectable_label(selected, label).clicked()
    }
}

pub(super) fn draw_mode_tabs(ui: &mut egui::Ui, mode: &mut VisualizerMode, changed: &mut bool) {
    for candidate in VisualizerMode::ALL {
        let selected = *mode == candidate;
        let label = format!(
            "{} {}",
            match candidate {
                VisualizerMode::Analyzer => "1",
                VisualizerMode::Sample => "2",
                VisualizerMode::Party => "3",
            },
            candidate.label()
        );
        if select_toolbar_option(ui, &label, selected) && !selected {
            *mode = candidate;
            *changed = true;
        }
    }
}
