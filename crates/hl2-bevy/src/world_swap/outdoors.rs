//! The map's own entities for its sky, sun, fog and shadows, which may say otherwise after a swap
//! and stay the entities they are: what inputs made of them in play holds where the map says the
//! same as before.

use super::build::Input;
use super::entities::Added;
use crate::effects::{EffectMaterial, Effects, LoadedSprites};
use crate::gameplay::Gameplay;
use crate::shadows::MapShadows;
use crate::sky::{Sky, SkyFace};
use anyhow::{Context, Result, bail};
use bevy::ecs::system::SystemParam;
use bevy::prelude::{Assets, Commands, Entity as Draw, Image, Mesh, Query, ResMut, With};
use hl2_simulation::shadows::ShadowControl;
use modkit_core::{Entity, World};
use source_assets::{sky::Skybox, vpk::Vfs};
use std::sync::Arc;

const SUN: &str = "env_sun";

/// What comes in with a swap; all of it is the new version's.
#[derive(Default)]
pub(crate) struct Outdoors {
    /// The map's own entities that say otherwise, by their places.
    entities: Vec<(usize, Entity)>,
    /// The 2D sky, if it is another.
    sky: Option<Skybox>,
    shadows: Option<ShadowControl>,
    /// Of the suns that change or come, and the glows and halos that come.
    sprites: Option<LoadedSprites>,
}

/// Whether a map entity's changes are ones that `Outdoors` brings in.
pub(super) fn follows(before: &Entity, after: &Entity) -> bool {
    let class = before.class();
    if maker(before, after) {
        return true;
    }
    let free = |key: &str| match class {
        "worldspawn" => matches!(key, "skyname" | "skymaterial"),
        SUN => !matches!(key, "targetname" | "parentname"),
        "env_fog_controller" => {
            key.starts_with("fog") || matches!(key, "farz" | "use_angles" | "angles")
        }
        "sky_camera" => key.starts_with("fog") || matches!(key, "use_angles" | "angles"),
        "shadow_control" => matches!(key, "angles" | "direction"),
        _ => false,
    };
    let differs = |a: &Entity, b: &Entity| {
        let mut own = a.properties.iter();
        own.any(|(key, _)| !free(&key.to_ascii_lowercase()) && a.get(key) != b.get(key))
    };
    class == after.class() && !differs(before, after) && !differs(after, before)
}

/// An NPC maker of the map that changes, goes or comes back.
fn maker(before: &Entity, after: &Entity) -> bool {
    let either = |e: &Entity| matches!(e.class(), "npc_template_maker" | "info_null");
    let is = |e: &Entity| e.class() == "npc_template_maker";
    either(before) && either(after) && (is(before) || is(after))
}

impl Outdoors {
    /// Reads what the new version's `changed` entities and the suns among those that `come` need.
    pub(super) fn read<'a>(
        input: &Input,
        new: &World,
        changed: &[usize],
        come: impl Iterator<Item = &'a Added>,
    ) -> Result<Self> {
        let of = |class: &str| {
            let mut changed = changed.iter();
            changed.any(|&id| new.entities[id].class() == class)
        };
        let sky = match of("worldspawn") {
            true => load_sky(&input.vfs, new, input.quality.1)?,
            false => None,
        };
        let come = come.map(|added| &added.entity);
        let drawn = |e: &&Entity| matches!(e.class(), SUN | "env_sprite" | "env_lightglow");
        let come: Vec<&Entity> = come.filter(drawn).collect();
        if come.iter().any(|e| e.class() == SUN) && !input.sun {
            bail!("it adds the map's first {SUN}");
        }
        let own = changed.iter().map(|&id| &new.entities[id]);
        let drawn: Vec<Entity> = own
            .filter(|e| e.class() == SUN)
            .chain(come)
            .cloned()
            .collect();
        let entities = changed.iter().map(|&id| (id, new.entities[id].clone()));
        Ok(Self {
            entities: entities.collect(),
            sky,
            shadows: of("shadow_control").then(|| ShadowControl::from_world(new)),
            sprites: (!drawn.is_empty()).then(|| LoadedSprites::load(&input.vfs, drawn)),
        })
    }
}

fn load_sky(vfs: &Vfs, world: &World, hdr: bool) -> Result<Option<Skybox>> {
    let mut errors = Vec::new();
    let sky = crate::assets::load_sky(vfs, world, hdr, &mut errors);
    if let Some(error) = errors.pop() {
        bail!(error);
    }
    sky.context("the map has no 2D sky now").map(Some)
}

/// What the host draws of it.
#[derive(SystemParam)]
pub(crate) struct Drawn<'w, 's> {
    commands: Commands<'w, 's>,
    sky: Option<ResMut<'w, Sky>>,
    faces: Query<'w, 's, Draw, With<SkyFace>>,
    shadows: Option<ResMut<'w, MapShadows>>,
    sprites: ResMut<'w, Assets<EffectMaterial>>,
}

impl Outdoors {
    /// Has the map's own entities say what they say now; counts them.
    pub(super) fn tell(&mut self, game: &mut Gameplay) -> usize {
        let changed = std::mem::take(&mut self.entities);
        let count = changed.len();
        for (id, entity) in changed {
            let world = Arc::make_mut(&mut game.world);
            let before = std::mem::replace(&mut world.entities[id], entity);
            game.scene.follow_outdoors(&game.world, id, &before);
            if maker(&before, &game.world.entities[id]) {
                game.scene.follow_maker(&game.world, id, &before);
            }
        }
        count
    }

    /// Puts it in; tells how many of the map's entities changed.
    pub(super) fn install(
        mut self,
        game: &mut Gameplay,
        effects: &mut Effects,
        drawn: &mut Drawn,
        (images, meshes, materials): (
            &mut Assets<Image>,
            &mut Assets<Mesh>,
            &mut Assets<crate::rendering::SourceMaterial>,
        ),
    ) -> usize {
        let count = self.tell(game);
        if let Some(sprites) = self.sprites {
            effects.add_map_sprites(sprites, &mut drawn.sprites, images);
        }
        if let Some((control, shadows)) = self.shadows.zip(drawn.shadows.as_deref_mut()) {
            shadows.turn(control);
        }
        if let Some((sky, shown)) = self.sky.zip(drawn.sky.as_deref_mut()) {
            for face in &drawn.faces {
                drawn.commands.entity(face).despawn();
            }
            shown.show(&sky);
            crate::sky::spawn_skybox_faces(&sky, &mut drawn.commands, meshes, materials, images);
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::follows;
    use modkit_core::Entity;

    #[test]
    fn only_what_the_running_map_can_take_over_may_change() {
        let entity = |pairs: &[(&str, &str)]| Entity {
            properties: (pairs.iter())
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        };
        let changes = |class: &str, key: &str| {
            let one = |value| entity(&[("classname", class), (key, value)]);
            let none = entity(&[("classname", class)]);
            let changes = follows(&one("1"), &one("2"));
            assert_eq!(changes, follows(&none, &one("2")), "{class} {key}");
            assert_eq!(changes, follows(&one("2"), &none), "{class} {key}");
            changes
        };
        assert!(changes("worldspawn", "SkyName") && !changes("worldspawn", "detailvbsp"));
        assert!(changes("env_sun", "HDRColorScale") && !changes("env_sun", "targetname"));
        assert!(changes("env_fog_controller", "fogstart"));
        assert!(!changes("env_fog_controller", "spawnflags"));
        assert!(changes("sky_camera", "fogend") && !changes("sky_camera", "scale"));
        assert!(changes("shadow_control", "angles") && !changes("shadow_control", "color"));
        assert!(!changes("light_environment", "pitch"));
        assert!(changes("npc_template_maker", "spawnflags"));
        let gone = entity(&[("classname", "info_null")]);
        let maker = entity(&[("classname", "npc_template_maker")]);
        assert!(follows(&maker, &gone) && follows(&gone, &maker));
        let sun = entity(&[("classname", "env_sun")]);
        assert!(!follows(&sun, &entity(&[("classname", "info_null")])));
    }
}
