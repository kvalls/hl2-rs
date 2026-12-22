use super::{Inventory, Weapon};

impl Inventory {
    pub(crate) fn ammo(&self, ammo_type: &str) -> i32 {
        if ammo_type.eq_ignore_ascii_case("Pistol") {
            self.pistol_ammo.max(0)
        } else {
            self.reserve_ammo
                .get(ammo_type)
                .copied()
                .unwrap_or(0)
                .max(0)
        }
    }
    pub(crate) fn set_ammo(&mut self, ammo_type: &str, value: i32) {
        if ammo_type.eq_ignore_ascii_case("Pistol") {
            self.pistol_ammo = value.max(0);
        } else if !ammo_type.eq_ignore_ascii_case("None") && !ammo_type.is_empty() {
            self.reserve_ammo.insert(ammo_type.into(), value.max(0));
        }
    }

    /// Called after a successful shot. Clipless weapons use a negative clip sentinel.
    pub(crate) fn spend_clip_rounds(&mut self, weapon: &Weapon, rounds: i32) {
        let Some(clip) = self.owned.get_mut(&self.active) else {
            return;
        };
        if *clip <= 0 || rounds <= 0 {
            return;
        }
        *clip -= rounds;
        if *clip == 0 && self.ammo(&weapon.ammo_type) == 0 {
            self.suit_updates.push(("HEV_AMO0".into(), 0.));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Inventory;
    use crate::{entities::Scene, gameplay::tests::definitions, physics::Physics};
    use glam::Vec3;
    use modkit_core::World;

    #[test]
    fn shotgun_secondary_announces_only_an_exhausted_primary_supply() {
        let defs = definitions();
        let world = World::default();
        let mut physics = Physics::new(&world);
        for (clip, reserve, announced) in [(1, 0, true), (2, 0, true), (3, 0, false), (2, 1, false)]
        {
            let mut scene = Scene::new(&world);
            let mut inv = Inventory::default();
            inv.give("weapon_shotgun", &defs, 0.);
            inv.owned.insert("weapon_shotgun".into(), clip);
            inv.set_ammo("Buckshot", reserve);
            scene.time = 1.;
            inv.secondary_attack(&defs, &world, &mut scene, &mut physics, Vec3::ZERO, Vec3::X);
            assert_eq!(inv.shots, 1);
            assert_eq!(inv.suit_updates.len(), usize::from(announced));
        }
    }

    #[test]
    fn ammo_depleted_sentence_follows_the_last_shot() {
        let mut defs = definitions();
        defs.insert(
            "weapon_crossbow".into(),
            super::Weapon {
                magazine: 1,
                ammo_type: "XBowBolt".into(),
                ..Default::default()
            },
        );
        let world = World::default();
        let mut physics = Physics::new(&world);
        for (class, weapon) in &defs {
            for reserve in [0, 1] {
                let mut inv = Inventory::default();
                inv.give(class, &defs, 0.);
                inv.set_ammo(&weapon.ammo_type, reserve);
                let mut scene = Scene::new(&world);
                scene.time = 1.;
                inv.owned
                    .insert(class.clone(), if weapon.magazine < 0 { -1 } else { 1 });
                inv.attack(&defs, &world, &mut scene, &mut physics, Vec3::ZERO, Vec3::X);
                let announced = reserve == 0 && weapon.magazine > 0;
                assert_eq!(
                    inv.suit_updates.len(),
                    usize::from(announced),
                    "{class}, reserve {reserve}"
                );
                if announced {
                    assert_eq!(inv.suit_updates[0], ("HEV_AMO0".into(), 0.));
                    scene.time += 2.;
                    inv.attack(&defs, &world, &mut scene, &mut physics, Vec3::ZERO, Vec3::X);
                    assert_eq!(inv.suit_updates.len(), 1, "{class} empty click");
                }
            }
        }
    }
}
