//! The player on ladders: func_useableladder, pairs of func_ladderendpoint and
//! info_ladder_dismount.
//!
//! A ladder is a line. The player glides onto it, moves along it and leaves it at a dismount
//! point, with Use or with a jump. The rules are the Source SDK's
//! (`game/shared/hl2/hl_gamemovement.cpp`, `game/shared/func_ladder.cpp`). Brushes with
//! CONTENTS_LADDER mean nothing to HL2's player: its LadderMove never looks for them.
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

use crate::entities::Scene;
use glam::{Quat, Vec3};
use modkit_core::{
    movement::{CollisionWorld, Input, Player, HULL_MAXS, HULL_MINS, TICK},
    parse_vec3, Entity,
};
use std::collections::BTreeSet;

/// How far from the feet a ladder is looked for, units.
const FIND: f32 = 64.;
/// Who walks at a ladder gets on when it is this near and at most this far (degrees) from
/// straight ahead; right at the ladder the direction does not matter.
const CONE_DISTANCE: f32 = 32.;
const CONE_ANGLE: f32 = 15.;
const REALLY_CLOSE: f32 = 4.;
/// This near to one of its ends the player is at that end.
const AT_END: f32 = 16.;
/// MAX_CLIMB_SPEED, units a second.
const CLIMB: f32 = 200.;
/// Further from the line than this a climbing player falls off.
const FALL_OFF: f32 = 6.;
/// Who lets go with Use is pushed this fast to where he looks; that and a jump also lift him.
const LET_GO: f32 = 100.;
const LIFT: f32 = 50.;
/// Dismount points: how far they count, how well the player has to face one, and how far the
/// nearest one may be when he faces none and has no other way.
const EXIT_DISTANCE: f32 = 100.;
const EXIT_FACING: f32 = 0.5;
const LAST_RESORT: f32 = 60.;
/// sv_ladderautomountdot: looking along the ladder; and looking straight along it.
const ALONG: f32 = 0.4;
const STRAIGHT_ALONG: f32 = 0.9;
/// SF_LADDER_DONTGETON: only tells that somebody wanted to get on.
const DONT_GET_ON: u32 = 1;
/// What the player hears when he gets on.
pub const MOUNT_SOUND: &str = "Ladder.StepRight";
const ON: &str = "OnPlayerGotOnLadder";
const OFF: &str = "OnPlayerGotOffLadder";

/// An info_ladder_dismount.
#[derive(Clone, Debug)]
struct Exit {
    id: usize,
    place: Vec3,
    /// It has a parent and goes where that goes.
    hangs: bool,
}

#[derive(Clone, Debug)]
struct Ladder {
    /// The entity whose inputs and outputs are the ladder's.
    id: usize,
    top: Vec3,
    bottom: Vec3,
    enabled: bool,
    dont_get_on: bool,
    exits: Vec<Exit>,
    /// It has a parent (a crane, a door) and goes where that goes: its ends as its own entity
    /// sees them, once they are known.
    hangs: bool,
    local: Option<[Vec3; 2]>,
    /// Its ends stand on the floor below them already.
    settled: bool,
}

impl Ladder {
    fn length(&self) -> f32 {
        self.top.distance(self.bottom)
    }
    fn up(&self) -> Vec3 {
        (self.top - self.bottom).normalize_or_zero()
    }
    /// The place on the ladder that is nearest to `p`.
    fn closest(&self, p: Vec3) -> Vec3 {
        let way = self.top - self.bottom;
        self.bottom + way * ((p - self.bottom).dot(way) / way.length_squared()).clamp(0., 1.)
    }
    /// How far down the ladder's line `p` is: 0 at the top, 1 at the bottom.
    fn depth(&self, p: Vec3) -> f32 {
        let way = self.bottom - self.top;
        (p - self.top).dot(way) / way.length_squared()
    }
    /// How far `p` is from the ladder's line.
    fn off_line(&self, p: Vec3) -> f32 {
        let up = self.up();
        let from = p - self.bottom;
        (from - up * from.dot(up)).length()
    }
    /// SearchForDismountPoints: looks round both ends and every 40 units between them.
    fn has_near(&self, place: Vec3) -> bool {
        let up = self.up();
        let steps = (self.length() / 40.).ceil() as usize;
        std::iter::once(self.top)
            .chain((0..steps).map(|step| self.bottom + up * 40. * step as f32))
            .any(|from| from.distance(place) < EXIT_DISTANCE)
    }
    /// CheckLadderAutoMountCone: walks at the ladder.
    fn is_walked_at(&self, feet: Vec3, spot: Vec3, keys: &Keys) -> bool {
        let to = spot - feet;
        let distance = to.length();
        let forward = keys.forward.with_z(0.).normalize_or_zero();
        let facing = forward.dot(to.with_z(0.).normalize_or_zero());
        let strafes = keys.input.side.abs() * 450. >= 1.;
        let along = self.up().dot(keys.forward).abs() > ALONG;
        distance > 0.
            && distance < CONE_DISTANCE
            && ((facing > 0. && !strafes) || along)
            && (facing > CONE_ANGLE.to_radians().cos() || distance < REALLY_CLOSE)
    }
    /// CheckLadderAutoMountEndPoint: stands at one end and looks to the other.
    fn is_looked_along(&self, feet: Vec3, forward: Vec3) -> bool {
        let way = if self.top.distance(feet) < AT_END {
            -self.up()
        } else if self.bottom.distance(feet) <= AT_END {
            self.up()
        } else {
            return false;
        };
        way.dot(forward) > ALONG
    }
    /// The free dismount point the player faces best; with `any_near`, the nearest one at hand
    /// if he faces none.
    fn exit(
        &self,
        player: &Player,
        world: &impl CollisionWorld,
        forward: Vec3,
        any_near: bool,
    ) -> Option<Vec3> {
        let (mut faced, mut near) = (None::<(f32, Vec3)>, None::<(f32, Vec3)>);
        for exit in &self.exits {
            let place = exit.place + Vec3::Z;
            if exit.place.distance(player.feet) > EXIT_DISTANCE || !fits(world, player, place) {
                continue;
            }
            let to = (place - player.eye()).with_z(0.);
            let (distance, facing) = (to.length(), to.normalize_or_zero().dot(forward));
            if facing < EXIT_FACING {
                if near.is_none_or(|(least, _)| distance < least) {
                    near = Some((distance, place));
                }
            } else if faced.is_none_or(|(best, _)| facing > best) {
                faced = Some((facing, place));
            }
        }
        faced
            .or(near.filter(|(distance, _)| any_near && *distance <= LAST_RESORT))
            .map(|(_, place)| place)
    }
}

/// The way onto a ladder or off it, which nothing stops (StartForcedMove).
#[derive(Clone, Copy, Debug)]
struct Way {
    start: Vec3,
    goal: Vec3,
    time: f32,
    ticks: u32,
    /// The ladder at its end; none on the way off.
    ladder: Option<usize>,
}

/// What the player does this tick.
struct Keys<'a> {
    input: &'a Input,
    /// Use went down.
    used: bool,
    forward: Vec3,
    right: Vec3,
    /// How fast he gets onto a ladder and off it.
    speed: f32,
}

#[derive(Clone, Debug, Default)]
pub struct PlayerLadders {
    ladders: Vec<Ladder>,
    current: Option<usize>,
    way: Option<Way>,
    used: bool,
    outputs: Vec<(usize, &'static str)>,
    /// `sv_ladder_useonly`: nobody gets on by walking.
    pub use_only: bool,
    next_hint: f64,
}

impl PlayerLadders {
    /// The map's ladders.
    pub(crate) fn spawn(&mut self, entities: &[Entity]) {
        *self = Self {
            ladders: lines(entities, |_| true),
            use_only: self.use_only,
            ..Self::default()
        };
    }

    /// Follows ladder entities that came or went after the map loaded: those `live` keeps are
    /// the map's ladders now. One that stayed is as it was, and so is who hangs on it.
    pub(crate) fn respawn(&mut self, entities: &[Entity], live: impl Fn(usize) -> bool) {
        let mut ladders = lines(entities, live);
        let index = |id: usize| ladders.iter().position(|ladder| ladder.id == id);
        let moved: Vec<_> = self.ladders.iter().map(|ladder| index(ladder.id)).collect();
        let now = |i: usize| moved.get(i).copied().flatten();
        if self.current.is_some_and(|i| now(i).is_none()) {
            self.leave();
        }
        self.current = self.current.and_then(now);
        if let Some(way) = &mut self.way {
            way.ladder = way.ladder.and_then(now);
        }
        for (old, new) in std::mem::take(&mut self.ladders).into_iter().zip(moved) {
            let Some(new) = new.map(|i| &mut ladders[i]) else {
                continue;
            };
            let exits = std::mem::take(&mut new.exits);
            *new = Ladder { exits, ..old };
        }
        self.ladders = ladders;
    }

    #[cfg(test)]
    pub(crate) fn lines(&self) -> Vec<(usize, bool)> {
        let ladders = self.ladders.iter();
        ladders.map(|ladder| (ladder.id, ladder.enabled)).collect()
    }

    /// DisplayLadderHudHint: with `sv_ladder_useonly` a ladder within reach is told of, once a
    /// minute.
    fn hint_due(&mut self, player: &Player, world: &impl CollisionWorld, now: f64) -> bool {
        let due = self.use_only
            && !player.dead
            && !self.climbing()
            && self.way.is_none()
            && now >= self.next_hint
            && self.nearest(player, world).is_some();
        if due {
            self.next_hint = now + 60.;
        }
        due
    }

    pub(crate) fn input(&mut self, id: usize, input: &str) -> bool {
        let Some(ladder) = self.ladders.iter_mut().find(|ladder| ladder.id == id) else {
            return false;
        };
        match input {
            "enable" => ladder.enabled = true,
            "disable" => ladder.enabled = false,
            _ => return false,
        }
        true
    }

    pub fn has_ladders(&self) -> bool {
        !self.ladders.is_empty()
    }

    /// The player hangs on a ladder.
    pub fn climbing(&self) -> bool {
        self.current.is_some()
    }

    /// The Use key went down; the next step does what a ladder makes of it. True when the player
    /// uses nothing else with it: he is on a ladder (CHL2_Player::PlayerUse) or gets onto one
    /// (SwallowUseKey).
    pub fn press_use(
        &mut self,
        player: &Player,
        world: &impl CollisionWorld,
        forward: Vec3,
    ) -> bool {
        self.used = self.has_ladders();
        self.climbing()
            || self.way.is_none()
                && (self.faced(player, world, forward))
                    .is_some_and(|(i, spot)| self.takes(i, spot, player, world))
    }

    /// Something else moves the player now: he is on no ladder any more.
    pub fn cancel(&mut self) {
        self.leave();
        self.way = None;
        self.used = false;
    }

    fn leave(&mut self) {
        if let Some(i) = self.current.take() {
            self.outputs.push((self.ladders[i].id, OFF));
        }
    }

    /// Puts the ladders where their maps mean them: an end that hangs a little over the floor
    /// stands on it (SetEndPoints), and what has a parent goes with it. `place` tells where an
    /// entity is and how it is turned.
    fn follow(&mut self, world: &impl CollisionWorld, place: impl Fn(usize) -> (Vec3, Quat)) {
        for ladder in &mut self.ladders {
            if !std::mem::replace(&mut ladder.settled, true) {
                for end in [&mut ladder.top, &mut ladder.bottom] {
                    let over = *end + Vec3::Z * 4.;
                    let trace = world.trace_hull(over, *end, HULL_MINS, HULL_MAXS);
                    if !trace.start_solid {
                        *end = over.lerp(*end, trace.fraction);
                    }
                }
            }
        }
        for ladder in &mut self.ladders {
            for exit in ladder.exits.iter_mut().filter(|exit| exit.hangs) {
                exit.place = place(exit.id).0;
            }
            if ladder.hangs {
                let (origin, rotation) = place(ladder.id);
                let ends = [ladder.top, ladder.bottom];
                let local = *ladder
                    .local
                    .get_or_insert_with(|| ends.map(|end| rotation.inverse() * (end - origin)));
                [ladder.top, ladder.bottom] = local.map(|end| origin + rotation * end);
            }
        }
    }

    /// The ladder's part of a player's tick (LadderMove, FullLadderMove); `pitch` is the view's
    /// in radians, up positive. False leaves the tick to his ordinary move.
    fn step(
        &mut self,
        player: &mut Player,
        world: &impl CollisionWorld,
        input: &Input,
        pitch: f32,
    ) -> bool {
        let used = std::mem::take(&mut self.used);
        if player.dead {
            self.cancel();
            return false;
        }
        if self.climbing() || self.way.is_some() {
            player.duck(input.crouch, false, world, TICK);
        }
        if let Some(way) = self.way.take() {
            if self.glide(way, player) {
                return true;
            }
        }
        if self.current.is_some_and(|i| !self.ladders[i].enabled) {
            self.leave();
        }
        let (sin, cos) = input.yaw.sin_cos();
        let keys = Keys {
            input,
            used,
            forward: Vec3::new(cos * pitch.cos(), sin * pitch.cos(), pitch.sin()),
            right: Vec3::new(sin, -cos, 0.),
            speed: player.max_speed(input).max(1.),
        };
        match self.current {
            None => self.mount(player, world, &keys),
            Some(_) if input.jump => {
                let back = input.forward < 0.;
                player.velocity = keys.forward * if back { -CLIMB } else { CLIMB };
                if keys.forward.z >= 0. {
                    player.velocity.z += LIFT;
                }
                self.leave();
                false
            }
            Some(i) => self.climb(i, player, world, &keys),
        }
    }

    /// ContinueForcedMove: true while the player is on his way.
    fn glide(&mut self, mut way: Way, player: &mut Player) -> bool {
        way.ticks += 1;
        let part = way.ticks as f32 * TICK / way.time;
        player.suspend();
        player.feet = way.start.lerp(way.goal, part.min(1.));
        if part <= 1. {
            self.way = Some(way);
            return true;
        }
        player.velocity = Vec3::ZERO;
        self.current = way.ladder;
        false
    }

    fn set_out(&mut self, player: &mut Player, goal: Vec3, speed: f32, ladder: Option<usize>) {
        self.way = Some(Way {
            start: player.feet,
            goal,
            time: (goal.distance(player.feet) / speed).max(0.001),
            ticks: 0,
            ladder,
        });
        player.suspend();
    }

    /// The nearest ladder within reach that nothing stands before, and its nearest place.
    fn nearest(&self, player: &Player, world: &impl CollisionWorld) -> Option<(usize, Vec3)> {
        let feet = player.feet;
        let waist = feet + Vec3::Z * player.hull_maxs().z / 2.;
        let mut best = None;
        for (i, ladder) in self.ladders.iter().enumerate().filter(|(_, l)| l.enabled) {
            let spot = ladder.closest(feet);
            let distance = spot.distance(feet);
            if distance > FIND || best.is_some_and(|(_, _, least)| distance >= least) {
                continue;
            }
            if clear(world, feet, spot, Vec3::ZERO, Vec3::ZERO)
                || clear(world, waist, spot, Vec3::ZERO, Vec3::ZERO)
            {
                best = Some((i, spot, distance));
            }
        }
        best.map(|(i, spot, _)| (i, spot))
    }

    /// The ladder in front of him that Use is meant for (LookingAtLadder), and its nearest place.
    fn faced(
        &self,
        player: &Player,
        world: &impl CollisionWorld,
        forward: Vec3,
    ) -> Option<(usize, Vec3)> {
        // Nothing solid keeps the feet on this side of the line: judged from 8 units back.
        let forward = forward.with_z(0.);
        let least = if self.use_only { -0.99 } else { 0. };
        let from = player.feet - forward * 8.;
        self.nearest(player, world).filter(|(_, spot)| {
            let to = (spot - from).with_z(0.).normalize_or_zero();
            to.dot(forward.normalize_or_zero()) >= least
        })
    }

    /// The ladder he walks at, or looks along from its end.
    fn walked_at(
        &self,
        player: &Player,
        world: &impl CollisionWorld,
        keys: &Keys,
    ) -> Option<(usize, Vec3)> {
        if self.use_only || keys.input.forward <= 0. {
            return None;
        }
        self.nearest(player, world).filter(|&(i, spot)| {
            let ladder = &self.ladders[i];
            ladder.is_walked_at(player.feet, spot, keys)
                || ladder.is_looked_along(player.feet, keys.forward)
        })
    }

    /// Ladder `i` lets the player on, and there is room for him at `spot` (ReserveSpot).
    fn takes(&self, i: usize, spot: Vec3, player: &Player, world: &impl CollisionWorld) -> bool {
        let free = |place| fits(world, player, place);
        !self.ladders[i].dont_get_on && (free(spot) || free(spot + Vec3::Z))
    }

    /// Gets onto a ladder.
    fn mount(&mut self, player: &mut Player, world: &impl CollisionWorld, keys: &Keys) -> bool {
        let meant = if keys.used {
            self.faced(player, world, keys.forward)
        } else {
            self.walked_at(player, world, keys)
        };
        let Some((i, spot)) = meant else {
            return false;
        };
        self.outputs.push((self.ladders[i].id, ON));
        let gets_on = self.takes(i, spot, player, world);
        if gets_on {
            self.set_out(player, spot, keys.speed, Some(i));
        }
        gets_on
    }

    /// A tick on ladder `i`: up or down it, and off it where it ends. False when he falls off.
    fn climb(
        &mut self,
        i: usize,
        player: &mut Player,
        world: &impl CollisionWorld,
        keys: &Keys,
    ) -> bool {
        let ladder = &self.ladders[i];
        let up = ladder.up();
        let wish = keys.forward * axis(keys.input.forward) + keys.right * axis(keys.input.side);
        let moves = wish != Vec3::ZERO;
        if moves && ladder.off_line(player.feet) > FALL_OFF {
            self.leave();
            return false;
        }
        // Up, unless the keys lead down the ladder; a level one goes to where they lead.
        let level = (ladder.top.z - ladder.bottom.z).abs() < 64.;
        let down = up.dot(wish.normalize_or_zero()) < if level { 0. } else { -0.3 };
        let velocity = match (moves, down) {
            (false, _) => Vec3::ZERO,
            (true, true) => -up * CLIMB,
            (true, false) => up * CLIMB,
        };
        let before = player.feet;
        player.glide(velocity, world, TICK);
        let (from, to) = (ladder.depth(before), ladder.depth(player.feet));
        let slack = 1. / ladder.length();
        let leaves = (to < -slack && to < from) || (to > 1. + slack && to > from);
        let end = [ladder.top, ladder.bottom].map(|end| end.distance(player.feet));
        let end = end[0].min(end[1]);
        let at_end = end < AT_END;
        // sv_autoladderdismount: who comes to an end and does not look along the ladder goes on.
        let goes_on = moves && end < CLIMB * TICK && keys.forward.dot(up).abs() <= STRAIGHT_ALONG;
        if keys.used || goes_on {
            // Midway only a dismount point he faces will do.
            let any_near = keys.used && (leaves || at_end);
            if let Some(goal) = ladder.exit(player, world, keys.forward, any_near) {
                self.leave();
                self.set_out(player, goal, keys.speed, None);
                return true;
            }
            if keys.used && (leaves || !at_end) {
                player.velocity = (keys.forward * LET_GO).with_z(LIFT);
                self.leave();
                return true;
            }
        }
        if leaves {
            player.feet = before;
            player.velocity = velocity;
        }
        true
    }
}

impl Scene {
    /// The player's tick on a ladder; false leaves it to his ordinary move.
    pub fn climb_ladder(
        &mut self,
        player: &mut Player,
        world: &impl CollisionWorld,
        input: &Input,
        pitch: f32,
    ) -> bool {
        let (ladders, states) = (&mut self.trains.player_ladders, &self.states);
        if !ladders.has_ladders() {
            return false;
        }
        ladders.follow(world, |id| (states[id].origin, states[id].rotation));
        if ladders.hint_due(player, world, self.time) {
            self.intro.key_hint = Some(("#Valve_Hint_Ladder".into(), self.time));
        }
        let climbs = ladders.step(player, world, input, pitch);
        for (id, output) in std::mem::take(&mut ladders.outputs) {
            if output == ON {
                self.sounds.push(MOUNT_SOUND.into());
            }
            self.fire(id, output, usize::MAX);
        }
        climbs
    }
}

/// The ladders of the entities that `live` keeps. An endpoint and the one it names make one.
fn lines(entities: &[Entity], live: impl Fn(usize) -> bool) -> Vec<Ladder> {
    let mut paired = BTreeSet::new();
    let mut ladders = Vec::new();
    for (id, entity) in entities.iter().enumerate().filter(|(id, _)| live(*id)) {
        let Some((a, b)) = ends(entities, id, &mut paired) else {
            continue;
        };
        if !a.is_finite() || !b.is_finite() || a.distance_squared(b) < 1. {
            continue;
        }
        let (top, bottom) = if a.z >= b.z { (a, b) } else { (b, a) };
        let flags = entity.get("spawnflags").and_then(|f| f.trim().parse().ok());
        let mut ladder = Ladder {
            id,
            top,
            bottom,
            enabled: entity.get("startdisabled") != Some("1"),
            dont_get_on: flags.unwrap_or(0) & DONT_GET_ON != 0,
            exits: Vec::new(),
            hangs: has_parent(entity),
            local: None,
            settled: false,
        };
        ladder.exits = (entities.iter().enumerate())
            .filter(|(_, e)| e.class() == "info_ladder_dismount")
            .filter(|(id, _)| live(*id))
            .filter(|(_, e)| {
                (e.get("target").filter(|name| !name.is_empty()))
                    .is_none_or(|name| entity.is_named(name))
            })
            .filter(|(_, e)| ladder.has_near(e.origin()))
            .map(|(id, e)| Exit {
                id,
                place: e.origin(),
                hangs: has_parent(e),
            })
            .collect();
        ladders.push(ladder);
    }
    ladders
}

/// The two ends of the ladder that entity `id` stands for; each pair of endpoints once.
fn ends(entities: &[Entity], id: usize, paired: &mut BTreeSet<usize>) -> Option<(Vec3, Vec3)> {
    let entity = &entities[id];
    match entity.class() {
        "func_useableladder" => Some((
            parse_vec3(entity.get("point0")?)?,
            parse_vec3(entity.get("point1")?)?,
        )),
        "func_ladderendpoint" if !paired.contains(&id) => {
            let name = entity.get("target").filter(|name| !name.is_empty())?;
            let other = entities.iter().position(|e| e.is_named(name))?;
            if other == id || entities[other].class() != "func_ladderendpoint" {
                return None;
            }
            paired.extend([id, other]);
            Some((entity.origin(), entities[other].origin()))
        }
        _ => None,
    }
}

fn has_parent(entity: &Entity) -> bool {
    entity
        .get("parentname")
        .is_some_and(|name| !name.is_empty())
}

fn clear(world: &impl CollisionWorld, from: Vec3, to: Vec3, mins: Vec3, maxs: Vec3) -> bool {
    let trace = world.trace_hull(from, to, mins, maxs);
    !trace.start_solid && trace.fraction == 1.
}

/// The player has room at `feet`.
fn fits(world: &impl CollisionWorld, player: &Player, feet: Vec3) -> bool {
    clear(world, feet, feet, HULL_MINS, player.hull_maxs())
}

fn axis(value: f32) -> f32 {
    f32::from(value > 0.) - f32::from(value < 0.)
}

#[cfg(test)]
mod tests;
