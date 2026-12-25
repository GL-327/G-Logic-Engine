//! What's still joined to what inside a person: their body as cells, each knowing which piece it's gone with,
//! whether it's still there, and which of its neighbors something has come between. A wound takes cells out
//! and cuts them apart, and whatever can't be reached through flesh any more has come off.

use crate::hand;
use glam::{UVec3, Vec3};
use glengine_render::{Bounded, Tissue};
use rayon::prelude::*;

/// The same for every build: finer cells wait for the quality levels.
pub(crate) const CELL: f32 = 0.006;
/// The least room the grid covers, m: what the man needed, which a build's own outline can only add to.
pub(crate) const LEAST: (Vec3, Vec3) = (Vec3::new(-0.27, -0.03, -0.17), Vec3::new(0.27, 1.78, 0.24));
const NOWHERE: u32 = u32::MAX;

/// The cells of a standing body.
pub(crate) struct Cells {
    /// The corner of the grid, which is as big as the body's build needs.
    low: Vec3,
    size: UVec3,
    /// For each place in the grid, which segment's it is and its number among them, or `NOWHERE`.
    at: Vec<(u8, u32)>,
    /// Each segment's, and the corners of the box they're in.
    pub(crate) of: Vec<Vec<Cell>>,
    pub(crate) within: Vec<(Vec3, Vec3)>,
    /// The middle of each segment's cells. Working one out takes four divisions, and a wound asks for tens of thousands.
    middles: Vec<Vec<Vec3>>,
    /// The cells of the same segment either side of each of its own along x, y and z, or `NOWHERE` (see `next`).
    beside: Vec<Vec<[u32; 6]>>,
}

#[derive(Clone, Copy)]
pub(crate) struct Cell {
    /// Where in the grid.
    at: u32,
    /// Which finger or toe bone it's on (see `hand::digit`).
    pub(crate) digit: u8,
    pub(crate) tissue: Tissue,
    pub(crate) depth: f32,
}

impl Cells {
    /// The grid fills the box from `low` to `high`. `segment_of` says which segment a point is in.
    pub(crate) fn build(anatomy: &Bounded, (low, high): (Vec3, Vec3), segments: usize, segment_of: impl Fn(Vec3) -> usize + Sync) -> Cells {
        let size = ((high - low) / CELL).ceil().as_uvec3();
        let count = (size.x * size.y * size.z) as usize;
        let middle = |i: usize| {
            let i = i as u32;
            low + (UVec3::new(i % size.x, i / size.x % size.y, i / size.x / size.y).as_vec3() + 0.5) * CELL
        };
        let filled: Vec<Option<(usize, Cell)>> = (0..count)
            .into_par_iter()
            .map(|i| {
                let p = middle(i);
                let depth = anatomy.depth(p);
                (depth > 0.0015).then(|| {
                    let segment = segment_of(p);
                    (segment, Cell { at: i as u32, digit: hand::digit(segment, p), tissue: anatomy.tissue_at(p, depth), depth })
                })
            })
            .collect();
        let filled = Cells::joined_up(filled, size, segments);
        let mut of = vec![Vec::new(); segments];
        let at = filled
            .into_iter()
            .map(|cell| match cell {
                Some((s, cell)) => {
                    of[s].push(cell);
                    (s as u8, of[s].len() as u32 - 1)
                }
                None => (u8::MAX, NOWHERE),
            })
            .collect();
        let mut cells = Cells { low, size, at, of, within: Vec::new(), middles: Vec::new(), beside: Vec::new() };
        cells.middles = cells.of.iter().map(|of| of.iter().map(|cell| middle(cell.at as usize)).collect()).collect();
        cells.beside = (0..segments)
            .map(|s| {
                let own = |k: usize, axis: usize, back: bool| cells.next(s, k, axis, back).filter(|n| n.0 == s).map_or(NOWHERE, |n| n.1 as u32);
                (0..cells.of[s].len()).into_par_iter().map(|k| std::array::from_fn(|side| own(k, side / 2, side % 2 == 1))).collect()
            })
            .collect();
        cells.within = (0..segments)
            .map(|s| (0..cells.of[s].len()).map(|k| cells.middle(s, k)).fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(p - CELL), high.max(p + CELL))))
            .collect();
        cells
    }

    /// Where segments meet, a few cells can end up cut off from the rest of their own by another's. They go to that
    /// one, or the first wound anywhere in their segment would find them joined to nothing.
    fn joined_up(mut filled: Vec<Option<(usize, Cell)>>, size: UVec3, segments: usize) -> Vec<Option<(usize, Cell)>> {
        let strides = [1, size.x as usize, (size.x * size.y) as usize];
        let around = |i: usize| strides.into_iter().flat_map(move |s| [i.checked_sub(s), Some(i + s)]).flatten();
        for _ in 0..3 {
            let mut lump = vec![NOWHERE; filled.len()];
            let mut sizes: Vec<(usize, usize)> = Vec::new();
            for start in 0..filled.len() {
                let Some((segment, _)) = filled[start].filter(|_| lump[start] == NOWHERE) else { continue };
                let id = sizes.len() as u32;
                lump[start] = id;
                let mut found = vec![start];
                let mut k = 0;
                while k < found.len() {
                    for j in around(found[k]) {
                        if lump.get(j) == Some(&NOWHERE) && filled[j].is_some_and(|c| c.0 == segment) {
                            lump[j] = id;
                            found.push(j);
                        }
                    }
                    k += 1;
                }
                sizes.push((segment, found.len()));
            }
            let most: Vec<usize> = (0..segments).map(|s| sizes.iter().filter(|l| l.0 == s).map(|l| l.1).max().unwrap_or(0)).collect();
            let strays: Vec<(usize, usize)> = (0..filled.len())
                .filter(|&i| lump[i] != NOWHERE && sizes[lump[i] as usize].1 < most[sizes[lump[i] as usize].0])
                .filter_map(|i| Some((i, around(i).filter_map(|j| filled.get(j)?.map(|c| c.0)).find(|&s| s != sizes[lump[i] as usize].0)?)))
                .collect();
            if strays.is_empty() {
                break;
            }
            for (i, to) in strays {
                filled[i].as_mut().unwrap().0 = to;
            }
        }
        filled
    }

    pub(crate) fn middle(&self, segment: usize, cell: usize) -> Vec3 {
        self.middles[segment][cell]
    }

    /// The box the grid fills.
    #[cfg(test)]
    pub(crate) fn corners(&self) -> (Vec3, Vec3) {
        (self.low, self.low + self.size.as_vec3() * CELL)
    }

    /// The cell at a point, if it's in the body: its segment and number.
    pub(crate) fn at(&self, p: Vec3) -> Option<(usize, usize)> {
        let c = ((p - self.low) / CELL).floor();
        if c.cmplt(Vec3::ZERO).any() || c.cmpge(self.size.as_vec3()).any() {
            return None;
        }
        let c = c.as_uvec3();
        let (s, k) = self.at[((c.z * self.size.y + c.y) * self.size.x + c.x) as usize];
        (k != NOWHERE).then_some((s as usize, k as usize))
    }

    /// The cell at a point, or the nearest one within a couple of cells for a point of the skin: its segment
    /// and number. Only one that `fit`.
    pub(crate) fn near(&self, p: Vec3, fit: impl Fn(usize, usize) -> bool) -> Option<(usize, usize)> {
        let g = (p - self.low) / CELL;
        let fits = |c: UVec3| {
            if !c.cmplt(self.size).all() {
                return None;
            }
            let (s, k) = self.at[((c.z * self.size.y + c.y) * self.size.x + c.x) as usize];
            (k != NOWHERE && fit(s as usize, k as usize)).then_some((s as usize, k as usize))
        };
        if let Some(found) = fits(g.floor().as_ivec3().as_uvec3()) {
            return Some(found);
        }
        let mut best: Option<(f32, (usize, usize))> = None;
        let axes = |v: f32| [-2.0, -1.0, 0.0, 1.0, 2.0].map(|d| (v + d).floor() as i32 as u32);
        let (xs, ys, zs) = (axes(g.x), axes(g.y), axes(g.z));
        for ring in 1..=2 {
            let low = 2 - ring;
            let high = 2 + ring;
            let inside = |i| i > 0 && i < high - low;
            for (z, &cz) in zs[low..=high].iter().enumerate() {
                for (y, &cy) in ys[low..=high].iter().enumerate() {
                    for (x, &cx) in xs[low..=high].iter().enumerate() {
                        if inside(x) && inside(y) && inside(z) {
                            continue;
                        }
                        let c = UVec3::new(cx, cy, cz);
                        if let Some(found) = fits(c) {
                            let off = (c.as_vec3() + 0.5).distance_squared(g);
                            if best.is_none_or(|b| off < b.0) {
                                best = Some((off, found));
                            }
                        }
                    }
                }
            }
            if best.is_some() {
                break;
            }
        }
        best.map(|b| b.1)
    }

    /// A segment's cells whose middles can be in the box from `low` to `high`, in the order they're numbered. A segment has fifty
    /// thousand, and what goes through it is near a few hundred of them.
    pub(crate) fn in_box(&self, segment: usize, low: Vec3, high: Vec3) -> Vec<usize> {
        let low = ((low - self.low) / CELL - 1.0).floor().max(Vec3::ZERO).as_uvec3();
        let high = ((high - self.low) / CELL + 1.0).floor().max(Vec3::ZERO).as_uvec3().min(self.size - 1);
        let mut found = Vec::new();
        for z in low.z..=high.z {
            for y in low.y..=high.y {
                let row = ((z * self.size.y + y) * self.size.x) as usize;
                let cells = self.at.get(row + low.x as usize..=row + high.x as usize).unwrap_or_default();
                found.extend(cells.iter().filter(|&&(s, k)| k != NOWHERE && s as usize == segment).map(|&(_, k)| k as usize));
            }
        }
        found
    }

    /// Whether any cell within `reach` of a point each way is one that `fit`s.
    pub(crate) fn any_within(&self, p: Vec3, reach: f32, fit: impl Fn(usize, usize) -> bool) -> bool {
        let low = ((p - reach - self.low) / CELL).floor().max(Vec3::ZERO).as_uvec3();
        let high = ((p + reach - self.low) / CELL).floor().max(Vec3::ZERO).as_uvec3().min(self.size - 1);
        (low.z..=high.z).any(|z| {
            (low.y..=high.y).any(|y| {
                let row = ((z * self.size.y + y) * self.size.x) as usize;
                (low.x..=high.x).any(|x| {
                    let (s, k) = self.at[row + x as usize];
                    k != NOWHERE && fit(s as usize, k as usize)
                })
            })
        })
    }

    /// The cell next along `axis` from one, whichever segment's, unless it's across from one finger to another.
    fn next(&self, segment: usize, cell: usize, axis: usize, back: bool) -> Option<(usize, usize)> {
        let here = self.of[segment][cell];
        let stride = [1, self.size.x, self.size.x * self.size.y][axis];
        let j = if back { here.at.checked_sub(stride)? } else { here.at + stride };
        let &(s, k) = self.at.get(j as usize).filter(|c| c.1 != NOWHERE)?;
        let finger = |digit: u8| digit.div_ceil(2);
        let (one, other) = (finger(here.digit), finger(self.of[s as usize][k as usize].digit));
        (one == other || one == 0 || other == 0).then_some((s as usize, k as usize))
    }

    /// Which of a segment's cells are within so many steps of `from`.
    pub(crate) fn round(&self, segment: usize, from: &[u32], steps: usize) -> Vec<bool> {
        let mut round = vec![false; self.of[segment].len()];
        from.iter().for_each(|&k| round[k as usize] = true);
        let mut edge: Vec<usize> = from.iter().map(|&k| k as usize).collect();
        for _ in 0..steps {
            let mut next = Vec::new();
            for k in edge {
                for (axis, back) in [(0, false), (0, true), (1, false), (1, true), (2, false), (2, true)] {
                    if let Some((_, j)) = self.next(segment, k, axis, back).filter(|&(s, j)| s == segment && !round[j]) {
                        round[j] = true;
                        next.push(j);
                    }
                }
            }
            edge = next;
        }
        round
    }

    /// Every place a cell of segment `a` touches one of `b`: the two of them, then the axis and whether `b`'s
    /// is the lower.
    pub(crate) fn touching(&self, a: usize, b: usize) -> Vec<(u32, u32, u8, bool)> {
        let mut touching = Vec::new();
        for k in 0..self.of[a].len() {
            for axis in 0..3 {
                for back in [false, true] {
                    if let Some((_, j)) = self.next(a, k, axis, back).filter(|n| n.0 == b) {
                        touching.push((k as u32, j as u32, axis as u8, back));
                    }
                }
            }
        }
        touching
    }
}

/// One segment of a person, once something's been through it.
#[derive(Clone)]
pub(crate) struct Held {
    /// Which piece each cell's gone with.
    pub(crate) owner: Vec<u16>,
    pub(crate) gone: Vec<bool>,
    /// Which of the next cells along x, y and z something has come between, a bit each.
    cut: Vec<u8>,
}

impl Held {
    pub(crate) fn whole(cells: &Cells, segment: usize) -> Held {
        let count = cells.of[segment].len();
        Held { owner: vec![segment as u16; count], gone: vec![false; count], cut: vec![0; count] }
    }

    /// Takes out every cell that's `mine` and `takes` says is gone, and cuts it apart from the next ones along
    /// where `parts` says something passed between, looking only between `low` and `high`. Returns which went and
    /// which pieces need checking for loose parts.
    pub(crate) fn damage(
        &mut self,
        cells: &Cells,
        segment: usize,
        (low, high): (Vec3, Vec3),
        mine: impl Fn(usize) -> bool + Sync,
        takes: impl Fn(Vec3, &Cell) -> bool + Sync,
        parts: impl Fn((Vec3, &Cell), (Vec3, &Cell)) -> bool + Sync,
    ) -> (Vec<u32>, Vec<u16>) {
        let (low, high) = (low - CELL, high + CELL);
        // what it does to each cell: takes it, or comes between it and the next along these axes
        let near = cells.in_box(segment, low, high);
        // a bullet's hole is near a few hundred, done before other threads would have begun
        let share = if near.len() < 2048 { near.len().max(1) } else { 256 };
        let done: Vec<(usize, Option<u8>)> = near
            .into_par_iter()
            .with_min_len(share)
            .filter_map(|k| {
                let p = cells.middle(segment, k);
                if self.gone[k] || p.cmplt(low).any() || p.cmpgt(high).any() || !mine(k) {
                    return None;
                }
                let cell = &cells.of[segment][k];
                if takes(p, cell) {
                    return Some((k, None));
                }
                let cut = (0..3).filter(|&axis| {
                    self.cut[k] >> axis & 1 == 0
                        && cells.next(segment, k, axis, false).is_some_and(|(s, j)| {
                            (s != segment || !self.gone[j]) && parts((p, cell), (p + Vec3::AXES[axis] * CELL, &cells.of[s][j]))
                        })
                });
                Some((k, Some(cut.fold(0, |cut, axis| cut | 1 << axis)))).filter(|d| d.1 != Some(0))
            })
            .collect();
        let mut went = Vec::new();
        let mut changed = Vec::new();
        for (k, cut) in done {
            match cut {
                Some(cut) => self.cut[k] |= cut,
                None => {
                    self.gone[k] = true;
                    went.push(k as u32);
                }
            }
            if !changed.contains(&self.owner[k]) {
                changed.push(self.owner[k]);
            }
        }
        changed.sort_unstable();
        (went, changed)
    }

    /// Whether something's come between a cell and the next along `axis`.
    pub(crate) fn parted(&self, cell: usize, axis: u8) -> bool {
        self.cut[cell] >> axis & 1 == 1
    }

    /// The cells of `piece` in the lumps they've come into, biggest first.
    pub(crate) fn lumps(&self, cells: &Cells, segment: usize, piece: u16) -> Vec<Vec<u32>> {
        let mut seen: Vec<bool> = self.owner.iter().zip(&self.gone).map(|(&o, &gone)| o != piece || gone).collect();
        let mut lumps = Vec::new();
        for start in 0..seen.len() {
            if seen[start] {
                continue;
            }
            seen[start] = true;
            let mut lump = vec![start as u32];
            let mut k = 0;
            while k < lump.len() {
                let here = lump[k] as usize;
                k += 1;
                for (side, &there) in cells.beside[segment][here].iter().enumerate() {
                    if there == NOWHERE || seen[there as usize] {
                        continue;
                    }
                    let between = if side % 2 == 1 { self.cut[there as usize] } else { self.cut[here] };
                    if between >> (side / 2) & 1 == 0 {
                        seen[there as usize] = true;
                        lump.push(there);
                    }
                }
            }
            lumps.push(lump);
        }
        lumps.sort_by_key(|l| std::cmp::Reverse(l.len()));
        lumps
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flesh::man;

    const THIGH: usize = 4;

    #[test]
    fn a_person_is_all_there_to_start_with() {
        let cells = &man().cells;
        for (segment, of) in cells.of.iter().enumerate() {
            assert!(of.len() > 400, "segment {segment} has {} cells", of.len());
            let lumps = Held::whole(cells, segment).lumps(cells, segment, segment as u16);
            assert!(lumps[0].len() * 100 > of.len() * 98, "segment {segment} comes in {} lumps, the biggest {} of {}", lumps.len(), lumps[0].len(), of.len());
        }
        let litres: f32 = cells.of.iter().map(|of| of.len() as f32).sum::<f32>() * CELL.powi(3) * 1000.0;
        assert!((55.0..85.0).contains(&litres), "{litres} L of them");
    }

    #[test]
    fn a_box_gives_all_thats_in_it_in_order() {
        let cells = &man().cells;
        let (low, high) = cells.within[THIGH];
        for (a, b) in [(0.4, 0.45), (0.1, 0.3), (-1.0, 0.2), (0.7, 3.0)] {
            let (low, high) = (low.lerp(high, a), low.lerp(high, b));
            let inside = |&k: &usize| cells.middle(THIGH, k).cmpge(low).all() && cells.middle(THIGH, k).cmple(high).all();
            let found = cells.in_box(THIGH, low, high);
            let all: Vec<usize> = (0..cells.of[THIGH].len()).filter(inside).collect();
            assert!(found.is_sorted());
            assert_eq!(found.iter().copied().filter(inside).collect::<Vec<_>>(), all, "{a} to {b} of the way across it");
            assert!(found.len() < cells.of[THIGH].len() / 4, "it went through {} to find {}", found.len(), all.len());
        }
    }

    #[test]
    fn a_cut_right_through_makes_two() {
        let cells = &man().cells;
        let mut held = Held::whole(cells, THIGH);
        let everywhere = (Vec3::splat(-2.0), Vec3::splat(2.0));
        held.damage(cells, THIGH, everywhere, |_| true, |_, _| false, |(a, _), (b, _)| (a.y > 0.7) != (b.y > 0.7));
        assert_eq!(held.lumps(cells, THIGH, THIGH as u16).iter().filter(|l| l.len() > 500).count(), 2);
        // and one that leaves a strip at the back doesn't
        let mut held = Held::whole(cells, THIGH);
        held.damage(cells, THIGH, everywhere, |_| true, |_, _| false, |(a, _), (b, _)| (a.y > 0.7) != (b.y > 0.7) && a.z > -0.04);
        assert_eq!(held.lumps(cells, THIGH, THIGH as u16).iter().filter(|l| l.len() > 500).count(), 1);
    }

    #[test]
    fn a_finger_comes_off_by_itself() {
        let cells = &man().cells;
        let hand = 9;
        let mut held = Held::whole(cells, hand);
        let across = |p: Vec3| p.y > 0.755;
        held.damage(cells, hand, (Vec3::splat(-2.0), Vec3::splat(2.0)), |_| true, |_, _| false, |(a, _), (b, _)| across(a) != across(b) && a.z > 0.025 && a.z < 0.043);
        let lumps = held.lumps(cells, hand, hand as u16);
        assert!(lumps.len() >= 2 && (15..200).contains(&lumps[1].len()), "{:?}", lumps.iter().map(|l| l.len()).collect::<Vec<_>>());
        let fingers: Vec<u8> = lumps[1].iter().map(|&k| cells.of[hand][k as usize].digit.div_ceil(2)).collect();
        assert!(fingers.iter().all(|&d| d == fingers[0] && d > 0), "{fingers:?}");
    }
}
