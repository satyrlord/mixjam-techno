//! Separate operating-system Visualizer window (Analyzer, Sample, and Party modes).

use super::*;
use mixjam_techno::application::analysis::{BandFeatures, BeatClock, VisualizerSnapshot};
use mixjam_techno::application::options::{
    MeterDisplayRate, Theme, VisualizerFrameRate, VisualizerMode, VisualizerOptions,
};
use mixjam_techno::application::{LiveBeatClock, LiveTrackPeaks, SampleTrackMap, TRACK_COUNT};
use std::sync::Mutex;
use std::time::Instant;

#[path = "visualizer/analyzer.rs"]
pub(super) mod analyzer;
#[path = "visualizer/backdrop_loader.rs"]
mod backdrop_loader;
#[path = "visualizer/drivers.rs"]
mod drivers;
#[path = "visualizer/expansion_shaders.rs"]
mod expansion_shaders;
#[path = "visualizer/export_controller.rs"]
mod export_controller;
#[path = "visualizer/export_dialog.rs"]
pub(super) mod export_dialog;
#[path = "visualizer/fps.rs"]
mod fps;
#[path = "visualizer/fullscreen.rs"]
mod fullscreen;
#[path = "visualizer/gate_shaders.rs"]
mod gate_shaders;
#[cfg(all(test, windows))]
#[path = "visualizer/gl_tests.rs"]
mod gl_tests;
#[path = "visualizer/keys.rs"]
mod keys;
#[path = "visualizer/party.rs"]
pub(super) mod party;
#[path = "visualizer/placement.rs"]
mod placement;
#[path = "visualizer/realm_shaders.rs"]
mod realm_shaders;
#[path = "visualizer/sample.rs"]
pub(super) mod sample;
#[path = "visualizer/semantic.rs"]
pub(super) mod semantic;
#[path = "visualizer/sequencer.rs"]
mod sequencer;
#[path = "visualizer/shaders.rs"]
mod shaders;
#[path = "visualizer/three_d_shaders.rs"]
mod three_d_shaders;
#[path = "visualizer/toolbar.rs"]
mod toolbar;
#[path = "visualizer/video_export.rs"]
mod video_export;
#[path = "visualizer/winter_shaders.rs"]
mod winter_shaders;

/// Lock a mutex, recovering its inner state if a prior holder panicked.
pub(super) fn lock_ok<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(super) struct VisualizerWindow {
    pub(super) open: bool,
    pub(super) generation: u64,
    pub(super) shared: Arc<Mutex<VisualizerShared>>,
    party: Arc<Mutex<party::PartyGlHost>>,
    sample_overlay: Arc<Mutex<sample::SampleOverlayState>>,
    placement: placement::Placement,
    last_playing: bool,
    last_mode: VisualizerMode,
    video_export: video_export::VideoExportState,
    pub(super) export_dialog: export_dialog::VideoExportDialog,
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
            video_export: video_export::VideoExportState::default(),
            export_dialog: export_dialog::VideoExportDialog::default(),
        }
    }
}

impl VisualizerWindow {
    pub(super) fn destroy_party_gl(&mut self, gl: &eframe::glow::Context) {
        self.video_export.destroy_gl(gl);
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
    pub(super) video_export_active: Option<bool>,
    pub(super) request_close: bool,
    pub(super) request_play_pause: bool,
    pub(super) request_reset: bool,
    pub(super) request_toggle_freeze: bool,
    pub(super) request_open_export_video: bool,
    pub(super) request_open_downloads: bool,
    pub(super) options_dirty: bool,
    pub(super) captured_screenshot: Option<Arc<egui::ColorImage>>,
    /// When the window went to full screen, while it is there.
    fullscreen_since: Option<Instant>,
    /// When the window's next frame is due, which keeps its frame rate.
    next_frame_due: Option<Instant>,
    /// When the main window last drew, and when this window last left out a
    /// frame for it.
    main_drawn: Option<Instant>,
    yielded: Option<Instant>,
    /// The frames that the window draws, for the frame counter.
    fps: fps::FpsMeter,
    /// Bitmask of landscape scenes whose runtime PNG backdrops are absent.
    pub(super) unavailable_scenes: u128,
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
            video_export_active: Some(false),
            request_close: false,
            request_play_pause: false,
            request_reset: false,
            request_toggle_freeze: false,
            request_open_export_video: false,
            request_open_downloads: false,
            options_dirty: false,
            captured_screenshot: None,
            fullscreen_since: None,
            next_frame_due: None,
            main_drawn: None,
            yielded: None,
            fps: fps::FpsMeter::default(),
            unavailable_scenes: 0,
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
        let opening = !self.visualizer.open;
        let unavailable = if opening {
            shaders::unavailable_landscape_mask()
        } else {
            lock_ok(&self.visualizer.shared).unavailable_scenes
        };
        shaders::check_requested_scene(preset, unavailable)?;
        if opening {
            self.session.open_visualizer()?;
            self.start_visualizer_window(unavailable);
        }
        self.commit_visualizer_edits();
        self.apply_visualizer_open_overrides(mode, preset);
        self.configure_party(opening, preset, unavailable);
        self.sync_visualizer_shared();
        if let Ok(mut shared) = self.visualizer.shared.lock()
            && fullscreen.is_some()
        {
            shared.pending_fullscreen = fullscreen;
        }
        ctx.request_repaint();
        Ok(())
    }

    fn configure_party(&self, opening: bool, preset: Option<usize>, unavailable: u128) {
        if let Ok(mut host) = self.visualizer.party.lock() {
            if opening {
                host.reload_tags();
                let start = shaders::available_or_fallback(
                    self.session.options().visualizer.party_preset,
                    unavailable,
                );
                host.jump_preset(start);
            }
            if let Some(id) = preset {
                host.request_original(id, opening);
            }
        }
    }

    /// Give the window a new viewport at its saved place.
    fn start_visualizer_window(&mut self, unavailable_scenes: u128) {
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
        let mut shared = lock_ok(&self.visualizer.shared);
        let theme = self.session.options().theme;
        *shared = VisualizerShared {
            theme,
            unavailable_scenes,
            ..VisualizerShared::default()
        };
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
        }
        if opts != self.session.options().visualizer {
            self.remember_visualizer(opts);
        }
    }

    pub(super) fn close_visualizer_window(&mut self) {
        self.commit_visualizer_window();
        self.visualizer.open = false;
        self.visualizer.placement = placement::Placement::default();
        if !self.session.is_player_mode() {
            self.session.close_visualizer();
        }
        let mut shared = lock_ok(&self.visualizer.shared);
        let theme = shared.theme;
        *shared = VisualizerShared {
            theme,
            ..VisualizerShared::default()
        };
    }

    /// Put the window's edits and its place in the options now.
    pub(super) fn commit_visualizer_window(&mut self) {
        self.commit_visualizer_edits();
        self.commit_visualizer_rect();
    }

    /// Put what the person changed in the window in the options.
    pub(super) fn commit_visualizer_edits(&mut self) {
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
        self.apply_visualizer_requests(ctx);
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
        schedule_background_gl(ctx, move |gl| {
            if let Ok(mut host) = party.lock() {
                host.destroy(gl);
            }
        });
    }

    fn apply_visualizer_requests(&mut self, ctx: &egui::Context) {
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
        if pending.open_export_video && !self.session.is_player_mode() {
            self.open_video_export_dialog(ctx);
        }
        if pending.open_downloads {
            self.open_download_manager(ctx);
        }
        if pending.close {
            self.close_visualizer_window();
        }
    }

    pub(super) fn refresh_visualizer_backdrops(&mut self) {
        let unavailable = shaders::unavailable_landscape_mask();
        lock_ok(&self.visualizer.shared).unavailable_scenes = unavailable;
        lock_ok(&self.visualizer.party).invalidate_backdrops();
        self.visualizer.export_dialog.unavailable_scenes = unavailable;
    }

    fn take_visualizer_requests(&self) -> Option<PendingVisualizerRequests> {
        let mut shared = self.visualizer.shared.lock().ok()?;
        Some(PendingVisualizerRequests {
            close: std::mem::take(&mut shared.request_close),
            play_pause: std::mem::take(&mut shared.request_play_pause),
            reset: std::mem::take(&mut shared.request_reset),
            toggle_freeze: std::mem::take(&mut shared.request_toggle_freeze),
            open_export_video: std::mem::take(&mut shared.request_open_export_video),
            open_downloads: std::mem::take(&mut shared.request_open_downloads),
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
        let video_export_active =
            (!self.session.is_player_mode()).then(|| self.visualizer.video_export.is_active());
        let session_opts = self.session.options().visualizer.clone();
        // The detached window can enter Sample or Semantic Party before the
        // main window supplies another frame.
        let sample_map = self.session.sample_track_map();
        if session_opts.mode != VisualizerMode::Analyzer
            && sequencer::AutoAdvanceConfig::match_scenes(
                &session_opts,
                shaders::voyage_excluded_mask(session_opts.party_voyage)
                    | lock_ok(&self.visualizer.shared).unavailable_scenes,
            )
        {
            // Start the opening clips before the detached viewport needs them.
            sample_map.director_audio_ready();
        }

        if let Ok(mut shared) = self.visualizer.shared.lock() {
            shared.main_drawn = Some(Instant::now());
            shared.open = self.visualizer.open;
            shared.theme = theme;
            shared.reduced_rate = reduced_rate;
            shared.playing_mix = playing_mix;
            shared.frozen = frozen;
            shared.video_export_active = video_export_active;
            shared.snapshot = snapshot;
            shared.live_snapshot = live_snapshot;
            shared.live_clock = Some(live_clock);
            shared.live_track_peaks = Some(live_track_peaks);
            shared.beat_clock = beat_clock;
            shared.sample_map = sample_map;
            if !shared.options_dirty {
                shared.options = session_opts;
            }
        }
    }
}

pub(super) fn schedule_background_gl(
    ctx: &egui::Context,
    run: impl Fn(&eframe::glow::Context) + Send + Sync + 'static,
) {
    let callback = eframe::egui_glow::CallbackFn::new(move |_info, painter| run(painter.gl()));
    let rect = Rect::from_min_size(ctx.content_rect().min, egui::Vec2::splat(1.0));
    ctx.layer_painter(egui::LayerId::background())
        .add(egui::PaintCallback {
            rect,
            callback: Arc::new(callback),
        });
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

    let mut guard = lock_ok(shared);
    if let Some(rect) = frame_in
        .rect_now
        .filter(|&rect| placement::differs(guard.window_rect, rect))
    {
        guard.window_rect = Some(rect);
        action.moved = true;
    }
    keys::handle(vp_ctx, frame_in.fs_now, &mut guard, &mut action);
    let mode = guard.options.mode;
    let interval = frame_interval(guard.options.frame_rate, guard.reduced_rate);

    let snapshot = live_snapshot(&guard);
    let (beat_clock, playing_mix, heard_bands) = live_transport(&guard, display_lead(interval));
    let bands = heard_bands.unwrap_or_else(|| snapshot.band_features.clone());
    let track_peaks = guard
        .live_track_peaks
        .as_ref()
        .map_or([0.0; TRACK_COUNT], LiveTrackPeaks::peaks);
    let sample_map = Arc::clone(&guard.sample_map);
    let options_snapshot = guard.options.clone();
    let frozen = guard.frozen;
    let video_export_active = guard.video_export_active;
    let unavailable_scenes = guard.unavailable_scenes;
    let now = Instant::now();
    let fps = guard.fps.frame(now);
    let fullscreen_since = frame_in
        .fs_now
        .then(|| *guard.fullscreen_since.get_or_insert(now));
    guard.fullscreen_since = fullscreen_since;
    drop(guard);

    let mut edited_opts = options_snapshot;
    let mut opts_changed = false;
    let stage = ModeStage {
        snapshot: &snapshot,
        party_stage: party::PartyStageState {
            bands: &bands,
            beat: &beat_clock,
            sample_map: Some(&sample_map),
            sections: sample_map.sections.as_ref(),
            audio_bars: None,
            generation,
            playing_mix,
            fullscreen: frame_in.fs_now,
            video_export_active,
            unavailable_scenes,
        },
        track_peaks: &track_peaks,
        sample_map: &sample_map,
        sample_overlay,
        party,
        frozen,
    };
    draw_mode(
        vp_ctx,
        mode,
        &stage,
        &mut edited_opts,
        &mut opts_changed,
        &mut action,
    );
    if edited_opts.fps_counter {
        fps::paint(vp_ctx, edited_opts.fps_counter_corner, fps);
    }
    if let Some(since) = fullscreen_since {
        fullscreen::paint_hint(vp_ctx, now.duration_since(since));
    }

    commit_viewport_actions(
        vp_ctx,
        shared,
        edited_opts,
        opts_changed,
        interval,
        playing_mix,
        action,
    );
}

struct ModeStage<'a> {
    snapshot: &'a VisualizerSnapshot,
    party_stage: party::PartyStageState<'a>,
    track_peaks: &'a [f32; TRACK_COUNT],
    sample_map: &'a SampleTrackMap,
    sample_overlay: &'a Arc<Mutex<sample::SampleOverlayState>>,
    party: &'a Arc<Mutex<party::PartyGlHost>>,
    frozen: bool,
}

fn draw_mode(
    vp_ctx: &egui::Context,
    mode: VisualizerMode,
    stage: &ModeStage<'_>,
    edited_opts: &mut VisualizerOptions,
    opts_changed: &mut bool,
    action: &mut VisualizerAction,
) {
    match mode {
        VisualizerMode::Analyzer => {
            let analyzer_stage = analyzer::AnalyzerStageState {
                snapshot: stage.snapshot,
                frozen: stage.frozen,
                playing_mix: stage.party_stage.playing_mix,
                fullscreen: stage.party_stage.fullscreen,
                export_active: stage.party_stage.video_export_active,
            };
            analyzer::draw(vp_ctx, &analyzer_stage, edited_opts, opts_changed, action);
        }
        VisualizerMode::Sample => {
            let sample_stage = sample::SampleStageState {
                party: stage.party_stage,
                track_peaks: stage.track_peaks,
                sample_map: stage.sample_map,
                overlay: stage.sample_overlay,
            };
            sample::draw(
                vp_ctx,
                &sample_stage,
                stage.party,
                edited_opts,
                opts_changed,
                action,
            );
        }
        VisualizerMode::Party => {
            party::draw(
                vp_ctx,
                &stage.party_stage,
                stage.party,
                edited_opts,
                opts_changed,
                action,
            );
        }
    }
}

fn live_snapshot(guard: &VisualizerShared) -> Arc<VisualizerSnapshot> {
    guard
        .live_snapshot
        .as_ref()
        .and_then(|latest| latest.lock().ok().map(|s| Arc::clone(&s)))
        .unwrap_or_else(|| Arc::clone(&guard.snapshot))
}

/// The song and its band features where the device plays them `lead` from
/// now, and whether the mix plays.
fn live_transport(
    guard: &VisualizerShared,
    lead: Duration,
) -> (BeatClock, bool, Option<BandFeatures>) {
    if let Some(clock) = &guard.live_clock {
        let heard = clock.heard(lead);
        return (heard.beat, clock.is_playing(), heard.bands);
    }
    (guard.beat_clock.clone(), guard.playing_mix, None)
}

/// The time between two frames: the frame-rate cap, and no less than a
/// 30 FPS frame with the reduced meter rate.
pub(super) fn frame_interval(frame_rate: VisualizerFrameRate, reduced_rate: bool) -> Duration {
    let cap = Duration::from_secs_f32(frame_rate.interval());
    if reduced_rate {
        cap.max(Duration::from_secs_f32(
            VisualizerFrameRate::Fps30.interval(),
        ))
    } else {
        cap
    }
}

/// How long after the frame starts its picture is in view: the system's
/// compositor holds it about one 60 Hz refresh, and it stays on the screen
/// for one frame, whose middle counts.
pub(super) fn display_lead(interval: Duration) -> Duration {
    Duration::from_micros(16_700) + interval / 2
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
    pub(super) open_export_video: bool,
    pub(super) open_downloads: bool,
    pub(super) screenshot: Option<Arc<egui::ColorImage>>,
}

/// `(available_landscapes, total_landscapes)` on disk right now.
pub(super) fn landscape_availability() -> (usize, usize) {
    let total = shaders::LANDSCAPE_CYCLE.len();
    let missing =
        (shaders::unavailable_landscape_mask() & shaders::LANDSCAPE_MASK).count_ones() as usize;
    (total.saturating_sub(missing), total)
}

fn read_viewport_inputs(
    vp_ctx: &egui::Context,
    shared: &Arc<Mutex<VisualizerShared>>,
) -> ViewportInputs {
    let (theme, pending_fs, pending_shot) = {
        let mut s = lock_ok(shared);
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
    open_export_video: bool,
    open_downloads: bool,
}

fn commit_viewport_actions(
    vp_ctx: &egui::Context,
    shared: &Arc<Mutex<VisualizerShared>>,
    edited_opts: VisualizerOptions,
    opts_changed: bool,
    interval: Duration,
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
    let gap = next_repaint_delay(playing_mix, mode, interval);
    let now = Instant::now();
    let due = {
        let mut guard = lock_ok(shared);
        let mut due = next_frame_due(guard.next_frame_due, now, gap);
        if playing_mix && main_window_waits(guard.main_drawn, guard.yielded, now) {
            guard.yielded = Some(now);
            due += gap;
        }
        guard.next_frame_due = Some(due);
        due
    };
    let predicted = vp_ctx.input(|i| i.predicted_dt).clamp(0.0, 0.1);
    vp_ctx.request_repaint_after(
        Duration::from_secs_f32(predicted) + due.saturating_duration_since(now),
    );
}

/// The time between frames: the frame interval while the mix plays; a
/// still song animates Party and Sample at most at 30 FPS, and the Analyzer
/// at 4.
fn next_repaint_delay(playing_mix: bool, mode: VisualizerMode, interval: Duration) -> Duration {
    if playing_mix {
        interval
    } else if matches!(mode, VisualizerMode::Party | VisualizerMode::Sample) {
        interval.max(Duration::from_secs_f32(
            VisualizerFrameRate::Fps30.interval(),
        ))
    } else {
        Duration::from_millis(250)
    }
}

/// When the frame after one that starts at `now` is due. Frames keep to a
/// fixed cadence, so a display whose refresh is not a multiple of the frame
/// rate still shows the frame rate on average. A frame that comes between
/// two due ones, for input, keeps the cadence; a frame that is late by
/// more than a frame starts it again.
pub(super) fn next_frame_due(previous: Option<Instant>, now: Instant, gap: Duration) -> Instant {
    // A timer may wake a little early.
    const EARLY: Duration = Duration::from_millis(3);
    match previous {
        Some(due) if due > now + gap => now + gap,
        Some(due) if due > now + EARLY => due,
        Some(due) if now.saturating_duration_since(due) < gap => due + gap,
        _ => now + gap,
    }
}

/// Whether this window must leave out a frame, so the main window can draw.
/// Windows paints one window at a time, and a frame that follows the last one
/// at once keeps the main window waiting: its playhead stops, and so do Play
/// and Pause in this window. The main window draws at least each 60 ms during
/// playback. If a left-out frame did not help, as with a minimized main
/// window, this window tries again only after a long time.
pub(super) fn main_window_waits(
    main_drawn: Option<Instant>,
    yielded: Option<Instant>,
    now: Instant,
) -> bool {
    const LATE: Duration = Duration::from_millis(120);
    const RETRY: Duration = Duration::from_secs(2);
    let Some(drawn) = main_drawn else {
        return false;
    };
    let since = |at: Instant| now.saturating_duration_since(at);
    let retry = yielded.is_none_or(|at| at < drawn || since(at) >= RETRY);
    since(drawn) >= LATE && retry
}

fn has_root_actions(action: &VisualizerAction) -> bool {
    action.moved
        || action.close
        || action.play_pause
        || action.reset
        || action.toggle_freeze
        || action.open_export_video
        || action.open_downloads
}

fn apply_actions_to_shared(
    shared: &Arc<Mutex<VisualizerShared>>,
    edited_opts: VisualizerOptions,
    opts_changed: bool,
    action: VisualizerAction,
) -> bool {
    let mut wake_root = opts_changed || has_root_actions(&action) || action.screenshot.is_some();
    {
        let mut guard = lock_ok(shared);
        wake_root |= guard.options_dirty;
        if opts_changed {
            guard.options = edited_opts;
            guard.options_dirty = true;
        }
        guard.request_close |= action.close;
        guard.request_play_pause |= action.play_pause;
        guard.request_reset |= action.reset;
        guard.request_toggle_freeze |= action.toggle_freeze;
        guard.request_open_export_video |= action.open_export_video;
        guard.request_open_downloads |= action.open_downloads;
        if let Some(img) = action.screenshot {
            guard.captured_screenshot = Some(img);
        }
    }
    wake_root
}

/// The modes of the window, the first group of each toolbar.
fn draw_mode_tabs(ui: &mut egui::Ui, mode: &mut VisualizerMode, changed: &mut bool) {
    const TABS: [(VisualizerMode, &str, &str); 3] = [
        (
            VisualizerMode::Analyzer,
            "1 Analyzer",
            "Spectrum and mix advice (1)",
        ),
        (
            VisualizerMode::Sample,
            "2 Sample",
            "Scenes with the name of each sound (2)",
        ),
        (VisualizerMode::Party, "3 Party", "Scenes (3)"),
    ];
    for (candidate, label, hint) in TABS {
        let selected = *mode == candidate;
        let tab = toolbar::option(ui, label, selected, toolbar::Mark::On).hover_hint(hint);
        if tab.clicked() && !selected {
            *mode = candidate;
            *changed = true;
        }
    }
}

const FULL: &str = "Full (F11)";
const EXPORT: &str = "Export MP4…";
const PLAY: &str = "Play (Space)";
const PAUSE: &str = "Pause (Space)";

/// The last group of each toolbar: playback, full screen, and the export.
fn draw_transport_group(
    ui: &mut egui::Ui,
    playing_mix: bool,
    export_active: Option<bool>,
    action: &mut VisualizerAction,
) {
    // Play and Pause share one width, so the keys after them never move.
    let play_width = toolbar::key_width(ui, PLAY).max(toolbar::key_width(ui, PAUSE));
    let widths = [
        play_width,
        toolbar::key_width(ui, FULL),
        toolbar::key_width(ui, EXPORT),
    ];
    toolbar::group(
        ui,
        if export_active.is_some() {
            &widths
        } else {
            &widths[..2]
        },
    );
    let label = if playing_mix { PAUSE } else { PLAY };
    let mark = toolbar::Mark::On.when(playing_mix);
    if toolbar::action(ui, "play", label, play_width, mark).clicked() {
        action.play_pause = true;
    }
    if toolbar::button(ui, FULL, toolbar::Mark::Off)
        .hover_hint("Fill the screen and hide this toolbar. Esc comes back.")
        .clicked()
    {
        action.toggle_fullscreen = true;
    }
    let Some(export_active) = export_active else {
        return;
    };
    let mark = toolbar::Mark::Alert.when(export_active);
    let hint = if export_active {
        "An export runs. Select to see its progress in the main window."
    } else {
        "Render the Party picture as a video file. The settings open in the main window."
    };
    if toolbar::button(ui, EXPORT, mark).hover_hint(hint).clicked() {
        action.open_export_video = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[expect(
        clippy::significant_drop_tightening,
        reason = "mutex guard must stay held across panic to poison the mutex"
    )]
    fn lock_ok_recovers_from_poisoned_mutex() {
        let m = Arc::new(Mutex::new(7_u32));
        let m2 = Arc::clone(&m);
        let _ = std::thread::spawn(move || {
            let mut g = m2.lock().unwrap();
            *g = 99;
            panic!("poison");
        })
        .join();
        assert_eq!(*lock_ok(&m), 99);
    }
}
