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

    fn render_first_frame(&mut self, gl: &glow::Context) -> Arc<Mutex<VideoExportGpu>> {
        self.await_renderer();
        let Phase::Rendering { gpu, .. } = &self.state.phase else {
            unreachable!()
        };
        let mut pass = gpu.lock().unwrap();
        pass.ensure_target(gl).unwrap();
        assert!(pass.render_next_frame(gl).unwrap());
        drop(pass);
        Arc::clone(gpu)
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
        let gpu = job.render_first_frame(gl);
        let mut painter = Painter::new(Arc::clone(gl), "", None, false).unwrap();
        let (targets, program, vao, pbos) = {
            let pass = gpu.lock().unwrap();
            let target = pass.target.as_ref().unwrap();
            assert!(target.pending.is_some());
            let targets = [&target.output.rgba, &target.output.packed].map(|t| (t.fbo, t.tex));
            let program = target.output.program;
            let vao = target.output.vao;
            let pbos = target.pbos;
            drop(pass);
            (targets, program, vao, pbos)
        };
        // SAFETY: `render_first_frame` compiled `program` in this context.
        assert!(unsafe { gl.is_program(program) });
        assert_eq!(
            job.stage(),
            VideoExportStage::Rendering { frame: 1, total: 6 }
        );
        assert!(job.state.cancel(&job.ctx));
        assert_eq!(job.stage(), VideoExportStage::Cancelling);
        assert!(matches!(job.paint(&mut painter), VideoExportEvent::None));
        assert!(gpu.lock().unwrap().gl_destroyed);
        for (fbo, tex) in targets {
            // SAFETY: `with_gl` keeps this context current for both deletion checks.
            unsafe {
                assert!(!gl.is_framebuffer(fbo));
                assert!(!gl.is_texture(tex));
            }
        }
        // SAFETY: `with_gl` keeps this context current; binding a deleted VAO in GL 3.3 core
        // reports `INVALID_OPERATION`.
        unsafe {
            assert!(!gl.is_program(program));
            gl.bind_vertex_array(Some(vao));
            assert_eq!(gl.get_error(), glow::INVALID_OPERATION);
        }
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
fn failed_readback_does_not_publish_recycled_pixels() {
    with_gl(|gl| {
        let mut job = Job::start(true, false);
        let gpu = job.render_first_frame(gl);
        let mut pass = gpu.lock().unwrap();
        let first = pass.target.as_ref().unwrap().pbos[0];
        // SAFETY: This private context owns the first frame's PBO. Replace its storage
        // with one byte so GL rejects the pending full-frame copy.
        unsafe {
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, Some(first));
            gl.buffer_data_size(glow::PIXEL_PACK_BUFFER, 1, glow::STREAM_READ);
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, None);
        }
        pass.complete_gpu(gl);
        assert!(pass.gl_destroyed);
        drop(pass);
        let VideoExportEvent::Finished(Err(error)) = job.state.poll(&job.ctx) else {
            panic!("Expected a readback failure");
        };
        assert!(error.contains("Cannot read the video frame"), "{error}");
        job.assert_preserved();

        // A stale GL error from an earlier caller must not poison final-frame readback.
        let mut valid = Job::start(true, false);
        let valid_gpu = valid.render_first_frame(gl);
        // SAFETY: Inject stale errors on the shared GL context before draining the pending frame.
        unsafe {
            gl.enable(u32::MAX);
            gl.enable(u32::MAX);
        }
        let mut valid_pass = valid_gpu.lock().unwrap();
        valid_pass.complete_gpu(gl);
        assert!(valid_pass.error.is_none(), "{:?}", valid_pass.error);
        drop(valid_pass);
        // SAFETY: `complete_gpu` cleared the stale errors and completed cleanly.
        assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
        assert!(matches!(
            valid.state.poll(&valid.ctx),
            VideoExportEvent::Status(text) if text == "Finalizing video…"
        ));
        assert!(matches!(
            valid.worker_event(),
            VideoExportEvent::Finished(Ok(_))
        ));
        valid.assert_clean();
    });
}

#[test]
fn nv12_readback_preserves_rows_bt709_color_and_shared_pack_state() {
    with_gl(|gl| {
        const W: usize = 66;
        const H: usize = 70;
        const SIZE: [i32; 2] = [W as i32, H as i32];
        let red = [255, 0, 0, 255];
        let green = [0, 255, 0, 255];
        let blue = [0, 0, 255, 255];
        let white = [255; 4];
        let mut pixels = vec![[0, 0, 0, 255]; W * H];
        for row in &mut pixels.as_chunks_mut::<W>().0[..2] {
            row[..8].copy_from_slice(&[red, red, green, green, blue, blue, white, white]);
        }
        pixels[8..10].copy_from_slice(&[red, green]);
        pixels[W + 8..W + 10].copy_from_slice(&[blue, white]);
        pixels[(H - 2) * W..].fill(blue);

        let mut frame = vec![0; W * H * 3 / 2];
        // SAFETY: This private GL context is current. The upload and PBO match the
        // dimensions of their targets. All allocated objects are released here.
        unsafe {
            let target = ReadbackTarget::create(gl, SIZE).unwrap();
            gl.bind_texture(glow::TEXTURE_2D, Some(target.output.rgba.tex));
            gl.tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                0,
                0,
                SIZE[0],
                SIZE[1],
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(pixels.as_flattened())),
            );
            gl.enable(glow::BLEND);
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(1, 1, 3, 5);
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, Some(target.pbos[1]));
            let stores = [
                (glow::PACK_ALIGNMENT, 8),
                (glow::PACK_ROW_LENGTH, 100),
                (glow::PACK_SKIP_PIXELS, 7),
                (glow::PACK_SKIP_ROWS, 1),
            ];
            for (key, value) in stores {
                gl.pixel_store_i32(key, value);
            }
            target.read_into_pbo(gl, 0).unwrap();
            assert!(gl.is_enabled(glow::BLEND) && gl.is_enabled(glow::SCISSOR_TEST));
            assert_eq!(bound_pack_buffer(gl), Some(target.pbos[1]));
            for (key, value) in stores {
                assert_eq!(gl.get_parameter_i32(key), value);
            }
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, Some(target.pbos[0]));
            gl.get_buffer_sub_data(glow::PIXEL_PACK_BUFFER, 0, &mut frame);
            target.destroy(gl);
        }
        let (y, uv) = frame.split_at(W * H);
        assert_eq!(&y[..10], &[63, 63, 173, 173, 32, 32, 235, 235, 63, 173]);
        assert_eq!(&y[W + 8..W + 10], &[32, 235]);
        assert!(y[2 * W..(H - 2) * W].iter().all(|&v| v == 16));
        assert!(y[(H - 2) * W..].iter().all(|&v| v == 32));
        // The first sample clamps at the left edge. Each later pair is centered
        // on the first column of its block and averaged between the two rows.
        let expected = [102, 240, 57, 80, 190, 95, 156, 125, 139, 141, 117, 115];
        for (&actual, value) in uv.iter().zip(expected) {
            assert!(actual.abs_diff(value) <= 1, "{actual} vs {value}");
        }
        assert!(uv[W..uv.len() - W].iter().all(|&v| v == 128));
        assert_eq!(&uv[uv.len() - W..], [240, 118].repeat(W / 2));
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

            // Failed offscreen target allocation must also clear GL errors and restore bindings.
            assert!(ReadbackTarget::create(gl, [-2, 72]).is_err());
            assert_eq!(gl.get_error(), glow::NO_ERROR);
        }
    });
}
