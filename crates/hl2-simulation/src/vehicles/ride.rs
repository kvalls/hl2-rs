//! The player in a vehicle (`CBasePlayer::GetInVehicle`, `CBaseServerVehicle::HandlePassengerEntry`
//! and `HandlePassengerExit`): from the Use key into the seat, his view there, and out again.
//! `Passenger` and `Ride`, what goes to and comes from the host, are those of @OrbitalMan's PR #5,
//! whose choreographed vehicle holds the player in the same way.

use glam::{Mat4, Vec3};
use modkit_core::{movement::TICK, World};
use source_assets::vehicle_models::{Entry, VehicleModel};

use super::{
    airboat::gun::{self, Bullet},
    exits::{Exit, EYE_HEIGHT},
    seat::SeatEvent,
    view::{Blend, EyeSpring, Look},
    Vehicles, EYES, FEET,
};
use crate::{
    entities::Scene,
    gameplay::{apply_hit, bullet_impulse, HitSource, NpcBullets, MAX_TRACE_LENGTH},
    physics::Physics,
    player_damage::{DMG_CRUSH, DMG_RADIATION, DMG_VEHICLE},
    projectiles::quat_angles,
};

/// The player as the host knows him, angles in degrees, pitch positive down.
#[derive(Clone, Copy, Debug)]
pub struct Passenger {
    pub eye: Vec3,
    pub angles: Vec3,
    /// Pitch and yaw the mouse added since the last tick.
    pub turned: (f32, f32),
    pub dead: bool,
}

/// Where a tick leaves the player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ride {
    /// In the vehicle: where he sits, and his view.
    Seated { feet: Vec3, eye: Vec3, angles: Vec3 },
    /// Out of it, on his feet.
    Left { feet: Vec3, angles: Vec3 },
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Riding {
    pub vehicle: usize,
    /// The view's way in or out while an animation runs, and the feet a way out leads to.
    blend: Option<Blend>,
    exit: Option<Vec3>,
    look: Look,
    spring: EyeSpring,
}

impl Riding {
    /// The same ride in the vehicle `id` of the next map: he keeps his seat and his view.
    pub(super) fn across(self, id: usize) -> Self {
        Self {
            vehicle: id,
            spring: EyeSpring::default(),
            blend: None,
            exit: None,
            ..self
        }
    }
}

const KEYS_HINT: &str = "#Valve_Hint_BoatKeys";
/// The activator of the outputs: the local player.
const PLAYER: usize = usize::MAX;

impl Scene {
    /// The player's tick in a vehicle, after the physics step; `None` while he is in none.
    pub fn ride(
        &mut self,
        world: &World,
        physics: &mut Physics,
        player: Passenger,
    ) -> Option<Ride> {
        let waiting = self.vehicles.boarding.is_some() || self.vehicles.arriving.is_some();
        if self.vehicles.ride.is_none() && !waiting {
            return None;
        }
        let mut vehicles = std::mem::take(&mut self.vehicles);
        if let Some(crossing) = vehicles.arriving.take() {
            self.arrive(world, physics, &mut vehicles, crossing);
        }
        let mut stage = Stage {
            scene: self,
            vehicles: &mut vehicles,
            world,
            physics,
            player,
        };
        let ride = stage.tick();
        self.vehicles = vehicles;
        ride
    }

    /// Starts a sequence and returns its length.
    fn play_seat(&mut self, world: &World, id: usize, name: &str) -> Option<f32> {
        if !self.animate(world, id, name, false) {
            return None;
        }
        let instance = (world.model_instances.iter()).find(|i| i.entity == Some(id))?;
        let rig = world.rigs.get(&instance.asset_key())?;
        let clip = rig.clips.get(&self.states[id].animation.to_lowercase())?;
        Some(clip.duration().max(TICK))
    }

    /// `GetEntryAnimForPoint`: the entry of the box the player's eye is in.
    fn entry<'a>(
        &self,
        world: &World,
        (id, model): (usize, &'a VehicleModel),
        eye: Vec3,
    ) -> Entry<'a> {
        let instance = (world.model_instances.iter()).find(|i| i.entity == Some(id));
        let rig = instance.and_then(|i| world.rigs.get(&i.asset_key()));
        let Some(rig) = rig else {
            return Entry::Outside;
        };
        let state = &self.states[id];
        let base = Mat4::from_rotation_translation(state.rotation, state.origin);
        let skin = self.actor_matrices(rig, id);
        model.entry_at(|bone| {
            let bound = rig.bones.get(bone)?.inverse_bind.inverse();
            let frame = base * *skin.get(bone)? * bound;
            Some(frame.inverse().transform_point3(eye))
        })
    }
}

struct Stage<'a> {
    scene: &'a mut Scene,
    vehicles: &'a mut Vehicles,
    world: &'a World,
    physics: &'a mut Physics,
    player: Passenger,
}

impl Stage<'_> {
    fn tick(&mut self) -> Option<Ride> {
        if let Some(id) = self.vehicles.boarding.take() {
            self.board(id);
        }
        let mut riding = self.vehicles.ride.take()?;
        let id = riding.vehicle;
        self.follow_body(id);
        // A removed vehicle lets go of its driver, and any of a dead one (Event_Dying).
        if self.player.dead || self.scene.states[id].dead() {
            return Some(self.let_go(id));
        }
        let events = self.vehicles.all.get_mut(&id)?.seat.advance(TICK);
        self.tell(id, &events);
        let frames = self.scene.attachment_frames(self.world, id, &[EYES, FEET]);
        let [Some(eyes), feet] = frames[..] else {
            return Some(self.let_go(id));
        };
        let seat = (eyes.w_axis.truncate(), frame_angles(&eyes));
        if events.contains(&SeatEvent::PlayerOff) {
            let feet = riding.exit.unwrap_or(seat.0 - EYE_HEIGHT);
            return Some(Ride::Left {
                feet,
                angles: seat.1.with_z(0.),
            });
        }
        if events.contains(&SeatEvent::Seated) {
            riding.blend = None;
            riding.look = Look::default();
            self.hint(KEYS_HINT);
        }
        // The vehicle keeps these off him; what it passes on is marked (OnTakeDamage,
        // PassengerShouldReceiveDamage).
        (self.scene.player_damage).retain(|hit| {
            hit.kind & DMG_VEHICLE != 0 || hit.kind & (DMG_RADIATION | DMG_CRUSH) == 0
        });
        if std::mem::take(&mut self.vehicles.leaving) {
            if let Some(left) = self.leave(&mut riding, seat.1) {
                return Some(left);
            }
        }
        let feet = feet.map_or(seat.0 - EYE_HEIGHT, |frame| frame.w_axis.truncate());
        let (eye, angles) = self.view(&mut riding, seat);
        self.vehicles.ride = Some(riding);
        self.shoot(id, eye, angles);
        Some(Ride::Seated { feet, eye, angles })
    }

    /// The scene learns where the step left the vehicle; else the driver's eyes would trail
    /// what he sits in by a tick.
    fn follow_body(&mut self, id: usize) {
        if let Some((origin, rotation)) = self.physics.entity_pose(id) {
            let state = &mut self.scene.states[id];
            (state.origin, state.rotation) = (origin, rotation);
        }
    }

    fn board(&mut self, id: usize) {
        let taken = self.player.dead || self.vehicles.ride.is_some();
        self.follow_body(id);
        let Some(vehicle) = self.vehicles.all.get_mut(&id).filter(|_| !taken) else {
            return;
        };
        let stand = vehicle.stand(self.scene.states[id].rotation);
        if !self.scene.states[id].collides() || !vehicle.seat.can_enter(stand) {
            return;
        }
        let eye = self.player.eye;
        let animation = match self.scene.entry(self.world, (id, &vehicle.model), eye) {
            Entry::Outside => return,
            Entry::Anywhere => None,
            Entry::Animation(name) => self.scene.play_seat(self.world, id, name),
        };
        let events = vehicle.seat.enter(animation);
        let frame = (self.scene.attachment_frames(self.world, id, &[EYES]).pop()).flatten();
        let seat = frame.map_or((eye, self.player.angles), |frame| {
            (frame.w_axis.truncate(), frame_angles(&frame))
        });
        let start = |seconds| {
            Blend::new(
                (self.scene.time, seconds),
                (eye, self.player.angles),
                seat.1,
            )
        };
        self.vehicles.ride = Some(Riding {
            vehicle: id,
            blend: animation.map(start),
            exit: None,
            look: Look::default(),
            spring: EyeSpring::at(seat.0),
        });
        self.vehicles.leaving = false;
        self.tell(id, &events);
    }

    /// The Use key in the seat (`ItemPostFrame`). With no room to stand anywhere he stays.
    fn leave(&mut self, riding: &mut Riding, seat: Vec3) -> Option<Ride> {
        let id = riding.vehicle;
        let vehicle = self.vehicles.all.get_mut(&id)?;
        if !vehicle
            .seat
            .can_exit(vehicle.stand(self.scene.states[id].rotation))
        {
            return None;
        }
        let Passenger { eye, angles, .. } = self.player;
        let exit = (self.scene).find_exit(
            self.world,
            self.physics,
            (id, &vehicle.model),
            (eye, angles.y),
        );
        let (animation, feet) = match exit {
            None => {
                self.scene.sounds.push("HL2Player.UseDeny".into());
                return None;
            }
            Some(Exit::Plain { feet }) => (None, feet),
            Some(Exit::Animated { name, feet }) => {
                (self.scene.play_seat(self.world, id, &name), feet)
            }
        };
        let events = vehicle.seat.exit(animation);
        self.hint("");
        self.tell(id, &events);
        let Some(seconds) = animation else {
            let angles = angles.with_z(0.);
            return Some(Ride::Left { feet, angles });
        };
        riding.blend = Some(Blend::new((self.scene.time, seconds), (eye, angles), seat));
        riding.exit = Some(feet);
        None
    }

    /// Out at once, whatever is around: his vehicle is gone, or he is dead.
    fn let_go(&mut self, id: usize) -> Ride {
        if let Some(vehicle) = self.vehicles.all.get_mut(&id) {
            let events = vehicle.seat.exit(None);
            self.tell(id, &events);
        }
        let feet = self.player.eye - EYE_HEIGHT;
        Ride::Left {
            feet: self.scene.plain_exit_or(self.physics, id, feet),
            angles: self.player.angles.with_z(0.),
        }
    }

    fn view(&self, riding: &mut Riding, seat: (Vec3, Vec3)) -> (Vec3, Vec3) {
        if let Some(blend) = &mut riding.blend {
            let end = riding.exit.map(|feet| feet + EYE_HEIGHT);
            riding.spring = EyeSpring::at(seat.0);
            return blend.view(self.scene.time, seat, end);
        }
        let throttle = (self.vehicles.all.get(&riding.vehicle)).map_or(0., |v| v.throttle());
        riding.look.turn(self.player.turned, throttle, TICK);
        let forward = crate::physics::angles(seat.1) * Vec3::X;
        let eye = riding.spring.step(seat.0, forward, TICK);
        (eye, riding.look.from(seat.1))
    }

    /// UTIL_HudHintText: a hint about the keys; an empty one takes it away.
    fn hint(&mut self, text: &str) {
        self.scene.intro.key_hint = Some((text.to_owned(), self.scene.time));
    }

    /// The gun follows the view, and fires while the driver holds the attack key.
    fn shoot(&mut self, id: usize, eye: Vec3, angles: Vec3) {
        let vehicles = &mut *self.vehicles;
        let Some(vehicle) = vehicles.all.get_mut(&id) else {
            return;
        };
        if !vehicle.gun.mounted || vehicle.seat.moving() {
            return;
        }
        let forward = crate::physics::angles(angles) * Vec3::X;
        let seen = (self.physics).bullet_ray(eye, forward, MAX_TRACE_LENGTH, &[id]);
        let at = seen.map_or(eye + forward * MAX_TRACE_LENGTH, |hit| hit.position);
        let frame = |scene: &Scene, name| {
            let mut frames = scene.attachment_frames(self.world, id, &[name]);
            frames.pop().flatten()
        };
        if let Some(gun) = frame(self.scene, "gun") {
            vehicle.gun.aim(gun, at);
            vehicle.looks.gun = (vehicle.gun.yaw, vehicle.gun.pitch);
            self.scene.parts.vehicles.insert(id, vehicle.looks);
        }
        let held = vehicles.keys.fire && vehicle.seat.drives();
        let clock = (self.scene.time, TICK);
        let volley = (vehicle.gun).trigger(id, held, clock, &mut self.scene.sounds);
        let Some((volley, muzzle)) = volley.zip(frame(self.scene, "muzzle")) else {
            return;
        };
        let start = muzzle.w_axis.truncate();
        let ahead = if vehicle.gun.stopped {
            muzzle.x_axis.truncate().normalize_or(forward)
        } else {
            (at - start).normalize_or(forward)
        };
        if volley.heavy {
            vehicles.shots.flashes.push(muzzle);
        }
        for bullet in vehicle.gun.bullets(volley, ahead) {
            let push = if volley.heavy { 1000. } else { 1. };
            let shot = (id, start, bullet, push);
            let uniform = &mut || vehicle.gun.uniform();
            let out = &mut vehicles.shots.bullets;
            fly(self.scene, self.world, self.physics, shot, uniform, out);
        }
    }

    /// The outputs, and the sounds of the engine.
    fn tell(&mut self, id: usize, events: &[SeatEvent]) {
        let now = self.scene.time;
        for event in events {
            let Some(vehicle) = self.vehicles.all.get_mut(&id) else {
                continue;
            };
            match event {
                SeatEvent::PlayerOn => {
                    (vehicle.noise).start(now, vehicle.start_length, &mut self.scene.sounds);
                    self.scene.fire(id, "PlayerOn", PLAYER);
                }
                SeatEvent::PlayerOff => {
                    vehicle.noise.stop(id, &mut self.scene.sounds);
                    vehicle.gun.silence(id, &mut self.scene.sounds);
                    self.scene.fire(id, "PlayerOff", PLAYER);
                }
                SeatEvent::Seated => {}
            }
        }
    }
}

/// One bullet of the gun of vehicle `id` from its muzzle, with `push` times the force of its ammo.
fn fly(
    scene: &mut Scene,
    world: &World,
    physics: &mut Physics,
    (id, start, bullet, push): (usize, Vec3, Bullet, f32),
    uniform: &mut dyn FnMut() -> f32,
    out: &mut NpcBullets,
) {
    let direction = bullet.direction;
    let hit = physics.bullet_ray(start, direction, gun::RANGE, &[id]);
    let end = (hit.as_ref()).map_or(start + direction * gun::RANGE, |hit| hit.position);
    (scene.ragdoll_impacts).push(crate::ragdolls::Impact::Shot { start, end });
    if bullet.tracer {
        out.tracers.push((id, start, end, false));
    }
    let Some(hit) = hit else {
        return;
    };
    // `apply_hit` gives the ammo's own force once.
    let more = bullet_impulse(gun::AMMO) * (push - 1.) / 39.37;
    physics.impulse_at(hit.entity, direction * more, hit.position);
    if bullet.impact {
        out.impacts.push((hit, direction));
    }
    let damage = scene.skill.get("sk_plr_dmg_airboat", 3.);
    let source = HitSource {
        player: true,
        npc: None,
        origin: start,
    };
    let blood = &mut out.blood;
    apply_hit(
        world,
        scene,
        physics,
        damage,
        gun::AMMO,
        &hit,
        direction,
        false,
        source,
        uniform,
        blood,
    );
}

fn frame_angles(frame: &Mat4) -> Vec3 {
    quat_angles(frame.to_scale_rotation_translation().1)
}
