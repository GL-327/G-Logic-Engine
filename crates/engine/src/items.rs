//! Things to hold: guns, blades, hammers, tools and keys, each with its weight where it really is. In
//! an item's own space it points along +Z with +Y up, and the right hand holds it at the origin. Edges
//! face -Y; a sword has a second one facing +Y.

use crate::ballistics::{Action, Gun, GUNS};
use crate::tools::{ToolKind, GADGETS};
use crate::weapons::BROKEN_BOTTLE;
use crate::context::{Context, ObjectId};
use crate::folk::AlarmKind;
use crate::sound::SoundKind;
use crate::flesh;
use crate::gut;
use crate::meshing::{hull_mesh, rounded_box, tube, DentMesh};
use glam::{Quat, Vec2, Vec3, Vec4};
use glengine_physics::{Body, BodyHandle, Fragment, Hull, JointDesc, Shape};
use glengine_render::{Material, MeshData, Particle, Surface};
use std::sync::Arc;

const STEEL: Material = Material::new(Vec3::new(0.6, 0.6, 0.62), 0.28, 1.0, Surface::Metal);
const GUNMETAL: Material = Material::new(Vec3::new(0.06, 0.06, 0.07), 0.38, 0.85, Surface::Metal);
const POLYMER: Material = Material::new(Vec3::new(0.045, 0.045, 0.05), 0.65, 0.0, Surface::Plain);
const WALNUT: Material = Material::new(Vec3::new(0.21, 0.11, 0.055), 0.5, 0.0, Surface::Wood);
const ASH: Material = Material::new(Vec3::new(0.47, 0.35, 0.21), 0.6, 0.0, Surface::Wood);
const LEATHER: Material = Material::new(Vec3::new(0.13, 0.07, 0.04), 0.7, 0.0, Surface::Plain);
const BRASS: Material = Material::new(Vec3::new(0.65, 0.48, 0.2), 0.3, 1.0, Surface::Plain);
const SAW_ORANGE: Material = Material::new(Vec3::new(0.92, 0.36, 0.04), 0.45, 0.0, Surface::Plain);
const CHAIN: Material = Material::new(Vec3::new(0.08, 0.08, 0.09), 0.4, 1.0, Surface::Metal);
const NAILER: Material = Material::new(Vec3::new(0.85, 0.66, 0.04), 0.5, 0.0, Surface::Plain);
const LENS_BLUE: Material = Material::new(Vec3::new(0.15, 0.6, 1.0), 0.15, 0.0, Surface::Plain);
const LENS_AMBER: Material = Material::new(Vec3::new(1.0, 0.55, 0.1), 0.15, 0.0, Surface::Plain);
const RED_GRIP: Material = Material::new(Vec3::new(0.5, 0.05, 0.03), 0.5, 0.0, Surface::Plain);

/// What the business end of a hand weapon or tool is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    /// An edge this wide, m.
    Blade(f32),
    /// A knife, cleaver or machete: one edge, facing -Y, and a spine, the blade this deep, m.
    Knife(f32),
    /// An axe's head, its edge this long.
    Axe(f32),
    /// A lump to hit with, this far across.
    Lump(f32),
    /// A plain bar.
    Bar,
}

/// A hand weapon or tool. Weights and sizes are typical ones, not any one museum piece's.
#[derive(Debug)]
pub struct HandTool {
    pub name: &'static str,
    /// Of what's behind the guard or along the handle, and of the blade or head, kg.
    pub hilt_mass: f32,
    pub end_mass: f32,
    /// How far behind the right hand it goes, where the blade or head starts, and the tip, m.
    pub butt: f32,
    pub end_from: f32,
    pub tip: f32,
    pub end: End,
    /// How far behind the right hand the left one goes, for what takes two.
    pub left_grip: Option<f32>,
}

impl HandTool {
    pub fn mass(&self) -> f32 {
        self.hilt_mass + self.end_mass
    }

    /// How far from the right hand it's meant to land, m: two thirds of the way along a blade, and the middle of a head.
    pub(crate) fn lands_at(&self) -> f32 {
        match self.end {
            End::Blade(_) | End::Knife(_) | End::Bar => self.end_from + (self.tip - self.end_from) * 0.66,
            End::Axe(_) | End::Lump(_) => (self.end_from + self.tip) * 0.5,
        }
    }

    pub fn sharp(&self) -> bool {
        matches!(self.end, End::Blade(_) | End::Knife(_) | End::Axe(_))
    }
}

pub static HAND_TOOLS: [HandTool; 25] = [
    HandTool { name: "dagger", hilt_mass: 0.16, end_mass: 0.2, butt: 0.07, end_from: 0.06, tip: 0.36, end: End::Blade(0.032), left_grip: None },
    HandTool { name: "arming sword", hilt_mass: 0.55, end_mass: 0.6, butt: 0.11, end_from: 0.06, tip: 0.84, end: End::Blade(0.05), left_grip: None },
    HandTool { name: "longsword", hilt_mass: 0.7, end_mass: 0.85, butt: 0.25, end_from: 0.07, tip: 0.98, end: End::Blade(0.05), left_grip: Some(0.17) },
    HandTool { name: "huge battleaxe", hilt_mass: 1.5, end_mass: 3.2, butt: 0.45, end_from: 0.72, tip: 0.95, end: End::Axe(0.36), left_grip: Some(0.36) },
    HandTool { name: "hand axe", hilt_mass: 0.45, end_mass: 0.65, butt: 0.1, end_from: 0.32, tip: 0.44, end: End::Axe(0.12), left_grip: None },
    HandTool { name: "mace", hilt_mass: 0.5, end_mass: 0.85, butt: 0.1, end_from: 0.42, tip: 0.56, end: End::Lump(0.09), left_grip: None },
    HandTool { name: "war hammer", hilt_mass: 0.9, end_mass: 1.1, butt: 0.2, end_from: 0.62, tip: 0.72, end: End::Lump(0.06), left_grip: Some(0.2) },
    HandTool { name: "sledgehammer", hilt_mass: 0.9, end_mass: 4.5, butt: 0.3, end_from: 0.5, tip: 0.62, end: End::Lump(0.1), left_grip: Some(0.26) },
    HandTool { name: "claw hammer", hilt_mass: 0.25, end_mass: 0.45, butt: 0.08, end_from: 0.22, tip: 0.26, end: End::Lump(0.03), left_grip: None },
    HandTool { name: "crowbar", hilt_mass: 1.0, end_mass: 1.2, butt: 0.15, end_from: 0.15, tip: 0.5, end: End::Bar, left_grip: None },
    HandTool { name: "screwdriver", hilt_mass: 0.06, end_mass: 0.05, butt: 0.06, end_from: 0.05, tip: 0.18, end: End::Bar, left_grip: None },
    // what comes off a shop's shelves and out of its back rooms (see `weapons.rs`)
    HandTool { name: "kitchen knife", hilt_mass: 0.07, end_mass: 0.13, butt: 0.095, end_from: 0.03, tip: 0.235, end: End::Knife(0.042), left_grip: None },
    HandTool { name: "bread knife", hilt_mass: 0.07, end_mass: 0.12, butt: 0.095, end_from: 0.03, tip: 0.265, end: End::Knife(0.028), left_grip: None },
    HandTool { name: "meat cleaver", hilt_mass: 0.15, end_mass: 0.45, butt: 0.1, end_from: 0.03, tip: 0.21, end: End::Knife(0.11), left_grip: None },
    HandTool { name: "machete", hilt_mass: 0.12, end_mass: 0.4, butt: 0.1, end_from: 0.03, tip: 0.5, end: End::Knife(0.05), left_grip: None },
    HandTool { name: "baseball bat", hilt_mass: 0.25, end_mass: 0.65, butt: 0.17, end_from: 0.15, tip: 0.69, end: End::Lump(0.067), left_grip: Some(0.11) },
    HandTool { name: "cricket bat", hilt_mass: 0.2, end_mass: 1.0, butt: 0.17, end_from: 0.11, tip: 0.795, end: End::Lump(0.108), left_grip: Some(0.11) },
    HandTool { name: "rolling pin", hilt_mass: 0.07, end_mass: 0.38, butt: 0.05, end_from: 0.05, tip: 0.4, end: End::Lump(0.05), left_grip: None },
    HandTool { name: "frying pan", hilt_mass: 0.45, end_mass: 1.85, butt: 0.09, end_from: 0.11, tip: 0.37, end: End::Lump(0.26), left_grip: None },
    HandTool { name: "garden spade", hilt_mass: 0.7, end_mass: 1.1, butt: 0.3, end_from: 0.55, tip: 0.85, end: End::Lump(0.19), left_grip: Some(0.27) },
    HandTool { name: "garden fork", hilt_mass: 0.75, end_mass: 1.05, butt: 0.3, end_from: 0.55, tip: 0.85, end: End::Lump(0.2), left_grip: Some(0.27) },
    HandTool { name: "wine bottle", hilt_mass: 0.2, end_mass: 1.05, butt: 0.05, end_from: 0.07, tip: 0.25, end: End::Lump(0.075), left_grip: None },
    HandTool { name: BROKEN_BOTTLE, hilt_mass: 0.2, end_mass: 0.15, butt: 0.05, end_from: 0.07, tip: 0.19, end: End::Knife(0.075), left_grip: None },
    HandTool { name: "mop", hilt_mass: 0.55, end_mass: 0.5, butt: 0.35, end_from: 0.75, tip: 0.95, end: End::Lump(0.24), left_grip: Some(0.3) },
    HandTool { name: "wire cutters", hilt_mass: 0.18, end_mass: 0.1, butt: 0.08, end_from: 0.06, tip: 0.13, end: End::Bar, left_grip: None },
];

#[derive(Clone, Copy, Debug)]
pub enum ItemKind {
    Gun(&'static Gun),
    Tool(&'static HandTool),
    /// To the car with this index in `Context::cars`.
    CarKey(usize),
}

impl ItemKind {
    pub fn name(&self) -> String {
        match self {
            ItemKind::Gun(gun) => gun.name.into(),
            ItemKind::Tool(tool) => tool.name.into(),
            ItemKind::CarKey(car) => format!("key to car {}", car + 1),
        }
    }
}

/// Something spawned to be held.
#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub kind: ItemKind,
    /// The part the hands hold.
    pub object: ObjectId,
    /// Its blade or head, if that's separate.
    pub end: Option<ObjectId>,
    pub mass: f32,
    /// Where the left hand goes and the muzzle or tip is, in its own space from the middle of `object`.
    pub left_grip: Option<Vec3>,
    pub tip: Vec3,
    /// The right hand's place, the same way.
    pub grip: Vec3,
    pub(crate) rounds: usize,
    pub(crate) trail: [(Vec3, Vec3); 6],
    pub(crate) trail_len: u8,
    pub(crate) trail_speed: f32,
    pub(crate) pressed: Option<Pressed>,
}

impl Item {
    pub(crate) fn available(self, ctx: &Context) -> bool {
        ctx.objects.get(self.object).and_then(|o| ctx.world.body(o.body?)).is_some_and(|b| b.collision_group == 0)
            && self.holder(ctx).is_none()
    }

    /// Whether it goes by what can't be moved: put into a hand that's over a counter it'd be shoved out of the hand again.
    pub(crate) fn pass_fixed(&self, ctx: &mut Context, passes: bool) {
        for id in [Some(self.object), self.end].into_iter().flatten() {
            if let Some(body) = ctx.objects.get(id).and_then(|o| o.body).and_then(|b| ctx.world.body_mut(b)) {
                body.passes_fixed = passes;
            }
        }
    }

    pub(crate) fn give_group(self, ctx: &mut Context, group: u32) {
        for id in [Some(self.object), self.end].into_iter().flatten() {
            let Some(handle) = ctx.objects.get(id).and_then(|o| o.body) else { continue };
            if let Some(body) = ctx.world.body_mut(handle) {
                body.collision_group = group;
            }
            // A blade still passing through a cut must come out in the group of whoever has it now.
            for (_, saved) in ctx.passing.iter_mut().flat_map(|p| &mut p.bodies).filter(|b| b.0 == handle) {
                *saved = group;
            }
        }
    }

    pub(crate) fn holder(self, ctx: &Context) -> Option<usize> {
        let body = ctx.objects.get(self.object)?.body?;
        ctx.humans.iter().position(|h| h.holds(&ctx.world, body))
    }
}

pub(crate) fn struck_with(ctx: &Context, body: BodyHandle) -> Option<usize> {
    let id = ctx.object_of(body)?;
    ctx.items.iter().copied()
        .find(|i| matches!(i.kind, ItemKind::Tool(_)) && (i.object == id || i.end == Some(id)))?
        .holder(ctx)
}

/// Makes `kind`, which goes on `Context::items`, with the place the right hand goes at `at`, pointing along `turn`'s +Z.
pub fn spawn_item(ctx: &mut Context, kind: ItemKind, at: Vec3, turn: Quat) -> Item {
    let item = make(ctx, kind, at, turn);
    ctx.items.push(item);
    item
}

/// Fixes a tool's end to its handle at `at`, the way its end is made, and makes one stiff thing of the two: the solver's joints
/// are soft springs, and a machete swung round trailed 28 degrees behind its own handle on one.
fn join(ctx: &mut Context, tool: &HandTool, hilt: BodyHandle, end: BodyHandle, at: Vec3) {
    let fixed = JointDesc::weld(at);
    ctx.world.add_joint(hilt, end, match tool.end {
        End::Blade(_) | End::Knife(_) | End::Bar => fixed,
        // an ash handle 3 cm thick snaps at about 100 MPa on its outside, and there and then: it's only left to for a step
        End::Axe(_) | End::Lump(_) => fixed.breakable_torque(if tool.mass() < 1.0 { 130.0 } else { 330.0 }),
    });
    ctx.world.bind(&[hilt, end], snaps_at(tool), f32::INFINITY);
}

/// The blow that might snap a tool's handle, J: it's left to the joint at its head for as long as that lasts. An estimate, from
/// what an ash handle takes to bend that far and a head that hits something hard without breaking it.
fn snaps_at(tool: &HandTool) -> f32 {
    match tool.end {
        End::Blade(_) | End::Knife(_) | End::Bar => f32::INFINITY,
        End::Axe(_) | End::Lump(_) => if tool.mass() < 1.0 { 150.0 } else { 400.0 },
    }
}

/// Makes one stiff thing again, straight, of every tool whose handle a blow could have snapped and didn't, before anyone sees it.
pub(crate) fn straighten(ctx: &mut Context) {
    for idx in 0..ctx.items.len() {
        if let ItemKind::Tool(tool) = ctx.items[idx].kind {
            straighten_one(ctx, ctx.items[idx], tool);
        }
    }
}

fn straighten_one(ctx: &mut Context, item: Item, tool: &HandTool) {
    let handle = |id: ObjectId| ctx.objects.get(id).and_then(|o| o.body);
    let (Some(hilt), Some(end)) = (handle(item.object), item.end.and_then(handle)) else { return };
    if ctx.world.group_of(hilt).is_some() {
        return;
    }
    let Some(joint) = ctx.world.body_joints(hilt).iter().filter_map(|&j| ctx.world.joint(j)).find(|j| (j.a, j.b) == (hilt, end)) else { return };
    let (from, to) = (joint.local_a, joint.local_b);
    let Some((at, turn)) = ctx.world.body(hilt).map(|b| (b.to_world(from), b.rotation)) else { return };
    if let Some(body) = ctx.world.body_mut(end) {
        (body.position, body.rotation) = (at - turn * to, turn);
    }
    ctx.world.bind(&[hilt, end], snaps_at(tool), f32::INFINITY);
}

/// Gives the item at `idx` a new end of `tool`'s, in place of the one it had, which is gone: the same handle, in the same hands.
pub(crate) fn remake_end(ctx: &mut Context, idx: usize, tool: &'static HandTool) {
    let item = ctx.items[idx];
    let Some(hilt) = ctx.objects.get(item.object).and_then(|o| o.body) else { return };
    let Some((place, group)) = ctx.world.body(hilt).map(|b| (b.transform(), b.collision_group)) else { return };
    let (_, end, reach) = tool_meshes(tool);
    let middle = (reach.0 + reach.1) * 0.5;
    let origin = place.transform_point3(item.grip);
    let turn = Quat::from_mat3(&glam::Mat3::from_mat4(place));
    let hull = crate::weapons::end_hull(tool, reach);
    let density = tool.end_mass / hull.volume();
    let body = Body::new_dynamic(Shape::Hull(Arc::new(hull)), density).with_position(origin + turn * middle).with_rotation(turn).with_friction(0.5);
    let id = ctx.spawn_with_mesh(body, moved(end, -middle), STEEL);
    let Some(new) = ctx.objects.get(id).and_then(|o| o.body) else { return };
    if let Some(old) = item.end {
        ctx.despawn(old);
    }
    join(ctx, tool, hilt, new, origin + turn * Vec3::Z * tool.end_from);
    let item = &mut ctx.items[idx];
    item.kind = ItemKind::Tool(tool);
    item.end = Some(id);
    item.mass = tool.mass();
    ctx.items[idx].give_group(ctx, group);
}

fn make(ctx: &mut Context, kind: ItemKind, at: Vec3, turn: Quat) -> Item {
    let mut place = |min: Vec3, max: Vec3, mass: f32, mesh: MeshData, hull: Option<Hull>, look: Material| {
        let middle = (min + max) * 0.5;
        let hull = hull.unwrap_or_else(|| Hull::cuboid((max - min) * 0.5));
        let density = mass / hull.volume();
        let body = Body::new_dynamic(Shape::Hull(Arc::new(hull)), density).with_position(at + turn * middle).with_rotation(turn).with_friction(0.5);
        (ctx.spawn_with_mesh(body, moved(mesh, -middle), look), middle)
    };
    match kind {
        ItemKind::Gun(gun) => {
            let (mesh, min, max) = gun_mesh(gun);
            let (object, middle) = place(min, max, gun.mass, mesh, None, GUNMETAL);
            // a pistol's held in both hands, the left wrapped round the right
            let one_handed = matches!(gun.action, Action::Tool(ToolKind::Grenade | ToolKind::Charge | ToolKind::Firebomb));
            let left = (!one_handed).then(|| (if gun.stocked { Vec3::new(0.0, 0.0, gun.grip_to_muzzle * 0.48) } else { Vec3::new(0.022, -0.03, 0.02) }) - middle);
            Item {
                kind,
                object,
                end: None,
                mass: gun.mass,
                left_grip: left,
                tip: Vec3::new(0.0, 0.055, gun.grip_to_muzzle) - middle,
                grip: -middle,
                rounds: gun.magazine,
                trail: [(Vec3::ZERO, Vec3::ZERO); 6],
                trail_len: 0,
                trail_speed: 0.0,
                pressed: None,
            }
        }
        ItemKind::Tool(tool) => {
            let (hilt, end, reach) = tool_meshes(tool);
            let (min, max) = (Vec3::new(-0.016, -0.016, -tool.butt), Vec3::new(0.016, 0.016, tool.end_from));
            let (object, middle) = place(min, max, tool.hilt_mass, hilt, None, ASH);
            let (end, _) = place(reach.0, reach.1, tool.end_mass, end, Some(crate::weapons::end_hull(tool, reach)), STEEL);
            let body = |ctx: &Context, id| ctx.objects.get(id).unwrap().body.unwrap();
            let (a, b) = (body(ctx, object), body(ctx, end));
            join(ctx, tool, a, b, at + turn * Vec3::Z * tool.end_from);
            let left = tool.left_grip.map(|back| Vec3::NEG_Z * back - middle);
            Item {
                kind,
                object,
                end: Some(end),
                mass: tool.mass(),
                left_grip: left,
                tip: Vec3::Z * tool.tip - middle,
                grip: -middle,
                rounds: 0,
                trail: [(Vec3::ZERO, Vec3::ZERO); 6],
                trail_len: 0,
                trail_speed: 0.0,
                pressed: None,
            }
        }
        ItemKind::CarKey(_) => {
            let mut mesh = rounded_box(Vec3::new(-0.004, -0.013, -0.03), Vec3::new(0.004, 0.013, 0.012), 0.003, POLYMER);
            mesh.append(&rounded_box(Vec3::new(-0.0015, -0.005, 0.01), Vec3::new(0.0015, 0.005, 0.05), 0.0008, STEEL));
            let (object, middle) = place(Vec3::new(-0.006, -0.013, -0.03), Vec3::new(0.006, 0.013, 0.05), 0.05, mesh, None, POLYMER);
            Item {
                kind,
                object,
                end: None,
                mass: 0.05,
                left_grip: None,
                tip: Vec3::Z * 0.05 - middle,
                grip: -middle,
                rounds: 0,
                trail: [(Vec3::ZERO, Vec3::ZERO); 6],
                trail_len: 0,
                trail_speed: 0.0,
                pressed: None,
            }
        }
    }
}

/// Slower than this, m/s, an edge only presses.
const CUTS_AT: f32 = 2.5;
/// What opening flesh takes, J per square meter of cut: a few times the toughness of muscle and skin, the
/// rest going into dragging the blade through. Less for a point, which parts what's ahead of it. Estimates.
const CUT_WORK: f32 = 1.0e4;
const STAB_WORK: f32 = 2.0e3;
/// A point goes in from this speed, m/s. An edge drawn along at this speed while it's pressed on opens this much
/// of its own depth, m. Estimates.
const STABS_AT: f32 = 1.2;
const DRAWS_AT: f32 = 1.1;
const DRAWN: f32 = 0.015;
/// About as thick as what it usually goes through, m.
const LIMB: f32 = 0.13;
/// How far a chop's sweep runs on from the edge, which is through anyone, m.
const THROUGH: f32 = 0.6;
/// What an arm adds to the weight behind a blow, kg for each hand on it: hand and forearm move with the
/// weapon, the rest only follows.
const ARM_BEHIND: f32 = 1.7;
/// And behind a thrust, where the shoulder and some of the trunk are in line with it. An estimate.
const BODY_BEHIND: f32 = 4.5;
/// A keen edge gets through bone with this much less of a blow than a dull one the same weight. An estimate.
const KEEN: f32 = 2.0;

/// A blade on its way through someone: until when, and everything that has stopped colliding meanwhile,
/// with the group each was in.
pub(crate) struct PassThrough {
    until: f32,
    bodies: Vec<(BodyHandle, u32)>,
}

impl PassThrough {
    pub(crate) fn replace(&mut self, old: BodyHandle, parts: &[Fragment]) {
        if let Some(i) = self.bodies.iter().position(|&(body, _)| body == old) {
            let (_, group) = self.bodies.swap_remove(i);
            self.bodies.extend(parts.iter().map(|part| (part.body, group)));
        }
    }
}

impl Context {
    /// Stops `bodies` colliding with each other for so many seconds, as `group`.
    pub(crate) fn pass_through(&mut self, mut bodies: Vec<BodyHandle>, group: u32, seconds: f32) {
        bodies.sort_unstable();
        bodies.dedup();
        // what's already passing through something has its own group saved
        let already = |b: &BodyHandle| self.passing.iter().any(|p| p.bodies.iter().any(|s| s.0 == *b));
        let bodies: Vec<BodyHandle> = bodies.into_iter().filter(|b| !already(b)).collect();
        let bodies = bodies.into_iter().filter_map(|b| Some((b, std::mem::replace(&mut self.world.body_mut(b)?.collision_group, group)))).collect();
        self.passing.push(PassThrough { until: self.time + seconds, bodies });
    }
}

/// Edges meeting people: every sharp thing moving fast enough, edge first, cuts as deep as the energy
/// behind it goes, and loses what that takes.
pub(crate) fn step(ctx: &mut Context, dt: f32) {
    let time = ctx.time;
    for mut gone in ctx.passing.extract_if(.., |p| p.until <= time).collect::<Vec<_>>() {
        for (body, group) in gone.bodies.drain(..) {
            if let Some(body) = ctx.world.body_mut(body) {
                body.collision_group = group;
            }
        }
    }
    for idx in 0..ctx.items.len() {
        let item = ctx.items[idx];
        let ItemKind::Tool(tool) = item.kind else { continue };
        if tool.sharp() {
            record_trail(ctx, idx, tool);
            through_bowel(ctx, &item, tool, dt);
            swing(ctx, &item, tool, dt);
            edge_contact(ctx, idx, tool, dt);
        } else {
            thump(ctx, &item, tool, dt);
        }
    }
    mark(ctx);
}

fn record_trail(ctx: &mut Context, idx: usize, tool: &HandTool) {
    let reach = match tool.end {
        End::Blade(_) | End::Knife(_) => (tool.tip - tool.end_from) * 0.5,
        End::Axe(edge) => edge * 0.5,
        _ => return,
    };
    let Some(body) = ctx.items[idx].end.and_then(|e| ctx.objects.get(e)?.body).and_then(|b| ctx.world.body(b)) else {
        ctx.items[idx].trail_len = 0;
        ctx.items[idx].trail_speed = 0.0;
        return;
    };
    let base = body.to_world(Vec3::Z * -reach);
    let tip = body.to_world(Vec3::Z * reach);
    let speed = body.velocity_at(tip).length();
    let item = &mut ctx.items[idx];
    if item.trail_len >= 6 {
        item.trail.copy_within(1..6, 0);
        item.trail[5] = (base, tip);
    } else {
        item.trail[item.trail_len as usize] = (base, tip);
        item.trail_len += 1;
    }
    item.trail_speed = speed;
}

/// Motion arc particles emitted along swinging sharp blades (> 5 m/s tip speed).
pub fn blade_particles(items: &[Item]) -> Vec<Particle> {
    let mut out = Vec::new();
    for item in items {
        let ItemKind::Tool(tool) = item.kind else { continue };
        if !tool.sharp() || item.trail_len < 2 || item.trail_speed <= 5.0 {
            continue;
        }
        let alpha = ((item.trail_speed - 5.0) / 10.0).clamp(0.08, 0.52);
        let count = item.trail_len as usize;
        for k in 1..count {
            let (b0, t0) = item.trail[k - 1];
            let (b1, t1) = item.trail[k];
            let fade = k as f32 / (count - 1) as f32;
            for frac in [0.4, 0.72, 1.0] {
                let p0 = b0.lerp(t0, frac);
                let p1 = b1.lerp(t1, frac);
                out.push(Particle {
                    position: p1,
                    radius: 0.014 + 0.009 * fade * frac,
                    velocity: (p1 - p0) * 60.0,
                    softness: 3.6,
                    color: Vec4::new(0.88, 0.93, 1.0, alpha * fade * (0.65 + 0.35 * frac)),
                });
            }
        }
    }
    out
}

/// Where an edge lying on someone has cut them so far, so that it cuts again only as it sinks or moves.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pressed {
    human: usize,
    at: Vec3,
    depth: f32,
    /// How much it's loaded, N/mm, the most of the last half second or so: the solver only reports a push now and then.
    load: f32,
}

/// Along an edge, m apart, where it's tested for touching someone.
const PROBE: f32 = 0.015;
/// An edge this close to the skin, m, may be on it, and it's on it if it's this close when looked at every `TIGHT`.
const TOUCH: f32 = 0.003;
const TIGHT_TOUCH: f32 = 0.0012;
const TIGHT: f32 = 0.005;
/// An edge that has moved this far, m, is somewhere new.
const MOVED: f32 = 0.006;

/// A sharp edge lying on someone, or leant on or drawn slowly (faster is `swing`'s): what's on each mm of edge that
/// touches decides how deep it cuts (see `flesh::edge_depth`), and drawing it along cuts as if it were three times
/// as much. Only what has sunk further is cut, so a blade lying still costs nothing after the first time.
fn edge_contact(ctx: &mut Context, idx: usize, tool: &HandTool, dt: f32) {
    let item = ctx.items[idx];
    let handle = |id: ObjectId| ctx.objects.get(id).and_then(|o| o.body);
    let (Some(hilt), Some(end)) = (handle(item.object), item.end.and_then(handle)) else { return };
    let Some(body) = ctx.world.body(end) else { return };
    if body.is_sleeping() || ctx.passing.iter().any(|p| p.bodies.iter().any(|b| b.0 == end)) {
        return;
    }
    let (reach, edges): (f32, &[(f32, f32)]) = match tool.end {
        End::Blade(width) => ((tool.tip - tool.end_from) * 0.5, &[(-width * 0.5, -1.0), (width * 0.5, 1.0)]),
        End::Knife(width) => ((tool.tip - tool.end_from) * 0.5, &[(-width * 0.5, -1.0)]),
        End::Axe(edge) => (edge * 0.5, &[(-((edge * 0.62).clamp(0.09, 0.2) * 0.5 + 0.014), -1.0)]),
        _ => return,
    };
    let (rotation, position, mass) = (body.rotation, body.position, body.mass());
    let (along, up) = (rotation * Vec3::Z, rotation * Vec3::Y);
    let velocity = |p: Vec3| body.linear_velocity + body.angular_velocity.cross(p - position);
    // what swing does is its own: it has the speed to cut
    if velocity(position).length() >= CUTS_AT || velocity(position + along * reach * 0.6).dot(along).abs() >= DRAWS_AT {
        return;
    }
    let holder = (0..ctx.humans.len()).find(|&h| ctx.humans[h].holds(&ctx.world, hilt));
    let person = |b: BodyHandle| ctx.object_of(b).and_then(|id| ctx.human_of(id));
    let near = |h: usize| {
        let parts = ctx.humans[h].parts.iter().filter_map(|&p| ctx.objects.get(p)?.body);
        parts.filter_map(|b| ctx.world.body(b)).any(|b| b.position.distance_squared(position) < (reach + 0.5) * (reach + 0.5))
    };
    // looks at `steps` places along the edge, from `from` to `to` along the blade, for where it's within `tol` of them
    let probe = |victim: usize, toward: Vec3, half: f32, (from, to): (f32, f32), steps: usize, tol: f32| -> Vec<(f32, f32, Vec3, Vec3, BodyHandle)> {
        (0..steps)
            .filter_map(|i| {
                let z = from + (i as f32 + 0.5) * (to - from) / steps as f32;
                let hit = ctx.world.raycast_filtered(position + along * z, toward, half + tol, |b, _| person(b) == Some(victim))?;
                Some((z, hit.distance - half, hit.point, hit.normal, hit.body))
            })
            .collect()
    };
    let whole = (-reach, reach);
    let mut found = None;
    'people: for victim in (0..ctx.humans.len()).filter(|&h| Some(h) != holder && near(h)) {
        for &(local_y, sign) in edges {
            let toward = up * sign;
            let half = local_y.abs();
            // a first look, and where it's near then at every few centimeters, and just there at every few millimeters
            if probe(victim, toward, half, whole, 9, TOUCH).is_empty() {
                continue;
            }
            let near = probe(victim, toward, half, whole, (reach * 2.0 / PROBE).ceil() as usize, TOUCH);
            let span = near.iter().fold((f32::MAX, f32::MIN), |(lo, hi), t| (lo.min(t.0), hi.max(t.0)));
            let span = ((span.0 - PROBE).max(-reach), (span.1 + PROBE).min(reach));
            let steps = ((span.1 - span.0) / TIGHT).ceil().max(1.0) as usize;
            let touches = probe(victim, toward, half, span, steps, TIGHT_TOUCH);
            // the edge that's down on them, not the flat or the back of an axe
            let Some(&(_, _, _, out, part)) = touches.iter().min_by(|a, b| a.1.total_cmp(&b.1)) else { continue };
            if toward.dot(-out) >= 0.5 {
                found = Some((victim, local_y, toward, touches, out, part, (span.1 - span.0) / steps as f32));
                break 'people;
            }
        }
    }
    let Some((victim, local_y, toward, touches, out, part, step)) = found else {
        // lifted off
        ctx.items[idx].pressed = None;
        return;
    };
    let (first, last) = touches.iter().fold((f32::MAX, f32::MIN), |(lo, hi), t| (lo.min(t.0), hi.max(t.0)));
    let point = touches.iter().map(|t| t.2).sum::<Vec3>() / touches.len() as f32;
    // its weight on it if it lies there, or the solver's word for what's pushing if that's more: the latter is only
    // told when it's a N·s a step or more. Someone holding it carries its weight themselves.
    let mine = [end, hilt];
    let pushed: f32 = ctx
        .world
        .contact_events()
        .iter()
        .filter(|e| (mine.contains(&e.a) && person(e.b) == Some(victim)) || (mine.contains(&e.b) && person(e.a) == Some(victim)))
        .map(|e| (e.impulse - e.impact).max(0.0) / dt)
        .sum();
    let weight = if holder.is_some() { 0.0 } else { (-ctx.world.gravity.dot(out)).max(0.0) * mass };
    let newtons = pushed.max(weight);
    let rubbing = ctx.world.body(part).map_or(Vec3::ZERO, |b| velocity(point) - b.velocity_at(point));
    let slide = (rubbing - out * rubbing.dot(out)).dot(along).abs();
    // drawn along itself at 5 cm/s or more it's cutting by slicing
    let slice = 1.0 + 3.0 * (slide / 0.05).min(1.0);
    // still the same cut, unless it has gone across, or a few centimeters along
    let here = |p: &Pressed| {
        let off = point - p.at;
        p.human == victim && off.dot(along).abs() < 0.02 && off.reject_from(along).length() < MOVED
    };
    let was = item.pressed.filter(here);
    let now = newtons / (touches.len().max(2) as f32 * step * 1000.0) * slice;
    // the solver only reports a push on some frames, so what it said lasts a little while
    let per_mm = was.map_or(now, |p| now.max(p.load * 0.97));

    let done = was.map_or(-1.0, |p| p.depth);
    // a little longer than where it touches, so that the cut tapers off past it
    let on_edge = |z: f32| position + along * z.clamp(-reach, reach) + toward * local_y.abs();
    let reached = flesh::press(ctx, victim, [first - 0.03, last + 0.03].map(on_edge), toward, per_mm, done);
    ctx.items[idx].pressed = Some(Pressed { human: victim, at: point, depth: reached, load: per_mm });
    if reached > done.max(0.0) {
        let level = ctx.world.body(end).map_or(0.0, |b| b.to_local(point).z);
        bloody(ctx, &item, tool, Vec3::new(0.0, local_y, level.clamp(-reach, reach)), 0.04);
    }
}

/// A blade cuts what's hanging out of someone as it passes, with nothing there solid enough to meet it.
fn through_bowel(ctx: &mut Context, item: &Item, tool: &HandTool, dt: f32) {
    if !ctx.humans.iter().any(|h| h.guts.is_some()) {
        return;
    }
    let reach = match tool.end {
        End::Blade(_) | End::Knife(_) => (tool.tip - tool.end_from) * 0.5,
        End::Axe(edge) => edge * 0.5,
        _ => return,
    };
    let Some(body) = item.end.and_then(|end| ctx.objects.get(end)?.body).and_then(|b| ctx.world.body(b)) else { return };
    let now = [-reach, reach].map(|z| body.position + body.rotation * Vec3::Z * z);
    let was = now.map(|p| p - (body.linear_velocity + body.angular_velocity.cross(p - body.position)) * dt);
    if now[0].distance(was[0]).max(now[1].distance(was[1])) > DRAWS_AT * dt {
        gut::cut(ctx, was, now);
    }
}

/// What edges leave on whatever else they land on: a gash in wood, a bright scratch and sparks on metal,
/// a pale scar on stone.
fn mark(ctx: &mut Context) {
    /// N·s; less only rests on it.
    const MARKS_AT: f32 = 1.2;
    let sharp: Vec<(BodyHandle, f32)> = ctx
        .items
        .iter()
        .filter_map(|item| match item.kind {
            ItemKind::Tool(tool) if tool.sharp() => Some((ctx.objects.get(item.end?)?.body?, if let End::Axe(edge) = tool.end { edge * 0.7 } else { 0.07 })),
            _ => None,
        })
        .collect();
    if sharp.is_empty() {
        return;
    }
    let hits: Vec<(BodyHandle, BodyHandle, f32, Vec3, Vec3, f32)> = ctx
        .world
        .contact_events()
        .iter()
        .filter(|e| e.impact > MARKS_AT)
        .flat_map(|e| [(e.a, e.b, -e.normal), (e.b, e.a, e.normal)].map(|(edge, on, out)| (edge, on, out, e.point, e.impact)))
        .filter_map(|(edge, on, out, point, impact)| Some((edge, on, sharp.iter().find(|s| s.0 == edge)?.1, out, point, impact)))
        .collect();
    for (edge, on, length, out, point, impact) in hits {
        let (Some(blade), Some(body)) = (ctx.world.body(edge), ctx.world.body(on)) else { continue };
        let Some(id) = ctx.object_of(on).filter(|&id| ctx.human_of(id).is_none()) else { continue };
        let Some(look) = ctx.objects.get(id).map(|o| o.material) else { continue };
        let along = (blade.rotation * Vec3::Z).reject_from(out).normalize_or(out.any_orthonormal_vector());
        let held = body.is_dynamic().then(|| (on, body.transform().inverse()));
        let metal = look.surface == Surface::Metal;
        ctx.gore.gash(metal, point, out, along * length, (impact * 0.0012).clamp(0.0015, 0.012), held);
        if metal {
            ctx.gore.sparks(point, out, 6);
        }
    }
}

/// Where blood has got on things people were cut with, on each in its own space.
pub(crate) type Blooded = (ObjectId, Vec<(Vec3, f32)>);

/// Blood on a blade, `at` on it (its own space) and about `reach` round that.
fn bloody(ctx: &mut Context, item: &Item, tool: &HandTool, at: Vec3, reach: f32) {
    const FRESH: Vec3 = Vec3::new(0.2, 0.008, 0.007);
    let Some(end) = item.end else { return };
    let k = ctx.blooded.iter().position(|b| b.0 == end).unwrap_or_else(|| {
        ctx.blooded.push((end, Vec::new()));
        ctx.blooded.len() - 1
    });
    let drips = &mut ctx.blooded[k].1;
    if drips.len() < 24 {
        drips.push((at, reach));
    }
    let drips = drips.clone();
    let (_, mesh, (low, high)) = tool_meshes(tool);
    let mut mesh = moved(mesh, -(low + high) * 0.5);
    for v in &mut mesh.vertices {
        let p = Vec3::from(v.position);
        // smeared along the blade, in streaks
        let wet = drips.iter().map(|&(at, reach)| 1.0 - ((p - at) * Vec3::new(1.0, 1.0, 0.45)).length() / reach).fold(0.0, f32::max);
        let streaks = 0.75 + 0.5 * crate::meshing::noise(p * Vec3::new(90.0, 90.0, 22.0), end.index() as u32);
        let wet = (wet * 2.2 * streaks).clamp(0.0, 1.0);
        v.color = Vec3::from(v.color).lerp(FRESH, wet).to_array();
        v.metallic *= 1.0 - wet;
        v.roughness += (0.18 - v.roughness) * wet;
    }
    ctx.set_look(end, &mesh);
}

fn swing(ctx: &mut Context, item: &Item, tool: &HandTool, dt: f32) {
    let handle = |id: ObjectId| ctx.objects.get(id).and_then(|o| o.body);
    let (Some(hilt), Some(end)) = (handle(item.object), item.end.and_then(handle)) else { return };
    if ctx.passing.iter().any(|p| p.bodies.iter().any(|b| b.0 == end)) {
        return;
    }
    let Some(body) = ctx.world.body(end) else { return };
    let (reach, deep) = match tool.end {
        End::Blade(width) | End::Knife(width) => ((tool.tip - tool.end_from) * 0.5, width * 0.5),
        End::Axe(edge) => (edge * 0.5, (edge * 0.62).clamp(0.09, 0.2) * 0.5),
        _ => return,
    };
    let velocity = |p: Vec3| body.linear_velocity + body.angular_velocity.cross(p - body.position);
    let way = velocity(body.position + body.rotation * Vec3::Z * reach * 0.6);
    let local = body.rotation.inverse() * way;
    let (moving, facing) = (way.length(), local.normalize_or_zero().y);
    let two_edged = matches!(tool.end, End::Blade(_));
    let both = two_edged || matches!(tool.end, End::Knife(_));
    // the edge leading, if it's one of them and not the flat; the point leading; or an edge drawn along
    let stabs = both && moving >= STABS_AT && local.z > 0.65 * moving;
    let chops = !stabs && moving >= CUTS_AT && facing.abs() >= 0.6 && (facing < 0.0 || two_edged);
    let draws = !chops && !stabs && both && local.z.abs() >= DRAWS_AT;
    if !chops && !stabs && !draws {
        // the flat of it or the spine still lands like any other bar
        return thump(ctx, item, tool, dt);
    }
    let holder = (0..ctx.humans.len()).find(|&h| ctx.humans[h].holds(&ctx.world, hilt));
    let own = body.collision_group;
    let someone = |b: BodyHandle| ctx.object_of(b).and_then(|id| ctx.human_of(id)).filter(|&h| Some(h) != holder);
    // how far off the first of someone else is that way, who and where
    let meets = |from: Vec3, to: Vec3, far: f32| {
        let hit = ctx.world.raycast_filtered(from, to, far, |b, _| someone(b).is_some())?;
        Some((hit.distance, someone(hit.body)?, hit.point))
    };
    let along = |i: usize| body.position + body.rotation * Vec3::Z * reach * (i as f32 / 4.0 - 1.0);
    let hands = holder.map_or(0.0, |_| if tool.left_grip.is_some() { 2.0 } else { 1.0 });

    let (lead, speed, victim, point, weight, spent, depth, start, swept) = if chops {
        let lead = deep * facing.signum();
        let edge = [along(0), along(8)].map(|p| p + body.rotation * Vec3::Y * lead);
        // every few centimeters along it: further apart, a forearm across the blade sat between two of
        // these until the edge was inside it, and then the bone it started in stopped it cutting anything
        let met = (0..=32).filter_map(|i| {
            let from = along(0).lerp(along(8), i as f32 / 32.0);
            let v = velocity(from);
            let (gap, victim, point) = meets(from, v.normalize_or_zero(), v.length() * dt * 1.5 + lead.abs() + 0.01)?;
            Some((gap - lead.abs(), v.length(), victim, point))
        });
        let Some((_, speed, victim, point)) = met.min_by(|a, b| a.0.total_cmp(&b.0)) else { return };
        // how heavy the weapon is where it lands, which is lightest at the point, and the arms behind it
        let middle = ctx.world.body(hilt).map_or(body.position, |h| (h.position * h.mass() + body.position * body.mass()) / (h.mass() + body.mass()));
        let length = tool.tip + tool.butt;
        let off = point.distance(middle);
        let weight = tool.mass() / (1.0 + off * off / (length * length / 12.0)) + ARM_BEHIND * hands;
        // how far it gets is worked out from their skin on, by what it meets: the hull stands off the skin
        let through = edge.map(|p| p + velocity(p) * THROUGH / speed.max(0.1));
        let (met, reached, spent) = flesh::blade_reach(ctx, edge, through, 0.5 * weight * speed * speed, holder);
        let swept = [0, 1].map(|i| edge[i].lerp(through[i], reached));
        // the air before the skin isn't depth
        let depth = (reached - met) * edge[1].distance(through[1]);
        (lead, speed, victim, point, weight, spent, depth, edge, swept)
    } else if stabs {
        let ahead = body.rotation * Vec3::Z;
        let Some((gap, victim, point)) = meets(along(8) - ahead * 0.05, ahead, moving * dt * 1.5 + 0.06) else { return };
        let weight = tool.mass() + BODY_BEHIND * hands.min(1.0);
        let depth = (0.5 * weight * moving * moving / (STAB_WORK * deep * 2.0)).min(reach * 2.0);
        let start = [-deep, deep].map(|y| along(8) + body.rotation * Vec3::Y * y + ahead * (gap - 0.05).max(0.0));
        (0.0, moving, victim, point, weight, LIMB.min(depth) * deep * 2.0 * STAB_WORK, depth, start, start.map(|p| p + ahead * depth))
    } else {
        let side = body.rotation * Vec3::Y;
        let sides: &[Vec3] = if two_edged { &[side, -side] } else { &[-side] };
        let touches = sides.iter().copied().flat_map(|to| (0..=8).map(move |i| (to, i)));
        let met = touches.filter_map(|(to, i)| meets(along(i), to, deep + 0.012).map(|(gap, victim, point)| (gap, to, victim, point)));
        let Some((gap, to, victim, point)) = met.min_by(|a, b| a.0.total_cmp(&b.0)) else { return };
        let start = [along(0), along(8)].map(|p| p + to * gap);
        (deep * to.dot(side), 0.0, victim, point, tool.mass(), LIMB * DRAWN * CUT_WORK, DRAWN, start, start.map(|p| p + to * DRAWN))
    };
    let dir = (swept[0] + swept[1] - start[0] - start[1]).normalize_or(way / moving);
    let energy = 0.5 * weight * speed * speed;
    let through = ctx.strike(start, swept, weight * speed * KEEN, holder);

    // on the edge, level with where it met them
    let level = ctx.world.body(end).map_or(0.0, |b| b.to_local(point).z);
    bloody(ctx, item, tool, Vec3::new(0.0, lead, level.clamp(-reach, reach)), 0.07 + depth.min(0.2) * 0.7);

    // it goes on through what it opened instead of bouncing off a body that's whole as far as the solver knows
    let near: Vec<BodyHandle> = ctx.humans[victim].parts.iter().filter_map(|&p| ctx.objects.get(p)?.body).filter(|&b| ctx.world.body(b).is_some_and(|b| b.position.distance(point) < 0.45)).collect();
    let group = if own != 0 { own } else { 0x8000 + (end.index() as u32) };
    // a nick is over in a moment, and mustn't see off the cut that's coming behind it
    let seconds = if depth < 0.02 { 0.04 } else { 0.35 };
    ctx.pass_through(near.into_iter().chain([end, hilt]).collect(), group, seconds);
    let left = if draws { 1.0 } else if through { (1.0 - spent / energy.max(1.0)).max(0.0).sqrt().min(0.9) } else { 0.1 };
    if let Some(body) = ctx.world.body_mut(end) {
        let mass = body.mass();
        body.apply_impulse(-dir * mass * speed * (1.0 - left), point);
    }
}

/// What it takes to break the bone in each segment with something hard and narrow, J, by `anatomy::SEGMENTS`: the skull goes at 14
/// to 70 in the drop tests people quote, ribs at about 100 and a forearm held up to a stick at 40 or so. The others are estimates
/// between those, by how thick the bone is and what lies over it.
const BREAKS_AT: [f32; 16] = [220.0, 160.0, 95.0, 45.0, 240.0, 110.0, 60.0, 95.0, 45.0, 25.0, 240.0, 110.0, 60.0, 95.0, 45.0, 25.0];
/// Slower than this a blunt end only pushes, m/s, and it's this long before the same swing can land again, s.
const LANDS_AT: f32 = 4.0;
const AGAIN: f32 = 0.35;

/// A blunt end landing on someone. What the solver makes of it is right for how it shoves them, but it judges harm by the push,
/// which is little from something light and quick: a mace at 16 m/s brings a hundred joules to a rib and less push than a stumble.
fn thump(ctx: &mut Context, item: &Item, tool: &HandTool, dt: f32) {
    let handle = |id: ObjectId| ctx.objects.get(id).and_then(|o| o.body);
    let (Some(hilt), Some(end)) = (handle(item.object), item.end.or(Some(item.object)).and_then(handle)) else { return };
    let now = ctx.time;
    ctx.thumped.retain(|t| t.1 > now);
    if ctx.thumped.iter().any(|t| t.0 == end) {
        return;
    }
    let Some(body) = ctx.world.body(hilt) else { return };
    // how far what's on the end stands out each way from the line down the middle: a hammer's faces are well off it
    let Some(Shape::Hull(head)) = ctx.world.body(end).map(|b| &b.shape) else { return };
    let out = head.vertices.iter().fold(Vec2::ZERO, |most, p| most.max(p.truncate().abs()));
    let velocity = |p: Vec3| body.linear_velocity + body.angular_velocity.cross(p - body.position);
    // back from the tip, since a body's own space starts at its middle and not at the hand
    let along = |i: usize, off: Vec2| body.to_world(item.tip + off.extend((tool.end_from - tool.tip) * (6 - i) as f32 / 6.0));
    if velocity(along(6, Vec2::ZERO)).length() < LANDS_AT {
        return;
    }
    let holder = (0..ctx.humans.len()).find(|&h| ctx.humans[h].holds(&ctx.world, hilt));
    let someone = |b: BodyHandle| ctx.object_of(b).and_then(|id| Some((id, ctx.human_of(id)?))).filter(|&(_, h)| Some(h) != holder);
    // from all across it as well as down the middle: a pan's rim or one end of a hammer's head is what catches an arm
    let met = (0..63).filter_map(|i| {
        let from = along(i / 9, out * Vec2::new((i % 3) as f32 - 1.0, (i / 3 % 3) as f32 - 1.0));
        let v = velocity(from);
        let way = v.normalize_or_zero();
        let hit = ctx.world.raycast_filtered(from - way * 0.04, way, v.length() * dt * 1.5 + 0.04, |b, _| someone(b).is_some())?;
        let (id, victim) = someone(hit.body)?;
        // only as fast as they close
        let theirs = ctx.world.body(hit.body).map_or(Vec3::ZERO, |b| b.velocity_at(hit.point));
        Some((hit.distance, (v - theirs).dot(way), way, id, victim, hit.point))
    });
    let Some((_, speed, way, id, victim, point)) = met.min_by(|a, b| a.0.total_cmp(&b.0)) else { return };
    if speed < LANDS_AT {
        return;
    }
    let hands = holder.map_or(0.0, |_| if tool.left_grip.is_some() { 2.0 } else { 1.0 });
    // a wrist gives where an edge would bite, so less of the arm's behind it than behind a cut: a third (an estimate)
    let energy = 0.5 * (tool.end_mass + 0.3 * tool.hilt_mass + ARM_BEHIND / 3.0 * hands) * speed * speed;
    let segment = ctx.humans[victim].flesh.pieces.iter().find(|p| p.object == id).map_or(2, |p| p.segment);
    let toughness = ctx.objects.get(id).and_then(|o| o.destructible).map_or(70.0, |d| d.toughness);
    ctx.thumped.push((end, now + AGAIN));
    ctx.play_sound(SoundKind::FleshHit, point, (energy / 120.0).clamp(0.2, 1.2));
    ctx.alarm(AlarmKind::Blow(victim), holder, point);
    // a limb gives once its bone has, and is carried along by the rest of the blow; a head or a trunk takes all of it. The tenth
    // is an estimate, by which a bat breaks a forearm without opening it
    let over = energy / BREAKS_AT[segment];
    let over = if segment >= 4 && over > 1.0 { 1.0 + (over - 1.0) * 0.1 } else { over };
    ctx.damage(id, point, way, toughness * over);
    if energy > BREAKS_AT[segment] {
        let wet = ctx.world.body(end).map_or(0.0, |b| b.to_local(point).z);
        bloody(ctx, item, tool, Vec3::new(0.0, 0.0, wet), 0.05);
    }
}

fn moved(mut mesh: MeshData, by: Vec3) -> MeshData {
    for vertex in &mut mesh.vertices {
        vertex.position = (Vec3::from(vertex.position) + by).to_array();
        vertex.rest = vertex.position;
    }
    mesh
}

/// The handle's mesh, the end's, and the box the end fills, in the item's space.
fn tool_meshes(tool: &HandTool) -> (MeshData, MeshData, (Vec3, Vec3)) {
    if let Some(made) = crate::weapons::meshes(tool) {
        return made;
    }
    let v = Vec3::new;
    let (butt, from, tip) = (-tool.butt, tool.end_from, tool.tip);
    let mut hilt = MeshData::default();
    let mut end = MeshData::default();
    let reach = match tool.end {
        End::Blade(width) | End::Knife(width) => {
            // pommel, leather grip, crossguard, and a blade tapering to its point with a ridge down it
            hilt.append(&tube(v(0.0, 0.0, butt - 0.018), v(0.0, 0.0, butt + 0.012), 0.014, 0.024, 14, STEEL));
            hilt.append(&tube(v(0.0, 0.0, butt + 0.012), v(0.0, 0.0, from - 0.012), 0.014, 0.016, 12, LEATHER));
            hilt.append(&rounded_box(v(-0.008, -width * 1.9, from - 0.012), v(0.008, width * 1.9, from + 0.004), 0.003, STEEL));
            let half = width * 0.5;
            let corners = [
                v(0.0, half, from), v(0.0, -half, from), v(0.0028, 0.0, from), v(-0.0028, 0.0, from),
                v(0.0, half * 0.62, tip - width * 1.6), v(0.0, -half * 0.62, tip - width * 1.6), v(0.0018, 0.0, tip - width * 1.6), v(-0.0018, 0.0, tip - width * 1.6),
                v(0.0, 0.0, tip),
            ];
            if let Some(hull) = Hull::from_points(&corners) {
                end.append(&DentMesh::new(&hull, STEEL, STEEL, 0.03).mesh);
            }
            (v(-0.003, -half, from), v(0.003, half, tip))
        }
        End::Axe(edge) => {
            hilt.append(&tube(v(0.0, 0.0, butt), v(0.0, 0.0, tip + 0.01), 0.018, 0.0155, 12, ASH));
            hilt.append(&tube(v(0.0, 0.0, butt - 0.004), v(0.0, 0.0, butt + 0.03), 0.02, 0.02, 12, STEEL));
            let middle = (from + tip) * 0.5;
            let deep = (edge * 0.62).clamp(0.09, 0.2);
            end.append(&rounded_box(v(-0.017, -0.03, middle - 0.035), v(0.017, 0.028, middle + 0.035), 0.005, STEEL));
            // a cheek flaring out to a curved edge
            let mut corners = vec![v(0.012, -0.02, middle - 0.03), v(-0.012, -0.02, middle - 0.03), v(0.012, -0.02, middle + 0.03), v(-0.012, -0.02, middle + 0.03)];
            for k in 0..9 {
                let a = (k as f32 / 8.0 - 0.5) * 2.0;
                corners.push(v(0.0, -deep * (1.0 - 0.22 * a * a), middle + a * edge * 0.5));
            }
            if let Some(hull) = Hull::from_points(&corners) {
                end.append(&DentMesh::new(&hull, STEEL, STEEL, 0.03).mesh);
            }
            (v(-0.014, -deep, middle - edge * 0.4), v(0.014, 0.028, middle + edge * 0.4))
        }
        End::Lump(across) => {
            hilt.append(&tube(v(0.0, 0.0, butt), v(0.0, 0.0, tip), 0.016, 0.014, 12, ASH));
            let middle = (from + tip) * 0.5;
            let half = across * 0.5;
            if tool.name == "mace" {
                end.append(&tube(v(0.0, 0.0, from), v(0.0, 0.0, tip), half * 0.5, half * 0.45, 14, STEEL));
                for k in 0..7 {
                    let turn = Quat::from_rotation_z(k as f32 * std::f32::consts::TAU / 7.0);
                    let corners = [v(-0.003, 0.01, from), v(0.003, 0.01, from), v(-0.002, half, middle), v(0.002, half, middle), v(-0.003, 0.01, tip), v(0.003, 0.01, tip)].map(|p| turn * p);
                    if let Some(hull) = Hull::from_points(&corners) {
                        end.append(&hull_mesh(&hull, STEEL, STEEL));
                    }
                }
                (v(-half * 0.8, -half * 0.8, from), v(half * 0.8, half * 0.8, tip))
            } else {
                let long = across * 1.1;
                end.append(&rounded_box(v(-half * 0.75, -long, middle - half * 0.75), v(half * 0.75, long, middle + half * 0.75), half * 0.2, STEEL));
                (v(-half * 0.75, -long, middle - half * 0.75), v(half * 0.75, long, middle + half * 0.75))
            }
        }
        End::Bar => {
            let thin = if tool.mass() < 0.5 { 0.004 } else { 0.011 };
            if tool.mass() < 0.5 {
                hilt.append(&tube(v(0.0, 0.0, butt), v(0.0, 0.0, from), 0.013, 0.015, 10, RED_GRIP));
            } else {
                hilt.append(&tube(v(0.0, 0.0, butt), v(0.0, 0.0, from), thin, thin, 8, STEEL));
            }
            end.append(&tube(v(0.0, 0.0, from), v(0.0, 0.0, tip - 0.02), thin, thin, 8, STEEL));
            end.append(&rounded_box(v(-thin, -thin * 0.35, tip - 0.025), v(thin, thin * 0.35, tip), thin * 0.2, STEEL));
            (v(-thin, -thin, from), v(thin, thin, tip))
        }
    };
    (hilt, end, reach)
}

/// A gun's mesh and the box round it. They're built up from what their catalogue entry says: how long
/// they are, how far the muzzle is, whether there's a stock and what the magazine holds.
fn gun_mesh(gun: &Gun) -> (MeshData, Vec3, Vec3) {
    let v = Vec3::new;
    let mut mesh = MeshData::default();
    let muzzle = gun.grip_to_muzzle;
    if let Action::Tool(kind) = gun.action {
        return gadget_mesh(kind, muzzle);
    }
    if let Some(made) = crate::heavy::gun_mesh(gun) {
        return made;
    }
    if gun.round.pins {
        return nailer_mesh(muzzle);
    }
    let bore = (gun.round.caliber * 0.5 + 0.0045).max(0.006);
    let old = gun.round.case.is_none();
    let wooden = old || matches!(gun.name, ".22 rifle" | "7.62x39 rifle" | "7.62x51 bolt rifle");
    let furniture = if wooden { WALNUT } else { POLYMER };
    if !gun.stocked {
        // a pistol: slide, frame, guard and a raked grip with the magazine in it
        mesh.append(&rounded_box(v(-0.013, 0.038, -0.045), v(0.013, 0.07, muzzle), 0.004, GUNMETAL));
        mesh.append(&tube(v(0.0, 0.055, muzzle - 0.01), v(0.0, 0.055, muzzle + 0.004), bore, bore, 14, STEEL));
        mesh.append(&rounded_box(v(-0.012, 0.016, -0.03), v(0.012, 0.04, muzzle - 0.012), 0.003, POLYMER));
        let grip = [v(-0.014, 0.03, -0.04), v(0.014, 0.03, -0.04), v(-0.014, 0.03, 0.016), v(0.014, 0.03, 0.016), v(-0.013, -0.08, -0.062), v(0.013, -0.08, -0.062), v(-0.013, -0.08, -0.008), v(0.013, -0.08, -0.008)];
        if let Some(hull) = Hull::from_points(&grip) {
            mesh.append(&hull_mesh(&hull, POLYMER, POLYMER));
        }
        mesh.append(&rounded_box(v(-0.004, -0.012, 0.014), v(0.004, -0.008, 0.06), 0.001, POLYMER));
        mesh.append(&rounded_box(v(-0.004, -0.012, 0.056), v(0.004, 0.02, 0.061), 0.001, POLYMER));
        mesh.append(&rounded_box(v(-0.002, 0.07, muzzle - 0.016), v(0.002, 0.075, muzzle - 0.008), 0.0005, STEEL));
        return (mesh, v(-0.014, -0.08, -0.06), v(0.014, 0.072, muzzle));
    }
    let back = -(gun.length - muzzle);
    let heavy = gun.mass > 10.0;
    let wide = if heavy { 0.03 } else { 0.021 };
    // barrel, receiver, forend, stock
    mesh.append(&tube(v(0.0, 0.055, 0.12), v(0.0, 0.055, muzzle), bore * 1.5, bore * 1.15, 16, GUNMETAL));
    if heavy {
        mesh.append(&rounded_box(v(-0.03, 0.035, muzzle - 0.07), v(0.03, 0.075, muzzle), 0.008, GUNMETAL));
    }
    mesh.append(&rounded_box(v(-wide, 0.012, -0.1), v(wide, 0.085, 0.16), 0.006, GUNMETAL));
    mesh.append(&rounded_box(v(-wide * 1.05, 0.018, 0.15), v(wide * 1.05, 0.06, muzzle * if old { 0.92 } else { 0.66 }), 0.01, furniture));
    let stock = [v(-0.017, 0.07, -0.09), v(0.017, 0.07, -0.09), v(-0.017, 0.015, -0.09), v(0.017, 0.015, -0.09), v(-0.019, 0.055, back), v(0.019, 0.055, back), v(-0.019, -0.07, back), v(0.019, -0.07, back)];
    if let Some(hull) = Hull::from_points(&stock) {
        mesh.append(&hull_mesh(&hull, furniture, furniture));
    }
    mesh.append(&rounded_box(v(-0.018, -0.072, back - 0.012), v(0.018, 0.056, back + 0.002), 0.004, POLYMER));
    if !wooden || gun.name == "7.62x39 rifle" {
        let grip = [v(-0.014, 0.02, -0.045), v(0.014, 0.02, -0.045), v(-0.014, 0.02, 0.0), v(0.014, 0.02, 0.0), v(-0.013, -0.085, -0.075), v(0.013, -0.085, -0.075), v(-0.013, -0.085, -0.032), v(0.013, -0.085, -0.032)];
        if let Some(hull) = Hull::from_points(&grip) {
            mesh.append(&hull_mesh(&hull, furniture, furniture));
        }
    }
    let shotgun = gun.round.name.starts_with("12 gauge");
    if shotgun {
        // the tube the shells sit in, under the barrel
        mesh.append(&tube(v(0.0, 0.022, 0.15), v(0.0, 0.022, muzzle - 0.05), 0.013, 0.013, 14, GUNMETAL));
    } else if gun.magazine >= 10 {
        let deep = 0.05 + 0.0042 * gun.magazine as f32;
        let lean = if gun.name == "7.62x39 rifle" { 0.06 } else { 0.015 };
        let round = gun.round.case.map_or(0.05, |c| c.1 + 0.014);
        let magazine = [v(-0.011, 0.015, 0.06), v(0.011, 0.015, 0.06), v(-0.011, 0.015, 0.06 + round), v(0.011, 0.015, 0.06 + round), v(-0.011, -deep, 0.06 + lean), v(0.011, -deep, 0.06 + lean), v(-0.011, -deep + 0.015, 0.06 + round + lean), v(0.011, -deep + 0.015, 0.06 + round + lean)];
        if let Some(hull) = Hull::from_points(&magazine) {
            mesh.append(&hull_mesh(&hull, GUNMETAL, GUNMETAL));
        }
    }
    if old {
        // lock, hammer and flint, brass bands and the ramrod
        mesh.append(&rounded_box(v(-0.026, 0.04, -0.06), v(-0.02, 0.068, 0.08), 0.002, STEEL));
        mesh.append(&rounded_box(v(-0.03, 0.06, 0.0), v(-0.022, 0.11, 0.014), 0.002, STEEL));
        mesh.append(&tube(v(0.0, 0.012, 0.2), v(0.0, 0.012, muzzle - 0.05), 0.004, 0.004, 8, ASH));
        for z in [0.45, 0.8] {
            mesh.append(&rounded_box(v(-0.025, 0.014, z), v(0.025, 0.074, z + 0.015), 0.006, BRASS));
        }
    } else if matches!(gun.name, "7.62x51 bolt rifle" | ".50 anti-materiel rifle") {
        // a telescopic sight and a bolt handle
        mesh.append(&tube(v(0.0, 0.125, -0.08), v(0.0, 0.125, 0.2), 0.016, 0.016, 18, GUNMETAL));
        mesh.append(&tube(v(0.0, 0.125, 0.2), v(0.0, 0.125, 0.27), 0.017, 0.027, 18, GUNMETAL));
        mesh.append(&rounded_box(v(-0.008, 0.08, 0.0), v(0.008, 0.112, 0.02), 0.002, GUNMETAL));
        mesh.append(&rounded_box(v(-0.008, 0.08, 0.12), v(0.008, 0.112, 0.14), 0.002, GUNMETAL));
        mesh.append(&tube(v(-0.02, 0.06, -0.05), v(-0.065, 0.035, -0.06), 0.005, 0.009, 10, STEEL));
    } else {
        mesh.append(&rounded_box(v(-0.003, 0.06, muzzle - 0.03), v(0.003, 0.098, muzzle - 0.018), 0.001, GUNMETAL));
        mesh.append(&rounded_box(v(-0.009, 0.085, -0.04), v(0.009, 0.1, -0.02), 0.002, GUNMETAL));
    }
    mesh.append(&rounded_box(v(-0.004, -0.018, 0.0), v(0.004, -0.014, 0.06), 0.001, GUNMETAL));
    mesh.append(&rounded_box(v(-0.004, -0.018, 0.056), v(0.004, 0.014, 0.061), 0.001, GUNMETAL));
    (mesh, v(-wide, -0.03, back), v(wide, 0.085, muzzle))
}

/// A framing nailer: a pistol grip under the piston housing, a nose with the nail track in it, and the coil of nails in
/// a strip magazine slanting down and back from the nose to the rear of the grip.
fn nailer_mesh(muzzle: f32) -> (MeshData, Vec3, Vec3) {
    let v = Vec3::new;
    let mut mesh = MeshData::default();
    // the piston housing, along the top
    // (low enough that the eye, 9 cm over the grip when aiming, sees past it)
    mesh.append(&tube(v(0.0, 0.038, -0.09), v(0.0, 0.038, muzzle - 0.1), 0.028, 0.028, 20, NAILER));
    mesh.append(&tube(v(0.0, 0.038, -0.096), v(0.0, 0.038, -0.088), 0.031, 0.031, 20, GUNMETAL));
    // the nose: a steel guide and the safety contact along it
    mesh.append(&rounded_box(v(-0.022, 0.012, muzzle - 0.12), v(0.022, 0.082, muzzle - 0.04), 0.006, NAILER));
    mesh.append(&tube(v(0.0, 0.055, muzzle - 0.05), v(0.0, 0.055, muzzle), 0.01, 0.008, 12, STEEL));
    mesh.append(&rounded_box(v(-0.004, 0.0, muzzle - 0.06), v(0.004, 0.055, muzzle + 0.004), 0.002, STEEL));
    let grip = [v(-0.017, 0.03, -0.06), v(0.017, 0.03, -0.06), v(-0.017, 0.03, 0.02), v(0.017, 0.03, 0.02), v(-0.016, -0.09, -0.085), v(0.016, -0.09, -0.085), v(-0.016, -0.09, -0.02), v(0.016, -0.09, -0.02)];
    if let Some(hull) = Hull::from_points(&grip) {
        mesh.append(&hull_mesh(&hull, POLYMER, POLYMER));
    }
    // the trigger and its guard
    mesh.append(&rounded_box(v(-0.004, -0.012, 0.018), v(0.004, -0.008, 0.07), 0.001, GUNMETAL));
    mesh.append(&rounded_box(v(-0.004, -0.012, 0.066), v(0.004, 0.025, 0.071), 0.001, GUNMETAL));
    // the magazine: a flat strip of nails at 28 degrees, from under the nose back to the foot of the grip
    let strip = [v(-0.024, 0.0, muzzle - 0.08), v(0.024, 0.0, muzzle - 0.08), v(-0.024, 0.02, muzzle - 0.1), v(0.024, 0.02, muzzle - 0.1), v(-0.024, -0.1, -0.09), v(0.024, -0.1, -0.09), v(-0.024, -0.08, -0.115), v(0.024, -0.08, -0.115)];
    if let Some(hull) = Hull::from_points(&strip) {
        mesh.append(&hull_mesh(&hull, GUNMETAL, GUNMETAL));
    }
    // the exhaust cap and the air hose coupling at the foot of the grip
    mesh.append(&tube(v(0.0, -0.09, -0.07), v(0.0, -0.115, -0.07), 0.012, 0.012, 12, BRASS));
    (mesh, v(-0.05, -0.115, -0.115), v(0.05, 0.12, muzzle))
}

/// A chainsaw: the rear handle at the origin where the right hand goes, a front handle 36 cm ahead of it for the left, the
/// engine's housing between and over them, and a 35 cm bar with its chain going out to `muzzle`.
fn chainsaw_mesh(muzzle: f32) -> (MeshData, Vec3, Vec3) {
    let v = Vec3::new;
    let mut mesh = MeshData::default();
    mesh.append(&rounded_box(v(-0.052, 0.03, -0.07), v(0.052, 0.19, 0.4), 0.02, SAW_ORANGE));
    // handles: the rear one with its throttle, the front one across and under, each on posts
    mesh.append(&tube(v(0.0, 0.0, -0.075), v(0.0, 0.0, 0.07), 0.016, 0.016, 12, POLYMER));
    mesh.append(&tube(v(0.0, 0.0, -0.07), v(0.0, 0.04, -0.075), 0.011, 0.011, 8, POLYMER));
    mesh.append(&tube(v(0.0, 0.0, 0.065), v(0.0, 0.04, 0.05), 0.011, 0.011, 8, POLYMER));
    mesh.append(&rounded_box(v(-0.008, -0.03, 0.012), v(0.008, -0.012, 0.04), 0.003, GUNMETAL));
    mesh.append(&tube(v(-0.055, 0.0, 0.365), v(0.055, 0.0, 0.365), 0.016, 0.016, 12, POLYMER));
    for side in [-0.05, 0.05] {
        mesh.append(&tube(v(side, 0.0, 0.365), v(side, 0.04, 0.36), 0.01, 0.01, 8, POLYMER));
    }
    // the chain brake's guard ahead of the housing's top, and the exhaust and the starter's handle behind
    mesh.append(&rounded_box(v(-0.045, 0.17, 0.37), v(0.045, 0.21, 0.405), 0.006, POLYMER));
    mesh.append(&rounded_box(v(-0.03, 0.06, -0.09), v(0.03, 0.14, -0.065), 0.006, GUNMETAL));
    // the bar, tapering to a round nose, with the chain along its two edges and round the nose
    let bar = [v(-0.005, 0.02, 0.4), v(0.005, 0.02, 0.4), v(-0.005, 0.09, 0.4), v(0.005, 0.09, 0.4), v(-0.005, 0.02, 0.7), v(0.005, 0.02, 0.7), v(-0.005, 0.09, 0.7), v(0.005, 0.09, 0.7), v(-0.005, 0.033, muzzle - 0.012), v(0.005, 0.033, muzzle - 0.012), v(-0.005, 0.077, muzzle - 0.012), v(0.005, 0.077, muzzle - 0.012)];
    if let Some(hull) = Hull::from_points(&bar) {
        mesh.append(&hull_mesh(&hull, STEEL, STEEL));
    }
    for y in [0.0165, 0.0885] {
        mesh.append(&rounded_box(v(-0.0036, y, 0.4), v(0.0036, y + 0.007, 0.715), 0.001, CHAIN));
    }
    mesh.append(&rounded_box(v(-0.0036, 0.03, 0.715), v(0.0036, 0.08, muzzle - 0.005), 0.003, CHAIN));
    // teeth: a tooth every few centimeters standing up from the cutting run
    for k in 0..9 {
        let z = 0.42 + k as f32 * 0.035;
        mesh.append(&rounded_box(v(-0.0045, 0.012, z), v(0.0045, 0.0185, z + 0.012), 0.0012, STEEL));
    }
    (mesh, v(-0.055, 0.02, -0.09), v(0.055, 0.19, muzzle))
}

/// The grab beam and joiner: a pistol's grip under a housing with a lens at the muzzle, a dish round it on the beam and
/// two prongs on the joiner.
fn gadget_mesh(kind: ToolKind, muzzle: f32) -> (MeshData, Vec3, Vec3) {
    let v = Vec3::new;
    if kind == ToolKind::Saw {
        return chainsaw_mesh(muzzle);
    }
    match kind {
        ToolKind::Extinguisher => return crate::weapons::extinguisher_mesh(muzzle),
        ToolKind::Launcher => return crate::heavy::launcher_mesh(muzzle, true),
        ToolKind::Grenade => return crate::heavy::grenade_mesh(),
        ToolKind::Charge => return crate::heavy::charge_mesh(),
        ToolKind::Firebomb => return crate::fire::mesh(),
        _ => {}
    }
    let mut mesh = MeshData::default();
    mesh.append(&rounded_box(v(-0.019, 0.032, -0.05), v(0.019, 0.078, muzzle - 0.03), 0.008, POLYMER));
    mesh.append(&rounded_box(v(-0.021, 0.07, -0.03), v(0.021, 0.086, muzzle - 0.06), 0.004, GUNMETAL));
    let grip = [v(-0.015, 0.034, -0.045), v(0.015, 0.034, -0.045), v(-0.015, 0.034, 0.018), v(0.015, 0.034, 0.018), v(-0.014, -0.085, -0.066), v(0.014, -0.085, -0.066), v(-0.014, -0.085, -0.008), v(0.014, -0.085, -0.008)];
    if let Some(hull) = Hull::from_points(&grip) {
        mesh.append(&hull_mesh(&hull, POLYMER, POLYMER));
    }
    mesh.append(&rounded_box(v(-0.004, -0.012, 0.016), v(0.004, -0.008, 0.062), 0.001, POLYMER));
    let (lens, lens_at) = match kind {
        ToolKind::Beam => {
            // a dish opening out round the lens
            mesh.append(&tube(v(0.0, 0.055, muzzle - 0.05), v(0.0, 0.055, muzzle), 0.026, 0.044, 18, GUNMETAL));
            mesh.append(&tube(v(0.0, 0.055, muzzle - 0.045), v(0.0, 0.055, muzzle - 0.04), 0.03, 0.03, 18, LENS_BLUE));
            (LENS_BLUE, 0.0)
        }
        ToolKind::Joiner => {
            // two prongs, as a clamp's jaws
            for side in [-1.0, 1.0] {
                mesh.append(&rounded_box(v(side * 0.03 - 0.005, 0.04, muzzle - 0.1), v(side * 0.03 + 0.005, 0.07, muzzle), 0.003, STEEL));
            }
            (LENS_AMBER, 0.01)
        }
        _ => unreachable!("they have their own meshes"),
    };
    mesh.append(&tube(v(0.0, 0.055, muzzle - 0.04 + lens_at), v(0.0, 0.055, muzzle - 0.034 + lens_at), 0.017, 0.017, 14, lens));
    (mesh, v(-0.045, -0.085, -0.066), v(0.045, 0.086, muzzle))
}

/// Every gun, hand weapon and tool there is.
pub fn armoury() -> Vec<ItemKind> {
    GUNS.iter().chain(&GADGETS).map(ItemKind::Gun).chain(HAND_TOOLS.iter().map(ItemKind::Tool)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_can_be_drawn_and_weighs_what_it_should() {
        for tool in &HAND_TOOLS {
            let (hilt, end, (min, max)) = tool_meshes(tool);
            assert!(!hilt.indices.is_empty() && !end.indices.is_empty(), "{} has a part missing", tool.name);
            assert!((max - min).min_element() > 0.0, "{} has an end with no size", tool.name);
            assert!((0.05..8.0).contains(&tool.mass()), "{} weighs {}", tool.name, tool.mass());
        }
        for gun in GUNS.iter().chain(&GADGETS) {
            assert!(gun_mesh(gun).0.indices.len() > 100, "{} has hardly anything to it", gun.name);
        }
    }

    /// Whether a tool's still in one piece, and straight, once its head's met a concrete wall at `speed`, m/s, with its handle across the way.
    #[cfg(windows)]
    fn struck_a_wall(name: &str, speed: f32) -> bool {
        let mut whole = false;
        crate::context::tests::with_test_context(|ctx| {
            ctx.world.gravity = Vec3::ZERO;
            // only the head of it meets the wall, and the handle's carried on past the edge
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(0.5, 0.5, 0.12))).with_position(Vec3::new(1.0, 1.0, HAND_TOOLS.iter().find(|t| t.name == name).unwrap().tip)), glengine_render::Material::CONCRETE);
            let tool = HAND_TOOLS.iter().find(|t| t.name == name).unwrap();
            let item = spawn_item(ctx, ItemKind::Tool(tool), Vec3::new(0.3, 1.0, 0.0), Quat::IDENTITY);
            let [hilt, end] = [item.object, item.end.unwrap()].map(|id| ctx.objects.get(id).unwrap().body.unwrap());
            for k in 0..80 {
                // nothing just joined breaks: it's given a moment first, as anything that's been picked up has had
                if k == 40 {
                    for b in [hilt, end] {
                        let body = ctx.world.body_mut(b).unwrap();
                        body.linear_velocity = Vec3::X * speed;
                        body.wake();
                    }
                }
                ctx.time += 1.0 / 60.0;
                ctx.step_physics(1.0 / 60.0);
            }
            whole = ctx.world.body_joints(hilt).iter().filter_map(|&j| ctx.world.joint(j)).any(|j| (j.a, j.b) == (hilt, end));
            let turned = ctx.world.body(hilt).unwrap().rotation.angle_between(ctx.world.body(end).unwrap().rotation);
            assert!(!whole || turned < 0.002, "a {name} is bent {turned} rad after a wall at {speed} m/s");
        });
        whole
    }

    /// Wooden handles snap if they're hit hard enough, and steel doesn't come apart.
    #[cfg(windows)]
    #[test]
    fn a_wooden_handle_snaps_and_a_blade_doesnt() {
        for (name, speed, holds) in [("huge battleaxe", 15.0, true), ("huge battleaxe", 60.0, false), ("sledgehammer", 15.0, true), ("longsword", 60.0, true), ("crowbar", 60.0, true)] {
            assert_eq!(struck_a_wall(name, speed), holds, "a {name} at {speed} m/s");
        }
    }

    /// What a sword did to a person lying on their back, in a shirt, with it laid across them.
    #[cfg(windows)]
    struct Laid {
        cloth_cut: bool,
        skin_cut: bool,
        bleeding: bool,
        /// How deep the wound goes under the skin, mm.
        depth: f32,
        /// How many cuts it took.
        cuts: usize,
    }

    /// A sword, laid across the chest of a person lying on their back, which is the way up it can lie on someone:
    /// edge down (or the flat), with `push` N more on it and drawn along at `draw` m/s if that's not nothing. Gravity
    /// is turned to run the other way so that they can stay standing, held still, and `pushed` is how hard something
    /// is leaning on it, as a hand would, and keeping it from sliding off the round of the chest.
    #[cfg(windows)]
    fn lay_sword(flat: bool, push: f32, draw: f32) -> Laid {
        use glam::Mat3;
        let mut laid = None;
        crate::context::tests::with_test_context(|ctx| {
            ctx.spawn(Body::new_static(Shape::Plane), glengine_render::Material::CONCRETE);
            let h = crate::human::spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
            crate::human::dress(ctx, h, &[crate::cloth::SHIRT]);
            let dt = 1.0 / 60.0;
            for _ in 0..30 {
                ctx.time += dt;
                ctx.step_physics(dt);
            }
            let front = ctx.world.raycast(Vec3::new(0.0, 1.3, 1.0), -Vec3::Z, 2.0).unwrap().point;
            // the blade along the chest, its edge (or its flat) to it, and the hilt past the arm
            let turn = Quat::from_mat3(&if flat { Mat3::from_cols(-Vec3::Z, Vec3::Y, Vec3::X) } else { Mat3::from_cols(-Vec3::Y, -Vec3::Z, Vec3::X) });
            ctx.world.gravity = -Vec3::Z * 9.81;
            let sword = spawn_item(ctx, ItemKind::Tool(&HAND_TOOLS[1]), Vec3::new(-0.5, 1.3, front.z + 0.027), turn);
            let bodies = [sword.end.unwrap(), sword.object].map(|id| ctx.objects.get(id).unwrap().body.unwrap());
            let flesh = |ctx: &Context| (ctx.humans[h].flesh.clothes[0].triangles.len(), ctx.humans[h].flesh.triangles.len());
            let before = flesh(ctx);
            let start = bodies.map(|b| ctx.world.body(b).unwrap().position.x);
            for i in 0..150 {
                ctx.time += dt;
                // held still, as the standing person is, and lying under it
                for k in 0..ctx.humans[h].flesh.pieces.len() {
                    let id = ctx.humans[h].flesh.pieces[k].object;
                    if let Some(b) = ctx.objects.get(id).and_then(|o| o.body).and_then(|b| ctx.world.body_mut(b)) {
                        b.kind = glengine_physics::BodyKind::Static;
                    }
                }
                // a hand eases onto it over a second, each part taking its share
                let share = bodies.map(|b| ctx.world.body(b).unwrap().mass());
                let total = share[0] + share[1];
                let going = bodies.into_iter().zip(share).map(|(b, share)| ctx.world.body(b).unwrap().linear_velocity * share / total).sum::<Vec3>();
                for (body, share) in bodies.into_iter().zip(share) {
                    let body = ctx.world.body_mut(body).unwrap();
                    (body.linear_velocity, body.angular_velocity) = (going, Vec3::ZERO);
                    body.linear_velocity.x = if i > 60 { draw } else { 0.0 };
                    let at = body.position;
                    body.apply_impulse(-Vec3::Z * push * (i as f32 / 60.0).min(1.0) * dt * share / total, at);
                }
                ctx.step_physics(dt);
                // and not slipping along the chest before it is drawn
                if i <= 60 {
                    for (body, x) in bodies.into_iter().zip(start) {
                        ctx.world.body_mut(body).unwrap().position.x = x;
                    }
                }
            }
            let (cloth, skin) = flesh(ctx);
            let f = &ctx.humans[h].flesh;
            laid = Some(Laid {
                cloth_cut: cloth != before.0,
                skin_cut: skin != before.1,
                bleeding: f.vertices.iter().any(|v| v.blood > 0.0),
                // as deep as the edge has got, which under the skin's own thickness is a scratch and opens nothing
                depth: ctx.items.iter().filter_map(|item| item.pressed).map(|p| p.depth).fold(f.deepest_cut(), f32::max) * 1000.0,
                cuts: f.carves.len(),
            });
        });
        laid.unwrap()
    }

    #[cfg(windows)]
    #[test]
    fn a_sword_lying_edge_down_slits_the_shirt_and_scores_the_skin_a_millimetre_or_two() {
        let edge = lay_sword(false, 0.0, 0.0);
        assert!(edge.cloth_cut, "the shirt is whole under the edge");
        assert!(edge.bleeding, "no blood from the cut");
        assert!((0.5..3.0).contains(&edge.depth), "{:.2} mm deep", edge.depth);
        // two and a half seconds on it, rocking a little, is a handful of cuts and not one a frame
        assert!(edge.cuts <= 3, "{} cuts for a sword lying still", edge.cuts);
    }

    #[cfg(windows)]
    #[test]
    fn a_sword_leant_on_or_drawn_across_cuts_deep_and_the_flat_does_not_cut() {
        let leant = lay_sword(false, 100.0, 0.0);
        assert!(leant.cloth_cut && leant.skin_cut && leant.depth > 5.0, "leant on: {:.1} mm deep", leant.depth);
        let drawn = lay_sword(false, 60.0, 0.3);
        assert!(drawn.cloth_cut && drawn.depth > 5.0, "drawn: {:.1} mm deep", drawn.depth);
        let flat = lay_sword(true, 0.0, 0.0);
        assert!(!flat.cloth_cut && !flat.skin_cut && !flat.bleeding && flat.depth == 0.0, "the flat cut: {:.2} mm", flat.depth);
        let flat = lay_sword(true, 50.0, 0.3);
        assert!(!flat.cloth_cut && !flat.skin_cut && flat.depth == 0.0, "the flat, leant on and drawn, cut: {:.2} mm", flat.depth);
    }

    /// What a sword flying edge first across the left forearm of someone standing still did.
    #[cfg(windows)]
    struct Chopped {
        skin_cut: bool,
        bleeding: bool,
        /// How many cuts it opened.
        cuts: usize,
        muscle_cut: bool,
        /// Whether a bone stopped it.
        bone_hit: bool,
    }

    /// A sword flying at `speed` m/s across the left forearm of someone standing still, met `at` m from the
    /// middle of the blade towards its point, and that much lighter there.
    #[cfg(windows)]
    fn chop_forearm(speed: f32, at: f32) -> Chopped {
        chop_with("arming sword", speed, at).0
    }

    /// The same with any tool, which flies edge or face first as it's built to (its edge faces -Y), with the injuries
    /// that were reported.
    #[cfg(windows)]
    fn chop_with(name: &str, speed: f32, at: f32) -> (Chopped, Vec<String>) {
        use glam::Mat3;
        let mut chopped = None;
        crate::context::tests::with_test_context(|ctx| {
            ctx.spawn(Body::new_static(Shape::Plane), glengine_render::Material::CONCRETE);
            let h = crate::human::spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
            let dt = 1.0 / 60.0;
            for _ in 0..30 {
                ctx.time += dt;
                ctx.step_physics(dt);
            }
            let arm = ctx.humans[h].flesh.pieces.iter().find(|p| p.segment == 8).unwrap().object;
            let arm = ctx.world.body(ctx.objects.get(arm).unwrap().body.unwrap()).unwrap().position;
            ctx.world.gravity = Vec3::ZERO;
            // the blade along the arm's way across, its edge leading
            let turn = Quat::from_mat3(&Mat3::from_cols(-Vec3::Y, Vec3::X, Vec3::Z));
            let sword = spawn_item(ctx, ItemKind::Tool(HAND_TOOLS.iter().find(|t| t.name == name).unwrap()), arm + Vec3::X * 0.3, turn);
            let bodies = [sword.end.unwrap(), sword.object].map(|id| ctx.objects.get(id).unwrap().body.unwrap());
            let shift = arm + Vec3::X * 0.3 - ctx.world.body(bodies[0]).unwrap().position;
            for body in bodies {
                let body = ctx.world.body_mut(body).unwrap();
                body.position += Vec3::new(0.0, shift.y, shift.z - at);
                body.linear_velocity = -Vec3::X * speed;
            }
            let before = ctx.humans[h].flesh.triangles.len();
            for _ in 0..30 {
                ctx.time += dt;
                // held still, as the standing person is
                for k in 0..ctx.humans[h].flesh.pieces.len() {
                    let id = ctx.humans[h].flesh.pieces[k].object;
                    if let Some(b) = ctx.objects.get(id).and_then(|o| o.body).and_then(|b| ctx.world.body_mut(b)) {
                        b.kind = glengine_physics::BodyKind::Static;
                    }
                }
                ctx.step_physics(dt);
            }
            let f = &ctx.humans[h].flesh;
            let hurt = |name: &str| ctx.humans[h].is_hurt(name);
            let report = ctx.humans[h].injury_report();
            chopped = Some((Chopped {
                skin_cut: f.triangles.len() != before,
                bleeding: f.vertices.iter().any(|v| v.blood > 0.0),
                cuts: f.carves.len(),
                muscle_cut: hurt("left forearm flexors"),
                bone_hit: !f.notches.is_empty(),
            }, report));
        });
        chopped.unwrap()
    }

    #[cfg(windows)]
    #[test]
    fn a_full_swing_at_a_forearm_reaches_bone_and_a_tap_only_scratches() {
        let swing = chop_forearm(14.0, 0.0);
        assert!(swing.skin_cut && swing.bleeding && swing.muscle_cut && swing.bone_hit, "a full swing: skin {} blood {} muscle {} bone {}", swing.skin_cut, swing.bleeding, swing.muscle_cut, swing.bone_hit);
        let tap = chop_forearm(CUTS_AT + 0.1, 0.3);
        assert!(tap.skin_cut && tap.cuts == 0 && !tap.muscle_cut && !tap.bone_hit, "a tap: skin {} cuts {} muscle {} bone {}", tap.skin_cut, tap.cuts, tap.muscle_cut, tap.bone_hit);
    }

    #[cfg(windows)]
    #[test]
    fn a_cleaver_and_a_machete_swung_cut_a_forearm_through_the_muscle_and_a_bat_swung_does_not_cut_it() {
        for name in ["meat cleaver", "machete"] {
            // flying free, with no arm behind them: a swing of the sword's 14 m/s has 110 J, and these weigh half as much
            let (chop, report) = chop_with(name, 20.0, 0.0);
            assert!(chop.skin_cut && chop.bleeding && chop.muscle_cut, "{name}: skin {} blood {} muscle {}: {report:?}", chop.skin_cut, chop.bleeding, chop.muscle_cut);
        }
        // a bat has no edge: whatever it does to the arm, the skin isn't opened
        let (bat, report) = chop_with("baseball bat", 20.0, 0.0);
        assert!(!bat.skin_cut && !bat.bleeding, "the bat cut: {report:?}");
        assert!(report.iter().any(|r| r.contains("bruise") || r.contains("fractur") || r.contains("broke")), "the bat did nothing: {report:?}");
    }
}
