//! The Crown Centre's mall. Its plan is the one on the pavilion's own board, set against the mapped passage: from the pavilion a wide
//! passage runs down past the cafe, which is an island, with shops along its other side, and another goes behind the cafe to the
//! shop's doors. It has a white ceiling with round rooflights, and a sculpture of steel books hanging from it. What the cafe's
//! furnished with and the shops are in `cafe` and `shops`.

use super::letters::{self, Line};
use super::looks::{INDOORS, NAVY_METAL, PANEL, PANELS};
use super::posters::{Poster, Posters};
use super::scene::{Frame, Scene, Skin};
use super::walls::{inside, HALL, PAVILION};
use super::{cafe, shops};
use crate::shop::plan::*;
use crate::shop::shelving::slab;
use crate::shop::stuff;
use glengine::glam::{Mat4, Quat, Vec2, Vec3};
use glengine::physics::{Body, BodyHandle, Rng, Shape};
use glengine::render::{Material, MeshData, Room, Surface};
use glengine::{Context, Destructible, Kit, ObjectId};
use std::f32::consts::TAU;
use std::sync::Arc;

/// The ceiling: how high it is over a person's height in photograph 18, and over the shop's doors in the survey's of them. The cafe's
/// goes up to under the roof.
pub const CEILING_AT: f32 = 3.9;
pub const CAFE_CEILING: f32 = 5.5;
/// The shop's wall as the mall sees it, and the fronts along the north side of the passage to it.
pub const FRONT: f32 = EAST + 0.45;
pub const NORTH_FRONTS: f32 = -26.9;

/// The cafe's corners: the one towards the pavilion, the one on the passage to the shop, where the lifts are behind it, and its far end.
/// Then its wall with the mural on, which has the lifts at its north end.
pub const TIP: (f32, f32) = (63.2, -11.0);
pub const NEAR_SHOP: (f32, f32) = (55.8, -19.8);
pub const FAR_END: (f32, f32) = (45.3, 9.2);
pub const MURAL_AT: f32 = 45.3;
pub const LIFTS: [Vec3; 2] = [Vec3::new(45.0, 0.0, -19.8), Vec3::new(47.6, CEILING_AT, -15.0)];

/// The line of shops across the passage from it, from the pavilion down; the passage to the Town Hall beside the last of them; and the
/// library's front, south of that.
pub const SHOPS: [(f32, f32); 2] = [(71.3, -9.5), (55.7, 8.4)];
const TO_TOWN_HALL: [(f32, f32); 3] = [(62.4, 16.0), (57.6, 21.2), (50.9, 14.5)];
pub const LIBRARY: [(f32, f32); 2] = [(48.5, 17.0), (48.5, 43.3)];
/// The doors between the passage and the pavilion.
const LOBBY_DOORS: [(f32, f32); 2] = [(64.1, -18.5), (71.3, -9.5)];

const fn m(r: f32, g: f32, b: f32, rough: f32, metal: f32, surface: Surface) -> Material {
    Material::new(Vec3::new(r, g, b), rough, metal, surface)
}
const TILE: Material = m(0.6, 0.565, 0.46, 0.09, 0.0, Surface::Vinyl);
const PLANKS: Material = m(0.37, 0.31, 0.26, 0.4, 0.0, Surface::Wood);
const CHECK: Material = m(0.21, 0.25, 0.31, 0.12, 0.0, Surface::Vinyl);
pub const WHITE: Material = m(0.86, 0.86, 0.84, 0.7, 0.0, Surface::Plain);
/// Square metal trays with a joint round each.
const TRAYS: Material = m(0.94, 0.94, 0.93, 0.5, 0.0, Surface::Vinyl);
const JOINT: Material = m(0.5, 0.5, 0.5, 0.8, 0.0, Surface::Plain);
pub const COLUMN: Material = m(0.095, 0.12, 0.155, 0.5, 0.1, Surface::Plain);
pub const STEEL: Material = m(0.5, 0.52, 0.55, 0.3, 1.0, Surface::Metal);
const SLAT: Material = m(0.3, 0.155, 0.075, 0.5, 0.0, Surface::Wood);
const BEHIND_SLATS: Material = m(0.045, 0.024, 0.014, 0.7, 0.0, Surface::Plain);
pub const BLACK: Material = m(0.02, 0.021, 0.024, 0.35, 0.0, Surface::Plain);
/// Roller shutters, white, and the light that comes through the slots in them.
const SHUTTER: Material = m(0.82, 0.82, 0.8, 0.5, 1.0, Surface::Cladding);
const SLOT: Material = m(0.42, 0.42, 0.4, 0.6, 0.0, Surface::Lamp);
pub const DOWNLIGHT: Material = m(1.0, 0.97, 0.9, 0.5, 0.0, Surface::Lamp);
const DAYLIGHT: Material = m(0.82, 0.9, 1.0, 0.5, 0.0, Surface::Lamp);
/// What the books are made of: rusted dark and bright, grey and bare steel, and brass.
const PAGES: [Material; 7] = [
    m(0.16, 0.055, 0.025, 0.7, 0.4, Surface::Plain),
    m(0.13, 0.05, 0.028, 0.7, 0.4, Surface::Plain),
    m(0.42, 0.17, 0.075, 0.55, 0.5, Surface::Plain),
    m(0.075, 0.085, 0.085, 0.5, 0.6, Surface::Plain),
    m(0.32, 0.33, 0.32, 0.35, 0.8, Surface::Plain),
    m(0.5, 0.42, 0.17, 0.4, 0.6, Surface::Plain),
    m(0.34, 0.33, 0.29, 0.45, 0.6, Surface::Plain),
];

pub const fn plain(material: Material) -> Skin {
    Skin { outer: material, inner: material, edge: material }
}
const WALL: Skin = plain(WHITE);

/// What its lamps light. What's behind its walls is shut up, so the boxes needn't follow them.
const LIT: [(f32, f32, f32, f32); 4] = [(FRONT, -27.9, 67.6, 22.0), (67.5, -15.6, 72.3, -7.0), (67.5, -18.2, 70.0, -15.5), (FRONT, 21.9, 48.6, 43.0)];

/// The shop's two sets of sliding doors: where each opening's middle is, in z.
const DOOR_ZS: [f32; 2] = [WAY_IN.z, WAY_OUT.z];
/// The well the travelators down to the car park go in (x low, z low, x high, z high), and where their belts start.
pub const WELL: (f32, f32, f32, f32) = (38.3, -13.6, 43.2, 9.0);
pub const BELT_HEAD: f32 = -12.2;

/// One leaf of a sliding door: a kinematic pane of toughened glass with its frame riding on it. With the glass gone the frame stays where
/// it was, and there's nothing in it to walk into.
struct Leaf {
    frame: ObjectId,
    body: BodyHandle,
    door: usize,
    shut: f32,
    open: f32,
}

pub struct Mall {
    leaves: Vec<Leaf>,
}

/// How fast leaves slide, m/s, and how near someone must be to a door to open it.
const SLIDE: f32 = 1.1;
const NEAR: f32 = 3.0;

impl Mall {
    /// Opens the doors people are at and shuts the rest.
    pub fn update(&mut self, ctx: &mut Context) {
        let people: Vec<Vec3> = ctx
            .humans
            .iter()
            .filter_map(|h| ctx.objects.get(*h.parts.first()?)?.body)
            .filter_map(|b| ctx.world.body(b).map(|b| b.position))
            .chain(ctx.puppets().map(|(_, p)| p.at()))
            .collect();
        let wanted = |door: usize| people.iter().any(|p| (p.x - FRONT).abs() < NEAR + 1.0 && (p.z - DOOR_ZS[door]).abs() < NEAR && p.y < 2.5);
        for leaf in &self.leaves {
            let target = if wanted(leaf.door) { leaf.open } else { leaf.shut };
            let Some(body) = ctx.world.body_mut(leaf.body) else { continue };
            let left = target - body.position.z;
            if left.abs() <= SLIDE * 0.03 {
                body.position.z = target;
                body.linear_velocity = Vec3::ZERO;
            } else {
                body.linear_velocity = Vec3::Z * SLIDE * left.signum();
            }
            let at = body.position;
            if let Some(frame) = ctx.objects.get_mut(leaf.frame) {
                frame.transform = Mat4::from_translation(at);
            }
        }
    }
}

/// A flat disc at `centre` facing `normal`.
pub fn disc(mesh: &mut MeshData, centre: Vec3, radius: f32, normal: Vec3, sides: usize, material: Material) {
    let across = normal.any_orthonormal_vector();
    let along = normal.cross(across);
    let mut points: Vec<Vec3> = (0..sides)
        .map(|k| {
            let angle = TAU * k as f32 / sides as f32;
            centre + (across * angle.cos() + along * angle.sin()) * radius
        })
        .collect();
    if (points[1] - points[0]).cross(points[2] - points[0]).dot(normal) < 0.0 {
        points.reverse();
    }
    mesh.add_polygon(&points, normal, material);
}

/// A box in the mall, solid or drawn only.
pub fn boxed(s: &mut Scene, ctx: &mut Context, low: Vec3, high: Vec3, material: Material, solid: bool) {
    s.cuboid(ctx, low, high, plain(material), solid);
}

/// The face of a wall from `a` to `b` as it's seen from `from`.
pub fn seen_from(from: (f32, f32), a: (f32, f32), b: (f32, f32)) -> Frame {
    let f = Frame::between(a, b, from);
    Frame { out: -f.out, ..f }
}

pub fn build(ctx: &mut Context, s: &mut Scene, posters: &Posters) -> Mall {
    floor(ctx, s);
    walls(ctx, s, posters);
    ceiling(ctx, s);
    edges(ctx, s);
    books(ctx, s);
    let mall = timber_front(ctx, s);
    cafe::build(ctx, s, posters);
    shops::build(ctx, s, posters);
    for z in [0.0, 0.68] {
        trolleys(ctx, TROLLEYS + Vec3::Z * z, Vec3::X, 12);
    }
    well(ctx, s, posters);
    mall
}

/// The tiled floor, poured in pieces round the well.
fn floor(ctx: &mut Context, s: &mut Scene) {
    let skin = plain(TILE);
    let (w0, z0, w1, z1) = WELL;
    const EDGE: f32 = 47.0;
    for (x0, zz0, x1, zz1) in [(FRONT, -27.7, EDGE, z0), (FRONT, z0, w0, z1), (w1, z0, EDGE, z1), (FRONT, z1, EDGE, 37.6)] {
        s.cuboid(ctx, Vec3::new(x0, -0.5, zz0), Vec3::new(x1, 0.0, zz1), skin, true);
    }
    let rest: Vec<(f32, f32)> = [(EDGE, -27.7)].into_iter().chain(HALL[1..16].iter().copied()).chain([(EDGE, 42.6)]).collect();
    s.slab(ctx, &rest, 0.0, 0.5, skin, stuff::SLAB);
    s.slab(ctx, &[(FRONT, 37.6), (EDGE, 37.6), (EDGE, 42.6), (46.6, 42.5)], 0.0, 0.5, skin, stuff::SLAB);
    // the cafe's is laid with greyish boards (photograph 6)
    let mut boards = MeshData::default();
    let lifts = LIFTS[1];
    let edge = |x: f32| FAR_END.1 + (x - FAR_END.0) * (TIP.1 - FAR_END.1) / (TIP.0 - FAR_END.0);
    for part in [&[TIP, NEAR_SHOP, (lifts.x, NEAR_SHOP.1), (lifts.x, edge(lifts.x))][..], &[(lifts.x, edge(lifts.x)), (lifts.x, lifts.z), (MURAL_AT, lifts.z), FAR_END]] {
        boards.add_polygon(&part.iter().map(|&(x, z)| Vec3::new(x, 0.003, z)).collect::<Vec<_>>(), Vec3::Y, PLANKS);
    }
    s.draw(Vec3::new(54.0, 0.0, -6.0), &boards);
    // and let into the tiles inside the pavilion's doors a square of mosaic in a steel frame, set cornerwise (photograph 18 has one corner
    // of it, so its size and pattern are guesses)
    let mut mosaic = MeshData::default();
    let middle = Vec3::new(66.9, 0.0, -12.0);
    let mut square = |out: Vec3, half: f32, y: f32, material: Material| {
        let corners = [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z].map(|way| middle + out + way * half + Vec3::Y * y);
        letters::face(&mut mosaic, corners, Vec3::Y, material);
    };
    square(Vec3::ZERO, 1.75, 0.004, STEEL);
    square(Vec3::ZERO, 1.68, 0.005, TILE);
    const ALONG: usize = 14;
    let step = 1.6 / ALONG as f32;
    for i in 0..ALONG {
        for j in 0..ALONG {
            // two dark rows round the edge, then every third all the way in
            let edge = i.min(j).min(ALONG - 1 - i).min(ALONG - 1 - j);
            if (i + j) % 2 == 0 && (edge < 2 || edge % 3 == 0) {
                let (a, b) = (i as f32 + 0.5 - 0.5 * ALONG as f32, j as f32 + 0.5 - 0.5 * ALONG as f32);
                square(Vec3::new(a - b, 0.0, a + b) * step, step * 0.96, 0.006, CHECK);
            }
        }
    }
    s.draw(middle, &mosaic);
}

/// A band of chequer set cornerwise along the foot of a wall or an edge, `rows` of its dark squares wide.
pub fn chequer(mesh: &mut MeshData, f: Frame, u: [f32; 2], w: f32, rows: usize) {
    const HALF: f32 = 0.2;
    let count = ((u[1] - u[0]) / (2.0 * HALF)) as usize;
    for row in 0..rows {
        for k in 0..count {
            let (u, w) = (u[0] + HALF * (2.0 * k as f32 + 1.0), w + HALF * (2.0 * row as f32 + 1.0));
            letters::face(mesh, [f.at(u - HALF, 0.004, w), f.at(u, 0.004, w - HALF), f.at(u + HALF, 0.004, w), f.at(u, 0.004, w + HALF)], Vec3::Y, CHECK);
        }
    }
}

/// The plain walls: what's on them is in `shops`.
fn walls(ctx: &mut Context, s: &mut Scene, posters: &Posters) {
    const TALL: [f32; 2] = [0.0, CAFE_CEILING + 0.1];
    let hall = (52.0, 0.0);
    let mut wall = |s: &mut Scene, from: (f32, f32), a: (f32, f32), b: (f32, f32)| s.block(ctx, seen_from(from, a, b), [0.0, Frame::length(a, b)], TALL, [-0.3, 0.0], WALL, true);
    // behind the fronts north of the passage, and from the last of them round to the pavilion
    wall(s, hall, (49.0, -27.7), (57.8, -27.7));
    wall(s, hall, (65.4, -26.2), LOBBY_DOORS[0]);
    let lobby = (69.5, -15.5);
    wall(s, lobby, PAVILION[0], LOBBY_DOORS[0]);
    wall(s, lobby, LOBBY_DOORS[1], PAVILION[1]);
    // down both sides of the way to the Town Hall, whose doors are across the end of it
    let way = (56.0, 14.0);
    wall(s, way, SHOPS[1], TO_TOWN_HALL[0]);
    wall(s, way, TO_TOWN_HALL[0], TO_TOWN_HALL[1]);
    wall(s, way, TO_TOWN_HALL[1], TO_TOWN_HALL[2]);
    wall(s, (45.0, 10.0), TO_TOWN_HALL[2], LIBRARY[0]);
    let f = seen_from(way, TO_TOWN_HALL[0], TO_TOWN_HALL[1]);
    let long = Frame::length(TO_TOWN_HALL[0], TO_TOWN_HALL[1]);
    let mut mesh = MeshData::default();
    let doors = 0.5 * long;
    s.block(ctx, f, [doors - 1.1, doors + 1.1], [0.0, 2.2], [0.0, 0.05], plain(shops::OAK), true);
    for u in [doors - 0.7, doors + 0.4] {
        s.quad([f.at(u, 0.9, 0.052), f.at(u + 0.3, 0.9, 0.052), f.at(u + 0.3, 1.9, 0.052), f.at(u, 1.9, 0.052)], f.out, INDOORS);
    }
    let name = "TOWN HALL . LIBRARY";
    s.block(ctx, f, [0.4, long - 0.4], [2.6, 3.3], [0.0, 0.08], plain(NAVY_METAL), true);
    let wide = letters::width(name, 0.26);
    let right = Vec3::Y.cross(f.out);
    letters::letters(&mut mesh, name, Line { depth: 0.02, weight: 0.17, ..Line::facing(f.at(doors, 2.82, 0.08) - right * 0.5 * wide, right, 0.26) }, letters::WHITE_LIT);
    s.draw(f.at(doors, 2.0, 0.0), &mesh);
    exit(ctx, s);
    lobby_doors(ctx, s, posters);
}

/// The south end: glazed doors out towards Bell Street, and the brick wall outside of what the mall's shops back on to.
fn exit(ctx: &mut Context, s: &mut Scene) {
    let (a, b) = ((FRONT, 37.6), (48.6, 43.4));
    let f = Frame::between(a, b, (42.0, 0.0));
    let long = Frame::length(a, b);
    let doors = [0.5 * long - 1.8, 0.5 * long + 1.8];
    for u in [[0.0, doors[0]], [doors[1], long]] {
        s.block(ctx, f, u, [-3.0, 0.4], [-0.3, 0.0], PANELS, true);
        s.glaze(ctx, f, u, [0.4, CEILING_AT - 0.2], -0.15, 2, true);
    }
    s.glaze(ctx, f, doors, [2.4, CEILING_AT - 0.2], -0.15, 2, true);
    for u in [[doors[0], doors[0] + 0.9], [doors[1] - 0.9, doors[1]]] {
        s.glaze(ctx, f, u, [0.02, 2.4], -0.15, 1, true);
    }
    s.block(ctx, f, doors, [-3.0, 0.0], [-0.3, 0.0], PANELS, true);
    s.block(ctx, f, [0.0, long], [CEILING_AT - 0.2, 6.2], [-0.3, 0.0], PANELS, true);
    for pair in [(48.6, 43.4), (51.1, 44.3), (66.6, 52.0), (67.9, 49.4), (70.9, 45.6)].windows(2) {
        s.block(ctx, Frame::between(pair[0], pair[1], (60.0, 40.0)), [0.0, Frame::length(pair[0], pair[1])], [-4.0, 6.2], [-0.4, 0.0], super::looks::BRICK_WALL, true);
    }
}

/// Between the passage and the pavilion: dark metal and glass with the doors in the middle, and over them on the mall's side the
/// Centre's name lit up on black (photograph 6).
fn lobby_doors(ctx: &mut Context, s: &mut Scene, posters: &Posters) {
    let [a, b] = LOBBY_DOORS;
    let f = seen_from((60.0, 4.0), a, b);
    let long = Frame::length(a, b);
    let middle = 0.5 * long;
    const HEAD: f32 = 2.6;
    const BOARD: Skin = Skin { outer: Material::new(Vec3::new(0.004, 0.006, 0.011), 0.4, 0.0, Surface::Plain), inner: PANEL, edge: PANEL };
    s.block(ctx, f, [0.0, long], [HEAD, CEILING_AT], [-0.16, 0.0], PANELS, true);
    s.block(ctx, f, [0.0, long], [CEILING_AT, CAFE_CEILING + 0.1], [-0.16, 0.0], WALL, true);
    s.block(ctx, f, [middle - 3.5, middle + 3.5], [HEAD + 0.05, HEAD + 1.15], [0.0, 0.12], BOARD, true);
    for u in [[0.0, 0.5], [middle - 3.7, middle - 3.5], [middle + 3.5, middle + 3.7], [long - 0.5, long]] {
        s.block(ctx, f, u, [0.0, HEAD], [-0.16, 0.02], plain(COLUMN), true);
    }
    for u in [[0.5, middle - 3.7], [middle - 3.5, middle - 1.5], [middle + 1.5, middle + 3.5], [middle + 3.7, long - 0.5]] {
        s.glaze(ctx, f, u, [0.02, HEAD], -0.08, 1, true);
    }
    let right = Vec3::Y.cross(f.out);
    let mut mesh = MeshData::default();
    posters.hang(&mut mesh, Poster::ThankYou, f.at(middle, HEAD + 0.6, 0.122), f.out, Vec2::new(6.96, 1.06), 0.35);
    letters::crown(&mut mesh, "CROWN CENTRE", f.at(middle, HEAD + 0.36, 0.123), right, 0.46, 0.36, letters::WHITE_LIT);
    letters::crown(&mut mesh, ".THE.", f.at(middle, HEAD + 0.92, 0.123), right, 0.16, 0.18, letters::WHITE_LIT);
    letters::strip(&mut mesh, (f.at(middle - 3.4, HEAD + 0.1, 0.123), f.at(middle + 3.4, HEAD + 0.1, 0.123)), 0.012, Vec3::Y, f.out, 0.002, letters::WHITE_LIT);
    s.draw(f.at(middle, HEAD, 0.0), &mesh);
}

/// Metal trays, and north of a curve smooth plaster a little lower with a line of lamps along inside its edge (photograph 18); the
/// rooflights, each in a deep white ring; lamps everywhere else; and the rooms all that lights.
fn ceiling(ctx: &mut Context, s: &mut Scene) {
    let trays = plain(TRAYS);
    let slab = |s: &mut Scene, ctx: &mut Context, outline: &[(f32, f32)]| s.slab(ctx, outline, CEILING_AT + 0.04, 0.04, trays, stuff::TILES);
    slab(s, ctx, &[(FRONT, -27.7), (57.8, -27.7), (62.0, -23.0), (65.4, -26.2), LOBBY_DOORS[0], NEAR_SHOP, (LIFTS[0].x, NEAR_SHOP.1), (FRONT, NEAR_SHOP.1)]);
    slab(s, ctx, &[(FRONT, NEAR_SHOP.1), (LIFTS[0].x, NEAR_SHOP.1), (LIFTS[0].x, FAR_END.1), (FRONT, FAR_END.1)]);
    slab(s, ctx, &[NEAR_SHOP, LOBBY_DOORS[0], LOBBY_DOORS[1], SHOPS[1], TO_TOWN_HALL[0], TO_TOWN_HALL[1], TO_TOWN_HALL[2], LIBRARY[0], LIBRARY[1], (FRONT, 37.6), (FRONT, FAR_END.1), (LIFTS[0].x, FAR_END.1), TIP]);
    // the cafe's, higher, and the pavilion's
    s.slab(ctx, &[TIP, NEAR_SHOP, (LIFTS[1].x, NEAR_SHOP.1), (LIFTS[1].x, LIFTS[1].z), (MURAL_AT, LIFTS[1].z), FAR_END], CAFE_CEILING + 0.04, 0.04, WALL, stuff::TILES);
    s.slab(ctx, &[PAVILION[0], PAVILION[1], LOBBY_DOORS[1], LOBBY_DOORS[0]], 5.24, 0.04, WALL, stuff::TILES);

    const ROUND: (f32, f32) = (66.0, -31.0);
    const REACH: f32 = 14.4;
    let on = |turn: f32, r: f32| (ROUND.0 + r * turn.cos(), ROUND.1 + r * turn.sin());
    let turns = |k: usize| (167.0 - 81.0 * k as f32 / 16.0_f32).to_radians();
    let mut plaster: Vec<(f32, f32)> = (0..=16).map(|k| on(turns(k), REACH)).collect();
    plaster.extend([(64.9, -18.5), (65.4, -26.2), (62.0, -23.0), (57.8, -27.7)]);
    s.slab(ctx, &plaster, CEILING_AT, 0.12, WALL, stuff::TILES);

    let mut mesh = MeshData::default();
    let lamp = |mesh: &mut MeshData, at: Vec3| {
        disc(mesh, at + Vec3::Y * 0.004, 0.17, Vec3::NEG_Y, 14, STEEL);
        disc(mesh, at, 0.14, Vec3::NEG_Y, 14, DOWNLIGHT);
    };
    for k in 0..9 {
        let (x, z) = on(turns(k * 2) - 0.03, REACH - 1.3);
        if k < 8 {
            lamp(&mut mesh, Vec3::new(x, CEILING_AT - 0.13, z));
        }
    }
    let domes = [(62.4, -4.4, CEILING_AT), (53.6, -23.4, CEILING_AT), (53.8, -7.4, CAFE_CEILING), (46.0, 14.5, CEILING_AT), (45.6, 31.0, CEILING_AT)];
    for (x, z, top) in domes {
        // the ring round it stands down from the ceiling, and what's inside it goes up to the daylight
        for (k, turn) in (0..24).map(|k| (k, k as f32 * TAU / 24.0)) {
            let next = (k + 1) as f32 * TAU / 24.0;
            let at = |turn: f32, r: f32, up: f32| Vec3::new(x + r * turn.cos(), top + up, z + r * turn.sin());
            letters::face(&mut mesh, [at(turn, 1.02, -0.05), at(next, 1.02, -0.05), at(next, 1.22, -0.05), at(turn, 1.22, -0.05)], Vec3::NEG_Y, WHITE);
            letters::face(&mut mesh, [at(turn, 1.22, -0.05), at(next, 1.22, -0.05), at(next, 1.22, 0.01), at(turn, 1.22, 0.01)], Vec3::new(turn.cos(), 0.0, turn.sin()), WHITE);
        }
        disc(&mut mesh, Vec3::new(x, top - 0.045, z), 1.02, Vec3::NEG_Y, 28, DAYLIGHT);
    }
    // rows of lamps down the passages, clear of the plaster, the rooflights and the cafe
    let cafe = [TIP, NEAR_SHOP, (LIFTS[0].x, NEAR_SHOP.1), (LIFTS[0].x, FAR_END.1), FAR_END];
    let passage = [(FRONT, -27.7), (65.4, -27.7), LOBBY_DOORS[0], LOBBY_DOORS[1], SHOPS[1], TO_TOWN_HALL[0], TO_TOWN_HALL[1], TO_TOWN_HALL[2], LIBRARY[0], LIBRARY[1], (FRONT, 37.6)];
    let (along, across) = (Vec2::new(-0.657, 0.754), Vec2::new(0.754, 0.657));
    for i in -3..22 {
        for j in -8..9 {
            let at = Vec2::new(66.6, -13.6) + along * 2.7 * i as f32 + across * 2.45 * j as f32;
            let (p, up) = ((at.x, at.y), if inside(&cafe, (at.x, at.y)) { CAFE_CEILING } else { CEILING_AT });
            let clear = domes.iter().all(|d| (at - Vec2::new(d.0, d.1)).length() > 1.6) && (at - Vec2::from(ROUND)).length() > REACH + 0.4;
            let round = [(-0.35, -0.35), (0.35, -0.35), (0.35, 0.35), (-0.35, 0.35)];
            if clear && round.iter().all(|r| inside(&passage, (p.0 + r.0, p.1 + r.1)) && inside(&cafe, (p.0 + r.0, p.1 + r.1)) == inside(&cafe, p)) && at.y < 40.0 {
                lamp(&mut mesh, Vec3::new(at.x, up - 0.012, at.y));
            }
        }
    }
    // the joints between the trays, every other one
    for (step, side) in [(along, across), (across, along)] {
        for i in -16..34 {
            for j in -20..36 {
                let from = Vec2::new(66.6, -13.6) + side * 1.2 * i as f32 + step * 1.2 * j as f32;
                let to = from + step * 1.2;
                let covered = |p: Vec2| inside(&passage, (p.x, p.y)) && !inside(&cafe, (p.x, p.y)) && (p - Vec2::from(ROUND)).length() > REACH;
                if covered(from) && covered(to) {
                    let at = |p: Vec2, off: f32| Vec3::new(p.x + side.x * off, CEILING_AT - 0.003, p.y + side.y * off);
                    letters::face(&mut mesh, [at(from, -0.006), at(to, -0.006), at(to, 0.006), at(from, 0.006)], Vec3::NEG_Y, JOINT);
                }
            }
        }
    }
    s.draw(Vec3::new(55.0, 0.0, 5.0), &mesh);
    for (x0, z0, x1, z1) in LIT {
        ctx.rooms.push(Room { low: Vec3::new(x0, 0.0, z0), high: Vec3::new(x1, CAFE_CEILING + 0.1, z1), color: Vec3::new(1.0, 0.975, 0.92), light: 1.0, hung: CEILING_AT - 0.03, lamps: [0.0, 14.0] });
    }
}

/// The cafe's open sides, as frames that look out from it, and how long each is.
pub fn open_sides() -> [(Frame, f32); 3] {
    let middle = (52.0, -8.0);
    [(FAR_END, TIP), (TIP, NEAR_SHOP), (NEAR_SHOP, (LIFTS[1].x, NEAR_SHOP.1))].map(|(a, b)| (Frame::between(a, b, middle), Frame::length(a, b)))
}

/// Where the big grey columns stand along each of them.
const ALONG: [&[f32]; 3] = [&[5.6, 11.0, 16.4, 21.8, 27.2], &[5.75, 11.2], &[4.2]];

/// The columns round the cafe, each with a rail about its foot; between them white shutters rolled most of the way up, with the wall
/// over them that takes the cafe's ceiling higher; and the chequer on the floor along under it all.
fn edges(ctx: &mut Context, s: &mut Scene) {
    const DOWN_TO: f32 = 3.0;
    const HALF: f32 = 0.31;
    let mut mesh = MeshData::default();
    for ((f, long), columns) in open_sides().into_iter().zip(ALONG) {
        s.block(ctx, f, [0.0, long], [CEILING_AT, CAFE_CEILING + 0.1], [-0.3, 0.0], WALL, true);
        let mut from = 0.0;
        for &at in columns {
            let u = at.min(long - 0.02);
            s.block(ctx, f, [from, u - HALF], [DOWN_TO, CEILING_AT], [-0.22, -0.1], plain(SHUTTER), true);
            s.block(ctx, f, [from, u - HALF], [DOWN_TO - 0.05, DOWN_TO], [-0.24, -0.08], plain(WHITE), false);
            // three rows of slots in the middle of each length of it, with the light on the other side showing through
            let count = ((u - from - 1.6) / 0.34).max(0.0) as usize;
            for k in 0..count {
                for row in 0..3 {
                    let (u, v) = (from + 0.7 + 0.34 * k as f32 + 0.17 * (row % 2) as f32, DOWN_TO + 0.3 + 0.09 * row as f32);
                    if (k * 7 + row * 5) % 9 < 7 {
                        letters::face(&mut mesh, [f.at(u, v, -0.097), f.at(u + 0.24, v, -0.097), f.at(u + 0.24, v + 0.022, -0.097), f.at(u, v + 0.022, -0.097)], f.out, SLOT);
                    }
                }
            }
            s.block(ctx, f, [u - HALF, u + HALF], [0.0, CEILING_AT], [-2.0 * HALF, 0.0], plain(COLUMN), true);
            foot_rail(&mut mesh, f, u, HALF);
            from = u + HALF;
        }
        if long - from > 0.5 {
            s.block(ctx, f, [from, long], [DOWN_TO, CEILING_AT], [-0.22, -0.1], plain(SHUTTER), true);
        }
        chequer(&mut mesh, f, [0.0, long], 0.15, 3);
    }
    s.draw(Vec3::new(55.0, 1.0, -8.0), &mesh);
}

/// A tube bent round the foot of a column on short posts, to keep trolleys off it.
fn foot_rail(mesh: &mut MeshData, f: Frame, u: f32, half: f32) {
    let out = half + 0.1;
    let at = |a: f32, b: f32, y: f32| f.at(u + a * out, y, -half + b * out);
    let round = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    for k in 0..4 {
        let (p, q) = (round[k], round[(k + 1) % 4]);
        mesh.append(&glengine::tube(at(p.0, p.1, 0.2), at(q.0, q.1, 0.2), 0.022, 0.022, 7, STEEL));
        mesh.append(&glengine::tube(at(p.0 * 0.92, p.1 * 0.92, 0.0), at(p.0 * 0.92, p.1 * 0.92, 0.2), 0.016, 0.016, 6, STEEL));
    }
}

/// The figures cut out of plate that hang among the books, about half a metre high: a man with a ball, a woman dancing, a
/// trowel, a little aeroplane. Ours, of the kind that can be made out in the photographs.
#[rustfmt::skip]
const FIGURES: [&[(f32, f32)]; 4] = [
    &[(-0.05, -0.25), (-0.06, -0.02), (-0.09, 0.1), (-0.17, 0.12), (-0.19, 0.16), (-0.08, 0.16), (-0.05, 0.18), (-0.06, 0.25), (-0.09, 0.26), (0.0, 0.3), (0.05, 0.26), (0.04, 0.18), (0.1, 0.14), (0.1, -0.02), (0.07, -0.14), (0.1, -0.25), (0.02, -0.25), (0.02, -0.1)],
    &[(-0.12, -0.25), (-0.1, -0.12), (-0.04, 0.02), (-0.06, 0.12), (-0.15, 0.2), (-0.14, 0.23), (-0.03, 0.16), (-0.03, 0.24), (0.02, 0.29), (0.06, 0.24), (0.04, 0.16), (0.12, 0.08), (0.15, 0.1), (0.14, 0.05), (0.05, 0.08), (0.05, 0.02), (0.14, -0.16), (0.16, -0.25)],
    &[(-0.02, 0.3), (0.02, 0.3), (0.025, 0.1), (0.09, 0.06), (0.03, -0.25), (-0.03, -0.25), (-0.09, 0.06), (-0.025, 0.1)],
    &[(-0.03, 0.26), (0.03, 0.26), (0.03, 0.08), (0.28, 0.02), (0.28, -0.03), (0.03, -0.02), (0.02, -0.18), (0.09, -0.22), (0.09, -0.25), (-0.09, -0.25), (-0.09, -0.22), (-0.02, -0.18), (-0.03, -0.02), (-0.28, -0.03), (-0.28, 0.02), (-0.03, 0.08)],
];

/// The sculpture: open books and single leaves of steel and brass with their pages curling, two hundred or so of them on rods, and
/// figures here and there. They're thickest towards the pavilion and thin out past the cafe.
fn books(ctx: &mut Context, s: &mut Scene) {
    let mut rng = Rng::new(0xB00C5);
    let passage = [(48.0, -26.6), (57.4, -26.4), (62.0, -22.2), (64.4, -24.6), LOBBY_DOORS[0], (70.4, -9.6), (56.0, 7.4), (50.0, 13.6), (47.4, 16.0), (46.4, 9.6), TIP, NEAR_SHOP, (48.0, -20.4)];
    let mut hung: Vec<Vec3> = Vec::new();
    while hung.len() < 215 {
        let near = rng.f32() < 0.55;
        let at = Vec3::new(if near { rng.range(57.0, 71.0) } else { rng.range(46.0, 71.0) }, 2.5 + 1.1 * rng.f32().powf(0.8), if near { rng.range(-25.0, -2.0) } else { rng.range(-26.0, 16.0) });
        if !inside(&passage, (at.x, at.z)) || hung.iter().any(|other| other.distance_squared(at) < 0.45) {
            continue;
        }
        hung.push(at);
        let mut mesh = MeshData::default();
        let yaw = rng.range(0.0, TAU);
        let (along, across) = (Vec3::new(yaw.cos(), 0.0, yaw.sin()), Vec3::new(-yaw.sin(), 0.0, yaw.cos()));
        slab(&mut mesh, Vec3::new(at.x - 0.004, at.y, at.z - 0.004), Vec3::new(at.x + 0.004, CEILING_AT, at.z + 0.004), PAGES[1]);
        if hung.len().is_multiple_of(9) {
            let figure = FIGURES[hung.len() / 9 % FIGURES.len()];
            let flat: Vec<(f32, f32)> = figure.to_vec();
            let stuff = if hung.len().is_multiple_of(2) { BLACK } else { PAGES[0] };
            for corners in super::scene::triangulate(&flat) {
                let points = corners.map(|k| at + along * flat[k].0 + Vec3::Y * (flat[k].1 - 0.28));
                let normal = (points[1] - points[0]).cross(points[2] - points[0]).normalize_or(across);
                mesh.add_polygon(&points, normal, stuff);
                mesh.add_polygon(&[points[2], points[1], points[0]], -normal, stuff);
            }
        } else {
            let material = PAGES[(rng.f32() * PAGES.len() as f32) as usize % PAGES.len()];
            let (long, page) = (rng.range(0.27, 0.38), rng.range(0.2, 0.28));
            let (lift, curl, tip) = (rng.range(0.1, 0.75), rng.range(0.35, 1.3), rng.range(-0.45, 0.45));
            let leaves: &[f32] = if rng.f32() < 0.2 { &[1.0] } else { &[-1.0, 1.0] };
            for &side in leaves {
                // out from the spine and over, each quarter of the page leaning further than the one before
                let mut edge = at;
                for k in 0..5 {
                    let lean = lift - curl * k as f32 / 4.0;
                    let next = edge + (across * side * lean.cos() + Vec3::Y * lean.sin() + along * tip * 0.35).normalize() * page * 0.2;
                    let half = along * 0.5 * long + Vec3::Y * tip * 0.08;
                    let corners = [edge - half, edge + half, next + half, next - half];
                    let normal = (corners[1] - corners[0]).cross(corners[3] - corners[0]).normalize_or(Vec3::Y);
                    mesh.add_polygon(&corners, normal, material);
                    mesh.add_polygon(&[corners[3], corners[2], corners[1], corners[0]], -normal, material);
                    edge = next;
                }
            }
        }
        let body = Body::new_static(Shape::cuboid(Vec3::new(0.2, 0.08, 0.2))).with_position(at + Vec3::Y * 0.04);
        s.solid_as(ctx, body, &mesh, stuff::BOOK);
    }
}

/// The shop's front on the mall: timber slats with the two sliding doors, "HELLO" and the sign.
fn timber_front(ctx: &mut Context, s: &mut Scene) -> Mall {
    let f = Frame::east(FRONT, 0.0);
    let (north, south) = (-27.68, -15.6);
    let gaps: Vec<[f32; 2]> = DOOR_ZS.iter().map(|z| [z - 0.5 * DOOR_WIDTH - 0.08, z + 0.5 * DOOR_WIDTH + 0.08]).collect();
    // a dark backing to show between the slats, with the doorways cut out of it
    let mut at = north;
    for gap in &gaps {
        s.block(ctx, f, [at, gap[0]], [0.0, CEILING_AT], [0.0, 0.05], plain(BEHIND_SLATS), false);
        s.block(ctx, f, [gap[0], gap[1]], [DOOR_HEIGHT + 0.15, CEILING_AT], [0.0, 0.05], plain(BEHIND_SLATS), false);
        at = gap[1];
    }
    s.block(ctx, f, [at, south], [0.0, CEILING_AT], [0.0, 0.05], plain(BEHIND_SLATS), false);
    // slats laid level, broken by the doors and by the screen beside the way in (the survey's photographs of the entrance)
    let screen = [WAY_IN.z - 0.5 * DOOR_WIDTH - 1.45, WAY_IN.z - 0.5 * DOOR_WIDTH - 0.3];
    let slat = plain(SLAT);
    let mut y = 0.02;
    while y < CEILING_AT - 0.05 {
        let mut at = north;
        let mut broken: Vec<[f32; 2]> = gaps.iter().copied().filter(|_| y < DOOR_HEIGHT + 0.15).chain((y < 2.42).then_some(screen)).collect();
        broken.sort_by(|a, b| a[0].total_cmp(&b[0]));
        for gap in broken.into_iter().chain([[south, south]]) {
            s.block(ctx, f, [at, gap[0]], [y, y + 0.062], [0.05, 0.09], slat, false);
            at = gap[1];
        }
        y += 0.094;
    }
    // the screen: a tall navy panel with a lit poster in it
    s.cuboid(ctx, Vec3::new(FRONT, 0.0, screen[0]), Vec3::new(FRONT + 0.16, 2.42, screen[1]), plain(NAVY_METAL), true);
    // aluminium door frames, with the header over each
    for gap in &gaps {
        s.block(ctx, f, [gap[0] - 0.02, gap[0] + 0.1], [0.0, DOOR_HEIGHT + 0.15], [0.0, 0.14], plain(STEEL), false);
        s.block(ctx, f, [gap[1] - 0.1, gap[1] + 0.02], [0.0, DOOR_HEIGHT + 0.15], [0.0, 0.14], plain(STEEL), false);
        s.block(ctx, f, [gap[0], gap[1]], [DOOR_HEIGHT, DOOR_HEIGHT + 0.15], [0.0, 0.14], plain(STEEL), false);
    }
    // seen from the mall the shop's front is to the west, so what's written on it runs from south to north
    let right = Vec3::NEG_Z;
    let mut mesh = MeshData::default();
    hello(&mut mesh, Vec3::new(FRONT + 0.09, 1.95, WAY_IN.z + 0.5 * DOOR_WIDTH + 0.45), right);
    const SIGN: f32 = 0.4;
    letters::tesco_extra(&mut mesh, Vec3::new(FRONT + 0.09, 3.02, WAY_IN.z + 0.5 * letters::EXTRA_WIDE * SIGN), right, SIGN, 2.0);
    s.draw(Vec3::new(FRONT, 3.0, WAY_IN.z), &mesh);
    sliding_doors(ctx)
}

/// "HELLO" in heavy black capitals, ending at `end`.
pub fn hello(mesh: &mut MeshData, end: Vec3, right: Vec3) {
    const TALL: f32 = 0.38;
    let at = end - right * letters::width("HELLO", TALL);
    letters::letters(mesh, "HELLO", Line { depth: 0.03, weight: 0.2, ..Line::facing(at, right, TALL) }, BLACK);
}

/// The doors themselves: two leaves each, a frame of aluminium and a pane of glass, on tracks in front of the slats.
fn sliding_doors(ctx: &mut Context) -> Mall {
    let mut leaves = Vec::new();
    let half = 0.5 * 0.5 * DOOR_WIDTH;
    // they slide open on the shop's side of the wall, so nothing stands over what's written beside them
    let (tall, x) = (DOOR_HEIGHT, EAST - 0.09);
    // the frame's drawn about the leaf's middle
    let mut frame = MeshData::default();
    for (low, high) in [
        (Vec3::new(-0.03, -0.5 * tall, -half), Vec3::new(0.03, -0.5 * tall + 0.1, half)),
        (Vec3::new(-0.03, 0.5 * tall - 0.1, -half), Vec3::new(0.03, 0.5 * tall, half)),
        (Vec3::new(-0.03, -0.5 * tall, -half), Vec3::new(0.03, 0.5 * tall, -half + 0.07)),
        (Vec3::new(-0.03, -0.5 * tall, half - 0.07), Vec3::new(0.03, 0.5 * tall, half)),
    ] {
        slab(&mut frame, low, high, STEEL);
    }
    for (door, z) in DOOR_ZS.iter().enumerate() {
        for side in [-1.0f32, 1.0] {
            let at = Vec3::new(x, 0.5 * tall, z + side * half);
            let pane = Body::new_kinematic(Shape::cuboid(Vec3::new(0.008, 0.5 * tall - 0.05, half - 0.035))).with_position(at).with_density(2500.0);
            let glass = ctx.spawn_destructible(pane, Material::GLASS, Destructible::tempered_glass());
            let Some(body) = ctx.objects.get(glass).and_then(|o| o.body) else { continue };
            leaves.push(Leaf { frame: ctx.spawn_mesh(&frame, Mat4::from_translation(at)), body, door, shut: at.z, open: at.z + side * 2.0 * half });
        }
    }
    Mall { leaves }
}

/// So many trolleys in a row from `at`, `way` being the way their fronts point: the real trolley, each pushed 0.2 m into the one before.
pub fn trolleys(ctx: &mut Context, at: Vec3, way: Vec3, count: usize) {
    // by itself each is as long as it stands out of the next: the rest of it's inside that
    let mut kit = Kit { mesh: crate::shop::trolley::mesh(0), parts: Vec::new() };
    let (low, high, stuff) = (Vec3::new(-0.27, 0.0, -0.1), Vec3::new(0.27, 1.0, 0.1), stuff::TROLLEY);
    kit.part(low, high, stuff.breaks, stuff.gives, stuff.substance, stuff.density);
    let kit = Arc::new(kit);
    for n in 0..count {
        ctx.spawn_kit(0x7201_1E70, &kit, at + way * 0.2 * n as f32, Quat::from_rotation_y(way.x.atan2(way.z)), &[[low, high]]);
    }
}

/// The well the travelators and the stair go down by: glass rails along it, the stair, and over its far end a cream box with a steam
/// engine on top, like the one photograph 18 has there. The travelators are in `inside`, with the shop's own.
fn well(ctx: &mut Context, s: &mut Scene, posters: &Posters) {
    const PAINT: Material = m(0.72, 0.68, 0.54, 0.6, 0.0, Surface::Plain);
    const BAND: Material = m(0.02, 0.11, 0.23, 0.5, 0.0, Surface::Plain);
    let (x0, z0, x1, z1) = WELL;
    let f = Frame::east(0.0, 0.0);
    const BOXED: f32 = 5.4;
    let mut mesh = MeshData::default();
    for x in [x0 - 0.05, x1] {
        let mut z = z0;
        while z + 0.1 < BOXED {
            let to = (z + 1.6).min(BOXED);
            s.pane(ctx, f, [z + 0.03, to - 0.03], [0.1, 1.02], x + 0.025, Destructible::tempered_glass());
            boxed(s, ctx, Vec3::new(x, 0.0, z - 0.025), Vec3::new(x + 0.05, 1.08, z + 0.025), STEEL, false);
            z = to;
        }
        mesh.append(&glengine::tube(Vec3::new(x + 0.025, 1.1, z0), Vec3::new(x + 0.025, 1.1, BOXED), 0.028, 0.028, 9, STEEL));
        s.collider(ctx, f, [z0, BOXED], [0.0, 1.1], [x, x + 0.05], stuff::POST);
    }
    // the box, with a grey rail round it at a trolley's height
    s.cuboid(ctx, Vec3::new(x0 - 0.1, 0.0, BOXED), Vec3::new(x1 + 0.15, 2.3, z1 + 0.3), plain(PAINT), true);
    s.cuboid(ctx, Vec3::new(x0 - 0.13, 2.3, BOXED - 0.03), Vec3::new(x1 + 0.18, 2.42, z1 + 0.33), plain(BAND), true);
    for y in [0.16, 0.62] {
        let round = [(x1 + 0.22, BOXED), (x1 + 0.22, z1 + 0.37), (x0 - 0.17, z1 + 0.37)].map(|(x, z)| Vec3::new(x, y, z));
        for pair in round.windows(2) {
            mesh.append(&glengine::tube(pair[0], pair[1], 0.03, 0.03, 8, STEEL));
        }
    }
    let drum = Vec3::new(x1 - 1.6, 2.42, 7.5);
    mesh.append(&glengine::tube(drum, drum.with_y(CEILING_AT), 1.25, 1.25, 22, PAINT));
    s.draw(Vec3::new(x1, 1.0, 0.0), &mesh);
    s.collider(ctx, f, [6.5, 8.5], [2.42, CEILING_AT], [drum.x - 0.9, drum.x + 0.9], stuff::BOARD);
    engine(ctx, s, Vec3::new(x1 - 0.42, 2.42, 6.6));

    // twenty-four steps of 180 mm down to the first floor of cars, half the survey's forty-eight
    const STEPS: usize = 24;
    let (rise, going) = (-CAR_PARK[0] / STEPS as f32, 0.32);
    let mut stair = MeshData::default();
    let [left, right] = STAIR;
    let edge = m(0.1, 0.1, 0.105, 0.8, 0.0, Surface::Plain);
    let tread = m(0.22, 0.225, 0.23, 0.6, 0.0, Surface::Plain);
    for k in 0..STEPS {
        let (z, y) = (BELT_HEAD + going * k as f32, -rise * k as f32);
        slab(&mut stair, Vec3::new(left, y - rise, z), Vec3::new(right, y - rise + 0.04, z + going + 0.02), tread);
        slab(&mut stair, Vec3::new(left, y - rise + 0.04, z + going - 0.04), Vec3::new(right, y - rise + 0.044, z + going + 0.02), edge);
        slab(&mut stair, Vec3::new(left, y - rise, z), Vec3::new(right, y, z + 0.02), tread);
    }
    let foot = BELT_HEAD + going * STEPS as f32;
    for x in [left - 0.02, right + 0.02] {
        stair.append(&glengine::tube(Vec3::new(x, 0.95, BELT_HEAD), Vec3::new(x, CAR_PARK[0] + 0.95, foot), 0.024, 0.024, 8, STEEL));
        for k in 0..6 {
            let share = k as f32 / 5.0;
            let at = Vec3::new(x, CAR_PARK[0] * share, BELT_HEAD + (foot - BELT_HEAD) * share);
            stair.append(&glengine::tube(at - Vec3::Y * 0.1, at + Vec3::Y * 0.95, 0.016, 0.016, 6, STEEL));
        }
    }
    let points: Vec<Vec3> = [(BELT_HEAD, 0.0), (foot, CAR_PARK[0]), (BELT_HEAD, -0.3), (foot, CAR_PARK[0] - 0.3)].into_iter().flat_map(|(z, y)| [Vec3::new(left, y, z), Vec3::new(right, y, z)]).collect();
    s.blocker(ctx, &points, stuff::TRUSS);
    s.draw(Vec3::new(left, -1.0, BELT_HEAD), &stair);
    // on the wall beside them, a rail and more of the shop's pictures of food
    let mut wall = MeshData::default();
    for y in [0.26, 0.92] {
        wall.append(&glengine::tube(Vec3::new(FRONT + 0.09, y, z0 - 1.0), Vec3::new(FRONT + 0.09, y, z1 + 5.0), 0.028, 0.028, 8, STEEL));
    }
    for (z, wide, poster) in [(-8.0, 4.4, Poster::Vine), (-1.5, 4.4, Poster::Loaves), (5.0, 4.4, Poster::Pears)] {
        posters.hang(&mut wall, poster, Vec3::new(FRONT + 0.02, 2.2, z), Vec3::X, Vec2::new(wide, 2.0), 0.0);
    }
    s.draw(Vec3::new(FRONT, 1.0, 0.0), &wall);
    // what's hung over the top of them all
    let at = Vec3::new(0.5 * (x0 + x1), 3.1, z0 - 0.3);
    let mut sign = MeshData::default();
    posters.hang(&mut sign, Poster::ToTheCars, at + Vec3::NEG_Z * 0.021, Vec3::NEG_Z, Vec2::new(2.4, 0.5), 0.2);
    s.dressed(ctx, Frame::south(at.x - 1.2, at.z), [0.0, 2.4], [2.85, 3.35], [-0.02, 0.02], plain(NAVY_METAL), Some(stuff::SIGN), &sign);
}

/// A colliery engine as they were in the 1820s, two metres of it: a boiler with a tall chimney, beams over it, and four spoked wheels.
fn engine(ctx: &mut Context, s: &mut Scene, at: Vec3) {
    const GREEN: Material = m(0.015, 0.085, 0.1, 0.4, 0.1, Surface::Plain);
    let mut mesh = MeshData::default();
    let p = |x: f32, y: f32, z: f32| at + Vec3::new(x, y, z);
    slab(&mut mesh, p(-0.22, 0.3, -0.75), p(0.22, 0.36, 0.75), GREEN);
    mesh.append(&glengine::tube(p(0.0, 0.58, -0.62), p(0.0, 0.58, 0.62), 0.21, 0.21, 14, GREEN));
    for z in [-0.625, 0.625] {
        disc(&mut mesh, p(0.0, 0.58, z), 0.21, Vec3::Z * z.signum(), 14, GREEN);
    }
    mesh.append(&glengine::tube(p(0.0, 0.7, 0.45), p(0.0, 1.35, 0.45), 0.07, 0.06, 10, GREEN));
    for x in [-0.26, 0.26] {
        for z in [-0.4, 0.4] {
            mesh.append(&glengine::tube(p(x - 0.02, 0.24, z), p(x + 0.02, 0.24, z), 0.24, 0.24, 16, GREEN));
            for side in [-0.022, 0.022] {
                disc(&mut mesh, p(x + side, 0.24, z), 0.2, Vec3::X * side.signum(), 14, BLACK);
                for k in 0..4 {
                    let turn = k as f32 * TAU / 8.0;
                    let spoke = Vec3::new(0.0, turn.cos(), turn.sin()) * 0.2;
                    mesh.append(&glengine::tube(p(x + side * 1.2, 0.24, z) - spoke, p(x + side * 1.2, 0.24, z) + spoke, 0.014, 0.014, 5, GREEN));
                }
            }
        }
        mesh.append(&glengine::tube(p(x * 0.6, 0.98, -0.55), p(x * 0.6, 0.9, 0.25), 0.018, 0.018, 6, GREEN));
        mesh.append(&glengine::tube(p(x * 0.6, 0.97, -0.5), p(x * 1.15, 0.24, -0.4), 0.014, 0.014, 6, STEEL));
    }
    mesh.append(&glengine::tube(p(0.0, 0.75, -0.3), p(0.0, 0.98, -0.3), 0.05, 0.05, 8, GREEN));
    s.solid_as(ctx, Body::new_static(Shape::cuboid(Vec3::new(0.28, 0.4, 0.75))).with_position(p(0.0, 0.4, 0.0)), &mesh, stuff::SHEET);
}
