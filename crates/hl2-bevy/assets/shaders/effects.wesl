import package::shaders::source_fog as fog;
import bevy_pbr::render::{
    mesh_functions,
    forward_io::{Vertex, VertexOutput},
    mesh_view_bindings::{view, view_transmission_texture},
    view_transformations::position_world_to_clip,
};
@if(SKINNED)
import bevy_pbr::render::skinning;
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var effect_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var effect_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var<uniform> parameters: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var<storage, read> quad_rows: array<vec4<f32>>;

@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let tag = mesh_functions::get_tag(vertex.instance_index);
    if tag != 0u {
        let start = tag >> 16u;
        let count = tag & 0xffffu;
        var q = 0u;
        var c = 0u;
        @if(VERTEX_POSITIONS) {
            q = u32(vertex.position.x + 0.5);
            c = u32(vertex.position.y + 0.5);
        }
        if q >= count {
            out.position = vec4<f32>(2.0, 2.0, 2.0, 1.0);
            return out;
        }
        let base = (start + q) * 6u;
        let row0 = quad_rows[base];
        let row1 = quad_rows[base + 1u];
        let row2 = quad_rows[base + 2u];
        let row3 = quad_rows[base + 3u];
        let row4 = quad_rows[base + 4u];
        let row5 = quad_rows[base + 5u];
        let p01 = select(row0, row1, c == 1u);
        let p23 = select(row2, row3, c == 3u);
        let p = select(p01, p23, c >= 2u);
        let pos = p.xyz;
        let v01 = select(row4.x, row4.y, c == 1u);
        let v23 = select(row4.z, row4.w, c == 3u);
        let uv_y = select(v01, v23, c >= 2u);
        out.world_position = vec4<f32>(pos, 1.0);
        out.position = position_world_to_clip(pos);
        out.world_normal = vec3<f32>(0.0, 1.0, 0.0);
        @if(VERTEX_UVS_A) {
            out.uv = vec2<f32>(p.w, uv_y);
        }
        @if(VERTEX_UVS_B) {
            out.uv_b = vec2<f32>(0.0);
        }
        @if(VERTEX_TANGENTS) {
            out.world_tangent = vec4<f32>(1.0, 0.0, 0.0, 1.0);
        }
        @if(VERTEX_COLORS) {
            out.color = row5;
        }
        @if(VERTEX_OUTPUT_INSTANCE_INDEX) {
            out.instance_index = vertex.instance_index;
        }
        @if(VISIBILITY_RANGE_DITHER) {
            let mesh_world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
            out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
                vertex.instance_index, mesh_world_from_local[3]);
        }
        return out;
    }

    let mesh_world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
    // Marks on bodies share the joints of the model they are on (studio_decals.rs).
    @if(SKINNED)
    let world_from_local = skinning::skin_model(
        vertex.joint_indices, vertex.joint_weights, vertex.instance_index);
    @if(!SKINNED)
    let world_from_local = mesh_world_from_local;
    @if(VERTEX_NORMALS && SKINNED) {
        out.world_normal = skinning::skin_normals(world_from_local, vertex.normal);
    }
    @if(VERTEX_NORMALS && !SKINNED) {
        out.world_normal = mesh_functions::mesh_normal_local_to_world(
            vertex.normal,
            vertex.instance_index
        );
    }
    @if(VERTEX_POSITIONS) {
        out.world_position = mesh_functions::mesh_position_local_to_world(
            world_from_local,
            vec4<f32>(vertex.position, 1.0)
        );
        out.position = position_world_to_clip(out.world_position.xyz);
    }
    @if(VERTEX_UVS_A) {
        out.uv = vertex.uv;
    }
    @if(VERTEX_UVS_B) {
        out.uv_b = vertex.uv_b;
    }
    @if(VERTEX_TANGENTS) {
        out.world_tangent = mesh_functions::mesh_tangent_local_to_world(
            world_from_local,
            vertex.tangent,
            vertex.instance_index
        );
    }
    @if(VERTEX_COLORS) {
        out.color = vertex.color;
    }
    @if(VERTEX_OUTPUT_INSTANCE_INDEX) {
        out.instance_index = vertex.instance_index;
    }
    @if(VISIBILITY_RANGE_DITHER) {
        out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
            vertex.instance_index, mesh_world_from_local[3]);
    }
    return out;
}
fn srgb_to_linear(color: vec3<f32>) -> vec3<f32> {
    return select(pow((color + vec3(0.055)) / 1.055, vec3(2.4)), color / 12.92, color <= vec3(0.04045));
}
fn linear_to_srgb(color: vec3<f32>) -> vec3<f32> {
    return select(1.055 * pow(color, vec3(1.0 / 2.4)) - 0.055, color * 12.92, color <= vec3(0.0031308));
}
// DecalModulate multiplies the frame's gamma values by 2 x texture (mod2x, no sRGB write); this
// target blends in linear light. A linear factor can only agree for one brightness of the frame:
// this one is right on a surface of gamma 0.3, an ordinary wall indoors, and near it elsewhere.
// Gray 0.5 leaves every surface as it is.
fn mod2x_factor(texel: vec3<f32>) -> vec3<f32> {
    let frame = vec3(0.3);
    return srgb_to_linear(2.0 * texel * frame) / srgb_to_linear(frame);
}
@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    var color = textureSample(effect_texture, effect_sampler, mesh.uv);
    let opacity = abs(parameters.y);
    color.a = select(color.a * opacity, 1.0, opacity > 1.5);
    // DecalModulate (w = 2): alpha test GREATER 0, mod2x of the frame (2 x texture, blended
    // DST_COLOR x SRC + SRC_COLOR x DST, so half the multiplier is returned: the 8-bit target
    // clamps the output to 1 before blending) with TONEMAP_SCALE_NONE. The lit frame is the
    // multiplicand, so neither the vertex light (studio decals carry one for lit decals) nor
    // exposure applies.
    if parameters.w > 1.5 {
        if color.a < parameters.x { discard; }
        return vec4(0.5 * fog::apply_fog_modulate(mod2x_factor(color.rgb * parameters.z * 0.5), vec3(1.0), mesh.world_position.xyz), 1.0);
    }
    // Lit decals (w = 1, DecalBaseTimesLightmapAlphaBlend): texture x the linear light
    // of the surface beneath (vertex colour) x exposure, as the world is lit.
    if parameters.w > 0.5 {
        if color.a < parameters.x { discard; }
        return vec4(fog::apply_fog(srgb_to_linear(color.rgb) * mesh.color.rgb, mesh.world_position.xyz) * view.exposure, color.a);
    }
    // Spotlights (w = -1, beam w = -2): Source's Sprite shader reads and writes without sRGB, so its sprites add
    // to the frame's gamma values (sprite_dx9 $nosrgb, TONEMAP_SCALE_GAMMA). Returned is what that
    // adds in linear light over the frame below. A beam fades out along its texture's v.
    if parameters.w < -0.5 {
        let shade = select(1.0, 1.0 - mesh.uv.y, parameters.w < -1.5);
        let light = color.rgb * mesh.color.rgb * color.a * shade * parameters.z * pow(view.exposure, 1.0 / 2.2);
        let below = saturate(textureLoad(view_transmission_texture, vec2<i32>(mesh.position.xy), 0).rgb);
        return vec4(fog::apply_fog_additive(srgb_to_linear(saturate(linear_to_srgb(below) + light)) - below, mesh.world_position.xyz), 1.0);
    }
    color *= mesh.color;
    if color.a < parameters.x { discard; }
    // Source sprite shaders end in FinalOutput TONEMAP_SCALE_LINEAR (camera exposure).
    var rgb = srgb_to_linear(color.rgb * parameters.z);
    // $nofog (y below 0): a sprite that shines through the fog as it is.
    if parameters.y >= 0.0 {
        @if(EFFECT_ADDITIVE) {
            rgb = fog::apply_fog_additive(rgb, mesh.world_position.xyz);
        }
        @if(!EFFECT_ADDITIVE) {
            rgb = fog::apply_fog(rgb, mesh.world_position.xyz);
        }
    }
    return vec4(rgb * view.exposure, color.a);
}
