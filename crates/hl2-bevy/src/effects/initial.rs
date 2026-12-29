//! Effects' state before anything is drawn.
use super::{EffectMaterial, Effects, ModelPart, ProjectileVisuals};
use bevy::prelude::Handle;
use std::collections::BTreeMap;

impl Effects {
    /// Nothing drawn yet: the map's sprite and decal materials and its grenade meshes.
    pub(super) fn new(
        (materials, additive): (
            BTreeMap<String, Handle<EffectMaterial>>,
            std::collections::BTreeSet<String>,
        ),
        grenade_meshes: BTreeMap<String, Vec<ModelPart>>,
        model_errors: Vec<String>,
    ) -> Self {
        Self {
            source: ProjectileVisuals::empty(),
            materials,
            additive,
            quads: Default::default(),
            sky_quads: Default::default(),
            smoke: Default::default(),
            marks: BTreeMap::new(),
            grenade_meshes,
            gib_reflections: Default::default(),
            grenades: BTreeMap::new(),
            stuck: BTreeMap::new(),
            viewmodel_quads: Default::default(),
            quad_gpu: Default::default(),
            viewmodel_draws: 0,
            rng: 0x2545_f491_4f6c_dd1d,
            viewmodel_sway: Default::default(),
            viewmodel_camera: glam::Vec3::ZERO,
            load_sparks: f64::NEG_INFINITY,
            launch_sparks: f64::NEG_INFINITY,
            shot_serial: 0,
            player_flash: f64::NEG_INFINITY,
            player_muzzle_lights: 0,
            elight_time: 0.,
            jets: Default::default(),
            splashes: Default::default(),
            model_errors,
            draws: 0,
            sun_quads: 0,
            sun_visibility: Default::default(),
            light_visibility: Default::default(),
            sprite_visibility: Default::default(),
            sun_blocked_samples: 0,
            sun_time: 0.,
            sun_depth: Default::default(),
            sky_blocked_samples: 0,
            dust_quads: 0..0,
            dust_materials: Vec::new(),
            grenade_draws: 0,
            mark_draws: 0,
            pose_mismatches: 0,
            observed_decals: 0,
            observed_grenades: 0,
            gibs: BTreeMap::new(),
            gib_state: BTreeMap::new(),
            gib_draws: 0,
            shell_tracker: Default::default(),
            shells: Vec::new(),
            shell_time: 0.,
            shell_shot_serial: 0,
            shells_ejected: 0,
            shell_draws: 0,
        }
    }
}
