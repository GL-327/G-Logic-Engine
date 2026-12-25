//! Behind the shop: staff doors in the back wall between the milk and the meat, and the store room they lead to. The survey's photograph of
//! the lift has a pair of doors like them; nothing public shows what's behind, so the room is a guess.

use super::inside::{fixed, made_of, panel};
use super::outside::letters::{self, Line};
use super::outside::scene::Scene;
use super::plan::*;
use super::shelving::{sheet, slab};
use super::stuff;
use glengine::glam::{Quat, Vec3};
use glengine::physics::Rng;
use glengine::render::{Material, MeshData, Room, Surface};
use glengine::{Context, Kit};
use std::f32::consts::FRAC_PI_2;
use std::sync::Arc;

const fn plain(r: f32, g: f32, b: f32, rough: f32) -> Material {
    Material::new(Vec3::new(r, g, b), rough, 0.0, Surface::Plain)
}
const BLOCK: Material = plain(0.6, 0.59, 0.54, 0.85);
const FLOOR: Material = plain(0.3, 0.31, 0.32, 0.45);
const LEAF: Material = plain(0.74, 0.69, 0.54, 0.5);
const BUMPER: Material = plain(0.018, 0.018, 0.02, 0.7);
const LAMP: Material = Material::new(Vec3::new(1.0, 0.97, 0.9), 0.5, 0.0, Surface::Lamp);

pub fn build(ctx: &mut Context, s: &mut Scene) {
    let (low, high) = STORE;
    let top = YARD_ROOF - 0.3;
    let mut m = MeshData::default();
    sheet(&mut m, [Vec3::new(low.x, 0.004, high.y), Vec3::new(high.x, 0.004, high.y), Vec3::new(high.x, 0.004, low.y), Vec3::new(low.x, 0.004, low.y)], FLOOR);
    for [x0, x1] in super::outside::walls::lengths(low.x, high.x, 5.0) {
        fixed(ctx, s, &mut m, Vec3::new(x0, 0.0, high.y), Vec3::new(x1, top, high.y + 0.14), BLOCK, stuff::BLOCKWORK);
    }
    for [z0, z1] in super::outside::walls::lengths(low.y, high.y, 5.3) {
        fixed(ctx, s, &mut m, Vec3::new(low.x - 0.14, 0.0, z0), Vec3::new(low.x, top, z1), BLOCK, stuff::BLOCKWORK);
    }
    let rows = [low.y + 2.0, 0.5 * (low.y + high.y), high.y - 2.0];
    for z in rows {
        for k in 0..6 {
            let at = Vec3::new(low.x + 2.4 + 4.1 * k as f32, top - 0.09, z);
            let half = Vec3::new(0.75, 0.03, 0.07);
            fixed(ctx, s, &mut m, at - half, at + half, LAMP, stuff::LAMP);
        }
    }
    ctx.rooms.push(Room { low: Vec3::new(low.x, 0.0, low.y), high: Vec3::new(high.x, top, high.y), color: Vec3::new(1.0, 0.98, 0.94), light: 0.62, lamps: [rows[0], rows[1] - rows[0]], hung: top - 0.13 });

    // the doors' two leaves stand open into the store, with a frame round the opening and what it says over it
    let half = 0.5 * STAFF_WIDTH;
    for (from, to) in [((-half - 0.08, 0.0), (-half, 2.18)), ((half, 0.0), (half + 0.08, 2.18)), ((-half - 0.08, 2.1), (half + 0.08, 2.18))] {
        slab(&mut m, STAFF_DOORS + Vec3::new(from.0, from.1, -0.03), STAFF_DOORS + Vec3::new(to.0, to.1, 0.0), LEAF);
    }
    const SAYS: &str = "STAFF ONLY";
    let line = |at: Vec3| Line { depth: 0.01, weight: 0.17, ..Line::facing(at, Vec3::NEG_X, 0.13) };
    letters::letters(&mut m, SAYS, line(STAFF_DOORS + Vec3::new(0.5 * letters::width(SAYS, 0.13), 2.27, -0.01)), BUMPER);
    s.draw(STAFF_DOORS, &m);
    let mut leaf = Kit::default();
    for y in [0.12, 0.92] {
        for z in [-0.028, 0.022] {
            slab(&mut leaf.mesh, Vec3::new(0.02, y, z), Vec3::new(half - 0.03, y + 0.3, z + 0.006), BUMPER);
        }
    }
    for z in [-0.026, 0.022] {
        slab(&mut leaf.mesh, Vec3::new(0.28, 1.4, z), Vec3::new(half - 0.26, 1.85, z + 0.004), plain(0.05, 0.07, 0.08, 0.15));
    }
    panel(&mut leaf, Vec3::new(0.0, 0.02, -0.022), Vec3::new(half - 0.01, 2.08, 0.022), LEAF, stuff::CHIPBOARD);
    let leaf = Arc::new(leaf);
    for side in [-1.0f32, 1.0] {
        let hinge = STAFF_DOORS + Vec3::new(side * (half + 0.03), 0.0, WALL + 0.04);
        ctx.spawn_kit(0x71C0, &leaf, hinge, Quat::from_rotation_y(-FRAC_PI_2 + side * 0.12), &[[Vec3::new(0.0, 0.02, -0.022), Vec3::new(half - 0.01, 2.08, 0.022)]]);
    }
    // a bench by the doors with a kettle's worth of clutter on it, and coats on hooks over that
    let mut bench = Kit::default();
    for x in [-0.86, 0.8] {
        panel(&mut bench, Vec3::new(x, 0.0, -0.26), Vec3::new(x + 0.06, 0.82, 0.26), BLOCK, stuff::CHIPBOARD);
    }
    panel(&mut bench, Vec3::new(-0.9, 0.82, -0.3), Vec3::new(0.9, 0.86, 0.3), LEAF, stuff::CHIPBOARD);
    for (x, wide, high, shade) in [(-0.6, 0.12, 0.24, 0.05), (-0.2, 0.3, 0.05, 0.6), (0.35, 0.22, 0.3, 0.18)] {
        slab(&mut bench.mesh, Vec3::new(x, 0.86, -0.12), Vec3::new(x + wide, 0.86 + high, 0.1), plain(shade, shade, shade * 1.1, 0.5));
        made_of(&mut bench, Vec3::new(x, 0.86, -0.12), Vec3::new(x + wide, 0.86 + high, 0.1), stuff::PLASTIC);
    }
    ctx.spawn_kit(0x71C1, &Arc::new(bench), Vec3::new(-13.6, 0.0, low.y + 0.36), Quat::IDENTITY, &[[Vec3::new(-0.9, 0.0, -0.3), Vec3::new(0.9, 0.86, 0.3)]]);
    pallets(ctx);
}

/// Half of a pallet across and along, and how high its boards are.
const PALLET_HALF: Vec3 = Vec3::new(0.6, 0.07, 0.5);
const TIMBER: Material = Material::new(Vec3::new(0.42, 0.3, 0.17), 0.8, 0.0, Surface::Wood);

/// A bare pallet with its underside at `y`: three bearers and the boards across them.
fn bare(k: &mut Kit, y: f32) {
    for z in [-0.45, 0.0, 0.45] {
        slab(&mut k.mesh, Vec3::new(-PALLET_HALF.x, y, z - 0.05), Vec3::new(PALLET_HALF.x, y + 0.1, z + 0.05), TIMBER);
    }
    for n in 0..6 {
        let x = -PALLET_HALF.x + 0.22 * n as f32;
        slab(&mut k.mesh, Vec3::new(x, y + 0.1, -PALLET_HALF.z), Vec3::new(x + 0.1, y + 2.0 * PALLET_HALF.y, PALLET_HALF.z), TIMBER);
    }
    made_of(k, Vec3::new(-PALLET_HALF.x, y, -PALLET_HALF.z), Vec3::new(PALLET_HALF.x, y + 2.0 * PALLET_HALF.y, PALLET_HALF.z), stuff::TIMBER);
}

/// What's come in on the lorry and hasn't been split yet, stacked as it does on pallets, two piled shorter than the rest, and the empties
/// by the wall waiting to go back.
fn pallets(ctx: &mut Context) {
    const TALL: f32 = 0.28;
    let mut rng = Rng::new(0x9A11);
    for (n, layers) in [5, 5, 3].into_iter().enumerate() {
        let mut k = Kit::default();
        bare(&mut k, 0.0);
        for layer in 0..layers {
            let y = 2.0 * PALLET_HALF.y + TALL * layer as f32;
            for (i, j) in (0..3).flat_map(|i| [(i, 0), (i, 1)]) {
                // the top one's been started on
                if layer + 1 == layers && rng.f32() < 0.3 {
                    continue;
                }
                let low = Vec3::new(-0.585 + 0.393 * i as f32, y, -0.485 + 0.488 * j as f32);
                let high = low + Vec3::new(0.385, TALL - 0.004, 0.48);
                let brown = plain(0.36, 0.22, 0.11, 0.9);
                let shade = rng.range(0.82, 1.15);
                // tape down the middle, and a white label on the end that shows, which go with the box
                let out = if j == 0 { low.z - 0.001 } else { high.z };
                let middle = 0.5 * (low.x + high.x);
                slab(&mut k.mesh, Vec3::new(middle - 0.025, y, out), Vec3::new(middle + 0.025, high.y, out + 0.001), plain(0.5, 0.42, 0.3, 0.5));
                slab(&mut k.mesh, Vec3::new(middle + 0.05, y + 0.05, out - 0.0005), Vec3::new(middle + 0.15, y + 0.13, out + 0.0015), plain(0.78, 0.78, 0.75, 0.6));
                panel(&mut k, low, high, Material { color: brown.color * shade, ..brown }, stuff::Stuff { density: 220.0, ..stuff::CLOTH });
            }
        }
        let top = 2.0 * PALLET_HALF.y + TALL * layers as f32;
        let k = Arc::new(k);
        let spots: &[(f32, f32, f32)] = [&[(-14.4, 23.3, 0.0), (-13.0, 24.6, 0.03), (-5.2, 23.6, FRAC_PI_2)][..], &[(-13.0, 23.35, -0.04), (-5.25, 25.0, FRAC_PI_2 + 0.05)], &[(-14.45, 24.55, 0.05)]][n];
        for &(x, z, turn) in spots {
            let (low, high) = (Vec3::new(-PALLET_HALF.x, 0.0, -PALLET_HALF.z), Vec3::new(PALLET_HALF.x, top, PALLET_HALF.z));
            ctx.spawn_kit(0x71C2 + n as u64, &k, Vec3::new(x, 0.0, z), Quat::from_rotation_y(turn), &[[low, high]]);
        }
    }
    let mut empties = Kit::default();
    (0..8).for_each(|n| bare(&mut empties, 0.145 * n as f32));
    let (low, high) = (Vec3::new(-PALLET_HALF.x, 0.0, -PALLET_HALF.z), Vec3::new(PALLET_HALF.x, 1.16, PALLET_HALF.z));
    ctx.spawn_kit(0x71C5, &Arc::new(empties), Vec3::new(-6.4, 0.0, STORE.0.y + 0.62), Quat::from_rotation_y(0.04), &[[low, high]]);
}
