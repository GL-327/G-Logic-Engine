// Somewhere lit by rows of lamps across its ceiling (see `Room` in renderer.rs).
struct Room {
    // xyz its lowest corner, w how bright it is
    low: vec4f,
    // xyz its highest, at the ceiling, w how far apart its rows of lamps are
    high: vec4f,
    // rgb the colour of its light, w the z of one of the rows
    color: vec4f,
    // the cosine and sine of how far it's turned about y, and the x and z it's turned about. The rest of this is as it'd
    // stand unturned
    turn: vec4f,
};

struct Globals {
    view_proj: mat4x4f,
    inv_view_proj: mat4x4f,
    // the far shadow map's, then the middle and near one's, then the one looking straight down, then the one just in
    // front of the eye
    light_view_proj: array<mat4x4f, 5>,
    // last frame's, for what it left
    prev_view_proj: mat4x4f,
    camera_pos: vec4f,
    // xyz towards the sun, w intensity
    sun_dir: vec4f,
    // rgb sun color, w ambient strength
    sun_color: vec4f,
    // width, height, 1/width, 1/height
    screen: vec4f,
    // light count, time, surface is srgb, exposure
    params: vec4f,
    // the window the scene is scaled up to: width, height, 1/width, 1/height
    output: vec4f,
    // bloom, cascaded shadows, SSAO, screen-space reflections
    features: vec4f,
    // x: how far the exposure moves this frame towards what's metered
    adapt: vec4f,
    // x: how near anything's drawn, y: what's made of that and how far (see `on_screen`)
    depths: vec4f,
    // the sky's and the ground's light as nine spherical harmonic terms (see sky.rs)
    sky_light: array<vec4f, 9>,
    // how many rooms there are, and which the eye is in, plus one
    indoors: vec4f,
    rooms: array<Room, 32>,
};

@group(0) @binding(0) var<uniform> globals: Globals;
// the bones skinned meshes hang from, every one's in a row (see `Renderer::set_bones`)
@group(0) @binding(1) var<storage, read> bones: array<mat4x4f>;

// Where a place in the world comes on the screen. How deep it is is worked out from how far off it is and not by the matrix as well:
// a kilometre from the middle of the world the two are rounded so far apart that a sign 2 cm out from its wall flickers through it.
fn on_screen(world: vec3f) -> vec4f {
    var clip = globals.view_proj * vec4f(world, 1.0);
    clip.z = (clip.w - globals.depths.x) * globals.depths.y;
    return clip;
}

// Where a vertex of a skinned mesh is now: `p` taken through the bones it hangs from, from `first` on, going
// `weights` with the second and third. `p.w` is 0 for a direction.
fn skinned(first: u32, hangs: vec3u, weights: vec2f, p: vec4f) -> vec4f {
    var at = bones[first + hangs.x] * p * (1.0 - weights.x - weights.y);
    if weights.x > 0.0 {
        at += bones[first + hangs.y] * p * weights.x;
    }
    if weights.y > 0.0 {
        at += bones[first + (hangs.z & 0xffffu)] * p * weights.y;
    }
    return at;
}

// What a vertex's color is multiplied by: one of the eight tints before a figure's bones (see `Vertex::tinted`), or
// nothing for a mesh that isn't shared.
fn tint(first: u32, hangs: vec3u) -> vec3f {
    let slot = hangs.z >> 16u;
    if slot == 0u || slot > 8u {
        return vec3f(1.0);
    }
    return bones[first - 2u + (slot - 1u) / 4u][(slot - 1u) % 4u].rgb;
}

const PI: f32 = 3.14159265;

fn hash3(p: vec3f) -> f32 {
    var q = fract(p * 0.3183099 + vec3f(0.1, 0.2, 0.3));
    q *= 17.0;
    return fract(q.x * q.y * q.z * (q.x + q.y + q.z));
}

@group(0) @binding(2) var noise_tex: texture_3d<f32>;
@group(0) @binding(3) var noise_samp: sampler;
// the clear sky all round (see sky.rs)
@group(0) @binding(4) var sky_tex: texture_2d<f32>;

// what's printed on things, a layer each (see print.rs)
@group(0) @binding(5) var prints: texture_2d_array<f32>;
@group(0) @binding(6) var print_samp: sampler;

// Value noise: random numbers on a grid, eased between. The card blends the eight corners itself, so
// easing the place it's asked for gives the same curve as easing each blend.
fn noise3(p: vec3f) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    return textureSampleLevel(noise_tex, noise_samp, (i + u + 0.5) / 64.0, 0.0).r;
}

fn fbm(p: vec3f) -> f32 {
    var sum = 0.0;
    var amp = 0.5;
    var q = p;
    for (var i = 0; i < 5; i++) {
        sum += amp * noise3(q);
        q = q * 2.03 + vec3f(1.7, 9.2, 3.1);
        amp *= 0.5;
    }
    return sum;
}

// Three layers instead of five, scaled to come out as bright on average: for surfaces, which every
// pixel on screen pays for and where the last two can't be told from the grain drawn over them.
fn fbm3(p: vec3f) -> f32 {
    let q = p * 2.03 + vec3f(1.7, 9.2, 3.1);
    let r = q * 2.03 + vec3f(1.7, 9.2, 3.1);
    return (0.5 * noise3(p) + 0.25 * noise3(q) + 0.125 * noise3(r)) * 1.107;
}

fn world_from_depth(uv: vec2f, depth: f32) -> vec3f {
    let p = globals.inv_view_proj * vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0);
    return p.xyz / p.w;
}

fn fullscreen_position(i: u32) -> vec4f {
    let uv = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(uv * 2.0 - 1.0, 0.0, 1.0);
}

// What a white matte surface facing `n` sends back of the light from the sky and the ground.
fn sky_light(n: vec3f) -> vec3f {
    let s = globals.sky_light;
    let light = s[0].rgb * 0.282095
        + (s[1].rgb * n.y + s[2].rgb * n.z + s[3].rgb * n.x) * 0.488603
        + (s[4].rgb * n.x * n.y + s[5].rgb * n.y * n.z + s[7].rgb * n.x * n.z) * 1.092548
        + s[6].rgb * 0.315392 * (3.0 * n.z * n.z - 1.0)
        + s[8].rgb * 0.546274 * (n.x * n.x - n.y * n.y);
    return max(light * globals.sun_color.w, vec3f(0.0));
}

// The clear sky along `dir`, without the sun's disc or clouds, and the lit ground under the horizon.
fn clear_sky(dir: vec3f) -> vec3f {
    let d = normalize(dir);
    let elevation = asin(clamp(d.y, -1.0, 1.0));
    // the texture's rows under the horizon are dark, and the world's edge is seen through them: nothing is read from
    // below the horizon row, where the sky is painted as haze instead
    let v0 = sqrt(0.115 / (1.5707963 + 0.1));
    let v = max(sqrt(clamp((elevation + 0.1) / (1.5707963 + 0.1), 0.0, 1.0)), v0);
    let u = (atan2(d.z, d.x) + PI) / (2.0 * PI);
    let rows = f32(textureDimensions(sky_tex).y);
    let air = textureSampleLevel(sky_tex, noise_samp, vec2f(u, clamp(v, 0.5 / rows, 1.0 - 0.5 / rows)), 0.0).rgb * globals.sun_color.w;
    let ground = (sky_light(vec3f(0.0, 1.0, 0.0)) + globals.sun_color.rgb * globals.sun_dir.w * max(globals.sun_dir.y, 0.0) / PI) * 0.2;
    // far ground goes the colour of the haze at the horizon, not the dark of what's right underfoot, so where
    // the world ends there's no black line
    let at_horizon = textureSampleLevel(sky_tex, noise_samp, vec2f(u, clamp(v0, 0.5 / rows, 1.0 - 0.5 / rows)), 0.0).rgb * globals.sun_color.w;
    let far_ground = mix(ground, at_horizon, 0.7 * (1.0 - smoothstep(0.03, 0.4, -d.y)));
    return mix(far_ground, air, smoothstep(-0.1, -0.03, d.y));
}

// What's seen of a surface whose colour is `under` through blood `deep` mm deep. Light goes down through it, off what's
// under and back up, losing green and blue to haemoglobin within a few hundredths of a millimetre and red within one
// (25/mm at 540 nm, and over the red a screen shows, whose near end it still takes, about 2.2; whole blood); what the
// blood itself scatters back is a deep red (Kubelka-Munk). So it's scarlet and see-through where it's thin, crimson by a
// few tenths of a millimetre and near black where it's deep.
fn through_blood(under: vec3f, deep: f32) -> vec3f {
    let lets = exp(-2.0 * vec3f(2.2, 21.0, 24.0) * deep);
    return under * lets + vec3f(0.05, 0.0028, 0.0028) * (1.0 - lets);
}

// The same blood dried: matt, and browner and darker the more of it there is as the haemoglobin oxidises.
fn through_dried(under: vec3f, deep: f32) -> vec3f {
    let lets = exp(-2.0 * vec3f(3.0, 14.0, 18.0) * deep);
    return under * lets + vec3f(0.052, 0.017, 0.012) * (1.0 - lets);
}

const CLOUD_HEIGHT: f32 = 1500.0;

// How much fair-weather cumulus covers a point of their layer, drifting on a light breeze.
fn cloud_cover(p: vec2f, detailed: bool) -> f32 {
    let q = vec3f((p + vec2f(4.0, 1.5) * globals.params.y) / 700.0, 0.5);
    return smoothstep(0.55, 0.78, select(fbm3(q), fbm(q), detailed));
}

// The sky along `dir` as it's seen: the sun's disc, and clouds lit from above and through.
fn sky(dir: vec3f) -> vec3f {
    let d = normalize(dir);
    let sun = globals.sun_dir.xyz;
    let sunlight = globals.sun_color.rgb * globals.sun_dir.w;
    // the disc, half a degree across, held well under what the frame can store
    var color = clear_sky(d) + sunlight * smoothstep(0.99996, 0.99999, dot(d, sun)) * 2000.0;
    if d.y > 0.0 {
        let far = (CLOUD_HEIGHT - globals.camera_pos.y) / max(d.y, 0.02);
        let p = globals.camera_pos.xz + d.xz * far;
        let cover = cloud_cover(p, true) * smoothstep(0.02, 0.15, d.y);
        if cover > 0.0 {
            // how much cloud the sunlight came through to get here, and the bright edges looking towards the sun
            let through = cloud_cover(p + sun.xz / max(sun.y, 0.1) * 300.0, false);
            let forward = 1.0 + 1.5 * pow(max(dot(d, sun), 0.0), 6.0);
            let cloud = sunlight * (0.2 + 0.8 * exp(-3.0 * through)) * forward * 0.25 + sky_light(vec3f(0.0, 1.0, 0.0)) * 0.6;
            color = mix(color, cloud, cover * exp(-far / 30000.0));
        }
    }
    return color;
}

// How much sunlight gets through the clouds to `world`.
fn cloud_shade(world: vec3f) -> f32 {
    let sun = globals.sun_dir.xyz;
    return 1.0 - 0.7 * cloud_cover(world.xz + sun.xz * (CLOUD_HEIGHT - world.y) / max(sun.y, 0.1), false);
}

// A way across the floor, turned back by as much as the room's turned.
fn turned_back(r: Room, d: vec2f) -> vec2f {
    return d + vec2f((r.turn.x - 1.0) * d.x - r.turn.y * d.y, r.turn.y * d.x + (r.turn.x - 1.0) * d.y);
}

// Where in an unturned room `p` would be.
fn place_in(r: Room, p: vec2f) -> vec2f {
    let d = p - r.turn.zw;
    return p + vec2f((r.turn.x - 1.0) * d.x - r.turn.y * d.y, r.turn.y * d.x + (r.turn.x - 1.0) * d.y);
}

// How much of `p` is in a room: all of it inside, half at a wall's face or where one room opens into the next, none by the
// time it's through to a wall's other side.
fn room_share(r: Room, p: vec3f) -> f32 {
    if p.y < r.low.y - 0.15 || p.y > r.high.y + 0.05 {
        return 0.0;
    }
    let at = place_in(r, p.xz);
    let inside = min(at - r.low.xz, r.high.xz - at);
    return smoothstep(-0.25, 0.25, min(inside.x, inside.y));
}

// Which room a point is in, or -1.
fn room_at(p: vec3f) -> i32 {
    for (var i = 0; i < i32(globals.indoors.x); i++) {
        if room_share(globals.rooms[i], p) > 0.4 {
            return i;
        }
    }
    return -1;
}

// What a white matte surface at `p` facing `n` sends back of the lamps' light, and in w how much of it is indoors.
fn room_light(p: vec3f, n: vec3f) -> vec4f {
    var sum = vec4f(0.0);
    for (var i = 0u; i < u32(globals.indoors.x); i++) {
        let r = globals.rooms[i];
        let share = room_share(r, p);
        sum += vec4f(r.color.rgb * r.low.w, 1.0) * share;
    }
    if sum.w <= 0.0 {
        return vec4f(0.0);
    }
    // from all across the ceiling, so what faces up gets most; a pale floor and white shelving send a good half of it back up
    let way = mix(0.5, 1.0, 0.5 + 0.5 * n.y);
    return vec4f(sum.rgb / sum.w * way, min(sum.w * 2.0, 1.0));
}

// Half as wide as a row of lamps is, m, and how many times as bright as the ceiling's average.
const LAMP_HALF: f32 = 0.06;
const LAMP_BRIGHT: f32 = 9.0;

// What a room looks like from `p` along `dir`, for things that mirror it: pale ceiling and rows of lamps, goods and walls all
// round, the floor. `blur` is how rough the mirror is.
fn room_seen(p: vec3f, dir: vec3f, blur: f32) -> vec3f {
    let at = room_at(p);
    if at < 0 {
        return vec3f(0.0);
    }
    let r = globals.rooms[at];
    let light = r.color.rgb * r.low.w;
    let round_about = light * 0.26;
    if dir.y <= 0.0 {
        return mix(round_about, light * 0.42, smoothstep(0.0, 0.5, -dir.y));
    }
    let far = (r.high.y - p.y) / max(dir.y, 0.004);
    let off = abs(fract((place_in(r, p.xz).y + turned_back(r, dir.xz).y * far - r.color.w) / r.high.w + 0.5) - 0.5) * r.high.w;
    // a rough mirror spreads the row out and dims it by as much
    let half = LAMP_HALF + far * blur * blur * 1.6 + 0.002 * far;
    let lamp = LAMP_HALF / half * exp(-1.2 * off * off / (half * half));
    let ceiling = light * (0.3 + LAMP_BRIGHT * lamp);
    // the further along the ceiling is, the more stands in the way of it
    return mix(ceiling, round_about, smoothstep(10.0, 50.0, far));
}
