//! The bays goods stand in, and what's put where in them.

use super::goods::{ink, Catalogue};
use super::outside::town::{self, oldswinford::esso};
use super::plan::*;
use super::signs::{Sign, Signs};
use glengine::glam::{Quat, Vec2, Vec3};
use glengine::physics::{Body, Rng, Shape};
use glengine::render::{Material, MeshData, Print, Surface};
use glengine::{Bay, Context, Destructible, Slot};
use std::collections::HashMap;
use std::sync::Arc;

const STEEL: Material = Material::new(Vec3::new(0.78, 0.76, 0.7), 0.45, 0.0, Surface::Plain);
const CHARCOAL: Material = Material::new(Vec3::new(0.035, 0.037, 0.042), 0.5, 0.0, Surface::Plain);
const LIT: Material = Material::new(Vec3::new(0.86, 0.93, 1.0), 0.5, 0.0, Surface::Lamp);
/// Ways each kind of bay is stocked, so neighbours differ.
const VARIETY: u64 = 4;
/// Boards are drawn and bumped into as thick as their folded front edge, m.
const BOARD: f32 = 0.03;
const TICKET: f32 = 0.042;
/// The shelf over the top one, where the stock's kept, and how high it may be piled.
const STOCK_AT: f32 = SHELF_TOP + 0.02;
const PILED: f32 = 0.42;
const YELLOW: Material = Material::new(Vec3::new(0.78, 0.47, 0.012), 0.45, 0.0, Surface::Plain);
const NAVY: Material = Material::new(Vec3::new(0.01, 0.018, 0.07), 0.45, 0.0, Surface::Plain);

/// Rows of shelf-edge tickets, each a bay long: white ones, and yellow for a price only members get.
pub fn tickets() -> Print {
    let mut print = Print::plain(ink(0xE8_E8_E4));
    let mut rng = Rng::new(77);
    for row in 0..8 {
        let top = row as f32 / 8.0;
        let mut x = 0.02;
        while x < 0.93 {
            let (low, high) = (Vec2::new(x, top + 0.012), Vec2::new(x + 0.058, top + 0.113));
            let member = rng.f32() < 0.3;
            print.rect(low, high, ink(if member { 0xFF_D8_1E } else { 0xFC_FC_FC }));
            let pounds = format!("£{}.{}", 1 + (rng.f32() * rng.f32() * 9.0) as u32, ["00", "25", "50", "75", "49", "95"][(rng.f32() * 6.0) as usize % 6]);
            print.title(low.x + 0.003, high.x - 0.003, high.y - 0.02, 0.058, 0.2, ink(if member { 0x00_53_9F } else { 0x16_16_18 }), &pounds);
            for k in 0..2 {
                print.rect(low + Vec2::new(0.004, 0.01 + 0.012 * k as f32), Vec2::new(high.x - 0.004 - 0.012 * k as f32, low.y + 0.016 + 0.012 * k as f32), ink(0x8A_8A_90));
            }
            x += rng.range(0.085, 0.15);
        }
    }
    print
}

pub fn slab(mesh: &mut MeshData, low: Vec3, high: Vec3, material: Material) {
    let mut part = MeshData::cuboid((high - low) * 0.5, material);
    part.vertices.iter_mut().for_each(|v| {
        let at = Vec3::from(v.position) + (low + high) * 0.5;
        (v.position, v.rest) = (at.to_array(), at.to_array());
    });
    mesh.append(&part);
}

/// One face, for what's only ever seen from one side.
pub fn sheet(mesh: &mut MeshData, corners: [Vec3; 4], material: Material) {
    let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or(Vec3::Y);
    mesh.add_polygon(&corners, normal, material);
}

struct Shelf {
    /// The top of its board, how far out its front edge comes and how much room there is over it.
    y: f32,
    front: f32,
    room: f32,
}

/// Fills one shelf from left to right with blocks of the same thing, as shops do.
fn fill(ctx: &Context, slots: &mut Vec<Slot>, shelf: &Shelf, blocks: &[usize], rng: &mut Rng, half_width: f32) {
    let mut x = -half_width + 0.012;
    let share = 2.0 * half_width / blocks.len() as f32;
    for (k, &which) in blocks.iter().enumerate() {
        let Some(goods) = ctx.goods(which) else { continue };
        let (half, foot) = (goods.half, goods.foot);
        let until = -half_width + share * (k + 1) as f32;
        let high = ((shelf.room - 0.03) / (2.0 * half.y)).floor().clamp(1.0, if half.y < 0.035 { 5.0 } else if half.y < 0.06 { 2.0 } else { 1.0 }) as usize;
        let deep = (((shelf.front - 0.02) / (2.0 * half.z + 0.004)) as usize).clamp(1, if half.z < 0.02 { 6 } else if half.z < 0.045 { 3 } else { 2 });
        // one in sixteen has all but sold out: a couple left at the back
        let bare = rng.f32() < 0.06;
        while x + 2.0 * half.x <= until.max(x + 2.0 * half.x).min(half_width - 0.004) && x < until {
            // one place in twenty has been shopped down to the one behind
            let shopped = if bare { deep } else { (rng.f32() < 0.06) as usize };
            for row in shopped..deep {
                let z = shelf.front - 0.012 - half.z - row as f32 * (2.0 * half.z + 0.004);
                for up in 0..high {
                    let at = Vec3::new(x + half.x + rng.range(-0.0015, 0.0015), shelf.y + foot + up as f32 * 2.0 * half.y, z + rng.range(-0.004, 0.0));
                    slots.push(Slot { goods: which, at, turn: rng.range(-0.02, 0.02), front: row == shopped });
                }
            }
            if bare && rng.f32() < 0.3 {
                let z = shelf.front - 0.02 - half.z - (deep - 1) as f32 * (2.0 * half.z + 0.004);
                slots.push(Slot { goods: which, at: Vec3::new(x + half.x, shelf.y + foot, z), turn: rng.range(-0.3, 0.3), front: true });
            }
            x += 2.0 * half.x + 0.005;
        }
        x = x.max(until);
    }
}

/// Stock along the top of a bay, as it's been left up there: boxes of every size, some on others, some gone, and between them what's on
/// the shelves below, piled two or three high.
fn stock(ctx: &Context, catalogue: &Catalogue, department: Department, slots: &mut Vec<Slot>, depth: f32, rng: &mut Rng) {
    // loose fruit would roll off
    let own: Vec<&[usize]> = catalogue.of(department).filter(|line| department != Department::Produce && ctx.goods(line[0]).is_some_and(|g| g.half.y < 0.19)).collect();
    let cases: Vec<usize> = catalogue.of(Department::Stock).flatten().copied().collect();
    let half = 0.5 * BAY;
    let mut x = -half + 0.01;
    while x < half - 0.3 {
        if !own.is_empty() && rng.f32() < 0.55 {
            let line = own[(rng.next_u64() % own.len() as u64) as usize];
            let which = line[(rng.next_u64() % line.len() as u64) as usize];
            let Some(goods) = ctx.goods(which) else { break };
            let wide = 2.0 * goods.half.x + 0.004;
            let fits = ((half - x) / wide) as usize;
            if fits == 0 {
                break;
            }
            let count = ((rng.range(0.3, 0.55) / wide) as usize).clamp(1, fits);
            let layers = ((PILED - 0.04) / (2.0 * goods.half.y)).floor().clamp(1.0, 3.0) as usize;
            for k in 0..count {
                let gone = (layers > 1 && rng.f32() < 0.3) as usize;
                for up in 0..layers - gone {
                    let at = Vec3::new(x + wide * (k as f32 + 0.5), STOCK_AT + goods.foot + up as f32 * 2.0 * goods.half.y, depth - 0.02 - goods.half.z);
                    slots.push(Slot { goods: which, at, turn: rng.range(-0.02, 0.02), front: true });
                }
            }
            x += wide * count as f32 + rng.range(0.01, 0.05);
            continue;
        }
        let which = cases[(rng.next_u64() % cases.len() as u64) as usize];
        let Some(goods) = ctx.goods(which) else { break };
        // one way on or the other
        let (turned, size) = if rng.f32() < 0.4 { (true, Vec2::new(goods.half.z, goods.half.x)) } else { (false, Vec2::new(goods.half.x, goods.half.z)) };
        if x + 2.0 * size.x > half {
            break;
        }
        if rng.f32() < 0.84 {
            let at = Vec3::new(x + size.x, STOCK_AT + goods.foot, (depth - 0.02 - size.y).max(size.y + 0.03));
            let turn = if turned { std::f32::consts::FRAC_PI_2 } else { 0.0 } + rng.range(-0.05, 0.05);
            slots.push(Slot { goods: which, at, turn, front: true });
            if goods.half.y < 0.1 && rng.f32() < 0.7 {
                slots.push(Slot { goods: which, at: at + Vec3::Y * 2.0 * goods.half.y, turn: turn + rng.range(-0.08, 0.08), front: true });
            }
        }
        x += 2.0 * size.x + rng.range(0.01, 0.05);
    }
}

/// Chooses what goes on each shelf of a bay, heavy things low down, and works out how high the shelves then have to be.
#[allow(clippy::too_many_arguments)]
fn arrange(ctx: &Context, catalogue: &Catalogue, department: Department, tops: f32, front: impl Fn(usize) -> f32, first: f32, rng: &mut Rng, half_width: f32) -> (Vec<Shelf>, Vec<Slot>) {
    let mut lines: Vec<&[usize]> = catalogue.of(department).collect();
    let tall = |line: &[usize]| ctx.goods(line[0]).map_or(0.2, |g| 2.0 * g.half.y);
    let heavy = |line: &[usize]| ctx.goods(line[0]).map_or(0.0, |g| g.mass);
    lines.sort_by(|a, b| heavy(b).total_cmp(&heavy(a)));
    let (mut shelves, mut slots) = (Vec::new(), Vec::new());
    let mut y = first;
    let mut next = rng.f32() * 1.99;
    while y < tops - 0.12 && !lines.is_empty() {
        // up to three lines to a shelf, whichever of the next few are about as tall as the first
        let line = lines[next as usize % lines.len()];
        let mut beside = vec![line];
        beside.extend((1..5).map(|k| lines[(next as usize + k) % lines.len()]).filter(|other| (tall(line) - tall(other)).abs() < 0.05 && other[0] != line[0]).take(2));
        let height = beside.iter().map(|other| tall(other)).fold(0.0, f32::max);
        let stacked = if height < 0.07 { height * 4.0 } else if height < 0.12 { height * 2.0 } else { height };
        let room = stacked + 0.055;
        if y + room > tops + 0.18 {
            // too tall for what's left at the top: try the next line up
            next += 1.0;
            if next > 40.0 {
                break;
            }
            continue;
        }
        let turn = (rng.f32() * 4.0) as usize;
        let width = ctx.goods(line[0]).map_or(0.1, |g| 2.0 * g.half.x);
        let count = ((2.0 * half_width / width) as usize / 2).clamp(2, 5);
        let blocks: Vec<usize> = (0..count).map(|k| beside[k % beside.len()][(turn + k / beside.len()) % beside[k % beside.len()].len()]).collect();
        let shelf = Shelf { y, front: front(shelves.len()), room };
        fill(ctx, &mut slots, &shelf, &blocks, rng, half_width);
        y += room + BOARD;
        shelves.push(shelf);
        next += 1.0 + rng.f32() * 0.8;
    }
    (shelves, slots)
}

/// The chest under a freezer's cabinet: how high its glass front and the lip over that go, and where the cabinet starts and how far
/// it comes out (the survey's photographs 12 and 13, sizes by eye against the shelving beside them).
const CHEST: [f32; 3] = [0.4, 0.8, 0.86];
const CABINET: [f32; 2] = [1.0, 0.5];
/// How much further back the top of the chest's glass is than its foot.
const SLOPES: f32 = 0.14;

/// A white freezer: a chest with a glass front and nothing over it but its lip, and over the back of that a cabinet with two glass
/// doors, whose glass is hung on afterwards with the chest's.
fn freezer(ctx: &Context, catalogue: &Catalogue, department: Department, depth: f32, rng: &mut Rng, meshes: [&mut MeshData; 2], solid: &mut impl FnMut(Vec3, Vec3)) -> (Vec<Shelf>, Vec<Slot>, Material) {
    const WHITE: Material = Material::new(Vec3::new(0.8, 0.81, 0.81), 0.35, 0.0, Surface::Plain);
    const SEAL: Material = Material::new(Vec3::new(0.05, 0.052, 0.056), 0.6, 0.0, Surface::Plain);
    let half = 0.5 * BAY;
    let ([glass, lip, top], [from, out]) = (CHEST, CABINET);
    let (tops, roof) = (1.9, SHELF_TOP);
    let (mut shelves, mut slots) = arrange(ctx, catalogue, department, glass + 0.2, |_| depth - 0.1, glass - 0.12, rng, half - 0.03);
    // one layer in the chest, and as many as go in the cabinet
    shelves.truncate(1);
    let room = shelves.first().map_or(0.0, |shelf| shelf.y + shelf.room);
    slots.retain(|slot| slot.at.y < room);
    let above = arrange(ctx, catalogue, department, tops, |_| out - 0.06, from + 0.035, rng, half - 0.03);
    shelves.extend(above.0);
    slots.extend(above.1);
    for (k, mesh) in meshes.into_iter().enumerate() {
        // back, chest, its lip and the shelf the cabinet stands on
        sheet(mesh, [Vec3::new(-half, 0.0, 0.03), Vec3::new(half, 0.0, 0.03), Vec3::new(half, roof, 0.03), Vec3::new(-half, roof, 0.03)], WHITE);
        slab(mesh, Vec3::new(-half, 0.0, 0.03), Vec3::new(half, 0.08, depth - 0.06), SEAL);
        slab(mesh, Vec3::new(-half, 0.08, 0.03), Vec3::new(half, glass - 0.15, depth), WHITE);
        slab(mesh, Vec3::new(-half, glass - 0.15, depth - 0.025), Vec3::new(half, glass, depth), WHITE);
        slab(mesh, Vec3::new(-half, lip, depth - SLOPES - 0.07), Vec3::new(half, top, depth - SLOPES + 0.01), WHITE);
        slab(mesh, Vec3::new(-half, from - 0.05, 0.03), Vec3::new(half, from, out), WHITE);
        slab(mesh, Vec3::new(-half, tops + 0.03, 0.03), Vec3::new(half, roof, out + 0.02), WHITE);
        sheet(mesh, [Vec3::new(-half, tops + 0.028, out - 0.1), Vec3::new(half, tops + 0.028, out - 0.1), Vec3::new(half, tops + 0.028, out - 0.06), Vec3::new(-half, tops + 0.028, out - 0.06)], LIT);
        sheet(mesh, [Vec3::new(-half, from - 0.052, out - 0.09), Vec3::new(half, from - 0.052, out - 0.09), Vec3::new(half, from - 0.052, out - 0.05), Vec3::new(-half, from - 0.052, out - 0.05)], LIT);
        // door frames, dark where they seal, with a long handle each
        for (x0, x1) in [(-half + 0.005, -0.004), (0.004, half - 0.005)] {
            for (low, high) in [((x0, from), (x0 + 0.035, tops + 0.03)), ((x1 - 0.035, from), (x1, tops + 0.03)), ((x0, from), (x1, from + 0.035)), ((x0, tops - 0.005), (x1, tops + 0.03))] {
                slab(mesh, Vec3::new(low.0, low.1, out - 0.03), Vec3::new(high.0, high.1, out + 0.008), SEAL);
            }
            if k == 0 {
                let x = if x0 < 0.0 { x1 - 0.028 } else { x0 + 0.012 };
                slab(mesh, Vec3::new(x, from + 0.2, out + 0.008), Vec3::new(x + 0.016, tops - 0.2, out + 0.035), Material::STEEL);
            }
        }
    }
    for side in [-half, half - 0.02] {
        solid(Vec3::new(side, glass - 0.15, 0.03), Vec3::new(side + 0.02, lip, depth - SLOPES - 0.03));
        solid(Vec3::new(side, from, 0.03), Vec3::new(side + 0.02, tops + 0.03, out - 0.03));
    }
    solid(Vec3::new(-half, lip, depth - SLOPES - 0.07), Vec3::new(half, top, depth - SLOPES + 0.01));
    solid(Vec3::new(-half, from - 0.05, 0.03), Vec3::new(half, from, out));
    solid(Vec3::new(-half, tops + 0.03, 0.03), Vec3::new(half, roof, out + 0.02));
    (shelves, slots, WHITE)
}

/// A bay and what's on it, the way `fitting` is made.
#[allow(clippy::too_many_arguments)]
fn bay(ctx: &Context, catalogue: &Catalogue, signs: &Signs, fitting: Fitting, department: Department, depth: f32, variety: u64, tickets: u32) -> Bay {
    let key = 0x5E1F_0000_0000 + (((fitting as u64) << 20) | ((department as u64) << 12) | ((depth * 100.0) as u64) << 4 | variety);
    let mut rng = Rng::new(key ^ 0x9E37);
    let half = 0.5 * BAY;
    let (mut near, mut far) = (MeshData::default(), MeshData::default());
    let mut boards: Vec<(Vec3, Vec3)> = Vec::new();
    let mut solid = |low: Vec3, high: Vec3| boards.push(((low + high) * 0.5, (high - low) * 0.5));
    let (shelves, slots, body) = match fitting {
        Fitting::Shelves => {
            // the bottom one comes out furthest
            let (shelves, mut slots) = arrange(ctx, catalogue, department, SHELF_TOP - 0.2, |k| if k == 0 { depth - 0.01 } else { depth - 0.09 }, 0.15, &mut rng, half - 0.015);
            for mesh in [&mut near, &mut far] {
                sheet(mesh, [Vec3::new(-half, 0.0, 0.02), Vec3::new(half, 0.0, 0.02), Vec3::new(half, SHELF_TOP, 0.02), Vec3::new(-half, SHELF_TOP, 0.02)], STEEL);
                slab(mesh, Vec3::new(-half, 0.0, 0.02), Vec3::new(half, 0.15 - BOARD, depth - 0.02), Material { color: STEEL.color * 0.6, ..STEEL });
                slab(mesh, Vec3::new(-half, SHELF_TOP - 0.01, 0.0), Vec3::new(half, STOCK_AT, depth - 0.1), STEEL);
            }
            stock(ctx, catalogue, department, &mut slots, depth - 0.08, &mut rng);
            solid(Vec3::new(-half, SHELF_TOP - 0.01, 0.0), Vec3::new(half, STOCK_AT, depth - 0.1));
            for side in [-half, half - 0.016] {
                slab(&mut near, Vec3::new(side, 0.1, 0.02), Vec3::new(side + 0.016, SHELF_TOP, 0.055), Material { color: STEEL.color * 0.55, ..STEEL });
            }
            (shelves, slots, STEEL)
        }
        Fitting::Promotion => {
            // three or four shelves, each all one thing, in a yellow frame, over a stack of it on the floor
            let mut lines: Vec<&[usize]> = catalogue.of(department).collect();
            let height = |line: &[usize]| ctx.goods(line[0]).map_or(0.2, |g| 2.0 * g.half.y);
            lines.sort_by(|a, b| height(b).total_cmp(&height(a)));
            let (mut shelves, mut slots) = (Vec::new(), Vec::new());
            let (mut y, mut k) = (0.16, variety as usize);
            while y < 1.6 && shelves.len() < 5 {
                let line = lines[k % lines.len()];
                let tall = height(line);
                let layers = if y < 0.3 { (0.62 / tall).floor().max(1.0) } else { (0.3 / tall).floor().max(1.0) };
                let shelf = Shelf { y, front: depth - 0.03, room: tall * layers + 0.05 };
                if y + shelf.room > SHELF_TOP - 0.05 {
                    break;
                }
                for up in 0..layers as usize {
                    let from = slots.len();
                    let layer = Shelf { y: y + up as f32 * tall, front: shelf.front, room: tall + 0.031 };
                    fill(ctx, &mut slots, &layer, &[line[(k + shelves.len()) % line.len()]], &mut rng, half - 0.04);
                    // the bottom ones haven't been touched, or those on them would hang in the air
                    slots[from..].iter_mut().for_each(|slot| slot.turn *= 0.5);
                }
                y += shelf.room + BOARD;
                shelves.push(shelf);
                k += 1;
            }
            for mesh in [&mut near, &mut far] {
                slab(mesh, Vec3::new(-half, 0.0, 0.0), Vec3::new(half, SHELF_TOP, 0.025), YELLOW);
                slab(mesh, Vec3::new(-half, 0.0, 0.025), Vec3::new(half, 0.16 - BOARD, depth), NAVY);
                for side in [-half, half - 0.035] {
                    slab(mesh, Vec3::new(side, 0.0, 0.025), Vec3::new(side + 0.035, SHELF_TOP, depth - 0.06), YELLOW);
                }
                // the board over it, seen from behind as well
                slab(mesh, Vec3::new(-half, SHELF_TOP, 0.05), Vec3::new(half, SHELF_TOP + 0.84, 0.09), YELLOW);
                for (z, way) in [(0.094, 1.0f32), (0.046, -1.0)] {
                    let print = signs.print(if variety.is_multiple_of(2) { Sign::ClubcardPrices } else { Sign::Offer });
                    let (x, y) = (0.36 * way, SHELF_TOP + 0.42);
                    let corners = [Vec3::new(-x, y - 0.36, z), Vec3::new(x, y - 0.36, z), Vec3::new(x, y + 0.36, z), Vec3::new(-x, y + 0.36, z)];
                    mesh.add_print(corners, print, Vec2::new(0.0, 1.0), Vec2::new(1.0, 0.0), Material::new(Vec3::splat(0.8), 0.45, 0.0, Surface::Print));
                }
            }
            for side in [-half, half - 0.035] {
                solid(Vec3::new(side, 0.0, 0.025), Vec3::new(side + 0.035, SHELF_TOP, depth - 0.06));
            }
            solid(Vec3::new(-half, SHELF_TOP, 0.05), Vec3::new(half, SHELF_TOP + 0.84, 0.09));
            (shelves, slots, YELLOW)
        }
        Fitting::Freezer => freezer(ctx, catalogue, department, depth, &mut rng, [&mut near, &mut far], &mut solid),
        Fitting::Chiller => {
            let (first, tops) = (0.36, 1.84);
            // its shelves step back as they go up
            let (shelves, slots) = arrange(ctx, catalogue, department, tops, |k| if k == 0 { depth - 0.05 } else { depth - 0.16 - 0.02 * k as f32 }, first, &mut rng, half - 0.03);
            let inside = Material { color: Vec3::splat(0.06), ..STEEL };
            for mesh in [&mut near, &mut far] {
                sheet(mesh, [Vec3::new(-half, 0.0, 0.03), Vec3::new(half, 0.0, 0.03), Vec3::new(half, SHELF_TOP, 0.03), Vec3::new(-half, SHELF_TOP, 0.03)], inside);
                // plinth and front, and the canopy with its lamp behind the lip
                slab(mesh, Vec3::new(-half, 0.0, 0.03), Vec3::new(half, first - BOARD, depth), CHARCOAL);
                slab(mesh, Vec3::new(-half, tops + 0.09, 0.03), Vec3::new(half, SHELF_TOP, depth - 0.02), CHARCOAL);
                let (y, z) = (tops + 0.088, depth - 0.09);
                sheet(mesh, [Vec3::new(-half, y, z - 0.05), Vec3::new(half, y, z - 0.05), Vec3::new(half, y, z), Vec3::new(-half, y, z)], LIT);
            }
            for side in [-half, half - 0.03] {
                let (low, high) = (Vec3::new(side, first - BOARD, 0.03), Vec3::new(side + 0.03, tops + 0.09, 0.1));
                slab(&mut near, low, high, inside);
                solid(low, high);
            }
            solid(Vec3::new(-half, tops + 0.09, 0.03), Vec3::new(half, SHELF_TOP, depth - 0.02));
            (shelves, slots, inside)
        }
    };
    solid(Vec3::new(-half, 0.0, 0.0), Vec3::new(half, SHELF_TOP, 0.03));
    solid(Vec3::new(-half, 0.0, 0.03), Vec3::new(half, shelves.first().map_or(0.12, |s| s.y - BOARD), depth - 0.01));
    for (k, shelf) in shelves.iter().enumerate() {
        let (low, high) = (Vec3::new(-half + 0.01, shelf.y - BOARD, 0.03), Vec3::new(half - 0.01, shelf.y, shelf.front));
        slab(&mut near, low, high, body);
        solid(low, high);
        // what's in the chest is priced on its lip, and nothing is in the store
        if fitting == Fitting::Freezer && k == 0 || department == Department::Stock {
            continue;
        }
        // tickets along its edge, leaning back a little to be read
        let row = (key as usize + k * 3) % 8;
        let (top, z) = (shelf.y + 0.004, shelf.front + 0.004);
        let corners = [Vec3::new(-half + 0.01, top - TICKET, z + 0.008), Vec3::new(half - 0.01, top - TICKET, z + 0.008), Vec3::new(half - 0.01, top, z), Vec3::new(-half + 0.01, top, z)];
        for mesh in [&mut near, &mut far] {
            mesh.add_print(corners, tickets, Vec2::new(0.0, (row + 1) as f32 / 8.0), Vec2::new(1.0, row as f32 / 8.0), Material::new(Vec3::splat(0.8), 0.4, 0.0, Surface::Print));
        }
        if matches!(fitting, Fitting::Chiller | Fitting::Freezer) {
            // each shelf of a cabinet is lit from under the edge of the one over it
            sheet(&mut near, [Vec3::new(-half, low.y - 0.001, shelf.front - 0.04), Vec3::new(half, low.y - 0.001, shelf.front - 0.04), Vec3::new(half, low.y - 0.001, shelf.front - 0.015), Vec3::new(-half, low.y - 0.001, shelf.front - 0.015)], LIT);
        }
    }
    let tall = match fitting {
        Fitting::Shelves => STOCK_AT + PILED,
        Fitting::Promotion => SHELF_TOP + 0.84,
        _ => SHELF_TOP,
    };
    Bay { key, size: Vec3::new(BAY, tall, depth), frame: [Arc::new(near), Arc::new(far)], boards: Arc::new(boards), slots: Arc::new(slots) }
}

/// The biggest thing a department has, stacked on a pallet as high as somebody's chest, with a card on a post at the back of it.
fn pallet(ctx: &Context, catalogue: &Catalogue, signs: &Signs, department: Department, which: u64) -> Bay {
    const TIMBER: Material = Material::new(Vec3::new(0.42, 0.3, 0.17), 0.8, 0.0, Surface::Wood);
    const DECK: f32 = 0.14;
    let mut rng = Rng::new(which + 0x9A11);
    let (mut frame, mut boards, mut slots) = (MeshData::default(), Vec::new(), Vec::new());
    let half = PALLET * 0.5;
    for x in [-half.x, -0.05, half.x - 0.1] {
        slab(&mut frame, Vec3::new(x, 0.0, 0.0), Vec3::new(x + 0.1, 0.1, PALLET.y), TIMBER);
    }
    for k in 0..6 {
        let z = (PALLET.y - 0.12) * k as f32 / 5.0;
        slab(&mut frame, Vec3::new(-half.x, 0.1, z), Vec3::new(half.x, DECK, z + 0.12), TIMBER);
    }
    boards.push((Vec3::new(0.0, 0.5 * DECK, half.y), Vec3::new(half.x, 0.5 * DECK, half.y)));
    slab(&mut frame, Vec3::new(-0.02, DECK, 0.0), Vec3::new(0.02, 1.95, 0.03), CHARCOAL);
    slab(&mut frame, Vec3::new(-0.26, 1.43, 0.03), Vec3::new(0.26, 1.95, 0.05), YELLOW);
    boards.push((Vec3::new(0.0, 1.0, 0.025), Vec3::new(0.26, 0.95, 0.025)));
    for (z, way) in [(0.054, 1.0f32), (-0.004, -1.0)] {
        let print = signs.print(if which.is_multiple_of(2) { Sign::Offer } else { Sign::ClubcardPrices });
        let x = 0.25 * way;
        let corners = [Vec3::new(-x, 1.44, z), Vec3::new(x, 1.44, z), Vec3::new(x, 1.94, z), Vec3::new(-x, 1.94, z)];
        frame.add_print(corners, print, Vec2::new(0.0, 1.0), Vec2::new(1.0, 0.0), Material::new(Vec3::splat(0.8), 0.45, 0.0, Surface::Print));
    }
    let room = |line: &&[usize]| ctx.goods(line[0]).map_or(0.0, |g| g.half.element_product());
    if let Some(line) = catalogue.of(department).max_by(|a, b| room(a).total_cmp(&room(b))) {
        let goods = |kind: usize| ctx.goods(line[kind % line.len()]);
        if let Some(size) = goods(0).map(|g| g.half) {
            let (nx, nz) = ((PALLET.x / (2.0 * size.x + 0.004)) as usize, ((PALLET.y - 0.08) / (2.0 * size.z + 0.004)) as usize);
            let layers = (1.05 / (2.0 * size.y)) as usize;
            for up in 0..layers {
                for i in 0..nx {
                    for j in 0..nz {
                        // some have gone off the top
                        if up + 1 == layers && rng.f32() < 0.35 {
                            continue;
                        }
                        let kind = (i * line.len() / nx + which as usize) % line.len();
                        let Some(foot) = goods(kind).map(|g| g.foot) else { continue };
                        let at = Vec3::new((i as f32 + 0.5 - 0.5 * nx as f32) * (2.0 * size.x + 0.004), DECK + foot + 2.0 * size.y * up as f32, 0.07 + (j as f32 + 0.5) * (2.0 * size.z + 0.004));
                        let edge = i == 0 || j == 0 || i + 1 == nx || j + 1 == nz || up + 2 >= layers;
                        slots.push(Slot { goods: line[kind], at, turn: rng.range(-0.015, 0.015), front: edge });
                    }
                }
            }
        }
    }
    let frame = Arc::new(frame);
    Bay { key: 0x5E1F_A000_0000 + which, size: Vec3::new(PALLET.x, 1.95, PALLET.y), frame: [frame.clone(), frame], boards: Arc::new(boards), slots: Arc::new(slots) }
}

/// Stands and stocks every bay in the shop.
pub fn build(ctx: &mut Context, catalogue: &Catalogue, signs: &Signs) {
    let tickets = ctx.renderer.add_prints(&[tickets()]);
    let mut made: HashMap<u64, Bay> = HashMap::new();
    let mut doors: Vec<(Vec3, f32)> = Vec::new();
    // the Express has the same shelves, if there's a town for it to be in
    let express = if town::on() { esso::rows() } else { Vec::new() };
    for (r, row) in rows().into_iter().chain(store_rows()).chain(express).enumerate() {
        let yaw = row.facing.x.atan2(row.facing.z);
        for k in 0..row.bays {
            let variety = (r as u64 * 7 + k as u64 * 3) % VARIETY;
            let id = ((row.fitting as u64) << 40) | ((row.department as u64) << 24) | ((row.depth * 100.0) as u64) << 8 | variety;
            made.entry(id).or_insert_with(|| bay(ctx, catalogue, signs, row.fitting, row.department, row.depth, variety, tickets));
            let at = row.from + row.along * BAY * k as f32;
            ctx.add_rack(&made[&id], at, yaw);
            if row.fitting == Fitting::Freezer {
                doors.push((at, yaw));
            }
        }
    }
    for (k, (at, turn, department)) in PALLETS.into_iter().enumerate() {
        let bay = pallet(ctx, catalogue, signs, department, k as u64);
        ctx.add_rack(&bay, at - Quat::from_rotation_y(turn) * Vec3::Z * 0.5 * PALLET.y, turn);
    }
    for (at, yaw) in doors {
        let turn = Quat::from_rotation_y(yaw);
        let mut pane = |middle: Vec3, half: Vec3, lean: f32| {
            let pane = Body::new_static(Shape::cuboid(half)).with_position(at + turn * middle).with_rotation(turn * Quat::from_rotation_x(lean)).with_density(2500.0);
            ctx.spawn_destructible(pane, Material::GLASS, Destructible::tempered_glass());
        };
        let ([glass, lip, _], [from, out]) = (CHEST, CABINET);
        for side in [-1.0f32, 1.0] {
            pane(Vec3::new(side * 0.3145, 0.5 * (from + 1.93), out - 0.012), Vec3::new(0.27, 0.5 * (1.93 - from) - 0.037, 0.003), 0.0);
        }
        let high = lip - glass;
        pane(Vec3::new(0.0, 0.5 * (glass + lip), FREEZER_DEPTH - 0.012 - 0.5 * SLOPES), Vec3::new(0.5 * BAY - 0.004, 0.5 * high.hypot(SLOPES) - 0.002, 0.004), -SLOPES.atan2(high));
    }
}
