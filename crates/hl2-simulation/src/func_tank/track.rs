//! What an active gun does without a gunner: it looks for the target the map named, turns to it
//! and fires (CFuncTank::AimFuncTankAtTarget).

use super::fire::barrel_forward;
use super::{FuncTank, Orders, Stage, AIM_AT_POSITION, LINE_OF_SIGHT};
use crate::entities::Scene;
use glam::Vec3;
use modkit_core::World;

/// Whom a gun aims at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Player,
    Entity(usize),
}

impl Target {
    /// The AI's name for him: the player is `usize::MAX`.
    pub fn from_ai(id: usize) -> Self {
        if id == usize::MAX {
            Self::Player
        } else {
            Self::Entity(id)
        }
    }

    pub fn entity(self) -> Option<usize> {
        match self {
            Self::Player => None,
            Self::Entity(id) => Some(id),
        }
    }
}

/// Where a target is.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub eyes: Vec3,
    /// BodyTarget without its noise.
    pub body: Vec3,
    pub alive: bool,
}

impl Stage<'_> {
    pub fn place(&self, target: Target, scene: &Scene) -> Option<Place> {
        let Target::Entity(id) = target else {
            let (eye, dead) = (self.player.eye, self.player.dead);
            return Some(Place {
                eyes: eye,
                body: eye,
                alive: !dead,
            });
        };
        let state = scene.states.get(id).filter(|s| !s.killed)?;
        let class = self.world.entities[id].class();
        let (mut eyes, mut body) = (state.origin, state.origin);
        if class.starts_with("npc_") {
            // CAI_BaseNPC::BodyTarget: halfway from a quarter below the middle to the eyes.
            eyes += Vec3::Z * crate::ai_hull::eye_height(class);
            let low = state.origin + Vec3::Z * crate::ai_hull::center_height(class) * 0.75;
            body = (low + eyes) * 0.5;
        }
        Some(Place {
            eyes,
            body,
            alive: !state.dead(),
        })
    }

    /// Whether nothing but the target stands between the two points.
    fn clear(&self, ignored: &[Option<usize>], from: Vec3, to: Vec3) -> bool {
        let keep = |other: usize| !ignored.contains(&Some(other));
        self.physics.filtered_ray(from, to, &keep).is_none()
    }
}

impl FuncTank {
    /// FindTarget: the entity of the target's name nearest to the gun; `!player` is the player.
    pub(super) fn find_target(&self, world: &World, scene: &Scene, id: usize) -> Option<Target> {
        let name = self.target_name.as_str();
        if name.is_empty() {
            return None;
        }
        if name.eq_ignore_ascii_case("!player") || name.eq_ignore_ascii_case("player") {
            return Some(Target::Player);
        }
        let from = scene.states[id].origin;
        let far = |n: usize| scene.states[n].origin.distance_squared(from);
        let entities = world.entities.iter().enumerate();
        let found = entities.filter(|(other, e)| {
            e.get("targetname")
                .is_some_and(|n| n.eq_ignore_ascii_case(name))
                && scene.states.get(*other).is_some_and(|s| !s.killed)
        });
        found
            .map(|(other, _)| other)
            .min_by(|a, b| far(*a).total_cmp(&far(*b)))
            .map(Target::Entity)
    }

    /// LostTarget: once after it had one to fire at.
    fn lose_target(&mut self, scene: &mut Scene, id: usize) {
        if self.fired.take().is_some() {
            scene.fire(id, "OnLoseTarget", id);
        }
    }

    pub(super) fn track(
        &mut self,
        id: usize,
        stage: &Stage,
        scene: &mut Scene,
        out: &mut Orders,
    ) {
        let barrel = self.barrel(stage.world, scene, id);
        let from = barrel.w_axis.truncate();
        let at_position = self.flags & AIM_AT_POSITION != 0;
        let target = self.target.and_then(|t| stage.place(t, scene));
        let eyes = match target {
            _ if at_position => self.target_position,
            Some(target) => target.eyes,
            None => {
                self.target = self.find_target(stage.world, scene, id);
                self.lose_target(scene, id);
                return;
            }
        };
        if !self.in_range(eyes.distance(from)) {
            if self.target.take().is_some() {
                self.lose_target(scene, id);
            }
            return;
        }
        let needs_sight = self.flags & LINE_OF_SIGHT != 0;
        let ignored = [
            Some(id),
            self.parent(),
            self.target.and_then(Target::entity),
        ];
        let in_sight = match target {
            _ if at_position => {
                self.sight = self.target_position;
                true
            }
            Some(target) if target.alive => {
                let sees = !needs_sight || stage.clear(&ignored, from, eyes);
                if sees {
                    self.sight = target.body;
                }
                sees
            }
            _ => false,
        };
        let (pitch, yaw, limited) = self.mount.head_for(self.angles_to(self.sight));
        if in_sight && !limited {
            self.see_target(stage.now);
        }
        let on_target =
            pitch.abs() <= self.mount.pitch.tolerance && yaw.abs() <= self.mount.yaw.tolerance;
        let clear = || match target {
            Some(target) if needs_sight => stage.clear(&ignored, from, target.body),
            _ => true,
        };
        if self.may_fire(stage.now) && (on_target || needs_sight) && clear() {
            if self.fired.is_none() {
                scene.fire(id, "OnAquireTarget", id);
            }
            let count = self.fire_at_rate(stage.now);
            if count > 0 {
                let forward = barrel_forward(scene, id);
                self.fire((id, count), (barrel, forward), scene, out);
            }
        } else {
            self.lose_target(scene, id);
        }
    }

    /// The gun has its target in sight and in reach; one that was hidden for a while gets half a
    /// second before the first shot.
    fn see_target(&mut self, now: f64) {
        if now - self.seen >= 1. && now > self.next_attack {
            self.next_attack = now + 0.5;
        }
        self.seen = now;
        self.burst_until = 0.;
    }
}
