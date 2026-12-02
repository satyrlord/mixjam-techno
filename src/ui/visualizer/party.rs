//! OpenGL fragment-shader Party mode with ping-pong FBO feedback and auto-advance.

use super::super::{hardware, roles, theme};
use super::flash::{Drivers, FlashLimiter};
use super::shaders::{BLIT_FRAG, FULLSCREEN_VERT, PRESET_COUNT, PRESETS, preset_fragment_source};
use super::{
    VisualizerAction, draw_mode_tabs, show_toolbar_panel, toolbar_button, toolbar_divider,
    toolbar_toggle,
};
use eframe::egui::{self, Color32, Rect, Sense};
use eframe::egui_glow::{self, glow};
use eframe::glow::HasContext as _;
use mixjam_techno::application::analysis::{BandFeatures, BeatClock, VisualizerSnapshot};
use mixjam_techno::application::options::VisualizerOptions;
use std::num::NonZeroU32;
use std::sync::{Arc, Mutex};
use std::time::Instant;

const AUTO_ADVANCE_CHOICES: [u32; 3] = [8, 16, 32];

pub(in super::super) struct PartyStageState<'a> {
    pub(in super::super) snapshot: &'a VisualizerSnapshot,
    pub(in super::super) beat: &'a BeatClock,
    pub(in super::super) generation: u64,
    pub(in super::super) playing_mix: bool,
    pub(in super::super) fullscreen: bool,
}

#[derive(Default)]
pub(in super::super) struct PartyGlHost {
    sequencer: PartySequencer,
    flash_limiter: FlashLimiter,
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
    drivers: Drivers,
    slow: [f32; 4],
    active_preset: usize,
    outgoing_preset: Option<usize>,
    blend: f32,
    spectrum_bytes: Vec<u8>,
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
    let backdrop = prepare_backdrop(
        host,
        stage,
        &mut preset,
        auto_advance,
        opts.flash_limit,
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
    flash_limit: bool,
    opts_changed: &mut bool,
) -> BackdropFrame {
    let frame = prepare_frame_data(host, stage, preset, auto_advance, flash_limit, opts_changed);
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
    flash_limit: bool,
    opts_changed: &mut bool,
) -> Arc<PartyUniformFrame> {
    let now = Instant::now();
    // A stopped song lights nothing, and the snapshot holds its last sound.
    let silence = BandFeatures::default();
    let bands = if stage.playing_mix {
        &stage.snapshot.band_features
    } else {
        &silence
    };
    let raw = Drivers::of(bands);
    let mut guard = host.lock().unwrap();
    let time_sec = guard.sequencer.advance_time(now, raw.energy());
    guard.sequencer.update_beat(
        preset,
        auto_advance,
        opts_changed,
        stage.beat,
        stage.playing_mix,
    );
    let drivers = guard.flash_limiter.process(now, flash_limit, raw);
    Arc::new(PartyUniformFrame {
        generation: stage.generation,
        time: time_sec as f32,
        beat_phase: stage.beat.beat_phase,
        bar_phase: stage.beat.bar_phase,
        drivers,
        slow: bands.slow,
        active_preset: guard.sequencer.current,
        outgoing_preset: guard.sequencer.outgoing,
        blend: guard.sequencer.blend,
        spectrum_bytes: pack_spectrum_rgba(&bands.spectrum_64),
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
        draw_party_options(ui, opts, opts_changed);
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

fn draw_party_options(ui: &mut egui::Ui, opts: &mut VisualizerOptions, opts_changed: &mut bool) {
    draw_auto_advance_controls(ui, opts, opts_changed);
    if toolbar_toggle(ui, "Flash limit", &mut opts.flash_limit)
        .on_hover_text("Limit full-screen flashes to at most 3 per second.")
        .changed()
    {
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
            gl.active_texture(self.active_texture);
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

/// The programs and the textures that keep their size.
struct Scene {
    vao: glow::VertexArray,
    blit_program: glow::Program,
    presets: Vec<glow::Program>,
    spectrum_tex: glow::Texture,
    mask_tex: glow::Texture,
}

impl Scene {
    unsafe fn create(gl: &glow::Context, objects: &mut GlObjects) -> Result<Self, String> {
        unsafe {
            let vao = gl.create_vertex_array()?;
            objects.vaos.push(vao);
            let blit_program = objects.program(gl, BLIT_FRAG)?;
            let mut presets = Vec::with_capacity(PRESET_COUNT);
            for (idx, preset) in PRESETS.iter().enumerate() {
                let program = objects
                    .program(gl, &preset_fragment_source(idx))
                    .map_err(|err| format!("Preset {} compile error: {err}", preset.name))?;
                presets.push(program);
            }
            Ok(Self {
                vao,
                blit_program,
                presets,
                spectrum_tex: objects.texture(gl, [64, 1])?,
                mask_tex: objects.mask_texture(gl)?,
            })
        }
    }
}

/// What the shaders draw into, one set per window size.
struct FrameTargets {
    ping_pong: [FboTarget; 2],
    blend: FboTarget,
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
                ping_pong: [objects.target(gl, size)?, objects.target(gl, size)?],
                blend: objects.target(gl, size)?,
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

    unsafe fn draw_frame(
        &mut self,
        gl: &glow::Context,
        info: &egui::PaintCallbackInfo,
        backup: &GlStateBackup,
        frame: &PartyUniformFrame,
    ) {
        let write_idx = 1 - self.read_idx;
        let prev_tex = self.targets.ping_pong[self.read_idx].tex;
        let out_fbo = self.targets.ping_pong[write_idx].fbo;
        let out_tex = self.targets.ping_pong[write_idx].tex;
        let [width, height] = self.targets.size;

        unsafe {
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.bind_vertex_array(Some(self.scene.vao));
            gl.viewport(0, 0, width, height);

            self.render_preset_pass(gl, out_fbo, prev_tex, frame, frame.active_preset);

            let tex_a = if let Some(old_preset) = frame.outgoing_preset {
                let blend = &self.targets.blend;
                self.render_preset_pass(gl, blend.fbo, prev_tex, frame, old_preset);
                blend.tex
            } else {
                out_tex
            };
            self.blit_to_screen(gl, info, backup, tex_a, out_tex, frame);
        }
        self.read_idx = write_idx;
    }

    unsafe fn render_preset_pass(
        &self,
        gl: &glow::Context,
        target_fbo: glow::Framebuffer,
        prev_tex: glow::Texture,
        frame: &PartyUniformFrame,
        preset_idx: usize,
    ) {
        let prog = self.scene.presets[preset_idx % PRESET_COUNT];
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target_fbo));
            gl.use_program(Some(prog));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(prev_tex));
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.scene.spectrum_tex));
            gl.active_texture(glow::TEXTURE2);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.scene.mask_tex));
            bind_scene_uniforms(gl, prog, self.targets.size, frame);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
    }

    unsafe fn blit_to_screen(
        &self,
        gl: &glow::Context,
        info: &egui::PaintCallbackInfo,
        backup: &GlStateBackup,
        tex_a: glow::Texture,
        tex_b: glow::Texture,
        frame: &PartyUniformFrame,
    ) {
        let vp = info.viewport_in_pixels();
        let clip = info.clip_rect_in_pixels();
        let program = self.scene.blit_program;
        let blend = if frame.outgoing_preset.is_some() {
            frame.blend
        } else {
            1.0
        };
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
            gl.use_program(Some(program));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(tex_a));
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(tex_b));
            set_int(gl, program, "u_tex_a", 0);
            set_int(gl, program, "u_tex_b", 1);
            set_float(gl, program, "u_blend", blend);
            set_float(gl, program, "u_flash_cap", frame.drivers.flash);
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

unsafe fn bind_scene_uniforms(
    gl: &glow::Context,
    prog: glow::Program,
    size: [i32; 2],
    frame: &PartyUniformFrame,
) {
    unsafe {
        set_float(gl, prog, "u_time", frame.time);
        set_vec2(gl, prog, "u_resolution", size[0] as f32, size[1] as f32);
        set_float(gl, prog, "u_beat_phase", frame.beat_phase);
        set_float(gl, prog, "u_bar_phase", frame.bar_phase);
        set_vec4(gl, prog, "u_fast", frame.drivers.fast);
        set_vec4(gl, prog, "u_slow", frame.slow);
        set_vec4(gl, prog, "u_punch", frame.drivers.punch);
        set_float(gl, prog, "u_level", frame.drivers.level);
        set_float(gl, prog, "u_flux", frame.drivers.flux);
        set_float(gl, prog, "u_flash", frame.drivers.flash);
        set_int(gl, prog, "u_prev", 0);
        set_int(gl, prog, "u_spectrum", 1);
        set_int(gl, prog, "u_mask", 2);
    }
}

unsafe fn set_int(gl: &glow::Context, prog: glow::Program, name: &str, v: i32) {
    if let Some(loc) = unsafe { gl.get_uniform_location(prog, name) } {
        unsafe { gl.uniform_1_i32(Some(&loc), v) };
    }
}

unsafe fn set_float(gl: &glow::Context, prog: glow::Program, name: &str, v: f32) {
    if let Some(loc) = unsafe { gl.get_uniform_location(prog, name) } {
        unsafe { gl.uniform_1_f32(Some(&loc), v) };
    }
}

unsafe fn set_vec2(gl: &glow::Context, prog: glow::Program, name: &str, x: f32, y: f32) {
    if let Some(loc) = unsafe { gl.get_uniform_location(prog, name) } {
        unsafe { gl.uniform_2_f32(Some(&loc), x, y) };
    }
}

unsafe fn set_vec4(gl: &glow::Context, prog: glow::Program, name: &str, v: [f32; 4]) {
    if let Some(loc) = unsafe { gl.get_uniform_location(prog, name) } {
        unsafe { gl.uniform_4_f32(Some(&loc), v[0], v[1], v[2], v[3]) };
    }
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
        let snapshot = VisualizerSnapshot {
            band_features: BandFeatures {
                fast: [0.9; 4],
                slow: [0.8; 4],
                punch: [0.7; 4],
                level: 0.9,
                flux: 0.5,
                spectrum_64: vec![0.6; 64],
            },
            ..VisualizerSnapshot::default()
        };
        let stage = PartyStageState {
            snapshot: &snapshot,
            beat: &BeatClock::default(),
            generation: 1,
            playing_mix,
            fullscreen: false,
        };
        let auto = AutoAdvanceConfig {
            enabled: false,
            bars: 16,
        };
        prepare_frame_data(host, &stage, &mut 0, auto, false, &mut false)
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
}
