//! Where the driver gets out (`CBaseServerVehicle::GetExitAnimToUse`, `GetPassengerExitPoint`).

use glam::{Mat4, Vec3};
use modkit_core::{
    movement::{CollisionWorld, HULL_MAXS, HULL_MINS},
    World,
};
use source_assets::vehicle_models::VehicleModel;

use super::EYES;
use crate::{entities::Scene, physics, physics::Physics};

/// VEC_VIEW.
pub(super) const EYE_HEIGHT: Vec3 = Vec3::new(0., 0., 64.);

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Exit {
    /// With an animation, to these feet.
    Animated { name: String, feet: Vec3 },
    /// At once, beside the vehicle.
    Plain { feet: Vec3 },
}

impl Scene {
    /// The way out for a driver whose view is at `eye` toward `yaw` (degrees); none when he
    /// would stand in something everywhere.
    pub(super) fn find_exit(
        &self,
        world: &World,
        physics: &mut Physics,
        (id, model): (usize, &VehicleModel),
        (eye, yaw): (Vec3, f32),
    ) -> Option<Exit> {
        let animated = self.animated_exit(world, physics, (id, model), (eye, yaw));
        animated.or_else(|| {
            let feet = self.plain_exit(physics, id)?;
            Some(Exit::Plain { feet })
        })
    }

    /// Of the exits for a vehicle that lies as this one does, and that end on free ground in
    /// sight, the one nearest to where he looks. There is no way out into the air or deep
    /// water with these (`AllowMidairExit`).
    fn animated_exit(
        &self,
        world: &World,
        physics: &Physics,
        (id, model): (usize, &VehicleModel),
        (eye, yaw): (Vec3, f32),
    ) -> Option<Exit> {
        let upright = (self.states[id].rotation * Vec3::Z).z >= 0.;
        let ahead = physics::angles(Vec3::Y * yaw) * Vec3::X;
        let exits = model.exits.iter().filter(|(_, up)| *up == upright);
        let mut best: Option<(f32, Exit)> = None;
        for (name, _) in exits {
            let Some(end) = self.eyes_at_end(world, id, name) else {
                continue;
            };
            let end = end.w_axis.truncate();
            let toward = (end - eye).with_z(0.).normalize_or_zero().dot(ahead);
            if best.as_ref().is_some_and(|(before, _)| toward < *before) {
                continue;
            }
            let Some(feet) = ground_under(physics, end - EYE_HEIGHT) else {
                continue;
            };
            let sight = physics.filtered_ray(eye, feet + Vec3::Z, &|entity| entity != id);
            if sight.is_none() {
                let name = name.clone();
                best = Some((toward, Exit::Animated { name, feet }));
            }
        }
        best.map(|(_, exit)| exit)
    }

    /// Where a sequence leaves the driver's eyes, in the world.
    pub(super) fn eyes_at_end(&self, world: &World, id: usize, name: &str) -> Option<Mat4> {
        let instance = (world.model_instances.iter()).find(|i| i.entity == Some(id))?;
        let rig = world.rigs.get(&instance.asset_key())?;
        let name = name.to_lowercase();
        let last = rig.clips.get(&name)?.duration();
        let eyes = rig.attachment(EYES)?;
        let local = rig.attachment_matrix(&rig.matrices(&name, last), eyes)?;
        let state = &self.states[id];
        Some(Mat4::from_rotation_translation(state.rotation, state.origin) * local)
    }

    /// `plain_exit`, or `feet` when there is none.
    pub(super) fn plain_exit_or(&self, physics: &mut Physics, id: usize, feet: Vec3) -> Vec3 {
        self.plain_exit(physics, id).unwrap_or(feet)
    }

    /// Left, right, in front, behind, and at last above. The vehicle itself is not in the way.
    fn plain_exit(&self, physics: &mut Physics, id: usize) -> Option<Vec3> {
        let state = &self.states[id];
        let start = state.origin + Vec3::Z * 12.;
        let sides = [(90., 90.), (-90., 90.), (0., 100.), (180., 170.)];
        let sides = sides.map(|(yaw, distance)| {
            start + physics::angles(Vec3::Y * yaw) * state.rotation * Vec3::Y * distance
        });
        let (mins, maxs) = physics.entity_world_bounds(id)?;
        let center = (mins + maxs) * 0.5;
        physics.without_entity(id, |physics| {
            let free = |end: &Vec3| {
                let way = physics.trace_hull(start, *end, HULL_MINS, HULL_MAXS);
                way.fraction >= 1. && !way.start_solid
            };
            sides.into_iter().find(free).or_else(|| {
                let top = center.with_z(maxs.z + 50.);
                let way = physics.trace_hull(center, top, HULL_MINS, HULL_MAXS);
                (!way.start_solid).then_some(top)
            })
        })
    }
}

/// The ground 64 units around `feet`, if the player can stand there: a flat hull finds it, a
/// standing one whether he fits.
fn ground_under(physics: &Physics, feet: Vec3) -> Option<Vec3> {
    let reach = Vec3::Z * 64.;
    let flat = HULL_MAXS.with_z(1.);
    let down = physics.trace_hull(feet + reach, feet - reach, HULL_MINS, flat);
    if down.all_solid || down.fraction >= 1. {
        return None;
    }
    let at = feet + reach * (1. - 2. * down.fraction);
    let standing = physics.trace_hull(at, at, HULL_MINS, HULL_MAXS);
    (!standing.start_solid).then_some(at)
}
