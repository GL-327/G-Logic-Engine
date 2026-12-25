//! The rest of the street, on from the crash lane: a Somerset town with a closed road, houses,
//! gardens, a park, shops, and people crossing between them.

use glengine::glam::{Mat4, Quat, Vec2, Vec3};
use glengine::interior::fit_out_building;
use glengine::physics::{Body, Shape};
use glengine::render::{Material, MeshData, PointLight, Surface};
use glengine::structures::{masonry_meshes, Opening};
use glengine::*;
use std::f32::consts::{FRAC_PI_2, PI};

/// Where `--tour` looks from, and at.
pub const VIEWS: [(Vec3, Vec3); 24] = [
    (Vec3::new(9.0, 4.0, 10.0), Vec3::new(-3.0, 1.0, -4.0)),
    // the first cottage's living room, kitchen, bedroom and bathroom
    (Vec3::new(-9.9, 1.65, -4.7), Vec3::new(-7.4, 0.5, -2.6)),
    (Vec3::new(-7.6, 1.75, -5.55), Vec3::new(-10.0, 0.6, -6.7)),
    (Vec3::new(-9.9, 3.9, -4.4), Vec3::new(-7.4, 2.7, -6.4)),
    (Vec3::new(-8.6, 3.95, -3.9), Vec3::new(-6.6, 2.75, -2.5)),
    // down the high street, across the crossroads, over the park, and round the circuit
    (Vec3::new(0.0, 2.3, 10.0), Vec3::new(0.0, 1.4, 35.0)),
    (Vec3::new(-3.0, 1.7, 33.0), Vec3::new(-20.0, 1.6, 33.0)),
    (Vec3::new(1.0, 2.1, 24.0), Vec3::new(0.0, 1.2, 33.0)),
    (Vec3::new(0.0, 3.0, 58.0), Vec3::new(8.85, 2.0, 60.0)),
    (Vec3::new(-1.0, 3.0, 58.0), Vec3::new(-8.75, 2.0, 60.0)),
    (Vec3::new(4.0, 6.0, 84.5), Vec3::new(-9.35, 4.0, 84.5)),
    (Vec3::new(0.0, 5.0, 84.5), Vec3::new(8.85, 3.0, 84.5)),
    (Vec3::new(22.0, 4.0, 46.0), Vec3::new(17.0, 1.0, 46.0)),
    (Vec3::new(-29.0, 5.0, 44.0), Vec3::new(-23.0, 1.5, 50.0)),
    (Vec3::new(29.0, 5.0, 66.0), Vec3::new(20.0, 0.8, 72.0)),
    (Vec3::new(0.0, 45.0, 40.0), Vec3::new(0.0, 0.0, 40.0)),
    (Vec3::new(-3.0, 2.0, 2.5), Vec3::new(-35.0, 5.0, -18.0)),
    (Vec3::new(5.0, 2.0, 70.0), Vec3::new(40.0, 8.0, 84.0)),
    (Vec3::new(-8.0, 3.0, 103.0), Vec3::new(-8.0, 2.0, 118.0)),
    (Vec3::new(-70.0, 3.0, 138.0), Vec3::new(-47.0, 2.0, 138.0)),
    (Vec3::new(69.0, 3.0, 178.0), Vec3::new(46.0, 2.0, 178.0)),
    (Vec3::new(-70.0, 3.0, 198.0), Vec3::new(-47.0, 2.0, 198.0)),
    (Vec3::new(0.0, 62.0, 168.0), Vec3::new(0.0, 0.0, 168.0)),
    (Vec3::new(86.0, 9.0, 218.0), Vec3::new(55.0, 2.0, 205.0)),
];

/// Middle of the park, and half its size.
const PARK: Vec3 = Vec3::new(17.0, 0.0, 45.5);
const PARK_HALF: Vec2 = Vec2::new(10.0, 8.0);
const ASPHALT: Material = Material::new(Vec3::new(0.085, 0.09, 0.095), 0.96, 0.0, Surface::Asphalt);
const PATCH: Material = Material::new(Vec3::new(0.075, 0.077, 0.08), 1.0, 0.0, Surface::Asphalt);
const ROAD_LINE: Material = Material::new(Vec3::new(0.78, 0.76, 0.68), 0.9, 0.0, Surface::Plain);
const FADED_LINE: Material = Material::new(Vec3::new(0.46, 0.45, 0.41), 0.96, 0.0, Surface::Plain);
const GUTTER: Material = Material::new(Vec3::new(0.38, 0.39, 0.38), 0.92, 0.0, Surface::Stone);
const SIGN_BLUE: Material = Material::new(Vec3::new(0.06, 0.17, 0.27), 0.75, 0.0, Surface::Plain);
const PAINTED_RED: Material = Material::new(Vec3::new(0.48, 0.05, 0.035), 0.75, 0.0, Surface::Plain);
const PAINTED_WHITE: Material = Material::new(Vec3::new(0.9, 0.88, 0.78), 0.65, 0.0, Surface::Plain);
const GRANITE: Material = Material::new(Vec3::new(0.32, 0.34, 0.33), 0.92, 0.0, Surface::Stone);
const FLAGSTONE: Material = Material::new(Vec3::new(0.48, 0.48, 0.44), 0.9, 0.0, Surface::Stone);
const FIELD: Material = Material::new(Vec3::new(0.24, 0.36, 0.15), 0.96, 0.0, Surface::Grass);
const FIELD_LIGHT: Material = Material::new(Vec3::new(0.28, 0.40, 0.18), 0.96, 0.0, Surface::Grass);
const FIELD_DARK: Material = Material::new(Vec3::new(0.19, 0.30, 0.12), 0.96, 0.0, Surface::Grass);
const VILLAGE_HEDGE: Material = Material::new(Vec3::new(0.06, 0.18, 0.045), 0.96, 0.0, Surface::Foliage);
const HILL: Material = Material::new(Vec3::new(0.20, 0.32, 0.13), 0.96, 0.0, Surface::Grass);
const TREE_LINE: Material = Material::new(Vec3::new(0.08, 0.20, 0.06), 0.96, 0.0, Surface::Foliage);
const ROAD_HALF: f32 = 3.7;
/// Half the width of a kerbstone.
const KERB_HALF: f32 = 0.10;
const CIRCUIT_X: f32 = 32.0;
const CIRCUIT_SOUTH: f32 = 9.0;
const CIRCUIT_NORTH: f32 = 72.0;
const CROSSROAD: f32 = 33.0;
/// How far a road's two sides are out of level, as the tangent of the angle: enough for rain to find the gutter.
const CAMBER: f32 = 0.01;
/// Pavement slabs along the high street: middle and half width, from the road's edge to the cottage fronts.
const PAVEMENT_X: f32 = 4.75;
const PAVEMENT_HALF: f32 = 1.05;
/// The top of a pavement slab.
const PAVEMENT_TOP: f32 = 0.18;
const VILLAGE_COLUMNS: usize = 8;
const VILLAGE_ROWS: usize = 6;
const VILLAGE_START_X: f32 = -84.0;
const VILLAGE_START_Z: f32 = 118.0;
const VILLAGE_STEP_X: f32 = 23.0;
const VILLAGE_STEP_Z: f32 = 20.0;
const VILLAGE_AREA_COLUMNS: usize = 4;
const VILLAGE_AREA_ROWS: usize = 3;
const VILLAGE_AREA_COUNT: usize = VILLAGE_AREA_COLUMNS * VILLAGE_AREA_ROWS;

// Road widths, camber and town setbacks below are estimates for a compact Somerset street.

struct Walker {
    /// Made once somebody is near enough to see them: every person costs the physics most of a millisecond a frame.
    folk: Option<Folk>,
    route: Vec<Vec3>,
    next: usize,
    /// How hard they walk, 0 to 1: not everyone goes at the same speed.
    pace: f32,
    weapon: Option<ItemKind>,
    temper: Temper,
    seed: u64,
}

/// How near the camera has to come to a point on a walker's route for them to appear, m.
const WALKER_RANGE: f32 = 60.0;

pub struct Walkers {
    people: Vec<Walker>,
    village: Vec<VillageBuilding>,
    areas: Vec<VillageArea>,
}

/// Every other walker is a woman, of ANSUR II's mean height for women as the men are of near the men's, and everyone is
/// as they are until chosen otherwise.
const HER_HEIGHT: f32 = 1.63;

/// What a woman walking with `seed` wears: a blouse and trousers, a T-shirt and a skirt, or a dress, over underwear,
/// in colours of her own.
fn her_clothes(seed: u64) -> Vec<Garment> {
    const DYES: [Vec3; 6] = [Vec3::new(0.05, 0.07, 0.18), Vec3::new(0.5, 0.06, 0.05), Vec3::new(0.12, 0.28, 0.12), Vec3::new(0.66, 0.58, 0.44), Vec3::new(0.78, 0.45, 0.5), Vec3::new(0.32, 0.32, 0.33)];
    let dye = |k: u64| DYES[((seed / 2 + k * 5) % DYES.len() as u64) as usize];
    let white = Vec3::new(0.85, 0.85, 0.82);
    let mut worn = vec![Garment::new(Cut::Knickers, white, Fit::Close), Garment::new(Cut::Bra, white, Fit::Close)];
    worn.extend(match seed / 2 % 3 {
        0 => vec![Garment::new(Cut::Blouse, white, Fit::Fitted), Garment::new(Cut::Trousers, dye(0), Fit::Fitted)],
        1 => vec![Garment::new(Cut::TShirt, dye(1), Fit::Fitted), Garment::new(Cut::Skirt, dye(0), Fit::Fitted)],
        _ => vec![Garment::new(Cut::Dress, dye(2), Fit::Fitted)],
    });
    worn.push(SHOES);
    worn
}

/// Makes the walker at the `from`th point of their route, going on to the next.
/// The body someone walking has, and what they wear.
fn looks(walker: &Walker) -> (Build, Vec<Garment>) {
    match walker.seed % 6 {
        1 | 3 | 5 => (Build::WOMAN, her_clothes(walker.seed)),
        0 => (Build::FIT_MAN, vec![SHIRT, GAMBESON, SHOES]),
        4 => (Build::FIT_MAN, vec![SHIRT, HOSE, SHOES]),
        _ => (Build::FIT_MAN, vec![SHIRT, TROUSERS, SHOES]),
    }
}

fn spawn_walker(ctx: &mut Context, walker: &Walker, from: usize) -> Folk {
    let start = walker.route[from];
    let ahead = (walker.route[(from + 1) % walker.route.len()] - start).with_y(0.0);
    let facing = ahead.x.atan2(ahead.z);
    let (build, clothes) = looks(walker);
    let (tall, mass) = if walker.seed % 2 == 1 { (HER_HEIGHT, build.mass(HER_HEIGHT)) } else { (1.74, 74.0) };
    let human = spawn_built(ctx, start, facing, tall, mass, build);
    dress(ctx, human, &clothes);
    let mut folk = Folk::new(ctx, human, walker.seed);
    folk.temper = walker.temper;
    if let Some(kind) = walker.weapon {
        let item = spawn_item(ctx, kind, start + Vec3::Y * 1.1, Quat::from_rotation_y(facing));
        folk.take(ctx, item);
    }
    folk
}

/// Where the terrace stands, middle of its ground.
const TERRACE: Vec3 = Vec3::new(-23.5, 0.0, 50.0);
// Each stands with its front wall on the line of the cottages' fronts, 5.85 m from the middle of the street.
const PUB: Vec3 = Vec3::new(8.85, 0.0, 60.0);
const SHOP: Vec3 = Vec3::new(-8.75, 0.0, 60.0);
const CHURCH: Vec3 = Vec3::new(-9.35, 0.0, 84.5);
const GARAGE: Vec3 = Vec3::new(8.85, 0.0, 84.5);
/// How far a park bench's back rail is behind the middle of its seat, m.
const BENCH_BACK: f32 = 0.4;
/// Where the tower stands against the church, along the church's length.
const TOWER_OFFSET: f32 = 9.0;

/// A stone cottage's walls: 7.2 m along the street and 5.0 m deep (`COTTAGE_WIDTH` and `COTTAGE_DEPTH` in the engine).
const COTTAGE_SIZE: Vec2 = Vec2::new(7.2, 5.0);

/// The cottages either side of the high street: where, which way they face, and in what stone. Three on the west and two
/// on the east, a pair of them each side of the crossroad's gap.
fn cottages() -> [(Vec3, f32, Material); 5] {
    [(17.0, BLUE_LIAS), (25.0, HAM_STONE), (41.2, RED_SANDSTONE)]
        .map(|(z, stone)| (Vec3::new(-8.35, 0.0, z), FRAC_PI_2, stone))
        .into_iter()
        .chain([(17.0, HAM_STONE), (25.0, BLUE_LIAS)].map(|(z, stone)| (Vec3::new(8.35, 0.0, z), -FRAC_PI_2, stone)))
        .collect::<Vec<_>>()
        .try_into()
        .unwrap()
}

/// The ground a building covers, corner to corner on x and z, for keeping hedges and roads off it. `facing` is a
/// quarter turn, so a building's length runs along z when it is turned and along x when it is not.
fn footprint(base: Vec3, facing: f32, width: f32, depth: f32) -> (Vec2, Vec2) {
    let half = if facing.sin().abs() > 0.5 { Vec2::new(depth, width) } else { Vec2::new(width, depth) } * 0.5;
    let middle = Vec2::new(base.x, base.z);
    (middle - half, middle + half)
}

/// Every building and road a hedge must keep out of.
fn keep_out() -> Vec<(Vec2, Vec2)> {
    let mut ground: Vec<(Vec2, Vec2)> = cottages().iter().map(|&(at, facing, _)| footprint(at, facing, COTTAGE_SIZE.x, COTTAGE_SIZE.y)).collect();
    ground.push(footprint(TERRACE, FRAC_PI_2, 23.2, 5.4));
    ground.push(footprint(PUB, -FRAC_PI_2, 10.0, 6.0));
    ground.push(footprint(SHOP, FRAC_PI_2, 9.0, 5.8));
    ground.push(footprint(CHURCH, FRAC_PI_2, 14.0, 7.0));
    ground.push(footprint(CHURCH + Vec3::Z * TOWER_OFFSET, FRAC_PI_2, 4.0, 4.0));
    ground.push(footprint(GARAGE, -FRAC_PI_2, 9.0, 6.0));
    let inner = CIRCUIT_X - ROAD_HALF;
    ground.push((Vec2::new(-inner, CROSSROAD - ROAD_HALF), Vec2::new(inner, CROSSROAD + ROAD_HALF)));
    ground
}

/// A hedge from `from` to `to`, in the same pieces as `hedge`, that stops short of whatever is in `keep_out` instead of
/// running through it; a hedge's own width and a little more is left clear.
fn hedge_round(ctx: &mut Context, from: Vec3, to: Vec3, height: f32, seed: u64, keep_out: &[(Vec2, Vec2)]) {
    const CLEAR: f32 = 0.55;
    let length = (to - from).length();
    let dir = (to - from) / length;
    let (start, step) = (Vec2::new(from.x, from.z), Vec2::new(dir.x, dir.z));
    let mut open: Vec<(f32, f32)> = vec![(0.0, length)];
    for &(low, high) in keep_out {
        let (low, high) = (low - Vec2::splat(CLEAR), high + Vec2::splat(CLEAR));
        let (mut enter, mut leave) = (0.0f32, length);
        for axis in 0..2 {
            if step[axis].abs() < 1e-6 {
                if start[axis] < low[axis] || start[axis] > high[axis] {
                    leave = -1.0;
                }
                continue;
            }
            let (a, b) = ((low[axis] - start[axis]) / step[axis], (high[axis] - start[axis]) / step[axis]);
            enter = enter.max(a.min(b));
            leave = leave.min(a.max(b));
        }
        if enter >= leave {
            continue;
        }
        open = open.into_iter().flat_map(|(a, b)| [(a, b.min(enter)), (a.max(leave), b)]).filter(|(a, b)| b > a).collect();
    }
    for (i, (a, b)) in open.into_iter().enumerate().filter(|(_, (a, b))| b - a > 0.6) {
        hedge(ctx, from + dir * a, from + dir * b, height, seed + 10 * i as u64);
    }
}

/// Lays the pavement of one side of the high street, in slabs about a metre long between the roads that cross it.
fn pavement(ctx: &mut Context, side: f32) {
    let (south, north) = (CIRCUIT_SOUTH + ROAD_HALF, CIRCUIT_NORTH - ROAD_HALF);
    let (cross_south, cross_north) = (CROSSROAD - ROAD_HALF, CROSSROAD + ROAD_HALF);
    for (from, to) in [(south, cross_south), (cross_north, north), (north + 2.0 * ROAD_HALF, 88.0)] {
        let count = (to - from).round().max(1.0);
        let pitch = (to - from) / count;
        for k in 0..count as i32 {
            let shade = match k.rem_euclid(3) {
                0 => FLAGSTONE,
                1 => Material { color: FLAGSTONE.color * 0.92, ..FLAGSTONE },
                _ => Material { color: FLAGSTONE.color * 1.06, ..FLAGSTONE },
            };
            let z = from + (k as f32 + 0.5) * pitch;
            town_box(ctx, Vec3::new(side * PAVEMENT_X, PAVEMENT_TOP * 0.5, z), Vec3::new(PAVEMENT_HALF, PAVEMENT_TOP * 0.5, pitch * 0.5 - 0.02), Quat::IDENTITY, shade);
        }
    }
}

pub fn build(ctx: &mut Context) -> Walkers {
    fields_and_horizon(ctx);

    // cottages either side, each in its own stone and laid differently, fitted out and wired
    for (i, (at, facing, stone)) in cottages().into_iter().enumerate() {
        stone_cottage(ctx, at, facing, stone, Mortar::LIME.weathered(0.85), 20 + i as u64);
        fit_out(ctx, at, facing);
        // a walled garden behind, with a lawn and an apple tree
        let back = at.x.signum();
        let lawn = at + Vec3::X * back * 6.4;
        grass(ctx, lawn, Vec2::new(3.4, 3.8), 40 + i as u64);
        drystone_wall(ctx, lawn + Vec3::X * back * 3.8, 7.6, 1.1, FRAC_PI_2, 60 + i as u64);
        if i % 2 == 0 {
            apple_tree(ctx, lawn + Vec3::new(back, 0.0, 1.0), 4.0, 80 + i as u64);
        }
    }

    // the park: a lawn, trees round it, railings along the street and somewhere to sit and play
    grass(ctx, PARK, PARK_HALF, 3);
    let edge = PARK.x - PARK_HALF.x - 0.1;
    iron_railings(ctx, Vec3::new(edge, 0.0, PARK.z - 7.5), Vec3::new(edge, 0.0, PARK.z - 1.5));
    iron_railings(ctx, Vec3::new(edge, 0.0, PARK.z + 1.5), Vec3::new(edge, 0.0, PARK.z + 7.5));
    type Tree = fn(&mut Context, Vec3, f32, u64) -> Vec<ObjectId>;
    let trees: [(Tree, f32, f32, f32); 5] =
        [(oak_tree, 7.0, 5.5, 9.0), (beech_tree, -7.0, 5.5, 10.0), (silver_birch, 7.0, -5.0, 8.0), (oak_tree, 0.0, 6.5, 8.0), (silver_birch, -7.0, -5.5, 7.0)];
    for (i, (tree, x, z, height)) in trees.into_iter().enumerate() {
        tree(ctx, PARK + Vec3::new(x, 0.0, z), height, 100 + i as u64);
    }
    hedge_round(ctx, PARK + Vec3::new(-PARK_HALF.x, 0.0, PARK_HALF.y + 0.45), PARK + Vec3::new(PARK_HALF.x, 0.0, PARK_HALF.y + 0.45), 1.4, 9, &keep_out());
    swing_set(ctx, PARK + Vec3::new(3.0, 0.0, -2.5), 0.0);
    slide(ctx, PARK + Vec3::new(-3.0, 0.0, -3.5), FRAC_PI_2);
    picnic_table(ctx, PARK + Vec3::new(-4.0, 0.0, 2.5), 0.3);
    for (x, z, facing) in [(4.5, 2.5, PI), (-8.0, 0.0, FRAC_PI_2)] {
        park_bench(ctx, PARK + Vec3::new(x, 0.0, z), facing);
    }

    // along the pavements: lamps, bins, a post box, cars at the kerb
    let curb = PAVEMENT_X + 0.65;
    for (i, z) in [16.0, 28.0, 41.0, 63.0].into_iter().enumerate() {
        let x = if i % 2 == 0 { -curb } else { curb };
        let (_, lamp) = lamp_post(ctx, Vec3::new(x, PAVEMENT_TOP, z), -x.signum() * FRAC_PI_2);
        ctx.lights.push(PointLight { position: lamp - Vec3::Y * 0.15, radius: 11.0, color: Vec3::new(1.0, 0.84, 0.6), intensity: 20.0 });
        litter_bin(ctx, Vec3::new(x, PAVEMENT_TOP, z + 2.0), 0.0);
    }
    post_box(ctx, Vec3::new(-curb, PAVEMENT_TOP, 20.0), FRAC_PI_2);
    spawn_car(ctx, on_road(Vec3::new(-2.2, 0.0, 22.0)), 0.0, 0.0);
    spawn_car(ctx, on_road(Vec3::new(2.2, 0.0, 17.0)), PI, 0.0);

    town_roads(ctx);
    town_buildings(ctx);
    town_furniture(ctx);
    let (village, areas) = village(ctx);

    // Most go unarmed; a few carry a blade, a tool or a gun. The high street's go along its pavements, the others
    // by the roads and round the park, so nobody has to cross another's way for long.
    let tool = |i: usize| Some(ItemKind::Tool(&HAND_TOOLS[i]));
    let gun = |i: usize| Some(ItemKind::Gun(&GUNS[i]));
    let high = |x: f32, from: f32, to: f32| vec![Vec3::new(x, 0.18, from), Vec3::new(x, 0.18, to)];
    let across = |z: f32, from: f32, to: f32| vec![Vec3::new(from, 0.05, z), Vec3::new(to, 0.05, z)];
    let down = |x: f32, from: f32, to: f32| vec![Vec3::new(x, 0.05, from), Vec3::new(x, 0.05, to)];
    let specs: [(Vec<Vec3>, Option<ItemKind>, Temper); 18] = [
        (high(-4.2, 13.5, 46.0), None, Temper::Wary),
        (high(4.2, 46.0, 13.5), gun(1), Temper::Wary),
        (high(-4.2, 50.0, 88.0), tool(4), Temper::Bold),
        (high(4.2, 88.0, 50.0), None, Temper::Timid),
        (across(6.6, -26.0, 26.0), None, Temper::Wary),
        (across(70.0, 26.0, -26.0), None, Temper::Timid),
        (vec![Vec3::new(12.0, 0.02, 41.0), Vec3::new(22.0, 0.02, 41.0), Vec3::new(22.0, 0.02, 50.0), Vec3::new(12.0, 0.02, 50.0)], tool(8), Temper::Wary),
        (vec![Vec3::new(22.0, 0.02, 50.0), Vec3::new(12.0, 0.02, 50.0), Vec3::new(12.0, 0.02, 41.0), Vec3::new(22.0, 0.02, 41.0)], None, Temper::Timid),
        (vec![Vec3::new(4.2, 0.18, 54.0), Vec3::new(-4.2, 0.18, 66.0), Vec3::new(-4.2, 0.18, 80.0), Vec3::new(4.2, 0.18, 66.0)], gun(7), Temper::Bold),
        (vec![Vec3::new(-4.2, 0.18, 46.0), Vec3::new(4.2, 0.18, 46.0)], None, Temper::Wary),
        (across(127.0, -64.0, 64.0), gun(2), Temper::Wary),
        (across(149.0, 64.0, -64.0), None, Temper::Timid),
        (across(167.0, -64.0, 64.0), tool(1), Temper::Bold),
        (across(189.0, 64.0, -64.0), None, Temper::Wary),
        (down(-27.5, 112.0, 198.0), None, Temper::Timid),
        (down(20.5, 198.0, 112.0), None, Temper::Wary),
        (down(-48.5, 112.0, 200.0), gun(0), Temper::Wary),
        (down(66.5, 200.0, 112.0), None, Temper::Wary),
    ];
    let walkers = specs
        .into_iter()
        .enumerate()
        .map(|(i, (route, weapon, temper))| {
            let seed = 6000 + i as u64;
            Walker { folk: None, route, next: 1, pace: 0.6 + 0.05 * (seed % 5) as f32, weapon, temper, seed }
        })
        .collect();
    // the women's body and each of their outfits are made while the town is still being walked into, so no woman
    // stalls the game appearing (an outfit's pattern doesn't go by its colours)
    for outfit in 0..3 {
        prepare(Build::WOMAN, &her_clothes(2 * outfit + 1));
    }
    for clothes in [[SHIRT, GAMBESON, SHOES], [SHIRT, HOSE, SHOES], [SHIRT, TROUSERS, SHOES]] {
        prepare(Build::FIT_MAN, &clothes);
    }

    Walkers { people: walkers, village, areas }
}

impl Walkers {
    /// Patrols each NPC along their 2D waypoint route and manages village building wake/sleep.
    pub fn update(&mut self, ctx: &mut Context, dt: f32) {
        let camera = ctx.camera.position;
        let mut appeared = false;
        let others: Vec<Vec3> = self.people.iter().filter_map(|w| w.folk.as_ref()?.position(ctx)).collect();
        for walker in &mut self.people {
            let Some(folk) = &mut walker.folk else {
                // one a frame, at a point of their route near enough to matter, not in front of anyone's nose and not
                // on top of somebody
                let here = |p: &Vec3| (25.0..WALKER_RANGE).contains(&(*p - camera).with_y(0.0).length()) && others.iter().all(|o| o.distance(*p) > 3.0);
                let made = || {
                    let (build, clothes) = looks(walker);
                    ready(ctx, &build, &clothes)
                };
                if let Some(from) = walker.route.iter().position(here).filter(|_| !appeared && made()) {
                    walker.folk = Some(spawn_walker(ctx, walker, from));
                    walker.next = (from + 1) % walker.route.len();
                    appeared = true;
                }
                continue;
            };
            let Some(at) = folk.position(ctx) else { continue };
            let target = walker.route[walker.next];
            let mut delta = (target - at).with_y(0.0);
            if delta.length_squared() < 1.44 {
                walker.next = (walker.next + 1) % walker.route.len();
                delta = (walker.route[walker.next] - at).with_y(0.0);
            }
            folk.update(ctx, delta.normalize_or_zero() * walker.pace, dt);
        }
        let mut can_wake = true;
        for building in &mut self.village {
            building.update(ctx, dt, &mut can_wake);
        }
        self.rebuild_areas(ctx);
    }

    fn rebuild_areas(&mut self, ctx: &mut Context) {
        for area in &mut self.areas {
            let dirty = area.draw.is_some_and(|id| ctx.objects.get(id).is_none())
                || area.draw_glass.is_some_and(|id| ctx.objects.get(id).is_none())
                || area.buildings.iter().any(|&i| self.village[i].active.is_none() && self.village[i].draw.is_none());
            if !dirty {
                continue;
            }
            if let Some(draw) = area.draw.take() {
                ctx.despawn(draw);
            }
            if let Some(draw_glass) = area.draw_glass.take() {
                ctx.despawn(draw_glass);
            }
            let mut opaque = MeshData::default();
            let mut glass = MeshData::default();
            for &index in &area.buildings {
                let building = &self.village[index];
                if building.active.is_some() {
                    continue;
                }
                opaque.append(&building.cached_opaque);
                glass.append(&building.cached_glass);
            }
            let draw = (!opaque.vertices.is_empty()).then(|| ctx.spawn_mesh(&opaque, Mat4::IDENTITY));
            let draw_glass = (!glass.vertices.is_empty()).then(|| ctx.spawn_mesh(&glass, Mat4::IDENTITY));
            area.draw = draw;
            area.draw_glass = draw_glass;
            for &index in &area.buildings {
                if self.village[index].active.is_none() {
                    self.village[index].draw = area.draw;
                }
            }
        }
    }
}

fn town_box(ctx: &mut Context, at: Vec3, half: Vec3, turn: Quat, material: Material) -> ObjectId {
    ctx.spawn(Body::new_static(Shape::cuboid(half)).with_position(at).with_rotation(turn), material)
}

#[derive(Clone, Copy)]
enum VillageKind {
    House,
    Semi,
    Terrace,
    Farmhouse,
    Barn,
    Hall,
    Chapel,
    Church,
    Pub,
    Garage,
}

impl VillageKind {
    fn interior_kind(self) -> u8 {
        match self {
            VillageKind::House | VillageKind::Semi | VillageKind::Terrace | VillageKind::Farmhouse => 0,
            VillageKind::Pub => 1,
            VillageKind::Hall | VillageKind::Chapel | VillageKind::Church => 2,
            VillageKind::Barn | VillageKind::Garage => 3,
        }
    }
}

struct VillageBuilding {
    base: Vec3,
    facing: f32,
    kind: VillageKind,
    seed: u64,
    draw: Option<ObjectId>,
    wall: Option<ObjectId>,
    active: Option<Vec<ObjectId>>,
    interior: Vec<ObjectId>,
    cached_opaque: MeshData,
    cached_glass: MeshData,
    quiet: f32,
}

struct VillageArea {
    buildings: Vec<usize>,
    draw: Option<ObjectId>,
    draw_glass: Option<ObjectId>,
}

// Estimated disturbance radius for cars, people, bullets and blasts.
const VILLAGE_WAKE_RADIUS: f32 = 15.0;

impl VillageBuilding {
    fn update(&mut self, ctx: &mut Context, dt: f32, can_wake: &mut bool) {
        let broken = self.wall.is_some_and(|id| ctx.objects.get(id).is_none());
        let cam_dist2 = (ctx.camera.position - self.base).length_squared();
        let cam_near = cam_dist2 < VILLAGE_WAKE_RADIUS * VILLAGE_WAKE_RADIUS;
        let mut body_near = false;
        if !broken && !cam_near {
            let ext = Vec3::new(VILLAGE_WAKE_RADIUS, 12.0, VILLAGE_WAKE_RADIUS);
            ctx.world.query_aabb(self.base - ext.with_y(1.0), self.base + ext, |h| {
                if body_near {
                    return;
                }
                if let Some(b) = ctx.world.body(h) {
                    if b.is_dynamic()
                        && !b.is_sleeping()
                        && (cam_dist2 < 60.0 * 60.0 || self.active.is_some() || b.linear_velocity.length_squared() > 9.0)
                        && b.position.distance_squared(self.base) < VILLAGE_WAKE_RADIUS * VILLAGE_WAKE_RADIUS
                    {
                        body_near = true;
                    }
                }
            });
        }
        let near = broken || cam_near || body_near || ctx.disturbance_near(self.base, VILLAGE_WAKE_RADIUS);
        if self.active.is_none() {
            if near && *can_wake {
                *can_wake = false;
                if let Some(draw) = self.draw.take() {
                    ctx.despawn(draw);
                }
                if let Some(wall) = self.wall.take() {
                    ctx.despawn(wall);
                }
                let plan = village_plan(self.kind);
                self.active = Some(masonry_building(ctx, self.base, self.facing, &plan, self.seed));
                self.interior = fit_out_building(ctx, self.base, self.facing, plan.width, plan.depth, plan.eaves, plan.storeys, self.kind.interior_kind());
            }
            return;
        }
        if near {
            self.quiet = 0.0;
            return;
        }
        let can_sleep = self.active.as_ref().is_some_and(|ids| {
            ids.iter().chain(&self.interior).all(|id| {
                ctx.objects
                    .get(*id)
                    .and_then(|object| object.body)
                    .and_then(|body| ctx.world.body(body))
                    .is_none_or(|body| !body.is_dynamic() || body.is_sleeping())
            })
        });
        self.quiet = if can_sleep { self.quiet + dt } else { 0.0 };
        if self.quiet < 30.0 {
            return;
        }
        let ids = self.active.take().unwrap();
        for id in ids {
            ctx.despawn(id);
        }
        for id in self.interior.drain(..) {
            ctx.despawn(id);
        }
        let wall = dormant_collision(ctx, self.base, self.facing, self.kind);
        self.draw = None;
        self.wall = Some(wall);
        self.quiet = 0.0;
    }
}

fn village_plan(kind: VillageKind) -> Plan {
    let (width, depth, storeys, eaves, roof_pitch, openings_per_wall, stone, mortar, gable_ends_stone, stone_span) = match kind {
        VillageKind::House => (8.0, 6.0, 2, 4.8, 38.0, [3, 2, 0, 0], HAM_STONE, Mortar::LIME, true, Vec2::new(0.35, 0.55)),
        VillageKind::Semi => (11.0, 6.5, 2, 5.0, 36.0, [4, 3, 0, 0], BLUE_LIAS, Mortar::LIME, true, Vec2::new(0.38, 0.58)),
        VillageKind::Terrace => (16.0, 5.5, 2, 5.0, 34.0, [5, 4, 0, 0], BRICK, Mortar::CEMENT, true, Vec2::new(0.42, 0.58)),
        VillageKind::Farmhouse => (12.0, 7.0, 2, 5.2, 40.0, [4, 3, 0, 0], HAM_STONE, Mortar::LIME.weathered(0.85), true, Vec2::new(0.4, 0.6)),
        VillageKind::Barn => (15.0, 8.0, 1, 4.2, 25.0, [2, 2, 0, 0], RED_SANDSTONE, Mortar::LIME, true, Vec2::new(0.55, 0.7)),
        VillageKind::Hall => (16.0, 8.0, 2, 5.5, 35.0, [5, 4, 2, 2], HAM_STONE, Mortar::LIME, true, Vec2::new(0.45, 0.62)),
        VillageKind::Chapel => (11.0, 8.0, 2, 5.5, 50.0, [3, 3, 2, 2], BLUE_LIAS, Mortar::LIME.weathered(0.9), true, Vec2::new(0.45, 0.62)),
        VillageKind::Church => (14.0, 8.0, 2, 8.5, 50.0, [3, 3, 2, 2], BLUE_LIAS, Mortar::LIME, true, Vec2::new(0.5, 0.65)),
        VillageKind::Pub => (10.0, 6.5, 2, 5.7, 34.0, [4, 3, 0, 0], RED_SANDSTONE, Mortar::LIME.weathered(0.8), true, Vec2::new(0.4, 0.58)),
        VillageKind::Garage => (9.0, 6.0, 1, 4.2, 12.0, [2, 2, 0, 0], RED_SANDSTONE, Mortar::CEMENT, false, Vec2::new(0.45, 0.62)),
    };
    Plan { width, depth, storeys, eaves, roof_pitch, openings_per_wall, openings: std::array::from_fn(|_| Vec::new()), stone, mortar, gable_ends_stone, stone_span }
}

fn dormant_meshes(kind: VillageKind, seed: u64) -> (MeshData, MeshData) {
    masonry_meshes(&village_plan(kind), seed)
}

fn dormant_collision(ctx: &mut Context, base: Vec3, facing: f32, kind: VillageKind) -> ObjectId {
    let plan = village_plan(kind);
    let turn = Quat::from_rotation_y(facing);
    // Estimate: one proxy is enough to wake the building and lets a 15 m/s car break stone before it is rebuilt.
    let body = Body::new_static(Shape::cuboid(Vec3::new(plan.width * 0.5, plan.eaves * 0.5, plan.depth * 0.5)))
        .with_position(base + Vec3::Y * plan.eaves * 0.5)
        .with_rotation(turn)
        .with_friction(0.8);
    let wall = ctx.spawn_destructible(
        body,
        plan.stone,
        Destructible {
            inner: plan.stone.broken(),
            toughness: 12_000.0,
            failure: Failure::Crumble { pieces: 24 },
            min_volume: 0.02,
            strength: 3.0e6,
            grain: Grain::Bedded,
        },
    );
    ctx.set_look(wall, &MeshData::default());
    wall
}

fn village_box(mesh: &mut MeshData, at: Vec3, half: Vec3, material: Material) {
    let part = MeshData::cuboid(half, material);
    let mut part = part;
    for vertex in &mut part.vertices {
        vertex.position = (Vec3::from(vertex.position) + at).to_array();
        vertex.rest = vertex.position;
    }
    mesh.append(&part);
}

fn append_village_mesh(mesh: &mut MeshData, part: &MeshData, at: Vec3, turn: Quat) {
    let mut part = part.clone();
    for vertex in &mut part.vertices {
        vertex.position = (turn * Vec3::from(vertex.position) + at).to_array();
        vertex.normal = (turn * Vec3::from(vertex.normal)).to_array();
        vertex.rest = vertex.position;
    }
    mesh.append(&part);
}

fn village(ctx: &mut Context) -> (Vec<VillageBuilding>, Vec<VillageArea>) {
    let x_min = VILLAGE_START_X - 16.0;
    let x_max = VILLAGE_START_X + (VILLAGE_COLUMNS - 1) as f32 * VILLAGE_STEP_X + 16.0;
    let z_min = VILLAGE_START_Z - 14.0;
    let z_max = VILLAGE_START_Z + (VILLAGE_ROWS - 1) as f32 * VILLAGE_STEP_Z + 14.0;
    let mut roads = MeshData::default();
    let column_x = |column: usize| VILLAGE_START_X - VILLAGE_STEP_X * 0.5 + column as f32 * VILLAGE_STEP_X;
    let road_half = 2.1;
    for row in 0..=VILLAGE_ROWS {
        let z = VILLAGE_START_Z - VILLAGE_STEP_Z * 0.5 + row as f32 * VILLAGE_STEP_Z;
        // the streets across run between the streets down, so no two roads share any ground
        let mut from = x_min;
        for column in 0..=VILLAGE_COLUMNS {
            let to = column_x(column) - road_half;
            road_piece(ctx, Vec3::new((from + to) * 0.5, 0.0, z), Vec3::new((to - from) * 0.5, 0.04, road_half), 0.0);
            from = column_x(column) + road_half;
        }
        road_piece(ctx, Vec3::new((from + x_max) * 0.5, 0.0, z), Vec3::new((x_max - from) * 0.5, 0.04, road_half), 0.0);
        village_box(&mut roads, Vec3::new((x_min + x_max) * 0.5, 0.105, z - 2.55), Vec3::new((x_max - x_min) * 0.5, 0.025, 0.32), FLAGSTONE);
        village_box(&mut roads, Vec3::new((x_min + x_max) * 0.5, 0.105, z + 2.55), Vec3::new((x_max - x_min) * 0.5, 0.025, 0.32), FLAGSTONE);
    }
    for column in 0..=VILLAGE_COLUMNS {
        let x = column_x(column);
        road_piece(ctx, Vec3::new(x, 0.0, (z_min + z_max) * 0.5), Vec3::new(road_half, 0.04, (z_max - z_min) * 0.5), 0.0);
        village_box(&mut roads, Vec3::new(x - 2.55, 0.105, (z_min + z_max) * 0.5), Vec3::new(0.32, 0.025, (z_max - z_min) * 0.5), FLAGSTONE);
        village_box(&mut roads, Vec3::new(x + 2.55, 0.105, (z_min + z_max) * 0.5), Vec3::new(0.32, 0.025, (z_max - z_min) * 0.5), FLAGSTONE);
    }
    let mut ground = MeshData::default();
    for x in (x_min as i32 - 20..x_max as i32 + 20).step_by(10) {
        for z in (z_min as i32 - 20..z_max as i32 + 20).step_by(10) {
            let material = match (x / 10 + z / 10).rem_euclid(5) {
                0 => FIELD_DARK,
                1 => FIELD_LIGHT,
                _ => FIELD,
            };
            ground.add_polygon(&[
                Vec3::new(x as f32, 0.006, z as f32), Vec3::new(x as f32, 0.006, z as f32 + 10.0),
                Vec3::new(x as f32 + 10.0, 0.006, z as f32 + 10.0), Vec3::new(x as f32 + 10.0, 0.006, z as f32),
            ], Vec3::Y, material);
        }
    }
    ground.append(&roads);
    let mut buildings = Vec::with_capacity(VILLAGE_COLUMNS * VILLAGE_ROWS);
    let mut area_opaques: Vec<MeshData> = (0..VILLAGE_AREA_COUNT).map(|_| MeshData::default()).collect();
    let mut area_glasses: Vec<MeshData> = (0..VILLAGE_AREA_COUNT).map(|_| MeshData::default()).collect();
    let mut area_buildings: Vec<Vec<usize>> = (0..VILLAGE_AREA_COUNT).map(|_| Vec::new()).collect();
    for row in 0..VILLAGE_ROWS {
        for column in 0..VILLAGE_COLUMNS {
            let x = VILLAGE_START_X + column as f32 * VILLAGE_STEP_X;
            let z = VILLAGE_START_Z + row as f32 * VILLAGE_STEP_Z;
            let kind = match (column, row) {
                (3, 0) => VillageKind::Chapel,
                (4, 1) => VillageKind::Hall,
                (2, 2) => VillageKind::Hall,
                (6, 3) => VillageKind::Pub,
                (1, 4) => VillageKind::Garage,
                (6, 5) => VillageKind::Church,
                (0, 5) | (7, 5) => VillageKind::Farmhouse,
                (_, 4..=5) => VillageKind::Barn,
                (column, _) if column % 3 == 0 => VillageKind::Semi,
                (column, _) if column % 5 == 0 => VillageKind::Terrace,
                _ => VillageKind::House,
            };
            let plan = village_plan(kind);
            let facing = if row % 2 == 0 { 0.0 } else { PI };
            let seed = 4000 + (row * VILLAGE_COLUMNS + column) as u64;
            let area = (row / (VILLAGE_ROWS / VILLAGE_AREA_ROWS)) * VILLAGE_AREA_COLUMNS + column / (VILLAGE_COLUMNS / VILLAGE_AREA_COLUMNS);
            let base = Vec3::new(x, 0.0, z);
            let wall = dormant_collision(ctx, base, facing, kind);
            let index = buildings.len();
            let turn = Quat::from_rotation_y(facing);
            let (local_opaque, local_glass) = dormant_meshes(kind, seed);
            let mut cached_opaque = MeshData::default();
            let mut cached_glass = MeshData::default();
            append_village_mesh(&mut cached_opaque, &local_opaque, base, turn);
            append_village_mesh(&mut cached_glass, &local_glass, base, turn);
            area_opaques[area].append(&cached_opaque);
            area_glasses[area].append(&cached_glass);
            area_buildings[area].push(index);
            buildings.push(VillageBuilding {
                base,
                facing,
                kind,
                seed,
                draw: None,
                wall: Some(wall),
                active: None,
                interior: Vec::new(),
                cached_opaque,
                cached_glass,
                quiet: 0.0,
            });
            let back = if facing == 0.0 { -1.0 } else { 1.0 };
            let garden = Vec3::new(x, 0.012, z + back * 6.6);
            village_box(&mut ground, garden, Vec3::new(plan.width * 0.44, 0.012, 2.7), FIELD_LIGHT);
            village_box(&mut ground, garden + Vec3::X * (plan.width * 0.44 + 0.3), Vec3::new(0.08, 0.6, 0.08), VILLAGE_HEDGE);
            village_box(&mut ground, garden - Vec3::X * (plan.width * 0.44 + 0.3), Vec3::new(0.08, 0.6, 0.08), VILLAGE_HEDGE);
            village_box(&mut ground, garden + Vec3::Z * back * 2.7, Vec3::new(plan.width * 0.44 + 0.3, 0.6, 0.08), VILLAGE_HEDGE);
            if matches!(kind, VillageKind::Farmhouse | VillageKind::Barn) {
                village_box(&mut ground, Vec3::new(x + plan.width * 0.9, 0.015, z), Vec3::new(4.5, 0.012, 6.5), FIELD_DARK);
            }
        }
    }
    ctx.spawn_mesh(&ground, Mat4::IDENTITY);
    for (i, (x, z)) in [
        (x_min - 8.0, z_min - 8.0), (x_max + 8.0, z_min - 8.0), (x_min - 8.0, z_max + 8.0),
        (x_max + 8.0, z_max + 8.0), (-12.0, z_min - 8.0), (112.0, z_max + 8.0),
    ].into_iter().enumerate() {
        apple_tree(ctx, Vec3::new(x, 0.0, z), 5.0, 900 + i as u64);
    }
    let mut field = MeshData::default();
    field.add_polygon(&[
        Vec3::new(x_min - 55.0, 0.005, z_min - 55.0), Vec3::new(x_min - 55.0, 0.005, z_max + 55.0),
        Vec3::new(x_max + 55.0, 0.005, z_max + 55.0), Vec3::new(x_max + 55.0, 0.005, z_min - 55.0),
    ], Vec3::Y, FIELD);
    ctx.spawn_mesh(&field, Mat4::IDENTITY);
    let mut boundary = MeshData::default();
    for z in [z_min - 18.0, z_max + 18.0] {
        village_box(&mut boundary, Vec3::new((x_min + x_max) * 0.5, 0.7, z), Vec3::new((x_max - x_min) * 0.5 + 35.0, 0.7, 0.45), VILLAGE_HEDGE);
    }
    ctx.spawn_mesh(&boundary, Mat4::IDENTITY);
    let mut areas = Vec::with_capacity(VILLAGE_AREA_COUNT);
    for (area, (opaque, glass)) in area_opaques.into_iter().zip(area_glasses).enumerate() {
        let draw = (!opaque.vertices.is_empty()).then(|| ctx.spawn_mesh(&opaque, Mat4::IDENTITY));
        let draw_glass = (!glass.vertices.is_empty()).then(|| ctx.spawn_mesh(&glass, Mat4::IDENTITY));
        for &index in &area_buildings[area] {
            buildings[index].draw = draw;
        }
        areas.push(VillageArea { buildings: area_buildings[area].clone(), draw, draw_glass });
    }
    (buildings, areas)
}

/// A slab of road: `half` is its size along the world's axes, the long way is the way it runs, and `camber` tilts
/// the side at greater x (or z, for a road that runs along x) up by that much.
fn road_piece(ctx: &mut Context, at: Vec3, half: Vec3, camber: f32) {
    let turn = if half.x > half.z { Quat::from_rotation_x(-camber.atan()) } else { Quat::from_rotation_z(camber.atan()) };
    let body = Body::new_static(Shape::cuboid(half)).with_position(at).with_rotation(turn).with_friction(0.78).with_top_contacts_only();
    ctx.spawn_road_surface(body, 0.78, 0.08);
    let mut mesh = MeshData::cuboid(half, ASPHALT);
    for vertex in &mut mesh.vertices {
        vertex.position = (turn * Vec3::from(vertex.position) + at).to_array();
        vertex.normal = (turn * Vec3::from(vertex.normal)).to_array();
        vertex.rest = vertex.position;
    }
    ctx.spawn_mesh(&mesh, Mat4::IDENTITY);
}

/// The top of the high street under `at`, which is on it: its crown is 0.04 up and it falls away to the west.
fn on_road(at: Vec3) -> Vec3 {
    at.with_y(0.04 + at.x * CAMBER)
}

fn road_mark(ctx: &mut Context, at: Vec3, half: Vec3, turn: Quat, material: Material) {
    let mut mesh = MeshData::cuboid(half, material);
    for vertex in &mut mesh.vertices {
        vertex.position = (turn * Vec3::from(vertex.position) + at).to_array();
        vertex.normal = (turn * Vec3::from(vertex.normal)).to_array();
        vertex.rest = vertex.position;
    }
    ctx.spawn_mesh(&mesh, Mat4::IDENTITY);
}

/// A kerb along a road's edge, in stones a metre long, from `from` to `to` along `axis`, laid on the outside of
/// `edge` (`outward` is 1 or -1) with a gap wherever there is a dropped crossing.
fn kerb_line(ctx: &mut Context, axis: Vec3, from: f32, to: f32, edge: f32, outward: f32, drops: &[(f32, f32)]) {
    let fixed = edge + outward * KERB_HALF;
    for (start, end) in kerb_segments(from, to, drops) {
        let middle = (start + end) * 0.5;
        let along = (end - start) * 0.5;
        let (half, position) = if axis.x.abs() > 0.0 {
            (Vec3::new(along, 0.0625, KERB_HALF), Vec3::new(middle, 0.0625, fixed))
        } else {
            (Vec3::new(KERB_HALF, 0.0625, along), Vec3::new(fixed, 0.0625, middle))
        };
        town_box(ctx, position, half, Quat::IDENTITY, GRANITE);
    }
}

/// The stretches of a kerb from `from` to `to`, none longer than a metre, with `drops` left out.
fn kerb_segments(from: f32, to: f32, drops: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut stretches = vec![(from, to)];
    for &(a, b) in drops {
        stretches = stretches.into_iter().flat_map(|(s, e)| [(s, e.min(a)), (s.max(b), e)]).filter(|(s, e)| e - s > 0.01).collect();
    }
    let mut spans = Vec::new();
    for (start, end) in stretches {
        let count = (end - start).ceil().max(1.0);
        let step = (end - start) / count;
        spans.extend((0..count as usize).map(|k| (start + k as f32 * step, start + (k + 1) as f32 * step)));
    }
    spans
}

fn town_roads(ctx: &mut Context) {
    // Nothing overlaps: the ring's south and north sides run the full width, its east and west sides and the high street fill in
    // between them, and the crossroad fills in between the high street's two halves.
    let side = CIRCUIT_X + ROAD_HALF;
    let (south, north) = (CIRCUIT_SOUTH + ROAD_HALF, CIRCUIT_NORTH - ROAD_HALF);
    let (cross_south, cross_north) = (CROSSROAD - ROAD_HALF, CROSSROAD + ROAD_HALF);
    let inner = CIRCUIT_X - ROAD_HALF;
    // a gutter on the outer edge of each side of the ring
    road_piece(ctx, Vec3::new(0.0, 0.0, CIRCUIT_SOUTH), Vec3::new(side, 0.04, ROAD_HALF), CAMBER);
    road_piece(ctx, Vec3::new(0.0, 0.0, CIRCUIT_NORTH), Vec3::new(side, 0.04, ROAD_HALF), -CAMBER);
    for (x, camber) in [(-CIRCUIT_X, CAMBER), (CIRCUIT_X, -CAMBER)] {
        road_piece(ctx, Vec3::new(x, 0.0, (south + north) * 0.5), Vec3::new(ROAD_HALF, 0.04, (north - south) * 0.5), camber);
    }
    road_piece(ctx, Vec3::new(0.0, 0.0, CROSSROAD), Vec3::new(inner, 0.04, ROAD_HALF), 0.0);
    for (from, to) in [(south, cross_south), (cross_north, north), (CIRCUIT_NORTH + ROAD_HALF, 92.0)] {
        road_piece(ctx, Vec3::new(0.0, 0.0, (from + to) * 0.5), Vec3::new(ROAD_HALF, 0.04, (to - from) * 0.5), CAMBER);
    }
    // the lane running out of the street's far end, and the roads out of the ring to the villages
    road_piece(ctx, Vec3::new(0.0, 0.0, -18.5), Vec3::new(2.0, 0.04, 10.5), 0.0);
    let spur_half = (62.0 - side) * 0.5;
    for x in [-(side + spur_half), side + spur_half] {
        road_piece(ctx, Vec3::new(x, 0.0, 40.0), Vec3::new(spur_half, 0.04, 2.0), 0.0);
    }

    // kerbs on the outside of the ring and along the inside of it, dropped where a road leaves it
    let drop_high_street = (-(ROAD_HALF + 2.0 * PAVEMENT_HALF), ROAD_HALF + 2.0 * PAVEMENT_HALF);
    for x in [-side, side] {
        kerb_line(ctx, Vec3::Z, CIRCUIT_SOUTH - ROAD_HALF, CIRCUIT_NORTH + ROAD_HALF, x, x.signum(), &[(38.0, 42.0)]);
    }
    for x in [-inner, inner] {
        kerb_line(ctx, Vec3::Z, south, north, x, -x.signum(), &[(cross_south, cross_north)]);
    }
    for (z, outward) in [(CIRCUIT_SOUTH - ROAD_HALF, -1.0), (CIRCUIT_NORTH + ROAD_HALF, 1.0)] {
        kerb_line(ctx, Vec3::X, -side - KERB_HALF * 2.0, side + KERB_HALF * 2.0, z, outward, &[drop_high_street]);
    }
    for (z, outward) in [(south, 1.0), (north, -1.0)] {
        kerb_line(ctx, Vec3::X, -inner + 2.0 * KERB_HALF, inner - 2.0 * KERB_HALF, z, outward, &[drop_high_street]);
    }
    pavement(ctx, -1.0);
    pavement(ctx, 1.0);

    for z in [14.5, 19.5, 24.5, 40.0, 46.0, 52.0, 58.0, 64.0] {
        let at = on_road(Vec3::new(0.0, 0.052, z)).with_y(0.052);
        road_mark(ctx, at, Vec3::new(0.075, 0.012, 1.05), Quat::IDENTITY, ROAD_LINE);
    }
    for x in [-25.0, -17.0, -9.0, 9.0, 17.0, 25.0] {
        road_mark(ctx, Vec3::new(x, 0.052, CROSSROAD), Vec3::new(1.05, 0.012, 0.075), Quat::IDENTITY, FADED_LINE);
    }
    for k in 0..3 {
        let offset = ROAD_HALF + 1.0 + 0.45 * k as f32;
        for z in [CROSSROAD - offset, CROSSROAD + offset] {
            road_mark(ctx, Vec3::new(0.0, 0.052, z), Vec3::new(2.6, 0.012, 0.10), Quat::IDENTITY, ROAD_LINE);
        }
    }
    for (x, z, w, d) in [(-1.2, 19.0, 0.55, 1.5), (1.5, 45.0, 0.8, 1.1), (-1.0, 61.0, 0.5, 1.8)] {
        town_box(ctx, Vec3::new(x, 0.052 + x * CAMBER, z), Vec3::new(w, 0.012, d), Quat::from_rotation_z(CAMBER.atan()) * Quat::from_rotation_y(0.12), PATCH);
    }
    for (x, z) in [(-CIRCUIT_X, 18.0), (-CIRCUIT_X, 50.0), (CIRCUIT_X, 18.0), (CIRCUIT_X, 50.0), (-12.0, CROSSROAD), (12.0, CROSSROAD)] {
        town_box(ctx, Vec3::new(x, 0.055, z), Vec3::new(0.32, 0.015, 0.22), Quat::IDENTITY, Material::STEEL);
        town_box(ctx, Vec3::new(x, 0.085, z), Vec3::new(0.03, 0.015, 0.17), Quat::IDENTITY, PATCH);
    }
    // raised bands of stone setts across the high street on each side of the crossroad
    for z in [cross_south - 0.9, cross_north + 0.9] {
        town_box(ctx, Vec3::new(0.0, 0.07, z), Vec3::new(ROAD_HALF, 0.03, 0.8), Quat::from_rotation_z(CAMBER.atan()), BLUE_LIAS);
    }
}

fn fields_and_horizon(ctx: &mut Context) {
    let mut fields = MeshData::default();
    for x in -24i32..24 {
        for z in -20i32..28 {
            let x0 = x as f32 * 10.0;
            let z0 = z as f32 * 10.0;
            if x0 > -25.0 && x0 + 10.0 < 25.0 && z0 > -20.0 && z0 + 10.0 < 100.0 {
                continue;
            }
            let material = match (x + z).rem_euclid(5) {
                0 => FIELD_DARK,
                1 => FIELD_LIGHT,
                _ => FIELD,
            };
            fields.add_polygon(&[
                Vec3::new(x0, 0.006, z0), Vec3::new(x0, 0.006, z0 + 10.0),
                Vec3::new(x0 + 10.0, 0.006, z0 + 10.0), Vec3::new(x0 + 10.0, 0.006, z0),
            ], Vec3::Y, material);
        }
    }
    for &(x0, x1, z0, z1) in &[(-40.0, -20.0, -20.0, 110.0), (20.0, 40.0, -20.0, 110.0), (-20.0, 20.0, -20.0, -10.0), (-20.0, 20.0, 92.0, 120.0)] {
        fields.add_polygon(&[
            Vec3::new(x0, 0.007, z0), Vec3::new(x0, 0.007, z1), Vec3::new(x1, 0.007, z1), Vec3::new(x1, 0.007, z0),
        ], Vec3::Y, FIELD);
    }
    ctx.spawn_mesh(&fields, Mat4::IDENTITY);

    let mut hills = MeshData::default();
    let mut trees = MeshData::default();
    // Estimated horizon ring: close the view without adding physics bodies.
    for i in 0..32 {
        let a0 = i as f32 * std::f32::consts::TAU / 32.0;
        let a1 = (i + 1) as f32 * std::f32::consts::TAU / 32.0;
        let r0 = 320.0;
        let r1 = 520.0;
        let h0 = 24.0 + (i as f32 * 1.7).sin() * 12.0;
        let h1 = 24.0 + ((i + 1) as f32 * 1.7).sin() * 12.0;
        hills.add_polygon(&[
            Vec3::new(r0 * a0.cos(), h0, r0 * a0.sin()), Vec3::new(r1 * a0.cos(), 0.0, r1 * a0.sin()),
            Vec3::new(r1 * a1.cos(), 0.0, r1 * a1.sin()), Vec3::new(r0 * a1.cos(), h1, r0 * a1.sin()),
        ], Vec3::Y, HILL);
        let at = Vec3::new((r0 + 5.0) * a0.cos(), h0 * 0.5, (r0 + 5.0) * a0.sin());
        let width = 1.7 + (i % 3) as f32 * 0.4;
        trees.add_polygon(&[
            at + Vec3::new(-width, -h0 * 0.5, 0.0), at + Vec3::new(width, -h0 * 0.5, 0.0), at + Vec3::new(0.0, h0 * 0.5, 0.0),
        ], Vec3::Z, TREE_LINE);
        trees.add_polygon(&[
            at + Vec3::new(0.0, -h0 * 0.5, -width), at + Vec3::new(0.0, -h0 * 0.5, width), at + Vec3::new(0.0, h0 * 0.5, 0.0),
        ], Vec3::X, TREE_LINE);
    }
    ctx.spawn_mesh(&hills, Mat4::IDENTITY);
    ctx.spawn_mesh(&trees, Mat4::IDENTITY);

    // the fields inside the ring are fenced along its east and west sides, with a gate in each
    for (x, seed) in [(-27.6, 500), (27.6, 501)] {
        let (from, to) = (Vec3::new(x, 0.0, 14.0), Vec3::new(x, 0.0, 67.0));
        let gate = from.lerp(to, 0.5);
        let mut keep_out = keep_out();
        keep_out.push((Vec2::new(gate.x - 0.5, gate.z - 0.6), Vec2::new(gate.x + 0.5, gate.z + 0.6)));
        hedge_round(ctx, from, to, 1.5, seed, &keep_out);
        field_gate(ctx, gate, true);
    }
}

/// A wooden gate in a hedge, centered on `at`: two posts a metre either side of it and a bar between them. `along_z` is
/// the way the hedge runs.
fn field_gate(ctx: &mut Context, at: Vec3, along_z: bool) {
    let turn = if along_z { Quat::from_rotation_y(FRAC_PI_2) } else { Quat::IDENTITY };
    for side in [-1.0, 1.0] {
        town_box(ctx, at + turn * Vec3::new(side * 1.0, 0.85, 0.0), Vec3::new(0.08, 0.85, 0.08), turn, Material::WOOD);
    }
    town_box(ctx, at + Vec3::Y * 0.85, Vec3::new(0.92, 0.05, 0.05), turn, Material::WOOD);
}

/// Two posts and a line between them, along the building's own length (`turn` is its facing).
fn washing_line(ctx: &mut Context, at: Vec3, length: f32, turn: Quat, seed: u64) {
    for side in [-1.0, 1.0] {
        town_box(ctx, at + turn * Vec3::X * side * length * 0.5 + Vec3::Y * 1.6, Vec3::new(0.04, 1.6, 0.04), turn, Material::WOOD);
    }
    let shade = if seed.is_multiple_of(2) { PAINTED_RED } else { FLAGSTONE };
    road_mark(ctx, at + Vec3::Y * 1.55, Vec3::new(length * 0.5 - 0.04, 0.012, 0.012), turn, shade);
}

fn terrace_openings() -> [Vec<Opening>; 4] {
    let centers = [-8.4375, -2.8125, 2.8125, 8.4375];
    let mut front = Vec::with_capacity(8);
    for (i, center) in centers.into_iter().enumerate() {
        let door = i == 0 || i == 2;
        let half = if door { 0.85 } else { 1.1 };
        front.push(Opening { from: center - half, to: center + half, sill: if door { 0.0 } else { 0.8 }, head: 2.05, door });
    }
    for center in centers {
        front.push(Opening { from: center - 1.1, to: center + 1.1, sill: 3.15, head: 4.6, door: false });
    }
    [front.clone(), front, Vec::new(), Vec::new()]
}

fn terrace(ctx: &mut Context, base: Vec3) {
    let turn = Quat::from_rotation_y(FRAC_PI_2);
    masonry_building(ctx, base, FRAC_PI_2, &Plan {
        width: 23.2,
        depth: 5.4,
        storeys: 2,
        eaves: 5.0,
        roof_pitch: 35.0,
        openings_per_wall: [8, 8, 0, 0],
        // Leave the lintel and frame clearance in the opening, not in the adjoining brick.
        openings: terrace_openings(),
        stone: BRICK,
        mortar: Mortar::CEMENT,
        gable_ends_stone: true,
        stone_span: Vec2::new(0.45, 0.6),
    }, 240);
    for x in [-5.8, 0.0, 5.8] {
        town_box(ctx, base + turn * Vec3::new(x, 2.35, 0.0), Vec3::new(0.12, 2.35, 2.15), turn, BRICK);
    }
    for x in [-8.7, -2.9, 2.9] {
        town_box(ctx, base + turn * Vec3::new(x, 5.72, 0.0), Vec3::new(0.32, 0.65, 0.32), turn, BRICK);
    }
    for bx in [-8.5, -2.9, 2.9, 8.5] {
        fit_out_building(ctx, base + turn * Vec3::new(bx, 0.0, 0.0), FRAC_PI_2, 6.1, 5.4, 5.0, 2, 0);
    }
    for (i, bay) in [-8.5, -2.9, 2.9, 8.5].into_iter().enumerate() {
        let lawn = base + turn * Vec3::new(bay, 0.0, 3.5);
        grass(ctx, lawn, Vec2::new(0.7, 2.6), 250 + i as u64);
    }
    for (i, z) in [-8.7, -2.9, 2.9].into_iter().enumerate() {
        let at = base + turn * Vec3::new(z, 0.0, 2.7 + 0.12);
        town_box(ctx, at + Vec3::Y * 0.95, Vec3::new(0.45, 0.08, 0.12), turn, BLUE_LIAS);
        washing_line(ctx, base + turn * Vec3::new(z, 0.0, -3.4), 3.0, turn, i as u64 + 1);
    }
}

fn public_house(ctx: &mut Context, base: Vec3) {
    masonry_building(ctx, base, -FRAC_PI_2, &Plan {
        width: 10.0,
        depth: 6.0,
        storeys: 2,
        eaves: 5.7,
        roof_pitch: 32.0,
        openings_per_wall: [4, 3, 0, 0],
        openings: std::array::from_fn(|_| Vec::new()),
        stone: RED_SANDSTONE,
        mortar: Mortar::LIME.weathered(0.78),
        gable_ends_stone: true,
        stone_span: Vec2::new(0.4, 0.58),
    }, 230);
    fit_out_building(ctx, base, -FRAC_PI_2, 10.0, 6.0, 5.7, 2, 1);
    let turn = Quat::from_rotation_y(-FRAC_PI_2);
    let front = turn * Vec3::Z;
    // everything on the front is set on its face, 3.0 m from the middle, or on the pavement in front of it
    let face = 3.0;
    town_box(ctx, base + front * (face + 0.05) + Vec3::Y * 2.55, Vec3::new(0.85, 0.75, 0.05), turn, Material::WOOD);
    town_box(ctx, base + front * (face + 0.15) + Vec3::Y * 2.25, Vec3::new(0.75, 0.45, 0.05), turn, PAINTED_RED);
    for side in [-2.0, 2.0] {
        park_bench(ctx, base + front * (face + BENCH_BACK) + turn * Vec3::X * side + Vec3::Y * PAVEMENT_TOP, -FRAC_PI_2);
    }
    pixel_text(ctx, "THE CROWN", base + front * (face + 0.21) + Vec3::Y * 2.25, 0.045, turn, PAINTED_WHITE);
}

fn shop(ctx: &mut Context, base: Vec3) {
    masonry_building(ctx, base, FRAC_PI_2, &Plan {
        width: 9.0,
        depth: 5.8,
        storeys: 2,
        eaves: 5.4,
        roof_pitch: 28.0,
        openings_per_wall: [3, 3, 0, 0],
        openings: std::array::from_fn(|_| Vec::new()),
        stone: HAM_STONE,
        mortar: Mortar::LIME.weathered(0.8),
        gable_ends_stone: true,
        stone_span: Vec2::new(0.4, 0.58),
    }, 231);
    fit_out_building(ctx, base, FRAC_PI_2, 9.0, 5.8, 5.4, 2, 1);
    let turn = Quat::from_rotation_y(FRAC_PI_2);
    let front = turn * Vec3::Z;
    let face = 2.9;
    town_box(ctx, base + front * (face + 0.52) + Vec3::Y * 2.65, Vec3::new(1.75, 0.07, 0.52), turn, PAINTED_RED);
    town_box(ctx, base + front * (face + 0.035) + Vec3::Y * 2.35, Vec3::new(1.65, 0.035, 0.035), turn, Material::WOOD);
    town_box(ctx, base + front * (face + 0.10) + Vec3::Y * 2.2, Vec3::new(1.65, 0.06, 0.10), turn, Material::WOOD);
    glass_window(ctx, base + front * (face + 0.045) + Vec3::Y * 1.2, 3.0, 1.65, FRAC_PI_2, Destructible::glass());
    pixel_text(ctx, "MOSS SONS", base + front * (face + 0.01) + Vec3::Y * 3.15, 0.038, turn, PAINTED_WHITE);
}

fn church(ctx: &mut Context, base: Vec3) {
    masonry_building(ctx, base, FRAC_PI_2, &Plan {
        width: 14.0,
        depth: 7.0,
        storeys: 2,
        eaves: 9.0,
        roof_pitch: 52.0,
        openings_per_wall: [3, 2, 2, 2],
        openings: std::array::from_fn(|_| Vec::new()),
        stone: BLUE_LIAS,
        mortar: Mortar::LIME.weathered(0.9),
        gable_ends_stone: true,
        stone_span: Vec2::new(0.45, 0.6),
    }, 232);
    fit_out_building(ctx, base, FRAC_PI_2, 14.0, 7.0, 9.0, 2, 2);
    let turn = Quat::from_rotation_y(FRAC_PI_2);
    masonry_building(ctx, base + turn * Vec3::new(-TOWER_OFFSET, 0.0, 0.0), FRAC_PI_2, &Plan {
        width: 4.0,
        depth: 4.0,
        storeys: 3,
        eaves: 12.0,
        roof_pitch: 42.0,
        openings_per_wall: [2, 2, 2, 2],
        openings: std::array::from_fn(|_| Vec::new()),
        stone: BLUE_LIAS,
        mortar: Mortar::LIME,
        gable_ends_stone: true,
        stone_span: Vec2::new(0.45, 0.6),
    }, 233);
    // a cross on the apex of the south gable
    let apex = base + turn * Vec3::new(6.6, 0.0, 0.0);
    town_box(ctx, apex + Vec3::Y * 13.9, Vec3::new(0.12, 0.65, 0.12), Quat::IDENTITY, Material::WOOD);
    for side in [-1.0, 1.0] {
        town_box(ctx, apex + Vec3::new(side * 0.335, 14.1, 0.0), Vec3::new(0.215, 0.10, 0.10), Quat::IDENTITY, Material::WOOD);
    }
}

fn garage(ctx: &mut Context, base: Vec3) {
    masonry_building(ctx, base, -FRAC_PI_2, &Plan {
        width: 9.0,
        depth: 6.0,
        storeys: 2,
        eaves: 5.4,
        roof_pitch: 25.0,
        openings_per_wall: [2, 2, 0, 0],
        openings: std::array::from_fn(|_| Vec::new()),
        stone: RED_SANDSTONE,
        mortar: Mortar::CEMENT.weathered(0.9),
        gable_ends_stone: true,
        stone_span: Vec2::new(0.4, 0.58),
    }, 234);
    fit_out_building(ctx, base, -FRAC_PI_2, 9.0, 6.0, 5.4, 2, 3);
    let turn = Quat::from_rotation_y(-FRAC_PI_2);
    let front = turn * Vec3::Z;
    let face = 3.0;
    town_box(ctx, base + front * (face + 0.035) + Vec3::Y * (PAVEMENT_TOP + 1.4), Vec3::new(1.5, 1.4, 0.035), turn, Material::STEEL);
    for x in [-1.2, -0.6, 0.0, 0.6, 1.2] {
        town_box(ctx, base + front * (face + 0.095) + turn * Vec3::new(x, 1.55, 0.0), Vec3::new(0.025, 1.3, 0.025), turn, GUTTER);
    }
}

fn town_buildings(ctx: &mut Context) {
    terrace(ctx, TERRACE);
    public_house(ctx, PUB);
    shop(ctx, SHOP);
    church(ctx, CHURCH);
    garage(ctx, GARAGE);
}

fn street_sign(ctx: &mut Context, at: Vec3, facing: f32) {
    let turn = Quat::from_rotation_y(facing);
    town_box(ctx, at + Vec3::Y * 1.25, Vec3::new(0.045, 1.25, 0.045), turn, Material::STEEL);
    // the board stands off the front of the pole
    town_box(ctx, at + Vec3::Y * 2.35 + turn * Vec3::Z * 0.08, Vec3::new(1.05, 0.22, 0.035), turn, SIGN_BLUE);
    pixel_text(ctx, "WILLOW LANE", at + Vec3::Y * 2.35 + turn * Vec3::Z * 0.12, 0.03, turn, PAINTED_WHITE);
}

fn market_cross(ctx: &mut Context, at: Vec3) {
    town_box(ctx, at + Vec3::Y * 0.12, Vec3::new(0.65, 0.12, 0.65), Quat::IDENTITY, HAM_STONE);
    town_box(ctx, at + Vec3::Y * 1.24, Vec3::new(0.18, 1.0, 0.18), Quat::IDENTITY, HAM_STONE);
    for side in [-1.0, 1.0] {
        town_box(ctx, at + Vec3::new(side * 0.365, 2.1, 0.0), Vec3::new(0.185, 0.14, 0.14), Quat::IDENTITY, HAM_STONE);
    }
}

fn town_furniture(ctx: &mut Context) {
    let curb = PAVEMENT_X + 0.65;
    let (cross_south, cross_north) = (CROSSROAD - ROAD_HALF, CROSSROAD + ROAD_HALF);
    litter_bin(ctx, Vec3::new(-curb, PAVEMENT_TOP, cross_south - 0.4), 0.0);
    litter_bin(ctx, Vec3::new(curb, PAVEMENT_TOP, cross_north + 0.4), 0.0);
    street_sign(ctx, Vec3::new(-curb, PAVEMENT_TOP, cross_south - 1.2), FRAC_PI_2);
    street_sign(ctx, Vec3::new(curb, PAVEMENT_TOP, cross_north + 1.2), -FRAC_PI_2);
    // painted to be read by whoever is driving north towards the crossroad
    pixel_text(ctx, "STOP", Vec3::new(1.8, 0.045, cross_south - 3.0), 0.055, Quat::from_rotation_y(PI) * Quat::from_rotation_x(-FRAC_PI_2), ROAD_LINE);
    pixel_text(ctx, "GIVE WAY", Vec3::new(1.8, 0.045, cross_north + 3.0), 0.032, Quat::from_rotation_x(-FRAC_PI_2), ROAD_LINE);
    post_box(ctx, Vec3::new(-curb, PAVEMENT_TOP, 53.0), FRAC_PI_2);
    town_box(ctx, Vec3::new(5.0, PAVEMENT_TOP + 1.15, 47.0), Vec3::new(0.42, 1.15, 0.42), Quat::IDENTITY, PAINTED_RED);
    town_box(ctx, Vec3::new(5.0, PAVEMENT_TOP + 2.38, 47.0), Vec3::new(0.42, 0.08, 0.42), Quat::IDENTITY, Material::GLASS);
    // the market cross in the middle of the crossroad, in a ring of planters
    market_cross(ctx, Vec3::new(0.0, 0.04, CROSSROAD));
    for x in [-2.0, 2.0] {
        town_box(ctx, Vec3::new(x, 0.04 + 0.38, CROSSROAD), Vec3::new(0.42, 0.38, 0.42), Quat::IDENTITY, Material::new(Vec3::new(0.35, 0.16, 0.08), 0.9, 0.0, Surface::Plain));
        grass(ctx, Vec3::new(x, 0.04 + 0.805, CROSSROAD), Vec2::splat(0.25), 700 + x as u64);
    }
    bus_shelter(ctx, Vec3::new(5.6, PAVEMENT_TOP, 41.5), -FRAC_PI_2);
    telephone_box(ctx, Vec3::new(-5.15, PAVEMENT_TOP, 50.0));
    for (x, z) in [(-3.85, 38.5), (3.85, 38.5)] {
        town_box(ctx, Vec3::new(x, PAVEMENT_TOP + 0.45, z), Vec3::new(0.10, 0.45, 0.10), Quat::IDENTITY, GRANITE);
    }
    park_bench(ctx, PARK + Vec3::new(-4.5, 0.005, -PARK_HALF.y + 0.6), 0.0);
    park_bench(ctx, PARK + Vec3::new(4.5, 0.005, -PARK_HALF.y + 0.6), 0.0);
    silver_birch(ctx, Vec3::new(-23.5, 0.0, 65.0), 8.0, 271);
    spawn_car(ctx, on_road(Vec3::new(-2.2, 0.0, 61.0)), 0.0, 0.0);
}

fn bus_shelter(ctx: &mut Context, at: Vec3, facing: f32) {
    let turn = Quat::from_rotation_y(facing);
    for x in [-1.8, 1.8] {
        town_box(ctx, at + turn * Vec3::new(x, 1.25, 0.0), Vec3::new(0.05, 1.25, 0.05), turn, Material::STEEL);
    }
    town_box(ctx, at + turn * Vec3::new(0.0, 2.55, 0.0), Vec3::new(1.9, 0.05, 0.05), turn, Material::STEEL);
    glass_window(ctx, at + turn * Vec3::new(0.0, 1.25, 0.0), 3.4, 2.2, facing, Destructible::tempered_glass());
    park_bench(ctx, at + turn * Vec3::new(0.0, 0.0, 0.7), facing + PI);
}

fn telephone_box(ctx: &mut Context, at: Vec3) {
    town_box(ctx, at + Vec3::Y * 1.15, Vec3::new(0.65, 1.15, 0.65), Quat::IDENTITY, PAINTED_RED);
    town_box(ctx, at + Vec3::Y * 2.38, Vec3::new(0.65, 0.08, 0.65), Quat::IDENTITY, PAINTED_RED);
    glass_window(ctx, at + Vec3::new(0.0, 1.4, 0.69), 0.9, 1.6, 0.0, Destructible::tempered_glass());
    pixel_text(ctx, "CALL", at + Vec3::new(0.0, 2.42, 0.0) + Vec3::Z * 0.74, 0.035, Quat::IDENTITY, PAINTED_WHITE);
}

fn glyph(c: char) -> Option<[&'static str; 7]> {
    Some(match c {
        'A' => ["01110", "10001", "10001", "11111", "10001", "10001", "10001"],
        'C' => ["01111", "10000", "10000", "10000", "10000", "10000", "01111"],
        'D' => ["11110", "10001", "10001", "10001", "10001", "10001", "11110"],
        'E' => ["11111", "10000", "10000", "11110", "10000", "10000", "11111"],
        'G' => ["01111", "10000", "10000", "10111", "10001", "10001", "01111"],
        'H' => ["10001", "10001", "10001", "11111", "10001", "10001", "10001"],
        'I' => ["11111", "00100", "00100", "00100", "00100", "00100", "11111"],
        'L' => ["10000", "10000", "10000", "10000", "10000", "10000", "11111"],
        'M' => ["10001", "11011", "10101", "10101", "10001", "10001", "10001"],
        'N' => ["10001", "11001", "11001", "10101", "10011", "10011", "10001"],
        'O' => ["01110", "10001", "10001", "10001", "10001", "10001", "01110"],
        'P' => ["11110", "10001", "10001", "11110", "10000", "10000", "10000"],
        'R' => ["11110", "10001", "10001", "11110", "10100", "10010", "10001"],
        'S' => ["01111", "10000", "10000", "01110", "00001", "00001", "11110"],
        'T' => ["11111", "00100", "00100", "00100", "00100", "00100", "00100"],
        'U' => ["10001", "10001", "10001", "10001", "10001", "10001", "01110"],
        'V' => ["10001", "10001", "10001", "10001", "10001", "01010", "00100"],
        'W' => ["10001", "10001", "10001", "10101", "10101", "11011", "10001"],
        'Y' => ["10001", "10001", "01010", "00100", "00100", "00100", "00100"],
        _ => return None,
    })
}

fn pixel_text(ctx: &mut Context, text: &str, at: Vec3, scale: f32, turn: Quat, material: Material) {
    let width = text.chars().map(|c| if c == ' ' { 4.0 } else { 6.0 }).sum::<f32>() * scale;
    let x_axis = turn * Vec3::X;
    let y_axis = turn * Vec3::Y;
    let normal = turn * Vec3::Z;
    let mut mesh = MeshData::default();
    let mut cursor = -width * 0.5;
    for c in text.chars() {
        let Some(pattern) = glyph(c) else {
            cursor += 4.0 * scale;
            continue;
        };
        for (row, line) in pattern.into_iter().enumerate() {
            for (column, bit) in line.bytes().enumerate() {
                if bit != b'1' {
                    continue;
                }
                let p = at + x_axis * (cursor + column as f32 * scale) + y_axis * ((3.5 - row as f32) * scale);
                mesh.add_polygon(&[p, p - y_axis * scale, p + x_axis * scale - y_axis * scale, p + x_axis * scale], normal, material);
            }
        }
        cursor += 6.0 * scale;
    }
    ctx.spawn_mesh(&mesh, Mat4::IDENTITY);
}

#[cfg(test)]
mod tests {
    use super::*;
    use glengine::physics::BodyHandle;

    /// What a moving body, or the group it's in, is and where, and what it's up against: the first thing to
    /// look at when something in the town won't keep still.
    fn describe(ctx: &Context, body: BodyHandle) -> String {
        let world = &ctx.world;
        let members: Vec<BodyHandle> = match world.group_of(body).and_then(|g| world.group(g)) {
            Some(group) => group.bodies().collect(),
            None => vec![body],
        };
        let mass: f32 = members.iter().map(|&h| world.body(h).unwrap().mass()).sum();
        let b = world.body(body).unwrap();
        let (lo, hi) = b.aabb();
        let mut out = format!("{} bodies of {mass:.0} kg; this one {:.1} kg at {:.2}, {:.2} across, v {:.3} w {:.3}", members.len(), b.mass(), b.position, hi - lo, b.linear_velocity, b.angular_velocity);
        let mut touches: Vec<(BodyHandle, Vec3, f32, f32)> = members.iter().flat_map(|&m| world.touching(m)).filter(|t| !members.contains(&t.0)).collect();
        touches.sort_by(|a, b| b.2.total_cmp(&a.2));
        for (other, normal, overlap, impulse) in touches.iter().take(4) {
            let o = world.body(*other).unwrap();
            out += &format!("
  against {} {:.0} kg at {:.2}: n {normal:.2}, {:.1} mm in, {impulse:.1} N s", if o.is_dynamic() { "dynamic" } else { "static" }, o.mass(), o.position, overlap * 1000.0);
        }
        out
    }

    /// How fast the fastest point of what's awake is going, leaving out people and what they carry, who walk,
    /// and cars, which settle on their springs.
    fn fastest(ctx: &Context, bonded_only: bool) -> Option<(BodyHandle, f32)> {
        let flesh = |h: BodyHandle| ctx.object_of(h).and_then(|id| ctx.objects.get(id)).is_some_and(|o| o.bleeds);
        let people: Vec<Vec3> = ctx.world.bodies().filter(|(h, _)| flesh(*h)).map(|(_, b)| b.position).collect();
        let car_parts: Vec<BodyHandle> = ctx.cars.iter().flat_map(|c| c.parts.iter().filter_map(|p| ctx.objects.get(p.object)?.body)).collect();
        let cars: Vec<_> = car_parts.iter().filter_map(|&h| ctx.world.group_of(h)).collect();
        ctx.world
            .bodies()
            .filter(|(h, b)| b.is_dynamic() && !b.is_sleeping() && !flesh(*h) && !car_parts.contains(h))
            .filter(|(h, _)| ctx.world.group_of(*h).map_or(!bonded_only, |g| !cars.contains(&g) && (!bonded_only || ctx.world.group(g).is_some_and(|g| g.is_bonded()))))
            .filter(|(_, b)| people.iter().all(|p| p.distance(b.position) > 1.0))
            .map(|(h, b)| (h, b.linear_velocity.length() + b.angular_velocity.length() * b.reach()))
            .max_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// The street and the level it's on as the sandbox builds them, a building of each kind in the village
    /// put up as it is when someone comes near, everything woken at once and left for ten seconds. After the
    /// first, no wall or floor bonded together moves, and nothing has broken.
    #[test]
    fn the_whole_town_woken_stands_still() {
        Context::with_hidden(|ctx| {
            crate::build_level(ctx);
            let mut town = build(ctx);
            // a pub, a church, a hall and a terrace
            for i in [30, 46, 12, 5] {
                ctx.camera.position = town.village[i].base;
                town.village[i].update(ctx, 0.0, &mut true);
            }
            ctx.camera.position = Vec3::new(0.0, 500.0, 0.0);
            let all: Vec<BodyHandle> = ctx.world.bodies().filter(|(_, b)| b.is_dynamic()).map(|(h, _)| h).collect();
            for h in all {
                ctx.world.body_mut(h).unwrap().wake();
            }
            let count = ctx.world.body_count();
            let (mut worst, mut loose) = (0.0f32, 0.0f32);
            for step in 0..600 {
                ctx.step_physics(FIXED_DT);
                if step < 60 {
                    continue;
                }
                if let Some((h, speed)) = fastest(ctx, true).filter(|f| f.1 > worst) {
                    worst = speed;
                    println!("step {step}: {speed:.3} m/s: {}", describe(ctx, h));
                }
                loose = fastest(ctx, false).map_or(loose, |f| loose.max(f.1));
            }
            println!("{count} bodies, {} after; fastest bonded thing after a second {worst:.3} m/s, fastest anything else {loose:.3} m/s", ctx.world.body_count());
            if let Some((h, _)) = fastest(ctx, false) {
                println!("fastest else at the end: {}", describe(ctx, h));
            }
            assert_eq!(ctx.world.body_count(), count, "something broke");
            assert!(worst < 0.05, "something bonded moved at {worst} m/s");
        });
    }

    /// A convex body in world space, for measuring how far two overlap.
    struct Solid {
        handle: BodyHandle,
        points: Vec<Vec3>,
        normals: Vec<Vec3>,
        edges: Vec<Vec3>,
        lo: Vec3,
        hi: Vec3,
    }

    fn solid(handle: BodyHandle, body: &glengine::physics::Body) -> Option<Solid> {
        let Shape::Hull(hull) = &body.shape else { return None };
        let at = |p: Vec3| body.position + body.rotation * p;
        let mut edges: Vec<Vec3> = Vec::new();
        for e in &hull.edges {
            let d = (hull.vertices[e.b as usize] - hull.vertices[e.a as usize]).normalize_or_zero();
            let d = body.rotation * d;
            if d != Vec3::ZERO && edges.iter().all(|k| k.cross(d).length_squared() > 1e-6) {
                edges.push(d);
            }
        }
        let (lo, hi) = body.aabb();
        Some(Solid {
            handle,
            points: hull.vertices.iter().map(|&p| at(p)).collect(),
            normals: hull.faces.iter().map(|f| body.rotation * f.normal).collect(),
            edges,
            lo,
            hi,
        })
    }

    /// How far two convex solids are inside each other, m: the least overlap over every face and edge-pair axis, or
    /// None if some axis separates them.
    fn depth(a: &Solid, b: &Solid) -> Option<f32> {
        let mut axes: Vec<Vec3> = a.normals.iter().chain(&b.normals).copied().collect();
        for &ea in &a.edges {
            for &eb in &b.edges {
                let n = ea.cross(eb);
                if n.length_squared() > 1e-6 {
                    axes.push(n.normalize());
                }
            }
        }
        let mut least = f32::MAX;
        for axis in axes {
            let span = |s: &Solid| s.points.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.dot(axis)), hi.max(p.dot(axis))));
            let ((a0, a1), (b0, b1)) = (span(a), span(b));
            let overlap = (a1 - b0).min(b1 - a0);
            if overlap <= 0.0 {
                return None;
            }
            least = least.min(overlap);
        }
        Some(least)
    }

    /// What a body is, in words that can be grouped: what it's made of, and how big and what shape.
    fn kind_of(ctx: &Context, s: &Solid) -> String {
        let material = ctx.object_of(s.handle).and_then(|id| ctx.objects.get(id)).map_or(String::from("?"), |o| {
            format!("{:?}", o.material.surface)
        });
        let mut size = (s.hi - s.lo).to_array();
        size.sort_by(f32::total_cmp);
        let shape = if size[2] > 6.0 {
            "long"
        } else if size[0] < 0.15 && size[1] > 0.5 {
            "sheet"
        } else if size[2] < 0.6 {
            "small"
        } else {
            "block"
        };
        format!("{material} {shape}")
    }

    /// Every pair of solid things in the town and village, with the village's buildings all put up, that are more than 5 mm
    /// inside each other, grouped by what the two are and where, with the number and the deepest. Bricks in the same
    /// wall are left out (they are bonded), as are people and the ground.
    #[test]
    fn nothing_in_the_town_is_built_inside_anything_else() {
        Context::with_hidden(|ctx| {
            crate::build_level(ctx);
            let mut town = build(ctx);
            for i in 0..town.village.len() {
                ctx.camera.position = town.village[i].base;
                town.village[i].update(ctx, 0.0, &mut true);
            }
            let mut solids: Vec<Solid> = ctx
                .world
                .bodies()
                .filter(|(h, _)| !ctx.object_of(*h).and_then(|id| ctx.objects.get(id)).is_some_and(|o| o.bleeds))
                .filter_map(|(h, b)| solid(h, b))
                .collect();
            solids.sort_by(|a, b| a.lo.x.total_cmp(&b.lo.x));
            // 5 mm, and a fifth of a millimetre for the floats
            const SLACK: f32 = 0.0052;
            let joined: std::collections::HashSet<(BodyHandle, BodyHandle)> = ctx.world.joints().map(|(_, j)| (j.a.min(j.b), j.a.max(j.b))).collect();
            // how many pairs, the deepest, the box they're all in, then the deepest pair's sizes and middles
            type Group = (usize, f32, Vec3, Vec3, Vec3, Vec3, Vec3, Vec3);
            let mut groups: std::collections::BTreeMap<String, Group> = Default::default();
            let mut joined_pairs = 0;
            for (i, a) in solids.iter().enumerate() {
                for b in &solids[i + 1..] {
                    if b.lo.x > a.hi.x - SLACK {
                        break;
                    }
                    if b.lo.y > a.hi.y - SLACK || a.lo.y > b.hi.y - SLACK || b.lo.z > a.hi.z - SLACK || a.lo.z > b.hi.z - SLACK {
                        continue;
                    }
                    let (ga, gb) = (ctx.world.group_of(a.handle), ctx.world.group_of(b.handle));
                    if ga.is_some() && ga == gb {
                        continue;
                    }
                    let Some(d) = depth(a, b).filter(|d| *d > SLACK) else { continue };
                    // a tree's root anchor is a stone slab sunk 0.16 m into the ground on purpose, so it is under any lawn there
                    let root = |s: &Solid, t: &Solid| {
                        let (size, other) = (s.hi - s.lo, t.hi - t.lo);
                        (size - Vec3::new(0.64, 0.16, 0.64)).abs().max_element() < 0.01 && other.y < 0.06
                    };
                    // footings and floorboards that are both entirely below the ground brush each other by a couple of centimetres
                    if root(a, b) || root(b, a) || (a.hi.y <= 0.001 && b.hi.y <= 0.001 && d < 0.03) {
                        continue;
                    }
                    if joined.contains(&(a.handle.min(b.handle), a.handle.max(b.handle))) {
                        joined_pairs += 1;
                        continue;
                    }
                    let (mut ka, mut kb) = (kind_of(ctx, a), kind_of(ctx, b));
                    if ka > kb {
                        std::mem::swap(&mut ka, &mut kb);
                    }
                    let at = (a.lo + a.hi + b.lo + b.hi) * 0.25;
                    let zone = if at.z > 100.0 {
                        format!("village row {}", ((at.z - 108.0) / 20.0).floor())
                    } else {
                        let side = if at.x < -3.0 { "west" } else if at.x > 3.0 { "east" } else { "middle" };
                        format!("town {side} z {}", (at.z / 10.0).floor() * 10.0)
                    };
                    let entry = groups.entry(format!("{zone}: {ka} / {kb}")).or_insert((0, 0.0, at, at, Vec3::ZERO, Vec3::ZERO, Vec3::ZERO, Vec3::ZERO));
                    entry.0 += 1;
                    entry.2 = entry.2.min(at);
                    entry.3 = entry.3.max(at);
                    if d > entry.1 {
                        entry.1 = d;
                        entry.4 = a.hi - a.lo;
                        entry.5 = b.hi - b.lo;
                        entry.6 = (a.hi + a.lo) * 0.5;
                        entry.7 = (b.hi + b.lo) * 0.5;
                    }
                }
            }
            let mut rows: Vec<_> = groups.into_iter().collect();
            rows.sort_by_key(|row| std::cmp::Reverse(row.1 .0));
            let total: usize = rows.iter().map(|r| r.1 .0).sum();
            println!("{total} overlapping pairs in {} groups, {} solids; {joined_pairs} more are parts of one assembly, held together by a joint", rows.len(), solids.len());
            for (name, (count, worst, lo, hi, size_a, size_b, at_a, at_b)) in &rows {
                println!("{count:5}  worst {:5.0} mm  {name}
       at {lo:.1} .. {hi:.1}; worst pair: {size_a:.2} at {at_a:.2} and {size_b:.2} at {at_b:.2}", worst * 1000.0);
            }
            // Window lintels in the church tower, laid out by the wall builder in `structures.rs`, reach into the stones
            // beside them by up to 85 mm.
            let wall_builder = ["town west z 90: Stone small / Wood block"];
            assert!(rows.iter().all(|(name, _)| wall_builder.contains(&name.as_str())), "things built inside each other: see the table");
        });
    }

    #[test]
    fn town_buildings_and_the_crossroad_do_not_overlap() {
        let ground = keep_out();
        for (i, &(low, high)) in ground.iter().enumerate() {
            for &(other_low, other_high) in &ground[i + 1..] {
                assert!(high.x <= other_low.x || other_high.x <= low.x || high.y <= other_low.y || other_high.y <= low.y, "{low} to {high} overlaps {other_low} to {other_high}");
            }
        }
    }

    #[test]
    fn buildings_rest_on_ground_for_five_seconds() {
        let mut world = glengine::physics::World::new();
        world.add_body(Body::new_static(Shape::Plane));
        let bodies: Vec<_> = [
            (Vec3::new(2.7, 4.0, 11.6), Vec3::new(-13.5, 4.0, 37.8)),
            (Vec3::new(3.0, 3.0, 5.0), Vec3::new(8.35, 3.0, 54.0)),
            (Vec3::new(2.9, 2.9, 4.5), Vec3::new(-8.35, 2.9, 54.0)),
            (Vec3::new(3.5, 9.0, 7.0), Vec3::new(-8.35, 9.0, 82.0)),
            (Vec3::new(2.0, 12.0, 2.0), Vec3::new(-8.35, 12.0, 73.0)),
            (Vec3::new(3.0, 2.7, 4.5), Vec3::new(8.35, 2.7, 82.0)),
        ]
            .into_iter()
            .map(|(half, at)| {
                let body = world.add_body(Body::new_dynamic(Shape::cuboid(half), 1800.0).with_position(at));
                world.body_mut(body).unwrap().sleep();
                (body, at.y)
            })
            .collect();
        for _ in 0..300 {
            world.step(1.0 / 60.0);
        }
        for (body, expected_y) in bodies {
            let body = world.body(body).unwrap();
            assert!((body.position.y - expected_y).abs() < 0.06);
            assert!(body.is_sleeping());
        }
    }

    #[test]
    fn kerb_line_is_continuous_except_at_drops() {
        for (from, to, drops) in [
            (CIRCUIT_SOUTH, CIRCUIT_NORTH, vec![(CROSSROAD - 1.8, CROSSROAD + 1.8), (34.0, 42.0)]),
            (-CIRCUIT_X, CIRCUIT_X, vec![(CROSSROAD - 1.8, CROSSROAD + 1.8)]),
        ] {
            let segments = kerb_segments(from, to, &drops);
            for pair in segments.windows(2) {
                let gap = pair[1].0 - pair[0].1;
                assert!(gap <= 1.001 || drops.iter().any(|&(a, b)| pair[0].1 <= a + 1.0 && pair[1].0 >= b - 1.0));
            }
        }
    }

    #[test]
    fn road_circuit_is_closed_and_has_no_wheel_step() {
        let path = [
            Vec2::new(-CIRCUIT_X, CIRCUIT_SOUTH), Vec2::new(CIRCUIT_X, CIRCUIT_SOUTH),
            Vec2::new(CIRCUIT_X, CIRCUIT_NORTH), Vec2::new(-CIRCUIT_X, CIRCUIT_NORTH),
            Vec2::new(-CIRCUIT_X, CIRCUIT_SOUTH),
        ];
        assert_eq!(path.first(), path.last());
        let camber_rise = ROAD_HALF * 2.0 * CAMBER;
        assert!(camber_rise < 0.20, "camber rises {camber_rise} m across a road");
        const { assert!(ROAD_HALF > 3.0, "a normal car would not have room at the bend") };
    }

    #[test]
    fn dormant_building_mesh_is_rebuilt_from_the_same_seed() {
        let (first_opaque, first_glass) = dormant_meshes(VillageKind::Chapel, 17);
        let (again_opaque, again_glass) = dormant_meshes(VillageKind::Chapel, 17);
        assert_eq!(first_opaque.indices, again_opaque.indices);
        assert_eq!(first_opaque.vertices.len(), again_opaque.vertices.len());
        assert!(first_opaque.vertices.iter().zip(&again_opaque.vertices).all(|(a, b)| a.position == b.position && a.normal == b.normal));
        assert!(!first_glass.vertices.is_empty());
        assert!(first_glass.vertices.iter().all(|v| v.surface == Surface::Glass as u32));
        assert!(first_opaque.vertices.iter().all(|v| v.surface != Surface::Glass as u32));
        assert_eq!(first_glass.indices, again_glass.indices);
    }

    #[test]
    fn the_village_has_the_planned_building_count_and_wake_cap() {
        assert_eq!(VILLAGE_COLUMNS * VILLAGE_ROWS, 48);
        assert!((12.0..=15.0).contains(&VILLAGE_WAKE_RADIUS));
        let wake_radius = VILLAGE_WAKE_RADIUS;
        assert!(wake_radius < 20.0);
        assert!(village_plan(VillageKind::Chapel).roof_pitch > 45.0);
        assert!(village_plan(VillageKind::Garage).roof_pitch < 15.0);
    }
}

