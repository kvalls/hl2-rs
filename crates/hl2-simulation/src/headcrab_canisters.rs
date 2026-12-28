//! `env_headcrabcanister` (Source SDK `game/server/hl2/env_headcrabcanister.cpp` +
//! `game/shared/hl2/env_headcrabcanister_shared.cpp`): a parametric flight from the sky
//! entry point to a traced impact point, an explosive landing, the `open` hatch sequence,
//! and headcrabs leaving one by one. Inputs queue on `Scene::canister_inputs` and run in
//! [`tick`] with physics; crab spawns queue as `CrabRequest`s for the host's maker creation
//! flow. Deferred (recorded in docs/DESIGN.md): the player velocity
//! impulse, the parented CrawlFromCanister, and detonation effects.
mod skybox;

use crate::entities::{number, Scene, State};
use crate::physics::Physics;
use crate::projectiles::{Attacker, Damage, DamageTarget};
use crate::sounds::{PatchOp, SoundRequest};
use glam::{Quat, Vec3};
use modkit_core::{Entity, World};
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

const LAUNCH_CUE: &str = "HeadcrabCanister.LaunchSound";
const INCOMING_CUE: &str = "HeadcrabCanister.IncomingSound";
const EXPLOSION_CUE: &str = "HeadcrabCanister.Explosion";
const SKYBOX_CUE: &str = "HeadcrabCanister.SkyboxExplosion";
const LANDING_CUE: &str = "HeadcrabCanister.AfterLanding";
const OPEN_CUE: &str = "HeadcrabCanister.Open";
pub const SOUNDS: [&str; 6] = [
    LAUNCH_CUE,
    INCOMING_CUE,
    EXPLOSION_CUE,
    SKYBOX_CUE,
    LANDING_CUE,
    OPEN_CUE,
];

const HEADCRAB_CLASSES: [&str; 3] = ["npc_headcrab", "npc_headcrab_fast", "npc_headcrab_poison"];
fn crab_type(canister: &Entity) -> usize {
    (number(canister, "HeadcrabType", 0.) as i32).clamp(0, 2) as usize
}
/// The class of the crabs that an env_headcrabcanister holds.
pub fn crab_class(canister: &Entity) -> &'static str {
    HEADCRAB_CLASSES[crab_type(canister)]
}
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
    pub skybox_launches: u32,
    pub skybox_conversions: u32,
    pub skybox_refires: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Dormant,
    Flying,
    /// A skybox-only canister between cycles, waiting out its refire delay.
    SkyboxWait,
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
    /// The `open` sequence was requested but its clip is not on the current rig yet
    /// (the broken-model swap lands in PostUpdate, a tick after landing).
    open_pending: bool,
    idle_open_pending: bool,
    open_requested_at: Option<f64>,
    idle_requested_at: Option<f64>,
    swap_queued: bool,
    body_queued: bool,
    strike_dir: Vec3,
    last_strike_at: f64,
    last_strike_pos: Vec3,
    radius: f32,
    /// The miniature-skybox parabola segment (SDK InitInSkybox), when the flight
    /// starts in the 3D skybox; `course` is then the world segment from the entry.
    skybox_course: Option<Course>,
    /// Launch-relative time the skybox segment ends and the world segment begins.
    enter_world_time: f32,
    /// Authored inside the skybox area: the whole flight stays miniature and the
    /// canister refires instead of landing (SDK HeadcrabCanisterSkyboxOnlyThink).
    skybox_only: bool,
    in_skybox: bool,
    skybox_reported: bool,
    converted: bool,
    skybox_ended: bool,
    skybox_count: i32,
    min_refire: f32,
    max_refire: f32,
    next_refire_at: Option<f64>,
    /// Landed smoke (SDK SmokeTrail): the SmokeLifetime keyvalue clocks it,
    /// 0 means until StopSmoke.
    smoke_lifetime: f32,
    smoke_until: Option<f64>,
    smoke_stopped: bool,
}

/// All `env_headcrabcanister` states by entity id.
#[derive(Default)]
pub struct HeadcrabCanisters {
    canisters: BTreeMap<usize, Canister>,
    pub requests: Vec<CrabRequest>,
    pub diagnostics: Diagnostics,
}

impl HeadcrabCanisters {
    /// Dormant canisters start invisible. START_IMPACTED ones are already
    /// landed and finish opening on their first tick.
    pub(crate) fn spawn_one(&mut self, world: &World, states: &mut [State], id: usize, now: f64) {
        let e = &world.entities[id];
        let smoke_lifetime = number(e, "SmokeLifetime", 0.);
        let flags = number(e, "spawnflags", 0.) as u32;
        let started_impacted = flags & SF_START_IMPACTED != 0;
        if !started_impacted {
            states[id].visible = false;
        }
        self.canisters.insert(
            id,
            Canister {
                flags,
                phase: if started_impacted {
                    Phase::Landed
                } else {
                    Phase::Dormant
                },
                // m_bLaunched starts false even for START_IMPACTED (SDK Spawn);
                // FireCanister on a pre-landed canister releases its crabs.
                launched: false,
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
                headcrab_type: crab_type(e),
                headcrabs_left: number(e, "HeadcrabCount", 0.) as i32,
                next_crab_at: None,
                open_done_at: None,
                // Landed() finishes opening at spawn unless WAIT_FOR_INPUT_TO_OPEN.
                finish_open_pending: started_impacted && flags & SF_WAIT_FOR_INPUT_TO_OPEN == 0,
                open_pending: false,
                idle_open_pending: false,
                open_requested_at: None,
                idle_requested_at: None,
                swap_queued: false,
                body_queued: false,
                strike_dir: Vec3::ZERO,
                last_strike_at: 0.,
                last_strike_pos: Vec3::ZERO,
                radius: canister_radius(world, id),
                skybox_course: None,
                enter_world_time: 0.,
                skybox_only: false,
                in_skybox: false,
                skybox_reported: false,
                converted: false,
                skybox_ended: false,
                skybox_count: number(e, "SkyboxCannisterCount", 0.) as i32,
                min_refire: number(e, "MinSkyboxRefireTime", -1.),
                max_refire: number(e, "MaxSkyboxRefireTime", -1.),
                next_refire_at: None,
                smoke_lifetime,
                // Pre-landed canisters start their smoke at spawn (SDK Landed).
                smoke_until: (started_impacted && flags & SF_NO_SMOKE == 0 && smoke_lifetime > 0.)
                    .then_some(now + f64::from(smoke_lifetime)),
                smoke_stopped: false,
            },
        );
    }

    fn sound(scene: &mut Scene, id: usize, name: &str, origin: Vec3) {
        scene.sounds.push(SoundRequest {
            origin: Some(origin),
            emitter: Some(crate::sounds::entity_emitter(id)),
            ..name.into()
        });
    }

    /// SDK InputFireCanister + PlaceCanisterInWorld.
    fn fire_canister(&mut self, world: &World, scene: &mut Scene, id: usize) {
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
        let state = &scene.states[id];
        let (origin, rotation) = (state.origin, state.rotation);
        let forward = rotation * Vec3::X;
        let Some(launch) = self.launch_courses(world, scene, id, origin, forward) else {
            self.diagnostics.missing_launch_position += 1;
            scene.remove_entity(id);
            return;
        };
        let strike_dir = match &launch.course {
            Some(Course::Straight { direction, .. }) => *direction,
            Some(Course::Parabola {
                horiz_dir,
                horiz_speed,
                initial_z_speed,
                ..
            }) => (*horiz_dir * horiz_speed + Vec3::Z * initial_z_speed).normalize_or_zero(),
            None => -forward,
        };
        let (no_launch_sound, entered_skybox) = {
            let canister = self.canisters.get_mut(&id).unwrap();
            canister.course = launch.course;
            if let Some(segment) = launch.skybox {
                canister.skybox_course = Some(segment.course);
                canister.enter_world_time = segment.enter;
                canister.skybox_only = segment.only;
                canister.in_skybox = true;
                canister.converted = false;
                canister.skybox_ended = false;
            }
            canister.impact = launch.impact;
            canister.launch_time = scene.time;
            canister.start_rotation = rotation;
            canister.strike_dir = strike_dir;
            canister.last_strike_at = scene.time;
            canister.phase = Phase::Flying;
            (canister.flags & SF_NO_LAUNCH_SOUND != 0, canister.in_skybox)
        };
        if entered_skybox {
            scene
                .model_swaps
                .insert(id, source_assets::models::SKYBOX_CANISTER_MODEL.into());
            self.diagnostics.skybox_launches += 1;
        }
        // PlaceCanisterInWorld snaps the origin to the t=0 pose before the first think.
        let (start_pos, start_rot) = Self::flight_pose(&self.canisters[&id], 0.);
        scene.states[id].origin = start_pos;
        scene.states[id].rotation = start_rot;
        self.canisters.get_mut(&id).unwrap().last_strike_pos = start_pos;
        scene.states[id].visible = true;
        self.diagnostics.launched += 1;
        if !no_launch_sound {
            Self::sound(scene, id, LAUNCH_CUE, origin);
        }
        scene.fire(id, "OnLaunched", id);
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
            let mut stop: SoundRequest = INCOMING_CUE.into();
            stop.stop = true;
            stop.emitter = Some(crate::sounds::entity_emitter(id));
            scene.sounds.push(stop);
            Self::sound(scene, id, EXPLOSION_CUE, impact);
        }
        // SF_REMOVE_ON_IMPACT returns here in retail: no damage, no shake.
        if canister.flags & SF_REMOVE_ON_IMPACT != 0 {
            return;
        }
        if radius > 0. {
            for target in 0..world.entities.len() {
                if target == id || scene.states[target].killed {
                    continue;
                }
                // SDK sphere query skips non-solid entities.
                let solid = physics.entity_body(target).is_some()
                    || world.entities[target].class().starts_with("npc_");
                if !solid {
                    continue;
                }
                let spot = scene.states[target].origin;
                let distance = spot.distance(impact);
                if distance > radius {
                    continue;
                }
                let scale = blast_scale(distance, radius);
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
                let scale = blast_scale(distance, radius);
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

    /// SDK HeadcrabCanisterSkyboxOnlyThink at the end of the miniature flight:
    /// plant at the end pose, play the skybox explosion, then wait out the
    /// refire delay (or stop when the count runs out; 0 counts forever).
    fn finish_skybox_only(&mut self, scene: &mut Scene, id: usize, canister: &Canister, t: f32) {
        let (position, rotation) = Self::flight_pose(canister, t);
        scene.states[id].origin = position;
        scene.states[id].rotation = rotation;
        if canister.skybox_ended {
            return;
        }
        if canister.flags & SF_NO_IMPACT_SOUND == 0 {
            Self::sound(scene, id, SKYBOX_CUE, position);
        }
        let canister = self.canisters.get_mut(&id).unwrap();
        canister.skybox_ended = true;
        if canister.skybox_count != 0 {
            canister.skybox_count -= 1;
            if canister.skybox_count <= 0 {
                canister.phase = Phase::Done;
                return;
            }
        }
        let delay = f64::from(scene.random_range(canister.min_refire, canister.max_refire)) + 3.0;
        canister.next_refire_at = Some(scene.time + delay);
        canister.phase = Phase::SkyboxWait;
        self.diagnostics.skybox_refires += 1;
    }

    fn landed(&mut self, scene: &mut Scene, id: usize) {
        let (impact, wait_open) = {
            let canister = self.canisters.get_mut(&id).unwrap();
            canister.landed = true;
            canister.phase = Phase::Landed;
            // Landed smoke (SDK SmokeTrail at the `smoke` attachment).
            if canister.flags & SF_NO_SMOKE == 0 && canister.smoke_lifetime > 0. {
                canister.smoke_until = Some(scene.time + f64::from(canister.smoke_lifetime));
            }
            (
                canister.impact,
                canister.flags & SF_WAIT_FOR_INPUT_TO_OPEN != 0,
            )
        };
        scene.states[id].origin = impact;
        // SDK SetLanded swaps to the broken model; AfterLanding is a looping patch.
        scene
            .model_swaps
            .insert(id, source_assets::models::BROKEN_CANISTER_MODEL.into());
        self.canisters.get_mut(&id).unwrap().swap_queued = true;
        let mut landing: SoundRequest = LANDING_CUE.into();
        landing.origin = Some(impact);
        landing.emitter = Some(crate::sounds::entity_emitter(id));
        landing.patch = Some(PatchOp::Play {
            volume: 1.0,
            pitch: 1.0,
        });
        scene.sounds.push(landing);
        if !wait_open {
            self.begin_open(scene, id);
        }
    }

    /// Request the `open` sequence (SDK OpenCanister). The clip lives on the broken
    /// model, whose swap the host applies after this tick, so `tick_one` starts the
    /// animation once the swapped rig carries it and times the finish by its length.
    fn begin_open(&mut self, scene: &mut Scene, id: usize) {
        let canister = self.canisters.get_mut(&id).unwrap();
        if canister.opened || canister.open_done_at.is_some() || canister.open_pending {
            return;
        }
        canister.open_pending = true;
        canister.open_requested_at = Some(scene.time);
        let origin = scene.states[id].origin;
        Self::sound(scene, id, OPEN_CUE, origin);
    }

    /// SDK CanisterFinishedOpening: `idle_open`, OnOpened, then crabs after 3 s unless
    /// the map gates them behind inputs.
    fn finish_opening(&mut self, world: &World, scene: &mut Scene, id: usize) {
        {
            let canister = self.canisters.get_mut(&id).unwrap();
            if canister.opened {
                return;
            }
            canister.opened = true;
            canister.finish_open_pending = false;
            canister.open_done_at = None;
            canister.open_pending = false;
        }
        let started =
            rig_has_clip(world, id, "idle_open") && scene.animate(world, id, "idle_open", true);
        let canister = self.canisters.get_mut(&id).unwrap();
        canister.idle_open_pending = !started;
        canister.idle_requested_at = (!started).then_some(scene.time);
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
        let yaw = quat_to_angles(scene.states[id].rotation).y;
        let class = HEADCRAB_CLASSES[canister.headcrab_type];
        self.requests.push(CrabRequest {
            canister: id,
            class,
            origin,
            yaw,
        });
        self.diagnostics.crabs += 1;
        let delay = scene.random_range(1.0, 2.0);
        let canister = self.canisters.get_mut(&id).unwrap();
        canister.headcrabs_left -= 1;
        canister.next_crab_at = if canister.headcrabs_left > 0 {
            Some(scene.time + f64::from(delay))
        } else {
            None
        };
    }

    fn input(&mut self, world: &World, scene: &mut Scene, id: usize, input: &str) {
        match input {
            "firecanister" => self.fire_canister(world, scene, id),
            "opencanister" => {
                if let Some(c) = self.canisters.get(&id) {
                    if c.landed && !c.opened && c.flags & SF_WAIT_FOR_INPUT_TO_OPEN != 0 {
                        self.begin_open(scene, id);
                    }
                }
            }
            "stopsmoke" => {
                if let Some(c) = self.canisters.get_mut(&id) {
                    c.smoke_stopped = true;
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

    /// Start the pending open/idle_open animations once the swapped rig carries them
    /// (or immediately when the entity has no instance at all, as in synthetic tests).
    fn retry_open_animations(&mut self, world: &World, scene: &mut Scene, id: usize) {
        let has_instance = world.model_instances.iter().any(|i| i.entity == Some(id));
        // A clip that never arrives (host swap failed or absent in a simulation-only
        // run) must not wedge the canister shut: after 2 s proceed on the fallback.
        let open_timed_out = self.canisters[&id]
            .open_requested_at
            .is_some_and(|t| scene.time - t > 2.0);
        let idle_timed_out = self.canisters[&id]
            .idle_requested_at
            .is_some_and(|t| scene.time - t > 2.0);
        if self.canisters[&id].open_pending
            && (!has_instance || rig_has_clip(world, id, "open") || open_timed_out)
        {
            if rig_has_clip(world, id, "open") {
                scene.animate(world, id, "open", false);
            }
            let duration = open_duration(world, id);
            let canister = self.canisters.get_mut(&id).unwrap();
            canister.open_pending = false;
            canister.open_done_at = Some(scene.time + f64::from(duration));
        }
        if self.canisters[&id].idle_open_pending
            && (!has_instance || rig_has_clip(world, id, "idle_open") || idle_timed_out)
        {
            if rig_has_clip(world, id, "idle_open") {
                scene.animate(world, id, "idle_open", true);
            }
            self.canisters.get_mut(&id).unwrap().idle_open_pending = false;
        }
    }

    /// Swept strikes on the SDK's 0.2 s think cadence, every entity in the path.
    fn swept_strikes(
        &mut self,
        scene: &mut Scene,
        physics: &mut Physics,
        id: usize,
        canister: &Canister,
        position: Vec3,
    ) {
        if scene.time - canister.last_strike_at < 0.2 {
            return;
        }
        let dir = canister.flight_direction();
        let mut from = canister.last_strike_pos;
        let mut excluded = vec![id];
        for _ in 0..8 {
            let Some(hit) = physics.projectile_ray(from, position, &excluded) else {
                break;
            };
            let mass = physics.entity_mass(hit.entity).unwrap_or(1.);
            physics.impulse_at(hit.entity, dir * (mass * 750.0 / 39.37), hit.position);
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
            excluded.push(hit.entity);
            from = hit.position + dir;
        }
        let done = self.canisters.get_mut(&id).unwrap();
        done.last_strike_at = scene.time;
        done.last_strike_pos = position;
    }

    fn tick_one(
        &mut self,
        world: &World,
        scene: &mut Scene,
        physics: &mut Physics,
        player_feet: Vec3,
        id: usize,
    ) {
        // Pre-landed canisters queue the broken-model swap on their first tick (SDK
        // Landed at spawn); flown ones queue it in landed().
        if self.canisters[&id].landed && !self.canisters[&id].swap_queued {
            scene
                .model_swaps
                .insert(id, source_assets::models::BROKEN_CANISTER_MODEL.into());
            self.canisters.get_mut(&id).unwrap().swap_queued = true;
        }
        if self.canisters[&id].finish_open_pending {
            self.finish_opening(world, scene, id);
        }
        if self.canisters[&id].open_pending || self.canisters[&id].idle_open_pending {
            self.retry_open_animations(world, scene, id);
        }
        if let Some(at) = self.canisters[&id].open_done_at {
            if scene.time >= at {
                self.finish_opening(world, scene, id);
            }
        }
        self.spawn_due_crabs(world, scene, id);
        if self.canisters[&id].phase == Phase::SkyboxWait {
            // A skybox-only canister between cycles (SDK SkyboxRestartThink).
            let due = self.canisters[&id]
                .next_refire_at
                .is_some_and(|at| scene.time >= at);
            if !due {
                return;
            }
            self.canisters.get_mut(&id).unwrap().launched = false;
            self.fire_canister(world, scene, id);
        }
        if self.canisters[&id].phase != Phase::Flying {
            return;
        }
        let canister = self.canisters[&id].clone();
        let t = (scene.time - canister.launch_time) as f32;
        if self.tick_skybox_segment(scene, id, &canister, t) {
            return;
        }
        let (position, rotation) = Self::flight_pose(&canister, t);
        // Conversion resets the sweep origin in the live state. Never
        // connect a miniature-space position to a world-space position.
        if !canister.in_skybox {
            self.swept_strikes(scene, physics, id, &canister, position);
        }
        scene.states[id].origin = position;
        scene.states[id].rotation = rotation;
        if t >= canister.flight_time {
            if !self.canisters[&id].detonated {
                self.detonate(world, scene, physics, id, player_feet);
                self.canisters.get_mut(&id).unwrap().detonated = true;
            }
            if self.canisters[&id].flags & SF_REMOVE_ON_IMPACT != 0 {
                scene.remove_entity(id);
                self.canisters.get_mut(&id).unwrap().phase = Phase::Done;
            } else {
                self.landed(scene, id);
            }
            return;
        }
        if !canister.incoming_started && canister.flags & SF_NO_IMPACT_SOUND == 0 {
            let dist_sq = (INCOMING_SOUND_TIME * canister.flight_speed).powi(2);
            if position.distance_squared(canister.impact) <= dist_sq {
                Self::sound(scene, id, INCOMING_CUE, position);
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
            if !scene.states[id].killed {
                self.input(world, scene, id, &input);
            }
        }
        let ids: Vec<usize> = self.canisters.keys().copied().collect();
        for id in ids {
            if !scene.states[id].killed {
                self.tick_one(world, scene, physics, player_feet, id);
            }
            if scene.states[id].killed {
                let canister = self.canisters.remove(&id).unwrap();
                scene.model_swaps.remove(&id);
                let emitter = crate::sounds::entity_emitter(id);
                if canister.landed && canister.flags & SF_START_IMPACTED == 0 {
                    scene
                        .sounds
                        .push(SoundRequest::patch(LANDING_CUE, emitter, PatchOp::Destroy));
                } else if canister.incoming_started && !canister.detonated {
                    scene.sounds.push(SoundRequest {
                        stop: true,
                        emitter: Some(emitter),
                        ..INCOMING_CUE.into()
                    });
                }
            }
        }
    }

    /// Canisters whose miniature-skybox membership changed since the host last
    /// applied it (SDK `EFL_IN_SKYBOX`): drained once per change.
    pub fn take_skybox_changes(&mut self) -> Vec<(usize, bool)> {
        let mut changed = Vec::new();
        for (id, canister) in &mut self.canisters {
            if canister.in_skybox != canister.skybox_reported {
                canister.skybox_reported = canister.in_skybox;
                changed.push((*id, canister.in_skybox));
            }
        }
        changed
    }

    /// In-flight canisters with their trail point in world coordinates (the
    /// miniature-skybox segment maps back through the sky camera, so the
    /// flight trail is continuous across conversion; SDK SpriteTrail).
    pub fn flight_points(&self, world: &World, scene: &Scene) -> Vec<(usize, Vec3)> {
        self.canisters
            .iter()
            .filter(|(_, c)| c.phase == Phase::Flying)
            .map(|(id, c)| {
                let origin = scene.states[*id].origin;
                let point = if c.in_skybox {
                    match &world.background_camera {
                        Some(bg) => (origin - bg.origin) * bg.scale,
                        None => origin,
                    }
                } else {
                    origin
                };
                (*id, point)
            })
            .collect()
    }

    /// Landed-smoke emitters: (canister, attachment position, attachment
    /// forward) for canisters still smoking (SDK SmokeTrail at `smoke`).
    pub fn smoke_sources(&self, world: &World, scene: &Scene) -> Vec<(usize, Vec3, Vec3)> {
        self.canisters
            .iter()
            .filter(|(_, c)| {
                c.landed
                    && !c.smoke_stopped
                    && c.flags & SF_NO_SMOKE == 0
                    && c.smoke_until.is_none_or(|until| scene.time < until)
            })
            .map(|(id, _)| {
                // The `smoke` attachment when the rig is loaded; the origin
                // raised a little when it is not (synthetic scenes).
                match scene
                    .attachment_frames(world, *id, &["smoke"])
                    .first()
                    .and_then(|f| *f)
                {
                    Some(frame) => (*id, frame.w_axis.truncate(), frame.x_axis.truncate()),
                    None => {
                        let state = &scene.states[*id];
                        (*id, state.origin + Vec3::Z * 24., state.rotation * Vec3::X)
                    }
                }
            })
            .collect()
    }

    /// Landed canisters whose static collision body the host has not added yet (SDK
    /// `VPhysicsInitStatic` at landing): drained once per canister.
    pub fn take_landed_bodies(&mut self) -> Vec<usize> {
        let mut landed = Vec::new();
        for (id, canister) in &mut self.canisters {
            if canister.landed && !canister.body_queued {
                canister.body_queued = true;
                landed.push(*id);
            }
        }
        landed
    }
}

pub use crate::projectiles::quat_angles as quat_to_angles;

/// One host tick of `env_headcrabcanister` (after the scene tick's inputs).
pub fn tick(world: &World, scene: &mut Scene, physics: &mut Physics, player_feet: Vec3, dt: f32) {
    let mut canisters = std::mem::take(&mut scene.canisters);
    canisters.tick(world, scene, physics, player_feet, dt);
    scene.canisters = canisters;
}

impl Canister {
    /// The constant strike direction (SDK m_vecDirection for entity strikes).
    fn flight_direction(&self) -> Vec3 {
        self.strike_dir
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

/// A world-only trace's end position (SDK MASK_NPCWORLDSTATIC / CONTENTS_SOLID traces):
/// brushes only, so a dynamic prop in the path never truncates the entry or impact point.
fn trace_end(world: &World, start: Vec3, delta: Vec3) -> Vec3 {
    let trace = modkit_core::trace_brushes(
        &world.brushes,
        start,
        start + delta,
        Vec3::ZERO,
        Vec3::ZERO,
        1,
    );
    if trace.fraction < 1. {
        start + delta * trace.fraction
    } else {
        start + delta
    }
}

/// Whether the entity's current rig has a clip (the broken model after the swap).
fn rig_has_clip(world: &World, id: usize, name: &str) -> bool {
    let Some(instance) = world.model_instances.iter().find(|i| i.entity == Some(id)) else {
        return false;
    };
    world
        .rigs
        .get(&instance.asset_key())
        .is_some_and(|rig| rig.clips.contains_key(name))
}

/// SDK detonate falloff: full damage inside the inner radius, quadratic to zero at the
/// damage radius (INNER_RADIUS_FRACTION).
fn blast_scale(distance: f32, radius: f32) -> f32 {
    let raw = (distance - radius) / (radius * (INNER_RADIUS_FRACTION - 1.0));
    (raw * raw).min(1.)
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
                entity(&[
                    ("classname", "prop_physics"),
                    ("targetname", "victim"),
                    ("origin", "-139 0 10"),
                    ("model", "props_junk/wood_crate001a.mdl"),
                ]),
            ],
            model_physics: [(
                "models/props_junk/wood_crate001a.mdl#0".into(),
                modkit_core::PhysicsSolid {
                    mass: 20.,
                    ..Default::default()
                },
            )]
            .into_iter()
            .collect(),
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
        let body = physics.add_prop_body(
            &world,
            "models/props_junk/wood_crate001a.mdl#0",
            Vec3::splat(4.),
            Vec3::new(-139., 0., 10.),
            glam::Quat::IDENTITY,
            Vec3::ZERO,
            Vec3::ZERO,
        );
        physics.bind_projectile_entity(body, 3);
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
        let victim_damage = scene
            .entity_damage
            .iter()
            .find(|d| d.target == DamageTarget::Entity(3))
            .unwrap_or_else(|| panic!("victim took blast damage: {:?}", scene.entity_damage));
        let dist = Vec3::new(-139., 0., 10.).distance(canister.impact);
        assert!(
            (victim_damage.amount - 100. * blast_scale(dist, 200.)).abs() < 0.01,
            "amount {} at dist {dist}",
            victim_damage.amount
        );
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
    fn landed_canister_smokes_until_stopped_and_flight_points_track() {
        let world = canister_world(&[]);
        let mut scene = Scene::new(&world);
        let mut physics = Physics::new(&world);
        scene.send_named("canister", "FireCanister", "", 0.);
        run(&world, &mut scene, &mut physics, 10);
        let flights = scene.canisters.flight_points(&world, &scene);
        assert_eq!(flights.len(), 1);
        assert_eq!(flights[0].0, 1);
        assert_eq!(
            flights[0].1, scene.states[1].origin,
            "trail point is the flight pose"
        );
        run(&world, &mut scene, &mut physics, 80);
        assert!(scene.canisters.canisters[&1].landed);
        let sources = scene.canisters.smoke_sources(&world, &scene);
        assert_eq!(sources.len(), 1, "landed smoke at the smoke attachment");
        assert_eq!(sources[0].0, 1);
        scene.send_named("canister", "StopSmoke", "", 0.);
        run(&world, &mut scene, &mut physics, 3);
        assert!(scene.canisters.smoke_sources(&world, &scene).is_empty());
    }

    #[test]
    fn start_impacted_canister_waits_for_the_spawn_input() {
        let world = canister_world(&[
            ("spawnflags", "45058"),
            ("origin", "0 0 0"),
            ("angles", "15 70 0"),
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
        assert!((scene.canisters.requests[0].yaw - 70.).abs() < 0.01);
    }

    #[test]
    fn held_and_runtime_canisters_start_their_own_timers_and_stop_on_kill() {
        let mut world = canister_world(&[("spawnflags", "4096"), ("SmokeLifetime", "1")]);
        world.entities.push(entity(&[
            ("classname", "point_template"),
            ("targetname", "template"),
            ("Template01", "canister"),
        ]));
        let mut scene = Scene::new(&world);
        let mut physics = Physics::new(&world);
        run(&world, &mut scene, &mut physics, 90);
        assert!(scene.canisters.take_landed_bodies().is_empty());
        assert!(scene.canisters.smoke_sources(&world, &scene).is_empty());
        assert_eq!(scene.states[2].value, 0.);
        scene.send_named("template", "ForceSpawn", "", 0.);
        let copy = world.entities[1].clone();
        let spawned = scene.spawn_entity(&mut world, copy);
        run(&world, &mut scene, &mut physics, 2);
        assert_eq!(scene.canisters.take_landed_bodies(), [1, spawned]);
        assert_eq!(scene.canisters.smoke_sources(&world, &scene).len(), 2);
        assert_eq!(scene.states[2].value, 2.);
        scene.send(1, "Kill", "");
        run(&world, &mut scene, &mut physics, 1);
        assert!(scene.states[1].killed);
        assert!(!scene.model_swaps.contains_key(&1));
        let smoke = scene.canisters.smoke_sources(&world, &scene);
        assert_eq!(smoke.len(), 1);
        assert_eq!(smoke[0].0, spawned);
        run(&world, &mut scene, &mut physics, 70);
        assert!(scene.canisters.smoke_sources(&world, &scene).is_empty());
    }

    #[test]
    fn kill_during_flight_cancels_think_and_trail() {
        let world = canister_world(&[]);
        let mut scene = Scene::new(&world);
        let mut physics = Physics::new(&world);
        scene.send(1, "FireCanister", "");
        run(&world, &mut scene, &mut physics, 5);
        scene.send(1, "Kill", "");
        run(&world, &mut scene, &mut physics, 80);
        assert!(scene.states[1].killed);
        assert!(scene.canisters.flight_points(&world, &scene).is_empty());
        assert_eq!(scene.states[2].value, 0.);
        assert!(scene.canisters.take_landed_bodies().is_empty());
    }

    fn sky_world(extra: &[(&str, &str)]) -> World {
        let mut world = canister_world(extra);
        world.background_camera = Some(modkit_core::BackgroundCamera {
            origin: Vec3::new(0., 0., 96.),
            scale: 16.,
        });
        world
    }

    fn solid_box(min: Vec3, max: Vec3) -> Brush {
        Brush {
            contents: 1,
            planes: [
                (Vec3::X, max.x),
                (-Vec3::X, -min.x),
                (Vec3::Y, max.y),
                (-Vec3::Y, -min.y),
                (Vec3::Z, max.z),
                (-Vec3::Z, -min.z),
            ]
            .into_iter()
            .map(|(normal, distance)| Plane { normal, distance })
            .collect(),
        }
    }

    #[test]
    fn world_canister_flies_the_skybox_then_converts_and_lands() {
        // FlightTime 4 at speed 1000: the horizontal flight does not fit, so
        // the excess flies as a miniature parabola first (SDK InitInSkybox).
        // A ceiling stops the entry trace near the canister (the gate the SDK
        // uses for skybox entry), keeping dist2D(entry, impact) small.
        let mut world = sky_world(&[("FlightTime", "4"), ("FlightSpeed", "1000")]);
        world.brushes.push(solid_box(
            Vec3::new(-500., -500., 2000.),
            Vec3::new(500., 500., 2100.),
        ));
        let mut scene = Scene::new(&world);
        let mut physics = Physics::new(&world);
        scene.send_named("canister", "FireCanister", "", 0.);
        run(&world, &mut scene, &mut physics, 10);
        let canister = &scene.canisters.canisters[&1];
        assert!(canister.in_skybox, "skybox phase after launch");
        assert!(canister.skybox_course.is_some());
        assert!(canister.enter_world_time > 0.5 && canister.enter_world_time < 4.);
        assert_eq!(
            scene.model_swaps.get(&1).map(String::as_str),
            Some(source_assets::models::SKYBOX_CANISTER_MODEL)
        );
        // Miniature coordinates near the sky origin, not the world entry point.
        assert!(
            scene.states[1].origin.length() < 400.,
            "{:?}",
            scene.states[1].origin
        );
        assert_eq!(scene.canisters.take_skybox_changes(), vec![(1, true)]);
        assert!(scene.canisters.take_skybox_changes().is_empty());

        // Past the enter time (4 s total flight): converted, world model queued.
        run(&world, &mut scene, &mut physics, 300);
        let canister = &scene.canisters.canisters[&1];
        assert!(canister.converted);
        assert!(!canister.in_skybox);
        assert_eq!(scene.canisters.diagnostics.skybox_conversions, 1);
        assert_eq!(scene.canisters.take_skybox_changes(), vec![(1, false)]);

        run(&world, &mut scene, &mut physics, 120);
        let canister = &scene.canisters.canisters[&1];
        assert!(canister.landed, "lands at FlightTime after conversion");
        assert!(canister.detonated);
        assert!(
            scene.states[1].origin.z.abs() < 40.,
            "{:?}",
            scene.states[1].origin
        );
    }

    #[test]
    fn skybox_only_canister_cycles_and_stops_at_its_count() {
        let mut world = sky_world(&[
            ("FlightTime", "2"),
            ("FlightSpeed", "1000"),
            ("SkyboxCannisterCount", "2"),
        ]);
        world.background_entities = vec![1];
        let mut scene = Scene::new(&world);
        let mut physics = Physics::new(&world);
        scene.send_named("canister", "FireCanister", "", 0.);
        run(&world, &mut scene, &mut physics, 10);
        assert!(scene.canisters.canisters[&1].skybox_only);
        assert!(scene.canisters.canisters[&1].in_skybox);
        assert_eq!(scene.canisters.diagnostics.skybox_launches, 1);

        // First cycle ends at FlightTime; refire after RandomFloat(-1,-1)+3 = 2 s.
        run(&world, &mut scene, &mut physics, 160);
        assert_eq!(
            scene.canisters.canisters[&1].phase,
            Phase::SkyboxWait,
            "waiting to refire"
        );
        assert_eq!(scene.canisters.diagnostics.skybox_refires, 1);
        assert!(!scene.canisters.canisters[&1].landed);

        run(&world, &mut scene, &mut physics, 400);
        // Second cycle ran and the count (2) is exhausted: planted in the sky.
        assert_eq!(scene.canisters.canisters[&1].phase, Phase::Done);
        assert_eq!(scene.canisters.diagnostics.skybox_launches, 2);
        assert!(scene.canisters.canisters[&1].in_skybox);
        assert!(!scene.canisters.canisters[&1].landed);
        assert!(
            scene.sounds.iter().filter(|s| s.name == SKYBOX_CUE).count() >= 1,
            "skybox explosion played: {:?}",
            scene.sounds
        );
    }
}
