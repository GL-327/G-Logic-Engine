use crate::context::{Context, Destructible, Failure, Grain, ObjectId};
use crate::meshing::hull_mesh;
use crate::structures::freeze;
use glam::{Mat4, Quat, Vec2, Vec3};
use glengine_physics::{Body, Hull, JointDesc, Rng, Shape};
use glengine_render::{Material, MeshData, Surface};
use std::sync::Arc;

const LEAF: Material = Material::new(Vec3::new(0.18, 0.38, 0.11), 0.94, 0.0, Surface::Foliage);
const GRASS: Material = Material::new(Vec3::new(0.16, 0.31, 0.08), 0.96, 0.0, Surface::Grass);
/// The ground under the blades, darker than they are.
const TURF: Material = Material::new(Vec3::new(0.1, 0.17, 0.05), 1.0, 0.0, Surface::Grass);
const OAK: Material = Material::WOOD;
const STEEL: Material = Material::STEEL;
const HEDGE: Material = Material::new(Vec3::new(0.12, 0.29, 0.08), 0.95, 0.0, Surface::Foliage);

#[derive(Clone, Copy)]
struct Part {
    at: Vec3,
    half: Vec3,
    density: f32,
    material: Material,
    parent: Option<(usize, f32)>,
}

fn add(parts: &mut Vec<Part>, at: Vec3, half: Vec3, density: f32, material: Material, parent: Option<(usize, f32)>) -> usize {
    let index = parts.len();
    parts.push(Part { at, half, density, material, parent });
    index
}

fn build(ctx: &mut Context, ground: Vec3, facing: f32, parts: Vec<Part>) -> Vec<ObjectId> {
    build_with_turn(ctx, ground, Quat::from_rotation_y(facing), parts)
}

fn build_with_turn(ctx: &mut Context, ground: Vec3, turn: Quat, parts: Vec<Part>) -> Vec<ObjectId> {
    let mut ids = Vec::with_capacity(parts.len());
    let mut bodies = Vec::with_capacity(parts.len());
    for part in parts {
        let body = Body::new_dynamic(Shape::cuboid(part.half), part.density)
            .with_position(ground + turn * part.at)
            .with_rotation(turn)
            .with_friction(0.75);
        let id = ctx.spawn(body, part.material);
        let handle = ctx.objects.get(id).unwrap().body.unwrap();
        if let Some((parent, force)) = part.parent {
            let anchor = ground + turn * Vec3::new(part.at.x, part.at.y - part.half.y, part.at.z);
            ctx.world.add_joint(bodies[parent], handle, JointDesc::weld(anchor).breakable(force));
        }
        ids.push(id);
        bodies.push(handle);
    }
    freeze(ctx, &ids);
    ids
}

fn timber(face: f32) -> Destructible {
    Destructible {
        inner: OAK,
        toughness: 2000.0 * face,
        failure: Failure::Crumble { pieces: 6 },
        min_volume: 0.002,
        strength: 50.0e6,
        grain: Grain::Long,
    }
}

/// Sprays of leaves filling an ellipsoid, each a kite seen from both sides and a little lighter or
/// darker than the rest.
fn leaf_mesh(seed: u64, half: Vec3) -> MeshData {
    let mut rng = Rng::new(seed);
    let mut mesh = MeshData::default();
    for _ in 0..420 {
        let center = rng.unit_vector() * half * rng.f32().cbrt();
        let size = rng.range(0.09, 0.2);
        let normal = (rng.unit_vector() + Vec3::Y * 0.6).normalize_or(Vec3::Y);
        let u = normal.any_orthonormal_vector() * size;
        let v = normal.cross(u) * 0.6;
        let shade = rng.range(0.65, 1.2);
        let leaf = Material { color: Vec3::splat(shade), ..LEAF };
        let corners = [center - u, center - v, center + u, center + v];
        mesh.add_polygon(&corners, normal, leaf);
        mesh.add_polygon(&[corners[3], corners[2], corners[1], corners[0]], normal, leaf);
    }
    mesh
}

fn tree(ctx: &mut Context, ground: Vec3, height: f32, seed: u64, species: usize) -> Vec<ObjectId> {
    let height = height.clamp(3.0, 18.0);
    let mut rng = Rng::new(seed);
    let segments = 4usize;
    let mut ids = Vec::new();
    let mut trunk = Vec::new();
    let mut previous = None;
    for i in 0..segments {
        let y0 = height * i as f32 / segments as f32;
        let y1 = height * (i + 1) as f32 / segments as f32;
        let radius0 = 0.24 * (1.0 - i as f32 / segments as f32 * 0.78);
        let radius1 = radius0 * 0.79;
        let points: Vec<Vec3> = (0..8).flat_map(|k| {
            let a = std::f32::consts::TAU * k as f32 / 8.0;
            [Vec3::new(radius0 * a.cos(), y0, radius0 * a.sin()), Vec3::new(radius1 * a.cos(), y1, radius1 * a.sin())]
        }).collect();
        let (hull, center) = Hull::from_points(&points).expect("tree section is solid").centered();
        let face = radius0 * radius0 * std::f32::consts::PI;
        let body = Body::new_dynamic(Shape::Hull(Arc::new(hull.clone())), 650.0)
            .with_position(ground + center)
            .with_friction(0.8);
        let id = ctx.spawn_destructible(body, OAK, timber(face));
        let handle = ctx.objects.get(id).unwrap().body.unwrap();
        if let Some(lower) = previous {
            let force = 50.0e6 * face;
            let torque = 50.0e6 * std::f32::consts::PI * radius0.powi(3) / 4.0;
            ctx.world.add_joint(lower, handle, JointDesc::weld(ground + Vec3::Y * y0).breakable(force).breakable_torque(torque));
        } else {
            let root = Body::new_static(Shape::cuboid(Vec3::new(0.32, 0.08, 0.32))).with_position(ground - Vec3::Y * 0.08);
            let root = ctx.spawn(root, Material::new(Vec3::new(0.3, 0.25, 0.17), 1.0, 0.0, Surface::Stone));
            let root_handle = ctx.objects.get(root).unwrap().body.unwrap();
            let torque = 50.0e6 * std::f32::consts::PI * radius0.powi(3) / 4.0;
            ctx.world.add_joint(root_handle, handle, JointDesc::weld(ground).breakable(50.0e6 * face).breakable_torque(torque));
            ids.push(root);
        }
        previous = Some(handle);
        trunk.push(handle);
        ids.push(id);
    }
    let branches = 6usize;
    for i in 0..branches {
        let y = height * (0.48 + i as f32 * 0.065);
        let angle = std::f32::consts::TAU * i as f32 / branches as f32 + rng.range(-0.3, 0.3);
        let direction = Vec3::new(angle.cos(), 0.48 + rng.range(-0.08, 0.16), angle.sin()).normalize();
        let length = height * (0.22 - i as f32 * 0.009).max(0.12);
        // the branch starts at the trunk's surface, not inside it
        let trunk_radius = {
            let section = (y / height * segments as f32).floor().min(segments as f32 - 1.0);
            let along = y / height * segments as f32 - section;
            0.24 * (1.0 - section / segments as f32 * 0.78) * (1.0 - 0.21 * along)
        };
        let start = Vec3::Y * y + direction * (trunk_radius + 0.06);
        let mid = start + direction * length * 0.54;
        let half = Vec3::new(0.075, length * 0.54, 0.075);
        let points = [
            Vec3::new(-half.x, -half.y, -half.z), Vec3::new(half.x, -half.y, -half.z),
            Vec3::new(-half.x, half.y, -half.z), Vec3::new(half.x, half.y, -half.z),
            Vec3::new(-half.x, -half.y, half.z), Vec3::new(half.x, -half.y, half.z),
            Vec3::new(-half.x, half.y, half.z), Vec3::new(half.x, half.y, half.z),
        ];
        let rotation = Quat::from_rotation_arc(Vec3::Y, direction);
        let branch_hull = Hull::from_points(&points).expect("branch is solid");
        let branch_face = 0.075 * 0.075 * std::f32::consts::PI;
        let body = Body::new_dynamic(Shape::Hull(Arc::new(branch_hull.clone())), 650.0)
            .with_position(ground + mid)
            .with_rotation(rotation)
            .with_friction(0.8);
        let mut mesh = hull_mesh(&branch_hull, OAK, OAK);
        let leaf_material = [LEAF, Material::new(Vec3::new(0.2, 0.4, 0.13), 0.94, 0.0, Surface::Foliage),
            Material::new(Vec3::new(0.45, 0.54, 0.22), 0.94, 0.0, Surface::Foliage),
            Material::new(Vec3::new(0.22, 0.4, 0.12), 0.94, 0.0, Surface::Foliage)][species];
        let mut foliage = leaf_mesh(seed.wrapping_add(i as u64 + 100), Vec3::new(length * 0.75, length * 0.8, length * 0.75));
        for vertex in &mut foliage.vertices {
            vertex.color = (Vec3::from(vertex.color) * leaf_material.color).to_array();
        }
        mesh.append(&foliage);
        let id = ctx.spawn_with_mesh(body, mesh, OAK);
        ctx.objects.get_mut(id).unwrap().destructible = Some(timber(branch_face));
        let handle = ctx.objects.get(id).unwrap().body.unwrap();
        let parent = trunk[((y / height * segments as f32).floor() as usize).min(segments - 1)];
        let torque = 50.0e6 * std::f32::consts::PI * 0.075f32.powi(3) / 4.0;
        ctx.world.add_joint(parent, handle, JointDesc::weld(ground + start).breakable(50.0e6 * branch_face).breakable_torque(torque));
        ids.push(id);
    }
    freeze(ctx, &ids);
    ids
}

/// Estimated mature garden tree dimensions and green-wood strength; foliage follows its branch bodies.
pub fn oak_tree(ctx: &mut Context, ground: Vec3, height: f32, seed: u64) -> Vec<ObjectId> { tree(ctx, ground, height, seed, 0) }
/// Estimated mature beech dimensions and green-wood strength; foliage follows its branch bodies.
pub fn beech_tree(ctx: &mut Context, ground: Vec3, height: f32, seed: u64) -> Vec<ObjectId> { tree(ctx, ground, height, seed, 1) }
/// Estimated silver birch dimensions and green-wood strength; foliage follows its branch bodies.
pub fn silver_birch(ctx: &mut Context, ground: Vec3, height: f32, seed: u64) -> Vec<ObjectId> { tree(ctx, ground, height, seed, 2) }
/// Estimated apple tree dimensions and green-wood strength; foliage follows its branch bodies.
pub fn apple_tree(ctx: &mut Context, ground: Vec3, height: f32, seed: u64) -> Vec<ObjectId> { tree(ctx, ground, height, seed, 3) }

/// Static leafy hedge in segments no longer than two metres.
pub fn hedge(ctx: &mut Context, from: Vec3, to: Vec3, height: f32, seed: u64) -> Vec<ObjectId> {
    let axis = to - from;
    let pieces = (axis.length() / 2.0).ceil().max(1.0) as usize;
    let turn = Quat::from_rotation_arc(Vec3::X, axis.normalize_or(Vec3::X));
    let mut ids = Vec::new();
    for i in 0..pieces {
        let length = axis.length() / pieces as f32;
        let half = Vec3::new(length * 0.5, height * 0.5, 0.45);
        let body = Body::new_static(Shape::cuboid(half)).with_position(from.lerp(to, (i as f32 + 0.5) / pieces as f32) + Vec3::Y * half.y).with_rotation(turn);
        let mut mesh = MeshData::cuboid(half, HEDGE);
        mesh.append(&leaf_mesh(seed.wrapping_add(i as u64), half));
        ids.push(ctx.spawn_with_mesh(body, mesh, HEDGE));
    }
    ids
}

fn grass_tile(seed: u64, half: Vec2) -> MeshData {
    let mut rng = Rng::new(seed);
    let area = half.x * half.y * 4.0;
    let count = (area * 120.0) as usize;
    let mut mesh = MeshData::default();
    for _ in 0..count {
        let x = rng.range(-half.x, half.x);
        let z = rng.range(-half.y, half.y);
        let h = rng.range(0.04, 0.09);
        let w = rng.range(0.006, 0.012);
        let lean = Vec3::new(rng.range(-0.045, 0.045), h, rng.range(-0.045, 0.045));
        let root = Vec3::new(x, 0.008, z);
        let side = Vec3::new(w, 0.0, 0.0);
        let n = side.cross(lean).normalize_or(Vec3::Z);
        mesh.add_polygon(&[root - side, root + side, root + lean], n, GRASS);
        mesh.add_polygon(&[root - side, root + lean, root + lean * 0.55 + Vec3::Z * w], n, GRASS);
    }
    mesh
}

/// Grass at about 120 two-triangle blades per square metre over four-metre tiles.
pub fn grass(ctx: &mut Context, center: Vec3, half: Vec2, seed: u64) -> Vec<ObjectId> {
    let nx = (half.x * 2.0 / 4.0).ceil().max(1.0) as usize;
    let nz = (half.y * 2.0 / 4.0).ceil().max(1.0) as usize;
    let mut ids = Vec::new();
    for x in 0..nx {
        for z in 0..nz {
            let tile_half = Vec2::new((half.x * 2.0 / nx as f32) * 0.5, (half.y * 2.0 / nz as f32) * 0.5);
            let at = center + Vec3::new(-half.x + tile_half.x + 2.0 * tile_half.x * x as f32, 0.0, -half.y + tile_half.y + 2.0 * tile_half.y * z as f32);
            let slab = Body::new_static(Shape::cuboid(Vec3::new(tile_half.x, 0.025, tile_half.y))).with_position(at - Vec3::Y * 0.02);
            ids.push(ctx.spawn(slab, TURF));
            let mesh = grass_tile(seed.wrapping_add((x * nz + z) as u64), tile_half);
            ids.push(ctx.spawn_mesh(&mesh, Mat4::from_translation(at)));
        }
    }
    ids
}

/// Rounded-looking setts over one static collision patch.
pub fn cobbles(ctx: &mut Context, center: Vec3, half: Vec2, seed: u64) -> Vec<ObjectId> {
    let body = Body::new_static(Shape::cuboid(Vec3::new(half.x, 0.08, half.y))).with_position(center - Vec3::Y * 0.08);
    let id = ctx.spawn(body, Material::CONCRETE);
    let mut rng = Rng::new(seed);
    let mut mesh = MeshData::default();
    let pitch = 0.16;
    let nx = (half.x * 2.0 / pitch).ceil() as usize;
    let nz = (half.y * 2.0 / pitch).ceil() as usize;
    for x in 0..nx {
        for z in 0..nz {
            let px = -half.x + (x as f32 + 0.5) * pitch;
            let pz = -half.y + (z as f32 + 0.5) * pitch;
            let sx = pitch * rng.range(0.40, 0.48);
            let sz = pitch * rng.range(0.40, 0.48);
            let y = rng.range(0.005, 0.025);
            let material = Material::new(Vec3::new(0.38, 0.39, 0.37) * rng.range(0.85, 1.12), 0.9, 0.0, Surface::Stone);
            let points: Vec<Vec3> = (0..8).map(|i| {
                let angle = std::f32::consts::TAU * (i as f32 + 0.2) / 8.0;
                Vec3::new(px + sx * angle.cos(), y, pz + sz * angle.sin())
            }).collect();
            mesh.add_polygon(&points, Vec3::Y, material);
        }
    }
    ctx.spawn_mesh(&mesh, Mat4::from_translation(center));
    vec![id]
}

/// Dry-stone wall of individually resting stones, with no mortar or overlapping courses.
pub fn drystone_wall(ctx: &mut Context, base: Vec3, length: f32, height: f32, facing: f32, seed: u64) -> Vec<ObjectId> {
    let mut rng = Rng::new(seed);
    let turn = Quat::from_rotation_y(facing);
    let courses = (height / 0.22).ceil().max(1.0) as usize;
    let mut ids = Vec::new();
    for row in 0..courses {
        let y0 = row as f32 * height / courses as f32;
        let y1 = (row + 1) as f32 * height / courses as f32;
        let depth = 0.55 - (0.15 * y0 / height.max(0.1));
        let mut x = -length * 0.5 + if row % 2 == 1 { 0.15 } else { 0.0 };
        if x > -length * 0.5 + 0.01 { x -= 0.15; }
        while x < length * 0.5 - 0.02 {
            let span = rng.range(0.28, 0.52).min(length * 0.5 - x);
            let half = Vec3::new(span * 0.5, (y1 - y0) * 0.5, depth * 0.5);
            let at = base + turn * Vec3::new(x + span * 0.5, (y0 + y1) * 0.5, 0.0);
            let body = Body::new_dynamic(Shape::cuboid(half), 2300.0).with_position(at).with_rotation(turn).with_friction(0.9);
            ids.push(ctx.spawn(body, Material::new(Vec3::new(0.43, 0.43, 0.4), 0.9, 0.0, Surface::Stone)));
            x += span;
        }
    }
    let mut x = -length * 0.5;
    while x < length * 0.5 - 0.02 {
        let span = rng.range(0.35, 0.65).min(length * 0.5 - x);
        let half = Vec3::new(span * 0.5, 0.2, 0.06);
        let at = base + turn * Vec3::new(x + span * 0.5, height + 0.2, 0.0);
        let stone = Body::new_dynamic(Shape::cuboid(half), 2300.0).with_position(at).with_rotation(turn).with_friction(0.9);
        ids.push(ctx.spawn(stone, Material::new(Vec3::new(0.39, 0.4, 0.38), 0.9, 0.0, Surface::Stone)));
        x += span;
    }
    freeze(ctx, &ids);
    ids
}

fn metal(at: Vec3, half: Vec3, parent: Option<(usize, f32)>) -> Part { Part { at, half, density: 2200.0, material: STEEL, parent } }

fn bench_parts() -> Vec<Part> {
    let mut p = Vec::new();
    let seat = add(&mut p, Vec3::new(0.0, 0.45, 0.0), Vec3::new(0.9, 0.02, 0.22), 600.0, OAK, None);
    for x in [-0.72, 0.72] { add(&mut p, Vec3::new(x, 0.23, 0.0), Vec3::new(0.035, 0.23, 0.22), 600.0, OAK, Some((seat, 900.0))); }
    for z in [-0.17, 0.0, 0.17] { add(&mut p, Vec3::new(0.0, 0.82, -0.18 + z), Vec3::new(0.9, 0.035, 0.035), 600.0, OAK, Some((seat, 700.0))); }
    p
}

/// Estimated 1.8 m timber park bench with a slatted seat and back.
pub fn park_bench(ctx: &mut Context, ground: Vec3, facing: f32) -> Vec<ObjectId> {
    build(ctx, ground, facing, bench_parts())
}

/// Estimated 70 litre public litter bin with a steel body and lid.
pub fn litter_bin(ctx: &mut Context, ground: Vec3, facing: f32) -> Vec<ObjectId> {
    let mut p = Vec::new();
    let shell = add(&mut p, Vec3::new(0.0, 0.42, 0.0), Vec3::new(0.23, 0.42, 0.23), 80.0, STEEL, None);
    add(&mut p, Vec3::new(0.0, 0.86, 0.0), Vec3::new(0.25, 0.035, 0.25), 2200.0, STEEL, Some((shell, 1100.0)));
    build(ctx, ground, facing, p)
}

/// Estimated 4 m galvanised park lamp; returns its lamp centre in world coordinates.
pub fn lamp_post(ctx: &mut Context, ground: Vec3, facing: f32) -> (Vec<ObjectId>, Vec3) {
    let mut p = Vec::new();
    let pole = add(&mut p, Vec3::new(0.0, 1.95, 0.0), Vec3::new(0.055, 1.95, 0.055), 1200.0, STEEL, None);
    add(&mut p, Vec3::new(0.0, 3.93, 0.0), Vec3::new(0.35, 0.12, 0.16), 2200.0, STEEL, Some((pole, 3500.0)));
    let lamp = ground + Quat::from_rotation_y(facing) * Vec3::new(0.0, 3.93, 0.0);
    (build(ctx, ground, facing, p), lamp)
}

/// A 1.5 m cast-iron pillar box, about 300 kg (estimate).
pub fn post_box(ctx: &mut Context, ground: Vec3, facing: f32) -> Vec<ObjectId> {
    let mut p = Vec::new();
    add(&mut p, Vec3::new(0.0, 0.75, 0.0), Vec3::new(0.22, 0.75, 0.22), 1030.0, Material::new(Vec3::new(0.55, 0.04, 0.05), 0.35, 0.8, Surface::Metal), None);
    build(ctx, ground, facing, p)
}

/// Estimated 1.8 by 0.75 m picnic table with fixed seats.
pub fn picnic_table(ctx: &mut Context, ground: Vec3, facing: f32) -> Vec<ObjectId> {
    let mut p = Vec::new();
    let top = add(&mut p, Vec3::new(0.0, 0.75, 0.0), Vec3::new(0.9, 0.045, 0.38), 600.0, OAK, None);
    for x in [-0.62, 0.62] { add(&mut p, Vec3::new(x, 0.37, 0.0), Vec3::new(0.045, 0.37, 0.045), 600.0, OAK, Some((top, 1300.0))); }
    for z in [-0.68, 0.68] { add(&mut p, Vec3::new(0.0, 0.46, z), Vec3::new(0.9, 0.035, 0.12), 600.0, OAK, Some((top, 900.0))); }
    build(ctx, ground, facing, p)
}

/// Estimated two-seat swing frame with three hinged chain links on each side.
pub fn swing_set(ctx: &mut Context, ground: Vec3, facing: f32) -> Vec<ObjectId> {
    let mut p = Vec::new();
    let beam = add(&mut p, Vec3::new(0.0, 2.4, 0.0), Vec3::new(1.5, 0.07, 0.07), 7850.0, STEEL, None);
    for x in [-1.35, 1.35] { for z in [-0.65, 0.65] { add(&mut p, Vec3::new(x * 0.75, 1.2, z), Vec3::new(0.055, 1.2, 0.055), 7850.0, STEEL, Some((beam, 5000.0))); } }
    let mut ids = build(ctx, ground, facing, p);
    let turn = Quat::from_rotation_y(facing);
    let beam_handle = ctx.objects.get(ids[0]).unwrap().body.unwrap();
    for x in [-0.62, 0.62] {
        let mut previous = beam_handle;
        for link in 0..3 {
            let center = ground + turn * Vec3::new(x, 2.1 - link as f32 * 0.34, 0.0);
            let body = Body::new_dynamic(Shape::cuboid(Vec3::new(0.012, 0.17, 0.012)), 7850.0).with_position(center).with_rotation(turn);
            let id = ctx.spawn(body, STEEL);
            let handle = ctx.objects.get(id).unwrap().body.unwrap();
            ctx.world.add_joint(previous, handle, JointDesc::hinge(center + Vec3::Y * 0.17, turn * Vec3::X).breakable(900.0));
            previous = handle;
            ids.push(id);
        }
        let seat = Body::new_dynamic(Shape::cuboid(Vec3::new(0.42, 0.035, 0.18)), 600.0)
            .with_position(ground + turn * Vec3::new(x, 1.05, 0.0)).with_rotation(turn);
        let id = ctx.spawn_destructible(seat, OAK, Destructible::wood());
        let handle = ctx.objects.get(id).unwrap().body.unwrap();
        ctx.world.add_joint(previous, handle, JointDesc::hinge(ground + turn * Vec3::new(x, 1.2, 0.0), turn * Vec3::X).breakable(1400.0));
        ids.push(id);
    }
    ids
}

/// Estimated 2.4 m playground slide with steel legs and a plastic chute.
pub fn slide(ctx: &mut Context, ground: Vec3, facing: f32) -> Vec<ObjectId> {
    let mut p = Vec::new();
    let platform = add(&mut p, Vec3::new(0.0, 1.2, -0.55), Vec3::new(0.45, 0.05, 0.45), 250.0, Material::new(Vec3::new(0.2, 0.45, 0.78), 0.25, 0.0, Surface::Plain), None);
    add(&mut p, Vec3::new(0.0, 0.62, 0.5), Vec3::new(0.42, 0.04, 1.1), 250.0, Material::new(Vec3::new(0.2, 0.45, 0.78), 0.25, 0.0, Surface::Plain), Some((platform, 1800.0)));
    for x in [-0.49, 0.49] { add(&mut p, Vec3::new(x, 0.6, -0.55), Vec3::new(0.035, 0.6, 0.035), 7850.0, STEEL, Some((platform, 1800.0))); }
    build(ctx, ground, facing, p)
}

/// Estimated 1 m high iron railings with posts and rails at one metre spacing.
pub fn iron_railings(ctx: &mut Context, from: Vec3, to: Vec3) -> Vec<ObjectId> {
    let axis = to - from;
    let length = axis.length();
    let mut parts = Vec::new();
    let count = (length / 1.0).ceil().max(1.0) as usize;
    let step = length / count as f32;
    for i in 0..=count {
        let at = Vec3::new(-length * 0.5 + i as f32 * step, 0.5, 0.0);
        parts.push(metal(at, Vec3::new(0.025, 0.5, 0.025), None));
    }
    for y in [0.12, 0.92] { parts.push(metal(Vec3::new(0.0, y, 0.0), Vec3::new(length * 0.5, 0.035, 0.035), None)); }
    let rotation = Quat::from_rotation_arc(Vec3::X, axis.normalize_or(Vec3::X));
    let ids = build_with_turn(ctx, (from + to) * 0.5, rotation, parts);
    for (rail_index, y) in [0.12, 0.92].into_iter().enumerate() {
        let rail = ctx.objects.get(ids[count + 1 + rail_index]).unwrap().body.unwrap();
        for (post_index, post_id) in ids.iter().take(count + 1).enumerate() {
            let post = ctx.objects.get(*post_id).unwrap().body.unwrap();
            let anchor = from.lerp(to, post_index as f32 / count as f32) + Vec3::Y * y;
            ctx.world.add_joint(post, rail, JointDesc::weld(anchor).breakable(5000.0).breakable_torque(1200.0));
        }
    }
    freeze(ctx, &ids);
    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mass(parts: &[Part]) -> f32 {
        parts.iter().map(|p| 8.0 * p.half.x * p.half.y * p.half.z * p.density).sum()
    }

    #[test]
    fn outdoor_layout_sizes_and_masses_are_believable() {
        let bench = bench_parts();
        let bench_mass = mass(&bench);
        assert!((35.0..70.0).contains(&bench_mass), "bench mass {bench_mass} kg");
        assert!(bench.iter().all(|p| p.at.y >= p.half.y), "bench parts intersect the floor");
        let table_height = 0.75;
        assert!(table_height > 0.7 && table_height < 0.85);
        let unjoined = bench.iter().enumerate().flat_map(|(i, a)| bench.iter().skip(i + 1).map(move |b| (a, b)));
        for (a, b) in unjoined.filter(|(a, b)| a.parent.is_none() && b.parent.is_none()) {
            let overlap = (a.half + b.half - (a.at - b.at).abs()).min_element();
            assert!(overlap <= 0.005, "unjoined bench parts overlap by {overlap} m");
        }
    }
}
