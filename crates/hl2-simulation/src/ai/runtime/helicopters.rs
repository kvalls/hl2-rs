//! Hunter-choppers in the world: `ai::attack_helicopter` flies and fights, this stage tells each
//! whom it hunts and what it sees, carries its body every tick and carries out its commands. Like
//! barnacles they sit beside the schedule actors.

use super::super::attack_helicopter::fleet::{Drop, Fleet};
use super::super::attack_helicopter::gun::Numbers;
use super::super::attack_helicopter::{
    damage, Around, Command, Enemy, Helicopter, Message, Mounts, Vehicle, EXPLODE, FIRE_GUN,
    ROTOR_BLAST, SEARCH_DISTANCE,
};
use super::super::base_helicopter::{self, wash};
use super::super::host::flight_trace;
use super::super::track_pather::{Paths, View};
use super::birds::Air;
use super::scanners::break_body;
use super::{center_z, AiRuntime, Disposition, PlayerState, PLAYER};
use crate::ai_hull::HullType;
use crate::entities::Scene;
use crate::npc_weapons::NpcShot;
use crate::physics::{angles, Physics};
use crate::projectiles::{Attacker, Damage, DamageTarget, Effect, EffectKind};
use crate::sounds::{entity_emitter, PatchOp, SoundRequest};
use glam::Vec3;
use modkit_core::movement::CollisionWorld;
use modkit_core::World;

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

/// What this stage needs on every helicopter.
struct Stage<'a> {
    world: &'a World,
    physics: &'a Physics,
    player: PlayerState,
    precriminal: bool,
}

impl Stage<'_> {
    fn class(&self, entity: usize) -> &str {
        (self.world.entities.get(entity)).map_or("", |e| e.class())
    }

    /// CTraceFilterChopper: it looks through bodies, props and what breaks.
    fn sees(&self, from: Vec3, to: Vec3) -> bool {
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

    /// Where the wash of a rotor at `from` lands: on the first ground or water under it.
    fn under(&self, from: Vec3) -> Vec3 {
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
        // A bullseye is a box around its origin, a target for the chopper's gun on d1_canals_02.
        let class = self.class(id);
        let (middle, eyes) = if class == "npc_bullseye" {
            (0., 0.)
        } else {
            (center_z(self.world, id), crate::ai_hull::eye_height(class))
        };
        let center = feet + Vec3::Z * middle;
        let bounds = self.physics.entity_world_bounds(id);
        Enemy {
            entity: id,
            player: false,
            center,
            eyes: feet + Vec3::Z * eyes,
            bounds: bounds.unwrap_or((center, center)),
            velocity: Vec3::ZERO,
            visible: false,
            vehicle: None,
        }
    }
}

/// Its first tick in the world: a maker may have put it elsewhere than the map did.
fn place(h: &mut Helicopter, scene: &Scene, id: usize) {
    if std::mem::replace(&mut h.placed, true) {
        return;
    }
    let state = &scene.states[id];
    let forward = state.rotation * Vec3::X;
    h.body.origin = state.origin;
    h.body.angles = Vec3::new(
        -forward.z.clamp(-1., 1.).asin().to_degrees(),
        forward.y.atan2(forward.x).to_degrees(),
        0.,
    );
    h.pather.desired = state.origin;
    h.last_step = scene.time;
    if !h.awaits_input() {
        h.start(scene.time);
    }
}

fn view<'a>(
    h: &Helicopter,
    (paths, now): (&'a Paths, f64),
    enemy: Option<Vec3>,
    sees: &'a dyn Fn(Vec3, Vec3) -> bool,
) -> View<'a> {
    View {
        now,
        paths,
        origin: h.body.origin,
        center: h.body.origin,
        velocity: h.body.velocity,
        enemy,
        sees,
    }
}

/// One tick of its body: through the air, along what it runs into.
fn carry(h: &mut Helicopter, physics: &Physics, scene: &mut Scene, id: usize) {
    let mut dt = (scene.time - h.last_step).clamp(0., 0.1) as f32;
    h.last_step = scene.time;
    if !h.started {
        return;
    }
    h.body.turn(dt);
    for _ in 0..SLIDES {
        let (from, way) = (h.body.origin, h.body.velocity * dt);
        if way.length_squared() < 1e-8 {
            break;
        }
        let hull = HullType::LargeCentered.bounds();
        let hit = flight_trace(physics, (from, from + way), hull, id).trace;
        if hit.start_solid || hit.fraction >= 1. {
            // Stuck, it flies on: our hull may touch what the game's clears.
            h.body.origin = from + way;
            break;
        }
        h.body.origin = from + way * hit.fraction;
        dt *= 1. - hit.fraction;
        h.body.velocity -= hit.normal * h.body.velocity.dot(hit.normal).min(0.);
    }
    scene.states[id].origin = h.body.origin;
    scene.states[id].rotation = angles(h.body.angles);
}

fn say(scene: &mut Scene, id: usize, name: &str, op: PatchOp) {
    scene.sounds.push(SoundRequest {
        origin: Some(scene.states[id].origin),
        ..SoundRequest::patch(name, entity_emitter(id), op)
    });
}

/// InitializeRotorSound, UpdateRotorSoundPitch and UpdateRotorWashVolume after a think.
fn rotor_sound(h: &mut Helicopter, scene: &mut Scene, id: usize, player: PlayerState) {
    let volume = if h.silent { 0. } else { 1. };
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

fn effect(scene: &mut Scene, kind: EffectKind, position: Vec3, normal: Vec3) {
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

/// ExplodeAndThrowChunk without its chunk: the blast hurts nobody.
fn blast(scene: &mut Scene, at: Vec3, player: PlayerState) {
    effect(scene, EffectKind::GrenadeExplosion, at, Vec3::Z);
    scene.sounds.push(SoundRequest {
        origin: Some(at),
        .."BaseExplosionEffect.Sound".into()
    });
    let shake = (25., 150., 1., 750.);
    scene.shakes.start(at, shake, player.feet, scene.time);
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
            precriminal: scene.globals.is_on("gordon_precriminal"),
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
        } else if h.gone_at.is_some_and(|at| scene.time >= at) {
            silence(&mut h, scene, id);
            let state = &mut scene.states[id];
            (state.killed, state.visible, state.enabled) = (true, false, false);
        } else {
            place(&mut h, scene, id);
            let thinks = h.started && scene.time >= h.next_think;
            if thinks || !inputs.is_empty() {
                self.run_helicopter(stage, scene, (&mut *fleet, &mut h), id, &inputs);
            }
            if thinks {
                rotor_sound(&mut h, scene, id, stage.player);
                show_damage(&mut h, stage, scene, id);
            }
            carry(&mut h, stage.physics, scene, id);
            if thinks {
                h.wash_at = h.washes().then(|| stage.under(h.body.origin));
            }
            self.wash(&mut h, stage, scene, id);
        }
        fleet.machines.insert(id, h);
    }

    /// RotorWashThink: what lies loose under it is blown away, with its own sound.
    fn wash(&mut self, h: &mut Helicopter, stage: &Stage, scene: &mut Scene, id: usize) {
        let Some(point) = h.wash_at else { return };
        let pushed = h.wash.pushes();
        let around = || {
            let entities = 0..stage.world.entities.len();
            entities.filter_map(|e| stage.loose(scene, e)).collect()
        };
        let find = |entity: usize| stage.loose(scene, entity);
        let speeds = h.wash.blow(scene.time, point, find, around);
        let swats = speeds.into_iter();
        self.prop_swats
            .extend(swats.map(|(entity, speed)| (entity, speed, Vec3::ZERO)));
        if h.wash.pushes() != pushed && h.rotor_volume.is_some() {
            let volume = if pushed { 0. } else { 1. };
            let seconds = 1.;
            say(scene, id, ROTOR_BLAST, PatchOp::Volume { volume, seconds });
        }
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
        let looks = |h: &Helicopter| view(h, at, enemy.map(|e| e.center), &sees);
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
        if h.started && scene.time >= h.next_think {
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
                attacker: Attacker::None,
            }),
        }
    }

    /// UpdateEnemy: the best of those it hates and sees within its reach, else the one it had.
    fn helicopter_enemy(
        &self,
        id: usize,
        h: &Helicopter,
        stage: &Stage,
        scene: &Scene,
    ) -> Option<Enemy> {
        use crate::ai::relationships::Class;
        let world = stage.world;
        let class = self.npc_class(world, id, stage.precriminal);
        let origin = h.body.origin;
        let mut best: Option<(i32, f32, Enemy)> = None;
        let mut note = |priority: i32, enemy: Enemy| {
            let far = enemy.center.distance(origin);
            let visible = far < SEARCH_DISTANCE && stage.sees(origin, enemy.eyes);
            let known = visible || h.enemy == Some(enemy.entity) && h.remembers(scene.time);
            let better = best.is_none_or(|(p, f, _)| priority > p || priority == p && far < f);
            if known && better {
                best = Some((priority, far, Enemy { visible, ..enemy }));
            }
        };
        let hates = match self.relationship_overrides.get(&(id, PLAYER)) {
            Some(disposition) => *disposition == Disposition::HT,
            None => self.hates(class, Class::Player),
        };
        if hates && !stage.player.noclip && !stage.player.dead {
            note(
                self.priority(class, Class::Player),
                stage.player_enemy(scene),
            );
        }
        for (other, e) in world.entities.iter().enumerate() {
            let state = &scene.states[other];
            if other == id
                || !crate::npc_makers::is_npc_class(e.class())
                || state.dead()
                || !state.visible
                || self.npc_disposition(world, id, other, stage.precriminal) != Disposition::HT
            {
                continue;
            }
            let theirs = self.npc_class(world, other, stage.precriminal);
            note(self.priority(class, theirs), stage.npc_enemy(scene, other));
        }
        best.map(|(_, _, enemy)| enemy)
    }
}

#[cfg(test)]
mod tests;
