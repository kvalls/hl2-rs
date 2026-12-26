//! npc_bullseye's spawn flags (SDK 2013 hl2/npc_bullseye.h): one that is not solid sets no trigger
//! off, and one that takes no damage outlives everything, the SetHealth input included.
use crate::entities::number;
use modkit_core::Entity;

/// SF_BULLSEYE_NONSOLID.
const NOT_SOLID: u32 = 1 << 16;
/// SF_BULLSEYE_NODAMAGE.
const NO_DAMAGE: u32 = 1 << 17;

fn has(e: &Entity, flag: u32) -> bool {
    e.class() == "npc_bullseye" && number(e, "spawnflags", 0.) as u32 & flag != 0
}
pub fn sets_off_no_trigger(e: &Entity) -> bool {
    has(e, NOT_SOLID)
}
pub fn takes_no_damage(e: &Entity) -> bool {
    has(e, NO_DAMAGE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::Scene;
    use glam::Vec3;
    use modkit_core::{Brush, BrushModel, World};

    fn entity(pairs: &[(&str, &str)]) -> Entity {
        Entity {
            properties: (pairs.iter())
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        }
    }

    /// Whether a bullseye with these flags sets off the trigger for NPCs that it stands in.
    fn sets_off(flags: &str) -> bool {
        let (mins, maxs) = (Vec3::splat(-64.), Vec3::splat(64.));
        let world = World {
            entities: vec![
                entity(&[
                    ("classname", "trigger_multiple"),
                    ("spawnflags", "2"),
                    ("model", "*1"),
                    ("OnTrigger", "!activator,SetHealth,0,0,-1"),
                ]),
                entity(&[
                    ("classname", "npc_bullseye"),
                    ("spawnflags", flags),
                    ("health", "35"),
                ]),
            ],
            brush_models: vec![BrushModel {
                id: 1,
                brushes: vec![Brush::cuboid(mins, maxs, 1)],
                mins,
                maxs,
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        for _ in 0..70 {
            scene.tick(&world, Vec3::splat(9999.), 0.015);
        }
        scene.diagnostics.outputs_fired > 0
    }

    #[test]
    fn only_a_solid_bullseye_sets_a_trigger_off() {
        // d1_canals_01a: the train's target (0x30000) and the gun room's (0x10000).
        assert!(sets_off("0"));
        assert!(sets_off("131072"));
        assert!(!sets_off("65536"));
        assert!(!sets_off("196608"));
    }

    #[test]
    fn the_flag_for_no_damage_is_a_bullseyes_alone() {
        let e = |class, flags| entity(&[("classname", class), ("spawnflags", flags)]);
        assert!(takes_no_damage(&e("npc_bullseye", "196608")));
        assert!(!takes_no_damage(&e("npc_bullseye", "65536")));
        assert!(!takes_no_damage(&e("npc_citizen", "131072")));
    }
}
