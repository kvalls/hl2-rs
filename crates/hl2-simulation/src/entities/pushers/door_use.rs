//! The Use key and the automatic close of `prop_door_rotating` (SDK props.cpp
//! CBasePropDoor::OnUse, DoorActivate, DoorAutoCloseThink, CPropDoorRotating::BeginOpening): the
//! handle turns first and the door starts at its animation's event, and the room a leaf sweeps
//! is looked at before it closes by itself or opens away from the player.

use super::super::{door_sounds::DoorSound, number, sequence_finish, Scene};
use super::{player_hull, Blocker};
use crate::{npc::Controller, npc_probe::ActorHull, physics::Physics};
use glam::{Quat, Vec3};
use modkit_core::{animation::Clip, movement::Player, World};

/// SF_DOOR_USE_CLOSES.
const USE_CLOSES: u32 = 8192;
const AE_DOOR_OPEN: i32 = 1;
/// CDynamicProp::AnimThink, every 0.1 s in whole ticks.
const THINK: f64 = 0.105;
/// The inputs that a turned handle gives the door and its linked leaves (DoorActivate): Open and
/// Close without the handle's sound.
pub(in crate::entities) const SWING_OPEN: &str = "swingopen";
pub(in crate::entities) const SWING_SHUT: &str = "swingshut";
/// DoorOpenMoveDone adds this to `returndelay`.
pub(in crate::entities) const RETURN_MARGIN: f64 = 0.1;

/// Seconds from the handle to the motion: the first think that sees the event passed, or the
/// animation over, which it is from its last visible cycle on (StudioFrameAdvance).
fn handle_time(clip: &Clip) -> f64 {
    let Some(event) = clip.events.iter().find(|e| e.id == AE_DOOR_OPEN) else {
        return 0.;
    };
    let passed = f64::from(event.cycle * clip.duration()).min(sequence_finish(clip));
    (passed / THINK).ceil().max(1.) * THINK
}

/// Whoever used a door, until its handle's animation comes to the event.
#[derive(Clone, Copy, Debug)]
pub(super) struct DoorUse {
    at: f64,
    opener: Option<Vec3>,
    by: Blocker,
    /// Whether an open door has the room to close.
    can_close: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Forward,
    Back,
}

impl Side {
    /// The sign of `State::angle` for a leaf that opens to this side.
    fn sign(self) -> f32 {
        match self {
            Self::Forward => -1.,
            Self::Back => 1.,
        }
    }
}

/// Whether `slavename`, or else its own name, makes `other` a slave of the door `id`.
fn claims(world: &World, id: usize, other: usize) -> bool {
    let (door, slave) = (&world.entities[id], &world.entities[other]);
    let named = |key: &str| door.get(key).filter(|name| !name.is_empty());
    id != other
        && door.class() == slave.class()
        && named("targetname").is_some()
        && (named("slavename").or_else(|| named("targetname")))
            .is_some_and(|name| slave.get("targetname") == Some(name))
}

impl Scene {
    /// The leaves that open together: the master and the doors it names.
    pub(in crate::entities) fn door_leaves(&self, world: &World, id: usize) -> Vec<usize> {
        let master = self.door_master(world, id);
        (0..world.entities.len())
            .filter(|&other| other == master || claims(world, master, other))
            .collect()
    }

    /// CBasePropDoor::Activate: the master is the door that names this one; of two that name
    /// each other, the first.
    pub(super) fn door_master(&self, world: &World, id: usize) -> usize {
        let above = (0..world.entities.len()).find(|&other| claims(world, other, id));
        match above {
            Some(other) if claims(world, id, other) => id.min(other),
            Some(other) => other,
            None => id,
        }
    }

    /// CBasePropDoor::OnUse, by the player or an NPC at `opener`.
    pub(in crate::entities) fn use_prop_door(
        &mut self,
        world: &World,
        id: usize,
        opener: Option<Vec3>,
        by: Blocker,
    ) {
        let master = self.door_master(world, id);
        let s = &self.states[master];
        let (closed, open) = (
            s.fraction.abs() < 0.00001,
            (s.fraction - 1.).abs() < 0.00001,
        );
        // IsDoorAjar: it rests on the way, where the map put it.
        let ajar = !closed && !open && (s.target - s.fraction).abs() < 0.00001;
        let (opening, closed) = (s.target > 0. && !ajar, closed && s.target <= 0.);
        let use_closes = number(&world.entities[master], "spawnflags", 0.) as u32 & USE_CLOSES != 0;
        if closed || opening && open && use_closes {
            if s.locked {
                self.turn_handle(world, master, "ACT_DOOR_LOCKED");
                self.door_sound(world, master, DoorSound::Handle { locked: true });
                self.fire(master, "OnLockedUse", by.activator());
            } else if !self.pushers.uses.contains_key(&master) {
                self.door_sound(world, master, DoorSound::Handle { locked: false });
                let delay = self.turn_handle(world, master, "ACT_DOOR_OPEN");
                let door_use = DoorUse {
                    at: self.time + delay,
                    opener,
                    by,
                    can_close: true,
                };
                self.pushers.uses.insert(master, door_use);
            }
        } else if opening && !open && use_closes {
            self.send_leaves(world, master, "Close", None, by);
        } else if !opening {
            // Out of the way of what it closes on.
            let blocker = self.pushers.blocked.get(&master).copied();
            let from = match blocker {
                Some(Blocker::Entity(other)) => self.states.get(other).map(|s| s.origin),
                _ => opener,
            };
            self.send_leaves(world, master, "Open", from, by);
        }
    }

    /// Plays a door's handle animation; returns when the door is to start.
    fn turn_handle(&mut self, world: &World, id: usize, activity: &str) -> f64 {
        if !self.actor_has_activity(world, id, activity)
            || !self.animate(world, id, activity, false)
        {
            return 0.;
        }
        let instance = world.model_instances.iter().find(|i| i.entity == Some(id));
        instance
            .and_then(|i| world.rigs.get(&i.asset_key()))
            .and_then(|rig| rig.clips.get(&self.states[id].animation))
            .map_or(0., handle_time)
    }

    fn send_leaves(
        &mut self,
        world: &World,
        id: usize,
        input: &str,
        opener: Option<Vec3>,
        by: Blocker,
    ) {
        for leaf in self.door_leaves(world, id) {
            self.send(leaf, input, "");
            let sent = self.queue.last_mut().expect("queued door use");
            sent.opener = opener;
            sent.activator = by.activator();
        }
    }

    /// DoorActivate: a used door starts when its handle is down.
    pub(in crate::entities) fn start_used_door(&mut self, world: &World, id: usize) {
        let due = |door_use: &DoorUse| door_use.at <= self.time;
        if !self.pushers.uses.get(&id).is_some_and(due) {
            return;
        }
        let used = self.pushers.uses.remove(&id).expect("a used door");
        let s = &self.states[id];
        let input = if s.target <= 0. {
            SWING_OPEN
        } else if used.can_close && (s.fraction - 1.).abs() < 0.00001 {
            SWING_SHUT
        } else {
            return;
        };
        self.send_leaves(world, id, input, used.opener, used.by);
    }

    /// The doors about to close by themselves or to start after a use: whether there is room.
    pub(super) fn check_doorways(
        &mut self,
        world: &World,
        physics: &Physics,
        player: &Player,
        time: f64,
    ) {
        let closing: Vec<usize> = (self.states.iter().enumerate())
            .filter(|(_, s)| !s.killed && s.return_at.is_some_and(|at| at <= time))
            .map(|(id, _)| id)
            .filter(|&id| world.entities[id].class() == "prop_door_rotating")
            .collect();
        for id in closing {
            let both = [Side::Forward, Side::Back];
            let leaves = self.door_leaves(world, id);
            let clear = (leaves.iter())
                .all(|&leaf| self.leaf_has_room(physics, (leaf, &both), player, None));
            if !clear {
                let wait = self.states[id].wait + RETURN_MARGIN;
                self.states[id].return_at = Some(time + wait);
            }
        }
        let due: Vec<_> = (self.pushers.uses.iter())
            .filter(|(_, door_use)| door_use.at <= time)
            .map(|(id, door_use)| (*id, *door_use))
            .collect();
        for (id, door_use) in due {
            self.check_used_door(world, physics, player, (id, door_use));
        }
    }

    fn check_used_door(
        &mut self,
        world: &World,
        physics: &Physics,
        player: &Player,
        (id, door_use): (usize, DoorUse),
    ) {
        let leaves = self.door_leaves(world, id);
        let by = Some(door_use.by);
        if self.states[id].target > 0. {
            let clear = leaves.iter().all(|&leaf| {
                let side = if self.states[leaf].angle < 0. {
                    Side::Forward
                } else {
                    Side::Back
                };
                self.leaf_has_room(physics, (leaf, &[side]), player, by)
            });
            if let Some(used) = self.pushers.uses.get_mut(&id) {
                used.can_close = clear;
            }
        } else if door_use.by == Blocker::Player {
            for leaf in leaves {
                if number(&world.entities[leaf], "opendir", 0.) != 0. {
                    continue;
                }
                let side = self.side_away_from(leaf, door_use.opener);
                if !self.leaf_has_room(physics, (leaf, &[side]), player, by) {
                    self.pushers.toward.insert(leaf);
                }
            }
        }
    }

    /// CheckDoorClear: nobody but `user` and no heavy prop in the boxes around the leaf closed
    /// and open to these sides.
    fn leaf_has_room(
        &self,
        physics: &Physics,
        (leaf, sides): (usize, &[Side]),
        player: &Player,
        user: Option<Blocker>,
    ) -> bool {
        let s = &self.states[leaf];
        let closed = s.rotation * Quat::from_axis_angle(s.axis, -s.angle * s.fraction);
        let open = |side: &Side| {
            let angle = s.angle.abs() * side.sign();
            (s.origin, closed * Quat::from_axis_angle(s.axis, angle))
        };
        let poses: Vec<_> = std::iter::once((s.origin, closed))
            .chain(sides.iter().map(open))
            .collect();
        let Some((low, high)) = physics.volume_at(leaf, &poses) else {
            return true;
        };
        let inside = |body: &ActorHull| {
            (body.feet + body.hull.mins).cmplt(high).all()
                && (body.feet + body.hull.maxs).cmpgt(low).all()
        };
        let player_in = user != Some(Blocker::Player)
            && !self.player_noclip
            && !player.dead
            && inside(&player_hull(player));
        let npc_in = || {
            self.states.iter().enumerate().any(|(id, s)| {
                user != Some(Blocker::Entity(id))
                    && s.collides()
                    && physics.npc_hull_box(id).is_some_and(|hull| {
                        inside(&ActorHull {
                            entity: Some(id),
                            feet: s.origin,
                            hull,
                        })
                    })
            })
        };
        !player_in && !npc_in() && !physics.heavy_prop_in((low, high))
    }

    /// The side a leaf opens to, away from `opener`.
    fn side_away_from(&self, id: usize, opener: Option<Vec3>) -> Side {
        let s = &self.states[id];
        let ahead = opener.is_some_and(|from| (s.rotation * Vec3::X).dot(from - s.origin) > 0.);
        if ahead {
            Side::Back
        } else {
            Side::Forward
        }
    }

    /// BeginOpening: turns the leaf's way to the side it is to open to. On its way it keeps its
    /// pose and may come through the frame to the other side.
    pub(in crate::entities) fn open_leaf_away(
        &mut self,
        world: &World,
        id: usize,
        opener: Option<Vec3>,
    ) {
        let toward = self.pushers.toward.remove(&id);
        let side = match number(&world.entities[id], "opendir", 0.) as i32 {
            1 => Side::Forward,
            2 => Side::Back,
            _ => match (self.side_away_from(id, opener), toward) {
                (side, false) => side,
                (Side::Forward, true) => Side::Back,
                (Side::Back, true) => Side::Forward,
            },
        };
        let s = &mut self.states[id];
        let angle = s.angle.abs() * side.sign();
        if angle != s.angle {
            s.angle = angle;
            s.fraction = -s.fraction;
        }
    }

    /// Before the NPCs move: the doors that do not open for one of them. It goes on up to a brush
    /// door that is shut or closing (CAI_BaseNPC::OnObstructingDoor), and to a prop door that is
    /// not locked besides or still swings open (OnUpcomingPropDoor).
    pub(crate) fn show_doors(&self, world: &World, controller: &mut Controller) {
        controller.see_doors(|door| {
            let s = &self.states[door];
            match self.ent(world, door).class() {
                "prop_door_rotating" if s.door_closed() => s.locked,
                "prop_door_rotating" => (s.target - s.fraction).abs() < 0.00001,
                _ => !s.door_closed(),
            }
        });
    }

    /// Starts a door on its way: OnOpen or OnClose.
    pub(in crate::entities) fn send_door(&mut self, id: usize, target: f32, activator: usize) {
        self.states[id].target = target;
        self.states[id].return_at = None;
        let output = if target > 0. { "OnOpen" } else { "OnClose" };
        self.fire(id, output, activator);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::animation::{ClipEvent, ClipLayer};

    /// Ticks from the handle to the motion in the retail game (demos of d1_trainstation_02 and
    /// _03): 14 for door01_left's 13 frames, 21 for door02_double's 101.
    #[test]
    fn a_door_moves_when_its_handle_has_turned() {
        let clip = |frames: usize, cycle: Option<f32>| Clip {
            events: (cycle.iter())
                .map(|&cycle| ClipEvent {
                    cycle,
                    id: AE_DOOR_OPEN,
                    flags: 0,
                    name: String::new(),
                    options: String::new(),
                })
                .collect(),
            fps: 30.,
            looping: false,
            frames: vec![Vec::new(); frames],
            layer: ClipLayer {
                fade_out: 0.2,
                ..Default::default()
            },
        };
        let ticks = |clip| (handle_time(&clip) / 0.015).round() as i32;
        assert_eq!(ticks(clip(13, Some(0.667))), 14);
        assert_eq!(ticks(clip(101, Some(0.08))), 21);
        assert_eq!(ticks(clip(13, None)), 0);
    }
}
