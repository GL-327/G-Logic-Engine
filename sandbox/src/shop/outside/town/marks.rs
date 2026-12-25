//! What's painted on the roads and let into them, and the kerbs let down at crossings. Which crossings there are and which have lights
//! is OpenStreetMap's; the lines are what the rules for road markings ask for at 30 mph (2 m and 4 m gaps down the middle, 1 m and 5 m
//! between lanes). Where the drains, covers and mended places are is a guess.

use super::ground::KERB_HIGH;
use super::net::{Class, Dip, Laid, Line, LET_DOWN, STEP};
use crate::shop::outside::streets::Kind;
use glengine::glam::Vec2;

/// A way over a road on the level: where its middle is, and whether it has lights.
pub const CROSSINGS: [(f32, f32, bool); 22] = [
    (-27.9, 776.0, false),
    (-76.1, -100.7, true),
    (-91.3, -49.9, false),
    (164.8, -135.4, false),
    (204.2, -68.9, false),
    (273.6, 21.5, false),
    (372.0, 106.5, false),
    (383.5, 281.7, true),
    (386.1, 100.7, true),
    (391.8, 275.9, true),
    (397.8, 274.8, false),
    (455.0, 567.9, false),
    (538.6, 701.6, true),
    (560.4, 721.4, false),
    (626.0, 937.7, true),
    (638.1, 925.9, true),
    (642.1, 951.6, true),
    (646.5, 1023.5, false),
    (649.4, 1078.9, false),
    (656.8, 1098.7, true),
    (658.0, 939.2, true),
    (81.2, 237.6, false),
];
/// The middles of the junctions with lights. A crossing within `JUNCTION` of one is part of it.
pub const LIGHTS: [(f32, f32); 3] = [(641.0, 940.4), (388.0, 279.0), (-70.0, -98.0)];
const JUNCTION: f32 = 24.0;
/// From one place along a road to another.
type Stretch = ((f32, f32), (f32, f32));
/// Red-brown surfacing for grip: along which road from where to where, and which share of it across, from the left kerb at -1 to the right.
/// Up to the lights at the ring road (C:3940330, 2014) and either side of the crossing past the Bird in Hand (C:3940326, 2014).
const GRIP: [(Stretch, [f32; 2]); 2] = [(((394.0, 314.0), (400.0, 344.0)), [0.0, 1.0]), (((652.5, 1062.0), (661.0, 1128.0)), [-1.0, 1.0])];
/// Boxes to be kept clear, down Hagley Road past the mouth of Hall Street (C:6128661, 2019).
const BOXES: [Stretch; 1] = [((650.0, 1017.5), (651.2, 1030.0))];

const WHITE: Laid = Laid { kind: Kind::White, dip: None };
const YELLOW: Laid = Laid { kind: Kind::Yellow, dip: None };

/// Lays something: whether it goes under the roads, what it is and its outline.
type Lay<'a> = &'a mut dyn FnMut(bool, Laid, Vec<Vec2>);

/// What's between two places along a road and two across it, in metres right of its middle.
fn on(line: &Line, along: [f32; 2], across: [f32; 2]) -> Vec<Vec2> {
    let (a, b) = (line.at(along[0]), line.at(along[1]));
    vec![a.aside(0.0, across[0]), a.aside(0.0, across[1]), b.aside(0.0, across[1]), b.aside(0.0, across[0])]
}

/// The same between two shares of the way across, and following a bend.
fn band(line: &Line, along: [f32; 2], share: [f32; 2], mut lay: impl FnMut(Vec<Vec2>)) {
    let steps = ((along[1] - along[0]) / 3.0).ceil().max(1.0) as usize;
    for k in 0..steps {
        let [a, b] = [k, k + 1].map(|k| line.at(along[0] + (along[1] - along[0]) * k as f32 / steps as f32));
        lay(vec![a.aside(share[0], 0.0), a.aside(share[1], 0.0), b.aside(share[1], 0.0), b.aside(share[0], 0.0)]);
    }
}

/// A number from 0 to 1 that's always the same for the same thing.
pub fn chance(seed: u32, salt: u32) -> f32 {
    let mut h = seed.wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    h = (h ^ h >> 15).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ h >> 12).wrapping_mul(0x297A_2D39);
    ((h ^ h >> 15) & 0xFF_FFFF) as f32 / 0x100_0000 as f32
}

/// A crossing, on the road it's over: how far along that, and what it's like.
pub struct Crossing {
    pub line: usize,
    pub along: f32,
    pub lights: bool,
    /// One by itself, with zigzag lines and lights of its own, and not one arm of a junction.
    pub alone: bool,
}

pub fn crossings(lines: &[Line]) -> Vec<Crossing> {
    CROSSINGS
        .iter()
        .filter_map(|&(x, z, lights)| {
            let at = Vec2::new(x, z);
            let (line, (along, off)) = lines.iter().enumerate().map(|(k, line)| (k, line.nearest(at))).filter(|(k, _)| lines[*k].class != Class::Drive).min_by(|a, b| a.1 .1.total_cmp(&b.1 .1))?;
            let alone = lights && LIGHTS.iter().all(|&middle| at.distance(middle.into()) > JUNCTION);
            (off < 6.0 && along > 1.6 && along < lines[line].long() - 1.6).then_some(Crossing { line, along, lights, alone })
        })
        .collect()
}

pub fn marks(lines: &[Line], dips: &mut Vec<Dip>, lay: Lay) {
    let crossings = crossings(lines);
    for (which, line) in lines.iter().enumerate() {
        let others = |at: Vec2, room: f32| {
            lines.iter().enumerate().any(|(k, other)| {
                k != which && other.class != Class::Drive && { let (along, off) = other.nearest(at); off < other.at(along).half + room }
            })
        };
        let own: Vec<&Crossing> = crossings.iter().filter(|crossing| crossing.line == which).collect();
        // no line runs through a crossing or up to its stop line
        let clear = |along: f32| own.iter().all(|crossing| (crossing.along - along).abs() > if crossing.lights { 4.6 } else { 2.0 });
        if line.class == Class::Drive {
            let_down(lines, which, dips, lay);
            continue;
        }
        between_lanes(line, &others, &clear, lay);
        if line.class == Class::Street || line.class == Class::Slip {
            give_way(lines, which, lay);
        }
        for crossing in own {
            cross(line, crossing, dips, lay);
        }
        let_in(line, which as u32, &others, lay);
    }
    for ((from, to), share) in GRIP {
        if let Some((line, a, b)) = stretch(lines, from, to) {
            band(line, [a, b], share, |ring| lay(false, Laid { kind: Kind::Grip, dip: None }, ring));
        }
    }
    for (from, to) in BOXES {
        if let Some((line, a, b)) = stretch(lines, from, to) {
            boxed(line, [a, b], lay);
        }
    }
}

fn stretch(lines: &[Line], from: (f32, f32), to: (f32, f32)) -> Option<(&Line, f32, f32)> {
    let line = lines.iter().filter(|line| line.class == Class::Main).min_by(|a, b| a.nearest(from.into()).1.total_cmp(&b.nearest(from.into()).1))?;
    let (a, b) = (line.nearest(from.into()).0, line.nearest(to.into()).0);
    Some((line, a.min(b), a.max(b)))
}

/// Dashes between lanes, and down the middle of roads that go both ways.
fn between_lanes(line: &Line, others: &impl Fn(Vec2, f32) -> bool, clear: &impl Fn(f32) -> bool, lay: Lay) {
    let lanes = line.lanes as f32;
    // the lights have one lane away from them and the rest towards
    let to_lights = |along: f32| LIGHTS.iter().map(|&(x, z)| line.at(along).at.distance(Vec2::new(x, z))).fold(f32::MAX, f32::min);
    let shares: Vec<(f32, bool)> = match (line.oneway, line.lanes) {
        (true, 0 | 1) | (_, 0) => return,
        (true, _) => (1..line.lanes).map(|k| (-1.0 + 2.0 * k as f32 / lanes, false)).collect(),
        (false, 0..=2) => {
            if line.at(0.5 * line.long()).half < 2.6 {
                return;
            }
            vec![(0.0, true)]
        }
        (false, _) => {
            let towards = if to_lights(line.long()) < to_lights(0.0) { line.lanes - 1 } else { 1 };
            (1..line.lanes).map(|k| (-1.0 + 2.0 * k as f32 / lanes, k == towards)).collect()
        }
    };
    for (share, middle) in shares {
        let mut along = 1.0;
        while along < line.long() - 1.0 {
            // longer dashes than gaps for the last stretch before lights
            let warned = middle && to_lights(along) < 60.0;
            let (mark, gap) = if warned { (4.0, 2.0) } else if middle { (2.0, 4.0) } else { (1.0, 5.0) };
            let end = (along + mark).min(line.long() - 0.5);
            let half = 0.05;
            if clear(along) && clear(end) && !others(line.at(along).aside(share, 0.0), 0.1) && !others(line.at(end).aside(share, 0.0), 0.1) {
                let [a, b] = [along, end].map(|along| line.at(along));
                let (p, q) = (a.aside(share, 0.0), b.aside(share, 0.0));
                let out = (q - p).normalize_or_zero().perp() * half;
                lay(false, WHITE, vec![p - out, p + out, q + out, q - out]);
            }
            along += mark + gap;
        }
    }
}

/// Two rows of short dashes across the end of a side road, where it's to wait for the one it comes to.
fn give_way(lines: &[Line], which: usize, lay: Lay) {
    let line = &lines[which];
    for start in [true, false] {
        // traffic only gets to the start of a road that goes both ways
        if start && line.oneway {
            continue;
        }
        let end = if start { 0.0 } else { line.long() };
        let at = line.at(end).at;
        if LIGHTS.iter().any(|&middle| at.distance(middle.into()) < 32.0) {
            continue;
        }
        let Some(into) = lines.iter().enumerate().filter(|(k, other)| *k != which && other.class != Class::Drive).map(|(_, other)| other).find(|other| {
            // a road that ends here too is the same one going on
            let (along, off) = other.nearest(at);
            off < 0.5 && along > 2.0 && along < other.long() - 2.0
        }) else { continue };
        let edge = |along: f32| { let (over, off) = into.nearest(line.at(along).at); off - into.at(over).half };
        let back = |k: usize| if start { k as f32 * 0.25 } else { line.long() - k as f32 * 0.25 };
        let Some(k) = (0..160).find(|&k| back(k) >= 0.0 && back(k) <= line.long() && edge(back(k)) > 0.35) else { continue };
        let (stop, on_way) = (back(k), if start { 1.0 } else { -1.0 });
        let here = line.at(stop);
        // the lane that comes to it is the left one as it's driven
        let share = if line.oneway { [-0.96, 0.96] } else if start { [0.02, 0.94] } else { [-0.94, -0.02] };
        for row in [0.0, 0.5] {
            let (a, b) = (stop + on_way * row, stop + on_way * (row + 0.2));
            let mut v = share[0] * here.half;
            while v + 0.5 < share[1] * here.half {
                lay(false, WHITE, on(line, [a.min(b), a.max(b)], [v, v + 0.6]));
                v += 0.9;
            }
        }
    }
}

/// A crossing's studs, the lines to stop at and to keep clear by, and the kerb let down either side with ribbed paving on it.
fn cross(line: &Line, crossing: &Crossing, dips: &mut Vec<Dip>, lay: Lay) {
    const HALF: f32 = 1.4;
    let here = line.at(crossing.along);
    if crossing.lights {
        for edge in [-HALF, HALF] {
            let along = crossing.along + edge;
            let mut v = -here.half + 0.3;
            while v < here.half - 0.3 {
                lay(false, WHITE, on(line, [along - 0.05, along + 0.05], [v, v + 0.1]));
                v += 0.6;
            }
        }
        // on the left as it's driven, or right across a road that's one way
        for (side, share) in [(-1.0, [-0.95, -0.02]), (1.0, [0.02, 0.95])] {
            let (side, share) = match line.oneway {
                true if side > 0.0 => continue,
                true => (-1.0, [-0.95, 0.95]),
                false => (side, share),
            };
            let along = crossing.along + side * (HALF + 1.7);
            lay(false, WHITE, on(line, [along - 0.15, along + 0.15], share.map(|share| share * here.half)));
        }
    }
    if crossing.alone {
        // zigzags by both kerbs and down the middle, eight to a side
        for side in [-1.0, 1.0] {
            for (share, more) in [(-1.0, 0.75), (1.0, -0.75), (0.0, 0.0)] {
                for k in 0..8 {
                    let (from, to) = (crossing.along + side * (4.0 + 2.0 * k as f32), crossing.along + side * (6.0 + 2.0 * k as f32));
                    let sway = if k % 2 == 0 { 0.12 } else { -0.12 };
                    let [a, b] = [(from, sway), (to, -sway)].map(|(along, sway)| { let s = line.at(along); s.aside(0.0, share * s.half + more + sway) });
                    let out = (b - a).normalize_or_zero().perp() * 0.05;
                    lay(false, WHITE, vec![a - out, a + out, b + out, b - out]);
                }
            }
        }
    }
    for side in [-1.0, 1.0] {
        let kerb = here.aside(side, 0.0);
        let down = (here.at - kerb).normalize_or_zero();
        lower(kerb, down, HALF, 0.0, Kind::Footway, dips, lay);
        let way = down.perp() * HALF;
        let which = dips.len() as u16 - 3;
        let ribbed = [1.0, 0.13].map(|back| kerb - down * back);
        lay(true, Laid { kind: Kind::Tactile, dip: Some(which) }, vec![ribbed[0] - way, ribbed[0] + way, ribbed[1] + way, ribbed[1] - way]);
    }
}

/// Lets a kerb down to the road: the pavement falls the way `down` to it over the last of its width, for `half` a width either side of
/// `kerb`, and slopes back up to either side of that. `on` is how much further out it's laid, under the road.
pub fn lower(kerb: Vec2, down: Vec2, half: f32, on: f32, kind: Kind, dips: &mut Vec<Dip>, lay: Lay) {
    const SIDE: f32 = 0.9;
    let deep = KERB_HIGH - STEP;
    let way = down.perp() * half;
    let back = kerb - down * LET_DOWN;
    let mut slope = |dip: Dip, rings: [(Kind, Vec<Vec2>); 2]| {
        let which = Some(dips.len() as u16);
        dips.push(dip);
        for (kind, ring) in rings {
            lay(true, Laid { kind, dip: which }, ring);
        }
    };
    let ring = |from: f32, to: f32| vec![kerb - down * from - way, kerb - down * from + way, kerb + down * to + way, kerb + down * to - way];
    slope(Dip { from: back, down, long: LET_DOWN, deep }, [(kind, ring(LET_DOWN, on)), (Kind::Kerb, ring(0.13, 0.0))]);
    for side in [-1.0, 1.0] {
        let (low, high, back) = (kerb + way * side, kerb + way * side + down.perp() * side * SIDE, back + way * side);
        // level along the line from where it's come back up to the back of it
        let line = (high - back).normalize_or_zero();
        let fall = (low - high) - line * (low - high).dot(line);
        let near = |a: Vec2| a + (back - a) * (0.13 / LET_DOWN);
        slope(Dip { from: high, down: fall.normalize_or_zero(), long: fall.length(), deep }, [(Kind::Footway, vec![low, high, back]), (Kind::Kerb, vec![low, high, near(high), near(low)])]);
    }
}

/// Where a way in crosses a pavement, it goes down to the road over the last of it.
fn let_down(lines: &[Line], which: usize, dips: &mut Vec<Dip>, lay: Lay) {
    let line = &lines[which];
    for start in [true, false] {
        let end = if start { 0.0 } else { line.long() };
        let at = line.at(end).at;
        let Some(road) = lines.iter().filter(|other| other.class != Class::Drive).min_by(|a, b| a.nearest(at).1.total_cmp(&b.nearest(at).1)) else { continue };
        if road.nearest(at).1 > 1.0 {
            continue;
        }
        let back = |k: usize| if start { k as f32 * 0.1 } else { line.long() - k as f32 * 0.1 };
        let past = |along: f32| { let (over, off) = road.nearest(line.at(along).at); off - road.at(over).half };
        let Some(k) = (0..200).find(|&k| (0.0..=line.long()).contains(&back(k)) && past(back(k)) >= 0.0) else { continue };
        let kerb = line.at(back(k)).at;
        let (over, _) = road.nearest(kerb);
        // square to the kerb, whichever way it's come to
        let down = (road.at(over).at - kerb).normalize_or_zero();
        lower(kerb, down, line.at(back(k)).half + 0.3, 0.4, Kind::Lane, dips, lay);
    }
}

/// Gullies along both kerbs, covers down the lanes, and tarmac that's been dug up and mended.
fn let_in(line: &Line, seed: u32, others: &impl Fn(Vec2, f32) -> bool, lay: Lay) {
    let iron = Laid { kind: Kind::Iron, dip: None };
    let free = |along: f32, v: f32| !others(line.at(along).aside(0.0, v), 0.6);
    for (side, start) in [(-1.0, 9.0), (1.0, 21.0)] {
        let mut along = start;
        while along < line.long() - 4.0 {
            let v = side * (line.at(along).half - 0.24);
            if free(along, v) {
                lay(false, iron, on(line, [along, along + 0.45], [v - 0.21, v + 0.21]));
            }
            along += 26.0;
        }
    }
    let mut along = 14.0 + 20.0 * chance(seed, 1);
    let mut k = 0;
    while along < line.long() - 5.0 {
        let half = line.at(along).half;
        let v = (chance(seed, 10 + k) * 1.3 - 0.65) * half;
        if free(along, v) {
            if k % 3 == 1 {
                let (long, wide) = (1.6 + 4.0 * chance(seed, 200 + k), 0.6 + 0.9 * chance(seed, 300 + k));
                lay(false, Laid { kind: Kind::Patch, dip: None }, on(line, [along, along + long], [v - wide * 0.5, v + wide * 0.5]));
            } else {
                let middle = line.at(along).aside(0.0, v);
                lay(false, iron, (0..8).map(|k| middle + Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4) * 0.31).collect());
            }
        }
        along += 17.0 + 22.0 * chance(seed, 100 + k);
        k += 1;
    }
}

/// Yellow lines crossed inside a yellow edge.
fn boxed(line: &Line, along: [f32; 2], lay: Lay) {
    const WIDE: f32 = 0.12;
    let half = line.at(0.5 * (along[0] + along[1])).half - 0.55;
    let (long, wide) = (along[1] - along[0], 2.0 * half);
    let at = |u: f32, v: f32| line.at(along[0] + u).aside(0.0, v - half);
    let mut bar = |a: (f32, f32), b: (f32, f32)| {
        let (p, q) = (at(a.0, a.1), at(b.0, b.1));
        let out = (q - p).normalize_or_zero().perp() * 0.5 * WIDE;
        if p.distance(q) > 0.2 {
            lay(false, YELLOW, vec![p - out, p + out, q + out, q - out]);
        }
    };
    for (a, b) in [((0.0, 0.0), (long, 0.0)), ((0.0, wide), (long, wide)), ((0.0, 0.0), (0.0, wide)), ((long, 0.0), (long, wide))] {
        bar(a, b);
    }
    // from edge to edge both ways, two metres apart
    let count = ((long + wide) / 2.0) as usize;
    for k in 1..=count {
        let c = (long + wide) * k as f32 / (count + 1) as f32;
        let (from, to) = ((c.min(long), (c - long).max(0.0)), ((c - wide).max(0.0), c.min(wide)));
        bar(from, to);
        bar((long - from.0, from.1), (long - to.0, to.1));
    }
}
