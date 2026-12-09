//! Software backend: the retail 16-bpp raster drawing into an RGB565 surface.
//!
//! The surface has the logical size of the current [`RenderViewport`] and is
//! drawn by [`crate::software`]'s byte-exact fill slots. Queued primitives
//! are drained through the retail primitive queue before any immediate 2-D
//! draw, capture or presentation, as the original flushes its world queue
//! before the overlays that call fill slots directly.
//!
//! World scenes queue through the ported producers: the ground scan, the
//! water pass, and model faces, edges and billboards through the retail
//! constructors (see `crate::sw_model`). Their inputs are exact where the
//! scene supplies native words (viewport, lens, terrain materials); model
//! VIEW points come from the port's materialized world points.
//!
//! Draw calls whose inputs the port only holds as RGBA images are adapted
//! at this boundary: an RGBA image becomes an indexed material when its
//! colours fit a palette, else a raw-texel one (exact for colours that came
//! from RGB565 palette words). World sprites are adapted from the port's
//! particle presentation rather than produced by `FUN_0043D410`.

use sdl2::pixels::{Color, PixelFormatEnum};
use sdl2::rect::Rect;
use sdl2::render::{Canvas, Texture, TextureCreator};
use sdl2::video::Window;
use sdl2::video::WindowContext;

use v2k_formats::system::PaletteEntry;
use v2k_formats::terrain::TerrainGrid;

use crate::camera::Camera;
use crate::config::ScalingMode;
use crate::projection::{NativeViewportWords, ProjectionEffect, SceneProjectionAuthority};
use crate::renderer::{
    CapturedFrame, FrameCaptureSource, RenderScene, RenderViewport, Renderer, TextureId,
    WorldModelFog, WorldSpriteBlend,
};
use crate::scene_queue::{overlay_material, quad_packet, rect_corners, SceneQueue};
use crate::software::store::{rgb565, rgba8, OwnedMaterial};
use crate::software::{
    material_flags, ClipRect, FillSlot, MaterialId, NoWordImages, PixelFormat, SoftwareRaster,
    Surface565,
};

/// ESP at a fill-slot handler's first instruction while the world queue
/// drains. Only its high sixteen bits reach pixels (the `00478510` dither
/// seed). A TTD-recorded launch entered every handler at `0x001AFDEC`, and an
/// ordinary launch (the scenario lab's, a plain process start) draws on the
/// same page: its New Game frame at pass 6000 matches the port's on this
/// page and differs in a quarter of the near ground's pixels on `0x0019`.
const HANDLER_ESP: u32 = 0x001A_FDEC;

/// `V2K_SOFTWARE_HANDLER_ESP` (hexadecimal) replaces [`HANDLER_ESP`], for
/// comparing frames with a launch on another stack page.
fn handler_esp(value: Option<&str>) -> u32 {
    value
        .map(|text| text.trim())
        .map(|text| {
            text.strip_prefix("0x")
                .or_else(|| text.strip_prefix("0X"))
                .unwrap_or(text)
        })
        .and_then(|digits| u32::from_str_radix(digits, 16).ok())
        .unwrap_or(HANDLER_ESP)
}

pub struct SoftwareRenderer {
    canvas: Canvas<Window>,
    output_width: u32,
    output_height: u32,
    reference_width: u32,
    reference_height: u32,
    scaling_mode: ScalingMode,
    ui_submission_policy: crate::ui_mapping::UiSubmissionPolicy,
    viewport: RenderViewport,
    surface: Surface565,
    raster: SoftwareRaster,
    scene: SceneQueue,
    /// Optional 2-D clip in surface pixels (`+0x102C` packets).
    sprite_clip: Option<ClipRect>,
    /// `V2K_SOFTWARE_FRAME_DUMP`: directory receiving every presented frame
    /// as a 24-bit BMP, for headless inspection and frame comparison.
    frame_dump: Option<FrameDump>,
    /// The streaming texture `present` uploads to, reused across frames.
    /// The owner of that texture is `present_creator`, declared after it:
    /// Rust drops fields in declaration order, so the texture is destroyed
    /// while the renderer is still alive, and the creator then releases the
    /// renderer and window without leaking either.
    present_texture: Option<PresentTexture>,
    /// The creator behind `present_texture`. It holds the renderer and
    /// window references; keeping it here (instead of leaking it) lets the
    /// renderer switch destroy the old window.
    present_creator: TextureCreator<WindowContext>,
}

struct PresentTexture {
    texture: Texture,
    width: u32,
    height: u32,
}

struct FrameDump {
    directory: std::path::PathBuf,
    next: u32,
}

impl SoftwareRenderer {
    pub fn new(window: Window, width: u32, height: u32) -> Result<Self, String> {
        // Present the logical surface with nearest-neighbour scaling.
        sdl2::hint::set("SDL_RENDER_SCALE_QUALITY", "0");
        let canvas = window.into_canvas().build().map_err(|e| e.to_string())?;
        let present_creator = canvas.texture_creator();
        let viewport =
            RenderViewport::for_output(width, height, width, height, ScalingMode::Native);
        let surface = Surface565::new(viewport.logical_width, viewport.logical_height);
        let raster = SoftwareRaster::new(
            full_clip(&surface),
            PixelFormat::RGB565,
            handler_esp(std::env::var("V2K_SOFTWARE_HANDLER_ESP").ok().as_deref()),
        );
        Ok(Self {
            canvas,
            output_width: width,
            output_height: height,
            reference_width: width,
            reference_height: height,
            scaling_mode: ScalingMode::Native,
            ui_submission_policy: Default::default(),
            viewport,
            surface,
            raster,
            scene: SceneQueue::new(
                [viewport.logical_width, viewport.logical_height],
                crate::software::WORLD_ARENA_BYTES,
            ),
            sprite_clip: None,
            frame_dump: std::env::var_os("V2K_SOFTWARE_FRAME_DUMP").map(|directory| FrameDump {
                directory: directory.into(),
                next: 0,
            }),
            present_texture: None,
            present_creator,
        })
    }

    /// Streaming texture for the current surface size, created once and
    /// reused: `create_texture_streaming` is a driver allocation.
    /// Takes the pieces separately so the caller can keep borrowing the
    /// surface for the upload alongside it.
    fn present_texture<'slot>(
        creator: &TextureCreator<WindowContext>,
        slot: &'slot mut Option<PresentTexture>,
        width: u32,
        height: u32,
    ) -> Option<&'slot mut Texture> {
        let fresh = match slot {
            Some(present) if present.width == width && present.height == height => false,
            _ => true,
        };
        if fresh {
            let texture = creator
                .create_texture_streaming(PixelFormatEnum::RGB565, width, height)
                .ok()?;
            // Replacing a resized texture drops the old one here, before the
            // creator, so its `SDL_DestroyTexture` still has a live renderer.
            *slot = Some(PresentTexture {
                texture,
                width,
                height,
            });
        }
        slot.as_mut().map(|present| &mut present.texture)
    }

    /// The surface is always an authored retail frame: the world producers
    /// project through the tier's lens and viewport words, which exist only
    /// at the authored sizes. Native presentation therefore shows that frame
    /// fitted at 4:3, like the classic modes.
    fn surface_scaling(&self) -> ScalingMode {
        match self.scaling_mode {
            ScalingMode::Native => ScalingMode::FourThree,
            mode => mode,
        }
    }

    fn update_render_viewport(&mut self) {
        self.flush();
        self.viewport = RenderViewport::for_output(
            self.output_width,
            self.output_height,
            self.reference_width,
            self.reference_height,
            self.surface_scaling(),
        );
        let (width, height) = (self.viewport.logical_width, self.viewport.logical_height);
        if (self.surface.width, self.surface.height) != (width, height) {
            self.surface = Surface565::new(width, height);
            self.scene.size = [width, height];
            self.sprite_clip = None;
            self.raster.set_clip(full_clip(&self.surface));
        }
    }

    /// Drain queued primitives into the surface (`FUN_004948F0`), then reset
    /// the queue (`FUN_004948C0`): a mode frame's drain (FUN_0042AA90 through
    /// FUN_00428E70) and the reset that starts the next (FUN_0042AA40 through
    /// FUN_00428E60).
    fn flush(&mut self) {
        let Self {
            scene,
            raster,
            surface,
            ..
        } = self;
        scene.drain(|slot, payload, materials, _| {
            raster.draw(slot, payload, surface, materials, &NoWordImages);
        });
    }

    /// The clip a direct 2-D draw uses.
    fn active_clip(&self) -> ClipRect {
        self.sprite_clip.unwrap_or_else(|| full_clip(&self.surface))
    }

    /// Run one fill slot immediately, as overlays that call a thunk directly
    /// do, with a temporary material.
    fn draw_now(&mut self, slot: FillSlot, packet: &[u8], material: Option<OwnedMaterial>) {
        self.flush();
        let id = material.map(|material| self.scene.materials.insert(material));
        let mut packet = packet.to_vec();
        if let Some(id) = id {
            let at = material_offset(slot);
            packet[at..at + 4].copy_from_slice(&id.to_le_bytes());
        }
        self.raster.set_clip(self.active_clip());
        self.raster.draw(
            slot,
            &packet,
            &mut self.surface,
            &self.scene.materials,
            &NoWordImages,
        );
        self.raster.set_clip(full_clip(&self.surface));
        if let Some(id) = id {
            self.scene.materials.remove(id);
        }
    }

    /// An RGBA image as a material sprite at `(x, y)`.
    fn draw_rgba_sprite(
        &mut self,
        rgba: &[u8],
        width: u32,
        height: u32,
        x: i32,
        y: i32,
        blend: WorldSpriteBlend,
    ) {
        if width == 0 || height == 0 {
            return;
        }
        match blend {
            // `+0x1030` (thunk `0047A7A0`) composes keyed and half-additive
            // materials but has no additive path.
            WorldSpriteBlend::Masked | WorldSpriteBlend::HalfAdditive => {
                let flags = if blend == WorldSpriteBlend::HalfAdditive {
                    material_flags::HALF_ADDITIVE
                } else {
                    0
                };
                // Indexed when the colours fit, as retail's screen sprites
                // are: index 0 is the key, so an opaque black texel still
                // writes 0x0000 (the HUD orb's frame at Level 1 pass 6000).
                let material = overlay_material(rgba, width, height, flags);
                let mut packet = [0u8; 8];
                packet[4..6].copy_from_slice(&(x as i16).to_le_bytes());
                packet[6..8].copy_from_slice(&(y as i16).to_le_bytes());
                self.draw_now(FillSlot::Sprite, &packet, Some(material));
            }
            // Additive screen materials go through a textured quad's
            // additive rows, mapped one texel per pixel.
            WorldSpriteBlend::Additive => {
                let material = overlay_material(rgba, width, height, material_flags::ADDITIVE);
                let corners = rect_corners(x, y, width as i32, height as i32);
                self.draw_textured_quad(corners, material);
            }
        }
    }

    fn draw_textured_quad(&mut self, corners: [(i32, i32); 4], material: OwnedMaterial) {
        self.draw_now(
            FillSlot::TexturedQuad,
            &quad_packet(corners, 0),
            Some(material),
        );
    }

    fn surface_rgba(&self) -> Vec<u8> {
        let mut rgba = Vec::with_capacity((self.surface.width * self.surface.height * 4) as usize);
        for y in 0..self.surface.height {
            for &pixel in self.surface.row(y) {
                rgba.extend_from_slice(&rgba8(pixel));
            }
        }
        rgba
    }
}

impl SoftwareRenderer {}

/// Write `surface` as a bottom-up 24-bit BMP.
fn write_bmp(path: &std::path::Path, surface: &Surface565) -> std::io::Result<()> {
    let (width, height) = (surface.width as usize, surface.height as usize);
    let row_bytes = (width * 3 + 3) & !3;
    let image_bytes = row_bytes * height;
    let mut bytes = Vec::with_capacity(54 + image_bytes);
    bytes.extend_from_slice(b"BM");
    bytes.extend_from_slice(&((54 + image_bytes) as u32).to_le_bytes());
    bytes.extend_from_slice(&[0; 4]);
    bytes.extend_from_slice(&54u32.to_le_bytes());
    bytes.extend_from_slice(&40u32.to_le_bytes());
    bytes.extend_from_slice(&(width as i32).to_le_bytes());
    bytes.extend_from_slice(&(height as i32).to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&24u16.to_le_bytes());
    bytes.extend_from_slice(&[0; 24]);
    for y in (0..height).rev() {
        let start = bytes.len();
        for &pixel in surface.row(y as u32) {
            let [r, g, b, _] = rgba8(pixel);
            bytes.extend_from_slice(&[b, g, r]);
        }
        bytes.resize(start + row_bytes, 0);
    }
    std::fs::write(path, bytes)
}

fn full_clip(surface: &Surface565) -> ClipRect {
    ClipRect {
        x0: 0,
        y0: 0,
        x1: surface.width as i16,
        y1: surface.height as i16,
    }
}

/// Packet offset of the material dword the backend fills for `slot`.
fn material_offset(slot: FillSlot) -> usize {
    match slot {
        FillSlot::Sprite => 0,
        FillSlot::TexturedQuad => 0x10,
        other => unreachable!("{other:?} carries no backend material"),
    }
}

/// RGB565 of a 0..1 colour.
fn colour565(r: f32, g: f32, b: f32) -> u16 {
    let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0) as u8;
    rgb565(byte(r), byte(g), byte(b))
}

impl Renderer for SoftwareRenderer {
    fn backend_name(&self) -> &str {
        "Software"
    }

    fn begin_scene(&mut self, scene: RenderScene) {
        self.flush();
        self.scene.begin_scene(scene);
        self.sprite_clip = None;
        self.raster.set_clip(full_clip(&self.surface));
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
        self.scene.set_scene_projection_authority(authority);
    }

    fn scene_projection_authority(&self) -> SceneProjectionAuthority {
        self.scene.scene_projection_authority()
    }

    fn set_native_world_viewport(&mut self, viewport: Option<NativeViewportWords>) {
        self.scene.set_native_world_viewport(viewport);
    }

    fn set_world_model_fog(&mut self, fog: Option<WorldModelFog>) {
        self.scene.set_world_model_fog(fog);
    }

    fn world_model_fog(&self) -> Option<WorldModelFog> {
        self.scene.world_model_fog()
    }

    fn retained_world_model_fog(&self) -> Option<WorldModelFog> {
        self.scene.retained_world_model_fog()
    }

    fn world_fog_planes(&self) -> Option<[f32; 2]> {
        self.scene.world_fog_planes()
    }

    fn set_camera(&mut self, camera: &Camera) {
        self.scene.set_camera(camera);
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

    fn draw_world_sprites(&mut self, sprites: &[crate::renderer::WorldSprite]) {
        self.scene.draw_world_sprites(sprites);
    }

    fn draw_model_billboards(&mut self, draw: crate::renderer::ModelBillboardDraw<'_>) {
        self.scene.draw_model_billboards(draw);
    }

    fn end_model_node(&mut self) {
        self.scene.end_model_node();
    }

    fn draw_model_body(&mut self, draw: crate::renderer::ModelDraw<'_>) {
        self.scene.draw_model_body(draw);
    }

    fn create_indexed_model_texture(
        &mut self,
        texture: crate::renderer::IndexedModelTexture<'_>,
    ) -> Option<TextureId> {
        self.scene.create_indexed_model_texture(texture)
    }

    fn create_texture(&mut self, rgba: &[u8], width: u32, height: u32) -> Option<TextureId> {
        self.scene.create_texture(rgba, width, height)
    }

    fn create_native_sprite(&mut self, sprite: crate::renderer::NativeSprite<'_>) -> Option<u32> {
        self.scene.create_native_sprite(sprite)
    }

    #[allow(clippy::too_many_arguments)]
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
        let rect = (x, y, drawn_width as i32, drawn_height as i32);
        self.scene
            .draw_additive_sprite_at_depth(rgba, width, height, rect, view_depth);
    }

    fn clear(&mut self, r: f32, g: f32, b: f32) {
        self.flush();
        self.surface.pixels.fill(colour565(r, g, b));
    }

    fn present(&mut self) {
        self.flush();
        if let Some(dump) = &mut self.frame_dump {
            let path = dump.directory.join(format!("frame{:06}.bmp", dump.next));
            dump.next += 1;
            if let Err(error) = write_bmp(&path, &self.surface) {
                eprintln!("software frame dump {}: {error}", path.display());
            }
        }
        let (width, height) = (self.surface.width, self.surface.height);
        let texture = Self::present_texture(
            &self.present_creator,
            &mut self.present_texture,
            width,
            height,
        );
        let Some(texture) = texture else {
            return;
        };
        // The surface pixels are already contiguous RGB565 words: retype
        // the slice instead of copying it into a fresh byte `Vec` a frame.
        // That retype is a native-endian view, which is little-endian on the
        // port's x86-64 targets; other targets convert explicitly so the
        // uploaded words stay little-endian RGB565.
        #[cfg(target_endian = "little")]
        let bytes = {
            // SAFETY: a `Vec<u16>` buffer is 2-aligned, `u8` needs 1, and 2
            // is a multiple of 1, so the middle span covers the whole slice
            // (the prefix/suffix check is a defensive fail-closed guard).
            let (prefix, bytes, suffix) = unsafe { self.surface.pixels.align_to::<u8>() };
            if !prefix.is_empty() || !suffix.is_empty() {
                return;
            }
            bytes
        };
        #[cfg(not(target_endian = "little"))]
        let converted: Vec<u8> = self
            .surface
            .pixels
            .iter()
            .flat_map(|pixel| pixel.to_le_bytes())
            .collect();
        #[cfg(not(target_endian = "little"))]
        let bytes = converted.as_slice();
        if texture.update(None, bytes, self.surface.pitch).is_err() {
            return;
        }
        self.canvas.set_draw_color(Color::BLACK);
        self.canvas.clear();
        let dest = Rect::new(
            self.viewport.x,
            self.viewport.y,
            self.viewport.physical_width,
            self.viewport.physical_height,
        );
        let _ = self.canvas.copy(&texture, None, Some(dest));
        self.canvas.present();
    }

    fn capture_frame(&mut self, _source: FrameCaptureSource) -> Option<CapturedFrame> {
        // Presentation only scales the surface, so both sources are the
        // current RGB565 image.
        self.flush();
        Some(CapturedFrame {
            rgba: self.surface_rgba(),
            width: self.surface.width,
            height: self.surface.height,
        })
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.output_width = width.max(1);
        self.output_height = height.max(1);
        self.update_render_viewport();
    }

    fn set_fog(&mut self, _enabled: bool, _near: f32, _far: f32, _color: [f32; 3]) {}

    fn supports_models(&self) -> bool {
        true
    }

    fn draw_native_sprite_quad(&mut self, id: u32, corners: [(i32, i32); 4]) {
        self.draw_now(FillSlot::TexturedQuad, &quad_packet(corners, id), None);
    }

    fn queue_native_sprite_quad(&mut self, id: u32, corners: [(i32, i32); 4], key: i32) {
        self.scene.queue_native_sprite_quad(id, corners, key);
    }

    fn destroy_texture(&mut self, id: TextureId) {
        self.flush();
        self.scene.destroy_material(id.0 as MaterialId);
    }

    fn set_sprite_clip(&mut self, rect: Option<(i32, i32, u32, u32)>) {
        self.flush();
        self.sprite_clip = rect.map(|(x, y, width, height)| {
            let surface = full_clip(&self.surface);
            ClipRect {
                x0: (x.max(0) as i16).min(surface.x1),
                y0: (y.max(0) as i16).min(surface.y1),
                x1: ((x + width as i32).clamp(0, i32::from(surface.x1))) as i16,
                y1: ((y + height as i32).clamp(0, i32::from(surface.y1))) as i16,
            }
        });
    }

    fn draw_globe_rim(
        &mut self,
        rim: &[crate::software::GlobeRimPixel],
        source: [u32; 2],
        rect: (i32, i32, u32, u32),
    ) -> bool {
        self.flush();
        self.surface.mix_globe_rim(rim, source, rect);
        true
    }

    fn draw_sprite(&mut self, rgba: &[u8], width: u32, height: u32, x: i32, y: i32) {
        self.draw_rgba_sprite(rgba, width, height, x, y, WorldSpriteBlend::Masked);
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
        self.draw_rgba_sprite(rgba, width, height, x, y, blend);
    }

    fn draw_material_sprite_quad(
        &mut self,
        rgba: &[u8],
        width: u32,
        height: u32,
        corners: [(i32, i32); 4],
        blend: WorldSpriteBlend,
    ) {
        if width == 0 || height == 0 {
            return;
        }
        let flags = match blend {
            WorldSpriteBlend::Masked => 0,
            WorldSpriteBlend::HalfAdditive => material_flags::HALF_ADDITIVE,
            WorldSpriteBlend::Additive => material_flags::ADDITIVE,
        };
        let material = overlay_material(rgba, width, height, flags);
        self.draw_textured_quad(corners, material);
    }

    fn draw_fullscreen(&mut self, rgba: &[u8], src_w: u32, src_h: u32) {
        self.flush();
        if rgba.is_empty() || src_w == 0 || src_h == 0 {
            return;
        }
        let (width, height) = (self.surface.width, self.surface.height);
        let row_words = self.surface.pitch / 2;
        for y in 0..height {
            let src_y = (y * src_h / height).min(src_h - 1);
            for x in 0..width {
                let src_x = (x * src_w / width).min(src_w - 1);
                let at = ((src_y * src_w + src_x) * 4) as usize;
                if let Some(pixel) = rgba.get(at..at + 3) {
                    self.surface.pixels[y as usize * row_words + x as usize] =
                        rgb565(pixel[0], pixel[1], pixel[2]);
                }
            }
        }
    }

    fn draw_color_overlay(&mut self, r: f32, g: f32, b: f32, a: f32) {
        self.flush();
        if a < 0.001 {
            return;
        }
        // Port fade adapter: source-alpha blending in 8-bit channels.
        let alpha = (a.min(1.0) * 255.0) as u32;
        let inverse = 255 - alpha;
        let source = [r, g, b].map(|channel| (channel.clamp(0.0, 1.0) * 255.0) as u32);
        for pixel in &mut self.surface.pixels {
            let [pr, pg, pb, _] = rgba8(*pixel);
            let mix = |d: u8, s: u32| ((u32::from(d) * inverse + s * alpha) / 255) as u8;
            *pixel = rgb565(mix(pr, source[0]), mix(pg, source[1]), mix(pb, source[2]));
        }
    }

    fn viewport_size(&self) -> (u32, u32) {
        (self.surface.width, self.surface.height)
    }

    fn ui_submission_policy(&self) -> crate::ui_mapping::UiSubmissionPolicy {
        self.ui_submission_policy
    }

    fn set_ui_submission_policy(&mut self, policy: crate::ui_mapping::UiSubmissionPolicy) {
        self.ui_submission_policy = policy;
    }

    fn authored_pixel_scale(&self) -> f32 {
        self.ui_submission_policy.authored_pixel_scale(
            self.surface_scaling(),
            [self.output_width, self.output_height],
            self.reference_height,
        )
    }

    fn set_display(&mut self, request: crate::config::DisplayRequest) -> Result<(), String> {
        let result = crate::window::apply_display(self.canvas.window_mut(), request);
        // Adopt the output either way: a restored window may still differ.
        if let Ok((w, h)) = self.canvas.output_size() {
            self.resize(w, h);
        }
        result
    }

    fn display_index(&self) -> Option<i32> {
        self.canvas.window().display_index().ok()
    }

    fn window_placement(&self) -> Option<crate::WindowPlacement> {
        crate::WindowPlacement::of(self.canvas.window())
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
    use super::*;

    #[test]
    fn the_handler_stack_override_reads_hexadecimal() {
        assert_eq!(handler_esp(None), HANDLER_ESP);
        assert_eq!(handler_esp(Some("0x0019FDEC")), 0x0019_FDEC);
        assert_eq!(handler_esp(Some(" 0019fdec ")), 0x0019_FDEC);
        assert_eq!(handler_esp(Some("not a number")), HANDLER_ESP);
        // Only the high half reaches pixels: the page both measured
        // launches (TTD's and the lab's ordinary one) drew on.
        assert_eq!(HANDLER_ESP >> 16, 0x001A);
    }
}
