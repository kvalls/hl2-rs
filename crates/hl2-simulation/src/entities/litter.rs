//! What a map leaves lying about: game_weapon_manager (SDK gameweaponmanager.cpp) removes guns
//! dropped by the dead beyond `maxpieces` where the player does not look, game_ragdoll_manager
//! (ragdoll_manager.cpp) sets how many bodies stay.

use super::{inputs::Delivery, number, Scene};
use modkit_core::{Entity, World};
use std::collections::BTreeMap;

/// CGameWeaponManager::Think's interval.
const TIDY_EVERY: f64 = 2.;
/// A gun nearer than this in the player's view stays (30 feet).
const NEAR: f32 = 30. * 12.;
/// CBasePlayer's m_flFieldOfView (VIEW_FIELD_WIDE is 0.766).
const VIEW_CONE: f32 = 0.766;

/// One game_weapon_manager.
#[derive(Clone, Debug)]
struct GunKeeper {
    class: String,
    most: i32,
    ammo: f32,
}
#[derive(Clone, Debug, Default)]
pub struct Litter {
    read: bool,
    keepers: BTreeMap<usize, GunKeeper>,
    /// What the ragdoll manager asks for; -1: the game's own limit.
    bodies: Option<i32>,
    next_look: f64,
    /// Guns the dead dropped, the oldest first (CBaseCombatWeapon::IsRemoveable).
    dropped: Vec<usize>,
}
impl Litter {
    fn read(&mut self, world: &World) {
        if std::mem::replace(&mut self.read, true) {
            return;
        }
        for (id, e) in world.entities.iter().enumerate() {
            match e.class() {
                "game_weapon_manager" => _ = self.keepers.insert(id, GunKeeper::of(e)),
                "game_ragdoll_manager" => {
                    self.bodies = Some(number(e, "MaxRagdollCount", -1.) as i32);
                }
                _ => {}
            }
        }
    }
}
impl GunKeeper {
    fn of(e: &Entity) -> Self {
        Self {
            class: e.get("weaponname").unwrap_or("").trim().to_lowercase(),
            most: number(e, "maxpieces", 0.) as i32,
            ammo: number(e, "ammomod", 1.),
        }
    }
}

/// SetMaxPieces and SetAmmoModifier of a weapon manager, SetMaxRagdollCount of a ragdoll manager.
/// (SetMaxRagdollCountDX8 is for older graphics cards.)
pub(super) fn input(scene: &mut Scene, d: &Delivery) -> bool {
    let litter = &mut scene.parts.litter;
    litter.read(d.world);
    match (d.input, litter.keepers.get_mut(&d.id)) {
        ("setmaxpieces", Some(keeper)) => keeper.most = d.value as i32,
        ("setammomodifier", Some(keeper)) => keeper.ammo = d.value,
        ("setmaxragdollcount", None) => litter.bodies = Some(d.value as i32),
        ("setmaxragdollcountdx8", None) => {}
        _ => return false,
    }
    true
}

impl Scene {
    /// How many bodies may lie about, when the map says so (CRagdollManager).
    pub fn most_bodies(&self) -> Option<usize> {
        usize::try_from(self.parts.litter.bodies?).ok()
    }

    /// CBaseCombatWeapon::Drop by the dead: the gun `id` may be tidied away.
    pub fn gun_dropped(&mut self, id: usize) {
        self.parts.litter.dropped.push(id);
    }

    /// WeaponManager_AmmoMod: every manager of its class changes a dropped gun's clip a little.
    pub fn dropped_clip(&mut self, world: &World, class: &str, (clip, full): (i32, i32)) -> i32 {
        self.parts.litter.read(world);
        let modifiers: Vec<f32> = (self.parts.litter.keepers.values())
            .filter(|keeper| keeper.class.eq_ignore_ascii_case(class))
            .map(|keeper| keeper.ammo)
            .collect();
        let mut rounds = clip;
        for modifier in modifiers {
            let few = self.random_range(-2., 3.).floor().min(2.) as i32;
            rounds = ((rounds as f32 * modifier) as i32 + few).min(full);
            // "Drop at least one bullet."
            rounds = rounds.max(1);
        }
        rounds
    }

    /// CGameWeaponManager::Think of every manager. (Which guns the player's area cannot see is
    /// not known here; those behind him or far off go.)
    pub(super) fn think_litter(&mut self, world: &World) {
        self.parts.litter.read(world);
        if self.parts.litter.keepers.is_empty() || self.time < self.parts.litter.next_look {
            return;
        }
        self.parts.litter.next_look = self.time + TIDY_EVERY;
        let states = &self.states;
        let there = |id: &usize| states.get(*id).is_some_and(|s| !s.killed && s.visible);
        self.parts.litter.dropped.retain(there);
        let (eye, direction) = self.parts.looks.view;
        let mut gone: Vec<usize> = Vec::new();
        for (&manager, keeper) in &self.parts.litter.keepers {
            if self.states[manager].killed {
                continue;
            }
            let own = |id: &&usize| {
                let class = self.ent(world, **id).class();
                class.eq_ignore_ascii_case(&keeper.class) && !gone.contains(*id)
            };
            let guns: Vec<usize> = self
                .parts
                .litter
                .dropped
                .iter()
                .filter(own)
                .copied()
                .collect();
            let surplus = usize::try_from(guns.len() as i32 - keeper.most).unwrap_or(0);
            let unseen = guns.into_iter().filter(|&id| {
                let to = self.states[id].origin - eye;
                let ahead = to.truncate().normalize_or_zero();
                to.length() > NEAR
                    || ahead.dot(direction.truncate().normalize_or_zero()) <= VIEW_CONE
            });
            gone.extend(unseen.take(surplus));
        }
        for id in gone {
            self.send(id, "Kill", "");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    fn entity(pairs: &[(&str, &str)]) -> Entity {
        Entity {
            properties: (pairs.iter())
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        }
    }
    fn run(scene: &mut Scene, world: &World, seconds: f32) {
        for _ in 0..(seconds / 0.015).round() as usize {
            scene.tick(world, Vec3::ZERO, 0.015);
        }
    }

    #[test]
    fn surplus_guns_go_where_the_player_does_not_look() {
        let gun = |origin: &str| entity(&[("classname", "weapon_pistol"), ("origin", origin)]);
        let world = World {
            entities: vec![
                entity(&[
                    ("classname", "game_weapon_manager"),
                    ("targetname", "keeper"),
                    ("weaponname", "weapon_pistol"),
                    ("maxpieces", "2"),
                    ("ammomod", "1"),
                ]),
                // Placed by the map, in view, behind the player, behind him, far ahead.
                gun("-50 0 0"),
                gun("100 0 0"),
                gun("-100 0 0"),
                gun("-200 0 0"),
                gun("900 0 0"),
            ],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        scene.parts.looks.view = (Vec3::Z * 64., Vec3::X);
        for id in 2..6 {
            scene.gun_dropped(id);
            let clip = scene.dropped_clip(&world, "weapon_pistol", (18, 18));
            assert!((16..=18).contains(&clip), "{clip}");
        }
        assert_eq!(scene.dropped_clip(&world, "weapon_smg1", (45, 45)), 45);
        let there = |scene: &Scene| [1, 2, 3, 4, 5].map(|id: usize| !scene.states[id].killed);
        run(&mut scene, &world, 2.1);
        assert_eq!(there(&scene), [true, true, false, false, true]);
        scene.send_named("keeper", "SetMaxPieces", "0", 0.);
        run(&mut scene, &world, 2.1);
        assert_eq!(there(&scene), [true, true, false, false, false]);
    }

    #[test]
    fn a_ragdoll_manager_sets_how_many_bodies_stay() {
        let world = World {
            entities: vec![entity(&[
                ("classname", "game_ragdoll_manager"),
                ("targetname", "bodies"),
                ("MaxRagdollCount", "4"),
            ])],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        run(&mut scene, &world, 0.03);
        assert_eq!(scene.most_bodies(), Some(4));
        scene.send_named("bodies", "SetMaxRagdollCount", "-1", 0.);
        run(&mut scene, &world, 0.03);
        assert_eq!(scene.most_bodies(), None);
    }
}
