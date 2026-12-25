//! The clear sky's light, worked out from how air scatters sunlight on its way down: Rayleigh scattering
//! off the air itself, Mie scattering off haze, and ozone taking out some orange, marched along each
//! line of sight. It's only redone when the sun moves, so none of it is paid for every frame.

use glam::Vec3;
use rayon::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Texels round the horizon and from just under it up to the zenith.
pub(crate) const WIDTH: u32 = 128;
pub(crate) const HEIGHT: u32 = 48;
/// How far under the horizon the texture reaches, radians.
const BELOW: f32 = 0.1;

const GROUND: f32 = 6_360_000.0;
const TOP: f32 = 6_460_000.0;
// Scattering per meter at sea level and the heights it thins out over: the usual published values
// for a clear day.
const RAYLEIGH: Vec3 = Vec3::new(5.802e-6, 13.558e-6, 33.1e-6);
const RAYLEIGH_HEIGHT: f32 = 8_000.0;
const MIE_SCATTERING: f32 = 3.996e-6;
const MIE_EXTINCTION: f32 = 4.40e-6;
const MIE_HEIGHT: f32 = 1_200.0;
const MIE_G: f32 = 0.8;
const OZONE: Vec3 = Vec3::new(0.650e-6, 1.881e-6, 0.085e-6);
/// Estimate: fields, roofs and roads together.
const GROUND_ALBEDO: f32 = 0.2;
/// Estimate: what light scattered more than once adds, per unit of sunlight reaching the point,
/// in place of working out every further bounce.
const SCATTERED_AGAIN: f32 = 0.05;

pub(crate) struct Sky {
    /// Half floats, RGBA, `WIDTH` by `HEIGHT`, the horizon row first.
    pub texels: Vec<[u16; 4]>,
    /// Light from the sky and the ground under it onto a surface facing any way, as nine spherical
    /// harmonic terms, already turned into what a white matte surface sends back.
    pub light: [Vec3; 9],
}

/// The direction a texel looks along: `u` all the way round, `v` from under the horizon to overhead,
/// with more texels near the horizon, where the sky changes fastest.
pub(crate) fn direction(u: f32, v: f32) -> Vec3 {
    let elevation = -BELOW + (FRAC_PI_2 + BELOW) * v * v;
    let around = u * TAU - PI;
    Vec3::new(elevation.cos() * around.cos(), elevation.sin(), elevation.cos() * around.sin())
}

fn extinction(height: f32) -> Vec3 {
    let ozone = (1.0 - (height - 25_000.0).abs() / 15_000.0).max(0.0);
    RAYLEIGH * (-height / RAYLEIGH_HEIGHT).exp() + Vec3::splat(MIE_EXTINCTION * (-height / MIE_HEIGHT).exp()) + OZONE * ozone
}

/// How far along `dir` from `p` (from the earth's center) to the top of the air, or to the ground.
fn reach(p: Vec3, dir: Vec3) -> (f32, bool) {
    let b = p.dot(dir);
    let c = p.length_squared();
    let ground = b * b - c + GROUND * GROUND;
    if b < 0.0 && ground > 0.0 {
        return (-b - ground.sqrt(), true);
    }
    (-b + (b * b - c + TOP * TOP).max(0.0).sqrt(), false)
}

fn sunlight_left(p: Vec3, sun: Vec3) -> Vec3 {
    let (length, ground) = reach(p, sun);
    if ground {
        return Vec3::ZERO;
    }
    const STEPS: usize = 12;
    let step = length / STEPS as f32;
    let depth: Vec3 = (0..STEPS).map(|i| extinction((p + sun * step * (i as f32 + 0.5)).length() - GROUND)).sum::<Vec3>() * step;
    (-depth).exp()
}

/// Light reaching the eye along `dir`, per unit of sunlight arriving at the top of the air.
fn radiance(dir: Vec3, sun: Vec3) -> Vec3 {
    const STEPS: usize = 28;
    let eye = Vec3::Y * (GROUND + 2.0);
    let (length, _) = reach(eye, dir);
    let mu = dir.dot(sun);
    let rayleigh_phase = 3.0 / (16.0 * PI) * (1.0 + mu * mu);
    let mie_phase = (1.0 - MIE_G * MIE_G) / (4.0 * PI * (1.0 + MIE_G * MIE_G - 2.0 * MIE_G * mu).powf(1.5));
    let mut depth = Vec3::ZERO;
    let mut light = Vec3::ZERO;
    // closer together near the eye, where the air is thickest
    let at = |i: usize| length * (i as f32 / STEPS as f32).powi(2);
    for i in 0..STEPS {
        let (t0, t1) = (at(i), at(i + 1));
        let p = eye + dir * (t0 + t1) * 0.5;
        let height = p.length() - GROUND;
        let thick = extinction(height);
        let seen = (-(depth + thick * (t1 - t0) * 0.5)).exp();
        let rayleigh = RAYLEIGH * (-height / RAYLEIGH_HEIGHT).exp();
        let mie = MIE_SCATTERING * (-height / MIE_HEIGHT).exp();
        let sunlit = sunlight_left(p, sun);
        let once = sunlit * (rayleigh * rayleigh_phase + Vec3::splat(mie * mie_phase));
        let again = (rayleigh + Vec3::splat(mie)) * sunlit.dot(Vec3::splat(1.0 / 3.0)) * SCATTERED_AGAIN;
        light += seen * (once + again) * (t1 - t0);
        depth += thick * (t1 - t0);
    }
    light
}

fn half(x: f32) -> u16 {
    let bits = x.min(65000.0).to_bits();
    let exponent = ((bits >> 23) & 0xff) as i32 - 112;
    if exponent <= 0 {
        0
    } else if exponent >= 31 {
        0x7bff
    } else {
        ((exponent as u16) << 10) | ((bits >> 13) & 0x3ff) as u16
    }
}

fn harmonics(d: Vec3) -> [f32; 9] {
    [
        0.282095,
        0.488603 * d.y,
        0.488603 * d.z,
        0.488603 * d.x,
        1.092548 * d.x * d.y,
        1.092548 * d.y * d.z,
        0.315392 * (3.0 * d.z * d.z - 1.0),
        1.092548 * d.x * d.z,
        0.546274 * (d.x * d.x - d.y * d.y),
    ]
}

impl Sky {
    /// The sky with the sun towards `sun`, its light scaled so the sun gives `sunlight` on a surface
    /// facing it at the ground.
    pub(crate) fn new(sun: Vec3, sunlight: Vec3) -> Sky {
        let sun = sun.normalize();
        let through = sunlight_left(Vec3::Y * (GROUND + 2.0), sun).max(Vec3::splat(1e-4));
        // one brightness for the whole sun, so what the air takes out of its color on the way down stays out
        let luminance = |c: Vec3| c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        let top = Vec3::splat(luminance(sunlight) / luminance(through));
        let rows: Vec<Vec<Vec3>> = (0..HEIGHT)
            .into_par_iter()
            .map(|y| (0..WIDTH).map(|x| radiance(direction((x as f32 + 0.5) / WIDTH as f32, (y as f32 + 0.5) / HEIGHT as f32), sun) * top).collect())
            .collect();

        // the ground below reflects the sun and the sky alike
        let mut coefficients = [Vec3::ZERO; 9];
        let mut on_ground = sunlight * sun.y.max(0.0);
        for (y, row) in rows.iter().enumerate() {
            let v = (y as f32 + 0.5) / HEIGHT as f32;
            let elevation = -BELOW + (FRAC_PI_2 + BELOW) * v * v;
            if elevation < 0.0 {
                continue;
            }
            let solid_angle = TAU / WIDTH as f32 * elevation.cos() * (FRAC_PI_2 + BELOW) * 2.0 * v / HEIGHT as f32;
            for (x, &light) in row.iter().enumerate() {
                let d = direction((x as f32 + 0.5) / WIDTH as f32, v);
                for (c, y) in coefficients.iter_mut().zip(harmonics(d)) {
                    *c += light * y * solid_angle;
                }
                on_ground += light * d.y * solid_angle;
            }
        }
        let ground = on_ground * GROUND_ALBEDO / PI;
        // the lower half of the sphere, all of it the ground's own color
        const RINGS: usize = 16;
        for ring in 0..RINGS {
            let elevation = -(ring as f32 + 0.5) / RINGS as f32 * FRAC_PI_2;
            for step in 0..32 {
                let around = (step as f32 + 0.5) / 32.0 * TAU;
                let d = Vec3::new(elevation.cos() * around.cos(), elevation.sin(), elevation.cos() * around.sin());
                let solid_angle = TAU / 32.0 * elevation.cos() * FRAC_PI_2 / RINGS as f32;
                for (c, y) in coefficients.iter_mut().zip(harmonics(d)) {
                    *c += ground * y * solid_angle;
                }
            }
        }
        // cosine-weighted, then over pi for what a white surface sends back
        let bands = [PI, 2.0 * PI / 3.0, 2.0 * PI / 3.0, 2.0 * PI / 3.0, PI / 4.0, PI / 4.0, PI / 4.0, PI / 4.0, PI / 4.0];
        let light = std::array::from_fn(|i| coefficients[i] * bands[i] / PI);
        let texels = rows.iter().flatten().map(|c| [half(c.x), half(c.y), half(c.z), half(1.0)]).collect();
        Sky { texels, light }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn color(sky: &Sky, dir: Vec3) -> Vec3 {
        let d = dir.normalize();
        let elevation = d.y.asin();
        let v = ((elevation + BELOW) / (FRAC_PI_2 + BELOW)).sqrt();
        let u = (d.z.atan2(d.x) + PI) / TAU;
        let texel = sky.texels[((v * HEIGHT as f32) as usize).min(HEIGHT as usize - 1) * WIDTH as usize + ((u * WIDTH as f32) as usize).min(WIDTH as usize - 1)];
        let back = |h: u16| f32::from_bits(((((h >> 10) & 0x1f) as u32 + 112) << 23) | (((h & 0x3ff) as u32) << 13));
        Vec3::new(back(texel[0]), back(texel[1]), back(texel[2]))
    }

    #[test]
    fn a_clear_noon_sky_is_blue_overhead_and_paler_at_the_horizon() {
        let sky = Sky::new(Vec3::new(0.3, 0.9, 0.2), Vec3::ONE);
        let zenith = color(&sky, Vec3::Y);
        let horizon = color(&sky, Vec3::new(-0.9, 0.02, -0.3));
        assert!(zenith.z > zenith.y && zenith.y > zenith.x, "overhead {zenith}");
        assert!(horizon.x / horizon.z > zenith.x / zenith.z, "horizon {horizon} isn't paler than {zenith}");
    }

    #[test]
    fn the_sky_lights_a_fifth_as_much_as_the_sun_on_a_clear_day() {
        // measured: diffuse sky light is about 10 to 25% of the direct beam with the sun high
        let sky = Sky::new(Vec3::new(0.3, 0.9, 0.2).normalize(), Vec3::ONE);
        let up = sky.light.iter().zip(harmonics(Vec3::Y)).map(|(c, y)| *c * y).sum::<Vec3>() * PI;
        let share = up.dot(Vec3::splat(1.0 / 3.0)) / 0.9;
        assert!((0.08..0.3).contains(&share), "the sky gives {share} of the sun's light");
    }

    #[test]
    fn the_sun_going_down_turns_the_sky_round_it_orange() {
        let sky = Sky::new(Vec3::new(1.0, 0.03, 0.0), Vec3::ONE);
        let towards = color(&sky, Vec3::new(1.0, 0.05, 0.0));
        assert!(towards.x > towards.z, "near the setting sun {towards}");
    }
}
