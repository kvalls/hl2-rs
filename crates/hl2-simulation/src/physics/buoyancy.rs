//! What floats. Facts of the installed vphysics.dll (private analysis; the buoyancy controller
//! 10071b20, its parameters 10013a60 and 10013e40, an object's ratio 100194d0): water pushes a body
//! up with the weight of what its hull displaces there, times how dense the body is (mass over
//! volume) against its material. So a crate lies as deep as its material would, whatever it weighs.
//! The drag is this module's own shape of the library's: half the density, a factor (0.01 against a
//! surface, 0.05 along it), the area and the speed squared. Not done: currents, splashes.
use super::{waters::Waters, Physics, SCALE};
use glam::Vec3;
use modkit_core::Liquid;
use rapier3d::prelude::{ColliderHandle, ColliderSet, Pose, RigidBody, RigidBodyHandle};
use std::collections::{BTreeMap, HashMap};

/// Against a surface (the `damping` vbsp writes for every water) and along it.
const DRAG: [f32; 2] = [0.01, 0.05];
/// An object counts as at least 5 cubic inches.
const LEAST_VOLUME: f32 = 5. * SCALE * SCALE * SCALE;

/// Everything about floating that lasts: the density of each material, the hulls of the bodies that
/// were in water, whether the water itself moved.
#[derive(Default)]
pub(super) struct Floating {
    densities: BTreeMap<String, f32>,
    /// None: water does nothing to it.
    hulls: HashMap<RigidBodyHandle, Option<Hull>>,
}

struct Hull {
    /// In the body's own space, seen from outside counterclockwise.
    triangles: Vec<[Vec3; 3]>,
    /// The body's density over its material's.
    ratio: f32,
}

/// What water does to a body in one step.
#[derive(Debug, Default)]
struct Push {
    volume: f32,
    /// The displaced water's middle times its volume.
    moment: Vec3,
    drag: Vec3,
    turn: Vec3,
}

impl Floating {
    pub(super) fn new(world: &modkit_core::World) -> Self {
        let materials = world.surface_materials.iter();
        Self {
            densities: materials
                .map(|(name, m)| (name.clone(), m.density))
                .collect(),
            hulls: HashMap::new(),
        }
    }

    /// Water leaves this body alone from now on.
    pub(super) fn sinks(&mut self, body: RigidBodyHandle) {
        self.hulls.insert(body, None);
    }

    fn density(&self, liquid: Liquid) -> f32 {
        let name = match liquid {
            Liquid::Water => "water",
            Liquid::Slime => "slime",
        };
        self.densities.get(name).copied().unwrap_or(1000.)
    }
}

/// The parts of a triangle under `surface`, up to two.
fn under(triangle: [Vec3; 3], surface: f32) -> impl Iterator<Item = [Vec3; 3]> {
    let mut corners = [Vec3::ZERO; 4];
    let mut count = 0;
    let mut add = |at: Vec3| {
        corners[count] = at;
        count += 1;
    };
    for (i, a) in triangle.into_iter().enumerate() {
        let b = triangle[(i + 1) % 3];
        if a.z < surface {
            add(a);
        }
        if (a.z < surface) != (b.z < surface) {
            add(a.lerp(b, (surface - a.z) / (b.z - a.z)));
        }
    }
    (2..count).map(move |i| [corners[0], corners[i - 1], corners[i]])
}

/// Twice a sixth of the space between a triangle and `apex`, and its middle.
fn cone([a, b, c]: [Vec3; 3], apex: Vec3) -> (f32, Vec3) {
    let volume = (a - apex).dot((b - a).cross(c - a)) / 6.;
    (volume, (a + b + c + apex) / 4.)
}

impl Hull {
    fn of(
        physics: (&RigidBody, &ColliderSet),
        density_of: impl Fn(ColliderHandle) -> f32,
    ) -> Option<Self> {
        let (body, colliders) = physics;
        let mut triangles = Vec::new();
        for handle in body.colliders() {
            let collider = colliders.get(*handle)?;
            let place = collider.position_wrt_parent().copied();
            let place = place.unwrap_or_else(Pose::identity);
            let shape = collider.shape();
            let (points, faces) = if let Some(hull) = shape.as_convex_polyhedron() {
                hull.to_trimesh()
            } else if let Some(cuboid) = shape.as_cuboid() {
                cuboid.to_trimesh()
            } else {
                shape.as_ball()?.to_trimesh(10, 10)
            };
            let corner = |i: u32| place * points[i as usize];
            triangles.extend(faces.iter().map(|face| face.map(corner)));
        }
        let volume: f32 = triangles.iter().map(|t| cone(*t, Vec3::ZERO).0).sum();
        let material = density_of(*body.colliders().first()?);
        (volume > 0. && material > 0.).then(|| Self {
            triangles,
            ratio: body.mass() / volume.max(LEAST_VOLUME) / material,
        })
    }

    fn push(&self, body: &RigidBody, surface: f32) -> Push {
        let place = *body.position();
        let middle = body.center_of_mass();
        // A cone from the surface: what closes the hull there adds nothing.
        let apex = Vec3::new(middle.x, middle.y, surface);
        let mut push = Push::default();
        for triangle in &self.triangles {
            for part in under(triangle.map(|corner| place * corner), surface) {
                let (volume, center) = cone(part, apex);
                push.volume += volume;
                push.moment += center * volume;
                let [a, b, c] = part;
                let face = (b - a).cross(c - a) / 2.;
                let at = (a + b + c) / 3.;
                let speed = body.velocity_at_point(at);
                let out = face.normalize_or_zero();
                let into = speed.dot(out);
                let along = speed - out * into;
                let drag = out * into.max(0.) * into * DRAG[0] + along * along.length() * DRAG[1];
                let drag = -drag * face.length() / 2.;
                push.drag += drag;
                push.turn += (at - middle).cross(drag);
            }
        }
        push
    }
}

/// Where the water's surface is over the lowest part of a body, in metres, and what it is.
fn surface_over(
    body: &RigidBody,
    colliders: &ColliderSet,
    waters: &Waters,
) -> Option<(f32, Liquid)> {
    let boxes = body.colliders().iter().filter_map(|c| colliders.get(*c));
    let lowest = boxes.map(|c| c.compute_aabb().mins.z).reduce(f32::min)?;
    let middle = body.center_of_mass();
    let at = Vec3::new(middle.x, middle.y, lowest) / SCALE + Vec3::Z;
    let liquid = waters.at(at)?;
    Some(((at.z + waters.depth(at)) * SCALE, liquid))
}

impl Physics {
    /// Lets the water of the map act on whatever is in it, for one step.
    pub(super) fn float(&mut self, gravity: Vec3, dt: f32) {
        if self.waters.is_empty() {
            return;
        }
        let moved = self.waters.take_moved();
        let player = self.player_shadow.map(|(handle, _)| handle);
        let (colliders, materials) = (&self.colliders, &self.collider_materials);
        let mut hulls = std::mem::take(&mut self.floating.hulls);
        hulls.retain(|handle, _| self.bodies.contains(*handle));
        for (handle, body) in self.bodies.iter_mut() {
            let rests = body.is_sleeping() && !moved;
            if rests || !body.is_dynamic() || !body.is_enabled() || Some(handle) == player {
                continue;
            }
            let Some((surface, liquid)) = surface_over(body, colliders, &self.waters) else {
                continue;
            };
            let hull = hulls.entry(handle).or_insert_with(|| {
                Hull::of((body, colliders), |collider| {
                    let name = materials.get(&collider).map_or("default", String::as_str);
                    let densities = &self.floating.densities;
                    densities.get(name).copied().unwrap_or(2000.)
                })
            });
            let Some(hull) = hull else { continue };
            let push = hull.push(body, surface);
            if push.volume <= 0. {
                continue;
            }
            let density = self.floating.density(liquid) * hull.ratio;
            let lift = -gravity * density * push.volume * dt;
            let arm = push.moment / push.volume - body.center_of_mass();
            let drag = density * dt;
            body.apply_impulse(lift + push.drag * drag, moved);
            body.apply_torque_impulse(arm.cross(lift) + push.turn * drag, moved);
        }
        self.floating.hulls = hulls;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::waters::tests::pool;
    use rapier3d::prelude::{ColliderBuilder, RigidBodyBuilder};

    /// A box of 20 units let go at the surface (0) of a pool 40 deep that has no floor, made of
    /// something as dense as given, weighing `mass`; where its middle is after `seconds`.
    fn drop_box(density: f32, mass: f32, seconds: f32) -> (Physics, RigidBodyHandle) {
        let mut world = pool();
        let material = modkit_core::SurfaceMaterial {
            density,
            ..Default::default()
        };
        world.surface_materials.insert("stuff".into(), material);
        let mut physics = Physics::new(&world);
        let body = RigidBodyBuilder::dynamic().translation(Vec3::new(3., 5., 2.) * SCALE);
        let body = physics.bodies.insert(body);
        let half = 10. * SCALE;
        let collider = ColliderBuilder::cuboid(half, half, half).mass(mass);
        let bodies = &mut physics.bodies;
        let collider = physics.colliders.insert_with_parent(collider, body, bodies);
        physics.collider_materials.insert(collider, "stuff".into());
        for _ in 0..(seconds / 0.015) as usize {
            physics.tick(0.015);
        }
        (physics, body)
    }

    #[test]
    fn a_box_lies_as_deep_as_its_material_whatever_it_weighs() {
        for (density, mass) in [(500., 5.), (500., 50.), (800., 20.)] {
            let (physics, body) = drop_box(density, mass, 40.);
            let at = physics.bodies[body].center_of_mass().z / SCALE;
            // Its middle is this much over the water: half at 500, 6 under it at 800.
            let expected = 10. - 20. * density / 1000.;
            assert!((at - expected).abs() < 1.5, "{density} {mass}: {at}");
        }
        let (physics, body) = drop_box(7000., 20., 3.);
        assert!(
            physics.bodies[body].center_of_mass().z / SCALE < -20.,
            "iron"
        );
        // A boat that carries itself.
        let (mut physics, body) = drop_box(500., 20., 0.);
        physics.floating.sinks(body);
        (0..200).for_each(|_| physics.tick(0.015));
        assert!(physics.bodies[body].center_of_mass().z / SCALE < -20.);
    }

    #[test]
    fn rising_water_lifts_what_sleeps_on_it() {
        let (mut physics, body) = drop_box(500., 20., 10.);
        physics.bodies[body].sleep();
        for tick in 1..=600 {
            let at = Vec3::new(0., 0., -20. + tick as f32 * 0.1);
            physics.waters.put(0, at, true);
            physics.tick(0.015);
        }
        let at = physics.bodies[body].center_of_mass().z / SCALE;
        assert!((at - 60.).abs() < 4., "{at}");
    }

    #[test]
    fn a_triangle_is_cut_at_the_surface() {
        let triangle = [Vec3::ZERO, Vec3::X * 2., Vec3::Z * 2.];
        let area = |part: [Vec3; 3]| (part[1] - part[0]).cross(part[2] - part[0]).length() / 2.;
        let total: f32 = under(triangle, 1.).map(area).sum();
        assert!((total - 1.5).abs() < 1e-5);
        assert_eq!(under(triangle, 0.).count(), 0);
        assert_eq!(under(triangle, 3.).count(), 1);
    }
}
