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

// Water (Source SDK `materialsystem/stdshaders/water.cpp`, `water_ps2x_helper.h`,
// `WaterCheap_ps2x.fxc`): the authored normal layers distort the opaque view behind the surface
// (refraction at every Water detail setting) and, on the surface the reflection camera mirrors,
// the planar reflection, mixed by Fresnel. Other surfaces take the cheap pass instead: the
// cubemap blended by Fresnel plus the cheap-water distance ramp. `$forcecheap` water is opaque,
// fog colour and cubemap mixed by Fresnel.
import package::shaders::source_fog as scene_fog;
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings as vb,
    view_transformations::position_world_to_view,
};
struct Params {
    fog: vec4<f32>,
    refract: vec4<f32>,
    // rgb $reflecttint, w $reflectamount (the planar lookup's shift).
    reflect: vec4<f32>,
    scroll: vec4<f32>,
    range: vec4<f32>,
    // AnimatedTexture on $normalmap: x frames a second, y frame count (1: none); z 1 with a
    // cubemap; w 1 while this surface shows the planar reflection.
    anim: vec4<f32>,
    // x $fogstart, y $fogend, z 1 for $abovewater, w 1 for $fogenable.
    fog_range: vec4<f32>,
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
// The planar reflection: the scene mirrored across this surface, already exposed.
@group(constants::MATERIAL_BIND_GROUP) @binding(8) var reflection_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(9) var reflection_sampler: sampler;

// The normal map, or the frame trunc(rate * time) mod count of an animated one; w is how strong
// the wave is.
fn normal_texel(uv: vec2<f32>, time: f32) -> vec4<f32> {
    if params.anim.y < 1.5 {
        return textureSample(normal_texture, normal_sampler, uv);
    }
    let layer = i32(floor(max(time * params.anim.x, 0.0)) % params.anim.y);
    return textureSample(frame_textures, frame_sampler, uv, layer);
}

// The scene behind the surface; its alpha is how deep under it a place lies
// (source_fog.wesl `water_depth_alpha`).
fn behind(uv: vec2<f32>) -> vec4<f32> {
    let inside = clamp(uv, vec2(0.001), vec2(0.999));
    return textureSampleLevel(vb::view_transmission_texture, vb::view_transmission_sampler, inside, 0.0);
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
    let bump = texel.xyz * 2.0 - 1.0;
    let side = select(-1.0, 1.0, dot(g, e) >= 0.0);
    let n = normalize(t * bump.x + b * bump.y + g * max(bump.z, 0.05)) * side;
    let r = reflect(-e, n);
    let cube = textureSample(cube_texture, cube_sampler, vec3(r.x, -r.z, r.y)).rgb;
    let f = pow(1.0 - clamp(dot(e, n), 0.0, 1.0), 5.0);
    let above_water = params.fog.w >= 0.0;
    let density = abs(params.fog.w);
    let fog = params.fog.rgb * vb::view.exposure;
    let has_cube = params.anim.z > 0.5;
    let reflected = cube * params.reflect.rgb * vb::view.exposure;
    let far_weight = smoothstep(params.range.x, params.range.y, dist);
    // The cheap pass's alpha: Fresnel plus the linear cheap-water distance ramp.
    let ramp = clamp((dist - params.range.x) / max(params.range.y - params.range.x, 1.0), 0.0, 1.0);
    let cheap_alpha = clamp(f + ramp, 0.0, 1.0);
    let screen = (in.position.xy - vb::view.viewport.xy) / vb::view.viewport.zw;
    // Shallow water bends little, a shore nothing; from below every place counts as deep.
    let fogs = params.fog_range.w > 0.5;
    let range = max(params.fog_range.y - params.fog_range.x, 1.0);
    let has_depth = above_water && scene_fog::has_water_depth_plane(p.y);
    var depth = 1.0;
    @if(SOURCE_WATER_REFRACT) {
        if has_depth {
            depth = behind(screen).a;
        } else if above_water && fogs {
            // Not the view's plane, so its depth is not known: 48 units.
            depth = clamp(48.0 / max(e.y, 0.1) / range, 0.0, 1.0);
        }
    }
    let shift = bump.xy * texel.w * depth;
    // The planar reflection at the mirrored screen position, shifted by the normal map.
    let planar_uv = clamp(
        vec2(screen.x, 1.0 - screen.y) + shift * params.reflect.w,
        vec2(0.001),
        vec2(0.999),
    );
    let planar = textureSampleLevel(reflection_texture, reflection_sampler, planar_uv, 0.0).rgb
        * params.reflect.rgb;
    let mirrored = params.anim.w > 0.5;
    @if(SOURCE_WATER_REFRACT) {
        var bent = behind(screen + shift * params.refract.w);
        // What stands out of the water is not behind it.
        if has_depth && bent.a <= 0.0 { bent = behind(screen); }
        var color = bent.rgb * params.refract.rgb;
        var reflect_f = f;
        if fogs {
            if above_water {
                // The scene behind is drawn in the water's fog, and the surface adds its own.
                let hidden = select(depth, bent.a, has_depth);
                let deep = clamp(hidden - 0.05, 0.0, 1.0);
                color = mix(mix(bent.rgb, fog, hidden) * params.refract.rgb, fog, deep);
                reflect_f *= clamp(deep * 20.0, 0.0, 1.0);
            } else {
                let way = -position_world_to_view(p).z;
                color = mix(color, fog, clamp((way - params.fog_range.x) / range, 0.0, 1.0));
            }
        }
        var lit = color;
        if mirrored {
            lit = mix(color, planar, reflect_f);
        } else if has_cube {
            let cube_alpha = clamp(reflect_f + ramp, 0.0, 1.0);
            lit = mix(color, reflected, cube_alpha);
        }
        return vec4(scene_fog::apply_fog_exposed(lit, p), 1.0);
    }
    @if(!SOURCE_WATER_REFRACT && SOURCE_WATER_FORCE_CHEAP) {
        let surface = select(fog, mix(fog, reflected, f), has_cube);
        return vec4(scene_fog::apply_fog_exposed(surface, p), 1.0);
    }
    @if(!SOURCE_WATER_REFRACT && !SOURCE_WATER_FORCE_CHEAP) {
        // Water without refraction: the planar reflection, or the cubemap blended over what
        // lies behind by the cheap pass's alpha.
        if mirrored {
            return vec4(scene_fog::apply_fog_exposed(planar, p), 1.0);
        }
        let surface = select(fog, reflected, has_cube);
        let alpha = select(clamp(0.35 + far_weight * 0.65, 0.0, 1.0), cheap_alpha, has_cube);
        return vec4(scene_fog::apply_fog_exposed(surface, p), alpha);
    }
}
