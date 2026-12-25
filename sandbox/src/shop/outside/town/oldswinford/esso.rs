//! The Esso at 127 Hagley Road and the Tesco Express on it. The plot, the canopy's and the shop's outlines and their heights are known,
//! and the canopy's look and the pipes from a photograph of 2011. There's none of the shop: its front, its doors and all that's in it are
//! what such shops are like, and so are the pumps. What's sold in it is stood up by `shop::express`, off the same shelves as the Extra's.

use super::super::ground::lie;
use super::{both_ways, part, upright};
use crate::shop::goods::ink;
use crate::shop::outside::fascias::{self, Hand};
use crate::shop::outside::furniture;
use crate::shop::outside::letters;
use crate::shop::outside::scene::Frame;
use crate::shop::outside::shopfronts::{Shop, SHOP as ANY};
use crate::shop::outside::streets::Kind;
use crate::shop::outside::terrace::{cut, prism};
use crate::shop::outside::trades::{self, Trade};
use crate::shop::outside::works::{askew, facing, Facing, Sketch, Works};
use crate::shop::plan::{Department, Fitting, Row, BAY, FREEZER_DEPTH, PROMOTION_DEPTH, RUN_HALF};
use crate::shop::stuff::{self, Stuff};
use glengine::glam::{Vec2, Vec3};
use glengine::physics::Rng;
use glengine::render::{Material, MeshData, Surface};
use glengine::{tube, Kit};
use std::f32::consts::TAU;
use std::sync::{Arc, OnceLock};

/// OpenStreetMap's numbers for the shop, and for the two ways through its forecourt, which are all forecourt here.
pub const SHOP: u32 = 278793449;
pub const THROUGH: [u32; 2] = [1002937173, 1564410571];

/// The shop's outline as `houses_data` has it: its front to the pumps first, then round by the south, and the corner cut off it last.
const RING: [(f32, f32); 5] = [(678.91, 984.42), (680.73, 1008.80), (693.44, 1007.85), (691.55, 981.04), (681.34, 981.52)];
/// Its floor, a step over the ground at the door. The ground's 0.7 m higher behind it.
pub const FLOOR: f32 = 21.33;
pub const THICK: f32 = 0.3;
/// The ceiling, the deck of the roof over it and the top of the walls round that, over the floor.
const CEILING: f32 = 2.86;
const DECK: [f32; 2] = [3.0, 3.18];
const TOP: f32 = 3.5;
/// How much of the front's glass, how high the wall under it is and where the band with the name on starts.
const GLAZED: f32 = 17.7;
const SILL: f32 = 0.42;
const HEAD: f32 = 2.55;
/// The middle of the wall between the shop and what's behind it, along the front.
const BACK: f32 = 17.9;

/// The canopy, along the shop's front and out from it, with its underside and its top. Square on the map, and set down level.
const CANOPY: [[f32; 2]; 2] = [[2.3, 17.97], [4.5, 20.15]];
const SOFFIT: f32 = 4.3;
const CANOPY_TOP: f32 = 5.3;
/// Where the two islands are out from the shop, and how far the pumps and the columns are from the middle of them.
const ISLANDS: [f32; 2] = [8.65, 16.0];
const MIDDLE: f32 = 10.13;
const PUMPS: f32 = 2.6;
const COLUMNS: f32 = 5.0;

const WHITE: Material = Material::new(Vec3::new(0.74, 0.745, 0.74), 0.45, 0.0, Surface::Plain);
const BLACK: Material = Material::new(Vec3::new(0.02, 0.021, 0.024), 0.45, 0.0, Surface::Plain);
const GREY: Material = Material::new(Vec3::new(0.24, 0.25, 0.26), 0.5, 0.4, Surface::Plain);
const STEEL: Material = Material::new(Vec3::new(0.5, 0.51, 0.53), 0.3, 1.0, Surface::Metal);
/// Esso's red and blue.
const RED: Material = Material::new(Vec3::new(0.5, 0.012, 0.018), 0.4, 0.0, Surface::Plain);
const BLUE: Material = Material::new(Vec3::new(0.006, 0.035, 0.2), 0.4, 0.0, Surface::Plain);
const FRAMES: Material = Material::new(Vec3::new(0.05, 0.053, 0.058), 0.4, 0.5, Surface::Plain);
const LIT: Material = Material::new(Vec3::new(1.0, 0.98, 0.94), 0.5, 0.0, Surface::Lamp);
const PLASTER: Material = Material::new(Vec3::new(0.7, 0.68, 0.62), 0.9, 0.0, Surface::Plain);
/// The purple-brown of the wall by the road (C:2573159), which the shop's a guess at having too.
const BRICK: Facing = Facing::Brick(0x7a4c44);

/// The space all of the plot's laid out in: `u` along the shop's front from its north end, `v` up from its floor and `w` out towards
/// the road.
pub fn plot() -> Frame {
    facing(RING[0], RING[1], FLOOR)
}

/// The shop's north wall from outside, `u` along it from the back.
pub fn north() -> Frame {
    side(3).0
}

/// One of the shop's sides, from outside, and how long it is.
fn side(k: usize) -> (Frame, f32) {
    let (a, b) = (RING[k], RING[(k + 1) % RING.len()]);
    (facing(a, b, FLOOR), Vec2::from(a).distance(b.into()))
}

fn on_plan(u: f32, w: f32) -> Vec2 {
    let at = plot().at(u, 0.0, w);
    Vec2::new(at.x, at.z)
}

/// How high the ground is somewhere on the plot, over the shop's floor.
fn ground(u: f32, w: f32) -> f32 {
    lie(on_plan(u, w)) - FLOOR
}

fn ring(corners: &[(f32, f32)]) -> Vec<Vec2> {
    corners.iter().map(|&(u, w)| on_plan(u, w)).collect()
}

fn oblong(u: [f32; 2], w: [f32; 2]) -> Vec<Vec2> {
    ring(&[(u[0], w[0]), (u[1], w[0]), (u[1], w[1]), (u[0], w[1])])
}

pub fn dug() -> Vec<Vec2> {
    RING.iter().map(|&p| p.into()).collect()
}

/// How far the slab under the canopy goes, along and out.
const SLAB: [[f32; 2]; 2] = [[1.2, 19.1], [1.75, 21.35]];
/// The bed behind the wall at the corner, on the map.
const BED: [(f32, f32); 7] = [(655.3, 956.6), (657.3, 951.8), (660.5, 948.9), (669.2, 947.2), (670.0, 959.5), (665.2, 966.4), (656.9, 968.2)];
/// The grass between the pavement and the pumps, and that along the south side.
const VERGE: [[f32; 2]; 2] = [[-8.6, 15.6], [23.5, 25.2]];
/// Where cars are left beside the shop: the north end of the first of the places, how wide each is and how far they go in.
const PLACES: (f32, f32) = (676.0, 961.5);
const PLACE: (f32, f32) = (2.5, 4.9);
const HOW_MANY: usize = 5;

pub fn land() -> Vec<(Kind, Vec<Vec2>)> {
    let map = |corners: &[(f32, f32)]| corners.iter().map(|&p| Vec2::from(p)).collect::<Vec<_>>();
    vec![
        (Kind::Lane, map(&[(653.0, 966.0), (655.4, 952.0), (660.0, 948.0), (682.2, 945.4), (683.9, 965.4), (684.8, 981.3), (679.0, 984.4), (680.8, 1009.8), (680.8, 1013.0), (655.8, 1013.6)])),
        (Kind::Grass, map(&BED)),
        (Kind::Grass, oblong(VERGE[0], VERGE[1])),
        (Kind::Grass, map(&[(657.2, 1012.2), (680.9, 1011.0), (681.2, 1016.4), (657.6, 1017.4)])),
        (Kind::Slab, oblong(SLAB[0], SLAB[1])),
        // in front of the shop, round to the cash machine and the path to Glasshouse Hill
        (Kind::Flags, ring(&[(24.45, -0.2), (24.45, 1.6), (-0.7, 1.6), (-4.6, -2.2), (-4.6, -7.0), (-2.4, -7.0), (-2.4, -2.0), (0.4, -0.2)])),
    ]
}

pub fn painted() -> Vec<(Kind, Vec<Vec2>)> {
    let mut all = Vec::new();
    // the slab's cast in sixteen bays with a channel round it that what's spilled runs into
    let [[u0, u1], [w0, w1]] = SLAB;
    for k in 0..=4 {
        let half = if k % 4 == 0 { 0.075 } else { 0.012 };
        let (u, w) = (u0 + (u1 - u0) * k as f32 / 4.0, w0 + (w1 - w0) * k as f32 / 4.0);
        all.push((Kind::Joint, oblong([u - half, u + half], [w0, w1])));
        all.push((Kind::Joint, oblong([u0, u1], [w - half, w + half])));
    }
    // the lids over the tanks, in a row on the way in
    for k in 0..4 {
        let (u, w) = (-5.6, 9.0 + 1.5 * k as f32);
        all.push((Kind::Joint, oblong([u - 0.42, u + 0.42], [w - 0.42, w + 0.42])));
        all.push((Kind::Slab, oblong([u - 0.38, u + 0.38], [w - 0.38, w + 0.38])));
    }
    // arrows: one in, a pair through between the islands and one out
    let mut arrow = |(u, w): (f32, f32), way: Vec2| {
        let at = |on: f32, aside: f32| { let p = Vec2::new(u, w) + way * on + way.perp() * aside; (p.x, p.y) };
        all.push((Kind::Lined, ring(&[at(-1.1, -0.09), at(0.3, -0.09), at(0.3, 0.09), at(-1.1, 0.09)])));
        all.push((Kind::Lined, ring(&[at(0.25, -0.36), at(1.1, 0.0), at(0.25, 0.36)])));
    };
    arrow((-13.6, 20.6), Vec2::new(0.0, -1.0));
    arrow((3.6, 12.3), Vec2::new(1.0, 0.0));
    arrow((3.6, 20.0), Vec2::new(1.0, 0.0));
    arrow((3.6, 5.2), Vec2::new(1.0, 0.0));
    arrow((20.2, 20.4), Vec2::new(0.0, 1.0));
    // the places beside the shop, square with the map, the last of them hatched for the air line
    let (x, z) = PLACES;
    let flat = |x: [f32; 2], z: [f32; 2]| vec![Vec2::new(x[0], z[0]), Vec2::new(x[1], z[0]), Vec2::new(x[1], z[1]), Vec2::new(x[0], z[1])];
    for k in 0..=HOW_MANY {
        let at = z + PLACE.0 * k as f32;
        all.push((Kind::Lined, flat([x, x + PLACE.1], [at - 0.05, at + 0.05])));
    }
    all
}

/// Every bay of shelves in the shop, as `plan::rows` has the Extra's.
pub fn rows() -> Vec<Row> {
    use Department::*;
    use Fitting::*;
    let plot = plot();
    let (south, west) = (plot.along, plot.out);
    let row = |(u, w): (f32, f32), along: Vec3, facing: Vec3, bays: usize, fitting: Fitting, department: Department| Row {
        // it's given by the end of its first bay
        from: plot.at(u, 0.0, w) + along * 0.5 * BAY,
        along,
        facing,
        bays,
        depth: match fitting {
            Shelves => RUN_HALF,
            Chiller => 0.85,
            Freezer => FREEZER_DEPTH,
            Promotion => PROMOTION_DEPTH,
        },
        fitting,
        department,
    };
    let mut rows = Vec::new();
    // chilled all along the back: sandwiches first, milk at the far end
    let mut u = CHILLED[0];
    for (department, bays) in [(ReadyMeals, 3), (Drinks, 2), (Meat, 3), (Dairy, 5)] {
        rows.push(row((u, -12.44), south, west, bays, Chiller, department));
        u += BAY * bays as f32;
    }
    // against the wall at the end
    let mut w = -1.2;
    for (fitting, department, bays) in [(Shelves, Wine, 2), (Shelves, Beer, 2), (Freezer, Frozen, 3)] {
        rows.push(row((BACK - 0.07, w), -west, -south, bays, fitting, department));
        w -= BAY * bays as f32;
    }
    // three runs down the middle, two things to a side, with something on offer at each end
    const RUNS: [[[(Department, usize); 2]; 2]; 3] = [
        [[(Produce, 4), (Crisps, 5)], [(Bakery, 3), (Biscuits, 6)]],
        [[(Sweets, 5), (Cereal, 4)], [(Tea, 4), (Pasta, 5)]],
        [[(Tins, 5), (Pets, 4)], [(Cleaning, 5), (Paper, 4)]],
    ];
    const OFFERS: [[Department; 2]; 3] = [[Sweets, Christmas], [Crisps, Beer], [Drinks, Laundry]];
    for (k, (sides, offers)) in RUNS.into_iter().zip(OFFERS).enumerate() {
        for (faces, out) in sides.into_iter().zip([west, -west]) {
            let mut u = RUN[0];
            for (department, bays) in faces {
                rows.push(row((u, RUN_AT[k]), south, out, bays, Shelves, department));
                u += BAY * bays as f32;
            }
        }
        for (u, out, department) in [(RUN[0], -south, offers[0]), (RUN[1], south, offers[1])] {
            rows.push(row((u, RUN_AT[k] - 0.5 * BAY), west, out, 1, Promotion, department));
        }
    }
    // magazines in the window, and spirits behind the counter by the kiosk
    rows.push(row((10.3, -0.44), south, -west, 2, Shelves, Stationery));
    let (north, _) = side(3);
    rows.push(Row { from: north.at(1.0 + 0.5 * BAY, 0.0, -THICK - 0.01), along: north.along, facing: -north.out, bays: 1, depth: 0.42, fitting: Shelves, department: Spirits });
    // the store: cases, along two of its walls
    rows.push(row((24.12, -7.1), -west, -south, 4, Shelves, Stock));
    rows.push(row((18.9, -12.44), south, west, 3, Shelves, Stock));
    rows
}

/// Where the runs start and stop, along the front, and the middles of them, out from it.
const RUN: [f32; 2] = [3.4, 14.65];
const RUN_AT: [f32; 3] = [-4.0, -6.7, -9.4];
const CHILLED: [f32; 2] = [0.9, 17.15];

fn plain(hex: u32, rough: f32) -> Material {
    Material::new(ink(hex) * 0.82, rough, 0.0, Surface::Plain)
}

/// A piece of outside wall in lengths that break by themselves, brick outside and plastered in.
fn wall(works: &mut Works, frame: Frame, u: [f32; 2], v: [f32; 2]) {
    let count = ((u[1] - u[0]) / 3.2).ceil().max(1.0) as usize;
    for k in 0..count {
        let at = |k: usize| u[0] + (u[1] - u[0]) * k as f32 / count as f32;
        let u = [at(k), at(k + 1)];
        let mut s = Sketch::new(frame);
        s.front(u, v, 0.0, BRICK.material());
        s.back(u, v, -THICK, PLASTER);
        works.thing(frame, u, v, [-THICK, 0.0], s, stuff::BRICK);
    }
}

pub fn build(works: &mut Works) {
    shell(works);
    let storey = std::mem::replace(&mut works.storey, 2);
    inside(works);
    works.storey = storey;
    canopy(works);
    forecourt(works);
    by_the_road(works);
}

/// The shop's walls, glass, floor and roof.
fn shell(works: &mut Works) {
    let plot = plot();
    let plan: Vec<[f32; 2]> = RING.iter().map(|&p| crate::shop::outside::terrace::within(plot, p)).collect();
    let within = inset(&plan, THICK);
    let foot = -1.0;
    // the floor's under the walls as well, so there's no way down between
    let vinyl = Material::new(ink(0xc9c4b8) * 0.8, 0.22, 0.0, Surface::Vinyl);
    let screed = Material::new(ink(0x8e8c86) * 0.75, 0.8, 0.0, Surface::Stone);
    prism(works, plot, &cut(&plan, [-1.0, 0.0, BACK]), [-0.45, 0.0], vinyl, stuff::TARMAC);
    prism(works, plot, &cut(&plan, [1.0, 0.0, -BACK]), [-0.45, 0.0], screed, stuff::TARMAC);
    let lead = Material::new(Vec3::new(0.17, 0.175, 0.18), 0.85, 0.0, Surface::Stone);
    let lines = [-9.0, 3.4, 10.6, BACK, 40.0];
    for two in lines.windows(2) {
        for half in [[0.0, -1.0, -6.3], [0.0, 1.0, 6.3]] {
            let piece = cut(&cut(&cut(&within, [1.0, 0.0, -two[0]]), [-1.0, 0.0, two[1]]), half);
            prism(works, plot, &piece, DECK, lead, stuff::ROOF);
            prism(works, plot, &piece, [CEILING, DECK[0] - 0.01], plain(0xf1efe9, 0.9), stuff::TILES);
            lamps(works, plot, &piece);
        }
    }
    // the glass, from the door's corner to where the store starts
    let bays = 10;
    for k in 0..bays {
        let at = |k: usize| 0.1 + (GLAZED - 0.1) * k as f32 / bays as f32;
        glass(works, plot, [at(k), at(k + 1)], foot, Some(k));
    }
    // the post at the corner between it and the door's
    upright(works, plot, &[[0.1, 0.0], [0.1, -0.26], [-0.1, -0.26], [-0.17, -0.16], [0.0, 0.0]], [foot, HEAD], FRAMES, stuff::COLUMN);
    wall(works, plot, [GLAZED, side(0).1], [foot, HEAD]);
    doorway(works, foot);
    for (k, gaps) in [(1, vec![(DELIVERIES, [0.0, 2.1])]), (2, vec![]), (3, vec![(MACHINE, [0.55, 1.95])])] {
        let (frame, long) = side(k);
        let mut from = 0.0;
        for (u, v) in gaps {
            wall(works, frame, [from, u[0]], [foot, HEAD]);
            wall(works, frame, u, [foot, v[0]]);
            wall(works, frame, u, [v[1], HEAD]);
            from = u[1];
        }
        wall(works, frame, [from, long], [foot, HEAD]);
        // the brick goes on up as a parapet, but for the end by the door, where the band runs round
        let to = if k == 3 { long - 2.4 } else { long };
        wall(works, frame, [0.0, to], [HEAD, TOP]);
        if k == 3 {
            band(works, frame, [to, long]);
        }
    }
    band(works, plot, [-0.05, side(0).1]);
    let (corner, long) = side(4);
    band(works, corner, [-0.05, long + 0.05]);
    for k in 0..RING.len() {
        let (frame, long) = side(k);
        works.block(frame, [-0.05, long + 0.05], [TOP, TOP + 0.08], [-THICK - 0.04, if k == 1 || k == 2 { 0.05 } else { 0.16 }], Facing::Smooth(0x9a9c9e).material(), stuff::MOULDING);
    }
    name(works);
    // what lorries bring comes in at the side, by a steel door that's kept shut
    let (south, _) = side(1);
    let mut s = Sketch::new(south);
    s.all_round(DELIVERIES, [0.0, 2.1], [-0.2, -0.14], plain(0x4a5a66, 0.5));
    s.boxed([DELIVERIES[1] - 0.16, DELIVERIES[1] - 0.12], [0.9, 1.25], [-0.14, -0.09], STEEL);
    s.front([DELIVERIES[0] + 0.2, DELIVERIES[1] - 0.2], [1.5, 1.7], -0.137, WHITE);
    fascias::centred(&mut s, "DELIVERIES", [DELIVERIES[0] + 0.22, DELIVERIES[1] - 0.22], (1.56, -0.135), 0.08, Hand::Sans, BLACK, 0.0);
    works.thing(south, DELIVERIES, [0.0, 2.1], [-0.2, -0.14], s, stuff::SHEET);
    machine(works);
    on_the_roof(works);
}

/// Where the delivery door is in the south wall and the cash machine in the north one, from the left as each is seen from outside.
const DELIVERIES: [f32; 2] = [5.0, 6.1];
const MACHINE: [f32; 2] = [7.42, 8.34];

/// A convex ring brought in by so much all round.
fn inset(ring: &[[f32; 2]], by: f32) -> Vec<[f32; 2]> {
    let count = ring.len();
    let at = |k: usize| Vec2::from(ring[k % count]);
    let round = (0..count).map(|k| at(k).perp_dot(at(k + 1))).sum::<f32>().signum();
    (0..count).fold(ring.to_vec(), |kept, k| {
        let inward = (at(k + 1) - at(k)).normalize().perp() * round;
        cut(&kept, [inward.x, inward.y, -inward.dot(at(k)) - by])
    })
}

/// Square lamps let into a piece of ceiling.
fn lamps(works: &mut Works, frame: Frame, piece: &[[f32; 2]]) {
    let (low, high) = piece.iter().fold((Vec2::MAX, Vec2::MIN), |(low, high), &p| (low.min(p.into()), high.max(p.into())));
    let across = ((high - low) / 2.6).round().max(Vec2::ONE);
    let mut s = Sketch::new(frame);
    for i in 0..across.x as usize {
        for j in 0..across.y as usize {
            let at = low + (high - low) * (Vec2::new(i as f32, j as f32) + 0.5) / across;
            let clear = (0..piece.len()).all(|k| {
                let (a, b) = (Vec2::from(piece[k]), Vec2::from(piece[(k + 1) % piece.len()]));
                (b - a).normalize_or_zero().perp_dot(at - a).abs() > 0.5
            });
            if clear {
                s.under([at.x - 0.3, at.x + 0.3], CEILING - 0.012, [at.y - 0.3, at.y + 0.3], LIT);
            }
        }
    }
    works.thing(frame, [low.x + 0.6, high.x - 0.6], [CEILING - 0.012, CEILING - 0.004], [low.y + 0.6, high.y - 0.6], s, stuff::TILES);
}

/// One bay of the shop's glass: brick under it, a metal frame, and a pane with a shallow one over it.
fn glass(works: &mut Works, frame: Frame, u: [f32; 2], foot: f32, posters: Option<usize>) {
    let mut s = Sketch::new(frame);
    s.boxed(u, [foot, SILL], [-0.26, -0.02], BRICK.material());
    s.back(u, [foot, SILL], -0.26, PLASTER);
    let bar = |s: &mut Sketch, u: [f32; 2], v: [f32; 2]| s.all_round(u, v, [-0.19, -0.09], FRAMES);
    bar(&mut s, u, [SILL, SILL + 0.05]);
    bar(&mut s, u, [2.12, 2.17]);
    bar(&mut s, u, [HEAD - 0.05, HEAD]);
    for at in [u[0] + 0.03, u[1] - 0.03] {
        bar(&mut s, [at - 0.03, at + 0.03], [SILL + 0.05, HEAD - 0.05]);
    }
    works.thing(frame, u, [foot, SILL], [-0.26, -0.02], s, stuff::BRICK);
    let across = [u[0] + 0.06, u[1] - 0.06];
    works.pane(frame, across, [SILL + 0.05, 2.12], -0.14);
    works.pane(frame, across, [2.17, HEAD - 0.05], -0.14);
    // half of them have something on offer hung inside
    if posters.is_some_and(|k| k % 2 == 1) {
        let storey = std::mem::replace(&mut works.storey, 2);
        trades::dress_pane(works, Frame { origin: frame.at(0.0, 0.0, -0.14), ..frame }, across, [SILL + 0.05, 2.12], &Shop { trade: Trade::Variety, sign: 0x00539f, ..ANY });
        works.storey = storey;
    }
}

/// How far from each end of the cut-off corner its way in is, and how high.
const WAY: f32 = 0.95;
const DOOR: f32 = 2.12;

/// The corner, with a sliding door across most of it stood open: its leaves are back behind the panes either side.
fn doorway(works: &mut Works, foot: f32) {
    let (frame, long) = side(4);
    for u in [[0.02, WAY], [long - WAY, long - 0.02]] {
        glass(works, frame, u, foot, None);
        let mut s = Sketch::new(frame);
        let leaf = [u[0] + 0.05, u[1] - 0.02];
        for (a, b) in [([leaf[0], leaf[0] + 0.05], [0.02, DOOR]), ([leaf[1] - 0.05, leaf[1]], [0.02, DOOR]), (leaf, [0.02, 0.12]), (leaf, [DOOR - 0.06, DOOR])] {
            s.all_round(a, b, [-0.33, -0.29], FRAMES);
        }
        works.thing(frame, leaf, [0.02, 0.12], [-0.33, -0.29], s, stuff::SHEET);
        works.pane(frame, [leaf[0] + 0.05, leaf[1] - 0.05], [0.12, DOOR - 0.06], -0.31);
    }
    let way = [WAY, long - WAY];
    let mut s = Sketch::new(frame);
    s.boxed(way, [foot, 0.0], [-0.42, 0.0], Facing::Smooth(0x6f6d68).material());
    // a mat to wipe their feet on
    s.top([way[0], way[1]], 0.004, [-1.9, -0.42], Material::new(Vec3::splat(0.03), 1.0, 0.0, Surface::Cloth));
    works.thing(frame, way, [foot, 0.0], [-0.42, 0.0], s, stuff::TARMAC);
    let mut s = Sketch::new(frame);
    s.all_round(way, [DOOR, HEAD], [-0.33, -0.08], FRAMES);
    s.front([0.5 * long - 0.42, 0.5 * long + 0.42], [DOOR + 0.1, DOOR + 0.32], -0.077, plain(0x1a7a3a, 0.5));
    fascias::centred(&mut s, "OPEN 6 TILL MIDNIGHT", [0.5 * long - 0.4, 0.5 * long + 0.4], (DOOR + 0.18, -0.075), 0.09, Hand::Sans, WHITE, 0.0);
    works.thing(frame, way, [DOOR, HEAD], [-0.33, -0.08], s, stuff::SHEET);
    #[cfg(test)]
    works.doors.push(("Tesco Express", frame.at(0.5 * long, 0.0, 1.2), frame.at(0.5 * long, 0.0, -2.4)));
}

/// The band over the glass that the name's on: white, with a red line along the foot of it.
fn band(works: &mut Works, frame: Frame, u: [f32; 2]) {
    let count = ((u[1] - u[0]) / 4.2).ceil() as usize;
    for k in 0..count {
        let at = |k: usize| u[0] + (u[1] - u[0]) * k as f32 / count as f32;
        let u = [at(k), at(k + 1)];
        let mut s = Sketch::new(frame);
        s.boxed(u, [HEAD, HEAD + 0.07], [-0.3, 0.12], plain(0xe1251b, 0.4));
        s.boxed(u, [HEAD + 0.07, TOP], [-0.3, 0.12], plain(0xf3f4f3, 0.4));
        s.back(u, [HEAD, TOP], -0.3, PLASTER);
        works.thing(frame, u, [HEAD, TOP], [-0.3, 0.12], s, stuff::SHEET);
    }
}

/// "TESCO express" along the front and over the door.
fn name(works: &mut Works) {
    let (corner, long) = side(4);
    for (frame, middle, tall) in [(plot(), 9.0, 0.42), (corner, 0.5 * long, 0.27)] {
        let half = 0.5 * letters::EXPRESS_WIDE * tall;
        let v = HEAD + 0.41;
        let mut s = Sketch::new(frame);
        letters::tesco_express(&mut s.mesh, frame.at(middle - half, v, 0.121), frame.along, tall);
        works.thing(frame, [middle - half, middle + half], [v - 0.5 * tall, v + tall], [0.121, 0.16], s, stuff::SIGN);
    }
}

/// The cash machine in the north wall, by the path from Glasshouse Hill, and the box round the back of it indoors.
fn machine(works: &mut Works) {
    let (frame, _) = side(3);
    let mut s = Sketch::new(frame);
    let (u, v) = (MACHINE, [0.55, 1.95]);
    s.boxed(u, v, [-0.1, 0.05], plain(0x0a4a9a, 0.35));
    s.boxed([u[0] + 0.1, u[1] - 0.1], [0.7, 1.6], [0.05, 0.065], GREY);
    let screen = Material::new(Vec3::new(0.1, 0.32, 0.5), 0.4, 0.0, Surface::Lamp);
    s.front([u[0] + 0.2, u[1] - 0.36], [1.2, 1.5], 0.07, screen);
    for i in 0..4 {
        for j in 0..3 {
            let (x, y) = (u[0] + 0.24 + 0.07 * j as f32, 0.86 + 0.06 * i as f32);
            s.front([x, x + 0.05], [y, y + 0.045], 0.07, STEEL);
        }
    }
    s.boxed([u[0] + 0.5, u[1] - 0.16], [1.02, 1.06], [0.065, 0.08], BLACK);
    s.boxed([u[0] + 0.18, u[1] - 0.18], [0.74, 0.78], [0.065, 0.09], BLACK);
    fascias::centred(&mut s, "CASH", [u[0] + 0.1, u[1] - 0.1], (1.69, 0.052), 0.17, Hand::Bold, WHITE, 0.0);
    works.thing(frame, u, v, [-0.1, 0.05], s, stuff::SHEET);
    works.block(frame, [u[0] - 0.08, u[1] + 0.08], [0.0, 2.1], [-1.05, -THICK - 0.002], plain(0xe2ded4, 0.6), stuff::CHIPBOARD);
}

/// What the fridges give their heat to, and an extractor.
fn on_the_roof(works: &mut Works) {
    let plot = plot();
    for u in [4.2, 6.4, 8.6] {
        let mut s = Sketch::new(plot);
        s.all_round([u, u + 1.6], [DECK[1] + 0.12, DECK[1] + 0.95], [-10.4, -9.6], plain(0xd8d8d2, 0.5));
        let disc: Vec<[f32; 3]> = (0..14).map(|k| TAU * k as f32 / 14.0).map(|a| [u + 0.8 - 0.34 * a.cos(), DECK[1] + 0.955, -10.0 - 0.34 * a.sin()]).rev().collect();
        s.face(&disc, BLACK);
        for at in [u + 0.1, u + 1.4] {
            s.all_round([at, at + 0.1], [DECK[1], DECK[1] + 0.12], [-10.4, -9.6], GREY);
        }
        works.thing(plot, [u, u + 1.6], [DECK[1], DECK[1] + 0.95], [-10.4, -9.6], s, stuff::SHEET);
    }
}

/// What divides the shop up and what's fixed to its walls. The shelves and tills are `express`'s.
fn inside(works: &mut Works) {
    let plot = plot();
    // the wall at the end of the shop, with a way through to the store in it by the fridges
    let partition = askew(plot, (BACK - 0.06, -12.44), (BACK - 0.06, -THICK));
    let along = |w: f32| w + 12.44;
    let white = plain(0xe9e6dc, 0.9);
    let way = [along(-11.5), along(-10.5)];
    for (u, v) in [([0.0, way[0]], [0.0, CEILING]), (way, [2.1, CEILING]), ([way[1], 5.4], [0.0, CEILING]), ([5.4, 8.8], [0.0, CEILING]), ([8.8, along(-THICK)], [0.0, CEILING])] {
        works.block(partition, u, v, [-0.12, 0.0], white, stuff::BOARD);
    }
    let leaf = plain(0x8fa6b4, 0.5);
    // its door's pushed back against the racking
    works.block(askew(plot, (BACK + 0.1, -10.46), (BACK + 1.05, -10.46)), [0.0, 0.95], [0.01, 2.06], [-0.04, 0.0], leaf, stuff::CHIPBOARD);
    // the office takes the front of what's left
    let office = askew(plot, (24.1, -4.7), (BACK + 0.07, -4.7));
    for (u, v) in [([0.0, 3.0], [0.0, CEILING]), ([3.0, 4.6], [0.0, CEILING]), ([4.6, 5.55], [2.1, CEILING]), ([5.55, 6.13], [0.0, CEILING])] {
        works.block(office, u, v, [-0.1, 0.0], white, stuff::BOARD);
    }
    works.block(askew(plot, (BACK + 1.52, -4.55), (BACK + 1.52, -3.6)), [0.0, 0.93], [0.01, 2.06], [-0.04, 0.0], leaf, stuff::CHIPBOARD);
    furnish(works);
    // what's where, over the fridges and along the wall at the end
    let over = Frame { origin: plot.at(0.0, 0.0, -12.43), ..plot };
    let mut from = CHILLED[0];
    for (words, long) in [("Food to go", 3.75), ("Cold drinks", 2.5), ("Meat & fish", 3.75), ("Milk & dairy", 6.25)] {
        board(works, over, [from + 0.03, from + long - 0.03], words);
        from += long;
    }
    for (words, w) in [("Wine", [-1.2, -3.7]), ("Beer & cider", [-3.7, -6.2]), ("Frozen", [-6.2, -9.95])] {
        board(works, partition, [along(w[1]) + 0.03, along(w[0]) - 0.03], words);
    }
    let (north, _) = side(3);
    let behind = askew(north, (MACHINE[0] - 0.1, -THICK - 0.01), (0.7, -THICK - 0.01));
    board(works, behind, [0.02, MACHINE[0] - 0.82], "Tobacco & spirits");
    // the way to the till's shut off between the counter and the cash machine
    works.block(plot, [-1.58, -0.96], [0.0, 1.05], [-5.95, -5.89], plain(0x8a6a48, 0.5), stuff::CHIPBOARD);
    let tubes = Vec3::new(1.0, 0.975, 0.92);
    works.room(plot, [-0.1, BACK - 0.05], [-0.05, CEILING + 0.02], [-12.46, -0.32], 0.7, tubes);
    works.room(plot, [-2.32, -0.1], [-0.05, CEILING + 0.02], [-12.5, -2.6], 0.7, tubes);
    // the corner by the door's in neither of those
    let (corner, long) = side(4);
    works.room(corner, [0.1, long - 0.1], [-0.05, CEILING + 0.02], [-1.75, -0.36], 0.7, tubes);
    works.room(plot, [BACK + 0.05, 24.16], [-0.05, CEILING + 0.02], [-12.46, -4.75], 0.35, tubes);
    works.room(plot, [BACK + 0.05, 24.16], [-0.05, CEILING + 0.02], [-4.75, -0.32], 0.45, tubes);
}

/// A blue board on the wall over the shelves with what's on them.
fn board(works: &mut Works, frame: Frame, u: [f32; 2], words: &str) {
    let mut s = Sketch::new(frame);
    let v = [2.32, 2.7];
    s.boxed(u, v, [0.0, 0.05], plain(0x00539f, 0.5));
    fascias::centred(&mut s, words, u, (v[0] + 0.12, 0.062), 0.17, Hand::Sans, WHITE, 0.0);
    works.thing(frame, u, v, [0.0, 0.05], s, stuff::SIGN);
}

/// The office's desk, safe, lockers and somewhere to make tea.
fn furnish(works: &mut Works) {
    let plot = plot();
    let (beech, grey) = (Material::new(ink(0xb08a5c) * 0.8, 0.5, 0.0, Surface::Wood), plain(0x9aa0a4, 0.45));
    let mut desk = Sketch::new(plot);
    desk.all_round([21.8, 23.6], [0.71, 0.75], [-1.05, -0.35], beech);
    desk.all_round([21.82, 21.86], [0.0, 0.71], [-1.0, -0.4], beech);
    desk.all_round([23.1, 23.58], [0.0, 0.71], [-1.0, -0.4], beech);
    // a screen, a keyboard and a tray of paper
    desk.all_round([22.3, 22.85], [0.86, 1.2], [-0.52, -0.49], BLACK);
    desk.back([22.32, 22.83], [0.88, 1.18], -0.522, Material::new(Vec3::new(0.12, 0.2, 0.3), 0.4, 0.0, Surface::Lamp));
    desk.all_round([22.52, 22.63], [0.75, 0.88], [-0.52, -0.46], BLACK);
    desk.all_round([22.35, 22.8], [0.75, 0.77], [-0.85, -0.7], BLACK);
    desk.all_round([23.1, 23.4], [0.75, 0.82], [-0.8, -0.56], WHITE);
    works.thing(plot, [21.8, 23.6], [0.0, 0.75], [-1.05, -0.35], desk, stuff::CHIPBOARD);
    works.block(plot, [23.45, 24.13], [0.0, 0.9], [-2.6, -1.95], plain(0x3a4048, 0.4), stuff::SHEET);
    let mut lockers = Sketch::new(plot);
    lockers.all_round([20.0, 21.6], [0.0, 1.8], [-0.8, -0.34], grey);
    for k in 1..4 {
        lockers.back([20.0 + 0.4 * k as f32 - 0.004, 20.0 + 0.4 * k as f32 + 0.004], [0.02, 1.78], -0.803, BLACK);
    }
    works.thing(plot, [20.0, 21.6], [0.0, 1.8], [-0.8, -0.34], lockers, stuff::SHEET);
    let mut tea = Sketch::new(plot);
    tea.all_round([20.2, 21.7], [0.0, 0.88], [-4.68, -4.1], WHITE);
    tea.all_round([20.18, 21.72], [0.88, 0.92], [-4.69, -4.08], plain(0x4a4640, 0.4));
    tea.post((20.6, -4.4), [0.92, 1.14], [0.08, 0.06], 12, STEEL);
    for u in [21.0, 21.14, 21.3] {
        tea.post((u, -4.35), [0.92, 1.01], [0.04, 0.04], 10, plain([0xe8e4da, 0x1f4e9b, 0xc8202a][(u * 7.0) as usize % 3], 0.3));
    }
    works.thing(plot, [20.2, 21.7], [0.0, 0.92], [-4.68, -4.1], tea, stuff::CHIPBOARD);
}

/// The canopy over the pumps, on two pairs of columns, one to an island.
fn canopy(works: &mut Works) {
    let plot = plot();
    let [[u0, u1], [w0, w1]] = CANOPY;
    let ribbed = Facing::Panels(0xf0f1ef).material();
    let (middle, centre) = (0.5 * (u0 + u1), 0.5 * (w0 + w1));
    for (u, w) in [([u0, middle], [w0, centre]), ([middle, u1], [w0, centre]), ([u0, middle], [centre, w1]), ([middle, u1], [centre, w1])] {
        let mut s = Sketch::new(plot);
        s.under(u, SOFFIT, w, ribbed);
        s.top(u, SOFFIT + 0.5, w, Facing::Smooth(0x8a8c8e).material());
        for (i, j) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
            let (x, z) = (u[0] + (u[1] - u[0]) * i, w[0] + (w[1] - w[0]) * j);
            s.under([x - 0.36, x + 0.36], SOFFIT - 0.03, [z - 0.36, z + 0.36], WHITE);
            s.under([x - 0.3, x + 0.3], SOFFIT - 0.032, [z - 0.3, z + 0.3], LIT);
        }
        works.thing(plot, u, [SOFFIT, SOFFIT + 0.5], w, s, stuff::ROOF);
    }
    for island in ISLANDS {
        for u in [MIDDLE - COLUMNS, MIDDLE + COLUMNS] {
            let low = ground(u, island) - 0.4;
            let mut s = Sketch::new(plot);
            let foot = ground(u, island) + 0.14;
            for (v, paint) in [([low, foot], WHITE), ([foot, foot + 0.8], BLUE), ([foot + 0.8, SOFFIT], WHITE)] {
                s.all_round([u - 0.17, u + 0.17], v, [island - 0.17, island + 0.17], paint);
            }
            works.thing(plot, [u - 0.17, u + 0.17], [low, SOFFIT], [island - 0.17, island + 0.17], s, stuff::COLUMN);
        }
    }
    // what runs round the edge: red between two white lines, and a white end with the badge on it
    let long = u1 - u0;
    let faces = [
        (Frame { origin: plot.at(u0, 0.0, w1), ..plot }, true),
        (askew(plot, (u0, w0), (u0, w1)), true),
        (askew(plot, (u1, w1), (u1, w0)), true),
        (askew(plot, (u1, w0), (u0, w0)), false),
    ];
    let v = [SOFFIT - 0.08, CANOPY_TOP];
    for (frame, badged) in faces {
        for half in [[0.0, 0.5 * long], [0.5 * long, long]] {
            let mut s = Sketch::new(frame);
            // each colour's its own box beside the next: one laid over another flickers from across the road
            let red = if badged { half[0].max(3.6) } else { half[0] };
            for (u, v, paint) in [([half[0], red], v, WHITE), ([red, half[1]], [v[0], v[0] + 0.14], WHITE), ([red, half[1]], [v[0] + 0.14, v[1] - 0.14], RED), ([red, half[1]], [v[1] - 0.14, v[1]], WHITE)] {
                if u[1] > u[0] {
                    s.all_round(u, v, [0.0, 0.14], paint);
                }
            }
            if badged && half[0] == 0.0 {
                badge(&mut s, (1.8, 0.5 * (v[0] + v[1])), (1.05, 0.42), 0.155);
            }
            works.thing(frame, half, v, [0.0, 0.14], s, stuff::SHEET);
        }
    }
}

/// Esso's oval: a white field in a blue rim with the name in red. `half` is how far it goes each way.
fn badge(s: &mut Sketch, (u, v): (f32, f32), half: (f32, f32), w: f32) {
    let rim = 0.14 * half.1;
    let at = |k: usize, by: f32, w: f32| { let a = TAU * k as f32 / 36.0; [u + (half.0 - by) * a.cos(), v + (half.1 - by) * a.sin(), w] };
    s.face(&(0..36).map(|k| at(k, rim, w)).collect::<Vec<_>>(), WHITE);
    // the rim stands out a little, so there's no telling it from the field only up close
    for k in 0..36 {
        s.face(&[at(k, 0.0, w), at(k + 1, 0.0, w), at(k + 1, 0.0, w + 0.03), at(k, 0.0, w + 0.03)], BLUE);
        s.face(&[at(k + 1, rim, w), at(k, rim, w), at(k, rim, w + 0.03), at(k + 1, rim, w + 0.03)], BLUE);
        s.face(&[at(k, 0.0, w + 0.03), at(k + 1, 0.0, w + 0.03), at(k + 1, rim, w + 0.03), at(k, rim, w + 0.03)], BLUE);
    }
    let tall = half.1;
    fascias::centred(s, "Esso", [u - 0.72 * half.0, u + 0.72 * half.0], (v - 0.46 * tall, w), tall, Hand::Bold, RED, 0.035);
}

/// A pump for a car on either side of it, with three nozzles to each: x along its island, its faces along z.
fn pump() -> Kit {
    let mut kit = Kit::default();
    part(&mut kit, Vec3::new(-0.62, 0.0, -0.27), Vec3::new(0.62, 1.42, 0.27), stuff::SHEET, |s| {
        s.all_round([-0.62, 0.62], [0.0, 0.1], [-0.25, 0.25], BLACK);
        for (v, paint) in [([0.1, 0.5], BLUE), ([0.5, 0.56], RED), ([0.56, 1.42], WHITE)] {
            s.all_round([-0.62, 0.62], v, [-0.27, 0.27], paint);
        }
        both_ways(s, |t| {
            t.boxed([-0.6, 0.1], [0.62, 1.4], [0.27, 0.285], BLACK);
            for (k, colour) in NOZZLES.into_iter().enumerate() {
                let u = -0.48 + 0.23 * k as f32;
                // a nozzle in its boot, its hose down in a loop and up to the arm over it
                t.boxed([u - 0.06, u + 0.06], [0.92, 1.24], [0.285, 0.36], colour);
                t.mesh.append(&tube(t.frame.at(u, 0.98, 0.34), t.frame.at(u, 0.74, 0.32), 0.018, 0.014, 6, STEEL));
                let hose = [(u, 1.0, 0.36), (u + 0.02, 0.62, 0.44), (u + 0.06, 0.3, 0.42), (u + 0.1, 0.55, 0.36), (u + 0.1, 1.38, 0.29)];
                for two in hose.windows(2) {
                    t.mesh.append(&tube(t.frame.at(two[0].0, two[0].1, two[0].2), t.frame.at(two[1].0, two[1].1, two[1].2), 0.015, 0.015, 5, BLACK));
                }
            }
            t.boxed([0.14, 0.58], [0.95, 1.36], [0.27, 0.285], GREY);
            // the card reader, with its keys
            t.boxed([0.22, 0.5], [0.98, 1.3], [0.285, 0.31], BLACK);
            t.front([0.26, 0.46], [1.18, 1.27], 0.319, Material::new(Vec3::new(0.05, 0.2, 0.1), 0.4, 0.0, Surface::Lamp));
            for k in 0..9 {
                let (x, y) = (0.27 + 0.065 * (k % 3) as f32, 1.02 + 0.048 * (k / 3) as f32);
                t.front([x, x + 0.05], [y, y + 0.035], 0.319, STEEL);
            }
        });
    });
    part(&mut kit, Vec3::new(-0.62, 1.42, -0.2), Vec3::new(0.62, 2.12, 0.2), stuff::PLASTIC, |s| {
        s.all_round([-0.62, 0.62], [1.42, 1.9], [-0.2, 0.2], WHITE);
        s.all_round([-0.62, 0.62], [1.9, 2.12], [-0.16, 0.16], RED);
        both_ways(s, |t| {
            t.boxed([-0.56, 0.56], [1.47, 1.86], [0.2, 0.212], BLACK);
            let digits = Material::new(Vec3::new(0.5, 0.62, 0.5), 0.5, 0.0, Surface::Lamp);
            for (v, sign, much) in [(1.7, "£", "30.01"), (1.53, "L", "22.75")] {
                fascias::write(t, much, (-0.1, v, 0.224), 0.11, Hand::Light, digits, 0.0);
                fascias::write(t, sign, (-0.4, v, 0.224), 0.1, Hand::Light, digits, 0.0);
            }
        });
    });
    kit
}

/// Unleaded, the dearer kind of it, and diesel.
const NOZZLES: [Material; 3] = [Material::new(Vec3::new(0.02, 0.24, 0.06), 0.4, 0.0, Surface::Plain), Material::new(Vec3::new(0.02, 0.1, 0.4), 0.4, 0.0, Surface::Plain), BLACK];

/// A bin with a bucket for windscreens on the side of it and paper on top.
fn tidy() -> Kit {
    let mut kit = Kit::default();
    part(&mut kit, Vec3::new(-0.24, 0.0, -0.22), Vec3::new(0.5, 1.0, 0.22), stuff::SHEET, |s| {
        s.all_round([-0.24, 0.24], [0.0, 0.95], [-0.22, 0.22], BLUE);
        s.all_round([-0.26, 0.26], [0.95, 1.0], [-0.24, 0.24], BLACK);
        both_ways(s, |t| t.front([-0.16, 0.16], [0.68, 0.86], 0.222, BLACK));
        s.all_round([0.26, 0.5], [0.45, 0.75], [-0.14, 0.14], RED);
        s.mesh.append(&tube(Vec3::new(0.38, 0.6, 0.0), Vec3::new(0.44, 1.2, 0.05), 0.012, 0.012, 5, BLACK));
    });
    part(&mut kit, Vec3::new(-0.14, 1.0, -0.1), Vec3::new(0.14, 1.32, 0.1), stuff::PLASTIC, |s| s.all_round([-0.14, 0.14], [1.0, 1.32], [-0.1, 0.1], WHITE));
    kit
}

/// Bottles of gas in a cage.
fn gas() -> Kit {
    let mut kit = Kit::default();
    part(&mut kit, Vec3::new(-0.95, 0.0, -0.38), Vec3::new(0.95, 1.75, 0.38), stuff::SHEET, |s| {
        let frame = plain(0x2f5a34, 0.5);
        for v in [[0.0, 0.08], [1.7, 1.75]] {
            s.all_round([-0.95, 0.95], v, [-0.38, 0.38], frame);
        }
        for u in [-0.95, 0.91] {
            for w in [-0.38, 0.34] {
                s.all_round([u, u + 0.04], [0.08, 1.7], [w, w + 0.04], frame);
            }
        }
        both_ways(s, |t| {
            for k in 0..=12 {
                let u = -0.93 + 1.86 * k as f32 / 12.0;
                t.front([u - 0.006, u + 0.006], [0.08, 1.7], 0.36, STEEL);
            }
            for v in [0.5, 0.92, 1.32] {
                t.front([-0.93, 0.93], [v - 0.006, v + 0.006], 0.362, STEEL);
            }
        });
        for (k, colour) in [0xc8202a, 0xc8202a, 0x1f4e9b, 0x1f4e9b, 0xc8202a].into_iter().enumerate() {
            let u = -0.7 + 0.35 * k as f32;
            let paint = plain(colour, 0.4);
            let tall = if k == 2 { 0.5 } else { 0.62 };
            s.post((u, 0.0), [0.08, tall], [0.155, 0.155], 12, paint);
            s.post((u, 0.0), [tall, tall + 0.12], [0.155, 0.07], 12, paint);
            s.post((u, 0.0), [tall + 0.12, tall + 0.2], [0.04, 0.04], 8, STEEL);
        }
    });
    kit
}

/// Nets of logs and bags of coal on two shelves.
fn logs() -> Kit {
    let mut kit = Kit::default();
    for u in [-0.7, 0.66] {
        part(&mut kit, Vec3::new(u, 0.0, -0.35), Vec3::new(u + 0.04, 1.6, 0.35), stuff::SHEET, |s| s.all_round([u, u + 0.04], [0.0, 1.6], [-0.35, 0.35], GREY));
    }
    let mut rng = Rng::new(0x1065);
    for (y, coal) in [(0.1, false), (0.85, true)] {
        part(&mut kit, Vec3::new(-0.66, y, -0.35), Vec3::new(0.66, y + 0.05, 0.35), stuff::SHEET, |s| s.all_round([-0.66, 0.66], [y, y + 0.05], [-0.35, 0.35], GREY));
        for k in 0..4 {
            let (low, high) = (Vec3::new(-0.63 + 0.32 * k as f32, y + 0.05, -0.28), Vec3::new(-0.34 + 0.32 * k as f32, y + 0.57, 0.26));
            part(&mut kit, low, high, Stuff { density: 420.0, ..stuff::CLOTH }, |s| {
                if coal {
                    s.all_round([low.x, high.x], [low.y, high.y], [low.z, high.z], BLACK);
                    s.front([low.x + 0.03, high.x - 0.03], [low.y + 0.12, high.y - 0.16], high.z + 0.002, plain(0xe07a24, 0.5));
                    return;
                }
                for n in 0..12 {
                    let (x, y) = (low.x + 0.07 + 0.145 * (n % 2) as f32 + rng.range(-0.01, 0.01), low.y + 0.045 + 0.085 * (n / 2) as f32);
                    let wood = Material::new(ink(0x9a7348) * rng.range(0.6, 0.95), 0.85, 0.0, Surface::Wood);
                    s.mesh.append(&tube(Vec3::new(x, y, low.z), Vec3::new(x, y, high.z), 0.06, 0.055, 7, wood));
                }
            });
        }
    }
    kit
}

/// The air line and the water beside it, on a post between two bollards.
fn air() -> Kit {
    let mut kit = Kit::default();
    part(&mut kit, Vec3::new(-0.3, 0.0, -0.2), Vec3::new(0.3, 1.5, 0.2), stuff::SHEET, |s| {
        s.all_round([-0.3, 0.3], [0.0, 1.5], [-0.2, 0.2], plain(0x2458a8, 0.4));
        s.front([-0.24, 0.24], [0.9, 1.42], 0.202, WHITE);
        fascias::centred(s, "AIR", [-0.2, 0.2], (1.22, 0.204), 0.14, Hand::Bold, BLUE, 0.0);
        fascias::centred(s, "& WATER", [-0.21, 0.21], (1.03, 0.204), 0.1, Hand::Bold, BLUE, 0.0);
        // the hose, coiled on its hook
        for k in 0..14 {
            let at = |k: usize| { let a = TAU * k as f32 / 14.0; Vec3::new(0.18 * a.cos(), 0.55 + 0.2 * a.sin(), 0.24) };
            s.mesh.append(&tube(at(k), at(k + 1), 0.022, 0.022, 5, BLACK));
        }
    });
    for u in [-0.62, 0.62] {
        part(&mut kit, Vec3::new(u - 0.07, -0.2, 0.03), Vec3::new(u + 0.07, 0.95, 0.17), stuff::POST, |s| {
            s.post((u, 0.1), [-0.2, 0.95], [0.07, 0.07], 10, plain(0xe2b81e, 0.5));
            s.post((u, 0.1), [0.6, 0.72], [0.073, 0.073], 10, BLACK);
        });
    }
    kit
}

fn bollard() -> Kit {
    let mut kit = Kit::default();
    part(&mut kit, Vec3::new(-0.05, -0.2, -0.05), Vec3::new(0.05, 0.96, 0.05), stuff::POST, |s| {
        s.post((0.0, 0.0), [-0.2, 0.92], [0.055, 0.055], 10, STEEL);
        s.post((0.0, 0.0), [0.92, 0.96], [0.055, 0.02], 10, STEEL);
    });
    kit
}

/// What there's more than one of or that can be knocked over, each made the first time it's wanted.
fn kits() -> &'static [Arc<Kit>; 6] {
    static KITS: OnceLock<[Arc<Kit>; 6]> = OnceLock::new();
    KITS.get_or_init(|| [pump(), tidy(), gas(), logs(), air(), bollard()].map(Arc::new))
}

const KEY: u64 = 0xE550_0000;

/// Where whoever's filling up the first of the cars stands, by the back of it.
pub const FILLING: (f32, f32) = (MIDDLE - PUMPS - 1.2, ISLANDS[1] + 0.95);

/// The islands with their pumps, what's along the shop's front and round the side, and a few cars.
fn forecourt(works: &mut Works) {
    let plot = plot();
    let kits = kits();
    let stand = |works: &mut Works, which: usize, frame: Frame, at: (f32, f32, f32)| works.stand(KEY + which as u64, &kits[which], frame, at, 0.0);
    for (island, w) in ISLANDS.into_iter().enumerate() {
        let u = [MIDDLE - COLUMNS - 1.0, MIDDLE + COLUMNS + 1.0];
        let high = u.map(|u| ground(u, w)).into_iter().fold(f32::MIN, f32::max) + 0.14;
        // round ends on a kerb of concrete, in three lengths between the columns
        let half = 0.62;
        let ends: Vec<[f32; 2]> = (0..=8).map(|k| TAU * 0.5 * k as f32 / 8.0).map(|a| [half * a.sin(), half * a.cos()]).collect();
        let lengths = [u[0] + half, MIDDLE - COLUMNS - 0.17, MIDDLE - COLUMNS + 0.17, MIDDLE + COLUMNS - 0.17, MIDDLE + COLUMNS + 0.17, u[1] - half];
        let concrete = Facing::Smooth(0xb9b5aa).material();
        for (k, two) in [[lengths[0], lengths[1]], [lengths[2], MIDDLE], [MIDDLE, lengths[3]], [lengths[4], lengths[5]]].into_iter().enumerate() {
            let mut outline: Vec<[f32; 2]> = Vec::new();
            match k {
                0 => {
                    outline.extend(ends.iter().rev().map(|p| [two[0] - p[0], w - p[1]]));
                    outline.extend([[two[1], w - half], [two[1], w + half]]);
                }
                3 => {
                    outline.extend(ends.iter().map(|p| [two[1] + p[0], w + p[1]]));
                    outline.extend([[two[0], w - half], [two[0], w + half]]);
                }
                _ => outline.extend([[two[0], w - half], [two[1], w - half], [two[1], w + half], [two[0], w + half]]),
            }
            upright(works, plot, &outline, [high - 0.6, high], concrete, stuff::SLAB);
        }
        // the kerb either side of a column
        for u in [MIDDLE - COLUMNS, MIDDLE + COLUMNS] {
            for w in [[w - half, w - 0.17], [w + 0.17, w + half]] {
                upright(works, plot, &[[u - 0.17, w[0]], [u + 0.17, w[0]], [u + 0.17, w[1]], [u - 0.17, w[1]]], [high - 0.6, high], concrete, stuff::SLAB);
            }
        }
        for (k, u) in [MIDDLE - PUMPS, MIDDLE + PUMPS].into_iter().enumerate() {
            stand(works, 0, plot, (u, high, w));
            number(works, u, high + 2.12, w, 1 + 4 * island + 2 * k);
        }
        stand(works, 1, plot, (MIDDLE, high, w));
    }
    for (which, u) in [(2, 19.4), (3, 21.4)] {
        stand(works, which, plot, (u, ground(u, 0.6) + 0.01, 0.6));
    }
    for k in 0..15 {
        let u = -0.2 + 1.7 * k as f32;
        stand(works, 5, plot, (u, ground(u, 1.5), 1.5));
    }
    let (x, z) = PLACES;
    let east = |at: (f32, f32), out: Vec3| Frame { origin: Vec3::new(at.0, lie(at.into()), at.1), along: Vec3::Y.cross(out), out };
    let last = z + PLACE.0 * (HOW_MANY as f32 - 0.5);
    stand(works, 4, east((x + PLACE.1 + 0.25, last), Vec3::NEG_X), (0.0, 0.0, 0.0));
    // one filling up, one behind it, and one left while whoever's it is shops
    let cars = [(MIDDLE - PUMPS + 0.3, ISLANDS[1] + 2.25, 0usize), (MIDDLE + PUMPS + 0.2, ISLANDS[0] - 2.0, 3)];
    for (u, w, pick) in cars {
        let (key, kit) = furniture::car(pick);
        let along = Frame { origin: plot.origin, along: -plot.out, out: plot.along };
        let at = plot.at(u, 0.0, w) - plot.origin;
        works.stand(key, &kit, along, (at.dot(along.along), ground(u, w), at.dot(along.out)), 0.0);
    }
    for (place, pick) in [(0, 6), (2, 9)] {
        let (key, kit) = furniture::car(pick);
        works.stand(key, &kit, east((x + 2.5, z + PLACE.0 * (place as f32 + 0.5)), Vec3::X), (0.0, 0.0, 0.0), 0.0);
    }
}

/// Its number over a pump, one to each side.
fn number(works: &mut Works, u: f32, v: f32, w: f32, first: usize) {
    let plot = plot();
    let mut s = Sketch::new(plot);
    s.all_round([u - 0.02, u + 0.02], [v, v + 0.12], [w - 0.02, w + 0.02], GREY);
    s.all_round([u - 0.2, u + 0.2], [v + 0.1, v + 0.5], [w - 0.03, w + 0.03], WHITE);
    fascias::centred(&mut s, &first.to_string(), [u - 0.18, u + 0.18], (v + 0.16, w + 0.045), 0.28, Hand::Bold, BLUE, 0.0);
    let mut back = Sketch::new(askew(plot, (u + 0.2, w - 0.03), (u - 0.2, w - 0.03)));
    fascias::centred(&mut back, &(first + 1).to_string(), [0.02, 0.38], (v + 0.16, 0.015), 0.28, Hand::Bold, BLUE, 0.0);
    s.append(back);
    works.thing(plot, [u - 0.2, u + 0.2], [v, v + 0.5], [w - 0.03, w + 0.03], s, stuff::SIGN);
}

/// Pence a litre on the price sign, in the order it lists them. A guess: about what they were that winter.
const PRICES: [(&str, &str); 4] = [("Unleaded", "131.9"), ("Diesel", "139.9"), ("Supreme+", "145.9"), ("Supreme+ Diesel", "155.9")];
/// Where the price sign, the pipes from the tanks and the telephone mast are, on the map. The mast's is OpenStreetMap's.
const PRICED: (f32, f32) = (657.9, 965.9);
const PIPES: (f32, f32) = (-7.2, 24.3);
const MAST: (f32, f32) = (652.95, 963.16);

/// What's between the forecourt and the pavement: the price sign, the tanks' pipes, the hedges and the mast.
fn by_the_road(works: &mut Works) {
    // it stands across the road, so as to be read from both ways along it
    let on = Vec2::new(646.86 - 644.41, 972.32 - 962.68).normalize();
    let south = Vec3::new(on.x, 0.0, on.y);
    let frame = Frame { origin: Vec3::new(PRICED.0, lie(PRICED.into()), PRICED.1), along: Vec3::Y.cross(south), out: south };
    let half = 0.85;
    let mut s = Sketch::new(frame);
    for (v, paint) in [([-0.4, 0.7], BLUE), ([0.7, 0.78], RED), ([0.78, 5.3], WHITE)] {
        s.all_round([-half, half], v, [-0.14, 0.14], paint);
    }
    for turn in [1.0f32, -1.0] {
        let mut t = Sketch::new(Frame { origin: frame.origin, along: frame.along * turn, out: frame.out * turn });
        badge(&mut t, (0.0, 4.72), (0.76, 0.44), 0.155);
        let tall = 1.4 / letters::EXPRESS_WIDE;
        letters::tesco_express(&mut t.mesh, t.frame.at(-0.7, 1.25, 0.15), t.frame.along, tall);
        for (k, (fuel, price)) in PRICES.into_iter().enumerate() {
            let v = 3.55 - 0.58 * k as f32;
            t.boxed([-half + 0.06, half - 0.06], [v, v + 0.5], [0.14, 0.16], BLACK);
            fascias::write(&mut t, fuel, (-half + 0.12, v + 0.36, 0.175), 0.085, Hand::Sans, WHITE, 0.0);
            fascias::centred(&mut t, price, [-0.3, half - 0.1], (v + 0.06, 0.175), 0.27, Hand::Sans, Material::new(Vec3::new(1.0, 0.55, 0.12), 0.5, 0.0, Surface::Lamp), 0.0);
        }
        s.append(t);
    }
    works.thing(frame, [-half, half], [-0.4, 5.3], [-0.14, 0.14], s, stuff::SHEET);
    let plot = plot();
    verge(works);
    let (u, w) = PIPES;
    let foot = ground(u + 0.9, w);
    let galvanised = Material::new(Vec3::new(0.4, 0.42, 0.43), 0.5, 0.6, Surface::Plain);
    for k in 0..6 {
        let at = u + 0.36 * k as f32;
        let mut s = Sketch::new(plot);
        s.post((at, w), [foot - 0.3, foot + 4.4], [0.035, 0.035], 7, galvanised);
        // two of them are joined over the top, like a goal
        if k == 2 {
            s.mesh.append(&tube(plot.at(at, foot + 4.4, w), plot.at(at + 0.36, foot + 4.4, w), 0.035, 0.035, 7, galvanised));
        } else if k != 3 {
            s.post((at, w), [foot + 4.4, foot + 4.55], [0.06, 0.06], 7, galvanised);
        }
        works.thing(plot, [at - 0.035, at + 0.035], [foot - 0.3, foot + 4.4], [w - 0.035, w + 0.035], s, stuff::POST);
    }
    for k in 0..2 {
        let v = foot + 0.9 + 2.4 * k as f32;
        works.block(plot, [u - 0.1, u + 1.9], [v, v + 0.05], [w - 0.07, w - 0.035], galvanised, stuff::RAILING);
    }
    // Vodafone's mast, a plain tube, with its box beside it
    let at = Vec3::new(MAST.0, lie(MAST.into()), MAST.1);
    let upright = Frame { origin: at, along: Vec3::X, out: Vec3::Z };
    let mut s = Sketch::new(upright);
    s.post((0.0, 0.0), [-0.3, 11.5], [0.17, 0.12], 12, GREY);
    s.post((0.0, 0.0), [11.5, 14.6], [0.21, 0.21], 14, GREY);
    s.post((0.0, 0.0), [14.6, 14.75], [0.21, 0.05], 14, GREY);
    works.thing(upright, [-0.13, 0.13], [-0.3, 14.6], [-0.13, 0.13], s, stuff::POST);
    let by = (654.3, 960.4);
    let cabinet = Frame { origin: Vec3::new(by.0, lie(by.into()), by.1), along: Vec3::NEG_Z, out: Vec3::NEG_X };
    let mut s = Sketch::new(cabinet);
    let green = plain(0x3e4a3c, 0.5);
    s.all_round([-0.75, 0.75], [-0.2, 1.45], [-0.3, 0.3], green);
    s.front([-0.005, 0.005], [0.1, 1.4], 0.302, BLACK);
    works.thing(cabinet, [-0.75, 0.75], [-0.2, 1.45], [-0.3, 0.3], s, stuff::SHEET);
    for (line, tall) in HEDGES {
        hedge(works, line, tall);
    }
}

/// The strip between the pavement and the pumps: turf a hand's breadth up behind a kerb, with low bushes along the middle of it.
fn verge(works: &mut Works) {
    let plot = plot();
    let ([u0, u1], [w0, w1]) = (VERGE[0], VERGE[1]);
    let kerb = Facing::Smooth(0xb1ada2).material();
    let turf = Material::new(Vec3::new(0.1, 0.165, 0.05), 0.9, 0.0, Surface::Grass);
    let mut rng = Rng::new(0x7E26);
    const WIDE: f32 = 0.125;
    let count = ((u1 - u0) / 2.2).round() as usize;
    for k in 0..count {
        let at = |k: usize| u0 + (u1 - u0) * k as f32 / count as f32;
        // a joint between one stone and the next
        let (a, b) = (at(k), at(k + 1) - 0.012);
        let high = |w: f32| ground(0.5 * (a + b), w);
        for w in [w0, w1 - WIDE] {
            upright(works, plot, &[[a, w], [b, w], [b, w + WIDE], [a, w + WIDE]], [high(w) - 0.3, high(w) + 0.12], kerb, stuff::SLAB);
        }
        let ends = [if k == 0 { a + WIDE } else { a }, if k + 1 == count { b - WIDE } else { at(k + 1) }];
        let (from, to) = (w0 + WIDE, w1 - WIDE);
        let mut s = Sketch::new(plot);
        // it rises to the middle, so it isn't a flat stripe from across the road
        let (edge, crown, middle) = ([high(from) + 0.08, high(to) + 0.08], high(0.5 * (from + to)) + 0.2, 0.5 * (from + to));
        s.face(&[[ends[0], edge[1], to], [ends[1], edge[1], to], [ends[1], crown, middle], [ends[0], crown, middle]], turf);
        s.face(&[[ends[0], crown, middle], [ends[1], crown, middle], [ends[1], edge[0], from], [ends[0], edge[0], from]], turf);
        for _ in 0..46 {
            let (u, w) = (rng.range(ends[0], ends[1]), rng.range(from + 0.05, to - 0.05));
            let up = crown - 0.12 * ((w - middle) / (middle - from)).abs();
            let blade = Material { color: turf.color * rng.range(0.6, 1.25), surface: Surface::Foliage, ..turf };
            furniture::spray(&mut s.mesh, &mut rng, plot.at(u, up + 0.02, w), (Vec3::Y + plot.out * 0.4).normalize(), 0.09, blade);
        }
        // the pipes from the tanks stand in the north end of it
        if k > 1 {
            for _ in 0..2 {
                let (u, w, r) = (rng.range(ends[0] + 0.3, ends[1] - 0.3), middle + rng.range(-0.2, 0.2), rng.range(0.24, 0.36));
                for _ in 0..34 {
                    let way = (rng.unit_vector() + Vec3::Y * 0.5).normalize_or(Vec3::Y);
                    let shade = rng.range(0.6, 1.0) + 0.3 * way.y;
                    furniture::spray(&mut s.mesh, &mut rng, plot.at(u, crown + 0.08, w) + way * r, way, 0.15, leaves(shade));
                }
            }
        }
        let points: Vec<Vec3> = ends.iter().flat_map(|&u| [plot.at(u, edge[0], from), plot.at(u, edge[1], to), plot.at(u, crown, middle), plot.at(u, edge[0] - 0.3, from), plot.at(u, edge[1] - 0.3, to)]).collect();
        works.convex(&points, s.mesh, stuff::EARTH);
    }
    for u in [u0, u1 - 0.012 - WIDE] {
        let high = ground(u, 0.5 * (w0 + w1));
        upright(works, plot, &[[u, w0 + WIDE], [u + WIDE, w0 + WIDE], [u + WIDE, w1 - WIDE], [u, w1 - WIDE]], [high - 0.3, high + 0.12], kerb, stuff::SLAB);
    }
}

/// The hedge behind the wall, clipped at about 1.2 m (C:2573159), and one along the south side, which is a guess.
const HEDGES: [(&[(f32, f32)], f32); 3] = [(&[(657.0, 957.6), (658.7, 953.4), (661.4, 951.0)], 1.2), (&[(657.0, 957.6), (658.2, 964.0)], 1.2), (&[(660.0, 1015.6), (679.8, 1014.7)], 1.3)];

fn leaves(shade: f32) -> Material {
    Material::new(Vec3::new(0.05, 0.095, 0.035) * shade, 0.85, 0.0, Surface::Foliage)
}

/// Clipped hedge along a line, in lengths of a metre and a half.
fn hedge(works: &mut Works, line: &[(f32, f32)], tall: f32) {
    let mut rng = Rng::new((line[0].0 * 100.0) as u64);
    for two in line.windows(2) {
        let (a, b) = (Vec2::from(two[0]), Vec2::from(two[1]));
        let count = (a.distance(b) / 1.5).round().max(1.0) as usize;
        for k in 0..count {
            let at = |k: usize| a.lerp(b, k as f32 / count as f32);
            let (p, q) = (at(k), at(k + 1));
            let frame = facing(p.into(), q.into(), lie((p + q) * 0.5));
            let long = p.distance(q);
            let mut s = Sketch::new(frame);
            s.all_round([-0.05, long + 0.05], [0.0, tall - 0.08], [-0.34, 0.34], leaves(0.45));
            for _ in 0..70 {
                let (u, v, w) = (rng.range(0.0, long), rng.range(0.1, tall), rng.range(-0.36, 0.36));
                // what's inside isn't seen
                let (v, w, out) = match (rng.f32() * 3.0) as u32 {
                    0 => (tall - 0.06, w, Vec3::Y),
                    1 => (v, 0.36, frame.out),
                    _ => (v, -0.36, -frame.out),
                };
                // paler towards the top, and never quite the same
                let (way, shade) = ((out + rng.unit_vector() * 0.5).normalize_or(Vec3::Y), rng.range(0.7, 1.1) + 0.25 * v);
                furniture::spray(&mut s.mesh, &mut rng, frame.at(u, v, w), way, 0.2, leaves(shade));
            }
            works.thing(frame, [0.0, long], [-0.1, tall - 0.08], [-0.34, 0.34], s, Stuff { density: 90.0, ..stuff::PLANTER });
        }
    }
}

/// All of it as it's seen from a street off: the shop, the canopy, the pumps as posts and the two signs that stick up.
pub fn from_afar(far: &mut MeshData) {
    let plot = plot();
    let flat = |material: Material| Material { surface: Surface::Plain, ..material };
    let mut s = Sketch::new(plot);
    let glass = Material::new(Vec3::new(0.055, 0.065, 0.075), 0.12, 0.0, Surface::Plain);
    let brick = Material { color: BRICK.material().color * 1.15, ..flat(BRICK.material()) };
    for k in 0..RING.len() {
        let (frame, long) = side(k);
        let mut t = Sketch::new(frame);
        let glazed = match k {
            0 => GLAZED,
            4 => long,
            _ => 0.0,
        };
        if glazed > 0.0 {
            t.front([0.0, glazed], [-0.4, SILL], 0.0, brick);
            t.front([0.0, glazed], [SILL, HEAD], -0.1, glass);
            t.boxed([0.0, long], [HEAD, TOP + 0.08], [-0.1, 0.12], WHITE);
        }
        if glazed < long {
            t.front([glazed, long], [-0.6, if k == 0 { HEAD } else { TOP + 0.08 }], 0.0, brick);
        }
        s.append(t);
    }
    let corners: Vec<Vec3> = RING.iter().rev().map(|&(x, z)| Vec3::new(x, FLOOR + DECK[1], z)).collect();
    let up = (corners[1] - corners[0]).cross(corners[2] - corners[0]).y > 0.0;
    let corners = if up { corners } else { corners.into_iter().rev().collect() };
    s.mesh.add_polygon(&corners, Vec3::Y, Facing::Smooth(0x6a6d72).material());
    let [u, w] = CANOPY;
    s.all_round(u, [SOFFIT, CANOPY_TOP], w, WHITE);
    s.front([u[0] + 3.6, u[1]], [SOFFIT + 0.1, CANOPY_TOP - 0.14], w[1] + 0.02, RED);
    s.side(u[0] - 0.02, [SOFFIT + 0.1, CANOPY_TOP - 0.14], [w[0], w[1] - 3.6], false, RED);
    s.side(u[1] + 0.02, [SOFFIT + 0.1, CANOPY_TOP - 0.14], [w[0] + 3.6, w[1]], true, RED);
    for island in ISLANDS {
        for at in [MIDDLE - COLUMNS, MIDDLE + COLUMNS] {
            s.all_round([at - 0.17, at + 0.17], [-0.7, SOFFIT], [island - 0.17, island + 0.17], WHITE);
        }
        for at in [MIDDLE - PUMPS, MIDDLE + PUMPS] {
            s.boxed([at - 0.62, at + 0.62], [-0.5, 1.8], [island - 0.25, island + 0.25], WHITE);
        }
    }
    for (line, tall) in HEDGES {
        for two in line.windows(2) {
            let (a, b) = (Vec2::from(two[0]), Vec2::from(two[1]));
            let mut t = Sketch::new(facing(two[0], two[1], lie((a + b) * 0.5)));
            t.boxed([-0.05, a.distance(b) + 0.05], [-0.1, tall], [-0.36, 0.36], leaves(0.8));
            t.back([-0.05, a.distance(b) + 0.05], [-0.1, tall], -0.36, leaves(0.8));
            s.append(t);
        }
    }
    far.append(&s.mesh);
    for (at, half, tall, material) in [(PRICED, 0.8, 5.3, WHITE), (MAST, 0.17, 14.7, GREY)] {
        let mut s = Sketch::new(Frame { origin: Vec3::new(at.0, lie(at.into()), at.1), along: Vec3::X, out: Vec3::Z });
        s.all_round([-half, half], [0.0, tall], [-0.15, 0.15], material);
        far.append(&s.mesh);
    }
}
