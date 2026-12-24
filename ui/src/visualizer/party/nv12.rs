//! Convert the final, top-down Party picture to limited-range BT.709 on the GPU.

use super::gl_objects::{GlObjects, create_all};
use super::{FboTarget, GlStateBackup};
use eframe::glow::{self, HasContext as _};

/// Each RG8 texel holds two adjacent luma bytes or one interleaved U,V pair.
/// Both planes have the same byte stride, even for widths that are 2 mod 4.
const PACK_NV12: &str = r#"#version 330 core
uniform sampler2D u_image;
out vec2 bytes;

float luma(vec3 rgb) {
    return dot(rgb, vec3(0.2126, 0.7152, 0.0722));
}

void main() {
    ivec2 size = textureSize(u_image, 0);
    ivec2 p = ivec2(gl_FragCoord.xy);
    p.x *= 2;
    if (p.y < size.y) {
        vec3 a = texelFetch(u_image, p, 0).rgb;
        vec3 b = texelFetch(u_image, p + ivec2(1, 0), 0).rgb;
        bytes = round(vec2(16.0) + 219.0 * vec2(luma(a), luma(b))) / 255.0;
    } else {
        // H.264 locates chroma at the left pixel, halfway between rows. Two
        // bilinear samples give horizontal weights of 1/4, 1/2, 1/4 there.
        p.y = 2 * (p.y - size.y);
        vec2 left = (vec2(p) + vec2(0.0, 1.0)) / vec2(size);
        vec2 right = (vec2(p) + 1.0) / vec2(size);
        vec3 rgb = 0.5 * (textureLod(u_image, left, 0.0).rgb
                        + textureLod(u_image, right, 0.0).rgb);
        vec2 uv = (rgb.br - luma(rgb)) / vec2(1.0 - 0.0722, 1.0 - 0.2126);
        bytes = round(vec2(128.0) + 112.0 * uv) / 255.0;
    }
}
"#;

pub(in super::super) struct VideoTarget {
    objects: GlObjects,
    pub(in super::super) rgba: FboTarget,
    pub(in super::super) packed: FboTarget,
    pub(in super::super) size: [i32; 2],
    pub(in super::super) program: glow::Program,
    pub(in super::super) vao: glow::VertexArray,
}

impl VideoTarget {
    pub(in super::super) unsafe fn create(
        gl: &glow::Context,
        size: [i32; 2],
    ) -> Result<Self, String> {
        let packed_size = [size[0] / 2, size[1] + size[1] / 2];
        // SAFETY: The export callback has a current GL 3.3 context. The caller restores
        // bindings. `create_all` deletes all partial allocations on failure.
        let (objects, (rgba, packed, program, vao)) = unsafe {
            create_all(gl, |objects| {
                let rgba = objects.target(gl, size)?;
                let tex = objects.init_texture_2d(gl, glow::NEAREST)?;
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RG8 as i32,
                    packed_size[0],
                    packed_size[1],
                    0,
                    glow::RG,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(None),
                );
                let packed = objects.attach(gl, tex)?;
                let program = objects.program(gl, PACK_NV12)?;
                let vao = gl.create_vertex_array()?;
                objects.vaos.push(vao);
                Ok((rgba, packed, program, vao))
            })?
        };
        Ok(Self {
            objects,
            rgba,
            packed,
            size: packed_size,
            program,
            vao,
        })
    }

    pub(in super::super) fn pack(&self, gl: &glow::Context) {
        // SAFETY: Both targets and the program belong to the current export GL context.
        // The only sampler uses its initial texture unit 0.
        unsafe {
            let backup = GlStateBackup::capture(gl);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(self.packed.fbo));
            gl.viewport(0, 0, self.size[0], self.size[1]);
            gl.bind_vertex_array(Some(self.vao));
            gl.use_program(Some(self.program));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.rgba.tex));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            backup.restore(gl);
        }
    }

    pub(in super::super) fn destroy(self, gl: &glow::Context) {
        // SAFETY: The callback owns these objects and their GL context is current.
        unsafe { self.objects.delete(gl) };
    }
}
