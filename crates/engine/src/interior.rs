//! The inside of a cottage (see `structures::stone_cottage`): a timber frame standing inside the
//! stone walls, lined with plasterboard, carrying an upper floor and its ceiling, with stairs, rooms
//! and what's in them, wired up. Sizes are ordinary British ones; strengths are estimates.

use crate::context::{Context, Destructible, Failure, Grain, ObjectId};
use crate::electrics::Electrics;
use crate::fixtures::{fit_switch, hang_door};
use crate::furniture::*;
use crate::structures::{bond_into, fixed_on, freeze, shared_face};
use glam::{Quat, Vec3};
use glengine_physics::{Body, BodyHandle, JointDesc, Shape};
use glengine_render::{Material, PointLight, Surface};

const PINE: Material = Material::new(Vec3::new(0.62, 0.46, 0.28), 0.75, 0.0, Surface::Wood);
const PLASTER: Material = Material::new(Vec3::new(0.86, 0.84, 0.79), 0.95, 0.0, Surface::Plain);
const GYPSUM: Material = Material::new(Vec3::new(0.88, 0.88, 0.86), 1.0, 0.0, Surface::Broken);
const WHITE_PLASTIC: Material = Material::new(Vec3::new(0.85, 0.85, 0.83), 0.4, 0.0, Surface::Plain);

/// Inside the stone walls, m: half the room's width and depth, and where the floors and ceilings are.
const HALF_WIDTH: f32 = 3.04;
const HALF_DEPTH: f32 = 1.94;
const CEILING: f32 = 2.17;
const UPSTAIRS: f32 = 2.38;
const ATTIC: f32 = 4.25;
/// A stud's narrow side and depth, and the board.
const STUD_WIDTH: f32 = 0.038;
const STUD_DEPTH: f32 = 0.089;
const STUD_CENTRES: f32 = 0.4;
const BOARD: f32 = 0.0125;
/// From the middle of an inside wall to its face.
const WALL: f32 = STUD_DEPTH * 0.5 + BOARD;
/// The windows and door in the cottage's walls, with room round them: which wall (1 front, -1 back),
/// from, to, sill and head.
const OPENINGS: [(f32, f32, f32, f32, f32); 7] = [
    (1.0, -0.55, 0.55, 0.0, 2.1),
    (1.0, -2.7, -1.5, 0.75, 2.1),
    (1.0, 1.5, 2.7, 0.75, 2.1),
    (1.0, -2.65, -1.55, 2.85, 4.1),
    (1.0, 1.55, 2.65, 2.85, 4.1),
    (-1.0, 0.9, 2.1, 0.75, 2.1),
    (-1.0, -2.05, -0.95, 2.85, 4.1),
];
/// The hole in the upper floor the stairs come up through: from, to along x and z.
const STAIRWELL: [f32; 4] = [-HALF_WIDTH, -0.7, -HALF_DEPTH, -1.0];

#[derive(Clone, Copy, PartialEq)]
enum Stuff {
    Timber,
    Boards,
    Plasterboard,
}

/// A box in the cottage's own frame: x along the front, y up, z out of the front.
struct Piece {
    min: Vec3,
    max: Vec3,
    stuff: Stuff,
}

fn piece(a: Vec3, b: Vec3, stuff: Stuff) -> Piece {
    Piece { min: a.min(b), max: a.max(b), stuff }
}

impl Stuff {
    fn spawn(self, ctx: &mut Context, body: Body) -> ObjectId {
        let breaks = |inner, toughness, strength, grain| Destructible { inner, toughness, failure: Failure::Crumble { pieces: 10 }, min_volume: 0.0003, strength, grain };
        match self {
            Stuff::Timber => ctx.spawn_destructible(body, PINE, breaks(PINE, 50.0, 4.0e6, Grain::Long)),
            Stuff::Boards => ctx.spawn_destructible(body, PINE, breaks(PINE, 60.0, 4.0e6, Grain::Long)),
            // a fist goes through it
            Stuff::Plasterboard => ctx.spawn_destructible(body, PLASTER, breaks(GYPSUM, 7.0, 1.0e6, Grain::None)),
        }
    }

    fn density(self) -> f32 {
        match self {
            Stuff::Timber | Stuff::Boards => 480.0,
            Stuff::Plasterboard => 700.0,
        }
    }
}

/// Splits `from..to` into lengths of about `size`.
fn lengths(from: f32, to: f32, size: f32) -> Vec<(f32, f32)> {
    let n = ((to - from) / size).round().max(1.0) as usize;
    let step = (to - from) / n as f32;
    (0..n).map(|i| (from + step * i as f32, from + step * (i + 1) as f32)).collect()
}

/// Everything fixed: frame, floors, linings, partitions and stairs.
fn frame() -> Vec<Piece> {
    use Stuff::*;
    let v = Vec3::new;
    let mut all = Vec::new();

    // studs along the front and back walls, clear of the openings, between sole and head plates
    for side in [1.0f32, -1.0] {
        let (back, face) = (side * HALF_DEPTH, side * (HALF_DEPTH - STUD_DEPTH));
        let open = |x0: f32, x1: f32, y0: f32, y1: f32| OPENINGS.iter().any(|o| o.0 == side && x0 < o.2 + STUD_WIDTH * 2.0 && x1 > o.1 - STUD_WIDTH * 2.0 && y0 < o.4 && y1 > o.3);
        for (y0, y1) in [(0.0, CEILING), (UPSTAIRS, ATTIC)] {
            let mut x = -HALF_WIDTH;
            while x < HALF_WIDTH - STUD_WIDTH {
                if !open(x, x + STUD_WIDTH, y0, y1) {
                    all.push(piece(v(x, y0 + STUD_WIDTH, back), v(x + STUD_WIDTH, y1 - STUD_WIDTH, face), Timber));
                }
                x += STUD_CENTRES;
            }
            for (x0, x1) in lengths(-HALF_WIDTH, HALF_WIDTH, 3.0) {
                // the sole plate stops either side of a doorway
                let door = OPENINGS.iter().find(|o| o.0 == side && o.3 <= y0 && o.4 > y0 && o.1 < x1 && o.2 > x0);
                let soles = door.map_or([(x0, x1), (x1, x1)], |o| [(x0, o.1), (o.2, x1)]);
                for (from, to) in soles.into_iter().filter(|(from, to)| to - from > 0.1) {
                    all.push(piece(v(from, y0, back), v(to, y0 + STUD_WIDTH, face), Timber));
                }
                all.push(piece(v(x0, y1 - STUD_WIDTH, back), v(x1, y1, face), Timber));
            }
            let noggin_y = (y0 + y1 - STUD_WIDTH) * 0.5;
            let mut x0 = -HALF_WIDTH;
            while x0 < HALF_WIDTH - STUD_WIDTH {
                let x1 = (x0 + STUD_CENTRES).min(HALF_WIDTH);
                let bay = (x0 + STUD_WIDTH, x1);
                if bay.1 - bay.0 > STUD_WIDTH && !open(bay.0, bay.1, noggin_y, noggin_y + STUD_WIDTH) {
                    all.push(piece(v(bay.0, noggin_y, back), v(bay.1, noggin_y + STUD_WIDTH, face), Timber));
                }
                x0 += STUD_CENTRES;
            }
            for opening in OPENINGS.iter().filter(|o| o.0 == side) {
                if opening.4 <= y0 || opening.3 >= y1 {
                    continue;
                }
                for edge in [opening.1, opening.2] {
                    let side = if edge == opening.1 { -1.0 } else { 1.0 };
                    let lintel_y = opening.4 - STUD_WIDTH;
                    for (a, b) in [
                        (y0 + STUD_WIDTH, opening.3.min(lintel_y)),
                        ((opening.3 + STUD_WIDTH).max(y0 + STUD_WIDTH), lintel_y),
                        (opening.4.max(y0 + STUD_WIDTH), y1 - STUD_WIDTH),
                    ] {
                        if b - a > 0.005 {
                            let first = edge + side * STUD_WIDTH;
                            let second = edge + side * STUD_WIDTH * 2.0;
                            all.push(piece(v(first.min(edge), a, back), v(first.max(edge), b, face), Timber));
                            all.push(piece(v(second.min(first), a, back), v(second.max(first), b, face), Timber));
                        }
                    }
                }
                let lintel_y = opening.4 - STUD_WIDTH;
                if lintel_y >= y0 && lintel_y + STUD_WIDTH <= y1 {
                    all.push(piece(v(opening.1 - STUD_WIDTH * 2.0, lintel_y, back), v(opening.2 + STUD_WIDTH * 2.0, opening.4, face), Timber));
                }
                if opening.3 > y0 && opening.3 + STUD_WIDTH <= y1 {
                    all.push(piece(v(opening.1 - STUD_WIDTH * 2.0, opening.3, back), v(opening.2 + STUD_WIDTH * 2.0, opening.3 + STUD_WIDTH, face), Timber));
                }
            }
            // plasterboard over them: whole sheets where there's wall, cut round the openings
            let mut cuts: Vec<f32> = lengths(-HALF_WIDTH, HALF_WIDTH, 1.2).iter().map(|l| l.0).collect();
            cuts.push(HALF_WIDTH);
            cuts.extend(OPENINGS.iter().filter(|o| o.0 == side).flat_map(|o| [o.1, o.2]));
            cuts.sort_by(f32::total_cmp);
            cuts.dedup_by(|a, b| (*a - *b).abs() < 0.05);
            for w in cuts.windows(2) {
                let hole = OPENINGS.iter().find(|o| o.0 == side && w[0] < o.2 - 0.02 && w[1] > o.1 + 0.02 && y0 < o.4 && y1 > o.3);
                let parts = hole.map_or(vec![(y0, y1)], |o| vec![(y0, o.3), (o.4, y1)]);
                for (p0, p1) in parts.into_iter().filter(|p| p.1 - p.0 > 0.06) {
                    all.push(piece(v(w[0], p0, face), v(w[1], p1, face - side * BOARD), Plasterboard));
                }
            }
        }
    }

    // joists from plate to plate, boards over them and a ceiling under, with a hole for the stairs
    let over_stairs = |x0: f32, x1: f32, z0: f32, z1: f32| x0 < STAIRWELL[1] && x1 > STAIRWELL[0] && z0 < STAIRWELL[3] - 0.02 && z1 > STAIRWELL[2];
    for (x, _) in lengths(-HALF_WIDTH, HALF_WIDTH - STUD_WIDTH, STUD_CENTRES) {
        let back = if over_stairs(x, x + STUD_WIDTH, -HALF_DEPTH, 0.0) { STAIRWELL[3] } else { -HALF_DEPTH };
        all.push(piece(v(x, CEILING, back), v(x + STUD_WIDTH, UPSTAIRS - 0.02, HALF_DEPTH), Timber));
    }
    for (x0, x1) in [(-HALF_WIDTH, STAIRWELL[1]), (STAIRWELL[1], 1.2), (1.2, HALF_WIDTH)] {
        for (z0, z1) in [(-HALF_DEPTH, STAIRWELL[3]), (STAIRWELL[3], 0.5), (0.5, HALF_DEPTH)] {
            if over_stairs(x0, x1, z0, z1) {
                continue;
            }
            all.push(piece(v(x0, UPSTAIRS - 0.02, z0), v(x1, UPSTAIRS, z1), Boards));
            let (z0, z1) = (z0.max(-HALF_DEPTH + STUD_DEPTH + BOARD), z1.min(HALF_DEPTH - STUD_DEPTH - BOARD));
            all.push(piece(v(x0, CEILING - BOARD, z0), v(x1, CEILING, z1), Plasterboard));
        }
    }
    // a beam under the joists at mid-span, on two posts, so the floor is not a 4 m span
    all.push(piece(v(-HALF_WIDTH, CEILING - 0.12, -STUD_DEPTH * 0.5), v(HALF_WIDTH, CEILING - BOARD, STUD_DEPTH * 0.5), Timber));
    for x in [-1.5, 1.5] {
        all.push(piece(v(x, 0.0, -STUD_DEPTH * 0.5), v(x + STUD_WIDTH, CEILING - 0.12, STUD_DEPTH * 0.5), Timber));
    }
    // the trimmer across the cut joists' ends, on a post at each end
    all.push(piece(v(-HALF_WIDTH, CEILING - 0.1, STAIRWELL[3]), v(STAIRWELL[1] + STUD_WIDTH, CEILING - BOARD, STAIRWELL[3] + STUD_DEPTH), Timber));
    for x in [-HALF_WIDTH, STAIRWELL[1]] {
        all.push(piece(v(x, 0.0, STAIRWELL[3]), v(x + STUD_WIDTH, CEILING - 0.1, STAIRWELL[3] + STUD_DEPTH), Timber));
    }

    // a stud wall between the rooms on each floor, with a doorway through it
    for (x, y0, y1, door) in [(0.75, 0.0, CEILING - 0.12, (0.5f32, 1.3f32)), (-0.6, UPSTAIRS, ATTIC, (-0.3, 0.5))] {
        let inside = HALF_DEPTH - STUD_DEPTH - BOARD;
        let (near, far) = (x - STUD_DEPTH * 0.5, x + STUD_DEPTH * 0.5);
        let stud = |z: f32, bottom: f32, top: f32| piece(v(near, bottom, z), v(far, top, z + STUD_WIDTH), Timber);
        let rail = |z0: f32, z1: f32, y: f32| piece(v(near, y, z0), v(far, y + STUD_WIDTH, z1), Timber);
        let head = (y0 + 2.0).min(y1 - STUD_WIDTH * 2.0);
        for (z0, z1) in [(-inside, door.0), (door.1, inside)] {
            all.push(rail(z0, z1, y0));
            let starts: Vec<f32> = lengths(z0, z1 - STUD_WIDTH, STUD_CENTRES).into_iter().map(|l| l.0).chain([z1 - STUD_WIDTH]).collect();
            for &z in &starts {
                all.push(stud(z, y0 + STUD_WIDTH, y1 - STUD_WIDTH));
            }
            // noggins between them halfway up
            for pair in starts.windows(2).filter(|p| p[1] - p[0] > STUD_WIDTH * 2.0) {
                all.push(rail(pair[0] + STUD_WIDTH, pair[1], (y0 + y1 - STUD_WIDTH) * 0.5));
            }
            for (a, b) in lengths(z0, z1, 1.2) {
                all.push(piece(v(near - BOARD, y0, a), v(near, y1, b), Plasterboard));
                all.push(piece(v(far, y0, a), v(far + BOARD, y1, b), Plasterboard));
            }
        }
        for (a, b) in lengths(-inside, inside, 2.0) {
            all.push(rail(a, b, y1 - STUD_WIDTH));
        }
        // over the door a head between the studs either side, and a short stud from it up
        all.push(rail(door.0, door.1, head));
        if y1 - head > STUD_WIDTH * 3.0 {
            all.push(stud((door.0 + door.1 - STUD_WIDTH) * 0.5, head + STUD_WIDTH, y1 - STUD_WIDTH));
        }
    }

    // stairs up the back wall from the middle of the room, each tread on a riser down to the last
    const STEPS: usize = 11;
    let (rise, going) = (UPSTAIRS / (STEPS + 1) as f32, 0.205);
    for i in 0..STEPS {
        let (x, y) = (-0.75 - going * i as f32, rise * (i + 1) as f32);
        let z = (-HALF_DEPTH + STUD_DEPTH + BOARD + 0.01, STAIRWELL[3] - 0.02);
        all.push(piece(v(x, y - 0.03, z.0), v(x - going, y, z.1), Boards));
        all.push(piece(v(x - going + 0.02, 0.0, z.0), v(x - going, y - 0.03, z.0 + 0.04), Timber));
        all.push(piece(v(x - going + 0.02, 0.0, z.1 - 0.04), v(x - going, y - 0.03, z.1), Timber));
    }
    // and nothing quite against the stone, which would hold it up by rubbing
    for p in &mut all {
        p.min = p.min.max(v(-HALF_WIDTH + 0.005, f32::MIN, -HALF_DEPTH + 0.005));
        p.max = p.max.min(v(HALF_WIDTH - 0.005, f32::MAX, HALF_DEPTH - 0.005));
    }
    all
}

/// Fits out the inside of a `stone_cottage` built at `base` facing `facing`, and wires it. Returns
/// the index of its supply in `Context::electrics`.
pub fn fit_out(ctx: &mut Context, base: Vec3, facing: f32) -> usize {
    let turn = Quat::from_rotation_y(facing);
    let at = |x: f32, y: f32, z: f32| base + turn * Vec3::new(x, y, z);

    // bare boards over the ground, and the frame stands on them
    let boards = Body::new_static(Shape::cuboid(Vec3::new(HALF_WIDTH, 0.01, HALF_DEPTH))).with_position(at(0.0, -0.01, 0.0)).with_rotation(turn);
    let ground = ctx.spawn(boards, Material { color: PINE.color * 0.7, ..PINE });

    let pieces = frame();
    let ids: Vec<ObjectId> = pieces
        .iter()
        .map(|p| {
            let body = Body::new_dynamic(Shape::cuboid((p.max - p.min) * 0.5), p.stuff.density()).with_position(base + turn * ((p.min + p.max) * 0.5)).with_rotation(turn).with_friction(0.6);
            p.stuff.spawn(ctx, body)
        })
        .collect();
    let handle = |ctx: &Context, i: usize| ctx.objects.get(ids[i]).unwrap().body.unwrap();
    let on_stairs = |p: &Piece| p.max.y < UPSTAIRS - 0.1 && p.max.x < STAIRWELL[1] && p.min.z > -HALF_DEPTH + STUD_DEPTH && p.max.z < STAIRWELL[3] && p.stuff != Stuff::Plasterboard;
    for i in 0..pieces.len() {
        for j in i + 1..pieces.len() {
            let Some((normal, center, width, depth)) = shared_face((pieces[i].min, pieces[i].max), (pieces[j].min, pieces[j].max)) else { continue };
            // nails every so often in timber, screws through board that pull out far sooner
            let board = pieces[i].stuff == Stuff::Plasterboard || pieces[j].stuff == Stuff::Plasterboard;
            let force = if board { 900.0 } else { 3500.0 };
            let (a, b) = (handle(ctx, i), handle(ctx, j));
            let at = base + turn * center;
            // the stairs are glued and wedged together, so they don't fold up sideways
            let joint = if on_stairs(&pieces[i]) && on_stairs(&pieces[j]) { JointDesc::weld(at).breakable(force) } else { fixed_on(at, turn * normal, width.min(depth), force) };
            ctx.world.add_joint(a, b, joint);
        }
    }
    // nailed down, or losing one joint would make the whole frame something cut loose and wake it all
    let ground = ctx.objects.get(ground).unwrap().body.unwrap();
    for (i, p) in pieces.iter().enumerate().filter(|(_, p)| p.min.y < 1e-3) {
        let foot = ((p.min + p.max) * 0.5).with_y(0.0);
        let width = (p.max.x - p.min.x).min(p.max.z - p.min.z);
        let joint = if on_stairs(p) { JointDesc::weld(base + turn * foot).breakable(3500.0) } else { fixed_on(base + turn * foot, Vec3::Y, width, 3500.0) };
        ctx.world.add_joint(ground, handle(ctx, i), joint);
    }
    // Tie floor joists, central beam and wall head plates into the masonry walls so floors brace the stone.
    for (i, p) in pieces.iter().enumerate() {
        if p.stuff != Stuff::Timber {
            continue;
        }
        let body = handle(ctx, i);
        let is_joist = (p.min.y - CEILING).abs() < 1e-4 && p.max.z - p.min.z > 2.0;
        let is_beam = (p.min.y - (CEILING - 0.12)).abs() < 1e-4 && p.max.x - p.min.x > 5.0;
        let is_head_plate = (p.max.y - CEILING).abs() < 1e-4 && p.max.x - p.min.x > 2.0 && p.max.z - p.min.z < 0.2;
        if is_joist {
            let mid_x = (p.min.x + p.max.x) * 0.5;
            let mid_y = (p.min.y + p.max.y) * 0.5;
            if p.min.z < -HALF_DEPTH + 0.1 {
                tie_to_masonry(ctx, body, at(mid_x, mid_y, p.min.z), turn * Vec3::NEG_Z);
            }
            if p.max.z > HALF_DEPTH - 0.1 {
                tie_to_masonry(ctx, body, at(mid_x, mid_y, p.max.z), turn * Vec3::Z);
            }
        } else if is_beam {
            let mid_y = (p.min.y + p.max.y) * 0.5;
            let mid_z = (p.min.z + p.max.z) * 0.5;
            tie_to_masonry(ctx, body, at(p.min.x, mid_y, mid_z), turn * Vec3::NEG_X);
            tie_to_masonry(ctx, body, at(p.max.x, mid_y, mid_z), turn * Vec3::X);
        } else if is_head_plate {
            let mid_x = (p.min.x + p.max.x) * 0.5;
            let mid_y = (p.min.y + p.max.y) * 0.5;
            let mid_z = (p.min.z + p.max.z) * 0.5;
            tie_to_masonry(ctx, body, at(mid_x, mid_y, mid_z), turn * Vec3::Z * mid_z.signum());
        }
    }
    freeze(ctx, &ids);
    bond_into(ctx, &ids);

    let lamp =|x: f32, y: f32, z: f32| PointLight { position: Vec3::new(x, y, z), radius: 5.0, color: Vec3::new(1.0, 0.82, 0.6), intensity: 5.0 };
    let mut place = |item: fn(&mut Context, Vec3, f32) -> Vec<ObjectId>, x: f32, y: f32, z: f32, turned: f32| item(ctx, at(x, y, z), facing + turned)[0];
    use std::f32::consts::{FRAC_PI_2, PI};
    // living room, left of the partition
    place(rug, -1.75, 0.0, 0.9, FRAC_PI_2);
    place(sofa, -1.75, RUG, 1.35, PI);
    place(coffee_table, -1.75, RUG, 0.5, PI);
    let television = place(television, -2.75, 0.0, -0.42, FRAC_PI_2);
    // kitchen
    let oven = place(oven, 1.2, 0.0, -1.53, 0.0);
    place(sink_unit, 1.85, 0.0, -1.53, 0.0);
    let washer = place(washing_machine, 2.6, 0.0, -1.53, 0.0);
    let fridge = place(fridge, 2.74, 0.0, 1.0, -FRAC_PI_2);
    place(dining_table, 2.3, 0.0, -0.3, FRAC_PI_2);
    // bedroom over the kitchen, bathroom over the living room
    place(double_bed, 1.6, UPSTAIRS, 0.82, PI);
    place(chest_of_drawers, 0.2, UPSTAIRS, -1.62, 0.0);
    place(wardrobe, 2.4, UPSTAIRS, -1.53, 0.0);
    place(toilet, -1.2, UPSTAIRS, 1.48, PI);
    place(basin, -2.0, UPSTAIRS, 1.6, PI);

    let spawn_fitting = |ctx: &mut Context, half: Vec3, x: f32, y: f32, z: f32, material: Material| {
        ctx.spawn(Body::new_static(Shape::cuboid(half)).with_position(at(x, y, z)).with_rotation(turn), material)
    };
    let unit = spawn_fitting(ctx, Vec3::new(0.03, 0.12, 0.2), 0.75 - WALL - 0.031, 1.8, -0.2, WHITE_PLASTIC);
    let lamps = [(-1.2, CEILING), (1.9, CEILING), (1.2, ATTIC), (-1.8, ATTIC)].map(|(x, y)| spawn_fitting(ctx, Vec3::new(0.07, 0.04, 0.07), x, y - 0.06, 0.2, WHITE_PLASTIC));
    // cables run along the joists and down the studs nearest what they feed
    let near = |x: f32, y: f32, z: f32| {
        let middle = |p: &Piece| (p.min + p.max) * 0.5;
        let distance = |p: &Piece| middle(p).distance_squared(Vec3::new(x, y, z));
        ids[pieces.iter().enumerate().filter(|(_, p)| p.stuff == Stuff::Timber).min_by(|a, b| distance(a.1).total_cmp(&distance(b.1))).unwrap().0]
    };
    // a door to each doorway, hung on the stud beside it
    let house = ctx.electrics.len();
    for (x, y, z, tall, out) in [(0.75, 0.0, 0.5, 2.0f32, 1.35f32), (-0.6, UPSTAIRS, -0.3, ATTIC - 0.1 - UPSTAIRS, 1.35)] {
        let across = turn * Quat::from_rotation_y(-FRAC_PI_2);
        hang_door(ctx, at(x, y, z), across, tall, out, near(x, y + 1.0, z - STUD_WIDTH * 0.5), PINE);
    }
    // and a switch by each for the room it's in, at 1.2 m
    for (light, (x, y, z, side)) in [(0.75 - WALL, 0.0, 1.45, -1.0f32), (0.75 + WALL, 0.0, 1.45, 1.0), (-0.6 + WALL, UPSTAIRS, 0.65, 1.0), (-0.6 - WALL, UPSTAIRS, 0.65, -1.0)].into_iter().enumerate() {
        fit_switch(ctx, at(x + side * 0.006, y + 1.2, z), turn * Quat::from_rotation_y(side * FRAC_PI_2), house, 0, light);
    }
    let mut supply = Electrics::new(ctx, unit);
    let run = [near(0.75, 1.0, -0.2), near(-0.6, CEILING, 0.2), near(-1.2, CEILING, 0.2), near(1.9, CEILING, 0.2), near(0.6, 3.2, -1.0), near(-0.6, 3.5, 1.0)];
    supply
        .circuit(ctx, "lights", 6.0, &run)
        .light("living room light", 60.0, lamps[0], 3, lamp(0.0, -0.15, 0.0))
        .light("kitchen light", 60.0, lamps[1], 4, lamp(0.0, -0.15, 0.0))
        .light("bedroom light", 60.0, lamps[2], 5, lamp(0.0, -0.15, 0.0))
        .light("bathroom light", 40.0, lamps[3], 6, lamp(0.0, -0.15, 0.0));
    let screen = PointLight { position: Vec3::new(0.0, 0.3, 0.3), radius: 2.5, color: Vec3::new(0.5, 0.7, 1.0), intensity: 1.5 };
    supply.circuit(ctx, "living room sockets", 32.0, &[near(0.75, 0.4, -0.2), near(-1.0, 0.3, 1.9), near(-2.6, 0.3, 1.9)]).light("television", 120.0, television, 3, screen);
    supply
        .circuit(ctx, "kitchen sockets", 32.0, &[near(0.75, 0.4, -0.6), near(1.2, 0.5, -1.9), near(2.6, 0.5, -1.9), near(2.9, 0.5, 1.9)])
        .plug_in("washing machine", 2000.0, washer, 3)
        .plug_in("fridge", 150.0, fridge, 4);
    supply.circuit(ctx, "cooker", 32.0, &[near(0.75, 1.0, -1.0), near(1.2, 0.5, -1.9)]).plug_in("oven", 3000.0, oven, 2);
    ctx.electrics.push(supply);
    ctx.electrics.len() - 1
}

fn tie_to_masonry(ctx: &mut Context, body: BodyHandle, end_world: Vec3, outward: Vec3) {
    let mut best: Option<(BodyHandle, f32)> = None;
    let lo = end_world - Vec3::splat(0.18);
    let hi = end_world + Vec3::splat(0.18);
    ctx.world.query_aabb(lo, hi, |h| {
        if h == body {
            return;
        }
        let is_masonry = ctx.object_of(h).and_then(|id| ctx.objects.get(id)).is_some_and(|o| o.mortar.is_some());
        if !is_masonry {
            return;
        }
        if let Some(b) = ctx.world.body(h) {
            let d2 = b.position.distance_squared(end_world);
            if best.is_none_or(|(_, best_d2)| d2 < best_d2) {
                best = Some((h, d2));
            }
        }
    });
    if let Some((stone, _)) = best {
        let mut joint = JointDesc::ball(end_world).breakable(45_000.0).bearing(outward, 0.08).tolerates(0.018);
        joint.collide_connected = true;
        ctx.world.add_joint(body, stone, joint);
    }
}

/// Fits out an arbitrary rectangular masonry building at `origin` rotated by `yaw`.
/// `kind`: 0 = House/Cottage/Terrace, 1 = Shop/Pub, 2 = Chapel/Church/Hall, 3 = Garage/Barn.
#[allow(clippy::too_many_arguments)]
pub fn fit_out_building(
    ctx: &mut Context,
    origin: Vec3,
    yaw: f32,
    width: f32,
    depth: f32,
    eaves: f32,
    storeys: usize,
    kind: u8,
) -> Vec<ObjectId> {
    use std::f32::consts::{FRAC_PI_2, PI};
    let turn = Quat::from_rotation_y(yaw);
    let inv_turn = turn.inverse();
    let at = |x: f32, y: f32, z: f32| origin + turn * Vec3::new(x, y, z);

    let half_w = (width * 0.5 - 0.52).max(0.5);
    let half_d = (depth * 0.5 - 0.52).max(0.5);
    let mut ids = Vec::new();

    // Detect internal stone pilasters so upper floor joists/boards never overlap them.
    let mut pier_xs: Vec<(f32, f32)> = Vec::new();
    let extent = Vec3::new(half_w.max(half_d) + 0.5, eaves, half_w.max(half_d) + 0.5);
    ctx.world.query_aabb(origin - extent.with_y(0.0), origin + extent, |h| {
        let Some(id) = ctx.object_of(h) else { return };
        if ctx.objects.get(id).is_none_or(|o| o.mortar.is_none()) {
            return;
        }
        let Some(b) = ctx.world.body(h) else { return };
        let local = inv_turn * (b.position - origin);
        if local.y > 0.2 && local.y < eaves && local.z.abs() > half_d - 0.24 && local.z.abs() < half_d - 0.02 {
            let interval = (local.x - 0.23, local.x + 0.23);
            if !pier_xs.iter().any(|&(a, b)| (a - interval.0).abs() < 0.1 && (b - interval.1).abs() < 0.1) {
                pier_xs.push(interval);
            }
        }
    });
    let hits_pier = |x0: f32, x1: f32| pier_xs.iter().any(|&(p0, p1)| x0 < p1 && x1 > p0);

    // Ground floor floorboards.
    let ground_body = Body::new_static(Shape::cuboid(Vec3::new(half_w, 0.01, half_d))).with_position(at(0.0, -0.01, 0.0)).with_rotation(turn);
    let ground_id = ctx.spawn(ground_body, Material { color: PINE.color * 0.7, ..PINE });
    let ground_handle = ctx.objects.get(ground_id).unwrap().body.unwrap();
    ids.push(ground_id);

    let mut frame_pieces: Vec<(Vec3, Vec3, Stuff, ObjectId, BodyHandle)> = Vec::new();
    #[allow(clippy::too_many_arguments)]
    fn spawn_piece(
        ctx: &mut Context,
        origin: Vec3,
        turn: Quat,
        ids: &mut Vec<ObjectId>,
        frame_pieces: &mut Vec<(Vec3, Vec3, Stuff, ObjectId, BodyHandle)>,
        min: Vec3,
        max: Vec3,
        stuff: Stuff,
    ) -> BodyHandle {
        let body = Body::new_dynamic(Shape::cuboid((max - min) * 0.5), stuff.density())
            .with_position(origin + turn * ((min + max) * 0.5))
            .with_rotation(turn)
            .with_friction(0.6);
        let id = stuff.spawn(ctx, body);
        let h = ctx.objects.get(id).unwrap().body.unwrap();
        ids.push(id);
        frame_pieces.push((min, max, stuff, id, h));
        h
    }

    let has_upper = storeys >= 2 && half_w >= 1.8 && half_d >= 1.5;
    let floor_y = if has_upper { (eaves / storeys as f32).clamp(2.3, 3.6) } else { eaves };
    let mut stairwell = None;

    if has_upper {
        let sx0 = -half_w + 0.35;
        let sx1 = (sx0 + 2.2).min(-0.3);
        let sz0 = -half_d + 0.25;
        let sz1 = (sz0 + 0.85).min(-0.15);
        let has_stairs = sx1 - sx0 > 1.3 && sz1 - sz0 > 0.65;
        if has_stairs {
            stairwell = Some((sx0, sx1, sz0, sz1));
        }

        // Central longitudinal spine beam under the joists, tied into end masonry walls.
        for (x0, x1) in lengths(-half_w + 0.015, half_w - 0.015, 3.2) {
            let bh = spawn_piece(ctx, origin, turn, &mut ids, &mut frame_pieces, Vec3::new(x0, floor_y - 0.28, -0.045), Vec3::new(x1, floor_y - 0.16, 0.045), Stuff::Timber);
            if (x0 - (-half_w + 0.015)).abs() < 0.01 {
                tie_to_masonry(ctx, bh, at(x0, floor_y - 0.22, 0.0), turn * Vec3::NEG_X);
            }
            if (x1 - (half_w - 0.015)).abs() < 0.01 {
                tie_to_masonry(ctx, bh, at(x1, floor_y - 0.22, 0.0), turn * Vec3::X);
            }
        }

        // Transverse floor joists tied into front and back masonry walls as a structural diaphragm.
        let mut jx = -half_w + 0.4;
        while jx <= half_w - 0.4 {
            if !hits_pier(jx - 0.03, jx + 0.03) {
                let z0 = if has_stairs && jx > sx0 - 0.04 && jx < sx1 + 0.04 { sz1 + 0.01 } else { -half_d + 0.015 };
                let z1 = half_d - 0.015;
                if z1 - z0 > 0.8 {
                    let jh = spawn_piece(ctx, origin, turn, &mut ids, &mut frame_pieces, Vec3::new(jx - 0.025, floor_y - 0.16, z0), Vec3::new(jx + 0.025, floor_y - 0.02, z1), Stuff::Timber);
                    if z0 < -half_d + 0.05 {
                        tie_to_masonry(ctx, jh, at(jx, floor_y - 0.09, z0), turn * Vec3::NEG_Z);
                    }
                    tie_to_masonry(ctx, jh, at(jx, floor_y - 0.09, z1), turn * Vec3::Z);
                }
            }
            jx += 0.75;
        }

        // Upper floorboards on top of joists, split cleanly around stairwell and pilasters.
        let x_cuts: Vec<f32> = if has_stairs {
            vec![-half_w + 0.015, sx0, sx1, half_w - 0.015]
        } else {
            vec![-half_w + 0.015, half_w - 0.015]
        };
        for xw in x_cuts.windows(2) {
            for (bx0, bx1) in lengths(xw[0], xw[1], 2.5) {
                let in_stair_x = has_stairs && bx0 >= sx0 - 0.01 && bx1 <= sx1 + 0.01;
                let z_bands: Vec<(f32, f32)> = if in_stair_x {
                    vec![(sz1, half_d - 0.22), (half_d - 0.22, half_d - 0.015)]
                } else {
                    vec![(-half_d + 0.015, -half_d + 0.22), (-half_d + 0.22, half_d - 0.22), (half_d - 0.22, half_d - 0.015)]
                };
                for (z0, z1) in z_bands {
                    if z1 - z0 < 0.08 {
                        continue;
                    }
                    let is_edge = z0 < -half_d + 0.21 || z1 > half_d - 0.21;
                    if is_edge && hits_pier(bx0, bx1) {
                        // Split around pilaster piers along the perimeter strip.
                        let mut seg_x = bx0;
                        let mut sorted_piers = pier_xs.clone();
                        sorted_piers.sort_by(|a, b| a.0.total_cmp(&b.0));
                        for (p0, p1) in sorted_piers {
                            if p0 > seg_x + 0.08 && p0 < bx1 {
                                spawn_piece(ctx, origin, turn, &mut ids, &mut frame_pieces, Vec3::new(seg_x, floor_y - 0.02, z0), Vec3::new(p0, floor_y, z1), Stuff::Boards);
                            }
                            seg_x = seg_x.max(p1);
                        }
                        if bx1 - seg_x > 0.08 {
                            spawn_piece(ctx, origin, turn, &mut ids, &mut frame_pieces, Vec3::new(seg_x, floor_y - 0.02, z0), Vec3::new(bx1, floor_y, z1), Stuff::Boards);
                        }
                    } else {
                        spawn_piece(ctx, origin, turn, &mut ids, &mut frame_pieces, Vec3::new(bx0, floor_y - 0.02, z0), Vec3::new(bx1, floor_y, z1), Stuff::Boards);
                    }
                }
            }
        }

        // Stairs rising inside the stairwell.
        if has_stairs {
            let steps = 8usize;
            let step_dx = (sx1 - sx0) / steps as f32;
            let step_dy = floor_y / (steps + 1) as f32;
            let mut prev_step: Option<BodyHandle> = None;
            for s in 0..steps {
                let x1 = sx1 - step_dx * s as f32;
                let x0 = x1 - step_dx;
                let y = step_dy * (s + 1) as f32;
                let sh = spawn_piece(ctx, origin, turn, &mut ids, &mut frame_pieces, Vec3::new(x0, y - 0.03, sz0 + 0.02), Vec3::new(x1, y, sz1 - 0.02), Stuff::Boards);
                if s == 0 {
                    ctx.world.add_joint(ground_handle, sh, JointDesc::weld(at(x1, 0.0, (sz0 + sz1) * 0.5)).breakable(4000.0));
                }
                if let Some(prev) = prev_step {
                    ctx.world.add_joint(prev, sh, JointDesc::weld(at(x1, y - step_dy * 0.5, (sz0 + sz1) * 0.5)).breakable(4000.0));
                }
                prev_step = Some(sh);
            }
        }
    }

    // Internal plasterboard partition wall with a central doorway for houses and shops/pubs.
    let mut partition_x: Option<f32> = None;
    let mut doorway: Option<(f32, f32, f32)> = None;
    if (kind == 0 || kind == 1) && width <= 14.0 && half_w >= 2.3 && half_d >= 1.6 {
        let px = if let Some((_, sx1, _, _)) = stairwell {
            (sx1 + 0.9).clamp(0.0, half_w - 1.5)
        } else {
            0.0
        };
        partition_x = Some(px);
        let top_y = if has_upper { floor_y - 0.29 } else { (eaves - 0.25).min(2.6) };
        let wall_d = half_d - 0.24;
        if top_y > 2.15 && wall_d > 0.7 {
            let (near, far) = (px - 0.04, px + 0.04);
            let door_z = 0.45f32.min(wall_d - 0.25);
            for (z0, z1) in [(-wall_d, -door_z), (door_z, wall_d)] {
                spawn_piece(ctx, origin, turn, &mut ids, &mut frame_pieces, Vec3::new(near, 0.0, z0), Vec3::new(far, top_y, z0 + 0.04), Stuff::Timber);
                spawn_piece(ctx, origin, turn, &mut ids, &mut frame_pieces, Vec3::new(near, 0.0, z1 - 0.04), Vec3::new(far, top_y, z1), Stuff::Timber);
                spawn_piece(ctx, origin, turn, &mut ids, &mut frame_pieces, Vec3::new(near - 0.012, 0.0, z0), Vec3::new(near, top_y, z1), Stuff::Plasterboard);
                spawn_piece(ctx, origin, turn, &mut ids, &mut frame_pieces, Vec3::new(far, 0.0, z0), Vec3::new(far + 0.012, top_y, z1), Stuff::Plasterboard);
            }
            let head_y = 2.0f32.min(top_y - 0.15);
            doorway = Some((px, door_z, head_y));
            spawn_piece(ctx, origin, turn, &mut ids, &mut frame_pieces, Vec3::new(near, head_y, -door_z), Vec3::new(far, head_y + 0.04, door_z), Stuff::Timber);
            if top_y - (head_y + 0.04) > 0.08 {
                spawn_piece(ctx, origin, turn, &mut ids, &mut frame_pieces, Vec3::new(near - 0.012, head_y + 0.04, -door_z), Vec3::new(far + 0.012, top_y, door_z), Stuff::Plasterboard);
            }
        }
    }

    // Joint adjacent frame pieces together and nail bottom pieces to the ground slab.
    for i in 0..frame_pieces.len() {
        for j in i + 1..frame_pieces.len() {
            let (a_min, a_max, a_stuff, _, ah) = frame_pieces[i];
            let (b_min, b_max, b_stuff, _, bh) = frame_pieces[j];
            let Some((normal, center, fw, fd)) = shared_face((a_min, a_max), (b_min, b_max)) else { continue };
            let force = if a_stuff == Stuff::Plasterboard || b_stuff == Stuff::Plasterboard { 900.0 } else { 3500.0 };
            ctx.world.add_joint(ah, bh, fixed_on(at(center.x, center.y, center.z), turn * normal, fw.min(fd), force));
        }
    }
    for &(p_min, p_max, _, _, ph) in &frame_pieces {
        if p_min.y < 0.01 {
            let foot = ((p_min + p_max) * 0.5).with_y(0.0);
            let w = (p_max.x - p_min.x).min(p_max.z - p_min.z);
            ctx.world.add_joint(ground_handle, ph, fixed_on(at(foot.x, foot.y, foot.z), Vec3::Y, w, 3500.0));
        }
    }
    freeze(ctx, &ids);
    bond_into(ctx, &ids);

    // A door in the partition's doorway, hung on the stud beside it.
    if let Some((px, door_z, head_y)) = doorway {
        let post = frame_pieces
            .iter()
            .filter(|p| p.2 == Stuff::Timber)
            .min_by(|a, b| {
                let to = |p: &(Vec3, Vec3, Stuff, ObjectId, BodyHandle)| ((p.0 + p.1) * 0.5).distance_squared(Vec3::new(px, 1.0, -door_z));
                to(a).total_cmp(&to(b))
            })
            .map(|p| p.3);
        if let Some(post) = post {
            hang_door(ctx, at(px, 0.0, -door_z), turn * Quat::from_rotation_y(-FRAC_PI_2), head_y, 1.35, post, PINE);
        }
    }

    // Ceiling lamps, on a circuit from a consumer unit by the front door with a switch each.
    let lamp_y = if has_upper { floor_y - 0.22 } else { eaves - 0.15 };
    let lamps: Vec<ObjectId> = (if half_w > 3.5 { vec![-half_w * 0.45, half_w * 0.45] } else { vec![0.0] })
        .into_iter()
        .map(|lx| ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(0.10, 0.03, 0.10))).with_position(at(lx, lamp_y, 0.5)).with_rotation(turn), WHITE_PLASTIC))
        .collect();
    ids.extend(&lamps);
    let front = half_d + 0.02;
    let unit = ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(0.2, 0.12, 0.03))).with_position(at(half_w * 0.5, 1.7, front - 0.031)).with_rotation(turn), WHITE_PLASTIC);
    ids.push(unit);
    let house = ctx.electrics.len();
    let mut supply = Electrics::new(ctx, unit);
    let light = PointLight { position: Vec3::new(0.0, -0.15, 0.0), radius: (half_w.max(half_d) * 0.9).clamp(4.0, 8.0), color: Vec3::new(1.0, 0.82, 0.6), intensity: 5.0 };
    let circuit = supply.circuit(ctx, "lights", 6.0, &lamps);
    for (i, &lamp) in lamps.iter().enumerate() {
        circuit.light("ceiling light", 60.0, lamp, i + 1, light);
    }
    ctx.electrics.push(supply);
    for i in 0..lamps.len() {
        fit_switch(ctx, at(half_w * 0.5 - 0.3 + 0.12 * i as f32, 1.2, front - 0.006), turn * Quat::from_rotation_y(PI), house, 0, i);
    }

    // Furnish according to building kind, staying clear of walls, pilasters, stairs and partitions.
    let mut spawn_furniture = |item: fn(&mut Context, Vec3, f32) -> Vec<ObjectId>, x: f32, y: f32, z: f32, turned: f32| {
        if x.abs() > half_w - 0.6 || z.abs() > half_d - 0.55 {
            return;
        }
        if partition_x.is_some_and(|px| (x - px).abs() < 0.45) {
            return;
        }
        // the stairs below, or the hole they come up through
        if stairwell.is_some_and(|(sx0, sx1, sz0, sz1)| x > sx0 - 0.35 && x < sx1 + 0.35 && z > sz0 - 0.25 && z < sz1 + 0.25) {
            return;
        }
        ids.extend(item(ctx, at(x, y, z), yaw + turned));
    };

    if half_w >= 1.8 && half_d >= 1.4 {
        match kind {
            // 0: House / Cottage / Terrace bay
            0 => {
                if width > 14.0 {
                    let bays = (width / 5.5).round().max(2.0) as usize;
                    let bay_w = (half_w * 2.0) / bays as f32;
                    for b in 0..bays {
                        let bx = -half_w + bay_w * (b as f32 + 0.5);
                        spawn_furniture(sofa, bx - 0.7, 0.0, (half_d - 1.1).clamp(0.3, 1.0), PI);
                        spawn_furniture(coffee_table, bx - 0.7, 0.0, -0.35, 0.0);
                        spawn_furniture(dining_table, bx + 0.9, 0.0, 0.0, FRAC_PI_2);
                        spawn_furniture(dining_chair, bx + 0.3, 0.0, 0.0, FRAC_PI_2);
                        spawn_furniture(kitchen_unit, bx + 0.9, 0.0, -half_d + 0.68, 0.0);
                        if has_upper {
                            spawn_furniture(double_bed, bx + 0.6, floor_y, 0.35, PI);
                            spawn_furniture(wardrobe, bx - 0.9, floor_y, -half_d + 0.68, 0.0);
                        }
                    }
                } else {
                    let lx = (-half_w * 0.45).min(-1.1);
                    let rx = (half_w * 0.48).max(1.1);
                    spawn_furniture(rug, lx, 0.0, 0.55, FRAC_PI_2);
                    spawn_furniture(sofa, lx, RUG, 0.95, PI);
                    spawn_furniture(coffee_table, lx, RUG, 0.15, 0.0);
                    spawn_furniture(oven, rx - 0.4, 0.0, -half_d + 0.68, 0.0);
                    spawn_furniture(kitchen_unit, rx + 0.35, 0.0, -half_d + 0.68, 0.0);
                    spawn_furniture(dining_table, rx, 0.0, 0.35, FRAC_PI_2);
                    spawn_furniture(dining_chair, rx - 0.6, 0.0, 0.35, FRAC_PI_2);
                    if has_upper {
                        spawn_furniture(double_bed, rx, floor_y, 0.4, PI);
                        spawn_furniture(wardrobe, rx + 0.3, floor_y, -half_d + 0.68, 0.0);
                        spawn_furniture(chest_of_drawers, (partition_x.unwrap_or(0.0) + 0.6).min(rx - 0.8), floor_y, -half_d + 0.68, 0.0);
                    }
                }
            }
            // 1: Shop / Pub
            1 => {
                let lx = (-half_w * 0.45).min(-1.1);
                let rx = (half_w * 0.45).max(1.1);
                spawn_furniture(counter, lx, 0.0, -half_d + 1.25, 0.0);
                spawn_furniture(bookcase, lx, 0.0, -half_d + 0.58, 0.0);
                spawn_furniture(crate_box, lx - 1.1, 0.0, -half_d + 0.7, 0.0);
                spawn_furniture(dining_table, rx, 0.0, 0.4, 0.0);
                spawn_furniture(dining_chair, rx - 0.85, 0.0, 0.4, FRAC_PI_2);
                spawn_furniture(dining_chair, rx + 0.85, 0.0, 0.4, -FRAC_PI_2);
                spawn_furniture(bench, rx, 0.0, -0.5, 0.0);
                if has_upper {
                    spawn_furniture(double_bed, rx, floor_y, 0.4, PI);
                    spawn_furniture(wardrobe, rx, floor_y, -half_d + 0.68, 0.0);
                    spawn_furniture(dining_table, lx + 0.3, floor_y, 0.4, 0.0);
                }
            }
            // 2: Chapel / Church / Hall
            2 => {
                spawn_furniture(counter, half_w - 1.3, 0.0, 0.0, -FRAC_PI_2);
                let start_x = (-half_w + 1.8).max(stairwell.map_or(-half_w, |(_, sx1, _, _)| sx1 + 0.6));
                let mut x = start_x;
                while x <= half_w - 2.6 {
                    for z in [-1.15f32, 1.15] {
                        if z.abs() < half_d - 0.7 {
                            spawn_furniture(bench, x, 0.0, z, FRAC_PI_2);
                        }
                    }
                    x += 1.4;
                }
                if has_upper && half_w >= 3.5 {
                    spawn_furniture(dining_table, 0.0, floor_y, 0.5, 0.0);
                    spawn_furniture(bench, 0.0, floor_y, -0.6, 0.0);
                }
            }
            // 3: Garage / Barn
            _ => {
                spawn_furniture(counter, half_w * 0.35, 0.0, -half_d + 0.75, 0.0);
                spawn_furniture(bookcase, -half_w * 0.4, 0.0, -half_d + 0.62, 0.0);
                spawn_furniture(crate_box, half_w * 0.45, 0.0, 0.5, 0.15);
                spawn_furniture(crate_box, half_w * 0.45 - 0.7, 0.0, 0.55, -0.1);
                if half_w >= 3.0 {
                    spawn_furniture(crate_box, -half_w * 0.4, 0.0, 0.5, 0.0);
                }
            }
        }
    }

    ids
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ballistics::R762X39;
    #[cfg(windows)]
    use crate::context::tests::with_test_context;
    use crate::structures::{stone_cottage, HAM_STONE, Mortar};

    #[cfg(windows)]
    fn cottage(ctx: &mut Context) -> Vec<ObjectId> {
        ctx.clear();
        ctx.world = glengine_physics::World::new();
        ctx.seed = 7;
        let ids = stone_cottage(ctx, Vec3::ZERO, 0.0, HAM_STONE, Mortar::LIME.weathered(0.8), 7);
        fit_out(ctx, Vec3::ZERO, 0.0);
        ids
    }

    #[cfg(windows)]
    fn step_six_seconds(ctx: &mut Context) {
        for _ in 0..360 {
            ctx.step_physics(1.0 / 60.0);
        }
    }

    #[cfg(windows)]
    fn fire_hits(ctx: &mut Context, hits: impl IntoIterator<Item = Vec3>, dir: Vec3, distance: f32) {
        for hit in hits {
            ctx.fire(&R762X39, hit - dir * distance, dir, 1.0);
        }
    }

    #[cfg(windows)]
    fn circle_hits(center: Vec3, count: usize, radius: f32) -> impl Iterator<Item = Vec3> {
        (0..count).map(move |i| {
            let angle = std::f32::consts::TAU * i as f32 / count as f32;
            center + Vec3::new(angle.cos() * radius, angle.sin() * radius, 0.0)
        })
    }

    #[cfg(windows)]
    fn frame_object(ctx: &Context, p: &Piece) -> Option<ObjectId> {
        let center = (p.min + p.max) * 0.5;
        let size = p.max - p.min;
        ctx.world.bodies().find_map(|(body, b)| {
            (b.position == center && matches!(&b.shape, Shape::Hull(hull) if hull.max - hull.min == size)).then(|| ctx.object_of(body).unwrap())
        })
    }

    #[cfg(windows)]
    fn upper_floor(ctx: &Context, pieces: &[Piece]) -> Vec<(ObjectId, Vec3)> {
        pieces
            .iter()
            .filter(|p| p.stuff == Stuff::Boards && p.min.y > UPSTAIRS - 0.03)
            .filter_map(|p| frame_object(ctx, p).map(|id| (id, (p.min + p.max) * 0.5)))
            .collect()
    }

    #[cfg(windows)]
    #[test]
    fn nothing_put_in_the_house_is_inside_anything_else() {
        with_test_context(|ctx| {
            cottage(ctx);
            // their boxes are them, unlike the roof's
            let square = |b: &Body| [Vec3::X, Vec3::Y].iter().all(|&axis| (b.rotation * axis).abs().max_element() > 0.9999);
            let boxes = ctx.world.bodies().filter(|(_, b)| !matches!(b.shape, Shape::Plane) && square(b)).map(|(h, b)| (h, b.is_dynamic(), b.aabb())).collect::<Vec<_>>();
            let mut inside = Vec::new();
            for (i, &(a, a_moves, (a_min, a_max))) in boxes.iter().enumerate() {
                for &(b, b_moves, (b_min, b_max)) in &boxes[i + 1..] {
                    let deep = (a_max.min(b_max) - a_min.max(b_min)).min_element();
                    if deep > 0.004 && (a_moves || b_moves) && !ctx.world.body_joints(a).iter().any(|j| ctx.world.body_joints(b).contains(j)) {
                        inside.push((deep * 1000.0, (a_min, a_max), (b_min, b_max)));
                    }
                }
            }
            for (deep, a, b) in &inside {
                eprintln!("{deep:.0} mm: {:.2} {:.2} in {:.2} {:.2}", a.0, a.1, b.0, b.1);
            }
            assert!(inside.is_empty(), "{} things are inside others", inside.len());
        });
    }

    #[cfg(windows)]
    #[test]
    fn opening_the_doors_disturbs_nothing() {
        with_test_context(|ctx| {
            cottage(ctx);
            let places = ctx.world.bodies().filter(|(_, b)| b.is_dynamic()).map(|(h, b)| (h, b.position)).collect::<Vec<_>>();
            let doors = ctx.doors.iter().filter_map(|d| ctx.objects.get(d.object)?.body).collect::<Vec<_>>();
            for i in 0..ctx.doors.len() {
                crate::fixtures::Fixture::Door(i).work(ctx);
            }
            for _ in 0..180 {
                ctx.step_physics(1.0 / 60.0);
            }
            let moved = places.iter().filter(|(h, at)| !doors.contains(h) && ctx.world.body(*h).is_none_or(|b| b.position.distance(*at) > 0.02)).map(|p| p.1).collect::<Vec<_>>();
            assert!(moved.is_empty(), "opening the doors moved {} things: {moved:.2?}", moved.len());
        });
    }

    #[cfg(windows)]
    #[test]
    fn the_inside_stands_wide_awake() {
        with_test_context(|ctx| {
            // the house itself and everything below the attic ridge: stone, roof, frame, doors and furniture
            let mut house = cottage(ctx);
            house.extend(frame().iter().filter_map(|p| frame_object(ctx, p)));
            let mut handles = house
                .iter()
                .filter_map(|&id| ctx.objects.get(id)?.body)
                .filter_map(|h| ctx.world.body(h).map(|b| (h, b.position)))
                .collect::<Vec<_>>();
            let known = handles.iter().map(|&(h, _)| h).collect::<Vec<_>>();
            handles.extend(
                ctx.world
                    .bodies()
                    .filter(|(h, b)| b.is_dynamic() && b.position.y < ATTIC + 0.5 && !known.contains(h))
                    .map(|(h, b)| (h, b.position)),
            );
            for &(h, _) in &handles {
                ctx.world.body_mut(h).unwrap().wake();
            }
            for _ in 0..120 {
                ctx.step_physics(1.0 / 60.0);
            }
            let fell = handles
                .iter()
                .filter(|(h, at)| ctx.world.body(*h).is_none_or(|b| b.position.distance(*at) > 0.1))
                .map(|(h, at)| (*at, ctx.world.body(*h).map(|b| b.position - *at)))
                .collect::<Vec<_>>();
            assert!(fell.is_empty(), "{} things fell or broke: {fell:.2?}", fell.len());
        });
    }

    #[cfg(windows)]
    #[test]
    fn stone_cottage_stands_after_rifle_wall_hits() {
        with_test_context(|ctx| {
            let cottage = cottage(ctx);

            let stone = cottage
                .iter()
                .filter_map(|&id| ctx.objects.get(id).and_then(|o| o.body.map(|body| (body, o.material.surface))))
                .filter(|&(_, surface)| surface == glengine_render::Surface::Stone)
                .map(|(body, _)| (body, ctx.world.body(body).unwrap().position))
                .collect::<Vec<_>>();
            let roof = stone.iter().copied().filter(|&(_, at)| at.y > ATTIC).collect::<Vec<_>>();
            let pieces = frame();
            let upper_floor = upper_floor(ctx, &pieces);
            let hits = circle_hits(Vec3::new(0.0, 2.55, 2.5), 12, 0.4).collect::<Vec<_>>();
            fire_hits(ctx, hits.iter().copied(), Vec3::NEG_Z, 3.0);
            step_six_seconds(ctx);

            let far_moved = stone.iter().filter(|&&(body, at)| {
                hits.iter().all(|hit| at.distance(*hit) > 0.6) && ctx.world.body(body).is_some_and(|b| b.position.distance(at) > 0.05)
            }).count();
            assert_eq!(far_moved, 0, "{far_moved} distant stones moved too far");
            assert!(roof.iter().all(|&(body, at)| ctx.world.body(body).is_some_and(|b| b.position.y > at.y - 0.05)), "roof dropped");
            assert!(upper_floor.iter().all(|&(id, at)| ctx.objects.get(id).and_then(|o| ctx.world.body(o.body?)).is_some_and(|b| b.position.y > at.y - 0.05)), "upper floor dropped");
        });
    }

    #[cfg(windows)]
    #[test]
    fn brick_wall_stands_after_thirty_rifle_hits() {
        with_test_context(|ctx| {
            ctx.clear();
            ctx.world = glengine_physics::World::new();
            ctx.seed = 7;
            let wall = crate::structures::brick_wall(ctx, Vec3::ZERO, 4.0, 3.0, 0.0, Mortar::CEMENT);
            let bricks = wall
                .iter()
                .filter_map(|&id| ctx.objects.get(id).and_then(|o| o.body))
                .map(|body| (body, ctx.world.body(body).unwrap().position))
                .collect::<Vec<_>>();
            let hits = circle_hits(Vec3::new(0.0, 1.7, 0.0), 30, 0.75).collect::<Vec<_>>();
            fire_hits(ctx, hits.iter().copied(), Vec3::NEG_Z, 3.0);
            step_six_seconds(ctx);

            assert!(bricks.iter().all(|&(body, at)| ctx.world.body(body).is_some_and(|b| b.position.y > at.y - 0.05)), "brick wall dropped");
        });
    }

    #[cfg(windows)]
    #[test]
    fn inside_stud_wall_stands_after_six_rifle_hits() {
        with_test_context(|ctx| {
            cottage(ctx);
            let partition = ctx
                .world
                .bodies()
                .filter(|&(_, b)| b.position.x > 0.70 && b.position.x < 0.84 && b.position.y < 2.2)
                .map(|(body, b)| (body, b.position))
                .collect::<Vec<_>>();
            let hits = (0..6).map(|i| Vec3::new(0.77, 1.2 + i as f32 * 0.15, -1.5));
            fire_hits(ctx, hits, Vec3::NEG_X, 0.8);
            step_six_seconds(ctx);

            assert!(partition.iter().all(|&(body, at)| ctx.world.body(body).is_some_and(|b| b.position.y > at.y - 0.05)), "inside stud wall dropped");
        });
    }

    #[cfg(windows)]
    #[test]
    fn one_joist_shot_out_keeps_the_floor_up() {
        with_test_context(|ctx| {
            cottage(ctx);
            let pieces = frame();
            let floor = upper_floor(ctx, &pieces);
            let joist = pieces
                .iter()
                .find(|p| p.stuff == Stuff::Timber && (p.min.y - CEILING).abs() < 1e-4 && p.max.z - p.min.z > 2.0 && p.min.x.abs() < 0.5)
                .and_then(|p| frame_object(ctx, p))
                .unwrap();
            let body = ctx.objects.get(joist).unwrap().body.unwrap();
            let point = ctx.world.body(body).unwrap().position;
            assert!(ctx.damage(joist, point, Vec3::NEG_Y, 200.0));
            step_six_seconds(ctx);
            let dropped = floor
                .iter()
                .filter_map(|&(id, at)| ctx.objects.get(id).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).filter(|b| b.position.y <= at.y - 0.1).map(|b| (at, b.position)))
                .collect::<Vec<_>>();
            assert!(dropped.is_empty(), "floor dropped after one joist was removed: {dropped:?}");
        });
    }

    #[cfg(windows)]
    #[test]
    fn a_floor_with_most_supports_gone_sags_and_comes_down() {
        with_test_context(|ctx| {
            cottage(ctx);
            let pieces = frame();
            let floor = upper_floor(ctx, &pieces);
            let mut supports = pieces
                .iter()
                .filter(|p| {
                    (p.stuff == Stuff::Timber && (p.min.y - CEILING).abs() < 1e-4 && p.max.z - p.min.z > 2.0)
                        || (p.stuff == Stuff::Timber && (p.min.y - (CEILING - 0.12)).abs() < 1e-4 && p.max.x - p.min.x > 5.0)
                        || (p.stuff == Stuff::Timber && p.min.y < 0.01 && p.max.y > CEILING - 0.2 && p.min.z < 0.1 && p.max.z > -0.1)
                        // and the inside wall, which holds it up too
                        || (p.max.y < CEILING && (p.min.x + p.max.x - 1.5).abs() < 0.2 && p.max.y - p.min.y > 1.0)
                })
                .filter_map(|p| frame_object(ctx, p))
                .collect::<Vec<_>>();
            supports.sort_by_key(|id| id.to_bits());
            supports.dedup();
            for id in supports {
                ctx.despawn(id);
            }
            for _ in 0..60 {
                ctx.step_physics(1.0 / 60.0);
            }
            let sagged = floor.iter().any(|&(id, at)| ctx.objects.get(id).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).is_some_and(|b| b.position.y < at.y - 0.03));
            assert!(sagged, "floor did not sag after most supports were removed");
            for _ in 0..300 {
                ctx.step_physics(1.0 / 60.0);
            }
            let down = floor.iter().filter(|&&(id, at)| ctx.objects.get(id).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).is_some_and(|b| b.position.y < at.y - 0.15)).count() * 2 > floor.len();
            // down onto the wall plates and what else is left, at least
            assert!(down, "floor did not come down after most supports were removed");
        });
    }

    #[test]
    fn nothing_in_the_frame_is_inside_anything_else() {
        let pieces = frame();
        for (i, a) in pieces.iter().enumerate() {
            assert!((a.max - a.min).min_element() > 0.005, "piece {i} is flat: {} to {}", a.min, a.max);
            for (j, b) in pieces.iter().enumerate().skip(i + 1) {
                let overlap = (a.max.min(b.max) - a.min.max(b.min)).min_element();
                assert!(overlap < 0.005, "pieces {i} ({} to {}) and {j} ({} to {}) overlap {overlap}", a.min, a.max, b.min, b.max);
            }
        }
    }

    #[test]
    fn every_piece_rests_on_something() {
        let pieces = frame();
        for p in pieces.iter().filter(|p| p.min.y > 0.01) {
            let touching = pieces.iter().filter(|q| shared_face((p.min, p.max), (q.min, q.max)).is_some()).count();
            assert!(touching > 0, "nothing holds up {} to {}", p.min, p.max);
        }
    }
    /// The cottage's bodies that have gone or moved more than 5 cm six seconds after a round through `hit` going
    /// `dir`, and how many there were.
    #[cfg(windows)]
    fn shifted_by(hit: Vec3, dir: Vec3) -> (usize, usize) {
        let mut out = (0, 0);
        with_test_context(|ctx| {
            cottage(ctx);
            ctx.spawn(Body::new_static(Shape::Plane), glengine_render::Material::CONCRETE);
            for _ in 0..30 {
                ctx.step_physics(1.0 / 60.0);
            }
            let before: Vec<_> = ctx.world.bodies().filter(|(_, b)| b.is_dynamic()).map(|(h, b)| (h, b.position)).collect();
            ctx.fire(&R762X39, hit - dir * 6.0, dir, 1.0);
            step_six_seconds(ctx);
            let moved = before.iter().filter(|(h, at)| ctx.world.body(*h).is_none_or(|b| b.position.distance(*at) > 0.05)).count();
            out = (moved, before.len());
        });
        out
    }

    #[cfg(windows)]
    #[test]
    fn one_rifle_round_brings_nothing_down() {
        let shots = [
            ("front wall", Vec3::new(-1.0, 1.2, 2.5), Vec3::NEG_Z),
            ("upstairs floor", Vec3::new(1.0, UPSTAIRS, 0.5), Vec3::new(0.2, 1.0, 0.1).normalize()),
            ("room", Vec3::new(0.5, 0.6, 0.0), Vec3::new(-0.3, -0.1, -1.0).normalize()),
        ];
        for (name, hit, dir) in shots {
            let (moved, of) = shifted_by(hit, dir);
            println!("{name}: {moved} of {of} bodies moved");
            assert!(moved <= 6, "one round at the {name} moved {moved} of {of} bodies");
        }
    }

    /// The frame is nailed into the stone it's built in, and stands as one stiff thing with it: a joist and the stone
    /// it's tied to are in one group. A cannonball through the front wall where the joists are tied in holes it and
    /// leaves the floor over it up, and the frame's ties aren't taken for a stone's bed by what judges a wall.
    #[cfg(windows)]
    #[test]
    fn the_frame_and_the_stone_it_is_tied_into_are_one_piece() {
        with_test_context(|ctx| {
            cottage(ctx);
            let pieces = frame();
            let floor = upper_floor(ctx, &pieces);
            let joists: Vec<BodyHandle> = pieces.iter()
                .filter(|p| p.stuff == Stuff::Timber && (p.min.y - CEILING).abs() < 1e-4 && p.max.z - p.min.z > 2.0)
                .filter_map(|p| ctx.objects.get(frame_object(ctx, p)?)?.body)
                .collect();
            let masonry = |h: BodyHandle| ctx.object_of(h).and_then(|id| ctx.objects.get(id)).is_some_and(|o| o.mortar.is_some());
            let ties: Vec<(BodyHandle, BodyHandle)> = ctx.world.joints()
                .filter_map(|(_, j)| [(j.a, j.b), (j.b, j.a)].into_iter().find(|&(a, b)| joists.contains(&a) && masonry(b)))
                .collect();
            assert!(!ties.is_empty(), "no joist is tied into the stone");
            for &(joist, stone) in &ties {
                assert!(ctx.world.group_of(joist).is_some() && ctx.world.group_of(joist) == ctx.world.group_of(stone), "a joist and the stone it's tied to are apart");
            }
            for _ in 0..30 {
                ctx.step_physics(1.0 / 60.0);
            }
            let at = Vec3::new(-1.0, CEILING + 0.1, HALF_DEPTH + 0.6);
            let ball = Body::new_dynamic(Shape::sphere(0.18), 7800.0).with_position(at + Vec3::Z * 0.5).with_velocity(Vec3::NEG_Z * 35.0);
            ctx.spawn(ball, Material::STEEL);
            let before = ctx.world.times;
            for _ in 0..180 {
                ctx.step_physics(1.0 / 60.0);
            }
            let (steps, joints, awake) = (ctx.world.times.steps - before.steps, ctx.world.times.joints - before.joints, ctx.world.times.awake - before.awake);
            println!("over 3 s after the ball: {:.0} joints and {:.0} bodies awake a step", joints as f32 / steps as f32, awake as f32 / steps as f32);
            let dropped: Vec<_> = floor.iter()
                .filter_map(|&(id, at)| ctx.objects.get(id).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).filter(|b| b.position.y <= at.y - 0.1).map(|b| (at, b.position)))
                .collect();
            assert!(dropped.is_empty(), "the floor came down: {dropped:?}");
        });
    }
}
