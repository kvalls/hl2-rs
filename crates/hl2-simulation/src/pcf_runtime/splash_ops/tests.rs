use super::super::{draw, Library, Runtime, View};
use glam::Vec3;
use source_assets::pcf::{Operator, ParticleSystem, Value};

fn op(function: &str, params: &[(&str, Value)]) -> Operator {
    Operator {
        function: function.into(),
        params: params
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
    }
}

/// Five droplets thrown up from a plane at the origin, falling back through it.
fn droplets() -> Library {
    let system = ParticleSystem {
        name: "drops".into(),
        material: Some("effects\\slime1.vmt".into()),
        max_particles: Some(100),
        radius: Some(2.),
        color: None,
        properties: Vec::new(),
        renderers: vec![op("render_animated_sprites", &[])],
        operators: vec![
            op("Lifespan Decay", &[]),
            op(
                "Movement Basic",
                &[("gravity", Value::Vector3([0., 0., -600.]))],
            ),
            op(
                "Cull when crossing plane",
                &[("Plane Normal", Value::Vector3([0., 0., 1.]))],
            ),
        ],
        initializers: vec![
            op(
                "Lifetime Random",
                &[
                    ("lifetime_min", Value::Float(5.)),
                    ("lifetime_max", Value::Float(5.)),
                ],
            ),
            op(
                "Velocity Noise",
                &[
                    ("output minimum", Value::Vector3([0., 0., 100.])),
                    ("output maximum", Value::Vector3([0., 0., 200.])),
                ],
            ),
            op(
                "Rotation Yaw Random",
                &[
                    ("yaw_offset_min", Value::Float(30.)),
                    ("yaw_offset_max", Value::Float(30.)),
                ],
            ),
            op("Trail Length Random", &[]),
        ],
        emitters: vec![op(
            "emit_instantaneously",
            &[("num_to_emit", Value::Int(5))],
        )],
        forces: Vec::new(),
        constraints: Vec::new(),
        children: Vec::new(),
    };
    let mut library = Library::default();
    library.systems.insert("drops".into(), system.into());
    library
}

#[test]
fn a_one_shot_bursts_once_rises_is_culled_at_its_plane_and_goes_away() {
    let library = droplets();
    let mut runtime = Runtime::default();
    let origin = Vec3::new(10., 20., 30.);
    runtime.dispatch("drops", origin, &library);
    let dt = 1. / 60.;
    runtime.simulate(dt, &library, None);
    assert_eq!(runtime.diagnostics.particles, 5, "one burst");
    let p = &runtime.one_shots[0].instance.particles[0];
    assert_eq!(p.yaw, 30.);
    for _ in 0..10 {
        runtime.simulate(dt, &library, None);
    }
    assert_eq!(
        runtime.diagnostics.particles, 5,
        "rising droplets live, no second burst"
    );
    assert!(runtime.one_shots[0]
        .instance
        .particles
        .iter()
        .all(|p| p.position.z > origin.z));
    // Up at 100-200 u/s under 600 u/s², every droplet is back under the plane within 1 s.
    for _ in 0..60 {
        runtime.simulate(dt, &library, None);
    }
    assert_eq!(runtime.diagnostics.effects, 0, "spent one-shot removed");
    assert!(
        runtime.diagnostics.unsupported.is_empty(),
        "{:?}",
        runtime.diagnostics.unsupported
    );
}

#[test]
fn orientations_face_the_camera_stand_up_or_lie_flat() {
    let library = droplets();
    let mut runtime = Runtime::default();
    runtime.dispatch("drops", Vec3::ZERO, &library);
    runtime.simulate(1. / 60., &library, None);
    let p = &runtime.one_shots[0].instance.particles[0];
    let view = View {
        eye: Vec3::new(-200., 0., 0.),
        direction: Vec3::X,
    };
    let (right, up, near) = draw::axes(&view, p, 2);
    assert_eq!(
        (right, up, near),
        (Vec3::Y, Vec3::X, 1.),
        "flat on the ground"
    );
    let (right, up, near) = draw::axes(&view, p, 1);
    assert_eq!(up, Vec3::Z);
    assert!(right.z.abs() < 1e-6 && (right.length() - 1.).abs() < 1e-5);
    // Yawed 30° away from the camera-facing right axis.
    let facing = Vec3::Z.cross(p.position - view.eye).normalize();
    assert!((right.dot(facing) - 30f32.to_radians().cos()).abs() < 1e-3);
    assert_eq!(near, 1.);
    let close = View {
        eye: p.position - Vec3::X * p.radius * 0.75,
        direction: Vec3::X,
    };
    let (_, _, near) = draw::axes(&close, p, 1);
    assert!(near > 0. && near < 1., "fades near the eye: {near}");
}

#[test]
#[ignore = "needs the owned installation"]
fn installed_slime_splashes_run_with_supported_operators_and_end() {
    let root = source_assets::install::discover().expect("installation");
    let vfs = source_assets::vpk::Vfs::mount(&root).expect("mount");
    let (library, errors) = super::super::load(&vfs, &Default::default());
    assert!(errors.is_empty(), "{errors:?}");
    assert!(library.sheets.contains_key("particle/splash01/splash01"));
    let mut runtime = Runtime::default();
    for scale in [1., 3., 8.] {
        let system = crate::water_splash::slime_system(scale);
        runtime.dispatch(system, Vec3::ZERO, &library);
    }
    runtime.simulate(1. / 60., &library, None);
    assert!(
        runtime.diagnostics.particles > 100,
        "{}",
        runtime.diagnostics.particles
    );
    let view = View {
        eye: Vec3::new(-200., 0., 50.),
        direction: Vec3::X,
    };
    assert!(!runtime.draw(&view, &library).is_empty());
    for _ in 0..180 {
        runtime.simulate(1. / 60., &library, None);
    }
    assert_eq!(
        runtime.diagnostics.effects, 0,
        "every splash over within 3 s"
    );
    assert!(
        runtime.diagnostics.unsupported.is_empty(),
        "{:?}",
        runtime.diagnostics.unsupported
    );
}

#[test]
fn droplets_keep_their_speed_when_the_frame_time_changes() {
    // Velocity Noise of 150 u/s straight up, no gravity: the height after 0.1 s must not
    // depend on how the time was cut into steps.
    let mut library = droplets();
    let system = library.systems.get_mut("drops").unwrap();
    let system = std::sync::Arc::make_mut(system);
    system
        .operators
        .retain(|o| o.function != "Cull when crossing plane");
    system.operators[1] = op("Movement Basic", &[]);
    system.initializers[1] = op(
        "Velocity Noise",
        &[
            ("output minimum", Value::Vector3([0., 0., 150.])),
            ("output maximum", Value::Vector3([0., 0., 150.])),
        ],
    );
    let height = |steps: &[f32]| {
        let mut runtime = Runtime::default();
        runtime.dispatch("drops", Vec3::ZERO, &library);
        for dt in steps {
            runtime.simulate(*dt, &library, None);
        }
        runtime.one_shots[0].instance.particles[0].position.z
    };
    let even = height(&[0.02; 6]);
    let uneven = height(&[0.02, 0.005, 0.03, 0.015, 0.03, 0.02]);
    assert!((even - 15.).abs() < 0.5, "{even}");
    assert!((uneven - even).abs() < 0.5, "{uneven} vs {even}");
}
