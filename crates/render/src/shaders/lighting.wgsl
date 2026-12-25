@group(1) @binding(0) var albedo_tex: texture_2d<f32>;
@group(1) @binding(1) var normal_tex: texture_2d<f32>;
@group(1) @binding(2) var material_tex: texture_2d<f32>;
@group(1) @binding(3) var depth_tex: texture_depth_2d;
@group(1) @binding(4) var shadow_map: texture_depth_2d_array;
@group(1) @binding(5) var shadow_sampler: sampler_comparison;

struct PointLight {
    // xyz position, w radius
    position: vec4f,
    // rgb color, w intensity
    color: vec4f,
};
@group(1) @binding(6) var<storage, read> lights: array<PointLight>;
// ambient occlusion and how much sky is seen, at half size (see ao.wgsl)
@group(1) @binding(7) var ao_tex: texture_2d<f32>;
// last frame's picture at half size, for reflections
@group(1) @binding(8) var history_tex: texture_2d<f32>;
// how much blood there is on what's at each pixel (see `fs_blood` in decal.wgsl)
@group(1) @binding(9) var blood_tex: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return fullscreen_position(i);
}

fn distribution_ggx(nh: f32, a: f32) -> f32 {
    let a2 = a * a;
    let d = nh * nh * (a2 - 1.0) + 1.0;
    return a2 / (PI * d * d);
}

fn geometry_smith(nv: f32, nl: f32, roughness: f32) -> f32 {
    let k = (roughness + 1.0) * (roughness + 1.0) / 8.0;
    return nv / (nv * (1.0 - k) + k) * nl / (nl * (1.0 - k) + k);
}

fn fresnel(f0: vec3f, vh: f32) -> vec3f {
    return f0 + (1.0 - f0) * pow(1.0 - vh, 5.0);
}

// How bright something that shines by itself is, on the scale of a white wall in the sun (about 1): a lamp too bright to look at
// comes out white with a haze round it, a lit sign keeps its colour.
const GLOW: f32 = 3.5;

struct Surface {
    albedo: vec3f,
    normal: vec3f,
    roughness: f32,
    metallic: f32,
    sss: f32,
};

// The way from `world` at `coord` to what's seen a pixel along `step`, or back, whichever's nearer in depth, so nothing's
// measured across the edge of something; and how much more blood stands there than `much`.
fn beside(coord: vec2i, step: vec2i, world: vec3f, much: f32) -> vec4f {
    let last = vec2i(globals.screen.xy) - 1;
    let ahead = clamp(coord + step, vec2i(0), last);
    let behind = clamp(coord - step, vec2i(0), last);
    let to = world_from_depth((vec2f(ahead) + 0.5) * globals.screen.zw, textureLoad(depth_tex, ahead, 0)) - world;
    let back = world - world_from_depth((vec2f(behind) + 0.5) * globals.screen.zw, textureLoad(depth_tex, behind, 0));
    if dot(to, to) < dot(back, back) {
        return vec4f(to, textureLoad(blood_tex, ahead, 0).x - much);
    }
    return vec4f(back, much - textureLoad(blood_tex, behind, 0).x);
}

// The surface `s` at `world` with the blood that's on it: `blood` is how much stands there, with its edge where that passes
// a half; that times how deep it stands, mm; how long it's been there, by the logarithm of the minutes, times how much there
// is; and how deep a film there is besides, stained or soaked in, mm.
fn bloodied(coord: vec2i, world: vec3f, blood: vec4f, under: Surface) -> Surface {
    var s = under;
    let age = 60.0 * (exp2(blood.z / max(blood.x + 4.0 * blood.w, 1e-4)) - 1.0);
    if blood.w > 0.002 {
        // a film's the colour of what it's on, seen through it. Wet on something smooth, it shines; dry, or drunk in by
        // cloth, wood or plaster, it doesn't
        let dry = smoothstep(0.5, 1.1, age / 3600.0 * 0.5 / max(blood.w, 0.05));
        s.albedo = mix(through_blood(s.albedo, blood.w), through_dried(s.albedo, blood.w), dry);
        let shines = smoothstep(0.004, 0.03, blood.w) * smoothstep(0.75, 0.5, s.roughness) * (1.0 - dry);
        s.roughness = mix(s.roughness, 0.22, shines);
    }
    if blood.x < 0.05 {
        return s;
    }
    let right = beside(coord, vec2i(1, 0), world, blood.x);
    let down = beside(coord, vec2i(0, 1), world, blood.x);
    // which way what it's on lies, all its bumps left out, and which way and how fast there's more blood along that, a metre
    let square = cross(right.xyz, down.xyz);
    let area = max(length(square), 1e-12);
    let facing = select(-1.0, 1.0, dot(square, globals.camera_pos.xyz - world) > 0.0);
    let lies = square / area * facing;
    let climbs = (right.w * cross(down.xyz, lies) + down.w * cross(lies, right.xyz)) * facing / area;
    let steep = max(length(climbs), 1e-3);
    let stands = blood.y / blood.x;
    // a floor's never the same all over, and a pool's edge stops sooner here and later there
    let pooled = smoothstep(0.5, 1.4, stands);
    let much = blood.x + (fbm3(world * 11.0) - 0.5) * 0.3 * pooled + (noise3(world * 60.0) - 0.5) * 0.05;
    // the edge is a pixel wide, however fast the blood ends there
    let soft = clamp(0.6 * (abs(right.w) + abs(down.w)), 0.015, 0.45);
    let covers = smoothstep(0.5 - soft, 0.5 + soft, much);
    // How far in from the edge this is, mm. Surface tension holds a pool as deep all over as it stands, with a rim that curves
    // down to the floor across about its capillary length, sqrt(sigma / rho g) = 2.4 mm for blood; a drop too shallow for
    // that meets the floor at the same sort of angle, about 35 degrees.
    let inward = 1000.0 * max(much - 0.5, 0.0) / steep;
    let rim = clamp(1.4 * stands, 0.25, 2.4);
    let falls = exp(-inward / rim);
    let deep = 0.02 + stands * (1.0 - falls);
    let pixel = 1000.0 * max(length(right.xyz), length(down.xyz));
    // Drying takes off 0.17 mm an hour (a pool 1.44 mm deep is dry in 8 h 37 min: Smith, Nicloux and Brutin 2020), so it dries
    // where it's thinnest first, darkest at its rim, where what was dissolved in it is carried
    let dry = smoothstep(0.6, 1.0, age / 3600.0 * 0.17 / deep);
    let dried = through_dried(s.albedo, max(deep, stands * 0.5 * smoothstep(0.1, 0.9, falls)));
    var colour = mix(through_blood(s.albedo, deep), dried, dry);
    // Drawing together over the half hour after it clots, a pool's clot squeezes out serum, which stands round it at the rim,
    // all but clear in a film a millimetre or so thin. Its share and its time are estimates.
    let squeezed = smoothstep(600.0, 2400.0, age) * (1.0 - dry) * pooled;
    colour = mix(colour, s.albedo * vec3f(0.86, 0.62, 0.34), 0.85 * squeezed * smoothstep(0.35, 0.6, falls + 0.25 * noise3(world * 90.0)));
    s.albedo = mix(s.albedo, colour, covers);
    // glossy as varnish while it's liquid, duller once it's clotted, matt dry
    s.roughness = mix(s.roughness, mix(mix(0.05, 0.16, smoothstep(300.0, 1500.0, age)), 0.62, dry), covers);
    s.metallic *= 1.0 - covers;
    // Its top is level: gravity and surface tension flatten it over the floor's grain, so it mirrors as one sheet instead of
    // sparkling with every bump under it. A rim narrower than a pixel is tipped by as much less as the pixel sees of it.
    let tips = stands / rim * falls * clamp(rim / (1.5 * pixel), 0.0, 1.0);
    let top = normalize(lies - climbs / steep * tips);
    s.normal = normalize(mix(s.normal, top, covers * smoothstep(0.08, 0.5, stands) * (1.0 - 0.7 * dry)));
    return s;
}

// How far round into shade light gets under skin, as a cosine: it spreads about 2.7 mm in red, 1.1 in green and
// 0.6 in blue (d'Eon and Luebke's skin profile), here on something that curves about 35 mm round.
const BLEED: vec3f = vec3f(0.2, 0.08, 0.045);

// Cook-Torrance GGX plus a diffuse term blurred across the edge of the shade, standing in for subsurface scattering.
fn brdf(s: Surface, v: vec3f, l: vec3f) -> vec3f {
    let n = s.normal;
    let h = normalize(v + l);
    let nl_raw = dot(n, l);
    let nl = max(nl_raw, 0.0);
    let nv = max(dot(n, v), 1e-4);
    let a = max(s.roughness * s.roughness, 0.002);
    let f0 = mix(vec3f(0.04), s.albedo, s.metallic);
    let f = fresnel(f0, max(dot(v, h), 0.0));
    let spec = distribution_ggx(max(dot(n, h), 0.0), a) * geometry_smith(nv, nl, s.roughness) * f / (4.0 * nv);
    let kd = (1.0 - f) * (1.0 - s.metallic);

    let reach = BLEED * s.sss + 1e-4;
    let turn = clamp(vec3f(nl_raw) + reach, vec3f(0.0), 2.0 * reach);
    let diffuse = turn * turn / (4.0 * reach) + max(vec3f(nl_raw) - reach, vec3f(0.0));
    return kd * s.albedo / PI * diffuse + spec;
}

// Off a surface by about a texel of the map, and by how deep the light sees, so nothing shades itself: the cascades', the
// one looking down's (not looked up here), and the close one's.
const SHADOW_OFF: array<vec2f, 5> = array<vec2f, 5>(vec2f(0.08, 0.0015), vec2f(0.025, 0.0003), vec2f(0.01, 0.00006), vec2f(0.0, 0.0), vec2f(0.0017, 0.00001));
const SHADOW_PATTERN: array<vec2f, 8> = array<vec2f, 8>(
    vec2f(-0.35, -0.15), vec2f(0.2, -0.45), vec2f(0.55, 0.05), vec2f(0.15, 0.42),
    vec2f(-0.4, 0.5), vec2f(-0.62, 0.08), vec2f(-0.08, -0.7), vec2f(0.7, -0.3),
);

// How much of the sun map `map` lets through to `world`, and how far inside the map it is: 1 inside its middle seven
// tenths, down to 0 at the edge of it, and below 0 off it.
fn shadow_in(map: u32, world: vec3f, n: vec3f, grazing: f32) -> vec2f {
    let off = SHADOW_OFF[map];
    let p = globals.light_view_proj[map] * vec4f(world + n * off.x * grazing, 1.0);
    let ndc = p.xyz / p.w;
    let inside = select(smoothstep(0.995, 0.7, max(abs(ndc.x), abs(ndc.y))), -1.0, any(abs(ndc.xy) > vec2f(0.995)) || ndc.z > 1.0);
    if inside < 0.0 {
        return vec2f(1.0, inside);
    }
    let uv = vec2f(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    let h = 0.5 / f32(textureDimensions(shadow_map).x);
    let ref_z = ndc.z - off.y;
    // the close map's texels are fine enough that, blurred over as few as the rest, its edge on skin the sun grazes was
    // a sawtooth of them: over three times as many, 3 mm either side, as soft as a shadow cast from 70 cm off
    let radius = h * select(1.5, 5.0, map == 4u);
    let angle = hash3(world * 19.0 + vec3f(f32(map), 2.0, 7.0)) * 6.2831853;
    let cs = cos(angle);
    let sn = sin(angle);
    var lit = 0.0;
    for (var i = 0; i < 8; i++) {
        let q = SHADOW_PATTERN[i] * radius;
        let rotated = vec2f(q.x * cs - q.y * sn, q.x * sn + q.y * cs);
        lit += textureSampleCompareLevel(shadow_map, shadow_sampler, uv + rotated, map, ref_z);
    }
    return vec2f(lit / 8.0, inside);
}

fn shadow(world: vec3f, n: vec3f) -> f32 {
    if globals.features.y < 0.5 {
        return 1.0;
    }
    if distance(world, globals.camera_pos.xyz) > 32.0 {
        return 1.0;
    }
    // Every map blurs over the same few texels, so the far ones, with bigger texels, are softer; a surface the sun only
    // grazes is pushed further off itself, since across a texel it falls away.
    let grazing = 1.0 + 2.0 * (1.0 - abs(dot(n, globals.sun_dir.xyz)));
    // the close map where it reaches, going over to the cascades across its outer part: pushed off the surface much less,
    // it puts the shadow of something a few centimetres off as far again from where theirs is, and a line would show
    let close = shadow_in(4u, world, n, grazing);
    if close.y >= 1.0 {
        return close.x;
    }
    // map 2 is the finest of the rest
    var far = 1.0;
    for (var map = 2; map >= 0; map--) {
        let here = shadow_in(u32(map), world, n, grazing);
        if here.y >= 0.0 {
            far = here.x;
            break;
        }
    }
    return mix(far, close.x, max(close.y, 0.0));
}

fn contact_shadow(world: vec3f, n: vec3f) -> f32 {
    if globals.features.y < 0.5 || distance(world, globals.camera_pos.xyz) > 18.0 {
        return 1.0;
    }
    let sun = globals.sun_dir.xyz;
    var visibility = 1.0;
    // Estimate: a 7 cm trace covers the contact-shadow range at this render scale.
    for (var i = 0; i < 4; i++) {
        let at = world + n * 0.006 + sun * (0.01 + f32(i) * 0.02);
        let clip = globals.view_proj * vec4f(at, 1.0);
        let ndc = clip.xyz / clip.w;
        let uv = vec2f(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
        if any(uv < vec2f(0.0)) || any(uv > vec2f(1.0)) {
            continue;
        }
        let coord = clamp(vec2i(uv * globals.screen.xy), vec2i(0), vec2i(globals.screen.xy) - 1);
        let d = textureLoad(depth_tex, coord, 0);
        if d < 1.0 {
            let scene = world_from_depth((vec2f(coord) + 0.5) * globals.screen.zw, d);
            let gap = distance(globals.camera_pos.xyz, at) - distance(globals.camera_pos.xyz, scene);
            // only something just in front of the ray: much further and it's the far side of an edge
            if gap > 0.008 && gap < 0.1 {
                visibility *= 0.72;
            }
        }
    }
    return visibility;
}

// What's seen where `at` would be, and how far behind that `at` is: a great way in front if it's off the picture, and a fair
// way if there's nothing there.
fn met_at(at: vec3f) -> vec4f {
    let clip = globals.view_proj * vec4f(at, 1.0);
    let ndc = clip.xyz / clip.w;
    let uv = vec2f(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    if clip.w < 0.0 || any(uv < vec2f(0.0)) || any(uv > vec2f(1.0)) {
        return vec4f(0.0, 0.0, 0.0, -1e9);
    }
    let depth = textureLoad(depth_tex, clamp(vec2i(uv * globals.screen.xy), vec2i(0), vec2i(globals.screen.xy) - 1), 0);
    let scene = world_from_depth(uv, depth);
    let behind = distance(globals.camera_pos.xyz, at) - distance(globals.camera_pos.xyz, scene);
    return vec4f(scene, select(behind, -1e3, depth >= 1.0));
}

// Mirror-like surfaces see the rest of the scene where last frame's picture has it: the ray's marched
// through this frame's depth, and where it meets something, that's looked up in last frame's.
fn reflection(world: vec3f, n: vec3f, v: vec3f, roughness: f32, indoors: f32) -> vec3f {
    let direction = reflect(-v, n);
    // The sun's glint comes from the light itself, so even a mirror sees the sky here without its disc, and
    // anything rougher than lacquer sees only the blur the whole sky sends that way: skin showed the horizon.
    var around = vec3f(0.0);
    if indoors < 1.0 {
        around = mix(clear_sky(direction), sky_light(direction), smoothstep(0.02, 0.25, roughness)) * (1.0 - indoors);
    }
    if indoors > 0.0 {
        around += room_seen(world, direction, roughness) * indoors;
    }
    if globals.features.w < 0.5 || roughness > 0.25 {
        return around;
    }
    var along = 0.05;
    // a polished floor mirrors the shelves along it, which are further off than most of what's mirrored out of doors
    let steps = select(8, 14, indoors > 0.5 && n.y > 0.9);
    for (var i = 0; i < steps; i++) {
        var met = met_at(world + direction * along);
        if met.w < -1e8 {
            break;
        }
        if met.w > 0.0 && met.w < 0.1 + along * 0.15 {
            // it was met somewhere in this last stride, and in a mirror as good as a pool of blood what's looked up from
            // further on than that is seen to be out of place: halving it a few times finds where
            if roughness < 0.12 {
                var short = along / 1.5;
                var far = along;
                for (var k = 0; k < 5; k++) {
                    let half = 0.5 * (short + far);
                    let there = met_at(world + direction * half);
                    if there.w > 0.0 {
                        far = half;
                        met = there;
                    } else {
                        short = half;
                    }
                }
            }
            let scene = met.xyz;
            let then = globals.prev_view_proj * vec4f(scene, 1.0);
            let back = vec2f(then.x / then.w * 0.5 + 0.5, 0.5 - then.y / then.w * 0.5);
            if all(back > vec2f(0.0)) && all(back < vec2f(1.0)) {
                let size = vec2i(textureDimensions(history_tex, 0));
                let seen = textureLoad(history_tex, clamp(vec2i(back * vec2f(size)), vec2i(0), size - 1), 0).rgb;
                // fading out towards the edge of the picture, where it runs out
                let edge = min(min(back.x, 1.0 - back.x), min(back.y, 1.0 - back.y));
                return mix(around, seen, smoothstep(0.0, 0.1, edge));
            }
            break;
        }
        along *= 1.5;
    }
    return around;
}

// 4-tap depth-aware bilinear upsample of the half-res AO buffer (`ao_tex` texel h covers full-res 2*h).
fn sample_ao(coord: vec2i, dist: f32) -> vec2f {
    let ao_size = vec2i(textureDimensions(ao_tex, 0));
    let screen_max = vec2i(globals.screen.xy) - 1;
    let hp = vec2f(coord) * 0.5;
    let h0 = vec2i(floor(hp));
    let f = hp - vec2f(h0);
    let offsets = array<vec2i, 4>(vec2i(0, 0), vec2i(1, 0), vec2i(0, 1), vec2i(1, 1));
    let bweights = array<f32, 4>((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y, f.x * f.y);
    var sum = vec2f(0.0);
    var wsum = 0.0;
    for (var i = 0; i < 4; i++) {
        let hi = clamp(h0 + offsets[i], vec2i(0), ao_size - 1);
        let ci = clamp(hi * 2, vec2i(0), screen_max);
        let di = textureLoad(depth_tex, ci, 0);
        if di < 1.0 {
            let dist_i = distance(globals.camera_pos.xyz, world_from_depth((vec2f(ci) + 0.5) * globals.screen.zw, di));
            let wd = exp(-abs(dist_i - dist) / (0.04 * dist + 0.02));
            let w = bweights[i] * wd;
            sum += textureLoad(ao_tex, hi, 0).rg * w;
            wsum += w;
        }
    }
    if wsum > 1e-5 {
        return sum / wsum;
    }
    return textureLoad(ao_tex, clamp(h0, vec2i(0), ao_size - 1), 0).rg;
}

@fragment
fn fs_main(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let coord = vec2i(pos.xy);
    let uv = pos.xy * globals.screen.zw;
    let depth = textureLoad(depth_tex, coord, 0);
    let world = world_from_depth(uv, depth);
    let v = normalize(globals.camera_pos.xyz - world);
    if depth >= 1.0 {
        return vec4f(sky(-v), 1.0);
    }

    let material = textureLoad(material_tex, coord, 0);
    let normal = textureLoad(normal_tex, coord, 0);
    var s: Surface;
    let base = textureLoad(albedo_tex, coord, 0);
    s.albedo = base.rgb;
    s.normal = normalize(normal.xyz);
    s.roughness = material.r;
    s.metallic = material.g;
    s.sss = material.a;
    // people have their own (see `film` in gbuffer.wgsl), and light gets under all there is of them
    let blood = textureLoad(blood_tex, coord, 0);
    if (blood.x > 0.05 || blood.w > 0.002) && s.sss < 0.1 {
        s = bloodied(coord, world, blood, s);
    }
    let coat = abs(normal.w);
    let dist = distance(globals.camera_pos.xyz, world);
    let around = sample_ao(coord, dist);
    // The walls of a wound (a coat below zero) carry how open they are (Wall::open) instead of an occlusion: the screen's
    // can't see into a cavity a couple of centimetres across, and the shadow lookup is pushed out of one and into its
    // far wall. What gets in is what the opening lets in: that share of the sky, and of the sun its square, as the sun
    // comes from one way and has the far side to clear as well. The lookup stays for what shades the wound from outside.
    let wall = normal.w < 0.0;
    let cavity = material.b;
    let ao = select(material.b * around.r, 0.6 + 0.4 * cavity, wall);
    // a little light always finds its way round corners and in at the windows (estimate)
    let open = select(max(around.g, 0.1), 0.3 + 0.7 * cavity, wall);
    // what a wall can mirror is only what the opening shows it
    let seen = select(open, cavity * cavity, wall);

    let lamps = room_light(world, s.normal);
    let sun = globals.sun_dir.xyz;
    var shaded = 1.0;
    // flesh is translucent: the sun on the skin round a wound lights it from within, whichever way its walls face, the
    // more so the shutter it is (a fifth of the sun's diffuse light, an estimate)
    var glow = vec3f(0.0);
    if lamps.w >= 1.0 {
        // under a roof
        shaded = 0.0;
    } else if wall {
        // looked up from out past the flesh round it, so only what's further off than that shades it
        let outside = shadow(world + sun * 0.03, sun);
        shaded = outside * cavity * cavity;
        glow = s.albedo * (0.2 / PI) * outside * (1.0 - cavity);
    } else {
        shaded = shadow(world, s.normal) * contact_shadow(world, s.normal);
    }
    let sun_here = globals.sun_color.rgb * globals.sun_dir.w * cloud_shade(world);
    let sunlight = sun_here * shaded * (1.0 - lamps.w);
    var color = brdf(s, v, sun) * sunlight + glow * sun_here;

    let light_count = u32(globals.params.x);
    for (var i = 0u; i < light_count; i++) {
        let light = lights[i];
        let to_light = light.position.xyz - world;
        let dist = length(to_light);
        if dist > light.position.w {
            continue;
        }
        let window = pow(clamp(1.0 - pow(dist / light.position.w, 4.0), 0.0, 1.0), 2.0);
        let falloff = window / (dist * dist + 1.0);
        color += brdf(s, v, to_light / dist) * light.color.rgb * light.color.w * falloff;
    }

    // the sky's light, and what's reflected, weighted by the analytic environment BRDF (Karis)
    let nv = max(dot(s.normal, v), 0.0);
    let f0 = mix(vec3f(0.04), s.albedo, s.metallic);
    let c0 = vec4f(-1.0, -0.0275, -0.572, 0.022);
    let c1 = vec4f(1.0, 0.0425, 1.04, -0.04);
    let r = s.roughness * c0 + c1;
    let a004 = min(r.x * r.x, exp2(-9.28 * nv)) * r.x + r.y;
    let scale_bias = vec2f(-1.04, 1.04) * a004 + r.zw;
    let env = f0 * scale_bias.x + scale_bias.y;
    // a crevice hides the mirror image of the sky as well as the diffuse light, but less of it when the surface is
    // rough (Lagarde and de Rousiers, from the cone the lobe covers)
    let spec_ao = clamp(pow(nv + ao, exp2(-16.0 * (1.0 - s.roughness) - 1.0)) - 1.0 + ao, 0.0, 1.0);
    // light that's got into skin comes out redder than it went in (it's the red that travels furthest), so in shade
    // skin stays warm instead of going the grey of the sky: the albedo's colour pushed further from its grey
    let grey = dot(s.albedo, vec3f(0.2126, 0.7152, 0.0722));
    let scattered = max(mix(vec3f(grey), s.albedo, 1.0 + 0.5 * s.sss), vec3f(0.0));
    let from_sky = sky_light(s.normal) * open * (1.0 - lamps.w);
    // lamps are all along the ceiling and everything pale gives their light back, so shelves shade each other only softly
    let from_lamps = lamps.rgb * lamps.w * select(mix(0.16, 1.0, around.g), open, wall);
    color += (from_sky + from_lamps) * scattered * (1.0 - s.metallic) * ao + reflection(world, s.normal, v, s.roughness, lamps.w) * env * spec_ao * mix(seen, max(seen, 0.6), lamps.w);
    color += s.albedo * (1.0 - base.a) * GLOW;

    // lacquer over paint: a thin clear layer that mirrors the world and catches the sun as a sharp glint
    if coat > 0.0 {
        let fresnel = 0.04 + 0.96 * pow(1.0 - nv, 5.0);
        let h = normalize(v + sun);
        let glint = distribution_ggx(max(dot(s.normal, h), 0.0), select(0.0016, s.roughness * s.roughness, wall)) * (0.04 + 0.96 * pow(1.0 - max(dot(v, h), 0.0), 5.0)) * 0.4;
        color = mix(color, reflection(world, s.normal, v, select(0.1, s.roughness, wall), lamps.w) * ao * seen, fresnel * coat) + sunlight * glint * coat * max(dot(s.normal, sun), 0.0) / max(nv, 0.1);
    }

    // air between here and the eye: a little of the horizon's haze
    let haze = (1.0 - exp(-distance(world, globals.camera_pos.xyz) * 0.0007)) * (1.0 - lamps.w);
    color = mix(color, clear_sky(vec3f(-v.x, 0.02, -v.z)), haze);
    return vec4f(color, 1.0);
}
