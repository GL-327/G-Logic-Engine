struct Instance {
    // xyz position, w radius
    @location(0) pos_size: vec4f,
    // xyz velocity, w softness (0 = hard droplet, 1 = mist)
    @location(1) velocity: vec4f,
    @location(2) color: vec4f,
};

// the scene's depth, for fading puffs out where they run into something
@group(1) @binding(0) var depth_tex: texture_depth_2d;

// How much of a flash, ring or orb adds to what's behind it instead of covering it.
const ADDITIVE: f32 = 0.8;

// A tongue of flame is this many times taller than it is wide (half-height over half-width).
const FLAME_STRETCH: f32 = 2.6;

struct VertexOut {
    @builtin(position) clip: vec4f,
    @location(0) uv: vec2f,
    @location(1) color: vec4f,
    @location(2) softness: f32,
    @location(3) seed: vec3f,
    // where its middle is and how far it reaches, to put a point on its face in the world
    @location(4) center: vec4f,
    @location(5) right: vec3f,
    @location(6) up: vec3f,
    // for a length of a stream: half its straight part, in its own radii, and its radius in pixels
    @location(7) @interpolate(flat) span: f32,
    @location(8) @interpolate(flat) pixels: f32,
};

// For a length of a stream whose softness is -1 less how near it is to breaking up (0 to 1): how far the ripple on
// it has grown, as a share of its radius, and how many radii out its bulges stand. Surface tension grows the ripple
// e-fold in each tenth of the time the column holds (Rayleigh-Plateau; see `breakup_time`), so it shows only towards
// the end, and the bulges are as much wider as the necks are thinner, for the same blood in each wavelength.
fn beads(softness: f32) -> vec2f {
    let grown = exp(10.0 * (clamp(-softness - 1.0, 0.0, 1.0) - 1.0));
    return vec2f(grown, (1.0 + grown) * inverseSqrt(1.0 + 0.5 * grown * grown));
}

@vertex
fn vs_main(@builtin(vertex_index) vi: u32, inst: Instance) -> VertexOut {
    var corners = array<vec2f, 6>(
        vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0),
        vec2f(-1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, 1.0),
    );
    let corner = corners[vi];
    let center = inst.pos_size.xyz;
    let size = inst.pos_size.w;
    let softness = inst.velocity.w;
    let to_cam = normalize(globals.camera_pos.xyz - center);

    // stretched along screen-space velocity by how far it goes while a 1/250 s shutter's open
    let along = inst.velocity.xyz - to_cam * dot(inst.velocity.xyz, to_cam);
    let speed = length(along);
    var up = normalize(cross(to_cam, vec3f(0.31, 0.0, 0.95)));
    if speed > select(0.05, 1e-5, softness < -0.5) {
        up = along / speed;
    }
    let side = normalize(cross(up, to_cam));

    let vp = globals.view_proj;
    let pixel = 2.0 * (vp * vec4f(center, 1.0)).w / (length(vec3f(vp[0][1], vp[1][1], vp[2][1])) * globals.screen.y);
    var reach = size;
    var wide = size;
    var span = 0.0;
    var pixels = 0.0;
    var alpha_scale = 1.0;
    if softness < -0.5 {
        // a length of a stream of blood: `velocity` is the way from one end of it to the other, and it's a tube with
        // round ends. It's never drawn thinner than a pixel and a half, or a thread seen from across a room breaks
        // into dashes: it's drawn fainter instead.
        let radius = max(size, 0.75 * pixel);
        alpha_scale = pow(size / radius, 0.6);
        pixels = radius / pixel;
        span = 0.5 * speed / radius;
        // room for its ripples to swell to
        wide = radius * beads(softness).y * 1.6;
        reach = 0.5 * speed + wide;
    } else if softness < 0.0 {
        // a drop of blood, no smaller than a pixel across for the same reason
        wide = max(size, 0.6 * pixel);
        reach = wide + speed * 0.002;
        pixels = wide / pixel;
        // smeared as it is while the shutter's open, it's still nearly solid: seen through, it went the colour of the sky
        alpha_scale = pow(size / wide, 1.2) * pow(wide / reach, 0.1) * smoothstep(0.05, 0.25, distance(globals.camera_pos.xyz, center));
    } else if softness < 1.5 {
        let mist = clamp(softness, 0.0, 1.0);
        reach = size + speed * mix(0.002, 0.005, mist);
        let hard = pow(max(size / reach, 1e-4), 0.35) * smoothstep(0.08, 0.4, distance(globals.camera_pos.xyz, center));
        alpha_scale = mix(hard, 1.0, mist);
    } else if softness >= 7.5 && softness < 8.0 {
        pixels = size / pixel;
    } else if softness >= 8.0 && softness < 9.0 {
        // a tongue of flame: taller than wide, standing along its velocity
        reach = size * FLAME_STRETCH;
    } else if softness >= 2.5 && softness < 3.5 {
        // Muzzle flash / starburst stretched along velocity
        reach = size * (1.0 + clamp(speed * 0.05, 0.0, 1.6));
    }
    let world = center + side * corner.x * wide + up * corner.y * reach;

    var out: VertexOut;
    out.clip = on_screen(world);
    out.uv = corner;
    out.color = inst.color;
    out.color.a *= alpha_scale;
    out.softness = softness;
    out.seed = center * 0.43 + inst.velocity.xyz * 0.17;
    if softness < -0.5 {
        // a stream is as solid as blood is, and says where along it this is instead
        out.color.a = alpha_scale;
        out.seed = vec3f(inst.color.a, 0.0, 0.0);
    }
    out.center = vec4f(center, size);
    out.right = side;
    out.up = up;
    out.span = span;
    out.pixels = pixels;
    return out;
}

// Blood in the air at `at`, `through` mm of it to look through where its surface faces `n`: what light gets through it and
// back, dark where it's thick and scarlet where it's thin, the sky mirrored in it by Fresnel (blood's index is about 1.35,
// so 2% face on), and the sun's glint spread over the turn its surface takes across a pixel (`turns`, radians), since
// anything sharper falls between pixels. `colour` says whether it's from an artery or a vein.
fn wet_blood(colour: vec3f, through: f32, n: vec3f, to_cam: vec3f, at: vec3f, turns: f32) -> vec3f {
    let sun = globals.sun_dir.xyz;
    // in a room it's lit by the lamps and mirrors them instead
    let lamps = room_light(at, n);
    let sunlight = globals.sun_color.rgb * globals.sun_dir.w * cloud_shade(at) * (1.0 - lamps.w);
    let nv = clamp(dot(n, to_cam), 0.0, 1.0);
    let mirror = 0.02 + 0.98 * pow(1.0 - nv, 5.0);
    let h = normalize(sun + to_cam);
    let a2 = pow(clamp(turns, 0.05, 1.0), 2.0);
    let nh = max(dot(n, h), 0.0);
    let spread = nh * nh * (a2 - 1.0) + 1.0;
    let sheen = 0.02 + 0.98 * pow(1.0 - max(dot(to_cam, h), 0.0), 5.0);
    let glint = a2 / (PI * spread * spread) * sheen / (4.0 * max(nv, 0.1)) * max(dot(n, sun), 0.0) * sunlight;
    // light comes into it from all round, the far side as well, and most of what comes out has only been through the skin of
    // it: a drop's lit red right through where a pool's black (estimates)
    let body = through_blood(vec3f(0.62), min(through * 0.5, 0.3 + 0.05 * through)) * vec3f(colour.r / 0.16, 1.0, 1.0);
    let round = mix(0.5 * (sky_light(n) + sky_light(-to_cam)), lamps.rgb, lamps.w);
    let light = round + sunlight * (0.3 + 0.7 * max(dot(n, sun), 0.0)) / PI;
    let away = reflect(-to_cam, n);
    let mirrored = mix(clear_sky(away), room_seen(at, away, 0.1), lamps.w);
    return body * light * (1.0 - mirror) + mirrored * mirror + glint;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4f {
    if in.softness < -0.5 {
        // a length of a stream. Across it, and along it from its middle out past its straight part into the round
        // end, in its radii
        var bead = beads(in.softness);
        let x = in.uv.x * bead.y;
        let along = in.uv.y * (in.span + bead.y);
        let past = max(abs(along) - in.span, 0.0);
        // its necks are finer than a pixel from across a room, where they'd break it into dashes
        bead.x *= smoothstep(1.0, 3.5, in.pixels);
        // it necks between its points, so each swells into the drop it will be
        // (on past its ends, so where two lengths overlap both are the same thickness)
        let t = 0.5 + 0.5 * along / max(in.span, 1e-3);
        let norm = inverseSqrt(1.0 + 0.5 * bead.x * bead.x);
        // Where this is along the whole stream, in points, which its ripples go with. It leaves a ragged end in surges, so
        // it's never the same thickness for long, and it's no round rod but a ribbon that turns over as it goes, seen now
        // broadside and now edge on.
        let place = in.seed.x - 1.0 + t;
        // Where its points are nearer together than it's thick only the slow changes show.
        let fine = smoothstep(0.7, 2.5, in.span);
        let swollen = 1.0 + 0.5 * (noise3(vec3f(place * 0.11, 4.3, 1.7)) - 0.5) + fine * (0.6 * (noise3(vec3f(place * 0.6, 4.3, 1.7)) - 0.5) + 0.35 * (noise3(vec3f(place * 1.9, 9.1, 6.2)) - 0.5));
        let turned = 0.78 + 0.3 * sin(place * mix(0.12, 0.8, fine) + 5.0 * noise3(vec3f(place * 0.05, 2.9, 8.8)));
        let girth = (1.0 + bead.x * cos(6.2832 * t)) * norm * swollen * turned;
        let d = length(vec2f(x, past)) / girth;
        if d > 1.0 {
            discard;
        }
        // shaded as the tube it's a length of, round ends and all, so nothing shows where one length lies over the
        // next; where it swells or necks its surface leans along it
        let across = clamp(x / girth, -1.0, 1.0);
        let lean = bead.x * norm * 3.1416 * sin(6.2832 * t) / max(in.span, 1e-3) + 0.6 * (noise3(vec3f(place * mix(0.2, 2.3, fine), 7.7, across)) - 0.5);
        let to_cam = normalize(globals.camera_pos.xyz - in.center.xyz);
        let n = normalize(in.right * across + in.up * lean + to_cam * sqrt(1.0 - across * across));
        // how far through it the eye looks, mm: a ribbon's as much thicker edge on as it's narrower
        let through = 2000.0 * in.center.w * sqrt(1.0 - across * across) * swollen / turned;
        // its edge a pixel soft, however near
        let soft = min(0.25, 1.0 / max(in.pixels, 1.0));
        let alpha = in.color.a * (1.0 - smoothstep(1.0 - soft, 1.0, d));
        return vec4f(wet_blood(in.color.rgb, through, n, to_cam, in.center.xyz, 1.0 / in.pixels) * alpha, alpha);
    }
    let r2 = dot(in.uv, in.uv);
    if r2 > 1.0 {
        discard;
    }
    let r = sqrt(r2);
    let s = in.softness;
    if s < 0.0 {
        let to_cam = normalize(globals.camera_pos.xyz - in.center.xyz);
        let z = sqrt(1.0 - r2);
        let n = normalize(in.right * in.uv.x + in.up * in.uv.y + to_cam * z);
        let alpha = in.color.a * (1.0 - smoothstep(1.0 - min(0.4, 1.0 / in.pixels), 1.0, r));
        return vec4f(wet_blood(in.color.rgb, 2000.0 * in.center.w * z, n, to_cam, in.center.xyz, 1.0 / in.pixels) * alpha, alpha);
    }

    // 1.5 <= softness < 2.5: Shockwave ring
    if s >= 1.5 && s < 2.5 {
        let t = clamp(s - 1.5, 0.0, 1.0);
        let ring_r = 0.65 + 0.3 * t;
        let width = mix(0.085, 0.038, t);
        let d = abs(r - ring_r);
        let ring = exp(-(d * d) / (width * width)) * smoothstep(1.0, 0.88, r);
        let angle = atan2(in.uv.y, in.uv.x);
        let ripple = 0.8 + 0.4 * fbm(vec3f(cos(angle) * 2.0, sin(angle) * 2.0, globals.params.y * 2.5) + in.seed);
        let core_w = pow(max(ring, 1e-5), 3.0);
        let peak = max(in.color.r, max(in.color.g, in.color.b));
        let col = mix(in.color.rgb, vec3f(peak), core_w * 0.55) * (1.8 * ripple + 2.6 * core_w);
        let alpha = clamp(in.color.a * ring * (1.0 - 0.35 * t), 0.0, 1.0);
        return vec4f(col * alpha, alpha * (1.0 - ADDITIVE));
    }

    // 2.5 <= softness < 3.5: Muzzle flash / Starburst
    if s >= 2.5 && s < 3.5 {
        let t = clamp(s - 2.5, 0.0, 1.0);
        let angle = atan2(in.uv.y, in.uv.x);
        let rays1 = pow(max(0.5 + 0.5 * cos(angle * 6.0 + in.seed.x * 6.28), 1e-5), 3.0);
        let rays2 = pow(max(0.5 + 0.5 * cos(angle * 10.0 - in.seed.y * 6.28), 1e-5), 5.0);
        let axial = exp(-abs(in.uv.x) * 4.5) * smoothstep(-0.2, 0.9, in.uv.y + 0.3);
        let burst = exp(-r * mix(3.2, 4.8, t)) * (0.45 + 0.85 * rays1 + 0.65 * rays2) + axial * 0.9;
        let turb = 0.75 + 0.5 * fbm(vec3f(in.uv * 4.0, globals.params.y * 8.0) + in.seed);
        let core = exp(-r2 * 10.0);
        let intensity = (burst * turb + core * 2.2) * (1.0 - 0.5 * t);
        let col = mix(in.color.rgb * 2.2, vec3f(1.0, 0.96, 0.85) * 4.5, clamp(core + burst * 0.35, 0.0, 1.0));
        let alpha = clamp(in.color.a * intensity * smoothstep(1.0, 0.7, r), 0.0, 1.0);
        return vec4f(col * alpha, alpha * (1.0 - ADDITIVE));
    }

    // 3.5 <= softness < 4.5: Slash Crescent / Dismantle Wave
    if s >= 3.5 && s < 4.5 {
        let t = clamp(s - 3.5, 0.0, 1.0);
        let arc_y = 0.42 - 0.82 * (in.uv.x * in.uv.x);
        let tip_taper = smoothstep(0.95, 0.15, abs(in.uv.x));
        let half_thick = mix(0.065, 0.025, t) * (0.25 + 0.75 * tip_taper);
        let dy = in.uv.y - arc_y;
        let front_falloff = exp(-max(dy, 0.0) / max(half_thick * 0.45, 0.005));
        let back_falloff = exp(-max(-dy, 0.0) / max(half_thick * 1.8, 0.01));
        let arc_mask = select(back_falloff, front_falloff, dy >= 0.0) * tip_taper;
        let core = exp(-(dy * dy) / max(half_thick * half_thick * 0.14, 1e-5)) * tip_taper;
        let crackle = 0.8 + 0.4 * fbm(vec3f(in.uv * 6.0, globals.params.y * 12.0) + in.seed);
        let glow = arc_mask * crackle;
        let col = in.color.rgb * (2.2 * glow) + vec3f(1.0, 0.98, 0.95) * (4.5 * core);
        let alpha = clamp(in.color.a * max(glow, core) * smoothstep(1.0, 0.88, r), 0.0, 1.0);
        return vec4f(col * alpha, alpha * (1.0 - ADDITIVE));
    }

    // 4.5 <= softness <= 6.5: Cursed Energy Orb / Vortex (Blue, Red, Hollow Purple)
    if s >= 4.5 && s <= 6.5 {
        let phase = clamp(s - 4.5, 0.0, 2.0);
        let z = sqrt(max(1.0 - r2, 0.0));
        let n = vec3f(in.uv, z);
        let fresnel = pow(max(1.0 - z, 1e-5), 2.4);
        let time = globals.params.y * (2.2 + 0.6 * phase);
        let ang = time + (1.0 - z) * (2.5 + phase);
        let cs = cos(ang);
        let sn = sin(ang);
        let swirled = vec3f(n.x * cs - n.y * sn, n.x * sn + n.y * cs, n.z);
        let plasma = fbm(swirled * 3.2 + vec3f(0.0, 0.0, time * 0.4) + in.seed);
        let ridge = 1.0 - abs(fbm(swirled * 6.5 - vec3f(time * 0.6, time * 0.3, 0.0) + in.seed * 1.7) * 2.0 - 1.0);
        let lightning = pow(max(ridge, 1e-5), 5.0);
        let core = pow(max(z, 1e-5), 3.0);
        let outer_aura = exp(-max(r - 0.75, 0.0) * 6.0) * smoothstep(1.0, 0.85, r);
        let peak = max(in.color.r, max(in.color.g, in.color.b));
        let hot_core = mix(in.color.rgb, vec3f(peak), clamp(0.65 * core + 0.45 * lightning, 0.0, 1.0));
        let col = (in.color.rgb * (1.2 + 2.5 * fresnel + 1.5 * plasma) + hot_core * (2.5 * lightning + 1.8 * core)) * outer_aura;
        let energy = 0.55 * plasma + 1.8 * lightning + 2.2 * fresnel + 1.4 * core;
        let alpha = clamp(in.color.a * clamp(energy * 0.65 + z * 0.4, 0.0, 1.0) * smoothstep(1.0, 0.86, r), 0.0, 1.0);
        return vec4f(col * alpha, alpha * (1.0 - ADDITIVE));
    }

    // 8 <= softness < 9: a tongue of flame, 8 plus how far through its life it is. Its shape and the noise that tears it are
    // fixed in the world and stream up it at about the speed flames rise, so tongues side by side tear alike and a pool
    // reads as one fire, and each tongue's edge is cut by the noise more the higher up it is, so it breaks off in flecks.
    if s >= 8.0 && s < 9.0 {
        let age = clamp(s - 8.0, 0.0, 1.0);
        let y = 0.5 + 0.5 * in.uv.y;
        let at = in.center.xyz + in.right * in.uv.x * in.center.w + in.up * in.uv.y * in.center.w * FLAME_STRETCH;
        let time = globals.params.y;
        let stream = vec3f(0.0, time * 2.6, 0.0);
        let rough = fbm(vec3f(at.x * 7.0, at.y * 5.0, at.z * 7.0) - stream * 2.0);
        let swirl = noise3(vec3f(at.x * 3.0, at.y * 2.0, at.z * 3.0) - stream);
        let flecks = fbm(vec3f(at.x * 11.0, at.y * 9.0, at.z * 11.0) - stream * 3.2);
        // thin where it starts, swelling in the first third, then narrowing to its tip
        let width = pow(max(1.0 - y, 0.0), 0.9) * (0.3 + 0.7 * smoothstep(0.0, 0.3, y));
        let sway = (swirl - 0.5) * 1.3 * y;
        let torn = (rough - 0.5) * (0.4 + 1.6 * y);
        let inside = width + torn - abs(in.uv.x - sway);
        var body = smoothstep(0.0, 0.5, inside);
        // the top comes apart into pieces, and the bottom of it stays whole
        body *= smoothstep(0.3, 0.55, flecks + (1.0 - y) * 1.1 - 0.35 * age);
        body *= smoothstep(0.0, 0.06, y);
        let heat = clamp((1.0 - 0.9 * y) * (1.0 - 0.6 * age) + 0.3 * body * body, 0.0, 1.0);
        let blue = smoothstep(0.3, 0.02, y) * (1.0 - age);
        var col = mix(vec3f(1.5, 0.26, 0.03), vec3f(2.4, 1.2, 0.2), smoothstep(0.2, 0.85, heat));
        col = mix(col, vec3f(0.25, 0.5, 2.6), blue * 0.95) * in.color.rgb;
        // seen through at the edges, solid in the middle of it
        let alpha = clamp(in.color.a * 0.75 * body * (0.3 + 0.7 * smoothstep(0.0, 0.6, inside)), 0.0, 1.0);
        return vec4f(col * alpha, alpha * (1.0 - 0.8));
    }

    // 7.5 <= softness < 8: blood flung out as a mist. Close to, it's specks of all sizes with hardly anything between them,
    // and only from further off, where they're finer than a pixel, do they run together into a haze. Its colour's red says
    // which it is, for its own specks to go with it.
    if s >= 7.5 && s < 8.0 {
        let thick = (1.0 - r2) * (1.0 - r2);
        var seen = 0.0;
        for (var k = 0; k < 3; k++) {
            let cells = array<f32, 3>(17.0, 31.0, 57.0)[k];
            let at = in.uv * cells + vec2f(in.color.r * 91.7 + f32(k) * 17.3, in.color.r * 53.1);
            let cell = floor(at);
            let r = vec3f(hash3(vec3f(cell, 1.0)), hash3(vec3f(cell, 5.0)), hash3(vec3f(cell, 9.0)));
            let off = length(at - cell - 0.5 - (r.xy - 0.5) * 0.6);
            let wide = 0.04 + 0.14 * r.z * r.z;
            let blur = max(cells / max(in.pixels, 1.0), 0.02);
            let speck = (1.0 - smoothstep(wide - 0.5 * blur, wide + 0.5 * blur, off)) * min(1.0, 4.0 * wide * wide / (blur * blur));
            seen = max(seen, speck * step(fract(r.x * 7.13), 1.1 * thick));
        }
        let to_cam = normalize(globals.camera_pos.xyz - in.center.xyz);
        let alpha = clamp(in.color.a * (4.5 * seen + 0.3 * thick), 0.0, 1.0);
        return vec4f(wet_blood(vec3f(0.16, 0.0, 0.0), 0.9, to_cam, to_cam, in.center.xyz, 1.0) * alpha, alpha);
    }

    // 6.6 < softness < 7.5: air bent round something, a faint shell of ripples that's brightest at its rim
    if s > 6.6 && s < 7.5 {
        let z = sqrt(max(1.0 - r2, 0.0));
        let rim = pow(1.0 - z, 2.0);
        let t = globals.params.y;
        // thin bright lines where the swirling noise crosses a level, like light through disturbed air or the shimmer on a
        // pool's floor, wherever the shell is edge on to the eye and faintly across its face
        let swirl = fbm(vec3f(in.uv * 3.2, t * 0.7) + in.seed);
        let lines = pow(1.0 - abs(2.0 * fract(swirl * 2.5) - 1.0), 3.0);
        let shell = (0.1 + 0.9 * rim) * (0.4 + 0.6 * lines) * smoothstep(1.0, 0.88, r);
        let alpha = clamp(in.color.a * shell, 0.0, 1.0);
        return vec4f(in.color.rgb * alpha * 1.6, alpha * (1.0 - ADDITIVE));
    }

    // softness < 1.5: standard droplet (0.0) to smoke/mist (1.0)
    let mist = clamp(s, 0.0, 1.0);
    // a puff is a ball: the face this pixel shows is turned by how far it is from the middle
    let z = sqrt(max(1.0 - r2, 0.0));
    let to_cam = normalize(globals.camera_pos.xyz - in.center.xyz);
    let n = normalize(in.right * in.uv.x + in.up * in.uv.y + to_cam * z);
    let sun = globals.sun_dir.xyz;
    let lamps = room_light(in.center.xyz, vec3f(0.0, 1.0, 0.0));
    let sunlight = globals.sun_color.rgb * globals.sun_dir.w * cloud_shade(in.center.xyz) * (1.0 - lamps.w);
    // smoke is thick, so the sun reaches only a little way in (wrapped diffuse), and it lights the far side of a
    // thin puff from behind
    let wrap = clamp((dot(n, sun) + 0.5) / 1.5, 0.0, 1.0);
    let behind = pow(max(dot(-to_cam, sun), 0.0), 4.0) * (1.0 - z);
    let lit = mix(mix(sky_light(vec3f(0.0, 1.0, 0.0)), lamps.rgb, lamps.w) + sunlight * 0.25, mix(sky_light(n), lamps.rgb, lamps.w) + sunlight * (0.5 * wrap + 0.8 * behind) / PI * 2.0, mist);
    let glint = pow(clamp(1.0 - length(in.uv - vec2f(-0.3, 0.35)) * 1.8, 1e-5, 1.0), 8.0) * 0.6 * lit;
    let gas = 0.7 + 0.7 * fbm(vec3f(in.uv * 2.8, globals.params.y * 0.7) + in.seed);
    // only what's given a color brighter than white shines by itself, hottest in the middle: sparks, embers
    let hot = max(max(in.color.r, max(in.color.g, in.color.b)) - 1.0, 0.0);
    let core = pow(max(1.0 - r2, 1e-5), 4.0);
    let color = mix(in.color.rgb * lit * gas, in.color.rgb * lit + glint, 1.0 - mist) + in.color.rgb * hot * (1.2 + 3.5 * core);
    var alpha = in.color.a * mix(sqrt(max(1.0 - r2, 0.0)), (1.0 - r2) * (1.0 - r2) * gas, mist);
    // soft edge where the ball meets a wall or the ground: its near surface against what's behind it
    let seen = textureLoad(depth_tex, vec2i(in.clip.xy), 0);
    if mist > 0.2 && seen < 1.0 {
        let wall = distance(globals.camera_pos.xyz, world_from_depth(in.clip.xy * globals.screen.zw, seen));
        let front = distance(globals.camera_pos.xyz, in.center.xyz) - z * in.center.w;
        alpha *= mix(1.0, smoothstep(0.0, in.center.w * 0.8, wall - front), mist);
    }
    alpha = clamp(alpha, 0.0, 1.0);
    // the hot part of a spark or ember adds light rather than covering
    return vec4f(color * alpha, alpha);
}
