//! Player movement on map-authored func_useableladder lines.
//!
//! MIT License
//!
//! Copyright (c) 2026 r0pi0x and contributors
//!
//! Permission is hereby granted, free of charge, to any person obtaining a copy
//! of this software and associated documentation files (the "Software"), to deal
//! in the Software without restriction, including without limitation the rights
//! to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
//! copies of the Software, and to permit persons to whom the Software is
//! furnished to do so, subject to the following conditions:
//!
//! The above copyright notice and this permission notice shall be included in all
//! copies or substantial portions of the Software.
//!
//! THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
//! IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
//! FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
//! AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
//! LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
//! OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
//! SOFTWARE.
mod brush;

use glam::Vec3;
use modkit_core::{
    movement::{CollisionWorld, Input, Player, TICK},
    parse_vec3, Entity,
};
use std::collections::BTreeSet;

/// Search radius for a ladder, units.
const FIND: f32 = 64.0;
/// Auto-mount cone: distance (units) and half angle (degrees).
const CONE_DIST: f32 = 32.0;
const CONE_ANGLE: f32 = 15.0;
const REALLY_CLOSE: f32 = 4.0;
/// "Near an end" and the end-point mount, units.
const END_RADIUS: f32 = 16.0;
/// Climb speed along the ladder, units/s.
const CLIMB: f32 = 200.0;
/// The direction rule's dead zone (0 under 64 units of height).
const CHANGEOVER: f32 = 0.3;
const FALL_OFF: f32 = 6.0;
/// Jump-off: along the view, and up.
const JUMP_OFF: f32 = 200.0;
const JUMP_OFF_UP: f32 = 50.0;
/// Leaving by `+use` with no dismount point.
const USE_LEAVE: f32 = 100.0;
const USE_LEAVE_VZ: f32 = 50.0;
const DISMOUNT_PICK: f32 = 100.0;
const DISMOUNT_DOT: f32 = 0.5;
const ALTERNATE_DIST: f32 = 60.0;
/// `along` (`sv_ladderautomountdot`) and "looking along it" for the ends.
const AXIS_DOT: f32 = 0.4;
const ALONG_END: f32 = 0.9;
const MINS: Vec3 = Vec3::new(-16., -16., 0.);
pub const MOUNT_SOUND: &str = "Ladder.StepRight";

const ON: &str = "OnPlayerGotOnLadder";
const OFF: &str = "OnPlayerGotOffLadder";

#[derive(Clone, Debug)]
struct UseableLadder {
    map_index: usize,
    top: Vec3,
    bottom: Vec3,
    enabled: bool,
    dont_get_on: bool,
    dismounts: Vec<Vec3>,
}

impl UseableLadder {
    fn length(&self) -> f32 {
        (self.top - self.bottom).length()
    }

    fn up(&self) -> Vec3 {
        (self.top - self.bottom).normalize_or_zero()
    }

    /// The closest point of the segment to `p`.
    pub fn closest(&self, p: Vec3) -> Vec3 {
        let d = self.top - self.bottom;
        let l2 = d.length_squared();
        if l2 <= 0.0 {
            return self.bottom;
        }
        let t = ((p - self.bottom).dot(d) / l2).clamp(0.0, 1.0);
        self.bottom + d * t
    }

    /// Distance from `p` to the infinite line.
    pub fn line_distance(&self, p: Vec3) -> f32 {
        let up = self.up();
        let v = p - self.bottom;
        (v - up * v.dot(up)).length()
    }

    /// The position along the line: 0 at the top, 1 at the bottom.
    pub fn param(&self, p: Vec3) -> f32 {
        let d = self.bottom - self.top;
        let l2 = d.length_squared();
        if l2 <= 0.0 {
            0.0
        } else {
            (p - self.top).dot(d) / l2
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct ForcedMove {
    start: Vec3,
    goal: Vec3,
    time: f32,
    ticks: u32,
    ladder: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct PlayerLadders {
    ladders: Vec<UseableLadder>,
    brushes: brush::BrushLadders,
    pub use_only: bool,
    next_hint: f64,
    current: Option<usize>,
    forced: Option<ForcedMove>,
    use_pressed: bool,
    output: Option<(usize, &'static str)>,
    fixed: bool,
}

impl PlayerLadders {
    pub(crate) fn spawn(&mut self, world: &modkit_core::World) {
        self.brushes.brushes = modkit_core::BrushSet::new(world.ladder_brushes.clone());
        self.next_hint = 0.;
        self.spawn_lines(&world.entities, |_| true);
    }

    /// Follows ladder entities that came or went after the map loaded: those `live` keeps are
    /// the map's ladders now, the ones that stayed enabled or disabled as they were. A player
    /// on a ladder lets go.
    pub(crate) fn respawn(&mut self, entities: &[Entity], live: impl Fn(usize) -> bool) {
        let before = self.ladders.iter().map(|l| (l.map_index, l.enabled));
        let before: std::collections::BTreeMap<usize, bool> = before.collect();
        self.spawn_lines(entities, live);
        for ladder in &mut self.ladders {
            if let Some(enabled) = before.get(&ladder.map_index) {
                ladder.enabled = *enabled;
            }
        }
    }

    fn spawn_lines(&mut self, entities: &[Entity], live: impl Fn(usize) -> bool) {
        let nodes: Vec<_> = entities
            .iter()
            .enumerate()
            .filter(|(id, e)| e.class() == "info_ladder_dismount" && live(*id))
            .map(|(_, e)| (e.origin(), e.get("target").filter(|s| !s.is_empty())))
            .collect();
        let mut consumed = BTreeSet::new();
        self.ladders = entities
            .iter()
            .enumerate()
            .filter(|(id, _)| live(*id))
            .filter_map(|(map_index, e)| {
                let (a, b) = match e.class() {
                    "func_useableladder" => {
                        (parse_vec3(e.get("point0")?)?, parse_vec3(e.get("point1")?)?)
                    }
                    "func_ladderendpoint" if !consumed.contains(&map_index) => {
                        let target = e.get("target").filter(|name| !name.is_empty())?;
                        let (other_index, other) =
                            entities.iter().enumerate().find(|(_, other)| {
                                other
                                    .get("targetname")
                                    .is_some_and(|name| name.eq_ignore_ascii_case(target))
                            })?;
                        if other_index == map_index
                            || consumed.contains(&other_index)
                            || other.class() != "func_ladderendpoint"
                        {
                            return None;
                        }
                        consumed.extend([map_index, other_index]);
                        (e.origin(), other.origin())
                    }
                    _ => return None,
                };
                if !a.is_finite() || !b.is_finite() || a.distance_squared(b) < 1. {
                    return None;
                }
                let (top, bottom) = if a.z >= b.z { (a, b) } else { (b, a) };
                let flags = e
                    .get("spawnflags")
                    .and_then(|s| s.parse::<u32>().ok())
                    .unwrap_or(0);
                let mut ladder = UseableLadder {
                    map_index,
                    top,
                    bottom,
                    enabled: e.get("startdisabled") != Some("1"),
                    dont_get_on: flags & 1 != 0,
                    dismounts: Vec::new(),
                };
                ladder.dismounts = nodes
                    .iter()
                    .filter(|(p, target)| {
                        target.is_none_or(|t| {
                            e.get("targetname")
                                .is_some_and(|name| name.eq_ignore_ascii_case(t))
                        }) && ladder.closest(*p).distance_squared(*p) <= DISMOUNT_PICK.powi(2)
                    })
                    .map(|(p, _)| *p)
                    .collect();
                Some(ladder)
            })
            .collect();
        self.fixed = false;
        self.cancel();
    }

    pub(crate) fn input(&mut self, id: usize, input: &str) -> bool {
        let Some(ladder) = self.ladders.iter_mut().find(|l| l.map_index == id) else {
            return false;
        };
        ladder.enabled = match input {
            "enable" => true,
            "disable" => false,
            _ => return false,
        };
        true
    }

    pub fn entity(&self) -> Option<usize> {
        self.current.map(|i| self.ladders[i].map_index)
    }

    pub fn take_output(&mut self) -> Option<(usize, &'static str)> {
        self.output.take()
    }

    pub fn cancel(&mut self) {
        self.current = None;
        self.brushes.normal = None;
        self.forced = None;
        self.use_pressed = false;
        self.output = None;
    }

    fn fix_ends(&mut self, world: &impl CollisionWorld) {
        if self.fixed {
            return;
        }
        for l in &mut self.ladders {
            for p in [&mut l.top, &mut l.bottom] {
                let start = *p + Vec3::Z * 4.;
                let trace = world.trace_hull(start, *p, MINS, hull(false));
                if !trace.start_solid {
                    *p = start.lerp(*p, trace.fraction);
                }
            }
        }
        self.fixed = true;
    }

    pub fn use_key(
        &mut self,
        player: &Player,
        world: &impl CollisionWorld,
        forward: Vec3,
        cap: f32,
    ) -> bool {
        if self.forced.is_some() {
            return true;
        }
        if self.current.is_some() {
            self.use_pressed = true;
            return true;
        }
        self.fix_ends(world);
        self.try_mount(player, world, forward, Input::default(), cap, true)
    }

    #[cfg(test)]
    pub(crate) fn lines(&self) -> Vec<(usize, bool)> {
        let ladders = self.ladders.iter();
        ladders.map(|l| (l.map_index, l.enabled)).collect()
    }

    pub fn has_ladders(&self) -> bool {
        !self.ladders.is_empty() || !self.brushes.brushes.brushes().is_empty()
    }

    pub fn climbing(&self) -> bool {
        self.current.is_some() || self.brushes.normal.is_some()
    }

    pub fn hint_due(&mut self, player: &Player, world: &impl CollisionWorld, time: f64) -> bool {
        if !self.use_only
            || player.dead
            || self.climbing()
            || self.forced.is_some()
            || time < self.next_hint
        {
            return false;
        }
        self.fix_ends(world);
        if self.nearest(player, world).is_none() {
            return false;
        }
        self.next_hint = time + 60.;
        true
    }

    pub fn step(
        &mut self,
        player: &mut Player,
        world: &impl CollisionWorld,
        input: Input,
        pitch: f32,
    ) -> bool {
        if player.dead {
            self.cancel();
            return false;
        }
        if self.step_authored(player, world, input, pitch) {
            self.brushes.normal = None;
            return true;
        }
        self.brushes.step(player, world, input, pitch)
    }

    fn step_authored(
        &mut self,
        player: &mut Player,
        world: &impl CollisionWorld,
        input: Input,
        pitch: f32,
    ) -> bool {
        if self.ladders.is_empty() {
            return false;
        }
        self.fix_ends(world);
        if self
            .current
            .or(self.forced.and_then(|m| m.ladder))
            .is_some_and(|i| !self.ladders[i].enabled)
        {
            self.leave();
            self.forced = None;
            return false;
        }
        let cap = speed(input);
        if let Some(m) = self.forced {
            self.advance_forced(m, player, world);
            return true;
        }
        if self.current.is_none() && (self.use_only || input.forward <= 0. || input.jump) {
            return false;
        }
        let (sin, cos) = input.yaw.sin_cos();
        let forward = Vec3::new(cos * pitch.cos(), sin * pitch.cos(), pitch.sin());
        let Some(i) = self.current else {
            return self.try_mount(player, world, forward, input, cap, false);
        };
        let fresh_use = std::mem::take(&mut self.use_pressed);
        if input.jump {
            let dir = if input.forward < 0. {
                -forward
            } else {
                forward
            };
            player.velocity = dir * JUMP_OFF;
            if forward.z >= 0. {
                player.velocity.z += JUMP_OFF_UP;
            }
            self.leave();
            return false;
        }
        let right = Vec3::new(sin, -cos, 0.);
        self.climb(
            i,
            player,
            world,
            ClimbInput {
                movement: input,
                forward,
                right,
                fresh_use,
                cap,
            },
        );
        true
    }

    fn nearest(&self, player: &Player, world: &impl CollisionWorld) -> Option<(usize, Vec3, f32)> {
        let origin = player.feet;
        let mut best = None;
        for (i, l) in self.ladders.iter().enumerate() {
            if !l.enabled {
                continue;
            }
            let c = l.closest(origin);
            let d = c.distance(origin);
            if d > FIND || best.is_some_and(|(_, _, b)| b <= d) {
                continue;
            }
            let clear = |from| can_reach(world, from, c, Vec3::ZERO, Vec3::ZERO);
            if clear(origin) || clear(origin + Vec3::Z * (hull(player.crouched).z / 2.)) {
                best = Some((i, c, d));
            }
        }
        best
    }

    fn try_mount(
        &mut self,
        player: &Player,
        world: &impl CollisionWorld,
        forward: Vec3,
        input: Input,
        cap: f32,
        fresh_use: bool,
    ) -> bool {
        let origin = player.feet;
        let best = self.nearest(player, world);
        let Some((i, c, d)) = best else { return false };
        let l = &self.ladders[i];
        let g = forward.with_z(0.);
        let mounts = if fresh_use {
            let from = origin - g * 8.;
            (c - from)
                .with_z(0.)
                .normalize_or_zero()
                .dot(g.normalize_or_zero())
                >= if self.use_only { -0.99 } else { 0. }
        } else {
            let flat_to = (c - origin).with_z(0.);
            let cos_phi = flat_to.normalize_or_zero().dot(g.normalize_or_zero());
            let strafing = input.side.abs() >= 1.;
            let along = l.up().dot(forward).abs() > AXIS_DOT;
            let cone = d > 0.
                && d < CONE_DIST
                && (cos_phi > CONE_ANGLE.to_radians().cos() || d < REALLY_CLOSE)
                && ((cos_phi > 0. && !strafing) || along);
            let end = (origin.distance(l.bottom) <= END_RADIUS && l.up().dot(forward) > AXIS_DOT)
                || (origin.distance(l.top) <= END_RADIUS && -l.up().dot(forward) > AXIS_DOT);
            cone || end
        };
        if !mounts {
            return false;
        }
        self.output = Some((l.map_index, ON));
        if l.dont_get_on {
            return fresh_use;
        }
        let maxs = hull(player.crouched);
        let goal = [c, c + Vec3::Z]
            .into_iter()
            .find(|&p| can_reach(world, p, p, MINS, maxs));
        if let Some(goal) = goal {
            self.start_forced(origin, goal, cap, Some(i));
        }
        goal.is_some()
    }

    fn start_forced(&mut self, start: Vec3, goal: Vec3, cap: f32, ladder: Option<usize>) {
        let time = (goal.distance(start) / cap.max(1e-3)).max(0.001);
        self.forced = Some(ForcedMove {
            start,
            goal,
            time,
            ticks: 0,
            ladder,
        });
    }

    fn advance_forced(
        &mut self,
        mut m: ForcedMove,
        player: &mut Player,
        world: &impl CollisionWorld,
    ) {
        m.ticks += 1;
        let t = (m.ticks as f32 * TICK / m.time).min(1.);
        ladder_tick(player, Vec3::ZERO);
        // The forced path can pass over a ledge; the standing destination must be clear.
        if t < 1. {
            player.feet = m.start.lerp(m.goal, t);
            self.forced = Some(m);
        } else {
            let clear = can_reach(world, m.goal, m.goal, MINS, hull(player.crouched));
            player.feet = if clear { m.goal } else { m.start };
            self.current = if clear { m.ladder } else { None };
            self.forced = None;
        }
    }

    fn leave(&mut self) {
        self.use_pressed = false;
        if let Some(i) = self.current.take() {
            self.output = Some((self.ladders[i].map_index, OFF));
        }
    }

    fn climb(
        &mut self,
        i: usize,
        player: &mut Player,
        world: &impl CollisionWorld,
        cmd: ClimbInput,
    ) {
        let l = &self.ladders[i];
        let f = cmd.movement.forward;
        let s = cmd.movement.side;
        let pressing = f != 0. || s != 0.;
        let up = l.up();
        let u = (cmd.forward * axis(f) + cmd.right * axis(s)).normalize_or_zero();
        let c = if (l.top.z - l.bottom.z).abs() < 64. {
            0.
        } else {
            CHANGEOVER
        };
        let down = up.dot(u) < -c;
        let v = up
            * if !pressing {
                0.
            } else if down {
                -CLIMB
            } else {
                CLIMB
            };
        if pressing && l.line_distance(player.feet) > FALL_OFF {
            self.leave();
            ladder_tick(player, Vec3::ZERO);
            return;
        }
        let before = player.feet;
        let candidate = before + v * TICK;
        let hit = world.trace_hull(before, candidate, MINS, hull(player.crouched));
        let next = before.lerp(candidate, if hit.start_solid { 0. } else { hit.fraction });
        let t = l.param(before);
        let t2 = l.param(next);
        let len = l.length().max(1e-3);
        let would_leave = (t2 < -1. / len && t2 < t) || (t2 > 1. + 1. / len && t2 > t);
        let near_end = next.distance(l.top).min(next.distance(l.bottom));
        let along = pressing && cmd.forward.dot(up).abs() > ALONG_END;
        let destination = if down { l.bottom } else { l.top };
        let at_exit = next.distance(destination) <= CLIMB * TICK;
        let use_dismount = cmd.fresh_use || (at_exit && pressing && !along);
        ladder_tick(
            player,
            if hit.fraction < 1. || would_leave {
                Vec3::ZERO
            } else {
                v
            },
        );
        if !would_leave {
            player.feet = next;
        }
        if !use_dismount {
            return;
        }
        if let Some(spot) = dismount(l, player, world, cmd.forward, cmd.fresh_use) {
            self.leave();
            self.start_forced(player.feet, spot, cmd.cap, None);
        } else if cmd.fresh_use && (would_leave || near_end > END_RADIUS) {
            player.velocity = (cmd.forward * USE_LEAVE).with_z(USE_LEAVE_VZ);
            self.leave();
        }
    }
}

struct ClimbInput {
    movement: Input,
    forward: Vec3,
    right: Vec3,
    fresh_use: bool,
    cap: f32,
}

fn dismount(
    l: &UseableLadder,
    player: &Player,
    world: &impl CollisionWorld,
    forward: Vec3,
    alternate: bool,
) -> Option<Vec3> {
    let (mut best, mut best_score) = (None, f32::NEG_INFINITY);
    let (mut alt, mut alt_dist) = (None, f32::INFINITY);
    for &n in &l.dismounts {
        let spot = n + Vec3::Z;
        if n.distance_squared(player.feet) > DISMOUNT_PICK.powi(2)
            || !can_reach(world, spot, spot, MINS, hull(player.crouched))
        {
            continue;
        }
        let flat = (spot - player.eye()).with_z(0.);
        let dist = flat.length();
        let score = flat.normalize_or_zero().dot(forward);
        if score < DISMOUNT_DOT {
            if dist < alt_dist {
                alt = Some(spot);
                alt_dist = dist;
            }
        } else if score > best_score {
            best = Some(spot);
            best_score = score;
        }
    }
    best.or(alt.filter(|_| alternate && alt_dist <= ALTERNATE_DIST))
}

fn can_reach(world: &impl CollisionWorld, start: Vec3, end: Vec3, mins: Vec3, maxs: Vec3) -> bool {
    let hit = world.trace_hull(start, end, mins, maxs);
    !hit.start_solid && hit.fraction == 1.
}

fn ladder_tick(player: &mut Player, velocity: Vec3) {
    player.ticks += 1;
    player.velocity = velocity;
    player.wish_velocity = velocity;
    player.grounded = false;
    player.jumped = false;
    player.landed = None;
    player.stuck = false;
    player.step_height = 0.;
}

fn hull(crouched: bool) -> Vec3 {
    Vec3::new(16., 16., if crouched { 36. } else { 72. })
}

fn axis(value: f32) -> f32 {
    f32::from(value > 0.) - f32::from(value < 0.)
}

fn speed(input: Input) -> f32 {
    input
        .max_speed
        .unwrap_or(if input.sprint { 320. } else { 190. })
        .min(if input.slow { 150. } else { f32::MAX })
}

#[cfg(test)]
mod tests {
    use super::{CollisionWorld, Entity, Input, Player, PlayerLadders, Vec3, OFF, ON};
    use modkit_core::Trace;

    struct Hall {
        block_exit: bool,
    }

    impl CollisionWorld for Hall {
        fn trace_hull(&self, _: Vec3, end: Vec3, _: Vec3, maxs: Vec3) -> Trace {
            let blocked = self.block_exit && end.x > 16. && end.z > 90. && maxs.z > 0.;
            Trace {
                fraction: if blocked { 0. } else { 1. },
                normal: Vec3::ZERO,
                start_solid: blocked,
                all_solid: blocked,
            }
        }
    }

    fn entity(keys: &[(&str, &str)]) -> Entity {
        Entity {
            properties: keys.iter().map(|&(k, v)| (k.into(), v.into())).collect(),
        }
    }

    #[test]
    fn legacy_reciprocal_endpoints_spawn_one_climbable_line() {
        let endpoint = |name, target, origin| {
            entity(&[
                ("classname", "func_ladderendpoint"),
                ("targetname", name),
                ("target", target),
                ("origin", origin),
            ])
        };
        let mut ladders = PlayerLadders::default();
        ladders.spawn_lines(
            &[
                endpoint("top", "base", "30 0 100"),
                endpoint("base", "top", "30 0 0"),
                endpoint("unpaired", "missing", "0 0 0"),
            ],
            |_| true,
        );
        assert_eq!(ladders.ladders.len(), 1);
        let player = Player::new(Vec3::new(10., 0., 65.));
        let hall = Hall { block_exit: false };
        assert!(ladders.use_key(&player, &hall, Vec3::X, 190.));
    }

    #[test]
    fn brush_contact_climbs_waits_and_jumps_without_a_line_entity() {
        use modkit_core::{Brush, Plane, World, CONTENTS_LADDER};

        let mut ladders = PlayerLadders::default();
        let mut planes = Vec::new();
        for (axis, low, high) in [(Vec3::X, 0., 4.), (Vec3::Y, -40., 40.), (Vec3::Z, 0., 100.)] {
            planes.push(Plane {
                normal: axis,
                distance: high,
            });
            planes.push(Plane {
                normal: -axis,
                distance: -low,
            });
        }
        ladders.spawn(&World {
            ladder_brushes: vec![Brush {
                contents: CONTENTS_LADDER,
                planes,
            }],
            ..Default::default()
        });
        let mut player = Player::new(Vec3::new(-17., 0., 64.));
        let hall = Hall { block_exit: false };
        let input = Input {
            forward: 1.,
            ..Default::default()
        };
        assert!(ladders.step(&mut player, &hall, input, 0.));
        assert!(ladders.climbing());
        assert_eq!(player.feet.z, 3.);
        assert!(ladders.step(&mut player, &hall, Input::default(), 0.));
        assert_eq!(player.feet.z, 3.);
        assert!(!ladders.step(
            &mut player,
            &hall,
            Input {
                jump: true,
                ..Default::default()
            },
            0.
        ));
        assert_eq!(player.velocity, Vec3::new(-270., 0., 0.));
        assert!(!ladders.climbing());
    }

    #[test]
    fn climbs_then_uses_only_a_clear_dismount_or_jumps_off() {
        let mut ladders = PlayerLadders::default();
        ladders.spawn_lines(
            &[
                entity(&[
                    ("classname", "func_useableladder"),
                    ("point0", "0 0 0"),
                    ("point1", "0 0 100"),
                    ("StartDisabled", "1"),
                ]),
                entity(&[
                    ("classname", "info_ladder_dismount"),
                    ("origin", "30 0 100"),
                ]),
            ],
            |_| true,
        );
        let hall = Hall { block_exit: true };
        let mut player = Player::new(Vec3::new(-24., 0., 64.));
        assert!(!ladders.use_key(&player, &hall, Vec3::X, 190.));
        assert!(ladders.input(0, "enable"));
        assert!(ladders.use_key(&player, &hall, Vec3::X, 190.));
        assert_eq!(ladders.take_output(), Some((0, ON)));
        let up = Input {
            forward: 1.,
            ..Default::default()
        };
        for _ in 0..50 {
            assert!(ladders.step(&mut player, &hall, up, 0.5));
        }
        assert_eq!(ladders.entity(), Some(0));
        assert!(player.feet.z >= 96.);
        assert!(ladders.use_key(&player, &hall, Vec3::X, 190.));
        assert!(ladders.step(&mut player, &hall, Input::default(), 0.));
        assert_eq!(ladders.entity(), Some(0));
        let open = Hall { block_exit: false };
        let before = player.feet.z;
        assert!(ladders.step(&mut player, &open, up, -0.5));
        assert_eq!(ladders.entity(), Some(0));
        assert!(player.feet.z < before);
        assert!(!ladders.step(
            &mut player,
            &hall,
            Input {
                jump: true,
                ..Default::default()
            },
            0.
        ));
        assert_eq!(ladders.take_output(), Some((0, OFF)));
        assert_eq!(player.velocity, Vec3::new(200., 0., 50.));

        assert!(ladders.use_key(&player, &open, Vec3::X, 190.));
        for _ in 0..32 {
            ladders.step(&mut player, &open, up, 0.5);
        }
        assert_eq!(ladders.entity(), None);
        assert_eq!(ladders.take_output(), Some((0, OFF)));
        assert_eq!(player.feet, Vec3::new(30., 0., 101.));
    }
}
