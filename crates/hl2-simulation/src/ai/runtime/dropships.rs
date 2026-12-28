//! Dropships in the world: `ai::dropship` decides, this stage tells each what it sees and how high
//! it is, carries it and its load every tick, lets its soldiers out and carries out its commands.

mod troops;

use super::super::dropship::container::{self, Container, Order};
use super::super::dropship::squadron::{Haul, Squadron};
use super::super::dropship::{gun, parts, sounds};
use super::super::dropship::{Command, Dropship, Facts, Hold, Load, Named, Spot};
use super::super::host::flight_trace_past;
use super::super::senses::{sound, LOOK_DISTANCE};
use super::birds::Air;
use super::helicopters::seeker::Seeker;
use super::helicopters::{blast, carry, effect, fireball, place, say, shake, view, Stage};
use super::scanners::break_body;
use super::{center_z, AiRuntime, PlayerState, PLAYER};
use crate::ai_hull::HullType;
use crate::entities::noises::Noise;
use crate::entities::{named, Scene};
use crate::npc_probe::{ActorHull, Hull, NpcCollisionWorld, Query, SOLID_MASK};
use crate::npc_weapons::NpcShot;
use crate::physics::{angles, Physics};
use crate::player_damage::{DamageInfo, DMG_BURN};
use crate::projectiles::{Attacker, Damage, DamageTarget, EffectKind};
use crate::sounds::PatchOp;
use glam::{Mat4, Vec3};
use modkit_core::World;

/// GetAltitude looks no farther down.
const ALTITUDE: f32 = 4096.;
/// m_flFieldOfView: 60 degrees to each side.
const VIEW_CONE: f32 = 0.5;
/// CRATE_BBOX_MIN and _MAX, five units high: what the heat under it reaches.
const HEAT: Hull = Hull {
    mins: Vec3::new(-100., -80., -5.),
    maxs: Vec3::new(100., 80., 5.),
};
/// CreateCorpse: so many burning pieces, the least and the most.
const PIECES: (usize, usize) = (4, 6);
/// How far ThrowFlamingGib's pieces go up or down, in degrees.
const PIECE_PITCH: (f32, f32) = (-20., 20.);
/// CRATE_BBOX around a container without a body.
const AROUND: Vec3 = Vec3::new(100., 80., 60.);

/// A noise that lasts for one think.
const BRIEFLY: f64 = 0.1;

/// The upright box of the player.
fn player_box(player: &PlayerState) -> ActorHull {
    ActorHull {
        entity: None,
        feet: player.feet,
        hull: Hull {
            mins: Vec3::new(-16., -16., 0.),
            maxs: Vec3::new(16., 16., if player.crouched { 36. } else { 72. }),
        },
    }
}

/// What it may pass through: itself and what it carries.
fn itself(ship: &Dropship, id: usize) -> [usize; 2] {
    [id, ship.carried.unwrap_or(id)]
}

impl Stage<'_> {
    /// GetAltitude: how far its box can go down.
    fn altitude(&self, ship: &Dropship, id: usize) -> f32 {
        let from = ship.body().origin;
        let query = Query {
            contents_mask: SOLID_MASK & !crate::npc_probe::CONTENTS_MONSTER,
            excluded_entities: &itself(ship, id),
            ..Default::default()
        };
        let down = from - Vec3::Z * ALTITUDE;
        let hit = self
            .physics
            .npc_trace_hull(from, down, ship.hull(), query)
            .trace;
        ALTITUDE * if hit.start_solid { 0. } else { hit.fraction }
    }

    /// The middle of an entity and its top.
    fn middle(&self, scene: &Scene, id: usize) -> (Vec3, Vec3) {
        let origin = scene.states[id].origin;
        let bounds = self.physics.entity_world_bounds(id);
        let (low, high) = bounds.unwrap_or((origin, origin));
        let center = (low + high) * 0.5;
        (center, center.with_z(high.z))
    }

    fn facts(&self, ship: &Dropship, scene: &Scene, id: usize, enemy: Option<Vec3>) -> Facts {
        let there = |id: usize| !scene.states[id].killed;
        let land = ship.land_at.filter(|&at| there(at)).map(|at| {
            let state = &scene.states[at];
            let forward = state.rotation * Vec3::X;
            Spot {
                center: self.middle(scene, at).0,
                origin: state.origin,
                yaw: forward.y.atan2(forward.x).to_degrees(),
            }
        });
        let pickup = ship.picking_up.filter(|&at| there(at));
        Facts {
            altitude: self.altitude(ship, id),
            land,
            pickup: pickup.map(|at| self.middle(scene, at).1),
            troop_leaving: ship.awaited.is_some() || ship.last_troop.is_some_and(there),
            activity_done: scene.ai_activity_finished(id),
            sight: enemy.and_then(|target| self.sight(ship, scene, target)),
        }
    }

    fn sight(&self, ship: &Dropship, scene: &Scene, target: Vec3) -> Option<gun::Sight> {
        let load = ship.carried.filter(|_| ship.armed())?;
        let frames = scene.attachment_frames(self.world, load, &gun::ATTACHMENTS);
        Some(gun::Sight {
            muzzle: frames[0]?,
            base: frames[1]?,
            reference: frames[2]?,
            target,
            range: ship.gun_range,
        })
    }

    /// Whether somebody with their eyes there is in front of it and in sight.
    fn spots(&self, ship: &Dropship, eyes: Vec3) -> bool {
        let from = ship.body().origin;
        let ahead = ship.body().axes().0.truncate().normalize_or_zero();
        let way = (eyes - from).truncate().normalize_or_zero();
        way.dot(ahead) > VIEW_CONE && self.sees(from, eyes)
    }

    /// Who is in the heat between it and the ground: the first thing there.
    fn heat(&self, ship: &Dropship, scene: &mut Scene, id: usize, (down, amount): (Vec3, f32)) {
        let from = down.with_z(ship.body().origin.z + ship.hull().mins.z);
        let player = [player_box(&self.player)];
        let query = Query {
            contents_mask: SOLID_MASK,
            excluded_entities: &itself(ship, id),
            transients: &player,
            ..Default::default()
        };
        let hit = self.physics.npc_trace_hull(from, down, HEAT, query);
        let inflictor = ship.body().origin;
        if hit.transient && hit.entity.is_none() {
            let burn = DamageInfo::new(amount, DMG_BURN, inflictor);
            scene.player_damage.push(burn);
        } else if let Some(burns) = hit.entity {
            scene.entity_damage.push(Damage {
                target: DamageTarget::Entity(burns),
                amount,
                kind: DMG_BURN,
                dissolve: false,
                direction: -Vec3::Z,
                origin: inflictor,
                attacker: Attacker::Entity(id),
            });
        }
    }
}

/// UpdateRotorSoundPitch and its kin after a think.
fn sound(ship: &mut Dropship, stage: &Stage, scene: &mut Scene, id: usize, altitude: f32) {
    let player = (stage.player.feet, stage.player.velocity);
    for (name, op) in ship.sound(altitude, player) {
        say(scene, id, name, op);
    }
}

/// StopLoopingSounds.
fn silence(ship: &mut Dropship, scene: &mut Scene, id: usize) {
    if ship.sounds.stop() {
        for name in sounds::NAMES {
            say(scene, id, name, PatchOp::Destroy);
        }
    }
}

fn remove(scene: &mut Scene, id: usize) {
    let state = &mut scene.states[id];
    (state.killed, state.visible, state.enabled) = (true, false, false);
}

/// Spawn: what it carries. A container or a jeep comes out of hiding; another ship that carried it
/// has to be gone.
fn load_up(
    ship: &mut Dropship,
    squadron: &mut Squadron,
    (world, scene): (&World, &mut Scene),
    id: usize,
    out: &mut Vec<Command>,
) {
    let entity = &world.entities[id];
    let load = match ship.load {
        Load::Apc => named(world, entity.get("APCVehicleName").unwrap_or(""))
            .filter(|&car| !scene.states[car].killed),
        _ => parts::load_of(entity).filter(|&load| squadron.carrier(load).is_none()),
    };
    if let Some(load) = load.filter(|_| ship.load != Load::Apc) {
        let state = &mut scene.states[load];
        (state.killed, state.visible, state.enabled) = (false, true, true);
        if ship.load == Load::Soldiers {
            let health = scene
                .skill
                .get("sk_dropship_container_health", container::HEALTH);
            squadron.containers.insert(load, Container::new(health));
        }
    }
    ship.load_up(load, ship.hold, out);
}

/// Its load hangs where it holds it. Something with a body of its own waits for the physics.
fn hold_load(
    ship: &Dropship,
    squadron: &mut Squadron,
    physics: &Physics,
    scene: &mut Scene,
    id: usize,
) {
    let Some(load) = ship.carried else { return };
    let body = ship.body();
    let turn = angles(body.angles);
    let origin = body.origin + turn * ship.hold.origin;
    let rotation = turn * ship.hold.rotation;
    if physics.entity_body(load).is_some() {
        squadron.hauls.push(Haul {
            ship: id,
            load,
            // The physics carries it on to there.
            origin: origin - body.velocity * scene.tick_dt,
            rotation,
            velocity: body.velocity,
        });
    } else {
        let state = &mut scene.states[load];
        (state.origin, state.rotation) = (origin, rotation);
    }
}

impl AiRuntime {
    pub(super) fn tick_dropships(
        &mut self,
        world: &World,
        scene: &mut Scene,
        physics: &Physics,
        player: PlayerState,
    ) {
        if scene.parts.dropships.scan(world) {
            self.applied_relationships.stale = true;
        }
        if scene.parts.dropships.ships.is_empty() {
            return;
        }
        let stage = Stage {
            world,
            physics,
            player,
        };
        let mut squadron = std::mem::take(&mut scene.parts.dropships);
        squadron.paths.refresh(&scene.trains);
        let ids: Vec<usize> = squadron.ships.keys().copied().collect();
        for id in ids {
            self.tick_dropship(&stage, scene, &mut squadron, id);
        }
        let containers: Vec<usize> = squadron.containers.keys().copied().collect();
        for id in containers {
            self.tick_container(&stage, scene, &mut squadron, id);
        }
        scene.parts.dropships = squadron;
    }

    fn tick_dropship(
        &mut self,
        stage: &Stage,
        scene: &mut Scene,
        squadron: &mut Squadron,
        id: usize,
    ) {
        let inputs = squadron.take_inputs(id);
        let Some(mut ship) = squadron.ships.remove(&id) else {
            return;
        };
        let gone = ship.craft.gone_at.is_some_and(|at| scene.time >= at);
        if gone || scene.states[id].killed || !scene.states[id].visible {
            silence(&mut ship, scene, id);
            // What hangs on it goes with it.
            if ship.craft.placed {
                remove(scene, id);
                if let Some(load) = ship.carried.take() {
                    remove(scene, load);
                }
            }
            squadron.ships.insert(id, ship);
            return;
        }
        let mut out = Vec::new();
        let new = !ship.craft.placed;
        let flight = &mut ship.flight;
        place(
            (&mut ship.craft, &mut flight.body, &mut ship.pather),
            scene,
            id,
        );
        if new {
            load_up(&mut ship, squadron, (stage.world, scene), id, &mut out);
        }
        troops::look_for_troop(&mut ship, stage, scene, id);
        let thinks = ship.craft.thinks(scene.time);
        if thinks || !inputs.is_empty() || !out.is_empty() {
            let tells = (&inputs[..], out);
            self.run_dropship(stage, scene, (&mut *squadron, &mut ship), id, tells);
        }
        let (hull, past) = (ship.hull(), itself(&ship, id));
        let moves = (&mut ship.craft, &mut ship.flight.body);
        carry(moves, (hull, &past), stage.physics, scene, id);
        hold_load(&ship, squadron, stage.physics, scene, id);
        if thinks {
            let from = ship.washes_from();
            ship.craft.wash_at = from.map(|from| stage.under(from));
            stage.raise_dust(scene, ship.flight.body.origin, ship.craft.wash_at);
        }
        self.blow_away(&mut ship.craft, stage, scene);
        squadron.ships.insert(id, ship);
    }

    /// What the map told it, then its think when it is due.
    fn run_dropship(
        &mut self,
        stage: &Stage,
        scene: &mut Scene,
        (squadron, ship): (&mut Squadron, &mut Dropship),
        id: usize,
        (inputs, mut out): (&[(String, String)], Vec<Command>),
    ) {
        let enemy = self.dropship_enemy(id, ship, stage, scene);
        let sees = |from: Vec3, to: Vec3| stage.sees(from, to);
        let at = (&squadron.paths, scene.time);
        let looks = |ship: &Dropship| view(ship.body(), at, enemy, &sees);
        for (input, parameter) in inputs {
            // Some inputs are about what an entity is called elsewhere.
            let wanted = match input.as_str() {
                "landleavecrate" | "landtakecrate" => {
                    named(stage.world, ship.land_name.as_deref().unwrap_or(""))
                }
                "dropapc" => ship.carried,
                _ => named(stage.world, parameter),
            };
            let wanted = wanted.filter(|&id| !scene.states[id].killed);
            let health = |id: usize| {
                let car = scene.parts.apcs.cars.get(&id);
                car.map_or(scene.states[id].value, |apc| apc.health)
            };
            let wanted = wanted.map(|id| Named {
                id,
                origin: scene.states[id].origin,
                health: health(id),
            });
            ship.input(&looks(ship), (input, parameter), wanted, &mut out);
        }
        if ship.craft.thinks(scene.time) {
            let facts = stage.facts(ship, scene, id, enemy);
            if ship.picking_up.is_some() && facts.pickup.is_none() {
                ship.picking_up = None;
            }
            for node in ship.think(&looks(ship), &facts, &mut out) {
                scene.fire(node, "OnPass", id);
            }
            sound(ship, stage, scene, id, facts.altitude);
        }
        // A command may bring another.
        while !out.is_empty() {
            for command in std::mem::take(&mut out) {
                let hers = (&mut *squadron, &mut *ship);
                self.dropship_command(command, (stage, scene), hers, id, &mut out);
            }
        }
    }

    fn dropship_command(
        &mut self,
        command: Command,
        (stage, scene): (&Stage, &mut Scene),
        (squadron, ship): (&mut Squadron, &mut Dropship),
        id: usize,
        out: &mut Vec<Command>,
    ) {
        let noise = |kind: u32, at: Vec3, volume: f32, duration: f64| Noise {
            kind,
            at,
            volume,
            duration,
        };
        match command {
            Command::Fire(output) => scene.fire(id, output, id),
            Command::Activity(activity) => {
                scene.ai_set_activity(stage.world, id, activity);
            }
            Command::Container(sequence) => {
                if let Some(load) = ship.carried {
                    scene.animate(stage.world, load, sequence, false);
                }
            }
            Command::Troop(soldier) => self.let_out(soldier, (stage, scene), ship, id),
            Command::Dustoff(npc, soldier) => {
                let goal = ship.dustoffs[soldier].as_deref().unwrap_or("");
                self.dust_off(npc, goal, (stage, scene));
            }
            // Something with a body of its own falls from there; a container stands.
            Command::Release(load, velocity) => {
                let state = &scene.states[load];
                let (origin, rotation) = (state.origin, state.rotation);
                let pose = stage
                    .physics
                    .entity_pose(load)
                    .unwrap_or((origin, rotation));
                squadron.hauls.push(Haul {
                    ship: id,
                    load,
                    origin: pose.0,
                    rotation: pose.1,
                    velocity,
                });
            }
            Command::Grab(load) => {
                let body = ship.body();
                let ship_at = Mat4::from_rotation_translation(angles(body.angles), body.origin);
                let state = &scene.states[load];
                let held = stage.physics.entity_pose(load);
                let (at, turned) = held.unwrap_or((state.origin, state.rotation));
                let offset = ship_at.inverse() * Mat4::from_rotation_translation(turned, at);
                let (_, rotation, origin) = offset.to_scale_rotation_translation();
                ship.load_up(Some(load), Hold { origin, rotation }, out);
            }
            Command::Danger(at) => {
                for kind in [sound::DANGER, sound::PHYSICS_DANGER] {
                    scene.noises.push(noise(kind, at, 400., BRIEFLY));
                }
            }
            Command::Burn(down, amount) => stage.heat(ship, scene, id, (down, amount)),
            Command::Shot(round) => {
                self.fire_dropship_gun(round, scene, id);
                self.muzzle_flashes
                    .extend(ship.carried.map(|load| (load, "COMBINE muzzle".into())));
                // DoImpactEffect.
                let hit = stage.physics.shot_ray(
                    round.from,
                    round.direction,
                    gun::REACH,
                    &itself(ship, id),
                );
                if let Some(hit) = hit {
                    let kind = sound::DANGER;
                    scene.noises.push(noise(kind, hit.position, 120., 0.3));
                }
            }
        }
    }

    fn fire_dropship_gun(&mut self, round: gun::Round, scene: &Scene, id: usize) {
        self.shots.push(NpcShot {
            attacker: id,
            weapon: super::super::dropship::CLASS.into(),
            origin: round.from,
            directions: vec![round.direction],
            damage: scene.skill.get("sk_npc_dmg_dropship", 5.),
            ammo_type: "CombineCannon".into(),
            tracer: true,
            missile: false,
            gun: None,
        });
    }

    /// UpdateEnemy: the middle of whom it shoots at.
    fn dropship_enemy(
        &self,
        id: usize,
        ship: &mut Dropship,
        stage: &Stage,
        scene: &Scene,
    ) -> Option<Vec3> {
        let looker = &*ship;
        let seeker = Seeker {
            id,
            from: looker.body().origin,
            reach: LOOK_DISTANCE,
            remembers: looker.enemy.filter(|_| looker.remembers(scene.time)),
            sees: &|_, eyes| stage.spots(looker, eyes),
        };
        let found = self.seek_enemy(&seeker, stage.world, scene, stage.player);
        ship.enemy = found.map(|found| found.entity);
        let found = found?;
        if found.visible {
            ship.last_seen = scene.time;
        }
        Some(match found.entity {
            PLAYER => stage.player.center(),
            npc => scene.states[npc].origin + Vec3::Z * center_z(stage.world, npc),
        })
    }

    /// What hits did to a container, and the smoke out of it.
    fn tick_container(
        &mut self,
        stage: &Stage,
        scene: &mut Scene,
        squadron: &mut Squadron,
        id: usize,
    ) {
        let orders = squadron.take_orders(id);
        if scene.states[id].killed || !scene.states[id].visible {
            return;
        }
        let carrier = squadron.carrier(id);
        let velocity = carrier.map_or(Vec3::ZERO, |ship| squadron.ships[&ship].body().velocity);
        for order in orders {
            match order {
                Order::Chunk(at) => {
                    let at = stage.physics.entity_closest_point(id, at).unwrap_or(at);
                    // AddSmokeTrail's blast and the quarter's own are one here; both shake.
                    blast(scene, at, stage.player);
                    shake(scene, at, stage.player);
                    self.throw_piece(stage, scene, id, velocity);
                }
                Order::ComeApart => {
                    let ship = carrier.and_then(|ship| squadron.ships.get_mut(&ship));
                    if let (Some(ship), Some(carrier)) = (ship, carrier) {
                        lose_load(ship, scene, (carrier, id));
                    }
                    self.come_apart(stage, scene, id, velocity);
                    return;
                }
            }
        }
        let Some(own) = squadron.containers.get_mut(&id) else {
            return;
        };
        for puff in own.trails.puffs(scene.time) {
            let from = scene.attachment_frames(stage.world, id, &container::SMOKES[puff..=puff]);
            let at = from[0].map_or(scene.states[id].origin, |frame| frame.w_axis.truncate());
            let drifts = velocity + Vec3::Z * crate::apc::SMOKE_RISES;
            effect(scene, EffectKind::CarSmoke, at, drifts);
        }
    }

    /// RandomPointInBounds of a container.
    fn point_in(&mut self, stage: &Stage, scene: &Scene, id: usize) -> Vec3 {
        let origin = scene.states[id].origin;
        let bounds = stage.physics.entity_world_bounds(id);
        let (low, high) = bounds.unwrap_or((origin - AROUND, origin + AROUND));
        low + (high - low) * Vec3::new(self.random(), self.random(), self.random())
    }

    /// ThrowFlamingGib.
    fn throw_piece(&mut self, stage: &Stage, scene: &mut Scene, id: usize, velocity: Vec3) {
        let at = self.point_in(stage, scene, id);
        self.throw_chunk((id, velocity), at, PIECE_PITCH, scene);
    }

    /// CreateCorpse.
    fn come_apart(&mut self, stage: &Stage, scene: &mut Scene, id: usize, velocity: Vec3) {
        let at = self.point_in(stage, scene, id);
        fireball(scene, at);
        let more = (PIECES.1 - PIECES.0 + 1) as f32 * self.random();
        for _ in 0..PIECES.0 + (more as usize).min(PIECES.1 - PIECES.0) {
            self.throw_piece(stage, scene, id, velocity);
        }
        let air = Air {
            world: stage.world,
            physics: stage.physics,
            hull: HullType::LargeCentered.bounds(),
            id,
        };
        break_body(&air, scene, (velocity, Vec3::ZERO));
        scene.states[id].enabled = false;
    }
}

/// DropSoldierContainer: the ship says so, and a soldier on his way out dies.
fn lose_load(ship: &mut Dropship, scene: &mut Scene, (id, load): (usize, usize)) {
    let (output, left) = ship.lose_container();
    match left {
        Some(left) => scene.fire_value(id, output, left, id),
        None => scene.fire(id, output, id),
    }
    let Some(troop) = ship.last_troop.filter(|&npc| !scene.states[npc].killed) else {
        return;
    };
    scene.entity_damage.push(Damage {
        target: DamageTarget::Entity(troop),
        // His whole health.
        amount: scene.states[troop].value.max(f32::from(u8::MAX)),
        kind: 0,
        dissolve: false,
        direction: -Vec3::Z,
        origin: scene.states[load].origin,
        attacker: Attacker::Entity(id),
    });
}

#[cfg(test)]
mod tests;
