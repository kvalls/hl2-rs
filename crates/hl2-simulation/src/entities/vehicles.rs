//! `prop_vehicle_choreo_generic`: a seat the map puts the player into, whose model moves his view
//! (Source SDK `game/server/vehicle_choreo_generic.cpp`, `game/server/vehicle_baseserver.cpp` and
//! `game/shared/vehicle_viewblend_shared.cpp`). Not here: the entry hitboxes, the `Open`, `Close`
//! and `Viewlock` inputs, the line of sight to an exit, the vehicle's sounds and NPC passengers.
use super::{inputs::Delivery, turning::angle_diff, Scene};
use crate::{physics, projectiles::quat_angles};
use glam::{Mat4, Vec2, Vec3};
use modkit_core::{animation::simple_spline, movement::CollisionWorld, Entity, World};
use source_assets::{keyvalues, vpk::Vfs};
use std::collections::BTreeMap;

pub const CLASS: &str = "prop_vehicle_choreo_generic";
/// `ignoreplayer`: the player moves through the vehicle, while +USE and shots meet it, also where
/// it hangs on an animated attachment.
pub(crate) fn passes_player(entity: &Entity) -> bool {
    entity.class() == CLASS && entity.get("ignoreplayer") == Some("1")
}

const EYES: &str = "vehicle_driver_eyes";
/// VEC_VIEW.
const EYE_HEIGHT: Vec3 = Vec3::new(0., 0., 64.);
/// VEC_HULL_MIN and VEC_HULL_MAX.
const HULL: (Vec3, Vec3) = (Vec3::new(-16., -16., 0.), Vec3::new(16., 16., 72.));

/// What the model and the vehicle script say about one vehicle.
#[derive(Clone, Debug, PartialEq)]
struct Spec {
    idle: String,
    /// `vehicle_entry` and `vehicle_exit` of the model's key values.
    entries: Vec<String>,
    exits: Vec<String>,
    /// `vehicle_view`: how far the player can look from where the seat faces.
    yaw: (f32, f32),
    pitch: (f32, f32),
    fov: f32,
}

impl Default for Spec {
    fn default() -> Self {
        Self {
            idle: String::new(),
            entries: Vec::new(),
            exits: Vec::new(),
            yaw: (-60., 60.),
            pitch: (-90., 38.),
            fov: 90.,
        }
    }
}

impl Spec {
    /// The `vehicle_view` block of a vehicle script; what it leaves out keeps its default.
    fn read_view(&mut self, script: &str) {
        let blocks = keyvalues::parse(script).unwrap_or_default();
        let Some(view) = (blocks.iter()).find(|b| b.key.eq_ignore_ascii_case("vehicle_view"))
        else {
            return;
        };
        let read = |key: &str, value: &mut f32| {
            let text = view.get(key).and_then(|e| e.text());
            if let Some(found) = text.and_then(|t| t.trim().parse().ok()) {
                *value = found;
            }
        };
        read("yawmin", &mut self.yaw.0);
        read("yawmax", &mut self.yaw.1);
        read("pitchmin", &mut self.pitch.0);
        read("pitchmax", &mut self.pitch.1);
        read("fov", &mut self.fov);
    }

    fn read_animations(&mut self, model: &str) {
        // The text starts with the bare name of its only block, `mdlkeyvalue`.
        let blocks = keyvalues::parse(model).unwrap_or_default();
        let names = |list: &str| {
            let found = blocks.iter().find_map(|root| root.get(list));
            let entries = found.map(|e| e.children()).unwrap_or_default();
            entries.iter().map(|e| e.key.clone()).collect()
        };
        self.entries = names("vehicle_entry");
        self.exits = names("vehicle_exit");
    }
}

/// The player as the host knows him, angles in degrees, pitch positive down.
#[derive(Clone, Copy, Debug)]
pub struct Passenger {
    pub eye: Vec3,
    pub angles: Vec3,
    /// Pitch and yaw the mouse and the keys added since the last tick.
    pub turned: Vec2,
    pub default_fov: f32,
    pub dead: bool,
}

/// Where a tick leaves the player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ride {
    /// In the vehicle: his view, and the field of view unless it is his own.
    Seated {
        eye: Vec3,
        angles: Vec3,
        fov: Option<f32>,
    },
    /// Out of it, on his feet.
    Left { feet: Vec3, angles: Vec3 },
}

#[derive(Clone, Copy, Debug)]
enum Phase {
    Entering(Blend),
    Seated,
    /// To the feet the exit ends at.
    Exiting(Blend, Vec3),
}

/// The view's way from where it was to where the enter or exit animation has it.
#[derive(Clone, Copy, Debug)]
struct Blend {
    start: f64,
    duration: f32,
    from: Vec3,
    /// The view's angles last tick, and the error from the animation's that is still left.
    angles: Vec3,
    error: Vec3,
    left: Vec3,
}

impl Blend {
    fn new(start: f64, duration: f32, from: Vec3, angles: Vec3, eyes: Vec3) -> Self {
        let error = angles_between(eyes, angles);
        Self {
            start,
            duration,
            from,
            angles,
            error,
            left: error,
        }
    }

    fn fraction(&self, time: f64) -> f32 {
        ((time - self.start) as f32 / self.duration).clamp(0., 1.)
    }

    /// The angles between the view's and `eyes`: the error fades with the spline, or sooner
    /// where the animation comes closer by itself, and never grows.
    fn turn(&mut self, eyes: Vec3, part: f32) -> Vec3 {
        let now = angles_between(eyes, self.angles);
        let faded = self.error * (1. - part);
        for i in 0..3 {
            for candidate in [now[i], faded[i]] {
                if candidate.abs() < self.left[i].abs() {
                    self.left[i] = candidate;
                }
            }
        }
        self.angles = eyes - self.left;
        self.angles
    }
}

fn angles_between(to: Vec3, from: Vec3) -> Vec3 {
    Vec3::new(
        angle_diff(to.x, from.x),
        angle_diff(to.y, from.y),
        angle_diff(to.z, from.z),
    )
}

#[derive(Clone, Copy, Debug)]
struct Current {
    vehicle: usize,
    phase: Phase,
    /// Pitch and yaw the player looks away from where the seat faces.
    look: Vec2,
}

#[derive(Debug, Default)]
pub struct Vehicles {
    specs: BTreeMap<usize, Spec>,
    /// The vehicle that takes the player next tick, and whether it skips its animation.
    boarding: Option<(usize, bool)>,
    current: Option<Current>,
    /// `ExitVehicle`, until the next tick looks at it.
    leaving: Option<usize>,
}

impl Vehicles {
    /// The player sits in a vehicle, or gets in or out (his weapon is holstered).
    pub fn occupied(&self) -> bool {
        self.current.is_some()
    }
}

/// CPropVehicleChoreoGeneric's inputs; `Lock` and `Unlock` are every entity's.
pub(super) fn input(scene: &mut Scene, d: &Delivery) -> bool {
    match d.input {
        "entervehicle" => scene.board(d.id, false),
        "entervehicleimmediate" => scene.board(d.id, true),
        "exitvehicle" => scene.passenger.leaving = Some(d.id),
        // +USE.
        "use" => {
            if !scene.states[d.id].locked {
                scene.board(d.id, false);
            }
        }
        _ => return false,
    }
    true
}

/// RemapAngleRange: flat up to `zero` degrees, the angle itself from `linear` on.
fn flatten(zero: f32, linear: f32, angle: f32) -> f32 {
    let size = angle.abs();
    if size < zero {
        0.
    } else if size <= linear {
        simple_spline((size - zero) / (linear - zero)) * linear * angle.signum()
    } else {
        angle
    }
}

/// RemapViewAngles with the curves of this class: a seat that leans a little is upright, and near
/// straight up or down the roll stays as it is.
fn level(eyes: Vec3) -> Vec3 {
    let pitch = flatten(10., 45., angle_diff(eyes.x, 0.));
    let roll = angle_diff(eyes.z, 0.);
    let keep = match eyes.x.abs() > 60. {
        true => 1. - ((pitch.abs() - 60.) / 20.).clamp(0., 1.),
        false => 1.,
    };
    let flat = flatten(5., 45., roll);
    Vec3::new(pitch, eyes.y, roll + (flat - roll) * keep)
}

fn frame_angles(frame: &Mat4) -> Vec3 {
    quat_angles(frame.to_scale_rotation_translation().1)
}

impl Scene {
    /// Reads the vehicle scripts and the animations the models name; vehicles rest in their
    /// first sequence.
    pub fn load_seats(&mut self, world: &World, vfs: &Vfs) {
        for (id, entity) in world.entities.iter().enumerate() {
            if entity.class() != CLASS {
                continue;
            }
            let read = |path: Option<&str>| vfs.read(path?).ok().flatten();
            let mut spec = Spec::default();
            if let Some(script) = read(entity.get("vehiclescript")) {
                spec.read_view(&String::from_utf8_lossy(&script));
            }
            let model = entity.get("model").unwrap_or_default();
            let keys = read(Some(model))
                .and_then(|mdl| source_assets::models::studio_keyvalues(&mdl).ok().flatten());
            spec.read_animations(&keys.unwrap_or_default());
            spec.idle = source_assets::animation::first_sequence_name(vfs, model)
                .ok()
                .flatten()
                .unwrap_or_default()
                .to_lowercase();
            self.states[id].animation.clone_from(&spec.idle);
            self.passenger.specs.insert(id, spec);
        }
    }

    /// The player sits in a vehicle of either kind, or gets in or out: a scene's seat or one that
    /// he drives. His weapon is holstered.
    pub fn in_vehicle(&self) -> bool {
        self.passenger.occupied() || self.vehicles.occupied()
    }

    /// +USE in a vehicle asks to get out (ItemPostFrame); false when the player is in none.
    pub fn use_from_seat(&mut self) -> bool {
        self.passenger.leaving = self.passenger.current.map(|c| c.vehicle);
        self.passenger.leaving.is_some() || self.vehicles.use_from_seat()
    }

    fn board(&mut self, id: usize, at_once: bool) {
        let entering = |c: &Current| c.vehicle == id && matches!(c.phase, Phase::Entering(_));
        if !self.passenger.current.as_ref().is_some_and(entering) {
            self.passenger.boarding = Some((id, at_once));
        }
    }

    /// The player's tick in a vehicle (CBasePlayer::VehicleThink, GetVehicleView): `None` while
    /// he is in none.
    pub fn ride_seat(
        &mut self,
        world: &World,
        collision: &impl CollisionWorld,
        player: Passenger,
    ) -> Option<Ride> {
        if let Some((id, at_once)) = self.passenger.boarding.take() {
            if self.passenger.current.is_none_or(|c| c.vehicle != id) {
                self.seat(world, id, at_once, player);
            }
        }
        let mut current = self.passenger.current?;
        let id = current.vehicle;
        let frame = self
            .attachment_frames(world, id, &[EYES])
            .pop()
            .flatten()
            .filter(|_| !self.states[id].killed && !player.dead);
        let Some(frame) = frame else {
            // A removed vehicle lets go of its driver, and any of a dead one (Event_Dying).
            return Some(self.leave(id, player.eye - EYE_HEIGHT, player.angles));
        };
        let raw = frame_angles(&frame);
        self.advance_phase(world, collision, (player, raw), &mut current);
        if let Phase::Exiting(blend, feet) = current.phase {
            if blend.fraction(self.time) >= 1. {
                return Some(self.leave(id, feet, Vec3::new(raw.x, raw.y, 0.)));
            }
        }
        if matches!(current.phase, Phase::Seated) {
            let spec = self.passenger.specs.entry(id).or_default();
            current.look += player.turned;
            current.look.x = current.look.x.clamp(spec.pitch.0, spec.pitch.1);
            current.look.y = current.look.y.clamp(spec.yaw.0, spec.yaw.1);
        }
        let ride = self.view_from_seat(&frame, player.default_fov, &mut current);
        self.passenger.current = Some(current);
        Some(ride)
    }

    /// CBasePlayer::GetInVehicle.
    fn seat(&mut self, world: &World, id: usize, at_once: bool, player: Passenger) {
        if self.states[id].killed || player.dead {
            return;
        }
        if let Some(previous) = self.passenger.current.take() {
            self.leave(previous.vehicle, player.eye - EYE_HEIGHT, player.angles);
        }
        self.passenger.leaving = None;
        self.fire(id, "PlayerOn", usize::MAX);
        let entry = self.passenger.specs.entry(id).or_default().entries.first();
        let blend = entry.cloned().filter(|_| !at_once).and_then(|name| {
            let eyes = self.play(world, id, &name)?;
            Some(Blend::new(
                self.time,
                eyes.1,
                player.eye,
                player.angles,
                eyes.0,
            ))
        });
        self.passenger.current = Some(Current {
            vehicle: id,
            phase: blend.map_or(Phase::Seated, Phase::Entering),
            look: Vec2::ZERO,
        });
    }

    /// Starts an animation: the angles of the eyes in its first frame, and its length.
    fn play(&mut self, world: &World, id: usize, name: &str) -> Option<(Vec3, f32)> {
        if !self.animate(world, id, name, false) {
            return None;
        }
        let instance = (world.model_instances.iter()).find(|i| i.entity == Some(id))?;
        let clip =
            (world.rigs.get(&instance.asset_key())?.clips).get(&self.states[id].animation)?;
        let eyes = self.attachment_frames(world, id, &[EYES]).pop().flatten()?;
        Some((frame_angles(&eyes), clip.duration().max(0.015)))
    }

    /// The end of the enter animation, and `ExitVehicle` once the vehicle is unlocked.
    fn advance_phase(
        &mut self,
        world: &World,
        collision: &impl CollisionWorld,
        (player, eyes): (Passenger, Vec3),
        current: &mut Current,
    ) {
        let id = current.vehicle;
        if let Phase::Entering(blend) = current.phase {
            if blend.fraction(self.time) >= 1. {
                current.phase = Phase::Seated;
                self.rest(id);
            }
        }
        let asked = self.passenger.leaving.take() == Some(id);
        // A refused exit is forgotten.
        if !asked || !matches!(current.phase, Phase::Seated) || self.states[id].locked {
            return;
        }
        let exits = self.passenger.specs.entry(id).or_default().exits.clone();
        let Some((name, feet)) = self.seat_exit(world, collision, id, &exits, player) else {
            // AllowBlockedExit: out at once, without an animation.
            let feet = self.plain_seat_exit(collision, id, player.eye - EYE_HEIGHT);
            let blend = Blend::new(self.time, 0.001, player.eye, player.angles, eyes);
            current.phase = Phase::Exiting(blend, feet);
            return;
        };
        let duration = self.play(world, id, &name).map_or(0.015, |(_, d)| d);
        let blend = Blend::new(self.time, duration, player.eye, player.angles, eyes);
        current.phase = Phase::Exiting(blend, feet);
    }

    /// GetExitAnimToUse with the class's legacy checks: of the exits whose attachment ends where
    /// the player has room, the one nearest to where he looks.
    fn seat_exit(
        &self,
        world: &World,
        collision: &impl CollisionWorld,
        id: usize,
        exits: &[String],
        player: Passenger,
    ) -> Option<(String, Vec3)> {
        let ahead = physics::angles(Vec3::Y * player.angles.y) * Vec3::X;
        let names: Vec<&str> = exits.iter().map(String::as_str).collect();
        let frames = self.attachment_frames(world, id, &names);
        let mut best: Option<(f32, String, Vec3)> = None;
        for (name, frame) in names.iter().zip(frames) {
            let Some(eye) = frame.map(|f| f.w_axis.truncate()) else {
                continue;
            };
            let to = ((eye - player.eye) * Vec3::new(1., 1., 0.)).normalize_or_zero();
            let toward = to.dot(ahead);
            if best.as_ref().is_some_and(|(b, ..)| toward < *b) {
                continue;
            }
            let feet = eye - EYE_HEIGHT;
            // A flat hull finds the ground, a standing one whether he fits there; without
            // ground so near he exits in the air (AllowMidairExit).
            let flat = Vec3::new(HULL.1.x, HULL.1.y, 1.);
            let down = collision.trace_hull(feet + EYE_HEIGHT, feet - EYE_HEIGHT, HULL.0, flat);
            let end = feet + EYE_HEIGHT * (1. - 2. * down.fraction);
            let blocked = match down.fraction < 1. {
                true => collision.trace_hull(end, end, HULL.0, HULL.1).start_solid,
                false => down.all_solid,
            };
            if blocked {
                continue;
            }
            best = Some((toward, (*name).to_owned(), end));
        }
        best.map(|(_, name, feet)| (name, feet))
    }

    /// GetPassengerExitPoint: a free way to a side of the vehicle, else where he sits.
    fn plain_seat_exit(&self, collision: &impl CollisionWorld, id: usize, seat: Vec3) -> Vec3 {
        let state = &self.states[id];
        let start = state.origin + Vec3::Z * 12.;
        let sides = [(90., 90.), (-90., 90.), (0., 100.), (180., 170.)].map(|(yaw, distance)| {
            state.rotation * physics::angles(Vec3::Y * yaw) * Vec3::Y * distance + start
        });
        let free = |end: &Vec3| {
            let way = collision.trace_hull(start, *end, HULL.0, HULL.1);
            way.fraction >= 1. && !way.start_solid
        };
        sides.into_iter().find(free).unwrap_or(seat)
    }

    /// SharedVehicleViewSmoothing.
    fn view_from_seat(&mut self, frame: &Mat4, default_fov: f32, current: &mut Current) -> Ride {
        let raw = frame_angles(frame);
        let seat = level(raw);
        let origin = frame.w_axis.truncate();
        let spec_fov = self.passenger.specs.entry(current.vehicle).or_default().fov;
        // Only a wider field of view than the player's own is the vehicle's.
        let widen = |part: f32| {
            (spec_fov > default_fov).then_some(default_fov + (spec_fov - default_fov) * part)
        };
        let time = self.time;
        let (eye, angles, fov) = match &mut current.phase {
            Phase::Entering(blend) => {
                let fraction = blend.fraction(time);
                let part = simple_spline(fraction);
                let eye = blend.from.lerp(origin, part);
                let angles = blend.turn(seat, part);
                (eye, angles, widen((fraction / 0.85).min(1.)))
            }
            Phase::Exiting(blend, feet) => {
                let fraction = blend.fraction(time);
                let part = simple_spline(fraction);
                let eye = origin.lerp(*feet + EYE_HEIGHT, part);
                let angles = blend.turn(seat, part);
                (eye, angles, widen(1. - (fraction / 0.85).min(1.)))
            }
            Phase::Seated => {
                // The view angles are the attachment's own plus the look, in the frame of the
                // vehicle; the leveled attachment takes the place of the real one.
                let base = self.states[current.vehicle].rotation;
                let local = quat_angles(base.inverse() * physics::angles(raw));
                let look = local + Vec3::new(current.look.x, current.look.y, 0.);
                let away = physics::angles(local).inverse() * physics::angles(look);
                let angles = quat_angles(physics::angles(seat) * away);
                (origin, angles, widen(1.))
            }
        };
        Ride::Seated { eye, angles, fov }
    }

    fn rest(&mut self, id: usize) {
        if let Some(spec) = self.passenger.specs.get(&id) {
            self.states[id].animation.clone_from(&spec.idle);
            self.states[id].animation_started = self.time;
        }
    }

    /// CBasePlayer::LeaveVehicle.
    fn leave(&mut self, id: usize, feet: Vec3, angles: Vec3) -> Ride {
        self.passenger.current = None;
        self.rest(id);
        self.fire(id, "PlayerOff", usize::MAX);
        Ride::Left { feet, angles }
    }
}

#[cfg(test)]
mod tests;
