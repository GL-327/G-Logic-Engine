//! The other shops round the mall and what's along its walls. North of the passage to the shop: a notice board, the toilets, a front the
//! shop has boarded over in its own slats, a gift shop and one whose name can't be read, then the shop's bank's cash machines
//! (photographs 6 and 18). Across from the cafe: units that are guesses. Let into the shop's own
//! front: the cobbler's and the optician's (the survey's first and fourth).

use super::cafe::{a_board, part};
use super::letters;
use super::looks::NAVY_METAL;
use super::mall::{chequer, hello, plain, seen_from, BLACK, CEILING_AT, COLUMN, DOWNLIGHT, FRONT, LIBRARY, NORTH_FRONTS, SHOPS, STEEL, WHITE};
use super::posters::{Poster, Posters};
use super::scene::{Fill, Frame, Gap, Scene, Skin};
use crate::shop::plan::*;
use crate::shop::shelving::slab;
use crate::shop::stuff;
use glengine::glam::{Quat, Vec2, Vec3};
use glengine::physics::Rng;
use glengine::render::{Material, MeshData, Surface};
use glengine::{Context, Kit};
use std::sync::Arc;

const fn m(r: f32, g: f32, b: f32, rough: f32, surface: Surface) -> Material {
    Material::new(Vec3::new(r, g, b), rough, 0.0, surface)
}
pub const OAK: Material = m(0.52, 0.33, 0.16, 0.45, Surface::Wood);
const CREAM: Material = m(0.74, 0.7, 0.58, 0.7, Surface::Plain);
/// The inside of a room with its lights on, a good way in.
const LIT_WALL: Material = m(0.19, 0.18, 0.155, 0.9, Surface::Lamp);
const MAROON: Material = m(0.055, 0.009, 0.01, 0.4, Surface::Plain);
const CARPET: Material = m(0.24, 0.008, 0.02, 0.95, Surface::Cloth);
const LIME: Material = m(0.25, 0.5, 0.03, 0.6, Surface::Plain);
const PURPLE: Material = m(0.11, 0.012, 0.09, 0.7, Surface::Plain);
const SLAT: Material = m(0.3, 0.155, 0.075, 0.5, Surface::Wood);
const PALE_SLAT: Material = m(0.62, 0.45, 0.27, 0.5, Surface::Wood);
const BEHIND: Material = m(0.045, 0.024, 0.014, 0.7, Surface::Plain);
const SILVER: Material = Material::new(Vec3::new(0.42, 0.43, 0.44), 0.35, 0.8, Surface::Plain);

pub fn build(ctx: &mut Context, s: &mut Scene, posters: &Posters) {
    north(ctx, s, posters);
    corner(ctx, s, posters);
    across(ctx, s, posters);
    library(ctx, s, posters);
    cobbler(ctx, s, posters);
    optician(ctx, s, posters);
    shop_doors(ctx, posters);
}

/// Slats laid level over a dark backing.
fn slats(s: &mut Scene, ctx: &mut Context, f: Frame, u: [f32; 2], v: [f32; 2], stuff: Material) {
    s.block(ctx, f, u, v, [0.0, 0.05], plain(BEHIND), true);
    let mut y = v[0] + 0.02;
    while y + 0.06 < v[1] {
        s.block(ctx, f, u, [y, y + 0.062], [0.05, 0.09], plain(stuff), false);
        y += 0.094;
    }
}

/// A shop front between `u[0]` and `u[1]`: glass to the floor with a way in at `door` along it, and behind it a lit room `deep` metres
/// back with `inside` on its far wall.
#[allow(clippy::too_many_arguments)]
fn shop_window(ctx: &mut Context, s: &mut Scene, posters: &Posters, f: Frame, u: [f32; 2], head: f32, door: [f32; 2], deep: f32, inside: &[Poster]) {
    for (from, to) in [(u[0], door[0]), (door[1], u[1])] {
        if to - from > 0.3 {
            s.glaze(ctx, f, [from, to], [0.02, head], -0.12, ((to - from) / 1.4).round().max(1.0) as usize, true);
        }
    }
    s.block(ctx, f, door, [2.2, head], [-0.16, -0.08], plain(SILVER), true);
    let mut wall = MeshData::default();
    let each = (u[1] - u[0]) / inside.len() as f32;
    for (k, &poster) in inside.iter().enumerate() {
        posters.hang(&mut wall, poster, f.at(u[0] + each * (k as f32 + 0.5), 1.3, 0.004 - deep), f.out, Vec2::new(each - 0.12, 2.2), 0.24);
    }
    s.dressed(ctx, f, u, [0.0, head + 0.3], [-deep - 0.12, -deep], plain(LIT_WALL), Some(stuff::BOARD), &wall);
    for at in [[u[0] - 0.1, u[0]], [u[1], u[1] + 0.1]] {
        s.block(ctx, f, at, [0.0, head + 0.3], [-deep, -0.16], plain(LIT_WALL), true);
    }
    // its ceiling, with square lamps in it
    s.block(ctx, f, u, [head + 0.2, head + 0.3], [-deep, 0.0], plain(WHITE), true);
    let mut at = u[0] + 0.7;
    while at + 0.6 < u[1] {
        s.quad([f.at(at, head + 0.195, -0.3 * deep), f.at(at + 0.6, head + 0.195, -0.3 * deep), f.at(at + 0.6, head + 0.195, -0.3 * deep - 0.4), f.at(at, head + 0.195, -0.3 * deep - 0.4)], Vec3::NEG_Y, DOWNLIGHT);
        at += 1.6;
    }
}

/// The big grey columns between the fronts.
fn column(s: &mut Scene, ctx: &mut Context, f: Frame, u: f32) {
    s.block(ctx, f, [u - 0.3, u + 0.3], [0.0, CEILING_AT], [-0.5, 0.1], plain(COLUMN), true);
}

/// A board over a front, printed all across.
#[allow(clippy::too_many_arguments)]
fn fascia(s: &mut Scene, ctx: &mut Context, posters: &Posters, f: Frame, u: [f32; 2], v: [f32; 2], ground: Material, print: Option<(Poster, [f32; 2], f32)>) {
    let mut more = MeshData::default();
    if let Some((poster, on, lit)) = print {
        posters.hang(&mut more, poster, f.at(0.5 * (on[0] + on[1]), 0.5 * (v[0] + v[1]), 0.064), f.out, Vec2::new(on[1] - on[0], v[1] - v[0]), lit);
    }
    s.dressed(ctx, f, u, v, [-0.2, 0.06], plain(ground), Some(stuff::SIGN), &more);
}

/// The fronts along the north side of the passage, `u` metres east of the shop's wall.
fn north(ctx: &mut Context, s: &mut Scene, posters: &Posters) {
    let back = Frame::south(FRONT, -27.7);
    let f = Frame::south(FRONT, NORTH_FRONTS);
    let mut mesh = MeshData::default();
    // the bare wall next to the shop's doors: rails along it at a trolley's height, then the notices
    for y in [0.24, 0.66] {
        mesh.append(&glengine::tube(back.at(0.1, y, 0.07), back.at(6.6, y, 0.07), 0.03, 0.03, 8, STEEL));
    }
    let mut print = MeshData::default();
    posters.hang(&mut print, Poster::Community, back.at(5.2, 2.32, 0.044), back.out, Vec2::new(1.9, 0.5), 0.0);
    posters.hang(&mut print, Poster::Pinboard, back.at(5.2, 1.46, 0.044), back.out, Vec2::new(1.9, 1.1), 0.0);
    s.dressed(ctx, back, [4.2, 6.2], [0.86, 2.6], [0.0, 0.04], plain(OAK), Some(stuff::SIGN), &print);
    for u in [7.0, 9.5, 15.3, 20.5] {
        column(s, ctx, f, u);
    }
    // the toilets: pictures of who they're for on black, their name on navy, and the light on inside
    fascia(s, ctx, posters, f, [7.3, 9.2], [2.95, CEILING_AT], BLACK, Some((Poster::Pictograms, [7.35, 9.15], 0.5)));
    let mut name = MeshData::default();
    posters.hang(&mut name, Poster::Toilets, back.at(8.25, 2.68, 0.364), back.out, Vec2::new(1.86, 0.3), 0.15);
    s.dressed(ctx, back, [7.3, 9.2], [2.5, 2.86], [0.0, 0.36], plain(NAVY_METAL), Some(stuff::SIGN), &name);
    s.quad([back.at(7.3, 0.0, 0.01), back.at(9.2, 0.0, 0.01), back.at(9.2, 2.5, 0.01), back.at(7.3, 2.5, 0.01)], back.out, LIT_WALL);
    s.block(ctx, back, [7.4, 8.25], [0.0, 2.1], [0.02, 0.07], plain(OAK), true);
    s.block(ctx, back, [8.4, 8.43], [0.0, 2.5], [0.0, 0.5], plain(CREAM), true);

    // the front the shop's boarded over: its name on white, slats, and its HELLO
    const BOARDED: [f32; 2] = [9.8, 15.0];
    s.block(ctx, f, BOARDED, [2.82, CEILING_AT], [-0.2, 0.06], plain(m(0.72, 0.72, 0.71, 0.5, Surface::Plain)), true);
    s.block(ctx, f, BOARDED, [2.74, 2.82], [-0.1, 0.12], plain(CREAM), true);
    slats(s, ctx, Frame { origin: f.origin - f.out * 0.12, ..f }, BOARDED, [0.0, 2.74], SLAT);
    let right = Vec3::X;
    const SIGN: f32 = 0.46;
    letters::tesco_extra(&mut mesh, f.at(0.5 * (BOARDED[0] + BOARDED[1]) - 0.5 * letters::EXTRA_WIDE * SIGN, 3.24, 0.06), right, SIGN, 2.0);
    hello(&mut mesh, f.at(13.5, 1.78, -0.03), right);
    // somebody's collecting for something in front of it
    let mut stall = Kit::default();
    let mut cloth = |low: Vec3, high: Vec3, stuff: Material| slab(&mut stall.mesh, low, high, stuff);
    cloth(Vec3::new(-0.92, 0.12, -0.37), Vec3::new(0.92, 0.73, 0.37), m(0.02, 0.035, 0.2, 0.9, Surface::Cloth));
    for (x, z) in [(-0.6, 0.375), (0.05, 0.375), (0.62, 0.375), (-0.3, 0.375)] {
        cloth(Vec3::new(x - 0.09, 0.3, z - 0.004), Vec3::new(x + 0.09, 0.5, z), m(0.45, 0.02, 0.03, 0.9, Surface::Cloth));
    }
    for (x, z, shade) in [(-0.7, 0.0, 0xC8_3A_4A), (-0.4, 0.12, 0xF0_E8_D0), (0.1, -0.1, 0x3A_7A_B8), (0.5, 0.1, 0xF0_E8_D0), (0.75, -0.12, 0xD8_A0_2A)] {
        cloth(Vec3::new(x - 0.1, 0.75, z - 0.08), Vec3::new(x + 0.1, 0.8, z + 0.08), Material::new(crate::shop::goods::ink(shade), 0.7, 0.0, Surface::Plain));
    }
    part(&mut stall, Vec3::new(-0.95, 0.72, -0.4), Vec3::new(0.95, 0.75, 0.4), m(0.03, 0.05, 0.26, 0.9, Surface::Cloth), stuff::CHIPBOARD);
    ctx.spawn_kit(0x7184, &Arc::new(stall), f.at(11.4, 0.0, 0.95), Quat::IDENTITY, &[[Vec3::new(-0.95, 0.0, -0.4), Vec3::new(0.95, 0.75, 0.4)]]);

    // the gift shop
    const GIFTS: [f32; 2] = [15.6, 20.2];
    fascia(s, ctx, posters, f, GIFTS, [2.86, CEILING_AT], BLACK, Some((Poster::Doolally, [16.7, 20.1], 0.75)));
    posters.hang(&mut mesh, Poster::Phone, f.at(16.15, 3.4, 0.064), f.out, Vec2::new(1.0, 0.9), 0.3);
    shop_window(ctx, s, posters, f, GIFTS, 2.86, [18.6, 20.0], 0.68, &[Poster::Gifts, Poster::Gifts, Poster::Gifts]);
    // scarves out on a rail in front of it
    let mut scarves = Kit::default();
    for x in [-0.5, 0.5] {
        scarves.mesh.append(&glengine::tube(Vec3::new(x, 0.0, 0.0), Vec3::new(x, 1.5, 0.0), 0.016, 0.016, 7, STEEL));
        scarves.mesh.append(&glengine::tube(Vec3::new(x, 0.02, -0.25), Vec3::new(x, 0.02, 0.25), 0.016, 0.016, 7, STEEL));
    }
    scarves.mesh.append(&glengine::tube(Vec3::new(-0.5, 1.5, 0.0), Vec3::new(0.5, 1.5, 0.0), 0.016, 0.016, 7, STEEL));
    let mut rng = Rng::new(0x5CA2F);
    for k in 0..9 {
        let x = -0.44 + 0.11 * k as f32;
        let dye = [0x8A_6A_7A, 0x5A_2A_7A, 0xC8_9A_A8, 0x3A_4A_6A, 0xD8_D0_C4][(rng.f32() * 4.9) as usize];
        let long = rng.range(0.7, 1.0);
        slab(&mut scarves.mesh, Vec3::new(x - 0.045, 1.5 - long, -0.02), Vec3::new(x + 0.045, 1.52, 0.02), Material::new(crate::shop::goods::ink(dye), 0.95, 0.0, Surface::Cloth));
    }
    let (low, high, cloth) = (Vec3::new(-0.52, 0.0, -0.25), Vec3::new(0.52, 1.53, 0.25), stuff::CLOTH);
    scarves.part(low, high, cloth.breaks, cloth.gives, cloth.substance, 25.0);
    let scarves = Arc::new(scarves);
    for u in [16.6, 18.0] {
        ctx.spawn_kit(0x7185, &scarves, f.at(u, 0.0, 0.6), Quat::from_rotation_y(0.12 * (u - 17.0)), &[[low, high]]);
    }
    s.draw(f.at(10.0, 1.5, 0.0), &mesh);
}

/// Round the corner past the gift shop: a front with a white board over it, then the bank's panel and its machines.
fn corner(ctx: &mut Context, s: &mut Scene, posters: &Posters) {
    let hall = (56.0, -14.0);
    let (a, b, c) = ((57.8, -26.9), (62.0, -23.0), (65.4, -26.2));
    let f = seen_from(hall, a, b);
    let long = Frame::length(a, b);
    fascia(s, ctx, posters, f, [0.1, long - 0.2], [2.86, CEILING_AT], m(0.27, 0.27, 0.26, 0.9, Surface::Lamp), None);
    shop_window(ctx, s, posters, f, [0.2, long - 0.3], 2.86, [1.6, 2.7], 1.7, &[Poster::Repairs, Poster::Repairs]);
    let mut stuck = MeshData::default();
    for (u, v, poster, size) in [(0.75, 2.1, Poster::Notice, 0.5), (3.6, 2.2, Poster::Dots, 0.6), (4.3, 1.5, Poster::Data, 0.44)] {
        posters.hang(&mut stuck, poster, f.at(u, v, -0.1), f.out, Vec2::new(size, size * 1.2), 0.0);
    }
    s.draw(f.at(2.0, 1.5, 0.0), &stuck);
    column(s, ctx, f, long - 0.1);
    // the wall beyond it: navy with a red panel let into it, "Free Cash", and three machines
    let f = seen_from((66.0, -15.0), b, c);
    let long = Frame::length(b, c);
    s.block(ctx, f, [0.0, long], [0.0, CEILING_AT + 0.1], [-0.3, 0.0], plain(WHITE), true);
    let right = Vec3::Y.cross(f.out);
    // left to right as it's read
    let on = |x: f32| if right.dot(f.along) > 0.0 { 0.45 + x } else { long - 0.2 - x };
    let span = |x0: f32, x1: f32| { let (a, b) = (on(x0), on(x1)); [a.min(b), a.max(b)] };
    let mut print = MeshData::default();
    posters.hang(&mut print, Poster::TescoBank, f.at(on(1.3), 1.45, 0.064), f.out, Vec2::new(2.6, 2.5), 0.1);
    s.dressed(ctx, f, span(0.0, 3.9), [0.0, 2.72], [0.0, 0.06], plain(NAVY_METAL), Some(stuff::SIGN), &print);
    let mut print = MeshData::default();
    posters.hang(&mut print, Poster::FreeCash, f.at(on(2.35), 1.2, 0.104), f.out, Vec2::new(2.7, 2.3), 0.12);
    s.dressed(ctx, f, span(0.98, 3.72), [0.0, 2.36], [0.06, 0.1], plain(m(0.5, 0.012, 0.022, 0.5, Surface::Plain)), Some(stuff::SIGN), &print);
    for k in 0..3 {
        let x = 1.55 + 0.8 * k as f32;
        let mut face = MeshData::default();
        posters.hang(&mut face, Poster::CashMachine, f.at(on(x), 1.18, 0.244), f.out, Vec2::new(0.6, 1.0), 0.3);
        s.dressed(ctx, f, span(x - 0.32, x + 0.32), [0.6, 1.75], [0.1, 0.24], plain(m(0.045, 0.05, 0.06, 0.4, Surface::Plain)), Some(stuff::SHEET), &face);
    }
}

/// The units across the passage from the cafe, from the pavilion down: three units to let.
fn across(ctx: &mut Context, s: &mut Scene, posters: &Posters) {
    let f = seen_from((55.0, -8.0), SHOPS[0], SHOPS[1]);
    let each = Frame::length(SHOPS[0], SHOPS[1]) / 3.0;
    let mut mesh = MeshData::default();
    for k in 0..3 {
        let u = [each * k as f32 + 0.3, each * (k + 1) as f32 - 0.3];
        column(s, ctx, f, u[0] - 0.3);
        fascia(s, ctx, posters, f, u, [2.86, CEILING_AT], NAVY_METAL, None);
        s.punch(ctx, f, u, [0.0, 2.86], [-0.3, 0.0], plain(SILVER), &[Gap { u: [u[0] + 0.1, u[1] - 0.1], v: [0.0, 2.8], fill: Fill::Shutter }]);
    }
    column(s, ctx, f, each * 3.0 - 0.1);
    chequer(&mut mesh, f, [0.0, each * 3.0], 0.1, 3);
    s.draw(f.at(10.0, 0.0, 0.0), &mesh);
}

/// The library's front, south of the way to the Town Hall. OpenStreetMap has it here; the look of it's a guess.
fn library(ctx: &mut Context, s: &mut Scene, posters: &Posters) {
    let f = seen_from((42.0, 30.0), LIBRARY[0], LIBRARY[1]);
    let long = Frame::length(LIBRARY[0], LIBRARY[1]);
    fascia(s, ctx, posters, f, [0.0, long], [2.86, CEILING_AT], NAVY_METAL, Some((Poster::LibrarySign, [3.0, 9.0], 0.2)));
    let count = 4;
    let each = long / count as f32;
    for k in 0..count {
        let u = [each * k as f32 + 0.3, each * (k + 1) as f32 - 0.3];
        column(s, ctx, f, u[0] - 0.3);
        let door = if k == 1 { [u[0] + 2.0, u[0] + 3.6] } else { [u[1], u[1]] };
        shop_window(ctx, s, posters, f, u, 2.86, door, 2.2, &[Poster::Books, Poster::Books, Poster::Books]);
    }
    column(s, ctx, f, long - 0.3);
}

/// Timpson: a maroon board with its name in serifs, glass, red carpet, keys on lime green at the left, repairs at the right, an oak
/// counter across the back (the survey's first photograph).
fn cobbler(ctx: &mut Context, s: &mut Scene, posters: &Posters) {
    let (low, high) = COBBLER;
    let f = Frame::east(FRONT, 0.0);
    let (z0, z1) = (low.y, high.y);
    let mut name = MeshData::default();
    posters.hang(&mut name, Poster::Timpson, f.at(0.5 * (z0 + z1), 3.2, 0.124), f.out, Vec2::new(6.2, 0.98), 0.12);
    s.dressed(ctx, f, [z0 - 0.3, z1 + 0.3], [2.7, 3.7], [0.0, 0.12], plain(MAROON), Some(stuff::SIGN), &name);
    // its walls, against the front of the shop, whose side of them's cream
    let room = [0.0, 3.1];
    let walls = Skin { outer: CREAM, inner: LIT_WALL, edge: CREAM };
    s.block(ctx, Frame::west(low.x, z0), [0.0, z1 - z0], room, [-0.1, 0.0], walls, true);
    let mut goods = MeshData::default();
    posters.hang(&mut goods, Poster::Repairs, Vec3::new(35.0, 1.35, z0 + 0.104), Vec3::Z, Vec2::new(3.0, 2.0), 0.16);
    s.dressed(ctx, Frame::north(low.x, z0), [0.0, high.x - low.x], room, [-0.1, 0.0], walls, Some(stuff::BOARD), &goods);
    let mut keys = MeshData::default();
    posters.hang(&mut keys, Poster::Keys, Vec3::new(35.0, 1.5, z1 - 0.104), Vec3::NEG_Z, Vec2::new(3.0, 2.2), 0.16);
    s.dressed(ctx, Frame::south(low.x, z1), [0.0, high.x - low.x], room, [-0.1, 0.0], Skin { inner: LIME, ..walls }, Some(stuff::BOARD), &keys);
    s.cuboid(ctx, Vec3::new(low.x, 3.1, z0), Vec3::new(high.x, 3.2, z1), Skin { outer: CREAM, inner: CREAM, edge: CREAM }, true);
    let mut mesh = MeshData::default();
    letters::face(&mut mesh, [Vec3::new(low.x + 0.1, 0.006, z0 + 0.1), Vec3::new(high.x + 0.45, 0.006, z0 + 0.1), Vec3::new(high.x + 0.45, 0.006, z1 - 0.1), Vec3::new(low.x + 0.1, 0.006, z1 - 0.1)], Vec3::Y, CARPET);
    for x in [34.2, 35.8] {
        for z in [z0 + 1.2, 0.5 * (z0 + z1), z1 - 1.2] {
            letters::face(&mut mesh, [Vec3::new(x - 0.3, 3.09, z - 0.3), Vec3::new(x + 0.3, 3.09, z - 0.3), Vec3::new(x + 0.3, 3.09, z + 0.3), Vec3::new(x - 0.3, 3.09, z + 0.3)], Vec3::NEG_Y, DOWNLIGHT);
        }
    }
    s.draw(Vec3::new(35.0, 1.0, 21.0), &mesh);
    // the front itself: silver frames, a pair of doors standing open towards the left
    let glass = |s: &mut Scene, ctx: &mut Context, u: [f32; 2], lights: usize| s.glaze(ctx, f, u, [0.02, 2.62], -0.2, lights, true);
    glass(s, ctx, [z0 + 0.2, z1 - 2.0], 3);
    glass(s, ctx, [z1 - 0.75, z1 - 0.2], 1);
    s.block(ctx, f, [z1 - 2.0, z1 - 0.75], [2.25, 2.62], [-0.24, -0.16], plain(SILVER), true);
    let mut counter = Kit::default();
    part(&mut counter, Vec3::new(-0.3, 0.0, -1.3), Vec3::new(0.3, 1.0, 1.3), OAK, stuff::CHIPBOARD);
    part(&mut counter, Vec3::new(-0.34, 1.0, -1.34), Vec3::new(0.34, 1.04, 1.34), WHITE, stuff::CHIPBOARD);
    part(&mut counter, Vec3::new(-0.1, 1.04, 0.5), Vec3::new(0.1, 1.34, 0.9), BLACK, stuff::PLASTIC);
    ctx.spawn_kit(0x7186, &Arc::new(counter), Vec3::new(low.x + 1.1, 0.0, 0.5 * (z0 + z1)), Quat::IDENTITY, &[[Vec3::new(-0.34, 0.0, -1.34), Vec3::new(0.34, 1.04, 1.34)]]);
    // a second one by the door, red below, for dry cleaning and photographs, stands of polish and laces, and on the back wall what's
    // been cleaned and shelves of what's for sale
    let mut desk = Kit::default();
    part(&mut desk, Vec3::new(-0.62, 0.0, -0.25), Vec3::new(0.62, 0.94, 0.25), m(0.4, 0.02, 0.03, 0.5, Surface::Plain), stuff::CHIPBOARD);
    part(&mut desk, Vec3::new(-0.66, 0.94, -0.29), Vec3::new(0.66, 0.98, 0.29), WHITE, stuff::CHIPBOARD);
    part(&mut desk, Vec3::new(0.1, 0.98, -0.14), Vec3::new(0.45, 1.3, 0.12), BLACK, stuff::PLASTIC);
    ctx.spawn_kit(0x718A, &Arc::new(desk), Vec3::new(high.x - 0.7, 0.0, z1 - 0.45), Quat::IDENTITY, &[[Vec3::new(-0.66, 0.0, -0.29), Vec3::new(0.66, 0.98, 0.29)]]);
    let mut stand = Kit::default();
    for (turn, out) in [(1.0f32, Vec3::X), (-1.0, Vec3::NEG_X)] {
        posters.hang(&mut stand.mesh, Poster::Repairs, Vec3::new(0.182 * turn, 0.88, 0.0), out, Vec2::new(0.96, 1.36), 0.1);
    }
    slab(&mut stand.mesh, Vec3::new(-0.26, 0.0, -0.5), Vec3::new(0.26, 0.16, 0.5), BLACK);
    part(&mut stand, Vec3::new(-0.18, 0.16, -0.5), Vec3::new(0.18, 1.6, 0.5), WHITE, stuff::CHIPBOARD);
    let stand = Arc::new(stand);
    for (x, z, turn) in [(high.x - 0.75, z0 + 1.15, 0.35), (high.x - 0.7, z0 + 2.75, -0.2)] {
        ctx.spawn_kit(0x718B, &stand, Vec3::new(x, 0.0, z), Quat::from_rotation_y(turn), &[[Vec3::new(-0.26, 0.0, -0.5), Vec3::new(0.26, 1.6, 0.5)]]);
    }
    let mut back = Kit::default();
    posters.hang(&mut back.mesh, Poster::Repairs, Vec3::new(0.182, 1.5, 1.35), Vec3::X, Vec2::new(2.2, 1.9), 0.16);
    part(&mut back, Vec3::new(0.0, 0.5, 0.25), Vec3::new(0.18, 2.5, 2.45), WHITE, stuff::CHIPBOARD);
    back.mesh.append(&glengine::tube(Vec3::new(0.35, 1.9, -2.6), Vec3::new(0.35, 1.9, 0.1), 0.014, 0.014, 6, STEEL));
    back.part(Vec3::new(0.33, 1.88, -2.6), Vec3::new(0.37, 1.92, 0.1), stuff::RAILING.breaks, stuff::RAILING.gives, stuff::RAILING.substance, stuff::RAILING.density);
    for k in 0..14 {
        let at = Vec3::new(0.35, 1.84, -2.45 + 0.18 * k as f32);
        let dye = [0x1E_2A_44, 0x2B_2B_2E, 0x8A_8A_90, 0xE4_E0_D8, 0x5A_3A_2A][k * 3 % 5];
        crate::shop::inside::hung(&mut back.mesh, at, Quat::IDENTITY, crate::shop::goods::ink(dye), 1.0, None);
        back.part(at - Vec3::new(0.26, 1.0, 0.05), at + Vec3::new(0.26, 0.05, 0.05), stuff::CLOTH.breaks, stuff::CLOTH.gives, stuff::CLOTH.substance, stuff::CLOTH.density);
    }
    ctx.spawn_kit(0x718C, &Arc::new(back), Vec3::new(low.x + 0.11, 0.0, 0.5 * (z0 + z1)), Quat::IDENTITY, &[[Vec3::new(0.0, 0.5, -2.6), Vec3::new(0.5, 2.5, 2.45)]]);
    // a dark red flag on a round foot
    let at = Vec3::new(FRONT + 0.8, 0.0, z0 - 0.5);
    let mut flag = Kit::default();
    flag.mesh.append(&glengine::tube(Vec3::Y * 0.02, Vec3::Y * 2.4, 0.012, 0.008, 6, BLACK));
    let edge = [(0.0, 0.5), (0.52, 0.66), (0.6, 1.7), (0.42, 2.25), (0.0, 2.4)];
    for (turn, way) in [(1.0f32, Vec3::X), (-1.0, Vec3::NEG_X)] {
        let mut points: Vec<Vec3> = edge.iter().map(|&(z, y)| Vec3::new(0.004 * turn, y, -z)).collect();
        if turn < 0.0 {
            points.reverse();
        }
        flag.mesh.add_polygon(&points, way, CARPET);
    }
    let round = stuff::BLADE;
    slab(&mut flag.mesh, Vec3::new(-0.2, 0.0, -0.2), Vec3::new(0.2, 0.09, 0.2), BLACK);
    flag.part(Vec3::new(-0.2, 0.0, -0.6), Vec3::new(0.2, 2.4, 0.2), round.breaks, round.gives, round.substance, 40.0);
    ctx.spawn_kit(0x7187, &Arc::new(flag), at, Quat::IDENTITY, &[[Vec3::new(-0.2, 0.0, -0.2), Vec3::new(0.2, 1.8, 0.2)]]);
    let mut mesh = MeshData::default();
    chequer(&mut mesh, f, [z0 - 1.0, z1 + 1.0], 0.1, 3);
    s.draw(Vec3::new(FRONT, 0.0, 20.0), &mesh);
}

/// Vision Express, open to the front of the shop: a pale slatted band with its board on it, boarded floor, white walls of frames, a purple
/// back and a stand of sunglasses in the middle (the survey's fourth photograph).
fn optician(ctx: &mut Context, s: &mut Scene, posters: &Posters) {
    let (low, high) = OPTICIAN;
    let (z0, z1) = (low.y, high.y);
    let f = Frame::west(low.x, z0);
    let long = z1 - z0;
    let mut name = MeshData::default();
    posters.hang(&mut name, Poster::VisionExpress, f.at(0.5 * long, 3.05, 0.134), f.out, Vec2::new(2.9, 0.74), 0.12);
    slats(s, ctx, f, [0.0, long], [2.6, 3.5], PALE_SLAT);
    s.dressed(ctx, f, [0.5 * long - 1.5, 0.5 * long + 1.5], [2.65, 3.45], [0.09, 0.13], plain(BLACK), Some(stuff::SIGN), &name);
    s.block(ctx, f, [0.0, long], [2.5, 3.5], [low.x - high.x, -0.02], plain(WHITE), true);
    let walls = Skin { outer: CREAM, inner: WHITE, edge: WHITE };
    for (frame, out, z) in [(Frame::north(low.x, z0), Vec3::Z, z0 + 0.104), (Frame::south(low.x, z1), Vec3::NEG_Z, z1 - 0.104)] {
        let mut frames = MeshData::default();
        for k in 0..2 {
            posters.hang(&mut frames, Poster::Glasses, Vec3::new(low.x + 1.05 + 1.85 * k as f32, 1.45, z), out, Vec2::new(1.7, 1.5), 0.05);
        }
        s.dressed(ctx, frame, [0.0, high.x - low.x], [0.0, 2.5], [-0.1, 0.0], walls, Some(stuff::BOARD), &frames);
    }
    s.block(ctx, Frame::west(high.x - 0.02, z0), [0.1, long - 0.1], [0.0, 2.5], [0.0, 0.06], plain(PURPLE), true);
    let mut mesh = MeshData::default();
    letters::face(&mut mesh, [Vec3::new(low.x, 0.006, z0), Vec3::new(high.x, 0.006, z0), Vec3::new(high.x, 0.006, z1), Vec3::new(low.x, 0.006, z1)], Vec3::Y, m(0.36, 0.24, 0.13, 0.4, Surface::Wood));
    for x in [low.x + 1.1, low.x + 2.7] {
        for z in [z0 + 1.6, 0.5 * (z0 + z1), z1 - 1.6] {
            letters::face(&mut mesh, [Vec3::new(x - 0.3, 2.49, z - 0.3), Vec3::new(x + 0.3, 2.49, z - 0.3), Vec3::new(x + 0.3, 2.49, z + 0.3), Vec3::new(x - 0.3, 2.49, z + 0.3)], Vec3::NEG_Y, DOWNLIGHT);
        }
    }
    s.draw(Vec3::new(low.x + 1.0, 1.0, z0 + 1.0), &mesh);
    let mut stand = Kit::default();
    for (out, x) in [(Vec3::NEG_X, -0.304), (Vec3::X, 0.304)] {
        posters.hang(&mut stand.mesh, Poster::Solaris, Vec3::new(x, 1.12, 0.0), out, Vec2::new(1.5, 1.72), 0.12);
    }
    slab(&mut stand.mesh, Vec3::new(-0.42, 0.0, -0.85), Vec3::new(0.42, 0.22, 0.85), BLACK);
    part(&mut stand, Vec3::new(-0.3, 0.22, -0.78), Vec3::new(0.3, 2.0, 0.78), WHITE, stuff::CHIPBOARD);
    ctx.spawn_kit(0x7188, &Arc::new(stand), Vec3::new(low.x + 0.9, 0.0, 0.5 * (z0 + z1)), Quat::IDENTITY, &[[Vec3::new(-0.42, 0.0, -0.85), Vec3::new(0.42, 2.0, 0.85)]]);
}

/// Outside the shop's own doors: bags of logs and salt stacked on pallets under the HELLO, and a board (the survey's photographs of the
/// entrance).
fn shop_doors(ctx: &mut Context, posters: &Posters) {
    let mut rng = Rng::new(0x5A17);
    let mut stack = Kit::default();
    let timber = m(0.36, 0.25, 0.14, 0.9, Surface::Wood);
    for k in 0..3 {
        let z = -0.5 + 0.44 * k as f32;
        slab(&mut stack.mesh, Vec3::new(-0.42, 0.0, z), Vec3::new(0.42, 0.1, z + 0.1), timber);
    }
    part(&mut stack, Vec3::new(-0.45, 0.1, -0.55), Vec3::new(0.45, 0.14, 0.55), timber, stuff::TIMBER);
    let bag = crate::shop::stuff::Stuff { density: 240.0, ..stuff::CLOTH };
    for layer in 0..5 {
        for i in 0..2 {
            for j in 0..2 {
                let low = Vec3::new(-0.44 + 0.44 * i as f32, 0.14 + 0.17 * layer as f32, -0.53 + 0.53 * j as f32) + Vec3::new(rng.range(-0.02, 0.02), 0.0, rng.range(-0.02, 0.02));
                let high = low + Vec3::new(0.43, 0.175, 0.52);
                let shade = Vec3::new(0.42, 0.32, 0.22) * rng.range(0.7, 1.15);
                stack.mesh.append(&glengine::rounded_box(low, high, 0.05, Material::new(shade, 0.4, 0.0, Surface::Plain)));
                let red = [Vec3::new(high.x + 0.002, low.y + 0.05, high.z - 0.12), Vec3::new(high.x + 0.002, low.y + 0.05, low.z + 0.12), Vec3::new(high.x + 0.002, high.y - 0.04, low.z + 0.12), Vec3::new(high.x + 0.002, high.y - 0.04, high.z - 0.12)];
                letters::face(&mut stack.mesh, red, Vec3::X, m(0.4, 0.03, 0.03, 0.5, Surface::Plain));
                stack.part(low, high, bag.breaks, bag.gives, bag.substance, bag.density);
            }
        }
    }
    let stack = Arc::new(stack);
    for z in [WAY_IN.z + 2.0, WAY_IN.z + 3.3] {
        ctx.spawn_kit(0x7189, &stack, Vec3::new(FRONT + 0.75, 0.0, z), Quat::IDENTITY, &[[Vec3::new(-0.45, 0.0, -0.55), Vec3::new(0.45, 1.0, 0.55)]]);
    }
    a_board(ctx, posters, Poster::Community, Vec3::new(FRONT + 1.7, 0.0, WAY_IN.z + 1.75), Vec3::X, Vec2::new(0.55, 1.2));
}
