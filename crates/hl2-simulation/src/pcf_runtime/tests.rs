use super::*;

#[test]
fn retail_bias_and_per_particle_fade_randoms() {
    // Schlick bias as the retail operators compute it: 0.5 is linear, 0 means 0.5,
    // the curve passes through (0.5, bias).
    for x in [0., 0.25, 0.5, 1.] {
        assert!((bias(x, 0.5) - x).abs() < 1e-6);
        assert!((bias(x, 0.) - x).abs() < 1e-6);
    }
    assert!((bias(0.5, 0.4) - 0.4).abs() < 1e-6);
    assert!((bias(1., 0.4) - 1.).abs() < 1e-6);
    // Per-particle randoms differ between particles and operators, stay in [0, 1)
    // and repeat for the same pair.
    let values: Vec<f32> = (0..64)
        .map(|seed| particle_random(seed * 7919, 3))
        .collect();
    assert!(values.iter().all(|v| (0. ..1.).contains(v)));
    assert!(values.iter().any(|v| *v < 0.3) && values.iter().any(|v| *v > 0.7));
    assert_ne!(particle_random(5, 1), particle_random(5, 2));
    assert_eq!(particle_random(5, 1), particle_random(5, 1));
}
#[test]
#[ignore = "reads the installed game (HL2_ROOT)"]
fn burning_character_runs_and_draws() {
    let game = source_assets::install::discover().unwrap();
    let vfs = source_assets::vpk::Vfs::mount(&game).unwrap();
    let (library, errors) = load(&vfs, &Default::default());
    assert!(errors.is_empty(), "{errors:?}");
    assert!(library
        .sheets
        .contains_key("particle/fire_burning_character/fire_burning_character"));
    let mut runtime = Runtime::default();
    let points = ControlPoints::around(Vec3::new(-12., -12., 0.), Vec3::new(12., 12., 44.));
    runtime.start(7, BURNING_CHARACTER, points, &library);
    for _ in 0..200 {
        runtime.simulate(0.015, &library, None);
    }
    let quads = runtime.draw(&far_view(), &library);
    // Four systems emit (13.5 + 7 + 30 + 150 per second, capped by max_particles).
    assert!(
        runtime.diagnostics.particles > 50,
        "{}",
        runtime.diagnostics.particles
    );
    assert_eq!(quads.len(), runtime.diagnostics.particles);
    assert!(quads
        .iter()
        .any(|q| q.material.contains("fire_burning_character")));
    // Fire rises: flame particles sit above the model's base.
    let mean_z = quads.iter().map(|q| q.positions[0].z).sum::<f32>() / quads.len() as f32;
    assert!(mean_z > 0., "{mean_z}");
    // Stopped effects drain and disappear.
    runtime.stop(7);
    for _ in 0..600 {
        runtime.simulate(0.015, &library, None);
    }
    assert!(runtime.owners().is_empty());
}

fn far_view() -> View {
    View {
        eye: Vec3::new(-200., 0., 30.),
        direction: Vec3::X,
    }
}

#[test]
#[ignore]
fn env_fire_systems_run_with_every_operator_and_fade_up_close() {
    let game = source_assets::install::discover().unwrap();
    let vfs = source_assets::vpk::Vfs::mount(&game).unwrap();
    let (library, errors) = load(&vfs, &Default::default());
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        library
            .fade_size
            .get("particle/fire_burning_character/fire_env_fire"),
        Some(&(0.425, 0.525))
    );
    assert!(!library.systems.contains_key("env_fire_medium_spread"));
    let mut counts = Vec::new();
    for (i, system) in library::FIRES.iter().enumerate() {
        let mut runtime = Runtime::default();
        runtime.start(i, system, ControlPoints::at(Vec3::ZERO), &library);
        for _ in 0..400 {
            runtime.simulate(0.015, &library, None);
        }
        assert!(
            runtime.diagnostics.unsupported.is_empty(),
            "{system}: {:?}",
            runtime.diagnostics.unsupported
        );
        let quads = runtime.draw(&far_view(), &library);
        assert!(!quads.is_empty(), "{system}");
        counts.push(quads.len());
        // Standing in the fire fades the flames out.
        let inside = View {
            eye: Vec3::new(0., 0., 20.),
            ..far_view()
        };
        let near_alpha: u32 = runtime
            .draw(&inside, &library)
            .iter()
            .map(|q| u32::from(q.color[3]))
            .sum();
        let far_alpha: u32 = quads.iter().map(|q| u32::from(q.color[3])).sum();
        assert!(near_alpha < far_alpha, "{system}: {near_alpha} {far_alpha}");
        runtime.stop(i);
        for _ in 0..600 {
            runtime.simulate(0.015, &library, None);
        }
        assert!(runtime.owners().is_empty(), "{system} drains");
    }
    // Large fires draw more sprites than tiny ones.
    assert!(counts[3] > counts[0], "{counts:?}");
    // Lit behind the camera, a fire runs only its 0.1 s grace, then sleeps until seen.
    let mut runtime = Runtime::default();
    let behind = View {
        eye: Vec3::new(200., 0., 30.),
        ..far_view()
    };
    runtime.start(1, "env_fire_large", ControlPoints::at(Vec3::ZERO), &library);
    for _ in 0..140 {
        runtime.simulate(0.015, &library, Some(&behind.into()));
    }
    let asleep = runtime.diagnostics.particles;
    assert!(asleep > 0 && asleep < counts[3] / 2, "{asleep} {counts:?}");
    for _ in 0..140 {
        runtime.simulate(0.015, &library, Some(&far_view().into()));
    }
    assert!(runtime.diagnostics.particles > asleep);
}

#[test]
fn the_light_around_a_system_colours_its_particles() {
    use source_assets::pcf::{Operator, Value};
    let op = |function: &str, params: &[(&str, f32)]| Operator {
        function: function.into(),
        params: (params.iter())
            .map(|(k, v)| (k.to_string(), Value::Float(*v)))
            .collect(),
    };
    let system = ParticleSystem {
        name: "steam".into(),
        initializers: vec![op("Color Random", &[("tint_perc", 0.5)])],
        emitters: vec![op("emit_continuously", &[("emission_rate", 100.)])],
        ..Default::default()
    };
    let mut library = Library::default();
    library.systems.insert("steam".into(), system.into());
    let mut runtime = Runtime::default();
    let asked = std::cell::Cell::new(0);
    let dark = |_: Vec3| {
        asked.set(asked.get() + 1);
        Vec3::ZERO
    };
    for x in [0., 10., 20., 40.] {
        let playing = Playing::at(1, "steam", Vec3::X * x, false);
        runtime.play([playing].into_iter(), &library, &dark);
        runtime.simulate(0.1, &library, None);
    }
    let particles = &runtime.effects[&1].instance.particles;
    assert!(!particles.is_empty());
    assert!((particles[0].color - Vec3::splat(0.5)).length() < 1e-3);
    assert_eq!(asked.get(), 2, "looked up again only after 32 units");
}
