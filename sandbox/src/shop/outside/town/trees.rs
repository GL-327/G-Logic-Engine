//! Trees as they are in December: most of them bare, all limbs and twigs, with ivy up some of the trunks, and a few that keep their
//! leaves. How tall each is and where is the laser scan's; which kind is a guess, but for the pollarded planes by the car dealers
//! (C:7112442, 2022) and the conifers among the trees on Hagley Road's fields (C, 2013).

use super::marks::chance;
use crate::shop::outside::furniture::{clump, spray};
use crate::shop::stuff;
use glengine::glam::{Quat, Vec2, Vec3};
use glengine::physics::Rng;
use glengine::render::{Material, MeshData, Surface};
use glengine::{tube, Kit};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Lime, ash and the like: limbs that go up and out, and up again at the ends.
    Bare,
    /// The same with ivy up its trunk.
    Ivied,
    /// White-barked and fine, and hanging at the ends.
    Birch,
    /// Cut back every few years to the same knuckles.
    Pollard,
    /// Holly, yew or laurel: a dark dome to the ground.
    Evergreen,
    Conifer,
}

/// How tall the trees there are to pick from are, m.
pub const SIZES: [f32; 7] = [5.0, 7.5, 10.0, 13.0, 16.5, 20.5, 25.0];

/// Which kind there is at a place, `k`th of the list and this tall.
pub fn kind(k: u32, at: Vec2, tall: f32) -> Kind {
    // both sides of the road by the car dealers, 61 to 156 m down it
    if tall < 13.5 && at.x > 370.0 && at.x < 432.0 && at.y > 355.0 && at.y < 475.0 {
        return Kind::Pollard;
    }
    let fields = at.x > 330.0 && at.x < 470.0 && at.y > 640.0 && at.y < 780.0;
    match (chance(k, 11), tall) {
        (c, tall) if c < if fields { 0.3 } else { 0.07 } && tall > 7.0 => Kind::Conifer,
        (c, tall) if c > 0.86 && tall < 12.0 => Kind::Evergreen,
        // on the grass bank where Bath Road bends into New Road (C:7114330, 2022), and here and there
        (c, tall) if tall < 15.0 && (c > 0.72 || c > 0.35 && at.x < 60.0 && at.y > 205.0 && at.y < 300.0) => Kind::Birch,
        (c, _) if c > 0.6 => Kind::Ivied,
        _ => Kind::Bare,
    }
}

const BARK: Material = Material::new(Vec3::new(0.098, 0.083, 0.068), 0.95, 0.0, Surface::Wood);
const TWIG: Material = Material::new(Vec3::new(0.085, 0.066, 0.055), 0.95, 0.0, Surface::Plain);
const WHITE: Material = Material::new(Vec3::new(0.42, 0.41, 0.37), 0.8, 0.0, Surface::Wood);
const IVY: Material = Material::new(Vec3::new(0.022, 0.05, 0.016), 0.55, 0.0, Surface::Foliage);
const YEW: Material = Material::new(Vec3::new(0.02, 0.046, 0.02), 0.7, 0.0, Surface::Foliage);
const FIR: Material = Material::new(Vec3::new(0.024, 0.055, 0.032), 0.75, 0.0, Surface::Foliage);

pub fn made(kind: Kind, size: usize, seed: u64) -> Kit {
    let tall = SIZES[size];
    let mut rng = Rng::new(900 + 31 * seed + 7 * size as u64 + kind as u64);
    let mut mesh = MeshData::default();
    let thick = 0.0105 * tall + 0.05;
    match kind {
        Kind::Evergreen => evergreen(&mut mesh, &mut rng, tall),
        Kind::Conifer => conifer(&mut mesh, &mut rng, tall, thick),
        Kind::Pollard => pollard(&mut mesh, &mut rng, tall, thick),
        _ => bare(&mut mesh, &mut rng, kind, tall, thick),
    }
    let mut kit = Kit { mesh, parts: Vec::new() };
    let stuff = stuff::TREE;
    let half = if kind == Kind::Evergreen { 0.12 * tall } else { thick };
    kit.part(Vec3::new(-half, -0.2, -half), Vec3::new(half, 0.6 * tall, half), stuff.breaks, stuff.gives, stuff.substance, stuff.density);
    kit
}

/// A twig: a sliver that comes to a point, seen from both sides, too thin to be anything rounder.
fn twig(mesh: &mut MeshData, from: Vec3, to: Vec3, wide: f32, material: Material) {
    let way = to - from;
    let across = way.cross(Vec3::new(0.31, 0.2, 0.93)).normalize_or(Vec3::X) * wide;
    let base = mesh.vertices.len() as u32;
    let normal = across.cross(way).normalize_or(Vec3::Y);
    for p in [from - across, from + across, to] {
        mesh.add_vertex(p, normal, material);
    }
    mesh.indices.extend([0, 1, 2, 0, 2, 1].map(|k| base + k));
}

/// How a fork of a tree goes: how many it splits into, how long each is as a share of the tree, and how far it leans off the one before.
struct Fork(usize, f32, [f32; 2]);

fn bare(mesh: &mut MeshData, rng: &mut Rng, kind: Kind, tall: f32, thick: f32) {
    let birch = kind == Kind::Birch;
    let (bark, fine) = if birch { (WHITE, Material { color: Vec3::new(0.07, 0.045, 0.045), ..TWIG }) } else { (BARK, TWIG) };
    let forks = if birch {
        [Fork(5, 0.2, [0.3, 0.55]), Fork(4, 0.14, [0.35, 0.7]), Fork(4, 0.1, [0.4, 0.9]), Fork(4, 0.075, [0.4, 1.0]), Fork(3, 0.06, [0.5, 1.1])]
    } else {
        [Fork(5, 0.23, [0.4, 0.8]), Fork(3, 0.17, [0.4, 0.85]), Fork(4, 0.105, [0.45, 1.0]), Fork(4, 0.07, [0.5, 1.1]), Fork(4, 0.05, [0.5, 1.2])]
    };
    let trunk = if birch { 0.34 * tall } else { (0.2 * tall).max(1.8) };
    let lean = Vec3::new(rng.range(-0.05, 0.05), 1.0, rng.range(-0.05, 0.05)).normalize();
    mesh.append(&tube(-Vec3::Y * 0.25, lean * 0.5, thick * 1.5, thick * 1.05, 9, bark));
    mesh.append(&tube(lean * 0.5, lean * trunk, thick * 1.05, thick * 0.82, 9, bark));
    let mut tips = vec![(lean * trunk, lean, thick * 0.82)];
    let (middle, wide, high) = (0.63 * tall, if birch { 0.2 } else { 0.31 } * tall, 0.38 * tall);
    for (level, Fork(count, long, leans)) in forks.into_iter().enumerate() {
        let mut next = Vec::with_capacity(tips.len() * count);
        for (from, way, thick) in tips {
            let spin = rng.range(0.0, TAU);
            for k in 0..count {
                let round = Quat::from_axis_angle(way, spin + TAU * k as f32 / count as f32 + rng.range(-0.4, 0.4)) * way.any_orthonormal_vector();
                // one goes on, more or less, and the rest go off it
                let lean = if k == 0 { 0.15 } else { rng.range(leans[0], leans[1]) };
                let mut to = (way + round * lean).normalize();
                // up to the light at the ends, or down with their own weight
                to.y += if birch { if level > 2 { -0.45 } else { 0.05 } } else { 0.16 };
                to = to.normalize();
                let mut end = from + to * tall * long * rng.range(0.7, 1.2);
                let out = Vec3::new(end.x / wide, (end.y - middle) / high, end.z / wide);
                if out.length() > 1.0 {
                    let on = out.normalize();
                    end = Vec3::new(on.x * wide, middle + on.y * high, on.z * wide).lerp(end, 0.3);
                }
                let tip = match level {
                    0 => 0.6,
                    1 => 0.5,
                    _ => 0.45,
                };
                if level < 3 {
                    mesh.append(&tube(from, end, thick * 0.72, thick * tip, [6, 5, 3][level], if level < 2 { bark } else { fine }));
                } else {
                    twig(mesh, from, end, (thick * 0.55).clamp(0.006, 0.02), fine);
                }
                next.push((end, (end - from).normalize_or(Vec3::Y), thick * tip));
            }
        }
        tips = next;
    }
    if kind == Kind::Ivied {
        let up = (0.36 * tall).min(5.5);
        for _ in 0..(150.0 * up) as usize / 2 {
            let (h, a) = (rng.f32().powf(1.3) * up, rng.range(0.0, TAU));
            let out = Vec3::new(a.cos(), 0.0, a.sin());
            let at = lean * h.min(trunk) + Vec3::Y * (h - h.min(trunk)) + out * (thick * 1.05 + rng.range(0.0, 0.13));
            let shade = Material { color: IVY.color * rng.range(0.6, 1.7), ..IVY };
            let wide = rng.range(0.07, 0.14);
            spray(mesh, rng, at, (out + Vec3::Y * 0.3).normalize(), wide, shade);
        }
    }
}

fn pollard(mesh: &mut MeshData, rng: &mut Rng, tall: f32, thick: f32) {
    // a plane's bark comes off in plates, and what's under is pale
    let bark = Material { color: Vec3::new(0.19, 0.175, 0.135), ..BARK };
    let thick = thick * 1.35;
    let trunk = 0.42 * tall;
    mesh.append(&tube(-Vec3::Y * 0.25, Vec3::Y * trunk, thick * 1.1, thick * 0.85, 9, bark));
    for k in 0..7 {
        let a = TAU * k as f32 / 7.0 + rng.range(-0.3, 0.3);
        let out = Vec3::new(a.cos(), rng.range(0.7, 1.5), a.sin()).normalize();
        let elbow = Vec3::Y * trunk + out * tall * rng.range(0.14, 0.2);
        let knuckle = elbow + (out + Vec3::Y * 0.8).normalize() * tall * rng.range(0.1, 0.18);
        mesh.append(&tube(Vec3::Y * trunk * 0.97, elbow, thick * 0.55, thick * 0.45, 6, bark));
        mesh.append(&tube(elbow, knuckle, thick * 0.45, thick * 0.42, 6, bark));
        clump(mesh, rng, knuckle, thick * 0.85, bark);
        for _ in 0..34 {
            let way = (rng.unit_vector() * 0.75 + out * 0.4 + Vec3::Y * 0.9).normalize();
            let end = knuckle + way * tall * rng.range(0.08, 0.2);
            twig(mesh, knuckle, end, 0.011, TWIG);
            let off = rng.unit_vector() * 0.22;
            twig(mesh, knuckle.lerp(end, 0.5), end + off, 0.007, TWIG);
        }
    }
}

fn evergreen(mesh: &mut MeshData, rng: &mut Rng, tall: f32) {
    let wide = 0.34 * tall;
    for k in 0..26 {
        let up = (k as f32 + 0.5) / 26.0;
        let a = k as f32 * 2.4;
        let r = wide * (1.0 - (up - 0.3).abs().powf(1.6) * 1.5).max(0.12) * 0.75;
        let at = Vec3::new(r * a.cos(), up * tall * 0.93, r * a.sin());
        let size = 0.42 * wide * (1.1 - 0.5 * up);
        clump(mesh, rng, at, 0.9 * size, Material { color: YEW.color * 0.3, ..YEW });
        for _ in 0..100 {
            let way = (rng.unit_vector() + Vec3::new(a.cos(), 0.2, a.sin()) * 0.5).normalize();
            let shade = Material { color: YEW.color * rng.range(0.6, 1.9), ..YEW };
            let across = rng.range(0.05, 0.1) + 0.012 * tall;
            let spot = at + way * size * rng.range(0.7, 1.3);
            spray(mesh, rng, spot, way, across, shade);
        }
    }
}

fn conifer(mesh: &mut MeshData, rng: &mut Rng, tall: f32, thick: f32) {
    mesh.append(&tube(-Vec3::Y * 0.25, Vec3::Y * tall * 0.96, thick, 0.02, 7, BARK));
    let rows = (tall * 1.7) as usize;
    for row in 0..rows {
        let up = 0.1 + 0.88 * row as f32 / rows as f32;
        let reach = 0.19 * tall * (1.0 - up).powf(0.85) + 0.15;
        for k in 0..9 {
            let a = TAU * k as f32 / 9.0 + row as f32 * 0.7 + rng.range(-0.2, 0.2);
            let out = Vec3::new(a.cos(), 0.0, a.sin());
            let from = Vec3::Y * up * tall;
            let end = from + out * reach * rng.range(0.75, 1.1) - Vec3::Y * reach * 0.28;
            // a bough's flat, dark underneath, and droops
            let side = out.cross(Vec3::Y) * reach * 0.3;
            let shade = Material { color: FIR.color * rng.range(0.6, 1.4), ..FIR };
            let base = mesh.vertices.len() as u32;
            for (p, normal) in [(from, Vec3::Y), (from.lerp(end, 0.6) + side, out + Vec3::Y), (end, out + Vec3::Y * 0.4), (from.lerp(end, 0.6) - side, out + Vec3::Y)] {
                mesh.add_vertex(p, normal.normalize(), shade);
            }
            mesh.indices.extend([0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2].map(|k| base + k));
            for _ in 0..5 {
                let t = rng.range(0.35, 1.0);
                let across = rng.range(0.12, 0.24);
                let spot = from.lerp(end, t) + side * rng.range(-0.8, 0.8) * (1.3 - t) - Vec3::Y * 0.06;
                spray(mesh, rng, spot, (out + Vec3::Y * 0.5).normalize(), across, shade);
            }
        }
    }
}

/// How one looks from a hundred metres and more: enough of its limbs and twigs to be the same grey smudge against the sky.
pub fn from_afar(far: &mut MeshData, kind: Kind, size: usize, foot: Vec3, seed: u32) {
    let tall = SIZES[size];
    let thick = 0.0105 * tall + 0.05;
    let mut rng = Rng::new(seed as u64 + 5);
    match kind {
        Kind::Evergreen | Kind::Conifer => {
            let (rings, material): (&[(f32, f32)], Material) = if kind == Kind::Conifer { (&[(0.08, 0.16), (0.45, 0.1), (0.98, 0.01)], FIR) } else { (&[(0.0, 0.2), (0.35, 0.34), (0.72, 0.24), (0.98, 0.03)], YEW) };
            for two in rings.windows(2) {
                let at = |(up, wide): (f32, f32), k: usize| foot + Vec3::new((TAU * k as f32 / 6.0).cos() * wide, up, (TAU * k as f32 / 6.0).sin() * wide) * tall;
                for k in 0..6 {
                    let points = [at(two[0], k + 1), at(two[0], k), at(two[1], k), at(two[1], k + 1)];
                    let normal = (points[1] - points[0]).cross(points[2] - points[0]).normalize_or(Vec3::Y);
                    let outward = (points[0] - foot).with_y(0.0);
                    let points = if normal.dot(outward) < 0.0 { [points[3], points[2], points[1], points[0]] } else { points };
                    far.add_polygon(&points, if normal.dot(outward) < 0.0 { -normal } else { normal }, material);
                }
            }
        }
        _ => {
            let bark = if kind == Kind::Birch { WHITE } else { BARK };
            let crown = if kind == Kind::Birch { 0.18 } else { 0.28 };
            far.append(&tube(foot - Vec3::Y * 0.2, foot + Vec3::Y * 0.36 * tall, 1.2 * thick, 0.8 * thick, 4, bark));
            for k in 0..6 {
                let a = TAU * k as f32 / 6.0 + rng.range(-0.3, 0.3);
                let end = foot + Vec3::new(a.cos() * crown * 0.75, rng.range(0.62, 0.85), a.sin() * crown * 0.75) * tall;
                twig(far, foot + Vec3::Y * 0.3 * tall, end, 0.5 * thick, bark);
                for _ in 0..9 {
                    let from = (foot + Vec3::Y * 0.34 * tall).lerp(end, rng.range(0.35, 1.0));
                    let way = (rng.unit_vector() + Vec3::Y * 0.5).normalize() * tall * rng.range(0.1, 0.2);
                    twig(far, from, from + way, 0.0022 * tall + 0.012, TWIG);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tree_costs_no_more_than_a_parked_car_or_two() {
        for kind in [Kind::Bare, Kind::Ivied, Kind::Birch, Kind::Pollard, Kind::Evergreen, Kind::Conifer] {
            for (size, tall) in SIZES.iter().enumerate() {
                let kit = made(kind, size, 0);
                let triangles = kit.mesh.indices.len() / 3;
                assert!(triangles < 9000, "{kind:?} of {} m is {triangles} triangles", tall);
                let top = kit.mesh.vertices.iter().map(|v| v.position[1]).fold(0.0, f32::max);
                assert!((0.7..1.25).contains(&(top / SIZES[size])), "{kind:?} of {} m is {top} m tall", SIZES[size]);
                let mut far = MeshData::default();
                from_afar(&mut far, kind, size, Vec3::ZERO, 1);
                assert!(far.indices.len() / 3 < 260, "{kind:?} is {} triangles from far off", far.indices.len() / 3);
            }
        }
    }
}
