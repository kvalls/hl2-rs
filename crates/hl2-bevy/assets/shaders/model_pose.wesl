import bevy_pbr::render::{
    mesh_functions,
    forward_io::{Vertex, VertexOutput},
    view_transformations::position_world_to_clip,
};
@if(SKINNED)
import bevy_pbr::render::skinning;

// A model and its attached marks share one pose. Morph targets still use the default mesh shader.
fn pose_model(vertex: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let mesh_world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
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
