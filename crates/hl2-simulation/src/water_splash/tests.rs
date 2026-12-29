use super::particles::{by_index, splash_lighting, SplashParticles, View};
use super::*;
use modkit_core::Entity;

/// Water from z -1000 up to 0 (slime when `slime`), a floor at z = -60.
struct Pool {
    slime: bool,
}

impl SplashWorld for Pool {
    fn in_water(&self, point: Vec3) -> bool {
        point.z < 0. && point.z > -60.
    }
    fn water_hit(&self, from: Vec3, to: Vec3) -> Option<(Vec3, bool)> {
        (from.z >= 0. && to.z < 0.).then_some((Vec3::new(from.x, from.y, 0.), self.slime))
    }
    fn brush_hit(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
        (from.z >= -60. && to.z < -60.).then_some(Vec3::new(from.x, from.y, -60.))
    }
}

fn splashes(flags: &str, scale: &str) -> EnvSplashes {
    let world = World {
        entities: vec![Entity {
            properties: [
                ("classname", "env_splash"),
                ("spawnflags", flags),
                ("scale", scale),
            ]
            .into_iter()
            .map(|(k, v)| (k.into(), v.into()))
            .collect(),
        }],
        ..Default::default()
    };
    let mut splashes = EnvSplashes::default();
    splashes.spawn(&world);
    splashes
}

fn splash_at(splashes: &mut EnvSplashes, at: Vec3, slime: bool) -> Vec<Splash> {
    assert!(splashes.input(0, "splash"));
    splashes.resolve(1., &|_| Some(at), &Pool { slime })
}

#[test]
fn finds_the_water_surface_below_and_diminishes_with_depth() {
    // Flags 3, scale 8 (the canal splashes): the surface 60 units above the floor.
    let mut s = splashes("3", "8");
    let out = splash_at(&mut s, Vec3::new(5., 6., 40.), false);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].position, Vec3::new(5., 6., 0.));
    assert!((out[0].scale - 8. * 0.5).abs() < 1e-4, "{}", out[0].scale);
    assert_eq!(out[0].ripple, Some(Vec3::new(5., 6., 0.)));
    assert_eq!(s.splashes.len(), 1);
    // In the water itself: no splash.
    assert!(splash_at(&mut s, Vec3::new(0., 0., -10.), false).is_empty());
}

#[test]
fn plain_splashes_stay_at_the_entity_and_deep_water_drops_them() {
    let mut s = splashes("0", "5");
    let out = splash_at(&mut s, Vec3::new(0., 0., 30.), false);
    assert_eq!(
        (out[0].position, out[0].scale),
        (Vec3::new(0., 0., 30.), 5.)
    );
    assert!(!out[0].slime);
    // Diminish over 4096 units of nothing: factor below 0.1, no splash.
    let mut deep = splashes("2", "5");
    assert!(splash_at(&mut deep, Vec3::new(0., 0., -100.), false).is_empty());
    // Slime is flagged; other inputs and entities are not splashes.
    let mut slime = splashes("1", "5");
    assert!(splash_at(&mut slime, Vec3::new(0., 0., 30.), true)[0].slime);
    assert!(!slime.input(0, "kill"));
    assert!(!slime.input(1, "splash"));
}

#[test]
fn splash_lighting_whitens_the_tint_and_keeps_some_alpha() {
    let (color, luminosity) = splash_lighting(Vec3::ZERO);
    assert_eq!((color, luminosity), (Vec3::splat(0.75), 0.25));
    let (color, luminosity) = splash_lighting(Vec3::new(1., 0.5, 0.));
    assert_eq!(color, Vec3::new(1., 0.875, 0.75));
    assert_eq!(luminosity, 1.);
}

fn surface_splash() -> Splash {
    Splash {
        serial: 1,
        time: 0.,
        position: Vec3::ZERO,
        scale: 8.,
        slime: false,
        ripple: Some(Vec3::ZERO),
        ripple_only: false,
    }
}

#[test]
fn only_the_eight_spray_puffs_fade_by_view_depth() {
    let mut particles = SplashParticles::default();
    let mut observe = |depth: f32| {
        let view = View {
            time: 0.,
            eye: Vec3::new(-depth, 100., 0.),
            direction: Vec3::X,
            light: &|_| Vec3::ONE,
        };
        let mut quads = Vec::new();
        particles.frame(&[surface_splash()], &view, &mut quads);
        assert_eq!(particles.live(), 25);
        let mut alphas = Vec::new();
        let mut colors = Vec::new();
        for quad in quads {
            if quad.material == SPLASH_MATERIAL && quad.uv == crate::explosion_particles::UV {
                alphas.push(quad.color[3]);
            } else {
                colors.push(quad.color);
            }
        }
        (alphas, colors)
    };
    let (full, other) = observe(64.);
    assert_eq!(full.len(), 8);
    assert_eq!(other.len(), 17);
    let half = full.iter().map(|a| a / 2).collect::<Vec<_>>();
    assert_eq!(observe(40.), (half, other.clone()));
    assert_eq!(observe(16.), (Vec::new(), other.clone()));
    assert_eq!(observe(-5.), (Vec::new(), other.clone()));
    assert_eq!(observe(100.), (full, other));
}

#[test]
fn particles_spawn_once_fall_below_the_line_and_expire() {
    let splash = surface_splash();
    let light = |_| Vec3::ONE;
    let view = |time| View {
        time,
        eye: Vec3::new(-200., 0., 50.),
        direction: Vec3::X,
        light: &light,
    };
    let mut particles = SplashParticles::default();
    let mut quads = Vec::new();
    particles.frame(&[splash], &view(0.), &mut quads);
    assert_eq!(particles.live(), 16 + 8 + 1);
    assert!(quads.iter().any(|q| q.material == RIPPLE_MATERIAL));
    quads.clear();
    particles.frame(&[splash], &view(0.1), &mut quads);
    assert_eq!(particles.live(), 16 + 8 + 1, "the same splash starts once");
    // Drops last at most 0.5 s and the ripple 1.5 s; gouts fall back under the line.
    let mut time = 0.1;
    while time < 2.1 {
        time += 0.1;
        quads.clear();
        particles.frame(&[], &view(time), &mut quads);
    }
    assert_eq!(particles.live(), 0);
    // A slime splash draws nothing here.
    let slime = Splash {
        serial: 2,
        slime: true,
        ..splash
    };
    particles.frame(&[slime], &view(time + 0.1), &mut quads);
    assert_eq!(particles.live(), 0);
}

#[test]
fn the_slowest_gout_is_the_largest_and_most_opaque() {
    // FX_GunshotSplash: gout i moves at 50 x (8 - i); RemapValClamped(i, 7, 0, 255, 32).
    assert_eq!(by_index(7, 255., 32.), 255.);
    assert_eq!(by_index(0, 255., 32.), 32.);
    assert_eq!(by_index(7, 1., 0.5), 1.);
}

#[test]
fn shots_into_water_splash_at_the_surface_they_crossed() {
    let down = Vec3::new(0.2, 0., -1.);
    let pool = Pool { slime: true };
    let hit = shot_surface(&pool, Vec3::new(5., 5., -59.), down);
    assert_eq!(hit.map(|(p, slime)| (p.z, slime)), Some((0., true)));
    assert_eq!(
        shot_surface(&pool, Vec3::new(5., 5., 10.), down),
        None,
        "dry"
    );
    let under = shot_surface(&pool, Vec3::new(0., 0., -50.), Vec3::X);
    assert_eq!(under, None, "fired under water");
    let mut splashes = EnvSplashes::default();
    let scales: Vec<f32> = (0..32)
        .map(|_| splashes.random(SHOT_SCALE.0, SHOT_SCALE.1))
        .collect();
    assert!(scales.iter().all(|s| (4. ..8.).contains(s)), "{scales:?}");
    assert!(scales.windows(2).any(|w| w[0] != w[1]));
}

fn water_scene(contents: u32) -> crate::entities::Scene {
    let world = World {
        water_brushes: vec![modkit_core::Brush {
            contents,
            planes: [
                (Vec3::X, 200.),
                (-Vec3::X, 200.),
                (Vec3::Y, 200.),
                (-Vec3::Y, 200.),
                (Vec3::Z, 0.),
                (-Vec3::Z, 200.),
            ]
            .into_iter()
            .map(|(normal, distance)| modkit_core::Plane { normal, distance })
            .collect(),
        }],
        ..Default::default()
    };
    crate::entities::Scene::new(&world)
}

#[test]
fn player_splash_dispatches_ripple_below_300_and_spray_with_sound_at_300_plus() {
    let mut water = water_scene(CONTENTS_WATER);
    water.player_splash(Vec3::new(0., 0., -2.), 150.);
    let ripple = *water.env_splashes.splashes.last().expect("ripple");
    assert!(ripple.ripple_only);
    assert!(!ripple.slime);
    assert!((10. ..=12.).contains(&ripple.scale), "{}", ripple.scale);
    assert!(
        ripple.position.truncate() == glam::Vec2::ZERO && ripple.position.z.abs() < 0.05,
        "{:?}",
        ripple.position
    );
    assert!(
        water.sounds.is_empty(),
        "slow walk/entry plays no splash sound"
    );

    water.player_splash(Vec3::new(10., 0., -5.), 450.);
    let spray = *water.env_splashes.splashes.last().expect("spray");
    assert!(!spray.ripple_only);
    assert!(!spray.slime);
    assert!((6. ..=8.).contains(&spray.scale), "{}", spray.scale);
    assert!(
        spray.position.truncate() == glam::Vec2::new(10., 0.) && spray.position.z.abs() < 0.05,
        "{:?}",
        spray.position
    );
    assert!(water.sounds.iter().any(|s| s.name == SOUND));

    let mut slime = water_scene(CONTENTS_SLIME);
    slime.player_splash(Vec3::new(0., 0., -2.), 150.);
    let slow_slime = *slime.env_splashes.splashes.last().expect("slow slime");
    assert!(slow_slime.ripple_only && !slow_slime.slime);
    slime.player_splash(Vec3::new(0., 0., -5.), 450.);
    let fast_slime = *slime.env_splashes.splashes.last().expect("fast slime");
    assert!(!fast_slime.ripple_only && fast_slime.slime);
}
