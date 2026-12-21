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
    pixels_of(gl, target, SIZE)
}

fn pixels_of(gl: &glow::Context, target: &FboTarget, size: [i32; 2]) -> Vec<u8> {
    let [width, height] = size;
    let mut bytes = vec![0; (width * height * 4) as usize];
    // SAFETY: `gl` is current from `with_gl`, `target.fbo` is live, and `bytes` holds `width *
    // height * 4` RGBA8 bytes.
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
        // SAFETY: `with_gl` binds a current OpenGL 3.3 context on this thread.
        let target = unsafe { create_rgba_target(gl, SIZE) }.unwrap();
        let mut host = PartyGlHost::default();
        run(gl, &mut host, &target);
        host.destroy(gl);
        // SAFETY: The GL context is still current and `target` handles are deleted once.
        unsafe {
            gl.delete_framebuffer(target.fbo);
            gl.delete_texture(target.tex);
        }
    });
}

#[test]
fn dither_reaches_the_first_eight_bit_target_only_without_grain() {
    with_target(|gl, host, target| {
        let mut frame = input();
        let mut display = |grain| {
            frame.generation += 1;
            frame.grain = grain;
            host.render_offscreen(gl, SIZE, &frame, target.fbo).unwrap();
            pixels(gl, &host.gl_res.as_ref().unwrap().targets.display[0])
        };
        let dithered = display(0.0);
        let plain = display(0.05);
        let mut changed = 0;
        for (a, b) in dithered.into_iter().zip(plain) {
            assert!(a.abs_diff(b) <= 1);
            changed += usize::from(a != b);
        }
        assert!(changed > 100, "only {changed} dithered channel values");
    });
}

#[test]
fn noise_upload_preserves_the_callers_volume_textures() {
    with_target(|gl, host, target| {
        let sentinels = [glow::TEXTURE0, glow::TEXTURE6].map(|unit| {
            // SAFETY: `with_target` provides a current OpenGL 3.3 context; each sentinel texture
            // is deleted below.
            unsafe {
                let texture = gl.create_texture().unwrap();
                gl.active_texture(unit);
                gl.bind_texture(glow::TEXTURE_3D, Some(texture));
                (unit, texture)
            }
        });
        host.render_offscreen(gl, SIZE, &input(), target.fbo)
            .unwrap();
        for (unit, texture) in sentinels {
            // SAFETY: The GL context is still current and each sentinel `texture` is live until
            // deleted here.
            unsafe {
                gl.active_texture(unit);
                let bound = gl.get_parameter_i32(glow::TEXTURE_BINDING_3D);
                gl.delete_texture(texture);
                assert_eq!(
                    bound as u32,
                    texture.0.get(),
                    "unit {}",
                    unit - glow::TEXTURE0
                );
            }
        }
    });
}

#[test]
fn thunderclouds_limit_lightning_at_300_bpm() {
    with_target(|gl, host, target| {
        let mut frame = input();
        frame.active_preset = 71;
        // Hold the cloud field still to isolate beat-driven illumination.
        let mut brightness = |beat: usize, phase: f32| {
            frame.beat_index = beat as f32;
            frame.beat_phase = phase;
            host.render_offscreen(gl, SIZE, &frame, target.fbo).unwrap();
            let rgb = pixels(gl, target);
            let (pixels, _) = rgb.as_chunks::<4>();
            let sum: usize = pixels.iter().map(|p| usize::from(p[1])).sum();
            sum as f32 / (SIZE[0] * SIZE[1]) as f32
        };
        let pulses = (0..5)
            .filter(|&beat| brightness(beat, 0.0) - brightness(beat, 0.75) > 5.0)
            .count();
        assert!((1..=3).contains(&pulses), "{pulses} pulses in one second");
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
        // SAFETY: `with_target` provides a current GL 3.3 context and `target.tex` is a live
        // texture.
        unsafe {
            gl.viewport(3, 5, 42, 31);
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(7, 9, 17, 18);
            gl.enable(glow::BLEND);
            gl.blend_color(0.125, 0.25, 0.5, 1.0);
            gl.active_texture(glow::TEXTURE3);
            gl.bind_texture(glow::TEXTURE_2D, Some(target.tex));
        }
        // SAFETY: The GL 3.3 context is current on this thread.
        let before = unsafe { GlStateBackup::capture(gl) };
        host.render(gl, &info, &frame);
        let live = pixels(gl, target);
        assert!(lit(&live) > 40);
        // A new generation starts with the same empty feedback as the live frame.
        frame.generation += 1;
        host.render_offscreen(gl, SIZE, &frame, target.fbo).unwrap();
        let exported = pixels(gl, target);
        // SAFETY: The GL 3.3 context is still current on this thread.
        let after = unsafe { GlStateBackup::capture(gl) };
        assert_eq!(before.viewport, after.viewport);
        assert_eq!(before.scissor_box, after.scissor_box);
        assert!(after.scissor_enabled && after.blend_enabled);
        assert_eq!(before.blend_color, after.blend_color);
        assert_eq!(before.active_texture, after.active_texture);
        assert_eq!(before.texture_2d_bindings, after.texture_2d_bindings);
        assert_eq!(before.texture_3d_binding, after.texture_3d_binding);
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
        // SAFETY: The GL context is current; `is_*` safely checks object liveness before and
        // after destroy.
        let (retired_live, assets_live) = unsafe {
            (
                gl.is_framebuffer(retired),
                gl.is_texture(texture) && gl.is_program(program),
            )
        };
        assert!(!retired_live);
        assert!(assets_live);
        host.destroy(gl);
        assert!(!host.has_gl_resources());
        // SAFETY: The GL context is still current; `is_*` confirms handles were deleted by
        // `destroy`.
        let (texture_live, program_live) =
            unsafe { (gl.is_texture(texture), gl.is_program(program)) };
        assert!(!texture_live);
        assert!(!program_live);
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
            // SAFETY: `with_target` provides a current GL 3.3 context on this thread.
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
fn backdrop_refresh_retries_decode_in_the_same_window() {
    with_gl(|gl| {
        let mut host = PartyGlHost::default();
        host.ensure_resources(gl, 1, SIZE);
        host.gl_res.as_mut().unwrap().scene.presets[14].backdrop_error = Some("old".into());
        host.invalidate_backdrops();
        host.ensure_resources(gl, 1, SIZE);
        assert!(
            host.gl_res.as_ref().unwrap().scene.presets[14]
                .wanted_backdrop()
                .is_some()
        );
        host.destroy(gl);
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
            // SAFETY: The GL context is current; `is_texture` checks that eviction deleted
            // `texture`.
            let is_live = unsafe { gl.is_texture(texture) };
            assert!(!is_live);
        }
        for texture in protected {
            assert!(resources.scene_objects.textures.contains(&texture));
            // SAFETY: The GL context is current; `is_texture` verifies the protected texture
            // stays live.
            let is_live = unsafe { gl.is_texture(texture) };
            assert!(is_live);
        }
        host.destroy(gl);
        for texture in protected {
            // SAFETY: The GL context is current; `is_texture` checks that `destroy` deleted
            // `texture`.
            let is_live = unsafe { gl.is_texture(texture) };
            assert!(!is_live);
        }
    });
}

#[test]
fn partial_shader_creation_releases_the_first_pass_on_compile_failure() {
    use super::super::gl_objects::create_all;
    with_gl(|gl| {
        // SAFETY: `with_gl` binds a current GL 3.3 context; `create_all` cleans up partial
        // allocations on error.
        unsafe {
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
        }
    });
}

#[test]
fn all_abstract_and_3d_presets_compile_render_and_animate() {
    use crate::visualizer::shaders::ABSTRACT_3D_CYCLE;
    const VIEW_SIZE: [i32; 2] = [320, 180];
    with_gl(|gl| {
        // SAFETY: `with_gl` binds a current GL 3.3 context on this thread.
        let target = unsafe { create_rgba_target(gl, VIEW_SIZE) }.unwrap();
        let mut host = PartyGlHost::default();
        // Verify every tunnel and abstract preset through the real shader pipeline.
        for (step, preset) in ABSTRACT_3D_CYCLE
            .into_iter()
            .chain(PRESET_COUNT..voyage::SLOT_COUNT)
            .enumerate()
        {
            let entry = voyage::preset(preset);
            let mut frame = input();
            frame.generation = (step as u64) + 1;
            frame.active_preset = preset;
            host.render_offscreen(gl, VIEW_SIZE, &frame, target.fbo)
                .unwrap();
            let first = pixels_of(gl, &target, VIEW_SIZE);
            let lit_pixels = lit(&first);
            assert!(
                lit_pixels > 200,
                "preset {preset} ({}) lit only {lit_pixels} pixels",
                entry.name
            );

            frame.time += 0.4;
            frame.travel += 0.35;
            frame.band_phase = [0.6; 4];
            host.render_offscreen(gl, VIEW_SIZE, &frame, target.fbo)
                .unwrap();
            let second = pixels_of(gl, &target, VIEW_SIZE);
            assert_ne!(
                first, second,
                "preset {preset} ({}) did not animate",
                entry.name
            );
        }

        // Exercise both directions through the portal, including the two vortices.
        for tunnel in [54, 57, 102, 104] {
            let mut portal = input();
            portal.generation = 100 + tunnel as u64;
            portal.outgoing_preset = Some(27);
            portal.active_preset = tunnel;
            portal.passage = Passage::IntoGate;
            portal.blend = 0.5;
            portal.side_a.light = GateLight {
                lit: 1.0,
                burst_age: 0.25,
                shimmer: 0.4,
            };
            host.render_offscreen(gl, VIEW_SIZE, &portal, target.fbo)
                .unwrap();
            assert!(lit(&pixels_of(gl, &target, VIEW_SIZE)) > 200);

            portal.outgoing_preset = Some(tunnel);
            portal.active_preset = 33;
            portal.passage = Passage::OutOfTunnel;
            portal.side_b.light = GateLight {
                lit: 1.0,
                burst_age: 0.25,
                shimmer: 0.4,
            };
            host.render_offscreen(gl, VIEW_SIZE, &portal, target.fbo)
                .unwrap();
            assert!(lit(&pixels_of(gl, &target, VIEW_SIZE)) > 200);
        }

        host.destroy(gl);
        // SAFETY: The GL context is still current and `target` handles are deleted once.
        unsafe {
            gl.delete_framebuffer(target.fbo);
            gl.delete_texture(target.tex);
        }
    });
}

#[test]
fn soft_tidal_silk_keeps_dry_pixels_sharp_and_leaves_feedback_alone() {
    with_target(|gl, host, target| {
        let [width, height] = SIZE.map(|n| n as u32);
        let mut frame = input();
        frame.time = 1.25;
        frame.side_b = Side::default();
        let mut render = |preset| {
            frame.generation += 1;
            frame.active_preset = preset;
            host.ensure_resources(gl, frame.generation, SIZE);
            let res = host.gl_res.as_mut().unwrap();
            let mut color = vec![255; (width * height * 4) as usize];
            let mut mask = vec![0; color.len()];
            for (i, pixel) in color.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let x = i % width as usize;
                pixel[..3].fill(if x.is_multiple_of(2) { 44 } else { 162 });
                if x >= width as usize / 2 {
                    mask[i * 4 + 1] = 255;
                }
            }
            let texels = |rgba| Texels {
                width,
                height,
                rgba,
            };
            let backdrop = DecodedBackdrop {
                color: texels(color),
                mask: texels(mask),
                depth: None,
            };
            res.upload_backdrop(gl, preset, Ok(backdrop), &[Some(preset)]);
            host.render_offscreen(gl, SIZE, &frame, target.fbo).unwrap();
            let res = host.gl_res.as_ref().unwrap();
            (
                pixels(gl, &res.targets.display[0]),
                pixels(gl, &res.targets.ping_pong[res.read_idx]),
            )
        };
        let (plain, feedback) = render(voyage::host(92));
        let (silk, trails) = render(voyage::slot(92));
        assert_eq!(trails, feedback);
        let mut changed = 0;
        for (i, (a, b)) in plain
            .as_chunks::<4>()
            .0
            .iter()
            .zip(silk.as_chunks::<4>().0)
            .enumerate()
        {
            if a.iter().zip(b).any(|(x, y)| x.abs_diff(*y) > 1) {
                assert!(i % width as usize >= width as usize / 2, "dry bank at {i}");
                changed += 1;
            }
        }
        assert!(changed > 100, "only {changed} water pixels changed");
    });
}

#[test]
fn two_soft_layers_can_share_scratch_without_overwriting_history() {
    with_target(|gl, host, target| {
        let mut frame = input();
        frame.active_preset = voyage::slot(60);
        frame.outgoing_preset = Some(voyage::slot(96));
        frame.passage = Passage::Morph;
        frame.blend = 0.4;
        frame.frame_blend = true;
        host.render_offscreen(gl, SIZE, &frame, target.fbo).unwrap();
        let res = host.gl_res.as_ref().unwrap();
        let previous = res.read_idx;
        let history = pixels(gl, &res.targets.composed[previous]);
        assert!(lit(&history) > 1000);
        frame.time += 0.2;
        host.render_offscreen(gl, SIZE, &frame, target.fbo).unwrap();
        let res = host.gl_res.as_ref().unwrap();
        assert_eq!(history, pixels(gl, &res.targets.composed[previous]));
        assert_ne!(history, pixels(gl, &res.targets.composed[res.read_idx]));
        assert_ne!(
            pixels(gl, &res.targets.display[0]),
            pixels(gl, &res.targets.display[1])
        );
    });
}

#[test]
fn rain_mirror_animates_only_the_water_channel_of_each_landscape() {
    with_target(|gl, host, target| {
        let [width, height] = SIZE.map(|n| n as u32);
        for (name, channel) in [("Harbor Keep", 1), ("Zen Village", 0), ("New Town", 3)] {
            let preset = PRESETS.iter().position(|p| p.name == name).unwrap();
            let mut draw = |rain: bool| {
                let mut frame = input();
                frame.time = 1.25;
                frame.active_preset = preset;
                frame.side_b = Side::default();
                // Reset feedback so that both frames have identical clouds, gates and lights.
                host.destroy(gl);
                host.ensure_resources(gl, frame.generation, SIZE);
                let res = host.gl_res.as_mut().unwrap();
                let mut mask = vec![0; (width * height * 4) as usize];
                for (i, pixel) in mask.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    if i % width as usize >= width as usize / 2 {
                        pixel[channel] = 255;
                    }
                }
                let backdrop = DecodedBackdrop {
                    color: Texels {
                        width,
                        height,
                        rgba: vec![70; mask.len()],
                    },
                    mask: Texels {
                        width,
                        height,
                        rgba: mask,
                    },
                    depth: None,
                };
                res.upload_backdrop(gl, preset, Ok(backdrop), &[Some(preset)]);
                if !rain {
                    // Suppress only the drop normals in the comparison program.
                    res.ensure_preset_ready(gl, preset, &[Some(preset)], true);
                    let dry = preset_fragment_source(preset, Pass::Comp)
                        .replace("rain_slope(buv)", "vec2(0.0)");
                    // SAFETY: with_target owns the current GL context. The same scene
                    // objects track both linked programs for teardown.
                    let comp = unsafe {
                        let program = res.scene_objects.program(gl, &dry).unwrap();
                        SceneProgram::new(gl, program)
                    };
                    res.scene.presets[preset].compiled.as_mut().unwrap().comp = comp;
                }
                host.render_offscreen(gl, SIZE, &frame, target.fbo).unwrap();
                pixels(gl, target)
            };
            let dry = draw(false);
            let wet = draw(true);
            let mut changed = 0;
            let pairs = dry.as_chunks::<4>().0.iter().zip(wet.as_chunks::<4>().0);
            for (i, (a, b)) in pairs.enumerate() {
                if a.iter().zip(b).any(|(x, y)| x.abs_diff(*y) > 1) {
                    assert!(i % width as usize >= width as usize / 2, "{name}: dry bank");
                    changed += 1;
                }
            }
            assert!(changed > 20, "{name}: only {changed} water pixels changed");
        }
    });
}

#[test]
fn all_landscape_presets_compile_and_render_with_surface_maps() {
    use crate::visualizer::shaders::LANDSCAPE_CYCLE;
    with_target(|gl, host, target| {
        host.ensure_resources(gl, 1, SIZE);
        let texels = || Texels {
            width: 4,
            height: 4,
            rgba: vec![128; 4 * 4 * 4],
        };
        for preset in LANDSCAPE_CYCLE {
            let res = host.gl_res.as_mut().unwrap();
            res.upload_backdrop(
                gl,
                preset,
                Ok(DecodedBackdrop {
                    color: texels(),
                    mask: texels(),
                    depth: Some(texels()),
                }),
                &[Some(preset)],
            );
            let mut frame = input();
            frame.generation = 1;
            frame.active_preset = preset;
            frame.time = 1.25;
            host.render_offscreen(gl, SIZE, &frame, target.fbo)
                .unwrap_or_else(|err| panic!("preset {preset} ({}): {err}", PRESETS[preset].name));
            let rendered = pixels(gl, target);
            assert!(
                lit(&rendered) > 1000,
                "preset {preset} ({}) rendered dark",
                PRESETS[preset].name
            );
        }
    });
}
