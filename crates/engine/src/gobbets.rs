//! What comes off someone too small to be a piece of them: lumps of muscle with skin on one side, fat, brain, splinters
//! of bone and strings. Each flies and tumbles, slaps onto whatever it meets and leaves blood there. On a floor it lies
//! where it slides to, on a wall it sticks a moment and slides down, and off a ceiling it drops. Nothing else meets
//! them, as with `rubble`: a ray a step while they're moving is all they cost.

use crate::gore::Gore;
use crate::meshing::{hull_mesh, noise};
use glam::{Mat4, Quat, Vec3};
use glengine_physics::{BodyHandle, HashMap, Hull, Rng, World};
use glengine_render::{DrawItem, Material, MeshData, MeshId, Renderer, Surface, Tissue};
use rayon::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stuff {
    Meat,
    /// Skin with the fat and muscle that were under it.
    Skinned,
    Fat,
    /// A splinter off a long bone or a rib.
    Bone,
    /// A chip of the skull, curved and flat.
    Skull,
    Brain,
    /// Tendon, nerve, vessel: a few centimetres of cord.
    Cord,
    Liver,
    Lung,
    Bowel,
}

/// Different shapes drawn for each kind of stuff. The first half are for bits big enough to look at.
const VARIANTS: usize = 6;
/// The most there are; past it the ones that have lain longest go.
const MOST: usize = 900;
/// The most marks of blood they leave in one step.
const MARKS: usize = 14;
/// How fast one creeps down a wall as it loses its hold, m/s, and how far it goes between the marks it leaves.
const CREEPS: f32 = 0.09;
const STREAK: f32 = 0.05;
/// Flesh weighs about what water does, kg/m³.
const DENSITY: f32 = 1050.0;

struct Gobbet {
    at: Vec3,
    /// Where it was before the last step.
    was: Vec3,
    velocity: Vec3,
    turn: Quat,
    spin: Vec3,
    /// How far across it is, m.
    size: f32,
    /// Index into `Gobbets::looks`, and which of its variants.
    look: usize,
    variant: usize,
    /// How long it's been in the air, s: it starts inside whoever it came off, so nothing that moves stops it at first.
    flown: f32,
    on: Option<Hold>,
    /// Blood it leaves this step: where, which way that faces, and the way it was going there.
    marks: Option<(Vec3, Vec3, Vec3)>,
    /// How much of the blood on it is left to leave, 0 to 1.
    wet: f32,
}

/// What a gobbet's come to rest on: where on it and which way it lies there, in that body's space.
struct Hold {
    body: BodyHandle,
    at: Vec3,
    out: Vec3,
    turn: Quat,
    /// How long it goes on sticking, s; forever on a floor.
    grip: f32,
    slid: f32,
}

#[derive(Default)]
pub(crate) struct Gobbets {
    all: Vec<Gobbet>,
    looks: Vec<(Stuff, Vec3, [MeshId; VARIANTS])>,
    seed: u64,
}

impl Gobbets {
    /// Whether there are any between two corners of the world.
    pub(crate) fn lie_in(&self, low: Vec3, high: Vec3) -> bool {
        self.all.iter().any(|bit| bit.at.cmpge(low).all() && bit.at.cmple(high).all())
    }
}

impl Stuff {
    /// What a bit of `tissue` comes away as, `depth` under the skin.
    pub(crate) fn of(tissue: Tissue, depth: f32, head: bool, rng: &mut Rng) -> Option<Stuff> {
        let half = rng.f32() < 0.5;
        Some(match tissue {
            Tissue::Skin | Tissue::Fat if depth < 0.007 && half => Stuff::Skinned,
            Tissue::Skin | Tissue::Fat | Tissue::Gland => Stuff::Fat,
            Tissue::Muscle | Tissue::Tongue | Tissue::Heart | Tissue::Uterus | Tissue::Esophagus => if rng.f32() < 0.12 { Stuff::Cord } else { Stuff::Meat },
            Tissue::Bone | Tissue::SpongyBone | Tissue::Tooth => if head { Stuff::Skull } else { Stuff::Bone },
            Tissue::Brain | Tissue::Fluid => Stuff::Brain,
            Tissue::Tendon | Tissue::Nerve | Tissue::Artery | Tissue::Vein | Tissue::Airway | Tissue::Cartilage | Tissue::Disc => Stuff::Cord,
            Tissue::Liver | Tissue::Spleen | Tissue::Kidney | Tissue::Thyroid | Tissue::Pancreas => Stuff::Liver,
            Tissue::Lung => Stuff::Lung,
            Tissue::Gut | Tissue::Colon | Tissue::Stomach | Tissue::Bladder | Tissue::Gallbladder => Stuff::Bowel,
            Tissue::Erectile | Tissue::Testis | Tissue::Ovary => Stuff::Meat,
            Tissue::Blood | Tissue::ArterialBlood | Tissue::Air | Tissue::Eye | Tissue::Lens => return None,
        })
    }
}

impl Gobbets {
    pub(crate) fn clear(&mut self) {
        self.all.clear();
        self.seed = 0;
    }

    /// One bit of `stuff`, `size` m across, leaves `at` going `velocity`. `skin` is the colour of whoever it's off.
    pub(crate) fn throw(&mut self, renderer: &mut Renderer, stuff: Stuff, skin: Vec3, at: Vec3, velocity: Vec3, size: f32) {
        self.seed = self.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut rng = Rng::new(self.seed);
        let color = if stuff == Stuff::Skinned { skin } else { Vec3::ZERO };
        let look = self.looks.iter().position(|l| l.0 == stuff && l.1 == color).unwrap_or_else(|| {
            let meshes = std::array::from_fn(|v| renderer.create_scenery(&mesh_of(stuff, color, v)));
            self.looks.push((stuff, color, meshes));
            self.looks.len() - 1
        });
        if self.all.len() >= MOST {
            let oldest = self.all.iter().position(|g| g.on.is_some()).unwrap_or(0);
            self.all.remove(oldest);
        }
        let half = VARIANTS / 2;
        let variant = (rng.f32() * half as f32) as usize % half + if size < 0.012 { half } else { 0 };
        let turn = Quat::from_scaled_axis(rng.unit_vector() * rng.range(0.0, 3.0));
        let spin = rng.unit_vector() * rng.range(2.0, 30.0) * (0.02 / size.max(0.006)).min(2.0);
        self.all.push(Gobbet { at, was: at, velocity, turn, spin, size, look, variant, flown: 0.0, on: None, marks: None, wet: 1.0 });
    }

    pub(crate) fn step(&mut self, world: &World, gore: &mut Gore, dt: f32) {
        let gravity = world.gravity;
        self.all.par_iter_mut().with_min_len(64).for_each(|g| {
            g.was = g.at;
            if g.on.is_some() {
                g.hold(world, gravity, dt);
            } else {
                g.fly(world, gravity, dt);
            }
        });
        self.all.retain(|g| g.at.is_finite() && g.at.y > -50.0);
        for g in self.all.iter_mut().filter(|g| g.marks.is_some() && g.wet > 0.05).take(MARKS) {
            let Some((at, out, going)) = g.marks.take() else { continue };
            // it leaves a print about its own size, drawn out the way it was sliding, and less each time
            gore.splat(at, out, g.size * (0.5 + 0.7 * g.wet), going.clamp_length_max(1.6));
            g.wet *= 0.7;
        }
    }

    pub(crate) fn draw(&self, eye: Vec3, share: f32, items: &mut Vec<DrawItem>) {
        items.extend(self.all.iter().filter(|g| g.size > g.at.distance(eye) * 0.0012).map(|g| DrawItem {
            mesh: self.looks[g.look].2[g.variant],
            transform: Mat4::from_scale_rotation_translation(Vec3::splat(g.size), g.turn, g.was.lerp(g.at, share)),
            detail_origin: Vec3::new(g.variant as f32 * 0.37, g.size * 40.0, 0.0),
            anatomy: None,
            crack_front: DrawItem::NO_CRACK,
            skin: glam::Vec4::ZERO,
            hangs: None,
        }));
    }
}

impl Gobbet {
    /// How far its middle sits off what it's lying on: it's soft, and settles onto its flat side.
    fn sits(&self) -> f32 {
        self.size * 0.17
    }

    fn fly(&mut self, world: &World, gravity: Vec3, dt: f32) {
        self.flown += dt;
        // ½ρ·Cd·A/m with Cd about 1 and A/m = 1/(density·size), as for a grain of rubble
        let drag = 0.6 / (DENSITY * self.size);
        self.velocity += gravity * dt;
        self.velocity /= 1.0 + drag * self.velocity.length() * dt;
        self.turn = (Quat::from_scaled_axis(self.spin * dt) * self.turn).normalize();
        let speed = self.velocity.length();
        if speed * dt < 1e-6 {
            return;
        }
        let dir = self.velocity / speed;
        let sits = self.sits();
        let young = self.flown < 0.15;
        let Some(hit) = world.raycast_filtered(self.at, dir, speed * dt + sits, |_, body| !young || !body.is_dynamic()) else {
            self.at += self.velocity * dt;
            return;
        };
        self.at += dir * (hit.distance - sits).max(0.0);
        let carried = world.body(hit.body).map_or(Vec3::ZERO, |b| b.velocity_at(hit.point));
        let into = -(self.velocity - carried).dot(hit.normal);
        let along = self.velocity - carried + hit.normal * into;
        let up = -hit.normal.dot(gravity.normalize_or(Vec3::NEG_Y));
        // where it struck, and again as it slides
        if into > 0.8 || along.length() > 0.5 {
            self.marks = Some((hit.point, hit.normal, along * 0.12));
        }
        let flat = up > 0.55;
        // Wet flesh thrown at a wall sticks, a small bit for seconds and a fistful hardly at all.
        let sticks = !flat && into > 0.7 && self.size < 0.04 + 0.03 * noise(self.at * 40.0, 3);
        if (flat && along.length() < 0.25 && into < 0.9) || sticks {
            let Some(body) = world.body(hit.body) else { return };
            // it comes down on its flat side
            let flat_way = self.turn * Vec3::Z;
            let to = if flat_way.dot(hit.normal) < 0.0 { -hit.normal } else { hit.normal };
            let turn = Quat::from_rotation_arc(flat_way, to) * self.turn;
            let back = body.rotation.inverse();
            let grip = if flat { f32::MAX } else { (0.5 + 0.5 * noise(self.at * 90.0, 7)) * 5.0 * (0.012 / self.size.max(0.006)).min(1.5) + 0.3 };
            self.on = Some(Hold { body: hit.body, at: body.to_local(hit.point + hit.normal * sits), out: back * hit.normal, turn: back * turn, grip, slid: 0.0 });
            return;
        }
        // it hardly bounces, and drags to a stop over a hand's breadth or two: friction takes what the blow pressed it with
        // and its weight while it slides
        let rubbed = (into.max(0.0) * 0.45 + 7.0 * dt * up.max(0.0)).min(along.length());
        self.velocity = carried + along - along.normalize_or_zero() * rubbed + hit.normal * into.max(0.0) * 0.12;
        self.spin = hit.normal.cross(along) / self.size.max(0.01) * 0.4;
    }

    /// On something: goes with it, and slides down it if it's a wall until it lets go.
    fn hold(&mut self, world: &World, gravity: Vec3, dt: f32) {
        let size = self.size;
        let sits = self.sits();
        let Some(on) = &mut self.on else { return };
        let Some(body) = world.body(on.body) else {
            (self.on, self.flown) = (None, 1.0);
            return;
        };
        let (at, out) = (body.to_world(on.at), body.rotation * on.out);
        (self.at, self.turn) = (at, body.rotation * on.turn);
        if on.grip == f32::MAX {
            // what it lay on has been tipped up
            if body.is_dynamic() && out.dot(gravity) > -4.0 {
                on.grip = 0.4;
            }
            return;
        }
        on.grip -= dt;
        let down = gravity - out * gravity.dot(out);
        let pace = CREEPS * (1.0 - on.grip).clamp(0.15, 1.0) * (size / 0.012).clamp(0.5, 2.0);
        let next = at + down.normalize_or_zero() * pace * dt;
        let still = world.raycast(next + out * 0.03, -out, 0.06 + sits).filter(|hit| hit.body == on.body);
        let Some(hit) = still.filter(|_| on.grip > 0.0) else {
            self.velocity = body.velocity_at(at) + out * 0.15 + down.normalize_or_zero() * pace;
            (self.on, self.flown) = (None, 0.0);
            return;
        };
        on.at = body.to_local(hit.point + hit.normal * sits);
        on.slid += pace * dt;
        if on.slid > STREAK {
            on.slid = 0.0;
            self.marks = Some((hit.point, hit.normal, down.normalize_or_zero() * 1.6));
        }
    }
}

/// A ball of triangles a unit across its radius, an icosahedron's each split in four `splits` times.
fn ball(splits: usize) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    const T: f32 = std::f32::consts::GOLDEN_RATIO;
    #[rustfmt::skip]
    let corners = [(-1.0, T, 0.0), (1.0, T, 0.0), (-1.0, -T, 0.0), (1.0, -T, 0.0), (0.0, -1.0, T), (0.0, 1.0, T), (0.0, -1.0, -T), (0.0, 1.0, -T), (T, 0.0, -1.0), (T, 0.0, 1.0), (-T, 0.0, -1.0), (-T, 0.0, 1.0)];
    let mut points: Vec<Vec3> = corners.map(|(x, y, z)| Vec3::new(x, y, z).normalize()).to_vec();
    #[rustfmt::skip]
    let mut faces: Vec<[u32; 3]> = vec![
        [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
        [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
    ];
    for _ in 0..splits {
        let mut halves: HashMap<(u32, u32), u32> = HashMap::default();
        let mut finer = Vec::with_capacity(faces.len() * 4);
        for [a, b, c] in faces {
            let [ab, bc, ca] = [(a, b), (b, c), (c, a)].map(|(i, j)| {
                *halves.entry((i.min(j), i.max(j))).or_insert_with(|| {
                    points.push((points[i as usize] + points[j as usize]).normalize());
                    points.len() as u32 - 1
                })
            });
            finer.extend([[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
        }
        faces = finer;
    }
    (points, faces)
}

/// The colours of what's inside, the same as `gbuffer.wgsl` paints a cut face with.
const MUSCLE: [Vec3; 2] = [Vec3::new(0.2, 0.012, 0.012), Vec3::new(0.36, 0.038, 0.032)];
const FAT: Vec3 = Vec3::new(0.8, 0.55, 0.24);
const BONE: Vec3 = Vec3::new(0.84, 0.73, 0.55);

/// One of the shapes a bit of `stuff` comes in, about 1 across the longest way of it. How bloody it is goes in its
/// metalness, as for skin.
fn mesh_of(stuff: Stuff, skin: Vec3, variant: usize) -> MeshData {
    let seed = stuff as u32 * 31 + variant as u32 * 7 + 1;
    let mut rng = Rng::new(seed as u64 * 977 + 13);
    let flesh = |color: Vec3, bloody: f32| Material::new(color, 0.32, bloody, Surface::Flesh);
    match stuff {
        Stuff::Bone => {
            // split lengthwise and snapped off slantwise at both ends
            let (wide, thick) = (rng.range(0.13, 0.24), rng.range(0.07, 0.13));
            let mut points: Vec<Vec3> = (0..9).map(|_| Vec3::new(rng.range(-wide, wide), rng.range(-0.34, 0.34), rng.range(-thick, thick))).collect();
            points.extend([Vec3::new(rng.range(-0.06, 0.06), 0.5, 0.0), Vec3::new(rng.range(-0.06, 0.06), -0.5, 0.0)]);
            let hull = Hull::from_points(&points).unwrap_or_else(|| Hull::cuboid(Vec3::new(wide, 0.4, thick)));
            hull_mesh(&hull, flesh(BONE, 0.45), flesh(BONE * Vec3::new(0.8, 0.45, 0.4), 0.8))
        }
        Stuff::Skull => {
            let count = 5 + variant % 3;
            let corners = (0..count).flat_map(|k| {
                let turn = (k as f32 + rng.range(-0.3, 0.3)) / count as f32 * std::f32::consts::TAU;
                let far = rng.range(0.32, 0.5);
                [-0.07, 0.07].map(|z| Vec3::new(turn.cos() * far, turn.sin() * far, z))
            });
            let points: Vec<Vec3> = corners.chain([Vec3::new(0.0, 0.0, 0.12)]).collect();
            let hull = Hull::from_points(&points).unwrap_or_else(|| Hull::cuboid(Vec3::new(0.4, 0.4, 0.07)));
            hull_mesh(&hull, flesh(BONE, 0.5), flesh(BONE, 0.5))
        }
        Stuff::Cord => {
            // pale tendon or nerve, or dark vessel, curled up as it sprang back
            let pale = variant.is_multiple_of(2);
            let color = if pale { Vec3::new(0.74, 0.6, 0.5) } else { Vec3::new(0.42, 0.1, 0.09) };
            const SIDES: usize = 5;
            let (bend, twist) = (rng.range(1.5, 4.0), rng.range(-2.0, 2.0));
            let path: Vec<Vec3> = (0..8).map(|i| {
                let t = i as f32 / 7.0;
                Vec3::new((t * bend).sin() * 0.25, t - 0.5, (t * bend * 0.8 + twist).cos() * 0.08)
            }).collect();
            let mut mesh = MeshData::default();
            for (i, &p) in path.iter().enumerate() {
                let along = (path[(i + 1).min(7)] - path[i.saturating_sub(1)]).normalize_or(Vec3::Y);
                let across = Vec3::Z.reject_from(along).normalize_or(Vec3::X);
                let over = along.cross(across);
                let wide = if i == 0 || i == 7 { 0.018 } else { 0.05 + 0.02 * noise(p * 9.0, seed) };
                for k in 0..SIDES {
                    let turn = k as f32 / SIDES as f32 * std::f32::consts::TAU;
                    let out = across * turn.cos() + over * turn.sin();
                    mesh.add_vertex(p + out * wide, out, flesh(color, 0.5));
                }
            }
            for i in 0..7u32 {
                for k in 0..SIDES as u32 {
                    let next = (k + 1) % SIDES as u32;
                    let [a, b, c, d] = [i * SIDES as u32 + k, i * SIDES as u32 + next, (i + 1) * SIDES as u32 + k, (i + 1) * SIDES as u32 + next];
                    mesh.indices.extend([a, c, b, b, c, d]);
                }
            }
            mesh
        }
        _ => {
            // a lump pulled out of shape, rough at a couple of sizes; a flap of skin is flatter and its skin's smooth
            let (stretch, rough) = match stuff {
                Stuff::Skinned => (Vec3::new(1.0, rng.range(0.6, 0.95), rng.range(0.34, 0.5)), 0.3),
                Stuff::Brain => (Vec3::new(1.0, rng.range(0.65, 0.9), rng.range(0.5, 0.7)), 0.24),
                Stuff::Fat => (Vec3::new(1.0, rng.range(0.6, 0.9), rng.range(0.45, 0.65)), 0.32),
                Stuff::Liver | Stuff::Lung => (Vec3::new(1.0, rng.range(0.6, 0.85), rng.range(0.35, 0.6)), 0.26),
                _ => (Vec3::new(1.0, rng.range(0.4, 0.7), rng.range(0.34, 0.55)), 0.42),
            };
            let (dirs, faces) = ball(if variant < VARIANTS / 2 { 2 } else { 1 });
            let place = |d: Vec3| {
                let r = 1.0 + rough * (noise(d * 1.7 + 5.0, seed) + 0.6 * noise(d * 3.9, seed ^ 5) + 0.35 * noise(d * 8.0, seed ^ 9));
                let mut p = d * r * 0.5 * stretch;
                // cut off square on the side the skin is
                if stuff == Stuff::Skinned {
                    p.z = p.z.min(0.09 * stretch.z + 0.05 * noise(d * 2.0, seed ^ 3));
                }
                p
            };
            let points: Vec<Vec3> = dirs.iter().map(|&d| place(d)).collect();
            let mut normals = vec![Vec3::ZERO; points.len()];
            for f in &faces {
                let [a, b, c] = f.map(|i| points[i as usize]);
                let n = (b - a).cross(c - a);
                f.iter().for_each(|&i| normals[i as usize] += n);
            }
            let mut mesh = MeshData::default();
            for ((&p, &d), n) in points.iter().zip(&dirs).zip(normals) {
                let mottle = 0.5 + 0.5 * noise(p * Vec3::new(5.0, 14.0, 14.0), seed ^ 21);
                let meat = MUSCLE[0].lerp(MUSCLE[1], mottle);
                let look = match stuff {
                    Stuff::Skinned => {
                        // skin over a millimetre or two of white, then fat, then what was under that
                        let under = 0.09 * stretch.z + 0.05 * noise(d * 2.0, seed ^ 3) - p.z;
                        if under < 0.012 { flesh(skin, 0.1) } else if under < 0.06 { flesh(Vec3::new(0.76, 0.52, 0.46), 0.3) } else if under < 0.16 { flesh(FAT, 0.45) } else { flesh(meat, 0.7) }
                    }
                    Stuff::Fat => flesh(FAT * (0.85 + 0.3 * mottle), 0.45),
                    Stuff::Brain => flesh(Vec3::new(0.68, 0.46, 0.41).lerp(Vec3::new(0.84, 0.72, 0.64), mottle), 0.4),
                    Stuff::Liver => flesh(Vec3::new(0.21, 0.045, 0.032) * (0.75 + 0.5 * mottle), 0.6),
                    Stuff::Lung => flesh(Vec3::new(0.62, 0.34, 0.34) * (0.8 + 0.4 * mottle), 0.5),
                    Stuff::Bowel => flesh(Vec3::new(0.62, 0.31, 0.27) * (0.85 + 0.3 * mottle), 0.4),
                    // a streak of fat or sheath here and there
                    _ if noise(p * 6.0, seed ^ 33) > 0.45 => flesh(FAT.lerp(Vec3::new(0.76, 0.6, 0.54), mottle), 0.5),
                    _ => flesh(meat, 0.65),
                };
                mesh.add_vertex(p, n.normalize_or(d), look);
            }
            mesh.indices.extend(faces.iter().flatten());
            mesh
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glengine_physics::{Body, Shape};

    fn thrown(at: Vec3, velocity: Vec3, size: f32) -> Gobbets {
        let gobbet = Gobbet { at, was: at, velocity, turn: Quat::IDENTITY, spin: Vec3::X, size, look: 0, variant: 0, flown: 0.0, on: None, marks: None, wet: 1.0 };
        Gobbets { all: vec![gobbet], ..Default::default() }
    }

    #[test]
    fn a_bit_thrown_at_a_wall_sticks_slides_and_ends_on_the_floor() {
        let mut world = World::new();
        world.add_body(Body::new_static(Shape::Plane));
        world.add_body(Body::new_static(Shape::cuboid(Vec3::new(2.0, 2.0, 0.1))).with_position(Vec3::new(0.0, 2.0, -1.0)));
        let mut gore = Gore::default();
        let mut bits = thrown(Vec3::new(0.0, 1.5, 0.0), Vec3::new(0.0, 1.0, -8.0), 0.012);
        let (mut stuck, mut slid) = (0, 0.0f32);
        let mut last = f32::MAX;
        for _ in 0..900 {
            bits.step(&world, &mut gore, 1.0 / 60.0);
            if bits.all[0].on.as_ref().is_some_and(|on| on.grip < f32::MAX) {
                stuck += 1;
                slid += (last - bits.all[0].at.y).clamp(0.0, 0.1);
                last = bits.all[0].at.y;
            }
        }
        assert!(stuck > 10, "it was only on the wall for {stuck} steps");
        assert!(slid > 0.005, "it slid {slid} m down it");
        assert!(bits.all[0].on.as_ref().is_some_and(|on| on.grip == f32::MAX) && bits.all[0].at.y < 0.05, "it ended at {}", bits.all[0].at);
    }

    #[test]
    fn a_bit_lying_on_something_goes_with_it_and_falls_when_its_gone() {
        let mut world = World::new();
        world.add_body(Body::new_static(Shape::Plane));
        let shelf = world.add_body(Body::new_static(Shape::cuboid(Vec3::new(1.0, 0.05, 1.0))).with_position(Vec3::Y * 0.7));
        let mut gore = Gore::default();
        let mut bits = thrown(Vec3::Y, Vec3::X * 0.5, 0.02);
        for _ in 0..120 {
            bits.step(&world, &mut gore, 1.0 / 60.0);
        }
        assert!(bits.all[0].at.y > 0.7 && bits.all[0].on.is_some());
        world.remove_body(shelf);
        for _ in 0..180 {
            bits.step(&world, &mut gore, 1.0 / 60.0);
        }
        assert!(bits.all[0].at.y < 0.05, "left hanging at {}", bits.all[0].at);
    }

    #[test]
    fn every_kind_is_a_closed_lump_about_as_long_as_its_told() {
        for stuff in [Stuff::Meat, Stuff::Skinned, Stuff::Fat, Stuff::Bone, Stuff::Skull, Stuff::Brain, Stuff::Cord, Stuff::Liver, Stuff::Lung, Stuff::Bowel] {
            for variant in 0..VARIANTS {
                let mesh = mesh_of(stuff, Vec3::splat(0.5), variant);
                let far = mesh.vertices.iter().map(|v| Vec3::from(v.position).length()).fold(0.0, f32::max);
                assert!((0.3..0.95).contains(&far) && mesh.indices.len() >= 24, "{stuff:?} {variant}: {far} from its middle, {} indices", mesh.indices.len());
            }
        }
    }
}
