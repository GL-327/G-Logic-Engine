//! Wounds as what they are: places where there's no flesh any more. A blade, a bullet, a blow or a tear takes
//! out a shape, each tissue giving way to it in its own measure, so bone stands proud in the bottom of a
//! cut and muscle draws back from it. The walls of every wound are worked out from the body's own anatomy
//! less everything that's been taken out of it, so they can be any shape, run into each other and go on
//! being added to, and whatever is left joined to nothing comes off (see `cells`).

use crate::cells::{Cell, Held, CELL};
use crate::context::{Context, ObjectId};
use crate::flesh::{self, Blend, Flesh, Template};
use crate::gobbets::Stuff;
use crate::gore::Bleed;
use crate::hand;
use crate::human::JOINT_COUNT;
use crate::injury::Harm;
use crate::meshing::noise;
use crate::tear::{self, runs, Face};
use glam::{IVec3, Mat4, Vec2, Vec3};
use glengine_physics::{Hull, JointDesc, Part, Rng, Shape as Solid};
use glengine_render::{fat_depth, Anatomy, Bounded, Form, Tissue};
use rayon::prelude::*;
use glengine_physics::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};

/// What passed through.
#[derive(Clone)]
pub(crate) enum Shape {
    /// A blade's edge across this quad, `n` square to it.
    Gash { quad: [Vec3; 4], n: Vec3 },
    /// Along a path, crushed out so far round each point of it.
    Tunnel { path: Vec<(Vec3, f32)> },
    /// Torn across a face. If the bone went somewhere else, these are the bones there, which slide out of the
    /// flesh round them.
    Rip { face: Face, bones: Vec<Form> },
    /// Knocked or blown out round a point: this wide, and this deep along `out`.
    Crater { at: Vec3, out: Vec3, radius: f32, deep: f32 },
    /// Come away from `other`, the next segment, all along where they met.
    Parting { other: usize },
    /// Burst out to `reach` round a point, into lumps with these in the middle of them. A skull has a height too: the
    /// brain down to there goes whatever comes of the bone over it, and out of any lump that opens.
    Burst { at: Vec3, reach: f32, lumps: Vec<(Vec3, Fate)>, skull: Option<f32> },
}

/// What becomes of a lump of something that's burst.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fate {
    Stays,
    /// It breaks loose but for the skin between it and what stays, which it swings on.
    Hangs,
    Leaves,
    /// It goes to bits (see `gobbets`).
    Goes,
}

/// Something taken out of someone, in the template's frame.
#[derive(Clone)]
pub(crate) struct Carve {
    /// The template of whoever it's taken out of.
    pub(crate) template: Arc<Template>,
    pub(crate) shape: Shape,
    pub(crate) segment: usize,
    /// Which of the segment's cells it went anywhere near, if not all: the rest were on another piece that had
    /// already come off, or on a finger bent some other way.
    among: Among,
    edges: [(Vec3, f32); 4],
    pub(crate) seed: u32,
    pub(crate) low: Vec3,
    pub(crate) high: Vec3,
    /// How deep under the skin it stops, m, if it's an edge pressed in and not swung: that goes a set depth
    /// under the skin all along itself, however the body curves between its two ends.
    pub(crate) deep: f32,
    /// When it was made, s of the world's time: how long its walls have had to well up, set and dry.
    pub(crate) made: f32,
    /// The way and how fast bits of what it takes out leave, m/s in the world. None do if it's nothing.
    pub(crate) blow: Vec3,
}

/// Whether each of a segment's cells is one of those meant, unless they all are.
pub(crate) type Among = Option<Arc<Vec<bool>>>;

/// The furthest anything draws back from where it was cut, m.
const DRAWS_BACK: f32 = 0.012;
/// The lump that's still part of the body.
const STAYS: usize = usize::MAX;

/// The four planes that bound the sweep along the blade and at either end of it.
fn sweep_edges(quad: &[Vec3; 4], n: Vec3) -> [(Vec3, f32); 4] {
    let u = n.any_orthonormal_vector();
    let v = n.cross(u);
    let flat = |p: Vec3| Vec2::new(p.dot(u), p.dot(v));
    let corners = quad.map(flat);
    let turn = (corners[1] - corners[0]).perp_dot(corners[2] - corners[0]) + (corners[2] - corners[0]).perp_dot(corners[3] - corners[0]);
    std::array::from_fn(|k| {
        let (a, b) = (corners[k], corners[(k + 1) % 4]);
        let out = (b - a).perp().normalize_or_zero() * -turn.signum();
        (u * out.x + v * out.y, -out.dot(a))
    })
}

impl Carve {
    /// Through `pieces`, which are all of one segment, and only the part of a hand on finger bone `digit` (0 the
    /// palm) if it's one.
    pub(crate) fn new(flesh: &Flesh, pieces: &[usize], digit: Option<u8>, shape: Shape, seed: u64) -> Carve {
        Carve::through(flesh, pieces, Carve::among(flesh, pieces, digit), shape, seed)
    }

    /// Which of their segment's cells `pieces` have, if they haven't all of them.
    pub(crate) fn among(flesh: &Flesh, pieces: &[usize], digit: Option<u8>) -> Among {
        let segment = flesh.pieces[pieces[0]].segment;
        let whole = digit.is_none() && flesh.pieces.iter().filter(|p| p.segment == segment).count() == pieces.len();
        (!whole).then(|| {
            let on = |k: usize| flesh.held[segment].as_ref().is_none_or(|held| pieces.contains(&(held.owner[k] as usize)));
            Arc::new(flesh.template.cells.of[segment].iter().enumerate().map(|(k, c)| on(k) && digit.is_none_or(|d| c.digit == d)).collect::<Vec<bool>>())
        })
    }

    /// The same as `new`, with what `among` gave.
    pub(crate) fn through(flesh: &Flesh, pieces: &[usize], among: Among, shape: Shape, seed: u64) -> Carve {
        let template = flesh.template.clone();
        let cells = &template.cells;
        let segment = flesh.pieces[pieces[0]].segment;
        let points: Vec<(Vec3, f32)> = match &shape {
            Shape::Gash { quad, .. } => quad.iter().map(|&p| (p, DRAWS_BACK)).collect(),
            Shape::Tunnel { path } => path.iter().map(|&(p, r)| (p, r * 1.5 + 0.001)).collect(),
            Shape::Crater { at, radius, deep, .. } => vec![(*at, radius.max(*deep) * 1.45)],
            Shape::Burst { at, reach, .. } => vec![(*at, reach * 1.3 + 0.008)],
            Shape::Parting { other } => {
                let near = (0..cells.of[segment].len()).into_par_iter().map(|k| cells.middle(segment, k));
                near.filter(|&p| template.between(p, segment, *other).abs() < 0.022).map(|p| (p, CELL * 1.5)).collect()
            }
            Shape::Rip { face, .. } => {
                let reach = 0.035 + face.bone.abs();
                let near = (0..cells.of[segment].len()).filter(|&k| among.as_ref().is_none_or(|a| a[k])).map(|k| cells.middle(segment, k));
                near.filter(|p| (face.n.dot(*p) - face.d).abs() < reach).map(|p| (p, CELL)).collect()
            }
        };
        let (low, high) = points.iter().fold((Vec3::MAX, Vec3::MIN), |(low, high), &(p, r)| (low.min(p - r), high.max(p + r)));
        // a blade's sweep starts and ends well clear of them, and there's nothing to work out there
        let within = cells.within[segment];
        let edges = match &shape {
            Shape::Gash { quad, n } => sweep_edges(quad, *n),
            _ => [(Vec3::ZERO, 0.0); 4],
        };
        Carve { template, shape, segment, among, edges, seed: seed as u32, low: low.max(within.0 - 0.01), high: high.min(within.1 + 0.01), deep: f32::MAX, made: 0.0, blow: Vec3::ZERO }
    }

    /// The same, no further than a few cells from `at`, which are some of its segment's.
    fn only_round(mut self, at: &[u32]) -> Carve {
        let template = self.template.clone();
        let cells = &template.cells;
        let mut round = cells.round(self.segment, at, 3);
        for (k, near) in round.iter_mut().enumerate() {
            *near &= self.concerns(self.segment, k);
        }
        let (low, high) = round.iter().enumerate().filter(|r| *r.1).fold((Vec3::MAX, Vec3::MIN), |(low, high), (k, _)| {
            let p = cells.middle(self.segment, k);
            (low.min(p - CELL), high.max(p + CELL))
        });
        (self.low, self.high) = (self.low.max(low), self.high.min(high));
        self.among = Some(Arc::new(round));
        self
    }

    /// How ragged it leaves what it went through, 0 a clean edge's and 1 torn.
    fn torn(&self) -> f32 {
        match &self.shape {
            Shape::Gash { .. } => 0.0,
            Shape::Tunnel { .. } => 0.45,
            Shape::Rip { face, .. } => face.torn,
            Shape::Crater { .. } | Shape::Parting { .. } => 0.8,
            Shape::Burst { .. } => 1.0,
        }
    }

    /// How far a point on the sweep plane is outside the quad. Negative inside.
    pub(crate) fn outside(&self, p: Vec3) -> f32 {
        let past = self.edges.iter().map(|&(n, d)| n.dot(p) + d).fold(f32::MIN, f32::max);
        if self.deep == f32::MAX {
            return past;
        }
        past.max(self.template.quick.depth(p) - self.deep)
    }

    pub(crate) fn reaches(&self, p: Vec3, round: f32) -> bool {
        p.cmpge(self.low - round).all() && p.cmple(self.high + round).all()
    }

    fn repeats(&self, other: &Carve) -> bool {
        if self.low != other.low || self.high != other.high || self.among != other.among {
            return false;
        }
        match (&self.shape, &other.shape) {
            (Shape::Gash { quad: a, n: u }, Shape::Gash { quad: b, n: v }) => a == b && u == v,
            (Shape::Tunnel { path: a }, Shape::Tunnel { path: b }) => a == b,
            (Shape::Crater { at: a, out: u, radius: r, deep: h }, Shape::Crater { at: b, out: v, radius: s, deep: j }) => (a, u, r, h) == (b, v, s, j),
            (Shape::Parting { other: a }, Shape::Parting { other: b }) => a == b,
            _ => false,
        }
    }

    pub(crate) fn concerns(&self, segment: usize, cell: usize) -> bool {
        segment == self.segment && self.among.as_ref().is_none_or(|a| a[cell])
    }

    /// The middles of the cells it takes or cuts apart, out of those `of` says.
    fn crosses(&self, of: impl Fn(usize) -> bool + Sync) -> Vec<Vec3> {
        let cells = &self.template.cells;
        let near = if self.low.cmple(self.high).all() { cells.in_box(self.segment, self.low - CELL, self.high + CELL) } else { Vec::new() };
        // A cell's middle stands for the cube round it: a bullet's path, narrower than a cell, can run between the
        // middles and crush part of every cube it passes without clearing any middle, and it still went through them.
        let within = if matches!(self.shape, Shape::Tunnel { .. }) { -CELL * 0.5 } else { 0.0 };
        let crossed = |&k: &usize| {
            let (p, cell) = (cells.middle(self.segment, k), &cells.of[self.segment][k]);
            let through = || self.clears(p, cell.tissue, cell.depth) > within || Vec3::AXES.iter().any(|&a| self.parts((p, cell.tissue), (p + a * CELL, cell.tissue)));
            (self.concerns(self.segment, k) && of(k) && self.reaches(p, CELL) && through()).then_some(p)
        };
        if near.len() < 1024 { near.iter().filter_map(crossed).collect() } else { near.par_iter().with_min_len(256).filter_map(crossed).collect() }
    }

    /// Flesh parts in rags and a skull along cleaner cracks.
    fn burst_point(&self, at: Vec3, reach: f32, skull: bool, p: Vec3) -> (Vec3, f32) {
        let rag = if skull { 0.0035 } else { 0.007 };
        let p = p + Vec3::new(noise(p * 75.0, self.seed), noise(p * 75.0, self.seed ^ 1), noise(p * 75.0, self.seed ^ 2)) * rag;
        let rim = reach * (1.0 + 0.22 * noise((p - at) * (1.6 / reach), self.seed ^ 3)) - p.distance(at);
        (p, rim)
    }

    fn nearest_lump(p: Vec3, lumps: &[(Vec3, Fate)]) -> Option<(usize, f32)> {
        lumps.iter().enumerate().map(|(i, &(at, _))| (i, at.distance_squared(p))).min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// How far inside what's gone of something burst `p` is, with `wide` gone either side of where two lumps part.
    fn burst_clears(&self, (at, reach, lumps, skull): (Vec3, f32, &[(Vec3, Fate)], Option<f32>), p: Vec3, tissue: Tissue, wide: f32) -> f32 {
        let opened = self.lumps_clear((at, reach, lumps, skull.is_some()), p, tissue, wide, |fate| fate);
        let Some(floor) = skull else { return opened };
        // Brain has nothing to hold it together: opened, it goes to bits. It's what's inside the skull's inner table that goes,
        // a shape of its own: by tissue alone the walls went from gone to there in one step of their grid, in terraces.
        let inside = -BRAINPAN.distance(p);
        if inside < -0.02 {
            return opened;
        }
        let over = p.y - floor + 0.014 * noise(p * 55.0, self.seed ^ 8);
        let spilt = self.lumps_clear((at, reach, lumps, true), p, tissue, wide, |fate| if fate == Fate::Stays { fate } else { Fate::Goes });
        opened.max(inside.min(over.max(spilt)))
    }

    /// The same for its lumps alone, each coming to what `becomes` makes of its fate.
    fn lumps_clear(&self, (at, reach, lumps, skull): (Vec3, f32, &[(Vec3, Fate)], bool), p: Vec3, tissue: Tissue, wide: f32, becomes: impl Fn(Fate) -> Fate) -> f32 {
        let (p, rim) = self.burst_point(at, reach, skull, p);
        let Some((nearest, distance)) = Self::nearest_lump(p, lumps) else { return f32::MIN };
        let (from, fate) = (lumps[nearest].0, becomes(lumps[nearest].1));
        if rim <= 0.0 {
            return if fate == Fate::Stays { f32::MIN } else { wide + rim };
        }
        // the skin isn't parted between a lump that hangs and what it hangs from
        let whole = |a: Fate, b: Fate| a == b && matches!(a, Fate::Stays | Fate::Goes) || tissue == Tissue::Skin && matches!((a, b), (Fate::Hangs, Fate::Stays) | (Fate::Stays, Fate::Hangs));
        let between = lumps.iter().enumerate()
            .filter(|&(i, &(_, other))| i != nearest && !whole(fate, becomes(other)))
            .map(|(_, &(other, _))| (other.distance_squared(p) - distance) / (2.0 * other.distance(from)).max(1e-4))
            .fold(f32::MAX, f32::min);
        let off = if whole(fate, Fate::Stays) { between } else { between.min(rim) };
        if fate == Fate::Goes { wide + off } else { wide - off }
    }

    fn lump_at(&self, at: Vec3, reach: f32, lumps: &[(Vec3, Fate)], skull: bool, p: Vec3) -> usize {
        let (p, rim) = self.burst_point(at, reach, skull, p);
        if rim <= 0.0 {
            return STAYS;
        }
        Self::nearest_lump(p, lumps).map(|(i, _)| i).filter(|&i| lumps[i].1 != Fate::Stays).unwrap_or(STAYS)
    }

    /// Which side of a tear something at `p` goes with.
    fn ahead(face: &Face, p: Vec3, tissue: Tissue) -> bool {
        let off = face.n.dot(p) - face.d;
        off > if flesh::is_bone(tissue) { face.bone } else { face.skin(p) }
    }

    /// How far inside what's gone `p` is, if it was `tissue`, `depth` under the skin; negative outside it.
    pub(crate) fn clears(&self, p: Vec3, tissue: Tissue, depth: f32) -> f32 {
        match &self.shape {
            Shape::Gash { quad, n } => {
                let off = n.dot(p - quad[0]).abs();
                let past = self.outside(p);
                // Cuts across Langer's circumferential tension lines gape wider than longitudinal slits.
                let tension = 0.62 + 0.58 * n.dot(runs(self.segment)).abs();
                let gapes = match tissue {
                    Tissue::Bone | Tissue::SpongyBone | Tissue::Tooth | Tissue::Cartilage => 0.0012,
                    Tissue::Skin | Tissue::Fat => 0.0048 * tension,
                    Tissue::Muscle | Tissue::Tongue | Tissue::Heart => 0.0062 * tension,
                    Tissue::Tendon => 0.008,
                    _ => 0.003,
                };
                // Fusiform taper to pointed ends; keep a grid-safe floor only inside soft-tissue bellies.
                let open = (-past / 0.02).clamp(0.0, 1.0).powf(0.65);
                let floor = if !flesh::is_bone(tissue) && tissue != Tissue::Cartilage && -past > 0.004 { FINE * 0.53 } else { 0.0 };
                let width = (gapes * open * (1.0 + 0.25 * noise(p * 60.0, self.seed))).max(floor);
                if past > 0.0 { -past.max(off).max(1e-4) } else { width - off }
            }
            Shape::Tunnel { path } => {
                let ragged = 1.0 + 0.3 * noise(p * 170.0, self.seed) + 0.2 * noise(p * 60.0, self.seed ^ 3);
                let progress = match (path.first(), path.last()) {
                    (Some(first), Some(last)) => {
                        let span = last.0 - first.0;
                        let len_sq = span.length_squared();
                        if len_sq > 1e-8 { (p - first.0).dot(span) / len_sq } else { 0.0 }
                    }
                    _ => 0.0,
                };
                let give = match tissue {
                    Tissue::Bone => 0.95 + 0.3 * ((progress - 0.55) / 0.35).clamp(0.0, 1.0),
                    Tissue::SpongyBone => 1.2,
                    _ => 1.0,
                };
                let from = |a: &(Vec3, f32), b: &(Vec3, f32)| {
                    let way = b.0 - a.0;
                    let t = ((p - a.0).dot(way) / way.length_squared().max(1e-10)).clamp(0.0, 1.0);
                    (a.1 + (b.1 - a.1) * t) * ragged * give - p.distance(a.0 + way * t)
                };
                path.windows(2).map(|w| from(&w[0], &w[1])).fold(f32::MIN, f32::max)
            }
            Shape::Rip { face, bones } => {
                let off = face.n.dot(p) - face.d;
                let thin = match tissue {
                    Tissue::Skin => 0.004,
                    Tissue::Fat => 0.0025,
                    _ => 0.0015,
                };
                let across = (off - face.under(p, tissue, depth, false) + thin).min(face.under(p, tissue, depth, true) + thin - off);
                // between where the bone went and where the flesh did, the one has slid out of the other
                if bones.is_empty() || flesh::is_bone(tissue) || (off - face.bone) * (off - face.skin(p)) > 0.0 {
                    return across;
                }
                across.max(0.0025 - bones.iter().map(|b| b.distance(p)).fold(f32::MAX, f32::min))
            }
            Shape::Crater { at, out, radius, deep } => {
                let off = p - *at;
                let off = off + *out * out.dot(off) * (radius / deep - 1.0);
                let give = match tissue {
                    Tissue::Bone | Tissue::SpongyBone | Tissue::Tooth => 0.78,
                    Tissue::Tendon | Tissue::Cartilage => 0.88,
                    Tissue::Skin => 1.04,
                    _ => 1.0,
                };
                let ragged = 1.0 + 0.3 * noise(off * 1.7 / *radius, self.seed) + 0.14 * noise(off * 5.0 / *radius, self.seed ^ 1);
                (radius * give * ragged - off.length()) * (deep / radius).min(1.0)
            }
            Shape::Parting { other } => {
                let wide = match tissue {
                    Tissue::Skin => 0.004,
                    Tissue::Muscle | Tissue::Fat => 0.0045,
                    _ => 0.0015,
                };
                let ragged = 0.005 * noise(p * 130.0, self.seed) + 0.004 * noise(p * 45.0, self.seed ^ 1);
                wide + ragged.max(0.0) - (self.template.between(p, self.segment, *other) + ragged * 0.5).abs()
            }
            Shape::Burst { at, reach, lumps, skull } => {
                let wide = match tissue {
                    Tissue::Skin => 0.004,
                    Tissue::Muscle | Tissue::Fat => 0.003,
                    _ => 0.0015,
                };
                self.burst_clears((*at, *reach, lumps, *skull), p, tissue, wide)
            }
        }
    }

    /// How far inside the hole in the skin `p`, on the skin, is: a cut narrower than the walls' grid can draw
    /// leaves the skin shut.
    fn skin_gap(&self, p: Vec3) -> f32 {
        let gap = self.clears(p, Tissue::Skin, 0.0);
        if let Shape::Gash { quad, n } = &self.shape {
            let width = gap + n.dot(p - quad[0]).abs();
            return gap.min(width - FINE * 0.5);
        }
        gap
    }

    /// At least as much as `clears` could be for any tissue at `p`, but quicker.
    fn most(&self, p: Vec3) -> f32 {
        match &self.shape {
            Shape::Gash { quad, n } => 0.012 - n.dot(p - quad[0]).abs().max(self.outside(p)),
            Shape::Crater { at, out, radius, deep } => {
                let off = p - *at;
                let off = off + *out * out.dot(off) * (radius / deep - 1.0);
                (radius * 1.5 - off.length()) * (deep / radius).min(1.0)
            }
            Shape::Tunnel { path } => path.windows(2).map(|w| w[0].1.max(w[1].1) * 1.9 - Form::capsule(w[0].0, w[1].0, 0.0).distance(p)).fold(f32::MIN, f32::max),
            Shape::Rip { face, bones } if bones.is_empty() => 0.055 - (face.n.dot(p) - face.d).abs(),
            Shape::Burst { at, reach, .. } => reach * 1.25 + 0.012 - p.distance(*at),
            Shape::Parting { other } => 0.016 - self.template.between(p, self.segment, *other).abs(),
            Shape::Rip { .. } => f32::MAX,
        }
    }

    /// Whether it came between two neighboring points without taking either.
    fn parts(&self, (a, one): (Vec3, Tissue), (b, other): (Vec3, Tissue)) -> bool {
        match &self.shape {
            Shape::Gash { quad, n } => {
                let (x, y) = (n.dot(a - quad[0]), n.dot(b - quad[0]));
                (x < 0.0) != (y < 0.0) && self.outside(a.lerp(b, x / (x - y))) < 0.0
            }
            Shape::Rip { face, .. } => self.reaches(a, 0.0) && Carve::ahead(face, a, one) != Carve::ahead(face, b, other),
            Shape::Burst { at, reach, lumps, skull } => self.lump_at(*at, *reach, lumps, skull.is_some(), a) != self.lump_at(*at, *reach, lumps, skull.is_some(), b),
            _ => false,
        }
    }

    /// Whether `p` has been ruined by it, gone or not.
    fn ruins(&self, p: Vec3, tissue: Tissue, depth: f32) -> bool {
        match &self.shape {
            Shape::Burst { at, reach, lumps, skull } => self.lump_at(*at, *reach, lumps, skull.is_some(), p) != STAYS || self.clears(p, tissue, depth) > 0.0,
            _ => self.clears(p, tissue, depth) > 0.0,
        }
    }

    /// Whether it leaves `p`, which was `tissue`, holding nothing.
    pub(crate) fn spoils(&self, p: Vec3, tissue: Tissue, depth: f32) -> bool {
        self.reaches(p, 0.004) && self.clears(p, tissue, depth) > -0.002
    }

    /// A blade carrying on from this cut to `quad`, both as one: a swing is taken a step at a time, and what
    /// it leaves is one wound.
    pub(crate) fn carried_on(&self, quad: &[Vec3; 4], n: Vec3) -> Option<[Vec3; 4]> {
        let Shape::Gash { quad: was, n: m } = &self.shape else { return None };
        let near = |a: Vec3, b: Vec3| a.distance(b) < 0.012;
        (n.dot(*m).abs() > 0.97 && near(was[3], quad[0]) && near(was[2], quad[1])).then(|| [was[0], was[1], quad[2], quad[3]])
    }
}

/// A wound's walls in one block of the body's own grid.
#[derive(Clone, Default)]
pub(crate) struct Walls {
    pub(crate) vertices: Vec<Wall>,
    base_vertices: usize,
    raw: Vec<WallFace>,
    pub(crate) triangles: Vec<[u32; 3]>,
}

#[derive(Clone, Copy)]
struct WallFace {
    corners: [u32; 4],
    inside: Vec3,
}

#[derive(Clone, Copy)]
pub(crate) struct Wall {
    pub(crate) rest: Vec3,
    pub(crate) normal: Vec3,
    /// The way the wall itself faces, which its faces are curved by. Only the top row's differs from the normal:
    /// that leans out over the skin, but the wall stands at the skin's cut edge facing across the hole.
    pub(crate) facing: Vec3,
    pub(crate) piece: u32,
    /// The pieces across a joint it bends with, as the skin does.
    pub(crate) blend: Blend,
    /// How open it is to the light, 0 to 1: the far side of a narrow cut shuts most of it out.
    pub(crate) open: f32,
    /// How ragged what opened it there left it (`Carve::torn`), and when that was.
    pub(crate) torn: f32,
    pub(crate) made: f32,
}

/// Blocks newly worked out, and the walls in those that have any.
pub(crate) type Drawn = Vec<(IVec3, Option<Walls>)>;

/// The grid wounds' walls are drawn from, and how many of its cells to a block.
const FINE: f32 = 0.0026;
const BLOCK: i32 = 8;
const NONE: u32 = u32::MAX;

impl Flesh {
    /// Which piece a point is on, going by the nearest cell there still is.
    pub(crate) fn owner(&self, p: Vec3, segment: Option<usize>) -> Option<u32> {
        let there = |s: usize, k: usize| segment.is_none_or(|want| want == s) && self.held[s].as_ref().is_none_or(|held| !held.gone[k]);
        let (s, k) = self.template.cells.near(p, there)?;
        Some(self.held[s].as_ref().map_or(s as u32, |held| held.owner[k] as u32))
    }

    pub(crate) fn record_carve(&mut self, carve: Carve) -> usize {
        let i = self.carves.len();
        self.carves_in_seg[carve.segment].push(i);
        self.carves.push(carve);
        i
    }

    pub(crate) fn local_carves(&self, segment: usize, p: Vec3) -> impl Iterator<Item = &Carve> {
        self.carves_in_seg[segment].iter().map(|&i| &self.carves[i]).filter(move |c| c.reaches(p, 0.004))
    }

    /// How far `p` is inside what's left of them, and whether it's a wound rather than the skin that ends it there.
    fn left(template: &Template, carves: &[Carve], held: &[Option<Held>], near: &Near, p: Vec3) -> (f32, bool) {
        // nowhere near a wound or vanished shred: there's nothing to draw, so it doesn't matter how deep it is
        if !near.gone && near.carves.iter().flatten().all(|&c| !carves[c].reaches(p, 0.012) || carves[c].most(p) < -3.0 * FINE) {
            return (1.0, false);
        }
        let depth = near.anatomy.depth(p);
        if depth < -0.004 {
            return (depth, false);
        }
        let Some((segment, cell)) = template.cells.near(p, |_, _| true) else { return (depth, false) };
        let mut tissue = None;
        let mut gone = f32::MIN;
        // A cell that's gone leaves a hole the size of it, unless a wound here took it: then the hole is the wound's own
        // shape, and the cell's box round its middle stood out of the wound's sides in steps a cell across wherever a middle
        // fell just inside them, along a gash and round a bullet's way in. A shred that came away has no wound to go by.
        if held[segment].as_ref().is_some_and(|h| h.gone[cell]) {
            let (middle, of) = (template.cells.middle(segment, cell), &template.cells.of[segment][cell]);
            if !near.carves[segment].iter().any(|&c| carves[c].concerns(segment, cell) && carves[c].clears(middle, of.tissue, of.depth) > 0.0) {
                gone = gone.max(FINE * 1.2);
            }
        }
        // Muscle draws back from a cut further than the fat over it. Taken as one or the other either side of where they
        // meet, the wall jumped out there by a millimetre or more between two points of the grid, and it stepped along
        // the cut wherever the grid crossed that, in a jagged ledge: it goes over from the one to the other in a cell
        // either side, which the grid can follow.
        let fat_to = fat_depth(p) + near.anatomy.fat_at(p);
        let t = ((depth - fat_to) / (2.0 * FINE) + 0.5).clamp(0.0, 1.0);
        let into_muscle = t * t * (3.0 - 2.0 * t);
        for &c in &near.carves[segment] {
            let carve = &carves[c];
            if carve.concerns(segment, cell) && carve.reaches(p, 0.004) {
                let tissue = *tissue.get_or_insert_with(|| near.anatomy.tissue_at(p, depth));
                let clears = match tissue {
                    Tissue::Fat | Tissue::Muscle if into_muscle > 0.0 && into_muscle < 1.0 => {
                        let (fat, muscle) = (carve.clears(p, Tissue::Fat, depth), carve.clears(p, Tissue::Muscle, depth));
                        fat + (muscle - fat) * into_muscle
                    }
                    _ => carve.clears(p, tissue, depth),
                };
                gone = gone.max(clears);
            }
        }
        let rim = depth + 0.002;
        if -gone < rim { (-gone, true) } else { (rim, false) }
    }

    /// Works out the walls again in every block `carve` has anything to do with.
    fn queue_walls(&mut self, carved: &Carve) {
        let size = FINE * BLOCK as f32;
        let (low, high) = ((carved.low / size).floor().as_ivec3(), (carved.high / size).floor().as_ivec3());
        let blocks = (low.z..=high.z).flat_map(|z| (low.y..=high.y).flat_map(move |y| (low.x..=high.x).map(move |x| IVec3::new(x, y, z))));
        self.wall_blocks.extend(blocks.filter(|block| carved.most((block.as_vec3() + 0.5) * size) > -size).map(|block| (block, true)));
        self.wall_regions.push((carved.low, carved.high));
    }

    /// Surface nets over one block, of where what's left meets what's gone. Every block works out the cells
    /// just past its low faces as well, the same as its neighbor does, so they meet without a seam.
    fn walls_in(template: &Template, carves: &[Carve], carves_in_seg: &[Vec<usize>; 16], held: &[Option<Held>], block: IVec3) -> Option<Walls> {
        const N: usize = BLOCK as usize + 2;
        let size = FINE * BLOCK as f32;
        let middle = (block.as_vec3() + 0.5) * size;
        // well outside the body: a wound's box takes in plenty of air
        if template.quick.depth(middle) < -size * 1.3 {
            return None;
        }
        let near = Near::new(template, carves, carves_in_seg, held, middle, size * 1.1);
        if near.carves.iter().all(Vec::is_empty) && !near.gone {
            return None;
        }
        let first = block * BLOCK - 1;
        let corner = |x: usize, y: usize, z: usize| (first + IVec3::new(x as i32, y as i32, z as i32)).as_vec3() * FINE;
        let at = |x: usize, y: usize, z: usize| (z * N + y) * N + x;
        let field: Vec<(f32, bool)> = (0..N * N * N).map(|i| Flesh::left(template, carves, held, &near, corner(i % N, i / N % N, i / N / N))).collect();
        if field.iter().all(|f| f.0 > 0.0) || field.iter().all(|f| f.0 <= 0.0) {
            return None;
        }
        // The top of a wall is wherever the grid puts it, up to a cell over or under the skin it meets: a collar on it or
        // a gap, and a band of dermis between that's a different width every cell. Near the skin it's brought to it.
        let drop = |p: Vec3| {
            let depth = near.anatomy.depth(p);
            if depth.abs() >= FINE {
                return p;
            }
            let t = (depth / FINE).clamp(0.0, 1.0);
            p + way_out(&near.anatomy, p) * (depth - depth * t * t * (3.0 - 2.0 * t))
        };
        // Dropped straight onto the skin, the top row lay flat round the hole, out past where the skin ends. It
        // belongs on the skin's cut edge, where the wound meets the skin (as `open_skin` cuts it), with the dermis a
        // wall standing under it: slid along the skin to there.
        let on_skin = |p: Vec3| p + way_out(&near.anatomy, p) * near.anatomy.depth(p);
        // where it goes, whether that's on the skin's edge, and the way across the hole along the skin from there
        let flush = |p: Vec3| {
            if near.anatomy.depth(p) >= FINE * 0.5 {
                return (drop(p), false, Vec3::ZERO);
            }
            // a wound near where two segments meet is still its own segment's, whichever's cell is nearest; and the cells
            // nearest its lip are the ones it took, so a taken cell there doesn't leave the top row lying on the skin
            let cells = &template.cells;
            let cuts: Vec<&Carve> = near.carves.iter().flatten().map(|&c| &carves[c]).filter(|c| {
                c.reaches(p, 0.004) && cells.near(p, |s, _| s == c.segment).is_some_and(|(s, k)| c.concerns(s, k))
            }).collect();
            if cuts.is_empty() {
                return (drop(p), false, Vec3::ZERO);
            }
            let mouth = |p: Vec3| cuts.iter().map(|c| c.skin_gap(p)).fold(f32::MIN, f32::max);
            const H: f32 = 0.0002;
            let mut q = on_skin(p);
            let mut across = Vec3::ZERO;
            for _ in 0..4 {
                let gap = mouth(q);
                let slope = Vec3::from(Vec3::AXES.map(|a| (mouth(q + a * H) - mouth(q - a * H)) / (2.0 * H)));
                let n = way_out(&near.anatomy, q);
                let along = slope - n * slope.dot(n);
                if along.length_squared() < 1e-6 {
                    break;
                }
                across = along;
                if gap.abs() < 1e-5 {
                    break;
                }
                q = on_skin(q - (along * (gap / along.length_squared())).clamp_length_max(FINE * 0.5));
            }
            (q, true, across)
        };
        let mut walls = Walls::default();
        let mut on_edge = Vec::new();
        let mut vertex_of = vec![NONE; N * N * N];
        for z in 0..N - 1 {
            for y in 0..N - 1 {
                for x in 0..N - 1 {
                    let corners: [(usize, usize, usize); 8] = std::array::from_fn(|k| (x + (k & 1), y + (k >> 1 & 1), z + (k >> 2)));
                    let values = corners.map(|(x, y, z)| field[at(x, y, z)].0);
                    if values.iter().all(|&d| d > 0.0) || values.iter().all(|&d| d <= 0.0) {
                        continue;
                    }
                    let (mut sum, mut count) = (Vec3::ZERO, 0.0);
                    for (i, j) in [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)] {
                        let (a, b) = (values[i], values[j]);
                        if (a > 0.0) != (b > 0.0) {
                            let (p, q) = (corners[i], corners[j]);
                            sum += corner(p.0, p.1, p.2).lerp(corner(q.0, q.1, q.2), (a / (a - b)).clamp(0.05, 0.95));
                            count += 1.0;
                        }
                    }
                    let side = |bit: usize| (0..8).map(|k| values[k] * if k >> bit & 1 == 1 { 1.0 } else { -1.0 }).sum::<f32>();
                    let slope = Vec3::new(side(0), side(1), side(2)) / (4.0 * FINE);
                    let normal = -slope.normalize_or(Vec3::Y);
                    // Where the cut crosses the cell's sides is on it, but the middle of those points is inside its curve, by
                    // as much as the arc between them bows: a 9 mm bullet's walls stood a median 0.15 mm inside it and up to
                    // 0.6, and a hole two cells across, a millimetre inside, was left a polygon. It's put back on the cut.
                    let middle = sum / count;
                    let middle = onto_cut(middle, normal, slope.length(), |p| Flesh::left(template, carves, held, &near, p));
                    let (rest, edge, across) = flush(middle);
                    vertex_of[at(x, y, z)] = walls.vertices.len() as u32;
                    let facing = across.try_normalize().unwrap_or(normal);
                    // whichever wound went furthest past there is the one it's a side of
                    let by = near.carves.iter().flatten().map(|&c| &carves[c]).filter(|c| c.reaches(rest, 0.004));
                    let by = by.map(|c| (c.clears(rest, Tissue::Muscle, 0.02), c)).max_by(|a, b| a.0.total_cmp(&b.0));
                    let (torn, made) = by.map_or((1.0, 0.0), |(_, c)| (c.torn(), c.made));
                    walls.vertices.push(Wall { rest, normal, facing, piece: NONE, blend: Blend::default(), open: 1.0, torn, made });
                    on_edge.push(edge);
                }
            }
        }
        for z in 1..N - 1 {
            for y in 1..N - 1 {
                for x in 1..N - 1 {
                    let here = field[at(x, y, z)];
                    for axis in 0..3 {
                        let mut next = [x, y, z];
                        next[axis] += 1;
                        let there = field[at(next[0], next[1], next[2])];
                        let inside = here.0 > 0.0;
                        // the skin does for wherever it isn't a wound that ends them
                        if (there.0 > 0.0) == inside || !(if inside { there.1 } else { here.1 }) {
                            continue;
                        }
                        let (u, w) = ((axis + 1) % 3, (axis + 2) % 3);
                        let cell = |du: usize, dw: usize| {
                            let mut c = [x, y, z];
                            c[u] -= du;
                            c[w] -= dw;
                            vertex_of[at(c[0], c[1], c[2])]
                        };
                        let mut quad = [cell(1, 1), cell(0, 1), cell(0, 0), cell(1, 0)];
                        if !inside {
                            quad.reverse();
                        }
                        if quad.contains(&NONE) {
                            continue;
                        }
                        // brought all onto the skin's edge, a face has nothing to show and only lies over the skin
                        // or the hole; with three there, it's split through the fourth so neither half lies flat
                        let up = quad.iter().position(|&i| !on_edge[i as usize]);
                        match quad.iter().filter(|&&i| on_edge[i as usize]).count() {
                            4 => continue,
                            3 => quad.rotate_left(up.unwrap_or(0)),
                            _ => {}
                        }
                        let inside = if inside { corner(x, y, z) } else { corner(next[0], next[1], next[2]) };
                        walls.raw.push(WallFace { corners: quad, inside });
                    }
                }
            }
        }
        walls.base_vertices = walls.vertices.len();
        (!walls.raw.is_empty()).then_some(walls)
    }

    /// Draws the sides of wounds that have changed. A cut's are done there and then. A blast's are too many for a
    /// frame: they're worked out on other threads while the game goes on, and turn up when they're ready, unless
    /// it's all wanted `at_once` (a run that has to come out the same every time can't wait on other threads).
    pub(crate) fn draw_walls(&mut self, at_once: bool) {
        const AT_ONCE: usize = 160;
        const EACH_TIME: usize = 1200;
        self.mark_walls();
        let moved: Vec<IVec3> = self.wall_blocks.extract_if(|_, redraw| !*redraw).map(|b| b.0).collect();
        if !moved.is_empty() {
            let old = Arc::make_mut(&mut self.walls);
            let walls = moved.into_iter().map(|block| (block, old.remove(&block))).collect();
            self.put_up(walls);
        }
        // whoever's drawing lets go of it once they're done
        match self.drawing.take().map(Arc::try_unwrap) {
            Some(Err(drawing)) => {
                self.drawing = Some(drawing);
                return;
            }
            Some(Ok(drawn)) => self.put_up(drawn.into_inner().unwrap_or_default()),
            None => {}
        }
        if at_once || self.wall_blocks.len() <= AT_ONCE {
            self.rebuild_walls(usize::MAX);
            return;
        }
        let work: Vec<IVec3> = self.wall_blocks.extract_if(|_, _| true).take(EACH_TIME).map(|b| b.0).collect();
        let (template, carves, carves_in_seg, held) = (self.template.clone(), self.carves.clone(), self.carves_in_seg.clone(), self.held.clone());
        let drawing = Arc::new(OnceLock::new());
        self.drawing = Some(drawing.clone());
        crate::workshop::beside().spawn(move || {
            let _ = drawing.set(work.into_par_iter().map(|block| (block, Self::walls_in(&template, &carves, &carves_in_seg, &held, block))).collect());
        });
    }

    /// Every wall in a region something's changed in may be a side of another piece now.
    fn mark_walls(&mut self) {
        let size = FINE * BLOCK as f32;
        let regions = std::mem::take(&mut self.wall_regions);
        if regions.is_empty() {
            return;
        }
        for &block in self.walls.keys() {
            let at = (block.as_vec3() + 0.5) * size;
            if regions.iter().any(|&(low, high)| at.cmpge(low - size).all() && at.cmple(high + size).all()) {
                // placing is all they need unless a wound's marked them to be drawn again
                self.wall_blocks.entry(block).or_insert(false);
            }
        }
    }

    /// Draws every wall that needs it now, or the first so many of them.
    pub(crate) fn rebuild_walls(&mut self, most: usize) {
        self.mark_walls();
        if self.wall_blocks.is_empty() {
            return;
        }
        let old = Arc::make_mut(&mut self.walls);
        let mut work: Vec<_> = std::mem::take(&mut self.wall_blocks).into_iter().map(|(block, redraw)| (block, redraw, old.remove(&block))).collect();
        self.wall_blocks.extend(work.drain(most.min(work.len())..).map(|(block, redraw, _)| (block, redraw)));
        let drawn = work.into_par_iter().map(|(block, redraw, old)| (block, if redraw { Self::walls_in(&self.template, &self.carves, &self.carves_in_seg, &self.held, block) } else { old })).collect();
        self.put_up(drawn);
    }

    /// Puts blocks' walls on the pieces they're sides of, in place of what was there.
    fn put_up(&mut self, drawn: Drawn) {
        let placed: Drawn = drawn
            .into_par_iter()
            .map(|(block, mut walls)| {
                if let Some(walls) = &mut walls {
                    self.place_wall(walls);
                    self.curve(block, walls);
                }
                (block, walls)
            })
            .collect();
        let all = Arc::make_mut(&mut self.walls);
        for (block, walls) in placed {
            match walls {
                Some(walls) => all.insert(block, walls),
                None => all.remove(&block),
            };
        }
        self.walls_changed = true;
    }

    /// How far out from a wall of `piece` its wound is clear, as `Wall::open` has it. What's come away altogether
    /// shuts nothing out.
    fn openness(&self, p: Vec3, n: Vec3, piece: u32) -> f32 {
        const FAR: [f32; 5] = [0.004, 0.008, 0.013, 0.02, 0.03];
        let cells = &self.template.cells;
        let segment = self.pieces[piece as usize].segment;
        let shuts = |p: Vec3| {
            let Some((s, c)) = cells.at(p) else { return false };
            let held = self.held[s].as_ref();
            let on = held.map_or(s as u32, |h| h.owner[c] as u32);
            // everyone's first pieces are their segments, which are joined until they've been parted
            let joined = on == piece || ((on.max(piece) as usize) < self.held.len() && !self.carves_in_seg[s].iter().any(|&i| matches!(self.carves[i].shape, Shape::Parting { other } if other == segment)));
            joined && !held.is_some_and(|h| h.gone[c]) && !self.local_carves(s, p).any(|v| v.concerns(s, c) && v.clears(p, Tissue::Muscle, 0.02) > 0.0)
        };
        FAR.iter().position(|&far| shuts(p + n * far)).map_or(1.0, |k| k as f32 / FAR.len() as f32)
    }

    /// Puts a block's walls on the pieces they're sides of.
    fn place_wall(&self, walls: &mut Walls) {
        walls.vertices.truncate(walls.base_vertices);
        walls.vertices.iter_mut().for_each(|v| v.piece = NONE);
        walls.triangles.clear();
        let t = &self.template;
        let mut copies = HashMap::default();
        for &WallFace { corners, inside } in &walls.raw {
            // The solid end of the crossed edge tells which side this face belongs to, even if a
            // corner is averaged across a thin lip or sits where its normal points into another lump.
            let Some((segment, _)) = t.cells.near(inside, |_, _| true) else { continue };
            let Some(piece) = self.owner(inside, Some(segment)) else { continue };
            let [a, b, c, d] = corners.map(|i| {
                let v = &mut walls.vertices[i as usize];
                if v.piece == piece {
                    return i;
                }
                let blend = if piece as usize == segment { t.bends_with(v.rest, segment) } else { Blend::default() };
                let mut new = Wall { piece, blend, open: self.openness(v.rest, v.normal, piece), ..*v };
                self.bend_wall(&mut new);
                if v.piece == NONE {
                    *v = new;
                    i
                } else {
                    *copies.entry((i, piece)).or_insert_with(|| {
                        walls.vertices.push(new);
                        walls.vertices.len() as u32 - 1
                    })
                }
            });
            walls.triangles.extend([[a, b, c], [a, c, d]]);
        }
    }

    /// Splits every face of a block's walls in three along each side, curved through the way its corners face. Flat,
    /// the grid's 2.6 mm faces showed: a bullet's hole had ten sides, and the bands of tissue down its walls, drawn by
    /// where on a face each pixel is, ran straight from corner to corner. A point on a side comes from its two ends
    /// alone, the same way round whichever face or block it's worked out for, so the faces either side of it still
    /// meet. Below the skin, each new point is then put on the cut itself (`onto_cut`): a hole two or three cells
    /// across has eight or so corners round it, and the way they face says nothing of how the hole curves where its
    /// walls turn down, so curved from them alone the deep end of a 5.56's way in was an octagon.
    fn curve(&self, block: IVec3, walls: &mut Walls) {
        const SPLIT: usize = 3;
        let before = walls.vertices.len();
        let mut split: HashMap<(u32, u32), [u32; SPLIT - 1]> = HashMap::default();
        // the points along a side, in order from `from`
        let mut side = |vertices: &mut Vec<Wall>, from: u32, to: u32| {
            let key = (from.min(to), from.max(to));
            let mut points = *split.entry(key).or_insert_with(|| {
                let (a, b) = (vertices[key.0 as usize], vertices[key.1 as usize]);
                let swap = b.rest.to_array() < a.rest.to_array();
                let (first, last) = if swap { (b, a) } else { (a, b) };
                let mut points = std::array::from_fn(|k| {
                    let t = (k + 1) as f32 / SPLIT as f32;
                    vertices.push(between(&[(first, 1.0 - t), (last, t)]));
                    vertices.len() as u32 - 1
                });
                if swap {
                    points.reverse();
                }
                points
            });
            if from > to {
                points.reverse();
            }
            points
        };
        let faces = std::mem::take(&mut walls.triangles);
        walls.triangles.reserve(faces.len() * SPLIT * SPLIT);
        for corners in faces {
            let sides = [0, 1, 2].map(|k| side(&mut walls.vertices, corners[k], corners[(k + 1) % 3]));
            // (i, j) is i thirds of the way to the first corner and j to the second, and the rest to the third
            let mut grid = Vec::with_capacity((SPLIT + 1) * (SPLIT + 2) / 2);
            for i in 0..=SPLIT {
                for j in 0..=SPLIT - i {
                    let k = SPLIT - i - j;
                    grid.push(match (i, j, k) {
                        (SPLIT, ..) => corners[0],
                        (_, SPLIT, _) => corners[1],
                        (.., SPLIT) => corners[2],
                        (_, _, 0) => sides[0][j - 1],
                        (0, ..) => sides[1][k - 1],
                        (_, 0, _) => sides[2][i - 1],
                        _ => {
                            let [a, b, c] = corners.map(|n| walls.vertices[n as usize]);
                            let share = |n: usize| n as f32 / SPLIT as f32;
                            walls.vertices.push(between(&[(a, share(i)), (b, share(j)), (c, share(k))]));
                            walls.vertices.len() as u32 - 1
                        }
                    });
                }
            }
            let at = |i: usize, j: usize| grid[i * (SPLIT + 2) - i * (i + 1) / 2 + j];
            for i in 0..SPLIT {
                for j in 0..SPLIT - i {
                    // one the same way up as the whole face, then the one upside down beside it
                    walls.triangles.push([at(i + 1, j), at(i, j + 1), at(i, j)]);
                    if i + j + 2 <= SPLIT {
                        walls.triangles.push([at(i + 1, j + 1), at(i, j + 1), at(i + 1, j)]);
                    }
                }
            }
        }
        let size = FINE * BLOCK as f32;
        let near = Near::new(&self.template, &self.carves, &self.carves_in_seg, &self.held, (block.as_vec3() + 0.5) * size, size * 1.1);
        for v in &mut walls.vertices[before..] {
            // the top of a wall is brought to the skin's edge (`flush`), and what's between there is left to that
            if near.anatomy.depth(v.rest) >= FINE * 0.5 {
                v.rest = onto_cut(v.rest, v.normal, 1.0, |p| Flesh::left(&self.template, &self.carves, &self.held, &near, p));
            }
        }
    }

    /// Opens the skin where `carve` took it, splitting it finer round the edge first.
    pub(crate) fn open_skin(vertices: &mut Arc<Vec<flesh::Vertex>>, triangles: &mut Arc<Vec<[u32; 3]>>, bins: &mut Arc<flesh::VertexBins>, carve: &Carve, worn: bool) {
        const EDGE: f32 = 0.0024;
        let cells = &carve.template.cells;
        let at = |v: &flesh::Vertex| if worn { v.rest + v.off } else { v.rest };
        let value = |p: Vec3| if worn { carve.clears(p, Tissue::Skin, 0.0) } else { carve.skin_gap(p) };
        let concerns = |v: &flesh::Vertex| v.segment as usize == carve.segment && carve.reaches(at(v), 0.004) && cells.near(v.rest, |s, _| s == carve.segment).is_some_and(|(s, k)| carve.concerns(s, k));
        // Only what's binned near the wound is read: the rest of the skin, a hundred thousand vertices and more, can't be
        // in it, and nor can its triangles unless they're near it.
        let before = vertices.len();
        let near = Arc::make_mut(bins).inside(vertices, carve.low - 0.03, carve.high + 0.03);
        let flags: Vec<(bool, bool)> = near.par_iter().map(|&i| (concerns(&vertices[i]), carve.reaches(at(&vertices[i]), 0.03))).collect();
        let (mut concerned, mut close_by) = (vec![false; before], vec![false; before]);
        for (&i, &(c, b)) in near.iter().zip(&flags) {
            (concerned[i], close_by[i]) = (c, b);
        }
        if !flags.iter().any(|f| f.0) {
            return;
        }
        let (vertices, triangles) = (Arc::make_mut(vertices), Arc::make_mut(triangles));
        // the wound's own triangles and those round it come out of the rest, which is nearly all of them and stays put
        let in_it = |t: &[u32; 3]| t.iter().any(|&i| concerned[i as usize]);
        let close: Vec<usize> = (0..triangles.len()).into_par_iter().filter(|&k| in_it(&triangles[k]) || close_by[triangles[k][0] as usize]).collect();
        let taken: Vec<[u32; 3]> = close.into_iter().rev().map(|k| triangles.swap_remove(k)).collect();
        let (mut near_it, mut rest): (Vec<[u32; 3]>, Vec<[u32; 3]>) = taken.into_iter().partition(in_it);
        let mut values = vec![f32::NAN; before];
        let mut corners: Vec<u32> = near_it.as_flattened().to_vec();
        corners.par_sort_unstable();
        corners.dedup();
        let found: Vec<f32> = corners.par_iter().map(|&i| value(at(&vertices[i as usize]))).collect();
        corners.iter().zip(found).for_each(|(&i, found)| values[i as usize] = found);
        // a point halfway along an edge, or wherever a wound crosses it, is the same one for both triangles there
        let edge = |a: u32, b: u32| (a.min(b), a.max(b));
        for _ in 0..4 {
            // which of them to halve, then where each new corner goes, in the order they're come to
            let halved: Vec<bool> = near_it
                .par_iter()
                .map(|tri| {
                    let corners = tri.map(|i| at(&vertices[i as usize]));
                    let longest = (0..3).map(|k| corners[k].distance(corners[(k + 1) % 3])).fold(0.0, f32::max);
                    // only those the edge might pass through
                    longest >= EDGE && (tri.iter().any(|&i| values[i as usize].abs() < longest) || value((corners[0] + corners[1] + corners[2]) / 3.0).abs() < longest)
                })
                .collect();
            let mut halves: HashMap<(u32, u32), u32> = HashMap::default();
            let mut ends = Vec::new();
            for (tri, _) in near_it.iter().zip(&halved).filter(|(_, halved)| **halved) {
                for k in 0..3 {
                    let (a, b) = (tri[k], tri[(k + 1) % 3]);
                    halves.entry(edge(a, b)).or_insert_with(|| {
                        ends.push((a, b));
                        (vertices.len() + ends.len()) as u32 - 1
                    });
                }
            }
            let made: Vec<(flesh::Vertex, f32)> = ends
                .par_iter()
                .map(|&(a, b)| {
                    let half = vertices[a as usize].between(&vertices[b as usize], 0.5);
                    (half, value(at(&half)))
                })
                .collect();
            vertices.extend(made.iter().map(|m| m.0));
            values.extend(made.iter().map(|m| m.1));
            if halves.is_empty() {
                break;
            }
            flesh::split_skin_edges(&mut near_it, &halves, vertices.len());
            flesh::split_skin_edges(&mut rest, &halves, vertices.len());
        }
        let mut crossings: HashMap<(u32, u32), u32> = HashMap::default();
        for tri in near_it {
            let outside = tri.map(|i| -values[i as usize]);
            if outside.iter().all(|&v| v >= 0.0) {
                rest.push(tri);
                continue;
            }
            let mut polygon = Vec::new();
            for k in 0..3 {
                let (d, e) = (outside[k], outside[(k + 1) % 3]);
                if d >= 0.0 {
                    polygon.push(tri[k]);
                }
                if (d >= 0.0) != (e >= 0.0) {
                    let (a, b) = (tri[k], tri[(k + 1) % 3]);
                    polygon.push(*crossings.entry(edge(a, b)).or_insert_with(|| {
                        let at = vertices[a as usize].between(&vertices[b as usize], d / (d - e));
                        vertices.push(at);
                        vertices.len() as u32 - 1
                    }));
                }
            }
            rest.extend((1..polygon.len().saturating_sub(1)).map(|k| [polygon[0], polygon[k], polygon[k + 1]]));
        }
        triangles.extend(rest);
        // the lips of a wound are scraped, swollen and bloody; those of a clean cut are only wet with blood, thin, and
        // don't bruise for hours
        let (red, swollen) = if matches!(carve.shape, Shape::Gash { .. }) { (0.0015, 0.0) } else { (0.006, 0.7) };
        let lip = |v: &mut flesh::Vertex| {
            let p = at(v);
            if v.segment as usize == carve.segment && carve.reaches(p, 0.02) {
                let off = -carve.clears(p, Tissue::Skin, 0.0);
                if off < 0.014 {
                    v.blood = v.blood.max(1.0 - off.max(0.0) / red);
                    v.bruise = v.bruise.max(swollen * (1.0 - off.max(0.0) / 0.014));
                }
            }
        };
        near.iter().for_each(|&i| lip(&mut vertices[i]));
        vertices[before..].par_iter_mut().for_each(lip);
    }

    /// Only what they wear opens where `carve` went: the blade it stopped still cut it.
    pub(crate) fn slit(&mut self, carve: &Carve) {
        let carve = carve.clone();
        self.reshape(move |flesh| {
            flesh.clothes.par_iter_mut().for_each(|worn| worn.open(&carve));
            flesh.changed = true;
        });
    }

    /// Opens them up where `carve` went: the skin, and the walls under it.
    fn show(&mut self, carve: &Carve) {
        let carve = carve.clone();
        self.reshape(move |flesh| flesh.opened_by(&carve));
    }

    fn opened_by(&mut self, carve: &Carve) {
        self.before_cutting();
        rayon::join(|| Self::open_skin(&mut self.vertices, &mut self.triangles, &mut self.stains, carve, false), || {
            self.clothes.par_iter_mut().for_each(|worn| worn.open(carve));
        });
        // looking through every vertex for it is a good while once it's known
        if !self.has_blood && (self.vertices.iter().any(|v| v.blood > 0.0) || self.clothes.iter().flat_map(|w| w.vertices.iter()).any(|v| v.blood > 0.0)) {
            self.note_blood();
        }
        if !self.has_bruises && self.vertices.iter().any(|v| v.bruise > 0.0) {
            self.has_bruises = true;
        }
        self.queue_walls(carve);
        self.changed = true;
    }

    /// Skin on piece `k`, some of which has gone to other pieces or altogether, goes with what's under it. Skin
    /// that's all in one, unless it's `bent` across a break, goes all together, so none's strung between two
    /// pieces. `joined` gives the piece each other segment is still joined to.
    fn follow(&mut self, k: u32, bent: bool, joined: Vec<(usize, u32)>) {
        self.reshape(move |flesh| flesh.followed(k, bent, &joined));
    }

    fn followed(&mut self, k: u32, bent: bool, joined: &[(usize, u32)]) {
        self.before_cutting();
        let (mut vertices, mut triangles) = (std::mem::take(&mut self.vertices), std::mem::take(&mut self.triangles));
        let mut clothes = std::mem::take(&mut self.clothes);
        let joined = &|s: usize| joined.iter().find(|j| j.0 == s).map(|j| j.1);
        rayon::join(
            || self.follow_with(&mut Arc::make_mut(&mut vertices)[..], Arc::make_mut(&mut triangles), k, bent, joined),
            || clothes.par_iter_mut().for_each(|worn| {
                self.follow_with(&mut Arc::make_mut(&mut worn.vertices)[..], Arc::make_mut(&mut worn.triangles), k, bent, joined);
                worn.retie();
            }),
        );
        (self.vertices, self.triangles, self.clothes) = (vertices, triangles, clothes);
    }

    fn follow_with(&self, vertices: &mut [flesh::Vertex], triangles: &mut Vec<[u32; 3]>, k: u32, bent: bool, joined: &(impl Fn(usize) -> Option<u32> + Sync)) {
        let segment = self.pieces[k as usize].segment;
        let cells = &self.template.cells;
        let gone = self.held[segment].as_ref().filter(|h| h.gone.iter().any(|&g| g));
        // one pass over the whole skin, which is a hundred thousand vertices and more: the rest only looks at the piece's
        // own. What's blended with it from over a joint follows whatever that segment is still joined to.
        let mine: Vec<u32> = vertices
            .par_iter_mut()
            .enumerate()
            .filter_map(|(i, v)| {
                if v.piece == k {
                    return Some(i as u32);
                }
                if v.segment as usize != segment {
                    for b in v.blend.0.iter_mut().filter(|b| b.1 > 0.0 && b.0 == k) {
                        *b = joined(v.segment as usize).map_or((0, 0.0), |p| (p, b.1));
                    }
                }
                None
            })
            .collect();
        let mut on: Vec<u32> = mine
            .par_iter()
            .map(|&i| {
                let v = &vertices[i as usize];
                if let Some(held) = gone.filter(|_| v.segment as usize == segment) {
                    if let Some((_, c)) = cells.near(v.rest, |s, _| s == segment) {
                        if held.gone[c] {
                            let alive = cells.near(v.rest, |s, c| s == segment && !held.gone[c]);
                            if alive.is_none_or(|(s, c)| cells.middle(s, c).distance(v.rest) > 0.009) {
                                return NONE;
                            }
                        }
                    }
                }
                self.owner(v.rest, Some(segment)).unwrap_or(if cells.near(v.rest, |s, _| s == segment).is_none() { k } else { NONE })
            })
            .collect();
        // where each of the whole skin's vertices is in `mine`
        let mut slot = vec![NONE; vertices.len()];
        for (n, &i) in mine.iter().enumerate() {
            slot[i as usize] = n as u32;
        }
        if !bent {
            let mut patch: Vec<u32> = (0..mine.len() as u32).collect();
            fn root(patch: &mut [u32], mut i: u32) -> u32 {
                while patch[i as usize] != i {
                    patch[i as usize] = patch[patch[i as usize] as usize];
                    i = patch[i as usize];
                }
                i
            }
            let its: Vec<[u32; 3]> = triangles.par_iter().filter(|t| t.iter().any(|&i| slot[i as usize] != NONE)).copied().collect();
            for t in its {
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    let (a, b) = (slot[a as usize], slot[b as usize]);
                    if a != NONE && b != NONE {
                        let (a, b) = (root(&mut patch, a), root(&mut patch, b));
                        patch[a as usize] = b;
                    }
                }
            }
            // which pieces each patch is over, how much of it
            let mut votes: HashMap<(u32, u32), usize> = HashMap::default();
            let mut sizes: HashMap<u32, usize> = HashMap::default();
            let roots: Vec<u32> = (0..mine.len() as u32).map(|n| root(&mut patch, n)).collect();
            for (&patch, &on) in roots.iter().zip(&on) {
                *votes.entry((patch, on)).or_default() += 1;
                *sizes.entry(patch).or_default() += 1;
            }
            let most: HashMap<u32, u32> = votes.iter().filter(|((patch, _), &count)| count * 5 > sizes[patch] * 4).map(|(&(patch, on), _)| (patch, on)).collect();
            for (patch, on) in roots.iter().zip(&mut on) {
                if *on != NONE {
                    if let Some(&most) = most.get(patch) {
                        *on = most;
                    }
                }
            }
        }
        for (&i, &on) in mine.iter().zip(&on) {
            let v = &mut vertices[i as usize];
            v.blend = v.blend.only(|other| on != NONE && this_joins(&self.pieces, on, other, segment, joined));
            v.piece = if on == NONE { k } else { on };
        }
        if on.contains(&NONE) {
            // taken out from the end so the rest stay where they are in `skin_bins`
            let dead: Vec<usize> = (0..triangles.len()).into_par_iter().filter(|&t| triangles[t].iter().any(|&i| slot[i as usize] != NONE && on[slot[i as usize] as usize] == NONE)).collect();
            for t in dead.into_iter().rev() {
                triangles.swap_remove(t);
            }
        }
    }
}

/// A point on the face curved through `corners` (Phong tessellation), the given share of the way to each, drawn
/// as a mix of them. It goes Phong tessellation's usual three quarters of the way from the flat face to where the
/// corners' own planes put it: that brings a 2.6 mm side of a 9 mm bullet hole's rim out 0.08 mm past the circle,
/// under the skin's edge, where flat it fell 0.2 mm short and the wall's top showed inside the skin's edge.
fn between(corners: &[(Wall, f32)]) -> Wall {
    const ROUND: f32 = 0.75;
    let piece = corners[0].0.piece;
    let flat: Vec3 = corners.iter().map(|&(c, w)| c.rest * w).sum();
    let onto: Vec3 = corners.iter().map(|&(c, w)| (flat - c.facing * c.facing.dot(flat - c.rest)) * w).sum();
    let mixed = |way: fn(&Wall) -> Vec3| corners.iter().map(|(c, w)| way(c) * *w).sum::<Vec3>().normalize_or(way(&corners[0].0));
    // most walls aren't near a joint, and go with their own piece alone
    let blend = if corners.iter().all(|(c, _)| c.blend == Blend::default()) {
        Blend::default()
    } else {
        Blend::of(piece, corners.iter().flat_map(|&(c, w)| c.blend.shares(piece).map(move |(other, share)| (other, share * w))))
    };
    Wall {
        rest: flat.lerp(onto, ROUND),
        normal: mixed(|c| c.normal),
        facing: mixed(|c| c.facing),
        piece,
        blend,
        open: corners.iter().map(|&(c, w)| c.open * w).sum(),
        torn: corners.iter().map(|&(c, w)| c.torn * w).sum(),
        made: corners.iter().map(|&(c, w)| c.made * w).sum(),
    }
}

/// `p` moved along `way` onto the cut, where `field` (as `Flesh::left` has it) comes to nothing, a step at a time by how
/// steeply it falls that way (`slope`, then as the steps find it). It stays where it is unless it gets to within a
/// twentieth of a millimetre of the cut in three steps and half a cell: where one tissue gapes more than the next, the cut
/// jumps, and a point taken onto it there stands off from its neighbours.
fn onto_cut(p: Vec3, way: Vec3, slope: f32, field: impl Fn(Vec3) -> (f32, bool)) -> Vec3 {
    const CLOSE: f32 = 0.00005;
    let (mut off, wound) = field(p);
    if !wound {
        return p;
    }
    let (mut along, mut slope) = (0.0, slope);
    for _ in 0..3 {
        if off.abs() < CLOSE {
            break;
        }
        // a field that doesn't fall the way it's said to isn't a cut's
        if slope < 0.1 {
            return p;
        }
        let step = off / slope;
        along += step;
        if along.abs() > FINE * 0.5 {
            return p;
        }
        let (there, wound) = field(p + way * along);
        if !wound {
            return p;
        }
        slope = (off - there) / step;
        off = there;
    }
    if off.abs() < CLOSE { p + way * along } else { p }
}

/// Whether piece `on`, newly made of `segment`, is the one that's still joined to what its skin bends with.
fn this_joins(pieces: &[flesh::Piece], on: u32, other: u32, segment: usize, joined: impl Fn(usize) -> Option<u32>) -> bool {
    let across = pieces.get(other as usize).map_or(segment, |p| p.segment);
    across != segment && joined(across) == Some(on)
}

/// What there is of the anatomy round a place, to look points up in quickly.
struct Near {
    anatomy: Bounded,
    carves: [Vec<usize>; 16],
    gone: bool,
}

impl Near {
    fn new(template: &Template, carves: &[Carve], indices: &[Vec<usize>; 16], held: &[Option<Held>], middle: Vec3, reach: f32) -> Near {
        let cells = &template.cells;
        let whole = &template.insides.anatomy;
        // an ellipsoid's distance isn't exact, so a bit over
        let close = |form: &Form, round: f32| form.distance(middle) < reach * 1.3 + round;
        let gone = held.iter().any(Option::is_some) && cells.any_within(middle, reach + CELL, |s, k| held[s].as_ref().is_some_and(|h| h.gone[k]));
        // a form further off than its blend changes nothing here
        let near: Vec<usize> = (0..whole.outline.len()).filter(|&i| close(&whole.outline[i].0, whole.outline[i].1 + 0.008)).collect();
        Near {
            anatomy: Bounded::new(&Anatomy {
                outline: near.iter().map(|&i| whole.outline[i]).collect(),
                fat: if whole.fat.is_empty() { Vec::new() } else { near.iter().map(|&i| whole.fat[i]).collect() },
                parts: whole.parts.iter().filter(|(form, _)| close(form, 0.002)).copied().collect(),
            }),
            carves: std::array::from_fn(|s| {
                let (low, high) = cells.within[s];
                let padding = reach + 0.01;
                if middle.cmplt(low - padding).any() || middle.cmpgt(high + padding).any() {
                    return Vec::new();
                }
                indices[s].iter().copied().filter(|&c| carves[c].reaches(middle, reach)).collect()
            }),
            gone,
        }
    }
}

/// Takes `carve` out of someone: the skin opens, the wound's walls show, everything in it is hurt by `harm` and
/// bleeds, and whatever it leaves joined to nothing comes away. Returns the pieces that did.
pub(crate) fn open(ctx: &mut Context, h: usize, carve: Carve, harm: Option<Harm>) -> Vec<usize> {
    open_as(ctx, h, carve, None, harm)
}

/// The same, but showing as `whole`: the wound it carries on (by index in `Flesh::carves`) and the two together.
pub(crate) fn open_as(ctx: &mut Context, h: usize, mut carve: Carve, mut whole: Option<(usize, Carve)>, harm: Option<Harm>) -> Vec<usize> {
    ctx.wounds_done += 1;
    carve.made = ctx.time;
    if let Some((_, whole)) = &mut whole {
        whole.made = ctx.time;
    }
    let template = ctx.humans[h].flesh.template.clone();
    let cells = &template.cells;
    let segment = carve.segment;
    let (low, high) = (carve.low, carve.high);
    let flesh = &mut ctx.humans[h].flesh;
    if !low.cmple(high).all() || flesh.carves_in_seg[segment].iter().any(|&i| flesh.carves[i].repeats(&carve)) {
        return Vec::new();
    }
    let held = flesh.held[segment].get_or_insert_with(|| Held::whole(cells, segment));
    let takes = |p: Vec3, cell: &Cell| carve.clears(p, cell.tissue, cell.depth) > 0.0;
    let (went, changed) = held.damage(cells, segment, (low, high), |k| carve.concerns(segment, k), takes, |(a, one), (b, other)| carve.parts((a, one.tissue), (b, other.tissue)));
    // skin's full of small vessels, and every part of the edge of a wound bleeds
    let edge: Vec<Vec3> = (cells.in_box(segment, low - CELL, high + CELL).into_iter())
        .filter(|&k| cells.of[segment][k].depth < CELL && carve.concerns(segment, k))
        .map(|k| cells.middle(segment, k))
        .filter(|&p| carve.reaches(p, CELL) && carve.clears(p, Tissue::Skin, 0.0) > -0.004)
        .collect();
    if whole.is_none() && changed.is_empty() && !matches!(carve.shape, Shape::Parting { .. }) && (edge.is_empty() || flesh.carves.len() >= 96) {
        return Vec::new();
    }
    let shown = match whole {
        Some((i, whole)) => {
            flesh.carves[i] = whole;
            i
        }
        None => flesh.record_carve(carve.clone()),
    };
    // carrying on changes nothing further back along it than where it narrowed to a close
    let mut showing = flesh.carves[shown].clone();
    (showing.low, showing.high) = (showing.low.max(low - 0.022), showing.high.min(high + 0.022));
    flesh.show(&showing);
    if let Some(harm) = harm {
        aftermath(ctx, h, &carve, harm);
        if segment < 2 {
            let whole = ctx.humans[h].flesh.carves[shown].crosses(|_| true);
            crate::gut::spill(ctx, h, segment, &whole);
        }
    }
    let bent = matches!(&carve.shape, Shape::Burst { lumps, .. } if lumps.iter().any(|l| l.1 == Fate::Hangs));
    let off = come_apart(ctx, h, segment, changed, bent);
    for &at in edge.iter().step_by(edge.len() / 5 + 1) {
        ctx.humans[h].flesh.well_up(at, segment, 0.03 + 0.005 * edge.len().min(60) as f32, 90.0);
    }
    let_go_of_neighbors(ctx, h, segment);
    // what was scooped out flies out as spray and in bits
    let litres = went.len() as f32 * CELL.powi(3) * 1000.0;
    if litres > 0.004 {
        if let Some(at) = place(ctx, h, (low + high) * 0.5, segment) {
            ctx.gore.burst(at, (litres * 6.0).min(1.0));
        }
    }
    scatter(ctx, h, &carve, &went);
    off
}

/// Bits of what `carve` took out of someone, which are cells `gone` of its segment, leave the way it threw them, each what was
/// there: lumps of muscle, fat with skin on it, splinters, brain.
fn scatter(ctx: &mut Context, h: usize, carve: &Carve, gone: &[u32]) {
    /// How much of what's gone is in bits big enough to see; the rest is mist and spatter. An estimate.
    const IN_BITS: f32 = 0.5;
    const SMALLEST: f32 = 0.006;
    /// As with broken stone there are far more small ones than big: the number heavier than m goes as m to minus this.
    const SIZE_POWER: f32 = 0.55;
    let speed = carve.blow.length();
    if speed < 0.5 || gone.is_empty() {
        return;
    }
    let template = carve.template.clone();
    let cells = &template.cells;
    let segment = carve.segment;
    let scale = ctx.humans[h].flesh.scale;
    let skin = ctx.humans[h].flesh.looks.skin;
    let mut rng = Rng::new(ctx.next_seed());
    let volume = gone.len() as f32 * (CELL * scale).powi(3);
    let biggest = (volume.cbrt() * 0.55).clamp(SMALLEST * 1.5, 0.05);
    let middle = (carve.low + carve.high) * 0.5;
    let turn = body_of(ctx, h, segment).and_then(|b| ctx.world.body(b)).map_or(glam::Quat::IDENTITY, |b| b.rotation);
    let mut left = volume * IN_BITS;
    for _ in 0..(5 + gone.len() / 5).min(70) {
        let c = gone[(rng.f32() * gone.len() as f32) as usize % gone.len()] as usize;
        let cell = &cells.of[segment][c];
        let p = cells.middle(segment, c);
        let Some(stuff) = Stuff::of(cell.tissue, cell.depth, segment == 3, &mut rng) else { continue };
        let Some(at) = place(ctx, h, p, segment) else { continue };
        let size = (SMALLEST * (1.0 - rng.f32()).max(1e-3).powf(-1.0 / (3.0 * SIZE_POWER))).min(biggest);
        // the way it was thrown, out from the middle of what burst, and every which way
        let out = turn * (p - middle).normalize_or_zero();
        // a few of them quick and most only knocked loose, so they lie thickest near whoever it was
        let quick = rng.f32().powf(1.4);
        let velocity = carve.blow * (0.06 + 1.1 * quick) + (out * 0.7 + rng.unit_vector() * 0.5) * speed * (0.08 + 0.5 * quick) + Vec3::Y * rng.range(0.0, 1.2);
        ctx.gobbets.throw(&mut ctx.renderer, stuff, skin, at, velocity, size);
        left -= size.powi(3) * 0.3;
        if left <= 0.0 {
            break;
        }
    }
}

/// Where a point of the standing body is now, going by the nearest piece left of its segment if what was there
/// has gone.
pub(crate) fn place(ctx: &Context, h: usize, p: Vec3, segment: usize) -> Option<Vec3> {
    let flesh = &ctx.humans[h].flesh;
    let k = flesh.owner(p, Some(segment)).map_or(segment, |k| k as usize);
    let piece = &flesh.pieces[k];
    let body = ctx.world.body(ctx.objects.get(piece.object)?.body?)?;
    Some(body.to_world(p * flesh.scale - piece.origin))
}

fn body_of(ctx: &Context, h: usize, k: usize) -> Option<glengine_physics::BodyHandle> {
    ctx.objects.get(ctx.humans[h].flesh.pieces.get(k)?.object)?.body
}

/// The piece of each other segment that one of `segment`'s joints still holds it to.
fn joined_pieces(ctx: &Context, h: usize, segment: usize) -> Vec<(usize, u32)> {
    let human = &ctx.humans[h];
    let piece_of = |body| (0..human.flesh.pieces.len()).find(|&k| body_of(ctx, h, k) == Some(body));
    let mut joined = Vec::new();
    for joint in human.joints.iter().take(JOINT_COUNT).filter_map(|&j| ctx.world.joint(j)) {
        let (Some(a), Some(b)) = (piece_of(joint.a), piece_of(joint.b)) else { continue };
        for (one, other) in [(a, b), (b, a)] {
            if human.flesh.pieces[one].segment == segment {
                joined.push((human.flesh.pieces[other].segment, one as u32));
            }
        }
    }
    joined
}

/// Fewer cells than this (about 1.7 mL) is a shred, not a piece.
pub(crate) const SHRED: usize = 8;

/// Makes pieces of whatever of `segment` is no longer joined to the rest.
/// `bent` if the skin still goes across from one to another.
fn come_apart(ctx: &mut Context, h: usize, segment: usize, changed: Vec<u16>, bent: bool) -> Vec<usize> {
    let template = ctx.humans[h].flesh.template.clone();
    let cells = &template.cells;
    let mut made = Vec::new();
    for k in changed.into_iter().map(usize::from) {
        let flesh = &mut ctx.humans[h].flesh;
        let Some(held) = &mut flesh.held[segment] else { return made };
        let mut lumps = held.lumps(cells, segment, k as u16);
        let scraps = lumps.iter().any(|l| l.len() < SHRED);
        if scraps {
            let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
            for &c in lumps.iter().filter(|l| l.len() < SHRED).flatten() {
                held.gone[c as usize] = true;
                let p = cells.middle(segment, c as usize);
                low = low.min(p - CELL);
                high = high.max(p + CELL);
            }
            let size = FINE * BLOCK as f32;
            let (b_low, b_high) = ((low / size).floor().as_ivec3(), (high / size).floor().as_ivec3());
            for z in b_low.z..=b_high.z {
                for y in b_low.y..=b_high.y {
                    for x in b_low.x..=b_high.x {
                        flesh.wall_blocks.insert(IVec3::new(x, y, z), true);
                    }
                }
            }
        }
        lumps.retain(|l| l.len() >= SHRED);
        if lumps.len() > 1 {
            root_first(&ctx.humans[h].flesh.template, &mut lumps, segment, k);
            made.extend(divide(ctx, h, k, lumps, bent));
            continue;
        }
        if scraps || lumps.is_empty() {
            let joined = joined_pieces(ctx, h, segment);
            ctx.humans[h].flesh.follow(k as u32, false, joined);
        }
        if lumps.is_empty() && body_of(ctx, h, k).is_some() {
            let object = ctx.humans[h].flesh.pieces[k].object;
            ctx.despawn(object);
        }
    }
    made
}

/// Puts what's nearest the trunk first: it stays the piece it was, so a leg goes on being worked by its hip.
pub(crate) fn root_first(template: &Template, lumps: &mut [Vec<u32>], segment: usize, k: usize) -> bool {
    let cells = &template.cells;
    if let Some((_, _, joint)) = crate::human::joint_specs().iter().find(|j| j.1 == segment).filter(|_| k == segment) {
        let off = |lump: &Vec<u32>| lump.iter().map(|&c| cells.middle(segment, c as usize).distance_squared(joint.anchor)).fold(f32::MAX, f32::min);
        let root = (0..lumps.len()).min_by(|&a, &b| off(&lumps[a]).total_cmp(&off(&lumps[b]))).unwrap_or(0);
        lumps.swap(0, root);
        return root != 0;
    }
    false
}

/// Two segments joined at a joint hold together by the flesh round it. With nearly all of that gone, so's the joint.
fn let_go_of_neighbors(ctx: &mut Context, h: usize, segment: usize) {
    for (i, (a, b, _)) in crate::human::joint_specs().iter().enumerate().filter(|(_, j)| j.0 == segment || j.1 == segment) {
        let human = &ctx.humans[h];
        let Some(joint) = human.joints.get(i).and_then(|&j| ctx.world.joint(j)) else { continue };
        let piece_of = |body| (0..human.flesh.pieces.len()).find(|&k| body_of(ctx, h, k) == Some(body));
        let (Some(one), Some(other)) = (piece_of(joint.a), piece_of(joint.b)) else { continue };
        let holds = |segment: usize, cell: u32| match &human.flesh.held[segment] {
            Some(held) => !held.gone[cell as usize] && [one, other].contains(&(held.owner[cell as usize] as usize)),
            None => true,
        };
        let parted = |segment: usize, cell: u32, axis: u8| human.flesh.held[segment].as_ref().is_some_and(|held| held.parted(cell as usize, axis));
        let touching = &human.flesh.template.touching[i];
        let left = touching.iter().filter(|&&(x, y, axis, back)| holds(*a, x) && holds(*b, y) && !if back { parted(*b, y, axis) } else { parted(*a, x, axis) });
        if left.count() * 16 < touching.len() {
            let joint = human.joints[i];
            ctx.world.remove_joint(joint);
            come_away(ctx, h, *a, *b);
        }
    }
}

/// Two segments have parted at the joint between them: where they met is torn flesh now, on both. In play each side's torn as
/// there's time for it (see `Context::cut_those_waiting`): one tear can let go of the next joint along and that of another, and
/// a leg coming to pieces was 50 to 70 ms of one frame.
pub(crate) fn come_away(ctx: &mut Context, h: usize, a: usize, b: usize) {
    for (segment, other) in [(a, b), (b, a)] {
        if ctx.can_wait() {
            ctx.tears_waiting.push_back((h, segment, other));
        } else {
            tear_off(ctx, h, segment, other);
        }
    }
}

/// Tears what's left of someone's `segment` where it met `other`.
pub(crate) fn tear_off(ctx: &mut Context, h: usize, segment: usize, other: usize) {
    let flesh = &ctx.humans[h].flesh;
    if flesh.carves_in_seg[segment].iter().any(|&i| matches!(flesh.carves[i].shape, Shape::Parting { other: o } if o == other)) {
        return;
    }
    let pieces: Vec<usize> = (0..flesh.pieces.len()).filter(|&k| flesh.pieces[k].segment == segment).collect();
    let seed = ctx.next_seed();
    let carve = Carve::new(&ctx.humans[h].flesh, &pieces, None, Shape::Parting { other }, seed);
    if ctx.humans[h].flesh.touches(&carve) {
        open(ctx, h, carve, Some(Harm::TornApart));
    }
}

/// Either side of where two pieces touch: the piece, its segment, and its cells there.
type Seam = [(usize, usize, Vec<u32>); 2];

/// Where cells of two segments still touch though nothing joins the pieces they're on any more, a lump of belly
/// left against the chest, say.
fn loose_seams(ctx: &Context, h: usize) -> Vec<Seam> {
    let flesh = &ctx.humans[h].flesh;
    let piece_of = |body| (0..flesh.pieces.len()).find(|&k| body_of(ctx, h, k) == Some(body));
    let joined: Vec<(usize, usize)> = ctx.humans[h].joints.iter().filter_map(|&j| ctx.world.joint(j)).filter_map(|j| Some((piece_of(j.a)?, piece_of(j.b)?))).collect();
    let group = flesh.groups(&joined);
    let on = |s: usize, c: u32| match &flesh.held[s] {
        Some(held) => (!held.gone[c as usize]).then_some(held.owner[c as usize] as usize),
        None => Some(s),
    };
    let cut = |s: usize, c: u32, axis: u8| flesh.held[s].as_ref().is_some_and(|held| held.parted(c as usize, axis));
    let mut seams: HashMap<(usize, usize), Seam> = HashMap::default();
    for (touching, (a, b, _)) in flesh.template.touching.iter().zip(crate::human::joint_specs()) {
        for &(x, y, axis, back) in touching {
            let (Some(one), Some(other)) = (on(a, x), on(b, y)) else { continue };
            if group[one] == group[other] || if back { cut(b, y, axis) } else { cut(a, x, axis) } {
                continue;
            }
            // what a tear along here has left, a bit of bone or tendon standing out of it, is done with
            let torn = |s: usize, c: u32, o: usize| flesh.carves.iter().any(|v| matches!(v.shape, Shape::Parting { other } if other == o) && v.concerns(s, c as usize));
            if torn(a, x, b) && torn(b, y, a) {
                continue;
            }
            let seam = seams.entry((one, other)).or_insert_with(|| [(one, a, Vec::new()), (other, b, Vec::new())]);
            seam[0].2.push(x);
            seam[1].2.push(y);
        }
    }
    let mut seams: Vec<_> = seams.into_values().filter(|s| s[0].2.len() > 3).collect();
    seams.sort_by_key(|s| (s[0].0, s[1].0));
    seams
}

/// Tears the flesh wherever a piece has come off the next segment without a joint giving way there.
pub(crate) fn part_seams(ctx: &mut Context, h: usize) {
    // what's to be torn at a joint isn't yet
    if ctx.tears_waiting.iter().any(|tear| tear.0 == h) {
        return;
    }
    let human = &ctx.humans[h];
    let now = (human.joints.iter().filter(|&&j| ctx.world.joint(j).is_some()).count(), human.flesh.pieces.len());
    if human.flesh.seams_seen == now {
        return;
    }
    ctx.humans[h].flesh.seams_seen = now;
    for seam in loose_seams(ctx, h) {
        if ctx.wounds_wait() {
            // the rest are found again next time
            ctx.humans[h].flesh.seams_seen = (0, 0);
            return;
        }
        for (k, (piece, _, at)) in seam.iter().enumerate() {
            let other = seam[1 - k].1;
            let seed = ctx.next_seed();
            let flesh = &ctx.humans[h].flesh;
            let carve = Carve::new(flesh, &[*piece], None, Shape::Parting { other }, seed).only_round(at);
            if flesh.touches(&carve) {
                open(ctx, h, carve, Some(Harm::TornApart));
            }
        }
    }
}

/// A solid round some cells, in the template's frame: their outermost points every way round.
fn solid_round(template: &Template, segment: usize, lump: &[u32]) -> Hull {
    let cells = &template.cells;
    let some: Vec<Vec3> = lump.iter().step_by(lump.len() / 4000 + 1).map(|&c| cells.middle(segment, c as usize)).collect();
    let middle = some.iter().sum::<Vec3>() / some.len() as f32;
    // eight at a time: one by one this was most of what a broken bone took
    let eights: Vec<[[f32; 8]; 3]> = some.chunks(8).map(|eight| [0, 1, 2].map(|axis| std::array::from_fn(|i| eight[i.min(eight.len() - 1)][axis]))).collect();
    let mut points: Vec<Vec3> = (0..84)
        .filter_map(|k| {
            let way = around(k, 84);
            let furthest = eights.iter().fold([f32::MIN; 8], |most, [x, y, z]| std::array::from_fn(|i| most[i].max(x[i] * way.x + y[i] * way.y + z[i] * way.z)));
            let furthest = furthest.into_iter().fold(f32::MIN, f32::max);
            let far = some.iter().copied().rev().find(|p| p.dot(way) == furthest)?;
            // rounded off to the skin, which also keeps points of one face of the grid from all lying flat
            Some(middle + (far - middle) * 0.97 + way * CELL * 0.45)
        })
        .collect();
    points.sort_by(|a, b| a.to_array().partial_cmp(&b.to_array()).unwrap());
    points.dedup_by(|a, b| a.distance_squared(*b) < 1e-7);
    Hull::from_points(&points).unwrap_or_else(|| {
        let (low, high) = points.iter().fold((Vec3::MAX, Vec3::MIN), |(low, high), &p| (low.min(p), high.max(p)));
        Hull::cuboid((high - low).max(Vec3::splat(0.008)) * 0.5).translated((low + high) * 0.5)
    })
}

/// The `k`th of `count` directions spread evenly all round.
fn around(k: usize, count: usize) -> Vec3 {
    let y = 1.0 - (k as f32 + 0.5) * 2.0 / count as f32;
    let (r, round) = ((1.0 - y * y).sqrt(), k as f32 * 2.399_963);
    Vec3::new(r * round.cos(), y, r * round.sin())
}

/// Divides piece `k` into `lumps` of its cells. The first stays piece `k`; the rest become new ones, whose
/// indices are returned. `bent` if the skin still goes across from one to another.
pub(crate) fn divide(ctx: &mut Context, h: usize, k: usize, lumps: Vec<Vec<u32>>, bent: bool) -> Vec<usize> {
    let template = ctx.humans[h].flesh.template.clone();
    let cells = &template.cells;
    let flesh = &ctx.humans[h].flesh;
    let (segment, origin, scale, object) = (flesh.pieces[k].segment, flesh.pieces[k].origin, flesh.scale, flesh.pieces[k].object);
    let Some(handle) = ctx.objects.get(object).and_then(|o| o.body) else { return Vec::new() };
    let Some(body) = ctx.world.body(handle) else { return Vec::new() };
    let total: usize = lumps.iter().map(|l| l.len()).sum();
    let mass_per_cell = ctx.humans[h].mass_per_cell[segment];
    let parts: Vec<Part> = lumps
        .par_iter()
        .enumerate()
        .map(|(i, lump)| {
            // what's lost a sliver keeps the shape it had
            let (hull, center) = match (&body.shape, i) {
                (Solid::Hull(hull), 0) if lump.len() * 10 > total * 9 => (Hull::clone(hull), Vec3::ZERO),
                _ => {
                    let (hull, center) = solid_round(&template, segment, lump).scaled(scale).centered();
                    (hull, center - origin)
                }
            };
            Part { hull, center, mass: (mass_per_cell * lump.len() as f32).max(0.004) }
        })
        .collect();
    let some: Vec<Vec<Vec3>> = lumps.iter().map(|lump| lump.iter().step_by(lump.len() / 1500 + 1).map(|&c| cells.middle(segment, c as usize)).collect()).collect();
    let holder = |local: Vec3| {
        let p = (origin + local) / scale;
        let off = |lump: &Vec<Vec3>| lump.iter().map(|c| c.distance_squared(p)).fold(f32::MAX, f32::min);
        (0..some.len()).min_by(|&a, &b| off(&some[a]).total_cmp(&off(&some[b]))).unwrap_or(0)
    };
    let Some(divided) = ctx.world.divide(handle, parts, holder) else { return Vec::new() };
    let objects = ctx.replace_with_pieces(object, &divided.pieces);
    let moved: Vec<_> = divided.pieces.iter().map(|p| (p.body, p.offset)).collect();
    ctx.gore.rehang(handle, |local| {
        let (body, offset) = moved[holder(local).min(moved.len() - 1)];
        (body, local - offset)
    });

    let human = &mut ctx.humans[h];
    human.rejoin(&divided.joints);
    human.parts.retain(|&p| p != object);
    human.parts.extend(objects.iter().map(|(id, _)| *id));
    let flesh = &mut human.flesh;
    let first = flesh.pieces.len();
    flesh.pieces[k] = flesh::Piece { object: objects[0].0, origin: origin + objects[0].1, segment };
    flesh.pieces.extend(objects[1..].iter().map(|&(object, offset)| flesh::Piece { object, origin: origin + offset, segment }));
    let held = flesh.held[segment].get_or_insert_with(|| Held::whole(cells, segment));
    for (i, lump) in lumps.iter().enumerate().skip(1) {
        lump.iter().for_each(|&c| held.owner[c as usize] = (first + i - 1) as u16);
    }
    let joined = joined_pieces(ctx, h, segment);
    let flesh = &mut ctx.humans[h].flesh;
    flesh.follow(k as u32, bent, joined);
    flesh.wall_regions.push(cells.within[segment]);
    flesh.changed = true;
    flesh.walls_changed = true;
    if matches!(segment, 9 | 15) {
        let detached = k >= crate::human::skeleton().len();
        for (i, lump) in lumps.iter().enumerate() {
            if i > 0 || !detached {
                lose_finger(ctx, h, segment, if i == 0 { k } else { first + i - 1 }, lump);
            }
        }
    }
    (first..ctx.humans[h].flesh.pieces.len()).collect()
}

/// If a piece of a hand is nothing but finger, it's lying the way the finger was bent.
fn lose_finger(ctx: &mut Context, h: usize, segment: usize, k: usize, lump: &[u32]) {
    let template = ctx.humans[h].flesh.template.clone();
    let cells = &template.cells;
    let digits: HashSet<u8> = lump.iter().map(|&c| cells.of[segment][c as usize].digit).collect();
    let Some(&least) = digits.iter().min().filter(|&&d| d > 0) else { return };
    let (finger, bone) = ((least as usize - 1) / 2, (least as usize - 1) % 2);
    let flesh = &mut ctx.humans[h].flesh;
    let turn = flesh.hands.lose((segment == 15) as usize, finger, bone);
    let (origin, scale) = (flesh.pieces[k].origin, flesh.scale);
    let Some(body) = body_of(ctx, h, k).and_then(|b| ctx.world.body_mut(b)) else { return };
    let (_, turned, _) = turn.to_scale_rotation_translation();
    body.position = body.to_world(turn.transform_point3(origin / scale) * scale - origin);
    body.rotation *= turned;
}

/// Something far past breaking the bone where it lands, a cannonball, a wheel or a blast: what it hits is pulped,
/// what's round that comes off in lumps, and what's past those may or may not be left joined to anything.
pub(crate) struct Smash {
    human: usize,
    point: Vec3,
    dir: Vec3,
    /// How many times over what it takes to do this.
    hard: f32,
    reach: f32,
    scale: f32,
    near: std::vec::IntoIter<(usize, Vec3, Vec3)>,
    rng: Rng,
    thrown: Vec<usize>,
    /// The limbs it burst and where, to see what they still hang by.
    burst: Vec<(usize, Vec3)>,
    /// What something going right through bores out of each piece on its way.
    bored: std::vec::IntoIter<(usize, Shape)>,
}

/// The middle of the skull in the template's frame and how far its outside is from there each way with the scalp on it
/// (see `head` in anatomy.rs), and the slope of the plane its vault opens above, from the brow down to the nape.
const SKULL: Vec3 = Vec3::new(0.0, 1.655, -0.006);
const SCALP: Vec3 = Vec3::new(0.076, 0.097, 0.099);
const BROW_TO_NAPE: f32 = 0.22;
/// What's inside it, the brain and the fluid round it.
const BRAINPAN: Form = Form::Ellipsoid { center: Vec3::new(0.0, 1.668, -0.009), radii: Vec3::new(0.0615, 0.066, 0.081), rotation: glam::Quat::IDENTITY };

/// A skull burst from inside or stove in, `hard` times what opens it at all: the vault comes away in plates along its
/// cracks, first where it's struck or the shot was going to come out (`at`). The first of them go to bits, the last hang on by the
/// scalp, and the face and the base of the skull stay.
fn vault(at: Vec3, hard: f32, rng: &mut Rng) -> Shape {
    /// Plates a whole head would break into; about half of them are of the vault. That makes them 5 to 7 cm across, as
    /// they are when a skull bursts.
    const PLATES: usize = 22;
    let above = |p: Vec3| p.y - SKULL.y - BROW_TO_NAPE * p.z;
    let worst = ((at - SKULL) / SCALP + Vec3::Y * 0.6).normalize_or(Vec3::Y);
    let spin = glam::Quat::from_rotation_y(rng.range(0.0, 6.0));
    let mut lumps: Vec<(Vec3, Fate)> = [(0.0, 1.6, 0.05), (0.0, 1.605, 0.0), (0.0, 1.6, -0.05), (0.035, 1.6, 0.0), (-0.035, 1.6, 0.0)].map(|(x, y, z)| (Vec3::new(x, y, z), Fate::Stays)).to_vec();
    let mut plates: Vec<(Vec3, f32)> = Vec::new();
    for k in 0..PLATES {
        let way = (spin * around(k, PLATES) + rng.unit_vector() * 0.16).normalize();
        let seed = SKULL + way * SCALP * 0.93;
        if above(seed) > 0.008 { plates.push((seed, way.dot(worst) + rng.range(-0.12, 0.12))) } else { lumps.push((seed, Fate::Stays)) }
    }
    plates.sort_by(|a, b| b.1.total_cmp(&a.1));
    let opened = ((plates.len() as f32 * 0.32 * hard).round() as usize).clamp(2, plates.len());
    let whole = opened as f32 > plates.len() as f32 * 0.6;
    lumps.extend(plates.iter().enumerate().map(|(i, &(seed, _))| {
        (seed, match i {
            i if i >= opened => Fate::Stays,
            i if i * 5 < opened => Fate::Goes,
            i if i + 3 >= opened => Fate::Hangs,
            _ if rng.f32() < 0.3 => Fate::Goes,
            _ => Fate::Leaves,
        })
    }));
    Shape::Burst { at: SKULL, reach: 0.135, lumps, skull: Some(if whole { SKULL.y - 0.03 } else { f32::MAX }) }
}

/// Ties `flap`, a piece that's just broken loose of `base`, to it by the skin that still goes across between them: it swings
/// on that as on a hinge.
fn hinge(ctx: &mut Context, h: usize, base: usize, flap: usize, open: f32) {
    let flesh = &ctx.humans[h].flesh;
    let template = flesh.template.clone();
    let cells = &template.cells;
    let segment = flesh.pieces[flap].segment;
    let Some(held) = &flesh.held[segment] else { return };
    let on = |c: usize, k: usize| !held.gone[c] && held.owner[c] as usize == k;
    // where the two of them touch near the skin
    let seam: Vec<Vec3> = (0..cells.of[segment].len())
        .filter(|&c| on(c, flap) && cells.of[segment][c].depth < 1.6 * CELL)
        .map(|c| cells.middle(segment, c))
        .filter(|&p| Vec3::AXES.iter().any(|&a| [p + a * CELL, p - a * CELL].iter().any(|&q| cells.at(q).is_some_and(|(s, c)| s == segment && on(c, base)))))
        .collect();
    if seam.len() < 5 {
        return;
    }
    let mean = seam.iter().sum::<Vec3>() / seam.len() as f32;
    let out = way_out(&template.quick, mean);
    // it folds along the seam, which is the longest way the seam runs
    let mut along = out.any_orthonormal_vector();
    for _ in 0..12 {
        along = seam.iter().map(|&p| (p - mean) * (p - mean).dot(along)).sum::<Vec3>().reject_from(out).normalize_or(along);
    }
    let its: Vec<Vec3> = (0..cells.of[segment].len()).filter(|&c| on(c, flap)).step_by(7).map(|c| cells.middle(segment, c)).collect();
    let across = (its.iter().sum::<Vec3>() / its.len().max(1) as f32 - mean).reject_from(out).reject_from(along).normalize_or(along.cross(out));
    let long = seam.iter().map(|&p| (p - mean).dot(along)).fold((f32::MAX, f32::MIN), |(low, high), t| (low.min(t), high.max(t)));
    let anchor = mean + out * template.quick.depth(mean) * 0.8;
    let (scale, origin) = (flesh.scale, flesh.pieces[base].origin);
    let (Some(a), Some(b)) = (body_of(ctx, h, base), body_of(ctx, h, flap)) else { return };
    let Some(body) = ctx.world.body(a) else { return };
    // turning about it this way round lifts the flap off outwards
    let axis = body.rotation * across.cross(out);
    let holds = tear::SKIN_HOLDS * (long.1 - long.0 + CELL) * scale * 0.5;
    let desc = JointDesc::hinge(body.to_world(anchor * scale - origin), axis).limits(-0.2, 2.5).damping(0.0006).stretches(holds, 0.03);
    let Some(joint) = ctx.world.add_joint(a, b, desc) else { return };
    ctx.humans[h].joints.push(joint);
    ctx.humans[h].flesh.bend_skin(base as u32, flap as u32, across, across.dot(mean), 0.022);
    if let Some(body) = ctx.world.body_mut(b) {
        body.angular_velocity += axis * open;
        body.wake();
    }
}

impl Smash {
    /// `flight` is where something that went right through was, which way it was going and how far round it is.
    pub(crate) fn new(ctx: &mut Context, h: usize, object: ObjectId, mut point: Vec3, dir: Vec3, overmatch: f32, flight: Option<(Vec3, Vec3, f32)>) -> Option<Self> {
        let flesh = &ctx.humans[h].flesh;
        let hit = flesh.pieces.iter().position(|p| p.object == object)?;
        let (cells, scale) = (&flesh.template.cells, flesh.scale);
        let reach = (0.045 * overmatch.cbrt()).min(0.13) / scale;
        // a skull bursts as one thing, wherever it's hit
        let skull = flesh.pieces[hit].segment == 3 && !flesh.spoiled(SKULL + Vec3::Y * 0.045) && flight.is_none();
        let mut bored = Vec::new();
        if let Some((from, way, radius)) = flight {
            for k in 0..flesh.pieces.len() {
                let Some(body) = body_of(ctx, h, k).and_then(|b| ctx.world.body(b)) else { continue };
                let on_way = |far: f32| (flesh.to_rest(k, body, from + way * far), radius / scale);
                bored.push((k, Shape::Tunnel { path: vec![on_way(-0.5), on_way(1.5)] }));
            }
            // it bursts out of the far side
            let body = body_of(ctx, h, hit).and_then(|b| ctx.world.body(b))?;
            let (start, along) = (flesh.to_rest(hit, body, from), body.rotation.inverse() * way);
            let mut out = start + along * (flesh.pieces[hit].origin / scale - start).dot(along);
            while flesh.template.quick.depth(out) > 0.03 {
                out += along * 0.005;
            }
            point = body.to_world(out * scale - flesh.pieces[hit].origin);
        }
        // every piece it's near enough to, and where in it
        let mut near: Vec<(usize, Vec3, Vec3)> = Vec::new();
        for (k, piece) in flesh.pieces.iter().enumerate().filter(|&(k, _)| !skull || k == hit) {
            let Some(body) = body_of(ctx, h, k).and_then(|b| ctx.world.body(b)) else { continue };
            let (mut rest, along) = (flesh.to_rest(k, body, point), body.rotation.inverse() * dir);
            if k == hit && flight.is_none() {
                // something this quick is met before it arrives, so where it'll land is level with that
                let (middle, axis) = (piece.origin / scale, runs(piece.segment));
                rest = middle + axis * (rest - middle).dot(axis).clamp(-0.2 / scale, 0.2 / scale) + along * (0.01 / scale);
            } else {
                let (low, high) = cells.within[piece.segment];
                if rest.distance(rest.clamp(low, high)) > reach * 0.7 {
                    continue;
                }
            }
            near.push((k, rest, along));
        }
        Some(Self { human: h, point, dir, hard: overmatch, reach, scale, near: near.into_iter(), rng: Rng::new(ctx.next_seed()), thrown: Vec::new(), burst: Vec::new(), bored: bored.into_iter() })
    }

    /// What it does to piece `k`, struck at `at` going `along` in its own frame. What's nearest goes to bits, what's round
    /// that comes off in lumps or rags, and further out it holds.
    fn burst(&mut self, ctx: &Context, k: usize, at: Vec3) -> Shape {
        let flesh = &ctx.humans[self.human].flesh;
        if flesh.pieces[k].segment > 3 {
            self.burst.push((k, at));
        }
        let rng = &mut self.rng;
        if flesh.pieces[k].segment == 3 && at.distance(SKULL) < 0.125 && !flesh.spoiled(SKULL + Vec3::Y * 0.045) {
            return vault(at, self.hard, rng);
        }
        // someone already in a hundred bits doesn't need a hundred more
        let room = (1.0 - flesh.pieces.len() as f32 / 90.0).max(0.0);
        let reach = self.reach;
        let lumps = (0..6 + (room * (5.0 + reach * self.scale * 90.0)) as usize).map(|_| {
            let far = rng.range(0.15, 1.05);
            let fate = match rng.f32() {
                _ if far < 0.5 => Fate::Goes,
                f if f < 0.32 * room => Fate::Leaves,
                f if f < 0.62 => Fate::Goes,
                _ => Fate::Stays,
            };
            (at + rng.unit_vector() * reach * far, fate)
        });
        Shape::Burst { at, reach, lumps: lumps.collect(), skull: None }
    }

    pub(crate) fn advance(&mut self, ctx: &mut Context) -> bool {
        let (h, point, dir) = (self.human, self.point, self.dir);
        let work = self.bored.next().or_else(|| self.near.next().map(|(k, at, _)| (k, self.burst(ctx, k, at))));
        if let Some((k, shape)) = work {
            let flesh = &ctx.humans[h].flesh;
            let segment = flesh.pieces[k].segment;
            // and what it's already knocked off that
            let pieces: Vec<usize> = std::iter::once(k).chain(self.thrown.iter().copied().filter(|&t| flesh.pieces[t].segment == segment)).collect();
            let hanging: Vec<Vec3> = match &shape {
                Shape::Burst { lumps, .. } => lumps.iter().filter(|l| l.1 == Fate::Hangs).map(|l| l.0).collect(),
                _ => Vec::new(),
            };
            let mut carve = Carve::new(flesh, &pieces, None, shape, self.rng.next_u64());
            carve.blow = dir * (3.5 + 2.5 * self.hard.sqrt().min(4.0));
            if flesh.touches(&carve) {
                let mut off = open(ctx, h, carve, Some(Harm::Crushed));
                for at in hanging {
                    let flesh = &ctx.humans[h].flesh;
                    let inside = at - way_out(&flesh.template.quick, at) * 0.006;
                    let Some(flap) = flesh.owner(inside, Some(segment)).map(|o| o as usize).filter(|flap| off.contains(flap)) else { continue };
                    off.retain(|&o| o != flap);
                    hinge(ctx, h, k, flap, self.rng.range(6.0, 20.0) * self.hard.min(2.0));
                }
                self.thrown.extend(off);
            }
            return true;
        }
        // what's left of a limb with no bone in it hangs by that, or comes away
        for (k, at) in std::mem::take(&mut self.burst) {
            let n = runs(ctx.humans[h].flesh.pieces[k].segment);
            self.thrown.extend(tear::weaken(ctx, h, k, n, n.dot(at), 20.0 * self.hard));
        }
        let throw = self.hard.sqrt().clamp(0.7, 2.2);
        for k in std::mem::take(&mut self.thrown) {
            let rng = &mut self.rng;
            if let Some(body) = body_of(ctx, h, k).and_then(|b| ctx.world.body_mut(b)) {
                // lumps fly; a whole limb that's lost its hold only drops
                if body.mass() < 1.0 {
                    let out = (body.position - point).normalize_or(dir);
                    body.linear_velocity += dir * rng.range(1.0, 4.5) * throw + out * rng.range(0.5, 3.0) * throw + Vec3::Y * rng.range(0.0, 1.5);
                    body.angular_velocity += rng.unit_vector() * 14.0;
                }
                body.wake();
            }
        }
        ctx.gore.burst(point, 1.0);
        ctx.gore.spray(point, dir, 70, 6.0 * throw, 0.45);
        false
    }
}

impl Flesh {
    /// Which finger or toe piece `k` is, if it's nothing else.
    pub(crate) fn finger(&self, k: usize) -> Option<String> {
        let segment = self.pieces[k].segment;
        let names = match segment {
            9 | 15 => ["index finger", "middle finger", "ring finger", "little finger", "thumb"],
            6 | 12 => ["big toe", "second toe", "third toe", "fourth toe", "little toe"],
            _ => return None,
        };
        let held = self.held[segment].as_ref()?;
        let digits: HashSet<u8> = self.template.cells.of[segment].iter().enumerate().filter(|&(c, _)| held.owner[c] as usize == k && !held.gone[c]).map(|(_, cell)| cell.digit.div_ceil(2)).collect();
        let finger = digits.iter().find(|&&d| d > 0).filter(|_| digits.iter().filter(|&&d| d > 0).count() == 1)?;
        // a bit of palm or sole on the end of it doesn't make it anything else
        (held.owner.iter().filter(|&&o| o as usize == k).count() < 140).then(|| format!("{} {}", if segment < 10 { "left" } else { "right" }, names[*finger as usize - 1]))
    }

    /// Blood coming up over the skin nearest `at`, so many mL/s, for so many seconds.
    fn well_up(&mut self, at: Vec3, segment: usize, flow: f32, lasts: f32) {
        const MOST: usize = 80;
        let anatomy = &self.template.quick;
        let mut skin = at;
        for _ in 0..5 {
            skin += way_out(anatomy, skin) * anatomy.depth(skin);
        }
        if let Some(piece) = self.owner(skin, Some(segment)).filter(|_| self.wells.len() < MOST) {
            self.wells.push(flesh::Well { at: skin, piece, flow, lasts, gathered: 0.2 });
        }
    }

    /// The middles of the cells `carve` takes or cuts apart.
    pub(crate) fn touched(&self, carve: &Carve) -> Vec<Vec3> {
        let held = self.held[carve.segment].as_ref();
        carve.crosses(|k| held.is_none_or(|held| !held.gone[k]))
    }

    pub(crate) fn touches(&self, carve: &Carve) -> bool {
        !self.touched(carve).is_empty()
    }

    /// Everything `carve` went through.
    pub(crate) fn through(&self, carve: &Carve) -> Through {
        let t = &self.template;
        let anatomy = &t.insides.anatomy;
        let gone = |p: Vec3, tissue: Tissue| carve.ruins(p, tissue, 0.02);
        let concerned = |p: Vec3| t.cells.near(p, |_, _| true).is_some_and(|(s, k)| carve.concerns(s, k));
        let parted = |a: Vec3, b: Vec3, tissue: Tissue| carve.parts((a, tissue), (b, tissue));
        let mut through = Through::default();
        let mut opened: Vec<(Tissue, usize, Vec3)> = Vec::new();
        let mid = (carve.low + carve.high) * 0.5;
        let reach = (carve.high - carve.low).length() * 0.5 + 0.025;
        for ((form, tissue), &owner) in anatomy.parts.iter().zip(&t.insides.owners) {
            if form.distance(mid) > reach {
                continue;
            }
            let points: Vec<Vec3> = match *form {
                Form::Cone { a, b, .. } => {
                    let steps = (a.distance(b) / 0.003).ceil().max(1.0) as usize;
                    (0..=steps).map(|i| a.lerp(b, i as f32 / steps as f32)).collect()
                }
                Form::Ellipsoid { center, radii, rotation } => (0..24).flat_map(|k| [0.45, 0.9].map(|far| center + rotation * (around(k, 24) * radii * far))).chain([center]).collect(),
            };
            let taken = points.iter().find(|&&p| carve.reaches(p, 0.0) && gone(p, *tissue)).copied();
            let cone = matches!(form, Form::Cone { .. });
            let taken = taken.or_else(|| points.windows(2).filter(|_| cone).find(|w| carve.reaches(w[0], 0.0) && parted(w[0], w[1], *tissue)).map(|w| w[0]));
            if let Some(at) = taken.filter(|&p| concerned(p)) {
                through.hurt.push(owner);
                opened.push((*tissue, owner, at));
            }
        }
        through.hurt.sort_unstable();
        through.hurt.dedup();

        // vessels by where along them they were opened, each stretch once
        for (i, vessel) in t.insides.vessels.iter().enumerate() {
            for (s, pair) in vessel.path.windows(2).enumerate() {
                if self.severed.contains(&(i, s)) {
                    continue;
                }
                let span = pair[0].distance(pair[1]);
                if !carve.reaches(pair[0].midpoint(pair[1]), span * 0.5) {
                    continue;
                }
                let steps = (span / 0.002).ceil().max(1.0) as usize;
                let along = (pair[1] - pair[0]).normalize_or_zero();
                let point = |k: usize| pair[0].lerp(pair[1], k as f32 / steps as f32);
                let at = (0..steps).find(|&k| {
                    let (a, b) = (point(k), point(k + 1));
                    carve.reaches(a, 0.0) && (gone(a, Tissue::Artery) || parted(a, b, Tissue::Artery)) && concerned(a)
                });
                let Some(k) = at else { continue };
                let at = point(k);
                // cut right across only if it's gone at each side of its bore as well as down the middle
                let side = along.any_orthonormal_vector() * vessel.radius * 0.8;
                let severed = [side, -side, along.cross(side), -along.cross(side)].iter().all(|&off| gone(at + off, Tissue::Artery) || parted(at + off, point(k + 1) + off, Tissue::Artery));
                // an artery spurts from the heart's side and seeps from the other; a vein pours from the side
                // blood comes back from
                let full = Bleed::vessel(vessel.radius, vessel.arterial, severed);
                let seep = Bleed { rate: full.rate * 0.25, speed: full.speed * 0.4, pulsing: false, ..full };
                let (heart_side, far_side) = if vessel.arterial { (full, seep) } else { (seep, full) };
                through.bleeds.push(Opened { stretch: Some((i, s)), structure: vessel.structure, at, way: along, bleed: heart_side });
                through.bleeds.push(Opened { stretch: Some((i, s)), structure: vessel.structure, at, way: -along, bleed: far_side });
            }
        }
        // then each organ that bleeds freely, once
        let mut bled: HashSet<usize> = HashSet::default();
        for (tissue, owner, at) in opened {
            if let Some(bleed) = flesh::organ_bleed(tissue).filter(|_| bled.insert(owner)) {
                through.bleeds.push(Opened { stretch: None, structure: owner, at, way: way_out(&t.quick, at), bleed });
            }
        }

        // muscle: how much of the slice across the limb here it went through, ahead of the bone and behind it
        let middle = (carve.low + carve.high) * 0.5;
        through.muscle = muscle_cut(carve);
        if through.muscle[0].max(through.muscle[1]) > 0.02 {
            let ooze = Bleed { rate: 8.0, speed: 0.3, pulsing: false, duration: 240.0, flow: 0.6 * (through.muscle[0] + through.muscle[1]), tone: 1.0 };
            through.bleeds.push(Opened { stretch: None, structure: t.skin_of(carve.segment), at: middle, way: way_out(&t.quick, middle), bleed: ooze });
        }
        through
    }
}

/// Share of the muscle cross-section across `carve`'s segment cut ahead of and behind its bone.
pub(crate) fn muscle_cut(carve: &Carve) -> [f32; 2] {
    let t = &carve.template;
    let n = runs(carve.segment);
    // the slice is taken where it cut, not at the middle of its box, which a long edge laid slantwise across a
    // limb puts well off the part it went through
    let cells = &t.cells.of[carve.segment];
    let took: Vec<f32> = (t.cells.in_box(carve.segment, carve.low - 0.004, carve.high + 0.004).into_iter())
        .filter(|&k| cells[k].tissue == Tissue::Muscle)
        .map(|k| (t.cells.middle(carve.segment, k), cells[k].depth))
        .filter(|&(p, depth)| carve.reaches(p, 0.004) && carve.ruins(p, Tissue::Muscle, depth))
        .map(|(p, _)| n.dot(p))
        .collect();
    let at = if took.is_empty() { n.dot((carve.low + carve.high) * 0.5) } else { took.iter().sum::<f32>() / took.len() as f32 };
    let (mut bone, mut bones) = (0.0, 0.0);
    let mut muscle: Vec<(Vec3, f32)> = Vec::new();
    // three layers of them: along one of the grid's own ways, as most segments run, only those need be gone through
    let (mut low, mut high) = t.cells.within[carve.segment];
    for axis in (0..3).filter(|&axis| n[axis].abs() > 0.9999) {
        (low[axis], high[axis]) = (at / n[axis] - CELL * 1.6, at / n[axis] + CELL * 1.6);
    }
    for k in t.cells.in_box(carve.segment, low, high) {
        let (p, cell) = (t.cells.middle(carve.segment, k), &cells[k]);
        if (n.dot(p) - at).abs() > CELL * 1.5 {
            continue;
        }
        match cell.tissue {
            Tissue::Bone | Tissue::SpongyBone => (bone, bones) = (bone + p.z, bones + 1.0),
            Tissue::Muscle => muscle.push((p, cell.depth)),
            _ => {}
        }
    }
    let hit = |p: Vec3, depth: f32| carve.reaches(p, 0.004) && (carve.ruins(p, Tissue::Muscle, depth) || carve.parts((p - n * 0.009, Tissue::Muscle), (p + n * 0.009, Tissue::Muscle)));
    // few of them are anywhere near it, and a shot asks this of a dozen holes: shared out, each waited for the last thread of several
    let muscle: Vec<(Vec3, bool)> = muscle.into_iter().map(|(p, depth)| (p, hit(p, depth))).collect();
    let line = if bones > 0.0 { bone / bones } else { muscle.iter().map(|c| c.0.z).sum::<f32>() / muscle.len().max(1) as f32 };
    [true, false].map(|ahead| {
        let side: Vec<bool> = muscle.iter().filter(|c| (c.0.z >= line) == ahead).map(|c| c.1).collect();
        // three layers of cells were looked at and it needn't cross them all
        (side.iter().filter(|&&c| c).count() as f32 * 2.2 / side.len().max(1) as f32).min(1.0)
    })
}

/// Somewhere a wound has opened that bleeds: the stretch of vessel if it's one, what it's part of, where it is and
/// which way it bleeds.
pub(crate) struct Opened {
    stretch: Option<(usize, usize)>,
    structure: usize,
    at: Vec3,
    way: Vec3,
    bleed: Bleed,
}

/// What a wound went through.
#[derive(Default)]
pub(crate) struct Through {
    /// Each structure, once.
    pub(crate) hurt: Vec<usize>,
    pub(crate) bleeds: Vec<Opened>,
    /// How much of the muscle ahead of the bone and behind it, 0 to 1.
    pub(crate) muscle: [f32; 2],
}

/// Each part `carve` took any of is hurt by `harm`, vessels bleed from both their ends, organs and muscle from where
/// they're open, and the joints cut muscle worked lose what it gave.
fn aftermath(ctx: &mut Context, h: usize, carve: &Carve, harm: Harm) {
    let through = ctx.humans[h].flesh.through(carve);
    let time = ctx.time;
    let human = &mut ctx.humans[h];
    human.injure(carve.template.skin_of(carve.segment), harm, time);
    human.damage_muscle(carve.segment, through.muscle[0], through.muscle[1], Harm::Cut, time);
    for structure in through.hurt {
        human.injure(structure, harm, time);
    }
    for Opened { stretch, structure, at, way, bleed } in through.bleeds {
        ctx.humans[h].flesh.severed.extend(stretch);
        ctx.humans[h].vitals.add_wound(bleed, Some(structure));
        // a little way back from where it was cut, so it stays with the side it's on
        let back = at - way * 0.011;
        let flesh = &ctx.humans[h].flesh;
        if flesh.owner(at + way * 0.03, Some(carve.segment)) != flesh.owner(back, Some(carve.segment)) {
            // the end's bare, as at a stump: it spurts the way the vessel ran
            bleed_from(ctx, h, back, way, carve.segment, bleed);
            continue;
        }
        // their own flesh is still in front of it, so the blood comes out of the wound's mouth: from under the skin
        // there, mostly the way out and a little the way it was going
        let anatomy = &flesh.template.quick;
        let out = mouth(carve, at);
        let mut skin = back;
        for _ in 0..40 {
            if anatomy.depth(skin) < 0.004 {
                break;
            }
            skin += out * 0.004;
        }
        bleed_from(ctx, h, skin, (out + way * 0.35).normalize(), carve.segment, bleed);
    }
}

/// Which way a wound opens from `at` inside it: back the way a blade came in, or else straight out through the skin.
fn mouth(carve: &Carve, at: Vec3) -> Vec3 {
    let straight = way_out(&carve.template.quick, at);
    match &carve.shape {
        Shape::Gash { quad, .. } => (quad[0] + quad[1] - quad[2] - quad[3]).normalize_or(straight),
        Shape::Crater { out, .. } => *out,
        _ => straight,
    }
}

/// A number from -1 to 1 for a place, the same each time but nothing like the next place's.
pub(crate) fn way(p: Vec3, salt: u32) -> f32 {
    noise(p * 45.0, 0x5BD1 ^ salt)
}

/// Blood coming out of whichever piece of `segment` has a point in it.
pub(crate) fn bleed_from(ctx: &mut Context, h: usize, at: Vec3, way: Vec3, segment: usize, bleed: Bleed) {
    let flesh = &ctx.humans[h].flesh;
    let Some(k) = flesh.owner(at, Some(segment)) else { return };
    let Some(body) = body_of(ctx, h, k as usize) else { return };
    let point = at * flesh.scale - flesh.pieces[k as usize].origin;
    ctx.gore.attach_person_bleeder(h, body, point, way, bleed);
    // what doesn't spurt clear wells up over the edge of the wound nearest it and runs
    ctx.humans[h].flesh.well_up(at, segment, bleed.welling(), bleed.duration);
}

/// Where someone's wounds open at the skin, as they are now: the middle of each opening, the way out of it (zero
/// if it goes right round a limb), how far across it is, m, and the piece of them it's on, widest first. Openings
/// that run into each other on one segment are one, however many cuts made them. For a camera or a dressing to
/// find them by.
pub fn wound_mouths(ctx: &Context, human: usize) -> Vec<(Vec3, Vec3, f32, ObjectId)> {
    let Some(flesh) = ctx.humans.get(human).map(|h| &h.flesh) else { return Vec::new() };
    let template = &flesh.template;
    let cells = &template.cells;
    // the cells under the skin that a wound took or came within a cell of (the outermost may be centered a cell
    // and a bit down), in the order found: the map is only for looking a neighbor up, since its own order changes
    // from run to run
    let mut open: Vec<(IVec3, Vec3, usize)> = Vec::new();
    let mut found: HashMap<IVec3, usize> = HashMap::default();
    for carve in &flesh.carves {
        for (k, cell) in cells.of[carve.segment].iter().enumerate() {
            let p = cells.middle(carve.segment, k);
            let key = (p / CELL).floor().as_ivec3();
            if cell.depth < 1.5 * CELL && carve.concerns(carve.segment, k) && carve.reaches(p, CELL) && carve.clears(p, Tissue::Skin, cell.depth) > -CELL && !found.contains_key(&key) {
                found.insert(key, open.len());
                open.push((key, p, carve.segment));
            }
        }
    }
    let mut seen = vec![false; open.len()];
    let mut mouths = Vec::new();
    for first in 0..open.len() {
        if seen[first] {
            continue;
        }
        seen[first] = true;
        let mut cluster = vec![first];
        let mut next = 0;
        while next < cluster.len() {
            let (at, _, segment) = open[cluster[next]];
            next += 1;
            for off in 0..27 {
                let beside = at + IVec3::new(off % 3, off / 3 % 3, off / 9) - 1;
                // an arm hangs a cell from the trunk, and one wound through both isn't one opening
                if let Some(&k) = found.get(&beside).filter(|&&k| !seen[k] && open[k].2 == segment) {
                    seen[k] = true;
                    cluster.push(k);
                }
            }
        }
        let count = cluster.len() as f32;
        let middle = cluster.iter().map(|&k| open[k].1).sum::<Vec3>() / count;
        let out = cluster.iter().map(|&k| way_out(&template.quick, open[k].1)).sum::<Vec3>() / count;
        let out = if out.length() > 0.4 { out.normalize() } else { Vec3::ZERO };
        let across = 2.0 * cluster.iter().map(|&k| open[k].1.distance(middle)).fold(0.0, f32::max);
        let segment = open[first].2;
        let piece = flesh.owner(middle, Some(segment)).map_or(segment, |k| k as usize);
        if let (Some(at), Some(tip)) = (place(ctx, human, middle, segment), place(ctx, human, middle + out * 0.05, segment)) {
            mouths.push((at, (tip - at).normalize_or_zero(), across * flesh.scale, flesh.pieces[piece].object));
        }
    }
    mouths.sort_by(|a, b| b.2.total_cmp(&a.2));
    mouths
}

/// The shortest way out of the body from a point in it.
pub(crate) fn way_out(anatomy: &Bounded, p: Vec3) -> Vec3 {
    let d = |off: Vec3| anatomy.depth(p - off) - anatomy.depth(p + off);
    Vec3::new(d(Vec3::X * 0.004), d(Vec3::Y * 0.004), d(Vec3::Z * 0.004)).normalize_or(Vec3::Z)
}

/// The ways a piece is bent within itself, and which of its cells go with each: only a hand's fingers are. From
/// where the piece is to where the standing body had them.
pub(crate) fn bends(flesh: &Flesh, k: usize) -> Vec<(Option<u8>, Mat4)> {
    let segment = flesh.pieces[k].segment;
    if !matches!(segment, 9 | 15) {
        return vec![(None, Mat4::IDENTITY)];
    }
    let first = if segment == 9 { 0 } else { hand::EACH };
    let turns = flesh.hands.turns();
    let on = |bone: usize| flesh.owner(hand::root(first + bone), Some(segment)) == Some(k as u32);
    [(Some(0), Mat4::IDENTITY)].into_iter().chain((0..hand::EACH).filter(|&b| on(b)).map(|b| (Some(b as u8 + 1), turns[first + b].inverse()))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::Build;
    use crate::flesh::tests::whole_flesh;

    fn gash(z_from: f32, z_to: f32) -> Carve {
        let quad = [Vec3::new(-0.1, 0.7, z_from), Vec3::new(0.3, 0.7, z_from), Vec3::new(0.3, 0.7, z_to), Vec3::new(-0.1, 0.7, z_to)];
        thigh(Shape::Gash { quad, n: Vec3::Y }, 7)
    }

    fn thigh(shape: Shape, seed: u64) -> Carve {
        Carve::new(&whole_flesh(), &[4], None, shape, seed)
    }

    fn carved(carve: Carve) -> Flesh {
        let mut flesh = whole_flesh();
        flesh.record_carve(carve.clone());
        flesh.show(&carve);
        flesh.rebuild_walls(usize::MAX);
        flesh
    }

    #[test]
    fn a_gash_gapes_most_in_muscle_and_hardly_in_bone() {
        let cut = gash(0.0, 0.2);
        let width = |tissue: Tissue, z: f32| (0..100).map(|i| i as f32 * 0.0002).take_while(|&y| cut.clears(Vec3::new(0.09, 0.7 + y, z), tissue, 0.02) > 0.0).last().unwrap_or(0.0);
        let (muscle, bone, bottom) = (width(Tissue::Muscle, 0.05), width(Tissue::Bone, 0.05), width(Tissue::Muscle, 0.001));
        assert!(muscle > 0.004 && bone < 0.002 && bottom < muscle * 0.6, "muscle {muscle}, bone {bone}, at the bottom {bottom}");
        assert!(cut.clears(Vec3::new(0.09, 0.7, -0.02), Tissue::Muscle, 0.02) < 0.0, "it goes past where the blade stopped");
    }

    #[test]
    fn a_cut_opens_only_the_skin_of_the_build_it_was_made_in() {
        let (man, other) = (Build::MAN, Build { genitals: true, ..Build::MAN });
        let (mut one, two) = (flesh::tests::whole_flesh_of(&man), flesh::tests::whole_flesh_of(&other));
        assert!(!Arc::ptr_eq(&one.template, &two.template));
        assert!(Arc::ptr_eq(&one.template, &Template::of(&man)));
        let (before, untouched) = (one.triangles.clone(), two.triangles.clone());
        let carve = Carve::new(&one, &[4], None, Shape::Gash { quad: [Vec3::new(-0.1, 0.7, 0.0), Vec3::new(0.3, 0.7, 0.0), Vec3::new(0.3, 0.7, 0.2), Vec3::new(-0.1, 0.7, 0.2)], n: Vec3::Y }, 7);
        assert!(Arc::ptr_eq(&carve.template, &one.template));
        one.record_carve(carve.clone());
        one.show(&carve);
        assert_ne!(one.triangles, before, "the cut opened nothing in the skin it was made in");
        assert!(one.carves.len() == 1 && two.carves.is_empty());
        assert_eq!(two.triangles, untouched);
    }

    #[test]
    fn walls_follow_the_solid_side_of_each_face() {
        let flesh = whole_flesh();
        let cells = &flesh::man().cells;
        let wall = |segment, cell| Wall { rest: cells.middle(segment, cell), normal: Vec3::ZERO, facing: Vec3::ZERO, piece: NONE, blend: Blend::default(), open: 1.0, torn: 0.0, made: 0.0 };
        let mut walls = Walls {
            vertices: vec![wall(4, 0), wall(10, 0), wall(10, 1), wall(10, 2)],
            base_vertices: 4,
            raw: vec![
                WallFace { corners: [0, 1, 2, 3], inside: cells.middle(4, 0) },
                WallFace { corners: [0, 1, 2, 3], inside: cells.middle(10, 0) },
            ],
            triangles: Vec::new(),
        };
        for _ in 0..2 {
            flesh.place_wall(&mut walls);
            assert_eq!(walls.triangles, [[0, 1, 2], [0, 2, 3], [4, 5, 6], [4, 6, 7]]);
            assert!(walls.vertices[0..4].iter().all(|v| v.piece == 4));
            assert!(walls.vertices[4..].iter().all(|v| v.piece == 10));
            assert_eq!(walls.vertices.len(), 8);
        }
    }

    #[test]
    fn root_first_reports_a_swap_with_equal_halves() {
        let segment = 4;
        let cells = &flesh::man().cells;
        let (_, _, joint) = crate::human::joint_specs().into_iter().find(|j| j.1 == segment).unwrap();
        let mut order: Vec<_> = (0..cells.of[segment].len() as u32).collect();
        order.sort_by(|&a, &b| {
            let distance = |i: u32| cells.middle(segment, i as usize).distance_squared(joint.anchor);
            distance(a).total_cmp(&distance(b))
        });
        let (near, far) = (order[0], *order.last().unwrap());
        let mut halves = [vec![far], vec![near]];
        assert!(root_first(&flesh::man(), &mut halves, segment, segment));
        assert_eq!(halves[0], [near]);
    }

    #[test]
    fn a_carve_cannot_touch_cells_that_are_already_gone() {
        let cut = gash(0.01, 0.2);
        let mut flesh = whole_flesh();
        assert!(flesh.touches(&cut));
        let mut held = Held::whole(&flesh::man().cells, cut.segment);
        held.gone.fill(true);
        flesh.held[cut.segment] = Some(held);
        assert!(!flesh.touches(&cut));
    }

    #[test]
    fn a_wound_has_walls_and_the_skin_stops_at_its_edge() {
        let flesh = carved(gash(0.01, 0.2));
        let walls: usize = flesh.walls.values().map(|w| w.triangles.len()).sum();
        assert!(walls > 400, "{walls} triangles of wall");
        // facing each other across the cut
        let faces = |up: bool| flesh.walls.values().flat_map(|w| &w.vertices).filter(|v| (v.normal.y > 0.7) == up && v.normal.y.abs() > 0.7).count();
        assert!(faces(true) > 100 && faces(false) > 100);
        let skin_in_it = flesh.triangles.iter().filter(|t| {
            let middle = t.iter().map(|&i| flesh.vertices[i as usize].rest).sum::<Vec3>() / 3.0;
            flesh.carves[0].clears(middle, Tissue::Skin, 0.0) > 0.0018 && middle.x > 0.01 && middle.x < 0.17 && flesh.owner(middle, None) == Some(4)
        });
        assert_eq!(skin_in_it.count(), 0);
    }

    #[test]
    fn cut_and_burst_walls_have_no_open_edges_below_the_skin() {
        let at = Vec3::new(0.015, 1.655, 0.0);
        let lumps = (0..8).map(|i| (at + around(i, 8) * 0.043, if i % 3 != 0 { Fate::Leaves } else { Fate::Stays })).collect();
        let burst = Carve::new(&whole_flesh(), &[3], None, Shape::Burst { at, reach: 0.075, lumps, skull: None }, 42);
        let face = Face { torn: 0.5, ..Face::ripped(Vec3::new(0.148, -0.989, 0.007), -0.65, 42) };
        let cut = thigh(Shape::Rip { face, bones: Vec::new() }, 42);
        for carve in [cut, burst] {
            let segment = carve.segment;
            let mut flesh = whole_flesh();
            let cells = &flesh::man().cells;
            let mut held = Held::whole(cells, segment);
            held.damage(cells, segment, (carve.low, carve.high), |_| true,
                |p, c| carve.clears(p, c.tissue, c.depth) > 0.0,
                |(a, one), (b, other)| carve.parts((a, one.tissue), (b, other.tissue)));
            for (i, lump) in held.lumps(cells, segment, segment as u16).into_iter().enumerate() {
                if lump.len() < SHRED {
                    for c in lump { held.gone[c as usize] = true; }
                } else if i > 0 {
                    let piece = flesh.pieces.len() as u16;
                    flesh.pieces.push(flesh::Piece { object: flesh.pieces[segment].object, origin: Vec3::ZERO, segment });
                    for c in lump { held.owner[c as usize] = piece; }
                }
            }
            flesh.held[segment] = Some(held);
            flesh.record_carve(carve.clone());
            flesh.show(&carve);
            flesh.rebuild_walls(usize::MAX);
            let mut edges = HashMap::default();
            for wall in flesh.walls.values() {
                for tri in &wall.triangles {
                    let points = tri.map(|i| wall.vertices[i as usize].rest);
                    let ids = points.map(|p| (p * 20_000.0).round().as_ivec3().to_array());
                    for i in 0..3 {
                        let j = (i + 1) % 3;
                        let key = [ids[i].min(ids[j]), ids[i].max(ids[j])];
                        let edge = edges.entry(key).or_insert((0, points[i].midpoint(points[j]), points[i].distance(points[j])));
                        edge.0 += 1;
                    }
                }
            }
            assert!(edges.len() > 600);
            let unpaired: Vec<_> = edges.values().filter(|&&(count, p, len)| {
                count == 1 && len > 0.0005 && flesh::man().quick.depth(p) > 0.006
            }).collect();
            assert!(unpaired.is_empty(), "segment {segment}: {} internal edges, e.g. {:?}", unpaired.len(), unpaired.first());
        }
    }

    #[test]
    fn a_gash_across_a_thigh_is_one_opening_facing_the_way_it_was_cut() {
        crate::context::tests::with_test_context(|ctx| {
            let h = crate::human::spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
            assert!(wound_mouths(ctx, h).is_empty());
            let across = Vec3::new(1.0, 0.1, 0.0).normalize() * 0.12;
            let at = |k: usize| Vec3::new(0.12, 0.72, 0.3).lerp(Vec3::new(0.12, 0.7, 0.055), k as f32 / 5.0);
            for k in 0..5 {
                ctx.slash([at(k) - across, at(k) + across], [at(k + 1) - across, at(k + 1) + across], 12.0);
            }
            let mouths = wound_mouths(ctx, h);
            assert_eq!(mouths.len(), 1, "{mouths:?}");
            let (middle, out, wide, part) = mouths[0];
            assert!(middle.distance(Vec3::new(0.09, 0.7, 0.07)) < 0.04, "{middle}");
            assert!(out.z > 0.7, "{out}");
            assert!((0.06..0.16).contains(&wide), "{wide}");
            assert!(ctx.humans[h].parts.contains(&part));
        });
    }

    #[test]
    fn a_bullet_leaves_a_hole_through() {
        let path = vec![(Vec3::new(0.09, 0.7, 0.12), 0.004), (Vec3::new(0.09, 0.7, -0.12), 0.006)];
        let flesh = carved(thigh(Shape::Tunnel { path }, 3));
        let inside: Vec<Vec3> = flesh.walls.values().flat_map(|w| w.triangles.iter().flatten().map(|&i| w.vertices[i as usize].rest)).collect();
        assert!(inside.len() > 600, "{} corners of wall", inside.len());
        assert!(inside.iter().all(|p| Vec2::new(p.x - 0.09, p.y - 0.7).length() < 0.018));
        let (front, back) = inside.iter().fold((f32::MIN, f32::MAX), |(f, b), p| (f.max(p.z), b.min(p.z)));
        assert!(front - back > 0.1, "it only goes from {front} to {back}");
    }

    #[test]
    fn a_bullet_hole_is_walled_round_and_not_across() {
        let path = vec![(Vec3::new(0.09, 0.7, 0.12), 0.004), (Vec3::new(0.09, 0.7, -0.12), 0.006)];
        let carve = thigh(Shape::Tunnel { path }, 3);
        let flesh = carved(carve.clone());
        let skin = Bounded::new(&flesh::man().insides.anatomy);
        let sides = flesh.walls.values().flat_map(|w| {
            w.triangles.iter().flat_map(|t| (0..3).map(|k| (w.vertices[t[k] as usize].rest, w.vertices[t[(k + 1) % 3] as usize].rest)))
        });
        // the sides along the top of the walls, which lies on the skin: flat, one cut across the hole's curve from a
        // point of the skin's edge to the next, and its middle fell up to 0.4 mm inside the hole, past the skin's edge.
        // On the skin is to a fiftieth of a millimetre: the row under the top is two thirds of a millimetre down or more.
        let rim: Vec<f32> = sides.filter(|&(a, b)| skin.depth(a).abs() < 2e-5 && skin.depth(b).abs() < 2e-5).map(|(a, b)| carve.skin_gap(a.midpoint(b))).collect();
        let inside = rim.iter().copied().fold(f32::MIN, f32::max);
        // more than fifteen round each of the way in and the way out
        assert!(rim.len() > 30, "{} sides along the top of the walls", rim.len());
        // a twentieth of a millimetre is under a pixel at the 16 px/mm a bullet hole is pictured at
        assert!(inside < 0.00005, "a side along the top of the walls is {} mm inside the hole", inside * 1000.0);
    }

    #[test]
    fn a_bullet_hole_whose_cells_are_taken_is_walled_on_the_cut() {
        let path = vec![(Vec3::new(0.09, 0.7, 0.12), 0.004), (Vec3::new(0.09, 0.7, -0.12), 0.006)];
        let carve = thigh(Shape::Tunnel { path }, 3);
        let mut flesh = whole_flesh();
        let template = flesh.template.clone();
        let held = flesh.held[4].get_or_insert_with(|| Held::whole(&template.cells, 4));
        let takes = |p: Vec3, cell: &Cell| carve.clears(p, cell.tissue, cell.depth) > 0.0;
        held.damage(&template.cells, 4, (carve.low, carve.high), |_| true, takes, |(a, one), (b, other)| carve.parts((a, one.tissue), (b, other.tissue)));
        flesh.record_carve(carve.clone());
        flesh.show(&carve);
        flesh.rebuild_walls(usize::MAX);
        let skin = &template.quick;
        // below the skin, where the top of a wall is brought to its edge
        let off: Vec<f32> = flesh.walls.values().flat_map(|w| &w.vertices).map(|v| (v.rest, skin.depth(v.rest))).filter(|&(_, depth)| depth > 0.004).map(|(p, depth)| carve.clears(p, skin.tissue_at(p, depth), depth)).collect();
        let out = off.iter().copied().fold(f32::MAX, f32::min);
        assert!(off.len() > 600, "{} corners of wall", off.len());
        // a taken cell's 6 mm box round its middle stood out of the hole's side up to 3 mm wherever the middle was inside it
        assert!(out > -0.001, "a wall stands {} mm out from the side of the hole", -out * 1000.0);
    }

    #[test]
    fn no_two_craters_match() {
        let crater = |seed| thigh(Shape::Crater { at: Vec3::new(0.09, 0.7, 0.08), out: Vec3::Z, radius: 0.03, deep: 0.03 }, seed);
        let (a, b) = (crater(1), crater(2));
        let differ = (0..200).filter(|&i| {
            let p = Vec3::new(0.06 + 0.0003 * i as f32, 0.69, 0.06);
            (a.clears(p, Tissue::Muscle, 0.02) - b.clears(p, Tissue::Muscle, 0.02)).abs() > 0.001
        });
        assert!(differ.count() > 120);
    }

    /// The lumps the thigh's in after `carve`, by how many cells, biggest first.
    fn lumps(carve: &Carve) -> Vec<usize> {
        let cells = &flesh::man().cells;
        let mut held = Held::whole(cells, 4);
        let takes = |p: Vec3, cell: &Cell| carve.clears(p, cell.tissue, cell.depth) > 0.0;
        held.damage(cells, 4, (carve.low, carve.high), |_| true, takes, |(a, one), (b, other)| carve.parts((a, one.tissue), (b, other.tissue)));
        held.lumps(cells, 4, 4).iter().map(|l| l.len()).filter(|&l| l >= SHRED).collect()
    }

    #[test]
    fn a_limb_pulled_off_leaves_with_its_bone() {
        let face = Face { bone: 0.1, ..Face::ripped(Vec3::Y, 0.7, 5) };
        let bones = flesh::man().bones_of(4);
        let torn = lumps(&thigh(Shape::Rip { face, bones }, 5));
        assert_eq!(torn.iter().filter(|&&l| l > 300).count(), 2, "{torn:?}");
    }

    #[cfg(windows)]
    #[test]
    fn a_cannonball_goes_in_one_side_of_a_belly_and_out_of_the_other() {
        crate::context::tests::with_test_context(|ctx| {
            for seed in 1..=3 {
                ctx.clear();
                ctx.seed = seed;
                let h = crate::human::spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
                let ball = glengine_physics::Body::new_dynamic(Solid::sphere(0.06), 7640.0).with_position(Vec3::new(0.0, 1.12, 1.5)).with_velocity(Vec3::NEG_Z * 130.0);
                let ball = ctx.spawn(ball, glengine_render::Material::STEEL);
                for _ in 0..40 {
                    ctx.step_physics(1.0 / 60.0);
                    while ctx.work_on_explosions() {}
                }
                let quick = &flesh::man().quick;
                let skin = |way: f32| (0..60).map(|k| Vec3::new(0.0, 1.12, way * k as f32 * 0.005)).rfind(|&p| quick.depth(p) > 0.002).unwrap();
                let flesh = &ctx.humans[h].flesh;
                for at in [skin(1.0), skin(-1.0)] {
                    assert!(flesh.spoiled(at), "seed {seed}: nothing went through the skin at {at}");
                }
                let speed = ctx.world.body(ctx.objects.get(ball).unwrap().body.unwrap()).unwrap().linear_velocity.length();
                assert!(speed > 80.0, "seed {seed}: {speed} m/s left");
            }
        });
    }

    #[cfg(windows)]
    #[test]
    fn a_lump_torn_off_the_next_segment_leaves_walls_on_both() {
        crate::context::tests::with_test_context(|ctx| {
            let h = crate::human::spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
            // half the belly, which no joint holds to the chest or the pelvis
            let cells = &flesh::man().cells;
            let belly = ctx.humans[h].flesh.piece_holding(Vec3::new(0.0, 1.12, 0.0)).unwrap();
            let lumps = (0..cells.of[belly].len() as u32).partition::<Vec<u32>, _>(|&c| cells.middle(belly, c as usize).x < 0.0);
            divide(ctx, h, belly, vec![lumps.0, lumps.1], false);
            assert!(!loose_seams(ctx, h).is_empty());
            part_seams(ctx, h);
            part_seams(ctx, h);
            assert!(loose_seams(ctx, h).is_empty());
            let flesh = &mut ctx.humans[h].flesh;
            flesh.rebuild_walls(usize::MAX);
            let walled = |s: usize| flesh.walls.values().flat_map(|w| &w.vertices).any(|v| v.piece != NONE && flesh.pieces[v.piece as usize].segment == s);
            for (a, b, _) in crate::human::joint_specs().into_iter().filter(|j| j.0 == belly || j.1 == belly) {
                assert!(walled(a) && walled(b), "no wall between {a} and {b}");
            }
        });
    }

    #[test]
    fn a_burst_comes_to_pieces() {
        let at = Vec3::new(0.09, 0.7, 0.0);
        let lumps_at = (0..9).map(|k| (at + around(k, 9) * 0.05, if k % 4 != 0 { Fate::Leaves } else { Fate::Stays })).collect();
        let burst = lumps(&thigh(Shape::Burst { at, reach: 0.08, lumps: lumps_at, skull: None }, 5));
        assert!(burst.len() >= 4, "{burst:?}");
    }

    #[test]
    fn rip_clears_tendons_vessels_and_nerves_without_spanning_spikes() {
        let face = Face::ripped(Vec3::Y, 0.7, 17);
        let rip = thigh(Shape::Rip { face, bones: Vec::new() }, 17);
        for tissue in [Tissue::Tendon, Tissue::Nerve, Tissue::Artery, Tissue::Vein] {
            for ix in -2..=2 {
                for iz in -2..=2 {
                    let x = 0.09 + ix as f32 * 0.012;
                    let z = iz as f32 * 0.012;
                    let mid = 0.7 + 0.5 * face.skin(Vec3::new(x, 0.7, z));
                    assert!(rip.clears(Vec3::new(x, mid, z), tissue, 0.02) > 0.0, "{tissue:?} un-cleared at tear center ({x}, {mid}, {z})");
                    let uncleared_span = (-40..=40)
                        .filter(|&iy| {
                            let y = mid + iy as f32 * 0.001;
                            rip.clears(Vec3::new(x, y, z), tissue, 0.02) <= 0.0
                        })
                        .count();
                    assert!(uncleared_span < 70, "{tissue:?} never cleared across gap at ({x}, {z})");
                    // At least one side must be cleared well past 6 mm from the tear center.
                    let behind = rip.clears(Vec3::new(x, mid - 0.008, z), tissue, 0.02) > 0.0;
                    let ahead = rip.clears(Vec3::new(x, mid + 0.008, z), tissue, 0.02) > 0.0;
                    assert!(behind || ahead, "{tissue:?} leaves spanning spike at ({x}, {z})");
                }
            }
        }
    }

    #[test]
    fn transverse_gashes_gape_wider_than_longitudinal_slits() {
        let transverse = gash(-0.05, 0.15);
        let longitudinal_quad = [Vec3::new(0.09, 0.55, -0.05), Vec3::new(0.09, 0.85, -0.05), Vec3::new(0.09, 0.85, 0.15), Vec3::new(0.09, 0.55, 0.15)];
        let longitudinal = thigh(Shape::Gash { quad: longitudinal_quad, n: Vec3::X }, 7);
        let at = Vec3::new(0.09, 0.7, 0.05);
        let measure = |carve: &Carve, dir: Vec3, tissue: Tissue| {
            (0..100).map(|i| i as f32 * 0.0002).take_while(|&d| carve.clears(at + dir * d, tissue, 0.02) > 0.0).last().unwrap_or(0.0)
        };
        for tissue in [Tissue::Skin, Tissue::Muscle] {
            let wide = measure(&transverse, Vec3::Y, tissue);
            let slit = measure(&longitudinal, Vec3::X, tissue);
            assert!(wide > slit * 1.55 && wide < slit * 2.3, "{tissue:?}: transverse {wide}, longitudinal {slit}");
        }
        assert!(measure(&transverse, Vec3::Y, Tissue::Bone) < 0.0016);
    }

    #[test]
    fn vanished_shreds_seal_walls_and_trim_hollow_skin() {
        let mut flesh = whole_flesh();
        let cells = &flesh::man().cells;
        let segment = 3;
        let mut held = Held::whole(cells, segment);
        let center = Vec3::new(0.055, 1.65, 0.0);
        let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
        for (c, _) in cells.of[segment].iter().enumerate() {
            let p = cells.middle(segment, c);
            if p.distance(center) < 0.025 {
                held.gone[c] = true;
                low = low.min(p - CELL);
                high = high.max(p + CELL);
            }
        }
        flesh.held[segment] = Some(held);
        let size = FINE * BLOCK as f32;
        let (b_low, b_high) = ((low / size).floor().as_ivec3(), (high / size).floor().as_ivec3());
        for z in b_low.z..=b_high.z {
            for y in b_low.y..=b_high.y {
                for x in b_low.x..=b_high.x {
                    flesh.wall_blocks.insert(IVec3::new(x, y, z), true);
                }
            }
        }
        flesh.rebuild_walls(usize::MAX);
        assert!(flesh.walls_changed);
        assert!(!flesh.walls.is_empty(), "vanished shred boundary should generate sealing walls");
        assert!(flesh.mesh(&[]).vertices.iter().all(|v| v.surface != glengine_render::Surface::Flesh as u32));
        assert!(!flesh.walls_mesh(&[]).vertices.is_empty());

        let before = flesh.triangles.len();
        flesh.follow(segment as u32, false, Vec::new());
        assert!(flesh.triangles.len() < before, "hollow skin over vanished cells should be trimmed");
    }
}
