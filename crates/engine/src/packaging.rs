//! Boxes, tins, bottles, bags and jars, drawn with a print wrapped round them. All stand with their middle at the origin and
//! their front towards +z.
//!
//! Every pack uses its print the same way: the left five eighths is the front, the rest is what goes on the sides, with its
//! lowest three tenths kept for the top.

use glam::{Vec2, Vec3};
use glengine_render::{Material, MeshData, Surface};
use std::f32::consts::TAU;

/// How much of a pack to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detail {
    /// All round, for one that's been taken off its shelf.
    Whole,
    /// What can be seen of it on a shelf: no back, no underneath.
    Shelved,
    /// From across the shop: its front and not much else.
    Far,
}

const FRONT: [Vec2; 2] = [Vec2::ZERO, Vec2::new(0.625, 1.0)];
const SIDE: [Vec2; 2] = [Vec2::new(0.625, 0.0), Vec2::new(1.0, 0.7)];
const TOP: [Vec2; 2] = [Vec2::new(0.625, 0.7), Vec2::ONE];

/// Card or film printed all over, with the slight shine of either. `gloss` is how rough that is.
pub fn printed(gloss: f32) -> Material {
    Material::new(Vec3::splat(0.8), gloss, 0.0, Surface::Print)
}

/// A box, which is most of what a shop sells.
pub fn carton(half: Vec3, print: u32, gloss: f32, detail: Detail) -> MeshData {
    let mut mesh = MeshData::default();
    let (ink, h) = (printed(gloss), half);
    // corners in order round each face seen from outside, from the top left of its print
    let mut face = |a: Vec3, b: Vec3, c: Vec3, d: Vec3, place: [Vec2; 2]| mesh.add_print([d, c, b, a], print, Vec2::new(place[0].x, place[1].y), Vec2::new(place[1].x, place[0].y), ink);
    let at = |x: f32, y: f32, z: f32| Vec3::new(x * h.x, y * h.y, z * h.z);
    face(at(-1.0, 1.0, 1.0), at(1.0, 1.0, 1.0), at(1.0, -1.0, 1.0), at(-1.0, -1.0, 1.0), FRONT);
    if detail == Detail::Far {
        return mesh;
    }
    face(at(-1.0, 1.0, -1.0), at(1.0, 1.0, -1.0), at(1.0, 1.0, 1.0), at(-1.0, 1.0, 1.0), TOP);
    face(at(1.0, 1.0, 1.0), at(1.0, 1.0, -1.0), at(1.0, -1.0, -1.0), at(1.0, -1.0, 1.0), SIDE);
    face(at(-1.0, 1.0, -1.0), at(-1.0, 1.0, 1.0), at(-1.0, -1.0, 1.0), at(-1.0, -1.0, -1.0), SIDE);
    if detail == Detail::Whole {
        face(at(1.0, 1.0, -1.0), at(-1.0, 1.0, -1.0), at(-1.0, -1.0, -1.0), at(1.0, -1.0, -1.0), FRONT);
        face(at(-1.0, -1.0, 1.0), at(1.0, -1.0, 1.0), at(1.0, -1.0, -1.0), at(-1.0, -1.0, -1.0), TOP);
    }
    mesh
}

/// One ring of something turned: how high it is, how far out, and what the stretch up to the next one is made of.
#[derive(Clone, Copy, Debug)]
pub struct Turned {
    pub y: f32,
    pub radius: f32,
    pub stuff: Material,
    /// The stretch up to the next ring carries the print, from this far down it (1 is the bottom).
    pub label: Option<f32>,
}

impl Turned {
    pub fn plain(y: f32, radius: f32, stuff: Material) -> Turned {
        Turned { y, radius, stuff, label: None }
    }

    pub fn label(y: f32, radius: f32, gloss: f32, down: f32) -> Turned {
        Turned { y, radius, stuff: printed(gloss), label: Some(down) }
    }
}

/// Anything round: a tin, a jar, a bottle. Rings from the bottom up; the print goes round twice, its front facing front and back.
pub fn turned(rings: &[Turned], print: u32, detail: Detail) -> MeshData {
    let mut mesh = MeshData::default();
    let sides = match detail {
        Detail::Whole => 16,
        Detail::Shelved => 12,
        Detail::Far => 6,
    };
    // the back half is only drawn off the shelf
    let (from, to) = if detail == Detail::Whole { (0, sides) } else { (0, sides / 2) };
    // starts at the left, seen from the front, and goes round by the front
    let way = |k: usize| {
        let angle = -0.25 * TAU + k as f32 / sides as f32 * TAU;
        Vec3::new(angle.sin(), 0.0, angle.cos())
    };
    for pair in rings.windows(2) {
        let (low, high) = (pair[0], pair[1]);
        if low.y == high.y && low.radius == high.radius {
            continue;
        }
        let slope = Vec2::new(high.y - low.y, low.radius - high.radius).normalize_or(Vec2::X);
        let base = mesh.vertices.len() as u32;
        for k in from..=to {
            let out = way(k);
            let normal = (out * slope.x + Vec3::Y * slope.y).normalize();
            let across = 2.0 * k as f32 / sides as f32 * 0.625;
            for (ring, down) in [(low, low.label), (high, low.label.map(|d| high.label.unwrap_or(d - (high.y - low.y))))] {
                let at = out * ring.radius + Vec3::Y * ring.y;
                match down {
                    // the second time round starts again at the print's left
                    Some(down) => mesh.add_moved_vertex(at, Vec3::new(if across > 0.625 { across - 0.625 } else { across }, down, print as f32), normal, low.stuff),
                    None => mesh.add_vertex(at, normal, low.stuff),
                }
            }
        }
        for k in 0..(to - from) as u32 {
            let i = base + k * 2;
            mesh.indices.extend([i, i + 2, i + 1, i + 1, i + 2, i + 3]);
        }
    }
    // lids
    for (ring, up, wanted) in [(rings[rings.len() - 1], Vec3::Y, detail != Detail::Far), (rings[0], Vec3::NEG_Y, detail == Detail::Whole)] {
        if !wanted || ring.radius < 0.002 {
            continue;
        }
        let stuff = if ring.label.is_some() { Material { surface: Surface::Plain, ..ring.stuff } } else { ring.stuff };
        let rim: Vec<Vec3> = (0..sides).map(|k| way(k) * ring.radius + Vec3::Y * ring.y).collect();
        let rim: Vec<Vec3> = if up.y > 0.0 { rim } else { rim.into_iter().rev().collect() };
        mesh.add_polygon(&rim, up, stuff);
    }
    mesh
}

const TINPLATE: Material = Material::new(Vec3::new(0.62, 0.62, 0.63), 0.3, 1.0, Surface::Metal);

/// A food tin: rolled rims, paper round it.
pub fn tin(radius: f32, half: f32, print: u32, detail: Detail) -> MeshData {
    let rim = (0.004_f32).min(half * 0.1);
    turned(
        &[
            Turned::plain(-half, radius, TINPLATE),
            Turned::label(-half + rim, radius * 0.985, 0.35, 1.0),
            Turned { label: Some(0.0), ..Turned::plain(half - rim, radius * 0.985, TINPLATE) },
            Turned::plain(half, radius, TINPLATE),
            Turned::plain(half - rim * 0.8, radius * 0.9, TINPLATE),
        ],
        print,
        detail,
    )
}

/// A drinks can: necked in at both ends, printed all over.
pub fn can(radius: f32, half: f32, print: u32, detail: Detail) -> MeshData {
    turned(
        &[
            Turned::plain(-half, radius * 0.8, TINPLATE),
            Turned::label(-half + radius * 0.25, radius, 0.22, 1.0),
            Turned { label: Some(0.06), ..Turned::label(half - radius * 0.38, radius, 0.22, 0.06) },
            Turned { label: Some(0.0), ..Turned::plain(half - radius * 0.08, radius * 0.82, TINPLATE) },
            Turned::plain(half, radius * 0.84, TINPLATE),
            Turned::plain(half - radius * 0.1, radius * 0.7, TINPLATE),
        ],
        print,
        detail,
    )
}

/// How a bottle is shaped: shares of its height where the label starts and ends and where the shoulder and the neck begin, and
/// how wide the neck is for the body's 1.
#[derive(Clone, Copy, Debug)]
pub struct Bottle {
    pub label: [f32; 2],
    pub shoulder: f32,
    pub neck: f32,
    pub neck_width: f32,
}

impl Bottle {
    pub const WINE: Bottle = Bottle { label: [0.1, 0.42], shoulder: 0.58, neck: 0.72, neck_width: 0.38 };
    pub const SPIRITS: Bottle = Bottle { label: [0.12, 0.56], shoulder: 0.66, neck: 0.76, neck_width: 0.4 };
    pub const BEER: Bottle = Bottle { label: [0.14, 0.48], shoulder: 0.56, neck: 0.8, neck_width: 0.42 };
    pub const POP: Bottle = Bottle { label: [0.36, 0.64], shoulder: 0.7, neck: 0.9, neck_width: 0.32 };
    pub const MILK: Bottle = Bottle { label: [0.1, 0.62], shoulder: 0.7, neck: 0.88, neck_width: 0.42 };
    pub const SAUCE: Bottle = Bottle { label: [0.12, 0.66], shoulder: 0.72, neck: 0.86, neck_width: 0.44 };
    pub const JAR: Bottle = Bottle { label: [0.12, 0.72], shoulder: 0.8, neck: 0.84, neck_width: 0.86 };
}

/// A bottle or a jar of `stuff`, which is what's in it as much as what it's made of, with a cap.
pub fn bottle(radius: f32, half: f32, shape: Bottle, stuff: Material, cap: Material, print: u32, detail: Detail) -> MeshData {
    let y = |share: f32| -half + 2.0 * half * share;
    let neck = radius * shape.neck_width;
    turned(
        &[
            Turned::plain(-half, radius * 0.88, stuff),
            Turned::plain(y(0.03), radius * 0.98, stuff),
            Turned::label(y(shape.label[0]), radius, 0.45, 1.0),
            Turned { label: Some(0.0), ..Turned::plain(y(shape.label[1]), radius, stuff) },
            Turned::plain(y(shape.shoulder), radius * 0.98, stuff),
            Turned::plain(y(0.5 * (shape.shoulder + shape.neck)), 0.5 * (radius + neck) * 1.04, stuff),
            Turned::plain(y(shape.neck), neck, stuff),
            Turned::plain(y(0.92f32.max(shape.neck + 0.03)), neck, cap),
            Turned::plain(half, neck, cap),
        ],
        print,
        detail,
    )
}

/// A pillow of film: flat along its crimped top and bottom, fat in the middle.
pub fn bag(half: Vec3, print: u32, gloss: f32, detail: Detail) -> MeshData {
    let mut mesh = MeshData::default();
    let ink = printed(gloss);
    let (across, up) = match detail {
        Detail::Whole => (6, 7),
        Detail::Shelved => (4, 5),
        Detail::Far => (2, 2),
    };
    // how fat it is at a share across and up it
    let fat = |u: f32, v: f32| {
        let (a, b) = (1.0 - (2.0 * u - 1.0).powi(4), 1.0 - (2.0 * v - 1.0).powi(4));
        (a.max(0.0) * b.max(0.0)).sqrt() * (0.94 + 0.06 * (u * 23.0 + v * 11.0).sin())
    };
    for side in [1.0f32, -1.0] {
        if side < 0.0 && detail != Detail::Whole {
            continue;
        }
        let base = mesh.vertices.len() as u32;
        for j in 0..=up {
            for i in 0..=across {
                let (u, v) = (i as f32 / across as f32, j as f32 / up as f32);
                let at = |u: f32, v: f32| Vec3::new((2.0 * u - 1.0) * half.x * side, (1.0 - 2.0 * v) * half.y, fat(u, v) * half.z * side);
                let (along, down) = (at((u + 0.02).min(1.0), v) - at((u - 0.02).max(0.0), v), at(u, (v + 0.02).min(1.0)) - at(u, (v - 0.02).max(0.0)));
                let normal = down.cross(along).normalize_or(Vec3::Z * side);
                mesh.add_moved_vertex(at(u, v), Vec3::new(u * 0.625, v, print as f32), normal, ink);
            }
        }
        let row = across as u32 + 1;
        for j in 0..up as u32 {
            for i in 0..across as u32 {
                let k = base + j * row + i;
                mesh.indices.extend([k, k + row, k + 1, k + 1, k + row, k + row + 1]);
            }
        }
    }
    mesh
}

/// Something rolled: kitchen roll, wrapping paper, stood on its end or (`lying`) along x.
pub fn roll(radius: f32, half: f32, stuff: Material, detail: Detail) -> MeshData {
    let core = Material { color: stuff.color * 0.45, ..stuff };
    turned(&[Turned::plain(-half, radius, stuff), Turned::plain(half, radius, stuff), Turned::plain(half, radius * 0.3, core), Turned::plain(half - radius * 0.3, radius * 0.28, core)], 0, detail)
}

/// A piece of fruit or a vegetable: round, or drawn out along y by `long`, wider at the top by `pear`.
pub fn fruit(radius: f32, long: f32, pear: f32, stuff: Material, detail: Detail) -> MeshData {
    let (around, down) = match detail {
        Detail::Whole => (14, 9),
        Detail::Shelved => (8, 5),
        Detail::Far => (5, 3),
    };
    let mut mesh = MeshData::sphere(radius, around, down, stuff);
    for v in &mut mesh.vertices {
        let p = Vec3::from(v.position);
        let wide = 1.0 + pear * p.y / radius;
        let at = Vec3::new(p.x * wide, p.y * long, p.z * wide);
        v.position = at.to_array();
        v.rest = v.position;
        v.normal = (Vec3::from(v.normal) / Vec3::new(wide, long, wide)).normalize_or(Vec3::Y).to_array();
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    fn faces_outwards(mesh: &MeshData) {
        for t in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| &mesh.vertices[i as usize]);
            let [p, q, r] = [a, b, c].map(|v| Vec3::from(v.position));
            let turn = (q - p).cross(r - p);
            let said = Vec3::from(a.normal) + Vec3::from(b.normal) + Vec3::from(c.normal);
            assert!(turn.length() < 1e-9 || turn.dot(said) > 0.0, "a triangle at {p} is wound the wrong way");
        }
    }

    #[test]
    fn every_pack_faces_outwards_at_every_detail() {
        let stuff = Material::new(Vec3::splat(0.2), 0.1, 0.0, Surface::Plain);
        for detail in [Detail::Whole, Detail::Shelved, Detail::Far] {
            faces_outwards(&carton(Vec3::new(0.1, 0.15, 0.03), 3, 0.4, detail));
            faces_outwards(&tin(0.037, 0.055, 3, detail));
            faces_outwards(&can(0.033, 0.058, 3, detail));
            faces_outwards(&bottle(0.037, 0.15, Bottle::WINE, stuff, stuff, 3, detail));
            faces_outwards(&bag(Vec3::new(0.09, 0.12, 0.03), 3, 0.3, detail));
            faces_outwards(&roll(0.06, 0.12, stuff, detail));
        }
    }

    #[test]
    fn a_carton_is_the_size_it_says_and_its_front_is_the_front_of_its_print() {
        let half = Vec3::new(0.1, 0.15, 0.03);
        let mesh = carton(half, 7, 0.4, Detail::Whole);
        let size = mesh.vertices.iter().fold(Vec3::ZERO, |a, v| a.max(Vec3::from(v.position).abs()));
        assert!((size - half).length() < 1e-6);
        let top_left = mesh.vertices.iter().find(|v| v.normal[2] > 0.9 && v.position[0] < 0.0 && v.position[1] > 0.0).unwrap();
        assert_eq!(top_left.rest, [0.0, 0.0, 7.0]);
    }
}
