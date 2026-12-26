//! What the driver gets when his vehicle hits something (`CPropVehicleDriveable::VPhysicsCollision`)
//! and how that sounds (`CBaseServerVehicle::PlayCrashSound`).

use super::Vehicles;
use crate::{
    entities::Scene,
    impact_damage::{prop_damage, ImpactTable, Impactor},
    physics::Physics,
    player_damage::{DamageInfo, DMG_CRUSH, DMG_VEHICLE},
};
use modkit_core::World;
use source_assets::vehicle_script::VehicleSounds;

/// `gDefaultPlayerVehicleImpactDamageTable`: speed lost squared, and the damage from there on.
const LINEAR: [(f32, f32); 6] = [
    (450. * 450., 5.),
    (600. * 600., 10.),
    (700. * 700., 25.),
    (1000. * 1000., 50.),
    (1500. * 1500., 100.),
    (2000. * 2000., 500.),
];
static TABLE: ImpactTable = ImpactTable {
    linear: &LINEAR,
    min_speed_sqr: 24. * 24.,
    min_mass: 80.,
    small_mass_min_speed_sqr: 36. * 36.,
    small_mass_max: 150.,
    small_mass_cap: 5.,
    large_mass_min: f32::INFINITY,
    large_mass_scale: 1.,
    large_mass_falling_scale: 1.,
};
/// After a level change nothing hurts him for so long (`m_flNoImpactDamageTime`).
pub(super) const SPARED: f64 = 5.;

impl Vehicles {
    /// The damage of this step's impacts on the vehicle he is in. NPCs, ragdolls and
    /// func_breakables do not hurt him.
    fn crash_damage(&self, world: &World, physics: &Physics, now: f64) -> Vec<DamageInfo> {
        let Some((id, _)) = self.driven().filter(|(_, v)| v.spared_until <= now) else {
            return Vec::new();
        };
        let soft = |entity: usize| {
            let class = world.entities.get(entity).map_or("", |e| e.class());
            class.starts_with("npc_") || class == "func_breakable" || entity == id
        };
        let mut found = Vec::new();
        for event in &physics.resolved_collisions {
            let Some(own) = event.entities.iter().position(|e| *e == Some(id)) else {
                continue;
            };
            let ragdoll = (event.colliders.iter()).any(|c| physics.is_ragdoll(*c));
            if ragdoll || event.entities[1 - own].is_some_and(soft) {
                continue;
            }
            let side = |index: usize| Impactor {
                mass: event.masses[index],
                pre: event.pre_velocities[index],
                post: event.post_velocities[index],
                angular: None,
            };
            let damage = prop_damage(&TABLE, event.masses[own], 1., side(own), side(1 - own));
            if damage > 0. {
                found.push(DamageInfo {
                    amount: damage,
                    kind: DMG_CRUSH | DMG_VEHICLE,
                    inflictor: event.origins[own],
                });
            }
        }
        found
    }
}

impl Scene {
    /// After the physics step.
    pub(crate) fn crash_vehicles(&mut self, world: &World, physics: &Physics) {
        if self.vehicles.occupied() {
            let damage = (self.vehicles).crash_damage(world, physics, self.time);
            self.player_damage.extend(damage);
        }
    }
}

/// The script's sound for a speed lost from one tick to the next: those with a gear limit
/// that the engine is within first, then the others from the last.
pub(super) fn crash_sound(
    sounds: &VehicleSounds,
    gear: usize,
    before: f32,
    now: f32,
) -> Option<&str> {
    let (before, now) = (before.abs(), now.abs());
    let within = |limit: i32| limit > 0 && gear as i32 <= limit;
    let limited = (sounds.crashes.iter()).filter(move |crash| within(crash.gear_limit));
    limited
        .chain(sounds.crashes.iter().rev())
        .find(|crash| before - now > crash.min_speed_change && before > crash.min_speed)
        .map(|crash| crash.sound.as_str())
}

#[cfg(test)]
mod tests {
    use super::super::tests::BOAT;
    use super::*;
    use glam::Vec3;

    #[test]
    fn only_a_hard_stop_hurts_the_driver() {
        let stop = |from: f32, to: f32| {
            let side = |mass, pre, post| Impactor {
                mass,
                pre: Vec3::X * pre,
                post: Vec3::X * post,
                angular: None,
            };
            prop_damage(&TABLE, 500., 1., side(500., from, to), side(0., 0., 0.))
        };
        assert_eq!(stop(600., 200.), 0.);
        assert_eq!(stop(600., 100.), 5.);
        assert_eq!(stop(650., 0.), 10.);
        assert_eq!(stop(900., 100.), 25.);
    }

    #[test]
    fn a_crash_sounds_by_the_speed_it_takes() {
        let script = source_assets::vehicle_script::read(BOAT).unwrap();
        let sound = |before, now| crash_sound(&script.sounds, 0, before, now);
        assert_eq!(sound(500., 450.), None);
        assert_eq!(sound(500., 100.), Some("Boat.Crash"));
        assert_eq!(sound(-500., 0.), Some("Boat.Crash"));
        assert_eq!(sound(390., 0.), None, "too slow before");
        assert_eq!(sound(0., 500.), None, "that is a start");
    }
}
