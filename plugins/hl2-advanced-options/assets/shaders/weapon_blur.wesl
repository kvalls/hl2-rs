// Advanced viewmodel silhouette reconstruction. Reductions choose dominant motion; the
// composite integrates weapon coverage over the preserved world rather than clamping to its outline.
// Pass families by shader def: REDUCE_RAW (raw motion to tiles), REDUCE_FIELD (tile reductions),
// otherwise the composite; MULTISAMPLED picks the multisampled bindings.
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct Data { params: vec4<f32>, flags: vec4<f32> }

// Raw motion to tiles.
@if(REDUCE_RAW && MULTISAMPLED)
@group(0) @binding(0) var raw: texture_multisampled_2d<f32>;
@if(REDUCE_RAW && MULTISAMPLED)
@group(0) @binding(1) var raw_depth: texture_depth_multisampled_2d;
@if(REDUCE_RAW && !MULTISAMPLED)
@group(0) @binding(0) var raw: texture_2d<f32>;
@if(REDUCE_RAW && !MULTISAMPLED)
@group(0) @binding(1) var raw_depth: texture_depth_2d;
@if(REDUCE_RAW)
@group(0) @binding(2) var<uniform> data: Data;
@if(REDUCE_RAW)
fn raw_motion(p: vec2<i32>) -> vec2<f32> {
    return textureLoad(raw,p,0).xy;
}
@if(REDUCE_RAW)
@fragment
fn reduce_raw(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let start = vec2<i32>(in.position.xy) * 4;
    let size = vec2<i32>(textureDimensions(raw));
    var best = vec2(0.0);
    var best_sq = 0.0;
    var best_pixel = start;
    // A checkerboard of half the block: every moving feature two pixels wide in either
    // direction still lands on a tap, and the tile maximum and dilation spread it further.
    for (var y = 0; y < 4; y++) { for (var x = y & 1; x < 4; x += 2) {
        let p = start + vec2(x,y);
        if any(p >= size) { continue; }
        let v = raw_motion(p);
        let v_sq = dot(v,v);
        if v_sq > best_sq { best = v; best_sq = v_sq; best_pixel = p; }
    }}
    if best_sq == 0.0 { return vec4(0.0); }
    return vec4(best,textureLoad(raw_depth,best_pixel,0),0.0);
}

// Tile reductions.
@if(!REDUCE_RAW && REDUCE_FIELD)
@group(0) @binding(0) var field: texture_2d<f32>;
@if(!REDUCE_RAW && REDUCE_FIELD)
@group(0) @binding(1) var<uniform> data: Data;
@if(!REDUCE_RAW && REDUCE_FIELD)
@group(0) @binding(2) var previous_field: texture_2d<f32>;
@if(!REDUCE_RAW && REDUCE_FIELD)
@fragment
fn reduce_tiles(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let start = vec2<i32>(in.position.xy) * 8;
    let size = vec2<i32>(textureDimensions(field));
    let has_prev = data.flags.z > 0.0;
    var best = vec2(0.0);
    var best_sq = 0.0;
    for (var y = 0; y < 8; y++) { for (var x = 0; x < 8; x++) {
        let p = start + vec2(x,y);
        if any(p >= size) { continue; }
        let v = textureLoad(field,p,0).xy;
        let v_sq = dot(v,v);
        if v_sq > best_sq { best = v; best_sq = v_sq; }
        if has_prev {
            let incoming = textureLoad(previous_field,p,0).xy * data.flags.z;
            let inc_sq = dot(incoming,incoming);
            if inc_sq > best_sq { best = incoming; best_sq = inc_sq; }
        }
    }}
    return vec4(best,0.0,0.0);
}
@if(!REDUCE_RAW && REDUCE_FIELD)
@fragment
fn dilate(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let center = vec2<i32>(in.position.xy);
    let size = vec2<i32>(textureDimensions(field));
    let radius = i32(ceil(data.params.x * max(data.params.z, data.params.w) * 0.5 / 32.0)) + 1;
    let half_scale = data.params.zw * (data.params.y * 0.5);
    var best = textureLoad(field,center,0).xy;
    var best_sq = dot(best,best);
    for (var y = -radius; y <= radius; y++) {
        let qy = center.y + y;
        if qy < 0 || qy >= size.y { continue; }
        let sep_y = max(f32(abs(y)) - 1.0, 0.0) * 32.0;
        for (var x = -radius; x <= radius; x++) {
            if x == 0 && y == 0 { continue; }
            let qx = center.x + x;
            if qx < 0 || qx >= size.x { continue; }
            let v = textureLoad(field,vec2(qx,qy),0).xy;
            let v_sq = dot(v,v);
            if v_sq <= best_sq { continue; }
            let sep_x = max(f32(abs(x)) - 1.0, 0.0) * 32.0;
            let reach = abs(v) * half_scale + vec2(1.0);
            if sep_x > reach.x || sep_y > reach.y || sep_x * sep_x + sep_y * sep_y > dot(reach, reach) {
                continue;
            }
            best = v;
            best_sq = v_sq;
        }
    }
    return vec4(best,0.0,0.0);
}

// The composite.
@if(!REDUCE_RAW && !REDUCE_FIELD)
@group(0) @binding(0) var frame: texture_2d<f32>;
@if(!REDUCE_RAW && !REDUCE_FIELD)
@group(0) @binding(1) var linear_sampler: sampler;
@if(!REDUCE_RAW && !REDUCE_FIELD)
@group(0) @binding(2) var<uniform> data: Data;
@if(!REDUCE_RAW && !REDUCE_FIELD)
@group(0) @binding(3) var background: texture_2d<f32>;
@if(!REDUCE_RAW && !REDUCE_FIELD && MULTISAMPLED)
@group(0) @binding(4) var motion: texture_multisampled_2d<f32>;
@if(!REDUCE_RAW && !REDUCE_FIELD && MULTISAMPLED)
@group(0) @binding(5) var depth: texture_depth_multisampled_2d;
@if(!REDUCE_RAW && !REDUCE_FIELD && !MULTISAMPLED)
@group(0) @binding(4) var motion: texture_2d<f32>;
@if(!REDUCE_RAW && !REDUCE_FIELD && !MULTISAMPLED)
@group(0) @binding(5) var depth: texture_depth_2d;
@if(!REDUCE_RAW && !REDUCE_FIELD)
@group(0) @binding(6) var tiles: texture_2d<f32>;
@if(!REDUCE_RAW && !REDUCE_FIELD)
@group(0) @binding(7) var previous_weapon: texture_2d<f32>;

// Trace the covered point back to its last position. A depth disagreement usually
// means another part of the gun occupied that texel. Store only raw motion so an
// incoming stroke can survive one reversal but cannot feed back into a still pose.
@if(!REDUCE_RAW && !REDUCE_FIELD)
fn weapon_exposure(p: vec2<i32>, v: vec2<f32>, z: f32) -> vec2<f32> {
    if z == 0.0 || data.flags.z == 0.0 { return v; }
    let previous_pixel = vec2<f32>(p) + 0.5 - v * data.params.zw;
    if any(previous_pixel < vec2(0.0)) || any(previous_pixel >= data.params.zw) { return v; }
    let previous = textureLoad(previous_weapon,vec2<i32>(previous_pixel * 0.25),0);
    let incoming = previous.xy * data.flags.z;
    let same_depth = abs(previous.z-z) <= 0.04 * z;
    let vp = v * data.params.zw;
    let ip = incoming * data.params.zw;
    return select(v,incoming,same_depth && dot(ip,ip) > dot(vp,vp));
}
@if(!REDUCE_RAW && !REDUCE_FIELD)
fn weapon(uv: vec2<f32>) -> vec3<f32> {
    let p = clamp(vec2<i32>(uv * data.params.zw),vec2(0),vec2<i32>(data.params.zw)-vec2(1));
    @if(MULTISAMPLED) {
        var velocity = vec2(0.0);
        var coverage = 0.0;
        var z = 0.0;
        let count = textureNumSamples(motion);
        for (var i = 0u; i < count; i++) {
            let sample_depth = textureLoad(depth,p,i32(i));
            if sample_depth > 0.0 {
                z = max(z,sample_depth);
                velocity += textureLoad(motion,p,i32(i)).xy;
                coverage += 1.0;
            }
        }
        return vec3(weapon_exposure(p,velocity / max(coverage,1.0),z),coverage / f32(count));
    }
    @if(!MULTISAMPLED) {
        return weapon_tap(uv);
    }
}
// Trail taps read one sample: the gather already averages 15-25 taps, and reading every MSAA
// sample on every tap made fast swings cost up to 22 ms of GPU.
@if(!REDUCE_RAW && !REDUCE_FIELD)
fn weapon_tap(uv: vec2<f32>) -> vec3<f32> {
    let p = clamp(vec2<i32>(uv * data.params.zw),vec2(0),vec2<i32>(data.params.zw)-vec2(1));
    let z = textureLoad(depth,p,0);
    if z == 0.0 { return vec3(0.0); }
    return vec3(weapon_exposure(p,textureLoad(motion,p,0).xy,z),1.0);
}
@if(!REDUCE_RAW && !REDUCE_FIELD)
@fragment
fn composite(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let base = textureSampleLevel(frame,linear_sampler,in.uv,0.0);
    let tile_size = vec2<i32>(textureDimensions(tiles));
    let tile = clamp(vec2<i32>(in.uv * vec2<f32>(tile_size)),vec2(0),tile_size-vec2(1));
    let dominant = textureLoad(tiles,tile,0).xy;
    // Maximum UV length bounds every owned sample; max dimension keeps this
    // conservative on wide/tall frames. Empty regions need no MSAA depth reads.
    if data.params.x == 0.0 || length(dominant)*max(data.params.z,data.params.w)*data.params.y < 1.0 { return base; }
    let own = weapon(in.uv);
    // A covered pixel follows its own surface, even when a nearby part moves faster.
    let velocity = select(dominant,own.xy,own.z > 0.0) * data.params.y;
    let pixel_motion = length(velocity * data.params.zw);
    if pixel_motion < 1.0 || data.params.x == 0.0 { return base; }
    let vector = velocity * min(1.0,data.params.x / max(length(velocity),0.00001));
    let trail_px = length(vector * data.params.zw);
    let vector_dir = normalize(vector);
    // Odd tap counts always include the current pixel at count / 2: thin/slow surfaces cannot
    // lose all coverage, while per-pixel phase on the other taps prevents banding within 15 taps.
    let count = i32(clamp(ceil(trail_px * 0.35),5.0,15.0)) | 1;
    let inv_count = 1.0 / f32(count);
    let center_tap = count / 2;
    let jitter = fract(52.9829189*fract(dot(in.position.xy,vec2(0.06711056,0.00583715))));
    let world = textureSampleLevel(background,linear_sampler,in.uv,0.0);
    var sum = vec3(0.0);
    var coverage = 0.0;
    var valid_taps = 0.0;
    for (var i = 0; i < count; i++) {
        let phase = select(jitter,0.5,i == center_tap);
        let t = (f32(i)+phase)*inv_count-0.5;
        let offset = vector * t;
        let uv = in.uv + offset;
        if any(uv < vec2(0.0)) || any(uv > vec2(1.0)) { continue; }
        valid_taps += 1.0;
        let sample = weapon_tap(uv);
        if sample.z == 0.0 { continue; }
        let exposure = sample.xy * data.params.y;
        let distance = abs(t) * trail_px;
        let reach = length(exposure * data.params.zw) * 0.5;
        // Different weapon surfaces may move in different directions or remain still.
        // Reject their motion/color, not their opaque coverage over the current surface.
        let alignment = abs(dot(normalize(exposure+vec2(1e-12)),vector_dir));
        let accepted = select(0.0,smoothstep(0.5,0.9,alignment),reach >= distance);
        let weight = sample.z * accepted;
        let retained = sample.z * (1.0-accepted) * own.z;
        if weight > 0.0 {
            sum += textureSampleLevel(frame,linear_sampler,uv,0.0).rgb * weight;
        }
        if retained > 0.0 {
            sum += base.rgb * retained;
        }
        coverage += weight + retained;
    }
    // Offscreen taps are unknown, not transparent background. Normalize both color
    // and coverage by available samples so clipped guns do not fade at screen edges.
    let normalization = max(valid_taps,1.0);
    let alpha = min(coverage/normalization,1.0);
    if alpha == 0.0 { return mix(base,select(world,base,own.z < 0.5),data.flags.y); }
    let reconstructed = vec4(sum/normalization + world.rgb * (1.0-alpha),base.a);
    return mix(base, reconstructed, smoothstep(1.0,3.0,pixel_motion)*data.flags.y);
}
