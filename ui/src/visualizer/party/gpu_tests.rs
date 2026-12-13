//! Exercise the real shader pipeline in a private context, without a desktop capture.
use super::*;
use crate::visualizer::gl_tests::with_gl;

const SIZE: [i32; 2] = [160, 90];

fn input() -> PartyUniformFrame {
    let mut frame = (*frame(&Arc::new(Mutex::new(PartyGlHost::default())), true)).clone();
    frame.fade = 1.0;
    frame.grain = 0.0;
    frame.active_preset = 0;
    frame
}

fn pixels(gl: &glow::Context, target: &FboTarget) -> Vec<u8> {
    let [width, height] = SIZE;
    let mut bytes = vec![0; (width * height * 4) as usize];
    unsafe {
        gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(target.fbo));
        gl.read_pixels(
            0,
            0,
            width,
            height,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelPackData::Slice(Some(&mut bytes)),
        );
    }
    bytes
}

fn lit(bytes: &[u8]) -> usize {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[..3].iter().any(|&v| v > 16))
        .count()
}

fn with_target(run: impl FnOnce(&glow::Context, &mut PartyGlHost, &FboTarget)) {
    with_gl(|gl| {
        let target = unsafe { create_rgba_target(gl, SIZE) }.unwrap();
        let mut host = PartyGlHost::default();
        run(gl, &mut host, &target);
        host.destroy(gl);
        unsafe {
            gl.delete_framebuffer(target.fbo);
            gl.delete_texture(target.tex);
        }
    });
}

#[test]
fn live_and_export_frames_have_opposite_row_order_and_restore_shared_state() {
    with_target(|gl, host, target| {
        let mut frame = input();
        frame.active_preset = 1;
        let viewport = Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(160.0, 90.0));
        let info = egui::PaintCallbackInfo {
            viewport,
            clip_rect: viewport,
            pixels_per_point: 1.0,
            screen_size_px: [160, 90],
        };
        unsafe {
            gl.viewport(3, 5, 42, 31);
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(7, 9, 17, 18);
            gl.enable(glow::BLEND);
            gl.blend_color(0.125, 0.25, 0.5, 1.0);
            gl.active_texture(glow::TEXTURE3);
            gl.bind_texture(glow::TEXTURE_2D, Some(target.tex));
        }
        let before = unsafe { GlStateBackup::capture(gl) };
        host.render(gl, &info, &frame);
        let live = pixels(gl, target);
        assert!(lit(&live) > 40);
        // A new generation starts with the same empty feedback as the live frame.
        frame.generation += 1;
        host.render_offscreen(gl, SIZE, &frame, target.fbo).unwrap();
        let exported = pixels(gl, target);
        let after = unsafe { GlStateBackup::capture(gl) };
        assert_eq!(before.viewport, after.viewport);
        assert_eq!(before.scissor_box, after.scissor_box);
        assert!(after.scissor_enabled && after.blend_enabled);
        assert_eq!(before.blend_color, after.blend_color);
        assert_eq!(before.active_texture, after.active_texture);
        assert_eq!(before.texture_2d_bindings, after.texture_2d_bindings);
        assert_eq!(before.draw_fbo, after.draw_fbo);
        assert_eq!(before.read_fbo, after.read_fbo);
        assert_eq!(before.program, after.program);
        assert_eq!(before.vao, after.vao);
        let row = SIZE[0] as usize * 4;
        let difference: usize = live
            .chunks_exact(row)
            .rev()
            .flatten()
            .zip(&exported)
            .map(|(a, b)| usize::from(a.abs_diff(*b)))
            .sum();
        assert!(
            difference < exported.len(),
            "flipped rows differ by {difference} in total"
        );
        frame.fade = 0.0;
        frame.grain = 0.05;
        host.render_offscreen(gl, SIZE, &frame, target.fbo).unwrap();
        assert_eq!(lit(&pixels(gl, target)), 0);
    });
}

#[test]
fn transitions_keep_history_during_resize_and_delete_retired_targets() {
    with_target(|gl, host, target| {
        let mut frame = input();
        frame.active_preset = 6;
        host.render_offscreen(gl, SIZE, &frame, target.fbo).unwrap();
        let landscape = pixels(gl, target);
        assert!(lit(&landscape) > 1000);
        assert_eq!(host.backdrop_size(6), [3840.0, 2160.0]);
        let resources = host.gl_res.as_ref().unwrap();
        let retired = resources.targets.ping_pong[0].fbo;
        let texture = resources.scene.presets[6].backdrop.as_ref().unwrap().color;
        let program = resources.scene.presets[6]
            .compiled
            .as_ref()
            .unwrap()
            .scene
            .program;
        frame.outgoing_preset = Some(6);
        frame.active_preset = 10;
        frame.passage = Passage::IntoGate;
        frame.blend = 0.5;
        frame.frame_blend = true;
        for _ in 0..2 {
            frame.time += 0.1;
            host.render_offscreen(gl, SIZE, &frame, target.fbo).unwrap();
        }
        assert_ne!(pixels(gl, target), landscape);
        frame.passage = Passage::OutOfTunnel;
        frame.outgoing_preset = Some(10);
        frame.active_preset = 6;
        frame.shutter = 0.0;
        host.render_offscreen(gl, SIZE, &frame, target.fbo).unwrap();
        frame.passage = Passage::Morph;
        frame.outgoing_snapshot_id = Some(9);
        frame.active_preset = 2;
        let resized = [128, 72];
        for index in 1..=4 {
            host.render_offscreen(gl, resized, &frame, target.fbo)
                .unwrap();
            let res = host.gl_res.as_ref().unwrap();
            assert_eq!(res.targets.size, if index < 4 { SIZE } else { resized });
            assert!(res.history);
            assert_eq!(res.crossfade.snapshot_id, Some(9));
        }
        assert!(!unsafe { gl.is_framebuffer(retired) });
        assert!(unsafe { gl.is_texture(texture) && gl.is_program(program) });
        host.destroy(gl);
        assert!(!host.has_gl_resources());
        assert!(!unsafe { gl.is_texture(texture) });
        assert!(!unsafe { gl.is_program(program) });
    });
}

#[test]
fn incomplete_targets_can_recover_on_reopen_and_failed_resize_keeps_the_picture() {
    with_target(|gl, host, target| {
        let mut frame = input();
        let invalid = [0, 72];
        let error = host
            .render_offscreen(gl, invalid, &frame, target.fbo)
            .unwrap_err();
        assert!(error.contains("Framebuffer"), "{error}");
        assert!(!host.has_gl_resources());
        assert_eq!(
            host.render_offscreen(gl, SIZE, &frame, target.fbo),
            Err(error)
        );
        frame.generation += 1;
        host.render_offscreen(gl, SIZE, &frame, target.fbo).unwrap();
        let res = host.gl_res.as_mut().unwrap();
        for _ in 0..5 {
            unsafe { res.ensure_size(gl, invalid) };
        }
        assert_eq!(res.failed_size, Some(invalid));
        assert_eq!(res.targets.size, SIZE);
        assert!(res.history);
        host.render_offscreen(gl, SIZE, &frame, target.fbo).unwrap();
        assert!(lit(&pixels(gl, target)) > 0);
    });
}

#[test]
fn cache_eviction_deletes_only_unprotected_backdrop_textures() {
    with_gl(|gl| {
        let mut host = PartyGlHost::default();
        host.ensure_resources(gl, 1, SIZE);
        let resources = host.gl_res.as_mut().unwrap();
        let base = resources.scene_objects.textures.len();
        let texels = || Texels {
            width: 4,
            height: 4,
            rgba: vec![128; 4 * 4 * 4],
        };
        // Fill the cache without decoding four large photographs.
        for id in 6..10 {
            let decoded = DecodedBackdrop {
                color: texels(),
                mask: texels(),
                depth: Some(texels()),
            };
            resources.upload_backdrop(gl, id, Ok(decoded), &[]);
        }
        let handles = |id: usize| {
            let textures = resources.scene.presets[id].backdrop.as_ref().unwrap();
            [textures.color, textures.mask, textures.depth.unwrap()]
        };
        let protected = handles(6);
        let retired = handles(7);
        assert_eq!(resources.scene_objects.textures.len(), base + 12);
        // Check before allocating the next texture. GL can reuse a deleted name.
        resources.evict_lru_backdrop_if_needed(gl, &[Some(6), Some(9), Some(14)]);
        assert!(resources.scene.presets[7].backdrop.is_none());
        assert_eq!(resources.scene_objects.textures.len(), base + 9);
        for texture in retired {
            assert!(!resources.scene_objects.textures.contains(&texture));
            assert!(!unsafe { gl.is_texture(texture) });
        }
        for texture in protected {
            assert!(resources.scene_objects.textures.contains(&texture));
            assert!(unsafe { gl.is_texture(texture) });
        }
        host.destroy(gl);
        for texture in protected {
            assert!(!unsafe { gl.is_texture(texture) });
        }
    });
}

#[test]
fn partial_shader_creation_releases_the_first_pass_on_compile_failure() {
    use super::super::gl_objects::create_all;
    with_gl(|gl| unsafe {
        let mut first = None;
        let result = create_all(gl, |objects| {
            first = Some(objects.program(
                gl,
                "#version 330 core\nout vec4 color;\nvoid main(){color=vec4(1.0);}",
            )?);
            objects.program(gl, "#version 330 core\ninvalid shader")
        });
        assert!(result.is_err());
        assert!(!gl.is_program(first.unwrap()));
    });
}
