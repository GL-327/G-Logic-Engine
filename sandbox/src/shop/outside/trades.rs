//! What's in the shops, as much of it as is seen through the glass or from inside the door: each trade's walls and floor, its lamps,
//! and the counters, rails, shelves and tables it'd have. Which trade's in which shop is known; how each is laid out is a guess.

use super::fascias::{self, Hand};
use super::scene::Frame;
use super::shopfronts::{boxed_up, Inside, Shop, Style};
use super::terrace;
use super::windows::chance;
use super::works::{paint, Sketch, Works};
use crate::shop::goods::ink;
use crate::shop::stuff::{self, Stuff};
use glengine::glam::Vec3;
use glengine::physics::Rng;
use glengine::render::{Material, MeshData, Surface};
use glengine::{tube, Kit};
use std::sync::{Arc, LazyLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trade {
    /// To let: bare boards and a ladder.
    Empty,
    /// The side window of the shop round the corner.
    Through,
    Clothes,
    Charity,
    Cafe,
    Restaurant,
    Takeaway,
    Bar,
    Bank,
    /// Desks and house cards or brochures.
    Office,
    Barber,
    Nails,
    Jeweller,
    Optician,
    Phones,
    Cards,
    Food,
    Greengrocer,
    Butcher,
    Bakery,
    Florist,
    Amusements,
    Furniture,
    /// Aisles of everything.
    Variety,
}

fn plain(hex: u32, rough: f32) -> Material {
    Material::new(ink(hex) * 0.82, rough, 0.0, Surface::Plain)
}
fn wood(hex: u32) -> Material {
    Material::new(ink(hex) * 0.8, 0.5, 0.0, Surface::Wood)
}
const STEEL: Material = Material::new(Vec3::new(0.5, 0.51, 0.53), 0.3, 1.0, Surface::Metal);
const BLACK: Material = Material::new(Vec3::new(0.02, 0.021, 0.024), 0.4, 0.0, Surface::Plain);
const LAMP: Material = Material::new(Vec3::new(1.0, 0.95, 0.86), 0.5, 0.0, Surface::Lamp);
const SCREEN: Material = Material::new(Vec3::new(0.12, 0.3, 0.55), 0.4, 0.0, Surface::Lamp);

/// Packets and jars, clothes and covers.
const GOODS: [u32; 14] = [0xc8202a, 0x1f4e9b, 0xf1c40f, 0x2f7d46, 0xe8e4da, 0x7a3a8c, 0xe07a24, 0x2b2b30, 0x5fa8c8, 0xd98aa5, 0x8a5a34, 0xb7c94a, 0xf4f1ea, 0x99343f];
const CLOTHES: [u32; 14] = [0x23314f, 0x8a8f98, 0x5a2230, 0xd8d2c4, 0x2c2c30, 0x6f7f58, 0xb98a5c, 0xc7a3a8, 0x3f5f7a, 0xeeeae0, 0x7d3b2c, 0x4a4038, 0x9fb3bf, 0xc9b458];

struct Fitter<'a> {
    works: &'a mut Works,
    inside: &'a Inside,
    /// Where along the front the door is, and how far in from the pavement has to be clear for it.
    door: f32,
    path: f32,
    rng: Rng,
}

pub fn fit(works: &mut Works, inside: &Inside, shop: &Shop) {
    if shop.style == Style::Passage {
        return;
    }
    if shop.trade == Trade::Through {
        return show_window(works, inside, shop);
    }
    let seed = (chance(inside.frame.at(inside.u[0], 0.0, 0.0), 9.0) * 1e6) as u64 + 1;
    let door = match shop.style {
        Style::Splayed | Style::Arches(_) => 0.5,
        _ => shop.door,
    };
    let mut f = Fitter { works, inside, door: inside.u[0] + (inside.u[1] - inside.u[0]) * door, path: 2.1f32.max(shop.back + 1.5), rng: Rng::new(seed) };
    let (floor, walls, warm) = f.finishes(shop.trade);
    f.shell(floor, walls, warm);
    let accent = paint(shop.sign).material();
    match shop.trade {
        Trade::Empty | Trade::Through => f.empty(),
        Trade::Clothes => f.clothes(true),
        Trade::Charity => f.clothes(false),
        Trade::Cafe => f.tables(accent, true),
        Trade::Restaurant => f.tables(accent, false),
        Trade::Takeaway => f.takeaway(accent),
        Trade::Bar => f.bar(),
        Trade::Bank => f.bank(accent),
        Trade::Office => f.office(accent),
        Trade::Barber => f.barber(false),
        Trade::Nails => f.barber(true),
        Trade::Jeweller | Trade::Optician | Trade::Phones => f.cases(accent, shop.trade),
        Trade::Cards | Trade::Food | Trade::Variety => f.aisles(accent, shop.trade),
        Trade::Greengrocer => f.greengrocer(),
        Trade::Butcher | Trade::Bakery => f.served(accent, shop.trade),
        Trade::Florist => f.florist(),
        Trade::Amusements => f.amusements(),
        Trade::Furniture => f.furniture(),
    }
}

/// A shallow window with a board behind it and pictures on that.
fn show_window(works: &mut Works, inside: &Inside, shop: &Shop) {
    let (frame, [a, b]) = (inside.frame, inside.u);
    let (floor, ceiling, deep) = (inside.floor, inside.ceiling, inside.deep);
    works.block(frame, [a, b], [floor - 0.3, floor + 0.3], [-deep, -0.3], wood(0xb8a080), stuff::CHIPBOARD);
    works.block(frame, [a, b], [ceiling, ceiling + 0.06], [-deep, -0.14], plain(0xf1efe9, 0.9), stuff::TILES);
    let mut s = Sketch::new(frame);
    let board = paint(shop.sign).material();
    s.front([a, b], [floor, ceiling], -deep + 0.05, Material { color: board.color * 0.6 + 0.25, ..board });
    let count = ((b - a) / 1.5).max(1.0) as usize;
    for k in 0..count {
        let u = a + (b - a) * (k as f32 + 0.5) / count as f32;
        let half = (0.36 * (b - a) / count as f32).min(0.55);
        s.boxed([u - half, u + half], [floor + 0.7, floor + 2.2], [-deep + 0.05, -deep + 0.09], plain(0xf4f2ec, 0.6));
        let picture = plain(GOODS[(chance(frame.at(u, 0.0, 0.0), 4.0) * GOODS.len() as f32) as usize % GOODS.len()], 0.5);
        s.front([u - half + 0.05, u + half - 0.05], [floor + 1.0, floor + 2.1], -deep + 0.092, Material { color: picture.color * 0.7 + 0.12, ..picture });
    }
    works.thing(frame, [a, b], [floor, ceiling], [-deep - 0.05, -deep + 0.05], s, stuff::BOARD);
}

/// What hangs close behind a pane of a shop's window, which is most of what's seen of it by day: posters, blinds, a curtain across
/// the bottom half, or film over nearly all of it.
pub fn dress_pane(works: &mut Works, frame: Frame, u: [f32; 2], v: [f32; 2], shop: &Shop) {
    let (wide, tall) = (u[1] - u[0], v[1] - v[0]);
    if wide < 0.5 || tall < 0.9 {
        return;
    }
    let mut rng = Rng::new((chance(frame.at(u[0], v[0], 0.0), 21.0) * 1e6) as u64 + 1);
    let own = plain(shop.sign, 0.6);
    let hang = |works: &mut Works, u: [f32; 2], v: [f32; 2], back: f32, s: Sketch, stuff: Stuff| works.thing(frame, u, v, [-back - 0.004, -back], s, stuff);
    let words: &[&str] = match shop.trade {
        Trade::Clothes => &["SALE", "NEW IN", "UP TO 50% OFF", "SALE"],
        Trade::Charity => &["DONATE HERE", "GIFT AID IT", "VOLUNTEER", "THANK YOU"],
        Trade::Cafe => &["BREAKFAST", "TOASTIES", "COFFEE & CAKE", "HOT DRINKS"],
        Trade::Restaurant => &["MENU", "LUNCH", "BOOK A TABLE"],
        Trade::Takeaway => &["MEAL DEAL", "BOX MEALS", "WE DELIVER", "ANY 2 FOR £10"],
        Trade::Bank => &["MORTGAGES", "SAVINGS", "HERE TO HELP"],
        Trade::Office => &["CALL IN", "FREE ADVICE", "WE'RE OPEN"],
        Trade::Barber => &["CUTS FROM £12", "WALK IN", "HOT TOWEL SHAVE"],
        Trade::Nails => &["GEL & ACRYLIC", "MANICURE", "LASHES & BROWS"],
        Trade::Jeweller => &["REPAIRS", "WE BUY GOLD", "BATTERIES"],
        Trade::Optician => &["EYE TESTS", "2 FOR 1", "HEARING"],
        Trade::Phones => &["REPAIRS", "UNLOCKING", "SIM FREE", "SCREENS £39"],
        Trade::Cards => &["CARDS £1", "GIFTS", "BALLOONS"],
        // a wine merchant's been there 200 years without
        Trade::Food | Trade::Variety if shop.hand == Hand::Serif => &[],
        Trade::Food | Trade::Variety => &["HALF PRICE", "2 FOR £3", "BIG BRANDS", "ONLY £1"],
        Trade::Butcher => &["LOCAL BEEF", "BBQ PACKS"],
        Trade::Bakery => &["BAKED TODAY", "2 FOR £2.50", "PIES"],
        Trade::Furniture => &["SALE", "BEDS", "HALF PRICE"],
        Trade::Amusements => &["JACKPOT £500", "BIG PRIZES", "OPEN LATE"],
        Trade::Empty | Trade::Through | Trade::Bar | Trade::Greengrocer | Trade::Florist => &[],
    };
    match shop.trade {
        // you're not to see in
        Trade::Amusements => {
            let up = v[0] + 0.78 * tall;
            let mut s = Sketch::new(frame);
            s.front([u[0], u[1]], [v[0], up], -0.024, own);
            s.back([u[0], u[1]], [v[0], up], -0.03, own);
            let gold = plain(0xf0c020, 0.5);
            let every = rng.range(0.34, 0.4);
            let mut at = u[0] + 0.2;
            while at + 0.12 < u[1] {
                let level = v[0] + rng.range(0.1, 0.34) * tall;
                let r = rng.range(0.05, 0.12);
                let round: Vec<[f32; 3]> = (0..10).map(|k| std::f32::consts::TAU * k as f32 / 10.0).map(|a| [at + r * a.cos(), level + r * a.sin(), -0.022]).collect();
                s.face(&round, if rng.f32() < 0.6 { gold } else { plain(0xd83a86, 0.5) });
                at += every;
            }
            fascias::centred(&mut s, words[(rng.f32() * words.len() as f32) as usize % words.len()], [u[0] + 0.06, u[1] - 0.06], (v[0] + 0.52 * tall, -0.022), 0.3, Hand::Slab, gold, 0.0);
            return hang(works, u, [v[0], up], 0.026, s, stuff::BOARD);
        }
        // a curtain on a rail across the bottom half
        Trade::Bar | Trade::Restaurant if rng.f32() < 0.75 => {
            let cloth = Material { surface: Surface::Cloth, roughness: 1.0, ..plain([0x5a1c22, 0xe4dccb, 0x2c3a34][(chance(frame.origin, 3.0) * 3.0) as usize % 3], 1.0) };
            let up = v[0] + 0.42 * tall;
            let folds = (wide / 0.07) as usize;
            let mut s = Sketch::new(frame);
            for k in 0..folds {
                let (a, b) = (u[0] + wide * k as f32 / folds as f32, u[0] + wide * (k + 1) as f32 / folds as f32);
                let (p, q) = if k % 2 == 0 { (-0.1, -0.13) } else { (-0.13, -0.1) };
                s.face(&[[a, v[0], p], [b, v[0], q], [b, up, q], [a, up, p]], cloth);
                s.face(&[[b, v[0], q], [a, v[0], p], [a, up, p], [b, up, q]], cloth);
            }
            s.boxed(u, [up, up + 0.02], [-0.12, -0.1], plain(0xb08a3a, 0.3));
            hang(works, u, [v[0], up], 0.1, s, stuff::CLOTH);
        }
        // slats hung from the top
        Trade::Bank | Trade::Office if rng.f32() < 0.45 => {
            let slat = plain(0xd9d6cc, 0.9);
            let mut s = Sketch::new(frame);
            let count = (wide / 0.12) as usize;
            for k in 0..count {
                let at = u[0] + 0.06 + 0.12 * k as f32;
                let ends = [[at - 0.045, -0.24], [at + 0.045, -0.2]];
                let face = |s: &mut Sketch, [a, b]: [[f32; 2]; 2]| s.face(&[[a[0], v[0] + 0.03, a[1]], [b[0], v[0] + 0.03, b[1]], [b[0], v[1], b[1]], [a[0], v[1], a[1]]], slat);
                face(&mut s, ends);
                face(&mut s, [ends[1], ends[0]]);
            }
            return hang(works, u, [v[0] + 0.03, v[1]], 0.22, s, stuff::CLOTH);
        }
        _ => {}
    }
    if words.is_empty() || rng.f32() < 0.2 {
        return;
    }
    let big = matches!(shop.trade, Trade::Variety | Trade::Food | Trade::Takeaway | Trade::Furniture | Trade::Phones);
    let half = if big { (0.42 * wide).min(0.62) } else { rng.range(0.2, 0.32).min(0.4 * wide) };
    let high = (if big { half * 1.3 } else { half * 2.8 }).min(0.8 * tall);
    let middle = u[0] + half + 0.05 + rng.f32() * (wide - 2.0 * half - 0.1);
    let foot = v[0] + if big { tall - high - 0.08 } else { rng.range(0.12, 0.75) * (tall - high) };
    let (poster, up) = ([middle - half, middle + half], [foot, foot + high]);
    let mut s = Sketch::new(frame);
    let paper = plain(0xf0ede4, 0.7);
    let red = plain(0xc8161d, 0.6);
    let ground = if matches!(shop.trade, Trade::Clothes | Trade::Furniture | Trade::Variety) { red } else if rng.f32() < 0.5 { own } else { paper };
    let ink = if ground.color.max_element() > 0.5 { plain(0x1c1d20, 0.6) } else { paper };
    s.front(poster, up, -0.044, ground);
    s.back(poster, up, -0.05, paper);
    fascias::centred(&mut s, words[(rng.f32() * words.len() as f32) as usize % words.len()], [poster[0] + 0.03, poster[1] - 0.03], (foot + 0.7 * high, -0.043), 0.2 * high, Hand::Bold, ink, 0.0);
    // a photograph of something, and what it says about it
    let picture = [plain(GOODS[(rng.f32() * 14.0) as usize % 14], 0.6), plain(GOODS[(rng.f32() * 14.0) as usize % 14], 0.6)];
    let across = |a: f32, b: f32| [poster[0] + 2.0 * half * a, poster[0] + 2.0 * half * b];
    s.front(across(0.08, 0.92), [foot + 0.24 * high, foot + 0.64 * high], -0.043, Material { color: picture[0].color * 0.6 + 0.12, ..picture[0] });
    s.front(across(0.2, 0.66), [foot + 0.24 * high, foot + 0.5 * high], -0.042, picture[1]);
    for line in 0..3 {
        let at = foot + high * (0.06 + 0.055 * line as f32);
        s.front(across(0.1, rng.range(0.6, 0.9)), [at, at + 0.022 * high], -0.043, ink);
    }
    hang(works, poster, up, 0.046, s, stuff::BOARD);
}

impl Fitter<'_> {
    /// Its floor, its walls and how warm its lamps are.
    fn finishes(&mut self, trade: Trade) -> (Material, u32, Vec3) {
        let vinyl = |hex: u32| Material::new(ink(hex) * 0.8, 0.25, 0.0, Surface::Vinyl);
        let carpet = |hex: u32| Material::new(ink(hex) * 0.8, 1.0, 0.0, Surface::Cloth);
        let (cool, warm) = (Vec3::new(1.0, 0.98, 0.94), Vec3::new(1.0, 0.87, 0.68));
        match trade {
            Trade::Empty | Trade::Through => (wood(0x8a7a66), 0xb8b2a4, cool),
            Trade::Clothes => (wood(0xa88460), 0xcfc9bb, cool),
            Trade::Charity => (carpet(0x5a6470), 0xc9c2ae, cool),
            Trade::Cafe => (wood(0x7a5638), 0xb9a88c, warm),
            Trade::Restaurant => (wood(0x5e4028), 0x9c4a34, warm),
            Trade::Takeaway => (vinyl(0xb8ab98), 0xc4beb0, cool),
            Trade::Bar => (wood(0x4a3220), 0x4e3a2c, warm),
            Trade::Bank | Trade::Office => (carpet(0x5c6068), 0xc6c4bc, cool),
            Trade::Barber | Trade::Nails => (vinyl(0xc8c4bc), 0xbfb9ac, cool),
            Trade::Jeweller => (carpet(0x6a2030), 0xe2d8c0, warm),
            Trade::Optician | Trade::Phones => (vinyl(0xc9c6c0), 0xcac8c0, cool),
            Trade::Amusements => (carpet(0x5a1a48), 0x3a2a5a, warm),
            Trade::Furniture => (carpet(0x8a7e6c), 0xe0dacb, warm),
            _ => (vinyl(0xcfc9bb), 0xcbc6b8, cool),
        }
    }

    /// Something in the room: along the front, how far back it starts and ends and from how high to how high, over the floor.
    fn put(&mut self, u: [f32; 2], back: [f32; 2], v: [f32; 2], sketch: Sketch, stuff: Stuff) {
        if v[0] < 2.0 && self.in_the_way(u, back) {
            return;
        }
        let floor = self.inside.floor;
        self.works.thing(self.inside.frame, u, [floor + v[0], floor + v[1]], [-back[1], -back[0]], sketch, stuff);
    }

    /// Whether something there would be in the way of somebody coming in at the door.
    fn in_the_way(&self, u: [f32; 2], back: [f32; 2]) -> bool {
        back[0] < self.path && u[0] < self.door + 0.6 && u[1] > self.door - 0.6
    }

    /// The same of something along a wall, from `u[0]` to `u[1]` and `w` out of it.
    fn blocks(&self, side: Frame, u: [f32; 2], w: [f32; 2]) -> bool {
        let front = self.inside.frame;
        let corners = [(u[0], w[0]), (u[1], w[0]), (u[1], w[1]), (u[0], w[1])].map(|(u, w)| {
            let at = side.at(u, 0.0, w) - front.origin;
            (at.dot(front.along), -at.dot(front.out))
        });
        let span = |of: fn(&(f32, f32)) -> f32| corners.iter().map(of).fold([f32::MAX, f32::MIN], |[low, high], x| [low.min(x), high.max(x)]);
        self.in_the_way(span(|c| c.0), span(|c| c.1))
    }

    /// Stands one of the kits there are many of, if it wouldn't be in the way.
    fn stand(&mut self, key: u64, kit: &Arc<Kit>, side: Frame, (u, v, w): (f32, f32, f32), turn: f32) {
        let half = kit.parts.iter().flat_map(|part| [part.low, part.high]).map(|p| p.x.abs().max(p.z.abs())).fold(0.0, f32::max);
        if !self.blocks(side, [u - half, u + half], [w - half, w + half]) {
            self.works.stand(key, kit, side, (u, v, w), turn);
        }
    }

    fn sketch(&self) -> Sketch {
        // drawn from the floor up
        let mut frame = self.inside.frame;
        frame.origin.y += self.inside.floor;
        Sketch::new(frame)
    }

    fn shell(&mut self, floor: Material, walls: u32, warm: Vec3) {
        let inside = self.inside;
        let (ends, deep) = (inside.ends(inside.deep), inside.deep);
        let ring = [[inside.u[0], -0.45], [inside.u[1], -0.45], [ends[1], -deep], [ends[0], -deep]];
        terrace::prism(self.works, inside.frame, &ring, [inside.floor - 0.3, inside.floor], floor, stuff::TARMAC);
        let mut lamps = Sketch::new(inside.frame);
        let across = ((inside.u[1] - inside.u[0]) / 2.4).round().max(1.0) as usize;
        let rows = (deep / 2.6).round().max(1.0) as usize;
        for row in 0..rows {
            let back = deep * (row as f32 + 0.5) / rows as f32;
            let [a, b] = inside.ends(back);
            for k in 0..across {
                let u = a + (b - a) * (k as f32 + 0.5) / across as f32;
                lamps.under([u - 0.3, u + 0.3], inside.ceiling - 0.012, [-back - 0.3, -back + 0.3], Material { color: LAMP.color * warm, ..LAMP });
            }
        }
        let ceiling = ring.map(|[u, w]| [u, w.min(-0.14)]);
        terrace::prism(self.works, inside.frame, &ceiling, [inside.ceiling, inside.ceiling + 0.06], plain(0xf1efe9, 0.9), stuff::TILES);
        self.works.thing(inside.frame, [inside.u[0] + 0.3, inside.u[1] - 0.3], [inside.ceiling - 0.012, inside.ceiling - 0.004], [-deep + 0.3, -0.3], lamps, stuff::TILES);
        for (side, long) in inside.walls() {
            let mut s = Sketch::new(side);
            s.front([0.0, long], [inside.floor, inside.ceiling], 0.05, plain(walls, 0.9));
            s.boxed([0.0, long], [inside.floor, inside.floor + 0.12], [0.05, 0.065], plain(0xd8d4ca, 0.6));
            self.works.thing(side, [0.0, long], [inside.floor, inside.ceiling], [-0.02, 0.05], s, stuff::BOARD);
        }
        // lamps light a square room: as far as the furthest of a slanting wall that's against next door, and no further than the nearest
        // of one that's got the street behind it
        let near = [
            if inside.free[0] { inside.u[0].max(ends[0]) + 0.45 } else { inside.u[0].min(ends[0]) },
            if inside.free[1] { inside.u[1].min(ends[1]) - 0.45 } else { inside.u[1].max(ends[1]) },
        ];
        self.works.room(inside.frame, near, [inside.floor - 0.05, inside.ceiling + 0.02], [-deep, -0.35], 0.13, warm);
    }

    fn color(&mut self, of: &[u32]) -> Material {
        let k = (self.rng.f32() * of.len() as f32) as usize % of.len();
        plain(of[k], 0.7)
    }

    /// A shelf unit against one of the walls (0 left, 1 back, 2 right) from `from` for `long` along it.
    fn shelves(&mut self, wall: usize, from: f32, long: f32, tall: f32, goods: &[u32], body: Material) {
        let (side, whole) = self.inside.walls()[wall];
        if long < 0.6 || from < 0.0 || from + long > whole || self.blocks(side, [from, from + long], [0.05, 0.42]) {
            return;
        }
        let floor = self.inside.floor;
        let mut s = Sketch::new(side);
        let deep = 0.42;
        s.front([from, from + long], [floor + 0.1, floor + tall], 0.07, body);
        s.boxed([from, from + long], [floor, floor + 0.1], [0.05, deep], body);
        for end in [from, from + long - 0.03] {
            s.boxed([end, end + 0.03], [floor, floor + tall], [0.05, deep], body);
        }
        let boards = (tall / 0.38) as usize;
        for k in 0..boards {
            let y = floor + 0.1 + (tall - 0.1) * k as f32 / boards as f32;
            s.boxed([from, from + long], [y, y + 0.025], [0.05, deep], body);
            let mut at = from + 0.05;
            while at < from + long - 0.15 {
                let wide = self.rng.range(0.2, 0.6).min(from + long - 0.04 - at);
                let high = self.rng.range(0.14, 0.27);
                let material = self.color(goods);
                let (u, v, out) = ([at, at + wide - 0.012], [y + 0.025, y + 0.025 + high], deep - self.rng.range(0.02, 0.1));
                s.front(u, v, out, material);
                // over that nobody sees the tops of them
                if v[1] < floor + 1.7 {
                    s.top(u, v[1], [0.07, out], material);
                }
                at += wide;
            }
        }
        self.works.thing(side, [from, from + long], [floor, floor + tall], [0.05, deep], s, stuff::SHEET);
    }

    /// Shelves down both sides of an island, its middle at `u`, from `back[0]` to `back[1]`.
    fn island(&mut self, u: f32, back: [f32; 2], tall: f32, goods: &[u32]) {
        let across = [u - 0.42, u + 0.42];
        if back[1] - back[0] < 0.8 || !self.inside.takes(across, back) {
            return;
        }
        let mut s = self.sketch();
        let body = plain(0xe9e7e1, 0.5);
        let w = [-back[1], -back[0]];
        s.boxed([u - 0.03, u + 0.03], [0.0, tall], w, body);
        s.boxed(across, [0.0, 0.12], w, body);
        // the end of it is what's seen from the door
        s.boxed([u - 0.4, u + 0.4], [0.12, tall], [w[1] - 0.04, w[1]], body);
        let boards = (tall / 0.36) as usize;
        for k in 0..boards {
            let y = 0.12 + (tall - 0.12) * k as f32 / boards as f32;
            s.boxed([u - 0.4, u + 0.4], [y, y + 0.02], w, body);
            for right in [false, true] {
                let mut at = w[0] + 0.04;
                while at < w[1] - 0.2 {
                    let wide = self.rng.range(0.2, 0.6).min(w[1] - 0.05 - at);
                    let high = self.rng.range(0.13, 0.25);
                    let material = self.color(goods);
                    let face = if right { u + 0.36 } else { u - 0.36 };
                    s.side(face, [y + 0.02, y + 0.02 + high], [at, at + wide - 0.015], right, material);
                    let over = if right { [u, face] } else { [face, u] };
                    s.top(over, y + 0.02 + high, [at, at + wide - 0.015], material);
                    at += wide;
                }
            }
        }
        self.put(across, back, [0.0, tall], s, stuff::SHEET);
    }

    /// A counter with its long side to the door, and a till on it.
    fn counter(&mut self, u: [f32; 2], back: f32, front: Material, top: Material) {
        if u[1] - u[0] < 0.8 || !self.inside.takes(u, [back, back + 0.65]) {
            return;
        }
        let mut s = self.sketch();
        let w = [-back - 0.65, -back];
        s.all_round(u, [0.0, 0.98], w, front);
        s.all_round([u[0] - 0.03, u[1] + 0.03], [0.98, 1.02], [w[0] - 0.03, w[1] + 0.03], top);
        let till = u[0] + 0.3 * (u[1] - u[0]);
        s.all_round([till - 0.18, till + 0.18], [1.02, 1.12], [w[0] + 0.1, w[0] + 0.45], BLACK);
        s.all_round([till - 0.17, till + 0.17], [1.14, 1.4], [w[0] + 0.2, w[0] + 0.24], BLACK);
        s.back([till - 0.15, till + 0.15], [1.16, 1.38], w[0] + 0.199, SCREEN);
        self.put(u, [back, back + 0.65], [0.0, 1.02], s, stuff::CHIPBOARD);
    }

    /// A rail of clothes on hangers, running back from the door.
    fn rail(&mut self, u: f32, back: [f32; 2], of: &[u32]) {
        if !self.inside.takes([u - 0.28, u + 0.28], back) {
            return;
        }
        let mut s = self.sketch();
        let w = [-back[1], -back[0]];
        s.boxed([u - 0.015, u + 0.015], [1.48, 1.51], w, STEEL);
        for end in w {
            s.all_round([u - 0.02, u + 0.02], [0.0, 1.5], [end - 0.015, end + 0.015], STEEL);
            s.all_round([u - 0.25, u + 0.25], [0.02, 0.05], [end - 0.02, end + 0.02], STEEL);
        }
        let mut at = w[0] + 0.08;
        while at < w[1] - 0.05 {
            let long = self.rng.range(0.65, 1.1);
            let cloth = Material { surface: Surface::Cloth, roughness: 1.0, ..self.color(of) };
            let half = self.rng.range(0.19, 0.25);
            // hung by the shoulders: a flat shape seen from the door, and its edge from the side
            let shape = [[u - half, 1.42 - long], [u + half, 1.42 - long], [u + half * 0.95, 1.36], [u + 0.06, 1.46], [u - 0.06, 1.46], [u - half * 0.95, 1.36]];
            s.face(&shape.map(|[u, v]| [u, v, at + 0.03]), cloth);
            for (a, b) in [(0, 5), (2, 1)] {
                let (p, q) = (shape[a], shape[b]);
                s.face(&[[p[0], p[1], at], [p[0], p[1], at + 0.03], [q[0], q[1], at + 0.03], [q[0], q[1], at]], cloth);
            }
            at += self.rng.range(0.055, 0.1);
        }
        self.put([u - 0.22, u + 0.22], back, [0.3, 1.5], s, stuff::CLOTH);
    }

    /// A dressed figure in the window.
    fn figure(&mut self, u: f32, back: f32, of: &[u32]) {
        let mut s = self.sketch();
        let (skin, top, legs) = (plain(0xd8cfc4, 0.5), Material { surface: Surface::Cloth, ..self.color(of) }, Material { surface: Surface::Cloth, ..self.color(of) });
        let at = (u, -back);
        s.all_round([u - 0.2, u + 0.2], [0.0, 0.03], [-back - 0.2, -back + 0.2], STEEL);
        s.post((u - 0.09, -back), [0.03, 0.92], [0.055, 0.085], 7, legs);
        s.post((u + 0.09, -back), [0.03, 0.92], [0.055, 0.085], 7, legs);
        s.post(at, [0.88, 1.12], [0.17, 0.14], 9, top);
        s.post(at, [1.12, 1.42], [0.14, 0.19], 9, top);
        s.post(at, [1.42, 1.5], [0.19, 0.06], 9, top);
        s.post((u - 0.23, -back), [0.86, 1.42], [0.035, 0.05], 6, top);
        s.post((u + 0.23, -back), [0.86, 1.42], [0.035, 0.05], 6, top);
        s.post(at, [1.48, 1.58], [0.045, 0.045], 7, skin);
        s.post(at, [1.56, 1.8], [0.085, 0.07], 8, skin);
        self.put([u - 0.22, u + 0.22], [back - 0.15, back + 0.15], [0.0, 1.8], s, stuff::STOOL);
    }

    /// Pictures along a wall.
    fn pictures(&mut self, wall: usize, v: f32, tall: f32, count: usize, frame: Material) {
        let (side, long) = self.inside.walls()[wall];
        let floor = self.inside.floor;
        for k in 0..count {
            let u = long * (k as f32 + 0.5) / count as f32;
            let half = tall * 0.6;
            if self.blocks(side, [u - half, u + half], [0.05, 0.075]) {
                continue;
            }
            let mut s = Sketch::new(side);
            s.boxed([u - half, u + half], [floor + v, floor + v + tall], [0.05, 0.075], frame);
            let picture = self.color(&GOODS);
            s.front([u - half + 0.04, u + half - 0.04], [floor + v + 0.04, floor + v + tall - 0.04], 0.077, Material { color: picture.color * 0.7 + 0.1, ..picture });
            self.works.thing(side, [u - half, u + half], [floor + v, floor + v + tall], [0.05, 0.075], s, stuff::SIGN);
        }
    }

    /// Cards or posters standing in the window on the low wall.
    fn cards(&mut self, rows: usize, of: &[u32]) {
        let [a, b] = self.inside.u;
        let mut s = self.sketch();
        let top = self.inside.ceiling - self.inside.floor - 0.5;
        let mut u = a + 0.4;
        while u < b - 0.7 {
            if self.rng.f32() < 0.8 {
                for row in 0..rows {
                    let v = 0.8 + 0.34 * row as f32;
                    if v + 0.3 < top {
                        s.front([u, u + 0.4], [v, v + 0.28], -0.2, plain(0xf4f2ec, 0.6));
                        let picture = self.color(of);
                        s.front([u + 0.02, u + 0.38], [v + 0.09, v + 0.26], -0.198, picture);
                    }
                }
            }
            u += 0.46;
        }
        let u = [a + 0.4, b - 0.4];
        // hung from wires, so not in anyone's way
        self.put(u, [0.2, 0.21], [top, top + 0.02], s, stuff::SIGN);
    }

    fn middle(&self) -> f32 {
        let [a, b] = self.inside.ends(0.5 * self.inside.deep);
        0.5 * (a + b)
    }

    fn wide(&self) -> f32 {
        self.inside.u[1] - self.inside.u[0]
    }

    fn empty(&mut self) {
        let mut s = self.sketch();
        let u = self.inside.u[0] + 0.7 * self.wide();
        let back = 0.6 * self.inside.deep;
        let aluminium = plain(0xa8acb0, 0.4);
        for k in 0..2 {
            let x = u + 0.45 * k as f32;
            s.face(&[[x, 0.0, -back + 0.5], [x + 0.05, 0.0, -back + 0.5], [x + 0.05, 1.9, -back], [x, 1.9, -back]], aluminium);
        }
        for k in 1..7 {
            let t = k as f32 / 7.0;
            s.boxed([u, u + 0.5], [1.9 * t, 1.9 * t + 0.03], [-back + 0.5 * (1.0 - t) - 0.05, -back + 0.5 * (1.0 - t)], aluminium);
        }
        self.put([u, u + 0.5], [back - 0.5, back], [0.0, 1.9], s, stuff::STOOL);
        let mut s = self.sketch();
        let a = self.inside.u[0] + 0.25 * self.wide();
        for (k, (du, tall)) in [(0.0, 0.5), (0.7, 0.35), (0.35, 0.3)].into_iter().enumerate() {
            let back = back + 0.3 * k as f32;
            s.all_round([a + du, a + du + 0.55], [0.0, tall], [-back - 0.5, -back], plain(0xb08a5a, 0.9));
        }
        self.put([a, a + 1.2], [back, back + 1.0], [0.0, 0.4], s, stuff::CHIPBOARD);
    }

    fn clothes(&mut self, smart: bool) {
        let deep = self.inside.deep;
        let lanes = (self.wide() / 1.9).floor().max(1.0) as usize;
        for lane in 0..lanes {
            let mut back = 1.9;
            while back + 1.5 < deep - 1.8 {
                let [a, b] = self.inside.ends(back);
                let u = a + (b - a) * (lane as f32 + 0.5) / lanes as f32;
                if !(lane == lanes / 2 && back < 3.0 && lanes > 1) {
                    self.rail(u, [back, back + 1.5], &CLOTHES);
                }
                back += 2.4;
            }
        }
        for wall in [0, 2] {
            let mut from = 1.4;
            while from + 1.8 < deep {
                self.shelves(wall, from, 1.7, if smart { 2.1 } else { 1.8 }, if smart { &CLOTHES } else { &GOODS }, if smart { wood(0x9a7a58) } else { plain(0xe4e0d6, 0.6) });
                from += 2.0;
            }
        }
        let m = self.middle();
        self.counter([m - 0.9, m + 0.9], deep - 1.6, wood(0x8a6a4a), plain(0xe8e4da, 0.3));
        self.pictures(1, 1.7, 0.7, 3, BLACK);
        for k in 0..((self.wide() / 1.5) as usize).min(5) {
            let u = self.inside.u[0] + 0.7 + 1.5 * k as f32;
            if (u - self.inside.u[0] - 0.5 * self.wide()).abs() > 0.9 && u < self.inside.u[1] - 0.5 {
                self.figure(u, 0.65, &CLOTHES);
            }
        }
    }

    fn tables(&mut self, accent: Material, coffee: bool) {
        let deep = self.inside.deep;
        let kit = if coffee { &*BISTRO } else { &*DINING };
        let mut back = 1.3;
        while back + 1.0 < deep - 2.4 {
            let [a, b] = self.inside.ends(back);
            let count = ((b - a - 0.6) / 1.75) as usize;
            for k in 0..count {
                let u = a + (b - a) * (k as f32 + 0.5) / count as f32;
                // left clear behind the door
                let clear = (u - 0.5 * (a + b)).abs() > 0.75 || count.is_multiple_of(2);
                if clear && self.inside.takes([u - 0.75, u + 0.75], [back - 0.4, back + 0.4]) {
                    let turn = self.rng.range(-0.12, 0.12);
                    self.stand(if coffee { 0x5EA7_0001 } else { 0x5EA7_0002 }, kit, self.inside.frame, (u, self.inside.floor, -back), turn);
                }
            }
            back += 1.7;
        }
        let m = self.middle();
        let half = (0.36 * self.wide()).min(2.6);
        self.counter([m - half, m + half], deep - 1.7, if coffee { wood(0x5a3c24) } else { accent }, plain(0x2b2b2e, 0.25));
        // what's behind the counter: machines and cups, and what's on chalked up over them
        self.shelves(1, 0.3, (2.0 * half).min(self.inside.walls()[1].1 - 0.6), 2.0, &[0x2b2b2e, 0xd8d4ca, 0x8a5a34, 0xb8b4aa], wood(0x4a3222));
        let (side, long) = self.inside.walls()[1];
        let floor = self.inside.floor;
        let mut s = Sketch::new(side);
        for k in 0..3 {
            let u = long * (k as f32 + 0.5) / 3.0;
            s.boxed([u - 0.55, u + 0.55], [floor + 2.08, floor + 2.68], [0.05, 0.07], BLACK);
            for line in 0..5 {
                s.front([u - 0.45, u + 0.1 + 0.3 * self.rng.f32()], [floor + 2.16 + 0.1 * line as f32, floor + 2.18 + 0.1 * line as f32], 0.072, plain(0xe8e4d8, 0.8));
            }
        }
        self.works.thing(side, [0.2, long - 0.2], [floor + 2.08, floor + 2.68], [0.05, 0.07], s, stuff::SIGN);
        self.pictures(0, 1.4, 0.6, 3, wood(0x3a281a));
        self.pictures(2, 1.4, 0.6, 3, wood(0x3a281a));
        self.pendants(accent);
    }

    /// Lamps in shades hung in a row over where people sit.
    fn pendants(&mut self, shade: Material) {
        let top = self.inside.ceiling - self.inside.floor;
        let count = (self.wide() / 1.6) as usize;
        for k in 0..count {
            let u = self.inside.u[0] + self.wide() * (k as f32 + 0.5) / count as f32;
            let mut s = self.sketch();
            s.post((u, -1.3), [top - 0.75, top], [0.006, 0.006], 4, BLACK);
            s.post((u, -1.3), [top - 0.95, top - 0.75], [0.17, 0.05], 9, shade);
            s.post((u, -1.3), [top - 0.97, top - 0.94], [0.12, 0.12], 8, LAMP);
            self.put([u - 0.12, u + 0.12], [1.2, 1.4], [top - 0.96, top - 0.74], s, stuff::LAMP);
        }
    }

    fn takeaway(&mut self, accent: Material) {
        let m = self.middle();
        let half = 0.4 * self.wide();
        let back = (0.45 * self.inside.deep).min(3.2);
        self.counter([m - half, m + 0.55 * half], back, plain(0xd9d6cf, 0.3), STEEL);
        let (side, long) = self.inside.walls()[1];
        let floor = self.inside.floor;
        let mut s = Sketch::new(side);
        for k in 0..4 {
            let u = long * (k as f32 + 0.5) / 4.0;
            let half = 0.11 * long;
            s.boxed([u - half, u + half], [floor + 1.75, floor + 2.45], [0.05, 0.09], BLACK);
            let lit = self.color(&[0xf1c40f, 0xe8a87c, 0xd94f2a, 0xf4e3b0]);
            s.front([u - half + 0.03, u + half - 0.03], [floor + 1.78, floor + 2.42], 0.092, Material { surface: Surface::Lamp, color: lit.color * 0.35, ..lit });
        }
        self.works.thing(side, [0.1, long - 0.1], [floor + 1.75, floor + 2.45], [0.05, 0.09], s, stuff::SIGN);
        self.shelves(1, 0.4, long - 0.8, 1.5, &[0xb8bcc0, 0x8a9096, 0xd8dadc], STEEL);
        let u = self.inside.u[0] + 0.9;
        if back > 2.0 {
            self.stand(0x5EA7_0001, &BISTRO, self.inside.frame, (u, self.inside.floor, -1.2), 1.57);
        }
        self.pictures(0, 1.4, 0.7, 2, accent);
        self.pictures(2, 1.4, 0.7, 2, accent);
    }

    fn bar(&mut self) {
        let deep = self.inside.deep;
        let long = (deep - 3.2).max(1.5);
        let (side, _) = self.inside.walls()[2];
        let floor = self.inside.floor;
        let mut s = Sketch::new(side);
        // the right wall runs from the back to the front
        let from = 0.6;
        s.all_round([from, from + long], [floor, floor + 1.08], [1.15, 1.6], wood(0x3f2817));
        s.all_round([from - 0.04, from + long + 0.04], [floor + 1.08, floor + 1.14], [1.08, 1.72], wood(0x6a4426));
        for k in 0..(long / 0.8) as usize {
            let u = from + 0.4 + 0.8 * k as f32;
            s.boxed([u - 0.3, u + 0.3], [floor + 0.2, floor + 0.95], [1.6, 1.615], wood(0x54361e));
            if k % 2 == 0 {
                s.post((u, 1.4), [floor + 1.14, floor + 1.5], [0.03, 0.04], 6, wood(0x20140c));
            }
        }
        if !self.blocks(side, [from, from + long], [1.15, 1.6]) {
            self.works.thing(side, [from, from + long], [floor, floor + 1.1], [1.15, 1.6], s, stuff::TIMBER);
        }
        self.shelves(2, 0.6, long.min(4.0), 2.1, &[0x2f5a2c, 0x8a5a20, 0xd8c8a0, 0x401818, 0x9ab0a0, 0xb04a20], wood(0x3f2817));
        let mut back = 1.4;
        while back + 0.8 < deep - 0.8 {
            let [a, _] = self.inside.ends(back);
            for k in 0..((self.wide() - 3.2) / 1.9) as usize {
                self.stand(0x5EA7_0001, &BISTRO, self.inside.frame, (a + 1.0 + 1.9 * k as f32, floor, -back), 0.4 * k as f32);
            }
            back += 1.8;
        }
        self.pictures(0, 1.4, 0.55, 4, wood(0x2a1c10));
        self.pendants(plain(0xb8863a, 0.35));
    }

    fn bank(&mut self, accent: Material) {
        let deep = self.inside.deep;
        let m = self.middle();
        let half = 0.36 * self.wide();
        self.counter([m - half, m + half], deep - 2.0, plain(0xe8e6e0, 0.4), accent);
        // machines along the left wall
        let (side, long) = self.inside.walls()[0];
        let floor = self.inside.floor;
        for k in 0..((long - 3.0) / 1.1).clamp(0.0, 4.0) as usize {
            let u = 1.4 + 1.1 * k as f32;
            if self.blocks(side, [u, u + 0.75], [0.05, 0.6]) {
                continue;
            }
            let mut s = Sketch::new(side);
            s.boxed([u, u + 0.75], [floor, floor + 1.9], [0.05, 0.6], accent);
            s.front([u + 0.12, u + 0.63], [floor + 1.15, floor + 1.55], 0.602, SCREEN);
            s.boxed([u + 0.1, u + 0.65], [floor + 0.85, floor + 0.95], [0.6, 0.72], STEEL);
            self.works.thing(side, [u, u + 0.75], [floor, floor + 1.9], [0.05, 0.6], s, stuff::SHEET);
        }
        self.pictures(1, 1.5, 0.9, 3, accent);
        self.pictures(2, 1.3, 0.9, 2, accent);
        if self.wide() > 5.0 {
            self.stand(0x5EA7_0003, &DESK, self.inside.frame, (self.inside.u[1] - 1.5, floor, -0.45 * deep), 0.0);
        }
    }

    fn office(&mut self, accent: Material) {
        let deep = self.inside.deep;
        let floor = self.inside.floor;
        let mut back = 2.6;
        while back + 1.0 < deep - 0.6 {
            let [a, b] = self.inside.ends(back);
            let count = ((b - a - 0.4) / 2.5).max(1.0) as usize;
            for k in 0..count {
                let u = a + (b - a) * (k as f32 + 0.5) / count as f32;
                if self.inside.takes([u - 0.8, u + 0.8], [back - 0.9, back + 0.9]) {
                    self.stand(0x5EA7_0003, &DESK, self.inside.frame, (u, floor, -back), 0.0);
                }
            }
            back += 2.7;
        }
        self.cards(3, &[0xa8543a, 0x7d8f58, 0x8aa8c0, 0xc8b48a, 0xe4e0d6]);
        self.pictures(1, 1.4, 0.8, 3, accent);
        self.shelves(0, 1.2, 1.6, 1.7, &GOODS, plain(0xe4e2dc, 0.5));
        self.pictures(2, 1.4, 0.7, 3, accent);
    }

    fn barber(&mut self, nails: bool) {
        let floor = self.inside.floor;
        for wall in [0, 2] {
            let (side, long) = self.inside.walls()[wall];
            let count = ((long - 2.4) / 1.5).max(0.0) as usize;
            for k in 0..count {
                let u = if wall == 0 { 1.6 + 1.5 * k as f32 } else { long - 1.6 - 1.5 * k as f32 };
                if self.blocks(side, [u - 0.55, u + 0.55], [0.05, 0.38]) {
                    continue;
                }
                let mut s = Sketch::new(side);
                s.boxed([u - 0.4, u + 0.4], [floor + 0.95, floor + 1.95], [0.05, 0.075], BLACK);
                s.front([u - 0.37, u + 0.37], [floor + 0.98, floor + 1.92], 0.077, Material::new(Vec3::splat(0.7), 0.04, 1.0, Surface::Plain));
                s.boxed([u - 0.55, u + 0.55], [floor + 0.78, floor + 0.83], [0.05, 0.38], if nails { plain(0xf0c8d0, 0.4) } else { wood(0x3a281a) });
                for j in 0..5 {
                    let bottle = self.color(&GOODS);
                    let at = u - 0.4 + 0.2 * j as f32;
                    s.boxed([at, at + 0.06], [floor + 0.83, floor + 1.02], [0.1, 0.16], bottle);
                }
                self.works.thing(side, [u - 0.55, u + 0.55], [floor + 0.78, floor + 1.95], [0.05, 0.2], s, stuff::SIGN);
                self.stand(0x5EA7_0004, &CHAIR, side, (u, floor, 0.95), std::f32::consts::PI);
                if wall == 2 && self.wide() < 4.0 {
                    break;
                }
            }
            if self.wide() < 3.4 {
                break;
            }
        }
        let m = self.middle();
        self.counter([m - 0.6, m + 0.6], self.inside.deep - 1.4, plain(0x2b2b2e, 0.4), plain(0xe8e4da, 0.3));
        self.pictures(1, 1.5, 0.7, 2, BLACK);
    }

    fn cases(&mut self, accent: Material, trade: Trade) {
        let deep = self.inside.deep;
        let goods: &[u32] = match trade {
            Trade::Jeweller => &[0xe8d8a0, 0xf4f0e4, 0xc8a860, 0xd8d8dc, 0x3a2030],
            Trade::Optician => &[0x2b2b2e, 0x6a4a30, 0xe8e8ec, 0x8a2a30, 0xb8bcc4],
            _ => &GOODS,
        };
        let body = if trade == Trade::Jeweller { wood(0x5a3420) } else { plain(0xf0efec, 0.4) };
        for wall in [0, 2] {
            let mut from = 1.2;
            while from + 1.4 < deep - 0.4 {
                self.shelves(wall, from, 1.35, 2.0, goods, body);
                from += 1.6;
            }
        }
        let m = self.middle();
        let half = (0.3 * self.wide()).min(1.8);
        self.counter([m - half, m + half], self.path.max(0.6 * deep), body, Material::new(Vec3::new(0.55, 0.62, 0.62), 0.05, 0.0, Surface::Plain));
        self.pictures(1, 1.4, 0.8, 2, accent);
        // steps in the window with what's for sale on them
        let [a, b] = self.inside.u;
        for (from, to) in [(a + 0.35, a + 0.5 * self.wide() - 0.9), (b - 0.5 * self.wide() + 0.9, b - 0.35)] {
            if to - from < 0.4 {
                continue;
            }
            let mut s = self.sketch();
            for step in 0..3 {
                let (back, y) = (0.35 + 0.22 * step as f32, 0.55 + 0.2 * step as f32);
                s.boxed([from, to], [0.0, y], [-back - 0.22, -back], if trade == Trade::Jeweller { plain(0x3a1424, 1.0) } else { plain(0xe8e6e0, 0.7) });
                let mut u = from + 0.06;
                while u < to - 0.12 {
                    let item = self.color(goods);
                    s.boxed([u, u + 0.09], [y, y + self.rng.range(0.05, 0.16)], [-back - 0.15, -back - 0.08], Material { roughness: 0.25, ..item });
                    u += self.rng.range(0.13, 0.24);
                }
            }
            self.put([from, to], [0.35, 1.01], [0.0, 0.55], s, stuff::CHIPBOARD);
        }
    }

    fn aisles(&mut self, accent: Material, trade: Trade) {
        let deep = self.inside.deep;
        let goods: &[u32] = if trade == Trade::Cards { &[0xf4c8d4, 0xc8dcf0, 0xf4ecc8, 0xd8c8f0, 0xd61f6b, 0xffffff, 0x8ac0a0] } else { &GOODS };
        let lanes = (self.wide() / 2.1).floor() as usize;
        for k in 0..lanes {
            let u = |back: f32| { let [a, b] = self.inside.ends(back); a + (b - a) * (k as f32 + 0.5) / lanes as f32 };
            let mut from = 2.3;
            while from + 1.0 < deep - 1.0 {
                let to = (from + 2.6).min(deep - 1.0);
                self.island(u(0.5 * (from + to)), [from, to], if trade == Trade::Cards { 1.35 } else { 1.55 }, goods);
                from = to + 1.3;
            }
        }
        for wall in 0..3 {
            let long = self.inside.walls()[wall].1;
            let (mut from, end) = if wall == 1 { (0.2, long - 0.2) } else if wall == 0 { (2.6, long - 0.5) } else { (0.5, long - 1.2) };
            while from + 1.0 < end {
                let unit = (end - from).min(1.9);
                self.shelves(wall, from, unit, 1.95, goods, plain(0xe9e7e1, 0.5));
                from += unit + 0.02;
            }
        }
        // the till's by the door, along the left wall
        let (side, long) = self.inside.walls()[0];
        if long > 2.6 && !self.blocks(side, [0.8, 2.4], [0.6, 1.15]) {
            let floor = self.inside.floor;
            let mut s = Sketch::new(side);
            s.all_round([0.8, 2.4], [floor, floor + 1.0], [0.6, 1.15], accent);
            s.all_round([0.75, 2.45], [floor + 1.0, floor + 1.04], [0.55, 1.2], plain(0xd8d4ca, 0.4));
            s.all_round([1.3, 1.65], [floor + 1.12, floor + 1.4], [0.8, 0.84], BLACK);
            s.back([1.32, 1.63], [floor + 1.14, floor + 1.38], 0.799, SCREEN);
            self.works.thing(side, [0.8, 2.4], [floor, floor + 1.04], [0.6, 1.15], s, stuff::CHIPBOARD);
        }
        if trade == Trade::Cards {
            self.cards(4, goods);
        }
    }

    /// Boxes of fruit and vegetables on slopes, from `back` over the threshold and out on the pavement.
    fn greengrocer(&mut self) {
        const FRUIT: [u32; 9] = [0xd9641e, 0xc8202a, 0x6aa83a, 0xe8c83a, 0x7a3a5a, 0x3f7a30, 0xe8944a, 0xb8c85a, 0x8a5a34];
        let deep = self.inside.deep;
        let lanes = (self.wide() / 2.4) as usize;
        for lane in 0..lanes {
            for back in [0.75, 3.2, 5.6] {
                let [a, b] = self.inside.ends(back);
                let u = a + (b - a) * (lane as f32 + 0.5) / lanes as f32;
                if back + 1.0 > deep - 0.8 || !self.inside.takes([u - 0.85, u + 0.85], [back, back + 0.9]) {
                    continue;
                }
                let mut s = self.sketch();
                s.all_round([u - 0.85, u + 0.85], [0.0, 0.55], [-back - 0.9, -back], wood(0x8a6a48));
                for row in 0..3 {
                    for k in 0..4 {
                        let (x, w, y) = (u - 0.82 + 0.42 * k as f32, -back - 0.03 - 0.3 * row as f32, 0.55 + 0.13 * row as f32);
                        s.boxed([x, x + 0.4], [0.5, y + 0.1], [w - 0.28, w], wood(0xa8845a));
                        let fruit = Material { surface: Surface::Foliage, ..self.color(&FRUIT) };
                        s.boxed([x + 0.02, x + 0.38], [y + 0.06, y + 0.17], [w - 0.26, w - 0.02], fruit);
                    }
                }
                self.put([u - 0.85, u + 0.85], [back, back + 0.9], [0.0, 0.8], s, stuff::CHIPBOARD);
            }
        }
        for wall in 0..3 {
            let long = self.inside.walls()[wall].1;
            self.shelves(wall, 1.0, (long - 1.6).min(3.2), 1.9, &GOODS, wood(0x9a7a58));
        }
    }

    fn served(&mut self, accent: Material, trade: Trade) {
        let deep = self.inside.deep;
        let half = 0.42 * self.wide();
        let m = self.middle();
        let back = 0.4 * deep;
        let u = [m - half, m + half - 0.7];
        let food: &[u32] = if trade == Trade::Butcher { &[0x9a2a2a, 0xb84a42, 0xd88a80, 0x8a2020, 0xe8d0c0] } else { &[0xc88a3a, 0xe0b070, 0xa86a2a, 0xf0dcb0, 0x7a4420, 0xe8a8b8] };
        if self.inside.takes(u, [back, back + 0.9]) {
            let mut s = self.sketch();
            let w = [-back - 0.9, -back];
            s.all_round(u, [0.0, 0.75], w, accent);
            s.all_round(u, [0.75, 0.8], w, STEEL);
            let mut at = u[0] + 0.05;
            while at < u[1] - 0.3 {
                let tray = self.color(food);
                let wide = self.rng.range(0.3, 0.5).min(u[1] - at - 0.03);
                for row in 0..2 {
                    s.boxed([at, at + wide - 0.03], [0.8, 0.88 + 0.06 * row as f32], [w[1] - 0.42 - 0.36 * row as f32, w[1] - 0.1 - 0.36 * row as f32], tray);
                }
                at += wide;
            }
            s.all_round(u, [1.28, 1.31], [w[0], w[1] - 0.25], STEEL);
            self.put(u, [back, back + 0.9], [0.0, 0.8], s, stuff::SHEET);
            let floor = self.inside.floor;
            self.works.pane(self.inside.frame, u, [floor + 0.82, floor + 1.28], -back - 0.03);
        }
        let long = self.inside.walls()[1].1;
        self.shelves(1, 0.3, long - 0.6, 2.0, food, if trade == Trade::Butcher { STEEL } else { wood(0x9a7a58) });
        self.pictures(0, 1.5, 0.6, 2, accent);
        self.pictures(2, 1.5, 0.6, 2, accent);
        if self.wide() > 6.0 {
            let floor = self.inside.floor;
            self.stand(0x5EA7_0001, &BISTRO, self.inside.frame, (self.inside.u[1] - 1.3, floor, -1.5), 0.3);
        }
    }

    fn florist(&mut self) {
        const BLOOMS: [u32; 7] = [0xd61f4a, 0xf4a0b8, 0xf1c40f, 0xffffff, 0x8a4ab0, 0xe8642a, 0xc8204a];
        let deep = self.inside.deep;
        let mut back = 0.7;
        while back < deep - 2.0 {
            let [a, b] = self.inside.ends(back);
            for side in [a + 0.45, b - 0.45] {
                let mut s = self.sketch();
                for (du, dw) in [(0.0, 0.0), (0.0, 0.42), (0.0, 0.84)] {
                    let at = (side + du, -back - dw);
                    s.post(at, [0.0, 0.38], [0.11, 0.15], 8, plain(0x3a4a44, 0.5));
                    s.post(at, [0.38, 0.62], [0.13, 0.2], 7, Material { surface: Surface::Foliage, ..plain(0x3f7a30, 0.8) });
                    let bloom = Material { surface: Surface::Foliage, ..self.color(&BLOOMS) };
                    s.post(at, [0.6, 0.78], [0.22, 0.12], 8, bloom);
                }
                self.put([side - 0.18, side + 0.18], [back - 0.15, back + 1.0], [0.0, 0.7], s, stuff::STOOL);
            }
            back += 1.7;
        }
        let m = self.middle();
        self.counter([m - 0.8, m + 0.8], deep - 1.6, wood(0x7a8a6a), wood(0xc8b48a));
        let long = self.inside.walls()[1].1;
        self.shelves(1, 0.3, long - 0.6, 1.9, &BLOOMS, wood(0x9a7a58));
    }

    fn amusements(&mut self) {
        let floor = self.inside.floor;
        for wall in 0..3 {
            let (side, long) = self.inside.walls()[wall];
            let count = ((long - 1.6) / 0.95).max(0.0) as usize;
            for k in 0..count {
                let u = if wall == 2 { long - 1.5 - 0.95 * k as f32 } else { 1.0 + 0.95 * k as f32 };
                if u > 0.5 && u < long - 0.5 {
                    self.stand(0x5EA7_0005, &MACHINE, side, (u, floor, 0.42), 0.0);
                }
            }
        }
        let m = self.middle();
        self.counter([m - 0.8, m + 0.8], 0.55 * self.inside.deep, plain(0x1c3f9e, 0.4), plain(0xe8d9a0, 0.3));
    }

    fn furniture(&mut self) {
        let floor = self.inside.floor;
        let deep = self.inside.deep;
        let mut back = 1.5;
        while back + 1.0 < deep {
            let [a, b] = self.inside.ends(back);
            let count = ((b - a - 0.5) / 2.6) as usize;
            for k in 0..count {
                let u = a + (b - a) * (k as f32 + 0.5) / count as f32;
                if self.inside.takes([u - 1.0, u + 1.0], [back - 0.5, back + 0.6]) {
                    self.stand(0x5EA7_0006, &SOFA, self.inside.frame, (u, floor, -back), 0.0);
                }
            }
            back += 2.5;
        }
        self.pictures(1, 1.3, 0.9, 4, wood(0x6a4a30));
        for wall in [0, 2] {
            self.shelves(wall, 2.0, 2.4, 1.8, &[0xb8a080, 0x8a4a3a, 0x5a6a80, 0xd8cab0, 0x6a7a5a], wood(0x8a6a48));
        }
    }
}

fn boxed(mesh: &mut MeshData, low: [f32; 3], high: [f32; 3], material: Material) {
    crate::shop::shelving::slab(mesh, Vec3::from(low), Vec3::from(high), material);
}

fn leg(mesh: &mut MeshData, x: f32, z: f32, tall: f32, thick: f32, material: Material) {
    mesh.append(&tube(Vec3::new(x, 0.0, z), Vec3::new(x, tall, z), thick, thick, 5, material));
}

fn add(kit: &mut Kit, low: [f32; 3], high: [f32; 3], stuff: Stuff) {
    kit.part(Vec3::from(low), Vec3::from(high), stuff.breaks, stuff.gives, stuff.substance, stuff.density);
}

/// A table with a chair at each end of it, along x.
fn table(top: Material, legs: Material, seats: Material, long: f32, round: bool) -> Arc<Kit> {
    let mut kit = Kit::default();
    if round {
        kit.mesh.append(&tube(Vec3::Y * 0.72, Vec3::Y * 0.75, 0.36, 0.36, 14, top));
        leg(&mut kit.mesh, 0.0, 0.0, 0.72, 0.03, legs);
        kit.mesh.append(&tube(Vec3::ZERO, Vec3::Y * 0.03, 0.22, 0.2, 10, legs));
        kit.mesh.append(&tube(Vec3::new(0.12, 0.75, 0.05), Vec3::new(0.12, 0.83, 0.05), 0.035, 0.04, 7, plain(0xf4f2ec, 0.3)));
    } else {
        boxed(&mut kit.mesh, [-0.5 * long, 0.71, -0.38], [0.5 * long, 0.75, 0.38], top);
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            leg(&mut kit.mesh, x * (0.5 * long - 0.06), z * 0.32, 0.71, 0.025, legs);
        }
        for x in [-0.22, 0.22] {
            boxed(&mut kit.mesh, [x - 0.1, 0.75, -0.12], [x + 0.1, 0.757, 0.12], plain(0xf4f2ec, 0.4));
        }
    }
    let half = if round { 0.34 } else { 0.5 * long };
    add(&mut kit, [-half, 0.0, -0.36], [half, 0.75, 0.36], stuff::CHIPBOARD);
    for side in [-1.0f32, 1.0] {
        let x = side * (half + 0.18);
        let (a, b) = (x - 0.2, x + 0.2);
        boxed(&mut kit.mesh, [a, 0.44, -0.2], [b, 0.48, 0.2], seats);
        for (lx, lz) in [(a + 0.03, -0.17), (b - 0.03, -0.17), (a + 0.03, 0.17), (b - 0.03, 0.17)] {
            leg(&mut kit.mesh, lx, lz, 0.44, 0.014, legs);
        }
        let back = if side > 0.0 { b } else { a };
        boxed(&mut kit.mesh, [back - 0.02, 0.62, -0.19], [back + 0.02, 0.88, 0.19], seats);
        for z in [-0.16, 0.16] {
            boxed(&mut kit.mesh, [back - 0.012, 0.44, z - 0.012], [back + 0.012, 0.66, z + 0.012], legs);
        }
        add(&mut kit, [a, 0.0, -0.2], [b, 0.88, 0.2], stuff::STOOL);
    }
    Arc::new(kit)
}

static BISTRO: LazyLock<Arc<Kit>> = LazyLock::new(|| table(wood(0x8a6038), BLACK, wood(0x6a4426), 0.7, true));
static DINING: LazyLock<Arc<Kit>> = LazyLock::new(|| table(wood(0x4e3018), wood(0x3a2412), plain(0x5a1f1c, 0.6), 1.0, false));

/// A desk with somebody's screen on it, their chair behind and one for whoever's come in.
static DESK: LazyLock<Arc<Kit>> = LazyLock::new(|| {
    let mut kit = Kit::default();
    let (pale, dark) = (wood(0xc8ab80), plain(0x2f3338, 0.6));
    boxed(&mut kit.mesh, [-0.75, 0.7, -0.38], [0.75, 0.74, 0.38], pale);
    boxed(&mut kit.mesh, [-0.74, 0.0, -0.36], [-0.7, 0.7, 0.36], pale);
    boxed(&mut kit.mesh, [0.35, 0.0, -0.36], [0.74, 0.7, 0.3], pale);
    boxed(&mut kit.mesh, [-0.7, 0.3, 0.3], [0.35, 0.7, 0.33], pale);
    boxed(&mut kit.mesh, [-0.28, 0.84, -0.08], [0.24, 1.15, -0.05], BLACK);
    boxed(&mut kit.mesh, [-0.25, 0.86, -0.084], [0.21, 1.13, -0.08], SCREEN);
    boxed(&mut kit.mesh, [-0.05, 0.74, -0.08], [0.01, 0.86, -0.05], BLACK);
    boxed(&mut kit.mesh, [-0.22, 0.74, -0.28], [0.2, 0.755, -0.14], BLACK);
    add(&mut kit, [-0.75, 0.0, -0.38], [0.75, 0.74, 0.38], stuff::CHIPBOARD);
    for (z, back) in [(-0.72, -0.95), (0.68, 0.88)] {
        boxed(&mut kit.mesh, [-0.23, 0.44, z - 0.22], [0.23, 0.5, z + 0.22], dark);
        boxed(&mut kit.mesh, [-0.21, 0.58, back - 0.025], [0.21, 0.98, back + 0.025], dark);
        leg(&mut kit.mesh, 0.0, z, 0.44, 0.03, STEEL);
        kit.mesh.append(&tube(Vec3::new(0.0, 0.02, z), Vec3::new(0.0, 0.05, z), 0.24, 0.2, 8, STEEL));
        add(&mut kit, [-0.23, 0.0, z.min(back) - 0.05], [0.23, 0.98, z.max(back) + 0.05], stuff::STOOL);
    }
    Arc::new(kit)
});

/// A barber's chair, facing z.
static CHAIR: LazyLock<Arc<Kit>> = LazyLock::new(|| {
    let mut kit = Kit::default();
    let hide = plain(0x26201e, 0.35);
    kit.mesh.append(&tube(Vec3::ZERO, Vec3::Y * 0.05, 0.3, 0.27, 14, STEEL));
    leg(&mut kit.mesh, 0.0, 0.0, 0.45, 0.05, STEEL);
    boxed(&mut kit.mesh, [-0.27, 0.45, -0.25], [0.27, 0.58, 0.28], hide);
    boxed(&mut kit.mesh, [-0.25, 0.55, -0.32], [0.25, 1.12, -0.2], hide);
    boxed(&mut kit.mesh, [-0.12, 1.14, -0.3], [0.12, 1.28, -0.2], hide);
    for x in [-0.32, 0.26] {
        boxed(&mut kit.mesh, [x, 0.7, -0.22], [x + 0.06, 0.76, 0.2], hide);
        boxed(&mut kit.mesh, [x + 0.02, 0.55, -0.1], [x + 0.04, 0.7, -0.06], STEEL);
    }
    boxed(&mut kit.mesh, [-0.18, 0.16, 0.3], [0.18, 0.19, 0.48], STEEL);
    add(&mut kit, [-0.32, 0.0, -0.32], [0.32, 1.28, 0.48], stuff::STOOL);
    Arc::new(kit)
});

/// A fruit machine, facing z.
static MACHINE: LazyLock<Arc<Kit>> = LazyLock::new(|| {
    let mut mesh = MeshData::default();
    boxed(&mut mesh, [-0.34, 0.0, -0.3], [0.34, 1.85, 0.28], plain(0x231a3a, 0.4));
    let lit = |hex: u32| Material { surface: Surface::Lamp, color: ink(hex) * 0.4, ..plain(hex, 0.4) };
    boxed(&mut mesh, [-0.3, 1.1, 0.28], [0.3, 1.75, 0.29], lit(0xe04a8a));
    boxed(&mut mesh, [-0.24, 1.16, 0.29], [0.24, 1.42, 0.295], lit(0xf4e8b0));
    boxed(&mut mesh, [-0.3, 0.86, 0.28], [0.3, 0.98, 0.42], plain(0x101014, 0.3));
    boxed(&mut mesh, [-0.3, 0.2, 0.28], [0.3, 0.8, 0.29], lit(0x2a6ad8));
    Arc::new(boxed_up(mesh, stuff::SHEET))
});

/// A sofa facing z.
static SOFA: LazyLock<Arc<Kit>> = LazyLock::new(|| {
    let mut mesh = MeshData::default();
    let cloth = Material { surface: Surface::Cloth, roughness: 1.0, ..plain(0x8a9098, 1.0) };
    boxed(&mut mesh, [-0.95, 0.1, -0.42], [0.95, 0.42, 0.42], cloth);
    boxed(&mut mesh, [-0.95, 0.4, -0.45], [0.95, 0.85, -0.2], cloth);
    for x in [-0.98, 0.8] {
        boxed(&mut mesh, [x, 0.1, -0.44], [x + 0.18, 0.62, 0.42], cloth);
    }
    for x in [-0.78, 0.02] {
        boxed(&mut mesh, [x, 0.42, -0.2], [x + 0.76, 0.52, 0.4], cloth);
    }
    Arc::new(boxed_up(mesh, stuff::CLOTH))
});
