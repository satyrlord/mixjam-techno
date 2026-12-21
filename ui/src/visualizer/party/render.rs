use super::gl_objects::{GlObjects, create_all};
use super::*;

/// Which feedback texture a preset pass reads as its previous frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FeedbackInput {
    Active(usize),
    Outgoing(usize),
    Black,
}

/// Keeps the outgoing preset's feedback stream separate from the incoming
/// preset's feedback stream across a multi-frame bar crossfade.
#[derive(Default)]
pub(super) struct CrossfadeFeedback {
    pub(super) last_outgoing: Option<usize>,
    pub(super) snapshot_id: Option<u64>,
}

impl CrossfadeFeedback {
    pub(super) fn step(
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
pub(super) struct FrameTargets {
    /// The active preset's feedback: each frame reads one and writes the other.
    pub(super) ping_pong: [FboTarget; 2],
    /// The outgoing preset's feedback during a crossfade.
    pub(super) outgoing: [FboTarget; 2],
    /// The graded pictures of the active and the outgoing preset, which are
    /// not fed back.
    pub(super) display: [FboTarget; 2],
    /// The composed frames: frame blending reads the last one.
    pub(super) composed: [FboTarget; 2],
    pub(super) size: [i32; 2],
}

impl FrameTargets {
    pub(super) unsafe fn create(
        gl: &glow::Context,
        size: [i32; 2],
        objects: &mut GlObjects,
    ) -> Result<Self, String> {
        // SAFETY: Caller guarantees an active GL 3.3 context; `objects` owns all allocated targets.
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

pub(super) struct PartyGlResources {
    pub(super) generation: u64,
    pub(super) scene_objects: GlObjects,
    pub(super) scene: Scene,
    pub(super) target_objects: GlObjects,
    pub(super) targets: FrameTargets,
    pub(super) read_idx: usize,
    pub(super) crossfade: CrossfadeFeedback,
    pub(super) use_counter: u64,
    /// Whether the last composed frame is a picture, which frame blending
    /// can keep; new targets hold black.
    pub(super) history: bool,
    pub(super) pending_size: Option<([i32; 2], u8)>,
    pub(super) failed_size: Option<[i32; 2]>,
    pub(super) spectrum_bins: i32,
}

impl PartyGlHost {
    pub(super) fn ensure_resources(&mut self, gl: &glow::Context, generation: u64, size: [i32; 2]) {
        if std::mem::take(&mut self.backdrops_changed)
            || self
                .gl_res
                .as_ref()
                .is_some_and(|r| r.generation != generation)
        {
            self.destroy(gl);
        }
        if self.gl_res.is_none() {
            // SAFETY: `ensure_resources` is called from the GL callback while `gl` is current.
            let result = unsafe { PartyGlResources::init(gl, generation, size) };
            match result {
                Ok(res) => self.gl_res = Some(res),
                Err(err) => self.failed = Some((generation, err)),
            }
        }
    }

    pub(super) fn render(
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
        let clip = info.clip_rect_in_pixels();
        self.render_to(gl, size, frame, false, |draw_fbo| PresentTarget {
            draw_fbo,
            viewport: [vp.left_px, vp.from_bottom_px, vp.width_px, vp.height_px],
            scissor: Some([
                clip.left_px,
                clip.from_bottom_px,
                clip.width_px,
                clip.height_px,
            ]),
            flip_y: false,
        });
    }

    fn render_to(
        &mut self,
        gl: &glow::Context,
        size: [i32; 2],
        frame: &PartyUniformFrame,
        blocking_backdrops: bool,
        target: impl FnOnce(Option<glow::Framebuffer>) -> PresentTarget,
    ) {
        // SAFETY: `render_to` runs inside the active GL 3.3 paint callback on this thread.
        let backup = unsafe { GlStateBackup::capture(gl) };
        // SAFETY: The GL 3.3 context is current; texture unit 0 is restored by `backup.restore`.
        unsafe { gl.active_texture(glow::TEXTURE0) };
        self.ensure_resources(gl, frame.generation, size);
        if let Some(res) = self.gl_res.as_mut() {
            // SAFETY: The GL 3.3 context is current and `res` holds live objects for this
            // generation.
            unsafe {
                res.ensure_size(gl, size);
                res.upload_spectrum(gl, &frame.spectrum_bytes);
                res.draw_frame(gl, target(backup.draw_fbo), frame, blocking_backdrops);
            }
        }
        // SAFETY: The same GL 3.3 context captured into `backup` is still current.
        unsafe { backup.restore(gl) };
    }

    /// Render one Party frame directly into an offscreen `RGBA8` framebuffer,
    /// vertically flipped so `glReadPixels` yields top-down rows for video encoding.
    pub(in super::super) fn render_offscreen(
        &mut self,
        gl: &glow::Context,
        size: [i32; 2],
        frame: &PartyUniformFrame,
        output_fbo: glow::Framebuffer,
    ) -> Result<(), String> {
        if let Some(err) = self.failure(frame.generation) {
            return Err(err.to_owned());
        }
        self.render_to(gl, size, frame, true, |_| PresentTarget {
            draw_fbo: Some(output_fbo),
            viewport: [0, 0, size[0], size[1]],
            scissor: None,
            flip_y: true,
        });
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
    pub(super) unsafe fn init(
        gl: &glow::Context,
        generation: u64,
        size: [i32; 2],
    ) -> Result<Self, String> {
        // SAFETY: Caller guarantees an active GL 3.3 context; failed allocations clean up prior
        // objects.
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
                    pending_size: None,
                    failed_size: None,
                    spectrum_bins: 0,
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
    pub(super) unsafe fn ensure_size(&mut self, gl: &glow::Context, size: [i32; 2]) {
        if self.targets.size == size || self.failed_size == Some(size) {
            self.pending_size = None;
            return;
        }
        if !self.debounce_resize(size) {
            return;
        }
        self.pending_size = None;
        // SAFETY: Caller guarantees an active GL 3.3 context on the current thread.
        unsafe { self.adopt_resized_targets(gl, size) };
    }

    fn debounce_resize(&mut self, size: [i32; 2]) -> bool {
        if self.targets.size == [0, 0] {
            return true;
        }
        const RESIZE_DEBOUNCE_FRAMES: u8 = 4;
        match &mut self.pending_size {
            Some((pending, frames)) if *pending == size => {
                *frames = frames.saturating_add(1);
                *frames >= RESIZE_DEBOUNCE_FRAMES
            }
            _ => {
                self.pending_size = Some((size, 1));
                false
            }
        }
    }

    unsafe fn adopt_resized_targets(&mut self, gl: &glow::Context, size: [i32; 2]) {
        // SAFETY: Caller guarantees an active GL 3.3 context; old targets stay valid until
        // deleted after copy.
        unsafe {
            let Ok((objects, targets)) =
                create_all(gl, |objects| FrameTargets::create(gl, size, objects))
            else {
                self.failed_size = Some(size);
                return;
            };
            if self.history {
                self.targets.composed[self.read_idx].copy_to(
                    gl,
                    self.targets.size,
                    &targets.composed[self.read_idx],
                    size,
                );
            }
            if self.crossfade.snapshot_id.is_some() {
                self.targets.display[1].copy_to(gl, self.targets.size, &targets.display[1], size);
            }
            std::mem::replace(&mut self.target_objects, objects).delete(gl);
            self.targets = targets;
            self.failed_size = None;
        }
    }

    pub(super) unsafe fn upload_spectrum(&mut self, gl: &glow::Context, bytes: &[u8]) {
        let bins = (bytes.len() / 4).max(1) as i32;
        // SAFETY: Caller guarantees an active GL context, live `spectrum_tex`, and `bytes` covers
        // `bins` RGBA8 texels.
        unsafe {
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.scene.spectrum_tex));
            if self.spectrum_bins == bins {
                gl.tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    0,
                    0,
                    bins,
                    1,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(bytes)),
                );
            } else {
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
                self.spectrum_bins = bins;
            }
        }
    }

    pub(super) fn feedback_texture(&self, input: FeedbackInput) -> glow::Texture {
        match input {
            FeedbackInput::Active(idx) => self.targets.ping_pong[idx].tex,
            FeedbackInput::Outgoing(idx) => self.targets.outgoing[idx].tex,
            FeedbackInput::Black => self.scene.black_tex,
        }
    }

    pub(super) unsafe fn draw_frame(
        &mut self,
        gl: &glow::Context,
        target: PresentTarget,
        frame: &PartyUniformFrame,
        blocking_backdrops: bool,
    ) {
        self.load_presets(gl, frame, blocking_backdrops);
        let write_idx = 1 - self.read_idx;
        let (active_in, outgoing_in, capture_snapshot) = self.crossfade.step(
            self.read_idx,
            frame.outgoing_preset,
            frame.outgoing_snapshot_id,
        );
        let outgoing_prev = outgoing_in.map(|input| self.feedback_texture(input));
        let targets = &self.targets;
        let [width, height] = targets.size;

        // SAFETY: Caller guarantees an active GL 3.3 context and valid owned scene/target handles.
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
    pub(super) fn load_presets(
        &mut self,
        gl: &glow::Context,
        frame: &PartyUniformFrame,
        blocking: bool,
    ) {
        let shown = [
            Some(frame.active_preset),
            frame.outgoing_preset,
            frame.upcoming,
        ];
        self.scene.loader.keep_only(|files| {
            shown
                .iter()
                .flatten()
                .any(|&id| voyage::preset(id).backdrop == Some(files))
        });
        self.ensure_preset_ready(gl, frame.active_preset, &shown, blocking);
        if let Some(preset) = secondary_preset_to_load(&self.scene.presets, frame) {
            if frame.outgoing_preset == Some(preset) && frame.outgoing_snapshot_id.is_none() {
                self.ensure_preset_ready(gl, preset, &shown, blocking);
            } else {
                self.load_ahead(gl, preset, &shown);
            }
        }
    }

    pub(super) fn ensure_preset_ready(
        &mut self,
        gl: &glow::Context,
        idx: usize,
        keep: &[Option<usize>],
        blocking: bool,
    ) {
        self.use_counter = self.use_counter.wrapping_add(1);
        let tick = self.use_counter;
        let slot = &mut self.scene.presets[idx];
        slot.last_used = tick;
        compile_preset_slot(gl, &mut self.scene_objects, idx, slot);
        if let Some(files) = slot.wanted_backdrop() {
            if blocking {
                let decoded = self.scene.loader.wait(files);
                self.upload_backdrop(gl, idx, decoded, keep);
            } else if let Some(decoded) = self.scene.loader.poll(files) {
                self.upload_backdrop(gl, idx, decoded, keep);
            }
        }
    }

    /// Compile the next preset and decode its backdrop before its swap, and
    /// upload the backdrop once its thread has it.
    pub(super) fn load_ahead(&mut self, gl: &glow::Context, idx: usize, keep: &[Option<usize>]) {
        let slot = &mut self.scene.presets[idx];
        compile_preset_slot(gl, &mut self.scene_objects, idx, slot);
        let Some(files) = slot.wanted_backdrop() else {
            return;
        };
        if let Some(decoded) = self.scene.loader.poll(files) {
            self.upload_backdrop(gl, idx, decoded, keep);
        }
    }

    pub(super) fn upload_backdrop(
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
            // SAFETY: `upload_backdrop` runs while the visualizer GL 3.3 context is current.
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
                    voyage::preset(idx).name
                ));
            }
        }
    }

    pub(super) fn oldest_evictable_backdrop(
        slots: &[PresetSlot],
        keep: &[Option<usize>],
    ) -> Option<usize> {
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

    pub(super) fn evict_lru_backdrop_if_needed(
        &mut self,
        gl: &glow::Context,
        keep: &[Option<usize>],
    ) {
        let Some(victim_idx) = Self::oldest_evictable_backdrop(&self.scene.presets, keep) else {
            return;
        };
        if let Some(tex) = self.scene.presets[victim_idx].backdrop.take() {
            // SAFETY: The visualizer GL context is current and `tex` handles are owned by
            // `scene_objects`.
            unsafe {
                self.scene_objects.delete_texture(gl, tex.color);
                self.scene_objects.delete_texture(gl, tex.mask);
                if let Some(depth) = tex.depth {
                    self.scene_objects.delete_texture(gl, depth);
                }
            }
        }
    }

    /// Draw a preset's scene from the last frame into `scene_target`, and
    /// its comp of that scene into `display`.
    pub(super) unsafe fn render_preset(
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
        let slot = &self.scene.presets[preset_idx];
        let Some(programs) = &slot.compiled else {
            // SAFETY: Caller guarantees an active GL 3.3 context and a live `display.fbo`.
            unsafe {
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(display.fbo));
                gl.clear_buffer_f32_slice(glow::COLOR, 0, &[0.0, 0.0, 0.0, 1.0]);
            }
            return;
        };
        let size = self.targets.size;
        let (backdrop_tex, scene_mask_tex, depth_tex, has_depth, backdrop_size) =
            match &slot.backdrop {
                Some(b) => (
                    b.color,
                    b.mask,
                    b.depth.unwrap_or(self.scene.neutral_depth_tex),
                    b.depth.is_some(),
                    b.size,
                ),
                None => (
                    self.scene.black_tex,
                    self.scene.black_tex,
                    self.scene.neutral_depth_tex,
                    false,
                    [1.0, 1.0],
                ),
            };
        let view = ViewUniforms::of(
            preset_idx,
            size,
            backdrop_size,
            side,
            frame.tunnel_tint,
            frame.time,
            has_depth,
        );
        // SAFETY: Caller guarantees an active GL 3.3 context with `self.scene.vao` bound and
        // valid live handles.
        unsafe {
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.scene.spectrum_tex));
            gl.active_texture(glow::TEXTURE2);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.scene.mask_tex));
            gl.active_texture(glow::TEXTURE3);
            gl.bind_texture(glow::TEXTURE_2D, Some(backdrop_tex));
            gl.active_texture(glow::TEXTURE4);
            gl.bind_texture(glow::TEXTURE_2D, Some(scene_mask_tex));
            gl.active_texture(glow::TEXTURE5);
            gl.bind_texture(glow::TEXTURE_2D, Some(depth_tex));
            gl.active_texture(glow::TEXTURE6);
            gl.bind_texture(glow::TEXTURE_3D, Some(self.scene.volume_noise_tex));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(prev_tex));

            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(scene_target.fbo));
            gl.use_program(Some(programs.scene.program));
            programs.scene.bind(gl, size, backdrop_size, &view, frame);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);

            if let Some(detail) = &programs.detail {
                // Compose will overwrite this target after both layers finish.
                // The previous frame, snapshots and both feedback streams stay intact.
                let scratch = &self.targets.composed[1 - self.read_idx];
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(scratch.fbo));
                gl.use_program(Some(detail.program));
                detail.bind(gl, size, backdrop_size, &view, frame);
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
                gl.active_texture(glow::TEXTURE2);
                gl.bind_texture(glow::TEXTURE_2D, Some(scratch.tex));
                gl.active_texture(glow::TEXTURE0);
            }

            // The comp and the next frame's scene blur with the mipmaps.
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(display.fbo));
            gl.bind_texture(glow::TEXTURE_2D, Some(scene_target.tex));
            gl.generate_mipmap(glow::TEXTURE_2D);
            gl.use_program(Some(programs.comp.program));
            programs.comp.bind(gl, size, backdrop_size, &view, frame);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
    }

    pub(super) fn gate_uniforms(
        &self,
        preset: Option<usize>,
        side: Side,
        frame: &PartyUniformFrame,
    ) -> GateUniforms {
        let backdrop_size = preset
            .and_then(|idx| self.scene.presets[idx].backdrop.as_ref())
            .map_or(BACKDROP_SIZE, |backdrop| backdrop.size);
        GateUniforms::of(preset, self.targets.size, backdrop_size, side, frame)
    }

    /// Join the presets and blend in the last composed frame. Returns the
    /// composed frame.
    pub(super) unsafe fn compose(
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
        // SAFETY: Caller guarantees an active GL 3.3 context with `self.scene.vao` bound and
        // valid live handles.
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

    pub(super) unsafe fn present(
        &self,
        gl: &glow::Context,
        target: PresentTarget,
        image: glow::Texture,
        frame: &PartyUniformFrame,
    ) {
        let present = &self.scene.present;
        // A grain of one pixel at 1080 lines keeps its size on larger screens.
        let grain_px = (target.viewport[3] as f32 / 1080.0).round().max(1.0);
        // SAFETY: Caller guarantees an active GL 3.3 context with `self.scene.vao` bound and
        // valid handles.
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

    pub(super) fn destroy(self, gl: &glow::Context) {
        // SAFETY: `destroy` runs while the owning GL context is current and consumes every handle
        // once.
        unsafe {
            self.target_objects.delete(gl);
            self.scene_objects.delete(gl);
        }
    }
}

/// One decoder serves the active scene first. A second request in the same
/// frame would replace its pending result before the next frame can take it.
pub(super) fn secondary_preset_to_load(
    slots: &[PresetSlot],
    frame: &PartyUniformFrame,
) -> Option<usize> {
    if slots[frame.active_preset].wanted_backdrop().is_some() {
        return None;
    }
    if frame.outgoing_snapshot_id.is_none() && frame.outgoing_preset.is_some() {
        return frame.outgoing_preset;
    }
    frame.upcoming
}
