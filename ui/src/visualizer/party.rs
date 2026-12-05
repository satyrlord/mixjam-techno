//! OpenGL fragment-shader Party mode with ping-pong FBO feedback and auto-advance.

use super::super::{hardware, roles, theme};
use super::backdrop_loader::{BackdropLoader, DecodedBackdrop, Texels};
use super::drivers::Drivers;
use super::sequencer::{
    AutoAdvanceConfig, GateLight, PartySequencer, Passage, Shot, camera, gate_of, screen_gate,
    smoothstep,
};
use super::shaders::{
    BackdropFiles, COMPOSE_FRAG, FULLSCREEN_VERT, PRESET_COUNT, PRESETS, Pass, PresetKind,
    present_fragment_source, preset_fragment_source,
};
use super::{
    VisualizerAction, draw_mode_tabs, show_toolbar_panel, toolbar_button, toolbar_divider,
    toolbar_toggle,
};
use eframe::egui::{self, Color32, Rect, Sense};
use eframe::egui_glow::{self, glow};
use eframe::glow::HasContext as _;
use mixjam_techno::application::analysis::{BandFeatures, BeatClock};
use mixjam_techno::application::options::{PARTY_AUTO_ADVANCE_CHOICES, VisualizerOptions};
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

    fn preset_failure(&self, preset: usize) -> Option<String> {
        let slot = &self.gl_res.as_ref()?.scene.presets[preset % PRESET_COUNT];
        slot.failure_message()
    }

    pub(super) fn jump_preset(&mut self, preset: usize) {
        self.sequencer.jump_to(preset);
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
                egui::vec2(on_screen.half[0], on_screen.half[1]) * 2.0 * stage.height(),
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
                draw_backdrop_toolbar(ui, stage.playing_mix, opts, opts_changed, action);
            });
        });
    }

    let auto_advance = AutoAdvanceConfig {
        enabled: opts.party_auto_advance,
        sections: opts.party_auto_advance_sections,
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
    let mut guard = host.lock().unwrap();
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
        self.sequencer.update_beat(
            preset,
            auto_advance,
            opts_changed,
            stage.beat,
            stage.playing_mix,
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
            beats_per_second,
            shutter: if picture.shutter_blur {
                if timing.is_offline() {
                    dt * SHUTTER_SHARE
                } else {
                    dt.min(0.05) * SHUTTER_SHARE
                }
            } else {
                0.0
            },
            frame_blend: picture.frame_blend,
            grain: if picture.film_grain {
                GRAIN_SIGMA * picture.grain_opacity.clamp(0.0, 1.0)
            } else {
                0.0
            },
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
    egui::ComboBox::from_id_salt("visualizer-backdrop-preset")
        .selected_text(PRESETS[current].name)
        .width(166.0)
        .height(380.0)
        .show_ui(ui, |ui| {
            theme::without_hardware(|| {
                ui.spacing_mut().interact_size.y = 26.0;
                draw_preset_group(
                    ui,
                    current,
                    preset,
                    opts_changed,
                    "Gate Travel & Abstract",
                    &[0, 1, 2, 3, 4, 5, 10, 11, 12, 13],
                );
                draw_preset_group(
                    ui,
                    current,
                    preset,
                    opts_changed,
                    "Winter Realms",
                    &[6, 7, 8, 9],
                );
                draw_preset_group(
                    ui,
                    current,
                    preset,
                    opts_changed,
                    "Landscape Realms",
                    &[
                        14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30,
                    ],
                );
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
    let current = opts.party_auto_advance_cadence();
    let selected = match current {
        None => "Sections".to_string(),
        Some(bars) => format!("{bars} bars"),
    };
    egui::ComboBox::from_id_salt("visualizer-party-bars")
        .selected_text(selected)
        .width(84.0)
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
}

struct GlStateBackup {
    read_fbo: Option<glow::Framebuffer>,
    draw_fbo: Option<glow::Framebuffer>,
    program: Option<glow::Program>,
    vao: Option<glow::VertexArray>,
    viewport: [i32; 4],
    scissor_box: [i32; 4],
    scissor_enabled: bool,
    blend_enabled: bool,
    active_texture: u32,
    texture_2d_bindings: [Option<glow::Texture>; 5],
}

impl GlStateBackup {
    unsafe fn capture(gl: &glow::Context) -> Self {
        let mut viewport = [0_i32; 4];
        let mut scissor_box = [0_i32; 4];
        unsafe {
            gl.get_parameter_i32_slice(glow::VIEWPORT, &mut viewport);
            gl.get_parameter_i32_slice(glow::SCISSOR_BOX, &mut scissor_box);
            let read_fbo_id = gl.get_parameter_i32(glow::READ_FRAMEBUFFER_BINDING);
            let draw_fbo_id = gl.get_parameter_i32(glow::DRAW_FRAMEBUFFER_BINDING);
            let prog_id = gl.get_parameter_i32(glow::CURRENT_PROGRAM);
            let vao_id = gl.get_parameter_i32(glow::VERTEX_ARRAY_BINDING);
            let active_texture = gl.get_parameter_i32(glow::ACTIVE_TEXTURE) as u32;
            let mut texture_2d_bindings = [None; 5];
            for (unit, binding) in texture_2d_bindings.iter_mut().enumerate() {
                gl.active_texture(glow::TEXTURE0 + unit as u32);
                let texture_id = gl.get_parameter_i32(glow::TEXTURE_BINDING_2D);
                *binding = NonZeroU32::new(texture_id as u32).map(glow::NativeTexture);
            }
            gl.active_texture(active_texture);
            Self {
                read_fbo: NonZeroU32::new(read_fbo_id as u32).map(glow::NativeFramebuffer),
                draw_fbo: NonZeroU32::new(draw_fbo_id as u32).map(glow::NativeFramebuffer),
                program: NonZeroU32::new(prog_id as u32).map(glow::NativeProgram),
                vao: NonZeroU32::new(vao_id as u32).map(glow::NativeVertexArray),
                viewport,
                scissor_box,
                scissor_enabled: gl.is_enabled(glow::SCISSOR_TEST),
                blend_enabled: gl.is_enabled(glow::BLEND),
                active_texture,
                texture_2d_bindings,
            }
        }
    }

    unsafe fn restore(&self, gl: &glow::Context) {
        unsafe {
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, self.read_fbo);
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, self.draw_fbo);
            gl.use_program(self.program);
            gl.bind_vertex_array(self.vao);
            for (unit, binding) in self.texture_2d_bindings.iter().enumerate() {
                gl.active_texture(glow::TEXTURE0 + unit as u32);
                gl.bind_texture(glow::TEXTURE_2D, *binding);
            }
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

pub(super) struct FboTarget {
    pub(super) fbo: glow::Framebuffer,
    pub(super) tex: glow::Texture,
}

/// Allocate an `RGBA8` texture attached to a framebuffer, cleared to black.
pub(super) unsafe fn create_rgba_target(
    gl: &glow::Context,
    size: [i32; 2],
) -> Result<FboTarget, String> {
    let mut objects = GlObjects::default();
    match unsafe { objects.target(gl, size) } {
        Ok(target) => Ok(target),
        Err(err) => {
            unsafe { objects.delete(gl) };
            Err(err)
        }
    }
}

impl FboTarget {
    unsafe fn copy_to(
        &self,
        gl: &glow::Context,
        size: [i32; 2],
        target: &Self,
        target_size: [i32; 2],
    ) {
        unsafe {
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(self.fbo));
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(target.fbo));
            gl.blit_framebuffer(
                0,
                0,
                size[0],
                size[1],
                0,
                0,
                target_size[0],
                target_size[1],
                glow::COLOR_BUFFER_BIT,
                glow::LINEAR,
            );
        }
    }
}

/// Uploaded color and semantic-mask textures for a backdrop scene preset.
struct BackdropTextures {
    color: glow::Texture,
    mask: glow::Texture,
    size: [f32; 2],
}

/// Compiled scene + comp passes for one lazily initialized preset.
struct CompiledPreset {
    /// Draws the feedback frame from the last one.
    scene: SceneProgram,
    /// Grades the feedback frame for the screen; it is not fed back.
    comp: SceneProgram,
}

/// Lazily compiled programs and LRU-cached backdrop textures for one preset.
struct PresetSlot {
    compiled: Option<CompiledPreset>,
    compile_error: Option<String>,
    backdrop_files: Option<BackdropFiles>,
    backdrop: Option<BackdropTextures>,
    backdrop_error: Option<String>,
    last_used: u64,
}

impl PresetSlot {
    fn failure_message(&self) -> Option<String> {
        self.compile_error
            .clone()
            .or_else(|| self.backdrop_error.clone())
    }

    /// The backdrop files that still have to be loaded.
    fn wanted_backdrop(&self) -> Option<BackdropFiles> {
        (self.backdrop.is_none() && self.backdrop_error.is_none())
            .then_some(self.backdrop_files)
            .flatten()
    }

    fn unloaded_all() -> Vec<Self> {
        PRESETS
            .iter()
            .map(|preset| Self {
                compiled: None,
                compile_error: None,
                backdrop_files: preset.backdrop,
                backdrop: None,
                backdrop_error: None,
                last_used: 0,
            })
            .collect()
    }
}

fn compile_preset_slot(
    gl: &glow::Context,
    objects: &mut GlObjects,
    idx: usize,
    slot: &mut PresetSlot,
) {
    if slot.compiled.is_some() || slot.compile_error.is_some() {
        return;
    }
    let name = PRESETS[idx].name;
    unsafe {
        let scene = match objects.program(gl, &preset_fragment_source(idx, Pass::Scene)) {
            Ok(prog) => prog,
            Err(err) => {
                slot.compile_error = Some(format!("Preset {name} compile error: {err}"));
                return;
            }
        };
        let comp = match objects.program(gl, &preset_fragment_source(idx, Pass::Comp)) {
            Ok(prog) => prog,
            Err(err) => {
                slot.compile_error = Some(format!("Preset {name} comp compile error: {err}"));
                return;
            }
        };
        slot.compiled = Some(CompiledPreset {
            scene: SceneProgram::new(gl, scene),
            comp: SceneProgram::new(gl, comp),
        });
    }
}

/// A preset pass's program and the places of its frame uniforms, which are
/// looked up once.
struct SceneProgram {
    program: glow::Program,
    time: Option<glow::UniformLocation>,
    resolution: Option<glow::UniformLocation>,
    backdrop_size: Option<glow::UniformLocation>,
    beat_phase: Option<glow::UniformLocation>,
    bar_phase: Option<glow::UniformLocation>,
    beat_index: Option<glow::UniformLocation>,
    fast: Option<glow::UniformLocation>,
    slow: Option<glow::UniformLocation>,
    punch: Option<glow::UniformLocation>,
    level: Option<glow::UniformLocation>,
    flux: Option<glow::UniformLocation>,
    frame_scale: Option<glow::UniformLocation>,
    cam: Option<glow::UniformLocation>,
    cam_gate: Option<glow::UniformLocation>,
    far_mask: Option<glow::UniformLocation>,
    tint: Option<glow::UniformLocation>,
}

/// How one preset's backdrop is seen, and its color grade.
#[derive(Clone, Copy, Debug)]
struct ViewUniforms {
    cam: [f32; 3],
    cam_gate: [f32; 2],
    far_mask: [f32; 4],
    tint: [f32; 4],
}

impl ViewUniforms {
    fn of(
        preset: usize,
        view: [i32; 2],
        backdrop_size: [f32; 2],
        side: Side,
        tunnel_tint: [f32; 3],
    ) -> Self {
        let gate = gate_of(preset);
        let view = [view[0] as f32, view[1] as f32];
        let cam = camera(gate, view, backdrop_size, side.shot);
        let [r, g, b] = tunnel_tint;
        let graded = PRESETS[preset % PRESET_COUNT].kind == PresetKind::Gate;
        Self {
            cam: [cam.center[0], cam.center[1], cam.zoom],
            cam_gate: gate.map_or([0.5, 0.5], |gate| gate.uv),
            far_mask: gate.map_or([0.0; 4], |gate| gate.far),
            tint: [r, g, b, if graded { 1.0 } else { 0.0 }],
        }
    }
}

impl SceneProgram {
    unsafe fn new(gl: &glow::Context, program: glow::Program) -> Self {
        unsafe {
            set_samplers(
                gl,
                program,
                &[
                    ("u_prev", 0),
                    ("u_spectrum", 1),
                    ("u_mask", 2),
                    ("u_backdrop", 3),
                    ("u_scene_mask", 4),
                ],
            );
            let at = |name| gl.get_uniform_location(program, name);
            Self {
                program,
                time: at("u_time"),
                resolution: at("u_resolution"),
                backdrop_size: at("u_backdrop_size"),
                beat_phase: at("u_beat_phase"),
                bar_phase: at("u_bar_phase"),
                beat_index: at("u_beat_index"),
                fast: at("u_fast"),
                slow: at("u_slow"),
                punch: at("u_punch"),
                level: at("u_level"),
                flux: at("u_flux"),
                frame_scale: at("u_frame_scale"),
                cam: at("u_cam"),
                cam_gate: at("u_cam_gate"),
                far_mask: at("u_far_mask"),
                tint: at("u_tint"),
            }
        }
    }

    /// Set the frame's uniforms for the moment `offset` seconds from the
    /// frame's own, which a shutter's sub-frame shows.
    unsafe fn bind(
        &self,
        gl: &glow::Context,
        size: [i32; 2],
        backdrop_size: [f32; 2],
        view: &ViewUniforms,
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
            gl.uniform_2_f32(
                self.backdrop_size.as_ref(),
                backdrop_size[0],
                backdrop_size[1],
            );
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
            gl.uniform_3_f32(self.cam.as_ref(), view.cam[0], view.cam[1], view.cam[2]);
            gl.uniform_2_f32(self.cam_gate.as_ref(), view.cam_gate[0], view.cam_gate[1]);
            v4(&self.far_mask, view.far_mask);
            v4(&self.tint, view.tint);
        }
    }
}

/// The places of one side's gate uniforms.
struct GateLocations {
    center: Option<glow::UniformLocation>,
    half: Option<glow::UniformLocation>,
    round: Option<glow::UniformLocation>,
    color: Option<glow::UniformLocation>,
    state: Option<glow::UniformLocation>,
}

impl GateLocations {
    unsafe fn new(gl: &glow::Context, program: glow::Program, side: &str) -> Self {
        let at = |part: &str| unsafe {
            gl.get_uniform_location(program, &format!("u_gate_{side}{part}"))
        };
        Self {
            center: at("_center"),
            half: at("_half"),
            round: at("_round"),
            color: at("_col"),
            state: at(""),
        }
    }

    unsafe fn bind(&self, gl: &glow::Context, gate: &GateUniforms) {
        let [r, g, b] = gate.color;
        let [x, y, z, w] = gate.state;
        unsafe {
            gl.uniform_2_f32(self.center.as_ref(), gate.center[0], gate.center[1]);
            gl.uniform_2_f32(self.half.as_ref(), gate.half[0], gate.half[1]);
            gl.uniform_2_f32(self.round.as_ref(), gate.round[0], gate.round[1]);
            gl.uniform_3_f32(self.color.as_ref(), r, g, b);
            gl.uniform_4_f32(self.state.as_ref(), x, y, z, w);
        }
    }
}

/// One side's gate for the compose pass; a zero `half` is no gate.
#[derive(Clone, Copy, Debug, PartialEq)]
struct GateUniforms {
    center: [f32; 2],
    half: [f32; 2],
    round: [f32; 2],
    color: [f32; 3],
    /// Portal light, beats since ignition, shimmer and radial blur.
    state: [f32; 4],
}

impl GateUniforms {
    fn of(
        preset: Option<usize>,
        view: [i32; 2],
        backdrop_size: [f32; 2],
        side: Side,
        frame: &PartyUniformFrame,
    ) -> Self {
        let none = Self {
            center: [0.5, 0.5],
            half: [0.0, 0.0],
            round: [1.0, 1.0],
            color: [0.25, 0.78, 1.0],
            state: [0.0, -1.0, 0.0, 0.0],
        };
        let Some(preset) = preset else {
            return none;
        };
        let Some(gate) = gate_of(preset) else {
            return none;
        };
        let view = [view[0] as f32, view[1] as f32];
        let cam = camera(Some(gate), view, backdrop_size, side.shot);
        let on_screen = screen_gate(gate, cam, view, backdrop_size);
        let blur = (cam.zoom_rate * frame.shutter).clamp(0.0, MAX_ZOOM_BLUR);
        Self {
            center: on_screen.center,
            half: on_screen.half,
            round: gate.round,
            color: gate_color(preset, frame.time),
            state: [
                side.light.lit,
                side.light.burst_age,
                side.light.shimmer,
                blur,
            ],
        }
    }
}

/// The passage between presets and the frame-blending pass.
struct ComposeProgram {
    program: glow::Program,
    blend: Option<glow::UniformLocation>,
    history_weight: Option<glow::UniformLocation>,
    time: Option<glow::UniformLocation>,
    aspect: Option<glow::UniformLocation>,
    passage: Option<glow::UniformLocation>,
    gate_a: GateLocations,
    gate_b: GateLocations,
}

impl ComposeProgram {
    unsafe fn new(gl: &glow::Context, program: glow::Program) -> Self {
        unsafe {
            set_samplers(
                gl,
                program,
                &[("u_tex_a", 0), ("u_tex_b", 1), ("u_history", 2)],
            );
            let at = |name| gl.get_uniform_location(program, name);
            Self {
                program,
                blend: at("u_blend"),
                history_weight: at("u_history_weight"),
                time: at("u_time"),
                aspect: at("u_aspect"),
                passage: at("u_passage"),
                gate_a: GateLocations::new(gl, program, "a"),
                gate_b: GateLocations::new(gl, program, "b"),
            }
        }
    }
}

/// The pass that puts the picture on the screen, with the grain.
struct PresentProgram {
    program: glow::Program,
    grain: Option<glow::UniformLocation>,
    grain_px: Option<glow::UniformLocation>,
    fade: Option<glow::UniformLocation>,
    seed: Option<glow::UniformLocation>,
    flip_y: Option<glow::UniformLocation>,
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
                fade: at("u_fade"),
                seed: at("u_seed"),
                flip_y: at("u_flip_y"),
            }
        }
    }
}

struct PresentTarget {
    draw_fbo: Option<glow::Framebuffer>,
    viewport: [i32; 4],
    scissor: Option<[i32; 4]>,
    flip_y: bool,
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
    presets: Vec<PresetSlot>,
    spectrum_tex: glow::Texture,
    mask_tex: glow::Texture,
    black_tex: glow::Texture,
    loader: BackdropLoader,
}

impl Scene {
    unsafe fn create(gl: &glow::Context, objects: &mut GlObjects) -> Result<Self, String> {
        unsafe {
            let vao = gl.create_vertex_array()?;
            objects.vaos.push(vao);
            let compose = ComposeProgram::new(gl, objects.program(gl, COMPOSE_FRAG)?);
            let present = PresentProgram::new(gl, objects.program(gl, &present_fragment_source())?);
            let presets = PresetSlot::unloaded_all();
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
                loader: BackdropLoader::default(),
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
    snapshot_id: Option<u64>,
}

impl CrossfadeFeedback {
    fn step(
        &mut self,
        read_idx: usize,
        outgoing_preset: Option<usize>,
        outgoing_snapshot_id: Option<u64>,
    ) -> (FeedbackInput, Option<FeedbackInput>, bool) {
        if let Some(snapshot_id) = outgoing_snapshot_id {
            let capture = self.snapshot_id != Some(snapshot_id);
            self.snapshot_id = Some(snapshot_id);
            self.last_outgoing = None;
            return (
                if capture {
                    FeedbackInput::Black
                } else {
                    FeedbackInput::Active(read_idx)
                },
                None,
                capture,
            );
        }
        self.snapshot_id = None;
        match outgoing_preset {
            None => {
                self.last_outgoing = None;
                (FeedbackInput::Active(read_idx), None, false)
            }
            Some(old) if self.last_outgoing != Some(old) => {
                self.last_outgoing = Some(old);
                (
                    FeedbackInput::Black,
                    Some(FeedbackInput::Active(read_idx)),
                    false,
                )
            }
            Some(_) => (
                FeedbackInput::Active(read_idx),
                Some(FeedbackInput::Outgoing(read_idx)),
                false,
            ),
        }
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
    use_counter: u64,
    /// Whether the last composed frame is a picture, which frame blending
    /// can keep; new targets hold black.
    history: bool,
}

impl PartyGlHost {
    fn ensure_resources(&mut self, gl: &glow::Context, generation: u64, size: [i32; 2]) {
        if self
            .gl_res
            .as_ref()
            .is_some_and(|r| r.generation != generation)
        {
            self.destroy(gl);
        }
        if self.gl_res.is_none() {
            match unsafe { PartyGlResources::init(gl, generation, size) } {
                Ok(res) => self.gl_res = Some(res),
                Err(err) => self.failed = Some((generation, err)),
            }
        }
    }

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
        unsafe { gl.active_texture(glow::TEXTURE0) };
        self.ensure_resources(gl, frame.generation, size);
        if let Some(res) = self.gl_res.as_mut() {
            let clip = info.clip_rect_in_pixels();
            let target = PresentTarget {
                draw_fbo: backup.draw_fbo,
                viewport: [vp.left_px, vp.from_bottom_px, vp.width_px, vp.height_px],
                scissor: Some([
                    clip.left_px,
                    clip.from_bottom_px,
                    clip.width_px,
                    clip.height_px,
                ]),
                flip_y: false,
            };
            unsafe {
                res.ensure_size(gl, size);
                res.upload_spectrum(gl, &frame.spectrum_bytes);
                res.draw_frame(gl, target, frame);
            }
        }
        unsafe { backup.restore(gl) };
    }

    /// Render one Party frame directly into an offscreen `RGBA8` framebuffer,
    /// vertically flipped so `glReadPixels` yields top-down rows for video encoding.
    pub(super) fn render_offscreen(
        &mut self,
        gl: &glow::Context,
        size: [i32; 2],
        frame: &PartyUniformFrame,
        output_fbo: glow::Framebuffer,
    ) -> Result<(), String> {
        if let Some(err) = self.failure(frame.generation) {
            return Err(err.to_owned());
        }
        let backup = unsafe { GlStateBackup::capture(gl) };
        unsafe { gl.active_texture(glow::TEXTURE0) };
        self.ensure_resources(gl, frame.generation, size);
        if let Some(res) = self.gl_res.as_mut() {
            let target = PresentTarget {
                draw_fbo: Some(output_fbo),
                viewport: [0, 0, size[0], size[1]],
                scissor: None,
                flip_y: true,
            };
            unsafe {
                res.ensure_size(gl, size);
                res.upload_spectrum(gl, &frame.spectrum_bytes);
                res.draw_frame(gl, target, frame);
            }
        }
        unsafe { backup.restore(gl) };
        if let Some(err) = self.failure(frame.generation) {
            return Err(err.to_owned());
        }
        if let Some(err) = self.preset_failure(frame.active_preset) {
            return Err(err);
        }
        if let Some(err) = frame
            .outgoing_preset
            .and_then(|preset| self.preset_failure(preset))
        {
            return Err(err);
        }
        Ok(())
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
                    use_counter: 0,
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
                if self.history {
                    self.targets.composed[self.read_idx].copy_to(
                        gl,
                        self.targets.size,
                        &targets.composed[self.read_idx],
                        size,
                    );
                }
                if self.crossfade.snapshot_id.is_some() {
                    self.targets.display[1].copy_to(
                        gl,
                        self.targets.size,
                        &targets.display[1],
                        size,
                    );
                }
                std::mem::replace(&mut self.target_objects, objects).delete(gl);
                self.targets = targets;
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
        target: PresentTarget,
        frame: &PartyUniformFrame,
    ) {
        self.load_presets(gl, frame);
        let write_idx = 1 - self.read_idx;
        let (active_in, outgoing_in, capture_snapshot) = self.crossfade.step(
            self.read_idx,
            frame.outgoing_preset,
            frame.outgoing_snapshot_id,
        );
        let outgoing_prev = outgoing_in.map(|input| self.feedback_texture(input));
        let targets = &self.targets;
        let [width, height] = targets.size;

        unsafe {
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.bind_vertex_array(Some(self.scene.vao));
            gl.viewport(0, 0, width, height);

            if capture_snapshot {
                targets.composed[self.read_idx].copy_to(
                    gl,
                    targets.size,
                    &targets.display[1],
                    targets.size,
                );
            }

            // The outgoing preset first: the incoming one may start from it.
            let mut outgoing_tex = None;
            if frame.outgoing_snapshot_id.is_some() {
                outgoing_tex = Some(targets.display[1].tex);
            } else if let (Some(old_preset), Some(old_prev)) =
                (frame.outgoing_preset, outgoing_prev)
            {
                let layer = Layer {
                    preset: old_preset,
                    side: frame.side_a,
                    feedback: old_prev,
                };
                let outgoing = &targets.display[1];
                self.render_preset(gl, &targets.outgoing[write_idx], outgoing, &layer, frame);
                outgoing_tex = Some(outgoing.tex);
            }

            // A tunnel that the camera enters starts its trails from the
            // landscape it left, not from black.
            let active_prev = match (active_in, frame.passage, outgoing_tex) {
                (FeedbackInput::Black, Passage::IntoGate, Some(left)) => left,
                _ => self.feedback_texture(active_in),
            };
            let layer = Layer {
                preset: frame.active_preset,
                side: frame.side_b,
                feedback: active_prev,
            };
            let active = &targets.display[0];
            self.render_preset(gl, &targets.ping_pong[write_idx], active, &layer, frame);

            let tex_a = outgoing_tex.unwrap_or(active.tex);
            let composed = self.compose(gl, tex_a, active.tex, write_idx, frame);
            self.present(gl, target, composed, frame);
        }
        self.read_idx = write_idx;
        self.history = true;
    }

    /// Load what this frame shows, and the next landscape ahead of its swap.
    fn load_presets(&mut self, gl: &glow::Context, frame: &PartyUniformFrame) {
        let shown = [
            Some(frame.active_preset),
            frame.outgoing_preset,
            frame.upcoming,
        ];
        self.ensure_preset_ready(gl, frame.active_preset, &shown);
        if let Some(outgoing) = frame.outgoing_preset {
            self.ensure_preset_ready(gl, outgoing, &shown);
        } else if let Some(upcoming) = frame.upcoming {
            self.load_ahead(gl, upcoming, &shown);
        }
    }

    fn ensure_preset_ready(
        &mut self,
        gl: &glow::Context,
        preset_idx: usize,
        keep: &[Option<usize>],
    ) {
        let idx = preset_idx % PRESET_COUNT;
        self.use_counter = self.use_counter.wrapping_add(1);
        let tick = self.use_counter;
        let slot = &mut self.scene.presets[idx];
        slot.last_used = tick;
        compile_preset_slot(gl, &mut self.scene_objects, idx, slot);
        if let Some(files) = slot.wanted_backdrop() {
            let decoded = self.scene.loader.wait(files);
            self.upload_backdrop(gl, idx, decoded, keep);
        }
    }

    /// Compile the next preset and decode its backdrop before its swap, and
    /// upload the backdrop once its thread has it.
    fn load_ahead(&mut self, gl: &glow::Context, preset_idx: usize, keep: &[Option<usize>]) {
        let idx = preset_idx % PRESET_COUNT;
        let slot = &mut self.scene.presets[idx];
        compile_preset_slot(gl, &mut self.scene_objects, idx, slot);
        let Some(files) = slot.wanted_backdrop() else {
            return;
        };
        match self.scene.loader.ready(files) {
            Some(decoded) => self.upload_backdrop(gl, idx, decoded, keep),
            None => self.scene.loader.request(files),
        }
    }

    fn upload_backdrop(
        &mut self,
        gl: &glow::Context,
        idx: usize,
        decoded: Result<DecodedBackdrop, String>,
        keep: &[Option<usize>],
    ) {
        let decoded = decoded.map_err(|error| {
            format!("{error}\nRestore the PNGs in assets/visualizer, then reopen Visualizer.")
        });
        let uploaded = decoded.and_then(|decoded| {
            self.evict_lru_backdrop_if_needed(gl, keep);
            let (objects, backdrop) =
                unsafe { create_all(gl, |objects| objects.backdrop_textures(gl, &decoded))? };
            self.scene_objects.textures.extend(objects.textures);
            Ok(backdrop)
        });
        self.use_counter = self.use_counter.wrapping_add(1);
        let slot = &mut self.scene.presets[idx];
        slot.last_used = self.use_counter;
        match uploaded {
            Ok(backdrop) => slot.backdrop = Some(backdrop),
            Err(error) => {
                slot.backdrop_error = Some(format!(
                    "Preset {} backdrop unavailable: {error}",
                    PRESETS[idx].name
                ));
            }
        }
    }

    fn oldest_evictable_backdrop(slots: &[PresetSlot], keep: &[Option<usize>]) -> Option<usize> {
        let mut resident = 0usize;
        let mut oldest: Option<(u64, usize)> = None;
        for (idx, slot) in slots.iter().enumerate() {
            if slot.backdrop.is_none() {
                continue;
            }
            resident += 1;
            if keep.contains(&Some(idx)) {
                continue;
            }
            if oldest.is_none_or(|(best_used, _)| slot.last_used < best_used) {
                oldest = Some((slot.last_used, idx));
            }
        }
        (resident >= MAX_RESIDENT_BACKDROPS)
            .then_some(oldest.map(|(_, idx)| idx))
            .flatten()
    }

    fn evict_lru_backdrop_if_needed(&mut self, gl: &glow::Context, keep: &[Option<usize>]) {
        let Some(victim_idx) = Self::oldest_evictable_backdrop(&self.scene.presets, keep) else {
            return;
        };
        if let Some(tex) = self.scene.presets[victim_idx].backdrop.take() {
            unsafe {
                self.scene_objects.delete_texture(gl, tex.color);
                self.scene_objects.delete_texture(gl, tex.mask);
            }
        }
    }

    /// Draw a preset's scene from the last frame into `scene_target`, and
    /// its comp of that scene into `display`. With shutter blur, the scene's
    /// sub-frames are summed in the float target.
    unsafe fn render_preset(
        &self,
        gl: &glow::Context,
        scene_target: &FboTarget,
        display: &FboTarget,
        layer: &Layer,
        frame: &PartyUniformFrame,
    ) {
        let &Layer {
            preset: preset_idx,
            side,
            feedback: prev_tex,
        } = layer;
        let slot = &self.scene.presets[preset_idx % PRESET_COUNT];
        let Some(programs) = &slot.compiled else {
            unsafe {
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(display.fbo));
                gl.clear_color(0.0, 0.0, 0.0, 1.0);
                gl.clear(glow::COLOR_BUFFER_BIT);
            }
            return;
        };
        let size = self.targets.size;
        let (backdrop_tex, scene_mask_tex, backdrop_size) = match &slot.backdrop {
            Some(b) => (b.color, b.mask, b.size),
            None => (self.scene.black_tex, self.scene.black_tex, [1.0, 1.0]),
        };
        let view = ViewUniforms::of(preset_idx, size, backdrop_size, side, frame.tunnel_tint);
        unsafe {
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.scene.spectrum_tex));
            gl.active_texture(glow::TEXTURE2);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.scene.mask_tex));
            gl.active_texture(glow::TEXTURE3);
            gl.bind_texture(glow::TEXTURE_2D, Some(backdrop_tex));
            gl.active_texture(glow::TEXTURE4);
            gl.bind_texture(glow::TEXTURE_2D, Some(scene_mask_tex));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(prev_tex));

            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(scene_target.fbo));
            gl.use_program(Some(programs.scene.program));
            if frame.shutter <= 0.0 {
                let scene = &programs.scene;
                scene.bind(gl, size, backdrop_size, &view, frame, 0.0);
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
            } else {
                gl.clear_color(0.0, 0.0, 0.0, 0.0);
                gl.clear(glow::COLOR_BUFFER_BIT);
                gl.enable(glow::BLEND);
                gl.blend_equation(glow::FUNC_ADD);
                gl.blend_func(glow::CONSTANT_ALPHA, glow::ONE);
                gl.blend_color(0.0, 0.0, 0.0, 1.0 / SHUTTER_SAMPLES as f32);
                for offset in shutter_offsets(frame.shutter) {
                    let scene = &programs.scene;
                    scene.bind(gl, size, backdrop_size, &view, frame, offset);
                    gl.draw_arrays(glow::TRIANGLES, 0, 3);
                }
                gl.disable(glow::BLEND);
            }

            // The comp and the next frame's scene blur with the mipmaps.
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(display.fbo));
            gl.bind_texture(glow::TEXTURE_2D, Some(scene_target.tex));
            gl.generate_mipmap(glow::TEXTURE_2D);
            gl.use_program(Some(programs.comp.program));
            programs
                .comp
                .bind(gl, size, backdrop_size, &view, frame, 0.0);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
    }

    fn gate_uniforms(
        &self,
        preset: Option<usize>,
        side: Side,
        frame: &PartyUniformFrame,
    ) -> GateUniforms {
        let backdrop_size = preset
            .and_then(|idx| self.scene.presets[idx % PRESET_COUNT].backdrop.as_ref())
            .map_or(BACKDROP_SIZE, |backdrop| backdrop.size);
        GateUniforms::of(preset, self.targets.size, backdrop_size, side, frame)
    }

    /// Join the presets and blend in the last composed frame. Returns the
    /// composed frame.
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
        // A snapshot is a finished picture: its gate has no place any more.
        let outgoing_for_gate = (frame.outgoing_snapshot_id.is_none())
            .then_some(frame.outgoing_preset)
            .flatten();
        let gate_a = self.gate_uniforms(outgoing_for_gate, frame.side_a, frame);
        let gate_b = self.gate_uniforms(Some(frame.active_preset), frame.side_b, frame);
        let passage = match frame.passage {
            Passage::Morph => 0,
            Passage::IntoGate => 1,
            Passage::OutOfTunnel => 2,
        };
        let aspect = self.targets.size[0].max(1) as f32 / self.targets.size[1].max(1) as f32;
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
            gl.uniform_1_f32(compose.time.as_ref(), frame.time);
            gl.uniform_1_f32(compose.aspect.as_ref(), aspect);
            gl.uniform_1_i32(compose.passage.as_ref(), passage);
            compose.gate_a.bind(gl, &gate_a);
            compose.gate_b.bind(gl, &gate_b);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
        target.tex
    }

    unsafe fn present(
        &self,
        gl: &glow::Context,
        target: PresentTarget,
        image: glow::Texture,
        frame: &PartyUniformFrame,
    ) {
        let present = &self.scene.present;
        // A grain of one pixel at 1080 lines keeps its size on larger screens.
        let grain_px = (target.viewport[3] as f32 / 1080.0).round().max(1.0);
        unsafe {
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, target.draw_fbo);
            gl.viewport(
                target.viewport[0],
                target.viewport[1],
                target.viewport[2],
                target.viewport[3],
            );
            if let Some(clip) = target.scissor {
                gl.enable(glow::SCISSOR_TEST);
                gl.scissor(clip[0], clip[1], clip[2], clip[3]);
            } else {
                gl.disable(glow::SCISSOR_TEST);
            }
            gl.use_program(Some(present.program));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(image));
            gl.uniform_1_f32(present.grain.as_ref(), frame.grain);
            gl.uniform_1_f32(present.grain_px.as_ref(), grain_px);
            gl.uniform_1_f32(present.fade.as_ref(), frame.fade);
            gl.uniform_1_u32(present.seed.as_ref(), frame.seed);
            gl.uniform_1_i32(present.flip_y.as_ref(), i32::from(target.flip_y));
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

    unsafe fn backdrop_textures(
        &mut self,
        gl: &glow::Context,
        decoded: &DecodedBackdrop,
    ) -> Result<BackdropTextures, String> {
        let DecodedBackdrop { color, mask } = decoded;
        let size_of = |texels: &Texels| [texels.width as i32, texels.height as i32];
        unsafe {
            // GL reports storage and mipmap failures through its error flag.
            // Discard earlier errors before checking this upload.
            while gl.get_error() != glow::NO_ERROR {}
            let color_tex = self.texture_with_data(
                gl,
                size_of(color),
                glow::LINEAR_MIPMAP_LINEAR,
                Some(&color.rgba),
            )?;
            gl.generate_mipmap(glow::TEXTURE_2D);
            let mask = self.texture_with_data(gl, size_of(mask), glow::LINEAR, Some(&mask.rgba))?;
            let error = gl.get_error();
            if error != glow::NO_ERROR {
                return Err(format!("OpenGL texture upload failed ({error:#06x})."));
            }
            Ok(BackdropTextures {
                color: color_tex,
                mask,
                size: [color.width as f32, color.height as f32],
            })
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

    unsafe fn delete_texture(&mut self, gl: &glow::Context, target: glow::Texture) {
        if let Some(pos) = self.textures.iter().position(|&tex| tex == target) {
            self.textures.swap_remove(pos);
        }
        unsafe { gl.delete_texture(target) };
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
            sections: false,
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
    fn offline_feedback_and_shutter_keep_low_frame_rate_step() {
        let bands = BandFeatures::default();
        let beat = BeatClock::default();
        let stage = PartyStageState {
            bands: &bands,
            beat: &beat,
            generation: 1,
            playing_mix: true,
            fullscreen: true,
        };
        let mut host = PartyGlHost::default();
        let frame = host.prepare_offline_frame(
            &stage,
            &mut 0,
            AutoAdvanceConfig {
                enabled: false,
                sections: false,
                bars: 16,
            },
            Picture {
                shutter_blur: true,
                ..Picture::default()
            },
            0.1,
        );

        assert!((frame.frame_scale - 6.0).abs() < 1e-6);
        assert!((frame.shutter - 0.05).abs() < 1e-6);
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
    fn backdrop_cache_makes_room_before_upload_and_keeps_protected_slots() {
        let mut slots = PresetSlot::unloaded_all();
        let tex = glow::NativeTexture(NonZeroU32::new(1).unwrap());
        for (idx, slot) in slots.iter_mut().take(MAX_RESIDENT_BACKDROPS).enumerate() {
            slot.backdrop = Some(BackdropTextures {
                color: tex,
                mask: tex,
                size: BACKDROP_SIZE,
            });
            slot.last_used = idx as u64;
        }
        let keep = [Some(0), Some(1), Some(MAX_RESIDENT_BACKDROPS)];
        assert_eq!(
            PartyGlResources::oldest_evictable_backdrop(&slots, &keep),
            Some(2)
        );
        slots[2].backdrop = None;
        assert_eq!(
            PartyGlResources::oldest_evictable_backdrop(&slots, &keep),
            None
        );
    }

    #[test]
    fn long_backdrop_errors_wrap_inside_a_600px_stage() {
        let context = egui::Context::default();
        let stage = Rect::from_min_size(egui::pos2(20.0, 40.0), egui::vec2(600.0, 300.0));
        let output = context.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                paint_stage_message(
                    ui,
                    stage,
                    format!("Missing asset {}.png", "long-path".repeat(25)),
                );
            });
        });
        let text = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(text) => Some(text),
                _ => None,
            })
            .unwrap();
        let bounds = text.galley.rect.translate(text.pos.to_vec2());
        assert!(stage.contains_rect(bounds));
        assert!(bounds.center().distance(stage.center()) < 1.0);
        assert!(text.galley.rows.len() > 1);
    }

    #[test]
    fn crossfade_keeps_outgoing_and_incoming_feedback_streams_independent() {
        let mut crossfade = CrossfadeFeedback::default();
        assert_eq!(
            crossfade.step(0, None, None),
            (FeedbackInput::Active(0), None, false)
        );
        assert_eq!(
            crossfade.step(1, None, None),
            (FeedbackInput::Active(1), None, false)
        );

        // Frame 1 of crossfade from preset 0: outgoing inherits Active(0),
        // incoming starts clean from Black.
        assert_eq!(
            crossfade.step(0, Some(0), None),
            (FeedbackInput::Black, Some(FeedbackInput::Active(0)), false)
        );
        // Subsequent frames keep each preset on its own ping-pong pair.
        assert_eq!(
            crossfade.step(1, Some(0), None),
            (
                FeedbackInput::Active(1),
                Some(FeedbackInput::Outgoing(1)),
                false
            )
        );
        assert_eq!(
            crossfade.step(0, Some(0), None),
            (
                FeedbackInput::Active(0),
                Some(FeedbackInput::Outgoing(0)),
                false
            )
        );

        // Back-to-back 1-bar crossfade from preset 1 hands Active(1) to the
        // new outgoing preset and starts the next preset from Black.
        assert_eq!(
            crossfade.step(1, Some(1), None),
            (FeedbackInput::Black, Some(FeedbackInput::Active(1)), false)
        );
        assert_eq!(
            crossfade.step(0, Some(1), None),
            (
                FeedbackInput::Active(0),
                Some(FeedbackInput::Outgoing(0)),
                false
            )
        );

        // Crossfade finishes.
        assert_eq!(
            crossfade.step(1, None, None),
            (FeedbackInput::Active(1), None, false)
        );

        // Each interrupted morph captures the currently composed image once,
        // and starts the next preset's feedback from black.
        assert_eq!(
            crossfade.step(0, Some(1), Some(1)),
            (FeedbackInput::Black, None, true)
        );
        assert_eq!(
            crossfade.step(1, Some(1), Some(1)),
            (FeedbackInput::Active(1), None, false)
        );
        assert_eq!(
            crossfade.step(0, Some(2), Some(2)),
            (FeedbackInput::Black, None, true)
        );
    }

    #[test]
    fn the_stage_gate_follows_the_camera_and_dims_for_a_passage() {
        let host = Arc::new(Mutex::new(PartyGlHost::default()));
        let mut still = (*frame(&host, false)).clone();
        still.active_preset = 14;
        still.outgoing_preset = None;
        let stage = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1376.0, 768.0));
        let rest = still.stage_gate(stage, |_| BACKDROP_SIZE);
        assert_eq!(rest.dim, 0.0);
        let opening = rest.opening.unwrap();
        // Citadel's gate: right of the centre and below it.
        assert!(opening.center().distance(egui::pos2(858.9, 534.9)) < 1.0);
        assert!(opening.height() > opening.width());

        still.side_b.shot.push = 1.0;
        let pushed = still.stage_gate(stage, |_| BACKDROP_SIZE);
        assert_eq!(pushed.dim, 1.0);
        assert!(pushed.opening.unwrap().height() > stage.height() * 0.6);

        still.active_preset = 10;
        assert_eq!(still.stage_gate(stage, |_| BACKDROP_SIZE).opening, None);

        still.outgoing_preset = Some(14);
        still.side_a = still.side_b;
        still.passage = Passage::IntoGate;
        let from_gate = still.stage_gate(stage, |preset| {
            assert_eq!(preset, 14);
            BACKDROP_SIZE
        });
        assert_eq!(from_gate, pushed);
    }

    #[test]
    fn the_stage_reports_the_cause_of_a_preset_failure() {
        let mut slots = PresetSlot::unloaded_all();
        let slot = &mut slots[14];
        assert_eq!(slot.failure_message(), None);
        slot.backdrop_error = Some("OpenGL texture upload failed (0x0501).".into());
        assert_eq!(slot.failure_message(), slot.backdrop_error);
        slot.compile_error = Some("Citadel shader failed to compile".into());
        assert_eq!(
            slot.failure_message().as_deref(),
            Some("Citadel shader failed to compile")
        );
    }

    #[test]
    fn a_prismatic_gate_turns_its_hue_and_the_others_keep_theirs() {
        assert_eq!(gate_color(14, 3.0), gate_of(14).unwrap().color);
        let aurora_canyon = gate_of(17).unwrap();
        assert!(aurora_canyon.hue_drift > 0.0);
        let later = gate_color(17, std::f32::consts::TAU / 3.0 / aurora_canyon.hue_drift);
        // A third of a turn moves each channel to the next one.
        for i in 0..3 {
            assert!(
                (later[(i + 1) % 3] - aurora_canyon.color[i]).abs() < 1e-3,
                "{later:?}"
            );
        }
    }
}
