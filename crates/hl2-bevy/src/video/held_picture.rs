//! A level change leaves the picture standing: the engine draws nothing between the two maps, so
//! the last frame of the old one, with the LOADING plaque in it, stays in the window until the
//! next map runs. That map is drawn into a new frame image meanwhile, out of sight, where its
//! pipelines compile.
use super::{GameFrame, PresentQuad, frame_image, present_pass::PresentMaterial};
use bevy::{
    asset::{Assets, Handle},
    image::Image,
    prelude::{Local, Query, Res, ResMut, Visibility, With},
    sprite_render::MeshMaterial2d,
};

/// Frames the plaque is drawn before the picture stands: the glyphs and materials the canvas asks
/// for reach the render world a frame or two later.
const PLAQUE_FRAMES: u8 = 4;

/// The standing picture of a level change.
#[derive(Default)]
pub(crate) struct Held {
    plaque_frames: u8,
    picture: Option<Handle<Image>>,
}

impl Held {
    /// One frame while a level is `changing` or the new map is still `starting` (its first think
    /// places the cameras and fades): takes the picture once the plaque is in it, drops it when
    /// the new map runs.
    fn step(
        &mut self,
        (changing, starting): (bool, bool),
        frame: &mut GameFrame,
        images: &mut Assets<Image>,
    ) {
        self.plaque_frames = if changing {
            self.plaque_frames.saturating_add(1)
        } else {
            0
        };
        if self.picture.is_none() {
            if self.plaque_frames > PLAQUE_FRAMES && frame.suspended == 0 {
                let next = images.add(frame_image(frame.resolution, frame.budget.nearest));
                self.picture = Some(std::mem::replace(&mut frame.image, next));
            }
        } else if !changing
            && !starting
            && let Some(old) = self.picture.take()
        {
            images.remove(&old);
        }
    }
}

/// Shows the standing picture in place of the game frame. Runs after `suspend_for_resize`, whose
/// new frame stays out of sight too.
pub(crate) fn hold_picture(
    (ui, game): (
        Option<Res<crate::ui_host::Console>>,
        Option<Res<crate::gameplay::Gameplay>>,
    ),
    frame: Option<ResMut<GameFrame>>,
    mut images: ResMut<Assets<Image>>,
    mut quads: Query<(&MeshMaterial2d<PresentMaterial>, &mut Visibility), With<PresentQuad>>,
    mut materials: ResMut<Assets<PresentMaterial>>,
    mut held: Local<Held>,
) {
    let changing = ui.is_some_and(|ui| ui.source.is_level_change());
    let (Some(mut frame), true) = (frame, changing || held.picture.is_some()) else {
        held.plaque_frames = 0;
        return;
    };
    let starting = game.is_some_and(|game| game.scene.logic_autos_pending());
    held.step((changing, starting), &mut frame, &mut images);
    let shown = held.picture.as_ref().unwrap_or(&frame.image);
    for (material, mut visibility) in &mut quads {
        if (materials.get(&material.0)).is_some_and(|m| m.frame != *shown)
            && let Some(mut material) = materials.get_mut(&material.0)
        {
            material.frame = shown.clone();
        }
        if held.picture.is_some() && *visibility == Visibility::Hidden {
            *visibility = Visibility::Inherited;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::UVec2;

    #[test]
    fn the_picture_stands_from_the_plaque_to_the_first_think_of_the_next_map() {
        let mut images = Assets::<Image>::default();
        let size = UVec2::new(64, 32);
        let old = images.add(frame_image(size, false));
        let mut frame = crate::video::tests::frame(size);
        frame.image = old.clone();
        let mut held = Held::default();
        for _ in 0..PLAQUE_FRAMES {
            held.step((true, false), &mut frame, &mut images);
            assert!(held.picture.is_none(), "the plaque is not in it yet");
        }
        held.step((true, false), &mut frame, &mut images);
        assert_eq!(held.picture.as_ref(), Some(&old));
        assert_ne!(frame.image, old, "the next map is drawn out of sight");
        let next = frame.image.clone();
        held.step((true, true), &mut frame, &mut images);
        held.step((false, true), &mut frame, &mut images);
        assert_eq!(held.picture.as_ref(), Some(&old), "still black behind it");
        held.step((false, false), &mut frame, &mut images);
        assert!(held.picture.is_none() && images.get(&old).is_none());
        assert_eq!(frame.image, next);
    }
}
