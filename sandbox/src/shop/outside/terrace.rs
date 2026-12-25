//! How a building in a street's put up: walls round its real outline with openings in them, floors, a roof cut to the outline out of
//! flat slopes, stacks, and what it's dressed with. What each one is, is in `high_street` and `landmarks`; its shops are `shopfronts`.

use super::ground::surface;
use super::outlines_data::Outline;
use super::scene::Frame;
use super::shopfronts::{self, Shop};
use super::windows::{self, arc, Bay, Head, Window};
use super::works::{askew, facing, paint, Facing, Sketch, Works};
use crate::shop::goods::ink;
use crate::shop::stuff::{self, Stuff};
use glengine::glam::{Vec2, Vec3};
use glengine::render::{Material, Surface};

/// How thick walls are, and how far into the ground they go.
pub const THICK: f32 = 0.3;
const FOOT: f32 = 0.7;

/// Something in the walls at the same height: how high its foot is over the pavement, and where along the wall their middles are, m.
#[derive(Clone, Copy, Debug)]
pub struct Row<'a> {
    pub up: f32,
    pub at: &'a [f32],
    pub what: What,
}

#[derive(Clone, Copy, Debug)]
pub enum What {
    Window(Window),
    Bay(Bay),
    /// A panelled door, shut, in an opening this wide and tall.
    Door { size: (f32, f32), color: u32, head: Head },
    /// A way through under an arch, this wide and tall and curved this much of its height, with doors at the back of it.
    Way { size: (f32, f32), rise: f32, stone: u32 },
}

/// What walls are dressed with. Heights are over the pavement.
#[derive(Clone, Copy, Debug)]
pub enum Dress<'a> {
    /// A band at `up`, `tall` and standing out by `proud`.
    Band { up: f32, tall: f32, proud: f32, stone: u32 },
    /// Mouldings stepping out as they go up, `tall` in all, with blocks or teeth under them if they're wanted this far apart.
    Cornice { up: f32, tall: f32, proud: f32, stone: u32, teeth: f32 },
    /// Stones up both ends, long and short, from this high.
    Quoins { from: f32, to: f32, stone: u32 },
    /// Flat piers from `from` to `to`, `wide` across, with their middles at `at`.
    Piers { from: f32, to: f32, wide: f32, proud: f32, stone: Facing, at: &'a [f32] },
    /// A flat panel of something else in the wall.
    Panel { u: [f32; 2], v: [f32; 2], proud: f32, facing: Facing },
    /// The wall going on up over its own top, with a coping.
    Raised { u: [f32; 2], from: f32, to: f32 },
    /// A gable over the wall, its ridge running back `deep`, with a window in it this big.
    Gable { u: [f32; 2], up: f32, rise: f32, deep: f32, facing: Facing, tiles: Tiles, light: (f32, f32) },
    /// The same of black and white work, with carved boards up its slopes and a drop at the point.
    Framed { u: [f32; 2], up: f32, rise: f32, deep: f32, tiles: Tiles, light: (f32, f32) },
    /// A gable that curves up in steps to a half round.
    Dutch { u: [f32; 2], up: f32, rise: f32, facing: Facing },
    /// A concrete canopy out over the pavement.
    Canopy { up: f32, out: f32, tall: f32 },
    /// Windows that stand out of the roof.
    Dormers { at: &'a [f32], up: f32, back: f32, size: (f32, f32), joinery: u32 },
    /// Turned balusters between two rails, with pedestals at `at` and urns on them if they're wanted.
    Balustrade { u: [f32; 2], up: f32, tall: f32, stone: u32, at: &'a [f32], urns: bool },
    /// Bands of stone across the piers at `at`.
    Striped { from: f32, to: f32, wide: f32, stone: u32, at: &'a [f32] },
    /// Black and white work: posts this far apart between rails, over plaster.
    Timbers { u: [f32; 2], v: [f32; 2], every: f32, color: u32 },
    /// A round of stone with a rim.
    Round { u: f32, up: f32, across: f32, stone: u32 },
    /// A clock in a drum, out on a bracket.
    Clock { u: f32, up: f32, color: u32 },
    /// A gutter along the top of the wall, on a board if there's one, in these colours.
    Gutter { up: f32, color: u32, board: Option<u32> },
    /// A pipe down from it.
    Pipe { at: f32, from: f32, to: f32, color: u32 },
    /// A boiler's flue.
    Flue { u: f32, up: f32 },
    /// Ivy over a stretch of the wall, up to about there.
    Ivy { u: [f32; 2], up: f32 },
    /// Words on the wall, their left end at `u`.
    Words { text: &'static str, u: f32, up: f32, tall: f32, hand: super::fascias::Hand, ink: u32 },
}

/// One side of a building that's on a street.
#[derive(Clone, Copy, Debug)]
pub struct Face<'a> {
    /// Which of the outline's sides it's on, and how much of that: from one place along it to another and one height to another, or
    /// all of it if they're nothing.
    pub side: usize,
    pub span: [f32; 2],
    pub rise: [f32; 2],
    /// How far it juts out over what's under it.
    pub jut: f32,
    pub wall: Facing,
    pub rows: &'a [Row<'a>],
    pub dress: &'a [Dress<'a>],
    /// From its left end on. The wall starts over them.
    pub shops: &'a [Shop],
    /// Whether its windows and doors are only drawn on it, with a wall behind them, which is a good deal less to put up.
    pub drawn: bool,
}

pub const BLANK: Face<'static> = Face { side: 0, span: [0.0, 0.0], rise: [0.0, 0.0], jut: 0.0, wall: Facing::Brick(0x7a4636), rows: &[], dress: &[], shops: &[], drawn: false };

#[derive(Clone, Copy, Debug)]
pub enum Roof<'a> {
    /// Flat, this far below the top of its walls.
    Lead(f32),
    /// Two slopes meeting at a ridge along the street, `up` over the walls' top, the back one coming down to it `deep` from the front.
    /// What's behind that is flat.
    Ridge { deep: f32, up: f32, tiles: Tiles },
    /// The same with its ends sloped too.
    Hipped { deep: f32, up: f32, tiles: Tiles },
    /// Steep slopes up `steep` within `back` of the first `sides` of the outline, and flat behind them.
    Mansard { steep: f32, back: f32, tiles: Tiles, sides: usize },
    /// Gables to the street, from each left end to right end along it, with ridges running back.
    Gables { ends: &'a [[f32; 2]], up: f32, deep: f32, tiles: Tiles },
}

#[derive(Clone, Copy, Debug)]
pub enum Tiles {
    Slate(u32),
    /// Small clay tiles.
    Clay(u32),
}

#[derive(Clone, Copy, Debug)]
pub struct House<'a> {
    /// OpenStreetMap's number for its outline.
    pub id: u32,
    /// How high its floors over the ground one are, over the pavement in front of it, and then the top of its walls.
    pub floors: &'a [f32],
    /// What it shows the streets.
    pub faces: &'a [Face<'a>],
    /// The rest of its walls.
    pub back: Facing,
    pub roof: Roof<'a>,
    /// Chimneys: where along the front, how far back, and how high over the walls' top.
    pub stacks: &'a [(f32, f32, f32)],
}

/// Part of a roof: where it is, as the inner sides of lines on the plan (a·u + b·w + c > 0), and the planes over it, of which it's
/// the lowest at every place (a·u + b·w + c again).
struct Slope {
    over: Vec<[f32; 3]>,
    planes: Vec<[f32; 3]>,
}

/// Where a front stands: its wall's space with `v` up from the pavement at its middle.
pub fn front(outline: &Outline, side: usize) -> (Frame, f32) {
    let (a, b) = (outline.ring[side], outline.ring[(side + 1) % outline.ring.len()]);
    let (p, q) = (outline.ring[0], outline.ring[1]);
    (facing(a, b, surface(0.5 * (p.0 + q.0), 0.5 * (p.1 + q.1))), (b.0 - a.0).hypot(b.1 - a.1))
}

pub fn raise(works: &mut Works, outline: &Outline, house: &House) {
    let top = *house.floors.last().unwrap();
    let (main, _) = front(outline, 0);
    let foot = outline.ring.iter().map(|p| surface(p.0, p.1)).fold(f32::MAX, f32::min) - main.origin.y - FOOT;
    for side in 0..outline.ring.len() {
        let (frame, long) = front(outline, side);
        let mut shown = house.faces.iter().filter(|face| face.side == side).peekable();
        if shown.peek().is_none() {
            plain_side(works, frame, long, [foot, top], house.back, outline.joined >> side & 1 == 1, house.floors);
        }
        for face in shown {
            let span = if face.span == [0.0, 0.0] { [0.0, long] } else { [face.span[0], face.span[1].min(long)] };
            let rise = if face.rise == [0.0, 0.0] { [foot, top] } else { [if face.rise[0] <= 0.0 { foot } else { face.rise[0] }, face.rise[1]] };
            let frame = Frame { origin: frame.origin + frame.along * span[0] + frame.out * face.jut, ..frame };
            if face.jut > 0.0 {
                let mut s = Sketch::new(frame);
                s.under([0.0, span[1] - span[0]], rise[0], [-face.jut, 0.0], face.wall.material());
                works.thing(frame, [0.0, span[1] - span[0]], [rise[0], rise[0] + 0.1], [-face.jut, -0.01], s, stuff::JOISTS);
            }
            if face.drawn {
                drawn_side(works, frame, span[1] - span[0], rise, face);
                continue;
            }
            street_side(works, frame, span[1] - span[0], rise, face, outline);
        }
    }
    // the ground floor lies under the lowest shop's own, and the rest are joists and boards
    let shops_foot = house.faces.iter().any(|face| !face.shops.is_empty());
    let level = if shops_foot { foot + FOOT - 0.42 } else { 0.0 };
    slabs(works, main, outline, [foot, level], Facing::Smooth(0x77736c).material(), stuff::TARMAC);
    for &up in &house.floors[..house.floors.len() - 1] {
        slabs(works, main, outline, [up - 0.25, up], Material::new(Vec3::new(0.22, 0.15, 0.09), 0.8, 0.0, Surface::Wood), stuff::JOISTS);
    }
    roof(works, main, outline, house);
    for &(u, back, up) in house.stacks {
        stack(works, main, u, -back, [top - 0.4, top + up], house.back);
    }
}

/// The parts of an outline as slabs, their tops and bottoms at `v`.
fn slabs(works: &mut Works, frame: Frame, outline: &Outline, v: [f32; 2], material: Material, stuff: Stuff) {
    if v[1] - v[0] < 0.01 {
        return;
    }
    for part in outline.parts {
        let ring: Vec<[f32; 2]> = part.iter().map(|&k| within(frame, outline.ring[k as usize])).collect();
        prism(works, frame, &ring, v, material, stuff);
    }
}

/// Where a point on the map is in a wall's space.
pub fn within(frame: Frame, p: (f32, f32)) -> [f32; 2] {
    let d = Vec3::new(p.0 - frame.origin.x, 0.0, p.1 - frame.origin.z);
    [d.dot(frame.along), d.dot(frame.out)]
}

/// A flat convex slab, its corners as (u, w).
pub fn prism(works: &mut Works, frame: Frame, ring: &[[f32; 2]], v: [f32; 2], material: Material, stuff: Stuff) {
    let mut s = Sketch::new(frame);
    let level = |v: f32| -> Vec<[f32; 3]> { ring.iter().map(|&[u, w]| [u, v, w]).collect() };
    let mut upper = level(v[1]);
    let area: f32 = (0..ring.len()).map(|k| { let (a, b) = (ring[k], ring[(k + 1) % ring.len()]); a[0] * b[1] - b[0] * a[1] }).sum();
    // out of the wall's towards the viewer and along it's to the right, so what goes round one way on the plan goes the other from above
    if area > 0.0 {
        upper.reverse();
    }
    s.face(&upper, material);
    let mut lower: Vec<[f32; 3]> = upper.iter().map(|&[u, _, w]| [u, v[0], w]).collect();
    lower.reverse();
    s.face(&lower, material);
    let points: Vec<Vec3> = ring.iter().flat_map(|&[u, w]| [frame.at(u, v[0], w), frame.at(u, v[1], w)]).collect();
    works.convex(&points, s.mesh, stuff);
}

/// How far the face of one piece of a wall is drawn over the next, m. Two that only meet have corners in different places along the join,
/// and what's behind them showed through it as a dotted line.
const SEAM: f32 = 0.004;

/// A piece of wall from `u` and `v`, its two faces drawn and nothing else: what's round a window is the window's.
pub fn wall(works: &mut Works, frame: Frame, u: [f32; 2], v: [f32; 2], facing: Facing) {
    piece(works, frame, u, v, (u, v), facing);
}

/// One of the pieces a wall that goes from `whole.0` and `whole.1` is in. Something always stands on the top of it.
fn piece(works: &mut Works, frame: Frame, u: [f32; 2], v: [f32; 2], whole: Opening, facing: Facing) {
    if u[1] - u[0] < 0.02 || v[1] - v[0] < 0.02 {
        return;
    }
    let mut s = Sketch::new(frame);
    let over = |[a, b]: [f32; 2], [from, to]: [f32; 2]| [(a - SEAM).max(from), (b + SEAM).min(to)];
    s.front(over(u, whole.0), over(v, [whole.1[0], whole.1[1] + SEAM]), 0.0, facing.material());
    s.back(u, v, -THICK, Material::new(Vec3::splat(0.42), 0.95, 0.0, Surface::Plain));
    works.thing(frame, u, v, [-THICK, 0.0], s, facing.stuff());
}

/// Where an opening is in a wall, along it and up it.
type Opening = ([f32; 2], [f32; 2]);

/// A wall with openings in it, each as its `u` and its `v`: a storey at a time, a piece between one opening and the next.
pub fn pierced(works: &mut Works, frame: Frame, u: [f32; 2], v: [f32; 2], facing: Facing, openings: &[Opening]) {
    round_openings(u, v, openings, |part, high| piece(works, frame, part, high, (u, v), facing));
}

/// The pieces a wall's in round its openings, for whoever builds it of something else.
pub fn round_openings(u: [f32; 2], v: [f32; 2], openings: &[Opening], mut piece: impl FnMut([f32; 2], [f32; 2])) {
    let mut all = openings.to_vec();
    all.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
    // those that are beside one another belong to the same storey
    let mut storeys: Vec<([f32; 2], Vec<Opening>)> = Vec::new();
    for opening in all {
        match storeys.last_mut() {
            Some((span, inside)) if opening.1[0] < span[1] + 0.02 => {
                span[1] = span[1].max(opening.1[1]);
                inside.push(opening);
            }
            _ => storeys.push((opening.1, vec![opening])),
        }
    }
    let mut from = v[0];
    for k in 0..storeys.len() {
        let to = storeys.get(k + 1).map_or(v[1], |next| 0.5 * (storeys[k].0[1] + next.0[0]));
        let mut inside = storeys[k].1.clone();
        inside.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
        let mut at = u[0];
        for (gap, height) in inside {
            piece([at, gap[0]], [from, to]);
            piece(gap, [from, height[0]]);
            piece(gap, [height[1], to]);
            at = gap[1];
        }
        piece([at, u[1]], [from, to]);
        from = to;
    }
    if storeys.is_empty() {
        piece(u, v);
    }
}

fn street_side(works: &mut Works, frame: Frame, long: f32, v: [f32; 2], face: &Face, outline: &Outline) {
    let over = shopfronts::over(face.shops);
    let foot = if face.shops.is_empty() { v[0] } else { over };
    let mut openings = Vec::new();
    for row in face.rows {
        for &u in row.at {
            match row.what {
                What::Window(window) => {
                    let (wide, tall) = window.size;
                    openings.push(([u - 0.5 * wide, u + 0.5 * wide], [row.up, row.up + tall]));
                    windows::window(works, frame, u, row.up, &window, face.wall.material());
                }
                What::Bay(bay) => windows::bay(works, frame, u, row.up, &bay),
                What::Door { size: (wide, tall), color, head } => {
                    let at = frame.at(u, 0.0, 0.0);
                    let floor = surface(at.x, at.z) - frame.origin.y + 0.05;
                    openings.push(([u - 0.5 * wide, u + 0.5 * wide], [floor, floor + tall]));
                    windows::door(works, frame, u, floor, (wide, tall), color, head, face.wall.material());
                }
                What::Way { size: (wide, tall), rise, stone } => {
                    let at = frame.at(u, 0.0, 0.0);
                    let floor = surface(at.x, at.z) - frame.origin.y + 0.02;
                    openings.push(([u - 0.5 * wide, u + 0.5 * wide], [v[0] + 0.01, floor + tall]));
                    way(works, frame, u, [v[0], floor, floor + tall], (wide, rise), face.wall, stone);
                }
            }
        }
    }
    pierced(works, frame, [0.0, long], [foot, v[1]], face.wall, &openings);
    dress(works, frame, long, face.wall, face.dress);
    if over > 0.0 && long > 4.0 && v[1] - over > 2.0 {
        fixings(works, frame, long, [over, v[1]], &openings);
    }
    shopfronts::row(works, frame, long, face, v[0], outline);
}

/// Leaves over `u` of a wall up to about `up`, thinning out at the top, but only those between the ends of `piece`.
fn ivy(s: &mut Sketch, u: [f32; 2], piece: [f32; 2], up: f32) {
    let mut rng = glengine::physics::Rng::new((up * 977.0) as u64 + 3);
    let count = ((u[1] - u[0]) * up * 42.0) as usize;
    for _ in 0..count.min(1500) {
        let (at, high) = (rng.range(u[0], u[1]), rng.f32());
        // it goes up in fingers, and its edges are ragged
        let finger = up * (0.62 + 0.38 * (at * 2.3).sin().abs()) * (1.0 - 0.5 * (2.0 * (at - u[0]) / (u[1] - u[0]) - 1.0).abs().powi(4));
        let (v, out) = (finger * high.powf(0.8), rng.range(0.02, 0.14));
        let (wide, shade) = (rng.range(0.06, 0.13), rng.range(0.55, 1.8));
        let leaf = Material::new(Vec3::new(0.022, 0.05, 0.016) * shade, 0.55, 0.0, Surface::Foliage);
        if at >= piece[0] && at < piece[1] {
            let (place, way) = (s.frame.at(at, v, out), (s.frame.out + Vec3::Y * 0.35).normalize());
            super::furniture::spray(&mut s.mesh, &mut rng, place, way, wide, leaf);
        }
    }
}

/// A wall with whatever's in it drawn on its face, in pieces that each have whole windows on them.
fn drawn_side(works: &mut Works, frame: Frame, long: f32, v: [f32; 2], face: &Face) {
    const EACH: f32 = 7.0;
    let mut taken: Vec<[f32; 2]> = Vec::new();
    for row in face.rows {
        let half = 0.1 + 0.5 * match row.what {
            What::Window(window) => window.size.0,
            What::Bay(bay) => bay.wide,
            What::Door { size, .. } | What::Way { size, .. } => size.0,
        };
        taken.extend(row.at.iter().map(|at| [at - half, at + half]));
    }
    // cut as near to even as it can be without going through anything
    let count = (long / EACH).ceil().max(1.0) as usize;
    let mut cuts = vec![0.0];
    for k in 1..count {
        let even = long * k as f32 / count as f32;
        let free = (0..30).flat_map(|n| [even + 0.1 * n as f32, even - 0.1 * n as f32]).find(|&at| at > cuts[cuts.len() - 1] + 0.5 && at < long - 0.5 && taken.iter().all(|gap| at < gap[0] || at > gap[1]));
        cuts.extend(free);
    }
    cuts.push(long);
    let within = |u: [f32; 2], at: f32| at >= u[0] && at < u[1];
    for pair in cuts.windows(2) {
        let u = [pair[0], pair[1]];
        let mut s = Sketch::new(frame);
        s.front(u, [v[0], v[1] + SEAM], 0.0, face.wall.material());
        s.back(u, v, -THICK, Material::new(Vec3::splat(0.42), 0.95, 0.0, Surface::Plain));
        for row in face.rows {
            for &at in row.at.iter().filter(|&&at| within(u, at)) {
                // the land may have risen over it on this side
                let place = frame.at(at, 0.0, 0.0);
                if !matches!(row.what, What::Door { .. }) && row.up < surface(place.x, place.z) - frame.origin.y + 0.3 {
                    continue;
                }
                match row.what {
                    What::Window(window) if row.up > v[0] - 0.1 && row.up < v[1] => windows::drawn(&mut s, at, row.up, &window, face.wall.material()),
                    What::Bay(bay) if v[0] <= 0.0 => {
                        for &(sill, head) in bay.storeys {
                            windows::drawn(&mut s, at, row.up + sill, &Window { size: (0.8 * bay.wide, head - sill), glazing: bay.glazing, joinery: bay.joinery, head: Head::Plain, sill: None }, face.wall.material());
                        }
                    }
                    What::Door { size: (wide, tall), color, .. } | What::Way { size: (wide, tall), stone: color, .. } if v[0] <= 0.0 => {
                        let place = frame.at(at, 0.0, 0.0);
                        let floor = surface(place.x, place.z) - frame.origin.y + 0.05;
                        s.front([at - 0.5 * wide, at + 0.5 * wide], [floor, floor + tall], 0.012, paint(0xe9e7df).material());
                        s.boxed([at - 0.5 * wide + 0.07, at + 0.5 * wide - 0.07], [floor + 0.02, floor + tall - 0.07], [0.0, 0.03], paint(color).material());
                    }
                    _ => {}
                }
            }
        }
        for dress in face.dress {
            let mut boxed = |over: [f32; 2], v: [f32; 2], proud: f32, material: Material| {
                let over = [over[0].max(u[0]), over[1].min(u[1])];
                if over[1] - over[0] > 0.02 {
                    s.boxed(over, v, [0.0, proud], material);
                }
            };
            match *dress {
                Dress::Band { up, tall, proud, stone } => boxed([0.0, long], [up, up + tall], proud, Facing::Smooth(stone).material()),
                Dress::Panel { u, v, proud, facing } => boxed(u, v, proud, facing.material()),
                Dress::Gutter { up, color, board } => {
                    if let Some(board) = board {
                        boxed([0.0, long], [up - 0.2, up], 0.03, paint(board).material());
                    }
                    boxed([0.0, long], [up - 0.08, up + 0.02], 0.13, paint(color).material());
                }
                Dress::Flue { u, up } => boxed([u - 0.06, u + 0.06], [up, up + 0.12], 0.17, paint(0xd8d8d4).material()),
                Dress::Ivy { u: over, up } if v[0] <= 0.0 => ivy(&mut s, over, u, up),
                Dress::Pipe { at, from, to, color } => boxed([at - 0.035, at + 0.035], [from, to - 0.08], 0.09, paint(color).material()),
                _ => {}
            }
        }
        works.thing(frame, u, v, [-THICK, 0.0], s, face.wall.stuff());
    }
}

/// What gets fixed to a front over the years: the pipe down from the gutter, and an alarm's box.
fn fixings(works: &mut Works, frame: Frame, long: f32, v: [f32; 2], openings: &[Opening]) {
    let pick = |salt: f32| windows::chance(frame.origin, salt);
    let clear = |u: [f32; 2]| openings.iter().all(|(gap, _)| gap[1] + 0.12 < u[0] || gap[0] - 0.12 > u[1]);
    let u = if pick(31.0) < 0.5 { 0.16 } else { long - 0.16 };
    if clear([u - 0.12, u + 0.12]) {
        let iron = paint([0x1d1e20, 0x1d1e20, 0xd9d5c9, 0x4a4038][(pick(32.0) * 4.0) as usize % 4]).material();
        let mut s = Sketch::new(frame);
        s.post((u, 0.07), [v[0], v[1] - 0.45], [0.036, 0.036], 7, iron);
        s.boxed([u - 0.1, u + 0.1], [v[1] - 0.47, v[1] - 0.24], [0.0, 0.17], iron);
        let mut up = v[0] + 0.9;
        while up < v[1] - 0.8 {
            s.boxed([u - 0.055, u + 0.055], [up, up + 0.05], [0.0, 0.115], iron);
            up += 1.8;
        }
        works.thing(frame, [u - 0.036, u + 0.036], [v[0], v[1] - 0.45], [0.03, 0.11], s, stuff::RAILING);
    }
    let at = if pick(33.0) < 0.5 { 0.5 } else { long - 0.5 };
    if pick(34.0) < 0.6 && clear([at - 0.16, at + 0.16]) {
        let up = v[0] + 0.35 + 0.8 * pick(35.0);
        let color = paint([0xe9e7e0, 0xe2b81e, 0x2458a8, 0xe9e7e0][(pick(36.0) * 4.0) as usize % 4]).material();
        works.block(frame, [at - 0.14, at + 0.14], [up, up + 0.24], [0.0, 0.08], color, stuff::SIGN);
    }
}

/// A wall nobody sees from the front, with a window here and there if it isn't up against next door.
fn plain_side(works: &mut Works, frame: Frame, long: f32, v: [f32; 2], facing: Facing, joined: bool, floors: &[f32]) {
    let pieces = (long / 7.0).ceil().max(1.0) as usize;
    for k in 0..pieces {
        let u = [long * k as f32 / pieces as f32, long * (k + 1) as f32 / pieces as f32];
        let mut s = Sketch::new(frame);
        s.front(u, [v[0], v[1] + SEAM], 0.0, facing.material());
        s.back(u, v, -THICK, Material::new(Vec3::splat(0.42), 0.95, 0.0, Surface::Plain));
        if !joined && u[1] - u[0] > 3.0 {
            let middle = 0.5 * (u[0] + u[1]);
            for (n, &up) in floors[..floors.len() - 1].iter().enumerate() {
                if up + 2.3 < v[1] && windows::chance(frame.at(middle, up, 0.0), 5.0) < 0.75 {
                    let (sill, tall) = (up + 0.8, if n == 0 { 1.4 } else { 1.2 });
                    let opening = [middle - 0.5, middle + 0.5];
                    windows::glazing(&mut s, opening, [sill, sill + tall], 0.012, windows::Glazing::Sash(2, 1), paint(0xe4e2da));
                    s.front([opening[0] - 0.08, opening[1] + 0.08], [sill - 0.1, sill], 0.03, Facing::Smooth(0xa8a090).material());
                }
            }
        }
        works.thing(frame, u, v, [-THICK, 0.0], s, facing.stuff());
    }
}

/// A flattened arch with a passage behind it.
fn way(works: &mut Works, frame: Frame, u: f32, [foot, floor, top]: [f32; 3], (wide, rise): (f32, f32), wall: Facing, stone: u32) {
    let (left, right) = (u - 0.5 * wide, u + 0.5 * wide);
    let curve: Vec<(f32, f32)> = arc(0.0, 0.0, 1.0, 12).into_iter().map(|(x, y)| (u + 0.5 * wide * x, top - rise + rise * y)).collect();
    let (brick, white) = (wall.material(), Facing::Smooth(stone).material());
    let mut s = Sketch::new(frame);
    for pair in curve.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        s.face(&[[a.0, a.1, 0.0], [a.0, top, 0.0], [b.0, top, 0.0], [b.0, b.1, 0.0]], brick);
        s.face(&[[b.0, b.1, -THICK], [a.0, a.1, -THICK], [a.0, a.1, 0.0], [b.0, b.1, 0.0]], white);
        // blocks round it
        let out = |p: (f32, f32)| {
            let away = Vec2::new((p.0 - u) / (wide * wide), (p.1 - top + rise) / (4.0 * rise * rise)).normalize_or(Vec2::Y) * 0.35;
            (p.0 + away.x, p.1 + away.y)
        };
        let (c, d) = (out(b), out(a));
        s.face(&[[a.0, a.1, 0.04], [d.0, d.1, 0.04], [c.0, c.1, 0.04], [b.0, b.1, 0.04]], white);
    }
    for (at, on) in [(left, true), (right, false)] {
        s.side(at, [floor, top - rise], [-THICK, 0.0], on, white);
        let mut v = floor;
        let mut wide = false;
        while v + 0.3 < top - rise + 0.1 {
            let reach = if wide { 0.42 } else { 0.28 };
            s.boxed(if on { [at - reach, at] } else { [at, at + reach] }, [v + 0.01, v + 0.29], [0.0, 0.04], white);
            v += 0.3;
            wide = !wide;
        }
    }
    works.thing(frame, [left, right], [top - 0.12, top], [-THICK, 0.0], s, wall.stuff());
    let deep = 7.0;
    works.block(frame, [left, right], [foot, floor], [-deep, 0.0], Facing::Smooth(0x77726a).material(), stuff::TARMAC);
    let plaster = Facing::Render(0xcfc8b8).material();
    works.block(frame, [left, right], [top, top + 0.08], [-deep, -THICK], plaster, stuff::BOARD);
    for (a, b) in [((left, -THICK), (left, -deep)), ((left, -deep), (right, -deep)), ((right, -deep), (right, -THICK))] {
        let side = askew(frame, a, b);
        let long = (b.0 - a.0).hypot(b.1 - a.1);
        let mut s = Sketch::new(side);
        s.front([0.0, long], [floor, top], 0.0, plaster);
        if a.1 == b.1 {
            windows::glazing(&mut s, [0.2, long - 0.2], [floor, floor + 2.4], 0.02, windows::Glazing::Lights(3, 0.2), paint(0x2f3a34));
        }
        works.thing(side, [0.0, long], [floor, top], [-0.06, 0.0], s, stuff::BOARD);
    }
}

/// Quarter curves in from each side to a step, and a half circle on that, edged in black.
fn dutch(works: &mut Works, frame: Frame, u: [f32; 2], up: f32, rise: f32, facing: Facing) {
    let (middle, half) = (0.5 * (u[0] + u[1]), 0.5 * (u[1] - u[0]));
    let round = 0.52 * half;
    let shoulder = up + rise - round;
    let step = shoulder - 0.15;
    let side = |k: usize| {
        let a = std::f32::consts::FRAC_PI_2 * k as f32 / 5.0;
        ((half - round - 0.12) * a.sin(), step - (step - up - 0.25) * a.cos())
    };
    let mut edge: Vec<(f32, f32)> = (0..=5).map(side).map(|(x, v)| (u[1] - x, v)).collect();
    edge.push((middle + round, step));
    edge.extend(arc(middle, shoulder, round, 12));
    edge.push((middle - round, step));
    edge.extend((0..=5).rev().map(side).map(|(x, v)| (u[0] + x, v)));
    let (wall, black) = (facing.material(), paint(0x1c1d20).material());
    let mut s = Sketch::new(frame);
    for pair in edge.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        // it isn't convex, so it's drawn in strips from the bottom up to its edge
        if a.0 - b.0 > 0.002 {
            s.face(&[[b.0, up, 0.0], [a.0, up, 0.0], [a.0, a.1, 0.0], [b.0, b.1, 0.0]], wall);
            s.face(&[[a.0, up, -THICK], [b.0, up, -THICK], [b.0, b.1, -THICK], [a.0, a.1, -THICK]], wall);
        }
        s.face(&[[a.0, a.1, 0.05], [a.0, a.1, -THICK], [b.0, b.1, -THICK], [b.0, b.1, 0.05]], black);
        let inward = Vec2::new(b.0 - a.0, b.1 - a.1).normalize_or_zero().perp() * 0.07;
        s.face(&[[a.0, a.1, 0.05], [b.0, b.1, 0.05], [b.0 + inward.x, b.1 + inward.y, 0.05], [a.0 + inward.x, a.1 + inward.y, 0.05]], black);
    }
    works.thing(frame, [u[0] + 0.15 * half, u[1] - 0.15 * half], [up, shoulder], [-THICK, 0.0], s, facing.stuff());
}

/// A house front's gable, its slopes and the window in it.
#[allow(clippy::too_many_arguments)]
pub fn gable(works: &mut Works, frame: Frame, u: [f32; 2], up: f32, rise: f32, deep: f32, facing: Facing, tiles: Tiles, light: (f32, f32)) {
    let middle = 0.5 * (u[0] + u[1]);
    let slope = rise / (middle - u[0]);
    let mut s = Sketch::new(frame);
    s.face(&[[u[0], up, 0.03], [u[1], up, 0.03], [middle, up + rise, 0.03]], facing.material());
    for (corners, plane) in [
        ([[u[0], up, -deep], [u[0], up, 0.1], [middle, up + rise, 0.1], [middle, up + rise, -deep]], [slope, 0.0, 0.0]),
        ([[middle, up + rise, -deep], [middle, up + rise, 0.1], [u[1], up, 0.1], [u[1], up, -deep]], [-slope, 0.0, 0.0]),
    ] {
        let mut roof = Sketch::new(frame);
        roof.face(&corners, tiles.material());
        tiled(&mut roof, plane, Some(tiles));
        s.append(roof);
    }
    let coping = Facing::Smooth(0xcfc8b6).material();
    let edge = 0.14 * (1.0 + slope * slope).sqrt();
    s.cut_out(&[(u[0] - 0.05, up - edge), (middle, up + rise - edge), (middle, up + rise + 0.05), (u[0] - 0.05, up + 0.03)], 0.03, 0.1, coping);
    s.cut_out(&[(middle, up + rise - edge), (u[1] + 0.05, up - edge), (u[1] + 0.05, up + 0.03), (middle, up + rise + 0.05)], 0.03, 0.1, coping);
    if light.0 > 0.0 {
        let (half, sill) = (0.5 * light.0, up + 0.12 * rise);
        windows::glazing(&mut s, [middle - half, middle + half], [sill, sill + light.1], 0.045, windows::Glazing::Lights(if light.0 > 1.0 { 2 } else { 1 }, 0.0), paint(0xe9e7df));
        s.boxed([middle - half - 0.08, middle + half + 0.08], [sill - 0.09, sill], [0.03, 0.1], coping);
    }
    let points: Vec<Vec3> = [(u[0], up), (u[1], up), (middle, up + rise)].iter().flat_map(|&(x, y)| [frame.at(x, y, 0.03), frame.at(x, y, -deep)]).collect();
    works.convex(&points, s.mesh, facing.stuff());
}

pub fn dress(works: &mut Works, frame: Frame, long: f32, wall_of: Facing, dress: &[Dress]) {
    for dress in dress {
        let mut s = Sketch::new(frame);
        match *dress {
            Dress::Band { up, tall, proud, stone } => {
                let material = Facing::Smooth(stone).material();
                s.boxed([0.0, long], [up, up + tall], [0.0, proud], material);
                works.thing(frame, [0.0, long], [up, up + tall], [0.0, proud.max(0.03)], s, stuff::MOULDING);
            }
            Dress::Cornice { up, tall, proud, stone, teeth } => {
                let material = Facing::Smooth(stone).material();
                for (k, (low, high, out)) in [(0.0, 0.3, 0.35), (0.3, 0.7, 0.75), (0.7, 1.0, 1.0)].into_iter().enumerate() {
                    let over = if k == 2 { 0.0 } else { 0.001 };
                    s.boxed([-over, long + over], [up + low * tall, up + high * tall], [0.0, out * proud], material);
                }
                if teeth > 0.0 {
                    let count = (long / teeth) as usize;
                    for k in 0..count {
                        let at = long * (k as f32 + 0.5) / count as f32;
                        s.boxed([at - 0.25 * teeth, at + 0.25 * teeth], [up - 0.28 * tall, up], [0.0, 0.7 * proud], material);
                    }
                }
                works.thing(frame, [0.0, long], [up, up + tall], [0.0, proud], s, stuff::MOULDING);
            }
            Dress::Quoins { from, to, stone } => {
                let material = Facing::Smooth(stone).material();
                let tall = 0.3;
                let count = ((to - from) / tall) as usize;
                for end in [false, true] {
                    let mut s = Sketch::new(frame);
                    for k in 0..count {
                        let wide = if k % 2 == 0 { 0.52 } else { 0.32 };
                        let u = if end { [long - wide, long] } else { [0.0, wide] };
                        let v = from + tall * k as f32;
                        s.boxed(u, [v + 0.012, v + tall - 0.012], [0.0, 0.035], material);
                    }
                    let u = if end { [long - 0.4, long] } else { [0.0, 0.4] };
                    works.thing(frame, u, [from, to], [0.0, 0.035], s, stuff::MOULDING);
                }
            }
            Dress::Piers { from, to, wide, proud, stone, at } => {
                for &u in at {
                    let mut s = Sketch::new(frame);
                    let across = [u - 0.5 * wide, u + 0.5 * wide];
                    s.boxed(across, [from, to], [0.0, proud], stone.material());
                    works.thing(frame, across, [from, to], [0.0, proud], s, stone.stuff());
                }
            }
            Dress::Panel { u, v, proud, facing } => {
                s.boxed(u, v, [0.0, proud], facing.material());
                works.thing(frame, u, v, [0.0, proud.max(0.02)], s, facing.stuff());
            }
            Dress::Raised { u, from, to } => {
                wall(works, frame, u, [from, to], wall_of);
                s.all_round([u[0] - 0.04, u[1] + 0.04], [to, to + 0.09], [-THICK - 0.05, 0.05], Facing::Smooth(0x9d978a).material());
                works.thing(frame, u, [to, to + 0.09], [-THICK, 0.05], s, stuff::MOULDING);
            }
            Dress::Gable { u, up, rise, deep, facing, tiles, light } => gable(works, frame, u, up, rise, deep, facing, tiles, light),
            Dress::Framed { u, up, rise, deep, tiles, light } => {
                gable(works, frame, u, up, rise, deep, Facing::Render(0xf0eee6), tiles, light);
                let oak = Material::new(ink(0x1c1b1c) * 0.8, 0.75, 0.0, Surface::Wood);
                let middle = 0.5 * (u[0] + u[1]);
                let slope = rise / (middle - u[0]);
                let count = ((u[1] - u[0]) / 0.75) as usize;
                for k in 1..count {
                    let x = u[0] + (u[1] - u[0]) * k as f32 / count as f32;
                    let top = up + slope * (middle - u[0] - (x - middle).abs()) - 0.2;
                    let clear = light.0 == 0.0 || (x - middle).abs() > 0.5 * light.0 + 0.05;
                    let from = if clear { up } else { up + 0.12 * rise + light.1 };
                    s.boxed([x - 0.06, x + 0.06], [from, top], [0.03, 0.065], oak);
                }
                s.boxed(u, [up - 0.05, up + 0.14], [0.03, 0.12], oak);
                let edge = 0.3 * (1.0 + slope * slope).sqrt();
                s.cut_out(&[(u[0] - 0.12, up - edge), (middle, up + rise - edge), (middle, up + rise + 0.06), (u[0] - 0.12, up)], 0.13, 0.07, oak);
                s.cut_out(&[(middle, up + rise - edge), (u[1] + 0.12, up - edge), (u[1] + 0.12, up), (middle, up + rise + 0.06)], 0.13, 0.07, oak);
                s.boxed([middle - 0.05, middle + 0.05], [up + rise - 1.0, up + rise + 0.05], [0.13, 0.25], oak);
                works.thing(frame, u, [up - 0.05, up + 0.14], [0.03, 0.12], s, stuff::TIMBER);
            }
            Dress::Dutch { u, up, rise, facing } => dutch(works, frame, u, up, rise, facing),
            Dress::Gutter { up, color, board } => {
                if let Some(board) = board {
                    s.boxed([0.0, long], [up - 0.2, up], [0.0, 0.03], paint(board).material());
                }
                s.boxed([0.0, long], [up - 0.08, up + 0.02], [0.0, 0.13], paint(color).material());
                works.thing(frame, [0.0, long], [up - 0.2, up + 0.02], [0.0, 0.13], s, stuff::RAILING);
            }
            Dress::Flue { u, up } => {
                s.boxed([u - 0.06, u + 0.06], [up, up + 0.12], [0.0, 0.17], paint(0xd8d8d4).material());
                works.thing(frame, [u - 0.06, u + 0.06], [up, up + 0.12], [0.0, 0.17], s, stuff::SIGN);
            }
            Dress::Ivy { u, up } => {
                ivy(&mut s, u, u, up);
                works.thing(frame, u, [0.0, 0.8 * up], [0.01, 0.12], s, stuff::CLOTH);
            }
            Dress::Pipe { at, from, to, color } => {
                let iron = paint(color).material();
                s.post((at, 0.07), [from, to - 0.08], [0.035, 0.035], 6, iron);
                s.boxed([at - 0.055, at + 0.055], [from + 1.6, from + 1.65], [0.0, 0.11], iron);
                works.thing(frame, [at - 0.035, at + 0.035], [from, to - 0.08], [0.03, 0.105], s, stuff::RAILING);
            }
            Dress::Canopy { up, out, tall } => {
                let white = Facing::Render(0xe9e9e4).material();
                s.boxed([0.0, long], [up, up + tall], [0.0, out], white);
                s.boxed([0.0, long], [up + 0.3 * tall, up + 0.42 * tall], [out, out + 0.012], paint(0x7fc4c0).material());
                let count = (long / 2.4) as usize;
                for k in 0..count {
                    let x = long * (k as f32 + 0.5) / count as f32;
                    s.under([x - 0.12, x + 0.12], up - 0.004, [0.55 * out - 0.12, 0.55 * out + 0.12], Material::new(Vec3::new(1.0, 0.95, 0.86), 0.5, 0.0, Surface::Lamp));
                }
                works.thing(frame, [0.0, long], [up, up + tall], [0.0, out], s, stuff::SLAB);
            }
            Dress::Dormers { at, up, back, size: (wide, tall), joinery } => {
                for &u in at {
                    let mut s = Sketch::new(frame);
                    let half = 0.5 * wide;
                    let span = [u - half - 0.12, u + half + 0.12];
                    let (white, lead) = (paint(joinery).material(), Material::new(Vec3::new(0.2, 0.205, 0.215), 0.6, 0.2, Surface::Plain));
                    let deep = back + 1.6;
                    s.front(span, [up, up + tall + 0.18], -back, white);
                    windows::glazing(&mut s, [u - half, u + half], [up + 0.1, up + 0.1 + tall], -back + 0.02, windows::Glazing::Sash(2, 1), paint(joinery));
                    s.side(span[0], [up, up + tall + 0.18], [-deep, -back], false, white);
                    s.side(span[1], [up, up + tall + 0.18], [-deep, -back], true, white);
                    s.boxed([span[0] - 0.08, span[1] + 0.08], [up + tall + 0.18, up + tall + 0.27], [-deep, -back + 0.1], lead);
                    works.thing(frame, span, [up, up + tall + 0.18], [-deep, -back], s, stuff::BOARD);
                }
            }
            Dress::Balustrade { u, up, tall, stone, at, urns } => {
                let material = Facing::Smooth(stone).material();
                let (low, high) = (up + 0.14 * tall, up + 0.86 * tall);
                s.all_round(u, [up, low], [-0.26, 0.02], material);
                s.all_round([u[0] - 0.03, u[1] + 0.03], [high, up + tall], [-0.28, 0.04], material);
                let count = ((u[1] - u[0]) / 0.24) as usize;
                for k in 0..count {
                    let x = u[0] + (u[1] - u[0]) * (k as f32 + 0.5) / count as f32;
                    if at.iter().all(|&p| (p - x).abs() > 0.24) {
                        let waist = low + 0.45 * (high - low);
                        s.post((x, -0.12), [low, waist], [0.05, 0.085], 6, material);
                        s.post((x, -0.12), [waist, high], [0.085, 0.045], 6, material);
                    }
                }
                for &x in at {
                    s.all_round([x - 0.2, x + 0.2], [up, up + tall + 0.06], [-0.3, 0.06], material);
                    if urns {
                        let y = up + tall + 0.06;
                        for (v, r) in [([y, y + 0.12], [0.13, 0.06]), ([y + 0.12, y + 0.42], [0.08, 0.2]), ([y + 0.42, y + 0.55], [0.2, 0.09]), ([y + 0.55, y + 0.7], [0.07, 0.02])] {
                            s.post((x, -0.12), v, r, 9, material);
                        }
                    }
                }
                works.thing(frame, u, [up, up + tall], [-0.26, 0.02], s, stuff::MOULDING);
            }
            Dress::Striped { from, to, wide, stone, at } => {
                for &u in at {
                    let mut s = Sketch::new(frame);
                    let across = [u - 0.5 * wide, u + 0.5 * wide];
                    let mut v = from;
                    while v + 0.15 < to {
                        s.boxed(across, [v, v + 0.15], [0.0, 0.025], Facing::Smooth(stone).material());
                        v += 0.42;
                    }
                    works.thing(frame, across, [from, to], [0.0, 0.025], s, stuff::MOULDING);
                }
            }
            Dress::Timbers { u, v, every, color } => {
                let oak = Material::new(ink(color) * 0.8, 0.75, 0.0, Surface::Wood);
                let beam = |s: &mut Sketch, u: [f32; 2], v: [f32; 2]| s.boxed(u, v, [0.0, 0.035], oak);
                beam(&mut s, u, [v[0], v[0] + 0.2]);
                beam(&mut s, u, [v[1] - 0.18, v[1]]);
                let posts = ((u[1] - u[0]) / every).round().max(1.0) as usize;
                for k in 0..=posts {
                    let x = (u[0] + (u[1] - u[0]) * k as f32 / posts as f32).clamp(u[0] + 0.08, u[1] - 0.08);
                    beam(&mut s, [x - 0.08, x + 0.08], [v[0] + 0.2, v[1] - 0.18]);
                }
                works.thing(frame, u, v, [0.0, 0.035], s, stuff::TIMBER);
            }
            Dress::Round { u, up, across, stone } => {
                let disc = |r: f32| -> Vec<(f32, f32)> { (0..18).map(|k| k as f32 * std::f32::consts::TAU / 18.0).map(|a| (u + r * a.cos(), up + r * a.sin())).collect() };
                s.cut_out(&disc(0.5 * across), 0.0, 0.05, Facing::Smooth(stone).material());
                s.cut_out(&disc(0.36 * across), 0.05, 0.03, Facing::Smooth(stone).material());
                works.thing(frame, [u - 0.4 * across, u + 0.4 * across], [up - 0.4 * across, up + 0.4 * across], [0.0, 0.05], s, stuff::MOULDING);
            }
            Dress::Clock { u, up, color } => {
                let (iron, out) = (paint(color).material(), 0.95);
                s.all_round([u - 0.03, u + 0.03], [up + 0.42, up + 0.48], [0.0, out], iron);
                for (a, b) in [((u + 0.14, out + 0.36), (u + 0.14, out - 0.36)), ((u - 0.14, out - 0.36), (u - 0.14, out + 0.36))] {
                    let mut side = Sketch::new(askew(frame, a, b));
                    super::landmarks::dial(&mut side, (0.36, up), 0.36, iron, 0.14);
                    s.append(side);
                }
                works.thing(frame, [u - 0.14, u + 0.14], [up - 0.36, up + 0.36], [out - 0.36, out + 0.36], s, stuff::SHEET);
            }
            Dress::Words { text, u, up, tall, hand, ink } => {
                let wide = super::fascias::write(&mut s, text, (u, up, 0.02), tall, hand, paint(ink).material(), 0.03);
                works.thing(frame, [u, u + wide], [up, up + tall], [0.0, 0.05], s, stuff::SIGN);
            }
        }
    }
}

/// A brick stack with a stepped-out top and a row of pots.
pub fn stack(works: &mut Works, frame: Frame, u: f32, w: f32, v: [f32; 2], facing: Facing) {
    let brick = facing.material();
    let (half, thick) = (0.62, 0.34);
    let mut s = Sketch::new(frame);
    s.all_round([u - half, u + half], [v[0], v[1] - 0.45], [w - thick, w + thick], brick);
    s.all_round([u - half - 0.06, u + half + 0.06], [v[1] - 0.45, v[1] - 0.12], [w - thick - 0.06, w + thick + 0.06], brick);
    s.all_round([u - half - 0.02, u + half + 0.02], [v[1] - 0.12, v[1]], [w - thick - 0.02, w + thick + 0.02], Facing::Smooth(0x8d8778).material());
    let clay = Material::new(ink(0xa65a3a) * 0.8, 0.9, 0.0, Surface::Plain);
    for k in 0..3 {
        s.post((u - 0.4 + 0.4 * k as f32, w), [v[1], v[1] + 0.42], [0.13, 0.105], 7, clay);
    }
    if windows::chance(frame.at(u, 0.0, w), 41.0) < 0.5 {
        // a television aerial strapped to it, all of them pointing at the same mast
        let metal = Material::new(Vec3::splat(0.32), 0.5, 0.6, Surface::Plain);
        let foot = frame.at(u + half + 0.04, v[1] - 0.9, w);
        let up = 2.4 + windows::chance(foot, 42.0);
        let mast = Vec3::new(-0.35, 0.0, -0.94);
        let line = |s: &mut Sketch, a: Vec3, b: Vec3, r: f32| s.mesh.append(&glengine::tube(a, b, r, r, 4, metal));
        line(&mut s, foot, foot + Vec3::Y * up, 0.018);
        let boom = foot + Vec3::Y * (up - 0.08);
        line(&mut s, boom - mast * 0.35, boom + mast * 0.75, 0.012);
        for k in 0..8 {
            let at = boom + mast * (0.7 - 0.13 * k as f32);
            let side = Vec3::new(-mast.z, 0.0, mast.x) * if k == 7 { 0.24 } else { 0.13 };
            line(&mut s, at - side, at + side, 0.006);
        }
    }
    works.thing(frame, [u - half, u + half], v, [w - thick, w + thick], s, facing.stuff());
}

/// The side of a line where `line` is over nothing, of a convex shape.
pub fn cut(ring: &[[f32; 2]], line: [f32; 3]) -> Vec<[f32; 2]> {
    let over = |p: [f32; 2]| line[0] * p[0] + line[1] * p[1] + line[2];
    let mut kept = Vec::with_capacity(ring.len() + 1);
    for (k, &a) in ring.iter().enumerate() {
        let b = ring[(k + 1) % ring.len()];
        let (da, db) = (over(a), over(b));
        if da >= 0.0 {
            kept.push(a);
        }
        if (da > 0.0) != (db > 0.0) && (da - db).abs() > 1e-6 {
            let t = da / (da - db);
            kept.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    kept.dedup_by(|a, b| Vec2::from(*a).distance(Vec2::from(*b)) < 0.005);
    if kept.len() > 1 && Vec2::from(kept[0]).distance(Vec2::from(*kept.last().unwrap())) < 0.005 {
        kept.pop();
    }
    kept
}

fn area(ring: &[[f32; 2]]) -> f32 {
    0.5 * (0..ring.len()).map(|k| { let (a, b) = (ring[k], ring[(k + 1) % ring.len()]); a[0] * b[1] - b[0] * a[1] }).sum::<f32>().abs()
}

fn roof(works: &mut Works, frame: Frame, outline: &Outline, house: &House) {
    let top = *house.floors.last().unwrap();
    let (p, q) = (outline.ring[0], outline.ring[1]);
    let long = (q.0 - p.0).hypot(q.1 - p.1);
    let lead = Material::new(Vec3::new(0.17, 0.175, 0.18), 0.85, 0.0, Surface::Stone);
    let everywhere = [0.0, 0.0, 1.0];
    let flat = |deep: f32| Slope { over: vec![[0.0, -1.0, -deep]], planes: vec![everywhere.map(|c| c * 0.02)] };
    let (tiles, down, slopes) = match house.roof {
        Roof::Lead(down) => (None, down, vec![Slope { over: vec![], planes: vec![[0.0, 0.0, 0.02]] }]),
        Roof::Ridge { deep, up, tiles } => {
            let rise = up / (0.5 * deep);
            (Some(tiles), 0.0, vec![Slope { over: vec![[0.0, 1.0, deep]], planes: vec![[0.0, -rise, 0.0], [0.0, rise, rise * deep]] }, flat(deep)])
        }
        Roof::Hipped { deep, up, tiles } => {
            let rise = up / (0.5 * deep);
            let planes = vec![[0.0, -rise, 0.0], [0.0, rise, rise * deep], [rise, 0.0, 0.0], [-rise, 0.0, rise * long]];
            (Some(tiles), 0.0, vec![Slope { over: vec![[0.0, 1.0, deep]], planes }, flat(deep)])
        }
        Roof::Mansard { steep, back, tiles, sides } => {
            let mut planes = vec![[0.0, 0.0, steep]];
            let rise = steep / back;
            for side in 0..sides {
                // each side's own slope, in the front's space
                let (a, b) = (within(frame, outline.ring[side]), within(frame, outline.ring[(side + 1) % outline.ring.len()]));
                let (du, dw) = (b[0] - a[0], b[1] - a[1]);
                let l = du.hypot(dw).max(0.01);
                let inward = [dw / l, -du / l];
                planes.push([rise * inward[0], rise * inward[1], -rise * (inward[0] * a[0] + inward[1] * a[1])]);
            }
            (Some(tiles), 0.0, vec![Slope { over: vec![], planes }])
        }
        Roof::Gables { ends, up, deep, tiles } => {
            let mut slopes: Vec<Slope> = ends
                .iter()
                .map(|&[a, b]| {
                    let rise = up / (0.5 * (b - a));
                    Slope { over: vec![[0.0, 1.0, deep], [1.0, 0.0, -a], [-1.0, 0.0, b]], planes: vec![[rise, 0.0, -rise * a], [-rise, 0.0, rise * b]] }
                })
                .collect();
            // what's between them and beside them, as at the back, is flat
            let mut at = -50.0;
            for &[a, b] in ends.iter().chain(&[[long + 50.0; 2]]) {
                if a - at > 0.05 {
                    slopes.push(Slope { over: vec![[0.0, 1.0, deep], [1.0, 0.0, -at], [-1.0, 0.0, a]], planes: vec![[0.0, 0.0, 0.02]] });
                }
                at = b;
            }
            slopes.push(flat(deep));
            (Some(tiles), 0.0, slopes)
        }
    };
    let wall = house.back;
    let sides: Vec<([f32; 2], [f32; 2], usize)> = (0..outline.ring.len()).map(|k| (within(frame, outline.ring[k]), within(frame, outline.ring[(k + 1) % outline.ring.len()]), k)).collect();
    let base = top - down;
    for part in outline.parts {
        let ring: Vec<[f32; 2]> = part.iter().map(|&k| within(frame, outline.ring[k as usize])).collect();
        for slope in &slopes {
            let here = slope.over.iter().fold(ring.clone(), |ring, &line| if ring.len() < 3 { ring } else { cut(&ring, line) });
            for (k, &plane) in slope.planes.iter().enumerate() {
                let mut piece = here.clone();
                for (j, &other) in slope.planes.iter().enumerate() {
                    if j != k && piece.len() >= 3 {
                        piece = cut(&piece, [other[0] - plane[0], other[1] - plane[1], other[2] - plane[2]]);
                    }
                }
                if piece.len() < 3 || area(&piece) < 0.03 {
                    continue;
                }
                let height = |p: [f32; 2]| base + plane[0] * p[0] + plane[1] * p[1] + plane[2];
                let mut s = Sketch::new(frame);
                let mut upper: Vec<[f32; 3]> = piece.iter().map(|&p| [p[0], height(p), p[1]]).collect();
                if (0..piece.len()).map(|k| { let (a, b) = (piece[k], piece[(k + 1) % piece.len()]); a[0] * b[1] - b[0] * a[1] }).sum::<f32>() > 0.0 {
                    upper.reverse();
                }
                let sloped = plane[0].hypot(plane[1]) > 0.01;
                let material = match tiles {
                    Some(tiles) if sloped => tiles.material(),
                    _ => lead,
                };
                s.face(&upper, material);
                if sloped {
                    tiled(&mut s, plane, tiles);
                }
                // the ends of it that are over the outline's own sides are walls
                for (n, a) in upper.iter().enumerate() {
                    let b = upper[(n + 1) % upper.len()];
                    let on = |p: &[f32; 3], (from, to, _): &([f32; 2], [f32; 2], usize)| {
                        let (d, e) = (Vec2::from(*to) - Vec2::from(*from), Vec2::new(p[0], p[2]) - Vec2::from(*from));
                        d.perp_dot(e).abs() / d.length() < 0.02
                    };
                    let Some(&(_, _, side)) = sides.iter().find(|side| on(a, side) && on(&b, side)) else { continue };
                    if a[1].max(b[1]) - base > 0.05 {
                        let facing = house.faces.iter().find(|face| face.side == side && (face.rise == [0.0, 0.0] || face.rise[1] >= top)).map_or(wall, |face| face.wall);
                        s.face(&[[a[0], base, a[2]], [b[0], base, b[2]], b, *a], facing.material());
                    }
                }
                let points: Vec<Vec3> = upper.iter().flat_map(|&[u, v, w]| [frame.at(u, v, w), frame.at(u, base - 0.22, w)]).collect();
                works.convex(&points, s.mesh, if sloped { stuff::TILED } else { stuff::JOISTS });
            }
        }
    }
    let mut s = Sketch::new(frame);
    match house.roof {
        // a coping along the top of the wall, on the streets and round the rest
        Roof::Lead(_) => {
            for side in 0..outline.ring.len() {
                let (frame, long) = front(outline, side);
                let mut s = Sketch::new(frame);
                let stone = if house.faces.iter().any(|face| face.side == side) { 0x9d978a } else { 0x7d7a74 };
                s.all_round([-0.04, long + 0.04], [top, top + 0.09], [-THICK - 0.05, 0.05], Facing::Smooth(stone).material());
                works.thing(frame, [0.0, long], [top, top + 0.09], [-THICK, 0.05], s, stuff::MOULDING);
            }
        }
        Roof::Ridge { .. } | Roof::Hipped { .. } => {
            // the gutter, and the eaves it's on
            s.boxed([-0.02, long + 0.02], [top - 0.05, top + 0.07], [0.0, 0.16], paint(0x1f2022).material());
            s.boxed([0.0, long], [top - 0.2, top - 0.05], [0.0, 0.06], paint(0xd9d6cc).material());
            works.thing(frame, [0.0, long], [top - 0.2, top + 0.07], [0.0, 0.14], s, stuff::MOULDING);
        }
        Roof::Mansard { .. } => {}
        Roof::Gables { ends, up, .. } => {
            for &[a, b] in ends {
                // boards up the slopes of each
                let middle = 0.5 * (a + b);
                let rise = up / (middle - a);
                let board = paint(0xe6e3da).material();
                let tall = 0.2 * (1.0 + rise * rise).sqrt();
                for (from, to) in [((a - 0.1, top - 0.1 * rise), (middle, top + up)), ((middle, top + up), (b + 0.1, top - 0.1 * rise))] {
                    s.cut_out(&[(from.0, from.1 - tall), (to.0, to.1 - tall), (to.0, to.1 + 0.06), (from.0, from.1 + 0.06)], 0.0, 0.12, board);
                }
            }
            let (a, b) = (ends[0][0], ends[ends.len() - 1][1]);
            works.thing(frame, [a, b], [top + 0.5 * up, top + 0.6 * up], [0.0, 0.1], s, stuff::MOULDING);
        }
    }
}

impl Tiles {
    pub fn material(self) -> Material {
        match self {
            Tiles::Slate(hex) => Material::new(ink(hex) * 0.75, 0.6, 0.0, Surface::Slate),
            Tiles::Clay(hex) => Material::new(ink(hex) * 0.75, 0.85, 0.0, Surface::Slate),
        }
    }

    /// How big one is beside `Surface::Slate`'s 300 by 200 mm.
    fn size(self) -> f32 {
        match self {
            Tiles::Slate(_) => 1.0,
            Tiles::Clay(_) => 0.55,
        }
    }
}

/// Lays the courses of what was just drawn across the slope of `plane`.
pub fn tiled(s: &mut Sketch, plane: [f32; 3], tiles: Option<Tiles>) {
    let size = tiles.map_or(1.0, Tiles::size);
    let climb = Vec2::new(plane[0], plane[1]);
    let steep = climb.length();
    let up = climb / steep;
    let long = (1.0 + steep * steep).sqrt();
    let frame = s.frame;
    for v in s.mesh.vertices.iter_mut().filter(|v| v.surface == Surface::Slate as u32) {
        let d = Vec3::from(v.position) - frame.origin;
        let p = Vec2::new(d.dot(frame.along), d.dot(frame.out));
        v.rest = [p.dot(up.perp()) / size, 0.0, p.dot(up) * long / size];
    }
}
