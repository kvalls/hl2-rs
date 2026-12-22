import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct Params { warp: vec4<f32>, tint: vec4<f32>, }
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;
@group(0) @binding(2) var normals: texture_2d<f32>;
@group(0) @binding(3) var wrap_sampler: sampler;
@group(0) @binding(4) var<uniform> data: Params;

fn frame(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(source, linear_sampler, uv, 0.0);
}

@fragment
fn water_warp(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let n = textureSample(normals, wrap_sampler, in.uv + data.warp.xy);
    let uv = in.uv + (n.xy * 2.0 - 1.0) * (n.a * data.warp.z);
    var color: vec4<f32>;
    if data.warp.w > 0.5 {
        let f = 1.0 / 512.0;
        color = (4.0 * frame(uv - vec2(0.5 * f))
            + 2.0 * frame(uv + vec2(f, -0.5 * f))
            + 2.0 * frame(uv + vec2(-0.5 * f, f))
            + frame(uv + vec2(f))) / 9.0;
    } else { color = frame(uv); }
    return color * data.tint;
}
