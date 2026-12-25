//! What's printed in the mall, on the pavilion and in the car park's lobby: the mural round the cafe, menus and boards, the other shops'
//! names, notices. The words are what can be read in the photographs; where only the look of something can be made out it has lines
//! for its text and none of the words.

use super::letters;
use crate::shop::goods::{ink, TESCO_BLUE, TESCO_RED};
use glengine::glam::{Vec2, Vec3};
use glengine::physics::Rng;
use glengine::render::{Material, MeshData, Print, Renderer, Surface};
use std::f32::consts::TAU;

/// One sheet of print each. The mural's seven go from its left end to its right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Poster {
    Cone,
    Foundry,
    Works,
    Library,
    Market,
    Street,
    TownHall,
    MenuBoard,
    Breakfast,
    Dots,
    Notice,
    Data,
    Chocolate,
    Wrap,
    OrderPoint,
    OrderHere,
    Drinks,
    Cakes,
    Pictograms,
    Toilets,
    Pinboard,
    Community,
    Doolally,
    Phone,
    Gifts,
    TescoBank,
    FreeCash,
    CashMachine,
    Timpson,
    Keys,
    Repairs,
    VisionExpress,
    Glasses,
    Solaris,
    LibrarySign,
    Books,
    ThankYou,
    Times,
    Map,
    Onions,
    Tomatoes,
    Open,
    Pears,
    Apples,
    Loaves,
    StoreEntrance,
    ToTheCars,
    Vine,
    Ribs,
    Booth,
    BoothBoard,
    Recycle,
    Plastics,
    Coins,
    BinFront,
    SweetRack,
}

const ALL: [Poster; 56] = {
    use Poster::*;
    [
        Cone, Foundry, Works, Library, Market, Street, TownHall, MenuBoard, Breakfast, Dots, Notice, Data, Chocolate, Wrap, OrderPoint, OrderHere, Drinks, Cakes, Pictograms, Toilets,
        Pinboard, Community, Doolally, Phone, Gifts, TescoBank, FreeCash, CashMachine, Timpson, Keys, Repairs, VisionExpress, Glasses, Solaris, LibrarySign, Books, ThankYou, Times, Map,
        Onions, Tomatoes, Open, Pears, Apples, Loaves, StoreEntrance, ToTheCars, Vine, Ribs,
        Booth, BoothBoard, Recycle, Plastics, Coins, BinFront, SweetRack,
    ]
};

/// Where the renderer has them.
#[derive(Clone, Copy)]
pub struct Posters(u32);

impl Posters {
    pub fn new(renderer: &mut Renderer) -> Posters {
        // drawn side by side, as there's a second's work in them one after another
        let mut prints: Vec<(usize, Print)> = Vec::new();
        std::thread::scope(|scope| {
            let hands = std::thread::available_parallelism().map_or(4, |n| n.get());
            let parts: Vec<_> = (0..hands).map(|part| scope.spawn(move || ALL.iter().enumerate().skip(part).step_by(hands).map(|(k, &poster)| (k, draw(poster))).collect::<Vec<_>>())).collect();
            parts.into_iter().for_each(|part| prints.extend(part.join().unwrap()));
        });
        prints.sort_by_key(|p| p.0);
        Posters(renderer.add_prints(&prints.into_iter().map(|p| p.1).collect::<Vec<_>>()))
    }

    /// Puts one up: flat, facing `out`, `size` across and high with its middle at `at`, `lit` from behind by so much.
    pub fn hang(&self, mesh: &mut MeshData, poster: Poster, at: Vec3, out: Vec3, size: Vec2, lit: f32) {
        self.lay(mesh, poster, at, [Vec3::Y.cross(out).normalize_or(Vec3::X), Vec3::Y], size, lit);
    }

    /// The same in any plane, by which way's right on it and which way's up.
    pub fn lay(&self, mesh: &mut MeshData, poster: Poster, at: Vec3, [right, up]: [Vec3; 2], size: Vec2, lit: f32) {
        let (right, up) = (right * size.x * 0.5, up * size.y * 0.5);
        let corners = [at - right - up, at + right - up, at + right + up, at - right + up];
        mesh.add_print(corners, self.0 + poster as u32, Vec2::new(0.0, 1.0), Vec2::new(1.0, 0.0), Material::new(Vec3::splat(0.8), 0.45, lit, Surface::Print));
    }
}

impl Posters {
    /// Covers a wall between two places on the ground with one over and over, each `size` across and high.
    #[allow(clippy::too_many_arguments)]
    pub fn paper(&self, mesh: &mut MeshData, poster: Poster, a: (f32, f32), b: (f32, f32), v: [f32; 2], out: Vec3, size: Vec2) {
        let long = (b.0 - a.0).hypot(b.1 - a.1);
        let mut corners = [Vec3::new(a.0, v[0], a.1), Vec3::new(b.0, v[0], b.1), Vec3::new(b.0, v[1], b.1), Vec3::new(a.0, v[1], a.1)];
        if (corners[1] - corners[0]).cross(corners[2] - corners[0]).dot(out) < 0.0 {
            corners = [corners[1], corners[0], corners[3], corners[2]];
        }
        mesh.add_print(corners, self.0 + poster as u32, Vec2::new(0.0, (v[1] - v[0]) / size.y), Vec2::new(long / size.x, 0.0), Material::new(Vec3::splat(0.8), 0.5, 0.0, Surface::Print));
    }
}

const WHITE: u32 = 0xFA_FA_F7;
const BLACK: u32 = 0x18_18_1A;
const NAVY: u32 = 0x10_1A_34;
const PLUM: u32 = 0x8E_5E_7C;
const PALE: u32 = 0xDA_C8_D4;

/// Lines where there's writing too small to read.
fn small_print(print: &mut Print, low: Vec2, high: Vec2, rows: usize, tall: f32, color: Vec3, rng: &mut Rng) {
    for k in 0..rows {
        let y = low.y + (high.y - low.y) * k as f32 / rows as f32;
        print.rect(Vec2::new(low.x, y), Vec2::new(high.x - (high.x - low.x) * rng.range(0.0, 0.35), y + tall), color);
    }
}

/// A line `thick` across from one place to another.
fn stroke(print: &mut Print, from: (f32, f32), to: (f32, f32), thick: f32, color: Vec3) {
    let (a, b) = (Vec2::from(from), Vec2::from(to));
    let side = (b - a).perp().normalize_or_zero() * thick * 0.5;
    print.polygon(&[a - side, b - side, b + side, a + side], color);
}

/// Serif capitals: the pen's letters with a foot put on every upright.
#[allow(clippy::too_many_arguments)]
fn serif(print: &mut Print, middle: f32, y: f32, tall: f32, wide: f32, weight: f32, color: Vec3, text: &str) {
    use glengine::render::lettering::{advance, letter, text_width};
    let mut x = middle - 0.5 * text_width(text) * tall * wide;
    let feet = tall * wide * 0.13;
    for c in text.chars() {
        let glyph = letter(c);
        for [a, b] in &glyph.lengths {
            for (end, other) in [(a, b), (b, a)] {
                if (end.x - other.x).abs() < 0.4 * (end.y - other.y).abs() && (end.y.abs() < 0.02 || (end.y - 1.0).abs() < 0.02) {
                    let at = Vec2::new(x + end.x * tall * wide, y - end.y * tall);
                    print.rect(at - Vec2::new(feet, 0.035 * tall), at + Vec2::new(feet, 0.035 * tall), color);
                }
            }
        }
        x += advance(&glyph) * tall * wide;
    }
    print.text(Vec2::new(middle - 0.5 * text_width(text) * tall * wide, y), tall, weight, wide, color, text);
}

/// Fruit heaped up to fill the sheet.
fn heap(print: &mut Print, skins: &[u32], size: f32, tall: f32, rng: &mut Rng) {
    let rows = (1.0 / (size * tall) * 0.75) as i32 + 2;
    for row in 0..rows {
        for k in 0..(1.0 / size) as i32 + 2 {
            let at = Vec2::new((k as f32 + 0.5 * (row % 2) as f32) * size * 0.92 + rng.range(-0.02, 0.02), row as f32 * size * tall * 0.68 + rng.range(-0.02, 0.02));
            let (skin, r) = (ink(skins[(rng.next_u64() % skins.len() as u64) as usize]), size * rng.range(0.52, 0.6));
            let half = Vec2::new(r, r * tall);
            print.ellipse(at, half, skin * 0.45);
            print.ellipse(at - half * 0.07, half * 0.93, skin);
            print.ellipse(at - half * 0.2, half * 0.6, (skin * 1.25 + 0.01).min(Vec3::ONE));
            print.ellipse(at - half * 0.42, half * 0.16, (skin * 2.0 + 0.25).min(Vec3::ONE));
        }
    }
}

/// A piece of the mural: a building in pale lines on plum, whose own lines `sketch` draws, with a title and what might be said of it.
fn mural(title: &str, at: Vec2, sketch: impl Fn(&mut Print, Vec3)) -> Print {
    let mut print = Print::plain(ink(PLUM));
    let mut rng = Rng::new(title.len() as u64 * 31 + 7);
    // roofs of the town all along the foot of it
    let far = ink(PLUM).lerp(ink(PALE), 0.22);
    let mut x = 0.0;
    while x < 1.0 {
        let (wide, high) = (rng.range(0.07, 0.15), rng.range(0.1, 0.2));
        print.rect(Vec2::new(x, 1.0 - high), Vec2::new((x + wide).min(1.0), 1.0), far);
        print.polygon(&[Vec2::new(x, 1.0 - high), Vec2::new((x + wide * 0.5).min(1.0), 0.95 - high), Vec2::new((x + wide).min(1.0), 1.0 - high)], far);
        x += wide;
    }
    sketch(&mut print, ink(PALE));
    if !title.is_empty() {
        let white = ink(WHITE);
        print.text(at, 0.036, 0.2, 0.9, white, title);
        small_print(&mut print, at + Vec2::new(0.0, 0.022), at + Vec2::new(0.3, 0.13), 6, 0.007, white * 0.75, &mut rng);
    }
    print
}

/// A front of windows in rows, for the mural's buildings.
fn front(print: &mut Print, low: Vec2, high: Vec2, across: usize, down: usize, pale: Vec3) {
    print.rect(low, high, pale * 0.62);
    print.rect(low, Vec2::new(high.x, low.y + 0.012), pale);
    let step = (high - low) / Vec2::new(across as f32, down as f32);
    for i in 0..across {
        for j in 0..down {
            let at = low + step * Vec2::new(i as f32 + 0.5, j as f32 + 0.55);
            print.rect(at - step * Vec2::new(0.27, 0.32), at + step * Vec2::new(0.27, 0.32), pale);
            print.rect(at - step * Vec2::new(0.2, 0.26), at + step * Vec2::new(0.2, 0.26), ink(PLUM) * 1.25);
            print.rect(at - step * Vec2::new(0.02, 0.26), at + step * Vec2::new(0.02, 0.26), pale * 0.8);
        }
    }
}

fn dome(print: &mut Print, at: Vec2, r: f32, pale: Vec3) {
    print.rect(at + Vec2::new(-r * 0.9, 0.0), at + Vec2::new(r * 0.9, r * 0.9), pale * 0.75);
    print.ellipse(at, Vec2::new(r * 0.82, r * 1.1), pale);
    print.rect(at + Vec2::new(-r, 0.0), at + Vec2::new(r, r * 0.14), pale);
    print.rect(at + Vec2::new(-r * 0.16, -r * 1.5), at + Vec2::new(r * 0.16, -r), pale);
    print.polygon(&[at + Vec2::new(-r * 0.2, -r * 1.48), at + Vec2::new(0.0, -r * 2.0), at + Vec2::new(r * 0.2, -r * 1.48)], pale);
}

fn fascia(ground: u32, color: u32, long: f32, text: &str) -> Print {
    let mut print = Print::plain(ink(ground));
    letters_across(&mut print, long, 0.68, 0.4, 0.16, ink(color), text);
    print
}

/// Words across the middle of something `long` times as wide as it's high.
fn letters_across(print: &mut Print, long: f32, y: f32, tall: f32, weight: f32, color: Vec3, text: &str) {
    let wide = 1.0 / long;
    let length = glengine::render::lettering::text_width(text) * tall * wide;
    let squeeze = (0.94 / length).min(1.0);
    print.text(Vec2::new(0.5 - 0.5 * length * squeeze, y), tall, weight, wide * squeeze, color, text);
}

fn draw(poster: Poster) -> Print {
    let mut rng = Rng::new(0x9057 + poster as u64 * 77);
    let rng = &mut rng;
    let (red, blue, white, black) = (ink(TESCO_RED), ink(TESCO_BLUE), ink(WHITE), ink(BLACK));
    match poster {
        // the glassworks' cone, leaning in to its chimney
        Poster::Cone => mural("The Red House Cone", Vec2::new(0.08, 0.2), |print, pale| {
            print.polygon(&[Vec2::new(0.42, 1.0), Vec2::new(0.62, 0.16), Vec2::new(0.72, 0.16), Vec2::new(0.94, 1.0)], pale * 0.72);
            for k in 0..26 {
                let y = 0.18 + 0.032 * k as f32;
                let (a, b) = (0.62 - (y - 0.16) * 0.238, 0.72 + (y - 0.16) * 0.262);
                stroke(print, (a, y), (b, y + 0.004), 0.004, pale);
                for j in 0..5 {
                    let x = a + (b - a) * (j as f32 + 0.5 * (k % 2) as f32 + 0.2) / 5.2;
                    stroke(print, (x, y), (x, y + 0.03), 0.003, pale);
                }
            }
            print.rect(Vec2::new(0.6, 0.14), Vec2::new(0.74, 0.17), pale);
        }),
        // "..., Rastrick and Company" is on the wall, and their engine's the first that ran in America
        Poster::Foundry => mural("Foster, Rastrick and Company", Vec2::new(0.1, 0.2), |print, pale| {
            for k in 0..3 {
                let x = 0.05 + 0.3 * k as f32;
                print.polygon(&[Vec2::new(x, 0.74), Vec2::new(x + 0.15, 0.6), Vec2::new(x + 0.3, 0.74), Vec2::new(x + 0.3, 1.0), Vec2::new(x, 1.0)], pale * 0.6);
                stroke(print, (x, 0.74), (x + 0.15, 0.6), 0.01, pale);
                stroke(print, (x + 0.15, 0.6), (x + 0.3, 0.74), 0.01, pale);
                for j in 0..3 {
                    print.rect(Vec2::new(x + 0.05 + 0.08 * j as f32, 0.8), Vec2::new(x + 0.09 + 0.08 * j as f32, 0.94), pale);
                }
            }
            print.polygon(&[Vec2::new(0.8, 0.76), Vec2::new(0.815, 0.36), Vec2::new(0.855, 0.36), Vec2::new(0.87, 0.76)], pale * 0.8);
        }),
        Poster::Works => mural("", Vec2::ZERO, |print, pale| {
            print.rect(Vec2::new(0.2, 0.66), Vec2::new(0.62, 0.78), pale * 0.75);
            print.ellipse(Vec2::new(0.2, 0.72), Vec2::new(0.03, 0.06), pale);
            print.rect(Vec2::new(0.24, 0.42), Vec2::new(0.29, 0.68), pale);
            for x in [0.29, 0.52] {
                print.ellipse(Vec2::new(x, 0.86), Vec2::splat(0.1), pale);
                print.ellipse(Vec2::new(x, 0.86), Vec2::splat(0.085), ink(PLUM));
                for k in 0..6 {
                    let turn = Vec2::from_angle(k as f32 * TAU / 12.0) * 0.092;
                    stroke(print, (x - turn.x, 0.86 - turn.y), (x + turn.x, 0.86 + turn.y), 0.007, pale);
                }
            }
            stroke(print, (0.32, 0.5), (0.58, 0.58), 0.012, pale);
            stroke(print, (0.58, 0.58), (0.56, 0.86), 0.01, pale);
            front(print, Vec2::new(0.7, 0.5), Vec2::new(1.0, 1.0), 3, 3, pale);
        }),
        Poster::Library => mural("The Old Public Library", Vec2::new(0.5, 0.2), |print, pale| {
            front(print, Vec2::new(0.02, 0.46), Vec2::new(0.3, 1.0), 3, 3, pale);
            front(print, Vec2::new(0.3, 0.42), Vec2::new(0.48, 1.0), 2, 3, pale);
            dome(print, Vec2::new(0.39, 0.34), 0.09, pale);
            front(print, Vec2::new(0.48, 0.52), Vec2::new(0.9, 1.0), 5, 2, pale);
        }),
        Poster::Market => mural("Market Hall", Vec2::new(0.06, 0.2), |print, pale| {
            front(print, Vec2::new(0.3, 0.5), Vec2::new(0.96, 1.0), 6, 2, pale);
            for x in [0.3, 0.52, 0.74] {
                print.polygon(&[Vec2::new(x, 0.5), Vec2::new(x + 0.11, 0.34), Vec2::new(x + 0.22, 0.5)], pale * 0.8);
                stroke(print, (x, 0.5), (x + 0.11, 0.34), 0.012, pale);
                stroke(print, (x + 0.11, 0.34), (x + 0.22, 0.5), 0.012, pale);
            }
        }),
        Poster::Street => mural("", Vec2::ZERO, |print, pale| {
            front(print, Vec2::new(0.04, 0.3), Vec2::new(0.34, 1.0), 3, 4, pale);
            front(print, Vec2::new(0.34, 0.4), Vec2::new(0.6, 1.0), 2, 3, pale);
            front(print, Vec2::new(0.6, 0.26), Vec2::new(0.95, 1.0), 4, 4, pale);
            print.polygon(&[Vec2::new(0.34, 0.4), Vec2::new(0.47, 0.28), Vec2::new(0.6, 0.4)], pale * 0.7);
        }),
        Poster::TownHall => mural("The Town Hall", Vec2::new(0.1, 0.22), |print, pale| {
            front(print, Vec2::new(0.08, 0.48), Vec2::new(0.6, 1.0), 5, 2, pale);
            print.polygon(&[Vec2::new(0.24, 0.48), Vec2::new(0.34, 0.38), Vec2::new(0.44, 0.48)], pale);
            // its clock tower
            print.rect(Vec2::new(0.66, 0.24), Vec2::new(0.8, 1.0), pale * 0.75);
            for y in [0.24, 0.42, 0.6] {
                print.rect(Vec2::new(0.64, y), Vec2::new(0.82, y + 0.018), pale);
            }
            print.ellipse(Vec2::new(0.73, 0.33), Vec2::splat(0.05), pale);
            print.ellipse(Vec2::new(0.73, 0.33), Vec2::splat(0.042), ink(PLUM));
            stroke(print, (0.73, 0.33), (0.73, 0.3), 0.006, pale);
            stroke(print, (0.73, 0.33), (0.755, 0.34), 0.006, pale);
            dome(print, Vec2::new(0.73, 0.18), 0.06, pale);
            for y in [0.5, 0.7] {
                print.rect(Vec2::new(0.7, y), Vec2::new(0.76, y + 0.1), pale);
            }
        }),
        Poster::MenuBoard => {
            let mut print = Print::plain(ink(0xC2_2B_36));
            print.rect(Vec2::ZERO, Vec2::new(1.0, 0.3), ink(0x3A_24_18));
            print.ellipse(Vec2::new(0.6, 0.15), Vec2::new(0.36, 0.09), ink(0xC8_8A_44));
            print.rect(Vec2::new(0.26, 0.15), Vec2::new(0.95, 0.185), ink(0x6E_A8_3A));
            print.rect(Vec2::new(0.28, 0.18), Vec2::new(0.93, 0.205), ink(0xA8_32_22));
            print.ellipse(Vec2::new(0.6, 0.235), Vec2::new(0.35, 0.04), ink(0xB8_7A_38));
            print.ellipse(Vec2::new(0.16, 0.12), Vec2::new(0.13, 0.085), ink(0xC2_2B_36));
            for (k, x) in [0.12, 0.42, 0.72].into_iter().enumerate() {
                print.ellipse(Vec2::new(x + 0.08, 0.38), Vec2::new(0.09, 0.02), white);
                print.ellipse(Vec2::new(x + 0.08, 0.415), Vec2::new(0.09, 0.016), ink([0xE8_C8_8A, 0xD8_B0_70, 0xF0_D8_A8][k]));
            }
            for x in [0.08, 0.55] {
                small_print(&mut print, Vec2::new(x, 0.49), Vec2::new(x + 0.38, 0.95), 15, 0.012, white * 0.9, rng);
            }
            print
        }
        Poster::Breakfast => {
            let mut print = Print::plain(ink(0xF0_EC_E2));
            print.rect(Vec2::ZERO, Vec2::new(0.42, 1.0), white);
            small_print(&mut print, Vec2::new(0.06, 0.12), Vec2::new(0.36, 0.4), 4, 0.035, black * 1.5, rng);
            print.rect(Vec2::new(0.0, 0.74), Vec2::new(0.3, 1.0), ink(0xE8_9A_2E));
            print.ellipse(Vec2::new(0.68, 0.52), Vec2::new(0.3, 0.4), ink(0xDA_DA_DC));
            print.ellipse(Vec2::new(0.68, 0.52), Vec2::new(0.26, 0.35), white);
            for (x, y, r, shade) in [(0.6, 0.36, 0.09, 0xE8_B8_3A), (0.78, 0.4, 0.07, 0x8A_4A_22), (0.6, 0.66, 0.1, 0xB8_52_24), (0.78, 0.62, 0.09, 0xC8_3A_24), (0.68, 0.5, 0.06, 0xF4_E8_C8), (0.86, 0.52, 0.04, 0x7A_3A_1C)] {
                print.ellipse(Vec2::new(x, y), Vec2::new(r, r * 1.2), ink(shade));
            }
            print
        }
        Poster::Dots => {
            let mut print = Print::plain(white);
            for i in 0..6 {
                for j in 0..5 {
                    print.ellipse(Vec2::new(0.04 + 0.19 * i as f32 + 0.09 * (j % 2) as f32, 0.08 + 0.21 * j as f32), Vec2::new(0.05, 0.065), ink(0x2A_9A_C8));
                }
            }
            print.polygon(&[Vec2::new(0.28, 0.16), Vec2::new(0.62, 0.08), Vec2::new(0.66, 0.34), Vec2::new(0.32, 0.42)], ink(0xE0_56_3A));
            print.ellipse(Vec2::new(0.52, 0.7), Vec2::new(0.16, 0.2), ink(0x5A_3A_22));
            print.ellipse(Vec2::new(0.52, 0.68), Vec2::new(0.13, 0.15), ink(0x7A_A8_3A));
            print.ellipse(Vec2::new(0.52, 0.66), Vec2::new(0.07, 0.08), ink(0xC8_4A_2A));
            print.ellipse(Vec2::new(0.88, 0.84), Vec2::new(0.09, 0.09), ink(0x7A_B8_3A));
            print
        }
        Poster::Notice => {
            let mut print = Print::plain(ink(0xC2_2B_36));
            print.rect(Vec2::new(0.08, 0.06), Vec2::new(0.92, 0.94), white);
            print.rect(Vec2::new(0.16, 0.14), Vec2::new(0.84, 0.6), ink(0xE0_8A_92));
            small_print(&mut print, Vec2::new(0.18, 0.68), Vec2::new(0.82, 0.88), 3, 0.03, ink(0xC2_2B_36), rng);
            print
        }
        Poster::Data => {
            let mut print = Print::plain(ink(0x23_36_86));
            for _ in 0..40 {
                print.ellipse(Vec2::new(rng.f32(), rng.f32()), Vec2::new(0.012, 0.008), ink([0xF2_C8_4A, 0xE8_7A_6A, 0x6A_B8_E0][(rng.f32() * 2.9) as usize]));
            }
            print.title(0.08, 0.92, 0.2, 0.1, 0.18, white, "BURSTING");
            print.title(0.08, 0.92, 0.31, 0.1, 0.18, white, "WITH DATA");
            print.round_rect(Vec2::new(0.3, 0.4), Vec2::new(0.7, 0.82), 0.04, white);
            print.round_rect(Vec2::new(0.37, 0.6), Vec2::new(0.63, 0.78), 0.02, ink(0xE8_B8_3A));
            print.ellipse(Vec2::new(0.42, 0.48), Vec2::new(0.06, 0.04), ink(0x3A_7A_C8));
            print.round_rect(Vec2::new(0.74, 0.4), Vec2::new(0.93, 0.52), 0.02, ink(0xF2_D0_2A));
            print.rect(Vec2::new(0.0, 0.93), Vec2::ONE, ink(0xC2_2B_36));
            print
        }
        Poster::Chocolate | Poster::Wrap => {
            let mut print = Print::plain(ink(0x1E_1C_1C));
            let lines = if poster == Poster::Chocolate { ["Hot Chocolate", "Melting Santa"] } else { ["Festive Yorkshire", "Pudding Wrap"] };
            for (k, line) in lines.into_iter().enumerate() {
                print.title(0.06, 0.94, 0.15 + 0.085 * k as f32, 0.07, 0.14, white, line);
            }
            print.rect(Vec2::new(0.0, 0.66), Vec2::ONE, ink(0x6A_46_30));
            print.ellipse(Vec2::new(0.5, 0.66), Vec2::new(0.4, 0.13), white);
            if poster == Poster::Chocolate {
                for x in [0.36, 0.66] {
                    print.rect(Vec2::new(x - 0.12, 0.46), Vec2::new(x + 0.12, 0.64), ink(0xE8_E2_D8));
                    print.ellipse(Vec2::new(x, 0.46), Vec2::new(0.12, 0.035), ink(0x5A_34_20));
                    print.ellipse(Vec2::new(x, 0.44), Vec2::new(0.07, 0.03), white);
                }
            } else {
                for x in [0.34, 0.6] {
                    print.ellipse(Vec2::new(x, 0.56), Vec2::new(0.16, 0.08), ink(0xC8_8A_3E));
                    print.ellipse(Vec2::new(x + 0.09, 0.54), Vec2::new(0.05, 0.04), ink(0x6A_2E_1A));
                }
            }
            print.title(0.3, 0.7, 0.93, 0.08, 0.14, white, "Cafe");
            print
        }
        Poster::OrderPoint | Poster::OrderHere => {
            let mut print = Print::plain(ink(0xC9_BF_BC));
            let lines: &[&str] = if poster == Poster::OrderPoint { &["Order", "point"] } else { &["Please", "order", "here"] };
            for (k, line) in lines.iter().enumerate() {
                letters_across(&mut print, 1.7, 0.27 + 0.2 * k as f32, 0.16, 0.13, black, line);
            }
            stroke(&mut print, (0.56, 0.78), (0.46, 0.9), 0.025, black);
            print.polygon(&[Vec2::new(0.42, 0.94), Vec2::new(0.44, 0.82), Vec2::new(0.52, 0.9)], black);
            print
        }
        // the fridge's shelves of bottles and sandwiches
        Poster::Drinks => {
            let mut print = Print::plain(ink(0xE8_F0_F2));
            for row in 0..6 {
                let foot = 0.16 + 0.16 * row as f32;
                for k in 0..14 {
                    let x = 0.03 + 0.068 * k as f32;
                    let shade = if row < 2 { [0x2A_8A_4A, 0x3A_A8_C8, 0x5A_B8_3A, 0x2A_5A_A8] } else { [0xE8_D8_B0, 0xC8_3A_3A, 0xE8_A8_3A, 0xF0_F0_EA] }[(rng.f32() * 3.9) as usize];
                    print.rect(Vec2::new(x, foot - if row < 2 { 0.11 } else { 0.085 }), Vec2::new(x + 0.05, foot), ink(shade));
                    print.rect(Vec2::new(x, foot - 0.05), Vec2::new(x + 0.05, foot - 0.03), white);
                }
                print.rect(Vec2::new(0.0, foot), Vec2::new(1.0, foot + 0.018), ink(0x9A_A4_AC));
            }
            print
        }
        Poster::Cakes => {
            let mut print = Print::plain(ink(0xD8_A8_54));
            for row in 0..2 {
                let foot = 0.46 + 0.48 * row as f32;
                for k in 0..9 {
                    let x = 0.06 + 0.108 * k as f32;
                    let shade = [0x5A_2E_18, 0xC8_6A_8A, 0xE8_C8_6A, 0xA8_5A_2A, 0xF0_E8_D8][(rng.f32() * 4.9) as usize];
                    print.ellipse(Vec2::new(x, foot - 0.12), Vec2::new(0.047, 0.13), ink(shade));
                    print.ellipse(Vec2::new(x, foot - 0.2), Vec2::new(0.03, 0.05), ink(shade) * 1.6);
                }
                print.rect(Vec2::new(0.0, foot), Vec2::new(1.0, foot + 0.04), ink(0xF4_E8_CC));
            }
            print
        }
        // two figures, a wheelchair and a baby being changed
        Poster::Pictograms => {
            let mut print = Print::plain(black);
            let ground = ink(0xE8_E6_C0);
            for k in 0..4 {
                let x = 0.06 + 0.225 * k as f32;
                print.rect(Vec2::new(x, 0.28), Vec2::new(x + 0.2, 0.72), ground);
                let middle = x + 0.1;
                if k < 2 {
                    print.ellipse(Vec2::new(middle, 0.35), Vec2::new(0.022, 0.045), black);
                    if k == 0 {
                        print.rect(Vec2::new(middle - 0.04, 0.41), Vec2::new(middle + 0.04, 0.54), black);
                    } else {
                        print.polygon(&[Vec2::new(middle, 0.4), Vec2::new(middle - 0.055, 0.58), Vec2::new(middle + 0.055, 0.58)], black);
                    }
                    for side in [-0.018, 0.018] {
                        print.rect(Vec2::new(middle + side - 0.012, 0.52), Vec2::new(middle + side + 0.012, 0.69), black);
                    }
                } else if k == 2 {
                    print.ellipse(Vec2::new(middle, 0.58), Vec2::new(0.055, 0.11), black);
                    print.ellipse(Vec2::new(middle, 0.58), Vec2::new(0.038, 0.076), ground);
                    print.ellipse(Vec2::new(middle - 0.01, 0.34), Vec2::new(0.018, 0.036), black);
                    stroke(&mut print, (middle - 0.01, 0.39), (middle, 0.55), 0.022, black);
                    stroke(&mut print, (middle, 0.54), (middle + 0.05, 0.56), 0.02, black);
                } else {
                    print.rect(Vec2::new(middle - 0.08, 0.6), Vec2::new(middle + 0.08, 0.64), black);
                    print.ellipse(Vec2::new(middle - 0.05, 0.53), Vec2::new(0.02, 0.04), black);
                    stroke(&mut print, (middle - 0.03, 0.56), (middle + 0.06, 0.56), 0.03, black);
                }
            }
            print
        }
        Poster::Toilets => fascia(NAVY, WHITE, 6.0, "Customer Toilets"),
        Poster::Pinboard => {
            let mut print = Print::plain(ink(0x8A_4A_2A));
            print.rect(Vec2::new(0.03, 0.03), Vec2::new(0.97, 0.97), ink(0x7A_22_2A));
            for k in 0..15 {
                let low = Vec2::new(0.06 + 0.185 * (k % 5) as f32 + rng.range(-0.01, 0.01), 0.07 + 0.3 * (k / 5) as f32 + rng.range(-0.01, 0.01));
                let high = low + Vec2::new(rng.range(0.12, 0.17), rng.range(0.2, 0.27));
                print.rect(low, high, ink([0xF6_F6_F2, 0xF0_E8_A8, 0xD0_E4_F0, 0xF6_F6_F2][k % 4]));
                small_print(&mut print, low + 0.02, high - 0.02, 5, 0.012, ink(0x60_60_68), rng);
            }
            print
        }
        Poster::Community => {
            let mut print = Print::plain(ink(NAVY));
            small_print(&mut print, Vec2::new(0.1, 0.24), Vec2::new(0.94, 0.86), 2, 0.17, white, rng);
            print
        }
        Poster::Doolally => fascia(BLACK, WHITE, 5.0, "Doolally"),
        Poster::Phone => {
            let mut print = Print::plain(black);
            small_print(&mut print, Vec2::new(0.08, 0.3), Vec2::new(0.8, 0.5), 1, 0.12, white, rng);
            print
        }
        // the gift shop's window: lamps, frames and things on shelves
        Poster::Gifts => {
            let mut print = Print::plain(ink(0x4A_36_2A));
            for k in 0..5 {
                let x = 0.1 + 0.2 * k as f32;
                stroke(&mut print, (x, 0.0), (x, 0.14), 0.005, black);
                print.ellipse(Vec2::new(x, 0.2), Vec2::new(0.07, 0.08), ink([0xF6_E8_C0, 0xF0_C8_80, 0xF8_F0_DC][k % 3]));
            }
            for row in 0..3 {
                let foot = 0.52 + 0.2 * row as f32;
                print.rect(Vec2::new(0.03, foot), Vec2::new(0.97, foot + 0.015), ink(0xC8_A8_78));
                for k in 0..11 {
                    let (x, high) = (0.05 + 0.085 * k as f32, rng.range(0.06, 0.16));
                    print.rect(Vec2::new(x, foot - high), Vec2::new(x + rng.range(0.03, 0.065), foot), ink([0xF0_E8_E0, 0xA8_C8_C0, 0xD8_8A_9A, 0xE8_C8_6A, 0x6A_7A_9A, 0xB8_5A_3A][(rng.f32() * 5.9) as usize]));
                }
            }
            print
        }
        Poster::TescoBank => {
            let mut print = Print::plain(ink(NAVY));
            letters::tesco_print(&mut print, Vec2::new(0.06, 0.08), 0.05, 1.0, white, white);
            print.text(Vec2::new(0.34, 0.13), 0.05, 0.13, 1.0, white, "Bank");
            print
        }
        Poster::FreeCash => {
            let mut print = Print::plain(ink(0xD8_20_2E));
            print.title(0.1, 0.9, 0.16, 0.07, 0.16, white, "Free Cash");
            print
        }
        Poster::CashMachine => {
            let mut print = Print::plain(ink(0x2C_30_38));
            print.rect(Vec2::new(0.14, 0.1), Vec2::new(0.68, 0.38), ink(0x1A_4A_9A));
            print.title(0.18, 0.64, 0.24, 0.07, 0.15, white, "Welcome");
            print.rect(Vec2::new(0.2, 0.29), Vec2::new(0.62, 0.33), ink(0x6A_A8_E0));
            print.rect(Vec2::new(0.76, 0.2), Vec2::new(0.92, 0.23), ink(0x3A_C8_6A));
            for k in 0..12 {
                let at = Vec2::new(0.24 + 0.12 * (k % 4) as f32, 0.5 + 0.09 * (k / 4) as f32);
                print.rect(at, at + Vec2::new(0.09, 0.065), ink(0xB0_B6_BE));
            }
            print.rect(Vec2::new(0.2, 0.84), Vec2::new(0.8, 0.88), black * 0.4);
            print
        }
        Poster::Timpson => {
            let mut print = Print::plain(ink(0x46_16_18));
            serif(&mut print, 0.5, 0.58, 0.42, 0.21, 0.17, white, "TIMPSON");
            serif(&mut print, 0.5, 0.82, 0.13, 0.17, 0.16, white, "Great Service By Great People");
            print
        }
        Poster::Keys => {
            let mut print = Print::plain(ink(0x8A_C8_2E));
            print.rect(Vec2::new(0.0, 0.24), Vec2::new(1.0, 0.94), ink(0xD8_D2_C0));
            for i in 0..22 {
                for j in 0..9 {
                    let at = Vec2::new(0.03 + 0.044 * i as f32, 0.28 + 0.073 * j as f32);
                    let brass = ink([0xC8_A0_4A, 0xB8_BC_C2, 0xD8_B8_6A][(rng.f32() * 2.9) as usize]);
                    print.ellipse(at, Vec2::new(0.013, 0.016), brass);
                    print.rect(at + Vec2::new(-0.004, 0.01), at + Vec2::new(0.004, 0.046), brass);
                }
            }
            print
        }
        Poster::Repairs => {
            let mut print = Print::plain(ink(0xEA_E4_D6));
            for row in 0..5 {
                let foot = 0.2 + 0.19 * row as f32;
                print.rect(Vec2::new(0.0, foot), Vec2::new(1.0, foot + 0.014), ink(0x8A_1E_26));
                for k in 0..16 {
                    let x = 0.02 + 0.061 * k as f32;
                    print.rect(Vec2::new(x, foot - rng.range(0.07, 0.14)), Vec2::new(x + 0.045, foot), ink([0x2A_2A_2E, 0x7A_4A_2A, 0xC8_B8_9A, 0x9A_1E_26, 0xE8_C8_4A, 0x3A_4A_6A][(rng.f32() * 5.9) as usize]));
                }
            }
            print
        }
        Poster::VisionExpress => {
            let mut print = Print::plain(ink(0x32_2C_28));
            let pale = ink(0xD6_D0_C8);
            print.text(Vec2::new(0.05, 0.56), 0.27, 0.12, 0.25, pale, "VisionExpress");
            print.text(Vec2::new(0.46, 0.82), 0.12, 0.14, 0.25, pale, "Opticians");
            print.ellipse(Vec2::new(0.84, 0.5), Vec2::new(0.115, 0.29), pale);
            print.ellipse(Vec2::new(0.84, 0.5), Vec2::new(0.105, 0.25), ink(0x32_2C_28));
            print.ellipse(Vec2::new(0.84, 0.5), Vec2::new(0.05, 0.19), pale);
            print.ellipse(Vec2::new(0.84, 0.5), Vec2::new(0.025, 0.095), ink(0x32_2C_28));
            print
        }
        // racks of frames, each two lenses and a bar
        Poster::Glasses => {
            let mut print = Print::plain(ink(0xF2_F0_EC));
            for i in 0..12 {
                for j in 0..14 {
                    let at = Vec2::new(0.045 + 0.083 * i as f32, 0.05 + 0.068 * j as f32);
                    let shade = ink([0x2A_26_24, 0x6A_3A_22, 0x8A_2A_3A, 0x3A_4A_6A, 0x1A_1A_1C][(rng.f32() * 4.9) as usize]);
                    for side in [-0.017, 0.017] {
                        print.ellipse(at + Vec2::X * side, Vec2::new(0.0155, 0.0125), shade);
                        print.ellipse(at + Vec2::X * side, Vec2::new(0.011, 0.0085), ink(0xD0_D4_D8));
                    }
                }
            }
            print
        }
        Poster::Solaris => {
            let mut print = Print::plain(ink(0xF4_EE_E6));
            print.rect(Vec2::ZERO, Vec2::new(1.0, 0.16), ink(0xE8_5A_34));
            print.title(0.1, 0.9, 0.12, 0.09, 0.12, white, "Solaris");
            for i in 0..8 {
                for j in 0..14 {
                    let at = Vec2::new(0.07 + 0.123 * i as f32, 0.21 + 0.056 * j as f32);
                    if j == 7 {
                        print.rect(at - Vec2::new(0.05, 0.02), at + Vec2::new(0.05, 0.02), ink(0xE8_7A_4A));
                        continue;
                    }
                    for side in [-0.024, 0.024] {
                        print.ellipse(at + Vec2::X * side, Vec2::new(0.022, 0.014), ink([0x1A_1A_1C, 0x4A_2E_1E, 0x2A_2A_30][(rng.f32() * 2.9) as usize]));
                    }
                }
            }
            print
        }
        Poster::LibrarySign => fascia(NAVY, WHITE, 6.0, "Stourbridge Library"),
        Poster::Books => {
            let mut print = Print::plain(ink(0x5A_42_2C));
            for row in 0..5 {
                let foot = 0.19 + 0.195 * row as f32;
                let mut x = 0.01;
                while x < 0.98 {
                    let (wide, high) = (rng.range(0.012, 0.03), rng.range(0.1, 0.155));
                    print.rect(Vec2::new(x, foot - high), Vec2::new(x + wide, foot), ink([0x8A_2A_2A, 0x2A_4A_7A, 0xE8_DC_C0, 0x3A_6A_4A, 0xC8_8A_3A, 0x3A_2A_4A, 0xD8_D8_DC][(rng.f32() * 6.9) as usize]));
                    x += wide + 0.002;
                }
                print.rect(Vec2::new(0.0, foot), Vec2::new(1.0, foot + 0.02), ink(0xB8_94_62));
            }
            print
        }
        // the small lines round the name over the inside of the doors
        Poster::ThankYou => {
            let mut print = Print::plain(ink(0x0A_10_1C));
            print.text(Vec2::new(0.03, 0.2), 0.115, 0.17, 0.155, white, "THANK YOU FOR VISITING");
            print.text(Vec2::new(0.76, 0.93), 0.115, 0.17, 0.155, white, "HIGH STREET EXIT");
            print
        }
        // beside the pavilion's doors: when it's all open, and where everything in it is, off the board's own plan
        Poster::Times => {
            let mut print = Print::clear();
            let cream = ink(0xE0_DD_CC);
            for (y, tall, text) in [(0.06, 0.03, "CROWN CENTRE OPENING TIMES"), (0.1, 0.022, "SUNDAY MIDNIGHT UNTIL SATURDAY MIDNIGHT"), (0.135, 0.022, "SUN 10am - 4pm"), (0.23, 0.03, "TESCO EXTRA"), (0.27, 0.018, "We're open"), (0.33, 0.022, "Mon to Sat 6am - Midnight"), (0.365, 0.022, "Sun 10am - 4pm")] {
                print.text(Vec2::new(0.08, y), tall, 0.15, 1.55, cream, text);
            }
            for block in 0..3 {
                let y = 0.47 + 0.15 * block as f32;
                small_print(&mut print, Vec2::new(0.08, y), Vec2::new(0.6, y + 0.1), 4, 0.012, cream * 0.8, rng);
            }
            print
        }
        Poster::Map => {
            let mut print = Print::clear();
            let cream = ink(0xE0_DD_CC);
            print.text(Vec2::new(0.07, 0.07), 0.028, 0.14, 1.5, cream, "CROWN CENTRE SHOPPING MALL");
            // from metres on the ground to places on the board
            let at = |x: f32, z: f32| Vec2::new(0.07 + (x + 38.0) * 0.0068, 0.13 + (z + 45.0) * 0.0037);
            let blocks: [&[(f32, f32)]; 9] = [
                &[(-38.0, -45.0), (-25.6, -45.0), (-25.6, -39.5), (37.0, -38.4), (37.0, 42.6), (-26.0, 43.0), (-26.0, 48.5), (-34.0, 48.5), (-36.5, 33.0), (-36.5, 9.0), (-38.0, 9.0)],
                &[(49.2, -38.9), (54.8, -38.8), (55.0, -29.1), (49.0, -28.8)],
                &[(55.5, -38.8), (61.8, -38.9), (61.9, -32.7), (64.3, -29.0), (59.4, -24.4), (55.6, -29.1)],
                &[(62.4, -38.9), (66.1, -38.6), (72.1, -31.0), (67.1, -25.9), (64.8, -29.0), (62.4, -32.7)],
                &[(44.6, -21.4), (53.2, -21.8), (60.6, -13.0), (42.6, 7.4), (41.9, -16.6), (44.5, -16.9)],
                &[(75.4, -17.6), (83.5, -27.2), (87.1, -23.3), (92.3, -16.0), (91.0, 1.4), (87.0, 55.0), (61.6, 44.9), (55.7, 30.7), (55.5, 19.8), (60.0, 14.0), (71.0, -0.6), (69.8, -11.9)],
                &[(68.9, -11.4), (70.0, -0.8), (65.2, 6.6), (59.1, 0.4)],
                &[(58.4, 0.6), (65.0, 7.1), (59.8, 13.4), (53.1, 6.4)],
                &[(48.3, 12.5), (54.9, 19.8), (55.1, 30.7), (61.0, 44.2), (45.9, 35.9), (45.0, 15.9)],
            ];
            for block in blocks {
                print.polygon(&block.iter().map(|&(x, z)| at(x, z)).collect::<Vec<_>>(), cream);
            }
            for (x, z, name) in [(-2.0, 0.0, "1"), (51.0, 27.0, "2"), (74.0, 20.0, "3"), (66.0, -3.0, "5"), (59.0, 6.0, "6"), (51.0, -33.0, "7"), (58.0, -32.0, "8"), (66.0, -32.0, "9"), (50.0, -13.0, "10")] {
                print.text(at(x, z), 0.016, 0.16, 1.5, ink(0x5A_5E_66), name);
            }
            print.ellipse(at(74.8, -27.0), Vec2::new(0.014, 0.0085), ink(0xD8_2A_38));
            print.text(at(73.0, -38.0), 0.012, 0.16, 1.5, cream, "YOU ARE HERE");
            letters::extra_print(&mut print, Vec2::new(0.3, 0.56), 0.055, 1.6, red * 1.1, ink(0x2A_7A_D8));
            for k in 0..10 {
                print.text(Vec2::new(0.08 + 0.46 * (k / 5) as f32, 0.74 + 0.045 * (k % 5) as f32), 0.016, 0.16, 1.5, cream, &(k + 1).to_string());
                small_print(&mut print, Vec2::new(0.16 + 0.46 * (k / 5) as f32, 0.728 + 0.045 * (k % 5) as f32), Vec2::new(0.46 + 0.46 * (k / 5) as f32, 0.74), 1, 0.011, cream * 0.85, rng);
            }
            print
        }
        // what fills the top of Subway's windows, their name along the foot of it
        Poster::Onions | Poster::Tomatoes | Poster::Open => {
            let mut print = Print::plain(ink(0x5A_16_1E));
            let skins: &[u32] = if poster == Poster::Onions { &[0xA8_2A_5A, 0xC8_4A_7A, 0x8A_1E_4A] } else { &[0xD8_22_1C, 0xC8_1A_16, 0xE0_38_24] };
            heap(&mut print, skins, 0.34, 1.0, rng);
            for x in [0.06, 0.55] {
                let at = Vec2::new(x, 0.93);
                let half = print.text(at, 0.1, 0.24, 0.85, white, "SUB");
                print.text(at + Vec2::X * (half + 0.01), 0.1, 0.24, 0.85, ink(0xF2_D0_1E), "WAY");
            }
            if poster == Poster::Open {
                print.rect(Vec2::new(0.0, 0.0), Vec2::new(1.0, 1.0), ink(0x10_16_18));
                print.ellipse(Vec2::new(0.5, 0.5), Vec2::new(0.36, 0.22), ink(0x2A_C8_4A));
                print.ellipse(Vec2::new(0.5, 0.5), Vec2::new(0.33, 0.185), ink(0x10_16_18));
                print.title(0.24, 0.76, 0.58, 0.17, 0.12, ink(0xF0_3A_2A), "OPEN");
            }
            print
        }
        Poster::Vine => {
            let mut print = Print::plain(ink(0x3A_0C_0A));
            heap(&mut print, &[0xD8_22_1C, 0xC8_1A_16, 0xE0_38_24], 0.24, 1.9, rng);
            for x in [0.2, 0.62] {
                stroke(&mut print, (x, 0.0), (x + 0.1, 0.3), 0.02, ink(0x4A_7A_2A));
                stroke(&mut print, (x + 0.1, 0.3), (x + 0.02, 0.55), 0.016, ink(0x4A_7A_2A));
            }
            print
        }
        // white ribbed sheet, twelve ribs to 2.4 m
        Poster::Ribs => {
            let mut print = Print::plain(Vec3::new(0.64, 0.65, 0.645));
            for k in 0..12 {
                let x = k as f32 / 12.0;
                print.rect(Vec2::new(x, 0.0), Vec2::new(x + 0.028, 1.0), Vec3::new(0.7, 0.71, 0.705));
                print.rect(Vec2::new(x + 0.028, 0.0), Vec2::new(x + 0.036, 1.0), Vec3::splat(0.36));
                print.rect(Vec2::new(x - 0.006, 0.0), Vec2::new(x, 1.0), Vec3::splat(0.5));
            }
            print
        }
        // what's along the front wall of the shop: the photo booth's sign and board, the bins' covers, the coin machine
        Poster::Booth => {
            let mut print = Print::plain(white);
            print.ellipse(Vec2::new(0.2, 0.5), Vec2::new(0.15, 0.4), ink(NAVY));
            print.text(Vec2::new(0.1, 0.64), 0.34, 0.24, 0.26, white, "MAX");
            print.text(Vec2::new(0.39, 0.44), 0.29, 0.17, 0.26, ink(NAVY), "PHOTO");
            print.text(Vec2::new(0.39, 0.84), 0.29, 0.17, 0.26, ink(NAVY), "BOOTH");
            print.ellipse(Vec2::new(0.87, 0.5), Vec2::new(0.1, 0.38), ink(0xF4_C8_1E));
            print.text(Vec2::new(0.825, 0.64), 0.34, 0.18, 0.26, ink(NAVY), "£6");
            print
        }
        Poster::BoothBoard => {
            let mut print = Print::plain(white);
            print.rect(Vec2::ZERO, Vec2::new(1.0, 0.36), ink(NAVY));
            print.title(0.08, 0.92, 0.1, 0.07, 0.16, ink(0xF4_C8_1E), "ID PHOTOS");
            small_print(&mut print, Vec2::new(0.2, 0.13), Vec2::new(0.9, 0.19), 2, 0.02, white, rng);
            print.title(0.08, 0.92, 0.27, 0.06, 0.17, white, "PASSPORT");
            print.title(0.08, 0.92, 0.34, 0.045, 0.15, ink(0xF4_C8_1E), "APPLICATION");
            for (x, y, shade) in [(0.3, 0.55, 0xC8_8A_6A), (0.66, 0.6, 0xE0_B0_90)] {
                print.ellipse(Vec2::new(x, y), Vec2::new(0.13, 0.08), ink(shade));
                print.ellipse(Vec2::new(x, y - 0.045), Vec2::new(0.13, 0.05), ink(0x3A_22_18));
                print.rect(Vec2::new(x - 0.16, y + 0.075), Vec2::new(x + 0.16, y + 0.13), ink(0x2A_4A_7A));
            }
            print.rect(Vec2::new(0.0, 0.86), Vec2::ONE, ink(NAVY));
            print
        }
        Poster::Recycle | Poster::Plastics => {
            let mut print = Print::plain(ink(0xE8_E8_E4));
            if poster == Poster::Recycle {
                print.ellipse(Vec2::new(0.5, 0.2), Vec2::new(0.24, 0.1), ink(0x3A_3C_40));
                small_print(&mut print, Vec2::new(0.2, 0.54), Vec2::new(0.86, 0.62), 2, 0.02, ink(NAVY), rng);
                print.rect(Vec2::new(0.06, 0.4), Vec2::new(0.4, 0.49), ink(0xF4_D8_1E));
            } else {
                print.round_rect(Vec2::new(0.16, 0.05), Vec2::new(0.84, 0.2), 0.04, ink(0x3A_3C_40));
                print.text(Vec2::new(0.12, 0.36), 0.085, 0.17, 1.1, ink(NAVY), "Soft");
                print.text(Vec2::new(0.12, 0.47), 0.085, 0.17, 1.1, ink(NAVY), "Plastics.");
                print.rect(Vec2::new(0.1, 0.54), Vec2::new(0.76, 0.64), ink(0xF4_D8_1E));
            }
            print.rect(Vec2::new(0.1, 0.7), Vec2::new(0.62, 0.94), ink(0xF4_D8_1E));
            print.title(0.14, 0.5, 0.87, 0.14, 0.24, ink(0xD8_22_2A), "R");
            print
        }
        Poster::Coins => {
            let mut print = Print::plain(ink(NAVY));
            print.rect(Vec2::new(0.05, 0.02), Vec2::new(0.95, 0.12), white);
            print.title(0.14, 0.86, 0.1, 0.07, 0.15, ink(0x2A_6A_B8), "coinstar");
            print.rect(Vec2::new(0.1, 0.17), Vec2::new(0.52, 0.34), ink(0x1A_8A_8A));
            print.rect(Vec2::new(0.16, 0.2), Vec2::new(0.34, 0.3), ink(0xE8_F0_F0));
            print.rect(Vec2::new(0.58, 0.16), Vec2::new(0.92, 0.42), ink(0xB8_D4_E8));
            print.rect(Vec2::new(0.03, 0.46), Vec2::new(0.97, 0.98), ink(0x6A_A8_C8));
            for _ in 0..16 {
                let (at, r) = (Vec2::new(rng.range(0.12, 0.88), rng.range(0.52, 0.92)), rng.range(0.05, 0.11));
                let half = Vec2::new(r, r * 0.47);
                print.ellipse(at, half, ink(0x7A_52_2A));
                print.ellipse(at, half * 0.9, ink([0xC8_8A_4A, 0xD8_D8_D4, 0xE0_B8_4A][(rng.f32() * 2.9) as usize]));
                print.ellipse(at, half * 0.55, ink([0xB0_70_38, 0xB8_B8_B4, 0xC0_98_38][(rng.f32() * 2.9) as usize]));
            }
            print.rect(Vec2::new(0.495, 0.46), Vec2::new(0.505, 0.98), ink(NAVY));
            print
        }
        Poster::BinFront => {
            let mut print = Print::plain(ink(0xC8_1E_28));
            print.ellipse(Vec2::new(0.5, 0.36), Vec2::new(0.36, 0.26), ink(0xF4_D0_1E));
            print.title(0.2, 0.8, 0.36, 0.1, 0.17, ink(NAVY), "Any 2 for");
            print.title(0.22, 0.78, 0.53, 0.15, 0.2, ink(NAVY), "£3");
            small_print(&mut print, Vec2::new(0.2, 0.74), Vec2::new(0.86, 0.9), 3, 0.025, white, rng);
            print
        }
        // sweets and gum on hooks at the end of a till
        Poster::SweetRack => {
            let mut print = Print::plain(ink(0xD8_D8_D4));
            for row in 0..5 {
                let foot = 0.19 + 0.195 * row as f32;
                for k in 0..7 {
                    let x = 0.03 + 0.138 * k as f32;
                    let shade = [0xC6_25_2B, 0x5B_2A_6E, 0x2A_66_B5, 0xE8_A0_1E, 0x2D_8B_47, 0xE8_56_7A, 0x1B_1B_1D][(k + row * 3) % 7];
                    print.rect(Vec2::new(x, foot - 0.14), Vec2::new(x + 0.118, foot), ink(shade));
                    print.rect(Vec2::new(x + 0.012, foot - 0.1), Vec2::new(x + 0.106, foot - 0.06), white);
                }
                print.rect(Vec2::new(0.0, foot), Vec2::new(1.0, foot + 0.022), ink(0xFA_FA_FA));
            }
            print
        }
        Poster::Pears => {
            let mut print = Print::plain(ink(0x4A_4A_16));
            heap(&mut print, &[0xA8_9A_2E, 0xB8_A8_3A, 0x9A_7A_26], 0.3, 1.35, rng);
            print
        }
        Poster::Apples => {
            let mut print = Print::plain(ink(0x5A_1A_10));
            heap(&mut print, &[0xC8_2A_1C, 0xD8_7A_2A, 0xA8_1E_1A, 0xE0_A0_3A], 0.22, 2.0, rng);
            print.polygon(&[Vec2::ZERO, Vec2::new(0.5, 0.0), Vec2::new(0.44, 0.34), Vec2::new(0.0, 0.42)], ink(0x7A_A8_2A));
            print.text(Vec2::new(0.05, 0.27), 0.17, 0.17, 0.5, white, "best");
            print
        }
        Poster::Loaves => {
            let mut print = Print::plain(ink(0x4A_22_0C));
            for k in 0..7 {
                let at = Vec2::new(0.02 + 0.16 * k as f32, 0.5 + 0.12 * (k % 2) as f32);
                print.ellipse(at, Vec2::new(0.13, 0.42), ink(0xB8_6A_24));
                print.ellipse(at - Vec2::new(0.02, 0.04), Vec2::new(0.1, 0.34), ink(0xD8_92_3E));
                for j in 0..3 {
                    let y = at.y - 0.2 + 0.18 * j as f32;
                    stroke(&mut print, (at.x - 0.08, y + 0.05), (at.x + 0.07, y - 0.04), 0.03, ink(0xF0_D0_90));
                }
            }
            print
        }
        // the sign over the travelators in the car park's lobby, all its words found
        Poster::StoreEntrance => {
            let mut print = Print::plain(ink(0x24_22_44));
            print.rect(Vec2::new(0.0, 0.46), Vec2::ONE, red * 0.75);
            print.rect(Vec2::new(0.8, 0.05), Vec2::new(1.0, 0.44), white);
            stroke(&mut print, (0.95, 0.38), (0.86, 0.14), 0.03, ink(0x24_22_44));
            print.polygon(&[Vec2::new(0.84, 0.1), Vec2::new(0.93, 0.14), Vec2::new(0.84, 0.26)], ink(0x24_22_44));
            print.text(Vec2::new(0.07, 0.33), 0.19, 0.12, 0.44, white, "Store Entrance");
            print.text(Vec2::new(0.07, 0.67), 0.12, 0.13, 0.42, white, "Please take a trolley before using");
            print.text(Vec2::new(0.07, 0.86), 0.12, 0.13, 0.42, white, "the travelator or customer lift");
            print
        }
        Poster::ToTheCars => {
            let mut print = Print::plain(blue * 0.5);
            print.rect(Vec2::ZERO, Vec2::new(0.24, 1.0), white);
            print.title(0.04, 0.2, 0.78, 0.56, 0.2, blue, "P");
            letters_across(&mut print, 4.4, 0.68, 0.36, 0.14, white, "   Car Park");
            print
        }
    }
}
