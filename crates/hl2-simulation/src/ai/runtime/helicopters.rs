//! Hunter-choppers in the world: `ai::attack_helicopter` flies and fights, this stage tells each
//! whom it hunts and what it sees, carries its body every tick and carries out its commands. Like
//! barnacles they sit beside the schedule actors.

use super::super::attack_helicopter::fleet::{Drop, Fleet};
use super::super::attack_helicopter::gun::Numbers;
use super::super::attack_helicopter::{
    damage, Around, Command, Enemy, Helicopter, Message, Mounts, Vehicle, EXPLODE, FIRE_GUN,
    ROTOR_BLAST, SEARCH_DISTANCE,
};
use super::super::base_helicopter::{self, wash, Body, Craft};
use super::super::host::flight_trace_past;
use super::super::track_pather::{Paths, TrackPather, View};
use super::birds::Air;
use super::scanners::break_body;
use super::{center_z, eye_z, AiRuntime, PlayerState, PLAYER};
use crate::ai_hull::HullType;
use crate::entities::Scene;
use crate::npc_probe::Hull;
use crate::npc_weapons::NpcShot;
use crate::physics::{angles, Physics};
use crate::projectiles::{Attacker, Damage, DamageTarget, Effect, EffectKind};
use crate::sounds::{entity_emitter, PatchOp, SoundRequest};
use glam::Vec3;
use modkit_core::movement::CollisionWorld;
use modkit_core::World;
use seeker::Seeker;

mod gunships;
pub(super) mod seeker;

/// UpdateRotorWashVolume: from silent to full in this long.
const ROTOR_FADE: f32 = 3.;
/// A flight slides along at most this many surfaces a tick (PhysicsTryMove).
const SLIDES: usize = 4;
/// BuildMissTargetList: props this near its enemy, and at most so many.
const MISS_REACH: Vec3 = Vec3::splat(150.);
const MISS_TARGETS: usize = 16;
/// Its attachments as the model has them, for a world without its rig.
const GUN: Vec3 = Vec3::new(130.8, 4., -85.4);
const GUN_LENGTH: f32 = 73.9;
const BOMB: Vec3 = Vec3::new(-63.1, 0., -21.);

/// What this stage and the dropships' need on every machine.
pub(super) struct Stage<'a> {
    pub world: &'a World,
    pub physics: &'a Physics,
    pub player: PlayerState,
}

impl Stage<'_> {
    fn class(&self, entity: usize) -> &str {
        (self.world.entities.get(entity)).map_or("", |e| e.class())
    }

    /// CTraceFilterChopper: it looks through bodies, props and what breaks.
    pub fn sees(&self, from: Vec3, to: Vec3) -> bool {
        let keep = |entity: usize| {
            let class = self.class(entity);
            let through = class.starts_with("npc_") || class.starts_with("prop_physics");
            !through && !matches!(class, "func_breakable" | "func_physbox")
        };
        self.physics.filtered_ray(from, to, &keep).is_none()
    }

    /// The boxes of the props around its enemy.
    fn props_near(&self, scene: &Scene, at: Vec3) -> Vec<(Vec3, Vec3)> {
        let (low, high) = (at - MISS_REACH, at + MISS_REACH);
        let prop =
            |class: &str| class.starts_with("prop_dynamic") || class.starts_with("prop_physics");
        let entities = self.world.entities.iter().enumerate();
        entities
            .filter(|(id, e)| prop(e.class()) && !scene.states[*id].killed)
            .filter_map(|(id, _)| self.physics.entity_world_bounds(id))
            .filter(|(mins, maxs)| mins.cmple(high).all() && maxs.cmpge(low).all())
            .take(MISS_TARGETS)
            .collect()
    }

    /// A loose prop its wash could push.
    fn loose(&self, scene: &Scene, entity: usize) -> Option<wash::Loose> {
        let class = self.class(entity);
        let prop = class.starts_with("prop_physics") || class == "func_physbox";
        if !prop || scene.states[entity].killed {
            return None;
        }
        Some(wash::Loose {
            entity,
            at: self.physics.entity_pose(entity)?.0,
            mass: self.physics.entity_mass(entity)?,
        })
    }

    /// C_RotorWashEmitter::ClientThink, with each think of a machine whose wash lands at `washed`:
    /// the dust it raises, the less the higher it flies. Water has rings of its own, not made yet.
    pub fn raise_dust(&self, scene: &mut Scene, from: Vec3, washed: Option<Vec3>) {
        let Some(washed) = washed else { return };
        let ground = washed - Vec3::Z * wash::OVER_GROUND;
        let strength = (wash::ALTITUDE - (from.z - ground.z)) / (wash::ALTITUDE * 0.5);
        if strength <= 0. || self.physics.liquid(ground - Vec3::Z).is_some() {
            return;
        }
        effect(scene, EffectKind::RotorDust, ground, Vec3::Z);
        if let Some(dust) = scene.impact_effects.last_mut() {
            dust.magnitude = strength.min(1.);
        }
    }

    /// Where the wash of a rotor at `from` lands: on the first ground or water under it.
    pub fn under(&self, from: Vec3) -> Vec3 {
        const STEP: f32 = 16.;
        let brush = |entity: usize| {
            let model = (self.world.entities.get(entity)).map_or(Some("*"), |e| e.get("model"));
            model.is_some_and(|m| m.starts_with('*'))
        };
        let floor = from - Vec3::Z * wash::ALTITUDE;
        let hit = self.physics.filtered_ray(from, floor, &brush);
        let ground = hit.map_or(floor, |hit| hit.position);
        let steps = (0..((from.z - ground.z) / STEP) as i32).map(|i| i as f32 * STEP);
        let mut points = steps.map(|down| from - Vec3::Z * down);
        let water = points.find(|at| self.physics.liquid(*at).is_some());
        water.unwrap_or(ground) + Vec3::Z * wash::OVER_GROUND
    }

    /// Where its gun, muzzle and bomb bay are.
    fn mounts(&self, h: &Helicopter, scene: &Scene, id: usize) -> Mounts {
        let names = ["Gun", "Muzzle", "Bomb"];
        let frames = scene.attachment_frames(self.world, id, &names);
        let at = |i: usize| frames[i].map(|frame| frame.w_axis.truncate());
        if let (Some(gun), Some(muzzle), Some(bomb)) = (at(0), at(1), at(2)) {
            return Mounts { gun, muzzle, bomb };
        }
        let turn = angles(h.body.angles);
        let gun = h.body.origin + turn * GUN;
        let aim = turn * angles(Vec3::new(h.gun.pitch, h.gun.yaw, 0.)) * Vec3::X;
        Mounts {
            gun,
            muzzle: gun + aim * GUN_LENGTH,
            bomb: h.body.origin + turn * BOMB,
        }
    }

    /// What the player drives.
    fn player_vehicle(&self, scene: &Scene) -> Option<Vehicle> {
        let (id, _) = scene.vehicles.driven()?;
        let (motion, _) = self.physics.vehicle_motion(id)?;
        let body = self.physics.entity_body(id)?;
        Some(Vehicle {
            center: self.physics.bounds_center(body)?,
            velocity: motion.velocity,
            turning: motion.spin.dot(motion.up()).to_degrees(),
            radius: self.physics.entity_extents(id)?.length() * 0.5,
        })
    }

    /// The player as its enemy.
    fn player_enemy(&self, scene: &Scene) -> Enemy {
        let player = self.player;
        let height = if player.crouched { 36. } else { 72. };
        Enemy {
            entity: PLAYER,
            player: true,
            center: player.center(),
            eyes: player.eye(),
            bounds: (
                player.feet - Vec3::new(16., 16., 0.),
                player.feet + Vec3::new(16., 16., height),
            ),
            velocity: player.velocity,
            visible: false,
            vehicle: self.player_vehicle(scene),
        }
    }

    fn npc_enemy(&self, scene: &Scene, id: usize) -> Enemy {
        let feet = scene.states[id].origin;
        let center = feet + Vec3::Z * center_z(self.world, id);
        let bounds = self.physics.entity_world_bounds(id);
        Enemy {
            entity: id,
            player: false,
            center,
            eyes: feet + Vec3::Z * eye_z(self.world, id),
            bounds: bounds.unwrap_or((center, center)),
            velocity: Vec3::ZERO,
            visible: false,
            vehicle: None,
        }
    }
}

/// Its first tick in the world: a maker may have put it elsewhere than the map did.
pub(super) fn place(
    (craft, body, pather): (&mut Craft, &mut Body, &mut TrackPather),
    scene: &Scene,
    id: usize,
) {
    if std::mem::replace(&mut craft.placed, true) {
        return;
    }
    let state = &scene.states[id];
    let forward = state.rotation * Vec3::X;
    body.origin = state.origin;
    body.angles = Vec3::new(
        -forward.z.clamp(-1., 1.).asin().to_degrees(),
        forward.y.atan2(forward.x).to_degrees(),
        0.,
    );
    pather.desired = state.origin;
    craft.last_step = scene.time;
    if !craft.awaits_input() {
        craft.start(scene.time);
    }
}

pub(super) fn view<'a>(
    body: &Body,
    (paths, now): (&'a Paths, f64),
    enemy: Option<Vec3>,
    sees: &'a dyn Fn(Vec3, Vec3) -> bool,
) -> View<'a> {
    View {
        now,
        paths,
        origin: body.origin,
        center: body.origin,
        velocity: body.velocity,
        enemy,
        sees,
    }
}

/// One tick of its body: through the air, along what it runs into, but for `past`.
pub(super) fn carry(
    (craft, body): (&mut Craft, &mut Body),
    (hull, past): (Hull, &[usize]),
    physics: &Physics,
    scene: &mut Scene,
    id: usize,
) {
    let mut dt = (scene.time - craft.last_step).clamp(0., 0.1) as f32;
    craft.last_step = scene.time;
    if !craft.started {
        return;
    }
    body.turn(dt);
    for _ in 0..SLIDES {
        let (from, way) = (body.origin, body.velocity * dt);
        if way.length_squared() < 1e-8 {
            break;
        }
        let hit = flight_trace_past(physics, (from, from + way), hull, past).trace;
        if hit.start_solid || hit.fraction >= 1. {
            // Stuck, it flies on: our hull may touch what the game's clears.
            body.origin = from + way;
            break;
        }
        body.origin = from + way * hit.fraction;
        dt *= 1. - hit.fraction;
        body.velocity -= hit.normal * body.velocity.dot(hit.normal).min(0.);
    }
    scene.states[id].origin = body.origin;
    scene.states[id].rotation = angles(body.angles);
}

pub(super) fn say(scene: &mut Scene, id: usize, name: &str, op: PatchOp) {
    scene.sounds.push(SoundRequest {
        origin: Some(scene.states[id].origin),
        ..SoundRequest::patch(name, entity_emitter(id), op)
    });
}

/// InitializeRotorSound, UpdateRotorSoundPitch and UpdateRotorWashVolume after a think.
fn rotor_sound(h: &mut Helicopter, scene: &mut Scene, id: usize, player: PlayerState) {
    let volume = if h.craft.silent { 0. } else { 1. };
    if h.rotor_volume.is_none() {
        for name in [h.rotor(), ROTOR_BLAST, FIRE_GUN] {
            let (volume, pitch) = (0., 100.);
            say(scene, id, name, PatchOp::Play { volume, pitch });
        }
        h.rotor_volume = Some(0.);
    }
    let pitch = base_helicopter::doppler(&h.body, player.feet, player.velocity);
    let seconds = 0.1;
    say(scene, id, h.rotor(), PatchOp::Pitch { pitch, seconds });
    if h.rotor_volume != Some(volume) {
        h.rotor_volume = Some(volume);
        let seconds = ROTOR_FADE;
        say(scene, id, h.rotor(), PatchOp::Volume { volume, seconds });
    }
}

/// StopLoopingSounds.
fn silence(h: &mut Helicopter, scene: &mut Scene, id: usize) {
    if h.rotor_volume.take().is_some() {
        for name in [h.rotor(), ROTOR_BLAST, FIRE_GUN] {
            say(scene, id, name, PatchOp::Destroy);
        }
    }
}

/// Its health now and the most it had.
fn health(stage: &Stage, scene: &Scene, id: usize) -> (f32, f32) {
    let entity = &stage.world.entities[id];
    (
        crate::gameplay::npc_health(scene, entity, id),
        crate::gameplay::npc_max_health(scene, entity, id),
    )
}

pub(super) fn effect(scene: &mut Scene, kind: EffectKind, position: Vec3, normal: Vec3) {
    scene.impact_effects.push(Effect {
        id: 0,
        magnitude: 1.,
        kind,
        position,
        normal,
        at: scene.time,
        radius: 100.,
    });
}

/// A blast that hurts nobody.
pub(super) fn fireball(scene: &mut Scene, at: Vec3) {
    effect(scene, EffectKind::GrenadeExplosion, at, Vec3::Z);
    scene.sounds.push(SoundRequest {
        origin: Some(at),
        .."BaseExplosionEffect.Sound".into()
    });
}

pub(super) fn shake(scene: &mut Scene, at: Vec3, player: PlayerState) {
    let shake = (25., 150., 1., 750.);
    scene.shakes.start(at, shake, player.feet, scene.time);
}

/// ExplodeAndThrowChunk without its chunk.
pub(super) fn blast(scene: &mut Scene, at: Vec3, player: PlayerState) {
    fireball(scene, at);
    shake(scene, at, player);
}

/// What it lost since its last think shows: blasts, trails of smoke and its output.
fn show_damage(h: &mut Helicopter, stage: &Stage, scene: &mut Scene, id: usize) {
    let mut out = Vec::new();
    let shown = h.show_damage(health(stage, scene, id), &mut out);
    for command in out {
        if let Command::Sound(name) = command {
            scene.sounds.push(SoundRequest {
                origin: Some(scene.states[id].origin),
                ..name.into()
            });
        }
    }
    if let Some(percent) = shown.percent {
        scene.fire_value(id, "OnHealthChanged", percent, id);
    }
    if shown.blast {
        let at = h.hit_place();
        blast(scene, at, stage.player);
    }
    let names = ["Damage0", "Damage1", "Damage2", "Damage3", "Damage4"];
    let trails = h.hurt.trails.min(damage::TRAILS);
    if trails > 0 {
        for frame in scene.attachment_frames(stage.world, id, &names[..trails]) {
            let at = frame.map_or(h.body.origin, |f| f.w_axis.truncate());
            effect(scene, EffectKind::TrailSmoke, at, h.body.velocity);
        }
    }
}

/// Event_Killed without a place to crash: it comes apart where it is.
fn fall_apart(h: &mut Helicopter, stage: &Stage, scene: &mut Scene, id: usize) {
    silence(h, scene, id);
    scene.fire(id, "OnShotDown", id);
    scene.sounds.push(SoundRequest {
        origin: Some(h.body.origin),
        ..EXPLODE.into()
    });
    effect(scene, EffectKind::GrenadeExplosion, h.body.origin, Vec3::Z);
    let air = Air {
        world: stage.world,
        physics: stage.physics,
        hull: HullType::LargeCentered.bounds(),
        id,
    };
    break_body(&air, scene, (h.body.velocity, Vec3::ZERO));
}

impl AiRuntime {
    pub(super) fn tick_helicopters(
        &mut self,
        world: &World,
        scene: &mut Scene,
        physics: &Physics,
        player: PlayerState,
    ) {
        if scene.parts.helicopters.scan(world) {
            self.applied_relationships.stale = true;
        }
        if scene.parts.helicopters.machines.is_empty() {
            return;
        }
        let stage = Stage {
            world,
            physics,
            player,
        };
        let mut fleet = std::mem::take(&mut scene.parts.helicopters);
        fleet.paths.refresh(&scene.trains);
        let ids: Vec<usize> = fleet.machines.keys().copied().collect();
        for id in ids {
            self.tick_helicopter(&stage, scene, &mut fleet, id);
        }
        scene.parts.helicopters = fleet;
    }

    fn tick_helicopter(&mut self, stage: &Stage, scene: &mut Scene, fleet: &mut Fleet, id: usize) {
        let inputs = fleet.take_inputs(id);
        let Some(mut h) = fleet.machines.remove(&id) else {
            return;
        };
        let state = &scene.states[id];
        if state.killed || !state.visible {
            silence(&mut h, scene, id);
        } else if state.corpse {
            fall_apart(&mut h, stage, scene, id);
        } else if h.craft.gone_at.is_some_and(|at| scene.time >= at) {
            silence(&mut h, scene, id);
            let state = &mut scene.states[id];
            (state.killed, state.visible, state.enabled) = (true, false, false);
        } else {
            place((&mut h.craft, &mut h.body, &mut h.pather), scene, id);
            let thinks = h.craft.thinks(scene.time);
            if thinks || !inputs.is_empty() {
                self.run_helicopter(stage, scene, (&mut *fleet, &mut h), id, &inputs);
            }
            if thinks {
                rotor_sound(&mut h, scene, id, stage.player);
                show_damage(&mut h, stage, scene, id);
            }
            let through = (HullType::LargeCentered.bounds(), &[id][..]);
            let moves = (&mut h.craft, &mut h.body);
            carry(moves, through, stage.physics, scene, id);
            if thinks {
                let washes = h.craft.washes();
                h.craft.wash_at = washes.then(|| stage.under(h.body.origin));
                stage.raise_dust(scene, h.body.origin, h.craft.wash_at);
            }
            self.wash(&mut h, stage, scene, id);
        }
        fleet.machines.insert(id, h);
    }

    /// RotorWashThink with the sound of what it blows away.
    fn wash(&mut self, h: &mut Helicopter, stage: &Stage, scene: &mut Scene, id: usize) {
        let pushed = h.craft.wash.pushes();
        self.blow_away(&mut h.craft, stage, scene);
        if h.craft.wash.pushes() != pushed && h.rotor_volume.is_some() {
            let volume = if pushed { 0. } else { 1. };
            let seconds = 1.;
            say(scene, id, ROTOR_BLAST, PatchOp::Volume { volume, seconds });
        }
    }

    /// DoRotorPhysicsPush: what lies loose under it is blown away.
    pub(super) fn blow_away(&mut self, craft: &mut Craft, stage: &Stage, scene: &Scene) {
        let Some(point) = craft.wash_at else { return };
        let around = || {
            let entities = 0..stage.world.entities.len();
            entities.filter_map(|e| stage.loose(scene, e)).collect()
        };
        let find = |entity: usize| stage.loose(scene, entity);
        let pushes = craft.wash.blow(scene.time, point, find, around);
        let pushes = pushes.into_iter();
        self.manhack_marks
            .pushes
            .extend(pushes.map(|(entity, push)| (entity, push, point)));
    }

    /// What the map told it, then its think when it is due.
    fn run_helicopter(
        &mut self,
        stage: &Stage,
        scene: &mut Scene,
        (fleet, h): (&mut Fleet, &mut Helicopter),
        id: usize,
        inputs: &[(String, String)],
    ) {
        let enemy = self.helicopter_enemy(id, h, stage, scene);
        let everywhere = h.sees_from_everywhere;
        let sees = |from: Vec3, to: Vec3| everywhere || stage.sees(from, to);
        let at = (&fleet.paths, scene.time);
        let looks = |h: &Helicopter| view(&h.body, at, enemy.map(|e| e.center), &sees);
        let inside =
            |(mins, maxs): &(Vec3, Vec3), p: Vec3| p.cmpge(*mins).all() && p.cmple(*maxs).all();
        let around = Around {
            enemy,
            mounts: stage.mounts(h, scene, id),
            health: health(stage, scene, id),
            numbers: Numbers::of(&scene.skill),
            spheres: &fleet.spheres,
            boxes: &fleet.boxes,
            props: &|at| stage.props_near(scene, at),
            can_bomb: &|at| !fleet.no_bomb.iter().any(|bounds| inside(bounds, at)),
        };
        let mut out = Vec::new();
        for (input, parameter) in inputs {
            let named = crate::entities::named(stage.world, parameter);
            let message = Message {
                input,
                parameter,
                named: named.map(|target| scene.states[target].origin),
            };
            h.input(&looks(h), &message, &around, &mut out);
        }
        let mut passed = Vec::new();
        if h.craft.thinks(scene.time) {
            passed = h.think(&looks(h), &around, &mut out);
        }
        let bay = around.mounts.bomb;
        for node in passed {
            scene.fire(node, "OnPass", id);
        }
        for command in out {
            if let Command::SetHealth(share) = command {
                let value = share * health(stage, scene, id).1;
                scene.states[id].value = value;
                h.health_set(value);
                continue;
            }
            self.helicopter_command(command, scene, (fleet, bay), id);
        }
    }

    fn helicopter_command(
        &mut self,
        command: Command,
        scene: &mut Scene,
        (fleet, from): (&mut Fleet, Vec3),
        id: usize,
    ) {
        match command {
            Command::Sound(name) => scene.sounds.push(SoundRequest {
                emitter: Some(entity_emitter(id)),
                origin: Some(scene.states[id].origin),
                ..name.into()
            }),
            Command::GunLoop(on) => {
                let volume = if on { 1. } else { 0. };
                let seconds = 0.01;
                say(scene, id, FIRE_GUN, PatchOp::Volume { volume, seconds });
            }
            Command::Shots { from, directions } => self.shots.push(NpcShot {
                attacker: id,
                weapon: "npc_helicopter".into(),
                origin: from,
                directions,
                damage: scene.skill.get("sk_npc_dmg_helicopter", 6.),
                ammo_type: "HelicopterGun".into(),
                tracer: true,
                missile: false,
                gun: None,
            }),
            Command::Flash => self.muzzle_flashes.push((id, "COMBINE Muzzle".into())),
            // The bay's gesture is not played yet.
            Command::DropGesture => {}
            Command::Bomb {
                velocity,
                mega,
                contact,
            } => fleet.dropped.push(Drop {
                chopper: id,
                from,
                velocity,
                mega,
                contact,
            }),
            Command::SetHealth(_) => {}
            Command::SelfDestruct => scene.entity_damage.push(Damage {
                target: DamageTarget::Entity(id),
                amount: f32::from(u16::MAX),
                kind: 0,
                dissolve: false,
                direction: Vec3::Z,
                origin: scene.states[id].origin,
                attacker: Attacker::Entity(id),
            }),
        }
    }

    /// UpdateEnemy, with what it wants to know of its enemy.
    fn helicopter_enemy(
        &self,
        id: usize,
        h: &Helicopter,
        stage: &Stage,
        scene: &Scene,
    ) -> Option<Enemy> {
        let from = h.body.origin;
        let seeker = Seeker {
            id,
            from,
            reach: SEARCH_DISTANCE,
            remembers: h.enemy.filter(|_| h.remembers(scene.time)),
            sees: &|_, eyes| stage.sees(from, eyes),
        };
        let found = self.seek_enemy(&seeker, stage.world, scene, stage.player)?;
        let enemy = match found.entity {
            PLAYER => stage.player_enemy(scene),
            npc => stage.npc_enemy(scene, npc),
        };
        Some(Enemy {
            visible: found.visible,
            ..enemy
        })
    }
}

#[cfg(test)]
pub(super) mod tests;
