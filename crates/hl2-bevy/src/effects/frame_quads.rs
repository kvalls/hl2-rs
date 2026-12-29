//! Quads added every frame from the scene: env_beam segments and active stunsticks' halos.
use super::Effects;
use crate::gameplay::Gameplay;
use bevy::prelude::Res;
use hl2_simulation::env_lightglow::Sight;

pub(super) type Frame<'w> = (
    Option<Res<'w, crate::sky::Sky>>,
    Option<Res<'w, crate::video::GameFrame>>,
    Option<Res<'w, crate::performance::Performance>>,
    crate::tick_blend::Blend<'w>,
    Option<Res<'w, crate::rendering::actor_poses::ActorPoses>>,
);

/// A uniform 0..1 from the effects' xorshift state.
pub(super) fn xorshift(rng: &mut u64) -> f32 {
    *rng ^= *rng << 13;
    *rng ^= *rng >> 7;
    *rng ^= *rng << 17;
    (*rng >> 40) as f32 / (1u32 << 24) as f32
}

/// The view map effects face: script_intro's camera view when it shows one (the HL1 room is
/// only seen through it), else the player's view.
fn effect_view(
    game: &Gameplay,
    (eye, direction): ([f32; 3], glam::Vec3),
) -> (glam::Vec3, glam::Vec3) {
    let scene = &game.scene;
    scene
        .intro
        .script
        .frame(scene.time)
        .and_then(|frame| frame.camera)
        .and_then(|id| scene.states.get(id))
        .map_or((glam::Vec3::from_array(eye), direction), |s| {
            (s.origin, s.rotation * glam::Vec3::X)
        })
}

fn env_suns(
    game: &Gameplay,
    effects: &mut Effects,
    physics: &hl2_simulation::physics::Physics,
    (eye, forward, right, up): (glam::Vec3, glam::Vec3, glam::Vec3, glam::Vec3),
    (elapsed, refresh): (f32, bool),
    sky: Option<&crate::sky::Sky>,
) {
    let states = &game.scene.states;
    let before_sun = effects.source.quads.len();
    if refresh {
        effects.sun_blocked_samples = 0;
        effects.sky_blocked_samples = 0;
    }
    game.scene.suns.quads(
        hl2_simulation::env_sun::View {
            states,
            eye,
            forward,
            elapsed,
            refresh,
        },
        &mut effects.sun_visibility,
        |dir| {
            let Some((true, sky_eye)) = sky.map(|s| s.sun_layers(eye)) else {
                return 0.;
            };
            super::sun_depth::Probe {
                game,
                physics,
                eye,
                sky_eye,
                axes: (forward, right, up),
                depth: &effects.sun_depth,
            }
            .coverage(
                dir,
                &mut effects.sun_blocked_samples,
                &mut effects.sky_blocked_samples,
            )
        },
        &mut effects.source.quads,
    );
    effects.sun_quads = effects.source.quads.len() - before_sun;
}

/// env_sprite and env_lightglow quads this frame, and the sun's; what is drawn before a glow
/// hides it.
pub(super) fn env_sprites(
    game: &Gameplay,
    effects: &mut Effects,
    physics: &hl2_simulation::physics::Physics,
    view: ([f32; 3], glam::Vec3),
    (elapsed, refresh): (f32, bool),
    sky: Option<&crate::sky::Sky>,
) {
    let (eye, forward) = effect_view(game, view);
    let right = forward.cross(glam::Vec3::Z).normalize_or(glam::Vec3::Y);
    let up = right.cross(forward).normalize_or(glam::Vec3::Z);
    let states = &game.scene.states;
    env_suns(
        game,
        effects,
        physics,
        (eye, forward, right, up),
        (elapsed, refresh),
        sky,
    );
    let Effects {
        source,
        dust_quads,
        dust_materials,
        sprite_visibility,
        light_visibility,
        sun_depth,
        ..
    } = effects;
    dust_quads.start = source.quads.len();
    game.scene
        .dust
        .quads(eye, right, up, &mut source.quads, dust_materials);
    dust_quads.end = source.quads.len();
    let sprites = &source.sprites;
    let size = |m: &str| {
        sprites.get(m).map(|s| {
            (
                f32::from(s.image.width),
                f32::from(s.image.height),
                s.orientation,
            )
        })
    };
    let position = |id: usize| {
        let s = states.get(id)?;
        (!s.killed).then_some((s.origin, s.rotation))
    };
    let axes = (eye, right, up);
    let open = |center, radius, aspect| {
        in_the_open((game, sun_depth, physics), axes, (center, radius, aspect))
    };
    game.scene.sprites.quads(
        axes,
        (&game.scene.render_fx, game.scene.time),
        position,
        size,
        Sight {
            seen: sprite_visibility,
            elapsed,
            refresh,
            open: &open,
        },
        &mut source.quads,
    );
    let pose = |id| position(id).map(|(p, q)| (p, q * glam::Vec3::X));
    game.scene.lightglows.quads(
        eye,
        Sight {
            seen: light_visibility,
            elapsed,
            refresh,
            open: &open,
        },
        pose,
        &mut source.quads,
    );
    source.camera_glows((right, up), elapsed, refresh, open);
}

/// How much of a glow's proxy (its middle, radius and width over height) is in the open. What
/// is drawn covers it, solid or not, and glass does not: Source SDK
/// `game/client/c_pixel_visibility.cpp` holds the proxy against the depth buffer.
fn in_the_open(
    (game, depth, physics): (
        &Gameplay,
        &super::sun_depth::Depth,
        &hl2_simulation::physics::Physics,
    ),
    (eye, right, up): (glam::Vec3, glam::Vec3, glam::Vec3),
    (center, radius, aspect): (glam::Vec3, f32, f32),
) -> f32 {
    // Made with the first line of sight that walls leave open.
    let beam = std::cell::LazyCell::new(|| {
        let cone = glow_cone(eye, center, radius, aspect);
        depth.beam(game, false, cone)
    });
    proxy_fraction(eye, right, up, center, radius, aspect, |target| {
        if let Some(brush) = physics.brush_occluder(eye, target) {
            return Some(Cover::Brush(brush));
        }
        // A map loaded with no sun or glow has no depth of its own: only walls hide one that
        // came since.
        if !depth.is_ready() {
            return None;
        }
        let delta = target - eye;
        let ray = (eye, delta.try_normalize()?, delta.length());
        (depth.obstructed(game, physics, &beam, ray)).then_some(Cover::Shape)
    })
}

/// env_steam and env_smokestack puffs this frame. A jet counts as seen when its bounds are
/// within 70 degrees of the view direction (the client's WasDrawnPrevFrame, without PVS).
pub(super) fn steam_jets(game: &Gameplay, effects: &mut Effects, view: ([f32; 3], glam::Vec3)) {
    let scene = &game.scene;
    if scene.steam_jets.jets.is_empty() {
        return;
    }
    let (eye, direction) = effect_view(game, view);
    let states = &scene.states;
    let pose = |id: usize| {
        let s = states.get(id).filter(|s| !s.killed)?;
        Some((s.origin, s.rotation))
    };
    let visible = |center: glam::Vec3, radius: f32| {
        let to = center - eye;
        let distance = to.length();
        distance <= radius || to.dot(direction) >= distance * 0.34 - radius
    };
    let light = |point: glam::Vec3| point_light(game, point);
    let frame = hl2_simulation::steam_jets::particles::View {
        time: scene.time,
        eye,
        direction,
        pose: &pose,
        visible: &visible,
        light: &light,
    };
    let Effects { source, jets, .. } = effects;
    jets.frame(&scene.steam_jets, &frame, &mut source.quads);
}

/// WorldGetLightForPoint: the map's ambient light at `point` plus its lights reaching it
/// (white without baked lighting).
pub(super) fn point_light(game: &Gameplay, point: glam::Vec3) -> glam::Vec3 {
    game.world
        .lighting
        .as_deref()
        .map_or(glam::Vec3::ONE, |data| {
            let state = data.state_at(point);
            let ambient = state.ambient.iter().sum::<glam::Vec3>() / 6.;
            state.lights.iter().fold(ambient, |sum, light| {
                sum + light.color() * light.attenuation_at(point)
            })
        })
}

/// Water splashes (env_splash's `watersplash`) this frame.
pub(super) fn water_splashes(game: &Gameplay, effects: &mut Effects, view: ([f32; 3], glam::Vec3)) {
    let splashes = &game.scene.env_splashes.splashes;
    if splashes.is_empty() && effects.splashes.live() == 0 {
        return;
    }
    let (eye, direction) = effect_view(game, view);
    let light = |point: glam::Vec3| point_light(game, point);
    let frame = hl2_simulation::water_splash::particles::View {
        time: game.scene.time,
        eye,
        direction,
        light: &light,
    };
    let Effects {
        source,
        splashes: particles,
        ..
    } = effects;
    for slime in particles.frame(splashes, &frame, &mut source.quads) {
        let system = hl2_simulation::water_splash::slime_system(slime.scale);
        source.dispatch(system, slime.position);
    }
}

/// Env-headcrabcanister flight trails and landed smoke, after the
/// projectile frame (their puffs join the next frame's rocket-puff draw).
pub(super) fn canister_visuals(
    game: &Gameplay,
    effects: &mut Effects,
    eye: glam::Vec3,
    paused: bool,
) {
    let flights = game.scene.canisters.flight_points(&game.world, &game.scene);
    let smokes = game.scene.canisters.smoke_sources(&game.world, &game.scene);
    effects
        .source
        .frame_canisters(&flights, &smokes, eye, game.scene.time, paused);
}

/// The sprites of the map's burning flares and other lasting effects.
pub(super) fn map_effects(
    game: &Gameplay,
    effects: &mut Effects,
    sim: &crate::simulation::Simulation,
    view: ([f32; 3], glam::Vec3),
) {
    let view = facing(game, view);
    let visible = |p: glam::Vec3| {
        sim.physics
            .brush_ray(view.eye, p)
            .is_none_or(|hit| hit.distance(p) < 8.)
    };
    let Effects { source, smoke, .. } = effects;
    let (scene, quads) = (&game.scene, &mut source.quads);
    scene.map_effects.quads(scene, view, visible, quads);
    let paths = &scene.map_effects.paths;
    paths.quads((scene, &game.world), view, false, &source.sprites, quads);
    smoke.scripted.update(scene, &game.world);
    smoke.scripted.sprites(view, &source.sprites, quads);
    smoke.gather((game, sim), source, view, visible);
}

/// The sprites of the miniature sky this frame, beside its particle systems'.
pub(super) fn of_the_sky(game: &Gameplay, effects: &mut Effects, view: ([f32; 3], glam::Vec3)) {
    let view = facing(game, view);
    let (scene, source) = (&game.scene, &mut effects.source);
    let paths = &scene.map_effects.paths;
    let quads = &mut source.sky_quads;
    paths.quads((scene, &game.world), view, true, &source.sprites, quads);
}

/// [`effect_view`] with its axes and the time.
fn facing(game: &Gameplay, view: ([f32; 3], glam::Vec3)) -> hl2_simulation::map_effects::View {
    let (eye, forward) = effect_view(game, view);
    let right = forward.cross(glam::Vec3::Z).normalize_or(glam::Vec3::Y);
    hl2_simulation::map_effects::View {
        eye,
        right,
        up: right.cross(forward).normalize_or(glam::Vec3::Z),
        time: game.scene.time,
    }
}

/// env_beam segments and rappel lines this frame, facing [`effect_view`].
pub(super) fn env_beams(game: &Gameplay, effects: &mut Effects, view: ([f32; 3], glam::Vec3)) {
    let scene = &game.scene;
    let states = &scene.states;
    let view = effect_view(game, view);
    let Effects { source, rng, .. } = effects;
    let position = |id: usize| states.get(id).filter(|s| !s.killed).map(|s| s.origin);
    scene.beams.quads(
        scene.time,
        &scene.render_fx,
        view,
        position,
        &mut || xorshift(rng),
        &mut source.quads,
    );
    let makers = &scene.makers;
    makers.rappel_lines(scene, &game.world, view.0, &mut source.quads);
}

/// Active stunsticks' halos (C_WeaponStunStick::DrawModel), new sizes every frame.
pub(super) fn stunstick_glows(game: &Gameplay, effects: &mut Effects, direction: glam::Vec3) {
    if effects
        .source
        .sprites
        .contains_key(hl2_simulation::muzzle_effects::STUNSTICK_GLOW)
    {
        let right = direction.cross(glam::Vec3::Z).normalize_or(glam::Vec3::Y);
        let up = right.cross(direction).normalize_or(glam::Vec3::Z);
        let Effects { source, rng, .. } = &mut *effects;
        let mut random = || xorshift(rng);
        for frame in &game.stunstick_glows {
            source
                .quads
                .extend(hl2_simulation::muzzle_effects::stunstick_glow(
                    *frame,
                    right,
                    up,
                    &mut random,
                ));
        }
    }
}

/// Every line of sight [`proxy_fraction`] tries from `eye` to a glow.
fn glow_cone(
    eye: glam::Vec3,
    center: glam::Vec3,
    radius: f32,
    aspect: f32,
) -> super::sun_depth::Cone {
    let delta = center - eye;
    let half = radius.max(0.) * super::sun_depth::SAMPLE_REACH / aspect.clamp(0.01, 1.);
    // The rectangle need not face the eye: its corners may lie nearer than its middle.
    let nearest = delta.length() - radius.max(0.) - half;
    super::sun_depth::Cone {
        eye,
        dir: delta.normalize_or(glam::Vec3::X),
        spread: if nearest > 0. {
            half / nearest
        } else {
            f32::INFINITY
        },
        length: delta.length() + half,
    }
}

/// What covers a line of sight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cover<T> {
    /// One convex brush: it covers all that lies between lines it covers.
    Brush(T),
    /// Something that may have gaps.
    Shape,
}

// SDK c_pixel_visibility.cpp places a view-parallel rectangle one radius
// toward the eye. Integrate equal-area cells with the existing collision query.
fn proxy_fraction<T: Eq>(
    eye: glam::Vec3,
    right: glam::Vec3,
    up: glam::Vec3,
    center: glam::Vec3,
    radius: f32,
    aspect: f32,
    occluder: impl Fn(glam::Vec3) -> Option<Cover<T>>,
) -> f32 {
    let delta = center - eye;
    if delta.dot(up.cross(right)) <= 0. {
        return 0.;
    }
    if radius <= 0. {
        return u8::from(occluder(center).is_none()) as f32;
    }
    if delta.length_squared() <= radius * radius {
        return 1.;
    }
    let base = center - delta.normalize() * radius;
    let span = radius * std::f32::consts::FRAC_1_SQRT_2;
    let sample = |x: f32, y: f32| occluder(base + (right * x + up * (y / aspect.max(0.01))) * span);
    sample_grid(sample)
}

/// The share of a square's 16 equal cells whose middles nothing covers.
pub(super) fn sample_grid<T: Eq>(mut sample: impl FnMut(f32, f32) -> Option<Cover<T>>) -> f32 {
    // A single convex brush covering the four outer cell centers also
    // covers every interior sample. Different brushes can leave a gap.
    let corners = [
        sample(-0.75, -0.75),
        sample(-0.75, 0.75),
        sample(0.75, -0.75),
        sample(0.75, 0.75),
    ];
    if matches!(corners[0], Some(Cover::Brush(_))) && corners[1..].iter().all(|c| *c == corners[0])
    {
        return 0.;
    }
    let mut count = corners.iter().filter(|c| c.is_none()).count();
    for x in [-0.25, 0.25] {
        for y in [-0.75, -0.25, 0.25, 0.75] {
            count += usize::from(sample(x, y).is_none());
        }
        for y in [-0.75, 0.75] {
            count += usize::from(sample(y, x).is_none());
        }
    }
    count as f32 / 16.
}

#[test]
fn proxy_area_crosses_an_occluding_edge() {
    use glam::Vec3;
    let coverage = |radius, edge| {
        let cover = |p: Vec3| (p.y >= edge).then_some(Cover::Brush(()));
        let at = Vec3::X * 100.;
        proxy_fraction(Vec3::ZERO, -Vec3::Y, Vec3::Z, at, radius, 1., cover)
    };
    assert_eq!(coverage(8., 0.), 0.5);
    assert_eq!(coverage(8., 2.), 0.75);
    assert_eq!(coverage(2., 2.), 1.);
    assert_eq!(coverage(2., -2.), 0.);
    let gap = |cover: fn(bool) -> Cover<bool>| {
        let both_sides = |p: Vec3| (p.y.abs() > 2.).then_some(cover(p.y.is_sign_negative()));
        let at = Vec3::X * 100.;
        proxy_fraction(Vec3::ZERO, -Vec3::Y, Vec3::Z, at, 8., 1., both_sides)
    };
    assert_eq!(gap(Cover::Brush), 0.5, "between two brushes");
    assert_eq!(gap(|_| Cover::Shape), 0.5, "through the middle of a ring");
    // One brush before the corners hides all; anything else is looked at whole.
    for (cover, looks) in [(Cover::Brush(()), 4), (Cover::Shape, 16)] {
        let calls = std::cell::Cell::new(0);
        let hidden = |_, _| {
            calls.set(calls.get() + 1);
            Some(cover)
        };
        assert_eq!((sample_grid(hidden), calls.get()), (0., looks));
    }
}
