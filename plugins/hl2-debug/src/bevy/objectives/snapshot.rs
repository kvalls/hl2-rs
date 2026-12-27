//! Reads the runner's world facts from the host each frame: whether play is live, monotonic
//! counters (folded into session totals), runtime spawns and entity poses.
use crate::objectives::world::{CounterFold, EntityPoses, EntityRef, Pose, RawCounters};
use hl2_bevy::gameplay::Gameplay;
use hl2_bevy::simulation::Simulation;
use hl2_simulation::projectiles::{Attacker, ProjectileKind};
use std::collections::BTreeMap;

/// Play runs for the player: not loading, paused, a menu background, in a UI or map transition,
/// dead, held by a freezing camera or waiting for the map's spawn logic, with no menu or
/// console open.
pub(crate) fn live(
    sim: &Simulation,
    game: &Gameplay,
    ui: Option<&hl2_bevy::ui_host::Console>,
) -> bool {
    !sim.loading
        && !sim.paused
        && !sim.background_level
        && !sim.transition
        && !sim.player.dead
        && sim.view_control.as_ref().is_none_or(|v| !v.freeze_player)
        && ui.is_none_or(|ui| ui.source.mode() == hl2_ui::console::Mode::Gameplay)
        && !game.scene.logic_autos_pending()
        && game.scene.transition.is_none()
}

/// The runner's projectile kind index: grenade (SMG grenade, frag, bug bait), bolt, missile, ball.
fn kind(kind: ProjectileKind) -> usize {
    match kind {
        ProjectileKind::SmgGrenade
        | ProjectileKind::FragGrenade
        | ProjectileKind::BugBait
        | ProjectileKind::ChopperBomb => 0,
        ProjectileKind::CrossbowBolt => 1,
        ProjectileKind::RpgMissile | ProjectileKind::PathMissile | ProjectileKind::Homer => 2,
        ProjectileKind::CombineBall => 3,
    }
}

/// Session counters and runtime spawns, tracked from the frame a plan is loaded.
#[derive(Default)]
pub(super) struct Tracking {
    pub fold: CounterFold,
    /// The newest player projectile id counted on this map (ids are monotonic per map).
    last_projectile: u64,
    /// Classes of runtime entities created since tracking began, in order.
    pub spawned: Vec<String>,
    /// `runtime_entities` already read on this map.
    spawned_seen: usize,
    /// `(weapon class, victim class)` kills recorded since tracking began.
    pub kills: Vec<(String, String)>,
    /// `Inventory::kill_log` entries already read on this map.
    kills_seen: usize,
}
impl Tracking {
    /// A new map restarts projectile ids and runtime entity lists.
    pub fn map_installed(&mut self) {
        self.last_projectile = 0;
        self.spawned_seen = 0;
        self.kills_seen = 0;
    }
    /// One frame of gameplay; allocation-free unless an entity was created.
    pub fn sample(&mut self, game: &Gameplay) {
        let diagnostics = &game.projectiles.diagnostics;
        self.fold.fold(RawCounters {
            shots: game.inventory.shots,
            launches: [
                diagnostics.grenades_spawned,
                diagnostics.bolts_spawned,
                diagnostics.missiles_spawned,
                diagnostics.balls_spawned,
            ],
            gibs: game.gibs.spawned as u64,
            launch_impacts: game.launch_impacts.len() as u64,
        });
        let mut launches = [0; 4];
        let mut newest = self.last_projectile;
        for projectile in &game.projectiles.active {
            if matches!(projectile.owner, Attacker::Player) && projectile.id > self.last_projectile
            {
                launches[kind(projectile.kind)] += 1;
                newest = newest.max(projectile.id);
            }
        }
        self.last_projectile = newest;
        self.fold.add_player_launches(launches);
        if game.runtime_entities.len() < self.spawned_seen {
            self.spawned_seen = 0;
        }
        for &id in &game.runtime_entities[self.spawned_seen..] {
            if let Some(entity) = game.world.entities.get(id) {
                self.spawned.push(entity.class().to_owned());
            }
        }
        self.spawned_seen = game.runtime_entities.len();
        if game.inventory.kill_log.len() < self.kills_seen {
            self.kills_seen = 0;
        }
        self.kills
            .extend(game.inventory.kill_log[self.kills_seen..].iter().cloned());
        self.kills_seen = game.inventory.kill_log.len();
    }
}

/// Entity ids for the plan's targetnames on the current map (case-insensitive, first match).
pub(super) fn resolve_names(game: &Gameplay, names: &[&str]) -> BTreeMap<String, Option<usize>> {
    names
        .iter()
        .map(|name| {
            let id = game.world.entities.iter().position(|e| {
                e.get("targetname")
                    .is_some_and(|t| t.eq_ignore_ascii_case(name))
            });
            ((*name).to_owned(), id)
        })
        .collect()
}

/// Live poses: the physics body when the entity has one, else its scene state (movers and
/// doors; a brush entity without an origin key reports its travel offset).
pub(super) struct Poses<'a> {
    pub game: &'a Gameplay,
    pub physics: &'a hl2_simulation::physics::Physics,
    pub names: &'a BTreeMap<String, Option<usize>>,
}
impl EntityPoses for Poses<'_> {
    fn killed_by(&self, victim: &str, attacker: &str) -> bool {
        let Some(Some(victim)) = self.names.get(victim) else {
            return false;
        };
        let attacker = if attacker == "!player" {
            Attacker::Player
        } else if let Some(Some(entity)) = self.names.get(attacker) {
            Attacker::Entity(*entity)
        } else {
            return false;
        };
        self.game.scene.npc_killers.get(victim) == Some(&attacker)
    }
    fn pose(&self, entity: EntityRef<'_>) -> Option<Pose> {
        let id = match entity {
            EntityRef::Name(name) => (*self.names.get(name)?)?,
            EntityRef::Id(id) => id,
        };
        let state = self.game.scene.states.get(id)?;
        let (origin, rotation) = self
            .physics
            .entity_pose(id)
            .unwrap_or((state.origin, state.rotation));
        Some(Pose { origin, rotation })
    }
    fn alive_count(&self, classname: Option<&str>, targetname: Option<&str>) -> usize {
        self.game
            .world
            .entities
            .iter()
            .enumerate()
            .filter(|(id, e)| {
                classname.is_none_or(|c| e.class().eq_ignore_ascii_case(c))
                    && targetname.is_none_or(|n| {
                        e.get("targetname").is_some_and(|t| t.eq_ignore_ascii_case(n))
                    })
                    // Hidden spawn-pool templates are never alive in the world.
                    && e.get(hl2_simulation::ai::spawn::POOL_KEY).is_none()
                    && self
                        .game
                        .scene
                        .states
                        .get(*id)
                        .is_some_and(|s| !s.killed && !s.corpse)
            })
            .count()
    }
    fn for_each_remain(
        &self,
        parent_classname: &str,
        visit: &mut dyn FnMut(usize, glam::Vec3, bool),
    ) {
        let inventory = &self.game.inventory;
        let carried = inventory.carry.as_ref().map(|c| c.entity);
        for gib in &self.game.gibs.active {
            let parent = self.game.world.entities.get(gib.parent);
            if parent.is_some_and(|e| e.class().eq_ignore_ascii_case(parent_classname)) {
                let id = gib.entity();
                let held = carried == Some(id) || inventory.physcannon.held == Some(id);
                visit(id, gib.position, held);
            }
        }
    }
}
