//! OpenGL fragment-shader Party mode with ping-pong FBO feedback and auto-advance.

use super::super::{HoverHints, roles};
use super::backdrop_loader::{BackdropLoader, DecodedBackdrop, Texels};
use super::drivers::Drivers;
use super::semantic::{SceneTagCatalog, SemanticContext, WindowMood};
use super::sequencer::{
    AutoAdvanceConfig, GateLight, PartySequencer, Passage, Shot, camera, gate_of, screen_gate,
    smoothstep,
};
use super::shaders::{
    BackdropFiles, COMPOSE_FRAG, FULLSCREEN_VERT, LANDSCAPE_MASK, PRESET_COUNT, PRESETS, Pass,
    PresetKind, available_or_fallback, is_scene_unavailable, present_fragment_source,
    preset_fragment_source, preset_groups, voyage, voyage_excluded_mask,
    voyage_has_available_scenes,
};
use super::{VisualizerAction, draw_mode_tabs, draw_transport_group, toolbar};
use eframe::egui::{self, Color32, Rect, Sense, Vec2};
use eframe::egui_glow::{self, glow};
use eframe::glow::HasContext as _;
use mixjam_techno::application::analysis::{BandFeatures, BeatClock};
use mixjam_techno::application::options::{
    PARTY_AUTO_ADVANCE_CHOICES, PARTY_VOYAGE_CHOICES, PartyVoyage, VisualizerOptions,
};
use mixjam_techno::application::{SampleTrackMap, Section};
use std::num::NonZeroU32;
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Maximum number of full-resolution scene backdrop+mask GPU texture pairs kept resident.
const MAX_RESIDENT_BACKDROPS: usize = 4;

/// The grain's standard deviation in the midtones, at full opacity.
const GRAIN_SIGMA: f32 = 0.05;
/// What stays of the last composed frame after a 60 FPS frame, with frame
/// blending.
const FRAME_BLEND_KEEP: f32 = 0.5;
/// A backdrop's size until its own is known.
const BACKDROP_SIZE: [f32; 2] = [3840.0, 2160.0];

#[derive(Clone, Copy)]
pub(in super::super) struct PartyStageState<'a> {
    /// The band features of the sound that is heard when the frame shows.
    pub(in super::super) bands: &'a BandFeatures,
    pub(in super::super) beat: &'a BeatClock,
    pub(in super::super) sample_map: Option<&'a Arc<SampleTrackMap>>,
    pub(in super::super) sections: &'a [Section],
    pub(in super::super) audio_bars: Option<&'a [WindowMood]>,
    pub(in super::super) generation: u64,
    pub(in super::super) playing_mix: bool,
    pub(in super::super) fullscreen: bool,
    pub(in super::super) video_export_active: Option<bool>,
    pub(in super::super) unavailable_scenes: u128,
}

#[derive(Default)]
pub(in super::super) struct PartyGlHost {
    sequencer: PartySequencer,
    tag_catalog: Option<Arc<SceneTagCatalog>>,
    gl_res: Option<PartyGlResources>,
    backdrops_changed: bool,
    /// Why the window with this generation has no backdrop. The next window
    /// tries again.
    failed: Option<(u64, String)>,
}

impl PartyGlHost {
    /// Only the paint callback has the current GL context for disposal.
    pub(super) fn invalidate_backdrops(&mut self) {
        self.backdrops_changed = true;
        self.failed = None;
    }

    pub(super) fn has_gl_resources(&self) -> bool {
        self.gl_res.is_some()
    }

    pub(super) fn destroy(&mut self, gl: &glow::Context) {
        if let Some(res) = self.gl_res.take() {
            res.destroy(gl);
        }
        self.failed = None;
    }

    fn failure(&self, generation: u64) -> Option<&str> {
        let (failed, error) = self.failed.as_ref()?;
        (*failed == generation).then_some(error)
    }

    fn preset_failure(&self, preset: usize) -> Option<String> {
        let slot = &self.gl_res.as_ref()?.scene.presets[preset];
        slot.failure_message()
    }

    pub(super) fn jump_preset(&mut self, preset: usize) {
        self.sequencer.jump_to(preset);
    }

    pub(super) fn reload_tags(&mut self) {
        self.tag_catalog = Some(SceneTagCatalog::load_runtime());
        self.reset_semantic_trip();
    }

    pub(super) fn reset_semantic_trip(&mut self) {
        self.sequencer.reset_semantic_trip();
    }

    pub(super) fn reset_for_song(&mut self) {
        self.sequencer.reset_for_song();
    }

    pub(super) fn request_original(&mut self, id: usize, opening: bool) {
        self.sequencer.request_original(id, opening);
    }

    pub(super) fn keep_start_preset(&mut self) {
        self.sequencer.keep_start_preset();
    }

    fn backdrop_size(&self, preset: usize) -> [f32; 2] {
        self.gl_res
            .as_ref()
            .and_then(|res| res.scene.presets[preset].backdrop.as_ref())
            .map_or(BACKDROP_SIZE, |backdrop| backdrop.size)
    }
}

struct BackdropFrame {
    frame: Arc<PartyUniformFrame>,
    failure: Option<String>,
}

#[derive(Clone)]
pub(super) struct PartyUniformFrame {
    generation: u64,
    time: f32,
    beat_phase: f32,
    bar_phase: f32,
    /// Beats since the song's start, whole at the frame's beat.
    beat_index: f32,
    drivers: Drivers,
    slow: [f32; 4],
    active_preset: usize,
    outgoing_preset: Option<usize>,
    outgoing_snapshot_id: Option<u64>,
    blend: f32,
    fade: f32,
    passage: Passage,
    /// The outgoing preset's camera and gate light, and the active one's.
    side_a: Side,
    side_b: Side,
    /// The color grade of the tunnels.
    tunnel_tint: [f32; 3],
    /// The preset to load ahead.
    upcoming: Option<usize>,
    spectrum_bytes: Vec<u8>,
    /// Frames of 60 FPS since the last frame.
    frame_scale: f32,
    travel: f32,
    travel_speed: f32,
    band_energy: [f32; 4],
    band_phase: [f32; 4],
    frame_blend: bool,
    /// The grain's standard deviation; zero without film grain.
    grain: f32,
    seed: u32,
}

/// One preset's camera state and gate light in one frame.
#[derive(Clone, Copy, Debug, Default)]
struct Side {
    shot: Shot,
    light: GateLight,
}

/// Where the active gate stands on the stage, for what is drawn over it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct StageGate {
    /// The opening of the gate, in points. None on a preset without one.
    pub(super) opening: Option<Rect>,
    /// How much overlays step back for the camera, 0 to 1.
    pub(super) dim: f32,
}

impl PartyUniformFrame {
    /// The gate that the camera is on, and how far it is into a passage.
    fn stage_gate(&self, stage: Rect, backdrop_size: impl FnOnce(usize) -> [f32; 2]) -> StageGate {
        let (preset, side) = match (self.passage, self.outgoing_preset) {
            (Passage::IntoGate, Some(outgoing)) => (outgoing, self.side_a),
            _ => (self.active_preset, self.side_b),
        };
        let dim = if self.outgoing_preset.is_some() {
            1.0
        } else {
            smoothstep(0.1, 0.5, side.shot.push)
        };
        let view = [stage.width(), stage.height()];
        let opening = gate_of(preset).map(|gate| {
            let backdrop_size = backdrop_size(preset);
            let cam = camera(Some(gate), view, backdrop_size, side.shot);
            let on_screen = screen_gate(gate, cam, view, backdrop_size);
            Rect::from_center_size(
                egui::pos2(
                    stage.left() + on_screen.center[0] * stage.width(),
                    stage.top() + (1.0 - on_screen.center[1]) * stage.height(),
                ),
                egui::vec2(on_screen.bounds_half[0], on_screen.bounds_half[1])
                    * 2.0
                    * stage.height(),
            )
        });
        StageGate { opening, dim }
    }
}

/// A realm's gate tint at the shader clock's `time`.
pub(super) fn gate_color(preset: usize, time: f32) -> [f32; 3] {
    let Some(gate) = gate_of(preset) else {
        return [0.25, 0.78, 1.0];
    };
    if gate.hue_drift == 0.0 {
        return gate.color;
    }
    // A turn around the grey axis, as the shaders' `hue_rotate` does it.
    let (sin, cos) = (time * gate.hue_drift).sin_cos();
    let [r, g, b] = gate.color;
    let k = 0.577_350_3_f32;
    let along = k * (r + g + b) * k * (1.0 - cos);
    let cross = [k * (b - g), k * (r - b), k * (g - r)];
    std::array::from_fn(|i| (gate.color[i] * cos + cross[i] * sin + along).clamp(0.0, 1.0))
}

/// One preset to draw: its camera state and its last frame.
struct Layer {
    preset: usize,
    side: Side,
    feedback: glow::Texture,
}

/// The picture switches of the Visualizer options.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Picture {
    pub(super) frame_blend: bool,
    pub(super) film_grain: bool,
    pub(super) grain_opacity: f32,
}

impl Picture {
    pub(super) fn of(opts: &VisualizerOptions) -> Self {
        Self {
            frame_blend: opts.frame_blend,
            film_grain: opts.film_grain,
            grain_opacity: opts.grain_opacity,
        }
    }

    fn grain_sigma(self) -> f32 {
        if self.film_grain {
            GRAIN_SIGMA * self.grain_opacity.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

#[derive(Clone, Copy)]
enum FrameTiming {
    Live(Instant),
    Offline(f64),
}

impl FrameTiming {
    fn advance(
        self,
        sequencer: &mut PartySequencer,
        drivers: Drivers,
        beat: &BeatClock,
        playing_mix: bool,
    ) -> f64 {
        let drive = drivers.motion_drive();
        let smoothness = drivers.smoothness();
        match self {
            Self::Live(now) => sequencer.advance_live_motion(
                now,
                drive,
                smoothness,
                drivers.level,
                beat,
                playing_mix,
            ),
            Self::Offline(dt) => sequencer.advance_offline_motion(
                dt,
                drive,
                smoothness,
                drivers.level,
                beat,
                playing_mix,
            ),
        }
    }

    fn is_offline(self) -> bool {
        matches!(self, Self::Offline(_))
    }
}

pub(in super::super) fn draw(
    ctx: &egui::Context,
    stage: &PartyStageState<'_>,
    host: &Arc<Mutex<PartyGlHost>>,
    opts: &mut VisualizerOptions,
    opts_changed: &mut bool,
    action: &mut VisualizerAction,
) {
    draw_backdrop_stage(ctx, stage, host, opts, opts_changed, action, |_, _, _| {});
}

pub(super) fn draw_backdrop_stage(
    ctx: &egui::Context,
    stage: &PartyStageState<'_>,
    host: &Arc<Mutex<PartyGlHost>>,
    opts: &mut VisualizerOptions,
    opts_changed: &mut bool,
    action: &mut VisualizerAction,
    overlay: impl FnOnce(&egui::Ui, Rect, StageGate),
) {
    let unavailable = stage.unavailable_scenes;
    let active_scene = available_or_fallback(opts.party_preset, unavailable);
    if opts.party_preset % PRESET_COUNT != active_scene {
        opts.party_preset = active_scene;
    }
    if !stage.fullscreen {
        toolbar::show(ctx, "visualizer-backdrop-bar", |ui| {
            let selected = draw_backdrop_toolbar(
                ui,
                stage.playing_mix,
                stage.video_export_active,
                unavailable,
                opts,
                opts_changed,
                action,
            );
            if selected {
                super::lock_ok(host).request_original(opts.party_preset, false);
            }
        });
    }

    let excluded_mask = voyage_excluded_mask(opts.party_voyage) | unavailable;
    super::lock_ok(host).set_repeat_cooldown_seconds(opts.party_repeat_cooldown_seconds);
    let auto_advance = AutoAdvanceConfig {
        enabled: opts.party_auto_advance,
        cadence: opts.party_auto_advance_cadence(),
        excluded_mask,
        semantic: AutoAdvanceConfig::match_scenes(opts, excluded_mask),
    };
    let mut preset = opts.party_preset;
    let picture = Picture::of(opts);
    let backdrop = prepare_backdrop(
        host,
        stage,
        &mut preset,
        auto_advance,
        picture,
        opts_changed,
    );
    opts.party_preset = preset;

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(Color32::BLACK).inner_margin(0))
        .show(ctx, |ui| {
            let rect = ui.available_rect_before_wrap();
            let response = ui.allocate_rect(rect, Sense::click());
            if response.double_clicked() {
                action.toggle_fullscreen = true;
            }
            paint_backdrop(ui, rect, host, &backdrop);
            let gate = backdrop.frame.stage_gate(rect, |preset| {
                host.lock()
                    .map_or(BACKDROP_SIZE, |host| host.backdrop_size(preset))
            });
            overlay(ui, rect, gate);
        });
}

fn prepare_backdrop(
    host: &Arc<Mutex<PartyGlHost>>,
    stage: &PartyStageState<'_>,
    preset: &mut usize,
    auto_advance: AutoAdvanceConfig,
    picture: Picture,
    opts_changed: &mut bool,
) -> BackdropFrame {
    let frame = prepare_frame_data(host, stage, preset, auto_advance, picture, opts_changed);
    let failure = host
        .lock()
        .ok()
        .and_then(|guard| guard.failure(stage.generation).map(str::to_owned));
    BackdropFrame { frame, failure }
}

fn paint_backdrop(
    ui: &egui::Ui,
    rect: Rect,
    host: &Arc<Mutex<PartyGlHost>>,
    backdrop: &BackdropFrame,
) {
    if rect.width() < 16.0 || rect.height() < 16.0 {
        return;
    }
    if let Some(err) = &backdrop.failure {
        paint_stage_message(ui, rect, format!("Shader backdrop unavailable: {err}"));
        return;
    }
    paint_gl_canvas(ui, rect, Arc::clone(host), Arc::clone(&backdrop.frame));
    if let Some(err) = host
        .lock()
        .ok()
        .and_then(|host| host.preset_failure(backdrop.frame.active_preset))
    {
        paint_stage_message(ui, rect, err);
    }
}

fn paint_stage_message(ui: &egui::Ui, rect: Rect, message: String) {
    let color = roles().coral;
    let area = rect.shrink(16.0);
    let mut job = egui::text::LayoutJob::simple(
        message,
        egui::FontId::proportional(14.0),
        color,
        area.width().max(1.0),
    );
    job.halign = egui::Align::Center;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    let origin = area.center() - galley.rect.center().to_vec2();
    ui.painter()
        .with_clip_rect(area)
        .galley(origin, galley, color);
}

fn prepare_frame_data(
    host: &Arc<Mutex<PartyGlHost>>,
    stage: &PartyStageState<'_>,
    preset: &mut usize,
    auto_advance: AutoAdvanceConfig,
    picture: Picture,
    opts_changed: &mut bool,
) -> Arc<PartyUniformFrame> {
    let frame = super::lock_ok(host).step_frame(
        stage,
        preset,
        auto_advance,
        picture,
        opts_changed,
        FrameTiming::Live(Instant::now()),
    );
    Arc::new(frame)
}

impl PartyGlHost {
    pub(super) fn set_repeat_cooldown_seconds(&mut self, seconds: u32) {
        self.sequencer.set_repeat_cooldown_seconds(seconds);
    }

    /// Step the sequencer by an exact offline frame interval `dt` (seconds) and
    /// produce the shader uniform snapshot for that frame.
    pub(super) fn prepare_offline_frame(
        &mut self,
        stage: &PartyStageState<'_>,
        preset: &mut usize,
        auto_advance: AutoAdvanceConfig,
        picture: Picture,
        dt: f64,
    ) -> PartyUniformFrame {
        let mut ignored = false;
        self.step_frame(
            stage,
            preset,
            auto_advance,
            picture,
            &mut ignored,
            FrameTiming::Offline(dt),
        )
    }

    fn step_frame(
        &mut self,
        stage: &PartyStageState<'_>,
        preset: &mut usize,
        auto_advance: AutoAdvanceConfig,
        picture: Picture,
        opts_changed: &mut bool,
        timing: FrameTiming,
    ) -> PartyUniformFrame {
        // A stopped song lights nothing, and the analysis holds its last sound.
        let silence = BandFeatures::default();
        let bands = if stage.playing_mix {
            stage.bands
        } else {
            &silence
        };
        let drivers = Drivers::of(bands);
        let time_sec = timing.advance(&mut self.sequencer, drivers, stage.beat, stage.playing_mix);
        self.sequencer.update_bass_breath(bands.slow[0]);
        let band_energy = drivers.split_bands(bands.slow);
        self.sequencer.update_tunnel_motion(
            band_energy,
            drivers.balanced_activity(),
            drivers.smoothness(),
            stage.playing_mix,
        );
        let semantic = auto_advance.needs_director().then(|| SemanticContext {
            catalog: self
                .tag_catalog
                .get_or_insert_with(SceneTagCatalog::load_runtime),
            sample_map: stage.sample_map,
            sections: stage.sections,
            audio_bars: stage.audio_bars,
            bpm: stage.beat.bpm,
            live_mood: WindowMood::from_bands(bands),
        });
        self.sequencer.update_beat(
            preset,
            auto_advance,
            opts_changed,
            stage.beat,
            stage.playing_mix,
            semantic,
        );
        let dt = self.sequencer.last_dt as f32;
        let sequencer = &self.sequencer;
        let time = time_sec as f32;
        let tunnel_tint = sequencer.tunnel_tint(|preset| {
            gate_color(
                if preset == sequencer.current {
                    sequencer.active_slot()
                } else {
                    sequencer.render_slot(preset)
                },
                time,
            )
        });
        PartyUniformFrame {
            generation: stage.generation,
            time,
            beat_phase: stage.beat.beat_phase,
            bar_phase: stage.beat.bar_phase,
            beat_index: stage.beat.bar_index as f32 * 4.0
                + (stage.beat.bar_phase * 4.0).floor().clamp(0.0, 3.0),
            drivers,
            slow: bands.slow,
            active_preset: sequencer.active_slot(),
            outgoing_preset: sequencer.outgoing_slot(),
            outgoing_snapshot_id: sequencer.outgoing_snapshot_id,
            blend: sequencer.blend,
            fade: sequencer.fade_visibility,
            passage: sequencer.passage(),
            side_a: Side {
                shot: sequencer.outgoing_shot,
                light: sequencer.outgoing_light,
            },
            side_b: Side {
                shot: sequencer.shot,
                light: sequencer.light,
            },
            tunnel_tint,
            upcoming: sequencer.upcoming_slot(),
            spectrum_bytes: pack_spectrum_rgba(&bands.spectrum_64),
            frame_scale: if timing.is_offline() {
                (dt * 60.0).max(0.25)
            } else {
                (dt * 60.0).clamp(0.25, 4.0)
            },
            travel: sequencer.travel_sec as f32,
            travel_speed: sequencer.smoothed_travel_norm as f32,
            band_energy,
            band_phase: sequencer.band_phase.map(|p| p as f32),
            frame_blend: picture.frame_blend,
            grain: picture.grain_sigma(),
            seed: sequencer.frames,
        }
    }
}

fn pack_spectrum_rgba(bins: &[f32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(bins.len().max(1) * 4);
    for &v in bins {
        let q = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        bytes.extend_from_slice(&[q, q, q, 255]);
    }
    if bytes.is_empty() {
        bytes.extend_from_slice(&[0, 0, 0, 255]);
    }
    bytes
}

fn paint_gl_canvas(
    ui: &egui::Ui,
    rect: Rect,
    host: Arc<Mutex<PartyGlHost>>,
    frame: Arc<PartyUniformFrame>,
) {
    let callback = egui_glow::CallbackFn::new(move |info, painter| {
        if let Ok(mut guard) = host.lock() {
            guard.render(painter.gl(), &info, &frame);
        }
    });
    ui.painter().add(egui::PaintCallback {
        rect,
        callback: Arc::new(callback),
    });
}

fn draw_backdrop_toolbar(
    ui: &mut egui::Ui,
    playing_mix: bool,
    video_export_active: Option<bool>,
    unavailable: u128,
    opts: &mut VisualizerOptions,
    opts_changed: &mut bool,
    action: &mut VisualizerAction,
) -> bool {
    draw_mode_tabs(ui, &mut opts.mode, opts_changed);
    let selected = draw_scene_controls(
        ui,
        &mut opts.party_preset,
        unavailable,
        opts_changed,
        action,
    );
    draw_auto_advance_controls(ui, opts, unavailable, opts_changed);
    draw_transport_group(ui, playing_mix, video_export_active, action);
    selected
}

fn draw_scene_controls(
    ui: &mut egui::Ui,
    scene: &mut usize,
    unavailable: u128,
    opts_changed: &mut bool,
    action: &mut VisualizerAction,
) -> bool {
    let current = available_or_fallback(*scene, unavailable);
    let name = PRESETS[current].name;
    let width = toolbar::choice_width(ui, name, 150.0);
    toolbar::group(ui, &[toolbar::KEY_HEIGHT, width, toolbar::KEY_HEIGHT]);
    let mut chosen = None;
    if toolbar::arrow(ui, "Previous scene", Vec2::LEFT)
        .hover_hint("Previous scene ([)")
        .clicked()
    {
        chosen = Some(step_scene_available(current, -1, unavailable));
    }
    toolbar::choice(ui, "Scene", name, width, |ui, opened| {
        draw_scene_menu(ui, current, opened, unavailable, &mut chosen, action);
    });
    if toolbar::arrow(ui, "Next scene", Vec2::RIGHT)
        .hover_hint("Next scene (])")
        .clicked()
    {
        chosen = Some(step_scene_available(current, 1, unavailable));
    }
    if let Some(id) = chosen {
        *scene = id;
        *opts_changed |= id != current;
    }
    chosen.is_some()
}

fn draw_scene_menu(
    ui: &mut egui::Ui,
    current: usize,
    opened: bool,
    unavailable: u128,
    chosen: &mut Option<usize>,
    action: &mut VisualizerAction,
) {
    let mut first = true;
    for (heading, scenes) in preset_groups() {
        let visible: Vec<usize> = scenes
            .iter()
            .copied()
            .filter(|&scene| !is_scene_unavailable(unavailable, scene))
            .collect();
        if visible.is_empty() {
            continue;
        }
        toolbar::menu_heading(ui, heading, first);
        first = false;
        for scene in visible {
            if toolbar::menu_row(ui, PRESETS[scene].name, current == scene, opened) {
                *chosen = Some(scene);
            }
        }
    }
    if unavailable & LANDSCAPE_MASK != 0 {
        ui.add_space(4.0);
        ui.separator();
        ui.label(
            egui::RichText::new("Download the Visualizer backdrop pack to unlock landscapes.")
                .small()
                .color(roles().muted),
        );
        if toolbar::menu_row(ui, "Download 4K backdrops…", false, false) {
            action.open_downloads = true;
        }
    }
}

/// The scene `step` places from `current` in the order of the scene list,
/// which starts again after its last scene.
#[cfg(test)]
pub(super) fn step_scene(current: usize, step: isize) -> usize {
    step_scene_available(current, step, 0)
}

/// The available scene `step` places from `current`, skipping scenes in
/// `unavailable`.
pub(super) fn step_scene_available(current: usize, step: isize, unavailable: u128) -> usize {
    let available: Vec<usize> = preset_groups()
        .flat_map(|(_, scenes)| scenes.iter().copied())
        .filter(|&scene| !is_scene_unavailable(unavailable, scene))
        .collect();
    if available.is_empty() {
        return current % PRESET_COUNT;
    }
    let at = available
        .iter()
        .position(|&scene| scene == current)
        .unwrap_or(0);
    let next = (at as isize + step).rem_euclid(available.len() as isize);
    available[next as usize]
}

fn effective_party_voyage(voyage: PartyVoyage, unavailable: u128) -> PartyVoyage {
    if voyage_has_available_scenes(voyage, unavailable) {
        voyage
    } else {
        PartyVoyage::Abstract3d
    }
}

fn draw_voyage_choice(
    ui: &mut egui::Ui,
    effective_voyage: PartyVoyage,
    voyage_width: f32,
    unavailable: u128,
    opts: &mut VisualizerOptions,
    opts_changed: &mut bool,
) {
    toolbar::choice(
        ui,
        "Voyage",
        effective_voyage.label(),
        voyage_width,
        |ui, opened| {
            for (voyage, label) in PARTY_VOYAGE_CHOICES {
                if !voyage_has_available_scenes(voyage, unavailable) {
                    continue;
                }
                if toolbar::menu_row(ui, label, effective_voyage == voyage, opened) {
                    opts.party_voyage = voyage;
                    *opts_changed = true;
                }
            }
        },
    )
    .hover_hint(
        "Voyage: the scenes that Auto-advance uses. Semantic picks scenes that fit the sound.",
    );
}

fn draw_auto_advance_controls(
    ui: &mut egui::Ui,
    opts: &mut VisualizerOptions,
    unavailable: u128,
    opts_changed: &mut bool,
) {
    const TOGGLE: &str = "Auto-advance";
    let current = opts.party_auto_advance_cadence();
    let timing = current.label();
    let effective_voyage = effective_party_voyage(opts.party_voyage, unavailable);
    let timing_width = toolbar::choice_width(ui, &timing, 0.0);
    let voyage_width = toolbar::choice_width(ui, effective_voyage.label(), 0.0);
    let widths = [toolbar::key_width(ui, TOGGLE), timing_width, voyage_width];
    let shown = if opts.party_auto_advance { 3 } else { 1 };
    toolbar::group(ui, &widths[..shown]);
    *opts_changed |= toolbar::toggle(ui, TOGGLE, &mut opts.party_auto_advance)
        .hover_hint("Change the scene by itself while the song plays")
        .changed();
    if shown == 1 {
        return;
    }
    toolbar::choice(ui, "Advance timing", &timing, timing_width, |ui, opened| {
        for (choice, label) in PARTY_AUTO_ADVANCE_CHOICES {
            if toolbar::menu_row(ui, label, current == choice, opened) {
                opts.set_party_auto_advance_cadence(choice);
                *opts_changed = true;
            }
        }
    })
    .hover_hint(
        "Semantic timing sets scene length. In Abstract & 3D it also matches scenes \
         to tags, energy and tempo.",
    );
    draw_voyage_choice(
        ui,
        effective_voyage,
        voyage_width,
        unavailable,
        opts,
        opts_changed,
    );
}

#[path = "party/gl_objects.rs"]
mod gl_objects;
#[path = "party/gl_state.rs"]
mod gl_state;
#[cfg(all(test, windows))]
pub(super) use gl_state::create_rgba_target;
use gl_state::*;
#[path = "party/nv12.rs"]
mod nv12;
pub(super) use nv12::VideoTarget;
#[path = "party/render.rs"]
mod render;
use render::PartyGlResources;

#[cfg(test)]
#[path = "party/tests.rs"]
mod tests;
