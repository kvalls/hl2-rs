// Distance fog (Source SDK common_ps_fxc.h CalcPixelFogFactor, BlendPixelFog) from the view's
// DistanceFog (src/fog.rs): `be` is where it starts and ends, `base_color.a` its greatest density,
// `directional_light_exponent` 1 where the distance is measured from the eye, 0 where along the view.
// A camera without the component binds none. From @OrbitalMan's PR #5.
@if(DISTANCE_FOG)
import bevy_pbr::render::mesh_view_bindings::{view, fog};
@if(DISTANCE_FOG)
import bevy_pbr::render::view_transformations::position_world_to_view;

/// How far a place has gone into the fog, 0 to 1. Squared, as the engine does it.
@if(DISTANCE_FOG)
fn fog_factor(world: vec3<f32>) -> f32 {
    if fog.base_color.a <= 0.0 { return 0.0; }
    // An eye in the water: what stands over it is not in it.
    let over = world.y > fog.directional_light_color.g;
    if fog.directional_light_color.r < -0.5 && over { return 0.0; }
    let radial = fog.directional_light_exponent > 0.5;
    let distance = select(-position_world_to_view(world).z, length(world - view.world_position), radial);
    let range = max(fog.be.y - fog.be.x, 1e-4);
    let factor = min(fog.base_color.a, saturate((distance - fog.be.x) / range));
    return factor * factor;
}
@if(!DISTANCE_FOG)
fn fog_factor(world: vec3<f32>) -> f32 {
    return 0.0;
}

@if(DISTANCE_FOG)
fn fog_color() -> vec3<f32> { return fog.base_color.rgb; }
@if(!DISTANCE_FOG)
fn fog_color() -> vec3<f32> { return vec3(0.0); }

// The view's water (src/rendering/water.rs) travels in the fog's unused sun color: 1 if there is any
// and -1 if the eye is in it, its height, 1 / the way through it after which nothing shows, and the
// seconds its waves run.
@if(DISTANCE_FOG)
fn water_seconds() -> f32 { return fog.directional_light_color.a; }
@if(!DISTANCE_FOG)
fn water_seconds() -> f32 { return 0.0; }
@if(DISTANCE_FOG)
fn has_water() -> bool { return fog.directional_light_color.r > 0.5; }
@if(!DISTANCE_FOG)
fn has_water() -> bool { return false; }

/// How much of a place under the view's water is lost in it, 0 (not under it) to 1: the share of the
/// way to the eye that is water (Source SDK common_ps_fxc.h, the alpha its water reads). Without
/// water 1, the alpha of all that is solid.
@if(DISTANCE_FOG)
fn water_depth(world: vec3<f32>) -> f32 {
    if !has_water() { return 1.0; }
    let under = fog.directional_light_color.g - world.y;
    let share = saturate(under / max(view.world_position.y - world.y, 1e-3));
    return saturate(share * -position_world_to_view(world).z * fog.directional_light_color.b);
}
@if(!DISTANCE_FOG)
fn water_depth(world: vec3<f32>) -> f32 { return 1.0; }

/// Light on its way to the eye, before exposure: it fades to the fog's colour.
@if(DISTANCE_FOG)
fn apply_fog(light: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    return mix(light, fog.base_color.rgb, fog_factor(world));
}
@if(!DISTANCE_FOG)
fn apply_fog(light: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    return light;
}
