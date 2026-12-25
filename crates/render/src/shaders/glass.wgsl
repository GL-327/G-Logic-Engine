struct VertexIn {
    @location(0) position: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec3f,
    @location(3) roughness: f32,
    @location(4) metallic: f32,
    @location(6) m0: vec4f,
    @location(7) m1: vec4f,
    @location(8) m2: vec4f,
    @location(9) m3: vec4f,
    @location(12) crack_front: vec4f,
};

struct VertexOut {
    @builtin(position) clip: vec4f,
    @location(0) world_pos: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec3f,
    // glass reuses the metallic slot to mark fracture edges, which glass never needs for metal
    @location(3) edge: f32,
    @location(4) @interpolate(flat) crack_front: vec4f,
};

@vertex
fn vs_main(in: VertexIn) -> VertexOut {
    let model = mat4x4f(in.m0, in.m1, in.m2, in.m3);
    let world = model * vec4f(in.position, 1.0);
    var out: VertexOut;
    out.clip = on_screen(world.xyz);
    out.world_pos = world.xyz;
    out.normal = (model * vec4f(in.normal, 0.0)).xyz;
    out.color = in.color;
    out.edge = in.metallic;
    out.crack_front = in.crack_front;
    return out;
}

@group(1) @binding(0) var shadow_map: texture_depth_2d_array;
@group(1) @binding(1) var shadow_sampler: sampler_comparison;

// What a pane out of doors mirrors: the sky, or the front of whatever stands in the way of it. The map drawn straight down from above
// says how high things are for 40 m round the eye, so how far along `dir` one stands higher than the way there is found a step at a
// time. What it looks like there isn't known: a wall as light as the day makes it, with a row of windows to a storey.
fn mirrored_outside(pane: vec3f, dir: vec3f) -> vec3f {
    if globals.features.y < 0.5 || dir.y > 0.9 {
        return sky(dir);
    }
    var steps = array<f32, 7>(2.5, 5.0, 8.0, 11.5, 16.0, 22.0, 30.0);
    for (var i = 0; i < 7; i++) {
        let at = pane + dir * steps[i];
        let p = globals.light_view_proj[3] * vec4f(at, 1.0);
        let uv = vec2f(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
        if any(uv < vec2f(0.0)) || any(uv > vec2f(1.0)) {
            break;
        }
        if textureSampleCompareLevel(shadow_map, shadow_sampler, uv, 3, p.z) > 0.5 {
            continue;
        }
        if dir.y < -0.12 {
            // tarmac, which is a good deal darker than the sky's own ground
            return (sky_light(vec3f(0.0, 1.0, 0.0)) + max(globals.sun_dir.y, 0.0) * globals.sun_color.rgb * globals.sun_dir.w * 0.5) * 0.08;
        }
        let back = -normalize(vec3f(dir.x, 0.0, dir.z));
        let light = sky_light(back) + max(dot(back, globals.sun_dir.xyz), 0.0) * globals.sun_color.rgb * globals.sun_dir.w * 0.5;
        let across = abs(fract((at.x - at.z) / 2.9) - 0.5) * 2.0;
        let up = abs(fract(at.y / 3.1) - 0.5) * 2.0;
        let window = (1.0 - smoothstep(0.32, 0.42, across)) * (1.0 - smoothstep(0.45, 0.55, up));
        return light * mix(vec3f(0.15, 0.115, 0.09), vec3f(0.025, 0.03, 0.04), window);
    }
    return sky(dir);
}

@fragment
fn fs_main(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    var n = normalize(in.normal);
    if !front {
        n = -n;
    }
    let v = normalize(globals.camera_pos.xyz - in.world_pos);
    let nv = clamp(dot(n, v), 0.0, 1.0);
    let fresnel = 0.04 + 0.96 * pow(1.0 - nv, 5.0);

    let sun = globals.sun_dir.xyz;
    let h = normalize(v + sun);
    let glint = pow(max(dot(n, h), 0.0), 900.0) * globals.sun_dir.w * 12.0 * globals.sun_color.rgb;
    let mirrored = reflect(-v, n);
    // both faces of a pane in a wall mirror what's on the eye's side of it
    let lamps = room_light(in.world_pos + v * 0.3, n);
    var reflection = room_seen(in.world_pos + v * 0.3, mirrored, 0.02) * fresnel * lamps.w;
    if lamps.w < 1.0 {
        reflection += (mirrored_outside(in.world_pos, mirrored) * fresnel + glint) * (1.0 - lamps.w);
    }

    // a crack only exists once the crack front has run past this point; before that the
    // pane is still in one piece here and the shard's broken face isn't there to see
    if in.edge > 0.5 && distance(in.world_pos, in.crack_front.xyz) > in.crack_front.w {
        discard;
    }

    // premultiplied: what we add on top, and how much of the background we block
    if in.edge > 0.5 {
        let lit = in.color * ((sky_light(n) + max(dot(n, sun), 0.0) * globals.sun_color.rgb * globals.sun_dir.w * 0.5) * (1.0 - lamps.w) + lamps.rgb * lamps.w);
        return vec4f(lit * 0.8 + reflection, 0.85);
    }
    let absorption = 0.06 + 0.25 * (1.0 - nv);
    return vec4f(reflection + in.color * 0.015, min(absorption + fresnel, 1.0));
}
