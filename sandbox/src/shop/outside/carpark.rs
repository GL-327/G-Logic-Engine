//! The car park under the shop: two floors of tarmac and painted bays between concrete columns, a ramp down from Bell Street's way
//! in and between the floors, the way out to Crown Lane, the lobby under the mall with the travelators arriving in it, and cars
//! standing in about a third of the bays.

use super::ground::surface;
use super::letters::face;
use super::posters::{Poster, Posters};
use super::scene::{Frame, Scene, Skin};
use crate::shop::stuff;
use super::walls::{lengths, EXIT};
use crate::shop::plan::*;
use crate::shop::shelving::slab;
use glengine::glam::{Quat, Vec2, Vec3};
use glengine::physics::Rng;
use glengine::render::{Material, MeshData, Room, Surface};
use glengine::{CarModel, Context, Kit};
use std::collections::HashMap;
use std::sync::Arc;

type Rect = (f32, f32, f32, f32);

const fn m(r: f32, g: f32, b: f32, rough: f32, metal: f32, surface: Surface) -> Material {
    Material::new(Vec3::new(r, g, b), rough, metal, surface)
}
const TARMAC: Material = m(0.075, 0.075, 0.08, 0.85, 0.0, Surface::Asphalt);
const PAINTED: Material = m(0.7, 0.71, 0.72, 0.5, 0.0, Surface::Plain);
const SOFFIT: Material = m(0.045, 0.047, 0.05, 0.9, 0.0, Surface::Plain);
/// The lobby's walls, floor and tiled ceiling, and steel.
const ROOM: Material = m(0.72, 0.67, 0.5, 0.6, 0.0, Surface::Plain);
const ROOM_FLOOR: Material = m(0.6, 0.55, 0.42, 0.1, 0.0, Surface::Vinyl);
const ROOM_CEILING: Material = m(0.74, 0.72, 0.64, 0.6, 0.0, Surface::Vinyl);
const STEEL: Material = m(0.42, 0.43, 0.45, 0.35, 0.9, Surface::Metal);
const BEAM: Material = m(0.1, 0.105, 0.11, 0.6, 0.3, Surface::Plain);
/// Sprinkler pipes and ducts under the ceiling.
const PIPE: Material = m(0.26, 0.27, 0.28, 0.45, 0.7, Surface::Plain);
const BLUE: Material = m(0.02, 0.24, 0.42, 0.6, 0.0, Surface::Plain);
const LINE: Material = m(0.8, 0.8, 0.75, 0.7, 0.0, Surface::Plain);
const RED: Material = m(0.6, 0.04, 0.04, 0.6, 0.0, Surface::Plain);
const YELLOW: Material = m(0.85, 0.65, 0.02, 0.6, 0.0, Surface::Plain);
const BLACK: Material = m(0.02, 0.02, 0.022, 0.6, 0.0, Surface::Plain);
const TUBE: Material = m(0.95, 1.0, 0.95, 0.5, 0.0, Surface::Lamp);

const fn plain(material: Material) -> Skin {
    Skin { outer: material, inner: material, edge: material }
}

/// The slab's thickness, and the headroom between a floor and the underside of what's over it.
const THICK: f32 = 0.45;
/// Where the slab over the upper floor is, underneath.
const SOFFIT_1: f32 = -0.5;
const SOFFIT_2: f32 = CAR_PARK[0] - THICK;

/// The floor's extent: everything under the shop (x low, z low, x high, z high). The warehouse and yard reach further south
/// than the wing does.
const UNDER: [Rect; 2] = [(WEST, NORTH, YARD_EAST, 43.0), (YARD_EAST, NORTH, EAST, SOUTH)];
/// The lobby under the mall that the travelators arrive in.
const LOBBY: Rect = (EAST, -15.0, 47.0, 43.0);
/// The ramp between the floors, with its top end by the back wall of the warehouse, and the way out to Crown Lane.
pub const RAMP: Rect = (0.5, -19.0, 6.5, 17.0);
const WAY_OUT_LANE: Rect = (EXIT[0], NORTH, EXIT[1], -26.0);
/// The way in from Bell Street: its ramp's top is the street's edge, 5 m outside, and it comes down 14 m from there under the
/// yard, which is 15 per cent and leaves the 2.5 m the height bar allows (survey) where it passes under the building.
const WAY_IN_LANE: Rect = (1.1, 34.2, 6.6, 43.0);
const STREET_EDGE: f32 = 48.2;
/// The well the travelators come down in the mall.
const WELL: Rect = super::mall::WELL;
/// Bays are 2.5 m wide and 5 m deep, a double row either side of a 6 m aisle: 16 m to a module.
const MODULE: f32 = 16.0;

fn overlaps(a: Rect, b: Rect) -> bool {
    a.0 < b.2 && a.2 > b.0 && a.1 < b.3 && a.3 > b.1
}

/// What's left of `rect` with `hole` cut out of it.
fn minus(rect: Rect, hole: Rect) -> Vec<Rect> {
    if !overlaps(rect, hole) {
        return vec![rect];
    }
    let (hx0, hz0, hx1, hz1) = (hole.0.max(rect.0), hole.1.max(rect.1), hole.2.min(rect.2), hole.3.min(rect.3));
    [(rect.0, rect.1, rect.2, hz0), (rect.0, hz1, rect.2, rect.3), (rect.0, hz0, hx0, hz1), (hx1, hz0, rect.2, hz1)].into_iter().filter(|r| r.2 - r.0 > 0.05 && r.3 - r.1 > 0.05).collect()
}

fn without(rects: &[Rect], holes: &[Rect]) -> Vec<Rect> {
    holes.iter().fold(rects.to_vec(), |left, &hole| left.into_iter().flat_map(|r| minus(r, hole)).collect())
}

/// A flat rectangle at height `y`, facing up or down.
fn flat(mesh: &mut MeshData, r: Rect, y: f32, up: bool, material: Material) {
    let corners = [Vec3::new(r.0, y, r.3), Vec3::new(r.2, y, r.3), Vec3::new(r.2, y, r.1), Vec3::new(r.0, y, r.1)];
    face(mesh, corners, if up { Vec3::Y } else { Vec3::NEG_Y }, material);
}

pub fn build(ctx: &mut Context, s: &mut Scene, posters: &Posters) {
    ramps(ctx, s);
    let mut made = HashMap::new();
    for level in 0..2 {
        floor(ctx, s, level);
        walls(s, level, posters);
        lights(s, level);
        columns(ctx, s, level);
        bays(ctx, s, level, &mut made);
    }
    lobby(ctx, s, posters);
    real_cars(ctx);
}

/// What's on each floor that isn't floor: the holes in it.
fn holes(level: usize) -> Vec<Rect> {
    if level == 0 {
        vec![RAMP, WAY_OUT_LANE, WAY_IN_LANE]
    } else {
        Vec::new()
    }
}

fn floor(ctx: &mut Context, s: &mut Scene, level: usize) {
    let top = CAR_PARK[level];
    let mut pieces = without(&UNDER, &holes(level));
    if level == 0 {
        pieces.push(LOBBY);
    }
    for r in pieces {
        let skin = plain(if r == LOBBY { ROOM_FLOOR } else { TARMAC });
        // poured a bay of columns at a time
        for [x0, x1] in lengths(r.0, r.2, 7.5) {
            for [z0, z1] in lengths(r.1, r.3, 8.0) {
                s.cuboid(ctx, Vec3::new(x0, top - THICK, z0), Vec3::new(x1, top, z1), skin, true);
            }
        }
    }
    // the soffit over it, white-grey, and the roof's holes at the travelators
    let over = if level == 0 { SOFFIT_1 } else { SOFFIT_2 };
    // (Bell Street's ramp is over the lower floor, but doesn't come through its ceiling)
    let ceiling = without(&UNDER, &if level == 0 { vec![WELL] } else { vec![RAMP, WAY_OUT_LANE] });
    let mut mesh = MeshData::default();
    if level == 0 {
        // the lobby's is tiled, with square lamps in it
        for r in without(&[LOBBY], &[WELL]) {
            flat(&mut mesh, r, over - 0.005, false, ROOM_CEILING);
        }
        for k in 0..18 {
            for x in [38.6, 45.4] {
                let z = LOBBY.1 + 1.8 + 3.2 * k as f32;
                if !overlaps((x - 0.7, z - 0.4, x + 0.7, z + 0.4), WELL) {
                    flat(&mut mesh, (x - 0.6, z - 0.3, x + 0.6, z + 0.3), over - 0.012, false, TUBE);
                }
            }
        }
    }
    for r in ceiling {
        flat(&mut mesh, r, over - 0.005, false, SOFFIT);
    }
    s.draw(Vec3::new(0.0, over, 0.0), &mesh);
    // the lighting of the floor, fitted like the sales floor's
    let (low, high) = (top - 0.2, over);
    let room = |(x0, z0): (f32, f32), (x1, z1): (f32, f32), color: Vec3, light: f32| Room { low: Vec3::new(x0, low, z0), high: Vec3::new(x1, high, z1), color, light, lamps: [0.0, 5.5], hung: high - 0.03 };
    ctx.rooms.push(room((WEST, NORTH), (EAST + 0.2, 43.0), Vec3::new(0.93, 1.0, 0.96), 0.32));
    if level == 0 {
        ctx.rooms.push(room((EAST + 0.2, LOBBY.1), (LOBBY.2, LOBBY.3), Vec3::new(1.0, 0.96, 0.84), 0.95));
    }
}

/// The inside faces of the walls round a floor, white ribbed sheet, with the way in and out left bare.
fn walls(s: &mut Scene, level: usize, posters: &Posters) {
    let (y0, y1) = (CAR_PARK[level], if level == 0 { SOFFIT_1 } else { SOFFIT_2 });
    let mut mesh = MeshData::default();
    let mut wall = |a: (f32, f32), b: (f32, f32), normal: Vec3| {
        posters.paper(&mut mesh, Poster::Ribs, a, b, [y0, y1], normal, Vec2::new(2.4, 2.4));
    };
    wall((WEST + 0.01, NORTH), (WEST + 0.01, 43.0), Vec3::X);
    // the north wall, but for the way out
    if level == 0 {
        wall((WEST, NORTH + 0.01), (EXIT[0], NORTH + 0.01), Vec3::Z);
        wall((EXIT[1], NORTH + 0.01), (EAST, NORTH + 0.01), Vec3::Z);
    } else {
        wall((WEST, NORTH + 0.01), (EAST, NORTH + 0.01), Vec3::Z);
    }
    // the south walls, but for the way in
    wall((WEST, 42.99), (if level == 0 { 1.0 } else { YARD_EAST }, 42.99), Vec3::NEG_Z);
    if level == 0 {
        wall((6.6, 42.99), (YARD_EAST, 42.99), Vec3::NEG_Z);
    }
    wall((YARD_EAST, SOUTH - 0.01), (EAST, SOUTH - 0.01), Vec3::NEG_Z);
    // the east wall, with the lobby's opening on the upper floor
    if level == 0 {
        wall((EAST - 0.01, NORTH), (EAST - 0.01, 26.0), Vec3::NEG_X);
        wall((EAST - 0.01, 34.0), (EAST - 0.01, SOUTH), Vec3::NEG_X);
    } else {
        wall((EAST - 0.01, NORTH), (EAST - 0.01, SOUTH), Vec3::NEG_X);
    }
    if level == 0 {
        // the lobby's own, cream
        let (x0, z0, x1, z1) = LOBBY;
        let shop = x0 + 0.46;
        for (a, b, normal) in [((shop, z0), (shop, 26.0), Vec3::X), ((shop, 34.0), (shop, z1), Vec3::X), ((x1 - 0.01, z0), (x1 - 0.01, z1), Vec3::NEG_X), ((x0, z0 + 0.01), (x1, z0 + 0.01), Vec3::Z), ((x0, z1 - 0.01), (x1, z1 - 0.01), Vec3::NEG_Z)] {
            face(&mut mesh, [Vec3::new(a.0, y0, a.1), Vec3::new(b.0, y0, b.1), Vec3::new(b.0, y1, b.1), Vec3::new(a.0, y1, a.1)], normal, ROOM);
        }
    }
    // two dark rails along the foot of the long ones, where a bumper would meet them
    let rail = m(0.12, 0.125, 0.135, 0.5, 0.6, Surface::Plain);
    for y in [y0 + 0.34, y0 + 0.58] {
        for (low, high) in [((WEST + 0.02, NORTH + 6.0), (WEST + 0.07, 42.0)), ((8.0, SOUTH - 0.07), (EAST - 1.0, SOUTH - 0.02))] {
            slab(&mut mesh, Vec3::new(low.0, y, low.1), Vec3::new(high.0, y + 0.13, high.1), rail);
        }
    }
    s.draw(Vec3::new(0.0, y0, 0.0), &mesh);
}

/// Rows of strip lights hung on the soffit, kept clear of the holes in it.
fn lights(s: &mut Scene, level: usize) {
    let over = if level == 0 { SOFFIT_1 } else { SOFFIT_2 } - 0.02;
    let mut mesh = MeshData::default();
    let mut z = NORTH + 2.75;
    while z < 43.0 {
        let mut x = WEST + 2.0;
        while x < EAST {
            let r = (x, z - 0.1, x + 1.5, z + 0.1);
            let blocked = if level == 0 { overlaps(r, WELL) } else { overlaps(r, RAMP) || overlaps(r, WAY_OUT_LANE) };
            let past = x + 1.5 > YARD_EAST && z > SOUTH;
            if !blocked && !past {
                flat(&mut mesh, r, over, false, TUBE);
            }
            x += 4.5;
        }
        z += 5.5;
    }
    s.draw(Vec3::new(0.0, over, 0.0), &mesh);
}

/// Concrete columns on lines between the back-to-back rows, banded red at eye height and guarded yellow and black at the foot.
fn columns(ctx: &mut Context, s: &mut Scene, level: usize) {
    let y = CAR_PARK[level];
    let top = if level == 0 { SOFFIT_1 } else { SOFFIT_2 };
    let mut mesh = MeshData::default();
    // the beams they carry, and the pipes under those
    let mut over = MeshData::default();
    for k in 0..10 {
        let x = -33.0 + 7.5 * k as f32;
        for (z0, z1) in [(NORTH, -19.5), (-19.5, 17.5), (17.5, SOUTH)] {
            if !overlaps((x - 0.2, z0, x + 0.2, z1), RAMP) && !overlaps((x - 0.2, z0, x + 0.2, z1), WAY_OUT_LANE) && !(level == 0 && overlaps((x - 0.2, z0, x + 0.2, z1), WAY_IN_LANE)) {
                slab(&mut over, Vec3::new(x - 0.11, top - 0.26, z0), Vec3::new(x + 0.11, top - 0.005, z1), BEAM);
            }
        }
    }
    for (x, r) in [(-30.2, 0.09), (-11.4, 0.06), (12.2, 0.09), (12.5, 0.05), (31.0, 0.07)] {
        over.append(&glengine::tube(Vec3::new(x, top - 0.4, NORTH + 0.2), Vec3::new(x, top - 0.4, 17.0), r, r, 8, PIPE));
    }
    s.draw(Vec3::new(0.0, top, 0.0), &over);
    let head = if level == 0 { RED } else { BLUE };
    for line in 1..5 {
        let z = NORTH + MODULE * line as f32;
        for k in 0..10 {
            let x = -33.0 + 7.5 * k as f32;
            let at = (x - 0.5, z - 0.5, x + 0.5, z + 0.5);
            if x == 4.5 || (x == -18.0 && z < -20.0) || overlaps(at, RAMP) || z > SOUTH - 1.0 && x > YARD_EAST {
                continue;
            }
            let c = Vec3::new(x, y, z);
            // white steel, a red panel at its head with the level on it and one band of yellow and black at a bumper's height (the
            // survey's photographs of the bays)
            s.cuboid(ctx, c + Vec3::new(-0.15, 0.0, -0.15), Vec3::new(x + 0.15, top, z + 0.15), plain(PAINTED), true);
            slab(&mut mesh, Vec3::new(x - 0.156, top - 0.95, z - 0.156), Vec3::new(x + 0.156, top - 0.02, z + 0.156), head);
            slab(&mut mesh, c + Vec3::new(-0.19, 0.46, -0.19), c + Vec3::new(0.19, 0.64, 0.19), YELLOW);
            for k in [-1.0f32, 1.0] {
                slab(&mut mesh, c + Vec3::new(-0.07, 0.46, k * 0.19 - 0.004), c + Vec3::new(0.07, 0.64, k * 0.19 + 0.004), BLACK);
                slab(&mut mesh, c + Vec3::new(k * 0.19 - 0.004, 0.46, -0.07), c + Vec3::new(k * 0.19 + 0.004, 0.64, 0.07), BLACK);
            }
        }
    }
    s.draw(Vec3::new(0.0, y + 1.0, 0.0), &mesh);
}

/// The bays: painted lines between them, disabled ones by the lobby, and cars in a third of the rest.
fn bays(ctx: &mut Context, s: &mut Scene, level: usize, made: &mut HashMap<u64, Arc<Kit>>) {
    let y = CAR_PARK[level] + 0.004;
    let mut rng = Rng::new(0xCA2 + level as u64);
    let mut lines = MeshData::default();
    for module in 0..5 {
        let z0 = NORTH + MODULE * module as f32;
        for (row, (from, to, nose)) in [(z0, z0 + 5.0, 1.0f32), (z0 + 11.0, z0 + 16.0, -1.0)].into_iter().enumerate() {
            let _ = row;
            if to > SOUTH + 0.9 {
                continue;
            }
            for k in 0..28 {
                let x0 = WEST + 0.2 + 2.5 * k as f32;
                let bay = (x0, from, x0 + 2.5, to);
                let kept_clear = overlaps(bay, RAMP) || overlaps(bay, WAY_OUT_LANE) || (level == 0 && (overlaps(bay, (0.0, 17.0, 7.0, 43.0)) || overlaps(bay, WELL))) || (x0 + 2.5 > YARD_EAST && to > SOUTH - 0.1 + 0.0 && from > SOUTH - 5.2);
                if kept_clear || x0 + 2.5 > EAST - 0.1 {
                    continue;
                }
                // lines down the side of every bay
                flat(&mut lines, (x0 - 0.05, from, x0 + 0.05, to), y, true, LINE);
                // the disabled bays: the nearest to the lobby's opening on the upper floor
                let disabled = level == 0 && module == 4 && row == 0 && x0 > 29.0;
                if disabled {
                    wheelchair(&mut lines, Vec3::new(x0 + 1.25, y + 0.002, 0.5 * (from + to)));
                    // and hatching across its end, to get out into
                    for k in 0..5 {
                        let x = x0 + 0.1 + 0.48 * k as f32;
                        let bar = [Vec3::new(x, y, from + 1.0), Vec3::new(x + 0.1, y, from + 1.0), Vec3::new(x + 0.45, y, from + 0.1), Vec3::new(x + 0.35, y, from + 0.1)];
                        face(&mut lines, bar, Vec3::Y, LINE);
                    }
                    flat(&mut lines, (x0, from + 1.0, x0 + 2.5, from + 1.1), y, true, LINE);
                }
                let car = !disabled && rng.f32() < 0.33;
                if car {
                    parked(ctx, made, &mut rng, Vec3::new(x0 + 1.25, CAR_PARK[level], 0.5 * (from + to)), nose);
                }
            }
        }
    }
    s.draw(Vec3::new(0.0, y, 0.0), &lines);
}

/// The figure in a wheelchair, a metre and a half high in white paint, read from the aisle to the north.
fn wheelchair(mesh: &mut MeshData, at: Vec3) {
    let mut stroke = |a: (f32, f32), b: (f32, f32)| {
        let (a, b) = (Vec3::new(a.0, 0.0, -a.1), Vec3::new(b.0, 0.0, -b.1));
        let side = (b - a).cross(Vec3::Y).normalize_or_zero() * 0.055;
        face(mesh, [at + a - side, at + b - side, at + b + side, at + a + side], Vec3::Y, LINE);
    };
    // the wheel, most of the way round, then the back, the arm, the lap and the shin
    for k in 0..15 {
        let on = |k: i32| {
            let turn = 1.9 + k as f32 * 0.3;
            (-0.1 + 0.42 * turn.cos(), -0.3 + 0.42 * turn.sin())
        };
        stroke(on(k), on(k + 1));
    }
    for (a, b) in [((-0.12, 0.42), (-0.05, -0.05)), ((-0.09, 0.2), (0.26, 0.18)), ((-0.05, -0.05), (0.32, -0.07)), ((0.32, -0.07), (0.5, -0.55)), ((0.5, -0.55), (0.66, -0.5)), ((-0.13, 0.56), (-0.13, 0.7))] {
        stroke(a, b);
    }
}

/// A still car in a bay: one of the engine's cars in one of six paints, its mesh built once for each pair and shared by every
/// car like it. Hit hard enough to shift it, it's shoved along.
fn parked(ctx: &mut Context, made: &mut HashMap<u64, Arc<Kit>>, rng: &mut Rng, at: Vec3, nose: f32) {
    const PAINTS: [(f32, f32, f32); 6] = [(0.6, 0.62, 0.65), (0.05, 0.05, 0.06), (0.55, 0.05, 0.05), (0.02, 0.12, 0.35), (0.85, 0.85, 0.83), (0.1, 0.2, 0.12)];
    const MODELS: [CarModel; 3] = [CarModel::Hatchback, CarModel::Hatchback, CarModel::Coupe];
    let model = (rng.f32() * MODELS.len() as f32) as usize % MODELS.len();
    let paint = (rng.f32() * PAINTS.len() as f32) as usize % PAINTS.len();
    let key = 0xCA2_0000 + (model * PAINTS.len() + paint) as u64;
    let kit = made.entry(key).or_insert_with(|| {
        let mesh = glengine::still_car_mesh(ctx, MODELS[model], Vec3::from(PAINTS[paint]));
        let (low, high) = mesh.vertices.iter().map(|v| Vec3::from(v.position)).fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(p), high.max(p)));
        let mut kit = Kit { mesh, parts: Vec::new() };
        let stuff = stuff::PARKED;
        kit.part(low, high, stuff.breaks, stuff.gives, stuff.substance, stuff.density);
        Arc::new(kit)
    });
    let kit = kit.clone();
    let turn = if nose > 0.0 { 0.0 } else { std::f32::consts::PI };
    ctx.spawn_kit(key, &kit, at, Quat::from_rotation_y(turn), &[[kit.parts[0].low, kit.parts[0].high]]);
}

/// The lobby under the mall: a finished room, cream and tiled, where the travelators and the stair come down. Its doors are in a front
/// of slats like the shop's own (the survey's photographs of the car park's entrances and its travelators; what hangs where is a guess).
fn lobby(ctx: &mut Context, s: &mut Scene, posters: &Posters) {
    let y = CAR_PARK[0];
    let mut mesh = MeshData::default();
    let (x0, x1) = (EAST + 0.45, LOBBY.2);
    // rails along both sides at a trolley's height and a hand's
    for (x, z0, z1) in [(x1 - 0.09, LOBBY.1, LOBBY.3), (x0 + 0.09, LOBBY.1, 25.6), (x0 + 0.09, 34.4, LOBBY.3)] {
        for up in [0.26, 0.92] {
            mesh.append(&glengine::tube(Vec3::new(x, y + up, z0 + 0.1), Vec3::new(x, y + up, z1 - 0.1), 0.028, 0.028, 8, STEEL));
        }
    }
    // food as high as the wall
    for (x, out, z, wide, poster) in [(x1 - 0.02, Vec3::NEG_X, 1.5, 4.6, Poster::Apples), (x1 - 0.02, Vec3::NEG_X, 8.2, 3.4, Poster::Loaves), (x1 - 0.02, Vec3::NEG_X, 20.0, 4.6, Poster::Vine), (x0 + 0.02, Vec3::X, 16.0, 4.6, Poster::Pears)] {
        posters.hang(&mut mesh, poster, Vec3::new(x, y + 1.95, z), out, Vec2::new(wide, 2.6), 0.0);
    }
    s.draw(Vec3::new(45.0, y, 10.0), &mesh);
    let at = Vec3::new(41.0, SOFFIT_1 - 0.75, 12.4);
    let mut sign = MeshData::default();
    posters.hang(&mut sign, Poster::StoreEntrance, at + Vec3::Z * 0.022, Vec3::Z, Vec2::new(2.3, 1.05), 0.1);
    for x in [-0.9, 0.9] {
        sign.append(&glengine::tube(at + Vec3::new(x, 0.5, 0.0), Vec3::new(at.x + x, SOFFIT_1, at.z), 0.005, 0.005, 4, STEEL));
    }
    s.dressed(ctx, Frame::south(at.x - 1.15, at.z), [0.0, 2.3], [at.y - 0.53, at.y + 0.53], [-0.02, 0.02], plain(super::looks::NAVY_METAL), Some(stuff::SIGN), &sign);

    // the front, across the opening from the car park: slats, glass doors in the middle, pears to the left and a lit screen to the right
    const SLAT: Material = m(0.3, 0.155, 0.075, 0.5, 0.0, Surface::Wood);
    const BEHIND: Material = m(0.045, 0.024, 0.014, 0.7, 0.0, Surface::Plain);
    let f = Frame::west(EAST + 0.05, 26.0);
    let (long, head) = (8.0, 2.4);
    let doors = [3.0, 5.4];
    for (u, v) in [([0.0, doors[0]], [y, SOFFIT_1]), ([doors[1], long], [y, SOFFIT_1]), (doors, [y + head, SOFFIT_1])] {
        s.block(ctx, f, u, v, [-0.2, 0.0], Skin { outer: BEHIND, inner: ROOM, edge: ROOM }, true);
        let mut up = v[0] + 0.02;
        while up + 0.06 < v[1] {
            s.block(ctx, f, u, [up, up + 0.062], [0.0, 0.04], plain(SLAT), false);
            up += 0.094;
        }
    }
    for u in [[doors[0], doors[0] + 0.55], [doors[1] - 0.55, doors[1]]] {
        s.glaze(ctx, f, u, [y + 0.02, y + head], -0.1, 1, true);
    }
    s.block(ctx, f, doors, [y + head - 0.12, y + head], [-0.16, 0.05], plain(STEEL), true);
    let mut hung = MeshData::default();
    // read from the car park, west of it: its left is the north
    posters.hang(&mut hung, Poster::Pears, f.at(1.5, y + 1.55, 0.055), f.out, Vec2::new(1.7, 1.5), 0.0);
    slab(&mut hung, f.at(5.75, y, 0.16).min(f.at(6.85, y + 2.4, 0.0)), f.at(5.75, y, 0.16).max(f.at(6.85, y + 2.4, 0.0)), super::looks::NAVY_METAL);
    s.draw(f.at(4.0, y + 1.0, 0.0), &hung);
    for u in [1.2, 2.9, 4.4, 5.9] {
        let foot = f.at(u, y, 1.7);
        let mut post = glengine::tube(foot, foot + Vec3::Y * 1.05, 0.06, 0.06, 10, STEEL);
        super::mall::disc(&mut post, foot + Vec3::Y * 1.05, 0.06, Vec3::Y, 10, STEEL);
        s.solid_as(ctx, glengine::physics::Body::new_static(glengine::physics::Shape::cuboid(Vec3::new(0.055, 0.52, 0.055))).with_position(foot + Vec3::Y * 0.52), &post, stuff::POST);
    }
    // trolleys waiting inside, pushed together
    super::mall::trolleys(ctx, Vec3::new(x1 - 0.55, y, 29.0), Vec3::Z, 16);
}

/// The ramps: one down from Bell Street into the upper floor, one between the floors, one up from the upper floor to Crown Lane.
fn ramps(ctx: &mut Context, s: &mut Scene) {
    let tarmac = |_n: Vec3| TARMAC;
    let slope = |s: &mut Scene, ctx: &mut Context, x: [f32; 2], z: [f32; 2], y: [f32; 2]| {
        let top = |x: f32, z: f32, y: f32| Vec3::new(x, y, z);
        let points = [top(x[0], z[0], y[0]), top(x[1], z[0], y[0]), top(x[0], z[1], y[1]), top(x[1], z[1], y[1])];
        let under: Vec<Vec3> = points.iter().map(|p| *p - Vec3::Y * 0.5).collect();
        let all: Vec<Vec3> = points.iter().chain(under.iter()).copied().collect();
        s.convex(ctx, &all, tarmac, stuff::SLAB);
    };
    // between the floors: 36 m long, 12 per cent, rising towards the south
    slope(s, ctx, [RAMP.0, RAMP.2], [RAMP.1, RAMP.3], [CAR_PARK[1], CAR_PARK[0]]);
    // the way out: from the upper floor north to Crown Lane's level
    let lane = surface(0.5 * (EXIT[0] + EXIT[1]), NORTH - 1.5);
    slope(s, ctx, [EXIT[0], EXIT[1]], [-39.5, -26.0], [lane, CAR_PARK[0]]);
    // the way in: from Bell Street's level down into the upper floor
    let street = surface(3.5, STREET_EDGE);
    slope(s, ctx, [WAY_IN_LANE.0, WAY_IN_LANE.2], [WAY_IN_LANE.1, STREET_EDGE], [CAR_PARK[0], street]);
    // a wall along its side as it comes down past the bays: the other side's the yard's own
    let rises = |z: f32| CAR_PARK[0] + (street - CAR_PARK[0]) * (z - WAY_IN_LANE.1) / (STREET_EDGE - WAY_IN_LANE.1);
    let (x, z0, z1) = (WAY_IN_LANE.0, WAY_IN_LANE.1, WAY_IN_LANE.3);
    let side: Vec<Vec3> = [(z0, CAR_PARK[0]), (z1, CAR_PARK[0]), (z0, rises(z0) + 0.9), (z1, rises(z1) + 0.9)].into_iter().flat_map(|(z, y)| [Vec3::new(x - 0.2, y, z), Vec3::new(x, y, z)]).collect();
    s.convex(ctx, &side, |_| super::looks::BRICKWORK, stuff::BRICK);
    // the walls of the way in, where the ground is cut away beside it
    s.cuboid(ctx, Vec3::new(6.6, CAR_PARK[1], 42.65), Vec3::new(7.1, street + 1.2, 48.4), plain(super::looks::BRICKWORK), true);
}

/// Real cars, two of them, parked on the upper floor near the lobby for someone to drive.
fn real_cars(ctx: &mut Context) {
    for (x, z, facing) in [(14.0, 39.5, 0.0f32), (24.0, 28.5, std::f32::consts::PI)] {
        glengine::spawn_car(ctx, Vec3::new(x, CAR_PARK[0] + 0.02, z), facing, 0.0);
    }
}
