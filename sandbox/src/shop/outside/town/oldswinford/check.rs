//! What the tests of each place out here go round it with: where somebody could walk, whether there's a floor under them all the way,
//! and what's stood in something else.

use glengine::glam::{Vec2, Vec3};
use glengine::physics::{Body, Shape};

/// How wide a step is that they're tried at, m, how much room they want either side of them, and how high up it's felt for.
const STEP: f32 = 0.1;
const HALF: f32 = 0.2;
const HEIGHTS: [f32; 4] = [0.3, 0.8, 1.3, 1.7];

/// How far inside something a place is, m: less than nothing outside it.
fn depth(body: &Body, at: Vec3) -> f32 {
    let Shape::Hull(hull) = &body.shape else { return f32::MIN };
    let at = body.rotation.inverse() * (at - body.position);
    hull.faces.iter().map(|face| face.offset - face.normal.dot(at)).fold(f32::MAX, f32::min)
}

pub struct Walk {
    low: Vec2,
    size: (usize, usize),
    free: Vec<bool>,
    floored: Vec<bool>,
    reached: Vec<bool>,
}

impl Walk {
    /// Everywhere that can be got to on foot from `start` between two corners of the map, over ground that's `height` high.
    pub fn new(solids: &[Body], (low, high): (Vec2, Vec2), height: impl Fn(Vec2) -> f32, start: Vec2) -> Walk {
        let size = (((high.x - low.x) / STEP) as usize, ((high.y - low.y) / STEP) as usize);
        let count = size.0 * size.1;
        let middle = |k: usize| low + Vec2::new((k % size.0) as f32 + 0.5, (k / size.0) as f32 + 0.5) * STEP;
        let heights: Vec<f32> = (0..count).map(|k| height(middle(k))).collect();
        let mut walk = Walk { low, size, free: vec![true; count], floored: vec![false; count], reached: vec![false; count] };
        for body in solids {
            let (from, to) = body.aabb();
            let cell = |v: f32, low: f32, most: usize| ((v - low) / STEP).floor().clamp(0.0, (most - 1) as f32) as usize;
            for j in cell(from.z - HALF, low.y, size.1)..=cell(to.z + HALF, low.y, size.1) {
                for i in cell(from.x - HALF, low.x, size.0)..=cell(to.x + HALF, low.x, size.0) {
                    let k = j * size.0 + i;
                    let (at, y) = (middle(k), heights[k]);
                    walk.free[k] &= HEIGHTS.iter().all(|up| depth(body, Vec3::new(at.x, y + up, at.y)) < -HALF);
                    // a kerb's height down at the most
                    walk.floored[k] |= [0.05, 0.14].iter().any(|down| depth(body, Vec3::new(at.x, y - down, at.y)) > 0.0);
                }
            }
        }
        let mut next = vec![walk.index(start).expect("they start off the map")];
        while let Some(k) = next.pop() {
            if !walk.free[k] || std::mem::replace(&mut walk.reached[k], true) {
                continue;
            }
            let (i, j) = (k % size.0, k / size.0);
            next.extend([(i > 0).then(|| k - 1), (i + 1 < size.0).then(|| k + 1), (j > 0).then(|| k - size.0), (j + 1 < size.1).then(|| k + size.0)].into_iter().flatten());
        }
        walk
    }

    fn index(&self, at: Vec2) -> Option<usize> {
        let cell = ((at - self.low) / STEP).floor();
        (cell.cmpge(Vec2::ZERO).all() && cell.x < self.size.0 as f32 && cell.y < self.size.1 as f32).then(|| cell.y as usize * self.size.0 + cell.x as usize)
    }

    /// Whether they can get to within a pace of a place.
    pub fn reaches(&self, at: Vec3) -> bool {
        (-3..=3).flat_map(|x| (-3..=3).map(move |z| Vec2::new(x as f32, z as f32) * STEP)).any(|off| self.index(Vec2::new(at.x, at.z) + off).is_some_and(|k| self.reached[k]))
    }

    /// Where they can get to and there's nothing under them.
    pub fn holes(&self) -> Vec<Vec2> {
        (0..self.reached.len()).filter(|&k| self.reached[k] && !self.floored[k]).map(|k| self.low + Vec2::new((k % self.size.0) as f32 + 0.5, (k / self.size.0) as f32 + 0.5) * STEP).collect()
    }
}

/// Whichever of `these` has any of itself more than `slack` inside something else, with where.
pub fn clashes(these: &[(String, Body)], others: &[(String, Body)], slack: f32) -> Vec<String> {
    let mut wrong = Vec::new();
    for (name, body) in these {
        let (low, high) = body.aabb();
        // feel for it all through, from a little inside its own sides
        let points: Vec<Vec3> = {
            let steps = ((high - low) / 0.12).ceil().max(Vec3::ONE);
            (0..=steps.x as usize)
                .flat_map(|x| (0..=steps.y as usize).flat_map(move |y| (0..=steps.z as usize).map(move |z| Vec3::new(x as f32, y as f32, z as f32) / steps)))
                .map(|share| low + (high - low) * share)
                .filter(|&at| depth(body, at) > 0.5 * slack)
                .collect()
        };
        for (other, there) in others {
            let (from, to) = there.aabb();
            if other == name || from.cmpgt(high).any() || to.cmplt(low).any() {
                continue;
            }
            if let Some(at) = points.iter().find(|&&at| depth(there, at) > 0.5 * slack) {
                wrong.push(format!("{name} is in {other} at {at}"));
            }
        }
    }
    wrong
}
