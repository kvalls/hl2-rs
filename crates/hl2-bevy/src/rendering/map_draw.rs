//! Insertion of components for map-spawned entity and model draws.
use super::{
    AnimatedMesh, DrawTriangles, EyeMesh, NpcWeaponDraw, Owner, SourceEntity, WeaponMesh,
    WeaponSkin, lod,
};
use crate::assets::{LoadedMap, MaterialData};
use bevy::{
    asset::{Assets, Handle},
    ecs::system::EntityCommands,
    image::Image,
    prelude::Visibility,
    render::mesh::Mesh,
};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) type TwoTextures = BTreeMap<String, (Vec<Handle<Image>>, Vec<Handle<Image>>)>;

pub(crate) struct MapDrawContext<'a> {
    pub owner: &'a Owner,
    pub name: &'a str,
    pub triangles: usize,
    pub definition: &'a MaterialData,
    pub world: &'a modkit_core::World,
    pub loaded: &'a LoadedMap,
    pub two_textures: &'a TwoTextures,
    pub weapon_skins: &'a BTreeMap<String, (BTreeSet<String>, BTreeSet<String>)>,
    pub portal_windows: &'a super::portal_windows::PortalWindows,
}

fn insert_entity_draw(
    draw: &mut EntityCommands,
    cx: &MapDrawContext,
    id: usize,
    handle: &Handle<Mesh>,
    animation: Option<&AnimatedMesh>,
    meshes: (&mut Assets<Mesh>, &mut lod::SharedLevels),
) {
    draw.insert(SourceEntity(id));
    if cx.portal_windows.contains(id) {
        draw.insert(super::portal_windows::PortalWindowDraw(id));
    }
    if cx.loaded.gameplay.scene.render_fx.contains(id) {
        draw.insert(super::render_fx::RenderFxDraw {
            entity: id,
            base_opacity: cx.definition.opacity,
        });
    }
    let eye = cx
        .world
        .model_instances
        .iter()
        .find(|i| i.entity == Some(id))
        .and_then(|instance| {
            cx.loaded
                .eyes
                .get(&(instance.asset_key(), cx.name.to_string()))
                .map(|eye| (instance, eye))
        });
    if let Some((instance, eye)) = eye {
        draw.insert(EyeMesh {
            key: instance.asset_key(),
            eye: eye.clone(),
            scale: instance.scale,
        });
    } else if let Some(levels) = lod::levels_for_draw(
        cx.world,
        id,
        cx.name,
        cx.definition,
        (handle, animation),
        meshes,
    ) {
        draw.insert(levels);
    }
    let hidden = cx
        .loaded
        .gameplay
        .scene
        .states
        .get(id)
        .is_none_or(|s| !s.visible || s.killed);
    if hidden {
        draw.insert(Visibility::Hidden);
    }
}

/// Monitor screens draw on layer 5, which the monitor camera skips; world brushes also on the
/// layer a Reflect world water reflection draws.
fn insert_layers(draw: &mut EntityCommands, cx: &MaterialDraw) {
    use bevy::camera::visibility::RenderLayers;
    let base = if cx.definition.camera { 5 } else { 0 };
    if matches!(cx.owner, Owner::World) {
        draw.insert(RenderLayers::from_layers(&[
            base,
            super::water::REFLECT_WORLD_LAYER,
        ]));
    } else if cx.definition.camera {
        draw.insert(RenderLayers::layer(5));
    }
}

/// What a draw's layers, ordering and material-driven components follow from.
pub(crate) struct MaterialDraw<'a> {
    pub owner: &'a Owner,
    pub name: &'a str,
    pub triangles: usize,
    pub definition: &'a MaterialData,
    pub world: &'a modkit_core::World,
    pub two_textures: &'a TwoTextures,
}

/// Where a draw of a material comes among those that refract or let through what is behind them.
pub(crate) fn insert_order(draw: &mut EntityCommands, name: &str, definition: &MaterialData) {
    use super::main_pass::RefractionOrder;
    if definition.refract.is_some() {
        draw.insert(RefractionOrder::Glass);
    } else if name.starts_with("decals/") || definition.modulate.is_decal() {
        draw.insert(RefractionOrder::SurfaceOverlay);
    } else if definition.translucent && !definition.additive && !definition.unlit {
        // Instances of this material can fall on opposite sides of the transmission copy.
        draw.insert((
            RefractionOrder::BlendedSurface,
            bevy::render::batching::NoAutomaticBatching,
        ));
    }
}

/// The components of any map draw that follow from its owner and material.
pub(crate) fn insert_material_components(draw: &mut EntityCommands, cx: &MaterialDraw) {
    insert_order(draw, cx.name, cx.definition);
    if matches!(cx.owner, Owner::SkyWorld)
        || cx
            .owner
            .entity()
            .is_some_and(|id| cx.world.background_entities.contains(&id))
    {
        draw.insert((
            bevy::camera::visibility::RenderLayers::layer(4),
            crate::sky::SkyDraw,
        ));
    }
    if matches!(
        cx.owner,
        Owner::World | Owner::Entity(_) | Owner::NpcWeapon(..)
    ) && !cx
        .owner
        .entity()
        .is_some_and(|id| cx.world.background_entities.contains(&id))
    {
        draw.insert((
            crate::visibility::PvsDraw::default(),
            DrawTriangles(cx.triangles),
        ));
    }
    if cx.definition.camera {
        draw.insert(crate::monitors::MonitorMaterial {
            name: cx.name.to_string(),
            animation: cx.definition.camera_animation.clone(),
            color: cx.definition.tint,
            color2: cx.definition.camera_color2,
        });
    }
    insert_layers(draw, cx);
    let two_texture = cx
        .definition
        .two_texture
        .as_ref()
        .zip(cx.two_textures.get(cx.name));
    if let Some((textures, frames)) = two_texture {
        let entity = cx.owner.entity();
        insert_two_textures(draw, (cx.world, entity), textures, frames.clone());
    }
}

/// What the proxies of an UnlitTwoTexture material run on.
pub(crate) fn insert_two_textures(
    draw: &mut EntityCommands,
    (world, entity): (&modkit_core::World, Option<usize>),
    textures: &crate::assets::TwoTexture,
    (base, second): (Vec<Handle<Image>>, Vec<Handle<Image>>),
) {
    let center = entity
        .and_then(|id| world.entities[id].get("model"))
        .and_then(|model| model.strip_prefix('*'))
        .and_then(|id| id.parse::<usize>().ok())
        .and_then(|id| world.brush_models.iter().find(|m| m.id == id))
        .map_or(glam::Vec3::ZERO, |model| (model.mins + model.maxs) * 0.5);
    draw.insert(crate::material_proxies::TwoTextureDraw {
        entity,
        center,
        frames: textures.frames.clone(),
        scroll: textures.scroll.clone(),
        base,
        second,
    });
}

pub(crate) fn insert_map_draw_components(
    draw: &mut EntityCommands,
    cx: &MapDrawContext,
    handle: &Handle<Mesh>,
    animation: Option<&AnimatedMesh>,
    meshes: (&mut Assets<Mesh>, &mut lod::SharedLevels),
) {
    let material = MaterialDraw {
        owner: cx.owner,
        name: cx.name,
        triangles: cx.triangles,
        definition: cx.definition,
        world: cx.world,
        two_textures: cx.two_textures,
    };
    insert_material_components(draw, &material);
    if let Owner::NpcWeapon(_, key) = cx.owner {
        draw.insert(NpcWeaponDraw(key.clone()));
    }
    if let Some(id) = cx.owner.entity() {
        insert_entity_draw(draw, cx, id, handle, animation, meshes);
    }
    if let Owner::Weapon(weapon) = cx.owner {
        draw.insert((
            WeaponMesh(weapon.clone()),
            bevy::camera::visibility::RenderLayers::layer(1),
            Visibility::Hidden,
        ));
        if let Some((skin0, skin1)) = cx.weapon_skins.get(weapon) {
            if skin1.contains(cx.name) {
                draw.insert(WeaponSkin(1));
            } else if skin0.contains(cx.name) {
                draw.insert(WeaponSkin(0));
            }
        }
    }
}

/// Where a lit model draw takes its light state: its entity (an NPC weapon is lit at its owner,
/// bone-merged entities sharing the light state) or the viewmodel, with the model asset and
/// scale.
pub(crate) fn lit_target(cx: &MapDrawContext) -> (Option<usize>, String, f32) {
    match cx.owner {
        Owner::Entity(id) | Owner::NpcWeapon(id, _) => {
            let instance = (cx.world.model_instances.iter()).find(|i| i.entity == Some(*id));
            (
                Some(*id),
                instance.map(|i| i.asset_key()).unwrap_or_default(),
                instance.map_or(1., |i| i.scale),
            )
        }
        Owner::Weapon(weapon) => (
            None,
            format!(
                "{}#0",
                cx.loaded.gameplay.weapons[weapon].viewmodel.to_lowercase()
            ),
            1.,
        ),
        Owner::World | Owner::SkyWorld => unreachable!("lit draws are model owned"),
    }
}
