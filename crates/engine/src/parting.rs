//! Cutting what's drawn of a thing along with what's solid of it, so that whatever it's faced with, a printed sign or a row of
//! tickets, its pieces are faced with too.

use glam::Vec3;
use glengine_physics::{chunk_from, clip_polyhedron, Chunk, Hull, Polygon};
use glengine_render::{Material, MeshData, Surface, Vertex};

/// What's this near a cut, m, is on it.
const FLAT: f32 = 1e-4;

/// Some of a solid and what's drawn of it.
pub(crate) struct Piece {
    /// Only what's been cut since it was made a piece is `interior`: what was cut before is in the mesh.
    solid: Vec<Polygon>,
    mesh: MeshData,
}

impl Piece {
    pub(crate) fn new(hull: &Hull, mesh: MeshData) -> Piece {
        let mut solid = hull.polygons();
        solid.iter_mut().for_each(|side| side.interior = false);
        Piece { solid, mesh }
    }

    /// What's behind the plane `normal`·p = `offset` and what's in front of it. All of it's on one side if the other would
    /// have nothing solid.
    pub(crate) fn split(self, normal: Vec3, offset: f32) -> (Option<Piece>, Option<Piece>) {
        let behind = clip_polyhedron(&self.solid, normal, offset);
        let front = clip_polyhedron(&self.solid, -normal, -offset);
        match (behind.len() > 3, front.len() > 3) {
            (true, true) => {
                let [back, fore] = part(&self.mesh, normal, offset);
                (Some(Piece { solid: behind, mesh: back }), Some(Piece { solid: front, mesh: fore }))
            }
            (false, _) => (None, Some(self)),
            _ => (Some(self), None),
        }
    }

    /// The solid about its own middle, and what's drawn of it from there, `inner` where it's been cut.
    pub(crate) fn finish(mut self, inner: Material) -> Option<(Chunk, MeshData)> {
        let chunk = chunk_from(&self.solid)?;
        for side in self.solid.iter().filter(|side| side.interior) {
            let normal = (side.points[1] - side.points[0]).cross(side.points[2] - side.points[0]).normalize_or(Vec3::Y);
            self.mesh.add_polygon(&side.points, normal, inner);
        }
        shift(&mut self.mesh, -chunk.center);
        Some((chunk, self.mesh))
    }
}

/// Moves a mesh, and where its patterns are laid from with it. Where on a print it is stays as it was.
pub(crate) fn shift(mesh: &mut MeshData, by: Vec3) {
    for v in &mut mesh.vertices {
        v.position = (Vec3::from(v.position) + by).to_array();
        if v.surface != Surface::Print as u32 {
            v.rest = (Vec3::from(v.rest) + by).to_array();
        }
    }
}

/// Some of a mesh's triangles by themselves.
pub(crate) fn extract(mesh: &MeshData, indices: &[u32]) -> MeshData {
    let mut out = MeshData::default();
    let mut moved = glengine_physics::HashMap::default();
    for tri in indices.as_chunks::<3>().0.iter().filter(|tri| tri[0] != tri[1]) {
        for &i in tri {
            let to = *moved.entry(i).or_insert_with(|| {
                out.vertices.push(mesh.vertices[i as usize]);
                out.vertices.len() as u32 - 1
            });
            out.indices.push(to);
        }
    }
    out
}

fn between(a: &Vertex, b: &Vertex, t: f32) -> Vertex {
    let mix = |a: [f32; 3], b: [f32; 3]| Vec3::from(a).lerp(Vec3::from(b), t).to_array();
    Vertex {
        position: mix(a.position, b.position),
        normal: mix(a.normal, b.normal),
        color: mix(a.color, b.color),
        roughness: a.roughness + (b.roughness - a.roughness) * t,
        metallic: a.metallic + (b.metallic - a.metallic) * t,
        rest: mix(a.rest, b.rest),
        ..*a
    }
}

/// What of a mesh is behind a plane and what's in front.
pub(crate) fn part(mesh: &MeshData, normal: Vec3, offset: f32) -> [MeshData; 2] {
    let far: Vec<f32> = mesh.vertices.iter().map(|v| normal.dot(Vec3::from(v.position)) - offset).collect();
    let mut sides = [MeshData::default(), MeshData::default()];
    let mut moved = [vec![u32::MAX; far.len()], vec![u32::MAX; far.len()]];
    for tri in mesh.indices.as_chunks::<3>().0 {
        let at = [tri[0], tri[1], tri[2]].map(|i| i as usize);
        let off = at.map(|i| far[i]);
        let (least, most) = (off[0].min(off[1]).min(off[2]), off[0].max(off[1]).max(off[2]));
        let whole = if most <= FLAT && least >= -FLAT {
            // lying in the cut, it's a face of whichever side it faces out of
            Some((Vec3::from(mesh.vertices[at[0]].normal).dot(normal) < 0.0) as usize)
        } else if most <= FLAT {
            Some(0)
        } else if least >= -FLAT {
            Some(1)
        } else {
            None
        };
        if let Some(side) = whole {
            for i in at {
                if moved[side][i] == u32::MAX {
                    moved[side][i] = sides[side].vertices.len() as u32;
                    sides[side].vertices.push(mesh.vertices[i]);
                }
                sides[side].indices.push(moved[side][i]);
            }
            continue;
        }
        for (side, out) in sides.iter_mut().enumerate() {
            let sign = if side == 0 { 1.0 } else { -1.0 };
            let base = out.vertices.len() as u32;
            for k in 0..3 {
                let (a, b) = (k, (k + 1) % 3);
                let (da, db) = (off[a] * sign, off[b] * sign);
                if da <= 0.0 {
                    out.vertices.push(mesh.vertices[at[a]]);
                }
                if (da < 0.0) != (db < 0.0) && (da - db).abs() > 1e-9 && da != 0.0 && db != 0.0 {
                    out.vertices.push(between(&mesh.vertices[at[a]], &mesh.vertices[at[b]], da / (da - db)));
                }
            }
            let count = out.vertices.len() as u32 - base;
            for k in 1..count.max(2) - 1 {
                out.indices.extend([base, base + k, base + k + 1]);
            }
        }
    }
    sides
}

/// The triangle of a mesh that's drawn at `at` on a side of it facing `normal`, or the nearest to there that faces that way.
pub(crate) fn seen_at(mesh: &MeshData, at: Vec3, normal: Vec3) -> Option<[Vertex; 3]> {
    /// How far off the side it can be, m: tiles are laid on a floor, and a board stands off a wall.
    const OFF: f32 = 0.06;
    let mut best: Option<(f32, [u32; 3])> = None;
    let corner = |i: u32| Vec3::from(mesh.vertices[i as usize].position);
    for tri in mesh.indices.as_chunks::<3>().0 {
        // nearly all of them are nowhere near it, and that's soon told
        let a = corner(tri[0]);
        let over = (a - at).dot(normal);
        if over.abs() > OFF {
            continue;
        }
        let (b, c) = (corner(tri[1]), corner(tri[2]));
        let n = (b - a).cross(c - a).normalize_or_zero();
        if n.dot(normal) < 0.8 {
            continue;
        }
        let p = at - n * (at - a).dot(n);
        // how far outside each side of it that is
        let outside = [(a, b), (b, c), (c, a)].map(|(from, to)| (p - from).dot((to - from).cross(n).normalize_or_zero())).into_iter().fold(0.0, f32::max);
        // of two that are both there, the outer hides the other
        let far = outside + 0.01 * (OFF - over);
        if best.as_ref().is_none_or(|(least, _)| far < *least) {
            best = Some((far, *tri));
        }
    }
    best.map(|(_, tri)| tri.map(|i| mesh.vertices[i as usize]))
}

/// Lays print on what's meant to be printed of a broken piece's mesh: `seen` is what it broke from, with the piece at `offset` in it.
pub(crate) fn print_on(mesh: &mut MeshData, seen: &MeshData, offset: Vec3) {
    for v in mesh.vertices.iter_mut().filter(|v| v.surface == Surface::Print as u32) {
        let at = Vec3::from(v.position) + offset;
        let Some(corners) = seen_at(seen, at, Vec3::from(v.normal)).filter(|c| c[0].surface == Surface::Print as u32) else { continue };
        let [a, b, c] = corners.map(|v| Vec3::from(v.position));
        let (ab, ac, ap) = (b - a, c - a, at - a);
        let (d00, d01, d11, d20, d21) = (ab.dot(ab), ab.dot(ac), ac.dot(ac), ap.dot(ab), ap.dot(ac));
        let over = d00 * d11 - d01 * d01;
        if over.abs() < 1e-12 {
            continue;
        }
        let (s, t) = ((d11 * d20 - d01 * d21) / over, (d00 * d21 - d01 * d20) / over);
        let rest = corners.map(|v| Vec3::from(v.rest));
        v.rest = (rest[0] + (rest[1] - rest[0]) * s + (rest[2] - rest[0]) * t).to_array();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;

    fn area(mesh: &MeshData, printed: bool) -> f32 {
        let at = |i: u32| Vec3::from(mesh.vertices[i as usize].position);
        let tris = mesh.indices.as_chunks::<3>().0.iter().filter(|t| (mesh.vertices[t[0] as usize].surface == Surface::Print as u32) == printed);
        tris.map(|t| (at(t[1]) - at(t[0])).cross(at(t[2]) - at(t[0])).length() * 0.5).sum()
    }

    /// A box 2 m long, 1 high and 0.2 thick, with a poster all over its front.
    fn poster() -> (Hull, MeshData) {
        let half = Vec3::new(1.0, 0.5, 0.1);
        let mut mesh = MeshData::cuboid(half, Material::CONCRETE);
        let front = [Vec3::new(-1.0, -0.5, 0.101), Vec3::new(1.0, -0.5, 0.101), Vec3::new(1.0, 0.5, 0.101), Vec3::new(-1.0, 0.5, 0.101)];
        mesh.add_print(front, 7, Vec2::new(0.0, 1.0), Vec2::new(1.0, 0.0), Material::new(Vec3::ONE, 0.5, 0.0, Surface::Print));
        (Hull::cuboid(half), mesh)
    }

    #[test]
    fn a_cut_leaves_all_of_the_picture_on_its_two_halves() {
        let (hull, mesh) = poster();
        let (Some(left), Some(right)) = Piece::new(&hull, mesh).split(Vec3::X, 0.5) else { panic!("it's cut in two") };
        let ((left, l), (right, r)) = (left.finish(Material::BRICK).unwrap(), right.finish(Material::BRICK).unwrap());
        assert!((left.volume - 0.3).abs() < 1e-4 && (right.volume - 0.1).abs() < 1e-4, "{} and {}", left.volume, right.volume);
        assert!((area(&l, true) - 1.5).abs() < 1e-3 && (area(&r, true) - 0.5).abs() < 1e-3, "{} and {} m² of poster", area(&l, true), area(&r, true));
        // the box is 5.2 m² outside, and each half has a new end 0.2 m² across
        assert!((area(&l, false) + area(&r, false) - 5.2 - 0.4).abs() < 1e-3);
        // three quarters of the way along the poster is where it was cut
        let cut = l.vertices.iter().filter(|v| v.surface == Surface::Print as u32).map(|v| v.rest[0]).fold(0.0, f32::max);
        assert!((cut - 0.75).abs() < 1e-4, "cut at {cut}");
    }

    #[test]
    fn pieces_take_the_print_off_what_they_broke_from() {
        let (_, mesh) = poster();
        let mut piece = MeshData::default();
        let printed = seen_at(&mesh, Vec3::new(0.5, 0.0, 0.1), Vec3::Z).unwrap()[0].material();
        assert_eq!(printed.surface as u32, Surface::Print as u32);
        piece.add_polygon(&[Vec3::new(-0.1, -0.1, 0.1), Vec3::new(0.1, -0.1, 0.1), Vec3::new(0.1, 0.1, 0.1)], Vec3::Z, printed);
        print_on(&mut piece, &mesh, Vec3::new(0.5, 0.0, 0.0));
        let at = Vec3::from(piece.vertices[1].rest);
        assert!(at.distance(Vec3::new(0.8, 0.6, 7.0)) < 1e-3, "{at}");
    }
}
