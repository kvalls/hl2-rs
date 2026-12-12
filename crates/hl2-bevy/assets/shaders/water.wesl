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
import package::shaders::source_fog as scene_fog;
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
    // AnimatedTexture on $normalmap: x frames a second, y frame count (1: none).
    anim: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> params: Params;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var normal_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var normal_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var cube_texture: texture_cube<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var cube_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var frame_textures: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(6) var frame_sampler: sampler;
// The shared material rows; the last holds the scene clock in seconds (it pauses with the game).
@group(constants::MATERIAL_BIND_GROUP) @binding(7) var<storage, read> material_rows: array<vec4<f32>>;

// The normal map, or the frame trunc(rate * time) mod count of an animated one.
fn normal_texel(uv: vec2<f32>, time: f32) -> vec3<f32> {
    if params.anim.y < 1.5 {
        return textureSample(normal_texture, normal_sampler, uv).rgb;
    }
    let layer = i32(floor(max(time * params.anim.x, 0.0)) % params.anim.y);
    return textureSample(frame_textures, frame_sampler, uv, layer).rgb;
}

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
    let time = material_rows[arrayLength(&material_rows) - 1u].x;
    var texel = normal_texel(in.uv + time * params.scroll.xy, time);
    if any(params.scroll.zw != vec2(0.0)) || any(params.range.zw != vec2(0.0)) {
        let uv1 = 0.1 * vec2(in.uv.x + in.uv.y, in.uv.y - in.uv.x) + time * params.scroll.zw;
        let uv2 = 0.45 * in.uv.yx + time * params.range.zw;
        texel = (texel + normal_texel(uv1, time) + normal_texel(uv2, time)) / 3.0;
    }
    let bump = texel * 2.0 - 1.0;
    let side = select(-1.0, 1.0, dot(g, e) >= 0.0);
    let n = normalize(t * bump.x + b * bump.y + g * max(bump.z, 0.05)) * side;
    let r = reflect(-e, n);
    let cube = textureSample(cube_texture, cube_sampler, vec3(r.x, -r.z, r.y)).rgb;
    let f = pow(1.0 - clamp(dot(e, n), 0.0, 1.0), 5.0);
    let above_water = params.fog.w >= 0.0;
    let density = abs(params.fog.w);
    let fog = params.fog.rgb * vb::view.exposure;
    let reflected = cube * params.reflect.rgb * vb::view.exposure;
    let far_weight = smoothstep(params.range.x, params.range.y, dist);
    @if(SOURCE_WATER_REFRACT) {
        let screen = (in.position.xy - vb::view.viewport.xy) / vb::view.viewport.zw;
        let uv = clamp(screen + bump.xy * params.refract.w, vec2(0.001), vec2(0.999));
        let scene = textureSampleLevel(vb::view_transmission_texture, vb::view_transmission_sampler, uv, 0.0).rgb;
        let fog_mix = select(
            clamp(density * 0.15 + far_weight * 0.65, 0.0, 0.85),
            clamp(density * 0.3 + far_weight * 0.85, 0.0, 1.0),
            above_water,
        );
        let color = mix(scene * params.refract.rgb, fog, fog_mix);
        let lit = mix(color, reflected, params.reflect.w * (0.08 + 0.92 * f));
        return vec4(scene_fog::apply_fog_exposed(lit, p), 1.0);
    }
    @if(!SOURCE_WATER_REFRACT) {
        // Simple / Potato water: alpha-blend without a transmission copy so both top and
        // bottom surfaces remain see-through at zero copy cost.
        let ripple = 0.85 + 0.3 * clamp(dot(n, normalize(vec3(0.3, 1.0, 0.25))), 0.0, 1.0);
        let surface = select(
            mix(fog, reflected, params.reflect.w * (0.15 + 0.85 * f)),
            fog * ripple,
            params.reflect.w <= 0.0,
        );
        let top_base = clamp(density * 0.45 + 0.35, 0.35, 0.75);
        let top_alpha = clamp(top_base + far_weight * (1.0 - top_base) + f * 0.35, 0.0, 0.96);
        let bottom_alpha = clamp(0.22 + f * 0.45 + far_weight * 0.35, 0.22, 0.85);
        let alpha = select(bottom_alpha, top_alpha, above_water);
        return vec4(scene_fog::apply_fog_exposed(surface, p), alpha);
    }
}
