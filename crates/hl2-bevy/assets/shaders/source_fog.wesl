// World and 3D-skybox pixel fog (`common_ps_fxc.h` `CalcPixelFogFactor` / `BlendPixelFog`).
// Uses Bevy's per-camera `DistanceFog` uniform (`vb::fog`), strictly gated behind
// `@if(DISTANCE_FOG)` so cameras without `DistanceFog` (like `ViewmodelCamera`) never bind it.
import bevy_pbr::render::{
    mesh_view_bindings as vb,
    view_transformations::position_world_to_view,
};

// The view's water travels in the fog's unused sun colour (src/fog.rs). Its red says where the
// eye is: 1 in the water, -1 above a surface, 0 without water; green is the surface's height and
// blue 1 / ($fogend - $fogstart), for the eye above it.

// What stands over the water is not in it: an eye down there sees it through the surface only.
@if(DISTANCE_FOG)
fn over_the_water(world_pos: vec3<f32>) -> bool {
    return vb::fog.directional_light_color.r > 0.5
        && world_pos.y > vb::fog.directional_light_color.g + 0.5;
}

@if(DISTANCE_FOG)
fn fog_factor(world_pos: vec3<f32>) -> f32 {
    let max_density = vb::fog.base_color.a;
    let start = vb::fog.be.x;
    let end = vb::fog.be.y;
    if max_density <= 0.0 || end <= start + 1e-4 || over_the_water(world_pos) {
        return 0.0;
    }
    var dist: f32;
    if vb::fog.directional_light_exponent > 0.5 {
        dist = length(world_pos - vb::view.world_position);
    } else {
        dist = max(-position_world_to_view(world_pos).z, 0.0);
    }
    let f = min(max_density, clamp((dist - start) / (end - start), 0.0, 1.0));
    return f * f;
}

@if(!DISTANCE_FOG)
fn fog_factor(world_pos: vec3<f32>) -> f32 {
    return 0.0;
}

@if(DISTANCE_FOG)
fn has_water_depth_plane(surface_y: f32) -> bool {
    return vb::fog.directional_light_color.r < -0.5
        && abs(surface_y - vb::fog.directional_light_color.g) < 4.0;
}

@if(!DISTANCE_FOG)
fn has_water_depth_plane(surface_y: f32) -> bool {
    return false;
}

/// How much of a place under that surface is lost in the water, 0 (not under it) to 1
/// (`common_ps_fxc.h` `CalcWaterFogAlpha`): the share of the way to the eye that is water,
/// times that way, over the fog's range.
@if(DISTANCE_FOG)
fn water_depth_alpha(world_pos: vec3<f32>) -> f32 {
    if vb::fog.directional_light_color.r >= -0.5 {
        return 1.0;
    }
    let water_y = vb::fog.directional_light_color.g;
    let depth_from_water = water_y - world_pos.y;
    if depth_from_water <= 0.0 {
        return 0.0;
    }
    let frac = clamp(depth_from_water / max(vb::view.world_position.y - world_pos.y, 1e-4), 0.0, 1.0);
    let way = -position_world_to_view(world_pos).z;
    return clamp(frac * way * vb::fog.directional_light_color.b, 0.0, 1.0);
}

@if(!DISTANCE_FOG)
fn water_depth_alpha(world_pos: vec3<f32>) -> f32 {
    return 1.0;
}

/// Blends an unexposed linear RGB color toward linear fog color.
@if(DISTANCE_FOG)
fn apply_fog(rgb: vec3<f32>, world_pos: vec3<f32>) -> vec3<f32> {
    return mix(rgb, vb::fog.base_color.rgb, fog_factor(world_pos));
}

@if(!DISTANCE_FOG)
fn apply_fog(rgb: vec3<f32>, world_pos: vec3<f32>) -> vec3<f32> {
    return rgb;
}

/// Blends an already-exposed linear RGB color toward `fog.rgb * view.exposure`.
@if(DISTANCE_FOG)
fn apply_fog_exposed(rgb: vec3<f32>, world_pos: vec3<f32>) -> vec3<f32> {
    return mix(rgb, vb::fog.base_color.rgb * vb::view.exposure, fog_factor(world_pos));
}

@if(!DISTANCE_FOG)
fn apply_fog_exposed(rgb: vec3<f32>, world_pos: vec3<f32>) -> vec3<f32> {
    return rgb;
}

/// Attenuates additive surfaces toward black as fog thickens so they do not glow through fog.
@if(DISTANCE_FOG)
fn apply_fog_additive(rgb: vec3<f32>, world_pos: vec3<f32>) -> vec3<f32> {
    return rgb * (1.0 - fog_factor(world_pos));
}

@if(!DISTANCE_FOG)
fn apply_fog_additive(rgb: vec3<f32>, world_pos: vec3<f32>) -> vec3<f32> {
    return rgb;
}

/// Blends `DecalModulate` outputs toward neutral so fogged mod2x decals do not darken geometry.
@if(DISTANCE_FOG)
fn apply_fog_modulate(rgb: vec3<f32>, neutral: vec3<f32>, world_pos: vec3<f32>) -> vec3<f32> {
    return mix(rgb, neutral, fog_factor(world_pos));
}

@if(!DISTANCE_FOG)
fn apply_fog_modulate(rgb: vec3<f32>, neutral: vec3<f32>, world_pos: vec3<f32>) -> vec3<f32> {
    return rgb;
}
