//! The effect entities that maps place and their logic fires (Source SDK server/effects.cpp,
//! server/func_dust.cpp, server/hl2/ar2_explosion.cpp, server/hl2/weapon_flaregun.cpp and their
//! client effects). One-shot bursts go to the particles of the explosions as [`Effect`]s; what
//! burns on keeps its state here and gives the host its sprites with [`MapEffects::quads`].
use crate::entities::{number, Scene};
use crate::projectile_visuals::Quad;
use crate::projectiles::{DustMaterial, Effect, EffectKind};
use glam::Vec3;
use modkit_core::{Entity, World};

pub mod energy_cores;
pub mod flare;
pub mod path_effects;
pub mod rotor_shooter;
pub mod scripted_effects;
pub mod smoke_volume;

/// Sprite materials these effects draw with, beside the explosions'.
pub const MATERIALS: &[&str] = &[
    "effects/redflare",
    "effects/yellowflare_noz",
    "effects/muzzleflash1",
    "effects/muzzleflash2",
    "effects/muzzleflash3",
    "effects/muzzleflash4",
    "effects/combinemuzzle2",
    "effects/combinemuzzle2_dark",
    "effects/strider_muzzle",
];

#[derive(Clone, Debug, Default)]
pub struct MapEffects {
    pub flares: flare::Flares,
    pub rotor_shooters: rotor_shooter::RotorShooters,
    pub smoke: smoke_volume::Controls,
    pub paths: path_effects::PathEffects,
    pub cores: energy_cores::EnergyCores,
    seed: u64,
}

/// The effects' own random numbers: a uniform 0..1.
pub(crate) fn unit(seed: &mut u64) -> f32 {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    (*seed >> 40) as f32 / (1u64 << 24) as f32
}

/// A uniform number between two bounds.
pub(crate) fn between(seed: &mut u64, low: f32, high: f32) -> f32 {
    low + (high - low) * unit(seed)
}

/// A corner of what is drawn as one mesh, four to a quad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub position: Vec3,
    pub uv: [f32; 2],
    pub color: [u8; 4],
}

/// The texture's corners on [`square`]'s.
pub(crate) const SQUARE_UV: [[f32; 2]; 4] = [[0., 1.], [0., 0.], [1., 0.], [1., 1.]];

/// A sprite facing the view, `size` from its middle to its edges, turned by `roll` radians.
pub(crate) fn square(center: Vec3, size: f32, roll: f32, view: View) -> [Vec3; 4] {
    let (sin, cos) = roll.sin_cos();
    let r = (view.right * cos + view.up * sin) * size;
    let u = (view.up * cos - view.right * sin) * size;
    [
        center - r - u,
        center - r + u,
        center + r + u,
        center + r - u,
    ]
}

/// What the sprites are drawn for: the eye, the view's axes and the time.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub eye: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub time: f64,
}

impl MapEffects {
    pub fn spawn(&mut self, world: &World, time: f64) {
        self.flares.spawn(world, time);
        self.rotor_shooters.spawn(world);
        self.smoke.spawn(world);
        self.cores.spawn(world, time);
    }

    /// This frame's sprites. `visible` is whether the world leaves the line to a point open.
    pub fn quads(
        &self,
        scene: &Scene,
        view: View,
        visible: impl Fn(Vec3) -> bool,
        out: &mut Vec<Quad>,
    ) {
        self.flares.quads(view, &visible, out);
        self.cores.beams(scene, view, out);
    }
}

/// The light at a point (WorldGetLightForPoint: linear, at most 1), here the mean of its ambient
/// cube; half light on a map without light data.
fn light_at(world: &World, point: Vec3) -> Vec3 {
    world
        .lighting
        .as_deref()
        .map_or(Vec3::splat(0.5), |lighting| {
            let cube = lighting.state_at(point).ambient;
            let light = cube.iter().copied().sum::<Vec3>() / 6.;
            light.clamp(Vec3::ZERO, Vec3::ONE)
        })
}

/// env_ar2explosion's `material`; an unknown one draws as the default.
fn dust_material(e: &Entity) -> DustMaterial {
    match e
        .get("material")
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "particle/particle_smokegrenade" => DustMaterial::SmokeGrenade,
        "effects/combinemuzzle2" => DustMaterial::CombineMuzzle,
        _ => DustMaterial::NoiseSphere,
    }
}

/// The one-shot entities' input: env_muzzleflash Fire, env_dustpuff SpawnDust and
/// env_ar2explosion Explode. `false` for any other input.
pub(crate) fn burst(scene: &mut Scene, world: &World, id: usize, class: &str, input: &str) -> bool {
    let e = &world.entities[id];
    let state = &scene.states[id];
    let (position, normal) = (state.origin, state.rotation * Vec3::X);
    let (kind, magnitude) = match (class, input) {
        ("env_muzzleflash", "fire") => (EffectKind::MapMuzzleFlash, number(e, "scale", 0.)),
        ("env_dustpuff", "spawndust") => {
            let (size, speed) = (number(e, "scale", 0.), number(e, "speed", 0.));
            dust(scene, world, (position, normal), size, speed);
            return true;
        }
        ("env_ar2explosion", "explode") => (EffectKind::Ar2Dust(dust_material(e)), 0.),
        _ => return false,
    };
    scene.impact_effects.push(Effect {
        id: 0,
        magnitude,
        kind,
        position,
        normal,
        at: scene.time,
        radius: 0.,
    });
    true
}

/// g_pEffects->Dust: puffs of this size that leave a point in this direction, at this speed.
pub(crate) fn dust(
    scene: &mut Scene,
    world: &World,
    (position, normal): (Vec3, Vec3),
    size: f32,
    speed: f32,
) {
    let light = light_at(world, position + normal * size) * 255.;
    let light = light.to_array().map(|c| c.round() as u8);
    scene.impact_effects.push(Effect {
        id: 0,
        magnitude: speed,
        kind: EffectKind::DustPuff(light),
        position,
        normal,
        at: scene.time,
        radius: size,
    });
}

impl Scene {
    /// The effect entities' thinks of this tick, at their entities' new places.
    pub(crate) fn think_map_effects(&mut self) {
        let mut effects = std::mem::take(&mut self.map_effects);
        effects.flares.think(self, &mut effects.seed);
        effects.cores.think(self, &mut effects.seed);
        self.map_effects = effects;
    }
}

#[cfg(test)]
mod tests;
