//! Fruit and vegetables on their islands, and the bakery. No photograph shows either: that the shop has both is found, and that Tesco's
//! bakeries have baskets and doughnut cabinets, but what they look like here and where they stand is a guess.

use super::goods::{ink, Catalogue};
use super::inside::{board, fixed, made_of, panel, printed, WHOLE};
use super::outside::scene::Scene;
use super::plan::*;
use super::shelving::slab;
use super::signs::{Sign, Signs, CARDS};
use super::stuff;
use glengine::glam::{Quat, Vec2, Vec3};
use glengine::physics::{Body, Rng, Shape};
use glengine::render::{Material, MeshData, Surface};
use glengine::{Bay, Context, Kit, Slot};
use std::sync::Arc;

const TIMBER: Material = Material::new(Vec3::new(0.38, 0.25, 0.14), 0.6, 0.0, Surface::Wood);
const DARK_TIMBER: Material = Material::new(Vec3::new(0.12, 0.07, 0.04), 0.6, 0.0, Surface::Wood);
const BLACK: Material = Material::new(Vec3::new(0.022, 0.023, 0.025), 0.5, 0.0, Surface::Plain);
const STEEL: Material = Material::new(Vec3::new(0.5, 0.51, 0.53), 0.3, 1.0, Surface::Metal);
const WICKER: Material = Material::new(Vec3::new(0.34, 0.2, 0.095), 0.9, 0.0, Surface::Wood);
const CREAM: Material = Material::new(Vec3::new(0.72, 0.68, 0.57), 0.35, 0.0, Surface::Plain);

pub fn build(ctx: &mut Context, s: &mut Scene, catalogue: &Catalogue, signs: &Signs) {
    let mut mesh = MeshData::default();
    for (k, (at, half)) in produce_tables().into_iter().enumerate() {
        let bay = island(ctx, catalogue, signs, half, k as u64);
        ctx.add_rack(&bay, at - Vec3::Z * half.y, 0.0);
        // a board along over the middle of it, on two posts
        let over = at + Vec3::Y * 1.86;
        for x in [-1.25, 1.25] {
            fixed(ctx, s, &mut mesh, at + Vec3::new(x - 0.02, 1.0, -0.02), at + Vec3::new(x + 0.02, 2.05, 0.02), BLACK, stuff::RAILING);
        }
        for out in [Vec3::NEG_Z, Vec3::Z] {
            board(&mut mesh, over + out * 0.026, out, Vec2::new(2.7, 0.38), signs.print(Sign::Produce), WHOLE, printed(0.5, 0.0));
        }
        s.solid_box(ctx, over - Vec3::new(1.35, 0.19, 0.022), over + Vec3::new(1.35, 0.19, 0.022), stuff::SIGN);
    }
    s.draw(Vec3::new(8.0, 1.5, -26.0), &mesh);
    bakery(ctx, s, catalogue, signs);
}

/// What an open box is made of, as boards.
fn crate_of(frame: &mut MeshData, boards: &mut Vec<(Vec3, Vec3)>, low: Vec3, high: Vec3, stuff: Material) {
    for (a, b) in [
        (low, Vec3::new(high.x, low.y + 0.02, high.z)),
        (low, Vec3::new(low.x + 0.015, high.y, high.z)),
        (Vec3::new(high.x - 0.015, low.y, low.z), high),
        (low, Vec3::new(high.x, high.y, low.z + 0.015)),
        (Vec3::new(low.x, low.y, high.z - 0.015), high),
    ] {
        slab(frame, a, b, stuff);
        boards.push(((a + b) * 0.5, (b - a) * 0.5));
    }
}

/// Heaps `kind` in a box between two corners, so many layers of it, each set in from the one under it.
fn heap(ctx: &Context, slots: &mut Vec<Slot>, kind: usize, low: Vec3, high: Vec3, layers: usize, rng: &mut Rng) {
    let Some(goods) = ctx.goods(kind) else { return };
    let long = goods.half.x > goods.half.z * 1.5;
    let (across, along) = (2.0 * goods.half.x + 0.003, 2.0 * goods.half.z + 0.003);
    let (nx, nz) = (((high.x - low.x - 0.036) / across) as usize, ((high.z - low.z - 0.036) / along) as usize);
    // what's left over is shared out, so the heap's in the middle of its box
    let spare = Vec2::new(high.x - low.x - nx as f32 * across, high.z - low.z - nz as f32 * along) * 0.5;
    for layer in 0..layers {
        let shift = 0.5 * layer as f32;
        for a in 0..nx.saturating_sub(if long { 0 } else { layer }) {
            for b in 0..nz.saturating_sub(layer) {
                // the top one's been picked over
                if layer + 1 == layers && layers > 1 && rng.f32() < 0.3 {
                    continue;
                }
                let x = low.x + spare.x + goods.half.x + (a as f32 + if long { 0.0 } else { shift }) * across;
                let z = low.z + spare.y + goods.half.z + (b as f32 + shift) * along;
                let at = Vec3::new(x + rng.range(-0.004, 0.004), low.y + 0.02 + goods.foot + layer as f32 * goods.half.y * 1.5, z + rng.range(-0.003, 0.003));
                let turn = if long { rng.range(-0.06, 0.06) } else { rng.range(-3.1, 3.1) };
                slots.push(Slot { goods: kind, at, turn, front: true });
            }
        }
    }
}

/// An island of green crates in steps up to its middle from either side, each heaped with one kind of thing and priced on a card.
fn island(ctx: &Context, catalogue: &Catalogue, signs: &Signs, half: Vec2, which: u64) -> Bay {
    let key = 0x5E1F_8000_0000 + which;
    let mut rng = Rng::new(key);
    // loose things only: what's in packs is in the chiller
    let loose: Vec<usize> = catalogue.of(Department::Produce).flatten().copied().filter(|&k| ctx.goods(k).is_some_and(|g| !g.name.starts_with("TESCO"))).collect();
    let green = Material::new(ink(0x24_5A_34), 0.55, 0.0, Surface::Plain);
    let depth = 2.0 * half.y;
    let (mut frame, mut boards, mut slots) = (MeshData::default(), Vec::new(), Vec::new());
    const STEPS: [f32; 2] = [0.52, 0.8];
    let d = depth / 4.0;
    slab(&mut frame, Vec3::new(-half.x + 0.05, 0.0, 0.1), Vec3::new(half.x - 0.05, 0.1, depth - 0.1), BLACK);
    for (y, z0, z1) in [(STEPS[0], 0.03, depth - 0.03), (STEPS[1], d, depth - d)] {
        let (low, high) = (Vec3::new(-half.x, if z0 > 0.1 { STEPS[0] } else { 0.1 }, z0), Vec3::new(half.x, y, z1));
        slab(&mut frame, low, high, TIMBER);
        boards.push(((low + high) * 0.5, (high - low) * 0.5));
    }
    let across = 6;
    let w = 2.0 * half.x / across as f32;
    for i in 0..across {
        for j in 0..4 {
            let y = STEPS[(j == 1 || j == 2) as usize];
            let low = Vec3::new(-half.x + w * i as f32, y, d * j as f32);
            let high = low + Vec3::new(w, 0.15, d);
            crate_of(&mut frame, &mut boards, low + Vec3::splat(0.004).with_y(0.0), high - Vec3::splat(0.004).with_y(0.0), green);
            // the same thing on both steps of a side, and something else across from it
            let kind = loose[(which as usize * 7 + i * 3 + (j / 2) * 11) % loose.len()];
            heap(ctx, &mut slots, kind, low, high, if ctx.goods(kind).is_some_and(|g| g.half.y > 0.06) { 2 } else { 3 }, &mut rng);
            let Some(card) = ctx.goods(kind).and_then(|g| CARDS.iter().position(|c| g.name.starts_with(c.0))).filter(|_| j == 1 || j == 2) else { continue };
            // its card stands up out of the back of the crate, facing whoever's on that side
            let (z, out) = if j == 1 { (half.y - 0.03, Vec3::NEG_Z) } else { (half.y + 0.03, Vec3::Z) };
            let place = Vec2::new((card % 4) as f32, (card / 4) as f32) * 0.25;
            board(&mut frame, Vec3::new(low.x + 0.5 * w, 1.24, z), out, Vec2::splat(0.22), signs.print(Sign::Cards), [place + 0.004, place + 0.246], printed(0.4, 0.0));
        }
    }
    let frame = Arc::new(frame);
    Bay { key, size: Vec3::new(2.0 * half.x, 1.36, depth), frame: [frame.clone(), frame], boards: Arc::new(boards), slots: Arc::new(slots) }
}

/// A length of the bakery's stand: three baskets one over another, each further back, of loose bread.
fn baskets(ctx: &Context, catalogue: &Catalogue, signs: &Signs, which: usize) -> Bay {
    let key = 0x5E1F_9000_0000 + which as u64;
    let mut rng = Rng::new(key);
    let loaves: Vec<&[usize]> = catalogue.of(Department::Loaves).collect();
    let (mut frame, mut boards, mut slots) = (MeshData::default(), Vec::new(), Vec::new());
    let half = 0.5 * BAY;
    const DEEP: f32 = 0.95;
    slab(&mut frame, Vec3::new(-half, 0.0, 0.0), Vec3::new(half, 1.42, 0.03), DARK_TIMBER);
    slab(&mut frame, Vec3::new(-half, 0.0, 0.03), Vec3::new(half, 0.1, DEEP - 0.06), BLACK);
    boards.push((Vec3::new(0.0, 0.71, 0.015), Vec3::new(half, 0.71, 0.015)));
    for (k, (y, z0, z1)) in [(0.46, 0.5, DEEP), (0.78, 0.26, 0.7), (1.1, 0.03, 0.46)].into_iter().enumerate() {
        let (low, high) = (Vec3::new(-half, 0.1, z0), Vec3::new(half, y, z1 - 0.02));
        slab(&mut frame, low, high, TIMBER);
        boards.push(((low + high) * 0.5, (high - low) * 0.5));
        for side in 0..2 {
            let x0 = -half + half * side as f32;
            let (low, high) = (Vec3::new(x0 + 0.015, y, z0), Vec3::new(x0 + half - 0.015, y + 0.13, z1));
            crate_of(&mut frame, &mut boards, low, high, WICKER);
            let line = loaves[(which + k + side) % loaves.len()];
            let kind = line[(which + k) % line.len()];
            heap(ctx, &mut slots, kind, low, high, 2, &mut rng);
            let card = ctx.goods(kind).and_then(|g| CARDS.iter().position(|c| g.name.starts_with(c.0)));
            if let Some(card) = card {
                let place = Vec2::new((card % 4) as f32, (card / 4) as f32) * 0.25;
                board(&mut frame, Vec3::new(x0 + 0.5 * half, y + 0.05, z1 + 0.004), Vec3::Z, Vec2::splat(0.12), signs.print(Sign::Cards), [place + 0.004, place + 0.246], printed(0.4, 0.0));
            }
        }
    }
    let frame = Arc::new(frame);
    Bay { key, size: Vec3::new(BAY, 1.42, DEEP), frame: [frame.clone(), frame], boards: Arc::new(boards), slots: Arc::new(slots) }
}

/// The bakery, along the side of the travelators: ovens and a bench against a tiled wall, baskets of loose bread in front of them, and a
/// glass-fronted cabinet of doughnuts at the end of those.
fn bakery(ctx: &mut Context, s: &mut Scene, catalogue: &Catalogue, signs: &Signs) {
    let (x0, x1) = (BAKERY.x - 4.1, BAKERY.x + 4.1);
    let wall = TRAVELATORS[1] + 0.92;
    let mut mesh = MeshData::default();
    fixed(ctx, s, &mut mesh, Vec3::new(x0, 0.0, wall), Vec3::new(x1, 2.5, wall + 0.08), CREAM, stuff::BOARD);
    // tiles, by the lines between them
    for k in 1..17 {
        let y = 0.15 * k as f32;
        slab(&mut mesh, Vec3::new(x0, y, wall + 0.08), Vec3::new(x1, y + 0.004, wall + 0.081), Material { color: CREAM.color * 0.62, ..CREAM });
    }
    let name = Vec3::new(BAKERY.x, 2.86, wall + 0.2);
    board(&mut mesh, name + Vec3::Z * 0.052, Vec3::Z, Vec2::new(5.0, 0.72), signs.print(Sign::FreshBread), WHOLE, printed(0.4, 0.12));
    fixed(ctx, s, &mut mesh, Vec3::new(x0, 2.5, wall), Vec3::new(x1, 3.22, wall + 0.25), DARK_TIMBER, stuff::CHIPBOARD);
    for x in [x0 + 0.6, x0 + 2.0, x1 - 2.0, x1 - 0.6, BAKERY.x] {
        mesh.append(&glengine::tube(Vec3::new(x, 2.5, wall + 0.6), Vec3::new(x, 2.42, wall + 0.6), 0.1, 0.16, 12, BLACK));
        super::outside::disc(&mut mesh, Vec3::new(x, 2.419, wall + 0.6), 0.13, Vec3::NEG_Y, 12, Material::new(Vec3::new(1.0, 0.82, 0.55), 0.5, 0.0, Surface::Lamp));
    }
    for (x, wide) in [(x0 + 1.05, 1.9), (x0 + 3.1, 1.9)] {
        board(&mut mesh, Vec3::new(x, 1.0, wall + 0.862), Vec3::Z, Vec2::new(wide, 1.9), signs.print(Sign::Oven), WHOLE, printed(0.35, 0.18));
        fixed(ctx, s, &mut mesh, Vec3::new(x - 0.5 * wide, 0.0, wall + 0.08), Vec3::new(x + 0.5 * wide, 1.98, wall + 0.86), STEEL, stuff::SHEET);
    }
    s.draw(name, &mesh);
    // the bench, with trays of what's to go in next on it
    let mut bench = Kit::default();
    let mut rng = Rng::new(0xB4EAD);
    panel(&mut bench, Vec3::new(-1.7, 0.86, -0.36), Vec3::new(1.7, 0.9, 0.36), STEEL, stuff::SHEET);
    panel(&mut bench, Vec3::new(-1.65, 0.0, -0.33), Vec3::new(1.65, 0.86, 0.33), CREAM, stuff::CHIPBOARD);
    for k in 0..4 {
        let x = -1.3 + 0.86 * k as f32;
        slab(&mut bench.mesh, Vec3::new(x - 0.36, 0.9, -0.25), Vec3::new(x + 0.36, 0.915, 0.25), BLACK);
        for n in 0..12 {
            let at = Vec3::new(x - 0.27 + 0.18 * (n % 4) as f32, 0.945, -0.17 + 0.17 * (n / 4) as f32);
            let mut roll = MeshData::sphere(0.055, 8, 5, Material::new(Vec3::new(0.62, 0.42, 0.2) * rng.range(0.7, 1.15), 0.7, 0.0, Surface::Plain));
            roll.vertices.iter_mut().for_each(|v| v.position = (Vec3::from(v.position) * Vec3::new(1.0, 0.65, 1.0) + at).to_array());
            bench.mesh.append(&roll);
        }
        made_of(&mut bench, Vec3::new(x - 0.36, 0.9, -0.25), Vec3::new(x + 0.36, 0.98, 0.25), stuff::CLOTH);
    }
    ctx.spawn_kit(0x71A0, &Arc::new(bench), Vec3::new(x1 - 2.0, 0.0, wall + 0.46), Quat::IDENTITY, &[[Vec3::new(-1.7, 0.0, -0.36), Vec3::new(1.7, 0.98, 0.36)]]);
    let front = BAKERY.z + 0.6;
    for k in 0..5 {
        let bay = baskets(ctx, catalogue, signs, k);
        ctx.add_rack(&bay, Vec3::new(x0 + BAY * (k as f32 + 0.5), 0.0, front), 0.0);
    }
    // the cabinet: a steel box with doughnuts on its shelves behind a glass front
    let mut k = Kit::default();
    panel(&mut k, Vec3::new(-0.75, 0.0, -0.35), Vec3::new(0.75, 0.55, 0.35), DARK_TIMBER, stuff::CHIPBOARD);
    for y in [0.55, 0.88, 1.2] {
        slab(&mut k.mesh, Vec3::new(-0.73, y, -0.33), Vec3::new(0.73, y + 0.015, 0.31), STEEL);
        for n in 0..24 {
            let icing = [0xE8_9A_B0, 0x5A_2E_18, 0xF0_E0_C8, 0xD8_A0_5A][(n / 3 + (y * 3.0) as usize) % 4];
            let at = Vec3::new(-0.65 + 0.17 * (n % 8) as f32, y + 0.045, -0.2 + 0.2 * (n / 8) as f32);
            let mut ring = MeshData::sphere(0.06, 9, 5, Material::new(ink(icing), 0.35, 0.0, Surface::Plain));
            ring.vertices.iter_mut().for_each(|v| v.position = (Vec3::from(v.position) * Vec3::new(1.0, 0.5, 1.0) + at).to_array());
            k.mesh.append(&ring);
        }
        made_of(&mut k, Vec3::new(-0.73, y, -0.33), Vec3::new(0.73, y + 0.08, 0.31), stuff::PLASTIC);
    }
    panel(&mut k, Vec3::new(-0.75, 0.55, -0.35), Vec3::new(0.75, 1.55, -0.33), STEEL, stuff::SHEET);
    for x in [-0.75, 0.72] {
        panel(&mut k, Vec3::new(x, 0.55, -0.33), Vec3::new(x + 0.03, 1.55, 0.35), STEEL, stuff::SHEET);
    }
    slab(&mut k.mesh, Vec3::new(-0.7, 1.535, 0.1), Vec3::new(0.7, 1.55, 0.16), Material::new(Vec3::new(1.0, 0.92, 0.76), 0.5, 0.0, Surface::Lamp));
    panel(&mut k, Vec3::new(-0.75, 1.55, -0.35), Vec3::new(0.75, 1.62, 0.35), STEEL, stuff::SHEET);
    let at = Vec3::new(x0 + BAY * 5.0 + 0.95, 0.0, front + 0.4);
    ctx.spawn_kit(0x71A1, &Arc::new(k), at, Quat::IDENTITY, &[[Vec3::new(-0.75, 0.0, -0.35), Vec3::new(0.75, 1.62, 0.33)]]);
    let pane = Body::new_static(Shape::cuboid(Vec3::new(0.71, 0.48, 0.003))).with_position(at + Vec3::new(0.0, 1.05, 0.345)).with_density(2500.0);
    ctx.spawn_destructible(pane, Material::GLASS, glengine::Destructible::tempered_glass());
}
