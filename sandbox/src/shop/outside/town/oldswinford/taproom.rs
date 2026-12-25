//! What's in the Cross and who. All that's known is that it's one L-shaped bar in light and dark greys, with televisions and a pool
//! table (CAMRA, 2024): where everything is, and what's on the bar, are guesses.

use super::cross::{bay_corners, colours, plain, plot, side, BLACK, BRASS, CEILING, DARK_OAK, DEEP, FLOOR, GLOW, GOLD, LONG, STEEL, THICK, WING};
use super::{on_ground, part};
use crate::shop::goods::ink;
use crate::shop::locals::{Does, Part, Place};
use crate::shop::outside::fascias::{self, Hand};
use crate::shop::outside::furniture;
use crate::shop::outside::scene::Frame;
use crate::shop::outside::works::{askew, Facing, Sketch, Works};
use crate::shop::stuff::{self, Stuff};
use glengine::glam::{Vec2, Vec3};
use glengine::physics::Rng;
use glengine::render::{Material, MeshData, Surface};
use glengine::{tube, Kit};
use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::{Arc, OnceLock};

const OAK: Material = Material::new(Vec3::new(0.3, 0.17, 0.075), 0.45, 0.0, Surface::Wood);
/// How much of the wall between the bar and the wing's open, along the front: the pool room's through there.
const OPEN: [f32; 2] = [0.95, 8.8];
/// The wall at the end of the pool room, with the kitchen behind it.
const KITCHEN: f32 = 8.95;
/// The bar counter: from where to where along the front, its back and its front, and how high it is.
const COUNTER: ([f32; 2], [f32; 2], f32) = ([9.7, 15.0], [-5.95, -5.35], 1.08);
/// Where the tables under the front windows are, the stools at the bar and the pool table.
const TABLES: [f32; 3] = [7.7, 10.1, 12.4];
const STOOLS: [f32; 4] = [10.3, 11.35, 12.4, 14.4];
const POOL_TABLE: (f32, f32) = (3.4, -10.15);
/// Where the fire is: from and to, back from Glasshouse Hill along the east wall, and how far out into the room.
const HEARTH: ([f32; 2], f32) = ([3.05, 5.25], 0.62);

fn lit(hex: u32, bright: f32) -> Material {
    Material::new(ink(hex) * bright, 0.5, 0.0, Surface::Lamp)
}

/// Everything in the bar and the pool room.
pub fn fit(works: &mut Works) {
    let plot = plot();
    dividing(works);
    counter(works);
    back_bar(works);
    fire(works);
    seats(works);
    pictures(works);
    lamps(works);
    let kits = kits();
    let stand = |works: &mut Works, which: usize, (u, w): (f32, f32), turn: f32| works.stand(KEY + which as u64, &kits[which], plot, (u, 0.0, w), turn);
    for (k, u) in TABLES.into_iter().enumerate() {
        stand(works, 0, (u, -1.42), 0.0);
        stand(works, 1, (u - 0.32, -2.2), 0.12 * k as f32);
        stand(works, 1, (u + 0.36, -2.24), -0.2);
    }
    stand(works, 0, (0.75, -4.1), FRAC_PI_2);
    for w in [-3.62, -4.58] {
        stand(works, 1, (1.5, w), -FRAC_PI_2);
    }
    for u in STOOLS {
        stand(works, 2, (u, -4.82), 0.0);
    }
    for w in [-3.2, -5.1] {
        stand(works, 3, (16.4, w), FRAC_PI_2);
    }
    stand(works, 4, POOL_TABLE, 0.0);
    stand(works, 5, (8.6, -9.35), -FRAC_PI_2);
    stand(works, 6, (5.95, -0.85), 0.0);
    let warm = Vec3::new(1.0, 0.84, 0.64);
    let room = [-0.05, CEILING + 0.02];
    works.room(plot, [THICK, LONG - THICK], room, [-WING + 0.15, -THICK - 0.02], 0.3, warm);
    works.room(plot, [THICK, KITCHEN - 0.02], room, [-DEEP + THICK, -WING + 0.15], 0.3, warm);
    let [_, a, b, _] = bay_corners();
    works.room(side(0).0, [a.0 - 0.4, b.0 + 0.4], [-0.05, 2.52], [-THICK, 0.7], 0.32, warm);
}

/// The wall between the bar and what's behind it, open nearly half way along with a post in the middle, the end of the pool room, and
/// three doors in a row past the bar, all shut.
fn dividing(works: &mut Works) {
    let plot = plot();
    let mut piece = |frame: Frame, u: [f32; 2], v: [f32; 2], thick: f32| {
        let count = ((u[1] - u[0]) / 3.2).ceil().max(1.0) as usize;
        for k in 0..count {
            let at = |k: usize| u[0] + (u[1] - u[0]) * k as f32 / count as f32;
            let u = [at(k), at(k + 1)];
            let mut s = Sketch::new(frame);
            let mut from = v[0];
            for (to, material) in colours(false) {
                let to = to.min(v[1]);
                if to > from {
                    s.all_round(u, [from, to], [0.0, thick], material);
                    from = to;
                }
            }
            works.thing(frame, u, v, [0.0, thick], s, stuff::BLOCKWORK);
        }
    };
    let between = Frame { origin: plot.at(0.0, 0.0, -WING), ..plot };
    piece(between, [THICK, OPEN[0]], [0.0, CEILING], THICK);
    piece(between, [OPEN[1], LONG - THICK], [0.0, CEILING], THICK);
    piece(between, OPEN, [2.35, CEILING], THICK);
    let end = askew(plot, (KITCHEN + 0.12, -DEEP + THICK), (KITCHEN + 0.12, -WING));
    piece(end, [0.0, DEEP - THICK - WING], [0.0, CEILING], 0.12);
    let middle = 0.5 * (OPEN[0] + OPEN[1]);
    works.block(plot, [middle - 0.11, middle + 0.11], [0.0, 2.35], [-WING + 0.04, -WING + 0.26], DARK_OAK, stuff::COLUMN);
    let wall = back_wall();
    for (u, words) in [(15.55, "PRIVATE"), (16.55, "LADIES"), (17.55, "GENTS")] {
        let mut s = Sketch::new(wall);
        s.boxed([u - 0.45, u + 0.45], [0.0, 2.08], [0.0, 0.03], plain(0x2b2e33, 0.5));
        s.boxed([u - 0.39, u + 0.39], [0.0, 2.02], [0.03, 0.055], plain(0x70767d, 0.45));
        s.boxed([u + 0.28, u + 0.33], [0.95, 1.15], [0.055, 0.09], BRASS);
        s.boxed([u - 0.2, u + 0.2], [1.5, 1.62], [0.055, 0.065], BLACK);
        fascias::centred(&mut s, words, [u - 0.18, u + 0.18], (1.53, 0.075), 0.06, Hand::Sans, GOLD, 0.0);
        works.thing(wall, [u - 0.45, u + 0.45], [0.0, 2.08], [0.0, 0.055], s, stuff::TIMBER);
    }
}

/// The wall behind the bar, as it's seen from across the room.
fn back_wall() -> Frame {
    let plot = plot();
    Frame { origin: plot.at(0.0, 0.0, -WING + THICK), ..plot }
}

/// A long seat under the front windows, and one across the bay.
fn seats(works: &mut Works) {
    let cloth = Material::new(ink(0x4a5260) * 0.7, 0.9, 0.0, Surface::Cloth);
    let plot = plot();
    let wall = -THICK - 0.005;
    for u in [[6.9, 9.2], [9.2, 11.4], [11.4, 13.4]] {
        let mut s = Sketch::new(plot);
        s.all_round(u, [0.0, 0.36], [-0.84, wall], DARK_OAK);
        s.all_round(u, [0.36, 0.46], [-0.88, wall], cloth);
        s.all_round(u, [0.46, 0.92], [-0.42, wall], cloth);
        works.thing(plot, u, [0.0, 0.46], [-0.88, wall], s, stuff::CHIPBOARD);
    }
    let (west, _) = side(0);
    let [_, a, b, _] = bay_corners();
    let u = [a.0 - 0.1, b.0 + 0.1];
    let mut s = Sketch::new(west);
    s.all_round(u, [0.0, 0.36], [0.2, 0.74], DARK_OAK);
    s.all_round(u, [0.36, 0.46], [0.16, 0.74], cloth);
    works.thing(west, u, [0.0, 0.46], [0.18, 0.74], s, stuff::CHIPBOARD);
}

/// A panelled counter with an oak top and a brass rail to put a foot on, the pumps on it and glasses hung over it.
fn counter(works: &mut Works) {
    let plot = plot();
    let ([u0, u1], [back, front], high) = COUNTER;
    let paint = plain(0x3b424c, 0.5);
    let middle = 0.5 * (u0 + u1);
    for (u, top) in [([u0, middle], [u0 - 0.05, middle]), ([middle, u1], [middle, u1 + 0.05])] {
        let mut s = Sketch::new(plot);
        s.all_round(u, [0.0, high - 0.06], [back, front], paint);
        s.all_round(top, [high - 0.06, high], [back - 0.04, front + 0.1], OAK);
        for k in 0..4 {
            let at = |k: usize| u[0] + (u[1] - u[0]) * k as f32 / 4.0;
            s.boxed([at(k) + 0.07, at(k + 1) - 0.07], [0.22, high - 0.2], [front, front + 0.02], plain(0x4a525d, 0.5));
        }
        s.mesh.append(&tube(plot.at(u[0], 0.17, front + 0.14), plot.at(u[1], 0.17, front + 0.14), 0.02, 0.02, 8, BRASS));
        works.thing(plot, u, [0.0, high], [back, front], s, stuff::CHIPBOARD);
    }
    // it turns back to the wall at both ends, with a flap in the left one that's up while there's anybody serving
    works.block(plot, [u1 - 0.5, u1], [0.0, high], [-WING + THICK, back - 0.04], paint, stuff::CHIPBOARD);
    works.block(plot, [u0, u0 + 0.5], [0.0, high], [-7.05, back - 0.04], paint, stuff::CHIPBOARD);
    works.block(plot, [u0, u0 + 0.5], [high, high + 0.88], [-7.1, -7.05], OAK, stuff::TIMBER);
    on_the_bar(works);
    // a shelf over it with glasses hung underneath, and small lights strung along that for Christmas
    let mut s = Sketch::new(plot);
    let (v, w) = ([2.12, 2.18], [-5.86, -5.44]);
    let shelf = [u0 + 0.2, u1 - 0.2];
    s.all_round(shelf, v, w, OAK);
    for u in [shelf[0] + 0.05, middle, shelf[1] - 0.05] {
        s.all_round([u - 0.02, u + 0.02], [v[1], CEILING], [-5.68, -5.62], BLACK);
    }
    let glass = Material::new(Vec3::new(0.55, 0.6, 0.62), 0.05, 0.2, Surface::Plain);
    for k in 0..26 {
        let u = shelf[0] + 0.15 + (shelf[1] - shelf[0] - 0.3) * k as f32 / 25.0;
        for w in [-5.76, -5.54] {
            s.post((u, w), [v[0] - 0.09, v[0] - 0.01], [0.004, 0.004], 3, glass);
            s.post((u, w), [v[0] - 0.2, v[0] - 0.09], [0.034, 0.03], 7, glass);
        }
    }
    for k in 0..36 {
        let u = shelf[0] + 0.05 + (shelf[1] - shelf[0] - 0.1) * k as f32 / 35.0;
        let top = v[0] - 0.02 - 0.05 * (k as f32 * 0.9).sin().abs();
        s.boxed([u - 0.012, u + 0.012], [top - 0.03, top], [w[1], w[1] + 0.024], lit(BULBS[k % 4], 0.8));
    }
    works.thing(plot, shelf, [v[0], CEILING], [-5.68, -5.62], s, stuff::TIMBER);
}

const BULBS: [u32; 4] = [0xff4a3a, 0xffd24a, 0x4ad27a, 0x4a9aff];

/// Four hand pumps, two rails of lit taps, and the till.
fn on_the_bar(works: &mut Works) {
    let plot = plot();
    let ([u0, u1], [back, front], high) = COUNTER;
    let w = 0.5 * (back + front);
    for k in 0..4 {
        let u = u0 + 0.95 + 0.24 * k as f32;
        let mut s = Sketch::new(plot);
        s.all_round([u - 0.05, u + 0.05], [high, high + 0.1], [w - 0.12, w + 0.02], BRASS);
        s.post((u, w - 0.05), [high + 0.1, high + 0.36], [0.018, 0.03], 8, plain(0x15161a, 0.3));
        s.post((u, w - 0.05), [high + 0.36, high + 0.44], [0.03, 0.022], 8, BRASS);
        s.boxed([u - 0.055, u + 0.055], [high + 0.12, high + 0.26], [w + 0.02, w + 0.03], plain([0x7a1f22, 0x1f4a2c, 0x1d2f5a, 0xb8862c][k], 0.4));
        works.thing(plot, [u - 0.05, u + 0.05], [high, high + 0.4], [w - 0.12, w + 0.02], s, Stuff { density: 2500.0, ..stuff::RAILING });
    }
    for from in [u0 + 2.35, u0 + 3.6] {
        let mut s = Sketch::new(plot);
        for u in [from, from + 0.7] {
            s.post((u, w), [high, high + 0.3], [0.028, 0.028], 10, STEEL);
        }
        s.mesh.append(&tube(plot.at(from - 0.06, high + 0.3, w), plot.at(from + 0.76, high + 0.3, w), 0.045, 0.045, 10, STEEL));
        for (k, colour) in [0xc8202a, 0x1f7a3c, 0xe0a020, 0x1f4e9b, 0xd8d8d0].into_iter().enumerate() {
            let u = from + 0.02 + 0.165 * k as f32;
            s.boxed([u - 0.045, u + 0.045], [high + 0.35, high + 0.46], [w - 0.02, w + 0.03], lit(colour, 0.55));
            s.mesh.append(&tube(plot.at(u, high + 0.28, w - 0.04), plot.at(u, high + 0.2, w - 0.1), 0.012, 0.01, 6, STEEL));
        }
        works.thing(plot, [from - 0.05, from + 0.75], [high, high + 0.42], [w - 0.05, w + 0.05], s, stuff::RAILING);
    }
    let u = u1 - 0.3;
    let mut s = Sketch::new(plot);
    s.all_round([u - 0.17, u + 0.17], [high + 0.12, high + 0.38], [back + 0.12, back + 0.15], BLACK);
    s.back([u - 0.15, u + 0.15], [high + 0.14, high + 0.36], back + 0.105, Material::new(Vec3::new(0.12, 0.3, 0.42), 0.4, 0.0, Surface::Lamp));
    s.all_round([u - 0.09, u + 0.09], [high, high + 0.12], [back + 0.1, back + 0.24], BLACK);
    works.thing(plot, [u - 0.17, u + 0.17], [high, high + 0.38], [back + 0.1, back + 0.24], s, stuff::PLASTIC);
}

/// Fridges with lit glass doors behind the bar, and shelves of bottles over them.
fn back_bar(works: &mut Works) {
    let wall = back_wall();
    let mut rng = Rng::new(0xBEE2);
    for k in 0..4 {
        // far enough from the flap for somebody to get round the end of them
        let u = [10.95, 11.83, 12.71, 13.59, 14.47][k..].first_chunk::<2>().copied().unwrap();
        let along = |n: usize| u[0] + (u[1] - u[0]) * (n as f32 + 0.5) / 8.0;
        let mut s = Sketch::new(wall);
        s.all_round(u, [0.0, 0.88], [0.0, 0.5], BLACK);
        s.front([u[0] + 0.05, u[1] - 0.05], [0.12, 0.8], 0.515, Material::new(Vec3::new(0.32, 0.36, 0.38), 0.3, 0.0, Surface::Lamp));
        for n in 0..16 {
            bottle(&mut s, &mut rng, (along(n % 8), 0.14 + 0.34 * (n / 8) as f32, 0.555), 0.24);
        }
        s.all_round(u, [0.88, 0.92], [0.0, 0.6], OAK);
        works.thing(wall, u, [0.0, 0.92], [0.0, 0.56], s, stuff::SHEET);
        let mut s = Sketch::new(wall);
        s.boxed([u[0] + 0.02, u[1] - 0.02], [0.98, 2.3], [0.0, 0.015], Material::new(Vec3::new(0.3, 0.32, 0.33), 0.08, 0.6, Surface::Plain));
        for v in [1.2, 1.62, 2.04] {
            s.boxed(u, [v, v + 0.03], [0.015, 0.2], OAK);
            s.under([u[0] + 0.05, u[1] - 0.05], v - 0.012, [0.05, 0.08], Material { color: GLOW.color * 0.7, ..GLOW });
            // the top shelf hasn't the height for a bottle under the lid
            let tall = if v > 2.0 { 0.24 } else { 0.32 };
            for n in 0..8 {
                bottle(&mut s, &mut rng, (along(n), v + 0.03, 0.12), tall);
            }
        }
        s.boxed(u, [2.32, 2.4], [0.0, 0.24], OAK);
        works.thing(wall, u, [0.98, 2.4], [0.0, 0.2], s, stuff::TIMBER);
    }
}

fn bottle(s: &mut Sketch, rng: &mut Rng, (u, v, w): (f32, f32, f32), tall: f32) {
    let mut one_of = |of: &[u32], rough: f32| plain(of[(rng.f32() * of.len() as f32) as usize % of.len()], rough);
    let glass = one_of(&[0x1f3a1c, 0x5a2e10, 0x9fb4b8, 0x6a1a18, 0xb8862c, 0x233a5a], 0.1);
    let label = one_of(&[0xe8e2d0, 0xd8b04a, 0xe8e8e4, 0x8a1f22], 0.6);
    s.post((u, w), [v, v + 0.62 * tall], [0.034, 0.034], 7, glass);
    s.post((u, w), [v + 0.62 * tall, v + 0.78 * tall], [0.034, 0.013], 7, glass);
    s.post((u, w), [v + 0.78 * tall, v + tall], [0.013, 0.013], 6, glass);
    s.front([u - 0.02, u + 0.02], [v + 0.16 * tall, v + 0.42 * tall], w + 0.042, label);
}

/// A fire of logs in a chimney breast at the end of the room, with a television over it and another by the bay.
fn fire(works: &mut Works) {
    let plot = plot();
    // as it's seen from in the room, looking east
    let ([a, b], out) = HEARTH;
    let breast = askew(plot, (LONG - THICK, -b), (LONG - THICK, -a));
    let long = b - a;
    let middle = 0.5 * long;
    let (left, right) = (middle - 0.5, middle + 0.5);
    let light = colours(false)[1].1;
    for (u, v) in [([0.0, left], [0.0, 1.15]), ([right, long], [0.0, 1.15]), ([0.0, long], [1.15, CEILING])] {
        works.block(breast, u, v, [0.0, out], light, stuff::BRICK);
    }
    let sooty = Material::new(Vec3::new(0.06, 0.03, 0.022), 0.95, 0.0, Surface::Brickwork);
    let stone = Facing::Smooth(0xa8a196).material();
    let mut s = Sketch::new(breast);
    s.front([left, right], [0.0, 1.15], 0.02, sooty);
    s.side(left + 0.012, [0.0, 1.0], [0.0, out], true, sooty);
    s.side(right - 0.012, [0.0, 1.0], [0.0, out], false, sooty);
    for u in [[left - 0.2, left], [right, right + 0.2]] {
        s.boxed(u, [0.0, 1.0], [out, out + 0.06], stone);
    }
    s.boxed([left - 0.2, right + 0.2], [1.0, 1.2], [out - 0.1, out + 0.08], stone);
    s.boxed([left - 0.35, right + 0.35], [1.2, 1.26], [out - 0.02, out + 0.2], OAK);
    works.thing(breast, [left - 0.35, right + 0.35], [1.2, 1.26], [out - 0.02, out + 0.2], s, stuff::TIMBER);
    works.block(breast, [left - 0.3, right + 0.3], [0.0, 0.04], [out, out + 0.45], Facing::Smooth(0x4a4742).material(), stuff::SLAB);
    let mut s = Sketch::new(breast);
    let w = 0.55 * out;
    for k in 0..7 {
        let u = middle - 0.3 + 0.1 * k as f32;
        s.all_round([u - 0.01, u + 0.01], [0.04, 0.32], [w + 0.17, w + 0.19], BLACK);
    }
    s.all_round([middle - 0.32, middle + 0.32], [0.0, 0.13], [w - 0.16, w + 0.18], BLACK);
    s.top([middle - 0.3, middle + 0.3], 0.145, [w - 0.15, w + 0.16], Material::new(Vec3::new(1.0, 0.22, 0.03), 0.5, 0.0, Surface::Lamp));
    let mut rng = Rng::new(0xF17E);
    for k in 0..5 {
        let (v, turn) = (0.19 + 0.075 * (k / 2) as f32, rng.range(-0.08, 0.08));
        let at = w - 0.09 + 0.14 * (k % 2) as f32;
        let log = Material::new(Vec3::new(0.045, 0.025, 0.016) * rng.range(0.8, 1.6), 0.95, 0.0, Surface::Wood);
        s.mesh.append(&tube(breast.at(middle - 0.26, v, at - turn), breast.at(middle + 0.26, v + 0.02, at + turn), 0.05, 0.045, 7, log));
    }
    for _ in 0..11 {
        let (u, w) = (middle + rng.range(-0.24, 0.24), w + rng.range(-0.12, 0.12));
        let tall = rng.range(0.18, 0.42);
        let flame = Material::new(Vec3::new(1.0, rng.range(0.3, 0.55), 0.06), 0.5, 0.0, Surface::Lamp);
        s.post((u, w), [0.2, 0.2 + 0.4 * tall], [0.012, 0.04], 5, flame);
        s.post((u + 0.01, w), [0.2 + 0.4 * tall, 0.2 + tall], [0.04, 0.002], 5, flame);
    }
    works.thing(breast, [middle - 0.32, middle + 0.32], [0.0, 0.34], [w - 0.16, w + 0.19], s, stuff::SHEET);
    screen(works, breast, middle, out);
    let (west, end) = side(0);
    screen(works, askew(west, (end - THICK, -THICK), (end - 2.2, -THICK)), 0.95, 0.0);
}

/// A television on a wall with a match on it.
fn screen(works: &mut Works, frame: Frame, u: f32, w: f32) {
    let mut s = Sketch::new(frame);
    let v = [1.62, 2.3];
    s.boxed([u - 0.6, u + 0.6], v, [w, w + 0.05], BLACK);
    s.front([u - 0.57, u + 0.57], [v[0] + 0.03, v[1] - 0.16], w + 0.062, lit(0x2f8a3a, 0.5));
    s.front([u - 0.57, u + 0.57], [v[1] - 0.16, v[1] - 0.03], w + 0.062, lit(0x6a7a8a, 0.5));
    for k in 0..9 {
        let (x, y) = (u - 0.48 + 0.12 * k as f32, v[0] + 0.08 + 0.055 * ((k * 5) % 7) as f32);
        s.front([x, x + 0.018], [y, y + 0.05], w + 0.074, lit(if k % 2 == 0 { 0xe8e8e8 } else { 0xb01c2c }, 0.5));
    }
    works.thing(frame, [u - 0.6, u + 0.6], v, [w, w + 0.05], s, stuff::PLASTIC);
}

/// Old photographs in dark frames, wherever there's wall for one.
fn pictures(works: &mut Works) {
    let plot = plot();
    let front = askew(plot, (LONG - THICK, -THICK), (THICK, -THICK));
    let pool = Frame { origin: plot.at(0.0, 0.0, -DEEP + THICK), ..plot };
    let from = LONG - THICK;
    for (frame, u, wide) in [(front, from - 6.5, 0.36), (front, from - 9.45, 0.36), (front, from - 12.45, 0.36), (back_wall(), 9.25, 0.42), (pool, 1.2, 0.6), (pool, 8.0, 0.6)] {
        let mut s = Sketch::new(frame);
        let (v, half) = ([1.4, 1.4 + 0.8 * wide], 0.5 * wide);
        s.boxed([u - half, u + half], v, [0.0, 0.03], DARK_OAK);
        s.front([u - half + 0.03, u + half - 0.03], [v[0] + 0.03, v[1] - 0.03], 0.042, plain(0xcfc6b2, 0.6));
        s.front([u - half + 0.07, u + half - 0.07], [v[0] + 0.07, v[0] + 0.45 * wide], 0.054, plain(0x6a6152, 0.6));
        works.thing(frame, [u - half, u + half], v, [0.0, 0.03], s, stuff::SIGN);
    }
}

/// Shades hung over the tables and the pool table, and lights let into the ceiling.
fn lamps(works: &mut Works) {
    let plot = plot();
    let shade = plain(0x2b2f36, 0.5);
    for (u, w) in TABLES.map(|u| (u, -1.42)).into_iter().chain([(0.75, -4.1), (16.0, -4.15)]) {
        let mut s = Sketch::new(plot);
        s.post((u, w), [2.12, CEILING], [0.006, 0.006], 4, BLACK);
        s.post((u, w), [1.96, 2.12], [0.17, 0.05], 12, shade);
        s.post((u, w), [1.945, 1.96], [0.15, 0.15], 12, GLOW);
        works.thing(plot, [u - 0.12, u + 0.12], [1.96, CEILING], [w - 0.12, w + 0.12], s, stuff::LAMP);
    }
    let (u, w) = POOL_TABLE;
    let mut s = Sketch::new(plot);
    s.all_round([u - 0.75, u + 0.75], [1.82, 2.0], [w - 0.2, w + 0.2], plain(0x14402a, 0.5));
    s.under([u - 0.7, u + 0.7], 1.808, [w - 0.16, w + 0.16], Material { color: Vec3::new(1.0, 0.94, 0.82), ..GLOW });
    for x in [u - 0.6, u + 0.6] {
        s.post((x, w), [2.0, CEILING], [0.006, 0.006], 4, BLACK);
    }
    works.thing(plot, [u - 0.75, u + 0.75], [1.82, CEILING], [w - 0.2, w + 0.2], s, stuff::LAMP);
    for u in [2.4, 5.8, 9.2, 12.6, 16.0] {
        for w in [-3.1, -7.2] {
            let mut s = Sketch::new(plot);
            s.under([u - 0.07, u + 0.07], CEILING - 0.012, [w - 0.07, w + 0.07], GLOW);
            works.thing(plot, [u - 0.07, u + 0.07], [CEILING - 0.012, CEILING - 0.004], [w - 0.07, w + 0.07], s, stuff::LAMP);
        }
    }
}

const KEY: u64 = 0xC205_0000;

/// A table, a chair, a bar stool, an armchair, the pool table, a fruit machine, a Christmas tree, a picnic table and a shut parasol.
fn kits() -> &'static [Arc<Kit>; 9] {
    static KITS: OnceLock<[Arc<Kit>; 9]> = OnceLock::new();
    KITS.get_or_init(|| [table(), chair(), stool(), armchair(), pool(), fruit_machine(), tree(), picnic(), parasol()].map(Arc::new))
}

/// One of the tables on the patio, with its parasol shut for the winter.
pub fn out_of_doors(works: &mut Works, frame: Frame) {
    works.stand(KEY + 7, &kits()[7], frame, (0.0, 0.0, 0.0), FRAC_PI_2);
    works.stand(KEY + 8, &kits()[8], frame, (0.0, 0.752, 0.0), 0.0);
}

fn table() -> Kit {
    let mut k = Kit::default();
    part(&mut k, Vec3::new(-0.36, 0.0, -0.36), Vec3::new(0.36, 0.76, 0.36), Stuff { density: 90.0, ..stuff::TIMBER }, |s| {
        s.all_round([-0.38, 0.38], [0.72, 0.76], [-0.38, 0.38], OAK);
        s.post((0.0, 0.0), [0.03, 0.72], [0.035, 0.035], 10, BLACK);
        s.post((0.0, 0.0), [0.0, 0.03], [0.24, 0.22], 14, BLACK);
        // a couple of drinks, one of them nearly gone
        let beer = Material::new(Vec3::new(0.32, 0.13, 0.02), 0.1, 0.0, Surface::Plain);
        for (u, w, full) in [(-0.16, 0.14, 0.85), (0.2, -0.12, 0.25)] {
            s.boxed([u - 0.05, u + 0.05], [0.76, 0.772], [w - 0.05, w + 0.05], plain(0xc8b89a, 0.9));
            s.post((u, w), [0.772, 0.772 + 0.14 * full], [0.03, 0.036], 10, beer);
            s.post((u, w), [0.772 + 0.14 * full, 0.785 + 0.14 * full], [0.036, 0.036], 10, plain(0xf0ead8, 0.8));
        }
    });
    k
}

fn chair() -> Kit {
    let mut k = Kit::default();
    let cloth = Material::new(ink(0x5a6068) * 0.7, 0.9, 0.0, Surface::Cloth);
    part(&mut k, Vec3::new(-0.21, 0.0, -0.22), Vec3::new(0.21, 0.88, 0.21), Stuff { density: 45.0, ..stuff::STOOL }, |s| {
        for u in [-0.19, 0.16] {
            s.all_round([u, u + 0.03], [0.0, 0.43], [0.16, 0.19], DARK_OAK);
            s.all_round([u, u + 0.03], [0.0, 0.88], [-0.21, -0.18], DARK_OAK);
        }
        s.all_round([-0.21, 0.21], [0.43, 0.48], [-0.2, 0.21], cloth);
        for v in [0.6, 0.78] {
            s.all_round([-0.17, 0.17], [v, v + 0.07], [-0.21, -0.185], DARK_OAK);
        }
    });
    k
}

fn stool() -> Kit {
    let mut k = Kit::default();
    part(&mut k, Vec3::new(-0.18, 0.0, -0.18), Vec3::new(0.18, 0.75, 0.18), Stuff { density: 90.0, ..stuff::STOOL }, |s| {
        s.post((0.0, 0.0), [0.69, 0.75], [0.18, 0.175], 14, Material::new(ink(0x3a3d44) * 0.8, 0.6, 0.0, Surface::Plain));
        let corners = [(-0.155, -0.155), (0.155, -0.155), (0.155, 0.155), (-0.155, 0.155)];
        for (n, a) in corners.into_iter().enumerate() {
            let b = corners[(n + 1) % 4];
            s.mesh.append(&tube(Vec3::new(a.0 * 1.1, 0.0, a.1 * 1.1), Vec3::new(a.0 * 0.68, 0.69, a.1 * 0.68), 0.017, 0.017, 6, DARK_OAK));
            s.mesh.append(&tube(Vec3::new(a.0, 0.24, a.1), Vec3::new(b.0, 0.24, b.1), 0.011, 0.011, 5, DARK_OAK));
        }
    });
    k
}

fn armchair() -> Kit {
    let mut k = Kit::default();
    let hide = Material::new(ink(0x5a2f1c) * 0.7, 0.45, 0.0, Surface::Plain);
    part(&mut k, Vec3::new(-0.38, 0.0, -0.4), Vec3::new(0.38, 0.86, 0.36), Stuff { density: 70.0, ..stuff::CLOTH }, |s| {
        let mut soft = |low: (f32, f32, f32), high: (f32, f32, f32), round: f32| s.mesh.append(&glengine::rounded_box(low.into(), high.into(), round, hide));
        soft((-0.26, 0.1, -0.3), (0.26, 0.42, 0.36), 0.05);
        soft((-0.38, 0.08, -0.4), (0.38, 0.86, -0.24), 0.07);
        for u in [-0.38, 0.25] {
            soft((u, 0.08, -0.3), (u + 0.13, 0.6, 0.36), 0.05);
        }
        for (u, w) in [(-0.33, -0.33), (0.33, -0.33), (-0.33, 0.3), (0.33, 0.3)] {
            s.post((u, w), [0.0, 0.1], [0.02, 0.03], 6, DARK_OAK);
        }
    });
    k
}

/// Six feet of table with a game left half way through and a cue across it.
fn pool() -> Kit {
    let mut k = Kit::default();
    let (x, z) = (1.02, 0.58);
    part(&mut k, Vec3::new(-x, 0.0, -z), Vec3::new(x, 0.84, z), Stuff { density: 260.0, ..stuff::TIMBER }, |s| {
        s.all_round([-x + 0.1, x - 0.1], [0.42, 0.76], [-z + 0.1, z - 0.1], DARK_OAK);
        for u in [-x + 0.12, x - 0.28] {
            for w in [-z + 0.12, z - 0.28] {
                s.all_round([u, u + 0.16], [0.0, 0.42], [w, w + 0.16], DARK_OAK);
            }
        }
        s.all_round([-x + 0.08, x - 0.08], [0.76, 0.79], [-z + 0.08, z - 0.08], Material::new(ink(0x1f6a3c) * 0.75, 1.0, 0.0, Surface::Cloth));
        for (u, w) in [([-x, x], [-z, -z + 0.1]), ([-x, x], [z - 0.1, z]), ([-x, -x + 0.1], [-z + 0.1, z - 0.1]), ([x - 0.1, x], [-z + 0.1, z - 0.1])] {
            s.all_round(u, [0.76, 0.84], w, OAK);
        }
        for u in [-x + 0.13, 0.0, x - 0.13] {
            for w in [-z + 0.13, z - 0.13] {
                s.post((u, w), [0.79, 0.8], [0.05, 0.05], 10, BLACK);
            }
        }
        let mut rng = Rng::new(0x8BA1);
        for colour in [0xb01c22, 0xe0b020, 0xb01c22, 0xe0b020, 0xb01c22, 0xe0b020, 0xb01c22, 0x111214, 0xf2f0e8] {
            let at = Vec3::new(rng.range(-0.72, 0.72), 0.816, rng.range(-0.3, 0.3));
            let mut ball = MeshData::sphere(0.0255, 10, 7, plain(colour, 0.12));
            ball.vertices.iter_mut().for_each(|v| v.position = (Vec3::from(v.position) + at).to_array());
            s.mesh.append(&ball);
        }
        s.mesh.append(&tube(Vec3::new(-0.62, 0.853, -0.5), Vec3::new(0.78, 0.85, -0.44), 0.014, 0.006, 6, OAK));
    });
    k
}

fn fruit_machine() -> Kit {
    let mut k = Kit::default();
    part(&mut k, Vec3::new(-0.32, 0.0, -0.3), Vec3::new(0.32, 1.85, 0.3), Stuff { density: 260.0, ..stuff::SHEET }, |s| {
        s.all_round([-0.32, 0.32], [0.0, 1.85], [-0.3, 0.28], BLACK);
        s.boxed([-0.29, 0.29], [1.42, 1.8], [0.28, 0.295], lit(0xb01c5a, 0.6));
        fascias::centred(s, "JACKPOT", [-0.26, 0.26], (1.56, 0.31), 0.12, Hand::Slab, lit(0xffd24a, 0.6), 0.0);
        s.boxed([-0.27, 0.27], [0.92, 1.36], [0.28, 0.295], lit(0x1f3a8a, 0.6));
        for (n, fruit) in [0xd01c2a, 0xe0a020, 0x2f8a3a].into_iter().enumerate() {
            let u = -0.2 + 0.14 * n as f32;
            s.boxed([u, u + 0.12], [1.02, 1.24], [0.295, 0.31], lit(0xf4f0e0, 0.6));
            s.boxed([u + 0.03, u + 0.09], [1.09, 1.17], [0.31, 0.325], lit(fruit, 0.6));
        }
        s.boxed([-0.28, 0.28], [0.78, 0.86], [0.28, 0.42], STEEL);
        for n in 0..5 {
            let u = -0.22 + 0.1 * n as f32;
            s.boxed([u, u + 0.06], [0.86, 0.875], [0.33, 0.38], lit(BULBS[n % 4], 0.6));
        }
    });
    k
}

fn tree() -> Kit {
    let mut k = Kit::default();
    let mut rng = Rng::new(0x2412);
    part(&mut k, Vec3::new(-0.35, 0.0, -0.35), Vec3::new(0.35, 1.8, 0.35), Stuff { density: 25.0, ..stuff::CLOTH }, |s| {
        s.post((0.0, 0.0), [0.0, 0.26], [0.13, 0.17], 12, plain(0x7a1f22, 0.5));
        s.post((0.0, 0.0), [0.26, 1.75], [0.02, 0.006], 6, DARK_OAK);
        for _ in 0..340 {
            let up = rng.f32().powf(1.3);
            let (a, r) = (rng.range(0.0, TAU), (0.44 * (1.0 - up) + 0.03) * rng.range(0.55, 1.0));
            let green = Material::new(Vec3::new(0.02, 0.07, 0.025) * rng.range(0.7, 1.5), 0.8, 0.0, Surface::Foliage);
            furniture::spray(&mut s.mesh, &mut rng, Vec3::new(r * a.cos(), 0.32 + 1.4 * up, r * a.sin()), Vec3::new(a.cos(), 0.35, a.sin()).normalize(), 0.13, green);
        }
        for n in 0..34 {
            let up = n as f32 / 33.0;
            let (v, a, r) = (0.38 + 1.3 * up, 31.0 * up, 0.44 * (1.0 - up) + 0.04);
            let (u, w) = (r * a.cos(), r * a.sin());
            s.all_round([u - 0.012, u + 0.012], [v, v + 0.024], [w - 0.012, w + 0.012], lit(BULBS[n % 4], 0.9));
        }
        s.post((0.0, 0.0), [1.75, 1.86], [0.05, 0.005], 5, GOLD);
    });
    k
}

fn picnic() -> Kit {
    let mut k = Kit::default();
    let deal = Material::new(Vec3::new(0.26, 0.19, 0.12), 0.7, 0.0, Surface::Wood);
    part(&mut k, Vec3::new(-0.75, 0.0, -0.7), Vec3::new(0.75, 0.75, 0.7), Stuff { density: 45.0, ..stuff::TIMBER }, |s| {
        for n in 0..5 {
            let w = -0.36 + 0.146 * n as f32;
            s.all_round([-0.75, 0.75], [0.71, 0.75], [w, w + 0.136], deal);
        }
        for w in [-0.7, 0.44] {
            s.all_round([-0.75, 0.75], [0.42, 0.46], [w, w + 0.26], deal);
        }
        for u in [-0.55, 0.47] {
            s.all_round([u, u + 0.08], [0.36, 0.42], [-0.7, 0.7], deal);
            for way in [1.0f32, -1.0] {
                s.mesh.append(&tube(Vec3::new(u + 0.04, 0.0, 0.62 * way), Vec3::new(u + 0.04, 0.71, 0.24 * way), 0.045, 0.045, 4, deal));
            }
        }
    });
    k
}

fn parasol() -> Kit {
    let mut k = Kit::default();
    let cloth = plain(0x3a4048, 0.9);
    part(&mut k, Vec3::new(-0.09, 0.0, -0.09), Vec3::new(0.09, 2.0, 0.09), Stuff { density: 60.0, ..stuff::CLOTH }, |s| {
        s.post((0.0, 0.0), [0.0, 2.0], [0.02, 0.02], 8, OAK);
        s.post((0.0, 0.0), [0.75, 0.95], [0.1, 0.12], 8, cloth);
        s.post((0.0, 0.0), [0.95, 1.96], [0.12, 0.03], 8, cloth);
    });
    k
}

/// Who's in: two behind the bar and seven in front of it, all of them grown up.
pub fn place() -> Place {
    let plot = plot();
    let (east, south) = (plot.along, plot.out);
    let part = |does: Does, (u, w): (f32, f32), facing: Vec3| Part { does, at: plot.at(u, 0.0, w), facing };
    let parts = vec![
        part(Does::Pulls, (11.1, -6.6), south),
        part(Does::Pulls, (13.6, -6.7), south),
        part(Does::Sits(0.75), (STOOLS[1], -4.82), -south),
        part(Does::Drinks, (13.4, -4.75), -south),
        part(Does::Sits(0.46), (TABLES[0], -0.72), -south),
        part(Does::Sits(0.48), (TABLES[0] - 0.32, -2.2), south),
        part(Does::Sits(0.46), (TABLES[2], -0.72), -south),
        part(Does::Sits(0.42), (16.45, -3.2), east),
        part(Does::Drinks, (5.3, -9.7), -east),
    ];
    let corners = [(-1.2, 1.4), (LONG + 0.2, 1.4), (LONG + 0.2, -DEEP - 1.4), (-1.2, -DEEP - 1.4)].map(|(u, w)| { let at = plot.at(u, 0.0, w); Vec2::new(at.x, at.z) });
    // out at the corner, over towards the lights and off up Hagley Road
    let out = [(3.5, 0.9), (-0.6, 2.2), (-3.6, -3.0), (-5.4, -14.0), (-9.0, -34.0), (-13.0, -52.0)].map(|at| on_ground(plot, at).origin).to_vec();
    Place { middle: plot.at(0.5 * LONG, 0.0, -0.5 * DEEP), low: corners.into_iter().reduce(Vec2::min).unwrap(), high: corners.into_iter().reduce(Vec2::max).unwrap(), floor: FLOOR, parts, shelves: Vec::new(), out }
}

#[cfg(test)]
mod tests {
    use super::super::check::{clashes, Walk};
    use super::*;
    use crate::shop::outside::town;
    use glengine::physics::{Body, Shape};

    /// The square it's all in, with the ground round it.
    const SQUARE: (i32, i32) = (10, 14);

    #[test]
    fn its_square_costs_what_it_says_in_town_md() {
        let of = |works: Works| {
            let solids = works.solids().len();
            let contents = works.contents(Vec3::ZERO);
            let kits: usize = contents.kits.iter().map(|stood| stood.kit.mesh.indices.len()).sum();
            (solids, (contents.solids.iter().map(|solid| solid.mesh.indices.len()).sum::<usize>() + kits) / 3)
        };
        let mut own = Works::default();
        super::super::cross::build(&mut own);
        let (all, own) = (of(town::near(SQUARE)), of(own));
        println!("the Cross's square: {} solid things and {} triangles, {} and {} of them its own", all.0, all.1, own.0, own.1);
        assert!(own.0 < 700 && own.1 < 60_000, "{own:?}");
    }

    #[test]
    fn nothing_thats_stood_in_the_cross_is_in_anything_else() {
        let contents = town::near(SQUARE).contents(Vec3::ZERO);
        let inside = |at: Vec3| { let d = at - plot().origin; (0.0..LONG).contains(&d.dot(plot().along)) && (-DEEP..0.0).contains(&d.dot(plot().out)) };
        let stood: Vec<(String, Body)> = contents
            .kits
            .iter()
            .enumerate()
            .filter(|(_, stood)| inside(stood.at))
            .flat_map(|(n, stood)| {
                let turn = glengine::glam::Quat::from_rotation_y(stood.turn);
                stood.kit.parts.iter().map(move |part| (format!("{:x}, the {n}th", stood.key), Body::new_static(Shape::cuboid((part.high - part.low) * 0.5)).with_position(stood.at + turn * ((part.low + part.high) * 0.5)).with_rotation(turn))).collect::<Vec<_>>()
            })
            .collect();
        assert!(stood.len() > 20, "{} things in it", stood.len());
        let mut wrong = clashes(&stood, &stood, 0.03);
        let built: Vec<(String, Body)> = contents.solids.into_iter().map(|solid| (format!("something built at {}", solid.body.position), solid.body)).collect();
        wrong.extend(clashes(&stood, &built, 0.05));
        assert!(wrong.is_empty(), "{} of them: {:#?}", wrong.len(), &wrong[..wrong.len().min(20)]);
    }

    #[test]
    fn everywhere_in_the_cross_can_be_walked_to_from_the_road_by_any_of_its_doors() {
        let solids = town::near(SQUARE).solids();
        let plot = plot();
        let within = |at: Vec2| { let d = Vec3::new(at.x, 0.0, at.y) - plot.origin.with_y(0.0); let (u, w) = (d.dot(plot.along), d.dot(plot.out)); (0.0..LONG).contains(&u) && (-DEEP..0.0).contains(&w) };
        let height = |at: Vec2| if within(at) { FLOOR } else { town::lie(at) };
        let corner = |u: f32, w: f32| { let at = plot.at(u, 0.0, w); Vec2::new(at.x, at.z) };
        let bounds = (Vec2::new(644.0, 899.5), Vec2::new(676.0, 936.0));
        let place = place();
        let doors = [("the corner", corner(super::super::cross::DOORS[0], 1.1)), ("the east end", corner(super::super::cross::DOORS[1], 1.1)), ("the car park", corner(LONG - super::super::cross::CAR_PARK_DOOR, -DEEP - 1.1))];
        for (door, from) in doors {
            let walk = Walk::new(&solids, bounds, height, from);
            // whoever's on a seat gets there past whoever's beside them, and not by walking over it
            let mut wanted: Vec<(String, Vec3)> = place.parts.iter().filter(|part| !matches!(part.does, Does::Sits(_))).map(|part| (format!("{:?}", part.does), part.at)).collect();
            for (name, (u, w)) in [("the fire", (17.0, -4.15)), ("the doors at the end", (16.5, -7.4)), ("the bay", (1.0, -5.3)), ("the pool table", (3.4, -11.2)), ("the fruit machine", (7.9, -9.35)), ("the patio", (-0.9, -14.0)), ("the car park", (10.0, -18.0))] {
                wanted.push((name.into(), plot.at(u, 0.0, w)));
            }
            let shut: Vec<&(String, Vec3)> = wanted.iter().filter(|(_, at)| !walk.reaches(*at)).collect();
            assert!(shut.is_empty(), "from {door}, {} of {} can't be got to: {shut:#?}", shut.len(), wanted.len());
            let holes = walk.holes();
            assert!(holes.is_empty(), "from {door} there's nothing underfoot at {} places, {:?} the first", holes.len(), &holes[..holes.len().min(12)]);
        }
    }
}
