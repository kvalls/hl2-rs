//! Model ambient/local light presentation and the viewmodel's draw-to-world lighting basis.
use super::{ModelLighting, SourceMaterial};
use crate::source_to_bevy;
use bevy::{
    asset::Assets,
    camera::visibility::InheritedVisibility,
    ecs::{
        component::Component,
        system::{Query, Res, ResMut},
    },
    math::{Mat4, Vec3},
    pbr::MeshMaterial3d,
    transform::components::Transform,
};
use modkit_core::lighting::{LightAverage, LightState, LightingData};
use std::collections::BTreeMap;

/// A model lit by its own light state.
#[derive(Component)]
pub struct ModelLit {
    pub(super) entity: Option<usize>,
    pub(super) key: String,
    pub(super) scale: f32,
    pub(super) half_lambert: bool,
    last: Option<(glam::Vec3, bool)>,
    /// What it shows of the light there.
    light: Option<LightAverage>,
    /// Entity lights (muzzle elights) lit this draw last time: relight once they end.
    dynamic: bool,
    /// The cubemap sample it reflects, for a material that reflects one; usize::MAX before any.
    cubemap: Option<usize>,
    /// The light cache cell that sample was chosen in: the choice holds until it leaves the cell.
    cell: Option<[i32; 3]>,
    /// Its entity's LightingOrigin/LightingOriginHack, resolved at its first lighting.
    origins: Option<Option<hl2_simulation::lighting_origins::LightingOrigin>>,
    /// The scene's lighting_origin_changes when `origins` was resolved.
    origins_changes: u32,
}

impl ModelLit {
    pub(super) fn new(entity: Option<usize>, key: String, scale: f32, half_lambert: bool) -> Self {
        Self {
            entity,
            key,
            scale,
            half_lambert,
            last: None,
            light: None,
            dynamic: false,
            cubemap: None,
            cell: None,
            origins: None,
            origins_changes: 0,
        }
    }
    /// The light its draw shows `now`, on the way to `target` (the light at its place, if that
    /// was looked up again).
    fn average(&mut self, target: Option<&LightState>, now: f64) -> Option<LightState> {
        match (&mut self.light, target) {
            (Some(light), Some(target)) => light.follow(target),
            (None, Some(target)) => self.light = Some(LightAverage::new(target.clone(), now)),
            _ => {}
        }
        let light = self.light.as_mut()?;
        light.advance(now);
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
        game: &crate::gameplay::Gameplay,
        materials: &mut Assets<SourceMaterial>,
        handle: &bevy::asset::Handle<SourceMaterial>,
    ) {
        let Some(basis) = self.lighting_basis(game) else {
            return;
        };
        if materials
            .get(handle)
            .is_some_and(|m| m.lighting.basis != basis)
            && let Some(mut material) = materials.get_mut(handle)
        {
            material.lighting.basis = basis;
        }
    }
    /// What its shader gets of the light it shows; `view` is the viewmodel's draw space.
    fn uniform(
        &self,
        state: &LightState,
        game: &crate::gameplay::Gameplay,
        view: Mat4,
    ) -> ModelLighting {
        let mut uniform = ModelLighting::from_state(state, self.half_lambert);
        uniform.basis = self.lighting_basis(game).unwrap_or(uniform.basis);
        if self.entity.is_none() {
            uniform.basis = view;
            uniform.params.w = 2.;
        }
        uniform
    }
    /// Its material reflects the cubemap sample near it. A model loaded late has no mask for it
    /// yet, and without one a reflection is far too strong, so those do not reflect.
    pub(super) fn reflecting(mut self, reflects: bool) -> Self {
        self.cubemap = reflects.then_some(usize::MAX);
        self
    }
    /// Binds the sample a model at `origin` reflects. Only a model that moved gets here, and only
    /// a new cell chooses again, as the retail cache keeps a sample per entry: one that stands
    /// still pays nothing.
    fn reflect(
        &mut self,
        material: &mut SourceMaterial,
        origin: glam::Vec3,
        data: &LightingData,
        cubemaps: Option<&super::cubemaps::ModelCubemaps>,
    ) {
        let cell = modkit_core::lighting::cache_cell(origin);
        let moved = self.cell.replace(cell) != Some(cell);
        let Some(held) = self.cubemap.filter(|_| moved) else {
            return;
        };
        let sample = cubemaps.and_then(|cubes| cubes.pick(data.cache_point(origin)));
        if let Some((index, cube)) = sample.filter(|(index, _)| *index != held) {
            material.envmap = cube;
            material.envmap_tint.w = 1.;
            self.cubemap = Some(index);
        }
    }
}

/// Look up the light at each lit model again when its illumination origin moves
/// (retail light cache at origin + rotation * illumposition * scale), and every frame
/// while an entity light (muzzle elight) reaches it (ComputeDynamicLighting). What the model shows
/// follows it over time (`LightAverage`), and the boost is of what it shows.
pub fn present_lighting(
    game: Res<crate::gameplay::Gameplay>,
    sim: Res<crate::simulation::Simulation>,
    effects: Option<Res<crate::effects::Effects>>,
    flashlight: Res<crate::flashlight::HostFlashlight>,
    mut draws: Query<(
        &mut ModelLit,
        &MeshMaterial3d<SourceMaterial>,
        &InheritedVisibility,
    )>,
    mut materials: ResMut<Assets<SourceMaterial>>,
    (performance, cubemaps): (
        Option<Res<crate::performance::Performance>>,
        Option<Res<super::cubemaps::ModelCubemaps>>,
    ),
) {
    let _timing = crate::performance::scope(performance.as_deref(), "model lighting");
    let Some(data) = game.world.lighting.as_deref() else {
        return;
    };
    let mut elights = effects
        .as_deref()
        .map_or_else(Vec::new, |e| e.elights(data.dynamic_minlight));
    elights.extend(game.scene.dynamic_model_lights(data.dynamic_minlight));
    let mut states = BTreeMap::<Option<usize>, LightState>::new();
    let (yaw, pitch) = sim.view_angles();
    let view = viewmodel_basis(sim.view_origin(), yaw, pitch);
    let beam = crate::flashlight::ViewmodelLight::from_light(flashlight.light());
    for (mut lit, material, visible) in &mut draws {
        if !visible.get() && lit.last.is_some() {
            continue;
        }
        let illumination = game
            .world
            .illumination
            .get(&lit.key)
            .copied()
            .unwrap_or_default();
        let origin = match lit.entity {
            Some(id) => {
                let Some(state) = game.scene.states.get(id) else {
                    continue;
                };
                let (origin, rotation) = sim
                    .physics
                    .entity_pose(id)
                    .unwrap_or((state.origin, state.rotation));
                let point = origin + rotation * (illumination.position * lit.scale);
                lit.lighting_point(&game, id, point)
            }
            None => glam::Vec3::from_array(sim.eye().to_array()),
        };
        let lit_dynamic = elights
            .iter()
            .any(|l| modkit_core::lighting::dynamic_reaches(origin, l));
        let holds = lit.entity.is_some()
            && !lit_dynamic
            && !lit.dynamic
            && lit.last.is_some_and(|(last, hl)| {
                last.distance_squared(origin) < 1. && hl == lit.half_lambert
            });
        if holds && lit.light.as_ref().is_some_and(LightAverage::settled) {
            if lit.origins.flatten().is_some_and(|o| o.relative.is_some()) {
                lit.rebase(&game, &mut materials, &material.0);
            }
            continue;
        }
        lit.dynamic = lit_dynamic;
        let target = (!holds).then(|| {
            &*states.entry(lit.entity).or_insert_with(|| {
                let mut state = data.state_at(origin);
                for light in &elights {
                    data.add_dynamic(&mut state, origin, light);
                }
                state
            })
        });
        let Some(mut state) = lit.average(target, game.scene.time) else {
            continue;
        };
        if illumination.ambient_boost() {
            data.boost(&mut state, origin);
        }
        let uniform = lit.uniform(&state, &game, view);
        if let Some(mut material) = materials.get_mut(&material.0) {
            if material.lighting != uniform {
                material.lighting = uniform;
            }
            if lit.entity.is_none() && material.viewmodel_flashlight != beam {
                material.viewmodel_flashlight = beam;
            }
            lit.reflect(&mut material, origin, data, cubemaps.as_deref());
        }
        if !holds {
            lit.last = Some((origin, lit.half_lambert));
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
}
