//! The producer half of retail's renderer, shared by the backends that drain
//! its primitive queue: the ground scan, the water pass, model faces, edges
//! and billboards, particles, painter programs and the materials they bind.
//! The backends differ only in how a queued packet is filled.

use v2k_formats::system::PaletteEntry;
use v2k_formats::terrain::{TerrainGrid, WaterAnimation};

use crate::camera::Camera;
use crate::projection::{
    NativeViewportWords, ProjectionEffect, SceneProjectionAuthority, ScreenFit,
};
use crate::renderer::{ModelDepthPolicy, RenderScene, TextureId, WorldModelFog};
use crate::software::particle::ParticleScene;
use crate::software::store::{rgb565, MaterialStore, OwnedMaterial};
use crate::software::terrain::{
    draw_ground, ground_lead, GroundMaterial, GroundProjection, GroundScene,
};
use crate::software::water::{draw_water, WaterScene};
use crate::software::{material_flags, FillSlot, MaterialId, PrimitiveQueue, QueueError};
use crate::sw_model::{
    prepare_model_billboards, prepare_model_body, queue_world_sprites, DerivedMaterials,
    ModelMaterials, ModelScene,
};
use crate::sw_painter::PainterStack;
use crate::terrain_tiles::InfectionTerrainAnimation;

/// What `FUN_00431A60` shares with the frame's ground scan: the light
/// window, scan counts, shade dwords and the shoreline sprite records.
struct WaterInputs {
    light: Box<[i8; 1024]>,
    light_origin: [u8; 2],
    rows: u32,
    points: u32,
    shade_words: [u32; 8],
    /// Global index of shoreline shape 0 and its five records.
    shore_base: u32,
    shore: Vec<crate::terrain_tiles::NativeSpriteRef>,
}

/// The floating camera's lens, for scenes without a native one.
#[derive(Debug, Clone, Copy)]
struct FloatLens {
    fov: f32,
    offset: [f32; 2],
}

pub(crate) struct SceneQueue {
    /// The drawing surface's size, for scenes without a native lens.
    pub(crate) size: [u32; 2],
    /// `PortFixes::far_ribbons`; retail's wrapping words until a backend
    /// asks for the fix.
    pub(crate) drop_wrapped_ribbons: bool,
    queue: PrimitiveQueue,
    /// Bound materials; persistent textures use their [`TextureId`] value.
    pub(crate) materials: MaterialStore,
    /// Records queued since the last drain.
    queued: bool,
    scene: RenderScene,
    authority: SceneProjectionAuthority,
    effect: ProjectionEffect,
    /// Whether the world context's projectors are `FUN_00433FA0`'s underwater
    /// pair: its last install, which a scene boundary keeps.
    world_underwater: bool,
    /// The world context's eye Y word (`+8`), as `FUN_0040F350` last copied it.
    world_eye_y_raw: i32,
    world_fog: Option<WorldModelFog>,
    native_viewport: Option<NativeViewportWords>,
    /// `FUN_00433530`'s process state, advanced only by terrain draws.
    infection: InfectionTerrainAnimation,
    /// Ground queue errors are reported once.
    ground_error_reported: bool,
    camera_position: [f32; 3],
    camera_basis: [[f32; 3]; 3],
    camera_lens: Option<FloatLens>,
    /// Sprite materials re-flagged per face (blend, row 28).
    derived: DerivedMaterials,
    model_error_reported: bool,
    /// This frame's ground inputs the water pass reuses.
    water: Option<WaterInputs>,
    water_error_reported: bool,
    /// Model trees whose painter programs are running.
    painter: PainterStack,
    /// The FIFO group holding a run of draws the caller already ordered
    /// (its key), see [`SceneQueue::enter_ordered_run`].
    ordered_run: Option<i32>,
    /// Materials bound only until the queue next drains.
    transient: Vec<MaterialId>,
}

/// Sprite materials for model faces, with the face's flags folded in.
struct BackendMaterials<'a> {
    store: &'a mut MaterialStore,
    derived: &'a mut DerivedMaterials,
}

impl ModelMaterials for BackendMaterials<'_> {
    fn face_material(&mut self, texture: u32, flags: u16) -> Option<MaterialId> {
        if let Some(&id) = self.derived.by_flags.get(&(texture, flags)) {
            return Some(id);
        }
        let base = self.store.get(texture)?;
        let id = if flags == 0 {
            texture
        } else {
            let mut material = base.clone();
            material.flags |= flags;
            self.store.insert(material)
        };
        self.derived.by_flags.insert((texture, flags), id);
        Some(id)
    }

    fn material_size(&self, id: MaterialId) -> Option<(u16, u16)> {
        self.store
            .get(id)
            .map(|material| (material.width, material.height))
    }
}

impl SceneQueue {
    /// `arena` is retail's [`WORLD_ARENA_BYTES`] unless the screen is wider.
    pub(crate) fn new(size: [u32; 2], arena: usize) -> Self {
        Self {
            size,
            drop_wrapped_ribbons: false,
            queue: PrimitiveQueue::new(arena).expect("world arena size"),
            materials: MaterialStore::default(),
            queued: false,
            scene: RenderScene::Menu,
            authority: SceneProjectionAuthority::default(),
            effect: ProjectionEffect::None,
            world_underwater: false,
            world_eye_y_raw: 0,
            world_fog: None,
            native_viewport: None,
            infection: InfectionTerrainAnimation::default(),
            ground_error_reported: false,
            camera_position: [0.0; 3],
            camera_basis: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            camera_lens: None,
            derived: DerivedMaterials::default(),
            model_error_reported: false,
            water: None,
            water_error_reported: false,
            painter: PainterStack::default(),
            ordered_run: None,
            transient: Vec::new(),
        }
    }

    /// Starting a scene: the caller has drained the queue.
    pub(crate) fn begin_scene(&mut self, scene: RenderScene) {
        self.scene = scene;
        // The water pass reuses this scene's ground inputs only.
        self.water = None;
        self.authority = SceneProjectionAuthority::default();
        self.effect = ProjectionEffect::None;
        // Only the world takes depth: menu and HUD models keep painter order.
        self.queue.flat = scene == RenderScene::Menu || self.ordered_run.is_some();
    }

    /// Drain queued primitives into `fill` in retail's order
    /// (`FUN_004948F0`), then reset the queue (`FUN_004948C0`).
    pub(crate) fn drain(
        &mut self,
        mut fill: impl FnMut(FillSlot, &[u8], &MaterialStore, Option<[i32; 4]>),
    ) {
        self.settle_models();
        if !self.queued {
            return;
        }
        let Self {
            queue, materials, ..
        } = self;
        queue.flush_with_depth(&mut |slot, payload, depth| {
            fill(slot, payload, materials, depth);
            0
        });
        queue.reset();
        self.queued = false;
        for id in self.transient.drain(..) {
            self.materials.remove(id);
            self.derived.forget(id, &mut self.materials);
        }
    }

    pub(crate) fn destroy_material(&mut self, id: MaterialId) {
        self.materials.remove(id);
        self.derived.forget(id, &mut self.materials);
    }

    pub(crate) fn set_projection_effect(&mut self, effect: ProjectionEffect) {
        self.effect = effect;
        if self.scene == RenderScene::World {
            self.world_underwater = matches!(effect, ProjectionEffect::RetailUnderwater { .. });
        }
    }

    pub(crate) fn world_context_underwater(&self) -> bool {
        self.world_underwater
    }

    pub(crate) fn world_context_eye_y_raw(&self) -> i32 {
        self.world_eye_y_raw
    }

    pub(crate) fn set_world_context_eye_y_raw(&mut self, eye_y_raw: i32) {
        self.world_eye_y_raw = eye_y_raw;
    }

    pub(crate) fn set_scene_projection_authority(&mut self, authority: SceneProjectionAuthority) {
        self.authority = authority;
    }

    pub(crate) fn scene_projection_authority(&self) -> SceneProjectionAuthority {
        self.authority
    }

    pub(crate) fn set_native_world_viewport(&mut self, viewport: Option<NativeViewportWords>) {
        self.native_viewport = viewport;
    }

    pub(crate) fn set_world_model_fog(&mut self, fog: Option<WorldModelFog>) {
        self.world_fog = fog;
    }

    pub(crate) fn world_model_fog(&self) -> Option<WorldModelFog> {
        (self.scene == RenderScene::World)
            .then_some(self.world_fog)
            .flatten()
    }

    pub(crate) fn retained_world_model_fog(&self) -> Option<WorldModelFog> {
        self.world_fog
    }

    pub(crate) fn world_fog_planes(&self) -> Option<[f32; 2]> {
        self.world_model_fog().map(|fog| {
            [
                fog.planes.near_raw as f32 / 256.0,
                fog.planes.far_raw as f32 / 256.0,
            ]
        })
    }

    pub(crate) fn set_camera(&mut self, camera: &Camera) {
        self.camera_position = camera.position;
        let view = camera.view_matrix();
        self.camera_basis = [
            [view[0], view[4], view[8]],
            [view[1], view[5], view[9]],
            [view[2], view[6], view[10]],
        ];
        self.camera_lens = Some(FloatLens {
            fov: camera.fov,
            offset: camera.projection_offset,
        });
    }

    /// `FUN_0042F960`: queue the opaque ground through the retail scan. It
    /// needs the scene's native viewport, lens and native terrain sprites;
    /// without them nothing is drawn.
    pub(crate) fn draw_terrain(
        &mut self,
        terrain: &TerrainGrid,
        _colors: &[PaletteEntry],
        frames: Option<&crate::terrain_tiles::TerrainFrames>,
        lights: Option<&crate::terrain_light::TerrainLightWindow>,
        elapsed_micros: u32,
        random_u16: &mut dyn FnMut() -> u16,
    ) {
        self.settle_models();
        self.infection.advance(elapsed_micros, random_u16);
        let (Some(frames), Some(viewport), SceneProjectionAuthority::Native(lens)) =
            (frames, self.native_viewport, self.authority)
        else {
            return;
        };
        let Some(native) = frames.native.as_ref() else {
            return;
        };
        let projection = self.ground_projection(lens, viewport);
        let viewport_pixels = lens.viewport_pixels();
        let empty_light = [0i8; 1024];
        let (light, light_origin) = lights.map_or((&empty_light, [0, 0]), |lights| lights.window());
        let points = frames.scan_rows.clamp(3, 30);
        let shore = crate::water::SHORELINE_BASE_OFFSET as usize;
        let shore = shore..shore + crate::water::SHORELINE_FRAME_COUNT as usize;
        self.water = Some(WaterInputs {
            light: Box::new(*light),
            light_origin,
            rows: lens.fit().rows(frames.scan_columns),
            points,
            shade_words: native.shade_words,
            shore_base: native.tile_base + crate::water::SHORELINE_BASE_OFFSET,
            shore: native
                .sprites
                .get(shore)
                .map(<[_]>::to_vec)
                .unwrap_or_default(),
        });
        let motion = self.infection.frame();
        let fog_colour = self.ground_fog_colour();
        let sprites = &native.sprites;
        let tile_base = native.tile_base;
        let sprite = |index: u32| {
            let local = index.wrapping_sub(tile_base) as usize;
            let record = sprites.get(local).or_else(|| sprites.first()).copied();
            record.map_or(
                GroundMaterial {
                    id: 0,
                    width: 1,
                    height: 1,
                },
                |record| GroundMaterial {
                    id: record.id,
                    width: record.width,
                    height: record.height,
                },
            )
        };
        let scene = GroundScene {
            grid: terrain,
            projection,
            eye: viewport.origin_raw.map(|value| value as i16),
            lead: ground_lead(viewport.axes_q31[2][1]),
            screen_height: viewport_pixels[1] as i16,
            shade_words: native.shade_words,
            fog_colour,
            cap_colour: native.cap_colour,
            rows: lens.fit().rows(frames.scan_columns),
            points,
            light,
            light_origin,
            infection_offsets: motion.offsets(),
            infection_selectors: motion.selectors(),
            tiles: &frames.lookup,
            tile_base,
            infection_base: tile_base + crate::terrain_tiles::INFECTION_BASE_OFFSET,
            sprite: &sprite,
        };
        match draw_ground(&mut self.queue, &scene) {
            Ok(()) => {}
            Err(error) if !self.ground_error_reported => {
                self.ground_error_reported = true;
                eprintln!("software ground: {error:?}; the rest of the ground is not queued");
            }
            Err(_) => {}
        }
        self.queued = true;
    }

    /// `FUN_00431A40 -> FUN_00431A60`: queue the sea through the water pass with the
    /// light, counts and shoreline sprites of this frame's ground scan.
    /// Its context comes from `FUN_00431890` too, which advances
    /// `FUN_00433530` a second time in the frame.
    pub(crate) fn draw_water(
        &mut self,
        terrain: &TerrainGrid,
        retail_tick: i32,
        elapsed_micros: u32,
        random_u16: &mut dyn FnMut() -> u16,
    ) {
        self.settle_models();
        self.infection.advance(elapsed_micros, random_u16);
        let (Some(inputs), Some(viewport), SceneProjectionAuthority::Native(lens)) =
            (self.water.as_ref(), self.native_viewport, self.authority)
        else {
            return;
        };
        if inputs.shore.is_empty() {
            return;
        }
        let projection = self.ground_projection(lens, viewport);
        let shore_base = inputs.shore_base;
        let shore = &inputs.shore;
        let sprite = |index: u32| {
            let record = shore
                .get(index.wrapping_sub(shore_base) as usize)
                .or_else(|| shore.first())
                .copied();
            record.map_or(
                GroundMaterial {
                    id: 0,
                    width: 1,
                    height: 1,
                },
                |record| GroundMaterial {
                    id: record.id,
                    width: record.width,
                    height: record.height,
                },
            )
        };
        let scene = GroundScene {
            grid: terrain,
            projection,
            eye: viewport.origin_raw.map(|value| value as i16),
            lead: ground_lead(viewport.axes_q31[2][1]),
            screen_height: lens.viewport_pixels()[1] as i16,
            shade_words: inputs.shade_words,
            fog_colour: self.ground_fog_colour(),
            cap_colour: 0,
            rows: inputs.rows,
            points: inputs.points,
            light: &inputs.light,
            light_origin: inputs.light_origin,
            infection_offsets: [0; 16],
            infection_selectors: &[0; 256],
            tiles: &[],
            tile_base: 0,
            infection_base: 0,
            sprite: &sprite,
        };
        let water = WaterScene {
            sea_level: terrain.sea_level_raw(),
            animation: WaterAnimation::Animated { tick: retail_tick },
            shore_base,
        };
        match draw_water(&mut self.queue, &scene, &water) {
            Ok(()) => {}
            Err(error) if !self.water_error_reported => {
                self.water_error_reported = true;
                eprintln!("software water: {error:?}; the rest of the water is not queued");
            }
            Err(_) => {}
        }
        self.queued = true;
    }

    pub(crate) fn draw_world_sprites(&mut self, sprites: &[crate::renderer::WorldSprite]) {
        self.settle_models();
        let Some(scene) = self.model_scene(crate::renderer::ModelNearClip::RetailWorld) else {
            return;
        };
        // FUN_0043D410's context: the world projector, eye words and fog
        // colour; each particle brings its fog planes.
        let particles = match (self.native_viewport, self.authority) {
            (Some(viewport), SceneProjectionAuthority::Native(lens)) => Some(ParticleScene {
                projection: self.ground_projection(lens, viewport),
                eye: viewport.origin_raw.map(|value| value as i16),
                fog_near: i32::MAX,
                far: i32::MAX,
                fog_colour: self.ground_fog_colour(),
            }),
            _ => None,
        };
        let mut materials = BackendMaterials {
            store: &mut self.materials,
            derived: &mut self.derived,
        };
        if let Err(error) = queue_world_sprites(
            &mut self.queue,
            sprites,
            &scene,
            particles.as_ref(),
            &mut materials,
        ) {
            if !self.model_error_reported {
                self.model_error_reported = true;
                eprintln!("software sprites: {error:?}; later ones this frame are dropped");
            }
        }
        self.queued = true;
    }

    pub(crate) fn draw_model_billboards(&mut self, draw: crate::renderer::ModelBillboardDraw<'_>) {
        let scene = self.model_scene(draw.near_clip);
        let mut materials = BackendMaterials {
            store: &mut self.materials,
            derived: &mut self.derived,
        };
        let prepared =
            scene.and_then(|scene| prepare_model_billboards(&draw, &scene, &mut materials));
        let result = if self.painter.awaiting_billboards() {
            self.painter.attach_billboards(&mut self.queue, prepared)
        } else {
            self.finish_trees();
            self.enter_ordered_run(draw.depth_policy);
            prepared.map_or(Ok(()), |billboards| billboards.emit_all(&mut self.queue))
        };
        self.report_model_error(result);
        self.queued = true;
    }

    pub(crate) fn end_model_node(&mut self) {
        let result = self.painter.end_node(&mut self.queue);
        self.report_model_error(result);
        self.queued = true;
    }

    pub(crate) fn draw_model_body(&mut self, draw: crate::renderer::ModelDraw<'_>) {
        let scene = self.model_scene(draw.near_clip);
        let mut materials = BackendMaterials {
            store: &mut self.materials,
            derived: &mut self.derived,
        };
        let prepared = scene.and_then(|scene| prepare_model_body(&draw, &scene, &mut materials));
        let result = match draw.painter {
            Some(node) => {
                self.close_ordered_run();
                self.painter.begin_node(
                    &mut self.queue,
                    prepared,
                    node.program,
                    node.parent_instance,
                )
            }
            None => {
                self.finish_trees();
                self.enter_ordered_run(draw.depth_policy);
                prepared.map_or(Ok(()), |node| node.emit_all(&mut self.queue))
            }
        };
        self.report_model_error(result);
        self.queued = true;
    }

    pub(crate) fn create_indexed_model_texture(
        &mut self,
        texture: crate::renderer::IndexedModelTexture<'_>,
    ) -> Option<TextureId> {
        let words: Vec<u16> = texture
            .palette_rgba
            .chunks_exact(4)
            .map(|pixel| rgb565(pixel[0], pixel[1], pixel[2]))
            .collect();
        let flags = if texture.transparent_zero {
            crate::software::material_flags::KEYED
        } else {
            0
        };
        let material =
            OwnedMaterial::indexed(texture.indices, texture.width, texture.height, words, flags);
        Some(TextureId(self.materials.insert(material)))
    }

    pub(crate) fn create_texture(
        &mut self,
        rgba: &[u8],
        width: u32,
        height: u32,
    ) -> Option<TextureId> {
        let id = self
            .materials
            .insert(OwnedMaterial::raw_from_rgba(rgba, width, height, 0));
        Some(TextureId(id))
    }

    pub(crate) fn create_native_sprite(
        &mut self,
        sprite: crate::renderer::NativeSprite<'_>,
    ) -> Option<u32> {
        Some(self.materials.insert(OwnedMaterial::from_native(&sprite)))
    }

    /// `FUN_0042D030`: a screen billboard (the menu and cinematic V2000
    /// emblems) queued as a keyed textured quad with its additive sprite, so
    /// that the sorted scene paints around it by depth. `view_depth` is in
    /// view units of the current scene's coordinates.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_additive_sprite_at_depth(
        &mut self,
        rgba: &[u8],
        width: u32,
        height: u32,
        (x, y, drawn_width, drawn_height): (i32, i32, i32, i32),
        view_depth: f32,
    ) {
        if width == 0 || height == 0 {
            return;
        }
        self.settle_models();
        let units = match self.scene {
            RenderScene::Menu => 100.0,
            RenderScene::World => 256.0,
        };
        let key = (view_depth * units) as i32;
        let material = overlay_material(rgba, width, height, material_flags::ADDITIVE);
        let id = self.materials.insert(material);
        self.transient.push(id);
        let corners = rect_corners(x, y, drawn_width, drawn_height);
        match self.queue.push(key, FillSlot::TexturedQuad, 0x18) {
            Ok(payload) => {
                for (index, (x, y)) in corners.into_iter().enumerate() {
                    payload[4 * index..4 * index + 2].copy_from_slice(&(x as i16).to_le_bytes());
                    payload[4 * index + 2..4 * index + 4]
                        .copy_from_slice(&(y as i16).to_le_bytes());
                }
                payload[0x10..0x14].copy_from_slice(&id.to_le_bytes());
                payload[0x14..0x18].copy_from_slice(&8u32.to_le_bytes());
                self.queue.set_depth([key; 4]);
            }
            Err(error) => self.report_model_error(Err(error)),
        }
        self.queued = true;
    }

    /// A registered record queued as one textured quad keyed `key`; the
    /// queue frees it once drained.
    pub(crate) fn queue_native_sprite_quad(
        &mut self,
        id: MaterialId,
        corners: [(i32, i32); 4],
        key: i32,
    ) {
        self.settle_models();
        self.transient.push(id);
        let packet = quad_packet(corners, id);
        match self.queue.push(key, FillSlot::TexturedQuad, packet.len()) {
            Ok(payload) => payload[..packet.len()].copy_from_slice(&packet),
            Err(error) => self.report_model_error(Err(error)),
        }
        self.queued = true;
    }

    /// Finish every running painter program and close an ordered run:
    /// another producer queues next, or the queue drains.
    pub(crate) fn settle_models(&mut self) {
        self.finish_trees();
        self.close_ordered_run();
    }

    pub(crate) fn finish_trees(&mut self) {
        if !self.painter.is_empty() {
            let result = self.painter.finish_all(&mut self.queue);
            self.report_model_error(result);
        }
    }

    /// Draws the caller already put in painter order ([`ModelDepthPolicy::Painter`]
    /// and `PainterGroup`) keep that order inside one FIFO group: keyed by the
    /// group's depth, or drawn after the sorted scene for an isolated
    /// overlay. Other draws close the run.
    pub(crate) fn enter_ordered_run(&mut self, policy: ModelDepthPolicy) {
        let key = match policy {
            ModelDepthPolicy::Geometry => None,
            ModelDepthPolicy::Painter => Some(i32::MIN),
            // Frontend VIEW units are its raw model units.
            ModelDepthPolicy::PainterGroup { view_depth_raw } => Some(view_depth_raw),
        };
        if key == self.ordered_run {
            return;
        }
        self.close_ordered_run();
        if let Some(key) = key {
            match self.queue.begin_fifo_group(key) {
                Ok(()) => {
                    self.ordered_run = Some(key);
                    self.queue.flat = true;
                }
                Err(error) => self.report_model_error(Err(error)),
            }
        }
    }

    pub(crate) fn close_ordered_run(&mut self) {
        if self.ordered_run.take().is_some() {
            self.queue.flat = self.scene == RenderScene::Menu;
            let result = self.queue.end_group();
            self.report_model_error(result);
        }
    }

    pub(crate) fn report_model_error(&mut self, result: Result<(), QueueError>) {
        if let Err(error) = result {
            if !self.model_error_reported {
                self.model_error_reported = true;
                eprintln!("software models: {error:?}; later primitives this frame are dropped");
            }
        }
    }

    /// The world projection words (`0x004FEEA0..0x004FEEF0`): the native
    /// viewport's axes, the native lens, and the fade ramp between the world
    /// fog planes.
    pub(crate) fn ground_projection(
        &self,
        lens: crate::projection::NativeScreenProjection,
        viewport: NativeViewportWords,
    ) -> GroundProjection {
        let fade = match self.world_model_fog() {
            Some(fog) if fog.planes.far_raw > fog.planes.near_raw => [
                0x0100_0000 / (fog.planes.far_raw - fog.planes.near_raw),
                fog.planes.near_raw,
                fog.planes.far_raw,
            ],
            _ => [0, i32::MAX, i32::MAX],
        };
        GroundProjection {
            axes_q31: viewport.axes_q31,
            translation: [0; 3],
            focal: lens.focal_pixels(),
            bounds: lens.viewport_pixels().map(|value| value as u32),
            centre: lens.centre_pixels(),
            fade,
            screen: self.screen_fit(lens.fit()),
            wet_clock: match self.effect {
                ProjectionEffect::RetailUnderwater { tick } => Some(tick as u32),
                ProjectionEffect::None => None,
            },
        }
    }

    fn screen_fit(&self, lens: ScreenFit) -> ScreenFit {
        ScreenFit {
            drop_wrapped_ribbons: self.drop_wrapped_ribbons,
            ..lens
        }
    }

    /// The world fog colour as a display word (context `+0x28`).
    pub(crate) fn ground_fog_colour(&self) -> u32 {
        self.world_fog.map_or(0, |fog| {
            let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0) as u8;
            u32::from(rgb565(
                byte(fog.color[0]),
                byte(fog.color[1]),
                byte(fog.color[2]),
            ))
        })
    }

    pub(crate) fn model_scene(
        &self,
        near_clip: crate::renderer::ModelNearClip,
    ) -> Option<ModelScene> {
        let native = match self.authority {
            SceneProjectionAuthority::Native(_) => self.native_viewport,
            _ => None,
        };
        Some(ModelScene {
            camera_position: self.camera_position,
            camera_basis: self.camera_basis,
            native,
            lens: self.model_lens()?,
            world_fog: self.world_model_fog(),
            units: ModelScene::units_for(native.is_some(), near_clip),
        })
    }

    /// The lens model bodies project with: the scene's native lens, else one
    /// derived from the floating camera over the logical surface.
    pub(crate) fn model_lens(&self) -> Option<GroundProjection> {
        let identity = [[0; 3]; 3];
        let wet_clock = match self.effect {
            ProjectionEffect::RetailUnderwater { tick } => Some(tick as u32),
            ProjectionEffect::None => None,
        };
        if let SceneProjectionAuthority::Native(lens) = self.authority {
            let viewport = lens.viewport_pixels();
            return Some(GroundProjection {
                axes_q31: identity,
                translation: [0; 3],
                focal: lens.focal_pixels(),
                bounds: viewport.map(|value| value as u32),
                centre: lens.centre_pixels(),
                fade: [0, i32::MAX, i32::MAX],
                screen: self.screen_fit(lens.fit()),
                wet_clock,
            });
        }
        let camera = self.camera_lens?;
        let (width, height) = (self.size[0] as f32, self.size[1] as f32);
        let focal = height * 0.5 / (camera.fov * 0.5).tan();
        Some(GroundProjection {
            axes_q31: identity,
            translation: [0; 3],
            focal: [focal.round() as i32; 2],
            bounds: [self.size[0], self.size[1]],
            centre: [
                (width * 0.5 * (1.0 - camera.offset[0])) as i32,
                (height * 0.5 * (1.0 + camera.offset[1])) as i32,
            ],
            fade: [0, i32::MAX, i32::MAX],
            screen: self.screen_fit(ScreenFit::RETAIL),
            wet_clock,
        })
    }
}

/// A composited overlay image as a textured-quad material: indexed (as
/// retail's overlay sprites are) when its colours fit a palette, else raw.
pub(crate) fn overlay_material(rgba: &[u8], width: u32, height: u32, flags: u16) -> OwnedMaterial {
    OwnedMaterial::indexed_from_rgba(rgba, width, height, flags)
        .unwrap_or_else(|| OwnedMaterial::raw_from_rgba(rgba, width, height, flags))
}

/// A textured quad's record: four (x, y) words, then the material id.
pub(crate) fn quad_packet(corners: [(i32, i32); 4], material: MaterialId) -> [u8; 0x14] {
    let mut packet = [0u8; 0x14];
    for (index, (x, y)) in corners.into_iter().enumerate() {
        packet[4 * index..4 * index + 2].copy_from_slice(&(x as i16).to_le_bytes());
        packet[4 * index + 2..4 * index + 4].copy_from_slice(&(y as i16).to_le_bytes());
    }
    packet[0x10..0x14].copy_from_slice(&material.to_le_bytes());
    packet
}

pub(crate) fn rect_corners(x: i32, y: i32, width: i32, height: i32) -> [(i32, i32); 4] {
    [
        (x, y),
        (x + width, y),
        (x + width, y + height),
        (x, y + height),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(rgba: [u8; 4]) -> OwnedMaterial {
        OwnedMaterial::raw_from_rgba(&rgba, 1, 1, 0)
    }

    #[test]
    fn the_full_frame_flash_at_key_zero_drains_before_klaus() {
        // FUN_00453410's flash (key 0) and Klaus's outer group (-2561)
        // share the world's sorted queue: he is painted over the flash.
        let mut scene = SceneQueue::new([640, 480], crate::software::WORLD_ARENA_BYTES);
        scene.begin_scene(RenderScene::World);
        let klaus = scene.materials.insert(pixel([0, 0, 0, 255]));
        let flash = scene.materials.insert(pixel([255, 255, 255, 255]));
        let corners = rect_corners(0, 0, 640, 480);
        scene.queue_native_sprite_quad(klaus, corners, -2561);
        scene.queue_native_sprite_quad(flash, corners, 0);
        let mut drawn = Vec::new();
        scene.drain(|_, payload, _, _| {
            drawn.push(MaterialId::from_le_bytes(
                payload[0x10..0x14].try_into().unwrap(),
            ))
        });
        assert_eq!(drawn, [flash, klaus]);
        assert!(
            scene.materials.get(flash).is_none(),
            "the queue frees its records"
        );
    }

    #[test]
    fn a_reused_slot_derives_from_its_new_material() {
        let mut store = MaterialStore::default();
        let mut derived = DerivedMaterials::default();
        let old = store.insert(pixel([0, 0, 0, 255]));
        let flags = material_flags::HALF_ADDITIVE;
        let mut materials = BackendMaterials {
            store: &mut store,
            derived: &mut derived,
        };
        materials.face_material(old, flags).unwrap();

        // Free the base as a transient or destroyed texture is freed, then
        // fill slots until a new texture lands in the old id.
        store.remove(old);
        derived.forget(old, &mut store);
        let white = pixel([255, 255, 255, 255]);
        let reused = std::iter::repeat_with(|| store.insert(white.clone()))
            .take(4)
            .find(|&id| id == old)
            .expect("the store reuses freed slots");

        let mut materials = BackendMaterials {
            store: &mut store,
            derived: &mut derived,
        };
        let id = materials.face_material(reused, flags).unwrap();
        let material = store.get(id).unwrap();
        assert_eq!(material.atlas[..2], white.atlas[..2]);
        assert_eq!(material.flags & flags, flags);
    }
}
