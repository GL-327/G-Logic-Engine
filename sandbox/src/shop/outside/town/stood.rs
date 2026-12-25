//! What stands along the roads: lamps, lights, rails, walls, signs, stops and trees. Each kind is made once and put wherever there's one.
//! Trees are where the laser scan has them, and as tall. Stops, boxes, crossings and the long signs are where the map or a photograph
//! has them. The lamps' places are a guess: one every 33 m, on one side and then the other.

use super::ground::{lie, present};
use super::houses::everything;
use super::marks::{chance, crossings, LIGHTS};
use super::net::{net, Class, Line};
use super::roads_data::TREES;
use super::trees;
use crate::shop::outside::furniture::{self, spray};
use super::under::{dug, RAIL_BLUE};
use super::SIDE;
use crate::shop::goods::ink;
use crate::shop::outside::fascias::{self, Hand};
use crate::shop::outside::scene::Frame;
use crate::shop::outside::walls::inside;
use crate::shop::outside::works::{facing, paint, Facing, Sketch, Works};
use crate::shop::stuff::{self, Stuff};
use glengine::glam::{Vec2, Vec3};
use glengine::physics::Rng;
use glengine::render::{Material, MeshData, Surface};
use glengine::{tube, Kit};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::{Arc, OnceLock};

const GREY: Material = Material::new(Vec3::new(0.24, 0.25, 0.26), 0.5, 0.5, Surface::Plain);
const BLACK: Material = Material::new(Vec3::new(0.015, 0.015, 0.017), 0.5, 0.2, Surface::Plain);
const GALVANISED: Material = Material::new(Vec3::new(0.42, 0.44, 0.45), 0.45, 0.8, Surface::Metal);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Thing {
    Lamp,
    /// A pole with three lights, red over amber over green, and one with a box to press as well.
    Lights,
    Button,
    /// Two metres of blue rail with bars, and the same in black with spear tops.
    Rail,
    Spears,
    Bollard,
    BlueTopped,
    Stop,
    Shelter,
    PostBox,
    Kiosk,
    Hoops,
    NoEntry,
    /// Two and a half metres of blue boarding.
    Hoarding,
    /// A metre and a half of clipped privet.
    Hedge,
    /// One of the parked cars there are to pick from (see `furniture::CARS`).
    Car(u8),
    /// Which kind, which of `trees::SIZES`, and which of the shapes there are of it.
    Tree(trees::Kind, u8, u8),
}

pub struct Stood {
    pub thing: Thing,
    pub at: Vec2,
    pub out: Vec2,
}

/// How many shapes there are of each kind and size of tree.
const SHAPES: u8 = 3;

fn made(draw: impl FnOnce(&mut Sketch), parts: &[(Vec3, Vec3, Stuff)]) -> Kit {
    let mut s = Sketch::new(Frame { origin: Vec3::ZERO, along: Vec3::X, out: Vec3::Z });
    draw(&mut s);
    let mut kit = Kit { mesh: s.mesh, parts: Vec::new() };
    for &(low, high, stuff) in parts {
        kit.part(low, high, stuff.breaks, stuff.gives, stuff.substance, stuff.density);
    }
    kit
}

fn post(half: f32, tall: f32, stuff: Stuff) -> (Vec3, Vec3, Stuff) {
    (Vec3::new(-half, -0.2, -half), Vec3::new(half, tall, half), stuff)
}

fn build_kit(thing: Thing) -> Kit {
    let white = paint(0xf2f2ee).material();
    let red = Material::new(Vec3::new(0.45, 0.01, 0.012), 0.35, 0.0, Surface::Plain);
    match thing {
        Thing::Lamp => made(
            |s| {
                s.post((0.0, 0.0), [-0.2, 1.3], [0.085, 0.085], 8, GREY);
                s.post((0.0, 0.0), [1.3, 9.0], [0.06, 0.04], 8, GREY);
                s.mesh.append(&tube(Vec3::new(0.0, 8.95, 0.0), Vec3::new(0.0, 9.2, 1.1), 0.032, 0.028, 6, GREY));
                s.all_round([-0.14, 0.14], [9.14, 9.25], [1.0, 1.65], paint(0x9b9d9e).material());
                s.under([-0.1, 0.1], 9.138, [1.1, 1.6], paint(0xe6e4d8).material());
            },
            &[post(0.08, 8.5, stuff::POST)],
        ),
        Thing::Lights | Thing::Button => made(
            |s| {
                s.post((0.0, 0.0), [-0.2, 3.4], [0.057, 0.057], 8, GREY);
                s.all_round([-0.17, 0.17], [2.2, 3.25], [0.08, 0.26], BLACK);
                s.all_round([-0.24, 0.24], [2.12, 3.33], [0.06, 0.08], BLACK);
                let lit = |hex: u32, bright: f32| Material::new(ink(hex) * bright, 0.5, 0.0, if bright > 0.5 { Surface::Lamp } else { Surface::Plain });
                for (k, material) in [lit(0xff2a1c, 0.9), lit(0x7a4a00, 0.2), lit(0x0a5a30, 0.2)].into_iter().enumerate() {
                    let v = 3.05 - 0.33 * k as f32;
                    let disc: Vec<[f32; 3]> = (0..14).map(|k| std::f32::consts::TAU * k as f32 / 14.0).map(|a| [0.1 * a.cos(), v + 0.1 * a.sin(), 0.262]).collect();
                    s.face(&disc, material);
                    // a hood over each
                    s.all_round([-0.13, 0.13], [v + 0.11, v + 0.125], [0.26, 0.42], BLACK);
                }
                if thing == Thing::Button {
                    s.all_round([-0.09, 0.09], [0.95, 1.25], [0.06, 0.16], paint(0xd9b32a).material());
                    s.front([-0.055, 0.055], [1.0, 1.1], 0.162, white);
                }
            },
            &[post(0.06, 3.3, stuff::POST)],
        ),
        Thing::Rail | Thing::Spears => made(
            |s| {
                let (paint, tall, each) = if thing == Thing::Rail { (RAIL_BLUE, 1.0, 0.13) } else { (BLACK, 1.45, 0.125) };
                for u in [0.03, 1.97] {
                    s.all_round([u - 0.025, u + 0.025], [-0.25, tall + 0.02], [-0.025, 0.025], paint);
                }
                for v in [0.14, tall - 0.06 - if thing == Thing::Rail { 0.0 } else { 0.14 }] {
                    s.all_round([0.0, 2.0], [v, v + 0.05], [-0.018, 0.018], paint);
                }
                let count = (1.9 / each) as usize;
                for k in 1..=count {
                    let u = 2.0 * k as f32 / (count + 1) as f32;
                    let top = if thing == Thing::Rail { tall - 0.05 } else { tall - 0.06 };
                    s.front([u - 0.007, u + 0.007], [0.14, top], 0.007, paint);
                    s.back([u - 0.007, u + 0.007], [0.14, top], -0.007, paint);
                    if thing == Thing::Spears {
                        s.face(&[[u - 0.018, top, 0.0], [u + 0.018, top, 0.0], [u, top + 0.11, 0.0]], paint);
                        s.face(&[[u + 0.018, top, 0.0], [u - 0.018, top, 0.0], [u, top + 0.11, 0.0]], paint);
                    }
                }
            },
            &[(Vec3::new(0.0, -0.25, -0.03), Vec3::new(2.0, if thing == Thing::Rail { 1.02 } else { 1.45 }, 0.03), stuff::RAILING)],
        ),
        Thing::Bollard | Thing::BlueTopped => made(
            |s| {
                let top = if thing == Thing::Bollard { BLACK } else { Material::new(Vec3::new(0.02, 0.06, 0.2), 0.4, 0.1, Surface::Plain) };
                let body = if thing == Thing::Bollard { BLACK } else { GREY };
                s.post((0.0, 0.0), [-0.2, 0.8], [0.07, 0.065], 10, body);
                s.post((0.0, 0.0), [0.8, 0.88], [0.072, 0.072], 10, if thing == Thing::Bollard { white } else { top });
                s.post((0.0, 0.0), [0.88, 0.97], [0.068, 0.07], 10, top);
                s.post((0.0, 0.0), [0.97, 1.02], [0.07, 0.015], 10, top);
            },
            &[post(0.07, 1.02, stuff::POST)],
        ),
        Thing::Stop => made(
            |s| {
                let blue = paint(0x1f5fa8).material();
                s.post((0.0, 0.0), [-0.2, 2.9], [0.04, 0.04], 8, GREY);
                s.all_round([0.04, 0.5], [2.3, 2.85], [-0.015, 0.015], white);
                s.all_round([0.06, 0.48], [2.58, 2.82], [-0.018, 0.018], blue);
                fascias::centred(s, "Bus Stop", [0.07, 0.47], (2.44, 0.017), 0.07, Hand::Bold, blue, 0.0);
                s.all_round([-0.16, 0.16], [1.1, 1.7], [0.04, 0.07], paint(0x1f3f6a).material());
                s.front([-0.13, 0.13], [1.14, 1.66], 0.072, paint(0xf4f2ec).material());
            },
            &[post(0.05, 2.9, stuff::POST)],
        ),
        Thing::Shelter => made(
            |s| {
                // a roof on four posts with glass at the back and one end, and a bench
                for u in [-1.75, 1.75] {
                    for w in [-0.6, 0.55] {
                        s.all_round([u - 0.035, u + 0.035], [-0.2, 2.35], [w - 0.035, w + 0.035], BLACK);
                    }
                }
                s.all_round([-1.9, 1.9], [2.35, 2.45], [-0.75, 0.75], BLACK);
                let pane = Material::new(Vec3::new(0.16, 0.2, 0.21), 0.08, 0.3, Surface::Plain);
                for u in [-1.2, 0.0, 1.2] {
                    s.all_round([u - 0.56, u + 0.56], [0.3, 2.1], [-0.61, -0.595], pane);
                }
                s.all_round([-1.76, -1.745], [0.3, 2.1], [-0.5, 0.2], pane);
                s.all_round([-1.3, 1.3], [0.46, 0.5], [-0.5, -0.2], paint(0x8a2a22).material());
                for u in [-1.1, 1.1] {
                    s.all_round([u - 0.02, u + 0.02], [0.0, 0.46], [-0.38, -0.34], BLACK);
                }
            },
            &[
                (Vec3::new(-1.8, -0.2, -0.64), Vec3::new(1.8, 2.35, -0.56), stuff::SASH),
                (Vec3::new(-1.79, -0.2, -0.56), Vec3::new(-1.71, 2.35, 0.59), stuff::SASH),
                (Vec3::new(1.71, -0.2, 0.51), Vec3::new(1.79, 2.35, 0.59), stuff::POST),
                (Vec3::new(-1.9, 2.35, -0.75), Vec3::new(1.9, 2.45, 0.75), stuff::SHEET),
            ],
        ),
        Thing::PostBox => made(
            |s| {
                s.post((0.0, 0.0), [-0.1, 0.12], [0.24, 0.24], 14, BLACK);
                s.post((0.0, 0.0), [0.12, 1.4], [0.225, 0.225], 14, red);
                s.post((0.0, 0.0), [1.4, 1.48], [0.26, 0.26], 14, red);
                s.post((0.0, 0.0), [1.48, 1.58], [0.25, 0.06], 14, red);
                s.front([-0.12, 0.12], [1.22, 1.27], 0.228, BLACK);
                s.front([-0.07, 0.07], [0.85, 1.05], 0.228, white);
            },
            &[(Vec3::new(-0.22, -0.1, -0.22), Vec3::new(0.22, 1.5, 0.22), stuff::POST)],
        ),
        Thing::Kiosk => made(
            |s| {
                // Giles Gilbert Scott's No. 6: three feet square and eight and a bit high, eight rows of panes, a crown over the sign
                s.all_round([-0.45, 0.45], [-0.1, 0.12], [-0.45, 0.45], Material::new(Vec3::splat(0.3), 0.9, 0.0, Surface::Stone));
                s.all_round([-0.42, 0.42], [0.12, 2.2], [-0.42, 0.42], red);
                s.all_round([-0.45, 0.45], [2.05, 2.32], [-0.45, 0.45], red);
                s.post((0.0, 0.0), [2.32, 2.48], [0.56, 0.12], 4, red);
                let glass = Material::new(Vec3::new(0.12, 0.15, 0.16), 0.06, 0.2, Surface::Plain);
                for turn in 0..4 {
                    let way = Vec3::new([1.0, 0.0, -1.0, 0.0][turn], 0.0, [0.0, 1.0, 0.0, -1.0][turn]);
                    let mut side = Sketch::new(Frame { origin: Vec3::ZERO, along: way, out: way.cross(Vec3::Y) });
                    for row in 0..8 {
                        for (from, to) in [(-0.33, -0.23), (-0.21, 0.21), (0.23, 0.33)] {
                            let v = 0.42 + 0.195 * row as f32;
                            side.front([from, to], [v, v + 0.17], 0.424, glass);
                        }
                    }
                    side.front([-0.33, 0.33], [2.1, 2.25], 0.454, paint(0xf0ece0).material());
                    fascias::centred(&mut side, "TELEPHONE", [-0.31, 0.31], (2.135, 0.456), 0.08, Hand::Serif, BLACK, 0.0);
                    s.append(side);
                }
            },
            &[(Vec3::new(-0.44, -0.1, -0.44), Vec3::new(0.44, 2.4, 0.44), stuff::SHEET)],
        ),
        Thing::Hoops => made(
            |s| {
                for u in [-1.0, 0.0, 1.0] {
                    for w in [-0.35, 0.35] {
                        s.post((u, w), [-0.2, 0.75], [0.025, 0.025], 7, GALVANISED);
                    }
                    s.mesh.append(&tube(Vec3::new(u, 0.75, -0.35), Vec3::new(u, 0.75, 0.35), 0.025, 0.025, 7, GALVANISED));
                }
            },
            &[
                (Vec3::new(-1.03, -0.2, -0.38), Vec3::new(-0.97, 0.78, 0.38), stuff::RAILING),
                (Vec3::new(-0.03, -0.2, -0.38), Vec3::new(0.03, 0.78, 0.38), stuff::RAILING),
                (Vec3::new(0.97, -0.2, -0.38), Vec3::new(1.03, 0.78, 0.38), stuff::RAILING),
            ],
        ),
        Thing::NoEntry => made(
            |s| {
                s.post((0.0, 0.0), [-0.2, 2.9], [0.035, 0.035], 8, GREY);
                let disc = |r: f32, w: f32| -> Vec<[f32; 3]> { (0..22).map(|k| std::f32::consts::TAU * k as f32 / 22.0).map(|a| [r * a.cos(), 2.6 + r * a.sin(), w]).collect() };
                s.face(&disc(0.3, 0.05), white);
                s.face(&disc(0.285, 0.052), red);
                s.front([-0.2, 0.2], [2.55, 2.65], 0.054, white);
                let mut back = disc(0.3, 0.045);
                back.reverse();
                s.face(&back, GREY);
            },
            &[post(0.04, 2.9, stuff::POST)],
        ),
        Thing::Hoarding => made(
            |s| {
                let blue = paint(0x24508c).material();
                for k in 0..2 {
                    s.all_round([1.22 * k as f32 + 0.005, 1.22 * (k + 1) as f32 - 0.005], [-0.2, 2.35], [-0.012, 0.012], blue);
                }
                for u in [0.05, 1.25, 2.39] {
                    s.all_round([u - 0.045, u + 0.045], [-0.3, 2.3], [-0.11, -0.02], Material::WOOD);
                }
                for v in [0.4, 1.8] {
                    s.all_round([0.0, 2.44], [v, v + 0.09], [-0.06, -0.015], Material::WOOD);
                }
            },
            &[(Vec3::new(0.0, -0.2, -0.05), Vec3::new(2.44, 2.35, 0.02), stuff::TIMBER)],
        ),
        Thing::Hedge => {
            let green = Material::new(Vec3::new(0.03, 0.06, 0.022), 0.7, 0.0, Surface::Foliage);
            let mut kit = made(|s| s.all_round([0.0, 1.5], [-0.15, 0.95], [-0.24, 0.24], Material { color: green.color * 0.45, ..green }), &[]);
            let mut rng = Rng::new(77);
            for _ in 0..330 {
                // over its top and its two sides
                let (u, turn) = (rng.range(-0.03, 1.53), rng.range(-0.1, std::f32::consts::PI + 0.1));
                let out = Vec3::new(0.0, turn.sin().max(0.0), turn.cos()).normalize_or(Vec3::Y);
                let at = Vec3::new(u, if out.y > 0.6 { 0.97 } else { rng.range(0.0, 0.95) }, if out.y > 0.6 { rng.range(-0.25, 0.25) } else { 0.27 * out.z.signum() });
                let (wide, shade) = (rng.range(0.05, 0.1), Material { color: green.color * rng.range(0.6, 1.9), ..green });
                spray(&mut kit.mesh, &mut rng, at, out, wide, shade);
            }
            let of = stuff::TREE;
            kit.part(Vec3::new(0.0, -0.15, -0.26), Vec3::new(1.5, 1.0, 0.26), of.breaks, of.gives, of.substance, 250.0);
            kit
        }
        Thing::Car(pick) => furniture::made_car(pick as usize),
        Thing::Tree(kind, size, shape) => trees::made(kind, size as usize, shape as u64),
    }
}

fn key(thing: Thing) -> u64 {
    if let Thing::Car(pick) = thing {
        return furniture::car_key(pick as usize);
    }
    const FIRST: u64 = 0x70A_0000;
    FIRST
        + match thing {
            Thing::Tree(kind, size, shape) => 0x100 + 0x100 * kind as u64 + 16 * size as u64 + shape as u64,
            Thing::Lamp => 0,
            Thing::Lights => 1,
            Thing::Button => 2,
            Thing::Rail => 3,
            Thing::Spears => 4,
            Thing::Bollard => 5,
            Thing::BlueTopped => 6,
            Thing::Stop => 7,
            Thing::Shelter => 8,
            Thing::PostBox => 9,
            Thing::Kiosk => 10,
            Thing::Hoops => 11,
            Thing::NoEntry => 12,
            Thing::Hoarding => 13,
            Thing::Hedge => 14,
            Thing::Car(_) => unreachable!(),
        }
}

/// Each kind, made the first time there's one of it.
fn kit(thing: Thing) -> Arc<Kit> {
    static KITS: OnceLock<std::sync::Mutex<HashMap<Thing, Arc<Kit>>>> = OnceLock::new();
    let kits = KITS.get_or_init(Default::default);
    if let Some(kit) = kits.lock().unwrap().get(&thing) {
        return kit.clone();
    }
    // two threads may both make it, and make the same
    let kit = Arc::new(build_kit(thing));
    kits.lock().unwrap().entry(thing).or_insert(kit).clone()
}

/// Stops for buses, beside the road they're on, and whether there's a shelter (OpenStreetMap).
const STOPS: [(f32, f32, bool); 8] = [(656.0, 1040.7, false), (646.9, 1052.7, true), (577.5, 761.8, false), (504.2, 656.8, false), (420.0, 426.5, true), (392.4, 350.7, false), (-51.7, 78.8, true), (-32.2, 170.9, false)];
/// Rails along a kerb (OpenStreetMap, C:5795843 2018, C:5795842 2018, C:4015362 2014).
const RAILS: [&[(f32, f32)]; 3] = [&[(-34.5, 129.0), (-33.5, 150.0), (-31.0, 185.0), (-25.0, 215.0)], &[(384.0, 288.0), (387.5, 304.0)], &[(377.0, 141.5), (388.0, 152.0), (395.0, 160.0)]];
/// Boarding round where the nightclub at 27 to 29 Hagley Road was. It was pulled down from 2021; there was blue boarding in 2022 and
/// what's there now isn't known, so it's left empty.
const BOARDED: [(f32, f32); 5] = [(429.0, 404.5), (478.0, 404.5), (482.0, 432.5), (436.0, 433.5), (429.0, 404.5)];

struct Wall {
    line: &'static [(f32, f32)],
    high: f32,
    brick: u32,
    /// How high a rail there is on top, and what it's made of.
    rail: Option<(f32, Material)>,
}

const WALLS: [Wall; 4] = [
    // the Cross's patio, and its car park (C:2467521, C:1825892, C:1294454)
    Wall { line: &[(645.6, 914.0), (647.7, 924.0)], high: 0.9, brick: 0x8f4a36, rail: Some((0.45, BLACK)) },
    Wall { line: &[(642.6, 904.5), (644.9, 911.0)], high: 0.9, brick: 0x8f4a36, rail: None },
    // the Esso's corner (C:2573159, 2011)
    Wall { line: &[(655.2, 957.0), (656.6, 968.0)], high: 0.5, brick: 0x5a4048, rail: None },
    // the leisure centre's yard on Bath Road (OpenStreetMap)
    Wall { line: &[(-31.6, 60.0), (-30.5, 87.4), (-28.7, 90.3), (-26.7, 92.7), (-5.5, 92.8)], high: 1.2, brick: 0x8f4a36, rail: None },
];

pub fn stood() -> &'static [Stood] {
    static STOOD: OnceLock<Vec<Stood>> = OnceLock::new();
    STOOD.get_or_init(place)
}

/// How near anything may come to a building, m: whether there's room at a place.
pub fn free(at: Vec2, room: f32) -> bool {
    everything().all(|outline| {
        let ring = outline.ring;
        let (x, z) = (at.x, at.y);
        let (low, high) = ring.iter().fold(((f32::MAX, f32::MAX), (f32::MIN, f32::MIN)), |(low, high), p| ((low.0.min(p.0), low.1.min(p.1)), (high.0.max(p.0), high.1.max(p.1))));
        if x < low.0 - room || x > high.0 + room || z < low.1 - room || z > high.1 + room {
            return true;
        }
        !inside(ring, (x, z)) && (0..ring.len()).all(|k| {
            let (a, b) = (Vec2::from(ring[k]), Vec2::from(ring[(k + 1) % ring.len()]));
            let t = ((at - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
            at.distance(a + (b - a) * t) >= room
        })
    })
}

/// Whether a place is at least so far `past` the kerb of every road.
fn off_the_road(at: Vec2, past: f32) -> bool {
    net().road_by(at, |_| true).is_none_or(|(line, _, off)| off > if line.class == Class::Drive { 0.15 } else { past })
}

fn dug_out(at: Vec2) -> bool {
    dug().iter().any(|ring| (0..ring.len()).all(|k| (ring[(k + 1) % ring.len()] - ring[k]).normalize().perp_dot(at - ring[k]) > -0.4))
}

fn place() -> Vec<Stood> {
    let mut all: Vec<Stood> = Vec::new();
    let net = net();
    let new = |at: Vec2| !present((super::ground::cell(at.x), super::ground::cell(at.y)));
    // beside a road: `past` its kerb on the side `at` is on, facing it
    let beside = |at: Vec2, past: f32| {
        let (line, along, _) = net.road_by(at, |line| line.class != Class::Drive)?;
        let here = line.at(along);
        let side = if (at - here.at).dot(here.way.perp()) > 0.0 { 1.0 } else { -1.0 };
        let to = here.aside(side, past);
        Some((to, (here.at - to).normalize()))
    };
    for (x, z, shelter) in STOPS {
        let Some((at, out)) = beside(Vec2::new(x, z), 0.45) else { continue };
        all.push(Stood { thing: Thing::Stop, at, out });
        if shelter {
            all.push(Stood { thing: Thing::Shelter, at: at - out * 1.0 + out.perp() * 3.0, out });
        }
    }
    for line in RAILS {
        for (at, _) in every(line, 2.0) {
            if let (Some((a, _)), Some((b, _))) = (beside(at, 0.32), beside(at + (every_way(line, at)) * 2.0, 0.32)) {
                let way = (b - a).normalize_or(Vec2::X);
                all.push(Stood { thing: Thing::Rail, at: a, out: Vec2::new(-way.y, way.x) });
            }
        }
    }
    // railings all round what's kept open, a little inside its line, but where a road or somebody else's wall is
    for plot in super::open::PLOTS {
        let round: Vec<(f32, f32)> = plot.iter().chain(&plot[..1]).copied().collect();
        for (at, way) in every(&round, 2.0) {
            let inward = if inside(plot, (at + way.perp() * 0.4 + way).into()) { way.perp() } else { -way.perp() };
            let at = at + inward * 0.4;
            let clear = |at: Vec2| net.off_the_road(at, 0.3) == Some(at) && free(at, 0.3) && net.plots.off_the_paths(at) > 0.8;
            if super::covers(at.x, at.y) && clear(at) && clear(at + way * 2.0) {
                all.push(Stood { thing: Thing::Spears, at, out: -inward });
            }
        }
    }
    for (at, way) in every(&BOARDED, 2.44) {
        all.push(Stood { thing: Thing::Hoarding, at, out: way.perp() });
    }
    all.push(Stood { thing: Thing::PostBox, at: Vec2::new(618.5, 872.0), out: Vec2::new(0.9, -0.3) });
    for at in [(407.0, 346.4), (408.1, 346.2)] {
        all.push(Stood { thing: Thing::Kiosk, at: at.into(), out: Vec2::new(-1.0, 0.0) });
    }
    for at in [(656.3, 1020.4), (614.4, 925.7), (93.9, 279.4), (168.8, -195.7)] {
        all.push(Stood { thing: Thing::Hoops, at: at.into(), out: Vec2::new(1.0, 0.0) });
    }
    // no way in to Hall Street from Hagley Road (C:6128661, 2019)
    for (x, z) in [(645.6, 1020.6), (646.0, 1026.9)] {
        all.push(Stood { thing: Thing::NoEntry, at: Vec2::new(x, z), out: Vec2::X });
    }
    lights(&mut all);
    // bollards where Hagley Road starts: black for 60 m, then blue-topped past the car dealer
    if let Some((line, from, _)) = net.road_by(Vec2::new(394.0, 312.0), |line| line.class == Class::Main) {
        for (thing, stretch, each) in [(Thing::Bollard, [from, from + 46.0], 3.0), (Thing::BlueTopped, [from + 56.0, from + 178.0], 5.0)] {
            for k in 0..((stretch[1] - stretch[0]) / each) as usize {
                for side in [-1.0, 1.0] {
                    let here = line.at(stretch[0] + each * k as f32);
                    let at = here.aside(side, 0.4);
                    all.push(Stood { thing, at, out: here.way.perp() * -side });
                }
            }
        }
    }
    all.retain(|stood| off_the_road(stood.at, 0.15) && free(stood.at, 0.25));
    // the same lamp all the way: on the left, then the right
    for (which, line) in net.lines.iter().enumerate().filter(|(_, line)| matches!(line.class, Class::Ring | Class::Main | Class::Street | Class::Slip)) {
        let each = if line.class == Class::Street { 38.0 } else { 33.0 };
        let mut along = 6.0 + 12.0 * chance(which as u32, 7);
        let mut side = if which % 2 == 0 { 1.0 } else { -1.0 };
        while along < line.long() - 3.0 {
            // a little on or back if there's something in the way, or over the road
            let spot = [0.0, 2.5, -2.5, 5.0, -5.0, 8.0].into_iter().flat_map(|more| [(side, more), (-side, more)]).find_map(|(side, more)| {
                let here = line.at((along + more).clamp(1.0, line.long() - 1.0));
                let at = here.aside(side, 0.5);
                let clear = all.iter().all(|other| other.at.distance(at) > if matches!(other.thing, Thing::Lamp) { 14.0 } else { 0.7 });
                (clear && new(at) && off_the_road(at, 0.4) && free(at, 0.35) && !dug_out(at)).then(|| (at, (here.at - at).normalize()))
            });
            if let Some((at, out)) = spot {
                all.push(Stood { thing: Thing::Lamp, at, out });
            }
            along += each;
            side = -side;
        }
    }
    all.extend(net.plots.stood.iter().filter(|stood| !matches!(stood.thing, Thing::Hedge) || off_the_road(stood.at, 0.15)).map(|stood| Stood { thing: stood.thing, at: stood.at, out: stood.out }));
    for (k, &(x, z, tall, _)) in TREES.iter().enumerate() {
        let Some(at) = net.off_the_road(Vec2::new(x as f32, z as f32) * 0.01, 1.0) else { continue };
        let tall = tall as f32 * 0.1;
        let size = (0..trees::SIZES.len()).min_by(|&a, &b| (trees::SIZES[a] - tall).abs().total_cmp(&(trees::SIZES[b] - tall).abs())).unwrap_or(0);
        if !dug_out(at) && net.plots.off_the_paths(at) > 0.8 && all.iter().all(|other| matches!(other.thing, Thing::Tree(..)) || other.at.distance(at) > if matches!(other.thing, Thing::Car(_)) { 2.6 } else { 0.9 }) {
            all.push(Stood { thing: Thing::Tree(trees::kind(k as u32, at, tall), size as u8, (chance(k as u32, 3) * SHAPES as f32) as u8), at, out: Vec2::from_angle(TAU * chance(k as u32, 4)) });
        }
    }
    all
}

/// Places so far apart along a line, and the way it's going at each.
fn every(line: &[(f32, f32)], each: f32) -> Vec<(Vec2, Vec2)> {
    let mut out = Vec::new();
    for two in line.windows(2) {
        let (a, b) = (Vec2::from(two[0]), Vec2::from(two[1]));
        let (long, way) = (a.distance(b), (b - a).normalize_or_zero());
        let count = (long / each).round().max(1.0) as usize;
        out.extend((0..count).map(|k| (a + way * (long * k as f32 / count as f32), way)));
    }
    out
}

fn every_way(line: &[(f32, f32)], at: Vec2) -> Vec2 {
    every(line, 2.0).into_iter().min_by(|a, b| a.0.distance(at).total_cmp(&b.0.distance(at))).map_or(Vec2::X, |near| near.1)
}

/// Lights at every crossing that has them: either side of the road where the traffic's to stop, looking at it.
fn lights(all: &mut Vec<Stood>) {
    let lines: &[Line] = &net().lines;
    for crossing in crossings(lines).iter().filter(|crossing| crossing.lights) {
        let line = &lines[crossing.line];
        for way in [1.0, -1.0] {
            // traffic going along the line stops short of the crossing, and what comes back stops past it
            if way < 0.0 && line.oneway {
                continue;
            }
            let along = crossing.along - way * 2.4;
            if along < 0.5 || along > line.long() - 0.5 {
                continue;
            }
            let here = line.at(along);
            // on an arm of a junction only what's coming to it has lights
            if !crossing.alone && !line.oneway {
                let middle = LIGHTS.iter().map(|&at| Vec2::from(at)).min_by(|a, b| a.distance(here.at).total_cmp(&b.distance(here.at))).unwrap_or_default();
                if (middle - here.at).dot(here.way * way) < 0.0 {
                    continue;
                }
            }
            for (side, thing) in [(-1.0, Thing::Button), (1.0, Thing::Lights)] {
                all.push(Stood { thing, at: here.aside(side * way, 0.45), out: here.way * -way });
            }
        }
    }
}

fn square_of(at: Vec2) -> (i32, i32) {
    ((at.x / SIDE).floor() as i32, (at.y / SIDE).floor() as i32)
}

/// Whatever of it's in a square.
pub fn build(works: &mut Works, square: (i32, i32)) {
    for stood in stood().iter().filter(|stood| square_of(stood.at) == square) {
        works.stand(key(stood.thing), &kit(stood.thing), frame_of(stood), (0.0, 0.0, 0.0), 0.0);
    }
    walls(square).for_each(|(ends, of)| wall(works, ends, of));
    for low in net().plots.walls.iter().filter(|low| square_of((low.ends.0 + low.ends.1) * 0.5) == square) {
        wall(works, low.ends, &Wall { line: &[], high: low.high, brick: low.brick, rail: None });
    }
    SIGNS.iter().filter(|sign| square_of(sign.at.into()) == square).for_each(|sign| green(works, sign));
}

fn frame_of(stood: &Stood) -> Frame {
    let out = Vec3::new(stood.out.x, 0.0, stood.out.y).normalize_or(Vec3::Z);
    Frame { origin: Vec3::new(stood.at.x, lie(stood.at), stood.at.y), along: Vec3::Y.cross(out), out }
}

/// The lengths of wall there are in a square, from end to end, and which wall each is of.
fn walls(square: (i32, i32)) -> impl Iterator<Item = ((Vec2, Vec2), &'static Wall)> {
    WALLS.iter().flat_map(|wall| {
        let mut ends: Vec<Vec2> = every(wall.line, 2.6).into_iter().map(|(at, _)| at).collect();
        ends.push(wall.line[wall.line.len() - 1].into());
        (1..ends.len()).map(|k| ((ends[k - 1], ends[k]), wall)).collect::<Vec<_>>()
    }).filter(move |((a, b), _)| square_of((*a + *b) * 0.5) == square)
}

/// The few things of it that show from more than a street away: trees, lamps' columns, walls and the boards of signs.
pub fn from_afar(far: &mut MeshData, square: (i32, i32)) {
    for stood in stood().iter().filter(|stood| square_of(stood.at) == square) {
        plainly(far, stood, frame_of(stood));
    }
    for ((a, b), wall) in walls(square) {
        let mut s = Sketch::new(facing((a.x, a.y), (b.x, b.y), 0.0));
        s.all_round([0.0, a.distance(b)], [lie(a).min(lie(b)) - 0.3, lie(a).max(lie(b)) + wall.high], [-0.11, 0.11], Facing::Brick(wall.brick).material());
        far.append(&s.mesh);
    }
    for low in net().plots.walls.iter().filter(|low| square_of((low.ends.0 + low.ends.1) * 0.5) == square) {
        let (a, b) = low.ends;
        let mut s = Sketch::new(facing((a.x, a.y), (b.x, b.y), 0.0));
        let (foot, top) = (lie(a).min(lie(b)) - 0.2, lie(a).max(lie(b)) + low.high);
        s.front([0.0, a.distance(b)], [foot, top], 0.11, Facing::Brick(low.brick).material());
        s.back([0.0, a.distance(b)], [foot, top], -0.11, Facing::Brick(low.brick).material());
        far.append(&s.mesh);
    }
    for sign in SIGNS.iter().filter(|sign| square_of(sign.at.into()) == square) {
        far.append(&board(sign).mesh);
        // its posts, as far as they reach
        for foot in feet(sign) {
            far.append(&tube(foot, foot + Vec3::Y * (sign.up + sign.size.1), 0.1, 0.1, 3, GREY));
        }
    }
}

/// Where a sign's posts stand.
fn feet(sign: &Sign) -> [Vec3; 2] {
    let frame = sign.frame();
    let out = if sign.over { 0.5 * sign.size.0 + 1.6 } else { 0.5 * sign.size.0 - 0.35 };
    [-out, out].map(|u| { let foot = frame.at(u, 0.0, 0.0); foot.with_y(lie(Vec2::new(foot.x, foot.z))) })
}

fn wall(works: &mut Works, (a, b): (Vec2, Vec2), &Wall { high, brick, rail, .. }: &Wall) {
    let frame = facing((a.x, a.y), (b.x, b.y), 0.0);
    let long = a.distance(b);
    let (low, top) = (lie(a).min(lie(b)) - 0.3, lie(a).max(lie(b)) + high);
    let brick = Facing::Brick(brick);
    let mut s = Sketch::new(frame);
    s.all_round([0.0, long], [low, top], [-0.11, 0.11], brick.material());
    s.all_round([-0.01, long + 0.01], [top, top + 0.07], [-0.14, 0.14], Facing::Smooth(0x8d8678).material());
    works.thing(frame, [0.0, long], [low, top + 0.07], [-0.11, 0.11], s, brick.stuff());
    if let Some((tall, metal)) = rail {
        let mut s = Sketch::new(frame);
        for h in [0.45 * tall, tall] {
            s.mesh.append(&tube(frame.at(0.0, top + h, 0.0), frame.at(long, top + h, 0.0), 0.024, 0.024, 6, metal));
        }
        s.mesh.append(&tube(frame.at(0.05, top, 0.0), frame.at(0.05, top + tall, 0.0), 0.026, 0.026, 6, metal));
        works.thing(frame, [0.0, long], [top + 0.09, top + tall + 0.02], [-0.03, 0.03], s, stuff::RAILING);
    }
}

/// A green sign with white words: which way it looks, how big its board is and how far off the ground, and whether it's over the road on
/// an arm from each side.
struct Sign {
    at: (f32, f32),
    out: (f32, f32),
    size: (f32, f32),
    up: f32,
    over: bool,
    words: &'static [(&'static str, f32, f32)],
}

/// Where each says to go: Found (C:3940326 2014, C:4015362 2014). The second one's other words weren't read, so it hasn't any.
const SIGNS: [Sign; 3] = [
    Sign { at: (648.4, 1119.0), out: (0.12, 1.0), size: (2.9, 2.0), up: 1.3, over: false, words: &[("Stourbridge", -0.55, 1.62), ("Town Centre", -0.55, 1.3), ("Bridgnorth (A458)", -0.5, 0.86), ("Dudley (A4036)", 0.2, 0.42)] },
    Sign { at: (656.8, 1016.5), out: (-0.1, -1.0), size: (1.6, 1.0), up: 1.4, over: false, words: &[("A491", 0.0, 0.38)] },
    Sign { at: (370.4, 143.4), out: (-0.72, -0.69), size: (9.6, 1.9), up: 5.5, over: true, words: &[("(M5)", -3.2, 1.45), ("Bromsgrove", -3.2, 1.12), ("A491", -3.2, 0.79), ("Kidderminster (A451)", 0.0, 1.32), ("Bridgnorth (A458)", 0.0, 0.92), ("Wolverhampton A491", 3.15, 1.32), ("Dudley (A461)", 3.15, 0.92)] },
];

impl Sign {
    fn frame(&self) -> Frame {
        let (at, out) = (Vec2::from(self.at), Vec3::new(self.out.0, 0.0, self.out.1).normalize());
        Frame { origin: Vec3::new(at.x, lie(at), at.y), along: Vec3::Y.cross(out), out }
    }
}

/// A sign's board with nothing on it.
fn board(sign: &Sign) -> Sketch {
    let (half, tall) = (0.5 * sign.size.0, sign.size.1);
    let mut s = Sketch::new(sign.frame());
    s.all_round([-half, half], [sign.up, sign.up + tall], [-0.03, 0.03], paint(0xf4f4f0).material());
    s.front([-half + 0.05, half - 0.05], [sign.up + 0.05, sign.up + tall - 0.05], 0.032, paint(0x0a5a3c).material());
    s.back([-half, half], [sign.up, sign.up + tall], -0.032, GREY);
    s
}

fn green(works: &mut Works, sign: &Sign) {
    let frame = sign.frame();
    let (half, tall) = (0.5 * sign.size.0, sign.size.1);
    let white = paint(0xf4f4f0).material();
    let mut s = board(sign);
    for &(words, u, v) in sign.words {
        let tall = if sign.over { 0.24 } else { 0.2 };
        let half = 0.5 * fascias::width(words, tall, Hand::Sans);
        fascias::write(&mut s, words, (u - half, sign.up + v, 0.036), tall, Hand::Sans, white, 0.0);
    }
    if sign.over {
        // an arrow down to each lane
        for u in [-3.2, 0.0, 3.2] {
            let v = sign.up + 0.16;
            s.front([u - 0.05, u + 0.05], [v + 0.2, v + 0.48], 0.036, white);
            s.face(&[[u, v, 0.036], [u + 0.2, v + 0.24, 0.036], [u - 0.2, v + 0.24, 0.036]], white);
        }
    }
    works.thing(frame, [-half, half], [sign.up, sign.up + tall], [-0.05, 0.05], s, stuff::SHEET);
    let posts = if sign.over { [-half - 1.6, half + 1.6] } else { [-half + 0.35, half - 0.35] };
    for u in posts {
        let foot = frame.at(u, 0.0, 0.0);
        let foot = lie(Vec2::new(foot.x, foot.z)) - frame.origin.y;
        let mut s = Sketch::new(frame);
        let r = if sign.over { 0.13 } else { 0.045 };
        let top = if sign.over { sign.up + tall + 0.25 } else { sign.up + tall };
        s.post((u, -0.09 - r), [foot - 0.2, top], [r, r * 0.9], 10, GREY);
        if sign.over {
            // the arm from it to the board
            for v in [sign.up + 0.4, sign.up + tall - 0.3] {
                s.all_round([u.min(u.signum() * half), u.max(u.signum() * half)], [v - 0.07, v + 0.07], [-0.09 - 2.0 * r, -0.06], GREY);
            }
        }
        works.thing(frame, [u - r, u + r], [foot - 0.2, top], [-0.09 - 2.0 * r, -0.09], s, stuff::POST);
    }
}

fn plainly(far: &mut MeshData, stood: &Stood, frame: Frame) {
    match stood.thing {
        Thing::Tree(kind, size, shape) => trees::from_afar(far, kind, size as usize, frame.origin, shape as u32 + stood.at.x.to_bits() % 97),
        Thing::Lamp => {
            far.append(&tube(frame.at(0.0, 0.0, 0.0), frame.at(0.0, 9.0, 0.0), 0.07, 0.05, 3, GREY));
            far.append(&tube(frame.at(0.0, 9.0, 0.0), frame.at(0.0, 9.2, 1.6), 0.05, 0.05, 3, GREY));
        }
        Thing::Car(pick) => {
            let mut s = Sketch::new(frame);
            let paint = Material::new(ink(furniture::paint_of(pick as usize)) * 0.8, 0.35, 0.0, Surface::Plain);
            s.all_round([-0.85, 0.85], [0.3, 0.92], [-2.0, 2.0], paint);
            s.all_round([-0.7, 0.7], [0.92, 1.42], [-1.35, 0.85], Material::new(Vec3::new(0.03, 0.035, 0.04), 0.15, 0.0, Surface::Plain));
            far.append(&s.mesh);
        }
        // the rest are boxes and bars of about the right colour
        thing => {
            let (u, v, w, material) = match thing {
                Thing::Rail => ([0.0, 2.0], [0.9, 0.98], 0.02, RAIL_BLUE),
                Thing::Spears => ([0.0, 2.0], [1.2, 1.3], 0.02, BLACK),
                Thing::Hedge => ([0.0, 1.5], [0.0, 0.97], 0.27, Material::new(Vec3::new(0.03, 0.06, 0.022), 0.8, 0.0, Surface::Foliage)),
                Thing::Hoarding => ([0.0, 2.44], [-0.2, 2.35], 0.02, paint(0x24508c).material()),
                Thing::Shelter => ([-1.9, 1.9], [2.3, 2.45], 0.75, BLACK),
                Thing::Kiosk | Thing::PostBox => ([-0.35, 0.35], [0.0, 1.9], 0.3, paint(0xa81418).material()),
                Thing::Hoops => ([-1.0, 1.0], [0.6, 0.75], 0.3, GREY),
                _ => ([-0.08, 0.08], [0.0, if matches!(thing, Thing::Bollard | Thing::BlueTopped) { 1.0 } else { 3.0 }], 0.08, GREY),
            };
            let mut s = Sketch::new(frame);
            s.all_round(u, v, [-w, w], material);
            far.append(&s.mesh);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_stands_in_a_road_or_a_building() {
        let mut wrong = Vec::new();
        for stood in stood() {
            if !off_the_road(stood.at, 0.1) {
                wrong.push(format!("{:?} in a road at {}", stood.thing, stood.at));
            }
            if !free(stood.at, 0.2) {
                wrong.push(format!("{:?} in a building at {}", stood.thing, stood.at));
            }
        }
        assert!(wrong.is_empty(), "{} of {}: {:#?}", wrong.len(), stood().len(), &wrong[..wrong.len().min(30)]);
    }
}
