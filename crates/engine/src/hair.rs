//! Hair and what goes with it: how it's cut, combed or tied up, where it's gone from, beards, and the hats and glasses people wear.
//! Each tuft's a tapering blade from its root.

use crate::face::{Looks, EYE, EYEBALL};
use crate::flesh::Template;
use crate::meshing::noise;
use glam::Vec3;
use glengine_physics::Rng;
use glengine_render::{Bounded, Material, MeshData, Surface};
use rayon::prelude::*;
use std::f32::consts::{PI, TAU};

/// The ways it's worn. There are only so many, since each is another head to make for whoever's seen from further off (see `figure`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Style {
    Bald,
    /// Gone from the top and left round the sides.
    Ring,
    /// Gone back from the brow and the temples.
    Receding,
    /// Clipped close all over.
    Clipped,
    Short,
    /// Longer on top and combed back.
    Swept,
    /// Down over the ears and the collar.
    Shaggy,
    /// A woman's cut short.
    Crop,
    /// To the jaw, and cut level.
    Bob,
    /// Tied behind, and hanging.
    Tail,
    Bun,
}

impl Style {
    /// How long it is on top, m.
    pub(crate) fn long(self) -> f32 {
        match self {
            Style::Bald => 0.0,
            Style::Ring => 0.012,
            Style::Receding => 0.017,
            Style::Clipped => 0.009,
            Style::Short => 0.024,
            Style::Swept => 0.042,
            Style::Shaggy => 0.085,
            Style::Crop => 0.05,
            Style::Bob => 0.115,
            Style::Tail | Style::Bun => 0.045,
        }
    }

    /// Whether it stands off the head enough to show from across a room, where shorter hair's only the color of the scalp.
    pub(crate) fn has_shape(self) -> bool {
        self.long() > 0.04
    }

    /// The same hair with a hat on: it can't be up behind, or stand up on top.
    pub(crate) fn under_a_hat(self) -> Style {
        match self {
            Style::Tail | Style::Bun => Style::Bob,
            Style::Swept => Style::Short,
            other => other,
        }
    }

    fn tied(self) -> bool {
        matches!(self, Style::Tail | Style::Bun)
    }

    /// How far inside where hair grows a point of the head is, m: above a line over the brow, round behind the ears and down to the
    /// nape, and behind wherever it's gone back to.
    fn within(self, p: Vec3) -> f32 {
        let within = p.y - hairline(p.z);
        match self {
            Style::Receding => within.min(0.056 - p.z - 0.5 * p.x.abs()),
            Style::Ring => within.min(1.708 - p.y).min(0.03 - p.z),
            _ => within,
        }
    }
}

/// What somebody has on their head.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hat {
    /// Knitted, turned up at the edge.
    Beanie,
    /// With a peak.
    Cap,
}

/// The middle of the head, which its hair's combed off, and of the jaw.
const CROWN: Vec3 = Vec3::new(0.0, 1.69, -0.015);
const JAW: Vec3 = Vec3::new(0.0, 1.575, 0.03);

/// How high up the head the hair starts at depth `z`.
fn hairline(z: f32) -> f32 {
    match z {
        z if z > 0.03 => 1.69 + (z - 0.03) * 0.25,
        z if z > -0.02 => 1.645 + (z + 0.02) * 0.9,
        _ => 1.575,
    }
}

/// The side of the head below the hair, round the ear.
fn bare_side(p: Vec3) -> bool {
    let ear = ((p.y - 1.632) / 0.034).powi(2) + ((p.z + 0.004) / 0.02).powi(2);
    (p.x.abs() > 0.055 && p.z > -0.035 && p.y < 1.612) || (ear < 1.0 && p.x.abs() > 0.06)
}

fn grows(p: Vec3, style: Style, seed: u32) -> bool {
    style.within(p) > -0.004 * noise(p * 120.0, seed) && !bare_side(p)
}

/// How much of the scalp's color is hair's, 0 to 1: it comes in over a centimeter and a half rather than all at
/// once, since the skin's colors are given at its vertices and a step between two of them shows as a staircase.
pub(crate) fn hair_cover(p: Vec3, style: Style) -> f32 {
    if style == Style::Bald || p.y < 1.56 || bare_side(p) {
        return 0.0;
    }
    // down the back the hair lies down over the hairline, so the shadow of it starts below there
    let below = 0.008 * ((-0.02 - p.z) / 0.03).clamp(0.0, 1.0);
    let t = ((style.within(p) + below) / 0.016).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How far inside a full beard a point of the face is, m: under a line from the ears to the corners of the mouth and along the jaw, and
/// over the lip, but not on the lips themselves.
fn bearded(p: Vec3) -> f32 {
    let cheek = 1.612 - 0.38 * p.z.clamp(0.0, 0.08);
    let jaw = (cheek - p.y).min(p.y - 1.529).min(p.z + 0.002);
    let lip = (1.594 - p.y).min(p.y - 1.572).min(0.03 - p.x.abs()).min(p.z - 0.07);
    let mouth = ((p.x / 0.024).powi(2) + ((p.y - 1.57) / 0.0085).powi(2)).sqrt() - 1.0;
    jaw.max(lip).min(if p.z > 0.06 { mouth * 0.0085 } else { 1.0 })
}

pub(crate) fn beard_cover(p: Vec3) -> f32 {
    let t = (bearded(p) / 0.007 + 0.3).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How far out the skin is from a point inside the head.
fn skin_from(anatomy: &Bounded, middle: Vec3, way: Vec3) -> f32 {
    let (mut near, mut far) = (0.0, 0.16);
    for _ in 0..15 {
        let mid = (near + far) * 0.5;
        if anatomy.depth(middle + way * mid) > 0.0 { near = mid } else { far = mid }
    }
    near
}

/// Where a tuft of hair comes out of the head, the points of it in pairs across it to its tip, which way it faces,
/// and what it's made of.
pub(crate) type Tuft = (Vec3, Vec<Vec3>, Vec3, Material);

/// All the hair there is on a head and a face.
pub(crate) fn tufts(template: &Template, looks: &Looks) -> Vec<Tuft> {
    const TUFTS: usize = 5600;
    const BEARD: usize = 2600;
    let anatomy = &template.quick;
    // each tuft draws from a stream of its own so they can be worked out at once: placing them all one after
    // another took about 50 ms (measured)
    let mut tufts: Vec<Tuft> = Vec::new();
    if looks.style != Style::Bald {
        tufts.par_extend((0..TUFTS).into_par_iter().filter_map(|i| tuft(anatomy, looks, Rng::new((looks.seed as u64 + 5).wrapping_add(i as u64 * 0x9E37_79B9)))));
        if looks.style.tied() {
            tied(anatomy, looks, &mut tufts);
        }
    }
    if looks.beard {
        tufts.par_extend((0..BEARD).into_par_iter().filter_map(|i| whisker(anatomy, looks, Rng::new((looks.seed as u64 + 77).wrapping_add(i as u64 * 0x9E37_79B9)))));
    }
    tufts
}

/// Moves a point out until it's this far off the skin.
fn clear(anatomy: &Bounded, p: &mut Vec3, off: f32) {
    // The skin uses the same deformation, so measure clearance before applying it.
    for _ in 0..4 {
        let depth = anatomy.depth(*p) + off;
        if depth <= 0.00001 {
            break;
        }
        *p += crate::carve::way_out(anatomy, *p) * depth;
    }
}

fn tuft(anatomy: &Bounded, looks: &Looks, mut rng: Rng) -> Option<Tuft> {
    /// Hair longer than this falls once it's over the head, to no lower than the jaw, m: longer would hang through the shoulders,
    /// which hair fixed to the head can't move out of the way of.
    const FALLS: f32 = 0.06;
    const LOWEST: f32 = 1.555;
    let way = rng.unit_vector();
    let near = skin_from(anatomy, CROWN, way).max(0.03);
    let root = CROWN + way * near;
    if !grows(root, looks.style, looks.seed) || looks.hat.is_some_and(|(hat, _)| looks.length <= FALLS && root.y > edge(hat, root.z) + 0.006) {
        return None;
    }
    let side = way.cross(Vec3::Y).normalize_or(Vec3::X);
    // combed back and down off the crown, with a will of its own here and there. Down the back of the head
    // "back" is straight out of it and leaves next to nothing along it, and the will of its own was all that
    // was left: there it falls down instead. What's tied up is drawn back tight to where it's tied
    let behind = (-way.z).clamp(0.0, 1.0);
    let (back, will) = if looks.style.tied() { (knot(anatomy) - root, 0.12) } else { (Vec3::new(way.x * 0.9, way.z.max(0.0) - 0.35 - 2.0 * behind, behind - 1.0), 0.8) };
    let stray = Vec3::new(noise(root * 45.0, looks.seed), noise(root * 45.0, looks.seed ^ 3), noise(root * 45.0, looks.seed ^ 9));
    let lies = (back.reject_from(way).normalize_or(side) + stray * will).reject_from(way).normalize_or(side);
    let top = ((root.y - 1.63) / 0.08).clamp(0.0, 1.0);
    // shorter close to the hairline, so it doesn't hang loose over the bare skin below it
    let edge = 0.3 + 0.7 * (looks.style.within(root) / 0.025).clamp(0.0, 1.0);
    let long = (0.011 + looks.length * (0.35 + 0.65 * top)) * edge * rng.range(0.75, 1.2);
    let wide = lies.cross(way) * rng.range(0.0009, 0.0021);
    let lift = way * rng.range(0.001, 0.0035);
    let shade = looks.hair * rng.range(0.7, 1.25);
    let stuff = Material::new(shade, 0.5, 0.0, Surface::Hair);
    // it bends over with the head under it, if not all the way
    let over = |t: f32| {
        let (sin, cos) = (0.75 * t * long / near).sin_cos();
        root + (way * (cos - 1.0) + lies * sin) * near + lies * 0.25 * t * long
    };
    let (middle, tip) = (over(0.5) + lift * 1.6, over(1.0) + lift);
    // no two catch the light together, or it'd shine like a helmet
    let normal = (way + lies * rng.range(-0.1, 0.6) + lies.cross(way) * rng.range(-0.5, 0.5)).normalize();
    let mut points = vec![root - wide * 0.4, root + wide * 0.4, middle - wide, middle + wide, tip];
    if looks.length > FALLS {
        // round the head until it's going down its side or back, then straight down a little out from it, cut
        // level at the jaw; it's wider, since there's more head to cover hanging than lying close
        let round = |angle: f32| root + (way * (angle.cos() - 1.0) + lies * angle.sin()) * near;
        let falling = |angle: f32| (lies * angle.cos() - way * angle.sin()).y < -0.7;
        // a tenth of a radian at a time, until it's going down or there's no more of it
        let most = long / near;
        let turned = (0..32).map(|k| (k as f32 * 0.1).min(most)).find(|&a| falling(a) || a >= most).unwrap_or(most);
        let (bent, off) = (round(turned * 0.5) + lift * 1.6, round(turned) + lift * 1.3);
        let out = (off - CROWN).with_y(0.0).normalize_or(lies);
        let fall = (Vec3::NEG_Y + out * 0.15).normalize() * (long - turned * near);
        let cut = |p: Vec3| p.with_y(p.y.max(LOWEST));
        let (hangs, end, wide) = (cut(off + fall * 0.5), cut(off + fall), wide * 2.0);
        points = vec![root - wide * 0.2, root + wide * 0.2, bent - wide * 0.5, bent + wide * 0.5, off - wide, off + wide, hangs - wide * 0.9, hangs + wide * 0.9, end];
    }
    for (k, p) in points.iter_mut().enumerate() {
        clear(anatomy, p, if k < 2 { 0.0 } else { 0.003 });
    }
    Some((root, points, normal, stuff))
}

/// Where hair's tied, on the back of the head.
fn knot(anatomy: &Bounded) -> Vec3 {
    let way = Vec3::new(0.0, 0.1, -1.0).normalize();
    CROWN + way * skin_from(anatomy, CROWN, way)
}

/// What's past where it's tied: a tail that hangs to the collar, or a ball of it.
fn tied(anatomy: &Bounded, looks: &Looks, tufts: &mut Vec<Tuft>) {
    let mut rng = Rng::new(looks.seed as u64 ^ 0x7A11);
    let root = knot(anatomy);
    let hair = |rng: &mut Rng| Material::new(looks.hair * rng.range(0.75, 1.2), 0.5, 0.0, Surface::Hair);
    if looks.style == Style::Bun {
        const ROUND: f32 = 0.029;
        let middle = root + Vec3::new(0.0, 0.004, -0.6 * ROUND);
        for k in 0..340 {
            // some of them inside it, or it's a shell that can be seen into where a tuft's missing
            let out = rng.unit_vector();
            let along = out.cross(rng.unit_vector()).normalize_or(Vec3::X);
            let round = if k % 4 == 0 { 0.5 } else { rng.range(0.9, 1.03) } * ROUND;
            let at = |angle: f32| middle + (out * angle.cos() + along * angle.sin()) * round * Vec3::new(1.0, 0.92, 0.85);
            let wide = out.cross(along) * 0.0022;
            tufts.push((root, vec![at(-0.5) - wide, at(-0.5) + wide, at(0.0) - wide, at(0.0) + wide, at(0.5)], out, hair(&mut rng)));
        }
        return;
    }
    let long = 0.12 + 0.05 * looks.own(6);
    for _ in 0..240 {
        let (round, off) = (rng.range(0.0, TAU), rng.f32().sqrt());
        let out = Vec3::new(round.cos(), 0.0, round.sin());
        let long = long * rng.range(0.8, 1.05);
        // out behind the head and over, then down, fullest a third of the way
        let at = |t: f32| {
            let full = 0.007 + 0.013 * (PI * (t * 0.85 + 0.08)).sin().powf(0.7);
            root + Vec3::new(0.0, 0.014 * (PI * (2.2 * t).min(1.0)).sin() - long * t.powf(1.4), -0.004 - 0.03 * (t * 3.0).min(1.0).sqrt()) + out * full * off
        };
        let wide = out.cross(Vec3::Y).normalize_or(Vec3::X) * 0.0022;
        let mut points: Vec<Vec3> = [0.0, 0.25, 0.5, 0.78].iter().flat_map(|&t| [at(t) - wide, at(t) + wide]).collect();
        points.push(at(1.0));
        tufts.push((root, points, (out + Vec3::NEG_Z * 0.3).normalize(), hair(&mut rng)));
    }
}

fn whisker(anatomy: &Bounded, looks: &Looks, mut rng: Rng) -> Option<Tuft> {
    let way = rng.unit_vector();
    let root = JAW + way * skin_from(anatomy, JAW, way);
    if bearded(root) < 0.001 {
        return None;
    }
    let lies = (Vec3::NEG_Y + way * 0.5 + rng.unit_vector() * 0.3).normalize();
    let long = rng.range(0.006, 0.013) * (bearded(root) / 0.012).clamp(0.4, 1.0);
    let wide = lies.cross(way).normalize_or(Vec3::X) * rng.range(0.0007, 0.0015);
    let (middle, tip) = (root + (way * 0.45 + lies * 0.4) * long, root + (way * 0.35 + lies) * long);
    let normal = (way + rng.unit_vector() * 0.4).normalize();
    let stuff = Material::new(looks.hair * rng.range(0.7, 1.2), 0.6, 0.0, Surface::Hair);
    Some((root, vec![root - wide, root + wide, middle - wide, middle + wide, tip], normal, stuff))
}

/// How far down a hat comes at depth `z`: over the tops of the ears, and lower behind.
fn edge(hat: Hat, z: f32) -> f32 {
    let (front, behind) = match hat {
        Hat::Beanie => (0.32, 0.42),
        Hat::Cap => (0.22, 0.3),
    };
    1.668 + if z > 0.0 { front * z } else { behind * z }
}

/// A piece of what's worn on a head: where on the head it goes with, its corners and the way each faces.
pub(crate) type Panel = (Vec3, [Vec3; 4], [Vec3; 4], Material);

pub(crate) fn hat(template: &Template, hat: Hat, color: Vec3) -> Vec<Panel> {
    const ROUND: usize = 24;
    const UP: usize = 7;
    let anatomy = &template.quick;
    let stuff = Material::new(color, 0.9, 0.0, if hat == Hat::Beanie { Surface::Knit } else { Surface::Tailored });
    let way = |k: usize, high: f32| { let (sin, cos) = (k as f32 / ROUND as f32 * TAU).sin_cos(); Vec3::new(sin * high.cos(), high.sin(), cos * high.cos()) };
    // from its edge, wherever that is on this side of the head, up to the top
    let from: Vec<f32> = (0..=ROUND)
        .map(|k| {
            let (mut low, mut high) = (-1.3, 1.3);
            for _ in 0..14 {
                let mid = (low + high) * 0.5;
                let at = CROWN + way(k, mid) * skin_from(anatomy, CROWN, way(k, mid));
                if at.y < edge(hat, at.z) { low = mid } else { high = mid }
            }
            low
        })
        .collect();
    // one row up the outside of a beanie's turned-up edge, and the rest over the head
    let rows: Vec<(f32, f32)> = match hat {
        Hat::Beanie => [(0.0, 0.007), (0.0, 0.012), (0.24, 0.0125), (0.25, 0.0085)].into_iter().chain((2..=UP).map(|r| { let t = r as f32 / UP as f32; (t, 0.0085 + 0.011 * t * t) })).collect(),
        Hat::Cap => (0..=UP).map(|r| { let t = r as f32 / UP as f32; (t, 0.006 + 0.007 * (PI * t.min(0.5)).sin()) }).collect(),
    };
    let point = |k: usize, (t, off): (f32, f32)| {
        let way = way(k, from[k] + (PI / 2.0 - from[k]) * t);
        (CROWN + way * (skin_from(anatomy, CROWN, way) + off), way)
    };
    let grid: Vec<Vec<(Vec3, Vec3)>> = rows.par_iter().map(|&row| (0..=ROUND).map(|k| point(k, row)).collect()).collect();
    let mut panels = Vec::new();
    for pair in grid.windows(2) {
        for k in 0..ROUND {
            let corners = [pair[0][k], pair[0][k + 1], pair[1][k + 1], pair[1][k]];
            let root = (corners[0].0 + corners[2].0) * 0.5;
            panels.push((root, corners.map(|c| c.0), corners.map(|c| c.1), stuff));
        }
    }
    if hat == Hat::Cap {
        // the peak, out from the front and bent down at the sides, seen from over it and from under
        const WIDE: usize = 4;
        let out = |k: i32, far: f32| {
            let at = grid[0][k.rem_euclid(ROUND as i32) as usize].0;
            let side = k as f32 / WIDE as f32;
            at + Vec3::new(0.0, -0.014 * far - 0.012 * side * side * (0.4 + far), 0.068 * far * (1.0 - 0.75 * side * side))
        };
        for k in -(WIDE as i32)..WIDE as i32 {
            for (near, far) in [(0.0, 0.5), (0.5, 1.0)] {
                let top = [out(k, near), out(k, far), out(k + 1, far), out(k + 1, near)];
                let under = Vec3::NEG_Y * 0.003;
                panels.push((top[0], top, [Vec3::Y; 4], stuff));
                panels.push((top[0], [top[3] + under, top[2] + under, top[1] + under, top[0] + under], [Vec3::NEG_Y; 4], stuff));
            }
        }
    }
    panels
}

/// The frames of a pair of glasses: a rim round each eye, a bridge, and an arm back to each ear.
pub(crate) fn glasses() -> MeshData {
    const ROUND: usize = 12;
    const THICK: f32 = 0.0013;
    let mut mesh = MeshData::default();
    let stuff = Material::new(Vec3::new(0.022, 0.02, 0.02), 0.35, 0.0, Surface::Plain);
    // a bar from one place to another, its front first, then its top, its underside and its back
    let mut bar = |a: Vec3, b: Vec3, up: Vec3, front: Vec3| {
        let (up, front) = (up * THICK, front * THICK);
        for (across, out) in [(up, front), (-front, up), (front, -up), (-up, -front)] {
            let base = mesh.vertices.len() as u32;
            for p in [a - across, b - across, b + across, a + across] {
                mesh.add_vertex(p + out, out.normalize(), stuff);
            }
            let facing = (b - a).cross(across * 2.0).dot(out) > 0.0;
            mesh.indices.extend(if facing { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] }.map(|i| base + i));
        }
    };
    let before = EYE.z + EYEBALL + 0.0125;
    for side in [1.0f32, -1.0] {
        // nearly square, and wrapped a little round the face
        let rim = |k: usize| {
            let (sin, cos) = (k as f32 / ROUND as f32 * TAU).sin_cos();
            let square = |v: f32| v.signum() * v.abs().powf(0.55);
            let x = EYE.x + 0.0235 * square(cos);
            Vec3::new(side * x, EYE.y - 0.002 + 0.0165 * square(sin), before - 3.2 * (x - 0.01).max(0.0).powi(2))
        };
        for k in 0..ROUND {
            let (a, b) = (rim(k), rim(k + 1));
            let up = (b - a).cross(Vec3::Z).normalize_or(Vec3::Y);
            bar(a, b, up, Vec3::Z);
        }
        let outer = Vec3::new(side * 0.0555, EYE.y + 0.004, before - 3.2 * 0.0455f32.powi(2));
        let (hinge, ear) = (Vec3::new(side * 0.0705, EYE.y + 0.005, 0.068), Vec3::new(side * 0.0755, EYE.y + 0.008, 0.008));
        bar(outer, hinge, Vec3::Y, Vec3::Z);
        bar(hinge, ear, Vec3::Y, Vec3::X * side);
    }
    bar(Vec3::new(-0.0095, EYE.y + 0.003, before), Vec3::new(0.0095, EYE.y + 0.003, before), Vec3::Y, Vec3::Z);
    mesh
}
