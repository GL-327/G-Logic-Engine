// The same as ui.rs's.
const LETTER: u32 = 0x1e77e4u;
const ACROSS: u32 = 8u;
const DOWN: u32 = 5u;
const REACH: f32 = 0.36;

struct Quad {
    @location(0) rect: vec4f,
    @location(1) color: vec4f,
    @location(2) cells: vec2u,
    @location(3) along: vec2f,
};

struct Varying {
    @builtin(position) clip: vec4f,
    @location(0) at: vec2f,
    @location(1) @interpolate(flat) color: vec4f,
    @location(2) @interpolate(flat) cells: vec2u,
    // a letter's height, px
    @location(3) @interpolate(flat) tall: f32,
};

@vertex
fn vs_main(@builtin(vertex_index) i: u32, quad: Quad) -> Varying {
    let corner = vec2f(f32((i == 1u || i == 2u || i == 4u)), f32((i == 2u || i == 4u || i == 5u)));
    var px = quad.rect.xy + corner * quad.rect.zw;
    if quad.cells.y != LETTER && any(quad.along != vec2f(0.0)) {
        px = quad.rect.xy + quad.along * corner.x * quad.rect.z + vec2f(-quad.along.y, quad.along.x) * (corner.y - 0.5) * quad.rect.w;
    }
    var out: Varying;
    out.clip = vec4f(px.x * globals.output.z * 2.0 - 1.0, 1.0 - px.y * globals.output.w * 2.0, 0.0, 1.0);
    out.at = corner;
    out.color = quad.color;
    out.cells = quad.cells;
    out.tall = quad.along.x;
    return out;
}

@fragment
fn fs_main(in: Varying) -> @location(0) vec4f {
    if in.cells.y != LETTER {
        return in.color;
    }
    // how far from the pen's path, in letter heights, is kept in the print (see `letter_prints` in ui.rs)
    let slot = in.cells.x;
    let place = vec2f(f32(slot % ACROSS), f32(slot / ACROSS % DOWN));
    let at = (place + clamp(in.at, vec2f(0.02), vec2f(0.98))) / vec2f(f32(ACROSS), f32(DOWN));
    let off = (0.5 - textureSampleLevel(prints, print_samp, at, i32(slot / (ACROSS * DOWN)), 0.0).a) * REACH;
    let cover = clamp(0.5 - off * in.tall, 0.0, 1.0);
    return vec4f(in.color.rgb, in.color.a * cover);
}
