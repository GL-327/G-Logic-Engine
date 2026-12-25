struct VertexIn {
    @location(0) position: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec3f,
    @location(3) roughness: f32,
    @location(4) metallic: f32,
    @location(5) surface: u32,
    @location(6) m0: vec4f,
    @location(7) m1: vec4f,
    @location(8) m2: vec4f,
    @location(9) m3: vec4f,
    @location(10) detail: vec4f,
    @location(11) anatomy: vec4f,
    @location(12) skin: vec4f,
    @location(15) rest: vec3f,
    @location(13) hangs: vec3u,
    @location(14) weights: vec2f,
};

struct VertexOut {
    @builtin(position) clip: vec4f,
    @location(0) world_pos: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec3f,
    @location(3) rough_metal: vec2f,
    @location(4) @interpolate(flat) surface: u32,
    @location(5) detail_pos: vec3f,
    @location(6) @interpolate(flat) anatomy: vec4f,
    @location(7) skin: vec4f,
    @location(8) local_normal: vec3f,
};

struct GBuffer {
    @location(0) albedo: vec4f,
    @location(1) normal: vec4f,
    @location(2) material: vec4f,
};

const STONE: u32 = 1u;
const METAL: u32 = 2u;
const FLESH: u32 = 3u;
const SKIN: u32 = 4u;
const BONE: u32 = 5u;
const CLOTH: u32 = 7u;
const QUILTED: u32 = 8u;
const BROKEN: u32 = 9u;
const BRICK: u32 = 10u;
const PAINT: u32 = 11u;
const WOOD: u32 = 12u;
const GRASS: u32 = 13u;
const ASPHALT: u32 = 14u;
const FOLIAGE: u32 = 15u;
const SLATE: u32 = 16u;
const HAIR: u32 = 17u;
const BRICKWORK: u32 = 19u;
const ASHLAR: u32 = 20u;
const SETTS: u32 = 23u;
const CLADDING: u32 = 24u;
const PRINT: u32 = 18u;
const VINYL: u32 = 21u;
const LAMP: u32 = 22u;

// Whether what's drawn with this can show a body's insides where it's cut (`DrawItem::anatomy`). What can't, the town's
// walls and roofs, is drawn without that code: the most a shader has to keep in mind at once is set aside for every pixel
// it shades, wherever that pixel's branch goes, and with less a card shades more pixels at a time.
override SHOWS_INSIDES: bool = true;

@vertex
fn vs_main(in: VertexIn) -> VertexOut {
    let model = mat4x4f(in.m0, in.m1, in.m2, in.m3);
    var position = vec4f(in.position, 1.0);
    var normal = vec4f(in.normal, 0.0);
    if in.surface == SKIN {
        // blood inside rounds out the belly, and the thigh on the side of the broken femur (left is +x)
        let belly = smoothstep(0.86, 1.05, in.rest.y) * (1.0 - smoothstep(1.22, 1.36, in.rest.y)) * smoothstep(-0.02, 0.06, in.rest.z);
        let side = step(0.0, in.rest.x * sign(in.skin.w));
        let thigh = smoothstep(0.2, 0.32, in.rest.y) * (1.0 - smoothstep(0.68, 0.78, in.rest.y)) * smoothstep(0.035, 0.075, abs(in.rest.x)) * side;
        position = vec4f(position.xyz + in.normal * (belly * in.skin.z * 0.025 + thigh * abs(in.skin.w) * 0.018), position.w);
    }
    // cloth's normals are longer than 1 by how far inside the garment's edges they are
    var skin = in.skin;
    if is_worn(in.surface) {
        let long = length(in.normal);
        skin = vec4f(long - 1.0, 0.0, 0.0, 0.0);
        normal = vec4f(in.normal / long, 0.0);
    }
    // a skinned mesh, a person, is drawn where its bones are this frame
    var color = in.color;
    if in.anatomy.z > 0.5 {
        let first = u32(in.anatomy.z) - 1u;
        position = skinned(first, in.hangs, in.weights, position);
        normal = skinned(first, in.hangs, in.weights, normal);
        color *= tint(first, in.hangs);
    }
    let world = model * position;
    var out: VertexOut;
    out.clip = on_screen(world.xyz);
    out.world_pos = world.xyz;
    out.normal = (model * normal).xyz;
    out.color = color;
    out.rough_metal = vec2f(in.roughness, in.metallic);
    out.surface = in.surface;
    // detail lives in rest space (plus a per-instance offset) so fracture pieces keep the parent's
    // pattern and deforming flesh carries its own
    out.detail_pos = in.rest * in.detail.w + in.detail.xyz;
    // where on a print it is doesn't change however the thing is broken or scaled
    if in.surface == PRINT {
        out.detail_pos = in.rest;
    }
    out.anatomy = in.anatomy;
    out.skin = skin;
    out.local_normal = normal.xyz;
    return out;
}

// ---- Blood lying on people: see film.rs ----

@group(0) @binding(7) var<storage, read> film_table: array<vec2u>;
@group(0) @binding(8) var<storage, read> film_blocks: array<u32>;

const FILM_CELL: f32 = 0.0015;
const FILM_CELLS: f32 = 7.0;
const FILM_DEEP: f32 = 2.2;
const FILM_EDGE: f32 = 0.12;
// Seconds in a tick of the clock films are stamped by (`film::TICK`).
const FILM_TICK: f32 = 15.0;

// How deep, of `FILM_DEEP`, a block has the blood at its corner `at`, and the tick it last got wetter at.
fn film_corner(block: u32, at: u32) -> vec2f {
    let pair = film_blocks[block * 256u + (at >> 1u)];
    let corner = pair >> ((at & 1u) * 16u);
    return vec2f(f32(corner & 0xffu) / 255.0, f32((corner >> 8u) & 0xffu));
}

// How deep the blood lies at `p` of the standing frame of `who`, 0 to 1 of `FILM_DEEP`, and how many seconds ago it was
// last wetted. Nothing's drawn of what's under `FILM_EDGE`.
fn film(who: u32, p: vec3f) -> vec2f {
    let cell = p / FILM_CELL;
    let block = floor(cell / FILM_CELLS);
    let at = vec3i(block) + vec3i(128, 8, 32);
    if any(at < vec3i(0)) || any(at > vec3i(255, 255, 63)) {
        return vec2f(0.0);
    }
    let key = (who << 22u) | (u32(at.x) << 14u) | (u32(at.y) << 6u) | u32(at.z);
    let first = (key * 2654435761u) >> 16u;
    for (var k = 0u; k < 16u; k++) {
        let entry = film_table[(first + k) & 0xffffu];
        if entry.x == 0u {
            break;
        }
        if entry.x != key {
            continue;
        }
        let within = cell - block * FILM_CELLS;
        let low = min(floor(within), vec3f(FILM_CELLS - 1.0));
        let t = within - low;
        let corner_at = u32(low.x) + 8u * u32(low.y) + 64u * u32(low.z);
        var deep = 0.0;
        var stamp = 0.0;
        for (var i = 0u; i < 8u; i++) {
            let to = vec3u(i & 1u, (i >> 1u) & 1u, i >> 2u);
            let share = mix(1.0 - t, t, vec3f(to));
            let corner = film_corner(entry.y, corner_at + to.x + 8u * to.y + 64u * to.z);
            let blood = share.x * share.y * share.z * corner.x;
            deep += blood;
            stamp += blood * corner.y;
        }
        return vec2f(deep, max(globals.adapt.w - stamp / max(deep, 1e-4), 0.0) * FILM_TICK);
    }
    return vec2f(0.0);
}

// The same, smoothed as a quadratic B-spline of the corners: between corners `film` rises and falls in straight lines,
// and close to, a wet surface of flat facets is what that looks like. It takes eight looks at it.
fn film_smooth(who: u32, p: vec3f) -> vec2f {
    let x = p / FILM_CELL;
    let near = round(x);
    let t = x - near;
    let before = 0.5 * (0.5 - t) * (0.5 - t);
    let after = 0.5 * (0.5 + t) * (0.5 + t);
    // the corner before this one and this one in one look between them, and the one after in another
    let both = 1.0 - after;
    let first = near - before / both;
    let last = near + 1.0;
    var deep = 0.0;
    var age = 0.0;
    for (var i = 0u; i < 8u; i++) {
        let far = vec3f(f32(i & 1u), f32((i >> 1u) & 1u), f32(i >> 2u));
        let share = mix(both, after, far);
        let lies = film(who, mix(first, last, far) * FILM_CELL);
        let blood = share.x * share.y * share.z * lies.x;
        deep += blood;
        age += blood * lies.y;
    }
    return vec2f(deep, age / max(deep, 1e-4));
}

// Bump mapping without tangents (Mikkelsen 2010), guarded against degenerate and sub-pixel triangles.
fn bump(n: vec3f, pos: vec3f, height: f32) -> vec3f {
    let nn = normalize(n);
    let dpx = dpdx(pos);
    let dpy = dpdy(pos);
    let dhx = dpdx(height);
    let dhy = dpdy(height);
    let r1 = cross(dpy, nn);
    let r2 = cross(nn, dpx);
    let det = dot(dpx, r1);
    let adet = abs(det);
    if adet < 1e-10 {
        return nn;
    }
    var grad = sign(det) * (dhx * r1 + dhy * r2);
    let glen = length(grad);
    let max_grad = adet * 0.65;
    if glen > max_grad {
        grad *= max_grad / glen;
    }
    return normalize(adet * nn - grad);
}

// Blends two incommensurate rotated noise samples to eliminate the 64-texel repeat periodicity.
fn macro_noise(p: vec3f) -> f32 {
    let p2 = vec3f(p.x * 0.862 - p.z * 0.648, p.y * 1.079, p.x * 0.648 + p.z * 0.862) + vec3f(19.3, 7.1, 31.7);
    return 0.55 * fbm3(p) + 0.45 * fbm3(p2);
}

// ---- Anatomy: the same forms and rules as anatomy.rs ----

struct BodyPart {
    a: vec4f,
    b: vec4f,
    rotation: vec4f,
    kind: u32,
    tissue: u32,
    blend: f32,
    // outline: the fat it carries under its skin beyond `fat_depth`'s (see `Anatomy::fat`)
    fat: f32,
};

@group(1) @binding(0) var<storage, read> outline: array<BodyPart>;
@group(1) @binding(1) var<storage, read> parts: array<BodyPart>;

const ELLIPSOID: u32 = 1u;
const BOUND: u32 = 2u;
const SKIN_DEPTH: f32 = 0.0025;
const FAT_DEPTH: f32 = 0.012;
// The ways skin's fine lines run square to: a tetrahedron's corners, so that whichever way the skin faces, three of them
// cross it at a fair angle to one another.
const CREASE_WAYS: array<vec3f, 4> = array<vec3f, 4>(vec3f(0.5774, 0.5774, 0.5774), vec3f(0.5774, -0.5774, -0.5774), vec3f(-0.5774, 0.5774, -0.5774), vec3f(-0.5774, -0.5774, 0.5774));

// Keep in step with `fat_depth` in anatomy.rs.
fn fat_depth(p: vec3f) -> f32 {
    let up = 0.38 + 0.27 * smoothstep(0.46, 0.6, p.y) + 0.45 * smoothstep(0.85, 1.0, p.y) - 0.7 * smoothstep(1.44, 1.55, p.y);
    return FAT_DEPTH * mix(up, 0.38, smoothstep(0.155, 0.175, abs(p.x)));
}

const T_SKIN: u32 = 0u;
const T_FAT: u32 = 1u;
const T_MUSCLE: u32 = 2u;
const T_TENDON: u32 = 3u;
const T_BONE: u32 = 4u;
const T_SPONGY_BONE: u32 = 5u;
const T_CARTILAGE: u32 = 6u;
const T_DISC: u32 = 7u;
const T_TOOTH: u32 = 8u;
const T_NERVE: u32 = 9u;
const T_BRAIN: u32 = 10u;
const T_FLUID: u32 = 11u;
const T_EYE: u32 = 12u;
const T_LENS: u32 = 13u;
const T_HEART: u32 = 14u;
const T_BLOOD: u32 = 15u;
const T_ARTERIAL_BLOOD: u32 = 16u;
const T_ARTERY: u32 = 17u;
const T_VEIN: u32 = 18u;
const T_LUNG: u32 = 19u;
const T_AIRWAY: u32 = 20u;
const T_AIR: u32 = 21u;
const T_LIVER: u32 = 22u;
const T_GALLBLADDER: u32 = 23u;
const T_STOMACH: u32 = 24u;
const T_SPLEEN: u32 = 25u;
const T_KIDNEY: u32 = 26u;
const T_PANCREAS: u32 = 27u;
const T_GUT: u32 = 28u;
const T_COLON: u32 = 29u;
const T_BLADDER: u32 = 30u;
const T_THYROID: u32 = 31u;
const T_TONGUE: u32 = 32u;
const T_ESOPHAGUS: u32 = 33u;
const T_GLAND: u32 = 34u;
const T_ERECTILE: u32 = 35u;
const T_TESTIS: u32 = 36u;
const T_UTERUS: u32 = 37u;
const T_OVARY: u32 = 38u;

fn round_cone(p: vec3f, a: vec3f, b: vec3f, ra: f32, rb: f32) -> f32 {
    let ba = b - a;
    let l2 = dot(ba, ba);
    if l2 < 1e-12 {
        return length(p - a) - max(ra, rb);
    }
    let rr = ra - rb;
    let a2 = l2 - rr * rr;
    let il2 = 1.0 / l2;
    let pa = p - a;
    let y = dot(pa, ba);
    let z = y - l2;
    let w = pa * l2 - ba * y;
    let x2 = dot(w, w);
    let y2 = y * y * l2;
    let z2 = z * z * l2;
    let k = sign(rr) * rr * rr * x2;
    if sign(z) * a2 * z2 > k {
        return sqrt(x2 + z2) * il2 - rb;
    }
    if sign(y) * a2 * y2 < k {
        return sqrt(x2 + y2) * il2 - ra;
    }
    return (sqrt(x2 * a2 * il2) + y * rr) * il2 - ra;
}

fn rotate_back(q: vec4f, v: vec3f) -> vec3f {
    let u = -q.xyz;
    let t = 2.0 * cross(u, v);
    return v + q.w * t + cross(u, t);
}

fn part_distance(part: BodyPart, p: vec3f) -> f32 {
    if part.kind == ELLIPSOID {
        let q = rotate_back(part.rotation, p - part.a.xyz);
        let r = part.b.xyz;
        let k0 = length(q / r);
        let k1 = length(q / (r * r));
        if k1 < 1e-9 {
            return -min(r.x, min(r.y, r.z));
        }
        return k0 * (k0 - 1.0) / k1;
    }
    return round_cone(p, part.a.xyz, part.b.xyz, part.a.w, part.b.w);
}

fn smooth_min(a: f32, b: f32, k: f32) -> f32 {
    if k <= 0.0 {
        return min(a, b);
    }
    let h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}

// How deep `p` is under the skin, and the fat the outline's forms carry there beyond `fat_depth`'s, mixed between
// forms as the smooth minimum mixes them (see `blended_fat` in anatomy.rs).
fn skin_depth(p: vec3f) -> vec2f {
    var d = 1e9;
    var fat = 0.0;
    for (var i = 0u; i < arrayLength(&outline); i++) {
        let part = outline[i];
        let here = part_distance(part, p);
        var t = select(0.0, 1.0, here < d);
        if part.blend > 0.0 {
            t = clamp(0.5 + 0.5 * (d - here) / part.blend, 0.0, 1.0);
        }
        fat = mix(fat, part.fat, t);
        d = smooth_min(d, here, part.blend);
    }
    return vec2f(-d, fat);
}

// Worley noise: distance to the nearest and second-nearest of a jittered grid of points, and a
// random value per nearest point. Borders between cells are where y - x is small.
fn cells(p: vec3f) -> vec3f {
    let i = floor(p);
    let f = fract(p);
    var d1 = 9.0;
    var d2 = 9.0;
    var id = 0.0;
    for (var z = -1; z <= 1; z++) {
        for (var y = -1; y <= 1; y++) {
            for (var x = -1; x <= 1; x++) {
                let g = vec3f(f32(x), f32(y), f32(z));
                let c = i + g;
                let r = g + vec3f(hash3(c), hash3(c + vec3f(17.1, 3.3, 9.7)), hash3(c + vec3f(5.9, 23.4, 1.1))) - f;
                let d = dot(r, r);
                if d < d1 {
                    d2 = d1;
                    d1 = d;
                    id = hash3(c + vec3f(7.7, 1.3, 4.2));
                } else if d < d2 {
                    d2 = d;
                }
            }
        }
    }
    return vec3f(sqrt(d1), sqrt(d2), id);
}

// Round pits: the nearest of a jittered grid of points, looking only at the eight cells round `p` (a pit
// is smaller than a cell, so the rest can't matter), and a random value for it. Value noise cut at a
// threshold gives square pits.
fn bubbles(p: vec3f) -> vec2f {
    let base = floor(p - 0.5);
    var d = 9.0;
    var id = 0.0;
    for (var i = 0; i < 8; i++) {
        let c = base + vec3f(f32(i & 1), f32((i >> 1) & 1), f32((i >> 2) & 1));
        let at = c + 0.15 + 0.7 * vec3f(hash3(c), hash3(c + vec3f(17.1, 3.3, 9.7)), hash3(c + vec3f(5.9, 23.4, 1.1)));
        let e = distance(at, p);
        if e < d {
            d = e;
            id = hash3(c + vec3f(7.7, 1.3, 4.2));
        }
    }
    return vec2f(d, id);
}

struct Look {
    albedo: vec3f,
    roughness: f32,
    sss: f32,
    // how readily its cut face films over with blood: 1 for what wells all over, 0 for what hardly bleeds
    bleeds: f32,
};
// How far what was painted last stands out of the cut, m: lobules of fat and bundles of muscle bulge once they're let go.
var<private> relief: f32;

// Where a point is in the part it belongs to.
struct Within {
    // how deep into it
    inside: f32,
    // how far off the nearest part listed before it is: as a rule its own lumen, chamber or canal
    lining: f32,
    // which way it runs: a cone's axis, or the body's own
    along: vec3f,
    // a cone's radius there and how far along it its nearer end is; no radius for anything else
    radius: f32,
    from_end: f32,
    // from an ellipsoid's middle, in its own frame and over its radii
    out: vec3f,
};

// Which way muscle runs where no part says: up and down the body and its hanging arms, and along the feet.
fn lie(p: vec3f) -> vec3f {
    return select(vec3f(0.0, 1.0, 0.0), vec3f(0.0, 0.0, 1.0), p.y < 0.07);
}

// Flesh that's in no part, `inside` under the skin.
fn loose(p: vec3f, inside: f32) -> Within {
    return Within(inside, 1.0, lie(p), 0.0, 1.0, vec3f(0.0));
}

fn within(part: BodyPart, p: vec3f, inside: f32, lining: f32) -> Within {
    if part.kind == ELLIPSOID {
        return Within(inside, lining, lie(p), 0.0, 1.0, rotate_back(part.rotation, p - part.a.xyz) / part.b.xyz);
    }
    let ba = part.b.xyz - part.a.xyz;
    let l2 = dot(ba, ba);
    if l2 < 1e-10 {
        return Within(inside, lining, lie(p), 0.0, 1.0, (p - part.a.xyz) / max(part.a.w, 1e-5));
    }
    let l = sqrt(l2);
    let t = clamp(dot(p - part.a.xyz, ba) / l2, 0.0, 1.0);
    return Within(inside, lining, ba / l, mix(part.a.w, part.b.w, t), min(t, 1.0 - t) * l, vec3f(0.0));
}

// Two axes square to `d`, whichever way it points.
fn across(d: vec3f) -> mat2x3f {
    let a = normalize(cross(d, select(vec3f(0.0, 0.0, 1.0), vec3f(1.0, 0.0, 0.0), abs(d.z) > 0.9)));
    return mat2x3f(a, cross(d, a));
}

// `cells` in a plane, nine of them instead of twenty-seven: for whatever runs one way, cut across.
fn cells2(p: vec2f) -> vec3f {
    let i = floor(p);
    let f = fract(p);
    var d1 = 9.0;
    var d2 = 9.0;
    var id = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let g = vec2f(f32(x), f32(y));
            let c = vec3f(i + g, 3.7);
            let r = g + vec2f(hash3(c), hash3(c + vec3f(17.1, 3.3, 9.7))) - f;
            let d = dot(r, r);
            if d < d1 {
                d2 = d1;
                d1 = d;
                id = hash3(c + vec3f(7.7, 1.3, 4.2));
            } else if d < d2 {
                d2 = d;
            }
        }
    }
    return vec3f(sqrt(d1), sqrt(d2), id);
}

// How much of a pattern whose features are `size` across still shows when a pixel covers `footprint` (the length of
// fwidth, about one and a half pixels): all of it while they're four pixels across or more, and none by two, the fewest
// that can draw a feature and the gap after it, so it never comes down to odd pixels that glitter as the eye moves.
fn shows(size: f32, footprint: f32) -> f32 {
    return 1.0 - smoothstep(0.35 * size, 0.7 * size, footprint);
}

// A line along the borders of `cells` or `cells2`, `width` wide in their y - x, where the cells are `size` apart: once
// it's narrower than a pixel it's drawn a pixel wide and as much fainter, which is what the pixel would see of it, where
// a line kept to its own width breaks into dots; and it goes as the cells themselves come down to a couple of pixels.
fn border(gap: f32, width: f32, size: f32, footprint: f32) -> f32 {
    let wide = max(width, footprint / size);
    return (1.0 - smoothstep(0.0, wide, gap)) * width / wide * shows(size, footprint);
}

// Fat, under the skin and round the organs: yellow lobules 2 to 5 mm across between thin white septa, with the odd
// small vessel.
fn fat(p: vec3f, grain: f32, footprint: f32) -> Look {
    let near = shows(1.0 / 230.0, footprint);
    // pale and creamy in some places, a deeper orange in others
    let tone = noise3(p * 60.0);
    var color = mix(vec3f(0.78, 0.5, 0.18), vec3f(0.86, 0.66, 0.36), tone);
    relief = 0.0;
    if near > 0.0 {
        // soft lobes pressed together: their sides are bent, not the flat faces of the cells they're drawn from
        let bend = vec3f(noise3(p * 520.0), noise3(p * 520.0 + vec3f(5.2, 1.3, 2.8)), noise3(p * 520.0 + vec3f(1.7, 9.2, 3.4))) - 0.5;
        let c = cells(p * 230.0 + bend * 0.7);
        // each bulges from between its neighbours, and light sinks into it, so its edges are only a little deeper in
        // colour: what marks it out is the shine on it
        let round = smoothstep(0.0, 0.5, c.y - c.x);
        var lobule = color * mix(vec3f(0.86, 0.72, 0.6), vec3f(1.05, 1.06, 1.1), round) * (0.92 + 0.16 * c.z);
        // the odd vessel a millimetre across
        let vessel = (1.0 - smoothstep(0.1, 0.18, c.x)) * shows(0.36 / 230.0, footprint);
        lobule = mix(lobule, vec3f(0.45, 0.06, 0.06), step(0.96, c.z) * vessel);
        color = mix(color, lobule, near);
        relief = 0.0007 * round * near;
    }
    return Look(color * (0.94 + 0.08 * grain), 0.32, 0.7, 0.15);
}

// Which of the muscles that fill whatever no part does a point is in: how far in from its edge it is, in cells (none at the
// edge), and a number of its own from 0 to 1. They're long cells that run the way the body does there. Keep in step with
// `belly` in anatomy.rs, which a stump's muscles draw back by.
fn belly(p: vec3f) -> vec2f {
    let run = select(vec3f(1.0, 0.35, 1.0), vec3f(1.0, 1.0, 0.35), p.y < 0.07);
    let warp = vec3f(noise3(p * 25.0), noise3(p * 25.0 + vec3f(5.2, 1.3, 2.8)), noise3(p * 25.0 + vec3f(1.7, 9.2, 3.4))) - 0.5;
    let c = cells(p * run * BELLIES + warp * 0.7);
    return vec2f(c.y - c.x, c.z);
}
const BELLIES: f32 = 22.0;

// Muscle as it's cut: fibres in bundles 1 to 3 mm across, each in a sleeve of paler perimysium. The bundles are prisms
// along `d`, so a cut across them shows polygons and a cut along them streaks, and neither moves in the body.
fn muscle(p: vec3f, d: vec3f, tone: f32, footprint: f32) -> Look {
    var color = mix(vec3f(0.2, 0.012, 0.012), vec3f(0.36, 0.038, 0.032), tone);
    relief = 0.0;
    // a bundle wanders a little along its length, or the streaks would be ruled lines
    let wander = vec2f(noise3(p * 70.0), noise3(p * 70.0 + vec3f(31.4, 7.7, 12.1))) - 0.5;
    let uv = p * across(d) + wander * 0.0016;
    let run = dot(p, d);
    // the coarse grain of a joint of meat: ropes of bundles 7 mm across, each its own shade, which is what's left to see of
    // it from across a room
    let rope_seen = shows(1.0 / 140.0, footprint);
    if rope_seen > 0.0 {
        let bend = vec2f(noise3(vec3f(uv * 260.0, run * 14.0)), noise3(vec3f(uv * 260.0, run * 14.0) + vec3f(13.1, 4.7, 22.3))) - 0.5;
        let rope = cells2((uv + bend * 0.004) * 140.0);
        let round = smoothstep(0.0, 0.55, rope.y - rope.x);
        color *= mix(1.0, (0.72 + 0.56 * rope.z) * (0.75 + 0.3 * round), rope_seen);
        relief = 0.0011 * round * rope_seen;
    }
    let near = shows(1.0 / 520.0, footprint);
    if near > 0.0 {
        // its edges are soft and bent, never the straight sides of the cells they're drawn from
        let bend = vec2f(noise3(vec3f(uv * 900.0, run * 40.0)), noise3(vec3f(uv * 900.0, run * 40.0) + vec3f(13.1, 4.7, 22.3))) - 0.5;
        let bundle = cells2((uv + bend * 0.001) * 520.0);
        // the fibres are far too fine to see singly: a grain that's dots across them and hairs along, which goes
        // before the bundles do
        let fibres = mix(0.5, noise3(vec3f(uv * 2600.0, run * 60.0)), shows(1.0 / 2600.0, footprint));
        // the pale sleeve round a bundle only just shows, and not all the way round: where it doesn't, two read as one
        let shown = smoothstep(0.45, 0.7, noise3(vec3f(uv * 240.0, run * 20.0)));
        let sleeve = border(bundle.y - bundle.x, 0.07, 1.0 / 520.0, footprint) * shown;
        var cut = color * (0.86 + 0.28 * bundle.z) * (0.8 + 0.4 * fibres);
        cut = mix(cut, vec3f(0.5, 0.2, 0.18), sleeve * 0.25);
        color = mix(color, cut, near);
        relief += (0.00035 * smoothstep(0.0, 0.5, bundle.y - bundle.x) + 0.00008 * fibres) * near;
    }
    return Look(color, 0.3, 1.0, 0.5);
}

// Tendon, and the sheets of fascia made of the same stuff: pearly white, its fibres all one way.
fn tendon(p: vec3f, d: vec3f, footprint: f32) -> Look {
    relief = 0.0;
    let fibres = mix(0.5, noise3(vec3f(p * across(d) * 1500.0, dot(p, d) * 35.0)), shows(1.0 / 1500.0, footprint));
    return Look(vec3f(0.9, 0.87, 0.79) * (0.86 + 0.18 * fibres), 0.22, 0.4, 0.05);
}

// Compact bone: dense ivory under a thin pink periosteum, pricked with the blood of its canals. A prick is the top of a
// bump of noise, about half a cell of it across.
fn compact(p: vec3f, inside: f32, grain: f32, footprint: f32) -> Look {
    let pricks = smoothstep(0.8, 0.92, noise3(p * 2800.0)) * shows(0.5 / 2800.0, footprint);
    var color = mix(vec3f(0.8, 0.66, 0.46), vec3f(0.88, 0.8, 0.64), noise3(p * 130.0)) * (0.92 + 0.1 * grain);
    color = mix(color, vec3f(0.55, 0.12, 0.09), pricks * 0.5);
    color = mix(vec3f(0.8, 0.58, 0.54), color, smoothstep(0.0001, 0.0004, inside));
    relief = 0.00012 * grain;
    return Look(color, 0.42, 0.25, 0.2);
}

// Spongy bone: a honeycomb of ivory struts about a millimetre apart, full of red marrow.
fn spongy(p: vec3f, footprint: f32) -> Look {
    let near = shows(0.0008, footprint);
    // darker where more marrow has run out of it
    var color = mix(vec3f(0.34, 0.1, 0.075), vec3f(0.52, 0.22, 0.16), noise3(p * 170.0));
    relief = 0.0;
    if near > 0.0 {
        let c = cells(p * 1250.0 + (noise3(p * 1900.0) - 0.5) * 0.8);
        let strut = border(max(c.y - c.x - 0.05, 0.0), 0.2, 0.0008, footprint);
        let marrow = mix(vec3f(0.2, 0.02, 0.018), vec3f(0.4, 0.07, 0.045), c.z);
        color = mix(color, mix(marrow, vec3f(0.74, 0.55, 0.42), strut), near * 0.85);
        relief = 0.00025 * strut * near;
    }
    return Look(color, 0.4, 0.4, 0.8);
}

fn mix_look(a: Look, b: Look, t: f32) -> Look {
    return Look(mix(a.albedo, b.albedo, t), mix(a.roughness, b.roughness, t), mix(a.sss, b.sss, t), mix(a.bleeds, b.bleeds, t));
}

// What a tissue looks like cut through at `p`, a pixel there covering `footprint`. Where the point is in its part
// lets layered organs be painted from a single part: bone cortex over marrow, kidney cortex over medulla over sinus fat.
fn paint(tissue: u32, p: vec3f, w: Within, footprint: f32) -> Look {
    let grain = mix(0.5, noise3(p * 300.0), shows(1.0 / 300.0, footprint));
    relief = 0.0;
    switch tissue {
        case T_SKIN: {
            // a tenth of a millimetre of epidermis the colour of the skin, over dense pale dermis: pinker at the top,
            // where its loops of capillaries are, and bleeding from points wherever it's cut
            let dermis = mix(vec3f(0.74, 0.46, 0.42), vec3f(0.8, 0.6, 0.54), smoothstep(0.0002, 0.0011, w.inside));
            let points = smoothstep(0.8, 0.92, noise3(p * 2400.0)) * shows(0.5 / 2400.0, footprint);
            var color = mix(dermis * (0.94 + 0.08 * grain), vec3f(0.5, 0.07, 0.06), points * 0.6);
            color = mix(vec3f(0.62, 0.42, 0.34), color, smoothstep(0.0001, 0.00025, w.inside));
            // the blood the lip is wet with runs over its edge and down the first half millimetre of the cut, which is
            // all of it a lip seen edge-on shows: a sliver under a pixel wide, that the samples broke into pale dashes
            // against the lip. Further as a pixel covers more, so the sliver is the lip's colour wherever it's that thin.
            color = mix(vec3f(0.42, 0.03, 0.024), color, smoothstep(0.0002, 0.0005 + footprint, w.inside));
            return Look(color, 0.4, 0.6, 0.05);
        }
        case T_FAT: {
            return fat(p, grain, footprint);
        }
        case T_MUSCLE: {
            // separate muscles split by thin, wandering sheets of fascia, each running its own way: a cone's along its
            // axis, the rest a little off the body's
            let own = belly(p);
            var d = w.along;
            if w.radius == 0.0 {
                d = normalize(d + (vec3f(own.y, fract(own.y * 7.3), fract(own.y * 13.7)) - 0.5) * 0.6);
            }
            var look = muscle(p, d, own.y, footprint);
            // the sheet is a third of a millimetre in some places and two in others, with a little fat in the wider ones
            let sheet = noise3(p * 95.0);
            let fascia = border(own.x, 0.012 + 0.05 * sheet * sheet, 1.0 / BELLIES, footprint);
            look.albedo = mix(look.albedo, mix(vec3f(0.84, 0.74, 0.66), vec3f(0.8, 0.58, 0.3), sheet), fascia * 0.6);
            look.roughness = mix(0.3, 0.4, fascia);
            look.bleeds *= 1.0 - 0.6 * fascia;
            relief *= 1.0 - fascia;
            return look;
        }
        case T_TENDON: {
            return tendon(p, w.along, footprint);
        }
        case T_BONE: {
            // a long bone's shaft: compact cortex getting on for half its radius thick (estimate: a femur 27 mm across
            // has walls of 6) round yellow fatty marrow. Towards its ends the wall thins to a shell and the hollow
            // fills with spongy bone
            let wall = mix(0.0009, clamp(0.45 * w.radius, 0.002, 0.0065), smoothstep(0.01, 0.07, w.from_end)) * (0.9 + 0.2 * grain);
            let hollow = smoothstep(wall - footprint, wall + footprint, w.inside);
            var look: Look;
            if hollow > 0.0 {
                let fatty = smoothstep(0.03, 0.09, w.from_end);
                if fatty < 1.0 {
                    look = spongy(p, footprint);
                }
                if fatty > 0.0 {
                    // yellow marrow is fat, streaked with what blood there is in it
                    let streaks = smoothstep(0.5, 0.7, fbm3(p * 60.0));
                    let marrow = mix(vec3f(0.88, 0.7, 0.34), vec3f(0.5, 0.09, 0.06), streaks * 0.8) * (0.93 + 0.1 * grain);
                    look = mix_look(look, Look(marrow, 0.3, 0.6, 0.7), fatty);
                }
            }
            if hollow < 1.0 {
                look = mix_look(compact(p, w.inside, grain, footprint), look, hollow);
            }
            return look;
        }
        case T_SPONGY_BONE: {
            // a shell of cortex under a millimetre thick, and another wherever it walls something in: the skull's
            // inner table, the canal of the spine
            let open = smoothstep(0.0009 - footprint, 0.0009 + footprint, min(w.inside, w.lining));
            var look: Look;
            if open > 0.0 {
                look = spongy(p, footprint);
            }
            if open < 1.0 {
                look = mix_look(compact(p, w.inside, grain, footprint), look, open);
            }
            return look;
        }
        case T_CARTILAGE: {
            return Look(vec3f(0.8, 0.85, 0.89) * (0.96 + 0.04 * grain), 0.15, 0.6, 0.03);
        }
        case T_DISC: {
            // fibrous rings round a soft core
            if w.inside < 0.007 {
                let ring = mix(0.5, smoothstep(0.3, 0.7, abs(fract(w.inside * 900.0) - 0.5) * 2.0), shows(0.5 / 900.0, footprint));
                return Look(vec3f(0.86, 0.85, 0.8) * (0.88 + 0.1 * ring), 0.35, 0.5, 0.05);
            }
            return Look(vec3f(0.75, 0.78, 0.8), 0.15, 0.7, 0.05);
        }
        case T_TOOTH: {
            if w.inside < 0.0015 {
                return Look(vec3f(0.95, 0.94, 0.9), 0.1, 0.3, 0.0);
            }
            if w.inside < 0.004 {
                return Look(vec3f(0.92, 0.86, 0.7), 0.3, 0.3, 0.0);
            }
            return Look(vec3f(0.75, 0.35, 0.35), 0.3, 0.6, 0.8);
        }
        case T_NERVE: {
            // bundles of cream fibres, each in its sheath, running the nerve's way
            let c = cells2(p * across(w.along) * 900.0);
            let sheath = border(c.y - c.x, 0.12, 1.0 / 900.0, footprint);
            return Look(mix(vec3f(0.94, 0.9, 0.8), vec3f(0.82, 0.73, 0.63), sheath), 0.3, 0.6, 0.1);
        }
        case T_BRAIN: {
            // folds about a centimetre across with grooves between them reaching one or two in: grey matter 3 mm deep
            // lines the outside and both banks of every groove, over white, with the pia and its vessels a dark line
            // down the middle of each
            let warp = vec3f(noise3(p * 45.0), noise3(p * 45.0 + vec3f(5.2, 1.3, 2.8)), noise3(p * 45.0 + vec3f(1.7, 9.2, 3.4))) - 0.5;
            let reach = 0.02 * (0.5 + noise3(p * 30.0));
            // the grooves wind and fork: they're where either of two slow noises passes its middle, which changes by about
            // one in every 9 mm there
            let winds = min(abs(noise3(p * 85.0 + warp * 1.6) - 0.5), abs(noise3(p * 70.0 - warp * 2.0 + vec3f(9.1, 4.3, 7.7)) - 0.5));
            let groove = winds * 0.009 + max(w.inside - reach, 0.0);
            let surface = min(w.inside, groove);
            relief = 0.0016 * smoothstep(0.0, 0.0022, groove) * smoothstep(0.012, 0.002, w.inside);
            let grey = 1.0 - smoothstep(0.003 - footprint, 0.003 + footprint, surface);
            // and the grey lumps deep in the middle
            let deep = smoothstep(0.52, 0.6, noise3(p * 24.0)) * smoothstep(0.032, 0.04, w.inside);
            let points = smoothstep(0.86, 0.94, noise3(p * 1300.0)) * shows(0.5 / 1300.0, footprint);
            var color = mix(vec3f(0.86, 0.75, 0.66), vec3f(0.5, 0.1, 0.08), points * 0.5);
            color = mix(color, vec3f(0.66, 0.44, 0.4), max(grey, deep * 0.8));
            color = mix(color, vec3f(0.4, 0.08, 0.07), (1.0 - smoothstep(0.0001, 0.0004 + footprint, groove)) * 0.8);
            return Look(color * (0.95 + 0.06 * grain), 0.28, 0.7, 0.35);
        }
        case T_FLUID: {
            // clear, so what shows is the thin membranes round it, wet
            return Look(vec3f(0.34, 0.2, 0.19), 0.05, 0.4, 0.3);
        }
        case T_EYE: {
            if w.inside < 0.001 {
                return Look(vec3f(0.93, 0.92, 0.88), 0.2, 0.5, 0.1);
            }
            return Look(vec3f(0.26, 0.26, 0.24), 0.02, 0.3, 0.0);
        }
        case T_LENS: {
            return Look(vec3f(0.85, 0.8, 0.6), 0.05, 0.6, 0.0);
        }
        case T_HEART: {
            // thick dark muscle, its fibres wound round the chambers, under a thin pale lining; fat lies in patches on
            // the outside and along the grooves
            let d = normalize(cross(w.out, vec3f(0.3, 1.0, 0.2)) + vec3f(1e-4, 0.0, 0.0));
            let fibres = mix(0.5, noise3(vec3f(p * across(d) * 1100.0, dot(p, d) * 90.0)), shows(1.0 / 1100.0, footprint));
            var color = vec3f(0.3, 0.045, 0.045) * (0.78 + 0.4 * fibres);
            color = mix(vec3f(0.66, 0.42, 0.4), color, smoothstep(0.0003, 0.0009, w.lining));
            if w.inside < 0.003 && fbm3(p * 40.0) > 0.55 {
                color = vec3f(0.9, 0.78, 0.42);
            }
            return Look(color, 0.3, 0.9, 0.7);
        }
        case T_BLOOD: {
            return Look(vec3f(0.2, 0.008, 0.012), 0.08, 0.3, 1.0);
        }
        case T_ARTERIAL_BLOOD: {
            return Look(vec3f(0.42, 0.02, 0.02), 0.08, 0.4, 1.0);
        }
        case T_ARTERY: {
            // an elastic wall in layers, pale and thick enough to stand open
            let layers = sin(w.inside * 12000.0) * shows(PI / 12000.0, footprint);
            return Look(vec3f(0.88, 0.77, 0.66) * (0.94 + 0.05 * layers + 0.04 * grain), 0.3, 0.5, 0.1);
        }
        case T_VEIN: {
            return Look(vec3f(0.4, 0.19, 0.26), 0.3, 0.5, 0.3);
        }
        case T_LUNG: {
            // a fine pink-grey sponge flecked with soot, with the airways and vessels it's cut across standing in it:
            // an airway's a pale ring that stays open, a vessel's full of blood
            let pores = smoothstep(0.45, 0.75, noise3(p * 2200.0)) * shows(0.5 / 2200.0, footprint);
            let soot = smoothstep(0.8, 0.9, noise3(p * 650.0)) * shows(0.5 / 650.0, footprint);
            var color = mix(vec3f(0.76, 0.52, 0.52), vec3f(0.62, 0.48, 0.49), noise3(p * 55.0));
            color = mix(color, vec3f(0.42, 0.17, 0.19), pores * 0.75);
            color = mix(color, vec3f(0.1, 0.09, 0.09), soot * 0.8);
            let tube = bubbles(p * 90.0);
            let bore = 0.04 + 0.2 * tube.y * tube.y;
            let airway = fract(tube.y * 9.0) > 0.5;
            // each edge blended across the pixel it falls in, so a thin wall fades rather than breaking up
            let edge = 0.5 * footprint * 90.0;
            let wall = 1.0 - smoothstep(bore * 1.3 + 0.012 - edge, bore * 1.3 + 0.012 + edge, tube.x);
            let hollow = 1.0 - smoothstep(bore - edge, bore + edge, tube.x);
            color = mix(color, select(vec3f(0.7, 0.45, 0.45), vec3f(0.85, 0.8, 0.76), airway), wall);
            color = mix(color, select(vec3f(0.3, 0.035, 0.045), vec3f(0.05, 0.035, 0.035), airway), hollow);
            return Look(color, 0.5, 0.5, 0.8);
        }
        case T_AIRWAY: {
            // cartilage rings with soft mucosa between them and over their inner side: rings 0.55 of every 4.5 mm,
            // their edges blended across a pixel and the whole of them their average once they're too fine to draw
            let middle = abs(fract(dot(p, w.along) * 220.0 + 0.775) - 0.5);
            let edge = 0.5 * footprint * 220.0;
            let ring = mix(0.55, 1.0 - smoothstep(0.275 - edge, 0.275 + edge, middle), shows(0.45 / 220.0, footprint));
            let mucosa = 1.0 - smoothstep(0.0004, 0.0008, w.lining);
            return Look(mix(mix(vec3f(0.78, 0.46, 0.45), vec3f(0.84, 0.87, 0.9), ring), vec3f(0.8, 0.45, 0.44), mucosa), 0.3, 0.6, 0.3);
        }
        case T_AIR: {
            return Look(vec3f(0.015, 0.01, 0.01), 0.9, 0.0, 0.0);
        }
        case T_LIVER: {
            // red-brown, mottled by its lobules, each a millimetre or two and darker round the vein in its middle, and
            // holed by the veins it's cut across: the hepatic ones bare, the portal ones in a pale sheath
            let lobule = bubbles(p * 620.0);
            let middle = (1.0 - smoothstep(0.1, 0.5, lobule.x)) * shows(1.0 / 620.0, footprint);
            var color = mix(vec3f(0.31, 0.09, 0.05), vec3f(0.2, 0.04, 0.03), middle) * (0.85 + 0.3 * fbm3(p * 40.0));
            let vein = bubbles(p * 55.0);
            let bore = 0.02 + 0.16 * vein.y * vein.y;
            let edge = 0.5 * footprint * 55.0;
            let sheath = (1.0 - smoothstep(bore + 0.03 - edge, bore + 0.03 + edge, vein.x)) * step(0.55, vein.y);
            color = mix(color, vec3f(0.84, 0.76, 0.64), sheath);
            color = mix(color, vec3f(0.1, 0.012, 0.012), 1.0 - smoothstep(bore - edge, bore + edge, vein.x));
            return Look(color, 0.25, 0.6, 0.9);
        }
        case T_GALLBLADDER: {
            if w.inside < 0.002 {
                return Look(vec3f(0.6, 0.62, 0.48), 0.3, 0.5, 0.3);
            }
            return Look(vec3f(0.1, 0.22, 0.05), 0.05, 0.3, 0.0);
        }
        case T_STOMACH: {
            // a muscular wall 3 mm thick, a pale line under the lining, and the lining thrown into folds that stand
            // into the dark hollow
            if w.inside < 0.003 {
                return Look(vec3f(0.66, 0.42, 0.4) * (0.9 + 0.1 * grain), 0.35, 0.7, 0.5);
            }
            if w.inside < 0.0034 {
                return Look(vec3f(0.86, 0.72, 0.66), 0.3, 0.6, 0.3);
            }
            let folds = noise3(p * vec3f(140.0, 60.0, 140.0));
            if w.inside < 0.0045 + 0.007 * folds {
                return Look(vec3f(0.76, 0.34, 0.33) * (0.85 + 0.25 * grain), 0.2, 0.7, 0.6);
            }
            return Look(vec3f(0.13, 0.09, 0.06) * (0.6 + 0.8 * fbm3(p * 40.0)), 0.15, 0.3, 0.2);
        }
        case T_SPLEEN: {
            // dark purple pulp dotted with pale follicles half a millimetre across
            let pulp = bubbles(p * 600.0);
            let follicle = (1.0 - smoothstep(0.1, 0.17, pulp.x)) * step(0.4, pulp.y) * shows(0.0005, footprint);
            return Look(mix(vec3f(0.2, 0.028, 0.065) * (0.85 + 0.3 * noise3(p * 90.0)), vec3f(0.62, 0.5, 0.52), follicle * 0.6), 0.28, 0.6, 1.0);
        }
        case T_KIDNEY: {
            // a pale granular cortex 6 mm deep, then a ring of dark pyramids striped towards the hollow in the middle
            // with columns of cortex between them, then the fat and pale cups of the sinus
            let ray = normalize(w.out + vec3f(1e-5, 0.0, 0.0));
            let stripes = noise3(ray * 70.0);
            let cortex = vec3f(0.5, 0.2, 0.15) * (0.86 + 0.2 * grain) * (0.94 + 0.1 * stripes);
            if w.inside < 0.006 {
                return Look(cortex, 0.3, 0.6, 0.8);
            }
            if w.inside < 0.016 {
                let c = cells(ray * 2.2);
                let column = 1.0 - smoothstep(0.08, 0.2, c.y - c.x);
                let pyramid = mix(vec3f(0.27, 0.035, 0.05), vec3f(0.5, 0.2, 0.2), smoothstep(0.009, 0.016, w.inside)) * (0.75 + 0.5 * stripes);
                return Look(mix(pyramid, cortex, column), 0.3, 0.6, 0.8);
            }
            let cup = smoothstep(0.5, 0.58, noise3(p * 110.0));
            return Look(mix(vec3f(0.9, 0.76, 0.4), vec3f(0.87, 0.8, 0.74), cup), 0.3, 0.5, 0.3);
        }
        case T_PANCREAS: {
            let c = cells(p * 300.0);
            let septum = border(c.y - c.x, 0.1, 1.0 / 300.0, footprint);
            return Look(mix(vec3f(0.86, 0.66, 0.5), vec3f(0.76, 0.52, 0.4), septum) * (0.92 + 0.1 * mix(0.5, c.z, shows(1.0 / 300.0, footprint))), 0.35, 0.6, 0.5);
        }
        case T_GUT: {
            // loops of small bowel packed together and cut across at all angles: a wall 2 to 3 mm thick round a dark
            // hollow its lining's folds stand into, with the fat of the mesentery between
            let c = cells(p * 38.0);
            if c.x < 0.33 + 0.07 * noise3(p * 260.0) {
                return Look(select(vec3f(0.3, 0.26, 0.1), vec3f(0.05, 0.035, 0.03), c.z > 0.5), 0.15, 0.3, 0.3);
            }
            if c.x < 0.44 {
                return Look(vec3f(0.72, 0.3, 0.3) * (0.85 + 0.25 * grain), 0.25, 0.7, 0.6);
            }
            if c.x < 0.5 {
                return Look(vec3f(0.84, 0.58, 0.54), 0.3, 0.7, 0.5);
            }
            return fat(p, grain, footprint);
        }
        case T_COLON: {
            // a thin wall, paler outside, round what's in it
            if w.inside < 0.0025 {
                return Look(mix(vec3f(0.84, 0.6, 0.54), vec3f(0.66, 0.36, 0.34), smoothstep(0.001, 0.0018, w.inside)), 0.3, 0.6, 0.5);
            }
            return Look(vec3f(0.28, 0.17, 0.07) * (0.7 + 0.5 * fbm3(p * 40.0)), 0.4, 0.2, 0.2);
        }
        case T_BLADDER: {
            if w.inside < 0.004 {
                return Look(mix(vec3f(0.8, 0.6, 0.56), vec3f(0.86, 0.7, 0.66), smoothstep(0.003, 0.0035, w.inside)), 0.3, 0.6, 0.4);
            }
            return Look(vec3f(0.75, 0.68, 0.25), 0.02, 0.2, 0.0);
        }
        case T_THYROID: {
            // follicles a millimetre and a half across, their average (half a cell from the nearest) once they're too fine
            let c = bubbles(p * 700.0);
            return Look(vec3f(0.45, 0.12, 0.1) * (0.8 + 0.45 * mix(0.5, c.x, shows(1.0 / 700.0, footprint))), 0.3, 0.6, 0.9);
        }
        case T_TONGUE: {
            let fibers = noise3(p * vec3f(300.0, 300.0, 60.0)) * noise3(p * vec3f(60.0, 300.0, 300.0));
            return Look(vec3f(0.7, 0.28, 0.27) * (0.8 + 0.5 * fibers), 0.35, 0.8, 0.7);
        }
        case T_GLAND: {
            // the milk glands in their dense fibrous stroma, rubbery and white streaked with pink, with fat between the
            // strands that's more of it the further out from the middle
            let strands = cells(p * 140.0);
            let stroma = mix(vec3f(0.9, 0.83, 0.79), vec3f(0.84, 0.6, 0.58), strands.z * 0.6) * (0.92 + 0.1 * grain);
            let fatty = smoothstep(0.45, 0.75, noise3(p * 70.0) + 0.35 * length(w.out));
            return mix_look(Look(stroma, 0.35, 0.6, 0.3), fat(p, grain, footprint), fatty);
        }
        case T_ERECTILE: {
            // spaces full of blood in a web of pale trabeculae, like a sponge soaked dark, inside a tough white sheath a
            // millimetre thick
            if w.inside < 0.001 {
                return Look(vec3f(0.92, 0.89, 0.83), 0.35, 0.4, 0.1);
            }
            let spaces = bubbles(p * 900.0);
            let web = smoothstep(0.32, 0.42, spaces.x) * shows(0.0006, footprint);
            return Look(mix(vec3f(0.24, 0.02, 0.03), vec3f(0.58, 0.3, 0.3), web) * (0.85 + 0.2 * grain), 0.2, 0.7, 1.0);
        }
        case T_TESTIS: {
            // soft pale tan lobules of tubules, split by fine septa, in a white capsule
            if w.inside < 0.0011 {
                return Look(vec3f(0.93, 0.91, 0.86), 0.35, 0.4, 0.15);
            }
            let c = cells(p * 380.0);
            let septum = border(c.y - c.x, 0.08, 1.0 / 380.0, footprint);
            return Look(mix(vec3f(0.84, 0.62, 0.48), vec3f(0.92, 0.84, 0.76), septum) * (0.9 + 0.15 * mix(0.5, c.z, shows(1.0 / 380.0, footprint))), 0.3, 0.6, 0.4);
        }
        case T_UTERUS: {
            // a thick wall of smooth muscle in whorls, pale pink and dense, round a slit of red lining
            let r = length(w.out);
            if w.radius == 0.0 && r < 0.2 {
                return Look(vec3f(0.5, 0.1, 0.1) * (0.85 + 0.2 * grain), 0.25, 0.8, 0.9);
            }
            if w.radius > 0.0 && w.inside > w.radius - 0.002 {
                return Look(vec3f(0.62, 0.32, 0.3), 0.25, 0.7, 0.6);
            }
            let whorls = noise3(p * 160.0 + vec3f(noise3(p * 40.0)) * 2.0);
            return Look(mix(vec3f(0.74, 0.5, 0.45), vec3f(0.82, 0.62, 0.56), whorls) * (0.92 + 0.1 * grain), 0.3, 0.7, 0.6);
        }
        case T_OVARY: {
            // pale stroma dotted with follicles, small cysts of clear fluid
            let follicle = bubbles(p * 260.0);
            let cyst = (1.0 - smoothstep(0.12, 0.18, follicle.x)) * step(0.55, follicle.y) * shows(0.001, footprint);
            return Look(mix(vec3f(0.88, 0.8, 0.74) * (0.9 + 0.12 * grain), vec3f(0.55, 0.5, 0.42), cyst), mix(0.35, 0.05, cyst), 0.6, 0.3);
        }
        case T_ESOPHAGUS: {
            if w.inside < 0.004 {
                return Look(vec3f(0.6, 0.3, 0.28), 0.35, 0.8, 0.5);
            }
            return Look(vec3f(0.78, 0.56, 0.5), 0.25, 0.7, 0.4);
        }
        default: {
            return Look(vec3f(0.36, 0.045, 0.035), 0.3, 1.0, 0.5);
        }
    }
}

// Estimate: the deep fascia over a muscle is about 0.5 to 1 mm of white collagen.
const FASCIA: f32 = 0.0008;
// The thickest lining a part is painted with. A run of parts is looked into from this far off, so that a wall knows
// how near the hollow it surrounds is.
const LINING: f32 = 0.0015;

// A muscle `inside` m into it, under the white sheet that wraps it, which fades out once a pixel is wider than the
// sheet rather than glittering.
fn sheathed(muscle: Look, p: vec3f, along: vec3f, inside: f32, footprint: f32) -> Look {
    let sheet = (1.0 - smoothstep(FASCIA - footprint, FASCIA + footprint, inside)) * min(1.0, FASCIA / max(footprint, 1e-5));
    if sheet <= 0.0 {
        return muscle;
    }
    return mix_look(muscle, tendon(p, along, footprint), sheet);
}

// What a cut shows at `p` (anatomy space): the parts it's in, blended over a pixel's `footprint` at their edges, then
// skin, fat and muscle by depth wherever no part covers it.
fn anatomy(p: vec3f, footprint: f32) -> Look {
    var color = vec3f(0.0);
    var roughness = 0.0;
    var sss = 0.0;
    var bleeds = 0.0;
    var stands = 0.0;
    var cover = 0.0;
    // how far off the nearest of the parts passed over so far is
    var lining = 1.0;
    let count = arrayLength(&parts);
    var i = 0u;
    loop {
        if i >= count || cover > 0.99 {
            break;
        }
        let part = parts[i];
        i += 1u;
        if part.kind == BOUND {
            if distance(p, part.a.xyz) > part.a.w + footprint + LINING {
                i += part.tissue;
            }
            continue;
        }
        let d = part_distance(part, p);
        let alpha = 1.0 - smoothstep(-footprint, footprint, d);
        if alpha > 0.0 {
            let w = within(part, p, -d, lining);
            var look = paint(part.tissue, p, w, footprint);
            if part.tissue == T_MUSCLE {
                look = sheathed(look, p, w.along, -d, footprint);
            }
            let share = (1.0 - cover) * alpha;
            color += share * look.albedo;
            roughness += share * look.roughness;
            sss += share * look.sss;
            bleeds += share * look.bleeds;
            stands += share * relief;
            cover += share;
        }
        lining = min(lining, abs(d));
    }
    if cover < 0.99 {
        let under_skin = skin_depth(p);
        let depth = under_skin.x;
        let w = loose(p, depth);
        // fat is thicker in some places than others, and the skin over it thinner where it is: 1.9 mm on the limbs
        // and head, 2.5 on the trunk (estimates). The body's build adds its own fat where it carries it.
        let lean = fat_depth(p);
        let fat_to = max(lean + under_skin.y, 0.0) * (0.6 + 0.5 * noise3(p * 9.0) + 0.3 * noise3(p * 45.0));
        let skin_to = SKIN_DEPTH * mix(0.75, 1.0, smoothstep(0.4, 1.0, lean / FAT_DEPTH)) * (0.94 + 0.12 * noise3(p * 320.0));
        let in_skin = 1.0 - smoothstep(skin_to - footprint, skin_to + footprint, depth);
        let in_fat = 1.0 - smoothstep(fat_to - footprint, fat_to + footprint, depth);
        var under: Look;
        var under_stands = 0.0;
        if in_fat < 1.0 {
            under = sheathed(paint(T_MUSCLE, p, w, footprint), p, w.along, depth - fat_to, footprint);
            under_stands = relief;
        }
        if in_fat > 0.0 && in_skin < 1.0 {
            under = mix_look(under, paint(T_FAT, p, w, footprint), in_fat);
            under_stands = mix(under_stands, relief, in_fat);
        }
        if in_skin > 0.0 {
            under = mix_look(under, paint(T_SKIN, p, w, footprint), in_skin);
            under_stands *= 1.0 - in_skin;
        }
        let share = 1.0 - cover;
        stands += share * under_stands;
        color += share * under.albedo;
        roughness += share * under.roughness;
        sss += share * under.sss;
        bleeds += share * under.bleeds;
    }
    relief = stands;
    return Look(color, roughness, sss, bleeds);
}

// `tissue` seen through `film` mm of blood. Haemoglobin takes green and blue out within a tenth of a millimetre and red
// hardly at all, so through a thin film fat goes orange and bone scarlet with what they are still showing, and by half a
// millimetre there's nothing but the blood's own dark red (estimates, from its absorption near 560 and 650 nm).
fn under_blood(tissue: vec3f, film: f32) -> vec3f {
    return tissue * exp(-film * vec3f(3.4, 17.0, 19.0)) + vec3f(0.13, 0.004, 0.004) * (1.0 - exp(-film * 6.0));
}

fn spot(p: vec3f, at: vec3f, radius: f32) -> f32 {
    return clamp(1.0 - distance(p, at) / radius, 0.0, 1.0);
}

// How flushed skin at `p` is, in a person's standing frame (feet at the origin, facing +Z, the
// left to +X): blood shows through where the skin is thin or well supplied, the cheeks, nose and
// ears, the knees and elbows, the hands.
fn skin_flush(p: vec3f) -> f32 {
    let q = vec3f(abs(p.x), p.y, p.z);
    var flush = spot(q, vec3f(0.045, 1.6, 0.065), 0.035);
    flush = max(flush, spot(q, vec3f(0.0, 1.61, 0.105), 0.025));
    flush = max(flush, spot(q, vec3f(0.076, 1.635, -0.008), 0.03));
    flush = max(flush, 0.6 * spot(q, vec3f(0.09, 0.5, 0.045), 0.06));
    flush = max(flush, 0.6 * spot(q, vec3f(0.2, 1.15, -0.035), 0.05));
    flush = max(flush, 0.5 * smoothstep(0.92, 0.84, p.y) * smoothstep(0.165, 0.185, q.x));
    return flush;
}

// How far up the middle of the mouth is at `x`, and how much of a point near it is lip: the upper dips in the middle,
// the lower is fuller, and both thin out to the corners.
fn mouth_line(x: f32) -> f32 {
    return 1.5703 + 0.0006 * cos(x * 260.0) * smoothstep(0.02, 0.01, abs(x)) - 1.1 * x * x;
}

fn lips(p: vec3f) -> f32 {
    let x = p.x / 0.0245;
    let wide = max(1.0 - x * x, 0.0);
    let up = p.y - mouth_line(p.x);
    let edge = select(0.0088 * pow(wide, 0.7), 0.0078 * pow(wide, 0.8) - 0.0014 * exp(-p.x * p.x / 0.000018), up > 0.0);
    return smoothstep(0.0006, -0.0012, abs(up) - edge) * step(0.06, p.z) * step(abs(x), 1.0);
}

// How blood has run over the skin at `p`: broad tongues with finer wandering in them.
fn blood_runs(p: vec3f, footprint: f32) -> f32 {
    return 0.65 * fbm3(p * 55.0) + 0.35 * mix(0.5, noise3(p * 210.0), shows(1.0 / 210.0, footprint));
}

// How much of a pixel at `p` is under blood where `amount` (0 to 1) of it is about: it gathers and runs, so it has an
// edge, except where cloth has wicked it out.
fn blood_over(p: vec3f, footprint: f32, amount: f32, ragged: f32, soft: f32) -> f32 {
    return smoothstep(0.5 - soft, 0.5 + soft, amount + (blood_runs(p, footprint) - 0.5) * ragged);
}


// Something of whoever's eyes these are goes from sight between these far from them, m: nearer than the back of a gun's
// receiver when it's aimed.
const OWN_NEAR: vec2f = vec2f(0.12, 0.112);

@fragment
fn fs_main(in: VertexOut, @builtin(front_facing) front: bool) -> GBuffer {
    // the player's own head, to their own eyes. Left until the end: nothing after a discard can take a derivative
    // safely, and on Intel cards doing it first drew every triangle's edge on everyone's skin
    let own_head = (u32(in.anatomy.w) & 1u) == 1u && (in.detail_pos.y + 0.65 * in.detail_pos.z > 1.535);
    // nor what's theirs and all but against their eye: the stock of a gun, or an arm swung past
    let gap = distance(in.world_pos, globals.camera_pos.xyz);
    let too_near = fract(in.anatomy.w) > 0.25 && gap < mix(OWN_NEAR.x, OWN_NEAR.y, fract(52.9829189 * fract(dot(in.clip.xy, vec2f(0.06711056, 0.00583715)))));
    // whose blood it's drawn with, if anyone's
    let whose = u32(in.anatomy.w) >> 1u;
    let p = in.detail_pos;
    let base = fbm3(p * 4.0);
    // what a pixel of the window covers, which is what detail is drawn for: a scene drawn finer than the window is
    // filtered down to it (see `scene` in post.wgsl), and anything under two of its pixels across comes back as specks
    let footprint = length(fwidth(p)) * max(globals.screen.x * globals.output.z, 1.0);
    let fine = noise3(p * 40.0);

    var albedo = in.color;
    var roughness = in.rough_metal.x;
    var metallic = in.rough_metal.y;
    var ao = 1.0;
    var sss = 0.0;
    var height = 0.0;
    var coat = 0.0;
    // how deep skin's blood is, of `FILM_DEEP`, and how long it's lain: the edge is drawn once the derivative of the first
    // is to hand
    var skin_blood = 0.0;
    var skin_age = 0.0;
    // how much it shines by itself
    var glow = 0.0;
    // read whatever the surface is: a print's slopes can only be taken where every pixel comes
    let print_dx = dpdx(p.xy);
    let print_dy = dpdy(p.xy);

    switch in.surface {
        case PRINT: {
            // drawn finer than the window, it's read for the window's pixels like everything else
            let finer = max(globals.screen.x * globals.output.z, 1.0) * 0.7;
            let ink = textureSampleGrad(prints, print_samp, p.xy, i32(p.z + 0.5), print_dx * finer, print_dy * finer);
            albedo = mix(in.color, ink.rgb, ink.a);
            glow = metallic * max(ink.a, 0.5);
            metallic = 0.0;
        }
        case VINYL: {
            // specks of a few greys and browns pressed into cream, in tiles whose joints only just show, under a polish that's
            // been walked dull in patches
            let near = 1.0 - smoothstep(0.0012, 0.006, footprint);
            let specks = smoothstep(0.7, 0.78, noise3(p * 260.0)) - smoothstep(0.74, 0.82, noise3(p * 190.0 + vec3f(5.0, 1.0, 9.0)));
            let to_joint = 0.3 - 0.6 * abs(fract(p.xz / 0.6) - 0.5);
            let joint = border(min(to_joint.x, to_joint.y) / 0.6, 0.002, 0.6, footprint);
            let trodden = fbm3(vec3f(p.x * 0.35, 0.0, p.z * 0.9));
            albedo *= (1.0 + 0.09 * specks * near) * (0.95 + 0.1 * trodden) * (1.0 - 0.16 * joint);
            roughness = clamp(roughness + 0.1 * (trodden - 0.4) + 0.02 * (noise3(p * 7.0) - 0.5), 0.05, 0.6);
            height = noise3(vec3f(p.x, 0.0, p.z) * 5.0) * 0.00012;
        }
        case LAMP: {
            glow = 1.0;
        }
        case PAINT: {
            // colour with metal flakes in it under clear lacquer. A flake is about a millimeter, so it only shows
            // as a glint within a metre or so; further off a pixel covers dozens, and what's left is their average
            let flake_seen = 1.0 - smoothstep(0.0004, 0.002, footprint);
            let flake = noise3(p * 900.0);
            let sparkle = step(0.8, flake);
            albedo *= 1.0 + flake_seen * (0.2 * flake - 0.1);
            roughness = 0.4;
            metallic = 0.3 + 0.4 * mix(0.2, sparkle, flake_seen);
            coat = 1.0;
            // the faint ripple of sprayed lacquer, gone once it's finer than a pixel
            height = noise3(p * 45.0) * 0.00002 * (1.0 - smoothstep(0.002, 0.008, footprint));
        }
        case STONE: {
            // weathered: patchy in colour, grainy, with small shallow pits a centimeter or so across
            // pits and grain go while they are still a few pixels across, or they twinkle
            let near = 1.0 - smoothstep(0.003, 0.02, footprint);
            let ultra = 1.0 - smoothstep(0.0008, 0.004, footprint);
            let macro_p = macro_noise(p * 3.7);
            let p_rot = vec3f(p.x * 0.81 - p.z * 0.59, p.y * 1.13, p.x * 0.59 + p.z * 0.81);
            let patches = 0.55 * noise3(p * 11.0 + vec3f(3.7, 8.1, 1.3)) + 0.45 * noise3(p_rot * 13.7 + vec3f(11.3, 2.7, 9.1));
            // one cell in five has a pit, 5 to 9 mm across (the cell is 13 mm), round and dished
            let hole = bubbles(p * 75.0);
            let pits = (1.0 - smoothstep(0.0, 0.2 + 0.15 * hole.y, hole.x)) * step(0.8, hole.y) * near;
            let grain = mix(noise3(p * 320.0), noise3(p * 980.0) * noise3(p * 170.0 + vec3f(3.0, 7.0, 1.0)), ultra);
            // big soft blotches are what stone looks like at arm's length; across a car park they read as clouds
            let blotch = mix(1.0, 0.35, smoothstep(0.02, 0.2, footprint));
            albedo *= (1.0 - blotch * 0.28 + blotch * (0.36 * macro_p + 0.24 * patches)) * (1.0 - 0.22 * pits);
            albedo *= mix(1.0, 0.86 + 0.28 * grain, near);
            let fine_seen = 1.0 - smoothstep(0.006, 0.025, footprint);
            roughness = clamp(roughness + 0.1 * (fine - 0.5) * fine_seen, 0.0, 1.0);
            height = macro_p * 0.016 + patches * 0.004 - pits * 0.0016 + fine * 0.0015 * fine_seen + grain * 0.0006 * near;
            ao = 1.0 - 0.12 * pits;
        }
        case BRICK: {
            // fired clay: sandy to the touch, darker where the kiln caught it, flecked, with fine
            // creases where the clay folded into the mould
            let near = 1.0 - smoothstep(0.004, 0.025, footprint);
            let ultra = 1.0 - smoothstep(0.0008, 0.004, footprint);
            let p_rot = vec3f(p.x * 0.81 - p.z * 0.59, p.y * 1.13, p.x * 0.59 + p.z * 0.81);
            let kiln = 0.55 * fbm3(p * 9.0 + vec3f(1.3, 5.7, 2.9)) + 0.45 * fbm3(p_rot * 11.3 + vec3f(7.1, 3.3, 12.7));
            let sand = noise3(p * 480.0);
            let flecks = smoothstep(0.78, 0.84, noise3(p * 150.0)) * near;
            // the folds only turn up in patches: a contour of smooth noise runs on for ever, and over a whole face it
            // reads as a map
            let folded = smoothstep(0.62, 0.8, noise3(p * 6.0 + vec3f(2.0, 8.0, 5.0)));
            let worm = (1.0 - smoothstep(0.0, 0.04, abs(noise3(p * vec3f(28.0, 60.0, 28.0)) - 0.5))) * folded;
            let creases = max(worm, (1.0 - smoothstep(0.0, 0.035, abs(noise3(p * vec3f(640.0, 90.0, 640.0)) - 0.5))) * ultra) * near;
            albedo *= 0.66 + 0.62 * kiln;
            albedo *= mix(1.0, 0.8 + 0.4 * sand, near);
            albedo *= (1.0 - 0.5 * flecks) * (1.0 - 0.18 * creases);
            roughness = 0.95;
            height = kiln * 0.003 + sand * 0.0006 * near - creases * 0.0008;
            ao = 1.0 - 0.15 * creases;
        }
        case BROKEN: {
            // a fresh break: sandy all over, with bits of darker and paler grit in it and no shine.
            // The finest of it fades out before it would shimmer
            let near = 1.0 - smoothstep(0.0006, 0.003, footprint);
            let lumps = fbm3(p * 22.0);
            let grit = noise3(p * 260.0);
            let sand = noise3(p * 610.0);
            let dark = smoothstep(0.76, 0.82, noise3(p * 120.0));
            let pale = smoothstep(0.78, 0.84, noise3(p * 95.0 + vec3f(7.3, 1.9, 4.1)));
            albedo *= 0.68 + 0.6 * lumps;
            albedo *= mix(1.0, 0.72 + 0.36 * grit + 0.2 * sand, near);
            albedo = mix(albedo, albedo * 0.45, dark * 0.65);
            albedo = mix(albedo, albedo * 1.35 + vec3f(0.04), pale * 0.6);
            roughness = 1.0;
            height = lumps * 0.005 + (grit * 0.0012 + sand * 0.0006) * near;
            ao = 0.7 + 0.5 * lumps;
        }
        case WOOD: {
            let near = 1.0 - smoothstep(0.004, 0.03, footprint);
            let ln = normalize(in.local_normal + vec3f(1e-6));
            let horiz = smoothstep(0.55, 0.75, abs(ln.y));
            let warp_x = (fbm3(p * vec3f(2.5, 14.0, 14.0)) - 0.5) * 0.015;
            let warp_y = (fbm3(p * vec3f(14.0, 2.5, 14.0)) - 0.5) * 0.015;
            let qx = vec2f(p.y + 0.06 * p.x + 0.04, p.z + 0.03) + warp_x;
            let qy = vec2f(p.x + 0.05 * p.y + 0.04, p.z + 0.03) + warp_y;
            let ring_dist = mix(length(qy), length(qx), horiz) * 135.0;
            let ring_f = fract(ring_dist);
            // rings 7 mm apart and fibres 4 mm: once a pixel spans a good part of that they'd alias into
            // contour lines, so they give way to their average (a third of each ring is late wood)
            let ring_seen = 1.0 - smoothstep(0.0015, 0.006, footprint);
            let fibre_seen = 1.0 - smoothstep(0.0012, 0.004, footprint);
            let latewood = mix(0.3, smoothstep(0.55, 0.88, ring_f) * (1.0 - smoothstep(0.9, 1.0, ring_f)), ring_seen);
            let fibers = mix(0.5, noise3(p * mix(vec3f(220.0, 14.0, 220.0), vec3f(14.0, 220.0, 220.0), horiz)), fibre_seen);
            let pores = smoothstep(0.76, 0.92, noise3(p * mix(vec3f(360.0, 24.0, 360.0), vec3f(24.0, 360.0, 360.0), horiz))) * near;
            // long streaks of darker and paler grain, a couple of centimeters wide: what's left to see of the grain
            // from across a room, after the rings and fibres have averaged out
            // the narrow axis of each is a few pixels wide by the time the footprint reaches its period
            let wide_seen = 1.0 - smoothstep(0.01, 0.04, footprint);
            let narrow_seen = 1.0 - smoothstep(0.004, 0.014, footprint);
            let streak = mix(0.5, noise3(p * mix(vec3f(3.0, 45.0, 45.0), vec3f(45.0, 3.0, 45.0), horiz)), wide_seen) * 0.6 + mix(0.5, noise3(p * mix(vec3f(9.0, 120.0, 120.0), vec3f(120.0, 9.0, 120.0), horiz)), narrow_seen) * 0.4;
            let board_var = macro_noise(p * 2.5);
            let warm_dark = albedo * vec3f(0.58, 0.46, 0.36);
            let warm_light = albedo * (1.06 + 0.16 * fibers) * vec3f(1.04, 1.0, 0.94);
            albedo = mix(warm_light, warm_dark, latewood * 0.75) * (0.86 + 0.28 * board_var) * (0.8 + 0.4 * streak) * (1.0 - 0.25 * pores);
            roughness = clamp(roughness + 0.08 * latewood + 0.14 * pores + 0.06 * (fibers - 0.5), 0.35, 0.95);
            height = latewood * 0.00045 + fibers * 0.00022 * near - pores * 0.00035;
            ao = 1.0 - 0.12 * pores;
        }
        case GRASS: {
            // clumps a few decimeters across drifting from blue-green to straw, blades a couple of
            // centimeters apart close to, and the soil showing through where it's thin
            let near = 1.0 - smoothstep(0.01, 0.06, footprint);
            let mid = 1.0 - smoothstep(0.04, 0.2, footprint);
            let coarse_blades = 1.0 - smoothstep(0.006, 0.02, footprint);
            let fine_blades = 1.0 - smoothstep(0.002, 0.008, footprint);
            let p_rot1 = vec3f(p.x * 0.866 - p.z * 0.5, p.y, p.x * 0.5 + p.z * 0.866);
            let p_rot2 = vec3f(p.x * 0.6428 + p.z * 0.766, p.y, -p.x * 0.766 + p.z * 0.6428);
            let lush = fbm3(p * 0.18 + vec3f(2.1, 0.0, 5.7));
            let patch_m = fbm3(p_rot1 * 0.7 + vec3f(11.3, 1.7, 8.9));
            let dry = smoothstep(0.45, 0.82, 0.55 * lush + 0.45 * patch_m);
            let clump = noise3(p_rot2 * vec3f(4.5, 1.0, 4.5)) * 0.6 + noise3(p * vec3f(13.0, 1.0, 13.0) + vec3f(3.0, 0.0, 8.0)) * 0.4;
            let blades = mix(0.5, noise3(p_rot2 * vec3f(55.0, 18.0, 55.0)), coarse_blades) * 0.6 + mix(0.5, noise3(p * vec3f(140.0, 30.0, 140.0)), fine_blades) * 0.4;
            let clover = smoothstep(0.68, 0.84, noise3(p_rot1 * 18.0 + vec3f(4.2, 0.0, 9.1)));
            let drift = clamp(dry + (clump - 0.5) * 0.7, 0.0, 1.0);
            let meadow = mix(vec3f(0.7, 0.86, 0.7), vec3f(1.05, 0.98, 0.62), drift);
            albedo = mix(albedo * meadow, albedo * vec3f(0.8, 0.98, 0.72), clover * 0.35 * mid);
            // real turf is duller than the vertex colour: pulled a sixth of the way to grey, and lighter or darker in
            // patches a metre or so across, which are all that's left of it from far off
            albedo = mix(vec3f(dot(albedo, vec3f(0.3, 0.59, 0.11))), albedo, 0.85);
            albedo *= 0.72 * (0.8 + 0.4 * patch_m) * mix(1.0, 0.7 + 0.6 * clump, mid);
            albedo *= mix(1.0, 0.7 + 0.6 * blades, near);
            // thin turf lets the dark earth through
            albedo = mix(albedo, albedo * vec3f(0.55, 0.45, 0.35), 0.3 * smoothstep(0.78, 0.95, 1.0 - blades) * near);
            roughness = clamp(mix(0.78, 0.94, 0.5 * dry + 0.5 * (1.0 - blades)), 0.78, 0.94);
            height = patch_m * 0.004 + clump * 0.008 * mid;
            ao = 1.0 - 0.2 * (1.0 - blades) * near - 0.12 * (1.0 - clump) * mid;
        }
        case ASPHALT: {
            let near = 1.0 - smoothstep(0.006, 0.04, footprint);
            let wear = macro_noise(p * 0.45);
            let oil_patch = smoothstep(0.58, 0.84, macro_noise(p * 1.1 + vec3f(5.3, 0.0, 9.7)));
            let agg = cells(p * 160.0);
            let stone_mask = (1.0 - smoothstep(0.28, 0.48, agg.x)) * near;
            let chip_tone = agg.z;
            let grit = noise3(p * 520.0);
            albedo *= (0.78 + 0.38 * wear) * (1.0 - 0.18 * oil_patch);
            let chip_col = mix(albedo * 0.7, albedo * 1.55 + vec3f(0.025, 0.024, 0.022), smoothstep(0.35, 0.9, chip_tone));
            albedo = mix(albedo, chip_col, stone_mask * 0.75);
            albedo *= mix(1.0, 0.85 + 0.30 * grit, near);
            roughness = clamp(mix(0.86, 0.64, oil_patch * 0.7 + wear * 0.3) + 0.06 * (grit - 0.5) - 0.06 * stone_mask * step(0.7, chip_tone), 0.62, 0.88);
            height = wear * 0.002 + stone_mask * 0.0009 + grit * 0.0003 * near;
            ao = 1.0 - 0.18 * (1.0 - stone_mask) * near * smoothstep(0.3, 0.6, agg.x);
        }
        case FOLIAGE: {
            // a mass of leaves a couple of centimeters across, pushed about by noise so they aren't a net: each its
            // own shade, a little darker where they overlap
            let near = 1.0 - smoothstep(0.01, 0.08, footprint);
            let cluster = macro_noise(p * 2.4);
            let sub = noise3(p * 16.0 + vec3f(3.1, 7.4, 1.9));
            let push = vec3f(noise3(p * 23.0), noise3(p * 23.0 + vec3f(5.0, 1.0, 9.0)), noise3(p * 23.0 + vec3f(2.0, 7.0, 3.0))) - 0.5;
            let leaf = cells(p * 30.0 + push * 1.6);
            let edge = 1.0 - smoothstep(0.0, 0.25, leaf.y - leaf.x);
            let shade = 0.82 + 0.36 * leaf.z;
            albedo *= mix(vec3f(0.76, 0.82, 0.72), vec3f(1.18, 1.12, 0.82), cluster);
            albedo *= (0.88 + 0.24 * sub) * mix(1.0, shade * (1.0 - 0.14 * edge), near);
            roughness = clamp(mix(0.68, 0.86, 0.6 * sub + 0.4 * (1.0 - cluster)), 0.68, 0.86);
            height = cluster * 0.003 + (0.5 - leaf.x) * 0.0025 * near;
            ao = (0.82 + 0.18 * cluster) * (1.0 - 0.15 * edge * near);
        }
        case SLATE: {
            // slates about 30 cm wide in courses 20 cm apart (the gauge for a 40 cm slate with a 10 cm lap), each course
            // shifted half a slate; every slate its own tone, tipped a little, and lying on the one below so its tail
            // stands up a few millimeters. The panel's own x runs across the roof and z up it
            let row = floor(p.z / 0.2);
            let col = floor(p.x / 0.3 + 0.5 * row);
            let r = vec3f(hash3(vec3f(row, col, 3.0)), hash3(vec3f(row, col, 11.0)), hash3(vec3f(row, col, 19.0)));
            let u = fract(p.z / 0.2);
            let fx = fract(p.x / 0.3 + 0.5 * row);
            let lines_seen = 1.0 - smoothstep(0.04, 0.2, footprint);
            // dark in the lap just above each tail, a thin bright edge on it, and the joint between slates. Each is
            // widened to a pixel and dimmed to match, so a joint 4 mm wide doesn't turn into a dotted grid in the distance
            let lap = smoothstep(0.8, 1.0, u);
            let tail_w = max(0.03, footprint / 0.2);
            let joint_w = max(0.012, footprint / 0.3);
            let tail = (1.0 - smoothstep(0.0, tail_w, u)) * (0.03 / tail_w);
            let joint = (1.0 - smoothstep(0.0, joint_w, min(fx, 1.0 - fx))) * (0.012 / joint_w);
            let grain = mix(0.5, noise3(p * vec3f(260.0, 260.0, 40.0)), 1.0 - smoothstep(0.002, 0.008, footprint));
            let own = (0.78 + 0.44 * r.x) * mix(vec3f(0.97, 1.0, 1.04), vec3f(1.04, 1.0, 0.95), r.y);
            // a pixel that covers several of them sees none of their own tones
            albedo *= mix(vec3f(1.0), own, shows(0.2, footprint)) * (0.92 + 0.16 * grain);
            albedo *= 1.0 - lines_seen * (0.45 * lap + 0.35 * joint);
            albedo += lines_seen * tail * 0.04;
            roughness = clamp(0.5 + 0.25 * r.z + 0.1 * (grain - 0.5), 0.35, 0.8);
            // the tails and joints step by a few millimeters, which as a bump is a one-pixel line at any distance: gone
            // as soon as a pixel is wider than the step
            let relief_seen = 1.0 - smoothstep(0.005, 0.03, footprint);
            height = (u * 0.012 * (0.6 + 0.8 * r.y) + (fx - 0.5) * 0.008 * (r.z - 0.5) * 2.0) * lines_seen * relief_seen;
            ao = 1.0 - 0.25 * lines_seen * lap;
        }
        case BRICKWORK: {
            // a whole wall of stretcher-bond brick: courses 75 mm high, bricks 215 mm long in 10 mm joints, each course
            // shifted half a brick. Each brick is red, orange or burnt, as the kiln left it. Seen from far off the
            // joints and the single bricks average out and what's left is the patchiness of the batches, and closer than
            // that the runs of a few dark or bright ones together
            let across = select(p.x, p.z, abs(in.local_normal.x) > abs(in.local_normal.z));
            let lines = shows(0.075, footprint);
            let row = floor(p.y / 0.075);
            let u = across / 0.225 + 0.5 * row;
            let unit = vec3f(row, floor(u), 1.0);
            let r = vec3f(hash3(unit), hash3(unit + vec3f(0.0, 0.0, 7.0)), hash3(unit + vec3f(0.0, 0.0, 13.0)));
            var tone = vec3f(1.0, 0.95, 0.92);
            tone = select(tone, vec3f(1.5, 1.9, 1.3), r.x > 0.55);
            tone = select(tone, vec3f(0.6, 0.9, 1.5), r.x > 0.88);
            let batch = 0.8 + 0.4 * macro_noise(p * vec3f(0.9, 0.9, 0.9));
            let to_edge = min(vec2f(fract(u), fract(p.y / 0.075)), 1.0 - vec2f(fract(u), fract(p.y / 0.075))) * vec2f(0.225, 0.075);
            let gap = min(to_edge.x, to_edge.y);
            let blur = max(0.5 * footprint, 0.0006);
            let mortar = 1.0 - smoothstep(0.005 - blur, 0.005 + blur, gap);
            let brick = albedo * tone * (0.68 + 0.64 * r.y) * (1.0 - 0.1 * (noise3(p * 90.0) - 0.5));
            let runs = mix(1.0, 0.55 + 0.9 * noise3(vec3f(across * 4.4, p.y * 13.3, 3.0)), shows(0.17, footprint)) * mix(1.0, 0.82 + 0.36 * noise3(vec3f(across * 1.7, p.y * 4.0, 5.0)), shows(0.5, footprint));
            let joint = vec3f(0.24, 0.215, 0.185);
            let average = mix(albedo * vec3f(1.08, 0.97, 0.9), joint, 0.14) * runs;
            albedo = mix(average, mix(brick, joint, mortar), lines) * batch;
            roughness = 0.93;
            height = (1.0 - mortar) * 0.0016 * lines + fine * 0.0004 * lines;
            ao = 1.0 - 0.3 * mortar * lines;
        }
        case ASHLAR: {
            // stone slips in level courses 150 mm high, 0.35 to 0.6 m long with one in six twice that, each its own shade from
            // buff to a pinkish grey with the odd orange one, in thin brown joints
            let across = select(p.x, p.z, abs(in.local_normal.x) > abs(in.local_normal.z));
            let lines = shows(0.15, footprint);
            let course = floor(p.y / 0.15);
            let up = p.y - course * 0.15;
            let along = across + hash3(vec3f(course, 9.0, 1.0)) * 0.95;
            let cell = floor(along / 0.95);
            let cut = hash3(vec3f(course, cell, 3.0));
            let split = select(0.35 + 0.3 * cut, 0.95, cut > 0.84);
            let local = along - cell * 0.95;
            let second = local > split;
            let slip = vec3f(course, cell, select(0.0, 1.0, second));
            let r = vec3f(hash3(slip), hash3(slip + vec3f(0.0, 0.0, 5.0)), hash3(slip + vec3f(0.0, 0.0, 11.0)));
            var tone = vec3f(0.88 + 0.22 * r.x);
            tone = mix(tone, tone * vec3f(0.98, 0.93, 1.0), smoothstep(0.55, 0.8, r.z));
            tone = mix(tone, tone * vec3f(1.0, 0.84, 0.62), smoothstep(0.93, 0.98, r.y));
            let gap = min(min(select(local, local - split, second), select(split, 0.95, second) - local), min(up, 0.15 - up));
            let blur = max(0.5 * footprint, 0.0006);
            let joint = 1.0 - smoothstep(0.003 - blur, 0.003 + blur, gap);
            let sand = noise3(p * 260.0);
            let stone = albedo * tone * (0.9 + 0.2 * sand * shows(0.004, footprint) + 0.1 * macro_noise(p * 2.2));
            albedo = mix(albedo * 0.97, mix(stone, albedo * vec3f(0.5, 0.42, 0.36), joint), lines) * (0.9 + 0.2 * macro_noise(p * 0.6));
            roughness = 0.88;
            height = (1.0 - joint) * (0.002 + 0.002 * r.y) * lines + sand * 0.0006 * shows(0.004, footprint);
            ao = 1.0 - 0.4 * joint * lines;
        }
        case SETTS: {
            // block paving, 200 by 100 mm blocks in stretcher bond laid across the way it runs, in buff, pink and
            // grey, with sand-filled joints. It lies flat, so x and z are the plane
            let lines = shows(0.1, footprint);
            let row = floor(p.z / 0.1);
            let u = p.x / 0.2 + 0.5 * row;
            let unit = vec3f(row, floor(u), 2.0);
            let r = vec3f(hash3(unit), hash3(unit + vec3f(0.0, 0.0, 7.0)), hash3(unit + vec3f(0.0, 0.0, 13.0)));
            var tone = vec3f(1.0);
            tone = select(tone, vec3f(1.07, 0.91, 0.86), r.x > 0.4);
            tone = select(tone, vec3f(0.85, 0.86, 0.88), r.x > 0.75);
            let to_edge = min(vec2f(fract(u), fract(p.z / 0.1)), 1.0 - vec2f(fract(u), fract(p.z / 0.1))) * vec2f(0.2, 0.1);
            let gap = min(to_edge.x, to_edge.y);
            let blur = max(0.5 * footprint, 0.0005);
            let joint = 1.0 - smoothstep(0.003 - blur, 0.003 + blur, gap);
            let block = albedo * tone * (0.88 + 0.24 * r.y) * (0.92 + 0.16 * noise3(p * 120.0));
            let average = albedo * vec3f(1.0, 0.94, 0.92) * 0.93;
            // sand and dirt in the joints underfoot, and mortar where it's laid as a wall
            let between = select(vec3f(0.4, 0.38, 0.34), albedo * 0.5, abs(in.local_normal.y) > 0.5);
            albedo = mix(average, mix(block, between, joint), lines) * (0.85 + 0.3 * macro_noise(p * 0.5));
            roughness = 0.9;
            height = (1.0 - joint) * 0.0012 * lines;
            ao = 1.0 - 0.3 * joint * lines;
        }
        case CLADDING: {
            // grey metal rainscreen: panels 1.2 m wide and 0.6 high with shadow joints and a satin finish. A shutter
            // (marked by metallic 1 in the vertex, which this doesn't keep) is slats 75 mm apart instead
            let across = select(p.x, p.z, abs(in.local_normal.x) > abs(in.local_normal.z));
            let slatted = metallic > 0.9;
            let pitch = select(0.6, 0.075, slatted);
            let lines = shows(pitch, footprint);
            let row = floor(p.y / pitch);
            let col = floor(across / 1.2 + 0.5 * row * select(1.0, 0.0, slatted));
            let r = hash3(vec3f(row, col, 8.0));
            let to_edge = min(vec2f(fract(across / 1.2 + 0.5 * row * select(1.0, 0.0, slatted)), fract(p.y / pitch)), 1.0 - vec2f(fract(across / 1.2 + 0.5 * row * select(1.0, 0.0, slatted)), fract(p.y / pitch))) * vec2f(1.2, pitch);
            let blur = max(0.5 * footprint, 0.0004);
            let joint = select(1.0 - smoothstep(0.002 - blur, 0.002 + blur, to_edge.y), (1.0 - smoothstep(0.002 - blur, 0.002 + blur, to_edge.y)) * 0.8 + (1.0 - smoothstep(0.003 - blur, 0.003 + blur, min(to_edge.x, to_edge.y))) * 0.2, !slatted);
            albedo = mix(albedo * 0.85, albedo * (0.94 + 0.12 * r) * (1.0 - 0.7 * joint), lines);
            roughness = select(0.42, 0.55, slatted);
            metallic = select(0.55, 0.35, slatted);
            height = -joint * 0.003 * lines;
            ao = 1.0 - 0.5 * joint * lines;
        }
        case HAIR: {
            // short hair: each strand a flat blade, so what gives it away as hair is the dark between strands, a
            // little lighter towards the tips, and a soft sheen instead of a sharp one
            let strand = noise3(p * 700.0);
            albedo *= 0.8 + 0.4 * strand;
            roughness = 0.55;
            sss = 0.3;
            ao = 0.8;
        }
        case METAL: {
            let near = 1.0 - smoothstep(0.00015, 0.001, footprint);
            let line = 1.0 - smoothstep(0.0, 0.018, abs(noise3(p * vec3f(90.0, 3.0, 3.0)) - 0.5));
            let dots = smoothstep(0.38, 0.68, noise3(p * vec3f(260.0, 18.0, 18.0) + vec3f(2.0, 3.0, 5.0)));
            let scratch = line * mix(1.0, dots, near);
            roughness = clamp(roughness * (0.7 + 0.6 * base) - scratch * 0.15, 0.05, 1.0);
            albedo *= 0.9 + 0.2 * base;
            height = scratch * 0.0004;
        }
        case FLESH: {
            if SHOWS_INSIDES && in.anatomy.x > 0.5 {
                let inside = anatomy(p * in.anatomy.y, footprint * in.anatomy.y);
                let stands = relief;
                // how open the wound is there, from the vertex (Wall::open), is what lighting.wgsl lights it by
                ao = roughness;
                // how it was opened, from the vertex: 0 for a clean edge, 1 for torn and burst flesh; and how long ago, s
                let torn = in.color.r;
                let age = max(globals.params.y - in.color.g, 0.0);
                // Blood wells up over all of it, but thinly, so what's under still shows: most on what's full of it
                // (muscle, marrow), and in patches and runs a few millimetres to a couple of centimetres across. It
                // stands thick and dark only where it can lie: shut in by the cavity, and facing up (a narrow cut's
                // sides are not its floor). The first second a clean cut is still pale.
                let bottom = (1.0 - smoothstep(0.05, 0.5, roughness)) * smoothstep(0.2, 0.8, normalize(in.normal).y);
                let runs = 0.6 * noise3(p * 75.0 + 3.7) + 0.4 * mix(0.5, noise3(p * 260.0), shows(1.0 / 260.0, footprint));
                let welled = mix(0.35, 1.0, smoothstep(0.0, 1.5, age + torn * 1.5));
                var film = 0.015 + 0.035 * inside.bleeds + 0.03 * torn;
                film += (0.1 + 0.16 * inside.bleeds + 0.12 * torn) * smoothstep(0.42, 0.72, runs + 0.12 * inside.bleeds + 0.1 * torn);
                // it runs off what stands out and lies in the hollows between
                film *= 1.35 - 0.7 * smoothstep(0.0, 0.001, stands);
                // and clots on torn flesh within seconds, in dark lumps
                let clots = smoothstep(0.6, 0.72, noise3(p * 140.0 + 11.3)) * smoothstep(0.35, 0.65, noise3(p * 38.0)) * torn;
                // it beads and runs off fat and bone, which show through what's left on them
                film *= mix(0.3, 1.0, smoothstep(0.15, 0.65, inside.bleeds));
                film = film * welled + 0.8 * bottom * smoothstep(0.3, 0.6, runs + 0.3 * bottom) + 0.5 * clots;
                film *= smoothstep(0.0, 0.1, metallic);
                albedo = under_blood(inside.albedo, film);
                let covered = 1.0 - exp(-film * 9.0);
                // the far side of a narrow cut is all a wet wall sees, not the sky, so it mirrors less than an open one
                let shut = smoothstep(0.0, 0.6, roughness);
                roughness = mix(inside.roughness, mix(0.4, 0.14, shut), covered);
                // from further off a pixel takes in slopes facing every way, which spreads the shine; kept sharp it sparkled
                roughness = max(roughness, 0.45 * smoothstep(0.0006, 0.004, footprint));
                // blood sets to a dark jelly in ten minutes or so and by an hour it and the flesh under it have dried from
                // the outside in, dull and nearly black (times by eye)
                let clotted = smoothstep(120.0, 900.0, age) * smoothstep(0.0, 0.1, metallic);
                let dried = smoothstep(900.0, 5400.0, age) * smoothstep(0.0, 0.1, metallic);
                albedo = mix(albedo, albedo * vec3f(0.42, 0.3, 0.3) + vec3f(0.012, 0.004, 0.003), max(clotted * 0.6 * covered, dried));
                roughness = mix(roughness, 0.55, dried * (1.0 - 0.6 * runs));
                // fresh-cut flesh is wet all over, with serum where not with blood: a clear film that catches the light
                // whatever is under it (estimate of how strongly)
                // a wound's walls know how open they are (vertex by vertex), so the screen's occlusion would count the
                // cavity twice: they're marked by a coat below zero, which lighting.wgsl reads
                coat = -(0.01 + (0.35 + 0.45 * covered) * shut * (1.0 - 0.8 * dried));
                metallic = 0.0;
                sss = mix(inside.sss, 0.7, 0.6 * covered);
                height = stands * (1.0 - 0.6 * smoothstep(0.1, 0.4, film)) + fine * 0.0006;
            } else {
                // a lump that's come off someone: its vertices say what it's made of, and how bloody it is
                let grain = mix(0.5, noise3(p * 320.0), shows(1.0 / 320.0, footprint));
                let runs = 0.6 * noise3(p * 110.0 + 5.1) + 0.4 * grain;
                let film = metallic * (0.07 + 0.35 * smoothstep(0.35, 0.75, runs));
                albedo = under_blood(albedo * (0.75 + 0.3 * base + 0.25 * grain), film);
                let covered = 1.0 - exp(-film * 9.0);
                roughness = mix(roughness, 0.16, covered);
                coat = 0.35 + 0.4 * covered;
                metallic = 0.0;
                sss = 0.7;
                height = (grain * 0.0006 + noise3(p * 130.0) * 0.0012) * (1.0 - 0.5 * covered);
            }
        }
        case SKIN: {
            let dry = max(roughness - 0.5, 0.0);
            let pallor = in.skin.x;
            let cyanosis = in.skin.y;
            roughness = 0.5;
            // soft patches of melanin and of blood under the skin, more flush where it's thin or
            // well supplied, a little oil on the face, pores and fine creases
            // close to, the fine net of lines skin has, a millimeter or so between them, and pores, widest on the nose and
            // beside it: a line narrower than a pixel is drawn a pixel wide and as much fainter, so it doesn't break into
            // dots, and a pore goes before it's down to a couple of pixels. They're colour, not relief: the light that
            // comes back out of skin has spread a millimetre or more under it (`BLEED` in lighting.wgsl), which evens out
            // the shading of anything finer, and as bumps they stood out like tiles
            let face = smoothstep(1.53, 1.56, p.y) * smoothstep(0.03, 0.06, p.z);
            // The lines run on and cross, marking the skin out in little rhombs and triangles: sets of them, each where
            // the skin cuts planes 1.1 mm apart, wandering half a millimetre over a centimetre and a little closer or wider
            // every few, and broken into runs of a few millimetres. The borders of cells meet three ways, and drew a
            // crackle. A set whose planes the skin lies nearly along would draw blots, and goes.
            let towards = normalize(in.local_normal);
            var creases = 0.0;
            for (var i = 0; i < 4; i++) {
                let way = CREASE_WAYS[i];
                let across = sqrt(max(1.0 - dot(towards, way) * dot(towards, way), 0.0));
                // each set wanders and breaks off by noise of its own
                let offset = vec3f(f32(i) * 7.3, f32(i) * 3.1, f32(i) * 11.7);
                let phase = dot(p, way) * 900.0 + 0.8 * noise3(p * 100.0 + offset) + 0.3 * noise3(p * 330.0 - offset);
                let gap = 2.0 * abs(fract(phase + 0.5) - 0.5);
                let present = smoothstep(0.35, 0.65, noise3(p * 280.0 + offset * 2.0)) * smoothstep(0.35, 0.6, across);
                creases = max(creases, border(gap, 0.12, 1.0 / 900.0 / max(across, 0.35), footprint) * present);
            }
            let wide = 0.16 + 0.2 * face * smoothstep(0.045, 0.02, abs(p.x)) * smoothstep(1.575, 1.6, p.y);
            let pores = smoothstep(wide, wide * 0.4, cells(p * 900.0).x) * shows(1.4 * wide / 900.0, footprint);
            // and it's never quite even, a tenth of a millimeter or so over a few
            let uneven = (noise3(p * 260.0) - 0.5) * shows(1.0 / 260.0, footprint) + 0.6 * (noise3(p * 610.0) - 0.5) * shows(1.0 / 610.0, footprint);
            let melanin = fbm(p * 9.0 + vec3f(3.1, 0.0, 7.7));
            let mottle = fbm(p * 28.0 + vec3f(11.0, 2.0, 5.0));
            let flush = clamp(skin_flush(p) * (1.0 - 0.85 * pallor) + (mottle - 0.5) * 0.35, 0.0, 1.0);
            albedo *= 0.9 + 0.2 * melanin;
            albedo = mix(albedo, albedo * vec3f(1.03, 0.78, 0.76), flush * 0.45);
            albedo = mix(albedo, albedo * vec3f(0.78, 0.8, 0.76), pallor * 0.65);
            let lip = lips(p);
            // where the lips meet, a line a pixel wide and as much fainter where it's narrower
            let meet = max(0.0011, footprint);
            let mouth = (1.0 - smoothstep(0.0002 * meet / 0.0011, meet, abs(p.y - mouth_line(p.x)))) * 0.0011 / meet;
            let wrinkles = noise3(p * vec3f(1400.0, 120.0, 200.0));
            let wrinkled = shows(1.0 / 1400.0, footprint);
            albedo = mix(albedo, albedo * vec3f(0.92, 0.74, 0.72) * (0.92 + 0.16 * mix(0.5, wrinkles, wrinkled)), lip);
            albedo = mix(albedo, albedo * vec3f(0.52, 0.7, 1.12), cyanosis * lip * 0.9);
            // little light gets in where the lips meet or up the nostrils
            let nostril = spot(vec3f(abs(p.x), p.y, p.z), vec3f(0.0062, 1.5985, 0.0995), 0.0042);
            let shut = max(mouth * step(0.06, p.z) * smoothstep(0.026, 0.021, abs(p.x)), smoothstep(0.25, 0.7, nostril));
            albedo = mix(albedo, albedo * vec3f(0.22, 0.16, 0.15), shut);
            // thin and bluish round the eyes
            let socket = spot(vec3f(abs(p.x), p.y, p.z), vec3f(0.028, 1.634, 0.076), 0.02);
            albedo *= mix(vec3f(1.0), vec3f(0.86, 0.8, 0.86), 0.7 * socket);
            // nails, on the backs of the fingertips
            if abs(p.x) > 0.17 && p.y < 0.79 {
                let q = vec3f(abs(p.x), p.y, p.z);
                var nail = 0.0;
                let at = array<vec4f, 5>(vec4f(0.2065, 0.7175, 0.039, 1.0), vec4f(0.2068, 0.7075, 0.0132, 1.0), vec4f(0.2065, 0.7165, -0.0132, 1.0), vec4f(0.2058, 0.7375, -0.0388, 0.85), vec4f(0.1915, 0.7755, 0.0615, 1.15));
                for (var i = 0; i < 5; i++) {
                    let d = (q - at[i].xyz) / (vec3f(0.0035, 0.0068, 0.0052) * at[i].w);
                    nail = max(nail, smoothstep(1.0, 0.85, length(d)));
                }
                albedo = mix(albedo, albedo * vec3f(1.06, 0.93, 0.92) + 0.06, nail);
                albedo = mix(albedo, albedo * vec3f(0.52, 0.72, 1.1), cyanosis * nail * 0.9);
                roughness = mix(roughness, 0.22, nail);
            }
            // eyebrows, and a man's shaved jaw
            let brow = vec2f(abs(p.x) - 0.032, p.y - 1.6635 + 2.2 * pow(abs(p.x) - 0.03, 2.0) * 5.0);
            // the hairs lean out along it, and it thins to the outside. Too fine to draw, they're seen as what they lie in:
            // clumps of a few together, under two millimetres across and five along the way they lean, which is the
            // grain a brow has at a portrait's 2 px/mm, where without them it was a soft band. Too fine for those as well,
            // they're what a pixel would see: the noise's average, with the line between hair and skin as soft as the
            // noise was spread (about 0.3 either side of its middle), so the brow keeps its feathered edge and as much
            // dark as its hairs had
            let hairs_seen = shows(1.0 / 1500.0, footprint);
            let clumps_seen = shows(1.0 / 600.0, footprint);
            let clumps = mix(0.5, noise3(vec3f((abs(p.x) - 0.9 * p.y) * 600.0, (abs(p.x) + p.y) * 200.0, 3.0)), 0.7 * clumps_seen);
            let hairs = mix(clumps, noise3(vec3f((abs(p.x) - 0.9 * p.y) * 1500.0, (abs(p.x) + p.y) * 130.0, 0.0)), hairs_seen);
            let soft_hairs = mix(mix(sqrt(0.25 * 0.25 + 0.3 * 0.3), 0.33, clumps_seen), 0.25, hairs_seen);
            let thick = smoothstep(1.0, 0.35, length(brow / vec2f(0.023, 0.0046 - 0.06 * brow.x)));
            let browed = smoothstep(0.5 + soft_hairs, 0.5 - soft_hairs, hairs + 0.55 - 0.9 * thick) * step(0.04, p.z) * step(0.02, thick) * 0.85;
            let jaw = smoothstep(1.6, 1.575, p.y) * smoothstep(1.5, 1.53, p.y) * smoothstep(0.0, 0.03, p.z);
            albedo = mix(albedo, albedo * vec3f(0.18, 0.15, 0.14), browed);
            let stubble = mix(0.5, smoothstep(0.55, 0.8, noise3(p * 1500.0)), shows(1.0 / 1500.0, footprint));
            albedo = mix(albedo, albedo * vec3f(0.6, 0.62, 0.66), 0.75 * stubble * jaw * (1.0 - lip));
            albedo *= 1.0 - 0.18 * pores - 0.1 * creases;
            let oily = smoothstep(1.55, 1.62, p.y) * smoothstep(0.03, 0.08, p.z);
            roughness = clamp(roughness + 0.12 + 0.1 * (fine - 0.5) - 0.15 * oily - 0.12 * lip + 0.35 * uneven * oily + 0.08 * creases + 0.2 * pores, 0.32, 0.9);
            // blood that's only a line beads: where the line's fringe is, drops stand out of it a millimeter wide, so a
            // scratch is a row of them and not a hair. Too small to draw, they're left to the share of the fringe they'd
            // cover (see below)
            let drops = smoothstep(0.5, 0.8, noise3(p * 550.0)) * smoothstep(0.0, 0.3, metallic) * (1.0 - metallic) * shows(0.5 / 550.0, footprint);
            // a wound's lips and a scratch are told by the skin's own points: half of what they can say is where their
            // blood's edge is, and all of it blood half a millimetre deep
            let lip_wet = metallic + 0.6 * drops + (blood_runs(p, footprint) - 0.5) * 0.5;
            skin_blood = select(0.0, FILM_EDGE + 0.45 * (lip_wet - 0.5), metallic > 0.02);
            skin_age = dry * 3600.0;
            if whose > 0u {
                var lies = film(whose, p);
                let close = shows(1.6 * FILM_CELL, footprint);
                if close > 0.0 && lies.x > 0.01 {
                    lies = mix(lies, film_smooth(whose, p), close);
                }
                // skin's relief draws its edge about a little, and holds more of it here and less there
                let drawn = (noise3(p * 330.0) - 0.5) * 0.04 * shows(1.0 / 330.0, footprint) + (noise3(p * 75.0) - 0.5) * 0.11;
                let deep = lies.x + drawn * smoothstep(0.02, 0.14, lies.x) * smoothstep(0.7, 0.3, lies.x);
                if deep > skin_blood {
                    skin_blood = deep;
                    skin_age = lies.y;
                }
            }
            // light doesn't find its way round into a fold
            sss = 0.85 * (1.0 - 0.8 * shut);
            height = base * 0.0006 + uneven * mix(0.00004, 0.00012, face) + lip * wrinkles * 0.0002 * wrinkled;
        }
        case CLOTH, QUILTED: {
            let dry = max(roughness - 0.9, 0.0);
            roughness = 0.9;
            // a plain weave, threads over and under about every 0.7 mm, faded out before it shimmers;
            // the fibres vary along the thread, and cloth is matte with a soft sheen
            let fade = 1.0 - smoothstep(0.0004, 0.0015, footprint);
            let weave = sin(p.x * 9000.0 + p.z * 4000.0) * sin(p.y * 9000.0);
            let fibre = fbm(p * vec3f(300.0, 30.0, 300.0));
            albedo *= 0.86 + 0.18 * fibre + 0.05 * weave * fade;
            // Cloth drinks blood along its threads, so a stain has no line round it: it's thin and scarlet at its feathered
            // edge and deeper to the middle, up to what a shirt's thickness holds, 0.3 mm of it (an estimate).
            let wicked = metallic + (blood_runs(p, footprint) - 0.5) * 0.4 + (fibre - 0.5) * 0.22 * (1.0 - smoothstep(0.002, 0.008, footprint));
            let soaked = smoothstep(0.22, 0.85, wicked) * step(0.02, metallic);
            let drunk = 0.3 * soaked * soaked + 0.012 * smoothstep(0.0, 0.08, soaked);
            albedo = mix(through_blood(albedo, drunk), through_dried(albedo, 1.6 * drunk), dry);
            roughness = clamp(clamp(roughness + 0.05 * (fine - 0.5), 0.5, 1.0) - 0.35 * soaked + 0.1 * dry, 0.0, 1.0);
            metallic = 0.0;
            sss = 0.15;
            height = weave * 0.00012 * fade + base * 0.0015;
            if in.surface == QUILTED {
                // stitched through in diamonds about 5 cm across, the padding puffing up between
                let u = abs(fract((p.x + p.y) / 0.05) - 0.5);
                let v = abs(fract((p.x - p.y + p.z) / 0.05) - 0.5);
                let seam = 1.0 - smoothstep(0.0, 0.08, min(u, v));
                height += 0.003 * (min(u, v) * 2.0) - 0.002 * seam;
                albedo *= 1.0 - 0.25 * seam;
                ao = 1.0 - 0.4 * seam;
            }
        }
        case SHIRTING, JERSEY, PIQUE, LIVERY, KNIT, SWEAT, FLEECE, PUFFER, DENIM, TAILORED, STRETCH, CREPE, WEBBING, LEATHER, TRAINER, MELTON: {
            let cloth = clothes(in.surface, p, in.skin.x, albedo, footprint, metallic, max(roughness - 0.9, 0.0));
            albedo = cloth.albedo;
            roughness = cloth.roughness;
            metallic = cloth.metallic;
            height = cloth.height;
            ao = cloth.ao;
            sss = cloth.sss;
            coat = cloth.coat;
        }
        case BONE: {
            albedo *= 0.85 + 0.25 * base;
            sss = 0.25;
            height = fine * 0.001;
        }
        default: {
            albedo *= 0.94 + 0.12 * base;
            height = base * 0.002;
        }
    }

    let blood_step = fwidth(skin_blood);
    if in.surface == SKIN {
        // an edge a pixel can't hold is stairs, so it's as wide as the blood's steepest change over a pixel
        let soft = max(0.015, 0.6 * blood_step);
        let blood = smoothstep(FILM_EDGE - soft, FILM_EDGE + soft, skin_blood);
        // surface tension holds it a few hundredths of a millimetre deep to its very edge
        let deep = 0.03 + FILM_DEEP * max(skin_blood - FILM_EDGE, 0.0);
        // on warm skin it dries about three times as fast as a pool's 0.17 mm an hour (an estimate), its thin edges first
        let dry = smoothstep(0.5, 1.1, skin_age / 3600.0 * 0.5 / deep);
        albedo = mix(albedo, mix(through_blood(albedo, deep), through_dried(albedo, deep), dry), blood);
        roughness = mix(roughness, mix(0.17, 0.6, dry), blood);
        metallic = 0.0;
        sss *= 1.0 - 0.7 * blood;
        height += blood * deep * 0.001;
    }

    // fade fine bump out with distance before it turns into shimmer
    let fade = 1.0 - smoothstep(10.0, 40.0, distance(in.world_pos, globals.camera_pos.xyz));
    // skin seen from behind faces the other way, unless it's only been turned inside out by folding tight
    let away = dot(in.normal, globals.camera_pos.xyz - in.world_pos) < 0.0;
    let facing = select(1.0, -1.0, !front && away);
    // where skin's stretched across a fold the normals either side all but cancel out, which leaves it facing nowhere
    let seen_from = normalize(globals.camera_pos.xyz - in.world_pos);
    var facing_out = normalize(in.normal * facing + seen_from * max(0.6 - length(in.normal), 0.0));
    // and where it's folded tighter than its bones' normals can follow, they point into the body, which shades it like a
    // grey mirror seen edge on: there they're turned to whoever's looking. The folds' own little triangles would be
    // truer, but they look like bark
    if in.surface == SKIN || in.surface == CLOTH || in.surface == FLESH || is_worn(in.surface) {
        let across = cross(dpdx(in.world_pos), dpdy(in.world_pos));
        let lies = normalize(across * select(-1.0, 1.0, dot(across, seen_from) > 0.0) + seen_from * 1e-9);
        let turned = normalize(facing_out + seen_from * max(0.7 - dot(facing_out, seen_from), 0.0));
        facing_out = normalize(mix(turned, facing_out, smoothstep(0.0, 0.35, dot(lies, facing_out))));
    }
    let n = bump(facing_out, in.world_pos, height * fade);
    if own_head || too_near {
        discard;
    }

    var out: GBuffer;
    out.albedo = vec4f(albedo, 1.0 - glow);
    out.normal = vec4f(n, coat);
    out.material = vec4f(roughness, metallic, ao, sss);
    return out;
}
