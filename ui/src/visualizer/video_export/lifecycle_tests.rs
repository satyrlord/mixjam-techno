//! Real preparation, egui callbacks, pixel readback, and encoder publication.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "Windows-only test harness module gated by cfg(all(test, windows))"
)]
use super::*;
use crate::visualizer::gl_tests::with_gl;
use eframe::egui_glow::Painter;
use mixjam_techno::{
    application::{Pcm, Project, Session, VideoExportConfig},
    library::Library,
    test_folder::TestFolder,
};
use std::fs;

struct Job {
    ctx: egui::Context,
    state: VideoExportState,
    output: PathBuf,
    folder: TestFolder,
}

impl Job {
    fn start(replace: bool, invalid_audio: bool) -> Self {
        let folder = TestFolder::new("visualizer-export");
        let output = folder.join("result.mp4");
        let audio = folder.join("audio.wav");
        if invalid_audio {
            fs::write(&audio, b"truncated WAV").unwrap();
        } else {
            let samples = (0..22050)
                .map(|n| 0.3 * (n as f32 * std::f32::consts::TAU / 100.0).sin())
                .collect();
            Pcm {
                samples,
                channels: 1,
                sample_rate: 44100,
            }
            .write_wav(&audio)
            .unwrap();
        }
        let session = Session::headless(Arc::new(Library::empty()), Project::default())
            .unwrap()
            .with_settings_root(folder.join("settings"));
        let config = VideoExportConfig {
            output: output.clone(),
            audio: Some(audio),
            width: 256,
            height: 144,
            fps: 12,
        };
        if replace {
            fs::write(&output, b"previous video").unwrap();
        }
        let prep = session
            .prepare_video_export_with_replacement(config, replace)
            .unwrap();
        let request = VideoExportRequest {
            options: VisualizerOptions::default(),
            start_preset: 1,
            excluded_mask: 0,
            semantic: false,
            auto_pick_start: false,
            sample_map: None,
        };
        let mut state = VideoExportState::default();
        state.start(prep, request, output.clone()).unwrap();
        let ctx = egui::Context::default();
        let job = Self {
            ctx,
            state,
            output,
            folder,
        };
        assert_eq!(job.stage(), VideoExportStage::Preparing);
        job
    }

    fn stage(&self) -> VideoExportStage {
        let progress = self.state.progress().unwrap();
        assert_eq!(progress.output, self.output);
        progress.stage
    }

    fn assert_preserved(&self) {
        assert_eq!(fs::read(&self.output).unwrap(), b"previous video");
        self.assert_clean();
    }

    fn assert_clean(&self) {
        assert!(!self.state.is_active());
        assert!(self.state.progress().is_none());
        for entry in fs::read_dir(&self.folder).unwrap() {
            let path = entry.unwrap().path();
            assert!(
                path == self.output
                    || path == self.folder.join("audio.wav")
                    || path == self.folder.join("settings"),
                "staging file: {path:?}"
            );
        }
    }

    /// Poll workers outside the painter only when no GL callback is needed.
    fn worker_event(&mut self) -> VideoExportEvent {
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            assert!(Instant::now() < deadline, "stuck in {:?}", self.stage());
            match self.state.poll(&self.ctx) {
                VideoExportEvent::None => thread::sleep(Duration::from_millis(5)),
                event => return event,
            }
        }
    }

    fn await_renderer(&mut self) {
        match self.worker_event() {
            VideoExportEvent::Status(text) => assert!(text.contains("0 / 6 frames")),
            VideoExportEvent::Finished(result) => panic!("preparation failed: {result:?}"),
            VideoExportEvent::None => unreachable!(),
        }
        assert_eq!(
            self.stage(),
            VideoExportStage::Rendering { frame: 0, total: 6 }
        );
    }

    fn paint(&mut self, painter: &mut Painter) -> VideoExportEvent {
        let mut event = VideoExportEvent::None;
        let output = self.ctx.run(egui::RawInput::default(), |ctx| {
            event = self.state.poll(ctx);
        });
        let scale = output.pixels_per_point;
        let jobs = self.ctx.tessellate(output.shapes, scale);
        painter.paint_and_update_textures([256, 144], scale, &jobs, &output.textures_delta);
        event
    }

    fn render(&mut self, painter: &mut Painter) {
        let deadline = Instant::now() + Duration::from_secs(60);
        self.state.last_progress = None;
        assert!(
            matches!(self.paint(painter), VideoExportEvent::Status(text) if text.contains("0%"))
        );
        loop {
            assert!(Instant::now() < deadline, "stuck in {:?}", self.stage());
            match self.paint(painter) {
                VideoExportEvent::Finished(result) => panic!("render failed: {result:?}"),
                VideoExportEvent::Status(text) if text == "Finalizing video…" => break,
                _ => thread::sleep(Duration::from_millis(2)),
            }
        }
        assert_eq!(self.stage(), VideoExportStage::Finalizing);
        assert!(!self.state.cancel(&self.ctx));
    }
}

#[test]
fn malformed_audio_and_preparation_cancellation_keep_the_old_video() {
    let mut invalid = Job::start(true, true);
    assert!(
        matches!(invalid.worker_event(), VideoExportEvent::Finished(Err(error))
        if error.starts_with("Cannot export video:"))
    );
    invalid.assert_preserved();

    let mut job = Job::start(true, false);
    assert!(job.state.cancel(&job.ctx));
    assert_eq!(job.stage(), VideoExportStage::Cancelling);
    assert!(!job.state.cancel(&job.ctx));
    assert!(
        matches!(job.worker_event(), VideoExportEvent::Finished(Ok(text)) if text.contains("cancelled"))
    );
    job.assert_preserved();
}

#[test]
fn export_drains_the_last_frame_before_publishing_and_respects_new_destinations() {
    with_gl(|gl| {
        let mut painter = Painter::new(Arc::clone(gl), "", None, false).unwrap();
        for replace in [true, false] {
            let mut job = Job::start(replace, false);
            job.await_renderer();
            if !replace {
                // A file appeared after confirmation, while the encoder was staging.
                fs::write(&job.output, b"previous video").unwrap();
            }
            assert_eq!(fs::read(&job.output).unwrap(), b"previous video");
            job.render(&mut painter);
            let VideoExportEvent::Finished(result) = job.worker_event() else {
                panic!("no completion")
            };
            if replace {
                assert!(result.unwrap().contains("(6 frames)"));
                let bytes = fs::read(&job.output).unwrap();
                assert_eq!(&bytes[4..8], b"ftyp");
                assert!(bytes.windows(4).any(|tag| tag == b"moov"));
                job.assert_clean();
            } else {
                assert!(result.unwrap_err().contains("Cannot export video"));
                job.assert_preserved();
            }
        }
        painter.destroy();
    });
}

#[test]
fn cancelling_rendering_waits_for_gpu_and_encoder_cleanup() {
    with_gl(|gl| {
        let mut job = Job::start(true, false);
        job.await_renderer();
        let mut painter = Painter::new(Arc::clone(gl), "", None, false).unwrap();
        let Phase::Rendering { gpu, .. } = &job.state.phase else {
            unreachable!()
        };
        let gpu = Arc::clone(gpu);
        let (has_pending, fbo, pbos) = {
            let mut pass = gpu.lock().unwrap();
            pass.ensure_target(gl).unwrap();
            assert!(pass.render_next_frame(gl).unwrap());
            pass.target
                .as_ref()
                .map(|target| (target.pending.is_some(), target.output.fbo, target.pbos))
                .unwrap()
        };
        assert!(has_pending);
        assert_eq!(
            job.stage(),
            VideoExportStage::Rendering { frame: 1, total: 6 }
        );
        assert!(job.state.cancel(&job.ctx));
        assert_eq!(job.stage(), VideoExportStage::Cancelling);
        assert!(matches!(job.paint(&mut painter), VideoExportEvent::None));
        assert!(gpu.lock().unwrap().gl_destroyed);
        // SAFETY: `with_gl` keeps the GL 3.3 context current; `is_framebuffer` checks deletion.
        let fbo_live = unsafe { gl.is_framebuffer(fbo) };
        assert!(!fbo_live);
        for pbo in pbos {
            // SAFETY: The GL 3.3 context is current; `is_buffer` confirms each PBO was deleted.
            let pbo_live = unsafe { gl.is_buffer(pbo) };
            assert!(!pbo_live);
        }
        assert!(
            matches!(job.worker_event(), VideoExportEvent::Finished(Ok(text)) if text.contains("cancelled"))
        );
        job.assert_preserved();
        painter.destroy();
    });
}

#[test]
fn finalizer_failure_and_disconnect_are_terminal_and_preserve_the_destination() {
    for disconnect in [true, false] {
        let mut job = Job::start(true, true);
        job.state.stop_workers();
        let (sender, receiver) = mpsc::channel();
        job.state.phase = Phase::Finishing {
            receiver,
            thread: None,
            output: job.output.clone(),
            total_frames: 6,
        };
        assert!(matches!(job.state.poll(&job.ctx), VideoExportEvent::None));
        if !disconnect {
            sender.send(Err("encoder failed".into())).unwrap();
        }
        drop(sender);
        let VideoExportEvent::Finished(Err(error)) = job.state.poll(&job.ctx) else {
            panic!("no error")
        };
        let expected = if disconnect {
            "stopped unexpectedly"
        } else {
            "encoder failed"
        };
        assert!(error.contains(expected), "{error}");
        assert!(matches!(job.state.poll(&job.ctx), VideoExportEvent::None));
        job.assert_preserved();
    }
}

#[test]
fn failed_pbo_allocation_releases_buffers_and_clears_gl_errors() {
    with_gl(|gl| {
        // SAFETY: `with_gl` binds a current GL 3.3 context; allocated PBOs are deleted before
        // returning.
        unsafe {
            let error = create_pbo_pair(gl, -1).unwrap_err();
            assert!(
                error.contains("Cannot allocate video readback buffer"),
                "{error}"
            );
            assert_eq!(gl.get_error(), glow::NO_ERROR);

            // A stale error from an earlier caller must not poison a valid allocation.
            gl.enable(u32::MAX);
            assert_ne!(gl.get_error(), glow::NO_ERROR);
            gl.enable(u32::MAX);
            let pbos = create_pbo_pair(gl, 64).unwrap();
            assert_eq!(gl.get_error(), glow::NO_ERROR);
            for pbo in pbos {
                assert!(gl.is_buffer(pbo));
                gl.delete_buffer(pbo);
            }
        }
    });
}
