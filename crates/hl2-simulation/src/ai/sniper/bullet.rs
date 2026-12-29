//! A sniper bullet traces the distance flown since the last think and can pass through
//! thin walls (Source SDK proto_sniper.cpp, CSniperBullet).
use super::{HALF_TICK, TICK};
use glam::Vec3;
use serde::Serialize;

/// `bulletspeed`, and what SF_SNIPER_FAST makes of it (GetBulletSpeed).
pub const SPEED: f32 = 6000.;
pub const FAST_SHARE: f32 = 2.5;
/// BulletThink's SetNextThink(0.05), in ticks of 0.015 s.
const THINK: f64 = 3. * TICK;
/// The final hit ends the flight regardless of what it struck.
const MOST_HITS: u32 = 3;
/// The bullet can search at most 12 units for a way out of a surface.
const STEP: f32 = 2.;
const STEPS: u32 = 6;

/// What a slice of its flight struck.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Struck {
    pub distance: f32,
    /// The bullet stops at a damageable surface.
    pub hurts: bool,
}

/// The world along its way.
pub trait Course {
    /// MASK_SHOT from `from` along `direction` for `reach` units.
    fn strike(&self, from: Vec3, direction: Vec3, reach: f32) -> Option<Struck>;
    /// Whether the position is inside something solid.
    fn solid(&self, at: Vec3) -> bool;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// FireBullets with one bullet, which does the damage and leaves the mark.
    Shot { from: Vec3, direction: Vec3 },
    /// UTIL_Tracer from where it left a wall.
    Tracer { from: Vec3, direction: Vec3 },
    /// NPC_Sniper.SonicBoom, half way to where it lands.
    Boom(Vec3),
    /// A direct shot stuck in a wall.
    Missed,
}

#[derive(Clone, Debug, Serialize)]
pub struct Bullet {
    pub owner: usize,
    pub at: Vec3,
    pub direction: Vec3,
    pub speed: f32,
    /// Fired directly at the enemy.
    pub direct: bool,
    hits: u32,
    last_think: f64,
    next_think: f64,
    boom_at: f64,
}

impl Bullet {
    /// `lands` is the distance to the initial trace hit.
    pub fn new(
        owner: usize,
        (from, toward): (Vec3, Vec3),
        speed: f32,
        direct: bool,
        (lands, now): (f32, f64),
    ) -> Self {
        Self {
            owner,
            at: from,
            direction: (toward - from).normalize_or(Vec3::X),
            speed,
            direct,
            hits: 0,
            last_think: now,
            next_think: now + TICK,
            boom_at: now + f64::from(lands / speed) * 0.5,
        }
    }

    /// Advance one tick and return whether the bullet is still in flight.
    pub fn tick(&mut self, now: f64, course: &impl Course, out: &mut Vec<Event>) -> bool {
        if now + HALF_TICK < self.next_think {
            return true;
        }
        let flown = (now - self.last_think) as f32 * self.speed;
        self.last_think = now;
        self.next_think = now + THINK;
        if now >= self.boom_at {
            self.boom_at = f64::INFINITY;
            out.push(Event::Boom(self.at));
        }
        let Some(struck) = course.strike(self.at, self.direction, flown) else {
            self.at += self.direction * flown;
            return true;
        };
        out.push(Event::Shot {
            from: self.at,
            direction: self.direction,
        });
        self.hits += 1;
        if struck.hurts || self.hits == MOST_HITS {
            return false;
        }
        let entry = self.at + self.direction * struck.distance;
        let through = (1..=STEPS)
            .map(|step| entry + self.direction * (STEP * step as f32))
            .find(|&at| !course.solid(at));
        let Some(out_of_wall) = through else {
            if self.direct {
                out.push(Event::Missed);
            }
            return false;
        };
        self.at = out_of_wall;
        out.push(Event::Tracer {
            from: out_of_wall,
            direction: self.direction,
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{Bullet, Course, Event, Struck, SPEED};
    use glam::Vec3;

    /// Walls across x, each from one x to another, and somebody standing at an x.
    struct Range {
        walls: Vec<(f32, f32)>,
        body: Option<f32>,
    }
    impl Course for Range {
        fn strike(&self, from: Vec3, _: Vec3, reach: f32) -> Option<Struck> {
            let faces = self.walls.iter().map(|w| (w.0, false));
            let all = faces.chain(self.body.map(|x| (x, true)));
            all.filter(|(x, _)| *x >= from.x && *x <= from.x + reach)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(x, hurts)| Struck {
                    distance: x - from.x,
                    hurts,
                })
        }
        fn solid(&self, at: Vec3) -> bool {
            self.walls.iter().any(|w| at.x >= w.0 && at.x < w.1)
        }
    }

    fn fly(range: &Range) -> (Vec<(f64, Event)>, f64) {
        let mut bullet = Bullet::new(7, (Vec3::ZERO, Vec3::X), SPEED, true, (3000., 0.));
        let (mut all, mut tick) = (Vec::new(), 0);
        loop {
            tick += 1;
            let now = f64::from(tick) * 0.015;
            let mut out = Vec::new();
            let flies = bullet.tick(now, range, &mut out);
            all.extend(out.into_iter().map(|e| (now, e)));
            if !flies || tick > 200 {
                return (all, now);
            }
        }
    }

    #[test]
    fn a_bullet_takes_half_a_second_over_3000_units_and_booms_half_way() {
        let (events, end) = fly(&Range {
            walls: vec![],
            body: Some(3000.),
        });
        assert!((0.5..0.56).contains(&end), "{end}");
        let boom = events.iter().find(|(_, e)| matches!(e, Event::Boom(_)));
        assert!((0.25..0.3).contains(&boom.expect("a sonic boom").0));
        let shots = events
            .iter()
            .filter(|(_, e)| matches!(e, Event::Shot { .. }));
        assert_eq!(shots.count(), 1);
    }

    #[test]
    fn it_goes_through_a_thin_wall_and_stops_in_a_thick_one() {
        let (events, _) = fly(&Range {
            walls: vec![(500., 506.)],
            body: Some(900.),
        });
        let shots = |events: &[(f64, Event)]| {
            let shot = |e: &&(f64, Event)| matches!(e.1, Event::Shot { .. });
            events.iter().filter(shot).count()
        };
        assert_eq!(shots(&events), 2, "the wall and the man behind it");
        assert!(events
            .iter()
            .any(|(_, e)| matches!(e, Event::Tracer { from, .. } if from.x == 506.)));
        let (events, _) = fly(&Range {
            walls: vec![(500., 540.)],
            body: Some(900.),
        });
        assert_eq!(shots(&events), 1);
        assert!(events.iter().any(|(_, e)| *e == Event::Missed));
    }

    #[test]
    fn the_third_wall_ends_it() {
        let (events, _) = fly(&Range {
            walls: vec![(200., 204.), (400., 404.), (600., 604.)],
            body: Some(900.),
        });
        let shots = events
            .iter()
            .filter(|(_, e)| matches!(e, Event::Shot { .. }));
        assert_eq!(shots.count(), 3);
    }
}
