import package::shaders::source_fog as fog;
import package::shaders::source_uniforms::material;
@if(SOURCE_VERTEX_STAGE)
import package::shaders::model_pose::pose_model;
@if(SOURCE_VERTEX_STAGE)
import bevy_pbr::render::forward_io::Vertex;
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_functions;
import bevy_pbr::render::mesh_view_bindings::{view, clustered_lights, lights, directional_shadow_textures, directional_shadow_textures_comparison_sampler, view_transmission_texture, view_transmission_sampler};
import bevy_render::maths::orthonormalize;
import bevy_pbr::render::clustered_forward;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var base_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var base_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var lightmap_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var lightmap_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(6) var iris_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(7) var iris_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(8) var detail_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(9) var detail_sampler: sampler;

@group(constants::MATERIAL_BIND_GROUP) @binding(10) var envmap_texture: texture_cube<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(11) var envmap_sampler: sampler;
// $selfillummask on models, $blendmodulatetexture on WorldVertexTransition.
@group(constants::MATERIAL_BIND_GROUP) @binding(12) var aux_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(13) var aux_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(14) var bump2_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(15) var envmap_mask_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(16) var envmap_mask_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(17) var lightmap_bump_texture: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(18) var flashlight_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(19) var flashlight_sampler: sampler;
// Iris projections, two world-space rows per eye mesh; the mesh's second UV holds its slot.
@group(constants::MATERIAL_BIND_GROUP) @binding(20) var<storage, read> eye_rows: array<vec4<f32>>;
// Per-frame material values (tint colour, texture transform columns), four rows per slot.
@group(constants::MATERIAL_BIND_GROUP) @binding(21) var<storage, read> material_rows: array<vec4<f32>>;
// Model lighting rows (material_slots::lighting, 31 rows per slot).
@group(constants::MATERIAL_BIND_GROUP) @binding(22) var<storage, read> light_rows: array<vec4<f32>>;
// Dynamic lights on the world (material_slots), after the 1024 model lighting slots.
const DLIGHT_ROW: u32 = 31744u;
fn dlight_count() -> u32 { return u32(light_rows[DLIGHT_ROW].x); }
// What light `i` adds at `p` to a surface with face normal `n`, and the direction to it. Retail
// lights a surface up to 15 units behind it, with min(2, (1 - d²/r²) * minlight * r²/d²).
struct Dlight { color: vec3<f32>, to: vec3<f32> }
fn dlight(i: u32, p: vec3<f32>, n: vec3<f32>) -> Dlight {
    let at = light_rows[DLIGHT_ROW + 1u + 2u * i];
    let color = light_rows[DLIGHT_ROW + 2u + 2u * i];
    let to = at.xyz - p;
    let square = dot(to, to);
    let reach = at.w * at.w;
    var f = 0.0;
    if square < reach && dot(to, n) >= -15.0 {
        f = min((1.0 - square / reach) * select(1.0, color.w * reach / square, square > 0.0), 2.0);
    }
    return Dlight(color.rgb * f, to * inverseSqrt(max(square, 1e-6)));
}
// $phongexponenttexture (red exponent, green albedo-tint mask); white when absent.
@group(constants::MATERIAL_BIND_GROUP) @binding(23) var phong_exponent_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(24) var phong_exponent_sampler: sampler;
// The linear light on a baked model's brightest side from which it reflects in full.
const FULL_REFLECTION_LIGHT: f32 = 0.1;
// The scene clock in seconds: material_rows' last row (it pauses with the game).
fn scene_time() -> f32 { return material_rows[arrayLength(&material_rows) - 1u].x; }
fn material_tint() -> vec4<f32> {
    if material.dynamic.x < 0.0 || material.dynamic.y < 0.5 { return material.tint; }
    return vec4(material_rows[u32(material.dynamic.x) * 4u].rgb, material.tint.a);
}
fn material_secondary_uv() -> mat3x3<f32> {
    if material.dynamic.x < 0.0 { return material.secondary_uv; }
    let row = u32(material.dynamic.x) * 4u;
    return mat3x3(material_rows[row + 1u].xyz, material_rows[row + 2u].xyz, material_rows[row + 3u].xyz);
}
// Model lighting from its entity's slot when the draw's MeshTag (> 0) or material.dynamic.z
// names one, else the material's own.
@if(SOURCE_MODEL_LIT)
fn light_slot_index(instance_index: u32) -> i32 {
    let tag = mesh_functions::get_tag(instance_index);
    if tag > 0u { return i32(tag - 1u); }
    return select(-1, i32(material.dynamic.z), material.dynamic.z >= 0.0);
}
@if(SOURCE_MODEL_LIT || SOURCE_PROP_LAMPS)
fn light_row(slot: i32, i: u32) -> vec4<f32> { return light_rows[u32(slot) * 31u + i]; }
@if(SOURCE_MODEL_LIT)
fn light_params(slot: i32) -> vec4<f32> {
    if slot >= 0 { return light_row(slot, 0u); }
    return material.lighting.params;
}
@if(SOURCE_MODEL_LIT)
fn light_basis(slot: i32) -> mat4x4<f32> {
    if slot >= 0 { return mat4x4(light_row(slot, 1u), light_row(slot, 2u), light_row(slot, 3u), light_row(slot, 4u)); }
    return material.lighting.basis;
}
@if(SOURCE_MODEL_LIT)
fn light_ambient(slot: i32, i: u32) -> vec4<f32> {
    if slot >= 0 { return light_row(slot, 5u + i); }
    return material.lighting.ambient[i];
}
@if(SOURCE_MODEL_LIT || SOURCE_PROP_LAMPS)
fn light_position(slot: i32, i: u32) -> vec4<f32> {
    if slot >= 0 { return light_row(slot, 11u + i); }
    return material.lighting.position[i];
}
@if(SOURCE_MODEL_LIT || SOURCE_PROP_LAMPS)
fn light_color(slot: i32, i: u32) -> vec4<f32> {
    if slot >= 0 { return light_row(slot, 15u + i); }
    return material.lighting.color[i];
}
@if(SOURCE_MODEL_LIT || SOURCE_PROP_LAMPS)
fn light_direction(slot: i32, i: u32) -> vec4<f32> {
    if slot >= 0 { return light_row(slot, 19u + i); }
    return material.lighting.direction[i];
}
@if(SOURCE_MODEL_LIT || SOURCE_PROP_LAMPS)
fn light_attenuation(slot: i32, i: u32) -> vec4<f32> {
    if slot >= 0 { return light_row(slot, 23u + i); }
    return material.lighting.attenuation[i];
}
@if(SOURCE_MODEL_LIT || SOURCE_PROP_LAMPS)
fn light_spot(slot: i32, i: u32) -> vec4<f32> {
    if slot >= 0 { return light_row(slot, 27u + i); }
    return material.lighting.spot[i];
}
// SDK lightmappedgeneric_ps2_3_x.h CUBEMAP: reflection of the eye vector about the face
// normal, sampled in Source axes. Retail integer HDR stores cubemaps as linear/16 and
// multiplies by ENV_MAP_SCALE 16 (shaderapidx9 c30.z), so texels are capped at 16.
// World geometry derives the texture frame from screen-space derivatives.
// SDK world = mul(vNormal, [tangentS, tangentT, normal]), and VRAD's
// GetBumpNormals orients that frame with s and t, flipping it on left-handed faces.
// Directional bump weights project onto the SDK tangent-space basis.
const BUMP_BASIS_0: vec3<f32> = vec3<f32>(0.8164966, 0.0, 0.5773503);
const BUMP_BASIS_1: vec3<f32> = vec3<f32>(-0.4082483, 0.7071068, 0.5773503);
const BUMP_BASIS_2: vec3<f32> = vec3<f32>(-0.4082483, -0.7071068, 0.5773503);

fn tangent_normal(encoded: vec3<f32>, layer: f32) -> vec3<f32> {
    if (layer >= 0.0 && material.aux_params.y > 1.5) || material.aux_params.z > 1.5 {
        return vec3(0.408248 * (2.0 * encoded.r - encoded.g - encoded.b),
                    0.707107 * (encoded.g - encoded.b),
                    0.577350 * (encoded.r + encoded.g + encoded.b));
    }
    return encoded * 2.0 - 1.0;
}

@if(SOURCE_BUMP_LIGHTMAP)
fn rnm_baked_light(mesh: VertexOutput, normal_layer: f32) -> vec3<f32> {
    var raw = textureSample(envmap_mask_texture, envmap_mask_sampler, mesh.uv).rgb;
    if normal_layer >= 0.0 {
        raw = mix(raw, textureSample(bump2_texture, envmap_mask_sampler, mesh.uv).rgb, normal_layer);
    }
    var l0 = textureSample(lightmap_bump_texture, lightmap_sampler, mesh.uv_b, 0).rgb;
    var l1 = textureSample(lightmap_bump_texture, lightmap_sampler, mesh.uv_b, 1).rgb;
    var l2 = textureSample(lightmap_bump_texture, lightmap_sampler, mesh.uv_b, 2).rgb;
    let lights = dlight_count();
    if lights > 0u {
        let n = normalize(mesh.world_normal);
        let b0 = bump_normal(mesh, n, BUMP_BASIS_0);
        let b1 = bump_normal(mesh, n, BUMP_BASIS_1);
        let b2 = bump_normal(mesh, n, BUMP_BASIS_2);
        for (var i = 0u; i < lights; i++) {
            let light = dlight(i, mesh.world_position.xyz, n);
            let along = light.color / max(dot(light.to, n), 0.001);
            l0 += along * max(dot(light.to, b0), 0.0);
            l1 += along * max(dot(light.to, b1), 0.0);
            l2 += along * max(dot(light.to, b2), 0.0);
        }
    }
    if material.aux_params.z > 1.5 {
        let w = clamp(raw, vec3(0.0), vec3(1.0));
        return l0 * w.x + l1 * w.y + l2 * w.z;
    }
    let n = normalize(raw * 2.0 - 1.0);
    let dp = max(vec3(dot(n, BUMP_BASIS_0), dot(n, BUMP_BASIS_1), dot(n, BUMP_BASIS_2)), vec3(0.0));
    let dp2 = dp * dp;
    let sum = max(dp2.x + dp2.y + dp2.z, 1e-5);
    return (l0 * dp2.x + l1 * dp2.y + l2 * dp2.z) / sum;
}
// Studio lighting needs the direction of increasing U even when screen Y
// points down. Recover the handedness from increasing V on mirrored islands.
// Chosen when the pipeline is built (envmap_saturation.w bit 64), never by a runtime test.
fn studio_normal_bound() -> bool {
    @if(SOURCE_STUDIO_NORMAL) { return true; }
    @if(!SOURCE_STUDIO_NORMAL) { return false; }
}
fn unit(v: vec3<f32>) -> vec3<f32> { return v * inverseSqrt(max(dot(v, v), 1e-30)); }
// The normal `bump` (tangent space) names on a face with normal `n`. One frame reaches the end and
// `select` picks it: a branch per frame makes Metal's cost grow with the MSAA sample count (see
// docs/performance.md "The main pass cost").
fn bump_normal(mesh: VertexOutput, n: vec3<f32>, bump: vec3<f32>) -> vec3<f32> {
    let p = mesh.world_position.xyz;
    let dp1 = dpdx(p);
    let dp2 = dpdy(p);
    let duv1 = dpdx(mesh.uv);
    let duv2 = dpdy(mesh.uv);
    @if(SOURCE_STUDIO_NORMAL) {
        let turn = sign(duv1.x * duv2.y - duv1.y * duv2.x);
        let along_u = (dp1 * duv2.y - dp2 * duv1.y) * turn;
        let along_v = (dp2 * duv1.x - dp1 * duv2.x) * turn;
        let across = cross(n, along_u);
        let axis = unit(across);
        var s = cross(axis, n);
        var t = select(axis, -axis, dot(axis, along_v) < 0.0);
        var known = dot(across, across) >= 1e-20;
    }
    @if(!SOURCE_STUDIO_NORMAL) {
        let dp2perp = cross(dp2, n);
        let dp1perp = cross(n, dp1);
        var s = dp2perp * duv1.x + dp1perp * duv2.x;
        var t = dp2perp * duv1.y + dp1perp * duv2.y;
        var known = dot(s, s) >= 1e-20 && dot(t, t) >= 1e-20;
        s = unit(s);
        t = unit(t);
    }
    @if(VERTEX_TANGENTS) {
        // Studio VVD tangent S follows the same pose as the normal. W signs mirrored islands.
        let tangent = mesh.world_tangent;
        let side = cross(n, tangent.xyz);
        let given = abs(tangent.w) > 0.5 && dot(side, side) > 1e-10;
        let given_axis = unit(side);
        s = select(s, cross(given_axis, n), given);
        t = select(t, sign(tangent.w) * given_axis, given);
        known = known || given;
    }
    let bent = unit(bump.x * s + bump.y * t + bump.z * n);
    return select(n, bent, known && dot(bump, bump) >= 1e-10);
}
// A cubemap is a picture no lamp changes. A model with baked light of its own (color[0].w)
// reflects less of it the darker it is, so it does not shine in a room with its lamps off.
@if(SOURCE_ENVMAP && SOURCE_MODEL_LIT)
fn reflection_light(slot: i32) -> f32 {
    if light_color(slot, 0u).w < 0.5 { return 1.0; }
    var most = vec3(0.0);
    for (var i = 0u; i < 6u; i += 1u) { most = max(most, light_ambient(slot, i).xyz); }
    return saturate(dot(most, vec3(0.299, 0.587, 0.114)) / FULL_REFLECTION_LIGHT);
}
@if(SOURCE_ENVMAP)
fn envmap_specular(mesh: VertexOutput, base_alpha: f32, layer: f32) -> vec3<f32> {
    // specularFactor: $normalmapalphaenvmapmask (bump alpha), $envmapmask (RGB) and
    // $basealphaenvmapmask (1 - base alpha). Masks and bump maps use the base UVs.
    let flags = u32(material.envmap_saturation.w + 0.5);
    var mask = textureSample(envmap_mask_texture, envmap_mask_sampler, mesh.uv);
    if layer >= 0.0 {
        mask = mix(mask, textureSample(bump2_texture, envmap_mask_sampler, mesh.uv), layer);
    }
    var factor = vec3(1.0);
    if (flags & 4u) != 0u { factor *= mask.a; }
    if (flags & 2u) != 0u { factor *= mask.rgb; }
    if (flags & 1u) != 0u { factor *= 1.0 - base_alpha; }
    var n = normalize(mesh.world_normal);
    if (flags & 8u) != 0u { n = bump_normal(mesh, n, tangent_normal(mask.rgb, layer)); }
    let to_eye = view.world_position - mesh.world_position.xyz;
    var r = 2.0 * dot(n, to_eye) * n - to_eye;
    @if(SOURCE_MODEL_LIT) {
        // The viewmodel is drawn in camera space. Cubemaps are in the world.
        let slot = light_slot_index(mesh.instance_index);
        if light_params(slot).x > 0.5 { r = (light_basis(slot) * vec4(r, 0.0)).xyz; }
        factor *= reflection_light(slot);
    }
    var spec = min(textureSample(envmap_texture, envmap_sampler, vec3(r.x, -r.z, r.y)).rgb, vec3(16.0));
    spec *= factor;
    spec *= material.envmap_tint.xyz;
    spec = mix(spec, spec * spec, material.envmap_contrast.xyz);
    spec = mix(vec3(dot(spec, vec3(0.299, 0.587, 0.114))), spec, material.envmap_saturation.xyz);
    let fresnel = pow(1.0 - dot(n, normalize(to_eye)), 5.0);
    return spec * (fresnel * (1.0 - material.envmap_contrast.w) + material.envmap_contrast.w);
}
// Self-illumination (Source SDK vertexlit_and_unlit_generic_*ps2x.fxc, skin_ps20b.fxc):
// diffuse = lerp(diffuse, tint * albedo, mask), the mask from self_illum.w: 1 base alpha, 2 the
// $selfillummask RGB, both times the Fresnel ramp of the vertex normal facing the eye when
// aux_params.w (its brightness) is set; 3 the envmap mask alpha x 8, which keeps glowing past 1;
// 4 the whole surface, as much as its tint up to 1.
fn self_illumination(mesh: VertexOutput, rgb: vec3<f32>, glow: vec3<f32>, base_alpha: f32) -> vec3<f32> {
    let mode = material.self_illum.w;
    if mode > 3.5 {
        return max(0.0, 1.0 - material.self_illum.x) * rgb + glow;
    }
    if mode > 2.5 {
        let a = 8.0 * textureSample(envmap_mask_texture, envmap_mask_sampler, mesh.uv).a;
        return max(0.0, 1.0 - a) * rgb + a * glow;
    }
    var mask = vec3(base_alpha);
    if mode > 1.5 {
        mask = textureSample(aux_texture, aux_sampler, mesh.uv).rgb;
    }
    var illum = glow;
    let ramp = material.aux_params;
    if ramp.w != 0.0 {
        let facing = saturate(dot(normalize(mesh.world_normal), normalize(view.world_position - mesh.world_position.xyz)));
        mask *= saturate(pow(facing, ramp.z) * ramp.x + ramp.y);
        illum *= ramp.w;
    }
    return mix(rgb, illum, mask);
}
// WorldVertexTransition's blend (lightmappedgeneric_ps2_3_x.h): the vertex alpha, reshaped by
// $blendmodulatetexture into smoothstep(g - r, g + r, alpha) when aux_params.x is set.
fn second_base_blend(mesh: VertexOutput) -> f32 {
    let alpha = mesh.color.a;
    if material.aux_params.x < 0.5 { return alpha; }
    let modulation = textureSample(aux_texture, aux_sampler, mesh.uv);
    let low = saturate(modulation.g - modulation.r);
    let high = saturate(modulation.g + modulation.r);
    if high - low < 1e-4 { return step(low, alpha); }
    return smoothstep(low, high, alpha);
}
// Refract (Source SDK refract_ps2x.fxc): the frame behind the surface (Bevy's transmission copy,
// already exposed) read at the screen position moved by the normal map's xy times its alpha and
// $refractamount (self_illum.x), blurred by the 4-tap 3x3 box at 1/512 of the frame when
// $bluramount is set (self_illum.y), times $refracttint; plus the $envmap reflection masked by
// the normal alpha and bent by its normals, which makes the draw cover what is behind it.
// Without an envmap it blends by the normal alpha.
@if(SOURCE_REFRACT)
fn refraction_frame(uv: vec2<f32>) -> vec3<f32> {
    let at = clamp(uv, vec2(0.001), vec2(0.999));
    return textureSampleLevel(view_transmission_texture, view_transmission_sampler, at, 0.0).rgb;
}
// Aftershock (Source SDK aftershock_ps2x.fxc): the frame behind the shell of a shock wave, bent by
// two layers of moving bumps, blurred and tinted; phong_tint holds the silhouette's color and
// thickness, phong_fresnel the heights where the ground hides it and the blur.
@if(SOURCE_REFRACT)
fn aftershock(mesh: VertexOutput) -> vec4<f32> {
    let fall = vec2(0.0, fract(scene_time() * 0.1));
    let drift0 = textureSample(base_texture, base_sampler, mesh.uv * 3.0 - fall).xy * 0.03;
    let drift1 = textureSample(base_texture, base_sampler, mesh.uv * 16.0 - fall).xy * 0.03;
    let bump0 = textureSample(base_texture, base_sampler, mesh.uv + drift0).xyz * 2.0 - 1.0;
    let bump1 = textureSample(base_texture, base_sampler, mesh.uv * 8.0 + drift1).xyz * 2.0 - 1.0;
    let n = normalize(mesh.world_normal);
    let bent = bump_normal(mesh, n, bump0 + 0.5 * bump1);
    let to_eye = normalize(view.world_position - mesh.world_position.xyz);
    var mask = saturate(dot(to_eye, n) * (2.0 - material.phong_tint.w));
    mask *= smoothstep(material.phong_fresnel.x, material.phong_fresnel.y, n.y);
    mask *= mask;
    let rim = saturate(mask * (1.0 - mask) * 4.0);
    let screen = (mesh.position.xy - view.viewport.xy) / view.viewport.zw;
    let at = screen + (view.clip_from_world * vec4(bent, 0.0)).xy * (material.self_illum.x * mask);
    let blur = material.phong_fresnel.z * mask;
    let rgb = (refraction_frame(at)
        + refraction_frame(at + vec2(-0.0876, 0.9703) * blur)
        + refraction_frame(at + vec2(0.4802, 0.5651) * blur)
        + refraction_frame(at + vec2(0.1851, 0.1580) * blur)
        + refraction_frame(at + vec2(-0.2616, -0.0617) * blur)
        + refraction_frame(at + vec2(-0.5477, -0.6603) * blur)
        + refraction_frame(at + vec2(-0.5325, 0.0711) * blur)
        + refraction_frame(at + vec2(-0.0751, -0.8954) * blur)
        + refraction_frame(at + vec2(0.6384, 0.4054) * blur)) / 9.0;
    let tinted = rgb * mix(vec3(1.0), material_tint().rgb, mask);
    return vec4(tinted * (1.0 + rim * rim * rim * material.phong_tint.rgb), mask);
}
fn linear_to_srgb(color: vec3<f32>) -> vec3<f32> {
    return select(1.055 * pow(color, vec3(1.0 / 2.4)) - 0.055, color * 12.92, color <= vec3(0.0031308));
}
// Core (Source SDK core_ps2x.fxc), the ball of the Citadel's core: a flow map laid over it from
// three sides carries the bumps, which bend the frame behind the more the longer the line of
// sight runs inside. That length also picks a color, laid over by its alpha. The place and the
// width of the ball are the shader's own numbers. The second slot decodes sRGB, a flow map is not.
@if(SOURCE_REFRACT)
fn core_ball(mesh: VertexOutput) -> vec4<f32> {
    const CENTER = vec3(2688.0, 5170.0, -12139.0);
    const WIDTH = 430.0;
    let out = mesh.world_position.xyz - CENTER;
    let ray = normalize(mesh.world_position.xyz - view.world_position);
    let from_center = view.world_position - CENTER;
    let radius = 1.05 * length(out);
    let b = dot(from_center, ray);
    let half_chord = max(b * b - dot(from_center, from_center) + radius * radius, 0.0);
    let through = 2.0 * sqrt(half_chord) / WIDTH;
    // The map's axes.
    let side = normalize(vec3(out.x, -out.z, out.y));
    let at = 0.5 * (side + 1.0);
    let flow = abs(side.z) * linear_to_srgb(textureSample(iris_texture, iris_sampler, at.xy).rgb).xy
        + abs(side.y) * linear_to_srgb(textureSample(iris_texture, iris_sampler, at.xz).rgb).xy
        + abs(side.x) * linear_to_srgb(textureSample(iris_texture, iris_sampler, at.yz).rgb).xy;
    var flowing = mesh;
    flowing.uv = flow + fract(material.self_illum.zw * scene_time());
    let normal = textureSample(base_texture, base_sampler, flowing.uv);
    let offset = (normal.xy * 2.0 - 1.0) * (normal.a * material.self_illum.x * through);
    let screen = (mesh.position.xy - view.viewport.xy) / view.viewport.zw;
    var rgb = refraction_frame(screen + offset) * material_tint().rgb;
    let color = textureSample(aux_texture, aux_sampler, offset + vec2(through, material.phong_tint.x));
    rgb = mix(rgb, color.rgb, color.a);
    @if(SOURCE_ENVMAP) {
        if material.envmap_tint.w > 0.5 {
            // Unlike the other shaders this one takes an HDR cubemap as it is stored, a sixteenth.
            rgb += envmap_specular(flowing, 1.0, -1.0) / 16.0;
        }
    }
    return vec4(rgb, 1.0);
}
@if(SOURCE_REFRACT)
fn refract(mesh: VertexOutput) -> vec4<f32> {
    let flags = u32(material.self_illum.y + 0.5);
    if (flags & 32u) != 0u { return aftershock(mesh); }
    if (flags & 64u) != 0u { return core_ball(mesh); }
    // TextureScroll on $bumptransform moves the normal and tint textures together.
    let uv = mesh.uv + fract(material.self_illum.zw * scene_time());
    let normal = textureSample(base_texture, base_sampler, uv);
    let screen = (mesh.position.xy - view.viewport.xy) / view.viewport.zw;
    var alpha = normal.a;
    var tint = material_tint().rgb;
    @if(VERTEX_COLORS) {
        // $vertexcolormodulate: the vertex color tints the refraction and its alpha
        // scales both the warp and blended opacity (refract_ps2x.fxc COLORMODULATE).
        if (flags & 8u) != 0u {
            tint *= mesh.color.rgb;
            alpha *= mesh.color.a;
        }
    }
    let warp = screen + (normal.xy * 2.0 - 1.0) * (alpha * material.self_illum.x);
    if (flags & 16u) != 0u {
        let at = clamp(warp, vec2(0.001), vec2(0.999));
        return textureSampleLevel(view_transmission_texture, view_transmission_sampler, at, 0.0);
    }
    if (flags & 2u) != 0u {
        // REFRACTTINTTEXTURE: 2 x $refracttint x the texture (sRGB hardware-decoded). The second
        // slot clamps, so the scrolled coordinate wraps here, with its unwrapped gradients for the mips.
        let tinted = textureSampleGrad(iris_texture, iris_sampler, fract(uv), dpdx(uv), dpdy(uv));
        tint *= 2.0 * tinted.rgb;
    }
    var rgb = refraction_frame(warp);
    if (flags & 1u) != 0u {
        let f = 1.0 / 512.0;
        rgb = 0.4444 * refraction_frame(warp + vec2(-0.5 * f, -0.5 * f))
            + 0.2222 * refraction_frame(warp + vec2(f, -0.5 * f))
            + 0.2222 * refraction_frame(warp + vec2(-0.5 * f, f))
            + 0.1111 * refraction_frame(warp + vec2(f, f));
    }
    rgb *= tint;
    @if(SOURCE_ENVMAP) {
        if material.envmap_tint.w > 0.5 {
            rgb += envmap_specular(mesh, 1.0, -1.0) * view.exposure;
            alpha = 1.0;
        }
    }
    return vec4(rgb, alpha);
}
// VolumeClouds (Source SDK volume_clouds_vs20.fxc, volume_clouds_ps2x.fxc): three textures turn
// about their middle at 4, 2 and 1 times 0.065 radians a second, in ten layers from the highest
// down, each shifted along the view.
@if(SOURCE_CLOUDS)
fn clouds(mesh: VertexOutput) -> vec4<f32> {
    let n = normalize(mesh.world_normal);
    let eye = normalize(mesh.world_position.xyz - view.world_position);
    let lean = 0.005 * vec2(dot(eye, bump_normal(mesh, n, vec3(1.0, 0.0, 0.0))),
        dot(eye, bump_normal(mesh, n, vec3(0.0, 1.0, 0.0))));
    // Whole turns taken off: the middle and inner angles are multiples of the outer one.
    let angle = fract(scene_time() * 0.065 / 6.2831853) * 6.2831853;
    let outer = mat2x2(cos(angle), sin(angle), -sin(angle), cos(angle));
    let middle = outer * outer;
    let inner = middle * middle;
    let uv = mesh.uv - 0.5;
    var rgb = vec3(0.0);
    var through = 1.0;
    for (var j = 9.0; j >= 0.0; j -= 1.0) {
        let at = uv + lean * j;
        let a = textureSample(base_texture, base_sampler, saturate(inner * at + 0.5));
        let b = textureSample(iris_texture, iris_sampler, saturate(middle * at + 0.5));
        let c = textureSample(aux_texture, aux_sampler, saturate(outer * at + 0.5));
        let cover = 1.0 - (1.0 - a.a) * (1.0 - b.a) * (1.0 - c.a);
        // The shader's own numbers for its textures.
        let blend = saturate(pow(cover, mix(5.0, 0.8625, j / 9.0)));
        rgb = a.rgb * a.a + b.rgb * b.a + srgb_to_linear(c.rgb) * c.a + rgb * (1.0 - blend);
        through *= 1.0 - blend;
    }
    return vec4(rgb * view.exposure, 1.0 - through);
}
fn srgb_to_linear(color: vec3<f32>) -> vec3<f32> {
    return select(pow((color + vec3(0.055)) / 1.055, vec3(2.4)), color / 12.92, color <= vec3(0.04045));
}
@if(SOURCE_DETAIL)
fn detail_combine(mode: f32, a: vec4<f32>, d: vec4<f32>, f: f32) -> vec4<f32> {
    if mode < 0.5 {
        return vec4(a.rgb * mix(vec3(1.0), 2.0 * d.rgb, f), a.a);
    } else if mode < 1.5 {
        return vec4(a.rgb + f * d.rgb, a.a);
    } else if mode < 2.5 {
        return vec4(mix(a.rgb, d.rgb, f * d.a), a.a);
    } else if mode < 3.5 {
        return mix(a, d, f);
    } else if mode < 4.5 {
        return vec4(mix(a.rgb, d.rgb, f * (1.0 - a.a)), d.a);
    } else if mode > 6.5 && mode < 7.5 {
        let c = d.r + (d.a - d.r) * a.a;
        return vec4(a.rgb * (1.0 + (2.0 * c - 1.0) * f), a.a);
    } else if mode > 7.5 && mode < 8.5 {
        return mix(a, a * d, f);
    } else if mode > 8.5 && mode < 9.5 {
        return vec4(a.rgb, a.a + (a.a * d.a - a.a) * f);
    } else if mode > 19.5 && mode < 20.5 {
        return vec4(mix(a.rgb, d.rgb, d.a), a.a);
    } else if mode > 20.5 && mode < 21.5 {
        let k = saturate(2.0 * a.rgb);
        let m = saturate(k * d.a + (1.0 - d.a));
        return vec4(m * d.rgb, a.a);
    }
    return a;
}
@if(SOURCE_DETAIL)
fn detail_post_lighting(mode: f32, d: vec3<f32>, f: f32) -> vec3<f32> {
    if mode > 4.5 && mode < 5.5 {
        return f * d;
    } else if mode > 5.5 && mode < 6.5 {
        let m = select(4.0 * f, 1.0 / f, f >= 0.5);
        let add = select(-2.0 * f, 1.0 - 1.0 / f, f >= 0.5);
        return saturate(m * d + add);
    }
    return vec3(0.0);
}
// ModelLighting::apply_bake packs three normalized intensities in each w.
@if(SOURCE_MODEL_LIT)
fn height_level(slot: i32, i: u32) -> f32 {
    let packed = u32(light_ambient(slot, 2u + i / 3u).w);
    return f32((packed >> ((i % 3u) * 8u)) & 255u) / 255.0;
}
// Source ambient cube (faces in Source axes) with squared-normal weighting.
@if(SOURCE_MODEL_LIT)
fn ambient_light(slot: i32, n: vec3<f32>, height: f32) -> vec3<f32> {
    let s = vec3(n.x, -n.z, n.y);
    let n2 = s * s;
    let x = select(light_ambient(slot, 0u).xyz, light_ambient(slot, 1u).xyz, s.x < 0.0);
    let y = select(light_ambient(slot, 2u).xyz, light_ambient(slot, 3u).xyz, s.y < 0.0);
    let z = select(light_ambient(slot, 4u).xyz, light_ambient(slot, 5u).xyz, s.z < 0.0);
    let cube = n2.x * x + n2.y * y + n2.z * z;
    let inv_step = light_ambient(slot, 1u).w;
    if inv_step <= 0.0 { return cube; }
    let t = clamp((height - light_ambient(slot, 0u).w) * inv_step, 0.0, 11.0);
    let i = min(u32(t), 10u);
    return cube * mix(height_level(slot, i), height_level(slot, i+1u), t-f32(i));
}
// One local light's geometry: direction to the light, combined distance/spot
// attenuation, and its colour (shared by the diffuse and specular loops).
struct LightGeom {
    dir: vec3<f32>,
    atten: f32,
    color: vec3<f32>,
}
@if(SOURCE_MODEL_LIT || SOURCE_PROP_LAMPS)
fn light_geom(slot: i32, p: vec3<f32>, i: u32) -> LightGeom {
    let pos = light_position(slot, i);
    let kind = pos.w;
    let to_light = pos.xyz - p;
    let d2 = max(dot(to_light, to_light), 1e-6);
    let d = sqrt(d2);
    var l = to_light / d;
    var atten = 1.0;
    let dir = light_direction(slot, i).xyz;
    if kind > 1.5 {
        l = -dir;
    } else {
        atten = 1.0 / dot(light_attenuation(slot, i).xyz, vec3(1.0, d, d2));
        if kind > 0.5 {
            let spot_terms = light_spot(slot, i);
            let cos_theta = dot(dir, -l);
            var spot = max((cos_theta - spot_terms.y) * spot_terms.z, 0.0001);
            spot = clamp(pow(spot, spot_terms.x), 0.0, 1.0);
            atten *= spot;
        }
    }
    return LightGeom(l, atten, light_color(slot, i).xyz);
}
// The lamps with a light style that light static props (material_slots::prop_lamps): laid out as
// a model's lights, four to a slot, then the props' lists of them, four numbers to a row.
const LAMP_SLOT: i32 = 1027;
const LAMP_LIST_ROW: u32 = 32829u;
// What the lamps of a static prop give it at `p` now. `list` is where its list starts and how
// long it is.
@if(SOURCE_PROP_LAMPS)
fn prop_lamps(list: vec2<f32>, p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let start = u32(list.x + 0.5);
    let end = start + u32(list.y + 0.5);
    var sum = vec3(0.0);
    for (var i = start; i < end; i++) {
        let lamp = u32(light_rows[LAMP_LIST_ROW + i / 4u][i % 4u]);
        let slot = LAMP_SLOT + i32(lamp / 4u);
        if all(light_color(slot, lamp % 4u).rgb == vec3(0.0)) { continue; }
        let g = light_geom(slot, p, lamp % 4u);
        sum += g.color * max(dot(n, g.dir), 0.0) * g.atten;
    }
    return sum;
}
// SDK DoLighting: per light color * cosine (or half-Lambert) * distance/spot attenuation.
@if(SOURCE_MODEL_LIT)
fn model_light(slot: i32, p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var sum = ambient_light(slot, n, p.y);
    let params = light_params(slot);
    let count = i32(params.y);
    for (var i = 0; i < 4; i++) {
        if i >= count { break; }
        let g = light_geom(slot, p, u32(i));
        var cosine = dot(n, g.dir);
        if params.z > 0.5 {
            let h = cosine * 0.5 + 0.5;
            cosine = h * h;
        } else {
            cosine = max(cosine, 0.0);
        }
        sum += g.color * cosine * g.atten;
    }
    return sum;
}
// SDK PixelShaderDoSpecularLighting (the skin path $phong VertexLitGeneric takes): per light
// pow(saturate(R·L), exponent) * saturate(N·L) * color * atten, R the view ray reflected
// about N. Only called under SOURCE_PHONG; dead in other lit variants.
@if(SOURCE_MODEL_LIT)
fn model_specular(slot: i32, p: vec3<f32>, n: vec3<f32>, v: vec3<f32>, exponent: f32) -> vec3<f32> {
    let r = 2.0 * n * dot(n, v) - v;
    var sum = vec3(0.0);
    let params = light_params(slot);
    let count = i32(params.y);
    for (var i = 0; i < 4; i++) {
        if i >= count { break; }
        let g = light_geom(slot, p, u32(i));
        let ldotr = saturate(dot(r, g.dir));
        sum += g.color * pow(max(ldotr, 1e-5), exponent) * saturate(dot(n, g.dir)) * g.atten;
    }
    return sum;
}
// The resolved $phong constants for one fragment: the exponent, the combined
// mask × fresnel-ranges × boost scale, and the specular tint.
struct PhongTerms {
    exponent: f32,
    scale: f32,
    tint: vec3<f32>,
}
// Exponent and tint come from the exponent texture when bumped (the skin fast path
// otherwise reads neither); the mask is the bump alpha or the base alpha.
fn phong_resolve(albedo: vec3<f32>, base_alpha: f32, normal_alpha: f32, uv: vec2<f32>, n: vec3<f32>, v: vec3<f32>) -> PhongTerms {
    let spec = material.phong_spec;
    let flags = u32(spec.w + 0.5);
    let tex_bound = (flags & 1u) != 0u;
    // SDK fast path (FASTPATH_NOBUMP) needs no bump map, no exponent texture and none of
    // the extra features (flag 4); off it the exponent sampler is always read, bound to
    // TEXTURE_WHITE when the material has no exponent texture (skin_dx9_helper.cpp).
    let textured = tex_bound || studio_normal_bound() || (flags & 4u) != 0u;
    var texel = vec4(1.0);
    if tex_bound {
        texel = textureSample(phong_exponent_texture, phong_exponent_sampler, uv);
    }
    var exponent = spec.x;
    if spec.y != 0.0 {
        exponent = select(max(spec.y, 0.0), 1.0 + spec.y * texel.r, textured);
    } else if spec.x < 0.0 {
        exponent = select(0.0, 1.0 + 149.0 * texel.r, textured);
    }
    var mask = base_alpha;
    if (flags & 2u) == 0u && textured {
        mask = normal_alpha;
    }
    let f = saturate(1.0 - dot(n, v));
    let g = f * f - 0.5;
    let ranges = material.phong_fresnel;
    let fresnel = ranges.y + select(ranges.x, ranges.z, g >= 0.0) * g;
    // FASTPATH_NOBUMP keeps a white tint. The green-channel tint mask
    // requires the actual exponent texture, never its white fallback.
    var tint = select(vec3(1.0), material.phong_tint.rgb, textured);
    if tint.x < 0.0 {
        tint = select(vec3(1.0), mix(vec3(1.0), albedo, texel.g), tex_bound);
    }
    return PhongTerms(exponent, mask * fresnel * spec.z, tint);
}
// SDK DoSpecularFlashlight multiplies this response by the diffuse beam.
fn flashlight_specular(to: vec3<f32>, n: vec3<f32>, v: vec3<f32>, exponent: f32) -> f32 {
    let r = 2.0 * n * dot(n, v) - v;
    return pow(max(saturate(dot(r, normalize(-to))), 1e-5), exponent);
}
// Shared cookie, Lambert and distance calculation for world and viewmodel fragments.
// xyz is added diffuse light; w carries attenuation for the world's shadow blend.
fn flashlight_base(to: vec3<f32>, n: vec3<f32>, projected: vec3<f32>, near: f32, far: f32, linear: f32) -> vec4<f32> {
    if linear <= 0.0 || projected.z <= near { return vec4(0.0); }
    let xy = projected.xy / projected.z;
    if abs(xy.x) > 1.0 || abs(xy.y) > 1.0 { return vec4(0.0); }
    let cookie = textureSampleLevel(flashlight_texture, flashlight_sampler, vec2(xy.x, -xy.y) * 0.5 + 0.5, 0.0).rgb;
    let dist = max(length(to), 0.001);
    let atten = saturate(linear / dist);
    let fade = clamp((dist - far) / (-0.4 * far), 0.0, 1.0);
    let lambert = saturate(dot(n, -to / dist));
    return vec4(cookie * atten * lambert * fade, atten);
}
// Positions, normals and the eye direction are all in lighting space here.
@if(SOURCE_MODEL_LIT)
fn viewmodel_flashlight(p: vec3<f32>, n: vec3<f32>, v: vec3<f32>, exponent: f32) -> vec4<f32> {
    if material.viewmodel_flashlight.limits.z < 0.5 { return vec4(0.0); }
    let to = p - material.viewmodel_flashlight.origin_linear.xyz;
    let beam = flashlight_base(to, n,
        (material.viewmodel_flashlight.world_to_beam * vec4(p, 1.0)).xyz,
        material.viewmodel_flashlight.limits.x, material.viewmodel_flashlight.limits.y,
        material.viewmodel_flashlight.origin_linear.w).rgb;
    var spec = 0.0;
    @if(SOURCE_PHONG) {
        if any(beam > vec3(0.0)) {
            spec = flashlight_specular(to, n, v, exponent);
        }
    }
    return vec4(beam, spec);
}
// Eight-sample Poisson footprint (SDK shader's sampling data), independently applied to
// Bevy's reverse-Z spotlight map. The engine-generated noise/jitter stream is not installed;
// this stable 32-pixel tile supplies rotation without a per-frame texture or CPU update.
const FLASHLIGHT_POISSON = array<vec2<f32>, 8>(
        vec2(0.3475, 0.0042), vec2(0.8806, 0.3430), vec2(-0.0041, -0.6197), vec2(0.0472, 0.4964),
        vec2(-0.3730, 0.0874), vec2(-0.9217, -0.3177), vec2(-0.6289, 0.7388), vec2(0.5744, -0.7741));
fn flashlight_shadow(id: u32, delta: vec3<f32>, direction: vec3<f32>, pixel: vec2<f32>) -> f32 {
    let light = &clustered_lights.data[id];
    let projected = transpose(orthonormalize(-direction)) * delta;
    let distance = -projected.z;
    let uv = projected.xy / (distance * (*light).spot_light_tan_angle) * vec2(0.5, -0.5) + vec2(0.5);
    let depth = min(1.0, (*light).shadow_map_near_z / distance + 0.0005);
    let tile = vec2<u32>(pixel) % vec2<u32>(32u);
    var hash = tile.x * 1664525u + tile.y * 1013904223u + 2246822519u;
    hash = (hash ^ (hash >> 16u)) * 3266489917u;
    let rotation = normalize(vec2<f32>(f32(hash & 65535u), f32(hash >> 16u)) / 32767.5 - vec2(1.0));

    var coverage = 0.0;
    for (var sample = 0u; sample < 8u; sample++) {
        let offset = mat2x2(rotation, vec2(-rotation.y, rotation.x)) * FLASHLIGHT_POISSON[sample] * (6.0 / 1024.0);
        @if(NO_ARRAY_TEXTURES_SUPPORT) {
            coverage += textureSampleCompareLevel(directional_shadow_textures, directional_shadow_textures_comparison_sampler, uv + offset, depth);
        }
        @if(!NO_ARRAY_TEXTURES_SUPPORT) {
            coverage += textureSampleCompareLevel(directional_shadow_textures, directional_shadow_textures_comparison_sampler,
            uv + offset, i32(id) + lights.spot_light_shadowmap_offset, depth);
        }
    }
    return coverage * 0.125;
}
// The HEV flashlight (SDK common_flashlight_fxc.h DoFlashlight), from the host's spot light: its cone
// uses the cookie's square projection (the round cookie fits the cone), its radius is the
// linear attenuation, its range the far plane, its near-plane field the near plane. The projected
// cookie times saturate(linear / d), the Lambert term and the far fade (from 60 % of far).
fn flashlight(world_position: vec4<f32>, n: vec3<f32>, frag_coord: vec2<f32>, eye_dir: vec3<f32>, exponent: f32) -> vec4<f32> {
    let view_z = (view.view_from_world * vec4(world_position.xyz, 1.0)).z;
    let cluster = clustered_forward::view_fragment_cluster_index(frag_coord, view_z, false);
    let ranges = clustered_forward::unpack_clusterable_object_index_ranges(cluster);
    for (var i = ranges.first_spot_light_index_offset; i < ranges.first_reflection_probe_index_offset; i++) {
        let light_id = clustered_forward::get_clusterable_object_id(i);
        let light = &clustered_lights.data[light_id];
        if (*light).position_radius.w <= 0.0 { return vec4(0.0); }
        var d = vec3((*light).light_custom_data.x, 0.0, (*light).light_custom_data.y);
        d.y = sqrt(max(0.0, 1.0 - d.x * d.x - d.z * d.z));
        if ((*light).flags & 2u) != 0u { d.y = -d.y; }
        var up = vec3(0.0, 1.0, 0.0) - d * d.y;
        if dot(up, up) < 1e-6 { up = vec3(0.0, 0.0, -1.0); }
        up = normalize(up);
        let right = cross(d, up);
        let to = world_position.xyz - (*light).position_radius.xyz;
        let tan_half = (*light).spot_light_tan_angle;
        let projected = vec3(dot(to, right) / tan_half, dot(to, up) / tan_half, dot(to, d));
        let beam = flashlight_base(to, n, projected, (*light).shadow_map_near_z, (*light).range, (*light).position_radius.w);
        // Avoid all shadow taps for fragments receiving no flashlight contribution.
        if all(beam.rgb <= vec3(0.0)) { return vec4(0.0); }
        var shadow = 1.0;
        if ((*light).flags & 1u) != 0u {
            let visibility = flashlight_shadow(light_id, to, d, frag_coord);
            // SDK DoFlashlight: the 0.35 fill light is reduced with distance attenuation.
            shadow = mix(mix(visibility, 1.0, 0.35), visibility, beam.a);
        }
        // w: pow(saturate(R·L), exponent) for the $phong flashlight specular (SDK
        // DoSpecularFlashlight multiplies it into the diffuse term).
        var spec = 0.0;
        @if(SOURCE_PHONG) {
            spec = flashlight_specular(to, n, eye_dir, exponent);
        }
        return vec4(beam.rgb * shadow, spec);
    }
    return vec4(0.0);
}
fn has_spot_lights() -> bool {
    if lights.cluster_dimensions.w != 1u { return true; }
    let ranges = clustered_forward::unpack_clusterable_object_index_ranges(0u);
    return ranges.first_spot_light_index_offset < ranges.first_reflection_probe_index_offset;
}
// DecalModulate multiplies the frame's gamma values by 2 x texture (mod2x, no sRGB write); this
// target blends in linear light. A linear factor can only agree for one brightness of the frame:
// this one is right on a surface of gamma 0.3, an ordinary wall indoors, and near it elsewhere.
// Gray 0.5 leaves every surface as it is.
fn mod2x_factor(texel: vec3<f32>) -> vec3<f32> {
    let frame = vec3(0.3);
    return srgb_to_linear(2.0 * texel * frame) / srgb_to_linear(frame);
}
// On plain VertexLitGeneric models the rasterizer interpolates the light between vertices.
// Lit draws ignore authored RGB, so reuse those channels and leave alpha intact.
@if(SOURCE_VERTEX_STAGE)
@vertex
fn vertex(input: Vertex) -> VertexOutput {
    var mesh = pose_model(input);
    let slot = light_slot_index(input.instance_index);
    if light_params(slot).x > 0.5 {
        let basis = light_basis(slot);
        let p = (basis * mesh.world_position).xyz;
        let n = normalize((basis * vec4(mesh.world_normal, 0.0)).xyz);
        mesh.color = vec4(model_light(slot, p, n), mesh.color.a);
    }
    return mesh;
}
@if(!SOURCE_VERTEX_STAGE)
@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let no_fog = (u32(material.envmap_saturation.w + 0.5) & 32u) != 0u;
    // WindowImposter (Source SDK windowimposter_ps2x.fxc): the cubemap along the eye-to-vertex
    // ray, modulated by entity tint/alpha (func_areaportalwindow fade). When no cubemap is
    // bound (unpatched env_cubemap or plain-material mode), draw black rather than falling
    // through to the missing base texture.
    if (u32(material.envmap_saturation.w + 0.5) & 16u) != 0u {
        let tint = material_tint();
        // Gated like every discard here: one that opaque pipelines compile costs them the GPU's
        // hidden-surface removal. Imposters blend, so they always have SOURCE_MAY_DISCARD.
        @if(SOURCE_MAY_DISCARD) {
            if tint.a < 0.001 { discard; }
        }
        var room = vec3(0.0);
        @if(SOURCE_ENVMAP) {
            if material.envmap_tint.w > 0.5 {
                let d = mesh.world_position.xyz - view.world_position;
                room = min(textureSample(envmap_texture, envmap_sampler, vec3(d.x, -d.z, d.y)).rgb, vec3(16.0));
            }
        }
        var imposter_rgb = room * tint.rgb;
        if !no_fog { imposter_rgb = fog::apply_fog(imposter_rgb, mesh.world_position.xyz); }
        return vec4(imposter_rgb * view.exposure, tint.a);
    }
    @if(SOURCE_REFRACT) {
        let refracted = refract(mesh);
        if no_fog { return refracted; }
        return vec4(fog::apply_fog_exposed(refracted.rgb, mesh.world_position.xyz), refracted.a);
    }
    @if(SOURCE_CLOUDS) {
        return clouds(mesh);
    }
    // Linear light: the sampler decodes sRGB before it filters (SDK EnableSRGBRead), except for
    // DecalModulate/Modulate, whose texture stays in gamma.
    var base = textureSample(base_texture, base_sampler, mesh.uv + fract(material.base_scroll.xy * scene_time()));
    // DecalModulate (z = 2) and Modulate (z = 4 for 1x, z = 5 for mod2x): unlit and without
    // exposure (TONEMAP_SCALE_NONE), because the lit frame behind it is the multiplicand.
    if material.parameters.z > 1.5 {
        if material.parameters.z < 2.5 {
            @if(SOURCE_MAY_DISCARD) {
                if base.a < material.parameters.x { discard; }
            }
            var mod_rgb = 0.5 * mod2x_factor(base.rgb);
            if !no_fog { mod_rgb = fog::apply_fog_modulate(mod_rgb, vec3(0.5), mesh.world_position.xyz); }
            return vec4(mod_rgb, 1.0);
        }
        let mod_sample = saturate(base * material_tint());
        @if(SOURCE_MAY_DISCARD) {
            if material.parameters.x > 0.0 && mod_sample.a < material.parameters.x { discard; }
        }
        let mod2x = material.parameters.z > 4.5;
        let neutral = select(vec3(1.0), vec3(0.5), mod2x);
        let srgb_mod = mix(neutral, mod_sample.rgb, mod_sample.a);
        var mod_rgb = select(srgb_to_linear(srgb_mod), 0.5 * mod2x_factor(srgb_mod), mod2x);
        if !no_fog { mod_rgb = fog::apply_fog_modulate(mod_rgb, neutral, mesh.world_position.xyz); }
        return vec4(mod_rgb, 1.0);
    }
    var vertex_color = mesh.color;
    var normal_layer = -1.0;
    if material.parameters.w > 2.5 {
        // The glass mesh keeps both original UV sets. RG orients the edge
        // inside the atlas tile selected by B. Solid strips have B = 255.
        let tile = round(mesh.color.b * 255.0);
        let row = floor(tile * 0.25);
        let atlas_grid = vec2(4.0, 3.0);
        let inset = 0.5 * atlas_grid / vec2<f32>(textureDimensions(iris_texture));
        let local_uv = mix(inset, vec2(1.0) - inset, mesh.color.rg);
        let mask_uv = (vec2(tile - row * 4.0, row) + local_uv) / atlas_grid;
        let mask = textureSample(iris_texture, iris_sampler, mask_uv).a;
        vertex_color = vec4(1.0, 1.0, 1.0, select(mask, 1.0, tile > 11.5));
    } else if material.parameters.w > 1.5 {
        // WorldVertexTransition (SDK lightmappedgeneric_ps2_3_x.h): the second base, at the
        // same coordinates, by the vertex alpha a displacement vertex carries; alpha too.
        let weight = second_base_blend(mesh);
        if material.aux_params.y > 0.5 { normal_layer = weight; }
        base = mix(base, textureSample(iris_texture, iris_sampler, mesh.uv), weight);
    }
    let base_alpha = base.a;
    var eye = false;
    @if(SOURCE_MODEL_LIT) {
        eye = material.parameters.w > 0.5 && material.parameters.w < 1.5;
        if eye {
            let slot = u32(mesh.uv_b.x + 0.5) * 2u;
            let at = vec4(mesh.world_position.xyz, 1.0);
            var iris_uv = vec2(0.0);
            if slot + 1u < arrayLength(&eye_rows) {
                iris_uv = vec2(dot(eye_rows[slot], at), dot(eye_rows[slot + 1u], at));
            }
            let iris = textureSample(iris_texture, iris_sampler, iris_uv);
            base = vec4(mix(base.rgb, iris.rgb, iris.a), base.a);
        }
    }
    var detail_linear = vec3(0.0);
    var detail_texel = vec4(0.0);
    @if(SOURCE_DETAIL) {
        let detail_mode = material.detail_params.w - 1.0;
        let detail_raw = textureSample(detail_texture, detail_sampler, mesh.uv * material.detail_params.xy);
        detail_texel = vec4(detail_raw.rgb * material.detail_tint.rgb, detail_raw.a);
        let combined = detail_combine(
            detail_mode,
            base,
            detail_texel,
            material.detail_params.z,
        );
        detail_linear = combined.rgb;
        base.a = combined.a;
    }
    base.a = select(base.a, 1.0, material.parameters.y > 0.5);
    // Vertex alpha is a blend weight there, never opacity (camera materials use it below).
    if material.parameters.w > -0.5 && material.parameters.w < 2.5 { vertex_color.a = 1.0; }
    var lparams = material.lighting.params;
    var lslot = -1;
    var lit = false;
    @if(SOURCE_MODEL_LIT) {
        lslot = light_slot_index(mesh.instance_index);
        lparams = light_params(lslot);
        lit = lparams.x > 0.5;
        if lit { vertex_color = vec4(1.0, 1.0, 1.0, vertex_color.a); }
    }
    if material.parameters.w < -0.5 {
        let uv = (material_secondary_uv() * vec3(mesh.uv, 1.0)).xy;
        base = vec4(base.rgb * textureSample(iris_texture, iris_sampler, uv).rgb, base.a);
        if material.parameters.w > -1.5 || material.parameters.w < -2.5 { vertex_color = vec4(1.0); }
        // SDK UnlitTwoTexture returns alpha 1; distance fade lives in the VTF frames.
        if material.parameters.w < -2.5 { base.a = 1.0; }
    }
    // Static-prop vertex colour is baked illumination, not emissive albedo.
    // $color and the vertex light are gamma values (SDK GammaToLinear: 2.2); the camera and
    // two-texture variants' tint is linear already.
    let material_albedo = base.rgb;
    let tint = material_tint();
    let gamma = vec3(select(2.2, 1.0, material.parameters.w < -0.5));
    let linear_tint = pow(max(tint.rgb, vec3(0.0)), gamma);
    let linear_tint_vc = pow(max(tint.rgb * vertex_color.rgb, vec3(0.0)), gamma);
    base = vec4(base.rgb * linear_tint_vc, base.a * tint.a * vertex_color.a);
    // With antialiasing, $allowalphatocoverage lets the alpha cover samples instead of cutting.
    // The pipeline takes the samples from the output alpha: the texture's alpha sharpened around
    // the cutoff, so edges stay as crisp as the alpha test's and only their steps are smoothed.
    var coverage = 1.0;
    @if(ALPHA_TO_COVERAGE) {
        coverage = saturate((base.a - material.parameters.x) / max(fwidth(base.a), 0.0001) + 0.5);
    }
    @if(!ALPHA_TO_COVERAGE) {
        @if(SOURCE_MAY_DISCARD) {
            if base.a < material.parameters.x { discard; }
        }
    }
    @if(MAY_DISCARD) {
        // Alpha-test survivors are opaque. Retaining texture alpha blends the sky back
        // through cutout edges when later cameras compose the frame, creating bright rims.
        base.a = 1.0;
    }
    var linear_base = base.rgb;
    @if(SOURCE_DETAIL) {
        linear_base = detail_linear * linear_tint_vc;
    }
    var rgb = linear_base;
    if material.parameters.w >= -0.5 {
        var baked = vec3(1.0);
        @if(SOURCE_MODEL_LIT) {
            if !eye {
                baked = textureSample(lightmap_texture, lightmap_sampler, mesh.uv_b).rgb;
            }
        }
        @if(!SOURCE_MODEL_LIT) {
            if lparams.w < 0.5 {
                @if(SOURCE_BUMP_LIGHTMAP) {
                    baked = rnm_baked_light(mesh, normal_layer);
                }
                @if(!SOURCE_BUMP_LIGHTMAP) {
                    baked = textureSample(lightmap_texture, lightmap_sampler, mesh.uv_b).rgb;
                    let n = normalize(mesh.world_normal);
                    for (var i = 0u; i < dlight_count(); i++) {
                        baked += dlight(i, mesh.world_position.xyz, n).color;
                    }
                }
            }
        }
        // Lightmaps are linear and unclamped (Source HDR path); white fallbacks are 1.0.
        rgb = linear_base * baked;
        @if(SOURCE_PROP_LAMPS) {
            // Beside the light in the vertices, not on top of it.
            var lamp_albedo = material_albedo;
            @if(SOURCE_DETAIL) { lamp_albedo = detail_linear; }
            let n = normalize(mesh.world_normal);
            rgb += lamp_albedo * linear_tint * prop_lamps(mesh.uv_b, mesh.world_position.xyz, n);
        }
    }
    var surface = mesh.world_normal;
    var specular = vec3(0.0);
    var terms = PhongTerms(0.0, 0.0, vec3(0.0));
    @if(SOURCE_MODEL_LIT) {
        if lit {
            let basis = light_basis(lslot);
            let p = (basis * vec4(mesh.world_position.xyz, 1.0)).xyz;
            var normal_alpha = 1.0;
            // The SDK skin shader uses the flat tangent normal with a base-alpha mask.
            var bumped = studio_normal_bound();
            @if(SOURCE_PHONG) {
                bumped = bumped && (u32(material.phong_spec.w + 0.5) & 2u) == 0u;
            }
            if bumped {
                let normal = textureSample(envmap_mask_texture, envmap_mask_sampler, mesh.uv);
                normal_alpha = normal.a;
                surface = bump_normal(mesh, normalize(surface), normal.rgb * 2.0 - 1.0);
            }
            let n = normalize((basis * vec4(surface, 0.0)).xyz);
            @if(SOURCE_VERTEX_LIGHT) {
                rgb = linear_base * mesh.color.rgb;
            }
            @if(!SOURCE_VERTEX_LIGHT) {
                rgb = linear_base * model_light(lslot, p, n);
            }
            var v = vec3(0.0);
            @if(SOURCE_PHONG) {
                // The viewmodel camera is at the draw-space origin. Rotate the
                // eye ray into lighting space without the basis translation.
                v = normalize((basis * vec4(view.world_position.xyz - mesh.world_position.xyz, 0.0)).xyz);
                var albedo = material_albedo;
                @if(SOURCE_DETAIL) { albedo = detail_linear; }
                terms = phong_resolve(albedo, base_alpha, normal_alpha, mesh.uv, n, v);
                specular = model_specular(lslot, p, n, v, terms.exponent) * terms.scale * terms.tint;
            }
            if lparams.w > 1.5 && material.parameters.z < 0.5 && material.parameters.w > -0.5 {
                let beam = viewmodel_flashlight(p, n, v, terms.exponent);
                rgb += linear_base * beam.rgb;
                @if(SOURCE_PHONG) {
                    specular += beam.rgb * beam.a * terms.scale * terms.tint;
                }
            }
        }
    }
    if lparams.w < 0.5 && has_spot_lights() {
        var face = normalize(surface);
        if normal_layer >= 0.0 {
            let first = textureSample(envmap_mask_texture, envmap_mask_sampler, mesh.uv);
            let second = textureSample(bump2_texture, envmap_mask_sampler, mesh.uv);
            face = bump_normal(mesh, face, tangent_normal(mix(first.rgb, second.rgb, normal_layer), normal_layer));
        } else if !lit && material.aux_params.z > 0.5 {
            let first = textureSample(envmap_mask_texture, envmap_mask_sampler, mesh.uv);
            face = bump_normal(mesh, face, tangent_normal(first.rgb, -1.0));
        }
        let eye_dir = normalize(view.world_position.xyz - mesh.world_position.xyz);
        let beam = flashlight(mesh.world_position, face, mesh.position.xy, eye_dir, terms.exponent);
        if any(beam.rgb > vec3(0.0)) {
            // The flashlight adds light to albedo. Baked vertex light only affects the base pass.
            var flash_albedo = material_albedo;
            @if(SOURCE_DETAIL) { flash_albedo = detail_linear; }
            rgb += flash_albedo * linear_tint * beam.rgb;
            // SDK DoSpecularFlashlight: the same beam times pow(R·L) (in beam.a), not
            // multiplied by the albedo. Lit models only: brush draws have no skin
            // flashlight specular, and their exponent texture is never bound.
            @if(SOURCE_PHONG) {
                if lit {
                    specular += beam.rgb * beam.a * terms.scale * terms.tint;
                }
            }
        }
    }
    @if(SOURCE_DETAIL) {
        rgb += detail_post_lighting(material.detail_params.w - 1.0, detail_texel.rgb, material.detail_params.z);
    }
    // SDK $selfillum and its modes (self_illumination), before specular.
    if material.self_illum.w > 0.5 && lparams.x < 1.5 {
        var illum_albedo = material_albedo;
        @if(SOURCE_DETAIL) { illum_albedo = detail_linear; }
        rgb = self_illumination(mesh, rgb, material.self_illum.xyz * illum_albedo * linear_tint, base_alpha);
    }
    @if(SOURCE_PHONG) { rgb += specular; }
    @if(SOURCE_ENVMAP) {
        if material.envmap_tint.w > 0.5 {
            rgb += envmap_specular(mesh, base_alpha, normal_layer);
        }
    }
    if !no_fog {
        if material.parameters.z > 0.5 {
            rgb = fog::apply_fog_additive(rgb, mesh.world_position.xyz);
        } else {
            rgb = fog::apply_fog(rgb, mesh.world_position.xyz);
        }
    }
    // Source FinalOutput TONEMAP_SCALE_LINEAR: the camera's exposure is the tonemap scale.
    rgb *= view.exposure;
    // Bevy Add uses a premultiplied pipeline. Alpha zero retains all of the
    // destination while premultiplying RGB implements Source SrcAlpha/One.
    if material.parameters.z > 0.5 { return vec4(rgb * base.a, 0.0); }
    @if(ALPHA_TO_COVERAGE) {
        return vec4(rgb, coverage);
    }
    @if(SOURCE_OPAQUE && !ALPHA_TO_COVERAGE) {
        return vec4(rgb, fog::water_depth_alpha(mesh.world_position.xyz));
    }
    @if(!SOURCE_OPAQUE) {
        return vec4(rgb, base.a);
    }
}
