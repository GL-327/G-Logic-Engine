//! The roads and what they're made of: kerbs, pavements, lines and crossings, each as a flat outline laid over the land (see `cut`).
//! It's all worked out from the tables in `roads_data`, once, and is the same every time.

use super::ground::kerb_to_kerb;
use super::oldswinford;
use super::plots::{plots, Plots};
use super::roads_data::{DECKS, LAND, OPENINGS, ROADS, WALKS};
use crate::shop::outside::streets::Kind;
use glengine::glam::Vec2;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// Three lanes one way round the town.
    Ring,
    /// One lane off it or on to it.
    Slip,
    Main,
    Street,
    /// A way in to somewhere, level with the pavement it crosses.
    Drive,
}

pub struct Road {
    /// OpenStreetMap's number for it.
    #[allow(dead_code)]
    pub osm: u32,
    pub class: Class,
    pub lanes: u8,
    pub oneway: bool,
    /// Which of `OPENINGS` it starts or ends at.
    pub ends: [Option<usize>; 2],
    pub points: &'static [(i32, i32, i32)],
}

pub struct Walk {
    #[allow(dead_code)]
    pub osm: u32,
    pub wide: i32,
    pub points: &'static [(i32, i32)],
}

pub struct Deck {
    pub wide: i32,
    pub points: &'static [(i32, i32, i32)],
}

/// What's laid at a place: what it's surfaced with, and which way down to a road it's part of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laid {
    pub kind: Kind,
    pub dip: Option<u16>,
}

pub struct Sheet {
    pub what: Laid,
    pub ring: Vec<Vec2>,
}

/// Where a kerb's let down to a road: it falls from the pavement to `deep` lower over `long`, from `from` on the way `down`.
#[derive(Clone, Copy)]
pub struct Dip {
    pub from: Vec2,
    pub down: Vec2,
    pub long: f32,
    pub deep: f32,
}

/// A place along the middle of a road: where, which way it's going, and half the way from kerb to kerb, with the kerbs themselves.
#[derive(Clone, Copy)]
pub struct Station {
    pub at: Vec2,
    pub way: Vec2,
    pub half: f32,
    /// How far along it is.
    pub along: f32,
    left: Vec2,
    right: Vec2,
}

impl Station {
    /// A share of the way to the kerb on the right, or on the left if it's less than nothing, and then `more` metres on past that.
    /// With no share it's so many metres right of the middle.
    pub fn aside(&self, share: f32, more: f32) -> Vec2 {
        let right = if share == 0.0 { more >= 0.0 } else { share > 0.0 };
        let out = (if right { self.right } else { self.left } - self.at) / self.half;
        self.at + out * (share.abs() * self.half + if share == 0.0 { more.abs() } else { more })
    }
}

/// Several of OpenStreetMap's ways that are one road.
pub struct Line {
    pub class: Class,
    pub lanes: u8,
    pub oneway: bool,
    pub stations: Vec<Station>,
}

impl Line {
    pub fn long(&self) -> f32 {
        self.stations.last().map_or(0.0, |last| last.along)
    }

    /// What it's like so far along.
    pub fn at(&self, along: f32) -> Station {
        let k = self.stations.partition_point(|s| s.along < along).clamp(1, self.stations.len() - 1);
        let (a, b) = (self.stations[k - 1], self.stations[k]);
        let t = ((along - a.along) / (b.along - a.along).max(1e-4)).clamp(0.0, 1.0);
        Station { at: a.at.lerp(b.at, t), way: a.way.lerp(b.way, t).normalize(), half: a.half + (b.half - a.half) * t, along, left: a.left.lerp(b.left, t), right: a.right.lerp(b.right, t) }
    }

    /// The place on it nearest a point, and how far off its middle that is.
    pub fn nearest(&self, p: Vec2) -> (f32, f32) {
        self.stations.windows(2).map(|two| {
            let (a, b) = (two[0], two[1]);
            let way = b.at - a.at;
            let t = ((p - a.at).dot(way) / way.length_squared()).clamp(0.0, 1.0);
            (a.along + (b.along - a.along) * t, p.distance(a.at + way * t))
        }).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0.0, f32::MAX))
    }
}

/// How wide a paved margin there is past the kerb, m, where nothing says.
pub fn margin(class: Class) -> f32 {
    match class {
        Class::Ring => 2.2,
        Class::Slip => 1.5,
        Class::Main => 2.6,
        Class::Street => 1.8,
        Class::Drive => 0.0,
    }
}

/// How wide a kerbstone is.
const KERB: f32 = 0.13;
/// How long a stretch of kerb's let down at a crossing, over the pavement, and how much of a step's left.
pub const LET_DOWN: f32 = 1.3;
pub const STEP: f32 = 0.015;

const LEVEL: fn(Kind) -> Laid = |kind| Laid { kind, dip: None };

/// What goes over what, from the land up.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Order {
    Land,
    Plot,
    Walk,
    Pavement,
    Kerb,
    Drive,
    Dip,
    Road(u8),
    Street,
    Surface,
    Mark,
}

pub struct Net {
    pub lines: Vec<Line>,
    /// From the bottom up.
    pub sheets: Vec<Sheet>,
    pub dips: Vec<Dip>,
    pub plots: Plots,
    /// Which sheets there are in each square of the lattice.
    near: HashMap<(i32, i32), Vec<u32>>,
}

pub fn net() -> &'static Net {
    static NET: OnceLock<Net> = OnceLock::new();
    NET.get_or_init(Net::new)
}

pub fn metres(&(x, z): &(i32, i32)) -> Vec2 {
    Vec2::new(x as f32, z as f32) * 0.01
}

/// A line with its corners turned into bends, a place about every 3 m wherever it does bend.
fn bent(points: &[(Vec2, f32)]) -> Vec<(Vec2, f32)> {
    let mut out = vec![points[0]];
    let way = |k: usize| (points[k + 1].0 - points[k].0).normalize_or_zero();
    for k in 0..points.len() - 1 {
        let ((p, wide), (q, next)) = (points[k], points[k + 1]);
        let long = p.distance(q);
        let bends = |at: usize| at > 0 && at < points.len() - 1 && way(at - 1).dot(way(at)) < 0.9985;
        if long > 2.0 && (bends(k) || bends(k + 1)) {
            let tangent = |at: usize| if at == 0 { way(0) } else if at == points.len() - 1 { way(at - 1) } else { (way(at - 1) + way(at)).normalize_or(way(at)) };
            let (m, n) = (tangent(k) * long, tangent(k + 1) * long);
            let steps = (long / 3.0).ceil() as usize;
            for step in 1..steps {
                let t = step as f32 / steps as f32;
                let (t2, t3) = (t * t, t * t * t);
                out.push((p * (2.0 * t3 - 3.0 * t2 + 1.0) + m * (t3 - 2.0 * t2 + t) + q * (3.0 * t2 - 2.0 * t3) + n * (t3 - t2), wide + (next - wide) * t));
            }
        }
        out.push((q, next));
    }
    out
}

fn stations(points: &[(Vec2, f32)], ends: [Option<usize>; 2]) -> Vec<Station> {
    let count = points.len();
    let mut along = 0.0;
    let mut out: Vec<Station> = (0..count)
        .map(|k| {
            let (at, wide) = points[k];
            let before = if k > 0 { at - points[k - 1].0 } else { points[1].0 - at };
            let after = if k + 1 < count { points[k + 1].0 - at } else { before };
            if k > 0 {
                along += before.length();
            }
            let (before, after) = (before.normalize_or_zero(), after.normalize_or(before.normalize_or_zero()));
            let way = (before + after).normalize_or(before);
            // the kerbs' own corners are further out than half the width on a bend
            let out = way.perp() * (0.5 * wide / way.dot(after).max(0.5));
            Station { at, way, half: 0.5 * wide, along, left: at - out, right: at + out }
        })
        .collect();
    for (end, k) in ends.into_iter().zip([0, count - 1]) {
        if let Some(opening) = end {
            let [a, b] = OPENINGS[opening].each_ref().map(metres);
            let s = &mut out[k];
            let right = s.way.perp();
            (s.left, s.right) = if (b - a).dot(right) > 0.0 { (a, b) } else { (b, a) };
        }
    }
    out
}

impl Net {
    /// The nearest place to one that's no nearer a kerb than `clear`, if it isn't out in the road: the scan has where a tree's top is, and
    /// its trunk's a metre or two from there.
    pub fn off_the_road(&self, at: Vec2, clear: f32) -> Option<Vec2> {
        let mut at = at;
        for line in self.lines.iter().filter(|line| line.class != Class::Drive) {
            let (along, off) = line.nearest(at);
            let there = line.at(along);
            let past = off - there.half;
            if past < -2.0 {
                return None;
            }
            if past < clear {
                at += (at - there.at).normalize_or_zero() * (clear - past);
            }
        }
        Some(at)
    }

    /// The middle of the main road nearest a place, and how far its kerbs are from that.
    pub fn middle_of_road(&self, at: Vec2) -> Option<(Vec2, f32)> {
        let main = self.lines.iter().filter(|line| matches!(line.class, Class::Main | Class::Ring));
        let (line, (along, _)) = main.map(|line| (line, line.nearest(at))).min_by(|a, b| a.1 .1.total_cmp(&b.1 .1))?;
        let there = line.at(along);
        Some((there.at, there.half))
    }

    fn new() -> Net {
        let lines = lines();
        let mut laid: Vec<(Order, Laid, Vec<Vec2>)> = Vec::new();
        for (kind, ring) in &LAND {
            laid.push((Order::Land, LEVEL(*kind), ring.iter().map(metres).collect()));
        }
        for (kind, ring) in oldswinford::land() {
            laid.push((Order::Land, LEVEL(kind), ring));
        }
        for (kind, ring) in oldswinford::painted() {
            laid.push((Order::Mark, LEVEL(kind), ring));
        }
        for walk in &WALKS {
            let points: Vec<(Vec2, f32)> = walk.points.iter().map(|p| (metres(p), walk.wide as f32 * 0.01)).collect();
            strips(&run_on(&stations(&bent(&points), [None; 2])), [-1.0, 1.0], 0.0, |ring| laid.push((Order::Walk, LEVEL(Kind::Footway), ring)));
        }
        for line in &lines {
            // what's laid out past the kerbs, up to them and in from them, in the order it's laid
            for (order, kind, past) in bands(line.class) {
                strips(&run_on(&line.stations), [-1.0, 1.0], past, |ring| laid.push((order, LEVEL(kind), ring)));
            }
        }
        corners(&lines, &mut laid);
        let mut dips = Vec::new();
        super::marks::marks(&lines, &mut dips, &mut |under, what, ring| laid.push((if under { Order::Dip } else if what.kind == Kind::Grip { Order::Surface } else { Order::Mark }, what, ring)));
        let plots = plots(&lines, &mut dips, &mut |_, what, ring| laid.push((if what.dip.is_some() { Order::Dip } else { Order::Plot }, what, ring)));
        laid.sort_by_key(|(order, ..)| *order);
        let sheets: Vec<Sheet> = laid.into_iter().map(|(_, what, ring)| Sheet { what, ring }).collect();
        let mut near: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (k, sheet) in sheets.iter().enumerate() {
            let (low, high) = sheet.ring.iter().fold((Vec2::MAX, Vec2::MIN), |(low, high), &p| (low.min(p), high.max(p)));
            for i in super::ground::cell(low.x)..=super::ground::cell(high.x) {
                for j in super::ground::cell(low.y)..=super::ground::cell(high.y) {
                    near.entry((i, j)).or_default().push(k as u32);
                }
            }
        }
        Net { lines, sheets, dips, plots, near }
    }

    /// What's laid in a square of the lattice, from the bottom up.
    pub fn near(&self, cell: (i32, i32)) -> impl Iterator<Item = &Sheet> {
        self.near.get(&cell).into_iter().flatten().map(|&k| &self.sheets[k as usize])
    }

    /// The same for a few of them together, each sheet once.
    pub fn over(&self, cells: &[(i32, i32)]) -> Vec<&Sheet> {
        let mut all: Vec<u32> = cells.iter().filter_map(|cell| self.near.get(cell)).flatten().copied().collect();
        all.sort_unstable();
        all.dedup();
        all.into_iter().map(|k| &self.sheets[k as usize]).collect()
    }

    /// How much lower than the lie of the land something laid is at a place.
    pub fn down(&self, what: Laid, at: Vec2) -> f32 {
        match what.dip {
            Some(dip) => {
                let dip = self.dips[dip as usize];
                dip.deep * ((at - dip.from).dot(dip.down) / dip.long).clamp(0.0, 1.0)
            }
            None if kerb_to_kerb(what.kind) => super::ground::KERB_HIGH,
            None => 0.0,
        }
    }

    /// The road whose edge is nearest a place, how far along it that is and how far past its kerb, less than nothing between them.
    pub fn road_by(&self, at: Vec2, of: impl Fn(&Line) -> bool) -> Option<(&Line, f32, f32)> {
        self.lines.iter().filter(|line| of(line)).map(|line| { let (along, off) = line.nearest(at); (line, along, off - line.at(along).half) }).min_by(|a, b| a.2.total_cmp(&b.2))
    }
}

/// Each surface a road's made of and how far past its kerbs it goes.
fn bands(class: Class) -> Vec<(Order, Kind, f32)> {
    let mut bands = match class {
        Class::Drive => return vec![(Order::Drive, Kind::Lane, 0.0)],
        class => vec![(Order::Pavement, Kind::Footway, margin(class)), (Order::Kerb, Kind::Kerb, KERB)],
    };
    if class == Class::Street {
        bands.push((Order::Street, Kind::Tarmac, 0.0));
    } else {
        // two yellow lines inside each kerb
        bands.extend([(Order::Road(0), Kind::Tarmac, 0.0), (Order::Road(1), Kind::Yellow, -0.25), (Order::Road(2), Kind::Tarmac, -0.33), (Order::Road(3), Kind::Yellow, -0.41), (Order::Road(4), Kind::Tarmac, -0.49)]);
    }
    bands
}

/// The same road a little longer at both ends, so that where one stops and the next goes on there's no line between them.
fn run_on(stations: &[Station]) -> Vec<Station> {
    const MORE: f32 = 0.35;
    let on = |s: &Station, far: f32| Station { at: s.at + s.way * far, left: s.left + s.way * far, right: s.right + s.way * far, ..*s };
    let mut out = Vec::with_capacity(stations.len() + 2);
    out.push(on(&stations[0], -MORE));
    out.extend_from_slice(stations);
    out.push(on(&stations[stations.len() - 1], MORE));
    out
}

/// Lays a flat strip along a road from one share of the way across it to another, and `past` each of those, a piece at a time.
fn strips(stations: &[Station], share: [f32; 2], past: f32, mut lay: impl FnMut(Vec<Vec2>)) {
    for two in stations.windows(2) {
        let [a, b] = [two[0], two[1]].map(|s| share.map(|share| s.aside(share, past)));
        lay(vec![a[0], a[1], b[1], b[0]]);
    }
}

/// The roads, with ways that run on into one another put together.
fn lines() -> Vec<Line> {
    struct Part {
        class: Class,
        lanes: u8,
        oneway: bool,
        ends: [Option<usize>; 2],
        points: Vec<(Vec2, f32)>,
    }
    let mut parts: Vec<Part> = ROADS
        .iter()
        .filter(|road| !oldswinford::INSTEAD_OF.contains(&road.osm))
        .chain(&oldswinford::WAYS_IN)
        .map(|road| Part { class: road.class, lanes: road.lanes, oneway: road.oneway, ends: road.ends, points: road.points.iter().map(|&(x, z, wide)| (metres(&(x, z)), wide as f32 * 0.01)).collect() })
        .collect();
    let meet = |a: Vec2, b: Vec2| a.distance_squared(b) < 0.0004;
    let mut k = 0;
    while k < parts.len() {
        let (end, came) = { let p = &parts[k].points; (p[p.len() - 1].0, (p[p.len() - 1].0 - p[p.len() - 2].0).normalize_or_zero()) };
        let next = (0..parts.len()).find(|&other| {
            let (a, b) = (&parts[k], &parts[other]);
            other != k && a.class == b.class && a.lanes == b.lanes && a.oneway == b.oneway && a.ends[1].is_none() && b.ends[0].is_none() && meet(b.points[0].0, end) && (b.points[1].0 - end).normalize_or_zero().dot(came) > 0.7
        });
        match next {
            Some(other) => {
                let on = parts.remove(other);
                let k = if other < k { k - 1 } else { k };
                parts[k].points.extend(on.points.into_iter().skip(1));
                parts[k].ends[1] = on.ends[1];
            }
            None => k += 1,
        }
    }
    parts.into_iter().map(|part| Line { class: part.class, lanes: part.lanes, oneway: part.oneway, stations: stations(&bent(&part.points), part.ends) }).collect()
}

/// One way out of a place where roads meet.
struct Arm {
    line: usize,
    way: Vec2,
    half: f32,
    class: Class,
    /// Whether the road stops here and doesn't go on.
    stops: bool,
}

/// Rounds off the corners where one road runs into another, and fills in the outside of the bend where one stops and the next goes on
/// another way.
fn corners(lines: &[Line], laid: &mut Vec<(Order, Laid, Vec<Vec2>)>) {
    let ends = lines.iter().flat_map(|line| [line.stations[0].at, line.stations[line.stations.len() - 1].at]);
    let mut done: Vec<Vec2> = Vec::new();
    for joint in ends {
        if done.iter().any(|&at| at.distance_squared(joint) < 0.01) {
            continue;
        }
        done.push(joint);
        let mut arms: Vec<Arm> = Vec::new();
        for (which, line) in lines.iter().enumerate().filter(|(_, line)| line.class != Class::Drive) {
            let (along, off) = line.nearest(joint);
            if off > 0.05 {
                continue;
            }
            let here = line.at(along);
            for ahead in [along + 7.0, along - 7.0] {
                let to = ahead.clamp(0.0, line.long());
                if (to - along).abs() > 1.5 {
                    let stops = along < 0.5 || along > line.long() - 0.5;
                    arms.push(Arm { line: which, way: (line.at(to).at - here.at).normalize_or_zero(), half: here.half, class: line.class, stops });
                }
            }
        }
        arms.sort_by(|a, b| a.way.to_angle().total_cmp(&b.way.to_angle()));
        for k in 0..arms.len() {
            if arms.len() < 2 {
                break;
            }
            let (a, b) = (&arms[k], &arms[(k + 1) % arms.len()]);
            let gap = (b.way.to_angle() - a.way.to_angle()).rem_euclid(std::f32::consts::TAU);
            let class = if a.class == Class::Street || b.class == Class::Street { Class::Street } else { Class::Main };
            for (order, kind, past) in bands(class) {
                // one going into the other's pavement has it go round with it
                let past = if order == Order::Pavement { margin(a.class).min(margin(b.class)) } else { past };
                let ring = if gap < 2.9 {
                    let round = match gap {
                        gap if gap < 0.7 => 0.6,
                        _ if class == Class::Street => 5.0,
                        _ => 8.0,
                    };
                    rounded(joint, [a, b], gap, round, past)
                } else if a.line != b.line && a.stops && b.stops && gap > 3.15 && gap < 5.5 {
                    // the outside of a bend from one way to another
                    let (p, q) = (joint + a.way.perp() * (a.half + past), joint - b.way.perp() * (b.half + past));
                    Some(vec![joint, p, q])
                } else {
                    None
                };
                laid.extend(ring.map(|ring| (order, LEVEL(kind), ring)));
            }
        }
    }
}

/// What's between two roads that meet, out to a curve that runs on from the edge of the one into the other's, `past` their kerbs.
fn rounded(joint: Vec2, [a, b]: [&Arm; 2], gap: f32, round: f32, past: f32) -> Option<Vec<Vec2>> {
    let (from, to) = (joint + a.way.perp() * (a.half + past), joint - b.way.perp() * (b.half + past));
    let turn = a.way.perp_dot(b.way);
    if turn.abs() < 0.05 {
        return None;
    }
    let corner = from + a.way * ((to - from).perp_dot(b.way) / turn);
    let round = (round - past).max(0.05);
    let back = round / (0.5 * gap).tan();
    if corner.distance(joint) > 45.0 || back > 25.0 {
        return None;
    }
    let (p, q) = (corner + a.way * back, corner + b.way * back);
    let middle = corner + (a.way + b.way).normalize() * (round / (0.5 * gap).sin());
    let (start, end) = ((p - middle).to_angle(), (q - middle).to_angle());
    let sweep = (end - start + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    let steps = if round < 1.0 { 2 } else { 6 };
    // in under both roads, so that no crack's left along them
    let under = 0.3;
    let mut ring = vec![corner - (a.way + b.way).normalize() * under, p - a.way.perp() * under];
    ring.extend((0..=steps).map(|k| middle + Vec2::from_angle(start + sweep * k as f32 / steps as f32) * round));
    ring.push(q + b.way.perp() * under);
    Some(ring)
}

/// The decks of the bridges, in metres, x, height and z.
pub fn decks() -> impl Iterator<Item = (f32, Vec<glengine::glam::Vec3>)> {
    DECKS.iter().map(|deck| (deck.wide as f32 * 0.01, deck.points.iter().map(|&(x, z, y)| glengine::glam::Vec3::new(x as f32, y as f32, z as f32) * 0.01).collect()))
}
