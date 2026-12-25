use glam::{DVec3, Mat3, Vec3};
use crate::{HashMap, HashSet, Rng};
use std::sync::OnceLock;

/// Convex face. Indices wind counter-clockwise seen from outside.
#[derive(Clone, Debug)]
pub struct Face {
    pub normal: Vec3,
    pub offset: f32,
    pub indices: Vec<u32>,
    /// Created by a fracture cut rather than the original surface. Renderers use it to pick the inner material.
    pub interior: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Edge {
    pub a: u32,
    pub b: u32,
    pub faces: [u32; 2],
}

#[derive(Clone, Debug)]
pub struct Polygon {
    pub points: Vec<Vec3>,
    pub interior: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct MassProps {
    pub mass: f32,
    pub center: Vec3,
    /// About `center`, in the hull's local axes.
    pub inertia: Mat3,
}

#[derive(Clone, Debug)]
pub struct Hull {
    pub vertices: Vec<Vec3>,
    pub faces: Vec<Face>,
    pub edges: Vec<Edge>,
    pub centroid: Vec3,
    pub min: Vec3,
    pub max: Vec3,
}

impl Hull {
    pub fn cuboid(half: Vec3) -> Hull {
        // Put together from its sides it took most of what opening a shelf did, and every box is the same one stretched.
        static CUBE: OnceLock<Hull> = OnceLock::new();
        if half.min_element() < 1e-3 {
            return Hull::boxed(half);
        }
        let mut hull = CUBE.get_or_init(|| Hull::boxed(Vec3::ONE)).clone();
        hull.vertices.iter_mut().for_each(|v| *v *= half);
        hull.faces.iter_mut().for_each(|f| f.offset = f.normal.abs().dot(half));
        (hull.min, hull.max) = (-half, half);
        hull
    }

    fn boxed(half: Vec3) -> Hull {
        let p = |x: f32, y: f32, z: f32| half * Vec3::new(x, y, z);
        let quads = [
            [p(1., -1., -1.), p(1., 1., -1.), p(1., 1., 1.), p(1., -1., 1.)],
            [p(-1., -1., -1.), p(-1., -1., 1.), p(-1., 1., 1.), p(-1., 1., -1.)],
            [p(-1., 1., -1.), p(-1., 1., 1.), p(1., 1., 1.), p(1., 1., -1.)],
            [p(-1., -1., -1.), p(1., -1., -1.), p(1., -1., 1.), p(-1., -1., 1.)],
            [p(-1., -1., 1.), p(1., -1., 1.), p(1., 1., 1.), p(-1., 1., 1.)],
            [p(-1., -1., -1.), p(-1., 1., -1.), p(1., 1., -1.), p(1., -1., -1.)],
        ];
        let polys: Vec<Polygon> = quads
            .iter()
            .map(|q| Polygon { points: q.to_vec(), interior: false })
            .collect();
        Hull::from_polygons(&polys).expect("cuboid is always a valid hull")
    }

    /// Builds a hull from closed convex polygon soup. Returns `None` if the result isn't a
    /// watertight convex solid (degenerate slivers from fracture end up here).
    pub fn from_polygons(polygons: &[Polygon]) -> Option<Hull> {
        const WELD: f32 = 1e-4;

        let mut vertices: Vec<Vec3> = Vec::new();
        let mut faces = Vec::new();
        for poly in polygons {
            let mut indices: Vec<u32> = Vec::with_capacity(poly.points.len());
            for &p in &poly.points {
                let i = match vertices.iter().position(|v| v.distance_squared(p) < WELD * WELD) {
                    Some(i) => i,
                    None => {
                        vertices.push(p);
                        vertices.len() - 1
                    }
                } as u32;
                if indices.last() != Some(&i) {
                    indices.push(i);
                }
            }
            while indices.len() > 1 && indices.first() == indices.last() {
                indices.pop();
            }
            if indices.len() < 3 {
                continue;
            }

            let normal = newell_normal(&vertices, &indices);
            if normal.length_squared() < 1e-12 {
                continue;
            }
            let normal = normal.normalize();
            let center = indices.iter().map(|&i| vertices[i as usize]).sum::<Vec3>() / indices.len() as f32;
            faces.push(Face { normal, offset: normal.dot(center), indices, interior: poly.interior });
        }
        if faces.len() < 4 {
            return None;
        }

        let mut edge_faces: HashMap<(u32, u32), Vec<u32>> = HashMap::default();
        for (fi, face) in faces.iter().enumerate() {
            let n = face.indices.len();
            for k in 0..n {
                let (a, b) = (face.indices[k], face.indices[(k + 1) % n]);
                edge_faces.entry((a.min(b), a.max(b))).or_default().push(fi as u32);
            }
        }
        let mut edges = Vec::with_capacity(edge_faces.len());
        for ((a, b), fs) in edge_faces {
            if fs.len() != 2 {
                return None;
            }
            edges.push(Edge { a, b, faces: [fs[0], fs[1]] });
        }
        edges.sort_by_key(|e| (e.a, e.b));

        let centroid = vertices.iter().sum::<Vec3>() / vertices.len() as f32;
        let min = vertices.iter().fold(Vec3::MAX, |m, v| m.min(*v));
        let max = vertices.iter().fold(Vec3::MIN, |m, v| m.max(*v));
        Some(Hull { vertices, faces, edges, centroid, min, max })
    }

    /// Convex hull of a point cloud. Exactly coplanar triangles are merged into single faces so
    /// boxes and prisms come out with proper quads and n-gons.
    pub fn from_points(points: &[Vec3]) -> Option<Hull> {
        // where that goes wrong for want of digits, as it does round a sheet that's been crumpled, it's done again less finely
        Hull::round(points, false).filter(|hull| hull.sticks_out(points) < 1e-3 * (hull.max - hull.min).length()).or_else(|| Hull::round(points, true))
    }

    /// How far the furthest out of some points is outside it.
    fn sticks_out(&self, points: &[Vec3]) -> f32 {
        points.iter().map(|&p| self.faces.iter().map(|f| f.normal.dot(p) - f.offset).fold(f32::MIN, f32::max)).fold(f32::MIN, f32::max)
    }

    fn round(points: &[Vec3], again: bool) -> Option<Hull> {
        let (min, max) = bounds(points);
        let mut rng = Rng::new(points.len() as u64);
        let hair = (max - min).length() * 1e-4;
        let moved: Vec<Vec3> = if again { points.iter().map(|&p| p + rng.unit_vector() * hair).collect() } else { Vec::new() };
        let points = if again { &moved } else { points };
        let triangles = hull_triangles(points, again)?;
        let plane_eps = (max - min).length() * 1e-5;

        struct Group {
            normal: Vec3,
            offset: f32,
            points: Vec<Vec3>,
        }
        let mut groups: Vec<Group> = Vec::new();
        for [a, b, c] in &triangles {
            let (a, b, c) = (points[*a as usize], points[*b as usize], points[*c as usize]);
            let normal = (b - a).cross(c - a).normalize_or_zero();
            if normal == Vec3::ZERO {
                continue;
            }
            let offset = normal.dot(a);
            match groups.iter_mut().find(|g| g.normal.dot(normal) > 1.0 - 1e-6 && (g.offset - offset).abs() < plane_eps) {
                Some(g) => g.points.extend([a, b, c]),
                None => groups.push(Group { normal, offset, points: vec![a, b, c] }),
            }
        }

        let polygons: Vec<Polygon> =
            groups.iter().map(|g| Polygon { points: convex_polygon(&g.points, g.normal), interior: false }).collect();
        Hull::from_polygons(&polygons).or_else(|| {
            // merging can leave T-junctions on nearly flat clouds; plain triangles always close up
            let tris: Vec<Polygon> = triangles
                .iter()
                .map(|t| Polygon { points: t.iter().map(|&i| points[i as usize]).collect(), interior: false })
                .collect();
            Hull::from_polygons(&tris)
        })
    }

    /// Same hull moved so its center of mass sits at the origin, plus where that center was.
    pub fn centered(&self) -> (Hull, Vec3) {
        let center = self.mass_properties(1.0).center;
        (self.translated(-center), center)
    }

    pub fn polygons(&self) -> Vec<Polygon> {
        self.faces
            .iter()
            .map(|f| Polygon {
                points: f.indices.iter().map(|&i| self.vertices[i as usize]).collect(),
                interior: f.interior,
            })
            .collect()
    }

    /// The same shape `size` times as big. Building it again from scaled points can fail where the first
    /// didn't, since what counts as flat doesn't scale with it.
    pub fn scaled(&self, size: f32) -> Hull {
        let mut hull = self.clone();
        hull.vertices.iter_mut().for_each(|v| *v *= size);
        hull.faces.iter_mut().for_each(|f| f.offset *= size);
        hull.centroid *= size;
        hull.min *= size;
        hull.max *= size;
        hull
    }

    pub fn translated(&self, offset: Vec3) -> Hull {
        let mut hull = self.clone();
        for v in &mut hull.vertices {
            *v += offset;
        }
        for f in &mut hull.faces {
            f.offset += f.normal.dot(offset);
        }
        hull.centroid += offset;
        hull.min += offset;
        hull.max += offset;
        hull
    }

    pub fn support(&self, dir: Vec3) -> Vec3 {
        let mut best = self.vertices[0];
        let mut best_dot = best.dot(dir);
        for &v in &self.vertices[1..] {
            let d = v.dot(dir);
            if d > best_dot {
                best = v;
                best_dot = d;
            }
        }
        best
    }

    pub fn contains(&self, p: Vec3) -> bool {
        self.faces.iter().all(|f| f.normal.dot(p) - f.offset <= 0.0)
    }

    pub fn volume(&self) -> f32 {
        self.mass_properties(1.0).mass
    }

    /// Sums signed tetrahedra (origin, triangle) and their covariance, then shifts to the center of mass.
    pub fn mass_properties(&self, density: f32) -> MassProps {
        let canonical = Mat3::from_cols(
            Vec3::new(2.0, 1.0, 1.0),
            Vec3::new(1.0, 2.0, 1.0),
            Vec3::new(1.0, 1.0, 2.0),
        ) * (1.0 / 120.0);

        let mut volume = 0.0;
        let mut weighted_center = Vec3::ZERO;
        let mut covariance = Mat3::ZERO;
        for face in &self.faces {
            let a = self.vertices[face.indices[0] as usize];
            for k in 1..face.indices.len() - 1 {
                let b = self.vertices[face.indices[k] as usize];
                let c = self.vertices[face.indices[k + 1] as usize];
                let m = Mat3::from_cols(a, b, c);
                let det = m.determinant();
                volume += det / 6.0;
                weighted_center += (a + b + c) * (det / 24.0);
                covariance += m * canonical * m.transpose() * det;
            }
        }
        if volume <= 1e-9 {
            return MassProps { mass: 0.0, center: self.centroid, inertia: Mat3::ZERO };
        }

        let center = weighted_center / volume;
        let outer = Mat3::from_cols(center * center.x, center * center.y, center * center.z);
        let covariance = (covariance - outer * volume) * density;
        let trace = covariance.x_axis.x + covariance.y_axis.y + covariance.z_axis.z;
        MassProps {
            mass: volume * density,
            center,
            inertia: Mat3::from_diagonal(Vec3::splat(trace)) - covariance,
        }
    }
}

fn bounds(points: &[Vec3]) -> (Vec3, Vec3) {
    points.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)))
}

/// Incremental 3D hull. O(n * faces), which is fine for the few hundred points we feed it. What goes wrong is
/// that a point a hair off a flat side sees some of its triangles and not others. Done `again`, each has been moved a hair of its own,
/// so that no four are in a plane and what it sees is all of a piece, and those that are hardly outside are left out.
fn hull_triangles(points: &[Vec3], again: bool) -> Option<Vec<[u32; 3]>> {
    if points.len() < 4 {
        return None;
    }
    let (min, max) = bounds(points);
    let eps = (max - min).length() * 1e-6;
    if eps == 0.0 {
        return None;
    }

    let far_from = |pred: &dyn Fn(Vec3) -> f32| (0..points.len()).max_by(|&i, &j| pred(points[i]).total_cmp(&pred(points[j]))).unwrap();
    let i0 = far_from(&|p| -p.x);
    let i1 = far_from(&|p| p.distance_squared(points[i0]));
    let line = (points[i1] - points[i0]).normalize_or_zero();
    let i2 = far_from(&|p| (p - points[i0]).cross(line).length_squared());
    let plane = (points[i1] - points[i0]).cross(points[i2] - points[i0]).normalize_or_zero();
    let i3 = far_from(&|p| plane.dot(p - points[i0]).abs());
    if plane == Vec3::ZERO || plane.dot(points[i3] - points[i0]).abs() < eps * 10.0 {
        return None;
    }

    let normal = |f: &[u32; 3]| {
        let (a, b, c) = (points[f[0] as usize], points[f[1] as usize], points[f[2] as usize]);
        (b - a).cross(c - a)
    };
    let seed = [i0 as u32, i1 as u32, i2 as u32, i3 as u32];
    let mut faces: Vec<[u32; 3]> = Vec::new();
    for skip in 0..4 {
        let mut f: Vec<u32> = (0..4).filter(|&k| k != skip).map(|k| seed[k]).collect();
        let mut face = [f[0], f[1], f[2]];
        if normal(&face).dot(points[seed[skip] as usize] - points[face[0] as usize]) > 0.0 {
            f.swap(1, 2);
            face = [f[0], f[1], f[2]];
        }
        faces.push(face);
    }

    let outside = |f: &[u32; 3], p: DVec3| {
        let [a, b, c] = f.map(|i| points[i as usize].as_dvec3());
        (b - a).cross(c - a).normalize_or_zero().dot(p - a)
    };
    let mut visible = Vec::new();
    let mut edges = HashSet::default();
    for (i, &p) in points.iter().enumerate() {
        if seed.contains(&(i as u32)) {
            continue;
        }
        visible.clear();
        if again {
            let (p, hardly) = (p.as_dvec3(), eps as f64 * 1000.0);
            if faces.iter().any(|f| outside(f, p) > hardly) {
                visible.extend((0..faces.len()).filter(|&f| outside(&faces[f], p) > 0.0));
            }
        } else {
            visible.extend((0..faces.len()).filter(|&f| {
                let n = normal(&faces[f]).normalize_or_zero();
                n.dot(p - points[faces[f][0] as usize]) > eps
            }));
        }
        if visible.is_empty() {
            continue;
        }

        let round = |&f: &usize| {
            let [a, b, c] = faces[f];
            [(a, b), (b, c), (c, a)]
        };
        edges.clear();
        edges.extend(visible.iter().flat_map(round));
        // in the faces' order, not the set's, which is different every run: rounding depends on it, so now and then
        // a hull that had always closed up didn't
        let horizon: Vec<(u32, u32)> = visible.iter().flat_map(round).filter(|&(a, b)| !edges.contains(&(b, a))).collect();
        for &f in visible.iter().rev() {
            faces.swap_remove(f);
        }
        faces.extend(horizon.into_iter().map(|(a, b)| [a, b, i as u32]));
        // Closed round n points there are 2n - 4 triangles at the most. Once rounding has a point see a face here and there and not
        // those between, it leaves more than it takes, and twice as many again with every point after it: one sheet of a till
        // took all the memory there was and never came to an end.
        if faces.len() > 2 * points.len() {
            return None;
        }
    }
    Some(faces)
}

/// Points on a plane -> their convex outline, counter-clockwise around `normal`.
fn convex_polygon(points: &[Vec3], normal: Vec3) -> Vec<Vec3> {
    let u = normal.any_orthonormal_vector();
    let v = normal.cross(u);
    let mut pts: Vec<(f32, f32, Vec3)> = points.iter().map(|p| (p.dot(u), p.dot(v), *p)).collect();
    pts.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    pts.dedup_by(|a, b| a.2.distance_squared(b.2) < 1e-12);

    let cross = |o: &(f32, f32, Vec3), a: &(f32, f32, Vec3), b: &(f32, f32, Vec3)| (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0);
    let mut hull: Vec<(f32, f32, Vec3)> = Vec::with_capacity(pts.len() * 2);
    for pass in 0..2 {
        let start = hull.len();
        let iter: Box<dyn Iterator<Item = &(f32, f32, Vec3)>> = if pass == 0 { Box::new(pts.iter()) } else { Box::new(pts.iter().rev()) };
        for p in iter {
            while hull.len() >= start + 2 && cross(&hull[hull.len() - 2], &hull[hull.len() - 1], p) <= 0.0 {
                hull.pop();
            }
            hull.push(*p);
        }
        hull.pop();
    }
    hull.into_iter().map(|p| p.2).collect()
}

fn newell_normal(vertices: &[Vec3], indices: &[u32]) -> Vec3 {
    let mut n = Vec3::ZERO;
    for k in 0..indices.len() {
        let a = vertices[indices[k] as usize];
        let b = vertices[indices[(k + 1) % indices.len()] as usize];
        n.x += (a.y - b.y) * (a.z + b.z);
        n.y += (a.z - b.z) * (a.x + b.x);
        n.z += (a.x - b.x) * (a.y + b.y);
    }
    n
}

/// Sutherland–Hodgman against one plane, keeping the side where `dot(normal, p) <= offset`.
pub(crate) fn clip_polygon(points: &[Vec3], normal: Vec3, offset: f32) -> Vec<Vec3> {
    let mut out = Vec::with_capacity(points.len() + 2);
    for i in 0..points.len() {
        let a = points[i];
        let b = points[(i + 1) % points.len()];
        let da = normal.dot(a) - offset;
        let db = normal.dot(b) - offset;
        if da <= 0.0 {
            out.push(a);
        }
        if (da < 0.0) != (db < 0.0) && (da - db).abs() > 1e-12 {
            out.push(a + (b - a) * (da / (da - db)));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_stretched_from_a_cube_is_the_one_put_together_from_its_sides() {
        for half in [Vec3::new(0.3, 0.05, 1.7), Vec3::splat(0.002), Vec3::new(12.0, 0.5, 0.11)] {
            let (one, other) = (Hull::cuboid(half), Hull::boxed(half));
            let of = |hull: &Hull| (hull.vertices.clone(), hull.edges.iter().map(|e| (e.a, e.b, e.faces)).collect::<Vec<_>>(), hull.min, hull.max);
            assert_eq!(of(&one), of(&other));
            assert!(one.centroid.distance(other.centroid) < 1e-6);
            for (a, b) in one.faces.iter().zip(&other.faces) {
                assert!(a.normal.distance(b.normal) < 1e-6 && (a.offset - b.offset).abs() < 1e-6 * half.max_element() && a.indices == b.indices);
            }
        }
    }

    /// The points a sheet 1.25 m by 0.46 is probed at, pressed in at a few places as `DentMesh::press` does.
    fn crumpled(rng: &mut crate::Rng) -> Vec<Vec3> {
        let half = Vec3::new(0.62, 0.015, 0.23);
        let steps = |half: f32| -> Vec<f32> { (0..=8).map(|k| half * (k as f32 / 4.0 - 1.0)).collect() };
        let mut points: Vec<Vec3> = steps(half.x).iter().flat_map(|&x| steps(half.z).into_iter().flat_map(move |z| [Vec3::new(x, -half.y, z), Vec3::new(x, half.y, z)])).collect();
        for _ in 0..rng.range(1.0, 7.0) as usize {
            let at = Vec3::new(rng.range(-0.62, 0.62), 0.015, rng.range(-0.23, 0.23));
            let (way, depth) = (rng.unit_vector(), rng.range(0.0001, 0.25));
            let radius = 0.1 + depth * 2.4;
            for p in &mut points {
                let d = p.distance(at);
                if d < radius {
                    *p += way * depth * (1.0 - (d / radius).powi(2)).powi(2);
                }
            }
        }
        points
    }

    #[test]
    fn a_crumpled_sheet_has_a_hull_with_no_more_faces_than_it_can_have() {
        let (mut none, mut again, mut wrong) = (0, 0, 0);
        for seed in 0..4000 {
            let points = crumpled(&mut crate::Rng::new(seed));
            let quick = Hull::round(&points, false);
            again += quick.as_ref().is_none_or(|hull| hull.sticks_out(&points) > 1e-3) as usize;
            let Some(hull) = Hull::from_points(&points) else { none += 1; continue };
            assert!(hull.faces.len() <= 2 * points.len(), "sheet {seed}: {} faces round {} points", hull.faces.len(), points.len());
            let outside = hull.sticks_out(&points);
            wrong += (outside > 0.004) as usize;
        }
        println!("{again} of 4000 done again, {none} with none, {wrong} wrong");
        assert!(none + wrong < 40, "{none} of 4000 have none and {wrong} stick out of theirs");
    }

    #[test]
    fn the_same_points_always_make_the_same_hull() {
        // a lumpy ball, so there are plenty of ways round to build it
        let points: Vec<Vec3> = (0..90)
            .map(|k| {
                let y = 1.0 - (k as f32 + 0.5) / 45.0;
                let (around, r) = (k as f32 * 2.399_963, (1.0 - y * y).sqrt());
                Vec3::new(r * around.cos(), y * 1.4, r * around.sin()) * (0.1 + 0.002 * (k as f32 * 1.7).sin())
            })
            .collect();
        let first = Hull::from_points(&points).unwrap();
        for _ in 0..20 {
            let again = Hull::from_points(&points).unwrap();
            assert_eq!(first.vertices, again.vertices);
            assert!(first.faces.iter().zip(&again.faces).all(|(a, b)| a.indices == b.indices && a.offset == b.offset));
        }
    }

    #[test]
    fn cuboid_mass() {
        let hull = Hull::cuboid(Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(hull.faces.len(), 6);
        assert_eq!(hull.edges.len(), 12);
        let props = hull.mass_properties(1.0);
        assert!((props.mass - 48.0).abs() < 1e-3);
        assert!(props.center.length() < 1e-4);
        // box inertia: m/12 * (h^2 + d^2) with full extents 2,4,6
        let ix = 48.0 / 12.0 * (16.0 + 36.0);
        assert!((props.inertia.x_axis.x - ix).abs() < 1e-2);
        assert!(props.inertia.x_axis.y.abs() < 1e-3);
    }

    #[test]
    fn hull_from_box_corners_has_quads() {
        let mut points = Vec::new();
        for x in [-1.0, 1.0] {
            for y in [-0.5, 0.5] {
                for z in [-2.0, 2.0] {
                    points.push(Vec3::new(x, y, z));
                }
            }
        }
        points.push(Vec3::ZERO);
        points.push(Vec3::new(0.2, 0.1, -0.3));
        let hull = Hull::from_points(&points).unwrap();
        assert_eq!(hull.faces.len(), 6);
        assert_eq!(hull.edges.len(), 12);
        assert!((hull.volume() - 8.0).abs() < 1e-3);
    }

    #[test]
    fn hull_from_sphere_points() {
        let mut rng = crate::Rng::new(3);
        let points: Vec<Vec3> = (0..300).map(|_| rng.unit_vector()).collect();
        let hull = Hull::from_points(&points).unwrap();
        let v = hull.volume();
        assert!(v > 3.9 && v < 4.19, "volume {v}");
        assert!(points.iter().all(|p| hull.faces.iter().all(|f| f.normal.dot(*p) - f.offset < 1e-3)));
    }

    #[test]
    fn offset_hull_center() {
        let hull = Hull::cuboid(Vec3::ONE).translated(Vec3::new(5.0, 0.0, 0.0));
        let props = hull.mass_properties(1.0);
        assert!((props.center - Vec3::new(5.0, 0.0, 0.0)).length() < 1e-3);
        assert!((props.inertia.x_axis.x - 8.0 / 12.0 * 8.0).abs() < 1e-2);
    }
}
