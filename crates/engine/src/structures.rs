use crate::context::{Context, Destructible, Failure, Grain, ObjectId};
use crate::fixtures::{front_door, front_door_mesh};
use crate::meshing::{box_face, hull_mesh, masonry_mesh as unit_mesh};
use glam::{Quat, Vec2, Vec3};
use glengine_physics::{Body, Hull, JointDesc, Rng, Shape};
use glengine_render::{Material, MeshData, Surface};
use glengine_physics::HashMap;
use std::sync::Arc;

pub const BRICK: Material = Material::new(Vec3::new(0.42, 0.17, 0.11), 0.92, 0.0, Surface::Brick);

// UK standard brick, 10 mm mortar joints
const BRICK_HALF: Vec3 = Vec3::new(0.1075, 0.0325, 0.05125);
const COURSE: f32 = 0.075;
const BRICK_PITCH: f32 = 0.225;

/// Stretcher-bond wall of individual bricks glued with `mortar` on a concrete footing. Mortar is
/// much weaker than brick, so walls come apart along the joints before bricks crack.
pub fn brick_wall(ctx: &mut Context, base: Vec3, length: f32, height: f32, facing: f32, mortar: Mortar) -> Vec<ObjectId> {
    let turn = Quat::from_rotation_y(facing);
    let at = |x: f32, y: f32| base + turn * Vec3::new(x, y, 0.0);

    let footing = Body::new_static(Shape::cuboid(Vec3::new(length * 0.5 + 0.1, 0.1, 0.18)))
        .with_position(at(0.0, -0.1))
        .with_rotation(turn);
    let footing = ctx.spawn(footing, Material::CONCRETE);
    let footing_body = ctx.objects.get(footing).unwrap().body.unwrap();

    let bricks_per_course = (length / BRICK_PITCH).floor().max(1.0) as usize;
    let courses = (height / COURSE).round().max(1.0) as usize;
    let half_length = bricks_per_course as f32 * BRICK_PITCH * 0.5;

    let (course_height, depth) = (BRICK_HALF.y * 2.0, BRICK_HALF.z * 2.0);
    let mut placed = Vec::new();
    let mut below: Vec<(f32, f32, glengine_physics::BodyHandle)> = Vec::new();
    for course in 0..courses {
        let y = COURSE * (course as f32 + 0.5);
        // alternate courses start with a half brick so the vertical joints don't line up
        let mut spans = Vec::new();
        let mut x = -half_length;
        if course % 2 == 1 {
            spans.push((x, x + BRICK_PITCH * 0.5));
            x += BRICK_PITCH * 0.5;
        }
        while x + BRICK_PITCH <= half_length + 1e-4 {
            spans.push((x, x + BRICK_PITCH));
            x += BRICK_PITCH;
        }
        if half_length - x > 0.05 {
            spans.push((x, half_length));
        }

        let mut row = Vec::new();
        let mut previous: Option<glengine_physics::BodyHandle> = None;
        for (x0, x1) in spans {
            // the body fills its slot; the brick itself is drawn 10 mm short with mortar round it
            let slot = Vec3::new((x1 - x0) * 0.5, COURSE * 0.5, BRICK_HALF.z);
            let body = Body::new_dynamic(Shape::cuboid(slot), 1900.0)
                .with_position(at((x0 + x1) * 0.5, y))
                .with_rotation(turn)
                .with_friction(0.8);
            // bedded below always, above unless it's the top course, and at the ends unless it's
            // the end of the wall
            let bedded = [previous.is_some(), x1 < half_length - 1e-3, true, course + 1 < courses, false, false];
            let id = ctx.spawn_masonry(body, BRICK, Destructible { inner: BRICK.broken(), ..Destructible::brick() }, mortar.material(), bedded);
            let handle = ctx.objects.get(id).unwrap().body.unwrap();

            if let Some(left) = previous {
                ctx.world.add_joint(left, handle, mortar.joint(at(x0, y), turn * Vec3::X, course_height, depth));
            }
            if course == 0 {
                ctx.world.add_joint(footing_body, handle, mortar.joint(at((x0 + x1) * 0.5, 0.0), Vec3::Y, x1 - x0, depth));
            }
            for &(b0, b1, under) in &below {
                let (lo, hi) = (x0.max(b0), x1.min(b1));
                if hi - lo > 0.02 {
                    ctx.world.add_joint(under, handle, mortar.joint(at((lo + hi) * 0.5, y - COURSE * 0.5), Vec3::Y, hi - lo, depth));
                }
            }
            previous = Some(handle);
            row.push((x0, x1, handle));
            placed.push(id);
        }
        below = row;
    }
    freeze(ctx, &placed);
    bond(ctx, &placed);
    placed
}

/// Joules a blow on bonded masonry needs before it cuts anything loose: a sledgehammer swing is
/// more than this, a floorboard or a stumbling person falling on a wall well under it. A guess.
const BONDED_BLOW: f32 = 500.0;

/// Makes one stiff thing of each run of `ids` held together by mortar or nails (see
/// `World::bind_bonded`), so a wall of many small joints doesn't bow like a spring.
pub(crate) fn bond(ctx: &mut Context, ids: &[ObjectId]) {
    let bodies: Vec<_> = ids.iter().filter_map(|&id| ctx.objects.get(id)?.body).collect();
    ctx.world.bind_bonded(&bodies, BONDED_BLOW);
}

/// As `bond`, taking in the masonry `ids` are tied into (see `World::bind_bonded_into`): a house's frame and the
/// stone it's built in stand as one stiff thing.
pub(crate) fn bond_into(ctx: &mut Context, ids: &[ObjectId]) {
    let bodies: Vec<_> = ids.iter().filter_map(|&id| ctx.objects.get(id)?.body).collect();
    ctx.world.bind_bonded_into(&bodies, BONDED_BLOW);
}

/// Puts freshly built masonry to sleep. Intact stonework is effectively rigid, so it stays
/// frozen until something reaches it, rather than sagging and trembling under its own weight.
pub(crate) fn freeze(ctx: &mut Context, ids: &[ObjectId]) {
    for &id in ids {
        if let Some(body) = ctx.objects.get(id).and_then(|o| o.body).and_then(|b| ctx.world.body_mut(b)) {
            if body.is_dynamic() {
                body.sleep();
            }
        }
    }
}

/// Window: a static frame holding a 6 mm pane of `glass` (`Destructible::glass` or `tempered_glass`).
pub fn glass_window(ctx: &mut Context, center: Vec3, width: f32, height: f32, facing: f32, glass: Destructible) -> ObjectId {
    let turn = Quat::from_rotation_y(facing);
    let frame = 0.05;
    let bar = |ctx: &mut Context, offset: Vec3, half: Vec3| {
        let body = Body::new_static(Shape::cuboid(half)).with_position(center + turn * offset).with_rotation(turn);
        ctx.spawn(body, Material::WOOD);
    };
    let (hw, hh) = (width * 0.5, height * 0.5);
    bar(ctx, Vec3::new(0.0, hh + frame * 0.5, 0.0), Vec3::new(hw + frame, frame * 0.5, 0.04));
    bar(ctx, Vec3::new(0.0, -hh - frame * 0.5, 0.0), Vec3::new(hw + frame, frame * 0.5, 0.04));
    bar(ctx, Vec3::new(-hw - frame * 0.5, 0.0, 0.0), Vec3::new(frame * 0.5, hh, 0.04));
    bar(ctx, Vec3::new(hw + frame * 0.5, 0.0, 0.0), Vec3::new(frame * 0.5, hh, 0.04));

    let pane = Body::new_static(Shape::cuboid(Vec3::new(hw, hh, 0.003)))
        .with_position(center)
        .with_rotation(turn)
        .with_density(2500.0)
        .with_friction(0.4);
    ctx.spawn_destructible(pane, Material::GLASS, glass)
}

/// Mortar between bricks or stones.
#[derive(Clone, Copy, Debug)]
pub struct Mortar {
    /// Tensile bond strength, Pa.
    pub bond: f32,
    pub color: Vec3,
}

impl Mortar {
    /// Traditional lime mortar, as in old Somerset stone cottages. Tests on lime and lime-cement
    /// masonry give 0.1 to 1.2 MPa in bending, and plain lime really sits near the bottom of that. But a
    /// blow here lands all in one step, harder than a real one spread over milliseconds, and at 0.1 three
    /// cannonballs and a rocket shook about a hundred stones loose that nothing had touched (98 to 131
    /// over three goes). At this it's 4 to 12, and the stones themselves are still three times as strong.
    pub const LIME: Mortar = Mortar { bond: 1.8e6, color: Vec3::new(0.74, 0.7, 0.62) };
    /// Modern cement-lime mortar for brickwork.
    pub const CEMENT: Mortar = Mortar { bond: 3.2e6, color: Vec3::new(0.55, 0.55, 0.53) };

    /// The same mortar in worse shape: `condition` 1 is sound, around 0.5 is old pointing that's
    /// crumbling at the face, 0 is dust. There's no good data tying this to age in years, so it's a
    /// judgment call per building.
    pub fn weathered(self, condition: f32) -> Mortar {
        Mortar { bond: self.bond * condition.clamp(0.0, 1.0), ..self }
    }

    fn material(self) -> Material {
        Material::new(self.color * 0.8, 1.0, 0.0, Surface::Broken)
    }

    /// A joint bonding a `width` x `depth` face, with `normal` pointing from the first body to the
    /// second. It pulls or shears apart at bond x area. Weight pressing down on it never breaks it
    /// (mortar is many times stronger in compression).
    ///
    /// The bond is a pin at the middle of the face, and the units bear on each other by contact,
    /// which is what really holds masonry up: a wall stands by its weight resting on the edges of
    /// its beds, and mortar adds next to nothing in bending. Rigid welds made every wall a web of
    /// closed loops whose locked-in twisting grew until joints snapped on their own.
    pub fn joint(self, anchor: Vec3, normal: Vec3, width: f32, depth: f32) -> JointDesc {
        let mut joint = JointDesc::ball(anchor)
            .breakable(self.bond * width * depth)
            .bearing(normal, width.min(depth))
            .breakable_gap(0.012)
            .tolerates(0.018);
        joint.collide_connected = true;
        joint
    }
}

/// Length of a bar's segments, m. The solver can't hold a long chain of slender welds up: a 2 m
/// bar in 8 pieces droops by a meter under its own weight, in 4 by 7 cm.
const BAR_SEGMENT: f32 = 0.5;

/// Bar or beam from `from` to `to` as a chain of short rigid segments, `section` being its half
/// width and half height. Segments are welded with `metal.weld`, so the bar bends, necks and tears
/// where the load is worst. Nothing holds the ends; weld the first segment to whatever carries it.
pub fn metal_bar(ctx: &mut Context, from: Vec3, to: Vec3, section: Vec2, metal: Metal) -> Vec<ObjectId> {
    let axis = to - from;
    let turn = Quat::from_rotation_arc(Vec3::X, axis.normalize());
    let pieces = (axis.length() / BAR_SEGMENT).round().max(1.0) as usize;
    let step = axis / pieces as f32;

    let mut placed = Vec::new();
    let mut previous = None;
    for i in 0..pieces {
        let start = from + step * i as f32;
        let body = Body::new_dynamic(Shape::cuboid(Vec3::new(step.length() * 0.5, section.x, section.y)), metal.density)
            .with_position(start + step * 0.5)
            .with_rotation(turn);
        let id = ctx.spawn(body, metal.material);
        let handle = ctx.objects.get(id).unwrap().body.unwrap();
        if let Some(before) = previous {
            ctx.world.add_joint(before, handle, metal.weld(start, section));
        }
        previous = Some(handle);
        placed.push(id);
    }
    freeze(ctx, &placed);
    placed
}

/// Iron or steel for `metal_bar`.
#[derive(Clone, Copy, Debug)]
pub struct Metal {
    /// Stress at which it starts to flow, Pa. For brittle metal, the stress it snaps at.
    pub yield_strength: f32,
    /// Rotation, radians, a weld between segments bends through before it tears. Zero for metal
    /// that snaps without bending.
    pub ductility: f32,
    /// kg/m³.
    pub density: f32,
    pub material: Material,
}

impl Metal {
    /// Structural mild steel: yields at 250 MPa and bends a long way before it necks through.
    pub const MILD_STEEL: Metal = Metal { yield_strength: 250e6, ductility: 1.0, density: 7850.0, material: Material::STEEL };
    /// Fibrous and slag-streaked, so it tears sooner than steel.
    pub const WROUGHT_IRON: Metal =
        Metal { yield_strength: 200e6, ductility: 0.5, density: 7700.0, material: Material::new(Vec3::new(0.3, 0.29, 0.28), 0.6, 1.0, Surface::Metal) };
    /// Grey cast iron: no yield range to speak of, it snaps at its tensile strength.
    pub const CAST_IRON: Metal =
        Metal { yield_strength: 200e6, ductility: 0.0, density: 7200.0, material: Material::new(Vec3::new(0.16, 0.16, 0.17), 0.7, 1.0, Surface::Metal) };

    /// A weld across a bar's `section` (half width, half height). The torque it yields at is the
    /// yield strength times the plastic section modulus b·h²/4, taken about the weaker axis, and it
    /// pulls apart at yield strength times area.
    pub fn weld(self, anchor: Vec3, section: Vec2) -> JointDesc {
        let (width, depth) = (section.max_element() * 2.0, section.min_element() * 2.0);
        JointDesc::weld(anchor)
            .breakable(self.yield_strength * width * depth)
            .plastic(self.yield_strength * width * depth * depth / 4.0, self.ductility)
    }
}

/// Somerset building stones for `stone_cottage`.
pub const HAM_STONE: Material = Material::new(Vec3::new(0.6, 0.43, 0.24), 0.9, 0.0, Surface::Stone);
pub const BLUE_LIAS: Material = Material::new(Vec3::new(0.42, 0.44, 0.43), 0.85, 0.0, Surface::Stone);
pub const RED_SANDSTONE: Material = Material::new(Vec3::new(0.46, 0.26, 0.19), 0.9, 0.0, Surface::Stone);
const SLATE: Material = Material::new(Vec3::new(0.17, 0.18, 0.2), 0.55, 0.0, Surface::Slate);
const OAK: Material = Material::new(Vec3::new(0.3, 0.2, 0.12), 0.75, 0.0, Surface::Wood);
const PAINTED_WOOD: Material = Material::new(Vec3::new(0.85, 0.85, 0.82), 0.6, 0.0, Surface::Plain);

const COTTAGE_WIDTH: f32 = 7.2;
const COTTAGE_DEPTH: f32 = 5.0;
const WALL_THICKNESS: f32 = 0.5;
const EAVES: f32 = 4.4;
const ROOF_PITCH: f32 = 40.0;
const RAFTER_SPACING: f32 = 0.6;
const ROOF_FRAME_GROUP: u32 = 31;
/// Rafter depth plus slate thickness: how far the roof surface sits above the line the rafters rest on.
const ROOF_BUILD_UP: f32 = 0.19;
/// Pegged oak joints, roughly. Far stronger than the mortar, so roofs come down with the walls.
const PEGGED_FORCE: f32 = 8000.0;

/// The dimensions and openings of a masonry building. `openings_per_wall` is front, back, left,
/// right when viewed in the building's own frame.
#[derive(Clone, Debug)]
pub struct Plan {
    pub width: f32,
    pub depth: f32,
    pub storeys: usize,
    pub eaves: f32,
    pub roof_pitch: f32,
    pub openings_per_wall: [usize; 4],
    pub openings: [Vec<Opening>; 4],
    pub stone: Material,
    pub mortar: Mortar,
    pub gable_ends_stone: bool,
    pub stone_span: Vec2,
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Footing,
    Stone,
    Lintel,
    Frame,
    Pane,
    Door,
}

/// An axis-aligned box in the cottage's own frame: x along the front, y up, z out of the front.
struct Block {
    min: Vec3,
    max: Vec3,
    part: Part,
    gable_cut: bool,
}

struct MasonryLayout {
    blocks: Vec<Block>,
    contacts: Vec<(usize, usize, Vec3, Vec3, f32, f32)>,
    bedded: Vec<[bool; 6]>,
    piers: Vec<f32>,
    rng: Rng,
    eaves: f32,
    ridge: f32,
    rise: f32,
    foot: f32,
    half_width: f32,
}

/// A door or window hole in a wall, in that wall's along-the-wall coordinate.
#[derive(Clone, Copy, Debug)]
pub struct Opening {
    pub from: f32,
    pub to: f32,
    pub sill: f32,
    pub head: f32,
    pub door: bool,
}

/// A two-storey rubble-stone cottage in the Somerset style: lime-mortared walls of `stone`, a
/// timber lintel over every opening, glazed windows, a hinged oak door, a chimney stack on the
/// left gable and a slate roof on tied oak rafters.
///
/// Every stone is its own body, mortared to whatever it touches with `mortar`, so a hit breaks
/// joints and stones where the loads actually go and the rest of the building feels it.
pub fn stone_cottage(ctx: &mut Context, base: Vec3, facing: f32, stone: Material, mortar: Mortar, seed: u64) -> Vec<ObjectId> {
    masonry_building(ctx, base, facing, &Plan {
        width: COTTAGE_WIDTH,
        depth: COTTAGE_DEPTH,
        storeys: 2,
        eaves: EAVES,
        roof_pitch: ROOF_PITCH,
        openings_per_wall: [5, 2, 0, 0],
        openings: [
            vec![
                Opening { from: -0.45, to: 0.45, sill: 0.0, head: 2.0, door: true },
                Opening { from: -2.6, to: -1.6, sill: 0.9, head: 2.0, door: false },
                Opening { from: 1.6, to: 2.6, sill: 0.9, head: 2.0, door: false },
                Opening { from: -2.55, to: -1.65, sill: 3.0, head: 3.9, door: false },
                Opening { from: 1.65, to: 2.55, sill: 3.0, head: 3.9, door: false },
            ],
            vec![
                Opening { from: 1.0, to: 2.0, sill: 0.9, head: 2.0, door: false },
                Opening { from: -1.95, to: -1.05, sill: 3.0, head: 3.9, door: false },
            ],
            Vec::new(),
            Vec::new(),
        ],
        stone,
        mortar,
        gable_ends_stone: true,
        stone_span: Vec2::new(0.3, 0.55),
    }, seed)
}

fn masonry_layout(plan: &Plan, seed: u64) -> MasonryLayout {
    let mut rng = Rng::new(seed);
    let (half_width, half_depth) = (plan.width * 0.5, plan.depth * 0.5);
    let foot = half_depth - WALL_THICKNESS * 0.5;
    let rise = foot * plan.roof_pitch.to_radians().tan();

    let mut beds = vec![0.0];
    while beds[beds.len() - 1] < plan.eaves + rise + 1.2 {
        let next = beds[beds.len() - 1] + (rng.range(0.18, 0.3) * 50.0).round() / 50.0;
        beds.push(next);
    }
    let nearest_bed = |y: f32| beds.iter().copied().min_by(|a, b| (a - y).abs().total_cmp(&(b - y).abs())).unwrap();
    let eaves = nearest_bed(plan.eaves);
    let ridge = eaves + rise;
    let opening = |center: f32, width: f32, sill: f32, head: f32, door: bool| Opening {
        from: center - width * 0.5,
        to: center + width * 0.5,
        sill: nearest_bed(sill),
        head: nearest_bed(head),
        door,
    };
    let wall_openings = |count: usize, half: f32, wall: usize| {
        if count == 0 {
            return Vec::new();
        }
        if !plan.openings[wall].is_empty() {
            return plan.openings[wall]
                .iter()
                .map(|o| Opening { sill: nearest_bed(o.sill), head: nearest_bed(o.head), ..*o })
                .collect();
        }
        let floor = plan.eaves / plan.storeys.max(1) as f32;
        let span_half = (half - WALL_THICKNESS - 0.35).max(0.6);
        let (ground_count, upper_count) = if plan.storeys > 1 { (count.div_ceil(2), count / 2) } else { (count, 0) };
        let mut result = Vec::with_capacity(count);
        let mut add_floor = |n: usize, upper: bool| {
            if n == 0 {
                return;
            }
            let spacing = span_half * 2.0 / n as f32;
            let max_win_w = (spacing - 0.5).max(0.6);
            let win_w = (spacing * 0.52).clamp(0.75, 1.4).min(max_win_w);
            let y0 = if upper { floor + 0.65 } else { 0.8 };
            let y1 = if upper { (floor * 2.0 - 0.35).min(plan.eaves - 0.4) } else { 2.05f32.min(plan.eaves - 0.4) };
            for k in 0..n {
                let across = (k as f32 + 0.5) / n as f32 * span_half * 2.0 - span_half;
                let door = wall == 0 && !upper && ((n <= 2 && k == 0) || (n == 3 && k == 1) || (n >= 4 && k % 2 == 0));
                let w = if door { 0.9f32.min(max_win_w) } else { win_w };
                result.push(opening(across, w, if door { 0.0 } else { y0 }, y1, door));
            }
        };
        add_floor(ground_count, false);
        add_floor(upper_count, true);
        result
    };
    let front = wall_openings(plan.openings_per_wall[0], half_width, 0);
    let back = wall_openings(plan.openings_per_wall[1], half_width, 1);
    let left = wall_openings(plan.openings_per_wall[2], half_depth, 2);
    let right = wall_openings(plan.openings_per_wall[3], half_depth, 3);

    let mut blocks = Vec::new();
    for z_out in [half_depth, -half_depth] {
        let openings: &[Opening] = if z_out > 0.0 { &front } else { &back };
        let z_in = z_out - WALL_THICKNESS * z_out.signum();
        let (z0, z1) = (z_in.min(z_out), z_in.max(z_out));
        let span = |course: usize, y: f32| {
            let inset = if course.is_multiple_of(2) { 0.0 } else { WALL_THICKNESS };
            (y <= eaves + 1e-3).then_some((-half_width + inset, half_width - inset))
        };
        lay_wall(&mut blocks, &mut rng, &beds, openings, plan.stone_span, span, false, eaves, ridge, |a0, a1, y0, y1| {
            (Vec3::new(a0, y0, z0), Vec3::new(a1, y1, z1))
        });
        add_joinery(&mut blocks, openings, (z0 + z1) * 0.5, Vec3::new);
    }
    for x_out in [-half_width, half_width] {
        let x_in = x_out - WALL_THICKNESS * x_out.signum();
        let (x0, x1) = (x_in.min(x_out), x_in.max(x_out));
        let chimney = x_out < 0.0;
        let openings: &[Opening] = if chimney { &left } else { &right };
        let span = |course: usize, y: f32| {
            if y <= eaves + 1e-3 {
                let inset = if course.is_multiple_of(2) { WALL_THICKNESS } else { 0.0 };
                return Some((-half_depth + inset, half_depth - inset));
            }
            if !plan.gable_ends_stone {
                return None;
            }
            // The gable is cut at the roof line; only the chimney continues above the ridge.
            let half = foot * (1.0 - (y - eaves - ROOF_BUILD_UP) / rise);
            if half > 0.15 {
                Some((-half, half))
            } else if chimney && y <= ridge + 1.0 {
                Some((-0.4, 0.4))
            } else {
                None
            }
        };
        lay_wall(&mut blocks, &mut rng, &beds, openings, plan.stone_span, span, plan.gable_ends_stone, eaves, ridge, |a0, a1, y0, y1| {
            (Vec3::new(x0, y0, a0), Vec3::new(x1, y1, a1))
        });
        add_joinery(&mut blocks, openings, (x0 + x1) * 0.5, |a0, y, depth| Vec3::new(depth, y, a0));
    }
    for z in [half_depth - WALL_THICKNESS, -half_depth] {
        blocks.push(Block { min: Vec3::new(-half_width, -0.2, z), max: Vec3::new(half_width, 0.0, z + WALL_THICKNESS), part: Part::Footing, gable_cut: false });
    }
    for x in [-half_width, half_width - WALL_THICKNESS] {
        let z = half_depth - WALL_THICKNESS;
        blocks.push(Block { min: Vec3::new(x, -0.2, -z), max: Vec3::new(x + WALL_THICKNESS, 0.0, z), part: Part::Footing, gable_cut: false });
    }

    let mut piers = Vec::new();
    if plan.width > 11.0 && half_depth > WALL_THICKNESS + 0.6 {
        let pier_count = if plan.width > 17.0 { 2 } else { 1 };
        let pier_half_w = 0.20;
        let pier_depth = 0.20;
        let clear = |cx: f32, chosen: &[f32]| {
            cx.abs() <= half_width - WALL_THICKNESS - 0.5
                && !front.iter().chain(&back).any(|o| o.from - 0.25 <= cx + pier_half_w && o.to + 0.25 >= cx - pier_half_w)
                && chosen.iter().all(|&p| (p - cx).abs() >= 1.5)
        };
        for p in 0..pier_count {
            let target = -half_width + plan.width * (p as f32 + 1.0) / (pier_count + 1) as f32;
            let Some(px) = [0.0, 0.4, -0.4, 0.8, -0.8, 1.2, -1.2, 1.6, -1.6, 2.0, -2.0]
                .into_iter()
                .map(|off| target + off)
                .find(|&cx| clear(cx, &piers))
            else {
                continue;
            };
            piers.push(px);
            let z_ranges = [
                (half_depth - WALL_THICKNESS - pier_depth, half_depth - WALL_THICKNESS),
                (-half_depth + WALL_THICKNESS, -half_depth + WALL_THICKNESS + pier_depth),
            ];
            for (z0, z1) in z_ranges {
                blocks.push(Block { min: Vec3::new(px - pier_half_w, -0.2, z0), max: Vec3::new(px + pier_half_w, 0.0, z1), part: Part::Footing, gable_cut: false });
                for course in beds.windows(2) {
                    if course[1] <= eaves + 1e-3 {
                        blocks.push(Block {
                            min: Vec3::new(px - pier_half_w, course[0], z0),
                            max: Vec3::new(px + pier_half_w, course[1], z1),
                            part: Part::Stone,
                            gable_cut: false,
                        });
                    }
                }
            }
        }
    }

    const CELL: f32 = 0.6;
    let eps = 0.01;
    let cells_of = |min: Vec3, max: Vec3| {
        let lo = ((min - Vec3::splat(eps)) / CELL).floor().as_ivec3();
        let hi = ((max + Vec3::splat(eps)) / CELL).floor().as_ivec3();
        (lo.x..=hi.x, lo.y..=hi.y, lo.z..=hi.z)
    };
    let mut grid: HashMap<(i32, i32, i32), Vec<usize>> = HashMap::with_capacity_and_hasher(blocks.len() * 2, Default::default());
    for (i, block) in blocks.iter().enumerate() {
        let (xr, yr, zr) = cells_of(block.min, block.max);
        for cx in xr {
            for cy in yr.clone() {
                for cz in zr.clone() {
                    grid.entry((cx, cy, cz)).or_default().push(i);
                }
            }
        }
    }
    let mut contacts = Vec::new();
    let mut bedded = vec![[false; 6]; blocks.len()];
    let mut seen = vec![0usize; blocks.len()];
    for i in 0..blocks.len() {
        let stamp = i + 1;
        let (xr, yr, zr) = cells_of(blocks[i].min, blocks[i].max);
        for cx in xr {
            for cy in yr.clone() {
                for cz in zr.clone() {
                    let Some(bucket) = grid.get(&(cx, cy, cz)) else { continue };
                    for &j in bucket {
                        if j <= i || seen[j] == stamp {
                            continue;
                        }
                        seen[j] = stamp;
                        if let Some((normal, center, width, depth)) = shared_face((blocks[i].min, blocks[i].max), (blocks[j].min, blocks[j].max)) {
                            bedded[i][box_face(normal)] = true;
                            bedded[j][box_face(-normal)] = true;
                            contacts.push((i, j, normal, center, width, depth));
                        }
                    }
                }
            }
        }
    }
    MasonryLayout { blocks, contacts, bedded, piers, rng, eaves, ridge, rise, foot, half_width }
}

fn block_shape(block: &Block, layout: &MasonryLayout, gap: f32) -> (Hull, Vec3) {
    let size = block.max - block.min;
    let center = (block.min + block.max) * 0.5;
    if block.gable_cut {
        let normal = Vec3::new(0.0, 1.0, center.z.signum() * layout.rise / layout.foot);
        let corners = [
            Vec3::new(block.min.x, block.min.y, block.min.z), Vec3::new(block.min.x, block.min.y, block.max.z),
            Vec3::new(block.min.x, block.max.y, block.min.z), Vec3::new(block.min.x, block.max.y, block.max.z),
            Vec3::new(block.max.x, block.min.y, block.min.z), Vec3::new(block.max.x, block.min.y, block.max.z),
            Vec3::new(block.max.x, block.max.y, block.min.z), Vec3::new(block.max.x, block.max.y, block.max.z),
        ];
        let cut_plane = layout.eaves + layout.rise;
        let limits = corners.iter().map(|p| normal.dot(*p)).fold((f32::MAX, f32::MIN), |(lo, hi), value| (lo.min(value), hi.max(value)));
        if limits.0 < cut_plane && limits.1 > cut_plane {
            let points = clipped_box_points(block.min, block.max, normal, cut_plane);
            let relative: Vec<Vec3> = points.iter().map(|p| *p - center).collect();
            if let Some(raw) = Hull::from_points(&relative) {
                let (hull, offset) = raw.centered();
                return (hull, center + offset);
            }
        }
    }
    (Hull::cuboid(size * 0.5 - Vec3::splat(gap).min(size * 0.25)), center)
}

/// A two-storey or taller rubble-stone building, with its openings and roof chosen by `plan`.
pub fn masonry_building(ctx: &mut Context, base: Vec3, facing: f32, plan: &Plan, seed: u64) -> Vec<ObjectId> {
    let mut layout = masonry_layout(plan, seed);
    let (eaves, ridge, rise, foot, half_width) = (layout.eaves, layout.ridge, layout.rise, layout.foot, layout.half_width);
    let turn = Quat::from_rotation_y(facing);
    let to_world = |p: Vec3| base + turn * p;

    let mut ids = Vec::with_capacity(layout.blocks.len());
    let mut bodies = Vec::with_capacity(layout.blocks.len());
    for (index, block) in layout.blocks.iter().enumerate() {
        let size = block.max - block.min;
        // stones and lintels fill their slots and are drawn with their mortar; joinery leaves a hair
        let gap = match block.part {
            Part::Footing | Part::Stone | Part::Lintel => 0.0,
            Part::Frame | Part::Pane => 0.002,
            Part::Door => 0.01,
        };
        let (hull, local_at) = block_shape(block, &layout, gap);
        let shape = Shape::Hull(Arc::new(hull));
        let at = to_world(local_at);
        let dynamic = |density: f32| Body::new_dynamic(shape.clone(), density).with_position(at).with_rotation(turn).with_friction(0.8);
        // stones break like brick does, scaled up by the size of their face
        let face = size.y * size.x.min(size.z);
        let id = match block.part {
            Part::Footing => ctx.spawn(Body::new_static(shape.clone()).with_position(at).with_rotation(turn), plan.stone),
            Part::Stone => {
                const SHADES: [f32; 4] = [0.87, 0.94, 1.01, 1.08];
                let shade = Material { color: plan.stone.color * SHADES[(layout.rng.f32() * 4.0) as usize % 4], ..plan.stone };
                let breaks = Destructible {
                    inner: shade.broken(),
                    toughness: 4500.0 * face,
                    failure: Failure::Crumble { pieces: 14 },
                    min_volume: 0.0005,
                    strength: 3.0e6,
                    grain: Grain::Bedded,
                };
                ctx.spawn_masonry(dynamic(2300.0), shade, breaks, plan.mortar.material(), layout.bedded[index])
            }
            Part::Lintel => ctx.spawn_masonry(dynamic(700.0), OAK, oak_timber(face), plan.mortar.material(), layout.bedded[index]),
            Part::Frame => ctx.spawn_destructible(dynamic(600.0), PAINTED_WOOD, Destructible::wood()),
            Part::Pane => ctx.spawn_destructible(dynamic(2500.0), Material::GLASS, Destructible::glass()),
            Part::Door => ctx.spawn_destructible(dynamic(700.0), OAK, Destructible::wood()),
        };
        let handle = ctx.objects.get(id).unwrap().body.unwrap();
        if block.gable_cut {
            ctx.world.body_mut(handle).unwrap().collision_group = ROOF_FRAME_GROUP;
        }
        bodies.push(handle);
        ids.push(id);
    }

    // everything bedded in the wall is mortared to everything it touches
    for (i, j, normal, center, width, depth) in &layout.contacts {
        let (a, b) = (&layout.blocks[*i], &layout.blocks[*j]);
        let loose = |p: Part| p == Part::Door;
        if loose(a.part) || loose(b.part) || (a.part == Part::Footing && b.part == Part::Footing) {
            continue;
        }
        // mortar fills every bed, as in brickwork; only a sliver of overlap carries nothing
        if a.part == Part::Stone && b.part == Part::Stone && (*width).min(*depth) < 0.02 {
            continue;
        }
        // glass sits in a putty rebate, and frames are pegged together and fixed into the
        // stonework, all far stronger than a mortar bed that size would be
        let joinery = |p: Part| p == Part::Pane || p == Part::Frame;
        let joint = if joinery(a.part) || joinery(b.part) {
            fixed_on(to_world(*center), turn * *normal, (*width).min(*depth), 2000.0)
        } else {
            plan.mortar.joint(to_world(*center), turn * *normal, *width, *depth)
        };
        ctx.world.add_joint(bodies[*i], bodies[*j], joint);
    }

    // the door hangs on two hinges off the stones at its left jamb
    for (d, door) in layout.blocks.iter().enumerate().filter(|(_, b)| b.part == Part::Door) {
        let mut hung = None;
        for height in [0.3, 1.7] {
            let hinge = Vec3::new(door.min.x, height, (door.min.z + door.max.z) * 0.5);
            let jamb = layout.blocks.iter().position(|b| {
                b.part == Part::Stone && (b.max.x - door.min.x).abs() < 0.02 && (b.min.y..=b.max.y).contains(&height) && (b.min.z..=b.max.z).contains(&hinge.z)
            });
            if let Some(j) = jamb {
                let desc = JointDesc::hinge(to_world(hinge), turn * Vec3::Y).limits(-1.6, 1.6).damping(2.0).breakable(6000.0).quiet();
                hung = ctx.world.add_joint(bodies[j], bodies[d], desc).or(hung);
            }
        }
        if let Some((object, hinge)) = ctx.object_of(bodies[d]).zip(hung) {
            front_door(ctx, object, (door.max - door.min) * 0.5, hinge, OAK);
        }
    }

    // roof: pairs of oak rafters pinned at the ridge and tied across their feet, so each truss
    // pushes straight down on the wall heads
    let first = -half_width + WALL_THICKNESS + 0.15;
    let rafters = ((plan.width - 2.0 * WALL_THICKNESS - 0.3) / RAFTER_SPACING).ceil() as usize + 1;
    let spacing = (2.0 * -first) / (rafters - 1) as f32;

    let mut ridge_rafters = Vec::with_capacity(2);
    for side in [1.0f32, -1.0] {
        let along = Vec3::new(0.0, -rise, foot * side).normalize();
        let out = Vec3::new(0.0, foot, rise * side).normalize();
        let across = if side > 0.0 { Vec3::X } else { Vec3::NEG_X };
        let slope = turn * Quat::from_mat3(&glam::Mat3::from_cols(across, out, along));
        let length = Vec3::new(0.0, rise, foot).length();
        let mid = Vec3::new(0.0, eaves + rise * 0.5, foot * side * 0.5);

        let mut row = Vec::with_capacity(rafters);
        for k in 0..rafters {
            let x = first + spacing * k as f32;
            let center = mid + Vec3::X * x + out * 0.075;
            let body = Body::new_dynamic(Shape::cuboid(Vec3::new(0.025, 0.075, length * 0.5)), 700.0).with_position(to_world(center)).with_rotation(slope);
            let id = ctx.spawn_destructible(body, OAK, oak_timber(length * 0.15));
            let handle = ctx.objects.get(id).unwrap().body.unwrap();
            ctx.world.body_mut(handle).unwrap().collision_group = ROOF_FRAME_GROUP;
            row.push((handle, x));
            ids.push(id);
        }
        for pair in row.windows(2) {
            let ((left, x0), (right, x1)) = (pair[0], pair[1]);
            let center = mid + Vec3::X * ((x0 + x1) * 0.5) + out * (0.15 + 0.02);
            let half = Vec3::new((x1 - x0) * 0.5, 0.02, length * 0.5);
            // slate and battens come to about 45 kg per square meter
            let body = Body::new_dynamic(Shape::cuboid(half), 1100.0).with_position(to_world(center)).with_rotation(slope);
            let slate = Destructible {
                inner: SLATE.broken(),
                toughness: 45.0,
                failure: Failure::Crumble { pieces: 6 },
                min_volume: 0.0004,
                strength: 3.5e6,
                grain: Grain::Bedded,
            };
            let id = ctx.spawn_destructible(body, SLATE, slate);
            let panel = ctx.objects.get(id).unwrap().body.unwrap();
            ctx.world.body_mut(panel).unwrap().collision_group = ROOF_FRAME_GROUP;
            for (rafter, x) in [(left, x0), (right, x1)] {
                let anchor = mid + Vec3::X * x + out * 0.15;
                // battens are nailed to the rafter all the way up the slope, so the hold against
                // bending is spread over its whole length
                ctx.world.add_joint(rafter, panel, fixed_on(to_world(anchor), turn * out, 0.05, PEGGED_FORCE));
            }
            ids.push(id);
        }
        ridge_rafters.push(row);
    }
    let ridge_beam = Body::new_dynamic(Shape::cuboid(Vec3::new(-first, 0.075, 0.075)), 700.0)
        .with_position(to_world(Vec3::new(0.0, ridge, 0.0)))
        .with_rotation(turn);
    let ridge_id = ctx.spawn_destructible(ridge_beam, OAK, oak_timber(-first * 2.0 * 0.15));
    let ridge_handle = ctx.objects.get(ridge_id).unwrap().body.unwrap();
    ctx.world.body_mut(ridge_handle).unwrap().collision_group = ROOF_FRAME_GROUP;
    for row in &ridge_rafters {
        for &(rafter, x) in row {
            // Rafters meet inside the ridge beam's section, so their joint must not add a contact there.
            let mut joint = fixed_on(to_world(Vec3::new(x, ridge, 0.0)), turn * Vec3::Y, 0.1, PEGGED_FORCE * 3.0).tolerates(0.018);
            joint.collide_connected = false;
            ctx.world.add_joint(rafter, ridge_handle, joint);
        }
    }
    ids.push(ridge_id);
    // Brace the stepped gable stones to the outer rafters so the gable triangles stay tied into
    // the roof frame rather than tipping freely when a wall edge is shaken.
    for &(rafter, x) in [ridge_rafters[0].first(), ridge_rafters[0].last(), ridge_rafters[1].first(), ridge_rafters[1].last()].into_iter().flatten() {
        for (i, b) in layout.blocks.iter().enumerate() {
            if b.part != Part::Stone || b.max.y <= eaves + 1e-3 {
                continue;
            }
            if !(b.min.x - 0.25..=b.max.x + 0.25).contains(&x) {
                continue;
            }
            let z_mid = (b.min.z + b.max.z) * 0.5;
            let slope_y = eaves + rise * (1.0 - z_mid.abs() / foot);
            if (b.max.y - slope_y).abs() < 0.35 {
                ctx.world.add_joint(bodies[i], rafter, fixed_on(to_world(Vec3::new(x, b.max.y, z_mid)), turn * Vec3::Y, 0.12, PEGGED_FORCE * 3.0).tolerates(0.018));
            }
        }
    }
    // a tie beam across each pair's feet takes the outward push a pitched roof makes, which would
    // otherwise shove the walls over
    // a tied truss is pinned at the ridge and feet and gets its stiffness from its triangle, so
    // these only carry push and pull and break on force alone
    let peg = |anchor: Vec3| JointDesc::ball(to_world(anchor)).breakable(PEGGED_FORCE * 3.0).tolerates(0.018);
    for (&(front, _), &(back, x)) in ridge_rafters[0].iter().zip(&ridge_rafters[1]) {
        ctx.world.add_joint(front, back, peg(Vec3::new(x, ridge, 0.0)));
        let tie = Body::new_dynamic(Shape::cuboid(Vec3::new(0.025, 0.075, foot)), 700.0)
            .with_position(to_world(Vec3::new(x, eaves + 0.075, 0.0)))
            .with_rotation(turn);
        let id = ctx.spawn_destructible(tie, OAK, oak_timber(foot * 2.0 * 0.15));
        let tie = ctx.objects.get(id).unwrap().body.unwrap();
        ctx.world.body_mut(tie).unwrap().collision_group = ROOF_FRAME_GROUP;
        for (rafter, z) in [(front, foot), (back, -foot)] {
            ctx.world.add_joint(rafter, tie, peg(Vec3::new(x, eaves, z)));
            // the tie's end is spiked to the wall plate. The truss carries its own outward push,
            // so all this takes is the roof's weight, and it lets go if the wall goes
            let seat = Vec3::new(x, eaves, z - 0.125 * z.signum());
            let plate = layout.blocks.iter().position(|b| {
                b.part == Part::Stone && (b.max.y - eaves).abs() < 1e-3 && (b.min.x..=b.max.x).contains(&x) && (b.min.z..=b.max.z).contains(&seat.z)
            });
            if let Some(p) = plate {
                ctx.world.add_joint(bodies[p], tie, fixed_on(to_world(seat), turn * Vec3::Y, 0.20, PEGGED_FORCE * 4.0).tolerates(0.018));
            }
        }
        ids.push(id);
    }
    if plan.width > 11.0 {
        let inner_half_d = foot - WALL_THICKNESS * 0.5;
        let tie_half_z = (inner_half_d - 0.20).max(0.2);
        for &px in &layout.piers {
            let beam = Body::new_dynamic(Shape::cuboid(Vec3::new(0.075, 0.09, tie_half_z)), 700.0)
                .with_position(to_world(Vec3::new(px, eaves - 0.10, 0.0)))
                .with_rotation(turn);
            let id = ctx.spawn_destructible(beam, OAK, oak_timber(tie_half_z * 2.0 * 0.18));
            let handle = ctx.objects.get(id).unwrap().body.unwrap();
            for side in [1.0f32, -1.0] {
                let probe_z = side * (inner_half_d - 0.10);
                if let Some(p) = layout.blocks.iter().position(|b| {
                    b.part == Part::Stone && (b.max.y - eaves).abs() < 1e-3 && (b.min.x..=b.max.x).contains(&px) && (b.min.z..=b.max.z).contains(&probe_z)
                }) {
                    ctx.world.add_joint(
                        bodies[p],
                        handle,
                        fixed_on(to_world(Vec3::new(px, eaves - 0.10, side * tie_half_z)), turn * Vec3::Z * (-side), 0.15, 32_000.0).tolerates(0.018),
                    );
                }
            }
            ids.push(id);
        }
        let mut sorted_piers = layout.piers.clone();
        sorted_piers.sort_by(f32::total_cmp);
        let mut spans = Vec::new();
        let mut cursor = -half_width + WALL_THICKNESS;
        for px in sorted_piers {
            if px - 0.21 - cursor > 0.4 {
                spans.push((cursor, px - 0.21));
            }
            cursor = px + 0.21;
        }
        if half_width - WALL_THICKNESS - cursor > 0.4 {
            spans.push((cursor, half_width - WALL_THICKNESS));
        }
        for side in [1.0f32, -1.0] {
            let plate_z = side * (inner_half_d - 0.055);
            let wall_probe_z = side * (inner_half_d + 0.10);
            for &(x0, x1) in &spans {
                let beam = Body::new_dynamic(Shape::cuboid(Vec3::new((x1 - x0) * 0.5, 0.06, 0.05)), 700.0)
                    .with_position(to_world(Vec3::new((x0 + x1) * 0.5, eaves - 0.06, plate_z)))
                    .with_rotation(turn);
                let id = ctx.spawn_destructible(beam, OAK, oak_timber((x1 - x0) * 0.12));
                let handle = ctx.objects.get(id).unwrap().body.unwrap();
                for (i, b) in layout.blocks.iter().enumerate() {
                    if b.part == Part::Stone
                        && (b.max.y - eaves).abs() < 1e-3
                        && b.min.x < x1 - 0.02
                        && b.max.x > x0 + 0.02
                        && (b.min.z..=b.max.z).contains(&wall_probe_z)
                    {
                        let mid_x = (b.min.x.max(x0) + b.max.x.min(x1)) * 0.5;
                        ctx.world.add_joint(
                            bodies[i],
                            handle,
                            fixed_on(to_world(Vec3::new(mid_x, eaves - 0.06, side * inner_half_d)), turn * Vec3::Z * (-side), 0.10, 24_000.0).tolerates(0.018),
                        );
                    }
                }
                ids.push(id);
            }
        }
    }
    freeze(ctx, &ids);
    bond(ctx, &ids);
    ids
}

fn append_local(mesh: &mut MeshData, part: &MeshData, at: Vec3, turn: Quat) {
    let mut part = part.clone();
    for vertex in &mut part.vertices {
        vertex.position = (turn * Vec3::from(vertex.position) + at).to_array();
        vertex.normal = (turn * Vec3::from(vertex.normal)).to_array();
        vertex.rest = vertex.position;
    }
    mesh.append(&part);
}

/// The intact drawing shared by a dormant building and the masonry that replaces it, split into
/// opaque geometry (with interior backing quads for room depth) and transparent window panes.
pub fn masonry_meshes(plan: &Plan, seed: u64) -> (MeshData, MeshData) {
    let mut layout = masonry_layout(plan, seed);
    let mut opaque = MeshData::default();
    let mut glass = MeshData::default();
    for (index, block) in layout.blocks.iter().enumerate() {
        let size = block.max - block.min;
        let at = (block.min + block.max) * 0.5;
        match block.part {
            Part::Footing => {}
            Part::Stone => {
                const SHADES: [f32; 4] = [0.87, 0.94, 1.01, 1.08];
                let shade = Material { color: plan.stone.color * SHADES[(layout.rng.f32() * 4.0) as usize % 4], ..plan.stone };
                let (hull, _) = block_shape(block, &layout, 0.0);
                let part = if block.gable_cut {
                    hull_mesh(&hull, shade, plan.mortar.material())
                } else {
                    unit_mesh(size * 0.5, layout.bedded[index], 0.01, shade, plan.mortar.material())
                };
                append_local(&mut opaque, &part, at, Quat::IDENTITY);
            }
            Part::Lintel => {
                let part = unit_mesh(size * 0.5, layout.bedded[index], 0.01, OAK, plan.mortar.material());
                append_local(&mut opaque, &part, at, Quat::IDENTITY);
            }
            Part::Frame => {
                let half = size * 0.5 - Vec3::splat(0.002).min(size * 0.25);
                append_local(&mut opaque, &MeshData::cuboid(half, PAINTED_WOOD), at, Quat::IDENTITY);
            }
            Part::Pane => {
                let half = size * 0.5 - Vec3::splat(0.002).min(size * 0.25);
                append_local(&mut glass, &MeshData::cuboid(half, Material::GLASS), at, Quat::IDENTITY);
            }
            Part::Door => append_local(&mut opaque, &front_door_mesh(size * 0.5, OAK), at, Quat::IDENTITY),
        }
    }

    let first = -layout.half_width + WALL_THICKNESS + 0.15;
    let rafters = ((plan.width - 2.0 * WALL_THICKNESS - 0.3) / RAFTER_SPACING).ceil() as usize + 1;
    let spacing = (2.0 * -first) / (rafters - 1) as f32;
    for side in [1.0f32, -1.0] {
        let out = Vec3::new(0.0, layout.foot, layout.rise * side).normalize();
        let across = if side > 0.0 { Vec3::X } else { Vec3::NEG_X };
        let along = Vec3::new(0.0, -layout.rise, layout.foot * side).normalize();
        let slope = Quat::from_mat3(&glam::Mat3::from_cols(across, out, along));
        let length = Vec3::new(0.0, layout.rise, layout.foot).length();
        let mid = Vec3::new(0.0, layout.eaves + layout.rise * 0.5, layout.foot * side * 0.5);
        for k in 0..rafters {
            let x = first + spacing * k as f32;
            append_local(&mut opaque, &MeshData::cuboid(Vec3::new(0.025, 0.075, length * 0.5), OAK), mid + Vec3::X * x + out * 0.075, slope);
        }
        for k in 0..rafters - 1 {
            let x0 = first + spacing * k as f32;
            let x1 = first + spacing * (k + 1) as f32;
            let half = Vec3::new((x1 - x0) * 0.5, 0.02, length * 0.5);
            append_local(&mut opaque, &MeshData::cuboid(half, SLATE), mid + Vec3::X * ((x0 + x1) * 0.5) + out * 0.17, slope);
        }
    }
    append_local(&mut opaque, &MeshData::cuboid(Vec3::new(-first, 0.075, 0.075), OAK), Vec3::new(0.0, layout.ridge, 0.0), Quat::IDENTITY);
    let mut x = first;
    while x <= -first + 1e-3 {
        append_local(&mut opaque, &MeshData::cuboid(Vec3::new(0.025, 0.075, layout.foot), OAK), Vec3::new(x, layout.eaves + 0.075, 0.0), Quat::IDENTITY);
        x += spacing;
    }

    // Simple interior floors, ceiling and spine partition so dormant glass shows room depth.
    let iw = (layout.half_width - WALL_THICKNESS).max(0.2);
    let id = (plan.depth * 0.5 - WALL_THICKNESS).max(0.2);
    let floor_mat = Material::new(Vec3::new(0.22, 0.16, 0.11), 0.85, 0.0, Surface::Wood);
    let wall_mat = Material::new(Vec3::new(0.32, 0.30, 0.28), 0.95, 0.0, Surface::Plain);
    append_local(&mut opaque, &MeshData::cuboid(Vec3::new(iw, 0.015, id), floor_mat), Vec3::new(0.0, 0.015, 0.0), Quat::IDENTITY);
    if plan.storeys >= 2 && layout.eaves > 3.0 {
        let floor_y = (layout.eaves / plan.storeys as f32).clamp(2.2, 3.6);
        append_local(&mut opaque, &MeshData::cuboid(Vec3::new(iw, 0.02, id), floor_mat), Vec3::new(0.0, floor_y, 0.0), Quat::IDENTITY);
    }
    append_local(&mut opaque, &MeshData::cuboid(Vec3::new(iw, 0.02, id), wall_mat), Vec3::new(0.0, layout.eaves - 0.03, 0.0), Quat::IDENTITY);
    let wall_h = (layout.eaves - 0.08).max(0.5);
    if iw > 1.4 {
        for (x0, x1) in [(-iw + 0.1, -0.55), (0.55, iw - 0.1)] {
            append_local(&mut opaque, &MeshData::cuboid(Vec3::new((x1 - x0) * 0.5, wall_h * 0.5, 0.04), wall_mat), Vec3::new((x0 + x1) * 0.5, 0.03 + wall_h * 0.5, 0.0), Quat::IDENTITY);
        }
    } else {
        append_local(&mut opaque, &MeshData::cuboid(Vec3::new(iw - 0.1, wall_h * 0.5, 0.04), wall_mat), Vec3::new(0.0, 0.03 + wall_h * 0.5, 0.0), Quat::IDENTITY);
    }
    (opaque, glass)
}

/// The intact drawing shared by a dormant building and the masonry that replaces it.
pub fn masonry_mesh(plan: &Plan, seed: u64) -> MeshData {
    let (mut opaque, glass) = masonry_meshes(plan, seed);
    opaque.append(&glass);
    opaque
}

/// A solid oak beam whose side face is `face` m². Toughness goes with its size like the stones', at
/// a guess of somewhat less than stone for the same face.
/// Something nailed, pegged or puttied onto a face it rests against, `width` across, with
/// `normal` pointing from the first body to the second. Like `Mortar::joint` it's a pin that the
/// parts bear on by contact, since welding them rigidly makes closed loops of joints whose locked-in
/// twisting tears them apart with nothing touching them.
pub(crate) fn fixed_on(anchor: Vec3, normal: Vec3, width: f32, force: f32) -> JointDesc {
    let mut joint = JointDesc::ball(anchor).breakable(force).bearing(normal, width);
    joint.collide_connected = true;
    joint
}

fn oak_timber(face: f32) -> Destructible {
    Destructible { inner: OAK, toughness: 2000.0 * face, failure: Failure::Crumble { pieces: 6 }, min_volume: 0.002, strength: 4.0e6, grain: Grain::Long }
}

/// Lays one wall course by course. `span(course, y)` gives the wall's extent along itself for
/// that course, whose top is at `y`, or `None` above the wall. `place` turns (along from, along to, bottom, top)
/// into a box in cottage space.
#[allow(clippy::too_many_arguments)]
fn lay_wall(
    blocks: &mut Vec<Block>,
    rng: &mut Rng,
    beds: &[f32],
    openings: &[Opening],
    stone_span: Vec2,
    span: impl Fn(usize, f32) -> Option<(f32, f32)>,
    gable: bool,
    eaves: f32,
    ridge: f32,
    place: impl Fn(f32, f32, f32, f32) -> (Vec3, Vec3),
) {
    for (index, course) in beds.windows(2).enumerate() {
        let (y0, y1) = (course[0], course[1]);
        let Some((from, to)) = span(index, y1) else { continue };
        let mut gaps = Vec::new();
        for o in openings {
            if y0 >= o.sill - 1e-3 && y1 <= o.head + 1e-3 {
                gaps.push((o.from, o.to));
            } else if (y0 - o.head).abs() < 1e-3 {
                // the lintel bears 20 cm into the wall each side
                let (min, max) = place(o.from - 0.2, o.to + 0.2, y0, y1);
                blocks.push(Block { min, max, part: Part::Lintel, gable_cut: false });
                gaps.push((o.from - 0.2, o.to + 0.2));
            }
        }
        let spans = rubble_spans(rng, from, to, &gaps, stone_span.x, stone_span.y, index);
        for (a0, a1) in spans {
            let (min, max) = place(a0, a1, y0, y1);
            let gable_cut = gable && y1 > eaves + 1e-3 && y1 <= ridge + 1e-3;
            blocks.push(Block { min, max, part: Part::Stone, gable_cut });
        }
    }
}

/// Window frames with their panes, and the door, set in the middle of the wall's thickness.
fn add_joinery(blocks: &mut Vec<Block>, openings: &[Opening], mid: f32, at: impl Fn(f32, f32, f32) -> Vec3) {
    let frame = 0.06;
    let bar = |blocks: &mut Vec<Block>, a0: f32, a1: f32, y0: f32, y1: f32, depth: f32, part: Part| {
        let (p, q) = (at(a0, y0, mid - depth), at(a1, y1, mid + depth));
        blocks.push(Block { min: p.min(q), max: p.max(q), part, gable_cut: false });
    };
    for o in openings {
        if o.door {
            bar(blocks, o.from, o.to, o.sill, o.head, 0.025, Part::Door);
            continue;
        }
        bar(blocks, o.from, o.to, o.sill, o.sill + frame, 0.04, Part::Frame);
        bar(blocks, o.from, o.to, o.head - frame, o.head, 0.04, Part::Frame);
        bar(blocks, o.from, o.from + frame, o.sill + frame, o.head - frame, 0.04, Part::Frame);
        bar(blocks, o.to - frame, o.to, o.sill + frame, o.head - frame, 0.04, Part::Frame);
        bar(blocks, o.from + frame, o.to - frame, o.sill + frame, o.head - frame, 0.003, Part::Pane);
    }
}

/// Splits `from..to` into rubble stones 0.3-0.55 m long, leaving out `gaps`.
/// Odd courses start with a half-stone to stagger vertical joints.
fn rubble_spans(rng: &mut Rng, from: f32, to: f32, gaps: &[(f32, f32)], shortest: f32, longest: f32, course: usize) -> Vec<(f32, f32)> {
    let mut runs = vec![(from, to)];
    for &(g0, g1) in gaps {
        runs = runs.into_iter().flat_map(|(a, b)| [(a, b.min(g0)), (a.max(g1), b)]).filter(|(a, b)| b - a > 0.05).collect();
    }
    let mut spans = Vec::new();
    for (a, b) in runs {
        let mut x = a;
        if course % 2 == 1 && b - a > shortest + 0.22 {
            let half = ((rng.range(shortest, longest) * 0.5) * 25.0).round() / 25.0;
            let half = half.clamp(0.16, b - a - 0.22);
            spans.push((x, x + half));
            x += half;
        }
        while x < b - 1e-3 {
            let mut length = (rng.range(shortest, longest) * 25.0).round() / 25.0;
            // don't leave a sliver at the end of the run
            if b - (x + length) < 0.2 {
                length = b - x;
            }
            spans.push((x, x + length));
            x += length;
        }
    }
    spans
}

fn clipped_box_points(min: Vec3, max: Vec3, normal: Vec3, offset: f32) -> Vec<Vec3> {
    let corners = [
        Vec3::new(min.x, min.y, min.z), Vec3::new(min.x, min.y, max.z),
        Vec3::new(min.x, max.y, min.z), Vec3::new(min.x, max.y, max.z),
        Vec3::new(max.x, min.y, min.z), Vec3::new(max.x, min.y, max.z),
        Vec3::new(max.x, max.y, min.z), Vec3::new(max.x, max.y, max.z),
    ];
    let edges = [
        (0, 1), (0, 2), (0, 4), (1, 3), (1, 5), (2, 3),
        (2, 6), (3, 7), (4, 5), (4, 6), (5, 7), (6, 7),
    ];
    let mut points = corners.iter().copied().filter(|p| normal.dot(*p) <= offset + 1e-5).collect::<Vec<_>>();
    for (a, b) in edges {
        let pa = corners[a];
        let pb = corners[b];
        let da = normal.dot(pa) - offset;
        let db = normal.dot(pb) - offset;
        if da * db < 0.0 {
            points.push(pa.lerp(pb, da / (da - db)));
        }
    }
    points
}

/// The face two touching boxes share: its normal from `a` to `b`, its center, and its two sides.
/// Faces narrower than 2 cm (or a pane's few millimeters, for its thin side) don't count.
pub(crate) fn shared_face((a_min, a_max): (Vec3, Vec3), (b_min, b_max): (Vec3, Vec3)) -> Option<(Vec3, Vec3, f32, f32)> {
    for axis in 0..3 {
        let sign = if (a_max[axis] - b_min[axis]).abs() < 1e-3 {
            1.0
        } else if (b_max[axis] - a_min[axis]).abs() < 1e-3 {
            -1.0
        } else {
            continue;
        };
        let (lo, hi) = (a_min.max(b_min), a_max.min(b_max));
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let (width, depth) = (hi[u] - lo[u], hi[v] - lo[v]);
        if width.max(depth) < 0.02 || width.min(depth) < 0.005 {
            return None;
        }
        let mut center = (lo + hi) * 0.5;
        center[axis] = if sign > 0.0 { a_max[axis] } else { a_min[axis] };
        let mut normal = Vec3::ZERO;
        normal[axis] = sign;
        return Some((normal, center, width, depth));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cottage of `mortar` hit on its front wall, between the door and a window, by `impactor` coming
    /// at `speed`, and what that did after three seconds: stones moved more than 3 cm within a metre of
    /// the blow, further than two metres from it in the same wall, the fastest anything flew back out at the side it came
    /// from in the first half second, and how many of the moved stones still came down stuck together.
    #[cfg(windows)]
    fn hit_cottage(mortar: Mortar, impactor: Body, speed: f32) -> (usize, usize, f32, usize) {
        let mut out = (0, 0, 0.0, 0);
        crate::context::tests::with_test_context(|ctx| {
            ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            let ids = stone_cottage(ctx, Vec3::ZERO, 0.0, HAM_STONE, mortar, 7);
            let stones: Vec<(glengine_physics::BodyHandle, Vec3)> = ids
                .iter()
                .filter(|&&id| ctx.objects.get(id).is_some_and(|o| o.mortar.is_some()))
                .filter_map(|&id| ctx.objects.get(id)?.body)
                .map(|h| (h, ctx.world.body(h).unwrap().position))
                .collect();
            for _ in 0..30 {
                ctx.step_physics(1.0 / 60.0);
            }
            let at = Vec3::new(-1.0, 1.2, COTTAGE_DEPTH * 0.5);
            ctx.spawn(impactor.with_position(at + Vec3::Z * 0.5).with_velocity(Vec3::NEG_Z * speed), Material::STEEL);
            let mut flew = 0.0f32;
            for step in 0..180 {
                ctx.step_physics(1.0 / 60.0);
                if step < 30 {
                    flew = ctx.world.bodies().filter(|(_, b)| b.is_dynamic() && b.position.z > at.z + 0.1 && b.mass() > 0.5 && b.mass() < 1000.0).map(|(_, b)| b.linear_velocity.z).fold(flew, f32::max);
                }
            }
            let moved = |h: glengine_physics::BodyHandle, from: Vec3| ctx.world.body(h).is_none_or(|b| b.position.distance(from) > 0.03);
            let near = stones.iter().filter(|(h, from)| from.distance(at) < 1.0 && moved(*h, *from)).count();
            // in the wall that was hit: what goes through may well hit the one behind
            let far = stones.iter().filter(|(h, from)| from.distance(at) > 2.0 && from.z > at.z - WALL_THICKNESS - 0.01 && moved(*h, *from)).count();
            let slabs = stones.iter().filter(|(h, from)| moved(*h, *from) && ctx.world.group_of(*h).and_then(|g| ctx.world.group(g)).is_some_and(|g| g.bodies().count() > 8)).count();
            out = (near, far, flew, slabs);
        });
        out
    }

    #[cfg(windows)]
    #[test]
    fn a_sledgehammer_on_a_cottage_wall_breaks_nothing_away() {
        for (name, mortar) in [("lime", Mortar::LIME.weathered(0.8)), ("cement", Mortar::CEMENT)] {
            // an 8 kg head with a 6 cm face at 15 m/s, 900 J
            let head = Body::new_dynamic(Shape::cuboid(Vec3::splat(0.03)), 8.0 / 0.000216);
            let (near, far, flew, slabs) = hit_cottage(mortar, head, 15.0);
            println!("{name}: sledgehammer: {near} stones moved within 1 m, {far} beyond 2 m, debris back out at {flew:.1} m/s, {slabs} moved still stuck in lumps");
            // a rubble wall half a metre thick shrugs it off
            assert!(far == 0 && slabs == 0 && flew < 3.0, "{name}: the wall came apart");
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_cannonball_holes_a_cottage_wall_and_the_rest_stands() {
        for (name, mortar) in [("lime", Mortar::LIME.weathered(0.8)), ("cement", Mortar::CEMENT)] {
            let ball = Body::new_dynamic(Shape::sphere(0.18), 7800.0);
            let (near, far, flew, slabs) = hit_cottage(mortar, ball, 35.0);
            println!("{name}: cannonball: {near} stones moved within 1 m, {far} beyond 2 m, debris back out at {flew:.1} m/s, {slabs} moved still stuck in lumps");
            assert!(near >= 3, "{name}: no hole");
            assert!(far == 0 && slabs == 0, "{name}: the wall came apart: {far} stones moved far off, {slabs} in lumps");
            assert!(flew < 10.0, "{name}: debris shot back out at {flew} m/s");
        }
    }

    #[test]
    fn gable_edge_stones_are_cut_and_jointed_to_the_stone_under_them() {
        for (min, max) in [
            (Vec3::new(-0.3, 1.2, 1.8), Vec3::new(0.3, 1.45, 2.25)),
            (Vec3::new(-0.3, 1.2, -2.25), Vec3::new(0.3, 1.45, -1.8)),
        ] {
            let sign = ((min.z + max.z) * 0.5).signum();
            let under = (Vec3::new(-0.3, 1.0, min.z), Vec3::new(0.3, 1.2, max.z));
            let normal = Vec3::new(0.0, 1.0, sign * 0.7);
            let points = clipped_box_points(min, max, normal, 2.8);
            let hull = Hull::from_points(&points).expect("gable edge has a solid clipped hull");
            assert!(hull.faces.iter().any(|face| face.normal.y > 0.4 && face.normal.z.abs() > 0.2));
            assert!(shared_face((min, max), under).is_some(), "cut edge stone lost its bed joint");
        }
    }

    #[test]
    fn every_stone_gable_course_ends_under_the_roof_line() {
        let plan = Plan {
            width: 11.0,
            depth: 6.0,
            storeys: 2,
            eaves: 4.8,
            roof_pitch: 38.0,
            openings_per_wall: [3, 2, 0, 0],
            openings: std::array::from_fn(|_| Vec::new()),
            stone: HAM_STONE,
            mortar: Mortar::LIME,
            gable_ends_stone: true,
            stone_span: Vec2::new(0.35, 0.55),
        };
        let layout = masonry_layout(&plan, 17);
        let mut cut = 0;
        for block in &layout.blocks {
            if !block.gable_cut {
                continue;
            }
            cut += 1;
            let (hull, center) = block_shape(block, &layout, 0.0);
            assert!(hull.vertices.iter().map(|p| *p + center).all(|p| p.y + layout.rise / layout.foot * p.z.abs() <= layout.eaves + layout.rise + 1e-3));
        }
        assert!(cut > 0);
    }

    #[test]
    fn masonry_meshes_separates_glass_and_places_side_joinery_and_piers() {
        let plan = Plan {
            width: 18.0,
            depth: 8.0,
            storeys: 2,
            eaves: 5.8,
            roof_pitch: 38.0,
            openings_per_wall: [6, 6, 2, 2],
            openings: std::array::from_fn(|_| Vec::new()),
            stone: BLUE_LIAS,
            mortar: Mortar::CEMENT,
            gable_ends_stone: true,
            stone_span: Vec2::new(0.45, 0.62),
        };
        let layout = masonry_layout(&plan, 42);
        assert!(!layout.piers.is_empty(), "wide span should have internal pilasters");
        let panes: Vec<_> = layout.blocks.iter().filter(|b| b.part == Part::Pane).collect();
        assert_eq!(panes.len(), 15, "6+6+2+2 openings minus 1 front door = 15 panes");
        let side_panes: Vec<_> = panes.iter().filter(|b| (b.min.x + b.max.x).abs() * 0.5 > plan.width * 0.5 - WALL_THICKNESS).collect();
        assert_eq!(side_panes.len(), 4, "all 4 side-wall panes must sit inside the side walls");
        let front_panes: Vec<_> = panes.iter().filter(|b| (b.min.z + b.max.z) * 0.5 > plan.depth * 0.5 - WALL_THICKNESS).collect();
        let upper_left = front_panes.iter().any(|b| (b.min.y + b.max.y) * 0.5 > 3.0 && (b.min.x + b.max.x) * 0.5 < 0.0);
        let upper_right = front_panes.iter().any(|b| (b.min.y + b.max.y) * 0.5 > 3.0 && (b.min.x + b.max.x) * 0.5 > 0.0);
        assert!(upper_left && upper_right, "upper openings must span both left and right halves");
        for (i, a) in layout.blocks.iter().enumerate() {
            for b in &layout.blocks[i + 1..] {
                let overlap = (a.max.min(b.max) - a.min.max(b.min)).min_element();
                assert!(overlap <= 1e-3, "overlapping blocks: {:?}..{:?} and {:?}..{:?}", a.min, a.max, b.min, b.max);
            }
        }
        let (opaque, glass) = masonry_meshes(&plan, 42);
        assert!(!opaque.vertices.is_empty() && !glass.vertices.is_empty());
        assert!(glass.vertices.iter().all(|v| v.surface == Surface::Glass as u32));
        assert!(opaque.vertices.iter().all(|v| v.surface != Surface::Glass as u32));
    }
}
