//! A shopping trolley: a wire basket on four castors with a blue handle, about 1.0 by 0.56 by 1.02 m and 21 kg.

use glengine::glam::{Quat, Vec3};
use glengine::physics::{Body, BodyHandle, Hull, Shape};
use glengine::render::{Material, MeshData, Surface};
use glengine::{Context, ObjectId};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

/// How far in front of whoever pushes it its middle is, m.
pub const AHEAD: f32 = 0.86;
/// How many ways one can look, from empty to full.
pub const FILLS: usize = 4;

pub struct Trolley {
    pub object: ObjectId,
    body: BodyHandle,
    pub full: usize,
}

pub fn mesh(full: usize) -> MeshData {
    let wire = Material::new(Vec3::new(0.72, 0.74, 0.76), 0.28, 1.0, Surface::Metal);
    let rubber = Material::new(Vec3::splat(0.04), 0.8, 0.0, Surface::Plain);
    let blue = Material::new(Vec3::new(0.0, 0.12, 0.42), 0.35, 0.0, Surface::Plain);
    let mut m = MeshData::default();
    let mut rod = |a: Vec3, b: Vec3, thick: f32, material: Material| m.append(&glengine::tube(a, b, thick, thick, 4, material));
    // the basket, narrower and shallower to the front: across -1 to 1, up and along 0 to 1
    let at = |across: f32, up: f32, along: f32| {
        let wide = 0.28 - 0.05 * along - 0.03 * (1.0 - up);
        Vec3::new(across * wide, 0.42 + 0.12 * along + (0.52 - 0.12 * along) * up, -0.42 + 0.94 * along)
    };
    for up in [0.0, 0.33, 0.66, 1.0] {
        let thick = if up == 1.0 { 0.006 } else { 0.003 };
        for side in [-1.0, 1.0] {
            rod(at(side, up, 0.0), at(side, up, 1.0), thick, wire);
        }
        for along in [0.0, 1.0] {
            rod(at(-1.0, up, along), at(1.0, up, along), thick, wire);
        }
    }
    for k in 0..=10 {
        let along = k as f32 / 10.0;
        for side in [-1.0, 1.0] {
            rod(at(side, 0.0, along), at(side, 1.0, along), 0.0025, wire);
        }
        rod(at(-1.0, 0.0, along), at(1.0, 0.0, along), 0.0025, wire);
    }
    for k in 1..6 {
        let across = -1.0 + k as f32 / 3.0;
        for along in [0.0, 1.0] {
            rod(at(across, 0.0, along), at(across, 1.0, along), 0.0025, wire);
        }
        rod(at(across, 0.0, 0.0), at(across, 0.0, 1.0), 0.0025, wire);
    }
    // the frame down to the castors, and the handle
    for side in [-1.0, 1.0] {
        rod(Vec3::new(side * 0.26, 0.98, -0.5), Vec3::new(side * 0.25, 0.13, -0.34), 0.011, wire);
        rod(Vec3::new(side * 0.25, 0.14, -0.36), Vec3::new(side * 0.2, 0.2, 0.42), 0.011, wire);
        rod(Vec3::new(side * 0.24, 0.42, -0.4), Vec3::new(side * 0.2, 0.2, 0.42), 0.009, wire);
        for (x, z) in [(0.25, -0.34), (0.2, 0.4)] {
            m_wheel(&mut rod, Vec3::new(side * x, 0.062, z), rubber);
        }
    }
    rod(Vec3::new(-0.27, 1.0, -0.5), Vec3::new(0.27, 1.0, -0.5), 0.015, blue);
    // what's in it: a layer of packets for each step from empty
    const COLORS: [Vec3; 7] = [
        Vec3::new(0.58, 0.02, 0.02),
        Vec3::new(0.86, 0.54, 0.03),
        Vec3::new(0.03, 0.2, 0.05),
        Vec3::new(0.01, 0.08, 0.35),
        Vec3::new(0.8, 0.77, 0.68),
        Vec3::new(0.68, 0.18, 0.02),
        Vec3::new(0.24, 0.48, 0.04),
    ];
    for k in 0..full * 7 {
        let some = |n: usize| ((k * 37 + n * 53) % 29) as f32 / 29.0;
        let half = Vec3::new(0.035 + 0.05 * some(1), 0.05 + 0.07 * some(2), 0.03 + 0.06 * some(3));
        let middle = Vec3::new((some(4) - 0.5) * 0.34, 0.5 + half.y + 0.13 * (k / 7) as f32, -0.32 + 0.7 * some(5));
        m.append(&glengine::rounded_box(middle - half, middle + half, 0.006, Material::new(COLORS[(k * 5 + 3) % COLORS.len()], 0.4, 0.0, Surface::Plain)));
    }
    m
}

fn m_wheel(rod: &mut impl FnMut(Vec3, Vec3, f32, Material), at: Vec3, rubber: Material) {
    rod(at - Vec3::X * 0.012, at + Vec3::X * 0.012, 0.06, rubber);
}

fn shape() -> Shape {
    let corners = [(0.24, 0.0, -0.38), (0.2, 0.0, 0.44), (0.28, 1.0, -0.5), (0.25, 0.94, 0.54)];
    let points: Vec<Vec3> = corners.iter().flat_map(|&(x, y, z)| [Vec3::new(x, y, z), Vec3::new(-x, y, z)]).collect();
    Shape::Hull(Arc::new(Hull::from_points(&points).expect("a tapered box is a solid")))
}

impl Trolley {
    /// One being pushed, which goes where it's told: on the floor at `at`, facing `yaw`.
    pub fn new(ctx: &mut Context, at: Vec3, yaw: f32, full: usize) -> Trolley {
        Self::put(ctx, Body::new_kinematic(shape()).with_position(at).with_rotation(Quat::from_rotation_y(yaw)), full)
    }

    fn put(ctx: &mut Context, body: Body, full: usize) -> Trolley {
        let look = ctx.renderer.create_shared_mesh(0x7201_1E70 + full as u64, || mesh(full));
        let object = ctx.spawn_with_mesh_id(body, look, Material::STEEL);
        ctx.call(object, "the trolley");
        let body = ctx.objects.get(object).unwrap().body.unwrap();
        Trolley { object, body, full }
    }

    /// Wheels it to be at `at` facing `yaw` by the end of a step of `dt`.
    pub fn wheel(&self, ctx: &mut Context, at: Vec3, yaw: f32, dt: f32) {
        let Some(body) = ctx.world.body_mut(self.body) else { return };
        let ahead = body.rotation * Vec3::Z;
        let off = (yaw - ahead.x.atan2(ahead.z) + PI).rem_euclid(TAU) - PI;
        body.linear_velocity = ((at - body.position) / dt.max(1e-3)).clamp_length_max(6.0);
        body.angular_velocity = Vec3::Y * (off / dt.max(1e-3)).clamp(-6.0, 6.0);
    }

    /// Stops it where it is.
    pub fn stand(&self, ctx: &mut Context) {
        if let Some(body) = ctx.world.body_mut(self.body) {
            (body.linear_velocity, body.angular_velocity) = (Vec3::ZERO, Vec3::ZERO);
        }
    }

    /// The same one with more in it.
    pub fn filled(self, ctx: &mut Context, full: usize) -> Trolley {
        let Some((at, turn)) = ctx.world.body(self.body).filter(|_| full != self.full).map(|b| (b.position, b.rotation)) else { return self };
        ctx.despawn(self.object);
        Self::put(ctx, Body::new_kinematic(shape()).with_position(at).with_rotation(turn), full)
    }

    /// Lets go of it: it rolls on by itself, and can be shoved, thrown and shot at. Returns what it is now.
    pub fn let_go(self, ctx: &mut Context) -> ObjectId {
        let Some((at, turn, velocity)) = ctx.world.body(self.body).map(|b| (b.position, b.rotation, b.linear_velocity)) else { return self.object };
        ctx.despawn(self.object);
        // the hull's much bigger than the wire of it, so it's as light as brings that to what one weighs; on castors it takes a
        // few hundredths of its weight to keep it rolling (an estimate)
        let light = Body::new_dynamic(shape(), 100.0).mass() / 100.0;
        let body = Body::new_dynamic(shape(), (21.0 + 5.0 * self.full as f32) / light);
        let body = body.with_position(at + Vec3::Y * 0.01).with_rotation(turn).with_velocity(velocity.clamp_length_max(1.6)).with_friction(0.06);
        Self::put(ctx, body, self.full).object
    }
}
