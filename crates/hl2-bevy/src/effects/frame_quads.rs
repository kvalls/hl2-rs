//! Quads added every frame from the scene: env_beam segments and active stunsticks' halos.
use super::Effects;
use crate::gameplay::Gameplay;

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

/// env_sprite quads this frame; glows are hidden where the world blocks the line to them.
pub(super) fn env_sprites(
    game: &Gameplay,
    effects: &mut Effects,
    physics: &hl2_simulation::physics::Physics,
    view: ([f32; 3], glam::Vec3),
) {
    let (eye, forward) = effect_view(game, view);
    let right = forward.cross(glam::Vec3::Z).normalize_or(glam::Vec3::Y);
    let up = right.cross(forward).normalize_or(glam::Vec3::Z);
    let states = &game.scene.states;
    let source = &mut effects.source;
    let sprites = &source.sprites;
    let size = |m: &str| {
        let image = &sprites.get(m)?.image;
        Some((f32::from(image.width), f32::from(image.height)))
    };
    let position = |id: usize| states.get(id).filter(|s| !s.killed).map(|s| s.origin);
    let visible = |p: glam::Vec3| {
        physics
            .brush_ray(eye, p)
            .is_none_or(|hit| hit.distance(p) < 8.)
    };
    game.scene
        .sprites
        .quads((eye, right, up), position, size, visible, &mut source.quads);
}

/// env_lightglow halos this frame, hidden where the world blocks the line to them.
pub(super) fn env_lightglows(
    game: &Gameplay,
    effects: &mut Effects,
    physics: &hl2_simulation::physics::Physics,
    view: ([f32; 3], glam::Vec3),
) {
    let (eye, _) = effect_view(game, view);
    let states = &game.scene.states;
    let pose = |id: usize| {
        let s = states.get(id).filter(|s| !s.killed)?;
        Some((s.origin, s.rotation * glam::Vec3::X))
    };
    let visible = |p: glam::Vec3| {
        physics
            .brush_ray(eye, p)
            .is_none_or(|hit| hit.distance(p) < 8.)
    };
    game.scene
        .lightglows
        .quads(eye, pose, visible, &mut effects.source.quads);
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
fn point_light(game: &Gameplay, point: glam::Vec3) -> glam::Vec3 {
    game.world
        .lighting
        .as_deref()
        .map_or(glam::Vec3::ONE, |data| {
            let state = data.state_at(point);
            let ambient = state.ambient.iter().sum::<glam::Vec3>() / 6.;
            state.lights.iter().fold(ambient, |sum, light| {
                sum + light.color * light.attenuation_at(point)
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

/// env_beam segments this frame, facing [`effect_view`].
pub(super) fn env_beams(game: &Gameplay, effects: &mut Effects, view: ([f32; 3], glam::Vec3)) {
    let scene = &game.scene;
    let states = &scene.states;
    let view = effect_view(game, view);
    let Effects { source, rng, .. } = effects;
    let position = |id: usize| states.get(id).filter(|s| !s.killed).map(|s| s.origin);
    scene.beams.quads(
        scene.time,
        view,
        position,
        &mut || xorshift(rng),
        &mut source.quads,
    );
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
