use glam::Vec3;
use glengine_physics::fracture::{dice_plate, shatter_plate};
use glengine_physics::{Face, Hull};
use glengine_render::{Material, MeshData};
use glengine_physics::HashMap;

/// Flat-shaded mesh of a hull. Fracture faces get the inner material.
pub fn hull_mesh(hull: &Hull, outer: Material, inner: Material) -> MeshData {
    hull_mesh_with(hull, |face| if face.interior { inner } else { outer })
}

/// Flat-shaded mesh of a hull, with each face's material picked by `material`.
pub fn hull_mesh_with(hull: &Hull, material: impl Fn(&Face) -> Material) -> MeshData {
    let mut mesh = MeshData::default();
    for face in &hull.faces {
        let points: Vec<Vec3> = face.indices.iter().map(|&i| hull.vertices[i as usize]).collect();
        mesh.add_polygon(&points, face.normal, material(face));
    }
    mesh
}

/// Mesh of a broken piece. Whole faces stay flat, and fracture faces are rough all over, edges and
/// all. `origin` is where the piece sat in what it broke from: how far each point is pushed about
/// depends only on where it was there, so the two sides of a crack still fit. Broken across
/// `fibers` (wood), a face frays into splinters too.
pub fn broken_mesh(hull: &Hull, origin: Vec3, fibers: Option<Vec3>, material: impl Fn(&Face) -> Material) -> MeshData {
    /// How far apart the points along a broken edge are, m, and how far they're pushed at most.
    const SPACING: f32 = 0.035;
    const ROUGHEST: f32 = 0.007;
    let mut mesh = MeshData::default();
    let amount = ((hull.max - hull.min).min_element() * 0.16).min(ROUGHEST);
    let broken = |f: u32| hull.faces[f as usize].interior;
    // a point on a whole face only slides along it, so what's left of a wall's face stays flat
    let push = |p: Vec3, faces: &[u32]| {
        if !faces.iter().any(|&f| broken(f)) {
            return p;
        }
        let whole = faces.iter().filter(|&&f| !broken(f)).map(|&f| hull.faces[f as usize].normal);
        p + whole.fold(roughness(p + origin) * amount, |d, n| d - n * d.dot(n))
    };
    let corners: Vec<Vec3> = hull
        .vertices
        .iter()
        .enumerate()
        .map(|(i, &p)| {
            let around: Vec<u32> = (0..hull.faces.len() as u32).filter(|&f| hull.faces[f as usize].indices.contains(&(i as u32))).collect();
            push(p, &around)
        })
        .collect();
    // the points between the corners of each edge, from its lower-numbered end
    let edges: HashMap<(u32, u32), Vec<(Vec3, Vec3)>> = hull
        .edges
        .iter()
        .map(|e| {
            let (a, b) = (e.a.min(e.b), e.a.max(e.b));
            let (p, q) = (hull.vertices[a as usize], hull.vertices[b as usize]);
            let count = if e.faces.iter().any(|&f| broken(f)) { (p.distance(q) / SPACING).round().clamp(1.0, 6.0) as usize } else { 1 };
            let between = (1..count).map(|k| p.lerp(q, k as f32 / count as f32)).map(|at| (at, push(at, &e.faces))).collect();
            ((a, b), between)
        })
        .collect();

    for face in &hull.faces {
        let stuff = material(face);
        // round the face: each point where it was, and where it's pushed to
        let mut outline: Vec<(Vec3, Vec3)> = Vec::new();
        for (k, &i) in face.indices.iter().enumerate() {
            let j = face.indices[(k + 1) % face.indices.len()];
            outline.push((hull.vertices[i as usize], corners[i as usize]));
            if let Some(between) = edges.get(&(i.min(j), i.max(j))) {
                if i < j { outline.extend(between.iter().copied()) } else { outline.extend(between.iter().rev().copied()) }
            }
        }
        let center = outline.iter().map(|p| p.0).sum::<Vec3>() / outline.len() as f32;
        let across = outline.iter().map(|p| p.0.distance(center)).fold(0.0, f32::max);
        let mut triangle = |a: Vec3, b: Vec3, c: Vec3| {
            let normal = (b - a).cross(c - a).normalize_or(face.normal);
            mesh.add_polygon(&[a, b, c], if face.interior { normal } else { face.normal }, stuff);
        };
        let rings = if face.interior { (across / 0.05).ceil().clamp(1.0, 4.0) as usize } else { 1 };
        let middle = if face.interior { center + roughness(center + origin) * amount } else { center };
        let mut outer: Vec<Vec3> = outline.iter().map(|p| p.1).collect();
        for ring in 1..=rings {
            let inward = ring as f32 / rings as f32;
            let inner: Option<Vec<Vec3>> = (ring < rings).then(|| {
                let at = outline.iter().map(|p| p.0.lerp(center, inward));
                at.map(|p| p + roughness(p + origin) * amount).collect()
            });
            for i in 0..outer.len() {
                let j = (i + 1) % outer.len();
                match &inner {
                    Some(inner) => {
                        triangle(outer[i], outer[j], inner[j]);
                        triangle(outer[i], inner[j], inner[i]);
                    }
                    None => triangle(outer[i], outer[j], middle),
                }
            }
            if let Some(inner) = inner {
                outer = inner;
            }
        }
        if let (true, Some(along)) = (face.interior, fibers.filter(|f| f.dot(face.normal).abs() > 0.5)) {
            let points: Vec<Vec3> = outline.iter().map(|p| p.0).collect();
            fray(&mut mesh, &points, center, along * along.dot(face.normal).signum(), across, stuff);
        }
    }
    mesh
}

/// Splinters standing out of a face broken across the grain, up to a couple of times as long as the
/// face is wide: wood parts along its fibers long before they break.
fn fray(mesh: &mut MeshData, outline: &[Vec3], center: Vec3, along: Vec3, across: f32, stuff: Material) {
    let count = ((across / 0.006) as usize).clamp(5, 26);
    for i in 0..count {
        let corner = outline[i % outline.len()];
        let next = outline[(i + 1) % outline.len()];
        let pick = |k: f32| value_noise((center * 3.0 + corner) * 90.0 + Vec3::splat(i as f32 * 3.7 + k));
        let root = center.lerp(corner.lerp(next, pick(0.0)), pick(13.0).sqrt() * 0.9);
        let width = along.any_orthonormal_vector() * across * (0.05 + 0.08 * pick(21.0));
        let depth = along.cross(width) * 0.6;
        let tip = root + along * across * (0.3 + 1.7 * pick(37.0).powi(2)) + width * 0.5;
        let base = [root + width, root + depth - width * 0.4, root - depth - width * 0.4];
        for k in 0..3 {
            let side = [base[k], base[(k + 1) % 3], tip];
            let normal = (side[1] - side[0]).cross(side[2] - side[0]).normalize_or(along);
            mesh.add_polygon(&side, normal, stuff);
        }
    }
}

/// Which way, and how far from -1 to 1, a point on a break is pushed off where a clean cut would
/// have it: lumps of about 5 cm with finer ones on them. Smooth waves instead look like crumpled foil.
fn roughness(p: Vec3) -> Vec3 {
    let lumps = |size: f32, share: f32| {
        let at = p / size;
        let one = |offset: f32| value_noise(at + Vec3::splat(offset)) * 2.0 - 1.0;
        Vec3::new(one(0.0), one(19.3), one(47.1)) * share
    };
    lumps(0.05, 0.5) + lumps(0.021, 0.35) + lumps(0.01, 0.25)
}

/// Random numbers from 0 to 1 on a grid of whole numbers, blended between.
fn value_noise(p: Vec3) -> f32 {
    let cell = p.floor();
    let f = p - cell;
    let hash = |x: f32, y: f32, z: f32| {
        let n = (cell.x + x) as i32 as u32;
        let n = (n ^ ((cell.y + y) as i32 as u32).rotate_left(11)).wrapping_mul(0x9E37_79B1);
        let n = (n ^ ((cell.z + z) as i32 as u32).rotate_left(21) ^ (n >> 15)).wrapping_mul(0x85EB_CA77);
        ((n ^ (n >> 13)).wrapping_mul(0xC2B2_AE3D) >> 8) as f32 / (1 << 24) as f32
    };
    let along_x = |y: f32, z: f32| hash(0.0, y, z) + (hash(1.0, y, z) - hash(0.0, y, z)) * f.x;
    let along_y = |z: f32| along_x(0.0, z) + (along_x(1.0, z) - along_x(0.0, z)) * f.y;
    along_y(0.0) + (along_y(1.0) - along_y(0.0)) * f.z
}

/// A pane of toughened glass that's gone but hasn't fallen apart yet: every die in it drawn, so it
/// looks crazed all over.
pub fn crazed_mesh(hull: &Hull, cell: f32, seed: u64, outer: Material, edge: Material) -> MeshData {
    let mut mesh = MeshData::default();
    for die in dice_plate(hull, cell, seed) {
        for face in &die.hull.faces {
            let points: Vec<Vec3> = face.indices.iter().map(|&i| die.hull.vertices[i as usize] + die.center).collect();
            mesh.add_polygon(&points, face.normal, if face.interior { edge } else { outer });
        }
    }
    mesh
}

/// The cracks a blow at `impact` leaves in a plate that stays whole (see `shatter_plate`), as faces
/// seen edge-on inside it.
pub fn crack_mesh(hull: &Hull, impact: Vec3, first_ring: f32, reach: f32, seed: u64, edge: Material) -> MeshData {
    let mut mesh = MeshData::default();
    for piece in shatter_plate(hull, impact, 14, first_ring, reach, seed).chunks {
        for face in piece.hull.faces.iter().filter(|f| f.interior) {
            let points: Vec<Vec3> = face.indices.iter().map(|&i| piece.hull.vertices[i as usize] + piece.center).collect();
            mesh.add_polygon(&points, face.normal, edge);
        }
    }
    mesh
}

/// A box with its edges and corners rounded off by `bevel`, lit as if they curve: hardly anything
/// made by hand or machine has the knife edges a plain box does.
pub fn rounded_box(min: Vec3, max: Vec3, bevel: f32, material: Material) -> MeshData {
    let mut mesh = MeshData::default();
    let (middle, half) = ((min + max) * 0.5, (max - min) * 0.5);
    let bevel = bevel.min(half.min_element() * 0.9);
    let inner = half - bevel;
    // each corner's three points, one out along each axis, and the way the surface faces there
    let corner = |s: Vec3, axis: usize| {
        let mut out = Vec3::ZERO;
        out[axis] = s[axis];
        (middle + s * inner + out * bevel, out)
    };
    let mut quad = |points: &[(Vec3, Vec3)]| {
        let (a, b, c) = (points[0].0, points[1].0, points[2].0);
        let facing: Vec3 = points.iter().map(|p| p.1).sum();
        let base = mesh.vertices.len() as u32;
        for &(p, n) in points {
            mesh.add_vertex(p, n, material);
        }
        let flip = (b - a).cross(c - a).dot(facing) < 0.0;
        for k in 1..points.len() as u32 - 1 {
            mesh.indices.extend(if flip { [base, base + k + 1, base + k] } else { [base, base + k, base + k + 1] });
        }
    };
    const ROUND: [(f32, f32); 4] = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let signs = |axis: usize, along: f32, (u, v): (f32, f32)| {
        let mut s = Vec3::ZERO;
        (s[axis], s[(axis + 1) % 3], s[(axis + 2) % 3]) = (along, u, v);
        s
    };
    for axis in 0..3 {
        for along in [-1.0, 1.0] {
            quad(&ROUND.map(|r| corner(signs(axis, along, r), axis)));
        }
        // the four edges that run along this axis
        for r in ROUND {
            let (p, q) = (signs(axis, -1.0, r), signs(axis, 1.0, r));
            quad(&[corner(p, (axis + 1) % 3), corner(q, (axis + 1) % 3), corner(q, (axis + 2) % 3), corner(p, (axis + 2) % 3)]);
        }
    }
    for k in 0..8 {
        let s = Vec3::new(if k & 1 == 0 { -1.0 } else { 1.0 }, if k & 2 == 0 { -1.0 } else { 1.0 }, if k & 4 == 0 { -1.0 } else { 1.0 });
        quad(&[corner(s, 0), corner(s, 1), corner(s, 2)]);
    }
    mesh
}

/// A convex solid with every edge and corner rounded to `radius`, as it'd be rolled over with a ball: the
/// solid shrunk by the radius and puffed out again. Flat faces stay flat and the rest is lit smoothly.
pub fn rounded_hull(hull: &Hull, radius: f32, material: Material) -> MeshData {
    const ARC: usize = 3;
    let mut mesh = MeshData::default();
    let thinnest = hull.faces.iter().map(|f| f.offset - hull.vertices.iter().map(|v| f.normal.dot(*v)).fold(f32::MAX, f32::min)).fold(f32::MAX, f32::min);
    let radius = radius.min(thinnest * 0.45);
    // each corner's place on the shrunken solid: where its faces meet once they've moved in
    let inner: Vec<Vec3> = (0..hull.vertices.len() as u32)
        .map(|i| {
            let faces: Vec<&Face> = hull.faces.iter().filter(|f| f.indices.contains(&i)).collect();
            let mut p = hull.vertices[i as usize];
            for _ in 0..24 {
                for f in &faces {
                    p += f.normal * (f.offset - radius - f.normal.dot(p));
                }
            }
            p
        })
        .collect();
    let mut triangle = |corners: [(Vec3, Vec3); 3]| {
        let [a, b, c] = corners;
        if (b.0 - a.0).cross(c.0 - a.0).length_squared() < 1e-14 {
            return;
        }
        let base = mesh.vertices.len() as u32;
        let flip = (b.0 - a.0).cross(c.0 - a.0).dot(a.1 + b.1 + c.1) < 0.0;
        for (p, n) in corners {
            mesh.add_vertex(p, n, material);
        }
        mesh.indices.extend(if flip { [base, base + 2, base + 1] } else { [base, base + 1, base + 2] });
    };
    let out = |i: u32, n: Vec3| (inner[i as usize] + n * radius, n);
    let turned = |m: Vec3, n: Vec3, k: usize| m.lerp(n, k as f32 / ARC as f32).normalize_or(m);
    for face in &hull.faces {
        for k in 1..face.indices.len().saturating_sub(1) {
            triangle([face.indices[0], face.indices[k], face.indices[k + 1]].map(|i| out(i, face.normal)));
        }
    }
    for edge in &hull.edges {
        let [m, n] = edge.faces.map(|f| hull.faces[f as usize].normal);
        for k in 0..ARC {
            let (from, to) = (turned(m, n, k), turned(m, n, k + 1));
            triangle([out(edge.a, from), out(edge.b, from), out(edge.b, to)]);
            triangle([out(edge.a, from), out(edge.b, to), out(edge.a, to)]);
            // and its share of the corner at either end
            for end in [edge.a, edge.b] {
                let round = hull.faces.iter().filter(|f| f.indices.contains(&end));
                let middle = round.map(|f| f.normal).sum::<Vec3>().normalize_or(m);
                triangle([out(end, middle), out(end, from), out(end, to)]);
            }
        }
    }
    mesh
}

/// A lump of flesh torn out of someone: a solid's shape with its corners worn right off, pitted and stringy.
pub(crate) fn lump(hull: &Hull, seed: u32) -> MeshData {
    let size = hull.volume().cbrt();
    let middle = hull.vertices.iter().sum::<Vec3>() / hull.vertices.len().max(1) as f32;
    let mut whole = DentMesh::new(hull, Material::FLESH, Material::FLESH, size * 0.14);
    whole.shape(|p| {
        let out = p - middle;
        // pulled in towards a ball, the corners furthest, then roughened at a couple of sizes
        let round = out.normalize_or_zero() * size * 0.5;
        let rough = noise(p * 3.2 / size, seed) * 0.13 + noise(p * 9.0 / size, seed ^ 9) * 0.06;
        middle + out.lerp(round, 0.45) * (1.0 + rough)
    });
    whole.mesh
}

/// A round bar or cone from one point to another, lit smoothly round and flat at the ends.
pub fn tube(from: Vec3, to: Vec3, radius_from: f32, radius_to: f32, sides: usize, material: Material) -> MeshData {
    let mut mesh = MeshData::default();
    let along = (to - from).normalize_or(Vec3::Z);
    let u = along.any_orthonormal_vector();
    let v = along.cross(u);
    let spoke = |i: usize| {
        let a = i as f32 * std::f32::consts::TAU / sides as f32;
        u * a.cos() + v * a.sin()
    };
    for i in 0..=sides {
        mesh.add_vertex(from + spoke(i) * radius_from, spoke(i), material);
        mesh.add_vertex(to + spoke(i) * radius_to, spoke(i), material);
    }
    for i in 0..sides as u32 {
        mesh.indices.extend([2 * i, 2 * i + 2, 2 * i + 3, 2 * i, 2 * i + 3, 2 * i + 1]);
    }
    let end = |at: Vec3, radius: f32| (0..sides).map(|i| at + spoke(i) * radius).collect::<Vec<_>>();
    mesh.add_polygon(&end(to, radius_to), along, material);
    mesh.add_polygon(&end(from, radius_from).into_iter().rev().collect::<Vec<_>>(), -along, material);
    mesh
}

/// Steel with its paint off.
const BARE: Vec3 = Vec3::new(0.36, 0.35, 0.34);

/// Smooth noise from -1 to 1, a different field for every `seed`.
pub(crate) fn noise(p: Vec3, seed: u32) -> f32 {
    let corner = |x: i32, y: i32, z: i32| {
        let mut h = seed ^ (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ (z as u32).wrapping_mul(0xC2B2_AE3D);
        h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
        h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
        (h ^ (h >> 15)) as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    let cell = p.floor();
    let f = p - cell;
    let f = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let c = cell.as_ivec3();
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let edge = |y: i32, z: i32| mix(corner(c.x, c.y + y, c.z + z), corner(c.x + 1, c.y + y, c.z + z), f.x);
    mix(mix(edge(0, 0), edge(1, 0), f.y), mix(edge(0, 1), edge(1, 1), f.y), f.z)
}

/// Which of a box's faces, in the order -x, +x, -y, +y, -z, +z, a face with this outward normal is.
pub fn box_face(normal: Vec3) -> usize {
    let a = normal.abs();
    let axis = if a.x >= a.y && a.x >= a.z {
        0
    } else if a.y >= a.z {
        1
    } else {
        2
    };
    axis * 2 + (normal[axis] > 0.0) as usize
}

/// A brick or stone in its slot (`slot` is half its size) with its share of the mortar round it.
/// `bedded` says which faces (see `box_face`) lie against a neighbor: on those the unit stops
/// half a `joint` short and mortar fills the rest. Round an open face the mortar slopes back from
/// the unit's edge to 2 mm behind the face at the middle of the joint, like struck pointing.
pub fn masonry_mesh(slot: Vec3, bedded: [bool; 6], joint: f32, unit: Material, mortar: Material) -> MeshData {
    // the corners of the slot pulled in on each face by that face's amount
    let shrink = |by: [f32; 6]| {
        let min = -slot + Vec3::new(by[0], by[2], by[4]);
        let max = slot - Vec3::new(by[1], by[3], by[5]);
        [min, max]
    };
    let core = shrink(bedded.map(|b| if b { joint * 0.5 } else { 0.0 }));
    if joint <= 0.0 || !bedded.iter().any(|&b| b) || (core[1] - core[0]).min_element() < 1e-4 {
        return hull_mesh_with(&Hull::cuboid(slot), |_| unit);
    }
    // The mortar laps half a millimeter into the next slot's so no pixel falls between the two.
    // A joint sunk square behind the face left the units' sides showing as black slivers, since
    // nothing lights the side of a 3.5 mm step: sloped, the pointing faces the light the wall does.
    let pointing = shrink(bedded.map(|b| if b { -0.0005 } else { 0.002 }));
    let corners = |[min, max]: [Vec3; 2]| (0..8).map(move |k| Vec3::new(if k & 1 == 0 { min.x } else { max.x }, if k & 2 == 0 { min.y } else { max.y }, if k & 4 == 0 { min.z } else { max.z }));
    let points: Vec<Vec3> = corners(core).chain(corners(pointing)).collect();
    let Some(hull) = Hull::from_points(&points) else {
        return hull_mesh_with(&Hull::cuboid(slot), |_| unit);
    };
    // the unit shows on the open faces of the slot, and everything else is mortar
    hull_mesh_with(&hull, |face| if face.normal.abs().max_element() > 0.999 && !bedded[box_face(face.normal)] { unit } else { mortar })
}

/// A finely tessellated hull surface that can be pushed in. Normals are re-smoothed within each
/// original face so creases form where the metal folds, not along the tessellation.
#[derive(Clone)]
pub struct DentMesh {
    pub mesh: MeshData,
    face_of: Vec<u32>,
    /// Sparse points that follow the dents and become the collision hull. Feeding the hull builder
    /// the full tessellation is slow and numerically miserable (thousands of coplanar points).
    probes: Vec<Vec3>,
    /// Where it has torn, as it was before it was dented.
    torn: Vec<Vec3>,
    /// The finest a dent splits it, m. A car's panel is looked at from close to; a shop's worth of shelving split as fine took
    /// gigabytes.
    pub(crate) finest: f32,
}

impl DentMesh {
    pub fn new(hull: &Hull, outer: Material, inner: Material, spacing: f32) -> DentMesh {
        let mut mesh = MeshData::default();
        let mut face_of = Vec::new();
        let mut probes = hull.vertices.clone();
        for (fi, face) in hull.faces.iter().enumerate() {
            let material = if face.interior { inner } else { outer };
            let points: Vec<Vec3> = face.indices.iter().map(|&i| hull.vertices[i as usize]).collect();
            for k in 1..points.len() - 1 {
                let (a, b, c) = (points[0], points[k], points[k + 1]);
                let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
                let n = ((longest / spacing).ceil() as u32).clamp(1, 48);
                let coarse = ((longest / 0.4).ceil() as u32).max(1);
                for i in 1..coarse {
                    for j in 1..(coarse - i) {
                        probes.push(a + (b - a) * (i as f32 / coarse as f32) + (c - a) * (j as f32 / coarse as f32));
                    }
                }

                let mut rows = Vec::with_capacity(n as usize + 1);
                for i in 0..=n {
                    let row_start = mesh.vertices.len() as u32;
                    rows.push(row_start);
                    for j in 0..=(n - i) {
                        let p = a + (b - a) * (i as f32 / n as f32) + (c - a) * (j as f32 / n as f32);
                        mesh.add_vertex(p, face.normal, material);
                        face_of.push(fi as u32);
                    }
                }
                let at = |i: u32, j: u32| rows[i as usize] + j;
                for i in 0..n {
                    for j in 0..(n - i) {
                        mesh.indices.extend_from_slice(&[at(i, j), at(i + 1, j), at(i, j + 1)]);
                        if j + 1 < n - i {
                            mesh.indices.extend_from_slice(&[at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]);
                        }
                    }
                }
            }
        }
        DentMesh { mesh, face_of, probes, torn: Vec::new(), finest: 0.011 }
    }

    /// Where it has torn, in its space as it was made.
    pub fn torn(&self) -> &[Vec3] {
        &self.torn
    }

    /// The part of it on one `side` of a cut, as it was made, moved by `by` into the space of the piece it's on.
    pub fn part(&self, side: impl Fn(Vec3) -> bool, by: Vec3) -> DentMesh {
        let mut mesh = MeshData::default();
        let (mut face_of, mut new_index) = (Vec::new(), vec![u32::MAX; self.mesh.vertices.len()]);
        for tri in self.mesh.indices.chunks(3) {
            let middle = tri.iter().map(|&i| Vec3::from(self.mesh.vertices[i as usize].rest)).sum::<Vec3>() / 3.0;
            if !side(middle) {
                continue;
            }
            for &i in tri {
                if new_index[i as usize] == u32::MAX {
                    let mut v = self.mesh.vertices[i as usize];
                    v.position = (Vec3::from(v.position) - by).to_array();
                    v.rest = (Vec3::from(v.rest) - by).to_array();
                    new_index[i as usize] = mesh.vertices.len() as u32;
                    mesh.vertices.push(v);
                    face_of.push(self.face_of[i as usize]);
                }
                mesh.indices.push(new_index[i as usize]);
            }
        }
        let probes = self.probes.iter().filter(|&&p| side(p)).map(|&p| p - by).collect();
        let torn = self.torn.iter().filter(|&&p| side(p)).map(|&p| p - by).collect();
        DentMesh { mesh, face_of, probes, torn, finest: self.finest }
    }

    /// Bends the whole surface to a shape: `to` says where each point of it goes.
    pub fn shape(&mut self, to: impl Fn(Vec3) -> Vec3) {
        for v in &mut self.mesh.vertices {
            v.position = to(Vec3::from(v.position)).to_array();
            v.rest = v.position;
        }
        self.smooth_normals();
    }

    /// Leaves only what it hits things with, for what's drawn to be put on after (see `dress`).
    pub(crate) fn bare(&mut self) {
        self.mesh = MeshData::default();
        self.face_of.clear();
    }

    /// Adds more surface, which dents along with the rest but isn't part of what it hits things with.
    pub fn dress(&mut self, more: &MeshData) {
        let face = self.face_of.iter().max().map_or(0, |f| f + 1);
        self.face_of.extend(std::iter::repeat_n(face, more.vertices.len()));
        self.mesh.append(more);
    }

    /// Makes a bullet hole in it (see `holes`).
    pub(crate) fn pierce(&mut self, hole: &crate::holes::Hole, seed: u32) -> bool {
        crate::holes::pierce(&mut self.mesh, &mut self.face_of, hole, seed)
    }

    /// Pushes the metal within `radius` of `point` in along `dir`, tapering to the edge. Sheet with nowhere
    /// to go buckles as it's pushed, into creases that run round the dent and break up differently every
    /// time. It loses its paint where it stretches and tears where it has stretched too far. Returns false
    /// if nothing was close enough to move.
    pub fn push(&mut self, point: Vec3, dir: Vec3, depth: f32, radius: f32, seed: u32) -> bool {
        let moved = self.press(point, dir, depth, radius, seed);
        if moved {
            self.smooth_normals();
        }
        moved
    }

    /// `push`, with its normals left as they were for `smooth_normals` to see to after the last of several.
    pub(crate) fn press(&mut self, point: Vec3, dir: Vec3, depth: f32, radius: f32, seed: u32) -> bool {
        self.refine(point, radius);
        let side = dir.any_orthonormal_vector();
        let up = dir.cross(side);
        let offset = |p: Vec3| {
            let off = p - point;
            let d = off.length();
            (d < radius).then(|| {
                let out = d / radius;
                let taper = (1.0 - out * out).powi(2);
                let round = Vec3::new(off.dot(side), off.dot(up), 0.0) / d.max(1e-4) * 2.2;
                let wander = noise(round, seed) + 0.5 * noise(p * (3.0 / radius), seed ^ 91);
                // creases folded over half a dozen times between the middle and the edge
                let crease = ((out * 15.0 + wander * 2.6).sin()).abs() * 2.0 - 1.0;
                dir * depth * (taper + 0.13 * crease * taper.sqrt() * (out * 2.5).min(1.0))
            })
        };
        let mut moved = false;
        for v in &mut self.mesh.vertices {
            if let Some(o) = offset(Vec3::from(v.position)) {
                v.position = (Vec3::from(v.position) + o).to_array();
                moved = true;
            }
        }
        for p in &mut self.probes {
            let d = p.distance(point);
            if d < radius {
                *p += dir * depth * (1.0 - (d / radius).powi(2)).powi(2);
            }
        }
        if moved {
            self.strain(point, radius);
        }
        moved
    }

    /// Splits the edges round a dent until they're short enough to fold. Each is split or not by itself and has one middle, so
    /// the triangles on its two sides still meet: with every triangle cut in four whatever its shape, a shelf of 76 points came
    /// to 20,000 after two dents, most of them along its rim.
    fn refine(&mut self, point: Vec3, radius: f32) {
        const MOST: usize = 8_000;
        let fine = (radius / 9.0).max(self.finest);
        for _ in 0..5 {
            if self.mesh.vertices.len() > MOST {
                break;
            }
            let mut middles: HashMap<(u32, u32), u32> = HashMap::default();
            let mut kept = Vec::with_capacity(self.mesh.indices.len());
            for tri in std::mem::take(&mut self.mesh.indices).as_chunks::<3>().0 {
                let middle = [0, 1, 2].map(|k| {
                    let ends = (tri[k].min(tri[(k + 1) % 3]), tri[k].max(tri[(k + 1) % 3]));
                    let (a, b) = (self.mesh.vertices[ends.0 as usize], self.mesh.vertices[ends.1 as usize]);
                    let half = |x: [f32; 3], y: [f32; 3]| (Vec3::from(x) + Vec3::from(y)) * 0.5;
                    let (at, long) = (half(a.position, b.position), Vec3::from(a.position).distance(Vec3::from(b.position)));
                    (long > fine && at.distance(point) < radius + long).then(|| {
                        *middles.entry(ends).or_insert_with(|| {
                            let mut between = a;
                            (between.position, between.rest, between.color) = (at.to_array(), half(a.rest, b.rest).to_array(), half(a.color, b.color).to_array());
                            self.mesh.vertices.push(between);
                            self.face_of.push(self.face_of[ends.0 as usize]);
                            self.mesh.vertices.len() as u32 - 1
                        })
                    })
                });
                let from = |k: usize| [tri[k], tri[(k + 1) % 3], tri[(k + 2) % 3]];
                match middle {
                    [None, None, None] => kept.extend(tri),
                    [Some(ab), Some(bc), Some(ca)] => kept.extend([tri[0], ab, ca, ab, tri[1], bc, ca, bc, tri[2], ab, bc, ca]),
                    _ if middle.iter().flatten().count() == 1 => {
                        let k = middle.iter().position(Option::is_some).unwrap();
                        let ([a, b, c], ab) = (from(k), middle[k].unwrap());
                        kept.extend([a, ab, c, ab, b, c]);
                    }
                    _ => {
                        let k = middle.iter().position(Option::is_none).unwrap();
                        let ([a, b, c], bc, ca) = (from(k), middle[(k + 1) % 3].unwrap(), middle[(k + 2) % 3].unwrap());
                        kept.extend([bc, c, ca, a, b, bc, a, bc, ca]);
                    }
                }
            }
            self.mesh.indices = kept;
            if middles.is_empty() {
                break;
            }
        }
    }

    /// What stretching has done to the metal near `point`: past a few percent the paint flakes off it, and
    /// past what mild sheet takes, about a third, it's torn.
    fn strain(&mut self, point: Vec3, radius: f32) {
        const FLAKES: f32 = 0.08;
        const TEARS: f32 = 0.34;
        let mut kept = Vec::with_capacity(self.mesh.indices.len());
        for tri in std::mem::take(&mut self.mesh.indices).chunks(3) {
            let corners = [0, 1, 2].map(|k| self.mesh.vertices[tri[k] as usize]);
            if Vec3::from(corners[0].position).distance(point) > radius {
                kept.extend_from_slice(tri);
                continue;
            }
            let stretch = (0..3)
                .map(|k| {
                    let (a, b) = (&corners[k], &corners[(k + 1) % 3]);
                    Vec3::from(a.position).distance(Vec3::from(b.position)) / Vec3::from(a.rest).distance(Vec3::from(b.rest)).max(1e-5) - 1.0
                })
                .fold(0.0, f32::max);
            if stretch > TEARS {
                self.torn.push(corners.iter().map(|c| Vec3::from(c.rest)).sum::<Vec3>() / 3.0);
                continue;
            }
            kept.extend_from_slice(tri);
            let bare = ((stretch - FLAKES) / 0.1).clamp(0.0, 1.0);
            for &i in tri.iter().filter(|_| bare > 0.0) {
                let v = &mut self.mesh.vertices[i as usize];
                v.color = Vec3::from(v.color).lerp(BARE, bare).to_array();
                v.roughness = v.roughness.max(0.5 * bare);
            }
        }
        self.mesh.indices = kept;
    }

    pub(crate) fn smooth_normals(&mut self) {
        let key = |face: u32, p: [f32; 3]| (face, [(p[0] * 1e4) as i32, (p[1] * 1e4) as i32, (p[2] * 1e4) as i32]);
        let mut sums: HashMap<(u32, [i32; 3]), Vec3> = HashMap::default();
        for tri in self.mesh.indices.chunks(3) {
            let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| Vec3::from(self.mesh.vertices[i as usize].position));
            // unnormalized cross = area weighting
            let n = (b - a).cross(c - a);
            for &i in tri {
                *sums.entry(key(self.face_of[i as usize], self.mesh.vertices[i as usize].position)).or_default() += n;
            }
        }
        for (i, v) in self.mesh.vertices.iter_mut().enumerate() {
            if let Some(n) = sums.get(&key(self.face_of[i], v.position)) {
                v.normal = n.normalize_or(Vec3::from(v.normal)).to_array();
            }
        }
    }

    /// Convex hull around the dented surface, for the physics side.
    pub fn collision_hull(&self) -> Option<Hull> {
        Hull::from_points(&self.probes)
    }
}

#[cfg(test)]
mod dents {
    use super::*;

    fn sheet() -> DentMesh {
        DentMesh::new(&Hull::cuboid(Vec3::new(0.5, 0.005, 0.5)), Material::STEEL, Material::STEEL, 0.1)
    }

    #[test]
    fn a_dent_goes_as_deep_as_its_pushed_and_creases() {
        let mut panel = sheet();
        assert!(panel.push(Vec3::Y * 0.005, Vec3::NEG_Y, 0.05, 0.3, 5));
        let lowest = panel.mesh.vertices.iter().map(|v| v.position[1]).fold(f32::MAX, f32::min);
        assert!((-0.075..-0.045).contains(&lowest), "went to {lowest}");
        // the same push on another day folds it differently
        let mut other = sheet();
        other.push(Vec3::Y * 0.005, Vec3::NEG_Y, 0.05, 0.3, 6);
        let differ = panel.mesh.vertices.iter().zip(&other.mesh.vertices).filter(|(a, b)| (a.position[1] - b.position[1]).abs() > 0.002).count();
        assert!(differ > 50, "only {differ} points differ");
    }

    #[test]
    fn sheet_pushed_too_far_tears() {
        let mut panel = sheet();
        let area = |m: &MeshData| m.indices.chunks(3).map(|t| {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(m.vertices[t[k] as usize].rest));
            (b - a).cross(c - a).length() * 0.5
        }).sum::<f32>();
        let whole = area(&panel.mesh);
        panel.push(Vec3::Y * 0.005, Vec3::NEG_Y, 0.03, 0.2, 1);
        assert!(area(&panel.mesh) > whole * 0.999, "a shallow dent tore it");
        for k in 0..4 {
            panel.push(Vec3::new(0.0, -0.03 - 0.05 * k as f32, 0.0), Vec3::NEG_Y, 0.08, 0.16, k);
        }
        assert!(area(&panel.mesh) < whole * 0.995, "it never tore");
    }
}
