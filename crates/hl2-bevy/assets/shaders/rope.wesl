// Cable shader (Source SDK `materialsystem/stdshaders/cable_ps2x.fxc` & `game/client/c_rope.cpp`):
// expands each polyline point into a camera-facing ribbon and shades by base * (normal.z)^2 * light.
// A translucent _back smooths the edges without painting over the solid strip.
import package::shaders::source_fog as fog;
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput},
    mesh_functions,
    mesh_view_bindings::view,
    view_transformations::{position_world_to_clip, position_world_to_view},
};

struct RopeParams {
    width: f32,
    back: f32,
    has_normal_map: f32,
    has_back: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> params: RopeParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var base_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var base_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var normal_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var normal_sampler: sampler;

@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
    let center = (world_from_local * vec4<f32>(vertex.position, 1.0)).xyz;
    let along = normalize((world_from_local * vec4<f32>(vertex.normal, 0.0)).xyz);
    let to_camera = view.world_position - center;
    var width = params.width;
    var pixels = 0.0;
    @if(MULTISAMPLED) {
        if params.back > 0.5 { width = 0.0; }
    }
    @if(!MULTISAMPLED) {
        if params.has_back > 0.5 {
            // Both phases must rasterize the very same triangles, including at bends.
            let depth = max(-position_world_to_view(center).z, 1e-4);
            let units_per_pixel = 2.0 * depth / max(view.viewport.z, 1.0);
            pixels = width / units_per_pixel;
            width = max(width, 0.3 * units_per_pixel);
        }
    }

    let side_raw = cross(along, to_camera);
    let side = side_raw / max(length(side_raw), 1e-6);
    let world = center + side * (vertex.uv.x * 2.0 - 1.0) * width * 0.5;

    out.world_position = vec4<f32>(world, 1.0);
    out.position = position_world_to_clip(world);
    out.world_normal = normalize(to_camera);
    out.uv = vertex.uv;
    out.color = vec4<f32>(vertex.color.rgb, pixels);
    @if(VERTEX_OUTPUT_INSTANCE_INDEX) {
        out.instance_index = vertex.instance_index;
    }
    @if(VISIBILITY_RANGE_DITHER) {
        out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
            vertex.instance_index, world_from_local[3]);
    }
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    var uv = in.uv;
    var alpha = 1.0;
    var covered = true;
    @if(!MULTISAMPLED) {
        if params.has_back > 0.5 {
            // The transparent phase runs last. Give it only the part outside the
            // narrower core, or the two materials fight for depth as the eye moves.
            let pixels = in.color.a;
            let core = 1.0 - 0.7 / max(pixels, 0.7);
            let across = uv.x * 2.0 - 1.0;
            let inside = abs(across) < core;
            if params.back > 0.5 {
                covered = !inside;
                alpha = mix(0.2, 0.5, clamp((pixels - 0.3) / (1.75 - 0.3), 0.0, 1.0));
            } else {
                covered = inside;
                uv.x = 0.5 + 0.5 * across / max(core, 1e-5);
            }
        }
    }
    let base = textureSample(base_texture, base_sampler, uv);
    var b = 1.0;
    if params.has_normal_map > 0.5 {
        b = textureSample(normal_texture, normal_sampler, uv).z;
    }
    // Sample before discarding so implicit mip gradients remain defined at both edges.
    if !covered { discard; }
    let rgb = fog::apply_fog(base.rgb * b * b * in.color.rgb, in.world_position.xyz) * view.exposure;
    return vec4<f32>(rgb, base.a * alpha);
}
