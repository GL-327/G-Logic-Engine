//! What a person's rigid segments carry: a smooth skin bent with them, the anatomy of
//! `anatomy::human` inside, and what blades, blows and bullets do to both. What each takes out of them
//! and what comes off for it is worked out in `carve`.

use crate::anatomy::{self, Insides, Role, SEGMENTS};
use crate::build::Build;
use crate::ballistics::{Breakup, ChannelPoint, Round, ShotChannel};
use crate::carve::{self, Carve, Drawn, Shape, Walls};
use crate::cells::{self, Cells, Held};
use crate::cloth::{self, Fabric, Garment};
use crate::context::{Context, Object, ObjectId};
use crate::depths::Depths;
use crate::drape::{self, Drape};
use crate::landmarks::Landmarks;
use crate::film::{self, Bead, Film};
use crate::gore::{Bleed, Gore};
use crate::human::{joint_specs, skeleton, Human};
use crate::injury::Harm;
use crate::likeness::smoothstep;
use crate::meshing::noise;
use crate::opening::Opening;
use glam::{BVec3, IVec3, Mat3, Mat4, Vec2, Vec3};
use glengine_physics::{Arena, Body, BodyHandle, Hull, Rng, World};
use crate::face::{self, Eyes, Looks, EYE};
use crate::hand::{self, Grip, Hands};
use crate::tear::{self, Face};
use glengine_render::{self as render, Anatomy, Bounded, Form, Material, MeshData, Tissue};
use crate::workshop::{soon, Later};
use rayon::prelude::*;
use glengine_physics::{HashMap, HashSet};
use std::collections::VecDeque;
use std::ops::Range;
use std::sync::{Arc, Mutex, OnceLock};

/// Grid the skin is drawn from, then the finer ones for the head, and for hands and feet.
const SKIN_CELL: f32 = 0.009;
/// And the one collision shapes are taken from.
const SOLID_CELL: f32 = 0.012;
const HEAD_CELL: f32 = 0.0055;
const HAND_CELL: f32 = 0.0045;
/// Where the head's finer skin takes over from the body's, and the hands' and the feet's, template frame. The
/// head's seam comes down towards the throat, so it crosses the neck where it's narrowest all the way round: level,
/// it ran over the flat tops of the shoulders.
const HEAD_FROM: f32 = 1.535;
const HEAD_TILT: f32 = 0.65;
const HAND_FROM: f32 = 0.875;
/// Where the genitals' skin is drawn finer when there are genitals, template frame: at the body's 9 mm an outer lip of
/// the vulva or the scrotum is two or three points across.
pub(crate) const GENITALS: (Vec3, Vec3) = (Vec3::new(-0.05, 0.77, -0.03), Vec3::new(0.05, 0.93, 0.125));
const FOOT_FROM: f32 = 0.085;
/// How far the solver's soft contacts let a standing person's feet sink, m.
pub(crate) const HEEL_PAD: f32 = 0.016;
/// The upper side of a foot's collision shape, across from its middle, up, and forward, m.
#[rustfmt::skip]
const FOOT_TOP: [(f32, f32, f32); 38] = [
    (-0.039, 0.038, 0.124), (-0.036, 0.037, -0.045), (-0.035, 0.044, 0.131), (-0.035, 0.037, 0.139), (-0.032, 0.061, -0.042),
    (-0.032, 0.037, -0.056), (-0.025, 0.047, -0.065), (-0.023, 0.035, 0.172), (-0.019, 0.095, -0.056), (-0.018, 0.046, -0.071),
    (-0.014, 0.094, -0.063), (-0.014, 0.035, -0.075), (-0.013, 0.042, 0.181), (-0.01, 0.035, 0.189), (-0.007, 0.031, 0.192),
    (-0.006, 0.093, -0.067), (-0.006, 0.048, 0.174), (-0.004, 0.043, -0.077), (-0.002, 0.038, 0.191), (0.002, 0.048, 0.178),
    (0.007, 0.041, -0.076), (0.009, 0.103, -0.065), (0.011, 0.058, 0.138), (0.012, 0.045, 0.176), (0.012, 0.034, 0.19),
    (0.013, 0.031, -0.075), (0.014, 0.098, -0.063), (0.015, 0.046, -0.074), (0.016, 0.046, 0.168), (0.018, 0.101, -0.057),
    (0.02, 0.038, -0.07), (0.027, 0.037, -0.064), (0.028, 0.045, -0.063), (0.032, 0.036, -0.056), (0.035, 0.047, -0.044),
    (0.038, 0.04, 0.129), (0.039, 0.042, 0.112), (0.04, 0.035, 0.125),
];
/// What a blade needs (N·s) to get through a thin bone: a rib, the sternum, a collarbone, the
/// shoulder blade, a vertebra's processes, the small bones of the hands and feet, a tooth.
const THIN_BONE: f32 = 15.0;
/// What the grids have beyond the outline, m.
const ROOM: f32 = 0.02;
/// The least room for the skin's grid, stood with arms and legs apart (see `spread`).
const LEAST_SKIN: (Vec3, Vec3) = (Vec3::new(-0.68, -0.03, -0.17), Vec3::new(0.68, 1.78, 0.24));

/// Everything about a person that doesn't depend on who or where but their build, built once for each build in the
/// standing frame of a 1.75 m person (feet at the origin, facing +Z).
pub(crate) struct Template {
    pub(crate) build: Build,
    pub(crate) insides: Insides,
    /// Per segment: the outline `human::skeleton` gives it, to tell which segment a point is in.
    outlines: Vec<(Hull, Vec3)>,
    /// Per segment: its skin, which its collision hull is made from.
    pub(crate) hull_points: Vec<Vec<Vec3>>,
    pub(crate) hulls: Vec<Hull>,
    /// Per segment: the bones of the anatomy in it, what it takes to cut through each, and the
    /// structure it's part of.
    bone_parts: Vec<Vec<(Form, f32, usize)>>,
    skin: Vec<SkinVertex>,
    triangles: Vec<[u32; 3]>,
    skin_bins: SkinBins,
    /// The segment each of `Flesh::roots` is in.
    root_segments: OnceLock<Vec<usize>>,
    /// What `segment_of_structure` gives for each.
    structure_segments: OnceLock<Vec<Option<usize>>>,
    vertex_bins: VertexBins,
    /// The outside of the body stood with its arms and legs apart (see `spread`).
    pub(crate) apart: Anatomy,
    /// The standing body, quick to look points up in.
    pub(crate) quick: Bounded,
    /// About the same, for what has to ask thousands of times a frame.
    pub(crate) depths: Depths,
    /// The body filled in, to know what's still joined to what.
    pub(crate) cells: Cells,
    /// For each joint, everywhere the cells of one side of it touch the other's (see `Cells::touching`).
    pub(crate) touching: Vec<Vec<(u32, u32, u8, bool)>>,
    /// Room round the body for the skin's grid, stood with arms and legs apart (see `spread`).
    pub(crate) bounds: (Vec3, Vec3),
}

impl std::fmt::Debug for Template {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("Template")
    }
}

impl Template {
    /// The template of `build`, made the first time anyone's of that build and kept. It's here and not on `Context`
    /// because tests, the threads that draw wounds and garment patterns have no context to ask. Each build is made in
    /// a slot of its own, so two people of one new build don't make it twice, and someone of a build that's made
    /// isn't kept waiting the second or two another takes.
    pub(crate) fn of(build: &Build) -> Arc<Template> {
        Self::slot(build).get_or_init(|| Arc::new(crate::workshop::apart(|| Template::build(build)))).clone()
    }

    /// Whether that would have to be waited for.
    pub(crate) fn is_made(build: &Build) -> bool {
        Self::slot(build).get().is_some()
    }

    fn slot(build: &Build) -> Arc<OnceLock<Arc<Template>>> {
        type Slot = Arc<OnceLock<Arc<Template>>>;
        static MADE: Mutex<Option<HashMap<Build, Slot>>> = Mutex::new(None);
        MADE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::default).entry(*build).or_default().clone()
    }

    /// The bones in `segment`.
    pub(crate) fn bones_of(&self, segment: usize) -> Vec<Form> {
        self.bone_parts[segment].iter().map(|b| b.0).collect()
    }

    /// How far a point is inside `segment`'s outline; negative outside.
    pub(crate) fn depth_in(&self, segment: usize, p: Vec3) -> f32 {
        depth_in(&self.outlines[segment], p)
    }

    /// How far `p` is from where segment `a` gives way to `b`, positive on `a`'s side.
    pub(crate) fn between(&self, p: Vec3, a: usize, b: usize) -> f32 {
        (depth_in(&self.outlines[a], p) - depth_in(&self.outlines[b], p)) * 0.5
    }

    /// What cloth at a point of the body stood with its arms held out, and its feet apart if `legs_out`, hangs from, and the
    /// way from there back to the standing body.
    pub(crate) fn hang(&self, p: Vec3, legs_out: bool) -> (Vertex, Mat4) {
        let places: Vec<Mat4> = (0..self.outlines.len()).map(|s| if legs_out || !matches!(s, 4..=6 | 10..=12) { spread(s) } else { Mat4::IDENTITY }).collect();
        let depths: Vec<f32> = self.outlines.iter().zip(&places).map(|(outline, place)| depth_in(outline, place.inverse().transform_point3(p))).collect();
        let pinned = pinned_to(&self.insides.pinned, p);
        let segment = pinned.unwrap_or_else(|| (0..depths.len()).max_by(|&a, &b| depths[a].total_cmp(&depths[b])).unwrap());
        let blend = if pinned.is_some() { Blend::default() } else { bend(segment, |s| depths[s]) };
        let place = blend.mixed(segment, &places);
        let on = SkinVertex { rest: p, segment: segment as u32, blend, grip: None };
        (Vertex::new(&on), place.inverse())
    }

    /// The segments across joints that skin, or the side of a wound, at `p` in `segment` bends with, and how much.
    pub(crate) fn bends_with(&self, p: Vec3, segment: usize) -> Blend {
        let depth = |s: usize| depth_in(&self.outlines[s], (spread(s).inverse() * spread(segment)).transform_point3(p));
        bend(segment, depth)
    }

    /// The segment structure `s` is in. Every injury and wound of everybody hurt asks each step.
    pub(crate) fn segment_of_structure(&self, s: usize) -> Option<usize> {
        self.structure_segments.get_or_init(|| (0..self.insides.structures.len()).map(|s| self.find_structure(s)).collect())[s]
    }

    /// Where its first part is, or for skin, muscles and joints, whose segment they belong to.
    fn find_structure(&self, s: usize) -> Option<usize> {
        let name = &self.insides.structures[s].name;
        if let Some(segment) = SEGMENTS.iter().position(|n| name.strip_prefix("skin of the ") == Some(n)) {
            return Some(segment);
        }
        if let Some(part) = self.insides.owners.iter().position(|&o| o == s) {
            let at = center_of(&self.insides.anatomy.parts[part].0);
            return Some(pinned_to(&self.insides.pinned, at).unwrap_or_else(|| segment_of(&self.outlines, at)));
        }
        let (base, rest) = if let Some(r) = name.strip_prefix("left ") {
            (4, r)
        } else if let Some(r) = name.strip_prefix("right ") {
            (10, r)
        } else {
            return match name.as_str() {
                "buttocks" => Some(0),
                "abdominal muscles" | "back muscles" => Some(1),
                "chest muscles" => Some(2),
                "neck muscles" => Some(3),
                _ => None,
            };
        };
        let offset = match rest {
            "quadriceps" | "hamstrings" | "hip" => 0,
            "calf muscles" | "shin muscles" | "knee" => 1,
            "foot muscles" | "ankle" => 2,
            "deltoid" | "biceps" | "triceps" | "shoulder" => 3,
            "forearm flexors" | "forearm extensors" | "elbow" => 4,
            "hand muscles" | "wrist" => 5,
            _ => return None,
        };
        Some(base + offset)
    }

    /// The segment a point of the standing body is in.
    fn segment_at(&self, p: Vec3) -> usize {
        pinned_to(&self.insides.pinned, p).unwrap_or_else(|| segment_of(&self.outlines, p))
    }

    pub(crate) fn skin_of(&self, segment: usize) -> usize {
        self.structure_named(&format!("skin of the {}", SEGMENTS[segment]))
    }

    pub(crate) fn skin_triangles(&self) -> &[[u32; 3]] {
        &self.triangles
    }

    /// The skin as it is on someone whose features `moves` puts elsewhere than on the body it was drawn on, each point
    /// facing the way it does there.
    pub(crate) fn skin(&self, moves: impl Fn(Vec3) -> Vec3 + Sync) -> Vec<Vertex> {
        let mut vertices = Vec::with_capacity(self.skin.len() + 512);
        vertices.par_extend(self.skin.par_iter().with_min_len(512).map(|v| Vertex { off: moves(v.rest), ..Vertex::new(v) }));
        for tri in &self.triangles {
            let [a, b, c] = tri.map(|i| vertices[i as usize].rest + vertices[i as usize].off);
            let normal = (b - a).cross(c - a);
            for &i in tri {
                vertices[i as usize].normal += normal;
            }
        }
        vertices.par_iter_mut().with_min_len(512).for_each(|v| {
            // where one patch of skin overlaps the next they've got to be lit the same, or the seam shows. Only skin of
            // the forearms and hands is at the wrists' seam, and of the shins and feet at the ankles': the hip at the
            // wrists' height is in among the hanging arm's skin there, and lit as if it were that stood out in a patch
            let (arm, leg) = (matches!(v.segment, 8 | 9 | 14 | 15), matches!(v.segment, 5 | 6 | 11 | 12));
            let seam = (v.rest.y + HEAD_TILT * v.rest.z - HEAD_FROM).abs() < 0.02 || (arm && (v.rest.y - HAND_FROM).abs() < 0.02) || (leg && (v.rest.y - FOOT_FROM).abs() < 0.02);
            v.normal = if seam { carve::way_out(&self.quick, v.rest) } else { v.normal.normalize_or(Vec3::Y) };
        });
        vertices
    }

    /// The structure called `name`. Only for names this crate gives, so a missing one is a bug.
    pub(crate) fn structure_named(&self, name: &str) -> usize {
        let all = &self.insides.structures;
        all.iter().position(|s| s.name == name).unwrap_or_else(|| panic!("no structure called {name}"))
    }
}

/// What else something near a joint goes with besides its own piece: up to two others, and how much with each.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Blend(pub(crate) [(u32, f32); 2]);

impl Blend {
    /// The two biggest of `shares` that aren't `own`'s. A piece may have several.
    pub(crate) fn of(own: u32, shares: impl Iterator<Item = (u32, f32)>) -> Blend {
        let mut all: Vec<(u32, f32)> = Vec::with_capacity(6);
        for (piece, w) in shares.filter(|s| s.0 != own && s.1 > 0.0) {
            match all.iter_mut().find(|s| s.0 == piece) {
                Some(s) => s.1 += w,
                None => all.push((piece, w)),
            }
        }
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        Blend([0, 1].map(|k| all.get(k).copied().unwrap_or_default()))
    }

    pub(crate) fn with(self) -> impl Iterator<Item = (u32, f32)> {
        self.0.into_iter().filter(|b| b.1 > 0.0)
    }

    /// Its own piece's share, then the others'.
    pub(crate) fn shares(self, own: u32) -> impl Iterator<Item = (u32, f32)> {
        [(own, 1.0 - self.0[0].1 - self.0[1].1)].into_iter().chain(self.with())
    }

    pub(crate) fn most(self) -> f32 {
        self.0[0].1.max(self.0[1].1)
    }

    pub(crate) fn only(self, still: impl Fn(u32) -> bool) -> Blend {
        Blend(self.0.map(|b| if b.1 > 0.0 && still(b.0) { b } else { (0, 0.0) }))
    }

    /// The bones to hang a vertex of piece `own` from, and how much from the second and third.
    pub(crate) fn bones(self, own: u32) -> ([u32; 3], [f32; 2]) {
        let [a, b] = self.0.map(|b| if b.1 > 0.0 { b } else { (own, 0.0) });
        ([own, a.0, b.0], [a.1, b.1])
    }

    /// The same between just two.
    pub(crate) fn one([own, other]: [u32; 2], weight: f32) -> ([u32; 3], [f32; 2]) {
        ([own, other, own], [weight, 0.0])
    }

    fn mixed(self, own: usize, places: &[Mat4]) -> Mat4 {
        self.shares(own as u32).fold(Mat4::ZERO, |m, (piece, w)| m + places[piece as usize] * w)
    }
}

/// How skin of `segment` bends, given how deep it is in each: evenly with whichever it's as deep in, then less. Where
/// three meet, at an armpit or between the thighs, it goes with all three, or it would swap from one to another
/// halfway and tear.
fn bend(segment: usize, depth: impl Fn(usize) -> f32) -> Blend {
    let here = depth(segment);
    let beside = |s: usize| joint_pairs().iter().filter(move |&&(a, b)| a == s || b == s).map(move |&(a, b)| (if a == s { b } else { a }, blend_reach(b)));
    let mut near: Vec<(usize, f32)> = beside(segment).collect();
    // what's beside those on their other side: a thigh by the other thigh, an arm by the belly
    for (next, reach) in beside(segment) {
        for (far, other) in beside(next) {
            if far != segment && !near.iter().any(|n| n.0 == far) {
                near.push((far, reach.min(other)));
            }
        }
    }
    let shares: Vec<(u32, f32)> = near
        .into_iter()
        .map(|(other, reach)| (other as u32, (1.0 - (here - depth(other)) / reach).clamp(0.0, 1.0).powi(2)))
        .collect();
    let Blend(two) = Blend::of(segment as u32, shares.into_iter());
    let all = 1.0 + two[0].1 + two[1].1;
    Blend(two.map(|(s, w)| (s, w / all)))
}

/// The one segment across a joint that a point of the collision shapes' surface was folded back with, and how much.
fn folds(segment: usize, depth: impl Fn(usize) -> f32) -> Option<(usize, f32)> {
    const REACH: [f32; 6] = [0.07, 0.045, 0.035, 0.06, 0.04, 0.03];
    let here = depth(segment);
    joint_pairs()
        .iter()
        .filter(|&&(a, b)| a == segment || b == segment)
        .map(|&(a, b)| {
            let reach = if b < 4 { blend_reach(b) } else { REACH[(b - 4) % 6] };
            let other = if a == segment { b } else { a };
            let t = (1.0 - (here - depth(other)) / reach).clamp(0.0, 1.0);
            (other, 0.5 * t * t)
        })
        .max_by(|x, y| x.1.total_cmp(&y.1))
        .filter(|&(_, w)| w > 0.0)
}

/// Which segments each joint is between.
fn joint_pairs() -> &'static [(usize, usize)] {
    static PAIRS: OnceLock<Vec<(usize, usize)>> = OnceLock::new();
    PAIRS.get_or_init(|| joint_specs().into_iter().map(|(a, b, _)| (a, b)).collect())
}

#[derive(Clone, Copy)]
struct SkinVertex {
    rest: Vec3,
    segment: u32,
    /// Near a joint: the segments across it and how much the skin goes with them.
    blend: Blend,
    /// The finger it's on.
    grip: Option<Grip>,
}

/// The template of the one build tests use, the man.
#[cfg(test)]
pub(crate) fn man() -> Arc<Template> {
    Template::of(&Build::MAN)
}

pub(crate) fn is_bone(tissue: Tissue) -> bool {
    matches!(tissue, Tissue::Bone | Tissue::SpongyBone | Tissue::Tooth)
}

pub(crate) fn center_of(form: &Form) -> Vec3 {
    match *form {
        Form::Cone { a, b, .. } => (a + b) * 0.5,
        Form::Ellipsoid { center, .. } => center,
    }
}

/// The smallest radius of a form, to tell a rib from a vertebra.
fn thickness(form: &Form) -> f32 {
    match *form {
        Form::Cone { ra, rb, .. } => ra.min(rb),
        Form::Ellipsoid { radii, .. } => radii.min_element(),
    }
}

/// How far a standing-frame point is inside a segment's outline; negative outside.
fn depth_in((hull, at): &(Hull, Vec3), p: Vec3) -> f32 {
    -hull.faces.iter().map(|f| f.normal.dot(p - *at) - f.offset).fold(f32::MIN, f32::max)
}

/// The segment a pinned form of the outline puts a standing-frame point in, if one has it (see `Insides::pinned`).
fn pinned_to(pinned: &[(Form, usize)], p: Vec3) -> Option<usize> {
    pinned.iter().find(|(form, _)| form.distance(p) < 0.0015).map(|&(_, segment)| segment)
}

/// The segment a standing-frame point is deepest inside.
fn segment_of(outlines: &[(Hull, Vec3)], p: Vec3) -> usize {
    (0..outlines.len()).max_by(|&a, &b| depth_in(&outlines[a], p).total_cmp(&depth_in(&outlines[b], p))).unwrap()
}

/// Where each segment goes with the arms held out and the feet apart. The skin is drawn round the body
/// stood like this and folded back down: hanging, the arms touch the sides and the thighs each other,
/// and skin drawn round that would have webs between them and none on the faces that meet.
pub(crate) fn spread(segment: usize) -> Mat4 {
    let (side, limb) = match segment.checked_sub(4) {
        Some(i) => (if i < 6 { 1.0 } else { -1.0 }, i % 6),
        None => return Mat4::IDENTITY,
    };
    let (joint, out) = if limb < 3 { (Vec3::new(side * 0.09, 0.93, 0.0), 0.2) } else { (Vec3::new(side * 0.18, 1.43, 0.0), 0.65) };
    Mat4::from_translation(joint) * Mat4::from_rotation_z(side * out) * Mat4::from_translation(-joint)
}

/// Skin round a shoulder that's held out bulges once it's let down. It's drawn in to the body it's round, which
/// is what wounds in it are cut from.
pub(crate) fn onto(anatomy: &Bounded, mut p: Vec3) -> Vec3 {
    for _ in 0..4 {
        p += carve::way_out(anatomy, p) * anatomy.depth(p).min(0.0);
    }
    p
}

/// How long the edges of the skin's triangles may be at a point of the head: finest round what moves a face and tells
/// it from others, the eyes, nostrils and lips.
fn face_detail(p: Vec3) -> f32 {
    let near = |x: f32, y: f32, wide: f32, high: f32| ((p.x.abs() - x) / wide).powi(2) + ((p.y - y) / high).powi(2) < 1.0;
    if p.z < 0.025 || !(1.52..1.69).contains(&p.y) {
        f32::MAX
    } else if p.z > 0.06 && (near(0.0, 1.569, 0.031, 0.015) || near(0.0, 1.604, 0.021, 0.013) || near(EYE.x, EYE.y, 0.019, 0.013)) {
        0.0022
    } else {
        0.0042
    }
}

/// Splits the skin of the face until it's as fine as `face_detail` wants, with the new points on the surface.
fn refine_face(anatomy: &Bounded, points: &mut Vec<Vec3>, triangles: &mut Vec<[u32; 3]>) {
    for _ in 0..3 {
        let mut halves: HashMap<(u32, u32), u32> = HashMap::default();
        for tri in triangles.iter() {
            let corners = tri.map(|i| points[i as usize]);
            let allowed = face_detail((corners[0] + corners[1] + corners[2]) / 3.0);
            for k in 0..3 {
                let (a, b) = (corners[k], corners[(k + 1) % 3]);
                if a.distance(b) > allowed {
                    let (i, j) = (tri[k], tri[(k + 1) % 3]);
                    halves.entry((i.min(j), i.max(j))).or_insert_with(|| {
                        let mut half = (a + b) * 0.5;
                        for _ in 0..2 {
                            half += carve::way_out(anatomy, half) * anatomy.depth(half);
                        }
                        points.push(half);
                        points.len() as u32 - 1
                    });
                }
            }
        }
        if halves.is_empty() {
            break;
        }
        split_skin_edges(triangles, &halves, points.len());
    }
}

/// How far either side of a joint the skin bends with both segments, by the segment below it.
fn blend_reach(segment: usize) -> f32 {
    match segment {
        1 | 2 => 0.07,
        3 => 0.05,
        _ => [0.09, 0.045, 0.035, 0.1, 0.04, 0.03][(segment - 4) % 6],
    }
}

impl Template {
    fn build(build: &Build) -> Template {
        let insides = anatomy::human(build);
        let anatomy = &insides.anatomy;
        let segs = skeleton();
        let outlines: Vec<(Hull, Vec3)> = segs
            .iter()
            .map(|seg| {
                let (hull, center) = Hull::from_points(&seg.outline()).expect("segment outline is a solid").centered();
                (hull, seg.origin + center)
            })
            .collect();

        // whatever's out at the side is arm, and whatever's under the hips is leg
        let posed = |form: &Form| {
            let c = center_of(form);
            let side = if c.x > 0.0 { 4 } else { 10 };
            let place = if c.x.abs() > 0.18 && c.y < 1.38 { spread(side + 3) } else if c.y < 0.72 { spread(side) } else { return *form };
            let (_, turn, _) = place.to_scale_rotation_translation();
            match *form {
                Form::Cone { a, b, ra, rb } => Form::Cone { a: place.transform_point3(a), b: place.transform_point3(b), ra, rb },
                Form::Ellipsoid { center, radii, rotation } => Form::Ellipsoid { center: place.transform_point3(center), radii, rotation: turn * rotation },
            }
        };
        let apart = Anatomy { outline: anatomy.outline.iter().map(|(form, blend)| (posed(form), *blend)).collect(), fat: Vec::new(), parts: Vec::new() };
        let bounds = room(&apart.outline, LEAST_SKIN);
        // the body, then the head and each hand again, finer
        let around = |segment: usize, low: Vec3, high: Vec3| {
            let corners = (0..8).map(|k| spread(segment).transform_point3(Vec3::select(BVec3::new(k & 1 > 0, k & 2 > 0, k & 4 > 0), high, low)));
            corners.fold((Vec3::MAX, Vec3::MIN), |(lo, hi), c| (lo.min(c), hi.max(c)))
        };
        let mut patches = vec![
            (bounds, SKIN_CELL),
            (around(3, Vec3::new(-0.12, HEAD_FROM - 0.07, -0.14), Vec3::new(0.12, 1.78, 0.15)), HEAD_CELL),
            (around(9, Vec3::new(0.14, 0.64, -0.08), Vec3::new(0.26, HAND_FROM + 0.02, 0.1)), HAND_CELL),
            (around(15, Vec3::new(-0.26, 0.64, -0.08), Vec3::new(-0.14, HAND_FROM + 0.02, 0.1)), HAND_CELL),
            (around(6, Vec3::new(0.03, -0.02, -0.09), Vec3::new(0.15, FOOT_FROM + 0.02, 0.21)), HAND_CELL),
            (around(12, Vec3::new(-0.15, -0.02, -0.09), Vec3::new(-0.03, FOOT_FROM + 0.02, 0.21)), HAND_CELL),
        ];
        if build.genitals {
            patches.push((GENITALS, HAND_CELL));
        }
        let solid = Anatomy { outline: anatomy::mannequin().outline.iter().map(|(form, blend)| (posed(form), *blend)).collect(), fat: Vec::new(), parts: Vec::new() };
        let (solid, quick_apart, quick) = (Bounded::new(&solid), Bounded::new(&apart), Bounded::gridded(anatomy));
        let (mut points, mut triangles, mut patch_of) = (Vec::new(), Vec::new(), Vec::new());
        for (patch, (bounds, cell)) in patches.into_iter().enumerate() {
            let (mut more, mut joined) = surface_nets(|p| quick_apart.depth(p), bounds, cell);
            if patch == 1 {
                refine_face(&quick_apart, &mut more, &mut joined);
            }
            let base = points.len() as u32;
            triangles.extend(joined.into_iter().map(|t| t.map(|i| i + base)));
            patch_of.extend(std::iter::repeat_n(patch, more.len()));
            points.extend(more);
        }
        let places: Vec<Mat4> = (0..segs.len()).map(spread).collect();
        let back: Vec<Mat4> = places.iter().map(|p| p.inverse()).collect();
        let hang = |p: &Vec3| {
            let depths: Vec<f32> = outlines.iter().zip(&back).map(|(outline, back)| depth_in(outline, back.transform_point3(*p))).collect();
            let pinned = pinned_to(&insides.pinned, *p);
            let segment = pinned.unwrap_or_else(|| (0..depths.len()).max_by(|&a, &b| depths[a].total_cmp(&depths[b])).unwrap());
            let blend = if pinned.is_some() { Blend::default() } else { bend(segment, |s| depths[s]) };
            let place = blend.mixed(segment, &places);
            let rest = onto(&quick, place.inverse().transform_point3(*p));
            let grip = if matches!(segment, 9 | 15) { hand::hangs_from(rest) } else { None };
            SkinVertex { rest, segment: segment as u32, blend, grip }
        };
        let mut skin: Vec<SkinVertex> = points.par_iter().map(hang).collect();
        // what they collide with is folded back the way it was when their balance was tuned on it
        // the mannequin is everyone's, so it's sampled on the man's own grid whatever the build's skin needs: on
        // another, some of the hulls it gives a hand or a shin don't come out solid
        let solid: Vec<(usize, Vec3)> = surface_nets(|p| solid.depth(p), LEAST_SKIN, SOLID_CELL)
            .0
            .par_iter()
            .map(|p| {
                let depths: Vec<f32> = outlines.iter().zip(&back).map(|(outline, back)| depth_in(outline, back.transform_point3(*p))).collect();
                let segment = (0..depths.len()).max_by(|&a, &b| depths[a].total_cmp(&depths[b])).unwrap();
                let place = folds(segment, |s| depths[s]).map_or(places[segment], |(other, w)| places[segment] * (1.0 - w) + places[other] * w);
                (segment, place.inverse().transform_point3(*p))
            })
            .collect();

        // each patch keeps its own part of the body, with a cell's overlap so there's no gap where they meet,
        // and the eyes look out through the skin
        let mut kept: Vec<[u32; 3]> = Vec::new();
        for tri in triangles {
            let [a, b, c] = tri.map(|i| skin[i as usize]);
            let (middle, patch) = ((a.rest + b.rest + c.rest) / 3.0, patch_of[tri[0] as usize]);
            let (hand, foot) = (matches!(a.segment, 8 | 9 | 14 | 15), matches!(a.segment, 5 | 6 | 11 | 12));
            let up_neck = middle.y + HEAD_TILT * middle.z - HEAD_FROM;
            // the genitals' skin, which a finer patch draws, inside its box as the skin was drawn, with the thighs apart:
            // the seam is on the belly and the insides of the thighs, where both patches lie on the same smooth skin,
            // and every piece of the box's surface is the finer patch's, whichever segment it goes on
            let drawn = tri.map(|i| points[i as usize]);
            let drawn = (drawn[0] + drawn[1] + drawn[2]) / 3.0;
            let genitals = |inset: f32| build.genitals && drawn.cmpgt(GENITALS.0 + inset).all() && drawn.cmplt(GENITALS.1 - inset).all();
            let own = match patch {
                0 => up_neck < 0.008 && !(hand && middle.y < HAND_FROM - 0.008) && !(foot && middle.y < FOOT_FROM - 0.008) && !genitals(0.008),
                1 => up_neck > 0.0,
                2 | 3 => hand && middle.y < HAND_FROM,
                4 | 5 => foot && middle.y < FOOT_FROM,
                _ => genitals(0.0),
            };
            if !own {
                continue;
            }
            let corners = tri.map(|i| (i, face::outside_eyes(skin[i as usize].rest)));
            if corners.iter().all(|c| c.1 >= 0.0) {
                kept.push(tri);
                continue;
            }
            let mut polygon = Vec::new();
            for (k, &(i, d)) in corners.iter().enumerate() {
                let (j, e) = corners[(k + 1) % 3];
                if d >= 0.0 {
                    polygon.push(i);
                }
                if (d >= 0.0) != (e >= 0.0) {
                    let rest = skin[i as usize].rest.lerp(skin[j as usize].rest, d / (d - e));
                    skin.push(SkinVertex { rest, ..skin[i as usize] });
                    polygon.push(skin.len() as u32 - 1);
                }
            }
            kept.extend((1..polygon.len().saturating_sub(1)).map(|k| [polygon[0], polygon[k], polygon[k + 1]]));
        }
        let mut place = vec![u32::MAX; skin.len()];
        let mut used = Vec::new();
        for i in kept.iter_mut().flatten() {
            if place[*i as usize] == u32::MAX {
                place[*i as usize] = used.len() as u32;
                used.push(skin[*i as usize]);
            }
            *i = place[*i as usize];
        }
        let (skin, triangles) = (used, kept);

        // collision hulls from the mannequin's outermost points every way round (thousands of skin
        // points make a badly conditioned hull for no gain), a touch inside the skin so limbs that
        // aren't jointed don't start out pressed into each other
        let directions: Vec<Vec3> = (0..160)
            .map(|k| {
                // a Fibonacci spiral spreads them evenly over the sphere
                let y = 1.0 - (k as f32 + 0.5) / 80.0;
                let around = k as f32 * 2.399_963;
                let r = (1.0 - y * y).sqrt();
                Vec3::new(r * around.cos(), y, r * around.sin())
            })
            .collect();
        let hull_points: Vec<Vec<Vec3>> = (0..segs.len())
            .map(|s| {
                let own: Vec<Vec3> = solid.iter().filter(|v| v.0 == s).map(|v| v.1).collect();
                let middle = own.iter().sum::<Vec3>() / own.len().max(1) as f32;
                let mut extreme: Vec<Vec3> = directions.iter().filter_map(|d| own.iter().copied().max_by(|a, b| a.dot(*d).total_cmp(&b.dot(*d)))).collect();
                extreme.sort_by(|a, b| a.to_array().partial_cmp(&b.to_array()).unwrap());
                extreme.dedup();
                if s == 6 || s == 12 {
                    // a foot stands on a flat sole, not the rounded edge the mannequin's skin has, and on
                    // a heel pad that squashes under their weight. Four corners, no more: a contact keeps
                    // four points, and with more to choose from it swaps them every step and the whole
                    // body bobs on it. The rest of it is about as it is, without toes to catch on things
                    let x = if s == 6 { 0.09 } else { -0.09 };
                    let sole = [(-0.024, -0.055), (0.024, -0.055), (-0.03, 0.17), (0.03, 0.17)].map(|(across, z)| Vec3::new(x + across, -HEEL_PAD, z));
                    FOOT_TOP.into_iter().map(|(across, y, z)| Vec3::new(x + across * x.signum(), y, z)).chain(sole).collect()
                } else {
                    extreme.iter().map(|&p| middle + (p - middle) * 0.975).collect()
                }
            })
            .collect();

        // only a segment's long bone, or its spine, skull or pelvis, holds it together
        let mut bone_parts = vec![Vec::new(); segs.len()];
        for ((form, tissue), &owner) in anatomy.parts.iter().zip(&insides.owners).filter(|((_, t), _)| is_bone(*t)) {
            let segment = segment_of(&outlines, center_of(form));
            let thin = *tissue == Tissue::Tooth || (*tissue == Tissue::SpongyBone && thickness(form) < 0.008);
            bone_parts[segment].push((*form, if thin { THIN_BONE } else { segs[segment].toughness }, owner));
        }
        let cells = Cells::build(&quick, room(&anatomy.outline, cells::LEAST), segs.len(), |p| pinned_to(&insides.pinned, p).unwrap_or_else(|| segment_of(&outlines, p)));
        let touching = joint_pairs().iter().map(|&(a, b)| cells.touching(a, b)).collect();
        let skin_bins = SkinBins::new(&triangles, |i| skin[i as usize].rest);
        let mut vertex_bins = VertexBins::default();
        vertex_bins.extend(skin.iter().map(|v| v.rest));
        let hulls = hull_points.iter().map(|points| Hull::from_points(points).expect("segment skin is a solid")).collect();
        Template { build: *build, insides, outlines, hull_points, hulls, bone_parts, skin, triangles, skin_bins, root_segments: OnceLock::new(), structure_segments: OnceLock::new(), vertex_bins, apart, depths: Depths::of(&quick, bounds), quick, cells, touching, bounds }
    }
}

/// The box a body's grids are laid over: round the forms of its outline with `ROOM` to spare, and never smaller than
/// `least`, which is what the man's grids were laid over before there were builds, so that nothing tuned on them
/// moves. A heavier or a female build, wider and deeper at the belly and buttocks, makes it bigger.
fn room(outline: &[(Form, f32)], least: (Vec3, Vec3)) -> (Vec3, Vec3) {
    let reach = |form: &Form| match *form {
        Form::Cone { a, b, ra, rb } => ((a - ra).min(b - rb), (a + ra).max(b + rb)),
        Form::Ellipsoid { center, radii, rotation } => {
            let turn = Mat3::from_quat(rotation);
            let half = Vec3::new((turn.row(0) * radii).length(), (turn.row(1) * radii).length(), (turn.row(2) * radii).length());
            (center - half, center + half)
        }
    };
    let (low, high) = outline.iter().map(|(form, _)| reach(form)).fold((Vec3::MAX, Vec3::MIN), |(lo, hi), (l, h)| (lo.min(l), hi.max(h)));
    ((low - ROOM).min(least.0), (high + ROOM).max(least.1))
}

/// Where `depth` comes to the surface as a triangle mesh, by surface nets: a vertex in every grid cell
/// the surface passes through, at the average of where it crosses the cell's edges, and a quad
/// across every crossed edge joining the four cells round it. Cells are `cell` across and fill the box.
pub(crate) fn surface_nets(depth: impl Fn(Vec3) -> f32 + Sync, (min, max): (Vec3, Vec3), cell: f32) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let n = ((max - min) / cell).ceil().as_uvec3() + 1;
    let (nx, ny, nz) = (n.x as usize, n.y as usize, n.z as usize);
    let corner = |x: usize, y: usize, z: usize| min + Vec3::new(x as f32, y as f32, z as f32) * cell;
    let at = |x: usize, y: usize, z: usize| (z * ny + y) * nx + x;
    // a look at the middle of every few cells first: nothing further from the surface than they reach is near it
    const FEW: usize = 4;
    let blocks = [nx, ny, nz].map(|n| n.div_ceil(FEW));
    let far: Vec<Option<f32>> = (0..blocks.iter().product())
        .into_par_iter()
        .map(|i| {
            let at = Vec3::new((i % blocks[0]) as f32, (i / blocks[0] % blocks[1]) as f32, (i / blocks[0] / blocks[1]) as f32);
            let d = -depth(min + (at * FEW as f32 + (FEW - 1) as f32 * 0.5) * cell);
            (d.abs() > cell * FEW as f32 * 1.5).then_some(d)
        })
        .collect();
    let field: Vec<f32> = (0..nx * ny * nz)
        .into_par_iter()
        .map(|i| {
            let (x, y, z) = (i % nx, i / nx % ny, i / nx / ny);
            far[(z / FEW * blocks[1] + y / FEW) * blocks[0] + x / FEW].unwrap_or_else(|| -depth(corner(x, y, z)))
        })
        .collect();

    const NONE: u32 = u32::MAX;
    let cell_at = |x: usize, y: usize, z: usize| (z * (ny - 1) + y) * (nx - 1) + x;
    let mut vertex_of = vec![NONE; (nx - 1) * (ny - 1) * (nz - 1)];
    let mut points = Vec::new();
    for z in 0..nz - 1 {
        for y in 0..ny - 1 {
            for x in 0..nx - 1 {
                let corners: [(usize, usize, usize); 8] = std::array::from_fn(|k| (x + (k & 1), y + (k >> 1 & 1), z + (k >> 2)));
                let values = corners.map(|(x, y, z)| field[at(x, y, z)]);
                if values.iter().all(|&d| d < 0.0) || values.iter().all(|&d| d >= 0.0) {
                    continue;
                }
                let (mut sum, mut count) = (Vec3::ZERO, 0.0);
                for (i, j) in [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)] {
                    let (a, b) = (values[i], values[j]);
                    if (a < 0.0) != (b < 0.0) {
                        let (p, q) = (corners[i], corners[j]);
                        sum += corner(p.0, p.1, p.2).lerp(corner(q.0, q.1, q.2), a / (a - b));
                        count += 1.0;
                    }
                }
                vertex_of[cell_at(x, y, z)] = points.len() as u32;
                points.push(sum / count);
            }
        }
    }

    let mut triangles = Vec::new();
    for z in 1..nz - 1 {
        for y in 1..ny - 1 {
            for x in 1..nx - 1 {
                let inside = field[at(x, y, z)] < 0.0;
                for axis in 0..3 {
                    let mut next = [x, y, z];
                    next[axis] += 1;
                    if (field[at(next[0], next[1], next[2])] < 0.0) == inside {
                        continue;
                    }
                    // the four cells round this edge, wound so the face points from inside to out
                    let (u, w) = ((axis + 1) % 3, (axis + 2) % 3);
                    let cell = |du: usize, dw: usize| {
                        let mut c = [x, y, z];
                        c[u] -= du;
                        c[w] -= dw;
                        vertex_of[cell_at(c[0], c[1], c[2])]
                    };
                    let mut quad = [cell(1, 1), cell(0, 1), cell(0, 0), cell(1, 0)];
                    if !inside {
                        quad.reverse();
                    }
                    if quad.contains(&NONE) {
                        continue;
                    }
                    triangles.push([quad[0], quad[1], quad[2]]);
                    triangles.push([quad[0], quad[2], quad[3]]);
                }
            }
        }
    }
    (points, triangles)
}

/// The part of a polygon where a value known at its corners, taken as linear between them, is at
/// least zero.
pub(crate) fn clip_positive(corners: &[(Vec3, f32)]) -> Vec<Vec3> {
    let mut kept = Vec::with_capacity(corners.len() + 1);
    for (k, &(p, d)) in corners.iter().enumerate() {
        let (q, e) = corners[(k + 1) % corners.len()];
        if d >= 0.0 {
            kept.push(p);
        }
        if (d >= 0.0) != (e >= 0.0) {
            kept.push(p.lerp(q, d / (d - e)));
        }
    }
    kept
}

/// A person's skin and cut faces, and the pieces of them that move them.
pub(crate) struct Flesh {
    /// What's the same for everyone of their build.
    pub(crate) template: Arc<Template>,
    /// The render object for skin and tight clothes, in world space, rebuilt only when changed.
    pub(crate) mesh: ObjectId,
    /// Separate render object for wound walls so skin restains don't rebuild or upload them.
    pub(crate) walls_object: ObjectId,
    /// Height over the template's 1.75 m.
    pub(crate) scale: f32,
    pub(crate) pieces: Vec<Piece>,
    /// The skin, and what else is shared (in an `Arc`) with whoever's opening it while the game goes on (see `opening`).
    pub(crate) vertices: Arc<Vec<Vertex>>,
    pub(crate) triangles: Arc<Vec<[u32; 3]>>,
    pub(crate) stains: Arc<VertexBins>,
    pub(crate) opening: Opening,
    /// Where each of the skin's triangles is, as it was when they were `indexed` if they've changed since. Only a cut too light to
    /// open the skin asks, so wounds leave it be till then: seeing to it for each took longer than opening them.
    pub(crate) skin_bins: Arc<SkinBins>,
    pub(crate) indexed: Option<Arc<Vec<[u32; 3]>>>,
    pub(crate) looks: Looks,
    pub(crate) eyes: Eyes,
    pub(crate) hands: Hands,
    /// Blood on their clothes or a bruise has shown since they were last drawn.
    pub(crate) stained: bool,
    pub(crate) changed: bool,
    /// What the skin was last drawn with, for someone blood or bruises show on.
    pub(crate) shown: Option<Shown>,
    pub(crate) walls_changed: bool,
    pub(crate) wall_blocks: HashMap<IVec3, bool>,
    pub(crate) wall_regions: Vec<(Vec3, Vec3)>,
    /// Blocks being drawn while the game goes on, when there are too many for a frame.
    pub(crate) drawing: Option<Arc<OnceLock<Drawn>>>,
    /// The face meshes are kept in the template's frame so they can be hung from different pieces.
    pub(crate) face: Arc<OnceLock<face::Features>>,
    /// Everything that's been taken out of them.
    pub(crate) carves: Vec<Carve>,
    pub(crate) carves_in_seg: [Vec<usize>; SEGMENTS.len()],
    pub(crate) breaks: Vec<Bend>,
    /// What's left of each segment anything's been through.
    pub(crate) held: Vec<Option<Held>>,
    /// The sides of their wounds, by block of the standing body's grid.
    pub(crate) walls: Arc<HashMap<IVec3, Walls>>,
    /// Where bones have stopped blades, and the N·s each stopped.
    pub(crate) notches: VecDeque<(Vec3, f32)>,
    /// Stretches of vessels already cut, by vessel and stretch.
    pub(crate) severed: HashSet<(usize, usize)>,
    /// What's worn over each segment, outermost, by `human::skeleton` order.
    cover: Vec<Option<Fabric>>,
    /// What they're wearing.
    pub(crate) clothes: Vec<Drape>,
    /// Which of those each point of the skin they had to begin with is out of sight under, a bit for each.
    pub(crate) covered: Arc<Vec<u8>>,
    /// Where blood comes out of them, and what's running down them from there.
    pub(crate) wells: Vec<Well>,
    runs: Vec<Run>,
    /// How many of those there've been from their wounds.
    spilled: u32,
    /// What's lying on their skin.
    pub(crate) film: Film,
    /// Where they've run under clothes since those were last soaked: that's done every few steps, all together.
    fresh: Vec<(Vec3, u32, f32)>,
    steps_run: u8,
    pub(crate) has_blood: bool,
    pub(crate) has_bruises: bool,
    pub(crate) has_burns: bool,
    dry_step: f32,
    /// How many joints and pieces there were when `carve::part_seams` last looked.
    pub(crate) seams_seen: (usize, usize),
    /// How many times what's drawn of them has been made again.
    pub(crate) opened: u32,
    /// How many times blood that's landed on them has been shown.
    pub(crate) restains: u32,
    /// What shots have lately left in each segment, J, and when the last of it was: a charge of shot bursts it all together.
    left_in: [(f32, f32); SEGMENTS.len()],
    /// Holes shot has made in the skin since `tear_between` last looked: whose segment, where, and the way out of each.
    shot_holes: Vec<(usize, Vec3, Vec3)>,
}

/// The vertices the skin was last drawn with, and which vertex of the skin, then of each garment drawn with it, each
/// one is. Blood landing changes only how some of them look, so only those are made and sent again.
pub(crate) struct Shown {
    pub(crate) vertices: Vec<render::Vertex>,
    skin: Vec<u32>,
    worn: Vec<(usize, Vec<u32>)>,
}

/// Rest positions stay put as a mesh is cut finer, so only new vertices need indexing.
#[derive(Clone, Default)]
pub(crate) struct VertexBins {
    count: usize,
    bins: HashMap<IVec3, Vec<usize>>,
}

impl VertexBins {
    pub(crate) fn of(vertices: &[Vertex]) -> VertexBins {
        let mut bins = VertexBins::default();
        bins.index(vertices);
        bins
    }

    pub(crate) fn index(&mut self, vertices: &[Vertex]) {
        self.extend(vertices.iter().skip(self.count).map(|v| v.rest));
    }

    fn extend(&mut self, rest: impl Iterator<Item = Vec3>) {
        for p in rest {
            self.bins.entry(bin_at(p, 0.04)).or_default().push(self.count);
            self.count += 1;
        }
    }

    fn within(&mut self, vertices: &[Vertex], point: Vec3, reach: f32) -> impl Iterator<Item = usize> + '_ {
        self.index(vertices);
        self.between(point - reach, point + reach)
    }

    fn between(&self, lo: Vec3, hi: Vec3) -> impl Iterator<Item = usize> + '_ {
        bins_in(lo, hi, 0.04).filter_map(|key| self.bins.get(&key)).flatten().copied()
    }

    /// Every vertex in a bin that overlaps the box from `lo` to `hi`, new ones included.
    pub(crate) fn inside(&mut self, vertices: &[Vertex], lo: Vec3, hi: Vec3) -> Vec<usize> {
        self.index(vertices);
        self.between(lo, hi).collect()
    }

    /// Marks skin that's had blood on it, by too little to be drawn: what's seen of it is the film's to say.
    fn mark(&mut self, vertices: &mut [Vertex], k: u32, point: Vec3, reach: f32) {
        for i in self.within(vertices, point, reach) {
            let v = &mut vertices[i];
            if v.piece == k && v.rest.distance_squared(point) < reach * reach {
                (v.blood, v.dry) = (v.blood.max(0.01), 0.0);
            }
        }
    }

    fn stain(&mut self, vertices: &mut [Vertex], k: u32, point: Vec3, reach: f32) -> bool {
        let mut changed = false;
        for i in self.within(vertices, point, reach) {
            let v = &mut vertices[i];
            if v.piece != k {
                continue;
            }
            let d = v.rest.distance_squared(point);
            if d < reach * reach {
                let blood = (v.blood + 0.35 * (1.0 - d.sqrt() / reach)).min(1.0);
                changed |= blood > v.blood || v.dry > 0.0;
                v.blood = blood;
                v.dry = 0.0;
            }
        }
        changed
    }
}

/// Somewhere blood wells up: where on the skin (template frame), on which piece, how fast at resting pressure
/// (mL/s), for how long, and how much has gathered there, mL.
pub(crate) struct Well {
    pub(crate) at: Vec3,
    pub(crate) piece: u32,
    pub(crate) flow: f32,
    pub(crate) lasts: f32,
    pub(crate) gathered: f32,
}

/// A drop of blood on its way down someone: where it is, on which piece, how much is in it, mL, which way it last went,
/// how much further it was to have gone by now, m, and how long it's been stood still, s.
struct Run {
    at: Vec3,
    piece: u32,
    left: f32,
    way: Vec3,
    owed: f32,
    stuck: f32,
}

/// A rigid part of a person: a whole segment, or what a cut left of one.
#[derive(Clone)]
pub(crate) struct Piece {
    pub(crate) object: ObjectId,
    /// Where its body's origin was in the standing frame, at the person's size.
    pub(crate) origin: Vec3,
    pub(crate) segment: usize,
}

#[derive(Clone, Copy)]
pub(crate) struct Vertex {
    pub(crate) rest: Vec3,
    pub(crate) segment: u32,
    pub(crate) piece: u32,
    pub(crate) blend: Blend,
    grip: Option<Grip>,
    /// How much blood has landed on it, 0 to 1.
    pub(crate) blood: f32,
    /// How dry that blood is, 0 to 1.
    pub(crate) dry: f32,
    /// How hard it's been struck, 0 to 1: the skin reddens and darkens over a blow.
    pub(crate) bruise: f32,
    /// How far a bruise has aged, 0 to 1.
    pub(crate) bruise_age: f32,
    /// How scored skin is, 0 to 1.
    score: f32,
    /// How far inside the edges of its garment cloth is, m (see `tailor::COLLAR` for what's sewn onto it).
    pub(crate) edge: f32,
    /// How burnt it is, 0 to 1: red to 0.3, blistered to 0.6, black past 0.9, and cloth darkens to char.
    pub(crate) burn: f32,
    /// Which way the skin faces here in the standing body, for laying cloth over it.
    pub(crate) normal: Vec3,
    /// How far the skin of a face is from the forms under it, or cloth stands off the skin under it, which is what
    /// `rest` is then.
    pub(crate) off: Vec3,
}

/// Bruise colors compressed into three minutes of game time.
const BRUISE_FRESH: Vec3 = Vec3::new(0.60, 0.24, 0.20);
const BRUISE_DARK: Vec3 = Vec3::new(0.42, 0.13, 0.17);
const BRUISE_PURPLE: Vec3 = Vec3::new(0.25, 0.12, 0.30);

impl Vertex {
    fn new(v: &SkinVertex) -> Vertex {
        Vertex { rest: v.rest, segment: v.segment, piece: v.segment, blend: v.blend, grip: v.grip, blood: 0.0, dry: 0.0, bruise: 0.0, bruise_age: 0.0, score: 0.0, edge: 0.0, burn: 0.0, normal: Vec3::ZERO, off: Vec3::ZERO }
    }

    /// The bones it hangs from on someone in one piece (see `Flesh::bones`), and how much from the second and third.
    pub(crate) fn hung(&self) -> ([u32; 3], [f32; 2]) {
        const FINGERS: u32 = (SEGMENTS.len() + face::BONES) as u32;
        match self.grip {
            Some(grip) => Blend::one(grip.bones.map(|b| if b == hand::HAND { self.piece } else { FINGERS + b as u32 }), grip.weight),
            None => self.blend.bones(self.piece),
        }
    }

    /// Which way cloth is drawn as facing where that's `normal`: longer than 1 by how far inside its edges it is, for the
    /// shader to put a hem there.
    pub(crate) fn faces(&self, normal: Vec3) -> Vec3 {
        normal * (1.0 + self.edge.max(0.0))
    }

    /// The skin `t` of the way from here to `to`.
    pub(crate) fn between(&self, to: &Vertex, t: f32) -> Vertex {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let near = if t < 0.5 { self } else { to };
        let blend = if self.piece == to.piece && self.blend == to.blend {
            self.blend
        } else {
            Blend::of(near.piece, [(self, 1.0 - t), (to, t)].into_iter().flat_map(|(v, share)| v.blend.shares(v.piece).map(move |(piece, w)| (piece, w * share))))
        };
        let grip = match (self.grip, to.grip) {
            (Some(a), Some(b)) if a.bones == b.bones => Some(Grip { weight: mix(a.weight, b.weight), ..a }),
            _ => near.grip,
        };
        Vertex {
            rest: self.rest.lerp(to.rest, t),
            off: self.off.lerp(to.off, t),
            blend,
            grip,
            blood: mix(self.blood, to.blood),
            dry: mix(self.dry, to.dry),
            bruise: mix(self.bruise, to.bruise),
            bruise_age: mix(self.bruise_age, to.bruise_age),
            score: mix(self.score, to.score),
            edge: mix(self.edge, to.edge),
            burn: mix(self.burn, to.burn),
            normal: self.normal.lerp(to.normal, t).normalize_or(near.normal),
            ..*near
        }
    }
}

/// A new point on an edge must be used on both sides of it. With different bones at its ends,
/// the point does not stay on the original straight edge when the skin bends.
pub(crate) fn split_skin_edges(triangles: &mut Vec<[u32; 3]>, between: &HashMap<(u32, u32), u32>, vertices: usize) {
    let mut marked = vec![false; vertices];
    for &(a, b) in between.keys() {
        marked[a as usize] = true;
        marked[b as usize] = true;
    }
    for i in 0..triangles.len() {
        if triangles[i].iter().filter(|&&v| marked[v as usize]).count() >= 2 {
            split_skin_triangle(triangles, between, i);
        }
    }
}

fn split_skin_triangle(triangles: &mut Vec<[u32; 3]>, between: &HashMap<(u32, u32), u32>, i: usize) {
    let mut tri = triangles[i];
    let mut mids = std::array::from_fn::<_, 3, _>(|j| {
        let (a, b) = (tri[j], tri[(j + 1) % 3]);
        between.get(&(a.min(b), a.max(b))).copied()
    });
    match mids.iter().flatten().count() {
        1 => {
            let start = mids.iter().position(Option::is_some).unwrap();
            tri.rotate_left(start);
            let [a, b, c] = tri;
            let m = mids[start].unwrap();
            triangles[i] = [a, m, c];
            triangles.push([m, b, c]);
        }
        2 => {
            let start = (mids.iter().position(Option::is_none).unwrap() + 1) % 3;
            tri.rotate_left(start);
            mids.rotate_left(start);
            let [a, b, c] = tri;
            let [m, n, _] = mids.map(|v| v.unwrap_or_default());
            triangles[i] = [a, m, c];
            triangles.extend([[m, n, c], [m, b, n]]);
        }
        3 => {
            let [a, b, c] = tri;
            let [l, m, n] = mids.map(Option::unwrap);
            triangles[i] = [l, m, n];
            triangles.extend([[a, l, n], [l, b, m], [n, m, c]]);
        }
        _ => {}
    }
}

#[derive(Clone, Default)]
pub(crate) struct SkinBins {
    bins: HashMap<IVec3, Vec<usize>>,
}

impl SkinBins {
    const SIZE: f32 = 0.02;

    /// Binning a hundred thousand triangles one at a time took 60 ms (measured), and it's done again for every
    /// wound, so the (bin, triangle) pairs are made in parallel and sorted into bins.
    fn new(triangles: &[[u32; 3]], rest: impl Fn(u32) -> Vec3 + Sync) -> SkinBins {
        // a bin's coordinates are far inside 21 bits either way, which are packed in to sort on
        const HALF: i32 = 1 << 20;
        let mut pairs: Vec<(u64, u32)> = triangles
            .par_iter()
            .enumerate()
            .flat_map_iter(|(i, tri)| {
                let (low, high) = Self::reach(tri.map(&rest));
                bins_in(low, high, Self::SIZE).map(move |k| ((((k.x + HALF) as u64) << 42) | (((k.y + HALF) as u64) << 21) | (k.z + HALF) as u64, i as u32))
            })
            .collect();
        pairs.par_sort_unstable();
        let mut bins: HashMap<IVec3, Vec<usize>> = HashMap::default();
        for run in pairs.chunk_by(|a, b| a.0 == b.0) {
            let key = run[0].0;
            let at = IVec3::new((key >> 42) as i32 - HALF, ((key >> 21) & 0x1F_FFFF) as i32 - HALF, (key & 0x1F_FFFF) as i32 - HALF);
            bins.insert(at, run.iter().map(|p| p.1 as usize).collect());
        }
        SkinBins { bins }
    }

    /// The box of bins a triangle is kept in: a little past its corners, as the triangle might be split later.
    fn reach([a, b, c]: [Vec3; 3]) -> (Vec3, Vec3) {
        let reach = a.distance(b).max(b.distance(c)).max(c.distance(a)) * 0.6;
        (a.min(b).min(c) - reach, a.max(b).max(c) + reach)
    }

    /// Takes one of each of these triangles out of each bin, all of a bin's at once: a bin round a wound holds
    /// thousands of its fine triangles, and looking for each in it by itself took longer than opening the wound. The
    /// bins are seen to on all the cores.
    fn remove(&mut self, gone: HashMap<IVec3, Vec<usize>>) {
        self.bins.par_iter_mut().for_each(|(key, bin)| {
            let Some(gone) = gone.get(key) else { return };
            let mut taken = vec![false; gone.len()];
            bin.retain(|t| match gone.binary_search(t) {
                Ok(k) if !taken[k] => {
                    taken[k] = true;
                    false
                }
                _ => true,
            });
        });
    }

    fn inside(&self, low: Vec3, high: Vec3) -> impl Iterator<Item = usize> + '_ {
        bins_in(low, high, Self::SIZE).filter_map(|key| self.bins.get(&key)).flatten().copied()
    }
}

fn bin_at(p: Vec3, size: f32) -> IVec3 {
    (p / size).floor().as_ivec3()
}

fn bins_in(low: Vec3, high: Vec3, size: f32) -> impl Iterator<Item = IVec3> {
    let (low, high) = (bin_at(low, size), bin_at(high, size));
    (low.z..=high.z).flat_map(move |z| {
        (low.y..=high.y).flat_map(move |y| (low.x..=high.x).map(move |x| IVec3::new(x, y, z)))
    })
}

impl Flesh {
    /// The vertex of the skin nearest `at`.
    fn nearest_skin(&self, at: Vec3) -> Option<&Vertex> {
        const NEAR: f32 = 0.02;
        let nearest = |some: &mut dyn Iterator<Item = usize>| some.map(|i| (self.vertices[i].rest.distance_squared(at), i)).min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        // it's nearly always one of a few hundred; the hundred thousand there are of them take a millisecond to go through
        let near = nearest(&mut self.stains.between(at - NEAR, at + NEAR).chain(self.stains.count..self.vertices.len()));
        let found = near.filter(|n| n.0 < NEAR * NEAR).or_else(|| nearest(&mut (0..self.vertices.len())))?;
        Some(&self.vertices[found.1])
    }

    /// Has to be called before the skin's triangles are changed by anything that doesn't index them again itself.
    pub(crate) fn before_cutting(&mut self) {
        if self.indexed.is_none() {
            self.indexed = Some(self.triangles.clone());
        }
    }

    /// Indexes the skin again if it's changed since it last was.
    fn index_skin(&mut self) {
        if let Some(before) = self.indexed.take() {
            self.reindex_skin(&before);
        }
    }

    /// Indexes the skin again after a wound opened it, given its triangles from before: only those that are not
    /// where they were need moving, which is a few round the wound out of over a hundred thousand.
    fn reindex_skin(&mut self, before: &[[u32; 3]]) {
        let rest = |tri: &[u32; 3]| tri.map(|i| self.vertices[i as usize].rest);
        let changed: Vec<usize> = (0..before.len().max(self.triangles.len())).into_par_iter().filter(|&i| before.get(i) != self.triangles.get(i)).collect();
        // every bin each slot's triangle is in, in order of bin and then of slot: worked out on all the cores, and the
        // same as going through the slots one at a time
        let binned = |triangles: &[[u32; 3]]| {
            let mut pairs: Vec<(IVec3, usize)> = changed
                .par_iter()
                .filter_map(|&i| Some((i, triangles.get(i)?)))
                .flat_map_iter(|(i, tri)| {
                    let (low, high) = SkinBins::reach(rest(tri));
                    bins_in(low, high, SkinBins::SIZE).map(move |key| (key, i))
                })
                .collect();
            pairs.par_sort_unstable_by_key(|&(key, i)| (key.to_array(), i));
            pairs
        };
        let (gone, made) = (binned(before), binned(&self.triangles));
        // a slot's old bins all lose it before its new ones gain it, as they did one slot at a time
        let skin_bins = Arc::make_mut(&mut self.skin_bins);
        skin_bins.remove(gone.chunk_by(|a, b| a.0 == b.0).map(|run| (run[0].0, run.iter().map(|p| p.1).collect())).collect());
        for run in made.chunk_by(|a, b| a.0 == b.0) {
            skin_bins.bins.entry(run[0].0).or_default().extend(run.iter().map(|p| p.1));
        }
    }

    /// `pieces` are the segments' objects, in `human::skeleton` order, with their origins.
    pub(crate) fn new(template: Arc<Template>, mesh: ObjectId, walls_object: ObjectId, scale: f32, pieces: Vec<(ObjectId, Vec3)>, looks: Looks, seed: u64) -> Flesh {
        let t = &*template;
        let vertices = t.skin(|p| looks.likeness.moves(p));
        let mut triangles = Vec::with_capacity(t.triangles.len() + 1024);
        triangles.extend_from_slice(&t.triangles);
        let pieces = pieces.into_iter().enumerate().map(|(segment, (object, origin))| Piece { object, origin, segment }).collect();
        Flesh {
            eyes: Eyes::new(seed),
            vertices: Arc::new(vertices),
            triangles: Arc::new(triangles),
            stains: Arc::new(t.vertex_bins.clone()),
            skin_bins: Arc::new(t.skin_bins.clone()),
            ..Flesh::bare(template.clone(), mesh, walls_object, scale, pieces, looks)
        }
    }

    /// Someone in these pieces with no skin yet.
    pub(crate) fn bare(template: Arc<Template>, mesh: ObjectId, walls_object: ObjectId, scale: f32, pieces: Vec<Piece>, looks: Looks) -> Flesh {
        Flesh {
            mesh,
            walls_object,
            scale,
            pieces,
            looks,
            eyes: Eyes::new(0),
            hands: Hands::new(),
            stained: false,
            changed: false,
            shown: None,
            walls_changed: false,
            wall_blocks: HashMap::default(),
            wall_regions: Vec::new(),
            drawing: None,
            face: Default::default(),
            vertices: Default::default(),
            triangles: Default::default(),
            stains: Default::default(),
            opening: Opening::default(),
            skin_bins: Default::default(),
            indexed: None,
            carves: Vec::new(),
            carves_in_seg: Default::default(),
            breaks: Vec::new(),
            held: vec![None; SEGMENTS.len()],
            walls: Default::default(),
            notches: VecDeque::new(),
            severed: HashSet::default(),
            cover: vec![None; SEGMENTS.len()],
            clothes: Vec::new(),
            covered: Arc::default(),
            wells: Vec::new(),
            runs: Vec::new(),
            spilled: 0,
            film: Film::default(),
            fresh: Vec::new(),
            steps_run: 0,
            has_blood: false,
            has_bruises: false,
            has_burns: false,
            dry_step: 0.0,
            seams_seen: (0, 0),
            opened: 0,
            restains: 0,
            left_in: [(0.0, 0.0); SEGMENTS.len()],
            shot_holes: Vec::new(),
            template,
        }
    }

    /// Takes out everything there's a lot of, for someone who's gone: millions of small things, slow to throw away.
    pub(crate) fn empty(&mut self) -> impl Send + 'static {
        let own = (std::mem::take(&mut self.vertices), std::mem::take(&mut self.triangles), std::mem::take(&mut self.stains), std::mem::take(&mut self.skin_bins));
        let worn = (std::mem::take(&mut self.clothes), std::mem::take(&mut self.face), self.shown.take(), std::mem::take(&mut self.walls), std::mem::take(&mut self.carves));
        self.opening = Opening::default();
        self.indexed = None;
        (self.has_blood, self.has_bruises, self.has_burns) = (false, false, false);
        (own, worn)
    }

    /// The solver's joints give a little under load, so someone standing sinks a centimeter or so at each, which
    /// squashes their skin into folds there. This moves each piece's transform by no more than that until the two
    /// sides of every joint meet again. `joints` are pairs of pieces and where the joint is in each; `fixed` pieces,
    /// the feet and any hand with something in it, hardly move.
    pub(crate) fn close_up(transforms: &mut [Option<Mat4>], joints: &[(usize, usize, Vec3, Vec3)], fixed: &[usize]) {
        /// Further apart than this it's been pulled, not just leaned on.
        const GIVES: f32 = 0.035;
        let light = |k: usize| if fixed.contains(&k) { 0.04 } else { 1.0 };
        for _ in 0..14 {
            for &(a, b, at_a, at_b) in joints {
                let (Some(ta), Some(tb)) = (transforms[a], transforms[b]) else { continue };
                let gap = tb.transform_point3(at_b) - ta.transform_point3(at_a);
                let distance = gap.length();
                if !distance.is_finite() || distance < 1e-6 || distance >= GIVES + 0.03 {
                    continue;
                }
                let closed = distance.min(GIVES) * (1.0 - ((distance - GIVES) / 0.03).clamp(0.0, 1.0));
                let step = gap * (closed / distance);
                let share = light(a) / (light(a) + light(b));
                transforms[a] = Some(Mat4::from_translation(step * share) * ta);
                transforms[b] = Some(Mat4::from_translation(-step * (1.0 - share)) * tb);
            }
        }
    }

    /// From the template's frame to the world for each piece, given its body's transform, if it
    /// still has one.
    pub(crate) fn placements(&self, transforms: &[Option<Mat4>]) -> Vec<Option<Mat4>> {
        self.pieces
            .iter()
            .zip(transforms)
            .map(|(piece, t)| t.filter(|t| t.is_finite()).map(|t| t * Mat4::from_translation(-piece.origin) * Mat4::from_scale(Vec3::splat(self.scale))))
            .collect()
    }

    /// The bones the skin hangs from this frame, one per piece: from the template's frame to the
    /// world (see `placements`). A piece that's gone takes its skin with it.
    pub(crate) fn bones(&self, transforms: &[Option<Mat4>]) -> Vec<Mat4> {
        let mut bones: Vec<Mat4> = self.placements(transforms).into_iter().map(|p| p.unwrap_or(Mat4::ZERO)).collect();
        let roots = self.roots();
        let on = |root: usize| roots[root].map_or(Mat4::ZERO, |k| bones[k]);
        let eye_heads = [on(0), on(1)];
        let hands: Vec<Mat4> = (0..hand::BONES).map(|k| on(face::EYES.len() + k)).collect();
        for (k, turn) in self.eyes.turns().into_iter().enumerate() {
            bones.push(eye_heads[k % 2] * turn);
        }
        // a finger goes with whatever piece of the hand it's still on
        let turns = self.hands.turns();
        for (k, turn) in turns.into_iter().enumerate() {
            bones.push(hands[k] * turn);
        }
        bones
    }

    /// Which pieces are still joined, through others or not, given the pairs that are directly: each one's group is the
    /// lowest of those it's with. Pieces marked `(usize::MAX, p)` have despawned (`usize::MAX`) and tear free.
    pub(crate) fn groups(&self, joined: &[(usize, usize)]) -> Vec<usize> {
        let mut group: Vec<usize> = (0..self.pieces.len()).collect();
        for &(a, b) in joined {
            if a == usize::MAX && b < group.len() {
                group[b] = usize::MAX;
            }
        }
        let live: Vec<(usize, usize)> = joined
            .iter()
            .copied()
            .filter(|&(a, b)| a < group.len() && b < group.len() && group[a] != usize::MAX && group[b] != usize::MAX)
            .collect();
        for &(a, b) in live.iter().cycle().take(live.len() * live.len()) {
            let least = group[a].min(group[b]);
            (group[a], group[b]) = (least, least);
        }
        group
    }

    #[cfg(test)]
    pub(crate) fn mesh(&self, joined: &[(usize, usize)]) -> MeshData {
        self.mesh_shown(joined).0
    }

    /// How a vertex of the skin looks: shaded by hair on the scalp, bruises, scoring and blood.
    fn skin_material(&self, v: &Vertex) -> Material {
        // the scalp's shaded by what grows out of it
        let bare = if v.rest.y > 1.52 { self.looks.skin.lerp(self.looks.hair * 0.8, self.looks.shaded(v.rest)) } else { self.looks.skin };
        let bare = bare.lerp(bare * Vec3::new(0.72, 0.56, 0.52), anatomy::pigment(&self.template.build, v.rest));
        // the shader takes skin's metalness for how bloody it is, and cloth's and flesh's too
        let mottled = if v.bruise_age > 0.0 { 1.0 + 0.25 * noise(v.rest * 160.0, 19) } else { 1.0 };
        let dark = (v.bruise_age * 6.0 * mottled).min(1.0);
        let purple = ((v.bruise_age - 0.15) * 1.18 * mottled).clamp(0.0, 1.0);
        let bruised = BRUISE_FRESH.lerp(BRUISE_DARK, dark).lerp(BRUISE_PURPLE, purple);
        let mut color = bare.lerp(bruised, v.bruise * 0.6).lerp(bare * Vec3::new(0.92, 0.69, 0.65), v.score);
        let mut roughness = Material::SKIN.roughness + v.dry;
        if v.burn > 0.0 {
            // red, then blistered (pale and wet in patches, which is the noise), then charred black
            let patchy = (0.5 + 1.2 * noise(v.rest * 90.0, 23)).clamp(0.0, 1.0);
            let red = smoothstep(0.0, 0.3, v.burn);
            let blister = smoothstep(0.3, 0.5, v.burn) * (1.0 - smoothstep(0.6, 0.85, v.burn));
            let char = smoothstep(0.6, 0.9, v.burn);
            color = color.lerp(Vec3::new(0.72, 0.2, 0.15), red).lerp(Vec3::new(0.78, 0.5, 0.42), blister * patchy).lerp(Vec3::new(0.035, 0.028, 0.025), char);
            roughness = roughness * (1.0 - 0.6 * blister * patchy) * (1.0 - char) + 0.95 * char;
        }
        Material { color, roughness, metallic: v.blood, ..Material::SKIN }
    }

    /// The skin, tight clothes, eyes and scalp, in the template's frame, hung from the pieces for the renderer to skin
    /// with `bones`, and where each vertex of the skin and of those clothes went in it. Built again only when
    /// something changes it.
    pub(crate) fn mesh_shown(&self, joined: &[(usize, usize)]) -> (MeshData, Shown) {
        let group = self.groups(joined);
        let hangs = |v: &Vertex| {
            let g = group[v.piece as usize];
            v.blend.only(|other| g != usize::MAX && group.get(other as usize) == Some(&g)).bones(v.piece)
        };
        // drawn, skin on a finger goes with the finger's bones rather than the hand's
        let fingers = (self.pieces.len() + face::BONES) as u32;
        let on: Vec<Option<usize>> = (0..hand::BONES)
            .map(|k| self.piece_holding(hand::root(k)).filter(|&p| group.get(p).is_some_and(|&g| g != usize::MAX)))
            .collect();
        // unless a cut has come between them
        let still = |v: &Vertex, grip: &Grip| grip.bones.iter().all(|&b| b == hand::HAND || on[b as usize] == Some(v.piece as usize));
        let drawn = |v: &Vertex| match v.grip.filter(|grip| still(v, grip)) {
            Some(grip) => Blend::one(grip.bones.map(|b| if b == hand::HAND { v.piece } else { fingers + b as u32 }), grip.weight),
            None => hangs(v),
        };
        let whole = |tri: &&[u32; 3], vertices: &[Vertex]| {
            let on = tri.map(|i| group[vertices[i as usize].piece as usize]);
            on[0] != usize::MAX && on[0] == on[1] && on[1] == on[2]
        };
        let mut mesh = MeshData::default();
        mesh.vertices.reserve(self.vertices.len());
        mesh.indices.reserve(self.triangles.len() * 3);
        // each vertex once, in the order the triangles first come to it
        let order = |vertices: &[Vertex], triangles: &[[u32; 3]], unseen: &[bool], base: u32, indices: &mut Vec<u32>| {
            let mut index = vec![u32::MAX; vertices.len()];
            let mut from = Vec::new();
            for &i in triangles.iter().filter(|t| !t.iter().all(|&i| unseen.get(i as usize) == Some(&true)) && whole(t, vertices)).flatten() {
                if index[i as usize] == u32::MAX {
                    index[i as usize] = base + from.len() as u32;
                    from.push(i);
                }
                indices.push(index[i as usize]);
            }
            from
        };
        // what's out of sight under clothes is most of somebody dressed, and it can't come through them, however they bend, if
        // it isn't drawn
        let unseen = drape::unseen(&self.covered, &self.vertices, &self.clothes);
        let skin = order(&self.vertices, &self.triangles, &unseen, 0, &mut mesh.indices);
        // a hundred thousand and more, each looked up and colored by itself, so they share the cores
        mesh.vertices.par_extend(skin.par_iter().map(|&i| {
            let v = &self.vertices[i as usize];
            let (bones, weights) = drawn(v);
            render::Vertex::skinned(v.rest + v.off, v.rest, v.normal, self.skin_material(v), bones, weights)
        }));
        let mut worn = Vec::new();
        for (k, garment) in self.clothes.iter().enumerate().filter(|(_, w)| w.object.is_none()) {
            let unseen = drape::unseen(&garment.covered, &garment.vertices, &self.clothes);
            let from = order(&garment.vertices, &garment.triangles, &unseen, mesh.vertices.len() as u32, &mut mesh.indices);
            mesh.vertices.par_extend(from.par_iter().map(|&i| {
                let v = &garment.vertices[i as usize];
                let (bones, weights) = hangs(v);
                render::Vertex::skinned(v.rest + v.off, v.rest + v.off, v.faces(v.normal), garment.material(v), bones, weights)
            }));
            worn.push((k, from));
        }
        let face = self.face.get_or_init(|| face::Features::new(&self.template, &self.looks));
        for (k, pos) in face::EYES.into_iter().enumerate() {
            let Some(head) = (!self.spoiled(pos)).then(|| self.piece_holding(pos)).flatten() else { continue };
            let from = mesh.vertices.len();
            mesh.append(&face.eyes[k]);
            for v in &mut mesh.vertices[from..] {
                let bone = match v.bones[0] {
                    0 => head as u32,
                    eye => self.pieces.len() as u32 + eye - 1,
                };
                v.bones = [bone; 3];
            }
        }
        let t = &self.template;
        face.append_scalp(&mut mesh, 3, self.held[3].is_some().then_some(|at, cell: Option<(usize, usize)>, seg3: Option<usize>| {
            let (s, k) = cell?;
            let info = &t.cells.of[s][k];
            if self.held[s].as_ref().is_some_and(|h| h.gone[k])
                || self.local_carves(s, at).any(|c| c.concerns(s, k) && c.spoils(at, info.tissue, info.depth))
            {
                return None;
            }
            if let Some(k3) = seg3 {
                if let Some(held) = &self.held[3] {
                    if !held.gone[k3] {
                        return Some(held.owner[k3] as u32);
                    }
                } else {
                    return Some(3);
                }
            }
            self.owner(at, Some(3))
        }));
        (mesh, Shown { vertices: Vec::new(), skin, worn })
    }

    /// Keeps what the skin's just been drawn with for someone blood or bruises may show on again.
    pub(crate) fn keep_shown(&mut self, mut shown: Shown, vertices: Vec<render::Vertex>) {
        self.shown = (self.has_blood || self.has_bruises || self.has_burns).then(|| {
            shown.vertices = vertices;
            shown
        });
    }

    /// Shows blood and bruises on the skin as last drawn, if nothing else of it has changed since: gives the stretch of
    /// its vertices that look different now and have been made again (see `restained`).
    pub(crate) fn restain(&mut self) -> Option<std::ops::Range<usize>> {
        let mut shown = self.shown.take()?;
        let mut materials: Vec<Material> = shown.skin.par_iter().map(|&i| self.skin_material(&self.vertices[i as usize])).collect();
        for (k, from) in &shown.worn {
            let garment = &self.clothes[*k];
            materials.par_extend(from.par_iter().map(|&i| garment.material(&garment.vertices[i as usize])));
        }
        let (mut first, mut last) = (usize::MAX, 0);
        for (k, (vertex, material)) in shown.vertices.iter_mut().zip(materials).enumerate() {
            if vertex.color != material.color.to_array() || vertex.roughness != material.roughness || vertex.metallic != material.metallic {
                vertex.set_material(material);
                (first, last) = (first.min(k), k + 1);
            }
        }
        self.stained = false;
        self.shown = Some(shown);
        Some(first.min(last)..last)
    }

    /// Where a stretch of the skin as last drawn starts, and its vertices.
    pub(crate) fn restained(&self, stretch: std::ops::Range<usize>) -> Option<(usize, &[render::Vertex])> {
        Some((stretch.start, self.shown.as_ref()?.vertices.get(stretch)?))
    }

    /// The wound walls, in the template's frame, skinned with `bones`. Built again only when a wound changes.
    pub(crate) fn walls_mesh(&self, joined: &[(usize, usize)]) -> MeshData {
        if self.walls.is_empty() {
            return MeshData::default();
        }
        let group = self.groups(joined);
        let fingers = (self.pieces.len() + face::BONES) as u32;
        let on: Vec<Option<usize>> = (0..hand::BONES)
            .map(|k| self.piece_holding(hand::root(k)).filter(|&p| group.get(p).is_some_and(|&g| g != usize::MAX)))
            .collect();
        let mut mesh = MeshData::default();
        let (verts, tris) = self.walls.values().fold((0, 0), |(v, t), w| (v + w.vertices.len(), t + w.triangles.len()));
        mesh.vertices.reserve(verts);
        mesh.indices.reserve(tris * 3);
        // in the same order every time: the map's own changes from run to run, and with it which of two faces that
        // lie on each other is the one seen
        let mut blocks: Vec<(&IVec3, &Walls)> = self.walls.iter().collect();
        blocks.sort_by_key(|(block, _)| block.to_array());
        // each block's made by itself on the cores, then they're put one after another
        let parts: Vec<MeshData> = blocks.par_iter().map(|(_, walls)| {
            let mut part = MeshData::default();
            let mut index = vec![u32::MAX; walls.vertices.len()];
            let live = |t: &&[u32; 3]| {
                let g = t.map(|i| group.get(walls.vertices[i as usize].piece as usize).copied().unwrap_or(usize::MAX));
                g[0] != usize::MAX && g[0] == g[1] && g[1] == g[2]
            };
            for &i in walls.triangles.iter().filter(live).flatten() {
                if index[i as usize] == u32::MAX {
                    let v = &walls.vertices[i as usize];
                    let segment = self.pieces.get(v.piece as usize).map(|p| p.segment);
                    let grip = if matches!(segment, Some(9 | 15)) { hand::hangs_from(v.rest) } else { None };
                    let (bones, weights) = match grip.filter(|grip| grip.bones.iter().all(|&b| b == hand::HAND || on[b as usize] == Some(v.piece as usize))) {
                        Some(grip) => Blend::one(grip.bones.map(|b| if b == hand::HAND { v.piece } else { fingers + b as u32 }), grip.weight),
                        None => {
                            let g = group.get(v.piece as usize).copied().unwrap_or(usize::MAX);
                            v.blend.only(|other| g != usize::MAX && group.get(other as usize) == Some(&g)).bones(v.piece.min(self.pieces.len() as u32 - 1))
                        }
                    };
                    index[i as usize] = part.vertices.len() as u32;
                    part.add_skinned_vertex(v.rest + self.looks.likeness.moves(v.rest), v.rest, v.normal, Material { color: Vec3::new(v.torn, v.made, 0.0), metallic: 0.6, roughness: v.open, ..Material::FLESH }, bones, weights);
                }
                part.indices.push(index[i as usize]);
            }
            part
        }).collect();
        for part in &parts {
            mesh.append(part);
        }
        mesh
    }

    pub(crate) fn piece_holds(&self, piece: usize, p: Vec3) -> bool {
        let t = &self.template;
        self.owner(p, Some(self.pieces[piece].segment)) == Some(piece as u32) && pinned_to(&t.insides.pinned, p).unwrap_or_else(|| segment_of(&t.outlines, p)) == self.pieces[piece].segment
    }

    /// Whether what was at `p` has been taken out.
    pub(crate) fn spoiled(&self, p: Vec3) -> bool {
        let t = &self.template;
        let Some((s, k)) = t.cells.near(p, |_, _| true) else { return true };
        let cell = &t.cells.of[s][k];
        self.held[s].as_ref().is_some_and(|held| held.gone[k])
            || self.local_carves(s, p).any(|c| c.concerns(s, k) && c.spoils(p, cell.tissue, cell.depth))
    }

    pub(crate) fn dry_blood(&mut self, dt: f32) {
        if !self.has_blood && !self.has_bruises {
            return;
        }
        self.dry_step += dt;
        let interval = if self.has_bruises { 2.0 } else { 20.0 };
        if self.dry_step < interval {
            return;
        }
        let elapsed = self.dry_step;
        self.dry_step = 0.0;
        self.mark(move |flesh| {
            let amount = elapsed / 1140.0;
            // a hundred thousand of them and more, and most of a millisecond for one core
            let (blood, bruises) = flesh.each_vertex(|v| {
                if v.blood > 0.0 {
                    v.dry = (v.dry + amount).min(1.0);
                }
                if v.bruise > 0.0 {
                    v.bruise_age = (v.bruise_age + elapsed / 180.0).min(1.0);
                }
                (v.blood > 0.0 && v.dry < 1.0, v.bruise > 0.0 && v.bruise_age < 1.0)
            });
            (flesh.stained, flesh.has_blood, flesh.has_bruises) = (true, blood, bruises);
        });
    }

    /// Does something to every vertex of the skin and the clothes. Whether either thing it says was so for any of them.
    fn each_vertex(&mut self, what: impl Fn(&mut Vertex) -> (bool, bool) + Sync) -> (bool, bool) {
        let either = |a: (bool, bool), b: (bool, bool)| (a.0 | b.0, a.1 | b.1);
        std::iter::once(&mut self.vertices)
            .chain(self.clothes.iter_mut().map(|w| &mut w.vertices))
            .map(|vertices| Arc::make_mut(vertices).par_iter_mut().with_min_len(4096).map(&what).reduce(Default::default, either))
            .fold(Default::default(), either)
    }

    pub(crate) fn note_blood(&mut self) {
        self.has_blood = true;
    }

    /// Whether anything inside the box round `points` could be in `segment` of the standing body.
    fn could_meet(&self, segment: usize, points: &[Vec3]) -> bool {
        let (low, high) = points.iter().fold((Vec3::MAX, Vec3::MIN), |(low, high), &p| (low.min(p), high.max(p)));
        let within = self.room_of(segment);
        low.cmple(within.1).all() && high.cmpge(within.0).all()
    }

    /// The box in the standing body that all of `segment` is in, skin and all.
    fn room_of(&self, segment: usize) -> (Vec3, Vec3) {
        let within = self.template.cells.within[segment];
        (within.0 - 0.02, within.1 + 0.02)
    }

    /// Puts `garments` on, each loose one drawn as one of `objects`, in order.
    pub(crate) fn dress(&mut self, garments: &[Garment], objects: Vec<Option<ObjectId>>) {
        self.cover = (0..SEGMENTS.len()).map(|s| cloth::outermost(garments, s)).collect();
        self.clothes = garments.iter().enumerate().zip(objects).map(|((k, &garment), object)| Drape::over(self.template.clone(), Garment { fabric: self.looks.dyed(garment.fabric), ..garment }, &garments[..k], object)).collect();
        Drape::layer(&mut self.clothes);
        let marks = Landmarks::of(self.template.build);
        self.covered = drape::hidden_by(&marks, garments, None, &self.vertices);
        for (k, worn) in self.clothes.iter_mut().enumerate().filter(|(_, w)| w.object.is_none()) {
            worn.covered = drape::hidden_by(&marks, garments, Some(k), &worn.vertices);
        }
    }

    /// What's worn over piece `k`.
    pub(crate) fn cover(&self, k: usize) -> Option<Fabric> {
        self.cover[self.pieces[k].segment]
    }

    /// How deep under the skin the deepest cut goes, m: where the far edge of each blade's sweep ended at either end,
    /// since between them a straight sweep crosses whatever the body does.
    #[cfg(test)]
    pub(crate) fn deepest_cut(&self) -> f32 {
        let quick = &self.template.quick;
        let sweeps = self.carves.iter().filter_map(|c| if let Shape::Gash { quad, .. } = &c.shape { Some([quad[2], quad[3]]) } else { None });
        sweeps.flatten().map(|p| quick.depth(p) * self.scale).fold(0.0, f32::max)
    }

    /// The piece a point of the standing body (template frame) is now part of.
    pub(crate) fn piece_holding(&self, p: Vec3) -> Option<usize> {
        let t = &self.template;
        self.owner(p, Some(t.segment_at(p))).map(|k| k as usize)
    }

    /// The pieces each eye and then each finger bone is on now (see `face::EYES` and `hand::root`). They're asked for every
    /// frame, and which segment each of those points is in, which takes looking through every outline, never changes.
    fn roots(&self) -> Vec<Option<usize>> {
        let t = &self.template;
        let points = || face::EYES.into_iter().chain((0..hand::BONES).map(hand::root));
        let segments = t.root_segments.get_or_init(|| points().map(|p| t.segment_at(p)).collect());
        points().zip(segments).map(|(p, &segment)| self.owner(p, Some(segment)).map(|k| k as usize)).collect()
    }

    /// From the world to the template's frame for piece `k`, given its body.
    pub(crate) fn to_rest(&self, k: usize, body: &glengine_physics::Body, p: Vec3) -> Vec3 {
        (self.pieces[k].origin + body.to_local(p)) / self.scale
    }

    /// Burns the skin and the clothes over `segment` to `level` (0 to 1) and no less, each point a little more or less than that
    /// so it chars unevenly.
    pub(crate) fn burn(&mut self, segment: usize, level: f32) {
        self.mark(move |flesh| {
            flesh.each_vertex(|v| {
                if v.segment == segment as u32 {
                    v.burn = v.burn.max((level * (1.0 + 0.3 * noise(v.rest * 40.0, 31))).clamp(0.0, 1.0));
                }
                Default::default()
            });
            (flesh.has_burns, flesh.stained) = (true, true);
        });
    }

    /// How much of the skin is burnt through to blisters or worse, as a share of the body's area (the rule of nines: the head
    /// is 9%, each arm 9%, each leg 18%, the trunk 36% and the groin 1%, split here by segment).
    pub(crate) fn burnt_area(&self) -> f32 {
        const AREA: [f32; 16] = [7.0, 12.0, 18.0, 9.0, 9.0, 6.0, 3.0, 4.0, 3.0, 2.0, 9.0, 6.0, 3.0, 4.0, 3.0, 2.0];
        let mut sum = [0.0f32; 16];
        let mut count = [0u32; 16];
        for v in self.vertices.iter() {
            sum[v.segment as usize] += smoothstep(0.35, 0.7, v.burn);
            count[v.segment as usize] += 1;
        }
        (0..16).map(|s| AREA[s] * sum[s] / count[s].max(1) as f32).sum::<f32>() / 100.0
    }

    /// A blow landing at `point` (template frame) on piece `k`: the skin round it bruises, more and
    /// wider the harder it was.
    pub(crate) fn bruise(&mut self, k: usize, point: Vec3, amount: f32) {
        self.mark(move |flesh| {
            let reach = 0.02 + 0.03 * amount.min(1.0);
            let vertices = Arc::make_mut(&mut flesh.vertices);
            for i in Arc::make_mut(&mut flesh.stains).within(vertices, point, reach) {
                let v = &mut vertices[i];
                let d = v.rest.distance_squared(point);
                if v.piece == k as u32 && d < reach * reach && v.bruise < 1.0 {
                    v.bruise = (v.bruise + amount * (1.0 - d.sqrt() / reach)).min(1.0);
                    flesh.has_bruises = true;
                    flesh.stained = true;
                }
            }
        });
    }

    /// How deep under the skin of `segment` a blade's sweep (template frame) gets, m at their size: its far edge,
    /// and a little back from that for one that has gone through and out again.
    pub(crate) fn sweep_depth(&self, quad: &[Vec3; 4], segment: usize) -> f32 {
        let t = &self.template;
        let mut deepest = f32::MIN;
        for back in [0.0, 0.004, 0.012, 0.03] {
            for i in 0..=16 {
                let f = i as f32 / 16.0;
                let p = quad[3].lerp(quad[2], f).move_towards(quad[0].lerp(quad[1], f), back);
                let depth = t.quick.depth(p);
                if depth > deepest && t.cells.near(p, |s, _| s == segment).is_some() {
                    deepest = depth;
                }
            }
        }
        deepest * self.scale
    }

    /// A cut that's in the skin of piece `k` and not through it. Nothing opens: it leaves a red line as wide as a
    /// hair, fading into a flush either side. The skin's triangles are parted along both, so the line's drawn at
    /// its own width however coarse the skin is there.
    pub(crate) fn scratch(&mut self, carve: &Carve, k: usize) {
        let carve = carve.clone();
        self.reshape(move |flesh| flesh.scratched(&carve, k));
    }

    fn scratched(&mut self, carve: &Carve, k: usize) {
        /// Half the width of the line and of the flush round it, m. Estimates. The flush is as wide as a drop of
        /// blood standing out of the line, a millimeter or two.
        const LINE: f32 = 0.0002;
        const FLUSH: f32 = 0.0015;
        let Shape::Gash { quad, n } = &carve.shape else { return };
        let (n, from, k) = (*n, quad[0], k as u32);
        self.index_skin();
        let before = self.triangles.clone();
        let (skin, triangles) = (Arc::make_mut(&mut self.vertices), Arc::make_mut(&mut self.triangles));
        let mut near: Vec<usize> = self.skin_bins.inside(carve.low - 0.01, carve.high + 0.01).collect();
        near.sort_unstable();
        near.dedup();
        for level in [FLUSH, -FLUSH, LINE, -LINE] {
            // where the plane this far to one side of the cut crosses the edges of the skin it went through
            let mut crossings: HashMap<(u32, u32), u32> = HashMap::default();
            for &i in &near {
                let tri = triangles[i];
                let corners = tri.map(|v| skin[v as usize]);
                if corners.iter().any(|v| v.piece != k) || corners.iter().all(|v| carve.outside(v.rest) >= 0.0) {
                    continue;
                }
                let off = corners.map(|v| n.dot(v.rest - from) - level);
                for j in 0..3 {
                    let (d, e) = (off[j], off[(j + 1) % 3]);
                    // one that all but touches a corner would leave a sliver
                    if d * e < 0.0 && d.abs().min(e.abs()) > 2e-5 {
                        let (a, b) = (tri[j], tri[(j + 1) % 3]);
                        crossings.entry((a.min(b), a.max(b))).or_insert_with(|| {
                            skin.push(corners[j].between(&corners[(j + 1) % 3], d / (d - e)));
                            skin.len() as u32 - 1
                        });
                    }
                }
            }
            let count = triangles.len();
            for &i in &near {
                split_skin_triangle(triangles, &crossings, i);
            }
            near.extend(count..triangles.len());
        }
        for i in Arc::make_mut(&mut self.stains).inside(skin, carve.low - 0.01, carve.high + 0.01) {
            let v = &mut skin[i];
            if v.piece != k || carve.outside(v.rest) >= 0.0 {
                continue;
            }
            // only the line: the flush's own edge stays clean, or the red would run out over the coarse skin past it
            if n.dot(v.rest - from).abs() < LINE + 2e-5 {
                (v.blood, v.dry, v.score) = (1.0, 0.0, 1.0);
            }
        }
        self.reindex_skin(&before);
        self.note_blood();
        self.changed = true;
    }

    /// Blood landing at `point` (template frame) on piece `k`, a drop of `radius`.
    fn stain(&mut self, k: usize, point: Vec3, radius: f32) {
        let radius = radius / self.scale;
        // a drop spreads to about three times its own width, a third or so of a millimetre deep for one 3 mm across
        self.film.wet(point, point, radius * 2.8 + 0.0012, (radius * 0.2).min(6e-4) + 4e-5);
        self.has_blood = true;
        self.mark(move |flesh| {
            Arc::make_mut(&mut flesh.stains).mark(&mut Arc::make_mut(&mut flesh.vertices)[..], k as u32, point, 0.01);
            // on cloth it takes a few to soak a patch
            for worn in &mut flesh.clothes {
                flesh.stained |= Arc::make_mut(&mut worn.stains).stain(&mut Arc::make_mut(&mut worn.vertices)[..], k as u32, point, radius * 6.0 + 0.02);
            }
        });
    }
}

/// How far (0 to 1) a blade sweeping from `edge` to `swept_to` with `force` N·s behind it gets
/// through a person before a bone too strong for it stops it.
/// And which bone did, where (template frame).
pub(crate) fn bone_stop(ctx: &Context, human: usize, edge: [Vec3; 2], swept_to: [Vec3; 2], force: f32) -> (f32, Option<Vec3>) {
    let flesh = &ctx.humans[human].flesh;
    let t = &flesh.template;
    let mut reach = 1.0f32;
    let mut bone = None;
    // a centimeter apart, so the blade can't pass either side of a rib
    let samples = (edge[0].distance(edge[1]) / 0.01).ceil().max(1.0) as usize;
    for (k, piece) in flesh.pieces.iter().enumerate() {
        // what it wears takes its share of the blade first
        let force = force - flesh.cover(k).map_or(0.0, |f| f.cut);
        let Some(body) = ctx.objects.get(piece.object).and_then(|o| o.body).and_then(|b| ctx.world.body(b)) else { continue };
        let lies = |p: Vec3| flesh.to_rest(k, body, p);
        if !flesh.could_meet(piece.segment, &[edge[0], edge[1], swept_to[0], swept_to[1]].map(lies)) {
            continue;
        }
        let parts = &t.bone_parts[piece.segment];
        let round: Vec<(Vec3, f32)> = parts.iter().map(|(form, ..)| form.bounds()).collect();
        let mut near = Vec::new();
        for (digit, back) in carve::bends(flesh, k) {
            let to_rest = |p: Vec3| back.transform_point3(lies(p));
            let on = |p: Vec3| flesh.piece_holds(k, p) && digit.is_none_or(|d| hand::digit(piece.segment, p) == d);
            for i in 0..=samples {
                let f = i as f32 / samples as f32;
                let (a, b) = (to_rest(edge[0].lerp(edge[1], f)), to_rest(swept_to[0].lerp(swept_to[1], f)));
                let length = a.distance(b);
                if length < 1e-6 {
                    continue;
                }
                // only the bones this line of the blade passes through the sphere round can be struck, and a
                // hand's worth of them for every centimeter of a long edge was most of what a cut cost
                near.clear();
                near.extend((0..parts.len()).filter(|&i| {
                    let along = ((round[i].0 - a).dot(b - a) / (length * length)).clamp(0.0, 1.0);
                    a.lerp(b, along).distance(round[i].0) < round[i].1
                }));
                if near.is_empty() {
                    continue;
                }
                // sphere tracing through the bones, stepping on through each one the blade can cut
                let mut s = 0.0;
                while s < reach {
                    let p = a.lerp(b, s);
                    let (d, toughness) = near.iter().map(|&i| (parts[i].0.distance(p), parts[i].1)).min_by(|x, y| x.0.total_cmp(&y.0)).unwrap_or((f32::MAX, 0.0));
                    if d >= 0.0 {
                        s += d.max(0.002) / length;
                    } else if force + flesh.notched(p) < toughness && on(p) && !flesh.spoiled(p) {
                        reach = s;
                        bone = Some(p);
                    } else {
                        s += 0.003 / length;
                    }
                }
            }
        }
    }
    (reach, bone)
}

/// How thick the skin is in the anatomy, m (the renderer's `SKIN_DEPTH`): a cut shallower than this isn't through it.
pub(crate) const SKIN: f32 = 0.0025;

/// What cutting each tissue takes, J per square meter of cut. Flesh is what the engine has always charged for a
/// blade going through someone. Skin is the tough layer, twice that: more, and an ordinary swing across a chest
/// spent itself in the skin. Bone is an ulna giving way to a 15 J chop (RESEARCH.md, Blades) over the square
/// centimeter or so of its section. All but that are estimates.
pub(crate) fn cut_work(tissue: Tissue) -> f32 {
    match tissue {
        Tissue::Skin => 2.0e4,
        Tissue::Fat => 5.0e3,
        Tissue::Tendon | Tissue::Cartilage | Tissue::Disc => 4.0e4,
        Tissue::Bone | Tissue::SpongyBone | Tissue::Tooth => 1.3e5,
        _ => 1.0e4,
    }
}

/// How many times less pushing an edge takes when it's drawn along itself `slice` times as far as it sinks:
/// sqrt(1 + slice²), from pressing and slicing with the same blade (Atkins, Xu and Jeronimidis 2004). A draw of
/// three for one is the third the engine already took a drawn edge to need, and it's taken no further.
pub(crate) fn drawn_ease(slice: f32) -> f32 {
    (1.0 + slice.min(3.0).powi(2)).sqrt()
}

/// How an edge swung from `edge` towards `swept_to` (world) with `energy` J in it fares against whoever's in the
/// way but `by`: how far along that sweep (0 to 1) it first meets skin, how far it gets, and the energy that took.
/// It goes by the skin as it's drawn, not the hulls the solver has, which stand off it. Each half centimeter of
/// edge pays for what it has gone through since it went in (`cut_work`), so the same blow goes deeper on a wrist
/// than across a back, and an edge drawn along itself as it goes pays less (`drawn_ease`).
pub(crate) fn blade_reach(ctx: &Context, edge: [Vec3; 2], swept_to: [Vec3; 2], energy: f32, by: Option<usize>) -> (f32, f32, f32) {
    /// How far apart along the edge, and how far on at a time, m.
    const APART: f32 = 0.005;
    const STEP: f32 = 0.0005;
    let length = edge[0].distance(swept_to[0]).max(edge[1].distance(swept_to[1]));
    let wide = edge[0].distance(edge[1]);
    if length < 1e-5 || wide < 1e-5 {
        return (1.0, 1.0, 0.0);
    }
    let corners = [edge[0], edge[1], swept_to[0], swept_to[1]];
    let mut pieces = Vec::new();
    for (_, human) in ctx.humans.iter().enumerate().filter(|(h, _)| by != Some(*h)) {
        for (k, piece) in human.flesh.pieces.iter().enumerate() {
            let Some(body) = ctx.objects.get(piece.object).and_then(|o| o.body).and_then(|b| ctx.world.body(b)) else { continue };
            if human.flesh.could_meet(piece.segment, &corners.map(|p| human.flesh.to_rest(k, body, p))) {
                pieces.push((&human.flesh, k, body, human.flesh.room_of(piece.segment)));
            }
        }
    }
    if pieces.is_empty() {
        return (1.0, 1.0, 0.0);
    }
    // what's at a point: the tissue it would have to cut, or how far it is from anyone's skin
    let at = |p: Vec3| -> Result<Tissue, f32> {
        let mut clear = f32::MAX;
        for &(flesh, k, body, (low, high)) in &pieces {
            let rest = flesh.to_rest(k, body, p);
            // nowhere near this part, it's at least as far off as the box it's in. The rest of this goes over the whole body, and
            // a sword flung through three people at once took a fifth of a second over parts it was nowhere near
            let off = (low - rest).max(rest - high).max(Vec3::ZERO).length();
            if off > 0.0 {
                clear = clear.min(off * flesh.scale);
                continue;
            }
            let t = &flesh.template;
            let cell = t.cells.at(rest).filter(|&(s, _)| s == flesh.pieces[k].segment);
            let whole = |s: usize, c: usize| flesh.held[s].as_ref().map_or(k == s, |held| !held.gone[c] && held.owner[c] as usize == k);
            // well inside, the cell says what's there. Nearer the skin than a cell can tell, the body's worked out.
            if let Some((s, c)) = cell.filter(|&(s, c)| t.cells.of[s][c].depth > SKIN + crate::cells::CELL) {
                if whole(s, c) {
                    return Ok(t.cells.of[s][c].tissue);
                }
                clear = 0.0;
                continue;
            }
            let depth = t.quick.depth(rest);
            if depth <= 0.0 {
                clear = clear.min(-depth * flesh.scale);
                continue;
            }
            clear = 0.0;
            if cell.map_or_else(|| flesh.piece_holds(k, rest), |(s, c)| whole(s, c)) {
                return Ok(t.quick.tissue_at(rest, depth));
            }
        }
        Err(clear)
    };
    let (steps, lines) = ((length / STEP).ceil() as usize, (wide / APART).ceil() as usize);
    let pace = length / steps as f32;
    let along = (edge[1] - edge[0]) / wide;
    let way = (swept_to[0] + swept_to[1] - edge[0] - edge[1]) * 0.5;
    let sinks = way.reject_from(along).length();
    let ease = drawn_ease(way.dot(along).abs() / sinks.max(1e-4));
    // what a line of the edge cuts in a step is as wide as the edge moves square to itself
    let each = pace * wide / lines as f32 * sinks / way.length().max(1e-4) / ease;
    // the step each line of the edge is in the air until: nothing's worked out on the way there
    let mut until = vec![0; lines];
    let (mut spent, mut met) = (0.0, None);
    // A line of the edge goes its own way through the steps: only the energy, added up step by step and line by
    // line as before, ties them, and a cut through a body is a hundred thousand points. So the lines share the
    // cores a stretch of the sweep at a time, and what's found past where it stops is thrown away. The first stretch
    // is a centimeter and each after it twice the one before: a long sweep handed to the cores a centimeter at a
    // time waited on them fifty times over, and on a busy machine each wait can be as long as a frame.
    let (mut first, mut chunk) = (0, (0.01 / pace).ceil() as usize);
    while first < steps {
        let last = (first + chunk).min(steps);
        let found: Vec<Vec<(usize, Tissue)>> = until
            .par_iter_mut()
            .enumerate()
            .map(|(line, until)| {
                let f = (line as f32 + 0.5) / lines as f32;
                let mut found = Vec::new();
                for step in first..last {
                    if step < *until {
                        continue;
                    }
                    let p = edge[0].lerp(edge[1], f).lerp(swept_to[0].lerp(swept_to[1], f), (step as f32 + 0.5) / steps as f32);
                    match at(p) {
                        Ok(tissue) => found.push((step, tissue)),
                        // half of it at a time: an ellipsoid is nearer than it says
                        Err(clear) => *until = step + 1 + (clear * 0.5 / pace) as usize,
                    }
                }
                found
            })
            .collect();
        let mut next = vec![0; lines];
        for step in first..last {
            for (line, found) in found.iter().enumerate() {
                if let Some(&(_, tissue)) = found.get(next[line]).filter(|f| f.0 == step) {
                    next[line] += 1;
                    met.get_or_insert(step);
                    spent += cut_work(tissue) * each;
                }
            }
            if spent > energy {
                return (met.unwrap_or(step) as f32 / steps as f32, step as f32 / steps as f32, energy);
            }
        }
        (first, chunk) = (last, chunk * 2);
    }
    (met.map_or(1.0, |m| m as f32 / steps as f32), 1.0, spent)
}

/// The share of what a garment takes to cut through that slits it without reaching the skin. Estimate.
const SLITS: f32 = 0.25;

/// Cuts a person with a blade whose edge went from `edge` to `stopped`, moving along `dir` with
/// `force` N·s behind it. Returns whether it left a mark on them.
///
/// It goes through their `pieces` in order. In play it stops once there's no more time for wounds this frame, having made at
/// least one, and says which are still to be gone through.
pub(crate) fn cut(ctx: &mut Context, human: usize, edge: [Vec3; 2], stopped: [Vec3; 2], dir: Vec3, force: f32, pieces: Range<usize>) -> (bool, Option<Range<usize>>) {
    let mut marked = false;
    let (mut hit, mut momentum) = (Vec::<BodyHandle>::new(), 0.0f32);
    let mut left = None;
    for k in pieces.clone() {
        if !hit.is_empty() && ctx.wounds_wait() {
            left = Some(k..pieces.end);
            break;
        }
        let flesh = &ctx.humans[human].flesh;
        let cover = flesh.cover(k);
        // a blow what they wear stops still slits it, once it's a fair share of what it takes
        let slit = cover.is_some_and(|f| force <= f.cut);
        if cover.is_some_and(|f| force < f.cut * SLITS) {
            continue;
        }
        let force = force - cover.map_or(0.0, |f| f.cut);
        let Some(body) = ctx.objects.get(flesh.pieces[k].object).and_then(|o| o.body).and_then(|b| ctx.world.body(b)) else { continue };
        let lies = [edge[0], edge[1], stopped[1], stopped[0]].map(|p| flesh.to_rest(k, body, p));
        let segment = flesh.pieces[k].segment;
        if !flesh.could_meet(segment, &lies) {
            continue;
        }
        let place = body.transform() * Mat4::from_translation(-flesh.pieces[k].origin) * Mat4::from_scale(Vec3::splat(flesh.scale));
        for (digit, back) in carve::bends(flesh, k) {
            let quad = lies.map(|p| back.transform_point3(p));
            let n = (quad[2] - quad[0]).cross(quad[3] - quad[1]).normalize_or_zero();
            if n == Vec3::ZERO {
                continue;
            }
            let seed = ctx.next_seed();
            let flesh = &ctx.humans[human].flesh;
            let carve = Carve::new(flesh, &[k], digit, Shape::Gash { quad, n }, seed);
            if slit {
                ctx.humans[human].flesh.slit(&carve);
                continue;
            }
            let mut touched = flesh.touched(&carve);
            let under = if touched.is_empty() { flesh.sweep_depth(&quad, segment) } else { f32::MAX };
            if under < SKIN * flesh.scale {
                // not through the skin: what's worn over it is slit, and the skin's scratched if the edge got into it
                let flesh = &mut ctx.humans[human].flesh;
                if cover.is_some() && (under > 0.0 || force <= 8.0) {
                    flesh.slit(&carve);
                }
                if under > 0.0 {
                    flesh.scratch(&carve, k);
                    ctx.humans[human].mind.threat = Some(-dir);
                    marked = true;
                }
                continue;
            }
            if touched.is_empty() {
                // through the skin and no further, which is between the cells
                touched.push((quad[2] + quad[3]) * 0.5);
            }
            let at = |p: Vec3| place.transform_point3(back.inverse().transform_point3(p));
            let center = at(touched.iter().sum::<Vec3>() / touched.len() as f32);
            let points: Vec<Vec3> = touched.iter().step_by(touched.len() / 10 + 1).map(|&p| at(p)).collect();
            // the same swing's earlier cut here, if this carries it on
            let before = flesh.carves_in_seg[segment].iter().rev().take(12).find_map(|&i| Some((i, flesh.carves[i].carried_on(&quad, n)?)));
            let whole = before.map(|(i, quad)| (i, Carve::new(flesh, &[k], digit, Shape::Gash { quad, n }, flesh.carves[i].seed as u64)));

            ctx.humans[human].mind.threat = Some(-dir);
            let (carried, wounds) = (whole.is_some(), ctx.humans[human].flesh.carves.len());
            let mut off = carve::open_as(ctx, human, carve, whole, Some(Harm::Cut));
            // nothing sprays from a cut that opened nothing
            if !carried && ctx.humans[human].flesh.carves.len() == wounds {
                continue;
            }
            marked = true;
            if off.is_empty() && digit.is_none() {
                off.extend(tear::weaken(ctx, human, k, n, n.dot(quad[0]), force));
            }
            for at in points {
                ctx.gore.spray(at, dir, 4, 2.0, 0.6);
            }
            ctx.gore.burst(center, 0.25);
            momentum = momentum.max(force * 0.1);
            hit.extend([k].into_iter().chain(off).filter_map(|piece| ctx.objects.get(ctx.humans[human].flesh.pieces[piece].object)?.body).filter(|&b| ctx.world.has_joints(b)));
        }
    }
    push_with_blade(ctx, &hit, dir, momentum);
    tear::loosen(ctx, human);
    (marked, left)
}

/// The blade carries some of its momentum, `carried` N·s, into the pieces it cut that are still held by a joint:
/// as one lump with all they're joined to, so a person's weight takes it, and never up to more than 4 m/s along
/// the blade. Given whole to each piece, and again at every slash, a cut through a person threw each slab at 47
/// m/s. A piece the cut has freed is one the blade has already gone through.
fn push_with_blade(ctx: &mut Context, hit: &[BodyHandle], dir: Vec3, carried: f32) {
    let mut group = hit.to_vec();
    let mut next = 0;
    while let Some(&at) = group.get(next) {
        next += 1;
        for &joint in ctx.world.body_joints(at) {
            let Some(joint) = ctx.world.joint(joint) else { continue };
            for other in [joint.a, joint.b] {
                if !group.contains(&other) {
                    group.push(other);
                }
            }
        }
    }
    let weight: f32 = group.iter().filter_map(|&b| ctx.world.body(b)).map(|b| b.mass()).sum();
    let speed = (carried / weight.max(1e-3)).min(4.0);
    for &handle in hit {
        if let Some(body) = ctx.world.body_mut(handle) {
            let more = speed - body.linear_velocity.dot(dir);
            if more > 0.0 {
                body.apply_impulse(dir * more * body.mass(), body.position);
            }
            body.wake();
        }
    }
}

/// What it takes to part skin with a keen edge pressed straight in, N per mm of edge in contact. Drawn along, it
/// takes a third of that: skin fails at roughly 1 to 2 N/mm sliced and several times more pushed. An estimate.
pub(crate) const SKIN_PRESS: f32 = 3.0;
/// What a garment takes to slit the same way, for each N·s of what it takes to cut (`Fabric::cut`). An estimate.
const CLOTH_PRESS: f32 = 0.15;

/// How deep into skin an edge loaded `per_mm` (N/mm, counted as if pressed straight in) goes under `cover`, m.
/// A keen edge bites at once under a little load, and it deepens slowly with the load until it has gone through
/// the skin (2 mm). After that it goes on two centimeters for each time the load that got through.
pub(crate) fn edge_depth(per_mm: f32, cover: Option<Fabric>) -> f32 {
    const SKIN: f32 = 0.002;
    let r = per_mm / (SKIN_PRESS + cover.map_or(0.0, |f| f.cut * CLOTH_PRESS));
    if r < 0.03 {
        0.0
    } else if r < 1.0 {
        SKIN * r.powf(0.35)
    } else {
        SKIN + 0.02 * (r - 1.0)
    }
}

/// An edge lying on or drawn across a person: it starts at `start` (world) and heads `toward` (a unit vector, into them), with `per_mm` N on each mm of it (see `edge_depth`). It slits what they wear once the load is enough, and
/// opens the skin and what's under it as deep as the load goes, which isn't past a bone. `done` is how deep it has
/// cut here already, or negative if nothing yet, and it does nothing further unless it's a good deal deeper than
/// that. Returns how deep it has cut now.
pub(crate) fn press(ctx: &mut Context, human: usize, start: [Vec3; 2], toward: Vec3, per_mm: f32, done: f32) -> f32 {
    /// How far out the sheet starts, to be past anything worn, m.
    const OUT: f32 = 0.03;
    /// How far down from there the skin is looked for, m.
    const SEARCH: f32 = OUT + 0.06;
    let mut now = done;
    'pieces: for k in 0..ctx.humans[human].flesh.pieces.len() {
        let flesh = &ctx.humans[human].flesh;
        let cover = flesh.cover(k);
        let depth = edge_depth(per_mm, cover);
        if per_mm < cover.map_or(0.0, |f| f.cut * CLOTH_PRESS) || depth < done * 1.3 + 0.0005 {
            continue;
        }
        let Some(body) = ctx.objects.get(flesh.pieces[k].object).and_then(|o| o.body).and_then(|b| ctx.world.body(b)) else { continue };
        // most of them are nowhere near it, and finding how deep it goes in each costs a good while
        let sheet = [start[0] - toward * OUT, start[1] - toward * OUT, start[0] + toward * (SEARCH - OUT), start[1] + toward * (SEARCH - OUT)];
        if !flesh.could_meet(flesh.pieces[k].segment, &sheet.map(|p| flesh.to_rest(k, body, p))) {
            continue;
        }
        let mut top = start.map(|p| p - toward * OUT);
        // each end of the sheet goes down from out in the air to `depth` under the skin as the skin is, which the
        // body the blade collides as only follows roughly: along the edge it's inside the skin in places
        let quick = &flesh.template.quick;
        // an end that's in some other part of them, an arm held against the ribs, is drawn in until it's out of it
        for i in 0..2 {
            let mut drawn = 0;
            while quick.depth(flesh.to_rest(k, body, top[i])) >= 0.0 {
                top[i] = top[i].move_towards(top[1 - i], 0.005);
                drawn += 1;
                if drawn > 20 {
                    continue 'pieces;
                }
            }
        }
        // where it's thinner than that, as deep as there is
        let end = |from: Vec3| {
            let (mut t, mut deepest) = (0.0, (0.0, 0.0));
            while t < SEARCH {
                let in_by = quick.depth(flesh.to_rest(k, body, from + toward * t)) * flesh.scale;
                if in_by >= depth {
                    return Some(from + toward * t);
                }
                if in_by > deepest.1 {
                    deepest = (t, in_by);
                }
                t += 0.0005;
            }
            (deepest.1 > 0.0005).then(|| from + toward * deepest.0)
        };
        let (Some(a), Some(b)) = (end(top[0]), end(top[1])) else { continue };
        let lies = |bottom: [Vec3; 2]| [top[0], top[1], bottom[1], bottom[0]].map(|p| flesh.to_rest(k, body, p));
        if !flesh.could_meet(flesh.pieces[k].segment, &lies([a, b])) {
            continue;
        }
        // a bone stops it short: nothing lying on someone breaks one
        let reach = bone_stop(ctx, human, top, [a, b], per_mm * 0.1).0;
        let depth = depth * reach;
        // the sheet's bottom is a straight line between its ends, which runs deeper under a belly's bulge than at
        // either: the cut is stopped by its depth under the skin instead (`Carve::deep`), and where the body
        // dips between the ends the sheet goes on down as far as that depth lies there
        let dip = end((top[0] + top[1]) * 0.5).map_or(0.0, |middle| (middle - (a + b) * 0.5).dot(toward).max(0.0));
        let bottom = [top[0].lerp(a, reach) + toward * dip, top[1].lerp(b, reach) + toward * dip];
        let (quad, bends) = (lies(bottom), carve::bends(flesh, k));
        now = now.max(depth);
        for (digit, back) in bends {
            let quad = quad.map(|p| back.transform_point3(p));
            let n = (quad[2] - quad[0]).cross(quad[3] - quad[1]).normalize_or_zero();
            if n == Vec3::ZERO {
                continue;
            }
            let seed = ctx.next_seed();
            let mut carve = Carve::new(&ctx.humans[human].flesh, &[k], digit, Shape::Gash { quad, n }, seed);
            carve.deep = depth / ctx.humans[human].flesh.scale;
            if done < 0.0 && cover.is_some() {
                ctx.humans[human].flesh.slit(&carve);
            }
            if depth > 0.0 {
                ctx.humans[human].mind.threat = Some(-toward);
                if depth < SKIN * ctx.humans[human].flesh.scale {
                    ctx.humans[human].flesh.scratch(&carve, k);
                } else {
                    carve::open_as(ctx, human, carve, None, Some(Harm::Cut));
                }
            }
        }
    }
    tear::loosen(ctx, human);
    now
}

/// A blow `overmatch` times what breaks the bone under it, landing at `point` along `dir` (world) on one of a
/// person's pieces, short of smashing it (see `SMASH`). A broken long bone splits the segment across it, and the
/// two halves hang together by the soft tissue round the break: a loose joint with no muscle, the skin bending
/// across it. Other bones break without coming apart. The harder it was, the more of the skin and flesh over
/// the bone it splits open.
pub(crate) fn fracture(ctx: &mut Context, human: usize, object: ObjectId, point: Vec3, dir: Vec3, overmatch: f32) {
    let Some(k) = ctx.humans[human].flesh.pieces.iter().position(|p| p.object == object) else { return };
    let on = piece_at(ctx, human, k, point);
    if !break_at(ctx, human, on, point, dir, overmatch) && overmatch > 2.0 {
        lacerate(ctx, human, k, point, dir, 0.008 + 0.0022 * overmatch);
    }
}

/// Breaks a bone as `fracture` does, or as `break_at_with_twist` does if there's a `twist`, now or when there's time for it: somebody
/// thrown at the floor breaks half a dozen in the same step.
pub(crate) fn break_in_turn(ctx: &mut Context, human: usize, object: ObjectId, point: Vec3, dir: Vec3, overmatch: f32, twist: Option<f32>) {
    let Some(body) = ctx.objects.get(object).and_then(|o| o.body).and_then(|b| ctx.world.body(b)) else { return };
    let blow = Unfinished::Break { object, at: body.to_local(point), along: body.rotation.inverse() * dir, overmatch, twist };
    if ctx.wounds_wait() || ctx.shots_waiting.iter().any(|w| w.0 == human) {
        ctx.shots_waiting.push_back((human, blow));
    } else {
        blow.finish(ctx, human);
    }
}

/// The piece with the flesh at `point` of the world, after piece `k` had it.
pub(crate) fn piece_at(ctx: &Context, human: usize, k: usize, point: Vec3) -> usize {
    let flesh = &ctx.humans[human].flesh;
    let Some(body) = ctx.objects.get(flesh.pieces[k].object).and_then(|o| o.body).and_then(|b| ctx.world.body(b)) else { return k };
    flesh.owner(flesh.to_rest(k, body, point), Some(flesh.pieces[k].segment)).map_or(k, |k| k as usize)
}

/// Whether there's bone within `cover` (m) straight in under the skin at `p` (template frame).
pub(crate) fn bone_within(anatomy: &Bounded, p: Vec3, cover: f32) -> bool {
    let mut at = p;
    for _ in 0..4 {
        at -= carve::way_out(anatomy, at) * -anatomy.depth(at);
    }
    let inward = -carve::way_out(anatomy, at);
    (1..=8).any(|i| {
        let q = at + inward * cover * i as f32 / 8.0;
        is_bone(anatomy.tissue_at(q, anatomy.depth(q)))
    })
}

/// Skin caught between a blow and the bone under it splits, ragged and no deeper than that.
pub(crate) fn lacerate(ctx: &mut Context, human: usize, k: usize, point: Vec3, dir: Vec3, radius: f32) {
    let flesh = &ctx.humans[human].flesh;
    let Some(body) = ctx.objects.get(flesh.pieces[k].object).and_then(|o| o.body).and_then(|b| ctx.world.body(b)) else { return };
    let radius = radius / flesh.scale;
    let anatomy = &flesh.template.quick;
    let (mut at, along) = (flesh.to_rest(k, body, point), body.rotation.inverse() * dir);
    // the hull that was hit isn't quite the skin
    for _ in 0..4 {
        at -= carve::way_out(anatomy, at) * -anatomy.depth(at);
    }
    let seed = ctx.next_seed();
    let carve = Carve::new(&ctx.humans[human].flesh, &[k], None, Shape::Crater { at, out: -along, radius, deep: radius * 0.6 }, seed);
    if ctx.humans[human].flesh.touches(&carve) {
        carve::open(ctx, human, carve, Some(Harm::Bruised));
    }
}

/// Breaks the bone in piece `k` where a blow landed at `point` going `dir` (world), returning whether a long bone split.
pub(crate) fn break_at(ctx: &mut Context, human: usize, k: usize, point: Vec3, dir: Vec3, overmatch: f32) -> bool {
    break_at_with_twist(ctx, human, k, point, dir, overmatch, 0.0)
}

/// The same break with tangential contact motion, which turns a shaft crack oblique around the bone.
pub(crate) fn break_at_with_twist(ctx: &mut Context, human: usize, k: usize, point: Vec3, dir: Vec3, overmatch: f32, twist: f32) -> bool {
    let Some(body) = ctx.humans[human].flesh.pieces.get(k).and_then(|p| ctx.objects.get(p.object)).and_then(|o| o.body).and_then(|b| ctx.world.body(b)) else { return false };
    let flesh = &ctx.humans[human].flesh;
    let rest = flesh.to_rest(k, body, point);
    let along = body.rotation.inverse() * dir;
    break_bone(ctx, human, k, rest, along, overmatch, twist).is_some()
}

/// A blow that breaks a segment's bone at least this many times over smashes it to pieces.
pub(crate) const SMASH: f32 = 15.0;
/// How far either side of a break the skin bends with both halves.
pub(crate) const BREAK_BEND: f32 = 0.05;

/// Breaks the bone of piece `k` nearest `rest` (template frame), hit going `along` (in the piece's
/// space). Returns the new piece if the break split it.
fn break_bone(ctx: &mut Context, human: usize, k: usize, rest: Vec3, along: Vec3, overmatch: f32, twist: f32) -> Option<usize> {
    let template = ctx.humans[human].flesh.template.clone();
    let t = &template;
    let flesh = &ctx.humans[human].flesh;
    let segment = flesh.pieces[k].segment;
    let structures = &t.insides.structures;
    let nearest = t.bone_parts[segment]
        .iter()
        .filter(|(form, _, _)| flesh.piece_holds(k, center_of(form)))
        .min_by(|a, b| a.0.distance(rest).total_cmp(&b.0.distance(rest)))?;
    let time = ctx.time;
    let long = matches!(structures[nearest.2].role, Role::Femur(_) | Role::Tibia(_) | Role::Humerus(_) | Role::Forearm(_));
    let Form::Cone { a, b, .. } = nearest.0 else {
        // a blow to the chest breaks the ribs round where it lands, not just one
        let broken: Vec<usize> = t.bone_parts[segment].iter().filter(|(form, _, s)| *s == nearest.2 || (structures[*s].role == Role::Rib && form.distance(rest) < 0.03)).map(|p| p.2).collect();
        for s in broken {
            ctx.humans[human].injure(s, Harm::Broken, time);
        }
        return None;
    };
    if !long {
        ctx.humans[human].injure(nearest.2, Harm::Broken, time);
        return None;
    }

    // across the shaft where it was hit, leaning a little with the blow, as a transverse or short
    // oblique break does; never right at the ends, which are spongy and crush instead, and never twice the same
    let axis = (b - a).normalize();
    let mut rng = Rng::new(ctx.next_seed());
    let flesh = &ctx.humans[human].flesh;
    let at = a.lerp(b, ((rest - a).dot(axis) / a.distance(b) + rng.range(-0.08, 0.08)).clamp(0.12, 0.88));
    let turn = along.reject_from(axis).normalize_or_zero();
    let n = (axis + turn * rng.range(0.1, 0.5) + axis.cross(turn) * twist.clamp(0.0, 1.0) * 0.7 + rng.unit_vector() * 0.15).normalize();
    let d = n.dot(at);
    // right by an old break there's no shaft left to bend, so it only splinters further
    if ctx.humans[human].links.iter().any(|l| l.segment == segment && (l.face.n.dot(at) - l.face.d).abs() < 0.07) {
        return None;
    }
    let crosses = |form: &Form| matches!(*form, Form::Cone { a, b, .. } if (n.dot(a) - d) * (n.dot(b) - d) < 0.0);
    let broken: Vec<usize> = t.bone_parts[segment].iter().filter(|(form, _, _)| crosses(form) && flesh.piece_holds(k, center_of(form))).map(|p| p.2).collect();
    let femur = matches!(structures[nearest.2].role, Role::Femur(_));
    for s in broken {
        ctx.humans[human].injure(s, Harm::Broken, time);
    }
    if overmatch > 1.45 {
        let flesh = &ctx.humans[human].flesh;
        let out = along.reject_from(n).try_normalize().unwrap_or_else(|| n.any_orthonormal_vector());
        let side = n.cross(out).normalize();
        let half_w = (0.014 + 0.008 * (overmatch - 1.45).clamp(0.0, 2.5)) / flesh.scale;
        let outer = at + out * (0.12 / flesh.scale);
        let inner = at - out * (0.004 / flesh.scale);
        let quad = [outer - side * half_w, outer + side * half_w, inner + side * half_w, inner - side * half_w];
        let gash = Carve::new(flesh, &[k], None, Shape::Gash { quad, n }, rng.next_u64());
        if flesh.touches(&gash) {
            carve::open(ctx, human, gash, Some(Harm::TornApart));
        }
    }
    let (front, face) = tear::split(ctx, human, k, Face::ripped(n, d, rng.next_u64()))?;
    tear::hang(ctx, human, k, front, face);
    // a broken femur bleeds a litre or more into the thigh over the next half hour, a tibia half that
    let flow = if femur { 0.7 } else { 0.25 };
    let space = match structures[nearest.2].role {
        Role::Femur(side) => Some(if side > 0.0 { crate::vitals::BloodSpace::LeftThigh } else { crate::vitals::BloodSpace::RightThigh }),
        _ => None,
    };
    if let Some(space) = space {
        ctx.humans[human].vitals.add_wound_to_space(Bleed { rate: 0.0, speed: 0.0, pulsing: false, duration: 1800.0, flow, tone: 1.0 }, space);
    } else {
        ctx.humans[human].vitals.add_wound(Bleed { rate: 0.0, speed: 0.0, pulsing: false, duration: 1800.0, flow, tone: 1.0 }, Some(nearest.2));
    }
    Some(front)
}

/// Energy (J) the temporary cavity takes per cubic meter it opens: the work of pushing tissue out of
/// the way, set so a 5.56 mm round point first opens about a 3 cm cavity and tumbling about 10 cm
/// (both guesses).
const CAVITY_WORK: f32 = 4.6e6;
/// Lengthwise, a rifle bullet is about 3.3 calibers long.
const BULLET_LENGTH: f32 = 3.3;
const MAX_CHILD_CHANNELS: usize = 12;

fn yaw_amount(round: &Round, depth: f32) -> f32 {
    round.yaw_depth.map_or(0.0, |yaw_depth| ((depth - yaw_depth * 0.8) / (yaw_depth * 0.5)).clamp(0.0, 1.0))
}

fn breaks_up(round: &Round, depth: f32, speed: f32) -> bool {
    yaw_amount(round, depth) >= 1.0 && round.breakup.is_some_and(|breakup| speed >= breakup.speed)
}

/// The first flesh of anyone's but the `but`th's a ray meets within `far`: whose, which of their bodies, and how far along. What they
/// collide with is a smooth shape to each segment with a little room between them, and something as small as a bullet
/// could go through there without touching them.
pub(crate) fn struck(ctx: &Context, from: Vec3, dir: Vec3, far: f32, but: Option<usize>) -> Option<(usize, BodyHandle, f32)> {
    const STEP: f32 = 0.004;
    /// Nothing of a segment is further from the middle of it than this, m.
    const REACH: f32 = 0.36;
    let mut first: Option<(usize, BodyHandle, f32)> = None;
    for (h, human) in ctx.humans.iter().enumerate().filter(|(h, _)| but != Some(*h)) {
        let flesh = &human.flesh;
        let t = &flesh.template;
        for (k, piece) in flesh.pieces.iter().enumerate() {
            let Some((handle, body)) = ctx.objects.get(piece.object).and_then(|o| o.body).and_then(|b| Some((b, ctx.world.body(b)?))) else { continue };
            let to = body.position - from;
            let (along, reach) = (to.dot(dir), REACH * flesh.scale);
            let off = to.length_squared() - along * along;
            if off > reach * reach {
                continue;
            }
            let half = (reach * reach - off).sqrt();
            let (start, end) = ((along - half).max(0.0), (along + half).min(first.map_or(far, |f| f.2)));
            if start >= end {
                continue;
            }
            let bends = carve::bends(flesh, k);
            let mut s = start;
            while s < end {
                let lies = flesh.to_rest(k, body, from + dir * s);
                let met = bends.iter().any(|(digit, back)| {
                    let rest = back.transform_point3(lies);
                    let there = t.cells.at(rest).filter(|c| c.0 == piece.segment && digit.is_none_or(|d| t.cells.of[c.0][c.1].digit == d));
                    there.is_some_and(|(s, c)| flesh.held[s].as_ref().map_or(k == s, |held| held.owner[c] as usize == k && !held.gone[c]))
                });
                if met {
                    first = Some((h, handle, s));
                    break;
                }
                s += STEP;
            }
        }
    }
    first
}

/// A bullet of `caliber` (m) and `mass` (kg) hitting a person at `entry` (world) going `dir` at
/// `speed`: its wound channel through them. Tissue in its path is crushed out to its own radius
/// until it yaws, then out to a few times that as it tumbles and breaks up. The temporary cavity
/// stretched open round the path tears the organs that can't stretch (liver, spleen, kidneys,
/// brain) but not muscle, lung or gut. It loses speed to drag, far more once it's tumbling and
/// going through bone, and if it has any left it leaves through an exit hole bigger than where it
/// went in. Returns where it came out and how fast.
#[allow(clippy::too_many_arguments)]
pub(crate) fn shoot(ctx: &mut Context, human: usize, entry: Vec3, dir: Vec3, speed: f32, round: &Round, caliber: f32, mass: f32) -> Option<ShotWound> {
    const STEP: f32 = 0.003;
    const TISSUE_DENSITY: f32 = 1060.0;
    /// The widest a temporary cavity gets, m: anything further off the path is left alone.
    const WIDEST: f32 = 0.08;
    /// What a bullet has to leave in a head (J) to burst it: rifles do, pistols don't.
    const BURSTS_HEAD: f32 = 700.0;
    /// Shot that lands within this long of each other does it together, s.
    const TOGETHER: f32 = 0.03;
    /// What a shot has to leave in a limb to shred it, J for each kilogram: that throws its flesh out at about 35 m/s. A
    /// guess, set so the .50 takes an arm off wherever it lands and a 7.62x51 mm does if it meets the bone.
    const SHREDS: f32 = 600.0;
    /// About how much of a thigh, shin, foot, upper arm, forearm and hand there is within reach of one shot, kg.
    const LIMB_ROUND: [f32; 6] = [5.0, 1.5, 0.65, 1.05, 0.65, 0.3];
    let seed = ctx.next_seed();
    let template = ctx.humans[human].flesh.template.clone();
    let t = &template;
    let flesh = &ctx.humans[human].flesh;
    let parts = &t.insides.anatomy.parts;
    // whether a round breaks up goes by how fast it struck
    let struck = speed;
    let given = 0.5 * mass * struck * struck;
    let mut speed = speed;
    let mut mass = mass;
    let mut depth = 0.0;
    // its path through each piece, or finger
    let mut runs: Vec<ShotRun> = Vec::new();
    let mut hit: Vec<(usize, Tissue, usize, Vec3)> = Vec::new();
    let mut left_in = [0.0f32; SEGMENTS.len()];
    let mut breakup_done = false;
    let mut child_starts: Vec<(Vec3, Vec3, usize, Option<u8>, Breakup, f32)> = Vec::new();
    // It's traced from a little before where it met them: they collide as the mannequin their balance was tuned on, and
    // a fat belly or a woman's hips stand out of that, so from there it would miss the skin and the fat it went through.
    // Backed off a whole number of steps, it samples the places it always did on anyone the mannequin fits, to within
    // rounding.
    let (mut at, mut exit, mut clear) = (entry - dir * (34.0 * STEP), None, 0.0);
    let mut inside = false;
    let bends: Vec<_> = (0..flesh.pieces.len()).map(|k| carve::bends(flesh, k)).collect();
    // this much further from a piece's middle than what it collides as reaches, it can't be in it: nobody stands out of that by more, m
    const STANDS_OUT: f32 = 0.12;
    let bodies: Vec<Option<(&Body, f32)>> = flesh.pieces.iter().map(|p| ctx.objects.get(p.object)?.body.and_then(|b| ctx.world.body(b)).map(|b| (b, (b.reach() + STANDS_OUT).powi(2)))).collect();
    let mut nearby = Nearby::new(parts, WIDEST);
    while speed > 30.0 && clear < 0.25 && at.distance(entry) < 1.5 {
        let here = flesh.pieces.iter().enumerate().find_map(|(k, piece)| {
            let (body, _) = bodies[k].filter(|(body, far)| body.position.distance_squared(at) < *far)?;
            let (lies, along) = (flesh.to_rest(k, body, at), body.rotation.inverse() * dir);
            bends[k].iter().find_map(|(digit, back)| {
                let rest = back.transform_point3(lies);
                let (s, cell) = t.cells.near(rest, |s, _| s == piece.segment)?;
                let there = flesh.held[s].as_ref().map_or(k == s, |held| held.owner[cell] as usize == k && !held.gone[cell]);
                let on = there && digit.is_none_or(|d| t.cells.of[s][cell].digit == d) && t.quick.depth(rest) > 0.0;
                on.then(|| (k, *digit, rest, back.transform_vector3(along)))
            })
        });
        let tumbling = yaw_amount(round, depth);
        let crushed = caliber * 0.5 * (1.0 + 2.0 * tumbling);
        if inside && here.is_none() {
            exit = Some(at);
        }
        at += dir * STEP;
        inside = here.is_some();
        let Some((k, digit, rest, along)) = here else {
            clear += STEP;
            continue;
        };
        exit = None;
        clear = 0.0;

        // drag in tissue, ½ρ·Cd·A·v², point first (Cd 0.3 on its cross-section) or side on (Cd 0.9
        // on its length times its width); bone takes a few times more
        let front_on = std::f32::consts::PI * (caliber * 0.5).powi(2);
        let side_on = caliber * caliber * round.length.max(BULLET_LENGTH);
        let near = nearby.at(rest, crushed / flesh.scale);
        let in_bone = near.iter().any(|&(i, gap)| gap < 0.0 && is_bone(parts[i].1));
        // Estimate: a soft lead round's frontal area grows about 80% when it flattens on bone.
        let flattened = in_bone && round.flatten_on_bone;
        let area = (front_on * (1.0 - tumbling) + side_on * tumbling) * if flattened { 1.8 } else { 1.0 };
        let drag = 0.5 * TISSUE_DENSITY * (0.3 + 0.6 * tumbling) * area * speed * speed * if in_bone { 3.0 } else { 1.0 };
        let spent = drag * STEP;
        let cavity = (drag / (std::f32::consts::PI * CAVITY_WORK)).sqrt();
        for (i, gap) in near {
            let tissue = parts[i].1;
            if gap * flesh.scale < crushed || (cant_stretch(tissue) && gap * flesh.scale < cavity) {
                hit.push((t.insides.owners[i], tissue, k, rest));
            }
        }
        left_in[flesh.pieces[k].segment] += spent;
        // skin and muscle stretch out of its way and close up again behind it, so the hole's a bit under its size
        // until it tumbles
        let radius = (crushed * 0.9).max(0.003) / flesh.scale;
        match runs.last_mut().filter(|r| r.k == k && r.digit == digit && r.path.last().is_some_and(|p| p.0.distance(rest) < 0.02)) {
            Some(run) => {
                run.path.push((rest, radius));
                run.cavities.push(cavity);
                run.yaws.push(tumbling);
                run.cavity = cavity;
                if cavity > run.widest.1 {
                    run.widest = (rest, cavity);
                }
            }
            None => runs.push(ShotRun { k, digit, along, path: vec![(rest, radius)], cavities: vec![cavity], yaws: vec![tumbling], cavity, widest: (rest, cavity) }),
        }
        if !breakup_done && breaks_up(round, depth, struck) {
            if let Some(breakup) = round.breakup {
                breakup_done = true;
                child_starts.push((rest, along, k, digit, breakup, speed));
                // the base goes on as fast, lighter
                mass *= 1.0 - breakup.front_mass;
                if let Some(run) = runs.last_mut() {
                    // Estimate: the base and fragments make the exit cavity 35% wider.
                    run.cavity *= 1.35;
                    run.widest.1 *= 1.35;
                }
            }
        }
        speed = (speed * speed - 2.0 * spent / mass).max(0.0).sqrt();
        depth += STEP;
    }
    let mut children = Vec::new();
    for (start, along, k, digit, breakup, then) in child_starts.drain(..) {
        let mut nearby = Nearby::new(parts, WIDEST);
        nearby.at(start, 0.0);
        let count = breakup.count.min(MAX_CHILD_CHANNELS.saturating_sub(children.len()));
        for i in 0..count {
            if let Some(child) = child_run(t, flesh, nearby.clone(), &mut hit, k, digit, start, along, caliber * 0.7, then * 0.75, breakup.range, breakup.spread, seed ^ ((i as u64 + 1) << 40)) {
                children.push(child);
            }
        }
    }
    let child_count = children.len();
    runs.extend(children);
    let time = ctx.time;
    ctx.humans[human].mind.threat = Some(-dir);
    // each structure once, where it was first hit
    let mut seen = HashSet::default();
    hit.retain(|h| seen.insert(h.0));
    let mut shard_starts = Vec::new();
    for &(structure, _, k, rest) in &hit {
        if !matches!(t.insides.structures[structure].role, Role::Femur(_) | Role::Tibia(_) | Role::Humerus(_) | Role::Forearm(_)) {
            continue;
        }
        let along = runs.iter().find(|r| r.k == k).map_or(Vec3::Z, |r| r.along);
        let flesh = &ctx.humans[human].flesh;
        let on = flesh.owner(rest, Some(flesh.pieces[k].segment)).map_or(k, |k| k as usize);
        if break_bone(ctx, human, on, rest, along, 1.0, 0.0).is_some() {
            shard_starts.push((rest, along, on));
        }
    }
    // Estimates: six shards, 45% caliber and speed, 45 mm range and a 0.55 rad cone show a break without a cloud.
    for (i, (start, along, k)) in shard_starts.into_iter().enumerate().take(MAX_CHILD_CHANNELS.saturating_sub(child_count).min(6)) {
        let flesh = &ctx.humans[human].flesh;
        if let Some(shard) = child_run(t, flesh, Nearby::new(parts, WIDEST), &mut hit, k, None, start, along, caliber * 0.45, speed * 0.45, 0.045, 0.55, seed ^ ((i as u64 + 1) << 48)) {
            runs.push(shard);
        }
    }
    // with what the shards cut, still each once
    let mut seen = HashSet::default();
    hit.retain(|h| seen.insert(h.0));
    for &(structure, ..) in &hit {
        ctx.humans[human].injure(structure, Harm::Shot, time);
    }

    // the hole it crushed, out through the skin at whichever ends it got to it, and blood thrown out of those
    let mut holes: Vec<(usize, Vec3, Vec3)> = Vec::new();
    let mut left_body = true;
    // in play all that's done here is what's seen and felt of it. What each hole goes through takes longer than a frame has, so
    // it's worked out beside the game, and they're opened over the next few frames
    let (waits, blow) = (ctx.can_wait(), dir * (3.0 + speed * 0.012));
    let mut bores: Vec<Bore> = Vec::new();
    let mut theirs = Theirs::default();
    let mut open = ctx.humans[human].flesh.carves.len();
    for (i, run) in runs.iter().enumerate() {
        let segment = ctx.humans[human].flesh.pieces[run.k].segment;
        let (first, last) = (run.path[0], run.path[run.path.len() - 1]);
        let (shapes, enters, leaves) = shot_shapes(&ctx.humans[human].flesh.template, run, segment, i + 1 < runs.len(), exit.is_some(), ctx.humans[human].flesh.scale, left_body);
        left_body = leaves;
        let mut muscle = [[0.0f32; 2]; SEGMENTS.len()];
        let mut opened = [false; SEGMENTS.len()];
        opened[segment] = true;
        // A run is the piece the path was first found in, but the bullet crushes everything along it: where it runs
        // near where two segments meet, the other's flesh is holed too, the same hole carried into its frame (not
        // from a finger bent some other way).
        let flesh = &ctx.humans[human].flesh;
        let frame = |k: usize| {
            let body = ctx.objects.get(flesh.pieces[k].object)?.body.and_then(|b| ctx.world.body(b))?;
            Some(body.transform() * Mat4::from_translation(-flesh.pieces[k].origin) * Mat4::from_scale(Vec3::splat(flesh.scale)))
        };
        // The skin over a seam is drawn bent between the pieces either side, and a hole carried into each by that piece's
        // own pose came out a quarter of a millimetre off the other's in a standing chest: the two cut the skin where it
        // was shared at different places, so the hole stepped and cracked where the seam crossed it. Every piece the skin
        // where it went in or out goes with takes it as that skin is drawn, and any other piece by its own pose.
        let places: Option<Vec<Mat4>> = (0..flesh.pieces.len()).map(frame).collect();
        let skin = [(enters, first.0), (leaves, last.0)].into_iter().find(|hole| hole.0).and_then(|(_, at)| {
            let near = flesh.nearest_skin(at)?;
            let goes_with: Vec<u32> = near.blend.shares(near.piece).map(|share| share.0).collect();
            let places = places.as_ref().filter(|places| goes_with.iter().all(|&k| (k as usize) < places.len()))?;
            Some((goes_with, near.blend.mixed(near.piece as usize, places)))
        });
        let copies: Vec<(usize, Mat4)> = match (run.digit, frame(run.k)) {
            (None, Some(from)) => (0..flesh.pieces.len()).filter(|&k| k == run.k || flesh.pieces[k].segment != segment).filter_map(|k| match &skin {
                Some((goes_with, drawn)) if goes_with.contains(&(k as u32)) && goes_with.contains(&(run.k as u32)) => Some((k, drawn.inverse() * from)),
                _ if k == run.k => Some((k, Mat4::IDENTITY)),
                _ => Some((k, frame(k)?.inverse() * from)),
            }).collect(),
            _ => vec![(run.k, Mat4::IDENTITY)],
        };
        for shape in shapes {
            // the same seed, so it's one ragged hole either side of the seam
            let bore = Bore { run: i, digit: run.digit, copies: copies.clone(), shape, seed: ctx.next_seed(), blow };
            if waits {
                bores.push(bore);
                continue;
            }
            for &(k, to) in &copies {
                let flesh = &ctx.humans[human].flesh;
                let s = flesh.pieces[k].segment;
                if flesh.carves.len() != std::mem::replace(&mut open, flesh.carves.len()) {
                    theirs.clear();
                }
                if let Some((carve, [front, back])) = bore.through(flesh, &mut theirs, k, to) {
                    muscle[s] = [muscle[s][0].max(front), muscle[s][1].max(back)];
                    opened[s] = true;
                    carve::open(ctx, human, carve, None);
                }
            }
        }
        for s in (0..SEGMENTS.len()).filter(|&s| opened[s]) {
            if !waits {
                ctx.humans[human].damage_muscle(s, muscle[s][0], muscle[s][1], Harm::Shot, time);
            }
            let skin = ctx.humans[human].flesh.template.skin_of(s);
            ctx.humans[human].injure(skin, Harm::Shot, time);
        }
        for (on, rest, out) in [(enters, first.0, -run.along), (leaves, last.0, run.along)] {
            if !on {
                continue;
            }
            holes.push((segment, rest, out));
            ctx.humans[human].flesh.shot_holes.push((segment, rest, out));
            let Some(point) = carve::place(ctx, human, rest, segment) else { continue };
            if out == run.along {
                ctx.gore.spray(point, dir, 24, 2.0 + speed.min(300.0) * 0.01, 0.4);
                ctx.gore.spatter(point, dir, given);
                ctx.gore.mist(point, dir, 6);
            } else {
                ctx.gore.spray(point, -dir, 8, 2.5, 0.6);
                ctx.gore.spatter(point, -dir, given * 0.08);
            }
        }
    }

    // vessels and organs bleed out of the nearer hole in the same segment, cut muscle once
    let mut muscle_bled = false;
    for &(structure, tissue, k, rest) in &hit {
        let segment = ctx.humans[human].flesh.pieces[k].segment;
        let nearest = holes.iter().filter(|h| h.0 == segment).min_by(|a, b| a.1.distance(rest).total_cmp(&b.1.distance(rest)));
        let Some(&(_, at, out)) = nearest else { continue };
        let bleed = match t.insides.vessels.iter().find(|v| v.structure == structure) {
            // a round goes clean through anything narrower than itself and holes the side of anything wider
            Some(vessel) => Some(Bleed::vessel(vessel.radius, vessel.arterial, vessel.radius < 0.0045)),
            None if tissue == Tissue::Muscle && muscle_bled => None,
            None => {
                muscle_bled |= tissue == Tissue::Muscle;
                organ_bleed(tissue)
            }
        };
        let Some(bleed) = bleed else { continue };
        ctx.humans[human].vitals.add_wound(bleed, Some(structure));
        carve::bleed_from(ctx, human, at, out, segment, bleed);
    }
    // And a skull full of brain, which can't give, bursts. Muscle stretches round a shot and closes up behind it, but a limb
    // left more than so much for each kilo of it round there is thrown apart faster than it can stretch, and goes to rags.
    for segment in 3..SEGMENTS.len() {
        let before = ctx.humans[human].flesh.left_in[segment];
        let left = left_in[segment] + if time - before.1 < TOGETHER { before.0 } else { 0.0 };
        if left_in[segment] == 0.0 {
            continue;
        }
        ctx.humans[human].flesh.left_in[segment] = (left, time);
        let (bursts, hardest) = if segment == 3 { (BURSTS_HEAD, 5.0) } else { (SHREDS * LIMB_ROUND[(segment - 4) % 6], 6.0) };
        if left < bursts {
            continue;
        }
        let Some(run) = runs.iter().filter(|r| ctx.humans[human].flesh.pieces[r.k].segment == segment).max_by_key(|r| r.path.len()) else { continue };
        let (k, at) = (run.k, run.path[run.path.len() * 2 / 3].0);
        if let Some(at) = carve::place(ctx, human, at, segment) {
            let object = ctx.humans[human].flesh.pieces[k].object;
            ctx.queue_smash(human, object, at, dir, (left / bursts * 2.0).min(hardest), None);
            // it has gone: the rest of the shot goes into what's left
            ctx.humans[human].flesh.left_in[segment] = (0.0, 0.0);
        }
    }
    if waits {
        let flesh = &ctx.humans[human].flesh;
        let mut body = Flesh::bare(flesh.template.clone(), flesh.mesh, flesh.walls_object, flesh.scale, flesh.pieces.clone(), flesh.looks);
        body.held = flesh.held.clone();
        let holes = soon(move || {
            let mut theirs = Theirs::default();
            let through = |bore: Bore| bore.copies.iter().filter_map(|&(k, to)| Some((bore.run, bore.through(&body, &mut theirs, k, to)?))).collect::<Vec<_>>();
            bores.into_iter().flat_map(through).collect()
        });
        ctx.shots_waiting.push_back((human, Unfinished::Bored(holes)));
    }
    for run in runs.iter().filter(|run| run.digit.is_none()) {
        for &(at, _) in run.path.iter().step_by(15) {
            let left = Unfinished::Weaken { at, force: mass * speed };
            if ctx.wounds_wait() || ctx.shots_waiting.iter().any(|w| w.0 == human) {
                ctx.shots_waiting.push_back((human, left));
            } else {
                left.finish(ctx, human);
            }
        }
    }
    if ctx.shots_waiting.iter().any(|w| w.0 == human) {
        ctx.shots_waiting.push_back((human, Unfinished::Loosen));
    } else {
        tear::loosen(ctx, human);
    }
    let channels = runs
        .iter()
        .flat_map(|run| {
            let segment = ctx.humans[human].flesh.pieces[run.k].segment;
            let mut channels: Vec<ShotChannel> = Vec::new();
            for (i, &(rest, radius)) in run.path.iter().enumerate() {
                let tissue = t.quick.tissue_at(rest, t.quick.depth(rest));
                let point = ChannelPoint {
                    rest,
                    tissue,
                    permanent: radius * 2.0 * ctx.humans[human].flesh.scale,
                    temporary: run.cavities[i],
                    yaw: run.yaws[i],
                    neck: caliber * (1.0 + 2.0 * run.yaws[i]),
                };
                match channels.last_mut().filter(|channel| channel.tissue == tissue) {
                    Some(channel) => channel.path.push(point),
                    None => channels.push(ShotChannel { human, segment, tissue, path: vec![point] }),
                }
            }
            channels
        })
        .collect();
    Some(ShotWound { exit: exit.map(|at| (at, speed)), channels })
}

/// Holes a charge of shot has just made close together, going in or coming out, are one ragged hole: what was left between
/// them tears. Across a room that's the middle of the pattern, and close to, nearly all of it.
pub(crate) fn tear_between(ctx: &mut Context, human: usize) {
    /// How near each other they have to be, and how much further out than the holes themselves it tears, m.
    const NEAR: f32 = 0.03;
    const PAST: f32 = 0.007;
    let mut holes = std::mem::take(&mut ctx.humans[human].flesh.shot_holes);
    while holes.len() > 2 {
        let together = |i: usize, j: usize| holes[i].0 == holes[j].0 && holes[i].2.dot(holes[j].2) > 0.0 && holes[i].1.distance(holes[j].1) < NEAR;
        let its = |i: usize| (0..holes.len()).filter(|&j| together(i, j)).collect::<Vec<_>>();
        let Some(most) = (0..holes.len()).map(its).max_by_key(|its| its.len()).filter(|its| its.len() > 2) else { return };
        let (segment, _, out) = holes[most[0]];
        let at = most.iter().map(|&j| holes[j].1).sum::<Vec3>() / most.len() as f32;
        let radius = most.iter().map(|&j| holes[j].1.distance(at)).sum::<f32>() / most.len() as f32 + PAST;
        for j in most.into_iter().rev() {
            holes.remove(j);
        }
        let flesh = &ctx.humans[human].flesh;
        let Some(k) = flesh.owner(at, Some(segment)) else { continue };
        let seed = ctx.next_seed();
        let mut carve = Carve::new(&ctx.humans[human].flesh, &[k as usize], None, Shape::Crater { at, out, radius, deep: radius * 1.2 }, seed);
        let turned = ctx.objects.get(ctx.humans[human].flesh.pieces[k as usize].object).and_then(|o| ctx.world.body(o.body?)).map(|b| b.rotation * out);
        carve.blow = turned.unwrap_or(Vec3::Y) * 2.5;
        if ctx.humans[human].flesh.touches(&carve) {
            carve::open(ctx, human, carve, Some(Harm::Shot));
        }
    }
}

/// Whether something going by tears a tissue without touching it, by how fast it's pushed aside.
fn cant_stretch(tissue: Tissue) -> bool {
    matches!(tissue, Tissue::Liver | Tissue::Spleen | Tissue::Kidney | Tissue::Brain)
}

/// The parts of a body near something going through it. There are most of a thousand, and it asks every few millimetres, so
/// those worth measuring are only looked out again when it's gone a little way.
#[derive(Clone)]
struct Nearby<'a> {
    parts: &'a [(Form, Tissue)],
    /// How near is near, m.
    gap: f32,
    from: Vec3,
    some: Vec<usize>,
}

impl<'a> Nearby<'a> {
    fn new(parts: &'a [(Form, Tissue)], gap: f32) -> Nearby<'a> {
        Nearby { parts, gap, from: Vec3::INFINITY, some: Vec::new() }
    }

    /// Each that's near `p`, and how far off it is. One that can stretch is only near within `touch` of it.
    fn at(&mut self, p: Vec3, touch: f32) -> Vec<(usize, f32)> {
        const GOES: f32 = 0.03;
        if self.from.distance(p) >= GOES {
            self.from = p;
            self.some = (0..self.parts.len()).filter(|&i| self.parts[i].0.at_least(p, GOES) < self.gap).collect();
        }
        let near = |&i: &usize| if cant_stretch(self.parts[i].1) { self.gap } else { self.gap.min(touch + 1e-4) };
        self.some.iter().filter(|i| self.parts[**i].0.at_least(p, 0.0) < near(i)).map(|&i| (i, self.parts[i].0.distance(p))).filter(|&(_, gap)| gap < self.gap).collect()
    }
}

/// A few millimetres of a fragment or bone shard, kept in the same piece's template frame as the
/// main path so it carves muscle and follows the body too.
// Estimates: a child keeps 35% of its temporary cavity as a permanent tear and stops within the profile range.
#[allow(clippy::too_many_arguments)]
fn child_run(t: &Template, flesh: &Flesh, mut nearby: Nearby, hit: &mut Vec<(usize, Tissue, usize, Vec3)>, k: usize, digit: Option<u8>, start: Vec3, along: Vec3, caliber: f32, speed: f32, range: f32, spread: f32, seed: u64) -> Option<ShotRun> {
    const STEP: f32 = 0.003;
    let mut rng = Rng::new(seed);
    let way = rng.cone(along.normalize_or(Vec3::Z), spread).normalize_or(Vec3::Z);
    let mut path = Vec::new();
    let mut cavities = Vec::new();
    let mut yaws = Vec::new();
    let mut widest = (start, 0.0);
    let steps = ((range / STEP).ceil() as usize).min(20);
    let parts = nearby.parts;
    for i in 0..=steps {
        let rest = start + way * (i as f32 * STEP);
        if t.quick.depth(rest) <= 0.0 {
            break;
        }
        let Some((segment, cell)) = t.cells.near(rest, |s, _| s == flesh.pieces[k].segment) else { break };
        let there = flesh.held[segment].as_ref().map_or(k == segment, |held| held.owner[cell] as usize == k && !held.gone[cell]);
        if !there || digit.is_some_and(|d| t.cells.of[segment][cell].digit != d) {
            break;
        }
        let area = std::f32::consts::PI * (caliber * 0.5).powi(2);
        let opens = |in_bone: bool| {
            let drag = 0.5 * 1060.0 * area * speed * speed * if in_bone { 3.0 } else { 1.0 };
            (drag / (std::f32::consts::PI * CAVITY_WORK)).sqrt()
        };
        let crushed = caliber * 0.5;
        let near = nearby.at(rest, crushed.max(opens(true) * 0.45) / flesh.scale);
        let cavity = opens(near.iter().any(|&(i, gap)| gap < 0.0 && is_bone(parts[i].1)));
        let radius = (crushed * 0.9).max(cavity * 0.35).max(0.002) / flesh.scale;
        for (i, gap) in near {
            if gap * flesh.scale < crushed || gap * flesh.scale < cavity * 0.45 {
                hit.push((t.insides.owners[i], parts[i].1, k, rest));
            }
        }
        path.push((rest, radius));
        cavities.push(cavity);
        yaws.push(1.0);
        if cavity > widest.1 {
            widest = (rest, cavity);
        }
    }
    (path.len() > 1).then_some(ShotRun { k, digit, along: way, path, cavities, yaws, cavity: widest.1, widest })
}

/// A bullet's path through one piece of someone, or one finger of it: points along it and how far round each is
/// crushed, and how wide the cavity was at the end.
struct ShotRun {
    k: usize,
    digit: Option<u8>,
    along: Vec3,
    path: Vec<(Vec3, f32)>,
    cavities: Vec<f32>,
    yaws: Vec<f32>,
    cavity: f32,
    /// Where it was widest, and how wide.
    widest: (Vec3, f32),
}

/// What a shot has yet to do to whoever it went through, or a fall to whoever fell. All of it at once was a tenth of a second
/// of one frame.
pub(crate) enum Unfinished {
    /// A blow on one of their pieces that breaks the bone under it: where and which way in that piece's own space, how many
    /// times over, what twist there was in it, and whether it can split the skin as well (see `fracture`).
    Break { object: ObjectId, at: Vec3, along: Vec3, overmatch: f32, twist: Option<f32> },
    Open(Box<Carve>),
    /// What each hole of a shot went through, by which of its runs it's on.
    Bored(Later<Vec<(usize, Hole)>>),
    /// Seeing whether what's left of a limb where it went still holds with that behind it, N·s.
    Weaken { at: Vec3, force: f32 },
    Loosen,
}

impl Unfinished {
    /// Whether what it takes is still being worked out.
    pub(crate) fn is_coming(&self) -> bool {
        matches!(self, Unfinished::Bored(holes) if holes.get().is_none())
    }

    pub(crate) fn finish(self, ctx: &mut Context, h: usize) {
        if ctx.humans.get(h).is_none_or(|human| human.gone) {
            return;
        }
        match self {
            Unfinished::Break { object, at, along, overmatch, twist } => {
                let Some(k) = ctx.humans[h].flesh.pieces.iter().position(|p| p.object == object) else { return };
                let Some(body) = ctx.objects.get(object).and_then(|o| o.body).and_then(|b| ctx.world.body(b)) else { return };
                let (point, dir) = (body.to_world(at), body.rotation * along);
                match twist {
                    Some(twist) => drop(break_at_with_twist(ctx, h, k, point, dir, overmatch, twist)),
                    None => fracture(ctx, h, object, point, dir, overmatch),
                }
                ctx.wounds_done += 1;
            }
            Unfinished::Open(carve) => {
                carve::open(ctx, h, *carve, None);
            }
            Unfinished::Bored(holes) => {
                holes.wait();
                let Ok(holes) = holes.take() else { return };
                let time = ctx.time;
                for of_run in holes.chunk_by(|a, b| a.0 == b.0) {
                    for s in 0..SEGMENTS.len() {
                        let cut = of_run.iter().filter(|(_, (carve, _))| carve.segment == s).map(|(_, (_, cut))| *cut).reduce(|a, b| [a[0].max(b[0]), a[1].max(b[1])]);
                        let Some([front, back]) = cut else { continue };
                        ctx.humans[h].damage_muscle(s, front, back, Harm::Shot, time);
                        let skin = ctx.humans[h].flesh.template.skin_of(s);
                        ctx.humans[h].injure(skin, Harm::Shot, time);
                    }
                }
                // before anything else that's waiting for them
                for (_, (carve, _)) in holes.into_iter().rev() {
                    ctx.shots_waiting.push_front((h, Unfinished::Open(Box::new(carve))));
                }
            }
            Unfinished::Weaken { at, force } => {
                let Some(k) = ctx.humans[h].flesh.piece_holding(at) else { return };
                let n = tear::runs(ctx.humans[h].flesh.pieces[k].segment);
                tear::weaken(ctx, h, k, n, n.dot(at), force);
                ctx.wounds_done += 1;
            }
            Unfinished::Loosen => tear::loosen(ctx, h),
        }
    }
}

/// Whose the cells of each piece something goes through are, or of one finger of it: the same for every hole there, till one of
/// them's opened.
type Theirs = HashMap<(usize, Option<u8>), carve::Among>;

/// What one hole of a shot goes through: its carve, and how much of the muscle there it cut, in front and behind.
type Hole = (Carve, [f32; 2]);

/// A hole a shot made on one of its runs, as it is in the piece that's in, and where to carry it to in each piece it might go
/// through.
struct Bore {
    run: usize,
    digit: Option<u8>,
    copies: Vec<(usize, Mat4)>,
    shape: Shape,
    seed: u64,
    blow: Vec3,
}

impl Bore {
    /// What it goes through of piece `k`, carried there by `to`, if anything.
    fn through(&self, flesh: &Flesh, theirs: &mut Theirs, k: usize, to: Mat4) -> Option<Hole> {
        let shape = match &self.shape {
            Shape::Tunnel { path } => Shape::Tunnel { path: path.iter().map(|&(p, r)| (to.transform_point3(p), r)).collect() },
            Shape::Crater { at, out, radius, deep } => Shape::Crater { at: to.transform_point3(*at), out: to.transform_vector3(*out), radius: *radius, deep: *deep },
            other => other.clone(),
        };
        let among = theirs.entry((k, self.digit)).or_insert_with(|| Carve::among(flesh, &[k], self.digit)).clone();
        let mut carve = Carve::through(flesh, &[k], among, shape, self.seed);
        if let Shape::Crater { .. } = &carve.shape {
            // what it blew out goes on after it
            carve.blow = self.blow;
        }
        flesh.touches(&carve).then(|| {
            let muscle = carve::muscle_cut(&carve);
            (carve, muscle)
        })
    }
}

pub(crate) struct ShotWound {
    pub(crate) exit: Option<(Vec3, f32)>,
    pub(crate) channels: Vec<ShotChannel>,
}

/// The wound tunnel and any exit/cavity craters for one segment run of a gunshot.
fn shot_shapes(template: &Template, run: &ShotRun, segment: usize, has_next: bool, exited_body: bool, scale: f32, left_body: bool) -> (Vec<Shape>, bool, bool) {
    let anatomy = &template.insides.anatomy;
    let (first, last) = (run.path[0], run.path[run.path.len() - 1]);
    let under_skin = |p: Vec3| anatomy.depth(p) < 0.005;
    let entry_at = left_body
        .then(|| (0..=10).map(|s| first.0 - run.along * (s as f32 * 0.002)).find(|&p| anatomy.depth(p) <= 0.004))
        .flatten();
    let enters = entry_at.is_some();
    let exits_to_air = anatomy.depth(last.0 + run.along * 0.008) <= 0.0;
    let leaves = under_skin(last.0) && ((has_next && exits_to_air) || (!has_next && exited_body));
    // thinned out: a hole this size doesn't change in a few millimeters
    let mut path: Vec<(Vec3, f32)> = run.path.iter().copied().step_by(4).chain([last]).collect();
    if let Some(entry_point) = entry_at {
        path.insert(0, (entry_point - run.along * 0.008, first.1));
    }
    path.push((last.0 + run.along * if leaves { 0.008 } else { 0.0 }, last.1 * 1.3));
    let mut shapes = vec![Shape::Tunnel { path }];
    if leaves {
        // the skin splits open over the cavity still stretching under it
        let radius = (last.1 * 1.6).max(run.cavity * 0.4).clamp(0.005, 0.07) / scale;
        shapes.push(Shape::Crater { at: last.0, out: run.along, radius, deep: radius * 1.1 });
    }
    // a limb stretches round a cavity and closes up again, unless it's thinner than that and goes to rags
    let (at, wide) = run.widest;
    let half = first.0.distance(last.0) * 0.5;
    if segment >= 4 && wide > 0.018 && wide > half * scale * 0.8 {
        let radius = wide * 0.8 / scale;
        shapes.push(Shape::Crater { at: at + run.along * half * 0.3, out: run.along, radius, deep: radius.max(half * 0.9) });
    }
    (shapes, enters, leaves)
}

/// Blood that landed on people since last time soaks into their skin, and what wells out of them runs down it. Says whether
/// any of their skin has been stained, and what the clock of the blood on it says.
pub(crate) fn soak(humans: &mut [Human], gore: &mut Gore, objects: &Arena<Object>, world: &World, time: f32, dt: f32) -> (bool, f32) {
    let mut any = false;
    let stains = gore.take_stains();
    if !stains.is_empty() {
        let mut by_body: HashMap<BodyHandle, (usize, usize)> = HashMap::default();
        for (h, human) in humans.iter().enumerate() {
            for (k, p) in human.flesh.pieces.iter().enumerate() {
                if let Some(b) = objects.get(p.object).and_then(|o| o.body) {
                    by_body.insert(b, (h, k));
                }
            }
        }
        let mut on: Vec<Vec<(usize, Vec3, f32, f32)>> = vec![Vec::new(); humans.len()];
        for (body, local, radius, volume) in stains {
            if let Some(&(h, k)) = by_body.get(&body) {
                on[h].push((k, local, radius, volume));
            }
        }
        // it's hardly ever more than one or two of them, and waking the other threads takes longer than those do
        let stained: Vec<_> = humans.iter_mut().zip(on).filter(|(_, on)| !on.is_empty()).collect();
        any |= stained
            .into_par_iter()
            .map(|(human, on)| {
                let flesh = &mut human.flesh;
                for (k, local, radius, volume) in on {
                    let point = (flesh.pieces[k].origin + local) / flesh.scale;
                    flesh.splash(k, point, radius, volume * 1e6);
                }
                flesh.stained
            })
            .reduce(|| false, |a, b| a | b);
    }
    let clock = gore.film_clock(time);
    if clock.rewound {
        humans.iter_mut().for_each(|h| h.flesh.film.rewind());
    }
    let body = |piece: &Piece| objects.get(piece.object).and_then(|o| o.body).and_then(|b| world.body(b));
    let stains: Vec<_> = humans.par_iter_mut().map(|human| {
        let flesh = &mut human.flesh;
        flesh.film.now = clock.tick;
        flesh.dry_blood(dt);
        flesh.film.drain(dt);
        if flesh.wells.is_empty() && flesh.runs.is_empty() && flesh.fresh.is_empty() {
            return (flesh.stained, Vec::new());
        }
        let down: Vec<_> = flesh.pieces.iter().map(|p| body(p).map(|b| b.rotation.inverse() * Vec3::NEG_Y)).collect();
        let drips = flesh.trickle(&down, human.vitals.bleed_scale(), dt).into_iter().filter_map(|(at, k, ml)| {
            let piece = &flesh.pieces[k as usize];
            let b = body(piece)?;
            Some((b.to_world(at * flesh.scale - piece.origin), b.linear_velocity, ml * 1e-6))
        }).collect();
        (flesh.stained, drips)
    }).collect();
    for (stained, drips) in stains {
        any |= stained;
        for (at, velocity, volume) in drips {
            gore.drip_off(world, objects, at, velocity, volume);
        }
    }
    (any, clock.tick)
}

/// Has the blood on everyone's skin and clothes drawn as it is by `tick` of its clock.
pub(crate) fn show_film(ctx: &mut Context, tick: f32) {
    ctx.renderer.film_clock = tick;
    for (h, human) in ctx.humans.iter_mut().enumerate() {
        let flesh = &mut human.flesh;
        if flesh.film.is_empty() {
            continue;
        }
        let who = h as u32 + 1;
        human.afar.meshes().for_each(|mesh| ctx.renderer.set_film(mesh, who));
        for object in std::iter::once(flesh.mesh).chain(flesh.clothes.iter().filter_map(|w| w.object)) {
            if let Some(object) = ctx.objects.get(object) {
                ctx.renderer.set_film(object.mesh, who);
            }
        }
        flesh.film.show(&mut ctx.renderer, who);
    }
}

/// Which way the skin faces at `p`, for blood landing on it or running down it.
fn faces(t: &Template, p: Vec3) -> Vec3 {
    t.depths.at(p).map_or_else(|| carve::way_out(&t.quick, p), |found| found.1)
}

impl Flesh {
    /// Moves every trickle of blood on by `dt` and starts new ones, given which way is down for each piece (in its
    /// own space). Returns where any dripped off, from which piece, and how much, mL.
    fn trickle(&mut self, down: &[Option<Vec3>], pressure: f32, dt: f32) -> Vec<(Vec3, u32, f32)> {
        /// A drop holds on upright skin until its weight is more than its edge can: about 0.02 mL, for one 4 mm across
        /// with 0.7 between the cosines of the angles it meets skin at ahead and behind (an estimate).
        const SLIDES: f32 = 0.02;
        /// What drops off the underside of someone at a time, mL: 4.15 to 6.15 mm across (Kabaliuk et al. 2013).
        const DROP: f32 = 0.06;
        /// The most one drop slides with, mL: more comes down as two.
        const FATTEST: f32 = 0.6;
        const MOST: usize = 48;
        const STEP: f32 = 0.0025;
        let dt = dt.min(0.035);
        self.well_over(down, pressure, dt, MOST);
        let template = self.template.clone();
        let anatomy = &template.quick;
        let mut worn = std::mem::take(&mut self.fresh);
        let mut dripped = Vec::new();
        let mut runs = std::mem::take(&mut self.runs);
        let mut parted = Vec::new();
        self.film.beads.clear();
        runs.retain_mut(|run| {
            let Some(down) = down.get(run.piece as usize).copied().flatten() else { return false };
            let clothed = self.cover(run.piece as usize).is_some();
            let mut n = faces(&template, run.at);
            let slope = down - n * n.dot(down);
            let steep = slope.length();
            let wetted = self.film.at(run.at + run.way * 0.004) > film::told(3e-5);
            let slides = run.left * steep > if wetted { 0.2 * SLIDES } else { SLIDES };
            // a drop of 0.05 mL creeps down upright skin at a few centimetres a second and a fatter one faster, twice as
            // fast again down skin that's wet already (estimates)
            let speed = if slides { (0.055 * (run.left / 0.05).powf(0.6) * steep * if wetted { 2.2 } else { 1.0 }).min(0.4) } else { 0.0 };
            run.stuck = if slides { 0.0 } else { run.stuck + dt };
            run.owed += speed * dt;
            while run.owed >= STEP {
                run.owed -= STEP;
                let slope = (down - n * n.dot(down)).normalize_or_zero();
                // it goes where skin's wet already sooner than where it's dry, so one trickle follows another down
                let side = n.cross(slope);
                let wet_at = |across: f32| self.film.at(run.at + (slope + side * across) * 0.0045);
                let drawn = (wet_at(0.7) - wet_at(-0.7)).clamp(-0.4, 0.4);
                // its edge sticks and slips on skin's relief, so it goes down in long bends with a kink now and then
                let kink = carve::way(run.at * 2.3, 4);
                let wander = carve::way(run.at * 0.45, 3) * 0.35 + kink * kink * kink * 1.4;
                run.way = (run.way * 0.8 + slope * 0.6 + side * (wander * if wetted { 0.3 } else { 1.0 } + drawn * 1.6)).reject_from(n).normalize_or_zero();
                let from = run.at;
                run.at += run.way * STEP;
                run.at += n * anatomy.depth(run.at);
                n = faces(&template, run.at);
                let dry = self.film.at(run.at) < film::told(3e-5);
                if clothed {
                    worn.push((run.at, run.piece, 0.011));
                } else {
                    let fat = (run.left / 0.2).sqrt().min(1.6);
                    self.film.wet(from, run.at, 0.0018 + 0.0013 * fat, 1.4e-4 + 4.5e-4 * fat);
                }
                // what it leaves behind on each millimetre: a film 3 mm wide and 0.08 deep on dry skin, next to nothing on
                // wet, and cloth drinks it
                run.left -= STEP * 1e3 * if clothed { 0.004 } else if dry { 2.4e-4 * (1.0 + 2.0 * run.left) } else { 3e-5 };
                match self.owner(run.at, None) {
                    Some(k) => run.piece = k,
                    None => {
                        dripped.push((run.at, run.piece, run.left.max(0.0)));
                        return false;
                    }
                }
                if run.left <= 0.002 {
                    return false;
                }
            }
            // under them it hangs till there's enough of it to fall
            let under = n.dot(down);
            if under > 0.8 || (under > 0.4 && run.left > 4.0 * DROP) {
                if run.left > DROP {
                    let falls = if run.left > 2.0 * DROP { run.left - DROP } else { DROP };
                    dripped.push((run.at, run.piece, falls));
                    run.left -= falls;
                }
                if run.left < 0.004 {
                    return false;
                }
            }
            if run.left > FATTEST && !clothed {
                // what it can't carry breaks away to one side, still joined to it where it left
                run.left *= 0.6;
                let side = n.cross(run.way).normalize_or(n.any_orthonormal_vector()) * if carve::way(run.at * 7.0, 6) > 0.0 { 1.0 } else { -1.0 };
                let at = run.at + (side + run.way * 0.7) * 0.007;
                self.film.wet(run.at, at, 0.0036, 3e-4);
                parted.push(Run { at, left: run.left * 0.67, way: (run.way + side).normalize_or_zero(), ..*run });
            }
            // a cap that meets the skin at about fifty degrees holds 0.785·r³ and is 0.47·r deep in the middle. A drop's
            // no wider than its edge can hold up, some 4 mm either way, and what more there is of it stands behind; one
            // running down skin that's wet already has nothing to pull it round, and is long and flat
            let round = (run.left * 1e-6 / 0.785).cbrt();
            if run.stuck > 20.0 {
                // it isn't going anywhere, and dries where it stands
                self.film.wet(run.at, run.at, round * 1.15, round * 0.47);
                return false;
            }
            if !clothed {
                let (reach, deep) = if slides && wetted { (round.min(0.0045) * 0.8, 0.22) } else { (round.min(0.0042), 0.42) };
                // a cylinder's worth of what the cap at its head doesn't hold
                let behind = (run.left * 1e-6 / (1.6 * deep * reach * reach) - 0.8 * reach).clamp(0.0, 0.03);
                self.film.beads.push(Bead { ends: [run.at, run.at - run.way * behind], reach, deep: reach * deep });
            }
            true
        });
        for run in parted {
            if runs.len() < MOST {
                runs.push(run);
            }
        }
        // one that catches another up runs into it
        for k in (1..runs.len()).rev() {
            if let Some(j) = (0..k).find(|&j| runs[j].at.distance_squared(runs[k].at) < 0.004 * 0.004) {
                let caught = runs.swap_remove(k);
                (runs[j].left, runs[j].stuck) = (runs[j].left + caught.left, 0.0);
            }
        }
        self.runs = runs;
        self.steps_run = self.steps_run.wrapping_add(1);
        if self.steps_run.is_multiple_of(4) && !worn.is_empty() {
            let mut seen = HashSet::default();
            worn.retain(|&(p, k, _)| seen.insert((k, (p / 0.004).floor().as_ivec3())));
            self.wet(&worn);
        } else {
            self.fresh = worn;
        }
        dripped
    }

    /// Blood wells up along a wound and fills it, and spills over its lip where that's lowest: a trickle or two from a
    /// cut across a thigh, down the same track as long as the wound lies the same way, and not one from every vessel
    /// it opened.
    fn well_over(&mut self, down: &[Option<Vec3>], pressure: f32, dt: f32, most: usize) {
        /// Wells this near each other, m, are taken for one wound's.
        const ONE_LIP: f32 = 0.045;
        /// What one trickle carries, mL/s: 4 or 5 mm wide and most of a millimetre deep at 30 cm/s.
        const CARRIES: f32 = 0.8;
        let mut lip_of: Vec<usize> = (0..self.wells.len()).collect();
        for k in 0..self.wells.len() {
            for j in 0..k {
                let (a, b) = (&self.wells[k], &self.wells[j]);
                if a.piece == b.piece && a.at.distance_squared(b.at) < ONE_LIP * ONE_LIP && lip_of[j] != lip_of[k] {
                    let (from, to) = (lip_of[k].max(lip_of[j]), lip_of[k].min(lip_of[j]));
                    lip_of.iter_mut().for_each(|lip| *lip = if *lip == from { to } else { *lip });
                }
            }
        }
        for well in &mut self.wells {
            well.lasts -= dt;
            well.gathered += well.flow * pressure * dt;
        }
        let mut lips = lip_of.clone();
        lips.sort_unstable();
        lips.dedup();
        for lip in lips {
            let wells: Vec<usize> = (0..self.wells.len()).filter(|&k| lip_of[k] == lip).collect();
            let of = |f: fn(&Well) -> f32| wells.iter().map(|&k| f(&self.wells[k])).sum::<f32>();
            let (flow, gathered) = (of(|w| w.flow) * pressure, of(|w| w.gathered));
            let piece = self.wells[lip].piece;
            let Some(down) = down.get(piece as usize).copied().flatten() else { continue };
            if gathered < 0.04 + 0.25 * flow || self.runs.len() >= most {
                continue;
            }
            // the middle of a gaping lip hangs lower than its ends, by about a quarter of how far off they are
            let middle = wells.iter().map(|&k| self.wells[k].at).sum::<Vec3>() / wells.len() as f32;
            let mut low: Vec<Vec3> = wells.iter().map(|&k| self.wells[k].at).collect();
            low.sort_by(|a, b| (b.dot(down) - 0.25 * b.distance(middle)).total_cmp(&(a.dot(down) - 0.25 * a.distance(middle))));
            let mut spouts: Vec<Vec3> = Vec::new();
            for at in low {
                if spouts.len() < 3 && spouts.iter().all(|s| s.distance_squared(at) > 0.025 * 0.025) {
                    spouts.push(at);
                }
            }
            spouts.truncate(1 + (flow / CARRIES) as usize);
            self.spilled = self.spilled.wrapping_add(1);
            // most of it from the lowest, and the rest from the others in turn
            let from = spouts[[0, 1, 0, 2, 0, 1, 0, 0][self.spilled as usize % 8] % spouts.len()];
            // never from straight under the vessel, but always from the same place
            let mut off = Vec3::new(carve::way(from, 0), carve::way(from * 1.3, 1), carve::way(from * 0.7, 2)) * 0.007;
            off -= down * 2.0 * off.dot(down).min(0.0);
            let segment = self.pieces[piece as usize].segment;
            let at = self.lip_below(from + off, segment, down);
            // the skin under the lip is wet all along where it wells, and further down where more of it does
            if self.cover(piece as usize).is_none() {
                let along = (self.wells[wells[0]].at - middle).reject_from(down).normalize_or(down.any_orthonormal_vector());
                let mut edge: Vec<Vec3> = wells.iter().map(|&k| self.lip_below(self.wells[k].at, segment, down)).chain([at]).collect();
                edge.sort_by(|a, b| a.dot(along).total_cmp(&b.dot(along)));
                let anatomy = &self.template.quick;
                for pair in edge.windows(2).filter(|pair| pair[0].distance_squared(pair[1]) < ONE_LIP * ONE_LIP) {
                    let ends = [pair[0], pair[1]].map(|p| {
                        let p = p + down * ((0.0015 + 0.0035 * flow.min(1.5)) * (0.7 + carve::way(p * 2.3, 5)) - 0.002);
                        p + faces(&self.template, p) * anatomy.depth(p)
                    });
                    // a line of it that thins and thickens, not a band
                    self.film.wet(ends[0], ends[1], 0.0024 + 0.0012 * carve::way(ends[0] * 3.1, 7), 1.5e-4);
                }
            }
            self.runs.push(Run { at, piece, left: gathered, way: Vec3::ZERO, owed: 0.0, stuck: 0.0 });
            for k in wells {
                self.wells[k].gathered = 0.0;
            }
        }
        self.wells.retain(|w| w.lasts > 0.0);
    }

    /// The first whole skin of `segment` below `from`, which is in a wound's mouth: its lip, or 3 cm down if it's gone
    /// for further than that.
    fn lip_below(&self, from: Vec3, segment: usize, down: Vec3) -> Vec3 {
        let t = &self.template;
        let mut at = from;
        for _ in 0..15 {
            for _ in 0..2 {
                at += faces(t, at) * t.quick.depth(at);
            }
            if !self.local_carves(segment, at).any(|carve| carve.spoils(at, Tissue::Skin, 0.0)) {
                break;
            }
            at += down * 0.002;
        }
        at
    }

    /// Blood landing on piece `k` at `point` (template frame), a drop of `radius` m with `ml` in it: it leaves a stain
    /// where it struck and, if there's enough of it, runs.
    fn splash(&mut self, k: usize, point: Vec3, radius: f32, ml: f32) {
        const MOST: usize = 40;
        // what it struck was the hull they collide with, which stands off their skin where that's hollow
        let t = &self.template;
        let near = t.depths.at(point).map_or(point, |(depth, out)| point + out * depth);
        let at = near + faces(t, near) * t.quick.depth(near);
        self.stain(k, at, radius);
        if ml < 0.004 {
            return;
        }
        if let Some(run) = self.runs.iter_mut().find(|run| run.at.distance_squared(at) < 0.012 * 0.012) {
            run.left += ml;
        } else if self.runs.len() < MOST {
            self.runs.push(Run { at, piece: k as u32, left: ml, way: Vec3::ZERO, owed: 0.0, stuck: 0.0 });
        }
    }

    /// Clothes over the skin within a little of each of these points, soaked: where, on which piece, how wide.
    fn wet(&mut self, points: &[(Vec3, u32, f32)]) {
        self.has_blood |= !points.is_empty();
        let points = points.to_vec();
        self.mark(move |flesh| {
            let (skin, stains) = (Arc::make_mut(&mut flesh.vertices), Arc::make_mut(&mut flesh.stains));
            for &(p, piece, wide) in &points {
                stains.mark(skin, piece, p, 2.0 * wide);
            }
            for worn in &mut flesh.clothes {
                let (cloth, stains) = (Arc::make_mut(&mut worn.vertices), Arc::make_mut(&mut worn.stains));
                for &(p, _, wide) in &points {
                    let reach = wide * 1.9;
                    for i in stains.within(cloth, p, reach * 2.0) {
                        let v = &mut cloth[i];
                        let gap = v.rest.distance_squared(p);
                        if gap < (2.0 * reach).powi(2) {
                            let blood = (1.25 - 0.62 * (gap.sqrt() / reach)).min(1.0);
                            if blood > v.blood || v.dry > 0.0 {
                                v.blood = v.blood.max(blood);
                                v.dry = 0.0;
                                flesh.stained = true;
                            }
                        }
                    }
                }
            }
        });
    }
}

impl Flesh {
    /// After piece `behind` was broken along n·p = d with its front half made piece `front`: within `reach` of the break
    /// the skin bends with both, as it does over a joint.
    pub(crate) fn bend_skin(&mut self, behind: u32, front: u32, n: Vec3, d: f32, reach: f32) {
        self.reshape(move |flesh| flesh.bent(behind, front, n, d, reach));
    }

    fn bent(&mut self, behind: u32, front: u32, n: Vec3, d: f32, reach: f32) {
        let break_at = Bend { behind, front, n, d, reach };
        self.breaks.push(break_at);
        let carves = &self.carves;
        let indices = &self.carves_in_seg[self.pieces[behind as usize].segment];
        let whole = |p: Vec3| !indices.iter().any(|&i| carves[i].spoils(p, Tissue::Skin, 0.0));
        let tight = self.clothes.iter_mut().filter(|w| !w.garment.loose()).map(|w| &mut w.vertices);
        for vertices in std::iter::once(&mut self.vertices).chain(tight) {
            Arc::make_mut(vertices).par_iter_mut().with_min_len(4096).for_each(|v| bend_at_break(v.piece, v.rest, &mut v.blend, break_at, whole));
        }
        if !self.walls.is_empty() {
            for v in Arc::make_mut(&mut self.walls).values_mut().flat_map(|w| &mut w.vertices) {
                bend_at_break(v.piece, v.rest, &mut v.blend, break_at, |_| true);
            }
            self.walls_changed = true;
        }
    }

    pub(crate) fn bend_wall(&self, v: &mut carve::Wall) {
        for &break_at in &self.breaks {
            bend_at_break(v.piece, v.rest, &mut v.blend, break_at, |_| true);
        }
    }
}

/// Where two pieces of what was one hang together by their skin, which bends with both within `reach` of the plane n·p = d.
#[derive(Clone, Copy)]
pub(crate) struct Bend {
    behind: u32,
    front: u32,
    n: Vec3,
    d: f32,
    reach: f32,
}

fn bend_at_break(piece: u32, rest: Vec3, blend: &mut Blend, Bend { behind, front, n, d, reach }: Bend, whole: impl FnOnce(Vec3) -> bool) {
    if piece != behind && piece != front {
        return;
    }
    let side = n.dot(rest) - d;
    let t = (1.0 - side.abs() / reach).clamp(0.0, 1.0);
    if 0.5 * t * t > blend.most() && whole(rest - n * side) {
        *blend = Blend([(if piece == behind { front } else { behind }, 0.5 * t * t), (0, 0.0)]);
    }
}

/// How a cut face of `tissue` bleeds, if it bleeds more than the ooze from any cut flesh. The heart's
/// chambers pump; the liver, spleen and kidneys are full of blood under low pressure and pour.
pub(crate) fn organ_bleed(tissue: Tissue) -> Option<Bleed> {
    let pour = |rate: f32, speed: f32, duration: f32, flow: f32| Some(Bleed::pour(rate, speed, duration, flow));
    match tissue {
        // cut vessels bleed by where their paths cross the cut, so the blood in them doesn't count here
        Tissue::Heart => Some(Bleed::vessel(0.012, true, false)),
        Tissue::Liver | Tissue::Spleen | Tissue::Kidney => pour(60.0, 0.6, 600.0, 3.0),
        Tissue::Lung => pour(30.0, 0.8, 300.0, 1.5),
        Tissue::Brain => pour(20.0, 0.4, 300.0, 0.5),
        Tissue::Muscle => pour(8.0, 0.3, 120.0, 0.3),
        // erectile tissue is a sponge of blood spaces fed straight from arteries, and the womb's wall is as full of
        // vessels as any muscle and more (estimates, scaled from the organs above)
        Tissue::Erectile => pour(25.0, 0.5, 300.0, 1.0),
        Tissue::Uterus => pour(15.0, 0.4, 300.0, 0.6),
        Tissue::Testis => pour(5.0, 0.3, 120.0, 0.2),
        _ => None,
    }
}

/// A flat cross-section through a person's anatomy, like a page of an atlas, to see what cuts will
/// show. The plane goes through `point` square to `normal`, both in the standing frame of a 1.75 m
/// person (feet at the origin, facing +Z), and `place` puts that frame in the world. It's drawn on
/// both sides, of the anatomy of `build`.
pub fn anatomy_slice(ctx: &mut Context, build: &Build, place: Mat4, point: Vec3, normal: Vec3) -> ObjectId {
    const STEP: f32 = 0.004;
    let template = Template::of(build);
    let anatomy = &template.insides.anatomy;
    let normal = normal.normalize();
    let u = normal.any_orthonormal_vector();
    let v = normal.cross(u);
    // the grid covers the body's bounds seen square-on
    let (min, max) = template.bounds;
    let corners = (0..8).map(|k| Vec3::select(glam::BVec3::new(k & 1 != 0, k & 2 != 0, k & 4 != 0), max, min) - point);
    let (lo, hi) = corners.fold((Vec2::MAX, Vec2::MIN), |(lo, hi), c| (lo.min(Vec2::new(c.dot(u), c.dot(v))), hi.max(Vec2::new(c.dot(u), c.dot(v)))));
    let cells = ((hi - lo) / STEP).ceil().as_uvec2();
    let grid = |i: u32, j: u32| point + u * (lo.x + i as f32 * STEP) + v * (lo.y + j as f32 * STEP);
    let depth: Vec<f32> = (0..=cells.y).flat_map(|j| (0..=cells.x).map(move |i| (i, j))).map(|(i, j)| anatomy.depth(grid(i, j))).collect();

    let mut mesh = MeshData::default();
    for j in 0..cells.y {
        for i in 0..cells.x {
            let corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)].map(|(i, j)| (grid(i, j), depth[(j * (cells.x + 1) + i) as usize]));
            let polygon = clip_positive(&corners);
            if polygon.len() < 3 {
                continue;
            }
            for (normal, reversed) in [(normal, false), (-normal, true)] {
                let base = mesh.vertices.len() as u32;
                for &p in &polygon {
                    mesh.add_moved_vertex(p, p, normal, Material::FLESH);
                }
                for k in 1..polygon.len() as u32 - 1 {
                    let tri = if reversed { [base, base + k + 1, base + k] } else { [base, base + k, base + k + 1] };
                    mesh.indices.extend_from_slice(&tri);
                }
            }
        }
    }
    let anatomy = ctx.anatomy_of(build);
    let id = ctx.spawn_mesh(&mesh, place);
    ctx.objects.get_mut(id).unwrap().anatomy = Some((1.0, anatomy));
    id
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn the_mans_grids_are_the_ones_he_was_tuned_on() {
        let t = man();
        assert_eq!(t.bounds, LEAST_SKIN);
        // its far corner is rounded up to a whole cell
        let (low, high) = t.cells.corners();
        assert_eq!(low, cells::LEAST.0);
        assert!(high.cmpge(cells::LEAST.1).all() && (high - cells::LEAST.1).max_element() < cells::CELL);
    }
    use glengine_render::Surface;

    #[cfg(windows)]
    #[test]
    fn a_gambeson_that_stops_a_blade_is_slit_and_the_skin_under_it_is_not() {
        use glengine_physics::{Body, Shape};
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            let h = crate::human::spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
            crate::human::dress(ctx, h, &[cloth::GAMBESON]);
            for _ in 0..10 {
                ctx.time += 1.0 / 60.0;
                ctx.step_physics(1.0 / 60.0);
            }
            let worn = |ctx: &Context| ctx.humans[h].flesh.clothes[0].triangles.len();
            let (skin, whole) = (ctx.humans[h].flesh.triangles.len(), worn(ctx));
            let edge = [Vec3::new(-0.08, 1.3, 0.35), Vec3::new(0.08, 1.3, 0.35)];
            let swept = edge.map(|p| p - Vec3::Z * 0.5);
            ctx.slash(edge, swept, 2.0);
            assert_eq!(worn(ctx), whole, "a light blow leaves it whole");
            ctx.slash(edge, swept, 10.0);
            assert_ne!(worn(ctx), whole, "the gambeson isn't slit");
            assert_eq!(ctx.humans[h].flesh.triangles.len(), skin, "the skin under it was cut");
            assert!(!ctx.humans[h].injuries.iter().any(|i| i.harm == Harm::Cut));
        });
    }

    #[cfg(windows)]
    #[test]
    fn a_blade_goes_through_a_coat_and_what_it_bares_is_drawn_again() {
        use crate::cloth::{Cut, Fit};
        use glengine_physics::{Body, Shape};
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            let h = crate::human::spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
            let worn = [Cut::TShirt, Cut::Coat].map(|cut| Garment::new(cut, Vec3::splat(0.3), Fit::Close));
            crate::human::dress(ctx, h, &worn);
            for _ in 0..10 {
                ctx.time += 1.0 / 60.0;
                ctx.step_physics(1.0 / 60.0);
            }
            let skin = |ctx: &Context| {
                let flesh = &ctx.humans[h].flesh;
                let drawn = flesh.mesh_shown(&crate::human::whole_joints()).0;
                drawn.vertices.iter().filter(|v| v.surface == Surface::Skin as u32 && Vec3::from(v.rest).distance(Vec3::new(0.0, 1.3, 0.1)) < 0.06).count()
            };
            assert_eq!(skin(ctx), 0, "skin's drawn under a coat");
            let whole = ctx.humans[h].flesh.clothes[1].triangles.len();
            let edge = [Vec3::new(-0.08, 1.3, 0.35), Vec3::new(0.08, 1.3, 0.35)];
            ctx.slash(edge, edge.map(|p| p - Vec3::Z * 0.5), 20.0);
            assert_ne!(ctx.humans[h].flesh.clothes[1].triangles.len(), whole, "the coat isn't cut");
            assert!(ctx.humans[h].injuries.iter().any(|i| i.harm == Harm::Cut), "nor whoever's in it");
            assert!(skin(ctx) > 0, "there's a hole under the hole");
        });
    }

    #[cfg(windows)]
    #[test]
    fn a_blade_cuts_as_deep_as_what_it_brings_and_deeper_drawn() {
        use glengine_physics::{Body, Shape};
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            let h = crate::human::spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
            // across the front of a thigh, from well out in front of it
            let edge = [Vec3::new(0.0, 0.7, 0.3), Vec3::new(0.24, 0.72, 0.3)];
            let pushed = edge.map(|p| p - Vec3::Z * 0.3);
            let depth = |ctx: &Context, edge: [Vec3; 2], to: [Vec3; 2], joules: f32| {
                let (met, reach, _) = blade_reach(ctx, edge, to, joules, None);
                (reach - met) * 0.3
            };
            let depths = [1.0, 8.0, 40.0, 250.0].map(|joules| depth(ctx, edge, pushed, joules));
            assert!(depths[0] > 0.0 && depths[0] < SKIN, "a tap is no scratch: {depths:?}");
            assert!(depths[1] > SKIN && depths[1] < 0.02, "a light cut isn't just through the skin: {depths:?}");
            assert!(depths[2] > depths[1] * 1.5 && depths[2] < 0.06, "a firm cut isn't into the muscle: {depths:?}");
            assert!(depths[3] > depths[2] * 1.5, "a chop goes no deeper than a slash: {depths:?}");
            // drawn along itself twice as far as it goes in, and over the same skin when it lands
            let drawn = depth(ctx, edge.map(|p| p - Vec3::X * 0.4), pushed.map(|p| p + Vec3::X * 0.2), 8.0);
            assert!(drawn > depths[1] * 1.3, "drawn, it cut {drawn} m against {} pushed", depths[1]);

            // a tap leaves a line on the skin and opens nothing; a slash opens it
            let skin = ctx.humans[h].flesh.triangles.len();
            ctx.chop(edge, pushed, 1.0, 3.0);
            let flesh = &ctx.humans[h].flesh;
            assert!(flesh.carves.is_empty() && flesh.walls.is_empty() && flesh.wall_blocks.is_empty(), "a tap opened a wound");
            assert!(flesh.triangles.len() > skin && flesh.vertices.iter().any(|v| v.score == 1.0), "a tap left no line");
            ctx.chop(edge, pushed, 40.0, 25.0);
            // the wound that opened is as deep, under the skin its far edge is under, as the blade was reckoned to get
            let flesh = &ctx.humans[h].flesh;
            let opened = flesh.carves.iter().filter_map(|c| if let carve::Shape::Gash { quad, .. } = &c.shape { Some(flesh.sweep_depth(quad, c.segment)) } else { None }).fold(0.0, f32::max);
            assert!((opened - depths[2]).abs() < 0.004, "a slash reckoned {} m deep opened {opened} m", depths[2]);
        });
    }

    #[test]
    fn polygons_clip_where_the_value_crosses_zero() {
        let corner = |x: f32, d: f32| (Vec3::new(x, 0.0, 0.0), d);
        assert_eq!(clip_positive(&[corner(0.0, 0.01), corner(1.0, 0.01), corner(2.0, 0.02)]).len(), 3);
        assert!(clip_positive(&[corner(0.0, -0.01), corner(1.0, -0.01), corner(2.0, -0.02)]).is_empty());
        let trimmed = clip_positive(&[corner(0.0, 0.01), corner(1.0, -0.01), corner(2.0, 0.01)]);
        assert_eq!(trimmed.len(), 4);
        assert!(trimmed.iter().any(|p| (p.x - 0.5).abs() < 1e-6));
    }

    #[test]
    fn a_sleeve_stays_outside_a_bent_arm() {
        let t = man();
        let shirt = crate::drape::Drape::new(man(), crate::cloth::SHIRT, None);
        let arm = |segment: u32| if matches!(segment, 7 | 8 | 13 | 14) { segment / 6 } else { 0 };
        for (shoulder, elbow) in [(0.0, 0.0), (0.0, 1.2), (0.5, 1.2), (1.4, 0.3)] {
            let mut bones = vec![Mat4::IDENTITY; 16];
            for (upper, side) in [(7, 1.0), (13, -1.0)] {
                let bent = |joint: Vec3, by: f32| Mat4::from_translation(joint) * Mat4::from_rotation_x(-by) * Mat4::from_translation(-joint);
                bones[upper] = bent(Vec3::new(0.18 * side, 1.43, 0.0), shoulder);
                bones[upper + 1] = bones[upper] * bent(Vec3::new(0.2 * side, 1.13, 0.0), elbow);
                bones[upper + 2] = bones[upper + 1];
            }
            let skin: Vec<Vec3> = t.skin.iter().map(|v| v.blend.mixed(v.segment as usize, &bones).transform_point3(v.rest)).collect();
            let mut normals = vec![Vec3::ZERO; skin.len()];
            for tri in &t.triangles {
                let [a, b, c] = tri.map(|i| skin[i as usize]);
                tri.iter().for_each(|&i| normals[i as usize] += (b - a).cross(c - a));
            }
            let sleeves: Vec<&Vertex> = shirt.vertices.iter().filter(|v| arm(v.segment) > 0).collect();
            let inside = sleeves.iter().filter(|v| {
                let p = v.blend.mixed(v.segment as usize, &bones).transform_point3(v.rest + v.off);
                let same = (0..skin.len()).filter(|&k| arm(t.skin[k].segment) == arm(v.segment));
                let near = same.min_by(|&a, &b| skin[a].distance_squared(p).total_cmp(&skin[b].distance_squared(p))).unwrap();
                (p - skin[near]).dot(normals[near]) < 0.0
            });
            let inside = inside.count();
            assert!(inside * 50 < sleeves.len(), "{inside} of {} points are in the arm with the shoulder at {shoulder} and the elbow at {elbow}", sleeves.len());
        }
    }

    #[test]
    fn the_skin_lies_on_the_body_wounds_are_cut_from() {
        // any further off, the walls of a wound stop short of the skin round it and it can be seen past them
        let t = man();
        let off = t.skin.iter().map(|v| (t.quick.depth(v.rest), v.rest)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        assert!(off.0 > -0.0015, "{:.1} mm off it at {:.3}", off.0 * -1e3, off.1);
    }

    #[test]
    fn the_skin_is_thin_over_the_shin_and_skull_but_not_the_thigh_or_belly() {
        let template = man();
        let close = |p: Vec3| bone_within(&template.quick, p, 0.016);
        assert!(close(Vec3::new(0.09, 0.3, 0.15)), "shin");
        assert!(close(Vec3::new(0.0, 1.95, 0.0)), "crown");
        assert!(close(Vec3::new(0.0, 1.65, -0.25)), "back of the head");
        assert!(!close(Vec3::new(0.09, 0.7, 0.25)), "thigh");
        assert!(!close(Vec3::new(0.0, 1.05, 0.3)), "belly");
    }

    #[test]
    fn every_segment_has_skin_and_bone() {
        let t = man();
        for (s, points) in t.hull_points.iter().enumerate() {
            assert!(points.len() > 20, "segment {s} has only {} hull points", points.len());
            assert!(Hull::from_points(points).is_some());
        }
        // the hands and feet have no long bone, but every limb segment has some bone in it
        assert!(t.bone_parts.iter().all(|parts| !parts.is_empty()));
    }

    #[test]
    fn a_556_breaks_close_but_not_when_slow() {
        assert!(breaks_up(&crate::ballistics::R556, 0.19, 900.0));
        assert!(!breaks_up(&crate::ballistics::R556, 0.19, 700.0));
    }

    #[test]
    fn a_762x39_goes_through_a_thin_limb_without_yawing() {
        assert_eq!(yaw_amount(&crate::ballistics::R762X39, 0.12), 0.0);
        assert_eq!(yaw_amount(&crate::ballistics::R762X39, 0.20), 0.0);
    }

    /// A whole person's flesh, without bodies: enough to work out what a cut goes through.
    pub(crate) fn whole_flesh() -> Flesh {
        whole_flesh_of(&Build::MAN)
    }

    /// The same for someone of `build`.
    pub(crate) fn whole_flesh_of(build: &Build) -> Flesh {
        let pieces = (0..skeleton().len()).map(|s| (ObjectId::from_bits(s as u64), Vec3::ZERO)).collect();
        Flesh::new(Template::of(build), ObjectId::from_bits(99), ObjectId::from_bits(98), 1.0, pieces, Looks::of(build, 25.0, 1), 1)
    }

    #[test]
    fn blood_dries_and_new_stain_wets_it() {
        let mut flesh = whole_flesh();
        let i = flesh.vertices.iter().position(|v| v.piece == 4).unwrap();
        let at = flesh.vertices[i].rest;
        flesh.stain(4, at, 0.01);
        assert!(flesh.vertices[i].blood > 0.0);
        flesh.dry_blood(20.0);
        assert!(flesh.vertices[i].dry > 0.0);
        flesh.stain(4, at, 0.01);
        assert_eq!(flesh.vertices[i].dry, 0.0);
    }

    #[test]
    fn wetting_separate_spots_leaves_the_skin_between_them_alone() {
        let mut flesh = whole_flesh();
        let spots = [(8, Vec3::new(0.23, 1.04, 0.03)), (10, Vec3::new(-0.09, 0.74, 0.065))];
        let wet = spots.map(|(piece, p)| {
            let v = flesh.vertices.iter().filter(|v| v.piece == piece).min_by(|a, b| {
                a.rest.distance_squared(p).total_cmp(&b.rest.distance_squared(p))
            }).unwrap();
            (v.rest, piece, 0.004)
        });
        let middle = |flesh: &Flesh| flesh.triangles.iter().filter(|t| {
            t.iter().all(|&i| flesh.vertices[i as usize].piece == 2)
        }).count();
        let before = middle(&flesh);
        flesh.wet(&wet);
        assert_eq!(middle(&flesh), before);
        assert!(wet.iter().all(|&(_, piece, _)| flesh.vertices.iter().any(|v| v.piece == piece && v.blood > 0.0)));
        assert!(flesh.vertices.iter().all(|v| v.blood == 0.0 || spots.iter().any(|&(piece, _)| v.piece == piece)));
    }

    #[test]
    fn bruises_age_in_steps_without_being_reset() {
        let mut flesh = whole_flesh();
        let i = flesh.vertices.iter().position(|v| v.piece == 4).unwrap();
        let at = flesh.vertices[i].rest;
        flesh.bruise(4, at, 0.5);
        flesh.dry_blood(1.0);
        assert_eq!(flesh.vertices[i].bruise_age, 0.0);
        flesh.dry_blood(1.0);
        let age = flesh.vertices[i].bruise_age;
        assert_eq!(age, 2.0 / 180.0);
        flesh.bruise(4, at, 0.1);
        assert_eq!(flesh.vertices[i].bruise_age, age);
        flesh.dry_blood(178.0);
        assert_eq!(flesh.vertices[i].bruise_age, 1.0);
    }

    /// The names of what a level cut across the left thigh at 70 cm, through the part of it from
    /// `z_from` to `z_to` (forward), goes through, and the shares of muscle it cuts.
    fn cut_left_thigh(z_from: f32, z_to: f32) -> (Vec<String>, [f32; 2]) {
        let flesh = whole_flesh();
        let quad = [Vec3::new(0.0, 0.7, z_from), Vec3::new(0.2, 0.7, z_from), Vec3::new(0.2, 0.7, z_to), Vec3::new(0.0, 0.7, z_to)];
        let through = flesh.through(&Carve::new(&flesh, &[4], None, Shape::Gash { quad, n: Vec3::Y }, 1));
        (through.hurt.into_iter().map(|s| man().insides.structures[s].name.clone()).collect(), through.muscle)
    }

    #[test]
    fn what_they_wear_protects_what_it_covers() {
        let mut flesh = whole_flesh();
        flesh.dress(&[cloth::SHIRT, cloth::GAMBESON, cloth::HOSE], vec![None; 3]);
        // all still joined, or the cloth between one segment and the next isn't drawn
        let dressed = flesh.mesh(joint_pairs());
        assert!(dressed.vertices.iter().filter(|v| v.surface == Surface::Quilted as u32).count() > 1000);
        // the gambeson is the outer layer over the chest; the forearms only have the shirt; the head nothing
        assert!(flesh.cover(2).unwrap().quilted);
        assert!(!flesh.cover(8).unwrap().quilted);
        assert_eq!(flesh.cover(3), None);
    }

    #[test]
    fn a_cut_across_the_back_of_the_thigh_gets_the_sciatic_nerve_and_hamstrings() {
        let (hit, [front, back]) = cut_left_thigh(-0.15, -0.02);
        assert!(hit.contains(&"left sciatic nerve".to_string()), "cut {hit:?}");
        assert!(!hit.iter().any(|s| s.contains("femur") || s.contains("femoral") || s.starts_with("right")), "cut {hit:?}");
        assert!(back > 0.3 && front < 0.05, "front {front}, back {back}");
    }

    #[test]
    fn a_cut_across_the_front_of_the_thigh_gets_the_femoral_vessels_and_quadriceps() {
        let (hit, [front, back]) = cut_left_thigh(0.0, 0.15);
        for name in ["left femoral artery", "left femoral vein"] {
            assert!(hit.contains(&name.to_string()), "no {name} in {hit:?}");
        }
        assert!(!hit.contains(&"left sciatic nerve".to_string()), "cut {hit:?}");
        assert!(front > 0.3 && back < 0.05, "front {front}, back {back}");
    }

    #[test]
    fn nothing_goes_more_with_another_segment_than_its_own() {
        let t = man();
        for (a, b) in joint_pairs().iter().copied() {
            let anchor = joint_specs().into_iter().find(|j| j.0 == a && j.1 == b).unwrap().2.anchor;
            for dy in [-0.06, -0.02, 0.0, 0.02, 0.06] {
                for segment in [a, b] {
                    let p = anchor + Vec3::new(0.02, dy, 0.02);
                    let blend = t.bends_with(p, segment);
                    let own = blend.shares(segment as u32).next().unwrap().1;
                    assert!(blend.most() <= own + 1e-6, "segment {segment} at {p} goes {own} with its own and {blend:?}");
                }
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_round_into_a_fat_belly_is_traced_from_its_skin() {
        use glengine_physics::{Body, Shape};
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            // the fattest build's belly stands 7 cm or more out of the man's mannequin it collides with
            let build = crate::build::Build { fat: 4, ..crate::build::Build::MAN };
            let h = crate::human::spawn_built(ctx, Vec3::ZERO, 0.0, 1.75, build.mass(1.75), build);
            for _ in 0..5 {
                ctx.time += 1.0 / 60.0;
                ctx.step_physics(1.0 / 60.0);
            }
            ctx.fire(&crate::R9MM, Vec3::new(0.03, 1.1, 2.0), Vec3::NEG_Z, 1.0);
            for _ in 0..10 {
                ctx.time += 1.0 / 60.0;
                ctx.step_physics(1.0 / 60.0);
            }
            let channels = &ctx.shots.last().expect("a shot").channels;
            let first = channels.iter().find(|c| c.human == h).and_then(|c| c.path.first()).expect("it went into him");
            let depth = ctx.humans[h].flesh.template.insides.anatomy.depth(first.rest);
            assert!(depth < 0.006, "its channel starts {:.1} mm under his skin", depth * 1000.0);
        });
    }

    #[cfg(windows)]
    #[test]
    fn the_skin_index_after_wounds_matches_one_built_from_scratch() {
        use glengine_physics::{Body, Shape};
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            let h = crate::human::spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
            let whole = ctx.humans[h].flesh.triangles.len();
            let edge = [Vec3::new(0.0, 0.7, 0.3), Vec3::new(0.24, 0.72, 0.3)];
            ctx.chop(edge, edge.map(|p| p - Vec3::Z * 0.3), 40.0, 25.0);
            let (from, to) = (Vec3::new(0.35, 0.34, -0.30), Vec3::new(0.09, 0.34, -0.042));
            ctx.fire(&crate::R9MM, from, to - from, 1.0);
            for _ in 0..10 {
                ctx.time += 1.0 / 60.0;
                ctx.step_physics(1.0 / 60.0);
            }
            let forearm = ctx.humans[h].parts[8];
            ctx.queue_smash(h, forearm, Vec3::new(0.3, 1.1, 0.0), Vec3::NEG_X, 2.0, None);
            while ctx.work_on_explosions() {}
            ctx.humans[h].flesh.index_skin();
            let flesh = &ctx.humans[h].flesh;
            assert!(flesh.triangles.len() > whole, "nothing opened the skin");
            let fresh = SkinBins::new(&flesh.triangles, |i| flesh.vertices[i as usize].rest);
            let sets = |bins: &SkinBins| bins.bins.iter().filter(|(_, v)| !v.is_empty()).map(|(&k, v)| (k.to_array(), v.iter().copied().collect::<std::collections::BTreeSet<_>>())).collect::<std::collections::BTreeMap<_, _>>();
            assert!(sets(&flesh.skin_bins) == sets(&fresh), "the skin's index has drifted from its triangles");
        });
    }

    #[test]
    fn bullet_entry_opens_skin_and_internal_seam_makes_no_exit_crater() {
        let flesh = whole_flesh();
        let t = man();
        // Entry found > 5 mm deep inside the thigh still opens the skin surface along -along.
        let deep_entry = Vec3::new(0.09, 0.7, 0.068);
        let surface_z = (0..100).map(|i| 0.068 + i as f32 * 0.0005).find(|&z| t.insides.anatomy.depth(Vec3::new(0.09, 0.7, z)) <= 0.0).unwrap();
        let run = ShotRun {
            k: 4,
            digit: None,
            along: Vec3::NEG_Z,
            path: vec![(deep_entry, 0.004), (Vec3::new(0.09, 0.7, 0.0), 0.004)],
            cavities: vec![0.01, 0.01],
            yaws: vec![0.0, 0.0],
            cavity: 0.01,
            widest: (Vec3::new(0.09, 0.7, 0.03), 0.01),
        };
        let (shapes, enters, leaves) = shot_shapes(&man(), &run, 4, false, false, 1.0, true);
        assert!(enters && !leaves);
        let carve = Carve::new(&flesh, &[4], None, shapes[0].clone(), 1);
        assert!(carve.clears(Vec3::new(0.09, 0.7, surface_z), Tissue::Skin, 0.0) > 0.0);

        // Crossing an internal chest -> abdomen seam near the flank does not carve a false exit crater.
        let seam = Vec3::new(0.115, 1.29, 0.045);
        assert!(t.insides.anatomy.depth(seam + Vec3::NEG_Y * 0.008) > 0.0);
        let chest_along = Vec3::new(0.0, -0.5, -0.5).normalize();
        let chest_entry = seam - chest_along * 0.095;
        let chest_run = ShotRun {
            k: 2,
            digit: None,
            along: chest_along,
            path: vec![(chest_entry, 0.004), (seam, 0.004)],
            cavities: vec![0.02, 0.02],
            yaws: vec![0.0, 0.0],
            cavity: 0.02,
            widest: (seam, 0.02),
        };
        let (chest_shapes, chest_enters, chest_leaves) = shot_shapes(&man(), &chest_run, 2, true, false, 1.0, true);
        assert!(chest_enters && !chest_leaves);
        assert!(!chest_shapes.iter().any(|s| matches!(s, Shape::Crater { .. })));

        let belly_run = ShotRun {
            k: 1,
            digit: None,
            along: Vec3::NEG_Y,
            path: vec![(seam + Vec3::NEG_Y * 0.003, 0.004), (Vec3::new(0.115, 1.15, 0.045), 0.005)],
            cavities: vec![0.02, 0.02],
            yaws: vec![0.0, 0.0],
            cavity: 0.02,
            widest: (Vec3::new(0.115, 1.15, 0.045), 0.02),
        };
        let (_, belly_enters, belly_leaves) = shot_shapes(&man(), &belly_run, 1, false, false, 1.0, chest_leaves);
        assert!(!belly_enters && !belly_leaves);
    }
}
