//! The front of the shop between its doors and the shelves: security pillars, baskets, flowers, papers, and along the front wall the photo
//! booth, the coin machine, the bins for clothes and soft plastic and what's been left standing about (the survey's second, third and fifth
//! photographs, and its photographs of the entrance). That they're there is found but for the flowers, papers and baskets; none of the
//! photographs shows where.

use super::inside::{fixed, made_of, panel, printed};
use super::outside::scene::Scene;
use super::outside::{a_board, Poster, Posters};
use super::plan::*;
use super::shelving::slab;
use super::signs::{Sign, Signs};
use super::stuff::{self, Stuff};
use glengine::glam::{Quat, Vec2, Vec3};
use glengine::physics::Rng;
use glengine::render::{Material, MeshData, Surface};
use glengine::{Context, Kit};
use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

const fn plain(r: f32, g: f32, b: f32, rough: f32) -> Material {
    Material::new(Vec3::new(r, g, b), rough, 0.0, Surface::Plain)
}
const WHITE: Material = plain(0.78, 0.78, 0.76, 0.5);
const PALE: Material = plain(0.62, 0.6, 0.53, 0.4);
const NAVY: Material = plain(0.012, 0.022, 0.09, 0.45);
const BLACK: Material = plain(0.02, 0.021, 0.024, 0.5);
const BLUE: Material = plain(0.01, 0.06, 0.24, 0.5);
const GREEN: Material = plain(0.02, 0.12, 0.05, 0.6);
const RED: Material = plain(0.5, 0.012, 0.018, 0.4);
const STEEL: Material = Material::new(Vec3::new(0.42, 0.43, 0.45), 0.35, 0.9, Surface::Metal);

pub fn build(ctx: &mut Context, s: &mut Scene, signs: &Signs, posters: &Posters) {
    pillars(ctx);
    baskets(ctx);
    flowers(ctx);
    papers(ctx, signs);
    front_wall(ctx, s, posters);
    cages(ctx);
    bins(ctx, posters);
    fridges(ctx, posters);
    // a navy board at the end of each row of self-checkouts (photograph 3 of them)
    for z in [-5.6, 3.8] {
        a_board(ctx, posters, Poster::Community, Vec3::new(25.4, 0.0, z), Vec3::NEG_X, Vec2::new(0.55, 1.1));
    }
}

/// Pale flat pillars either side of each way through, 1.75 m high (survey), with a bumper at the foot of each.
fn pillars(ctx: &mut Context) {
    let mut k = Kit::default();
    slab(&mut k.mesh, Vec3::new(-0.3, 0.0, -0.09), Vec3::new(0.3, 0.28, 0.09), STEEL);
    k.mesh.append(&glengine::rounded_box(Vec3::new(-0.26, 0.1, -0.05), Vec3::new(0.26, 1.75, 0.05), 0.045, PALE));
    made_of(&mut k, Vec3::new(-0.3, 0.0, -0.09), Vec3::new(0.3, 1.75, 0.09), stuff::PLASTIC);
    let k = Arc::new(k);
    for way in [WAY_IN, WAY_OUT] {
        for side in [-1.25, 1.25] {
            ctx.spawn_kit(0x71B0, &k, way + Vec3::new(-0.95, 0.0, side), Quat::IDENTITY, &[[Vec3::new(-0.3, 0.0, -0.09), Vec3::new(0.3, 1.75, 0.09)]]);
        }
    }
}

/// Hand baskets in two stacks on a wheeled base, their handles down.
pub fn basket_stacks() -> Kit {
    let mut k = Kit::default();
    for (x, count) in [(-0.27, 13), (0.27, 9)] {
        for n in 0..count {
            let y = 0.12 + 0.055 * n as f32;
            let last = n + 1 == count;
            let high = if last { 0.22 } else { 0.05 };
            let (wide, deep) = (0.235, 0.165);
            for (a, b) in [((-wide, -deep), (wide, -deep + 0.012)), ((-wide, deep - 0.012), (wide, deep)), ((-wide, -deep), (-wide + 0.012, deep)), ((wide - 0.012, -deep), (wide, deep))] {
                slab(&mut k.mesh, Vec3::new(x + a.0, y, a.1), Vec3::new(x + b.0, y + high, b.1), BLUE);
            }
            if last {
                slab(&mut k.mesh, Vec3::new(x - wide, y, -deep), Vec3::new(x + wide, y + 0.012, deep), BLUE);
                for z in [-0.05, 0.05] {
                    slab(&mut k.mesh, Vec3::new(x - wide + 0.02, y + 0.215, z - 0.01), Vec3::new(x + wide - 0.02, y + 0.23, z + 0.01), BLACK);
                }
            }
        }
        let stuff = Stuff { density: 90.0, ..stuff::BLADE };
        k.part(Vec3::new(x - 0.235, 0.1, -0.165), Vec3::new(x + 0.235, 0.34 + 0.055 * count as f32, 0.165), stuff.breaks, stuff.gives, stuff.substance, stuff.density);
    }
    panel(&mut k, Vec3::new(-0.52, 0.04, -0.2), Vec3::new(0.52, 0.1, 0.2), STEEL, stuff::SHEET);
    k
}

fn baskets(ctx: &mut Context) {
    let k = Arc::new(basket_stacks());
    for (at, turn) in [(Vec3::new(35.9, 0.0, -28.0), FRAC_PI_2), (Vec3::new(35.9, 0.0, -21.6), FRAC_PI_2), (Vec3::new(24.4, 0.0, -18.9), 0.0)] {
        ctx.spawn_kit(0x71B1, &k, at, Quat::from_rotation_y(turn), &[[Vec3::new(-0.52, 0.0, -0.2), Vec3::new(0.52, 0.88, 0.2)]]);
    }
}

/// Bunches in black buckets on three steps.
pub fn flower_stand() -> Kit {
    let mut rng = Rng::new(0xF10E);
    let mut k = Kit::default();
    let leaf = plain(0.03, 0.12, 0.03, 0.8);
    for step in 0..3 {
        let (y, z) = (0.12 + 0.28 * step as f32, 0.36 - 0.34 * step as f32);
        panel(&mut k, Vec3::new(-1.0, 0.0, z - 0.17), Vec3::new(1.0, y, z + 0.17), BLACK, stuff::SHEET);
        for n in 0..7 {
            let foot = Vec3::new(-0.84 + 0.28 * n as f32, y, z);
            k.mesh.append(&glengine::tube(foot, foot + Vec3::Y * 0.26, 0.095, 0.125, 10, BLACK));
            let petal = [0xE8_4A_6A, 0xF4_D0_3A, 0xF8_F4_F0, 0xD8_2A_3A, 0xE8_8A_C0, 0x8A_4A_B8, 0xF0_8A_2E][(rng.f32() * 6.9) as usize];
            for _ in 0..13 {
                let lean = Vec3::new(rng.range(-1.0, 1.0), 0.0, rng.range(-1.0, 1.0)) * 0.13;
                let head = foot + Vec3::Y * rng.range(0.38, 0.52) + lean;
                let mut bloom = MeshData::sphere(rng.range(0.028, 0.045), 6, 4, Material::new(super::goods::ink(petal) * rng.range(0.75, 1.1), 0.7, 0.0, Surface::Plain));
                bloom.vertices.iter_mut().for_each(|v| v.position = (Vec3::from(v.position) + head).to_array());
                k.mesh.append(&bloom);
                k.mesh.append(&glengine::tube(foot + Vec3::Y * 0.2 + lean * 0.3, head, 0.006, 0.004, 3, leaf));
            }
            // clear film round each bunch comes out as a pale collar
            k.mesh.append(&glengine::tube(foot + Vec3::Y * 0.26, foot + Vec3::Y * 0.36, 0.09, 0.13, 8, leaf));
            made_of(&mut k, foot - Vec3::new(0.12, 0.0, 0.12), foot + Vec3::new(0.12, 0.54, 0.12), Stuff { density: 110.0, ..stuff::CLOTH });
        }
    }
    k
}

fn flowers(ctx: &mut Context) {
    let low = Vec3::new(-1.0, 0.0, -0.5);
    ctx.spawn_kit(0x71B2, &Arc::new(flower_stand()), Vec3::new(31.2, 0.0, -28.4), Quat::from_rotation_y(FRAC_PI_2), &[[low, Vec3::new(1.0, 0.95, 0.53)]]);
}

/// Papers and magazines: a tall rack of covers against the front wall and a low stand of the day's papers.
fn papers(ctx: &mut Context, signs: &Signs) {
    let mut k = Kit::default();
    for row in 0..4 {
        let (y, z) = (0.42 + 0.36 * row as f32, 0.3 - 0.06 * row as f32);
        let corners = [Vec3::new(-1.18, y, z), Vec3::new(1.18, y, z), Vec3::new(1.18, y + 0.3, z - 0.07), Vec3::new(-1.18, y + 0.3, z - 0.07)];
        let from = 0.5 + 0.25 * (row % 2) as f32;
        k.mesh.add_print(corners, signs.print(Sign::Papers), Vec2::new(0.0, from + 0.25), Vec2::new(1.0, from), printed(0.35, 0.0));
        slab(&mut k.mesh, Vec3::new(-1.2, y - 0.02, z - 0.02), Vec3::new(1.2, y + 0.05, z + 0.03), WHITE);
    }
    slab(&mut k.mesh, Vec3::new(-1.2, 0.0, 0.0), Vec3::new(1.2, 0.36, 0.34), WHITE);
    panel(&mut k, Vec3::new(-1.22, 0.0, -0.02), Vec3::new(1.22, 1.95, 0.02), WHITE, stuff::CHIPBOARD);
    made_of(&mut k, Vec3::new(-1.2, 0.0, 0.0), Vec3::new(1.2, 0.36, 0.34), stuff::SHEET);
    ctx.spawn_kit(0x71B3, &Arc::new(k), Vec3::new(EAST - 0.03, 0.0, -16.2), Quat::from_rotation_y(-FRAC_PI_2), &[[Vec3::new(-1.22, 0.0, 0.0), Vec3::new(1.22, 1.95, 0.36)]]);
    ctx.spawn_kit(0x71B4, &Arc::new(todays(signs)), Vec3::new(31.4, 0.0, -21.4), Quat::from_rotation_y(FRAC_PI_2), &[[Vec3::new(-0.72, 0.0, -0.18), Vec3::new(0.72, 0.75, 0.41)]]);
}

/// The low stand of the day's papers.
pub fn todays(signs: &Signs) -> Kit {
    let mut k = Kit::default();
    for row in 0..2 {
        let (y, z) = (0.4 + 0.26 * row as f32, 0.12 - 0.3 * row as f32);
        let corners = [Vec3::new(-0.7, y, z + 0.28), Vec3::new(0.7, y, z + 0.28), Vec3::new(0.7, y + 0.16, z), Vec3::new(-0.7, y + 0.16, z)];
        k.mesh.add_print(corners, signs.print(Sign::Papers), Vec2::new(0.0, 0.25 * (row + 1) as f32), Vec2::new(1.0, 0.25 * row as f32), printed(0.7, 0.0));
        panel(&mut k, Vec3::new(-0.72, 0.0, z), Vec3::new(0.72, y - 0.004, z + 0.29), NAVY, stuff::SHEET);
    }
    k
}

/// Along the front wall past the tills.
fn front_wall(ctx: &mut Context, s: &mut Scene, posters: &Posters) {
    let wall = EAST - 0.02;
    let mut mesh = MeshData::default();
    // the photo booth: a white cabin with a lit sign all round its top, a poster by its doorway and a dark blue curtain
    let (z0, z1) = (0.4, 2.3);
    let front = wall - 0.78;
    for (low, high) in [((front, 0.0, z0), (wall, 2.0, z0 + 0.06)), ((front, 0.0, z1 - 0.06), (wall, 2.0, z1)), ((front, 0.0, z0), (front + 0.06, 2.0, z0 + 0.85)), ((front, 1.96, z0), (wall, 2.02, z1)), ((wall - 0.05, 0.0, z0), (wall, 2.0, z1))] {
        fixed(ctx, s, &mut mesh, Vec3::from(low), Vec3::from(high), WHITE, stuff::BOARD);
    }
    posters.hang(&mut mesh, Poster::BoothBoard, Vec3::new(front - 0.004, 1.2, z0 + 0.42), Vec3::NEG_X, Vec2::new(0.7, 1.4), 0.12);
    let mut top = MeshData::default();
    posters.hang(&mut top, Poster::Booth, Vec3::new(front - 0.064, 2.27, 0.5 * (z0 + z1)), Vec3::NEG_X, Vec2::new(1.96, 0.5), 0.6);
    slab(&mut top, Vec3::new(front - 0.06, 2.02, z0 - 0.03), Vec3::new(wall, 2.52, z1 + 0.03), WHITE);
    mesh.append(&top);
    s.solid_box(ctx, Vec3::new(front - 0.06, 2.02, z0 - 0.03), Vec3::new(wall, 2.52, z1 + 0.03), stuff::SIGN);
    for k in 0..8 {
        let z = z0 + 0.92 + 0.075 * k as f32;
        mesh.append(&glengine::tube(Vec3::new(front + 0.05, 0.62, z), Vec3::new(front + 0.05, 1.95, z), 0.042, 0.036, 6, plain(0.01, 0.03, 0.09, 0.9)));
    }
    slab(&mut mesh, Vec3::new(wall - 0.09, 0.95, z0 + 1.0), Vec3::new(wall - 0.05, 1.7, z1 - 0.15), Material::new(Vec3::new(0.7, 0.72, 0.74), 0.5, 0.0, Surface::Lamp));
    slab(&mut mesh, Vec3::new(wall - 0.5, 0.0, z0 + 1.2), Vec3::new(wall - 0.15, 0.5, z0 + 1.55), BLACK);

    // two bins in white covers, for clothes and for bags, and a pair of the same in blue
    for (z, poster, cover) in [(3.1, Poster::Recycle, WHITE), (4.0, Poster::Plastics, WHITE), (4.85, Poster::Plastics, NAVY)] {
        let mut k = Kit::default();
        if cover.color.x > 0.5 {
            posters.hang(&mut k.mesh, poster, Vec3::new(0.0, 0.92, 0.352), Vec3::Z, Vec2::new(0.76, 1.5), 0.0);
        }
        slab(&mut k.mesh, Vec3::new(-0.36, 0.0, -0.3), Vec3::new(0.36, 0.14, 0.3), BLACK);
        panel(&mut k, Vec3::new(-0.4, 0.14, -0.35), Vec3::new(0.4, 1.72, 0.35), cover, Stuff { density: 45.0, ..stuff::BLADE });
        ctx.spawn_kit(0x71B5_0000 + (z * 10.0) as u64, &Arc::new(k), Vec3::new(wall - 0.42, 0.0, z), Quat::from_rotation_y(-FRAC_PI_2), &[[Vec3::new(-0.4, 0.0, -0.35), Vec3::new(0.4, 1.72, 0.35)]]);
    }
    // the coin machine: navy, its screen and slot at the top and coins all over its doors
    let mut k = Kit::default();
    posters.hang(&mut k.mesh, Poster::Coins, Vec3::new(0.0, 0.92, 0.392), Vec3::Z, Vec2::new(0.8, 1.8), 0.2);
    panel(&mut k, Vec3::new(-0.42, 0.0, -0.38), Vec3::new(0.42, 1.86, 0.39), NAVY, stuff::SHEET);
    ctx.spawn_kit(0x71B6, &Arc::new(k), Vec3::new(wall - 0.42, 0.0, 6.0), Quat::from_rotation_y(-FRAC_PI_2), &[[Vec3::new(-0.42, 0.0, -0.38), Vec3::new(0.42, 1.86, 0.39)]]);
    // green crates on a trolley, and extinguishers on the wall
    let mut k = Kit::default();
    panel(&mut k, Vec3::new(-0.32, 0.12, -0.22), Vec3::new(0.32, 0.16, 0.22), STEEL, stuff::SHEET);
    for (x, z) in [(-0.28, -0.18), (0.28, -0.18), (-0.28, 0.18), (0.28, 0.18)] {
        k.mesh.append(&glengine::tube(Vec3::new(x, 0.06, z - 0.02), Vec3::new(x, 0.06, z + 0.02), 0.06, 0.06, 10, BLACK));
    }
    for n in 0..5 {
        let y = 0.16 + 0.19 * n as f32;
        slab(&mut k.mesh, Vec3::new(-0.3, y, -0.2), Vec3::new(0.3, y + 0.165, 0.2), GREEN);
        panel(&mut k, Vec3::new(-0.31, y + 0.165, -0.21), Vec3::new(0.31, y + 0.188, 0.21), Material { color: GREEN.color * 0.6, ..GREEN }, Stuff { density: 70.0, ..stuff::BLADE });
    }
    ctx.spawn_kit(0x71B7, &Arc::new(k), Vec3::new(wall - 0.35, 0.0, 7.2), Quat::from_rotation_y(-FRAC_PI_2), &[[Vec3::new(-0.32, 0.0, -0.22), Vec3::new(0.32, 1.12, 0.22)]]);
    for z in [8.2, 8.45] {
        let foot = Vec3::new(wall - 0.12, 0.35, z);
        mesh.append(&glengine::tube(foot, foot + Vec3::Y * 0.45, 0.075, 0.075, 12, RED));
        mesh.append(&glengine::tube(foot + Vec3::Y * 0.45, foot + Vec3::Y * 0.54, 0.05, 0.02, 8, BLACK));
        s.solid_box(ctx, foot - Vec3::new(0.075, 0.0, 0.075), foot + Vec3::new(0.075, 0.54, 0.075), stuff::POST);
    }
    s.draw(Vec3::new(wall, 1.0, 3.0), &mesh);
    // the stand of phone chargers by the customer services desk: blue discs up a wavy blade
    let mut k = Kit::default();
    let edge = |y: f32| 0.16 * (y * 4.4).sin();
    for n in 0..14 {
        let y = 0.12 + 0.125 * n as f32;
        slab(&mut k.mesh, Vec3::new(edge(y) - 0.2, y, -0.04), Vec3::new(edge(y) + 0.2, y + 0.126, 0.04), plain(0.02, 0.03, 0.3, 0.35));
    }
    for (n, y) in [0.42, 0.72, 1.02, 1.32, 1.62].into_iter().enumerate() {
        for z in [-0.045f32, 0.045] {
            super::outside::disc(&mut k.mesh, Vec3::new(edge(y), y, z), 0.15, Vec3::Z * z.signum(), 18, [WHITE, plain(0.05, 0.3, 0.6, 0.4), plain(0.5, 0.05, 0.06, 0.4)][n % 3]);
        }
    }
    slab(&mut k.mesh, Vec3::new(-0.3, 0.0, -0.18), Vec3::new(0.3, 0.12, 0.18), plain(0.02, 0.03, 0.3, 0.35));
    made_of(&mut k, Vec3::new(-0.36, 0.0, -0.18), Vec3::new(0.36, 1.87, 0.18), stuff::PLASTIC);
    ctx.spawn_kit(0x71B8, &Arc::new(k), Vec3::new(32.5, 0.0, -29.0), Quat::from_rotation_y(-0.7), &[[Vec3::new(-0.3, 0.0, -0.18), Vec3::new(0.3, 1.87, 0.18)]]);
}

/// Tall cages on wheels with stock still in them, standing by columns where somebody's been filling shelves (photograph 7).
fn cages(ctx: &mut Context) {
    let mut rng = Rng::new(0xCA6E);
    let mut k = Kit::default();
    let bar = Material::new(Vec3::new(0.09, 0.095, 0.1), 0.5, 0.6, Surface::Plain);
    let half = Vec3::new(0.36, 0.85, 0.4);
    for x in [-half.x, half.x] {
        for n in 0..9 {
            let z = -half.z + 2.0 * half.z * n as f32 / 8.0;
            k.mesh.append(&glengine::tube(Vec3::new(x, 0.14, z), Vec3::new(x, 1.7, z), if n % 8 == 0 { 0.014 } else { 0.004 }, if n % 8 == 0 { 0.014 } else { 0.004 }, 5, bar));
        }
        for y in [0.16, 0.7, 1.2, 1.69] {
            k.mesh.append(&glengine::tube(Vec3::new(x, y, -half.z), Vec3::new(x, y, half.z), 0.01, 0.01, 5, bar));
        }
    }
    for n in 0..9 {
        let x = -half.x + 2.0 * half.x * n as f32 / 8.0;
        k.mesh.append(&glengine::tube(Vec3::new(x, 0.14, -half.z), Vec3::new(x, 1.7, -half.z), 0.004, 0.004, 4, bar));
    }
    for (x, z) in [(-0.3, -0.33), (0.3, -0.33), (-0.3, 0.33), (0.3, 0.33)] {
        k.mesh.append(&glengine::tube(Vec3::new(x - 0.02, 0.06, z), Vec3::new(x + 0.02, 0.06, z), 0.06, 0.06, 10, BLACK));
    }
    panel(&mut k, Vec3::new(-half.x, 0.12, -half.z), Vec3::new(half.x, 0.15, half.z), plain(0.02, 0.08, 0.3, 0.5), stuff::SHEET);
    let mut y = 0.15;
    while y < 1.25 {
        let high = rng.range(0.17, 0.3);
        for x in [-0.34, 0.01] {
            if rng.f32() < 0.85 {
                let brown = Material::new(Vec3::new(0.36, 0.22, 0.11) * rng.range(0.8, 1.15), 0.9, 0.0, Surface::Plain);
                let (low, high) = (Vec3::new(x, y, -0.36), Vec3::new(x + 0.33, y + high - 0.01, rng.range(0.24, 0.37)));
                slab(&mut k.mesh, Vec3::new(low.x, 0.5 * (low.y + high.y) - 0.02, high.z), Vec3::new(high.x, 0.5 * (low.y + high.y) + 0.02, high.z + 0.001), plain(0.5, 0.42, 0.3, 0.5));
                panel(&mut k, low, high, brown, Stuff { density: 220.0, ..stuff::CLOTH });
            }
        }
        y += high;
    }
    let k = Arc::new(k);
    // and a rank of them waiting in the store room, pushed in as they came
    let waiting = (0..12).map(|k| (-2.6 + 0.84 * (k % 6) as f32 + 0.03 * (k * 5 % 4) as f32, 23.1 + 1.02 * (k / 6) as f32 + 0.02 * (k * 7 % 5) as f32, 0.05 * ((k * 3 % 7) as f32 - 3.0)));
    for (x, z, turn) in [(23.7, long_run_z(6), 0.2), (23.6, long_run_z(12) + 0.4, -0.15), (-7.1, long_run_z(9), 0.0), (21.9, 36.4, 0.3), (-7.0, long_run_z(3), 1.6), (3.0, 19.4, 0.05), (3.95, 19.35, -0.08), (4.9, 19.4, 0.0), (-3.6, 19.5, 1.5)].into_iter().chain(waiting) {
        ctx.spawn_kit(0x71B9, &k, Vec3::new(x, 0.0, z), Quat::from_rotation_y(turn), &[[Vec3::new(-half.x, 0.0, -half.z), Vec3::new(half.x, 1.7, half.z)]]);
    }
}

/// Red cardboard bins with things on offer thrown in, at the ends of a few aisles (photographs 6 and 11).
fn bins(ctx: &mut Context, posters: &Posters) {
    let mut rng = Rng::new(0xD0B1);
    for (n, (x, z)) in [(23.0, long_run_z(4) + 1.72), (23.0, long_run_z(8) + 1.72), (23.0, long_run_z(10) + 1.72), (22.2, wing_run_z(4) + 1.72)].into_iter().enumerate() {
        let mut k = Kit::default();
        posters.hang(&mut k.mesh, Poster::BinFront, Vec3::new(0.0, 0.42, 0.302), Vec3::Z, Vec2::new(0.58, 0.8), 0.0);
        for (turn, at) in [(FRAC_PI_2, Vec3::new(0.302, 0.42, 0.0)), (-FRAC_PI_2, Vec3::new(-0.302, 0.42, 0.0))] {
            posters.hang(&mut k.mesh, Poster::BinFront, at, Quat::from_rotation_y(turn) * Vec3::Z, Vec2::new(0.58, 0.8), 0.0);
        }
        for (low, high) in [((-0.3, 0.0, -0.3), (0.3, 0.84, -0.285)), ((-0.3, 0.0, 0.285), (0.3, 0.84, 0.3)), ((-0.3, 0.0, -0.3), (-0.285, 0.84, 0.3)), ((0.285, 0.0, -0.3), (0.3, 0.84, 0.3)), ((-0.3, 0.6, -0.3), (0.3, 0.62, 0.3))] {
            slab(&mut k.mesh, Vec3::from(low), Vec3::from(high), RED);
        }
        for _ in 0..26 {
            let at = Vec3::new(rng.range(-0.2, 0.2), rng.range(0.64, 0.82), rng.range(-0.2, 0.2));
            let turn = Quat::from_rotation_y(rng.range(0.0, TAU)) * Quat::from_rotation_x(rng.range(-0.7, 0.7));
            let shade = [0x2A_66_B5, 0xE8_A0_1E, 0x3C_A8_4C, 0xB8_30_6E, 0xF2_C2_30, 0x5B_2A_6E][(n + (rng.f32() * 2.9) as usize) % 6];
            let mut pack = MeshData::cuboid(Vec3::new(0.085, 0.06, 0.02), Material::new(super::goods::ink(shade), 0.35, 0.0, Surface::Plain));
            for v in &mut pack.vertices {
                v.position = (turn * Vec3::from(v.position) + at).to_array();
                v.normal = (turn * Vec3::from(v.normal)).to_array();
            }
            k.mesh.append(&pack);
        }
        made_of(&mut k, Vec3::new(-0.3, 0.0, -0.3), Vec3::new(0.3, 0.86, 0.3), Stuff { density: 60.0, ..stuff::BLADE });
        ctx.spawn_kit(0x71BA_0000 + n as u64, &Arc::new(k), Vec3::new(x, 0.0, z), Quat::from_rotation_y(FRAC_PI_2), &[[Vec3::new(-0.3, 0.0, -0.3), Vec3::new(0.3, 0.86, 0.3)]]);
    }
}

/// Upright fridges with a lit white head, at the ends of a few aisles (photograph 16).
fn fridges(ctx: &mut Context, posters: &Posters) {
    let mut k = Kit::default();
    posters.hang(&mut k.mesh, Poster::Drinks, Vec3::new(0.0, 0.98, 0.342), Vec3::Z, Vec2::new(1.0, 1.4), 0.42);
    slab(&mut k.mesh, Vec3::new(-0.55, 1.78, 0.3), Vec3::new(0.55, 2.02, 0.342), Material::new(Vec3::new(0.3, 0.32, 0.31), 0.5, 0.0, Surface::Lamp));
    for x in [-0.55, -0.02, 0.51] {
        slab(&mut k.mesh, Vec3::new(x, 0.22, 0.34), Vec3::new(x + 0.04, 1.76, 0.36), BLACK);
    }
    for x in [-0.09, 0.055] {
        slab(&mut k.mesh, Vec3::new(x, 0.8, 0.36), Vec3::new(x + 0.03, 1.3, 0.39), STEEL);
    }
    panel(&mut k, Vec3::new(-0.56, 0.0, -0.34), Vec3::new(0.56, 2.04, 0.34), BLACK, stuff::SHEET);
    let k = Arc::new(k);
    for (at, turn) in [(Vec3::new(26.6, 0.0, -31.8), FRAC_PI_2), (Vec3::new(26.6, 0.0, -30.6), FRAC_PI_2), (Vec3::new(24.2, 0.0, 19.4), FRAC_PI_2)] {
        ctx.spawn_kit(0x71BB, &k, at, Quat::from_rotation_y(turn), &[[Vec3::new(-0.56, 0.0, -0.34), Vec3::new(0.56, 2.04, 0.36)]]);
    }
}

/// Dark blue spots stuck on the floor a few steps into each aisle (photographs 9 to 15).
pub fn spots(s: &mut Scene, signs: &Signs, aisles: &[(f32, [f32; 2])]) {
    let mut mesh = MeshData::default();
    for &(z, ends) in aisles {
        for x in [ends[0] + 2.2, ends[1] - 2.2] {
            let half = Vec2::new(0.13, 0.2);
            let corners = [Vec3::new(x + half.x, 0.007, z + half.y), Vec3::new(x + half.x, 0.007, z - half.y), Vec3::new(x - half.x, 0.007, z - half.y), Vec3::new(x - half.x, 0.007, z + half.y)];
            mesh.add_print(corners, signs.print(Sign::Spot), Vec2::new(0.0, 1.0), Vec2::new(1.0, 0.0), printed(0.3, 0.0));
        }
    }
    s.draw(Vec3::ZERO, &mesh);
}
