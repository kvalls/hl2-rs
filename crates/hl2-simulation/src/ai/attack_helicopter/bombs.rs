//! When the chopper drops its bombs (CNPC_AttackHelicopter's DropBombs and its DropBomb inputs):
//! ahead of a vehicle it leads, on a map's order, or in rows while it bullrushes. The bombs
//! themselves are `projectiles::chopper_bomb`.

use super::super::track_pather::View;
use super::gun::State;
use super::{Around, Attack, Command, Helicopter, Message};
use glam::Vec3;
use serde::Serialize;

/// CHOPPER_BOMB_DROP_COUNT before a longer pause.
const ROW: i32 = 6;
/// CHOPPER_SLOW_BOMB_SPEED: any bomb on somebody slower is fair.
const SLOW: f32 = 250.;
/// MIN_BOMB_DISTANCE_SQR: a faster player gets none that would land this near him.
const FAIR_DISTANCE: f32 = 600.;
/// BOMB_GRACE_PERIOD and BOMB_MIN_SPEED: a vehicle just stopped is let go for a moment.
const GRACE: f64 = 1.5;
const MOVING: f32 = 150.;
/// MAX_BULLRUSH_BOMB_DISTANCE_SQR.
const RUSH_REACH: f32 = 3072.;
/// sv_gravity, which its bombs fall by.
const GRAVITY: f32 = 600.;

#[derive(Clone, Debug, Serialize)]
pub struct Bombs {
    /// StartCarpetBombing.
    pub carpet: bool,
    /// DisableBombing.
    pub suppressed: bool,
    /// StartBombExplodeOnContact.
    pub contact: bool,
    left: i32,
    /// No bomb on an input before this (DropBombDelay, and two triggers in one frame).
    input_after: f64,
    last_fast: f64,
    row_next: f64,
    row_single: bool,
}

impl Default for Bombs {
    fn default() -> Self {
        Self {
            carpet: false,
            suppressed: false,
            contact: false,
            left: ROW,
            input_after: 0.,
            last_fast: 0.,
            row_next: 0.,
            row_single: false,
        }
    }
}

/// How long a fall takes.
fn fall_time(height: f32) -> f32 {
    (2. * height.max(0.) / GRAVITY).sqrt()
}

impl Helicopter {
    /// The inputs about its bombs; false for another.
    pub(super) fn bomb_input(
        &mut self,
        view: &View,
        message: &Message,
        around: &Around,
        out: &mut Vec<Command>,
    ) -> bool {
        let now = view.now;
        let drops = match message.input {
            "startcarpetbombing" => return set(&mut self.bombs.carpet, true),
            "stopcarpetbombing" => return set(&mut self.bombs.carpet, false),
            "enablebombing" => return set(&mut self.bombs.suppressed, false),
            "disablebombing" => return set(&mut self.bombs.suppressed, true),
            "startbombexplodeoncontact" => return set(&mut self.bombs.contact, true),
            "stopbombexplodeoncontact" => return set(&mut self.bombs.contact, false),
            "dropbombdelay" => {
                let delay = message.parameter.trim().parse().unwrap_or(0.);
                self.bombs.input_after = now + delay;
                if self.drops_bombs(view, around) {
                    self.next_attack = self.bombs.input_after;
                }
                return true;
            }
            "dropbomb" | "dropbombstraightdown" | "dropbombattarget" | "dropbombattargetalways" => {
                self.bombs.input_after <= now
            }
            _ => return false,
        };
        if !drops {
            return true;
        }
        self.bombs.input_after = now + 0.01;
        let bomb = around.mounts.bomb;
        let mut pause = (0.8, 0.3);
        match message.input {
            "dropbomb" => self.create_bomb(around, true, None, out),
            "dropbombstraightdown" => out.push(self.bomb(Vec3::ZERO, false)),
            _ => {
                let Some(target) = message.named.filter(|t| t.z < bomb.z) else {
                    return true;
                };
                let velocity = (target - bomb) / fall_time(bomb.z - target.z);
                let velocity = velocity.with_z(0.);
                let always = message.input == "dropbombattargetalways";
                if !always && !self.is_fair(around, velocity) {
                    return true;
                }
                out.push(self.bomb(velocity, false));
                pause = (1.6, 0.1);
            }
        }
        // In the middle of a row of its own, it waits before the next.
        if self.drops_bombs(view, around) {
            self.next_attack = now + f64::from(pause.0 + pause.1 * self.roll());
        }
        true
    }

    /// ShouldDropBombs.
    pub(super) fn drops_bombs(&mut self, view: &View, around: &Around) -> bool {
        if self.bombs.carpet {
            return true;
        }
        if self.attack == Attack::Bullrush {
            return self.rush_drops_bombs(view.now, around);
        }
        let leads = matches!(self.attack, Attack::Bomb | Attack::AlwaysLead);
        let enemy = around.enemy.filter(|e| e.vehicle.is_some());
        let Some(enemy) = enemy.filter(|_| leads && self.pather.is_leading()) else {
            return false;
        };
        if self.gun.state != State::Idle {
            return false;
        }
        if enemy.velocity.length() >= MOVING {
            self.bombs.last_fast = view.now;
        } else if view.now - self.bombs.last_fast < GRACE {
            return false;
        }
        let along = self.pather.enemy_speeds(enemy.velocity).0;
        if self.attack == Attack::Bomb {
            return along > -MOVING;
        }
        if along.abs() < 50. {
            return false;
        }
        let ahead = self.pather.lead_distance - self.pather.distance_to_desired(view);
        if along < 0. {
            ahead < 300.
        } else {
            ahead > -300.
        }
    }

    /// DropBombs: a bomb every 0.8 to 1.1 seconds, and a longer pause after six.
    pub(super) fn drop_bombs(&mut self, view: &View, around: &Around, out: &mut Vec<Command>) {
        let now = view.now;
        if self.next_attack > now {
            return;
        }
        let rushing = self.attack == Attack::Bullrush;
        if let Some(enemy) = around.enemy {
            let flat = |a: Vec3, b: Vec3| (a - b).truncate().length();
            if rushing {
                if flat(enemy.center, self.body.origin) > RUSH_REACH {
                    return;
                }
            } else if enemy.player && enemy.velocity.length() > SLOW {
                // Not from behind him, unless he is slow.
                let point = self.pather.closest_point(view).1;
                let lead = (self.pather.lead_distance * 0.75).abs();
                if flat(point, self.pather.desired) > lead {
                    return;
                }
            }
        }
        self.create_bomb(around, true, None, out);
        self.next_attack = now + 0.8 + 0.3 * f64::from(self.roll());
        if !rushing {
            self.bombs.left -= 1;
            if self.bombs.left <= 0 {
                self.bombs.left = ROW;
                self.next_attack += 1.5 + 1.5 * f64::from(self.roll());
            }
        }
    }

    /// BullrushBombs: one straight down, then a pair to the sides, five times a second.
    pub(super) fn row_of_bombs(&mut self, now: f64, around: &Around, out: &mut Vec<Command>) {
        if now < self.bombs.row_next {
            return;
        }
        if self.bombs.row_single {
            self.create_bomb(around, false, None, out);
        } else {
            let (velocity, right) = self.falling_velocity();
            let side = right * (300. + 200. * self.roll());
            self.create_bomb(around, false, Some(velocity + side), out);
            self.create_bomb(around, false, Some(velocity - side), out);
        }
        self.bombs.row_single = !self.bombs.row_single;
        self.bombs.row_next = now + 0.2;
    }

    pub(super) fn start_row(&mut self, now: f64) {
        self.bombs.row_next = now;
    }

    /// Its own velocity without a climb, and the direction to its right.
    fn falling_velocity(&self) -> (Vec3, Vec3) {
        let velocity = self.body.velocity;
        let right = velocity.cross(Vec3::Z).normalize_or_zero();
        (velocity.with_z(velocity.z.min(0.)), right)
    }

    fn bomb(&self, velocity: Vec3, mega: bool) -> Command {
        Command::Bomb {
            velocity,
            mega,
            contact: self.bombs.contact,
        }
    }

    /// CreateBomb: none while suppressed, from inside a npc_heli_nobomb or where it is not fair.
    fn create_bomb(
        &mut self,
        around: &Around,
        fair: bool,
        velocity: Option<Vec3>,
        out: &mut Vec<Command>,
    ) {
        if self.bombs.suppressed || !(around.can_bomb)(around.mounts.bomb) {
            return;
        }
        let mega = velocity.is_some() || !fair;
        let velocity = velocity.unwrap_or_else(|| {
            let (velocity, right) = self.falling_velocity();
            let side = if self.roll() < 0.5 { 1. } else { -1. };
            velocity + right * side * (10. + 20. * self.roll())
        });
        if fair && !self.is_fair(around, velocity) {
            return;
        }
        out.push(Command::Sound(super::DROP_MINE));
        out.push(Command::DropGesture);
        out.push(self.bomb(velocity, mega));
    }

    /// IsBombDropFair: a fast player is not bombed where he will be when the bomb lands.
    fn is_fair(&self, around: &Around, velocity: Vec3) -> bool {
        if self.attack == Attack::Bullrush && self.rush.shoots_idle_player() {
            return true;
        }
        let Some(enemy) = around.enemy else {
            return false;
        };
        if enemy.velocity.length() < SLOW || !enemy.player {
            return true;
        }
        let from = around.mounts.bomb;
        let time = fall_time(from.z - enemy.center.z);
        let his = enemy.center + enemy.velocity * time;
        let lands = from + velocity * time;
        // The SDK clamps his squared speed to 200..500, so all of it always counts.
        (lands - his).truncate().length() >= FAIR_DISTANCE
    }
}

fn set(flag: &mut bool, to: bool) -> bool {
    *flag = to;
    true
}
