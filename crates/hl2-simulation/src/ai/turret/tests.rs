use super::{
    damage_scale, Activator, Collision, Command, Facts, Mode, Pose, Shot, Target, Turret, ACTIVATE,
    ALARM_PING, ALERT, CEILING, DRY_FIRE, FLOOR, PING, SOUNDS, TICK,
};
use crate::ai::relationships::Class;
use glam::{Mat4, Quat, Vec3};

/// A turret at the origin. Its mock attachments stay put unless a test moves them.
struct Bench {
    turret: Turret,
    now: f64,
    body: Quat,
    target: Option<Target>,
    muzzle: Quat,
    played: f64,
    at_rest: bool,
    carried: bool,
    log: Vec<(f64, Command)>,
}

fn entity(class: &str, pairs: &[(&str, &str)]) -> modkit_core::Entity {
    let mut properties = vec![("classname".to_string(), class.to_string())];
    properties.extend(pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())));
    modkit_core::Entity { properties }
}

impl Bench {
    fn new(class: &str, flags: &str) -> Self {
        Self::spawn(&entity(class, &[("spawnflags", flags)]), Quat::IDENTITY)
    }
    fn spawn(e: &modkit_core::Entity, body: Quat) -> Self {
        let turret = Turret::for_entity(e, Mat4::from_quat(body), 0., &mut || 0.5).unwrap();
        Self {
            turret,
            now: 0.,
            body,
            target: None,
            muzzle: Quat::IDENTITY,
            played: 0.,
            at_rest: true,
            carried: false,
            log: Vec::new(),
        }
    }
    fn switch(&mut self, on: Option<bool>) {
        self.turret.switch(on, Mat4::from_quat(self.body), self.now);
    }
    fn enemy(&mut self, class: Class, at: Vec3) {
        self.target = Some(Target {
            entity: 7,
            class,
            body: at,
            center: at,
            origin: at,
            in_view: true,
            visible: true,
        });
    }
    /// Its animations last 0.3 s.
    fn run(&mut self, seconds: f64) {
        let end = self.now + seconds;
        while self.now < end {
            self.now += TICK;
            if !self.turret.due(self.now) {
                continue;
            }
            let eye = self.body * Vec3::new(0., 0., 58.);
            if let Some(t) = self.target.filter(|t| t.in_view && t.visible) {
                self.turret
                    .memories
                    .update(Some(t.entity), t.origin, 0., true, self.now);
            }
            let facts = Facts {
                now: self.now,
                body: Mat4::from_quat(self.body),
                muzzle: Mat4::from_rotation_translation(self.body * self.muzzle, eye),
                eye,
                target: self.target,
                finished: self.now - self.played > 0.3,
                carried: self.carried,
                at_rest: self.at_rest,
            };
            let mut out = Vec::new();
            self.turret.think(&facts, &mut || 0.5, &mut out);
            if out.iter().any(|c| matches!(c, Command::Play(_))) {
                self.played = self.now;
            }
            self.log.extend(out.into_iter().map(|c| (self.now, c)));
        }
    }
    fn times(&self, wanted: impl Fn(&Command) -> bool) -> Vec<f64> {
        let found = self.log.iter().filter(|(_, c)| wanted(c));
        found.map(|(at, _)| *at).collect()
    }
    fn fired(&self, output: &str) -> usize {
        self.times(|c| matches!(c, Command::Fire(name, _) if *name == output))
            .len()
    }
    fn shots(&self) -> Vec<Shot> {
        let shot = |(_, c): &(f64, Command)| match c {
            Command::Shoot(shot) => Some(*shot),
            _ => None,
        };
        self.log.iter().filter_map(shot).collect()
    }
}

#[test]
fn a_floor_turret_opens_fires_every_seventh_tick_and_closes() {
    let mut b = Bench::new(FLOOR, "0");
    b.run(1.);
    assert_eq!(
        (b.turret.mode, b.turret.pose),
        (Mode::Watching, Pose::Closed)
    );
    b.enemy(Class::Player, Vec3::new(400., 0., 58.));
    b.run(3.);
    assert_eq!((b.turret.mode, b.fired("OnDeploy")), (Mode::Active, 1));
    let shots = b.times(|c| matches!(c, Command::Shoot(_)));
    // The player's half second of grace after it found him, then a bullet each 0.105 s.
    let found = b.times(|c| *c == Command::Sound(ACTIVATE[0], None))[0];
    assert!(shots[0] >= found + 0.5, "{found} {shots:?}");
    assert!(shots.windows(2).all(|w| (w[1] - w[0] - 0.105).abs() < 1e-6));
    b.target = None;
    b.run(4.);
    assert_eq!(b.fired("OnRetire"), 0);
    assert_eq!(b.turret.mode, Mode::Searching);
    b.run(3.);
    assert_eq!((b.fired("OnRetire"), b.turret.mode), (1, Mode::Watching));
    assert_eq!(b.turret.pose, Pose::Closed);
}

#[test]
fn it_pings_and_requests_a_turn_then_waits_for_the_muzzle_to_line_up() {
    let mut b = Bench::new(FLOOR, "0");
    b.switch(Some(true));
    b.run(4.);
    let pings = b.times(|c| *c == Command::Sound(PING[0], None));
    assert!(pings.len() >= 3, "{pings:?}");
    assert!(pings.windows(2).all(|w| (w[1] - w[0] - 1.).abs() < 0.06));
    b.enemy(Class::Combine, Vec3::new(200., 200., 58.));
    b.run(1.);
    assert!(b.shots().is_empty());
    assert!(b.log.iter().any(|(_, c)| matches!(c, Command::Face { goal: (_, yaw), step } if (*yaw - 45.).abs() < 0.001 && *step == 18.)));
    b.muzzle = Quat::from_rotation_z(45f32.to_radians());
    b.run(0.3);
    // Better against the Combine than on average.
    let shot = *b.shots().last().unwrap();
    let cone = crate::npc_weapons::vector_cone(10.);
    assert!((shot.spread - cone * 1.25).abs() < 1e-6);
    assert!(shot.direction.dot(Vec3::new(1., 1., 0.).normalize()) > 0.999);
}

#[test]
fn a_tipped_floor_turret_thrashes_dies_and_comes_back_when_it_stands() {
    let mut b = Bench::new(FLOOR, "0");
    b.run(1.);
    b.body = Quat::from_rotation_x(90f32.to_radians());
    b.run(1.);
    assert_eq!((b.turret.mode, b.turret.alive), (Mode::Tipped, false));
    assert!(!b.turret.counts(Class::Player, Mat4::from_quat(b.body)));
    assert!(b.shots().len() > 5, "it fires wildly");
    b.run(5.);
    assert_eq!((b.turret.mode, b.fired("OnTipped")), (Mode::Down, 1));
    assert!(b
        .log
        .iter()
        .any(|(_, c)| *c == Command::Collision(Collision::DebrisTrigger)));
    let before = b.shots().len();
    b.run(3.);
    assert_eq!(b.shots().len(), before);
    b.body = Quat::IDENTITY;
    b.run(2.);
    assert!(b.turret.alive && b.turret.counts(Class::Player, Mat4::from_quat(b.body)));
    assert_eq!(b.fired("OnDeploy"), 1);
}

#[test]
fn a_carried_turret_may_lie_on_its_side() {
    let mut b = Bench::new(FLOOR, "0");
    b.carried = true;
    b.body = Quat::from_rotation_x(90f32.to_radians());
    b.run(2.);
    assert_eq!((b.turret.mode, b.turret.alive), (Mode::Watching, true));
}

#[test]
fn one_that_starts_inactive_waits_for_its_input() {
    let mut b = Bench::new(FLOOR, "192");
    b.enemy(Class::Combine, Vec3::new(300., 0., 58.));
    b.run(2.);
    assert_eq!((b.turret.mode, b.log.len()), (Mode::Off, 0));
    assert!(b.turret.enemy.is_none());
    b.switch(Some(true));
    b.run(2.);
    assert_eq!(b.turret.mode, Mode::Active);
    // SF_FLOOR_TURRET_FASTRETIRE: two seconds after it lost somebody who left its view.
    b.target.as_mut().unwrap().in_view = false;
    b.run(0.2);
    b.target = None;
    b.run(3.);
    assert_eq!(b.fired("OnRetire"), 1);
    b.switch(None);
    b.run(2.);
    assert_eq!((b.turret.enabled, b.turret.mode), (false, Mode::Off));
}

#[test]
fn without_ammo_it_clicks_and_does_not_shoot() {
    let mut b = Bench::new(FLOOR, "256");
    b.enemy(Class::Player, Vec3::new(300., 0., 58.));
    b.run(4.);
    assert!(b.shots().is_empty());
    assert!(b
        .log
        .iter()
        .any(|(_, c)| *c == Command::Sound(DRY_FIRE, None)));
    b.turret.set_ammo(true);
    b.run(3.);
    assert!(!b.shots().is_empty());
}

#[test]
fn self_destruct_beeps_faster_and_breaks_after_four_seconds() {
    let mut b = Bench::new(FLOOR, "0");
    b.run(1.);
    b.turret.self_destruct(b.now);
    b.switch(Some(false));
    b.switch(Some(true));
    assert_eq!(b.turret.mode, Mode::SelfDestructing);
    b.run(5.);
    let beeps = b.times(|c| matches!(c, Command::Sound(name, _) if *name == ALARM_PING));
    let gaps: Vec<f64> = beeps.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(gaps.first() > gaps.last(), "{gaps:?}");
    let pairs = b
        .log
        .windows(2)
        .filter_map(|pair| {
            let (_, Command::Sound(ALARM_PING, Some(pitch))) = pair[1] else {
                return None;
            };
            assert_eq!(pair[0], (pair[1].0, Command::StopSound(ALARM_PING)));
            Some(pitch)
        })
        .collect::<Vec<_>>();
    assert_eq!(pairs.len(), beeps.len());
    assert!(pairs.windows(2).all(|p| p[0] < p[1]));
    let broke = b.times(|c| *c == Command::Break);
    assert_eq!(broke.len(), 1);
    assert!((broke[0] - 1. - 4.1).abs() < 0.1, "{broke:?}");
}

#[test]
fn a_ceiling_turret_that_never_retires_keeps_searching_and_dies_smoking() {
    let mut b = Bench::new(CEILING, "192");
    b.run(1.);
    assert_eq!(b.turret.mode, Mode::Off);
    b.switch(Some(true));
    b.run(20.);
    assert_eq!((b.turret.mode, b.fired("OnRetire")), (Mode::Searching, 0));
    let boom = b.turret.die(b.now);
    assert_eq!(
        boom,
        [
            Command::Explode,
            Command::StopSound(ALERT[1]),
            Command::Fire("OnDamaged", Activator::Inflictor)
        ]
    );
    assert!(b.turret.die(b.now).is_empty());
    b.run(3.);
    assert_eq!((b.turret.mode, b.turret.pose), (Mode::Gone, Pose::Closing));
    assert!(b.log.iter().any(|(_, c)| *c == Command::Smoke));
}

#[test]
fn a_floor_turret_hits_antlions_and_the_combine_twice_as_hard() {
    assert_eq!(damage_scale(FLOOR, Class::Antlion), 2.);
    assert_eq!(damage_scale(FLOOR, Class::Combine), 2.);
    assert_eq!(damage_scale(FLOOR, Class::Player), 1.);
    assert_eq!(damage_scale(CEILING, Class::Combine), 1.);
}

#[test]
fn spawned_on_its_side_a_floor_turret_never_opens_or_thrashes() {
    let sideways = Quat::from_rotation_x(90f32.to_radians());
    let mut b = Bench::spawn(&entity(FLOOR, &[]), sideways);
    b.enemy(Class::Player, Vec3::X * 100.);
    b.switch(None);
    assert!(b.turret.enabled);
    assert_eq!(b.turret.mode, Mode::Off);
    assert!(!b.turret.counts(Class::Player, Mat4::from_quat(sideways)));
    b.run(0.17);
    assert!(b.log.is_empty());
    b.run(1.);
    assert_eq!(b.fired("OnTipped"), 1);
    assert_eq!(b.log[1].1, Command::Collision(Collision::Debris));
    assert!(b.shots().is_empty() && !b.turret.due(500.));
}

#[test]
fn spawn_staggers_the_first_think_even_when_created_mid_level() {
    for (class, flags) in [(FLOOR, "0"), (CEILING, "32")] {
        let e = entity(class, &[("spawnflags", flags)]);
        for (roll, ticks) in [(0., 7.), (0.5, 13.), (1., 20.)] {
            let t = Turret::for_entity(&e, Mat4::IDENTITY, 42., &mut || roll).unwrap();
            assert_eq!(t.mode, Mode::Watching);
            assert!(!t.due(42. + (ticks - 1.) * TICK));
            assert!(t.due(42. + ticks * TICK));
        }
    }
}

#[test]
fn the_ceiling_turret_uses_different_sounds_for_acquisition_and_dry_fire() {
    let mut b = Bench::new(CEILING, "288");
    b.enemy(Class::Player, Vec3::new(400., 0., 58.));
    b.run(3.);
    let sounds = b
        .log
        .iter()
        .filter_map(|(_, command)| match command {
            Command::Sound(name, _) => Some(*name),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(sounds.iter().all(|sound| SOUNDS.contains(sound)));
    assert_eq!(
        sounds
            .iter()
            .filter(|sound| **sound == "NPC_CeilingTurret.Active")
            .count(),
        1
    );
    assert!(sounds
        .windows(2)
        .any(|p| p == [DRY_FIRE, "NPC_CeilingTurret.Activate"]));
    assert!(b.shots().is_empty());
    assert!(b
        .log
        .iter()
        .any(|(_, c)| matches!(c, Command::Face { step, .. } if *step == 36.)));
    b.turret.set_ammo(true);
    b.turret.self_destruct(b.now);
    assert!(!b.turret.has_ammo());
    assert_eq!(b.turret.mode, Mode::Active);
}

#[test]
fn floor_without_ammo_is_ignored_by_vital_allies() {
    let mut b = Bench::new(FLOOR, "256");
    let vital = Class::PlayerAllyVital;
    assert!(!b.turret.counts(vital, Mat4::IDENTITY));
    assert!(b.turret.counts(Class::Combine, Mat4::IDENTITY));
    b.turret.set_ammo(true);
    assert!(b.turret.counts(vital, Mat4::IDENTITY));
}

#[test]
fn ceiling_damage_is_scaled_before_its_minimum_is_checked() {
    let e = entity(CEILING, &[("minhealthdmg", "4")]);
    let mut b = Bench::spawn(&e, Quat::IDENTITY);
    assert_eq!(b.turret.ceiling_damage(39.), 0.);
    assert_eq!(b.turret.ceiling_damage(40.), 4.);
    b.switch(Some(true));
    b.run(1.);
    assert_eq!(b.turret.ceiling_damage(4.), 4.);
    assert_eq!(b.turret.ceiling_damage(3.), 0.);
    assert!(!b.turret.die(b.now).is_empty());
    assert_eq!(b.turret.ceiling_damage(999.), 0.);
}

#[test]
fn retiring_waits_for_the_motor_before_closing() {
    let mut b = Bench::new(FLOOR, "0");
    b.switch(Some(true));
    b.run(1.);
    b.at_rest = false;
    b.switch(Some(false));
    b.run(1.);
    assert_eq!((b.turret.mode, b.fired("OnRetire")), (Mode::Retiring, 0));
    assert!(b
        .log
        .iter()
        .any(|(_, c)| matches!(c, Command::Face { goal, .. } if *goal == (0., 0.))));
    b.at_rest = true;
    b.run(1.);
    assert_eq!((b.turret.mode, b.fired("OnRetire")), (Mode::Off, 1));
}

#[test]
fn losing_sight_forgets_only_the_current_enemy_then_starts_suppression() {
    let mut b = Bench::new(FLOOR, "0");
    b.enemy(Class::Combine, Vec3::new(300., 0., 58.));
    b.run(2.);
    assert_eq!(b.turret.mode, Mode::Active);
    b.turret
        .memories
        .update(Some(8), Vec3::ZERO, 0., true, b.now);
    b.target.as_mut().unwrap().visible = false;
    b.run(7. * TICK);
    assert_eq!(b.turret.mode, Mode::Suppressing);
    assert!(b.turret.memories.find(Some(7)).is_none());
    assert!(b.turret.memories.find(Some(8)).is_some());
}

#[test]
fn short_range_relaxes_pitch_but_still_checks_horizontal_alignment() {
    let mut b = Bench::new(FLOOR, "0");
    b.enemy(Class::Combine, Vec3::new(30., 20., 78.));
    b.run(2.);
    assert!(b.shots().is_empty());
    // Inside the vertical allowance, this is a strict shot along the gun.
    b.enemy(Class::Combine, Vec3::new(30., 0., 78.));
    b.run(0.3);
    assert_eq!(b.shots()[0].direction, Vec3::X);
    let shots = b.shots().len();
    b.enemy(Class::Combine, Vec3::new(90., 0., 118.));
    b.run(0.3);
    assert_eq!(b.shots().len(), shots);
}

#[test]
fn both_eyes_change_from_dormant_green_to_red_and_fade_out_after_disable() {
    for class in [FLOOR, CEILING] {
        let mut b = Bench::new(class, "32");
        let eye = b.turret.eye(b.now).unwrap();
        assert_eq!((eye.color, eye.scale), ([0, 64, 0], 0.1));
        b.switch(Some(true));
        b.run(0.25);
        let eye = b.turret.eye(b.now).unwrap();
        assert_eq!(eye.color, [164, 0, 0]);
        assert!((eye.scale - 0.4).abs() < 1e-6);
        b.switch(Some(false));
        b.run(2.);
        assert!(b.turret.eye(b.now).is_none());
    }
}
