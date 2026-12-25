//! StartBullrushBehavior, the last fight of the canals (CNPC_AttackHelicopter::UpdateBullrushState):
//! it takes distance, comes at its enemy shooting, bombs him past his place and turns around. A
//! player who stands still is shot at from above, and after each quarter of its health it drops
//! rows of bombs on its way.

use super::super::track_pather::{Pause, View};
use super::gun::State;
use super::{ramp, Around, Command, Helicopter};
use serde::Serialize;

/// CHOPPER_BULLRUSH_MODE_DISTANCE.
const DISTANCE: f32 = 5000.;
/// CHOPPER_BULLRUSH_SHOOTING_VERTICAL_OFFSET: over the path while it shoots.
const HEIGHT: f32 = 650.;
/// It comes down over this much way.
const DROP_DOWN: f32 = 2000.;
/// CHOPPER_BULLRUSH_ENEMY_BOMB_TIME and BULLRUSH_BOMB_MAX_DISTANCE.
const BOMB_TIME: f64 = 10.;
const BOMB_REACH: f32 = 3500.;
/// CHOPPER_BULLRUSH_ENEMY_BOMB_SPEED.
pub(super) const BOMB_SPEED: f32 = 850.;
/// g_helicopter_bullrush_mega_bomb_health.
const MEGA_BOMB_HEALTH: f32 = 0.25;
/// BULLRUSH_IDLE_PLAYER_FIRE_TIME: it hovers over an idle player this long before it shoots.
const IDLE_WAIT: f64 = 6.;
/// CHOPPER_BULLRUSH_SLOW_SHOOT_SPEED: an idle player; once shot at, he must be faster than this.
const IDLE_SPEED: f32 = 250.;
const IDLE_SPEED_SHOOTING: f32 = 450.;
/// HELICOPTER_MIN_IDLE_BOMBING_DIST and _SPEED: over him and settled, it bombs him instead.
const IDLE_BOMB_REACH: f32 = 350.;
const IDLE_BOMB_SPEED: f32 = 350.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
enum Mode {
    Wait,
    GetDistance,
    BombPast,
    ShootGun,
    MegaBomb,
    ShootIdle,
}

#[derive(Clone, Debug, Serialize)]
pub struct Rush {
    mode: Mode,
    since: f64,
    /// It rushes the way the path goes.
    ahead: bool,
    /// m_flBullrushAdditionalHeight.
    pub(super) height: f32,
    /// The health at which it next drops its rows; None until it is known.
    mega_bomb_below: Option<f32>,
}

impl Default for Rush {
    fn default() -> Self {
        Self {
            mode: Mode::Wait,
            since: 0.,
            ahead: false,
            height: 0.,
            mega_bomb_below: None,
        }
    }
}

impl Rush {
    pub(super) fn shoots_idle_player(&self) -> bool {
        self.mode == Mode::ShootIdle
    }
    pub(super) fn shoots_running(&self) -> bool {
        self.mode == Mode::ShootGun
    }
    pub(super) fn shoots(&self) -> bool {
        self.shoots_idle_player() || self.shoots_running()
    }
    pub(super) fn bombs_past(&self) -> bool {
        self.mode == Mode::BombPast
    }
    pub(super) fn start(&mut self, now: f64) {
        self.enter(Mode::Wait, now);
    }
    fn enter(&mut self, mode: Mode, now: f64) {
        (self.mode, self.since) = (mode, now);
    }
    /// ComputeBullrushLeadingDistance.
    pub(super) fn lead(&self) -> f32 {
        let far = match self.mode {
            Mode::Wait | Mode::ShootIdle => 0.,
            Mode::GetDistance => -DISTANCE,
            Mode::BombPast => 7000.,
            Mode::MegaBomb => DISTANCE,
            Mode::ShootGun => 1000.,
        };
        if self.ahead {
            far
        } else {
            -far
        }
    }
    /// The health under which it calls for its rows of bombs.
    pub(super) fn mega_bomb_health(&self, max: f32) -> f32 {
        self.mega_bomb_below
            .unwrap_or(max * (1. - MEGA_BOMB_HEALTH))
    }
}

impl Helicopter {
    /// SwitchToBullrushIdle and ShutdownGunDuringBullrush.
    fn still_gun(&mut self, now: f64, out: &mut Vec<Command>) {
        self.next_attack = now;
        self.gun.state = State::Idle;
        self.gun.bursts = 0;
        self.pather.pause = Pause::None;
        self.gun_loop(false, out);
    }

    /// UpdateBullrushState, before a think's flight.
    pub(super) fn update_rush(&mut self, view: &View, around: &Around, out: &mut Vec<Command>) {
        let now = view.now;
        let hunts = around.enemy.is_some() && !self.pather.forced;
        if !hunts && self.rush.mode != Mode::Wait {
            self.still_gun(now, out);
            self.rush.start(now);
        }
        // How far along the path its enemy is, as it rushes.
        let off = self.pather.distance_to_enemy(view);
        let sign = if self.rush.ahead { 1. } else { -1. };
        let ahead = off * sign;
        self.rush.height = HEIGHT;
        match self.rush.mode {
            Mode::Wait if !hunts => self.rush.since = now,
            Mode::Wait => {
                if now - self.rush.since > 0.3 {
                    let way = self.pather.direction(view.paths).truncate();
                    let forward = self.body.velocity.truncate().dot(way) >= 0.;
                    let before = if forward { off } else { -off };
                    let shoots = before > 1000.;
                    self.rush.ahead = forward == shoots;
                    let mode = if shoots {
                        Mode::ShootGun
                    } else {
                        Mode::GetDistance
                    };
                    self.rush.enter(mode, now);
                }
            }
            Mode::GetDistance if ahead >= DISTANCE - 1000. => {
                let (health, max) = around.health;
                let below = self.rush.mega_bomb_health(max);
                if health <= below {
                    self.rush.mega_bomb_below = Some(below - max * MEGA_BOMB_HEALTH);
                    self.start_row(now);
                    self.rush.enter(Mode::MegaBomb, now);
                    out.push(Command::Sound(super::MEGABOMB_ALERT));
                } else {
                    self.rush.enter(Mode::ShootGun, now);
                }
            }
            Mode::MegaBomb if ahead <= -(DISTANCE - 1000.) => {
                self.rush.ahead = !self.rush.ahead;
                self.rush.enter(Mode::GetDistance, now);
            }
            Mode::GetDistance | Mode::MegaBomb => {}
            Mode::ShootGun => {
                self.rush.height = HEIGHT * ramp(ahead, 0., DROP_DOWN);
                if ahead <= 0. {
                    if self.player_idles(around) {
                        self.rush.enter(Mode::ShootIdle, now);
                    } else {
                        self.still_gun(now, out);
                        self.rush.enter(Mode::BombPast, now);
                    }
                }
            }
            Mode::ShootIdle => {
                let since = now - self.rush.since;
                let settled = self.over_player(around) && since >= IDLE_WAIT;
                if settled && self.gun.state != State::Idle {
                    self.still_gun(now, out);
                }
                self.gun.circle = 256. - 192. * ramp((since - IDLE_WAIT) as f32, 0., 5.);
                if !self.player_idles(around) {
                    self.still_gun(now, out);
                    self.rush.enter(Mode::BombPast, now);
                }
            }
            Mode::BombPast => {
                self.rush.height = 0.;
                if now - self.rush.since >= BOMB_TIME || off > BOMB_REACH {
                    self.rush.ahead = !self.rush.ahead;
                    self.rush.enter(Mode::GetDistance, now);
                }
            }
        }
    }

    /// ShouldShootIdlePlayerInBullrush.
    fn player_idles(&self, around: &Around) -> bool {
        let limit = if self.rush.shoots_idle_player() {
            IDLE_SPEED_SHOOTING
        } else {
            IDLE_SPEED
        };
        (around.enemy).is_some_and(|e| e.velocity.length() <= limit)
    }

    /// ShouldBombIdlePlayer.
    fn over_player(&self, around: &Around) -> bool {
        let settled = self.body.velocity.length() <= IDLE_BOMB_SPEED;
        let near =
            |center: glam::Vec3| (center - self.body.origin).truncate().length() < IDLE_BOMB_REACH;
        settled && around.enemy.is_some_and(|e| near(e.center))
    }

    pub(super) fn rush_drops_bombs(&self, now: f64, around: &Around) -> bool {
        match self.rush.mode {
            Mode::ShootIdle if now - self.rush.since >= IDLE_WAIT => self.over_player(around),
            Mode::BombPast => true,
            _ => false,
        }
    }

    /// What of FireGun is the rush's own; true when the gun may work.
    pub(super) fn rush_shoots(
        &mut self,
        now: f64,
        around: &Around,
        out: &mut Vec<Command>,
    ) -> bool {
        match self.rush.mode {
            Mode::MegaBomb => self.row_of_bombs(now, around, out),
            Mode::ShootGun => return true,
            Mode::ShootIdle if now - self.rush.since >= IDLE_WAIT => return true,
            Mode::ShootIdle if self.gun.state != State::Idle => self.still_gun(now, out),
            _ => {}
        }
        false
    }
}
