use crate::body::{Body, BodyHandle, Shape};
use crate::world::World;
use glam::Vec3;

#[derive(Clone, Copy, Debug)]
pub struct RayHit {
    pub body: BodyHandle,
    pub point: Vec3,
    pub normal: Vec3,
    pub distance: f32,
}

impl World {
    /// Closest hit along a normalized `dir`. Rays starting inside a shape ignore that shape.
    pub fn raycast(&self, origin: Vec3, dir: Vec3, max_distance: f32) -> Option<RayHit> {
        self.raycast_filtered(origin, dir, max_distance, |_, _| true)
    }

    pub fn raycast_filtered(
        &self,
        origin: Vec3,
        dir: Vec3,
        max_distance: f32,
        filter: impl Fn(BodyHandle, &Body) -> bool,
    ) -> Option<RayHit> {
        // from inside of what it was measured to, a ray's worked out as less than nothing long
        if max_distance.is_nan() || max_distance <= 0.0 {
            return None;
        }
        let mut best: Option<RayHit> = None;
        let check = |best: &mut Option<RayHit>, handle: BodyHandle, limit: f32| -> Option<f32> {
            let body = self.bodies.get(handle)?;
            if !filter(handle, body) {
                return None;
            }
            let (distance, normal) = ray_shape(body, origin, dir, limit)?;
            *best = Some(RayHit { body: handle, point: origin + dir * distance, normal, distance });
            Some(distance)
        };
        self.bvh.ray(origin, dir, max_distance, |h, l| check(&mut best, h, l));
        let limit = best.map_or(max_distance, |h| h.distance);
        self.active_bvh.ray(origin, dir, limit, |h, l| check(&mut best, h, l));
        best
    }
}

impl World {
    /// How far a straight line going `dir` from `point` on a hull's or sphere's surface stays inside it.
    pub fn thickness(&self, handle: BodyHandle, point: Vec3, dir: Vec3) -> Option<f32> {
        let body = self.body(handle)?;
        match &body.shape {
            Shape::Sphere { radius } => {
                let m = point - body.position;
                let b = m.dot(dir);
                Some((-b + (b * b - m.length_squared() + radius * radius).max(0.0).sqrt()).max(0.0))
            }
            Shape::Plane => None,
            Shape::Hull(hull) => {
                let (o, d) = (body.to_local(point), body.rotation.inverse() * dir);
                let out = hull.faces.iter().filter(|f| f.normal.dot(d) > 1e-6).map(|f| (f.offset - f.normal.dot(o)) / f.normal.dot(d));
                Some(out.fold(f32::MAX, f32::min).max(0.0))
            }
        }
    }

    /// Which way a body's surface faces nearest `point`, if it's a hull.
    pub fn normal_at(&self, handle: BodyHandle, point: Vec3) -> Option<Vec3> {
        let body = self.body(handle)?;
        let Shape::Hull(hull) = &body.shape else { return None };
        let local = body.to_local(point);
        let nearest = hull.faces.iter().max_by(|a, b| (a.normal.dot(local) - a.offset).total_cmp(&(b.normal.dot(local) - b.offset)))?;
        Some(body.rotation * nearest.normal)
    }
}

fn ray_shape(body: &Body, origin: Vec3, dir: Vec3, limit: f32) -> Option<(f32, Vec3)> {
    match &body.shape {
        Shape::Sphere { radius } => {
            let m = origin - body.position;
            let b = m.dot(dir);
            let c = m.length_squared() - radius * radius;
            if c < 0.0 {
                return None;
            }
            let disc = b * b - c;
            if disc < 0.0 || b > 0.0 {
                return None;
            }
            let t = -b - disc.sqrt();
            (t <= limit).then(|| (t, (m + dir * t) / *radius))
        }
        Shape::Plane => {
            let (n, d) = body.plane();
            let denom = n.dot(dir);
            let dist = n.dot(origin) - d;
            if denom >= 0.0 || dist < 0.0 {
                return None;
            }
            let t = -dist / denom;
            (t <= limit).then_some((t, n))
        }
        Shape::Hull(hull) => {
            // A ray passing further from the body's origin than its farthest point can't touch it, which is quicker to
            // see than going round its faces. Bodies made since the trees were built have no box in them, so every ray
            // is tried on each of them, and a blow leaves a few hundred. A millimeter over for rounding.
            let to = body.position - origin;
            let nearest = to - dir * to.dot(dir).clamp(0.0, limit);
            if nearest.length_squared() > (body.reach() + 1e-3).powi(2) {
                return None;
            }
            let o = body.to_local(origin);
            let d = body.rotation.inverse() * dir;
            let (mut enter, mut exit) = (0.0_f32, limit);
            let mut normal = None;
            for face in &hull.faces {
                let denom = face.normal.dot(d);
                let dist = face.offset - face.normal.dot(o);
                if denom.abs() < 1e-9 {
                    if dist < 0.0 {
                        return None;
                    }
                    continue;
                }
                let t = dist / denom;
                if denom < 0.0 {
                    if t > enter {
                        enter = t;
                        normal = Some(face.normal);
                    }
                } else {
                    exit = exit.min(t);
                }
                if enter > exit {
                    return None;
                }
            }
            normal.map(|n| (enter, body.rotation * n))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hits_box_face() {
        let mut world = World::new();
        let b = world.add_body(Body::new_static(Shape::cuboid(glam::Vec3::splat(1.0))).with_position(Vec3::new(5.0, 0.0, 0.0)));
        let hit = world.raycast(Vec3::ZERO, Vec3::X, 100.0).unwrap();
        assert_eq!(hit.body, b);
        assert!((hit.distance - 4.0).abs() < 1e-4);
        assert!((hit.normal + Vec3::X).length() < 1e-4);
    }
}
