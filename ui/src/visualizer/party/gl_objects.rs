//! Allocation and cleanup of OpenGL objects, including partial initialization.

use super::{BackdropTextures, DecodedBackdrop, FULLSCREEN_VERT, FboTarget, Texels};
use eframe::glow::{self, HasContext as _};

/// GL objects that are deleted together.
#[derive(Default)]
pub(super) struct GlObjects {
    pub(super) vaos: Vec<glow::VertexArray>,
    pub(super) programs: Vec<glow::Program>,
    pub(super) textures: Vec<glow::Texture>,
    pub(super) framebuffers: Vec<glow::Framebuffer>,
}

/// The objects that `create` makes. When it fails, those that it made are
/// deleted.
pub(super) unsafe fn create_all<T>(
    gl: &glow::Context,
    create: impl FnOnce(&mut GlObjects) -> Result<T, String>,
) -> Result<(GlObjects, T), String> {
    let mut objects = GlObjects::default();
    match create(&mut objects) {
        Ok(created) => Ok((objects, created)),
        Err(err) => {
            // SAFETY: Caller guarantees an active GL context; `objects` owns every handle
            // allocated so far.
            unsafe { objects.delete(gl) };
            Err(err)
        }
    }
}

impl GlObjects {
    pub(super) unsafe fn program(
        &mut self,
        gl: &glow::Context,
        frag_src: &str,
    ) -> Result<glow::Program, String> {
        // SAFETY: Caller guarantees an active GL 3.3 context on the current thread.
        let program = unsafe { link_program(gl, FULLSCREEN_VERT, frag_src)? };
        self.programs.push(program);
        Ok(program)
    }

    pub(super) unsafe fn texture(
        &mut self,
        gl: &glow::Context,
        size: [i32; 2],
    ) -> Result<glow::Texture, String> {
        // SAFETY: Caller guarantees an active GL context on the current thread.
        unsafe { self.texture_with_data(gl, size, glow::LINEAR, None) }
    }

    /// A black target of half floats with mipmaps. The feedback keeps the
    /// small values that eight bits would round to a stuck glow or to
    /// bands, and the shaders blur with the mipmaps.
    pub(super) unsafe fn feedback_target(
        &mut self,
        gl: &glow::Context,
        size: [i32; 2],
    ) -> Result<FboTarget, String> {
        // SAFETY: Caller guarantees an active GL 3.3 context; `RGBA16F` allocation uses no client
        // slice.
        unsafe {
            let tex = self.init_texture_2d(gl, glow::LINEAR_MIPMAP_LINEAR)?;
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

    pub(super) unsafe fn mask_texture(
        &mut self,
        gl: &glow::Context,
    ) -> Result<glow::Texture, String> {
        let (width, height, rgba) = mask_texels()?;
        let size = [width as i32, height as i32];
        // SAFETY: Caller guarantees an active GL context and `rgba` holds `width * height * 4`
        // bytes.
        unsafe {
            let tex = self.texture_with_data(gl, size, glow::LINEAR_MIPMAP_LINEAR, Some(&rgba))?;
            gl.generate_mipmap(glow::TEXTURE_2D);
            Ok(tex)
        }
    }

    /// Deterministic `64x64x64` `R8` seamless 3D lattice noise texture.
    ///
    /// Seed and xorshift32 generator adapted from `octopus7/rustlab`
    /// (`sfxlab/src/render.rs`, MIT License).
    pub(super) unsafe fn volume_noise_texture(
        &mut self,
        gl: &glow::Context,
    ) -> Result<glow::Texture, String> {
        const SIDE: i32 = 64;
        let mut state = 0x12ce_45d7_u32;
        let bytes: Vec<u8> = (0..SIDE * SIDE * SIDE)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                (state >> 24) as u8
            })
            .collect();
        // SAFETY: Caller guarantees an active GL 3.3 context and `bytes` holds `SIDE^3` `R8`
        // texels.
        unsafe {
            Self::clear_gl_errors(gl);
            let tex = gl.create_texture()?;
            self.textures.push(tex);
            // Only unit 6 has its 3D binding saved by GlStateBackup.
            gl.active_texture(glow::TEXTURE6);
            gl.bind_texture(glow::TEXTURE_3D, Some(tex));
            for (name, value) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::REPEAT),
                (glow::TEXTURE_WRAP_T, glow::REPEAT),
                (glow::TEXTURE_WRAP_R, glow::REPEAT),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_3D, name, value as i32);
            }
            gl.tex_image_3d(
                glow::TEXTURE_3D,
                0,
                glow::R8 as i32,
                SIDE,
                SIDE,
                SIDE,
                0,
                glow::RED,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&bytes)),
            );
            gl.active_texture(glow::TEXTURE0);
            let error = gl.get_error();
            if error != glow::NO_ERROR {
                return Err(format!("OpenGL 3D noise upload failed ({error:#06x})."));
            }
            Ok(tex)
        }
    }

    unsafe fn clear_gl_errors(gl: &glow::Context) {
        // GL reports storage and mipmap failures through its error flag.
        // Discard earlier errors before checking a new upload.
        for _ in 0..16 {
            // SAFETY: Caller guarantees an active GL context on the current thread.
            if unsafe { gl.get_error() } == glow::NO_ERROR {
                break;
            }
        }
    }

    pub(super) unsafe fn backdrop_textures(
        &mut self,
        gl: &glow::Context,
        decoded: &DecodedBackdrop,
    ) -> Result<BackdropTextures, String> {
        let DecodedBackdrop { color, mask, depth } = decoded;
        let size_of = |texels: &Texels| [texels.width as i32, texels.height as i32];
        // SAFETY: Caller guarantees an active GL context and each decoded `Texels` buffer matches
        // its dimensions.
        unsafe {
            Self::clear_gl_errors(gl);
            let color_tex = self.upload_mipmapped_rgba(gl, color)?;
            let mask = self.texture_with_data(gl, size_of(mask), glow::LINEAR, Some(&mask.rgba))?;
            let depth = depth
                .as_ref()
                .map(|d| self.texture_with_data(gl, size_of(d), glow::LINEAR, Some(&d.rgba)))
                .transpose()?;
            let error = gl.get_error();
            if error != glow::NO_ERROR {
                return Err(format!("OpenGL texture upload failed ({error:#06x})."));
            }
            Ok(BackdropTextures {
                color: color_tex,
                mask,
                depth,
                size: [color.width as f32, color.height as f32],
            })
        }
    }

    unsafe fn upload_mipmapped_rgba(
        &mut self,
        gl: &glow::Context,
        texels: &Texels,
    ) -> Result<glow::Texture, String> {
        // SAFETY: Caller guarantees an active GL context and `texels.rgba` matches `width *
        // height * 4`.
        unsafe {
            let tex = self.texture_with_data(
                gl,
                [texels.width as i32, texels.height as i32],
                glow::LINEAR_MIPMAP_LINEAR,
                Some(&texels.rgba),
            )?;
            gl.generate_mipmap(glow::TEXTURE_2D);
            Ok(tex)
        }
    }

    pub(super) unsafe fn init_texture_2d(
        &mut self,
        gl: &glow::Context,
        min_filter: u32,
    ) -> Result<glow::Texture, String> {
        // SAFETY: Caller guarantees an active GL context on the current thread.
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
            Ok(tex)
        }
    }

    pub(super) unsafe fn texture_with_data(
        &mut self,
        gl: &glow::Context,
        size: [i32; 2],
        min_filter: u32,
        rgba: Option<&[u8]>,
    ) -> Result<glow::Texture, String> {
        // SAFETY: Caller guarantees an active GL context and `rgba` (when `Some`) covers `size`
        // RGBA8 texels.
        unsafe {
            let tex = self.init_texture_2d(gl, min_filter)?;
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
    pub(super) unsafe fn target(
        &mut self,
        gl: &glow::Context,
        size: [i32; 2],
    ) -> Result<FboTarget, String> {
        // SAFETY: Caller guarantees an active GL context on the current thread.
        unsafe {
            let tex = self.texture(gl, size)?;
            self.attach(gl, tex)
        }
    }

    pub(super) unsafe fn attach(
        &mut self,
        gl: &glow::Context,
        tex: glow::Texture,
    ) -> Result<FboTarget, String> {
        // SAFETY: Caller guarantees an active GL context and `tex` is a live texture in `gl`.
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
            // Export also allocates targets outside a frame's GL state backup.
            gl.clear_buffer_f32_slice(glow::COLOR, 0, &[0.0, 0.0, 0.0, 1.0]);
            Ok(FboTarget { fbo, tex })
        }
    }

    pub(super) unsafe fn delete_texture(&mut self, gl: &glow::Context, target: glow::Texture) {
        if let Some(pos) = self.textures.iter().position(|&tex| tex == target) {
            self.textures.swap_remove(pos);
        }
        // SAFETY: Caller guarantees an active GL context and `target` is a live texture owned by
        // `self`.
        unsafe { gl.delete_texture(target) };
    }

    pub(super) unsafe fn delete(self, gl: &glow::Context) {
        // SAFETY: Caller guarantees an active GL context; `self` owns each handle and deletes
        // them once.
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
pub(super) fn mask_texels() -> Result<(u32, u32, Vec<u8>), String> {
    let (width, height, mut rgba) = crate::ui_icons::load_tribal_mask_rgba()?;
    premultiply_alpha(&mut rgba);
    Ok((width, height, rgba))
}

pub(super) fn premultiply_alpha(rgba: &mut [u8]) {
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
    // SAFETY: Caller guarantees an active GL 3.3 context; intermediate shaders are deleted on
    // every path.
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
    // SAFETY: Caller guarantees an active GL 3.3 context; failed shaders are deleted before
    // returning.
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
