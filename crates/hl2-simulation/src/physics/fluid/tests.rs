use super::*;
use glam::Vec2;
use modkit_core::World;
use rapier3d::prelude::{ColliderBuilder, RigidBodyBuilder};
use std::sync::Arc;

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
fn float(physics: &mut Physics, handle: RigidBodyHandle, seconds: f32, density: Option<f32>) {
    let shape = BodyShape::of(&physics.bodies[handle], &physics.colliders, density)
        .map(Arc::new)
        .unwrap();
    for _ in 0..(seconds / 0.015) as usize {
        let z = physics.bodies[handle].translation().z / SCALE;
        let immersed = Immersed {
            body: handle,
            surface: 0.,
            shape: shape.clone(),
        };
        if z < 64. {
            physics.apply_fluids(std::slice::from_ref(&immersed), 0.015);
        }
        physics.tick(0.015);
    }
}

#[test]
fn a_light_crate_floats_at_its_archimedes_depth_and_settles() {
    let mut physics = Physics::new(&World::default());
    // 30 kg, 32 units across: 0.537 m^3, so it floats 30 / (1000 x 0.661 m^2) = 1.79 deep.
    let handle = cube(&mut physics, 30., 16., 40., 0.);
    float(&mut physics, handle, 60., None);
    let body = &physics.bodies[handle];
    let depth = 16. - body.translation().z / SCALE;
    assert!((depth - 1.79).abs() < 0.6, "draft {depth}");
    assert!(
        body.linvel().length() / SCALE < 20.,
        "still bobbing: {}",
        body.linvel()
    );
}

#[test]
fn a_dense_block_sinks_and_water_drag_bounds_its_speed() {
    let mut physics = Physics::new(&World::default());
    // 1200 kg in 0.537 m^3: denser than water.
    let handle = cube(&mut physics, 1200., 16., 0., 0.);
    float(&mut physics, handle, 3., None);
    let body = &physics.bodies[handle];
    assert!(
        body.translation().z / SCALE < -100.,
        "sank: {}",
        body.translation()
    );
    let speed = body.linvel().length() / SCALE;
    // Its net weight is 45% of gravity: 810 u/s after 3 s without drag, which holds it near 540.
    assert!((450. ..560.).contains(&speed), "terminal speed {speed}");
}

#[test]
fn a_tilted_crate_rights_itself() {
    let mut physics = Physics::new(&World::default());
    let handle = cube(&mut physics, 30., 16., 14., 30.);
    float(&mut physics, handle, 10., None);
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

fn plank(physics: &mut Physics, mass: f32, half: Vec3, z: f32) -> RigidBodyHandle {
    let body = RigidBodyBuilder::dynamic()
        .translation(Vec3::new(0., 0., z) * SCALE)
        .build();
    let handle = physics.bodies.insert(body);
    let h = half * SCALE;
    let collider = ColliderBuilder::cuboid(h.x, h.y, h.z).mass(mass).build();
    physics
        .colliders
        .insert_with_parent(collider, handle, &mut physics.bodies);
    handle
}

/// Steps `seconds`; the mean height (units) and the mean world-up in the body's frame over the
/// second half, as a body bobs for a long time.
fn step_with_player_weight(
    physics: &mut Physics,
    handle: RigidBodyHandle,
    seconds: f32,
    feet_offset: Option<Vec2>,
    density: Option<f32>,
    half_z: f32,
) -> (f32, Vec3) {
    let steps = (seconds / 0.015) as usize;
    let (mut height, mut lean) = (0., Vec3::ZERO);
    let shape = BodyShape::of(&physics.bodies[handle], &physics.colliders, density)
        .map(Arc::new)
        .unwrap();
    for step in 0..steps {
        let immersed = Immersed {
            body: handle,
            surface: 0.,
            shape: shape.clone(),
        };
        physics.apply_fluids(std::slice::from_ref(&immersed), 0.015);
        if let Some(offset) = feet_offset {
            let pos = physics.bodies[handle].translation() / SCALE;
            let feet = Vec3::new(offset.x, offset.y, pos.z + half_z);
            physics.apply_player_floating_weight(feet, true, 0.015);
        }
        physics.tick(0.015);
        if step >= steps / 2 {
            let body = &physics.bodies[handle];
            height += body.translation().z / SCALE;
            lean += body.rotation().inverse() * Vec3::Z;
        }
    }
    let samples = (steps - steps / 2) as f32;
    (height / samples, lean / samples)
}

#[test]
fn floating_plank_sinks_under_centered_player_weight_proportional_to_buoyancy() {
    let mut heavy_phys = Physics::new(&World::default());
    let wide = plank(&mut heavy_phys, 40., Vec3::new(36., 36., 6.), 0.);
    let (unloaded_wide, _) = step_with_player_weight(&mut heavy_phys, wide, 20., None, None, 6.);
    let (loaded_wide, _) =
        step_with_player_weight(&mut heavy_phys, wide, 20., Some(Vec2::ZERO), None, 6.);
    let sink_wide = unloaded_wide - loaded_wide;

    let mut light_phys = Physics::new(&World::default());
    let small = plank(&mut light_phys, 40., Vec3::new(20., 20., 6.), 0.);
    let (unloaded_small, _) = step_with_player_weight(&mut light_phys, small, 20., None, None, 6.);
    let (loaded_small, _) =
        step_with_player_weight(&mut light_phys, small, 20., Some(Vec2::ZERO), None, 6.);
    let sink_small = unloaded_small - loaded_small;

    assert!(sink_wide > 1., "wide plank sank {sink_wide}");
    assert!(
        sink_small > sink_wide,
        "smaller plank with less buoyancy sank {sink_small} vs {sink_wide}"
    );
}

#[test]
fn floating_plank_tilts_toward_off_center_player_weight() {
    let mut physics = Physics::new(&World::default());
    let handle = plank(&mut physics, 40., Vec3::new(36., 24., 6.), 0.);
    step_with_player_weight(&mut physics, handle, 2., None, None, 6.);
    let off_center = Some(Vec2::new(26., 0.));
    let (_, lean) = step_with_player_weight(&mut physics, handle, 1.5, off_center, None, 6.);
    assert!(
        lean.x < -0.05,
        "expected +X edge to dip under player weight, up in the plank's frame = {lean}"
    );
}

#[test]
fn retail_surfaceprop_density_sinks_pallet_under_player_and_keeps_boat_afloat() {
    // Wood pallet (20 kg, density 700 -> 28.6 kg max lift): floats unloaded, sinks under 85 kg player.
    let mut pallet_phys = Physics::new(&World::default());
    let pallet = plank(&mut pallet_phys, 20., Vec3::new(24., 24., 3.), 0.);
    step_with_player_weight(&mut pallet_phys, pallet, 3., None, Some(700.), 3.);
    let unloaded = pallet_phys.bodies[pallet].translation().z / SCALE;
    assert!(unloaded > -3., "unloaded pallet sank: {unloaded}");
    step_with_player_weight(
        &mut pallet_phys,
        pallet,
        3.,
        Some(Vec2::ZERO),
        Some(700.),
        3.,
    );
    let loaded = pallet_phys.bodies[pallet].translation().z / SCALE;
    assert!(
        loaded < -30.,
        "pallet failed to sink under player: {loaded}"
    );

    // Boat (250 kg, density 700 -> 357 kg max lift): floats and supports 85 kg player with tilt.
    let mut boat_phys = Physics::new(&World::default());
    let boat = plank(&mut boat_phys, 250., Vec3::new(36., 72., 12.), 0.);
    let (boat_unloaded, _) =
        step_with_player_weight(&mut boat_phys, boat, 20., None, Some(700.), 12.);
    assert!(boat_unloaded > -8., "boat unloaded z {boat_unloaded}");
    let (boat_loaded, lean) = step_with_player_weight(
        &mut boat_phys,
        boat,
        20.,
        Some(Vec2::new(0., 40.)),
        Some(700.),
        12.,
    );
    assert!(
        boat_loaded > -16. && boat_loaded < boat_unloaded,
        "boat z unloaded={boat_unloaded} loaded={boat_loaded}"
    );
    assert!(lean.y < -0.02, "boat should tilt toward stern load: {lean}");
}

#[test]
fn metal_barrel_sinks_while_floating_metal_barrel_floats_and_held_body_is_skipped() {
    let mut solid_phys = Physics::new(&World::default());
    let solid = plank(&mut solid_phys, 30., Vec3::new(14., 14., 22.), 0.);
    float(&mut solid_phys, solid, 3., Some(2700.));
    let solid_z = solid_phys.bodies[solid].translation().z / SCALE;
    let solid_vz = solid_phys.bodies[solid].linvel().z / SCALE;
    assert!(
        solid_z < -25. && solid_vz < -5.,
        "solid barrel should keep sinking: z={solid_z} vz={solid_vz}"
    );

    let mut buoyant_phys = Physics::new(&World::default());
    let buoyant = plank(&mut buoyant_phys, 35., Vec3::new(14., 14., 22.), 0.);
    float(&mut buoyant_phys, buoyant, 4., Some(500.));
    let z = buoyant_phys.bodies[buoyant].translation().z / SCALE;
    assert!(
        z.abs() < 6.,
        "explosive drum should float near half-submerged: {z}"
    );

    // Held object (gravity_scale == 0 / drag_disabled) gets no fluid kick.
    buoyant_phys.drag_disabled.insert(buoyant);
    buoyant_phys.bodies[buoyant].set_gravity_scale(0., true);
    buoyant_phys.bodies[buoyant].set_linvel(Vec3::ZERO, true);
    let shape = BodyShape::of(
        &buoyant_phys.bodies[buoyant],
        &buoyant_phys.colliders,
        Some(500.),
    )
    .map(Arc::new)
    .unwrap();
    buoyant_phys.apply_fluids(
        &[Immersed {
            body: buoyant,
            surface: 100.,
            shape,
        }],
        0.015,
    );
    assert_eq!(buoyant_phys.bodies[buoyant].linvel(), Vec3::ZERO);
}

/// A cardboard box (5 kg, 24 units across, density 500) let go or punted under water.
#[test]
fn a_released_or_punted_cardboard_box_moves_through_water_and_surfaces() {
    for push in [0., 400.] {
        let mut physics = Physics::new(&World::default());
        let handle = cube(&mut physics, 5., 12., -60., 0.);
        physics.bodies[handle].set_linvel(Vec3::X * push * SCALE, true);
        float(&mut physics, handle, 0.1, Some(500.));
        let speed = physics.bodies[handle].linvel().x / SCALE;
        assert!(speed >= push * 0.6, "stopped dead: {push} -> {speed}");
        let mut top = f32::MIN;
        for _ in 0..20 {
            float(&mut physics, handle, 0.1, Some(500.));
            top = top.max(physics.bodies[handle].translation().z / SCALE);
        }
        assert!(top > 0., "still under water after 2 s: {top}");
        float(&mut physics, handle, 40., Some(500.));
        let rest = physics.bodies[handle].translation().z / SCALE;
        assert!(rest.abs() < 6., "floats half submerged: {rest}");
    }
}
