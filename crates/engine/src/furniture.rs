//! Household dimensions, cavity-average masses, and impact strengths are estimates for representative items.

use crate::fittings::{self, adorn, handle, knob, leg, stuffed};
use crate::meshing::rounded_box;
use crate::context::{Context, Destructible, Failure, Grain, ObjectId};
use crate::structures::freeze;
use glam::{Quat, Vec3};
use glengine_physics::{Body, JointDesc, Shape};
use glengine_render::{Material, MeshData, Surface};
const PINE: Material = Material::new(Vec3::new(0.53, 0.34, 0.19), 0.72, 0.0, Surface::Wood);
const CHIPBOARD: Material = Material::new(Vec3::new(0.56, 0.55, 0.52), 0.86, 0.0, Surface::Plain);
const UPHOLSTERY: Material = Material::new(Vec3::new(0.36, 0.28, 0.25), 0.95, 0.0, Surface::Plain);
const MATTRESS: Material = Material::new(Vec3::new(0.72, 0.7, 0.66), 0.98, 0.0, Surface::Plain);
const CERAMIC: Material = Material::new(Vec3::new(0.91, 0.92, 0.9), 0.18, 0.0, Surface::Plain);
const STEEL: Material = Material::STEEL;
const GLASS: Material = Material::GLASS;
const PLASTIC: Material = Material::new(Vec3::new(0.12, 0.13, 0.14), 0.3, 0.0, Surface::Plain);
const FABRIC: Material = Material::new(Vec3::new(0.43, 0.39, 0.34), 0.98, 0.0, Surface::Plain);

#[derive(Clone, Copy)]
enum Stock {
    Pine,
    Chipboard,
    Upholstery,
    Mattress,
    Ceramic,
    Plastic,
    Steel,
    Glass,
    Fabric,
    Book,
}

impl Stock {
    fn density(self) -> f32 {
        match self {
            Self::Pine => 500.0,
            Self::Chipboard => 650.0,
            Self::Upholstery => 90.0,
            Self::Mattress => 35.0,
            // Hollow sanitary ware is represented by solid boxes at an estimated wall-average density.
            Self::Ceramic => 450.0,
            // Appliance shells are solid collision boxes, so this estimates their thin shell and air cavity together.
            Self::Plastic => 250.0,
            Self::Steel => 7850.0,
            Self::Glass => 2500.0,
            Self::Fabric => 120.0,
            Self::Book => 700.0,
        }
    }
    fn material(self) -> Material {
        match self {
            Self::Pine => PINE,
            Self::Chipboard | Self::Book => CHIPBOARD,
            Self::Upholstery => UPHOLSTERY,
            Self::Mattress => MATTRESS,
            Self::Ceramic => CERAMIC,
            Self::Plastic => PLASTIC,
            Self::Steel => STEEL,
            Self::Glass => GLASS,
            Self::Fabric => FABRIC,
        }
    }
    /// Furniture break values are estimates for common household grades.
    fn destructible(self) -> Destructible {
        match self {
            Self::Glass => return Destructible::tempered_glass(),
            // thin panels over a frame, so they dent far sooner than a car's crash structure
            Self::Steel => return Destructible { toughness: 40.0, failure: Failure::Dent { stiffness: 4000.0, max_depth: 0.1 }, ..Destructible::sheet_steel() },
            _ => {}
        }
        let (toughness, strength, grain, pieces) = match self {
            Self::Pine => (34.0, 30.0e6, Grain::Long, 5),
            Self::Chipboard => (18.0, 8.0e6, Grain::Across, 5),
            Self::Upholstery | Self::Mattress | Self::Fabric => (90.0, 0.0, Grain::None, 4),
            Self::Ceramic => (12.0, 35.0e6, Grain::None, 6),
            Self::Plastic => (26.0, 45.0e6, Grain::None, 5),
            Self::Steel | Self::Glass => unreachable!("handled above"),
            Self::Book => (18.0, 7.0e6, Grain::Across, 4),
        };
        Destructible {
            inner: self.material(),
            toughness,
            failure: Failure::Crumble { pieces },
            min_volume: 0.001,
            strength,
            grain,
        }
    }
}

#[derive(Clone, Copy)]
enum Link {
    Ball(f32),
    Weld(f32),
    Hinge(f32),
    HingeX(f32),
}

#[derive(Clone, Copy)]
struct Part {
    half: Vec3,
    at: Vec3,
    stock: Stock,
    parent: Option<(usize, Link)>,
    fixed: bool,
}

#[derive(Default)]
struct Layout {
    parts: Vec<Part>,
    extra: Vec<(usize, usize, Link)>,
}

impl Layout {
    fn box_part(&mut self, at: Vec3, half: Vec3, stock: Stock, parent: Option<(usize, Link)>) -> usize {
        let index = self.parts.len();
        self.parts.push(Part { half, at, stock, parent, fixed: false });
        index
    }
    fn fixed_part(&mut self, at: Vec3, half: Vec3, stock: Stock) -> usize {
        let index = self.parts.len();
        self.parts.push(Part { half, at, stock, parent: None, fixed: true });
        index
    }
    fn panel(&mut self, at: Vec3, half: Vec3, parent: Option<usize>) -> usize {
        self.box_part(at, half, Stock::Chipboard, parent.map(|p| (p, Link::Weld(1800.0))))
    }
    fn tie(&mut self, a: usize, b: usize, link: Link) {
        self.extra.push((a, b, link));
    }
}

fn join_anchor(child: &Part, parent: &Part) -> Vec3 {
    let (c0, c1) = (child.at - child.half, child.at + child.half);
    let (p0, p1) = (parent.at - parent.half, parent.at + parent.half);
    let lo = c0.max(p0);
    let hi = c1.min(p1);
    Vec3::select(lo.cmple(hi), (lo + hi) * 0.5, child.at.clamp(p0, p1))
}

#[allow(clippy::too_many_arguments)]
fn add_link(ctx: &mut Context, floor: Vec3, turn: Quat, parent_handle: glengine_physics::BodyHandle, child_handle: glengine_physics::BodyHandle, parent: &Part, child: &Part, link: Link) {
    match link {
        Link::Ball(force) => {
            let anchor = floor + turn * join_anchor(child, parent);
            ctx.world.add_joint(parent_handle, child_handle, JointDesc::ball(anchor).damping(0.8).muscle(4.0).breakable(force));
        }
        Link::Weld(force) => {
            let anchor = floor + turn * join_anchor(child, parent);
            ctx.world.add_joint(parent_handle, child_handle, JointDesc::weld(anchor).breakable(force));
        }
        Link::Hinge(force) => {
            let (x, limits) = if child.at.x > 0.0 {
                (child.half.x, (0.0, 1.8))
            } else {
                (-child.half.x, (-1.8, 0.0))
            };
            let anchor = floor + turn * (child.at + Vec3::new(x, 0.0, -child.half.z));
            ctx.world.add_joint(
                parent_handle,
                child_handle,
                JointDesc::hinge(anchor, turn * Vec3::Y).limits(limits.0, limits.1).damping(0.8).breakable(force),
            );
        }
        Link::HingeX(force) => {
            let anchor = floor + turn * (child.at + Vec3::new(0.0, -child.half.y, 0.0));
            ctx.world.add_joint(
                parent_handle,
                child_handle,
                JointDesc::hinge(anchor, turn * Vec3::X).limits(0.0, 1.55).damping(0.8).muscle(4.0).breakable(force),
            );
        }
    }
}

fn build(ctx: &mut Context, floor: Vec3, facing: f32, layout: Layout) -> Vec<ObjectId> {
    let turn = Quat::from_rotation_y(facing);
    let parts = &layout.parts;
    let mut ids = Vec::with_capacity(parts.len());
    let mut handles = Vec::with_capacity(parts.len());
    let mut firm = Vec::new();
    let mut firm_mass = 0.0f32;
    for part in parts {
        let body = if part.fixed {
            Body::new_static(Shape::cuboid(part.half)).with_position(floor + turn * part.at).with_rotation(turn).with_friction(0.75).with_bottom_contacts_only()
        } else {
            Body::new_dynamic(Shape::cuboid(part.half), part.stock.density()).with_position(floor + turn * part.at).with_rotation(turn).with_friction(0.75).with_bottom_contacts_only()
        };
        let id = ctx.spawn_destructible(body, part.stock.material(), part.stock.destructible());
        // nothing in a house has a razor edge: timber's eased, china's cast round and cushions are stuffed
        ctx.round_off(id, match part.stock {
            Stock::Pine => 0.005,
            Stock::Chipboard | Stock::Glass | Stock::Book => 0.002,
            Stock::Upholstery => 0.05,
            Stock::Mattress => 0.06,
            Stock::Ceramic => 0.035,
            Stock::Plastic => 0.01,
            Stock::Steel => 0.008,
            Stock::Fabric => 0.003,
        });
        let seed = ctx.next_seed() as u32;
        match part.stock {
            Stock::Upholstery => ctx.set_look(id, &stuffed(part.half, 0.62, 0.006, part.stock.material(), seed)),
            Stock::Mattress => ctx.set_look(id, &stuffed(part.half, 0.86, 0.003, part.stock.material(), seed)),
            // a duvet, but not a rug
            Stock::Fabric if part.half.y > 0.02 => ctx.set_look(id, &stuffed(part.half * Vec3::new(1.06, 1.1, 1.0), 0.74, 0.016, part.stock.material(), seed)),
            Stock::Pine if part.half.x < 0.05 && part.half.z < 0.05 && part.half.y > 0.2 && part.at.y < 0.5 => ctx.set_look(id, &leg(part.half, part.stock.material())),
            _ => {}
        }
        let handle = ctx.objects.get(id).unwrap().body.unwrap();
        if let Some((parent, link)) = part.parent {
            add_link(ctx, floor, turn, handles[parent], handle, &parts[parent], part, link);
        }
        if !part.fixed && matches!(part.parent, None | Some((_, Link::Weld(_)))) {
            firm.push(handle);
            firm_mass += ctx.world.body(handle).map_or(0.0, |b| b.mass());
        }
        ids.push(id);
        handles.push(handle);
    }
    for &(a, b, link) in &layout.extra {
        add_link(ctx, floor, turn, handles[a], handles[b], &parts[a], &parts[b], link);
    }
    if firm.len() >= 2 {
        // Estimated household assembly thresholds: impacts above 100 J or crush above three times its weight release the
        // welds, and never less than a man stepping up onto it, which puts twice his weight and more on it.
        ctx.world.bind(&firm, 100.0, (firm_mass * 9.81 * 3.0).max(3000.0));
    }
    freeze(ctx, &ids);
    ids
}

fn bed(width: f32) -> Layout {
    let mut l = Layout::default();
    let head = l.box_part(Vec3::new(0.0, 0.15, -0.94), Vec3::new(width * 0.5, 0.04, 0.04), Stock::Pine, None);
    let foot = l.box_part(Vec3::new(0.0, 0.15, 0.94), Vec3::new(width * 0.5, 0.04, 0.04), Stock::Pine, Some((head, Link::Weld(1500.0))));
    let left_rail = l.box_part(Vec3::new(-width * 0.5 + 0.04, 0.15, 0.0), Vec3::new(0.04, 0.04, 0.90), Stock::Pine, Some((head, Link::Weld(1500.0))));
    let right_rail = l.box_part(Vec3::new(width * 0.5 - 0.04, 0.15, 0.0), Vec3::new(0.04, 0.04, 0.90), Stock::Pine, Some((head, Link::Weld(1500.0))));
    l.tie(left_rail, foot, Link::Weld(1500.0));
    l.tie(right_rail, foot, Link::Weld(1500.0));
    for x in [-width * 0.5 + 0.04, width * 0.5 - 0.04] {
        for (rail, z) in [(head, -0.94), (foot, 0.94)] {
            l.box_part(Vec3::new(x, 0.075, z), Vec3::new(0.04, 0.075, 0.04), Stock::Pine, Some((rail, Link::Weld(1200.0))));
        }
    }
    let slats = l.box_part(Vec3::new(0.0, 0.21, 0.0), Vec3::new(width * 0.5 - 0.04, 0.02, 0.86), Stock::Pine, Some((head, Link::Weld(1500.0))));
    l.tie(right_rail, slats, Link::Weld(1500.0));
    let mattress = l.box_part(Vec3::new(0.0, 0.40, 0.0), Vec3::new(width * 0.49, 0.17, 0.86), Stock::Mattress, Some((slats, Link::Weld(900.0))));
    l.box_part(Vec3::new(0.0, 0.63, -0.58), Vec3::new(width * 0.23, 0.06, 0.22), Stock::Upholstery, Some((mattress, Link::Weld(250.0))));
    l.box_part(Vec3::new(0.0, 0.62, 0.25), Vec3::new(width * 0.48, 0.045, 0.48), Stock::Fabric, Some((mattress, Link::Weld(250.0))));
    l
}
/// A 0.9 by 2.0 m pine single bed with slats, mattress, pillow and duvet.
pub fn single_bed(ctx: &mut Context, floor: Vec3, facing: f32) -> Vec<ObjectId> {
    build(ctx, floor, facing, bed(0.9))
}
/// A 1.5 by 2.0 m pine double bed with slats, mattress, pillows and duvet.
pub fn double_bed(ctx: &mut Context, floor: Vec3, facing: f32) -> Vec<ObjectId> {
    build(ctx, floor, facing, bed(1.5))
}

fn wardrobe_parts() -> Layout {
    let mut l = Layout::default();
    let back = l.panel(Vec3::new(0.0, 0.91, -0.28), Vec3::new(0.55, 0.86, 0.012), None);
    let left_side = l.panel(Vec3::new(-0.54, 0.903, 0.0), Vec3::new(0.012, 0.845, 0.28), Some(back));
    let right_side = l.panel(Vec3::new(0.54, 0.903, 0.0), Vec3::new(0.012, 0.845, 0.28), Some(back));
    let top = l.panel(Vec3::new(0.0, 1.76, 0.0), Vec3::new(0.55, 0.012, 0.28), Some(back));
    let bottom = l.panel(Vec3::new(0.0, 0.012, 0.0), Vec3::new(0.55, 0.012, 0.28), Some(back));
    let shelf = l.panel(Vec3::new(0.0, 1.25, 0.0), Vec3::new(0.53, 0.018, 0.26), Some(back));
    for side in [left_side, right_side] {
        l.tie(side, top, Link::Weld(1800.0));
        l.tie(side, bottom, Link::Weld(1800.0));
        l.tie(side, shelf, Link::Weld(1800.0));
    }
    for (x, side) in [(-0.27, left_side), (0.27, right_side)] {
        l.box_part(Vec3::new(x, 0.91, 0.30), Vec3::new(0.265, 0.85, 0.018), Stock::Pine, Some((side, Link::Hinge(3500.0))));
    }
    l
}
/// A 1.1 m wide, 1.8 m tall chipboard wardrobe with two hinged doors.
pub fn wardrobe(ctx: &mut Context, floor: Vec3, facing: f32) -> Vec<ObjectId> {
    let ids = build(ctx, floor, facing, wardrobe_parts());
    // a raised panel and a handle on each door, where they meet
    for (door, side) in [(6, 1.0f32), (7, -1.0)] {
        let mut more = rounded_box(Vec3::new(-0.2, -0.77, 0.01), Vec3::new(0.2, 0.77, 0.024), 0.006, Stock::Pine.material());
        more.append(&handle(Vec3::new(0.235 * side, -0.12, 0.018), Vec3::new(0.235 * side, 0.12, 0.018), Vec3::Z));
        adorn(ctx, ids[door], &more);
    }
    ids
}

fn drawers(width: f32) -> Layout {
    let mut l = Layout::default();
    let back = l.panel(Vec3::new(0.0, 0.55, -0.19), Vec3::new(width * 0.5, 0.53, 0.012), None);
    let left = l.panel(Vec3::new(-width * 0.5 + 0.012, 0.55, 0.0), Vec3::new(0.012, 0.508, 0.19), Some(back));
    let right = l.panel(Vec3::new(width * 0.5 - 0.012, 0.55, 0.0), Vec3::new(0.012, 0.508, 0.19), Some(back));
    let top = l.panel(Vec3::new(0.0, 1.07, 0.0), Vec3::new(width * 0.5, 0.012, 0.19), Some(back));
    let bottom = l.panel(Vec3::new(0.0, 0.012, 0.0), Vec3::new(width * 0.5, 0.012, 0.19), Some(back));
    for side in [left, right] {
        l.tie(side, top, Link::Weld(1800.0));
        l.tie(side, bottom, Link::Weld(1800.0));
    }
    for y in [0.24, 0.57, 0.90] {
        let front = l.box_part(Vec3::new(0.0, y, 0.205), Vec3::new(width * 0.48, 0.14, 0.012), Stock::Chipboard, Some((left, Link::Ball(1000.0))));
        l.tie(right, front, Link::Ball(1000.0));
    }
    l
}
/// A 0.9 m wide, three-drawer chipboard chest.
pub fn chest_of_drawers(ctx: &mut Context, floor: Vec3, facing: f32) -> Vec<ObjectId> {
    let ids = build(ctx, floor, facing, drawers(0.9));
    for &front in &ids[5..8] {
        let mut more = MeshData::default();
        for x in [-0.22, 0.22] {
            more.append(&knob(Vec3::new(x, 0.0, 0.012), Vec3::Z, 0.016, Stock::Pine.material()));
        }
        adorn(ctx, front, &more);
    }
    ids
}
fn table_parts() -> Layout {
    let mut l = Layout::default();
    let top = l.box_part(Vec3::new(0.0, 0.73, 0.0), Vec3::new(0.7, 0.035, 0.4), Stock::Pine, None);
    for (x, z) in [(-0.62, -0.32), (0.62, -0.32), (-0.62, 0.32), (0.62, 0.32)] {
        l.box_part(Vec3::new(x, 0.365, z), Vec3::new(0.045, 0.365, 0.045), Stock::Pine, Some((top, Link::Weld(1800.0))));
    }
    l
}
/// A 1.4 by 0.8 m dining table with a solid pine top and four legs.
pub fn dining_table(ctx: &mut Context, floor: Vec3, facing: f32) -> Vec<ObjectId> {
    build(ctx, floor, facing, table_parts())
}
fn chair_parts() -> Layout {
    let mut l = Layout::default();
    let seat = l.box_part(Vec3::new(0.0, 0.46, 0.0), Vec3::new(0.23, 0.035, 0.23), Stock::Pine, None);
    l.box_part(Vec3::new(0.0, 0.51, 0.0), Vec3::new(0.22, 0.025, 0.22), Stock::Upholstery, Some((seat, Link::Weld(300.0))));
    for x in [-0.19, 0.19] {
        for z in [-0.19, 0.19] {
            l.box_part(Vec3::new(x, 0.23, z), Vec3::new(0.025, 0.23, 0.025), Stock::Pine, Some((seat, Link::Weld(650.0))));
        }
    }
    let back = l.box_part(Vec3::new(0.0, 0.83, -0.19), Vec3::new(0.23, 0.025, 0.025), Stock::Pine, Some((seat, Link::Weld(550.0))));
    l.box_part(Vec3::new(0.0, 0.98, -0.19), Vec3::new(0.2, 0.025, 0.018), Stock::Pine, Some((back, Link::Weld(350.0))));
    l
}
/// A 0.46 m wide pine dining chair with a padded seat and slatted back.
pub fn dining_chair(ctx: &mut Context, floor: Vec3, facing: f32) -> Vec<ObjectId> {
    build(ctx, floor, facing, chair_parts())
}
fn sofa_parts() -> Layout {
    let mut l = Layout::default();
    let base = l.box_part(Vec3::new(0.0, 0.22, 0.0), Vec3::new(0.72, 0.04, 0.22), Stock::Pine, None);
    let back = l.box_part(Vec3::new(0.0, 0.67, -0.36), Vec3::new(0.96, 0.38, 0.08), Stock::Upholstery, Some((base, Link::Weld(1300.0))));
    for x in [-0.88, 0.88] {
        let arm = l.box_part(Vec3::new(x, 0.45, 0.0), Vec3::new(0.12, 0.27, 0.42), Stock::Upholstery, Some((back, Link::Weld(900.0))));
        l.tie(back, arm, Link::Weld(900.0));
    }
    for x in [-0.48, 0.48] {
        l.box_part(Vec3::new(if x < 0.0 { -0.42 } else { 0.42 }, 0.48, 0.04), Vec3::new(0.34, 0.12, 0.32), Stock::Upholstery, Some((base, Link::Weld(300.0))));
    }
    for x in [-0.6, 0.6] {
        for z in [-0.16, 0.16] {
            l.box_part(Vec3::new(x, 0.09, z), Vec3::new(0.03, 0.09, 0.03), Stock::Pine, Some((base, Link::Weld(1800.0))));
        }
    }
    l
}
/// A 2 m sofa with a pine rail, upholstered back and two seat cushions.
pub fn sofa(ctx: &mut Context, floor: Vec3, facing: f32) -> Vec<ObjectId> {
    build(ctx, floor, facing, sofa_parts())
}
fn bookcase_parts() -> Layout {
    let mut l = Layout::default();
    let back = l.panel(Vec3::new(0.0, 0.95, -0.14), Vec3::new(0.45, 0.9, 0.012), None);
    let left = l.panel(Vec3::new(-0.44, 0.95, 0.0), Vec3::new(0.012, 0.9, 0.14), Some(back));
    let right = l.panel(Vec3::new(0.44, 0.95, 0.0), Vec3::new(0.012, 0.9, 0.14), Some(back));
    let mut shelves = Vec::new();
    for y in [0.018, 0.62, 1.2, 1.82] {
        let s = l.panel(Vec3::new(0.0, y, 0.0), Vec3::new(0.43, 0.018, 0.14), Some(back));
        l.tie(left, s, Link::Weld(1800.0));
        l.tie(right, s, Link::Weld(1800.0));
        shelves.push(s);
    }
    for ((x, y), shelf) in [(-0.25, 0.23), (0.0, 0.81), (0.22, 1.39)].into_iter().zip(shelves) {
        l.box_part(Vec3::new(x, y, 0.0), Vec3::new(0.07, 0.17, 0.1), Stock::Book, Some((shelf, Link::Weld(150.0))));
    }
    l
}
/// A 0.9 m wide bookcase with three shelves and three representative books.
pub fn bookcase(ctx: &mut Context, floor: Vec3, facing: f32) -> Vec<ObjectId> {
    build(ctx, floor, facing, bookcase_parts())
}
fn coffee_parts() -> Layout {
    let mut l = Layout::default();
    let top = l.box_part(Vec3::new(0.0, 0.42, 0.0), Vec3::new(0.5, 0.035, 0.275), Stock::Pine, None);
    for (x, z) in [(-0.42, -0.21), (0.42, -0.21), (-0.42, 0.21), (0.42, 0.21)] {
        l.box_part(Vec3::new(x, 0.21, z), Vec3::new(0.035, 0.21, 0.035), Stock::Pine, Some((top, Link::Weld(750.0))));
    }
    l
}
/// A 1.0 by 0.55 m pine coffee table.
pub fn coffee_table(ctx: &mut Context, floor: Vec3, facing: f32) -> Vec<ObjectId> {
    build(ctx, floor, facing, coffee_parts())
}

fn kitchen_parts(sink: bool) -> Layout {
    let mut l = Layout::default();
    let back = l.panel(Vec3::new(0.0, 0.42, -0.27), Vec3::new(0.30, 0.40, 0.012), None);
    let left_side = l.panel(Vec3::new(-0.29, 0.42, 0.0), Vec3::new(0.012, 0.40, 0.27), Some(back));
    let right_side = l.panel(Vec3::new(0.29, 0.42, 0.0), Vec3::new(0.012, 0.40, 0.27), Some(back));
    let bottom = l.panel(Vec3::new(0.0, 0.012, 0.0), Vec3::new(0.278, 0.012, 0.27), Some(back));
    l.tie(left_side, bottom, Link::Weld(1800.0));
    l.tie(right_side, bottom, Link::Weld(1800.0));
    l.box_part(Vec3::new(-0.14, 0.45, 0.285), Vec3::new(0.145, 0.34, 0.018), Stock::Chipboard, Some((left_side, Link::Hinge(3500.0))));
    let top = l.box_part(Vec3::new(0.0, 0.856, 0.0), Vec3::new(0.32, 0.035, 0.30), if sink { Stock::Ceramic } else { Stock::Chipboard }, Some((back, Link::Weld(1800.0))));
    l.tie(left_side, top, Link::Weld(1800.0));
    l.tie(right_side, top, Link::Weld(1800.0));
    if sink {
        l.box_part(Vec3::new(0.0, 0.80, 0.0), Vec3::new(0.19, 0.01, 0.16), Stock::Ceramic, Some((top, Link::Weld(1000.0))));
    }
    l
}
/// A 0.6 m chipboard kitchen base unit with worktop and a hinged door.
pub fn kitchen_unit(ctx: &mut Context, floor: Vec3, facing: f32) -> Vec<ObjectId> {
    let ids = build(ctx, floor, facing, kitchen_parts(false));
    unit_door(ctx, ids[4]);
    ids
}

fn unit_door(ctx: &mut Context, door: ObjectId) {
    adorn(ctx, door, &handle(Vec3::new(0.11, 0.1, 0.018), Vec3::new(0.11, 0.28, 0.018), Vec3::Z));
}
/// A 0.6 m sink base with ceramic inset bowl and hinged door.
pub fn sink_unit(ctx: &mut Context, floor: Vec3, facing: f32) -> Vec<ObjectId> {
    let ids = build(ctx, floor, facing, kitchen_parts(true));
    unit_door(ctx, ids[4]);
    fittings::sink(ctx, ids[5], ids[6]);
    ids
}
fn oven_parts() -> Layout {
    let mut l = Layout::default();
    let body = l.box_part(Vec3::new(0.0, 0.43, -0.272), Vec3::new(0.30, 0.43, 0.0005), Stock::Steel, None);
    let left = l.box_part(Vec3::new(-0.292, 0.43, 0.0), Vec3::new(0.0005, 0.42, 0.264), Stock::Steel, Some((body, Link::Weld(1400.0))));
    let right = l.box_part(Vec3::new(0.292, 0.43, 0.0), Vec3::new(0.0005, 0.42, 0.264), Stock::Steel, Some((body, Link::Weld(1400.0))));
    let bottom = l.box_part(Vec3::new(0.0, 0.008, 0.0), Vec3::new(0.284, 0.0005, 0.264), Stock::Steel, Some((body, Link::Weld(1200.0))));
    let top = l.box_part(Vec3::new(0.0, 0.852, 0.0), Vec3::new(0.284, 0.0005, 0.264), Stock::Steel, Some((body, Link::Weld(1200.0))));
    for side in [left, right] {
        l.tie(side, bottom, Link::Weld(1400.0));
        l.tie(side, top, Link::Weld(1400.0));
    }
    l.box_part(Vec3::new(0.0, 0.25, 0.276), Vec3::new(0.25, 0.18, 0.012), Stock::Glass, Some((body, Link::HingeX(4000.0))));
    for (x, z) in [(-0.15, -0.14), (0.15, -0.14), (-0.15, 0.14), (0.15, 0.14)] {
        l.box_part(Vec3::new(x, 0.878, z), Vec3::new(0.065, 0.018, 0.065), Stock::Steel, Some((top, Link::Weld(300.0))));
    }
    l
}
/// A 60 cm steel oven with hinged glass door and four cast hob rings.
pub fn oven(ctx: &mut Context, floor: Vec3, facing: f32) -> Vec<ObjectId> {
    let ids = build(ctx, floor, facing, oven_parts());
    fittings::oven(ctx, ids[0], ids[5], &ids[6..]);
    ids
}
fn fridge_parts() -> Layout {
    let mut l = Layout::default();
    let body = l.box_part(Vec3::new(0.0, 0.9, -0.279), Vec3::new(0.30, 0.9, 0.001), Stock::Steel, None);
    let left = l.box_part(Vec3::new(-0.299, 0.9, 0.0), Vec3::new(0.001, 0.899, 0.278), Stock::Steel, Some((body, Link::Weld(1200.0))));
    let right = l.box_part(Vec3::new(0.299, 0.9, 0.0), Vec3::new(0.001, 0.899, 0.278), Stock::Steel, Some((body, Link::Weld(1200.0))));
    let bottom = l.box_part(Vec3::new(0.0, 0.001, 0.0), Vec3::new(0.298, 0.001, 0.278), Stock::Steel, Some((body, Link::Weld(1000.0))));
    let top = l.box_part(Vec3::new(0.0, 1.799, 0.0), Vec3::new(0.298, 0.001, 0.278), Stock::Steel, Some((body, Link::Weld(1000.0))));
    l.tie(left, bottom, Link::Weld(1200.0));
    l.tie(right, top, Link::Weld(1200.0));
    for side in [left, right] {
        l.tie(side, bottom, Link::Weld(1200.0));
        l.tie(side, top, Link::Weld(1200.0));
    }
    l.box_part(Vec3::new(0.0, 0.9, 0.286), Vec3::new(0.29, 0.88, 0.008), Stock::Plastic, Some((body, Link::Hinge(3500.0))));
    l
}
/// A 0.6 by 1.8 m refrigerator with a hinged plastic front door.
pub fn fridge(ctx: &mut Context, floor: Vec3, facing: f32) -> Vec<ObjectId> {
    let ids = build(ctx, floor, facing, fridge_parts());
    fittings::fridge_door(ctx, ids[5]);
    ids
}
fn washer_parts() -> Layout {
    let mut l = Layout::default();
    let body = l.box_part(Vec3::new(0.0, 0.43, -0.289), Vec3::new(0.30, 0.43, 0.001), Stock::Steel, None);
    let left = l.box_part(Vec3::new(-0.299, 0.43, 0.0), Vec3::new(0.001, 0.429, 0.288), Stock::Steel, Some((body, Link::Weld(1000.0))));
    let right = l.box_part(Vec3::new(0.299, 0.43, 0.0), Vec3::new(0.001, 0.429, 0.288), Stock::Steel, Some((body, Link::Weld(1000.0))));
    let bottom = l.box_part(Vec3::new(0.0, 0.001, 0.0), Vec3::new(0.298, 0.001, 0.288), Stock::Steel, Some((body, Link::Weld(800.0))));
    let top = l.box_part(Vec3::new(0.0, 0.859, 0.0), Vec3::new(0.298, 0.001, 0.288), Stock::Steel, Some((body, Link::Weld(800.0))));
    l.tie(left, bottom, Link::Weld(1000.0));
    l.tie(right, top, Link::Weld(1000.0));
    for side in [left, right] {
        l.tie(side, bottom, Link::Weld(1000.0));
        l.tie(side, top, Link::Weld(1000.0));
    }
    l.box_part(Vec3::new(0.0, 0.67, 0.296), Vec3::new(0.22, 0.13, 0.004), Stock::Plastic, Some((body, Link::Weld(600.0))));
    l.box_part(Vec3::new(0.0, 0.34, 0.30), Vec3::new(0.18, 0.18, 0.012), Stock::Glass, Some((body, Link::Hinge(3500.0))));
    l
}
/// A 0.6 m wide washing machine with enamelled steel body and plastic control fascia.
pub fn washing_machine(ctx: &mut Context, floor: Vec3, facing: f32) -> Vec<ObjectId> {
    let ids = build(ctx, floor, facing, washer_parts());
    fittings::washer(ctx, ids[5], ids[6]);
    ids
}
fn toilet_parts() -> Layout {
    let mut l = Layout::default();
    let pan = l.box_part(Vec3::new(0.0, 0.22, 0.0), Vec3::new(0.20, 0.22, 0.34), Stock::Ceramic, None);
    l.box_part(Vec3::new(0.0, 0.67, -0.22), Vec3::new(0.19, 0.22, 0.12), Stock::Ceramic, Some((pan, Link::Weld(950.0))));
    l
}
/// A one-piece ceramic toilet pan and cistern, joined at the back.
pub fn toilet(ctx: &mut Context, floor: Vec3, facing: f32) -> Vec<ObjectId> {
    let ids = build(ctx, floor, facing, toilet_parts());
    fittings::toilet(ctx, ids[0], ids[1]);
    ids
}
fn basin_parts() -> Layout {
    let mut l = Layout::default();
    let bowl = l.box_part(Vec3::new(0.0, 0.75, 0.0), Vec3::new(0.275, 0.09, 0.22), Stock::Ceramic, None);
    l.box_part(Vec3::new(0.0, 0.33, -0.02), Vec3::new(0.10, 0.33, 0.10), Stock::Ceramic, Some((bowl, Link::Weld(500.0))));
    l
}
/// A 0.55 m ceramic pedestal basin.
pub fn basin(ctx: &mut Context, floor: Vec3, facing: f32) -> Vec<ObjectId> {
    let ids = build(ctx, floor, facing, basin_parts());
    fittings::basin(ctx, ids[0], ids[1]);
    ids
}
fn bath_parts() -> Layout {
    let mut l = Layout::default();
    let bottom = l.box_part(Vec3::new(0.0, 0.012, 0.0), Vec3::new(0.85, 0.001, 0.35), Stock::Steel, None);
    let front = l.box_part(Vec3::new(0.0, 0.32, 0.348), Vec3::new(0.85, 0.296, 0.002), Stock::Steel, Some((bottom, Link::Weld(1500.0))));
    let back = l.box_part(Vec3::new(0.0, 0.32, -0.348), Vec3::new(0.85, 0.296, 0.002), Stock::Steel, Some((bottom, Link::Weld(1500.0))));
    for x in [-0.848, 0.848] {
        let end = l.box_part(Vec3::new(x, 0.298, 0.0), Vec3::new(0.002, 0.296, 0.346), Stock::Steel, Some((bottom, Link::Weld(900.0))));
        l.tie(front, end, Link::Weld(900.0));
        l.tie(back, end, Link::Weld(900.0));
    }
    l
}
/// A 1.7 by 0.7 m enamelled steel bath.
pub fn bath(ctx: &mut Context, floor: Vec3, facing: f32) -> Vec<ObjectId> {
    build(ctx, floor, facing, bath_parts())
}
fn radiator_parts() -> Layout {
    let mut l = Layout::default();
    l.box_part(Vec3::new(0.0, 0.36, 0.0), Vec3::new(0.50, 0.36, 0.003), Stock::Steel, None);
    l
}
/// A 1.0 by 0.65 m steel panel radiator.
pub fn radiator(ctx: &mut Context, floor: Vec3, facing: f32) -> Vec<ObjectId> {
    build(ctx, floor, facing, radiator_parts())
}
fn tv_parts() -> Layout {
    let mut l = Layout::default();
    let case = l.box_part(Vec3::new(0.0, 0.30, 0.0), Vec3::new(0.5, 0.3, 0.045), Stock::Plastic, None);
    l.box_part(Vec3::new(0.0, 0.30, 0.048), Vec3::new(0.47, 0.27, 0.003), Stock::Glass, Some((case, Link::Weld(300.0))));
    l
}
/// A 1.0 by 0.6 m television with plastic case and tempered glass screen.
pub fn television(ctx: &mut Context, floor: Vec3, facing: f32) -> Vec<ObjectId> {
    build(ctx, floor, facing, tv_parts())
}
fn lamp_parts() -> Layout {
    let mut l = Layout::default();
    let plate = l.fixed_part(Vec3::new(0.0, 2.40, 0.0), Vec3::new(0.12, 0.002, 0.12), Stock::Steel);
    l.box_part(Vec3::new(0.0, 2.25, 0.0), Vec3::new(0.18, 0.06, 0.18), Stock::Plastic, Some((plate, Link::Ball(350.0))));
    l
}
/// An estimated lightweight ceiling shade and steel plate, mounted 2.4 m above the floor datum.
pub fn ceiling_lamp(ctx: &mut Context, floor: Vec3, facing: f32) -> Vec<ObjectId> {
    build(ctx, floor, facing, lamp_parts())
}
/// How thick a rug is, m: thin enough for a door to clear.
pub(crate) const RUG: f32 = 0.007;
fn rug_parts() -> Layout {
    let mut l = Layout::default();
    l.box_part(Vec3::Y * RUG * 0.5, Vec3::new(0.8, RUG * 0.5, 1.15), Stock::Fabric, None);
    l
}
/// A 1.6 by 2.3 m woven rug.
pub fn rug(ctx: &mut Context, floor: Vec3, facing: f32) -> Vec<ObjectId> {
    build(ctx, floor, facing, rug_parts())
}
fn bench_parts() -> Layout {
    let mut l = Layout::default();
    let seat = l.box_part(Vec3::new(0.0, 0.45, 0.0), Vec3::new(0.9, 0.03, 0.22), Stock::Pine, None);
    for x in [-0.78, 0.78] {
        for z in [-0.16, 0.16] {
            l.box_part(Vec3::new(x, 0.21, z), Vec3::new(0.04, 0.21, 0.04), Stock::Pine, Some((seat, Link::Weld(1800.0))));
        }
    }
    l.box_part(Vec3::new(0.0, 0.69, -0.195), Vec3::new(0.9, 0.21, 0.025), Stock::Pine, Some((seat, Link::Weld(1400.0))));
    l
}
/// A 1.8 m wooden pew or bench.
pub(crate) fn bench(ctx: &mut Context, floor: Vec3, facing: f32) -> Vec<ObjectId> {
    build(ctx, floor, facing, bench_parts())
}
fn counter_parts() -> Layout {
    let mut l = Layout::default();
    let back = l.box_part(Vec3::new(0.0, 0.44, -0.31), Vec3::new(0.90, 0.44, 0.02), Stock::Pine, None);
    let left = l.box_part(Vec3::new(-0.88, 0.44, 0.01), Vec3::new(0.02, 0.44, 0.30), Stock::Pine, Some((back, Link::Weld(1800.0))));
    let right = l.box_part(Vec3::new(0.88, 0.44, 0.01), Vec3::new(0.02, 0.44, 0.30), Stock::Pine, Some((back, Link::Weld(1800.0))));
    let shelf = l.box_part(Vec3::new(0.0, 0.44, 0.01), Vec3::new(0.86, 0.02, 0.30), Stock::Pine, Some((back, Link::Weld(1800.0))));
    l.tie(left, shelf, Link::Weld(1800.0));
    l.tie(right, shelf, Link::Weld(1800.0));
    let top = l.box_part(Vec3::new(0.0, 0.91, 0.01), Vec3::new(0.92, 0.03, 0.35), Stock::Pine, Some((back, Link::Weld(2000.0))));
    l.tie(left, top, Link::Weld(2000.0));
    l.tie(right, top, Link::Weld(2000.0));
    l
}
/// A 1.8 m shop counter, bar, or workbench.
pub(crate) fn counter(ctx: &mut Context, floor: Vec3, facing: f32) -> Vec<ObjectId> {
    build(ctx, floor, facing, counter_parts())
}
fn crate_parts() -> Layout {
    const HALF: f32 = 0.24;
    const THICK: f32 = 0.0075;
    const BATTEN: f32 = 0.017;
    const TOP: f32 = 0.453;
    // What the nails at one end of a board hold. A 50 mm wire nail in pine takes 300 to 500 N pulled straight out and
    // about twice that across (estimates); a blow's force is spread over a whole physics step here, so it's set
    // at one nail's worth.
    const NAILS: f32 = 400.0;
    let v = Vec3::new;
    let mut l = Layout::default();
    let across = [-0.1875, -0.0625, 0.0625, 0.1875];
    // four boards across the bottom, a batten stood in each corner on the outer two, then the walls nailed to
    // the battens from outside: the ends first, the sides between them
    let bottom = across.map(|z| l.box_part(v(0.0, THICK, z), v(HALF, THICK, 0.052), Stock::Pine, None));
    let inset = HALF - 2.0 * THICK - BATTEN;
    let corners = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)];
    let battens = corners.map(|(x, z): (f32, f32)| {
        let under = bottom[if z < 0.0 { 0 } else { 3 }];
        l.box_part(v(x * inset, 0.234, z * inset), v(BATTEN, 0.219, BATTEN), Stock::Pine, Some((under, Link::Weld(NAILS))))
    });
    for course in 0..4 {
        let y = 0.0675 + 0.111 * course as f32;
        for (z, pair) in [(-1.0, [0, 1]), (1.0, [2, 3])] {
            let board = l.box_part(v(0.0, y, z * (HALF - THICK)), v(HALF, 0.0525, THICK), Stock::Pine, Some((battens[pair[0]], Link::Weld(NAILS))));
            l.tie(board, battens[pair[1]], Link::Weld(NAILS));
        }
        for (x, pair) in [(-1.0, [0, 2]), (1.0, [1, 3])] {
            let board = l.box_part(v(x * (HALF - THICK), y, 0.0), v(THICK, 0.0525, HALF - 2.0 * THICK), Stock::Pine, Some((battens[pair[0]], Link::Weld(NAILS))));
            l.tie(board, battens[pair[1]], Link::Weld(NAILS));
        }
    }
    // the lid: boards across two cleats, its outer boards tacked down to the battens so it can be prised off
    let cleats = [-0.12, 0.12].map(|x| l.box_part(v(x, TOP - 0.015, 0.0), v(0.02, 0.015, 0.2), Stock::Pine, None));
    for (i, z) in across.into_iter().enumerate() {
        let board = l.box_part(v(0.0, TOP + THICK, z), v(HALF, THICK, 0.052), Stock::Pine, Some((cleats[0], Link::Weld(NAILS))));
        l.tie(board, cleats[1], Link::Weld(NAILS));
        if i == 0 || i == 3 {
            for batten in if i == 0 { [0, 1] } else { [2, 3] } {
                l.tie(board, battens[batten], Link::Weld(NAILS * 0.5));
            }
        }
    }
    l
}
/// A hollow 0.48 m pine storage crate made from boards, corner battens and a cleated lid.
pub fn crate_box(ctx: &mut Context, floor: Vec3, facing: f32) -> Vec<ObjectId> {
    build(ctx, floor, facing, crate_parts())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn catalog() -> Vec<(&'static str, Layout, (f32, f32))> {
        vec![
            ("single bed", bed(0.9), (20.0, 180.0)),
            ("double bed", bed(1.5), (30.0, 250.0)),
            ("wardrobe", wardrobe_parts(), (35.0, 250.0)),
            ("chest", drawers(0.9), (15.0, 150.0)),
            ("table", table_parts(), (10.0, 100.0)),
            ("chair", chair_parts(), (3.0, 35.0)),
            ("sofa", sofa_parts(), (15.0, 120.0)),
            ("bookcase", bookcase_parts(), (15.0, 150.0)),
            ("coffee table", coffee_parts(), (4.0, 45.0)),
            ("kitchen unit", kitchen_parts(false), (12.0, 100.0)),
            ("sink unit", kitchen_parts(true), (20.0, 130.0)),
            ("oven", oven_parts(), (15.0, 120.0)),
            ("fridge", fridge_parts(), (15.0, 120.0)),
            ("washing machine", washer_parts(), (20.0, 100.0)),
            ("toilet", toilet_parts(), (15.0, 80.0)),
            ("basin", basin_parts(), (12.0, 70.0)),
            ("bath", bath_parts(), (15.0, 150.0)),
            ("radiator", radiator_parts(), (8.0, 80.0)),
            ("television", tv_parts(), (5.0, 80.0)),
            ("lamp", lamp_parts(), (0.2, 8.0)),
            ("rug", rug_parts(), (0.5, 15.0)),
            ("bench", bench_parts(), (10.0, 100.0)),
            ("counter", counter_parts(), (20.0, 160.0)),
            ("crate", crate_parts(), (6.0, 11.0)),
        ]
    }
    #[test]
    fn layouts_are_grounded_unoverlapped_and_have_household_mass() {
        for (name, layout, (min_mass, max_mass)) in catalog() {
            let parts = &layout.parts;
            assert!(parts.len() <= 32, "{name} has too many bodies");
            let mass: f32 = parts.iter().map(|p| 8.0 * p.half.x * p.half.y * p.half.z * p.stock.density()).sum();
            assert!((min_mass..=max_mass).contains(&mass), "{name} mass {mass} kg");
            for (i, a) in parts.iter().enumerate() {
                assert!(a.at.y - a.half.y >= -0.005, "{name} part {i} below floor");
                for (j, b) in parts.iter().enumerate().skip(i + 1) {
                    if a.parent.is_some_and(|(p, _)| p == j) || b.parent.is_some_and(|(p, _)| p == i) {
                        continue;
                    }
                    let overlap = (a.half + b.half - (a.at - b.at).abs()).min_element();
                    assert!(overlap <= 0.005, "{name} parts {i} and {j} overlap by {overlap} m");
                }
            }
        }
    }

    /// A crate stood at `floor` and woken, then left for `seconds` after `then` has had its way with it: how far
    /// its worst board has got from where it was nailed, going by the first bottom board, m.
    #[cfg(windows)]
    fn crate_after(floor: Vec3, seconds: f32, then: impl FnOnce(&mut Context)) -> f32 {
        let mut worst = 0.0f32;
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.world = glengine_physics::World::new();
            ctx.seed = 1;
            ctx.spawn(Body::new_static(Shape::Plane), glengine_render::Material::CONCRETE);
            let ids = crate_box(ctx, floor, 0.0);
            let handles: Vec<_> = ids.iter().map(|&id| ctx.objects.get(id).unwrap().body.unwrap()).collect();
            let from_first = |ctx: &Context| -> Vec<Vec3> {
                let first = ctx.world.body(handles[0]).map(|b| (b.position, b.rotation));
                handles.iter().map(|&h| match (first, ctx.world.body(h)) {
                    (Some((at, turn)), Some(b)) => turn.inverse() * (b.position - at),
                    _ => Vec3::splat(f32::MAX),
                }).collect()
            };
            let nailed = from_first(ctx);
            for &h in &handles {
                ctx.world.body_mut(h).unwrap().wake();
            }
            then(ctx);
            for _ in 0..(seconds * 60.0) as usize {
                ctx.step_physics(1.0 / 60.0);
            }
            worst = from_first(ctx).iter().zip(&nailed).map(|(now, was)| now.distance(*was)).fold(0.0, f32::max);
        });
        worst
    }

    /// A crate a 5 kg hammer head at 20 m/s has knocked boards off: what's still nailed together comes to rest. The
    /// boards pressed against each other by the nails holding them used to rattle at 0.4 m/s with no end, and all 28
    /// parts left were still awake 6 s later.
    #[cfg(windows)]
    #[test]
    fn a_smashed_crate_comes_to_rest() {
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.world = glengine_physics::World::new();
            ctx.seed = 1;
            ctx.spawn(Body::new_static(Shape::Plane), glengine_render::Material::CONCRETE);
            let ids = crate_box(ctx, Vec3::ZERO, 0.0);
            let handles: Vec<_> = ids.iter().map(|&id| ctx.objects.get(id).unwrap().body.unwrap()).collect();
            let built: Vec<Vec3> = handles.iter().map(|&h| ctx.world.body(h).unwrap().position).collect();
            for &h in &handles {
                ctx.world.body_mut(h).unwrap().wake();
            }
            let head = Body::new_dynamic(Shape::sphere(0.0534), 7850.0).with_position(Vec3::new(0.6, 0.25, 0.0)).with_velocity(Vec3::NEG_X * 20.0);
            ctx.spawn(head, glengine_render::Material::STEEL);
            for _ in 0..180 {
                ctx.step_physics(1.0 / 60.0);
            }
            let awake = handles.iter().filter(|&&h| ctx.world.body(h).is_some_and(|b| !b.is_sleeping())).count();
            let knocked = handles.iter().zip(&built).filter(|&(&h, &at)| ctx.world.body(h).is_some_and(|b| b.position.distance(at) > 0.05)).count();
            println!("a crate smashed at 20 m/s: {knocked} of its {} parts knocked from their places, {awake} awake 3 s later", handles.len());
            assert!(knocked > 0, "the hammer knocked nothing out of place");
            assert_eq!(awake, 0, "{awake} of the crate's parts still awake 3 s after it was smashed");
        });
    }
    #[cfg(windows)]
    #[test]
    fn a_crate_survives_a_meter_drop_and_a_man_on_its_lid_but_not_a_hammer() {
        let dropped = crate_after(Vec3::Y, 2.0, |_| {});
        assert!(dropped < 0.01, "a meter's drop moved a board {dropped} m");
        let stood_on = crate_after(Vec3::ZERO, 2.0, |ctx| {
            // 80 kg on a foot's width
            let weight = Body::new_dynamic(Shape::cuboid(Vec3::new(0.15, 0.1, 0.05)), 80.0 / (0.3 * 0.2 * 0.1)).with_position(Vec3::new(0.0, 0.57, 0.0));
            ctx.spawn(weight, glengine_render::Material::STEEL);
        });
        assert!(stood_on < 0.01, "80 kg on the lid moved a board {stood_on} m");
        let struck = crate_after(Vec3::ZERO, 2.0, |ctx| {
            let head = Body::new_dynamic(Shape::sphere(0.0534), 7850.0).with_position(Vec3::new(0.6, 0.25, 0.0)).with_velocity(Vec3::NEG_X * 12.0);
            ctx.spawn(head, glengine_render::Material::STEEL);
        });
        assert!(struck > 0.05, "a 5 kg hammer head at 12 m/s left it whole: {struck} m");
    }

    #[cfg(windows)]
    #[test]
    fn every_piece_stays_together_and_upright_when_woken() {
        type Builder = fn(&mut Context, Vec3, f32) -> Vec<ObjectId>;
        let items: [(&str, Builder); 24] = [
            ("single bed", single_bed),
            ("double bed", double_bed),
            ("wardrobe", wardrobe),
            ("chest", chest_of_drawers),
            ("table", dining_table),
            ("chair", dining_chair),
            ("sofa", sofa),
            ("bookcase", bookcase),
            ("coffee table", coffee_table),
            ("kitchen unit", kitchen_unit),
            ("sink unit", sink_unit),
            ("oven", oven),
            ("fridge", fridge),
            ("washing machine", washing_machine),
            ("toilet", toilet),
            ("basin", basin),
            ("bath", bath),
            ("radiator", radiator),
            ("television", television),
            ("lamp", ceiling_lamp),
            ("rug", rug),
            ("bench", bench),
            ("counter", counter),
            ("crate", crate_box),
        ];
        crate::context::tests::with_test_context(|ctx| {
            let mut failures = Vec::new();
            for (name, spawn) in items {
                for facing in [0.0f32, 1.1] {
                    ctx.clear();
                    ctx.world = glengine_physics::World::new();
                    ctx.seed = 1;
                    ctx.spawn(Body::new_static(Shape::Plane), glengine_render::Material::CONCRETE);
                    let ids = spawn(ctx, Vec3::ZERO, facing);
                    let handles: Vec<_> = ids.iter().map(|&id| ctx.objects.get(id).unwrap().body.unwrap()).collect();
                    let initial: Vec<_> = handles
                        .iter()
                        .map(|&h| {
                            let b = ctx.world.body(h).unwrap();
                            (b.position, b.rotation)
                        })
                        .collect();
                    let (root_p0, root_r0) = initial[0];
                    for &h in &handles {
                        if let Some(b) = ctx.world.body_mut(h) {
                            b.wake();
                        }
                    }
                    for _ in 0..240 {
                        ctx.step_physics(1.0 / 60.0);
                    }
                    let broken = ctx.world.take_broken_joints();
                    let mut item_errs = Vec::new();
                    if !broken.is_empty() {
                        item_errs.push(format!("{} joints broke", broken.len()));
                    }
                    let Some(root_b) = ctx.world.body(handles[0]) else {
                        failures.push(format!("{name} (facing {facing}): root body gone"));
                        continue;
                    };
                    let (root_p, root_r) = (root_b.position, root_b.rotation);
                    let root_tilt = root_r.angle_between(root_r0).to_degrees();
                    let root_drop = root_p0.y - root_p.y;
                    if root_tilt > 2.0 || root_drop > 0.005 {
                        item_errs.push(format!("root moved/fell (tilt {root_tilt:.2} deg, drop {:.1} mm)", root_drop * 1000.0));
                    }
                    for (i, (&h, &(p0, r0))) in handles.iter().zip(&initial).enumerate() {
                        let Some(b) = ctx.world.body(h) else {
                            item_errs.push(format!("part {i} destroyed/missing"));
                            continue;
                        };
                        let rel0 = root_r0.inverse() * (p0 - root_p0);
                        let rel = root_r.inverse() * (b.position - root_p);
                        let d_mm = rel.distance(rel0) * 1000.0;
                        let q0 = root_r0.inverse() * r0;
                        let q = root_r.inverse() * b.rotation;
                        let ang_deg = q.angle_between(q0).to_degrees();
                        if d_mm > 5.0 || ang_deg > 2.0 {
                            item_errs.push(format!("part {i} shifted {d_mm:.1} mm, {ang_deg:.2} deg"));
                        }
                    }
                    if !item_errs.is_empty() {
                        failures.push(format!("{name} (facing {facing}): {}", item_errs.join("; ")));
                    }
                }
            }
            assert!(failures.is_empty(), "furniture failed:\n{}", failures.join("\n"));
        });
    }

    #[cfg(windows)]
    #[test]
    fn doors_open_under_1000n_push_and_heavy_drop_breaks_bed_and_chest() {
        type Builder = fn(&mut Context, Vec3, f32) -> Vec<ObjectId>;
        let doors: [(&str, Builder, usize, Vec3); 7] = [
            ("wardrobe left", wardrobe, 6, Vec3::new(0.22, 0.0, 0.0)),
            ("wardrobe right", wardrobe, 7, Vec3::new(-0.22, 0.0, 0.0)),
            ("kitchen unit", kitchen_unit, 4, Vec3::new(0.11, 0.0, 0.0)),
            ("sink unit", sink_unit, 4, Vec3::new(0.11, 0.0, 0.0)),
            ("oven", oven, 5, Vec3::new(0.0, 0.14, 0.0)),
            ("fridge", fridge, 5, Vec3::new(0.24, 0.0, 0.0)),
            ("washing machine", washing_machine, 6, Vec3::new(0.14, 0.0, 0.0)),
        ];
        crate::context::tests::with_test_context(|ctx| {
            let dt = 1.0 / 60.0;
            for (name, spawn, door_idx, local_push) in doors {
                ctx.clear();
                ctx.world = glengine_physics::World::new();
                ctx.seed = 1;
                ctx.spawn(Body::new_static(Shape::Plane), glengine_render::Material::CONCRETE);
                let ids = spawn(ctx, Vec3::ZERO, 0.0);
                let root = ctx.objects.get(ids[0]).unwrap().body.unwrap();
                let door = ctx.objects.get(ids[door_idx]).unwrap().body.unwrap();
                let joints_before = ctx.world.body_joints(door).len();
                let rel0 = ctx.world.body(root).unwrap().rotation.inverse() * ctx.world.body(door).unwrap().rotation;
                for _ in 0..6 {
                    let b = ctx.world.body_mut(door).unwrap();
                    b.wake();
                    let at = b.to_world(local_push);
                    b.apply_force_at(Vec3::Z * 1000.0, at);
                    ctx.step_physics(dt);
                }
                for _ in 0..12 {
                    ctx.step_physics(dt);
                }
                let door_body = ctx.world.body(door).expect("door destroyed");
                let root_body = ctx.world.body(root).expect("root destroyed");
                assert_eq!(ctx.world.body_joints(door).len(), joints_before, "{name} hinge tore off");
                let rel = root_body.rotation.inverse() * door_body.rotation;
                let swung = rel.angle_between(rel0);
                assert!(swung > 0.4, "{name} only opened {swung:.2} rad");
            }

            let drops: [(&str, Builder, f32); 2] = [
                ("double bed", double_bed, 0.57),
                ("chest of drawers", chest_of_drawers, 1.064),
            ];
            for (name, spawn, top_y) in drops {
                ctx.clear();
                ctx.world = glengine_physics::World::new();
                ctx.seed = 1;
                ctx.spawn(Body::new_static(Shape::Plane), glengine_render::Material::CONCRETE);
                let ids = spawn(ctx, Vec3::ZERO, 0.0);
                let initial_joints = ctx.world.joints().count();
                let weight = Body::new_dynamic(Shape::cuboid(Vec3::splat(0.1)), 30.0 / 0.008)
                    .with_position(Vec3::new(0.0, top_y + 1.1, 0.0));
                ctx.spawn(weight, glengine_render::Material::STEEL);
                for _ in 0..90 {
                    ctx.step_physics(dt);
                }
                let broken_joints = ctx.world.joints().count() < initial_joints;
                let broken_part = ids.iter().any(|&id| ctx.objects.get(id).is_none());
                assert!(broken_joints || broken_part, "30 kg drop from 1 m broke nothing on {name}");
            }
        });
    }
}
