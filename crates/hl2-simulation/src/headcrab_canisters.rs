//! `env_headcrabcanister` (Source SDK `game/server/hl2/env_headcrabcanister.cpp` +
//! `game/shared/hl2/env_headcrabcanister_shared.cpp`): a parametric flight from the sky
//! entry point to a traced impact point, an explosive landing, the `open` hatch sequence,
//! and headcrabs leaving one by one. Inputs queue on `Scene::canister_inputs` and run in
//! [`tick`] with physics; crab spawns queue as `CrabRequest`s for the host's maker creation
//! flow. Deferred (recorded in docs/DESIGN.md): the skybox flight phase, smoke trails, the
//! broken-model swap and landed collision, the player velocity impulse, and the parented
//! CrawlFromCanister.
use crate::entities::{named, number, Scene, State};
use crate::physics::Physics;
use crate::projectiles::{Attacker, Damage, DamageTarget};
use crate::sounds::{PatchOp, SoundRequest};
use glam::{Quat, Vec3};
use modkit_core::World;
use std::collections::BTreeMap;

pub const SF_NO_IMPACT_SOUND: u32 = 0x1;
pub const SF_NO_LAUNCH_SOUND: u32 = 0x2;
pub const SF_START_IMPACTED: u32 = 0x1000;
pub const SF_LAND_AT_INITIAL_POSITION: u32 = 0x2000;
pub const SF_WAIT_FOR_INPUT_TO_OPEN: u32 = 0x4000;
pub const SF_WAIT_FOR_INPUT_TO_SPAWN_HEADCRABS: u32 = 0x8000;
pub const SF_NO_SMOKE: u32 = 0x10000;
pub const SF_NO_SHAKE: u32 = 0x20000;
pub const SF_REMOVE_ON_IMPACT: u32 = 0x40000;
pub const SF_NO_IMPACT_EFFECTS: u32 = 0x80000;

const HEADCRAB_CLASSES: [&str; 3] = ["npc_headcrab", "npc_headcrab_fast", "npc_headcrab_poison"];
/// SDK ROTATION_SPEED: the canister spins about its local X axis in flight.
const ROTATION_SPEED: f32 = 90.0;
/// SDK ENV_HEADCRABCANISTER_INCOMING_SOUND_TIME.
const INCOMING_SOUND_TIME: f32 = 1.0;
/// Detonate damage falloff (SDK INNER_RADIUS_FRACTION).
const INNER_RADIUS_FRACTION: f32 = 0.25;
/// sk_env_headcrabcanister_shake_* defaults (skill.cfg carries no override read here).
const SHAKE_AMPLITUDE: f32 = 50.0;
const SHAKE_RADIUS: f32 = 1024.0;

/// One headcrab for the host to create at the canister's `headcrab` attachment.
#[derive(Clone, Debug)]
pub struct CrabRequest {
    pub canister: usize,
    pub class: &'static str,
    pub origin: Vec3,
    pub yaw: f32,
}

#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Diagnostics {
    pub launched: u32,
    pub detonated: u32,
    pub crabs: u32,
    pub missing_launch_position: u32,
    pub missing_template: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Dormant,
    Flying,
    Landed,
    Done,
}

/// Parametric flight course (SDK CEnvHeadcrabCanisterShared).
#[derive(Clone)]
enum Course {
    /// Straight line: position = start + direction * speed * t.
    Straight { start: Vec3, direction: Vec3 },
    /// Solved parabola from a launch position: constant horizontal velocity,
    /// ballistic Z reaching the impact point at FlightTime.
    Parabola {
        start: Vec3,
        horiz_dir: Vec3,
        horiz_speed: f32,
        initial_z_speed: f32,
        z_accel: f32,
    },
}

#[derive(Clone)]
struct Canister {
    flags: u32,
    phase: Phase,
    launched: bool,
    landed: bool,
    opened: bool,
    detonated: bool,
    incoming_started: bool,
    want_crabs: bool,
    impact: Vec3,
    course: Option<Course>,
    start_rotation: Quat,
    launch_time: f64,
    flight_time: f32,
    flight_speed: f32,
    damage: f32,
    damage_radius: f32,
    headcrab_type: usize,
    headcrabs_left: i32,
    next_crab_at: Option<f64>,
    open_done_at: Option<f64>,
    finish_open_pending: bool,
    radius: f32,
}

/// All `env_headcrabcanister` states by entity id.
#[derive(Default)]
pub struct HeadcrabCanisters {
    canisters: BTreeMap<usize, Canister>,
    pub requests: Vec<CrabRequest>,
    pub diagnostics: Diagnostics,
    seed: u64,
}

impl HeadcrabCanisters {
    /// Scan the map's canisters. Dormant ones start invisible (SDK sets no model until
    /// launch); START_IMPACTED ones are landed and finish opening on the first tick.
    pub fn new(world: &World, states: &mut [State]) -> Self {
        let mut out = HeadcrabCanisters {
            seed: 0x2545_f491_4f6c_dd1d,
            ..Default::default()
        };
        for (id, e) in world.entities.iter().enumerate() {
            if e.class() != "env_headcrabcanister" {
                continue;
            }
            let flags = number(e, "spawnflags", 0.) as u32;
            let started_impacted = flags & SF_START_IMPACTED != 0;
            if !started_impacted {
                states[id].visible = false;
            }
            out.canisters.insert(
                id,
                Canister {
                    flags,
                    phase: if started_impacted {
                        Phase::Landed
                    } else {
                        Phase::Dormant
                    },
                    launched: started_impacted,
                    landed: started_impacted,
                    opened: false,
                    detonated: started_impacted,
                    incoming_started: started_impacted,
                    want_crabs: false,
                    impact: e.origin(),
                    course: None,
                    start_rotation: states[id].rotation,
                    launch_time: 0.,
                    flight_time: number(e, "FlightTime", 0.),
                    flight_speed: number(e, "FlightSpeed", 0.),
                    damage: number(e, "Damage", 0.),
                    damage_radius: number(e, "DamageRadius", 0.),
                    headcrab_type: (number(e, "HeadcrabType", 0.) as i32).clamp(0, 2) as usize,
                    headcrabs_left: number(e, "HeadcrabCount", 0.) as i32,
                    next_crab_at: None,
                    open_done_at: None,
                    finish_open_pending: started_impacted,
                    radius: canister_radius(world, id),
                },
            );
        }
        out
    }

    fn random(&mut self, low: f32, high: f32) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        low + (self.seed >> 40) as f32 / (1u64 << 24) as f32 * (high - low)
    }

    fn sound(scene: &mut Scene, id: usize, name: &str, origin: Vec3) {
        scene.sounds.push(SoundRequest {
            origin: Some(origin),
            emitter: Some(crate::sounds::entity_emitter(id)),
            ..name.into()
        });
    }

    /// SDK InputFireCanister + PlaceCanisterInWorld (world courses only).
    fn fire_canister(&mut self, world: &World, scene: &mut Scene, physics: &Physics, id: usize) {
        let Some(canister) = self.canisters.get_mut(&id) else {
            return;
        };
        if canister.launched {
            return;
        }
        canister.launched = true;
        if canister.flags & SF_START_IMPACTED != 0 {
            canister.want_crabs = true;
            if canister.opened {
                canister.next_crab_at = Some(scene.time + 0.01);
            }
            return;
        }
        let entity = &world.entities[id];
        let state = &scene.states[id];
        let (origin, rotation) = (state.origin, state.rotation);
        let forward = rotation * Vec3::X;
        let launch_name = entity
            .get("LaunchPositionName")
            .map(str::trim)
            .filter(|n| !n.is_empty());
        let (course, impact) = if let Some(name) = launch_name {
            let Some(launch_id) = named(world, name) else {
                self.diagnostics.missing_launch_position += 1;
                scene.states[id].killed = true;
                return;
            };
            let start = scene.states[launch_id].origin;
            let impact = origin;
            (
                parabola_course(start, impact, -forward, canister.flight_time),
                impact,
            )
        } else {
            let impact = if canister.flags & SF_LAND_AT_INITIAL_POSITION != 0 {
                origin
            } else {
                trace_end(physics, origin, -forward * 10000., id)
            };
            let entry = trace_end(physics, origin + forward * 100., forward * 9900., id);
            let delta = (entry - impact).normalize_or_zero();
            let start = impact + delta * (canister.flight_time * canister.flight_speed);
            (
                Course::Straight {
                    start,
                    direction: -forward,
                },
                impact,
            )
        };
        let no_launch_sound = {
            let canister = self.canisters.get_mut(&id).unwrap();
            canister.course = Some(course);
            canister.impact = impact;
            canister.launch_time = scene.time;
            canister.start_rotation = rotation;
            canister.phase = Phase::Flying;
            canister.flags & SF_NO_LAUNCH_SOUND != 0
        };
        scene.states[id].visible = true;
        self.diagnostics.launched += 1;
        if !no_launch_sound {
            Self::sound(scene, id, "HeadcrabCanister.LaunchSound", origin);
        }
        scene.fire(id, "OnLaunched", id);
    }

    /// The SDK parametric position/rotation at flight time `t` (spin about local X).
    fn flight_pose(canister: &Canister, t: f32) -> (Vec3, Quat) {
        let t = t.min(canister.flight_time);
        let position = match &canister.course {
            Some(Course::Straight { start, direction }) => {
                *start + *direction * canister.flight_speed * t
            }
            Some(Course::Parabola {
                start,
                horiz_dir,
                horiz_speed,
                initial_z_speed,
                z_accel,
            }) => {
                let mut p = *start + *horiz_dir * horiz_speed * t;
                p.z += initial_z_speed * t + 0.5 * z_accel * t * t;
                p
            }
            None => Vec3::ZERO,
        };
        let spin = Quat::from_axis_angle(Vec3::X, (t * ROTATION_SPEED).to_radians());
        (position, canister.start_rotation * spin)
    }

    /// SDK TestForCollisionsAgainstWorld: spherical blast damage/force at the impact.
    fn detonate(
        &mut self,
        world: &World,
        scene: &mut Scene,
        physics: &mut Physics,
        id: usize,
        player_feet: Vec3,
    ) {
        let canister = self.canisters[&id].clone();
        let impact = canister.impact;
        let (damage, radius) = (canister.damage, canister.damage_radius);
        self.diagnostics.detonated += 1;
        scene.fire(id, "OnImpacted", id);
        if canister.flags & SF_NO_IMPACT_SOUND == 0 {
            Self::sound(scene, id, "HeadcrabCanister.Explosion", impact);
        }
        if radius > 0. {
            let inv = 1.0 / (radius * (INNER_RADIUS_FRACTION - 1.0));
            let inv2 = inv * inv;
            for target in 0..world.entities.len() {
                if target == id || scene.states[target].killed {
                    continue;
                }
                let spot = scene.states[target].origin;
                let distance = spot.distance(impact);
                if distance > radius {
                    continue;
                }
                let raw_scale = distance - radius;
                let scale = (raw_scale * raw_scale * inv2).min(1.);
                let dir = (spot - impact).normalize_or_zero();
                if let Some(body) = physics.entity_body(target) {
                    let mass = physics.entity_mass(target).unwrap_or(1.);
                    let _ = body;
                    physics.impulse_at(target, dir * (mass * 750.0 * scale / 39.37), spot);
                }
                if damage != 0. {
                    scene.entity_damage.push(Damage {
                        target: DamageTarget::Entity(target),
                        amount: damage * scale,
                        kind: crate::player_damage::DMG_BLAST,
                        dissolve: false,
                        direction: dir,
                        origin: impact,
                        attacker: Attacker::Entity(id),
                    });
                }
            }
            let player_spot = player_feet + Vec3::Z * 36.;
            let distance = player_spot.distance(impact);
            if distance <= radius && damage != 0. {
                let raw_scale = distance - radius;
                let scale = (raw_scale * raw_scale * inv2).min(1.);
                scene.entity_damage.push(Damage {
                    target: DamageTarget::Player,
                    amount: damage * scale,
                    kind: crate::player_damage::DMG_BLAST,
                    dissolve: false,
                    direction: (player_spot - impact).normalize_or_zero(),
                    origin: impact,
                    attacker: Attacker::Entity(id),
                });
            }
        }
        if canister.flags & SF_NO_SHAKE == 0 {
            scene.shakes.start(
                impact,
                (SHAKE_AMPLITUDE, 150.0, 1.0, SHAKE_RADIUS),
                player_feet,
                scene.time,
            );
        }
    }

    fn landed(&mut self, world: &World, scene: &mut Scene, id: usize) {
        let (impact, wait_open) = {
            let canister = self.canisters.get_mut(&id).unwrap();
            canister.landed = true;
            canister.phase = Phase::Landed;
            (
                canister.impact,
                canister.flags & SF_WAIT_FOR_INPUT_TO_OPEN != 0,
            )
        };
        scene.states[id].origin = impact;
        // SDK SetLanded swaps to the broken model.
        scene
            .model_swaps
            .insert(id, "models/props_combine/headcrabcannister01b.mdl".into());
        Self::sound(scene, id, "HeadcrabCanister.AfterLanding", impact);
        let mut landing: SoundRequest = "HeadcrabCanister.AfterLanding".into();
        landing.origin = Some(impact);
        landing.emitter = Some(crate::sounds::entity_emitter(id));
        landing.patch = Some(PatchOp::Play {
            volume: 1.0,
            pitch: 1.0,
        });
        scene.sounds.push(landing);
        if !wait_open {
            self.begin_open(world, scene, id);
        }
    }

    /// Play the `open` sequence; finishing is timed by its clip length.
    fn begin_open(&mut self, world: &World, scene: &mut Scene, id: usize) {
        let canister = self.canisters.get_mut(&id).unwrap();
        if canister.opened || canister.open_done_at.is_some() {
            return;
        }
        scene.animate(world, id, "open", false);
        let duration = open_duration(world, id);
        self.canisters.get_mut(&id).unwrap().open_done_at = Some(scene.time + f64::from(duration));
    }

    /// SDK CanisterFinishedOpening: `idle_open`, OnOpened, then crabs after 3 s unless
    /// the map gates them behind inputs.
    fn finish_opening(&mut self, world: &World, scene: &mut Scene, id: usize) {
        let canister = self.canisters.get_mut(&id).unwrap();
        if canister.opened {
            return;
        }
        canister.opened = true;
        canister.finish_open_pending = false;
        canister.open_done_at = None;
        scene.animate(world, id, "idle_open", true);
        scene.fire(id, "OnOpened", id);
        let canister = self.canisters.get_mut(&id).unwrap();
        if canister.want_crabs {
            canister.next_crab_at = Some(scene.time + 0.01);
        } else if canister.flags & SF_START_IMPACTED == 0
            && canister.flags & SF_WAIT_FOR_INPUT_TO_SPAWN_HEADCRABS == 0
            && canister.headcrabs_left > 0
        {
            canister.next_crab_at = Some(scene.time + 3.0);
        }
    }

    fn start_spawning(&mut self, scene: &Scene, id: usize, delay: f64) {
        if let Some(canister) = self.canisters.get_mut(&id) {
            if !canister.landed || canister.headcrabs_left <= 0 {
                return;
            }
            canister.want_crabs = true;
            if canister.opened {
                canister.next_crab_at = Some(scene.time + delay);
            }
        }
    }

    fn spawn_due_crabs(&mut self, world: &World, scene: &mut Scene, id: usize) {
        let canister = &self.canisters[&id];
        let Some(at) = canister.next_crab_at else {
            return;
        };
        if scene.time < at || canister.headcrabs_left <= 0 {
            return;
        }
        let origin = scene
            .attachment_frames(world, id, &["headcrab"])
            .first()
            .and_then(|f| *f)
            .map_or(scene.states[id].origin + Vec3::Z * 24., |m| {
                m.w_axis.truncate()
            });
        let yaw = {
            let (_, yaw, _) = scene.states[id].rotation.to_euler(glam::EulerRot::ZYX);
            yaw.to_degrees()
        };
        let class = HEADCRAB_CLASSES[canister.headcrab_type];
        self.requests.push(CrabRequest {
            canister: id,
            class,
            origin,
            yaw,
        });
        self.diagnostics.crabs += 1;
        let delay = self.random(1.0, 2.0);
        let canister = self.canisters.get_mut(&id).unwrap();
        canister.headcrabs_left -= 1;
        canister.next_crab_at = if canister.headcrabs_left > 0 {
            Some(scene.time + f64::from(delay))
        } else {
            None
        };
    }

    fn input(
        &mut self,
        world: &World,
        scene: &mut Scene,
        physics: &Physics,
        id: usize,
        input: &str,
    ) {
        match input {
            "firecanister" => self.fire_canister(world, scene, physics, id),
            "opencanister" => {
                if let Some(c) = self.canisters.get(&id) {
                    if c.landed && !c.opened && c.flags & SF_WAIT_FOR_INPUT_TO_OPEN != 0 {
                        self.begin_open(world, scene, id);
                    }
                }
            }
            "spawnheadcrabs" => {
                if let Some(c) = self.canisters.get(&id) {
                    if c.landed && c.opened && c.flags & SF_WAIT_FOR_INPUT_TO_SPAWN_HEADCRABS != 0 {
                        self.start_spawning(scene, id, 0.01);
                    }
                }
            }
            _ => {}
        }
    }

    fn tick_one(
        &mut self,
        world: &World,
        scene: &mut Scene,
        physics: &mut Physics,
        player_feet: Vec3,
        id: usize,
    ) {
        if self.canisters[&id].finish_open_pending {
            // Pre-landed at spawn: the broken model from the first tick (SDK Landed).
            scene
                .model_swaps
                .insert(id, "models/props_combine/headcrabcannister01b.mdl".into());
            self.finish_opening(world, scene, id);
        }
        if let Some(at) = self.canisters[&id].open_done_at {
            if scene.time >= at {
                self.finish_opening(world, scene, id);
            }
        }
        self.spawn_due_crabs(world, scene, id);
        let canister = self.canisters[&id].clone();
        if canister.phase != Phase::Flying {
            return;
        }
        let t = (scene.time - canister.launch_time) as f32;
        let (position, rotation) = Self::flight_pose(&canister, t);
        let previous = scene.states[id].origin;
        // Swept strike (SDK TestForCollisionsAgainstEntities, first hit per tick here).
        if let Some(hit) = physics.projectile_ray(previous, position, &[id]) {
            let dir = canister.flight_direction();
            let mass = physics.entity_mass(hit.entity).unwrap_or(1.);
            physics.impulse_at(hit.entity, dir * (mass * 750.0 / 39.37 * 0.2), hit.position);
            if canister.damage != 0. {
                scene.entity_damage.push(Damage {
                    target: DamageTarget::Entity(hit.entity),
                    amount: canister.damage,
                    kind: crate::player_damage::DMG_BLAST,
                    dissolve: false,
                    direction: dir,
                    origin: hit.position,
                    attacker: Attacker::Entity(id),
                });
            }
        }
        if t >= canister.flight_time {
            if !self.canisters[&id].detonated {
                self.detonate(world, scene, physics, id, player_feet);
                self.canisters.get_mut(&id).unwrap().detonated = true;
            }
            if self.canisters[&id].flags & SF_REMOVE_ON_IMPACT != 0 {
                scene.states[id].visible = false;
                self.canisters.get_mut(&id).unwrap().phase = Phase::Done;
            } else {
                self.landed(world, scene, id);
            }
            return;
        }
        scene.states[id].origin = position;
        scene.states[id].rotation = rotation;
        if !canister.incoming_started && canister.flags & SF_NO_IMPACT_SOUND == 0 {
            let dist_sq = (INCOMING_SOUND_TIME * canister.flight_speed).powi(2);
            if position.distance_squared(canister.impact) <= dist_sq {
                Self::sound(scene, id, "HeadcrabCanister.IncomingSound", position);
                self.canisters.get_mut(&id).unwrap().incoming_started = true;
            }
        }
        if !self.canisters[&id].detonated
            && position.distance_squared(canister.impact) < canister.radius * canister.radius
        {
            self.detonate(world, scene, physics, id, player_feet);
            self.canisters.get_mut(&id).unwrap().detonated = true;
        }
    }

    fn tick(
        &mut self,
        world: &World,
        scene: &mut Scene,
        physics: &mut Physics,
        player_feet: Vec3,
        _dt: f32,
    ) {
        for (id, input) in std::mem::take(&mut scene.canister_inputs) {
            self.input(world, scene, physics, id, &input);
        }
        let ids: Vec<usize> = self.canisters.keys().copied().collect();
        for id in ids {
            self.tick_one(world, scene, physics, player_feet, id);
        }
    }
}

/// One host tick of `env_headcrabcanister` (after the scene tick's inputs).
pub fn tick(world: &World, scene: &mut Scene, physics: &mut Physics, player_feet: Vec3, dt: f32) {
    let mut canisters = std::mem::take(&mut scene.canisters);
    canisters.tick(world, scene, physics, player_feet, dt);
    scene.canisters = canisters;
}

impl Canister {
    fn flight_direction(&self) -> Vec3 {
        match &self.course {
            Some(Course::Straight { direction, .. }) => *direction,
            Some(Course::Parabola {
                horiz_dir,
                horiz_speed,
                initial_z_speed,
                z_accel,
                ..
            }) => {
                let t = self.flight_time;
                (*horiz_dir * horiz_speed + Vec3::Z * (initial_z_speed + z_accel * t))
                    .normalize_or_zero()
            }
            None => Vec3::ZERO,
        }
    }
}

/// The solved parabola (SDK InitInWorld with bLaunchedFromWithinWorld).
fn parabola_course(start: Vec3, impact: Vec3, direction: Vec3, flight_time: f32) -> Course {
    let delta = impact - start;
    let horiz = Vec3::new(delta.x, delta.y, 0.);
    let distance = horiz.length();
    let horiz_dir = horiz.normalize_or_zero();
    let horiz_speed = distance / flight_time.max(0.001);
    let final_z_speed = direction.z * horiz_speed;
    let initial_z_speed =
        (2.0 * (impact.z - start.z) - final_z_speed * flight_time) / flight_time.max(0.001);
    let z_accel = (final_z_speed - initial_z_speed) / flight_time.max(0.001);
    Course::Parabola {
        start,
        horiz_dir,
        horiz_speed,
        initial_z_speed,
        z_accel,
    }
}

/// A world trace's end position (the far point when nothing is hit).
fn trace_end(physics: &Physics, start: Vec3, delta: Vec3, ignore: usize) -> Vec3 {
    physics
        .projectile_ray(start, start + delta, &[ignore])
        .map_or(start + delta, |hit| hit.position)
}

/// The canister model's bounding radius from its loaded rig (SDK CollisionProp radius).
fn canister_radius(world: &World, id: usize) -> f32 {
    let Some(instance) = world.model_instances.iter().find(|i| i.entity == Some(id)) else {
        return 32.;
    };
    let Some(rig) = world.rigs.get(&instance.asset_key()) else {
        return 32.;
    };
    let (mins, maxs) = rig.view_bounds;
    ((maxs - mins).length() * 0.5).max(1.)
}

/// The `open` sequence length in seconds (1 s fallback when the model has no such clip).
fn open_duration(world: &World, id: usize) -> f32 {
    let Some(instance) = world.model_instances.iter().find(|i| i.entity == Some(id)) else {
        return 1.0;
    };
    let Some(rig) = world.rigs.get(&instance.asset_key()) else {
        return 1.0;
    };
    rig.clips
        .get("open")
        .map_or(1.0, |clip| clip.duration().max(0.01))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::Physics;
    use modkit_core::{Brush, Entity, Plane, World};

    fn entity(pairs: &[(&str, &str)]) -> Entity {
        Entity {
            properties: pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        }
    }

    fn ground() -> Brush {
        Brush {
            contents: 1,
            planes: [
                (Vec3::X, 10000.),
                (-Vec3::X, 10000.),
                (Vec3::Y, 10000.),
                (-Vec3::Y, 10000.),
                (Vec3::Z, 0.),
                (-Vec3::Z, 10000.),
            ]
            .into_iter()
            .map(|(normal, distance)| Plane { normal, distance })
            .collect(),
        }
    }

    fn canister_world(canister_extra: &[(&str, &str)]) -> World {
        let overridden: Vec<&str> = canister_extra.iter().map(|(k, _)| *k).collect();
        let mut canister: Vec<(&str, &str)> = vec![
            ("classname", "env_headcrabcanister"),
            ("targetname", "canister"),
            ("origin", "0 0 800"),
            ("angles", "-80 0 0"),
            ("FlightTime", "1"),
            ("FlightSpeed", "3000"),
            ("Damage", "100"),
            ("DamageRadius", "200"),
            ("HeadcrabCount", "2"),
            ("OnImpacted", "counter,Add,1,0,-1"),
            ("OnOpened", "counter,Add,1,0,-1"),
        ]
        .into_iter()
        .filter(|(k, _)| !overridden.contains(k))
        .collect();
        canister.extend(canister_extra.iter().copied());
        World {
            brushes: vec![ground()],
            entities: vec![
                entity(&[
                    ("classname", "worldspawn"),
                    ("origin", "0 0 0"),
                    ("angles", "0 0 0"),
                ]),
                entity(&canister),
                entity(&[
                    ("classname", "math_counter"),
                    ("targetname", "counter"),
                    ("origin", "0 0 900"),
                ]),
            ],
            ..Default::default()
        }
    }

    fn run(world: &World, scene: &mut Scene, physics: &mut Physics, ticks: usize) {
        for _ in 0..ticks {
            scene.tick(world, Vec3::splat(9999.), 0.015);
            tick(world, scene, physics, Vec3::splat(9999.), 0.015);
        }
    }

    #[test]
    fn flight_lands_on_the_traced_impact_then_opens_and_releases_crabs() {
        let world = canister_world(&[]);
        let mut scene = Scene::new(&world);
        let mut physics = Physics::new(&world);
        assert!(!scene.states[1].visible, "dormant canisters are invisible");
        scene.send_named("canister", "FireCanister", "", 0.);
        run(&world, &mut scene, &mut physics, 80);
        let canister = &scene.canisters.canisters[&1];
        assert!(canister.landed, "landed after FlightTime");
        assert!(canister.detonated);
        assert!(
            scene.states[1].origin.z.abs() < 40.,
            "{:?}",
            scene.states[1].origin
        );
        assert_eq!(scene.states[2].value, 1., "OnImpacted fired");
        assert!(!scene.entity_damage.is_empty() || canister.damage_radius == 0.);
        // The open sequence (1 s fallback) finishes, then crabs leave after 3 s + gaps.
        run(&world, &mut scene, &mut physics, 520);
        assert!(scene.canisters.canisters[&1].opened);
        assert_eq!(scene.states[2].value, 2., "OnOpened fired");
        assert_eq!(
            scene.canisters.requests.len(),
            2,
            "{:?}",
            scene.canisters.requests
        );
        assert_eq!(scene.canisters.requests[0].class, "npc_headcrab");
        assert_eq!(scene.canisters.diagnostics.crabs, 2);
    }

    #[test]
    fn start_impacted_canister_waits_for_the_spawn_input() {
        let world = canister_world(&[
            ("spawnflags", "45058"),
            ("origin", "0 0 0"),
            ("angles", "0 0 0"),
            ("HeadcrabCount", "1"),
        ]);
        let mut scene = Scene::new(&world);
        let mut physics = Physics::new(&world);
        run(&world, &mut scene, &mut physics, 10);
        assert!(scene.canisters.canisters[&1].opened);
        assert_eq!(scene.states[2].value, 1., "OnOpened fired at spawn");
        assert!(scene.canisters.requests.is_empty());
        scene.send_named("canister", "SpawnHeadcrabs", "", 0.);
        run(&world, &mut scene, &mut physics, 10);
        assert_eq!(scene.canisters.requests.len(), 1);
    }
}
