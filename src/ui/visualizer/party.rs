//! OpenGL fragment-shader Party mode with ping-pong FBO feedback and auto-advance.

use super::super::{hardware, roles, theme};
use super::drivers::Drivers;
use super::shaders::{
    COMPOSE_FRAG, FULLSCREEN_VERT, PRESET_COUNT, PRESETS, Pass, present_fragment_source,
    preset_fragment_source,
};
use super::{
    VisualizerAction, draw_mode_tabs, show_toolbar_panel, toolbar_button, toolbar_divider,
    toolbar_toggle,
};
use eframe::egui::{self, Color32, Rect, Sense};
use eframe::egui_glow::{self, glow};
use eframe::glow::HasContext as _;
use mixjam_techno::application::analysis::{BandFeatures, BeatClock};
use mixjam_techno::application::options::VisualizerOptions;
use std::num::NonZeroU32;
use std::sync::{Arc, Mutex};
use std::time::Instant;

const AUTO_ADVANCE_CHOICES: [u32; 3] = [8, 16, 32];

/// Sub-frames of one frame with shutter motion blur.
const SHUTTER_SAMPLES: usize = 4;
/// The shutter is open for half the frame: a 180 degree shutter.
const SHUTTER_SHARE: f32 = 0.5;
/// The grain's standard deviation in the midtones, at full opacity.
const GRAIN_SIGMA: f32 = 0.05;
/// What stays of the last composed frame after a 60 FPS frame, with frame
/// blending.
const FRAME_BLEND_KEEP: f32 = 0.5;

pub(in super::super) struct PartyStageState<'a> {
    /// The band features of the sound that is heard when the frame shows.
    pub(in super::super) bands: &'a BandFeatures,
    pub(in super::super) beat: &'a BeatClock,
    pub(in super::super) generation: u64,
    pub(in super::super) playing_mix: bool,
    pub(in super::super) fullscreen: bool,
}

#[derive(Default)]
pub(in super::super) struct PartyGlHost {
    sequencer: PartySequencer,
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

    pub(super) fn jump_preset(&mut self, preset: usize) {
        self.sequencer.jump_to(preset);
    }
}

struct PartySequencer {
    time_sec: f64,
    last_frame: Option<Instant>,
    /// The length of the last frame, in seconds.
    last_dt: f64,
    /// The rate of the shader clock in the last frame.
    last_speed: f64,
    /// Frames drawn, which seed the grain.
    frames: u32,
    current: usize,
    outgoing: Option<usize>,
    crossfade_bar: Option<u32>,
    blend: f32,
    last_bar: Option<u32>,
    bars_since_switch: u32,
}

impl Default for PartySequencer {
    fn default() -> Self {
        Self {
            time_sec: 0.0,
            last_frame: None,
            last_dt: 0.016,
            last_speed: 0.0,
            frames: 0,
            current: 0,
            outgoing: None,
            crossfade_bar: None,
            blend: 1.0,
            last_bar: None,
            bars_since_switch: 0,
        }
    }
}

#[derive(Clone, Copy)]
struct AutoAdvanceConfig {
    enabled: bool,
    bars: u32,
}

impl PartySequencer {
    fn jump_to(&mut self, preset: usize) {
        self.current = preset % PRESET_COUNT;
        self.outgoing = None;
        self.crossfade_bar = None;
        self.blend = 1.0;
        self.bars_since_switch = 0;
    }

    fn advance_time(&mut self, now: Instant, energy: f32) -> f64 {
        let dt = self
            .last_frame
            .map_or(0.016, |prev| now.duration_since(prev).as_secs_f64())
            .clamp(0.001, 0.1);
        self.last_frame = Some(now);
        let speed = 0.20 + 2.40 * f64::from(energy.clamp(0.0, 1.5));
        self.time_sec += dt * speed;
        self.last_dt = dt;
        self.last_speed = speed;
        self.frames = self.frames.wrapping_add(1);
        self.time_sec
    }

    fn update_beat(
        &mut self,
        preset: &mut usize,
        auto_advance: AutoAdvanceConfig,
        opts_changed: &mut bool,
        beat: &BeatClock,
        playing_mix: bool,
    ) {
        let clamped_opt = *preset % PRESET_COUNT;
        if clamped_opt != self.current {
            self.jump_to(clamped_opt);
        }
        if playing_mix && auto_advance.enabled {
            self.step_auto_advance(preset, auto_advance.bars, opts_changed, beat);
        } else {
            self.last_bar = None;
        }
        if let Some(fade_bar) = self.crossfade_bar {
            if playing_mix && beat.bar_index == fade_bar {
                self.blend = beat.bar_phase.clamp(0.0, 1.0);
            } else {
                self.outgoing = None;
                self.crossfade_bar = None;
                self.blend = 1.0;
            }
        }
    }

    fn step_auto_advance(
        &mut self,
        preset: &mut usize,
        auto_advance_bars: u32,
        opts_changed: &mut bool,
        beat: &BeatClock,
    ) {
        let Some(prev) = self.last_bar else {
            self.last_bar = Some(beat.bar_index);
            return;
        };
        if beat.bar_index == prev {
            return;
        }
        // A seek enters one new bar, however far it goes.
        self.last_bar = Some(beat.bar_index);
        self.bars_since_switch += 1;
        if self.bars_since_switch >= auto_advance_bars.max(1) {
            let old = self.current;
            self.current = (old + 1) % PRESET_COUNT;
            self.outgoing = Some(old);
            self.crossfade_bar = Some(beat.bar_index);
            self.blend = beat.bar_phase.clamp(0.0, 1.0);
            self.bars_since_switch = 0;
            *preset = self.current;
            *opts_changed = true;
        }
    }
}

struct BackdropFrame {
    frame: Arc<PartyUniformFrame>,
    failure: Option<String>,
}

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
    blend: f32,
    spectrum_bytes: Vec<u8>,
    /// Frames of 60 FPS since the last frame.
    frame_scale: f32,
    /// The shader clock's rate and the song's beats, per second, which place
    /// the shutter's sub-frames in time.
    time_rate: f32,
    beats_per_second: f32,
    /// How long the shutter is open, in seconds; zero without shutter blur.
    shutter: f32,
    frame_blend: bool,
    /// The grain's standard deviation; zero without film grain.
    grain: f32,
    seed: u32,
}

/// The picture switches of the Visualizer options.
#[derive(Clone, Copy, Debug, Default)]
struct Picture {
    shutter_blur: bool,
    frame_blend: bool,
    film_grain: bool,
    grain_opacity: f32,
}

impl Picture {
    fn of(opts: &VisualizerOptions) -> Self {
        Self {
            shutter_blur: opts.shutter_blur,
            frame_blend: opts.frame_blend,
            film_grain: opts.film_grain,
            grain_opacity: opts.grain_opacity,
        }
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
    draw_backdrop_stage(ctx, stage, host, opts, opts_changed, action, |_, _| {});
}

pub(super) fn draw_backdrop_stage(
    ctx: &egui::Context,
    stage: &PartyStageState<'_>,
    host: &Arc<Mutex<PartyGlHost>>,
    opts: &mut VisualizerOptions,
    opts_changed: &mut bool,
    action: &mut VisualizerAction,
    overlay: impl FnOnce(&egui::Ui, Rect),
) {
    if !stage.fullscreen {
        theme::with_hardware(|| {
            show_toolbar_panel(ctx, "visualizer-backdrop-bar", |ui| {
                draw_backdrop_toolbar(ui, stage.playing_mix, opts, opts_changed, action);
            });
        });
    }

    let auto_advance = AutoAdvanceConfig {
        enabled: opts.party_auto_advance,
        bars: opts.party_auto_advance_bars,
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
            overlay(ui, rect);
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
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            format!("Shader backdrop unavailable: {err}"),
            egui::FontId::proportional(14.0),
            roles().coral,
        );
        return;
    }
    paint_gl_canvas(ui, rect, Arc::clone(host), Arc::clone(&backdrop.frame));
}

fn prepare_frame_data(
    host: &Arc<Mutex<PartyGlHost>>,
    stage: &PartyStageState<'_>,
    preset: &mut usize,
    auto_advance: AutoAdvanceConfig,
    picture: Picture,
    opts_changed: &mut bool,
) -> Arc<PartyUniformFrame> {
    let now = Instant::now();
    // A stopped song lights nothing, and the analysis holds its last sound.
    let silence = BandFeatures::default();
    let bands = if stage.playing_mix {
        stage.bands
    } else {
        &silence
    };
    let drivers = Drivers::of(bands);
    let mut guard = host.lock().unwrap();
    let time_sec = guard.sequencer.advance_time(now, drivers.energy());
    guard.sequencer.update_beat(
        preset,
        auto_advance,
        opts_changed,
        stage.beat,
        stage.playing_mix,
    );
    let dt = guard.sequencer.last_dt as f32;
    let beats_per_second = if stage.playing_mix {
        (stage.beat.bpm / 60.0) as f32
    } else {
        0.0
    };
    Arc::new(PartyUniformFrame {
        generation: stage.generation,
        time: time_sec as f32,
        beat_phase: stage.beat.beat_phase,
        bar_phase: stage.beat.bar_phase,
        beat_index: stage.beat.bar_index as f32 * 4.0
            + (stage.beat.bar_phase * 4.0).floor().clamp(0.0, 3.0),
        drivers,
        slow: bands.slow,
        active_preset: guard.sequencer.current,
        outgoing_preset: guard.sequencer.outgoing,
        blend: guard.sequencer.blend,
        spectrum_bytes: pack_spectrum_rgba(&bands.spectrum_64),
        frame_scale: (dt * 60.0).clamp(0.25, 4.0),
        time_rate: guard.sequencer.last_speed as f32,
        beats_per_second,
        shutter: if picture.shutter_blur {
            dt.min(0.05) * SHUTTER_SHARE
        } else {
            0.0
        },
        frame_blend: picture.frame_blend,
        grain: if picture.film_grain {
            GRAIN_SIGMA * picture.grain_opacity.clamp(0.0, 1.0)
        } else {
            0.0
        },
        seed: guard.sequencer.frames,
    })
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
    opts: &mut VisualizerOptions,
    opts_changed: &mut bool,
    action: &mut VisualizerAction,
) {
    ui.horizontal_wrapped(|ui| {
        draw_mode_tabs(ui, &mut opts.mode, opts_changed);
        toolbar_divider(ui);
        draw_preset_controls(ui, &mut opts.party_preset, opts_changed);
        toolbar_divider(ui);
        draw_auto_advance_controls(ui, opts, opts_changed);
        toolbar_divider(ui);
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
    });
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
    egui::ComboBox::from_id_salt("visualizer-backdrop-preset")
        .selected_text(PRESETS[current].name)
        .width(154.0)
        .show_ui(ui, |ui| {
            theme::without_hardware(|| {
                ui.spacing_mut().interact_size.y = 26.0;
                for (idx, item) in PRESETS.iter().enumerate() {
                    if ui.selectable_label(current == idx, item.name).clicked() && current != idx {
                        *preset = idx;
                        *opts_changed = true;
                        ui.close();
                    }
                }
            });
        });
    if toolbar_button(ui, ">", None)
        .on_hover_text("Next preset (])")
        .clicked()
    {
        *preset = (current + 1) % PRESET_COUNT;
        *opts_changed = true;
    }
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
    egui::ComboBox::from_id_salt("visualizer-party-bars")
        .selected_text(format!("{} bars", opts.party_auto_advance_bars))
        .width(74.0)
        .show_ui(ui, |ui| {
            theme::without_hardware(|| {
                ui.spacing_mut().interact_size.y = 26.0;
                for bars in AUTO_ADVANCE_CHOICES {
                    let label = format!("{bars} bars");
                    if ui
                        .selectable_label(opts.party_auto_advance_bars == bars, label)
                        .clicked()
                    {
                        opts.party_auto_advance_bars = bars;
                        *opts_changed = true;
                        ui.close();
                    }
                }
            });
        });
}

struct GlStateBackup {
    fbo: Option<glow::Framebuffer>,
    program: Option<glow::Program>,
    vao: Option<glow::VertexArray>,
    viewport: [i32; 4],
    scissor_box: [i32; 4],
    scissor_enabled: bool,
    blend_enabled: bool,
    active_texture: u32,
}

impl GlStateBackup {
    unsafe fn capture(gl: &glow::Context) -> Self {
        let mut viewport = [0_i32; 4];
        let mut scissor_box = [0_i32; 4];
        unsafe {
            gl.get_parameter_i32_slice(glow::VIEWPORT, &mut viewport);
            gl.get_parameter_i32_slice(glow::SCISSOR_BOX, &mut scissor_box);
            let fbo_id = gl.get_parameter_i32(glow::FRAMEBUFFER_BINDING);
            let prog_id = gl.get_parameter_i32(glow::CURRENT_PROGRAM);
            let vao_id = gl.get_parameter_i32(glow::VERTEX_ARRAY_BINDING);
            Self {
                fbo: NonZeroU32::new(fbo_id as u32).map(glow::NativeFramebuffer),
                program: NonZeroU32::new(prog_id as u32).map(glow::NativeProgram),
                vao: NonZeroU32::new(vao_id as u32).map(glow::NativeVertexArray),
                viewport,
                scissor_box,
                scissor_enabled: gl.is_enabled(glow::SCISSOR_TEST),
                blend_enabled: gl.is_enabled(glow::BLEND),
                active_texture: gl.get_parameter_i32(glow::ACTIVE_TEXTURE) as u32,
            }
        }
    }

    unsafe fn restore(&self, gl: &glow::Context) {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, self.fbo);
            gl.use_program(self.program);
            gl.bind_vertex_array(self.vao);
            gl.active_texture(glow::TEXTURE2);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.active_texture(self.active_texture);
            gl.blend_equation_separate(glow::FUNC_ADD, glow::FUNC_ADD);
            gl.blend_func_separate(
                glow::ONE,
                glow::ONE_MINUS_SRC_ALPHA,
                glow::ONE_MINUS_DST_ALPHA,
                glow::ONE,
            );
            gl.viewport(
                self.viewport[0],
                self.viewport[1],
                self.viewport[2],
                self.viewport[3],
            );
            gl.scissor(
                self.scissor_box[0],
                self.scissor_box[1],
                self.scissor_box[2],
                self.scissor_box[3],
            );
            set_cap(gl, glow::SCISSOR_TEST, self.scissor_enabled);
            set_cap(gl, glow::BLEND, self.blend_enabled);
        }
    }
}

unsafe fn set_cap(gl: &glow::Context, cap: u32, enabled: bool) {
    unsafe {
        if enabled {
            gl.enable(cap);
        } else {
            gl.disable(cap);
        }
    }
}

struct FboTarget {
    fbo: glow::Framebuffer,
    tex: glow::Texture,
}

/// A preset's scene and comp programs.
struct PresetPrograms {
    /// Draws the feedback frame from the last one.
    scene: SceneProgram,
    /// Grades the feedback frame for the screen; it is not fed back.
    comp: SceneProgram,
}

impl PresetPrograms {
    unsafe fn compile_all(
        gl: &glow::Context,
        objects: &mut GlObjects,
    ) -> Result<Vec<Self>, String> {
        let mut presets = Vec::with_capacity(PRESET_COUNT);
        for (idx, preset) in PRESETS.iter().enumerate() {
            unsafe {
                let scene = objects
                    .program(gl, &preset_fragment_source(idx, Pass::Scene))
                    .map_err(|err| format!("Preset {} compile error: {err}", preset.name))?;
                let comp = objects
                    .program(gl, &preset_fragment_source(idx, Pass::Comp))
                    .map_err(|err| format!("Preset {} comp compile error: {err}", preset.name))?;
                presets.push(Self {
                    scene: SceneProgram::new(gl, scene),
                    comp: SceneProgram::new(gl, comp),
                });
            }
        }
        Ok(presets)
    }
}

/// A preset pass's program and the places of its frame uniforms, which are
/// looked up once.
struct SceneProgram {
    program: glow::Program,
    time: Option<glow::UniformLocation>,
    resolution: Option<glow::UniformLocation>,
    beat_phase: Option<glow::UniformLocation>,
    bar_phase: Option<glow::UniformLocation>,
    beat_index: Option<glow::UniformLocation>,
    fast: Option<glow::UniformLocation>,
    slow: Option<glow::UniformLocation>,
    punch: Option<glow::UniformLocation>,
    level: Option<glow::UniformLocation>,
    flux: Option<glow::UniformLocation>,
    frame_scale: Option<glow::UniformLocation>,
}

impl SceneProgram {
    unsafe fn new(gl: &glow::Context, program: glow::Program) -> Self {
        unsafe {
            set_samplers(
                gl,
                program,
                &[("u_prev", 0), ("u_spectrum", 1), ("u_mask", 2)],
            );
            let at = |name| gl.get_uniform_location(program, name);
            Self {
                program,
                time: at("u_time"),
                resolution: at("u_resolution"),
                beat_phase: at("u_beat_phase"),
                bar_phase: at("u_bar_phase"),
                beat_index: at("u_beat_index"),
                fast: at("u_fast"),
                slow: at("u_slow"),
                punch: at("u_punch"),
                level: at("u_level"),
                flux: at("u_flux"),
                frame_scale: at("u_frame_scale"),
            }
        }
    }

    /// Set the frame's uniforms for the moment `offset` seconds from the
    /// frame's own, which a shutter's sub-frame shows.
    unsafe fn bind(
        &self,
        gl: &glow::Context,
        size: [i32; 2],
        frame: &PartyUniformFrame,
        offset: f32,
    ) {
        let beats = offset * frame.beats_per_second;
        let phase = frame.beat_phase + beats;
        let v4 = |loc: &Option<glow::UniformLocation>, v: [f32; 4]| unsafe {
            gl.uniform_4_f32(loc.as_ref(), v[0], v[1], v[2], v[3]);
        };
        unsafe {
            gl.uniform_1_f32(self.time.as_ref(), frame.time + offset * frame.time_rate);
            gl.uniform_2_f32(self.resolution.as_ref(), size[0] as f32, size[1] as f32);
            gl.uniform_1_f32(self.beat_phase.as_ref(), phase.rem_euclid(1.0));
            gl.uniform_1_f32(self.beat_index.as_ref(), frame.beat_index + phase.floor());
            gl.uniform_1_f32(
                self.bar_phase.as_ref(),
                (frame.bar_phase + beats / 4.0).rem_euclid(1.0),
            );
            v4(&self.fast, frame.drivers.fast);
            v4(&self.slow, frame.slow);
            v4(&self.punch, frame.drivers.punch);
            gl.uniform_1_f32(self.level.as_ref(), frame.drivers.level);
            gl.uniform_1_f32(self.flux.as_ref(), frame.drivers.flux);
            gl.uniform_1_f32(self.frame_scale.as_ref(), frame.frame_scale);
        }
    }
}

/// The crossfade and frame-blending pass.
struct ComposeProgram {
    program: glow::Program,
    blend: Option<glow::UniformLocation>,
    history_weight: Option<glow::UniformLocation>,
}

impl ComposeProgram {
    unsafe fn new(gl: &glow::Context, program: glow::Program) -> Self {
        unsafe {
            set_samplers(
                gl,
                program,
                &[("u_tex_a", 0), ("u_tex_b", 1), ("u_history", 2)],
            );
            Self {
                program,
                blend: gl.get_uniform_location(program, "u_blend"),
                history_weight: gl.get_uniform_location(program, "u_history_weight"),
            }
        }
    }
}

/// The pass that puts the picture on the screen, with the grain.
struct PresentProgram {
    program: glow::Program,
    grain: Option<glow::UniformLocation>,
    grain_px: Option<glow::UniformLocation>,
    seed: Option<glow::UniformLocation>,
}

impl PresentProgram {
    unsafe fn new(gl: &glow::Context, program: glow::Program) -> Self {
        unsafe {
            set_samplers(gl, program, &[("u_image", 0)]);
            let at = |name| gl.get_uniform_location(program, name);
            Self {
                program,
                grain: at("u_grain"),
                grain_px: at("u_grain_px"),
                seed: at("u_seed"),
            }
        }
    }
}

/// Give each sampler of `program` its texture unit, once.
unsafe fn set_samplers(gl: &glow::Context, program: glow::Program, units: &[(&str, i32)]) {
    unsafe {
        gl.use_program(Some(program));
        for &(name, unit) in units {
            let loc = gl.get_uniform_location(program, name);
            gl.uniform_1_i32(loc.as_ref(), unit);
        }
    }
}

/// The programs and the textures that keep their size.
struct Scene {
    vao: glow::VertexArray,
    compose: ComposeProgram,
    present: PresentProgram,
    presets: Vec<PresetPrograms>,
    spectrum_tex: glow::Texture,
    mask_tex: glow::Texture,
    black_tex: glow::Texture,
}

impl Scene {
    unsafe fn create(gl: &glow::Context, objects: &mut GlObjects) -> Result<Self, String> {
        unsafe {
            let vao = gl.create_vertex_array()?;
            objects.vaos.push(vao);
            let compose = ComposeProgram::new(gl, objects.program(gl, COMPOSE_FRAG)?);
            let present = PresentProgram::new(gl, objects.program(gl, &present_fragment_source())?);
            let presets = PresetPrograms::compile_all(gl, objects)?;
            let spectrum_tex = objects.texture(gl, [64, 1])?;
            let mask_tex = objects.mask_texture(gl)?;
            let black_tex =
                objects.texture_with_data(gl, [1, 1], glow::LINEAR, Some(&[0, 0, 0, 255]))?;
            Ok(Self {
                vao,
                compose,
                present,
                presets,
                spectrum_tex,
                mask_tex,
                black_tex,
            })
        }
    }
}

/// Which feedback texture a preset pass reads as its previous frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FeedbackInput {
    Active(usize),
    Outgoing(usize),
    Black,
}

/// Keeps the outgoing preset's feedback stream separate from the incoming
/// preset's feedback stream across a multi-frame bar crossfade.
#[derive(Default)]
struct CrossfadeFeedback {
    last_outgoing: Option<usize>,
}

impl CrossfadeFeedback {
    fn step(
        &mut self,
        read_idx: usize,
        outgoing_preset: Option<usize>,
    ) -> (FeedbackInput, Option<FeedbackInput>) {
        match outgoing_preset {
            None => {
                self.last_outgoing = None;
                (FeedbackInput::Active(read_idx), None)
            }
            Some(old) if self.last_outgoing != Some(old) => {
                self.last_outgoing = Some(old);
                (FeedbackInput::Black, Some(FeedbackInput::Active(read_idx)))
            }
            Some(_) => (
                FeedbackInput::Active(read_idx),
                Some(FeedbackInput::Outgoing(read_idx)),
            ),
        }
    }

    fn reset(&mut self) {
        self.last_outgoing = None;
    }
}

/// What the shaders draw into, one set per window size.
struct FrameTargets {
    /// The active preset's feedback: each frame reads one and writes the other.
    ping_pong: [FboTarget; 2],
    /// The outgoing preset's feedback during a crossfade.
    outgoing: [FboTarget; 2],
    /// The graded pictures of the active and the outgoing preset, which are
    /// not fed back.
    display: [FboTarget; 2],
    /// The composed frames: frame blending reads the last one.
    composed: [FboTarget; 2],
    size: [i32; 2],
}

impl FrameTargets {
    unsafe fn create(
        gl: &glow::Context,
        size: [i32; 2],
        objects: &mut GlObjects,
    ) -> Result<Self, String> {
        unsafe {
            Ok(Self {
                ping_pong: [
                    objects.feedback_target(gl, size)?,
                    objects.feedback_target(gl, size)?,
                ],
                outgoing: [
                    objects.feedback_target(gl, size)?,
                    objects.feedback_target(gl, size)?,
                ],
                display: [objects.target(gl, size)?, objects.target(gl, size)?],
                composed: [objects.target(gl, size)?, objects.target(gl, size)?],
                size,
            })
        }
    }
}

struct PartyGlResources {
    generation: u64,
    scene_objects: GlObjects,
    scene: Scene,
    target_objects: GlObjects,
    targets: FrameTargets,
    read_idx: usize,
    crossfade: CrossfadeFeedback,
    /// Whether the last composed frame is a picture, which frame blending
    /// can keep; new targets hold black.
    history: bool,
}

impl PartyGlHost {
    fn render(
        &mut self,
        gl: &glow::Context,
        info: &egui::PaintCallbackInfo,
        frame: &PartyUniformFrame,
    ) {
        if self.failure(frame.generation).is_some() {
            return;
        }
        let vp = info.viewport_in_pixels();
        let size = [vp.width_px.max(1), vp.height_px.max(1)];
        let backup = unsafe { GlStateBackup::capture(gl) };
        if self
            .gl_res
            .as_ref()
            .is_some_and(|r| r.generation != frame.generation)
        {
            self.destroy(gl);
        }
        if self.gl_res.is_none() {
            match unsafe { PartyGlResources::init(gl, frame.generation, size) } {
                Ok(res) => self.gl_res = Some(res),
                Err(err) => self.failed = Some((frame.generation, err)),
            }
        }
        if let Some(res) = self.gl_res.as_mut() {
            unsafe {
                res.ensure_size(gl, size);
                res.upload_spectrum(gl, &frame.spectrum_bytes);
                res.draw_frame(gl, info, &backup, frame);
            }
        }
        unsafe { backup.restore(gl) };
    }
}

impl PartyGlResources {
    unsafe fn init(gl: &glow::Context, generation: u64, size: [i32; 2]) -> Result<Self, String> {
        unsafe {
            let (scene_objects, scene) = create_all(gl, |objects| Scene::create(gl, objects))?;
            match create_all(gl, |objects| FrameTargets::create(gl, size, objects)) {
                Ok((target_objects, targets)) => Ok(Self {
                    generation,
                    scene_objects,
                    scene,
                    target_objects,
                    targets,
                    read_idx: 0,
                    crossfade: CrossfadeFeedback::default(),
                    history: false,
                }),
                Err(err) => {
                    scene_objects.delete(gl);
                    Err(err)
                }
            }
        }
    }

    /// Draw into targets of the window's size. Until they can be created, the
    /// last ones stay and the window scales them.
    unsafe fn ensure_size(&mut self, gl: &glow::Context, size: [i32; 2]) {
        if self.targets.size == size {
            return;
        }
        unsafe {
            let created = create_all(gl, |objects| FrameTargets::create(gl, size, objects));
            if let Ok((objects, targets)) = created {
                std::mem::replace(&mut self.target_objects, objects).delete(gl);
                self.targets = targets;
                self.crossfade.reset();
                self.history = false;
            }
        }
    }

    unsafe fn upload_spectrum(&self, gl: &glow::Context, bytes: &[u8]) {
        let bins = (bytes.len() / 4).max(1) as i32;
        unsafe {
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.scene.spectrum_tex));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                bins,
                1,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(bytes)),
            );
        }
    }

    fn feedback_texture(&self, input: FeedbackInput) -> glow::Texture {
        match input {
            FeedbackInput::Active(idx) => self.targets.ping_pong[idx].tex,
            FeedbackInput::Outgoing(idx) => self.targets.outgoing[idx].tex,
            FeedbackInput::Black => self.scene.black_tex,
        }
    }

    unsafe fn draw_frame(
        &mut self,
        gl: &glow::Context,
        info: &egui::PaintCallbackInfo,
        backup: &GlStateBackup,
        frame: &PartyUniformFrame,
    ) {
        let write_idx = 1 - self.read_idx;
        let (active_in, outgoing_in) = self.crossfade.step(self.read_idx, frame.outgoing_preset);
        let active_prev = self.feedback_texture(active_in);
        let outgoing_prev = outgoing_in.map(|input| self.feedback_texture(input));
        let targets = &self.targets;
        let [width, height] = targets.size;

        unsafe {
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.bind_vertex_array(Some(self.scene.vao));
            gl.viewport(0, 0, width, height);

            let active = &targets.display[0];
            let scene = &targets.ping_pong[write_idx];
            self.render_preset(gl, scene, active, active_prev, frame, frame.active_preset);

            let tex_a = if let (Some(old_preset), Some(old_prev)) =
                (frame.outgoing_preset, outgoing_prev)
            {
                let outgoing = &targets.display[1];
                let old_scene = &targets.outgoing[write_idx];
                self.render_preset(gl, old_scene, outgoing, old_prev, frame, old_preset);
                outgoing.tex
            } else {
                active.tex
            };
            let composed = self.compose(gl, tex_a, active.tex, write_idx, frame);
            self.present(gl, info, backup, composed, frame);
        }
        self.read_idx = write_idx;
        self.history = true;
    }

    /// Draw a preset's scene from the last frame into `scene_target`, and
    /// its comp of that scene into `display`. With shutter blur, the scene's
    /// sub-frames are summed in the float target.
    unsafe fn render_preset(
        &self,
        gl: &glow::Context,
        scene_target: &FboTarget,
        display: &FboTarget,
        prev_tex: glow::Texture,
        frame: &PartyUniformFrame,
        preset_idx: usize,
    ) {
        let programs = &self.scene.presets[preset_idx % PRESET_COUNT];
        let size = self.targets.size;
        unsafe {
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.scene.spectrum_tex));
            gl.active_texture(glow::TEXTURE2);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.scene.mask_tex));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(prev_tex));

            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(scene_target.fbo));
            gl.use_program(Some(programs.scene.program));
            if frame.shutter <= 0.0 {
                programs.scene.bind(gl, size, frame, 0.0);
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
            } else {
                gl.clear_color(0.0, 0.0, 0.0, 0.0);
                gl.clear(glow::COLOR_BUFFER_BIT);
                gl.enable(glow::BLEND);
                gl.blend_equation(glow::FUNC_ADD);
                gl.blend_func(glow::CONSTANT_ALPHA, glow::ONE);
                gl.blend_color(0.0, 0.0, 0.0, 1.0 / SHUTTER_SAMPLES as f32);
                for offset in shutter_offsets(frame.shutter) {
                    programs.scene.bind(gl, size, frame, offset);
                    gl.draw_arrays(glow::TRIANGLES, 0, 3);
                }
                gl.disable(glow::BLEND);
            }

            // The comp and the next frame's scene blur with the mipmaps.
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(display.fbo));
            gl.bind_texture(glow::TEXTURE_2D, Some(scene_target.tex));
            gl.generate_mipmap(glow::TEXTURE_2D);
            gl.use_program(Some(programs.comp.program));
            programs.comp.bind(gl, size, frame, 0.0);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
    }

    /// Crossfade the presets and blend in the last composed frame. Returns
    /// the composed frame.
    unsafe fn compose(
        &self,
        gl: &glow::Context,
        tex_a: glow::Texture,
        tex_b: glow::Texture,
        write_idx: usize,
        frame: &PartyUniformFrame,
    ) -> glow::Texture {
        let compose = &self.scene.compose;
        let [history, target] = [
            &self.targets.composed[1 - write_idx],
            &self.targets.composed[write_idx],
        ];
        let blend = if frame.outgoing_preset.is_some() {
            frame.blend
        } else {
            1.0
        };
        let history_weight = if frame.frame_blend && self.history {
            FRAME_BLEND_KEEP.powf(frame.frame_scale)
        } else {
            0.0
        };
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target.fbo));
            gl.use_program(Some(compose.program));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(tex_a));
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(tex_b));
            gl.active_texture(glow::TEXTURE2);
            gl.bind_texture(glow::TEXTURE_2D, Some(history.tex));
            gl.uniform_1_f32(compose.blend.as_ref(), blend);
            gl.uniform_1_f32(compose.history_weight.as_ref(), history_weight);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
        target.tex
    }

    unsafe fn present(
        &self,
        gl: &glow::Context,
        info: &egui::PaintCallbackInfo,
        backup: &GlStateBackup,
        image: glow::Texture,
        frame: &PartyUniformFrame,
    ) {
        let vp = info.viewport_in_pixels();
        let clip = info.clip_rect_in_pixels();
        let present = &self.scene.present;
        // A grain of one pixel at 1080 lines keeps its size on larger screens.
        let grain_px = (vp.height_px as f32 / 1080.0).round().max(1.0);
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, backup.fbo);
            gl.viewport(vp.left_px, vp.from_bottom_px, vp.width_px, vp.height_px);
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(
                clip.left_px,
                clip.from_bottom_px,
                clip.width_px,
                clip.height_px,
            );
            gl.use_program(Some(present.program));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(image));
            gl.uniform_1_f32(present.grain.as_ref(), frame.grain);
            gl.uniform_1_f32(present.grain_px.as_ref(), grain_px);
            gl.uniform_1_u32(present.seed.as_ref(), frame.seed);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
    }

    fn destroy(self, gl: &glow::Context) {
        unsafe {
            self.target_objects.delete(gl);
            self.scene_objects.delete(gl);
        }
    }
}

/// The moments of a shutter's sub-frames, in seconds from the frame's own:
/// spread evenly over the time that the shutter is open, around the frame.
fn shutter_offsets(shutter: f32) -> impl Iterator<Item = f32> {
    (0..SHUTTER_SAMPLES)
        .map(move |index| ((index as f32 + 0.5) / SHUTTER_SAMPLES as f32 - 0.5) * shutter)
}

/// GL objects that are deleted together.
#[derive(Default)]
struct GlObjects {
    vaos: Vec<glow::VertexArray>,
    programs: Vec<glow::Program>,
    textures: Vec<glow::Texture>,
    framebuffers: Vec<glow::Framebuffer>,
}

/// The objects that `create` makes. When it fails, those that it made are
/// deleted.
unsafe fn create_all<T>(
    gl: &glow::Context,
    create: impl FnOnce(&mut GlObjects) -> Result<T, String>,
) -> Result<(GlObjects, T), String> {
    let mut objects = GlObjects::default();
    match create(&mut objects) {
        Ok(created) => Ok((objects, created)),
        Err(err) => {
            unsafe { objects.delete(gl) };
            Err(err)
        }
    }
}

impl GlObjects {
    unsafe fn program(
        &mut self,
        gl: &glow::Context,
        frag_src: &str,
    ) -> Result<glow::Program, String> {
        let program = unsafe { link_program(gl, FULLSCREEN_VERT, frag_src)? };
        self.programs.push(program);
        Ok(program)
    }

    unsafe fn texture(
        &mut self,
        gl: &glow::Context,
        size: [i32; 2],
    ) -> Result<glow::Texture, String> {
        unsafe { self.texture_with_data(gl, size, glow::LINEAR, None) }
    }

    /// A black target of half floats with mipmaps. The feedback keeps the
    /// small values that eight bits would round to a stuck glow or to
    /// bands, and the shaders blur with the mipmaps.
    unsafe fn feedback_target(
        &mut self,
        gl: &glow::Context,
        size: [i32; 2],
    ) -> Result<FboTarget, String> {
        unsafe {
            let tex = self.texture_with_data(gl, [1, 1], glow::LINEAR_MIPMAP_LINEAR, None)?;
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA16F as i32,
                size[0],
                size[1],
                0,
                glow::RGBA,
                glow::HALF_FLOAT,
                glow::PixelUnpackData::Slice(None),
            );
            let target = self.attach(gl, tex)?;
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.generate_mipmap(glow::TEXTURE_2D);
            Ok(target)
        }
    }

    unsafe fn mask_texture(&mut self, gl: &glow::Context) -> Result<glow::Texture, String> {
        let (width, height, rgba) = mask_texels()?;
        let size = [width as i32, height as i32];
        unsafe {
            let tex = self.texture_with_data(gl, size, glow::LINEAR_MIPMAP_LINEAR, Some(&rgba))?;
            gl.generate_mipmap(glow::TEXTURE_2D);
            Ok(tex)
        }
    }

    unsafe fn texture_with_data(
        &mut self,
        gl: &glow::Context,
        size: [i32; 2],
        min_filter: u32,
        rgba: Option<&[u8]>,
    ) -> Result<glow::Texture, String> {
        unsafe {
            let tex = gl.create_texture()?;
            self.textures.push(tex);
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            for (name, value) in [
                (glow::TEXTURE_MIN_FILTER, min_filter),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
            }
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                size[0],
                size[1],
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(rgba),
            );
            Ok(tex)
        }
    }

    /// A black target. A new texture holds whatever the driver left in it, and
    /// the shaders read the last frame.
    unsafe fn target(&mut self, gl: &glow::Context, size: [i32; 2]) -> Result<FboTarget, String> {
        unsafe {
            let tex = self.texture(gl, size)?;
            self.attach(gl, tex)
        }
    }

    unsafe fn attach(
        &mut self,
        gl: &glow::Context,
        tex: glow::Texture,
    ) -> Result<FboTarget, String> {
        unsafe {
            let fbo = gl.create_framebuffer()?;
            self.framebuffers.push(fbo);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(tex),
                0,
            );
            let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            if status != glow::FRAMEBUFFER_COMPLETE {
                return Err(format!("Framebuffer status {status:#06x}"));
            }
            gl.disable(glow::SCISSOR_TEST);
            gl.clear_color(0.0, 0.0, 0.0, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            Ok(FboTarget { fbo, tex })
        }
    }

    unsafe fn delete(self, gl: &glow::Context) {
        unsafe {
            for framebuffer in self.framebuffers {
                gl.delete_framebuffer(framebuffer);
            }
            for texture in self.textures {
                gl.delete_texture(texture);
            }
            for program in self.programs {
                gl.delete_program(program);
            }
            for vao in self.vaos {
                gl.delete_vertex_array(vao);
            }
        }
    }
}

/// The tribal mask as premultiplied RGBA. Linear and mipmap filtering mix a
/// texel with its transparent neighbours; with straight alpha, their black
/// darkens the edge of the artwork.
fn mask_texels() -> Result<(u32, u32, Vec<u8>), String> {
    let (width, height, mut rgba) = crate::ui_icons::load_tribal_mask_rgba()?;
    premultiply_alpha(&mut rgba);
    Ok((width, height, rgba))
}

fn premultiply_alpha(rgba: &mut [u8]) {
    for texel in rgba.as_chunks_mut::<4>().0 {
        let alpha = u16::from(texel[3]);
        for channel in &mut texel[..3] {
            *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8;
        }
    }
}

unsafe fn link_program(
    gl: &glow::Context,
    vert_src: &str,
    frag_src: &str,
) -> Result<glow::Program, String> {
    unsafe {
        let vert = compile_shader(gl, glow::VERTEX_SHADER, vert_src)?;
        let frag = match compile_shader(gl, glow::FRAGMENT_SHADER, frag_src) {
            Ok(f) => f,
            Err(e) => {
                gl.delete_shader(vert);
                return Err(e);
            }
        };
        let prog = gl.create_program().inspect_err(|_| {
            gl.delete_shader(vert);
            gl.delete_shader(frag);
        })?;
        gl.attach_shader(prog, vert);
        gl.attach_shader(prog, frag);
        gl.link_program(prog);
        gl.delete_shader(vert);
        gl.delete_shader(frag);
        if !gl.get_program_link_status(prog) {
            let log = gl.get_program_info_log(prog);
            gl.delete_program(prog);
            return Err(log);
        }
        Ok(prog)
    }
}

unsafe fn compile_shader(gl: &glow::Context, kind: u32, src: &str) -> Result<glow::Shader, String> {
    unsafe {
        let shader = gl.create_shader(kind)?;
        gl.shader_source(shader, src);
        gl.compile_shader(shader);
        if !gl.get_shader_compile_status(shader) {
            let log = gl.get_shader_info_log(shader);
            gl.delete_shader(shader);
            return Err(log);
        }
        Ok(shader)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the shaders get for one window frame.
    fn frame(host: &Arc<Mutex<PartyGlHost>>, playing_mix: bool) -> Arc<PartyUniformFrame> {
        let bands = BandFeatures {
            fast: [0.9; 4],
            slow: [0.8; 4],
            punch: [0.7; 4],
            level: 0.9,
            flux: 0.5,
            spectrum_64: vec![0.6; 64],
        };
        let stage = PartyStageState {
            bands: &bands,
            beat: &BeatClock::default(),
            generation: 1,
            playing_mix,
            fullscreen: false,
        };
        let auto = AutoAdvanceConfig {
            enabled: false,
            bars: 16,
        };
        let picture = Picture {
            shutter_blur: true,
            ..Picture::default()
        };
        prepare_frame_data(host, &stage, &mut 0, auto, picture, &mut false)
    }

    #[test]
    fn a_stopped_song_lights_nothing_and_the_clock_slows() {
        let host = Arc::new(Mutex::new(PartyGlHost::default()));
        let playing = frame(&host, true);
        assert_eq!(playing.drivers.level, 0.9);
        assert_eq!(playing.slow, [0.8; 4]);
        assert!(playing.spectrum_bytes.starts_with(&[153, 153, 153, 255]));
        let stopped = frame(&host, false);
        assert_eq!(stopped.drivers, Drivers::default());
        assert_eq!(stopped.slow, [0.0; 4]);
        assert!(
            stopped
                .spectrum_bytes
                .chunks(4)
                .all(|bin| bin == [0, 0, 0, 255])
        );

        let start = Instant::now();
        let step = |energy| {
            let mut sequencer = PartySequencer::default();
            let first = sequencer.advance_time(start, energy);
            sequencer.advance_time(start + std::time::Duration::from_millis(50), energy) - first
        };
        assert!((step(0.0) - 0.01).abs() < 1e-9);
        assert!((step(1.0) - 0.13).abs() < 1e-9);
    }

    /// The shutter's sub-frames lie evenly around the frame's moment, and
    /// the feedback's step follows the frame's length.
    #[test]
    fn the_shutter_spreads_its_sub_frames_around_the_frame() {
        let offsets: Vec<f32> = shutter_offsets(0.008).collect();
        assert_eq!(offsets.len(), SHUTTER_SAMPLES);
        assert!((offsets.iter().sum::<f32>()).abs() < 1e-7, "{offsets:?}");
        assert!((offsets[SHUTTER_SAMPLES - 1] - offsets[0] - 0.006).abs() < 1e-7);

        let host = Arc::new(Mutex::new(PartyGlHost::default()));
        let first = frame(&host, true);
        assert!(
            (first.frame_scale - 0.96).abs() < 1e-6,
            "{}",
            first.frame_scale
        );
        assert!((first.shutter - 0.008).abs() < 1e-6);
        assert!(first.beats_per_second > 0.0);
        assert_eq!(frame(&host, false).grain, 0.0);
        assert_eq!(frame(&host, false).beats_per_second, 0.0);
    }

    #[test]
    fn the_mask_texture_is_premultiplied() {
        let mut texels = [200, 100, 50, 128, 255, 255, 255, 255, 90, 90, 90, 0];
        premultiply_alpha(&mut texels);
        assert_eq!(texels, [100, 50, 25, 128, 255, 255, 255, 255, 0, 0, 0, 0]);

        let (_, _, straight) = crate::ui_icons::load_tribal_mask_rgba().unwrap();
        let (width, height, mask) = mask_texels().unwrap();
        assert_eq!(mask.len(), (width * height * 4) as usize);
        assert!(
            mask.as_chunks::<4>()
                .0
                .iter()
                .all(|texel| texel[..3].iter().all(|&c| c <= texel[3]))
        );
        let edge = straight
            .as_chunks::<4>()
            .0
            .iter()
            .position(|texel| (1..255).contains(&texel[3]) && texel[..3].iter().any(|&c| c > 8))
            .unwrap();
        assert!(mask[edge * 4..edge * 4 + 3] != straight[edge * 4..edge * 4 + 3]);
    }

    #[test]
    fn a_backdrop_that_failed_is_tried_again_in_the_next_window() {
        let host = PartyGlHost {
            failed: Some((3, "no memory".into())),
            ..PartyGlHost::default()
        };
        assert_eq!(host.failure(3), Some("no memory"));
        assert_eq!(host.failure(4), None);
    }

    #[test]
    fn a_seek_counts_as_one_bar_toward_the_next_preset() {
        let mut seq = PartySequencer::default();
        let mut preset = 0;
        let mut changed = false;
        let auto = AutoAdvanceConfig {
            enabled: true,
            bars: 8,
        };
        // Eight bars enter after the first: seven of them are seeks.
        for (step, bar_index) in [0, 100, 4, 200, 60, 300, 1, 400, 401]
            .into_iter()
            .enumerate()
        {
            assert_eq!(preset, 0, "before step {step}");
            let beat = BeatClock {
                bar_index,
                ..BeatClock::default()
            };
            seq.update_beat(&mut preset, auto, &mut changed, &beat, true);
        }
        assert_eq!(preset, 1);
        assert!(changed);
    }

    #[test]
    fn party_sequencer_crossfades_on_bar_boundary_and_wraps_all_presets() {
        let mut seq = PartySequencer::default();
        let mut opts = VisualizerOptions {
            party_auto_advance: true,
            party_auto_advance_bars: 16,
            ..VisualizerOptions::default()
        };
        let mut changed = false;

        let auto = AutoAdvanceConfig {
            enabled: opts.party_auto_advance,
            bars: opts.party_auto_advance_bars,
        };
        for bar in 0..=16 {
            let beat = BeatClock {
                bar_index: bar,
                bar_phase: 0.25,
                ..BeatClock::default()
            };
            seq.update_beat(&mut opts.party_preset, auto, &mut changed, &beat, true);
        }
        assert!(changed);
        assert_eq!(opts.party_preset, 1);
        assert_eq!(seq.outgoing, Some(0));
        assert!((seq.blend - 0.25).abs() < 1e-4);

        let mid_bar = BeatClock {
            bar_index: 16,
            bar_phase: 0.75,
            ..BeatClock::default()
        };
        seq.update_beat(&mut opts.party_preset, auto, &mut changed, &mid_bar, true);
        assert_eq!(seq.outgoing, Some(0));
        assert!((seq.blend - 0.75).abs() < 1e-4);

        let next_bar = BeatClock {
            bar_index: 17,
            bar_phase: 0.0,
            ..BeatClock::default()
        };
        seq.update_beat(&mut opts.party_preset, auto, &mut changed, &next_bar, true);
        assert_eq!(seq.outgoing, None);
        assert_eq!(seq.current, 1);
        assert!((seq.blend - 1.0).abs() < 1e-4);

        let one_bar = AutoAdvanceConfig {
            enabled: true,
            bars: 1,
        };
        for step in 0..PRESET_COUNT {
            let b = BeatClock {
                bar_index: 18 + step as u32,
                bar_phase: 0.5,
                ..BeatClock::default()
            };
            seq.update_beat(&mut opts.party_preset, one_bar, &mut changed, &b, true);
        }
        assert_eq!(seq.current, 1);
    }

    #[test]
    fn crossfade_keeps_outgoing_and_incoming_feedback_streams_independent() {
        let mut crossfade = CrossfadeFeedback::default();
        assert_eq!(crossfade.step(0, None), (FeedbackInput::Active(0), None));
        assert_eq!(crossfade.step(1, None), (FeedbackInput::Active(1), None));

        // Frame 1 of crossfade from preset 0: outgoing inherits Active(0),
        // incoming starts clean from Black.
        assert_eq!(
            crossfade.step(0, Some(0)),
            (FeedbackInput::Black, Some(FeedbackInput::Active(0)))
        );
        // Subsequent frames keep each preset on its own ping-pong pair.
        assert_eq!(
            crossfade.step(1, Some(0)),
            (FeedbackInput::Active(1), Some(FeedbackInput::Outgoing(1)))
        );
        assert_eq!(
            crossfade.step(0, Some(0)),
            (FeedbackInput::Active(0), Some(FeedbackInput::Outgoing(0)))
        );

        // Back-to-back 1-bar crossfade from preset 1 hands Active(1) to the
        // new outgoing preset and starts the next preset from Black.
        assert_eq!(
            crossfade.step(1, Some(1)),
            (FeedbackInput::Black, Some(FeedbackInput::Active(1)))
        );
        assert_eq!(
            crossfade.step(0, Some(1)),
            (FeedbackInput::Active(0), Some(FeedbackInput::Outgoing(0)))
        );

        // Crossfade finishes.
        assert_eq!(crossfade.step(1, None), (FeedbackInput::Active(1), None));
    }
}
