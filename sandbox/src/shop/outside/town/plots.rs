//! What's between the buildings and the pavement: front gardens with their walls, hedges, paths and drives, and car parks with bays and
//! cars in them. Where the houses and the car parks are is OpenStreetMap's. How each garden's laid out is a guess, by what sort of house
//! it's in front of and which street, and so is what's parked where.

use super::houses::everything;
use super::marks::{chance, lower};
use super::net::{metres, Class, Dip, Laid, Line};
use super::roads_data::PARKS;
use super::stood::{free, Stood, Thing};
use crate::shop::outside::fronts::{self, Sort};
use crate::shop::outside::outlines_data::Outline;
use crate::shop::outside::streets::Kind;
use glengine::glam::Vec2;

/// How a garden's kept from the pavement.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Edge {
    /// A low wall of the street's brick, this high.
    Wall(f32),
    Hedge,
    /// Nothing: grass to the pavement, as estates of the 1960s were laid out.
    Open,
}

/// A length of low wall, how high and of which brick.
pub struct Low {
    pub ends: (Vec2, Vec2),
    pub high: f32,
    pub brick: u32,
}

#[derive(Default)]
pub struct Plots {
    pub walls: Vec<Low>,
    pub stood: Vec<Stood>,
    /// From each front door to the pavement.
    paths: Vec<(Vec2, Vec2)>,
}

/// How far a place is from a line between two others.
fn off(at: Vec2, (a, b): (Vec2, Vec2)) -> f32 {
    at.distance(a + (b - a) * ((at - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0))
}

impl Plots {
    /// How far a place is from the nearest way to somebody's door.
    pub fn off_the_paths(&self, at: Vec2) -> f32 {
        self.paths.iter().map(|&path| off(at, path)).fold(f32::MAX, f32::min)
    }
}

const LEVEL: fn(Kind) -> Laid = |kind| Laid { kind, dip: None };
/// How far off the road's margin a front can be and still have a garden to it, and how near and have none.
const DEEP: [f32; 2] = [1.1, 17.0];

/// Lays the paths, drives and bays, on top of the land and under the pavements, and says what stands about them.
pub fn plots(lines: &[Line], dips: &mut Vec<Dip>, lay: &mut dyn FnMut(bool, Laid, Vec<Vec2>)) -> Plots {
    let mut plots = Plots::default();
    for outline in everything() {
        garden(outline, lines, &mut plots, dips, lay);
    }
    // nobody's wall goes across somebody else's way in
    let paths = std::mem::take(&mut plots.paths);
    plots.walls.retain(|low| (0..=6).map(|k| low.ends.0.lerp(low.ends.1, k as f32 / 6.0)).all(|at| paths.iter().all(|&path| off(at, path) > 0.42)));
    plots.paths = paths;
    // what's for sale stands along the front of a showroom, nose to tail
    for outline in everything().filter(|outline| outline.fronts > 0 && fronts::sort_of(outline) == Sort::Showroom) {
        let (a, b) = (Vec2::from(outline.ring[0]), Vec2::from(outline.ring[1]));
        let along = (b - a).normalize_or_zero();
        let middle = outline.ring.iter().map(|&p| Vec2::from(p)).sum::<Vec2>() / outline.ring.len() as f32;
        let out = if along.perp().dot(a - middle) > 0.0 { along.perp() } else { -along.perp() };
        for k in 0..(a.distance(b) / 5.2) as usize {
            let at = a + along * (5.2 * k as f32 + 2.6) + out * 1.7;
            let ends = [at - along * 2.1, at + along * 2.1];
            if ends.iter().all(|&end| free(end, 0.6) && past_pavement(lines, end).is_some_and(|(past, ..)| past > 0.9)) && chance(outline.id, 120 + k as u32) < 0.85 {
                plots.stood.push(Stood { thing: Thing::Car((chance(outline.id, 140 + k as u32) * 12.0) as u8), at, out: along });
            }
        }
    }
    for (which, park) in PARKS.iter().enumerate() {
        car_park(&park.iter().map(metres).collect::<Vec<_>>(), which as u32, lines, &mut plots, lay);
    }
    plots
}

/// How far a place is past the back of the pavement of the nearest road, less than nothing if it's on it, and that road and how far along.
fn past_pavement(lines: &[Line], at: Vec2) -> Option<(f32, &Line, f32)> {
    lines.iter().filter(|line| line.class != Class::Drive).map(|line| { let (along, off) = line.nearest(at); (off - line.at(along).half - super::net::margin(line.class), line, along) }).min_by(|a, b| a.0.total_cmp(&b.0))
}

fn garden(outline: &Outline, lines: &[Line], plots: &mut Plots, dips: &mut Vec<Dip>, lay: &mut dyn FnMut(bool, Laid, Vec<Vec2>)) {
    let sort = fronts::sort_of(outline);
    if !matches!(sort, Sort::Terrace | Sort::Villa | Sort::Semi | Sort::PostWar) || outline.fronts == 0 {
        return;
    }
    let (a, b) = (Vec2::from(outline.ring[0]), Vec2::from(outline.ring[1]));
    let (long, along) = (a.distance(b), (b - a).normalize_or_zero());
    let middle = outline.ring.iter().map(|&p| Vec2::from(p)).sum::<Vec2>() / outline.ring.len() as f32;
    let out = if along.perp().dot(a - middle) > 0.0 { along.perp() } else { -along.perp() };
    if long < 3.5 {
        return;
    }
    // from each end of the front straight out to the back of the pavement
    let reach = |from: Vec2| (1..=(DEEP[1] / 0.25) as usize).map(|k| k as f32 * 0.25).find(|&far| past_pavement(lines, from + out * far).is_some_and(|(past, ..)| past <= 0.0));
    let (Some(left), Some(right), Some(mid)) = (reach(a), reach(b), reach((a + b) * 0.5)) else { return };
    if left.min(right).min(mid) < DEEP[0] || (left - right).abs() > 0.7 * long {
        return;
    }
    let front = |u: f32| { let t = u / long; (left + (right - left) * t, a + along * u) };
    let edge = |u: f32| { let (far, at) = front(u); at + out * far };
    // nothing that belongs to somebody else is in it
    if (1..6).any(|k| { let (far, at) = front(long * k as f32 / 6.0); [0.4, 0.95].iter().any(|share| !free(at + out * (far * share).max(0.35), 0.1)) }) {
        return;
    }
    let seed = outline.id;
    let street = ((a.x / 60.0).floor() as i32 as u32).wrapping_mul(97) ^ ((a.y / 60.0).floor() as i32 as u32);
    let ground = match chance(seed, 61) {
        c if c < 0.5 => Kind::Grass,
        c if c < 0.75 => Kind::Pavers,
        c if c < 0.88 => Kind::Flags,
        _ => Kind::Footway,
    };
    // a yard or two of it isn't worth a mower
    let ground = if mid < 2.4 && ground == Kind::Grass { Kind::Pavers } else { ground };
    lay(true, LEVEL(ground), vec![a, b, edge(long), edge(0.0)]);
    let bounds = match (sort, chance(street, 62)) {
        (Sort::PostWar, c) if c < 0.45 => Edge::Open,
        (_, c) if c < 0.3 => Edge::Hedge,
        (Sort::Villa, _) => Edge::Wall(0.85),
        _ => Edge::Wall(0.55 + 0.3 * chance(street, 63)),
    };
    // a path from each door, and a drive beside it where there's room to stand a car
    let mut gaps: Vec<[f32; 2]> = Vec::new();
    for (k, door) in fronts::doors(outline).into_iter().enumerate() {
        let half = 0.55;
        let (u0, u1) = ((door - half).max(0.0), (door + half).min(long));
        lay(true, LEVEL(if ground == Kind::Flags { Kind::Pavers } else { Kind::Flags }), vec![front(u0).1, front(u1).1, edge(u1), edge(u0)]);
        gaps.push([u0, u1]);
        plots.paths.push((front(door).1, edge(door)));
        let wants = match sort {
            Sort::Semi => 0.75,
            Sort::PostWar => 0.6,
            Sort::Villa => 0.35,
            _ => 0.0,
        };
        let way = if k % 2 == 0 { 1.0 } else { -1.0 };
        let drive = door + way * 2.6;
        if mid > 5.2 && chance(seed, 64 + k as u32) < wants && drive > 1.5 && drive < long - 1.5 {
            let (u0, u1) = (drive - 1.35, drive + 1.35);
            lay(true, LEVEL(if chance(seed, 74) < 0.5 { Kind::Blocks } else { Kind::Lane }), vec![front(u0).1, front(u1).1, edge(u1), edge(u0)]);
            gaps.push([u0, u1]);
            let foot = edge(drive);
            if let Some((_, road, on)) = past_pavement(lines, foot) {
                let here = road.at(on);
                let side = if (foot - here.at).dot(here.way.perp()) > 0.0 { 1.0 } else { -1.0 };
                let kerb = here.aside(side, 0.0);
                lower(kerb, (here.at - kerb).normalize_or_zero(), 1.4, 0.0, Kind::Footway, dips, &mut *lay);
            }
            if chance(seed, 84 + k as u32) < 0.6 {
                let (far, at) = front(drive);
                plots.stood.push(Stood { thing: Thing::Car((chance(seed, 94 + k as u32) * 12.0) as u8), at: at + out * (far * 0.5).max(2.4), out: if chance(seed, 104) < 0.5 { out } else { -out } });
            }
        }
    }
    if bounds == Edge::Open {
        return;
    }
    gaps.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let brick = [0x8f4a36, 0x7a4636, 0x94523c, 0x5a4a4e][(chance(street, 65) * 4.0) as usize % 4];
    let mut between = |from: Vec2, to: Vec2| {
        let far = from.distance(to);
        if far < 0.35 {
            return;
        }
        let way = (to - from) / far;
        match bounds {
            Edge::Wall(high) => {
                let count = (far / 3.0).ceil() as usize;
                plots.walls.extend((0..count).map(|k| Low { ends: (from + way * far * k as f32 / count as f32, from + way * far * (k + 1) as f32 / count as f32), high, brick }));
            }
            _ => plots.stood.extend((0..(far / 1.5).floor() as usize).map(|k| Stood { thing: Thing::Hedge, at: from + way * (1.5 * k as f32 + 0.5 * (far % 1.5)), out: way.perp() })),
        }
    };
    let inset = |p: Vec2| p - out * 0.16;
    let mut u = 0.12;
    for gap in &gaps {
        if gap[0] > u {
            between(inset(edge(u)), inset(edge(gap[0])));
        }
        u = u.max(gap[1]);
    }
    if u < long - 0.12 {
        between(inset(edge(u)), inset(edge(long - 0.12)));
    }
    // down one side to the house, where next door's is their own affair
    if outline.joined == 0 && mid > 2.5 {
        between(edge(long - 0.12) - out * 0.4, b - along * 0.12 + out * 0.4);
    }
}

/// Bays each side of ways between them, square to the longest side of a car park, wherever a whole one fits, and cars in some of them.
fn car_park(ring: &[Vec2], which: u32, lines: &[Line], plots: &mut Plots, lay: &mut dyn FnMut(bool, Laid, Vec<Vec2>)) {
    const BAY: (f32, f32) = (2.4, 4.8);
    const WAY: f32 = 6.2;
    const LINE: f32 = 0.05;
    let count = ring.len();
    let along = (0..count).map(|k| ring[(k + 1) % count] - ring[k]).max_by(|a, b| a.length().total_cmp(&b.length())).unwrap_or(Vec2::X).normalize_or(Vec2::X);
    let over = along.perp();
    let spread = |way: Vec2| ring.iter().map(|p| p.dot(way)).fold((f32::MAX, f32::MIN), |(low, high), v| (low.min(v), high.max(v)));
    let ((u0, u1), (v0, v1)) = (spread(along), spread(over));
    let corners: Vec<(f32, f32)> = ring.iter().map(|&p| p.into()).collect();
    let inside = |p: Vec2| crate::shop::outside::walls::inside(&corners, p.into());
    let place = |u: f32, v: f32| along * u + over * v;
    let mut row = v0 + 0.6;
    let mut k = 0;
    while row + BAY.1 < v1 {
        // one row backs on to the next, and then there's a way through
        let opens = if k % 2 == 0 { 1.0 } else { -1.0 };
        for bay in 0..((u1 - u0 - 1.0) / BAY.0) as usize {
            let u = u0 + 0.5 + BAY.0 * bay as f32;
            let four = [place(u, row), place(u + BAY.0, row), place(u + BAY.0, row + BAY.1), place(u, row + BAY.1)];
            let middle = place(u + 0.5 * BAY.0, row + 0.5 * BAY.1);
            let clear = four.iter().all(|&p| inside(p)) && free(middle, 3.0) && lines.iter().all(|line| { let (on, off) = line.nearest(middle); off > line.at(on).half + if line.class == Class::Drive { 2.6 } else { 5.0 } });
            if !clear {
                continue;
            }
            for (p, q) in [(four[0], four[3]), (four[1], four[2])] {
                let side = along * LINE;
                lay(true, LEVEL(Kind::Paint), vec![p - side, p + side, q + side, q - side]);
            }
            let seed = which.wrapping_mul(1009) + (k as u32) * 131 + bay as u32;
            if chance(seed, 71) < 0.5 {
                plots.stood.push(Stood { thing: Thing::Car((chance(seed, 72) * 12.0) as u8), at: middle + over * (0.3 * chance(seed, 73) - 0.15), out: over * if chance(seed, 74) < 0.7 { -opens } else { opens } });
            }
        }
        row += BAY.1 + if k % 2 == 0 { WAY } else { 0.0 };
        k += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::super::net::net;
    use super::super::stood::stood;
    use super::*;

    #[test]
    fn every_front_door_can_be_walked_to_from_the_pavement() {
        let (net, stood) = (net(), stood());
        let (mut wrong, mut doors) = (Vec::new(), 0);
        for outline in everything().filter(|outline| outline.fronts > 0) {
            let (a, b) = (Vec2::from(outline.ring[0]), Vec2::from(outline.ring[1]));
            let along = (b - a).normalize_or_zero();
            let middle = outline.ring.iter().map(|&p| Vec2::from(p)).sum::<Vec2>() / outline.ring.len() as f32;
            let out = if along.perp().dot(a - middle) > 0.0 { along.perp() } else { -along.perp() };
            for door in fronts::doors(outline) {
                let step = |k: usize| a + along * door + out * (0.6 + 0.2 * k as f32);
                let Some(count) = (0..80).find(|&k| past_pavement(&net.lines, step(k)).is_some_and(|(past, ..)| past < -0.3)) else { continue };
                // what's out there is somebody else's house, and this one's way in is round it
                if (0..count).any(|k| !free(step(k), 0.0)) {
                    continue;
                }
                doors += 1;
                for at in (0..count).map(step) {
                    let wall = net.plots.walls.iter().find(|low| {
                        let (p, q) = low.ends;
                        let t = ((at - p).dot(q - p) / (q - p).length_squared()).clamp(0.0, 1.0);
                        at.distance(p + (q - p) * t) < 0.3
                    });
                    let thing = stood.iter().find(|stood| {
                        let near = stood.at.distance(at);
                        match stood.thing {
                            Thing::Car(_) => near < 1.1,
                            Thing::Hedge => (0..=5).any(|k| (stood.at - stood.out.perp() * 0.3 * k as f32).distance(at) < 0.4),
                            _ => near < 0.3,
                        }
                    });
                    if wall.is_some() || thing.is_some() {
                        wrong.push(format!("{}'s door at {door:.1} has {} in the way at {at}", outline.id, thing.map_or("a wall".into(), |stood| format!("{:?}", stood.thing))));
                        break;
                    }
                }
            }
        }
        assert!(doors > 200, "only {doors} doors were tried");
        assert!(wrong.is_empty(), "{} of {doors} doors: {:#?}", wrong.len(), &wrong[..wrong.len().min(20)]);
    }
}
