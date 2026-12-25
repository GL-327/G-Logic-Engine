//! The sales floor and what's fixed to it: shelving, tills, counters, travelators, signs and lights.

use super::goods::{self, ink, TESCO_BLUE, TESCO_RED};
use super::outside::letters::face;
use super::outside::scene::Scene;
use super::outside::{Poster, Posters, BELT_HEAD};
use super::outside::town;
use super::{back, express, fresh, front};
use super::outside::walls::lengths;
use super::plan::*;
use super::shelving::{self, sheet, slab};
use super::signs::{self, Sign, Signs};
use super::stuff::{self, Stuff};
use glengine::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use glengine::physics::{Body, Rng, Shape};
use glengine::render::{Material, MeshData, Room, Surface};
use glengine::{Context, Kit};
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::Arc;

const CREAM: Material = Material::new(Vec3::new(0.76, 0.69, 0.49), 0.7, 0.0, Surface::Plain);
const WHITE: Material = Material::new(Vec3::new(0.78, 0.78, 0.77), 0.5, 0.0, Surface::Plain);
const VINYL: Material = Material::new(Vec3::new(0.64, 0.57, 0.43), 0.1, 0.0, Surface::Vinyl);
const BOARDS: Material = Material::new(Vec3::new(0.52, 0.4, 0.27), 0.42, 0.0, Surface::Wood);
const OAK: Material = Material::new(Vec3::new(0.5, 0.34, 0.19), 0.45, 0.0, Surface::Wood);
const BLACK: Material = Material::new(Vec3::new(0.02, 0.021, 0.024), 0.35, 0.0, Surface::Plain);
const GREY: Material = Material::new(Vec3::new(0.3, 0.31, 0.33), 0.5, 0.0, Surface::Plain);
const CHROME: Material = Material::new(Vec3::new(0.72, 0.73, 0.75), 0.2, 1.0, Surface::Metal);
const YELLOW: Material = Material::new(Vec3::new(0.78, 0.5, 0.02), 0.5, 0.0, Surface::Plain);
const LAMP: Material = Material::new(Vec3::new(1.0, 0.97, 0.9), 0.5, 0.0, Surface::Lamp);
/// The same light over every floor: white, a shade warm, as bright as the sky on a dull day comes out.
const LIGHT: f32 = 0.92;
const TUBES: Vec3 = Vec3::new(1.0, 0.965, 0.88);

pub fn printed(gloss: f32, lit: f32) -> Material {
    Material::new(Vec3::splat(0.8), gloss, lit, Surface::Print)
}

/// Makes what's been drawn of a kit since its last part a box of `stuff`.
pub fn made_of(kit: &mut Kit, low: Vec3, high: Vec3, stuff: Stuff) {
    kit.part(low, high, stuff.breaks, stuff.gives, stuff.substance, stuff.density);
}

/// A plain box of a kit, along with whatever's been drawn since its last part.
pub fn panel(kit: &mut Kit, low: Vec3, high: Vec3, material: Material, stuff: Stuff) {
    slab(&mut kit.mesh, low, high, material);
    made_of(kit, low, high, stuff);
}

/// A box of the building's, drawn and solid.
pub fn fixed(ctx: &mut Context, s: &mut Scene, mesh: &mut MeshData, low: Vec3, high: Vec3, material: Material, stuff: Stuff) {
    slab(mesh, low, high, material);
    s.solid_box(ctx, low, high, stuff);
}

/// A flat board facing `out`, `size` across and high with its middle at `at`, printed on the front and plain behind.
pub fn board(mesh: &mut MeshData, at: Vec3, out: Vec3, size: Vec2, print: u32, places: [Vec2; 2], material: Material) {
    let right = Vec3::Y.cross(out) * size.x * 0.5;
    let up = Vec3::Y * size.y * 0.5;
    mesh.add_print([at - right - up, at + right - up, at + right + up, at - right + up], print, Vec2::new(places[0].x, places[1].y), Vec2::new(places[1].x, places[0].y), material);
}

pub const WHOLE: [Vec2; 2] = [Vec2::ZERO, Vec2::ONE];

/// A sign facing `out`, as `board` draws it, on something solid that goes back `deep` from it.
#[allow(clippy::too_many_arguments)]
fn placard(ctx: &mut Context, s: &mut Scene, mesh: &mut MeshData, at: Vec3, out: Vec3, size: Vec2, print: u32, material: Material, deep: f32) {
    board(mesh, at, out, size, print, WHOLE, material);
    let half = (Vec3::Y.cross(out) * size.x + Vec3::Y * size.y + out * deep).abs() * 0.5;
    let middle = at - out * (0.5 * deep + 0.002);
    s.solid_box(ctx, middle - half, middle + half, stuff::SIGN);
}

/// A wire from the top of something hung up to what it hangs from.
fn wire(ctx: &mut Context, s: &mut Scene, mesh: &mut MeshData, from: Vec3, top: f32) {
    let thin = Vec3::new(0.003, 0.0, 0.003);
    fixed(ctx, s, mesh, from - thin, from.with_y(top) + thin, GREY, stuff::WIRE);
}

/// The places on the sales floor lit alike: under the mezzanine, over it, out to its windows and into the corner tower, and the rest in
/// three parts round them.
fn rooms() -> Vec<Room> {
    let lamps = [long_run_z(0) + 0.5 * RUN_PITCH, RUN_PITCH];
    let room = |low: Vec3, high: Vec3| Room { low, high, color: TUBES, light: LIGHT, lamps, hung: if high.y > LAMPS { LAMPS - 0.03 } else { high.y - 0.11 } };
    vec![
        room(Vec3::new(WEST, 0.0, NORTH), Vec3::new(MEZZANINE_EAST, LOW_CEILING, MEZZANINE_SOUTH)),
        room(Vec3::new(MEZZANINE_EAST, 0.0, NORTH), Vec3::new(EAST, RIDGE, MEZZANINE_SOUTH)),
        room(Vec3::new(WEST, 0.0, MEZZANINE_SOUTH), Vec3::new(EAST, RIDGE, BACK_WALL)),
        room(Vec3::new(YARD_EAST, 0.0, BACK_WALL), Vec3::new(EAST, RIDGE, SOUTH)),
        room(Vec3::new(WEST, MEZZANINE, NORTH - 1.1), Vec3::new(MEZZANINE_EAST, RIDGE, MEZZANINE_SOUTH)),
        room(Vec3::new(-37.6, MEZZANINE, -44.6), Vec3::new(-29.6, RIDGE, NORTH - 1.1)),
    ]
}

/// What's overhead with its lamps, and what they light: the mezzanine's ribbed underside with a double line of tubes down every
/// aisle, and everywhere else the roof's deck on its trusses with rows of short lamps hung from it.
fn overhead(ctx: &mut Context, s: &mut Scene, signs: &Signs) {
    let deck_of = |mesh: &mut MeshData, corners: [Vec3; 4], from: Vec2, to: Vec2| mesh.add_print(corners, signs.print(Sign::Deck), from / 2.4, to / 2.4, printed(0.75, 0.0));
    for (k, room) in rooms().into_iter().enumerate() {
        let (low, high) = (room.low, room.high);
        let mut mesh = MeshData::default();
        let first = ((low.z - room.lamps[0]) / room.lamps[1]).ceil() as i32;
        let rows: Vec<f32> = (first..).map(|k| room.lamps[0] + room.lamps[1] * k as f32).take_while(|&z| z < high.z - 0.1).collect();
        if k == 0 {
            let y = high.y;
            let corners = [Vec3::new(low.x, y, low.z), Vec3::new(high.x, y, low.z), Vec3::new(high.x, y, high.z), Vec3::new(low.x, y, high.z)];
            deck_of(&mut mesh, corners, low.xz(), high.xz());
            for &z in &rows {
                let mut x = low.x + 0.4;
                while x + 1.5 < high.x - 0.2 {
                    for off in [-0.13, 0.13] {
                        slab(&mut mesh, Vec3::new(x, y - 0.08, z + off - 0.05), Vec3::new(x + 1.5, y - 0.055, z + off + 0.05), WHITE);
                        slab(&mut mesh, Vec3::new(x, y - 0.1, z + off - 0.03), Vec3::new(x + 1.5, y - 0.08, z + off + 0.03), LAMP);
                    }
                    x += 1.52;
                }
            }
            s.draw(Vec3::ZERO, &mesh);
            ctx.rooms.push(room);
            continue;
        }
        // the roof's underside, in as many slopes as it has here
        let mut ends = vec![low.x, high.x];
        if low.x < RIDGE_X && RIDGE_X < high.x {
            ends.insert(1, RIDGE_X);
        }
        for pair in ends.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let (ya, yb) = (deck(a) - 0.01, deck(b) - 0.01);
            deck_of(&mut mesh, [Vec3::new(a, ya, low.z), Vec3::new(b, yb, low.z), Vec3::new(b, yb, high.z), Vec3::new(a, ya, high.z)], low.xz().with_x(a), high.xz().with_x(b));
        }
        s.draw(Vec3::ZERO, &mesh);
        // short lamps across every aisle and over the shelving between
        for &z in &rows {
            let count = ((high.x - low.x) / 2.45) as usize;
            for i in 0..count {
                let x = low.x + (high.x - low.x) * (i as f32 + 0.5) / count as f32;
                let (from, to) = (Vec3::new(x - 0.15, LAMPS, z - 0.6), Vec3::new(x + 0.15, LAMPS + 0.06, z + 0.6));
                let mut lamp = MeshData::default();
                slab(&mut lamp, from + Vec3::Y * 0.012, to, WHITE);
                slab(&mut lamp, from + Vec3::new(0.015, 0.0, 0.015), Vec3::new(to.x - 0.015, from.y + 0.012, to.z - 0.015), LAMP);
                for w in [-0.45, 0.45] {
                    slab(&mut lamp, Vec3::new(x - 0.003, to.y, z + w - 0.003), Vec3::new(x + 0.003, deck(x), z + w + 0.003), GREY);
                }
                let body = Body::new_static(Shape::cuboid((to - from) * 0.5)).with_position((from + to) * 0.5);
                s.solid_as(ctx, body, &lamp, stuff::LAMP);
            }
        }
        ctx.rooms.push(room);
    }
    trusses(ctx, s);
}

/// Steel lattice from column to column under the roof: an angle along the bottom, another under the deck, and struts between.
fn trusses(ctx: &mut Context, s: &mut Scene) {
    const PAINT: Material = Material::new(Vec3::new(0.56, 0.55, 0.5), 0.5, 0.0, Surface::Plain);
    let mut lines: HashMap<i32, Vec<f32>> = HashMap::new();
    for at in columns() {
        lines.entry((at.y * 100.0).round() as i32).or_default().push(at.x);
    }
    let mut lines: Vec<(i32, Vec<f32>)> = lines.into_iter().collect();
    lines.sort_by_key(|line| line.0);
    for (z, mut xs) in lines {
        let z = z as f32 / 100.0;
        // it runs from wall to wall, over the columns that stand in it
        xs.retain(|x| x.abs() < EAST - 1.0);
        xs.sort_by(f32::total_cmp);
        let from = if z > BACK_WALL { YARD_EAST } else { WEST };
        let ends: Vec<f32> = std::iter::once(from).chain(xs.into_iter().filter(|&x| x > from + 1.0)).chain([EAST]).collect();
        for pair in ends.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let mut mesh = MeshData::default();
            slab(&mut mesh, Vec3::new(a, TRUSS, z - 0.05), Vec3::new(b, TRUSS + 0.09, z + 0.05), PAINT);
            let count = ((b - a) / 1.2).round().max(1.0) as usize;
            for k in 0..count {
                let at = |k: f32| a + (b - a) * k / count as f32;
                let (foot, head, next) = (at(k as f32), at(k as f32 + 0.5), at(k as f32 + 1.0));
                let top = Vec3::new(head, deck(head) - 0.06, z);
                for end in [foot, next] {
                    mesh.append(&glengine::tube(Vec3::new(end, TRUSS + 0.05, z), top, 0.022, 0.022, 5, PAINT));
                }
            }
            for [x0, x1] in lengths(a, b, 2.4) {
                let (y0, y1) = (deck(x0) - 0.02, deck(x1) - 0.02);
                let side = |z: f32| [Vec3::new(x0, y0 - 0.08, z), Vec3::new(x1, y1 - 0.08, z), Vec3::new(x1, y1, z), Vec3::new(x0, y0, z)];
                let (near, far) = (side(z - 0.04), side(z + 0.04));
                mesh.add_polygon(&[near[3], near[2], near[1], near[0]], Vec3::NEG_Z, PAINT);
                mesh.add_polygon(&far, Vec3::Z, PAINT);
                mesh.add_polygon(&[near[0], near[1], far[1], far[0]], Vec3::NEG_Y, PAINT);
            }
            // to bump into it's its lower half: what gets up there comes from below
            let (low, high) = (Vec3::new(a, TRUSS, z - 0.05), Vec3::new(b, TRUSS + 0.6, z + 0.05));
            s.solid_as(ctx, Body::new_static(Shape::cuboid((high - low) * 0.5)).with_position((low + high) * 0.5), &mesh, stuff::TRUSSWORK);
        }
    }
}

fn floors(ctx: &mut Context, s: &mut Scene, signs: &Signs) {
    let mut floor = MeshData::default();
    let mut tile = |low: Vec2, high: Vec2, y: f32, material: Material| sheet(&mut floor, [Vec3::new(low.x, y, high.y), Vec3::new(high.x, y, high.y), Vec3::new(high.x, y, low.y), Vec3::new(low.x, y, low.y)], material);
    // laid on the slab, which walls.rs pours
    tile(Vec2::new(WEST, NORTH), Vec2::new(EAST + 0.4, BACK_WALL), 0.003, VINYL);
    tile(Vec2::new(YARD_EAST, BACK_WALL), Vec2::new(EAST, SOUTH), 0.003, VINYL);
    for (low, high) in [(Vec2::new(WEST, NORTH), Vec2::new(MEZZANINE_EAST, MEZZANINE_SOUTH)), (Vec2::new(MEZZANINE_EAST, NORTH), Vec2::new(TRAVELATOR_HEAD, TRAVELATORS[1] + 0.9))] {
        let y = MEZZANINE + 0.003;
        let corners = [Vec3::new(low.x, y, high.y), Vec3::new(high.x, y, high.y), Vec3::new(high.x, y, low.y), Vec3::new(low.x, y, low.y)];
        floor.add_print(corners, signs.print(Sign::Planks), Vec2::new(low.x, high.y) / 2.4, Vec2::new(high.x, low.y) / 2.4, printed(0.35, 0.0));
    }
    s.draw(Vec3::ZERO, &floor);

    // the mezzanine's edge is a white band, with glass and a steel rail along it
    let mut mesh = MeshData::default();
    let (deep, landing) = (LOW_CEILING + 0.01, TRAVELATORS[1] + 0.9);
    let slabs = [(Vec3::new(WEST, deep, NORTH), Vec3::new(MEZZANINE_EAST, MEZZANINE, MEZZANINE_SOUTH)), (Vec3::new(MEZZANINE_EAST, deep, NORTH), Vec3::new(TRAVELATOR_HEAD, MEZZANINE, landing))];
    for (low, high) in slabs {
        slab(&mut mesh, low, high, WHITE);
        for [x0, x1] in lengths(low.x, high.x, 6.7) {
            for [z0, z1] in lengths(low.z, high.z, 6.9) {
                s.solid_box(ctx, Vec3::new(x0, low.y, z0), Vec3::new(x1, high.y, z1), stuff::SLAB);
            }
        }
    }
    let edges = [
        (Vec3::new(WEST, MEZZANINE, MEZZANINE_SOUTH), Vec3::new(MEZZANINE_EAST, MEZZANINE, MEZZANINE_SOUTH)),
        (Vec3::new(MEZZANINE_EAST, MEZZANINE, MEZZANINE_SOUTH), Vec3::new(MEZZANINE_EAST, MEZZANINE, landing)),
        (Vec3::new(MEZZANINE_EAST, MEZZANINE, landing), Vec3::new(TRAVELATOR_HEAD, MEZZANINE, landing)),
    ];
    for (from, to) in edges {
        balustrade(ctx, s, &mut mesh, from, to);
    }
    s.draw(Vec3::ZERO, &mesh);
}

/// Panes of toughened glass between steel posts, with a handrail, from one point to another on the level.
fn balustrade(ctx: &mut Context, s: &mut Scene, mesh: &mut MeshData, from: Vec3, to: Vec3) {
    let (along, long) = ((to - from).normalize(), from.distance(to));
    let turn = Quat::from_rotation_arc(Vec3::X, along);
    let panes = (long / 1.5).ceil() as usize;
    let each = long / panes as f32;
    for k in 0..=panes {
        let at = from + along * each * k as f32;
        fixed(ctx, s, mesh, at - Vec3::new(0.02, 0.0, 0.02), at + Vec3::new(0.02, 1.07, 0.02), CHROME, stuff::RAILING);
    }
    let rail = glengine::tube(from + Vec3::Y * 1.1, to + Vec3::Y * 1.1, 0.024, 0.024, 10, CHROME);
    mesh.append(&rail);
    for k in 0..panes {
        let at = from + along * each * (k as f32 + 0.5) + Vec3::Y * 0.56;
        let pane = Body::new_static(Shape::cuboid(Vec3::new(0.5 * each - 0.05, 0.46, 0.005))).with_position(at).with_rotation(turn).with_density(2500.0);
        ctx.spawn_destructible(pane, Material::GLASS, glengine::Destructible::tempered_glass());
    }
    let half = Vec3::new(0.5 * long, 0.03, 0.03);
    s.solid(ctx, Body::new_static(Shape::cuboid(half)).with_position((from + to) * 0.5 + Vec3::Y * 1.1).with_rotation(turn), stuff::RAILING);
}

/// Steel columns, white and open-sided, with a rail bent round each at the height of a trolley's bumper (the survey's seventh
/// photograph). Those under the mezzanine go on up through it.
fn posts(ctx: &mut Context, s: &mut Scene) {
    const HALF: f32 = 0.13;
    let mut stand = |at: Vec2, foot: f32, top: f32| {
        let mut mesh = MeshData::default();
        let at = |x: f32, y: f32, z: f32| Vec3::new(at.x + x, y, at.y + z);
        for z in [-HALF, HALF - 0.017] {
            slab(&mut mesh, at(-HALF, foot, z), at(HALF, top, z + 0.017), WHITE);
        }
        slab(&mut mesh, at(-HALF + 0.022, foot, -HALF + 0.017), at(HALF - 0.022, top, HALF - 0.017), WHITE);
        let round = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, z)| at(x * 0.175, foot + 0.56, z * 0.175));
        for k in 0..4 {
            mesh.append(&glengine::tube(round[k], round[(k + 1) % 4], 0.014, 0.014, 6, CHROME));
        }
        let (low, high) = (at(-HALF, foot, -HALF), at(HALF, top, HALF));
        s.solid_as(ctx, Body::new_static(Shape::cuboid((high - low) * 0.5)).with_position((low + high) * 0.5), &mesh, stuff::COLUMN);
    };
    for at in columns() {
        if at.x < MEZZANINE_EAST && at.y < MEZZANINE_SOUTH {
            stand(at, 0.0, LOW_CEILING);
            stand(at, MEZZANINE, TRUSS);
        } else {
            stand(at, 0.0, TRUSS);
        }
    }
}

/// Each aisle: the middle of it, its two ends, and the departments its two faces belong to.
fn aisles() -> Vec<(f32, [f32; 2], [Department; 2])> {
    let rows = rows();
    let mut found = Vec::new();
    for a in rows.iter().filter(|r| r.facing == Vec3::Z && r.along == Vec3::X && r.bays > 3) {
        let ends = [a.from.x - 0.5 * BAY, a.from.x + (a.bays as f32 - 0.5) * BAY];
        let across = rows.iter().find(|b| b.facing == Vec3::NEG_Z && (1.0..4.2).contains(&(b.from.z - b.depth - a.from.z)) && (b.from.x - a.from.x).abs() < 4.0);
        found.push((a.from.z + 0.5 * RUN_PITCH, ends, [a.department, across.map_or(a.department, |b| b.department)]));
    }
    found
}

/// The boards hanging over both ends of every aisle, and banners along the front.
fn hang_signs(ctx: &mut Context, s: &mut Scene, signs: &Signs) {
    let mut mesh = MeshData::default();
    for (k, (z, ends, _)) in aisles().into_iter().enumerate() {
        let low = z < MEZZANINE_SOUTH && ends[0] < MEZZANINE_EAST - 5.0;
        for (x, out) in [(ends[1] - 0.9, Vec3::X), (ends[0] + 0.9, Vec3::NEG_X)] {
            let low = low && x < MEZZANINE_EAST;
            let (y, size, ceiling) = if low { (2.82, Vec2::new(1.75, 0.67), LOW_CEILING) } else { (3.15, Vec2::new(2.2, 0.85), deck(x)) };
            let at = Vec3::new(x, y, z);
            for side in [out, -out] {
                board(&mut mesh, at + side * 0.012, side, size, signs.aisle(k), WHOLE, printed(0.45, 0.0));
            }
            let half = Vec3::new(0.01, 0.5 * size.y, 0.5 * size.x);
            s.solid_box(ctx, at - half, at + half, stuff::SIGN);
            for w in [-0.4, 0.4] {
                wire(ctx, s, &mut mesh, at + Vec3::new(0.0, 0.5 * size.y, w * size.x), ceiling);
            }
        }
    }
    // discs for members' prices hang along the cross aisles
    for k in 0..9 {
        for x in [23.4, -7.1] {
            let at = Vec3::new(x, 4.4, -30.0 + 5.6 * k as f32);
            if at.x < MEZZANINE_EAST && at.z < MEZZANINE_SOUTH {
                continue;
            }
            for out in [Vec3::X, Vec3::NEG_X] {
                board(&mut mesh, at + out * 0.01, out, Vec2::splat(0.95), signs.print(Sign::ClubcardPrices), WHOLE, printed(0.5, 0.0));
            }
            s.solid_box(ctx, at - Vec3::new(0.008, 0.475, 0.475), at + Vec3::new(0.008, 0.475, 0.475), stuff::SIGN);
            wire(ctx, s, &mut mesh, at + Vec3::Y * 0.475, deck(x));
        }
    }
    placard(ctx, s, &mut mesh, Vec3::new(EAST - 0.02, 4.4, 22.0), Vec3::NEG_X, Vec2::new(9.6, 2.4), signs.print(Sign::LittleHelps), printed(0.6, 0.0), 0.02);
    placard(ctx, s, &mut mesh, Vec3::new(EAST - 0.02, 2.75, WAY_OUT.z), Vec3::NEG_X, Vec2::new(2.6, 0.52), signs.print(Sign::Goodbye), printed(0.4, 0.0), 0.02);
    board(&mut mesh, Vec3::new(LIFT.x, 2.5, LIFT.z + 1.42), Vec3::Z, Vec2::new(1.5, 0.3), signs.print(Sign::Lift), WHOLE, printed(0.4, 0.0));
    // standing on two posts behind the rail, over the travelators' end of it
    let at = Vec3::new(MEZZANINE_EAST - 0.12, MEZZANINE + 1.98, -21.0);
    placard(ctx, s, &mut mesh, at, Vec3::X, Vec2::new(3.3, 1.6), signs.print(Sign::FandF), printed(0.35, 0.25), 0.06);
    for z in [-1.3, 1.3] {
        fixed(ctx, s, &mut mesh, at + Vec3::new(-0.1, -1.98, z - 0.02), at + Vec3::new(-0.064, 0.7, z + 0.02), BLACK, stuff::RAILING);
    }
    // the lit poster in the navy panel beside the way in, which mall.rs stands there
    board(&mut mesh, Vec3::new(EAST + 0.45 + 0.163, 1.32, WAY_IN.z - 0.5 * DOOR_WIDTH - 0.875), Vec3::X, Vec2::new(0.72, 1.68), signs.print(Sign::Totem), WHOLE, printed(0.3, 0.6));
    // and the same in the one by the doors from the car park, which carpark.rs stands there
    board(&mut mesh, Vec3::new(EAST + 0.05 - 0.165, CAR_PARK[0] + 1.32, 32.3), Vec3::NEG_X, Vec2::new(0.78, 1.78), signs.print(Sign::Totem), WHOLE, printed(0.3, 0.6));
    blades(ctx, s, &mut mesh, signs);
    alcohol(ctx, s, &mut mesh, signs);
    // long dark boards with the departments' names on the far walls (photographs 12 and 13; which says what can't be read)
    for (at, out, print) in [
        (Vec3::new(-20.0, 3.3, BACK_WALL - 0.03), Vec3::NEG_Z, Sign::Dairy),
        (Vec3::new(-1.6, 3.3, BACK_WALL - 0.03), Vec3::NEG_Z, Sign::Meat),
        (Vec3::new(-4.0, 2.75, NORTH + 0.05), Vec3::Z, Sign::Produce),
    ] {
        placard(ctx, s, &mut mesh, at, out, Vec2::new(5.6, 0.8), signs.print(print), printed(0.45, 0.0), 0.02);
    }
    s.draw(Vec3::ZERO, &mesh);
}

/// White blades with a red roundel, standing out from the shelves every few bays.
fn blades(ctx: &mut Context, s: &mut Scene, mesh: &mut MeshData, signs: &Signs) {
    const SIZE: Vec2 = Vec2::new(0.3, 0.62);
    for (r, row) in rows().into_iter().enumerate().filter(|(_, row)| row.fitting == Fitting::Shelves && row.bays > 5) {
        for k in (2 + r % 3..row.bays - 1).step_by(5) {
            let at = row.from + row.along * BAY * (k as f32 - 0.5) + row.facing * (row.depth + 0.5 * SIZE.x - 0.02) + Vec3::Y * 1.62;
            for out in [row.along, -row.along] {
                board(mesh, at + out * 0.006, out, SIZE, signs.print(Sign::LowPrice), WHOLE, printed(0.45, 0.0));
            }
            let half = (row.facing.abs() * SIZE.x + Vec3::Y * SIZE.y) * 0.5 + row.along.abs() * 0.005;
            s.solid_box(ctx, at - half, at + half, stuff::BLADE);
        }
    }
}

/// Where the drink is: a deep purplish red band along the wall over the wine (photographs 7 and 9), with its name on it.
fn alcohol(ctx: &mut Context, s: &mut Scene, mesh: &mut MeshData, signs: &Signs) {
    const WINE: Material = Material::new(Vec3::new(0.19, 0.016, 0.045), 0.5, 0.0, Surface::Plain);
    for [a, b] in lengths(YARD_EAST + 0.05, EAST - 0.05, 2.5) {
        fixed(ctx, s, mesh, Vec3::new(a, 2.5, SOUTH - 0.03), Vec3::new(b, 3.9, SOUTH), WINE, stuff::BOARD);
    }
    board(mesh, Vec3::new(16.0, 3.2, SOUTH - 0.034), Vec3::NEG_Z, Vec2::new(6.3, 0.9), signs.print(Sign::Drink), WHOLE, printed(0.4, 0.0));
}

/// A staffed till, its lane running east from the origin: belt, scanner, packing bed, seat and its number, lit if it's open, on a
/// pole. None of the photographs shows one.
fn till(signs: &Signs, posters: &Posters, number: usize) -> Kit {
    let mut k = Kit::default();
    let long = TILL_X[1] - TILL_X[0];
    let grey = Material { color: Vec3::new(0.55, 0.56, 0.57), ..WHITE };
    let blue = Material { color: ink(TESCO_BLUE), ..WHITE };
    // the body, its customer side in pale oak, open behind for the person on it
    panel(&mut k, Vec3::new(0.0, 0.0, -0.42), Vec3::new(1.7, 0.8, 0.1), grey, stuff::SHEET);
    panel(&mut k, Vec3::new(2.3, 0.0, -0.42), Vec3::new(long, 0.66, 0.42), grey, stuff::SHEET);
    for (y0, y1, face, stuff) in [(0.08, 0.3, BLACK, stuff::PLASTIC), (0.3, 0.8, OAK, stuff::CHIPBOARD)] {
        panel(&mut k, Vec3::new(0.0, y0, -0.44), Vec3::new(long, y1, -0.42), face, stuff);
    }
    panel(&mut k, Vec3::new(0.0, 0.8, -0.45), Vec3::new(long, 0.9, -0.38), CHROME, stuff::SHEET);
    panel(&mut k, Vec3::new(0.0, 0.8, 0.1), Vec3::new(1.75, 0.9, 0.16), CHROME, stuff::SHEET);
    // belt, with the bars that go between one customer's shopping and the next's
    let belt = [Vec3::new(0.03, 0.872, 0.1), Vec3::new(1.7, 0.872, 0.1), Vec3::new(1.7, 0.872, -0.38), Vec3::new(0.03, 0.872, -0.38)];
    k.mesh.add_print(belt, signs.print(Sign::Belt), Vec2::ZERO, Vec2::new(1.6, 1.0), printed(0.6, 0.0));
    panel(&mut k, Vec3::new(0.0, 0.8, -0.38), Vec3::new(1.7, 0.87, 0.1), BLACK, stuff::PLASTIC);
    for (n, x) in [0.24, 0.31, 1.02].into_iter().enumerate() {
        let foot = Vec3::new(x + 0.03 * ((number * 5 + n) % 7) as f32, 0.9, 0.115 - 0.24 * (n == 2) as u32 as f32);
        let bar = if n == 2 { [foot - Vec3::new(0.025, 0.026, 0.2), foot + Vec3::new(0.025, 0.02, 0.2)] } else { [foot - Vec3::new(0.025, 0.0, 0.012), foot + Vec3::new(0.025, 0.05, 0.24)] };
        slab(&mut k.mesh, bar[0], bar[1], if n == 1 { Material { color: ink(TESCO_RED), ..WHITE } } else { blue });
    }
    // scanner plate, scales and the till itself on its arm, with the card reader on another towards the customer
    slab(&mut k.mesh, Vec3::new(1.82, 0.875, -0.3), Vec3::new(2.18, 0.879, 0.02), BLACK);
    panel(&mut k, Vec3::new(1.72, 0.78, -0.38), Vec3::new(2.28, 0.875, 0.16), CHROME, stuff::SHEET);
    panel(&mut k, Vec3::new(1.95, 0.88, -0.36), Vec3::new(1.99, 1.28, -0.32), GREY, stuff::RAILING);
    board(&mut k.mesh, Vec3::new(1.97, 1.36, -0.284), Vec3::Z, Vec2::new(0.34, 0.26), signs.print(Sign::Screen), WHOLE, printed(0.3, 0.45));
    board(&mut k.mesh, Vec3::new(1.97, 1.42, -0.322), Vec3::NEG_Z, Vec2::new(0.2, 0.13), signs.print(Sign::Screen), WHOLE, printed(0.3, 0.45));
    panel(&mut k, Vec3::new(1.78, 1.21, -0.32), Vec3::new(2.16, 1.51, -0.288), BLACK, stuff::PLASTIC);
    k.mesh.append(&glengine::tube(Vec3::new(2.42, 0.88, -0.4), Vec3::new(2.42, 1.08, -0.44), 0.014, 0.014, 6, GREY));
    slab(&mut k.mesh, Vec3::new(2.385, 1.1, -0.522), Vec3::new(2.455, 1.15, -0.518), Material { color: Vec3::new(0.06, 0.14, 0.2), ..LAMP });
    panel(&mut k, Vec3::new(2.37, 1.03, -0.518), Vec3::new(2.47, 1.2, -0.47), BLACK, stuff::PLASTIC);
    // drawer and printer beside whoever's on it
    panel(&mut k, Vec3::new(2.32, 0.88, 0.16), Vec3::new(2.72, 1.0, 0.42), BLACK, stuff::PLASTIC);
    panel(&mut k, Vec3::new(2.36, 1.0, 0.2), Vec3::new(2.52, 1.13, 0.36), GREY, stuff::PLASTIC);
    // packing bed, sloping away, with a rail of bags at the end of it
    sheet(&mut k.mesh, [Vec3::new(2.3, 0.86, 0.38), Vec3::new(long - 0.03, 0.7, 0.38), Vec3::new(long - 0.03, 0.7, -0.38), Vec3::new(2.3, 0.86, -0.38)], CHROME);
    panel(&mut k, Vec3::new(2.3, 0.66, 0.38), Vec3::new(long, 0.9, 0.44), grey, stuff::SHEET);
    panel(&mut k, Vec3::new(long - 0.04, 0.66, -0.4), Vec3::new(long, 0.84, 0.4), grey, stuff::SHEET);
    for x in [3.0, 3.36] {
        k.mesh.append(&glengine::tube(Vec3::new(x, 0.9, -0.42), Vec3::new(x, 1.2, -0.42), 0.009, 0.009, 5, CHROME));
    }
    k.mesh.append(&glengine::tube(Vec3::new(2.98, 1.2, -0.42), Vec3::new(3.38, 1.2, -0.42), 0.009, 0.009, 5, CHROME));
    slab(&mut k.mesh, Vec3::new(3.04, 0.86, -0.412), Vec3::new(3.32, 1.19, -0.385), WHITE);
    board(&mut k.mesh, Vec3::new(3.18, 1.03, -0.414), Vec3::NEG_Z, Vec2::new(0.24, 0.24), signs.print(Sign::ClubcardPrices), WHOLE, printed(0.5, 0.0));
    made_of(&mut k, Vec3::new(2.98, 0.86, -0.43), Vec3::new(3.38, 1.21, -0.385), stuff::BLADE);
    // sweets at the end people queue past
    posters.hang(&mut k.mesh, Poster::SweetRack, Vec3::new(-0.284, 0.72, -0.16), Vec3::NEG_X, Vec2::new(0.5, 1.16), 0.0);
    panel(&mut k, Vec3::new(-0.28, 0.06, -0.42), Vec3::new(-0.02, 1.36, 0.1), WHITE, stuff::SHEET);
    // seat
    slab(&mut k.mesh, Vec3::new(1.86, 0.5, 0.22), Vec3::new(2.22, 0.56, 0.42), BLACK);
    k.mesh.append(&glengine::tube(Vec3::new(2.04, 0.0, 0.32), Vec3::new(2.04, 0.5, 0.32), 0.025, 0.025, 8, CHROME));
    made_of(&mut k, Vec3::new(1.86, 0.0, 0.22), Vec3::new(2.22, 0.56, 0.42), stuff::STOOL);
    k.mesh.append(&glengine::tube(Vec3::new(1.66, 0.9, 0.13), Vec3::new(1.66, 2.35, 0.13), 0.02, 0.02, 8, CHROME));
    made_of(&mut k, Vec3::new(1.64, 0.9, 0.11), Vec3::new(1.68, 2.35, 0.15), stuff::RAILING);
    let lit = if (number * 7) % 5 < 2 { 0.0 } else { 0.7 };
    let low = Vec2::new((number % 4) as f32, (number / 4) as f32) * 0.25;
    let top = Vec3::new(1.66, 2.5, 0.13);
    for out in [Vec3::X, Vec3::NEG_X] {
        board(&mut k.mesh, top + out * 0.053, out, Vec2::splat(0.32), signs.print(Sign::TillNumbers), [low + 0.008, low + 0.242], printed(0.4, lit));
    }
    panel(&mut k, top - Vec3::new(0.05, 0.17, 0.17), top + Vec3::new(0.05, 0.17, 0.17), WHITE, stuff::PLASTIC);
    k
}

/// A self-service machine, as in the photographs: a cream box with the scales on the left under a rounded shield, scanner and screen on
/// the right over a black front with a slot in it, a card reader on its arm, a shelf, a rack for bags, and behind it a white screen with
/// red steps along its foot.
pub fn machine(signs: &Signs) -> Kit {
    let mut k = Kit::default();
    let cream = Material { color: Vec3::new(0.74, 0.7, 0.58), ..WHITE };
    let red = Material { color: ink(TESCO_RED), ..WHITE };
    slab(&mut k.mesh, Vec3::new(-0.58, 0.0, -0.26), Vec3::new(0.56, 0.05, 0.19), BLACK);
    panel(&mut k, Vec3::new(-0.6, 0.05, -0.28), Vec3::new(0.05, 0.62, 0.2), cream, stuff::SHEET);
    panel(&mut k, Vec3::new(-0.6, 0.62, -0.3), Vec3::new(0.05, 0.67, 0.22), CHROME, stuff::SHEET);
    // the shield: square at the foot, its top corners rounded right off
    let edge: Vec<Vec3> = [(-0.58, 0.67), (0.03, 0.67), (0.03, 0.9)].into_iter().chain((0..=8).map(|n| { let turn = n as f32 * 0.19635; (-0.4 + 0.18 * (1.0 - turn.sin()) + 0.25 * turn.cos() - 0.18, 0.9 + 0.2 * turn.sin()) })).chain([(-0.4, 1.1), (-0.5, 1.07), (-0.56, 1.0), (-0.58, 0.9)]).map(|(x, y)| Vec3::new(x, y, -0.27)).collect();
    k.mesh.add_polygon(&edge, Vec3::Z, cream);
    made_of(&mut k, Vec3::new(-0.58, 0.67, -0.28), Vec3::new(0.03, 1.1, -0.26), stuff::PLASTIC);
    for (low, high, face) in [((0.1, 0.44, 0.22), (0.55, 0.78, 0.235), BLACK), ((0.14, 0.62, 0.236), (0.32, 0.67, 0.24), WHITE), ((0.155, 0.632, 0.241), (0.305, 0.658, 0.243), BLACK), ((0.22, 0.12, 0.22), (0.44, 0.34, 0.224), Material { color: cream.color * 0.82, ..cream })] {
        slab(&mut k.mesh, Vec3::from(low), Vec3::from(high), face);
    }
    panel(&mut k, Vec3::new(0.07, 0.05, -0.3), Vec3::new(0.58, 0.82, 0.22), cream, stuff::SHEET);
    slab(&mut k.mesh, Vec3::new(0.13, 0.9, -0.05), Vec3::new(0.33, 0.904, 0.18), BLACK);
    panel(&mut k, Vec3::new(0.07, 0.82, -0.3), Vec3::new(0.58, 0.9, 0.24), CHROME, stuff::SHEET);
    panel(&mut k, Vec3::new(0.14, 0.9, -0.3), Vec3::new(0.52, 1.12, -0.16), BLACK, stuff::PLASTIC);
    // the card reader
    slab(&mut k.mesh, Vec3::new(0.545, 1.17, -0.108), Vec3::new(0.605, 1.22, -0.105), Material { color: Vec3::new(0.05, 0.08, 0.2), ..LAMP });
    panel(&mut k, Vec3::new(0.53, 0.98, -0.16), Vec3::new(0.62, 1.24, -0.11), BLACK, stuff::PLASTIC);
    board(&mut k.mesh, Vec3::new(0.32, 1.29, -0.172), Vec3::Z, Vec2::new(0.36, 0.29), signs.print(Sign::Screen), WHOLE, printed(0.3, 0.5));
    board(&mut k.mesh, Vec3::new(0.32, 1.6, -0.19), Vec3::Z, Vec2::new(0.46, 0.17), signs.print(Sign::CardAndCash), WHOLE, printed(0.4, 0.1));
    panel(&mut k, Vec3::new(0.12, 1.12, -0.24), Vec3::new(0.52, 1.46, -0.18), BLACK, stuff::PLASTIC);
    // two timber bars to hang bags on, and a red tag
    for y in [0.86, 0.94] {
        slab(&mut k.mesh, Vec3::new(-0.52, y, -0.3), Vec3::new(-0.2, y + 0.035, -0.2), OAK);
    }
    slab(&mut k.mesh, Vec3::new(-0.3, 0.84, -0.198), Vec3::new(-0.2, 0.92, -0.194), red);
    panel(&mut k, Vec3::new(-0.66, 0.0, -0.36), Vec3::new(0.66, 1.0, -0.31), OAK, stuff::CHIPBOARD);
    for (x0, x1, top) in [(-0.66, -0.42, 1.14), (-0.42, -0.1, 1.2), (-0.1, 0.3, 1.13), (0.3, 0.66, 1.18)] {
        slab(&mut k.mesh, Vec3::new(x0, 1.0, -0.334), Vec3::new(x1, top, -0.326), red);
    }
    panel(&mut k, Vec3::new(-0.64, 1.0, -0.36), Vec3::new(0.64, 1.62, -0.334), Material { color: Vec3::new(0.76, 0.75, 0.7), ..WHITE }, stuff::SIGN);
    k
}

fn tills(ctx: &mut Context, signs: &Signs, posters: &Posters) {
    let long = TILL_X[1] - TILL_X[0];
    let bodies = [
        [Vec3::new(-0.28, 0.0, -0.45), Vec3::new(1.75, 0.87, 0.16)],
        [Vec3::new(1.75, 0.0, -0.45), Vec3::new(2.3, 0.88, -0.38)],
        [Vec3::new(2.3, 0.0, -0.45), Vec3::new(long, 0.7, 0.44)],
    ];
    for k in 0..TILLS {
        ctx.spawn_kit(0x7177_0000 + k as u64, &Arc::new(till(signs, posters, k)), Vec3::new(TILL_X[0], 0.0, till_z(k)), Quat::IDENTITY, &bodies);
    }
    let kit = Arc::new(machine(signs));
    for (at, out) in self_checkouts() {
        let bodies = [[Vec3::new(-0.66, 0.0, -0.36), Vec3::new(0.66, 0.9, 0.24)], [Vec3::new(-0.64, 0.9, -0.36), Vec3::new(0.64, 1.62, -0.17)]];
        ctx.spawn_kit(0x7178, &kit, at, Quat::from_rotation_y(out.x.atan2(out.z)), &bodies);
    }
}

/// A length of counter `long` along z from the origin and `deep` along x, boxed in with board and a white top that stands out
/// all round, with two screens on it.
pub fn counter(signs: &Signs, long: f32, deep: f32, face: Material) -> Kit {
    let mut k = Kit::default();
    const THICK: f32 = 0.025;
    panel(&mut k, Vec3::new(0.05, 0.0, 0.0), Vec3::new(deep - 0.05, 0.08, long), BLACK, stuff::CHIPBOARD);
    for x in [0.0, deep - THICK] {
        panel(&mut k, Vec3::new(x, 0.08, 0.0), Vec3::new(x + THICK, 1.04, long), face, stuff::CHIPBOARD);
    }
    for z in [0.0, long - THICK] {
        panel(&mut k, Vec3::new(THICK, 0.08, z), Vec3::new(deep - THICK, 1.04, z + THICK), face, stuff::CHIPBOARD);
    }
    panel(&mut k, Vec3::new(-0.06, 1.04, 0.0), Vec3::new(deep, 1.1, long), WHITE, stuff::CHIPBOARD);
    // a grey rail along the front takes the trolleys' knocks
    k.mesh.append(&glengine::tube(Vec3::new(-0.03, 0.62, 0.0), Vec3::new(-0.03, 0.62, long), 0.022, 0.022, 8, GREY));
    made_of(&mut k, Vec3::new(-0.052, 0.598, 0.0), Vec3::new(-0.008, 0.642, long), stuff::RAILING);
    let at = Vec3::new(0.42, 1.1, 0.5 * long);
    slab(&mut k.mesh, at + Vec3::new(-0.06, 0.0, -0.05), at + Vec3::new(0.06, 0.16, 0.05), BLACK);
    board(&mut k.mesh, at + Vec3::new(0.022, 0.3, 0.0), Vec3::X, Vec2::new(0.36, 0.26), signs.print(Sign::Screen), WHOLE, printed(0.3, 0.45));
    slab(&mut k.mesh, at + Vec3::new(-0.02, 0.16, -0.2), at + Vec3::new(0.02, 0.44, 0.2), BLACK);
    made_of(&mut k, at + Vec3::new(-0.06, 0.0, -0.2), at + Vec3::new(0.06, 0.44, 0.2), stuff::PLASTIC);
    k
}

/// Customer services along the front, the corner of handsets, and what's on the wall behind.
fn counters(ctx: &mut Context, s: &mut Scene, signs: &Signs) {
    let mut m = MeshData::default();
    let (from, to) = (DESK[0], DESK[1]);
    let each = (to.z - from.z) / 4.0;
    let desk = Arc::new(counter(signs, each, DESK_DEPTH, OAK));
    for k in 0..4 {
        ctx.spawn_kit(0x7179, &desk, from + Vec3::Z * each * k as f32, Quat::IDENTITY, &[[Vec3::ZERO, Vec3::new(DESK_DEPTH, 1.1, each)]]);
    }
    // the end nearest the door goes round in a curve, with a stand of scratch cards and leaflets on it
    let mut end = Kit::default();
    const ROUND: f32 = DESK_DEPTH;
    let on = |n: usize, r: f32, y: f32| { let turn = PI - n as f32 * FRAC_PI_2 / 8.0; Vec3::new(ROUND + r * turn.cos(), y, r * turn.sin()) };
    for n in 0..8 {
        let out = on(n, 1.0, 0.0) + on(n + 1, 1.0, 0.0) - Vec3::X * 2.0 * ROUND;
        for (r, y0, y1, stuff) in [(ROUND - 0.05, 0.0, 0.08, BLACK), (ROUND, 0.08, 1.04, OAK), (ROUND + 0.03, 0.6, 0.65, GREY), (ROUND + 0.06, 1.04, 1.1, WHITE)] {
            face(&mut end.mesh, [on(n, r, y0), on(n + 1, r, y0), on(n + 1, r, y1), on(n, r, y1)], out, stuff);
        }
        face(&mut end.mesh, [Vec3::new(ROUND, 1.1, 0.0), on(n, ROUND + 0.06, 1.1), on(n + 1, ROUND + 0.06, 1.1), on(n + 1, ROUND + 0.06, 1.1)], Vec3::Y, WHITE);
        face(&mut end.mesh, [on(n, ROUND + 0.03, 0.65), on(n + 1, ROUND + 0.03, 0.65), on(n + 1, ROUND, 0.65), on(n, ROUND, 0.65)], Vec3::Y, GREY);
    }
    made_of(&mut end, Vec3::new(0.12, 0.0, 0.0), Vec3::new(ROUND, 1.1, 0.68), stuff::CHIPBOARD);
    for row in 0..4 {
        for n in 0..5 {
            let shade = [0xE8_3A_5A, 0x3A_8A_D0, 0xF2_C2_30, 0x7A_3A_A0, 0x3C_A8_4C][(n * 3 + row) % 5];
            slab(&mut end.mesh, Vec3::new(0.415, 1.15 + 0.13 * row as f32, 0.06 + 0.07 * n as f32), Vec3::new(0.42, 1.25 + 0.13 * row as f32, 0.12 + 0.07 * n as f32), Material { color: ink(shade), ..WHITE });
        }
    }
    panel(&mut end, Vec3::new(0.42, 1.1, 0.04), Vec3::new(0.6, 1.68, 0.42), Material { color: Vec3::new(0.05, 0.02, 0.16), ..WHITE }, stuff::PLASTIC);
    ctx.spawn_kit(0x717B, &Arc::new(end), to, Quat::IDENTITY, &[[Vec3::new(0.1, 0.0, 0.0), Vec3::new(ROUND, 1.1, 0.7)]]);
    // the kiosk behind: oak drawers, black doors, a lit shelf of packets, a grey shutter rolled over the rest, the red band over it
    let wall = EAST - 0.02;
    for [z0, z1] in lengths(from.z, to.z, 2.4) {
        for (y0, y1, deep, face, stuff) in [(0.0, 0.34, 0.4, OAK, stuff::CHIPBOARD), (0.34, 1.02, 0.38, BLACK, stuff::CHIPBOARD), (1.02, 1.42, 0.3, WHITE, stuff::CHIPBOARD), (1.42, 2.25, 0.38, GREY, stuff::SHUTTER)] {
            fixed(ctx, s, &mut m, Vec3::new(wall - deep, y0, z0), Vec3::new(wall, y1, z1), face, stuff);
        }
        board(&mut m, Vec3::new(wall - 0.304, 1.22, 0.5 * (z0 + z1)), Vec3::NEG_X, Vec2::new(z1 - z0 - 0.04, 0.36), signs.print(Sign::Tobacco), WHOLE, printed(0.3, 0.45));
        for z in [z0 + 0.02, 0.5 * (z0 + z1)] {
            slab(&mut m, Vec3::new(wall - 0.386, 0.36, z), Vec3::new(wall - 0.38, 1.0, z + 0.008), GREY);
            slab(&mut m, Vec3::new(wall - 0.406, 0.03, z), Vec3::new(wall - 0.4, 0.31, z + 0.008), BLACK);
        }
        for k in 0..9 {
            let y = 1.45 + 0.088 * k as f32;
            slab(&mut m, Vec3::new(wall - 0.394, y, z0 + 0.02), Vec3::new(wall - 0.38, y + 0.07, z1 - 0.02), Material { color: Vec3::splat(0.42), ..GREY });
        }
    }
    let middle = 0.5 * (from.z + to.z);
    placard(ctx, s, &mut m, Vec3::new(wall - 0.36, 2.6, middle - 1.2), Vec3::NEG_X, Vec2::new(5.0, 0.7), signs.print(Sign::CustomerServices), printed(0.4, 0.35), 0.35);
    placard(ctx, s, &mut m, Vec3::new(wall - 0.36, 2.6, middle + 3.0), Vec3::NEG_X, Vec2::new(3.4, 0.7), signs.print(Sign::ECigarettes), printed(0.4, 0.5), 0.35);
    placard(ctx, s, &mut m, Vec3::new(wall - 0.44, 1.85, to.z - 1.3), Vec3::NEG_X, Vec2::new(2.2, 0.55), signs.print(Sign::TravelMoney), printed(0.4, 0.3), 0.02);

    // two walls of handsets meeting at a right angle, over a quarter-round of oak floor
    let at = HANDSETS;
    for (out, along) in [(Vec3::X, Vec3::NEG_Z), (Vec3::NEG_Z, Vec3::X)] {
        let middle = at + along * 1.1 + Vec3::Y * 1.05;
        let half = along.abs() * 1.1 + out.abs() * 0.09 + Vec3::Y * 1.05;
        fixed(ctx, s, &mut m, middle - half, middle + half, OAK, stuff::CHIPBOARD);
        board(&mut m, middle + out * 0.095 + Vec3::Y * 0.12, out, Vec2::new(1.95, 1.2), signs.print(Sign::Handsets), WHOLE, printed(0.35, 0.12));
        board(&mut m, middle + out * 0.1 + Vec3::Y * 0.86, out, Vec2::new(0.8, 0.25), signs.print(Sign::ScanAsYouShop), WHOLE, printed(0.4, 0.1));
    }
    let corner = at + Vec3::new(0.09, 0.006, -0.09);
    let mut round = vec![corner];
    round.extend((0..=10).map(|k| corner + Quat::from_rotation_y(k as f32 * 0.05 * PI) * Vec3::X * 1.9));
    m.add_polygon(&round, Vec3::Y, BOARDS);
    s.draw(Vec3::ZERO, &m);
}

/// A moving walk between two floors: a ribbed belt between glass sides with black rubber rails, a steel plate to step onto at each end.
/// `foot` and `head` are where the belt comes out from under them, in the middle of it.
fn moving_walk(ctx: &mut Context, s: &mut Scene, m: &mut MeshData, signs: &Signs, foot: Vec3, head: Vec3) {
    // `on` is the way off the foot of it, on the level
    let on = (foot - head).with_y(0.0).normalize();
    let across = on.cross(Vec3::Y);
    let long = foot.distance(head);
    let lean = Quat::from_rotation_arc(Vec3::X, on);
    let turn = Quat::from_axis_angle(across, ((head.y - foot.y) / long).asin()) * lean;
    let half = 0.5 * TRAVELATOR_WIDTH;
    let belt = [foot + across * half, foot - across * half, head - across * half, head + across * half].map(|p| p + Vec3::Y * 0.004);
    m.add_print(belt, signs.print(Sign::Belt), Vec2::new(0.0, 0.0), Vec2::new(1.0, long), Material { metallic: 0.0, ..printed(0.55, 0.0) });
    let up = Quat::from_axis_angle(across, ((head.y - foot.y) / long).asin()) * Vec3::Y;
    let body = Body::new_static(Shape::cuboid(Vec3::new(0.5 * long, 0.12, half + 0.1))).with_position((foot + head) * 0.5 - up * 0.12).with_rotation(turn).with_friction(0.9);
    s.solid(ctx, body, stuff::TRUSS);
    for side in [-1.0f32, 1.0] {
        // skirting, glass and the rail along its top, level at both ends where you step on and off
        let run = [foot + on * 0.9, foot, head, head - on * 0.9].map(|p| p + across * side * (half + 0.12));
        for pair in run.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            for (from, to, stuff) in [(0.0, 0.16, CHROME), (0.9, 0.96, BLACK)] {
                // each length of it a slab sheared along the slope: two faces and a top
                let corner = |p: Vec3, y: f32, off: f32| p + Vec3::Y * y + across * off;
                for (off, way) in [(0.035, 1.0f32), (-0.035, -1.0)] {
                    face(m, [corner(b, from, off), corner(a, from, off), corner(a, to, off), corner(b, to, off)], across * way, stuff);
                }
                face(m, [corner(b, to, 0.035), corner(a, to, 0.035), corner(a, to, -0.035), corner(b, to, -0.035)], Vec3::Y, stuff);
            }
            let way = (b - a).normalize();
            let panes = (a.distance(b) / 1.6).ceil() as usize;
            let each = a.distance(b) / panes as f32;
            let tip = Quat::from_axis_angle(across, way.y.asin()) * lean;
            for k in 0..panes {
                let at = a + way * each * (k as f32 + 0.5) + Vec3::Y * 0.53;
                let pane = Body::new_static(Shape::cuboid(Vec3::new(0.5 * each - 0.004, 0.37, 0.005))).with_position(at).with_rotation(tip).with_density(2500.0);
                ctx.spawn_destructible(pane, Material::GLASS, glengine::Destructible::tempered_glass());
            }
        }
    }
    // what you step onto and off, with a yellow line where the belt comes out from under it
    for (end, out) in [(foot, on), (head, -on)] {
        for (from, to, wide, up, stuff) in [(0.0, 1.5, half + 0.12, 0.008, CHROME), (-0.01, 0.05, half, 0.012, YELLOW)] {
            let (a, b) = (end + out * from - across * wide, end + out * to + across * wide);
            slab(m, a.min(b), a.max(b) + Vec3::Y * up, stuff);
        }
    }
    // the sides end in a half round with the rail bent about it, and a panel in it that says to mind the trolley
    for (end, on) in [(foot, on), (head, -on)] {
        for side in [-1.0f32, 1.0] {
            let end = end + on * 0.9 + across * side * (half + 0.12);
            let round = |r: f32, k: usize| {
                let turn = FRAC_PI_2 - PI * k as f32 / 12.0;
                end + on * r * turn.cos() + Vec3::Y * (0.5 + r * turn.sin())
            };
            for k in 0..12 {
                m.append(&glengine::tube(round(0.43, k), round(0.43, k + 1), 0.034, 0.034, 6, BLACK));
            }
            m.append(&glengine::tube(round(0.43, 12), end - on * 0.6 + Vec3::Y * 0.07, 0.034, 0.034, 6, BLACK));
            for out in [-1.0f32, 1.0] {
                let off = across * out * 0.012;
                let mut half_moon: Vec<Vec3> = (0..=12).map(|k| round(0.4, k) + off).collect();
                half_moon.extend([end - on * 0.35 + Vec3::Y * 0.1 + off, end - on * 0.35 + Vec3::Y * 0.9 + off]);
                if (half_moon[4] - half_moon[0]).cross(half_moon[8] - half_moon[0]).dot(across * out) < 0.0 {
                    half_moon.reverse();
                }
                m.add_polygon(&half_moon, across * out, WHITE);
                board(m, end + Vec3::Y * 0.68 + off * 1.2, across * out, Vec2::new(0.62, 0.3), signs.print(Sign::PleaseTakeTrolley), WHOLE, printed(0.4, 0.0));
            }
            let (a, b) = (end - on * 0.35 - across * 0.012, end + on * 0.43 + across * 0.012);
            s.solid_box(ctx, a.min(b) + Vec3::Y * 0.05, a.max(b) + Vec3::Y * 0.93, stuff::SIGN);
        }
    }
}

/// The walks up to the mezzanine and, out in the mall, those down to the car park; and the lift.
fn travelators(ctx: &mut Context, s: &mut Scene, signs: &Signs) {
    let mut m = MeshData::default();
    let (foot, head) = (TRAVELATOR_FOOT, TRAVELATOR_HEAD);
    let half = 0.5 * TRAVELATOR_WIDTH;
    for z in TRAVELATORS {
        moving_walk(ctx, s, &mut m, signs, Vec3::new(foot, 0.0, z), Vec3::new(head, MEZZANINE, z));
    }
    let mut down = MeshData::default();
    for x in DOWN_TRAVELATORS {
        moving_walk(ctx, s, &mut down, signs, Vec3::new(x, CAR_PARK[0], BELT_HEAD - CAR_PARK[0] / 0.21256), Vec3::new(x, 0.0, BELT_HEAD));
    }
    s.draw(Vec3::new(40.0, -2.0, 0.0), &down);
    // closed in below, down to the floor
    let z = TRAVELATORS[1] + half + 0.2;
    m.add_polygon(&[Vec3::new(head, 0.0, z), Vec3::new(foot, 0.0, z), Vec3::new(head, MEZZANINE, z)], Vec3::Z, CREAM);
    m.add_polygon(&[Vec3::new(head, 0.0, NORTH), Vec3::new(head, 0.0, z), Vec3::new(head, MEZZANINE, z), Vec3::new(head, MEZZANINE, NORTH)], Vec3::NEG_X, CREAM);
    const BOARDED: f32 = 0.08;
    let side = [Vec3::new(head, 0.0, z), Vec3::new(foot - 1.4, 0.0, z), Vec3::new(head, MEZZANINE - 0.3, z)];
    let points: Vec<Vec3> = side.iter().flat_map(|&p| [p, p - Vec3::Z * BOARDED]).collect();
    s.blocker(ctx, &points, stuff::BOARD);
    s.solid_box(ctx, Vec3::new(head, 0.0, NORTH), Vec3::new(head + BOARDED, LOW_CEILING, z - BOARDED), stuff::BOARD);
    // the lift's shaft, boarded round, its steel doors shut
    let (low, high) = (LIFT - Vec3::new(1.4, 0.0, 1.4), LIFT + Vec3::new(1.4, LOW_CEILING, 1.4));
    let front = high.z - 0.12;
    for (from, to) in [
        (low, Vec3::new(low.x + 0.12, high.y, front)),
        (Vec3::new(high.x - 0.12, 0.0, low.z), Vec3::new(high.x, high.y, front)),
        (Vec3::new(low.x, 0.0, front), Vec3::new(LIFT.x - 0.5, high.y, high.z)),
        (Vec3::new(LIFT.x + 0.5, 0.0, front), high),
        (Vec3::new(LIFT.x - 0.5, 2.1, front), Vec3::new(LIFT.x + 0.5, high.y, high.z)),
    ] {
        fixed(ctx, s, &mut m, from, to, CREAM, stuff::BOARD);
    }
    for (x0, x1) in [(-0.5, -0.01), (0.01, 0.5)] {
        fixed(ctx, s, &mut m, Vec3::new(LIFT.x + x0, 0.0, high.z - 0.03), Vec3::new(LIFT.x + x1, 2.1, high.z + 0.02), CHROME, stuff::SHEET);
    }
    s.draw(Vec3::ZERO, &m);
}

/// A jumper or a coat on a hanger: half its outline from the neck down, mirrored, both its faces and the edge between them, fuller low
/// down than at the shoulders. `print` goes on its chest if it has one.
pub fn hung(m: &mut MeshData, at: Vec3, turn: Quat, dye: Vec3, long: f32, print: Option<u32>) {
    let cloth = Material::new(dye, 0.9, 0.0, Surface::Cloth);
    let half = [(0.05, 0.0), (0.07, 0.005), (0.2, -0.05), (0.27, -0.4), (0.2, -0.43), (0.165, -0.2), (0.18, -long), (0.0, -long * 1.01), (0.0, -0.035)];
    // how far out from the hanger the cloth stands
    let full = |y: f32| 0.02 + 0.022 * (-y / long).clamp(0.0, 1.0).sqrt();
    for (piece, rim) in [(&[0usize, 1, 2, 5, 6, 7, 8][..], &[(1usize, 2usize), (5, 6), (6, 7)][..]), (&[2, 3, 4, 5], &[(2, 3), (3, 4), (4, 5)])] {
        for side in [-1.0f32, 1.0] {
            for face in [-1.0f32, 1.0] {
                let mut points: Vec<Vec3> = piece.iter().map(|&i| at + turn * Vec3::new(half[i].0 * side, half[i].1, face * full(half[i].1))).collect();
                if face * side > 0.0 {
                    points.reverse();
                }
                m.add_polygon(&points, turn * Vec3::Z * face, cloth);
            }
            for &(a, b) in rim {
                let ((x0, y0), (x1, y1)) = (half[a], half[b]);
                let p = |x: f32, y: f32, z: f32| at + turn * Vec3::new(x * side, y, z);
                face(m, [p(x0, y0, -full(y0)), p(x1, y1, -full(y1)), p(x1, y1, full(y1)), p(x0, y0, full(y0))], turn * Vec3::new((y0 - y1) * side, x1 - x0, 0.0), Material { color: dye * 0.8, ..cloth });
            }
        }
    }
    // the hanger's hook, and a white ticket hanging at the neck
    m.append(&glengine::tube(at + turn * Vec3::new(0.0, -0.01, 0.0), at + turn * Vec3::new(0.0, 0.055, 0.0), 0.003, 0.003, 3, CHROME));
    if let Some(print) = print {
        for out in [-1.0f32, 1.0] {
            board(m, at + turn * Vec3::new(0.0, -0.25, out * 0.039), turn * Vec3::Z * out, Vec2::new(0.2, 0.2), print, WHOLE, printed(0.8, 0.0));
        }
    }
}

const DYES: [u32; 10] = [0x1E_2A_44, 0x8C_2A_2A, 0xE8_E2_D4, 0x2E_4A_36, 0x9A_9A_A0, 0xC8_7A_8A, 0x1B_1B_1D, 0xC8_9A_4A, 0x4A_6A_9A, 0x6A_4A_5E];

/// A chrome rail of them, packed close, or for every other kind two shorter rows one over the other; the ones at its ends hang facing out.
fn rail(signs: &Signs, kind: u64) -> Kit {
    let mut k = Kit::default();
    let mut rng = Rng::new(kind * 31 + 5);
    let rod = |a: Vec3, b: Vec3| glengine::tube(a, b, 0.014, 0.014, 6, CHROME);
    let twice = kind % 2 == 1;
    let top = if twice { 1.78 } else { 1.42 };
    for x in [-0.7, 0.7] {
        k.mesh.append(&rod(Vec3::new(x, 0.0, 0.0), Vec3::new(x, top, 0.0)));
        k.mesh.append(&rod(Vec3::new(x, 0.02, -0.28), Vec3::new(x, 0.02, 0.28)));
        made_of(&mut k, Vec3::new(x - 0.014, 0.0, -0.014), Vec3::new(x + 0.014, top - 0.01, 0.014), stuff::RAILING);
    }
    for (row, y) in [top, 0.93].into_iter().take(1 + twice as usize).enumerate() {
        k.mesh.append(&rod(Vec3::new(-0.7, y, 0.0), Vec3::new(0.7, y, 0.0)));
        made_of(&mut k, Vec3::new(-0.71, y - 0.014, -0.014), Vec3::new(0.71, y + 0.014, 0.014), stuff::RAILING);
        let long = if twice { rng.range(0.56, 0.68) } else { rng.range(0.62, 1.05) };
        for i in 0..15 {
            let dye = ink(DYES[(kind as usize * 3 + i / 4 + row * 4) % DYES.len()]) * rng.range(0.9, 1.08);
            let at = Vec3::new(-0.62 + 0.0886 * i as f32, y - 0.06, 0.0);
            hung(&mut k.mesh, at, Quat::from_rotation_y(FRAC_PI_2 + rng.range(-0.1, 0.1)), dye, long, None);
            made_of(&mut k, at - Vec3::new(0.042, long, 0.26), at + Vec3::new(0.042, 0.035, 0.26), stuff::CLOTH);
        }
        for (x, out) in [(-0.76, -1.0f32), (0.76, 1.0)] {
            let at = Vec3::new(x, y - 0.06, 0.0);
            let dye = ink(DYES[(kind as usize * 3 + row * 4 + (out > 0.0) as usize * 4) % DYES.len()]);
            let front = [Sign::Chest0, Sign::Chest1, Sign::Chest2][(kind as usize + row + (out > 0.0) as usize) % 3];
            hung(&mut k.mesh, at, Quat::from_rotation_y(FRAC_PI_2 * out), dye, long, (kind % 3 != 2).then(|| signs.print(front)));
            made_of(&mut k, at - Vec3::new(0.035, long, 0.28), at + Vec3::new(0.035, 0.06, 0.28), stuff::CLOTH);
        }
    }
    k
}

/// A shop dummy as tall as a person on a low plinth, in a top and trousers or a dress.
fn dummy(kind: usize) -> Kit {
    const SKIN: Material = Material::new(Vec3::new(0.72, 0.71, 0.69), 0.35, 0.0, Surface::Plain);
    let mut k = Kit::default();
    let (top, foot) = [(0x1B_1B_1D, 0x1B_1B_1D), (0xB8_2A_32, 0x1E_2A_44), (0xE8_E2_D4, 0x4A_6A_9A)][kind % 3];
    let [top, legs] = [top, foot].map(|hex| Material::new(ink(hex), 0.9, 0.0, Surface::Cloth));
    let dress = kind.is_multiple_of(3);
    let v = |x: f32, y: f32, z: f32| Vec3::new(x, y + 0.16, z);
    // each limb and the trunk as lengths that taper, elliptical by being drawn in twice
    let mut limb = |a: Vec3, b: Vec3, r0: f32, r1: f32, stuff: Material| k.mesh.append(&glengine::tube(a, b, r0, r1, 12, stuff));
    for side in [-1.0f32, 1.0] {
        limb(v(side * 0.09, 0.02, 0.0), v(side * 0.09, 0.45, 0.01), 0.045, 0.058, if dress { SKIN } else { legs });
        limb(v(side * 0.09, 0.45, 0.01), v(side * 0.085, 0.86, 0.0), 0.06, 0.088, if dress { SKIN } else { legs });
        limb(v(side * 0.17, 1.38, 0.0), v(side * 0.25, 1.1, 0.02), 0.052, 0.043, top);
        limb(v(side * 0.25, 1.1, 0.02), v(side * 0.22, 0.86, 0.1), 0.036, 0.026, SKIN);
        limb(v(side * 0.05, 1.42, 0.0), v(side * 0.17, 1.38, 0.0), 0.06, 0.055, top);
        limb(v(side * 0.09, 0.0, 0.0), v(side * 0.09, 0.03, 0.11), 0.04, 0.03, SKIN);
    }
    for off in [-0.055, 0.055] {
        limb(v(off, 0.82, 0.0), v(off, 1.05, 0.0), 0.115, 0.085, if dress { top } else { legs });
        limb(v(off, 1.03, 0.0), v(off, 1.25, 0.01), 0.088, 0.108, top);
        limb(v(off, 1.25, 0.01), v(off, 1.43, 0.0), 0.108, 0.075, top);
    }
    if dress {
        limb(v(0.0, 0.5, 0.0), v(0.0, 0.95, 0.0), 0.24, 0.16, top);
    }
    limb(v(0.0, 1.42, 0.0), v(0.0, 1.55, 0.0), 0.05, 0.045, SKIN);
    let mut head = MeshData::sphere(0.095, 16, 12, SKIN);
    head.vertices.iter_mut().for_each(|p| p.position = (Vec3::from(p.position) * Vec3::new(0.85, 1.25, 1.0) + v(0.0, 1.65, 0.01)).to_array());
    k.mesh.append(&head);
    made_of(&mut k, Vec3::new(-0.27, 0.12, -0.14), Vec3::new(0.27, 1.92, 0.16), Stuff { density: 60.0, ..stuff::STOOL });
    panel(&mut k, Vec3::new(-0.42, 0.0, -0.42), Vec3::new(0.42, 0.12, 0.42), WHITE, stuff::CHIPBOARD);
    k
}

/// A table of folded clothes in eight piles.
fn pile_table(rng: &mut Rng) -> Kit {
    let mut k = Kit::default();
    let half = Vec3::new(0.75, 0.36, 0.42);
    for (x, z) in [(-0.7, -0.38), (0.7, -0.38), (-0.7, 0.38), (0.7, 0.38)] {
        panel(&mut k, Vec3::new(x - 0.025, 0.0, z - 0.025), Vec3::new(x + 0.025, 0.68, z + 0.025), BLACK, stuff::RAILING);
    }
    panel(&mut k, Vec3::new(-half.x, 0.68, -half.z), Vec3::new(half.x, 0.73, half.z), OAK, stuff::CHIPBOARD);
    for pile in 0..8 {
        let foot = Vec3::new(-0.68 + 0.35 * (pile % 4) as f32, 0.73, -0.36 + 0.38 * (pile / 4) as f32);
        let mut y = 0.0;
        for _ in 0..rng.range(3.0, 7.0) as usize {
            let dye = Material::new(ink(DYES[(rng.f32() * 9.9) as usize]), 0.9, 0.0, Surface::Cloth);
            slab(&mut k.mesh, foot + Vec3::Y * y, foot + Vec3::new(0.29, y + 0.03, 0.33), dye);
            y += 0.032;
        }
        made_of(&mut k, foot, foot + Vec3::new(0.29, y, 0.33), stuff::CLOTH);
    }
    k
}

/// Clothes on the mezzanine: rails of them end on to a wide walkway and to the narrower ones either side of it, with tables of folded
/// ones and dummies among them, and the phone shop.
fn clothes(ctx: &mut Context, s: &mut Scene, signs: &Signs) {
    let mut m = MeshData::default();
    let mut rails: HashMap<u64, Arc<Kit>> = HashMap::new();
    let mut rng = Rng::new(404);
    // rails stand two and two, end to end, the first of them at the middle of each band
    const BANDS: [f32; 5] = [-34.0, -29.0, -23.0, -18.0, -13.0];
    for i in 0..25 {
        // a way through every so often
        if i % 9 == 8 {
            continue;
        }
        for j in 0..10 {
            let facing = if j % 2 == 0 { Vec3::NEG_Z } else { Vec3::Z };
            let at = Vec3::new(WEST + 1.3 + 1.5 * i as f32, MEZZANINE, BANDS[j / 2]) + facing * 0.84;
            let column = columns().iter().any(|c| (c.x - at.x).abs() < 0.5 && (c.y - at.z).abs() < 1.0);
            if column || at.x > MEZZANINE_EAST - 1.5 || (at.x > -1.6 && at.z < -32.0) || (at.z > -12.8 && (at.x + 6.0).abs() < 3.0) {
                continue;
            }
            // a dummy here and there along the walkway
            if (j == 3 || j == 4) && (i + j) % 5 == 0 {
                let kit = Arc::new(dummy(i + j / 4));
                ctx.spawn_kit(0xC109_0000 + ((i + j / 4) % 3) as u64, &kit, at + facing * 0.3, Quat::from_rotation_y(facing.x.atan2(facing.z)), &[[Vec3::new(-0.42, 0.0, -0.42), Vec3::new(0.42, 1.92, 0.42)]]);
                continue;
            }
            if (i * 3 + j) % 13 != 4 {
                let kind = (i / 3 * 5 + j * 3) as u64 % 9;
                let turn = Quat::from_rotation_y(FRAC_PI_2 + rng.range(-0.03, 0.03));
                let kit = rails.entry(kind).or_insert_with(|| Arc::new(rail(signs, kind))).clone();
                ctx.spawn_kit(0xC107_0000 + kind, &kit, at, turn, &[[Vec3::new(-0.78, 0.18, -0.26), Vec3::new(0.78, if kind % 2 == 1 { 1.78 } else { 1.42 }, 0.26)]]);
                continue;
            }
            let bodies = [[Vec3::new(-0.75, 0.01, -0.42), Vec3::new(0.75, 0.73, 0.42)]];
            ctx.spawn_kit(0xC108_0000 + (i * 16 + j) as u64, &Arc::new(pile_table(&mut rng)), at, Quat::from_rotation_y(FRAC_PI_2), &bodies);
        }
    }
    // a stool or two along the walkway to try shoes on
    let mut stool = Kit::default();
    stool.mesh.append(&glengine::tube(Vec3::Y * 0.02, Vec3::Y * 0.4, 0.17, 0.15, 14, BLACK));
    stool.mesh.append(&glengine::tube(Vec3::Y * 0.4, Vec3::Y * 0.46, 0.2, 0.2, 16, GREY));
    super::outside::disc(&mut stool.mesh, Vec3::Y * 0.46, 0.2, Vec3::Y, 16, GREY);
    made_of(&mut stool, Vec3::new(-0.2, 0.0, -0.2), Vec3::new(0.2, 0.46, 0.2), stuff::STOOL);
    let stool = Arc::new(stool);
    for (x, z) in [(-1.2, -26.95), (-13.1, -25.05), (-26.4, -26.95)] {
        ctx.spawn_kit(0xC10A, &stool, Vec3::new(x, MEZZANINE, z), Quat::IDENTITY, &[[Vec3::new(-0.2, 0.0, -0.2), Vec3::new(0.2, 0.46, 0.2)]]);
    }
    // the phone shop, three lengths of blue counter under its sign
    let at = Vec3::new(-6.0, MEZZANINE, MEZZANINE_SOUTH - 1.6);
    let kit = Arc::new(counter(signs, 1.46, 0.8, Material { color: ink(TESCO_BLUE), ..WHITE }));
    for k in 0..3 {
        let from = at + Vec3::new(-2.19 + 1.46 * k as f32, 0.0, 0.4);
        ctx.spawn_kit(0x717A, &kit, from, Quat::from_rotation_y(FRAC_PI_2), &[[Vec3::ZERO, Vec3::new(0.8, 1.1, 1.46)]]);
    }
    let sign = at + Vec3::Y * 2.4;
    for out in [Vec3::NEG_Z, Vec3::Z] {
        board(&mut m, sign + out * 0.012, out, Vec2::new(3.4, 0.6), signs.print(Sign::Mobile), WHOLE, printed(0.4, 0.4));
    }
    s.solid_box(ctx, sign - Vec3::new(1.7, 0.3, 0.01), sign + Vec3::new(1.7, 0.3, 0.01), stuff::SIGN);
    for x in [-1.4, 1.4] {
        wire(ctx, s, &mut m, sign + Vec3::new(x, 0.3, 0.0), deck(sign.x + x));
    }
    s.draw(Vec3::ZERO, &m);
}

/// Gives what each of the context's goods costs, in pence.
pub fn build(ctx: &mut Context, s: &mut Scene, posters: &Posters) -> Vec<u32> {
    let catalogue = goods::stock(ctx);
    let boards: Vec<[Department; 2]> = aisles().iter().map(|a| a.2).collect();
    let signs = signs::build(&mut ctx.renderer, &boards);
    floors(ctx, s, &signs);
    overhead(ctx, s, &signs);
    posts(ctx, s);
    shelving::build(ctx, &catalogue, &signs);
    fresh::build(ctx, s, &catalogue, &signs);
    front::build(ctx, s, &signs, posters);
    front::spots(s, &signs, &aisles().iter().map(|a| (a.0, a.1)).collect::<Vec<_>>());
    hang_signs(ctx, s, &signs);
    tills(ctx, &signs, posters);
    counters(ctx, s, &signs);
    travelators(ctx, s, &signs);
    clothes(ctx, s, &signs);
    back::build(ctx, s);
    if town::on() {
        express::build(ctx, &signs);
    }
    catalogue.prices
}
