//! What a building's put together from before it's put up, which any thread can work out: solid things with what's drawn of each,
//! panes of glass and lit rooms. `squares` has the engine put them in the world, and take them out again.

use super::scene::{Frame, GRIP};
use crate::shop::goods::ink;
use crate::shop::stuff::{self, Stuff};
use glengine::glam::{IVec3, Quat, Vec3};
use glengine::physics::{Body, Hull, Polygon, Shape};
use glengine::render::{Material, MeshData, Room, Surface};
use glengine::{Contents, Destructible, Fixed, Kit};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Clone)]
struct Thing {
    body: Body,
    mesh: MeshData,
    stuff: Stuff,
    storey: i32,
    /// How it grips tyres and how loose it is (see `Context::spawn_road_surface`).
    hold: (f32, f32),
}

/// A piece of furniture there are many of: what it's shared by, where it stands and the boxes there are to bump into.
#[derive(Clone)]
struct Stood {
    key: u64,
    kit: Arc<Kit>,
    at: Vec3,
    turn: f32,
    storey: i32,
}

#[derive(Clone, Default)]
pub struct Works {
    things: Vec<Thing>,
    panes: Vec<Body>,
    stood: Vec<Stood>,
    rooms: Vec<(Room, f32)>,
    /// The ways into shops: from out on the pavement to inside the door, on the floor.
    #[cfg(test)]
    pub doors: Vec<(&'static str, Vec3, Vec3)>,
    /// See `Scene::storey`.
    pub storey: i32,
}

impl Works {
    /// Something solid, a box in a wall's space, drawn as `sketch`.
    pub fn thing(&mut self, frame: Frame, u: [f32; 2], v: [f32; 2], w: [f32; 2], sketch: Sketch, stuff: Stuff) {
        let half = Vec3::new(u[1] - u[0], v[1] - v[0], w[1] - w[0]) * 0.5;
        if half.min_element() < 0.002 {
            return;
        }
        let middle = frame.at(0.5 * (u[0] + u[1]), 0.5 * (v[0] + v[1]), 0.5 * (w[0] + w[1]));
        self.body(Body::new_static(Shape::cuboid(half)).with_position(middle).with_rotation(Quat::from_rotation_y(turn_of(frame))), sketch.mesh, stuff);
    }

    pub fn body(&mut self, body: Body, mesh: MeshData, stuff: Stuff) {
        self.things.push(Thing { body, mesh, stuff, storey: self.storey, hold: (GRIP, 0.0) });
    }

    /// A flat piece of the ground (see `flats`), solid from its corners at the top down `deep`, drawn as `mesh`. How it grips tyres and
    /// how loose it is are `Context::spawn_road_surface`'s.
    pub fn laid(&mut self, top: &[Vec3], deep: f32, mesh: MeshData, hold: (f32, f32), stuff: Stuff) {
        self.laid_past(top, |_| LAP, deep, mesh, hold, stuff);
    }

    /// The same, solid as far past each of its sides as `past` says of the one from that corner on.
    pub fn laid_past(&mut self, top: &[Vec3], past: impl Fn(usize) -> f32, deep: f32, mesh: MeshData, hold: (f32, f32), stuff: Stuff) {
        let Some((hull, centre)) = slab(top, past, deep).map(|hull| hull.centered()) else { return };
        let body = Body::new_static(Shape::Hull(Arc::new(hull))).with_position(centre).with_friction(0.8);
        self.things.push(Thing { body, mesh, stuff, storey: self.storey, hold });
    }

    /// The same shared out by where each thing is.
    pub fn divided<K: Ord>(self, place: impl Fn(Vec3) -> K) -> BTreeMap<K, Works> {
        let mut shares: BTreeMap<K, Works> = BTreeMap::new();
        for thing in self.things {
            shares.entry(place(thing.body.position)).or_default().things.push(thing);
        }
        for pane in self.panes {
            shares.entry(place(pane.position)).or_default().panes.push(pane);
        }
        for stood in self.stood {
            shares.entry(place(stood.at)).or_default().stood.push(stood);
        }
        for room in self.rooms {
            shares.entry(place((room.0.low + room.0.high) * 0.5)).or_default().rooms.push(room);
        }
        shares
    }

    /// How everything outdoors is drawn, a thing at a time and where it stands, and the glass.
    pub fn outdoors(&self) -> (impl Iterator<Item = Cow<'_, MeshData>>, &[Body]) {
        let stood = self.stood.iter().filter(|stood| stood.storey == 0).map(|stood| {
            let (mut mesh, turn) = (stood.kit.mesh.clone(), Quat::from_rotation_y(stood.turn));
            for v in &mut mesh.vertices {
                v.position = (stood.at + turn * Vec3::from(v.position)).to_array();
                v.normal = (turn * Vec3::from(v.normal)).to_array();
            }
            Cow::Owned(mesh)
        });
        (self.things.iter().filter(|thing| thing.storey == 0).map(|thing| Cow::Borrowed(&thing.mesh)).chain(stood), &self.panes)
    }

    /// All of it as the engine takes a square of the town, moved by `shift`. What's in one corner of it and on one storey is drawn
    /// together, those outdoors as the first four pictures.
    pub fn contents(self, shift: Vec3) -> Contents {
        const CORNER: f32 = 32.0;
        let solids = self
            .things
            .into_iter()
            .map(|Thing { body, mut mesh, stuff, storey, hold }| {
                let corner = (body.position / CORNER).floor().as_ivec3().rem_euclid(IVec3::splat(2));
                let at = body.position + shift;
                if shift != Vec3::ZERO {
                    mesh.vertices.iter_mut().for_each(|v| v.position = (Vec3::from(v.position) + shift).to_array());
                }
                Fixed {
                    body: body.with_position(at).with_density(stuff.density),
                    mesh,
                    picture: (storey * 4 + corner.x * 2 + corner.z) as u32,
                    breaks: stuff.breaks,
                    gives: stuff.gives,
                    substance: stuff.substance,
                    grip: hold.0,
                    looseness: hold.1,
                }
            })
            .collect();
        let pane = |body: Body| {
            let at = body.position + shift;
            (body.with_position(at), Destructible::glass())
        };
        let stood = |Stood { key, kit, at, turn, .. }| {
            let solids = solids_of(&kit);
            glengine::Stood { key, kit, at: at + shift, turn, solids }
        };
        // a room's lamps are said by where they are too
        let room = |(room, turn): (Room, f32)| {
            (Room { low: room.low + shift, high: room.high + shift, lamps: [room.lamps[0] + shift.z, room.lamps[1]], hung: room.hung + shift.y, ..room }, turn)
        };
        Contents {
            solids,
            trim: Vec::new(),
            panes: self.panes.into_iter().map(pane).collect(),
            kits: self.stood.into_iter().map(stood).collect(),
            rooms: self.rooms.into_iter().map(room).collect(),
        }
    }

    /// The convex solid round `points`, drawn as `mesh`.
    pub fn convex(&mut self, points: &[Vec3], mesh: MeshData, stuff: Stuff) {
        let Some((hull, centre)) = Hull::from_points(points).map(|hull| hull.centered()) else { return };
        self.body(Body::new_static(Shape::Hull(Arc::new(hull))).with_position(centre), mesh, stuff);
    }

    /// A plain solid box all of one material.
    pub fn block(&mut self, frame: Frame, u: [f32; 2], v: [f32; 2], w: [f32; 2], material: Material, stuff: Stuff) {
        let mut sketch = Sketch::new(frame);
        sketch.all_round(u, v, w, material);
        self.thing(frame, u, v, w, sketch, stuff);
    }

    /// A pane of glass, `w` out.
    pub fn pane(&mut self, frame: Frame, u: [f32; 2], v: [f32; 2], w: f32) {
        if u[1] - u[0] < 0.05 || v[1] - v[0] < 0.05 {
            return;
        }
        let shape = Shape::cuboid(Vec3::new(0.5 * (u[1] - u[0]), 0.5 * (v[1] - v[0]), 0.005));
        let middle = frame.at(0.5 * (u[0] + u[1]), 0.5 * (v[0] + v[1]), w);
        self.panes.push(Body::new_static(shape).with_position(middle).with_rotation(Quat::from_rotation_y(turn_of(frame))).with_density(2500.0).with_friction(0.4));
    }

    /// Stands a kit on the floor, facing out of the frame's wall and turned by `turn` more.
    pub fn stand(&mut self, key: u64, kit: &Arc<Kit>, frame: Frame, (u, v, w): (f32, f32, f32), turn: f32) {
        self.stood.push(Stood { key, kit: kit.clone(), at: frame.at(u, v, w), turn: turn_of(frame) + turn, storey: self.storey });
    }

    /// Lights a room that stands as its shop's wall does.
    pub fn room(&mut self, frame: Frame, u: [f32; 2], v: [f32; 2], w: [f32; 2], light: f32, color: Vec3) {
        let half = Vec3::new(u[1] - u[0], v[1] - v[0], w[1] - w[0]) * 0.5;
        let middle = frame.at(0.5 * (u[0] + u[1]), 0.5 * (v[0] + v[1]), 0.5 * (w[0] + w[1]));
        let high = middle + half;
        self.rooms.push((Room { low: middle - half, high, color, light, lamps: [middle.z, 2.4], hung: high.y - 0.05 }, turn_of(frame)));
    }

    pub fn append(&mut self, mut other: Works) {
        self.things.append(&mut other.things);
        self.panes.append(&mut other.panes);
        self.stood.append(&mut other.stood);
        self.rooms.append(&mut other.rooms);
        #[cfg(test)]
        self.doors.append(&mut other.doors);
    }

    /// Everything there is to bump into, the glass and the furniture with the rest.
    #[cfg(test)]
    pub fn solids(&self) -> Vec<Body> {
        let boxes = self.stood.iter().flat_map(|stood| {
            let turn = Quat::from_rotation_y(stood.turn);
            stood.kit.parts.iter().map(move |part| Body::new_static(Shape::cuboid((part.high - part.low) * 0.5)).with_position(stood.at + turn * ((part.low + part.high) * 0.5)).with_rotation(turn))
        });
        self.things.iter().map(|thing| thing.body.clone()).chain(self.panes.iter().cloned()).chain(boxes).collect()
    }
}

/// How much wider the ground's solid than it's drawn, m: somebody stood right on the line between two pieces would have neither under
/// them.
pub const LAP: f32 = 0.002;

/// What's under a flat piece of ground, straight down from its corners. The convex solid round the same points isn't it: that bridges
/// over whatever's a little hollow, and is sometimes nothing at all.
fn slab(top: &[Vec3], past: impl Fn(usize) -> f32, deep: f32) -> Option<Hull> {
    let count = top.len();
    let normal = (2..count).map(|k| (top[k - 1] - top[0]).cross(top[k] - top[0])).sum::<Vec3>();
    let round = normal.y.signum();
    // everything as far out as it goes on any side, cut back along each of them
    let most = (0..count).map(&past).fold(LAP, f32::max);
    let (low, high) = top.iter().fold((Vec3::MAX, Vec3::MIN), |(low, high), &p| (low.min(p), high.max(p)));
    let (low, high) = (low - most, high + most);
    let mut ring = vec![Vec3::new(low.x, 0.0, low.z), Vec3::new(low.x, 0.0, high.z), Vec3::new(high.x, 0.0, high.z), Vec3::new(high.x, 0.0, low.z)];
    for k in 0..count {
        let along = (top[(k + 1) % count] - top[k]).with_y(0.0).normalize_or_zero();
        let out = Vec3::new(-along.z, 0.0, along.x) * round;
        let edge = out.dot(top[k]) + past(k);
        let mut kept = Vec::with_capacity(ring.len() + 1);
        for (i, &p) in ring.iter().enumerate() {
            let q = ring[(i + 1) % ring.len()];
            let (sp, sq) = (edge - out.dot(p), edge - out.dot(q));
            if sp >= 0.0 {
                kept.push(p);
            }
            if (sp > 0.0 && sq < 0.0) || (sp < 0.0 && sq > 0.0) {
                kept.push(p.lerp(q, sp / (sp - sq)));
            }
        }
        ring = kept;
    }
    // corners a hair apart make sides too thin to be any
    ring.dedup_by(|a, b| a.distance_squared(*b) < 1e-6);
    let top: Vec<Vec3> = ring.into_iter().map(|p| p.with_y(top[0].y - ((p.x - top[0].x) * normal.x + (p.z - top[0].z) * normal.z) / normal.y)).collect();
    let down = |p: Vec3| p - Vec3::Y * deep;
    let mut faces = vec![top.clone(), top.iter().rev().map(|&p| down(p)).collect()];
    faces.extend((0..top.len()).map(|k| {
        let (a, b) = (top[k], top[(k + 1) % top.len()]);
        vec![b, a, down(a), down(b)]
    }));
    Hull::from_polygons(&faces.into_iter().map(|points| Polygon { points, interior: false }).collect::<Vec<_>>())
}

/// How far a corner of what's stood on can be out of the plane of the rest, m. More, and there's light to be seen between it and the
/// next.
const FLAT: f32 = 0.0015;

/// Cuts a convex piece of ground whose corners aren't in one plane into as few that are as there can be from one corner of it, so that
/// what's stood on is what's seen.
pub fn flats(top: &[Vec3]) -> Vec<Vec<Vec3>> {
    let level = |ring: &[Vec3]| {
        let normal = (2..ring.len()).map(|k| (ring[k - 1] - ring[0]).cross(ring[k] - ring[0])).sum::<Vec3>().normalize_or(Vec3::Y);
        let middle = ring.iter().sum::<Vec3>() / ring.len() as f32;
        ring.iter().all(|p| (*p - middle).dot(normal).abs() < FLAT)
    };
    if level(top) {
        return vec![top.to_vec()];
    }
    let from = |first: usize| {
        let at = |k: usize| top[(first + k) % top.len()];
        let mut flats: Vec<Vec<Vec3>> = Vec::new();
        for k in 2..top.len() {
            if let Some(last) = flats.last_mut() {
                last.push(at(k));
                if level(last) {
                    continue;
                }
                last.pop();
            }
            flats.push(vec![at(0), at(k - 1), at(k)]);
        }
        flats
    };
    (0..top.len()).map(from).min_by_key(Vec::len).unwrap_or_default()
}

/// The part of the flat ring `of` that's over the convex one `within`, both seen from above, at the height that one has there.
pub fn over(of: &[Vec3], within: &[Vec3]) -> Vec<Vec3> {
    let turn = |ring: &[Vec3]| (0..ring.len()).map(|k| { let (a, b) = (ring[k], ring[(k + 1) % ring.len()]); a.x * b.z - b.x * a.z }).sum::<f32>().signum();
    let round = turn(within);
    let mut left = of.to_vec();
    for k in 0..within.len() {
        let (a, b) = (within[k], within[(k + 1) % within.len()]);
        let side = |p: Vec3| ((b.x - a.x) * (p.z - a.z) - (b.z - a.z) * (p.x - a.x)) * round;
        let mut kept = Vec::with_capacity(left.len() + 1);
        for (i, &p) in left.iter().enumerate() {
            let q = left[(i + 1) % left.len()];
            let (sp, sq) = (side(p), side(q));
            if sp >= 0.0 {
                kept.push(p);
            }
            if (sp > 0.0 && sq < 0.0) || (sp < 0.0 && sq > 0.0) {
                kept.push(p.lerp(q, sp / (sp - sq)));
            }
        }
        left = kept;
    }
    let normal = (2..within.len()).map(|k| (within[k - 1] - within[0]).cross(within[k] - within[0])).sum::<Vec3>();
    for p in &mut left {
        p.y = within[0].y - ((p.x - within[0].x) * normal.x + (p.z - within[0].z) * normal.z) / normal.y;
    }
    left
}

/// The boxes there are to bump into of a piece of furniture: whatever of it's tall enough to stop somebody.
fn solids_of(kit: &Kit) -> Vec<[Vec3; 2]> {
    kit.parts.iter().filter(|part| part.high.y - part.low.y > 0.3).map(|part| [part.low, part.high]).collect()
}

/// How far a wall's turned from facing south, radians about y.
pub fn turn_of(frame: Frame) -> f32 {
    (-frame.along.z).atan2(frame.along.x)
}

/// A wall seen from outside, from the left end of it `a` to the right end `b`, with `u` running along it from `a` and `v` up from `y`.
pub fn facing(a: (f32, f32), b: (f32, f32), y: f32) -> Frame {
    let along = Vec3::new(b.0 - a.0, 0.0, b.1 - a.1).normalize();
    Frame { origin: Vec3::new(a.0, y, a.1), along, out: along.cross(Vec3::Y) }
}

/// The same wall with another face to it, from (u, w) `a` to `b` in its own space: the side of a bay or of a way in.
pub fn askew(frame: Frame, a: (f32, f32), b: (f32, f32)) -> Frame {
    let (p, q) = (frame.at(a.0, 0.0, a.1), frame.at(b.0, 0.0, b.1));
    facing((p.x, p.z), (q.x, q.z), frame.origin.y)
}

/// Paint or plaster of a colour as it's seen on a screen.
pub const fn paint(hex: u32) -> Paint {
    Paint(hex, 0.55)
}

/// A flat colour and how rough it is.
#[derive(Clone, Copy, Debug)]
pub struct Paint(pub u32, pub f32);

impl Paint {
    pub fn material(self) -> Material {
        Material::new(ink(self.0) * 0.82, self.1, 0.0, Surface::Plain)
    }
}

/// A wall's or a roof's facing, by the colour it's seen to be from across the street.
#[derive(Clone, Copy, Debug)]
pub enum Facing {
    Brick(u32),
    Render(u32),
    /// Yellow or buff bricks, which `Surface::Brickwork`'s burnt and orange ones would turn green.
    Pale(u32),
    /// Dressed stone, in courses.
    Stone(u32),
    /// Flat metal or concrete panels with joints between.
    Panels(u32),
    /// Stone all of a piece, as sills and copings are, and painted woodwork outside.
    Smooth(u32),
}

impl Facing {
    pub fn material(self) -> Material {
        match self {
            // `Surface::Brickwork` lays pale mortar between them, which is some of the colour they're seen to be
            Facing::Brick(hex) => Material::new(ink(hex) * 0.62, 0.93, 0.0, Surface::Brickwork),
            Facing::Render(hex) => Material::new(ink(hex) * 0.8, 0.92, 0.0, Surface::Plain),
            Facing::Stone(hex) => Material::new(ink(hex) * 0.8, 0.88, 0.0, Surface::Ashlar),
            Facing::Panels(hex) => Material::new(ink(hex) * 0.8, 0.5, 0.2, Surface::Cladding),
            Facing::Smooth(hex) => Material::new(ink(hex) * 0.8, 0.8, 0.0, Surface::Plain),
            Facing::Pale(hex) => Material::new(ink(hex) * 0.72, 0.9, 0.0, Surface::Setts),
        }
    }

    pub fn stuff(self) -> Stuff {
        stuff::behind(self.material())
    }
}

/// Something drawn in a wall's space, with whatever pattern's on it laid along the wall however it's turned.
pub struct Sketch {
    pub mesh: MeshData,
    pub frame: Frame,
}

impl Sketch {
    pub fn new(frame: Frame) -> Sketch {
        Sketch { mesh: MeshData::default(), frame }
    }

    /// A flat face, its corners as (u, v, w) going round anticlockwise as it's seen.
    pub fn face(&mut self, corners: &[[f32; 3]], material: Material) {
        let points: Vec<Vec3> = corners.iter().map(|&[u, v, w]| self.frame.at(u, v, w)).collect();
        let normal = (2..points.len()).map(|k| (points[k - 1] - points[0]).cross(points[k] - points[0])).sum::<Vec3>().normalize_or(self.frame.out);
        let from = self.mesh.vertices.len();
        self.mesh.add_polygon(&points, normal, material);
        // both ways along the ground run along the wall, and on into it at a corner: `Surface::Brickwork` and the rest pick one by
        // which way a face looks, which is no good to a wall that's between the two
        for (v, &[u, _, w]) in self.mesh.vertices[from..].iter_mut().zip(corners) {
            v.rest = match material.surface {
                // paving stood on end, at the size of bricks
                Surface::Setts => [(u + w) * 0.9, 0.0, v.position[1] * 1.33],
                _ => [u + w, v.position[1], u + w],
            };
        }
    }

    pub fn front(&mut self, u: [f32; 2], v: [f32; 2], w: f32, material: Material) {
        self.face(&[[u[0], v[0], w], [u[1], v[0], w], [u[1], v[1], w], [u[0], v[1], w]], material);
    }

    /// The same facing into the building.
    pub fn back(&mut self, u: [f32; 2], v: [f32; 2], w: f32, material: Material) {
        self.face(&[[u[1], v[0], w], [u[0], v[0], w], [u[0], v[1], w], [u[1], v[1], w]], material);
    }

    /// A face at `u` that looks along the wall, `on` to the right or back to the left.
    pub fn side(&mut self, u: f32, v: [f32; 2], w: [f32; 2], on: bool, material: Material) {
        let (a, b) = if on { (w[1], w[0]) } else { (w[0], w[1]) };
        self.face(&[[u, v[0], a], [u, v[0], b], [u, v[1], b], [u, v[1], a]], material);
    }

    pub fn top(&mut self, u: [f32; 2], v: f32, w: [f32; 2], material: Material) {
        self.face(&[[u[0], v, w[1]], [u[1], v, w[1]], [u[1], v, w[0]], [u[0], v, w[0]]], material);
    }

    pub fn under(&mut self, u: [f32; 2], v: f32, w: [f32; 2], material: Material) {
        self.face(&[[u[0], v, w[0]], [u[1], v, w[0]], [u[1], v, w[1]], [u[0], v, w[1]]], material);
    }

    /// A box that stands out from what's behind it: all of it but its back.
    pub fn boxed(&mut self, u: [f32; 2], v: [f32; 2], w: [f32; 2], material: Material) {
        self.front(u, v, w[1], material);
        self.side(u[0], v, w, false, material);
        self.side(u[1], v, w, true, material);
        self.top(u, v[1], w, material);
        self.under(u, v[0], w, material);
    }

    pub fn all_round(&mut self, u: [f32; 2], v: [f32; 2], w: [f32; 2], material: Material) {
        self.boxed(u, v, w, material);
        self.back(u, v, w[0], material);
    }

    /// Something flat that's `thick`, with its outline as (u, v) going round anticlockwise, standing on `w`.
    pub fn cut_out(&mut self, outline: &[(f32, f32)], w: f32, thick: f32, material: Material) {
        let front: Vec<[f32; 3]> = outline.iter().map(|&(u, v)| [u, v, w + thick]).collect();
        self.face(&front, material);
        for (k, &(u0, v0)) in outline.iter().enumerate() {
            let (u1, v1) = outline[(k + 1) % outline.len()];
            self.face(&[[u0, v0, w], [u1, v1, w], [u1, v1, w + thick], [u0, v0, w + thick]], material);
        }
    }

    /// An upright post with `sides` sides, from radius `r[0]` at the bottom to `r[1]` at the top.
    pub fn post(&mut self, (u, w): (f32, f32), v: [f32; 2], r: [f32; 2], sides: usize, material: Material) {
        self.mesh.append(&glengine::tube(self.frame.at(u, v[0], w), self.frame.at(u, v[1], w), r[0], r[1], sides, material));
    }

    pub fn append(&mut self, other: Sketch) {
        self.mesh.append(&other.mesh);
    }
}
