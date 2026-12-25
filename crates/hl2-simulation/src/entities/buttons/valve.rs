//! `momentary_rot_button`: a wheel that turns while it is used, the other way after each pause,
//! and tells how far it stands with its Position output (Source SDK `game/server/buttons.cpp`
//! CMomentaryRotButton). SetPosition turns it to a place by itself.

use super::{movers, Scene, TOGGLE};
use crate::entities::{inputs::Delivery, number};
use modkit_core::{Entity, World};

const JIGGLE_WHEN_LOCKED: u32 = 8192;
/// UpdateSelf's SetMoveDoneTime: it stops this long after its last use.
const HOLD: f64 = 0.1;
/// SetPosition looks at its goal again at most this many ticks on.
const LOOK_AHEAD_TICKS: f32 = 6.;

/// What happens when the current stretch of its move ends (SetMoveDone).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Done {
    Used,
    Returning,
    AtGoal,
}

#[derive(Clone, Debug)]
pub(super) struct Valve {
    /// StartPosition: the share of the way its place in the map stands for.
    start: f32,
    /// 1 toward its end, -1 toward its start.
    direction: f32,
    return_speed: f32,
    /// Shares of its way per second.
    velocity: f32,
    goal: f32,
    done_at: Option<f64>,
    done: Option<Done>,
    in_use: bool,
    /// UpdateThink is set, and whether it runs; it stays set after a SetPosition has ended.
    thinks: Option<bool>,
    position: f32,
    /// Not while it jiggles.
    tells_position: bool,
    disabled: bool,
}

impl Valve {
    pub(super) fn new(e: &Entity) -> Self {
        let start = number(e, "StartPosition", 0.).clamp(0., 1.);
        let direction = match start {
            0. => -1.,
            1. => 1.,
            _ if number(e, "StartDirection", 1.) == -1. => -1.,
            _ => 1.,
        };
        Self {
            start,
            direction,
            return_speed: number(e, "returnspeed", 0.),
            velocity: 0.,
            goal: start,
            done_at: None,
            done: None,
            in_use: false,
            thinks: None,
            position: 0.,
            tells_position: true,
            disabled: false,
        }
    }

    /// CMomentaryRotButton::Lock and Unlock.
    pub(super) fn lock(&mut self, locked: bool, time: f64) {
        if locked {
            self.velocity = 0.;
            (self.done, self.done_at, self.thinks) = (None, None, None);
        } else {
            self.done = Some(Done::Returning);
            self.done_at = Some(time + HOLD);
        }
    }
}

/// The wheel's keys that its moves need: its whole way in degrees and its speed over it.
struct Way {
    degrees: f32,
    rate: f32,
}

impl Scene {
    fn valve(&mut self, id: usize) -> Option<&mut Valve> {
        self.buttons.items.get_mut(&id)?.valve.as_mut()
    }

    fn valve_way(&self, id: usize) -> Way {
        let degrees = self.states[id].angle.to_degrees().abs();
        let rate = self.buttons.items.get(&id).and_then(|b| b.rate);
        Way {
            degrees: degrees.max(0.001),
            rate: rate.unwrap_or(0.),
        }
    }

    /// GetPos: 0 at its start, 1 at its end.
    fn valve_at(&self, id: usize) -> f32 {
        let start = self.buttons.items.get(&id).and_then(|b| b.valve.as_ref());
        let start = start.map_or(0., |v| v.start);
        (self.states[id].fraction + start).clamp(0., 1.)
    }

    fn put_valve(&mut self, id: usize, at: f32) {
        let start = self.valve(id).map_or(0., |v| v.start);
        let state = &mut self.states[id];
        state.fraction = at - start;
        movers::take_pose(state);
    }

    /// UpdateTarget: the Position output, when it has changed.
    fn tell_position(&mut self, id: usize, at: f32) {
        let changed = self.valve(id).is_some_and(|v| {
            let changed = v.tells_position && v.position != at;
            if changed {
                v.position = at;
            }
            changed
        });
        if changed {
            self.fire_value(id, "Position", at, id);
        }
    }

    pub(super) fn use_valve(&mut self, world: &World, id: usize, activator: usize) {
        let time = self.time;
        let locked = self.states[id].locked;
        let flags = self.buttons.items[&id].flags;
        if self.valve(id).is_none_or(|v| v.disabled) {
            return;
        }
        if locked {
            if self.button_used_locked(world, id, activator) && flags & JIGGLE_WHEN_LOCKED != 0 {
                self.jiggle(id);
            }
            return;
        }
        let way = self.valve_way(id);
        let at = self.valve_at(id);
        let valve = self.valve(id).expect("a wheel");
        let starts = !valve.in_use;
        if starts {
            valve.direction = -valve.direction;
            valve.in_use = true;
        }
        let end = match valve.direction > 0. {
            true if at >= 1. => Some((1., "OnFullyClosed")),
            false if at <= 0. => Some((0., "OnFullyOpen")),
            _ => None,
        };
        valve.done_at = Some(time + HOLD);
        valve.velocity = match end {
            Some(_) => 0.,
            None => valve.direction * way.rate,
        };
        if end.is_none() {
            valve.done = Some(Done::Used);
        }
        valve.thinks.get_or_insert(true);
        let button = self.button(id).expect("a wheel");
        button.activator = activator;
        let sound = button.sound.clone().filter(|_| starts && end.is_none());
        if starts {
            self.fire(id, "OnPressed", activator);
        }
        if let Some((at, output)) = end {
            self.put_valve(id, at);
            self.fire(id, output, id);
        }
        self.button_plays(world, id, sound);
    }

    /// Two degrees back and forth, without telling its position.
    fn jiggle(&mut self, id: usize) {
        let share = 2. / self.valve_way(id).degrees;
        self.send(id, "_DisableUpdateTarget", "");
        for (at, delay) in [(share, 0.01), (0., 0.1), (0.5 * share, 0.2), (0., 0.3)] {
            self.send_delayed(id, "SetPosition", &at.to_string(), delay);
        }
        self.send_delayed(id, "_EnableUpdateTarget", "", 0.5);
    }

    /// The inputs of a wheel.
    pub(in crate::entities) fn valve_input(&mut self, d: &Delivery) -> bool {
        let id = d.id;
        let Some(valve) = self.valve(id) else {
            return false;
        };
        match d.input {
            "enable" => valve.disabled = false,
            "disable" => valve.disabled = true,
            "_enableupdatetarget" => valve.tells_position = true,
            "_disableupdatetarget" => valve.tells_position = false,
            "setpositionimmediately" => {
                valve.goal = d.value.clamp(0., 1.);
                let goal = valve.goal;
                self.put_valve(id, goal);
            }
            "setposition" => self.turn_valve_to(id, d.value.clamp(0., 1.)),
            _ => return false,
        }
        true
    }

    fn turn_valve_to(&mut self, id: usize, goal: f32) {
        let at = self.valve_at(id);
        let valve = self.valve(id).expect("a wheel");
        valve.goal = goal;
        if at == goal {
            valve.velocity = 0.;
            return;
        }
        valve.direction = if at < goal { 1. } else { -1. };
        valve.done = Some(Done::AtGoal);
        valve.thinks = Some(true);
        self.approach_goal(id);
    }

    /// The next stretch toward the goal: some ticks at full speed, or what is left in one.
    fn approach_goal(&mut self, id: usize) {
        let (time, tick) = (self.time, self.tick_dt.max(1e-3));
        let (way, at) = (self.valve_way(id), self.valve_at(id));
        let valve = self.valve(id).expect("a wheel");
        let left = (valve.goal - at).abs();
        let seconds = left / way.rate.max(1e-6);
        let rate = if seconds < tick {
            left / tick
        } else {
            way.rate
        };
        valve.velocity = valve.direction * rate;
        let seconds = seconds.clamp(tick, tick * LOOK_AHEAD_TICKS);
        valve.done_at = Some(time + f64::from(seconds));
    }

    pub(super) fn advance_valve(&mut self, id: usize, dt: f32) {
        let time = self.time;
        let Some(valve) = self.valve(id) else {
            return;
        };
        let (velocity, done_at) = (valve.velocity, valve.done_at);
        if velocity == 0. && done_at.is_none() && valve.thinks != Some(true) {
            return;
        }
        let ends = done_at.is_some_and(|at| at <= time + 1e-6);
        if velocity != 0. {
            self.states[id].fraction += velocity * dt;
            movers::take_pose(&mut self.states[id]);
        }
        if ends {
            self.valve(id).expect("a wheel").done_at = None;
            self.valve_stretch_ends(id);
        }
        if self.valve(id).is_some_and(|v| v.thinks == Some(true)) {
            let at = self.valve_at(id);
            self.tell_position(id, at);
        }
    }

    fn valve_stretch_ends(&mut self, id: usize) {
        let time = self.time;
        let at = self.valve_at(id);
        let way = self.valve_way(id);
        let button = &self.buttons.items[&id];
        let (toggles, activator) = (button.flags & TOGGLE != 0, button.activator);
        let valve = self.valve(id).expect("a wheel");
        match valve.done {
            None => {}
            Some(Done::Used) => {
                valve.velocity = 0.;
                valve.in_use = false;
                if !toggles && valve.return_speed > 0. {
                    valve.done = Some(Done::Returning);
                    valve.direction = -1.;
                    valve.done_at = Some(time + HOLD);
                } else {
                    (valve.done, valve.thinks) = (None, None);
                }
                self.tell_position(id, at);
                self.fire(id, "OnUnpressed", activator);
            }
            Some(Done::Returning) if at <= 0. => {
                valve.velocity = 0.;
                (valve.done, valve.thinks) = (None, None);
                self.put_valve(id, 0.);
                self.tell_position(id, 0.);
            }
            Some(Done::Returning) => {
                valve.velocity = -valve.return_speed / way.degrees;
                valve.done_at = Some(time + HOLD);
                valve.thinks = Some(true);
            }
            Some(Done::AtGoal) => {
                let there = (at - valve.goal) * valve.direction >= -1e-6;
                if !there {
                    return self.approach_goal(id);
                }
                let goal = valve.goal;
                (valve.velocity, valve.thinks) = (0., Some(false));
                self.put_valve(id, goal);
                self.tell_position(id, goal);
                match goal {
                    1. => self.fire(id, "OnFullyClosed", id),
                    0. => self.fire(id, "OnFullyOpen", id),
                    _ => {}
                }
                self.fire(id, "OnReachedPosition", id);
            }
        }
    }
}
