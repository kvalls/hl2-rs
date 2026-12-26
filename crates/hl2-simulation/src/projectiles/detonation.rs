//! What a projectile's end does besides its blast: the grenades' view shake
//! (CBaseGrenade::Detonate, which npc_grenade_frag inherits, and CGrenadeAR2::Detonate both
//! call UTIL_ScreenShake(origin, 25, 150, 1 s, 750, SHAKE_START); env_explosion, explosive
//! props and the RPG missile do not) and a projectile leaving the world.
use super::{
    blast_blocked_fraction, Attacker, Damage, DamageTarget, Effect, EffectKind, ProjectileKind,
    Projectiles,
};
use crate::entities::Scene;
use crate::physics::Physics;
use crate::sounds::SoundRequest;
use glam::Vec3;
use modkit_core::{Entity, World};

/// The grenades' UTIL_ScreenShake: amplitude, frequency, duration (s) and radius
/// (GetShakeAmplitude 25, GetShakeRadius 750; the retail server holds the same 750).
pub const GRENADE_SHAKE: (f32, f32, f32, f32) = (25., 150., 1., 750.);

impl Projectiles {
    /// A projectile past the world's bounds is removed; a missile reports that it died.
    pub(super) fn left_world(&mut self, projectile: &super::Projectile) {
        self.diagnostics.out_of_world += 1;
        if projectile.kind == ProjectileKind::RpgMissile {
            if let Some(owner) = projectile.npc_owner() {
                self.npc_missiles_died.push(owner);
            } else {
                self.missile_events
                    .push(crate::weapon_rpg::MissileEvent::Removed);
            }
        }
    }
}

/// What RadiusDamage hurts around itself.
#[derive(Clone, Copy)]
pub(super) struct Blast {
    pub position: Vec3,
    pub magnitude: f32,
    pub radius: f32,
    pub attacker: Attacker,
}

/// An env_explosion that was told to explode (SDK explode.cpp).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvExplosion {
    pub origin: Vec3,
    pub magnitude: f32,
    pub radius: f32,
    pub flags: u32,
}
impl EnvExplosion {
    const NO_DAMAGE: u32 = 1;
    const REPEATABLE: u32 = 2;
    const NO_FIREBALL: u32 = 4;
    const NO_SOUND: u32 = 0x40;

    pub fn of(entity: &Entity, origin: Vec3) -> Self {
        let number = |key| crate::entities::number(entity, key, 0.);
        let magnitude = number("iMagnitude").trunc();
        let radius = number("iRadiusOverride").trunc();
        Self {
            origin,
            magnitude,
            radius: if radius > 0. {
                radius
            } else {
                (magnitude * 2.5).trunc()
            },
            flags: number("spawnflags") as u32,
        }
    }
    fn has(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }
    pub fn repeats(&self) -> bool {
        self.has(Self::REPEATABLE)
    }
}
impl Scene {
    /// Whether something still has to explode this tick.
    pub fn explosions_wait(&self) -> bool {
        !self.prop_explosions.is_empty() || !self.env_explosions.is_empty()
    }
}

impl Projectiles {
    /// CEnvExplosion::InputExplode for every env_explosion told to. Debris without a fireball,
    /// the smoke and spark flags and the scorch flag are not told apart yet.
    pub(super) fn explode_entities(
        &mut self,
        (world, scene, physics): (&World, &mut Scene, &mut Physics),
        player: (Vec3, bool),
        damage: &mut Vec<Damage>,
    ) {
        for explosion in std::mem::take(&mut scene.env_explosions) {
            let EnvExplosion {
                origin,
                magnitude,
                radius,
                ..
            } = explosion;
            // The picture stands 24 units off a floor less than 32 below; the damage does not.
            let above = origin + Vec3::Z * 8.;
            // MASK_SOLID_BRUSHONLY: the world and brush entities.
            let brush = |id: usize| {
                let model = world.entities.get(id).map(|e| e.get("model"));
                model.is_none_or(|m| m.is_some_and(|m| m.starts_with('*')))
            };
            let floor = physics.filtered_ray(above, above - Vec3::Z * 40., &brush);
            let position = floor.map_or(origin, |hit| hit.position + hit.normal * 24.);
            if !explosion.has(EnvExplosion::NO_FIREBALL) {
                self.effect(Effect {
                    id: 0,
                    magnitude,
                    kind: EffectKind::GrenadeExplosion,
                    position,
                    normal: floor.map_or(Vec3::Z, |hit| hit.normal),
                    at: scene.time,
                    radius,
                });
            }
            if !explosion.has(EnvExplosion::NO_SOUND) {
                scene.sounds.push(SoundRequest {
                    origin: Some(position),
                    .."BaseExplosionEffect.Sound".into()
                });
            }
            scene.ragdoll_impacts.push(crate::ragdolls::Impact::Blast {
                origin: position,
                magnitude,
                radius,
            });
            if !explosion.has(EnvExplosion::NO_DAMAGE) {
                let blast = Blast {
                    position: origin,
                    magnitude,
                    radius,
                    attacker: Attacker::None,
                };
                self.radius_damage(blast, (world, scene, physics), player, damage);
            }
        }
    }

    /// CGameRules::RadiusDamage: less with the distance, and behind what is in the way.
    pub(super) fn radius_damage(
        &mut self,
        blast: Blast,
        (world, scene, physics): (&World, &Scene, &mut Physics),
        (player_feet, player_ducked): (Vec3, bool),
        damage: &mut Vec<Damage>,
    ) {
        let Blast {
            position,
            magnitude,
            radius,
            attacker,
        } = blast;
        let origin = position + Vec3::Z;
        if radius <= 0. {
            return;
        }
        for (id, entity) in world.entities.iter().enumerate() {
            let state = &scene.states[id];
            if state.killed || !state.enabled {
                continue;
            }
            // prop_physics health comes from prop_data or the health keyvalue; the
            // entity damage dispatch resolves both and skips unbreakable props.
            let damageable = entity.class().starts_with("npc_")
                || crate::brush_solidity::takes_non_npc_damage(entity);
            // BodyTarget, damage filters, water partition and blocked fraction
            // differ among native classes; supported collision shapes supply a
            // real closest point rather than an arbitrary origin-only radius.
            let target = physics.entity_closest_point(id, origin).unwrap_or(
                state.origin
                    + if entity.class().starts_with("npc_") {
                        Vec3::Z * 36.
                    } else {
                        Vec3::ZERO
                    },
            );
            let delta = target - origin;
            let mut amount = magnitude * (1. - delta.length() / radius);
            if amount <= 0. {
                continue;
            }
            match blast_blocked_fraction(world, physics, origin, target, id) {
                Some(blocked) => amount -= amount * blocked,
                None => {
                    self.diagnostics.occluded_blast_targets += 1;
                    continue;
                }
            }
            let middle = physics.entity_world_bounds(id);
            let middle = middle.map_or(target, |(mins, maxs)| (mins + maxs) * 0.5);
            let push = blast_push(
                middle - origin,
                amount,
                crate::fire::roll(id, scene.time, 11),
            );
            physics.damage_push(world, id, push, None);
            if damageable {
                damage.push(Damage {
                    target: DamageTarget::Entity(id),
                    amount,
                    kind: crate::player_damage::DMG_BLAST,
                    dissolve: false,
                    direction: delta.normalize_or_zero(),
                    origin,
                    attacker,
                });
            }
        }
        let maxs = player_feet + Vec3::new(16., 16., if player_ducked { 36. } else { 72. });
        let mins = player_feet - Vec3::new(16., 16., 0.);
        let target = origin.clamp(mins, maxs);
        let amount = magnitude * (1. - origin.distance(target) / radius);
        if amount > 0. && physics.projectile_ray(origin, target, &[]).is_none() {
            damage.push(Damage {
                target: DamageTarget::Player,
                amount,
                kind: crate::player_damage::DMG_BLAST,
                dissolve: false,
                direction: (target - origin).normalize_or_zero(),
                origin,
                attacker,
            });
        }
    }
}

/// CalculateExplosiveDamageForce (kg m/s): 4 units a second for 75 kg with each point of damage,
/// 400 at most, up to 15 % more or less.
fn blast_push(way: Vec3, damage: f32, roll: f32) -> Vec3 {
    let force = (damage * 75. * 4.).min(75. * 400.) * (0.85 + 0.3 * roll);
    way.normalize_or_zero() * force / 39.37
}

/// A grenade's detonation shake for the player standing at `player_feet`.
pub(super) fn grenade_shake(scene: &mut Scene, origin: Vec3, player_feet: Vec3) {
    let now = scene.time;
    scene.shakes.start(origin, GRENADE_SHAKE, player_feet, now);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blast_gives_75_kg_four_units_a_second_for_each_point_of_damage() {
        let speed = |damage, roll| blast_push(Vec3::Y * 9., damage, roll).y * 39.37 / 75.;
        assert!((speed(50., 0.5) - 200.).abs() < 0.01);
        assert!((speed(500., 0.5) - 400.).abs() < 0.01);
        assert!((speed(50., 0.) - 170.).abs() < 0.01);
    }

    /// d1_canals_01a's barrels: one with damage, one for show (flags 1), one for its sound only.
    #[test]
    fn an_env_explosion_hurts_shows_and_sounds_as_its_flags_say() {
        let entity = |pairs: &[(&str, &str)]| Entity {
            properties: (pairs.iter())
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        };
        let explode = |flags: &str| {
            let world = World {
                entities: vec![entity(&[
                    ("classname", "env_explosion"),
                    ("targetname", "boom"),
                    ("iMagnitude", "100"),
                    ("spawnflags", flags),
                ])],
                ..Default::default()
            };
            let mut scene = Scene::new(&world);
            let mut physics = Physics::new(&world);
            let mut projectiles = Projectiles::default();
            assert!(scene.send_named("boom", "Explode", "", 0.));
            let mut result = None;
            for _ in 0..30 {
                scene.tick(&world, Vec3::ZERO, 0.015);
                if scene.explosions_wait() {
                    scene.sounds.clear();
                    let feet = Vec3::new(100., 0., 0.);
                    let damage =
                        projectiles.explode_props(&world, &mut scene, &mut physics, feet, false);
                    let shown = projectiles.effects.len();
                    result = Some((damage.len(), shown, scene.sounds.len()));
                }
            }
            (result.unwrap(), scene.states[0].killed)
        };
        assert_eq!(explode("0"), ((1, 1, 1), true));
        assert_eq!(explode("3"), ((0, 1, 1), false));
        assert_eq!(explode("69"), ((0, 0, 0), true));
    }
}
