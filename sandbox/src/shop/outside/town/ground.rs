//! The ground of a square: the land between the nodes of the lattice, cut up between the roads and whatever else is laid on it, each
//! piece solid just where it's drawn, with kerbs where one thing stands higher than the next.

use super::cut::{area, cut};
use super::net::{net, Laid};
use super::SIDE;
use crate::shop::outside::ground::{surface, CELL, FIRST, NODES};
use crate::shop::outside::letters;
use crate::shop::outside::streets::{self, Kind, KERBSTONE};
use crate::shop::outside::streets_data::LAID;
use crate::shop::outside::works::Works;
use crate::shop::stuff;
use glengine::glam::{Vec2, Vec3};
use glengine::render::MeshData;

/// How far a road's below the pavement beside it.
pub const KERB_HIGH: f32 = 0.11;
/// How thick a piece of ground is.
const DEEP: f32 = 0.5;
/// Two of the lattice's squares each way are one piece of land where nothing's laid on them and they're no further than this out of flat.
const ROUGH: f32 = 0.06;

/// Which square of the lattice a place is in, counted from the sales floor's own corner.
pub fn cell(v: f32) -> i32 {
    (v / CELL).floor() as i32
}

/// Whether the present streets have this square of the lattice.
pub fn present((i, j): (i32, i32)) -> bool {
    let (i, j) = (i - cell(FIRST.0), j - cell(FIRST.1));
    i >= 0 && j >= 0 && (i as usize) < NODES.0 - 1 && (j as usize) < NODES.1 - 1 && LAID[j as usize] >> i & 1 == 1
}

/// What's between one kerb and the other, a kerb's height down.
pub fn kerb_to_kerb(kind: Kind) -> bool {
    matches!(kind, Kind::Tarmac | Kind::Yellow | Kind::White | Kind::Iron | Kind::Patch | Kind::Grip)
}

fn node(i: i32, j: i32) -> Vec3 {
    let (x, z) = (i as f32 * CELL, j as f32 * CELL);
    Vec3::new(x, surface(x, z), z)
}

/// The land over `size` squares of the lattice from (`i`, `j`) on, as the two flat halves it's in, or one if it's flat all over.
fn halves((i, j): (i32, i32), size: i32) -> Vec<Vec<Vec3>> {
    let [a, b, c, d] = [node(i, j), node(i + size, j), node(i + size, j + size), node(i, j + size)];
    if (a.y + c.y - b.y - d.y).abs() < 0.002 {
        vec![vec![a, b, c, d]]
    } else if (a.y - c.y).abs() <= (b.y - d.y).abs() {
        vec![vec![a, b, c], vec![a, c, d]]
    } else {
        vec![vec![a, b, d], vec![b, c, d]]
    }
}

/// How high a flat thing is over a place.
fn over(flat: &[Vec3], at: Vec2) -> f32 {
    let normal = (flat[1] - flat[0]).cross(flat[2] - flat[0]);
    flat[0].y - ((at.x - flat[0].x) * normal.x + (at.y - flat[0].z) * normal.z) / normal.y
}

fn plan(flat: &[Vec3]) -> Vec<Vec2> {
    flat.iter().map(|p| Vec2::new(p.x, p.z)).collect()
}

/// The lie of the land. Pavements are at it, and roads a kerb's height under it.
pub fn lie(at: Vec2) -> f32 {
    let halves = halves((cell(at.x), cell(at.y)), 1);
    let within = |ring: &[Vec3]| (0..ring.len()).map(|k| { let (a, b) = (ring[k], ring[(k + 1) % ring.len()]); Vec2::new(b.x - a.x, b.z - a.z).perp_dot(at - Vec2::new(a.x, a.z)) }).fold(f32::MAX, f32::min);
    halves.iter().max_by(|a, b| within(a).total_cmp(&within(b))).map_or(0.0, |half| over(half, at))
}

/// What there is to stand on, which is drawn as more than one thing.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Firm {
    Road,
    Hard,
    Soft,
    Dip(u16),
    /// Dug out, for a way down under the road.
    Dug,
}

fn firm(what: Laid) -> Firm {
    match what {
        Laid { dip: Some(dip), .. } => Firm::Dip(dip),
        Laid { kind, .. } if kerb_to_kerb(kind) => Firm::Road,
        Laid { kind: Kind::Grass, .. } => Firm::Soft,
        _ => Firm::Hard,
    }
}

const LAND: Laid = Laid { kind: Kind::Grass, dip: None };

/// The first of each four of the lattice's squares in a square of the town.
fn blocks(square: (i32, i32)) -> impl Iterator<Item = (i32, i32)> {
    const CELLS: i32 = (SIDE / CELL) as i32;
    (0..(CELLS / 2).pow(2)).map(move |block| (square.0 * CELLS + 2 * (block % (CELLS / 2)), square.1 * CELLS + 2 * (block / (CELLS / 2))))
}

fn four((i, j): (i32, i32)) -> [(i32, i32); 4] {
    [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)]
}

/// Lays the ground of the square, all but where it's `dug` (each of them convex).
pub fn lay(works: &mut Works, square: (i32, i32), dug: &[Vec<Vec2>]) {
    for (i, j) in blocks(square) {
        let four = four((i, j));
        let new = four.iter().filter(|&&cell| !present(cell)).count();
        if new == 0 {
            continue;
        }
        if let Some(what) = plain((i, j), &four, dug).filter(|_| new == 4) {
            for half in halves((i, j), 2) {
                let mut mesh = MeshData::default();
                streets::lay(&mut mesh, what.kind, &half);
                // the squares round it follow the land closer, and this goes in under their edges
                let middle = half.iter().sum::<Vec3>() / half.len() as f32;
                let under: Vec<Vec3> = half.iter().map(|&p| p + ((p - middle).normalize_or_zero() * 0.6).with_y(-0.09)).collect();
                streets::lay(&mut mesh, what.kind, &under);
                works.laid(&half, DEEP, mesh, what.kind.hold(), streets::of(what.kind));
            }
            continue;
        }
        for &cell in four.iter().filter(|&&cell| !present(cell)) {
            for half in halves(cell, 1) {
                patch(works, cell, &half, dug);
            }
        }
    }
}

/// What all of four squares are, if there's nothing on them and they're near enough flat to be one piece.
fn plain((i, j): (i32, i32), four: &[(i32, i32)], dug: &[Vec<Vec2>]) -> Option<Laid> {
    let halves = halves((i, j), 2);
    let flat = (0..9).all(|k| {
        let node = node(i + k % 3, j + k / 3);
        halves.iter().any(|half| (over(half, Vec2::new(node.x, node.z)) - node.y).abs() < ROUGH)
    });
    let corners = [node(i, j), node(i + 2, j), node(i + 2, j + 2), node(i, j + 2)];
    let (low, high) = (Vec2::new(corners[0].x, corners[0].z), Vec2::new(corners[2].x, corners[2].z));
    let over = |ring: &[Vec2]| {
        let (from, to) = ring.iter().fold((Vec2::MAX, Vec2::MIN), |(low, high), &p| (low.min(p), high.max(p)));
        from.cmplt(high).all() && to.cmpgt(low).all()
    };
    if !flat || dug.iter().any(|ring| over(ring)) {
        return None;
    }
    let sheets = net().over(four);
    if sheets.iter().any(|sheet| sheet.what.dip.is_some() || !matches!(sheet.what.kind, Kind::Grass | Kind::Yard)) {
        return None;
    }
    let sheets: Vec<(Laid, &[Vec2])> = sheets.into_iter().map(|sheet| (sheet.what, sheet.ring.as_slice())).collect();
    match cut(&plan(&corners), LAND, &sheets).0.as_slice() {
        [all] => Some(all.what),
        _ => None,
    }
}

/// One flat half of a square of the lattice, with everything that's laid on it.
fn patch(works: &mut Works, cell: (i32, i32), half: &[Vec3], dug: &[Vec<Vec2>]) {
    let within = plan(half);
    let sheets: Vec<(Laid, &[Vec2])> = net().near(cell).map(|sheet| (sheet.what, sheet.ring.as_slice())).collect();
    let mut stood: Vec<(Firm, &[Vec2])> = sheets.iter().map(|&(what, ring)| (firm(what), ring)).collect();
    stood.extend(dug.iter().map(|ring| (Firm::Dug, ring.as_slice())));
    let (pieces, seams) = cut(&within, Firm::Soft, &stood);
    let down = |firm: Firm, at: Vec2| match firm {
        Firm::Road => KERB_HIGH,
        Firm::Dip(dip) => net().down(Laid { kind: Kind::Tactile, dip: Some(dip) }, at),
        _ => 0.0,
    };
    let height = |firm: Firm, at: Vec2| over(half, at) - down(firm, at);
    let mut meshes: Vec<MeshData> = Vec::with_capacity(pieces.len());
    for piece in &pieces {
        let mut mesh = MeshData::default();
        if piece.what != Firm::Dug {
            for drawn in cut(&piece.ring, LAND, &sheets).0 {
                let corners: Vec<Vec3> = drawn.ring.iter().map(|&at| Vec3::new(at.x, height(piece.what, at), at.y)).collect();
                streets::lay(&mut mesh, drawn.what.kind, &corners);
            }
        }
        meshes.push(mesh);
    }
    // a hair of a gap is left in places where pieces were put together again, and it's as well to see tarmac down it
    let largest = (0..pieces.len()).filter(|&k| pieces[k].what != Firm::Dug).max_by(|&a, &b| area(&pieces[a].ring).total_cmp(&area(&pieces[b].ring)));
    if let Some(largest) = largest.filter(|_| pieces.len() > 1 && pieces.iter().all(|piece| piece.what != Firm::Dug)) {
        let under: Vec<Vec3> = half.iter().map(|p| p.with_y(p.y - KERB_HIGH - 0.03)).collect();
        streets::lay(&mut meshes[largest], Kind::Tarmac, &under);
    }
    for seam in &seams {
        let [p, q] = seam.sides;
        if p == Firm::Dug || q == Firm::Dug {
            continue;
        }
        let rise = |at: Vec2| height(q, at) - height(p, at);
        let [a, b] = seam.ends;
        if rise(a).abs().max(rise(b).abs()) < 0.004 {
            continue;
        }
        // it faces from the higher to the lower, and it's part of the higher
        let up = rise(a) + rise(b) > 0.0;
        let out = if up { -seam.across } else { seam.across };
        let (upper, lower) = if up { (q, p) } else { (p, q) };
        let inside = (a + b) * 0.5 - out * 0.01;
        let holds = |ring: &[Vec2]| (0..ring.len()).map(|k| (ring[(k + 1) % ring.len()] - ring[k]).normalize_or_zero().perp_dot(inside - ring[k])).fold(f32::MAX, f32::min);
        let owner = (0..pieces.len()).filter(|&k| pieces[k].what == upper).max_by(|&a, &b| holds(&pieces[a].ring).total_cmp(&holds(&pieces[b].ring)));
        let corner = |at: Vec2, firm: Firm| Vec3::new(at.x, height(firm, at), at.y);
        if let Some(owner) = owner {
            letters::face(&mut meshes[owner], [corner(a, lower), corner(b, lower), corner(b, upper), corner(a, upper)], Vec3::new(out.x, 0.0, out.y), KERBSTONE);
        }
    }
    for (piece, mesh) in pieces.iter().zip(meshes) {
        if piece.what == Firm::Dug || area(&piece.ring) < 1e-3 {
            continue;
        }
        let top: Vec<Vec3> = piece.ring.iter().map(|&at| Vec3::new(at.x, height(piece.what, at), at.y)).collect();
        let (hold, of) = if piece.what == Firm::Soft { (Kind::Grass.hold(), stuff::EARTH) } else { (Kind::Tarmac.hold(), stuff::TARMAC) };
        works.laid(&top, DEEP, mesh, hold, of);
    }
}

/// How much lower the ground's drawn from far off, m, so that it's under what's there when it is, and how far down its edges go: the next
/// square may be there, and follow the land closer.
const SUNK: f32 = 0.06;
const SKIRT: f32 = 1.6;

/// The ground as it's seen from far off: roads, paving and grass, with no kerbs or lines.
pub fn from_afar(square: (i32, i32)) -> MeshData {
    let mut far = MeshData::default();
    for block in blocks(square) {
        let four = four(block);
        let new: Vec<(i32, i32)> = four.iter().copied().filter(|&cell| !present(cell)).collect();
        if new.len() == 4 {
            halves(block, 2).iter().for_each(|half| plainly(&mut far, half, &four));
        } else {
            new.iter().for_each(|&cell| halves(cell, 1).iter().for_each(|half| plainly(&mut far, half, &[cell])));
        }
    }
    let (low, high) = (Vec2::new(square.0 as f32, square.1 as f32) * SIDE, Vec2::new(square.0 as f32 + 1.0, square.1 as f32 + 1.0) * SIDE);
    let sides = [(low, Vec2::new(high.x, low.y), Vec2::NEG_Y), (Vec2::new(high.x, low.y), high, Vec2::X), (high, Vec2::new(low.x, high.y), Vec2::Y), (Vec2::new(low.x, high.y), low, Vec2::NEG_X)];
    for (from, to, out) in sides {
        for k in 0..4 {
            let [a, b] = [k, k + 1].map(|k| { let at = from.lerp(to, k as f32 / 4.0); Vec3::new(at.x, surface(at.x, at.y) - SUNK, at.y) });
            let down = Vec3::Y * SKIRT;
            letters::face(&mut far, [a - down, b - down, b, a], Vec3::new(out.x, 0.0, out.y), Kind::Grass.material());
        }
    }
    far
}

/// One flat piece of that, over these squares of the lattice.
fn plainly(far: &mut MeshData, half: &[Vec3], cells: &[(i32, i32)]) {
    let like = |kind: Kind| match kind {
        kind if kerb_to_kerb(kind) => Kind::Tarmac,
        Kind::Grass => Kind::Grass,
        Kind::Yard | Kind::Lane | Kind::Blocks | Kind::Pavers | Kind::Flags => Kind::Yard,
        Kind::Slab => Kind::Slab,
        _ => Kind::Footway,
    };
    let fine = |kind: Kind| matches!(kind, Kind::Yellow | Kind::White | Kind::Iron | Kind::Patch | Kind::Kerb | Kind::Tactile | Kind::Paint | Kind::Joint | Kind::Lined);
    let sheets: Vec<(Kind, &[Vec2])> = net().over(cells).into_iter().filter(|sheet| !fine(sheet.what.kind)).map(|sheet| (like(sheet.what.kind), sheet.ring.as_slice())).collect();
    for piece in cut(&plan(half), Kind::Grass, &sheets).0 {
        let corners: Vec<Vec3> = piece.ring.iter().map(|&at| Vec3::new(at.x, over(half, at) - SUNK, at.y)).collect();
        streets::lay(far, piece.what, &corners);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ground_has_no_holes_in_it_solid_or_drawn() {
        let mut wrong = Vec::new();
        for (i, j) in super::super::squares() {
            for k in 0..64 {
                let cell = (i * 8 + k % 8, j * 8 + k / 8);
                if present(cell) {
                    continue;
                }
                let sheets: Vec<(Laid, &[Vec2])> = net().near(cell).map(|sheet| (sheet.what, sheet.ring.as_slice())).collect();
                if sheets.is_empty() {
                    continue;
                }
                let stood: Vec<(Firm, &[Vec2])> = sheets.iter().map(|&(what, ring)| (firm(what), ring)).collect();
                for half in halves(cell, 1) {
                    let within = plan(&half);
                    let all = area(&within).abs();
                    let pieces = cut(&within, Firm::Soft, &stood).0;
                    let solid: f32 = pieces.iter().map(|piece| area(&piece.ring)).sum();
                    // a hand's breadth: where two lines all but touch, one piece can lap the next by a millimetre all down it
                    if (solid - all).abs() > 0.008 {
                        wrong.push(format!("{solid} of {all} square metres are solid in {cell:?}"));
                    }
                    for piece in &pieces {
                        let drawn: f32 = cut(&piece.ring, LAND, &sheets).0.iter().map(|part| area(&part.ring)).sum();
                        if (drawn - area(&piece.ring)).abs() > 0.004 {
                            wrong.push(format!("{drawn} of {} square metres are drawn of {:?} in {cell:?}, {:?}", area(&piece.ring), piece.what, piece.ring));
                        }
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{} of them: {:#?}", wrong.len(), &wrong[..wrong.len().min(12)]);
    }

    #[test]
    fn the_ground_has_no_holes_in_it_from_far_off() {
        for square in super::super::squares() {
            let far = from_afar(square);
            let flat: f32 = far.indices.chunks(3).map(|tri| {
                let [a, b, c] = [tri[0], tri[1], tri[2]].map(|k| Vec3::from(far.vertices[k as usize].position));
                0.5 * (b - a).cross(c - a).y.abs()
            }).sum();
            let new = (0..64).filter(|k| !present((square.0 * 8 + k % 8, square.1 * 8 + k / 8))).count();
            assert!((flat - 64.0 * new as f32).abs() < 0.6, "{flat} square metres of {} in {square:?}", 64 * new);
        }
    }
}
