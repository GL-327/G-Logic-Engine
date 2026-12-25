//! Fewer triangles for nearly the same shape, for what's drawn of people from further off (see `figure`). Edges are drawn
//! in onto one of their ends one at a time, whichever moves the surface least first, by the quadric error of Garland and
//! Heckbert (1997). Bodies bend, so a point is where it is in each of several poses at once and the error's added up over
//! them all (Mohr and Gleicher 2003): a straight shin costs nothing to take the rings out of, and then has none to bend at.

use glam::Vec3;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// The squared distance to a set of planes, each weighed by the area it's the plane of.
#[derive(Clone, Copy, Default)]
struct Quadric([f64; 10]);

impl Quadric {
    fn plane(normal: Vec3, through: Vec3, weight: f64) -> Quadric {
        let [a, b, c] = normal.to_array().map(f64::from);
        let d = -(normal.as_dvec3().dot(through.as_dvec3()));
        Quadric([a * a, a * b, a * c, a * d, b * b, b * c, b * d, c * c, c * d, d * d].map(|v| v * weight))
    }

    fn add(&mut self, other: &Quadric) {
        for (a, b) in self.0.iter_mut().zip(other.0) {
            *a += b;
        }
    }

    fn at(&self, p: Vec3) -> f64 {
        let [x, y, z] = p.to_array().map(f64::from);
        let q = &self.0;
        q[0] * x * x + 2.0 * (q[1] * x * y + q[2] * x * z + q[3] * x) + q[4] * y * y + 2.0 * (q[5] * y * z + q[6] * y) + q[7] * z * z + 2.0 * q[8] * z + q[9]
    }
}

/// How much an open edge counts against the surface beside it: enough that hems, cuffs and seams keep their line.
const EDGE: f64 = 4.0;
/// What an edge's length adds, as a share of its square over the area round it: on a flat stretch it's all there is to
/// tell one edge from another, and the short ones go first, so what's left is even.
const LENGTH: f64 = 4e-4;

/// An edge that could be drawn in: what it would cost, from and to which point, and what each had been through when that
/// was worked out.
type Fold = Reverse<(u32, u32, u32, u32, u32)>;

struct Thinner<'a> {
    shapes: &'a [Vec<Vec3>],
    worth: &'a [f32],
    triangles: Vec<[u32; 3]>,
    live: Vec<bool>,
    /// The triangles round each point.
    round: Vec<Vec<u32>>,
    /// Each point's error in each pose, all of a point's together.
    errors: Vec<Quadric>,
    areas: Vec<f32>,
    /// On an open edge.
    open: Vec<bool>,
    /// How many times each point has changed; a fold worked out before the last of them is out of date.
    changed: Vec<u32>,
    gone: Vec<bool>,
    folds: BinaryHeap<Fold>,
}

/// Thins `triangles` down to each of `counts` in turn, largest first, and gives what's left at each. Points only go, none
/// is moved, so what's left names the same ones. `shapes` is where they all are in each pose, and `worth` how much more
/// than its area each one's shape counts, a face's more than a back's.
pub(crate) fn thin(shapes: &[Vec<Vec3>], worth: &[f32], triangles: &[[u32; 3]], counts: &[usize]) -> Vec<Vec<[u32; 3]>> {
    let points = worth.len();
    let mut round = vec![Vec::new(); points];
    let mut errors = vec![Quadric::default(); points * shapes.len()];
    let (mut areas, mut open) = (vec![0.0; points], vec![false; points]);
    let mut sides: Vec<(u32, u32, u32)> = Vec::with_capacity(triangles.len() * 3);
    for (t, tri) in triangles.iter().enumerate() {
        for k in 0..3 {
            round[tri[k] as usize].push(t as u32);
            let (a, b) = (tri[k], tri[(k + 1) % 3]);
            sides.push((a.min(b), a.max(b), t as u32));
        }
        for (pose, shape) in shapes.iter().enumerate() {
            let [a, b, c] = tri.map(|i| shape[i as usize]);
            let cross = (b - a).cross(c - a);
            let Some(normal) = cross.try_normalize() else { continue };
            let area = cross.length() * 0.5;
            let quadric = Quadric::plane(normal, a, area as f64);
            for &i in tri {
                errors[i as usize * shapes.len() + pose].add(&quadric);
                if pose == 0 {
                    areas[i as usize] += area;
                }
            }
        }
    }
    sides.sort_unstable();
    for side in sides.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)).filter(|side| side.len() == 1) {
        let (a, b, t) = side[0];
        (open[a as usize], open[b as usize]) = (true, true);
        for (pose, shape) in shapes.iter().enumerate() {
            let [p, q, r] = triangles[t as usize].map(|i| shape[i as usize]);
            let (from, to) = (shape[a as usize], shape[b as usize]);
            let across = (to - from).cross((q - p).cross(r - p)).normalize_or_zero();
            let quadric = Quadric::plane(across, from, EDGE * from.distance_squared(to) as f64);
            for i in [a, b] {
                errors[i as usize * shapes.len() + pose].add(&quadric);
            }
        }
    }
    let mut thinner = Thinner {
        shapes,
        worth,
        triangles: triangles.to_vec(),
        live: vec![true; triangles.len()],
        round,
        errors,
        areas,
        open,
        changed: vec![0; points],
        gone: vec![false; points],
        folds: BinaryHeap::new(),
    };
    let mut folds = Vec::with_capacity(sides.len());
    for side in sides.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
        folds.extend([thinner.fold(side[0].0, side[0].1), thinner.fold(side[0].1, side[0].0)]);
    }
    thinner.folds = folds.into();

    let mut left = triangles.len();
    let mut thinned = Vec::with_capacity(counts.len());
    for &count in counts {
        while left > count {
            let Some(Reverse((_, from, to, a, b))) = thinner.folds.pop() else { break };
            let stale = thinner.gone[from as usize] || thinner.gone[to as usize] || thinner.changed[from as usize] != a || thinner.changed[to as usize] != b;
            if !stale {
                left -= thinner.draw_in(from, to);
            }
        }
        thinned.push(thinner.triangles.iter().zip(&thinner.live).filter(|(_, live)| **live).map(|(t, _)| *t).collect());
    }
    thinned
}

impl Thinner<'_> {
    /// What drawing `from` in onto `to` costs.
    fn fold(&self, from: u32, to: u32) -> Fold {
        let (a, b, poses) = (from as usize, to as usize, self.shapes.len());
        let mut cost = 0.0;
        for (pose, shape) in self.shapes.iter().enumerate() {
            let at = shape[b];
            cost += self.errors[a * poses + pose].at(at).max(0.0) + self.errors[b * poses + pose].at(at).max(0.0);
        }
        let apart = self.shapes[0][a].distance_squared(self.shapes[0][b]) as f64;
        let cost = (cost + LENGTH * apart * (self.areas[a] + self.areas[b]) as f64) * self.worth[a].max(self.worth[b]) as f64;
        // costs are never less than nothing, so their bits are in the same order as they are
        Reverse(((cost as f32).to_bits(), from, to, self.changed[a], self.changed[b]))
    }

    /// Everything a point has a side to.
    fn beside(&self, i: u32) -> Vec<u32> {
        let mut beside: Vec<u32> = self.round[i as usize].iter().flat_map(|&t| self.triangles[t as usize]).filter(|&j| j != i).collect();
        beside.sort_unstable();
        beside.dedup();
        beside
    }

    /// Draws `from` in onto `to` and gives how many triangles that takes away: none if it would turn one over, or pinch
    /// the surface.
    fn draw_in(&mut self, from: u32, to: u32) -> usize {
        let (a, b) = (from as usize, to as usize);
        let shared = self.round[a].iter().filter(|&&t| self.triangles[t as usize].contains(&to)).count();
        // a point of an open edge goes along it or not at all
        if shared == 0 || (self.open[a] && (shared != 1 || !self.open[b])) {
            return 0;
        }
        let (beside, across) = (self.beside(from), self.beside(to));
        if beside.iter().filter(|i| across.binary_search(i).is_ok()).count() != shared {
            return 0;
        }
        let shape = &self.shapes[0];
        for &t in &self.round[a] {
            let tri = self.triangles[t as usize];
            if tri.contains(&to) {
                continue;
            }
            let facing = |tri: [u32; 3]| {
                let [p, q, r] = tri.map(|i| shape[i as usize]);
                (q - p).cross(r - p)
            };
            let (was, now) = (facing(tri), facing(tri.map(|i| if i == from { to } else { i })));
            if now.dot(was) <= 0.25 * now.length() * was.length() {
                return 0;
            }
        }
        let mut taken = 0;
        for t in std::mem::take(&mut self.round[a]) {
            if self.triangles[t as usize].contains(&to) {
                self.live[t as usize] = false;
                taken += 1;
                for i in self.triangles[t as usize].into_iter().filter(|&i| i != from) {
                    self.round[i as usize].retain(|&other| other != t);
                }
            } else {
                for i in &mut self.triangles[t as usize] {
                    if *i == from {
                        *i = to;
                    }
                }
                self.round[b].push(t);
            }
        }
        let poses = self.shapes.len();
        for pose in 0..poses {
            let quadric = self.errors[a * poses + pose];
            self.errors[b * poses + pose].add(&quadric);
        }
        self.areas[b] += self.areas[a];
        self.gone[a] = true;
        self.changed[b] += 1;
        for i in self.beside(to) {
            let folds = [self.fold(to, i), self.fold(i, to)];
            self.folds.extend(folds);
        }
        taken
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    /// A tube along Y, a metre long and 10 cm round, in rings 1 cm apart.
    fn tube() -> (Vec<Vec3>, Vec<[u32; 3]>) {
        let points = (0..=100).flat_map(|r| (0..24).map(move |k| {
            let around = k as f32 / 24.0 * TAU;
            Vec3::new(0.05 * around.cos(), r as f32 * 0.01, 0.05 * around.sin())
        })).collect();
        let at = |r: u32, k: u32| r * 24 + k % 24;
        let triangles = (0..100).flat_map(|r| (0..24).flat_map(move |k| [[at(r, k), at(r + 1, k), at(r, k + 1)], [at(r, k + 1), at(r + 1, k), at(r + 1, k + 1)]])).collect();
        (points, triangles)
    }

    /// The furthest any of `points` is from the triangles.
    fn furthest(points: &[Vec3], triangles: &[[u32; 3]]) -> f32 {
        let off = |p: Vec3| {
            triangles.iter().map(|t| {
                let [a, b, c] = t.map(|i| points[i as usize]);
                // near enough: the plane if it's over the triangle, or else its corners and the middles of its sides
                let n = (b - a).cross(c - a).normalize_or_zero();
                let over = [(a, b), (b, c), (c, a)].iter().all(|(p0, p1)| (*p1 - *p0).cross(p - *p0).dot(n) >= 0.0);
                if over { (p - a).dot(n).abs() } else { [a, b, c, (a + b) * 0.5, (b + c) * 0.5, (c + a) * 0.5].iter().map(|q| q.distance(p)).fold(f32::MAX, f32::min) }
            }).fold(f32::MAX, f32::min)
        };
        points.iter().map(|&p| off(p)).fold(0.0, f32::max)
    }

    #[test]
    fn a_tube_thinned_is_still_a_tube_and_keeps_its_ends() {
        let (points, triangles) = tube();
        let worth = vec![1.0; points.len()];
        let thinned = thin(std::slice::from_ref(&points), &worth, &triangles, &[600, 100]);
        for (left, (count, within)) in thinned.iter().zip([(600, 0.004), (100, 0.012)]) {
            assert!(left.len() <= count && left.len() > count - 4, "{} triangles for {count}", left.len());
            let off = furthest(&points, left);
            assert!(off < within, "{} triangles are {:.1} mm off", left.len(), off * 1e3);
            let ends = left.iter().flatten().map(|&i| points[i as usize].y).fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)));
            assert_eq!(ends, (0.0, 1.0));
        }
    }

    #[test]
    fn a_tube_that_bends_keeps_points_where_it_does() {
        let (points, triangles) = tube();
        let worth = vec![1.0; points.len()];
        // bent a right angle over 20 cm round its middle
        let bent: Vec<Vec3> = points.iter().map(|p| {
            let t = ((p.y - 0.4) / 0.2).clamp(0.0, 1.0);
            let hinge = Vec3::new(0.0, 0.5, 0.0);
            let turned = hinge + glam::Quat::from_rotation_z(1.5) * (*p - hinge);
            p.lerp(turned, t)
        }).collect();
        let near = |left: &[[u32; 3]]| {
            let mut used: Vec<u32> = left.iter().flatten().copied().filter(|&i| (0.35..0.65).contains(&points[i as usize].y)).collect();
            used.sort_unstable();
            used.dedup();
            used.len()
        };
        let straight = near(&thin(std::slice::from_ref(&points), &worth, &triangles, &[200])[0]);
        let both = near(&thin(&[points.clone(), bent], &worth, &triangles, &[200])[0]);
        assert!(both > 30 && both > straight + 10, "{both} points left at the bend, {straight} if it never bends");
    }
}
