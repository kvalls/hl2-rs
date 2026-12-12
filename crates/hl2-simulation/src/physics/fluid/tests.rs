use super::*;
use modkit_core::World;
use rapier3d::prelude::{ColliderBuilder, RigidBodyBuilder};

/// A `half`-unit cube of `mass` kg whose centre starts at `z`, tilted by `roll` degrees.
fn cube(physics: &mut Physics, mass: f32, half: f32, z: f32, roll: f32) -> RigidBodyHandle {
    let body = RigidBodyBuilder::dynamic()
        .translation(Vec3::new(0., 0., z) * SCALE)
        .rotation(Vec3::X * roll.to_radians())
        .build();
    let handle = physics.bodies.insert(body);
    let h = half * SCALE;
    let collider = ColliderBuilder::cuboid(h, h, h).mass(mass).build();
    physics
        .colliders
        .insert_with_parent(collider, handle, &mut physics.bodies);
    handle
}

/// Steps `seconds` with the water surface at z 0 (no floor: a body that sinks keeps sinking).
fn float(physics: &mut Physics, handle: RigidBodyHandle, seconds: f32) {
    let shape = BodyShape::of(&physics.bodies[handle], &physics.colliders).unwrap();
    for _ in 0..(seconds / 0.015) as usize {
        let z = physics.bodies[handle].translation().z / SCALE;
        let immersed = Immersed {
            body: handle,
            surface: 0.,
            shape,
        };
        if z < 64. {
            physics.apply_fluids(&[immersed], 0.015);
        }
        physics.tick(0.015);
    }
}

#[test]
fn a_light_crate_floats_at_its_archimedes_depth_and_settles() {
    let mut physics = Physics::new(&World::default());
    // 30 kg, 32 units across: 0.537 m^3, so it floats 30 / (1000 x 0.661 m^2) = 1.79 deep.
    let handle = cube(&mut physics, 30., 16., 40., 0.);
    float(&mut physics, handle, 6.);
    let body = &physics.bodies[handle];
    let depth = 16. - body.translation().z / SCALE;
    assert!((depth - 1.79).abs() < 0.6, "draft {depth}");
    assert!(
        body.linvel().length() / SCALE < 2.,
        "still bobbing: {}",
        body.linvel()
    );
}

#[test]
fn a_dense_block_sinks_and_water_drag_bounds_its_speed() {
    let mut physics = Physics::new(&World::default());
    // 1200 kg in 0.537 m^3: denser than water.
    let handle = cube(&mut physics, 1200., 16., 0., 0.);
    float(&mut physics, handle, 3.);
    let body = &physics.bodies[handle];
    assert!(
        body.translation().z / SCALE < -100.,
        "sank: {}",
        body.translation()
    );
    let speed = body.linvel().length() / SCALE;
    // Free fall for 3 s would be 1800 u/s; net weight 55% of gravity under drag stays slow.
    assert!(speed < 400., "terminal speed {speed}");
}

#[test]
fn a_tilted_crate_rights_itself() {
    let mut physics = Physics::new(&World::default());
    let handle = cube(&mut physics, 30., 16., 14., 30.);
    float(&mut physics, handle, 6.);
    let up = physics.bodies[handle].rotation() * Vec3::Z;
    let tilt = up.dot(Vec3::Z).clamp(-1., 1.).acos().to_degrees();
    // A cube floats stably on any face: from 30 degrees to within a few of one (the
    // coarse grid lets it sleep slightly off level).
    let off_face = tilt.min((90. - tilt).abs()).min((180. - tilt).abs());
    assert!(off_face < 8., "tilt {tilt}");
}

#[test]
fn entry_damping_slows_a_falling_body_and_its_spin() {
    let mut physics = Physics::new(&World::default());
    let handle = cube(&mut physics, 30., 16., 0., 0.);
    physics.bodies[handle].set_linvel(Vec3::new(0., 0., -400.) * SCALE, true);
    physics.bodies[handle].set_angvel(Vec3::new(2., 0., 0.), true);
    // The drag geometry is built by a step.
    physics.tick(0.015);
    let (v, w) = (
        physics.bodies[handle].linvel(),
        physics.bodies[handle].angvel(),
    );
    physics.fluid_entry_damping(handle, 0.015);
    let body = &physics.bodies[handle];
    assert!(
        body.linvel().length() < v.length() * 0.9,
        "{v} -> {}",
        body.linvel()
    );
    assert!(
        body.angvel().length() < w.length(),
        "{w} -> {}",
        body.angvel()
    );
    // Rising bodies keep their speed.
    physics.bodies[handle].set_linvel(Vec3::new(0., 0., 100.) * SCALE, true);
    physics.fluid_entry_damping(handle, 0.015);
    assert!((physics.bodies[handle].linvel().z / SCALE - 100.).abs() < 1e-3);
}
