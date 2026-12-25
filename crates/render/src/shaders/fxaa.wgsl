@group(1) @binding(0) var ldr_tex: texture_2d<f32>;

// Edge anti-aliasing in the manner of FXAA 3.11: find edges by the contrast in brightness between a pixel and
// its neighbours, follow each along its length to see where it ends, and blend the pixel towards the far
// side of the edge by how far along it sits. Flat areas cost five reads. Chosen over temporal methods
// because it needs no motion vectors, which the renderer doesn't have (people are skinned on the card).

/// How far along an edge to look for its ends; longer edges are smoothed as if they ended here.
const SEARCH: i32 = 8;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return fullscreen_position(i);
}

fn load(c: vec2i) -> vec4f {
    return textureLoad(ldr_tex, clamp(c, vec2i(0), vec2i(globals.output.xy) - 1), 0);
}

// The brightness half way between a pixel and its neighbour across the edge, which is what a bilinear
// tap on the edge itself would read.
fn across(c: vec2i, step: vec2i) -> f32 {
    return 0.5 * (load(c).a + load(c + step).a);
}

// The picture is display-encoded; an sRGB surface encodes it again on write.
fn finish(color: vec3f) -> vec4f {
    if globals.params.z > 0.5 {
        return vec4f(select(pow((color + 0.055) / 1.055, vec3f(2.4)), color / 12.92, color <= vec3f(0.04045)), 1.0);
    }
    return vec4f(color, 1.0);
}

@fragment
fn fs_main(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let p = vec2i(pos.xy);
    let mid = load(p);
    if globals.adapt.z < 0.5 {
        return finish(mid.rgb);
    }
    let n = load(p + vec2i(0, -1)).a;
    let s = load(p + vec2i(0, 1)).a;
    let w = load(p + vec2i(-1, 0)).a;
    let e = load(p + vec2i(1, 0)).a;
    let lo = min(mid.a, min(min(n, s), min(w, e)));
    let hi = max(mid.a, max(max(n, s), max(w, e)));
    let range = hi - lo;
    // dark areas get a lower bar, since the eye sees more of a step there
    if range < max(0.0312, hi * 0.125) {
        return finish(mid.rgb);
    }

    let nw = load(p + vec2i(-1, -1)).a;
    let ne = load(p + vec2i(1, -1)).a;
    let sw = load(p + vec2i(-1, 1)).a;
    let se = load(p + vec2i(1, 1)).a;

    // a horizontal edge changes most from row to row
    let across_h = abs(0.25 * nw - 0.5 * n + 0.25 * ne) + 2.0 * abs(0.5 * w - mid.a + 0.5 * e) + abs(0.25 * sw - 0.5 * s + 0.25 * se);
    let across_v = abs(0.25 * nw - 0.5 * w + 0.25 * sw) + 2.0 * abs(0.5 * n - mid.a + 0.5 * s) + abs(0.25 * ne - 0.5 * e + 0.25 * se);
    let horizontal = across_h >= across_v;

    // the side of the pixel with the steeper step is the edge
    let before = select(w, n, horizontal);
    let after = select(e, s, horizontal);
    let toward_before = abs(before - mid.a) >= abs(after - mid.a);
    let side = select(1, -1, toward_before);
    let step = select(vec2i(side, 0), vec2i(0, side), horizontal);
    let along = select(vec2i(0, 1), vec2i(1, 0), horizontal);
    let neighbour = load(p + step);
    let average = 0.5 * (neighbour.a + mid.a);
    let enough = 0.25 * abs(neighbour.a - mid.a);

    var back = 0;
    var back_end = 0.0;
    for (var i = 1; i <= SEARCH; i++) {
        back = i;
        back_end = across(p - along * i, step) - average;
        if abs(back_end) >= enough {
            break;
        }
    }
    var forward = 0;
    var forward_end = 0.0;
    for (var i = 1; i <= SEARCH; i++) {
        forward = i;
        forward_end = across(p + along * i, step) - average;
        if abs(forward_end) >= enough {
            break;
        }
    }

    // only when the edge ends on the side that makes this pixel part of it; otherwise it is a thin line
    // crossing, and moving the pixel would smear it
    let nearer_back = back < forward;
    let end = select(forward_end, back_end, nearer_back);
    let fits = (end < 0.0) != (mid.a < average);
    var blend = select(0.0, 0.5 - f32(min(back, forward)) / f32(back + forward), fits);

    // single-pixel detail (a hair, a speck) has no edge to follow, so it is softened by how far it sticks out
    let around = (2.0 * (n + s + e + w) + nw + ne + sw + se) / 12.0;
    let lone = smoothstep(0.0, 1.0, clamp(abs(around - mid.a) / range, 0.0, 1.0));
    blend = max(blend, lone * lone * 0.75);

    return finish(mix(mid.rgb, neighbour.rgb, blend));
}
