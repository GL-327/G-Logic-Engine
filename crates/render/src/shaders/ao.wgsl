@group(1) @binding(0) var depth_tex: texture_depth_2d;
@group(1) @binding(1) var normal_tex: texture_2d<f32>;
@group(1) @binding(2) var shadow_map: texture_depth_2d_array;
@group(1) @binding(3) var shadow_sampler: sampler_comparison;
// the unblurred result, for the blur
@group(1) @binding(4) var ao_tex: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return fullscreen_position(i);
}

fn depth_at(c: vec2i) -> f32 {
    return textureLoad(depth_tex, clamp(c, vec2i(0), vec2i(globals.screen.xy) - 1), 0);
}

// How far from the eye the surface seen at a full-size pixel is.
fn away(c: vec2i) -> f32 {
    return distance(globals.camera_pos.xyz, world_from_depth((vec2f(c) + 0.5) * globals.screen.zw, depth_at(c)));
}

fn interleaved_gradient_noise(p: vec2f) -> f32 {
    return fract(52.9829189 * fract(dot(p, vec2f(0.06711056, 0.00583715))));
}

fn ssao(world: vec3f, n: vec3f, pixel: vec2f) -> f32 {
    let away = distance(world, globals.camera_pos.xyz);
    if away > 22.0 || globals.features.z < 0.5 {
        return 1.0;
    }
    let noise = interleaved_gradient_noise(pixel);
    let t = normalize(cross(n, select(vec3f(0.0, 1.0, 0.0), vec3f(1.0, 0.0, 0.0), abs(n.y) > 0.9)));
    let b = cross(n, t);
    // close to, what shades a face is the rest of the face
    let radius = min(0.5, 0.25 * away);
    let samples = 8;
    var occlusion = 0.0;
    for (var i = 0; i < samples; i++) {
        let fi = f32(i);
        let angle = (fi + noise) * 2.39996;
        let r = sqrt((fi + 0.5) / f32(samples));
        let dir = t * cos(angle) * r + b * sin(angle) * r + n * sqrt(max(1.0 - r * r, 0.0));
        let s = world + dir * radius * mix(0.15, 1.0, fract(noise + fi * 0.618));
        let clip = globals.view_proj * vec4f(s, 1.0);
        let ndc = clip.xyz / clip.w;
        let suv = vec2f(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
        if any(suv < vec2f(0.0)) || any(suv > vec2f(1.0)) {
            continue;
        }
        let c = vec2i(suv * globals.screen.xy);
        if depth_at(c) < 1.0 {
            let gap = distance(globals.camera_pos.xyz, s) - away(c);
            if gap > 0.04 * radius {
                occlusion += 1.0 - smoothstep(0.0, radius * 2.0, gap);
            }
        }
    }
    return 1.0 - occlusion / f32(samples);
}

// How much of the sky a point sees. The map drawn straight down from above has the highest thing over every
// spot near the eye; looking out along a cone 45 degrees off the vertical, the point sees the sky that way if
// it's above whatever is there. Under a roof or a car that's nowhere, in an open field everywhere. A room's wall only
// looks into the room: what's the other side of it, a lower ceiling say, shades none of it.
fn sky_seen(world: vec3f, n: vec3f, indoors: bool, pixel: vec2f) -> f32 {
    if globals.features.y < 0.5 {
        return 1.0;
    }
    let cell = vec2u(pixel) % 4u;
    let spin = (f32(cell.x * 4u + cell.y) + 0.5) / 16.0 * 1.5708;
    var seen = 0.0;
    // nothing straight up: on a face that would be the brow and nose, a map texel at a time
    for (var i = 0; i < 8; i++) {
        let ring = select(2.6, 0.9, i < 4);
        let around = spin + f32(i) * 1.5708 + select(0.0, 0.785, i >= 4);
        var way = vec2f(cos(around), sin(around));
        if indoors && abs(n.y) < 0.5 {
            way -= 2.0 * min(dot(way, n.xz), 0.0) * n.xz;
        }
        let at = world + vec3f(way.x * ring, ring + 0.06, way.y * ring);
        let p = globals.light_view_proj[3] * vec4f(at, 1.0);
        let uv = vec2f(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
        if any(uv < vec2f(0.0)) || any(uv > vec2f(1.0)) {
            seen += 1.0;
            continue;
        }
        seen += textureSampleCompareLevel(shadow_map, shadow_sampler, uv, 3, p.z);
    }
    return seen / 8.0;
}

@fragment
fn fs_ao(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let coord = vec2i(pos.xy) * 2;
    let d = depth_at(coord);
    if d >= 1.0 {
        return vec4f(1.0, 1.0, 0.0, 1.0);
    }
    let world = world_from_depth((vec2f(coord) + 0.5) * globals.screen.zw, d);
    let n = normalize(textureLoad(normal_tex, coord, 0).xyz);
    // the map looks down from the sky, or from under the ceiling of whatever room the eye is in, and says nothing of the others
    let room = room_at(world);
    let eye_room = i32(globals.indoors.y) - 1;
    var open = 1.0;
    if room == eye_room {
        open = sky_seen(world, n, room >= 0, pos.xy);
    } else if room >= 0 {
        open = 0.8;
    }
    return vec4f(ssao(world, n, pos.xy), open, 0.0, 1.0);
}

// Averages 4 by 4, the size of the pattern of turns, over what's about as far from the eye.
@fragment
fn fs_blur(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let c = vec2i(pos.xy);
    let size = vec2i(textureDimensions(ao_tex, 0));
    let middle = away(c * 2);
    var sum = vec2f(0.0);
    var weight = 0.0;
    for (var y = -2; y < 2; y++) {
        for (var x = -2; x < 2; x++) {
            let at = clamp(c + vec2i(x, y), vec2i(0), size - 1);
            let w = exp(-abs(away(at * 2) - middle) / (0.04 * middle + 0.02));
            sum += textureLoad(ao_tex, at, 0).rg * w;
            weight += w;
        }
    }
    return vec4f(sum / max(weight, 1e-4), 0.0, 1.0);
}
