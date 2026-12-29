// Adds the layer of Source's Sprite shader (rendering/gamma_layer.rs) to the frame: both hold what
// the screen shows, the frame's texture as linear light.
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_render::color_operations::{linear_to_srgb, srgb_to_linear};

@group(0) @binding(0) var frame: texture_2d<f32>;
@group(0) @binding(1) var layer: texture_2d<f32>;

@fragment
fn add_gamma_layer(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let at = vec2<i32>(in.position.xy);
    let below = textureLoad(frame, at, 0);
    let light = textureLoad(layer, at, 0).rgb;
    if all(light == vec3(0.0)) {
        return below;
    }
    return vec4(srgb_to_linear(saturate(linear_to_srgb(saturate(below.rgb)) + light)), below.a);
}
