//! Fixed-tick, Z-up movement with the Source SDK's rules.
use crate::{Liquid, Trace, World};
use glam::Vec3;
use serde::Serialize;
mod ground;
mod leash;
mod legs;
mod pushed;
pub mod water;
pub use leash::Leash;
pub use legs::{CROUCHED_VIEW, STANDING_VIEW};
pub const TICK: f32 = 0.015;
pub trait CollisionWorld {
    fn trace_hull(&self, start: Vec3, end: Vec3, mins: Vec3, maxs: Vec3) -> Trace;
    /// What a point is in, where the world has water.
    fn liquid(&self, _point: Vec3) -> Option<Liquid> {
        None
    }
}
impl CollisionWorld for World {
    fn trace_hull(&self, start: Vec3, end: Vec3, mins: Vec3, maxs: Vec3) -> Trace {
        self.trace(start, end, mins, maxs)
    }
    fn liquid(&self, point: Vec3) -> Option<Liquid> {
        crate::Liquids::new(&self.water_brushes).at(point)
    }
}
/// The ground surface's movement data (CGameMovement::CategorizeGroundSurface): the
/// surfaceprop friction and its game.maxSpeedFactor / game.jumpFactor.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct GroundSurface {
    /// The surfaceprop's physics friction (vphysics scale; 0.8 is normal).
    pub friction: f32,
    pub max_speed_factor: f32,
    pub jump_factor: f32,
}
impl Default for GroundSurface {
    fn default() -> Self {
        Self {
            friction: 0.8,
            max_speed_factor: 1.,
            jump_factor: 1.,
        }
    }
}
impl GroundSurface {
    /// m_surfaceFriction: friction x 1.25 ("0.8 feels normal for vphysics, 1.0 for
    /// players"), capped at 1.
    pub fn player_friction(&self) -> f32 {
        (self.friction * 1.25).min(1.)
    }
}
#[derive(Clone, Copy, Default)]
pub struct Input {
    pub forward: f32,
    pub side: f32,
    /// +moveup and +movedown: up or down in the water.
    pub up: f32,
    pub yaw: f32,
    /// Up is positive; a swimmer goes where he looks.
    pub pitch: f32,
    pub jump: bool,
    pub crouch: bool,
    pub sprint: bool,
    pub slow: bool,
    /// CBasePlayer::SetMaxSpeed from gameplay (e.g. the gravity gun's load); it also
    /// disables sprint (EnableSprint(false)). None keeps the normal speeds.
    pub max_speed: Option<f32>,
    /// The surface under the feet, categorized at the end of the previous tick (the
    /// host's lookup at the current feet). Default: friction 0.8, factors 1.
    pub surface: GroundSurface,
    /// The move constraint that holds the player (CBasePlayer::ActivateMovementConstraint).
    pub leash: Option<Leash>,
    /// m_bAllowAutoMovement is off: no step is climbed, and no crouch ends on the ground.
    pub no_steps: bool,
}
/// The player's hull around his feet: VEC_HULL_MIN, VEC_HULL_MAX and VEC_DUCK_HULL_MAX.
pub const HULL_MINS: Vec3 = Vec3::new(-16., -16., 0.);
pub const HULL_MAXS: Vec3 = Vec3::new(16., 16., 72.);
/// NON_JUMP_VELOCITY: whoever rises faster is off the ground.
const JUMP_SPEED: f32 = 140.;
const DUCKED_HULL_MAXS: Vec3 = Vec3::new(16., 16., 36.);
#[derive(Debug, Clone, Serialize)]
pub struct Player {
    pub feet: Vec3,
    pub velocity: Vec3,
    pub grounded: bool,
    pub crouched: bool,
    pub ticks: u64,
    pub eye_height: f32,
    jump_held: bool,
    surface_friction: f32,
    /// This step started a jump (SDK CheckJumpButton success).
    pub jumped: bool,
    /// This step landed; the fall speed carried from the last airborne tick.
    pub landed: Option<f32>,
    /// Dead players take no input and view from VEC_DEAD_VIEWHEIGHT (14 units).
    pub dead: bool,
    /// Where this step wanted to go (SDK m_outWishVel): on the ground the wished speed less
    /// what friction took, in the air only what the step added.
    pub wish_velocity: Vec3,
    /// The velocity this step's move set out with, before anything blocked it.
    pub swept_velocity: Vec3,
    /// CBaseEntity::GetBaseVelocity: what a push carries him along with (`set_base_velocity`).
    pub base_velocity: Vec3,
    /// CGameMovement::CheckStuck blocked this step: the hull starts inside a solid.
    pub stuck: bool,
    /// m_outStepHeight: how far StepMove raised the feet this step.
    pub step_height: f32,
    /// `Input::no_steps` of this tick.
    #[serde(skip)]
    no_steps: bool,
    /// m_StuckLast: the next stuck-table index (0 when not stuck).
    stuck_last: usize,
    /// m_flStuckCheckTime (server slot), in simulated seconds.
    stuck_check_time: f64,
    /// Gravity multiplier (1.0 normal, modified by trigger_gravity).
    pub gravity_scale: f32,
    /// m_nWaterLevel: how deep he is in (`water::FEET`, `WAIST`, `EYES`), and in what.
    pub water: u8,
    pub liquid: Option<Liquid>,
    /// This step's stroke is heard (Player.Swim).
    pub stroke: bool,
    #[serde(skip)]
    legs: legs::Legs,
    #[serde(skip)]
    swim: water::Swim,
}
/// CreateStuckTable: 0.125-unit single and multi-axis nudges, then 2-unit moves at
/// heights 0, 1 and 6.
fn stuck_offset(index: usize) -> Vec3 {
    let mut table = Vec::with_capacity(54);
    for z in [-0.125, 0., 0.125] {
        table.push(Vec3::new(0., 0., z));
    }
    for y in [-0.125, 0., 0.125] {
        table.push(Vec3::new(0., y, 0.));
    }
    for x in [-0.125, 0., 0.125] {
        table.push(Vec3::new(x, 0., 0.));
    }
    for x in [-0.125, 0.125] {
        for y in [-0.125, 0.125] {
            for z in [-0.125, 0.125] {
                table.push(Vec3::new(x, y, z));
            }
        }
    }
    let heights = [0., 1., 6.];
    for z in heights {
        table.push(Vec3::new(0., 0., z));
    }
    for y in [-2., 0., 2.] {
        table.push(Vec3::new(0., y, 0.));
    }
    for x in [-2., 0., 2.] {
        table.push(Vec3::new(x, 0., 0.));
    }
    for z in heights {
        for x in [-2., 0., 2.] {
            for y in [-2., 0., 2.] {
                table.push(Vec3::new(x, y, z));
            }
        }
    }
    // 53 entries; GetRandomStuckOffsets indexes % 54, so the memset slot 53 is zero.
    table.push(Vec3::ZERO);
    table[index % 54]
}
impl Player {
    pub fn new(eye: Vec3) -> Self {
        Self {
            feet: eye - Vec3::Z * STANDING_VIEW,
            velocity: Vec3::ZERO,
            grounded: false,
            crouched: false,
            ticks: 0,
            eye_height: STANDING_VIEW,
            jump_held: false,
            surface_friction: 1.,
            jumped: false,
            landed: None,
            dead: false,
            wish_velocity: Vec3::ZERO,
            swept_velocity: Vec3::ZERO,
            base_velocity: Vec3::ZERO,
            stuck: false,
            step_height: 0.,
            no_steps: false,
            stuck_last: 0,
            stuck_check_time: f64::NEG_INFINITY,
            gravity_scale: 1.,
            water: 0,
            liquid: None,
            stroke: false,
            legs: legs::Legs::default(),
            swim: water::Swim::default(),
        }
    }
    /// CGameMovement::CheckStuck (server side), run from PlayerMove every 0.2 s in
    /// single player (CHECK_STUCK_INTERVAL_SP; every tick while m_StuckLast != 0).
    /// A hull starting inside a solid tries the next stuck-table offset at most every
    /// CHECKSTUCK_MINTIME (0.05 s); the move is skipped until one is clear.
    fn check_stuck(
        &mut self,
        world: &impl CollisionWorld,
        mins: Vec3,
        maxs: Vec3,
        dt: f32,
    ) -> bool {
        // CheckInterval(STUCK): (command number + entindex 1) % 13 == 0.
        let interval = if self.stuck_last != 0 {
            1
        } else {
            (0.2 / TICK) as u64
        };
        if !(self.ticks + 1).is_multiple_of(interval) {
            return false;
        }
        if !world
            .trace_hull(self.feet, self.feet, mins, maxs)
            .start_solid
        {
            self.stuck_last = 0;
            return false;
        }
        let now = self.ticks as f64 * f64::from(dt);
        if self.stuck_check_time >= now - 0.05 {
            return true;
        }
        self.stuck_check_time = now;
        let test = self.feet + stuck_offset(self.stuck_last);
        self.stuck_last += 1;
        if !world.trace_hull(test, test, mins, maxs).start_solid {
            self.stuck_last = 0;
            self.feet = test;
            return false;
        }
        true
    }
    pub fn eye(&self) -> Vec3 {
        self.feet + Vec3::Z * self.eye_height
    }
    /// The top corner of his hull as he stands or ducks.
    pub fn hull_maxs(&self) -> Vec3 {
        if self.crouched {
            DUCKED_HULL_MAXS
        } else {
            HULL_MAXS
        }
    }
    /// A tick off the ground without an ordinary move: no walking, no jump and no landing.
    pub fn suspend(&mut self) {
        self.ticks += 1;
        self.jumped = false;
        self.landed = None;
        self.step_height = 0.;
        (self.wish_velocity, self.swept_velocity) = (Vec3::ZERO, Vec3::ZERO);
        self.grounded = false;
        self.stroke = false;
        self.no_hop();
    }
    /// A tick at `velocity` and without gravity, along whatever is in the way (TryPlayerMove).
    pub fn glide(&mut self, velocity: Vec3, world: &impl CollisionWorld, dt: f32) {
        self.suspend();
        self.swept_velocity = velocity;
        let maxs = self.hull_maxs();
        (self.feet, self.velocity) = slide(world, self.feet, velocity, dt, HULL_MINS, maxs, false);
        self.check_water(world);
    }
    /// Moved by whatever holds the player (a barnacle's tongue): no walking, no gravity and no
    /// landing, and a solid in the way stops him.
    pub fn carried(&mut self, by: Vec3, world: &impl CollisionWorld, dt: f32) {
        self.suspend();
        let trace = world.trace_hull(self.feet, self.feet + by, HULL_MINS, self.hull_maxs());
        let moved = if trace.start_solid {
            Vec3::ZERO
        } else {
            by * trace.fraction
        };
        self.feet += moved;
        self.velocity = moved / dt;
        self.check_water(world);
    }
    /// Friction: sv_friction 4 x m_surfaceFriction of the categorized ground. The share it
    /// takes also comes off where the player wanted to go.
    fn rub(&mut self, friction: f32, dt: f32) {
        self.velocity.z = 0.;
        let magnitude = self.velocity.length();
        if magnitude > 0. {
            let drop = magnitude.max(100.) * 4. * friction * dt;
            let retained = (magnitude - drop).max(0.) / magnitude;
            self.velocity.x *= retained;
            self.velocity.y *= retained;
            self.wish_velocity -= self.velocity * (1. - retained);
        }
    }
    /// m_flMaxSpeed: how fast this input can move the player.
    pub fn max_speed(&self, input: &Input) -> f32 {
        let speed = if let Some(speed) = input.max_speed {
            if input.slow && !self.crouched {
                speed.min(150.)
            } else {
                speed
            }
        } else if self.crouched {
            // Settled duck keeps normal maxspeed; the command crop is separate.
            // Full suit/sprint/walk transition gating remains outside this model.
            190.
        } else if input.sprint {
            320.
        } else if input.slow {
            150.
        } else {
            190.
        };
        let wish = Vec3::new(
            input.yaw.cos() * input.forward + input.yaw.sin() * input.side,
            input.yaw.sin() * input.forward - input.yaw.cos() * input.side,
            0.,
        );
        let held = input.leash.map(|l| l.speed_factor(self.feet, wish));
        speed * input.surface.max_speed_factor.min(held.unwrap_or(1.))
    }
    pub fn step(&mut self, mut input: Input, world: &impl CollisionWorld, dt: f32) {
        self.ticks += 1;
        self.rest_from_stroke(dt);
        if self.dead {
            input = Input {
                yaw: input.yaw,
                pitch: input.pitch,
                ..Input::default()
            };
        }
        // PlayerMove stores the fall velocity while airborne; CheckFalling uses it on landing.
        let fall_speed = if self.grounded { 0. } else { -self.velocity.z };
        self.jumped = false;
        self.landed = None;
        self.step_height = 0.;
        (self.wish_velocity, self.swept_velocity) = (Vec3::ZERO, Vec3::ZERO);
        let mins = HULL_MINS;
        self.leave_contact(world);
        self.stuck = !self.dead && self.check_stuck(world, mins, self.hull_maxs(), dt);
        if self.stuck {
            // "Can't move, we're stuck."
            return;
        }
        // Classify the existing hull before changing it. New players and hosts
        // which reposition the player cannot rely on the previous ground flag.
        self.touch_ground(world);
        self.duck_as_asked(&input, world, dt);
        self.touch_ground(world);
        if self.grounded {
            self.velocity.z = 0.;
        }
        self.check_water(world);
        if self.water >= water::WAIST || self.swim.hopping() {
            self.swim(&input, world, dt);
            self.jump_held = input.jump;
            return;
        }
        // Source starts the first gravity half-step before checking for a jump,
        // including while grounded. Ground walking clears it again below.
        let half_gravity = self.half_gravity(dt);
        self.start_gravity(dt);
        let forward = Vec3::new(input.yaw.cos(), input.yaw.sin(), 0.);
        let right = Vec3::new(input.yaw.sin(), -input.yaw.cos(), 0.);
        // CheckParameters crops the command components before CheckJumpButton
        // uses forward movement for its boost, rather than only capping wishspeed.
        let input_length = input.forward.hypot(input.side).max(1.);
        let forward_move = input.forward / input_length;
        let side_move = input.side / input_length;
        let wish = forward * forward_move + right * side_move;
        let max_speed = self.max_speed(&input);
        // HandleDuckingSpeedCrop scales command components only while already
        // ducked on ground. It does not scale m_flMaxSpeed, and air ducking has
        // the full command speed for AirAccelerate (including strafe input).
        let command_speed = if self.crouched && self.grounded {
            max_speed * (1. / 3.)
        } else {
            max_speed
        };
        let wishspeed = wish.length().min(1.) * command_speed;
        let wishdir = wish.normalize_or_zero();
        let jumping = input.jump && !self.jump_held && self.grounded && self.legs_free();
        self.jump_held = input.jump;
        if jumping {
            (self.jumped, self.grounded) = (true, false);
            self.step_height = 0.15;
            self.draw_legs();
            // CheckJumpButton scales the jump by the ground's game.jumpFactor.
            let jump = 160. * input.surface.jump_factor;
            if self.crouched || self.legs.moving {
                self.velocity.z = jump;
            } else {
                self.velocity.z += jump;
            }
            let boost = if input.sprint || self.crouched {
                0.1
            } else {
                0.5
            };
            let addition = (forward_move.abs() * command_speed * boost)
                .min(max_speed * (1. + boost) - self.velocity.truncate().length());
            // Retail permits a negative addition when already above the boost
            // limit. Its sign only flips for a negative forward command.
            self.velocity += forward
                * if forward_move < 0. {
                    -addition
                } else {
                    addition
                };
            self.velocity.z -= half_gravity;
        }
        if self.grounded {
            self.rub(input.surface.player_friction(), dt);
            self.wish_velocity += wishdir * wishspeed;
        }
        self.accelerate(wishdir, wishspeed, input.surface.player_friction(), dt);
        let walks = self.grounded;
        self.carried_along((world, dt), Self::step_move);
        if walks {
            self.stay_on_ground(world);
        }
        let gap = self.categorize(world);
        // FullWalkMove categorizes the swept position before its final half-step.
        // In particular, walking off a ledge must not retain the old ground flag.
        // Whoever got in up to the waist meanwhile falls no faster.
        if self.water < water::WAIST {
            self.velocity.z -= half_gravity;
        }
        if self.grounded {
            self.velocity.z = 0.;
            self.feet -= Vec3::Z * 2. * gap;
            if fall_speed > 0. {
                self.landed = Some(fall_speed);
            }
        }
    }
    /// Accelerate, AirAccelerate: `friction` is the ground's.
    fn accelerate(&mut self, wishdir: Vec3, wishspeed: f32, friction: f32, dt: f32) {
        let cap = if self.grounded {
            wishspeed
        } else {
            wishspeed.min(30.)
        };
        let add = cap - self.velocity.dot(wishdir);
        if add > 0. {
            let friction = if self.grounded {
                friction
            } else {
                self.surface_friction
            };
            let gained = wishdir * (10. * wishspeed * dt * friction).min(add);
            self.velocity += gained;
            if !self.grounded {
                self.wish_velocity += gained;
            }
        }
    }
    /// Duck by the crouch key; without auto movement whoever is down on the ground stays down.
    fn duck_as_asked(&mut self, input: &Input, world: &impl CollisionWorld, dt: f32) {
        self.no_steps = input.no_steps;
        let stays = input.no_steps && self.grounded && self.crouched && !self.legs.moving;
        self.duck(input.crouch || stays, self.grounded, world, dt);
    }
    /// WalkMove, AirMove: along the ground or through the air, and on the ground up a step.
    fn step_move(&mut self, world: &impl CollisionWorld, dt: f32) {
        let (mins, maxs) = (HULL_MINS, self.hull_maxs());
        let before = self.feet;
        self.swept_velocity = self.velocity;
        let old_velocity = self.velocity;
        let (flat, flat_velocity) =
            slide(world, before, old_velocity, dt, mins, maxs, self.grounded);
        self.feet = flat;
        self.velocity = flat_velocity;
        if self.grounded
            && !self.no_steps
            && (flat - before).truncate().length_squared() + 0.01
                < (old_velocity * dt).truncate().length_squared()
        {
            let up = world.trace_hull(before, before + Vec3::Z * 18.03125, mins, maxs);
            if !up.start_solid {
                let (raised, raised_velocity) = slide(
                    world,
                    before + Vec3::Z * 18.03125 * up.fraction,
                    old_velocity,
                    dt,
                    mins,
                    maxs,
                    true,
                );
                let down = world.trace_hull(raised, raised - Vec3::Z * 18.03125, mins, maxs);
                if !down.start_solid && down.normal.z >= 0.7 {
                    let stepped = raised - Vec3::Z * 18.03125 * down.fraction;
                    if (stepped - before).truncate().length_squared()
                        > (flat - before).truncate().length_squared()
                    {
                        // Less than what the hull keeps from a floor is not a step: feet that
                        // the physics shadow left a hair lower only come back up.
                        let height = stepped.z - before.z;
                        self.step_height = if height > 0.03125 { height } else { 0. };
                        self.feet = stepped;
                        self.velocity = raised_velocity;
                        self.velocity.z = flat_velocity.z;
                    }
                }
            }
        }
    }
    /// Half a tick of sv_gravity, as strong as trigger_gravity left it.
    fn half_gravity(&self, dt: f32) -> f32 {
        300. * self.gravity_scale * dt
    }
}
fn slide(
    world: &impl CollisionWorld,
    mut position: Vec3,
    mut velocity: Vec3,
    dt: f32,
    mins: Vec3,
    maxs: Vec3,
    grounded: bool,
) -> (Vec3, Vec3) {
    let mut remaining = dt;
    let primal = velocity;
    let mut segment_velocity = velocity;
    let mut all_fraction = 0.;
    let mut planes = Vec::<Vec3>::new();
    for _ in 0..4 {
        if velocity.length_squared() == 0. {
            break;
        }
        let hit = world.trace_hull(position, position + velocity * remaining, mins, maxs);
        all_fraction += hit.fraction;
        // A player which starts overlapping may still escape the solid. Source
        // only stops this sweep immediately when its entire path is solid.
        if hit.all_solid {
            return (position, Vec3::ZERO);
        }
        if hit.fraction > 0. {
            let end = position + velocity * remaining * hit.fraction;
            if hit.fraction == 1. {
                let stuck = world.trace_hull(end, end, mins, maxs);
                if stuck.start_solid || stuck.fraction != 1. {
                    velocity = Vec3::ZERO;
                    break;
                }
            }
            position = end;
            // A completed segment no longer shares the previous contact point.
            // Keep only the planes at this new point and its incoming velocity.
            segment_velocity = velocity;
            planes.clear();
        }
        if hit.fraction == 1. {
            break;
        }
        remaining *= 1. - hit.fraction;
        // The same face again, its normal a hair off: away from it, or he would stick there.
        if planes.iter().any(|p| p.dot(hit.normal) > 0.999) {
            velocity = clip_velocity(segment_velocity, hit.normal) + hit.normal * 0.25;
            segment_velocity = velocity;
            continue;
        }
        planes.push(hit.normal);
        if planes.len() == 1 && !grounded {
            // Default WALK has no bounce. Surface-dependent sv_bounce and slide
            // redirection are still separate work; ordinary clipping uses one.
            velocity = clip_velocity(segment_velocity, hit.normal);
            segment_velocity = velocity;
            continue;
        }
        let mut candidate = Vec3::ZERO;
        let mut found = false;
        for (i, &plane) in planes.iter().enumerate() {
            let clipped = clip_velocity(segment_velocity, plane);
            candidate = clipped;
            if planes
                .iter()
                .enumerate()
                .all(|(j, normal)| i == j || clipped.dot(*normal) >= 0.)
            {
                candidate = clipped;
                found = true;
                break;
            }
        }
        if !found {
            if planes.len() != 2 {
                velocity = Vec3::ZERO;
                break;
            }
            let axis = planes[0].cross(planes[1]).normalize_or_zero();
            candidate = axis * candidate.dot(axis);
        }
        velocity = candidate;
        if velocity.dot(primal) <= 0. {
            velocity = Vec3::ZERO;
            break;
        }
    }
    if all_fraction == 0. {
        velocity = Vec3::ZERO;
    }
    (position, velocity)
}
fn clip_velocity(incoming: Vec3, normal: Vec3) -> Vec3 {
    let mut clipped = incoming - normal * incoming.dot(normal);
    // Retail TryPlayerMove inlines this correction from ClipVelocity. It does
    // not apply the unrelated STOP_EPSILON macro as component snapping here.
    let adjust = clipped.dot(normal);
    if adjust < 0. {
        clipped -= normal * adjust;
    }
    clipped
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Brush, Plane};
    use std::f32::consts::{FRAC_PI_2, PI};
    #[test]
    fn landing_reports_fall_speed_and_dead_players_take_no_input() {
        let world = floor();
        let mut p = Player::new(Vec3::new(0., 0., 400. + 64.));
        let mut landed = None;
        for _ in 0..200 {
            p.step(Input::default(), &world, 0.015);
            landed = landed.or(p.landed);
        }
        // Free fall from 400 units at 600 u/s^2 lands near sqrt(2 * 600 * 400) = 693 u/s.
        let speed = landed.expect("landed");
        assert!((speed - 693.).abs() < 15., "{speed}");
        p.dead = true;
        let start = p.feet;
        let push = Input {
            forward: 1.,
            jump: true,
            crouch: true,
            ..Input::default()
        };
        for _ in 0..30 {
            p.step(push, &world, 0.015);
        }
        assert!((p.feet - start).length() < 0.1);
        assert_eq!(p.eye_height, 14.);
        assert!(!p.crouched);
    }
    #[test]
    fn without_auto_movement_he_climbs_no_step_and_stays_down() {
        let mut world = floor();
        let step = Brush::cuboid(Vec3::new(40., -99., 0.), Vec3::new(3000., 99., 16.), 1);
        world.brushes.push(step);
        let after = |no_steps: bool, crouch_for: usize| {
            let mut p = Player::new(Vec3::Z * 64.);
            for tick in 0..120 {
                let input = Input {
                    forward: 1.,
                    crouch: tick < crouch_for,
                    no_steps,
                    ..Input::default()
                };
                p.step(input, &world, 0.015);
            }
            p
        };
        assert!(after(false, 0).feet.z > 15.);
        let held = after(true, 0);
        assert!(held.feet.z < 1. && held.feet.x < 25., "{}", held.feet);
        assert!(!after(false, 50).crouched);
        assert!(after(true, 50).crouched, "he stands up only off the ground");
    }
    fn floor() -> World {
        World {
            brushes: vec![Brush {
                contents: 1,
                planes: vec![
                    Plane {
                        normal: Vec3::Z,
                        distance: 0.,
                    },
                    Plane {
                        normal: -Vec3::Z,
                        distance: 1000.,
                    },
                ],
            }],
            ..Default::default()
        }
    }
    fn solid_box(min: Vec3, max: Vec3) -> Brush {
        Brush {
            contents: 1,
            planes: vec![
                Plane {
                    normal: Vec3::X,
                    distance: max.x,
                },
                Plane {
                    normal: -Vec3::X,
                    distance: -min.x,
                },
                Plane {
                    normal: Vec3::Y,
                    distance: max.y,
                },
                Plane {
                    normal: -Vec3::Y,
                    distance: -min.y,
                },
                Plane {
                    normal: Vec3::Z,
                    distance: max.z,
                },
                Plane {
                    normal: -Vec3::Z,
                    distance: -min.z,
                },
            ],
        }
    }
    /// A floor and a flat wall of four brushes side by side that faces `normal` (a unit
    /// vector); the player's side starts at the origin.
    fn slanted_wall(normal: Vec3) -> World {
        let along = Vec3::Z.cross(normal);
        let piece = |n: i32| Brush {
            contents: 1,
            planes: [
                (normal, 0.),
                (-normal, 32.),
                (along, (n + 1) as f32 * 64.),
                (-along, -(n as f32) * 64.),
                (Vec3::Z, 128.),
                (-Vec3::Z, 0.),
            ]
            .map(|(normal, distance)| Plane { normal, distance })
            .to_vec(),
        };
        let floor = solid_box(Vec3::new(-999., -999., -8.), Vec3::new(999., 999., 0.));
        World {
            brushes: (-2..2).map(piece).chain([floor]).collect(),
            ..Default::default()
        }
    }
    #[test]
    fn a_player_slides_along_a_slanted_wall_without_stopping() {
        // The frame of d1_trainstation_01's turnstile: the move along the wall is parallel to
        // it but for rounding, and used to count as a hit at fraction 0.
        let normal = Vec3::new(0.857_493, -0.514_495_8, 0.);
        let w = slanted_wall(normal);
        for shift in 0..40 {
            let from = normal * 27. - Vec3::Z.cross(normal) * 60. + Vec3::Y * shift as f32 * 0.137;
            let mut p = Player::new(from + Vec3::Z * 64.03125);
            let input = Input {
                forward: 1.,
                yaw: FRAC_PI_2,
                slow: true,
                ..Input::default()
            };
            for n in 0..60 {
                let before = p.feet.y;
                p.step(input, &w, TICK);
                let speed = (p.feet.y - before) / TICK;
                assert!(
                    n < 20 || speed > 90.,
                    "{speed} at {} ({shift}, {n})",
                    p.feet
                );
            }
        }
    }
    #[test]
    fn a_step_reports_where_it_wanted_to_go() {
        let w = slanted_wall(Vec3::X);
        let forward = |yaw| Input {
            forward: 1.,
            yaw,
            slow: true,
            ..Input::default()
        };
        let mut p = Player::new(Vec3::new(40., 0., 64.03125));
        for _ in 0..40 {
            p.step(forward(PI), &w, TICK);
        }
        // Against the wall: no speed is left, but the wish and the attempt are.
        assert_eq!(p.velocity.x, 0.);
        assert!(
            (p.wish_velocity.x + 150.).abs() < 0.01,
            "{}",
            p.wish_velocity
        );
        assert!(p.swept_velocity.x < -20., "{}", p.swept_velocity);
        // At full speed friction's share comes off the wish.
        for _ in 0..40 {
            p.step(forward(FRAC_PI_2), &w, TICK);
        }
        let kept = 150. * (1. - 4. * TICK);
        let wish = 150. - kept * 4. * TICK;
        assert!((p.velocity.y - 150.).abs() < 0.01, "{}", p.velocity);
        assert!(
            (p.wish_velocity.y - wish).abs() < 0.01,
            "{}",
            p.wish_velocity
        );
        // In the air only what the step added.
        p.step(
            Input {
                jump: true,
                ..Input::default()
            },
            &w,
            TICK,
        );
        assert_eq!(p.step_height, 0.15);
        p.step(forward(0.), &w, TICK);
        assert!(!p.grounded);
        assert!(
            (p.wish_velocity.x - p.velocity.x).abs() < 0.01,
            "{}",
            p.wish_velocity
        );
    }
    #[test]
    fn slide_leaves_a_finite_wall_before_clipping_the_next_surface() {
        let diagonal = Vec3::new(1., -1., 0.).normalize();
        let w = World {
            brushes: vec![
                solid_box(Vec3::new(1., -10., -10.), Vec3::new(2., 1., 10.)),
                Brush {
                    contents: 1,
                    planes: vec![Plane {
                        normal: diagonal,
                        distance: -0.5 / 2f32.sqrt(),
                    }],
                },
            ],
            ..Default::default()
        };
        let (position, velocity) = slide(
            &w,
            Vec3::ZERO,
            Vec3::new(4., 2., 1.),
            1.,
            Vec3::ZERO,
            Vec3::ZERO,
            false,
        );
        // After passing the finite wall's end, the diagonal surface redirects
        // motion toward +X. Retaining the old -X plane falsely forbids that.
        assert!(position.x > 1.1 && position.y > 1.5, "{position:?}");
        // The four-bump limit and float32 tangent contacts can leave a small
        // part of this deliberately long sweep unused, but must retain ascent.
        assert!(position.z > 0.9, "{position:?}, velocity {velocity:?}");
        assert!(velocity.abs_diff_eq(Vec3::ONE, 0.0001), "{velocity:?}");
    }
    #[test]
    fn simultaneous_ground_contacts_clip_the_segment_velocity() {
        let diagonal = Vec3::new(-1., -1., 0.).normalize();
        let w = World {
            brushes: vec![
                Brush {
                    contents: 1,
                    planes: vec![Plane {
                        normal: -Vec3::X,
                        distance: -0.02,
                    }],
                },
                Brush {
                    contents: 1,
                    planes: vec![Plane {
                        normal: diagonal,
                        distance: -0.02,
                    }],
                },
            ],
            ..Default::default()
        };
        // Both walls are within the trace skin. First remove +X, then resolve
        // their shared contact using the original (2,4,1) segment velocity.
        // Sequential projection instead incorrectly produces (-2,2,1).
        let (position, velocity) = slide(
            &w,
            Vec3::ZERO,
            Vec3::new(2., 4., 1.),
            1.,
            Vec3::ZERO,
            Vec3::ZERO,
            true,
        );
        assert!(
            velocity.abs_diff_eq(Vec3::new(-1., 1., 1.), 0.0001),
            "{velocity:?}"
        );
        assert!(
            position.abs_diff_eq(Vec3::new(-1., 1., 1.), 0.0001),
            "{position:?}"
        );
    }
    #[test]
    fn slide_can_exit_an_initial_overlap_but_stops_if_the_whole_path_is_solid() {
        let w = World {
            brushes: vec![solid_box(
                Vec3::new(0., -10., -10.),
                Vec3::new(10., 10., 10.),
            )],
            ..Default::default()
        };
        let start = Vec3::new(5., 0., 0.);
        let (escaped, velocity) =
            slide(&w, start, Vec3::X * 15., 1., Vec3::ZERO, Vec3::ZERO, false);
        assert_eq!(escaped, Vec3::new(20., 0., 0.));
        assert_eq!(velocity, Vec3::X * 15.);
        let (trapped, velocity) = slide(&w, start, Vec3::X, 1., Vec3::ZERO, Vec3::ZERO, false);
        assert_eq!(trapped, start);
        assert_eq!(velocity, Vec3::ZERO);
    }
    #[test]
    fn a_carried_player_rises_without_gravity_and_stops_at_a_ceiling() {
        let mut w = floor();
        w.brushes.push(solid_box(
            Vec3::new(-40., -40., 100.),
            Vec3::new(40., 40., 120.),
        ));
        let mut player = Player::new(Vec3::Z * 64.);
        for _ in 0..4 {
            player.step(Input::default(), &w, TICK);
        }
        let start = player.feet;
        player.carried(Vec3::Z * 5., &w, TICK);
        assert!(
            player.feet.distance(start + Vec3::Z * 5.) < 1e-3,
            "{}",
            player.feet
        );
        assert!(!player.grounded);
        assert!((player.velocity.z - 5. / TICK).abs() < 1e-2);
        player.carried(Vec3::ZERO, &w, TICK);
        assert!(
            player.feet.distance(start + Vec3::Z * 5.) < 1e-3,
            "no gravity"
        );
        for _ in 0..40 {
            player.carried(Vec3::Z * 5., &w, TICK);
        }
        assert!(player.feet.z + 72. <= 100.01, "{}", player.feet);
        assert!(player.feet.z + 72. > 99., "{}", player.feet);
    }
    #[test]
    fn check_stuck_nudges_a_hull_out_of_a_shallow_overlap_through_the_table() {
        // A box overlapping the standing hull's +X face by 0.1 units, on a floor.
        let mut w = floor();
        w.brushes.push(solid_box(
            Vec3::new(15.9, -40., 0.),
            Vec3::new(40., 40., 40.),
        ));
        let mut player = Player::new(Vec3::Z * 64.);
        let input = Input {
            side: 1.,
            ..Input::default()
        };
        let mut stuck_ticks = 0;
        for _ in 0..60 {
            player.step(input, &w, TICK);
            stuck_ticks += usize::from(player.stuck);
        }
        // First checked on the 13th command; then one table entry per 0.05 s (every
        // 4th tick): the z and y nudges stay inside, the -0.125 X entry (index 6) frees it.
        assert!(stuck_ticks > 0, "{stuck_ticks}");
        assert!(stuck_ticks < 27, "{stuck_ticks}");
        assert!(!player.stuck);
        assert!(player.feet.x <= -0.1 + 1e-4, "{}", player.feet);
        // Free again: strafing moves the player.
        assert!(player.feet.y.abs() > 1., "{}", player.feet);
    }
    #[test]
    fn airborne_duck_tucks_once_and_preserves_view_and_momentum() {
        let w = World::default();
        let mut standing = Player::new(Vec3::Z * 164.);
        standing.velocity.z = 146.5;
        let mut ducked = standing.clone();
        for _ in 0..8 {
            standing.step(Input::default(), &w, TICK);
            ducked.step(
                Input {
                    crouch: true,
                    ..Default::default()
                },
                &w,
                TICK,
            );
            assert!(!ducked.grounded);
            assert!(ducked.crouched);
            assert!((ducked.feet.z - standing.feet.z - 36.).abs() < 0.0001);
            assert!((ducked.eye().z - standing.eye().z).abs() < 0.0001);
            assert_eq!(ducked.velocity, standing.velocity);
            assert_eq!(ducked.eye_height, 28.);
        }
    }
    #[test]
    fn airborne_unduck_restores_origin_and_preserves_view_and_momentum() {
        let w = World::default();
        let mut ducked = Player::new(Vec3::Z * 1064.);
        ducked.velocity = Vec3::new(120., 20., 100.);
        ducked.step(
            Input {
                crouch: true,
                ..Default::default()
            },
            &w,
            TICK,
        );
        let mut standing = ducked.clone();
        ducked.step(
            Input {
                crouch: true,
                ..Default::default()
            },
            &w,
            TICK,
        );
        standing.step(Input::default(), &w, TICK);
        assert!(!standing.crouched && !standing.grounded);
        assert_eq!(standing.eye_height, 64.);
        assert!((ducked.feet.z - standing.feet.z - 36.).abs() < 0.0001);
        assert!((ducked.eye().z - standing.eye().z).abs() < 0.0001);
        assert_eq!(ducked.velocity, standing.velocity);
    }
    #[test]
    fn duck_classifies_current_hull_instead_of_a_stale_ground_flag() {
        for old_grounded in [false, true] {
            let w = floor();
            let mut ground_player = Player::new(Vec3::Z * 64.05);
            ground_player.grounded = old_grounded;
            ground_player.step(
                Input {
                    crouch: true,
                    ..Default::default()
                },
                &w,
                TICK,
            );
            assert!(ground_player.grounded && !ground_player.crouched);
            assert!(ground_player.feet.z < 0.1);

            let mut air_player = Player::new(Vec3::Z * 1064.);
            air_player.grounded = old_grounded;
            air_player.step(
                Input {
                    crouch: true,
                    ..Default::default()
                },
                &w,
                TICK,
            );
            assert!(!air_player.grounded && air_player.crouched);
            assert!((air_player.feet.z - 1035.9325).abs() < 0.0001);
            assert_eq!(air_player.eye_height, 28.);
        }
    }
    #[test]
    fn airborne_unduck_requires_a_clear_standing_hull_sweep() {
        for ceiling in [false, true] {
            let mut w = floor();
            if ceiling {
                w.brushes.push(solid_box(
                    Vec3::new(-100., -100., 64.),
                    Vec3::new(100., 100., 128.),
                ));
            }
            let mut p = Player::new(Vec3::Z * 84.);
            p.crouched = true;
            p.eye_height = 28.;
            // The current crouched hull is clear. A standing-hull sweep starts
            // inside the ceiling, or hits the floor while lowering the origin.
            let start = w.trace(
                p.feet,
                p.feet,
                Vec3::new(-16., -16., 0.),
                Vec3::new(16., 16., 36.),
            );
            assert!(!start.start_solid);
            p.step(Input::default(), &w, TICK);
            assert!(p.crouched);
            assert_eq!(p.eye_height, 28.);
            assert!(!p.grounded);
            assert!(p.feet.z > 19.);
        }
    }
    #[test]
    fn airborne_duck_next_to_a_wall_retains_vertical_motion() {
        let mut w = floor();
        w.brushes.push(solid_box(
            Vec3::new(32., -100., 0.),
            Vec3::new(48., 100., 128.),
        ));
        let mut p = Player::new(Vec3::new(15.95, 0., 74.));
        p.velocity = Vec3::new(190., 0., 100.);
        p.step(
            Input {
                forward: 1.,
                crouch: true,
                ..Default::default()
            },
            &w,
            TICK,
        );
        assert!(p.crouched && !p.grounded);
        assert!(p.feet.x < 16.);
        assert!((p.feet.z - 47.4325).abs() < 0.0001);
        assert!((p.velocity.z - 91.).abs() < 0.0001);
    }
    #[test]
    fn gameplay_max_speed_overrides_normal_and_sprint_speed() {
        let w = floor();
        let mut p = Player::new(Vec3::Z * 64.05);
        for _ in 0..100 {
            p.step(
                Input {
                    forward: 1.,
                    sprint: true,
                    max_speed: Some(170.),
                    ..Default::default()
                },
                &w,
                TICK,
            );
        }
        assert!((p.velocity.x - 170.).abs() < 0.01, "{}", p.velocity);
    }
    #[test]
    fn ground_acceleration_friction_and_speed_limit() {
        let w = floor();
        let mut p = Player::new(Vec3::Z * 64.05);
        for _ in 0..100 {
            p.step(
                Input {
                    forward: 1.,
                    ..Default::default()
                },
                &w,
                TICK,
            );
        }
        assert!((p.velocity.x - 190.).abs() < 0.01);
        assert!(p.grounded);
        for _ in 0..100 {
            p.step(Input::default(), &w, TICK);
        }
        assert!(p.velocity.length() < 0.01);
    }
    #[test]
    fn ground_surface_scales_friction_speed_and_jump() {
        // Synthetic surfaces: gravel-like friction 0.4 (player 0.5), slower and lower.
        let w = floor();
        let run = |surface: GroundSurface| {
            let mut p = Player::new(Vec3::Z * 64.05);
            for _ in 0..100 {
                p.step(
                    Input {
                        forward: 1.,
                        surface,
                        ..Default::default()
                    },
                    &w,
                    TICK,
                );
            }
            let top = p.velocity.x;
            p.step(
                Input {
                    surface,
                    ..Default::default()
                },
                &w,
                TICK,
            );
            let coasting = p.velocity.x;
            p.step(
                Input {
                    jump: true,
                    surface,
                    ..Default::default()
                },
                &w,
                TICK,
            );
            (top, coasting, p.velocity.z)
        };
        let normal = run(GroundSurface::default());
        let gravel = run(GroundSurface {
            friction: 0.4,
            ..Default::default()
        });
        let slow = run(GroundSurface {
            max_speed_factor: 0.5,
            // 0.9: 144 u/s leaves the 2-unit ground test (above NON_JUMP_VELOCITY).
            jump_factor: 0.9,
            ..Default::default()
        });
        assert!((normal.0 - 190.).abs() < 0.01 && (gravel.0 - 190.).abs() < 0.01);
        // One friction tick from 190: 190 x 4 x f x 0.015.
        assert!((normal.1 - (190. - 11.4)).abs() < 0.01, "{normal:?}");
        assert!((gravel.1 - (190. - 5.7)).abs() < 0.01, "{gravel:?}");
        assert!((slow.0 - 95.).abs() < 0.01, "{slow:?}");
        assert!(
            (normal.2 - slow.2 - 160. * 0.1).abs() < 0.01,
            "{normal:?} {slow:?}"
        );
        assert_eq!(
            GroundSurface {
                friction: 2.,
                ..Default::default()
            }
            .player_friction(),
            1.
        );
    }
    #[test]
    fn jump_boost_crops_diagonal_forward_command() {
        let w = floor();
        let mut p = Player::new(Vec3::Z * 64.05);
        p.step(Input::default(), &w, TICK);
        p.step(
            Input {
                forward: 1.,
                side: 1.,
                jump: true,
                ..Default::default()
            },
            &w,
            TICK,
        );
        // The cropped forward command is190/sqrt(2); its half-speed boost
        // already exceeds the30-unit wish-direction air cap, so no air gain.
        assert!((p.velocity.x - 190. / 2f32.sqrt() * 0.5).abs() < 0.0001);
        assert!(p.velocity.y.abs() < 0.0001);
    }
    #[test]
    fn jump_boost_keeps_negative_cap_addition() {
        let w = floor();
        for forward in [0., 1.] {
            let mut p = Player::new(Vec3::Z * 64.05);
            p.step(Input::default(), &w, TICK);
            p.velocity.x = 400.;
            p.step(
                Input {
                    forward,
                    jump: true,
                    ..Default::default()
                },
                &w,
                TICK,
            );
            // Native caps to190*1.5 even with no forward input: the signed
            // addition can be negative and zero input does not erase it.
            assert!((p.velocity.x - 285.).abs() < 0.0001);
        }
    }
    /// Holds the crouch key until the player is all the way down.
    fn crouched_down(player: &mut Player, world: &World) {
        for _ in 0..30 {
            let input = Input {
                crouch: true,
                ..Default::default()
            };
            player.step(input, world, TICK);
        }
        assert!(player.grounded && player.crouched);
    }
    #[test]
    fn grounded_duck_jump_crops_addition_but_preserves_normal_speed_cap() {
        let w = floor();
        for (speed, forward, expected) in [
            (180., 1., 180. + (190. / 3.) * 0.1),
            (400., 1., 209.),
            (-400., 0., -591.),
        ] {
            let mut p = Player::new(Vec3::Z * 64.05);
            crouched_down(&mut p, &w);
            p.velocity.x = speed;
            p.step(
                Input {
                    forward,
                    jump: true,
                    crouch: true,
                    ..Default::default()
                },
                &w,
                TICK,
            );
            // Retail uses abs(cropped forwardmove * .1) for the addition but
            // maxspeed190 *1.1 for its cap. Neutral backward overspeed therefore
            // retains the signed -191 addition, rather than a crouch-speed cap.
            assert!(
                (p.velocity.x - expected).abs() < 0.0001,
                "{speed} -> {}",
                p.velocity.x
            );
            assert!((p.velocity.z - 151.).abs() < 0.0001);
            assert!(!p.grounded);
        }
    }
    #[test]
    fn airborne_duck_matches_standing_air_acceleration_without_ground_crop() {
        let w = World::default();
        for (vertical, expected) in [(144.5, 7.125), (144.6, 28.5)] {
            for crouch in [false, true] {
                let mut p = Player::new(Vec3::Z * 1064.);
                p.velocity.z = vertical;
                p.step(
                    Input {
                        crouch,
                        ..Default::default()
                    },
                    &w,
                    TICK,
                );
                p.step(
                    Input {
                        side: 1.,
                        crouch,
                        ..Default::default()
                    },
                    &w,
                    TICK,
                );
                // Air duck has wishspeed190; previous categorization provides
                // friction.25 or1, giving gains7.125 or28.5 along the strafe axis.
                assert!((p.velocity.y + expected).abs() < 0.0001);
                assert!(p.velocity.x.abs() < 0.0001);
                assert!(!p.grounded);
            }
        }
    }
    #[test]
    fn chained_jumps_cost_a_tick_of_friction_unless_he_is_crouched() {
        let w = floor();
        for crouch in [false, true] {
            let mut p = Player::new(Vec3::Z * 64.05);
            if crouch {
                crouched_down(&mut p, &w);
            } else {
                p.step(Input::default(), &w, TICK);
            }
            let mut speed = 200.;
            p.velocity.x = speed;
            for _ in 0..3 {
                assert!(p.grounded);
                let start = p.feet.z;
                p.step(
                    Input {
                        jump: true,
                        crouch,
                        ..Default::default()
                    },
                    &w,
                    TICK,
                );
                let (displacement, vertical) = if crouch {
                    (2.3325, 151.)
                } else {
                    (2.265, 146.5)
                };
                assert!((p.feet.z - start - displacement).abs() < 0.0001);
                assert!((p.velocity.z - vertical).abs() < 0.0001);
                assert!((p.velocity.x - speed).abs() < 0.001);
                // Release in air, then jump on the first already-grounded tick.
                // Crouched, landing is categorized after AirMove: no friction runs until
                // a later grounded tick, and CheckJumpButton precedes friction. Drawn-up
                // legs come down before the move, which then rubs for one tick.
                for _ in 0..100 {
                    if p.grounded {
                        break;
                    }
                    p.step(
                        Input {
                            crouch,
                            ..Default::default()
                        },
                        &w,
                        TICK,
                    );
                }
                assert!(p.grounded);
                if !crouch {
                    speed *= 1. - 4. * TICK;
                    p.step(Input::default(), &w, TICK);
                    speed *= 1. - 4. * TICK;
                }
                assert!((p.velocity.x - speed).abs() < 0.001, "{}", p.velocity.x);
            }
        }
    }
    #[test]
    fn air_friction_respects_rapid_ascent_return_and_next_tick_order() {
        let w = World::default();
        for (initial_z_velocity, expected_gain) in [(144.5, 7.125), (144.6, 28.5)] {
            let mut p = Player::new(Vec3::Z * 1064.);
            p.velocity.z = initial_z_velocity;
            p.step(Input::default(), &w, TICK);
            p.step(
                Input {
                    forward: 1.,
                    ..Default::default()
                },
                &w,
                TICK,
            );
            // At categorization before final gravity, vz140 assigns0.25;
            // vz140.1 takes the rapid-ascent return and retains the reset1.
            assert!((p.velocity.x - expected_gain).abs() < 0.0001);
        }
    }
    #[test]
    fn air_friction_from_ascent_survives_the_first_descending_acceleration() {
        let w = World::default();
        let mut p = Player::new(Vec3::Z * 1064.);
        p.velocity.z = 10.;
        p.step(Input::default(), &w, TICK);
        assert!((p.velocity.z - 1.).abs() < 0.0001);
        let input = Input {
            forward: 1.,
            ..Default::default()
        };
        p.step(input, &w, TICK);
        assert!(p.velocity.z < 0.);
        assert!((p.velocity.x - 7.125).abs() < 0.0001);
        p.velocity.x = 0.;
        p.step(input, &w, TICK);
        assert!((p.velocity.x - 28.5).abs() < 0.0001);
    }
    #[test]
    fn standing_jump_first_tick_preserves_start_gravity() {
        let w = floor();
        let mut p = Player::new(Vec3::Z * 64.05);
        p.step(Input::default(), &w, TICK);
        assert!(p.grounded);
        let start = p.feet.z;
        p.step(
            Input {
                jump: true,
                ..Default::default()
            },
            &w,
            TICK,
        );
        // Retail FullWalkMove: -4.5, +160, -4.5, sweep, -4.5.
        assert!((p.feet.z - start - 2.265).abs() < 0.0001);
        assert!((p.velocity.z - 146.5).abs() < 0.0001);
        assert!(!p.grounded);
    }
    #[test]
    fn crouched_jump_first_tick_replaces_start_gravity() {
        let w = floor();
        let mut p = Player::new(Vec3::Z * 64.05);
        crouched_down(&mut p, &w);
        let start = p.feet.z;
        p.step(
            Input {
                jump: true,
                crouch: true,
                ..Default::default()
            },
            &w,
            TICK,
        );
        // The ducked branch assigns 160, then applies the two remaining half-steps.
        assert!((p.feet.z - start - 2.3325).abs() < 0.0001);
        assert!((p.velocity.z - 151.).abs() < 0.0001);
        assert!(!p.grounded);
    }
    #[test]
    fn leaving_a_ledge_categorizes_before_finish_gravity() {
        let mut w = floor();
        w.brushes[0].planes.push(Plane {
            normal: Vec3::X,
            distance: 0.,
        });
        let mut p = Player::new(Vec3::new(15.5, 0., 64.05));
        p.step(Input::default(), &w, TICK);
        assert!(p.grounded);
        let height = p.feet.z;
        p.velocity.x = 190.;
        p.step(Input::default(), &w, TICK);
        assert!(p.feet.x > 16.);
        assert!(!p.grounded);
        assert!((p.feet.z - height).abs() < 0.0001);
        assert!((p.velocity.z + 4.5).abs() < 0.0001);
    }
    #[test]
    fn hl2_jump_apex_and_release_gate() {
        let w = floor();
        let mut p = Player::new(Vec3::Z * 64.05);
        p.step(Input::default(), &w, TICK);
        let start = p.eye().z;
        let mut top = 0f32;
        for _ in 0..100 {
            p.step(
                Input {
                    jump: true,
                    ..Default::default()
                },
                &w,
                TICK,
            );
            top = top.max(p.eye().z);
        }
        // At this fixed tick, upward sweep velocities are151,142,...,7.
        assert!((top - start - 20.145).abs() < 0.001, "apex {top}");
        assert!(p.grounded);
        assert!(p.feet.z < 0.1);
        p.step(Input::default(), &w, TICK);
        p.step(
            Input {
                jump: true,
                ..Default::default()
            },
            &w,
            TICK,
        );
        assert!(!p.grounded);
        assert!((p.velocity.z - 146.5).abs() < 0.0001);
    }
    #[test]
    fn fixed_input_replay_is_identical() {
        let w = floor();
        let mut a = Player::new(Vec3::Z * 64.05);
        let mut b = a.clone();
        for i in 0..200 {
            let input = Input {
                forward: 1.,
                side: 0.2,
                jump: i == 70,
                ..Default::default()
            };
            a.step(input, &w, TICK);
            b.step(input, &w, TICK);
        }
        assert_eq!(a.feet, b.feet);
        assert_eq!(a.velocity, b.velocity);
    }
    #[test]
    fn base_velocity_pushes_and_clears_and_gravity_scale_adjusts_fall() {
        let mut p = Player::new(Vec3::new(0., 0., 164.));
        p.base_velocity = Vec3::new(120., 0., 600.);
        p.step(Input::default(), &floor(), 1. / 60.);
        assert!((p.feet.x - 2.).abs() < 1e-4, "planar push: {:?}", p.feet);
        assert!(
            (p.velocity.x).abs() < 1e-4,
            "base subtracted: {:?}",
            p.velocity
        );
        assert_eq!(p.base_velocity.z, 0.);
        assert!((p.velocity.z).abs() < 1e-4, "vertical push matches gravity");

        let mut low_g = Player::new(Vec3::new(0., 0., 164.));
        low_g.gravity_scale = 0.5;
        low_g.step(Input::default(), &floor(), 1. / 60.);
        assert!((low_g.velocity.z + 5.).abs() < 1e-4);
    }
    #[test]
    fn slide_step_against_angled_wall_preserves_clipped_velocity() {
        let mut w = floor();
        // 4u step at x = 24, plus a 45-deg wall (x + y >= 42, z >= 4) blocking flat forward at y = 16.
        w.brushes.push(solid_box(
            Vec3::new(24., -64., 0.),
            Vec3::new(128., 64., 4.),
        ));
        let inv_sqrt2 = std::f32::consts::FRAC_1_SQRT_2;
        w.brushes.push(Brush {
            contents: 1,
            planes: vec![
                Plane {
                    normal: Vec3::new(-inv_sqrt2, -inv_sqrt2, 0.),
                    distance: -42. * inv_sqrt2,
                },
                Plane {
                    normal: Vec3::X,
                    distance: 128.,
                },
                Plane {
                    normal: Vec3::Y,
                    distance: 64.,
                },
                Plane {
                    normal: -Vec3::Y,
                    distance: 64.,
                },
                Plane {
                    normal: Vec3::Z,
                    distance: 64.,
                },
                Plane {
                    normal: -Vec3::Z,
                    distance: -4.,
                },
            ],
        });
        let mut p = Player::new(Vec3::new(7.5, 0., 64.1));
        p.step(Input::default(), &w, TICK);
        p.velocity = Vec3::new(190., 0., 0.);
        p.step_move(&w, TICK);
        assert!(p.step_height > 0., "expected step up onto slab: {p:?}");
        assert!(
            p.velocity.y < -40. && (p.velocity.x + p.velocity.y).abs() < 5.,
            "raised velocity should stay clipped along the angled wall: {:?}",
            p.velocity
        );
    }
}
