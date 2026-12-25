@group(1) @binding(0) var depth_tex: texture_depth_2d;
@group(1) @binding(1) var normal_tex: texture_2d<f32>;

struct VertexIn {
    @location(0) position: vec3f,
    @location(6) m0: vec4f,
    @location(7) m1: vec4f,
    @location(8) m2: vec4f,
    @location(9) m3: vec4f,
    @location(10) i0: vec4f,
    @location(11) i1: vec4f,
    @location(12) i2: vec4f,
    @location(13) i3: vec4f,
    @location(14) params: vec4f,
    @location(15) detail: vec4f,
};

struct VertexOut {
    @builtin(position) clip: vec4f,
    @location(0) @interpolate(flat) i0: vec4f,
    @location(1) @interpolate(flat) i1: vec4f,
    @location(2) @interpolate(flat) i2: vec4f,
    @location(3) @interpolate(flat) i3: vec4f,
    // age, seed, opacity, kind
    @location(4) @interpolate(flat) params: vec4f,
    @location(5) @interpolate(flat) up: vec3f,
    @location(6) @interpolate(flat) detail: vec4f,
};

struct DecalOut {
    @location(0) albedo: vec4f,
    @location(1) material: vec4f,
};

@vertex
fn vs_main(in: VertexIn) -> VertexOut {
    let model = mat4x4f(in.m0, in.m1, in.m2, in.m3);
    var out: VertexOut;
    out.clip = on_screen((model * vec4f(in.position, 1.0)).xyz);
    out.i0 = in.i0;
    out.i1 = in.i1;
    out.i2 = in.i2;
    out.i3 = in.i3;
    out.params = in.params;
    out.up = normalize(in.m1.xyz);
    out.detail = in.detail;
    return out;
}

fn scorch(local: vec3f, seed: f32) -> DecalOut {
    let uv = local.xz;
    let r = length(uv);
    let n = fbm(vec3f(uv * 4.0, seed));
    let hole = 1.0 - smoothstep(0.1, 0.14, r + (n - 0.5) * 0.06);
    let soot = (1.0 - smoothstep(0.15, 1.0, r + (n - 0.5) * 0.5)) * 0.85;
    let alpha = max(hole, soot);

    var out: DecalOut;
    out.albedo = vec4f(mix(vec3f(0.03, 0.028, 0.025), vec3f(0.005), hole), alpha);
    out.material = vec4f(0.95, 0.0, 0.0, alpha);
    return out;
}

fn skid(local: vec3f, earth: f32) -> DecalOut {
    let edge = 1.0 - smoothstep(0.68, 1.0, abs(local.x));
    let across = 1.0 - smoothstep(0.72, 1.0, abs(local.z));
    let grain = noise3(vec3f(local.xz * vec2f(18.0, 7.0), earth * 11.0));
    let mask = edge * across * (0.78 + 0.22 * grain);
    let hard = vec3f(0.018, 0.016, 0.014);
    let loose = vec3f(0.20, 0.15, 0.095);
    var out: DecalOut;
    out.albedo = vec4f(mix(hard, loose, earth), mask);
    out.material = vec4f(0.96, 0.0, 1.0, mask);
    return out;
}

// A bullet mark: `local` is 1 at the edge of the box, and the hole itself is about a fifth of that.
fn bullet_mark(local: vec3f, seed: f32, kind: f32) -> DecalOut {
    let uv = local.xz;
    let r = length(uv);
    let ragged = fbm(vec3f(uv * 3.5, seed));
    let fine = noise3(vec3f(uv * 14.0, seed + 5.0));
    var out: DecalOut;
    if kind < 2.5 {
        // masonry: a shallow pale crater with a broken edge, darkening into the hole
        let edge = r + (ragged - 0.5) * 0.5 + (fine - 0.5) * 0.12;
        let crater = 1.0 - smoothstep(0.4, 0.46, edge);
        let hole = 1.0 - smoothstep(0.1, 0.2, edge);
        let shade = 0.5 + 0.28 * dot(normalize(uv + vec2f(0.001)), normalize(vec2f(0.6, 0.8))) * smoothstep(0.1, 0.4, r);
        out.albedo = vec4f(mix(vec3f(0.62, 0.58, 0.52) * (shade + 0.35 * fine), vec3f(0.02), hole), crater * 0.9);
        out.material = vec4f(1.0, 0.0, 1.0 - 0.5 * hole, crater);
    } else if kind < 3.5 {
        // metal: paint flaked back to bright steel, a raised lip catching the light, a black hole
        let flake = 1.0 - smoothstep(0.42, 0.5, r + (ragged - 0.5) * 0.5);
        let lip = 1.0 - smoothstep(0.26, 0.32, r + (fine - 0.5) * 0.04);
        let hole = 1.0 - smoothstep(0.17, 0.21, r + (fine - 0.5) * 0.05);
        let bright = mix(vec3f(0.3), vec3f(0.75), lip);
        out.albedo = vec4f(mix(bright, vec3f(0.005), hole), max(flake, lip));
        out.material = vec4f(mix(0.35, 0.9, hole), 1.0 - hole, 1.0, max(flake, lip));
    } else if kind < 4.5 {
        // wood: a dark hole with pale fibers torn up along the grain
        let torn = vec2f(uv.x, uv.y * 0.42);
        let fibers = noise3(vec3f(uv.x * 26.0, uv.y * 3.0, seed));
        let split = 1.0 - smoothstep(0.2, 0.34, length(torn) + (fibers - 0.5) * 0.3);
        let hole = 1.0 - smoothstep(0.13, 0.2, r + (fine - 0.5) * 0.08);
        out.albedo = vec4f(mix(vec3f(0.62, 0.46, 0.28) * (0.6 + 0.6 * fibers), vec3f(0.015), hole), split * 0.9);
        out.material = vec4f(0.95, 0.0, 1.0 - 0.5 * hole, split);
    } else if kind > 5.5 {
        // a cut: a dark line tapering to its ends, with what it raised pale either side of it
        let taper = sqrt(max(1.0 - uv.x * uv.x, 0.0));
        let off = abs(uv.y + (noise3(vec3f(uv.x * 4.0, 0.0, seed)) - 0.5) * 0.25);
        let fibers = noise3(vec3f(uv.x * 30.0, uv.y * 4.0, seed));
        let raised = 1.0 - smoothstep(0.35 * taper, 0.75 * taper, off + (fibers - 0.5) * 0.3);
        let cut = 1.0 - smoothstep(0.1 * taper, 0.26 * taper, off);
        let metal = kind > 6.5;
        let pale = select(vec3f(0.6, 0.47, 0.31) * (0.65 + 0.5 * fibers), vec3f(0.72), metal);
        let deep = select(vec3f(0.06, 0.04, 0.025), vec3f(0.5), metal);
        out.albedo = vec4f(mix(pale, deep, cut), raised * select(0.85, 0.7, metal));
        out.material = vec4f(select(0.95, 0.3, metal), select(0.0, 1.0, metal), 1.0 - 0.4 * cut, raised);
        return out;
    } else {
        let hole = 1.0 - smoothstep(0.16, 0.24, r + (fine - 0.5) * 0.1);
        let scuff = (1.0 - smoothstep(0.2, 0.5, r + (ragged - 0.5) * 0.3)) * 0.4;
        out.albedo = vec4f(mix(vec3f(0.12), vec3f(0.01), hole), max(hole, scuff));
        out.material = vec4f(0.95, 0.0, 1.0, max(hole, scuff));
    }
    // fade the very edge of the box so nothing ever ends in a straight line
    out.albedo.a *= 1.0 - smoothstep(0.85, 1.0, r);
    return out;
}

// ---- Blood ----
//
// Every mark of blood says how much of it there is at a pixel, and the marks there are added up: what's seen is drawn from
// the sum (`bloodied` in lighting.wgsl), so drops that land close run together and a pool has one edge however many
// pieces it's kept in. A mark gives how much is standing there, which has its edge where the sum passes a half, how deep
// that stands, mm, and how deep a film there is that's only stained or soaked into the surface, mm, with no edge of its own.

// How much there is `d` radii out from the middle of a drop or a piece of a pool: a half at 1, where its edge is by itself,
// and nothing by 2. Another one near enough lifts it over the half in between, and they join as two drops do.
fn swell(d: f32) -> f32 {
    let k = max(1.0 - 0.25 * d * d, 0.0);
    return 0.889 * k * k;
}

// Where a drop struck, local X the way it was going. The stain itself is the middle half of the box; round it are the
// spines it threw out, its tail, longer the lower it skimmed in, and the small drops it flung off. X is how much of it
// there is and Y how deep, of the stain's own depth.
fn stain(uv: vec2f, seed: f32, spines: f32, skim: f32) -> vec2f {
    let p = uv + vec2f(0.3 * skim, 0.0);
    let r = length(p);
    let ang = atan2(p.y, p.x);
    // a drop that came in at a slant throws everything ahead of it
    let ahead = mix(1.0, smoothstep(-0.3, 0.8, cos(ang)), smoothstep(0.1, 0.5, skim));
    let hard = smoothstep(6.0, 40.0, spines);
    let count = max(round(spines), 3.0);
    // The spreading rim breaks into fingers where it happens to be thickest (a Rayleigh-Taylor instability), not at even
    // spacing: each lies anywhere in its share of the rim and is as wide and long as it happens to be, tapers to its tip,
    // and the longer ones have often pinched a drop off beyond it
    let turn = ang / 6.2832 * count + hash3(vec3f(seed, 1.0, 2.0));
    let which = floor(turn) - count * floor(floor(turn) / count);
    let reach = hash3(vec3f(which, seed, 3.0));
    let long = 0.34 * hard * reach * reach * ahead;
    let base = 0.46 + (noise3(vec3f(p * 2.6, seed)) - 0.5) * 0.12;
    let off = abs(fract(turn) - 0.2 - 0.6 * hash3(vec3f(which, seed, 4.0)));
    let tip = clamp((r - base) / max(long, 1e-4), 0.0, 1.0);
    let girth = (0.12 + 0.16 * hash3(vec3f(which, seed, 5.0))) * sqrt(1.0 - tip);
    let finger = long * (1.0 - smoothstep(girth * 0.4, girth, off));
    var much = swell(r / (base + finger));
    var deep = 1.0;
    let beyond = vec2f(r - base - long - 0.05 - 0.04 * reach, off * 6.2832 * r / count);
    much = max(much, step(0.1, long) * step(0.45, hash3(vec3f(which, seed, 6.0))) * swell(length(beyond) / (0.018 + 0.02 * reach)));

    // the tail, and the drop it throws on ahead of itself
    let front = 0.42 - 0.3 * skim;
    let far = front + 0.52 * smoothstep(0.1, 0.7, skim);
    let t = clamp((uv.x - front) / max(far - front, 0.001), 0.0, 1.0);
    let wide = 0.21 * pow(1.0 - t, 1.6) + 0.012;
    let tail = swell(length(vec2f(max(uv.x - far, 0.0), uv.y)) / wide) * smoothstep(front - 0.12, front, uv.x) * smoothstep(0.12, 0.3, skim);
    let thrown = swell(length(uv - vec2f(far + 0.1, 0.0)) / 0.045) * smoothstep(0.25, 0.45, skim);
    // what it flung off round itself
    let cell = uv * 6.0;
    let id = floor(cell);
    let h = hash3(vec3f(id, seed));
    let spot = 0.06 + 0.13 * hash3(vec3f(id, seed + 7.0));
    let place = fract(cell) - 0.5 - (vec2f(h, fract(h * 13.7)) - 0.5) * 0.4;
    let flung = swell(length(place) / spot) * step(1.0 - 0.22 * hard * ahead, h) * step(r, 0.95);
    let thin = max(tail, max(thrown, flung));
    if thin > much {
        much = thin;
        deep = 0.45;
    }
    return vec2f(much, deep);
}

// Blood that ran down from a stain, local X down the wall: a thin track that wanders a little, and a bead standing at the
// bottom of it. `slim` is the box's width over its length, which keeps both the same size as the run grows.
fn run(uv: vec2f, seed: f32, slim: f32) -> vec2f {
    let down = (uv.x + 1.0) / slim;
    let off = uv.y - (noise3(vec3f(down * 0.12, seed, 0.0)) - 0.5) * 0.7 * smoothstep(0.0, 4.0, down);
    let tip = 2.0 / slim - 0.6;
    // no two stretches of it as wide as each other, and where it hung a moment wider still
    let wide = 0.17 + 0.16 * noise3(vec3f(down * 0.5, seed, 5.0));
    let track = swell(length(vec2f(max(down - tip, 0.0), off)) / wide);
    let bead = swell(length(vec2f((down - tip) * 0.75, off)) / 0.4);
    return vec2f(max(track, bead), mix(1.0, 5.0, bead * bead));
}

// A length of the streak something bloody left as it was dragged along local X, `along` m from where the streak began and
// `half` m from its middle to its end: scratchy lines that thin out and start again. Each fades out over the next.
fn streaked(uv: vec2f, seed: f32, along: f32, half: f32) -> f32 {
    let x = along + uv.x * half;
    let coarse = noise3(vec3f(uv.y * 5.0, x * 5.0, seed));
    let fine = noise3(vec3f(uv.y * 19.0, x * 9.0, seed + 3.0));
    let lines = smoothstep(0.34, 0.72, 0.55 * coarse + 0.45 * fine);
    let ragged = abs(uv.y) + (noise3(vec3f(x * 14.0, seed, 7.0)) - 0.5) * 0.4;
    return (0.12 + 1.3 * lines) * (1.0 - smoothstep(0.55, 0.92, ragged)) * (1.0 - abs(uv.x));
}

fn oval(p: vec2f, at: vec2f, half: vec2f) -> f32 {
    return length((p - at) / half) - 1.0;
}

// How far outside a finger from `a` to `b` this is, `wide` thick, over its thickness.
fn finger(p: vec2f, a: vec2f, b: vec2f, wide: f32) -> f32 {
    let ab = b - a;
    let t = clamp(dot(p - a, ab) / dot(ab, ab), 0.0, 1.0);
    return distance(p, a + ab * t) / wide - 1.0;
}

// Where a sole or a hand pressed: `kind` is 7 for a shoe, 8 for a bare foot and 9 for a hand. In lengths of it, toes or
// fingers towards X, and Y towards the outside of the foot or away from the thumb.
fn printed(uv: vec2f, seed: f32, kind: f32, side: f32) -> f32 {
    let p = vec2f(uv.x * 0.6, uv.y * 0.42 * side);
    var off = 0.0;
    var tread = 1.0;
    if kind < 7.5 {
        off = min(oval(p, vec2f(0.19, 0.0), vec2f(0.3, 0.17)), oval(p, vec2f(-0.35, 0.01), vec2f(0.15, 0.125)));
        // bars across a rubber sole, bent into chevrons, with grooves between that don't touch
        tread = smoothstep(0.25, 0.45, abs(fract(p.x * 15.0 + abs(p.y) * 4.0) - 0.5) * 2.0);
    } else if kind < 8.5 {
        off = min(oval(p, vec2f(-0.37, 0.0), vec2f(0.135, 0.12)), oval(p, vec2f(0.2, 0.0), vec2f(0.145, 0.18)));
        off = min(off, finger(p, vec2f(-0.3, 0.045), vec2f(0.16, 0.085), 0.075));
        off = min(off, oval(p, vec2f(0.43, -0.115), vec2f(0.07, 0.055)));
        for (var k = 0; k < 4; k++) {
            let i = f32(k);
            off = min(off, oval(p, vec2f(0.415 - 0.012 * i * (1.0 + i), -0.02 + 0.055 * i), vec2f(0.036, 0.028)));
        }
    } else {
        off = min(oval(p, vec2f(-0.3, 0.06), vec2f(0.17, 0.12)), oval(p, vec2f(-0.27, -0.1), vec2f(0.17, 0.09)));
        off = min(off, oval(p, vec2f(-0.08, 0.0), vec2f(0.075, 0.19)));
        for (var k = 0; k < 4; k++) {
            let i = f32(k);
            let y = -0.14 + 0.095 * i;
            // three pads to a finger, with the creases between them clear
            let long = 0.5 - 0.06 * abs(i - 1.0) - 0.05 * step(2.5, i);
            let a = vec2f(0.03, y);
            let b = vec2f(long - 0.04, y * 1.35);
            let part = finger(p, a, b, 0.042) + 0.7 * smoothstep(0.1, 0.02, abs(fract((p.x - a.x) / (long - 0.01) * 3.0) - 0.02));
            off = min(off, part);
        }
        off = min(off, finger(p, vec2f(-0.16, -0.18), vec2f(0.06, -0.33), 0.045));
    }
    // it never takes evenly, and what's squeezed out from under it stands along the edge
    let patchy = smoothstep(0.25, 0.6, fbm(vec3f(p * 9.0, seed)));
    let inside = 1.0 - smoothstep(-0.12, 0.05, off + (noise3(vec3f(p * 40.0, seed)) - 0.5) * 0.2);
    let rim = smoothstep(-0.35, -0.1, off);
    return inside * tread * (0.25 + 0.75 * patchy) * (0.8 + 0.6 * rim);
}

// What one mark of blood leaves at `uv`: how much stands there, how deep it does, mm, and how deep a film there is besides, mm.
fn blood(uv: vec2f, seed: f32, left: vec4f) -> vec3f {
    let mode = left.x;
    if mode > 6.5 {
        return vec3f(0.0, 0.0, left.z * printed(uv, seed, mode, left.y));
    }
    if mode > 5.5 {
        return vec3f(0.0, 0.0, left.z * streaked(uv, seed, left.y, left.w));
    }
    if mode > 4.5 {
        let ran = run(uv, seed, left.y);
        return vec3f(ran.x, ran.y * left.z, 0.0);
    }
    if mode > 3.5 {
        let struck = stain(uv, seed, left.y, left.w);
        return vec3f(struck.x, struck.y * left.z, 0.0);
    }
    if mode > 1.5 {
        // soaked into bare wood along its grain (X), or carpet, cloth and soil along the weave: feathered edge, darkest in the
        // middle, and nothing standing
        let is_wood = mode < 2.5;
        let grain = noise3(vec3f(uv.x * 4.0, uv.y * 38.0, seed));
        let fine = noise3(vec3f(uv.x * 12.0, uv.y * 90.0, seed + 5.0));
        let weave = 0.5 * noise3(vec3f(uv.x * 36.0, uv.y * 7.0, seed)) + 0.5 * noise3(vec3f(uv.x * 7.0, uv.y * 36.0, seed + 4.0));
        let lobes = fbm(vec3f(select(uv * 2.4, uv * vec2f(1.8, 3.4), is_wood), seed));
        let fiber = select((weave - 0.5) * 0.14, (grain - 0.5) * 0.16 + (fine - 0.5) * 0.06, is_wood);
        let shape = length(select(uv, uv * vec2f(0.82, 1.15), is_wood)) + (lobes - 0.5) * 0.36 + fiber;
        return vec3f(0.0, 0.0, (1.0 - smoothstep(0.22, 0.54, shape)) * (0.12 + 0.6 * left.z));
    }
    // a piece of a pool, or a film left where one ran
    return vec3f(swell(2.0 * length(uv)), left.z, 0.0);
}

// Where a mark's pixel is in its box, whatever's drawn there, and how much of the mark goes on it: none on a surface side-on
// to the way it's projected, or towards the ends of the box. `w` is 0 off the box altogether.
fn on_box(in: VertexOut) -> vec4f {
    let coord = vec2i(in.clip.xy);
    let depth = textureLoad(depth_tex, coord, 0);
    let world = world_from_depth(in.clip.xy * globals.screen.zw, depth);
    // the way it was drawn facing, not the way its depth runs across the pixel, which at the edge of whatever stands in a
    // pool was nonsense, and left specks of bare floor all round it
    let lies = textureLoad(normal_tex, coord, 0).xyz;
    let local = (mat4x4f(in.i0, in.i1, in.i2, in.i3) * vec4f(world, 1.0)).xyz;
    let off = depth >= 1.0 || any(abs(local) > vec3f(1.0));
    let fade = smoothstep(0.15, 0.45, dot(lies, in.up)) * (1.0 - smoothstep(0.6, 1.0, abs(local.y))) * in.params.z;
    return vec4f(local, select(fade, 0.0, off));
}

@fragment
fn fs_main(in: VertexOut) -> DecalOut {
    let on = on_box(in);
    if on.w <= 0.0 {
        discard;
    }
    var out: DecalOut;
    if in.params.w > 1.5 {
        if in.params.w > 8.5 {
            out = skid(on.xyz, in.params.y);
        } else {
            out = bullet_mark(on.xyz, in.params.y, in.params.w);
        }
    } else {
        out = scorch(on.xyz, in.params.y);
    }
    out.albedo.a *= on.w;
    out.material.a *= on.w;
    return out;
}

@fragment
fn fs_blood(in: VertexOut) -> @location(0) vec4f {
    let on = on_box(in);
    if on.w <= 0.0 {
        discard;
    }
    let left = blood(on.xz, in.params.y, in.detail) * on.w;
    // how long it's been there goes with how much of it there is, so where marks lie over each other it's the average, by
    // its logarithm, that the lighting takes back out
    return vec4f(left.x, left.x * left.y, (left.x + 4.0 * left.z) * log2(1.0 + in.params.x / 60.0), left.z);
}
