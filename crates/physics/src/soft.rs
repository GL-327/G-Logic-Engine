use crate::arena::Arena;
use crate::body::{Body, BodyHandle, Shape};
use crate::solver::skew;
use glam::{IVec3, Mat3, Quat, Vec3, Vec4};
use crate::{HashMap, HashSet};

pub type SoftBodyHandle = crate::Handle;

/// XPBD projects every constraint once per substep and gets its stiffness from the small step, not
/// from iterating, so it takes many cheap substeps rather than a few repeated solves.
const SUBSTEPS: usize = 10;
/// Flesh is close to incompressible: bulk modulus over Young's modulus, for a Poisson ratio near 0.48.
const BULK_RATIO: f32 = 10.0;
/// Constraint damping (s), so a struck body wobbles and settles like tissue instead of ringing.
const DAMPING: f32 = 3.0;
const SKIN_MODULUS: f32 = 2.0e5;
/// Young's modulus in Pa. Fat is the softest tissue here, and organs are nearly as limp.
const FAT_MODULUS: f32 = 2.0e3;
const MUSCLE_MODULUS: f32 = 3.0e4;
const ORGAN_MODULUS: f32 = 6.0e3;
/// Brain is the softest solid tissue in the body, and inflated lung barely holds its shape.
const BRAIN_MODULUS: f32 = 1.0e3;
const LUNG_MODULUS: f32 = 2.0e3;
/// Node spheres are this fraction of a typical edge, so flesh that isn't joined keeps about that far apart.
const NODE_RADIUS: f32 = 0.4;
/// Flesh sliding on flesh: the share of the push-out that is taken from sliding.
const CONTACT_FRICTION: f32 = 0.3;
/// m/s. Flesh never moves this fast on its own; a blade tip is about half that.
const FASTEST: f32 = 60.0;

/// What a tet is made of. Sets how stiff and how heavy it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Skin,
    Fat,
    Muscle,
    Organ,
    Brain,
    Lung,
}

impl Layer {
    /// XPBD compliance, m²/N: the inverse of Young's modulus.
    pub fn compliance(self) -> f32 {
        1.0 / match self {
            Layer::Skin => SKIN_MODULUS,
            Layer::Fat => FAT_MODULUS,
            Layer::Muscle => MUSCLE_MODULUS,
            Layer::Organ => ORGAN_MODULUS,
            Layer::Brain => BRAIN_MODULUS,
            Layer::Lung => LUNG_MODULUS,
        }
    }

    /// Rest length over built length. Living skin is stretched about 10% over what's under it and
    /// muscle keeps some tone, which is why a cut gapes open instead of staying a closed slit.
    pub fn rest_stretch(self) -> f32 {
        match self {
            Layer::Skin => 0.9,
            Layer::Muscle => 0.97,
            Layer::Fat | Layer::Organ | Layer::Brain | Layer::Lung => 1.0,
        }
    }

    /// kg/m³. Fat floats on water, lung is mostly air, everything else is a little denser.
    pub fn density(self) -> f32 {
        match self {
            Layer::Skin => 1100.0,
            Layer::Fat => 920.0,
            Layer::Muscle => 1060.0,
            Layer::Organ => 1050.0,
            Layer::Brain => 1040.0,
            // mostly air
            Layer::Lung => 300.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SoftNode {
    pub position: Vec3,
    pub previous: Vec3,
    pub velocity: Vec3,
    /// Zero pins the node in place.
    pub inv_mass: f32,
    /// Where the node was when the body was built. Both halves of a node split by a cut keep it.
    pub rest: Vec3,
}

#[derive(Clone, Copy, Debug)]
pub struct Tet {
    pub nodes: [u32; 4],
    pub rest_volume: f32,
    pub layer: Layer,
}

#[derive(Clone, Copy, Debug)]
pub struct SoftEdge {
    pub a: u32,
    pub b: u32,
    pub rest_length: f32,
    /// m/N, already divided by the rest length.
    pub compliance: f32,
}

/// A node held to a point on a rigid body. The flesh is driven to the point and the body feels the pull.
#[derive(Clone, Copy, Debug)]
pub struct Attachment {
    pub node: u32,
    pub body: BodyHandle,
    pub local: Vec3,
}

#[derive(Clone, Debug)]
pub struct SoftBody {
    pub nodes: Vec<SoftNode>,
    pub tets: Vec<Tet>,
    pub edges: Vec<SoftEdge>,
    pub attachments: Vec<Attachment>,
    /// Every node is a sphere of this radius that other flesh can't enter.
    radius: f32,
    /// Node pairs that share a tet. They are one piece of flesh, so they don't collide.
    joined: HashSet<(u32, u32)>,
}

/// What a soft body carries through a step besides its nodes.
struct Coupling {
    replays: Vec<(BodyHandle, Body)>,
    replay_of: Vec<usize>,
    touching: Vec<BodyHandle>,
}

fn tet_volume(p: [Vec3; 4]) -> f32 {
    (p[1] - p[0]).cross(p[2] - p[0]).dot(p[3] - p[0]) / 6.0
}

/// The four faces of a tet, each wound counter-clockwise seen from outside.
fn tet_faces(tet: &Tet) -> [[u32; 3]; 4] {
    [[1, 2, 3], [0, 3, 2], [0, 1, 3], [0, 2, 1]].map(|face| face.map(|k| tet.nodes[k]))
}

fn sorted(mut face: [u32; 3]) -> [u32; 3] {
    face.sort_unstable();
    face
}

/// One edge between every two nodes that share a tet. Where two layers meet, the stiffer one decides.
fn build_edges(tets: &[Tet], rest_length: impl Fn(u32, u32) -> f32) -> Vec<SoftEdge> {
    let mut edges: Vec<SoftEdge> = Vec::new();
    let mut found: HashMap<(u32, u32), usize> = HashMap::default();
    for tet in tets {
        for (k, &i) in tet.nodes.iter().enumerate() {
            for &j in &tet.nodes[k + 1..] {
                let (a, b) = (i.min(j), i.max(j));
                let rest_length = rest_length(a, b);
                let compliance = tet.layer.compliance() / rest_length;
                match found.get(&(a, b)) {
                    Some(&e) => edges[e].compliance = edges[e].compliance.min(compliance),
                    None => {
                        found.insert((a, b), edges.len());
                        edges.push(SoftEdge { a, b, rest_length, compliance });
                    }
                }
            }
        }
    }
    edges
}

/// Whether `point`, on the plane with `normal`, is inside the triangle or within `margin` of it.
fn near_triangle(point: Vec3, tri: [Vec3; 3], normal: Vec3, margin: f32) -> bool {
    let winding = (tri[1] - tri[0]).cross(tri[2] - tri[0]).dot(normal).signum();
    (0..3).all(|k| {
        let (from, to) = (tri[k], tri[(k + 1) % 3]);
        winding * (to - from).cross(point - from).dot(normal) >= -margin * from.distance(to)
    })
}

/// Outward normal and depth if `point` is inside `body`.
fn penetration(body: &Body, point: Vec3) -> Option<(Vec3, f32)> {
    match &body.shape {
        Shape::Plane => {
            let (normal, offset) = body.plane();
            let depth = offset - normal.dot(point);
            (depth > 0.0).then_some((normal, depth))
        }
        Shape::Sphere { radius } => {
            let delta = point - body.position;
            let depth = radius - delta.length();
            (depth > 0.0).then(|| (delta.normalize_or(Vec3::Y), depth))
        }
        Shape::Hull(hull) => {
            let local = body.to_local(point);
            let (face, outside) = hull.faces.iter().map(|f| (f, f.normal.dot(local) - f.offset)).max_by(|a, b| a.1.total_cmp(&b.1))?;
            (outside < 0.0).then(|| (body.rotation * face.normal, -outside))
        }
    }
}

impl SoftBody {
    /// A box of `size` around `center`, cut into `cells` cubes along each axis and each cube into six
    /// tets. `layer_at` gets a tet's center relative to `center`.
    pub fn from_box(center: Vec3, size: Vec3, cells: [usize; 3], layer_at: impl Fn(Vec3) -> Layer) -> SoftBody {
        let step = size / Vec3::new(cells[0] as f32, cells[1] as f32, cells[2] as f32);
        SoftBody::from_cells(center - size * 0.5, step, cells, |p| Some(layer_at(p - center)))
    }

    /// Any shape, from a grid of `cell`-sized cubes starting at `origin`: `layer_at` gets each tet's
    /// center and says what it's made of, or `None` where there's nothing.
    pub fn from_grid(origin: Vec3, cell: f32, cells: [usize; 3], layer_at: impl Fn(Vec3) -> Option<Layer>) -> SoftBody {
        SoftBody::from_cells(origin, Vec3::splat(cell), cells, layer_at)
    }

    fn from_cells(origin: Vec3, step: Vec3, cells: [usize; 3], layer_at: impl Fn(Vec3) -> Option<Layer>) -> SoftBody {
        let [nx, ny, nz] = cells;
        let index = |x: usize, y: usize, z: usize| ((z * (ny + 1) + y) * (nx + 1) + x) as u32;
        let corner = |i: u32| {
            let i = i as usize;
            let (x, y, z) = (i % (nx + 1), i / (nx + 1) % (ny + 1), i / ((nx + 1) * (ny + 1)));
            origin + step * Vec3::new(x as f32, y as f32, z as f32)
        };

        // Every cube is split along its main diagonal into the six tets that walk from one end to
        // the other one axis at a time. Neighbors then agree on how they cut their shared faces.
        const WALKS: [[usize; 3]; 6] = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
        let mut tets = Vec::new();
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    for walk in WALKS {
                        let mut at = [x, y, z];
                        let mut ids = [index(x, y, z); 4];
                        for (k, axis) in walk.into_iter().enumerate() {
                            at[axis] += 1;
                            ids[k + 1] = index(at[0], at[1], at[2]);
                        }
                        let mut points = ids.map(corner);
                        if tet_volume(points) < 0.0 {
                            ids.swap(2, 3);
                            points.swap(2, 3);
                        }
                        if let Some(layer) = layer_at(points.iter().sum::<Vec3>() / 4.0) {
                            tets.push(Tet { nodes: ids, rest_volume: tet_volume(points), layer });
                        }
                    }
                }
            }
        }

        // only the grid corners some tet uses become nodes
        let mut body = SoftBody { nodes: Vec::new(), tets, edges: Vec::new(), attachments: Vec::new(), radius: 0.0, joined: HashSet::default() };
        let mut node_of: HashMap<u32, u32> = HashMap::default();
        for tet in &mut body.tets {
            for id in &mut tet.nodes {
                *id = *node_of.entry(*id).or_insert_with(|| {
                    let position = corner(*id);
                    body.nodes.push(SoftNode { position, previous: position, velocity: Vec3::ZERO, inv_mass: 0.0, rest: position });
                    body.nodes.len() as u32 - 1
                });
            }
        }

        let mass = body.node_masses();
        for (node, m) in body.nodes.iter_mut().zip(mass) {
            node.inv_mass = 1.0 / m;
        }
        let mut stretch = vec![1.0f32; body.nodes.len()];
        for tet in &body.tets {
            for &i in &tet.nodes {
                stretch[i as usize] = stretch[i as usize].min(tet.layer.rest_stretch());
            }
        }
        body.edges = build_edges(&body.tets, |a, b| {
            let (a, b) = (a as usize, b as usize);
            body.nodes[a].position.distance(body.nodes[b].position) * stretch[a].max(stretch[b])
        });
        body.refresh_contacts();
        body
    }

    /// Holds `node` to the point `local` (body space) of a rigid body.
    pub fn attach(&mut self, node: usize, body: BodyHandle, local: Vec3) {
        self.attachments.push(Attachment { node: node as u32, body, local });
    }

    /// Where the point at barycentric `weights` in `tet` has moved to with the flesh, and how fast
    /// it's moving.
    pub fn embedded(&self, tet: u32, weights: Vec4) -> (Vec3, Vec3) {
        let corners = self.tets[tet as usize].nodes.map(|i| &self.nodes[i as usize]);
        corners.iter().zip(weights.to_array()).fold((Vec3::ZERO, Vec3::ZERO), |(p, v), (n, w)| (p + n.position * w, v + n.velocity * w))
    }

    /// Cuts the flesh with a blade whose cutting edge went from `edge` to `swept_to` this step.
    /// Nodes along the swept surface are split in two, so the tets on either side come apart where
    /// the blade went through and stay joined where it didn't. Returns the split positions, where
    /// the new cut faces are.
    pub fn cut(&mut self, edge: [Vec3; 2], swept_to: [Vec3; 2]) -> Vec<Vec3> {
        let quad = [edge[0], edge[1], swept_to[1], swept_to[0]];
        let normal = (quad[2] - quad[0]).cross(quad[3] - quad[1]).normalize_or_zero();
        if normal == Vec3::ZERO {
            return Vec::new();
        }
        let side = |p: Vec3| normal.dot(p - quad[0]);
        let centers: Vec<Vec3> = self.tets.iter().map(|t| t.nodes.iter().map(|&i| self.nodes[i as usize].position).sum::<Vec3>() / 4.0).collect();
        let below: Vec<bool> = centers.iter().map(|&c| side(c) < 0.0).collect();

        let cut_tets: Vec<bool> = self
            .tets
            .iter()
            .zip(&centers)
            .map(|(tet, &center)| {
                let points = tet.nodes.map(|i| self.nodes[i as usize].position);
                let (lowest, highest) = points.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &p| (lo.min(side(p)), hi.max(side(p))));
                // the margin keeps the cut from leaving holes between tets that the quad only grazes
                let margin = points.iter().map(|p| p.distance(center)).fold(0.0, f32::max);
                let on_plane = center - normal * side(center);
                lowest < 0.0 && highest > 0.0 && [[0, 1, 2], [0, 2, 3]].iter().any(|t| near_triangle(on_plane, t.map(|k| quad[k]), normal, margin))
            })
            .collect();

        let mut touched = vec![false; self.nodes.len()];
        for (tet, _) in self.tets.iter().zip(&cut_tets).filter(|(_, &cut)| cut) {
            for &i in &tet.nodes {
                touched[i as usize] = true;
            }
        }
        // which sides of the blade, above and below, the tets around the cut put each node on
        let mut sides = vec![[false; 2]; self.nodes.len()];
        for (tet, &is_below) in self.tets.iter().zip(&below) {
            if tet.nodes.iter().any(|&i| touched[i as usize]) {
                for &i in &tet.nodes {
                    sides[i as usize][is_below as usize] = true;
                }
            }
        }

        let old_count = self.nodes.len();
        let mut origin: Vec<u32> = (0..old_count as u32).collect();
        let mut copy_of: Vec<Option<u32>> = vec![None; old_count];
        for i in 0..old_count {
            if sides[i] == [true, true] {
                copy_of[i] = Some(self.nodes.len() as u32);
                origin.push(i as u32);
                self.nodes.push(self.nodes[i]);
            }
        }
        if self.nodes.len() == old_count {
            return Vec::new();
        }
        for (tet, _) in self.tets.iter_mut().zip(&below).filter(|(_, &is_below)| is_below) {
            for i in &mut tet.nodes {
                if let Some(copy) = copy_of[*i as usize] {
                    *i = copy;
                }
            }
        }

        let mass = self.node_masses();
        for (i, copy) in copy_of.iter().enumerate().filter_map(|(i, copy)| Some((i, (*copy)? as usize))) {
            if self.nodes[i].inv_mass > 0.0 {
                self.nodes[i].inv_mass = 1.0 / mass[i];
                self.nodes[copy].inv_mass = 1.0 / mass[copy];
            }
        }
        // a copy keeps the rest length of the edge it came from, so a body that is already bent doesn't reset
        let rest: HashMap<(u32, u32), f32> = self.edges.iter().map(|e| ((e.a, e.b), e.rest_length)).collect();
        self.edges = build_edges(&self.tets, |a, b| {
            let (a, b) = (origin[a as usize], origin[b as usize]);
            rest[&(a.min(b), a.max(b))]
        });
        self.refresh_contacts();
        self.nodes[old_count..].iter().map(|n| n.position).collect()
    }

    /// The outward triangles of the body, wound counter-clockwise seen from outside, each with the
    /// layer of the tet it belongs to. A cut exposes the layers it went through.
    pub fn surface(&self) -> Vec<([u32; 3], Layer)> {
        let mut uses: HashMap<[u32; 3], usize> = HashMap::default();
        for tet in &self.tets {
            for face in tet_faces(tet) {
                *uses.entry(sorted(face)).or_insert(0) += 1;
            }
        }
        let mut faces = Vec::new();
        for tet in &self.tets {
            for face in tet_faces(tet) {
                if uses[&sorted(face)] == 1 {
                    faces.push((face, tet.layer));
                }
            }
        }
        faces
    }

    /// Mass at each node, a quarter of every tet that uses it.
    fn node_masses(&self) -> Vec<f32> {
        let mut mass = vec![0.0; self.nodes.len()];
        for tet in &self.tets {
            for &i in &tet.nodes {
                mass[i as usize] += tet.layer.density() * tet.rest_volume / 4.0;
            }
        }
        mass
    }

    /// Sets the radius and the joined pairs from the current edges. Call whenever the topology changes.
    fn refresh_contacts(&mut self) {
        let total: f32 = self.edges.iter().map(|e| e.rest_length).sum();
        self.radius = NODE_RADIUS * total / self.edges.len().max(1) as f32;
        // an edge joins every pair of nodes that share a tet
        self.joined = self.edges.iter().map(|e| (e.a, e.b)).collect();
    }

    /// Prunes dead attachments and gathers what the step needs from the rigid bodies.
    /// `share` is, per body slot, how much of the pull on a body it takes itself: its share of the
    /// mass of everything jointed to it, or nothing if that is fixed to something static.
    fn couple(&mut self, dt: f32, bodies: &Arena<Body>, share: &[f32]) -> Coupling {
        self.attachments.retain(|a| bodies.contains(a.body));

        // The rigid solve has already moved the bodies, and a light body can't be pushed around by
        // flesh several times its weight one step late without blowing up. So each attached body is
        // replayed through this step beside the flesh, starting from where it was, and takes its share
        // of every correction. Only its final velocity goes back to the real body.
        let mut replays: Vec<(BodyHandle, Body)> = Vec::new();
        let replay_of: Vec<usize> = self
            .attachments
            .iter()
            .map(|a| {
                replays.iter().position(|(handle, _)| *handle == a.body).unwrap_or_else(|| {
                    let mut replay = bodies.get(a.body).expect("attachments were just pruned").clone();
                    replay.position -= replay.linear_velocity * dt;
                    replay.rotation = (Quat::from_scaled_axis(-replay.angular_velocity * dt) * replay.rotation).normalize();
                    // a bone welded to a post doesn't drop under the flesh it carries
                    replay.inv_mass *= share[a.body.index()];
                    replay.inv_inertia *= share[a.body.index()];
                    replays.push((a.body, replay));
                    replays.len() - 1
                })
            })
            .collect();
        let touching = self.touching_bodies(dt, bodies);
        Coupling { replays, replay_of, touching }
    }

    /// Moves the nodes and the replayed bodies on by one substep and solves the flesh and its attachments.
    fn solve_substep(&mut self, coupling: &mut Coupling, gravity: Vec3, h: f32) {
        for node in &mut self.nodes {
            node.previous = node.position;
            if node.inv_mass > 0.0 {
                node.velocity += gravity * h;
                node.position += node.velocity * h;
            }
        }
        let replays = &mut coupling.replays;
        let poses: Vec<(Vec3, Quat)> = replays.iter().map(|(_, r)| (r.position, r.rotation)).collect();
        for (_, replay) in replays.iter_mut() {
            replay.position += replay.linear_velocity * h;
            replay.rotation = (Quat::from_scaled_axis(replay.angular_velocity * h) * replay.rotation).normalize();
        }
        self.solve_edges(h);
        self.solve_volumes(h);

        for (a, &r) in self.attachments.iter().zip(&coupling.replay_of) {
            let replay = &mut replays[r].1;
            let node = &mut self.nodes[a.node as usize];
            if node.inv_mass + replay.inv_mass() == 0.0 {
                continue;
            }
            let offset = replay.rotation * a.local;
            let correction = replay.position + offset - node.position;
            // how far a unit force at the anchor moves the body there
            let body_give = Mat3::from_diagonal(Vec3::splat(replay.inv_mass())) - skew(offset) * replay.world_inv_inertia() * skew(offset);
            let pull = (body_give + Mat3::from_diagonal(Vec3::splat(node.inv_mass))).inverse() * correction;
            node.position += pull * node.inv_mass;
            replay.position -= pull * replay.inv_mass();
            let turn = replay.world_inv_inertia() * offset.cross(-pull);
            replay.rotation = (Quat::from_scaled_axis(turn) * replay.rotation).normalize();
        }
        for ((_, replay), (position, rotation)) in replays.iter_mut().zip(poses) {
            replay.linear_velocity = (replay.position - position) / h;
            replay.angular_velocity = (replay.rotation * rotation.inverse()).to_scaled_axis() / h;
        }
    }

    /// Pushes the nodes out of the rigid bodies they are inside, and the bodies back.
    fn contact_bodies(&mut self, coupling: &Coupling, bodies: &mut Arena<Body>, h: f32) {
        for &handle in &coupling.touching {
            let Some(body) = bodies.get_mut(handle) else { continue };
            for node in self.nodes.iter_mut().filter(|n| n.inv_mass > 0.0) {
                let Some((normal, depth)) = penetration(body, node.position) else { continue };
                let before = node.position;
                node.position += normal * depth;
                // Coulomb: motion across the surface is cancelled up to what friction can hold
                let slide = node.position - node.previous - body.velocity_at(before) * h;
                let slide = slide - normal * slide.dot(normal);
                let slide_length = slide.length();
                if slide_length > 0.0 {
                    node.position -= slide * (body.friction * depth / slide_length).min(1.0);
                }
                body.apply_impulse(-(node.position - before) / (node.inv_mass * h), before);
            }
        }
    }

    /// Bodies the flesh can reach this step, other than the ones it is attached to.
    fn touching_bodies(&self, dt: f32, bodies: &Arena<Body>) -> Vec<BodyHandle> {
        let (mut min, mut max, mut fastest) = (Vec3::MAX, Vec3::MIN, 0.0_f32);
        for node in &self.nodes {
            min = min.min(node.position);
            max = max.max(node.position);
            fastest = fastest.max(node.velocity.length());
        }
        // a node flung faster than any flesh moves would bring every body in the world into reach
        // and stall the step, so past that it may as well pass through things
        let reach = Vec3::splat(fastest.min(FASTEST) * dt + 0.05);
        let (min, max) = (min - reach, max + reach);
        bodies
            .iter()
            .filter(|(handle, body)| {
                let (lo, hi) = body.aabb();
                lo.cmple(max).all() && hi.cmpge(min).all() && !self.attachments.iter().any(|a| a.body == *handle)
            })
            .map(|(handle, _)| handle)
            .collect()
    }

    fn solve_edges(&mut self, h: f32) {
        for edge in &self.edges {
            let (a, b) = (edge.a as usize, edge.b as usize);
            let (wa, wb) = (self.nodes[a].inv_mass, self.nodes[b].inv_mass);
            let delta = self.nodes[a].position - self.nodes[b].position;
            let length = delta.length();
            if wa + wb == 0.0 || length < 1e-9 {
                continue;
            }
            let grad = delta / length;
            let moved = (self.nodes[a].position - self.nodes[a].previous) - (self.nodes[b].position - self.nodes[b].previous);
            let gamma = edge.compliance * DAMPING / h;
            let lambda = (edge.rest_length - length - gamma * grad.dot(moved)) / ((1.0 + gamma) * (wa + wb) + edge.compliance / (h * h));
            self.nodes[a].position += grad * (wa * lambda);
            self.nodes[b].position -= grad * (wb * lambda);
        }
    }

    fn solve_volumes(&mut self, h: f32) {
        for tet in &self.tets {
            let ids = tet.nodes.map(|i| i as usize);
            let p = ids.map(|i| self.nodes[i].position);
            let w = ids.map(|i| self.nodes[i].inv_mass);
            let mut grad = [
                Vec3::ZERO,
                (p[2] - p[0]).cross(p[3] - p[0]) / 6.0,
                (p[3] - p[0]).cross(p[1] - p[0]) / 6.0,
                (p[1] - p[0]).cross(p[2] - p[0]) / 6.0,
            ];
            grad[0] = -(grad[1] + grad[2] + grad[3]);
            let weight: f32 = (0..4).map(|k| w[k] * grad[k].length_squared()).sum();
            if weight == 0.0 {
                continue;
            }
            let compliance = tet.layer.compliance() * tet.rest_volume / BULK_RATIO;
            let moved: f32 = (0..4).map(|k| grad[k].dot(p[k] - self.nodes[ids[k]].previous)).sum();
            let gamma = compliance * DAMPING / h;
            let lambda = (tet.rest_volume - tet_volume(p) - gamma * moved) / ((1.0 + gamma) * weight + compliance / (h * h));
            for k in 0..4 {
                self.nodes[ids[k]].position += grad[k] * (w[k] * lambda);
            }
        }
    }
}

/// Steps every soft body together, so flesh can meet flesh, its own or another body's, partway through a step.
pub(crate) fn step(softs: &mut [&mut SoftBody], dt: f32, gravity: Vec3, bodies: &mut Arena<Body>, share: &[f32]) {
    let h = dt / SUBSTEPS as f32;
    let mut couplings: Vec<Coupling> = softs.iter_mut().map(|soft| soft.couple(dt, bodies, share)).collect();
    let pairs = contact_pairs(softs, dt, gravity);

    for _ in 0..SUBSTEPS {
        for (soft, coupling) in softs.iter_mut().zip(&mut couplings) {
            soft.solve_substep(coupling, gravity, h);
        }
        push_apart(softs, &pairs);
        for (soft, coupling) in softs.iter_mut().zip(&couplings) {
            soft.contact_bodies(coupling, bodies, h);
            for node in soft.nodes.iter_mut().filter(|n| n.inv_mass > 0.0) {
                node.velocity = (node.position - node.previous) / h;
            }
        }
    }

    // The replay ended where the flesh let the body get to, so it goes back as well as the velocity.
    // A heavy body or one held by a post barely differs from the rigid step, but a light one left to
    // the rigid step's pose would be pulled further from its flesh every step until it flew apart.
    for coupling in couplings {
        for (handle, replay) in coupling.replays {
            if let Some(body) = bodies.get_mut(handle).filter(|b| b.is_dynamic()) {
                body.position = replay.position;
                body.rotation = replay.rotation;
                body.linear_velocity = replay.linear_velocity;
                body.angular_velocity = replay.angular_velocity;
                body.wake();
            }
        }
    }
}

/// Every pair of nodes, as (soft body, node), that can touch this step and aren't part of the same
/// piece of flesh. Nodes are hashed where they start, and a pair is kept if the nodes can close the
/// distance between them given how far anything can move.
fn contact_pairs(softs: &[&mut SoftBody], dt: f32, gravity: Vec3) -> Vec<[(usize, usize); 2]> {
    let widest = softs.iter().map(|s| s.radius).fold(0.0, f32::max);
    if widest == 0.0 {
        return Vec::new();
    }
    let fastest = softs.iter().flat_map(|s| &s.nodes).map(|n| n.velocity.length()).fold(0.0, f32::max);
    // the margin is for what the constraints add on top of the node's own motion
    let moved = (fastest + gravity.length() * dt) * dt + widest * 0.2;
    let cell = 2.0 * widest;
    let cell_of = |p: Vec3| (p / cell).floor().as_ivec3();

    let mut grid: HashMap<IVec3, Vec<(usize, usize)>> = HashMap::default();
    for (b, soft) in softs.iter().enumerate() {
        for (i, node) in soft.nodes.iter().enumerate() {
            grid.entry(cell_of(node.position)).or_default().push((b, i));
        }
    }

    let reach = Vec3::splat(cell + 2.0 * moved);
    let mut pairs = Vec::new();
    for (b, soft) in softs.iter().enumerate() {
        for (i, node) in soft.nodes.iter().enumerate() {
            let home = cell_of(node.position);
            let (low, high) = (cell_of(node.position - reach), cell_of(node.position + reach));
            for x in low.x..=high.x {
                for y in low.y..=high.y {
                    for z in low.z..=high.z {
                        // each pair once, from the node in the lower cell
                        let at = IVec3::new(x, y, z);
                        if at.to_array() < home.to_array() {
                            continue;
                        }
                        let Some(found) = grid.get(&at) else { continue };
                        for &(other_b, other_i) in found.iter().filter(|&&id| at != home || id > (b, i)) {
                            let other = &softs[other_b];
                            let near = soft.radius + other.radius + 2.0 * moved;
                            let pair = (i.min(other_i) as u32, i.max(other_i) as u32);
                            if node.position.distance_squared(other.nodes[other_i].position) < near * near && !(other_b == b && soft.joined.contains(&pair)) {
                                pairs.push([(b, i), (other_b, other_i)]);
                            }
                        }
                    }
                }
            }
        }
    }
    pairs
}

/// Pushes pairs of nodes that are closer than their radii apart, and slows them sliding past each other.
fn push_apart(softs: &mut [&mut SoftBody], pairs: &[[(usize, usize); 2]]) {
    for &[(ba, na), (bb, nb)] in pairs {
        let (a, b) = (softs[ba].nodes[na], softs[bb].nodes[nb]);
        let (wa, wb) = (a.inv_mass, b.inv_mass);
        let delta = a.position - b.position;
        let length = delta.length();
        let depth = softs[ba].radius + softs[bb].radius - length;
        // nodes right on top of each other have no direction to part along
        if wa + wb == 0.0 || depth <= 0.0 || length < 1e-9 {
            continue;
        }
        let normal = delta / length;
        let (share_a, share_b) = (wa / (wa + wb), wb / (wa + wb));
        let mut pa = a.position + normal * (depth * share_a);
        let mut pb = b.position - normal * (depth * share_b);
        let slide = (pa - a.previous) - (pb - b.previous);
        let slide = slide - normal * slide.dot(normal);
        let slide_length = slide.length();
        if slide_length > 0.0 {
            let cancel = slide * (CONTACT_FRICTION * depth / slide_length).min(1.0);
            pa -= cancel * share_a;
            pb += cancel * share_b;
        }
        softs[ba].nodes[na].position = pa;
        softs[bb].nodes[nb].position = pb;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::World;

    const DT: f32 = 1.0 / 60.0;

    fn volume(soft: &SoftBody) -> f32 {
        soft.tets.iter().map(|t| tet_volume(t.nodes.map(|i| soft.nodes[i as usize].position))).sum()
    }

    fn muscle_block(center: Vec3, size: Vec3) -> SoftBody {
        SoftBody::from_box(center, size, [4, 4, 4], |_| Layer::Muscle)
    }

    #[test]
    fn soft_cube_rests_on_plane() {
        let mut world = World::new();
        world.add_body(Body::new_static(Shape::Plane));
        let soft = world.add_soft_body(muscle_block(Vec3::Y * 0.6, Vec3::splat(0.3)));
        let rest = volume(world.soft_body(soft).unwrap());
        for _ in 0..300 {
            world.step(DT);
        }
        let soft = world.soft_body(soft).unwrap();
        let lowest = soft.nodes.iter().map(|n| n.position.y).fold(f32::MAX, f32::min);
        let fastest = soft.nodes.iter().map(|n| n.velocity.length()).fold(0.0, f32::max);
        let squash = volume(soft) / rest;
        assert!(lowest > -0.01 && lowest < 0.01, "lowest node y = {lowest}");
        assert!(fastest < 0.1, "fastest node {fastest} m/s");
        assert!((squash - 1.0).abs() < 0.03, "volume ratio {squash}");
    }

    #[test]
    fn soft_block_hangs_from_static_body() {
        let mut world = World::new();
        let ceiling = world.add_body(Body::new_static(Shape::cuboid(Vec3::new(1.0, 0.1, 1.0))).with_position(Vec3::Y * 2.1));
        let mut block = SoftBody::from_box(Vec3::Y * 1.8, Vec3::new(0.3, 0.4, 0.3), [3, 4, 3], |_| Layer::Muscle);
        let top = block.nodes.iter().map(|n| n.position.y).fold(f32::MIN, f32::max);
        let bottom = block.nodes.iter().map(|n| n.position.y).fold(f32::MAX, f32::min);
        for i in 0..block.nodes.len() {
            if block.nodes[i].position.y > top - 1e-4 {
                let local = world.body(ceiling).unwrap().to_local(block.nodes[i].position);
                block.attach(i, ceiling, local);
            }
        }
        let block = world.add_soft_body(block);
        for _ in 0..300 {
            world.step(DT);
        }
        let lowest = world.soft_body(block).unwrap().nodes.iter().map(|n| n.position.y).fold(f32::MAX, f32::min);
        let sag = bottom - lowest;
        assert!(sag > 0.002 && sag < 0.08, "sag = {sag}");
    }

    #[test]
    fn soft_block_drags_its_body_down() {
        let mut world = World::new();
        let mut weightless = Body::new_dynamic(Shape::cuboid(Vec3::new(0.2, 0.05, 0.2)), 500.0).with_position(Vec3::Y * 3.0);
        weightless.gravity_scale = 0.0;
        let plate = world.add_body(weightless);
        let mut block = SoftBody::from_box(Vec3::Y * 2.75, Vec3::new(0.3, 0.4, 0.3), [3, 4, 3], |_| Layer::Muscle);
        for i in 0..block.nodes.len() {
            if block.nodes[i].position.y > 2.94 {
                let local = world.body(plate).unwrap().to_local(block.nodes[i].position);
                block.attach(i, plate, local);
            }
        }
        world.add_soft_body(block);
        for _ in 0..60 {
            world.step(DT);
        }
        let plate = world.body(plate).unwrap();
        // flesh and plate fall together at m_flesh / (m_flesh + m_plate) of gravity, about 7.6 m/s²
        assert!(plate.linear_velocity.y < -5.0, "plate velocity y = {}", plate.linear_velocity.y);
    }

    /// Sweeps a blade along z at height `y`, from `from_z` to `to_z`, wider than any block here.
    fn slice(soft: &mut SoftBody, y: f32, from_z: f32, to_z: f32) -> Vec<Vec3> {
        soft.cut([Vec3::new(-1.0, y, from_z), Vec3::new(1.0, y, from_z)], [Vec3::new(-1.0, y, to_z), Vec3::new(1.0, y, to_z)])
    }

    /// The piece every tet belongs to, where tets that share a node are one piece.
    fn pieces(soft: &SoftBody) -> Vec<usize> {
        let mut label: Vec<usize> = (0..soft.nodes.len()).collect();
        loop {
            let mut changed = false;
            for tet in &soft.tets {
                let lowest = tet.nodes.iter().map(|&i| label[i as usize]).min().unwrap();
                for &i in &tet.nodes {
                    changed |= label[i as usize] != lowest;
                    label[i as usize] = lowest;
                }
            }
            if !changed {
                break;
            }
        }
        soft.tets.iter().map(|t| label[t.nodes[0] as usize]).collect()
    }

    fn hung_block(world: &mut World, cells: [usize; 3], size: Vec3) -> SoftBody {
        let ceiling = world.add_body(Body::new_static(Shape::cuboid(Vec3::new(1.0, 0.1, 1.0))).with_position(Vec3::Y * 2.1));
        let mut block = SoftBody::from_box(Vec3::Y * 1.8, size, cells, |_| Layer::Muscle);
        for i in 0..block.nodes.len() {
            if block.nodes[i].position.y > 1.99 {
                let local = world.body(ceiling).unwrap().to_local(block.nodes[i].position);
                block.attach(i, ceiling, local);
            }
        }
        block
    }

    #[test]
    fn cut_through_drops_a_piece() {
        let mut world = World::new();
        world.add_body(Body::new_static(Shape::Plane));
        let mut block = hung_block(&mut world, [3, 4, 3], Vec3::new(0.3, 0.4, 0.3));
        let whole = block.tets.iter().map(|t| t.rest_volume).sum::<f32>();
        let exposed = slice(&mut block, 1.81, -0.6, 0.6);
        assert!(!exposed.is_empty());

        let block = world.add_soft_body(block);
        for _ in 0..300 {
            world.step(DT);
        }
        let soft = world.soft_body(block).unwrap();
        let piece = pieces(soft);
        let mut labels = piece.clone();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), 2, "pieces: {labels:?}");

        let height = |label: usize, pick: fn(f32, f32) -> f32, start: f32| {
            let tets = soft.tets.iter().zip(&piece).filter(|(_, &p)| p == label);
            tets.flat_map(|(t, _)| t.nodes).map(|i| soft.nodes[i as usize].position.y).fold(start, pick)
        };
        let (held, fallen) = if height(labels[0], f32::min, f32::MAX) > height(labels[1], f32::min, f32::MAX) { (labels[0], labels[1]) } else { (labels[1], labels[0]) };
        let gap = height(held, f32::min, f32::MAX) - height(fallen, f32::max, f32::MIN);
        assert!(gap > 0.5, "gap = {gap}");

        for label in [held, fallen] {
            let pieces = soft.tets.iter().zip(&piece).filter(|(_, &p)| p == label);
            let (now, rest) = pieces.fold((0.0, 0.0), |(now, rest), (t, _)| (now + tet_volume(t.nodes.map(|i| soft.nodes[i as usize].position)), rest + t.rest_volume));
            assert!((now / rest - 1.0).abs() < 0.05, "volume ratio {}", now / rest);
            assert!(rest > whole * 0.3, "piece holds {} of the block", rest / whole);
        }
    }

    #[test]
    fn partial_cut_stays_one_piece() {
        let mut block = SoftBody::from_box(Vec3::Y * 1.8, Vec3::new(0.3, 0.4, 0.6), [3, 4, 6], |_| Layer::Muscle);
        let before = block.surface().len();
        assert!(!slice(&mut block, 1.81, -0.6, -0.05).is_empty());

        let piece = pieces(&block);
        assert!(piece.iter().all(|&p| p == piece[0]), "block fell apart");
        assert!(block.surface().len() > before, "{} triangles, was {before}", block.surface().len());
    }

    #[test]
    fn surface_of_a_box_faces_outward() {
        let center = Vec3::new(1.0, 2.0, 3.0);
        let block = SoftBody::from_box(center, Vec3::new(0.3, 0.4, 0.5), [3, 3, 3], |_| Layer::Fat);
        let surface = block.surface();
        assert_eq!(surface.len(), 6 * 9 * 2);
        for ([a, b, c], layer) in surface {
            let [a, b, c] = [a, b, c].map(|i| block.nodes[i as usize].position);
            assert_eq!(layer, Layer::Fat);
            assert!((b - a).cross(c - a).dot((a + b + c) / 3.0 - center) > 0.0);
        }
    }

    #[test]
    fn flesh_stays_on_a_bone_welded_to_a_post() {
        // 40 kg of torso round a 1.7 kg spine welded to a fixed post: the weld holds the spine, so
        // the flesh mustn't drag it, or itself, down
        let mut world = World::new();
        let post = world.add_body(Body::new_static(Shape::cuboid(Vec3::new(0.03, 0.45, 0.03))).with_position(Vec3::Y * 0.45));
        let spine_half = Vec3::new(0.02, 0.26, 0.02);
        let spine = world.add_body(Body::new_dynamic(Shape::cuboid(spine_half), 1900.0).with_position(Vec3::Y * 1.18));
        world.add_joint(post, spine, crate::JointDesc::weld(Vec3::Y * 0.9));
        let mut flesh = SoftBody::from_box(Vec3::Y * 1.18, Vec3::new(0.34, 0.56, 0.22), [8, 13, 5], |_| Layer::Muscle);
        for i in 0..flesh.nodes.len() {
            let local = flesh.nodes[i].position - Vec3::Y * 1.18;
            if local.abs().cmple(spine_half + 0.03).all() {
                flesh.attach(i, spine, local);
            }
        }
        let flesh = world.add_soft_body(flesh);
        for _ in 0..120 {
            world.step(1.0 / 60.0);
        }
        let (soft, bone) = (world.soft_body(flesh).unwrap(), world.body(spine).unwrap());
        let gap = soft.attachments.iter().map(|a| soft.nodes[a.node as usize].position.distance(bone.to_world(a.local))).fold(0.0f32, f32::max);
        assert!(gap < 0.01, "flesh pulled {gap} m off the spine");
    }

    #[test]
    fn cut_halves_do_not_pass_through_each_other() {
        let mut world = World::new();
        world.add_body(Body::new_static(Shape::Plane));
        let mut block = SoftBody::from_box(Vec3::Y * 0.2, Vec3::new(0.3, 0.4, 0.3), [4, 4, 4], |_| Layer::Muscle);
        assert!(!block.cut([Vec3::new(0.01, -1.0, -0.6), Vec3::new(0.01, 1.0, -0.6)], [Vec3::new(0.01, -1.0, 0.6), Vec3::new(0.01, 1.0, 0.6)]).is_empty());
        let piece = pieces(&block);
        let mut half = vec![0; block.nodes.len()];
        for (tet, &p) in block.tets.iter().zip(&piece) {
            for &i in &tet.nodes {
                half[i as usize] = p;
            }
        }
        let rightmost = (0..half.len()).max_by(|&a, &b| block.nodes[a].position.x.total_cmp(&block.nodes[b].position.x)).unwrap();
        let right = half[rightmost];
        assert!(half.iter().any(|&p| p != right), "block is still one piece");
        let block = world.add_soft_body(block);

        let closest = |world: &World| {
            let soft = world.soft_body(block).unwrap();
            let mut closest = f32::MAX;
            for (i, a) in soft.nodes.iter().enumerate() {
                for (j, b) in soft.nodes.iter().enumerate().skip(i + 1) {
                    if half[i] != half[j] {
                        closest = closest.min(a.position.distance(b.position));
                    }
                }
            }
            closest
        };
        for _ in 0..60 {
            world.step(DT);
        }
        for (i, node) in world.soft_body_mut(block).unwrap().nodes.iter_mut().enumerate() {
            if half[i] == right {
                node.velocity += Vec3::new(-0.3, 0.0, 0.5);
            }
        }
        let radius = world.soft_body(block).unwrap().radius;
        let mut tightest = f32::MAX;
        for _ in 0..120 {
            world.step(DT);
            tightest = tightest.min(closest(&world));
        }
        assert!(tightest > radius, "halves came within {tightest} of each other, radius {radius}");
    }

    #[test]
    fn soft_cube_rests_on_soft_cube() {
        let mut world = World::new();
        world.add_body(Body::new_static(Shape::Plane));
        let lower = world.add_soft_body(SoftBody::from_box(Vec3::Y * 0.15, Vec3::splat(0.3), [4, 4, 4], |_| Layer::Muscle));
        // off to one side, so its nodes can't line up with the ones below
        let upper = world.add_soft_body(SoftBody::from_box(Vec3::new(0.013, 0.6, 0.009), Vec3::splat(0.2), [3, 3, 3], |_| Layer::Muscle));
        for _ in 0..300 {
            world.step(DT);
        }
        let top = world.soft_body(lower).unwrap().nodes.iter().map(|n| n.position.y).fold(f32::MIN, f32::max);
        let (upper, radius) = (world.soft_body(upper).unwrap(), world.soft_body(lower).unwrap().radius);
        let lowest = upper.nodes.iter().map(|n| n.position.y).fold(f32::MAX, f32::min);
        assert!(lowest > top + radius, "upper cube's lowest node {} above the lower cube's top, radius {radius}", lowest - top);
    }
}
