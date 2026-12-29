//! Decisions for the hopper mine (`combine_mine`, Source SDK game/server/hl2/combine_mine.cpp).
//! Each think takes a snapshot of its surroundings and returns requests for the caller.
//! The scene does not drive these decisions yet.

use crate::ai::roll;
use crate::entities::number;
use glam::Vec3;
use serde::Serialize;

pub const MODEL: &str = "models/props_combine/combine_mine01.mdl";
/// The "blendstates" pose parameter with the legs open. Zero grips the ground.
pub const HOOK_RANGE: f32 = 64.;
/// BOUNCEBOMB_WARN_RADIUS and BOUNCEBOMB_DETONATE_RADIUS. The maps' WarnRadius, DetonateRadius,
/// ExplosionRadius and ExplosionDamage keys are read by nothing.
pub const WARN_RADIUS: f32 = 245.;
pub const DETONATE_RADIUS: f32 = 100.;
pub const EXPLODE_RADIUS: f32 = 125.;
pub const EXPLODE_DAMAGE: f32 = 150.;
/// How much of the headroom the body itself takes.
const BODY_RADIUS: f32 = 24.;
/// The counter is checked before each attempt, so the sixth flip still runs.
const MAX_FLIPS: u32 = 5;
/// MINE_MAX_JUMP_HEIGHT of BounceThink, and of CavernBounceThink.
pub const MAX_HOP: f32 = 200.;
pub const MAX_CAVERN_HOP: f32 = 78.;
/// At or below this mass a body can move out from under the mine.
const LIGHT_MASS: f32 = 1000.;
/// How long the gravity gun pulls before a gripping mine comes off.
const PULL_TIME: f64 = 1.;
/// How long a throw counts toward blast ownership.
const ATTACKER_TIME: f64 = 0.5;

/// The glow's colors, at alpha 190 (UpdateLight).
pub const BLUE: [u8; 3] = [0, 0, 255];
pub const RED: [u8; 3] = [255, 0, 0];
pub const GREEN: [u8; 3] = [0, 255, 0];
pub const YELLOW: [u8; 3] = [255, 255, 0];

/// Whether this class is the hopper (its three LINK_ENTITY_TO_CLASS names).
pub fn is_hopper(class: &str) -> bool {
    matches!(class, "combine_mine" | "bounce_bomb" | "combine_bouncemine")
}

/// MINE_STATE_*.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Phase {
    Dormant,
    /// Trying to grip the ground and arm.
    Deploy,
    /// Torn off by the gravity gun.
    Captive,
    /// Gripping, looking for whom to hop at.
    Armed,
    /// Nudged off the ground. It can hit a character even before takeoff.
    Triggered,
    /// The same, thrown by the gravity gun.
    Launched,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
enum Think {
    Settle,
    Search,
    Bounce,
    CavernBounce,
    Captive,
    Explode,
}

/// Effects requested by a mine.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Sound(&'static str),
    /// The warning loop's volume and how long it takes to get there.
    Warn {
        volume: f32,
        seconds: f32,
    },
    /// ApplyForceCenter (kg in/s) and ApplyTorqueCenter (kg m2 deg/s).
    Push {
        force: Vec3,
        torque: Vec3,
    },
    /// The ballsocket to the ground and EnableMotion(false).
    Grip,
    /// The constraint is gone and the body may move.
    Release,
    /// The gun can turn the mine while its grip still holds it in place.
    Strain,
    /// OnPulledUp.
    PulledUp,
    /// SOUND_DANGER, 300 units for 1 s.
    Danger,
    /// SOUND_MOVE_AWAY, 32 units for 0.2 s, 60 units above it.
    MoveAway,
    Explode,
}

/// The closest visible character eligible for the mine's search.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nearest {
    /// Entity index, or `usize::MAX` for the player as in the AI.
    pub id: usize,
    pub distance: f32,
    pub friend: bool,
}

/// What it rests on, as SettleThink's trace finds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rest {
    /// The mass of a body under it, if any.
    pub mass: Option<f32>,
    /// Whether damage can break the support.
    pub breakable: bool,
}

/// What a think knows of the world.
#[derive(Clone, Copy, Debug)]
pub struct Facts {
    pub now: f64,
    /// A scanner or something else carries it (GetParent).
    pub carried: bool,
    pub asleep: bool,
    pub up: Vec3,
    pub mass: f32,
    pub rest: Option<Rest>,
    /// Direction and strength to move away from a prohibited location or another mine.
    pub avoid: Option<(Vec3, f32)>,
    /// The client is in its PVS.
    pub near_player: bool,
    pub nearest: Option<Nearest>,
    /// Smoothed velocity of the pending hop target at takeoff. None if it vanished.
    pub hop_velocity: Option<Vec3>,
    /// Free height above the origin. None under a body, which it tries to knock away.
    pub headroom: Option<f32>,
    pub gravity: f32,
}

/// What touched the mine. A stationary mine in episodic mode can react to debris.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    Trigger,
    Debris { episodic: bool, mine_at_rest: bool },
    Character,
    Solid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    /// The gravity gun or the player's hands.
    Pickup,
    Punt,
    /// OnPhysGunDrop.
    Drop,
    Launch,
}

#[derive(Clone, Debug, Serialize)]
pub struct Hopper {
    pub phase: Phase,
    think: Option<Think>,
    next_think: f64,
    /// The "blendstates" pose parameter.
    pub hooks: f32,
    /// The glow's color while lit.
    pub light: Option<[u8; 3]>,
    /// Whether someone is within the warning radius.
    pub awake: bool,
    foe_nearest: bool,
    lock_silently: bool,
    disarmed: bool,
    pub placed_by_player: bool,
    held: bool,
    /// The citizens' variant in Episode Two.
    cavern: bool,
    flips: u32,
    /// The ballsocket constraint holds it.
    pub gripping: bool,
    grabbed_at: Option<f64>,
    /// m_flLastPhysicsInfluenceTime.
    handled_at: Option<f64>,
    /// The touch function is ExplodeTouch.
    touchy: bool,
    ignore_world_until: f64,
    /// Entity whose velocity to sample when the delayed hop comes due.
    pub hop_target: Option<usize>,
    rng: u64,
}

impl Hopper {
    /// An active mine first thinks 0.1 s after spawn.
    pub fn new(e: &modkit_core::Entity, id: usize, now: f64) -> Self {
        let cavern = number(e, "Modification", 0.) == 1.;
        let mut hopper = Self {
            phase: Phase::Dormant,
            think: None,
            next_think: 0.,
            hooks: HOOK_RANGE,
            light: None,
            awake: false,
            foe_nearest: false,
            lock_silently: number(e, "LockSilently", 0.) != 0.,
            disarmed: number(e, "StartDisarmed", 0.) != 0.,
            placed_by_player: cavern,
            held: false,
            cavern,
            flips: 0,
            gripping: false,
            grabbed_at: None,
            handled_at: None,
            touchy: false,
            ignore_world_until: 0.,
            hop_target: None,
            rng: 0x2545_f491_4f6c_dd1d
                ^ (id as u64)
                    .wrapping_add(1)
                    .wrapping_mul(0x9e37_79b9_7f4a_7c15),
        };
        if !hopper.disarmed {
            hopper.enter(Phase::Deploy, now, &mut Vec::new());
        }
        hopper
    }

    fn random(&mut self, min: f32, max: f32) -> f32 {
        min + roll(&mut self.rng) * (max - min)
    }

    fn schedule(&mut self, think: Think, at: f64) {
        self.think = Some(think);
        self.next_think = at;
    }

    /// Whether the next think is due.
    pub fn due(&self, now: f64) -> bool {
        self.think.is_some() && now >= self.next_think
    }

    /// Whether the next think looks for whoever is near.
    pub fn searches(&self) -> bool {
        self.think == Some(Think::Search)
    }

    /// Whether the player's hand made its blast (HasPhysicsAttacker).
    pub fn thrown_by_player(&self, now: f64) -> bool {
        self.handled_at.is_some_and(|at| now - ATTACKER_TIME <= at)
    }

    fn open_hooks(&mut self, silent: bool, out: &mut Vec<Command>) {
        if !silent {
            out.push(Command::Sound("NPC_CombineMine.OpenHooks"));
        }
        self.hooks = HOOK_RANGE;
    }

    /// SetMineState.
    fn enter(&mut self, phase: Phase, now: f64, out: &mut Vec<Command>) {
        self.phase = phase;
        self.hop_target = None;
        match phase {
            Phase::Dormant => {
                out.push(Command::Warn {
                    volume: 0.,
                    seconds: 0.1,
                });
                self.light = None;
                self.think = None;
            }
            Phase::Captive => {
                out.push(Command::Warn {
                    volume: 0.,
                    seconds: 0.2,
                });
                self.open_hooks(false, out);
                self.release(out);
                self.light = Some(BLUE);
                self.schedule(Think::Captive, now + 0.1);
                self.touchy = false;
            }
            Phase::Deploy => {
                self.open_hooks(true, out);
                self.light = Some(BLUE);
                self.schedule(Think::Settle, now + 0.1);
                self.touchy = false;
            }
            Phase::Armed => {
                self.light = None;
                self.schedule(Think::Search, now + 0.1);
            }
            Phase::Triggered => self.trigger(now, out),
            Phase::Launched => {
                self.light = Some(RED);
                self.think = None;
                self.touchy = true;
            }
        }
    }

    fn release(&mut self, out: &mut Vec<Command>) {
        self.gripping = false;
        out.push(Command::Release);
    }

    /// A nudge off the ground followed by a delayed hop.
    fn trigger(&mut self, now: f64, out: &mut Vec<Command>) {
        self.open_hooks(false, out);
        self.release(out);
        out.push(Command::Danger);
        out.push(Command::Warn {
            volume: 0.,
            seconds: 0.2,
        });
        self.touchy = true;
        let nudge = Vec3::new(self.random(-1., 1.), self.random(-1., 1.), 1.5) * 350.;
        let torque = Vec3::new(10. + self.random(0., 20.), 10. + self.random(0., 20.), 0.);
        out.push(Command::Push {
            force: nudge,
            torque,
        });
        // Only someone who runs over it sets it off before it is in the air.
        self.ignore_world_until = now + 1.;
        self.light = Some(RED);
        let (think, delay) = if self.cavern {
            (Think::CavernBounce, 0.15)
        } else {
            (Think::Bounce, 0.5)
        };
        self.schedule(think, now + delay);
    }

    /// Right the mine or move it off unsuitable ground.
    fn flip(&mut self, force: Vec3, torque: Vec3, out: &mut Vec<Command>) {
        if self.flips > MAX_FLIPS {
            self.think = None;
            return;
        }
        out.push(Command::Sound("NPC_CombineMine.FlipOver"));
        out.push(Command::Push { force, torque });
        self.flips += 1;
    }

    /// Set the warning loop and glow as a character enters or leaves range.
    fn wake(&mut self, awake: bool, out: &mut Vec<Command>) {
        if awake {
            if self.foe_nearest {
                out.push(Command::Sound("NPC_CombineMine.TurnOn"));
                out.push(Command::Warn {
                    volume: 1.,
                    seconds: 0.1,
                });
            }
            self.light = Some(if self.foe_nearest { RED } else { GREEN });
        } else {
            if self.foe_nearest {
                out.push(Command::Sound("NPC_CombineMine.TurnOff"));
            }
            out.push(Command::Warn {
                volume: 0.,
                seconds: 0.1,
            });
            self.light = None;
        }
        self.awake = awake;
    }

    pub fn think(&mut self, facts: &Facts, out: &mut Vec<Command>) {
        let now = facts.now;
        if !self.due(now) {
            return;
        }
        match self.think {
            None => {}
            Some(Think::Settle) => {
                self.next_think = now + 0.05;
                self.settle(facts, out);
            }
            Some(Think::Search) => self.search(facts, out),
            Some(Think::Captive) => {
                self.next_think = now + 0.05;
                self.hooks = ((now * 4.).sin().abs() * f64::from(HOOK_RANGE)) as f32;
            }
            Some(Think::Bounce) => {
                self.think = None;
                self.hop(facts, MAX_HOP, out);
            }
            Some(Think::CavernBounce) => {
                self.hop(facts, MAX_CAVERN_HOP, out);
                self.schedule(Think::Explode, now + 0.33);
            }
            Some(Think::Explode) => {
                self.think = None;
                out.push(Command::Explode);
            }
        }
    }

    /// Check support and orientation once the body lies still.
    fn settle(&mut self, facts: &Facts, out: &mut Vec<Command>) {
        if facts.carried || self.disarmed || !facts.asleep || self.held {
            return;
        }
        if let Some(rest) = facts.rest {
            if rest.mass.is_some_and(|m| m <= LIGHT_MASS) || rest.breakable {
                let force = Vec3::new(
                    self.random(-1000., 1000.),
                    self.random(-1000., 1000.),
                    2500.,
                );
                self.flip(force, Vec3::new(160., 0., 160.), out);
                return;
            }
            if facts.up.z <= 0.8 {
                self.flip(Vec3::Z * 2500., Vec3::X * 60., out);
                return;
            }
        }
        if let Some((away, strength)) = facts.avoid {
            let away = away.truncate().normalize_or_zero().extend(0.);
            let force = (Vec3::Z * 200. + away * strength) * facts.mass;
            self.flip(force, Vec3::X * 100., out);
            return;
        }
        self.gripping = true;
        if !self.lock_silently {
            out.push(Command::Sound("NPC_CombineMine.CloseHooks"));
        }
        // Only the first time.
        self.lock_silently = false;
        self.hooks = 0.;
        self.flips = 0;
        out.push(Command::Grip);
        self.enter(Phase::Armed, facts.now, out);
    }

    /// SearchThink.
    fn search(&mut self, facts: &Facts, out: &mut Vec<Command>) {
        let now = facts.now;
        if !facts.near_player {
            self.next_think = now + 0.5;
            return;
        }
        self.next_think = now + 0.1;
        let pulled = self.grabbed_at.is_some_and(|at| now - at >= PULL_TIME);
        if self.gripping && pulled {
            out.push(Command::PulledUp);
            self.enter(Phase::Captive, now, out);
            return;
        }
        let close = facts.nearest.filter(|n| n.distance <= WARN_RADIUS);
        let Some(nearest) = close else {
            if self.awake {
                self.wake(false, out);
            }
            return;
        };
        // FindNearestNPC changes the glow when a friend and a foe change places.
        if nearest.friend == self.foe_nearest {
            self.foe_nearest = !nearest.friend;
            self.light = Some(if nearest.friend { GREEN } else { RED });
        }
        if !self.awake {
            self.wake(true, out);
        }
        if nearest.distance <= DETONATE_RADIUS && !nearest.friend {
            self.enter(Phase::Triggered, now, out);
            self.hop_target = Some(nearest.id);
        }
    }

    /// Apply the hop along the mine's own up axis and lead the triggering character.
    fn hop(&mut self, facts: &Facts, limit: f32, out: &mut Vec<Command>) {
        let height = facts
            .headroom
            .map_or(limit, |room| (room.min(limit) - BODY_RADIUS).max(0.1));
        let speed = hop_speed(height, facts.gravity);
        let velocity = self
            .hop_target
            .take()
            .and(facts.hop_velocity)
            .unwrap_or_default();
        let (lead, torque) = if self.cavern {
            let spin = Vec3::new(
                self.random(15., 40.),
                self.random(15., 40.),
                self.random(30., 60.),
            );
            (velocity * (facts.mass * 0.65), spin)
        } else {
            let spin = Vec3::new(self.random(5., 25.), self.random(5., 25.), 0.);
            (velocity * 10., spin)
        };
        out.push(Command::Push {
            force: facts.up * speed * facts.mass + lead,
            torque,
        });
        out.push(Command::Sound("NPC_CombineMine.Hop"));
    }

    /// Whether this contact sets the mine off.
    pub fn touched(&self, touch: Touch, now: f64) -> bool {
        if !self.touchy || self.held {
            return false;
        }
        match touch {
            Touch::Trigger => false,
            Touch::Debris {
                episodic,
                mine_at_rest,
            } => episodic && mine_at_rest,
            Touch::Character => true,
            Touch::Solid => now >= self.ignore_world_until,
        }
    }

    /// OnPhysGunPickup and OnPhysGunDrop.
    pub fn handle(&mut self, hand: Hand, now: f64, out: &mut Vec<Command>) {
        self.handled_at = Some(now);
        match hand {
            Hand::Pickup => self.picked_up(now, out),
            Hand::Punt => {
                self.flips = 0;
                self.held = false;
                if matches!(self.phase, Phase::Triggered | Phase::Armed) {
                    return;
                }
                self.disarmed = false;
                self.placed_by_player = true;
                self.touchy = false;
                self.schedule(Think::Settle, now + 0.1);
                self.ignore_world_until = now + 0.1;
            }
            Hand::Drop | Hand::Launch => {
                self.grabbed_at = None;
                self.held = false;
                if self.phase == Phase::Armed {
                    // It kept its grip and can resume searching.
                    self.wake(false, out);
                } else if hand == Hand::Launch {
                    self.enter(Phase::Launched, now, out);
                } else {
                    self.placed_by_player = true;
                    self.enter(Phase::Deploy, now, out);
                }
            }
        }
    }

    fn picked_up(&mut self, now: f64, out: &mut Vec<Command>) {
        self.flips = 0;
        self.held = true;
        match self.phase {
            Phase::Armed => {
                self.light = Some(YELLOW);
                self.grabbed_at = Some(now);
                out.push(Command::Strain);
                out.push(Command::MoveAway);
            }
            // Pickup alone does not interrupt a triggered mine.
            Phase::Triggered => {}
            _ => {
                self.disarmed = false;
                self.enter(Phase::Deploy, now, out);
            }
        }
    }

    /// Disarm affects armed mines belonging to the Combine.
    pub fn disarm(&mut self, now: f64, out: &mut Vec<Command>) {
        if self.placed_by_player || self.phase != Phase::Armed {
            return;
        }
        self.disarmed = true;
        self.open_hooks(false, out);
        self.release(out);
        self.enter(Phase::Dormant, now, out);
    }
}

/// The takeoff speed needed to reach `height`.
fn hop_speed(height: f32, gravity: f32) -> f32 {
    gravity * (height / (0.5 * gravity)).sqrt()
}

#[cfg(test)]
mod tests;
