//! One drain of the queue as OpenGL draws it: the packets' triangles in one
//! vertex stream in drain order, under one blend, with no depth test and no
//! perspective, as retail's Direct3D draws them. Only a change of atlas page
//! starts another draw call.
//!
//! The one blend is `ONE, ONE_MINUS_SRC_ALPHA` over premultiplied output:
//! `SRCALPHA/INVSRCALPHA` writes `(rgb x a, a)` and `ONE/ONE` writes
//! `(rgb, 0)`.
//!
//! With the depth buffer extra on, packets with noted depths are tested
//! against it: opaque ones write it, blended ones only test, and a change
//! between the two also starts a draw call.

use super::compile_shader;
use super::hw_atlas::{HwAtlas, Upload};
use super::hw_fill::{self, HwVertex};
use crate::software::store::MaterialStore;
use crate::software::{ClipRect, FillSlot};

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Vertex {
    /// Screen pixels.
    position: [f32; 2],
    /// Clip-space depth, following `position` as its third component.
    z: f32,
    /// Atlas page texels.
    uv: [f32; 2],
    diffuse: [u8; 4],
    /// Fog colour, then the specular alpha (255 is clear of the fog).
    fog: [u8; 4],
    /// Textured, additive, unfiltered; each 0 or 255.
    mode: [u8; 4],
}

/// How a run uses the depth buffer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Depth {
    #[default]
    Off,
    Test,
    Write,
}

/// Vertices drawn with one atlas page bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Run {
    page: Option<usize>,
    depth: Depth,
    start: usize,
    end: usize,
}

/// The device states retail's untextured slots inherit from the last
/// textured draw, from `0x4AA390`'s initial values and across frames.
#[derive(Debug)]
struct DeviceState {
    /// `ONE/ONE` blending.
    additive: bool,
    fog: bool,
    /// Retail starts red; unset until a fogged textured draw.
    fog_colour: Option<[u8; 3]>,
}

impl Default for DeviceState {
    fn default() -> Self {
        Self {
            additive: false,
            fog: true,
            fog_colour: None,
        }
    }
}

/// The CPU half: the stream a drain builds.
#[derive(Debug, Default)]
struct Stream {
    atlas: HwAtlas,
    vertices: Vec<Vertex>,
    runs: Vec<Run>,
    scratch: Vec<HwVertex>,
    /// The next packet's corner depths.
    corner_depth: Option<[i32; 4]>,
    state: DeviceState,
    /// Untextured draws take [`DeviceState`] as retail does, where the
    /// port's `solid_blend` and `solid_fog` fixes are off.
    inherit_blend: bool,
    fog_twice: bool,
}

impl Stream {
    /// Append one packet, returning any texels to upload for it.
    fn push(
        &mut self,
        slot: FillSlot,
        packet: &[u8],
        materials: &MaterialStore,
        clip: ClipRect,
    ) -> Option<Upload> {
        self.scratch.clear();
        let noted = self.corner_depth.take();
        let mut draw =
            hw_fill::fill_at_depth(slot, packet, noted, materials, clip, &mut self.scratch)?;
        if draw.material.is_none() {
            draw.additive |= self.inherit_blend && self.state.additive;
            if self.fog_twice && self.state.fog {
                // The CPU lerp is already in the colour. Before any textured
                // fog retail would add red; the packet's own colour stands in.
                draw.fog_colour = draw
                    .fog_word
                    .map(|own| self.state.fog_colour.unwrap_or(own));
            }
        } else if draw.filtered {
            // An unfiltered sprite is a blit and sets nothing.
            self.textured(draw.additive, draw.fog_colour.is_some());
            self.state.fog_colour = draw.fog_word.or(self.state.fog_colour);
        }
        let mut upload = None;
        let mut place = None;
        if let Some(id) = draw.material {
            let (slot, new) = self.atlas.texture(id, !draw.filtered, materials)?;
            upload = new;
            place = Some(slot);
        }
        let page = place.map(|slot| slot.page);
        let depth = match noted {
            None => Depth::Off,
            Some(_) if draw.additive || self.scratch.iter().any(|v| v.diffuse[3] < 255) => {
                Depth::Test
            }
            Some(_) => Depth::Write,
        };
        match self.runs.last_mut() {
            Some(run)
                if run.depth == depth
                    && (page.is_none() || run.page.is_none() || run.page == page) =>
            {
                run.page = run.page.or(page);
            }
            _ => self.runs.push(Run {
                page,
                depth,
                start: self.vertices.len(),
                end: self.vertices.len(),
            }),
        }
        // Direct3D samples a pixel at its integer corner and OpenGL half a
        // pixel on; the unfiltered sprite is a blit and stays put.
        let centre = if draw.filtered { 0.5 } else { 0.0 };
        let on = |flag: bool| if flag { 255 } else { 0 };
        let [r, g, b] = draw.fog_colour.unwrap_or_default();
        self.vertices
            .extend(self.scratch.iter().map(|vertex| Vertex {
                position: vertex.position.map(|axis| axis + centre),
                z: if depth == Depth::Off {
                    0.0
                } else {
                    1.0 - 2.0 * vertex.nearness
                },
                uv: place.map_or([0.0; 2], |slot| {
                    [slot.x as f32 + vertex.uv[0], slot.y as f32 + vertex.uv[1]]
                }),
                diffuse: vertex.diffuse,
                fog: [
                    r,
                    g,
                    b,
                    if draw.fog_colour.is_some() {
                        vertex.fog
                    } else {
                        255
                    },
                ],
                mode: [
                    on(draw.material.is_some()),
                    on(draw.additive),
                    on(!draw.filtered),
                    0,
                ],
            }));
        if let Some(run) = self.runs.last_mut() {
            run.end = self.vertices.len();
        }
        upload
    }

    fn textured(&mut self, additive: bool, fog: bool) {
        self.state.additive = additive;
        self.state.fog = fog;
    }

    fn clear(&mut self) {
        self.vertices.clear();
        self.runs.clear();
    }
}

const VERTEX: &str = r#"#version 120
attribute vec3 position;
attribute vec2 uv;
attribute vec4 diffuse;
attribute vec4 fog;
attribute vec4 mode;
uniform vec2 screen;
uniform float rows;
varying vec2 texel;
varying vec4 colour;
varying vec4 haze;
varying vec3 kind;
void main() {
    vec2 ndc = position.xy / screen * 2.0 - 1.0;
    gl_Position = vec4(ndc.x, ndc.y * rows, position.z, 1.0);
    texel = uv;
    colour = diffuse;
    haze = fog;
    kind = mode.xyz;
}
"#;

const FRAGMENT: &str = r#"#version 120
uniform sampler2D atlas;
uniform vec2 page;
uniform float cutout;
varying vec2 texel;
varying vec4 colour;
varying vec4 haze;
varying vec3 kind;
void main() {
    vec4 source = colour;
    if (kind.x > 0.5) {
        vec2 at = kind.z > 0.5 ? floor(texel) + 0.5 : texel;
        source *= texture2D(atlas, at / page);
    }
    // Keyed texels must not hide what is drawn behind them later.
    if (source.a < cutout) {
        discard;
    }
    vec3 rgb = mix(haze.rgb, source.rgb, haze.a);
    gl_FragColor = kind.y > 0.5 ? vec4(rgb, 0.0) : vec4(rgb * source.a, source.a);
}
"#;

const ATTRIBUTES: [&[u8]; 5] = [b"position\0", b"uv\0", b"diffuse\0", b"fog\0", b"mode\0"];

pub(super) struct HwBatch {
    stream: Stream,
    program: u32,
    screen: i32,
    rows: i32,
    page: i32,
    cutout: i32,
    buffer: u32,
    textures: Vec<u32>,
    bilinear: bool,
    /// The depth buffer extra.
    pub depth_test: bool,
}

impl HwBatch {
    /// # Safety
    /// A current OpenGL context, here and in every other method.
    pub unsafe fn new() -> Result<Self, String> {
        let vertex = compile_shader(crate::gl::VERTEX_SHADER, VERTEX)?;
        let fragment = match compile_shader(crate::gl::FRAGMENT_SHADER, FRAGMENT) {
            Ok(shader) => shader,
            Err(error) => {
                crate::gl::DeleteShader(vertex);
                return Err(error);
            }
        };
        let program = crate::gl::CreateProgram();
        crate::gl::AttachShader(program, vertex);
        crate::gl::AttachShader(program, fragment);
        for (location, name) in ATTRIBUTES.iter().enumerate() {
            crate::gl::BindAttribLocation(program, location as u32, name.as_ptr().cast());
        }
        crate::gl::LinkProgram(program);
        crate::gl::DeleteShader(vertex);
        crate::gl::DeleteShader(fragment);
        let mut linked = 0;
        crate::gl::GetProgramiv(program, crate::gl::LINK_STATUS, &mut linked);
        if linked == 0 {
            crate::gl::DeleteProgram(program);
            return Err("the painter program did not link".into());
        }
        let uniform = |name: &[u8]| crate::gl::GetUniformLocation(program, name.as_ptr().cast());
        crate::gl::UseProgram(program);
        crate::gl::Uniform1i(uniform(b"atlas\0"), 0);
        let (screen, page) = (uniform(b"screen\0"), uniform(b"page\0"));
        let rows = uniform(b"rows\0");
        let cutout = uniform(b"cutout\0");
        crate::gl::UseProgram(0);
        let mut buffer = 0;
        crate::gl::GenBuffers(1, &mut buffer);
        Ok(Self {
            stream: Stream::default(),
            program,
            screen,
            rows,
            page,
            cutout,
            buffer,
            textures: Vec::new(),
            bilinear: true,
            depth_test: false,
        })
    }

    /// Call between frames: the atlas may start over.
    pub unsafe fn begin_frame(&mut self) {
        self.stream.atlas.begin_frame();
        if self.stream.atlas.pages() == 0 {
            self.delete_textures();
        }
    }

    pub unsafe fn set_bilinear(&mut self, on: bool) {
        self.bilinear = on;
        for &texture in &self.textures {
            super::filter_texture(texture, on);
        }
    }

    /// The `PortFixes` for untextured faces: off, they inherit as retail.
    pub fn set_solid_fixes(&mut self, own_blend: bool, fog_once: bool) {
        self.stream.inherit_blend = !own_blend;
        self.stream.fog_twice = !fog_once;
    }

    /// A half-additive 2-D sprite drawn outside the batch, which retail
    /// draws as an unfogged textured quad (`0x00480A90`).
    pub fn blended_sprite(&mut self) {
        self.stream.textured(false, false);
    }

    pub unsafe fn push(
        &mut self,
        slot: FillSlot,
        packet: &[u8],
        depth: Option<[i32; 4]>,
        materials: &MaterialStore,
        clip: ClipRect,
    ) {
        self.stream.corner_depth = depth.filter(|_| self.depth_test);
        if let Some(upload) = self.stream.push(slot, packet, materials, clip) {
            self.upload(&upload);
        }
    }

    unsafe fn upload(&mut self, upload: &Upload) {
        while self.textures.len() <= upload.page {
            let (width, height) = self.stream.atlas.page_size(self.textures.len());
            let mut texture = 0;
            crate::gl::GenTextures(1, &mut texture);
            crate::gl::BindTexture(crate::gl::TEXTURE_2D, texture);
            super::filter_texture(texture, self.bilinear);
            for (name, value) in [
                (crate::gl::TEXTURE_WRAP_S, crate::gl::CLAMP_TO_EDGE),
                (crate::gl::TEXTURE_WRAP_T, crate::gl::CLAMP_TO_EDGE),
            ] {
                crate::gl::TexParameteri(crate::gl::TEXTURE_2D, name, value as i32);
            }
            crate::gl::TexImage2D(
                crate::gl::TEXTURE_2D,
                0,
                crate::gl::RGBA8 as i32,
                width as i32,
                height as i32,
                0,
                crate::gl::RGBA,
                crate::gl::UNSIGNED_BYTE,
                std::ptr::null(),
            );
            self.textures.push(texture);
        }
        crate::gl::BindTexture(crate::gl::TEXTURE_2D, self.textures[upload.page]);
        crate::gl::PixelStorei(crate::gl::UNPACK_ROW_LENGTH, 0);
        crate::gl::TexSubImage2D(
            crate::gl::TEXTURE_2D,
            0,
            upload.x as i32,
            upload.y as i32,
            upload.width as i32,
            upload.height as i32,
            crate::gl::RGBA,
            crate::gl::UNSIGNED_BYTE,
            upload.rgba.as_ptr().cast(),
        );
    }

    /// Draw what was pushed onto a `screen`-pixel target whose rows run top
    /// first (`top_first`) or bottom first, leaving blending on as
    /// `SRCALPHA/INVSRCALPHA`, depth testing and culling off and no program
    /// or buffer bound.
    pub unsafe fn draw(&mut self, screen: (u32, u32), top_first: bool) {
        if self.stream.vertices.is_empty() {
            return;
        }
        crate::gl::UseProgram(self.program);
        crate::gl::Uniform2f(self.screen, screen.0 as f32, screen.1 as f32);
        crate::gl::Uniform1f(self.rows, if top_first { 1.0 } else { -1.0 });
        crate::gl::Disable(crate::gl::DEPTH_TEST);
        crate::gl::Disable(crate::gl::CULL_FACE);
        crate::gl::Disable(crate::gl::ALPHA_TEST);
        crate::gl::Enable(crate::gl::BLEND);
        crate::gl::BlendFunc(crate::gl::ONE, crate::gl::ONE_MINUS_SRC_ALPHA);
        crate::gl::ActiveTexture(crate::gl::TEXTURE0);
        crate::gl::BindBuffer(crate::gl::ARRAY_BUFFER, self.buffer);
        crate::gl::BufferData(
            crate::gl::ARRAY_BUFFER,
            std::mem::size_of_val(&self.stream.vertices[..]) as isize,
            self.stream.vertices.as_ptr().cast(),
            crate::gl::STREAM_DRAW,
        );
        let stride = std::mem::size_of::<Vertex>() as i32;
        let layout = [
            (
                3,
                crate::gl::FLOAT,
                0,
                std::mem::offset_of!(Vertex, position),
            ),
            (2, crate::gl::FLOAT, 0, std::mem::offset_of!(Vertex, uv)),
            (
                4,
                crate::gl::UNSIGNED_BYTE,
                1,
                std::mem::offset_of!(Vertex, diffuse),
            ),
            (
                4,
                crate::gl::UNSIGNED_BYTE,
                1,
                std::mem::offset_of!(Vertex, fog),
            ),
            (
                4,
                crate::gl::UNSIGNED_BYTE,
                1,
                std::mem::offset_of!(Vertex, mode),
            ),
        ];
        for (location, (size, kind, normalized, offset)) in layout.into_iter().enumerate() {
            crate::gl::EnableVertexAttribArray(location as u32);
            crate::gl::VertexAttribPointer(
                location as u32,
                size,
                kind,
                normalized,
                stride,
                offset as *const _,
            );
        }
        crate::gl::DepthFunc(crate::gl::LEQUAL);
        for run in &self.stream.runs {
            if run.depth == Depth::Off {
                crate::gl::Disable(crate::gl::DEPTH_TEST);
                crate::gl::Uniform1f(self.cutout, 0.0);
            } else {
                crate::gl::Enable(crate::gl::DEPTH_TEST);
                crate::gl::DepthMask(u8::from(run.depth == Depth::Write));
                // Only what writes depth must drop its keyed texels.
                let cutout = if run.depth == Depth::Write { 0.25 } else { 0.0 };
                crate::gl::Uniform1f(self.cutout, cutout);
            }
            if let Some(page) = run.page {
                let (width, height) = self.stream.atlas.page_size(page);
                crate::gl::BindTexture(crate::gl::TEXTURE_2D, self.textures[page]);
                crate::gl::Uniform2f(self.page, width as f32, height as f32);
            }
            crate::gl::DrawArrays(
                crate::gl::TRIANGLES,
                run.start as i32,
                (run.end - run.start) as i32,
            );
        }
        // A depth clear obeys the mask.
        crate::gl::DepthMask(1);
        crate::gl::Disable(crate::gl::DEPTH_TEST);
        for location in 0..layout.len() {
            crate::gl::DisableVertexAttribArray(location as u32);
        }
        crate::gl::BindBuffer(crate::gl::ARRAY_BUFFER, 0);
        crate::gl::BindTexture(crate::gl::TEXTURE_2D, 0);
        crate::gl::BlendFunc(crate::gl::SRC_ALPHA, crate::gl::ONE_MINUS_SRC_ALPHA);
        crate::gl::UseProgram(0);
        self.stream.clear();
    }

    unsafe fn delete_textures(&mut self) {
        if !self.textures.is_empty() {
            crate::gl::DeleteTextures(self.textures.len() as i32, self.textures.as_ptr());
            self.textures.clear();
        }
    }

    /// Release the GL objects while the context still lives.
    pub unsafe fn delete(&mut self) {
        self.delete_textures();
        crate::gl::DeleteBuffers(1, &self.buffer);
        crate::gl::DeleteProgram(self.program);
    }
}

#[cfg(test)]
#[path = "hw_batch_tests.rs"]
mod tests;
