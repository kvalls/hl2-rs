// A surface of water, or its underside (rules of the Source SDK's Water shader, water_ps2x_helper.h):
// what lies behind it, moved by the waves and mixed with the water's color by how much water is in
// the way, and over it the mirrored scene by Fresnel's fifth power. The scene's picture carries in
// its alpha how deep each place lies (source_fog.wesl, water_depth).
import package::shaders::source_fog::{fog_factor, fog_color, has_water, water_seconds};
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::{view, view_transmission_texture, view_transmission_sampler},
    view_transformations::position_world_to_view,
};

struct Look {
    color: vec4<f32>,
    range: vec4<f32>,
    tint: vec4<f32>,
    layers: vec4<f32>,
    waves: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: Look;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var waves: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var waves_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var mirror: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var mirror_sampler: sampler;

/// The waves at a place: their slope and, in `w`, their strength.
fn wave(at: vec2<f32>, seconds: f32) -> vec4<f32> {
    let frame = i32(seconds * look.waves.z) % i32(abs(look.waves.w));
    let uv = at + look.waves.xy * seconds;
    var sum = textureSample(waves, waves_sampler, uv, frame);
    let second = vec2(uv.x + uv.y, uv.y - uv.x) * 0.1 + look.layers.xy * seconds;
    let third = uv.yx * 0.45 + look.layers.zw * seconds;
    let coarse = textureSample(waves, waves_sampler, second, frame)
        + textureSample(waves, waves_sampler, third, frame);
    if look.waves.w > 0.0 { sum = 0.33 * (sum + coarse); }
    return vec4(2.0 * sum.xyz - 1.0, sum.w);
}

fn behind(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(view_transmission_texture, view_transmission_sampler, uv, 0.0);
}

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let world = mesh.world_position.xyz;
    let bump = wave(mesh.uv, water_seconds());
    let screen = (mesh.position.xy - view.viewport.xy) / view.viewport.zw;
    let own = look.color.rgb * view.exposure;
    if look.color.w > 0.5 {
        // From below everything is behind the surface, and the way to it is through water.
        let way = -position_world_to_view(world).z;
        let lost = saturate((way - look.range.x) / max(look.range.y - look.range.x, 1.0));
        let light = behind(screen + bump.xy * bump.w * look.range.z).rgb;
        return vec4(mix(light, own, lost), 1.0);
    }
    let still = behind(screen);
    let shift = bump.xy * bump.w * still.a;
    // What stands out of the water is not behind it.
    var bent = behind(screen + shift * look.range.z);
    if bent.a <= 0.0 { bent = still; }
    let deep = saturate(bent.a - 0.05);
    var light = mix(mix(bent.rgb, own, bent.a), own, deep);
    let to_eye = normalize(view.world_position - world);
    let facing = saturate(dot(vec3(bump.x, bump.z, bump.y), to_eye));
    let mirrors = select(0.0, look.tint.w, has_water());
    let share = pow(1.0 - facing, 5.0) * saturate(deep * 20.0) * mirrors;
    let mirrored = vec2(screen.x, 1.0 - screen.y) + shift * look.range.w;
    let over = textureSampleLevel(mirror, mirror_sampler, mirrored, 0.0).rgb * look.tint.rgb;
    light = mix(light, over, share);
    return vec4(mix(light, fog_color() * view.exposure, fog_factor(world)), 1.0);
}
