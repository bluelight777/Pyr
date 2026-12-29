//! (Pyr, 0.16.24) Videos' pictures made on the graphics card with OpenGL, as `egui_wgpu::video` makes
//! them: the same sums, in OpenGL's own words. An OpenGL too old for it (before 3.0) is sent the
//! picture whole.
//!
//! (0.17.3) One that's drawn smaller than it is is drawn from smaller ones of it, which OpenGL makes itself: each half
//! as big as the last. (With DirectX and Vulkan it's made just as big as it's drawn: that's sharper.)

#![allow(unsafe_code)]

use std::collections::HashMap;

use egui::TextureId;
use egui_glow::Painter;
use glow::HasContext as _;

use crate::video::{Frame, Picture, Planes};

#[derive(Default)]
pub(crate) struct Videos {
    /// Made with the first video. (`None` inside: this OpenGL can't.)
    maker: Option<Option<Maker>>,
    all: HashMap<TextureId, Video>,
    /// How big those are drawn that are drawn smaller than they are.
    shown: HashMap<TextureId, [u32; 2]>,
}

struct Maker {
    program: glow::Program,
    /// Where a video's own sums go (`Colors::sums`).
    sums: Option<glow::UniformLocation>,
    vao: glow::VertexArray,
    onto: glow::Framebuffer,
}

/// A video's textures: its picture (the painter's to let go of), and what that's made of, if it is.
struct Video {
    size: [u32; 2],
    picture: glow::Texture,
    planes: Option<[glow::Texture; 3]>,
}

const VERTEX: &str = "
void main() {
    // One triangle over all of it.
    vec2 corner = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0);
}
";

const FRAGMENT: &str = "
uniform sampler2D brightness;
uniform sampler2D blue;
uniform sampler2D red;
uniform vec4 sums[2];
out vec4 color;
void main() {
    // Each color for its four pixels, added up as the video says (see egui_wgpu's video.wgsl).
    ivec2 p = ivec2(gl_FragCoord.xy);
    float y = sums[0].x * (texelFetch(brightness, p, 0).r * 255.0 - sums[0].y);
    float u = texelFetch(blue, p / 2, 0).r * 255.0 - 128.0;
    float v = texelFetch(red, p / 2, 0).r * 255.0 - 128.0;
    vec3 rgb = vec3(
        y + sums[1].x * v,
        y - sums[1].y * v - sums[1].z * u,
        y + sums[1].w * u);
    color = vec4(clamp(rgb / 255.0, 0.0, 1.0), 1.0);
}
";

impl Maker {
    unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        let version = gl.version();
        if version.major < 3 {
            return Err(format!("OpenGL {}.{}", version.major, version.minor));
        }
        let head = if version.is_embedded {
            "#version 300 es\nprecision highp float;\nprecision highp int;\nprecision highp sampler2D;\n"
        } else {
            "#version 140\n"
        };
        unsafe {
            let program = gl.create_program()?;
            let mut shaders = Vec::new();
            for (kind, text) in [(glow::VERTEX_SHADER, VERTEX), (glow::FRAGMENT_SHADER, FRAGMENT)] {
                let s = gl.create_shader(kind)?;
                gl.shader_source(s, &format!("{head}{text}"));
                gl.compile_shader(s);
                if !gl.get_shader_compile_status(s) {
                    return Err(gl.get_shader_info_log(s));
                }
                gl.attach_shader(program, s);
                shaders.push(s);
            }
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                return Err(gl.get_program_info_log(program));
            }
            for s in shaders {
                gl.detach_shader(program, s);
                gl.delete_shader(s);
            }
            gl.use_program(Some(program));
            for (i, name) in ["brightness", "blue", "red"].into_iter().enumerate() {
                gl.uniform_1_i32(gl.get_uniform_location(program, name).as_ref(), i as i32);
            }
            gl.use_program(None);
            // (The first of an array's places is the array's.)
            let sums = gl.get_uniform_location(program, "sums").or_else(|| gl.get_uniform_location(program, "sums[0]"));
            Ok(Self { program, sums, vao: gl.create_vertex_array()?, onto: gl.create_framebuffer()? })
        }
    }
}

/// A texture of `size`, nothing on it yet.
unsafe fn texture(gl: &glow::Context, size: [u32; 2], one_byte: bool, filter: u32) -> Result<glow::Texture, String> {
    unsafe {
        let t = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(t));
        for (what, how) in [
            (glow::TEXTURE_MIN_FILTER, filter),
            (glow::TEXTURE_MAG_FILTER, filter),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, what, how as i32);
        }
        let (inside, outside) = if one_byte { (glow::R8, glow::RED) } else { (glow::RGBA8, glow::RGBA) };
        gl.tex_image_2d(glow::TEXTURE_2D, 0, inside as i32, size[0] as i32, size[1] as i32, 0, outside, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
        Ok(t)
    }
}

unsafe fn put(gl: &glow::Context, t: glow::Texture, size: [u32; 2], kind: u32, bytes: &[u8]) {
    unsafe {
        gl.bind_texture(glow::TEXTURE_2D, Some(t));
        gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, size[0] as i32, size[1] as i32, kind, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(bytes)));
    }
}

impl Video {
    unsafe fn new(gl: &glow::Context, size: [u32; 2], color: Option<[u32; 2]>) -> Result<Self, String> {
        unsafe {
            let planes = match color {
                Some(color) => Some([
                    texture(gl, size, true, glow::NEAREST)?,
                    texture(gl, color, true, glow::NEAREST)?,
                    texture(gl, color, true, glow::NEAREST)?,
                ]),
                None => None,
            };
            Ok(Self { size, picture: texture(gl, size, false, glow::LINEAR)?, planes })
        }
    }

    unsafe fn make(&self, gl: &glow::Context, maker: &Maker, planes: [glow::Texture; 3], frame: &Planes<'_>) {
        unsafe {
            for (i, (t, bytes, size)) in [
                (planes[0], frame.y, frame.size),
                (planes[1], frame.u, frame.color_size()),
                (planes[2], frame.v, frame.color_size()),
            ]
            .into_iter()
            .enumerate()
            {
                gl.active_texture(glow::TEXTURE0 + i as u32);
                put(gl, t, size, glow::RED, bytes);
            }
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(maker.onto));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(self.picture), 0);
            gl.viewport(0, 0, self.size[0] as i32, self.size[1] as i32);
            for off in [glow::SCISSOR_TEST, glow::BLEND, glow::CULL_FACE, glow::DEPTH_TEST] {
                gl.disable(off);
            }
            gl.color_mask(true, true, true, true);
            gl.use_program(Some(maker.program));
            gl.uniform_4_f32_slice(maker.sums.as_ref(), &frame.colors.sums());
            gl.bind_vertex_array(Some(maker.vao));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.bind_vertex_array(None);
            gl.use_program(None);
            // (Back to the window, for egui's painter.)
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.active_texture(glow::TEXTURE0);
        }
    }

    unsafe fn delete(self, gl: &glow::Context) {
        for t in self.planes.into_iter().flatten() {
            unsafe { gl.delete_texture(t) };
        }
    }
}

impl Videos {
    /// What's waiting for the next paint, onto its textures. (With the window's context current.)
    pub fn put_waiting(&mut self, painter: &mut Painter) {
        let waiting = crate::video::take();
        let gl = painter.gl().clone();
        for id in waiting.gone {
            if let Some(v) = self.all.remove(&id) {
                unsafe { v.delete(&gl) };
            }
            self.shown.remove(&id);
            painter.free_texture(id);
        }
        let mut again: Vec<TextureId> = waiting.shown.iter().map(|s| s.0).collect();
        for (id, size) in waiting.shown {
            match size {
                Some(size) => self.shown.insert(id, size),
                None => self.shown.remove(&id),
            };
        }
        for (id, frame) in waiting.frames {
            if let Err(e) = unsafe { self.put(&gl, painter, id, frame.as_ref()) } {
                log::warn!("A video's frame can't be shown: {e}");
            }
            again.retain(|a| *a != id);
            unsafe { self.smaller(&gl, id) };
        }
        for id in again {
            unsafe { self.smaller(&gl, id) };
        }
    }

    /// The smaller ones of a picture that's drawn smaller, made of the frame that's on it now.
    unsafe fn smaller(&self, gl: &glow::Context, id: TextureId) {
        // (An OpenGL that can't make its pictures can't do this for one of any size either.)
        let (Some(v), Some(Some(_))) = (self.all.get(&id), &self.maker) else { return };
        let small = self.shown.get(&id).is_some_and(|s| s[0] < v.size[0] && s[1] < v.size[1]);
        unsafe {
            gl.bind_texture(glow::TEXTURE_2D, Some(v.picture));
            if small {
                gl.generate_mipmap(glow::TEXTURE_2D);
            }
            let filter = if small { glow::LINEAR_MIPMAP_LINEAR } else { glow::LINEAR };
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, filter as i32);
        }
    }

    unsafe fn put(&mut self, gl: &glow::Context, painter: &mut Painter, id: TextureId, frame: &dyn Frame) -> Result<(), String> {
        let picture = frame.picture();
        let size = picture.size();
        if !picture.whole() {
            return Err(format!("it isn't all there: {size:?}"));
        }
        unsafe {
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            let maker = self.maker.get_or_insert_with(|| {
                Maker::new(gl).inspect_err(|e| log::info!("Videos' pictures are made on the processor: {e}")).ok()
            });
            let planes = match (&picture, &maker) {
                (Picture::Planes(p), Some(_)) => Some(p),
                _ => None,
            };
            if self.all.get(&id).is_none_or(|v| v.size != size || v.planes.is_some() != planes.is_some()) {
                let new = Video::new(gl, size, planes.map(Planes::color_size))?;
                painter.replace_native_texture(id, new.picture);
                if let Some(old) = self.all.insert(id, new) {
                    old.delete(gl);
                }
            }
            let video = &self.all[&id];
            match (picture, maker, video.planes) {
                (Picture::Planes(p), Some(maker), Some(planes)) => video.make(gl, maker, planes, &p),
                (Picture::Rgba { pixels, .. }, _, _) => put(gl, video.picture, size, glow::RGBA, pixels),
                (Picture::Planes(_), _, _) => put(gl, video.picture, size, glow::RGBA, &frame.rgba()),
            }
        }
        Ok(())
    }
}
