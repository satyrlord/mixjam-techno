use super::gl_objects::{GlObjects, create_all};
use super::*;

pub(super) struct GlStateBackup {
    pub(super) read_fbo: Option<glow::Framebuffer>,
    pub(super) draw_fbo: Option<glow::Framebuffer>,
    pub(super) program: Option<glow::Program>,
    pub(super) vao: Option<glow::VertexArray>,
    pub(super) viewport: [i32; 4],
    pub(super) scissor_box: [i32; 4],
    pub(super) scissor_enabled: bool,
    pub(super) blend_enabled: bool,
    pub(super) blend_eq_rgb: u32,
    pub(super) blend_eq_alpha: u32,
    pub(super) blend_src_rgb: u32,
    pub(super) blend_dst_rgb: u32,
    pub(super) blend_src_alpha: u32,
    pub(super) blend_dst_alpha: u32,
    pub(super) blend_color: [f32; 4],
    pub(super) active_texture: u32,
    pub(super) texture_2d_bindings: [Option<glow::Texture>; 6],
    pub(super) texture_3d_binding: Option<glow::Texture>,
}

impl GlStateBackup {
    pub(super) unsafe fn capture(gl: &glow::Context) -> Self {
        let mut viewport = [0_i32; 4];
        let mut scissor_box = [0_i32; 4];
        let mut blend_color = [0.0; 4];
        // SAFETY: Caller guarantees an active GL 3.3 context; output slices match the 4-element
        // GL queries.
        unsafe {
            gl.get_parameter_i32_slice(glow::VIEWPORT, &mut viewport);
            gl.get_parameter_i32_slice(glow::SCISSOR_BOX, &mut scissor_box);
            gl.get_parameter_f32_slice(glow::BLEND_COLOR, &mut blend_color);
            let read_fbo_id = gl.get_parameter_i32(glow::READ_FRAMEBUFFER_BINDING);
            let draw_fbo_id = gl.get_parameter_i32(glow::DRAW_FRAMEBUFFER_BINDING);
            let prog_id = gl.get_parameter_i32(glow::CURRENT_PROGRAM);
            let vao_id = gl.get_parameter_i32(glow::VERTEX_ARRAY_BINDING);
            let active_texture = gl.get_parameter_i32(glow::ACTIVE_TEXTURE) as u32;
            let blend_eq_rgb = gl.get_parameter_i32(glow::BLEND_EQUATION_RGB) as u32;
            let blend_eq_alpha = gl.get_parameter_i32(glow::BLEND_EQUATION_ALPHA) as u32;
            let blend_src_rgb = gl.get_parameter_i32(glow::BLEND_SRC_RGB) as u32;
            let blend_dst_rgb = gl.get_parameter_i32(glow::BLEND_DST_RGB) as u32;
            let blend_src_alpha = gl.get_parameter_i32(glow::BLEND_SRC_ALPHA) as u32;
            let blend_dst_alpha = gl.get_parameter_i32(glow::BLEND_DST_ALPHA) as u32;
            let mut texture_2d_bindings = [None; 6];
            for (unit, binding) in texture_2d_bindings.iter_mut().enumerate() {
                gl.active_texture(glow::TEXTURE0 + unit as u32);
                let texture_id = gl.get_parameter_i32(glow::TEXTURE_BINDING_2D);
                *binding = NonZeroU32::new(texture_id as u32).map(glow::NativeTexture);
            }
            gl.active_texture(glow::TEXTURE6);
            let texture_3d_id = gl.get_parameter_i32(glow::TEXTURE_BINDING_3D);
            let texture_3d_binding = NonZeroU32::new(texture_3d_id as u32).map(glow::NativeTexture);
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
                blend_eq_rgb,
                blend_eq_alpha,
                blend_src_rgb,
                blend_dst_rgb,
                blend_src_alpha,
                blend_dst_alpha,
                blend_color,
                active_texture,
                texture_2d_bindings,
                texture_3d_binding,
            }
        }
    }

    pub(super) unsafe fn restore(&self, gl: &glow::Context) {
        // SAFETY: Caller guarantees the same active GL 3.3 context that `capture` queried.
        unsafe {
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, self.read_fbo);
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, self.draw_fbo);
            gl.use_program(self.program);
            gl.bind_vertex_array(self.vao);
            for (unit, binding) in self.texture_2d_bindings.iter().enumerate() {
                gl.active_texture(glow::TEXTURE0 + unit as u32);
                gl.bind_texture(glow::TEXTURE_2D, *binding);
            }
            gl.active_texture(glow::TEXTURE6);
            gl.bind_texture(glow::TEXTURE_3D, self.texture_3d_binding);
            gl.active_texture(self.active_texture);
            gl.blend_equation_separate(self.blend_eq_rgb, self.blend_eq_alpha);
            gl.blend_func_separate(
                self.blend_src_rgb,
                self.blend_dst_rgb,
                self.blend_src_alpha,
                self.blend_dst_alpha,
            );
            let [r, g, b, a] = self.blend_color;
            gl.blend_color(r, g, b, a);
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

pub(super) unsafe fn set_cap(gl: &glow::Context, cap: u32, enabled: bool) {
    // SAFETY: Caller guarantees an active GL context and a valid GL capability enum.
    unsafe {
        if enabled {
            gl.enable(cap);
        } else {
            gl.disable(cap);
        }
    }
}

pub(in super::super) struct FboTarget {
    pub(in super::super) fbo: glow::Framebuffer,
    pub(in super::super) tex: glow::Texture,
}

/// Allocate an `RGBA8` texture attached to a framebuffer, cleared to black.
#[cfg(all(test, windows))]
pub(in super::super) unsafe fn create_rgba_target(
    gl: &glow::Context,
    size: [i32; 2],
) -> Result<FboTarget, String> {
    let mut objects = GlObjects::default();
    // SAFETY: Caller guarantees an active GL 3.3 context on the current thread.
    let result = unsafe { objects.target(gl, size) };
    match result {
        Ok(target) => Ok(target),
        Err(err) => {
            // SAFETY: Caller guarantees an active GL context; `objects` owns any partial
            // allocation.
            unsafe { objects.delete(gl) };
            Err(err)
        }
    }
}

impl FboTarget {
    pub(super) unsafe fn copy_to(
        &self,
        gl: &glow::Context,
        size: [i32; 2],
        target: &Self,
        target_size: [i32; 2],
    ) {
        // SAFETY: Caller guarantees an active GL 3.3 context and valid live `self.fbo` and
        // `target.fbo`.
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

/// Uploaded color, semantic-mask, and optional RGBA8 surface-map textures
/// for a backdrop scene preset.
pub(super) struct BackdropTextures {
    pub(super) color: glow::Texture,
    pub(super) mask: glow::Texture,
    pub(super) depth: Option<glow::Texture>,
    pub(super) size: [f32; 2],
}

/// Programs for one lazily initialized preset.
pub(super) struct CompiledPreset {
    /// Draws the feedback frame from the last one.
    pub(super) scene: SceneProgram,
    /// Only landscape variants render an independent layer for soft focus.
    pub(super) detail: Option<SceneProgram>,
    /// Grades the feedback frame for the screen; it is not fed back.
    pub(super) comp: SceneProgram,
}

/// Lazily compiled programs and LRU-cached backdrop textures for one preset.
pub(super) struct PresetSlot {
    pub(super) compiled: Option<CompiledPreset>,
    pub(super) compile_error: Option<String>,
    pub(super) backdrop_files: Option<BackdropFiles>,
    pub(super) backdrop: Option<BackdropTextures>,
    pub(super) backdrop_error: Option<String>,
    pub(super) last_used: u64,
}

impl PresetSlot {
    pub(super) fn failure_message(&self) -> Option<String> {
        self.compile_error
            .clone()
            .or_else(|| self.backdrop_error.clone())
    }

    /// The backdrop files that still have to be loaded.
    pub(super) fn wanted_backdrop(&self) -> Option<BackdropFiles> {
        (self.compile_error.is_none() && self.backdrop.is_none() && self.backdrop_error.is_none())
            .then_some(self.backdrop_files)
            .flatten()
    }

    pub(super) fn unloaded_all() -> Vec<Self> {
        (0..voyage::SLOT_COUNT)
            .map(voyage::preset)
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

pub(super) fn compile_preset_slot(
    gl: &glow::Context,
    objects: &mut GlObjects,
    idx: usize,
    slot: &mut PresetSlot,
) {
    if slot.compiled.is_some() || slot.compile_error.is_some() {
        return;
    }
    // Publish all passes together. A failed pass must release the earlier programs.
    // SAFETY: `compile_preset_slot` is only called while the visualizer GL 3.3 context is current.
    let result = unsafe { create_all(gl, |pair| CompiledPreset::create(gl, pair, idx)) };
    match result {
        Ok((pair, compiled)) => {
            objects.programs.extend(pair.programs);
            slot.compiled = Some(compiled);
        }
        Err(error) => slot.compile_error = Some(error),
    }
}

impl CompiledPreset {
    unsafe fn create(gl: &glow::Context, pair: &mut GlObjects, idx: usize) -> Result<Self, String> {
        let name = voyage::preset(idx).name;
        // SAFETY: Caller guarantees an active GL 3.3 context; `pair` tracks allocated programs
        // for cleanup.
        unsafe {
            let scene = pair
                .program(gl, &preset_fragment_source(idx, Pass::Scene))
                .map_err(|err| format!("Preset {name} compile error: {err}"))?;
            let detail = if voyage::has_detail(idx) {
                let program = pair
                    .program(gl, &preset_fragment_source(idx, Pass::Detail))
                    .map_err(|err| format!("Preset {name} detail compile error: {err}"))?;
                Some(SceneProgram::new(gl, program))
            } else {
                None
            };
            let comp = pair
                .program(gl, &preset_fragment_source(idx, Pass::Comp))
                .map_err(|err| format!("Preset {name} comp compile error: {err}"))?;
            Ok(Self {
                scene: SceneProgram::new(gl, scene),
                detail,
                comp: SceneProgram::new(gl, comp),
            })
        }
    }
}

/// A preset pass's program and the places of its frame uniforms, which are
/// looked up once.
pub(super) struct SceneProgram {
    pub(super) program: glow::Program,
    pub(super) time: Option<glow::UniformLocation>,
    pub(super) travel: Option<glow::UniformLocation>,
    pub(super) travel_speed: Option<glow::UniformLocation>,
    pub(super) band_energy: Option<glow::UniformLocation>,
    pub(super) band_phase: Option<glow::UniformLocation>,
    pub(super) resolution: Option<glow::UniformLocation>,
    pub(super) backdrop_size: Option<glow::UniformLocation>,
    pub(super) beat_phase: Option<glow::UniformLocation>,
    pub(super) bar_phase: Option<glow::UniformLocation>,
    pub(super) beat_index: Option<glow::UniformLocation>,
    pub(super) fast: Option<glow::UniformLocation>,
    pub(super) slow: Option<glow::UniformLocation>,
    pub(super) punch: Option<glow::UniformLocation>,
    pub(super) level: Option<glow::UniformLocation>,
    pub(super) flux: Option<glow::UniformLocation>,
    pub(super) frame_scale: Option<glow::UniformLocation>,
    pub(super) dither: Option<glow::UniformLocation>,
    pub(super) cam: Option<glow::UniformLocation>,
    pub(super) cam_gate: Option<glow::UniformLocation>,
    pub(super) tint: Option<glow::UniformLocation>,
    pub(super) parallax: Option<glow::UniformLocation>,
    pub(super) gate_light: Option<glow::UniformLocation>,
    pub(super) has_depth: Option<glow::UniformLocation>,
}

/// How one preset's backdrop is seen, and its color grade.
#[derive(Clone, Copy, Debug)]
pub(super) struct ViewUniforms {
    pub(super) cam: [f32; 3],
    pub(super) cam_gate: [f32; 2],
    pub(super) tint: [f32; 4],
    pub(super) parallax: [f32; 4],
    pub(super) gate_light: [f32; 4],
    pub(super) has_depth: f32,
}

fn gate_light_uniform(preset: usize, has_gate: bool, side: Side, time: f32) -> [f32; 4] {
    if !has_gate {
        return [0.0; 4];
    }
    let [gr, gg, gb] = gate_color(preset, time);
    let burst = if side.light.burst_age >= 0.0 {
        (-side.light.burst_age * 1.6).exp() * 0.55
    } else {
        0.0
    };
    let power = (0.42 * side.shot.ambient.clamp(0.0, 1.0)
        + 0.58 * side.light.lit.clamp(0.0, 1.0)
        + 0.36 * side.light.shimmer.clamp(0.0, 1.0)
        + burst)
        .clamp(0.0, 1.35);
    [gr, gg, gb, power]
}

impl ViewUniforms {
    pub(super) fn of(
        preset: usize,
        view: [i32; 2],
        backdrop_size: [f32; 2],
        side: Side,
        tunnel_tint: [f32; 3],
        time: f32,
        has_depth: bool,
    ) -> Self {
        let gate = gate_of(preset);
        let view = [view[0] as f32, view[1] as f32];
        let cam = camera(gate, view, backdrop_size, side.shot);
        let [r, g, b] = tunnel_tint;
        let graded = voyage::preset(preset).kind == PresetKind::Gate;
        Self {
            cam: [cam.center[0], cam.center[1], cam.zoom],
            cam_gate: gate.map_or([0.5, 0.5], |gate| gate.uv),
            tint: [r, g, b, if graded { 1.0 } else { 0.0 }],
            parallax: cam.parallax,
            gate_light: gate_light_uniform(preset, gate.is_some(), side, time),
            has_depth: if has_depth { 1.0 } else { 0.0 },
        }
    }
}

impl SceneProgram {
    pub(super) unsafe fn new(gl: &glow::Context, program: glow::Program) -> Self {
        // SAFETY: Caller guarantees an active GL 3.3 context and a linked `program` handle.
        unsafe {
            set_samplers(
                gl,
                program,
                &[
                    ("u_prev", 0),
                    ("u_spectrum", 1),
                    ("u_mask", 2),
                    // Landscape comps do not use the tribal mask.
                    ("u_detail", 2),
                    ("u_backdrop", 3),
                    ("u_scene_mask", 4),
                    ("u_depth_map", 5),
                    ("u_volume_noise", 6),
                ],
            );
            let at = |name| gl.get_uniform_location(program, name);
            Self {
                program,
                time: at("u_time"),
                travel: at("u_travel"),
                travel_speed: at("u_travel_speed"),
                band_energy: at("u_band_energy"),
                band_phase: at("u_band_phase"),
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
                dither: at("u_dither"),
                cam: at("u_cam"),
                cam_gate: at("u_cam_gate"),
                tint: at("u_tint"),
                parallax: at("u_parallax"),
                gate_light: at("u_gate_light"),
                has_depth: at("u_has_depth"),
            }
        }
    }

    /// Set the frame's uniforms.
    pub(super) unsafe fn bind(
        &self,
        gl: &glow::Context,
        size: [i32; 2],
        backdrop_size: [f32; 2],
        view: &ViewUniforms,
        frame: &PartyUniformFrame,
    ) {
        let v4 = |loc: &Option<glow::UniformLocation>, v: [f32; 4]| {
            // SAFETY: Caller guarantees an active GL context with `self.program` currently bound.
            unsafe {
                gl.uniform_4_f32(loc.as_ref(), v[0], v[1], v[2], v[3]);
            }
        };
        // SAFETY: Caller guarantees an active GL context with `self.program` bound and matching
        // uniform locations.
        unsafe {
            gl.uniform_1_f32(self.time.as_ref(), frame.time);
            gl.uniform_1_f32(self.travel.as_ref(), frame.travel);
            gl.uniform_1_f32(self.travel_speed.as_ref(), frame.travel_speed);
            v4(&self.band_energy, frame.band_energy);
            v4(&self.band_phase, frame.band_phase);
            gl.uniform_2_f32(self.resolution.as_ref(), size[0] as f32, size[1] as f32);
            gl.uniform_2_f32(
                self.backdrop_size.as_ref(),
                backdrop_size[0],
                backdrop_size[1],
            );
            gl.uniform_1_f32(self.beat_phase.as_ref(), frame.beat_phase.rem_euclid(1.0));
            gl.uniform_1_f32(self.beat_index.as_ref(), frame.beat_index);
            gl.uniform_1_f32(self.bar_phase.as_ref(), frame.bar_phase.rem_euclid(1.0));
            v4(&self.fast, frame.drivers.fast);
            v4(&self.slow, frame.slow);
            v4(&self.punch, frame.drivers.punch);
            gl.uniform_1_f32(self.level.as_ref(), frame.drivers.level);
            gl.uniform_1_f32(self.flux.as_ref(), frame.drivers.flux);
            gl.uniform_1_f32(self.frame_scale.as_ref(), frame.frame_scale);
            gl.uniform_1_i32(self.dither.as_ref(), i32::from(frame.grain <= 0.0001));
            gl.uniform_3_f32(self.cam.as_ref(), view.cam[0], view.cam[1], view.cam[2]);
            gl.uniform_2_f32(self.cam_gate.as_ref(), view.cam_gate[0], view.cam_gate[1]);
            v4(&self.tint, view.tint);
            v4(&self.parallax, view.parallax);
            v4(&self.gate_light, view.gate_light);
            gl.uniform_1_f32(self.has_depth.as_ref(), view.has_depth);
        }
    }
}

/// The places of one side's gate uniforms.
pub(super) struct GateLocations {
    pub(super) center: Option<glow::UniformLocation>,
    pub(super) half: Option<glow::UniformLocation>,
    pub(super) round: Option<glow::UniformLocation>,
    pub(super) color: Option<glow::UniformLocation>,
    pub(super) state: Option<glow::UniformLocation>,
}

impl GateLocations {
    pub(super) unsafe fn new(gl: &glow::Context, program: glow::Program, side: &str) -> Self {
        let at = |part: &str| {
            // SAFETY: Caller guarantees an active GL context and a valid linked `program`.
            unsafe { gl.get_uniform_location(program, &format!("u_gate_{side}{part}")) }
        };
        Self {
            center: at("_center"),
            half: at("_half"),
            round: at("_round"),
            color: at("_col"),
            state: at(""),
        }
    }

    pub(super) unsafe fn bind(&self, gl: &glow::Context, gate: &GateUniforms) {
        let [r, g, b] = gate.color;
        let [x, y, z] = gate.state;
        // SAFETY: Caller guarantees an active GL context with the owning program currently bound.
        unsafe {
            gl.uniform_2_f32(self.center.as_ref(), gate.center[0], gate.center[1]);
            gl.uniform_2_f32(self.half.as_ref(), gate.half[0], gate.half[1]);
            gl.uniform_3_f32(
                self.round.as_ref(),
                gate.round[0],
                gate.round[1],
                gate.round[2],
            );
            gl.uniform_3_f32(self.color.as_ref(), r, g, b);
            gl.uniform_3_f32(self.state.as_ref(), x, y, z);
        }
    }
}

/// One side's gate for the compose pass; a zero `half` is no gate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct GateUniforms {
    pub(super) center: [f32; 2],
    pub(super) half: [f32; 2],
    pub(super) round: [f32; 3],
    pub(super) color: [f32; 3],
    /// Portal light, beats since ignition, and shimmer.
    pub(super) state: [f32; 3],
}

impl GateUniforms {
    pub(super) fn of(
        preset: Option<usize>,
        view: [i32; 2],
        backdrop_size: [f32; 2],
        side: Side,
        frame: &PartyUniformFrame,
    ) -> Self {
        let none = Self {
            center: [0.5, 0.5],
            half: [0.0, 0.0],
            round: [1.0, 1.0, 0.0],
            color: [0.25, 0.78, 1.0],
            state: [0.0, -1.0, 0.0],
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
        Self {
            center: on_screen.center,
            half: on_screen.half,
            round: [gate.round[0], gate.round[1], gate.tilt],
            color: gate_color(preset, frame.time),
            state: [side.light.lit, side.light.burst_age, side.light.shimmer],
        }
    }
}

/// The passage between presets and the frame-blending pass.
pub(super) struct ComposeProgram {
    pub(super) program: glow::Program,
    pub(super) blend: Option<glow::UniformLocation>,
    pub(super) history_weight: Option<glow::UniformLocation>,
    pub(super) time: Option<glow::UniformLocation>,
    pub(super) aspect: Option<glow::UniformLocation>,
    pub(super) passage: Option<glow::UniformLocation>,
    pub(super) gate_a: GateLocations,
    pub(super) gate_b: GateLocations,
}

impl ComposeProgram {
    pub(super) unsafe fn new(gl: &glow::Context, program: glow::Program) -> Self {
        // SAFETY: Caller guarantees an active GL 3.3 context and a valid linked compose `program`.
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
pub(super) struct PresentProgram {
    pub(super) program: glow::Program,
    pub(super) grain: Option<glow::UniformLocation>,
    pub(super) grain_px: Option<glow::UniformLocation>,
    pub(super) fade: Option<glow::UniformLocation>,
    pub(super) seed: Option<glow::UniformLocation>,
    pub(super) flip_y: Option<glow::UniformLocation>,
}

impl PresentProgram {
    pub(super) unsafe fn new(gl: &glow::Context, program: glow::Program) -> Self {
        // SAFETY: Caller guarantees an active GL 3.3 context and a valid linked present `program`.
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

pub(super) struct PresentTarget {
    pub(super) draw_fbo: Option<glow::Framebuffer>,
    pub(super) viewport: [i32; 4],
    pub(super) scissor: Option<[i32; 4]>,
    pub(super) flip_y: bool,
}

/// Give each sampler of `program` its texture unit, once.
pub(super) unsafe fn set_samplers(
    gl: &glow::Context,
    program: glow::Program,
    units: &[(&str, i32)],
) {
    // SAFETY: Caller guarantees an active GL context and a valid linked `program`.
    unsafe {
        gl.use_program(Some(program));
        for &(name, unit) in units {
            let loc = gl.get_uniform_location(program, name);
            gl.uniform_1_i32(loc.as_ref(), unit);
        }
    }
}

/// The programs and the textures that keep their size.
pub(super) struct Scene {
    pub(super) vao: glow::VertexArray,
    pub(super) compose: ComposeProgram,
    pub(super) present: PresentProgram,
    pub(super) presets: Vec<PresetSlot>,
    pub(super) spectrum_tex: glow::Texture,
    pub(super) mask_tex: glow::Texture,
    pub(super) black_tex: glow::Texture,
    pub(super) neutral_depth_tex: glow::Texture,
    pub(super) volume_noise_tex: glow::Texture,
    pub(super) loader: BackdropLoader,
}

impl Scene {
    pub(super) unsafe fn create(
        gl: &glow::Context,
        objects: &mut GlObjects,
    ) -> Result<Self, String> {
        // SAFETY: Caller guarantees an active GL 3.3 context; `objects` tracks every created
        // handle.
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
            let neutral_depth_tex =
                objects.texture_with_data(gl, [1, 1], glow::LINEAR, Some(&[128, 128, 128, 255]))?;
            let volume_noise_tex = objects.volume_noise_texture(gl)?;
            Ok(Self {
                vao,
                compose,
                present,
                presets,
                spectrum_tex,
                mask_tex,
                black_tex,
                neutral_depth_tex,
                volume_noise_tex,
                loader: BackdropLoader::default(),
            })
        }
    }
}
