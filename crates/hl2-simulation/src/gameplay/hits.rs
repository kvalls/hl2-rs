//! Stages of the damage paths: what a lethal or splitting hit leaves behind.
use super::{npc_spawn_health, Attacker, Physics, Scene, World};
use crate::projectiles::Damage;
use glam::Vec3;
use modkit_core::{Entity, PropData};

/// BloodColor() of an NPC class (SDK SetBloodColor): red, any other color (drawn with
/// the YellowBlood decal by UTIL_BloodDecalTrace), or None for DONT_BLEED /
/// BLOOD_COLOR_MECH.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BloodColor {
    Red,
    Yellow,
}

pub fn blood_color(class: &str) -> Option<BloodColor> {
    match class {
        "npc_cscanner"
        | "npc_clawscanner"
        | "npc_manhack"
        | "npc_rollermine"
        | "npc_turret_floor"
        | "npc_turret_ceiling"
        | "npc_turret_ground"
        | "npc_combine_camera"
        | "npc_strider"
        | "npc_helicopter"
        | "npc_combinegunship"
        | "npc_combinedropship"
        | "npc_dog"
        | "npc_bullseye"
        | "npc_enemyfinder"
        | "npc_apcdriver" => None,
        "npc_antlion"
        | "npc_antlionguard"
        | "npc_headcrab"
        | "npc_headcrab_fast"
        | "npc_headcrab_black"
        | "npc_headcrab_poison"
        | "npc_zombie"
        | "npc_zombie_torso"
        | "npc_fastzombie"
        | "npc_fastzombie_torso"
        | "npc_poisonzombie"
        | "npc_zombine"
        | "npc_barnacle"
        | "npc_houndeye"
        | "npc_vortigaunt" => Some(BloodColor::Yellow),
        _ => Some(BloodColor::Red),
    }
}

/// CAmmoDef DamageForce of the player's bullet ammo (hl2_gamerules.cpp BULLET_IMPULSE:
/// ft/s x 12 x the grains' mass in kg x 3.5), kg in/s.
pub fn bullet_impulse(ammo_type: &str) -> f32 {
    let impulse = |grains: f32, feet_per_second: f32| {
        let pounds = 0.002285 * grains / 16.;
        feet_per_second * 12. * pounds * 0.453_592 * 3.5
    };
    match ammo_type.to_ascii_lowercase().as_str() {
        "357" => impulse(800., 5000.),
        "buckshot" => impulse(400., 1200.),
        "airboatgun" => impulse(10., 600.),
        "helicoptergun" => impulse(400., 1225.),
        _ => impulse(200., 1225.), // Pistol, SMG1, AR2.
    }
}

/// A prop's prop_data, from its model.
pub fn prop_data_of(world: &World, id: usize) -> Option<&PropData> {
    let entity = world.entities.get(id)?;
    if !source_assets::models::has_prop_data(entity.class()) {
        return None;
    }
    world
        .model_instances
        .iter()
        .find(|i| i.entity == Some(id))
        .and_then(|i| world.model_prop_data.get(&i.asset_key()))
}

/// CPropData::ParsePropData: prop_data's health overrides the keyvalue (not on *_override props);
/// 0 or none is no health, and
/// a plain prop_dynamic does not read the key (CBaseProp::KeyValue).
pub(crate) fn spawn_health(world: &World, entity: &Entity, id: usize) -> Option<f32> {
    prop_health(world, entity, id)
        .or_else(|| {
            let key = entity.get("health")?;
            (entity.class() != "prop_dynamic").then(|| key.trim().parse().ok())?
        })
        .filter(|v| *v > 0.)
}

fn prop_health(world: &World, entity: &Entity, id: usize) -> Option<f32> {
    prop_data_of(world, id)
        .filter(|_| !entity.class().ends_with("_override"))
        .map(|d| d.health)
}

/// Whether damage can break this prop: a prop_physics with health.
/// Health 0 or none is DAMAGE_EVENTS_ONLY (prop_data 0, or a prop_physics with neither prop_data
/// health nor a health keyvalue).
pub(crate) fn breaks(world: &World, entity: &Entity, id: usize) -> bool {
    let class = entity.class();
    let prop = crate::brush_solidity::is_breakable_prop(class);
    if prop_health(world, entity, id) == Some(0.)
        || (prop && spawn_health(world, entity, id).is_none())
    {
        return false;
    }
    prop
}

/// The health a breakable has left: what damage has not taken yet, from its spawn health (40
/// without one). None when damage never breaks it, or it is gone.
pub fn breakable_health(world: &World, scene: &Scene, id: usize) -> Option<f32> {
    let entity = world.entities.get(id)?;
    let state = scene.states.get(id).filter(|s| !s.killed)?;
    if crate::breakables::is_breakable_brush(entity.class()) {
        return crate::breakables::damageable_health(world, scene, id);
    }
    if entity.class().starts_with("npc_") || !breaks(world, entity, id) {
        return None;
    }
    if state.value > 0. {
        return Some(state.value);
    }
    Some(spawn_health(world, entity, id).unwrap_or(40.))
}

/// The rest of OnTakeDamage_Alive: a lethal blast releases the crab (headless, not modeled yet),
/// then ShouldBecomeTorso / BecomeTorso.
pub(super) fn zombie_split(
    scene: &mut Scene,
    entity: &Entity,
    id: usize,
    damage: &Damage,
    amount: f32,
    max: f32,
) {
    let Some(kind) = crate::ai::zombie::Kind::for_class(entity.class()) else {
        return;
    };
    let (origin, health) = (scene.states[id].origin, scene.states[id].value);
    let time = scene.time;
    let roll = |salt| crate::fire::roll(id, time, salt);
    // IsChopped -> DieChopped (Ravenholm's blades): the slicer
    // sound, half the time a live crab, legs and a torso.
    let sliced = kind == crate::ai::zombie::Kind::Classic
        && entity.class() == "npc_zombie"
        && crate::ai::zombie::is_chopped(damage.kind, amount, max, health);
    if sliced {
        let force = damage.direction * (damage.amount * 300.).min(30000.) * (0.85 + 0.3 * roll(11));
        let rolls = [roll(41), roll(42), roll(43), roll(44), roll(45)];
        scene.zombie_chops += 1;
        scene.sounds.push(crate::sounds::SoundRequest {
            origin: Some(origin + Vec3::Z * 36.),
            .."E3_Phystown.Slicer".into()
        });
        scene.crab_releases.push(crate::ai::zombie::CrabRelease {
            entity: id,
            crab_force: force * 0.005,
            chopped: Some(crate::ai::zombie::chopped_forces(force, rolls)),
            live: roll(46) < 0.5,
            sliced: true,
        });
    }
    let (split, headless) = if sliced {
        (crate::ai::zombie::Split::None, false)
    } else {
        crate::ai::zombie::split(
            kind,
            entity.class() != "npc_zombie",
            false,
            (damage.kind, amount, max, health),
            roll(31) < 1. / 3.,
        )
    };
    // CalculateExplosiveDamageForce: the info's damage force.
    let force = damage.direction * (damage.amount * 300.).min(30000.) * (0.85 + 0.3 * roll(11));
    match split {
        crate::ai::zombie::Split::Torso { dies } => {
            scene.zombie_splits.push(crate::ai::zombie::TorsoSplit {
                entity: id,
                legs_force: force * 0.5,
                max_health: max * crate::ai::zombie::TORSO_HEALTH_FACTOR,
                dies: dies.then_some(force),
                ignite: (roll(32) < 0.5).then(|| 5. + 5. * roll(33)),
            });
        }
        crate::ai::zombie::Split::Chopped => {
            scene.zombie_chops += 1;
        }
        crate::ai::zombie::Split::None => {}
    }
    if headless {
        scene.zombie_crab_releases += 1;
        let rolls = [roll(41), roll(42), roll(43), roll(44), roll(45)];
        scene.crab_releases.push(crate::ai::zombie::CrabRelease {
            entity: id,
            crab_force: force * 0.25,
            chopped: (split == crate::ai::zombie::Split::Chopped)
                .then(|| crate::ai::zombie::chopped_forces(force, rolls)),
            live: false,
            sliced: false,
        });
    }
}

/// The death force of an NPC killed by a blast or a projectile.
pub(super) fn npc_death_force(scene: &mut Scene, id: usize, damage: &Damage) {
    // The ragdoll's nudge lands on m_nForceBone: the last trace
    // attack's solid, else the root (the server's default 0).
    let force_point = scene.npc_force_points.get(&id).copied();
    if damage.kind & crate::player_damage::DMG_BLAST != 0 {
        scene.npc_death_blasts.insert(id, damage.amount);
        // CalculateExplosiveDamageForce: the (falloff) damage x
        // ImpulseScale(75, 4), clamped to ImpulseScale(75, 400),
        // x U(0.85, 1.15); CalcDamageForceVector fudges it again:
        // x and y by U(0.85, 1.15), z x 1.15 when it points up.
        let time = scene.time;
        let fudge = |salt| 0.85 + 0.3 * crate::fire::roll(id, time, salt);
        let mut force = damage.direction * (damage.amount * 300.).min(30000.) * fudge(11);
        let scale = fudge(12);
        force.x *= scale;
        force.y *= scale;
        force.z *= if force.z > 0. { 1.15 } else { scale };
        scene.npc_death_forces.insert(id, (force, force_point));
    } else if let Some((force, at)) = scene.npc_hit_forces.remove(&id) {
        // Projectile hits carry their own damage force (bolts).
        scene.npc_death_forces.insert(id, (force, Some(at)));
    }
}

/// CBreakableProp::Break's explosion. `attacker` is the damage's.
pub(crate) fn prop_explosion(
    scene: &mut Scene,
    physics: &Physics,
    entity: &Entity,
    id: usize,
    data: Option<&PropData>,
    attacker: Attacker,
) {
    // The explosion's attacker: m_hLastAttacker, else the physics
    // attacker within 2 s (retail FUN_1021ce50), else this damage's.
    // "Player allies get immunity from barrels exploded by the
    // player."
    let attacker =
        scene
            .prop_attackers
            .get(&id)
            .copied()
            .unwrap_or(match scene.physics_attacker(id, 2.) {
                Attacker::None => attacker,
                physics => physics,
            });
    let key = |k: &str| {
        entity
            .get(k)
            .and_then(|v| v.trim().parse::<f32>().ok())
            .unwrap_or(0.)
    };
    let own = data.filter(|_| !entity.class().ends_with("_override"));
    let explode_damage = own
        .and_then(|d| d.explosive_damage)
        .unwrap_or_else(|| key("ExplodeDamage"));
    let explode_radius = own
        .and_then(|d| d.explosive_radius)
        .unwrap_or_else(|| key("ExplodeRadius"));
    let burst = own.is_some_and(|d| d.break_explode);
    let scale = entity
        .get("modelscale")
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| *v > 0.)
        .unwrap_or(1.);
    if burst {
        // "Find and ignite all NPC's within the radius" around the
        // break origin, after the explosion (the host runs it once
        // the blast damage is applied).
        scene.prop_ignitions.push((
            scene.states[id].origin,
            (explode_radius * scale).trunc(),
            attacker,
        ));
    }
    if explode_damage > 0. || explode_radius > 0. {
        let magnitude = (explode_damage * scale).trunc();
        let radius = (explode_radius * scale).trunc();
        let radius = if radius > 0. {
            radius
        } else {
            (magnitude * 2.5).trunc()
        };
        let center = physics
            .entity_body(id)
            .and_then(|b| physics.center_of_mass(b))
            .unwrap_or(scene.states[id].origin);
        // PROPINTER_PHYSGUN_BREAK_EXPLODE: SF_ENVEXPLOSION_NOSOUND
        // and PropaneTank.Burst instead.
        scene
            .prop_explosions
            .push((center, magnitude, radius, burst, attacker));
    } else if burst {
        // No explode damage: ExplosionCreate(origin, 1, radius)
        // with its sound.
        let center = physics
            .entity_body(id)
            .and_then(|b| physics.center_of_mass(b))
            .unwrap_or(scene.states[id].origin);
        scene
            .prop_explosions
            .push((center, 1., 2., false, attacker));
    }
}

fn break_motion(
    scene: &Scene,
    physics: &Physics,
    id: usize,
) -> (Vec3, glam::Quat, Vec3, Vec3, Vec3) {
    let body = physics.entity_body(id);
    if let (Some(body), Some(state)) = (body, body.and_then(|b| physics.body_state(b))) {
        let angular = state.rotation * (state.local_angular_degrees * std::f32::consts::PI / 180.);
        let center_of_mass = physics.center_of_mass(body).unwrap_or(state.position);
        (
            state.position,
            state.rotation,
            state.velocity,
            angular,
            center_of_mass,
        )
    } else {
        let state = &scene.states[id];
        (
            state.origin,
            state.rotation,
            Vec3::ZERO,
            Vec3::ZERO,
            state.origin,
        )
    }
}

fn brush_bounds_of(world: &World, entity: &Entity) -> Option<(Vec3, Vec3)> {
    entity
        .get("model")
        .and_then(|m| m.strip_prefix('*'))
        .and_then(|n| n.parse::<usize>().ok())
        .and_then(|n| world.brush_models.iter().find(|b| b.id == n))
        .map(|b| (b.mins, b.maxs))
}

/// The pose and motion a broken prop's gibs start from.
pub(crate) fn record_prop_break(world: &World, scene: &mut Scene, physics: &Physics, id: usize) {
    // PropBreakableCreateAll takes the prop's pose and motion.
    if let Some(instance) = world.model_instances.iter().find(|i| i.entity == Some(id)) {
        let (origin, rotation, velocity, angular_velocity, center_of_mass) =
            break_motion(scene, physics, id);
        scene.prop_breaks.push(crate::gibs::PropBreak {
            entity: id,
            model_key: instance.asset_key(),
            origin,
            rotation,
            velocity,
            angular_velocity,
            center_of_mass,
            skin: instance.skin as i32,
            brush_chunks: None,
        });
    } else if let Some((mins, maxs, chunk_set)) = world.entities.get(id).and_then(|entity| {
        Some((
            brush_bounds_of(world, entity)?,
            source_assets::models::brush_chunk_set(entity)?,
        ))
        .map(|((mins, maxs), set)| (mins, maxs, set))
    }) {
        let (origin, rotation, velocity, angular_velocity, _) = break_motion(scene, physics, id);
        let center_of_mass = origin + rotation * ((mins + maxs) * 0.5);
        scene.prop_breaks.push(crate::gibs::PropBreak {
            entity: id,
            model_key: String::new(),
            origin,
            rotation,
            velocity,
            angular_velocity,
            center_of_mass,
            skin: 0,
            brush_chunks: Some((mins, maxs, chunk_set)),
        });
    }
}

/// TakeDamage's PassesDamageFilter refusal (`damage_refused`) with its outputs: a refused
/// player fires OnDamagedByPlayer and OnDamagedByPlayerSquad. A helicopter refuses most kinds of
/// damage before that, and the entity's `damagefilter` after it. True when refused.
pub(super) fn refuse_damage(
    world: &World,
    scene: &mut Scene,
    id: usize,
    (attacker, kind, amount): (Attacker, u32, f32),
) -> bool {
    if scene
        .parts
        .helicopters
        .refuses(id, (attacker, kind, amount))
    {
        return true;
    }
    if (world.entities.get(id)).is_some_and(crate::bullseyes::takes_no_damage) {
        return true;
    }
    if damage_refused(world, scene, id, attacker) {
        if attacker == Attacker::Player {
            damaged_by_player(scene, id);
        }
        return true;
    }
    !scene.passes_damage_filter(world, id, attacker, kind)
}

/// It counts as being harmed by the player's squad too.
fn damaged_by_player(scene: &mut Scene, id: usize) {
    scene.fire(id, "OnDamagedByPlayer", usize::MAX);
    scene.fire(id, "OnDamagedByPlayerSquad", usize::MAX);
}

/// The outputs of whatever just lost health. An NPC's (CAI_BaseNPC::OnTakeDamage_Alive) come once
/// a tick, however many pellets hit it, and two more with them when the player did it; every hit
/// that leaves it half of its health or less fires OnHalfHealth.
pub(super) fn fire_damaged(world: &World, scene: &mut Scene, id: usize) {
    let mut reports = (scene.npc_damage.iter()).filter(|report| report.victim == id);
    let Some(first) = reports.next() else {
        scene.fire(id, "OnDamaged", usize::MAX);
        return;
    };
    let (by_player, again) = (first.by_player, reports.next().is_some());
    if !again {
        scene.fire(id, "OnDamaged", usize::MAX);
        if by_player {
            damaged_by_player(scene, id);
        }
    }
    let half = super::npc_max_health(scene, &world.entities[id], id) / 2.;
    if scene.states[id].value <= half {
        scene.fire(id, "OnHalfHealth", usize::MAX);
    }
}

impl super::HitSource {
    /// Who fired `shot`: an NPC, or the player at a mounted gun.
    pub fn of(shot: &crate::npc_weapons::NpcShot) -> Self {
        let npc = Some(shot.attacker).filter(|id| *id != usize::MAX);
        Self {
            player: npc.is_none(),
            npc,
            origin: shot.origin,
        }
    }
}

/// How far along an NPC's bullet meets the player, before anything else in its way. The chopper's
/// pass him by once a burst has hit him often enough.
pub(super) fn meets_player(
    scene: &Scene,
    shot: &crate::npc_weapons::NpcShot,
    player: Option<f32>,
    world: f32,
) -> Option<f32> {
    // The player at a mounted gun does not shoot himself.
    let spared =
        shot.attacker == usize::MAX || scene.parts.helicopters.spares_player(shot.attacker);
    player.filter(|t| *t < world && !spared)
}

/// An NPC's bullet hits the player: what it takes of him. The chopper's rounds do him another
/// damage than NPCs (AMMO_INTERPRET_PLRDAMAGE_AS_DAMAGE_TO_PLAYER), and it counts them.
pub(super) fn strike_player(scene: &mut Scene, shot: &crate::npc_weapons::NpcShot) -> f32 {
    scene.parts.helicopters.struck_player(shot.attacker);
    if shot.ammo_type == "HelicopterGun" {
        return scene.skill.get("sk_npc_dmg_helicopter_to_plr", 3.);
    }
    shot.gun.map_or(shot.damage, |gun| gun.player_damage)
}

/// Whether an NPC's bullet hit an NPC, who then remembers him; the player's hits are reported on
/// their own.
pub(super) fn by_an_npc(world: &World, shot: &crate::npc_weapons::NpcShot, struck: usize) -> bool {
    let struck = world.entities.get(struck);
    shot.attacker != usize::MAX && struck.is_some_and(|e| e.class().starts_with("npc_"))
}

/// Whether a hit on it is an NPC's. A dropship takes them like a thing: all it does with them is
/// to pass them on to its load.
pub(super) fn is_flesh(entity: &Entity) -> bool {
    let class = entity.class();
    class.starts_with("npc_") && class != crate::ai::dropship::CLASS
}

/// A bullet or club's damage kind.
pub(super) fn bullet_kind(ammo_type: &str, melee: bool) -> u32 {
    use crate::player_damage::{DMG_AIRBOAT, DMG_BUCKSHOT, DMG_BULLET, DMG_CLUB};
    if melee {
        DMG_CLUB
    } else if ammo_type.eq_ignore_ascii_case("AirboatGun") {
        DMG_AIRBOAT
    } else if ammo_type.eq_ignore_ascii_case("Buckshot") {
        DMG_BULLET | DMG_BUCKSHOT
    } else {
        DMG_BULLET
    }
}

/// A bullet's or a club's hit for the AI's OnTakeDamage_Alive, with its damage force, and the
/// victim's OnDamaged output.
pub(super) fn report_hit(
    world: &World,
    scene: &mut Scene,
    id: usize,
    by_player: bool,
    (damage, force): (f32, Vec3),
    club: bool,
) {
    let report = crate::entities::NpcDamage::hit(id, by_player, damage, force, club);
    scene.npc_damage.push(report);
    fire_damaged(world, scene, id);
}

/// A club hit takes all of a barnacle's health, and half as much again from a manhack
/// (CNPC_Manhack::OnTakeDamage_Alive: crowbar duels take two hits).
pub(super) fn club_damage(e: &Entity, melee: bool, health: f32, damage: f32) -> f32 {
    match e.class() {
        "npc_barnacle" if melee => health,
        "npc_manhack" if melee => damage * crate::ai::manhack::CLUB_SHARE,
        _ => damage,
    }
}
/// Takes a dead entity out of the world. A barnacle stays on its ceiling as a corpse and plays
/// its own death, a camera retracts, and a scanner's body stays until its dive or its gibs end it.
pub(super) fn remove_killed(scene: &mut Scene, e: &Entity, id: usize) {
    if matches!(
        e.class(),
        "npc_barnacle" | "npc_combine_camera" | "npc_cscanner" | "npc_helicopter" | "npc_manhack"
    ) {
        scene.states[id].corpse = true;
    } else {
        scene.remove_entity(id);
    }
}
/// A killed entity's flame ends; an NPC's passes to its corpse.
pub(crate) fn flame_out(scene: &mut Scene, id: usize, origin: Vec3, npc: bool) {
    if npc {
        let now = scene.time;
        scene.fires.burn_corpse(id, origin, now);
    }
    scene.fires.extinguish(id, origin);
}

/// A bullet kill's flame and crab. The tuples are the damage and force, then whether it was
/// melee and a headshot.
pub(super) fn bullet_crab_release(
    scene: &mut Scene,
    e: &Entity,
    id: usize,
    (damage, force): (f32, Vec3),
    (melee, headshot): (bool, bool),
) {
    let origin = scene.states[id].origin;
    flame_out(scene, id, origin, true);
    // ShouldReleaseHeadcrab for a bullet kill of a classic or poison zombie (or a
    // torso): CNPC_BaseZombie's, with the class's GetHeadcrabClassname/Model.
    if !melee
        && matches!(
            crate::ai::zombie::Kind::for_class(e.class()),
            Some(crate::ai::zombie::Kind::Classic | crate::ai::zombie::Kind::Poison)
        )
    {
        let max = super::npc_max_health(scene, e, id);
        let threshold = (damage / max.max(1e-6)).min(1.);
        let release = crate::ai::zombie::bullet_release(headshot, threshold);
        if release != crate::ai::zombie::BulletRelease::No {
            scene.zombie_crab_releases += 1;
            scene.crab_releases.push(crate::ai::zombie::CrabRelease {
                entity: id,
                crab_force: force * 0.25,
                chopped: None,
                live: release == crate::ai::zombie::BulletRelease::Immediate,
                sliced: false,
            });
        }
    }
}

/// The TraceAttack of the scanners, the manhack and the strider: a bullet glances off with sparks
/// and a whine, over the surface's own impact. A strider's ricochet has conditions not modeled yet.
fn ricochet(scene: &mut Scene, class: &str, hit: &crate::physics::RayHit, melee: bool) {
    let armored = matches!(
        class,
        "npc_cscanner" | "npc_clawscanner" | "npc_manhack" | "npc_strider"
    );
    if melee || !armored {
        return;
    }
    scene.impact_effects.push(crate::projectiles::Effect {
        id: 0,
        magnitude: 1.,
        kind: crate::projectiles::EffectKind::MetalSpark,
        position: hit.position,
        normal: hit.normal,
        at: scene.time,
        radius: 0.,
    });
    scene.sounds.push(crate::sounds::SoundRequest {
        origin: Some(hit.position),
        ..crate::impacts::RICOCHET_SOUND.into()
    });
}

/// TraceAttack's record of where an NPC was hit, for its death force and ragdoll.
pub(super) fn record_hit_location(
    scene: &mut Scene,
    (id, class): (usize, &str),
    hit: &crate::physics::RayHit,
    melee: bool,
) {
    ricochet(scene, class, hit, melee);
    scene.npc_force_points.insert(id, hit.position);
    scene.npc_hit_groups.insert(id, hit.hitgroup);
    match hit.bone {
        Some(bone) => scene.npc_force_bones.insert(id, bone),
        None => scene.npc_force_bones.remove(&id),
    };
}

/// A bullet or club's damage to a breakable, through the shared entity damage path. `at` is the
/// direction and the hit position.
pub(super) fn entity_damage(
    id: usize,
    amount: f32,
    kind: u32,
    (direction, origin): (Vec3, Vec3),
    attacker: Attacker,
) -> Damage {
    Damage {
        target: crate::projectiles::DamageTarget::Entity(id),
        amount,
        kind,
        dissolve: false,
        direction,
        origin,
        attacker,
    }
}

/// The player's side of `damage_refused` (bullets and clubs: no impact for a friend).
pub fn player_damage_refused(world: &World, scene: &Scene, id: usize) -> bool {
    damage_refused(world, scene, id, Attacker::Player)
}

/// MyCombatCharacterPointer: the player and live NPCs.
pub(crate) fn is_character(world: &World, scene: &Scene, attacker: Attacker) -> bool {
    match attacker {
        Attacker::Player => true,
        Attacker::Entity(id) => {
            world
                .entities
                .get(id)
                .is_some_and(|e| e.class().starts_with("npc_"))
                && scene.states.get(id).is_some_and(|s| !s.killed)
        }
        Attacker::None => false,
    }
}

/// CAI_BaseNPC::PassesDamageFilter's friendly rule: NPCs with bits_CAP_FRIENDLY_DMG_IMMUNE
/// refuse damage from another character that likes them.
pub fn damage_refused(world: &World, scene: &Scene, id: usize, attacker: Attacker) -> bool {
    use crate::ai::relationships::{classify, Class, Disposition, Relationships};
    let Some(entity) = world.entities.get(id) else {
        return false;
    };
    let immune = matches!(
        entity.class(),
        "npc_citizen"
            | "npc_alyx"
            | "npc_barney"
            | "npc_vortigaunt"
            | "npc_fisherman"
            | "npc_kleiner"
            | "npc_eli"
            | "npc_mossman"
            | "npc_monk"
            | "npc_breen"
            | "npc_gman"
            | "npc_dog"
            | "npc_magnusson"
    );
    if !immune || !is_character(world, scene, attacker) {
        return false;
    }
    let precriminal =
        scene.globals.is_on("gordon_precriminal") || scene.globals.is_on("citizens_passive");
    let subject = match attacker {
        Attacker::Player if scene.player_hurts_friendlies => return false,
        Attacker::Entity(a) if a == id => return false,
        Attacker::Entity(a) => classify(world.entities[a].class(), precriminal),
        _ => Class::Player,
    };
    let class = classify(entity.class(), precriminal);
    subject != Class::None && Relationships::default().get(subject, class).0 == Disposition::LI
}

/// An NPC hit before its health was set starts from the spawn health.
pub(super) fn ensure_health(scene: &mut Scene, e: &Entity, id: usize) {
    if scene.states[id].value <= 0. {
        scene.states[id].value = npc_spawn_health(scene, e);
    }
}

/// CBreakableProp::Break -> PhysBreakSound: the surfaceprop's break cue from the world at the
/// prop (it is about to be removed).
pub(crate) fn break_sound(world: &World, scene: &mut Scene, physics: &Physics, id: usize) {
    let instance_surfaceprop = || {
        world
            .model_instances
            .iter()
            .find(|i| i.entity == Some(id))
            .and_then(|i| world.model_physics.get(&i.asset_key()))
            .map(|solid| solid.surfaceprop.as_str())
    };
    let material_sound = physics
        .prop_materials
        .get(&id)
        .map(String::as_str)
        .or_else(instance_surfaceprop)
        .and_then(|prop| world.surface_materials.get(&prop.to_ascii_lowercase()))
        .and_then(|m| m.break_sound.as_deref());
    let Some(name) = material_sound.or_else(|| {
        world
            .entities
            .get(id)
            .and_then(source_assets::models::brush_break_sound)
    }) else {
        return;
    };
    let origin = physics.entity_pose(id).map(|(p, _)| p).unwrap_or_else(|| {
        let state = &scene.states[id];
        world
            .entities
            .get(id)
            .and_then(|e| brush_bounds_of(world, e))
            .map_or(state.origin, |(mins, maxs)| {
                state.origin + state.rotation * ((mins + maxs) * 0.5)
            })
    });
    scene.sounds.push(crate::sounds::SoundRequest {
        origin: Some(origin),
        ..name.into()
    });
}

/// A hit on an object that `damagetoenablemotion` holds: it moves when its health is below that,
/// as it always is for what never breaks (CPhysicsProp::OnTakeDamage). What the damage itself takes
/// is looked at when the scene's orders are carried out.
pub(crate) fn wake_on_damage(world: &World, scene: &Scene, physics: &mut Physics, id: usize) {
    if physics.is_motion_disabled(id) {
        let health = breakable_health(world, scene, id).unwrap_or(0.);
        physics.start_by_damage(id, health);
    }
}

/// Applies `CNPC_BaseZombie::OnTakeDamage_Alive` fire cap/ignition and scorch darkening.
/// Returns `false` if the hit was ignored (already burning from another flame).
pub(super) fn apply_zombie_fire_damage(
    scene: &mut Scene,
    entity: &Entity,
    id: usize,
    amount: f32,
    kind: u32,
    max: f32,
) -> bool {
    match scene.fires.zombie_damage(id, amount, kind, max, scene.time) {
        None => return false,
        Some(true) => {
            let center = scene.states[id].origin + Vec3::Z * 36.;
            let roll = crate::fire::roll_public(id, scene.time);
            if scene.fires.ignite(
                id,
                crate::fire::Interactions {
                    flammable: true,
                    ..Default::default()
                },
                100.,
                16.,
                center,
                scene.time,
            ) {
                scene.states[id].value = scene.states[id].value.min(5. * (10. + 4. * roll - 2.));
            }
        }
        Some(false) => {}
    }
    if kind & crate::player_damage::DMG_BURN != 0 {
        crate::entities::scorch(&mut scene.render_colors, entity, id, 8, 50);
    }
    true
}

/// Completes an NPC hit death (death output/log, death impulse, crab release, body disable).
pub(super) fn finish_npc_hit_death(
    scene: &mut Scene,
    physics: &mut Physics,
    entity: &Entity,
    id: usize,
    attacker: Attacker,
    (damage, push, hit_position): (f32, Vec3, Vec3),
    (melee, headshot): (bool, bool),
) {
    scene.fire(id, "OnDeath", attacker.activator());
    scene.record_npc_death(id, attacker);
    scene
        .npc_death_forces
        .insert(id, (push, Some(hit_position)));
    bullet_crab_release(scene, entity, id, (damage, push), (melee, headshot));
    remove_killed(scene, entity, id);
    physics.set_entity(
        id,
        scene.states[id].origin,
        scene.states[id].rotation,
        false,
    );
}
