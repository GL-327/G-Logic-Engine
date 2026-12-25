//! Narrowphase. Every routine returns a normal pointing from body A to body B and contact
//! points sitting halfway between the two surfaces. Separation is negative when penetrating.

use std::cell::RefCell;
use crate::body::{Body, Shape};
use crate::hull::{clip_polygon, Hull};
use glam::Vec3;

#[derive(Clone, Copy, Debug)]
pub(crate) struct ContactPoint {
    pub point: Vec3,
    pub separation: f32,
}

#[derive(Clone, Debug)]
pub(crate) struct Collision {
    pub normal: Vec3,
    pub points: Vec<ContactPoint>,
}

impl Collision {
    fn flipped(mut self) -> Self {
        self.normal = -self.normal;
        self
    }
}

pub(crate) fn collide(a: &Body, b: &Body, margin: f32) -> Option<Collision> {
    match (&a.shape, &b.shape) {
        (Shape::Sphere { radius: ra }, Shape::Sphere { radius: rb }) => {
            sphere_sphere(a.position, *ra, b.position, *rb, margin)
        }
        (Shape::Hull(hull), Shape::Sphere { radius }) => sphere_hull(b.position, *radius, hull, a, margin),
        (Shape::Sphere { radius }, Shape::Hull(hull)) => {
            sphere_hull(a.position, *radius, hull, b, margin).map(Collision::flipped)
        }
        (Shape::Hull(ha), Shape::Hull(hb)) => hull_hull(ha, a, hb, b, margin),
        (Shape::Plane, Shape::Sphere { radius }) => plane_sphere(a.plane(), b.position, *radius, margin),
        (Shape::Sphere { radius }, Shape::Plane) => {
            plane_sphere(b.plane(), a.position, *radius, margin).map(Collision::flipped)
        }
        (Shape::Plane, Shape::Hull(hull)) => plane_hull(a.plane(), hull, b, margin),
        (Shape::Hull(hull), Shape::Plane) => plane_hull(b.plane(), hull, a, margin).map(Collision::flipped),
        (Shape::Plane, Shape::Plane) => None,
    }
}

/// While the halves still face the seam, only their cut faces can be the reference for a
/// contact. A side face within the speculative margin can otherwise catch on the next brick.
pub(crate) fn collide_cut(a: &Body, b: &Body, n_a: Vec3, n_b: Vec3, margin: f32) -> Option<Option<Collision>> {
    let (Shape::Hull(ha), Shape::Hull(hb)) = (&a.shape, &b.shape) else { return None };
    let normal = a.rotation * n_a;
    if normal.dot(b.rotation * n_b) > -0.995 || normal.dot(b.position - a.position) <= 0.0 {
        return None;
    }
    let face = |hull: &Hull, local: Vec3| hull.faces.iter().position(|f| f.normal.dot(local) > 0.9999);
    let (fa, fb) = (face(ha, n_a), face(hb, n_b));
    if fa.is_none() && fb.is_none() {
        return Some(None);
    }
    let (a, b) = (Posed::new(ha, a), Posed::new(hb, b));
    Some(fa.and_then(|i| face_contact(&a, i, &b, margin))
        .or_else(|| fb.and_then(|i| face_contact(&b, i, &a, margin)).map(Collision::flipped)))
}

fn sphere_sphere(pa: Vec3, ra: f32, pb: Vec3, rb: f32, margin: f32) -> Option<Collision> {
    let delta = pb - pa;
    let dist = delta.length();
    let separation = dist - ra - rb;
    if separation > margin {
        return None;
    }
    let normal = if dist > 1e-6 { delta / dist } else { Vec3::Y };
    let point = pa + normal * (ra + separation * 0.5);
    Some(Collision { normal, points: vec![ContactPoint { point, separation }] })
}

fn plane_sphere((n, d): (Vec3, f32), center: Vec3, radius: f32, margin: f32) -> Option<Collision> {
    let separation = n.dot(center) - d - radius;
    if separation > margin {
        return None;
    }
    let point = center - n * (radius + separation * 0.5);
    Some(Collision { normal: n, points: vec![ContactPoint { point, separation }] })
}

fn plane_hull((n, d): (Vec3, f32), hull: &Hull, body: &Body, margin: f32) -> Option<Collision> {
    if body.bottom_contacts_only {
        let local_n = body.rotation.inverse() * n;
        let base = n.dot(body.position) - d;
        let min_local = hull.vertices.iter().map(|&v| local_n.dot(v)).fold(f32::MAX, f32::min);
        if base + min_local > margin {
            return None;
        }
        // Keep only downward-facing facets so thin parts do not receive contacts on their top face.
        let best_dot = hull
            .faces
            .iter()
            .filter(|f| f.indices.iter().any(|&vi| local_n.dot(hull.vertices[vi as usize]) <= min_local + 1e-4))
            .map(|f| f.normal.dot(local_n))
            .fold(0.0f32, f32::min);
        let cutoff = (best_dot * 0.15).min(-0.05);
        let mut points = Vec::new();
        for (vi, &v) in hull.vertices.iter().enumerate() {
            let w = body.to_world(v);
            let separation = n.dot(w) - d;
            if separation <= margin
                && hull
                    .faces
                    .iter()
                    .any(|f| f.normal.dot(local_n) <= cutoff && f.indices.iter().any(|&i| i as usize == vi))
            {
                points.push(ContactPoint { point: w - n * (separation * 0.5), separation });
            }
        }
        if points.is_empty() {
            return None;
        }
        reduce(&mut points, n);
        return Some(Collision { normal: n, points });
    }
    // The face lying against the plane, as `face_contact` takes it between hulls, and the lowest
    // vertex if that's on another. Every vertex inside the margin won't do: on a round hull those
    // go well up the sides, crowd the touching ones out of the four `reduce` keeps, and the hull
    // rocks on one point for good.
    let local_n = body.rotation.inverse() * n;
    let face = hull.faces.iter().min_by(|f, g| f.normal.dot(local_n).total_cmp(&g.normal.dot(local_n)))?;
    let lowest = (0..hull.vertices.len() as u32).min_by(|&i, &j| local_n.dot(hull.vertices[i as usize]).total_cmp(&local_n.dot(hull.vertices[j as usize])))?;
    let mut points = Vec::new();
    for &vi in face.indices.iter().chain((!face.indices.contains(&lowest)).then_some(&lowest)) {
        let w = body.to_world(hull.vertices[vi as usize]);
        let separation = n.dot(w) - d;
        if separation <= margin {
            points.push(ContactPoint { point: w - n * (separation * 0.5), separation });
        }
    }
    if points.is_empty() {
        return None;
    }
    reduce(&mut points, n);
    Some(Collision { normal: n, points })
}

/// Normal points from the hull to the sphere.
fn sphere_hull(center: Vec3, radius: f32, hull: &Hull, body: &Body, margin: f32) -> Option<Collision> {
    let c = body.to_local(center);
    let (best_face, best_dist) = hull
        .faces
        .iter()
        .enumerate()
        .map(|(i, f)| (i, f.normal.dot(c) - f.offset))
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    if best_dist > radius + margin {
        return None;
    }

    let (normal, surface, separation) = if best_dist <= 0.0 {
        let n = hull.faces[best_face].normal;
        (n, c - n * best_dist, best_dist - radius)
    } else {
        let q = closest_point_on_hull(hull, c);
        let delta = c - q;
        let dist = delta.length();
        if dist - radius > margin {
            return None;
        }
        let n = if dist > 1e-6 { delta / dist } else { hull.faces[best_face].normal };
        (n, q, dist - radius)
    };

    Some(Collision {
        normal: body.rotation * normal,
        points: vec![ContactPoint { point: body.to_world(surface + normal * (separation * 0.5)), separation }],
    })
}

fn closest_point_on_hull(hull: &Hull, p: Vec3) -> Vec3 {
    let mut best = p;
    let mut best_d2 = f32::MAX;
    for face in &hull.faces {
        let d = face.normal.dot(p) - face.offset;
        if d <= 0.0 {
            continue;
        }
        let q = closest_point_on_face(hull, face, p - face.normal * d);
        let d2 = q.distance_squared(p);
        if d2 < best_d2 {
            best_d2 = d2;
            best = q;
        }
    }
    best
}

fn closest_point_on_face(hull: &Hull, face: &crate::hull::Face, x: Vec3) -> Vec3 {
    let n = face.indices.len();
    let vert = |k: usize| hull.vertices[face.indices[k % n] as usize];
    let inside = (0..n).all(|k| (vert(k + 1) - vert(k)).cross(x - vert(k)).dot(face.normal) >= 0.0);
    if inside {
        return x;
    }
    (0..n)
        .map(|k| closest_point_on_segment(vert(k), vert(k + 1), x))
        .min_by(|a, b| a.distance_squared(x).total_cmp(&b.distance_squared(x)))
        .unwrap_or(x)
}

fn closest_point_on_segment(a: Vec3, b: Vec3, p: Vec3) -> Vec3 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
    a + ab * t
}

/// Hull vertices and planes moved into world space.
struct Posed<'a> {
    hull: &'a Hull,
    verts: Vec<Vec3>,
    /// The same again eight at a time, all their x, y and z together, to be gone through quickly: a part of a body has some 90 of
    /// them and 180 faces, and each face of one is tried against every vertex of the other.
    lanes: Vec<[[f32; 8]; 3]>,
    normals: Vec<Vec3>,
    offsets: Vec<f32>,
    center: Vec3,
}

type Buffers = (Vec<Vec3>, Vec<[[f32; 8]; 3]>, Vec<Vec3>, Vec<f32>);

thread_local! {
    /// Buffers poses were in, to pose the next in: thousands of pairs a step asking the heap for six each,
    /// from every core at once, wait on it more than they work.
    static SPARE: RefCell<Vec<Buffers>> = const { RefCell::new(Vec::new()) };
}

impl Drop for Posed<'_> {
    fn drop(&mut self) {
        let used = (std::mem::take(&mut self.verts), std::mem::take(&mut self.lanes), std::mem::take(&mut self.normals), std::mem::take(&mut self.offsets));
        SPARE.with_borrow_mut(|spare| spare.push(used));
    }
}

impl<'a> Posed<'a> {
    fn new(hull: &'a Hull, body: &Body) -> Self {
        let (mut verts, mut lanes, mut normals, mut offsets) = SPARE.with_borrow_mut(|spare| spare.pop()).unwrap_or_default();
        verts.clear();
        lanes.clear();
        normals.clear();
        offsets.clear();
        verts.extend(hull.vertices.iter().map(|&v| body.to_world(v)));
        // what's over at the end is filled with the last of them
        lanes.extend(verts.chunks(8).map(|some| [0, 1, 2].map(|axis| std::array::from_fn(|k| some[k.min(some.len() - 1)][axis]))));
        normals.extend(hull.faces.iter().map(|f| body.rotation * f.normal));
        offsets.extend(hull.faces.iter().zip(&normals).map(|(f, n)| f.offset + n.dot(body.position)));
        Posed { hull, verts, lanes, normals, offsets, center: body.to_world(hull.centroid) }
    }

    fn vert(&self, i: u32) -> Vec3 {
        self.verts[i as usize]
    }

    /// How far along `n` its nearest vertex is.
    fn nearest(&self, n: Vec3) -> f32 {
        let mut least = [f32::MAX; 8];
        for [x, y, z] in &self.lanes {
            for k in 0..8 {
                let along = n.x * x[k] + n.y * y[k] + n.z * z[k];
                least[k] = if along < least[k] { along } else { least[k] };
            }
        }
        least.into_iter().fold(f32::MAX, f32::min)
    }
}

struct EdgeQuery {
    separation: f32,
    edge_a: usize,
    edge_b: usize,
    normal: Vec3,
}

// SAT over face normals of both hulls plus the edge pairs that form Minkowski faces
// (Gregorius, "The Separating Axis Test between Convex Polyhedra", GDC 2013).
fn hull_hull(ha: &Hull, a: &Body, hb: &Hull, b: &Body, margin: f32) -> Option<Collision> {
    // most pairs that come near don't touch, and the line between their middles usually shows it
    let between = b.position - a.position;
    if let Some(n) = between.try_normalize() {
        let reach = |hull: &Hull, along: Vec3| hull.vertices.iter().map(|v| along.dot(*v)).fold(f32::MIN, f32::max);
        if between.dot(n) - reach(ha, a.rotation.inverse() * n) - reach(hb, b.rotation.inverse() * -n) > margin {
            return None;
        }
    }
    let pa = Posed::new(ha, a);
    let pb = Posed::new(hb, b);

    let (sep_a, face_a) = query_faces(&pa, &pb, margin);
    if sep_a > margin {
        return None;
    }
    let (sep_b, face_b) = query_faces(&pb, &pa, margin);
    if sep_b > margin {
        return None;
    }
    let edge = query_edges(&pa, &pb, sep_a.max(sep_b));
    if edge.separation > margin {
        return None;
    }

    // Bias towards face contacts: they give full manifolds and stack far better.
    const SLOP: f32 = 0.0025;
    if edge.separation > 0.9 * sep_a.max(sep_b) + SLOP {
        // Apart, the edges' axis only says how far they are if they face each other. Two that pass by each
        // other's ends are further off than that, and a contact there would stop what's going past them.
        let (ea, eb) = (pa.hull.edges[edge.edge_a], pb.hull.edges[edge.edge_b]);
        let (c1, c2) = closest_points_between_segments(pa.vert(ea.a), pa.vert(ea.b), pb.vert(eb.a), pb.vert(eb.b));
        if edge.separation <= 0.0 || (c2 - c1 - edge.normal * edge.separation).length() < SLOP {
            return edge_contact(&pa, &pb, &edge);
        }
    }
    if sep_b > 0.98 * sep_a + SLOP {
        face_contact(&pb, face_b, &pa, margin).map(Collision::flipped)
    } else {
        face_contact(&pa, face_a, &pb, margin)
    }
}

/// The face of `a` that `b` is furthest from, or the first it's more than `margin` from.
fn query_faces(a: &Posed, b: &Posed, margin: f32) -> (f32, usize) {
    let mut best = (f32::MIN, 0);
    for (i, &n) in a.normals.iter().enumerate() {
        let separation = b.nearest(n) - a.offsets[i];
        if separation > best.0 {
            best = (separation, i);
            if separation > margin {
                break;
            }
        }
    }
    best
}

/// The best separating axis made by an edge of each hull, if any beats `floor`, what the faces gave.
///
/// Along any direction two hulls are no further apart than their middles are, so an edge whose
/// directions (between its two faces' normals) all point away from the other hull can't do it, and
/// dropping those first saves most of the pairs. Where both hulls are so finely faceted that plenty are
/// left, like two parts of a body, a face already points near enough every way.
fn query_edges(a: &Posed, b: &Posed, floor: f32) -> EdgeQuery {
    const MOST_PAIRS: usize = 1500;
    let apart = b.center - a.center;
    let facing = |of: &Posed, sign: f32| -> Vec<usize> {
        let towards = |f: u32| (of.normals[f as usize] * sign).dot(apart) > floor - 0.02;
        (0..of.hull.edges.len()).filter(|&i| of.hull.edges[i].faces.iter().any(|&f| towards(f))).collect()
    };
    let (edges_a, edges_b) = (facing(a, 1.0), facing(b, -1.0));
    let mut best = EdgeQuery { separation: f32::MIN, edge_a: 0, edge_b: 0, normal: Vec3::Y };
    if edges_a.len() * edges_b.len() > MOST_PAIRS {
        return best;
    }
    for i in edges_a {
        let ea = &a.hull.edges[i];
        let p1 = a.vert(ea.a);
        let e1 = a.vert(ea.b) - p1;
        let u1 = a.normals[ea.faces[0] as usize];
        let u2 = a.normals[ea.faces[1] as usize];

        for &j in &edges_b {
            let eb = &b.hull.edges[j];
            let v1 = -b.normals[eb.faces[0] as usize];
            let v2 = -b.normals[eb.faces[1] as usize];
            if !is_minkowski_face(u1, u2, v1, v2) {
                continue;
            }

            let p2 = b.vert(eb.a);
            let e2 = b.vert(eb.b) - p2;
            let axis = e1.cross(e2);
            let len = axis.length();
            if len < 1e-5 * e1.length() * e2.length() {
                continue;
            }
            let mut normal = axis / len;
            if normal.dot(p1 - a.center) < 0.0 {
                normal = -normal;
            }
            let separation = normal.dot(p2 - p1);
            if separation > best.separation {
                best = EdgeQuery { separation, edge_a: i, edge_b: j, normal };
            }
        }
    }
    best
}

/// Do arcs AB and CD on the Gauss map intersect?
fn is_minkowski_face(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> bool {
    let bxa = b.cross(a);
    let dxc = d.cross(c);
    let cba = c.dot(bxa);
    let dba = d.dot(bxa);
    let adc = a.dot(dxc);
    let bdc = b.dot(dxc);
    cba * dba < 0.0 && adc * bdc < 0.0 && cba * bdc > 0.0
}

fn face_contact(reference: &Posed, ref_face: usize, incident: &Posed, margin: f32) -> Option<Collision> {
    let n = reference.normals[ref_face];
    let inc_face = (0..incident.normals.len())
        .min_by(|&i, &j| incident.normals[i].dot(n).total_cmp(&incident.normals[j].dot(n)))?;

    let mut poly: Vec<Vec3> = incident.hull.faces[inc_face].indices.iter().map(|&i| incident.vert(i)).collect();
    let face = &reference.hull.faces[ref_face];
    let count = face.indices.len();
    for k in 0..count {
        let v0 = reference.vert(face.indices[k]);
        let v1 = reference.vert(face.indices[(k + 1) % count]);
        let side = (v1 - v0).cross(n).normalize_or_zero();
        poly = clip_polygon(&poly, side, side.dot(v0));
        if poly.is_empty() {
            return None;
        }
    }

    let offset = reference.offsets[ref_face];
    let mut points: Vec<ContactPoint> = poly
        .into_iter()
        .filter_map(|p| {
            let separation = n.dot(p) - offset;
            (separation <= margin).then(|| ContactPoint { point: p - n * (separation * 0.5), separation })
        })
        .collect();
    if points.is_empty() {
        return None;
    }
    reduce(&mut points, n);
    Some(Collision { normal: n, points })
}

fn edge_contact(a: &Posed, b: &Posed, query: &EdgeQuery) -> Option<Collision> {
    let ea = a.hull.edges[query.edge_a];
    let eb = b.hull.edges[query.edge_b];
    let (c1, c2) = closest_points_between_segments(a.vert(ea.a), a.vert(ea.b), b.vert(eb.a), b.vert(eb.b));
    Some(Collision {
        normal: query.normal,
        points: vec![ContactPoint { point: (c1 + c2) * 0.5, separation: query.separation }],
    })
}

fn closest_points_between_segments(p1: Vec3, q1: Vec3, p2: Vec3, q2: Vec3) -> (Vec3, Vec3) {
    let d1 = q1 - p1;
    let d2 = q2 - p2;
    let r = p1 - p2;
    let a = d1.length_squared();
    let e = d2.length_squared();
    let f = d2.dot(r);
    let c = d1.dot(r);
    let b = d1.dot(d2);
    let denom = a * e - b * b;

    let mut s = if denom > 1e-10 { ((b * f - c * e) / denom).clamp(0.0, 1.0) } else { 0.0 };
    let mut t = (b * s + f) / e.max(1e-10);
    if t < 0.0 {
        t = 0.0;
        s = (-c / a.max(1e-10)).clamp(0.0, 1.0);
    } else if t > 1.0 {
        t = 1.0;
        s = ((b - c) / a.max(1e-10)).clamp(0.0, 1.0);
    }
    (p1 + d1 * s, p2 + d2 * t)
}

/// Keeps at most 4 points: the deepest, then the ones spanning the largest area.
fn reduce(points: &mut Vec<ContactPoint>, normal: Vec3) {
    if points.len() <= 4 {
        return;
    }
    let deepest = (0..points.len()).min_by(|&i, &j| points[i].separation.total_cmp(&points[j].separation)).unwrap();
    let p0 = points[deepest].point;
    let far = (0..points.len())
        .max_by(|&i, &j| points[i].point.distance_squared(p0).total_cmp(&points[j].point.distance_squared(p0)))
        .unwrap();
    let p1 = points[far].point;
    let area = |p: Vec3| (p1 - p0).cross(p - p0).dot(normal);
    let third = (0..points.len())
        .max_by(|&i, &j| area(points[i].point).abs().total_cmp(&area(points[j].point).abs()))
        .unwrap();
    let p2 = points[third].point;

    // The fourth point is the one furthest outside the triangle so far.
    let tri = [p0, p1, p2];
    let winding = area(p2).signum();
    let outside = |p: Vec3| {
        (0..3)
            .map(|k| (tri[(k + 1) % 3] - tri[k]).cross(p - tri[k]).dot(normal) * winding)
            .fold(f32::MAX, f32::min)
    };
    let fourth = (0..points.len())
        .filter(|&i| i != deepest && i != far && i != third)
        .min_by(|&i, &j| outside(points[i].point).total_cmp(&outside(points[j].point)));

    let mut kept = vec![points[deepest], points[far], points[third]];
    if let Some(i) = fourth {
        kept.push(points[i]);
    }
    *points = kept;
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Quat;

    #[test]
    fn box_resting_on_box_gives_four_points() {
        let a = Body::new_static(Shape::cuboid(Vec3::new(2.0, 0.5, 2.0)));
        let b = Body::new_dynamic(Shape::cuboid(Vec3::splat(0.5)), 1.0).with_position(Vec3::new(0.0, 0.99, 0.0));
        let c = collide(&a, &b, 0.02).expect("touching");
        assert!((c.normal - Vec3::Y).length() < 1e-4);
        assert_eq!(c.points.len(), 4);
        for p in &c.points {
            assert!((p.separation + 0.01).abs() < 1e-4);
        }
    }

    #[test]
    fn separated_boxes_miss() {
        let a = Body::new_static(Shape::cuboid(Vec3::splat(0.5)));
        let b = Body::new_dynamic(Shape::cuboid(Vec3::splat(0.5)), 1.0)
            .with_position(Vec3::new(1.2, 0.3, 0.0))
            .with_rotation(Quat::from_rotation_z(0.3));
        assert!(collide(&a, &b, 0.02).is_none());
    }

    #[test]
    fn crossed_edges() {
        let a = Body::new_static(Shape::cuboid(Vec3::splat(0.5))).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_4));
        let b = Body::new_dynamic(Shape::cuboid(Vec3::splat(0.5)), 1.0)
            .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4))
            .with_position(Vec3::new(0.0, 1.38, 0.0));
        let c = collide(&a, &b, 0.02).expect("edges overlap");
        assert!(c.normal.y > 0.99);
        assert_eq!(c.points.len(), 1);
    }

    #[test]
    fn sphere_on_box_corner() {
        let a = Body::new_static(Shape::cuboid(Vec3::splat(0.5)));
        let b = Body::new_dynamic(Shape::sphere(0.5), 1.0).with_position(Vec3::splat(0.5 + 0.28));
        let c = collide(&a, &b, 0.02).expect("corner hit");
        assert!((c.normal - Vec3::ONE.normalize()).length() < 1e-3);
    }

    #[test]
    fn thin_plate_on_plane_contacts_bottom_face_only() {
        let floor = Body::new_static(Shape::Plane);
        let plate = Body::new_dynamic(Shape::cuboid(Vec3::new(0.5, 0.012, 0.2)), 650.0)
            .with_position(Vec3::new(0.0, 0.012, 0.0))
            .with_bottom_contacts_only();
        let c = collide(&floor, &plate, 0.04).expect("resting on plane");
        assert_eq!(c.points.len(), 4);
        for p in &c.points {
            assert!(p.separation.abs() < 1e-5, "unexpected separation {}", p.separation);
            assert!(p.point.y.abs() < 1e-5, "expected bottom face contact, got y = {}", p.point.y);
        }
    }

    #[test]
    fn a_round_hull_laid_on_a_plane_comes_to_rest() {
        // a limb's shape: a twelve-sided bar 40 cm long and 10 cm across, laid on an edge
        let ring = (0..12).map(|k| k as f32 * std::f32::consts::TAU / 12.0);
        let points: Vec<Vec3> = ring.flat_map(|a| [-0.2, 0.2].map(|x| Vec3::new(x, 0.05 * a.cos(), 0.05 * a.sin()))).collect();
        let mut world = crate::World::new();
        world.add_body(Body::new_static(Shape::Plane));
        let hull = crate::Hull::from_points(&points).unwrap();
        let bar = world.add_body(Body::new_dynamic(Shape::Hull(std::sync::Arc::new(hull)), 1000.0).with_position(Vec3::Y * 0.06));
        for _ in 0..180 {
            world.step(1.0 / 60.0);
        }
        let body = world.body(bar).unwrap();
        assert!(body.is_sleeping(), "still rocking at {} rad/s", body.angular_velocity.length());
        // on a face, not an edge
        assert!((body.position.y - 0.05 * (std::f32::consts::PI / 12.0).cos()).abs() < 0.002, "lies at {}", body.position.y);
    }

    #[test]
    fn a_sleeper_woken_stays_where_it_lay() {
        let mut world = crate::World::new();
        world.add_body(Body::new_static(Shape::Plane));
        let block = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::splat(0.1)), 1000.0).with_position(Vec3::Y * 0.1));
        for _ in 0..120 {
            world.step(1.0 / 60.0);
        }
        assert!(world.body(block).unwrap().is_sleeping());
        let lay = world.body(block).unwrap().position.y;
        world.body_mut(block).unwrap().wake();
        for _ in 0..3 {
            world.step(1.0 / 60.0);
            let body = world.body(block).unwrap();
            assert!(body.linear_velocity.length() < 0.02 && lay - body.position.y < 0.0005, "dropped {} m at {} m/s", lay - body.position.y, body.linear_velocity.length());
        }
    }
}
