//! OpenGL fragment-shader Party mode with ping-pong FBO feedback and auto-advance.

use super::super::{form, hardware, roles, theme};
use super::backdrop_loader::{BackdropLoader, DecodedBackdrop, Texels};
use super::drivers::Drivers;
use super::semantic::{SceneTagCatalog, SemanticContext, WindowMood};
use super::sequencer::{
    AutoAdvanceConfig, GateLight, PartySequencer, Passage, Shot, camera, gate_of, screen_gate,
    smoothstep,
};
use super::shaders::{
    ANCIENT_REALMS_CYCLE, ARCTIC_CYCLE, BackdropFiles, COMPOSE_FRAG, FULLSCREEN_VERT,
    NEON_FUTURE_CYCLE, PRESET_COUNT, PRESETS, Pass, PresetKind, WILD_EARTH_CYCLE,
    present_fragment_source, preset_fragment_source, voyage_excluded_mask,
};
use super::{
    VisualizerAction, draw_mode_tabs, show_toolbar_panel, toolbar_button, toolbar_divider,
    toolbar_toggle,
};
use eframe::egui::{self, Color32, Rect, Sense};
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

/// Sub-frames of one frame with shutter motion blur.
const SHUTTER_SAMPLES: usize = 4;
/// The shutter is open for half the frame: a 180 degree shutter.
const SHUTTER_SHARE: f32 = 0.5;
/// The grain's standard deviation in the midtones, at full opacity.
const GRAIN_SIGMA: f32 = 0.05;
/// What stays of the last composed frame after a 60 FPS frame, with frame
/// blending.
const FRAME_BLEND_KEEP: f32 = 0.5;
/// A backdrop's size until its own is known.
const BACKDROP_SIZE: [f32; 2] = [3840.0, 2160.0];
/// The longest radial smear of a push, as a share of the way to the gate.
const MAX_ZOOM_BLUR: f32 = 0.12;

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
    pub(in super::super) video_export_active: bool,
}

#[derive(Default)]
pub(in super::super) struct PartyGlHost {
    sequencer: PartySequencer,
    tag_catalog: Option<Arc<SceneTagCatalog>>,
    gl_res: Option<PartyGlResources>,
    /// Why the window with this generation has no backdrop. The next window
    /// tries again.
    failed: Option<(u64, String)>,
}

impl PartyGlHost {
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
        let slot = &self.gl_res.as_ref()?.scene.presets[preset % PRESET_COUNT];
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

    pub(super) fn keep_start_preset(&mut self) {
        self.sequencer.keep_start_preset();
    }

    fn backdrop_size(&self, preset: usize) -> [f32; 2] {
        self.gl_res
            .as_ref()
            .and_then(|res| res.scene.presets[preset % PRESET_COUNT].backdrop.as_ref())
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
    /// The shader clock's rate and the song's beats, per second, which place
    /// the shutter's sub-frames in time.
    time_rate: f32,
    travel: f32,
    travel_rate: f32,
    travel_speed: f32,
    band_energy: [f32; 4],
    band_phase: [f32; 4],
    band_phase_rate: [f32; 4],
    beats_per_second: f32,
    /// How long the shutter is open, in seconds; zero without shutter blur.
    shutter: f32,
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
fn gate_color(preset: usize, time: f32) -> [f32; 3] {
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
    pub(super) shutter_blur: bool,
    pub(super) frame_blend: bool,
    pub(super) film_grain: bool,
    pub(super) grain_opacity: f32,
}

impl Picture {
    pub(super) fn of(opts: &VisualizerOptions) -> Self {
        Self {
            shutter_blur: opts.shutter_blur,
            frame_blend: opts.frame_blend,
            film_grain: opts.film_grain,
            grain_opacity: opts.grain_opacity,
        }
    }

    fn shutter_sec(self, dt: f32, offline: bool) -> f32 {
        if !self.shutter_blur {
            return 0.0;
        }
        (if offline { dt } else { dt.min(0.05) }) * SHUTTER_SHARE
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
    if !stage.fullscreen {
        theme::with_hardware(|| {
            show_toolbar_panel(ctx, "visualizer-backdrop-bar", |ui| {
                draw_backdrop_toolbar(
                    ui,
                    stage.playing_mix,
                    stage.video_export_active,
                    opts,
                    opts_changed,
                    action,
                );
            });
        });
    }

    let auto_advance = AutoAdvanceConfig {
        enabled: opts.party_auto_advance,
        sections: opts.party_auto_advance_sections,
        bars: opts.party_auto_advance_bars,
        excluded_mask: voyage_excluded_mask(opts.party_voyage),
        semantic: opts.party_voyage == PartyVoyage::Semantic,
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
    let mut guard = super::lock_ok(host);
    let frame = guard.step_frame(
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
        let semantic = (auto_advance.enabled && auto_advance.semantic).then(|| SemanticContext {
            catalog: self
                .tag_catalog
                .get_or_insert_with(SceneTagCatalog::load_runtime),
            sample_map: stage.sample_map,
            sections: stage.sections,
            audio_bars: stage.audio_bars,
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
        let beats_per_second = if stage.playing_mix {
            (stage.beat.bpm / 60.0) as f32
        } else {
            0.0
        };
        let sequencer = &self.sequencer;
        let time = time_sec as f32;
        let tunnel_tint = sequencer.tunnel_tint(|preset| gate_color(preset, time));
        PartyUniformFrame {
            generation: stage.generation,
            time,
            beat_phase: stage.beat.beat_phase,
            bar_phase: stage.beat.bar_phase,
            beat_index: stage.beat.bar_index as f32 * 4.0
                + (stage.beat.bar_phase * 4.0).floor().clamp(0.0, 3.0),
            drivers,
            slow: bands.slow,
            active_preset: sequencer.current,
            outgoing_preset: sequencer.outgoing,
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
            upcoming: sequencer.upcoming(),
            spectrum_bytes: pack_spectrum_rgba(&bands.spectrum_64),
            frame_scale: if timing.is_offline() {
                (dt * 60.0).max(0.25)
            } else {
                (dt * 60.0).clamp(0.25, 4.0)
            },
            time_rate: sequencer.last_speed as f32,
            travel: sequencer.travel_sec as f32,
            travel_rate: sequencer.travel_rate as f32,
            travel_speed: sequencer.smoothed_travel_norm as f32,
            band_energy,
            band_phase: sequencer.band_phase.map(|p| p as f32),
            band_phase_rate: sequencer.band_phase_rate.map(|r| r as f32),
            beats_per_second,
            shutter: picture.shutter_sec(dt, timing.is_offline()),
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
    video_export_active: bool,
    opts: &mut VisualizerOptions,
    opts_changed: &mut bool,
    action: &mut VisualizerAction,
) {
    let compact = ui.available_width() < 900.0;
    if compact {
        ui.vertical(|ui| {
            ui.horizontal_wrapped(|ui| {
                draw_mode_tabs(ui, &mut opts.mode, opts_changed);
                toolbar_divider(ui);
                draw_preset_controls(ui, &mut opts.party_preset, opts_changed);
            });
            ui.horizontal_wrapped(|ui| {
                draw_auto_advance_controls(ui, opts, opts_changed);
                toolbar_divider(ui);
                draw_transport_controls(ui, playing_mix, video_export_active, action);
            });
        });
        return;
    }
    ui.horizontal_wrapped(|ui| {
        draw_mode_tabs(ui, &mut opts.mode, opts_changed);
        toolbar_divider(ui);
        draw_preset_controls(ui, &mut opts.party_preset, opts_changed);
        toolbar_divider(ui);
        draw_auto_advance_controls(ui, opts, opts_changed);
        toolbar_divider(ui);
        draw_transport_controls(ui, playing_mix, video_export_active, action);
    });
}

fn draw_transport_controls(
    ui: &mut egui::Ui,
    playing_mix: bool,
    video_export_active: bool,
    action: &mut VisualizerAction,
) {
    let play_label = if playing_mix {
        "Pause (Space)"
    } else {
        "Play (Space)"
    };
    let play_lit = playing_mix.then_some(hardware::key::Lit::Lime);
    if toolbar_button(ui, play_label, play_lit).clicked() {
        action.play_pause = true;
    }
    if toolbar_button(ui, "Full (F11)", None).clicked() {
        action.toggle_fullscreen = true;
    }
    let export_lit = video_export_active.then_some(hardware::key::Lit::Amber);
    if toolbar_button(ui, "Export MP4…", export_lit)
        .on_hover_text("Export Party Visualizer video as MP4")
        .clicked()
    {
        action.open_export_video = true;
    }
}

fn draw_preset_group(
    ui: &mut egui::Ui,
    current: usize,
    preset: &mut usize,
    opts_changed: &mut bool,
    heading: &str,
    indices: &[usize],
) {
    ui.add_space(4.0);
    ui.colored_label(roles().legend, heading);
    for &idx in indices {
        if ui
            .selectable_label(current == idx, PRESETS[idx].name)
            .clicked()
            && current != idx
        {
            *preset = idx;
            *opts_changed = true;
            ui.close();
        }
    }
}

fn draw_preset_controls(ui: &mut egui::Ui, preset: &mut usize, opts_changed: &mut bool) {
    let current = *preset % PRESET_COUNT;
    if toolbar_button(ui, "<", None)
        .on_hover_text("Previous preset ([)")
        .clicked()
    {
        *preset = (current + PRESET_COUNT - 1) % PRESET_COUNT;
        *opts_changed = true;
    }
    let response = egui::ComboBox::from_id_salt("visualizer-backdrop-preset")
        .selected_text(PRESETS[current].name)
        .width(150.0)
        .height(380.0)
        .show_ui(ui, |ui| {
            draw_preset_menu(ui, current, preset, opts_changed);
        });
    form::choice_named(&response.response, "Preset", PRESETS[current].name);
    if toolbar_button(ui, ">", None)
        .on_hover_text("Next preset (])")
        .clicked()
    {
        *preset = (current + 1) % PRESET_COUNT;
        *opts_changed = true;
    }
}

fn draw_preset_menu(
    ui: &mut egui::Ui,
    current: usize,
    preset: &mut usize,
    opts_changed: &mut bool,
) {
    theme::without_hardware(|| {
        ui.spacing_mut().interact_size.y = 26.0;
        for (heading, indices) in preset_groups() {
            draw_preset_group(ui, current, preset, opts_changed, heading, &indices);
        }
    });
}

pub(super) fn preset_groups() -> [(&'static str, Vec<usize>); 5] {
    let gate_travel = PRESETS
        .iter()
        .enumerate()
        .filter_map(|(idx, preset)| (preset.kind == PresetKind::Gate).then_some(idx))
        .collect();
    [
        ("Gate Travel & Abstract", gate_travel),
        ("Wild Earth", WILD_EARTH_CYCLE.to_vec()),
        ("Ancient Realms", ANCIENT_REALMS_CYCLE.to_vec()),
        ("Arctic", ARCTIC_CYCLE.to_vec()),
        ("Neon Future", NEON_FUTURE_CYCLE.to_vec()),
    ]
}

fn draw_auto_advance_controls(
    ui: &mut egui::Ui,
    opts: &mut VisualizerOptions,
    opts_changed: &mut bool,
) {
    if toolbar_toggle(ui, "Auto-advance", &mut opts.party_auto_advance).changed() {
        *opts_changed = true;
    }
    if !opts.party_auto_advance {
        return;
    }
    let current = opts.party_auto_advance_cadence();
    let selected = match current {
        None => "Sections".to_string(),
        Some(bars) => format!("{bars} bars"),
    };
    let response = egui::ComboBox::from_id_salt("visualizer-party-bars")
        .selected_text(&selected)
        .width(74.0)
        .show_ui(ui, |ui| {
            theme::without_hardware(|| {
                ui.spacing_mut().interact_size.y = 26.0;
                for (choice, label) in PARTY_AUTO_ADVANCE_CHOICES {
                    if ui.selectable_label(current == choice, label).clicked() {
                        opts.set_party_auto_advance_cadence(choice);
                        *opts_changed = true;
                        ui.close();
                    }
                }
            });
        });
    form::choice_named(&response.response, "Advance timing", &selected);
    draw_voyage_choice(ui, opts, opts_changed);
}

fn draw_voyage_choice(ui: &mut egui::Ui, opts: &mut VisualizerOptions, opts_changed: &mut bool) {
    let current = opts.party_voyage;
    let response = egui::ComboBox::from_id_salt("visualizer-party-voyage")
        .selected_text(current.label())
        .width(106.0)
        .show_ui(ui, |ui| {
            theme::without_hardware(|| {
                ui.spacing_mut().interact_size.y = 26.0;
                for (voyage, label) in PARTY_VOYAGE_CHOICES {
                    if ui.selectable_label(current == voyage, label).clicked() && current != voyage
                    {
                        opts.party_voyage = voyage;
                        *opts_changed = true;
                        ui.close();
                    }
                }
            });
        });
    form::choice_named(&response.response, "Voyage", current.label());
}

#[path = "party/gl_state.rs"]
mod gl_state;
use gl_state::*;
pub(super) use gl_state::{FboTarget, create_rgba_target};
#[path = "party/render.rs"]
mod render;
use render::PartyGlResources;

#[cfg(test)]
#[path = "party/tests.rs"]
mod tests;
