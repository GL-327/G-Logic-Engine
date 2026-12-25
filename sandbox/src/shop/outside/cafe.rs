//! The mall's cafe, as photographs 6 and 18 have it: an island open on three sides, a plum wall behind it with the town drawn on it,
//! pale panels round its edge, a counter in the middle under hanging signs, leather chairs with their backs to the panels, and tables.
//! What stands where among the tables is a guess.

use super::letters::{self, Line};
use super::mall::{open_sides, plain, BLACK, CAFE_CEILING, CEILING_AT, FAR_END, LIFTS, MURAL_AT, STEEL, WHITE};
use super::posters::{Poster, Posters};
use super::scene::{Frame, Scene, Skin};
use crate::shop::shelving::slab;
use crate::shop::stuff::{self, Stuff};
use glengine::glam::{Quat, Vec2, Vec3};
use glengine::physics::Rng;
use glengine::render::{Material, MeshData, Surface};
use glengine::{Context, Kit};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

const fn m(r: f32, g: f32, b: f32, rough: f32, surface: Surface) -> Material {
    Material::new(Vec3::new(r, g, b), rough, 0.0, surface)
}
const PLUM: Material = m(0.27, 0.112, 0.2, 0.8, Surface::Plain);
/// The panels: pale oak laminate, gone greyish, with a brighter edge.
const LAMINATE: Material = m(0.42, 0.355, 0.29, 0.5, Surface::Wood);
const EDGING: Material = m(0.5, 0.31, 0.13, 0.5, Surface::Wood);
const OAK: Material = m(0.52, 0.34, 0.16, 0.45, Surface::Wood);
const LEATHER: Material = m(0.022, 0.015, 0.013, 0.42, Surface::Plain);
const SEAT: Material = m(0.13, 0.13, 0.135, 0.5, Surface::Plain);
const POT: Material = m(0.1, 0.11, 0.125, 0.5, Surface::Plain);
const LEAF: Material = m(0.03, 0.085, 0.022, 0.75, Surface::Foliage);
const CASE: Material = m(0.76, 0.77, 0.77, 0.4, Surface::Plain);

/// The middle of the counter, on the customers' side of it.
const COUNTER: Vec3 = Vec3::new(54.6, 0.0, -7.6);
/// The round tables, each with four chairs, and the low ones between two leather chairs: where, and which way round.
const TABLES: [(f32, f32, f32); 9] = [(48.4, -11.6, 0.2), (51.0, -14.4, 0.6), (48.2, -7.2, 0.0), (48.6, -2.6, 0.4), (51.6, -1.2, 0.1), (47.9, 1.9, 0.7), (50.6, 2.4, 0.3), (57.6, -14.4, 0.78), (56.6, -9.9, 0.1)];
const LOUNGE: [(f32, f32); 3] = [(53.6, -2.4), (56.2, -5.2), (58.6, -8.0)];

/// Where people sit in it, and the way each faces: one or two at every table.
pub fn seats() -> Vec<(Vec3, Vec3)> {
    let mut seats = Vec::new();
    for (k, &(x, z, turn)) in TABLES.iter().enumerate() {
        let way = Quat::from_rotation_y(turn) * Vec3::X;
        for side in [&[1.0f32, -1.0][..], &[1.0], &[-1.0]][k % 3] {
            seats.push((Vec3::new(x, 0.0, z) + way * 0.68 * *side, way * -side));
        }
    }
    seats
}

/// A box of a kit, with whatever's been drawn since its last part.
pub fn part(kit: &mut Kit, low: Vec3, high: Vec3, material: Material, stuff: Stuff) {
    slab(&mut kit.mesh, low, high, material);
    kit.part(low, high, stuff.breaks, stuff.gives, stuff.substance, stuff.density);
}

pub fn build(ctx: &mut Context, s: &mut Scene, posters: &Posters) {
    back_wall(ctx, s, posters);
    panels(ctx, s, posters);
    counter(ctx, s, posters);
    seating(ctx);
    boards(ctx, s, posters);
    for (x, z) in [(61.0, -11.9), (47.9, 9.2), (47.6, 24.0), (47.6, 33.0)] {
        plant(ctx, s, Vec3::new(x, 0.0, z));
    }
}

/// The plum wall with the mural along it, which goes on across the back of the lifts, and at its far end a plum corner with a door.
fn back_wall(ctx: &mut Context, s: &mut Scene, posters: &Posters) {
    use Poster::*;
    const HIGH: f32 = 4.2;
    let f = Frame::east(MURAL_AT, 0.0);
    let (from, to) = (FAR_END.1, LIFTS[1].z);
    let each = (from - to) / 6.0;
    for (k, piece) in [Cone, Foundry, Works, Library, Market, Street].into_iter().enumerate() {
        let z = from - each * (k as f32 + 0.5);
        let mut print = MeshData::default();
        posters.hang(&mut print, piece, Vec3::new(MURAL_AT + 0.004, 0.5 * HIGH, z), Vec3::X, Vec2::new(each, HIGH), 0.0);
        s.dressed(ctx, f, [z - 0.5 * each, z + 0.5 * each], [0.0, CAFE_CEILING + 0.1], [-0.3, 0.0], plain(WHITE), Some(stuff::BOARD), &print);
    }
    // the lifts' shaft, the last of the mural on this side of it and on the other their doors
    let long = LIFTS[1].z - LIFTS[0].z;
    let mut print = MeshData::default();
    posters.hang(&mut print, TownHall, Vec3::new(LIFTS[1].x + 0.004, 0.5 * HIGH, LIFTS[0].z + 0.5 * long), Vec3::X, Vec2::new(long, HIGH), 0.0);
    let shaft = Frame::west(LIFTS[0].x, LIFTS[0].z);
    s.dressed(ctx, shaft, [0.0, long], [0.0, CAFE_CEILING + 0.1], [LIFTS[0].x - LIFTS[1].x, 0.0], plain(WHITE), Some(stuff::BLOCKWORK), &print);
    let mut signs = MeshData::default();
    for u in [1.35, 3.45] {
        for side in [-0.655, 0.005] {
            s.block(ctx, shaft, [u + side, u + side + 0.65], [0.0, 2.1], [0.0, 0.03], plain(STEEL), true);
        }
        s.block(ctx, shaft, [u - 0.72, u + 0.72], [2.1, 2.16], [0.0, 0.05], plain(STEEL), false);
    }
    s.block(ctx, shaft, [1.3, 3.5], [2.42, 2.78], [0.0, 0.05], plain(super::looks::NAVY_METAL), true);
    let wide = letters::width("Customer Lift", 0.17);
    letters::letters(&mut signs, "Customer Lift", Line { depth: 0.006, ..Line::facing(shaft.at(2.4 - 0.5 * wide, 2.53, 0.05), Vec3::Z, 0.17) }, letters::WHITE_LIT);
    s.draw(shaft.at(2.4, 2.0, 0.0), &signs);

    // the corner at the far end: plum outside, with the kitchen's door
    let (f, _) = open_sides()[0];
    s.block(ctx, f, [0.0, 5.28], [0.0, CEILING_AT], [-0.3, -0.08], plain(PLUM), true);
    s.block(ctx, f, [1.6, 2.7], [0.0, 2.12], [-0.08, -0.05], plain(EDGING), false);
    s.block(ctx, f, [1.68, 2.62], [0.02, 2.05], [-0.06, -0.02], plain(OAK), true);
    s.block(ctx, f, [1.68, 2.62], [0.02, 0.3], [-0.02, -0.012], plain(STEEL), false);
    s.quad([f.at(1.8, 1.0, -0.015), f.at(1.98, 1.0, -0.015), f.at(1.98, 1.85, -0.015), f.at(1.8, 1.85, -0.015)], f.out, WHITE);
}

/// Along the open sides, outside the columns: panels a metre high, taller where they carry posters, a steel rail at the foot of each.
fn panels(ctx: &mut Context, s: &mut Scene, posters: &Posters) {
    let sides = open_sides();
    let mut mesh = MeshData::default();
    let skin = Skin { outer: LAMINATE, inner: LAMINATE, edge: EDGING };
    // which side, from where to where, and whether it has a taller piece in it
    for (side, u, tall) in [(0, [6.3, 8.7], false), (0, [9.5, 10.6], false), (0, [12.6, 14.6], false), (0, [15.0, 18.4], true), (0, [20.2, 23.0], true), (1, [6.4, 10.0], true), (2, [1.0, 3.6], false)] {
        let f = sides[side].0;
        s.block(ctx, f, u, [0.09, 1.12], [0.03, 0.1], skin, true);
        for at in [u[0] + 0.1, u[1] - 0.14] {
            s.block(ctx, f, [at, at + 0.04], [0.0, 0.09], [0.04, 0.09], plain(STEEL), false);
        }
        mesh.append(&glengine::tube(f.at(u[0] - 0.05, 0.2, 0.2), f.at(u[1] + 0.05, 0.2, 0.2), 0.022, 0.022, 8, STEEL));
        for at in [u[0] + 0.15, 0.5 * (u[0] + u[1]), u[1] - 0.15] {
            mesh.append(&glengine::tube(f.at(at, 0.0, 0.2), f.at(at, 0.2, 0.2), 0.014, 0.014, 6, STEEL));
        }
        if !tall {
            continue;
        }
        let right = Vec3::Y.cross(f.out);
        // seen from outside, u may run either way: `on` counts from the left
        let long = u[1] - u[0];
        let left = if right.dot(f.along) > 0.0 { u[0] } else { u[1] };
        let on = |x: f32| left + x * right.dot(f.along);
        let (a, b) = (on(0.32 * long), on(0.68 * long));
        let mut print = MeshData::default();
        let up = 0.5 * (a + b);
        posters.hang(&mut print, Poster::Breakfast, f.at(up, 1.36, 0.108), f.out, Vec2::new(0.8, 0.62), 0.0);
        posters.hang(&mut print, Poster::Dots, f.at(up, 0.7, 0.108), f.out, Vec2::new(0.8, 0.6), 0.0);
        posters.hang(&mut print, Poster::Notice, f.at(on(0.84 * long), 0.86, 0.108), f.out, Vec2::new(0.3, 0.38), 0.0);
        if side == 1 {
            for (line, y) in [("Welcome to", 0.92), ("your Cafe", 0.76)] {
                let wide = letters::width(line, 0.115);
                letters::letters(&mut print, line, Line { depth: 0.004, weight: 0.2, ..Line::facing(f.at(on(0.16 * long), y, 0.1) - right * 0.5 * wide, right, 0.115) }, BLACK);
            }
        } else {
            posters.hang(&mut print, if u[0] < 18.0 { Poster::Chocolate } else { Poster::Wrap }, f.at(on(0.15 * long), 0.68, 0.108), f.out, Vec2::new(0.56, 0.78), 0.0);
        }
        s.dressed(ctx, f, [a.min(b), a.max(b)], [1.12, 1.72], [0.03, 0.1], skin, Some(stuff::CHIPBOARD), &print);
    }
    // where it's open at the corner there's a timber rail on white posts to queue along
    for (f, u) in [(sides[1].0, [0.6, 5.0]), (sides[0].0, [24.2, 26.6])] {
        mesh.append(&glengine::tube(f.at(u[0], 0.98, -0.9), f.at(u[1], 0.98, -0.9), 0.03, 0.03, 8, OAK));
        for k in 0..4 {
            let at = u[0] + (u[1] - u[0]) * k as f32 / 3.0;
            mesh.append(&glengine::tube(f.at(at, 0.0, -0.9), f.at(at, 0.97, -0.9), 0.02, 0.02, 7, WHITE));
        }
        s.collider(ctx, f, u, [0.0, 1.0], [-0.93, -0.87], stuff::RAILING);
    }
    s.draw(Vec3::new(56.0, 1.0, -6.0), &mesh);
}

/// The counter: tills and a glass case of cakes along its front, warm shelves behind, a white fridge of drinks beside it, plants along the
/// top, and over it the boxes that say where to order.
fn counter(ctx: &mut Context, s: &mut Scene, posters: &Posters) {
    let c = COUNTER;
    let p = |x: f32, y: f32, z: f32| c + Vec3::new(x, y, z);
    let mut rng = Rng::new(0xCAFE);
    let mut k = Kit::default();
    // its front and top, with a dark kick at the foot
    slab(&mut k.mesh, Vec3::new(-0.75, 0.0, -3.0), Vec3::new(-0.04, 0.1, 3.0), BLACK);
    part(&mut k, Vec3::new(-0.8, 0.1, -3.0), Vec3::new(0.0, 0.9, 3.0), LAMINATE, stuff::CHIPBOARD);
    part(&mut k, Vec3::new(-0.84, 0.9, -3.04), Vec3::new(0.04, 0.94, 3.04), CASE, stuff::CHIPBOARD);
    // the case: cakes on a lit shelf behind glass, and a menu's worth of pictures along the front under it
    posters.hang(&mut k.mesh, Poster::Cakes, Vec3::new(-0.12, 1.14, -1.2), Vec3::X, Vec2::new(2.6, 0.36), 0.32);
    part(&mut k, Vec3::new(-0.66, 0.94, -2.5), Vec3::new(-0.13, 1.34, 0.1), CASE, stuff::PLASTIC);
    for (n, z) in [-2.2, -1.3, -0.4].into_iter().enumerate() {
        posters.hang(&mut k.mesh, [Poster::Breakfast, Poster::Wrap, Poster::Chocolate][n], Vec3::new(0.004, 0.52, z), Vec3::X, Vec2::new(0.8, 0.6), 0.0);
    }
    for z in [0.8, 1.9] {
        slab(&mut k.mesh, Vec3::new(-0.42, 0.94, z - 0.06), Vec3::new(-0.34, 1.08, z + 0.06), BLACK);
        part(&mut k, Vec3::new(-0.42, 1.08, z - 0.18), Vec3::new(-0.38, 1.36, z + 0.18), BLACK, stuff::PLASTIC);
        part(&mut k, Vec3::new(-0.7, 0.94, z - 0.2), Vec3::new(-0.45, 1.02, z + 0.2), BLACK, stuff::PLASTIC);
    }
    // the shelves behind it, two of them lit warm, and the coffee machine
    posters.hang(&mut k.mesh, Poster::Cakes, Vec3::new(-1.898, 1.26, -0.9), Vec3::X, Vec2::new(3.4, 0.7), 0.42);
    part(&mut k, Vec3::new(-2.35, 0.0, -2.7), Vec3::new(-1.9, 1.66, 0.9), LAMINATE, stuff::CHIPBOARD);
    part(&mut k, Vec3::new(-2.35, 0.0, 1.0), Vec3::new(-1.75, 0.9, 2.9), LAMINATE, stuff::CHIPBOARD);
    slab(&mut k.mesh, Vec3::new(-1.76, 1.0, 1.4), Vec3::new(-1.74, 1.2, 2.2), BLACK);
    part(&mut k, Vec3::new(-2.25, 0.9, 1.3), Vec3::new(-1.76, 1.36, 2.3), STEEL, stuff::SHEET);
    for n in 0..9 {
        let at = Vec3::new(-2.1, 1.66, -2.5 + 0.4 * n as f32);
        sprig(&mut k, at, 0.09 + 0.05 * rng.f32(), &mut rng);
    }
    let solids = [[Vec3::new(-0.84, 0.0, -3.04), Vec3::new(0.04, 0.94, 3.04)], [Vec3::new(-2.35, 0.0, -2.7), Vec3::new(-1.75, 1.66, 2.9)]];
    ctx.spawn_kit(0x7180, &Arc::new(k), c, Quat::IDENTITY, &solids);

    let mut k = Kit::default();
    posters.hang(&mut k.mesh, Poster::Drinks, Vec3::new(0.402, 1.02, 0.0), Vec3::X, Vec2::new(1.16, 1.6), 0.38);
    posters.hang(&mut k.mesh, Poster::Drinks, Vec3::new(0.0, 1.02, 0.652), Vec3::Z, Vec2::new(0.5, 1.6), 0.2);
    part(&mut k, Vec3::new(-0.4, 0.0, -0.65), Vec3::new(0.4, 2.05, 0.65), CASE, stuff::SHEET);
    ctx.spawn_kit(0x7181, &Arc::new(k), p(-1.0, 0.0, 4.3), Quat::IDENTITY, &[[Vec3::new(-0.4, 0.0, -0.65), Vec3::new(0.4, 2.05, 0.65)]]);

    // hanging boxes, their ends cut on the slant
    for (z, poster) in [(-1.7, Poster::OrderPoint), (1.7, Poster::OrderHere)] {
        let f = Frame::east(c.x + 0.15, c.z);
        let mut mesh = MeshData::default();
        let corner = |u: f32, v: f32, w: f32| f.at(z + u, v, w);
        let ends = |v: f32| if v > 2.8 { 1.0 } else { 0.72 };
        for (w, out) in [(0.0, f.out), (-0.7, -f.out)] {
            letters::face(&mut mesh, [corner(-ends(2.5), 2.5, w), corner(ends(2.5), 2.5, w), corner(ends(3.1), 3.1, w), corner(-ends(3.1), 3.1, w)], out, POSTER_GREY);
        }
        for side in [-1.0f32, 1.0] {
            letters::face(&mut mesh, [corner(side * 0.72, 2.5, 0.0), corner(side * 0.72, 2.5, -0.7), corner(side, 3.1, -0.7), corner(side, 3.1, 0.0)], f.along * side, POSTER_GREY);
        }
        letters::face(&mut mesh, [corner(-0.72, 2.5, 0.0), corner(0.72, 2.5, 0.0), corner(0.72, 2.5, -0.7), corner(-0.72, 2.5, -0.7)], Vec3::NEG_Y, POSTER_GREY);
        posters.hang(&mut mesh, poster, corner(-0.3, 2.8, 0.004), f.out, Vec2::new(0.78, 0.5), 0.0);
        posters.hang(&mut mesh, Poster::Wrap, corner(0.42, 2.8, 0.004), f.out, Vec2::new(0.42, 0.42), 0.15);
        for u in [-0.6, 0.6] {
            mesh.append(&glengine::tube(corner(u, 3.1, -0.35), corner(u, CAFE_CEILING, -0.35), 0.008, 0.008, 5, STEEL));
        }
        s.solid_as(ctx, glengine::physics::Body::new_static(glengine::physics::Shape::cuboid(Vec3::new(0.35, 0.3, 0.9))).with_position(corner(0.0, 2.8, -0.35)), &mesh, stuff::SIGN);
    }
}

const POSTER_GREY: Material = m(0.56, 0.5, 0.48, 0.6, Surface::Plain);

/// A small plant in a white pot, for shelves and tables.
fn sprig(k: &mut Kit, at: Vec3, high: f32, rng: &mut Rng) {
    for _ in 0..7 {
        let way = Quat::from_rotation_y(rng.range(0.0, TAU)) * Vec3::new(0.35 * rng.f32() + 0.15, 1.0, 0.0);
        let side = way.cross(Vec3::Y).normalize_or(Vec3::X) * high * 0.16;
        let (root, tip) = (at + Vec3::Y * 0.07, at + Vec3::Y * 0.07 + way * high);
        let middle = root.lerp(tip, 0.55);
        for turn in [1.0, -1.0] {
            letters::face(&mut k.mesh, [root, middle + side, tip, middle - side], side.cross(way) * turn, LEAF);
        }
    }
    part(k, at - Vec3::new(0.045, 0.0, 0.045), at + Vec3::new(0.045, 0.08, 0.045), WHITE, stuff::PLASTIC);
}

/// Tables with grey chairs on steel legs, and leather armchairs in pairs with a low table between.
fn seating(ctx: &mut Context) {
    let mut rng = Rng::new(0x7AB1E);
    let mut set = Kit::default();
    for k in 0..12 {
        let (a, b) = (k as f32 * TAU / 12.0, (k + 1) as f32 * TAU / 12.0);
        let at = |t: f32, y: f32| Vec3::new(0.4 * t.cos(), y, 0.4 * t.sin());
        letters::face(&mut set.mesh, [Vec3::Y * 0.75, at(a, 0.75), at(b, 0.75), at(b, 0.75)], Vec3::Y, OAK);
        letters::face(&mut set.mesh, [at(a, 0.72), at(b, 0.72), at(b, 0.75), at(a, 0.75)], at(0.5 * (a + b), 0.0), EDGING);
    }
    set.mesh.append(&glengine::tube(Vec3::Y * 0.02, Vec3::Y * 0.72, 0.03, 0.03, 8, STEEL));
    part(&mut set, Vec3::new(-0.24, 0.0, -0.24), Vec3::new(0.24, 0.02, 0.24), BLACK, stuff::SHEET);
    sprig(&mut set, Vec3::Y * 0.75, 0.11, &mut rng);
    for turn in 0..4 {
        chair(&mut set, Quat::from_rotation_y(turn as f32 * FRAC_PI_2));
    }
    let set = Arc::new(set);
    let mut solids = vec![[Vec3::new(-0.38, 0.0, -0.38), Vec3::new(0.38, 0.75, 0.38)]];
    solids.extend((0..4).map(|k| {
        let at = Quat::from_rotation_y(k as f32 * FRAC_PI_2) * Vec3::X * 0.68;
        [at - Vec3::new(0.2, 0.0, 0.2), at + Vec3::new(0.2, 0.46, 0.2)]
    }));
    for (x, z, turn) in TABLES {
        ctx.spawn_kit(0x7182, &set, Vec3::new(x, 0.0, z), Quat::from_rotation_y(turn), &solids);
    }
    let mut pair = Kit::default();
    for side in [-1.0f32, 1.0] {
        armchair(&mut pair, Vec3::X * side * 0.98, side);
    }
    part(&mut pair, Vec3::new(-0.3, 0.4, -0.3), Vec3::new(0.3, 0.44, 0.3), EDGING, stuff::CHIPBOARD);
    part(&mut pair, Vec3::new(-0.04, 0.0, -0.04), Vec3::new(0.04, 0.4, 0.04), BLACK, stuff::SHEET);
    let pair = Arc::new(pair);
    let solids = [[Vec3::new(-1.36, 0.0, -0.4), Vec3::new(-0.6, 0.62, 0.4)], [Vec3::new(0.6, 0.0, -0.4), Vec3::new(1.36, 0.62, 0.4)], [Vec3::new(-0.3, 0.0, -0.3), Vec3::new(0.3, 0.44, 0.3)]];
    let along = open_sides()[0].0.along;
    for (x, z) in LOUNGE {
        ctx.spawn_kit(0x7183, &pair, Vec3::new(x, 0.0, z), Quat::from_rotation_y((-along.z).atan2(along.x)), &solids);
    }
}

/// A chair out along x from the middle of its table, turned by `turn` about it.
fn chair(k: &mut Kit, turn: Quat) {
    let p = |x: f32, y: f32, z: f32| turn * Vec3::new(x, y, z);
    for (x, z) in [(0.5, -0.19), (0.5, 0.19), (0.87, -0.2), (0.87, 0.2)] {
        k.mesh.append(&glengine::tube(p(x, 0.0, z), p(if x < 0.6 { 0.52 } else { 0.85 }, 0.44, z * 0.95), 0.011, 0.011, 5, STEEL));
    }
    // a shell of three flats: the seat, the bend and the back
    let sides = [(0.47, 0.46), (0.82, 0.44), (0.88, 0.52), (0.95, 0.86)];
    for pair in sides.windows(2) {
        let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
        let normal = p(-(y1 - y0), x1 - x0, 0.0);
        for (off, turned) in [(0.0, 1.0f32), (-0.018, -1.0)] {
            let lift = normal.normalize_or_zero() * off;
            letters::face(&mut k.mesh, [p(x0, y0, -0.21) + lift, p(x1, y1, -0.21) + lift, p(x1, y1, 0.21) + lift, p(x0, y0, 0.21) + lift], normal * turned, SEAT);
        }
    }
    let (a, b) = (p(0.45, 0.0, -0.22), p(0.96, 0.86, 0.22));
    let stuff = stuff::STOOL;
    k.part(a.min(b), a.max(b), stuff.breaks, stuff.gives, stuff.substance, stuff.density);
}

/// A square leather armchair facing the middle from `side` of it.
fn armchair(k: &mut Kit, at: Vec3, side: f32) {
    let mut cushion = |low: Vec3, high: Vec3| {
        let (a, b) = (at + low * Vec3::new(side, 1.0, 1.0), at + high * Vec3::new(side, 1.0, 1.0));
        k.mesh.append(&glengine::rounded_box(a.min(b), a.max(b), 0.045, LEATHER));
    };
    cushion(Vec3::new(-0.34, 0.06, -0.38), Vec3::new(0.36, 0.3, 0.38));
    cushion(Vec3::new(-0.34, 0.27, -0.25), Vec3::new(0.16, 0.44, 0.25));
    cushion(Vec3::new(0.13, 0.25, -0.38), Vec3::new(0.38, 0.8, 0.38));
    cushion(Vec3::new(-0.33, 0.25, -0.4), Vec3::new(0.2, 0.58, -0.23));
    cushion(Vec3::new(-0.33, 0.25, 0.23), Vec3::new(0.2, 0.58, 0.4));
    let stuff = stuff::STOOL;
    k.part(at + Vec3::new(-0.38, 0.0, -0.4), at + Vec3::new(0.38, 0.8, 0.4), stuff.breaks, stuff.gives, stuff.substance, stuff.density);
}

/// The boards that stand about at its corner: two on the floor and two on easels.
fn boards(ctx: &mut Context, s: &mut Scene, posters: &Posters) {
    // the first stands by the corner column, facing who's coming
    for (at, out, poster, size) in [(Vec3::new(64.9, 0.0, -10.0), Vec3::new(0.93, 0.0, 0.36), Poster::Data, Vec2::new(0.62, 0.95)), (Vec3::new(62.7, 0.0, -20.8), Vec3::new(-0.3, 0.0, 0.95), Poster::Data, Vec2::new(0.55, 0.85))] {
        a_board(ctx, posters, poster, at, out.normalize(), size);
    }
    for (at, out, poster) in [(Vec3::new(59.0, 0.0, -4.9), Vec3::new(0.754, 0.0, 0.657), Poster::MenuBoard), (Vec3::new(48.6, 0.0, 7.4), Vec3::new(0.754, 0.0, 0.657), Poster::Wrap)] {
        easel(ctx, s, posters, poster, at, out);
    }
}

/// A sign of two boards leaning together, in a pale frame.
pub fn a_board(ctx: &mut Context, posters: &Posters, poster: Poster, at: Vec3, out: Vec3, size: Vec2) {
    let mut k = Kit::default();
    for side in [1.0f32, -1.0] {
        let turn = Quat::from_rotation_y(if side > 0.0 { 0.0 } else { PI });
        let up = turn * Vec3::new(0.0, 1.0, -0.3).normalize();
        let right = turn * Vec3::X;
        let out = right.cross(up);
        let middle = turn * Vec3::Z * 0.17 + Vec3::Y * (0.5 * size.y + 0.07);
        let (r, u) = (right * (0.5 * size.x + 0.04), up * (0.5 * size.y + 0.04));
        for (off, way) in [(0.0, 1.0f32), (-0.02, -1.0)] {
            letters::face(&mut k.mesh, [middle - r - u, middle + r - u, middle + r + u, middle - r + u].map(|p| p + out * off), out * way, WHITE);
        }
        posters.lay(&mut k.mesh, poster, middle + out * 0.004, [right, up], size, 0.0);
    }
    let stuff = stuff::SIGN;
    let (low, high) = (Vec3::new(-0.5 * size.x - 0.04, 0.0, -0.34), Vec3::new(0.5 * size.x + 0.04, size.y + 0.1, 0.34));
    k.part(low, high, stuff.breaks, glengine::Gives::Whole, stuff.substance, stuff.density * 0.15);
    ctx.spawn_kit(0x7190_0000 + ((poster as u64) << 8) + (size.x * 100.0) as u64, &Arc::new(k), at, Quat::from_rotation_y(out.x.atan2(out.z)), &[[low, high]]);
}

/// A board on a timber easel.
fn easel(ctx: &mut Context, s: &mut Scene, posters: &Posters, poster: Poster, at: Vec3, out: Vec3) {
    let right = Vec3::Y.cross(out);
    let mut mesh = MeshData::default();
    let p = |x: f32, y: f32, w: f32| at + right * x + Vec3::Y * y + out * w;
    for (a, b) in [(p(-0.32, 0.0, 0.18), p(-0.07, 1.75, -0.05)), (p(0.32, 0.0, 0.18), p(0.07, 1.75, -0.05)), (p(0.0, 0.0, -0.5), p(0.0, 1.7, -0.08))] {
        mesh.append(&glengine::tube(a, b, 0.018, 0.018, 5, OAK));
    }
    mesh.append(&glengine::tube(p(-0.36, 0.56, 0.14), p(0.36, 0.56, 0.14), 0.02, 0.02, 5, OAK));
    let up = (Vec3::Y - out * 0.13).normalize();
    let face = right.cross(up);
    posters.lay(&mut mesh, poster, p(0.0, 1.14, 0.1), [right, up], Vec2::new(0.78, 1.12), 0.0);
    posters.lay(&mut mesh, Poster::Notice, p(0.0, 1.14, 0.1) - face * 0.012, [-right, up], Vec2::new(0.78, 1.12), 0.0);
    let body = glengine::physics::Body::new_static(glengine::physics::Shape::cuboid(Vec3::new(0.3, 0.85, 0.3))).with_position(at + Vec3::Y * 0.85);
    s.solid_as(ctx, body, &mesh, stuff::BLADE);
}

/// A weeping fig as high as a man, in a square grey pot.
fn plant(ctx: &mut Context, s: &mut Scene, at: Vec3) {
    let mut rng = Rng::new((at.x * 91.0 + at.z * 17.0).to_bits() as u64);
    let mut mesh = MeshData::default();
    for (y0, y1, half0, half1) in [(0.0, 0.78, 0.19, 0.27)] {
        let ring = |half: f32, y: f32| [(-half, -half), (half, -half), (half, half), (-half, half)].map(|(x, z)| at + Vec3::new(x, y, z));
        let (low, high) = (ring(half0, y0), ring(half1, y1));
        for k in 0..4 {
            let next = (k + 1) % 4;
            letters::face(&mut mesh, [low[k], low[next], high[next], high[k]], (low[k] + low[next]) * 0.5 - at.with_y(low[k].y), POT);
        }
        letters::face(&mut mesh, high.map(|p| p - Vec3::Y * 0.04), Vec3::Y, m(0.03, 0.02, 0.012, 1.0, Surface::Plain));
    }
    mesh.append(&glengine::tube(at + Vec3::Y * 0.7, at + Vec3::new(0.04, 1.5, 0.02), 0.022, 0.016, 6, EDGING));
    for _ in 0..230 {
        let way = Quat::from_rotation_y(rng.range(0.0, TAU)) * Quat::from_rotation_z(rng.range(-0.9, 1.4)) * Vec3::X;
        let from = at + Vec3::Y * 1.5 + way * rng.range(0.12, 0.52) * Vec3::new(1.0, 0.85, 1.0);
        let tip = from + (way * 0.7 - Vec3::Y * 0.7).normalize() * rng.range(0.09, 0.15);
        let side = (tip - from).cross(way).normalize_or(Vec3::Z) * 0.028;
        let middle = from.lerp(tip, 0.45);
        for turn in [1.0, -1.0] {
            letters::face(&mut mesh, [from, middle + side, tip, middle - side], side.cross(tip - from) * turn, LEAF);
        }
    }
    let body = glengine::physics::Body::new_static(glengine::physics::Shape::cuboid(Vec3::new(0.25, 0.4, 0.25))).with_position(at + Vec3::Y * 0.4);
    s.solid_as(ctx, body, &mesh, stuff::PLANTER);
}
