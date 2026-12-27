use super::{
    Mode, Transform, Vec3, Water, WaterDetail, WaterSurface, clip_plane, mirrored, mode, pick,
};
use crate::rendering::water::tests::sample_spec;
use WaterDetail::{All, Simple, World};

fn spec(force_expensive: bool, force_cheap: bool, reflect_entities: bool) -> Water {
    Water {
        force_expensive,
        force_cheap,
        reflect_entities,
        ..sample_spec(true)
    }
}

#[test]
fn reflection_follows_the_setting_and_the_material_keys() {
    let on = |entities| Mode {
        reflect: true,
        entities,
    };
    let plain = spec(false, false, false);
    assert_eq!(
        mode(&plain, Simple),
        Mode::default(),
        "Simple reflections: cubemap"
    );
    assert_eq!(mode(&plain, World), on(false));
    assert_eq!(mode(&plain, All), on(true));
    // Most campaign water forces expensive water: it reflects at every setting.
    let forced = spec(true, false, false);
    assert_eq!(mode(&forced, Simple), on(false));
    let entities = spec(true, false, true);
    assert_eq!(mode(&entities, Simple), on(true), "$reflectentities 1");
    // $forcecheap wins over every request.
    assert_eq!(mode(&spec(true, true, true), All), Mode::default());
    let no_target = Water {
        reflect_texture: false,
        ..forced
    };
    assert_eq!(mode(&no_target, All), Mode::default(), "no $reflecttexture");
    assert_eq!(
        mode(&sample_spec(false), All),
        Mode::default(),
        "bottom surfaces"
    );
}

#[test]
fn the_mirrored_eye_sits_below_the_plane_looking_down_as_much_as_the_eye_looks_up() {
    let eye = Transform::from_xyz(10., 50., -4.).looking_to(Vec3::new(1., 0.5, 0.), Vec3::Y);
    let mirror = mirrored(&eye, 20.);
    assert!((mirror.translation - Vec3::new(10., -10., -4.)).length() < 1e-4);
    let forward = mirror.forward();
    let eye_forward = eye.forward();
    assert!((forward.y + eye_forward.y).abs() < 1e-4, "pitch flips");
    assert!((forward.x - eye_forward.x).abs() < 1e-4);
    assert!(mirror.up().y > 0., "kept upright");
    // The plane keeps what lies above the clip height, seen from the mirrored camera.
    let plane = clip_plane(&mirror, 18.).expect("camera below the plane");
    let to_view = |p: Vec3| mirror.compute_affine().inverse().transform_point3(p);
    let side = |p: Vec3| plane.truncate().dot(to_view(p)) + plane.w;
    assert!(
        side(Vec3::new(40., 30., -4.)) > 0.,
        "above the water: drawn"
    );
    assert!(
        side(Vec3::new(40., 10., -4.)) < 0.,
        "below the water: clipped"
    );
    assert!(clip_plane(&eye, 18.).is_none());
}

#[test]
fn the_nearest_reflecting_surface_below_the_eye_wins() {
    let surface = |z: f32, x: f32, spec: Water| WaterSurface {
        spec,
        min: glam::Vec3::new(x, 0., z - 10.),
        max: glam::Vec3::new(x + 100., 100., z),
    };
    let surfaces = [
        surface(0., 0., spec(false, false, false)),
        surface(-50., 0., spec(true, false, true)),
        surface(500., 0., spec(true, false, false)),
    ];
    let eye = glam::Vec3::new(50., 50., 64.);
    let pick_at = |detail| pick(eye, detail, surfaces.into_iter(), |_| true);
    let (z, entities, pvs) = pick_at(World).expect("a surface");
    assert_eq!(
        (z, entities),
        (0., false),
        "the nearer one, above the eye's excluded"
    );
    assert_eq!(
        pvs,
        glam::Vec3::new(50., 50., 1.),
        "PVS point just above the water"
    );
    assert_eq!(
        pick_at(Simple).map(|p| p.0),
        Some(-50.),
        "only the forced one"
    );
    assert!(pick(eye, World, surfaces.into_iter(), |_| false).is_none());
}
