//! Bullet holes, cut out of what's drawn: a broken crater or a dished and torn edge, and a bore that light comes
//! through where the bullet did. What things weigh and hit is left as it was.

use crate::ballistics::Substance;
use crate::meshing::noise;
use glam::{Vec2, Vec3};
use glengine_physics::Rng;
use glengine_render::{Material, MeshData, Surface, Vertex};
use rayon::prelude::*;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::f32::consts::TAU;

/// A hole to make, in the mesh's own space.
pub(crate) struct Hole {
    /// Somewhere near the surface, and the way into it along the bore.
    pub at: Vec3,
    pub dir: Vec3,
    /// Half the bore's width, m, how much of that is left at the far end, and how far in it goes.
    pub bore: f32,
    pub narrows: f32,
    pub deep: f32,
    /// It comes out somewhere, so there's no bottom to it.
    pub open: bool,
    /// How far the broken or bent part round it reaches, m, and how far in that goes; out if it's under 0.
    pub crater: f32,
    pub sunk: f32,
    /// How far what's torn round the edge stands up, m.
    pub torn: f32,
    pub substance: Substance,
    pub inner: Material,
    /// Which way its fibers run, and how many times as far it breaks that way.
    pub grain: (Vec3, f32),
}

/// Corners round the bore.
const SIDES: usize = 12;
/// No more holes once a mesh has got this big, vertices.
const MOST: usize = 120_000;
/// Marks the bores of earlier holes and what's torn round them, which are left alone: nothing that gets shot at
/// hangs from bones.
const LINING: [u32; 3] = [u32::MAX; 3];
const BARE: Material = Material::new(Vec3::new(0.58, 0.57, 0.55), 0.35, 1.0, Surface::Plain);

/// Makes `hole` in `mesh`, keeping `faces`, what each vertex belongs to, in step. Returns false if there's no
/// surface there or no room left for more.
pub(crate) fn pierce(mesh: &mut MeshData, faces: &mut Vec<u32>, hole: &Hole, seed: u32) -> bool {
    let Some((at, out)) = struck(mesh, hole.at - hole.dir * 0.05, hole.dir, 0.1).filter(|_| mesh.vertices.len() < MOST) else { return false };
    let inward = -out;
    let (grain, long) = hole.grain;
    let grain = grain.reject_from(out).normalize_or(out.any_orthonormal_vector());
    let cross = out.cross(grain);
    let brittle = matches!(hole.substance, Substance::Brick | Substance::Stone | Substance::Concrete | Substance::Plaster | Substance::Earth);
    let metal = matches!(hole.substance, Substance::Steel | Substance::Iron | Substance::Aluminium);
    let broken = brittle || hole.substance == Substance::Wood;
    let wide = hole.crater.max(hole.bore * 1.3);
    let reach = wide * if brittle { 1.7 } else { 1.2 } * long;

    // the far side of something thin needn't be split as finely as this one
    let off = |p: Vec3| {
        let deep = (p - at).dot(inward);
        ((p - at - inward * deep).length_squared() + ((deep.abs() - hole.sunk.abs()).max(0.0) * 5.0).powi(2)).sqrt()
    };
    let orig_verts = mesh.vertices.len();
    let (near, far_indices) = split_near(mesh, faces, at, off, reach, wide * long, (wide / 4.0).clamp(0.0012, 0.02));

    // how far out something is, 1 at the crater's broken edge
    let outness = |p: Vec3| {
        let flat = Vec2::new((p - at).dot(grain) / long, (p - at).dot(cross)) / wide;
        let ragged = noise(Vec3::new(flat.x * 1.6, flat.y * 1.6, 7.0), seed) + 0.5 * noise(Vec3::new(flat.x * 4.0, flat.y * 4.0, 3.0), seed ^ 5);
        flat.length() * (1.0 + if metal { 0.1 } else { 0.45 } * ragged)
    };
    let mut moved = vec![false; mesh.vertices.len()];
    let mut seen = vec![false; mesh.vertices.len()];
    for &i in near.iter().flatten() {
        if std::mem::replace(&mut seen[i as usize], true) {
            continue;
        }
        let v = &mut mesh.vertices[i as usize];
        let p = Vec3::from(v.position);
        let (in_by, r) = ((p - at).dot(inward), outness(p));
        // the far side of something thin stays where it is
        if in_by > hole.sunk.abs().max(hole.bore * 0.5) || in_by < -wide {
            continue;
        }
        // what's nearly on the broken edge goes onto it, or the edge would zigzag round triangles
        let on_edge = broken && (r - 1.0).abs() < 0.14;
        let (p, r) = if on_edge { (at + (p - at - inward * in_by) / r + inward * in_by, 1.0) } else { (p, r) };
        v.position = p.to_array();
        let to = if broken {
            let flat = Vec3::new((p - at).dot(grain) / long, (p - at).dot(cross), 0.0) / wide;
            let chunks = noise(flat * if long > 1.0 { Vec3::new(1.0, 11.0, 1.0) } else { Vec3::splat(4.5) }, seed ^ 11);
            let sunk = hole.sunk * (1.0 - r * r).max(0.0).powf(0.6) * (1.0 + 0.7 * chunks);
            if r < 1.0 && in_by < sunk { sunk - in_by } else { 0.0 }
        } else {
            hole.sunk * (1.0 - r).max(0.0).powi(2)
        };
        if to != 0.0 {
            v.position = (p + inward * to).to_array();
            v.rest = v.position;
            moved[i as usize] = true;
        }
        let dusty = (1.0 - (r - 1.0).max(0.0) / 0.7) * (0.45 + 0.4 * noise(p * (6.0 / wide), seed ^ 23));
        if brittle && r < 1.7 && dusty > 0.0 {
            v.color = Vec3::from(v.color).lerp(hole.inner.color, dusty.min(0.7)).to_array();
        }
        // paint flakes off where the metal's bent
        if metal && r < 0.75 + 0.3 * noise(p * (5.0 / wide), seed ^ 31) {
            (v.color, v.roughness, v.metallic, v.surface) = (BARE.color.to_array(), BARE.roughness, BARE.metallic, BARE.surface as u32);
        }
    }

    let mut left: Vec<[Vertex; 3]> = Vec::new();
    for tri in &near {
        if tri.iter().all(|&i| !moved[i as usize] && Vec3::from(mesh.vertices[i as usize].position).distance(at) > hole.bore * 2.0) {
            mesh.indices.extend(tri);
            continue;
        }
        let mut corners = tri.map(|i| mesh.vertices[i as usize]);
        let places = corners.map(|v| Vec3::from(v.position));
        let normal = (places[1] - places[0]).cross(places[2] - places[0]);
        if normal.length_squared() < 1e-16 {
            continue;
        }
        if tri.iter().any(|&i| moved[i as usize]) {
            let normal = normal.normalize();
            for (v, p) in corners.iter_mut().zip(places) {
                if broken {
                    let streaks = if long > 1.0 { noise(Vec3::new(p.dot(grain) * 0.1, p.dot(cross), 0.0) * 900.0, seed) } else { noise(p * 260.0, seed) };
                    let deep = 1.0 - 0.45 * ((p - at).dot(inward) / hole.sunk.abs().max(1e-3)).clamp(0.0, 1.0);
                    v.color = (hole.inner.color * (1.0 + 0.4 * streaks) * deep).to_array();
                    (v.roughness, v.metallic, v.surface) = (1.0, 0.0, hole.inner.surface as u32);
                    v.normal = normal.to_array();
                } else {
                    v.normal = (Vec3::from(v.normal) + normal * 1.5).normalize_or(normal).to_array();
                }
            }
        }
        left.push(corners);
    }

    let face = faces.iter().max().map_or(0, |f| f + 1);
    if hole.deep > hole.sunk.max(0.0) {
        bore(mesh, faces, &mut left, at, hole, face, seed);
    }
    for tri in left {
        add(mesh, faces, &tri, face);
    }
    tidy_local(mesh, faces, orig_verts);
    mesh.indices.extend_from_slice(&far_indices);
    if mesh.vertices.len() > MOST * 9 / 10 {
        tidy(mesh, faces);
    }
    true
}

fn add(mesh: &mut MeshData, faces: &mut Vec<u32>, polygon: &[Vertex], face: u32) {
    let base = mesh.vertices.len() as u32;
    mesh.vertices.extend_from_slice(polygon);
    faces.resize(mesh.vertices.len(), face);
    for k in 1..polygon.len() as u32 - 1 {
        mesh.indices.extend([base, base + k, base + k + 1]);
    }
}

/// Where a line first meets the front of a mesh within `far` of `from`, and the way it faces there.
fn struck(mesh: &MeshData, from: Vec3, way: Vec3, far: f32) -> Option<(Vec3, Vec3)> {
    let hits = mesh.indices.par_chunks(3).filter(|t| mesh.vertices[t[0] as usize].bones != LINING).filter_map(|tri| {
        let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| Vec3::from(mesh.vertices[i as usize].position));
        let (ab, ac) = (b - a, c - a);
        let normal = ab.cross(ac);
        let facing = -normal.dot(way);
        if facing <= normal.length() * 0.05 {
            return None;
        }
        let t = (from - a).dot(normal) / facing;
        let off = (from - a).cross(way);
        let (u, v) = (ac.dot(off) / facing, -ab.dot(off) / facing);
        ((0.0..far).contains(&t) && u >= -1e-4 && v >= -1e-4 && u + v <= 1.0002).then(|| (t, normal.normalize()))
    });
    let (t, normal) = hits.min_by(|a, b| a.0.total_cmp(&b.0))?;
    Some((from + way * t, normal))
}

/// An edge by where its ends are, as faces that meet at a hard edge don't share their vertices.
type Edge = ([u32; 3], [u32; 3]);

/// Far quicker than the usual hash, which has to stand up to people choosing what goes in.
#[derive(Default)]
struct Mixed(u64);

impl Hasher for Mixed {
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 29)
    }

    fn write(&mut self, bytes: &[u8]) {
        for part in bytes.chunks(4) {
            let part = part.iter().fold(0, |all, &b| all << 8 | b as u64);
            self.0 = (self.0.rotate_left(5) ^ part).wrapping_mul(0x517c_c1b7_2722_0a95);
        }
    }
}

/// Triangles being split, and which of them each edge goes round.
struct Splitting<'a> {
    mesh: &'a mut MeshData,
    faces: &'a mut Vec<u32>,
    triangles: Vec<[u32; 3]>,
    round: HashMap<Edge, usize, BuildHasherDefault<Mixed>>,
}

impl Splitting<'_> {
    fn at(&self, i: u32) -> Vec3 {
        Vec3::from(self.mesh.vertices[i as usize].position)
    }

    fn edge(&self, t: usize, k: usize) -> Edge {
        let tri = self.triangles[t];
        // 0 and -0 are the same place
        let key = |i: u32| (self.at(i) + Vec3::ZERO).to_array().map(f32::to_bits);
        (key(tri[k]), key(tri[(k + 1) % 3]))
    }

    /// Which edge is longest, the same one seen from both sides even if two are level.
    fn longest(&self, t: usize) -> usize {
        let tri = self.triangles[t];
        let long = |k: usize| {
            let (a, b) = self.edge(t, k);
            (self.at(tri[k]).distance_squared(self.at(tri[(k + 1) % 3])), a.max(b), a.min(b))
        };
        (0..3).max_by(|&a, &b| long(a).partial_cmp(&long(b)).unwrap()).unwrap()
    }

    /// Halves a triangle across its longest edge, and whatever's on the other side of that with it, so nothing's
    /// left with a corner part way along an edge. What's there may have a longer one that has to go first. Halving
    /// the longest never makes slivers.
    fn halve(&mut self, t: usize, changed: &mut Vec<usize>) {
        let mut waiting = vec![t];
        while let Some(&t) = waiting.last() {
            let k = self.longest(t);
            let (from, to) = self.edge(t, k);
            let over = self.round.get(&(to, from)).copied();
            // where edges are as long as each other, or corners lie on one another, that can come round to one that's waiting
            // already, and they'd wait on each other for ever
            if let Some(n) = over.filter(|&n| self.edge(n, self.longest(n)) != (to, from) && !waiting.contains(&n)) {
                waiting.push(n);
                continue;
            }
            waiting.pop();
            let (a, b) = (self.triangles[t][k], self.triangles[t][(k + 1) % 3]);
            let middle = self.middle(a, b);
            self.part(t, k, middle, changed);
            if let Some(n) = over {
                let k = self.longest(n);
                let (c, d) = (self.triangles[n][k], self.triangles[n][(k + 1) % 3]);
                let middle = if (c, d) == (b, a) { middle } else { self.middle(c, d) };
                self.part(n, k, middle, changed);
            }
        }
    }

    fn middle(&mut self, a: u32, b: u32) -> u32 {
        let middle = between(&self.mesh.vertices[a as usize], &self.mesh.vertices[b as usize], 0.5);
        self.mesh.vertices.push(middle);
        self.faces.push(self.faces[a as usize]);
        self.mesh.vertices.len() as u32 - 1
    }

    fn part(&mut self, t: usize, k: usize, middle: u32, changed: &mut Vec<usize>) {
        self.round.remove(&self.edge(t, k));
        let [a, b, c] = std::array::from_fn(|j| self.triangles[t][(k + j) % 3]);
        self.triangles[t] = [a, middle, c];
        self.triangles.push([middle, b, c]);
        for t in [t, self.triangles.len() - 1] {
            for k in 0..3 {
                self.round.insert(self.edge(t, k), t);
            }
            changed.push(t);
        }
    }
}

fn closest_point_on_triangle(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return b + (c - b) * w;
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = vc * denom;
    a + ab * v + ac * w
}

fn edge_too_long(from: Vec3, to: Vec3, off: &impl Fn(Vec3) -> f32, wide: f32, fine: f32) -> bool {
    let min_off = (0..5).map(|j| off(from.lerp(to, j as f32 / 4.0))).fold(f32::MAX, f32::min);
    from.distance(to) > fine.max((min_off - wide) * 1.2)
}

/// Splits triangles less than `wide` off until their edges are no longer than `fine`, and others the longer the
/// further off they are. Works only on the local active triangle subset within `reach * 4.5` of `at`, returning
/// `(near_triangles, untouched_far_indices)`.
fn split_near(
    mesh: &mut MeshData,
    faces: &mut Vec<u32>,
    at: Vec3,
    off: impl Fn(Vec3) -> f32 + Sync,
    reach: f32,
    wide: f32,
    fine: f32,
) -> (Vec<[u32; 3]>, Vec<u32>) {
    let local_reach = reach.max(wide) * 4.5;
    let indices = std::mem::take(&mut mesh.indices);
    let mut far_indices = Vec::with_capacity(indices.len());
    let mut triangles = Vec::new();
    // a wall shot many times has hundreds of thousands of triangles and each is looked at, so they're shared out
    let vertices = &mesh.vertices;
    let near: Vec<bool> = indices
        .par_chunks_exact(3)
        .map(|t| {
            if vertices[t[0] as usize].bones == LINING {
                return false;
            }
            let p = [t[0], t[1], t[2]].map(|i| Vec3::from(vertices[i as usize].position));
            let closest = closest_point_on_triangle(at, p[0], p[1], p[2]);
            off(closest) < local_reach || (0..3).any(|k| edge_too_long(p[k], p[(k + 1) % 3], &off, wide, fine))
        })
        .collect();
    for (t, near_hit) in indices.as_chunks::<3>().0.iter().zip(near) {
        let tri = [t[0], t[1], t[2]];
        if near_hit {
            triangles.push(tri);
        } else {
            far_indices.extend_from_slice(&tri);
        }
    }
    let far_count = far_indices.len() / 3;
    let mut all = Splitting { mesh, faces, triangles, round: HashMap::default() };
    let too_long = |all: &Splitting, t: usize| {
        let tri = all.triangles[t];
        (0..3).any(|k| edge_too_long(all.at(tri[k]), all.at(tri[(k + 1) % 3]), &off, wide, fine))
    };
    let mut left: Vec<usize> = (0..all.triangles.len()).filter(|&t| too_long(&all, t)).collect();
    if !left.is_empty() {
        all.round = (0..all.triangles.len()).flat_map(|t| [0, 1, 2].map(|k| (t, k))).map(|(t, k)| (all.edge(t, k), t)).collect();
    }
    while let Some(t) = left.pop() {
        if too_long(&all, t) && far_count + all.triangles.len() < MOST {
            all.halve(t, &mut left);
        }
    }
    let (near, far): (Vec<_>, Vec<_>) = all.triangles.iter().partition(|tri| tri.iter().any(|&i| off(all.at(i)) < reach));
    all.mesh.indices = far.into_flattened();
    (near, far_indices)
}

/// The same from either end, to the last bit, or light would show between triangles that share an edge.
fn between(a: &Vertex, b: &Vertex, t: f32) -> Vertex {
    if a.position > b.position {
        return between(b, a, 1.0 - t);
    }
    let mix = |x: [f32; 3], y: [f32; 3]| Vec3::from(x).lerp(Vec3::from(y), t).to_array();
    Vertex {
        position: mix(a.position, b.position),
        normal: Vec3::from(mix(a.normal, b.normal)).normalize_or(Vec3::from(a.normal)).to_array(),
        color: mix(a.color, b.color),
        rest: mix(a.rest, b.rest),
        roughness: a.roughness + (b.roughness - a.roughness) * t,
        metallic: a.metallic + (b.metallic - a.metallic) * t,
        ..*a
    }
}

/// What's left of a polygon where `side` is at least 0.
fn clip(polygon: &[Vertex], side: impl Fn(Vec3) -> f32) -> Vec<Vertex> {
    let mut left = Vec::with_capacity(polygon.len() + 1);
    for (k, a) in polygon.iter().enumerate() {
        let b = &polygon[(k + 1) % polygon.len()];
        let (da, db) = (side(Vec3::from(a.position)), side(Vec3::from(b.position)));
        if da >= 0.0 {
            left.push(*a);
        }
        if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
            let (a, b, t) = if a.position > b.position { (b, a, db / (db - da)) } else { (a, b, da / (da - db)) };
            left.push(between(a, b, t));
        }
    }
    if left.len() < 3 { Vec::new() } else { left }
}

/// Cuts the bore out of `left`, then lines it, closes its end and tears its edge.
fn bore(mesh: &mut MeshData, faces: &mut Vec<u32>, left: &mut Vec<[Vertex; 3]>, at: Vec3, hole: &Hole, face: u32, seed: u32) {
    let mut rng = Rng::new(seed as u64 ^ 0x51ab);
    let dir = hole.dir;
    let side = dir.any_orthonormal_vector();
    let up = dir.cross(side);
    let flat = |p: Vec3| Vec2::new((p - at).dot(side), (p - at).dot(up));
    let jagged = match hole.substance {
        Substance::Steel | Substance::Iron | Substance::Aluminium => 0.12,
        Substance::Rubber | Substance::Soft => 0.2,
        _ => 0.3,
    };
    let corners: [Vec2; SIDES] = std::array::from_fn(|i| Vec2::from_angle((i as f32 + rng.range(-0.25, 0.25)) / SIDES as f32 * TAU) * hole.bore * (1.0 + rng.range(-jagged, jagged)));
    let widest = corners.iter().map(|c| c.length()).fold(0.0, f32::max);
    let level = hole.sunk.abs() + hole.bore * 2.5;

    let mut rims: [Vec<(Vertex, Vertex)>; SIDES] = std::array::from_fn(|_| Vec::new());
    for tri in std::mem::take(left) {
        let p = tri.map(|v| Vec3::from(v.position));
        let normal = (p[1] - p[0]).cross(p[2] - p[0]);
        let middle = (p[0] + p[1] + p[2]) / 3.0;
        let off = (0..3).map(|k| {
            let (a, b) = (flat(p[k]), flat(p[(k + 1) % 3]));
            (a + (b - a) * (-a.dot(b - a) / (b - a).length_squared().max(1e-12)).clamp(0.0, 1.0)).length()
        });
        // it's facing out, so it goes round the other way seen along `dir`
        let over = (0..3).all(|k| flat(p[k]).perp_dot(flat(p[(k + 1) % 3])) <= 0.0);
        if normal.dot(dir) >= 0.0 || (middle - at).dot(dir).abs() > level || (!over && off.fold(f32::MAX, f32::min) > widest) {
            left.push(tri);
            continue;
        }
        for i in 0..SIDES {
            let (a, b) = (corners[i], corners[(i + 1) % SIDES]);
            let wedge = clip(&clip(&tri, |p| a.perp_dot(flat(p))), |p| flat(p).perp_dot(b));
            let edge = (b - a).normalize();
            let outside = |p: Vec3| (flat(p) - a).perp_dot(edge);
            let kept = clip(&wedge, outside);
            for (k, v) in kept.iter().enumerate() {
                let next = &kept[(k + 1) % kept.len()];
                if [v, next].iter().all(|v| outside(Vec3::from(v.position)).abs() < 1e-5) && v.position != next.position {
                    rims[i].push((*v, *next));
                }
            }
            for k in 1..kept.len().max(1) - 1 {
                left.push([kept[0], kept[k], kept[k + 1]]);
            }
        }
    }

    // down the bore it gets darker, as little light gets in
    let down = [hole.sunk.max(0.0) + hole.bore * 1.5, hole.deep];
    let wall = |p: Vec3, normal: Vec3, dark: f32| {
        let mut one = MeshData::default();
        one.add_vertex(p, normal, Material { color: hole.inner.color * dark, roughness: hole.inner.roughness.max(0.5), ..hole.inner });
        Vertex { bones: LINING, ..one.vertices[0] }
    };
    let end = at + dir * hole.deep;
    for (i, rim) in rims.iter().enumerate() {
        let out = (side * corners[i].x + up * corners[i].y).normalize();
        for (from, to) in rim {
            let (from, to) = (Vec3::from(from.position), Vec3::from(to.position));
            let mut last = (to, from, 0.4);
            for (z, dark) in down.into_iter().zip([0.1, 0.03]) {
                let narrow = 1.0 + (hole.narrows - 1.0) * (z / hole.deep).clamp(0.0, 1.0);
                let sunk = |p: Vec3| at + (side * flat(p).x + up * flat(p).y) * narrow + dir * z.max((p - at).dot(dir) + 1e-4).min(hole.deep.max((p - at).dot(dir)));
                let next = (sunk(to), sunk(from), dark);
                add(mesh, faces, &[wall(last.0, -out, last.2), wall(last.1, -out, last.2), wall(next.1, -out, next.2), wall(next.0, -out, next.2)], face + 1);
                last = next;
            }
            if !hole.open {
                add(mesh, faces, &[wall(last.0, -dir, 0.05), wall(last.1, -dir, 0.05), wall(end, -dir, 0.05)], face + 1);
            }
        }
        // a tongue of what was there, bent or torn up off the edge
        let along = |p: Vec3| (flat(p) - corners[i]).dot(corners[(i + 1) % SIDES] - corners[i]);
        let ends = rim.iter().flat_map(|(a, b)| [a, b]).map(|v| Vec3::from(v.position));
        let Some((a, b)) = ends.clone().min_by(|a, b| along(*a).total_cmp(&along(*b))).zip(ends.max_by(|a, b| along(*a).total_cmp(&along(*b)))) else { continue };
        if hole.torn <= 0.0 || rng.range(0.0, 1.0) < 0.25 {
            continue;
        }
        let (grain, long) = hole.grain;
        let radial = if long > 1.0 { grain * grain.dot(out).signum() } else { out };
        let tip = (a + b) * 0.5 + (radial * rng.range(0.2, if long > 1.0 { 2.2 } else { 0.9 }) - dir * rng.range(0.5, 1.2)) * hole.torn * rng.range(0.5, 1.3);
        let normal = (b - a).cross(tip - a).normalize_or(-dir);
        let stuff = if matches!(hole.substance, Substance::Steel | Substance::Iron | Substance::Aluminium) { BARE } else { hole.inner };
        for (corners, normal) in [([a, b, tip], normal), ([b, a, tip], -normal)] {
            let mut tongue = MeshData::default();
            tongue.add_polygon(&corners, normal, stuff);
            tongue.vertices.iter_mut().for_each(|v| v.bones = LINING);
            add(mesh, faces, &tongue.vertices, face + 1);
        }
    }
}

/// Drops newly created vertices (`>= orig_verts`) nothing in the local subset uses any more,
/// leaving untouched far vertices and indices alone.
fn tidy_local(mesh: &mut MeshData, faces: &mut Vec<u32>, orig_verts: usize) {
    let added = mesh.vertices.len().saturating_sub(orig_verts);
    if added == 0 {
        return;
    }
    let mut kept = vec![u32::MAX; added];
    let mut vertices = Vec::with_capacity(added);
    let mut of = Vec::with_capacity(added);
    for i in &mut mesh.indices {
        let old = *i as usize;
        if old < orig_verts {
            continue;
        }
        let local = old - orig_verts;
        if kept[local] == u32::MAX {
            kept[local] = (orig_verts + vertices.len()) as u32;
            vertices.push(mesh.vertices[old]);
            of.push(faces[old]);
        }
        *i = kept[local];
    }
    mesh.vertices.truncate(orig_verts);
    faces.truncate(orig_verts);
    mesh.vertices.extend(vertices);
    faces.extend(of);
}

/// Drops the vertices nothing uses any more.
fn tidy(mesh: &mut MeshData, faces: &mut Vec<u32>) {
    let mut kept = vec![u32::MAX; mesh.vertices.len()];
    let (mut vertices, mut of) = (Vec::new(), Vec::new());
    for i in &mut mesh.indices {
        let old = *i as usize;
        if kept[old] == u32::MAX {
            kept[old] = vertices.len() as u32;
            vertices.push(mesh.vertices[old]);
            of.push(faces[old]);
        }
        *i = kept[old];
    }
    (mesh.vertices, *faces) = (vertices, of);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Film pinched shut has triangles folded flat on themselves, two of whose corners are one. Such a one is on the other side
    /// of its own edge, and waited for itself to be split for ever.
    #[test]
    fn a_triangle_folded_flat_on_itself_can_be_split() {
        let mut mesh = MeshData::cuboid(Vec3::new(0.2, 0.01, 0.2), Material::WOOD);
        for t in mesh.indices.clone().chunks(3) {
            mesh.indices.splice(0..0, [t[0], t[1], t[0], t[1], t[2], t[1], t[2], t[0], t[2]]);
        }
        let mut faces = vec![0; mesh.vertices.len()];
        let hole = Hole { at: Vec3::new(0.01, 0.01, 0.02), dir: Vec3::NEG_Y, bore: 0.004, narrows: 1.0, deep: 0.02, open: true, crater: 0.01, sunk: 0.0, torn: 0.0, substance: Substance::Soft, inner: Material::WOOD, grain: (Vec3::X, 1.0) };
        pierce(&mut mesh, &mut faces, &hole, 3);
        assert!(mesh.vertices.len() < 100_000);
    }

    /// A board 0.4 m square and `thick`, facing up and down, shot straight down in the middle.
    fn shot(thick: f32, substance: Substance, crater: f32, sunk: f32) -> MeshData {
        let mut mesh = MeshData::cuboid(Vec3::new(0.2, thick * 0.5, 0.2), Material::WOOD);
        let mut faces = vec![0; mesh.vertices.len()];
        let hole = |way: f32| Hole {
            at: Vec3::new(0.01, -way * thick * 0.5, 0.02),
            dir: Vec3::Y * way,
            bore: 0.004,
            narrows: 1.0,
            deep: thick,
            open: true,
            crater,
            sunk,
            torn: 0.0,
            substance,
            inner: Material::WOOD,
            grain: (Vec3::X, 1.0),
        };
        assert!(pierce(&mut mesh, &mut faces, &hole(-1.0), 3) && pierce(&mut mesh, &mut faces, &hole(1.0), 4));
        assert_eq!(faces.len(), mesh.vertices.len());
        mesh
    }

    /// Whether a line down at `x`, `z` gets through.
    fn clear(mesh: &MeshData, x: f32, z: f32) -> bool {
        struck(mesh, Vec3::new(x, 1.0, z), Vec3::NEG_Y, 2.0).is_none()
    }

    #[test]
    fn light_comes_through_where_a_bullet_did_and_nowhere_else() {
        for (substance, crater, sunk) in [(Substance::Wood, 0.006, 0.002), (Substance::Steel, 0.01, 0.003), (Substance::Brick, 0.02, 0.008)] {
            let mesh = shot(0.03, substance, crater, sunk);
            assert!(clear(&mesh, 0.01, 0.02), "{substance:?} isn't holed");
            let mut rng = Rng::new(9);
            for _ in 0..1500 {
                let (x, z) = (rng.range(-0.199, 0.199), rng.range(-0.199, 0.199));
                let off = Vec2::new(x - 0.01, z - 0.02).length();
                assert!(off < 0.0061 || !clear(&mesh, x, z), "{substance:?} has a gap {:.1} mm from the hole", off * 1e3);
            }
        }
    }

    #[test]
    fn brick_loses_a_crater_and_keeps_its_far_side() {
        let mut mesh = MeshData::cuboid(Vec3::new(0.11, 0.03, 0.05), Material::BRICK);
        let mut faces = vec![0; mesh.vertices.len()];
        // near enough an edge to break out of it
        let hole = Hole {
            at: Vec3::new(0.0, 0.03, 0.04),
            dir: Vec3::NEG_Y,
            bore: 0.004,
            narrows: 1.0,
            deep: 0.02,
            open: false,
            crater: 0.025,
            sunk: 0.012,
            torn: 0.0,
            substance: Substance::Brick,
            inner: Material::BRICK.broken(),
            grain: (Vec3::X, 1.0),
        };
        assert!(pierce(&mut mesh, &mut faces, &hole, 3));
        let top = |x: f32, z: f32| struck(&mesh, Vec3::new(x, 1.0, z), Vec3::NEG_Y, 2.0).map(|h| h.0.y);
        assert!(top(0.0, 0.034).is_some_and(|y| y < 0.028), "{:?}", top(0.0, 0.034));
        assert!(top(0.0, 0.049).is_some_and(|y| y < 0.0295), "{:?}", top(0.0, 0.049));
        assert!(top(0.08, 0.0).is_some_and(|y| (y - 0.03).abs() < 1e-4));
        let under = struck(&mesh, Vec3::new(0.0, -1.0, 0.04), Vec3::Y, 2.0).map(|h| h.0.y);
        assert!(under.is_some_and(|y| (y + 0.03).abs() < 1e-4), "{under:?}");
    }
}
