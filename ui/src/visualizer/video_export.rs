//! Offscreen GPU runner for frame-accurate Party Visualizer video export.
//!
//! Renders at the requested size and packs the final picture as NV12 before
//! double-buffered readback through pixel buffer objects (PBOs).

use super::party::{PartyGlHost, PartyStageState, Picture, VideoTarget};
use super::schedule_background_gl;
use super::semantic::{WindowMood, bar_moods_from_frames};
use super::sequencer::AutoAdvanceConfig;
use eframe::egui;
use eframe::egui_glow::glow;
use eframe::glow::HasContext as _;
use mixjam_techno::application::{
    SampleTrackMap, VideoAudioPlan, VideoEncoder, VideoExportPrep,
    options::{PartyCadence, VisualizerOptions},
};
use std::{
    num::NonZeroU32,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// Wall-clock budget for each GPU batch inside a single GUI frame so the
/// application stays responsive without VSync throttling.
const BATCH_BUDGET: Duration = Duration::from_millis(180);
/// Minimum interval between status-line progress updates.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(400);

/// Progress or completion event reported back to `MixJamApp`.
pub(in super::super) enum VideoExportEvent {
    None,
    Status(String),
    Finished(Result<String, String>),
}

/// Active phase snapshot shown by the Export MP4 dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum VideoExportStage {
    Preparing,
    Rendering { frame: usize, total: usize },
    Finalizing,
    Cancelling,
}

/// Live progress details for an active Visualizer MP4 export.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct VideoExportProgress {
    pub(super) stage: VideoExportStage,
    pub(super) output: PathBuf,
}

impl VideoExportProgress {
    pub(super) fn fraction(&self) -> Option<f32> {
        match self.stage {
            VideoExportStage::Rendering { frame, total } => {
                Some((frame as f32 / total.max(1) as f32).clamp(0.0, 1.0))
            }
            VideoExportStage::Preparing
            | VideoExportStage::Finalizing
            | VideoExportStage::Cancelling => None,
        }
    }

    pub(super) fn can_cancel(&self) -> bool {
        matches!(
            self.stage,
            VideoExportStage::Preparing | VideoExportStage::Rendering { .. }
        )
    }

    pub(super) fn label(&self) -> String {
        match self.stage {
            VideoExportStage::Preparing => "Preparing audio and encoder…".into(),
            VideoExportStage::Rendering { frame, total } => {
                let pct = (frame * 100) / total.max(1);
                format!("Rendering frames: {pct}% ({frame} / {total})")
            }
            VideoExportStage::Finalizing => "Finalizing MP4…".into(),
            VideoExportStage::Cancelling => "Cancelling video export…".into(),
        }
    }
}

/// Render settings passed from the UI or agent into the offline GPU pass.
pub(super) struct VideoExportRequest {
    pub(super) options: VisualizerOptions,
    pub(super) start_preset: usize,
    pub(super) excluded_mask: u128,
    pub(super) semantic: bool,
    pub(super) auto_pick_start: bool,
    pub(super) sample_map: Option<Arc<SampleTrackMap>>,
}

/// Active state of an offline Visualizer video export.
#[derive(Default)]
pub(super) struct VideoExportState {
    phase: Phase,
    last_progress: Option<Instant>,
}

#[derive(Default)]
enum Phase {
    #[default]
    Idle,
    Preparing {
        prep: VideoExportPrep,
        request: VideoExportRequest,
        output: PathBuf,
    },
    Rendering {
        gpu: Arc<Mutex<VideoExportGpu>>,
        output: PathBuf,
        total_frames: usize,
    },
    Finishing {
        receiver: Receiver<Result<(), String>>,
        thread: Option<JoinHandle<()>>,
        output: PathBuf,
        total_frames: usize,
    },
    CancellingPreparation {
        prep: VideoExportPrep,
        output: PathBuf,
    },
    CancellingRendering {
        gpu: Arc<Mutex<VideoExportGpu>>,
        thread: Option<JoinHandle<()>>,
        output: PathBuf,
    },
}

impl VideoExportState {
    pub(super) fn is_active(&self) -> bool {
        !matches!(self.phase, Phase::Idle)
    }

    pub(super) fn start(
        &mut self,
        prep: VideoExportPrep,
        request: VideoExportRequest,
        output: PathBuf,
    ) -> Result<(), String> {
        if self.is_active() {
            return Err("Wait for the current video export to finish.".into());
        }
        if let Some(map) = &request.sample_map {
            map.director_audio_ready();
        }
        self.phase = Phase::Preparing {
            prep,
            request,
            output,
        };
        self.last_progress = None;
        Ok(())
    }

    pub(super) fn progress(&self) -> Option<VideoExportProgress> {
        match &self.phase {
            Phase::Idle => None,
            Phase::Preparing { output, .. } => Some(VideoExportProgress {
                stage: VideoExportStage::Preparing,
                output: output.clone(),
            }),
            Phase::Rendering {
                gpu,
                output,
                total_frames,
            } => {
                let frame = gpu.lock().map_or(0, |guard| guard.frame_index);
                Some(VideoExportProgress {
                    stage: VideoExportStage::Rendering {
                        frame,
                        total: *total_frames,
                    },
                    output: output.clone(),
                })
            }
            Phase::Finishing { output, .. } => Some(VideoExportProgress {
                stage: VideoExportStage::Finalizing,
                output: output.clone(),
            }),
            Phase::CancellingPreparation { output, .. }
            | Phase::CancellingRendering { output, .. } => Some(VideoExportProgress {
                stage: VideoExportStage::Cancelling,
                output: output.clone(),
            }),
        }
    }

    /// Cancel an active preparation or frame-render pass without stalling the UI thread.
    pub(super) fn cancel(&mut self, ctx: &egui::Context) -> bool {
        self.phase = match std::mem::take(&mut self.phase) {
            Phase::Preparing {
                mut prep, output, ..
            } => {
                prep.request_cancel();
                Phase::CancellingPreparation { prep, output }
            }
            Phase::Rendering { gpu, output, .. } => {
                let encoder = {
                    let mut guard = super::lock_ok(&gpu);
                    guard.done = true;
                    guard.take_encoder()
                };
                let thread = encoder.and_then(|encoder| {
                    thread::Builder::new()
                        .name("mixjam-video-cancel".into())
                        .spawn(move || encoder.cancel())
                        .ok()
                });
                Phase::CancellingRendering {
                    gpu,
                    thread,
                    output,
                }
            }
            phase => {
                self.phase = phase;
                return false;
            }
        };
        self.last_progress = None;
        ctx.request_repaint();
        true
    }

    pub(super) fn destroy_gl(&mut self, gl: &glow::Context) {
        if let Phase::Rendering { gpu, .. } | Phase::CancellingRendering { gpu, .. } = &self.phase {
            super::lock_ok(gpu).destroy_gl(gl);
        }
        self.stop_workers();
        self.phase = Phase::Idle;
    }

    fn stop_workers(&mut self) {
        if let Phase::Preparing { prep, .. } | Phase::CancellingPreparation { prep, .. } =
            &mut self.phase
        {
            prep.cancel_and_wait();
        }
        self.join_encoder_worker();
    }

    fn join_encoder_worker(&mut self) {
        if let Phase::Finishing { thread, .. } | Phase::CancellingRendering { thread, .. } =
            &mut self.phase
            && let Some(thread) = thread.take()
        {
            let _ = thread.join();
        }
    }

    /// Poll background work and schedule the next offscreen GPU batch.
    pub(super) fn poll(&mut self, ctx: &egui::Context) -> VideoExportEvent {
        match &mut self.phase {
            Phase::Idle => VideoExportEvent::None,
            Phase::Preparing { .. } => self.poll_preparing(ctx),
            Phase::Rendering { .. } => self.poll_rendering(ctx),
            Phase::Finishing { .. } => self.poll_finishing(ctx),
            Phase::CancellingPreparation { .. } | Phase::CancellingRendering { .. } => {
                self.poll_cancelling(ctx)
            }
        }
    }

    fn poll_cancelling(&mut self, ctx: &egui::Context) -> VideoExportEvent {
        let cleaned = match &mut self.phase {
            Phase::CancellingPreparation { prep, .. } => prep.poll_cancelled(),
            Phase::CancellingRendering { gpu, thread, .. } => {
                let gl_destroyed = super::lock_ok(gpu).gl_destroyed;
                if !gl_destroyed {
                    let gpu = Arc::clone(gpu);
                    schedule_background_gl(ctx, move |gl| super::lock_ok(&gpu).destroy_gl(gl));
                }
                gl_destroyed && thread.as_ref().is_none_or(JoinHandle::is_finished)
            }
            _ => false,
        };
        if !cleaned {
            ctx.request_repaint_after(Duration::from_millis(50));
            return VideoExportEvent::None;
        }
        self.join_encoder_worker();
        self.phase = Phase::Idle;
        VideoExportEvent::Finished(Ok("Video export cancelled.".into()))
    }

    fn poll_preparing(&mut self, ctx: &egui::Context) -> VideoExportEvent {
        let ready = match &mut self.phase {
            Phase::Preparing { prep, .. } => prep.try_take(),
            _ => None,
        };
        let Some(result) = ready else {
            ctx.request_repaint_after(Duration::from_millis(50));
            return VideoExportEvent::None;
        };
        let Phase::Preparing { request, .. } = std::mem::take(&mut self.phase) else {
            return VideoExportEvent::None;
        };
        match result {
            Ok(plan) => self.begin_rendering(ctx, plan, request),
            Err(error) => VideoExportEvent::Finished(Err(format!("Cannot export video: {error}"))),
        }
    }

    fn begin_rendering(
        &mut self,
        ctx: &egui::Context,
        plan: VideoAudioPlan,
        request: VideoExportRequest,
    ) -> VideoExportEvent {
        let output = plan.config.output.clone();
        let total_frames = plan.total_frames();
        let gpu = Arc::new(Mutex::new(VideoExportGpu::new(plan, request)));
        self.phase = Phase::Rendering {
            gpu,
            output,
            total_frames,
        };
        self.last_progress = Some(Instant::now());
        ctx.request_repaint();
        VideoExportEvent::Status(format!("Exporting video: 0% (0 / {total_frames} frames)…"))
    }

    fn poll_rendering(&mut self, ctx: &egui::Context) -> VideoExportEvent {
        let (done, frame_index, total_frames, gpu_arc) = match &self.phase {
            Phase::Rendering {
                gpu, total_frames, ..
            } => {
                let guard = super::lock_ok(gpu);
                // Freeze all clip evidence before frame zero. Preparation
                // errors and cancellation never wait for the crop worker.
                if !guard.done
                    && guard.frame_index == 0
                    && guard
                        .sample_map
                        .as_ref()
                        .is_some_and(|m| !m.director_audio_ready())
                {
                    ctx.request_repaint_after(Duration::from_millis(25));
                    return VideoExportEvent::None;
                }
                (
                    guard.done,
                    guard.frame_index,
                    *total_frames,
                    Arc::clone(gpu),
                )
            }
            _ => return VideoExportEvent::None,
        };
        if done {
            return self.finish_rendering(ctx);
        }
        schedule_gpu_batch(ctx, gpu_arc);
        ctx.request_repaint();
        self.progress_update(frame_index, total_frames)
    }

    fn finish_rendering(&mut self, ctx: &egui::Context) -> VideoExportEvent {
        let Phase::Rendering {
            gpu,
            output,
            total_frames,
        } = std::mem::take(&mut self.phase)
        else {
            return VideoExportEvent::None;
        };
        let (error, encoder) = {
            let mut guard = super::lock_ok(&gpu);
            (guard.error.take(), guard.take_encoder())
        };
        if let Some(error) = error {
            if let Some(encoder) = encoder {
                encoder.cancel();
            }
            return VideoExportEvent::Finished(Err(format!("Cannot export video: {error}")));
        }
        let Some(encoder) = encoder else {
            return VideoExportEvent::Finished(Err(
                "Cannot export video: encoder closed before finishing.".into(),
            ));
        };
        self.begin_finishing(ctx, encoder, output, total_frames)
    }

    fn begin_finishing(
        &mut self,
        ctx: &egui::Context,
        encoder: VideoEncoder,
        output: PathBuf,
        total_frames: usize,
    ) -> VideoExportEvent {
        let (sender, receiver) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name("mixjam-video-finish".into())
            .spawn(move || {
                let _ = sender.send(encoder.finish());
            });
        match spawned {
            Ok(thread) => {
                self.phase = Phase::Finishing {
                    receiver,
                    thread: Some(thread),
                    output,
                    total_frames,
                };
                ctx.request_repaint_after(Duration::from_millis(50));
                VideoExportEvent::Status("Finalizing video…".into())
            }
            Err(error) => {
                VideoExportEvent::Finished(Err(format!("Cannot finalize video export: {error}")))
            }
        }
    }

    fn poll_finishing(&mut self, ctx: &egui::Context) -> VideoExportEvent {
        let outcome = match &mut self.phase {
            Phase::Finishing { receiver, .. } => match receiver.try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => {
                    Some(Err("Video finalizer stopped unexpectedly.".into()))
                }
            },
            _ => None,
        };
        let Some(result) = outcome else {
            ctx.request_repaint_after(Duration::from_millis(50));
            return VideoExportEvent::None;
        };
        let Phase::Finishing {
            mut thread,
            output,
            total_frames,
            ..
        } = std::mem::take(&mut self.phase)
        else {
            return VideoExportEvent::None;
        };
        if let Some(handle) = thread.take() {
            let _ = handle.join();
        }
        match result {
            Ok(()) => VideoExportEvent::Finished(Ok(format!(
                "Exported video {} ({total_frames} frames).",
                output.display()
            ))),
            Err(error) => VideoExportEvent::Finished(Err(format!("Cannot export video: {error}"))),
        }
    }

    fn progress_update(&mut self, frame_index: usize, total_frames: usize) -> VideoExportEvent {
        let now = Instant::now();
        if self
            .last_progress
            .is_some_and(|prev| now.duration_since(prev) < PROGRESS_INTERVAL)
        {
            return VideoExportEvent::None;
        }
        self.last_progress = Some(now);
        let pct = (frame_index * 100) / total_frames.max(1);
        VideoExportEvent::Status(format!(
            "Exporting video: {pct}% ({frame_index} / {total_frames} frames)…"
        ))
    }
}

impl Drop for VideoExportState {
    fn drop(&mut self) {
        self.stop_workers();
    }
}

fn schedule_gpu_batch(ctx: &egui::Context, gpu: Arc<Mutex<VideoExportGpu>>) {
    schedule_background_gl(ctx, move |gl| {
        if let Ok(mut guard) = gpu.lock() {
            guard.render_batch(gl);
        }
    });
}

struct VideoExportGpu {
    host: PartyGlHost,
    plan: Option<VideoAudioPlan>,
    encoder: Option<VideoEncoder>,
    options: VisualizerOptions,
    preset: usize,
    excluded_mask: u128,
    semantic: bool,
    sample_map: Option<Arc<SampleTrackMap>>,
    audio_bars: Option<Vec<WindowMood>>,
    size: [i32; 2],
    dt: f64,
    frame_index: usize,
    total_frames: usize,
    target: Option<ReadbackTarget>,
    done: bool,
    gl_destroyed: bool,
    error: Option<String>,
}

impl VideoExportGpu {
    fn new(mut plan: VideoAudioPlan, request: VideoExportRequest) -> Self {
        let mut host = PartyGlHost::default();
        if request.semantic {
            host.reload_tags();
        }
        host.jump_preset(request.start_preset);
        if request.semantic && !request.auto_pick_start {
            host.keep_start_preset();
        }
        let adaptive = request.options.party_auto_advance
            && request.options.party_auto_advance_cadence() == PartyCadence::Semantic;
        let audio_bars = (request.semantic || adaptive)
            .then(|| bar_moods_from_frames(&plan.frames, plan.config.fps, plan.bpm));
        let size = [plan.config.width as i32, plan.config.height as i32];
        let dt = 1.0 / f64::from(plan.config.fps.max(1));
        let total_frames = plan.total_frames();
        let sample_map = plan.take_external_sample_map().or(request.sample_map);
        Self {
            host,
            plan: Some(plan),
            encoder: None,
            options: request.options,
            preset: request.start_preset,
            excluded_mask: request.excluded_mask,
            semantic: request.semantic,
            sample_map,
            audio_bars,
            size,
            dt,
            frame_index: 0,
            total_frames,
            target: None,
            done: false,
            gl_destroyed: false,
            error: None,
        }
    }

    fn take_encoder(&mut self) -> Option<VideoEncoder> {
        self.encoder
            .take()
            .or_else(|| self.plan.take().map(|plan| plan.encoder))
    }

    fn destroy_gl(&mut self, gl: &glow::Context) {
        if let Some(target) = self.target.take() {
            target.destroy(gl);
        }
        self.host.destroy(gl);
        self.gl_destroyed = true;
    }

    fn render_batch(&mut self, gl: &glow::Context) {
        if self.done {
            return;
        }
        let deadline = Instant::now() + BATCH_BUDGET;
        if let Err(error) = self.ensure_target(gl) {
            self.fail(gl, error);
            return;
        }
        while self.frame_index < self.total_frames && Instant::now() < deadline {
            match self.render_next_frame(gl) {
                Ok(true) => {}
                Ok(false) => return,
                Err(error) => {
                    self.fail(gl, error);
                    return;
                }
            }
        }
        if self.frame_index == self.total_frames {
            self.complete_gpu(gl);
        }
    }

    fn render_next_frame(&mut self, gl: &glow::Context) -> Result<bool, String> {
        let plan = self
            .plan
            .as_ref()
            .ok_or_else(|| "Video export plan is missing.".to_string())?;
        let Some(frame_buffer) = plan.encoder.try_take_buffer()? else {
            return Ok(false);
        };
        self.render_one_frame(gl, frame_buffer)?;
        self.frame_index += 1;
        Ok(true)
    }

    fn ensure_target(&mut self, gl: &glow::Context) -> Result<(), String> {
        if self.target.is_none() {
            // SAFETY: `ensure_target` runs inside the active GL 3.3 paint callback on this thread.
            let target = unsafe { ReadbackTarget::create(gl, self.size)? };
            self.target = Some(target);
        }
        Ok(())
    }

    fn render_one_frame(
        &mut self,
        gl: &glow::Context,
        frame_buffer: Vec<u8>,
    ) -> Result<(), String> {
        let plan = self
            .plan
            .as_ref()
            .ok_or_else(|| "Video export plan is missing.".to_string())?;
        let idx = self.frame_index;
        let beat = plan.beat_at(idx);
        let bands = &plan.frames[idx];
        let stage = PartyStageState {
            bands,
            beat: &beat,
            sample_map: self.sample_map.as_ref(),
            sections: &plan.sections,
            audio_bars: self.audio_bars.as_deref(),
            generation: 1,
            playing_mix: true,
            fullscreen: true,
            video_export_active: Some(true),
            unavailable_scenes: self.excluded_mask & super::shaders::LANDSCAPE_MASK,
        };
        let auto = AutoAdvanceConfig {
            enabled: self.options.party_auto_advance,
            cadence: self.options.party_auto_advance_cadence(),
            excluded_mask: self.excluded_mask,
            semantic: self.semantic,
        };
        let picture = Picture::of(&self.options);
        self.host
            .set_repeat_cooldown_seconds(self.options.party_repeat_cooldown_seconds);
        let uniform =
            self.host
                .prepare_offline_frame(&stage, &mut self.preset, auto, picture, self.dt);
        let target = self
            .target
            .as_mut()
            .ok_or_else(|| "Offscreen render target is missing.".to_string())?;
        self.host
            .render_offscreen(gl, self.size, &uniform, target.output.rgba.fbo)?;
        // SAFETY: The GL 3.3 context is current and the encoder supplied a full NV12 buffer.
        unsafe { target.capture_frame(gl, idx, &plan.encoder, frame_buffer) }
    }

    fn complete_gpu(&mut self, gl: &glow::Context) {
        let drain_result = match (&mut self.target, &self.plan) {
            (Some(target), Some(plan)) => {
                // SAFETY: The GL 3.3 context is current and `target` holds live PBO handles until
                // `destroy_gl`.
                unsafe { target.drain_pending(gl, &plan.encoder) }
            }
            _ => Ok(()),
        };
        self.destroy_gl(gl);
        self.encoder = self.plan.take().map(|plan| plan.encoder);
        if let Err(error) = drain_result {
            self.error = Some(error);
        }
        self.done = true;
    }

    fn fail(&mut self, gl: &glow::Context, error: String) {
        self.destroy_gl(gl);
        self.encoder = self.plan.take().map(|plan| plan.encoder);
        self.error = Some(error);
        self.done = true;
    }
}

struct ReadbackTarget {
    output: VideoTarget,
    pbos: [glow::Buffer; 2],
    pending: Option<(usize, Vec<u8>)>,
}

impl ReadbackTarget {
    unsafe fn create(gl: &glow::Context, size: [i32; 2]) -> Result<Self, String> {
        // SAFETY: Caller guarantees an active GL 3.3 context; saved bindings are restored before
        // returning.
        unsafe {
            clear_gl_errors(gl);
            let prev_read = bound_framebuffer(gl, glow::READ_FRAMEBUFFER_BINDING);
            let prev_draw = bound_framebuffer(gl, glow::DRAW_FRAMEBUFFER_BINDING);
            let prev_tex = bound_texture(gl);
            let prev_pack_buffer = bound_pack_buffer(gl);
            let prev_scissor = gl.is_enabled(glow::SCISSOR_TEST);
            let result = create_readback_objects(gl, size);
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, prev_pack_buffer);
            gl.bind_texture(glow::TEXTURE_2D, prev_tex);
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, prev_read);
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, prev_draw);
            if prev_scissor {
                gl.enable(glow::SCISSOR_TEST);
            } else {
                gl.disable(glow::SCISSOR_TEST);
            }
            if result.is_err() {
                clear_gl_errors(gl);
            }
            result
        }
    }

    unsafe fn capture_frame(
        &mut self,
        gl: &glow::Context,
        frame_index: usize,
        encoder: &VideoEncoder,
        next_buffer: Vec<u8>,
    ) -> Result<(), String> {
        let slot = frame_index % self.pbos.len();
        // SAFETY: The two PBOs alternate. Queue this read before copying the previous one.
        unsafe {
            self.read_into_pbo(gl, slot)?;
            self.drain_pending(gl, encoder)?;
        }
        self.pending = Some((slot, next_buffer));
        Ok(())
    }

    unsafe fn read_into_pbo(&self, gl: &glow::Context, slot: usize) -> Result<(), String> {
        // Each row has an even number of bytes, but it need not be a multiple of four.
        const PACK: [(u32, i32); 4] = [
            (glow::PACK_ALIGNMENT, 2),
            (glow::PACK_ROW_LENGTH, 0),
            (glow::PACK_SKIP_ROWS, 0),
            (glow::PACK_SKIP_PIXELS, 0),
        ];
        // SAFETY: The callback has a current GL 3.3 context. The PBO holds the entire RG8
        // target with tightly packed rows. Restore the caller's pixel store and bindings.
        unsafe {
            clear_gl_errors(gl);
            self.output.pack(gl);
            let prev_read = bound_framebuffer(gl, glow::READ_FRAMEBUFFER_BINDING);
            let prev_pack_buffer = bound_pack_buffer(gl);
            let saved = PACK.map(|(key, value)| {
                let old = gl.get_parameter_i32(key);
                gl.pixel_store_i32(key, value);
                (key, old)
            });
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(self.output.packed.fbo));
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, Some(self.pbos[slot]));
            gl.read_pixels(
                0,
                0,
                self.output.size[0],
                self.output.size[1],
                glow::RG,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::BufferOffset(0),
            );
            let error = gl.get_error();
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, prev_pack_buffer);
            for (key, value) in saved {
                gl.pixel_store_i32(key, value);
            }
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, prev_read);
            finish_readback(gl, error)
        }
    }

    unsafe fn drain_pending(
        &mut self,
        gl: &glow::Context,
        encoder: &VideoEncoder,
    ) -> Result<(), String> {
        let Some((prev_slot, mut buffer)) = self.pending.take() else {
            return Ok(());
        };
        // SAFETY: The export context and PBO are live. The encoder provided writable
        // storage for one frame. Never send recycled bytes if the copy failed.
        unsafe {
            clear_gl_errors(gl);
            let prev_pack_buffer = bound_pack_buffer(gl);
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, Some(self.pbos[prev_slot]));
            gl.get_buffer_sub_data(glow::PIXEL_PACK_BUFFER, 0, &mut buffer);
            let error = gl.get_error();
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, prev_pack_buffer);
            finish_readback(gl, error)?;
        }
        encoder.send_frame(buffer)
    }

    fn destroy(self, gl: &glow::Context) {
        // SAFETY: `destroy` runs while the owning GL context is current and deletes each owned
        // handle once.
        unsafe {
            for pbo in self.pbos {
                gl.delete_buffer(pbo);
            }
            self.output.destroy(gl);
        }
    }
}

unsafe fn create_readback_objects(
    gl: &glow::Context,
    size: [i32; 2],
) -> Result<ReadbackTarget, String> {
    // SAFETY: Caller guarantees an active GL 3.3 context; partial allocations are cleaned up on
    // error.
    unsafe {
        let output = VideoTarget::create(gl, size)?;
        let bytes = output.size[0] * output.size[1] * 2;
        let pbos = match create_pbo_pair(gl, bytes) {
            Ok(pbos) => pbos,
            Err(err) => {
                output.destroy(gl);
                return Err(err);
            }
        };
        Ok(ReadbackTarget {
            output,
            pbos,
            pending: None,
        })
    }
}

unsafe fn create_pbo_pair(gl: &glow::Context, bytes: i32) -> Result<[glow::Buffer; 2], String> {
    // SAFETY: Caller guarantees an active GL 3.3 context; the first PBO is deleted if the second
    // fails.
    unsafe {
        let first = create_pbo(gl, bytes)?;
        let second = match create_pbo(gl, bytes) {
            Ok(buf) => buf,
            Err(err) => {
                gl.delete_buffer(first);
                return Err(err);
            }
        };
        Ok([first, second])
    }
}

unsafe fn clear_gl_errors(gl: &glow::Context) {
    for _ in 0..16 {
        // SAFETY: Caller guarantees an active GL context on the current thread.
        if unsafe { gl.get_error() } == glow::NO_ERROR {
            break;
        }
    }
}

unsafe fn create_pbo(gl: &glow::Context, bytes: i32) -> Result<glow::Buffer, String> {
    // SAFETY: Caller guarantees an active GL 3.3 context; invalid or undersized buffers are
    // deleted on error.
    unsafe {
        clear_gl_errors(gl);
        let buf = gl.create_buffer()?;
        gl.bind_buffer(glow::PIXEL_PACK_BUFFER, Some(buf));
        gl.buffer_data_size(glow::PIXEL_PACK_BUFFER, bytes, glow::STREAM_READ);
        let error = gl.get_error();
        let allocated = gl.get_buffer_parameter_i32(glow::PIXEL_PACK_BUFFER, glow::BUFFER_SIZE);
        if error != glow::NO_ERROR || allocated != bytes {
            gl.delete_buffer(buf);
            clear_gl_errors(gl);
            return Err(format!(
                "Cannot allocate video readback buffer ({allocated} of {bytes} bytes)."
            ));
        }
        Ok(buf)
    }
}

unsafe fn finish_readback(gl: &glow::Context, error: u32) -> Result<(), String> {
    if error == glow::NO_ERROR {
        Ok(())
    } else {
        // SAFETY: Caller guarantees an active GL context on the current thread.
        unsafe { clear_gl_errors(gl) };
        Err(format!(
            "Cannot read the video frame (OpenGL {error:#06x})."
        ))
    }
}

unsafe fn bound_framebuffer(gl: &glow::Context, binding: u32) -> Option<glow::Framebuffer> {
    // SAFETY: Caller guarantees an active GL context and a valid framebuffer binding query enum.
    let id = unsafe { gl.get_parameter_i32(binding) } as u32;
    NonZeroU32::new(id).map(glow::NativeFramebuffer)
}

unsafe fn bound_texture(gl: &glow::Context) -> Option<glow::Texture> {
    // SAFETY: Caller guarantees an active GL context on the current thread.
    let id = unsafe { gl.get_parameter_i32(glow::TEXTURE_BINDING_2D) } as u32;
    NonZeroU32::new(id).map(glow::NativeTexture)
}

unsafe fn bound_pack_buffer(gl: &glow::Context) -> Option<glow::Buffer> {
    // SAFETY: Caller guarantees an active GL context on the current thread.
    let id = unsafe { gl.get_parameter_i32(glow::PIXEL_PACK_BUFFER_BINDING) } as u32;
    NonZeroU32::new(id).map(glow::NativeBuffer)
}

#[cfg(all(test, windows))]
#[path = "video_export/lifecycle_tests.rs"]
mod lifecycle_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::mpsc, time::Duration};

    #[test]
    fn dropping_state_joins_video_finalizer() {
        let (sender, receiver) = mpsc::channel();
        let worker = thread::spawn(move || {
            thread::sleep(Duration::from_millis(10));
            let _ = sender.send(());
        });
        let state = VideoExportState {
            phase: Phase::Finishing {
                receiver: mpsc::channel().1,
                thread: Some(worker),
                output: PathBuf::new(),
                total_frames: 0,
            },
            last_progress: None,
        };

        drop(state);

        assert!(receiver.try_recv().is_ok());
    }

    #[test]
    fn export_progress_reports_fractions_labels_and_cancel_availability() {
        let out = PathBuf::from("song.mp4");
        let prep = VideoExportProgress {
            stage: VideoExportStage::Preparing,
            output: out.clone(),
        };
        assert_eq!(prep.fraction(), None);
        assert!(prep.can_cancel());
        assert!(prep.label().contains("Preparing"));

        let mid = VideoExportProgress {
            stage: VideoExportStage::Rendering {
                frame: 50,
                total: 200,
            },
            output: out.clone(),
        };
        assert_eq!(mid.fraction(), Some(0.25));
        assert!(mid.can_cancel());
        assert_eq!(mid.label(), "Rendering frames: 25% (50 / 200)");

        let done = VideoExportProgress {
            stage: VideoExportStage::Finalizing,
            output: out,
        };
        assert_eq!(done.fraction(), None);
        assert!(!done.can_cancel());
        assert!(done.label().contains("Finalizing"));

        let cancelling = VideoExportProgress {
            stage: VideoExportStage::Cancelling,
            output: PathBuf::from("song.mp4"),
        };
        assert_eq!(cancelling.fraction(), None);
        assert!(!cancelling.can_cancel());
        assert!(cancelling.label().contains("Cancelling"));
    }

    #[test]
    fn cancelling_idle_or_finishing_export_leaves_state_consistent() {
        let ctx = egui::Context::default();
        let mut idle = VideoExportState::default();
        assert!(!idle.cancel(&ctx));
        assert!(idle.progress().is_none());

        let mut finishing = VideoExportState {
            phase: Phase::Finishing {
                receiver: mpsc::channel().1,
                thread: None,
                output: PathBuf::from("clip.mp4"),
                total_frames: 120,
            },
            last_progress: None,
        };
        assert!(!finishing.cancel(&ctx));
        assert_eq!(
            finishing.progress().map(|p| p.stage),
            Some(VideoExportStage::Finalizing)
        );
    }
}
