//! How far under its skin everywhere in and round the standing body is, worked out once for each build on a grid. Working it out
//! from the body's forms takes most of a microsecond, and which way the skin is from there six times that; cloth lying on
//! somebody and blood running down them ask thousands of times a frame.

use glam::{UVec3, Vec3};
use glengine_render::Bounded;
use rayon::prelude::*;

/// The grid's, m. Between its corners it's out by the square of that over eight times how tightly the body curves there: a
/// quarter of a millimetre on a forearm, and most of one on a finger.
const CELL: f32 = 0.008;

pub(crate) struct Depths {
    low: Vec3,
    size: UVec3,
    depth: Vec<f32>,
}

impl Depths {
    /// Everywhere in the box from `low` to `high`.
    pub(crate) fn of(body: &Bounded, (low, high): (Vec3, Vec3)) -> Depths {
        let size = ((high - low) / CELL).ceil().as_uvec3() + 1;
        let row = size.x as usize;
        let mut depth = vec![0.0; row * (size.y * size.z) as usize];
        depth.par_chunks_mut(row).enumerate().for_each(|(k, row)| {
            let from = low + Vec3::new(0.0, (k as u32 % size.y) as f32, (k as u32 / size.y) as f32) * CELL;
            row.iter_mut().enumerate().for_each(|(x, depth)| *depth = body.depth(from + Vec3::X * (x as f32 * CELL)));
        });
        Depths { low, size, depth }
    }

    /// How deep `p` is, less than nothing outside, and the way out from there. None if it's off the grid, a hand's breadth from
    /// anywhere on them.
    pub(crate) fn at(&self, p: Vec3) -> Option<(f32, Vec3)> {
        let g = (p - self.low) / CELL;
        let c = g.floor();
        // the comparisons are false for a point that isn't a number too
        if !(c.cmpge(Vec3::ZERO).all() && c.cmplt((self.size - 1).as_vec3()).all()) {
            return None;
        }
        let (f, c) = (g - c, c.as_uvec3());
        let i = ((c.z * self.size.y + c.y) * self.size.x + c.x) as usize;
        let (up, along) = (self.size.x as usize, (self.size.x * self.size.y) as usize);
        let d = |i: usize| [self.depth[i], self.depth[i + 1]];
        let ([a, b], [c, e], [g, h], [j, k]) = (d(i), d(i + up), d(i + along), d(i + along + up));
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let (near_low, near_high, far_low, far_high) = (mix(a, b, f.x), mix(c, e, f.x), mix(g, h, f.x), mix(j, k, f.x));
        let (near, far) = (mix(near_low, near_high, f.y), mix(far_low, far_high, f.y));
        let across = mix(mix(b - a, e - c, f.y), mix(h - g, k - j, f.y), f.z);
        let rising = mix(near_high - near_low, far_high - far_low, f.z);
        Some((mix(near, far, f.z), (-Vec3::new(across, rising, far - near)).normalize_or(Vec3::Z)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::carve::way_out;
    use crate::flesh::man;

    #[test]
    fn the_grid_says_what_the_body_does() {
        let t = man();
        let (mut far, mut turned, mut count) = (0.0f32, 0, 0);
        for v in t.skin(|_| Vec3::ZERO).iter().step_by(7).filter(|v| !matches!(v.segment, 3 | 6 | 9 | 12 | 15)) {
            for off in [-0.01, 0.0, 0.01] {
                let p = v.rest + v.normal * off;
                let (depth, out) = t.depths.at(p).expect("on the grid");
                far = far.max((depth - t.quick.depth(p)).abs());
                turned += usize::from(out.dot(way_out(&t.quick, p)) < 0.97);
                count += 1;
            }
        }
        assert!(count > 5000 && far < 0.002, "{far} m out at worst");
        // in the folds under an arm and at the top of a thigh, mostly, where it turns over within a millimetre
        assert!(turned * 30 < count, "{turned} of {count} ways out are more than 14 degrees off");
        assert!(t.depths.at(Vec3::splat(f32::NAN)).is_none() && t.depths.at(Vec3::Y * 9.0).is_none());
    }
}
