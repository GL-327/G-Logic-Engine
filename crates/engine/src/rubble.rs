//! Rubble too small to be worth a rigid body: chips of stone and brick, splinters, flakes and diced
//! glass. Each grain falls through the air, bounces off whatever's solid and comes to rest on it,
//! heaping up where others already lie, but grains don't push each other or anything else. A ray a
//! step each is all they cost while they fly and next to nothing lying still, so a wall can leave
//! thousands where rigid bodies would stop the game. When too much is loose at once, what's bigger goes the same way, as it
//! looks and as it was going (see `take_in`).

use crate::ballistics::CaseMetal;
use crate::meshing::hull_mesh;
use glam::{Mat4, Quat, Vec3};
use glengine_physics::fracture::clip_polyhedron;
use glengine_physics::{Body, BodyHandle, Hull, Rng, Shape, World};
use glengine_render::{DrawItem, Material, MeshData, MeshId, Renderer, Surface};
use rayon::prelude::*;
use glengine_physics::HashMap;
use std::sync::Arc;

/// What a material breaks up into.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum GrainShape {
    /// Jagged lumps: stone, brick, plaster, concrete.
    Chunk,
    /// Long and thin: wood.
    Splinter,
    /// Near enough cubes: toughened glass.
    Dice,
    /// Thin pointed flakes: ordinary glass.
    Shard,
    /// Cases and bullets, which have meshes of their own.
    Spent,
}

/// Different shapes drawn for each kind of grain.
const VARIANTS: usize = 6;
/// The most grains kept; past it the ones that have lain longest go.
const MAX_GRAINS: usize = 14_000;
/// The most one broken thing turns into, whatever its size.
const MOST_AT_ONCE: usize = 900;
/// The most in the air at once before what breaks next leaves only its biggest few: each is a ray a step.
const MOST_FLYING: usize = 1500;
const BIGGEST_FEW: usize = 10;
/// Masonry debris has far more small pieces than big ones: the number heavier than m goes about
/// as m^-0.9 (see RESEARCH.md).
const SIZE_POWER: f32 = 0.9;
/// Heaps are tracked on a grid this fine, m, and slump once steeper than about 45°.
const HEAP_CELL: f32 = 0.05;
/// The most pieces taken in there are before the ones that have lain longest go. Each is drawn by itself.
const MOST_PIECES: usize = 2600;
/// Pieces lie on each other by a grid as wide as they are, m.
const PILE_CELL: f32 = 0.25;
/// Loose rubble is about 40% air.
const PACKING: f32 = 0.6;
/// Slower than this, m/s, a grain that's touching something stops.
const REST_SPEED: f32 = 0.35;

struct Grain {
    position: Vec3,
    /// Where it was before the last step.
    was: Vec3,
    velocity: Vec3,
    rotation: Quat,
    spin: Vec3,
    /// Edge of the cube it would fill, m.
    size: f32,
    /// Index into `Rubble::kinds`, and which of its variants.
    kind: usize,
    variant: usize,
    density: f32,
    /// What it's lying on, and the cell of the heap it's part of if that's the ground.
    on: Option<(BodyHandle, Option<(i32, i32)>)>,
    /// Came to rest this step and hasn't been heaped yet.
    landed: bool,
    /// How big it's drawn, which for rubble is `size`.
    scale: f32,
    /// A spent case or bullet: it stays for good, and the world does things to it (see `weather`).
    kept: bool,
    /// The hardest bounce since the last `take_knocks`, kg·m/s.
    knock: f32,
    piece: Option<Box<Piece>>,
}

/// What was a body and has its own shape and look still.
struct Piece {
    mesh: MeshId,
    hull: Arc<Hull>,
    detail_origin: Vec3,
    /// Where the cracks that made it began, if it's glass.
    crack: Option<Vec3>,
}

/// How high what's come to rest lies, by the cell it's in: grains on a fine grid and pieces on a coarse one.
#[derive(Default)]
struct Heaps {
    grains: HashMap<(i32, i32), f32>,
    pieces: HashMap<(i32, i32), f32>,
}

#[derive(Default)]
pub(crate) struct Rubble {
    grains: Vec<Grain>,
    kinds: Vec<(GrainShape, Vec3, [MeshId; VARIANTS])>,
    /// Which of `kinds` each case and bullet is, by what it came from.
    spent: Vec<(String, usize)>,
    since_weathered: f32,
    heaps: Heaps,
    seed: u64,
    pieces: usize,
    flying: usize,
    /// Meshes of pieces that have gone.
    unused: Vec<MeshId>,
}

impl Rubble {
    /// Whether there's any between two corners of the world.
    pub(crate) fn lies_in(&self, low: Vec3, high: Vec3) -> bool {
        self.grains.iter().any(|grain| grain.position.cmpge(low).all() && grain.position.cmple(high).all())
    }

    pub fn clear(&mut self) {
        self.unused.extend(self.grains.drain(..).filter_map(|grain| Some(grain.piece?.mesh)));
        (self.heaps, self.pieces, self.seed) = (Heaps::default(), 0, 0);
    }

    /// The meshes nothing's drawn with any more, to be let go of.
    pub fn take_unused(&mut self) -> Vec<MeshId> {
        std::mem::take(&mut self.unused)
    }

    /// Has a loose body go on as a grain, drawn as it was with a mesh that's this one's from now on. It flies as it was flying, bounces off
    /// what's solid and lies on its nearest side. Nothing's bumped into by it, and it's only a ray a step until it lies still.
    pub fn take_in(&mut self, body: &Body, mesh: MeshId, detail_origin: Vec3, crack: Option<Vec3>) {
        let hull = match &body.shape {
            Shape::Hull(hull) => hull.clone(),
            Shape::Sphere { radius } => Arc::new(Hull::cuboid(Vec3::splat(radius * 0.8))),
            Shape::Plane => return self.unused.push(mesh),
        };
        let size = hull.volume().cbrt();
        let piece = Some(Box::new(Piece { mesh, hull, detail_origin, crack }));
        self.pieces += 1;
        self.grains.push(Grain {
            was: body.position,
            position: body.position,
            velocity: body.linear_velocity,
            rotation: body.rotation,
            spin: body.angular_velocity,
            size,
            kind: 0,
            variant: 0,
            density: body.density,
            on: None,
            landed: false,
            scale: 1.0,
            kept: false,
            knock: 0.0,
            piece,
        });
        if self.pieces > MOST_PIECES {
            self.lose(|grain| grain.piece.is_some(), MOST_PIECES / 20);
        }
    }

    /// Clears away the first `count` grains that are lying still and are `such`.
    fn lose(&mut self, such: impl Fn(&Grain) -> bool, count: usize) {
        let mut left = count;
        let (heaps, unused, pieces) = (&mut self.heaps, &mut self.unused, &mut self.pieces);
        self.grains.retain_mut(|grain| {
            if left == 0 || grain.kept || grain.on.is_none() || !such(grain) {
                return true;
            }
            left -= 1;
            lift(grain, heaps);
            if let Some(piece) = grain.piece.take() {
                unused.push(piece.mesh);
                *pieces -= 1;
            }
            false
        });
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.grains.len()
    }

    fn kind(&mut self, renderer: &mut Renderer, shape: GrainShape, stuff: Material) -> usize {
        if let Some(k) = self.kinds.iter().position(|k| k.0 == shape && k.1 == stuff.color) {
            return k;
        }
        let mut rng = Rng::new(shape as u64 * 97 + 5);
        let meshes = std::array::from_fn(|_| renderer.create_scenery(&hull_mesh(&grain_hull(shape, &mut rng), stuff, stuff)));
        self.kinds.push((shape, stuff.color, meshes));
        self.kinds.len() - 1
    }

    /// Breaks the whole of `body` up into grains of `stuff` no bigger than `biggest` m across, with
    /// `kick` added to the velocity they had as part of it.
    pub fn crumble(&mut self, renderer: &mut Renderer, body: &Body, stuff: Material, shape: GrainShape, biggest: f32, kick: Vec3) {
        let Shape::Hull(hull) = &body.shape else { return };
        let kind = self.kind(renderer, shape, stuff);
        // A broken unit leaves dust and many small grains, with at most a bat about a third of its size.
        let biggest = biggest.min(hull.volume().cbrt() / 3.0);
        self.fill(body, hull.volume(), hull.centroid, f32::MAX, kind, shape, biggest, kick);
    }

    /// Knocks `volume` m³ of grains out of `body` within `radius` of `point` (world space).
    #[allow(clippy::too_many_arguments)]
    pub fn spall(&mut self, renderer: &mut Renderer, body: &Body, point: Vec3, radius: f32, volume: f32, stuff: Material, shape: GrainShape, kick: Vec3) {
        let kind = self.kind(renderer, shape, stuff);
        self.fill(body, volume, body.to_local(point), radius, kind, shape, 0.035, kick);
    }

    #[allow(clippy::too_many_arguments)]
    fn fill(&mut self, body: &Body, volume: f32, around: Vec3, radius: f32, kind: usize, shape: GrainShape, biggest: f32, kick: Vec3) {
        let Shape::Hull(hull) = &body.shape else { return };
        self.seed = self.seed.wrapping_add(0x9E37_79B9);
        let mut rng = Rng::new(self.seed);
        let smallest = if shape == GrainShape::Dice { biggest } else { (biggest * 0.2).max(0.004) };
        // toughened glass dices evenly; everything else follows the power law
        let size = |rng: &mut Rng| match shape {
            GrainShape::Dice => biggest * rng.range(0.85, 1.1),
            _ => (smallest * (1.0 - rng.f32()).max(1e-4).powf(-1.0 / (3.0 * SIZE_POWER))).min(biggest),
        };
        let mut left = volume;
        let room = MOST_FLYING.saturating_sub(self.flying);
        // the smallest of them are left out first
        let smallest = if room < MOST_AT_ONCE { smallest + (biggest - smallest) * 0.6 * (1.0 - room as f32 / MOST_AT_ONCE as f32) } else { smallest };
        let size = |rng: &mut Rng| size(rng).max(smallest);
        for _ in 0..MOST_AT_ONCE.min(room.max(BIGGEST_FEW)) {
            if left <= 0.0 {
                break;
            }
            let size = size(&mut rng);
            left -= size.powi(3);
            let inside = |rng: &mut Rng| hull.min + (hull.max - hull.min) * Vec3::new(rng.f32(), rng.f32(), rng.f32());
            let spot = (0..12).map(|_| if radius < 1.0 { around + rng.unit_vector() * radius * rng.f32() } else { inside(&mut rng) }).find(|&p| hull.contains(p));
            let position = body.to_world(spot.unwrap_or(around));
            self.flying += 1;
            // each flies off a little its own way
            let scatter = rng.unit_vector() * (0.3 + kick.length() * 0.35) * rng.f32();
            self.grains.push(Grain {
                was: position,
                position,
                velocity: body.velocity_at(position) + kick * rng.range(0.4, 1.3) + scatter,
                rotation: Quat::from_scaled_axis(rng.unit_vector() * rng.range(0.0, 3.0)),
                spin: rng.unit_vector() * rng.range(0.0, 12.0) + body.angular_velocity,
                size,
                kind,
                variant: (rng.f32() * VARIANTS as f32) as usize % VARIANTS,
                density: body.density,
                on: None,
                landed: false,
                scale: size,
                kept: false,
                knock: 0.0,
                piece: None,
            });
        }
        let small = self.grains.len() - self.pieces;
        if small > MAX_GRAINS {
            let mut over = small - MAX_GRAINS;
            let heaps = &mut self.heaps;
            self.grains.retain_mut(|grain| {
                if over == 0 || grain.kept || grain.piece.is_some() {
                    return true;
                }
                over -= 1;
                lift(grain, heaps);
                false
            });
        }
    }

    /// Throws grains near a blast; `push(distance)` is its impulse per area there, Pa·s.
    pub fn blast(&mut self, center: Vec3, reach: f32, push: impl Fn(f32) -> Option<f32>) {
        for grain in &mut self.grains {
            let to = grain.position - center;
            let distance = to.length();
            if distance > reach {
                continue;
            }
            let Some(per_area) = push(distance.max(0.2)) else { continue };
            let speed = (per_area / (grain.density * grain.size)).min(60.0);
            if speed > REST_SPEED * 2.0 {
                lift(grain, &mut self.heaps);
                grain.velocity += (to.normalize_or(Vec3::Y) + Vec3::Y * 0.3).normalize() * speed;
            }
        }
    }

    /// A spent case, thrown out of a gun. It keeps its own shape until something changes it.
    #[allow(clippy::too_many_arguments)]
    pub fn drop_case(&mut self, renderer: &mut Renderer, round: &'static str, width: f32, length: f32, metal: CaseMetal, at: Vec3, velocity: Vec3, lying: Quat) {
        let kind = self.spent_kind(renderer, round.to_string(), |v| case_mesh(width, length, metal, v));
        self.drop_spent(kind, at, velocity, lying, width, 3500.0);
    }

    /// A spent bullet, as far out of shape as it got: `spread` times its width, and that much shorter.
    pub fn drop_bullet(&mut self, renderer: &mut Renderer, caliber: f32, spread: f32, length: f32, at: Vec3, velocity: Vec3) {
        let squashed = (spread * 4.0).round() * 0.25;
        let name = format!("bullet {:.1} {length} {squashed}", caliber * 1e3);
        let kind = self.spent_kind(renderer, name, |v| bullet_mesh(caliber, length, squashed, v));
        self.drop_spent(kind, at, velocity, Quat::IDENTITY, caliber * spread, 9000.0);
    }

    fn spent_kind(&mut self, renderer: &mut Renderer, name: String, mesh: impl Fn(usize) -> MeshData) -> usize {
        if let Some(known) = self.spent.iter().find(|s| s.0 == name) {
            return known.1;
        }
        let meshes = std::array::from_fn(|v| renderer.create_scenery(&mesh(v)));
        self.kinds.push((GrainShape::Spent, Vec3::splat(self.spent.len() as f32), meshes));
        self.spent.push((name, self.kinds.len() - 1));
        self.kinds.len() - 1
    }

    fn drop_spent(&mut self, kind: usize, position: Vec3, velocity: Vec3, rotation: Quat, size: f32, density: f32) {
        self.seed = self.seed.wrapping_add(0x9E37_79B9);
        let mut rng = Rng::new(self.seed);
        let spin = rng.unit_vector() * rng.range(8.0, 40.0);
        let variant = WHOLE;
        self.grains.push(Grain { position, was: position, velocity, rotation, spin, size, kind, variant, density, on: None, landed: false, scale: 1.0, kept: true, knock: 0.0, piece: None });
    }

    /// What happens to cases and bullets lying about: something heavy going over them flattens them, a
    /// foot sends them skittering, and blood that reaches them stays on them.
    fn weather(&mut self, world: &World, bloody: impl Fn(Vec3) -> bool) {
        let heavy: Vec<(Vec3, Vec3, Vec3, f32)> = world
            .bodies()
            .filter(|(_, b)| b.is_dynamic() && !b.is_sleeping() && b.linear_velocity.length() > 0.4)
            .map(|(_, b)| (b.aabb().0 - 0.01, b.aabb().1 + 0.01, b.linear_velocity, b.mass()))
            .collect();
        for grain in self.grains.iter_mut().filter(|g| g.kept && g.on.is_some()) {
            let over = heavy.iter().find(|(min, max, _, _)| grain.position.cmpge(*min).all() && grain.position.cmple(*max).all());
            match over {
                // a wheel and what's on it, or a lump of wall; a foot only knocks it about
                Some((_, _, _, mass)) if *mass > 15.0 => grain.variant = (grain.variant % 3 + 1).min(2) + grain.variant / 3 * 3,
                Some((_, _, velocity, _)) => {
                    grain.velocity = *velocity * 0.7 + Vec3::Y * 0.4;
                    grain.on = None;
                }
                None => {}
            }
            if grain.variant < 3 && bloody(grain.position) {
                grain.variant += 3;
            }
        }
    }

    pub fn step(&mut self, world: &World, bloody: impl Fn(Vec3) -> bool, dt: f32) {
        self.since_weathered += dt;
        if self.since_weathered > 0.1 {
            self.since_weathered = 0.0;
            self.weather(world, bloody);
        }
        // what they're lying on may have gone or started moving
        for grain in &mut self.grains {
            grain.was = grain.position;
            let Some((on, _)) = grain.on else { continue };
            let moved = match world.body(on) {
                None => Some(Vec3::ZERO),
                Some(b) if b.is_dynamic() && !b.is_sleeping() => Some(b.velocity_at(grain.position)).filter(|v| v.length() > REST_SPEED),
                Some(_) => None,
            };
            if let Some(velocity) = moved {
                lift(grain, &mut self.heaps);
                grain.velocity = velocity;
            }
        }
        let gravity = world.gravity;
        // a few hundred are done sooner than the last of several threads is, with the PC busy
        const FEW: usize = 256;
        self.flying = self.grains.iter().filter(|g| g.on.is_none()).count();
        if self.flying < FEW {
            self.grains.iter_mut().filter(|g| g.on.is_none()).for_each(|g| g.fly(world, gravity, dt));
        } else {
            self.grains.par_iter_mut().with_min_len(64).filter(|g| g.on.is_none()).for_each(|g| g.fly(world, gravity, dt));
        }
        for grain in self.grains.iter_mut().filter(|g| g.landed) {
            grain.landed = false;
            let Some((on, _)) = grain.on else { continue };
            if world.body(on).is_some_and(|b| !b.is_dynamic()) {
                // a case lies flat where it lands instead of joining the heap
                if grain.kept {
                    grain.rotation = lie_flat(grain.rotation);
                    continue;
                }
                grain.on = Some((on, Some(heap(grain, &mut self.heaps))));
            }
        }
    }

    /// The hardest `most` bounces since last asked, as where and the momentum, kg·m/s, below which none count.
    pub fn take_knocks(&mut self, most: usize) -> Vec<(Vec3, f32)> {
        const FAINTEST: f32 = 0.05;
        let mut knocks: Vec<(Vec3, f32)> = self.grains.iter_mut().filter(|g| g.knock > 0.0).map(|g| (g.position, std::mem::take(&mut g.knock))).filter(|k| k.1 > FAINTEST).collect();
        knocks.sort_by(|a, b| b.1.total_cmp(&a.1));
        knocks.truncate(most);
        knocks
    }

    /// Everything big enough to see from `eye`, `share` of the way there from where it was before the last step.
    pub fn draw(&self, eye: Vec3, share: f32, items: &mut Vec<DrawItem>) {
        // whatever cracks there were in a piece have long since run through it
        const ALL_THROUGH: f32 = 1.0e4;
        items.extend(self.grains.iter().filter(|g| g.size > g.position.distance(eye) * 0.0012).map(|g| DrawItem {
            mesh: g.piece.as_ref().map_or_else(|| self.kinds[g.kind].2[g.variant], |piece| piece.mesh),
            transform: Mat4::from_scale_rotation_translation(Vec3::splat(g.scale), g.rotation, g.was.lerp(g.position, share)),
            detail_origin: g.piece.as_ref().map_or_else(|| Vec3::new(g.variant as f32, g.size * 40.0, 0.0), |piece| piece.detail_origin),
            anatomy: None,
            crack_front: g.piece.as_ref().and_then(|piece| piece.crack).map_or(DrawItem::NO_CRACK, |at| at.extend(ALL_THROUGH)),
            skin: glam::Vec4::ZERO,
            hangs: None,
        }));
    }
}

impl Grain {
    fn fly(&mut self, world: &World, gravity: Vec3, dt: f32) {
        // a tumbling lump's drag: ½ρ·Cd·A/m with Cd about 1 and A/m = 1/(density·size)
        let drag = 0.6 / (self.density * self.size);
        self.velocity += gravity * dt;
        self.velocity /= 1.0 + drag * self.velocity.length() * dt;
        self.rotation = (Quat::from_scaled_axis(self.spin * dt) * self.rotation).normalize();
        let mut time = dt;
        // two bounces a step are plenty; after that it waits for the next one
        for _ in 0..2 {
            let speed = self.velocity.length();
            if speed * time < 1e-5 {
                break;
            }
            let dir = self.velocity / speed;
            let half = self.piece.as_ref().map_or(self.size * 0.4, |piece| piece.reaches(self.rotation, dir));
            let Some(hit) = world.raycast(self.position, dir, speed * time + half) else {
                self.position += self.velocity * time;
                return;
            };
            let travelled = (hit.distance - half).max(0.0);
            self.position += dir * travelled;
            time -= travelled / speed;
            // off a moving thing it bounces relative to that
            let carried = world.body(hit.body).map_or(Vec3::ZERO, |b| b.velocity_at(hit.point));
            let relative = self.velocity - carried;
            let into = relative.dot(hit.normal).min(0.0);
            let along = relative - hit.normal * relative.dot(hit.normal);
            self.knock = self.knock.max(self.density * PACKING * self.size.powi(3) * -into);
            // jagged lumps hardly bounce, and friction takes most of the rest
            let grip = (-into * 0.5 * 1.25 + 0.02).min(along.length());
            self.velocity = carried + along - along.normalize_or_zero() * grip - hit.normal * into * 0.25;
            self.spin = hit.normal.cross(along) / self.size.max(0.01) * 0.5;
            if let Some(piece) = self.piece.as_ref().filter(|_| hit.normal.y > 0.6) {
                // it comes down onto a side of it over its last few bounces
                let (flat, off) = piece.lies(self.rotation, hit.normal);
                let slow = 1.0 - ((self.velocity - carried).length() / 3.0).min(1.0);
                self.rotation = self.rotation.slerp(flat, 0.2 + 0.8 * slow * slow).normalize();
                if (self.velocity - carried).length() < REST_SPEED * 2.0 {
                    (self.rotation, self.position) = (flat, hit.point + hit.normal * off);
                    self.on = Some((hit.body, None));
                    self.landed = true;
                    (self.velocity, self.spin) = (Vec3::ZERO, Vec3::ZERO);
                    return;
                }
            }
            if (self.velocity - carried).length() < REST_SPEED && hit.normal.y > 0.6 {
                self.on = Some((hit.body, None));
                self.landed = true;
                (self.velocity, self.spin) = (Vec3::ZERO, Vec3::ZERO);
                return;
            }
        }
    }
}

impl Piece {
    /// How far it goes that way from its middle, turned like that.
    fn reaches(&self, rotation: Quat, dir: Vec3) -> f32 {
        let dir = rotation.inverse() * dir;
        self.hull.vertices.iter().map(|v| v.dot(dir)).fold(0.0, f32::max)
    }

    /// How it's turned when it lies on whichever side is nearest to facing down on what's under it, and how high its middle is then.
    fn lies(&self, rotation: Quat, up: Vec3) -> (Quat, f32) {
        let down = |normal: Vec3| -(rotation * normal).dot(up);
        // a narrow side is no more to stand on than an edge: what's furthest from its middle is narrowest
        let side = self.hull.faces.iter().max_by(|a, b| (down(a.normal) - a.offset / self.hull.max.length()).total_cmp(&(down(b.normal) - b.offset / self.hull.max.length())));
        side.map_or((rotation, 0.0), |side| (Quat::from_rotation_arc(rotation * side.normal, -up) * rotation, side.offset))
    }
}

/// A case's or bullet's meshes: as it left the gun, dented and flattened, then the same three bloody.
const WHOLE: usize = 0;

/// Turns something long (its length along its own Z) onto its side.
fn lie_flat(rotation: Quat) -> Quat {
    let along = rotation * Vec3::Z;
    let level = Vec3::new(along.x, 0.0, along.z).normalize_or(Vec3::X);
    Quat::from_rotation_arc(along, level) * rotation
}

/// A ring of points round Z, squashed flat by `flat` (1 is round).
fn ring(z: f32, radius: f32, flat: f32) -> Vec<Vec3> {
    (0..12).map(|i| i as f32 * std::f32::consts::TAU / 12.0).map(|a| Vec3::new(a.cos() * radius * (2.0 - flat).sqrt(), a.sin() * radius * flat, z)).collect()
}

/// A turned shape: rings joined end to end, closed at the first, and at the last unless it's `open`.
fn turned(rings: &[(Vec<Vec3>, Material)], open: bool) -> MeshData {
    let mut mesh = MeshData::default();
    for pair in rings.windows(2) {
        let ((a, stuff), (b, _)) = (&pair[0], &pair[1]);
        for i in 0..a.len() {
            let j = (i + 1) % a.len();
            let normal = (a[j] - a[i]).cross(b[i] - a[i]).normalize_or(Vec3::X);
            mesh.add_polygon(&[a[i], a[j], b[j], b[i]], normal, *stuff);
        }
    }
    let (first, last) = (&rings[0], &rings[rings.len() - 1]);
    mesh.add_polygon(&first.0.iter().rev().copied().collect::<Vec<_>>(), Vec3::NEG_Z, first.1);
    let dark = Material::new(Vec3::splat(0.01), 0.9, 0.0, Surface::Plain);
    mesh.add_polygon(&last.0, Vec3::Z, if open { dark } else { last.1 });
    mesh
}

fn stained(stuff: Material, bloody: bool) -> Material {
    if bloody { Material { color: stuff.color.lerp(Vec3::new(0.16, 0.01, 0.01), 0.75), roughness: 0.25, metallic: 0.1, ..stuff } } else { stuff }
}

fn case_mesh(width: f32, length: f32, metal: CaseMetal, variant: usize) -> MeshData {
    let (bloody, flat) = (variant >= 3, [1.0, 0.75, 0.18][variant % 3]);
    let brass = stained(Material::new(Vec3::new(0.72, 0.52, 0.22), 0.28, 1.0, Surface::Plain), bloody);
    let body = match metal {
        CaseMetal::Brass => brass,
        CaseMetal::Steel => stained(Material::new(Vec3::new(0.27, 0.29, 0.22), 0.45, 0.8, Surface::Plain), bloody),
        CaseMetal::Plastic => stained(Material::new(Vec3::new(0.45, 0.03, 0.03), 0.4, 0.0, Surface::Plain), bloody),
    };
    let (r, half) = (width * 0.5, length * 0.5);
    // a rim, a groove for the extractor, and on a rifle's a shoulder down to the neck
    let bottled = length > width * 3.2 && metal != CaseMetal::Plastic;
    let head = if metal == CaseMetal::Plastic { brass } else { body };
    let mut rings = vec![(ring(-half, r, flat), head), (ring(-half + r * 0.2, r, flat), head), (ring(-half + r * 0.3, r * 0.86, flat), head), (ring(-half + r * 0.5, r, flat), head)];
    if metal == CaseMetal::Plastic {
        rings.push((ring(-half + r * 1.4, r, flat), head));
        rings.push((ring(-half + r * 1.4, r * 0.98, flat), body));
    }
    if bottled {
        rings.extend([(ring(half * 0.55, r * 0.96, flat), body), (ring(half * 0.72, r * 0.64, flat), body), (ring(half, r * 0.64, flat), body)]);
    } else {
        rings.push((ring(half, r * 0.97, flat), body));
    }
    turned(&rings, true)
}

fn bullet_mesh(caliber: f32, length: f32, spread: f32, variant: usize) -> MeshData {
    let copper = stained(Material::new(Vec3::new(0.5, 0.27, 0.16), 0.4, 0.9, Surface::Metal), variant >= 3);
    let lead = stained(Material::new(Vec3::new(0.24, 0.24, 0.26), 0.6, 0.6, Surface::Metal), variant >= 3);
    let flat = [1.0, 0.8, 0.4][variant % 3];
    let r = caliber * 0.5;
    // what its nose spread into comes off its length
    let long = caliber * length / spread.powi(2).max(1.0);
    let rings = [(ring(0.0, r * 0.9, flat), copper), (ring(long * 0.45, r * (1.0 + (spread - 1.0) * 0.4), flat), copper), (ring(long * 0.75, r * spread, flat), lead), (ring(long, r * if spread > 1.1 { spread * 0.7 } else { 0.25 }, flat), lead)];
    turned(&rings, false)
}

/// How much higher a grain makes its cell of the heap, m, for how wide the cells are.
fn heaped(size: f32, cell: f32) -> f32 {
    size.powi(3) / (PACKING * cell * cell)
}

impl Heaps {
    /// The heights a grain's counted in, and how wide a cell of them is.
    fn of(&mut self, grain: &Grain) -> (&mut HashMap<(i32, i32), f32>, f32) {
        if grain.piece.is_some() { (&mut self.pieces, PILE_CELL) } else { (&mut self.grains, HEAP_CELL) }
    }
}

fn lift(grain: &mut Grain, heaps: &mut Heaps) {
    if let Some((_, Some(at))) = grain.on.take() {
        let (heights, cell) = heaps.of(grain);
        *heights.entry(at).or_default() -= heaped(grain.size, cell);
    }
}

/// Puts a grain that's just landed on top of what lies there already, rolling it off to the lowest
/// side first while that's steep. Returns the cell it ended up in.
fn heap(grain: &mut Grain, heaps: &mut Heaps) -> (i32, i32) {
    let (heaps, wide) = heaps.of(grain);
    let mut cell = ((grain.position.x / wide).floor() as i32, (grain.position.z / wide).floor() as i32);
    let height = |heaps: &HashMap<(i32, i32), f32>, c: (i32, i32)| heaps.get(&c).copied().unwrap_or(0.0);
    for _ in 0..12 {
        let lowest = [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .map(|(x, z)| (cell.0 + x, cell.1 + z))
            .into_iter()
            .min_by(|&a, &b| height(heaps, a).total_cmp(&height(heaps, b)))
            .unwrap();
        if height(heaps, cell) - height(heaps, lowest) < wide {
            break;
        }
        grain.position += Vec3::new((lowest.0 - cell.0) as f32, 0.0, (lowest.1 - cell.1) as f32) * wide;
        cell = lowest;
    }
    grain.position.y += height(heaps, cell).max(0.0);
    *heaps.entry(cell).or_default() += heaped(grain.size, wide);
    cell
}

/// A grain of unit volume or thereabouts.
fn grain_hull(shape: GrainShape, rng: &mut Rng) -> Hull {
    let stretch = match shape {
        GrainShape::Chunk => Vec3::new(rng.range(0.5, 0.8), rng.range(0.35, 0.6), rng.range(0.5, 0.75)),
        GrainShape::Splinter => Vec3::new(rng.range(0.1, 0.2), rng.range(0.08, 0.15), rng.range(2.0, 4.0)),
        GrainShape::Dice | GrainShape::Spent => Vec3::splat(0.5),
        GrainShape::Shard => Vec3::new(rng.range(0.7, 1.3), 0.12, rng.range(0.9, 1.6)),
    };
    let points: Vec<Vec3> = match shape {
        // a block with its corners and edges knocked off every which way
        GrainShape::Chunk => {
            let mut block = Hull::cuboid(stretch).polygons();
            for _ in 0..7 {
                let way = (rng.unit_vector() / stretch).normalize();
                let reach = block.iter().flat_map(|p| &p.points).map(|p| p.dot(way)).fold(0.0, f32::max);
                let cut = clip_polyhedron(&block, way, reach * rng.range(0.55, 0.85));
                if !cut.is_empty() {
                    block = cut;
                }
            }
            return Hull::from_polygons(&block).unwrap_or_else(|| Hull::cuboid(stretch));
        }
        // a ragged middle drawn out to a point at each end
        GrainShape::Splinter => {
            let side = |rng: &mut Rng, z: f32| Vec3::new(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), z);
            let mut points: Vec<Vec3> = (0..7).map(|_| { let z = rng.range(-0.6, 0.6); side(rng, z) }).collect();
            points.extend([Vec3::NEG_Z, Vec3::Z]);
            points.into_iter().map(|p| p * stretch).collect()
        }
        GrainShape::Dice | GrainShape::Spent => Hull::cuboid(stretch).vertices.iter().map(|&v| v * rng.range(0.85, 1.1)).collect(),
        GrainShape::Shard => {
            let corners = [0.0f32, 2.0, 3.6].map(|a| a + rng.range(-0.4, 0.4));
            corners.iter().flat_map(|a| [-1.0, 1.0].map(|y| Vec3::new(a.cos(), y, a.sin()) * stretch)).collect()
        }
    };
    Hull::from_points(&points).unwrap_or_else(|| Hull::cuboid(stretch))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn broken_brick(height: f32) -> (World, Rubble) {
        let mut world = World::new();
        world.add_body(Body::new_static(Shape::Plane));
        let brick = Body::new_dynamic(Shape::cuboid(Vec3::new(0.1075, 0.0325, 0.05125)), 1900.0).with_position(Vec3::Y * height);
        let mut rubble = Rubble::default();
        rubble.fill(&brick, 0.00143, Vec3::ZERO, f32::MAX, 0, GrainShape::Chunk, 0.04, Vec3::ZERO);
        (world, rubble)
    }

    #[test]
    fn rubble_falls_and_heaps_up() {
        let (world, mut rubble) = broken_brick(1.0);
        assert!(rubble.len() > 30, "only {} grains from a brick", rubble.len());
        for _ in 0..240 {
            rubble.step(&world, |_| false, 1.0 / 60.0);
        }
        assert!(rubble.grains.iter().all(|g| g.on.is_some()), "some never came to rest");
        assert!(rubble.grains.iter().all(|g| (0.0..0.25).contains(&g.position.y)), "some sank or hang in the air");
    }

    #[test]
    fn a_piece_taken_in_goes_on_as_it_was_going_and_lies_flat_on_what_is_under_it() {
        let mut world = World::new();
        world.add_body(Body::new_static(Shape::Plane));
        let half = Vec3::new(0.2, 0.03, 0.12);
        let mut rubble = Rubble::default();
        let mut mesh = None;
        crate::Context::with_hidden(|ctx| mesh = Some(ctx.renderer.create_mesh(&MeshData::default())));
        for k in 0..40 {
            let turned = Quat::from_scaled_axis(Vec3::new(k as f32, 1.3 * k as f32, 0.4));
            let body = Body::new_dynamic(Shape::cuboid(half), 900.0).with_position(Vec3::new(k as f32, 1.5, 0.0)).with_rotation(turned).with_velocity(Vec3::Z * 3.0);
            rubble.take_in(&body, mesh.unwrap(), Vec3::ZERO, None);
        }
        for _ in 0..360 {
            rubble.step(&world, |_| false, 1.0 / 60.0);
        }
        for grain in &rubble.grains {
            assert!(grain.on.is_some() && grain.position.z > 0.3, "one stopped in the air or never went anywhere: {}", grain.position);
            let low = Hull::cuboid(half).vertices.iter().map(|&v| (grain.position + grain.rotation * v).y).fold(f32::MAX, f32::min);
            assert!(low.abs() < 0.01, "one's lowest corner is {low} m from the floor");
            assert!((0..3).any(|k| (grain.rotation * Vec3::AXES[k]).y.abs() > 0.999), "one's balanced on an edge");
        }
        rubble.clear();
        assert_eq!(rubble.take_unused().len(), 40, "their meshes are kept for nobody");
    }

    #[test]
    fn most_grains_are_small_but_most_of_the_stuff_is_in_the_big_ones() {
        let (_, rubble) = broken_brick(1.0);
        let small = rubble.grains.iter().filter(|g| g.size < 0.02).count();
        assert!(small * 2 > rubble.len(), "{small} of {} are small", rubble.len());
        let total: f32 = rubble.grains.iter().map(|g| g.size.powi(3)).sum();
        assert!((total / 0.00143 - 1.0).abs() < 0.1, "a brick turned into {total} m³");
    }

    #[test]
    fn rubble_drops_when_what_it_lay_on_goes() {
        let (mut world, mut rubble) = broken_brick(1.0);
        let shelf = world.add_body(Body::new_static(Shape::cuboid(Vec3::new(1.0, 0.05, 1.0))).with_position(Vec3::Y * 0.7));
        for _ in 0..120 {
            rubble.step(&world, |_| false, 1.0 / 60.0);
        }
        assert!(rubble.grains.iter().all(|g| g.position.y > 0.7), "fell through the shelf");
        world.remove_body(shelf);
        for _ in 0..180 {
            rubble.step(&world, |_| false, 1.0 / 60.0);
        }
        assert!(rubble.grains.iter().all(|g| g.position.y < 0.3), "left hanging where the shelf was");
    }
}
