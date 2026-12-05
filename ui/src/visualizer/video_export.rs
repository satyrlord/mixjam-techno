//! Offscreen GPU runner for frame-accurate Party Visualizer video export.
//!
//! Renders each frame at the requested output size into a dedicated `RGBA8`
//! framebuffer with double-buffered pixel buffer objects (PBOs), completely
//! independent of the main window, Visualizer window, and application UI.

use super::party::{FboTarget, PartyGlHost, PartyStageState, Picture, create_rgba_target};
use super::schedule_background_gl;
use super::sequencer::AutoAdvanceConfig;
use eframe::egui;
use eframe::egui_glow::glow;
use eframe::glow::HasContext as _;
use mixjam_techno::application::{
    VideoAudioPlan, VideoEncoder, VideoExportPrep, options::VisualizerOptions,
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
        options: VisualizerOptions,
        start_preset: usize,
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
}

impl VideoExportState {
    pub(super) fn is_active(&self) -> bool {
        !matches!(self.phase, Phase::Idle)
    }

    pub(super) fn start(
        &mut self,
        prep: VideoExportPrep,
        options: VisualizerOptions,
        start_preset: usize,
    ) -> Result<(), String> {
        if self.is_active() {
            return Err("Wait for the current video export to finish.".into());
        }
        self.phase = Phase::Preparing {
            prep,
            options,
            start_preset,
        };
        self.last_progress = None;
        Ok(())
    }

    pub(super) fn destroy_gl(&mut self, gl: &glow::Context) {
        if let Phase::Rendering { gpu, .. } = &self.phase
            && let Ok(mut guard) = gpu.lock()
        {
            guard.destroy_gl(gl);
        }
        self.join_finalizer();
        self.phase = Phase::Idle;
    }

    fn join_finalizer(&mut self) {
        if let Phase::Finishing { thread, .. } = &mut self.phase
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
        }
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
        let Phase::Preparing {
            options,
            start_preset,
            ..
        } = std::mem::take(&mut self.phase)
        else {
            return VideoExportEvent::None;
        };
        match result {
            Ok(plan) => self.begin_rendering(ctx, plan, options, start_preset),
            Err(error) => VideoExportEvent::Finished(Err(format!("Cannot export video: {error}"))),
        }
    }

    fn begin_rendering(
        &mut self,
        ctx: &egui::Context,
        plan: VideoAudioPlan,
        options: VisualizerOptions,
        start_preset: usize,
    ) -> VideoExportEvent {
        let output = plan.config.output.clone();
        let total_frames = plan.total_frames();
        let gpu = Arc::new(Mutex::new(VideoExportGpu::new(plan, options, start_preset)));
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
        self.join_finalizer();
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
    size: [i32; 2],
    dt: f64,
    frame_index: usize,
    total_frames: usize,
    target: Option<ReadbackTarget>,
    done: bool,
    error: Option<String>,
}

impl VideoExportGpu {
    fn new(plan: VideoAudioPlan, options: VisualizerOptions, start_preset: usize) -> Self {
        let mut host = PartyGlHost::default();
        host.jump_preset(start_preset);
        let size = [plan.config.width as i32, plan.config.height as i32];
        let dt = 1.0 / f64::from(plan.config.fps.max(1));
        let total_frames = plan.total_frames();
        Self {
            host,
            plan: Some(plan),
            encoder: None,
            options,
            preset: start_preset,
            size,
            dt,
            frame_index: 0,
            total_frames,
            target: None,
            done: false,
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
            self.target = Some(unsafe { ReadbackTarget::create(gl, self.size)? });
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
            generation: 1,
            playing_mix: true,
            fullscreen: true,
        };
        let auto = AutoAdvanceConfig {
            enabled: self.options.party_auto_advance,
            sections: self.options.party_auto_advance_sections,
            bars: self.options.party_auto_advance_bars,
        };
        let picture = Picture::of(&self.options);
        let uniform =
            self.host
                .prepare_offline_frame(&stage, &mut self.preset, auto, picture, self.dt);
        let target = self
            .target
            .as_mut()
            .ok_or_else(|| "Offscreen render target is missing.".to_string())?;
        self.host
            .render_offscreen(gl, self.size, &uniform, target.output.fbo)?;
        unsafe { target.capture_frame(gl, idx, &plan.encoder, frame_buffer) }
    }

    fn complete_gpu(&mut self, gl: &glow::Context) {
        let drain_result = match (&mut self.target, &self.plan) {
            (Some(target), Some(plan)) => unsafe { target.drain_pending(gl, &plan.encoder) },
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
    output: FboTarget,
    pbos: [glow::Buffer; 2],
    size: [i32; 2],
    pending: Option<(usize, Vec<u8>)>,
}

impl ReadbackTarget {
    unsafe fn create(gl: &glow::Context, size: [i32; 2]) -> Result<Self, String> {
        let prev_read = unsafe { bound_framebuffer(gl, glow::READ_FRAMEBUFFER_BINDING) };
        let prev_draw = unsafe { bound_framebuffer(gl, glow::DRAW_FRAMEBUFFER_BINDING) };
        let prev_tex = unsafe { bound_texture(gl) };
        let prev_pack_buffer = unsafe { bound_pack_buffer(gl) };
        let prev_scissor = unsafe { gl.is_enabled(glow::SCISSOR_TEST) };
        let result = unsafe { create_readback_objects(gl, size) };
        unsafe {
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, prev_pack_buffer);
            gl.bind_texture(glow::TEXTURE_2D, prev_tex);
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, prev_read);
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, prev_draw);
            if prev_scissor {
                gl.enable(glow::SCISSOR_TEST);
            } else {
                gl.disable(glow::SCISSOR_TEST);
            }
        }
        result
    }

    unsafe fn capture_frame(
        &mut self,
        gl: &glow::Context,
        frame_index: usize,
        encoder: &VideoEncoder,
        next_buffer: Vec<u8>,
    ) -> Result<(), String> {
        let slot = frame_index % 2;
        let prev_read = unsafe { bound_framebuffer(gl, glow::READ_FRAMEBUFFER_BINDING) };
        let prev_pack_buffer = unsafe { bound_pack_buffer(gl) };
        let prev_pack_alignment = unsafe { gl.get_parameter_i32(glow::PACK_ALIGNMENT) };
        let result = unsafe {
            gl.pixel_store_i32(glow::PACK_ALIGNMENT, 4);
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(self.output.fbo));
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, Some(self.pbos[slot]));
            gl.read_pixels(
                0,
                0,
                self.size[0],
                self.size[1],
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::BufferOffset(0),
            );
            let pending = self.pending.replace((slot, next_buffer));
            if let Some((prev_slot, prev_buffer)) = pending {
                read_pbo_and_send(gl, self.pbos[prev_slot], encoder, prev_buffer)
            } else {
                Ok(())
            }
        };
        unsafe {
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, prev_pack_buffer);
            gl.pixel_store_i32(glow::PACK_ALIGNMENT, prev_pack_alignment);
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, prev_read);
        }
        result
    }

    unsafe fn drain_pending(
        &mut self,
        gl: &glow::Context,
        encoder: &VideoEncoder,
    ) -> Result<(), String> {
        let Some((prev_slot, buffer)) = self.pending.take() else {
            return Ok(());
        };
        let prev_pack_buffer = unsafe { bound_pack_buffer(gl) };
        let result = unsafe { read_pbo_and_send(gl, self.pbos[prev_slot], encoder, buffer) };
        unsafe { gl.bind_buffer(glow::PIXEL_PACK_BUFFER, prev_pack_buffer) };
        result
    }

    fn destroy(self, gl: &glow::Context) {
        unsafe {
            for pbo in self.pbos {
                gl.delete_buffer(pbo);
            }
            gl.delete_framebuffer(self.output.fbo);
            gl.delete_texture(self.output.tex);
        }
    }
}

unsafe fn create_readback_objects(
    gl: &glow::Context,
    size: [i32; 2],
) -> Result<ReadbackTarget, String> {
    unsafe {
        let output = create_rgba_target(gl, size)?;
        let bytes = size[0] * size[1] * 4;
        let pbos = match create_pbo_pair(gl, bytes) {
            Ok(pbos) => pbos,
            Err(err) => {
                gl.delete_framebuffer(output.fbo);
                gl.delete_texture(output.tex);
                return Err(err);
            }
        };
        Ok(ReadbackTarget {
            output,
            pbos,
            size,
            pending: None,
        })
    }
}

unsafe fn create_pbo_pair(gl: &glow::Context, bytes: i32) -> Result<[glow::Buffer; 2], String> {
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

unsafe fn create_pbo(gl: &glow::Context, bytes: i32) -> Result<glow::Buffer, String> {
    unsafe {
        let buf = gl.create_buffer()?;
        gl.bind_buffer(glow::PIXEL_PACK_BUFFER, Some(buf));
        gl.buffer_data_size(glow::PIXEL_PACK_BUFFER, bytes, glow::STREAM_READ);
        let allocated = gl.get_buffer_parameter_i32(glow::PIXEL_PACK_BUFFER, glow::BUFFER_SIZE);
        if allocated != bytes {
            gl.delete_buffer(buf);
            return Err(format!(
                "Cannot allocate video readback buffer ({allocated} of {bytes} bytes)."
            ));
        }
        Ok(buf)
    }
}

unsafe fn read_pbo_and_send(
    gl: &glow::Context,
    pbo: glow::Buffer,
    encoder: &VideoEncoder,
    mut frame: Vec<u8>,
) -> Result<(), String> {
    unsafe {
        gl.bind_buffer(glow::PIXEL_PACK_BUFFER, Some(pbo));
        gl.get_buffer_sub_data(glow::PIXEL_PACK_BUFFER, 0, &mut frame);
    }
    encoder.send_frame(frame)
}

unsafe fn bound_framebuffer(gl: &glow::Context, binding: u32) -> Option<glow::Framebuffer> {
    let id = unsafe { gl.get_parameter_i32(binding) } as u32;
    NonZeroU32::new(id).map(glow::NativeFramebuffer)
}

unsafe fn bound_texture(gl: &glow::Context) -> Option<glow::Texture> {
    let id = unsafe { gl.get_parameter_i32(glow::TEXTURE_BINDING_2D) } as u32;
    NonZeroU32::new(id).map(glow::NativeTexture)
}

unsafe fn bound_pack_buffer(gl: &glow::Context) -> Option<glow::Buffer> {
    let id = unsafe { gl.get_parameter_i32(glow::PIXEL_PACK_BUFFER_BINDING) } as u32;
    NonZeroU32::new(id).map(glow::NativeBuffer)
}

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
}
