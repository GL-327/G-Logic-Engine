// ---- What people wear: part of gbuffer.wgsl ----
//
// `p` is where a point of cloth is on somebody 1.75 m tall stood with their arms at their sides: x to their left, y up, z
// ahead. Seams, pockets and plackets are drawn where they'd be on them, and hems, cuffs and necklines by how far the point is
// inside the garment's edge, which its vertices know. Everything's faded out by its size before it's a pixel or two across.

const SHIRTING: u32 = 25u;
const JERSEY: u32 = 26u;
const PIQUE: u32 = 27u;
const LIVERY: u32 = 28u;
const KNIT: u32 = 29u;
const SWEAT: u32 = 30u;
const FLEECE: u32 = 31u;
const PUFFER: u32 = 32u;
const DENIM: u32 = 33u;
const TAILORED: u32 = 34u;
const STRETCH: u32 = 35u;
const CREPE: u32 = 36u;
const WEBBING: u32 = 37u;
const LEATHER: u32 = 38u;
const TRAINER: u32 = 39u;
const MELTON: u32 = 40u;

// What `tailor` adds to how far in from an edge a point is where it's a collar or hood sewn on, or a sole.
const COLLAR: f32 = 0.5;
const SOLE: f32 = 1.0;

const TAU: f32 = 6.2831853;

fn is_worn(surface: u32) -> bool {
    return surface >= SHIRTING && surface <= MELTON;
}

struct Cloth {
    albedo: vec3f,
    roughness: f32,
    metallic: f32,
    height: f32,
    ao: f32,
    sss: f32,
    coat: f32,
};

// How much of a pixel a line `wide` across covers, `off` from the middle of it: drawn a pixel wide where it's narrower, and
// fainter by as much.
fn drawn(off: f32, wide: f32, footprint: f32) -> f32 {
    let w = max(wide, footprint);
    return (1.0 - smoothstep(0.35 * w, 0.65 * w, abs(off))) * wide / w;
}

// A row of stitches `off` from here, running `along` it.
fn stitched(off: f32, along: f32, footprint: f32) -> f32 {
    let gap = smoothstep(0.36, 0.44, abs(fract(along / 0.0031) - 0.5));
    return drawn(off, 0.0009, footprint) * (1.0 - gap * shows(0.0031, footprint));
}

fn inside_box(q: vec2f, half: vec2f) -> f32 {
    let d = abs(q) - half;
    return -max(d.x, d.y);
}

fn band(at: f32, from_: f32, to: f32, soft: f32) -> f32 {
    return smoothstep(from_ - soft, from_ + soft, at) * (1.0 - smoothstep(to - soft, to + soft, at));
}

fn bell(off: f32, wide: f32) -> f32 {
    return exp(-(off / wide) * (off / wide));
}

// ---- Folds: the same as in tailor.rs, which shapes the cloth by them. x is how high one stands, 0 to about 1, and y how far
// down in it a point is ----

fn crest(t: f32) -> f32 {
    let s = sin(0.5 * TAU * t);
    return sqrt(s * s + 0.04) - 0.2;
}

fn fold(t: f32, much: f32) -> vec2f {
    let c = crest(t);
    return vec2f(c, 0.82 - c) * much;
}

fn fan(off: vec2f, turns: f32, wander: f32, reach: f32, much: f32) -> vec2f {
    let far = length(off);
    return fold(atan2(off.y, off.x) * turns + 0.3 * sin(far * 38.0 + wander), smoothstep(0.02, 0.09, far) * bell(far, reach) * much);
}

fn sleeve_folds(p: vec3f, side: f32) -> vec2f {
    let d = normalize(vec2f(abs(p.x) - 0.2, p.z) + 1e-6);
    let bend = bell(p.y - 1.15, 0.09) * (0.55 + 0.45 * d.y);
    let stack = bell(p.y - 0.95, 0.05);
    let short = p.y * 19.0 + 0.5 * d.x + 0.35 * d.y + 0.35 * sin(p.y * 31.0 + 2.1 * d.x + side * 1.7);
    let long = p.y * 12.0 - 0.9 * d.x + 0.5 * d.y + 0.5 * sin(p.y * 17.0 + side * 2.3 + 1.3 * d.y);
    return fold(short, 0.9 * bend + 0.7 * stack) + fold(long, 0.3 + 0.2 * bend);
}

fn leg_folds(p: vec3f, side: f32) -> vec2f {
    let d = normalize(vec2f(abs(p.x) - 0.09, p.z) + 1e-6);
    let behind = bell(p.y - 0.49, 0.07) * max(0.4 - 0.6 * d.y, 0.0);
    let stack = bell(p.y - 0.075, 0.08);
    let short = p.y * 22.0 + 0.5 * d.x + 0.4 * d.y + 0.4 * sin(p.y * 27.0 + 2.0 * d.x + side * 1.9);
    let long = p.y * 8.5 - 0.8 * d.x - 0.5 * d.y + 0.5 * sin(p.y * 11.0 + side * 2.7);
    return fold(short, 0.9 * behind + 0.8 * stack + 0.25 * bell(p.y - 0.44, 0.06)) + fold(long, 0.3) + fan(vec2f(abs(p.x) - 0.004, p.y - 0.862), 1.9, side, 0.12, 0.9);
}

fn trunk_folds(p: vec3f, round: f32) -> vec2f {
    let low = 1.0 - smoothstep(0.86, 1.2, p.y);
    let falls = round / TAU * 10.0 + 0.3 * sin(p.y * 9.0 + 2.0 * round);
    let slump = p.y * 13.0 + 0.9 * sin(round + 0.7) + 0.35 * sin(3.0 * round + p.y * 8.0);
    return fan(vec2f(0.185 - abs(p.x), p.y - 1.33), 1.5, sign(p.x) + p.z * 9.0, 0.11, 0.8) + fold(falls, 0.35 * low) + fold(slump, 0.45 * bell(p.y - 1.04, 0.12));
}

const BAFFLE: f32 = 0.078;
const PUFF: f32 = 0.014;

// ---- Lettering ----

fn bar(q: vec2f, at: vec2f, half: vec2f) -> f32 {
    let d = abs(q - at) - half;
    return max(d.x, d.y);
}

fn hoop(q: vec2f, at: vec2f, half: vec2f, round: f32) -> f32 {
    let d = abs(q - at) - half + round;
    return abs(length(max(d, vec2f(0.0))) + min(max(d.x, d.y), 0.0) - round) - 0.09;
}

fn stroke(q: vec2f, a: vec2f, b: vec2f) -> f32 {
    let along = b - a;
    return length(q - a - along * clamp(dot(q - a, along) / dot(along, along), 0.0, 1.0)) - 0.09;
}

// How far outside a capital a point of its box is, that box being 1 high: P O L I C E T S U R Y.
fn letter(which: u32, q: vec2f) -> f32 {
    let left = bar(q, vec2f(0.09, 0.5), vec2f(0.09, 0.5));
    let top = bar(q, vec2f(0.3, 0.91), vec2f(0.3, 0.09));
    let middle = bar(q, vec2f(0.29, 0.5), vec2f(0.27, 0.085));
    let bottom = bar(q, vec2f(0.3, 0.09), vec2f(0.3, 0.09));
    let o = hoop(q, vec2f(0.31, 0.5), vec2f(0.22, 0.41), 0.2);
    switch which {
        case 0u: { return min(left, hoop(q, vec2f(0.29, 0.71), vec2f(0.2, 0.2), 0.17)); }
        case 1u: { return o; }
        case 2u: { return min(left, bottom); }
        case 3u: { return bar(q, vec2f(0.31, 0.5), vec2f(0.09, 0.5)); }
        case 4u: { return max(o, -bar(q, vec2f(0.6, 0.5), vec2f(0.24, 0.17))); }
        case 5u: { return min(min(left, top), min(middle, bottom)); }
        case 6u: { return min(top, bar(q, vec2f(0.3, 0.5), vec2f(0.09, 0.5))); }
        case 8u: { return min(max(o, q.y - 0.5), min(bar(q, vec2f(0.09, 0.7), vec2f(0.09, 0.3)), bar(q, vec2f(0.53, 0.7), vec2f(0.09, 0.3)))); }
        case 9u: { return min(min(left, hoop(q, vec2f(0.29, 0.71), vec2f(0.2, 0.2), 0.17)), stroke(q, vec2f(0.27, 0.46), vec2f(0.52, 0.09))); }
        case 10u: { return min(bar(q, vec2f(0.31, 0.25), vec2f(0.09, 0.25)), min(stroke(q, vec2f(0.1, 0.92), vec2f(0.31, 0.48)), stroke(q, vec2f(0.52, 0.92), vec2f(0.31, 0.48)))); }
        default: { return min(min(min(top, middle), bottom), min(bar(q, vec2f(0.09, 0.7), vec2f(0.09, 0.25)), bar(q, vec2f(0.51, 0.3), vec2f(0.09, 0.25)))); }
    }
}

// How much of a pixel `q`, from the bottom left of a word `high` m high, is ink: `letters` has the word in it four bits at a time.
fn lettered(q: vec2f, high: f32, letters: u32, count: f32, footprint: f32) -> f32 {
    let at = q / high;
    let k = floor(at.x / 0.76);
    if k < 0.0 || k >= count || at.y < -0.1 || at.y > 1.1 {
        return 0.0;
    }
    let off = letter((letters >> (u32(k) * 4u)) & 15u, vec2f(at.x - k * 0.76, at.y)) * high;
    return 1.0 - smoothstep(-0.5 * footprint, 0.5 * footprint, off);
}

// ---- Cloths ----

// A button, this far off: its rim, its dish and its four holes.
fn button(q: vec2f, radius: f32, footprint: f32) -> vec2f {
    let far = length(q);
    let on = 1.0 - smoothstep(radius - 0.5 * footprint, radius + 0.5 * footprint, far);
    let holes = 1.0 - smoothstep(0.0006, 0.001, length(abs(q) - radius * 0.24));
    return vec2f(on, on * (0.0016 - 0.0007 * smoothstep(0.75, 0.55, far / radius)) - 0.0012 * holes * shows(0.0014, footprint));
}

fn clothes(surface: u32, p: vec3f, code: f32, color: vec3f, footprint: f32, blood: f32, dry: f32) -> Cloth {
    let side = select(-1.0, 1.0, p.x >= 0.0);
    let ax = abs(p.x);
    let sole = code > 0.5 * (COLLAR + SOLE) + 0.1;
    let sewn = code > 0.5 * COLLAR + 0.02;
    let edge = select(select(code, code - COLLAR, sewn), code - SOLE, sole);
    let top = surface <= PUFFER || surface == MELTON;
    let leg = surface == DENIM || surface == TAILORED || surface == STRETCH;
    // which of it is sleeve: whatever's round the line of an arm, or out past the shoulder
    let short_sleeved = surface == JERSEY || surface == PIQUE || surface == LIVERY;
    let by_the_arm = max(1.0 - smoothstep(0.066, 0.084, length(vec2f(ax - 0.205, p.z))), smoothstep(1.2, 1.3, p.y));
    let sleeve = select(0.0, smoothstep(0.15, 0.175, ax) * by_the_arm * step(select(0.86, 1.295, short_sleeved), p.y), top && !sewn);
    let round = atan2(p.x, p.z);
    let arm_round = atan2(ax - 0.2, p.z);
    let front = smoothstep(0.0, 0.03, p.z);

    // how high the folds stand, m: what `Cut::folds` has for each
    var folds = vec2f(0.0);
    var lies = 1.0;
    if top && !sewn {
        var high = vec2f(0.006, 0.008);
        switch surface {
            case JERSEY, PIQUE, LIVERY: { high = vec2f(0.006, 0.004); }
            case KNIT: { high = vec2f(0.006, 0.009); }
            case SWEAT, FLEECE: { high = vec2f(0.008, 0.011); }
            case PUFFER: { high = vec2f(0.003, 0.005); }
            case MELTON: { high = vec2f(0.004, 0.007); }
            default: {}
        }
        let on_arm = sleeve_folds(p, side);
        let on_trunk = trunk_folds(p, round);
        folds = mix(on_trunk * high.x, on_arm * high.y, sleeve);
        lies = 1.0 - 0.4 * smoothstep(0.1, 0.9, mix(on_trunk.y, on_arm.y, sleeve));
    } else if leg {
        let on_leg = leg_folds(p, side);
        folds = on_leg * select(select(0.0015, 0.007, surface == TAILORED), 0.009, surface == DENIM);
        lies = 1.0 - 0.4 * smoothstep(0.1, 0.9, on_leg.y);
    } else if surface == CREPE && !sewn {
        folds = trunk_folds(p, round) * 0.005;
    }

    var c: Cloth;
    c.albedo = color;
    c.roughness = 0.9;
    c.metallic = 0.0;
    c.ao = lies;
    c.sss = 0.15;
    c.coat = 0.0;
    // cloth's never quite smooth either: creases a few centimeters long that nobody could say the cause of
    let creased = noise3(p * vec3f(31.0, 22.0, 31.0) + 7.0) + 0.5 * noise3(p * vec3f(67.0, 49.0, 67.0));
    var height = folds.x + creased * 0.0011;
    let fibre = noise3(p * vec3f(420.0, 420.0, 420.0));
    let seen = shows(1.0 / 420.0, footprint);
    let slub = mix(0.5, fibre, seen);
    // what's stitched, and how dark it is in a seam or under a flap
    var thread = 0.0;
    var dark = 0.0;
    var thread_color = color * 0.72 + 0.012;

    switch surface {
        case SHIRTING: {
            c.albedo *= 0.9 + 0.2 * slub;
            c.roughness = 0.82;
            c.sss = 0.25;
            thread_color = color * 0.86;
            if sewn {
                thread = stitched(edge - 0.005, p.x + p.z, footprint);
            } else {
                // the placket down the front, with a button every nine centimeters
                let placket = front * step(p.y, 1.5);
                    thread = placket * stitched(abs(p.x) - 0.011, p.y, footprint);
                dark = 0.45 * placket * drawn(p.x - 0.0165, 0.0018, footprint);
                height += placket * 0.0009 * smoothstep(0.0172, 0.0158, p.x) * step(-0.0175, p.x);
                let y = p.y - 1.402;
                let b = button(vec2f(p.x, y - 0.09 * round_to(y / 0.09)), 0.0053, footprint) * placket * step(p.y, 1.42);
                c.albedo = mix(c.albedo, vec3f(0.78, 0.76, 0.7), b.x);
                height += b.y;
                // a pocket on the left of the chest, the yoke behind, and the cuffs
                let q = vec2f(p.x - 0.083, p.y - 1.268);
                let pocket = inside_box(q, vec2f(0.052, 0.062)) - 0.012 * smoothstep(-0.035, -0.062, q.y) * abs(q.x) / 0.052;
                thread = max(thread, front * stitched(pocket - 0.0025, q.x + q.y, footprint));
                dark = max(dark, front * 0.7 * drawn(pocket, 0.0014, footprint));
                height += front * 0.0006 * smoothstep(0.0, 0.001, pocket);
                let yoke = (1.0 - front) * (1.0 - sleeve);
                thread = max(thread, yoke * stitched(p.y - 1.352, p.x, footprint));
                let cuff = sleeve * step(p.y, 1.2);
                dark = max(dark, cuff * drawn(edge - 0.062, 0.0018, footprint));
                thread = max(thread, cuff * max(stitched(edge - 0.057, arm_round * 0.04, footprint), stitched(edge - 0.004, arm_round * 0.04, footprint)));
                let done_up = button(vec2f((arm_round - 0.5) * 0.04, edge - 0.03), 0.0045, footprint) * cuff;
                c.albedo = mix(c.albedo, vec3f(0.78, 0.76, 0.7), done_up.x);
                height += done_up.y;
                let hem = (1.0 - sleeve) * step(p.y, 1.1);
                thread = max(thread, hem * stitched(edge - 0.007, round * 0.16, footprint));
            }
        }
        case JERSEY: {
            c.albedo *= 0.93 + 0.14 * slub;
            c.sss = 0.25;
            let neck = step(1.38, p.y) * (1.0 - sleeve);
            let rib = neck * step(edge, 0.02);
            let ribs = cos(round * 150.0) * shows(0.004, footprint);
            height += rib * (0.0007 + 0.00025 * ribs);
            c.albedo *= 1.0 - 0.1 * rib * (0.5 - 0.5 * ribs);
            dark = neck * drawn(edge - 0.0205, 0.0014, footprint);
            let hem = 1.0 - neck;
            thread = hem * max(stitched(edge - 0.017, p.x + p.z, footprint), stitched(edge - 0.021, p.x + p.z, footprint));
        }
        case PIQUE, LIVERY: {
            // a honeycomb a millimeter and a half across
            let comb = sin(p.x * 2900.0 + p.z * 2900.0) * sin(p.y * 2500.0);
            c.albedo *= 0.92 + 0.14 * slub + 0.06 * comb * shows(0.0011, footprint);
            height += comb * 0.00012 * shows(0.0011, footprint);
            let staff = surface == LIVERY;
            let red = vec3f(0.62, 0.012, 0.03);
            if sewn {
                let ribs = cos((p.x + p.z) * 2600.0) * shows(0.0012, footprint);
                c.albedo *= 0.96 + 0.04 * ribs;
                if staff {
                    c.albedo = mix(c.albedo, red, step(0.0, edge) * band(edge, 0.0035, 0.0068, 0.5 * max(footprint, 0.0004)));
                }
            } else {
                let placket = front * step(1.29, p.y) * (1.0 - sleeve);
                let box = inside_box(vec2f(p.x, p.y - 1.39), vec2f(0.0165, 0.1));
                thread = front * stitched(box - 0.002, p.y + p.x, footprint);
                dark = front * drawn(box, 0.0016, footprint);
                height += front * 0.0008 * smoothstep(0.0, 0.001, box);
                let y = p.y - 1.315;
                let b = button(vec2f(p.x, y - 0.05 * round_to(y / 0.05)), 0.0052, footprint) * placket * step(1.305, p.y);
                c.albedo = mix(c.albedo, select(color * 1.25 + 0.02, vec3f(0.75), staff), b.x);
                height += b.y;
                // ribbed at the end of the sleeve
                let cuff = sleeve * step(edge, 0.026);
                height += cuff * 0.0005 * cos(arm_round * 90.0) * shows(0.0035, footprint);
                dark = max(dark, sleeve * drawn(edge - 0.0265, 0.0014, footprint));
                thread = max(thread, (1.0 - sleeve) * step(p.y, 1.1) * stitched(edge - 0.02, round * 0.16, footprint));
                if staff {
                    c.albedo = mix(c.albedo, red, sleeve * band(edge, 0.01, 0.0135, 0.5 * max(footprint, 0.0004)));
                    // the name on the left of the chest, and the stripes under it
                    let q = vec2f(p.x - 0.055, p.y - 1.29) ;
                    let name = lettered(vec2f(q.x, q.y), 0.0125, 0x14756u, 5.0, footprint) * front;
                    let stripes = front * band(q.y, -0.0065, -0.003, 0.5 * max(footprint, 0.0003)) * step(0.0, q.x) * step(q.x, 0.044) * step(fract((q.x + q.y) / 0.0095), 0.72);
                    c.albedo = mix(c.albedo, vec3f(0.85), max(name, stripes));
                }
            }
        }
        case KNIT: {
            // stockinette: columns of Vs four or five millimeters across, and ribs at the ends of everything
            let columns = select(240.0, 80.0, sleeve > 0.5);
            let turned = mix(round, arm_round, step(0.5, sleeve));
            let wale = fract(turned / TAU * columns) - 0.5;
            let v = cos(TAU * (p.y / 0.0042 + 1.3 * abs(wale)));
            let near = shows(0.0032, footprint);
            let neck = step(1.38, p.y) * (1.0 - step(0.5, sleeve));
            let rib = select(step(edge, mix(0.052, 0.022, neck)) * max(neck, step(p.y, 1.2)), 1.0, sewn);
            let ribs = cos(turned * mix(130.0, 44.0, step(0.5, sleeve)));
            let gulley = smoothstep(0.3, 0.5, abs(wale));
            height += mix((0.00035 * v - 0.0006 * gulley) * near, 0.0011 * ribs * shows(0.0085, footprint), rib);
            c.albedo *= mix(1.0 - near * (0.16 * gulley + 0.09 * (0.5 - 0.5 * v)), 1.0 - 0.2 * (0.5 - 0.5 * ribs) * shows(0.0085, footprint), rib);
            // two or three shades of wool in every yarn
            c.albedo *= 0.9 + 0.22 * slub;
            dark = 0.6 * drawn(edge - mix(0.053, 0.023, neck), 0.002, footprint) * max(neck, step(p.y, 1.2));
            c.sss = 0.3;
            c.roughness = 0.96;
        }
        case SWEAT: {
            c.albedo *= 0.92 + 0.16 * slub;
            c.roughness = 0.95;
            c.sss = 0.28;
            if sewn {
                thread = stitched(edge - 0.018, p.x + p.y, footprint);
            } else {
                let turned = mix(round, arm_round, step(0.5, sleeve));
                let low = step(p.y, 1.2);
                let rib = step(edge, 0.062) * low;
                let ribs = cos(turned * mix(150.0, 50.0, step(0.5, sleeve)));
                height += rib * 0.0009 * ribs * shows(0.0075, footprint);
                c.albedo *= 1.0 - 0.18 * rib * (0.5 - 0.5 * ribs) * shows(0.0075, footprint);
                dark = low * drawn(edge - 0.0625, 0.002, footprint);
                // the pocket: a pouch across the belly whose sides are cut away for the hands
                let q = vec2f(ax, p.y - 1.01);
                let slant = 0.142 - 0.075 * smoothstep(-0.045, 0.085, q.y) - q.x;
                let pocket = min(slant, inside_box(vec2f(0.0, q.y), vec2f(1.0, 0.085)));
                thread = front * max(stitched(pocket - 0.004, q.y + q.x, footprint), stitched(pocket - 0.01, q.y + q.x, footprint));
                dark = max(dark, front * drawn(pocket, 0.003, footprint) * mix(0.4, 1.0, step(slant, 0.004)));
                height += front * 0.0022 * smoothstep(-0.001, 0.002, pocket);
                // and the cords
                let hangs = 0.034 + 0.004 * sin(p.y * 21.0 + side);
                let end = 1.235 + 0.012 * side;
                let cord = front * band(p.y, end, 1.46, 0.001) * (1.0 - smoothstep(0.0024, 0.0032, abs(ax - hangs)));
                let tip = step(p.y, end + 0.02);
                let pale = step(0.0, 0.18 - dot(color, vec3f(0.33)));
                c.albedo = mix(c.albedo, mix(mix(color * 0.5, vec3f(0.7, 0.69, 0.66), pale), vec3f(0.3), tip), cord);
                height += cord * 0.0028;
                dark = max(dark, 0.6 * front * band(p.y, end, 1.46, 0.002) * drawn(ax - hangs - 0.0042, 0.002, footprint));
            }
        }
        case MELTON: {
            // fulled till no thread shows, only the nap and a few pale hairs in it
            let nap = mix(0.5, noise3(p * 330.0), shows(1.0 / 330.0, footprint));
            c.albedo *= 0.8 + 0.2 * nap + 0.18 * slub;
            height += nap * 0.0002;
            c.roughness = 0.97;
            c.sss = 0.25;
            if sewn {
                thread = 0.7 * stitched(edge - 0.007, p.x + p.y, footprint);
            } else {
                let body = 1.0 - sleeve;
                // one front laps over the other, held by three buttons
                let lap = front * body * smoothstep(1.262, 1.25, p.y);
                dark = lap * drawn(p.x + 0.022, 0.0026, footprint);
                height += lap * 0.0016 * smoothstep(-0.0235, -0.0215, p.x) * smoothstep(0.08, 0.0, p.x);
                thread = 0.6 * lap * stitched(p.x + 0.015, p.y, footprint);
                let y = p.y - 1.2;
                let b = button(vec2f(p.x - 0.002, y - 0.125 * round_to(y / 0.125)), 0.0115, footprint) * lap * step(0.9, p.y);
                c.albedo = mix(c.albedo, color * 0.4 + 0.012, b.x);
                c.roughness = mix(c.roughness, 0.45, b.x);
                height += 1.6 * b.y;
                // pockets under flaps, the seam between body and sleeve, a vent behind
                let q = vec2f(ax - 0.108, p.y - 0.945 - 0.12 * (ax - 0.108));
                let flap = inside_box(q, vec2f(0.056, 0.026));
                dark = max(dark, front * body * drawn(flap, 0.0026, footprint));
                height += front * body * 0.0022 * smoothstep(0.0, 0.0015, flap);
                thread = max(thread, 0.6 * front * body * stitched(flap - 0.006, q.x + q.y, footprint));
                dark = max(dark, (1.0 - front) * drawn(p.x, 0.0018, footprint) * mix(0.5, 1.0, step(p.y, 0.95)));
                dark = max(dark, 0.5 * drawn(ax - 0.168, 0.002, footprint) * smoothstep(1.27, 1.32, p.y));
            }
        }
        case FLEECE: {
            // brushed to a pile that's caught up in tufts
            let pile = 0.6 * mix(0.5, noise3(p * 390.0), shows(1.0 / 390.0, footprint)) + 0.4 * mix(0.5, noise3(p * 170.0 + 3.0), shows(1.0 / 170.0, footprint));
            c.albedo *= 0.84 + 0.2 * pile + 0.12 * slub;
            height += pile * 0.0003;
            c.roughness = 0.98;
            c.sss = 0.32;
            // a darker yoke over the shoulders
            let yoke = 1.3 + 0.05 * smoothstep(0.02, 0.16, ax);
            let over = select(smoothstep(-0.5, 0.5, (p.y - yoke) / max(footprint, 0.0006)), 1.0, sewn);
            c.albedo = mix(c.albedo, c.albedo * 0.3, over);
            dark = 0.6 * drawn(p.y - yoke, 0.002, footprint);
            thread = stitched(edge - 0.012, p.x + p.z, footprint) * select(1.0, 0.0, sewn);
        }
        case PUFFER: {
            // nylon, with a shine, pulled in along the seams between the wadding, where it puckers
            c.roughness = 0.5;
            c.sss = 0.08;
            c.albedo *= 0.96 + 0.08 * slub;
            let turned = mix(round * 0.17, arm_round * 0.07, step(0.5, sleeve));
            let t = 2.0 * fract(p.y / BAFFLE) - 1.0;
            let to_seam = (1.0 - abs(t)) * 0.5 * BAFFLE;
            let puckers = noise3(vec3f(turned * 150.0, floor(p.y / BAFFLE + 0.5) * 7.0, 1.0)) - 0.5;
            if sewn {
                height += 0.004 * sqrt(max(1.0 - pow(2.0 * fract(edge / 0.034) - 1.0, 2.0), 0.0)) + 0.002 * puckers;
            } else {
                let hem = step(edge, 0.03) * step(p.y, 1.2);
                height += PUFF * (sqrt(max(1.0 - t * t, 0.0)) - 0.7) * (1.0 - hem);
                height += 0.0035 * puckers * max(exp(-to_seam / 0.014) - 0.07, 0.0) * shows(0.007, footprint);
                dark = max(0.75 * drawn(to_seam, 0.002, footprint), 0.5 * step(p.y, 1.2) * drawn(edge - 0.031, 0.002, footprint));
                c.ao *= 1.0 - 0.35 * exp(-to_seam / 0.006) * shows(0.012, footprint);
                // pockets at the waist, zipped, and a badge
                let along = (vec2f(ax, p.y) - vec2f(0.1, 1.05)) * mat2x2f(0.94, 0.342, 0.342, -0.94);
                let zip = front * band(along.y, 0.0, 0.14, 0.001);
                dark = max(dark, zip * drawn(along.x, 0.006, footprint));
                let badge = front * smoothstep(-0.5, 0.5, inside_box(vec2f(p.x - 0.09, p.y - 1.278), vec2f(0.017, 0.006)) / max(footprint, 0.0004));
                c.albedo = mix(c.albedo, vec3f(0.6), badge * 0.9);
            }
        }
        case DENIM: {
            // indigo over white: slubs down the leg, a twill across it, and worn pale wherever it rubs
            let on_crests = folds.x / 0.009;
            let d = normalize(vec2f(ax - 0.09, p.z) + 1e-6);
            let streaks = mix(0.5, noise3(p * vec3f(800.0, 45.0, 800.0)), shows(1.0 / 800.0, footprint));
            let slubs = mix(0.5, noise3(p * vec3f(210.0, 13.0, 210.0)), shows(1.0 / 210.0, footprint));
            let blotch = noise3(p * vec3f(38.0, 9.0, 38.0));
            let twill = sin((p.x + p.z - p.y) * 5200.0) * shows(0.0006, footprint);
            let thigh = bell(p.y - 0.72, 0.16) * smoothstep(0.1, 0.95, d.y);
            let knee = bell(p.y - 0.5, 0.055) * smoothstep(0.3, 0.95, d.y);
            let seat = bell(p.y - 0.86, 0.1) * smoothstep(-0.1, -0.9, d.y);
            let calf = bell(p.y - 0.3, 0.12) * smoothstep(0.0, -0.9, d.y);
            var worn = 0.5 * thigh + 0.4 * knee + 0.4 * seat + 0.18 * calf + 0.3 * smoothstep(0.3, 0.85, on_crests) + 0.4 * (streaks - 0.5) + 0.16 * (slubs - 0.5) + 0.45 * (blotch - 0.5);
            // the edges of everything are worn whitest
            let hem = step(p.y, 0.5);
            worn += hem * (0.6 * smoothstep(0.003, 0.0, edge) + 0.4 * band(edge, 0.009, 0.016, 0.002) * smoothstep(0.35, 0.7, noise3(p * 130.0)));
            // indigo's a greyer blue than any other dye, and what's under it is off-white
            let dyed = mix(color, vec3f(dot(color, vec3f(0.3, 0.5, 0.2))), 0.3);
            let washed = dyed * 2.3 + vec3f(0.05, 0.058, 0.066) * (0.3 + 3.0 * dot(dyed, vec3f(0.33)));
            c.albedo = mix(dyed * 0.72, washed, clamp(0.12 + worn, 0.0, 1.0)) * (0.94 + 0.1 * twill);
            height += twill * 0.0001 + streaks * 0.0002;
            thread_color = vec3f(0.42, 0.2, 0.055);
            thread = hem * stitched(edge - 0.013, atan2(d.x, d.y) * 0.07, footprint);
            // down the outside a seam pressed open; up the inside one sewn flat, twice
            let to_seam = p.z + 0.006;
            let outside = step(0.0, d.x);
            dark = (outside * 0.8 + (1.0 - outside) * 0.5) * drawn(to_seam, 0.0022, footprint);
            let puckered = smoothstep(0.4, 0.7, noise3(vec3f(p.y * 90.0, side, 2.0)));
            c.albedo = mix(c.albedo, washed, 0.3 * puckered * bell(to_seam, 0.006));
            thread = max(thread, (1.0 - outside) * max(stitched(to_seam - 0.004, p.y, footprint), stitched(to_seam - 0.009, p.y, footprint)));
            height += 0.0008 * bell(to_seam, 0.004);
            if p.y > 0.8 {
                let down = 1.015 - p.y;
                let belt = step(down, 0.04);
                let ahead = step(0.0, p.z);
                // scooped pockets in front, the fly, and patch pockets behind under a yoke
                let scoop = (length(vec2f(ax - 0.165, p.y - 1.0) / vec2f(0.085, 0.085)) - 1.0) * 0.085;
                let scooped = ahead * (1.0 - belt) * step(ax, 0.165);
                thread = max(thread, scooped * max(stitched(scoop - 0.002, ax + p.y, footprint), stitched(scoop - 0.008, ax + p.y, footprint)));
                dark = max(dark, scooped * drawn(scoop, 0.0025, footprint));
                let curve = 0.036 - 0.036 * smoothstep(0.925, 0.89, p.y);
                let fly = ahead * (1.0 - belt) * step(0.885, p.y) * step(0.0, p.x);
                thread = max(thread, fly * max(stitched(p.x - curve, p.y, footprint), stitched(p.x - curve + 0.006, p.y, footprint)));
                dark = max(dark, drawn(p.x, 0.002, footprint) * step(0.86, p.y));
                let q = vec2f(ax - 0.078, p.y - 0.915);
                let sewn_on = inside_box(q, vec2f(0.068, 0.076)) - 0.022 * smoothstep(-0.04, -0.076, q.y) * abs(q.x) / 0.068;
                let behind = 1.0 - ahead;
                thread = max(thread, behind * max(stitched(sewn_on - 0.003, q.x + q.y, footprint), stitched(sewn_on - 0.009, q.x + q.y, footprint)));
                dark = max(dark, behind * drawn(sewn_on, 0.002, footprint));
                height += behind * 0.0014 * smoothstep(0.0, 0.0015, sewn_on);
                thread = max(thread, max(stitched(down - 0.0035, p.x, footprint), stitched(down - 0.0375, p.x, footprint)));
                dark = max(dark, drawn(down - 0.041, 0.002, footprint));
                // loops for a belt, and the button
                let loops = min(abs(ax - 0.07), min(abs(p.z) + 4.0 * step(ax, 0.1), abs(ax) + 4.0 * ahead));
                height += 0.002 * step(loops, 0.006) * step(down, 0.05);
                dark = max(dark, 0.7 * drawn(loops - 0.0065, 0.0015, footprint) * step(down, 0.05));
                let stud = ahead * (1.0 - smoothstep(0.0075, 0.0085, length(vec2f(p.x, down - 0.02))));
                c.albedo = mix(c.albedo, vec3f(0.5, 0.36, 0.2), stud);
                c.metallic = stud;
                height += 0.002 * stud;
            }
        }
        case TAILORED: {
            let d = normalize(vec2f(ax - 0.09, p.z) + 1e-6);
            let twill = sin((p.x + p.z - p.y) * 7000.0) * shows(0.0009, footprint);
            c.albedo *= 0.92 + 0.14 * slub + 0.04 * twill;
            c.roughness = 0.86;
            let hem = step(p.y, 0.5);
            thread = 0.5 * hem * stitched(edge - 0.03, p.x + p.z, footprint);
            dark = 0.6 * drawn(p.z + 0.006, 0.0018, footprint);
            // a crease ironed down the front and back
            height += 0.0009 * bell(ax - 0.09, 0.004) * smoothstep(0.85, 0.72, p.y) * smoothstep(0.8, 0.97, abs(d.y));
            if p.y > 0.8 {
                // a leather belt through the loops, slanted pockets and a fly
                let down = 1.015 - p.y;
                let ahead = step(0.0, p.z);
                let belt = band(down, 0.006, 0.037, 0.5 * max(footprint, 0.0006));
                c.albedo = mix(c.albedo, vec3f(0.018, 0.016, 0.015), belt);
                c.roughness = mix(c.roughness, 0.42, belt);
                height += 0.0022 * belt;
                let buckle = ahead * step(0.0, inside_box(vec2f(p.x, down - 0.0215), vec2f(0.021, 0.018))) * (1.0 - step(0.0, inside_box(vec2f(p.x, down - 0.0215), vec2f(0.017, 0.013))));
                c.albedo = mix(c.albedo, vec3f(0.6), buckle);
                c.metallic = buckle;
                let slant = ahead * step(p.y, 0.972) * step(0.84, p.y);
                dark = max(dark, max(slant * drawn(ax - 0.125 - 0.28 * (0.972 - p.y), 0.002, footprint), drawn(p.x, 0.0018, footprint) * step(down, 0.15) * step(0.04, down)));
                let welt = (1.0 - ahead) * drawn(p.y - 0.925, 0.003, footprint) * step(abs(ax - 0.08), 0.062);
                dark = max(dark, welt);
            }
        }
        case STRETCH: {
            c.albedo *= 0.94 + 0.1 * slub;
            c.roughness = 0.75;
            c.sss = 0.25;
            // elastic at the edges, ribbed lengthways
            let elastic = step(edge, select(0.009, 0.026, p.y > 0.95));
            let ribs = cos(p.y * 2800.0) * shows(0.0011, footprint);
            height += elastic * (0.0006 + 0.0001 * ribs);
            c.albedo *= 1.0 - 0.06 * elastic * (0.5 - 0.5 * ribs);
            dark = 0.5 * drawn(edge - select(0.0095, 0.0265, p.y > 0.95), 0.0014, footprint);
        }
        case CREPE: {
            c.albedo *= 0.92 + 0.16 * slub;
            c.roughness = 0.85;
            c.sss = 0.22;
            thread = 0.6 * stitched(edge - 0.018, p.x + p.z, footprint);
        }
        case WEBBING: {
            // coarse nylon under rows of webbing an inch wide, sewn down every inch and a half to hang things from. A bright one
            // is a guard's, with silver bands instead
            let coarse = sin((p.x + p.z) * 5200.0) * sin(p.y * 5200.0) * shows(0.0006, footprint);
            c.albedo *= 0.9 + 0.14 * slub + 0.12 * coarse;
            c.roughness = 0.8;
            let guard = step(0.2, color.g);
            let ahead = step(0.0, p.z);
            let flat = step(ax, 0.135) * step(0.035, abs(p.z)) * (1.0 - guard);
            let row = fract((p.y - 1.055) / 0.038);
            let webbed = flat * band(row, 0.14, 0.82, 0.03) * step(p.y, mix(1.24, 1.2, ahead));
            let tack = drawn((fract(p.x / 0.038) - 0.5) * 0.038, 0.0022, footprint);
            height += webbed * (0.0016 - 0.0012 * tack);
            c.albedo *= 1.0 + 0.5 * webbed - 0.6 * webbed * tack;
            c.ao *= 1.0 - 0.35 * flat * (1.0 - webbed) * step(p.y, 1.24) * shows(0.012, footprint);
            let silver = guard * max(band(p.y, 1.068, 1.108, 0.0008), max(band(p.y, 1.225, 1.262, 0.0008), 0.0)) * (1.0 - ahead * step(ax, 0.128) * band(p.y, 1.1, 1.215, 0.002));
            c.albedo = mix(c.albedo, vec3f(0.5, 0.52, 0.53), silver);
            c.roughness = mix(c.roughness, 0.4, silver);
            // the flaps and sides of the pouches
            let pouch = abs(fract((p.x + 0.1275) / 0.085) - 0.5) * 0.085;
            let pouches = ahead * step(ax, 0.128) * band(p.y, 1.1, 1.215, 0.002);
            dark = pouches * max(drawn(pouch - 0.0365, 0.003, footprint), drawn(p.y - 1.17, 0.002, footprint));
            thread = pouches * stitched(p.y - 1.175, p.x, footprint);
            // over the shoulders and round the edges it's bound
            let bound = smoothstep(0.0135, 0.0125, edge);
            c.albedo = mix(c.albedo, vec3f(0.016), guard * bound);
            dark = max(dark, 0.6 * drawn(edge - 0.013, 0.002, footprint));
            thread_color = color * 1.8 + 0.02;
            // the name on its patch, in front and across the shoulder blades
            let high = mix(select(0.061, 0.036, p.z > 0.0), select(0.04, 0.0235, p.z > 0.0), guard);
            let count = mix(6.0, 8.0, guard);
            let along = select(-p.x, p.x, p.z > 0.0) + 0.38 * count * high;
            let q = vec2f(along, p.y - select(1.33, 1.375, p.z > 0.0));
            let name = lettered(q, high, select(0x543210u, 0xa6398457u, guard > 0.5), count, footprint);
            let badge = step(0.0, inside_box(vec2f(along - 0.37 * count * high, q.y - 0.5 * high), vec2f(0.4 * count * high, 0.95 * high)));
            c.albedo = mix(c.albedo, vec3f(0.014, 0.015, 0.018), badge);
            c.albedo = mix(c.albedo, vec3f(0.72, 0.74, 0.75), name);
            c.roughness = mix(c.roughness, 0.5, name);
        }
        case LEATHER: {
            // `x` is how far out from the middle of the foot
            let x = ax - 0.09;
            c.roughness = 0.42 + 0.2 * creased * 0.6;
            c.sss = 0.05;
            c.albedo *= 0.88 + 0.16 * noise3(p * 90.0);
            if sole {
                c.albedo = color * 0.22 + 0.008;
                c.roughness = 0.75;
                thread = 0.8 * stitched(p.y - 0.017, (p.x + p.z) * 0.6, footprint);
                thread_color = color * 0.9 + 0.05;
                dark = drawn(p.y - 0.0135, 0.002, footprint);
                height += 0.0008 * sin(p.z * 900.0 + p.x * 900.0) * step(p.y, 0.012) * shows(0.007, footprint);
            } else {
                // it cracks across where the toes bend
                height += -0.0009 * smoothstep(0.62, 0.8, noise3(p * vec3f(40.0, 60.0, 330.0))) * bell(p.z - 0.105, 0.022);
                thread = max(stitched(p.z - 0.142 + 3.0 * x * x, x, footprint), stitched(p.z - 0.1455 + 3.0 * x * x, x, footprint));
                dark = 0.6 * drawn(p.z - 0.1475 + 3.0 * x * x, 0.0014, footprint);
                height += laced(p, x, footprint, &c, color * 0.35);
                thread = max(thread, stitched(edge - 0.004, p.x + p.z, footprint));
            }
        }
        case TRAINER: {
            let x = ax - 0.09;
            let pale = vec3f(0.74, 0.735, 0.71);
            c.roughness = 0.7;
            if sole {
                // foam to near the ground, then rubber with a tread
                let black = step(dot(color, vec3f(0.33)), 0.012);
                let rubber = 1.0 - smoothstep(-0.5, 0.5, (p.y - 0.0075) / max(footprint, 0.0005));
                c.albedo = mix(mix(pale, vec3f(0.03), black), mix(vec3f(0.3, 0.22, 0.13), vec3f(0.02), black), rubber);
                c.roughness = 0.6;
                dark = max(0.5 * drawn(p.y - 0.0165 - 0.05 * smoothstep(0.1, -0.05, p.z) * 0.2, 0.0016, footprint), 0.4 * rubber * step(fract((p.x + p.z) / 0.008), 0.35) * shows(0.008, footprint));
                height += 0.0005 * sin(p.y * 1500.0) * shows(0.004, footprint) * (1.0 - rubber);
            } else {
                // mesh over the toes, smooth panels round the heel and up the laces, and stripes down the side
                let holes = smoothstep(0.35, 0.2, length(fract(vec2f(p.x, p.z + p.y) / 0.0036) - 0.5));
                let panel = max(smoothstep(0.012, 0.0, p.z - 0.02 + 0.5 * (p.y - 0.05)), smoothstep(0.0, 0.006, abs(x) - 0.021) * smoothstep(0.128, 0.118, p.z) * smoothstep(0.046, 0.052, p.y - 0.3 * (0.05 - p.z) * 0.2));
                let guard = smoothstep(0.036, 0.03, p.y - 0.03 * smoothstep(0.13, 0.19, p.z));
                let over = max(panel, guard);
                c.albedo *= mix(1.0 - 0.55 * holes * shows(0.0036, footprint), 0.86, over);
                c.roughness = mix(0.92, 0.5, over);
                height += 0.0011 * over - 0.0005 * holes * (1.0 - over) * shows(0.0036, footprint);
                let slant = (p.z - 0.055 + 0.75 * (p.y - 0.05)) / 0.02;
                let stripes = step(0.022, abs(x)) * step(abs(slant), 1.5) * band(fract(slant + 0.5), 0.2, 0.78, 0.05) * band(p.y, 0.032, 0.071, 0.001);
                let dark_shoe = step(dot(color, vec3f(0.33)), 0.3);
                c.albedo = mix(c.albedo, mix(vec3f(0.045, 0.05, 0.07), pale, dark_shoe), stripes);
                height += 0.0008 * stripes;
                height += laced(p, x, footprint, &c, mix(pale, color * 0.5 + 0.01, step(dot(color, vec3f(0.33)), 0.012)));
                dark = 0.4 * drawn(edge - 0.014, 0.0016, footprint);
            }
        }
        default: {}
    }

    // the zip down the front of what has one
    if (surface == PUFFER || surface == FLEECE) && p.z > 0.0 {
        let flap = band(p.x, -0.013, 0.013, 0.0006);
        let teeth = drawn(p.x, 0.0065, footprint);
        let bite = step(0.5, fract(p.y / 0.0032 + 0.5 * step(0.0, p.x)));
        c.albedo = mix(c.albedo, color * 0.55, flap * 0.8);
        c.albedo = mix(c.albedo, mix(vec3f(0.05), vec3f(0.2), mix(0.5, bite, shows(0.0032, footprint))), teeth);
        height = mix(height, folds.x + 0.001 + 0.0008 * bite * shows(0.0032, footprint), flap);
        dark = mix(dark, max(drawn(ax - 0.0045, 0.0016, footprint), 0.8 * drawn(ax - 0.0135, 0.002, footprint)), flap);
        let pull = step(0.0, inside_box(vec2f(p.x, p.y - 1.425), vec2f(0.0035, 0.013)));
        c.albedo = mix(c.albedo, vec3f(0.35), pull);
        height += 0.002 * pull;
    }

    // a stitch lies in the little trough it pulls
    height -= (0.0005 * thread + 0.0011 * dark) * shows(0.0026, footprint);
    c.albedo = mix(c.albedo, thread_color, thread * 0.9) * (1.0 - 0.6 * dark);
    c.ao *= 1.0 - 0.35 * dark;
    // whatever's in a hollow has less light come back out of it too, and is dirtier
    c.albedo *= 0.82 + 0.18 * lies;

    // Cloth drinks blood along its threads, so a stain has no line round it but a fringe, further out along the warp and the weft
    // than between them. It's thin and scarlet there, and up to what's soaked right through, six tenths of a millimetre of it,
    // nearly black, with the weave still standing out of it: wet through it shines, but only on the backs of the threads.
    if blood > 0.0 {
        let warp = noise3(p * vec3f(900.0, 130.0, 900.0));
        let weft = noise3(p * vec3f(150.0, 900.0, 150.0) + 5.0);
        let threads = mix(0.5, max(warp, weft), shows(1.0 / 900.0, footprint));
        let wicked = blood + (blood_runs(p, footprint) - 0.5) * 0.45 + (threads - 0.55) * 0.34 - 0.12 * smoothstep(0.35, 0.8, lies);
        let soaked = smoothstep(0.16, 0.95, wicked) * step(0.02, blood);
        let drunk = 0.02 * smoothstep(0.0, 0.06, soaked) + 0.13 * soaked + 0.45 * soaked * soaked * soaked;
        // the threads that stand up hold less than what's pooled between them
        let held = drunk * (1.25 - 0.55 * threads);
        c.albedo = mix(through_blood(c.albedo, held), through_dried(c.albedo, 1.6 * held), dry);
        let wet = smoothstep(0.25, 0.85, soaked) * (1.0 - dry);
        c.roughness = clamp(mix(c.roughness, 0.3 + 0.25 * (1.0 - threads), wet) + 0.1 * dry * soaked, 0.2, 1.0);
        c.coat = max(c.coat, 0.55 * wet * smoothstep(0.35, 0.75, threads));
        c.metallic *= 1.0 - soaked;
        c.sss *= 1.0 - 0.8 * soaked;
        height += 0.00016 * (threads - 0.5) * soaked;
    }
    c.height = height;
    return c;
}

fn round_to(t: f32) -> f32 {
    return floor(t + 0.5);
}

// The laces and the tongue under them, up the middle of the front of a foot: adds them to `c`, and gives how high they stand.
fn laced(p: vec3f, x: f32, footprint: f32, c: ptr<function, Cloth>, color: vec3f) -> f32 {
    // how far up from the toes they've got, going back up the slope of the foot
    let up = (0.115 - p.z) * 0.8 + (p.y - 0.045) * 0.6;
    let there = band(up, 0.0, 0.085, 0.0015) * step(0.03, p.y) * step(p.z, 0.125);
    let tongue = there * (1.0 - smoothstep(0.0165, 0.0185, abs(x)));
    let rung = up / 0.013;
    let crossed = abs(fract(rung + 0.35 * x / 0.017) - 0.5) * 0.013;
    let lace = there * (1.0 - smoothstep(0.019, 0.02, abs(x))) * (1.0 - smoothstep(0.0024, 0.0032, crossed));
    let eyelet = there * (1.0 - smoothstep(0.0018, 0.0026, length(vec2f(abs(x) - 0.0205, crossed))));
    (*c).albedo = mix((*c).albedo * (1.0 - 0.45 * tongue), color, lace);
    (*c).albedo = mix((*c).albedo, vec3f(0.02), eyelet);
    (*c).roughness = mix((*c).roughness, 0.9, max(lace, tongue));
    return 0.0022 * lace - 0.001 * tongue;
}
