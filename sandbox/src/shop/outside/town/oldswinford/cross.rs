//! The Cross, the pub on the corner of Hagley Road and Glasshouse Hill, from outside: off photographs of 2009 to 2025, rendered dark
//! grey below and white above, with two shaped gables and its name in gold on the one by the corner. What's in it is `taproom`'s.

use super::super::ground::lie;
use super::{on_ground, taproom, upright};
use crate::shop::goods::ink;
use crate::shop::outside::fascias::{self, Hand};
use crate::shop::outside::furniture;
use crate::shop::outside::scene::Frame;
use crate::shop::outside::streets::Kind;
use crate::shop::outside::terrace::{self, prism, tiled, Tiles};
use crate::shop::outside::windows::{self, Bay, Glazing, Head, Plan, Window};
use crate::shop::outside::works::{askew, facing, Facing, Sketch, Works};
use crate::shop::stuff::{self, Stuff};
use glengine::glam::{Vec2, Vec3};
use glengine::render::{Material, MeshData, Surface};
use glengine::tube;
use std::f32::consts::TAU;

/// OpenStreetMap's number for it.
pub const PUB: u32 = 278793400;
/// Its outline as `houses_data` has it: Hagley Road's side first, then Glasshouse Hill's.
const RING: [(f32, f32); 4] = [(649.15, 918.86), (650.37, 931.09), (668.90, 929.25), (667.68, 917.01)];
/// Its floor: a step up from Glasshouse Hill at the corner, one down from it at the other end, and level with the car park at the back.
pub const FLOOR: f32 = 20.70;
pub const THICK: f32 = 0.3;
const FOOT: f32 = -1.2;
/// Along Glasshouse Hill and back from it, and how far back the two storeys go: what's behind that is a flat-roofed wing.
pub const LONG: f32 = 18.62;
pub const DEEP: f32 = 12.3;
pub const WING: f32 = 8.3;
/// The ceiling and the floor over it, the eaves and the ridge, over the floor.
pub const CEILING: f32 = 2.75;
const UPSTAIRS: f32 = 3.1;
const EAVES: f32 = 6.25;
const RIDGE: f32 = 8.85;
/// The two gables, from where to where along the front, and how high each goes.
const GABLES: [([f32; 2], f32); 2] = [([0.9, 6.1], RIDGE + 0.1), ([11.95, 16.25], RIDGE - 0.35)];

const SLATE: Facing = Facing::Render(0x4a4d55);
const WHITE: Facing = Facing::Render(0xe6e8ec);
const PLINTH: Facing = Facing::Render(0x33363c);
const TILES: Tiles = Tiles::Clay(0x6e4a40);
/// The casements' paint.
const JOINERY: u32 = 0x26282c;
pub const BLACK: Material = Material::new(Vec3::new(0.02, 0.021, 0.024), 0.45, 0.0, Surface::Plain);
pub const STEEL: Material = Material::new(Vec3::new(0.5, 0.51, 0.53), 0.3, 1.0, Surface::Metal);
pub const BRASS: Material = Material::new(Vec3::new(0.55, 0.38, 0.12), 0.3, 1.0, Surface::Metal);
pub const GOLD: Material = Material::new(Vec3::new(0.62, 0.42, 0.09), 0.35, 0.5, Surface::Plain);
pub const GLOW: Material = Material::new(Vec3::new(1.0, 0.72, 0.4), 0.5, 0.0, Surface::Lamp);
pub const BOARDS: Material = Material::new(Vec3::new(0.17, 0.1, 0.055), 0.4, 0.0, Surface::Wood);
pub const DARK_OAK: Material = Material::new(Vec3::new(0.11, 0.058, 0.028), 0.45, 0.0, Surface::Wood);

pub fn plain(hex: u32, rough: f32) -> Material {
    Material::new(ink(hex) * 0.82, rough, 0.0, Surface::Plain)
}

/// The space it's all laid out in: `u` along Glasshouse Hill from the corner, `v` up from the floor and `w` out over the road.
pub fn plot() -> Frame {
    side(1).0
}

/// One of its walls from outside, and how long it is: Hagley Road's, Glasshouse Hill's, the east end and the car park's.
pub fn side(k: usize) -> (Frame, f32) {
    let (a, b) = (RING[k], RING[(k + 1) % 4]);
    (facing(a, b, FLOOR), Vec2::from(a).distance(b.into()))
}

pub fn dug() -> Vec<Vec2> {
    RING.iter().map(|&p| p.into()).collect()
}

/// A row of places to park: a corner of it, the way along it and the way in, and how many there are.
type Bays = ((f32, f32), (f32, f32), (f32, f32), usize);
/// Where cars are left: the first corner of a row, the way the row goes, the way they're driven in, and how many.
const PLACES: [Bays; 2] = [((646.4, 907.0), (0.988, -0.155), (-0.155, -0.988), 9), ((677.4, 905.6), (0.12, 0.993), (0.993, -0.12), 7)];
const PLACE: (f32, f32) = (2.4, 4.7);

pub fn land() -> Vec<(Kind, Vec<Vec2>)> {
    let map = |corners: &[(f32, f32)]| corners.iter().map(|&p| Vec2::from(p)).collect::<Vec<_>>();
    vec![
        // the car park, off both roads
        (Kind::Lane, map(&[(643.2, 903.0), (660.5, 899.6), (676.0, 897.6), (682.2, 900.4), (683.8, 924.0), (684.6, 933.0), (670.0, 933.4), (669.0, 929.2), (667.7, 917.0), (649.2, 918.9), (645.5, 914.0)])),
        // the patio between it and Hagley Road's pavement
        (Kind::Flags, map(&[(645.5, 913.0), (651.6, 912.4), (652.2, 918.6), (649.3, 919.0), (650.5, 931.2), (648.9, 931.2), (647.6, 924.0)])),
        (Kind::Grass, map(&[(669.6, 931.6), (669.2, 924.6), (676.9, 923.9), (678.3, 930.9)])),
    ]
}

pub fn painted() -> Vec<(Kind, Vec<Vec2>)> {
    let mut all = Vec::new();
    for (from, along, into, many) in PLACES {
        let (from, along, into) = (Vec2::from(from), Vec2::from(along), Vec2::from(into));
        for k in 0..=many {
            let at = from + along * PLACE.0 * k as f32;
            all.push((Kind::Lined, vec![at - along * 0.05, at + along * 0.05, at + along * 0.05 + into * PLACE.1, at - along * 0.05 + into * PLACE.1]));
        }
    }
    all
}

/// A hole in a wall, along it and up it.
type Hole = ([f32; 2], [f32; 2]);

/// A window downstairs, which can be seen through: its middle, its sill, how big it is and how many lights it's in.
struct Casement {
    u: f32,
    v: f32,
    size: (f32, f32),
    lights: usize,
}

const fn casement(u: f32, lights: usize) -> Casement {
    Casement { u, v: 0.95, size: (0.65 * lights as f32, 1.25), lights }
}

impl Casement {
    fn hole(&self) -> Hole {
        let half = 0.5 * self.size.0;
        ([self.u - half, self.u + half], [self.v, self.v + self.size.1])
    }
}

/// Glasshouse Hill's, Hagley Road's besides the bay, the east end's and the car park's. That there are ones in threes is known, and how
/// many where is off the photographs as near as they show.
const FRONT: [Casement; 5] = [casement(1.75, 1), casement(5.25, 1), casement(8.0, 3), casement(10.9, 3), casement(14.1, 3)];
const WEST: Casement = casement(2.0, 3);
const EAST: Casement = casement(1.75, 2);
const NORTH: Casement = casement(15.4, 3);
/// Ways in, by the middle of each: from the corner and at the other end of the front, and from the car park.
pub const DOORS: [f32; 2] = [3.5, 17.35];
pub const CAR_PARK_DOOR: f32 = 12.0;
const DOOR: (f32, f32) = (1.05, 2.12);
/// The round window by the east door: where, how high its middle is and how far it goes each way.
const PORTHOLE: (f32, f32, f32) = (16.1, 1.35, 0.36);
/// The bay on Hagley Road: from where to where along that wall, how far out it comes and how far its ends slope in.
const BAY: ([f32; 2], f32, f32) = ([6.4, 10.0], 1.05, 0.84);
/// How high the bay's ceiling is.
const BAY_HIGH: f32 = 2.5;

/// What the walls are like at each height, from the foot up to so far: outside, and in.
pub fn colours(outside: bool) -> [(f32, Material); 3] {
    if outside {
        [(0.28, PLINTH.material()), (UPSTAIRS, SLATE.material()), (99.0, WHITE.material())]
    } else {
        [(1.02, plain(0x565b62, 0.8)), (UPSTAIRS, plain(0xc6c8c9, 0.9)), (99.0, plain(0x8a8a88, 0.9))]
    }
}

/// A piece of wall in lengths that break by themselves, each side of it in its own colours.
fn wall(works: &mut Works, frame: Frame, u: [f32; 2], v: [f32; 2]) {
    if u[1] - u[0] < 0.02 || v[1] - v[0] < 0.02 {
        return;
    }
    let count = ((u[1] - u[0]) / 3.2).ceil().max(1.0) as usize;
    for k in 0..count {
        let at = |k: usize| u[0] + (u[1] - u[0]) * k as f32 / count as f32;
        let u = [at(k), at(k + 1)];
        let mut s = Sketch::new(frame);
        for outside in [true, false] {
            let mut from = f32::MIN;
            for (to, material) in colours(outside) {
                let part = [v[0].max(from), v[1].min(to)];
                from = to;
                if part[1] - part[0] < 0.001 {
                    continue;
                }
                if outside {
                    s.front(u, part, 0.0, material);
                } else {
                    s.back(u, part, -THICK, material);
                }
            }
        }
        works.thing(frame, u, v, [-THICK, 0.0], s, stuff::BRICK);
    }
}

fn pierced(works: &mut Works, frame: Frame, u: [f32; 2], v: [f32; 2], holes: &[Hole]) {
    terrace::round_openings(u, v, holes, |u, v| wall(works, frame, u, v));
}

fn way(u: f32) -> Hole {
    ([u - 0.5 * DOOR.0, u + 0.5 * DOOR.0], [0.0, DOOR.1])
}

pub fn build(works: &mut Works) {
    shell(works);
    upstairs(works);
    dressed(works);
    let storey = std::mem::replace(&mut works.storey, 2);
    taproom::fit(works);
    works.storey = storey;
    round_it(works);
}

/// The walls downstairs, the floor and what's over it.
fn shell(works: &mut Works) {
    let plot = plot();
    let carpet = Material::new(ink(0x3a3d42) * 0.8, 1.0, 0.0, Surface::Cloth);
    let vinyl = Material::new(Vec3::splat(0.3), 0.5, 0.0, Surface::Vinyl);
    // the floor goes on under the walls, so there's no way down between
    for (u, w, of) in [([0.0, 9.3], [-WING, 0.0], BOARDS), ([9.3, LONG], [-WING, 0.0], BOARDS), ([0.0, 9.05], [-DEEP, -WING], carpet), ([9.05, LONG], [-DEEP, -WING], vinyl)] {
        prism(works, plot, &[[u[0], w[0]], [u[1], w[0]], [u[1], w[1]], [u[0], w[1]]], [-0.45, 0.0], of, stuff::TARMAC);
    }
    let (white, lead) = (plain(0xe6e4de, 0.9), Material::new(Vec3::new(0.17, 0.175, 0.18), 0.85, 0.0, Surface::Stone));
    for k in 0..4 {
        let at = |k: usize| THICK + (LONG - 2.0 * THICK) * k as f32 / 4.0;
        let u = [at(k), at(k + 1)];
        for (w, over) in [([-0.5 * WING, -THICK], white), ([-WING, -0.5 * WING], white), ([-DEEP + THICK, -WING], lead)] {
            let mut s = Sketch::new(plot);
            s.under(u, CEILING, w, white);
            s.top(u, UPSTAIRS, w, over);
            works.thing(plot, u, [CEILING, UPSTAIRS], w, s, stuff::JOISTS);
        }
    }
    let (north, long) = side(3);
    let (east, end) = side(2);
    let (west, _) = side(0);
    let (u, v, r) = PORTHOLE;
    let mut front: Vec<Hole> = FRONT.iter().map(Casement::hole).chain(DOORS.map(way)).collect();
    front.push(([u - r, u + r], [v - r, v + r]));
    pierced(works, plot, [0.0, LONG], [FOOT, UPSTAIRS], &front);
    pierced(works, north, [0.0, long], [FOOT, UPSTAIRS + 0.12], &[NORTH.hole(), way(CAR_PARK_DOOR)]);
    pierced(works, east, [0.0, end], [FOOT, UPSTAIRS], &[EAST.hole()]);
    pierced(works, west, [0.0, end], [FOOT, UPSTAIRS], &[WEST.hole(), (BAY.0, [FOOT + 0.01, BAY_HIGH])]);
    porthole(works, plot);
    bay(works, west);
    FRONT.iter().map(|one| (plot, one)).chain([(north, &NORTH), (east, &EAST), (west, &WEST)]).for_each(|(frame, one)| glazed(works, frame, one));
    open_door(works, plot, DOORS[0], "The Cross");
    open_door(works, plot, DOORS[1], "The Cross's east door");
    open_door(works, north, CAR_PARK_DOOR, "The Cross's car park door");
}

/// Glass that can be seen through, in small panes, with the wall's reveals round it and a sill.
fn glazed(works: &mut Works, frame: Frame, casement: &Casement) {
    let (u, v) = casement.hole();
    let joinery = plain(JOINERY, 0.5);
    let mut s = Sketch::new(frame);
    let bar = |s: &mut Sketch, u: [f32; 2], v: [f32; 2]| s.all_round(u, v, [-0.19, -0.13], joinery);
    bar(&mut s, u, [v[0], v[0] + 0.06]);
    bar(&mut s, u, [v[1] - 0.05, v[1]]);
    let post = |k: usize| u[0] + 0.035 + (u[1] - u[0] - 0.07) * k as f32 / casement.lights as f32;
    for k in 0..=casement.lights {
        bar(&mut s, [post(k) - 0.035, post(k) + 0.035], [v[0] + 0.06, v[1] - 0.05]);
        if k == casement.lights {
            break;
        }
        // two panes across and three up in each light
        let (across, tall) = ([post(k) + 0.035, post(k + 1) - 0.035], [v[0] + 0.06, v[1] - 0.05]);
        let middle = 0.5 * (across[0] + across[1]);
        let mut thin = vec![([middle - 0.012, middle + 0.012], tall)];
        thin.extend((1..3).map(|n| { let up = v[0] + (v[1] - v[0]) * n as f32 / 3.0; (across, [up - 0.012, up + 0.012]) }));
        for (u, v) in thin {
            s.front(u, v, -0.14, joinery);
            s.back(u, v, -0.18, joinery);
        }
        works.pane(frame, across, tall, -0.16);
    }
    let render = SLATE.material();
    s.side(u[0], v, [-THICK, 0.0], true, render);
    s.side(u[1], v, [-THICK, 0.0], false, render);
    s.under(u, v[1], [-THICK, 0.0], render);
    s.top(u, v[0], [-THICK, 0.0], render);
    s.boxed([u[0] - 0.06, u[1] + 0.06], [v[0] - 0.09, v[0] + 0.005], [0.0, 0.07], PLINTH.material());
    works.thing(frame, u, [v[0] - 0.09, v[0] + 0.005], [-0.2, 0.07], s, stuff::MOULDING);
}

/// A panelled door that stands open, straight back into the room from its hinge, and the step there is down to it where the ground
/// outside's the higher.
fn open_door(works: &mut Works, frame: Frame, u: f32, name: &'static str) {
    let ([left, right], v) = way(u);
    let (paint, render) = (plain(0x1d2126, 0.4), SLATE.material());
    let mut s = Sketch::new(frame);
    s.side(left, v, [-THICK, 0.0], true, render);
    s.side(right, v, [-THICK, 0.0], false, render);
    s.under([left, right], v[1], [-THICK, 0.0], render);
    for at in [[left, left + 0.05], [right - 0.05, right]] {
        s.all_round(at, [0.0, v[1]], [-0.26, -0.16], paint);
    }
    s.all_round([left, right], [v[1] - 0.05, v[1]], [-0.26, -0.16], paint);
    works.thing(frame, [left, right], [v[1] - 0.05, v[1]], [-0.26, -0.16], s, stuff::TIMBER);
    let step = on_ground(frame, (u, 0.1)).origin.y - FLOOR;
    if step > 0.02 {
        works.block(frame, [left, right], [0.0, step], [-0.16, 0.0], Facing::Smooth(0x8b887f).material(), stuff::SLAB);
    }
    let long = DOOR.0 - 0.14;
    let leaf = askew(frame, (right - 0.03, -THICK - 0.02), (right - 0.03, -THICK - 0.02 - long));
    let mut s = Sketch::new(leaf);
    s.all_round([0.0, long], [0.02, 2.05], [0.0, 0.045], paint);
    for (low, high) in [(0.2, 0.85), (1.05, 1.85)] {
        for (a, b) in [(0.1, 0.42), (0.5, 0.82)] {
            s.front([a, b], [low, high], 0.057, plain(0x2b3036, 0.4));
            s.back([a, b], [low, high], -0.012, plain(0x2b3036, 0.4));
        }
    }
    s.boxed([long - 0.12, long - 0.06], [0.96, 1.02], [0.045, 0.1], BRASS);
    works.thing(leaf, [0.0, long], [0.02, 2.05], [0.0, 0.045], s, stuff::TIMBER);
    #[cfg(test)]
    works.doors.push((name, frame.at(u, 0.0, 1.2), frame.at(u, 0.0, -1.6)));
    #[cfg(not(test))]
    let _ = name;
}

/// The round window: a ring of dark wood in a square of wall, with a cross of bars over its glass.
fn porthole(works: &mut Works, frame: Frame) {
    let (u, v, r) = PORTHOLE;
    let (joinery, render) = (plain(JOINERY, 0.5), SLATE.material());
    let mut s = Sketch::new(frame);
    let angle = |k: usize| TAU * k as f32 / 24.0;
    let round = |k: usize, r: f32, w: f32| [u + r * angle(k).cos(), v + r * angle(k).sin(), w];
    // and out from there to the square hole that's left for it
    let square = |k: usize, w: f32| { let far = r / angle(k).cos().abs().max(angle(k).sin().abs()); round(k, far, w) };
    let (outer, inner) = (r - 0.04, r - 0.09);
    for k in 0..24 {
        s.face(&[round(k, outer, 0.0), square(k, 0.0), square(k + 1, 0.0), round(k + 1, outer, 0.0)], render);
        s.face(&[square(k, -THICK), round(k, outer, -THICK), round(k + 1, outer, -THICK), square(k + 1, -THICK)], colours(false)[1].1);
        s.face(&[round(k + 1, outer, 0.0), round(k + 1, outer, -THICK), round(k, outer, -THICK), round(k, outer, 0.0)], render);
        s.face(&[round(k, inner, -0.12), round(k, outer, -0.12), round(k + 1, outer, -0.12), round(k + 1, inner, -0.12)], joinery);
        s.face(&[round(k, outer, -0.2), round(k, inner, -0.2), round(k + 1, inner, -0.2), round(k + 1, outer, -0.2)], joinery);
    }
    for (a, b) in [([u - 0.012, u + 0.012], [v - inner, v + inner]), ([u - inner, u + inner], [v - 0.012, v + 0.012])] {
        s.front(a, b, -0.13, joinery);
        s.back(a, b, -0.19, joinery);
    }
    works.thing(frame, [u - r, u + r], [v - r, v - r + 0.05], [-THICK, 0.0], s, stuff::MOULDING);
    // the most of a round that a square pane fills: its corners are behind the wood
    works.pane(frame, [u - 0.72 * r, u + 0.72 * r], [v - 0.72 * r, v + 0.72 * r], -0.16);
}

/// The corners of the bay, from its left end as it's seen from Hagley Road, along that wall and out from it.
pub fn bay_corners() -> [(f32, f32); 4] {
    let ([a, b], out, slope) = BAY;
    [(a, 0.0), (a + slope, out), (b - slope, out), (b, 0.0)]
}

/// The bay's two storeys: one that's part of the bar, and one that's only seen from outside.
fn bay(works: &mut Works, west: Frame) {
    let corners = bay_corners();
    let floor = corners.map(|(u, w)| [u, w]);
    upright(works, west, &floor, [FOOT, -0.02], PLINTH.material(), stuff::BRICK);
    prism(works, west, &floor, [-0.02, 0.0], BOARDS, stuff::JOISTS);
    prism(works, west, &floor, [BAY_HIGH, UPSTAIRS - 0.01], plain(0xe6e4de, 0.9), stuff::JOISTS);
    for pair in corners.windows(2) {
        let side = askew(west, pair[0], pair[1]);
        let long = (pair[1].0 - pair[0].0).hypot(pair[1].1 - pair[0].1);
        let lit = Casement { u: 0.5 * long, v: 0.95, size: (long - 0.24, 1.35), lights: if long > 1.6 { 3 } else { 2 } };
        pierced(works, side, [0.0, long], [0.0, UPSTAIRS], &[lit.hole()]);
        glazed(works, side, &lit);
    }
    let over = Bay {
        plan: Plan::Canted,
        wide: BAY.0[1] - BAY.0[0],
        deep: BAY.1,
        tall: EAVES - UPSTAIRS - 0.05,
        storeys: &[(0.9, 2.1)],
        glazing: Glazing::Small(3, 2, 3),
        joinery: JOINERY,
        panels: WHITE,
        roof: (0x6e4a40, 0.75),
    };
    windows::bay(works, west, 0.5 * (BAY.0[0] + BAY.0[1]), UPSTAIRS, &over);
}

/// The wall over the wing's roof, which looks out at the car park.
fn behind() -> Frame {
    askew(plot(), (LONG, -WING), (0.0, -WING))
}

/// What there is upstairs: white walls with dark windows, the two gables, and a hipped roof with two stacks.
fn upstairs(works: &mut Works) {
    let plot = plot();
    let (west, end) = side(0);
    let (east, _) = side(2);
    // the bay covers the middle of the one on Hagley Road
    type Wall<'a> = (Frame, [f32; 2], &'a [(f32, usize)]);
    let walls: [Wall; 4] = [
        (plot, [0.0, LONG], &[(3.5, 3), (8.0, 3), (10.9, 3), (14.1, 3)]),
        (west, [end - WING, end], &[]),
        (east, [0.0, WING], &[(2.0, 3), (6.2, 3)]),
        (behind(), [0.0, LONG], &[(3.0, 2), (7.6, 3), (12.4, 2), (16.0, 2)]),
    ];
    for (frame, u, windows) in walls {
        let of = |lights: usize| Window { size: (0.62 * lights as f32, 1.15), glazing: Glazing::Small(lights, 2, 3), joinery: JOINERY, head: Head::Plain, sill: Some(0xc9ccd0) };
        let sill = 3.95;
        let holes: Vec<Hole> = windows.iter().map(|&(at, lights)| { let (wide, tall) = of(lights).size; ([at - 0.5 * wide, at + 0.5 * wide], [sill, sill + tall]) }).collect();
        pierced(works, frame, u, [UPSTAIRS, EAVES], &holes);
        for &(at, lights) in windows {
            windows::window(works, frame, at, sill, &of(lights), WHITE.material());
        }
    }
    // four slopes up to a ridge along the middle, the long ones in two so a hole in one isn't all of a side
    let half = 0.5 * WING;
    let rise = (RIDGE - EAVES) / half;
    let (left, right) = ([1.0, 0.0, -0.5 * LONG], [-1.0, 0.0, 0.5 * LONG]);
    let front = [[0.0, 0.0], [LONG, 0.0], [LONG - half, -half], [half, -half]];
    let back = [[LONG, -WING], [0.0, -WING], [half, -half], [LONG - half, -half]];
    for part in [left, right] {
        slope(works, &terrace::cut(&front, part), [0.0, -rise, 0.0]);
        slope(works, &terrace::cut(&back, part), [0.0, rise, rise * WING]);
    }
    slope(works, &[[0.0, -WING], [0.0, 0.0], [half, -half]], [rise, 0.0, 0.0]);
    slope(works, &[[LONG, 0.0], [LONG, -WING], [LONG - half, -half]], [-rise, 0.0, rise * LONG]);
    for (u, peak) in GABLES {
        gable(works, u, peak);
    }
    // from under the gable's slopes on both sides of its ridge, or it stands on a point
    stack(works, (3.5, -0.62), [RIDGE - 1.1, RIDGE + 1.75], 2);
    stack(works, (LONG - 1.05, -half), [EAVES + 0.3, RIDGE + 1.5], 4);
}

/// One flat piece of the roof, its corners as (u, w) and how high it is over the eaves as `plane` has it.
fn slope(works: &mut Works, ring: &[[f32; 2]], plane: [f32; 3]) {
    let plot = plot();
    let round: f32 = (0..ring.len()).map(|k| Vec2::from(ring[k]).perp_dot(ring[(k + 1) % ring.len()].into())).sum();
    let mut upper: Vec<[f32; 3]> = ring.iter().map(|&[u, w]| [u, EAVES + 0.02 + plane[0] * u + plane[1] * w + plane[2], w]).collect();
    if round > 0.0 {
        upper.reverse();
    }
    let mut s = Sketch::new(plot);
    s.face(&upper, TILES.material());
    tiled(&mut s, plane, Some(TILES));
    let points: Vec<Vec3> = upper.iter().flat_map(|&[u, v, w]| [plot.at(u, v, w), plot.at(u, EAVES - 0.2, w)]).collect();
    works.convex(&points, s.mesh, stuff::TILED);
}

/// A gable that goes on up over the eaves as a parapet: small round shoulders, straight sides and a flat top.
fn gable(works: &mut Works, u: [f32; 2], peak: f32) {
    let plot = plot();
    let (middle, half) = (0.5 * (u[0] + u[1]), 0.5 * (u[1] - u[0]));
    let shoulder = EAVES + 0.35;
    // the right side of it from the bottom up, as how far from the middle and how high
    let mut edge = vec![(half, EAVES), (half, shoulder)];
    edge.extend((1..=4).map(|k| { let a = 0.25 * TAU * k as f32 / 4.0; (half - 0.42 * (1.0 - a.cos()), shoulder + 0.34 * a.sin()) }));
    edge.extend([(0.5, peak - 0.12), (0.5, peak)]);
    let all: Vec<(f32, f32)> = edge.iter().map(|&(x, v)| (middle + x, v)).chain(edge.iter().rev().map(|&(x, v)| (middle - x, v))).collect();
    let (white, coping) = (WHITE.material(), SLATE.material());
    let mut s = Sketch::new(plot);
    for pair in all.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        // it isn't convex, so it's drawn in strips up to its edge
        if a.0 - b.0 > 0.002 {
            s.face(&[[b.0, EAVES, 0.0], [a.0, EAVES, 0.0], [a.0, a.1, 0.0], [b.0, b.1, 0.0]], white);
            s.face(&[[a.0, EAVES, -THICK], [b.0, EAVES, -THICK], [b.0, b.1, -THICK], [a.0, a.1, -THICK]], white);
        }
        // a coping along the top of it, a little proud of the wall on both sides
        let (out, back) = (0.05, -THICK - 0.05);
        s.face(&[[a.0, a.1, out], [a.0, a.1, back], [b.0, b.1, back], [b.0, b.1, out]], coping);
        let inward = Vec2::new(b.0 - a.0, b.1 - a.1).normalize_or_zero().perp() * 0.1;
        let strip = |w: f32| [[a.0, a.1, w], [b.0, b.1, w], [b.0 + inward.x, b.1 + inward.y, w], [a.0 + inward.x, a.1 + inward.y, w]];
        let mut reversed = strip(back);
        reversed.reverse();
        s.face(&strip(out), coping);
        s.face(&reversed, coping);
    }
    let points: Vec<Vec3> = all.iter().flat_map(|&(u, v)| [plot.at(u, v, 0.0), plot.at(u, v, -THICK)]).collect();
    works.convex(&points, s.mesh, stuff::BRICK);
    // its own bit of roof runs back from it into the big one
    let inside = Frame { origin: plot.at(0.0, 0.0, -THICK), ..plot };
    terrace::gable(works, inside, [u[0] + 0.25, u[1] - 0.25], EAVES + 0.05, peak - EAVES - 0.45, 3.4, WHITE, TILES, (0.0, 0.0));
}

/// A big stack, painted, its top stepped out twice and its pots in a row.
fn stack(works: &mut Works, (u, w): (f32, f32), v: [f32; 2], pots: usize) {
    let plot = plot();
    let (half, thick) = (0.3 + 0.17 * pots as f32, 0.36);
    let mut s = Sketch::new(plot);
    for (from, to, out) in [(v[0], v[1] - 0.5, 0.0), (v[1] - 0.5, v[1] - 0.3, 0.07), (v[1] - 0.3, v[1] - 0.08, 0.14), (v[1] - 0.08, v[1], 0.05)] {
        s.all_round([u - half - out, u + half + out], [from, to], [w - thick - out, w + thick + out], SLATE.material());
    }
    let clay = Material::new(ink(0xa65a3a) * 0.8, 0.9, 0.0, Surface::Plain);
    for k in 0..pots {
        let at = u + 0.34 * (k as f32 - 0.5 * (pots - 1) as f32);
        s.post((at, w), [v[1], v[1] + 0.46], [0.13, 0.105], 9, clay);
    }
    works.thing(plot, [u - half, u + half], v, [w - thick, w + thick], s, stuff::BRICK);
}

/// What it's dressed with: the course between its two colours, gutters, the name, lanterns, boards and a dish.
fn dressed(works: &mut Works) {
    let plot = plot();
    let pale = Facing::Smooth(0xd4d7db).material();
    let gutter = plain(0x1d1f22, 0.5);
    let (west, end) = side(0);
    let (east, _) = side(2);
    let (north, long) = side(3);
    // the bay breaks it on Hagley Road
    for (frame, from, to) in [(plot, 0.0, LONG), (west, end - WING, BAY.0[0]), (west, BAY.0[1], end), (east, 0.0, WING)] {
        let mut s = Sketch::new(frame);
        s.boxed([from - 0.06, to + 0.06], [UPSTAIRS - 0.1, UPSTAIRS + 0.02], [0.0, 0.05], pale);
        s.boxed([from - 0.08, to + 0.08], [UPSTAIRS + 0.02, UPSTAIRS + 0.1], [0.0, 0.09], pale);
        works.thing(frame, [from, to], [UPSTAIRS - 0.1, UPSTAIRS + 0.1], [0.0, 0.08], s, stuff::MOULDING);
    }
    let gutters = [(plot, [0.0, 0.85]), (plot, [6.15, 11.9]), (plot, [16.3, LONG]), (west, [end - WING, end]), (east, [0.0, WING]), (behind(), [0.0, LONG])];
    for (frame, u) in gutters {
        works.block(frame, u, [EAVES - 0.1, EAVES + 0.03], [0.0, 0.15], gutter, stuff::MOULDING);
    }
    for (frame, u) in [(plot, 6.2), (plot, 12.02), (east, 7.9), (west, end - WING + 0.35)] {
        let foot = on_ground(frame, (u, 0.1)).origin.y - FLOOR;
        let mut s = Sketch::new(frame);
        s.post((u, 0.08), [foot, EAVES - 0.08], [0.04, 0.04], 8, gutter);
        works.thing(frame, [u - 0.04, u + 0.04], [foot, EAVES - 0.08], [0.04, 0.12], s, stuff::RAILING);
    }
    // the wing's roof has a board along its edge
    works.block(north, [-0.05, long + 0.05], [UPSTAIRS + 0.12, UPSTAIRS + 0.24], [-THICK - 0.05, 0.08], gutter, stuff::MOULDING);
    // the name, in gold with dark edges, on the gable by the corner
    let mut s = Sketch::new(plot);
    let dark = plain(0x17181b, 0.5);
    for (words, u, v, tall) in [("The", [1.35, 2.45], 6.42, 0.36), ("CROSS", [2.0, 5.65], 5.72, 0.64)] {
        fascias::centred(&mut s, words, u, (v, 0.0), tall, Hand::Serif, dark, 0.06);
        fascias::centred(&mut s, words, u, (v, 0.06), tall, Hand::Serif, GOLD, 0.02);
    }
    fascias::centred(&mut s, "at oldswinford", [1.9, 5.3], (5.36, 0.0), 0.23, Hand::Serif, dark, 0.035);
    works.thing(plot, [1.4, 5.6], [5.36, 6.8], [0.0, 0.07], s, stuff::SIGN);
    for (frame, u) in [(plot, 2.65), (plot, 4.35), (plot, 16.65), (plot, 0.35), (north, CAR_PARK_DOOR - 0.9)] {
        lantern(works, frame, u, 2.25);
    }
    for (u, words) in [(6.62, ["LIVE", "SPORT"]), (12.5, ["POOL", "DARTS"])] {
        let mut s = Sketch::new(plot);
        s.boxed([u - 0.3, u + 0.3], [0.95, 2.0], [0.0, 0.035], DARK_OAK);
        s.front([u - 0.25, u + 0.25], [1.0, 1.95], 0.05, plain(0x202422, 0.95));
        for (k, word) in words.into_iter().enumerate() {
            fascias::centred(&mut s, word, [u - 0.23, u + 0.23], (1.6 - 0.32 * k as f32, 0.065), 0.16, Hand::Script, plain(0xe8e6dc, 0.9), 0.0);
        }
        works.thing(plot, [u - 0.3, u + 0.3], [0.95, 2.0], [0.0, 0.035], s, stuff::SIGN);
    }
    let back = behind();
    let mut s = Sketch::new(back);
    let grey = plain(0x7a7d80, 0.5);
    let (u, v) = (5.4, 5.5);
    s.mesh.append(&tube(back.at(u, v, 0.0), back.at(u, v, 0.38), 0.02, 0.02, 6, grey));
    for (from, to) in [(0.01, 0.18), (0.18, 0.32)] {
        let deep = |r: f32| 0.38 + 0.6 * r * r;
        s.mesh.append(&tube(back.at(u, v, deep(from)), back.at(u, v, deep(to)), from, to, 14, grey));
    }
    works.thing(back, [u - 0.3, u + 0.3], [v - 0.3, v + 0.3], [0.0, 0.45], s, stuff::SHEET);
    for (frame, u, words) in [(plot, 8.0, "GLASSHOUSE HILL"), (west, 11.2, "HAGLEY ROAD")] {
        let mut s = Sketch::new(frame);
        s.boxed([u - 0.55, u + 0.55], [2.5, 2.68], [0.0, 0.015], plain(0xf2f2ee, 0.5));
        fascias::centred(&mut s, words, [u - 0.52, u + 0.52], (2.54, 0.03), 0.1, Hand::Sans, BLACK, 0.0);
        works.thing(frame, [u - 0.55, u + 0.55], [2.5, 2.68], [0.0, 0.015], s, stuff::SIGN);
    }
}

/// A carriage lantern on a bracket.
fn lantern(works: &mut Works, frame: Frame, u: f32, v: f32) {
    let mut s = Sketch::new(frame);
    s.boxed([u - 0.04, u + 0.04], [v - 0.12, v + 0.12], [0.0, 0.02], BLACK);
    s.mesh.append(&tube(frame.at(u, v + 0.06, 0.02), frame.at(u, v + 0.16, 0.2), 0.012, 0.012, 5, BLACK));
    s.post((u, 0.2), [v - 0.14, v + 0.1], [0.055, 0.075], 6, Material { color: GLOW.color * 0.5, ..GLOW });
    s.post((u, 0.2), [v + 0.1, v + 0.2], [0.1, 0.02], 6, BLACK);
    s.post((u, 0.2), [v - 0.17, v - 0.14], [0.03, 0.06], 6, BLACK);
    works.thing(frame, [u - 0.08, u + 0.08], [v - 0.17, v + 0.2], [0.0, 0.28], s, stuff::LAMP);
}

/// The patio's tables, by the middle of each: the wall by the pavement closes in on them towards the corner.
const PATIO: [(f32, f32); 3] = [(-1.15, -9.4), (-1.4, -12.5), (-1.7, -15.5)];

/// The patio, the cars left at the back, the board that says where they go, and what the pub's put out there.
fn round_it(works: &mut Works) {
    let plot = plot();
    for at in PATIO {
        taproom::out_of_doors(works, on_ground(plot, at));
    }
    for (row, place, pick) in [(0, 1, 2), (0, 3, 7), (0, 7, 10), (1, 1, 4), (1, 4, 8)] {
        let (from, along, into, _) = PLACES[row];
        let at = Vec2::from(from) + Vec2::from(along) * PLACE.0 * (place as f32 + 0.5) + Vec2::from(into) * 2.4;
        let out = Vec3::new(into.0, 0.0, into.1).normalize();
        let (key, kit) = furniture::car(pick);
        works.stand(key, &kit, Frame { origin: Vec3::new(at.x, lie(at), at.y), along: Vec3::Y.cross(out), out }, (0.0, 0.0, 0.0), 0.0);
    }
    let at = Vec2::new(646.6, 912.75);
    let board = Frame { origin: Vec3::new(at.x, lie(at), at.y), along: Vec3::Z, out: Vec3::NEG_X };
    let mut s = Sketch::new(board);
    for u in [-0.42, 0.36] {
        s.all_round([u, u + 0.06], [-0.3, 1.75], [-0.03, 0.03], BLACK);
    }
    s.all_round([-0.5, 0.5], [1.15, 1.7], [0.03, 0.06], plain(0x26282c, 0.5));
    fascias::centred(&mut s, "Car Park", [-0.45, 0.45], (1.45, 0.075), 0.15, Hand::Serif, GOLD, 0.0);
    s.front([-0.3, 0.12], [1.27, 1.32], 0.075, GOLD);
    s.face(&[[-0.42, 1.295, 0.075], [-0.3, 1.21, 0.075], [-0.3, 1.38, 0.075]], GOLD);
    works.thing(board, [-0.5, 0.5], [-0.3, 1.75], [-0.03, 0.06], s, stuff::SIGN);
    // barrels and the bins
    let (north, _) = side(3);
    for k in 0..4 {
        let (u, w) = (5.6 + 0.5 * k as f32, 0.45);
        let foot = on_ground(north, (u, w)).origin.y - FLOOR;
        let mut s = Sketch::new(north);
        for (from, to, r) in [(0.0, 0.06, [0.18, 0.19]), (0.06, 0.5, [0.19, 0.19]), (0.5, 0.56, [0.19, 0.18])] {
            s.post((u, w), [foot + from, foot + to], r, 14, STEEL);
        }
        works.thing(north, [u - 0.17, u + 0.17], [foot, foot + 0.56], [w - 0.17, w + 0.17], s, Stuff { density: 700.0, ..stuff::SHEET });
    }
    for (u, colour) in [(1.2, 0x2f4a34), (2.75, 0x3a3c40)] {
        let foot = on_ground(north, (u, 0.7)).origin.y - FLOOR;
        let mut s = Sketch::new(north);
        s.all_round([u - 0.65, u + 0.65], [foot + 0.12, foot + 1.1], [0.2, 1.15], plain(colour, 0.5));
        s.all_round([u - 0.68, u + 0.68], [foot + 1.1, foot + 1.2], [0.16, 1.19], BLACK);
        for x in [u - 0.55, u + 0.45] {
            for w in [0.3, 0.95] {
                s.all_round([x, x + 0.1], [foot, foot + 0.12], [w, w + 0.1], BLACK);
            }
        }
        works.thing(north, [u - 0.65, u + 0.65], [foot, foot + 1.2], [0.2, 1.15], s, Stuff { density: 90.0, ..stuff::PLASTIC });
    }
}

/// All of it from a street off: two colours of wall, the roof, both gables, both stacks and the bay.
pub fn from_afar(far: &mut MeshData) {
    let plot = plot();
    let mut s = Sketch::new(plot);
    let (slate, white) = (SLATE.material(), WHITE.material());
    let dark = Material::new(Vec3::new(0.03, 0.035, 0.04), 0.2, 0.0, Surface::Plain);
    for k in 0..4 {
        let (frame, long) = side(k);
        let mut t = Sketch::new(frame);
        t.front([0.0, long], [FOOT, if k == 3 { UPSTAIRS + 0.24 } else { UPSTAIRS }], 0.0, slate);
        s.append(t);
    }
    let (west, end) = side(0);
    let (east, _) = side(2);
    let walls: [(Frame, [f32; 2], &[f32]); 4] = [(plot, [0.0, LONG], &[3.5, 8.0, 10.9, 14.1]), (west, [end - WING, end], &[]), (east, [0.0, WING], &[2.0, 6.2]), (behind(), [0.0, LONG], &[7.6])];
    for (frame, u, windows) in walls {
        let mut t = Sketch::new(frame);
        t.front(u, [UPSTAIRS, EAVES], 0.0, white);
        for at in windows {
            t.front([at - 0.93, at + 0.93], [3.95, 5.1], 0.05, dark);
        }
        s.append(t);
    }
    for at in [8.0, 10.9, 14.1] {
        s.front([at - 0.95, at + 0.95], [0.95, 2.2], 0.05, dark);
    }
    s.top([0.0, LONG], UPSTAIRS + 0.1, [-DEEP, -WING], Facing::Smooth(0x6a6d72).material());
    let half = 0.5 * WING;
    let tiles = Material { surface: Surface::Plain, ..TILES.material() };
    let (left, right) = ([half, RIDGE, -half], [LONG - half, RIDGE, -half]);
    let corner = |u: f32, w: f32| [u, EAVES, w];
    s.face(&[corner(0.0, 0.0), corner(LONG, 0.0), right, left], tiles);
    s.face(&[corner(LONG, -WING), corner(0.0, -WING), left, right], tiles);
    s.face(&[corner(0.0, -WING), corner(0.0, 0.0), left], tiles);
    s.face(&[corner(LONG, 0.0), corner(LONG, -WING), right], tiles);
    for (u, peak) in GABLES {
        let middle = 0.5 * (u[0] + u[1]);
        s.cut_out(&[(u[0], EAVES), (u[1], EAVES), (u[1], EAVES + 0.5), (middle + 0.5, peak), (middle - 0.5, peak), (u[0], EAVES + 0.5)], -THICK, THICK, white);
    }
    for (u, w, r, v) in [(3.5, -0.25, 0.64, [RIDGE, RIDGE + 1.75]), (LONG - 1.05, -half, 0.98, [EAVES + 0.3, RIDGE + 1.5])] {
        s.all_round([u - r, u + r], v, [w - 0.4, w + 0.4], slate);
    }
    for pair in bay_corners().windows(2) {
        let long = (pair[1].0 - pair[0].0).hypot(pair[1].1 - pair[0].1);
        let mut t = Sketch::new(askew(west, pair[0], pair[1]));
        t.front([0.0, long], [FOOT, UPSTAIRS], 0.0, slate);
        t.front([0.0, long], [UPSTAIRS, EAVES], 0.0, white);
        for v in [[0.95, 2.3], [4.0, 5.2]] {
            t.front([0.12, long - 0.12], v, 0.05, dark);
        }
        s.append(t);
    }
    far.append(&s.mesh);
}
