//! Blood lying on someone: how deep it is over every bit of their skin that has any, kept at the corners of cells a
//! millimetre and a half wide in the standing body's space, the frame the skin's own pattern is drawn in, so it goes
//! wherever the skin does. Cells are made in blocks where there's blood to keep, and the card draws from those (see
//! `Renderer::write_film`), so blood running down someone costs what the blood does and not what their skin does.

use glam::{IVec3, Vec3};
use glengine_physics::{HashMap, HashSet};
use glengine_render::{FilmBlock, Renderer, FILM_CELL, FILM_CELLS, FILM_DEEP, FILM_EDGE};

/// Seconds in a tick of the clock that says when blood was last wetted. Keep in step with `FILM_TICK` in gbuffer.wgsl.
pub(crate) const TICK: f32 = 15.0;
/// The latest a corner can be stamped, and how many ticks every stamp is put back by once the clock gets there. What's
/// older than that dried long before.
pub(crate) const LAST_TICK: f32 = 250.0;
pub(crate) const REWIND: u8 = 125;
/// Blocks one person has room for: someone soaked all over.
const MOST: usize = 9000;
const SIDE: i32 = FILM_CELLS + 1;

/// How deep a film `deep` m deep is, in what's kept: 0 to 1, of which the first `FILM_EDGE` is too little to stand.
pub(crate) fn told(deep: f32) -> f32 {
    (FILM_EDGE + deep / FILM_DEEP).min(1.0)
}

/// A drop standing or sliding on the skin, drawn with the film it's on but not part of it: it leaves nothing where it
/// was but what it's wetted.
#[derive(Clone, Copy)]
pub(crate) struct Bead {
    /// Where its two ends are, how far across it is from its middle and how deep there, m.
    pub(crate) ends: [Vec3; 2],
    pub(crate) reach: f32,
    pub(crate) deep: f32,
}

#[derive(Clone)]
struct Block {
    corners: FilmBlock,
    /// It's changed since it was last sent.
    changed: bool,
}

#[derive(Clone, Default)]
pub(crate) struct Film {
    blocks: HashMap<IVec3, Block>,
    changed: Vec<IVec3>,
    pub(crate) beads: Vec<Bead>,
    /// The blocks drawn with a bead when they were last sent, which have to be sent again once it's gone.
    beaded: HashSet<IVec3>,
    /// Blocks with a film on them deep enough to be running still, and how long since they were last seen to, s.
    running: HashSet<IVec3>,
    since: f32,
    /// What the clock says now, 0 to `LAST_TICK`.
    pub(crate) now: f32,
}

/// The blocks that have a corner within `reach` of the line from `a` to `b`, or near enough.
fn blocks_near(a: Vec3, b: Vec3, reach: f32) -> impl Iterator<Item = IVec3> {
    let block = |p: Vec3, round: fn(Vec3) -> Vec3| round(p / FILM_CELL).as_ivec3();
    let (low, high) = (block(a.min(b) - reach, Vec3::ceil), block(a.max(b) + reach, Vec3::floor));
    // a corner on a block's far side is its neighbour's too
    let (low, high) = ((low - 1).div_euclid(IVec3::splat(FILM_CELLS)), high.div_euclid(IVec3::splat(FILM_CELLS)));
    (low.z..=high.z).flat_map(move |z| (low.y..=high.y).flat_map(move |y| (low.x..=high.x).map(move |x| IVec3::new(x, y, z))))
}

/// Goes over the corners of `block` that are within `reach` of the line from `a` to `b`, with each one's place in the
/// block and the square of how far off it is over that of `reach`, 0 to 1.
fn corners_near(block: IVec3, [a, b]: [Vec3; 2], reach: f32, mut each: impl FnMut(usize, f32)) {
    let corner = (block * FILM_CELLS).as_vec3() * FILM_CELL;
    let from = |low: f32, k: f32| (((low - reach - k) / FILM_CELL).ceil() as i32).clamp(0, SIDE);
    let to = |high: f32, k: f32| (((high + reach - k) / FILM_CELL).floor() as i32 + 1).clamp(0, SIDE);
    let (low, high) = (a.min(b), a.max(b));
    let along = b - a;
    let whole = along.length_squared().max(1e-12);
    for z in from(low.z, corner.z)..to(high.z, corner.z) {
        for y in from(low.y, corner.y)..to(high.y, corner.y) {
            for x in from(low.x, corner.x)..to(high.x, corner.x) {
                let p = corner + IVec3::new(x, y, z).as_vec3() * FILM_CELL - a;
                let off = (p - along * (p.dot(along) / whole).clamp(0.0, 1.0)).length_squared() / (reach * reach);
                if off < 1.0 {
                    each((x + SIDE * (y + SIDE * z)) as usize, off);
                }
            }
        }
    }
}

impl Film {
    pub(crate) fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    fn touch(&mut self, block: IVec3) -> Option<&mut Block> {
        if self.blocks.len() >= MOST && !self.blocks.contains_key(&block) {
            return None;
        }
        let held = self.blocks.entry(block).or_insert_with(|| Block { corners: [0; (SIDE * SIDE * SIDE) as usize], changed: false });
        if !held.changed {
            held.changed = true;
            self.changed.push(block);
        }
        Some(held)
    }

    /// Wets the skin along the line from `a` to `b`: `deep` m of blood along the middle of it, less towards `reach`
    /// either side. What's deeper there already stays. Narrower than a couple of cells across it can't be told.
    pub(crate) fn wet(&mut self, a: Vec3, b: Vec3, reach: f32, deep: f32) {
        let (most, stamp) = (told(deep) * 255.0, (self.now as u16) << 8);
        for block in blocks_near(a, b, reach) {
            let Some(held) = self.touch(block) else { continue };
            corners_near(block, [a, b], reach, |at, off| {
                let here = (most * (1.0 - off) * (1.0 - off)) as u16;
                let was = held.corners[at] & 0xff;
                // a good part of what's there is wetted again, whether or not it's any deeper
                if here * 2 > was {
                    held.corners[at] = stamp | was.max(here);
                }
            });
            if deep > HOLDS {
                self.running.insert(block);
            }
        }
    }

    /// How deep the blood is at `p`, as it's kept (see `told`).
    pub(crate) fn at(&self, p: Vec3) -> f32 {
        let cell = (p / FILM_CELL).round().as_ivec3();
        let block = cell.div_euclid(IVec3::splat(FILM_CELLS));
        let within = cell - block * FILM_CELLS;
        self.blocks.get(&block).map_or(0.0, |held| (held.corners[(within.x + SIDE * (within.y + SIDE * within.z)) as usize] & 0xff) as f32 / 255.0)
    }

    /// What's deeper than a film can stay on skin drains away down it over a second or so: a trickle's track is left
    /// thin and pale once what ran down it has gone by.
    pub(crate) fn drain(&mut self, dt: f32) {
        // a tenth of a second's draining is as little as shows
        self.since += dt;
        if self.since < 0.1 {
            return;
        }
        let holds = told(HOLDS) * 255.0;
        let keeps = (-std::mem::take(&mut self.since) / 1.2).exp();
        for block in std::mem::take(&mut self.running) {
            let Some(held) = self.blocks.get_mut(&block) else { continue };
            let mut still = false;
            for corner in &mut held.corners {
                let deep = (*corner & 0xff) as f32;
                if deep > holds + 1.0 {
                    *corner = (*corner & 0xff00) | (holds + (deep - holds) * keeps) as u16;
                    still = true;
                }
            }
            if still {
                self.running.insert(block);
                self.touch(block);
            }
        }
    }

    /// Puts every stamp back by `REWIND` ticks, with the clock.
    pub(crate) fn rewind(&mut self) {
        for (at, held) in &mut self.blocks {
            for corner in &mut held.corners {
                *corner = (*corner & 0xff) | (((*corner >> 8) as u8).saturating_sub(REWIND) as u16 * 256);
            }
            if !held.changed {
                held.changed = true;
                self.changed.push(*at);
            }
        }
    }

    /// Sends the card what's changed since last time, for `who`.
    pub(crate) fn show(&mut self, renderer: &mut Renderer, who: u32) {
        let mut beaded: HashMap<IVec3, Vec<usize>> = HashMap::default();
        for (k, bead) in self.beads.iter().enumerate() {
            for block in blocks_near(bead.ends[0], bead.ends[1], bead.reach) {
                beaded.entry(block).or_default().push(k);
            }
        }
        let was = std::mem::take(&mut self.beaded);
        self.beaded = beaded.keys().copied().collect();
        let mut send = std::mem::take(&mut self.changed);
        send.extend(self.beaded.iter().chain(&was).filter(|at| self.blocks.get(at).is_none_or(|held| !held.changed)));
        send.sort_unstable_by_key(|at| at.to_array());
        send.dedup();
        let stamp = (self.now as u16) << 8;
        for at in send {
            let mut corners = [0; (SIDE * SIDE * SIDE) as usize];
            if let Some(held) = self.blocks.get_mut(&at) {
                held.changed = false;
                corners = held.corners;
            }
            for &k in beaded.get(&at).into_iter().flatten() {
                let bead = &self.beads[k];
                let most = told(bead.deep) * 255.0;
                corners_near(at, bead.ends, bead.reach, |corner, off| {
                    // a cap, which meets the skin steeply, where a film thins out to it
                    let here = (most * (1.0 - off)) as u16;
                    if here > corners[corner] & 0xff {
                        corners[corner] = stamp | here;
                    }
                });
            }
            renderer.write_film(who, at, &corners);
        }
    }
}

/// How deep a film stays on upright skin, m: what ran off it and what's left clinging to its roughness. An estimate.
const HOLDS: f32 = 1.3e-4;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_of_blood_is_as_deep_all_along_it_and_across_blocks() {
        let mut film = Film::default();
        let (a, b) = (Vec3::new(0.05, 1.0, 0.1), Vec3::new(0.05, 1.03, 0.1));
        film.wet(a, b, 0.004, 4e-4);
        // three blocks long: nowhere along it is it broken or thinner by more than the cells are coarse
        for k in 0..=30 {
            let deep = film.at(a.lerp(b, k as f32 / 30.0));
            assert!(deep > told(4e-4) * 0.75, "{deep} at {k} mm");
        }
        assert_eq!(film.at(a + Vec3::X * 0.0065), 0.0);
        // a corner two blocks share says the same in both
        for (at, held) in &film.blocks {
            let Some(next) = film.blocks.get(&(*at + IVec3::Y)) else { continue };
            for z in 0..SIDE {
                for x in 0..SIDE {
                    assert_eq!(held.corners[(x + SIDE * (SIDE - 1 + SIDE * z)) as usize], next.corners[(x + SIDE * SIDE * z) as usize]);
                }
            }
        }
    }

    #[test]
    fn a_deep_film_drains_to_what_skin_holds_and_a_thin_one_stays() {
        let mut film = Film::default();
        let (deep, thin) = (Vec3::new(0.0, 1.0, 0.1), Vec3::new(0.1, 1.0, 0.1));
        film.wet(deep, deep, 0.005, 1e-3);
        film.wet(thin, thin, 0.005, 1e-4);
        let was = film.at(thin);
        for _ in 0..600 {
            film.drain(1.0 / 60.0);
        }
        assert!((film.at(deep) - told(HOLDS)).abs() < 0.03, "{}", film.at(deep));
        assert_eq!(film.at(thin), was);
        assert!(film.running.is_empty(), "it's still draining");
    }
}
