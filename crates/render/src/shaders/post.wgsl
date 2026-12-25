@group(1) @binding(0) var source_tex: texture_2d<f32>;
@group(1) @binding(1) var bloom_tex: texture_2d<f32>;
// the log of the picture's average brightness, metered (see `meter`)
@group(1) @binding(2) var meter_tex: texture_2d<f32>;

/// How many sizes of blur the bloom adds up.
const BLOOM_LEVELS: f32 = 5.0;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return fullscreen_position(i);
}

// Narkowicz ACES fit.
fn aces(x: vec3f) -> vec3f {
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3f(0.0), vec3f(1.0));
}

fn texel(c: vec2i) -> vec3f {
    return textureLoad(source_tex, clamp(c, vec2i(0), vec2i(globals.screen.xy) - 1), 0).rgb;
}

// ACES on each channel alone pushes saturated sunlit colours (sandstone, brick) towards yellow and clips the brightest
// channel first; a third of the way to tone-mapping the brightness only keeps their hue.
fn tone_map(lit: vec3f, exposure: f32) -> vec3f {
    let exposed = lit * exposure;
    let bright = max(luminance(exposed), 1e-5);
    return mix(aces(exposed), min(exposed * aces(vec3f(bright)).r / bright, vec3f(1.0)), 0.35);
}

// The scene may be drawn at another size than the window (see `Renderer::set_render_scale`). Each pixel is a tent of
// the texels round it, a pixel wide each way, or a texel where texels are bigger, which is the bilinear blend of
// scaling up. Drawn twice as fine, the plain average of the four texels under a pixel lets through nine times what a
// tent does of the detail too fine for the window, which is what crawls as the view moves. Each texel is tone-mapped
// before it's weighed, since it's the mapped picture whose edges should blend: averaged first, half of something
// brighter than white is still white, and its edge stays as stepped as it was drawn.
fn scene(pos: vec2f, exposure: f32, scattered: vec3f) -> vec3f {
    let texels = globals.screen.xy * globals.output.zw;
    let reach = max(texels, vec2f(1.0));
    let middle = pos * texels;
    let first = vec2i(ceil(middle - reach - 0.5));
    let last = vec2i(floor(middle + reach - 0.5));
    var sum = vec3f(0.0);
    var weight = 0.0;
    for (var y = first.y; y <= last.y; y++) {
        for (var x = first.x; x <= last.x; x++) {
            let off = abs(vec2f(f32(x), f32(y)) + 0.5 - middle) / reach;
            let w = max(1.0 - off.x, 0.0) * max(1.0 - off.y, 0.0);
            if w > 0.0 {
                sum += tone_map(texel(vec2i(x, y)) + scattered, exposure) * w;
                weight += w;
            }
        }
    }
    return sum / weight;
}

fn bloom(pos: vec2f) -> vec3f {
    let size = vec2i(textureDimensions(bloom_tex, 0));
    let p = clamp(pos * vec2f(size) - 0.5, vec2f(0.0), vec2f(size - 1));
    let c = vec2i(floor(p));
    let f = fract(p);
    let a = textureLoad(bloom_tex, c, 0).rgb;
    let b = textureLoad(bloom_tex, min(c + vec2i(1, 0), size - 1), 0).rgb;
    let d = textureLoad(bloom_tex, min(c + vec2i(0, 1), size - 1), 0).rgb;
    let e = textureLoad(bloom_tex, min(c + vec2i(1, 1), size - 1), 0).rgb;
    return mix(mix(a, b, f.x), mix(d, e, f.x), f.y);
}

@fragment
fn fs_main(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let uv = pos.xy * globals.output.zw;
    // the eye opens up in the dark and closes down in sunshine, but only part of the way
    let average = exp(textureLoad(meter_tex, vec2i(0), 0).r);
    let auto_exp = clamp(pow(0.18 / max(average, 1e-4), 0.8), 0.25, 12.0);
    let exposure = globals.params.w * select(1.0, auto_exp, globals.adapt.y > 0.5);
    var scattered = vec3f(0.0);
    if globals.features.x > 0.5 {
        scattered = bloom(uv) / BLOOM_LEVELS * 0.065;
    }
    var color = scene(pos.xy, exposure, scattered);

    color *= 1.0 - 0.35 * pow(length(uv - 0.5) * 1.3, 2.5);

    // written display-encoded so `fxaa` can judge edges by what the eye sees; it undoes this for an sRGB surface
    color = max(color, vec3f(0.0));
    if globals.params.z > 0.5 {
        color = select(1.055 * pow(color, vec3f(1.0 / 2.4)) - 0.055, color * 12.92, color <= vec3f(0.0031308));
    } else {
        color = pow(color, vec3f(1.0 / 2.2));
    }
    // dithered by up to half a step of the eight bits it's kept in, which is all it takes to break up banding. Added
    // to the light before encoding, as it was, the same noise spread sunlit skin by about two steps and shade by four
    // or five, which read as grain
    color += (hash3(vec3f(pos.xy, fract(globals.params.y) * 100.0)) - 0.5) / 255.0;
    return vec4f(color, luminance(color));
}

fn sample_source(uv: vec2f) -> vec3f {
    let size = vec2i(textureDimensions(source_tex, 0));
    let p = clamp(uv * vec2f(size) - 0.5, vec2f(0.0), vec2f(size - 1));
    let at = vec2i(floor(p));
    let f = fract(p);
    let a = textureLoad(source_tex, at, 0).rgb;
    let b = textureLoad(source_tex, min(at + vec2i(1, 0), size - 1), 0).rgb;
    let c = textureLoad(source_tex, min(at + vec2i(0, 1), size - 1), 0).rgb;
    let d = textureLoad(source_tex, min(at + vec2i(1, 1), size - 1), 0).rgb;
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

fn luminance(c: vec3f) -> f32 {
    return dot(c, vec3f(0.2126, 0.7152, 0.0722));
}

fn bright_pass(c: vec3f) -> vec3f {
    let threshold = 1.05;
    let knee = 0.5;
    let br = max(c.r, max(c.g, c.b));
    let soft = br - threshold + knee;
    let rq = clamp(soft, 0.0, 2.0 * knee);
    let weight = max(rq * rq / (4.0 * knee + 1e-5), br - threshold) / max(br, 1e-5);
    return c * max(weight, 0.0);
}

// Half the window's size, or the scene's if it's drawn smaller: the texels under each, every one weighted down by its
// brightness, so one blazing pixel (the sun in a puddle, a spark) can't flicker the whole bloom, with soft-knee
// bright-pass. A scene drawn finer than the window has more than two each way under every one.
@fragment
fn downsample_first(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let size = vec2i(textureDimensions(source_tex, 0));
    let block = size / max(vec2i(min(globals.screen.xy, globals.output.xy)) / 2, vec2i(1));
    let at = vec2i(pos.xy) * block;
    var sum = vec3f(0.0);
    var weight = 0.0;
    for (var y = 0; y < block.y; y++) {
        for (var x = 0; x < block.x; x++) {
            let c = textureLoad(source_tex, min(at + vec2i(x, y), size - 1), 0).rgb;
            let w = 1.0 / (1.0 + luminance(c));
            sum += c * w;
            weight += w;
        }
    }
    return vec4f(bright_pass(sum / weight), 1.0);
}

@fragment
fn downsample(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let at = vec2i(pos.xy) * 2;
    let size = vec2i(textureDimensions(source_tex, 0));
    var sum = vec3f(0.0);
    for (var i = 0; i < 4; i++) {
        sum += textureLoad(source_tex, min(at + vec2i(i % 2, i / 2), size - 1), 0).rgb;
    }
    return vec4f(sum * 0.25, 1.0);
}

@fragment
fn upsample(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let size = vec2f(textureDimensions(source_tex, 0));
    let uv = pos.xy / (size * 2.0);
    let d = 1.0 / size;
    var sum = sample_source(uv) * 4.0;
    sum += (sample_source(uv + vec2f(-d.x, 0.0)) + sample_source(uv + vec2f(d.x, 0.0))
          + sample_source(uv + vec2f(0.0, -d.y)) + sample_source(uv + vec2f(0.0, d.y))) * 2.0;
    sum += sample_source(uv + vec2f(-d.x, -d.y)) + sample_source(uv + vec2f(d.x, -d.y))
         + sample_source(uv + vec2f(-d.x, d.y)) + sample_source(uv + vec2f(d.x, d.y));
    return vec4f(sum / 16.0, 1.0);
}

// The exposure meter's samples each way (`METER_GRID` in renderer.rs).
const METER_GRID: i32 = 48;

// The log of the picture's brightness summed along one row of the meter's samples, the middle counting for more, and
// what the row weighs in all. A pixel to a row, so the card works them out side by side: one pixel doing them all
// waited on each sample in turn.
@fragment
fn meter_rows(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let size = vec2i(textureDimensions(source_tex, 0));
    let iy = i32(pos.x);
    var sum = 0.0;
    var weight = 0.0;
    for (var ix = 0; ix < METER_GRID; ix++) {
        let uv = (vec2f(f32(ix), f32(iy)) + 0.5) / f32(METER_GRID);
        let c = clamp(vec2i(uv * vec2f(size)), vec2i(0), size - 1);
        let w = 1.0 - 0.6 * length(uv - 0.5) * 1.41;
        let lum = luminance(textureLoad(source_tex, c, 0).rgb);
        sum += log(max(lum, 1e-4)) * w;
        weight += w;
    }
    return vec4f(sum, weight, 0.0, 0.0);
}

// The log of the picture's average brightness, from its rows, blended into what was metered before so the eye takes
// about a second to adjust.
@fragment
fn meter(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    var sum = 0.0;
    var weight = 0.0;
    for (var iy = 0; iy < METER_GRID; iy++) {
        let row = textureLoad(source_tex, vec2i(iy, 0), 0);
        sum += row.x;
        weight += row.y;
    }
    return vec4f(sum / weight, 0.0, 0.0, globals.adapt.x);
}
