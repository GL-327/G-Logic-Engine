//! What furniture looks like over the plain boxes it's made of: turned legs, stuffed cushions, thrown china,
//! handles, taps, knobs and rings. None of it changes what anything weighs or hits.

use crate::context::{Context, ObjectId};
use crate::meshing::{noise, rounded_box, rounded_hull, tube};
use glam::{Vec2, Vec3};
use glengine_physics::Shape;
use glengine_render::{Material, MeshData, Surface};
use std::f32::consts::{PI, TAU};

pub(crate) const CHROME: Material = Material::new(Vec3::new(0.75, 0.76, 0.78), 0.12, 1.0, Surface::Plain);
const BLACK: Material = Material::new(Vec3::new(0.02, 0.02, 0.022), 0.35, 0.0, Surface::Plain);
const IRON: Material = Material::new(Vec3::new(0.05, 0.05, 0.052), 0.7, 0.5, Surface::Plain);
const CHINA: Material = Material::new(Vec3::new(0.91, 0.92, 0.9), 0.15, 0.0, Surface::Plain);
const WHITE: Material = Material::new(Vec3::new(0.84, 0.85, 0.85), 0.3, 0.0, Surface::Plain);

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Adds `more` to how an object's drawn, in its own space.
pub(crate) fn adorn(ctx: &mut Context, id: ObjectId, more: &MeshData) {
    let Some(object) = ctx.objects.get(id) else { return };
    if object.dent.is_some() {
        ctx.shape_panel(id, |p| p, more);
        return;
    }
    let Some(Shape::Hull(hull)) = object.body.and_then(|b| ctx.world.body(b)).map(|b| &b.shape) else { return };
    let mut mesh = rounded_hull(hull, 0.003, object.material);
    mesh.append(more);
    ctx.set_look(id, &mesh);
}

/// Something stuffed: a box blown out round, `square` from 0 (a ball) to 1 (a box), its cover drawn into
/// creases up to `creased` m deep that are different on every one.
pub(crate) fn stuffed(half: Vec3, square: f32, creased: f32, stuff: Material, seed: u32) -> MeshData {
    const ROUND: usize = 40;
    const UP: usize = 22;
    let power = 1.0 - 0.85 * square;
    let bow = |x: f32| x.signum() * x.abs().powf(power);
    let at = |i: f32, j: f32| {
        // closer together towards the top and bottom, where a boxy shape is nearly flat
        let height = j / UP as f32 * 2.0 - 1.0;
        let (round, up) = (i / ROUND as f32 * TAU, height.signum() * (1.0 - (1.0 - height.abs()).powf(1.0 / power.max(0.2))) * PI * 0.5);
        let p = half * v(bow(up.cos()) * bow(round.cos()), bow(up.sin()), bow(up.cos()) * bow(round.sin()));
        let crease = noise(p * 7.0, seed) + 0.6 * (1.0 - noise(p * v(11.0, 6.0, 17.0), seed ^ 5).abs() * 3.0).max(0.0);
        p + (p / half).normalize_or(Vec3::Y) * creased * crease
    };
    let mut mesh = MeshData::default();
    for j in 0..=UP {
        for i in 0..=ROUND {
            let (fi, fj) = (i as f32, j as f32);
            let (across, along) = (at(fi + 0.3, fj) - at(fi - 0.3, fj), at(fi, (fj + 0.3).min(UP as f32)) - at(fi, (fj - 0.3).max(0.0)));
            // at the very top and bottom there's no telling which way is round
            let normal = if j == 0 || j == UP { Vec3::Y * if j == 0 { -1.0 } else { 1.0 } } else { along.cross(across).normalize_or(Vec3::Y) };
            mesh.add_vertex(at(fi, fj), normal, stuff);
        }
    }
    let wide = ROUND as u32 + 1;
    for j in 0..UP as u32 {
        for i in 0..ROUND as u32 {
            let a = j * wide + i;
            mesh.indices.extend([a, a + wide, a + 1, a + 1, a + wide, a + wide + 1]);
        }
    }
    mesh
}

/// Something thrown on a wheel: an outline of (radius, height) turned round Y, squashed by `oval` in x and z.
fn thrown(outline: &[Vec2], oval: Vec2, stuff: Material) -> MeshData {
    const ROUND: usize = 32;
    let mut mesh = MeshData::default();
    for (k, p) in outline.iter().enumerate() {
        let way = outline[(k + 1).min(outline.len() - 1)] - outline[k.max(1) - 1];
        for i in 0..=ROUND {
            let (s, c) = (i as f32 / ROUND as f32 * TAU).sin_cos();
            let normal = v(way.y * c / oval.x, -way.x, way.y * s / oval.y).normalize_or(Vec3::Y);
            mesh.add_vertex(v(p.x * c * oval.x, p.y, p.x * s * oval.y), normal, stuff);
        }
    }
    let wide = ROUND as u32 + 1;
    for k in 0..outline.len() as u32 - 1 {
        for i in 0..ROUND as u32 {
            let a = k * wide + i;
            mesh.indices.extend([a, a + wide, a + 1, a + 1, a + wide, a + wide + 1]);
        }
    }
    mesh
}

/// A bar handle from one point to another, standing off what it's on along `out`.
pub(crate) fn handle(from: Vec3, to: Vec3, out: Vec3) -> MeshData {
    let along = (to - from).normalize();
    let mut mesh = tube(from + out * 0.03 - along * 0.015, to + out * 0.03 + along * 0.015, 0.006, 0.006, 10, CHROME);
    for p in [from, to] {
        mesh.append(&tube(p, p + out * 0.03, 0.005, 0.005, 8, CHROME));
    }
    mesh
}

pub(crate) fn knob(at: Vec3, out: Vec3, radius: f32, stuff: Material) -> MeshData {
    let mut mesh = tube(at, at + out * radius, radius * 0.45, radius * 0.5, 12, stuff);
    mesh.append(&tube(at + out * radius, at + out * radius * 1.5, radius * 0.8, radius, 16, stuff));
    mesh.append(&tube(at + out * radius * 1.5, at + out * radius * 2.0, radius, radius * 0.6, 16, stuff));
    mesh
}

/// A tap standing at `at` with its spout coming `out` from it.
fn tap(at: Vec3, out: Vec3, tall: f32, reach: f32) -> MeshData {
    let bend = |k: usize| {
        let a = k as f32 / 6.0 * PI * 0.5;
        at + Vec3::Y * (tall - 0.04 + 0.04 * a.sin()) + out * 0.04 * (1.0 - a.cos())
    };
    let mut mesh = tube(at, bend(0), 0.014, 0.011, 14, CHROME);
    for k in 0..6 {
        mesh.append(&tube(bend(k), bend(k + 1), 0.011, 0.0105, 14, CHROME));
    }
    let end = at + Vec3::Y * tall + out * reach;
    mesh.append(&tube(bend(6), end, 0.0105, 0.009, 14, CHROME));
    mesh.append(&tube(end, end - Vec3::Y * 0.022, 0.0095, 0.009, 12, CHROME));
    let side = out.cross(Vec3::Y);
    mesh.append(&tube(at + Vec3::Y * 0.035, at + Vec3::Y * 0.035 + side * 0.035, 0.007, 0.007, 10, CHROME));
    mesh.append(&tube(at + Vec3::Y * 0.035 + side * 0.03, at + Vec3::Y * 0.06 + side * 0.06, 0.006, 0.004, 10, CHROME));
    mesh
}

/// A leg turned down towards the floor.
pub(crate) fn leg(half: Vec3, wood: Material) -> MeshData {
    let mut mesh = rounded_box(v(-half.x, half.y - 0.1, -half.z), half, 0.004, wood);
    mesh.append(&tube(v(0.0, half.y - 0.1, 0.0), v(0.0, half.y - 0.14, 0.0), half.x * 0.95, half.x * 0.75, 16, wood));
    mesh.append(&tube(v(0.0, half.y - 0.14, 0.0), v(0.0, half.y - 0.16, 0.0), half.x * 0.98, half.x * 0.98, 16, wood));
    mesh.append(&tube(v(0.0, half.y - 0.16, 0.0), v(0.0, -half.y, 0.0), half.x * 0.85, half.x * 0.5, 16, wood));
    mesh
}

pub(crate) fn toilet(ctx: &mut Context, pan: ObjectId, cistern: ObjectId) {
    let p = Vec2::new;
    let outline = [p(0.0, -0.22), p(0.125, -0.22), p(0.12, -0.16), p(0.1, -0.08), p(0.13, 0.05), p(0.185, 0.14), p(0.2, 0.175), p(0.198, 0.187), p(0.185, 0.192), p(0.15, 0.188), p(0.145, 0.16), p(0.11, 0.06), p(0.05, 0.0), p(0.0, -0.01)];
    let mut mesh = thrown(&outline, Vec2::new(0.95, 1.22), CHINA);
    // the seat, and the lid up against the cistern
    let seat = [p(0.15, 0.194), p(0.152, 0.21), p(0.195, 0.212), p(0.203, 0.2), p(0.2, 0.193)];
    mesh.append(&thrown(&seat, Vec2::new(0.95, 1.22), WHITE));
    mesh.append(&rounded_box(v(-0.17, 0.2, -0.275), v(0.17, 0.56, -0.255), 0.009, WHITE));
    mesh.append(&rounded_box(v(-0.1, -0.22, -0.33), v(0.1, 0.17, -0.14), 0.04, CHINA));
    ctx.set_look(pan, &mesh);
    let mut tank = rounded_box(v(-0.19, -0.22, -0.12), v(0.19, 0.175, 0.12), 0.03, CHINA);
    tank.append(&rounded_box(v(-0.198, 0.18, -0.126), v(0.198, 0.22, 0.126), 0.014, CHINA));
    tank.append(&tube(v(0.0, 0.215, 0.0), v(0.0, 0.228, 0.0), 0.024, 0.022, 18, CHROME));
    ctx.set_look(cistern, &tank);
}

pub(crate) fn basin(ctx: &mut Context, bowl: ObjectId, pedestal: ObjectId) {
    let p = Vec2::new;
    let outline = [p(0.0, -0.09), p(0.1, -0.09), p(0.2, -0.03), p(0.25, 0.05), p(0.26, 0.082), p(0.255, 0.09), p(0.225, 0.088), p(0.205, 0.05), p(0.15, -0.015), p(0.06, -0.05), p(0.018, -0.052)];
    let mut mesh = thrown(&outline, Vec2::new(1.05, 0.84), CHINA);
    mesh.append(&tube(v(0.0, -0.051, 0.0), v(0.0, -0.046, 0.0), 0.02, 0.019, 16, CHROME));
    mesh.append(&rounded_box(v(-0.2, 0.0, -0.22), v(0.2, 0.088, -0.15), 0.02, CHINA));
    mesh.append(&tap(v(0.0, 0.085, -0.185), Vec3::Z, 0.1, 0.11));
    ctx.set_look(bowl, &mesh);
    let outline = [p(0.0, -0.33), p(0.11, -0.33), p(0.105, -0.28), p(0.08, -0.2), p(0.07, 0.1), p(0.09, 0.3), p(0.1, 0.34)];
    ctx.set_look(pedestal, &thrown(&outline, Vec2::ONE, CHINA));
}

/// A worktop with a bowl let into it, a drainer beside and a tap behind.
pub(crate) fn sink(ctx: &mut Context, top: ObjectId, bowl: ObjectId) {
    let (w, h, d) = (0.32, 0.035, 0.3);
    let steel = Material::new(Vec3::new(0.62, 0.63, 0.64), 0.25, 1.0, Surface::Plain);
    let mut mesh = MeshData::default();
    for (low, high) in [(v(-w, -h, -d), v(w, h, -0.17)), (v(-w, -h, 0.17), v(w, h, d)), (v(-w, -h, -0.17), v(-0.2, h, 0.17)), (v(0.2, -h, -0.17), v(w, h, 0.17))] {
        mesh.append(&rounded_box(low, high, 0.006, steel));
    }
    mesh.append(&tap(v(0.0, h, -0.22), Vec3::Z, 0.2, 0.17));
    ctx.set_look(top, &mesh);
    let mut mesh = rounded_box(v(-0.2, -0.05, -0.17), v(0.2, -0.04, 0.17), 0.004, steel);
    for (low, high) in [(v(-0.205, -0.05, -0.172), v(-0.196, 0.05, 0.172)), (v(0.196, -0.05, -0.172), v(0.205, 0.05, 0.172)), (v(-0.2, -0.05, -0.174), v(0.2, 0.05, -0.166)), (v(-0.2, -0.05, 0.166), v(0.2, 0.05, 0.174))] {
        mesh.append(&rounded_box(low, high, 0.003, steel));
    }
    mesh.append(&tube(v(0.0, -0.04, 0.0), v(0.0, -0.037, 0.0), 0.035, 0.034, 20, CHROME));
    ctx.set_look(bowl, &mesh);
}

/// A cooker's panel of knobs and oven door handle, and its hob rings.
pub(crate) fn oven(ctx: &mut Context, front: ObjectId, door: ObjectId, rings: &[ObjectId]) {
    // on the back plate's own space, the front of the cooker is half a meter ahead
    let mut panel = rounded_box(v(-0.29, 0.29, 0.53), v(0.29, 0.42, 0.55), 0.004, BLACK);
    for k in 0..6 {
        panel.append(&knob(v(-0.22 + k as f32 * 0.088, 0.35, 0.55), Vec3::Z, 0.017, CHROME));
    }
    panel.append(&rounded_box(v(-0.29, -0.42, 0.53), v(0.29, -0.385, 0.548), 0.004, BLACK));
    adorn(ctx, front, &panel);
    let mut look = rounded_box(v(-0.275, -0.19, -0.012), v(0.275, 0.19, 0.012), 0.004, BLACK);
    look.append(&handle(v(-0.2, 0.15, 0.012), v(0.2, 0.15, 0.012), Vec3::Z));
    ctx.set_look(door, &look);
    for &ring in rings {
        let mut mesh = tube(v(0.0, -0.018, 0.0), v(0.0, -0.006, 0.0), 0.04, 0.034, 20, IRON);
        for k in 0..4 {
            let (s, c) = (k as f32 * PI * 0.5).sin_cos();
            let out = v(c, 0.0, s);
            mesh.append(&tube(out * 0.02 + Vec3::Y * 0.012, out * 0.085 + Vec3::Y * 0.012, 0.005, 0.005, 6, IRON));
            mesh.append(&tube(out * 0.085 + Vec3::Y * 0.014, out * 0.085 - Vec3::Y * 0.018, 0.005, 0.005, 6, IRON));
        }
        ctx.set_look(ring, &mesh);
    }
}

pub(crate) fn fridge_door(ctx: &mut Context, door: ObjectId) {
    let mut look = rounded_box(v(-0.3, -0.88, -0.01), v(0.3, 0.26, 0.02), 0.012, WHITE);
    look.append(&rounded_box(v(-0.3, 0.27, -0.01), v(0.3, 0.89, 0.02), 0.012, WHITE));
    look.append(&handle(v(0.25, -0.2, 0.02), v(0.25, 0.2, 0.02), Vec3::Z));
    look.append(&handle(v(0.25, 0.33, 0.02), v(0.25, 0.6, 0.02), Vec3::Z));
    ctx.set_look(door, &look);
}

/// A washing machine's front, with its drawer and dial, and the round door in it.
pub(crate) fn washer(ctx: &mut Context, fascia: ObjectId, door: ObjectId) {
    let mut look = rounded_box(v(-0.298, -0.66, -0.012), v(0.298, 0.185, 0.004), 0.008, WHITE);
    look.append(&rounded_box(v(-0.28, 0.06, 0.003), v(-0.1, 0.165, 0.01), 0.004, WHITE));
    look.append(&knob(v(0.05, 0.112, 0.004), Vec3::Z, 0.028, CHROME));
    look.append(&rounded_box(v(0.13, 0.085, 0.003), v(0.26, 0.14, 0.007), 0.002, BLACK));
    ctx.set_look(fascia, &look);
    let mut look = tube(v(0.0, 0.0, -0.005), v(0.0, 0.0, 0.015), 0.185, 0.175, 36, CHROME);
    look.append(&tube(v(0.0, 0.0, 0.015), v(0.0, 0.0, 0.03), 0.145, 0.12, 36, BLACK));
    look.append(&rounded_box(v(0.15, -0.03, 0.012), v(0.18, 0.03, 0.03), 0.006, CHROME));
    ctx.set_look(door, &look);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surfaces_face_outwards() {
        let cushion = stuffed(Vec3::new(0.3, 0.1, 0.25), 0.6, 0.004, WHITE, 3);
        let p = Vec2::new;
        let pot = thrown(&[p(0.1, -0.2), p(0.14, 0.0), p(0.1, 0.2)], Vec2::ONE, CHINA);
        for mesh in [cushion, pot] {
            let outward = mesh.indices.chunks(3).filter(|t| {
                let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(mesh.vertices[t[k] as usize].position));
                (b - a).cross(c - a).dot(a + b + c) >= -1e-7
            });
            assert!(outward.count() * 100 > mesh.indices.len() / 3 * 95, "it's inside out");
            let lit = mesh.vertices.iter().filter(|v| Vec3::from(v.normal).dot(Vec3::from(v.position)) > -1e-4).count();
            assert!(lit * 100 > mesh.vertices.len() * 90, "it's lit from inside");
        }
    }
}
