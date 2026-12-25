//! What the building's put together from: static boxes and prisms that collide and break as one body each and are drawn merged,
//! a patch of ground at a time, and panes of glass.

use glengine::glam::{Quat, Vec3};
use glengine::physics::{Body, Hull, Shape};
use glengine::render::{Material, MeshData};
use super::looks::{GLAZING, SHUTTERED};
use crate::shop::stuff::{self, Stuff};
use glengine::{Context, Destructible, ObjectId, Solid};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

/// Drawn meshes are made a square of this many metres at a time, so what's behind the viewer isn't drawn.
const PATCH: f32 = 30.0;

/// What a tyre grips on stone: the default, but for what's spawned like this it's also left out of what's drawn one by one,
/// which the merged patches draw instead.
pub const GRIP: f32 = 1.0;

/// A wall's own space: `u` runs along it, `v` is height above the sales floor and `w` runs out of it.
#[derive(Clone, Copy)]
pub struct Frame {
    pub origin: Vec3,
    pub along: Vec3,
    pub out: Vec3,
}

impl Frame {
    /// Facing north (out is -z), with `u` the distance east of `x`.
    pub fn north(x: f32, z: f32) -> Frame {
        Frame { origin: Vec3::new(x, 0.0, z), along: Vec3::X, out: Vec3::NEG_Z }
    }

    pub fn south(x: f32, z: f32) -> Frame {
        Frame { origin: Vec3::new(x, 0.0, z), along: Vec3::X, out: Vec3::Z }
    }

    /// Facing west, with `u` the distance south of `z`.
    pub fn west(x: f32, z: f32) -> Frame {
        Frame { origin: Vec3::new(x, 0.0, z), along: Vec3::Z, out: Vec3::NEG_X }
    }

    pub fn east(x: f32, z: f32) -> Frame {
        Frame { origin: Vec3::new(x, 0.0, z), along: Vec3::Z, out: Vec3::X }
    }

    /// Facing out of the building from the wall that runs from `a` to `b` (x and z), away from `inside`, with `u` the
    /// distance along it from `a`.
    pub fn between(a: (f32, f32), b: (f32, f32), inside: (f32, f32)) -> Frame {
        let along = Vec3::new(b.0 - a.0, 0.0, b.1 - a.1).normalize();
        let out = Vec3::new(along.z, 0.0, -along.x);
        let toward = Vec3::new(0.5 * (a.0 + b.0) - inside.0, 0.0, 0.5 * (a.1 + b.1) - inside.1);
        Frame { origin: Vec3::new(a.0, 0.0, a.1), along, out: if out.dot(toward) < 0.0 { -out } else { out } }
    }

    pub fn length(a: (f32, f32), b: (f32, f32)) -> f32 {
        ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt()
    }

    pub fn at(&self, u: f32, v: f32, w: f32) -> Vec3 {
        self.origin + self.along * u + Vec3::Y * v + self.out * w
    }

    fn yaw(&self) -> Quat {
        Quat::from_rotation_y((-self.along.z).atan2(self.along.x))
    }
}

/// What the faces of a box are made of: the one facing out, the one facing in, and the rest (the reveals of windows
/// and the tops).
#[derive(Clone, Copy)]
pub struct Skin {
    pub outer: Material,
    pub inner: Material,
    pub edge: Material,
}

/// What fills an opening in a wall.
#[derive(Clone, Copy)]
pub enum Fill {
    Open,
    Shutter,
    /// Panes of glass side by side in a frame (tempered, or annealed which breaks like a window does).
    Window { lights: usize, tempered: bool },
}

#[derive(Clone, Copy)]
pub struct Gap {
    pub u: [f32; 2],
    pub v: [f32; 2],
    pub fill: Fill,
}

/// Which square of ground a mesh is on, and which storey of the building it's part of (see `Scene::storey`).
type Patch = (i32, i32, i32);

/// Something solid: which patch it's drawn in and which of that's indices are its, and what it's made of.
struct Block {
    id: ObjectId,
    patch: Patch,
    drawn: Range<usize>,
    stuff: Stuff,
}

pub struct Scene {
    patches: HashMap<Patch, MeshData>,
    blocks: Vec<Block>,
    /// What's drawn from now on is in meshes of its own with everything else of this number, as what's indoors isn't seen
    /// from outside.
    pub storey: i32,
    pub bodies: usize,
    pub panes: usize,
}

impl Scene {
    pub fn new() -> Scene {
        Scene { patches: HashMap::new(), blocks: Vec::new(), storey: 0, bodies: 0, panes: 0 }
    }

    fn patch(&mut self, at: Vec3) -> &mut MeshData {
        self.patches.entry(self.square(at)).or_default()
    }

    fn square(&self, at: Vec3) -> Patch {
        ((at.x / PATCH).floor() as i32, (at.z / PATCH).floor() as i32, self.storey)
    }

    /// A box in a wall's space, from `u[0]` to `u[1]` along it, `v` up and `w` out of it. With `solid` it's a body to
    /// walk into, and without it's only drawn.
    #[allow(clippy::too_many_arguments)]
    pub fn block(&mut self, ctx: &mut Context, frame: Frame, u: [f32; 2], v: [f32; 2], w: [f32; 2], skin: Skin, solid: bool) {
        self.block_of(ctx, frame, u, v, w, skin, solid.then(|| stuff::behind(skin.outer)));
    }

    /// The same, with what it's made of if it's solid.
    #[allow(clippy::too_many_arguments)]
    pub fn block_of(&mut self, ctx: &mut Context, frame: Frame, u: [f32; 2], v: [f32; 2], w: [f32; 2], skin: Skin, solid: Option<Stuff>) {
        self.dressed(ctx, frame, u, v, w, skin, solid, &MeshData::default());
    }

    /// The same with `more` on it, in the world's space, that breaks when it does.
    #[allow(clippy::too_many_arguments)]
    pub fn dressed(&mut self, ctx: &mut Context, frame: Frame, u: [f32; 2], v: [f32; 2], w: [f32; 2], skin: Skin, solid: Option<Stuff>, more: &MeshData) {
        if u[1] - u[0] < 0.001 || v[1] - v[0] < 0.001 || w[1] - w[0] < 0.001 {
            return;
        }
        let middle = frame.at(0.5 * (u[0] + u[1]), 0.5 * (v[0] + v[1]), 0.5 * (w[0] + w[1]));
        let mesh = self.patch(middle);
        let from = mesh.indices.len();
        boxed(mesh, frame, u, v, w, skin);
        mesh.append(more);
        let drawn = from..mesh.indices.len();
        if let Some(stuff) = solid {
            let half = Vec3::new(u[1] - u[0], v[1] - v[0], w[1] - w[0]) * 0.5;
            self.fix(ctx, Body::new_static(Shape::cuboid(half)).with_position(middle).with_rotation(frame.yaw()), (GRIP, 0.0), drawn, stuff);
        }
    }

    /// Makes a body that's drawn as `drawn` of the patch it's in part of the building.
    fn fix(&mut self, ctx: &mut Context, body: Body, (grip, looseness): (f32, f32), drawn: Range<usize>, stuff: Stuff) {
        let patch = self.square(body.position);
        let id = ctx.spawn_road_surface(body.with_density(stuff.density), grip, looseness);
        ctx.objects.get_mut(id).unwrap().substance = Some(stuff.substance);
        self.blocks.push(Block { id, patch, drawn, stuff });
        self.bodies += 1;
    }

    /// Something solid that's drawn as whatever's drawn there.
    pub fn solid(&mut self, ctx: &mut Context, body: Body, stuff: Stuff) {
        self.patch(body.position);
        self.fix(ctx, body, (GRIP, 0.0), 0..0, stuff);
    }

    /// The same, drawn as `mesh`, which is in the world's space and goes with it however far off it some of it is.
    pub fn solid_as(&mut self, ctx: &mut Context, body: Body, mesh: &MeshData, stuff: Stuff) {
        self.held(ctx, body, mesh, (GRIP, 0.0), stuff);
    }

    /// The same, with how it grips tyres and how loose it is (see `Context::spawn_road_surface`).
    pub fn held(&mut self, ctx: &mut Context, body: Body, mesh: &MeshData, hold: (f32, f32), stuff: Stuff) {
        let patch = self.patch(body.position);
        let from = patch.indices.len();
        patch.append(mesh);
        let drawn = from..patch.indices.len();
        self.fix(ctx, body, hold, drawn, stuff);
    }

    /// Something solid, a box between two corners along the axes, that's drawn as whatever's drawn there.
    pub fn solid_box(&mut self, ctx: &mut Context, low: Vec3, high: Vec3, stuff: Stuff) {
        self.solid(ctx, Body::new_static(Shape::cuboid((high - low) * 0.5)).with_position((low + high) * 0.5), stuff);
    }

    /// A wall from `u[0]` to `u[1]` and `v[0]` to `v[1]`, `w` thick, with the openings in `gaps` (which mustn't overlap along
    /// it) and what fills them.
    #[allow(clippy::too_many_arguments)]
    pub fn punch(&mut self, ctx: &mut Context, frame: Frame, u: [f32; 2], v: [f32; 2], w: [f32; 2], skin: Skin, gaps: &[Gap]) {
        let mut gaps = gaps.to_vec();
        gaps.sort_by(|a, b| a.u[0].total_cmp(&b.u[0]));
        // the wall's two ends are corners, where the edge shows from the next street over
        let ends = Skin { edge: skin.outer, ..skin };
        let mut at = u[0];
        for (k, gap) in gaps.iter().enumerate() {
            self.block(ctx, frame, [at, gap.u[0]], v, w, if k == 0 { ends } else { skin }, true);
            self.block(ctx, frame, gap.u, [v[0], gap.v[0]], w, skin, true);
            self.block(ctx, frame, gap.u, [gap.v[1], v[1]], w, skin, true);
            at = gap.u[1];
            match gap.fill {
                Fill::Open => {}
                Fill::Shutter => self.block(ctx, frame, gap.u, gap.v, [w[1] - 0.35, w[1] - 0.2], SHUTTERED, true),
                Fill::Window { lights, tempered } => {
                    self.glaze(ctx, frame, gap.u, gap.v, w[1] - 0.17, lights, tempered);
                    self.line(ctx, frame, gap.u, gap.v, [w[0] - 0.02, w[1] - 0.24], skin.inner);
                }
            }
        }
        self.block(ctx, frame, [at, u[1]], v, w, ends, true);
    }

    /// Boards round the inside of an opening, from the glass to a little proud of the wall.
    #[allow(clippy::too_many_arguments)]
    pub fn line(&mut self, ctx: &mut Context, frame: Frame, u: [f32; 2], v: [f32; 2], w: [f32; 2], paint: Material) {
        const BOARD: f32 = 0.03;
        let skin = Skin { outer: paint, inner: paint, edge: paint };
        for (u, v) in [([u[0], u[0] + BOARD], v), ([u[1] - BOARD, u[1]], v), (u, [v[0], v[0] + BOARD]), (u, [v[1] - BOARD, v[1]])] {
            self.block(ctx, frame, u, v, w, skin, false);
        }
    }

    /// A frame with `lights` panes in it, the glass `w` out.
    #[allow(clippy::too_many_arguments)]
    pub fn glaze(&mut self, ctx: &mut Context, frame: Frame, u: [f32; 2], v: [f32; 2], w: f32, lights: usize, tempered: bool) {
        const BAR: f32 = 0.07;
        let depth = [w - 0.07, w + 0.07];
        let glass = if tempered { Destructible::tempered_glass() } else { Destructible::glass() };
        self.block(ctx, frame, [u[0], u[0] + BAR], v, depth, GLAZING, false);
        self.block(ctx, frame, [u[1] - BAR, u[1]], v, depth, GLAZING, false);
        self.block(ctx, frame, u, [v[0], v[0] + BAR], depth, GLAZING, false);
        self.block(ctx, frame, u, [v[1] - BAR, v[1]], depth, GLAZING, false);
        let across = (u[1] - u[0] - BAR * (lights as f32 + 1.0)) / lights as f32;
        for light in 0..lights {
            let from = u[0] + BAR + (across + BAR) * light as f32;
            if light > 0 {
                self.block(ctx, frame, [from - BAR, from], v, depth, GLAZING, false);
            }
            self.pane(ctx, frame, [from, from + across], [v[0] + BAR, v[1] - BAR], w, glass);
        }
    }

    /// A box in a wall's space to walk into, for what's drawn there as something rounder.
    #[allow(clippy::too_many_arguments)]
    pub fn collider(&mut self, ctx: &mut Context, frame: Frame, u: [f32; 2], v: [f32; 2], w: [f32; 2], stuff: Stuff) {
        let half = Vec3::new(u[1] - u[0], v[1] - v[0], w[1] - w[0]) * 0.5;
        let middle = frame.at(0.5 * (u[0] + u[1]), 0.5 * (v[0] + v[1]), 0.5 * (w[0] + w[1]));
        self.solid(ctx, Body::new_static(Shape::cuboid(half)).with_position(middle).with_rotation(frame.yaw()), stuff);
    }

    /// A box between two corners, along the axes.
    pub fn cuboid(&mut self, ctx: &mut Context, low: Vec3, high: Vec3, skin: Skin, solid: bool) {
        let frame = Frame { origin: Vec3::new(low.x, 0.0, low.z), along: Vec3::X, out: Vec3::Z };
        self.block(ctx, frame, [0.0, high.x - low.x], [low.y, high.y], [0.0, high.z - low.z], skin, solid);
    }

    /// The convex solid round `points`, made of `stuff` and drawn in whatever `material` says of each face's direction.
    pub fn convex(&mut self, ctx: &mut Context, points: &[Vec3], material: impl Fn(Vec3) -> Material, stuff: Stuff) {
        let Some((hull, centre)) = Hull::from_points(points).map(|hull| hull.centered()) else { return };
        let mesh = self.patch(centre);
        let from = mesh.indices.len();
        for face in &hull.faces {
            let corners: Vec<Vec3> = face.indices.iter().map(|&i| hull.vertices[i as usize] + centre).collect();
            mesh.add_polygon(&corners, face.normal, material(face.normal));
        }
        let drawn = from..mesh.indices.len();
        self.fix(ctx, Body::new_static(Shape::Hull(Arc::new(hull))).with_position(centre), (GRIP, 0.0), drawn, stuff);
    }

    /// The convex solid round `points`, to walk into, drawn as whatever's drawn there.
    pub fn blocker(&mut self, ctx: &mut Context, points: &[Vec3], stuff: Stuff) {
        let Some((hull, centre)) = Hull::from_points(points).map(|hull| hull.centered()) else { return };
        self.solid(ctx, Body::new_static(Shape::Hull(Arc::new(hull))).with_position(centre), stuff);
    }

    /// A flat slab over any outline, `thick` thick with its top at `top`, one body to a triangle of it.
    pub fn slab(&mut self, ctx: &mut Context, outline: &[(f32, f32)], top: f32, thick: f32, skin: Skin, stuff: Stuff) {
        for [a, b, c] in triangulate(outline) {
            let ring = [outline[a], outline[b], outline[c]];
            let points: Vec<Vec3> = [top, top - thick].iter().flat_map(|&y| ring.iter().map(move |p| Vec3::new(p.0, y, p.1))).collect();
            self.convex(ctx, &points, |n| if n.y > 0.5 { skin.outer } else if n.y < -0.5 { skin.inner } else { skin.edge }, stuff);
        }
    }

    /// Draws one quad, in the patch it's in the middle of.
    pub fn quad(&mut self, points: [Vec3; 4], normal: Vec3, material: Material) {
        let middle = (points[0] + points[2]) * 0.5;
        quad(self.patch(middle), points, normal, material);
    }

    /// Draws a mesh already in world space.
    pub fn draw(&mut self, at: Vec3, mesh: &MeshData) {
        self.patch(at).append(mesh);
    }

    /// A pane of glass in a wall, `u` and `v` its edges and `w` how far out it stands.
    pub fn pane(&mut self, ctx: &mut Context, frame: Frame, u: [f32; 2], v: [f32; 2], w: f32, glass: Destructible) {
        let middle = frame.at(0.5 * (u[0] + u[1]), 0.5 * (v[0] + v[1]), w);
        let body = Body::new_static(Shape::cuboid(Vec3::new(0.5 * (u[1] - u[0]), 0.5 * (v[1] - v[0]), 0.003)))
            .with_position(middle)
            .with_rotation(frame.yaw())
            .with_density(2500.0)
            .with_friction(0.4);
        ctx.spawn_destructible(body, Material::GLASS, glass);
        self.panes += 1;
    }

    /// Puts it all up (see `Context::raise`), one mesh a patch. Gives how many meshes and triangles that is.
    pub fn finish(self, ctx: &mut Context) -> (usize, usize) {
        let mut patches: Vec<(Patch, MeshData)> = self.patches.into_iter().collect();
        patches.sort_by_key(|(patch, _)| *patch);
        let which: HashMap<Patch, usize> = patches.iter().enumerate().map(|(k, (patch, _))| (*patch, k)).collect();
        let triangles = patches.iter().map(|(_, mesh)| mesh.indices.len() / 3).sum();
        let solids = self.blocks.into_iter().map(|Block { id, patch, drawn, stuff }| Solid { id, mesh: which[&patch], drawn, breaks: stuff.breaks, gives: stuff.gives }).collect();
        (ctx.raise(patches.into_iter().map(|(_, mesh)| mesh).collect(), solids), triangles)
    }
}

/// The six sides of a box in a wall's space.
pub fn boxed(mesh: &mut MeshData, frame: Frame, u: [f32; 2], v: [f32; 2], w: [f32; 2], skin: Skin) {
    let corner = |a: usize, b: usize, c: usize| frame.at(u[a], v[b], w[c]);
    let faces = [
        ([corner(0, 0, 1), corner(1, 0, 1), corner(1, 1, 1), corner(0, 1, 1)], frame.out, skin.outer),
        ([corner(0, 0, 0), corner(1, 0, 0), corner(1, 1, 0), corner(0, 1, 0)], -frame.out, skin.inner),
        ([corner(1, 0, 0), corner(1, 0, 1), corner(1, 1, 1), corner(1, 1, 0)], frame.along, skin.edge),
        ([corner(0, 0, 0), corner(0, 0, 1), corner(0, 1, 1), corner(0, 1, 0)], -frame.along, skin.edge),
        ([corner(0, 1, 0), corner(1, 1, 0), corner(1, 1, 1), corner(0, 1, 1)], Vec3::Y, skin.edge),
        ([corner(0, 0, 0), corner(1, 0, 0), corner(1, 0, 1), corner(0, 0, 1)], Vec3::NEG_Y, skin.edge),
    ];
    for (points, normal, material) in faces {
        quad(mesh, points, normal, material);
    }
}

/// A quad whichever way round its corners are given.
fn quad(mesh: &mut MeshData, mut points: [Vec3; 4], normal: Vec3, material: Material) {
    if (points[1] - points[0]).cross(points[2] - points[0]).dot(normal) < 0.0 {
        points.reverse();
    }
    mesh.add_polygon(&points, normal, material);
}

/// An outline cut into triangles by clipping off its ears, as indices into it.
pub fn triangulate(outline: &[(f32, f32)]) -> Vec<[usize; 3]> {
    let area: f32 = (0..outline.len()).map(|i| { let (a, b) = (outline[i], outline[(i + 1) % outline.len()]); a.0 * b.1 - b.0 * a.1 }).sum();
    let mut left: Vec<usize> = if area > 0.0 { (0..outline.len()).collect() } else { (0..outline.len()).rev().collect() };
    let cross = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let mut triangles = Vec::new();
    while left.len() > 3 {
        let count = left.len();
        let ear = (0..count).find(|&i| {
            let (a, b, c) = (outline[left[(i + count - 1) % count]], outline[left[i]], outline[left[(i + 1) % count]]);
            cross(a, b, c) > 0.0 && !left.iter().any(|&k| {
                let p = outline[k];
                p != a && p != b && p != c && cross(a, b, p) >= 0.0 && cross(b, c, p) >= 0.0 && cross(c, a, p) >= 0.0
            })
        });
        let Some(i) = ear else { break };
        triangles.push([left[(i + count - 1) % count], left[i], left[(i + 1) % count]]);
        left.remove(i);
    }
    if left.len() == 3 {
        triangles.push([left[0], left[1], left[2]]);
    }
    triangles
}
