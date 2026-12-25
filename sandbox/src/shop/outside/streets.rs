//! The town's ground: every carriageway, pavement, square, yard and verge of it one surface, cut beforehand into flat pieces that
//! share their edges (see `streets_data`). Each is a body, and what's drawn of it is its own top, with whatever's painted or let
//! into it, and a kerb's face where what's next to it lies lower.

use super::ground::{surface, CELL, FIRST, NODES};
use super::looks::BRICKWORK;
use super::streets_data::{LAID, PIECES, POINTS};
use super::outlines_data::Outline;
use super::works::{flats, over, Works, LAP};
use crate::shop::stuff::{self, Stuff};
use glengine::glam::{Vec2, Vec3};
use glengine::render::{Material, MeshData, Surface};
use std::collections::HashMap;
use std::sync::OnceLock;

/// What a piece of the ground's surfaced with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Tarmac,
    /// Tarmac with buff stone in it, on Crown Lane and round the Mitre's corner.
    Buff,
    /// Brown block paving, down Coventry Street.
    Blocks,
    /// The big worn setts of the way that sweeps through the square.
    Setts,
    Band,
    Pink,
    Pavers,
    Flags,
    Footway,
    Grass,
    Yard,
    /// The pale paving round the clock.
    Circle,
    /// A way across a pavement into a yard, or down to the car park.
    Lane,
    Kerb,
    Yellow,
    White,
    Iron,
    Patch,
    /// Ribbed paving at a crossing.
    Tactile,
    Pale,
    /// White lines on a car park, level with the paving round it.
    Paint,
    /// Red-brown stone rolled into the surface, for grip on the way up to lights.
    Grip,
    /// Concrete cast in bays, as under a filling station's canopy, and what's between them.
    Slab,
    Joint,
    /// White paint on a yard, which unlike `White`'s level with the pavement.
    Lined,
}

const fn m(r: f32, g: f32, b: f32, rough: f32, surface: Surface) -> Material {
    Material::new(Vec3::new(r, g, b), rough, 0.0, surface)
}
pub const KERBSTONE: Material = m(0.3, 0.245, 0.225, 0.85, Surface::Stone);
/// How thick a piece of ground is.
const DEEP: f32 = 0.8;

impl Kind {
    pub fn material(self) -> Material {
        match self {
            Kind::Tarmac => m(0.062, 0.063, 0.066, 0.78, Surface::Asphalt),
            Kind::Buff => m(0.25, 0.19, 0.115, 0.8, Surface::Asphalt),
            Kind::Blocks => m(0.2, 0.135, 0.1, 0.9, Surface::Setts),
            Kind::Setts => m(0.145, 0.12, 0.104, 0.85, Surface::Setts),
            Kind::Band => m(0.2, 0.21, 0.235, 0.8, Surface::Stone),
            Kind::Pink => m(0.25, 0.172, 0.142, 0.9, Surface::Setts),
            Kind::Pavers => m(0.2, 0.168, 0.138, 0.9, Surface::Setts),
            Kind::Flags => m(0.24, 0.235, 0.225, 0.9, Surface::Setts),
            Kind::Footway => m(0.082, 0.079, 0.077, 0.88, Surface::Asphalt),
            Kind::Grass => m(0.13, 0.23, 0.06, 0.88, Surface::Grass),
            Kind::Yard => m(0.115, 0.112, 0.108, 0.88, Surface::Asphalt),
            Kind::Circle => m(0.3, 0.255, 0.22, 0.85, Surface::Setts),
            Kind::Lane => m(0.085, 0.084, 0.084, 0.82, Surface::Asphalt),
            Kind::Kerb => KERBSTONE,
            Kind::Yellow => m(0.5, 0.35, 0.035, 0.75, Surface::Asphalt),
            Kind::White | Kind::Paint => m(0.5, 0.5, 0.47, 0.75, Surface::Asphalt),
            Kind::Iron => Material::new(Vec3::new(0.055, 0.052, 0.05), 0.55, 0.4, Surface::Plain),
            Kind::Patch => m(0.052, 0.053, 0.056, 0.75, Surface::Asphalt),
            Kind::Tactile => m(0.4, 0.31, 0.2, 0.9, Surface::Setts),
            Kind::Pale => m(0.6, 0.5, 0.28, 0.6, Surface::Plain),
            Kind::Grip => m(0.17, 0.066, 0.045, 0.92, Surface::Asphalt),
            Kind::Slab => m(0.27, 0.262, 0.245, 0.85, Surface::Stone),
            Kind::Joint => m(0.035, 0.035, 0.037, 0.8, Surface::Plain),
            Kind::Lined => m(0.52, 0.52, 0.5, 0.75, Surface::Asphalt),
        }
    }

    /// How big its blocks are beside `Surface::Setts`'s 200 by 100 mm.
    fn blocks(self) -> f32 {
        match self {
            Kind::Setts => 1.4,
            Kind::Flags => 4.0,
            Kind::Circle => 2.6,
            Kind::Tactile => 2.0,
            _ => 1.0,
        }
    }

    /// Which tyres grip, and how loose it is under them.
    pub fn hold(self) -> (f32, f32) {
        match self {
            Kind::Grass => (0.7, 0.35),
            Kind::Grip => (1.12, 0.0),
            Kind::Setts | Kind::Blocks | Kind::Pavers | Kind::Flags | Kind::Pink => (0.92, 0.0),
            _ => (1.0, 0.0),
        }
    }
}

/// Which way paving's laid at a place, radians from east round to south: along the nearest street.
fn lies(x: f32, z: f32) -> f32 {
    match () {
        _ if z < -30.0 && x > 101.0 => -0.26,
        _ if x > 300.0 && z < 190.0 => -1.0,
        _ if x > 200.0 => 0.72,
        _ if z > -8.0 && x < 112.0 => 1.49,
        _ if z < -26.0 && x < 92.0 => 0.95,
        _ if x > 60.0 => 0.68,
        _ => 0.0,
    }
}

/// A face down to whatever's next to a piece that lies lower: its corners, which way it looks and what it's of.
type Face = ([Vec3; 4], Vec3, Material);

/// What each piece of the ground needs to know of the rest to be laid.
struct Paving {
    /// Where each of `POINTS` is.
    at: Vec<Vec3>,
    faces: HashMap<usize, Vec<Face>>,
    /// Which pieces there are in each square of the lattice: none's in two.
    within: HashMap<(i32, i32), Vec<usize>>,
    /// The land past what's been laid, which the town's own squares take in when they're there.
    rest: Vec<(Vec<Vec3>, Kind)>,
}

fn drawn(piece: usize) -> impl Iterator<Item = (Kind, &'static [u16])> {
    let (kind, corners, parts) = PIECES[piece];
    parts.iter().copied().chain(parts.is_empty().then_some((kind, corners)))
}

/// The middle of every piece there is, x and z.
pub fn middles() -> impl Iterator<Item = Vec2> {
    let Paving { at, rest, .. } = paving();
    let middle = |corners: &[Vec3]| corners.iter().map(|p| Vec2::new(p.x, p.z)).sum::<Vec2>() / corners.len() as f32;
    PIECES.iter().map(move |piece| middle(&piece.1.iter().map(|&k| at[k as usize]).collect::<Vec<_>>())).chain(rest.iter().map(move |(top, _)| middle(top)))
}

/// Lays one of the pieces, by where it comes in `middles`.
pub fn lay_piece(works: &mut Works, piece: usize) {
    let Paving { at, faces, within, rest } = paving();
    let open = |kind: Kind, middle: Vec3| if matches!(kind, Kind::Yard | Kind::Lane) && super::town::open::within(Vec2::new(middle.x, middle.z)) { Kind::Grass } else { kind };
    let Some(&(kind, corners, _)) = PIECES.get(piece) else {
        let (top, kind) = &rest[piece - PIECES.len()];
        let kind = &open(*kind, top.iter().sum::<Vec3>() / top.len() as f32);
        let mut mesh = MeshData::default();
        lay(&mut mesh, *kind, top);
        return works.laid(top, DEEP, mesh, kind.hold(), of(*kind));
    };
    let top: Vec<Vec3> = corners.iter().map(|&k| at[k as usize]).collect();
    let kind = open(kind, top.iter().sum::<Vec3>() / top.len() as f32);
    let flats = flats(&top);
    let mut meshes: Vec<MeshData> = flats
        .iter()
        .map(|flat| {
            let mut mesh = MeshData::default();
            if matches!(kind, Kind::Pink | Kind::Band | Kind::Buff | Kind::Lane | Kind::Setts | Kind::Blocks) {
                // where paving dips to a road the two are cut up differently, and a crack a few centimetres long can be seen down
                let under: Vec<Vec3> = flat.iter().map(|p| Vec3::new(p.x, surface(p.x, p.z) - 0.13, p.z)).collect();
                lay(&mut mesh, Kind::Tarmac, &under);
            }
            for (kind, corners) in drawn(piece) {
                let corners: Vec<Vec3> = corners.iter().map(|&k| at[k as usize]).collect();
                lay(&mut mesh, kind, &over(&corners, flat));
            }
            mesh
        })
        .collect();
    for &(points, out, material) in faces.get(&piece).into_iter().flatten() {
        let middle = (points[2] + points[3]) * 0.5;
        let away = |flat: &Vec<Vec3>| (0..flat.len()).map(|k| off(middle, flat[k], flat[(k + 1) % flat.len()])).fold(f32::MAX, f32::min);
        let nearest = (0..flats.len()).min_by(|&a, &b| away(&flats[a]).total_cmp(&away(&flats[b]))).unwrap_or(0);
        super::letters::face(&mut meshes[nearest], points, out, material);
    }
    for (flat, mesh) in flats.iter().zip(meshes) {
        // by a building's foot there's a slit, where it's solid all the way
        let past = |k: usize| if at_an_edge(within, flat[k], flat[(k + 1) % flat.len()], flat.iter().sum::<Vec3>() / flat.len() as f32) { SLIT_WIDE } else { LAP };
        works.laid_past(flat, past, DEEP, mesh, kind.hold(), of(kind));
    }
}

fn paving() -> &'static Paving {
    static PAVING: OnceLock<Paving> = OnceLock::new();
    PAVING.get_or_init(pave)
}

fn pave() -> Paving {
    let at: Vec<Vec3> = POINTS
        .iter()
        .map(|&(x, z, down)| {
            let (x, z) = (x as f32 * 0.01, z as f32 * 0.01);
            Vec3::new(x, surface(x, z) - down as f32 * 0.01, z)
        })
        .collect();
    // each edge between two pieces that aren't level with one another there, by where its ends are on the map
    let ends = |a: u16, b: u16| {
        let place = |k: u16| (POINTS[k as usize].0, POINTS[k as usize].1);
        (place(a).min(place(b)), place(a).max(place(b)))
    };
    let mut beside: HashMap<_, Vec<(usize, u16, u16)>> = HashMap::new();
    for piece in 0..PIECES.len() {
        for (_, corners) in drawn(piece) {
            for (k, &a) in corners.iter().enumerate() {
                let b = corners[(k + 1) % corners.len()];
                beside.entry(ends(a, b)).or_default().push((piece, a, b));
            }
        }
    }
    let mut faces: HashMap<usize, Vec<Face>> = HashMap::new();
    for sides in beside.values() {
        if let &[(p, a, b)] = sides.as_slice() {
            // nothing has just this edge from the other side: where what's next to it is cut up differently, and may lie lower
            let (from, to) = (at[a as usize], at[b as usize]);
            let middle = PIECES[p].1.iter().map(|&k| at[k as usize]).sum::<Vec3>() / PIECES[p].1.len() as f32;
            let out = (to - from).cross(Vec3::Y).normalize_or_zero();
            let out = if out.dot(middle - from) > 0.0 { -out } else { out };
            faces.entry(p).or_default().push(([from - Vec3::Y * 0.16, to - Vec3::Y * 0.16, to, from], out, KERBSTONE));
        }
        let &[(p, a, b), (q, c, d)] = sides.as_slice() else { continue };
        // the two go round it opposite ways
        let (d, c) = if (POINTS[a as usize].0, POINTS[a as usize].1) == (POINTS[c as usize].0, POINTS[c as usize].1) { (c, d) } else { (d, c) };
        let (pa, pb, qa, qb) = (at[a as usize], at[b as usize], at[d as usize], at[c as usize]);
        let rise = 0.5 * (pa.y + pb.y - qa.y - qb.y);
        if (pa.y - qa.y).abs().max((pb.y - qb.y).abs()) < 0.008 {
            continue;
        }
        let upper = if rise > 0.0 { p } else { q };
        // which side of it `p` is on: its other corners are to one side
        let middle = PIECES[p].1.iter().map(|&k| at[k as usize]).sum::<Vec3>() / PIECES[p].1.len() as f32;
        let along = pb - pa;
        let mut out = Vec3::new(along.z, 0.0, -along.x).normalize_or_zero();
        if (out.dot(middle - pa) > 0.0) == (rise > 0.0) {
            out = -out;
        }
        let tall = rise.abs() > 0.2;
        faces.entry(upper).or_default().push(([qa, qb, pb, pa], out, if tall { BRICKWORK } else { KERBSTONE }));
    }
    let mut within: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (piece, (_, corners, _)) in PIECES.iter().enumerate() {
        let middle = corners.iter().map(|&k| at[k as usize]).sum::<Vec3>() / corners.len() as f32;
        within.entry(square_of(middle)).or_default().push(piece);
    }
    Paving { at, faces, within, rest: if super::town::on() { Vec::new() } else { rest() } }
}

/// How wide a slit there can be between a piece and what's built beside it, m.
const SLIT_WIDE: f32 = 0.45;

fn square_of(at: Vec3) -> (i32, i32) {
    (((at.x - FIRST.0) / CELL).floor() as i32, ((at.z - FIRST.1) / CELL).floor() as i32)
}

/// Whether there's no piece past the side of one from `a` to `b`, with its middle at `middle`. `within` is which there are in each square
/// of the lattice: none's in two.
fn at_an_edge(within: &HashMap<(i32, i32), Vec<usize>>, a: Vec3, b: Vec3, middle: Vec3) -> bool {
    let along = (b - a).with_y(0.0).normalize_or_zero();
    let out = Vec3::new(along.z, 0.0, -along.x);
    let out = if out.dot(middle - a) > 0.0 { -out } else { out };
    let covered = |at: Vec3| {
        within.get(&square_of(at)).is_some_and(|pieces| {
            pieces.iter().any(|&piece| {
                let ring: Vec<(f32, f32)> = PIECES[piece].1.iter().map(|&k| (POINTS[k as usize].0 as f32 * 0.01, POINTS[k as usize].1 as f32 * 0.01)).collect();
                super::walls::inside(&ring, (at.x, at.z))
            })
        })
    };
    let bare = [0.1, 0.3, 0.5, 0.7, 0.9].iter().filter(|&&t| !covered(a.lerp(b, t) + out * 0.03)).count();
    bare >= 3
}

/// How far a point is from the line between two others.
fn off(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let along = b - a;
    p.distance(a + along * ((p - a).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0))
}

/// The ground a building in these streets stands on, under its floors: there's none cut for it in `PIECES`, and behind a shop's window
/// or through a hole in a wall there'd be nothing to stand on.
pub fn beneath(works: &mut Works, outline: &Outline) {
    const UNDER: f32 = 0.3;
    let laid = |&(x, z): &(f32, f32)| {
        let (i, j) = ((x - FIRST.0) / CELL, (z - FIRST.1) / CELL);
        i >= 0.0 && j >= 0.0 && i < (NODES.0 - 1) as f32 && j < (NODES.1 - 1) as f32 && LAID[j as usize] >> i as usize & 1 == 1
    };
    if !outline.ring.iter().any(laid) {
        return;
    }
    // its floors start from the pavement in front, and nothing's to come up through them
    let floor = (0..outline.fronts.max(1)).map(|k| outline.ring[k]).map(|(x, z)| surface(x, z)).fold(f32::MAX, f32::min);
    for part in outline.parts {
        let top: Vec<Vec3> = part.iter().map(|&k| outline.ring[k as usize]).map(|(x, z)| Vec3::new(x, (surface(x, z) - UNDER).min(floor - 0.1), z)).collect();
        for flat in flats(&top) {
            let mut mesh = MeshData::default();
            lay(&mut mesh, Kind::Patch, &flat);
            works.laid(&flat, DEEP, mesh, Kind::Yard.hold(), stuff::EARTH);
        }
    }
}

/// Grass where there's a gap in them for a building there isn't, in halves of squares this wide, m, so that it lies as the land does.
pub fn lawn(works: &mut Works, outline: &Outline) {
    const WIDE: f32 = 4.0;
    let corner = |i: i32, j: i32| { let (x, z) = (i as f32 * WIDE, j as f32 * WIDE); Vec3::new(x, surface(x, z), z) };
    for part in outline.parts {
        let part: Vec<Vec3> = part.iter().map(|&k| outline.ring[k as usize]).map(|(x, z)| Vec3::new(x, 0.0, z)).collect();
        let (low, high) = part.iter().fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(*p), high.max(*p)));
        let cells = |low: f32, high: f32| (low / WIDE).floor() as i32..(high / WIDE).ceil() as i32;
        for (i, j) in cells(low.x, high.x).flat_map(|i| cells(low.z, high.z).map(move |j| (i, j))) {
            let [a, b, c, d] = [corner(i, j), corner(i, j + 1), corner(i + 1, j + 1), corner(i + 1, j)];
            for half in [[a, b, c], [a, c, d]] {
                let top = over(&part, &half);
                if top.len() > 2 {
                    let mut mesh = MeshData::default();
                    lay(&mut mesh, Kind::Grass, &top);
                    works.laid(&top, DEEP, mesh, Kind::Grass.hold(), stuff::EARTH);
                }
            }
        }
    }
}

pub fn of(kind: Kind) -> Stuff {
    if kind == Kind::Grass { stuff::EARTH } else { stuff::TARMAC }
}

/// Draws a flat piece of paving, its blocks lying the way the street does.
pub fn lay(mesh: &mut MeshData, kind: Kind, corners: &[Vec3]) {
    let material = kind.material();
    let from = mesh.vertices.len();
    let face = (0..corners.len()).map(|k| (corners[k] - corners[0]).cross(corners[(k + 1) % corners.len()] - corners[0])).sum::<Vec3>();
    let round = (0..corners.len()).map(|k| corners[k].distance(corners[(k + 1) % corners.len()])).sum::<f32>();
    // what cutting leaves along an edge, a few millimetres wide: which way it faces is anybody's guess, and it's lit as if it did
    if face.length() < 0.004 * round {
        return;
    }
    let normal = face.normalize_or(Vec3::Y);
    if normal.y < 0.0 {
        let turned: Vec<Vec3> = corners.iter().rev().copied().collect();
        mesh.add_polygon(&turned, -normal, material);
    } else {
        mesh.add_polygon(corners, normal, material);
    }
    if material.surface == Surface::Setts {
        let middle = corners.iter().sum::<Vec3>() / corners.len() as f32;
        let along = Vec2::from_angle(lies(middle.x, middle.z));
        for v in &mut mesh.vertices[from..] {
            let p = Vec2::new(v.position[0], v.position[2]);
            v.rest = [p.dot(along) / kind.blocks(), v.position[1], p.dot(along.perp()) / kind.blocks()];
        }
    }
}

/// The land past what's been laid: whole squares of the lattice, four of them in one piece where there are.
fn rest() -> Vec<(Vec<Vec3>, Kind)> {
    let mut land = Vec::new();
    let bare = |i: usize, j: usize| i < NODES.0 - 1 && j < NODES.1 - 1 && LAID[j] >> i & 1 == 0;
    for j in (0..NODES.1 - 1).step_by(2) {
        for i in (0..NODES.0 - 1).step_by(2) {
            let four = [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)];
            let whole = four.iter().all(|&(i, j)| bare(i, j));
            let squares: &[(usize, usize)] = if whole { &four[..1] } else { &four };
            for &(i, j) in squares.iter().filter(|&&(i, j)| bare(i, j)) {
                let size = if whole { 2.0 * CELL } else { CELL };
                let (x, z) = (FIRST.0 + CELL * i as f32, FIRST.1 + CELL * j as f32);
                let corner = |x: f32, z: f32| Vec3::new(x, surface(x, z), z);
                let top = [corner(x, z), corner(x, z + size), corner(x + size, z + size), corner(x + size, z)];
                let town = x > -40.0 && z > -90.0 + 0.55 * (x - 110.0).max(0.0) && x < 380.0;
                let kind = if town { Kind::Yard } else { Kind::Grass };
                land.extend(flats(&top).into_iter().map(|flat| (flat, kind)));
            }
        }
    }
    land
}

#[cfg(test)]
mod tests {
    use super::super::neighbours::building;
    use super::super::outlines_data::{LAWNS, OUTLINES};
    use super::super::walls::inside;
    use super::*;
    use glengine::physics::Shape;

    /// Twice how much ground a ring of points covers, square cm, and which way round it goes.
    fn twice_area(ring: &[u16]) -> i64 {
        let at = |k: usize| (POINTS[ring[k % ring.len()] as usize].0 as i64, POINTS[ring[k % ring.len()] as usize].1 as i64);
        (0..ring.len()).map(|k| at(k).0 * at(k + 1).1 - at(k + 1).0 * at(k).1).sum()
    }

    #[test]
    fn what_a_piece_is_drawn_as_covers_it_and_no_more() {
        for (kind, ring, parts) in &PIECES {
            let whole = twice_area(ring).abs();
            let drawn: i64 = parts.iter().map(|(_, part)| twice_area(part).abs()).sum();
            // edges cut at whole centimetres can shift by one
            assert!(parts.is_empty() || (whole - drawn).abs() <= 20_000 + whole / 50, "{kind:?} covers {whole} and is drawn over {drawn}");
        }
    }

    #[test]
    fn no_two_pieces_of_the_ground_lie_on_the_same_side_of_an_edge() {
        let mut seen = HashMap::new();
        for (piece, (_, ring, _)) in PIECES.iter().enumerate() {
            let turned = twice_area(ring) < 0;
            for k in 0..ring.len() {
                let place = |k: usize| (POINTS[ring[k % ring.len()] as usize].0, POINTS[ring[k % ring.len()] as usize].1);
                let edge = if turned { (place(k + 1), place(k)) } else { (place(k), place(k + 1)) };
                if let Some(other) = seen.insert(edge, piece) {
                    panic!("pieces {other} and {piece} both lie to the left of {edge:?}");
                }
            }
        }
    }

    #[test]
    fn kerbs_stand_as_high_as_kerbs_do() {
        let down = |k: u16| POINTS[k as usize].2;
        for (kind, ring, _) in &PIECES {
            match kind {
                Kind::Tarmac | Kind::Buff => assert!(ring.iter().all(|&k| down(k) == 11), "a road isn't a kerb's height down"),
                Kind::Footway | Kind::Pavers | Kind::Flags | Kind::Yard | Kind::Grass => assert!(ring.iter().all(|&k| down(k) == 0), "{kind:?} isn't at the lie of the land"),
                _ => {}
            }
        }
    }

    /// All the pieces, and what's under the buildings.
    fn paved() -> Works {
        let mut works = Works::default();
        (0..PIECES.len()).for_each(|piece| lay_piece(&mut works, piece));
        OUTLINES.iter().for_each(|outline| beneath(&mut works, outline));
        LAWNS.iter().for_each(|outline| lawn(&mut works, outline));
        works
    }

    /// Everywhere there's nothing underfoot that can be walked to from the middle of the High Street, 25 cm at a time: along the
    /// pavements, over the yards and in at the shops' doors.
    fn holes() -> Vec<(f32, f32)> {
        const STEP: f32 = 0.25;
        let mut solids = paved().solids();
        solids.extend(OUTLINES.iter().flat_map(|outline| building(outline).solids()));
        let mut by_metre: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (k, body) in solids.iter().enumerate() {
            let (low, high) = body.aabb();
            for x in low.x.floor() as i32..=high.x.floor() as i32 {
                for z in low.z.floor() as i32..=high.z.floor() as i32 {
                    by_metre.entry((x, z)).or_default().push(k);
                }
            }
        }
        let filled = |at: Vec3| {
            by_metre.get(&(at.x.floor() as i32, at.z.floor() as i32)).is_some_and(|near| {
                near.iter().any(|&k| {
                    let Shape::Hull(hull) = &solids[k].shape else { return false };
                    let p = solids[k].rotation.inverse() * (at - solids[k].position);
                    hull.faces.iter().all(|face| face.normal.dot(p) <= face.offset + 0.002)
                })
            })
        };
        let place = |(i, j): (i32, i32)| (i as f32 * STEP + 0.013, j as f32 * STEP + 0.017);
        let open = |at: (i32, i32)| {
            let (x, z) = place(at);
            let (cx, cz) = ((x - FIRST.0) / CELL, (z - FIRST.1) / CELL);
            // the shop and its car park are `walls`' and `carpark`'s, and what's past the edge is `rest`'s
            let shop = x > -46.0 && x < 74.5 && z > -46.5 && z < 60.0 || inside(&super::super::walls::HALL, (x, z));
            if shop || cx < 0.0 || cz < 0.0 || cx >= (NODES.0 - 1) as f32 || cz >= (NODES.1 - 1) as f32 || LAID[cz as usize] >> cx as usize & 1 == 0 {
                return false;
            }
            let lie = surface(x, z);
            [0.45, 0.95, 1.5].iter().all(|&up| [(0.0, 0.0), (0.2, 0.0), (-0.2, 0.0), (0.0, 0.2), (0.0, -0.2)].iter().all(|side| !filled(Vec3::new(x + side.0, lie + up, z + side.1))))
        };
        let start = ((150.0 / STEP) as i32, (12.0 / STEP) as i32);
        let mut seen = std::collections::HashSet::from([start]);
        let mut next = vec![start];
        let mut holes = Vec::new();
        while let Some(at) = next.pop() {
            let (x, z) = place(at);
            let lie = surface(x, z);
            // under a building it's cut level, and further down where the street outside climbs; and where the land's a hollow between
            // four nodes of the lattice, as over the way down to the station, two flat halves of a square miss it by a little
            let indoors = OUTLINES.iter().any(|outline| inside(outline.ring, (x, z)));
            if !(if indoors { -60 } else { -16 }..=6).any(|k| filled(Vec3::new(x, lie + 0.05 * k as f32, z))) {
                holes.push((x, z));
                continue;
            }
            for (i, j) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let to = (at.0 + i, at.1 + j);
                if !seen.contains(&to) && open(to) {
                    seen.insert(to);
                    next.push(to);
                }
            }
        }
        assert!(seen.len() > 100_000, "only {} places can be walked to", seen.len());
        holes.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        holes
    }

    #[test]
    fn nobody_falls_through_the_pavements() {
        let holes = holes();
        assert!(holes.is_empty(), "there's nothing under {} places, among them {:?}", holes.len(), holes.iter().step_by(holes.len() / 60 + 1).collect::<Vec<_>>());
    }

    #[test]
    fn the_ground_is_solid_where_its_seen_to_be() {
        for (piece, (kind, ring, _)) in PIECES.iter().enumerate() {
            // three centimetres of kerb isn't to be stood on by itself
            if twice_area(ring).abs() < 4000 {
                continue;
            }
            let top: Vec<Vec3> = ring.iter().map(|&k| { let (x, z, down) = POINTS[k as usize]; let (x, z) = (x as f32 * 0.01, z as f32 * 0.01); Vec3::new(x, surface(x, z) - down as f32 * 0.01, z) }).collect();
            let mut world = glengine::physics::World::new();
            let mut works = Works::default();
            for flat in flats(&top) {
                works.laid(&flat, DEEP, MeshData::default(), kind.hold(), of(*kind));
            }
            works.solids().into_iter().for_each(|body| { world.add_body(body); });
            world.refresh_rays();
            let middle = top.iter().sum::<Vec3>() / top.len() as f32;
            let (low, high) = top.iter().fold((f32::MAX, f32::MIN), |(low, high), p| (low.min(p.y), high.max(p.y)));
            for corner in &top {
                let at = middle.lerp(*corner, 0.9);
                let hit = world.raycast(at.with_y(low + 3.0), Vec3::NEG_Y, 6.0).unwrap_or_else(|| panic!("piece {piece}, {kind:?}, isn't solid at {at}"));
                assert!(hit.point.y > low - 0.02 && hit.point.y < high + 0.02, "piece {piece}, {kind:?}, is {} up at {at}, and its corners from {low} to {high}", hit.point.y);
            }
        }
    }

    #[test]
    fn walkers_feel_ground_under_them_all_down_the_high_street() {
        let mut world = glengine::physics::World::new();
        let solids = paved().solids().into_iter().chain(OUTLINES.iter().flat_map(|outline| building(outline).solids()));
        solids.for_each(|body| { world.add_body(body); });
        world.refresh_rays();
        let mut wrong = Vec::new();
        for piece in PIECES.iter().filter(|(kind, ..)| !matches!(kind, Kind::Tarmac | Kind::Buff | Kind::Grass)) {
            let at: Vec<Vec2> = piece.1.iter().map(|&k| Vec2::new(POINTS[k as usize].0 as f32, POINTS[k as usize].1 as f32) * 0.01).collect();
            let middle = at.iter().sum::<Vec2>() / at.len() as f32;
            // the pavements and yards by the High Street, and a hand's breadth past the edges of each piece of them
            if !(100.0..370.0).contains(&middle.x) || !(-30.0..230.0).contains(&middle.y) {
                continue;
            }
            for (k, &a) in at.iter().enumerate() {
                let b = at[(k + 1) % at.len()];
                let steps = (a.distance(b) / 0.2) as usize + 1;
                for step in 0..=steps {
                    let edge = a.lerp(b, step as f32 / steps as f32);
                    for past in [-0.06, -0.02, 0.0, 0.02, 0.06] {
                        let p = edge + (edge - middle).normalize_or_zero() * past;
                        let (i, j) = (((p.x - FIRST.0) / CELL) as usize, ((p.y - FIRST.1) / CELL) as usize);
                        if i >= NODES.0 - 1 || j >= NODES.1 - 1 || LAID[j] >> i & 1 == 0 {
                            continue;
                        }
                        // as `puppet` does, from the knee to half a metre under the foot
                        let foot = Vec3::new(p.x, surface(p.x, p.y), p.y);
                        if world.raycast(foot + Vec3::Y * 0.45, Vec3::NEG_Y, 0.95).is_none() && !OUTLINES.iter().any(|outline| inside(outline.ring, (p.x, p.y))) {
                            wrong.push(foot);
                        }
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "nothing under {} of them: {:?}", wrong.len(), wrong.iter().step_by(wrong.len() / 40 + 1).collect::<Vec<_>>());
    }
}
