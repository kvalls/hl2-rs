//! env_player_surface_trigger (SDK env_player_surface_trigger.cpp): tells when the player steps
//! on or off a kind of ground, such as the sand that calls antlions.

use super::{number, Scene};
use modkit_core::World;
use std::collections::BTreeMap;

/// The triggers and the ground each one last heard of (m_iCurrentGameMaterial).
#[derive(Clone, Debug, Default)]
pub struct Grounds {
    read: bool,
    heard: BTreeMap<usize, char>,
    /// What the player stood on a tick ago (m_chPreviousTextureType); nothing in the air.
    under: char,
}

impl Scene {
    /// Whether anything on the map cares what the player stands on.
    pub fn watches_ground(&mut self, world: &World) -> bool {
        let grounds = &mut self.parts.grounds;
        if !std::mem::replace(&mut grounds.read, true) {
            grounds.heard = (world.entities.iter().enumerate())
                .filter(|(_, e)| e.class() == "env_player_surface_trigger")
                .map(|(id, _)| (id, '\0'))
                .collect();
        }
        !grounds.heard.is_empty()
    }

    /// The end of CGameMovement::CategorizePosition: a change of the ground's game material, to
    /// nothing in the air too, goes to CEnvPlayerSurfaceTrigger::PlayerSurfaceChanged.
    /// `gamematerial` is a character's code (78, N: sand).
    pub fn player_stands_on(&mut self, world: &World, ground: Option<char>) {
        let ground = ground.unwrap_or('\0');
        if std::mem::replace(&mut self.parts.grounds.under, ground) == ground {
            return;
        }
        for (id, heard) in self.parts.grounds.heard.clone() {
            let watched = number(self.ent(world, id), "gamematerial", 0.) as u32;
            let watched = char::from_u32(watched).unwrap_or('\0');
            let state = &self.states[id];
            let concerns = ground == watched || heard == watched;
            if state.killed || !state.enabled || ground == heard || !concerns {
                continue;
            }
            self.parts.grounds.heard.insert(id, ground);
            let change = if ground == watched {
                "OnSurfaceChangedToTarget"
            } else {
                "OnSurfaceChangedFromTarget"
            };
            self.fire(id, change, usize::MAX);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use modkit_core::Entity;

    #[test]
    fn sand_is_told_once_until_the_player_leaves_it() {
        let entity = |pairs: &[(&str, &str)]| Entity {
            properties: (pairs.iter())
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        };
        let world = World {
            entities: vec![
                entity(&[
                    ("classname", "env_player_surface_trigger"),
                    ("targetname", "sand"),
                    ("gamematerial", "78"),
                    ("OnSurfaceChangedToTarget", "on,Add,1,0,-1"),
                    ("OnSurfaceChangedFromTarget", "off,Add,1,0,-1"),
                ]),
                entity(&[("classname", "math_counter"), ("targetname", "on")]),
                entity(&[("classname", "math_counter"), ("targetname", "off")]),
            ],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        assert!(scene.watches_ground(&world));
        let steps = |scene: &mut Scene, grounds: &[Option<char>]| {
            for &ground in grounds {
                scene.player_stands_on(&world, ground);
                scene.tick(&world, Vec3::ZERO, 0.015);
            }
            [scene.states[1].value, scene.states[2].value]
        };
        let (rock, sand) = (Some('C'), Some('N'));
        assert_eq!(steps(&mut scene, &[rock, None, rock, Some('D')]), [0., 0.]);
        // A jump leaves the sand and comes back to it.
        assert_eq!(steps(&mut scene, &[sand, sand, None, None]), [1., 1.]);
        assert_eq!(steps(&mut scene, &[sand]), [2., 1.]);
        assert_eq!(steps(&mut scene, &[rock, Some('D')]), [2., 2.]);
        scene.send_named("sand", "Disable", "", 0.);
        steps(&mut scene, &[None]);
        assert_eq!(steps(&mut scene, &[sand]), [2., 2.]);
    }
}
