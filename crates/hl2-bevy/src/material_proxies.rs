//! Prepared brush material resources; frame updates perform no asset I/O.
use crate::{gameplay::Gameplay, rendering::SourceMaterial, simulation::Simulation};
use bevy::prelude::*;

#[derive(Component)]
pub struct TwoTextureDraw {
    pub entity: Option<usize>,
    pub center: glam::Vec3,
    pub frames: source_assets::proximity_material::Frames,
    pub scroll: source_assets::monitor_material::Animation,
    pub base: Vec<Handle<Image>>,
    pub second: Vec<Handle<Image>>,
}
/// A single texture whose frame a `material_modify_control` sets, on this model.
#[derive(Component)]
pub struct ModifiedFrames {
    pub model: usize,
    pub material: String,
    pub frames: Vec<Handle<Image>>,
}
/// The frame that the map has set for this material on this model.
fn chosen<'a>(
    game: &Gameplay,
    (model, material): (usize, &str),
    frames: &'a [Handle<Image>],
) -> Option<&'a Handle<Image>> {
    let frame = game.scene.parts.material_frames.of(model, material)?;
    frames.get(frame).or(frames.last())
}

/// Shows the frames that the map has set.
pub fn present_modified(
    game: Res<Gameplay>,
    draws: Query<(&ModifiedFrames, &MeshMaterial3d<SourceMaterial>)>,
    mut materials: ResMut<Assets<SourceMaterial>>,
) {
    for (modified, handle) in &draws {
        let Some(frame) = chosen(
            &game,
            (modified.model, &modified.material),
            &modified.frames,
        ) else {
            continue;
        };
        let changed = materials.get(&handle.0).is_some_and(|m| m.base != *frame);
        if changed && let Some(mut m) = materials.get_mut(&handle.0) {
            m.base = frame.clone();
        }
    }
}

pub fn present(
    game: Res<Gameplay>,
    sim: Res<Simulation>,
    draws: Query<(
        &TwoTextureDraw,
        &Name,
        &MeshMaterial3d<SourceMaterial>,
        &bevy::camera::visibility::ViewVisibility,
    )>,
    mut materials: ResMut<Assets<SourceMaterial>>,
    mut slots: ResMut<crate::material_slots::MaterialSlots>,
) {
    slots.set_clock(game.scene.time);
    let eye = glam::Vec3::from_array(sim.eye().to_array());
    let player_center = eye - glam::Vec3::Z * sim.player.eye_height
        + glam::Vec3::Z * if sim.player.crouched { 18. } else { 36. };
    for (draw, name, handle, visibility) in &draws {
        let center = draw
            .entity
            .and_then(|id| game.scene.states.get(id))
            .map_or(draw.center, |s| s.origin + s.rotation * draw.center);
        let frames = draw.frames.sample(
            center.distance(player_center),
            game.scene.time as f32,
            [draw.base.len(), draw.second.len()],
        );
        let set = (draw.entity).and_then(|id| chosen(&game, (id, name.as_str()), &draw.base));
        let base = set.unwrap_or(&draw.base[frames[0]]);
        let (_, uv) = draw.scroll.sample([1.; 3], game.scene.time as f32);
        let secondary_uv = Mat3::from_cols(
            Vec3::new(uv[0][0], uv[1][0], 0.),
            Vec3::new(uv[0][1], uv[1][1], 0.),
            Vec3::new(uv[0][2], uv[1][2], 1.),
        );
        // Texture frames are bind-group resources and change the material; the scroll runs
        // every frame and goes through the material's slot.
        // A frame change rebuilds the material's bind group: only for a draw seen last frame
        // (one frame late when it comes into view).
        if visibility.get()
            && materials
                .get(&handle.0)
                .is_some_and(|m| m.base != *base || m.iris != draw.second[frames[1]])
            && let Some(mut m) = materials.get_mut(&handle.0)
        {
            m.base = base.clone();
            m.iris = draw.second[frames[1]].clone();
        }
        slots.write(
            &mut materials,
            &handle.0,
            crate::material_slots::Animated::Transform(secondary_uv),
        );
    }
}

/// Each two-texture draw's frames and texture transform (run reports).
pub fn report<'a>(
    draws: impl Iterator<
        Item = (
            &'a bevy::ecs::name::Name,
            &'a TwoTextureDraw,
            &'a bevy::pbr::MeshMaterial3d<crate::rendering::SourceMaterial>,
        ),
    >,
    (materials, slots): (
        &bevy::asset::Assets<crate::rendering::SourceMaterial>,
        &crate::material_slots::MaterialSlots,
    ),
    time: f64,
) -> serde_json::Value {
    let entries: Vec<_> = draws
        .filter_map(|(name, draw, handle)| {
            let material = materials.get(&handle.0)?;
            let (_, secondary_uv) = slots.values(material, handle.0.id());
            Some(
                serde_json::json!({"name":name.as_str(),"entity":draw.entity,
                "base_frames":draw.base.len(),"second_frames":draw.second.len(),
                "base_frame":draw.base.iter().position(|h|h==&material.base),
                "second_frame":draw.second.iter().position(|h|h==&material.iris),
                "secondary_uv":secondary_uv.to_cols_array(),"time":time}),
            )
        })
        .collect();
    serde_json::json!(entries)
}

/// A draw whose generic material steps through its `$basetexture` flipbook
/// ([`crate::assets::flipbook`]): every frame's texture, frame 0 first.
#[derive(Component)]
pub struct FlipbookDraw {
    pub rate: f32,
    pub frames: Vec<Handle<Image>>,
    /// The envmap mask is the base itself (Refract's normal map) and steps with it.
    pub mask: bool,
}

/// A draw, the name of its material and the entity it belongs to.
type NamedDraw<'a> = (Entity, &'a Name, Option<&'a crate::rendering::SourceEntity>);

/// Tags new draws of flipbook materials. Every draw is named after its material, so one system
/// covers map, late-loaded and template draws alike.
pub fn tag_flipbooks(
    mut commands: Commands,
    cache: Option<Res<crate::rendering::model_cache::ModelCache>>,
    draws: Query<NamedDraw, Added<MeshMaterial3d<SourceMaterial>>>,
) {
    let Some(cache) = cache else { return };
    for (entity, name, model) in &draws {
        let Some(definition) = cache.definitions.get(name.as_str()) else {
            continue;
        };
        let (Some(flipbook), Some((base_key, _)), Some(path)) = (
            definition.flipbook.as_ref().filter(|f| f.count > 1),
            definition.base_key(),
            definition.base_path.as_deref(),
        ) else {
            continue;
        };
        let frames = (0..flipbook.count)
            .map(|i| match i {
                0 => cache.textures.get(&base_key).cloned(),
                i => cache
                    .textures
                    .get(&crate::assets::flipbook::Flipbook::key(&base_key, i))
                    .cloned(),
            })
            .collect::<Option<Vec<_>>>();
        let Some(frames) = frames else { continue };
        if flipbook.modified {
            if let Some(model) = model {
                commands.entity(entity).insert(ModifiedFrames {
                    model: model.0,
                    material: name.as_str().to_owned(),
                    frames,
                });
            }
        } else {
            commands.entity(entity).insert(FlipbookDraw {
                rate: flipbook.rate,
                frames,
                mask: definition.envmap_mask_path.as_deref() == Some(path),
            });
        }
    }
}

/// Shows each visible flipbook draw's frame trunc(rate · time) mod frames on the scene clock. A
/// frame change rebuilds the material's bind group, so draws out of view keep their frame (one
/// frame late when they come into view).
pub fn present_flipbooks(
    game: Res<Gameplay>,
    draws: Query<(
        &FlipbookDraw,
        &MeshMaterial3d<SourceMaterial>,
        &bevy::camera::visibility::ViewVisibility,
    )>,
    mut materials: ResMut<Assets<SourceMaterial>>,
) {
    let time = game.scene.time as f32;
    for (draw, handle, visibility) in &draws {
        let frame = source_assets::animated_texture::AnimatedTexture::frame(
            draw.rate,
            time,
            draw.frames.len(),
        );
        if visibility.get()
            && materials
                .get(&handle.0)
                .is_some_and(|m| draw.changes(m, frame))
            && let Some(mut m) = materials.get_mut(&handle.0)
        {
            draw.show(&mut m, frame);
        }
    }
}

impl FlipbookDraw {
    /// Whether showing `frame` changes `material` (only a change rebuilds its bind group).
    fn changes(&self, material: &SourceMaterial, frame: usize) -> bool {
        material.base != self.frames[frame]
    }
    /// Binds `frame` as the base, and as the envmap mask when that is the base.
    fn show(&self, material: &mut SourceMaterial, frame: usize) {
        material.base = self.frames[frame].clone();
        if self.mask {
            material.envmap_mask = self.frames[frame].clone();
        }
    }
}

/// Each flipbook draw's frame (run reports).
pub fn flipbook_report<'a>(
    draws: impl Iterator<
        Item = (
            &'a bevy::ecs::name::Name,
            &'a FlipbookDraw,
            &'a MeshMaterial3d<SourceMaterial>,
        ),
    >,
    materials: &Assets<SourceMaterial>,
    time: f64,
) -> serde_json::Value {
    let entries: Vec<_> = draws
        .filter_map(|(name, draw, handle)| {
            let material = materials.get(&handle.0)?;
            Some(serde_json::json!({"name":name.as_str(),"rate":draw.rate,
                "frames":draw.frames.len(),
                "frame":draw.frames.iter().position(|h|h==&material.base),"time":time}))
        })
        .collect();
    serde_json::json!(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refract_flipbook_steps_its_envmap_mask_with_the_normal_map() {
        let mut images = Assets::<Image>::default();
        let frames: Vec<_> = (0..3).map(|_| images.add(Image::default())).collect();
        let mut material = SourceMaterial {
            base: frames[0].clone(),
            envmap_mask: frames[0].clone(),
            ..Default::default()
        };
        let mut draw = FlipbookDraw {
            rate: 29.,
            frames: frames.clone(),
            mask: true,
        };
        assert!(!draw.changes(&material, 0));
        assert!(draw.changes(&material, 2));
        draw.show(&mut material, 2);
        assert_eq!(
            (&material.base, &material.envmap_mask),
            (&frames[2], &frames[2])
        );
        draw.mask = false;
        let plain_mask = material.envmap_mask.clone();
        draw.show(&mut material, 1);
        assert_eq!(
            (&material.base, &material.envmap_mask),
            (&frames[1], &plain_mask)
        );
    }
}
