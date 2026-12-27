//! The env_fire tick stage: floor drops and burn traces resolved with physics.
use super::Gameplay;
use glam::Vec3;
use hl2_simulation::entities::State;
use hl2_simulation::env_fire::{Candidate, DROP, FireWorld, MASK_FIRE_SOLID};
use hl2_simulation::physics::Physics;
use hl2_simulation::projectiles::{Damage, DamageTarget};
use modkit_core::movement::Player;

/// The fire think's view of this tick's world; damage candidates are gathered only when a
/// damage clock runs.
struct Query<'a> {
    physics: &'a Physics,
    world: &'a modkit_core::World,
    states: &'a [State],
    player: &'a Player,
    targets: &'a [usize],
    candidates: std::cell::OnceCell<Vec<Candidate>>,
}

impl FireWorld for Query<'_> {
    fn origin(&self, id: usize) -> Option<Vec3> {
        self.states.get(id).filter(|s| !s.killed).map(|s| s.origin)
    }
    // MASK_FIRE_SOLID leaves out CONTENTS_MONSTER: NPCs block neither trace.
    fn floor(&self, from: Vec3) -> Vec3 {
        let to = from - Vec3::Z * DROP;
        self.physics
            .masked_sight_ray(from, to, MASK_FIRE_SOLID, &|_| true)
            .map_or(to, |hit| hit.position)
    }
    fn clear(&self, from: Vec3, to: &Candidate) -> bool {
        let target = match to.target {
            DamageTarget::Entity(id) => Some(id),
            DamageTarget::Player => None,
        };
        self.physics
            .masked_sight_ray(from, to.center, MASK_FIRE_SOLID, &|e| Some(e) != target)
            .is_none()
    }
    fn candidates(&self) -> &[Candidate] {
        self.candidates.get_or_init(|| self.gather())
    }
}

impl Query<'_> {
    /// The living player, NPCs by their hull, physics props and breakables by their bounds.
    fn gather(&self) -> Vec<Candidate> {
        let candidate = |target, (min, max): (Vec3, Vec3)| Candidate {
            target,
            min,
            max,
            center: (min + max) / 2.,
        };
        let mut out = Vec::new();
        if !self.player.dead {
            let height = if self.player.crouched { 36. } else { 72. };
            let feet = self.player.feet;
            let bounds = (
                feet + Vec3::new(-16., -16., 0.),
                feet + Vec3::new(16., 16., height),
            );
            out.push(candidate(DamageTarget::Player, bounds));
        }
        for &id in self.targets {
            let Some(state) = self.states.get(id).filter(|s| !s.killed) else {
                continue;
            };
            let class = self.world.entities.get(id).map_or("", |e| e.class());
            let bounds = if class.starts_with("npc_") {
                let hull = hl2_simulation::ai_hull::class_hull(class)
                    .unwrap_or(hl2_simulation::ai_hull::HullType::Human)
                    .bounds();
                Some((state.origin + hull.mins, state.origin + hull.maxs))
            } else {
                self.physics.entity_world_bounds(id)
            };
            out.extend(bounds.map(|b| candidate(DamageTarget::Entity(id), b)));
        }
        out
    }
}

impl Gameplay {
    /// CFire thinks, env_firesource heat, env_firesensor levels and burning entities' heat.
    pub(super) fn env_fires_damage(&mut self, physics: &Physics, player: &Player) -> Vec<Damage> {
        let heat = std::mem::take(&mut self.scene.fires.heat);
        self.scene.env_fires.radius_heat.extend(heat);
        if !self.scene.env_fires.active() {
            return Vec::new();
        }
        let mut targets = std::mem::take(&mut self.scene.env_fires.targets);
        targets.refresh(&self.world);
        let query = Query {
            physics,
            world: &self.world,
            states: &self.scene.states,
            player,
            targets: &targets.ids,
            candidates: std::cell::OnceCell::new(),
        };
        let damage = self.scene.env_fires.think(self.scene.time, &query);
        self.scene.env_fires.targets = targets;
        self.scene.apply_fire_events();
        damage
    }
}
