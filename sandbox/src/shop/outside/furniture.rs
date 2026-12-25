//! What stands in the streets: the blue lamp posts, bollards and bins, benches and tubs in the square, post boxes and bus stops,
//! cars along the kerb and the trees. Those in the photographs stand where they're seen; a few more lamps, bins and cars fill in
//! where nobody took one.

use super::cars;
use super::fascias::{self, Hand};
use super::ground::surface;
use super::scene::{boxed, Frame, Skin};
use super::works::{askew, paint, Sketch, Works};
use crate::shop::goods::ink;
use crate::shop::stuff;
use glengine::glam::{Quat, Vec3};
use glengine::physics::Rng;
use glengine::render::{Material, MeshData, Surface};
use glengine::{tube, Kit};
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::{Arc, Mutex, OnceLock};

const BLUE: Material = Material::new(Vec3::new(0.03, 0.085, 0.26), 0.4, 0.1, Surface::Plain);
const NAVY: Material = Material::new(Vec3::new(0.012, 0.025, 0.095), 0.4, 0.1, Surface::Plain);
const STEEL_GREY: Material = Material::new(Vec3::new(0.2, 0.21, 0.22), 0.5, 0.7, Surface::Plain);
const STEEL: Material = Material::new(Vec3::new(0.5, 0.51, 0.53), 0.3, 1.0, Surface::Metal);
const GOLD: Material = Material::new(Vec3::new(0.5, 0.34, 0.08), 0.4, 0.7, Surface::Plain);
/// Timber sleepers stood on end: orange-brown.
const SLEEPER: Material = Material::new(Vec3::new(0.3, 0.14, 0.055), 0.8, 0.0, Surface::Wood);
const SLEEPERS: Skin = Skin { outer: SLEEPER, inner: SLEEPER, edge: SLEEPER };
const HEDGE: Material = Material::new(Vec3::new(0.035, 0.11, 0.03), 0.8, 0.0, Surface::Foliage);
const HEDGES: Skin = Skin { outer: HEDGE, inner: HEDGE, edge: HEDGE };
const POST_RED: Material = Material::new(Vec3::new(0.42, 0.012, 0.012), 0.35, 0.0, Surface::Plain);

/// The middle of the High Street from Market Street to the ring road.
const HIGH_STREET: [(f32, f32); 18] = [
    (106.5, -16.6),
    (109.7, -18.2),
    (112.5, -17.3),
    (118.4, -13.4),
    (136.8, 1.9),
    (155.4, 17.3),
    (180.4, 39.7),
    (196.8, 55.1),
    (222.8, 81.8),
    (229.2, 88.3),
    (250.5, 113.0),
    (266.8, 131.7),
    (291.7, 157.3),
    (299.6, 164.9),
    (322.8, 187.4),
    (335.4, 196.9),
    (349.0, 208.2),
    (364.9, 224.6),
];

/// The place `along` metres down the High Street from the clock's end and `off` to the left of its middle, and the way it's going.
fn high_street(along: f32, off: f32) -> ((f32, f32), Vec3) {
    let mut left = along;
    let mut way = Vec3::X;
    let mut at = HIGH_STREET[0];
    for pair in HIGH_STREET.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let d = Vec3::new(b.0 - a.0, 0.0, b.1 - a.1);
        way = d.normalize();
        at = (a.0 + way.x * left.min(d.length()), a.1 + way.z * left.min(d.length()));
        if left <= d.length() {
            break;
        }
        left -= d.length();
    }
    ((at.0 + way.z * off, at.1 - way.x * off), way)
}

/// The space of something standing on the ground at `at` with its front to `out`.
fn stood(at: (f32, f32), out: Vec3) -> Frame {
    let out = Vec3::new(out.x, 0.0, out.z).normalize_or(Vec3::Z);
    Frame { origin: Vec3::new(at.0, surface(at.0, at.1), at.1), along: Vec3::Y.cross(out), out }
}

fn towards(from: (f32, f32), to: (f32, f32)) -> Vec3 {
    Vec3::new(to.0 - from.0, 0.0, to.1 - from.1)
}

/// The town's blue lamp posts: a stepped foot with gold rings, a tall shaft, and an arm with a scroll under it to each of `arms`,
/// turned round from the front, with a lantern like a bell on the end.
fn lamp(works: &mut Works, at: (f32, f32), out: Vec3, tall: f32, arms: &[f32]) {
    let frame = stood(at, out);
    let mut s = Sketch::new(frame);
    for (v, r, material) in [
        ([-0.1, 0.9], [0.13, 0.12], BLUE),
        ([0.9, 0.96], [0.14, 0.14], GOLD),
        ([0.96, 1.5], [0.105, 0.1], BLUE),
        ([1.5, 1.55], [0.12, 0.12], GOLD),
        ([1.55, tall], [0.075, 0.05], BLUE),
        ([tall, tall + 0.16], [0.06, 0.01], BLUE),
    ] {
        s.post((0.0, 0.0), v, r, 10, material);
    }
    for &turn in arms {
        let way = Quat::from_rotation_y(turn) * frame.out;
        let foot = frame.origin;
        // and a hook lower down, for a basket or a banner
        s.mesh.append(&tube(foot + Vec3::Y * 3.2, foot + Vec3::Y * 3.26 + way * 0.42, 0.014, 0.012, 5, BLUE));
        s.mesh.append(&tube(foot + Vec3::Y * 3.45, foot + Vec3::Y * 3.26 + way * 0.3, 0.012, 0.012, 5, BLUE));
        let place = |out: f32, up: f32| foot + way * out + Vec3::Y * up;
        // out and up from the shaft in a bow, and the curl that props it
        let bow: Vec<Vec3> = (0..=6).map(|k| k as f32 / 6.0).map(|t| place(1.05 * t, tall - 0.55 + 0.42 * (t * FRAC_PI_2).sin())).collect();
        let curl: Vec<Vec3> = (0..=8).map(|k| k as f32 / 8.0).map(|t| (t, 0.2 * (1.0 - 0.6 * t))).map(|(t, r)| place(0.32 + r * (PI + 5.0 * t).cos(), tall - 0.62 + r * (PI + 5.0 * t).sin())).collect();
        for (line, thick) in [(&bow, 0.025), (&curl, 0.014)] {
            for pair in line.windows(2) {
                s.mesh.append(&tube(pair[0], pair[1], thick, thick, 6, BLUE));
            }
        }
        let head = |from: f32, to: f32, a: f32, b: f32, material: Material| tube(place(1.05, from), place(1.05, to), a, b, 12, material);
        let top = tall - 0.13;
        s.mesh.append(&head(top - 0.12, top, 0.05, 0.03, BLUE));
        s.mesh.append(&head(top - 0.3, top - 0.12, 0.27, 0.06, BLUE));
        s.mesh.append(&head(top - 0.34, top - 0.3, 0.28, 0.27, BLUE));
        s.mesh.append(&head(top - 0.48, top - 0.33, 0.06, 0.14, Material::new(Vec3::new(0.6, 0.6, 0.56), 0.15, 0.0, Surface::Plain)));
    }
    works.thing(frame, [-0.1, 0.1], [-0.1, tall], [-0.1, 0.1], s, stuff::POST);
}

/// The thin ones among the benches in the square: a post drawn out to a spike, with a flat shade on a short arm.
fn spike(works: &mut Works, at: (f32, f32), out: Vec3) {
    let frame = stood(at, out);
    let mut s = Sketch::new(frame);
    s.post((0.0, 0.0), [-0.1, 1.0], [0.06, 0.06], 8, BLUE);
    s.post((0.0, 0.0), [1.0, 4.3], [0.045, 0.04], 8, BLUE);
    s.post((0.0, 0.0), [4.3, 5.1], [0.03, 0.006], 6, BLUE);
    s.mesh.append(&tube(frame.at(0.0, 4.12, 0.0), frame.at(0.0, 4.08, 0.62), 0.024, 0.02, 6, BLUE));
    for (v, r, material) in [([4.09, 4.14], [0.16, 0.05], BLUE), ([4.02, 4.09], [0.3, 0.16], BLUE), ([3.99, 4.02], [0.29, 0.3], BLUE), ([3.96, 3.99], [0.12, 0.17], paint(0xf2f1ea).material())] {
        s.post((0.0, 0.8), v, r, 14, material);
    }
    works.thing(frame, [-0.05, 0.05], [-0.1, 4.3], [-0.05, 0.05], s, stuff::POST);
}

/// The town's camera, on a stout column with a square foot and a ring of spikes to stop anybody going up it.
fn watcher(works: &mut Works, at: (f32, f32), out: Vec3) {
    let frame = stood(at, out);
    let mut s = Sketch::new(frame);
    s.all_round([-0.25, 0.25], [-0.1, 1.2], [-0.25, 0.25], NAVY);
    s.all_round([-0.258, 0.258], [1.08, 1.12], [-0.258, 0.258], GOLD);
    // the shoulders between its square foot and the round of the column
    for turn in 0..4 {
        let side = Quat::from_rotation_y(FRAC_PI_2 * turn as f32);
        let mut f = Sketch::new(Frame { along: side * frame.along, out: side * frame.out, ..frame });
        f.face(&[[-0.25, 1.2, 0.25], [0.25, 1.2, 0.25], [0.1, 1.42, 0.1], [-0.1, 1.42, 0.1]], NAVY);
        s.append(f);
    }
    for (v, r, material) in [
        ([1.4, 3.3], [0.125, 0.12], NAVY),
        ([3.3, 3.36], [0.14, 0.14], GOLD),
        ([3.36, 3.5], [0.12, 0.12], NAVY),
        ([3.5, 3.56], [0.14, 0.14], GOLD),
        ([3.56, 5.3], [0.105, 0.095], NAVY),
        ([5.3, 6.1], [0.055, 0.05], Material { metallic: 0.8, ..STEEL_GREY }),
    ] {
        s.post((0.0, 0.0), v, r, 12, material);
    }
    for k in 0..22 {
        let way = Quat::from_rotation_y(TAU * k as f32 / 22.0) * frame.out;
        let from = frame.origin + Vec3::Y * 4.85;
        s.mesh.append(&tube(from + way * 0.09, from + way * 0.32 + Vec3::Y * 0.13, 0.011, 0.009, 4, NAVY));
        s.mesh.append(&tube(from + way * 0.32 + Vec3::Y * 0.13, from + way * 0.5 - Vec3::Y * 0.02, 0.009, 0.004, 4, NAVY));
    }
    s.all_round([0.11, 0.2], [2.55, 2.95], [-0.12, 0.12], STEEL_GREY);
    let white = paint(0xe4e6e4).material();
    s.all_round([-0.1, 0.1], [6.12, 6.32], [-0.32, 0.36], white);
    s.all_round([-0.12, 0.12], [6.32, 6.34], [-0.34, 0.46], white);
    s.front([-0.07, 0.07], [6.15, 6.29], 0.362, Material::new(Vec3::splat(0.01), 0.08, 0.0, Surface::Plain));
    works.thing(frame, [-0.25, 0.25], [-0.1, 5.3], [-0.25, 0.25], s, stuff::POST);
}

/// The taller grey-blue ones on the roads round the shop, with a flat head on a plain arm.
fn road_lamp(works: &mut Works, at: (f32, f32), toward: (f32, f32)) {
    let frame = stood(at, towards(at, toward));
    let mut s = Sketch::new(frame);
    s.post((0.0, 0.0), [-0.1, 1.2], [0.1, 0.1], 10, BLUE);
    s.post((0.0, 0.0), [1.2, 8.0], [0.075, 0.045], 8, BLUE);
    s.mesh.append(&tube(frame.at(0.0, 7.95, 0.0), frame.at(0.0, 8.25, 1.5), 0.035, 0.03, 6, BLUE));
    s.all_round([-0.13, 0.13], [8.2, 8.32], [1.35, 2.05], Material::new(Vec3::new(0.42, 0.43, 0.44), 0.45, 0.3, Surface::Plain));
    works.thing(frame, [-0.08, 0.08], [-0.1, 8.0], [-0.08, 0.08], s, stuff::POST);
}

fn bollard(works: &mut Works, at: (f32, f32), body: Material, band: Material) {
    let frame = stood(at, Vec3::Z);
    let mut s = Sketch::new(frame);
    for (v, r, material) in [([-0.1, 0.12], [0.11, 0.1], body), ([0.12, 0.84], [0.075, 0.075], body), ([0.84, 0.89], [0.085, 0.085], band), ([0.89, 0.97], [0.075, 0.08], body), ([0.97, 1.05], [0.08, 0.02], body)] {
        s.post((0.0, 0.0), v, r, 10, material);
    }
    works.thing(frame, [-0.075, 0.075], [-0.1, 1.05], [-0.075, 0.075], s, stuff::POST);
}

fn bollards(works: &mut Works, from: (f32, f32), to: (f32, f32), count: usize) {
    for k in 0..count {
        let t = k as f32 / (count - 1) as f32;
        bollard(works, (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t), NAVY, BLUE);
    }
}

/// A railing of two rails and posts between two points.
fn railing(works: &mut Works, a: (f32, f32), b: (f32, f32), height: f32, material: Material) {
    let long = (b.0 - a.0).hypot(b.1 - a.1);
    let lengths = (long / 2.0).ceil().max(1.0) as usize;
    let at = |k: usize| {
        let t = k as f32 / lengths as f32;
        (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
    };
    for k in 0..lengths {
        let (p, q) = (at(k), at(k + 1));
        let (from, to) = (Vec3::new(p.0, surface(p.0, p.1), p.1), Vec3::new(q.0, surface(q.0, q.1), q.1));
        let frame = stood(p, Vec3::new(p.1 - q.1, 0.0, q.0 - p.0));
        let mut s = Sketch::new(frame);
        for foot in [from, to] {
            s.mesh.append(&tube(foot - Vec3::Y * 0.1, foot + Vec3::Y * height, 0.03, 0.03, 6, material));
        }
        for h in [height, 0.55 * height] {
            s.mesh.append(&tube(from + Vec3::Y * h, to + Vec3::Y * h, 0.022, 0.022, 5, material));
        }
        works.thing(frame, [0.0, long / lengths as f32], [(to.y - from.y).min(0.0), height + (to.y - from.y).max(0.0)], [-0.03, 0.03], s, stuff::RAILING);
    }
}

/// A stretch of timber sleepers on end, `high` tall, with a hedge on it, from `a` to `b`.
fn planter(works: &mut Works, a: (f32, f32), b: (f32, f32), inside: (f32, f32), high: f32) {
    let length = (b.0 - a.0).hypot(b.1 - a.1);
    let frame = Frame::between(a, b, inside);
    let base = surface(a.0, a.1).min(surface(b.0, b.1)) - 0.5;
    let (u, v, w) = ([0.0, length], [base, base + 0.5 + high], [-0.4, 0.0]);
    let mut s = Sketch::new(frame);
    boxed(&mut s.mesh, frame, u, v, w, SLEEPERS);
    boxed(&mut s.mesh, frame, [0.1, length - 0.1], [v[1], v[1] + 0.8], [-0.7, -0.1], HEDGES);
    works.thing(frame, u, v, w, s, stuff::behind(SLEEPER));
}

/// Round tubs stacked smaller and smaller, each full of flowers over its rim.
fn tubs(works: &mut Works, at: (f32, f32)) {
    let frame = stood(at, Vec3::Z);
    let mut s = Sketch::new(frame);
    let earth = Material::new(Vec3::new(0.05, 0.07, 0.03), 0.9, 0.0, Surface::Foliage);
    let mut rng = Rng::new((at.0 * 31.0 + at.1 * 17.0).abs() as u64 + 1);
    for a in [0.4, 1.97, 3.54, 5.11] {
        s.post((0.4 * f32::cos(a), 0.4 * f32::sin(a)), [-0.1, 0.12], [0.13, 0.13], 8, NAVY);
    }
    for k in 0..6 {
        let (v, r) = (0.08 + 0.285 * k as f32, 0.64 - 0.082 * k as f32);
        s.post((0.0, 0.0), [v, v + 0.24], [0.8 * r, r], 18, NAVY);
        s.post((0.0, 0.0), [v + 0.24, v + 0.285], [r + 0.03, r + 0.03], 18, NAVY);
        s.post((0.0, 0.0), [v + 0.285, v + 0.33], [r - 0.02, 0.7 * r], 14, earth);
        bedding(&mut s, &mut rng, v + 0.3, (r + 0.03, r + 0.03), true, (420.0 * r) as usize, &[0xd8401e, 0xe0701c, 0xc8202a, 0xd8401e]);
    }
    works.thing(frame, [-0.46, 0.46], [-0.1, 1.8], [-0.46, 0.46], s, stuff::PLANTER);
}

/// A bench of grey boards in a rim of steel tube that dips in the middle, with a hoop at one end, on three blue drums.
fn bench(works: &mut Works, at: (f32, f32), out: Vec3) {
    let frame = stood(at, out);
    let mut s = Sketch::new(frame);
    let sag = |u: f32| 0.44 + 0.1 * (u / 1.35).powi(2);
    let boards = Material::new(Vec3::new(0.085, 0.079, 0.07), 0.9, 0.0, Surface::Wood);
    let places: Vec<f32> = (0..=12).map(|k| -1.35 + 0.225 * k as f32).collect();
    for pair in places.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        for k in 0..4 {
            let w = -0.215 + 0.112 * k as f32;
            s.face(&[[a, sag(a), w + 0.1], [b, sag(b), w + 0.1], [b, sag(b), w], [a, sag(a), w]], boards);
            s.face(&[[a, sag(a) - 0.03, w], [b, sag(b) - 0.03, w], [b, sag(b) - 0.03, w + 0.1], [a, sag(a) - 0.03, w + 0.1]], boards);
        }
        for w in [-0.245, 0.245] {
            s.mesh.append(&tube(frame.at(a, sag(a) - 0.01, w), frame.at(b, sag(b) - 0.01, w), 0.022, 0.022, 7, STEEL));
        }
    }
    let end = sag(1.35) - 0.01;
    s.mesh.append(&tube(frame.at(-1.35, end, -0.245), frame.at(-1.35, end, 0.245), 0.022, 0.022, 7, STEEL));
    let hoop: Vec<Vec3> = (0..=8).map(|k| PI * k as f32 / 8.0).map(|a| frame.at(1.35 + 0.1 * a.sin(), end + 0.24 * a.sin(), -0.245 * a.cos())).collect();
    for pair in hoop.windows(2) {
        s.mesh.append(&tube(pair[0], pair[1], 0.022, 0.022, 7, STEEL));
    }
    for u in [-0.95, 0.0, 0.95] {
        s.post((u, 0.0), [-0.05, 0.3], [0.1, 0.1], 12, NAVY);
        s.post((u, 0.0), [0.3, sag(u) - 0.03], [0.06, 0.1], 10, STEEL);
    }
    works.thing(frame, [-1.35, 1.35], [0.0, 0.47], [-0.26, 0.26], s, stuff::RAILING);
}

/// A heavy old one of thick planks, with a back.
fn plank_bench(works: &mut Works, at: (f32, f32), out: Vec3, up: f32) {
    let mut frame = stood(at, out);
    frame.origin.y += up;
    let mut s = Sketch::new(frame);
    let planks = Material::new(Vec3::new(0.19, 0.165, 0.135), 0.9, 0.0, Surface::Wood);
    for u in [-0.72, 0.72] {
        s.all_round([u - 0.07, u + 0.07], [0.0, 0.4], [-0.26, 0.26], planks);
        s.all_round([u - 0.05, u + 0.05], [0.4, 0.86], [-0.27, -0.19], planks);
    }
    for w in [-0.16, 0.08] {
        s.all_round([-0.95, 0.95], [0.4, 0.47], [w - 0.11, w + 0.11], planks);
    }
    s.all_round([-0.95, 0.95], [0.64, 0.86], [-0.19, -0.13], planks);
    works.thing(frame, [-0.95, 0.95], [0.0, 0.47], [-0.27, 0.2], s, stuff::TIMBER);
    works.thing(frame, [-0.95, 0.95], [0.47, 0.86], [-0.27, -0.13], Sketch::new(frame), stuff::TIMBER);
}

/// The paved level in front of Subway, which the pavement falls away from: a brick wall that's a kerb by the door and up to the knee
/// at the corner, and glass between steel posts on it under a red-brown rail.
fn terrace(works: &mut Works) {
    const LEVEL: f32 = -1.12;
    // the building's front from its door to the corner and a little way round it, and the wall from in front of the door
    let (door, corner, round) = ((75.0, -31.6), (70.42, -37.23), (69.4, -37.3));
    let edge = [(78.6, -36.3), (72.4, -41.0), round];
    let paving = Material::new(Vec3::new(0.2, 0.168, 0.138), 0.85, 0.0, Surface::Setts);
    for ring in [&[door, edge[0], edge[1], corner][..], &[corner, edge[1], round][..]] {
        let top: Vec<Vec3> = ring.iter().map(|p| Vec3::new(p.0, LEVEL, p.1)).collect();
        let mut mesh = MeshData::default();
        let turned: Vec<Vec3> = if (top[1] - top[0]).cross(top[2] - top[0]).y < 0.0 { top.iter().rev().copied().collect() } else { top.clone() };
        mesh.add_polygon(&turned, Vec3::Y, paving);
        // its edge by the door, where there's no wall
        let (a, b) = (top[0], top[1]);
        let out = (b - a).cross(Vec3::Y).normalize();
        super::letters::face(&mut mesh, [a - Vec3::Y * 0.4, b - Vec3::Y * 0.4, b, a], if out.x > 0.0 { out } else { -out }, paving);
        let points: Vec<Vec3> = top.iter().flat_map(|&p| [p, p - Vec3::Y * 1.2]).collect();
        works.convex(&points, mesh, stuff::TARMAC);
    }
    let brick = super::works::Facing::Brick(0x7d3f30);
    let rail = Material::new(Vec3::new(0.16, 0.035, 0.02), 0.4, 0.0, Surface::Plain);
    for pair in edge.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let long = (b.0 - a.0).hypot(b.1 - a.1);
        // seen from outside, which is on the right going round this way
        let frame = Frame { origin: Vec3::new(a.0, LEVEL, a.1), along: towards(a, b).normalize(), out: Vec3::Y.cross(towards(a, b)).normalize() };
        let frame = if frame.out.dot(towards(corner, a)) < 0.0 { Frame { out: -frame.out, ..frame } } else { frame };
        let low = surface(a.0, a.1).min(surface(b.0, b.1)) - LEVEL - 0.4;
        let mut s = Sketch::new(frame);
        s.all_round([0.0, long], [low, 0.05], [-0.23, 0.0], brick.material());
        s.all_round([-0.01, long + 0.01], [0.05, 0.12], [-0.25, 0.02], super::works::Facing::Brick(0x4a3d3c).material());
        works.thing(frame, [0.0, long], [low, 0.12], [-0.23, 0.0], s, brick.stuff());
        let lengths = (long / 1.35).round() as usize;
        for k in 0..lengths {
            let (from, to) = (long * k as f32 / lengths as f32, long * (k + 1) as f32 / lengths as f32);
            let mut s = Sketch::new(frame);
            s.all_round([from, from + 0.045], [0.12, 1.08], [-0.14, -0.095], STEEL);
            if k + 1 == lengths {
                s.all_round([to - 0.045, to], [0.12, 1.08], [-0.14, -0.095], STEEL);
            }
            s.mesh.append(&tube(frame.at(from - 0.02, 1.11, -0.117), frame.at(to + 0.02, 1.11, -0.117), 0.03, 0.03, 8, rail));
            works.thing(frame, [from, to], [1.05, 1.14], [-0.15, -0.09], s, stuff::RAILING);
            works.pane(frame, [from + 0.09, to - 0.045], [0.2, 0.98], -0.117);
        }
    }
    for (at, out) in [((76.4, -35.4), Vec3::new(0.77, 0.0, -0.64)), ((74.2, -37.4), Vec3::new(0.77, 0.0, -0.64))] {
        plank_bench(works, at, out, LEVEL - surface(at.0, at.1));
    }
}

/// A square litter bin, dark blue with a gold band.
fn bin(works: &mut Works, at: (f32, f32), out: Vec3) {
    let frame = stood(at, out);
    let mut s = Sketch::new(frame);
    s.all_round([-0.27, 0.27], [0.0, 1.05], [-0.27, 0.27], NAVY);
    s.all_round([-0.31, 0.31], [1.05, 1.13], [-0.31, 0.31], NAVY);
    s.all_round([-0.275, 0.275], [0.66, 0.68], [-0.275, 0.275], GOLD);
    for corner in [(-0.27, 0.27), (0.27, -0.27)] {
        let mut f = Sketch::new(askew(frame, corner, (-corner.0, corner.1)));
        f.front([0.09, 0.45], [0.78, 0.96], 0.004, Material::new(Vec3::splat(0.008), 0.9, 0.0, Surface::Plain));
        fascias::centred(&mut f, "LITTER", [0.06, 0.48], (0.48, 0.005), 0.1, Hand::Bold, GOLD, 0.0);
        s.append(f);
    }
    works.thing(frame, [-0.27, 0.27], [0.0, 1.13], [-0.27, 0.27], s, stuff::SHEET);
}

/// A pillar box.
fn post_box(works: &mut Works, at: (f32, f32), out: Vec3) {
    let frame = stood(at, out);
    let mut s = Sketch::new(frame);
    let black = paint(0x141416).material();
    for (v, r, material) in [([-0.05, 0.16], [0.24, 0.24], black), ([0.16, 1.28], [0.225, 0.225], POST_RED), ([1.28, 1.34], [0.25, 0.265], POST_RED), ([1.34, 1.42], [0.265, 0.24], POST_RED), ([1.42, 1.52], [0.24, 0.1], POST_RED), ([1.52, 1.55], [0.1, 0.02], POST_RED)] {
        s.post((0.0, 0.0), v, r, 18, material);
    }
    s.boxed([-0.13, 0.13], [1.08, 1.13], [0.2, 0.231], black);
    s.boxed([-0.09, 0.09], [0.72, 0.98], [0.2, 0.232], paint(0xf0eee6).material());
    works.thing(frame, [-0.2, 0.2], [-0.05, 1.5], [-0.2, 0.2], s, stuff::COLUMN);
}

/// Round-topped hoops to lock bicycles to.
fn hoops(works: &mut Works, from: (f32, f32), step: (f32, f32), count: usize) {
    for k in 0..count {
        let at = (from.0 + step.0 * k as f32, from.1 + step.1 * k as f32);
        let frame = stood(at, Vec3::new(step.0, 0.0, step.1));
        let mut s = Sketch::new(frame);
        for u in [-0.36, 0.36] {
            s.post((u, 0.0), [-0.05, 0.6], [0.025, 0.025], 7, NAVY);
        }
        let line: Vec<Vec3> = (0..=8).map(|k| PI * k as f32 / 8.0).map(|a| frame.at(-0.36 * a.cos(), 0.6 + 0.2 * a.sin(), 0.0)).collect();
        for pair in line.windows(2) {
            s.mesh.append(&tube(pair[0], pair[1], 0.025, 0.025, 7, NAVY));
        }
        works.thing(frame, [-0.38, 0.38], [0.0, 0.8], [-0.025, 0.025], s, stuff::RAILING);
    }
}

/// A bus stop's pole with its flag.
fn bus_stop(works: &mut Works, at: (f32, f32), out: Vec3) {
    let frame = stood(at, out);
    let mut s = Sketch::new(frame);
    s.post((0.0, 0.0), [-0.1, 2.9], [0.04, 0.04], 8, STEEL_GREY);
    s.all_round([0.04, 0.5], [2.3, 2.85], [-0.015, 0.015], paint(0xf0f0ee).material());
    s.all_round([0.06, 0.48], [2.58, 2.82], [-0.018, 0.018], paint(0x1f5fa8).material());
    fascias::centred(&mut s, "Bus Stop", [0.07, 0.47], (2.44, 0.017), 0.07, Hand::Bold, paint(0x1f5fa8).material(), 0.0);
    s.all_round([-0.16, 0.16], [1.1, 1.7], [0.04, 0.07], paint(0x1f3f6a).material());
    s.front([-0.13, 0.13], [1.14, 1.66], 0.072, paint(0xf4f2ec).material());
    works.thing(frame, [-0.05, 0.05], [-0.1, 2.9], [-0.05, 0.05], s, stuff::POST);
}

/// A round sign on a pole: white on blue, with an arrow to one side.
fn turn_sign(works: &mut Works, at: (f32, f32), out: Vec3, left: bool) {
    let frame = stood(at, out);
    let mut s = Sketch::new(frame);
    s.post((0.0, 0.0), [-0.1, 2.9], [0.035, 0.035], 8, STEEL_GREY);
    let disc = |r: f32, w: f32| -> Vec<[f32; 3]> { (0..20).map(|k| TAU * k as f32 / 20.0).map(|a| [r * a.cos(), 2.55 + r * a.sin(), w]).collect() };
    let (white, blue) = (paint(0xf4f4f2).material(), paint(0x1c5fb0).material());
    s.face(&disc(0.3, 0.05), white);
    s.face(&disc(0.28, 0.052), blue);
    let mut back = disc(0.3, 0.045);
    back.reverse();
    s.face(&back, STEEL_GREY);
    let way = if left { -1.0 } else { 1.0 };
    let bar = [[-0.17 * way, 2.52, 0.055], [0.06 * way, 2.52, 0.055], [0.06 * way, 2.58, 0.055], [-0.17 * way, 2.58, 0.055]];
    let point = [[0.04 * way, 2.43, 0.055], [0.19 * way, 2.55, 0.055], [0.04 * way, 2.67, 0.055]];
    for shape in [&bar[..], &point[..]] {
        let mut shape = shape.to_vec();
        if left {
            shape.reverse();
        }
        s.face(&shape, white);
    }
    works.thing(frame, [-0.04, 0.04], [-0.1, 2.9], [-0.04, 0.04], s, stuff::POST);
}

/// A board folded out on the pavement with what's on today.
fn board(works: &mut Works, at: (f32, f32), out: Vec3, words: [&str; 3]) {
    let frame = stood(at, out);
    let mut s = Sketch::new(frame);
    let (black, chalk) = (paint(0x1b1c1d).material(), paint(0xe8e4d8).material());
    for front in [true, false] {
        let mut f = Sketch::new(if front { frame } else { Frame { along: -frame.along, out: -frame.out, ..frame } });
        f.face(&[[-0.3, 0.0, 0.27], [0.3, 0.0, 0.27], [0.3, 1.0, 0.03], [-0.3, 1.0, 0.03]], paint(0x7a5232).material());
        f.face(&[[-0.26, 0.1, 0.25], [0.26, 0.1, 0.25], [0.26, 0.96, 0.044], [-0.26, 0.96, 0.044]], black);
        s.append(f);
    }
    let mut lines = Sketch::new(Frame { origin: frame.at(0.0, 0.0, 0.0), ..frame });
    for (k, words) in words.into_iter().enumerate() {
        let v = 0.74 - 0.2 * k as f32;
        fascias::centred(&mut lines, words, [-0.24, 0.24], (v, 0.052 + 0.24 * (1.0 - v)), 0.1, if k == 0 { Hand::Script } else { Hand::Light }, chalk, 0.0);
    }
    s.append(lines);
    works.thing(frame, [-0.28, 0.28], [0.0, 1.0], [-0.14, 0.14], s, stuff::STOOL);
}

/// A white concrete hexagon with clipped box in it, 2 m across.
fn hexagon(works: &mut Works, at: (f32, f32)) {
    let frame = stood(at, Vec3::Z);
    let mut s = Sketch::new(frame);
    let white = Material::new(Vec3::splat(0.62), 0.9, 0.0, Surface::Stone);
    s.post((0.0, 0.0), [-0.1, 0.14], [0.86, 0.86], 6, paint(0x1a1b1c).material());
    s.post((0.0, 0.0), [0.14, 0.75], [0.96, 1.05], 6, white);
    s.post((0.0, 0.0), [0.7, 1.08], [0.88, 0.82], 6, HEDGE);
    works.thing(frame, [-0.75, 0.75], [-0.1, 1.0], [-0.75, 0.75], s, stuff::PLANTER);
}

/// A rectangular tub of rough concrete with bedding in it.
fn trough(works: &mut Works, at: (f32, f32), out: Vec3) {
    let frame = stood(at, out);
    let mut s = Sketch::new(frame);
    let rough = Material::new(Vec3::new(0.36, 0.31, 0.24), 0.95, 0.0, Surface::Stone);
    s.all_round([-1.0, 1.0], [-0.1, 0.55], [-0.45, 0.45], rough);
    s.all_round([-0.9, 0.9], [0.5, 0.58], [-0.36, 0.36], HEDGE);
    let mut rng = Rng::new(at.0.abs() as u64 + 3);
    bedding(&mut s, &mut rng, 0.6, (0.92, 0.38), false, 600, &[0xf1c40f, 0xc8202a, 0x8a4ab0, 0xf4f2ec]);
    works.thing(frame, [-1.0, 1.0], [-0.1, 0.6], [-0.45, 0.45], s, stuff::PLANTER);
}

/// A three-cornered spray of leaves or petals any way round, seen from both sides and lit as if it faced `out`.
pub fn spray(mesh: &mut MeshData, rng: &mut Rng, at: Vec3, out: Vec3, wide: f32, material: Material) {
    let across = rng.unit_vector() * wide;
    let up = across.cross(rng.unit_vector()).normalize_or(Vec3::Y) * wide * rng.range(0.9, 1.5);
    let base = mesh.vertices.len() as u32;
    for p in [at - across, at + across, at + up] {
        mesh.add_vertex(p, out, material);
    }
    mesh.indices.extend([0, 1, 2, 0, 2, 1].map(|k| base + k));
}

/// Bedding over a bed `wide` and `deep` from its middle, at `v` in the sketch's space: leaves, and flowers in among them of `bloom`.
fn bedding(s: &mut Sketch, rng: &mut Rng, v: f32, (wide, deep): (f32, f32), round: bool, count: usize, bloom: &[u32]) {
    for k in 0..count {
        let (a, r) = (rng.range(0.0, TAU), rng.f32().sqrt());
        let (x, z) = if round { (r * a.cos(), r * a.sin()) } else { (rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)) };
        let out = Vec3::new(x * 0.8, 0.8, z * 0.8).normalize();
        let flower = k % 5 < 2;
        let at = s.frame.at(x * wide, v + if flower { 0.09 } else { 0.04 } + rng.range(-0.02, 0.05) - 0.05 * r, z * deep);
        let color = if flower { ink(bloom[(rng.f32() * bloom.len() as f32) as usize % bloom.len()]) * 0.75 } else { ink([0x3f5a24, 0x55702c, 0x2f4420][k % 3]) * rng.range(0.5, 0.9) };
        let wide = if flower { rng.range(0.013, 0.024) } else { rng.range(0.022, 0.045) };
        spray(&mut s.mesh, rng, at, out, wide, Material::new(color, 0.8, 0.0, if flower { Surface::Plain } else { Surface::Foliage }));
    }
}

/// A lump of leaves: a ball pushed in and out all over.
pub fn clump(mesh: &mut MeshData, rng: &mut Rng, at: Vec3, size: f32, material: Material) {
    let (around, rings) = (6, 4);
    let points: Vec<Vec3> = (0..=rings)
        .flat_map(|ring| (0..around).map(move |k| (ring, k)))
        .map(|(ring, k)| {
            let (phi, theta) = (PI * ring as f32 / rings as f32, TAU * k as f32 / around as f32);
            Vec3::new(phi.sin() * theta.cos(), 0.8 * phi.cos(), phi.sin() * theta.sin())
        })
        .collect();
    let points: Vec<Vec3> = points.into_iter().map(|p| p * size * rng.range(0.75, 1.2)).collect();
    let base = mesh.vertices.len() as u32;
    for &p in &points {
        mesh.add_vertex(at + p, (p + Vec3::Y * 0.25 * size).normalize_or(Vec3::Y), material);
    }
    for ring in 0..rings {
        for k in 0..around {
            let (a, b) = (ring * around + k, ring * around + (k + 1) % around);
            let (c, d) = (a + around, b + around);
            mesh.indices.extend([a, b, d, a, d, c].map(|i| base + i as u32));
        }
    }
}

/// Which of `cars::SHAPES` each of the parked cars is, its paint, and a plate that's nobody's: no real one has an I or a Q in it.
const CARS: [(usize, u32, &str); 12] = [
    (0, 0xe8e8e6, "BQ12 IZV"),
    (1, 0x8a8f96, "BI16 QOA"),
    (2, 0x1a1b1e, "BQ19 IKR"),
    (0, 0x9a1a1e, "BI08 QDS"),
    (3, 0x2a2d33, "BQ15 IWE"),
    (2, 0xb9bdc3, "BI70 QNT"),
    (1, 0x1b3566, "BQ65 IGU"),
    (4, 0x4a4f57, "BI13 QHP"),
    (5, 0xececea, "BQ21 IFX"),
    (0, 0x3f7fae, "BI17 QAM"),
    (1, 0x141517, "BQ14 IYC"),
    (2, 0x6d2226, "BI67 QLJ"),
];

pub fn paint_of(pick: usize) -> u32 {
    CARS[pick % CARS.len()].1
}

pub fn car_key(pick: usize) -> u64 {
    0xCA4_0000 + (pick % CARS.len()) as u64
}

/// One of them, put together.
pub fn made_car(pick: usize) -> Kit {
    let (shape, color, plate) = CARS[pick % CARS.len()];
    super::shopfronts::boxed_up(cars::parked(&cars::SHAPES[shape], ink(color) * 0.8, plate), stuff::PARKED)
}

/// The same for wherever one's left standing, made the once, and what it's shared by.
pub fn car(pick: usize) -> (u64, Arc<Kit>) {
    static MADE: OnceLock<Mutex<HashMap<u64, Arc<Kit>>>> = OnceLock::new();
    let key = car_key(pick);
    let mut made = MADE.get_or_init(Default::default).lock().unwrap();
    (key, made.entry(key).or_insert_with(|| Arc::new(made_car(pick))).clone())
}

/// Leaves one at the kerb, facing `way`.
fn parked(works: &mut Works, at: (f32, f32), way: Vec3, pick: usize) {
    let (key, kit) = car(pick);
    // on the road, which is a kerb's height down from the lie of the land
    let mut frame = stood(at, way);
    frame.origin.y -= 0.11;
    works.stand(key, &kit, frame, (0.0, 0.0, 0.0), 0.0);
}

pub fn works() -> Works {
    let mut works = Works::default();
    round_the_shop(&mut works);
    square(&mut works);
    down_the_street(&mut works);
    cars_in_the_bays(&mut works);
    off_the_street(&mut works);
    trees(&mut works);
    works
}

/// Bath Road and Crown Lane.
fn round_the_shop(works: &mut Works) {
    for z in [-60.0, -34.0, -8.0, 18.0, 44.0, 70.0] {
        road_lamp(works, (-43.5, z), (-49.0, z));
    }
    railing(works, (-41.5, -44.0), (-41.0, -21.0), 1.1, STEEL_GREY);
    railing(works, (-41.0, -21.0), (-40.5, 0.0), 1.1, STEEL_GREY);
    planter(works, (-40.0, 8.0), (-40.0, 33.0), (-30.0, 20.0), 0.9);
    planter(works, (-37.0, 43.0), (-37.0, 72.0), (-30.0, 50.0), 0.9);
    for x in [-24.0, -2.0, 20.0, 44.0] {
        road_lamp(works, (x, -41.0), (x, -47.0));
    }
    railing(works, (-25.0, -41.0), (-37.0, -41.5), 1.1, BLUE);
    hoops(works, (-30.0, -46.4), (-2.0, 0.0), 3);
    hoops(works, (52.0, -40.6), (1.0, 0.0), 3);
    hoops(works, (71.6, -41.8), (-0.9, 0.0), 2);
    // where to pay for parking, a bench, and the bus stop
    works.block(stood((69.6, -41.2), Vec3::NEG_Z), [-0.4, 0.4], [-0.1, 1.35], [-0.14, 0.14], NAVY, stuff::SHEET);
    bench(works, (67.6, -40.9), Vec3::NEG_Z);
    bin(works, (65.4, -40.8), Vec3::NEG_Z);
    bus_stop(works, (66.4, -43.6), Vec3::NEG_X);
    road_lamp(works, (69.1, -43.3), (69.6, -47.0));
    turn_sign(works, (82.4, -48.6), Vec3::new(1.0, 0.0, 0.8), true);
    // low walls down both sides of the way in from Bell Street, where the ground beside it stands higher or lower than it
    let brick = super::works::Facing::Brick(0x8f4a36);
    for x in [0.82, 6.6] {
        for k in 0..3 {
            let (z0, z1) = (48.3 + 3.9 * k as f32, 48.3 + 3.9 * (k + 1) as f32);
            let ends = [surface(x + 0.14, z0), surface(x + 0.14, z1), surface(3.85, z0)];
            let (low, high) = (ends.iter().copied().fold(f32::MAX, f32::min) - 0.8, ends.iter().copied().fold(f32::MIN, f32::max) + 0.75 - 0.15 * k as f32);
            let frame = Frame { origin: Vec3::new(x, 0.0, z0), along: Vec3::X, out: Vec3::Z };
            let mut s = Sketch::new(askew(frame, (0.28, 0.0), (0.28, z1 - z0)));
            let long = z1 - z0;
            s.all_round([0.0, long], [low, high], [-0.28, 0.0], brick.material());
            s.all_round([0.0, long], [high, high + 0.07], [-0.31, 0.03], super::works::Facing::Smooth(0x9d978a).material());
            let side = s.frame;
            works.thing(side, [0.0, long], [low, high + 0.07], [-0.28, 0.0], s, brick.stuff());
        }
    }
}

/// The square, between the Market Hall, the Old Bank and the shop. Where things are is worked out from the architect's photographs 43
/// and 44, which between them have most of it.
fn square(works: &mut Works) {
    for at in [(88.0, -36.3), (84.9, -37.3), (79.8, -40.8), (87.0, -49.6), (90.2, -45.0)] {
        tubs(works, at);
    }
    for (at, out) in [((91.2, -35.8), (0.1, -1.0)), ((81.7, -38.6), (-0.4, -0.92)), ((99.6, -30.4), (-0.5, -0.8)), ((103.4, -27.6), (-0.7, -0.6)), ((84.2, -23.0), (-0.62, -0.78))] {
        bench(works, at, Vec3::new(out.0, 0.0, out.1));
    }
    for at in [(81.0, -31.6), (78.6, -27.6)] {
        plank_bench(works, at, Vec3::new(0.62, 0.0, 0.78), 0.0);
    }
    for (at, to) in [((88.2, -27.4), (81.6, -34.9)), ((76.9, -39.5), (82.0, -34.4)), ((108.4, -29.0), (104.0, -24.0)), ((86.6, -52.8), (81.0, -48.0))] {
        lamp(works, at, towards(at, to), 8.6, &[0.0]);
    }
    for at in [(79.7, -35.4), (79.2, -28.8), (77.2, -24.7), (75.3, -38.2)] {
        spike(works, at, Vec3::new(-0.35, 0.0, -0.94));
    }
    watcher(works, (92.4, -33.8), Vec3::new(0.6, 0.0, -0.8));
    // along the way through, and across the end of the High Street where the road turns down Market Street
    bollards(works, (93.1, -36.3), (98.7, -35.9), 5);
    bollards(works, (101.4, -20.6), (113.6, -21.6), 6);
    bin(works, (87.0, -26.5), Vec3::new(0.66, 0.0, -0.75));
    bin(works, (81.4, -28.6), Vec3::new(0.66, 0.0, -0.75));
    bin(works, (107.0, -28.4), Vec3::new(-0.8, 0.0, 0.6));
    post_box(works, (109.0, -24.0), Vec3::new(-0.7, 0.0, 0.7));
    bus_stop(works, (105.4, -2.4), Vec3::NEG_X);
    board(works, (92.6, -21.6), Vec3::new(0.75, 0.0, -0.66), ["Rimskis", "COFFEE", "CAKES"]);
    terrace(works);
}

/// The High Street.
fn down_the_street(works: &mut Works) {
    // out from the kerb by half a metre, on both pavements
    const KERB: f32 = 3.72;
    for s in [44.0, 80.0, 103.0, 138.0, 174.0, 202.0, 224.0, 254.0, 281.0, 330.0] {
        let (at, way) = high_street(s, KERB);
        lamp(works, at, Vec3::new(-way.z, 0.0, way.x), 8.0, &[0.0]);
    }
    for s in [30.0, 62.0, 121.0, 155.0, 188.0, 238.0, 258.0, 301.0, 345.0] {
        let (at, way) = high_street(s, -KERB);
        lamp(works, at, Vec3::new(way.z, 0.0, -way.x), 8.0, &[0.0]);
    }
    for (s, off) in [(58.0, KERB), (146.0, -KERB), (206.0, KERB), (246.0, -KERB), (297.0, KERB)] {
        let (at, way) = high_street(s, off);
        bin(works, at, way);
    }
    let (at, way) = high_street(157.0, KERB);
    post_box(works, at, way);
    let (at, _) = high_street(226.5, -KERB);
    bus_stop(works, at, Vec3::new(-0.7, 0.0, -0.7));
    for (s, off, words) in [(118.0, 4.6, ["Starbucks", "NOW OPEN", ""]), (172.2, -4.6, ["Caffe Nero", "TOASTIES", "& COFFEE"]), (87.6, 4.6, ["Rio's", "LUNCH", "SPECIAL"]), (208.0, -4.4, ["Coffee#1", "CAKE &", "COFFEE"]), (274.0, 4.6, ["The Lion", "QUIZ", "TONIGHT"]), (262.0, -4.6, ["Soffio", "BRUNCH", "ALL DAY"])] {
        let (at, way) = high_street(s, off);
        board(works, at, way, words);
    }
}

/// Cars down the bays on the north-east side, facing the way the traffic goes, with gaps where somebody's gone.
fn cars_in_the_bays(works: &mut Works) {
    let mut rng = Rng::new(0x57_0B);
    for [from, to] in [[17.5, 149.0], [169.5, 213.0], [230.5, 282.0], [317.5, 337.0]] {
        let mut s = from + 2.4;
        while s + 2.4 < to {
            if rng.f32() < 0.72 {
                let (at, way) = high_street(s, 2.25 + rng.range(-0.08, 0.08));
                parked(works, at, -way, (rng.f32() * 60.0) as usize);
            }
            s += rng.range(5.2, 6.1);
        }
    }
}

/// The Ryemarket and Foster Street.
fn off_the_street(works: &mut Works) {
    for at in [(256.6, 138.6), (254.6, 142.2), (247.0, 146.6), (244.6, 150.0), (236.4, 154.6)] {
        hexagon(works, at);
    }
    hoops(works, (251.2, 142.4), (0.75, 0.7), 4);
    bollards(works, (258.4, 131.6), (267.2, 140.2), 6);
    let (at, _) = high_street(219.0, -4.4);
    turn_sign(works, at, Vec3::new(1.0, 0.0, 1.0), false);
    // Foster Street: lamps with three arms down the middle, and tubs of bedding
    for at in [(333.4, 171.6), (343.4, 154.0)] {
        lamp(works, at, Vec3::X, 7.5, &[0.0, TAU / 3.0, 2.0 * TAU / 3.0]);
    }
    for at in [(329.4, 176.4), (337.2, 163.4), (341.2, 158.0)] {
        trough(works, at, Vec3::new(0.85, 0.0, 0.5));
    }
    station_arch(works, (350.6, 139.4), Vec3::new(-0.52, 0.0, 0.85));
}

/// The blue iron arch over the way down to the station, at the end of Foster Street.
fn station_arch(works: &mut Works, at: (f32, f32), out: Vec3) {
    let frame = stood(at, out);
    let mut s = Sketch::new(frame);
    for u in [-2.4, 2.4] {
        s.all_round([u - 0.09, u + 0.09], [-0.2, 3.0], [-0.09, 0.09], BLUE);
        s.post((u, 0.0), [3.0, 3.4], [0.09, 0.02], 8, BLUE);
    }
    s.all_round([-2.4, 2.4], [2.62, 3.0], [-0.06, 0.06], BLUE);
    fascias::centred(&mut s, "STATION", [-1.6, 1.6], (2.7, 0.062), 0.22, Hand::Bold, paint(0xf4f4f2).material(), 0.0);
    for (r, thick) in [(1.0, 0.035), (0.75, 0.02)] {
        let line: Vec<Vec3> = (0..=12).map(|k| PI * k as f32 / 12.0).map(|a| frame.at(-2.3 * r * a.cos(), 3.0 + 0.9 * r * a.sin(), 0.0)).collect();
        for pair in line.windows(2) {
            s.mesh.append(&tube(pair[0], pair[1], thick, thick, 6, BLUE));
        }
    }
    works.thing(frame, [-2.5, 2.5], [2.6, 3.1], [-0.08, 0.08], Sketch::new(frame), stuff::RAILING);
    works.thing(frame, [-2.5, -2.3], [-0.2, 3.0], [-0.09, 0.09], s, stuff::POST);
    works.thing(frame, [2.3, 2.5], [-0.2, 3.0], [-0.09, 0.09], Sketch::new(frame), stuff::POST);
}

/// Young ones along Bath Road, and grown ones on the verges, round the car parks and by the ring road, as they are in December.
fn trees(works: &mut Works) {
    use super::town::trees::{made, Kind::*};
    // which kind, how big and which shape of it
    let kinds: Vec<Arc<Kit>> = [(Birch, 0, 0), (Bare, 0, 1), (Bare, 2, 0), (Ivied, 2, 1), (Evergreen, 1, 0), (Bare, 1, 0)].into_iter().map(|(kind, size, shape)| Arc::new(made(kind, size, shape))).collect();
    let young = [(-40.2, 12.0), (-40.2, 17.0), (-40.2, 28.0), (-37.5, 47.0), (-37.5, 55.0), (-37.5, 66.0)];
    let grown = [(-58.0, -52.0), (-63.0, -40.0), (-66.0, 20.0), (-62.0, 60.0), (-70.0, 90.0), (196.8, -77.4), (208.6, -50.8), (238.6, -81.9), (226.0, -20.0), (252.0, 18.0), (262.0, 40.0), (300.0, 84.0), (384.0, 226.0), (377.0, 246.0), (392.0, 160.0), (130.0, 70.0), (178.0, 108.0), (60.0, 116.0)];
    for (n, at) in young.into_iter().enumerate() {
        works.stand(0x7EE_0000 + (n % 2) as u64, &kinds[n % 2], stood(at, Vec3::Z), (0.0, 0.0, 0.0), 1.7 * n as f32);
    }
    for (n, at) in grown.into_iter().enumerate() {
        works.stand(0x7EE_0002 + (n % 3) as u64, &kinds[2 + n % 3], stood(at, Vec3::Z), (0.0, 0.0, 0.0), 2.3 * n as f32);
    }
    // the one by the bank
    works.stand(0x7EE_0005, &kinds[5], stood((346.4, 195.7), Vec3::Z), (0.0, 0.0, 0.0), 0.6);
}

#[cfg(test)]
mod tests {
    use super::super::neighbours::building;
    use super::super::outlines_data::OUTLINES;
    use super::super::walls::inside;
    use super::*;
    use glengine::physics::{Body, Shape};

    /// Whether somebody 60 cm across standing at `at` is clear of all of `solids`, from their shins up.
    fn clear(solids: &[Body], at: Vec3) -> bool {
        (0..8).map(|k| TAU * k as f32 / 8.0).all(|a| {
            [0.3, 0.9, 1.5].iter().all(|&up| {
                let p = at + Vec3::new(0.3 * a.cos(), up, 0.3 * a.sin());
                solids.iter().all(|body| {
                    let Shape::Hull(hull) = &body.shape else { return true };
                    let p = body.rotation.inverse() * (p - body.position);
                    hull.faces.iter().any(|face| face.normal.dot(p) > face.offset)
                })
            })
        })
    }

    /// All but the cars, which stand on the road and leave the pavement its width.
    fn stood_in_the_streets() -> Vec<Body> {
        let mut works = Works::default();
        square(&mut works);
        down_the_street(&mut works);
        off_the_street(&mut works);
        trees(&mut works);
        works.solids()
    }

    fn near(solids: &[Body], at: Vec3, reach: f32) -> Vec<Body> {
        solids.iter().filter(|body| { let (low, high) = body.aabb(); (at.clamp(low, high) - at).length() < reach }).cloned().collect()
    }

    #[test]
    fn nothing_in_the_streets_stands_in_a_building_or_across_a_door() {
        let things = stood_in_the_streets();
        let mut wrong = Vec::new();
        for outline in &OUTLINES {
            for thing in &things {
                if inside(outline.ring, (thing.position.x, thing.position.z)) {
                    wrong.push(format!("something at {} is in building {}", thing.position, outline.id));
                }
            }
            for (name, outside, _) in building(outline).doors {
                if !clear(&near(&things, outside, 3.0), outside) {
                    wrong.push(format!("something's across the way into {name:?} at {outside}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn both_pavements_can_be_walked_from_end_to_end() {
        let mut solids = stood_in_the_streets();
        solids.extend(OUTLINES.iter().flat_map(|outline| building(outline).solids()));
        for side in [1.0, -1.0] {
            for along in 14..352 {
                let past = (0..16).any(|k| {
                    let ((x, z), _) = high_street(along as f32, side * (3.55 + 0.15 * k as f32));
                    let at = Vec3::new(x, surface(x, z), z);
                    clear(&near(&solids, at + Vec3::Y, 2.0), at)
                });
                assert!(past, "there's no way past {along} m along the High Street on the {} side", if side > 0.0 { "left" } else { "right" });
            }
        }
    }
}
