//! Cutting a convex patch of ground up between whatever's laid on it. Everything laid has a simple outline, and may lie over anything
//! else: what's on top at a place is what's there. It's swept from one side to the other, stopping wherever an outline has a corner or
//! two of them cross, and between two stops nothing changes but where the lines are, so what's between one line and the next is a
//! flat-sided piece. No two pieces lie over one another and nothing's left between them.

use glengine::glam::{Vec2, Vec2Swizzles};

/// Closer than this, m, two lines are the same one.
const SAME: f32 = 0.001;

pub struct Piece<K> {
    pub what: K,
    /// Going round the way that comes to more than nothing by `area`.
    pub ring: Vec<Vec2>,
}

/// A stretch of the line between two different things.
pub struct Seam<K> {
    pub ends: [Vec2; 2],
    /// What's on either side, and the way from the first to the second.
    pub sides: [K; 2],
    pub across: Vec2,
}

/// How much an outline goes round, square metres, less than nothing if it goes the other way. It's reckoned from one of its own corners:
/// a kilometre from the middle of the town there's no telling a hand's breadth from nothing otherwise.
pub fn area(ring: &[Vec2]) -> f32 {
    0.5 * (2..ring.len()).map(|k| (ring[k - 1] - ring[0]).perp_dot(ring[k] - ring[0])).sum::<f32>()
}

/// A line that's swept over, from its near end to its far one.
#[derive(Clone, Copy)]
struct Line {
    a: Vec2,
    b: Vec2,
    /// Which outline it's part of: `EDGE` for the patch's own.
    of: usize,
}

const EDGE: usize = usize::MAX;

impl Line {
    fn at(&self, y: f32) -> f32 {
        self.a.x + (self.b.x - self.a.x) * ((y - self.a.y) / (self.b.y - self.a.y)).clamp(0.0, 1.0)
    }
}

/// A piece or a seam that's still going on.
struct Open<K> {
    what: K,
    lines: [usize; 2],
    from: f32,
}

/// Cuts up `within`, which is convex, between the outlines `laid`, the later of them on top, with `base` where there are none.
pub fn cut<K: Copy + PartialEq>(within: &[Vec2], base: K, laid: &[(K, &[Vec2])]) -> (Vec<Piece<K>>, Vec<Seam<K>>) {
    // swept along the way the lines mostly go, or a road going across it would be all thin slices
    let [mut along, mut over] = [0.0, 0.0];
    let (low, high) = within.iter().fold((Vec2::MAX, Vec2::MIN), |(low, high), &p| (low.min(p), high.max(p)));
    for (_, ring) in laid {
        for (k, &a) in ring.iter().enumerate() {
            let b = ring[(k + 1) % ring.len()];
            if a.min(b).cmple(high).all() && a.max(b).cmpge(low).all() {
                let size = (a.clamp(low, high) - b.clamp(low, high)).abs();
                along += size.x;
                over += size.y;
            }
        }
    }
    let turned = along > over;
    let turn = |p: Vec2| if turned { p.yx() } else { p };
    let (low, high) = (turn(low), turn(high));

    let mut lines: Vec<Line> = Vec::new();
    let mut stops = vec![low.y, high.y];
    let mut add = |a: Vec2, b: Vec2, of: usize| {
        if a.y.min(b.y) > high.y || a.y.max(b.y) < low.y || a.x.min(b.x) > high.x {
            return;
        }
        stops.extend([a, b].into_iter().filter(|p| p.y > low.y && p.y < high.y && p.x > low.x - SAME).map(|p| p.y));
        if a.y != b.y {
            lines.push(if a.y < b.y { Line { a, b, of } } else { Line { a: b, b: a, of } });
        }
    };
    for (k, &a) in within.iter().enumerate() {
        add(turn(a), turn(within[(k + 1) % within.len()]), EDGE);
    }
    for (of, (_, ring)) in laid.iter().enumerate() {
        for (k, &a) in ring.iter().enumerate() {
            add(turn(a), turn(ring[(k + 1) % ring.len()]), of);
        }
    }
    for (k, p) in lines.iter().enumerate() {
        for q in &lines[k + 1..] {
            let (from, to) = (p.a.y.max(q.a.y), p.b.y.min(q.b.y));
            if to <= from || p.a.x.max(p.b.x) < low.x && q.a.x.max(q.b.x) < low.x {
                continue;
            }
            let (before, after) = (p.at(from) - q.at(from), p.at(to) - q.at(to));
            if before * after < 0.0 {
                stops.push(from + (to - from) * before / (before - after));
            }
        }
    }
    stops.sort_by(f32::total_cmp);
    let mut kept: Vec<f32> = Vec::with_capacity(stops.len());
    for y in stops {
        if kept.last().is_none_or(|&last| y - last > SAME) {
            kept.push(y);
        }
    }
    if let Some(last) = kept.last_mut() {
        *last = high.y;
    }

    let (mut pieces, mut seams) = (Vec::new(), Vec::new());
    let (mut open, mut parted): (Vec<Open<K>>, Vec<Open<[K; 2]>>) = (Vec::new(), Vec::new());
    let close = |pieces: &mut Vec<Piece<K>>, piece: &Open<K>, to: f32| {
        let [left, right] = piece.lines.map(|k| lines[k]);
        // where the two cross they can be a hair past one another at the stop
        let ends = |y: f32| { let (l, r) = (left.at(y), right.at(y)); if r < l { [0.5 * (l + r); 2] } else { [l, r] } };
        let ([a, b], [c, d]) = (ends(piece.from), ends(to));
        let mut ring = vec![Vec2::new(a, piece.from), Vec2::new(b, piece.from), Vec2::new(d, to), Vec2::new(c, to)];
        ring.dedup_by(|a, b| a.distance_squared(*b) < SAME * SAME);
        if ring.len() > 2 && ring[0].distance_squared(ring[ring.len() - 1]) < SAME * SAME {
            ring.pop();
        }
        if ring.len() > 2 && area(&ring).abs() > 1e-4 {
            pieces.push(Piece { what: piece.what, ring });
        }
    };
    let part = |seams: &mut Vec<Seam<K>>, seam: &Open<[K; 2]>, to: f32| {
        let line = lines[seam.lines[0]];
        let ends = [Vec2::new(line.at(seam.from), seam.from), Vec2::new(line.at(to), to)];
        let way = (line.b - line.a).normalize();
        seams.push(Seam { ends, sides: seam.what, across: Vec2::new(way.y, -way.x) });
    };
    let mut inside = vec![false; laid.len()];
    let mut before: Vec<(f32, f32, K)> = Vec::new();
    for pair in kept.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let middle = 0.5 * (from + to);
        let mut here: Vec<(f32, usize)> = lines.iter().enumerate().filter(|(_, line)| line.a.y <= middle && line.b.y > middle).map(|(k, line)| (line.at(middle), k)).collect();
        here.sort_by(|a, b| a.0.total_cmp(&b.0));
        let edges: Vec<usize> = here.iter().map(|&(_, k)| k).filter(|&k| lines[k].of == EDGE).collect();
        let (Some(&left), Some(&right)) = (edges.first(), edges.last()) else { continue };
        let (start, end) = (lines[left].at(middle), lines[right].at(middle));
        inside.fill(false);
        let on_top = |inside: &[bool]| inside.iter().rposition(|&inside| inside).map_or(base, |k| laid[k].0);
        // the lines something changes at, and what's after each
        let mut runs: Vec<(usize, K)> = Vec::new();
        for &(x, k) in &here {
            if lines[k].of == EDGE {
                continue;
            }
            if x >= end - SAME {
                break;
            }
            inside[lines[k].of] ^= true;
            let what = on_top(&inside);
            if x <= start + SAME {
                runs = vec![(left, what)];
                continue;
            }
            if runs.is_empty() {
                runs.push((left, base));
            }
            let last = runs.len() - 1;
            let near = |k: usize| (lines[k].at(middle) - x).abs() < SAME;
            if near(runs[last].0) && last > 0 {
                runs[last].1 = what;
                if runs[last - 1].1 == what {
                    runs.pop();
                }
            } else if runs[last].1 != what {
                runs.push((k, what));
            }
        }
        if runs.is_empty() {
            runs.push((left, base));
        }
        let ends = |k: usize| [runs[k].0, runs.get(k + 1).map_or(right, |next| next.0)];
        // what was going on and doesn't here
        open.retain(|piece| {
            let on = (0..runs.len()).any(|k| runs[k].1 == piece.what && ends(k) == piece.lines);
            if !on {
                close(&mut pieces, piece, from);
            }
            on
        });
        parted.retain(|seam| {
            let on = runs.windows(2).any(|two| seam.what == [two[0].1, two[1].1] && seam.lines[0] == two[1].0);
            if !on {
                part(&mut seams, seam, from);
            }
            on
        });
        for (k, &(_, what)) in runs.iter().enumerate() {
            if !open.iter().any(|piece| piece.what == what && piece.lines == ends(k)) {
                open.push(Open { what, lines: ends(k), from });
            }
        }
        for two in runs.windows(2) {
            let (what, line) = ([two[0].1, two[1].1], two[1].0);
            if !parted.iter().any(|seam| seam.what == what && seam.lines[0] == line) {
                parted.push(Open { what, lines: [line; 2], from });
            }
        }
        // and where one thing stops square across the sweep and another starts
        for &(a, b, was) in &before {
            for (k, &(_, what)) in runs.iter().enumerate() {
                let [l, r] = ends(k).map(|k| lines[k].at(from));
                let (l, r) = (l.max(a), r.min(b));
                if what != was && r - l > 0.02 {
                    seams.push(Seam { ends: [Vec2::new(l, from), Vec2::new(r, from)], sides: [was, what], across: Vec2::Y });
                }
            }
        }
        before = (0..runs.len()).map(|k| { let [l, r] = ends(k).map(|k| lines[k].at(to)); (l, r, runs[k].1) }).collect();
    }
    open.iter().for_each(|piece| close(&mut pieces, piece, high.y));
    parted.iter().for_each(|seam| part(&mut seams, seam, high.y));
    for piece in &mut pieces {
        piece.ring.iter_mut().for_each(|p| *p = turn(*p));
        if area(&piece.ring) < 0.0 {
            piece.ring.reverse();
        }
    }
    for seam in &mut seams {
        seam.ends = seam.ends.map(turn);
        seam.across = turn(seam.across);
    }
    (joined(pieces), seams)
}

/// Puts two pieces of the same thing together again wherever that makes one with no dent in it.
fn joined<K: Copy + PartialEq>(mut pieces: Vec<Piece<K>>) -> Vec<Piece<K>> {
    let same = |a: Vec2, b: Vec2| a.distance_squared(b) < 0.25 * SAME * SAME;
    let together = |p: &[Vec2], q: &[Vec2]| -> Option<Vec<Vec2>> {
        let (n, m) = (p.len(), q.len());
        for i in 0..n {
            let (a, b) = (p[i], p[(i + 1) % n]);
            let Some(j) = (0..m).find(|&j| same(q[j], b) && same(q[(j + 1) % m], a)) else { continue };
            let mut ring: Vec<Vec2> = (0..n).map(|k| p[(i + 1 + k) % n]).collect();
            ring.extend((2..m).map(|k| q[(j + k) % m]));
            // corners that aren't any more
            let mut k = 0;
            while k < ring.len() && ring.len() > 3 {
                let len = ring.len();
                let (a, b, c) = (ring[(k + len - 1) % len], ring[k], ring[(k + 1) % len]);
                let bend = (b - a).perp_dot(c - b);
                if bend < -1e-3 * (b - a).length() * (c - b).length().max(0.05) {
                    return None;
                }
                if bend.abs() < 1e-4 * (c - a).length() {
                    ring.remove(k);
                } else {
                    k += 1;
                }
            }
            return Some(ring);
        }
        None
    };
    let mut k = 0;
    while k < pieces.len() {
        let found = (k + 1..pieces.len()).filter(|&other| pieces[other].what == pieces[k].what).find_map(|other| Some((other, together(&pieces[k].ring, &pieces[other].ring)?)));
        match found {
            Some((other, ring)) => {
                pieces[k].ring = ring;
                pieces.swap_remove(other);
            }
            None => k += 1,
        }
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(low: f32, high: f32) -> Vec<Vec2> {
        vec![Vec2::new(low, low), Vec2::new(high, low), Vec2::new(high, high), Vec2::new(low, high)]
    }

    fn holds(ring: &[Vec2], at: Vec2, slack: f32) -> bool {
        (0..ring.len()).all(|k| (ring[(k + 1) % ring.len()] - ring[k]).normalize_or_zero().perp_dot(at - ring[k]) >= -slack)
    }

    #[test]
    fn a_road_across_a_square_leaves_three_pieces() {
        let road = [Vec2::new(-5.0, 2.0), Vec2::new(15.0, 4.0), Vec2::new(15.0, 7.0), Vec2::new(-5.0, 5.0)];
        let (pieces, seams) = cut(&square(0.0, 8.0), 0, &[(1, &road)]);
        assert_eq!(pieces.len(), 3, "{:?}", pieces.iter().map(|p| (p.what, p.ring.clone())).collect::<Vec<_>>());
        assert_eq!(seams.len(), 2);
    }

    #[test]
    fn pieces_cover_a_square_once_and_are_what_lies_on_top() {
        let mut rng = glengine::physics::Rng::new(5);
        for _ in 0..400 {
            let rings: Vec<(usize, Vec<Vec2>)> = (0..7)
                .map(|k| {
                    let (at, turn) = (Vec2::new(rng.range(-3.0, 11.0), rng.range(-3.0, 11.0)), Vec2::from_angle(rng.range(0.0, 6.3)));
                    let (long, wide) = (rng.range(0.3, 9.0), rng.range(0.1, 4.0));
                    (k % 3 + 1, [(-long, -wide), (long, -wide), (long, wide), (-long, wide)].map(|p| at + turn.rotate(Vec2::from(p))).to_vec())
                })
                .collect();
            let laid: Vec<(usize, &[Vec2])> = rings.iter().map(|(what, ring)| (*what, ring.as_slice())).collect();
            let (pieces, _) = cut(&square(0.0, 8.0), 0, &laid);
            let covered: f32 = pieces.iter().map(|piece| area(&piece.ring)).sum();
            assert!((covered - 64.0).abs() < 0.02, "{covered} of 64 square metres are covered");
            for _ in 0..60 {
                let at = Vec2::new(rng.range(0.0, 8.0), rng.range(0.0, 8.0));
                if rings.iter().any(|(_, ring)| (0..4).any(|k| (ring[(k + 1) % 4] - ring[k]).normalize().perp_dot(at - ring[k]).abs() < 0.004)) {
                    continue;
                }
                let on_top = rings.iter().rev().find(|(_, ring)| holds(ring, at, 0.0)).map_or(0, |(what, _)| *what);
                // to within the 2 mm that what's solid of one laps over the next (see `works::LAP`)
                let there = |slack: f32| pieces.iter().filter(|piece| holds(&piece.ring, at, slack)).map(|piece| piece.what).collect::<Vec<usize>>();
                assert!(there(0.002).contains(&on_top) && there(-0.002).len() <= 1, "at {at} there's {:?} and {on_top} on top", there(0.002));
            }
        }
    }
}
