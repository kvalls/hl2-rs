//! APCs in the world: `apc` holds the rules of the car's weapons, its damage and its gunner. This
//! stage tells the gunner whom he hunts and what the car sees, and carries out what they order.

use super::birds::Air;
use super::helicopters::seeker::Seeker;
use super::helicopters::{blast, effect, fireball, shake};
use super::scanners::break_body;
use super::zombies::enemy_distance;
use super::{center_z, AiRuntime, PlayerState, PLAYER};
use crate::ai_hull::{aim_height, HullType};
use crate::apc::missile::{Laser, Mark};
use crate::apc::yard::{Rocket, Yard};
use crate::apc::{self, Apc, Driver, Facts, GunLimits, Life, Order, Reach};
use crate::entities::Scene;
use crate::fire::Interactions;
use crate::gibs::PropBreak;
use crate::npc_weapons::NpcShot;
use crate::physics::Physics;
use crate::projectiles::EffectKind;
use crate::sounds::{entity_emitter, SoundRequest};
use glam::{Mat4, Vec3};
use modkit_core::World;

/// VECTOR_CONE_8DEGREES.
const GUN_CONE: f32 = 0.06976;
/// Its driver's hull (HULL_LARGE) stands on the middle of the car.
const DRIVER_HEIGHT: f32 = 80.;
const SMOKES: [&str; 4] = ["damage0", "damage1", "damage2", "damage3"];
/// Ignite of a dying one.
const BURNS: f32 = 60.;
/// Event_Killed: so many fireballs within a second, the first two without a sound.
const FIREBALLS: usize = 5;
const SILENT_FIREBALLS: usize = 2;

/// What this stage needs on every APC.
struct Stage<'a> {
    world: &'a World,
    physics: &'a Physics,
    player: PlayerState,
}

/// Where one of them is this tick.
struct Place {
    id: usize,
    /// WorldSpaceCenter, and EyePosition: the middle of the top of its box.
    center: Vec3,
    eye: Vec3,
    forward: Vec3,
    velocity: Vec3,
    /// `apc::ATTACHMENTS`.
    cannon: Vec3,
    muzzle: Mat4,
    gun_base: Mat4,
    gun: Mat4,
}

impl Stage<'_> {
    fn place(&self, scene: &Scene, id: usize) -> Option<Place> {
        let (motion, _) = self.physics.vehicle_motion(id)?;
        let body = self.physics.entity_body(id)?;
        let center = self.physics.bounds_center(body)?;
        let half = self.physics.entity_extents(id)? * 0.5;
        let frames = scene.attachment_frames(self.world, id, &apc::ATTACHMENTS);
        Some(Place {
            id,
            center,
            eye: center + motion.rotation * Vec3::Z * half.z,
            forward: motion.rotation * Vec3::Y,
            velocity: motion.velocity,
            cannon: frames[0]?.w_axis.truncate(),
            muzzle: frames[1]?,
            gun_base: frames[2]?,
            gun: frames[3]?,
        })
    }

    /// How far its gun turns.
    fn limits(&self, id: usize) -> Option<GunLimits> {
        let instance = (self.world.model_instances.iter()).find(|i| i.entity == Some(id))?;
        let rig = self.world.rigs.get(&instance.asset_key())?;
        let reach = |name: &str| {
            let pose = &rig.pose_parameters[rig.pose_parameter(name)?];
            Some(Reach {
                low: pose.start,
                high: pose.end,
            })
        };
        Some(GunLimits {
            yaw: reach(apc::YAW)?,
            pitch: reach(apc::PITCH)?,
        })
    }

    /// How a gunner sees his enemy, and how high they stand.
    fn mark(&self, scene: &Scene, enemy: usize) -> (Mark, f32) {
        if enemy == PLAYER {
            let player = &self.player;
            let mark = Mark {
                body: player.eye(),
                center: player.center(),
                velocity: player.velocity,
                bullseye: false,
            };
            return (mark, if player.crouched { 36. } else { 72. });
        }
        let feet = scene.states[enemy].origin;
        let class = self.world.entities[enemy].class();
        let middle = center_z(self.world, enemy);
        let mark = Mark {
            body: feet + Vec3::Z * aim_height(class, 0.5),
            center: feet + Vec3::Z * middle,
            velocity: Vec3::ZERO,
            bullseye: class == "npc_bullseye",
        };
        (mark, middle * 2.)
    }
}

impl AiRuntime {
    pub(super) fn tick_apcs(
        &mut self,
        world: &World,
        scene: &mut Scene,
        physics: &Physics,
        player: PlayerState,
    ) {
        let health = scene.skill.get("sk_apc_health", apc::HEALTH);
        if scene.parts.apcs.scan(world, health) {
            self.applied_relationships.stale = true;
        }
        if scene.parts.apcs.cars.is_empty() {
            return;
        }
        let stage = Stage {
            world,
            physics,
            player,
        };
        let mut yard = std::mem::take(&mut scene.parts.apcs);
        let now = scene.time;
        yard.blasts.retain(|&(at, point, loud)| {
            match loud {
                _ if at > now => {}
                true => fireball(scene, point),
                false => effect(scene, EffectKind::GrenadeExplosion, point, Vec3::Z),
            }
            at > now
        });
        let ids: Vec<usize> = yard.cars.keys().copied().collect();
        for id in ids {
            self.tick_apc(id, &mut yard, &stage, scene);
        }
        scene.parts.apcs = yard;
    }

    fn tick_apc(&mut self, id: usize, yard: &mut Yard, stage: &Stage, scene: &mut Scene) {
        yard.lasers.remove(&id);
        let mut orders = yard.take_orders(id);
        if !scene.states[id].collides() {
            return;
        }
        let Some(place) = stage.place(scene, id) else {
            return;
        };
        let Some(mut apc) = yard.cars.remove(&id) else {
            return;
        };
        let seat = scene.vehicles.cars.driver_of(id);
        if let Some((seat, mut gunner)) = seat.and_then(|s| Some((s, yard.gunners.remove(&s)?))) {
            if scene.time + 1e-6 >= gunner.next_think {
                gunner.next_think = scene.time + apc::THINK;
                let car = (&mut apc, &place);
                self.gunner_thinks((seat, &mut gunner), car, stage, scene, &mut orders);
            }
            let marked = gunner.enemy.filter(|_| apc.life == Life::Alive);
            if let Some(enemy) = marked {
                let laser = Laser {
                    mark: stage.mark(scene, enemy).0,
                    shooter: place.center,
                };
                yard.lasers.insert(id, laser);
                scene.vehicles.cars.rouse(seat);
            }
            yard.gunners.insert(seat, gunner);
        }
        scene.vehicles.cars.turn_gun(id, apc.aim);
        for order in orders {
            self.obey_apc(order, &place, yard, stage, scene);
        }
        for puff in apc.trails.puffs(scene.time) {
            let from = scene.attachment_frames(stage.world, id, &SMOKES[puff..=puff]);
            let at = from[0].map_or(place.center, |frame| frame.w_axis.truncate());
            let drifts = place.velocity + Vec3::Z * apc::SMOKE_RISES;
            effect(scene, EffectKind::CarSmoke, at, drifts);
        }
        yard.cars.insert(id, apc);
    }

    /// One think of whoever sits in it.
    fn gunner_thinks(
        &mut self,
        (seat, gunner): (usize, &mut Driver),
        (apc, place): (&mut Apc, &Place),
        stage: &Stage,
        scene: &mut Scene,
        orders: &mut Vec<Order>,
    ) {
        let carried = place.velocity.z.abs() >= apc::CARRIED_SPEED;
        let looks = apc.life == Life::Alive && !carried && !gunner.holds_fire;
        let mut visible = false;
        if gunner.armed() {
            let sees = |other: usize, eyes: Vec3| {
                let past = [place.id, seat, other];
                looks && stage.physics.sight_ray(place.eye, eyes, &past).is_none()
            };
            let seeker = Seeker {
                id: seat,
                from: place.center,
                reach: apc::ROCKET_RANGE.1,
                remembers: gunner.remembers(scene.time),
                sees: &sees,
            };
            let found = self.seek_enemy(&seeker, stage.world, scene, stage.player);
            gunner.enemy = found.map(|found| found.entity);
            visible = found.is_some_and(|found| found.visible);
        }
        let marked = gunner.enemy.map(|enemy| (enemy, stage.mark(scene, enemy)));
        let middle = place.center + Vec3::Z * DRIVER_HEIGHT * 0.5;
        if let Some(limits) = stage.limits(place.id) {
            let facts = Facts {
                now: scene.time,
                forward: place.forward,
                gun_base: place.gun_base,
                muzzle: (place.gun.inverse()).transform_point3(place.muzzle.w_axis.truncate()),
                limits,
                enemy: marked.map(|(_, (mark, height))| {
                    let heights = DRIVER_HEIGHT + height;
                    (enemy_distance(mark.center - middle, heights), mark.body)
                }),
                visible,
                remembered: marked.is_some_and(|(e, (mark, _))| e == PLAYER || mark.bullseye),
                carried,
            };
            gunner.think(apc, &facts, &mut || self.random(), orders);
        }
    }

    fn obey_apc(
        &mut self,
        order: Order,
        place: &Place,
        yard: &mut Yard,
        stage: &Stage,
        scene: &mut Scene,
    ) {
        let id = place.id;
        match order {
            Order::Sound(name) => scene.sounds.push(SoundRequest {
                emitter: Some(entity_emitter(id)),
                origin: Some(place.center),
                ..name.into()
            }),
            Order::Round => self.fire_apc_gun(place, scene),
            Order::Rocket(launch) => yard.rockets.push(Rocket {
                apc: id,
                from: place.cannon,
                launch,
            }),
            Order::Output(name, by) => scene.fire(id, name, by.activator()),
            Order::Chunk(at) => {
                let at = stage.physics.entity_closest_point(id, at).unwrap_or(at);
                blast(scene, at, stage.player);
                self.throw_chunk((id, place.velocity), at, (-40., 0.), scene);
            }
            Order::BlowUp => self.blow_up_apc(place, yard, stage, scene),
            Order::Wreck => {
                scene.fires.extinguish(id, place.center);
                let air = Air {
                    world: stage.world,
                    physics: stage.physics,
                    hull: HullType::LargeCentered.bounds(),
                    id,
                };
                break_body(&air, scene, (place.velocity, Vec3::ZERO));
            }
        }
    }

    /// FireMachineGun's round.
    fn fire_apc_gun(&mut self, place: &Place, scene: &Scene) {
        let forward = place.muzzle.x_axis.truncate().normalize_or(place.forward);
        let direction = crate::func_tank::scatter(forward, GUN_CONE, &mut || self.uniform());
        self.shots.push(NpcShot {
            attacker: place.id,
            weapon: apc::CLASS.into(),
            origin: place.muzzle.w_axis.truncate(),
            directions: vec![direction],
            damage: scene.skill.get("sk_npc_dmg_ar2", 3.),
            ammo_type: "AR2".into(),
            tracer: true,
            missile: false,
            gun: None,
        });
        let flash = (place.id, "COMBINE muzzle".into());
        self.muzzle_flashes.push(flash);
    }

    /// Event_Killed: fireballs all over it, chunks, and it burns.
    fn blow_up_apc(&mut self, place: &Place, yard: &mut Yard, stage: &Stage, scene: &mut Scene) {
        let (low, high) = (stage.physics.entity_world_bounds(place.id))
            .unwrap_or((place.center - 60., place.center + 60.));
        for i in 0..FIREBALLS {
            let share = Vec3::new(self.random(), self.random(), self.random());
            let at = scene.time + f64::from(self.random());
            let loud = i >= SILENT_FIREBALLS;
            yard.blasts.push((at, low + (high - low) * share, loud));
        }
        shake(scene, place.center, stage.player);
        for _ in 0..1 + (self.random() * 4.) as usize {
            self.throw_chunk((place.id, place.velocity), place.center, (-20., 20.), scene);
        }
        let flammable = Interactions {
            flammable: true,
            ..Interactions::default()
        };
        let size = (high - low).truncate().element_sum() * 0.5;
        let (origin, now) = (place.center, scene.time);
        (scene.fires).ignite(place.id, flammable, BURNS, size, origin, now);
    }

    /// One of the pieces that a car or a container of this speed throws. They do not burn yet.
    pub(super) fn throw_chunk(
        &mut self,
        (entity, velocity): (usize, Vec3),
        at: Vec3,
        pitch: (f32, f32),
        scene: &mut Scene,
    ) {
        let kinds = apc::CHUNKS.len();
        let kind = ((self.random() * kinds as f32) as usize).min(kinds - 1);
        let pitch = pitch.0 + (pitch.1 - pitch.0) * self.random();
        let turn = crate::physics::angles(Vec3::new(pitch, self.random() * 360., 0.));
        let speed = 300. + 600. * self.random();
        let spin = Vec3::new(self.uniform(), self.uniform(), self.uniform());
        scene.prop_breaks.push(PropBreak {
            entity,
            model_key: apc::CHUNKS[kind].into(),
            origin: at,
            rotation: turn,
            velocity: turn * Vec3::X * speed + velocity,
            angular_velocity: spin * std::f32::consts::PI,
            center_of_mass: at,
            skin: 0,
            brush_chunks: None,
        });
    }
}

#[cfg(test)]
mod tests;
