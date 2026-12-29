//! Model ambient/local light presentation and the viewmodel's draw-to-world lighting basis.
use super::{ModelLighting, SourceMaterial};
use crate::source_to_bevy;
use bevy::{
    asset::{Assets, Handle},
    camera::visibility::InheritedVisibility,
    ecs::{
        component::Component,
        entity::Entity,
        system::{Local, Query, Res, ResMut},
    },
    image::Image,
    math::{Mat4, Vec3},
    mesh::MeshTag,
    pbr::MeshMaterial3d,
    transform::components::Transform,
};
use modkit_core::lighting::{KeptLight, LightState, LightingData, StyleMark};
use std::{
    collections::HashMap,
    sync::{Arc, Weak},
};

/// A model lit by its own light state.
#[derive(Component)]
pub struct ModelLit {
    pub(super) entity: Option<usize>,
    pub(super) key: String,
    pub(super) scale: f32,
    pub(super) half_lambert: bool,
    last: Option<(glam::Vec3, bool)>,
    /// Origin seen on the preceding draw check, so a moving entity resamples once it stops.
    last_seen: Option<glam::Vec3>,
    /// Last unobstructed light-cache cell `(cache_cell(origin), half_lambert)`.
    last_cell: Option<([i32; 3], bool)>,
    /// What it shows of the light there (`r_lightinterp` fade).
    light: Option<modkit_core::lighting::LightAverage>,
    /// Entity lights (muzzle elights) lit this draw last time: relight once they end.
    dynamic: bool,
    /// The baked light it had last, whose light styles may change.
    baked: Option<[glam::Vec3; 6]>,
    /// The lamps whose light styles its light depends on.
    lamps: StyleMark,
    /// The cubemap sample it reflects, for a material that reflects one; usize::MAX before any.
    cubemap: Option<usize>,
    /// The light cache cell that sample was chosen in: the choice holds until it leaves the cell.
    cell: Option<[i32; 3]>,
    /// Cached `ModelIllumination` looked up once from `world.illumination`.
    illumination: Option<modkit_core::lighting::ModelIllumination>,
    /// Its entity's LightingOrigin/LightingOriginHack, resolved at its first lighting.
    origins: Option<Option<hl2_simulation::lighting_origins::LightingOrigin>>,
    /// The scene's lighting_origin_changes when `origins` was resolved.
    origins_changes: u32,
}

impl ModelLit {
    pub(crate) fn new(entity: Option<usize>, key: String, scale: f32, half_lambert: bool) -> Self {
        Self {
            entity,
            key,
            scale,
            half_lambert,
            last: None,
            last_seen: None,
            last_cell: None,
            light: None,
            dynamic: false,
            baked: None,
            lamps: StyleMark::default(),
            cubemap: None,
            cell: None,
            illumination: None,
            origins: None,
            origins_changes: 0,
        }
    }
    /// Whether the model's interpolated light has caught up to its target.
    fn settled(&self) -> bool {
        self.light
            .as_ref()
            .is_none_or(modkit_core::lighting::LightAverage::settled)
    }
    /// The light its draw shows `now`, on the way to `target`.
    fn average(
        &mut self,
        target: Option<&LightState>,
        now: f64,
        data: &LightingData,
    ) -> Option<LightState> {
        match (&mut self.light, target) {
            (Some(light), Some(target)) => light.follow(target),
            (None, Some(target)) => {
                self.light = Some(modkit_core::lighting::LightAverage::new(
                    target.clone(),
                    now,
                ));
            }
            _ => {}
        }
        let light = self.light.as_mut()?;
        light.advance(now, data);
        Some(light.shown().clone())
    }
    /// The point its entity is lit at: its own illumination point unless the entity names a
    /// lighting origin (hl2_simulation::lighting_origins).
    fn lighting_point(
        &mut self,
        game: &crate::gameplay::Gameplay,
        id: usize,
        point: glam::Vec3,
    ) -> glam::Vec3 {
        let scene = &game.scene;
        if self.origins_changes != scene.lighting_origin_changes {
            self.origins_changes = scene.lighting_origin_changes;
            self.origins = None;
            self.last = None;
            self.last_seen = None;
            self.last_cell = None;
        }
        let origins = *self.origins.get_or_insert_with(|| {
            hl2_simulation::lighting_origins::resolve(&game.world, &scene.keyvalue_overrides, id)
        });
        origins.map_or(point, |o| o.point(&game.scene.states, point))
    }
    /// The lighting offset of a relative lighting origin as the draw-to-lighting basis (the
    /// shader lights basis * position and normal): resolved by lighting_point first.
    fn lighting_basis(&self, game: &crate::gameplay::Gameplay) -> Option<Mat4> {
        let (rotation, translation) = self.origins.flatten()?.offset(&game.scene.states)?;
        // Source (x, y, z) is Bevy (x, z, -y): a proper rotation, so a quaternion's axis maps
        // the same way.
        let rotation = bevy::math::Quat::from_xyzw(rotation.x, rotation.z, -rotation.y, rotation.w);
        let translation = source_to_bevy(Vec3::from_array(translation.to_array()));
        Some(Mat4::from_rotation_translation(rotation, translation))
    }
    /// Keeps a cached light state's basis on the moving offset: the lighting point holds still
    /// in the mock car while the car (and its landmark) moves.
    fn rebase(
        &self,
        tag: u32,
        game: &crate::gameplay::Gameplay,
        (materials, slots): (
            &mut Assets<SourceMaterial>,
            &mut crate::material_slots::MaterialSlots,
        ),
        handle: &bevy::asset::Handle<SourceMaterial>,
    ) {
        let Some(basis) = self.lighting_basis(game) else {
            return;
        };
        let Some(mut lighting) = materials
            .get(handle)
            .map(|m| slots.draw_lighting(tag, m, handle.id()))
        else {
            return;
        };
        if lighting.basis != basis {
            lighting.basis = basis;
            if tag > 0 {
                slots.write_tagged_lighting(tag, lighting);
            } else {
                let key = (self.entity, self.half_lambert);
                slots.write_lighting(materials, handle, key, lighting);
            }
        }
    }
    /// Its material reflects the cubemap sample near it. A model loaded late has no mask for it
    /// yet, and without one a reflection is far too strong, so those do not reflect.
    pub(crate) fn reflecting(mut self, reflects: bool) -> Self {
        self.cubemap = reflects.then_some(usize::MAX);
        self
    }
    /// Its material began or stopped reflecting: the next check lights it and, when it
    /// reflects, chooses its sample as for a new draw.
    pub(super) fn start_or_stop_reflecting(&mut self, reflects: bool) {
        self.cubemap = reflects.then_some(usize::MAX);
        (self.last, self.last_seen, self.last_cell) = (None, None, None);
        self.cell = None;
    }
    /// Whether this draw chooses a dynamic per-location cubemap reflection sample.
    pub(crate) fn reflects(&self) -> bool {
        self.cubemap.is_some()
    }
    /// Returns the new cubemap index and texture if moving into `origin`'s light cache cell changes
    /// this model's reflection sample; updates the tracked cell without touching `Assets`.
    fn next_cubemap(
        &mut self,
        origin: glam::Vec3,
        data: &modkit_core::lighting::LightingData,
        cubemaps: Option<&super::cubemaps::ModelCubemaps>,
    ) -> Option<(usize, Handle<Image>)> {
        let cell = modkit_core::lighting::cache_cell(origin);
        let moved = self.cell.replace(cell) != Some(cell);
        let held = self.cubemap.filter(|_| moved)?;
        cubemaps
            .and_then(|cubes| cubes.pick(data.cache_point(origin)))
            .filter(|(index, _)| *index != held)
    }
}

const MAX_CACHED_CELLS: usize = 4096;

#[inline]
fn cell_center(cell: [i32; 3]) -> glam::Vec3 {
    glam::Vec3::new(
        cell[0] as f32 + 16.,
        cell[1] as f32 + 16.,
        cell[2] as f32 + 64.,
    )
}

#[derive(Clone, Copy)]
struct FrameTag {
    origin: glam::Vec3,
    last_cell: Option<([i32; 3], bool)>,
    dynamic: bool,
    lamps: StyleMark,
    half_lambert: bool,
    scale: f32,
    illum: modkit_core::lighting::ModelIllumination,
}

#[derive(Default)]
pub struct StaticLightCache {
    data: Option<Weak<modkit_core::lighting::LightingData>>,
    origin_changes: u32,
    cells: HashMap<[i32; 3], KeptLight>,
    entries: HashMap<Option<usize>, (glam::Vec3, KeptLight)>,
    frame_tags: HashMap<u32, FrameTag>,
    scratch: LightState,
}

impl StaticLightCache {
    fn record_tag(
        &mut self,
        tag: u32,
        lit: &ModelLit,
        origin: glam::Vec3,
        dynamic: bool,
        illum: modkit_core::lighting::ModelIllumination,
    ) {
        if tag > 0 && !lit.reflects() && lit.entity.is_some() {
            self.frame_tags.insert(
                tag,
                FrameTag {
                    origin,
                    last_cell: lit.last_cell,
                    dynamic,
                    lamps: lit.lamps,
                    half_lambert: lit.half_lambert,
                    scale: lit.scale,
                    illum,
                },
            );
        }
    }

    fn take_tag(
        &self,
        tag: u32,
        lit: &mut ModelLit,
        illum: modkit_core::lighting::ModelIllumination,
    ) -> bool {
        if tag > 0
            && !lit.reflects()
            && lit.entity.is_some()
            && let Some(&entry) = self.frame_tags.get(&tag)
            && entry.half_lambert == lit.half_lambert
            && entry.scale == lit.scale
            && entry.illum == illum
        {
            lit.dynamic = entry.dynamic;
            lit.last = Some((entry.origin, lit.half_lambert));
            lit.last_seen = Some(entry.origin);
            lit.last_cell = entry.last_cell;
            lit.lamps = entry.lamps;
            true
        } else {
            false
        }
    }

    fn prepare(&mut self, data: &Arc<modkit_core::lighting::LightingData>, origin_changes: u32) {
        let same_data = self
            .data
            .as_ref()
            .and_then(Weak::upgrade)
            .is_some_and(|prev| Arc::ptr_eq(&prev, data));
        if !same_data || self.origin_changes != origin_changes {
            self.entries.clear();
            self.cells.clear();
            self.data = Some(Arc::downgrade(data));
            self.origin_changes = origin_changes;
        }
        self.frame_tags.clear();
    }

    fn cell_state(&mut self, data: &LightingData, cell: [i32; 3]) -> &LightState {
        if self.cells.len() >= MAX_CACHED_CELLS {
            self.cells.clear();
        }
        self.cells
            .entry(cell)
            .or_insert_with(|| KeptLight::new(data, cell_center(cell)))
            .now(data)
    }

    fn entry_state(
        &mut self,
        data: &LightingData,
        entity: Option<usize>,
        origin: glam::Vec3,
    ) -> &LightState {
        let stale = self.entries.get(&entity).is_none_or(|(cached, _)| {
            cached.distance_squared(origin) >= 16.
                || (*cached != origin
                    && (data.leaf_at(*cached) != data.leaf_at(origin)
                        || data.trace(*cached, origin).is_some()))
        });
        if stale {
            let [x, y, _] = modkit_core::lighting::cache_cell(origin).map(|e| e as f32);
            let level = glam::Vec3::new(x + 16., y + 16., origin.z);
            let sample = if data.trace(origin, level).is_none() {
                level
            } else {
                origin
            };
            let light = KeptLight::new(data, sample);
            self.entries.insert(entity, (origin, light));
        }
        let (_, light) = self.entries.get_mut(&entity).expect("kept above");
        light.now(data)
    }

    /// The light of the map's own lights where `entity` is lit: its cell's where the way to the
    /// middle of the cell is free.
    fn static_state(
        &mut self,
        data: &LightingData,
        entity: Option<usize>,
        origin: glam::Vec3,
        cell_center_ok: Option<[i32; 3]>,
    ) -> &LightState {
        match cell_center_ok {
            Some(cell) => self.cell_state(data, cell),
            None => self.entry_state(data, entity, origin),
        }
    }
}

struct LightingContext<'a> {
    game: &'a crate::gameplay::Gameplay,
    sim: &'a crate::simulation::Simulation,
    data: &'a modkit_core::lighting::LightingData,
    elights: &'a [modkit_core::lighting::WorldLight],
    unbaked: usize,
    cubemaps: Option<&'a super::cubemaps::ModelCubemaps>,
    beam: crate::flashlight::ViewmodelLight,
    view: Mat4,
}

type LitDraws<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut ModelLit,
        &'static MeshMaterial3d<SourceMaterial>,
        Option<&'static MeshTag>,
        &'static InheritedVisibility,
    ),
>;

type LightingResources<'w, 's> = (
    Option<Res<'w, crate::performance::Performance>>,
    Option<Res<'w, super::cubemaps::ModelCubemaps>>,
    ResMut<'w, crate::material_slots::MaterialSlots>,
    Local<'s, StaticLightCache>,
);

/// Recompute each lit model's light state when its illumination origin moves
/// (retail light cache at origin + rotation * illumposition * scale), and every frame
/// while an entity light (muzzle elight) reaches it (ComputeDynamicLighting). What the model shows
/// follows it over time (`LightAverage`), and the boost is of what it shows.
pub fn present_lighting(
    game: Res<crate::gameplay::Gameplay>,
    sim: Res<crate::simulation::Simulation>,
    effects: Option<Res<crate::effects::Effects>>,
    flashlight: Res<crate::flashlight::HostFlashlight>,
    mut draws: LitDraws,
    mut materials: ResMut<Assets<SourceMaterial>>,
    (performance, cubemaps, mut slots, mut cache): LightingResources,
) {
    let _timing = crate::performance::scope(performance.as_deref(), "model lighting");
    let Some(data_arc) = game.world.lighting.as_ref() else {
        return;
    };
    cache.prepare(data_arc, game.scene.lighting_origin_changes);
    let mut elights = effects
        .as_deref()
        .map_or_else(Vec::new, |e| e.elights(data_arc.dynamic_minlight));
    let unbaked = game
        .scene
        .append_model_lights(&mut elights, data_arc.dynamic_minlight);
    let (yaw, pitch) = sim.view_angles();
    let ctx = LightingContext {
        game: &game,
        sim: &sim,
        data: data_arc,
        elights: &elights,
        unbaked,
        cubemaps: cubemaps.as_deref(),
        beam: crate::flashlight::ViewmodelLight::from_light(flashlight.light()),
        view: viewmodel_basis(sim.view_origin(), yaw, pitch),
    };
    for (mut lit, material, tag, visible) in &mut draws {
        if !visible.get() && lit.last.is_some() {
            continue;
        }
        let assets = (&mut *materials, &mut *slots);
        let tag_val = tag.map_or(0, |t| t.value);
        present_draw_lighting(&ctx, (&mut lit, &material.0, tag_val), &mut cache, assets);
    }
}

fn model_illumination(
    lit: &mut ModelLit,
    game: &crate::gameplay::Gameplay,
) -> modkit_core::lighting::ModelIllumination {
    *lit.illumination.get_or_insert_with(|| {
        game.world
            .illumination
            .get(&lit.key)
            .copied()
            .unwrap_or_default()
    })
}

fn present_draw_lighting(
    ctx: &LightingContext<'_>,
    (lit, material, tag): (&mut ModelLit, &Handle<SourceMaterial>, u32),
    cache: &mut StaticLightCache,
    (materials, slots): (
        &mut Assets<SourceMaterial>,
        &mut crate::material_slots::MaterialSlots,
    ),
) {
    let illumination = model_illumination(lit, ctx.game);
    if cache.take_tag(tag, lit, illumination) {
        return;
    }
    let Some(origin) = resolve_lighting_origin(ctx, lit, illumination) else {
        return;
    };
    let room = room_ambient(ctx.game, lit, origin);
    let ambient = own_ambient(ctx.game, lit).or(room.as_ref());
    let baked = ambient.map(|bake| bake.shown(|s| ctx.game.scene.lightstyles.value(s)));
    let same_baked = std::mem::replace(&mut lit.baked, baked) == baked;
    let lights = ambient.map_or(ctx.elights, |_| &ctx.elights[..ctx.unbaked]);
    let lit_dynamic = lights
        .iter()
        .any(|l| modkit_core::lighting::dynamic_reaches(origin, l));
    let same_lamps = !ctx.data.styles.changed_since(lit.lamps);
    let same_lights = !lit_dynamic && !lit.dynamic && same_baked && same_lamps;
    let moved_less_than_4 = moved_within_4(ctx.data, lit, origin);
    let same_light = same_lights && moved_less_than_4;
    let cell = modkit_core::lighting::cache_cell(origin);
    let reaches_center = (moved_less_than_4 && lit.last_cell == Some((cell, lit.half_lambert)))
        || ctx.data.trace(origin, cell_center(cell)).is_none();
    let same_cell =
        same_lights && reaches_center && lit.last_cell == Some((cell, lit.half_lambert));
    let holds = lit.entity.is_some() && (same_light || same_cell);
    if holds && lit.settled() {
        let skipped_origin = if same_light {
            lit.last.map_or(origin, |(p, _)| p)
        } else {
            lit.last = Some((origin, lit.half_lambert));
            origin
        };
        finish_skipped_draw(
            ctx,
            (lit, tag, skipped_origin, lit_dynamic, illumination),
            cache,
            (materials, slots),
            material,
        );
        return;
    }
    let Some(existing) = materials.get(material) else {
        return;
    };
    let current = slots.draw_lighting(tag, existing, material.id());
    let cell_center_ok = reaches_center.then_some(cell);
    let uniform = compute_draw_uniform(
        ctx,
        lit,
        (
            &current,
            origin,
            cell_center_ok,
            lit_dynamic,
            same_light,
            holds,
        ),
        ambient,
        illumination,
        cache,
    );
    let beam_changed = lit.entity.is_none() && existing.viewmodel_flashlight != ctx.beam;
    let env_state = if lit.reflects() {
        (
            lit.next_cubemap(origin, ctx.data, ctx.cubemaps),
            existing.envmap.clone(),
            existing.envmap_tint.w,
        )
    } else {
        (None, Handle::default(), 1.)
    };
    lit.dynamic = lit_dynamic;
    lit.last = Some((origin, lit.half_lambert));
    lit.last_cell = reaches_center.then_some((cell, lit.half_lambert));
    if current != uniform {
        if tag > 0 {
            slots.write_tagged_lighting(tag, uniform);
        } else {
            slots.write_lighting(materials, material, (lit.entity, lit.half_lambert), uniform);
        }
    }
    apply_material_lighting_updates(
        lit,
        material,
        materials,
        (beam_changed, ctx.beam),
        env_state,
    );
    cache.record_tag(tag, lit, origin, lit_dynamic, illumination);
}

fn moved_within_4(
    data: &modkit_core::lighting::LightingData,
    lit: &mut ModelLit,
    origin: glam::Vec3,
) -> bool {
    let prev_seen = lit.last_seen.replace(origin);
    lit.last.is_some_and(|(last, hl)| {
        hl == lit.half_lambert
            && last.distance_squared(origin) < 16.
            && (last == origin
                || (prev_seen != Some(origin)
                    && data.leaf_at(last) == data.leaf_at(origin)
                    && data.trace(last, origin).is_none()))
    })
}

fn finish_skipped_draw(
    ctx: &LightingContext<'_>,
    (lit, tag, origin, lit_dynamic, illumination): (
        &mut ModelLit,
        u32,
        glam::Vec3,
        bool,
        modkit_core::lighting::ModelIllumination,
    ),
    cache: &mut StaticLightCache,
    (materials, slots): (
        &mut Assets<SourceMaterial>,
        &mut crate::material_slots::MaterialSlots,
    ),
    material: &Handle<SourceMaterial>,
) {
    if lit.origins.flatten().is_some_and(|o| o.relative.is_some()) {
        lit.rebase(tag, ctx.game, (materials, slots), material);
    }
    cache.record_tag(tag, lit, origin, lit_dynamic, illumination);
}

fn resolve_lighting_origin(
    ctx: &LightingContext<'_>,
    lit: &mut ModelLit,
    illumination: modkit_core::lighting::ModelIllumination,
) -> Option<glam::Vec3> {
    match lit.entity {
        Some(id) => {
            let state = ctx.game.scene.states.get(id)?;
            let (origin, rotation) = ctx
                .sim
                .physics
                .entity_pose(id)
                .unwrap_or((state.origin, state.rotation));
            let point = origin + rotation * (illumination.position * lit.scale);
            Some(lit.lighting_point(ctx.game, id, point))
        }
        None => Some(glam::Vec3::from_array(ctx.sim.eye().to_array())),
    }
}

/// The light baked for the model itself.
fn own_ambient<'a>(
    game: &'a crate::gameplay::Gameplay,
    lit: &ModelLit,
) -> Option<&'a modkit_core::world_extension::ModelAmbient> {
    lit.entity.and_then(|id| game.world.model_ambient.get(&id))
}

/// The light of the ambient volume a model with none of its own stands in.
fn room_ambient(
    game: &crate::gameplay::Gameplay,
    lit: &ModelLit,
    origin: glam::Vec3,
) -> Option<modkit_core::world_extension::ModelAmbient> {
    if lit.entity.is_none() || own_ambient(game, lit).is_some() {
        return None;
    }
    let mut volumes = game.world.ambient_volumes.iter();
    let volume = volumes.find(|volume| volume.holds(origin))?;
    volume.at(origin, |s| game.scene.lightstyles.value(s))
}

fn compute_draw_uniform(
    ctx: &LightingContext<'_>,
    lit: &mut ModelLit,
    (current, origin, cell_center_ok, lit_dynamic, same_light, holds): (
        &ModelLighting,
        glam::Vec3,
        Option<[i32; 3]>,
        bool,
        bool,
        bool,
    ),
    ambient: Option<&modkit_core::world_extension::ModelAmbient>,
    illumination: modkit_core::lighting::ModelIllumination,
    cache: &mut StaticLightCache,
) -> ModelLighting {
    if lit.entity.is_none() && same_light && lit.settled() && current.params.w == 2. {
        let mut uniform = *current;
        uniform.basis = ctx.view;
        return uniform;
    }
    let target = (!holds).then(|| {
        let mut elights = ctx.elights;
        if let Some(bake) = ambient {
            cache.scratch = LightState {
                ambient: lit.baked.unwrap_or(bake.cube),
                ..Default::default()
            };
            elights = &ctx.elights[..ctx.unbaked];
        } else if lit_dynamic {
            let light = cache.static_state(ctx.data, lit.entity, origin, cell_center_ok);
            cache.scratch = light.clone();
        } else {
            return cache.static_state(ctx.data, lit.entity, origin, cell_center_ok);
        }
        if lit_dynamic {
            for light in elights {
                ctx.data.add_dynamic(&mut cache.scratch, origin, light);
            }
        }
        &cache.scratch
    });
    lit.lamps = target.map_or(lit.lamps, |light| light.mark);
    let mut state = (lit.average(target, ctx.game.scene.time, ctx.data)).unwrap_or_default();
    if ambient.is_none() && illumination.ambient_boost() {
        ctx.data.boost(&mut state, origin);
    }
    let mut uniform = ModelLighting::from_state(&state, lit.half_lambert);
    if let Some(bake) = ambient {
        uniform.apply_bake(bake);
    }
    uniform.basis = lit.lighting_basis(ctx.game).unwrap_or(uniform.basis);
    if lit.entity.is_none() {
        uniform.basis = ctx.view;
        uniform.params.w = 2.;
    }
    uniform
}

type EnvmapState = (Option<(usize, Handle<Image>)>, Handle<Image>, f32);

fn apply_material_lighting_updates(
    lit: &mut ModelLit,
    material: &Handle<SourceMaterial>,
    materials: &mut Assets<SourceMaterial>,
    (beam_changed, beam): (bool, crate::flashlight::ViewmodelLight),
    (env_update, existing_envmap, existing_envmap_w): EnvmapState,
) {
    let env_update = env_update.filter(|&(index, ref cube)| {
        lit.cubemap = Some(index);
        existing_envmap != *cube || existing_envmap_w != 1.
    });
    if !beam_changed && env_update.is_none() {
        return;
    }
    // Only borrow mutably when fields change so unchanged materials emit no AssetEvent::Modified.
    if let Some(mut mat) = materials.get_mut(material) {
        if beam_changed {
            mat.viewmodel_flashlight = beam;
        }
        if let Some((_, cube)) = env_update {
            mat.envmap = cube;
            mat.envmap_tint.w = 1.;
        }
    }
}

pub(super) fn detach_tagged_material(
    commands: &mut bevy::prelude::Commands,
    materials: &mut Assets<SourceMaterial>,
    draw: Entity,
    mat: &Handle<SourceMaterial>,
    tag: Option<&MeshTag>,
) -> Handle<SourceMaterial> {
    if tag.is_some_and(|t| t.value > 0)
        && materials.get(mat).is_some_and(|m| m.dynamic.w < 0.5)
        && let Some(copy) = super::copy_asset(materials, mat)
    {
        if let Some(mut cloned) = materials.get_mut(&copy) {
            cloned.dynamic.w = 1.;
        }
        commands.entity(draw).insert(MeshMaterial3d(copy.clone()));
        copy
    } else {
        mat.clone()
    }
}

type TaggedLitDraws<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static ModelLit,
        &'static MeshMaterial3d<SourceMaterial>,
        Option<&'static MeshTag>,
    ),
>;

/// C_ClientRagdoll::FadeOut: a retired ragdoll's model blends out (kRenderTransAlpha).
pub fn present_ragdoll_fades(
    mut commands: bevy::prelude::Commands,
    game: Res<crate::gameplay::Gameplay>,
    draws: TaggedLitDraws,
    mut materials: ResMut<Assets<SourceMaterial>>,
) {
    if game.ragdolls.fading() == 0 {
        return;
    }
    for (draw, lit, MeshMaterial3d(mat), tag) in &draws {
        let Some(alpha) = lit.entity.and_then(|id| game.ragdolls.fade_alpha(id)) else {
            continue;
        };
        if !materials.get(mat).is_some_and(|m| m.tint.w != alpha) {
            continue;
        }
        let target = detach_tagged_material(&mut commands, &mut materials, draw, mat, tag);
        if let Some(mut m) = materials.get_mut(&target) {
            m.tint.w = alpha;
            m.alpha = bevy::prelude::AlphaMode::Blend;
        }
    }
}

/// SetRenderColor at runtime (Scene::render_colors, e.g. a burning zombie's Scorch): the
/// entity's model materials take the color in place of their keyvalue modulation; its
/// client ragdoll keeps the entity id and so the color (C_ClientRagdoll copies it).
pub fn present_render_colors(
    mut commands: bevy::prelude::Commands,
    game: Res<crate::gameplay::Gameplay>,
    draws: TaggedLitDraws,
    mut materials: ResMut<Assets<SourceMaterial>>,
    mut base: bevy::ecs::system::Local<
        std::collections::HashMap<bevy::asset::AssetId<SourceMaterial>, bevy::math::Vec4>,
    >,
) {
    if game.scene.render_colors.is_empty() {
        return;
    }
    for (draw, lit, MeshMaterial3d(mat), tag) in &draws {
        let Some(id) = lit.entity else { continue };
        let (Some(color), Some(m)) = (game.scene.render_colors.get(&id), materials.get(mat)) else {
            continue;
        };
        let original = *base.entry(mat.id()).or_insert(m.tint);
        // The runtime color replaces the keyvalue color the material was built with.
        let keyvalue = super::entity_modulation(&game.world, id)
            .truncate()
            .max(Vec3::splat(1e-3));
        let rgb = Vec3::from_array(color.map(|c| f32::from(c) / 255.));
        let tint = (original.truncate() / keyvalue * rgb).extend(m.tint.w);
        if m.tint == tint {
            continue;
        }
        let target = detach_tagged_material(&mut commands, &mut materials, draw, mat, tag);
        base.entry(target.id()).or_insert(original);
        if let Some(mut m) = materials.get_mut(&target) {
            m.tint = tint;
        }
    }
}
/// The fixed +X viewmodel draw space mapped onto the player's world view.
fn viewmodel_basis(origin: Vec3, yaw: f32, pitch: f32) -> Mat4 {
    Transform::from_translation(source_to_bevy(origin))
        .looking_to(source_to_bevy(crate::source_direction(yaw, pitch)), Vec3::Y)
        .to_matrix()
        * Transform::IDENTITY
            .looking_to(Vec3::X, Vec3::Y)
            .to_matrix()
            .inverse()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weapon_draw_positions_and_normals_follow_the_world_view_without_framing_warp() {
        for (origin, yaw, pitch) in [
            (Vec3::ZERO, 0., 0.),
            (Vec3::new(-4040., -2460., 136.), 1.2, -0.3),
        ] {
            let basis = viewmodel_basis(origin, yaw, pitch);
            let forward = source_to_bevy(crate::source_direction(yaw, pitch));
            let point = basis.transform_point3(Vec3::X * 30.);
            assert!(point.distance(source_to_bevy(origin) + forward * 30.) < 0.001);
            let normal = basis.transform_vector3(Vec3::NEG_X);
            assert!(normal.distance(-forward) < 1e-5);
            assert!((normal.length() - 1.).abs() < 1e-5);
        }
    }

    #[test]
    fn stationary_lighting_and_viewmodel_emit_no_modified_material_events_on_repeat_frames() {
        use bevy::{
            app::{App, TaskPoolPlugin, Update},
            asset::{AssetApp, AssetEvent, AssetPlugin},
            ecs::message::{MessageCursor, Messages},
        };
        use std::sync::Arc;

        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
            .init_asset::<SourceMaterial>()
            .init_resource::<crate::material_slots::MaterialSlots>()
            .add_systems(Update, present_lighting);

        let mut lighting = modkit_core::lighting::LightingData::default();
        lighting.ambient.push(modkit_core::lighting::AmbientSample {
            cube: [glam::Vec3::splat(0.25); 6],
            position: [128, 128, 128],
        });
        let world = modkit_core::World {
            entities: vec![modkit_core::Entity {
                properties: vec![
                    ("classname".into(), "prop_dynamic".into()),
                    ("origin".into(), "10 20 0".into()),
                ],
            }],
            lighting: Some(Arc::new(lighting)),
            ..Default::default()
        };
        let sim =
            crate::simulation::Simulation::new(&world, glam::Vec3::Z * 64., 0., 0., false, vec![]);
        let game = crate::gameplay::Gameplay::synthetic(world);
        let vm_handle = app
            .world_mut()
            .resource_mut::<Assets<SourceMaterial>>()
            .add(crate::material_slots::test_material());
        let world_handle = app
            .world_mut()
            .resource_mut::<Assets<SourceMaterial>>()
            .add(crate::material_slots::test_material());

        app.insert_resource(game)
            .insert_resource(sim)
            .init_resource::<crate::flashlight::HostFlashlight>();
        app.world_mut().spawn((
            ModelLit::new(None, "vm".into(), 1., false),
            MeshMaterial3d(vm_handle.clone()),
            InheritedVisibility::VISIBLE,
        ));
        app.world_mut().spawn((
            ModelLit::new(Some(0), "prop".into(), 1., false),
            MeshMaterial3d(world_handle),
            InheritedVisibility::VISIBLE,
        ));

        let mut cursor = MessageCursor::<AssetEvent<SourceMaterial>>::default();
        let drain_modified = |app: &App, cursor: &mut MessageCursor<AssetEvent<SourceMaterial>>| {
            let messages = app
                .world()
                .resource::<Messages<AssetEvent<SourceMaterial>>>();
            cursor
                .read(messages)
                .filter_map(|event| match event {
                    AssetEvent::Modified { id } => Some(*id),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };

        // Frame 0: both materials receive their initial lighting uniform.
        app.update();
        assert_eq!(drain_modified(&app, &mut cursor).len(), 2);

        // Repeat frame with stationary player/camera/world emits no Modified events.
        app.update();
        assert!(drain_modified(&app, &mut cursor).is_empty());

        // Rotating the view updates only the viewmodel basis, leaving the world model untouched.
        let game_world = app
            .world()
            .resource::<crate::gameplay::Gameplay>()
            .world
            .clone();
        let turned = crate::simulation::Simulation::new(
            &game_world,
            glam::Vec3::Z * 64.,
            1.0,
            0.,
            false,
            vec![],
        );
        app.insert_resource(turned);
        app.update();
        assert_eq!(drain_modified(&app, &mut cursor), vec![vm_handle.id()]);

        // Next stationary frame after turning emits no Modified events again.
        app.update();
        assert!(drain_modified(&app, &mut cursor).is_empty());
    }

    #[test]
    fn static_light_cache_restores_static_lighting_and_dedups_shared_tags() {
        use bevy::{
            app::{App, TaskPoolPlugin, Update},
            asset::{AssetApp, AssetPlugin},
        };
        use std::sync::Arc;

        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
            .init_asset::<SourceMaterial>()
            .init_resource::<crate::material_slots::MaterialSlots>()
            .add_systems(Update, present_lighting);

        let lighting = modkit_core::lighting::LightingData {
            root: -1,
            leaves: vec![modkit_core::lighting::LightLeaf {
                contents: 0,
                flags: 0,
                mins: glam::Vec3::splat(-100.),
                maxs: glam::Vec3::splat(100.),
                ambient_count: 1,
                ambient_first: 0,
                sky_faces: Vec::new(),
                brushes: Vec::new(),
            }],
            ambient: vec![modkit_core::lighting::AmbientSample {
                cube: [glam::Vec3::splat(0.2); 6],
                position: [128, 128, 128],
            }],
            dynamic_minlight: 1.,
            ..Default::default()
        };
        let world = modkit_core::World {
            entities: vec![
                modkit_core::Entity {
                    properties: vec![
                        ("classname".into(), "prop_dynamic".into()),
                        ("origin".into(), "10 20 0".into()),
                    ],
                },
                modkit_core::Entity {
                    properties: vec![
                        ("classname".into(), "light_dynamic".into()),
                        ("origin".into(), "10 20 20".into()),
                        ("brightness".into(), "4".into()),
                        ("distance".into(), "200".into()),
                        ("_light".into(), "255 128 64 200".into()),
                    ],
                },
            ],
            lighting: Some(Arc::new(lighting)),
            ..Default::default()
        };
        let sim =
            crate::simulation::Simulation::new(&world, glam::Vec3::Z * 64., 0., 0., false, vec![]);
        let game = crate::gameplay::Gameplay::synthetic(world);
        let shared_mat = app
            .world_mut()
            .resource_mut::<Assets<SourceMaterial>>()
            .add(crate::material_slots::test_material());

        let draw_a = app
            .world_mut()
            .spawn((
                ModelLit::new(Some(0), "prop".into(), 1., false),
                MeshMaterial3d(shared_mat.clone()),
                InheritedVisibility::VISIBLE,
            ))
            .id();
        let draw_b = app
            .world_mut()
            .spawn((
                ModelLit::new(Some(0), "prop".into(), 1., false),
                MeshMaterial3d(shared_mat.clone()),
                InheritedVisibility::VISIBLE,
            ))
            .id();
        let tag = {
            let mut slots = app
                .world_mut()
                .resource_mut::<crate::material_slots::MaterialSlots>();
            let ta = slots.assign_draw_tag(draw_a, (Some(0), false)).unwrap();
            let tb = slots.assign_draw_tag(draw_b, (Some(0), false)).unwrap();
            assert_eq!(ta, tb);
            ta
        };
        app.world_mut().entity_mut(draw_a).insert(MeshTag::new(tag));
        app.world_mut().entity_mut(draw_b).insert(MeshTag::new(tag));

        app.insert_resource(game)
            .insert_resource(sim)
            .init_resource::<crate::flashlight::HostFlashlight>();

        // Frame 0: active light_dynamic illuminates both tagged draws via the shared tag.
        app.update();
        let dynamic_slot = {
            let mats = app.world().resource::<Assets<SourceMaterial>>();
            let slots = app
                .world()
                .resource::<crate::material_slots::MaterialSlots>();
            slots.draw_lighting(tag, mats.get(&shared_mat).unwrap(), shared_mat.id())
        };
        let static_expected = {
            let data = app
                .world()
                .resource::<crate::gameplay::Gameplay>()
                .world
                .lighting
                .as_ref()
                .unwrap();
            ModelLighting::from_state(&data.state_at(glam::Vec3::new(10., 20., 0.)), false)
        };
        assert_ne!(dynamic_slot, static_expected);

        // Extinguish dynamic light and let r_lightinterp fade it out and settle back to baseline.
        {
            let scene = &mut app
                .world_mut()
                .resource_mut::<crate::gameplay::Gameplay>()
                .scene;
            scene.states[1].killed = true;
            scene.time += 2.;
        }
        app.update();
        app.world_mut()
            .resource_mut::<crate::gameplay::Gameplay>()
            .scene
            .time += 0.1;
        app.update();
        let restored_slot = {
            let mats = app.world().resource::<Assets<SourceMaterial>>();
            let slots = app
                .world()
                .resource::<crate::material_slots::MaterialSlots>();
            slots.draw_lighting(tag, mats.get(&shared_mat).unwrap(), shared_mat.id())
        };
        assert_eq!(restored_slot, static_expected);
        assert!(!app.world().get::<ModelLit>(draw_b).unwrap().dynamic);
        assert_eq!(
            app.world().get::<ModelLit>(draw_b).unwrap().last,
            Some((glam::Vec3::new(10., 20., 0.), false))
        );
    }

    #[test]
    fn a_switched_lamp_lights_the_models_in_its_reach_anew() {
        use bevy::{
            app::{App, TaskPoolPlugin, Update},
            asset::{AssetApp, AssetPlugin},
        };
        use modkit_core::lighting::{EmitType, WorldLight};

        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
            .init_asset::<SourceMaterial>()
            .init_resource::<crate::material_slots::MaterialSlots>()
            .init_resource::<crate::flashlight::HostFlashlight>()
            .add_systems(Update, present_lighting);
        let data = Arc::new(LightingData {
            lights: vec![WorldLight {
                origin: glam::Vec3::new(10., 20., 60.),
                intensity: glam::Vec3::splat(4000.),
                normal: glam::Vec3::ZERO,
                kind: EmitType::Point,
                style: 33,
                stopdot: 0.,
                stopdot2: 0.,
                exponent: 0.,
                radius: 500.,
                attenuation: [0., 0., 1.],
                flags: 0,
            }],
            ..Default::default()
        });
        let prop = |origin: &str| modkit_core::Entity {
            properties: vec![
                ("classname".into(), "prop_dynamic".into()),
                ("origin".into(), origin.into()),
            ],
        };
        let world = modkit_core::World {
            entities: vec![prop("10 20 0"), prop("5000 20 0")],
            lighting: Some(data.clone()),
            ..Default::default()
        };
        let eye = glam::Vec3::Z * 64.;
        app.insert_resource(crate::simulation::Simulation::new(
            &world,
            eye,
            0.,
            0.,
            false,
            vec![],
        ))
        .insert_resource(crate::gameplay::Gameplay::synthetic(world));
        let mut draw = |entity: usize| {
            let material = app
                .world_mut()
                .resource_mut::<Assets<SourceMaterial>>()
                .add(crate::material_slots::test_material());
            let lit = ModelLit::new(Some(entity), "prop".into(), 1., false);
            let bundle = (
                lit,
                MeshMaterial3d(material.clone()),
                InheritedVisibility::VISIBLE,
            );
            (app.world_mut().spawn(bundle).id(), material)
        };
        let draws = [draw(0), draw(1)];
        let mut lit_with = |style: f32| {
            let mut values = [1.; 64];
            values[33] = style;
            data.styles.set(&values);
            // Long enough for a lamp to come up (`LightAverage`).
            let mut game = app.world_mut().resource_mut::<crate::gameplay::Gameplay>();
            game.scene.time += 60.;
            app.update();
            let materials = app.world().resource::<Assets<SourceMaterial>>();
            let slots = app
                .world()
                .resource::<crate::material_slots::MaterialSlots>();
            [0, 1].map(|i| {
                let material = &draws[i].1;
                let lighting =
                    slots.draw_lighting(0, materials.get(material).unwrap(), material.id());
                lighting.color[0].x
            })
        };
        let shown = [1., 0.5, 0., 1.].map(&mut lit_with);
        assert_eq!(shown, [[4000., 0.], [2000., 0.], [0., 0.], [4000., 0.]]);
        let lamps = |i: usize| app.world().get::<ModelLit>(draws[i].0).unwrap().lamps;
        assert_ne!(lamps(0), StyleMark::default());
        assert_eq!(lamps(1), StyleMark::default(), "never lit again");
    }

    #[test]
    fn moving_or_lighting_origin_change_invalidates_static_light_cache() {
        use bevy::{
            app::{App, TaskPoolPlugin, Update},
            asset::{AssetApp, AssetPlugin},
        };
        use std::sync::Arc;

        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
            .init_asset::<SourceMaterial>()
            .init_resource::<crate::material_slots::MaterialSlots>()
            .add_systems(Update, present_lighting);

        let mut lighting = modkit_core::lighting::LightingData {
            root: 0,
            nodes: vec![modkit_core::lighting::LightNode {
                normal: glam::Vec3::X,
                distance: 0.,
                children: [-1, -2],
            }],
            leaves: vec![
                modkit_core::lighting::LightLeaf {
                    contents: 0,
                    flags: 0,
                    mins: glam::Vec3::splat(0.),
                    maxs: glam::Vec3::splat(200.),
                    ambient_count: 1,
                    ambient_first: 0,
                    sky_faces: Vec::new(),
                    brushes: Vec::new(),
                },
                modkit_core::lighting::LightLeaf {
                    contents: 0,
                    flags: 0,
                    mins: glam::Vec3::splat(-200.),
                    maxs: glam::Vec3::splat(0.),
                    ambient_count: 1,
                    ambient_first: 1,
                    sky_faces: Vec::new(),
                    brushes: Vec::new(),
                },
            ],
            ambient: vec![
                modkit_core::lighting::AmbientSample {
                    cube: [glam::Vec3::splat(0.8); 6],
                    position: [128, 128, 128],
                },
                modkit_core::lighting::AmbientSample {
                    cube: [glam::Vec3::splat(0.1); 6],
                    position: [128, 128, 128],
                },
            ],
            lights: Vec::new(),
            dynamic_minlight: 1.,
            brushes: Vec::new(),
            ..Default::default()
        };
        lighting.build_index();

        let world = modkit_core::World {
            entities: vec![modkit_core::Entity {
                properties: vec![
                    ("classname".into(), "prop_dynamic".into()),
                    ("origin".into(), "50 0 0".into()),
                ],
            }],
            lighting: Some(Arc::new(lighting)),
            ..Default::default()
        };
        let sim =
            crate::simulation::Simulation::new(&world, glam::Vec3::Z * 64., 0., 0., false, vec![]);
        let game = crate::gameplay::Gameplay::synthetic(world);
        let mat = app
            .world_mut()
            .resource_mut::<Assets<SourceMaterial>>()
            .add(crate::material_slots::test_material());
        let draw = app
            .world_mut()
            .spawn((
                ModelLit::new(Some(0), "prop".into(), 1., false),
                MeshMaterial3d(mat.clone()),
                InheritedVisibility::VISIBLE,
            ))
            .id();
        let tag = app
            .world_mut()
            .resource_mut::<crate::material_slots::MaterialSlots>()
            .assign_draw_tag(draw, (Some(0), false))
            .unwrap();
        app.world_mut().entity_mut(draw).insert(MeshTag::new(tag));
        app.insert_resource(game)
            .insert_resource(sim)
            .init_resource::<crate::flashlight::HostFlashlight>();

        app.update();
        let bright = {
            let mats = app.world().resource::<Assets<SourceMaterial>>();
            let slots = app
                .world()
                .resource::<crate::material_slots::MaterialSlots>();
            slots.draw_lighting(tag, mats.get(&mat).unwrap(), mat.id())
        };

        // Move across the leaf plane x = 0 into the dimmer leaf (-50, 0, 0).
        {
            let scene = &mut app
                .world_mut()
                .resource_mut::<crate::gameplay::Gameplay>()
                .scene;
            scene.states[0].origin = glam::Vec3::new(-50., 0., 0.);
            scene.time += 0.2;
        }
        app.update();
        let dim = {
            let mats = app.world().resource::<Assets<SourceMaterial>>();
            let slots = app
                .world()
                .resource::<crate::material_slots::MaterialSlots>();
            slots.draw_lighting(tag, mats.get(&mat).unwrap(), mat.id())
        };
        assert_ne!(bright, dim);
    }

    #[test]
    fn entities_in_same_light_cache_cell_share_cached_lighting_unless_separated_by_wall() {
        use bevy::{
            app::{App, TaskPoolPlugin, Update},
            asset::{AssetApp, AssetPlugin},
        };
        use std::sync::Arc;

        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
            .init_asset::<SourceMaterial>()
            .init_resource::<crate::material_slots::MaterialSlots>()
            .add_systems(Update, present_lighting);

        // Leaf divider at x = 10: x >= 10 is open leaf 0 (bright + point light),
        // x < 10 is solid leaf 1 (dark, blocks trace to cell center (16, 16, 64)).
        let mut lighting = modkit_core::lighting::LightingData {
            root: 0,
            nodes: vec![modkit_core::lighting::LightNode {
                normal: glam::Vec3::X,
                distance: 10.,
                children: [-1, -2],
            }],
            leaves: vec![
                modkit_core::lighting::LightLeaf {
                    contents: 0,
                    flags: 0,
                    mins: glam::Vec3::new(10., 0., 0.),
                    maxs: glam::Vec3::new(100., 100., 128.),
                    ambient_count: 1,
                    ambient_first: 0,
                    sky_faces: Vec::new(),
                    brushes: Vec::new(),
                },
                modkit_core::lighting::LightLeaf {
                    contents: modkit_core::lighting::MASK_OPAQUE,
                    flags: 0,
                    mins: glam::Vec3::new(-100., 0., 0.),
                    maxs: glam::Vec3::new(10., 100., 128.),
                    ambient_count: 1,
                    ambient_first: 1,
                    sky_faces: Vec::new(),
                    brushes: Vec::new(),
                },
            ],
            ambient: vec![
                modkit_core::lighting::AmbientSample {
                    cube: [glam::Vec3::splat(0.75); 6],
                    position: [128, 128, 128],
                },
                modkit_core::lighting::AmbientSample {
                    cube: [glam::Vec3::splat(0.05); 6],
                    position: [128, 128, 128],
                },
            ],
            lights: vec![modkit_core::lighting::WorldLight {
                origin: glam::Vec3::new(50., 0., 64.),
                intensity: glam::Vec3::splat(1000.),
                normal: glam::Vec3::ZERO,
                kind: modkit_core::lighting::EmitType::Point,
                style: 0,
                stopdot: 0.,
                stopdot2: 0.,
                exponent: 0.,
                radius: 0.,
                attenuation: [0., 0., 1.],
                flags: 0,
            }],
            dynamic_minlight: 1.,
            brushes: Vec::new(),
            ..Default::default()
        };
        lighting.build_index();

        let world = modkit_core::World {
            entities: vec![
                modkit_core::Entity {
                    properties: vec![
                        ("classname".into(), "prop_dynamic".into()),
                        ("origin".into(), "12 5 40".into()),
                    ],
                },
                modkit_core::Entity {
                    properties: vec![
                        ("classname".into(), "prop_dynamic".into()),
                        ("origin".into(), "25 25 40".into()),
                    ],
                },
                modkit_core::Entity {
                    properties: vec![
                        ("classname".into(), "prop_dynamic".into()),
                        ("origin".into(), "5 5 40".into()),
                    ],
                },
            ],
            lighting: Some(Arc::new(lighting)),
            ..Default::default()
        };
        let sim =
            crate::simulation::Simulation::new(&world, glam::Vec3::Z * 64., 0., 0., false, vec![]);
        let game = crate::gameplay::Gameplay::synthetic(world);
        let mut mats_res = app.world_mut().resource_mut::<Assets<SourceMaterial>>();
        let mat_a = mats_res.add(crate::material_slots::test_material());
        let mat_b = mats_res.add(crate::material_slots::test_material());
        let mat_c = mats_res.add(crate::material_slots::test_material());

        let spawn =
            |world: &mut bevy::ecs::world::World, id: usize, mat: Handle<SourceMaterial>| {
                let e = world
                    .spawn((
                        ModelLit::new(Some(id), "prop".into(), 1., false),
                        MeshMaterial3d(mat),
                        InheritedVisibility::VISIBLE,
                    ))
                    .id();
                let tag = world
                    .resource_mut::<crate::material_slots::MaterialSlots>()
                    .assign_draw_tag(e, (Some(id), false))
                    .unwrap();
                world.entity_mut(e).insert(MeshTag::new(tag));
                tag
            };
        let tag_a = spawn(app.world_mut(), 0, mat_a.clone());
        let tag_b = spawn(app.world_mut(), 1, mat_b.clone());
        let tag_c = spawn(app.world_mut(), 2, mat_c.clone());

        app.insert_resource(game)
            .insert_resource(sim)
            .init_resource::<crate::flashlight::HostFlashlight>();
        app.update();

        let expected_cell = {
            let data = app
                .world()
                .resource::<crate::gameplay::Gameplay>()
                .world
                .lighting
                .as_ref()
                .unwrap();
            ModelLighting::from_state(&data.state_at(glam::Vec3::new(16., 16., 64.)), false)
        };
        let mats = app.world().resource::<Assets<SourceMaterial>>();
        let slots = app
            .world()
            .resource::<crate::material_slots::MaterialSlots>();
        let lit_a = slots.draw_lighting(tag_a, mats.get(&mat_a).unwrap(), mat_a.id());
        let lit_b = slots.draw_lighting(tag_b, mats.get(&mat_b).unwrap(), mat_b.id());
        let lit_c = slots.draw_lighting(tag_c, mats.get(&mat_c).unwrap(), mat_c.id());

        assert_eq!(lit_a, expected_cell);
        assert_eq!(lit_b, expected_cell);
        assert_ne!(lit_c, expected_cell);
    }

    #[test]
    fn four_unit_cache_invalidates_across_leaf_boundary_and_when_motion_stops() {
        use modkit_core::lighting::*;
        let leaf = |mins: glam::Vec3, maxs: glam::Vec3, ambient_first: u16| LightLeaf {
            contents: 0,
            flags: 0,
            mins,
            maxs,
            ambient_count: 1,
            ambient_first,
            sky_faces: Vec::new(),
            brushes: Vec::new(),
        };
        let mut data = LightingData {
            root: 0,
            nodes: vec![LightNode {
                normal: glam::Vec3::X,
                distance: 0.,
                children: [-2, -1],
            }],
            leaves: vec![
                leaf(
                    glam::Vec3::new(-256., -256., -256.),
                    glam::Vec3::new(0., 256., 256.),
                    0,
                ),
                leaf(
                    glam::Vec3::new(0., -256., -256.),
                    glam::Vec3::new(256., 256., 256.),
                    1,
                ),
            ],
            ambient: vec![
                AmbientSample {
                    cube: [glam::Vec3::splat(0.1); 6],
                    position: [128, 128, 128],
                },
                AmbientSample {
                    cube: [glam::Vec3::splat(0.9); 6],
                    position: [128, 128, 128],
                },
            ],
            lights: Vec::new(),
            dynamic_minlight: 1.,
            brushes: Vec::new(),
            ..Default::default()
        };
        data.build_index();

        // Crossing the BSP leaf boundary at x = 0 within 4 units invalidates both StaticLightCache
        // and moved_within_4.
        let mut cache = StaticLightCache::default();
        let before = glam::Vec3::new(-1.5, 0., 16.);
        let after = glam::Vec3::new(1.5, 0., 16.);
        for (at, light) in [(before, 0.1), (after, 0.9)] {
            let state = cache.entry_state(&data, Some(0), at);
            assert!((state.ambient[0].x - light).abs() < 1e-5);
        }

        let mut lit = ModelLit::new(Some(0), "door".into(), 1., false);
        lit.last = Some((before, false));
        lit.last_seen = Some(glam::Vec3::new(-3., 0., 16.));
        assert!(!moved_within_4(&data, &mut lit, after));

        // Staying in the same leaf while moving skips within 4 units; once motion stops at rest
        // away from lit.last, moved_within_4 invalidates once so lit.last catches up to resting.
        let moved = glam::Vec3::new(2.5, 0., 16.);
        lit.last = Some((after, false));
        lit.last_seen = Some(after);
        assert!(moved_within_4(&data, &mut lit, moved));
        assert!(!moved_within_4(&data, &mut lit, moved));
        lit.last = Some((moved, false));
        assert!(moved_within_4(&data, &mut lit, moved));
    }

    #[test]
    fn skipped_draw_records_cached_origin_in_frame_tags() {
        use bevy::{
            app::{App, TaskPoolPlugin, Update},
            asset::{AssetApp, AssetPlugin},
        };

        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
            .init_asset::<SourceMaterial>()
            .init_asset::<Image>()
            .init_resource::<crate::material_slots::MaterialSlots>()
            .add_systems(Update, present_lighting);

        let mut data = modkit_core::lighting::LightingData {
            root: -1,
            nodes: Vec::new(),
            leaves: vec![modkit_core::lighting::LightLeaf {
                contents: 0,
                flags: 0,
                mins: glam::Vec3::splat(-256.),
                maxs: glam::Vec3::splat(256.),
                ambient_count: 1,
                ambient_first: 0,
                sky_faces: Vec::new(),
                brushes: Vec::new(),
            }],
            ambient: vec![modkit_core::lighting::AmbientSample {
                cube: [glam::Vec3::splat(0.5); 6],
                position: [128, 128, 128],
            }],
            lights: Vec::new(),
            dynamic_minlight: 1.,
            brushes: Vec::new(),
            ..Default::default()
        };
        data.build_index();
        let world = modkit_core::World {
            entities: vec![modkit_core::Entity {
                properties: vec![
                    ("classname".into(), "prop_door_rotating".into()),
                    ("origin".into(), "1 0 16".into()),
                ],
            }],
            lighting: Some(Arc::new(data)),
            ..Default::default()
        };
        let sim =
            crate::simulation::Simulation::new(&world, glam::Vec3::Z * 64., 0., 0., false, vec![]);
        let game = crate::gameplay::Gameplay::synthetic(world);
        let mut mats_res = app.world_mut().resource_mut::<Assets<SourceMaterial>>();
        let mat_a = mats_res.add(crate::material_slots::test_material());
        let mat_b = mats_res.add(crate::material_slots::test_material());

        let mut tags = Vec::new();
        let mut entities = Vec::new();
        for mat in [mat_a, mat_b] {
            let mut lit = ModelLit::new(Some(0), "door".into(), 1., false);
            lit.last = Some((glam::Vec3::new(0., 0., 16.), false));
            lit.last_seen = Some(glam::Vec3::new(-1., 0., 16.));
            let e = app
                .world_mut()
                .spawn((lit, MeshMaterial3d(mat), InheritedVisibility::VISIBLE))
                .id();
            let tag = app
                .world_mut()
                .resource_mut::<crate::material_slots::MaterialSlots>()
                .assign_draw_tag(e, (Some(0), false))
                .unwrap();
            app.world_mut().entity_mut(e).insert(MeshTag::new(tag));
            tags.push(tag);
            entities.push(e);
        }

        app.insert_resource(game)
            .insert_resource(sim)
            .init_resource::<crate::flashlight::HostFlashlight>();
        app.update();

        // Slot 0 skipped with lit.last = (0, 0, 16) even though current origin was (1, 0, 16).
        // Slot 1 copied the frame tag, so both entities retain the cached lit.last (0, 0, 16).
        for e in entities {
            assert_eq!(
                app.world().get::<ModelLit>(e).unwrap().last,
                Some((glam::Vec3::new(0., 0., 16.), false))
            );
        }
    }

    #[test]
    #[ignore = "requires owned Half-Life 2 installation"]
    fn owned_canals_item_suit_draw_gets_dark_lighting() {
        use bevy::{
            app::{App, TaskPoolPlugin, Update},
            asset::{AssetApp, AssetPlugin},
            prelude::*,
        };
        use source_assets::{bsp::Bsp, install, vpk::Vfs};

        let install = install::discover().unwrap();
        let vfs = Vfs::mount_game(&install, "hl2").unwrap();
        let map = vfs.read("maps/d1_canals_01.bsp").unwrap().unwrap();
        let bsp = Bsp::parse(&map).unwrap();
        let mut world = bsp.world("d1_canals_01").unwrap();
        let report = source_assets::models::append_models_lod(&mut world, &vfs, 0);
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        let id = world
            .entities
            .iter()
            .position(|e| e.class() == "item_suit")
            .expect("canals_01 has an item_suit");
        let instance = world
            .model_instances
            .iter()
            .find(|i| i.entity == Some(id))
            .expect("suit model instance")
            .clone();
        let sim = crate::simulation::Simulation::new(
            &world,
            glam::Vec3::new(1050., -8382., 170.),
            117.,
            -45.,
            false,
            vec![],
        );
        let game = crate::gameplay::Gameplay::synthetic(world);

        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
            .init_asset::<SourceMaterial>()
            .init_resource::<crate::material_slots::MaterialSlots>()
            .add_systems(Update, present_lighting);

        let mut mat = crate::material_slots::test_material();
        mat.lighting = crate::rendering::ModelLighting::fallback(false);
        let handle = app
            .world_mut()
            .resource_mut::<Assets<SourceMaterial>>()
            .add(mat);
        app.world_mut().spawn((
            ModelLit::new(Some(id), instance.asset_key(), instance.scale, false),
            MeshMaterial3d(handle.clone()),
            InheritedVisibility::VISIBLE,
        ));

        app.insert_resource(game)
            .insert_resource(sim)
            .init_resource::<crate::flashlight::HostFlashlight>();
        app.update();
        app.update();

        let slots = app
            .world()
            .resource::<crate::material_slots::MaterialSlots>();
        let mats = app.world().resource::<Assets<SourceMaterial>>();
        let lighting = slots.draw_lighting(0, mats.get(&handle).unwrap(), handle.id());
        let amb = lighting.ambient.iter().map(|c| c.x).sum::<f32>() / 6.;
        assert!(
            amb < 0.05,
            "suit in the dark corridor must stay dark, got {amb}"
        );
    }
}
