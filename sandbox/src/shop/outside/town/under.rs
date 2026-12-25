//! Ways under the ring road and the road over the hollow at the top of it. Where each subway runs and which ends have steps is
//! OpenStreetMap's and the laser scan's; how deep they are is worked out from the road over them, and what they're like inside is a guess.

use super::ground::{lie, KERB_HIGH};
use super::net::decks;
use super::SIDE;
use crate::shop::outside::streets::{self, Kind};
use crate::shop::outside::works::{facing, paint, Facing, Sketch, Works};
use crate::shop::stuff;
use glengine::glam::{Vec2, Vec3};
use glengine::render::{Material, MeshData, Surface};
use glengine::tube;

#[derive(Clone, Copy, PartialEq)]
enum Leg {
    /// Open to the sky, sloping evenly.
    Ramp,
    Steps,
    /// With a roof over it.
    Under,
}

/// A straight piece of a way under, from one end to the other: x, z and how high its floor is.
struct Part(Leg, (f32, f32, f32), (f32, f32, f32), f32);

use Leg::{Ramp, Steps, Under};

/// Under New Road at Market Street and at its east end, under St John's Road from Duke Street, and from Foster Street to the bus station
/// with a way up between them.
#[rustfmt::skip]
const PARTS: [Part; 25] = [
    Part(Ramp, (88.0, 286.2, -0.55), (112.4, 285.4, -3.6), 1.5),
    Part(Ramp, (112.4, 285.4, -3.6), (116.0, 285.4, -3.6), 1.75),
    Part(Steps, (123.0, 285.4, -0.3), (116.0, 285.4, -3.6), 1.4),
    Part(Under, (114.2, 287.1, -3.6), (116.0, 304.7, -3.6), 1.5),
    Part(Ramp, (114.2, 306.4, -3.6), (117.9, 306.4, -3.6), 1.75),
    Part(Steps, (124.9, 306.4, -0.45), (117.9, 306.4, -3.6), 1.4),
    Part(Ramp, (104.4, 328.0, -0.3), (114.5, 307.6, -3.6), 1.5),

    Part(Ramp, (328.2, 276.2, 1.2), (331.8, 276.2, 1.2), 1.7),
    Part(Steps, (321.2, 276.8, 4.2), (328.2, 276.2, 1.2), 1.4),
    Part(Ramp, (350.0, 264.4, 4.35), (331.6, 275.6, 1.2), 1.4),
    Part(Under, (330.0, 277.8, 1.2), (331.7, 291.2, 1.2), 1.4),
    Part(Ramp, (330.0, 292.4, 1.2), (333.4, 292.4, 1.2), 1.3),
    Part(Steps, (323.2, 292.3, 4.15), (330.0, 292.4, 1.2), 1.1),
    Part(Ramp, (351.0, 287.4, 4.6), (333.2, 292.2, 1.2), 1.15),

    Part(Ramp, (182.6, -114.8, -3.0), (182.6, -111.2, -3.0), 1.8),
    Part(Steps, (177.4, -120.9, 0.1), (181.7, -114.4, -3.0), 1.3),
    Part(Ramp, (193.0, -86.5, 0.7), (183.2, -111.4, -3.0), 1.5),
    Part(Under, (184.0, -113.9, -3.0), (197.2, -123.0, -3.0), 1.5),
    Part(Ramp, (198.4, -125.9, -3.0), (198.4, -122.0, -3.0), 1.8),
    Part(Ramp, (189.4, -141.0, -0.7), (197.7, -125.6, -3.0), 1.4),

    Part(Ramp, (339.6, 162.4, 3.1), (352.2, 142.2, 0.0), 1.5),
    Part(Under, (351.9, 142.7, 0.0), (365.4, 125.0, 0.0), 1.5),
    Part(Under, (364.5, 125.9, 0.0), (371.9, 118.7, 0.0), 1.5),
    Part(Under, (370.6, 119.0, 0.0), (381.4, 121.0, 0.0), 1.5),
    Part(Steps, (390.6, 122.7, 4.7), (381.4, 121.0, 0.0), 1.5),
];

const HEADROOM: f32 = 2.2;
const WALL: f32 = 0.22;
const TILED: u32 = 0xd6d0be;
pub const RAIL_BLUE: Material = Material::new(Vec3::new(0.02, 0.075, 0.26), 0.45, 0.2, Surface::Plain);

impl Part {
    fn ends(&self) -> [Vec3; 2] {
        [self.1, self.2].map(|(x, z, y)| Vec3::new(x, y, z))
    }

    fn way(&self) -> Vec2 {
        let [a, b] = self.ends();
        Vec2::new(b.x - a.x, b.z - a.z).normalize()
    }

    /// The four corners of its floor and `past` more all round it.
    fn ring(&self, past: f32) -> Vec<Vec2> {
        let [a, b] = self.ends().map(|p| Vec2::new(p.x, p.z));
        let (way, out) = (self.way() * past, self.way().perp() * (self.3 + past));
        vec![a - way - out, b + way - out, b + way + out, a - way + out]
    }

    fn holds(&self, at: Vec2) -> bool {
        let ring = self.ring(0.0);
        (0..4).all(|k| (ring[(k + 1) % 4] - ring[k]).perp_dot(at - ring[k]) >= 0.0)
    }

    fn middle(&self) -> Vec2 {
        let [a, b] = self.ends();
        Vec2::new(a.x + b.x, a.z + b.z) * 0.5
    }
}

/// What's dug out of the ground near a square for the ways down.
pub fn dug() -> Vec<Vec<Vec2>> {
    PARTS.iter().filter(|part| part.0 != Under).map(|part| part.ring(WALL)).collect()
}

fn near(square: (i32, i32), at: Vec2) -> bool {
    ((at.x / SIDE).floor() as i32, (at.y / SIDE).floor() as i32) == square
}

/// Whatever of these there is in a square.
pub fn build(works: &mut Works, square: (i32, i32)) {
    for part in PARTS.iter().filter(|part| near(square, part.middle())) {
        way(works, part);
    }
    for (wide, line) in decks() {
        for (k, two) in line.windows(2).enumerate() {
            let middle = (two[0] + two[1]) * 0.5;
            if near(square, Vec2::new(middle.x, middle.z)) {
                deck(works, wide, &line, k);
            }
        }
    }
}

/// The bridges as they're seen from far off. There's nothing to see of the ways under but their rails.
pub fn from_afar(far: &mut MeshData, square: (i32, i32)) {
    for part in PARTS.iter().filter(|part| near(square, part.middle())) {
        // only to reach as far as it does
        let ring = part.ring(WALL);
        let y = lie(part.middle());
        for corner in ring {
            far.append(&tube(Vec3::new(corner.x, y - 0.5, corner.y), Vec3::new(corner.x, y + 1.1, corner.y), 0.03, 0.03, 3, RAIL_BLUE));
        }
    }
    let concrete = Material::new(Vec3::new(0.33, 0.32, 0.29), 0.92, 0.0, Surface::Plain);
    for (wide, line) in decks() {
        for two in line.windows(2) {
            let middle = (two[0] + two[1]) * 0.5;
            if near(square, Vec2::new(middle.x, middle.z)) {
                let frame = facing((two[0].x, two[0].z), (two[1].x, two[1].z), 0.0);
                let long = (two[1] - two[0]).with_y(0.0).length();
                let mut s = Sketch::new(frame);
                let half = 0.5 * wide + 0.5;
                s.all_round([-0.6, long + 0.6], [middle.y - 0.65, middle.y - 0.1], [-half, half], concrete);
                for w in [-half, half] {
                    s.all_round([0.0, long], [middle.y - 0.1, middle.y + 1.1], [w.min(w - w.signum() * 0.2), w.max(w - w.signum() * 0.2)], concrete);
                }
                far.append(&s.mesh);
            }
        }
    }
}

fn way(works: &mut Works, part: &Part) {
    let [a, b] = part.ends();
    let (long, half) = (Vec2::new(b.x - a.x, b.z - a.z).length(), part.3);
    let frame = facing((a.x, a.z), (b.x, b.z), 0.0);
    let slope = |u: f32| a.y + (b.y - a.y) * (u / long).clamp(0.0, 1.0);
    let paving = Material::new(Vec3::new(0.19, 0.185, 0.175), 0.9, 0.0, Surface::Setts);
    let concrete = Material::new(Vec3::new(0.3, 0.29, 0.27), 0.9, 0.0, Surface::Stone);
    if part.0 == Steps {
        let count = ((a.y - b.y).abs() / 0.165).ceil().max(1.0) as usize;
        for k in 0..count {
            let u = [long * k as f32 / count as f32, long * (k + 1) as f32 / count as f32];
            let top = a.y + (b.y - a.y) * (k as f32 + 1.0) / count as f32;
            let mut s = Sketch::new(frame);
            s.all_round(u, [top - 0.5, top], [-half, half], concrete);
            // a pale edge to be seen by
            let edge = if b.y < a.y { [u[1] - 0.05, u[1]] } else { [u[0], u[0] + 0.05] };
            s.top(edge, top + 0.003, [-half, half], paint(0xd8c25a).material());
            works.thing(frame, u, [top - 0.5, top], [-half, half], s, stuff::SLAB);
        }
    } else {
        let mut s = Sketch::new(frame);
        let (y0, y1) = (a.y, b.y);
        s.face(&[[0.0, y0, half], [long, y1, half], [long, y1, -half], [0.0, y0, -half]], paving);
        let points: Vec<Vec3> = [(0.0, y0), (long, y1)].into_iter().flat_map(|(u, y)| [-half, half].map(|w| [frame.at(u, y, w), frame.at(u, y - 0.35, w)])).flatten().collect();
        works.convex(&points, s.mesh, stuff::SLAB);
    }
    let brick = Facing::Brick(0x8a5140);
    let others = |at: Vec2| PARTS.iter().any(|other| !std::ptr::eq(other, part) && other.holds(at));
    // a wall along whatever side of it isn't open to another part, in lengths that follow the ground
    for (from, to, out) in [((0.0, -half), (long, -half), -1.0), ((0.0, half), (long, half), 1.0), ((0.0, -half), (0.0, half), 0.0), ((long, -half), (long, half), 0.0)] {
        let side = Vec2::new(to.0 - from.0, to.1 - from.1);
        let steps = (side.length() / 0.5).ceil() as usize;
        let beyond = if out != 0.0 { (0.0, out * 0.12) } else if from.0 == 0.0 { (-0.12, 0.0) } else { (0.12, 0.0) };
        let place = |t: f32| (from.0 + side.x * t, from.1 + side.y * t);
        let world = |(u, w): (f32, f32)| { let p = frame.at(u, 0.0, w); Vec2::new(p.x, p.z) };
        let shut = |k: usize| {
            let (u, w) = place((k as f32 + 0.5) / steps as f32);
            let at = world((u + beyond.0, w + beyond.1));
            // the end that comes up to the pavement is open
            !(others(at) || part.0 != Under && out == 0.0 && lie(at) - slope(u) < 0.5)
        };
        let mut k = 0;
        while k < steps {
            if !shut(k) {
                k += 1;
                continue;
            }
            let start = k;
            while k < steps && shut(k) && k - start < 5 {
                k += 1;
            }
            let (p, q) = (place(start as f32 / steps as f32), place(k as f32 / steps as f32));
            let (low, high) = (slope(p.0).min(slope(q.0)) - 0.35, lie(world(p)).max(lie(world(q))));
            let top = if part.0 == Under { slope(p.0).max(slope(q.0)) + HEADROOM + 0.02 } else { high + 0.14 };
            if top - low < 0.4 {
                continue;
            }
            // laid out from its own face, so that bricks run along it
            let (p, q) = (world(p), world(q));
            let along = (q - p).normalize_or_zero();
            let inward = world((part_middle(long), 0.0)) - p;
            let (p, q) = if along.perp_dot(inward) > 0.0 { (q, p) } else { (p, q) };
            let wall = facing((p.x, p.y), (q.x, q.y), 0.0);
            let wide = p.distance(q);
            let mut s = Sketch::new(wall);
            let face = if part.0 == Under { paint(TILED).material() } else { brick.material() };
            s.all_round([0.0, wide], [low, top], [-WALL, 0.0], face);
            if part.0 != Under {
                s.all_round([-0.02, wide + 0.02], [top, top + 0.07], [-WALL - 0.04, 0.04], concrete);
                if high - slope(0.5 * long) > 0.4 || high - low > 1.0 {
                    for h in [0.5, 1.0] {
                        s.mesh.append(&tube(wall.at(0.0, top + h, -0.5 * WALL), wall.at(wide, top + h, -0.5 * WALL), 0.025, 0.025, 6, RAIL_BLUE));
                    }
                    s.mesh.append(&tube(wall.at(0.05, top, -0.5 * WALL), wall.at(0.05, top + 1.0, -0.5 * WALL), 0.028, 0.028, 6, RAIL_BLUE));
                    works.thing(wall, [0.0, wide], [top + 0.1, top + 1.0], [-0.5 * WALL - 0.03, -0.5 * WALL + 0.03], Sketch::new(wall), stuff::RAILING);
                }
            } else {
                // a dark band to hide the scuffs
                s.front([0.0, wide], [low + 0.35, low + 0.75], 0.002, paint(0x35506b).material());
            }
            works.thing(wall, [0.0, wide], [low, top], [-WALL, 0.0], s, if part.0 == Under { stuff::BLOCKWORK } else { brick.stuff() });
        }
    }
    if part.0 == Under {
        let y = a.y + HEADROOM;
        let mut s = Sketch::new(frame);
        s.all_round([-WALL, long + WALL], [y, y + 0.12], [-half - WALL, half + WALL], concrete);
        let lamps = (long / 4.0).round().max(1.0) as usize;
        for k in 0..lamps {
            let u = long * (k as f32 + 0.5) / lamps as f32;
            s.boxed([u - 0.6, u + 0.6], [y - 0.07, y], [-0.09, 0.09], paint(0xb8b8b4).material());
            s.under([u - 0.56, u + 0.56], y - 0.072, [-0.07, 0.07], Material::new(Vec3::new(1.0, 0.96, 0.86), 1.0, 0.0, Surface::Lamp));
        }
        works.thing(frame, [-WALL, long + WALL], [y, y + 0.12], [-half - WALL, half + WALL], s, stuff::SLAB);
        works.room(frame, [0.0, long], [a.y, y], [-half, half], 0.5, Vec3::new(1.0, 0.95, 0.85));
        // the wall over each mouth of it, up to a parapet
        for (u, out) in [(0.0, -1.0), (long, 1.0)] {
            let at = frame.at(u + out * 0.3, 0.0, 0.0);
            let open = PARTS.iter().any(|other| other.0 != Under && other.holds(Vec2::new(at.x, at.z)));
            if open {
                let top = lie(Vec2::new(at.x, at.z)) + 0.25;
                let mut s = Sketch::new(frame);
                let u = if out < 0.0 { [u - 0.02, u + 0.3] } else { [u - 0.3, u + 0.02] };
                s.all_round(u, [y + 0.12, top], [-half - WALL, half + WALL], brick.material());
                s.all_round([u[0] - 0.03, u[1] + 0.03], [top, top + 0.07], [-half - WALL, half + WALL], concrete);
                for h in [0.5, 0.95] {
                    s.mesh.append(&tube(frame.at(u[0] + 0.16, top + h, -half - WALL), frame.at(u[0] + 0.16, top + h, half + WALL), 0.025, 0.025, 6, RAIL_BLUE));
                }
                for w in [-half, 0.0, half] {
                    s.mesh.append(&tube(frame.at(u[0] + 0.16, top, w), frame.at(u[0] + 0.16, top + 0.95, w), 0.028, 0.028, 6, RAIL_BLUE));
                }
                works.thing(frame, u, [y + 0.12, top + 0.07], [-half - WALL, half + WALL], s, brick.stuff());
                works.thing(frame, [u[0] + 0.13, u[0] + 0.19], [top + 0.1, top + 0.95], [-half - WALL, half + WALL], Sketch::new(frame), stuff::RAILING);
            }
        }
    }
}

fn part_middle(long: f32) -> f32 {
    0.5 * long
}

/// One length of a bridge: a slab with a parapet either side, and a wall under each end of the bridge.
fn deck(works: &mut Works, wide: f32, line: &[Vec3], k: usize) {
    const THICK: f32 = 0.55;
    let (a, b) = (line[k], line[k + 1]);
    let out = |k: usize| {
        let before = if k > 0 { line[k] - line[k - 1] } else { line[1] - line[0] };
        let after = if k + 1 < line.len() { line[k + 1] - line[k] } else { before };
        let way = (before.with_y(0.0).normalize() + after.with_y(0.0).normalize()).normalize();
        Vec3::new(-way.z, 0.0, way.x)
    };
    let (across, half) = ([out(k), out(k + 1)], 0.5 * wide);
    let down = Vec3::Y * KERB_HIGH;
    let corner = |end: usize, w: f32| [a, b][end] + across[end] * w - down;
    let concrete = Material::new(Vec3::new(0.33, 0.32, 0.29), 0.92, 0.0, Surface::Stone);
    let mut mesh = MeshData::default();
    streets::lay(&mut mesh, Kind::Tarmac, &[corner(0, -half), corner(1, -half), corner(1, half), corner(0, half)]);
    let below = |p: Vec3| p - Vec3::Y * THICK;
    for side in [-half - 0.25, half + 0.25] {
        crate::shop::outside::letters::face(&mut mesh, [corner(0, side), corner(1, side), below(corner(1, side)), below(corner(0, side))], across[0] * side.signum(), concrete);
    }
    let wider = half + 0.25;
    crate::shop::outside::letters::face(&mut mesh, [corner(0, -wider), corner(1, -wider), corner(1, wider), corner(0, wider)].map(below), Vec3::NEG_Y, concrete);
    let points: Vec<Vec3> = [0, 1].into_iter().flat_map(|end| [-wider, wider].map(|w| [corner(end, w), below(corner(end, w))])).flatten().collect();
    works.convex(&points, mesh, stuff::SLAB);
    for side in [-1.0, 1.0] {
        // a low wall with a rail on it
        let (p, q) = (corner(0, side * (half + 0.12)), corner(1, side * (half + 0.12)));
        let up = |p: Vec3, h: f32| p + Vec3::Y * h;
        let points: Vec<Vec3> = [0, 1].into_iter().flat_map(|end| [side * (half - 0.02), side * (half + 0.25)].map(|w| [corner(end, w), up(corner(end, w), 0.7)])).flatten().collect();
        let mut mesh = MeshData::default();
        for (w, facing) in [(half - 0.02, -side), (half + 0.25, side)] {
            let (p, q) = (corner(0, side * w), corner(1, side * w));
            crate::shop::outside::letters::face(&mut mesh, [p, q, up(q, 0.7), up(p, 0.7)], across[0] * facing, concrete);
        }
        let [c, d, e, f] = [(0, half - 0.02), (1, half - 0.02), (1, half + 0.25), (0, half + 0.25)].map(|(end, w)| up(corner(end, side * w), 0.7));
        crate::shop::outside::letters::face(&mut mesh, [c, d, e, f], Vec3::Y, concrete);
        for h in [0.95, 1.2] {
            mesh.append(&tube(up(p, h), up(q, h), 0.03, 0.03, 6, RAIL_BLUE));
        }
        mesh.append(&tube(up(p, 0.7), up(p, 1.2), 0.035, 0.035, 6, RAIL_BLUE));
        works.convex(&points, mesh, stuff::SLAB);
    }
    for end in [0, 1] {
        if (end == 0 && k == 0) || (end == 1 && k + 2 == line.len()) {
            let (p, q) = (corner(end, -wider), corner(end, wider));
            let (p, q) = if end == 0 { (q, p) } else { (p, q) };
            let wall = facing((p.x, p.z), (q.x, q.z), 0.0);
            let wide = Vec2::new(q.x - p.x, q.z - p.z).length();
            let brick = Facing::Brick(0x7c4a3a);
            works.block(wall, [0.0, wide], [p.y - 3.6, p.y - 0.02], [-0.5, 0.0], brick.material(), brick.stuff());
        }
    }
}
