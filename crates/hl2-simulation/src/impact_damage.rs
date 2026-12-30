//! Physics impact damage to NPCs: CBaseCombatCharacter::VPhysicsShadowCollision ->
//! CalculatePhysicsImpactDamage (SDK physics_impact_damage.cpp) with the NPC table. The
//! retail server.dll table (private physics-research-20261011, damage registry "npc")
//! has the same entries and thresholds. The angular (slice) path runs for
//! FVPHYSICS_DMG_SLICE props (spin_zaxis prop data or Damagetype 1: the sawblade);
//! FVPHYSICS_HEAVY_OBJECT, FVPHYSICS_NO_IMPACT_DMG/NO_NPC_IMPACT_DMG, dissolve and
//! floating NPCs are not set by anything here yet.
use crate::{
    entities::Scene,
    physics::{Physics, PhysicsCollision},
    projectiles::{Attacker, Damage, DamageTarget},
};
use glam::Vec3;
use modkit_core::World;
use rapier3d::prelude::ColliderHandle;

/// impactdamagetable_t (npc): linear (speed^2 threshold, damage) entries.
const NPC_LINEAR: [(f32, f32); 5] = [
    (150. * 150., 5.),
    (250. * 250., 10.),
    (350. * 350., 50.),
    (500. * 500., 100.),
    (1000. * 1000., 500.),
];
/// npcAngularTable: (DotProductAbs(inertia, local deg/s) threshold, damage).
const NPC_ANGULAR: [(f32, f32); 4] = [
    (100. * 100., 10.),
    (150. * 150., 25.),
    (200. * 200., 50.),
    (250. * 250., 500.),
];
const MIN_SPEED_SQR: f32 = 24. * 24.;
/// 360 deg/s squared: the least spin that slices.
const MIN_ROT_SPEED_SQR: f32 = 360. * 360.;
const MIN_MASS: f32 = 2.;
const SMALL_MASS_MAX: f32 = 5.;
const SMALL_MASS_CAP: f32 = 5.;
const SMALL_MASS_MIN_SPEED_SQR: f32 = 36. * 36.;
const LARGE_MASS_MIN: f32 = 500.;
const LARGE_MASS_SCALE: f32 = 4.;
const LARGE_MASS_FALLING_SCALE: f32 = 5.;
/// CBaseCombatCharacter m_impactEnergyScale (keyvalue physdamagescale, default 1). The
/// d1_trainstation_02 plaza cops set 0: native thrown crates break on them and only
/// make them flinch (oracle T015556Z).
pub fn energy_scale(entity: &modkit_core::Entity) -> f32 {
    entity
        .get("physdamagescale")
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v >= 0.)
        .unwrap_or(1.)
}

/// ReadDamageTable: the entry before the first threshold above `energy`.
fn read_table(table: &[(f32, f32)], energy: f32) -> f32 {
    let i = table
        .iter()
        .take_while(|(threshold, _)| energy >= *threshold)
        .count();
    if i > 0 {
        table[i - 1].1
    } else {
        0.
    }
}

/// The colliding object as the NPC's shadow sees it. `angular` (speed in deg/s,
/// DotProductAbs(inertia, local angular velocity)) only for FVPHYSICS_DMG_SLICE objects.
#[derive(Clone, Copy, Debug, Default)]
pub struct Impactor {
    pub mass: f32,
    pub pre: Vec3,
    pub post: Vec3,
    pub angular: Option<(f32, f32)>,
}
/// FVPHYSICS_DMG_SLICE: CPhysicsProp::Spawn sets it for m_damageType 1 (keyvalue
/// Damagetype) and "fixes up noncompliant blades" with spin_zaxis prop data.
pub fn slices(world: &World, entity: usize) -> bool {
    let Some(e) = world.entities.get(entity) else {
        return false;
    };
    if !crate::brush_solidity::is_breakable_prop(e.class()) {
        return false;
    }
    e.get("Damagetype").is_some_and(|v| v.trim() == "1")
        || world
            .model_instances
            .iter()
            .find(|i| i.entity == Some(entity))
            .and_then(|i| world.model_prop_data.get(&i.asset_key()))
            .is_some_and(|d| d.spin_z)
}

/// CalculatePhysicsImpactDamage for an NPC shadow of `npc_mass` (it does not lose
/// speed itself) hit by `other`; allowStaticDamage false. Returns the damage and
/// whether the spin added DMG_SLASH.
pub fn npc_damage(npc_mass: f32, energy_scale: f32, other: Impactor) -> (f32, bool) {
    let speed_sqr = other.pre.length_squared();
    let (angular_speed, momentum) = other.angular.unwrap_or_default();
    let angular_sqr = angular_speed * angular_speed;
    if other.mass < MIN_MASS
        || (other.mass < SMALL_MASS_MAX && speed_sqr < SMALL_MASS_MIN_SPEED_SQR)
        || (speed_sqr < MIN_SPEED_SQR && angular_sqr < MIN_ROT_SPEED_SQR)
        || npc_mass <= 0.
    {
        return (0., false);
    }
    // Spin damage (never from slowly spinning objects).
    let spin = if angular_sqr > MIN_ROT_SPEED_SQR {
        read_table(&NPC_ANGULAR, momentum * energy_scale)
    } else {
        0.
    };
    let delta = other.pre.length() - other.post.length();
    let mut energy = delta * delta * other.mass;
    if other.mass >= LARGE_MASS_MIN {
        energy *= LARGE_MASS_SCALE;
        let dz = other.pre.z - other.post.z;
        if delta > 0. && dz < 0. && other.pre.z < 0. {
            let factor = (dz / delta).abs();
            energy *= 1. + factor * (LARGE_MASS_FALLING_SCALE - 1.);
        }
    }
    energy *= energy_scale / npc_mass;
    let damage = spin + read_table(&NPC_LINEAR, energy);
    // Small dynamic objects never do more than the cap.
    let damage = if other.mass < SMALL_MASS_MAX {
        damage.clamp(0., SMALL_MASS_CAP)
    } else {
        damage
    };
    (damage, spin > 0.)
}

/// Queue DMG_CRUSH damage for NPCs struck by moving physics objects (resolved collision
/// events of the previous step; applied
/// with the other entity damage next tick, like the deferred damage queue). Objects the
/// player holds do no damage (bDamageFromHeldObjects false); NPCs ignore what they
/// stand on (not tracked here).
pub fn queue_npc_damage(
    collisions: &[PhysicsCollision],
    world: &World,
    scene: &mut Scene,
    held: &dyn Fn(usize) -> Option<f32>,
) {
    for event in collisions {
        for index in 0..2 {
            let other = 1 - index;
            let Some(npc) = event.entities[index] else {
                continue;
            };
            let Some(entity) = world.entities.get(npc) else {
                continue;
            };
            if !entity.class().starts_with("npc_")
                || scene.states.get(npc).is_none_or(|s| s.killed)
                || event.masses[other] <= 0.
                || event.entities[other].is_some_and(|id| id == npc || held(id).is_some())
            {
                continue;
            }
            let Some(mass) = world
                .model_instances
                .iter()
                .find(|i| i.entity == Some(npc))
                .and_then(|i| world.model_mass.get(&i.asset_key()))
            else {
                continue;
            };
            // An AddOutput "physdamagescale <v>" at runtime overrides the map keyvalue.
            let scale = scene
                .keyvalue_overrides
                .get(&(npc, "physdamagescale".to_string()))
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v >= 0.)
                .unwrap_or_else(|| energy_scale(entity));
            let slicer = event.entities[other].is_some_and(|id| slices(world, id));
            let (damage, slash) = npc_damage(
                *mass,
                scale,
                Impactor {
                    mass: event.masses[other],
                    pre: event.pre_velocities[other],
                    post: event.post_velocities[other],
                    angular: slicer.then_some(event.angular[other]),
                },
            );
            if damage > 0. {
                let inflictor = Inflictor::of(world, event, index, *mass);
                scene.aftermath.inflictors.extend(inflictor);
                // The object that hit, or the player within 1 s of picking it up or
                // dropping it (HasPhysicsAttacker(1.0), retail FUN_100f58e0).
                let attacker = event.entities[other].map_or(Attacker::None, |prop| {
                    match scene.physics_attacker(prop, 1.) {
                        Attacker::None => Attacker::Entity(prop),
                        player => player,
                    }
                });
                scene.entity_damage.push(Damage {
                    target: DamageTarget::Entity(npc),
                    amount: damage,
                    kind: crate::player_damage::DMG_CRUSH
                        | if slash {
                            crate::player_damage::DMG_SLASH
                        } else {
                            0
                        },
                    dissolve: false,
                    direction: event.pre_velocities[other].normalize_or_zero(),
                    origin: event.origins[other],
                    attacker,
                });
            }
        }
    }
}

/// The cue StickAtPosition plays (the host preloads it).
pub const SOUNDS: &[&str] = &["Metal.SawbladeStick"];
/// CPhysicsProp::VPhysicsCollision's first collision after a gravity gun launch ->
/// HandleFirstCollisionInteractions -> HandleInteractionStick for onworldimpact stick
/// props hitting the world: faster than 1000 u/s, the velocity within acos(0.3) of the
/// surface normal pointing away from the prop, and not into metal, grate or 'X'
/// (sky, nodraw) surfaces (`material`: the game material of a collision side). Returns
/// each prop to stick, where (its origin pushed 8 units along its velocity;
/// StickAtPosition runs after the simulation) and its origin before the embed (the
/// enable-motion position). Retail server.dll FUN_10222920 has the same thresholds.
pub fn world_sticks(
    collisions: &[PhysicsCollision],
    world: &World,
    launched: &std::collections::HashSet<usize>,
    material: impl Fn(&PhysicsCollision, usize) -> char,
) -> Vec<(usize, Vec3, Vec3)> {
    let mut seen = std::collections::HashSet::new();
    let mut sticks = Vec::new();
    for event in collisions {
        for index in 0..2 {
            let other = 1 - index;
            let Some(id) = event.entities[index].filter(|id| launched.contains(id)) else {
                continue;
            };
            // Only the first collision after the launch counts.
            if !seen.insert(id) {
                continue;
            }
            let sticky = world
                .entities
                .get(id)
                .is_some_and(|e| crate::brush_solidity::is_breakable_prop(e.class()))
                && world
                    .model_instances
                    .iter()
                    .find(|i| i.entity == Some(id))
                    .and_then(|i| world.model_prop_data.get(&i.asset_key()))
                    .is_some_and(|d| d.world_stick);
            // IsWorld: world geometry (no entity, not a free body).
            if !sticky || event.entities[other].is_some() || event.masses[other] > 0. {
                continue;
            }
            let velocity = event.pre_velocities[index];
            let speed = velocity.length();
            let away = if index == 0 {
                event.normal
            } else {
                -event.normal
            };
            if speed <= 1000. || velocity.dot(away) / speed <= 0.3 {
                continue;
            }
            if matches!(material(event, other), 'M' | 'G' | 'X') {
                continue;
            }
            let origin = event.origins[index];
            sticks.push((id, origin + velocity / speed * 8., origin));
        }
    }
    sticks
}

/// The impactdamagetable_t fields the prop path reads (the minimum mass and speeds only
/// for props the player holds: allowStaticDamage skips them).
pub struct ImpactTable {
    pub linear: &'static [(f32, f32)],
    pub min_speed_sqr: f32,
    pub min_mass: f32,
    pub small_mass_min_speed_sqr: f32,
    pub small_mass_max: f32,
    pub small_mass_cap: f32,
    pub large_mass_min: f32,
    pub large_mass_scale: f32,
    pub large_mass_falling_scale: f32,
}
pub static NPC_TABLE: ImpactTable = ImpactTable {
    linear: &NPC_LINEAR,
    min_speed_sqr: MIN_SPEED_SQR,
    min_mass: MIN_MASS,
    small_mass_min_speed_sqr: SMALL_MASS_MIN_SPEED_SQR,
    small_mass_max: SMALL_MASS_MAX,
    small_mass_cap: SMALL_MASS_CAP,
    large_mass_min: LARGE_MASS_MIN,
    large_mass_scale: LARGE_MASS_SCALE,
    large_mass_falling_scale: LARGE_MASS_FALLING_SCALE,
};
/// gGlassImpactDamageTable ("glass", propdata Glass.Small/Glass.Window/Pottery). The
/// retail registry entry (physics-research-20261011 SI-25) equals the SDK, including
/// the out-of-order last row (ReadDamageTable stops at the first threshold above the
/// energy, so from 250000 up it runs past the 62500 row and reads 500: the 100 row is
/// never the answer) and a falling scale of 0.
const GLASS_LINEAR: [(f32, f32); 6] = [
    (25. * 25., 10.),
    (50. * 50., 20.),
    (100. * 100., 50.),
    (200. * 200., 75.),
    (500. * 500., 100.),
    (250. * 250., 500.),
];
impl ImpactTable {
    /// Without allowStaticDamage: too light, or too slow for its weight, to hurt anything.
    fn spares(&self, other: &Impactor) -> bool {
        let speed_sqr = other.pre.length_squared();
        other.mass < self.min_mass
            || (other.mass < self.small_mass_max && speed_sqr < self.small_mass_min_speed_sqr)
            || speed_sqr < self.min_speed_sqr
    }
}
pub static GLASS_TABLE: ImpactTable = ImpactTable {
    linear: &GLASS_LINEAR,
    min_speed_sqr: 8. * 8.,
    min_mass: 2.,
    small_mass_min_speed_sqr: 8. * 8.,
    small_mass_max: 1.,
    small_mass_cap: 10.,
    large_mass_min: 50.,
    large_mass_scale: 4.,
    large_mass_falling_scale: 0.,
};
/// CalculateDefaultPhysicsDamage's table lookup: a registered name ("npc", "glass";
/// the player tables are not modeled here) or the NPC table.
pub fn table_named(name: Option<&str>) -> &'static ImpactTable {
    match name {
        Some("glass") => &GLASS_TABLE,
        _ => &NPC_TABLE,
    }
}

/// CBreakableProp m_impactEnergyScale: keyvalue physdamagescale, 0 or absent -> 0.1
/// (CBreakableProp::Spawn).
pub fn prop_energy_scale(entity: &modkit_core::Entity, overridden: Option<&str>) -> f32 {
    let scale = overridden
        .or(entity.get("physdamagescale"))
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v >= 0.)
        .unwrap_or(0.);
    if scale == 0. {
        0.1
    } else {
        scale
    }
}

/// CalculatePhysicsImpactDamage (linear) for a physics prop of `mass` (allowStaticDamage
/// true, as CPhysicsProp::VPhysicsCollision passes): the speed both bodies lost, the
/// other weighted by its mass, per kilogram of this prop. A static or unmoving other
/// contributes only this prop's own loss. A held prop's `mass` is its real one, `own` has
/// the reduced one it is carried with.
pub fn prop_damage(
    table: &ImpactTable,
    mass: f32,
    energy_scale: f32,
    own: Impactor,
    other: Impactor,
) -> f32 {
    if mass <= 0. || energy_scale <= 0. {
        return 0.;
    }
    // myMinVelocity is 0 in both tables: no filtering of this prop's own loss.
    let delta = own.pre.length() - own.post.length();
    let mut energy = delta * delta * own.mass;
    let delta = other.pre.length() - other.post.length();
    let mut other_energy = delta * delta * other.mass;
    if other.mass >= table.large_mass_min {
        other_energy *= table.large_mass_scale;
        let dz = other.pre.z - other.post.z;
        if delta > 0. && dz < 0. && other.pre.z < 0. {
            let factor = (dz / delta).abs();
            other_energy *= 1. + factor * (table.large_mass_falling_scale - 1.);
        }
    }
    energy += other_energy;
    energy *= energy_scale / mass;
    let damage = read_table(table.linear, energy);
    if other.mass > 0. && other.mass < table.small_mass_max && table.small_mass_cap > 0. {
        damage.clamp(0., table.small_mass_cap)
    } else {
        damage
    }
}

/// What a step's impacts leave for the next tick.
#[derive(Default)]
pub struct Aftermath {
    /// Player-thrown or launched props that hit an NPC this tick (prop, NPC):
    /// g_interactionHitByPlayerThrownPhysObj for the AI.
    pub thrown_hits: Vec<(usize, usize)>,
    /// The props that tell when something first moves them.
    pub asleep: crate::awakening::Asleep,
    /// The items that no physics moves, until they stand on their floor.
    pub placed: crate::item_floor::Placed,
    inflictors: Vec<Inflictor>,
}
/// A body that damaged something, as it was before the impact (inflictorstate_t).
pub(crate) struct Inflictor {
    collider: ColliderHandle,
    velocities: (Vec3, Vec3),
    mass: f32,
    slices: bool,
    pub(crate) target: usize,
    pub(crate) target_mass: f32,
}
impl Inflictor {
    /// The other side of an impact that damages `index`; None for fixed geometry.
    pub(crate) fn of(
        world: &World,
        event: &PhysicsCollision,
        index: usize,
        target_mass: f32,
    ) -> Option<Self> {
        let other = 1 - index;
        Some(Self {
            collider: event.colliders[other],
            velocities: (event.pre_velocities[other], event.spins[other]),
            mass: Some(event.masses[other]).filter(|mass| *mass > 0.)?,
            slices: event.entities[other].is_some_and(|id| slices(world, id)),
            target: event.entities[index]?,
            target_mass,
        })
    }
    pub(crate) fn restore(&self, physics: &mut Physics, target_mass: f32) {
        physics.restore_velocity(self.collider, self.velocities, self.share(target_mass));
    }
    /// How much of its velocity it keeps when what it hit gives way (RestoreDamageInflictorState):
    /// all of it for blades and large objects, else more the heavier it is of the two.
    fn share(&self, target_mass: f32) -> f32 {
        if self.slices || self.mass >= LARGE_MASS_MIN {
            return 1.;
        }
        let ratio = (self.mass / target_mass.max(f32::MIN_POSITIVE)).clamp(0.1, 10.);
        if ratio < 1. {
            (ratio - 0.1) / 0.9 * 0.5
        } else {
            0.5 + (ratio - 1.) / 9. * 0.5
        }
    }
}
/// CCollisionEvent::UpdateDamageEvents once the last step's impact damage is dealt: a body flies
/// on through what its impact broke or killed.
pub fn restore_inflictors(scene: &mut Scene, physics: &mut Physics) {
    let hits = std::mem::take(&mut scene.aftermath.inflictors);
    let bodies = hits
        .iter()
        .map(|hit| physics.colliders.get(hit.collider)?.parent());
    let bodies: Vec<_> = bodies.collect();
    let mut restored = std::collections::HashSet::new();
    for (hit, body) in hits.iter().zip(&bodies) {
        let gone = scene.states.get(hit.target).is_some_and(|s| s.dead());
        if !gone || !restored.insert(body) {
            continue;
        }
        // As it was before all it hit in the step, by the heaviest thing that it damaged.
        let same = || hits.iter().zip(&bodies).filter(|(_, own)| *own == body);
        let target_mass = same().map(|(h, _)| h.target_mass).fold(0., f32::max);
        if let Some((first, _)) = same().next() {
            first.restore(physics, target_mass);
        }
    }
}

/// SF_PHYSPROP_DONT_TAKE_PHYSICS_DAMAGE: impacts never hurt this prop.
const SF_NO_PHYSICS_DAMAGE: u32 = 2;

/// Whether the map spares a prop from impacts. A model that gives its prop health takes the
/// flag away again (CPropData::ParsePropFromKV), except from an override prop.
fn spared(entity: &modkit_core::Entity, data: Option<&modkit_core::PropData>) -> bool {
    crate::npc_makers::flags(entity) & SF_NO_PHYSICS_DAMAGE != 0
        && (entity.class() == "prop_physics_override"
            || data.is_none_or(|data| data.health as i32 == 0))
}

/// An impact that damaged a physics prop, for reports: the prop first, what it hit second.
#[derive(Clone, Debug, serde::Serialize)]
pub struct PropHit {
    pub time: f64,
    pub entities: [Option<usize>; 2],
    pub masses: [f32; 2],
    pub pre: [Vec3; 2],
    pub post: [Vec3; 2],
    pub damage: f32,
}
/// How many of them a report keeps.
const PROP_HITS: usize = 32;

/// What CPhysicsProp::VPhysicsCollision takes from an impact before its launch bonus.
fn damage_from_impact(
    world: &World,
    scene: &Scene,
    event: &PhysicsCollision,
    index: usize,
    held: &dyn Fn(usize) -> Option<f32>,
) -> f32 {
    let Some((id, entity)) =
        event.entities[index].and_then(|id| world.entities.get(id).map(|entity| (id, entity)))
    else {
        return 0.;
    };
    let side = |side: usize| Impactor {
        mass: event.masses[side],
        pre: event.pre_velocities[side],
        post: event.post_velocities[side],
        angular: None,
    };
    let (own, other) = (side(index), side(1 - index));
    let data = (world.model_instances.iter())
        .find(|i| i.entity == Some(id))
        .and_then(|i| world.model_prop_data.get(&i.asset_key()));
    // bDamageFromHeldObjects is false for props: what the player holds hurts none of them.
    if spared(entity, data) || event.entities[1 - index].is_some_and(|id| held(id).is_some()) {
        return 0.;
    }
    // CBreakableProp's damage_table (prop_data), else the NPC table.
    let table = table_named(data.and_then(|d| d.damage_table.as_deref()));
    let held_mass = held(id);
    if held_mass.is_some() && table.spares(&other) {
        return 0.;
    }
    let overridden = scene
        .keyvalue_overrides
        .get(&(id, "physdamagescale".to_string()))
        .map(String::as_str);
    let scale = prop_energy_scale(entity, overridden);
    prop_damage(table, held_mass.unwrap_or(own.mass), scale, own, other)
}

fn report_hit(scene: &mut Scene, event: &PhysicsCollision, index: usize, damage: f32) {
    let other = 1 - index;
    let pair = |v: [Vec3; 2]| [v[index], v[other]];
    let hits = &mut scene.diagnostics.prop_hits;
    if hits.len() == PROP_HITS {
        hits.pop_front();
    }
    hits.push_back(PropHit {
        time: scene.time,
        entities: [event.entities[index], event.entities[other]],
        masses: [event.masses[index], event.masses[other]],
        pre: pair(event.pre_velocities),
        post: pair(event.post_velocities),
        damage,
    });
}

/// CPhysicsProp::VPhysicsCollision physics damage for prop_physics (breakables take it
/// through the entity damage path; unbreakable props ignore it there): the prop_data
/// damage_table ("glass") or the NPC table, x10 on the first collision after a gravity
/// gun launch (`launched`, cleared by any collision). Objects the player holds take
/// none from the player and no static damage; NPCs and props hit by them are handled
/// by their own side of the event.
pub fn queue_prop_damage(
    collisions: &[PhysicsCollision],
    world: &World,
    scene: &mut Scene,
    launched: &mut std::collections::HashSet<usize>,
    thrown: &mut std::collections::HashSet<usize>,
    held: &dyn Fn(usize) -> Option<f32>,
) {
    for event in collisions {
        for index in 0..2 {
            let other = 1 - index;
            let Some(id) = event.entities[index] else {
                continue;
            };
            let Some(entity) = world.entities.get(id) else {
                continue;
            };
            if !crate::brush_solidity::is_breakable_prop(entity.class())
                || scene.states.get(id).is_none_or(|s| s.killed)
                || event.entities[other] == Some(id)
            {
                continue;
            }
            let first_after_launch = launched.remove(&id);
            let thrown_by_player = thrown.contains(&id);
            // m_bThrownByPlayer || m_bFirstCollisionAfterLaunch: an NPC hit gets
            // DispatchInteraction(g_interactionHitByPlayerThrownPhysObj).
            if let Some(npc) = event.entities[other].filter(|n| {
                world
                    .entities
                    .get(*n)
                    .is_some_and(|e| e.class().starts_with("npc_"))
            }) {
                if thrown.remove(&id) || first_after_launch {
                    scene.aftermath.thrown_hits.push((id, npc));
                }
            }
            let mut damage = damage_from_impact(world, scene, event, index, held);
            if first_after_launch && !thrown_by_player {
                damage *= 10.;
            }
            if damage > 0. {
                report_hit(scene, event, index, damage);
                let inflictor = Inflictor::of(world, event, index, event.masses[index]);
                scene.aftermath.inflictors.extend(inflictor);
                scene.entity_damage.push(Damage {
                    target: DamageTarget::Entity(id),
                    amount: damage,
                    kind: crate::player_damage::DMG_CRUSH,
                    dissolve: false,
                    direction: event.pre_velocities[index].normalize_or_zero(),
                    origin: event.origins[index],
                    // CTakeDamageInfo(pHitEntity, pHitEntity): what the prop hit.
                    attacker: event.entities[other].map_or(Attacker::None, Attacker::Entity),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hit(mass: f32, speed: f32, after: f32) -> Impactor {
        Impactor {
            mass,
            pre: Vec3::X * speed,
            post: Vec3::X * after,
            angular: None,
        }
    }
    #[test]
    fn launched_barrel_kills_and_light_junk_is_capped() {
        // 30 kg at the gravity gun's 1500 u/s stopping on a 90 kg cop: 1500^2 x 30 / 90
        // = 750000 -> the 500^2 entry, 100 damage.
        assert_eq!(npc_damage(90., 1., hit(30., 1500., 0.)).0, 100.);
        // A 7 kg paint can: 175000 -> 50.
        assert_eq!(npc_damage(90., 1., hit(7., 1500., 0.)).0, 50.);
        // A 1 kg bottle is under the 2 kg minimum; a 3 kg object caps at 5.
        assert_eq!(npc_damage(90., 1., hit(1., 1500., 0.)).0, 0.);
        assert_eq!(npc_damage(90., 1., hit(3., 1500., 0.)).0, 5.);
        // Slow or glancing (no speed lost) contacts do nothing.
        assert_eq!(npc_damage(90., 1., hit(30., 20., 0.)).0, 0.);
        assert_eq!(npc_damage(90., 1., hit(30., 800., 800.)).0, 0.);
        // Large masses read 4x the energy.
        assert_eq!(npc_damage(90., 1., hit(600., 120., 0.)).0, 100.);
        // physdamagescale 0 (the trainstation_02 plaza cops) takes no impact damage.
        assert_eq!(npc_damage(90., 0., hit(30., 1500., 0.)).0, 0.);
        let cop = modkit_core::Entity {
            properties: vec![("physdamagescale".into(), "0".into())],
        };
        assert_eq!(energy_scale(&cop), 0.);
        assert_eq!(
            energy_scale(&modkit_core::Entity { properties: vec![] }),
            1.
        );
    }
    #[test]
    fn a_spinning_sawblade_slices_and_slow_spin_does_not() {
        // The owned sawblade001a: 50 kg; a launched blade spins 5000 deg/s about z. A
        // disk of radius 0.5 m has I_z = 0.5 x 50 x 0.25 = 6.25 kg m^2: 31250 -> 25.
        let blade = |speed: f32, spin: f32, inertia: f32| Impactor {
            mass: 50.,
            pre: Vec3::X * speed,
            post: Vec3::X * speed,
            angular: Some((spin, spin * inertia)),
        };
        assert_eq!(npc_damage(90., 1., blade(800., 5000., 6.25)), (25., true));
        // 40000 (200^2) -> 50: enough to chop a full-health classic zombie.
        assert_eq!(npc_damage(90., 1., blade(800., 5000., 8.)), (50., true));
        // Under 360 deg/s no spin damage; with no linear speed lost, nothing.
        assert_eq!(npc_damage(90., 1., blade(800., 300., 8.)), (0., false));
        // A spinning blade at rest still slices (the speed gate passes on the spin).
        assert_eq!(npc_damage(90., 1., blade(0., 5000., 8.)), (50., true));
        // Non-slicing objects never read the spin.
        assert_eq!(
            npc_damage(
                90.,
                1.,
                Impactor {
                    angular: None,
                    ..blade(800., 5000., 8.)
                }
            ),
            (0., false)
        );
    }
    #[test]
    fn a_launched_blade_sticks_in_concrete_head_on_but_not_in_metal_or_slow_or_glancing() {
        let prop = modkit_core::Entity {
            properties: vec![("classname".into(), "prop_physics".into())],
        };
        let mut world = World {
            entities: vec![prop],
            ..Default::default()
        };
        world.model_instances.push(modkit_core::ModelInstance {
            background: false,
            model: "models/props_junk/sawblade001a.mdl".into(),
            origin: Vec3::ZERO,
            angles: Vec3::ZERO,
            skin: 0,
            body: 0,
            scale: 1.,
            kind: "prop_physics".into(),
            solid: true,
            solid_mode: None,
            entity: Some(0),
            look: String::new(),
        });
        let key = world.model_instances[0].asset_key();
        world.model_prop_data.insert(
            key,
            modkit_core::PropData {
                world_stick: true,
                ..Default::default()
            },
        );
        let hit = |speed: f32, normal: Vec3| PhysicsCollision {
            colliders: [rapier3d::prelude::ColliderHandle::invalid(); 2],
            entities: [Some(0), None],
            surfaceprops: [None, None],
            position: Vec3::new(100., 0., 0.),
            origins: [Vec3::new(90., 0., 0.), Vec3::new(100., 0., 0.)],
            normal,
            speed,
            delta_time: f32::MAX,
            pre_velocities: [Vec3::X * speed, Vec3::ZERO],
            post_velocities: [Vec3::ZERO; 2],
            spins: [Vec3::ZERO; 2],
            masses: [50., 0.],
            angular: [(0., 0.); 2],
        };
        let launched: std::collections::HashSet<usize> = [0].into();
        let concrete = |_: &PhysicsCollision, _: usize| 'C';
        assert_eq!(
            world_sticks(&[hit(1500., Vec3::X)], &world, &launched, concrete),
            [(0, Vec3::new(98., 0., 0.), Vec3::new(90., 0., 0.))]
        );
        // Metal, too slow, too glancing, or not launched: no stick.
        let metal = |_: &PhysicsCollision, _: usize| 'M';
        assert!(world_sticks(&[hit(1500., Vec3::X)], &world, &launched, metal).is_empty());
        assert!(world_sticks(&[hit(900., Vec3::X)], &world, &launched, concrete).is_empty());
        let glancing = Vec3::new(0.25, 1., 0.).normalize();
        assert!(world_sticks(&[hit(1500., glancing)], &world, &launched, concrete).is_empty());
        let none = std::collections::HashSet::new();
        assert!(world_sticks(&[hit(1500., Vec3::X)], &world, &none, concrete).is_empty());
    }
    /// The damage a 1 kg prop of default scale takes from a 10 kg one that loses 300 u/s on it.
    fn damage_to_prop(flags: &str, held: [Option<f32>; 2], thrown: bool, launched: bool) -> f32 {
        let mut world = World::default();
        for spawnflags in [flags, "0"] {
            world.entities.push(modkit_core::Entity {
                properties: vec![
                    ("classname".into(), "prop_physics".into()),
                    ("spawnflags".into(), spawnflags.into()),
                ],
            });
        }
        let mut scene = Scene::new(&world);
        let event = PhysicsCollision {
            colliders: [rapier3d::prelude::ColliderHandle::invalid(); 2],
            entities: [Some(0), Some(1)],
            surfaceprops: [None, None],
            position: Vec3::ZERO,
            origins: [Vec3::ZERO; 2],
            normal: Vec3::X,
            speed: 300.,
            delta_time: f32::MAX,
            pre_velocities: [Vec3::ZERO, Vec3::X * 300.],
            post_velocities: [Vec3::ZERO; 2],
            spins: [Vec3::ZERO; 2],
            masses: [1., 10.],
            angular: [(0., 0.); 2],
        };
        let set = |on: bool| on.then_some(0).into_iter().collect();
        let (mut launched, mut thrown) = (set(launched), set(thrown));
        let held = |id: usize| held[id];
        queue_prop_damage(
            &[event],
            &world,
            &mut scene,
            &mut launched,
            &mut thrown,
            &held,
        );
        scene.entity_damage.iter().map(|d| d.amount).sum()
    }
    #[test]
    fn heavy_and_sharp_objects_fly_on_through_what_they_break() {
        let share = |mass: f32, target_mass: f32, slices: bool| {
            let inflictor = Inflictor {
                collider: ColliderHandle::invalid(),
                velocities: (Vec3::ZERO, Vec3::ZERO),
                mass,
                slices,
                target: 0,
                target_mass,
            };
            inflictor.share(target_mass)
        };
        assert_eq!(share(20., 20., false), 0.5);
        assert_eq!(share(20., 2., false), 1.);
        assert_eq!(share(2., 20., false), 0.);
        assert!((share(11., 20., false) - 0.25).abs() < 1e-4);
        assert_eq!(share(600., 6000., false), 1.);
        assert_eq!(share(10., 90., true), 1.);
    }
    #[test]
    fn a_body_gets_its_speed_back_only_when_what_it_hit_is_gone() {
        use rapier3d::prelude::{ColliderBuilder, RigidBodyBuilder};
        let world = World {
            entities: vec![
                modkit_core::Entity {
                    properties: vec![("classname".into(), "prop_physics".into())],
                };
                2
            ],
            ..World::default()
        };
        // Two boxes hit in one step, one of 20 kg and one of 5: the heavier one counts.
        for (killed, expected) in [([false, false], 0.), ([false, true], 150.)] {
            let mut scene = Scene::new(&world);
            let mut physics = Physics::new(&world);
            let body = physics.bodies.insert(RigidBodyBuilder::dynamic());
            let collider = physics.colliders.insert_with_parent(
                ColliderBuilder::ball(0.2).mass(20.),
                body,
                &mut physics.bodies,
            );
            for (target, target_mass) in [(0, 20.), (1, 5.)] {
                scene.states[target].killed = killed[target];
                scene.aftermath.inflictors.push(Inflictor {
                    collider,
                    velocities: (Vec3::X * 300., Vec3::Z * 4.),
                    mass: 20.,
                    slices: false,
                    target,
                    target_mass,
                });
            }
            restore_inflictors(&mut scene, &mut physics);
            let speed = physics.bodies[body].linvel().x * 39.37;
            assert!((speed - expected).abs() < 1e-2, "{killed:?}: {speed}");
            let spin = physics.bodies[body].angvel().z;
            assert!((spin - expected / 75.).abs() < 1e-3, "{killed:?}: {spin}");
        }
    }
    #[test]
    fn held_objects_and_flagged_props_are_spared() {
        // 300^2 x 10 x 0.1 / 1 = 90000: the 250^2 entry.
        assert_eq!(damage_to_prop("0", [None; 2], false, false), 10.);
        // What the player holds hurts no prop; a held prop's energy goes by its real mass.
        assert_eq!(damage_to_prop("0", [None, Some(20.)], false, false), 0.);
        assert_eq!(damage_to_prop("0", [Some(20.), None], false, false), 0.);
        // SF_PHYSPROP_DONT_TAKE_PHYSICS_DAMAGE.
        assert_eq!(damage_to_prop("2", [None; 2], false, false), 0.);
        assert_eq!(damage_to_prop("6", [None; 2], false, false), 0.);
        // It goes where the model gives the prop health (d1_trainstation_01's crate under the
        // window breaks when the player lands on it), except for an override prop.
        let prop = |class: &str| modkit_core::Entity {
            properties: vec![
                ("classname".into(), class.into()),
                ("spawnflags".into(), "2".into()),
            ],
        };
        let data = |health| modkit_core::PropData {
            health,
            ..Default::default()
        };
        assert!(spared(&prop("prop_physics"), None));
        assert!(spared(&prop("prop_physics"), Some(&data(0.))));
        assert!(!spared(&prop("prop_physics"), Some(&data(1.))));
        assert!(spared(&prop("prop_physics_override"), Some(&data(1.))));
        // The gravity gun's launch counts tenfold, a throw does not.
        assert_eq!(damage_to_prop("0", [None; 2], false, true), 100.);
        assert_eq!(damage_to_prop("0", [None; 2], true, true), 10.);
    }
    #[test]
    fn launched_crate_breaks_on_the_floor_only_with_the_launch_bonus() {
        let crate_ = modkit_core::Entity {
            properties: vec![("physdamagescale".into(), "0".into())],
        };
        // physdamagescale 0 on a prop means the 0.1 default.
        assert_eq!(prop_energy_scale(&crate_, None), 0.1);
        assert_eq!(prop_energy_scale(&crate_, Some("1")), 1.);
        let floor = Impactor::default();
        // A 20 kg crate stopping from 500 u/s on the world: 500^2 x 0.1 = 25000 -> 5,
        // x10 after a gravity gun launch: 50 (wood_crate001a breaks at 30 health).
        let stop = hit(20., 500., 0.);
        assert_eq!(prop_damage(&NPC_TABLE, 20., 0.1, stop, floor), 5.);
        // A gentle 100 u/s landing does nothing.
        assert_eq!(
            prop_damage(&NPC_TABLE, 20., 0.1, hit(20., 100., 0.), floor),
            0.
        );
        // A 1 kg bottle thrown at the crate is capped at 5.
        assert_eq!(
            prop_damage(&NPC_TABLE, 20., 1., hit(20., 0., 0.), hit(1., 1500., 0.)),
            5.
        );
    }

    #[test]
    fn glass_table_breaks_bottles_on_light_drops_and_keeps_its_row_order() {
        let floor = Impactor::default();
        // A 1 kg glass prop (energy scale 0.1) stopping from 100 u/s on the world:
        // 100^2 x 0.1 = 1000 -> the 625 row: 10 (a 10-health Glass.Small bottle breaks),
        // where the NPC table reads nothing.
        let drop = hit(1., 100., 0.);
        assert_eq!(prop_damage(&GLASS_TABLE, 1., 0.1, drop, floor), 10.);
        assert_eq!(prop_damage(&NPC_TABLE, 1., 0.1, drop, floor), 0.);
        // 300 u/s at scale 1: 90000 stops before the 250000 row -> 75; from 250000
        // the lookup runs past the out-of-order 62500 row: 500, never 100.
        assert_eq!(
            prop_damage(&GLASS_TABLE, 1., 1., hit(1., 300., 0.), floor),
            75.
        );
        assert_eq!(
            prop_damage(&GLASS_TABLE, 1., 1., hit(1., 600., 0.), floor),
            500.
        );
        // A lighter-than-1 kg moving object caps glass damage at 10.
        assert_eq!(
            prop_damage(&GLASS_TABLE, 1., 1., hit(1., 0., 0.), hit(0.5, 1500., 0.)),
            10.
        );
        assert!(std::ptr::eq(table_named(Some("glass")), &GLASS_TABLE));
        assert!(std::ptr::eq(table_named(None), &NPC_TABLE));
    }

    #[test]
    fn prop_launched_into_a_wall_queues_launch_damage() {
        use rapier3d::prelude::*;
        const S: f32 = 1. / 39.37;
        // Synthetic scene (not game data): a wall at x 0, a 20 kg prop entity 100 units
        // out flying at it at 1500 u/s, as if launched by the gravity gun.
        let world = World {
            entities: vec![modkit_core::Entity {
                properties: vec![("classname".into(), "prop_physics".into())],
            }],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        let mut physics = crate::physics::Physics::new(&world);
        physics.colliders.insert(
            ColliderBuilder::cuboid(8. * S, 200. * S, 200. * S).translation(Vec3::new(
                -8. * S,
                0.,
                0.,
            )),
        );
        let body = physics.bodies.insert(
            RigidBodyBuilder::dynamic()
                .translation(Vec3::new(100. * S, 0., 0.))
                .linvel(Vec3::new(-1500. * S, 0., 0.))
                .gravity_scale(0.)
                .ccd_enabled(true),
        );
        physics.colliders.insert_with_parent(
            ColliderBuilder::cuboid(16. * S, 16. * S, 4. * S)
                .mass(20.)
                .user_data(1),
            body,
            &mut physics.bodies,
        );
        physics.dynamic.insert(0, body);
        physics.launched.insert(0);
        let mut total = 0.;
        for _ in 0..20 {
            physics.tick(0.015);
            queue_prop_damage(
                &physics.resolved_collisions,
                &world,
                &mut scene,
                &mut physics.launched,
                &mut Default::default(),
                &|_| None,
            );
            total += scene.entity_damage.drain(..).map(|d| d.amount).sum::<f32>();
        }
        assert!(physics.launched.is_empty());
        assert!(total >= 50., "launch damage {total}");
    }
}
