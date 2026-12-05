// MIT License
//
// Copyright (c) 2026 r0pi0x and contributors
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

// Water uses the authored normal layers and cheap cubemap on every tier.
// The transmissive tier also samples the opaque view behind the surface.
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings as vb,
};
struct Params {
    fog: vec4<f32>,
    refract: vec4<f32>,
    reflect: vec4<f32>,
    scroll: vec4<f32>,
    range: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> params: Params;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var normal_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var normal_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var cube_texture: texture_cube<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var cube_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xyz;
    let eye = vb::view.world_position;
    let delta = eye - p;
    let dist = max(length(delta), 0.001);
    let e = delta / dist;
    let g = normalize(in.world_normal);
    let dp1 = dpdx(p);
    let dp2 = dpdy(p);
    let d1 = dpdx(in.uv);
    let d2 = dpdy(in.uv);
    let c1 = cross(dp2, g);
    let c2 = cross(g, dp1);
    let t = normalize(c1 * d1.x + c2 * d2.x + vec3(1e-8, 0.0, 0.0));
    let b = normalize(c1 * d1.y + c2 * d2.y + vec3(0.0, 0.0, 1e-8));
    let time = vb::globals.time;
    var texel = textureSample(normal_texture, normal_sampler, in.uv + time * params.scroll.xy).rgb;
    if any(params.scroll.zw != vec2(0.0)) || any(params.range.zw != vec2(0.0)) {
        let uv1 = 0.1 * vec2(in.uv.x + in.uv.y, in.uv.y - in.uv.x) + time * params.scroll.zw;
        let uv2 = 0.45 * in.uv.yx + time * params.range.zw;
        texel = (texel + textureSample(normal_texture, normal_sampler, uv1).rgb
            + textureSample(normal_texture, normal_sampler, uv2).rgb) / 3.0;
    }
    let bump = texel * 2.0 - 1.0;
    let side = select(-1.0, 1.0, dot(g, e) >= 0.0);
    let n = normalize(t * bump.x + b * bump.y + g * max(bump.z, 0.05)) * side;
    let r = reflect(-e, n);
    let cube = textureSample(cube_texture, cube_sampler, vec3(r.x, -r.z, r.y)).rgb;
    let f = pow(1.0 - clamp(dot(e, n), 0.0, 1.0), 5.0);
    let fog = params.fog.rgb * vb::view.exposure;
    var color = fog;
    @if(SOURCE_WATER_REFRACT) {
        let screen = (in.position.xy - vb::view.viewport.xy) / vb::view.viewport.zw;
        let uv = clamp(screen + bump.xy * params.refract.w, vec2(0.001), vec2(0.999));
        let scene = textureSampleLevel(vb::view_transmission_texture, vb::view_transmission_sampler, uv, 0.0).rgb;
        let far_weight = smoothstep(params.range.x, params.range.y, dist);
        let fog_mix = clamp(params.fog.w * 0.3 + far_weight * 0.85, 0.0, 1.0);
        color = mix(scene * params.refract.rgb, fog, fog_mix);
    }
    let reflected = cube * params.reflect.rgb * vb::view.exposure;
    return vec4(mix(color, reflected, params.reflect.w * (0.08 + 0.92 * f)), 1.0);
}
