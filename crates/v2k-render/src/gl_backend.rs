mod hw_atlas;
mod hw_batch;
mod hw_fill;

use sdl2::video::{GLContext, Window};

use v2k_formats::models::{
    ModelFaceCullPlane, ModelFaceShading, ModelSlotClip, ModelSurfaceOrigin, ResolvedModelSlot,
};
use v2k_formats::system::{FogGradientEntry, PaletteEntry};
use v2k_formats::terrain::TerrainGrid;

use crate::camera::Camera;
use crate::config::ScalingMode;
use crate::model_near::vertex_admission;
use crate::projection::ProjectionEffect;
use crate::projection::{NativeViewportWords, SceneProjectionAuthority};
use crate::renderer::{
    CapturedFrame, ExternalFrameMode, FrameCaptureSource, ModelBillboardDraw, ModelDraw,
    RenderScene, RenderViewport, Renderer, TextureId, ViewPinMode, WorldSprite, WorldSpriteBlend,
    WorldSurfaceProjection, EXTERNAL_FRAME_SELECTORS, HALF_ADDITIVE_ALPHA,
};
use crate::scene_queue::{quad_packet, SceneQueue};
use crate::software::{ClipRect, FillSlot, MaterialId};

/// The frame's buffer: 16-bit (RGB565) as retail's Hardware renderer draws,
/// or full colour. Its rows run top first, as Direct3D's do, so the
/// rasterizer settles a pixel centre on an edge the way Direct3D does (top
/// and left edges in); `present` turns it the window's way up.
struct FrameTarget {
    framebuffer: u32,
    renderbuffers: [u32; 2],
    size: (u32, u32),
    full_colour: bool,
}

impl FrameTarget {
    unsafe fn new(size: (u32, u32), full_colour: bool) -> Option<Self> {
        if !crate::gl::GenFramebuffers::is_loaded() {
            return None;
        }
        // GL_RGB565 is newer than the 2.1 bindings.
        const RGB565: u32 = 0x8D62;
        let colour = if full_colour {
            crate::gl::RGBA8
        } else {
            RGB565
        };
        let mut target = Self {
            framebuffer: 0,
            renderbuffers: [0; 2],
            size,
            full_colour,
        };
        crate::gl::GenFramebuffers(1, &mut target.framebuffer);
        crate::gl::BindFramebuffer(crate::gl::FRAMEBUFFER, target.framebuffer);
        crate::gl::GenRenderbuffers(2, target.renderbuffers.as_mut_ptr());
        for (index, (format, attachment)) in [
            (colour, crate::gl::COLOR_ATTACHMENT0),
            (crate::gl::DEPTH_COMPONENT24, crate::gl::DEPTH_ATTACHMENT),
        ]
        .into_iter()
        .enumerate()
        {
            let buffer = target.renderbuffers[index];
            crate::gl::BindRenderbuffer(crate::gl::RENDERBUFFER, buffer);
            crate::gl::RenderbufferStorage(
                crate::gl::RENDERBUFFER,
                format,
                size.0 as i32,
                size.1 as i32,
            );
            crate::gl::FramebufferRenderbuffer(
                crate::gl::FRAMEBUFFER,
                attachment,
                crate::gl::RENDERBUFFER,
                buffer,
            );
        }
        if crate::gl::CheckFramebufferStatus(crate::gl::FRAMEBUFFER)
            == crate::gl::FRAMEBUFFER_COMPLETE
        {
            Some(target)
        } else {
            target.delete();
            None
        }
    }

    unsafe fn delete(&self) {
        crate::gl::BindFramebuffer(crate::gl::FRAMEBUFFER, 0);
        crate::gl::DeleteFramebuffers(1, &self.framebuffer);
        crate::gl::DeleteRenderbuffers(2, self.renderbuffers.as_ptr());
    }
}

/// 2-D overlays normally use conventional source-alpha compositing, while
/// authored Section-3 HUD layers select one of retail's sprite span families.
/// Keeping the modes explicit prevents a material flag from silently changing
/// every menu/text sprite in the backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OverlaySpriteBlend {
    ConventionalAlpha,
    Retail(WorldSpriteBlend),
}

fn overlay_sprite_filter(scaling_mode: ScalingMode, blend: OverlaySpriteBlend) -> i32 {
    match blend {
        // Section-3 material sprites carry authored keyed masks. The HUD path
        // already materializes them in its selected layout; interpolating the
        // upload again can erode opaque shell pixels along neighbouring layer
        // boundaries.
        OverlaySpriteBlend::Retail(_) => crate::gl::NEAREST as i32,
        OverlaySpriteBlend::ConventionalAlpha => {
            if scaling_mode == ScalingMode::Native {
                crate::gl::NEAREST as i32
            } else {
                // Classic modes emulate the filtered enlargement of the
                // complete 320×240/640×480 framebuffer on a modern output.
                crate::gl::LINEAR as i32
            }
        }
    }
}

unsafe fn compile_shader(kind: u32, source: &str) -> Result<u32, String> {
    let shader = crate::gl::CreateShader(kind);
    let source = std::ffi::CString::new(source).map_err(|e| e.to_string())?;
    let ptr = source.as_ptr();
    crate::gl::ShaderSource(shader, 1, &ptr, std::ptr::null());
    crate::gl::CompileShader(shader);
    let mut ok = 0;
    crate::gl::GetShaderiv(shader, crate::gl::COMPILE_STATUS, &mut ok);
    if ok == 0 {
        let mut len = 0;
        crate::gl::GetShaderiv(shader, crate::gl::INFO_LOG_LENGTH, &mut len);
        let mut log = vec![0u8; len.max(1) as usize];
        crate::gl::GetShaderInfoLog(
            shader,
            len,
            std::ptr::null_mut(),
            log.as_mut_ptr() as *mut _,
        );
        crate::gl::DeleteShader(shader);
        return Err(String::from_utf8_lossy(&log)
            .trim_end_matches('\0')
            .to_string());
    }
    Ok(shader)
}

/// 0x4AA390: MAG and MIN are LINEAR with Bilinear on, else NEAREST.
unsafe fn filter_texture(id: u32, bilinear: bool) {
    let filter = if bilinear {
        crate::gl::LINEAR
    } else {
        crate::gl::NEAREST
    } as i32;
    crate::gl::BindTexture(crate::gl::TEXTURE_2D, id);
    crate::gl::TexParameteri(crate::gl::TEXTURE_2D, crate::gl::TEXTURE_MIN_FILTER, filter);
    crate::gl::TexParameteri(crate::gl::TEXTURE_2D, crate::gl::TEXTURE_MAG_FILTER, filter);
}

fn flip_rgba_rows(rgba: &mut [u8], width: u32, height: u32) {
    let row_len = width as usize * 4;
    if row_len == 0 || rgba.len() != row_len.saturating_mul(height as usize) {
        return;
    }
    for top in 0..height as usize / 2 {
        let bottom = height as usize - 1 - top;
        let (head, tail) = rgba.split_at_mut(bottom * row_len);
        head[top * row_len..(top + 1) * row_len].swap_with_slice(&mut tail[..row_len]);
    }
}

/// Convert a unit model-face normal to the recovered Section-6 table slot.
///
/// `FUN_0046D3F0` dots the active signed integer light vector with an authored
/// signed-16 unit normal, shifts the result right by 19, then masks to four
/// bits. Local contexts use `(73,73,-73)`, the world its reduced Section-10
/// direction and frontend Klaus `(-100,50,-50)`. Their direction *and
/// magnitude* therefore belong to the render submission. The parser exposes
/// normalized float normals, so `32767 / 2^19` restores the equivalent
/// fixed-point bin scale. Callers pass VIEW-space normals
/// ([`view_light_normal`]).
const RETAIL_MODEL_NORMAL_TO_SHADE_BIN: f32 = 32_767.0 / 524_288.0;

fn retail_model_shade_index(
    normal: [f32; 3],
    light_direction_raw: [i32; 3],
    shade_shift: i32,
) -> usize {
    let dot_raw = normal[0] * light_direction_raw[0] as f32
        + normal[1] * light_direction_raw[1] as f32
        + normal[2] * light_direction_raw[2] as f32;
    let signed_bin = (dot_raw * RETAIL_MODEL_NORMAL_TO_SHADE_BIN).floor() as i32;
    retail_model_shade_slot(signed_bin, shade_shift)
}

/// FUN_004136C0/FUN_004138F0 shift the complete signed -8..7 lookup,
/// clamping at its two endpoints before applying the original 4-bit slot
/// layout. Slots 8..15 all resolve to Section-6 entry zero.
fn retail_model_shade_slot(signed_bin: i32, shade_shift: i32) -> usize {
    let slot = ((signed_bin + shade_shift).clamp(-8, 7) & 0x0f) as usize;
    if slot < 8 {
        slot
    } else {
        0
    }
}

/// `FUN_0046D3F0` in its own integers: the raw pool normal dotted with the
/// node's model-space light in wrapping 32-bit arithmetic, and the 4-bit
/// table slot of that dot shifted right by 19.
pub(crate) fn retail_model_shade_raw(
    table: Option<&[FogGradientEntry]>,
    normal_raw: [i32; 3],
    light_model_raw: [i32; 3],
    shade_shift: i32,
) -> Option<&FogGradientEntry> {
    let dot = light_model_raw[2]
        .wrapping_mul(normal_raw[2])
        .wrapping_add(light_model_raw[1].wrapping_mul(normal_raw[1]))
        .wrapping_add(light_model_raw[0].wrapping_mul(normal_raw[0]));
    let signed_bin = (((dot >> 19) & 0x0F) ^ 0x08) - 0x08;
    table?.get(retail_model_shade_slot(signed_bin, shade_shift))
}

pub(crate) fn retail_model_shade(
    table: Option<&[FogGradientEntry]>,
    normal: [f32; 3],
    light_direction_raw: [i32; 3],
    shade_shift: i32,
) -> Option<&FogGradientEntry> {
    table?.get(retail_model_shade_index(
        normal,
        light_direction_raw,
        shade_shift,
    ))
}

/// 43/44/C3/C4 carry one face-normal light value. The Gouraud families
/// instead carry distinct corner references; 03/04/83/84 carry no light.
pub(crate) fn model_lighting_normals(
    shading: ModelFaceShading,
    face_normal: [f32; 3],
    corner_normals: [[f32; 3]; 3],
) -> Option<[[f32; 3]; 3]> {
    match shading {
        ModelFaceShading::Flat => None,
        ModelFaceShading::FlatLit => Some([face_normal; 3]),
        ModelFaceShading::Gouraud => Some(corner_normals),
    }
}

/// The VIEW-space normal `FUN_0046D3F0` effectively dots with the light.
///
/// `FUN_00466160` brings the context's light into model space through the
/// node's VIEW axes (camera rows times model basis), so the light is fixed to
/// the camera. `basis` holds the camera's GL rows (x right, y up, z toward
/// the viewer); retail VIEW Z looks forward.
///
/// This is the fallback for producers without an owned integer frame.
/// [`model_face_shades`] prefers the raw model-space light/normal dot when the
/// mesh carries one.
pub(crate) fn view_light_normal(
    basis: [[f32; 3]; 3],
    orientation: [[f32; 3]; 3],
    normal: [f32; 3],
) -> [f32; 3] {
    let world = transform_model_light_normal(orientation, normal);
    [
        dot3(basis[0], world),
        dot3(basis[1], world),
        -dot3(basis[2], world),
    ]
}

pub(crate) fn transform_model_light_normal(
    orientation: [[f32; 3]; 3],
    normal: [f32; 3],
) -> [f32; 3] {
    let v: [f32; 3] = std::array::from_fn(|axis| dot3(orientation[axis], normal));
    let magnitude = dot3(v, v).sqrt();
    if magnitude > 0.0 {
        v.map(|component| component / magnitude)
    } else {
        // Normal refs 0/1 are a real zero-direction light lookup. Inventing
        // an upward normal changes their Section-6 slot from zero to four.
        [0.0; 3]
    }
}

/// Callback-resolved model vertices, shared by every backend: the world
/// points the projector sees (`None` when a callback rejects the vertex) and
/// near-plane admission.
pub(crate) struct ResolvedModelVertices {
    pub(crate) world: Vec<Option<[f32; 3]>>,
    pub(crate) admitted: Vec<bool>,
}

/// Resolve every vertex of `draw` through its type callbacks, external
/// frame and surface policy, then admit it against the near plane.
pub(crate) fn resolve_model_vertices(
    draw: &ModelDraw<'_>,
    camera_position: [f32; 3],
    camera_basis: [[f32; 3]; 3],
) -> ResolvedModelVertices {
    let mesh = draw.mesh;
    let vertices = mesh.vertices;
    let vertex_type_flags = mesh.vertex_type_flags;
    let orientation = draw.transform.orientation;
    let position = draw.transform.position;
    let extra_scale = draw.transform.scale;
    let view_pin_mode = draw.view_pin;
    let world_surface = draw.world_surface;
    let external_frame_mode = draw.external_frame;
    let scale = extra_scale / 100.0_f32;
    let vertex_for = |idx: usize| -> Option<[f32; 3]> {
        if mesh
            .vertex_clip
            .get(idx)
            .is_some_and(|clip| *clip != ModelSlotClip::Clear)
        {
            return None;
        }
        let v = vertices.get(idx)?;
        let type_flag = vertex_type_flags.get(idx).copied().unwrap_or_default();
        let mut raw = [v[0] as f32, v[1] as f32, v[2] as f32];
        if type_flag == 14 {
            raw = apply_external_frame_operands(
                raw,
                external_frame_mode,
                orientation,
                position,
                extra_scale,
            );
        }
        if view_pin_mode == ViewPinMode::Raw
            || !matches!(type_flag, 13 | 12)
            || draw.surface_resolution == crate::renderer::ModelSurfaceResolution::ContextResolved
        {
            return Some(raw);
        }
        if type_flag == 13 {
            match view_pin_mode {
                ViewPinMode::Disabled => return None,
                ViewPinMode::CameraFacing => {
                    return Some(retail_view_pin_vertex(
                        raw,
                        orientation,
                        position,
                        extra_scale,
                        camera_position,
                        camera_basis,
                    ));
                }
                ViewPinMode::WorldSurface => {
                    return world_surface.and_then(|surface| {
                        let resolved = retail_world_surface_vertex(
                            raw,
                            orientation,
                            position,
                            extra_scale,
                            surface,
                        );
                        (resolved.clip == ModelSlotClip::Clear)
                            .then(|| resolved.position_raw.map(|value| value as f32))
                    });
                }
                ViewPinMode::Raw => return Some(raw),
            }
        }
        // tf 12: pure alias except in world contexts, where FUN_00433FA0's
        // swapped handlers ground Y onto the sampled terrain height.
        match view_pin_mode {
            ViewPinMode::WorldSurface => world_surface.map(|surface| {
                retail_world_surface_alias_vertex(
                    raw,
                    orientation,
                    position,
                    extra_scale,
                    surface.terrain,
                )
            }),
            _ => Some(raw),
        }
    };

    // The retail face handler computes every corner callback before applying
    // the combined clip-byte lookup. Resolve once per submitted model so an
    // inclusive sea-band rejection drops the complete face and both colour
    // passes observe the same animated surface sample.
    let resolved_vertices = (0..vertices.len()).map(vertex_for).collect::<Vec<_>>();
    // The projector sees callback-resolved world points. Type-14 selector
    // outputs bypass O in retail; use the same explicit world conversion as
    // edge submission instead of testing intrinsic raw-local coordinates.
    let world_vertices = (0..resolved_vertices.len())
        .map(|index| {
            if let Some(v2k_formats::models::ModelVertexProjection::WorldPoint(world)) =
                mesh.vertex_projection.get(index)
            {
                return resolved_vertices[index].map(|_| world.map(|component| component as f32));
            }
            edge_endpoint_world(
                index,
                vertices,
                vertex_type_flags,
                &resolved_vertices,
                external_frame_mode,
                orientation,
                position,
                scale,
            )
        })
        .collect::<Vec<_>>();
    let vertex_admitted = vertex_admission(
        draw.near_clip,
        &world_vertices,
        mesh.vertex_projection,
        camera_position,
        camera_basis[2],
    );
    ResolvedModelVertices {
        world: world_vertices,
        admitted: vertex_admitted,
    }
}

/// OpenGL 2.1 fixed-function renderer.
pub struct GlRenderer {
    window: Window,
    _gl_context: GLContext,
    output_width: u32,
    output_height: u32,
    reference_width: u32,
    reference_height: u32,
    width: u32,
    height: u32,
    scaling_mode: ScalingMode,
    ui_submission_policy: crate::ui_mapping::UiSubmissionPolicy,
    viewport: RenderViewport,
    full_colour: bool,
    frame_target: Option<FrameTarget>,
    scene_projection_authority: crate::projection::SceneProjectionAuthority,
    /// Retail's producers and queue, in physical viewport pixels.
    scene: SceneQueue,
    /// Its Hardware drain.
    hw: hw_batch::HwBatch,
}

/// Retail's frame arena, in proportion to the larger screens.
const ARENA_BYTES: usize = 4 * crate::software::WORLD_ARENA_BYTES;

impl GlRenderer {
    /// Create an OpenGL renderer from an SDL2 window (takes ownership).
    pub fn new(window: Window, width: u32, height: u32) -> Result<Self, String> {
        let gl_context = window.gl_create_context()?;
        window.gl_make_current(&gl_context)?;

        // Load GL function pointers
        crate::gl::load_with(|s| window.subsystem().gl_get_proc_address(s) as *const _);

        unsafe {
            crate::gl::Viewport(0, 0, width as i32, height as i32);
        }

        // Enable vsync
        window
            .subsystem()
            .gl_set_swap_interval(sdl2::video::SwapInterval::VSync)
            .ok();

        let version = unsafe {
            let p = crate::gl::GetString(crate::gl::VERSION);
            if p.is_null() {
                "unknown".to_string()
            } else {
                std::ffi::CStr::from_ptr(p as *const _)
                    .to_string_lossy()
                    .to_string()
            }
        };
        eprintln!("OpenGL initialized: {}", version);

        let hw = unsafe { hw_batch::HwBatch::new()? };
        Ok(Self {
            scene: SceneQueue::new([width, height], ARENA_BYTES),
            hw,
            window,
            _gl_context: gl_context,
            output_width: width,
            output_height: height,
            reference_width: width,
            reference_height: height,
            width,
            height,
            scaling_mode: ScalingMode::Native,
            ui_submission_policy: Default::default(),
            viewport: RenderViewport::for_output(width, height, width, height, ScalingMode::Native),
            full_colour: true,
            frame_target: None,
            scene_projection_authority: crate::projection::SceneProjectionAuthority::default(),
        })
    }

    /// Draw what is queued, at the software backend's flush points: before
    /// any immediate draw, and where the frame ends or is read.
    fn flush(&mut self) {
        self.bind_render_target();
        let clip = self.screen_clip();
        let Self { scene, hw, .. } = self;
        scene.drain(|slot, packet, materials, depth| unsafe {
            hw.push(slot, packet, depth, materials, clip);
        });
        unsafe {
            // Queued draws take the whole screen, whatever clips 2-D now.
            let clipped = crate::gl::IsEnabled(crate::gl::SCISSOR_TEST) != 0;
            crate::gl::Disable(crate::gl::SCISSOR_TEST);
            self.draw_batch();
            if clipped {
                crate::gl::Enable(crate::gl::SCISSOR_TEST);
            }
        }
    }

    unsafe fn draw_batch(&mut self) {
        let size = (self.viewport.physical_width, self.viewport.physical_height);
        self.hw.draw(size, self.frame_target.is_some());
        crate::gl::Disable(crate::gl::BLEND);
    }

    fn screen_clip(&self) -> ClipRect {
        ClipRect {
            x0: 0,
            y0: 0,
            x1: self.viewport.physical_width as i16,
            y1: self.viewport.physical_height as i16,
        }
    }

    /// A 2-D position in the queue's physical pixels.
    fn physical(&self, (x, y): (i32, i32)) -> (i32, i32) {
        let viewport = self.viewport;
        let scale = |value: i32, to: u32, from: u32| {
            (i64::from(value) * i64::from(to) / i64::from(from.max(1))) as i32
        };
        (
            scale(x, viewport.physical_width, viewport.logical_width),
            scale(y, viewport.physical_height, viewport.logical_height),
        )
    }

    fn update_render_viewport(&mut self) {
        self.flush();
        self.viewport = RenderViewport::for_output(
            self.output_width,
            self.output_height,
            self.reference_width,
            self.reference_height,
            self.scaling_mode,
        );
        self.width = self.viewport.logical_width;
        self.height = self.viewport.logical_height;
        self.scene.size = [self.viewport.physical_width, self.viewport.physical_height];
        self.sync_frame_target();
        self.bind_render_target();
    }

    /// Create or resize the frame's target to match the setting.
    fn sync_frame_target(&mut self) {
        let wanted = ((self.output_width, self.output_height), self.full_colour);
        if self
            .frame_target
            .as_ref()
            .map(|target| (target.size, target.full_colour))
            == Some(wanted)
        {
            return;
        }
        unsafe {
            if let Some(target) = self.frame_target.take() {
                target.delete();
            }
            self.frame_target = FrameTarget::new(wanted.0, wanted.1);
            if self.frame_target.is_none() && !self.full_colour {
                eprintln!("16-bit OpenGL target unavailable; drawing in full colour");
                self.full_colour = true;
            }
            if self
                .frame_target
                .as_ref()
                .is_some_and(|target| !target.full_colour)
            {
                crate::gl::Disable(crate::gl::DITHER);
            } else {
                crate::gl::Enable(crate::gl::DITHER);
            }
        }
        self.bind_render_target();
    }

    fn bind_render_target(&self) {
        unsafe {
            if let Some(target) = &self.frame_target {
                crate::gl::BindFramebuffer(crate::gl::FRAMEBUFFER, target.framebuffer);
            }
            crate::gl::Viewport(
                self.viewport.x,
                self.target_viewport_y(),
                self.viewport.physical_width as i32,
                self.viewport.physical_height as i32,
            );
        }
    }

    /// The viewport's first row in the bound buffer: from the top in the
    /// frame's target, from the bottom in the window's own buffer. Either way
    /// the window shows the same margins.
    fn target_viewport_y(&self) -> i32 {
        if self.frame_target.is_some() {
            self.output_height as i32 - self.viewport.physical_height as i32 - self.viewport.y
        } else {
            self.viewport.y
        }
    }

    /// `glOrtho`'s bottom and top for a frame `height` high whose y runs down.
    fn ortho_rows(&self, height: f64) -> (f64, f64) {
        if self.frame_target.is_some() {
            (0.0, height)
        } else {
            (height, 0.0)
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_overlay_sprite(
        &mut self,
        rgba: &[u8],
        width: u32,
        height: u32,
        x: i32,
        y: i32,
        blend: OverlaySpriteBlend,
    ) {
        let x0 = x as f32;
        let y0 = y as f32;
        let x1 = x0 + width as f32;
        let y1 = y0 + height as f32;
        self.draw_overlay_sprite_corners(
            rgba,
            width,
            height,
            [(x0, y0), (x1, y0), (x1, y1), (x0, y1)],
            blend,
        );
    }

    fn draw_overlay_sprite_corners(
        &mut self,
        rgba: &[u8],
        width: u32,
        height: u32,
        corners: [(f32, f32); 4],
        blend: OverlaySpriteBlend,
    ) {
        if rgba.is_empty() || width == 0 || height == 0 {
            return;
        }

        let filter = overlay_sprite_filter(self.scaling_mode, blend);
        unsafe {
            crate::gl::MatrixMode(crate::gl::PROJECTION);
            crate::gl::PushMatrix();
            crate::gl::LoadIdentity();
            let (bottom, top) = self.ortho_rows(self.height as f64);
            crate::gl::Ortho(0.0, self.width as f64, bottom, top, -1.0, 1.0);
            crate::gl::MatrixMode(crate::gl::MODELVIEW);
            crate::gl::PushMatrix();
            crate::gl::LoadIdentity();

            crate::gl::Disable(crate::gl::DEPTH_TEST);
            crate::gl::Disable(crate::gl::CULL_FACE);
            crate::gl::Enable(crate::gl::TEXTURE_2D);
            let opacity = match blend {
                OverlaySpriteBlend::ConventionalAlpha => {
                    crate::gl::Disable(crate::gl::ALPHA_TEST);
                    crate::gl::Enable(crate::gl::BLEND);
                    crate::gl::BlendFunc(crate::gl::SRC_ALPHA, crate::gl::ONE_MINUS_SRC_ALPHA);
                    1.0
                }
                OverlaySpriteBlend::Retail(WorldSpriteBlend::Masked) => {
                    crate::gl::Enable(crate::gl::ALPHA_TEST);
                    crate::gl::AlphaFunc(crate::gl::GREATER, 0.5);
                    crate::gl::Disable(crate::gl::BLEND);
                    1.0
                }
                OverlaySpriteBlend::Retail(WorldSpriteBlend::Additive) => {
                    crate::gl::Enable(crate::gl::ALPHA_TEST);
                    crate::gl::AlphaFunc(crate::gl::GREATER, 0.5);
                    crate::gl::Enable(crate::gl::BLEND);
                    crate::gl::BlendFunc(crate::gl::ONE, crate::gl::ONE);
                    1.0
                }
                OverlaySpriteBlend::Retail(WorldSpriteBlend::HalfAdditive) => {
                    crate::gl::Enable(crate::gl::ALPHA_TEST);
                    crate::gl::AlphaFunc(crate::gl::GREATER, 0.0);
                    crate::gl::Enable(crate::gl::BLEND);
                    crate::gl::BlendFunc(crate::gl::ONE, crate::gl::ONE_MINUS_SRC_ALPHA);
                    HALF_ADDITIVE_ALPHA
                }
            };

            let mut tex_id: u32 = 0;
            crate::gl::GenTextures(1, &mut tex_id);
            crate::gl::BindTexture(crate::gl::TEXTURE_2D, tex_id);
            crate::gl::TexParameteri(crate::gl::TEXTURE_2D, crate::gl::TEXTURE_MIN_FILTER, filter);
            crate::gl::TexParameteri(crate::gl::TEXTURE_2D, crate::gl::TEXTURE_MAG_FILTER, filter);
            crate::gl::TexParameteri(
                crate::gl::TEXTURE_2D,
                crate::gl::TEXTURE_WRAP_S,
                crate::gl::CLAMP_TO_EDGE as i32,
            );
            crate::gl::TexParameteri(
                crate::gl::TEXTURE_2D,
                crate::gl::TEXTURE_WRAP_T,
                crate::gl::CLAMP_TO_EDGE as i32,
            );
            crate::gl::TexImage2D(
                crate::gl::TEXTURE_2D,
                0,
                crate::gl::RGBA as i32,
                width as i32,
                height as i32,
                0,
                crate::gl::RGBA,
                crate::gl::UNSIGNED_BYTE,
                rgba.as_ptr() as *const _,
            );

            crate::gl::Color4f(1.0, 1.0, 1.0, opacity);
            crate::gl::Begin(crate::gl::QUADS);
            crate::gl::TexCoord2f(0.0, 0.0);
            crate::gl::Vertex2f(corners[0].0, corners[0].1);
            crate::gl::TexCoord2f(1.0, 0.0);
            crate::gl::Vertex2f(corners[1].0, corners[1].1);
            crate::gl::TexCoord2f(1.0, 1.0);
            crate::gl::Vertex2f(corners[2].0, corners[2].1);
            crate::gl::TexCoord2f(0.0, 1.0);
            crate::gl::Vertex2f(corners[3].0, corners[3].1);
            crate::gl::End();

            crate::gl::DeleteTextures(1, &tex_id);
            crate::gl::Disable(crate::gl::ALPHA_TEST);
            crate::gl::Disable(crate::gl::BLEND);
            crate::gl::Disable(crate::gl::TEXTURE_2D);
            crate::gl::Color4f(1.0, 1.0, 1.0, 1.0);
            crate::gl::MatrixMode(crate::gl::PROJECTION);
            crate::gl::PopMatrix();
            crate::gl::MatrixMode(crate::gl::MODELVIEW);
            crate::gl::PopMatrix();
        }
    }
}

impl Drop for GlRenderer {
    fn drop(&mut self) {
        // A live renderer switch creates the replacement first, which may
        // leave another context current. Delete into this one.
        let _ = self.window.gl_make_current(&self._gl_context);
        unsafe { self.hw.delete() };
    }
}

/// `FUN_0046D3F0` authored-plane rejection in world coordinates.
///
/// Applying the model orientation to both the raw normal and anchor is
/// algebraically identical to retail's camera-relative model-space test. The
/// strict sign matters: a camera exactly on the plane rejects the face.
pub fn authored_face_plane_visible(
    plane: ModelFaceCullPlane,
    orientation: [[f32; 3]; 3],
    position: [f32; 3],
    model_scale: f32,
    camera: [f32; 3],
) -> bool {
    let orientation = orientation.map(|row| row.map(f64::from));
    let normal = plane.normal_raw.map(f64::from);
    let world_normal = [
        dot3_f64(orientation[0], normal),
        dot3_f64(orientation[1], normal),
        dot3_f64(orientation[2], normal),
    ];
    let scale = f64::from(model_scale) / 100.0;
    let anchor = plane.anchor_raw.map(|component| component * scale);
    let world_anchor = [
        f64::from(position[0]) + dot3_f64(orientation[0], anchor),
        f64::from(position[1]) + dot3_f64(orientation[1], anchor),
        f64::from(position[2]) + dot3_f64(orientation[2], anchor),
    ];
    let camera_relative_anchor = [
        world_anchor[0] - f64::from(camera[0]),
        world_anchor[1] - f64::from(camera[1]),
        world_anchor[2] - f64::from(camera[2]),
    ];
    dot3_f64(world_normal, camera_relative_anchor) < 0.0
}

fn dot3_f64(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

const RETAIL_VIEW_PIN_Y: f32 = -32767.0 / 256.0;

/// `FUN_0046EBD0` type-13 transform expressed around the backend's local-model
/// matrix. Retail preserves the source point's view X/Z and replaces view Y
/// with signed -32767 in the 8.8 world domain; the far (`FUN_0046EC60`) and
/// transform-only (`FUN_0046EB60`) handlers pin the same way. The returned point is converted
/// back to raw local coordinates because the caller reapplies the model
/// scale, orientation and translation.
fn retail_view_pin_vertex(
    raw: [f32; 3],
    orientation: [[f32; 3]; 3],
    position: [f32; 3],
    model_scale: f32,
    camera: [f32; 3],
    view_basis: [[f32; 3]; 3],
) -> [f32; 3] {
    let scale = model_scale / 100.0;
    let local = [raw[0] * scale, raw[1] * scale, raw[2] * scale];
    let world = [
        position[0] + dot3(orientation[0], local),
        position[1] + dot3(orientation[1], local),
        position[2] + dot3(orientation[2], local),
    ];
    let camera_relative = [
        world[0] - camera[0],
        world[1] - camera[1],
        world[2] - camera[2],
    ];
    let view_x = dot3(camera_relative, view_basis[0]);
    let view_z = dot3(camera_relative, view_basis[2]);
    let pinned_world = [
        camera[0]
            + view_basis[0][0] * view_x
            + view_basis[1][0] * RETAIL_VIEW_PIN_Y
            + view_basis[2][0] * view_z,
        camera[1]
            + view_basis[0][1] * view_x
            + view_basis[1][1] * RETAIL_VIEW_PIN_Y
            + view_basis[2][1] * view_z,
        camera[2]
            + view_basis[0][2] * view_x
            + view_basis[1][2] * RETAIL_VIEW_PIN_Y
            + view_basis[2][2] * view_z,
    ];
    world_point_as_raw_local(pinned_world, orientation, position, model_scale)
}

/// Exact signed-word bilinear sampler used by `FUN_00445860`.
fn retail_terrain_height_raw(terrain: &TerrainGrid, x_raw: i16, z_raw: i16) -> i16 {
    let x_word = x_raw as u16;
    let z_word = z_raw as u16;
    let x0 = usize::from(x_word >> 8);
    let z0 = usize::from(z_word >> 8);
    let x1 = (x0 + 1) & 0xff;
    let z1 = (z0 + 1) & 0xff;
    let x_fraction = i32::from(x_word & 0xff);
    let z_fraction = i32::from(z_word & 0xff);
    let height = |x: usize, z: usize| {
        i32::from(terrain.cell(x, z).expect("complete 256x256 terrain").height as i8) << 5
    };

    let h00 = height(x0, z0);
    let h10 = height(x1, z0);
    let h01 = height(x0, z1);
    let h11 = height(x1, z1);
    let along_x0 = (((h10 - h00) * x_fraction) >> 8) + h00;
    let along_x1 = (((h11 - h01) * x_fraction) >> 8) + h01;
    ((((along_x1 - along_x0) * z_fraction) >> 8) + along_x0) as i16
}

fn retail_q31_mul(value: i32, multiplier: i32) -> i32 {
    ((i64::from(value) * i64::from(multiplier)) >> 31) as i32
}

/// World callback installed for type-13 records by `FUN_00433FA0`.
///
/// `FUN_004349C0`/`FUN_00435090`/`FUN_00435780` perform one surface sample,
/// one Section-10-direction X/Z correction, and one endpoint resample. The
/// sea +/-0x96 interval is an inclusive clip band; it is not a distance cap.
pub fn retail_world_surface_vertex(
    raw: [f32; 3],
    orientation: [[f32; 3]; 3],
    position: [f32; 3],
    model_scale: f32,
    projection: WorldSurfaceProjection<'_>,
) -> ResolvedModelSlot {
    let scale = model_scale / 100.0;
    let local = [raw[0] * scale, raw[1] * scale, raw[2] * scale];
    let world = [
        position[0] + dot3(orientation[0], local),
        position[1] + dot3(orientation[1], local),
        position[2] + dot3(orientation[2], local),
    ];
    let mut result = retail_world_surface_point(world, projection);
    result.position_raw = if result.clip == ModelSlotClip::SurfaceBand {
        raw.map(f64::from)
    } else {
        world_point_as_raw_local(
            result
                .world_point
                .unwrap()
                .map(|component| component as f32),
            orientation,
            position,
            model_scale,
        )
        .map(f64::from)
    };
    result
}

/// Project an owned external-frame endpoint directly, before any body-space
/// representation. 4349C0 first invokes its source callback (including 6ECF0).
pub fn retail_world_surface_point(
    world: [f32; 3],
    projection: WorldSurfaceProjection<'_>,
) -> ResolvedModelSlot {
    let mut world_raw = world.map(|component| (component * 256.0).round() as i32);
    let sample_x = world_raw[0] as i16;
    let sample_z = world_raw[2] as i16;
    let terrain_y = retail_terrain_height_raw(projection.terrain, sample_x, sample_z);
    let sea_y = projection.terrain.sea_level_raw();

    let use_wave_surface = world_raw[1] > i32::from(sea_y) + 0x96 || terrain_y > sea_y;
    let initial_surface = if use_wave_surface {
        projection.wave_surface_raw(sample_x, sample_z, terrain_y)
    } else if world_raw[1] >= i32::from(sea_y) - 0x96 {
        // 4349C0 sets clip40 without discarding the source coordinates. A
        // linked tf11 copies both; a later spatial generator may use XYZ and
        // compute a fresh clip result of its own.
        return ResolvedModelSlot {
            position_raw: world_raw.map(f64::from),
            world_point: Some(world_raw.map(|component| f64::from(component) / 256.0)),
            native_view_point: None,
            clip: ModelSlotClip::SurfaceBand,
            surface_origin: ModelSurfaceOrigin::ViewPin,
        };
    } else {
        terrain_y
    };

    let vertical_delta = world_raw[1] - i32::from(initial_surface);
    world_raw[0] =
        world_raw[0].wrapping_add(retail_q31_mul(vertical_delta, projection.slope_x_q31));
    world_raw[2] =
        world_raw[2].wrapping_add(retail_q31_mul(vertical_delta, projection.slope_z_q31));

    let endpoint_x = world_raw[0] as i16;
    let endpoint_z = world_raw[2] as i16;
    let endpoint_terrain = retail_terrain_height_raw(projection.terrain, endpoint_x, endpoint_z);
    world_raw[1] = i32::from(if use_wave_surface {
        projection.wave_surface_raw(endpoint_x, endpoint_z, endpoint_terrain)
    } else {
        endpoint_terrain
    });

    let endpoint_world = world_raw.map(|component| component as f32 / 256.0);
    ResolvedModelSlot {
        position_raw: world_raw.map(f64::from),
        world_point: Some(endpoint_world.map(f64::from)),
        native_view_point: None,
        clip: ModelSlotClip::Clear,
        surface_origin: ModelSurfaceOrigin::ViewPin,
    }
}

/// `FUN_004340B0`/`FUN_004343A0`/`FUN_004346B0` — the tf-12 entries that world
/// setup (`FUN_00433FA0`) installs next to the type-13 family. The swapped
/// handler copies slot a's position, rotates it into object-relative world
/// offsets, replaces Y with the exact `FUN_00445860` bilinear terrain sample at
/// that world X/Z relative to the object origin, and rotates back. Unlike the
/// type-13 family there is no slope correction, wave surface, or sea-band clip:
/// the sample is always plain terrain. This is what grounds tree-trunk bases
/// and shadow quads in world draws; default/menu contexts keep the pure alias.
pub fn retail_world_surface_alias_vertex(
    raw: [f32; 3],
    orientation: [[f32; 3]; 3],
    position: [f32; 3],
    model_scale: f32,
    terrain: &TerrainGrid,
) -> [f32; 3] {
    let scale = model_scale / 100.0;
    let local = [raw[0] * scale, raw[1] * scale, raw[2] * scale];
    let world = [
        position[0] + dot3(orientation[0], local),
        position[1] + dot3(orientation[1], local),
        position[2] + dot3(orientation[2], local),
    ];
    let sample_x = ((world[0] * 256.0).round() as i32) as i16;
    let sample_z = ((world[2] * 256.0).round() as i32) as i16;
    let terrain_y = retail_terrain_height_raw(terrain, sample_x, sample_z);
    let grounded_world = [world[0], i32::from(terrain_y) as f32 / 256.0, world[2]];
    world_point_as_raw_local(grounded_world, orientation, position, model_scale)
}

fn model_local_as_world(
    raw: [f32; 3],
    orientation: [[f32; 3]; 3],
    position: [f32; 3],
    scale: f32,
) -> [f32; 3] {
    [
        position[0]
            + (orientation[0][0] * raw[0]
                + orientation[0][1] * raw[1]
                + orientation[0][2] * raw[2])
                * scale,
        position[1]
            + (orientation[1][0] * raw[0]
                + orientation[1][1] * raw[1]
                + orientation[1][2] * raw[2])
                * scale,
        position[2]
            + (orientation[2][0] * raw[0]
                + orientation[2][1] * raw[1]
                + orientation[2][2] * raw[2])
                * scale,
    ]
}

fn type14_selector_world(
    authored: [f64; 3],
    external_frame_mode: ExternalFrameMode,
) -> Option<[f32; 3]> {
    match external_frame_mode {
        ExternalFrameMode::Raw => None,
        ExternalFrameMode::WorldPoint(world) => Some(world),
        ExternalFrameMode::SelectorWorldPoints(points) => {
            let selector = authored[0] as i32;
            (0..EXTERNAL_FRAME_SELECTORS as i32)
                .contains(&selector)
                .then(|| points[selector as usize])
                .flatten()
        }
    }
}

/// World endpoint for one model-edge vertex. Type-14 uses the callback world
/// point when the live Sub-H/static frame supplied one; everything else keeps
/// the raw-local → world map the mesh already uses.
#[allow(clippy::too_many_arguments)]
pub fn edge_endpoint_world(
    index: usize,
    vertices: &[[f64; 3]],
    vertex_type_flags: &[i16],
    resolved_vertices: &[Option<[f32; 3]>],
    external_frame_mode: ExternalFrameMode,
    orientation: [[f32; 3]; 3],
    position: [f32; 3],
    scale: f32,
) -> Option<[f32; 3]> {
    if vertex_type_flags.get(index).copied() == Some(14) {
        if let Some(authored) = vertices.get(index) {
            if let Some(world) = type14_selector_world(*authored, external_frame_mode) {
                return Some(world);
            }
        }
    }
    resolved_vertices
        .get(index)
        .copied()
        .flatten()
        .map(|raw| model_local_as_world(raw, orientation, position, scale))
}

fn apply_external_frame_operands(
    raw: [f32; 3],
    external_frame_mode: ExternalFrameMode,
    orientation: [[f32; 3]; 3],
    position: [f32; 3],
    extra_scale: f32,
) -> [f32; 3] {
    match external_frame_mode {
        ExternalFrameMode::Raw => raw,
        ExternalFrameMode::WorldPoint(world) => {
            world_point_as_raw_local(world, orientation, position, extra_scale)
        }
        ExternalFrameMode::SelectorWorldPoints(points) => {
            let selector = raw[0] as i32;
            if (0..EXTERNAL_FRAME_SELECTORS as i32).contains(&selector) {
                if let Some(world) = points[selector as usize] {
                    world_point_as_raw_local(world, orientation, position, extra_scale)
                } else {
                    raw
                }
            } else {
                raw
            }
        }
    }
}

/// Re-express a callback-produced world point in the backend's raw local
/// coordinate contract. `FUN_0046ECF0`/`FUN_0046EE70`/`FUN_0046F010` bypass
/// the ordinary model transform after invoking the type-14 callback; this
/// inverse makes the later OpenGL model matrix produce the same world point.
pub fn world_point_as_raw_local(
    world: [f32; 3],
    orientation: [[f32; 3]; 3],
    position: [f32; 3],
    model_scale: f32,
) -> [f32; 3] {
    let scale = model_scale / 100.0;
    let delta = [
        world[0] - position[0],
        world[1] - position[1],
        world[2] - position[2],
    ];
    [
        dot3(
            delta,
            [orientation[0][0], orientation[1][0], orientation[2][0]],
        ) / scale,
        dot3(
            delta,
            [orientation[0][1], orientation[1][1], orientation[2][1]],
        ) / scale,
        dot3(
            delta,
            [orientation[0][2], orientation[1][2], orientation[2][2]],
        ) / scale,
    ]
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl Renderer for GlRenderer {
    fn backend_name(&self) -> &str {
        "OpenGL 2.1"
    }

    fn begin_scene(&mut self, scene: RenderScene) {
        self.flush();
        self.scene.begin_scene(scene);
        self.scene.drop_wrapped_ribbons = crate::edge_quads::drop_wrapped_ribbons();
        self.scene_projection_authority = Default::default();
        // The 2-D draws are fixed-function: no previous state survives.
        unsafe {
            crate::gl::UseProgram(0);
            crate::gl::ActiveTexture(crate::gl::TEXTURE0);
            crate::gl::BindTexture(crate::gl::TEXTURE_2D, 0);
            crate::gl::Disable(crate::gl::TEXTURE_2D);
            crate::gl::Disable(crate::gl::BLEND);
            crate::gl::Disable(crate::gl::ALPHA_TEST);
            crate::gl::Disable(crate::gl::SCISSOR_TEST);
            crate::gl::Disable(crate::gl::DEPTH_TEST);
            crate::gl::Disable(crate::gl::CULL_FACE);
            crate::gl::BlendFunc(crate::gl::SRC_ALPHA, crate::gl::ONE_MINUS_SRC_ALPHA);
            crate::gl::Color4f(1.0, 1.0, 1.0, 1.0);
        }
    }

    fn clear(&mut self, r: f32, g: f32, b: f32) {
        self.flush();
        unsafe {
            crate::gl::Disable(crate::gl::SCISSOR_TEST);
            let inset = self.viewport.physical_width != self.output_width
                || self.viewport.physical_height != self.output_height;
            if inset {
                crate::gl::ClearColor(0.0, 0.0, 0.0, 1.0);
                crate::gl::Clear(crate::gl::COLOR_BUFFER_BIT | crate::gl::DEPTH_BUFFER_BIT);
                crate::gl::Enable(crate::gl::SCISSOR_TEST);
                crate::gl::Scissor(
                    self.viewport.x,
                    self.target_viewport_y(),
                    self.viewport.physical_width as i32,
                    self.viewport.physical_height as i32,
                );
            }
            crate::gl::ClearColor(r, g, b, 1.0);
            crate::gl::Clear(crate::gl::COLOR_BUFFER_BIT | crate::gl::DEPTH_BUFFER_BIT);
            crate::gl::Disable(crate::gl::SCISSOR_TEST);
        }
    }

    fn set_depth_buffer(&mut self, on: bool) {
        self.flush();
        self.hw.depth_test = on;
    }

    fn set_solid_fixes(&mut self, own_blend: bool, fog_once: bool) {
        self.hw.set_solid_fixes(own_blend, fog_once);
    }

    fn set_full_colour(&mut self, on: bool) {
        if self.full_colour != on {
            self.flush();
            self.full_colour = on;
            self.sync_frame_target();
        }
    }

    fn present(&mut self) {
        self.flush();
        // The atlas may start over between frames.
        unsafe { self.hw.begin_frame() };
        if let Some(target) = &self.frame_target {
            let (width, height) = (target.size.0 as i32, target.size.1 as i32);
            unsafe {
                crate::gl::Disable(crate::gl::SCISSOR_TEST);
                crate::gl::BindFramebuffer(crate::gl::READ_FRAMEBUFFER, target.framebuffer);
                crate::gl::BindFramebuffer(crate::gl::DRAW_FRAMEBUFFER, 0);
                // Top row first in the target, bottom row first in the window.
                crate::gl::BlitFramebuffer(
                    0,
                    0,
                    width,
                    height,
                    0,
                    height,
                    width,
                    0,
                    crate::gl::COLOR_BUFFER_BIT,
                    crate::gl::NEAREST,
                );
                crate::gl::BindFramebuffer(crate::gl::FRAMEBUFFER, 0);
            }
        }
        self.window.gl_swap_window();
        self.bind_render_target();
    }

    fn capture_frame(&mut self, source: FrameCaptureSource) -> Option<CapturedFrame> {
        let width = self.viewport.physical_width;
        let height = self.viewport.physical_height;
        let byte_len = usize::try_from(width)
            .ok()?
            .checked_mul(usize::try_from(height).ok()?)?
            .checked_mul(4)?;
        let mut rgba = vec![0; byte_len];
        self.flush();
        let from_target = self.frame_target.is_some() && source == FrameCaptureSource::CurrentScene;

        unsafe {
            // Presented reads the completed swap; CurrentScene reads the
            // unfinished BACK target without making an intermediate frame
            // visible. Both exclude any 4:3 letterbox bars.
            // With a 16-bit target the unfinished frame is in it, and the
            // presented one is in the window's front buffer as before.
            let target = self.frame_target.as_ref();
            match (source, target) {
                (FrameCaptureSource::CurrentScene, Some(_)) => {
                    crate::gl::ReadBuffer(crate::gl::COLOR_ATTACHMENT0)
                }
                (FrameCaptureSource::CurrentScene, None) => crate::gl::ReadBuffer(crate::gl::BACK),
                (FrameCaptureSource::Presented, _) => {
                    if target.is_some() {
                        crate::gl::BindFramebuffer(crate::gl::FRAMEBUFFER, 0);
                    }
                    crate::gl::ReadBuffer(crate::gl::FRONT);
                }
            }
            crate::gl::PixelStorei(crate::gl::PACK_ALIGNMENT, 1);
            crate::gl::ReadPixels(
                self.viewport.x,
                if from_target {
                    self.target_viewport_y()
                } else {
                    self.viewport.y
                },
                width as i32,
                height as i32,
                crate::gl::RGBA,
                crate::gl::UNSIGNED_BYTE,
                rgba.as_mut_ptr().cast(),
            );
            if self.frame_target.is_none() || source == FrameCaptureSource::Presented {
                crate::gl::ReadBuffer(crate::gl::BACK);
            }
        }
        self.bind_render_target();

        // The window's buffer reads back bottom row first; the frame's
        // target, like the renderer's images, top row first.
        if !from_target {
            flip_rgba_rows(&mut rgba, width, height);
        }
        Some(CapturedFrame {
            rgba,
            width,
            height,
        })
    }

    fn clear_depth(&mut self) {
        // Retail has no depth buffer; what is queued stays under what follows.
        self.flush();
        if self.hw.depth_test {
            // The extra's buffer starts over; 2-D scissors do not clip it.
            unsafe {
                let clipped = crate::gl::IsEnabled(crate::gl::SCISSOR_TEST) != 0;
                crate::gl::Disable(crate::gl::SCISSOR_TEST);
                crate::gl::Clear(crate::gl::DEPTH_BUFFER_BIT);
                if clipped {
                    crate::gl::Enable(crate::gl::SCISSOR_TEST);
                }
            }
        }
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.output_width = width.max(1);
        self.output_height = height.max(1);
        self.update_render_viewport();
    }

    fn set_camera(&mut self, camera: &Camera) {
        self.scene.set_camera(camera);
    }

    fn set_projection_effect(&mut self, effect: ProjectionEffect) {
        self.scene.set_projection_effect(effect);
    }

    fn world_context_underwater(&self) -> bool {
        self.scene.world_context_underwater()
    }

    fn world_context_eye_y_raw(&self) -> i32 {
        self.scene.world_context_eye_y_raw()
    }

    fn set_world_context_eye_y_raw(&mut self, eye_y_raw: i32) {
        self.scene.set_world_context_eye_y_raw(eye_y_raw);
    }

    fn set_scene_projection_authority(&mut self, authority: SceneProjectionAuthority) {
        // The game keeps the logical lens; the queue draws physical pixels.
        self.scene_projection_authority = authority;
        let viewport = self.viewport;
        let scaled = match authority {
            SceneProjectionAuthority::Native(lens) => {
                let [width, height] =
                    [viewport.physical_width, viewport.physical_height].map(|value| value as i32);
                SceneProjectionAuthority::Native(lens.on_screen(
                    [width, height],
                    [
                        (width, viewport.logical_width as i32),
                        (height, viewport.logical_height as i32),
                    ],
                ))
            }
            other => other,
        };
        self.scene.set_scene_projection_authority(scaled);
    }

    fn scene_projection_authority(&self) -> SceneProjectionAuthority {
        self.scene_projection_authority
    }

    fn fits_world_lens(&self) -> bool {
        true
    }

    fn set_native_world_viewport(&mut self, viewport: Option<NativeViewportWords>) {
        self.scene.set_native_world_viewport(viewport);
    }

    fn set_fog(&mut self, _enabled: bool, _near: f32, _far: f32, _color: [f32; 3]) {}

    fn set_world_model_fog(&mut self, fog: Option<crate::renderer::WorldModelFog>) {
        self.scene.set_world_model_fog(fog);
    }

    fn world_model_fog(&self) -> Option<crate::renderer::WorldModelFog> {
        self.scene.world_model_fog()
    }

    fn retained_world_model_fog(&self) -> Option<crate::renderer::WorldModelFog> {
        self.scene.retained_world_model_fog()
    }

    fn world_fog_planes(&self) -> Option<[f32; 2]> {
        self.scene.world_fog_planes()
    }

    fn draw_terrain(
        &mut self,
        terrain: &TerrainGrid,
        colors: &[PaletteEntry],
        frames: Option<&crate::terrain_tiles::TerrainFrames>,
        lights: Option<&crate::terrain_light::TerrainLightWindow>,
        elapsed_micros: u32,
        random_u16: &mut dyn FnMut() -> u16,
    ) {
        self.scene
            .draw_terrain(terrain, colors, frames, lights, elapsed_micros, random_u16);
    }

    fn draw_water(
        &mut self,
        terrain: &TerrainGrid,
        retail_tick: i32,
        elapsed_micros: u32,
        random_u16: &mut dyn FnMut() -> u16,
    ) {
        self.scene
            .draw_water(terrain, retail_tick, elapsed_micros, random_u16);
    }

    fn draw_model_body(&mut self, draw: ModelDraw<'_>) {
        self.scene.draw_model_body(draw);
    }

    fn draw_model_billboards(&mut self, draw: ModelBillboardDraw<'_>) {
        self.scene.draw_model_billboards(draw);
    }

    fn end_model_node(&mut self) {
        self.scene.end_model_node();
    }

    fn draw_world_sprites(&mut self, sprites: &[WorldSprite]) {
        self.scene.draw_world_sprites(sprites);
    }

    fn create_indexed_model_texture(
        &mut self,
        texture: crate::renderer::IndexedModelTexture<'_>,
    ) -> Option<TextureId> {
        self.scene.create_indexed_model_texture(texture)
    }

    fn create_native_sprite(&mut self, sprite: crate::renderer::NativeSprite<'_>) -> Option<u32> {
        self.scene.create_native_sprite(sprite)
    }

    fn draw_native_sprite_quad(&mut self, id: u32, corners: [(i32, i32); 4]) {
        self.flush();
        let packet = quad_packet(corners.map(|corner| self.physical(corner)), id);
        let clip = self.screen_clip();
        // Immediate, so under the 2-D clip.
        unsafe {
            self.hw.push(
                FillSlot::TexturedQuad,
                &packet,
                None,
                &self.scene.materials,
                clip,
            );
            self.draw_batch();
        }
    }

    fn queue_native_sprite_quad(&mut self, id: u32, corners: [(i32, i32); 4], key: i32) {
        let corners = corners.map(|corner| self.physical(corner));
        self.scene.queue_native_sprite_quad(id, corners, key);
    }

    fn create_texture(&mut self, rgba: &[u8], width: u32, height: u32) -> Option<TextureId> {
        self.scene.create_texture(rgba, width, height)
    }

    fn set_bilinear_filtering(&mut self, on: bool) {
        unsafe { self.hw.set_bilinear(on) };
    }

    fn destroy_texture(&mut self, id: TextureId) {
        self.flush();
        self.scene.destroy_material(id.0 as MaterialId);
    }

    fn set_sprite_clip(&mut self, rect: Option<(i32, i32, u32, u32)>) {
        self.flush();
        unsafe {
            if let Some((x, y, width, height)) = rect {
                // Menu/layout coordinates start at the top-left; OpenGL's
                // scissor rectangle starts at the bottom-left and uses
                // physical pixels even when the logical frame is stretched.
                let x0 = x.clamp(0, self.width as i32);
                let y0 = y.clamp(0, self.height as i32);
                let x1 = (x.saturating_add(width as i32)).clamp(x0, self.width as i32);
                let y1 = (y.saturating_add(height as i32)).clamp(y0, self.height as i32);
                let sx = self.viewport.physical_width as f64 / self.width as f64;
                let sy = self.viewport.physical_height as f64 / self.height as f64;
                let vy = self.target_viewport_y();
                let (px0, py0, px1, py1) = if self.frame_target.is_some() {
                    (
                        self.viewport.x + (x0 as f64 * sx).floor() as i32,
                        vy + (y0 as f64 * sy).floor() as i32,
                        self.viewport.x + (x1 as f64 * sx).ceil() as i32,
                        vy + (y1 as f64 * sy).ceil() as i32,
                    )
                } else {
                    (
                        self.viewport.x + (x0 as f64 * sx).floor() as i32,
                        vy + self.viewport.physical_height as i32 - (y1 as f64 * sy).ceil() as i32,
                        self.viewport.x + (x1 as f64 * sx).ceil() as i32,
                        vy + self.viewport.physical_height as i32 - (y0 as f64 * sy).floor() as i32,
                    )
                };
                crate::gl::Enable(crate::gl::SCISSOR_TEST);
                crate::gl::Scissor(px0, py0, px1 - px0, py1 - py0);
            } else {
                crate::gl::Disable(crate::gl::SCISSOR_TEST);
            }
        }
    }

    fn draw_sprite(&mut self, rgba: &[u8], width: u32, height: u32, x: i32, y: i32) {
        self.flush();
        self.draw_overlay_sprite(
            rgba,
            width,
            height,
            x,
            y,
            OverlaySpriteBlend::ConventionalAlpha,
        );
    }

    fn draw_material_sprite(
        &mut self,
        rgba: &[u8],
        width: u32,
        height: u32,
        x: i32,
        y: i32,
        blend: WorldSpriteBlend,
    ) {
        self.flush();
        if blend == WorldSpriteBlend::HalfAdditive {
            self.hw.blended_sprite();
        }
        self.draw_overlay_sprite(rgba, width, height, x, y, OverlaySpriteBlend::Retail(blend));
    }

    fn draw_material_sprite_quad(
        &mut self,
        rgba: &[u8],
        width: u32,
        height: u32,
        corners: [(i32, i32); 4],
        blend: WorldSpriteBlend,
    ) {
        self.flush();
        if blend == WorldSpriteBlend::HalfAdditive {
            self.hw.blended_sprite();
        }
        self.draw_overlay_sprite_corners(
            rgba,
            width,
            height,
            corners.map(|(x, y)| (x as f32, y as f32)),
            OverlaySpriteBlend::Retail(blend),
        );
    }

    fn draw_additive_sprite_at_depth(
        &mut self,
        rgba: &[u8],
        width: u32,
        height: u32,
        (x, y, drawn_width, drawn_height): (i32, i32, u32, u32),
        view_depth: f32,
        _near: f32,
        _far: f32,
    ) {
        if rgba.len() < width as usize * height as usize * 4 {
            return;
        }
        let (x0, y0) = self.physical((x, y));
        let (x1, y1) = self.physical((x + drawn_width as i32, y + drawn_height as i32));
        let rect = (x0, y0, x1 - x0, y1 - y0);
        self.scene
            .draw_additive_sprite_at_depth(rgba, width, height, rect, view_depth);
    }

    fn draw_fullscreen(&mut self, rgba: &[u8], width: u32, height: u32) {
        self.flush();
        if rgba.is_empty() || width == 0 || height == 0 {
            return;
        }

        let filter = crate::gl::LINEAR as i32;
        unsafe {
            crate::gl::MatrixMode(crate::gl::PROJECTION);
            crate::gl::PushMatrix();
            crate::gl::LoadIdentity();
            let (bottom, top) = self.ortho_rows(1.0);
            crate::gl::Ortho(0.0, 1.0, bottom, top, -1.0, 1.0);
            crate::gl::MatrixMode(crate::gl::MODELVIEW);
            crate::gl::PushMatrix();
            crate::gl::LoadIdentity();

            crate::gl::Disable(crate::gl::DEPTH_TEST);
            crate::gl::Disable(crate::gl::CULL_FACE);
            crate::gl::Enable(crate::gl::TEXTURE_2D);

            let mut tex_id: u32 = 0;
            crate::gl::GenTextures(1, &mut tex_id);
            crate::gl::BindTexture(crate::gl::TEXTURE_2D, tex_id);
            crate::gl::TexParameteri(crate::gl::TEXTURE_2D, crate::gl::TEXTURE_MIN_FILTER, filter);
            crate::gl::TexParameteri(crate::gl::TEXTURE_2D, crate::gl::TEXTURE_MAG_FILTER, filter);
            crate::gl::TexImage2D(
                crate::gl::TEXTURE_2D,
                0,
                crate::gl::RGBA as i32,
                width as i32,
                height as i32,
                0,
                crate::gl::RGBA,
                crate::gl::UNSIGNED_BYTE,
                rgba.as_ptr() as *const _,
            );

            crate::gl::Color4f(1.0, 1.0, 1.0, 1.0);
            crate::gl::Begin(crate::gl::QUADS);
            crate::gl::TexCoord2f(0.0, 0.0);
            crate::gl::Vertex2f(0.0, 0.0);
            crate::gl::TexCoord2f(1.0, 0.0);
            crate::gl::Vertex2f(1.0, 0.0);
            crate::gl::TexCoord2f(1.0, 1.0);
            crate::gl::Vertex2f(1.0, 1.0);
            crate::gl::TexCoord2f(0.0, 1.0);
            crate::gl::Vertex2f(0.0, 1.0);
            crate::gl::End();

            crate::gl::DeleteTextures(1, &tex_id);
            crate::gl::Disable(crate::gl::TEXTURE_2D);
            crate::gl::MatrixMode(crate::gl::PROJECTION);
            crate::gl::PopMatrix();
            crate::gl::MatrixMode(crate::gl::MODELVIEW);
            crate::gl::PopMatrix();
        }
    }

    fn draw_color_overlay(&mut self, r: f32, g: f32, b: f32, a: f32) {
        self.flush();
        if a < 0.001 {
            return;
        }
        unsafe {
            crate::gl::MatrixMode(crate::gl::PROJECTION);
            crate::gl::PushMatrix();
            crate::gl::LoadIdentity();
            let (bottom, top) = self.ortho_rows(1.0);
            crate::gl::Ortho(0.0, 1.0, bottom, top, -1.0, 1.0);
            crate::gl::MatrixMode(crate::gl::MODELVIEW);
            crate::gl::PushMatrix();
            crate::gl::LoadIdentity();

            crate::gl::Disable(crate::gl::DEPTH_TEST);
            crate::gl::Disable(crate::gl::TEXTURE_2D);
            crate::gl::Disable(crate::gl::CULL_FACE);
            crate::gl::Enable(crate::gl::BLEND);
            crate::gl::BlendFunc(crate::gl::SRC_ALPHA, crate::gl::ONE_MINUS_SRC_ALPHA);

            crate::gl::Color4f(r, g, b, a);
            crate::gl::Begin(crate::gl::QUADS);
            crate::gl::Vertex2f(0.0, 0.0);
            crate::gl::Vertex2f(1.0, 0.0);
            crate::gl::Vertex2f(1.0, 1.0);
            crate::gl::Vertex2f(0.0, 1.0);
            crate::gl::End();

            crate::gl::Disable(crate::gl::BLEND);
            crate::gl::MatrixMode(crate::gl::PROJECTION);
            crate::gl::PopMatrix();
            crate::gl::MatrixMode(crate::gl::MODELVIEW);
            crate::gl::PopMatrix();
        }
    }

    fn viewport_size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    fn ui_submission_policy(&self) -> crate::ui_mapping::UiSubmissionPolicy {
        self.ui_submission_policy
    }

    fn set_ui_submission_policy(&mut self, policy: crate::ui_mapping::UiSubmissionPolicy) {
        self.ui_submission_policy = policy;
    }

    fn authored_pixel_scale(&self) -> f32 {
        self.ui_submission_policy.authored_pixel_scale(
            self.scaling_mode,
            [self.output_width, self.output_height],
            self.reference_height,
        )
    }

    fn set_display(&mut self, request: crate::config::DisplayRequest) -> Result<(), String> {
        let result = crate::window::apply_display(&mut self.window, request);
        // Adopt the drawable either way: a restored window may still differ.
        let (w, h) = self.window.drawable_size();
        self.resize(w, h);
        result
    }

    fn display_index(&self) -> Option<i32> {
        self.window.display_index().ok()
    }

    fn window_placement(&self) -> Option<crate::WindowPlacement> {
        crate::WindowPlacement::of(&self.window)
    }

    fn set_scaling_mode(&mut self, mode: ScalingMode, reference_width: u32, reference_height: u32) {
        self.scaling_mode = mode;
        self.reference_width = reference_width.max(1);
        self.reference_height = reference_height.max(1);
        self.update_render_viewport();
    }
}

#[cfg(test)]
mod tests {
    use super::{
        apply_external_frame_operands, authored_face_plane_visible, dot3, edge_endpoint_world,
        flip_rgba_rows, model_lighting_normals, overlay_sprite_filter, retail_model_shade_index,
        retail_model_shade_raw, retail_view_pin_vertex, retail_world_surface_alias_vertex,
        retail_world_surface_vertex, transform_model_light_normal, view_light_normal,
        world_point_as_raw_local, OverlaySpriteBlend, RETAIL_VIEW_PIN_Y,
    };
    use crate::config::ScalingMode;
    use crate::renderer::{
        ExternalFrameMode, WorldSpriteBlend, WorldSurfaceProjection, EXTERNAL_FRAME_SELECTORS,
        RETAIL_ORDINARY_MODEL_LIGHT_DIRECTION_RAW,
    };
    use v2k_formats::models::{
        ModelFaceCullPlane, ModelFaceShading, ModelSlotClip, ModelSurfaceOrigin,
    };
    use v2k_formats::system::FogGradientEntry;
    use v2k_formats::terrain::{TerrainCell, TerrainGrid, GRID_SIZE};

    #[test]
    fn retail_material_overlays_keep_nearest_sampling_in_every_scaling_mode() {
        for mode in [
            ScalingMode::Native,
            ScalingMode::FourThree,
            ScalingMode::Stretched,
        ] {
            for blend in [
                WorldSpriteBlend::Masked,
                WorldSpriteBlend::Additive,
                WorldSpriteBlend::HalfAdditive,
            ] {
                assert_eq!(
                    overlay_sprite_filter(mode, OverlaySpriteBlend::Retail(blend)),
                    crate::gl::NEAREST as i32
                );
            }
        }
    }

    #[test]
    fn conventional_overlay_filter_retains_output_scaling_policy() {
        assert_eq!(
            overlay_sprite_filter(ScalingMode::Native, OverlaySpriteBlend::ConventionalAlpha),
            crate::gl::NEAREST as i32
        );
        for mode in [ScalingMode::FourThree, ScalingMode::Stretched] {
            assert_eq!(
                overlay_sprite_filter(mode, OverlaySpriteBlend::ConventionalAlpha),
                crate::gl::LINEAR as i32
            );
        }
    }

    #[test]
    fn presented_frame_readback_is_flipped_to_top_down_rows() {
        let mut rgba = vec![
            1, 2, 3, 4, 5, 6, 7, 8, // OpenGL bottom row
            9, 10, 11, 12, 13, 14, 15, 16, // OpenGL top row
        ];
        flip_rgba_rows(&mut rgba, 2, 2);
        assert_eq!(
            rgba,
            vec![9, 10, 11, 12, 13, 14, 15, 16, 1, 2, 3, 4, 5, 6, 7, 8]
        );
    }

    #[test]
    fn retail_model_light_uses_the_recovered_sixteen_slot_table() {
        let inv_sqrt_3 = 0.577_350_26;
        assert_eq!(
            retail_model_shade_index(
                [inv_sqrt_3, inv_sqrt_3, -inv_sqrt_3],
                RETAIL_ORDINARY_MODEL_LIGHT_DIRECTION_RAW,
                0,
            ),
            7
        );
        assert_eq!(
            retail_model_shade_index(
                [1.0, 0.0, 0.0],
                RETAIL_ORDINARY_MODEL_LIGHT_DIRECTION_RAW,
                0,
            ),
            4
        );
        assert_eq!(
            retail_model_shade_index(
                [0.707_106_77, -0.707_106_77, 0.0],
                RETAIL_ORDINARY_MODEL_LIGHT_DIRECTION_RAW,
                0,
            ),
            0
        );
        // Slots 8..15 all contain Section-6 id zero in both retail contexts.
        assert_eq!(
            retail_model_shade_index(
                [-inv_sqrt_3, -inv_sqrt_3, inv_sqrt_3],
                RETAIL_ORDINARY_MODEL_LIGHT_DIRECTION_RAW,
                0,
            ),
            0
        );
    }

    #[test]
    fn integer_model_light_bins_the_raw_dot_as_46d3f0_does() {
        let table: Vec<FogGradientEntry> = (0..8)
            .map(|shade_level| FogGradientEntry {
                r: 0,
                g: 0,
                b: 0,
                shade_level,
            })
            .collect();
        let level = |normal, light, shift| {
            retail_model_shade_raw(Some(&table), normal, light, shift)
                .map(|entry| entry.shade_level)
        };
        let light = RETAIL_ORDINARY_MODEL_LIGHT_DIRECTION_RAW;
        assert_eq!(level([32_767, 0, 0], light, 0), Some(4));
        assert_eq!(level([-32_767, 0, 0], light, 0), Some(0));
        assert_eq!(level([32_767, 0, 0], light, 2), Some(6));
        assert_eq!(level([0, 0, 0], light, 0), Some(0));
        // The slot is the dot's four bits, not a clamped bin.
        assert_eq!(level([32_767, 0, 0], [8_000, 0, 0], 0), Some(3));
    }

    #[test]
    fn frontend_klaus_uses_its_distinct_raw_light_vector() {
        let klaus = [-100, 50, -50];
        assert_eq!(retail_model_shade_index([1.0, 0.0, 0.0], klaus, 0), 0);
        assert_eq!(retail_model_shade_index([-1.0, 0.0, 0.0], klaus, 0), 6);
        assert_eq!(retail_model_shade_index([0.0, 1.0, 0.0], klaus, 0), 3);
        assert_eq!(retail_model_shade_index([0.0, 0.0, -1.0], klaus, 0), 3);
    }

    #[test]
    fn contextual_model_shade_shift_clamps_the_signed_16_slot_table() {
        let normal = [1.0, 0.0, 0.0];
        assert_eq!(
            retail_model_shade_index(normal, RETAIL_ORDINARY_MODEL_LIGHT_DIRECTION_RAW, 2),
            6
        );
        assert_eq!(
            retail_model_shade_index(normal, RETAIL_ORDINARY_MODEL_LIGHT_DIRECTION_RAW, 99),
            7
        );
        // A sufficiently dark shift enters a negative slot, whose authored
        // table entry is Section-6 id zero.
        assert_eq!(
            retail_model_shade_index(normal, RETAIL_ORDINARY_MODEL_LIGHT_DIRECTION_RAW, -5),
            0
        );
        assert_eq!(
            retail_model_shade_index(normal, RETAIL_ORDINARY_MODEL_LIGHT_DIRECTION_RAW, -99),
            0
        );
    }

    #[test]
    fn premultiplied_water_terminal_composite_is_exact_fog_colour() {
        let fog = [0.12_f32, 0.46, 0.68];
        let source = fog.map(|channel| channel * 0.5);
        let destination = fog;
        let composite = source
            .iter()
            .zip(destination)
            .map(|(source, destination)| source + destination * 0.5)
            .collect::<Vec<_>>();
        for (actual, expected) in composite.into_iter().zip(fog) {
            assert!((actual - expected).abs() < 1.0e-6);
        }
    }

    fn flat_world_surface_terrain(height: i8, sea_y_raw: i16) -> TerrainGrid {
        TerrainGrid {
            header: [i32::from(sea_y_raw) << 8, -73, 73, -73, 0],
            cells: vec![
                TerrainCell {
                    height: height as u8,
                    attribute: 0,
                    terrain_type: 0,
                };
                GRID_SIZE * GRID_SIZE
            ],
        }
    }

    #[test]
    fn world_model_light_is_the_reduced_section10_direction_fixed_to_the_camera() {
        use crate::renderer::retail_world_model_light_direction_raw;
        // 42EA30 divides X and Z by four, rounding toward zero.
        let mut terrain = flat_world_surface_terrain(0, 0);
        assert_eq!(
            retail_world_model_light_direction_raw(&terrain),
            [-18, 73, -18]
        );
        terrain.header[1..4].copy_from_slice(&[75, -40, -3]);
        assert_eq!(
            retail_world_model_light_direction_raw(&terrain),
            [18, -40, 0]
        );

        // 466160 rotates the light through the node's VIEW axes, so one world
        // normal shades differently once the camera turns.
        let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let up = [0.0, 1.0, 0.0];
        let east = [1.0, 0.0, 0.0];
        assert_eq!(view_light_normal(identity, identity, up), [0.0, 1.0, 0.0]);
        // GL rows look down -Z; retail VIEW Z looks forward.
        assert_eq!(
            view_light_normal(identity, identity, [0.0, 0.0, 1.0])[2],
            -1.0
        );
        let light = [-18, 73, -18];
        let facing_camera = view_light_normal(identity, identity, [0.0, 0.0, 1.0]);
        let yawed = [[0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]];
        let facing_after_yaw = view_light_normal(yawed, identity, east);
        assert_eq!(facing_after_yaw, facing_camera);
        assert_ne!(
            retail_model_shade_index(view_light_normal(identity, identity, east), light, 0),
            retail_model_shade_index(facing_after_yaw, light, 0)
        );
        assert_eq!(retail_model_shade_index(facing_camera, light, 0), 1);
    }

    #[test]
    fn world_surface_projection_uses_retail_section10_slopes() {
        let terrain = flat_world_surface_terrain(0, -0x1800);
        let projection = WorldSurfaceProjection::new(&terrain, 123);
        assert_eq!(projection.slope_x_q31, 0x2000_0000);
        assert_eq!(projection.slope_z_q31, 0x2000_0000);

        let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let projected = retail_world_surface_vertex(
            [0.0; 3],
            identity,
            [0.0, 2.0, 0.0],
            100.0 / 256.0,
            projection,
        );

        // Source world Y is +512 raw. A +0.25 X/Z slope moves the endpoint
        // +128 raw before the second flat-terrain sample installs Y=0.
        assert_eq!(projected.position_raw, [128.0, -512.0, 128.0]);
        assert_eq!(projected.clip, ModelSlotClip::Clear);
        assert_eq!(projected.surface_origin, ModelSurfaceOrigin::ViewPin);
    }

    #[test]
    fn world_surface_projection_resamples_nonflat_endpoint_height() {
        let mut terrain = flat_world_surface_terrain(0, -0x1800);
        terrain.cells[GRID_SIZE].height = 1;
        terrain.cells[1].height = 2;
        terrain.cells[GRID_SIZE + 1].height = 3;
        let projection = WorldSurfaceProjection::new(&terrain, 0);
        let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

        let projected = retail_world_surface_vertex(
            [0.0; 3],
            identity,
            [0.0, 2.0, 0.0],
            100.0 / 256.0,
            projection,
        );

        // The first sample at (0,0) is zero, so the recovered +0.25 slopes
        // move X/Z to half-cell coordinates (128,128). The endpoint bilinear
        // sample across raw heights 0,32,64,96 is 48; omitting the required
        // second sample would incorrectly leave local Y at -512.
        assert_eq!(projected.position_raw, [128.0, -464.0, 128.0]);
        assert_eq!(projected.clip, ModelSlotClip::Clear);
        assert_eq!(projected.surface_origin, ModelSurfaceOrigin::ViewPin);
    }

    #[test]
    fn world_surface_projection_rejects_the_inclusive_sea_band_only() {
        let terrain = flat_world_surface_terrain(-1, 0);
        let projection = WorldSurfaceProjection::new(&terrain, 0);
        let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let project_at_raw_y = |y_raw: i32| {
            retail_world_surface_vertex(
                [0.0; 3],
                identity,
                [0.0, y_raw as f32 / 256.0, 0.0],
                100.0 / 256.0,
                projection,
            )
        };

        for y_raw in [-0x96, 0, 0x96] {
            let clipped = project_at_raw_y(y_raw);
            assert_eq!(clipped.clip, ModelSlotClip::SurfaceBand);
            assert_eq!(
                clipped.position_raw, [0.0; 3],
                "clipping retains source XYZ"
            );
        }
        assert_eq!(project_at_raw_y(-0x97).clip, ModelSlotClip::Clear);
        assert_eq!(project_at_raw_y(0x97).clip, ModelSlotClip::Clear);
    }

    #[test]
    fn world_surface_alias_keeps_xz_and_installs_plain_terrain_y() {
        let terrain = flat_world_surface_terrain(2, -0x1800);
        let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

        let grounded = retail_world_surface_alias_vertex(
            [0.0, 512.0, 0.0],
            identity,
            [0.0, 0.5, 0.0],
            100.0 / 256.0,
            &terrain,
        );

        // Height byte 2 samples to raw 64 (world 0.25). Relative to the object
        // origin at world Y=0.5 the grounded corner sits at raw -64 while X/Z
        // stay untouched. No wave surface or sea-band clip applies here.
        assert_eq!(grounded, [0.0, -64.0, 0.0]);
    }

    #[test]
    fn world_surface_alias_samples_each_corner_world_position_through_rotation() {
        let mut terrain = flat_world_surface_terrain(0, -0x1800);
        terrain.cells[GRID_SIZE].height = 8;
        let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        // Rotate local +X onto world -Z.
        let yawed = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]];

        // Identity: the corner one cell +X samples the neighbouring height
        // byte 8 (raw 256) instead of its authored crown height (raw 512).
        assert_eq!(
            retail_world_surface_alias_vertex(
                [256.0, 512.0, 0.0],
                identity,
                [0.0; 3],
                100.0 / 256.0,
                &terrain,
            ),
            [256.0, 256.0, 0.0]
        );
        // Yawed: local +X becomes world -Z, so the sample reads cell (0,255)
        // and the grounded local Y is the plain origin-relative zero.
        assert_eq!(
            retail_world_surface_alias_vertex(
                [256.0, 512.0, 0.0],
                yawed,
                [0.0; 3],
                100.0 / 256.0,
                &terrain,
            ),
            [256.0, 0.0, 0.0]
        );
    }

    #[test]
    fn authored_face_plane_requires_a_strictly_negative_camera_dot() {
        let plane = ModelFaceCullPlane {
            anchor_raw: [0.0; 3],
            native_anchor_raw: None,
            normal_raw: [1, 0, 0],
        };
        let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        assert!(authored_face_plane_visible(
            plane,
            identity,
            [-1.0, 0.0, 0.0],
            100.0,
            [0.0; 3]
        ));
        assert!(!authored_face_plane_visible(
            plane, identity, [0.0; 3], 100.0, [0.0; 3]
        ));
        assert!(!authored_face_plane_visible(
            plane,
            identity,
            [1.0, 0.0, 0.0],
            100.0,
            [0.0; 3]
        ));
    }

    #[test]
    fn authored_face_plane_transforms_anchor_normal_scale_and_rotation_together() {
        let plane = ModelFaceCullPlane {
            anchor_raw: [100.0, 0.0, 0.0],
            native_anchor_raw: None,
            normal_raw: [1, 0, 0],
        };
        // Rotate local +X to world -Z. The backend scale contract divides by
        // 100, so scale 0.5 places raw X=100 at world Z=-0.5.
        let rotate_y = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]];
        assert!(authored_face_plane_visible(
            plane,
            rotate_y,
            [2.0, 0.0, 0.0],
            0.5,
            [2.0, 0.0, -1.0]
        ));
        assert!(!authored_face_plane_visible(
            plane,
            rotate_y,
            [2.0, 0.0, 0.0],
            0.5,
            [2.0, 0.0, -0.25]
        ));
    }

    #[test]
    fn retail_view_pin_preserves_view_xz_and_sets_absolute_view_y() {
        let orientation = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]];
        let basis = [[1.0, 0.0, 0.0], [0.0, 0.8, 0.6], [0.0, -0.6, 0.8]];
        let position = [4.0, 7.0, -3.0];
        let camera = [1.0, 2.0, -8.0];
        let model_scale = 0.5;
        let raw = [300.0, 400.0, 500.0];
        let pinned = retail_view_pin_vertex(raw, orientation, position, model_scale, camera, basis);

        let to_world = |local_raw: [f32; 3]| {
            let scale = model_scale / 100.0;
            let local = local_raw.map(|component| component * scale);
            [
                position[0] + dot3(orientation[0], local),
                position[1] + dot3(orientation[1], local),
                position[2] + dot3(orientation[2], local),
            ]
        };
        let to_view = |world: [f32; 3]| {
            let relative = [
                world[0] - camera[0],
                world[1] - camera[1],
                world[2] - camera[2],
            ];
            [
                dot3(relative, basis[0]),
                dot3(relative, basis[1]),
                dot3(relative, basis[2]),
            ]
        };
        let source_view = to_view(to_world(raw));
        let pinned_view = to_view(to_world(pinned));

        assert!((pinned_view[0] - source_view[0]).abs() < 1.0e-4);
        assert!((pinned_view[1] - RETAIL_VIEW_PIN_Y).abs() < 1.0e-4);
        assert!((pinned_view[2] - source_view[2]).abs() < 1.0e-4);
    }

    #[test]
    fn type14_selector_world_points_reexpress_as_raw_local() {
        let orientation = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let position = [10.0, 2.0, 4.0];
        let mut points = [None; EXTERNAL_FRAME_SELECTORS];
        points[8] = Some([11.0, 2.0, 5.0]);
        let local = apply_external_frame_operands(
            [8.0, 0.0, 0.0],
            ExternalFrameMode::SelectorWorldPoints(points),
            orientation,
            position,
            100.0 / 256.0,
        );
        let scale = (100.0 / 256.0) / 100.0;
        let reconstructed = [
            position[0] + local[0] * scale,
            position[1] + local[1] * scale,
            position[2] + local[2] * scale,
        ];
        assert!((reconstructed[0] - 11.0_f32).abs() < 1.0e-4);
        assert!((reconstructed[1] - 2.0_f32).abs() < 1.0e-4);
        assert!((reconstructed[2] - 5.0_f32).abs() < 1.0e-4);
    }

    #[test]
    fn type14_edge_endpoint_uses_callback_world_without_model_basis() {
        let orientation = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]];
        let position = [10.0, 2.0, 4.0];
        let mut points = [None; EXTERNAL_FRAME_SELECTORS];
        points[6] = Some([11.0, 2.5, 5.0]);
        let vertices = [[6.0_f64, 0.0, 0.0]];
        let flags = [14_i16];
        let resolved = [Some([6.0_f32, 0.0, 0.0])];
        let world = edge_endpoint_world(
            0,
            &vertices,
            &flags,
            &resolved,
            ExternalFrameMode::SelectorWorldPoints(points),
            orientation,
            position,
            (100.0 / 256.0) / 100.0,
        )
        .expect("type-14 edge world");
        assert!((world[0] - 11.0).abs() < 1.0e-5);
        assert!((world[1] - 2.5).abs() < 1.0e-5);
        assert!((world[2] - 5.0).abs() < 1.0e-5);
    }

    #[test]
    fn external_frame_world_point_bypasses_model_translation_rotation_and_scale() {
        let orientation = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]];
        let position = [4.0, 7.0, -3.0];
        let model_scale = 0.5;
        let expected_world = [5.0, 2.0, 7.0];
        let local_raw =
            world_point_as_raw_local(expected_world, orientation, position, model_scale);
        let local = local_raw.map(|component| component * model_scale / 100.0);
        let reconstructed = [
            position[0] + dot3(orientation[0], local),
            position[1] + dot3(orientation[1], local),
            position[2] + dot3(orientation[2], local),
        ];
        for (actual, expected) in reconstructed.into_iter().zip(expected_world) {
            assert!((actual - expected).abs() < 1.0e-5);
        }
    }

    #[test]
    fn lit_flat_faces_keep_one_light_normal_and_zero_references_stay_zero() {
        let normal = [0.0, 0.0, 1.0];
        let corners = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]];
        assert_eq!(
            model_lighting_normals(ModelFaceShading::Flat, normal, corners),
            None
        );
        assert_eq!(
            model_lighting_normals(ModelFaceShading::FlatLit, normal, corners),
            Some([normal; 3])
        );
        assert_eq!(
            model_lighting_normals(ModelFaceShading::Gouraud, normal, corners),
            Some(corners)
        );
        let quarter_y = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]];
        assert_eq!(
            transform_model_light_normal(quarter_y, normal),
            [1.0, 0.0, 0.0]
        );
        let zero = transform_model_light_normal(quarter_y, [0.0; 3]);
        assert_eq!(zero, [0.0; 3]);
        assert_eq!(retail_model_shade_index(zero, [73, 73, -73], 0), 0);
    }
}
