import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{view, view_transmission_texture};
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var effect_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var effect_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var<uniform> parameters: vec4<f32>;
fn srgb_to_linear(color: vec3<f32>) -> vec3<f32> {
    return select(pow((color + vec3(0.055)) / 1.055, vec3(2.4)), color / 12.92, color <= vec3(0.04045));
}
fn linear_to_srgb(color: vec3<f32>) -> vec3<f32> {
    return select(1.055 * pow(color, vec3(1.0 / 2.4)) - 0.055, color * 12.92, color <= vec3(0.0031308));
}
@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    var color = textureSample(effect_texture, effect_sampler, mesh.uv);
    color.a = select(color.a, 1.0, parameters.y > 0.5);
    // DecalModulate (w = 2): alpha test GREATER 0, mod2x of the frame (2 x texture, blended
    // DST_COLOR x SRC + SRC_COLOR x DST, so half the multiplier is returned: the 8-bit target
    // clamps the output to 1 before blending) with TONEMAP_SCALE_NONE. The lit frame is the
    // multiplicand, so neither the vertex light (studio decals carry one for lit decals) nor
    // exposure applies.
    if parameters.w > 1.5 {
        if color.a < parameters.x { discard; }
        return vec4(0.5 * srgb_to_linear(color.rgb * parameters.z), 1.0);
    }
    // Lit decals (w = 1, DecalBaseTimesLightmapAlphaBlend): texture x the linear light
    // of the surface beneath (vertex colour) x exposure, as the world is lit.
    if parameters.w > 0.5 {
        if color.a < parameters.x { discard; }
        return vec4(srgb_to_linear(color.rgb) * mesh.color.rgb * view.exposure, color.a);
    }
    // Spotlights (w = -1): Source's Sprite shader reads and writes without sRGB, so its sprites add
    // to the frame's gamma values (sprite_dx9 $nosrgb, TONEMAP_SCALE_GAMMA). Returned is what that
    // adds in linear light over the frame below. A beam fades out along its texture's v.
    if parameters.w < -0.5 {
        let shade = select(1.0, 1.0 - mesh.uv.y, parameters.w < -1.5);
        let light = color.rgb * mesh.color.rgb * color.a * shade * pow(view.exposure, 1.0 / 2.2);
        let below = saturate(textureLoad(view_transmission_texture, vec2<i32>(mesh.position.xy), 0).rgb);
        return vec4(srgb_to_linear(saturate(linear_to_srgb(below) + light)) - below, 1.0);
    }
    color *= mesh.color;
    if color.a < parameters.x { discard; }
    // Source sprite shaders end in FinalOutput TONEMAP_SCALE_LINEAR (camera exposure).
    return vec4(srgb_to_linear(color.rgb * parameters.z) * view.exposure, color.a);
}
