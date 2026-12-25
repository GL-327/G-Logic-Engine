use crate::arena::{Arena, Handle};
use crate::body::{Body, BodyHandle, BodyKind, Shape};
use crate::collide::{collide, collide_cut, Collision};
use crate::bvh::{Bvh, Tree};
use crate::group::{self, Group, GroupHandle, Seat, Substep};
use crate::joint::{BrokenJoint, Joint, JointDesc, JointHandle, JointKind};
use crate::soft::{self, SoftBody, SoftBodyHandle};
use rayon::prelude::*;
use crate::solver::{self, Bodies, Manifold, ManifoldPoint, Parted, Share, Softness, SolverBody, SUBSTEPS};
use glam::{Quat, Vec3};
use crate::{HashMap, HashSet};
use std::sync::Arc;

const MARGIN: f32 = 0.04;
/// A body rests once nothing on it moves faster than this, m/s, counting the spin at its
/// farthest point. Judging spin by itself would keep small things like bricks awake over
/// jitter nobody could see.
const SLEEP_SPEED: f32 = 0.05;
const TIME_TO_SLEEP: f32 = 0.6;
/// Slower than this, m/s, something only creeps.
const CREEPS: f32 = 0.15;
/// How long all of somebody has to have gone nowhere to be lying still, s. Anyone holding themselves up is kept awake.
const FLESH_LIES: f32 = 1.0;
/// What somebody's joint can be asked for beyond what it was without that keeping them awake: that much more of a bend, rad, and that
/// share of its muscle more or less.
const SLEPT_THROUGH: (f32, f32) = (0.06, 0.25);
/// Loose bodies lighter than this (kg) settle sooner (see `write_back`).
const LOOSE_MASS: f32 = 3.0;
/// Debris lighter than this (kg) still hits everything else, but not other debris this small.
const GRIT_MASS: f32 = 0.05;
/// Litter lying on what's still rests once it's slower than this, m/s: it isn't watched one bit at a time.
const LITTER_SPEED: f32 = 0.15;
const WAKE_SPEED: f32 = 0.5;
/// How many bodies the resting tree is left to have beside it or passed over in it before it's rebuilt.
const OUTSIDE_BVH: usize = 2048;
/// Fewer than so many are gone through by one thread: bodies whose neighbours are looked for, pairs looked at for touching, and
/// contacts made or made ready. Sharing them out saves a fraction of a millisecond, and has the step wait for the last of the threads,
/// which on a busy PC can have lost its core for twenty.
const FEW_BODIES: usize = 256;
const FEW_PAIRS: usize = 96;
const FEW_CONTACTS: usize = 512;
/// How far one thing's top can be from the next one's bottom for it to be standing on it: more than a mortar bed.
const BEDDED: f32 = 0.03;
/// Flexural bond of sound lime mortar, Pa. The impact bond is tuned separately.
const MORTAR_BENDING: f32 = 0.2e6;
/// Joules a part of bonded masonry can be moving against the rest with before it's counted as knocked loose.
/// A guess: a brick knocked at a metre a second.
const KNOCKED_LOOSE: f32 = 2.0;
/// The same for a timber nailed into a frame: two nails drawn 30 mm at 400 N apiece. An estimate.
const NAILED: f32 = 25.0;
/// How far a body can be inside another when they first meet and still be taken for resting on it, m.
/// Anything deeper was built that way, like a sign bolted through a wall or a hedge planted against
/// one, and the two are let be rather than thrown apart. Resting contacts sink well under a millimetre.
const BUILT_INTO: f32 = 0.003;
/// How fast something has to be closing on bonded masonry to count as a blow, m/s, whatever the energy: a
/// heavy wall settling on its footing has a lot of energy at a tenth of a metre a second.
const BLOW_SPEED: f32 = 1.0;
/// How far from a blow bonds are looked for, m.
const BLAST_REACH: f32 = 4.0;
/// What share of a blow's energy goes into breaking bonds, the rest being thrown rubble, noise and heat. A guess.
const BOND_SHARE: f32 = 0.15;
/// How much smaller each face of a part cut loose by a blow sits in its place, m: the mortar round it has
/// gone to dust. Half of a 10 mm joint.
const MORTAR_LOST: f32 = 0.005;
/// New joints can't break for this long. A structure that appears all at once takes the solver a
/// few steps to find how its weight shares out, and until then the forces it reports are spikes
/// that would tear the mortar on frame one. Real buildings are already carrying their weight.
pub(crate) const SETTLE_TIME: f32 = 0.25;

/// A contact pair that pushed hard enough this step to matter (impacts, crushing).
#[derive(Clone, Copy, Debug)]
pub struct ContactEvent {
    pub a: BodyHandle,
    pub b: BodyHandle,
    pub point: Vec3,
    /// From `a` towards `b`.
    pub normal: Vec3,
    /// Total normal impulse over the step, N·s. Includes resting load.
    pub impulse: f32,
    /// Impulse needed to stop the bodies closing in, N·s. Near zero for things just sitting there,
    /// which makes it the right number for "did this hit hard enough to break".
    pub impact: f32,
    /// Fastest closing speed along the normal when the bodies met, m/s.
    pub speed: f32,
    /// How many points they touch at: 1 or 2 is a corner or an edge, which concentrates the blow.
    pub points: usize,
    /// Tangential relative speed at the contact, m/s.
    pub sliding_speed: f32,
    /// Tangential contact force, N.
    pub force: f32,
}

/// Where the steps taken so far spent their time, in seconds: finding what's awake, finding what touches, getting
/// the solver ready, solving, and tidying up after. With how many bodies, contacts and joints were worked on.
#[derive(Clone, Copy, Debug, Default)]
pub struct StepTimes {
    pub steps: u32,
    pub waking: f32,
    pub contacts: f32,
    pub setup: f32,
    pub solve: f32,
    pub after: f32,
    pub awake: u64,
    pub manifolds: u64,
    pub joints: u64,
}

pub struct World {
    pub gravity: Vec3,
    pub times: StepTimes,
    /// kg/m³. Sea-level air by default; zero turns drag off.
    pub air_density: f32,
    /// Contact pairs below this impulse aren't reported.
    pub event_threshold: f32,
    pub(crate) bodies: Arena<Body>,
    joints: Arena<Joint>,
    groups: Arena<Group>,
    /// Which group each body slot is in, for those that are in one.
    group_of: HashMap<u32, GroupHandle>,
    /// Groups that have come apart since they were last asked for.
    let_go: Vec<GroupHandle>,
    released_contacts: bool,
    /// Parts of bonded groups that have lost a bond to each other since the last step (see `rebond`).
    unbonded: Vec<BodyHandle>,
    soft_bodies: Arena<SoftBody>,
    manifolds: Vec<Manifold>,
    /// Last step's, kept for the room they take.
    spare: Vec<Manifold>,
    /// Every pair near enough to touch, as of the last step (see `Met`).
    met: HashMap<(Handle, Handle), Met>,
    /// The step before's, kept for the room it takes.
    met_before: HashMap<(Handle, Handle), Met>,
    no_collide: HashMap<(Handle, Handle), u32>,
    /// Bodies each was built inside of (see `BUILT_INTO`), whose pairs are in `no_collide`.
    built_into: HashMap<Handle, Vec<Handle>>,
    /// By body slot, whether its contacts have ever been looked for while it was awake. One whose
    /// haven't is as it was built.
    looked_at: Vec<bool>,
    events: Vec<ContactEvent>,
    broken: Vec<BrokenJoint>,
    /// Bodies that have lost a joint since the last step (see `drop_cut_loose`).
    loosened: Vec<BodyHandle>,
    /// Removed body AABBs whose columns above should wake on the next step.
    undermined: Vec<Undermined>,
    /// How many bodies have ever been added, and which of them each one was.
    born: u64,
    born_at: Vec<u64>,
    adj: Vec<Vec<JointHandle>>,
    settling_joints: Vec<JointHandle>,
    solver_buf: Vec<SolverBody>,
    in_resting_bvh: Vec<bool>,
    /// By body slot, whether it's in the resting tree as part of a piece that was laid (see `lay`).
    laid: Vec<bool>,
    /// Per body slot, the mass it was last solved as: its own, or its whole group's.
    solved_mass: Vec<f32>,
    /// Bodies still in the resting tree that have woken since it was built.
    woken_in_bvh: usize,
    resting_dirty: bool,
    /// Bodies at rest or fixed that `body_mut` has handed out since the resting tree was last brought up to date, with
    /// where they were and their boxes then (see `sync_resting`).
    handed_out: Vec<(BodyHandle, Vec3, Quat, (Vec3, Vec3))>,
    /// Bodies whose bounds may have changed outside the solver since the last BVH update.
    moved_bodies: HashSet<BodyHandle>,
    /// Whatever's been put there, handed out or pushed since the last step: with what was awake after that, all that can be going
    /// anywhere (see `moving`).
    stirred: Vec<BodyHandle>,
    cut_faces: HashMap<BodyHandle, (usize, Vec3)>,
    next_cut: usize,
    awake: Vec<BodyHandle>,
    /// Where everything that moved in the last step was before it (see `show_part_way`).
    came_from: Vec<Place>,
    /// What's being shown part way there: where it's shown and where it is.
    shown: Vec<(Place, Vec3, Quat)>,
    pub(crate) bvh: Bvh,
    pub(crate) active_bvh: Bvh,
    /// Solves everything in batches, as one heap is.
    #[cfg(test)]
    in_batches: bool,
}

/// Fixed things that stand together, which any thread can put together for `World::lay`.
pub struct Laid {
    bodies: Vec<Body>,
    tree: Tree,
}

impl Laid {
    pub fn new(bodies: Vec<Body>) -> Laid {
        debug_assert!(bodies.iter().all(|body| body.kind == BodyKind::Static && !matches!(body.shape, Shape::Plane)));
        let tree = Tree::new(bodies.iter().map(Body::aabb));
        Laid { bodies, tree }
    }

    pub fn bodies(&self) -> &[Body] {
        &self.bodies
    }

    /// Calls `visit` with where in `bodies` everything is whose box overlaps the one from `min` to `max`.
    pub fn query(&self, min: Vec3, max: Vec3, visit: impl FnMut(usize)) {
        self.tree.query_box(min, max, visit);
    }
}

/// A body, and where it is and how it's turned.
type Place = (BodyHandle, Vec3, Quat);

struct Undermined {
    bounds: (Vec3, Vec3),
    bed: Option<LostBed>,
    /// How many bodies had ever been added when it went.
    at: u64,
}

struct LostBed {
    turn: Quat,
    bounds: (Vec3, Vec3),
    neighbors: Vec<BodyHandle>,
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

/// Area and centroid of a flat convex polygon.
pub(crate) fn polygon_area(mut points: impl Iterator<Item = Vec3>) -> (f32, Vec3) {
    let (mut area, mut center) = (0.0, Vec3::ZERO);
    if let (Some(first), Some(mut last)) = (points.next(), points.next()) {
        for point in points {
            let triangle = (last - first).cross(point - first).length() * 0.5;
            area += triangle;
            center += (first + last + point) * (triangle / 3.0);
            last = point;
        }
    }
    (area, if area > 0.0 { center / area } else { Vec3::ZERO })
}

/// Which group slot `i` belongs to, following `group` links until one points at itself and
/// shortening the path on the way.
pub(crate) fn root(group: &mut [usize], mut i: usize) -> usize {
    while group[i] != i {
        group[i] = group[group[i]];
        i = group[i];
    }
    i
}

/// The torque the air puts on a hull turning in it, taken as the box round it. The faces either side of an axis sweep
/// through the air faster the further out they are, and about an axis a box of half sizes `e` turning at w meets
/// ½ρ·Cd·eᵢ·(eⱼ⁴ + eₖ⁴)·w² from them, with the 1.1 of blunt flat faces: a 2.4 m stud flung end over end at 120 rad/s
/// loses most of that in a second, and a brick hardly anything. Never more than stops it within `dt`, which the
/// smallest splinters would otherwise overshoot.
fn spin_drag(body: &Body, air_density: f32, dt: f32) -> Vec3 {
    let Shape::Hull(hull) = &body.shape else { return Vec3::ZERO };
    let e = (hull.max - hull.min) * 0.5;
    let fourth = e * e * e * e;
    let resists = Vec3::new(e.x * (fourth.y + fourth.z), e.y * (fourth.x + fourth.z), e.z * (fourth.x + fourth.y)) * (0.5 * air_density * 1.1);
    let turning = body.rotation.inverse() * body.angular_velocity;
    let torque = body.rotation * -(resists * turning.abs() * turning);
    let slowed = (body.world_inv_inertia() * torque * dt).length();
    torque * (body.angular_velocity.length() / slowed.max(1e-9)).min(1.0)
}

fn resting(v: Vec3, w: Vec3, reach: f32, slow: f32) -> bool {
    v.length() < slow && w.length() * reach < slow
}

fn pair_key(a: Handle, b: Handle) -> (Handle, Handle) {
    if a < b { (a, b) } else { (b, a) }
}

/// How two bodies lay to each other when they were last checked for touching. Until one shifts
/// against the other there's no need to check again, and in a wall most never do.
#[derive(Clone, Copy)]
struct Met {
    touching: bool,
    /// Contact normal and where the second body was, in the first one's space.
    normal: Vec3,
    offset: Vec3,
    turn: Quat,
    /// Which shapes they had: dents change them.
    shapes: [usize; 2],
}

/// A group that's awake, as one solver body, with where each body slot sits in it.
struct Merged {
    group: GroupHandle,
    whole: SolverBody,
    seats: Vec<(u32, Seat)>,
}

enum Found {
    Same,
    New(Option<Collision>),
}

impl Met {
    fn new(a: &Body, b: &Body, touching: bool, quick: bool) -> Met {
        let back = a.rotation.inverse();
        // whatever closed in too fast to be looked at the usual way gets looked at again
        let offset = if quick { Vec3::INFINITY } else { back * (b.position - a.position) };
        Met { touching, normal: Vec3::ZERO, offset, turn: back * b.rotation, shapes: [shape_id(a), shape_id(b)] }
    }

    fn still_holds(&self, a: &Body, b: &Body) -> bool {
        // half a millimeter, for things in touch; apart, they're at least the margin apart
        let slack = if self.touching { 0.0005 } else { MARGIN * 0.2 };
        let back = a.rotation.inverse();
        let shifted = (back * (b.position - a.position)).distance(self.offset);
        if !shifted.is_finite() || shifted > slack || self.shapes != [shape_id(a), shape_id(b)] {
            return false;
        }
        let turned = (self.turn.inverse() * back * b.rotation).xyz().length() * 2.0;
        turned * a.reach().min(b.reach()) < slack
    }
}

fn shape_id(body: &Body) -> usize {
    match &body.shape {
        Shape::Hull(hull) => Arc::as_ptr(hull) as usize,
        _ => 0,
    }
}

impl World {
    pub fn new() -> Self {
        Self {
            gravity: Vec3::new(0.0, -9.81, 0.0),
            air_density: 1.225,
            event_threshold: 1.0,
            bodies: Arena::new(),
            joints: Arena::new(),
            groups: Arena::new(),
            group_of: HashMap::default(),
            let_go: Vec::new(),
            released_contacts: false,
            unbonded: Vec::new(),
            soft_bodies: Arena::new(),
            manifolds: Vec::new(),
            spare: Vec::new(),
            met: Default::default(),
            met_before: Default::default(),
            no_collide: HashMap::default(),
            built_into: HashMap::default(),
            looked_at: Vec::new(),
            events: Vec::new(),
            broken: Vec::new(),
            loosened: Vec::new(),
            undermined: Vec::new(),
            born: 0,
            born_at: Vec::new(),
            adj: Vec::new(),
            settling_joints: Vec::new(),
            solver_buf: Vec::new(),
            in_resting_bvh: Vec::new(),
            laid: Vec::new(),
            solved_mass: Vec::new(),
            woken_in_bvh: 0,
            resting_dirty: true,
            handed_out: Vec::new(),
            moved_bodies: HashSet::default(),
            stirred: Vec::new(),
            times: StepTimes::default(),
            cut_faces: HashMap::default(),
            next_cut: 0,
            awake: Vec::new(),
            came_from: Vec::new(),
            shown: Vec::new(),
            bvh: Bvh::default(),
            active_bvh: Bvh::default(),
            #[cfg(test)]
            in_batches: false,
        }
    }

    /// Puts everything that moved in the last step `share` of the way there from where it was, till `show_as_it_is`. A picture's
    /// drawn more often than the world steps, and with everything where the last step left it, it all stood still for two or
    /// three pictures and then jumped, whoever's eyes it was seen from included.
    pub fn show_part_way(&mut self, share: f32) {
        self.show_as_it_is();
        let mut stiff = Vec::new();
        for &(h, position, rotation) in &self.came_from {
            let group = self.group_of.get(&(h.index() as u32)).filter(|&&g| self.groups.get(g).is_some_and(|g| !g.bonded));
            if let Some(&group) = group {
                stiff.push((group, h, position, rotation));
                continue;
            }
            let Some(b) = self.bodies.get_mut(h) else { continue };
            let is = (b.position, b.rotation);
            if is == (position, rotation) {
                continue;
            }
            (b.position, b.rotation) = (position.lerp(is.0, share), rotation.slerp(is.1, share));
            self.shown.push(((h, b.position, b.rotation), is.0, is.1));
        }
        // the parts of one stiff thing go by its first: each taken straight from where it was to where it is, they cut the
        // corner by different amounts as it turned, and a blade slid in and out of its handle
        for (group, first, position, rotation) in stiff {
            let Some(group) = self.groups.get(group).filter(|g| g.members[0].0 == first) else { continue };
            let Some(b) = self.bodies.get(first) else { continue };
            let (at, turned) = (position.lerp(b.position, share), rotation.slerp(b.rotation, share));
            if (position, rotation) == (b.position, b.rotation) {
                continue;
            }
            for &(h, offset, turn) in &group.members {
                let Some(b) = self.bodies.get_mut(h) else { continue };
                let is = (b.position, b.rotation);
                (b.position, b.rotation) = (at + turned * offset, turned * turn);
                self.shown.push(((h, b.position, b.rotation), is.0, is.1));
            }
        }
    }

    /// Puts what `show_part_way` moved back exactly where it was, but for what's been put somewhere else meanwhile.
    pub fn show_as_it_is(&mut self) {
        for ((h, position, rotation), at, turned) in self.shown.drain(..) {
            if let Some(b) = self.bodies.get_mut(h).filter(|b| (b.position, b.rotation) == (position, rotation)) {
                (b.position, b.rotation) = (at, turned);
            }
        }
    }

    fn is_active(b: &Body) -> bool {
        (b.kind == BodyKind::Dynamic && !b.sleeping) || b.kind == BodyKind::Kinematic
    }

    fn attach_adj(&mut self, a: BodyHandle, b: BodyHandle, jh: JointHandle, age: f32) {
        let need = self.bodies.slot_count();
        if self.adj.len() < need {
            self.adj.resize_with(need, Vec::new);
        }
        self.adj[a.index()].push(jh);
        if b != a {
            self.adj[b.index()].push(jh);
        }
        if age <= SETTLE_TIME {
            self.settling_joints.push(jh);
        }
    }

    pub fn body_joints(&self, handle: BodyHandle) -> &[JointHandle] {
        self.adj.get(handle.index()).map_or(&[], Vec::as_slice)
    }

    pub fn has_joints(&self, handle: BodyHandle) -> bool {
        self.adj.get(handle.index()).is_some_and(|v| !v.is_empty())
    }

    pub fn set_static(&mut self, handle: BodyHandle) {
        self.unbind_body(handle);
        if let Some(b) = self.bodies.get_mut(handle) {
            b.kind = BodyKind::Static;
            b.inv_mass = 0.0;
            b.inv_inertia = glam::Mat3::ZERO;
            b.linear_velocity = Vec3::ZERO;
            b.angular_velocity = Vec3::ZERO;
            b.force = Vec3::ZERO;
            b.torque = Vec3::ZERO;
            b.sleeping = false;
        }
    }

    pub fn add_body(&mut self, body: Body) -> BodyHandle {
        let active = Self::is_active(&body);
        let handle = self.bodies.insert(body);
        self.settle_in(handle);
        if active {
            self.active_bvh.unindexed.push(handle);
            self.stirred.push(handle);
        } else {
            self.resting_dirty = true;
            self.bvh.unindexed.push(handle);
        }
        handle
    }

    /// Clears what's kept for the slot a body's just been given of whoever had it before.
    fn settle_in(&mut self, handle: BodyHandle) {
        let idx = handle.index();
        if idx >= self.adj.len() {
            self.adj.resize_with(self.bodies.slot_count(), Vec::new);
        }
        self.adj[idx].clear();
        if idx >= self.looked_at.len() {
            self.looked_at.resize(idx + 1, false);
        }
        self.looked_at[idx] = false;
        self.born += 1;
        if idx >= self.born_at.len() {
            self.born_at.resize(idx + 1, 0);
        }
        self.born_at[idx] = self.born;
    }

    /// Puts in a whole piece of ground, or a street, of things that are fixed, all at once. Its bodies come with a tree of their own,
    /// so the one over everything else isn't touched: put in one by one, every few thousand of them had it made again, which took 5 ms
    /// of a step (measured, 30,000 bodies). Each is tagged with the next of `tags` (see `set_user_data`). Gives which piece it is, for
    /// `take_up`, and its bodies in the order they were given.
    pub fn lay(&mut self, piece: Laid, tags: &[u64]) -> (usize, Vec<BodyHandle>) {
        let handles: Vec<BodyHandle> = piece
            .bodies
            .into_iter()
            .zip(tags)
            .map(|(mut body, &tag)| {
                body.user_data = tag;
                let place = SolverBody { position: body.position, rotation: body.rotation, inv_inertia: glam::Mat3::ZERO, ..SolverBody::default() };
                let handle = self.bodies.insert(body);
                self.settle_in(handle);
                let slots = self.bodies.slot_count();
                self.in_resting_bvh.resize(slots.max(self.in_resting_bvh.len()), false);
                self.laid.resize(slots.max(self.laid.len()), false);
                self.solver_buf.resize(slots.max(self.solver_buf.len()), SolverBody::default());
                (self.in_resting_bvh[handle.index()], self.laid[handle.index()]) = (true, true);
                self.solver_buf[handle.index()] = place;
                handle
            })
            .collect();
        (self.bvh.put_in(piece.tree, &handles), handles)
    }

    /// Takes a piece that was laid away again, or what's left of it. Nothing's woken, and nothing's told it has lost what it stood on:
    /// whoever takes the ground away sees to it that nothing's on it.
    pub fn take_up(&mut self, piece: usize) {
        for handle in self.bvh.take_out(piece) {
            let i = handle.index();
            // broken since, or turned into something that moves
            if self.bodies.get(handle).is_none_or(|body| body.kind != BodyKind::Static) || !self.laid[i] {
                continue;
            }
            if !self.adj[i].is_empty() || self.built_into.contains_key(&handle) {
                self.remove_body(handle);
                continue;
            }
            self.bodies.remove(handle);
            self.cut_faces.remove(&handle);
            (self.in_resting_bvh[i], self.laid[i]) = (false, false);
        }
        let bodies = &self.bodies;
        self.manifolds.retain(|m| bodies.contains(m.a) && bodies.contains(m.b));
    }

    /// How many bodies there have ever been, for `born_since`.
    pub fn births(&self) -> u64 {
        self.born
    }

    /// Whether a body was put in the world after there had been so many.
    pub fn born_since(&self, handle: BodyHandle, births: u64) -> bool {
        self.bodies.contains(handle) && self.born_at[handle.index()] > births
    }

    /// Whether a body's one of a piece that was laid, and as it was then.
    pub fn is_laid(&self, handle: BodyHandle) -> bool {
        self.bodies.contains(handle) && self.laid.get(handle.index()) == Some(&true)
    }

    /// Removes the body along with its joints (reported as broken) and wakes anything resting on it.
    pub fn remove_body(&mut self, handle: BodyHandle) -> Option<Body> {
        self.remove_body_inner(handle, false)
    }

    pub(crate) fn replace_body(&mut self, handle: BodyHandle) -> Option<Body> {
        self.remove_body_inner(handle, true)
    }

    fn remove_body_inner(&mut self, handle: BodyHandle, replaced: bool) -> Option<Body> {
        let hole = if replaced { None } else { self.lost_support(handle) };
        let masonry = hole.as_ref().is_some_and(|h| h.bed.is_some());
        if let Some(group) = self.group_of(handle).filter(|&g| masonry && self.groups.get(g).unwrap().bonded) {
            self.free_members(group, &[handle]);
        } else {
            self.unbind_body(handle);
        }
        let body = self.bodies.remove(handle)?;
        self.cut_faces.remove(&handle);
        for other in self.built_into.remove(&handle).unwrap_or_default() {
            self.forget_pair(handle, other);
            if let Some(list) = self.built_into.get_mut(&other) {
                list.retain(|&h| h != handle);
            }
        }
        let was_resting = !Self::is_active(&body);
        // it's left in the resting tree, where what isn't there any more is passed over
        if let Some(inside) = self.in_resting_bvh.get_mut(handle.index()) {
            self.woken_in_bvh += *inside as usize;
            *inside = false;
        }
        self.forget_laid(handle);

        let mut touching = Vec::new();
        self.manifolds.retain(|m| {
            if m.a == handle || m.b == handle {
                touching.push(if m.a == handle { m.b } else { m.a });
                false
            } else {
                true
            }
        });
        touching.retain(|&other| !self.held_in_place(other));
        for other in touching {
            if let Some(b) = self.bodies.get_mut(other) {
                b.wake();
            }
        }
        // two sleeping bodies keep no contact between them, so whatever was resting on this one
        // has to be found by its box
        let (min, max) = body.aabb();
        if let Some(hole) = hole {
            self.undermined.push(hole);
        }
        let mut to_wake = Vec::new();
        if was_resting {
            self.bvh.query_box(min - MARGIN, max + MARGIN, |bh| to_wake.push(bh));
            to_wake.retain(|&bh| !self.held_in_place(bh));
        }
        for bh in to_wake {
            if let Some(b) = self.bodies.get_mut(bh) {
                if b.sleeping {
                    let (b_min, b_max) = b.aabb();
                    if b_min.cmple(max + MARGIN).all() && b_max.cmpge(min - MARGIN).all() {
                        b.wake();
                    }
                }
            }
        }

        let attached = self.adj.get(handle.index()).cloned().unwrap_or_default();
        for h in attached {
            if let Some(joint) = self.remove_joint(h) {
                // whatever it held up has to find out it's gone
                let other = if joint.a == handle { joint.b } else { joint.a };
                if !self.held_in_place(other) {
                    if let Some(b) = self.bodies.get_mut(other) {
                        b.wake();
                    }
                }
                self.broken.push(joint.broken(h));
            }
        }
        self.resting_dirty = true;
        Some(body)
    }

    /// Whether `handle` is a unit of bonded masonry or framing tied to something fixed. It's held up by the rest of
    /// its building, not by what touched it, so it can't fall by itself, and whether its bonds have let it go is
    /// worked out from them (see `drop_cut_loose`). Waking it would only wake the whole building for nothing.
    fn held_in_place(&self, handle: BodyHandle) -> bool {
        self.group_of(handle).and_then(|g| self.groups.get(g)).is_some_and(|g| g.bonded && g.anchored)
    }

    fn lost_support(&self, handle: BodyHandle) -> Option<Undermined> {
        let body = self.bodies.get(handle)?;
        let mut hole = Undermined { bounds: body.aabb(), bed: None, at: self.born };
        // Fresh cuttings have not been bonded back in, and were never a bed for the wall above.
        if body.is_dynamic() && self.group_of(handle).is_none_or(|g| !self.groups.get(g).unwrap().bonded) {
            return Some(hole);
        }
        let neighbors: Vec<_> = self.adj[handle.index()].iter().filter_map(|&h| {
            let j = self.joints.get(h).filter(|j| j.has_bearing() && j.break_gap.is_finite())?;
            let other = if j.a == handle { j.b } else { j.a };
            self.group_of(other).filter(|&g| self.groups.get(g).unwrap().bonded)?;
            Some(other)
        }).collect();
        if !neighbors.is_empty() {
            let (lo, hi) = Self::bed_bounds(body, body.rotation.inverse())?;
            let longer = body.rotation * if hi.x - lo.x >= hi.z - lo.z { Vec3::X } else { Vec3::Z };
            // the wall runs the way its head joints face, to the units beside it in its course: a through stone goes
            // further into the wall than along it, and taken that way its wall would be judged across its thickness
            let head = self.adj[handle.index()].iter().filter_map(|&h| self.joints.get(h)).filter(|j| j.break_gap.is_finite())
                .filter_map(|j| j.bearing_normal(self.bodies.get(j.a)?.rotation)).find(|n| n.y.abs() < 0.5);
            let along = head.unwrap_or(longer);
            // one way round, whichever unit a joint was made from, so every unit of a wall is measured the same way
            let along = if along.x < -1e-3 || (along.x.abs() <= 1e-3 && along.z < 0.0) { -along } else { along };
            let turn = Quat::from_rotation_y((-along.z).atan2(along.x)).inverse();
            let bounds = Self::bed_bounds(body, turn)?;
            hole.bed = Some(LostBed { turn, bounds, neighbors });
        }
        Some(hole)
    }

    fn bed_bounds(body: &Body, turn: Quat) -> Option<(Vec3, Vec3)> {
        let Shape::Hull(hull) = &body.shape else { return None };
        let at = turn * body.position;
        let axes = turn * body.rotation;
        Some(hull.vertices.iter().map(|&v| at + axes * v)
            .fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p))))
    }

    /// Makes one stiff thing of `bodies`, as they lie, until a blow of more than `blow` joules, or
    /// something pressing with more than `press` newtons, lets them go. The joints between them keep
    /// what they carry and take over again then. None when fewer than two of them can move, or one is
    /// in a group already.
    pub fn bind(&mut self, bodies: &[BodyHandle], blow: f32, press: f32) -> Option<GroupHandle> {
        let bodies: Vec<BodyHandle> = bodies.iter().copied().filter(|&h| self.bodies.get(h).is_some_and(Body::is_dynamic)).collect();
        if bodies.len() < 2 || bodies.iter().any(|h| self.group_of.contains_key(&(h.index() as u32))) {
            return None;
        }
        let first = self.bodies.get(bodies[0])?;
        let (to_first, turn) = (first.position, first.rotation.inverse());
        let members = bodies
            .iter()
            .map(|&h| {
                let body = self.bodies.get(h).unwrap();
                (h, turn * (body.position - to_first), (turn * body.rotation).normalize())
            })
            .collect();
        let mass = bodies.iter().map(|&h| self.bodies.get(h).unwrap().mass()).sum();
        let group = self.groups.insert(Group::new(members, mass, blow, press));
        self.group_of.extend(bodies.iter().map(|h| (h.index() as u32, group)));
        Some(group)
    }

    /// Lets a group's bodies move by themselves again.
    pub fn unbind(&mut self, group: GroupHandle) {
        if let Some(gone) = self.groups.remove(group) {
            let axes = self.bodies.get(gone.members[0].0).map_or(glam::Quat::IDENTITY, |b| b.rotation);
            for body in gone.bodies() {
                self.group_of.remove(&(body.index() as u32));
                if let Some(b) = self.bodies.get_mut(body) {
                    if let Some(motion) = b.group_motion.take() {
                        self.released_contacts |= motion.skip_contacts;
                        if !b.sleeping {
                            b.linear_velocity += axes * motion.linear;
                            b.angular_velocity += axes * motion.angular;
                        }
                    }
                }
            }
            self.let_go.push(group);
        }
    }

    fn unbind_body(&mut self, body: BodyHandle) {
        let Some(group) = self.group_of(body) else { return };
        if !self.groups.get(group).is_some_and(|g| g.bonded) {
            self.unbind(group);
        } else if self.has_joints(body) && !self.held_in_place(body) {
            let mut free = vec![body];
            free.extend(self.joint_partners(body));
            self.free_members(group, &free);
        } else {
            // its bonds were taken off it to go to the pieces it's broken into (see `split`), and the group is tied
            // up again with them in `rebond`: tied up now, a ring of cracked stones would cut the wall in two. A
            // building on its footing still holds what was mortared to it by the rest of their bonds, and is tied up
            // again once its bonds are gone: let go, those units would wake, and be cracked and bonded back in awake
            self.unbonded.extend(self.joint_partners(body));
            let mass = self.bodies.get(body).unwrap().mass();
            let group = self.groups.get_mut(group).unwrap();
            group.members.retain(|m| m.0 != body);
            group.mass -= mass;
            self.group_of.remove(&(body.index() as u32));
        }
    }

    /// Every body `body` is jointed to.
    fn joint_partners(&self, body: BodyHandle) -> Vec<BodyHandle> {
        let list = self.adj.get(body.index()).map_or(&[][..], |l| l);
        list.iter().filter_map(|&j| self.joints.get(j)).map(|j| if j.a == body { j.b } else { j.a }).collect()
    }

    /// Makes one stiff thing of each run of `bodies` that is held together by ball and weld joints, as
    /// brickwork and framing are: a wall of soft joints in series bows under its own weight, which
    /// bonded masonry doesn't. A blow of more than `blow` joules cuts loose the parts it lands on and
    /// the bonds round them (see `break_bonds_near`), and the rest stays stiff. Doesn't touch bodies that are in a group already.
    pub fn bind_bonded(&mut self, bodies: &[BodyHandle], blow: f32) -> Vec<GroupHandle> {
        let loose: Vec<BodyHandle> = bodies.iter().copied().filter(|&h| self.bodies.get(h).is_some_and(Body::is_dynamic) && self.group_of(h).is_none()).collect();
        self.bind_runs(loose, blow)
    }

    /// As `bind_bonded`, taking in with `bodies` the bonded groups they're jointed to: a house's frame nailed into
    /// the stone it's built in is one stiff thing with it, as a building stands. `bodies` are its frame
    /// (`Body::framing`), which the rules that judge what of the building stands leave out: its nails and its ties
    /// to the stone would be taken for a stone's bed.
    pub fn bind_bonded_into(&mut self, bodies: &[BodyHandle], blow: f32) -> Vec<GroupHandle> {
        let mut loose: Vec<BodyHandle> = bodies.iter().copied().filter(|&h| self.bodies.get(h).is_some_and(Body::is_dynamic) && self.group_of(h).is_none()).collect();
        for &h in &loose {
            self.bodies.get_mut(h).unwrap().framing = true;
        }
        let mut tied: Vec<GroupHandle> = loose.iter().flat_map(|&h| self.joint_partners(h))
            .filter_map(|h| self.group_of(h)).filter(|&g| self.groups.get(g).is_some_and(|g| g.bonded)).collect();
        tied.sort_unstable_by_key(|g| g.index());
        tied.dedup();
        for group in tied {
            let gone = self.groups.remove(group).unwrap();
            for h in gone.bodies() {
                self.group_of.remove(&(h.index() as u32));
                loose.push(h);
            }
        }
        self.bind_runs(loose, blow)
    }

    fn bind_runs(&mut self, bodies: Vec<BodyHandle>, blow: f32) -> Vec<GroupHandle> {
        let mut left: HashSet<BodyHandle> = bodies.iter().copied().collect();
        let mut made = Vec::new();
        for &seed in &bodies {
            if !left.remove(&seed) {
                continue;
            }
            let mut run = vec![seed];
            let mut next = 0;
            let mut anchored = false;
            while next < run.len() {
                let list = self.adj.get(run[next].index()).map_or(&[][..], |l| l);
                for &j in list {
                    let Some(joint) = self.joints.get(j) else { continue };
                    let other = if joint.a == run[next] { joint.b } else { joint.a };
                    anchored |= self.bodies.get(other).is_some_and(|b| !b.is_dynamic());
                    if matches!(joint.kind, JointKind::Hinge { .. }) {
                        continue;
                    }
                    if left.remove(&other) {
                        run.push(other);
                    }
                }
                next += 1;
            }
            if run.len() < 2 {
                continue;
            }
            // oldest first, so the group's first body doesn't depend on which way the search ran
            run.sort_unstable_by_key(|h| h.index());
            let first = self.bodies.get(run[0]).unwrap();
            let (to_first, turn) = (first.position, first.rotation.inverse());
            let members = run
                .iter()
                .map(|&h| {
                    let body = self.bodies.get(h).unwrap();
                    (h, turn * (body.position - to_first), (turn * body.rotation).normalize())
                })
                .collect();
            let mass = run.iter().map(|&h| self.bodies.get(h).unwrap().mass()).sum();
            let mut group = Group::new(members, mass, blow, f32::INFINITY);
            group.bonded = true;
            group.anchored = anchored;
            let group = self.groups.insert(group);
            self.group_of.extend(run.iter().map(|h| (h.index() as u32, group)));
            made.push(group);
        }
        made
    }

    /// Lets go of `free` from a bonded group, and ties what's left back up in as many pieces as it
    /// has come apart in, which it gives back.
    fn free_members(&mut self, group: GroupHandle, free: &[BodyHandle]) -> Vec<GroupHandle> {
        let Some(gone) = self.groups.remove(group) else { return Vec::new() };
        let blow = gone.blow;
        let free: HashSet<BodyHandle> = free.iter().copied().collect();
        let mut kept = Vec::with_capacity(gone.members.len());
        for body in gone.bodies() {
            self.group_of.remove(&(body.index() as u32));
            if self.bodies.get(body).is_some() && !free.contains(&body) {
                kept.push(body);
            }
        }
        let pieces = self.bind_runs(kept, blow);
        self.released_contacts = true;
        pieces
    }

    /// Lets go of `free` from a sleeping building on its footing, and wakes it. The biggest piece left, what's left
    /// of the house, stays asleep as it stood; anything the loss has cut off from it wakes with what's let go, to
    /// stand or fall on what still holds it, since asleep it would never load the stone it's been left standing on.
    fn cut_out_asleep(&mut self, group: GroupHandle, free: &[BodyHandle]) {
        let mut pieces = self.free_members(group, free);
        let size = |g: &GroupHandle| self.groups.get(*g).map_or(0, |g| g.members.len());
        let biggest = pieces.iter().copied().max_by_key(size);
        pieces.retain(|&g| Some(g) != biggest);
        let mut cut_off: Vec<BodyHandle> = pieces.iter().filter_map(|&g| self.groups.get(g)).flat_map(Group::bodies).collect();
        if let Some(biggest) = biggest {
            cut_off.extend(self.split_from_frame(biggest));
        }
        for h in free.iter().copied().chain(cut_off) {
            if let Some(body) = self.bodies.get_mut(h) {
                body.wake();
            }
        }
    }

    /// Splits off a bonded group what of its building is held to the most of it only by the frame built into it
    /// (see `bind_bonded_into`), and gives back what it split off, bonded by itself, as it was before the frame was
    /// bonded in. A stretch of wall a blow has cut away from the rest stands or falls by itself: the joists' ties
    /// into it are soft joints, and pull at it as it goes.
    fn split_from_frame(&mut self, group: GroupHandle) -> Vec<BodyHandle> {
        let Some(whole) = self.groups.get(group) else { return Vec::new() };
        if whole.bodies().all(|h| self.bodies.get(h).is_none_or(|b| !b.framing)) {
            return Vec::new();
        }
        let building = |h: BodyHandle| self.bodies.get(h).is_some_and(|b| !b.framing);
        let mut walls: Vec<BodyHandle> = whole.bodies().filter(|&h| building(h)).collect();
        walls.sort_unstable_by_key(|h| h.index());
        let mut left: HashSet<BodyHandle> = walls.iter().copied().collect();
        let mut runs: Vec<Vec<BodyHandle>> = Vec::new();
        for seed in walls {
            if !left.remove(&seed) {
                continue;
            }
            let mut run = vec![seed];
            let mut next = 0;
            while next < run.len() {
                for &j in self.adj.get(run[next].index()).map_or(&[][..], |l| l) {
                    let Some(joint) = self.joints.get(j).filter(|j| !matches!(j.kind, JointKind::Hinge { .. })) else { continue };
                    let other = if joint.a == run[next] { joint.b } else { joint.a };
                    if left.remove(&other) {
                        run.push(other);
                    }
                }
                next += 1;
            }
            runs.push(run);
        }
        if runs.len() < 2 {
            return Vec::new();
        }
        // the most of it stays with the frame, the oldest of two the same size
        let most = (0..runs.len()).max_by_key(|&i| (runs[i].len(), std::cmp::Reverse(i))).unwrap();
        runs.swap_remove(most);
        let cut: HashSet<BodyHandle> = runs.iter().flatten().copied().collect();
        let gone = self.groups.remove(group).unwrap();
        for h in gone.bodies() {
            self.group_of.remove(&(h.index() as u32));
        }
        let rest: Vec<BodyHandle> = gone.bodies().filter(|h| !cut.contains(h)).collect();
        let pieces = self.bind_runs(rest.clone(), gone.blow);
        for run in &runs {
            self.bind_runs(run.clone(), gone.blow);
        }
        // what of the frame was held to the house only by what's been split off goes with it
        let size = |g: &GroupHandle| self.groups.get(*g).map_or(0, |g| g.members.len());
        let house = pieces.iter().copied().max_by_key(size);
        let stranded = rest.into_iter().filter(|&h| house.is_none() || self.group_of(h) != house);
        runs.into_iter().flatten().chain(stranded).collect()
    }

    /// Ties up again each bonded group that's lost a bond inside it since the last step: it may have come
    /// apart in two, and what a broken stone has just become, the pieces its mortar has gone to, is bonded
    /// in with the rest. A loose piece held by mortar to a stiff wall is a light thing pulled at by something
    /// that can't give, and the solver throws it about.
    fn rebond(&mut self) {
        if self.unbonded.is_empty() {
            return;
        }
        let groups: HashSet<GroupHandle> = std::mem::take(&mut self.unbonded).into_iter().filter_map(|h| self.group_of(h)).collect();
        for group in groups {
            let Some(gone) = self.groups.get(group).filter(|g| g.bonded).cloned() else { continue };
            self.groups.remove(group);
            let mut bodies: Vec<BodyHandle> = gone.bodies().filter(|&h| self.bodies.get(h).is_some()).collect();
            for h in gone.bodies() {
                self.group_of.remove(&(h.index() as u32));
            }
            let mut held: HashSet<BodyHandle> = bodies.iter().copied().collect();
            // a building at rest takes in only pieces at rest: one awake would wake all of it (see `merge_groups`)
            let resting = bodies.iter().all(|&h| self.bodies.get(h).is_some_and(|b| b.sleeping));
            // what's added is looked through too: a piece cut in two has pieces whose only bond is to each other
            let mut i = 0;
            while i < bodies.len() {
                for &j in self.adj.get(bodies[i].index()).map_or(&[][..], |l| l) {
                    let Some(joint) = self.joints.get(j).filter(|j| !matches!(j.kind, JointKind::Hinge { .. })) else { continue };
                    let other = if joint.a == bodies[i] { joint.b } else { joint.a };
                    // only what's just been made: a part let go on purpose stays loose
                    let new = !self.looked_at.get(other.index()).copied().unwrap_or(true);
                    let fits = self.bodies.get(other).is_some_and(|b| b.is_dynamic() && (b.sleeping || !resting));
                    if new && self.group_of(other).is_none() && fits && held.insert(other) {
                        bodies.push(other);
                    }
                }
                i += 1;
            }
            self.bind_runs(bodies, gone.blow);
        }
    }

    pub fn group(&self, handle: GroupHandle) -> Option<&Group> {
        self.groups.get(handle)
    }

    pub fn group_of(&self, body: BodyHandle) -> Option<GroupHandle> {
        self.bodies.get(body)?;
        self.group_of.get(&(body.index() as u32)).copied()
    }

    /// Places an articulated group member in the first body's axes between steps. It contributes its full mass and inertia
    /// at this pose. Relative motion stays out of the rigid solve and returns on release.
    pub fn place_group_member(&mut self, body: BodyHandle, position: Vec3, rotation: glam::Quat, motion: group::MemberMotion) {
        let Some(group) = self.group_of(body).and_then(|h| self.groups.get_mut(h)) else { return };
        let root = group.members[0].0;
        if body == root {
            return;
        }
        let Some(seat) = group.members.iter_mut().find(|m| m.0 == body) else { return };
        let first = self.bodies.get(root).unwrap();
        let (at, axes, spin) = (first.to_world(position), first.rotation, first.angular_velocity);
        let velocity = first.velocity_at(at);
        let b = self.bodies.get_mut(body).unwrap();
        if !Self::is_active(b) {
            self.handed_out.push((body, b.position, b.rotation, b.aabb()));
        }
        self.moved_bodies.insert(body);
        *seat = (body, position, rotation);
        b.position = at;
        b.rotation = (axes * rotation).normalize();
        b.linear_velocity = velocity;
        b.angular_velocity = spin;
        b.group_motion = Some(motion);
    }

    /// Sets the rigid group's damping without changing how its parts move once released.
    pub fn set_group_damping(&mut self, group: GroupHandle, linear: f32, angular: f32) {
        if let Some(group) = self.groups.get_mut(group) {
            group.damping = Some([linear, angular]);
        }
    }

    /// Mass, centre and world-space inertia of the whole group at its current pose.
    pub fn group_mass_properties(&self, handle: GroupHandle) -> Option<(f32, Vec3, glam::Mat3)> {
        let members: Vec<_> = self.group(handle)?.members.iter()
            .map(|&(h, offset, turn)| (self.bodies.get(h).unwrap(), offset, turn)).collect();
        let (whole, _, _) = group::merge(&members, self.gravity);
        Some((1.0 / whole.inv_mass, whole.position, whole.inv_inertia.inverse()))
    }

    /// Groups that have come apart since this was last called.
    pub fn take_let_go(&mut self) -> Vec<GroupHandle> {
        std::mem::take(&mut self.let_go)
    }

    /// Adds up every group that's awake, waking those that are only partly so.
    fn merge_groups(&mut self, active: &mut Vec<BodyHandle>) -> Vec<Merged> {
        let mut woken = false;
        // the rest, most of a town, have nothing to do
        let mut stirring: Vec<GroupHandle> = active.iter().filter_map(|&h| self.group_of(h)).collect();
        stirring.sort_unstable_by_key(|g| g.index());
        stirring.dedup();
        let (mut held, mut knocked) = (Vec::new(), Vec::new());
        for (handle, group) in stirring.iter().filter_map(|&g| Some((g, self.groups.get(g)?))) {
            let asleep = |h: &BodyHandle| self.bodies.get(*h).is_none_or(|b| b.sleeping);
            let sleeping: Vec<BodyHandle> = group.bodies().filter(asleep).collect();
            if sleeping.is_empty() || sleeping.len() == group.members.len() {
                continue;
            }
            woken = true;
            if group.bonded && group.anchored {
                // nothing moves a building on its footing whole (see `disturbs`): a unit of it that's been woken is either
                // going fast enough to have broken out of its place, and is let go of it, or is held where it was
                let top = self.top_of(group);
                let (out, kept): (Vec<BodyHandle>, Vec<BodyHandle>) = group.bodies().filter(|h| !asleep(h)).partition(|&h| {
                    let body = self.bodies.get(h).unwrap();
                    0.5 * body.mass() * body.linear_velocity.length_squared() > self.grip(h, body, top)
                });
                held.extend(kept);
                if !out.is_empty() {
                    knocked.push((handle, out));
                }
                continue;
            }
            for h in sleeping {
                if let Some(body) = self.bodies.get_mut(h) {
                    body.wake();
                }
            }
        }
        for h in held {
            if let Some(body) = self.bodies.get_mut(h) {
                body.sleep();
            }
        }
        for (group, out) in knocked {
            self.cut_out_asleep(group, &out);
        }
        if woken {
            *active = self.sync_resting();
        }
        let (mut merged, mut parted, mut freed) = (Vec::new(), Vec::new(), Vec::new());
        for (handle, group) in stirring.iter().filter_map(|&g| Some((g, self.groups.get(g)?))) {
            let members: Option<Vec<(&Body, Vec3, Quat)>> =
                group.members.iter().map(|&(h, offset, turn)| self.bodies.get(h).filter(|b| !b.sleeping).map(|b| (b, offset, turn))).collect();
            let Some(members) = members else { continue };
            let (mut whole, places, against) = group::merge(&members, self.gravity);
            if let Some([linear, angular]) = group.damping {
                whole.linear_damping = linear;
                whole.angular_damping = angular;
            }
            if group.bonded {
                if against > KNOCKED_LOOSE {
                    let knocked = self.knocked_loose(group, &whole, &places);
                    if !knocked.is_empty() {
                        freed.push((handle, knocked));
                        continue;
                    }
                }
            } else if against > group.blow {
                parted.push(handle);
                continue;
            }
            let slot = group.members[0].0.index() as u32;
            let seats = group.bodies().zip(places).map(|(h, (offset, turn))| (h.index() as u32, Seat { slot, offset, turn })).collect();
            merged.push(Merged { group: handle, whole, seats });
        }
        parted.into_iter().for_each(|group| self.unbind(group));
        for (group, knocked) in freed {
            self.free_members(group, &knocked);
        }
        merged
    }

    /// Cuts loose what a blow of `energy` joules has landed on (`touched`) and then the parts of the
    /// bonded group nearest `points`, one at a time, for as long as the energy lasts. Each bond costs
    /// the work of pulling it through its breaking gap, and a part that's still held by some of its
    /// bonds isn't free, so it's all of a part's bonds or none. Everything cut loose is added to
    /// `loosened`. What the blow lands on goes whatever it costs, since a blow too weak for that would
    /// have bounced off (see `bind_bonded`) and the solver can't hold a joint back for the length of one.
    fn break_bonds_near(&mut self, group: GroupHandle, touched: &[BodyHandle], points: &[Vec3], mut energy: f32, loosened: &mut Vec<BodyHandle>) {
        let Some(group) = self.groups.get(group) else { return };
        let nearest = |at: Vec3| points.iter().map(|p| p.distance(at)).fold(f32::MAX, f32::min);
        // a blow on a house's stone goes through its stone, and one on the frame built into it through the frame
        let framing = |h: BodyHandle| self.bodies.get(h).is_some_and(|b| b.framing);
        let on_frame = touched.iter().any(|&h| framing(h));
        let mut parts: Vec<(f32, BodyHandle)> = group
            .bodies()
            .filter(|&h| framing(h) == on_frame)
            .filter_map(|h| Some((nearest(self.bodies.get(h)?.position), h)))
            .filter(|&(distance, h)| distance < BLAST_REACH && !touched.contains(&h))
            .collect();
        parts.sort_unstable_by(|x, y| x.0.total_cmp(&y.0));
        let mut beds = Vec::new();
        let mut lost_footing = false;
        for (i, part) in touched.iter().copied().chain(parts.into_iter().map(|p| p.1)).enumerate() {
            let held: Vec<(JointHandle, f32)> = self
                .adj
                .get(part.index())
                .map_or(&[][..], |l| l)
                .iter()
                .filter_map(|&jh| {
                    let joint = self.joints.get(jh).filter(|j| j.break_force.is_finite())?;
                    let gap = if joint.break_gap.is_finite() { joint.break_gap } else { 0.01 };
                    Some((jh, 0.5 * joint.break_force * gap))
                })
                .collect();
            let cost: f32 = held.iter().map(|h| h.1).sum();
            if i >= touched.len() && cost > energy {
                break;
            }
            energy = (energy - cost).max(0.0);
            loosened.push(part);
            if let Some(hole) = self.lost_support(part).filter(|h| h.bed.is_some()) {
                lost_footing |= held.iter().any(|&(h, _)| {
                    let j = self.joints.get(h).unwrap();
                    let a = self.bodies.get(j.a).unwrap();
                    let b = self.bodies.get(j.b).unwrap();
                    if j.a == part {
                        !b.is_dynamic() && j.bearing_normal(a.rotation).is_some_and(|n| n.y < -0.9)
                    } else {
                        !a.is_dynamic() && j.bearing_normal(a.rotation).is_some_and(|n| n.y > 0.9)
                    }
                });
                beds.push(hole);
            }
            self.lose_mortar(part);
            for (jh, _) in held {
                if let Some(joint) = self.remove_joint(jh) {
                    self.broken.push(joint.broken(jh));
                }
            }
        }
        // A stone loosened mid-wall can still bear in its bed. A blow that reaches the footing
        // takes away the wall's load path even while the stones it hit are still in their slots.
        if lost_footing {
            self.undermined.extend(beds);
        }
    }

    /// Shrinks what a blow has cut loose by the mortar it's lost (see `MORTAR_LOST`), or it would stay
    /// wedged in its place by friction against what's round it however hard it was hit.
    fn lose_mortar(&mut self, part: BodyHandle) {
        let Some(body) = self.bodies.get_mut(part) else { return };
        let Shape::Hull(hull) = &body.shape else { return };
        let (lo, hi) = hull.vertices.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
        let (middle, half) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
        let keep = (half - Vec3::splat(MORTAR_LOST)).max(half * 0.5) / half.max(Vec3::splat(1e-6));
        let points: Vec<Vec3> = hull.vertices.iter().map(|&v| middle + (v - middle) * keep).collect();
        if let Some(smaller) = crate::Hull::from_points(&points) {
            body.shape = Shape::Hull(Arc::new(smaller));
            self.moved_bodies.insert(part);
        }
    }

    /// The parts of a bonded group moving against the rest with more than `KNOCKED_LOOSE` joules.
    fn knocked_loose(&self, group: &Group, whole: &SolverBody, places: &[(Vec3, Quat)]) -> Vec<BodyHandle> {
        let top = self.top_of(group);
        group
            .bodies()
            .zip(places)
            .filter(|&(h, &(offset, _))| {
                let Some(body) = self.bodies.get(h) else { return false };
                let relative = body.linear_velocity - whole.v - whole.w.cross(whole.rotation * offset);
                0.5 * body.mass() * relative.length_squared() > self.grip(h, body, top)
            })
            .map(|(h, _)| h)
            .collect()
    }

    /// How high a group's highest part reaches.
    fn top_of(&self, group: &Group) -> f32 {
        group.bodies().filter_map(|h| self.bodies.get(h)).map(|b| b.aabb().1.y).fold(f32::MIN, f32::max)
    }

    /// The energy it takes to start one unit out of a bonded group whose top is at `top`, J. For masonry that's
    /// the guess for cracking its bonds, which are brittle and take little, and then the work of dragging it out
    /// of its bed from under what stands on it: friction of 0.7 on the weight of the courses above, taken as one
    /// unit like itself for each course up to the top, over its own depth. So a brick comes off the top of a wall
    /// for a knock, and one a meter down, with 25 J of friction on it, doesn't come out for a rifle round's 7 J.
    /// A timber is nailed.
    fn grip(&self, handle: BodyHandle, body: &Body, top: f32) -> f32 {
        let bedded = self.adj.get(handle.index()).is_some_and(|list| list.iter().filter_map(|&j| self.joints.get(j)).any(|j| j.has_bearing()));
        if !bedded {
            return NAILED;
        }
        let (lo, hi) = body.aabb();
        let size = hi - lo;
        let courses = ((top - hi.y) / size.y.max(0.01)).max(0.0);
        KNOCKED_LOOSE + 0.7 * body.mass() * self.gravity.length() * courses * size.x.min(size.z)
    }

    /// Lets go of the groups about to be hit harder than they can take, before the blow is solved. A building held in
    /// place is struck as it sleeps: what the blow cuts out of it wakes, and the rest stands as it was.
    fn unbind_struck(&mut self, merged: &mut Vec<Merged>, active: &mut Vec<BodyHandle>, dt: f32) {
        let seat_of: HashMap<u32, (usize, Seat)> =
            merged.iter().enumerate().flat_map(|(i, m)| m.seats.iter().map(move |&(slot, seat)| (slot, (i, seat)))).collect();
        let held_asleep = |h: BodyHandle| self.bodies.get(h).filter(|b| b.sleeping).and_then(|_| self.group_of(h)).filter(|_| self.held_in_place(h));
        let mut struck = vec![false; merged.len()];
        let mut knocks: Vec<(GroupHandle, BodyHandle, BodyHandle, Vec3, f32)> = Vec::new();
        // everything in a bonded group that's up against something, which a blow on any of it frees
        let mut touching: Vec<(GroupHandle, BodyHandle, BodyHandle)> = Vec::new();
        for m in &self.manifolds {
            if m.points.is_empty() {
                continue;
            }
            // each side's group, and where it is among those awake
            let inside = [m.a, m.b].map(|h| match seat_of.get(&(h.index() as u32)) {
                Some(&(i, _)) => Some((merged[i].group, Some(i))),
                None => held_asleep(h).map(|g| (g, None)),
            });
            if inside == [None, None] {
                continue;
            }
            let n = 1.0 / m.points.len() as f32;
            let at = self.bodies.get(m.a).map_or(Vec3::ZERO, |a| a.to_world(m.points.iter().map(|p| p.local_a).sum::<Vec3>() * n));
            // how easily each side gives way there, and how fast it's going
            let sides = [m.a, m.b].map(|h| {
                let body = self.bodies.get(h).unwrap();
                let (center, inv_mass, inv_inertia) = match seat_of.get(&(h.index() as u32)) {
                    Some(&(i, _)) => (merged[i].whole.position, merged[i].whole.inv_mass, merged[i].whole.inv_inertia),
                    None if body.is_dynamic() && !body.sleeping => (body.position, body.inv_mass(), body.world_inv_inertia()),
                    None => (body.position, 0.0, glam::Mat3::ZERO),
                };
                let lever = (at - center).cross(m.normal);
                (inv_mass + lever.dot(inv_inertia * lever), body.velocity_at(at), body.top_contact_normal.is_some())
            });
            let closing = (sides[0].1 - sides[1].1).dot(m.normal);
            let give = sides[0].0 + sides[1].0;
            // The tile is a one-sided surface. A glancing pass can enter its
            // speculative bounds without actually reaching its top this step.
            let tiled = sides[0].2 || sides[1].2;
            for (side, (group, _)) in inside.into_iter().enumerate().filter_map(|(side, i)| Some((side, i?))) {
                if m.points.iter().any(|p| p.separation < BEDDED) {
                    touching.push((group, [m.a, m.b][side], [m.a, m.b][1 - side]));
                }
            }
            if closing <= 0.0 || give <= 0.0 || tiled && m.points.iter().all(|p| p.separation > closing * dt + MARGIN) {
                continue;
            }
            let energy = 0.5 * closing * closing / give;
            for (side, (handle, i)) in inside.into_iter().enumerate().filter_map(|(side, i)| Some((side, i?))) {
                let Some(group) = self.groups.get(handle).filter(|g| energy > g.blow && (!g.bonded || closing > BLOW_SPEED)) else { continue };
                if group.bonded {
                    knocks.push((handle, [m.a, m.b][side], [m.a, m.b][1 - side], at, energy));
                } else if let Some(i) = i {
                    struck[i] = true;
                }
            }
        }
        for (m, _) in merged.iter().zip(&struck).filter(|(_, &hit)| hit) {
            self.unbind(m.group);
        }
        // one blow lands on a wall in many contacts, each of which sees all of it
        // the hardest of its contacts, and each brick it touches with where. What lands on a house's stone and what
        // lands on the frame built into it are blows of their own, as if they were two things (see `break_bonds_near`)
        type Blow = (f32, Vec<(BodyHandle, Vec3)>);
        let framing = |h: BodyHandle| self.bodies.get(h).is_some_and(|b| b.framing);
        let mut blows: HashMap<(GroupHandle, BodyHandle, bool), Blow> = HashMap::default();
        for &(group, body, by, at, energy) in &knocks {
            let blow = blows.entry((group, by, framing(body))).or_default();
            blow.0 = blow.0.max(energy);
            blow.1.push((body, at));
        }
        for &(group, body, by) in &touching {
            if let Some(blow) = blows.get_mut(&(group, by, framing(body))) {
                if !blow.1.iter().any(|h| h.0 == body) {
                    let at = self.bodies.get(body).map_or(Vec3::ZERO, |b| b.position);
                    blow.1.push((body, at));
                }
            }
        }
        let mut freed: HashMap<GroupHandle, Vec<BodyHandle>> = HashMap::default();
        for ((group, _, _), (energy, hits)) in blows {
            let points: Vec<Vec3> = hits.iter().map(|h| h.1).collect();
            let free = freed.entry(group).or_default();
            let touched: Vec<BodyHandle> = hits.iter().map(|h| h.0).collect();
            self.break_bonds_near(group, &touched, &points, energy * BOND_SHARE, free);
        }
        let mut woken = false;
        for (group, free) in freed.into_iter().filter(|(_, free)| !free.is_empty()) {
            match merged.iter().position(|m| m.group == group) {
                Some(i) => {
                    self.free_members(group, &free);
                    struck[i] = true;
                }
                None => {
                    self.cut_out_asleep(group, &free);
                    woken = true;
                }
            }
        }
        if woken {
            *active = self.sync_resting();
        }
        let mut struck = struck.into_iter();
        merged.retain(|_| !struck.next().unwrap());
    }

    /// Records the opposing faces of a cut through a tiled solid. Internal tile edges should not
    /// catch on the other half while the two halves are still lined up along the cut.
    pub fn mark_cut(&mut self, normal: Vec3, faces: impl IntoIterator<Item = (BodyHandle, f32)>) {
        let cut = self.next_cut;
        self.next_cut += 1;
        for (h, side) in faces {
            if let Some(b) = self.bodies.get(h) {
                self.cut_faces.insert(h, (cut, b.rotation.inverse() * normal * -side));
            }
        }
    }

    fn cut_normals(&self, a: BodyHandle, b: BodyHandle) -> Option<(Vec3, Vec3)> {
        if self.cut_faces.is_empty() {
            return None;
        }
        let (&(cut_a, n_a), &(cut_b, n_b)) = self.cut_faces.get(&a).zip(self.cut_faces.get(&b))?;
        (cut_a == cut_b).then_some((n_a, n_b))
    }

    pub fn body(&self, handle: BodyHandle) -> Option<&Body> {
        self.bodies.get(handle)
    }

    pub fn body_mut(&mut self, handle: BodyHandle) -> Option<&mut Body> {
        let b = self.bodies.get_mut(handle)?;
        if !Self::is_active(b) {
            // it may be moved, which the resting tree and the solver would have to be told
            self.handed_out.push((handle, b.position, b.rotation, b.aabb()));
        }
        self.moved_bodies.insert(handle);
        self.stirred.push(handle);
        Some(b)
    }

    /// Tags a body with what it's part of, as `body_mut` would, without that taking it for moved: the pieces of a stone
    /// broken in a house at rest are asleep in its place, and tagging them through `body_mut` had the resting tree
    /// rebuilt.
    pub fn set_user_data(&mut self, handle: BodyHandle, data: u64) {
        if let Some(body) = self.bodies.get_mut(handle) {
            body.user_data = data;
        }
    }

    /// Has it be litter from now on (see `Body::litter`), without waking it.
    pub fn make_litter(&mut self, handle: BodyHandle) {
        if let Some(body) = self.bodies.get_mut(handle) {
            body.litter = true;
        }
    }

    pub fn bodies(&self) -> impl Iterator<Item = (BodyHandle, &Body)> {
        self.bodies.iter()
    }

    /// Everything that was awake as of the last step, or moved by hand.
    pub fn awake(&self) -> &[BodyHandle] {
        &self.awake
    }

    /// Everything loose that can be going anywhere, in the order `bodies` has it: what was awake after the last step, and what's been
    /// put there or pushed since. In a town that's a few hundred of thirty thousand, for whoever looks for what's flying about each step.
    pub fn moving(&self) -> Vec<BodyHandle> {
        let mut all: Vec<BodyHandle> = self.awake.iter().chain(&self.stirred).copied().filter(|&h| self.bodies.get(h).is_some_and(|b| b.is_dynamic() && !b.sleeping)).collect();
        all.sort_unstable_by_key(|h| h.index());
        all.dedup();
        all
    }

    pub fn body_count(&self) -> usize {
        self.bodies.len()
    }

    pub fn query_aabb(&self, min: Vec3, max: Vec3, mut visit: impl FnMut(BodyHandle)) {
        // what's woken since the resting tree was built is in both, and what's come to rest again after that in it twice
        let mut resting = Vec::new();
        self.bvh.query_box(min, max, |h| {
            if self.bodies.get(h).is_some_and(|b| !Self::is_active(b) || self.in_resting_bvh.get(h.index()) != Some(&false)) {
                resting.push(h);
            }
        });
        resting.sort_unstable();
        resting.dedup();
        resting.into_iter().for_each(&mut visit);
        self.active_bvh.query_box(min, max, |h| {
            if self.bodies.get(h).is_some() {
                visit(h);
            }
        });
    }

    /// What fixed thing `point` is inside of, if it is. A ray that starts there goes out through its side without meeting it.
    pub fn inside_fixed(&self, point: Vec3) -> Option<BodyHandle> {
        let mut found = None;
        self.query_aabb(point, point, |h| {
            let holds = self.bodies.get(h).is_some_and(|b| b.kind == BodyKind::Static && matches!(&b.shape, Shape::Hull(hull) if hull.contains(b.to_local(point))));
            if holds {
                found = Some(h);
            }
        });
        found
    }

    /// Whether `body`, which needn't be in the world, would be deeper than `by` inside anything that `matters`, m.
    pub fn is_inside(&self, body: &Body, by: f32, matters: impl Fn(BodyHandle, &Body) -> bool) -> bool {
        let (low, high) = body.aabb();
        let mut found = false;
        self.query_aabb(low, high, |h| {
            let Some(other) = self.bodies.get(h).filter(|b| !found && matters(h, b)) else { return };
            found = collide(body, other, 0.0).is_some_and(|hit| hit.points.iter().any(|p| p.separation < -by));
        });
        found
    }

    /// Where a ball of `radius` at `at` would have to go to be clear of everything that `matters`: out of whatever it's deepest in, till
    /// it's in nothing or has been moved a few times.
    pub fn clear_of(&self, at: Vec3, radius: f32, matters: impl Fn(BodyHandle, &Body) -> bool) -> Vec3 {
        let mut ball = Body::new_static(Shape::sphere(radius)).with_position(at);
        for _ in 0..4 {
            let mut deepest: Option<(f32, Vec3)> = None;
            self.query_aabb(ball.position - radius, ball.position + radius, |h| {
                let Some(hit) = self.bodies.get(h).filter(|b| matters(h, b)).and_then(|b| collide(b, &ball, 0.0)) else { return };
                let deep = hit.points.iter().map(|p| p.separation).fold(0.0, f32::min);
                if deep < deepest.map_or(-1e-4, |d| d.0) {
                    deepest = Some((deep, hit.normal));
                }
            });
            let Some((deep, out)) = deepest else { break };
            ball.position -= out * deep;
        }
        ball.position
    }

    pub fn add_joint(&mut self, a: BodyHandle, b: BodyHandle, desc: JointDesc) -> Option<JointHandle> {
        let joint = Joint::from_desc(a, b, self.bodies.get(a)?, self.bodies.get(b)?, &desc);
        if !joint.collide_connected {
            *self.no_collide.entry(pair_key(a, b)).or_default() += 1;
        }
        let age = joint.age;
        let jh = self.joints.insert(joint);
        self.attach_adj(a, b, jh, age);
        Some(jh)
    }

    /// Puts back a joint taken out with `remove_joint`, perhaps moved to other bodies.
    pub(crate) fn insert_joint(&mut self, joint: Joint) -> JointHandle {
        if !joint.collide_connected {
            *self.no_collide.entry(pair_key(joint.a, joint.b)).or_default() += 1;
        }
        let (a, b, age) = (joint.a, joint.b, joint.age);
        let jh = self.joints.insert(joint);
        self.attach_adj(a, b, jh, age);
        jh
    }

    pub fn remove_joint(&mut self, handle: JointHandle) -> Option<Joint> {
        let joint = self.joints.remove(handle)?;
        self.loosened.extend([joint.a, joint.b]);
        // what's held together by bonds has to be worked out again (see `rebond`), and so does whether it's still
        // held by something fixed
        let fixed = |h| self.bodies.get(h).is_some_and(|b: &Body| !b.is_dynamic());
        if let Some(group) = self.group_of(joint.a).filter(|&g| self.group_of(joint.b) == Some(g)) {
            if self.groups.get(group).is_some_and(|g| g.bonded) {
                self.unbonded.extend([joint.a, joint.b]);
            }
        } else if fixed(joint.a) || fixed(joint.b) {
            let unit = if fixed(joint.a) { joint.b } else { joint.a };
            if self.group_of(unit).and_then(|g| self.groups.get(g)).is_some_and(|g| g.anchored) {
                self.unbonded.push(unit);
            }
        }
        for slot in [joint.a.index(), joint.b.index()] {
            if let Some(list) = self.adj.get_mut(slot) {
                if let Some(pos) = list.iter().position(|&x| x == handle) {
                    list.swap_remove(pos);
                }
            }
        }
        if !joint.collide_connected {
            self.forget_pair(joint.a, joint.b);
        }
        Some(joint)
    }

    /// Takes back one reason `a` and `b` don't collide.
    fn forget_pair(&mut self, a: BodyHandle, b: BodyHandle) {
        let key = pair_key(a, b);
        if let Some(count) = self.no_collide.get_mut(&key) {
            *count -= 1;
            if *count == 0 {
                self.no_collide.remove(&key);
            }
        }
    }

    pub fn joint(&self, handle: JointHandle) -> Option<&Joint> {
        self.joints.get(handle)
    }

    pub fn joint_mut(&mut self, handle: JointHandle) -> Option<&mut Joint> {
        self.joints.get_mut(handle)
    }

    /// The turning impulse a joint's muscle gave its second body over the last step, N·m·s; its first got the opposite.
    pub fn muscle_impulse(&self, handle: JointHandle) -> Vec3 {
        self.joints.get(handle).map_or(Vec3::ZERO, |joint| joint.muscle_impulse * SUBSTEPS as f32)
    }

    /// Changes a joint's holding torque. Zero makes it limp.
    pub fn set_muscle(&mut self, handle: JointHandle, max_torque: f32) {
        self.drive(handle, Quat::IDENTITY, [max_torque; 2]);
    }

    /// Sets what a joint's muscle pulls towards and how hard (see `Joint::muscle`). `bend` turns the
    /// second body from where it was when the joint was made, in the first body's space.
    pub fn drive(&mut self, handle: JointHandle, bend: Quat, strength: [f32; 2]) {
        let Some(joint) = self.joints.get_mut(handle) else { return };
        let target = (bend * joint.rest).normalize();
        // Whoever lies hurt curls up a little less every step as it fades, and was woken for every step of it, or kept from ever
        // coming to rest. What they came to rest at stays what's compared with, so that it adds up.
        let theirs = |h| self.bodies.get(h).filter(|b| b.give > 0.0);
        let asleep = theirs(joint.a).zip(theirs(joint.b)).map(|(a, b)| a.sleeping && b.sleeping);
        let little = joint.target.angle_between(target) < SLEPT_THROUGH.0 && joint.muscle.iter().zip(strength).all(|(was, now)| (now - was).abs() <= SLEPT_THROUGH.1 * was);
        if little && asleep == Some(true) {
            return;
        }
        let moved = !joint.target.abs_diff_eq(target, 1e-5);
        joint.target = target;
        if joint.muscle != strength {
            let side = match joint.kind {
                JointKind::Hinge { axis_a, .. }
                    if self.bodies.get(joint.a).is_some_and(|a| joint.muscle_impulse.dot(a.rotation * axis_a) < 0.0) => 0,
                _ => 1,
            };
            let old = joint.muscle[side];
            joint.muscle_impulse *= if old > 1e-6 { (strength[side] / old).clamp(0.0, 2.0) } else { 0.0 };
            joint.muscle = strength;
        } else if !moved {
            return;
        }
        if little && asleep.is_some() {
            return;
        }
        // what a quiet joint's second body hangs from is left asleep, and so is a building a door hangs on
        let (a, b) = (joint.a, joint.b);
        let ends = if joint.has_bearing() { vec![(b, a)] } else { vec![(a, b), (b, a)] };
        for (h, other) in ends {
            let (Some(body), Some(pulling)) = (self.bodies.get(h), self.bodies.get(other)) else { continue };
            if body.sleeping && !self.disturbs(h, body, pulling) {
                continue;
            }
            self.bodies.get_mut(h).unwrap().wake();
        }
    }

    pub fn joints(&self) -> impl Iterator<Item = (JointHandle, &Joint)> {
        self.joints.iter()
    }

    pub fn add_soft_body(&mut self, soft: SoftBody) -> SoftBodyHandle {
        self.soft_bodies.insert(soft)
    }

    pub fn remove_soft_body(&mut self, handle: SoftBodyHandle) -> Option<SoftBody> {
        self.soft_bodies.remove(handle)
    }

    pub fn soft_body(&self, handle: SoftBodyHandle) -> Option<&SoftBody> {
        self.soft_bodies.get(handle)
    }

    pub fn soft_body_mut(&mut self, handle: SoftBodyHandle) -> Option<&mut SoftBody> {
        self.soft_bodies.get_mut(handle)
    }

    pub fn soft_bodies(&self) -> impl Iterator<Item = (SoftBodyHandle, &SoftBody)> {
        self.soft_bodies.iter()
    }

    pub fn contact_events(&self) -> &[ContactEvent] {
        &self.events
    }

    /// Everything pressed together in the last step: the two bodies, the middle of where they meet, and the normal from the
    /// first towards the second.
    pub fn touches(&self) -> impl Iterator<Item = (BodyHandle, BodyHandle, Vec3, Vec3)> + '_ {
        self.manifolds.iter().filter(|m| m.points.iter().any(|p| p.total_impulse > 0.0)).filter_map(|m| {
            let middle = m.points.iter().map(|p| p.local_a).sum::<Vec3>() / m.points.len() as f32;
            Some((m.a, m.b, self.body(m.a)?.to_world(middle), m.normal))
        })
    }

    /// What `body` was touching in the last step: the other body, the normal from `body` towards it,
    /// how far they overlap at the deepest point (negative when apart) and the normal impulse, N·s.
    pub fn touching(&self, body: BodyHandle) -> Vec<(BodyHandle, Vec3, f32, f32)> {
        self.manifolds
            .iter()
            .filter(|m| m.a == body || m.b == body)
            .map(|m| {
                let (other, normal) = if m.a == body { (m.b, m.normal) } else { (m.a, -m.normal) };
                let overlap = m.points.iter().map(|p| -p.separation).fold(f32::MIN, f32::max);
                (other, normal, overlap, m.points.iter().map(|p| p.total_impulse).sum())
            })
            .collect()
    }

    /// Joints that snapped or lost a body since the last call.
    pub fn take_broken_joints(&mut self) -> Vec<BrokenJoint> {
        std::mem::take(&mut self.broken)
    }

    pub fn apply_impulse(&mut self, handle: BodyHandle, impulse: Vec3, point: Vec3) {
        self.apply_impulses([(handle, impulse, point)]);
    }

    /// Gives each body its impulse at its point, as `apply_impulse` does one, with the top of each building struck worked
    /// out once: a blast pushes everything in its reach, which can be thousands of a house's units, and finding the
    /// house's top goes through every one of them.
    pub fn apply_impulses(&mut self, pushes: impl IntoIterator<Item = (BodyHandle, Vec3, Vec3)>) {
        let mut tops: HashMap<GroupHandle, f32> = HashMap::default();
        for (handle, impulse, point) in pushes {
            // one unit of a sleeping wall or frame struck too lightly to start it out of its place or to shift the
            // whole: nothing happens that anyone could see, and the building is left asleep. Nothing shifts one standing
            // on its footing, and a unit struck harder than it's held with is let go of it alone (see `merge_groups`)
            if let Some(body) = self.bodies.get(handle).filter(|b| b.sleeping) {
                let bonded = self.group_of(handle).and_then(|g| Some((g, self.groups.get(g)?))).filter(|(_, g)| g.bonded);
                if let Some((handle_of_group, group)) = bonded {
                    let pushed = impulse.length();
                    // nothing an impulse does moves a unit or changes what's in a group, so its top stays put
                    let top = *tops.entry(handle_of_group).or_insert_with(|| self.top_of(group));
                    let held = 0.5 * pushed * pushed * body.inv_mass() <= self.grip(handle, body, top);
                    if held && (group.anchored || pushed < group.mass * SLEEP_SPEED) {
                        continue;
                    }
                }
            }
            if let Some(body) = self.bodies.get_mut(handle) {
                body.apply_impulse(impulse, point);
                self.stirred.push(handle);
            }
        }
    }

    /// Refreshes ray queries before the first step of a frame, including newly placed bodies.
    pub fn refresh_rays(&mut self) {
        let active = self.sync_resting();
        self.active_bvh = Bvh::build(active.into_iter().map(|h| (h, self.bodies.get(h).unwrap().aabb())));
        self.moved_bodies.clear();
    }

    /// From now on it's one more of the bodies that are kept track of one by one.
    fn forget_laid(&mut self, handle: BodyHandle) {
        if let Some(laid) = self.laid.get_mut(handle.index()) {
            *laid = false;
        }
    }

    fn sync_resting(&mut self) -> Vec<BodyHandle> {
        // A body at rest handed out by `body_mut` and moved since isn't where the resting tree and the solver have it,
        // and it's put in again.
        for (handle, position, rotation, bounds) in std::mem::take(&mut self.handed_out) {
            if self.bodies.get(handle).is_some_and(|b| b.position != position || b.rotation != rotation || b.aabb() != bounds) && self.in_resting_bvh.get(handle.index()) == Some(&true) {
                self.bvh.forget(handle, bounds);
                self.in_resting_bvh[handle.index()] = false;
                self.forget_laid(handle);
                self.woken_in_bvh += 1;
            }
        }
        let slots = self.bodies.slot_count();
        if self.in_resting_bvh.len() < slots {
            self.in_resting_bvh.resize(slots, false);
        }
        if self.solver_buf.len() < slots {
            self.solver_buf.resize(slots, SolverBody::default());
        }
        let mut active = Vec::new();
        let mut resting = Vec::new();
        for (h, b) in self.bodies.iter() {
            let act = Self::is_active(b);
            if act {
                active.push(h);
            }
            if (!act) != self.in_resting_bvh[h.index()] {
                self.in_resting_bvh[h.index()] = !act;
                if act {
                    self.woken_in_bvh += 1;
                    if let Some(laid) = self.laid.get_mut(h.index()) {
                        *laid = false;
                    }
                } else {
                    resting.push(h);
                }
            }
        }
        // What's just come to rest or been put there is put beside the tree, and what's just woken or gone left in it to be
        // passed over: settling rubble and whatever's being shot to bits change that every step, and rebuilding it takes a
        // couple of milliseconds in a town (measured, 24,000 bodies), and four or five on a busy PC.
        if self.bvh.inserted() + resting.len() + self.woken_in_bvh <= OUTSIDE_BVH {
            let any = !resting.is_empty() || self.resting_dirty;
            for h in resting {
                let b = self.bodies.get(h).unwrap();
                self.solver_buf[h.index()] = SolverBody { position: b.position, rotation: b.rotation, inv_inertia: glam::Mat3::ZERO, ..SolverBody::default() };
                self.bvh.insert(h, b.aabb());
            }
            if any {
                self.bvh.arrange();
            }
        } else {
            self.in_resting_bvh.fill(false);
            let mut rest_boxes = Vec::new();
            for (h, b) in self.bodies.iter() {
                if !Self::is_active(b) {
                    self.in_resting_bvh[h.index()] = true;
                    self.solver_buf[h.index()] = SolverBody {
                        position: b.position,
                        rotation: b.rotation,
                        inv_inertia: glam::Mat3::ZERO,
                        ..SolverBody::default()
                    };
                    if self.laid.get(h.index()) != Some(&true) {
                        rest_boxes.push((h, b.aabb()));
                    }
                }
            }
            self.bvh.rebuild(rest_boxes.into_iter());
            self.woken_in_bvh = 0;
        }
        self.resting_dirty = false;
        active
    }

    fn age_settling_joints(&mut self, dt: f32) {
        let settling = std::mem::take(&mut self.settling_joints);
        for jh in settling {
            if let Some(j) = self.joints.get_mut(jh) {
                j.age += dt;
                if j.age <= SETTLE_TIME {
                    self.settling_joints.push(jh);
                }
            }
        }
    }

    fn weld_group_masses(&self, active: &[BodyHandle]) -> Option<HashMap<usize, f32>> {
        let has_weld = active.iter().any(|&h| {
            self.adj.get(h.index()).is_some_and(|list| {
                list.iter().any(|&jh| {
                    self.joints.get(jh).is_some_and(|j| {
                        matches!(j.kind, JointKind::Weld)
                            && self.bodies.get(j.a).is_some_and(|b| b.is_dynamic())
                            && self.bodies.get(j.b).is_some_and(|b| b.is_dynamic())
                    })
                })
            })
        });
        if !has_weld {
            return None;
        }
        let mut group_mass = HashMap::default();
        let mut stack = Vec::new();
        let mut comp = Vec::new();
        for &seed in active {
            let si = seed.index();
            if group_mass.contains_key(&si) || !self.bodies.get(seed).is_some_and(|b| b.is_dynamic()) {
                continue;
            }
            comp.clear();
            stack.push(seed);
            group_mass.insert(si, 0.0);
            let mut total = 0.0f32;
            while let Some(u) = stack.pop() {
                let Some(bu) = self.bodies.get(u) else { continue };
                if !bu.is_dynamic() || bu.inv_mass <= 0.0 {
                    continue;
                }
                total += 1.0 / bu.inv_mass;
                comp.push(u.index());
                if let Some(list) = self.adj.get(u.index()) {
                    for &jh in list {
                        if let Some(j) = self.joints.get(jh) {
                            if !matches!(j.kind, JointKind::Weld) {
                                continue;
                            }
                            let v = if j.a == u { j.b } else { j.a };
                            if !group_mass.contains_key(&v.index()) && self.bodies.get(v).is_some_and(|bv| bv.is_dynamic()) {
                                group_mass.insert(v.index(), 0.0);
                                stack.push(v);
                            }
                        }
                    }
                }
            }
            for idx in &comp {
                group_mass.insert(*idx, total);
            }
        }
        Some(group_mass)
    }

    pub fn step(&mut self, dt: f32) {
        self.step_with(dt, &mut |_| {});
    }

    /// Steps the world, letting `each` push on the bodies at the start of every substep.
    pub fn step_with(&mut self, dt: f32, each: &mut dyn FnMut(&mut Substep)) {
        if dt <= 0.0 {
            return;
        }
        let started = std::time::Instant::now();
        let mut lap = started;
        let mut took = move || {
            let now = std::time::Instant::now();
            let took = (now - lap).as_secs_f32();
            lap = now;
            took
        };
        self.events.clear();
        self.came_from.clear();
        self.rebond();
        let awake: Vec<BodyHandle> = self.bodies.iter().filter(|(_, b)| b.is_dynamic() && !b.sleeping).map(|(h, _)| h).collect();
        self.wake_joint_partners(&awake);
        self.drop_cut_loose();
        let mut active = self.sync_resting();
        self.times.steps += 1;
        self.times.waking += took();
        if active.is_empty() && self.soft_bodies.is_empty() {
            self.manifolds.clear();
            // or whatever wakes next is taken to be touching as it was, with no contact to show for
            // it, and drops until it has moved enough to be looked at again
            self.met.clear();
            self.awake.clear();
            self.active_bvh.clear();
            self.moved_bodies.clear();
            self.stirred.clear();
            self.age_settling_joints(dt);
            return;
        }
        self.apply_air_drag(&active, dt);
        let merged = loop {
            self.released_contacts = false;
            self.update_contacts(dt, &mut active);
            let mut merged = self.merge_groups(&mut active);
            self.unbind_struck(&mut merged, &mut active, dt);
            if !self.released_contacts {
                break merged;
            }
            // A struck car gets its wheel contacts back before this step's joints are solved.
        };
        let seats: HashMap<u32, Seat> = merged.iter().flat_map(|m| m.seats.iter().copied()).collect();
        self.times.contacts += took();
        self.times.awake += active.len() as u64;
        self.times.manifolds += self.manifolds.len() as u64;

        let h = dt / SUBSTEPS as f32;
        let inv_h = 1.0 / h;
        let contact_hertz = 30.0_f32.min(0.25 * inv_h);
        let joint_soft = Softness::new(2.0 * contact_hertz, 2.0, h);
        let bearing_soft = Softness::new(110.0_f32.min(0.5 * inv_h), 2.0, h);

        let mut active_indices = Vec::with_capacity(active.len());
        let mut joint_handles = Vec::new();
        for &hb in &active {
            let Some(b) = self.bodies.get(hb) else { continue };
            let simulated = b.kind == BodyKind::Dynamic && !b.sleeping;
            let idx = hb.index();
            self.came_from.push((hb, b.position, b.rotation));
            self.solver_buf[idx] = SolverBody {
                v: b.linear_velocity,
                w: b.angular_velocity,
                position: b.position,
                rotation: b.rotation,
                inv_mass: if simulated { b.inv_mass } else { 0.0 },
                inv_inertia: if simulated { b.world_inv_inertia() } else { glam::Mat3::ZERO },
                gravity: self.gravity * b.gravity_scale,
                force: b.force,
                torque: b.torque,
                linear_damping: b.linear_damping,
                angular_damping: b.angular_damping,
                contact_hertz: b.contact_hertz,
                moves: simulated || b.kind == BodyKind::Kinematic,
            };
            if seats.get(&(idx as u32)).is_none_or(|seat| seat.slot as usize == idx) {
                active_indices.push(idx);
            }
            if let Some(list) = self.adj.get(idx) {
                joint_handles.extend_from_slice(list);
            }
        }
        for m in &merged {
            self.solver_buf[m.seats[0].1.slot as usize] = m.whole;
        }
        if !seats.is_empty() {
            for m in &mut self.manifolds {
                for (side, h) in [m.a, m.b].into_iter().enumerate() {
                    if let Some(seat) = seats.get(&(h.index() as u32)) {
                        m.seat(side, seat);
                    }
                }
            }
        }
        // what a contact pushed with last step held up the mass behind it then. A stone just let go from its house,
        // or just woken from under one, where it stood as still as rock, would be warm-started with its share of the
        // whole house's weight and flung, with nothing yet pushing back from below: it keeps only its own share
        self.solved_mass.resize(self.solver_buf.len(), f32::INFINITY);
        for m in &mut self.manifolds {
            let kept = [m.a, m.b].iter().filter(|&&h| self.bodies.get(h).is_some_and(|b| b.is_dynamic() && !b.sleeping)).map(|&h| {
                let (was, now) = (self.solved_mass[h.index()], Self::solved_as(&self.bodies, &self.solver_buf, &seats, h));
                if was > now { now / was } else { 1.0 }
            }).fold(1.0, f32::min);
            if kept < 1.0 {
                for p in m.points.iter_mut() {
                    p.normal_impulse *= kept;
                    p.tangent_impulse = p.tangent_impulse.map(|t| t * kept);
                }
            }
        }
        joint_handles.sort_unstable_by_key(|h| h.index());
        joint_handles.dedup();
        if !seats.is_empty() {
            // nothing between two bodies of a group has anything to do
            let slot = |h: Handle| seats.get(&(h.index() as u32)).map(|s| s.slot);
            joint_handles.retain(|&h| self.joints.get(h).is_none_or(|j| slot(j.a).is_none() || slot(j.a) != slot(j.b)));
        }

        let contact_batches = solver::batches(&mut self.manifolds, &mut self.spare, &self.solver_buf);
        let bodies = Bodies::new(&mut self.solver_buf);
        if self.manifolds.len() < FEW_CONTACTS {
            self.manifolds.iter_mut().for_each(|m| m.prepare(&bodies));
        } else {
            self.manifolds.par_iter_mut().with_min_len(64).for_each(|m| m.prepare(&bodies));
        }

        // Fragments welded into a single cracked body share their total mass against external contacts
        // so splitting a loaded base stone doesn't soften its ground bearing 5x.
        let weld_masses = self.weld_group_masses(&active);
        let base_contact_soft = Softness::new(contact_hertz, 10.0, h);
        let manifold_soft: Vec<Softness> = self
            .manifolds
            .iter()
            .map(|m| {
                let Some(ref gm) = weld_masses else {
                    return base_contact_soft;
                };
                let (ia, ib) = m.indices();
                let raw_inv = self.solver_buf[ia].inv_mass + self.solver_buf[ib].inv_mass;
                let inv_wa = if self.solver_buf[ia].inv_mass > 0.0 {
                    gm.get(&ia).map_or(self.solver_buf[ia].inv_mass, |&mass| 1.0 / mass)
                } else {
                    0.0
                };
                let inv_wb = if self.solver_buf[ib].inv_mass > 0.0 {
                    gm.get(&ib).map_or(self.solver_buf[ib].inv_mass, |&mass| 1.0 / mass)
                } else {
                    0.0
                };
                let group_inv = inv_wa + inv_wb;
                let scale = if group_inv > 0.0 { (raw_inv / group_inv).max(1.0).sqrt() } else { 1.0 };
                Softness::new((contact_hertz * scale).min(0.25 * inv_h), 10.0, h)
            })
            .collect();

        let manifold_of: HashMap<(Handle, Handle), usize> =
            self.manifolds.iter().enumerate().map(|(i, m)| (pair_key(m.a, m.b), i)).collect();

        // joints between two resting bodies are left alone, keeping the forces they settled at for
        // when the bodies wake
        let bias_passes = if self.joints.is_empty() { 2 } else { 3 };
        let bodies = &mut self.solver_buf;
        let mut joints: Vec<(JointHandle, &mut Joint)> = self.joints.get_many_mut(&joint_handles);
        for (_, j) in &mut joints {
            j.slots = [j.a.index() as u32, j.b.index() as u32];
            for (side, h) in [j.a, j.b].into_iter().enumerate() {
                if let Some(seat) = seats.get(&(h.index() as u32)) {
                    j.seat(side, seat);
                }
            }
        }
        let joint_batches = solver::joint_batches(&mut joints, bodies.len());
        let joint_manifold: Vec<Option<(usize, f32)>> = joints
            .iter()
            .map(|(_, j)| {
                manifold_of.get(&pair_key(j.a, j.b)).map(|&mi| {
                    let sign = if self.manifolds[mi].a == j.a { 1.0 } else { -1.0 };
                    (mi, sign)
                })
            })
            .collect();
        let contact_pressing = |jm: Option<(usize, f32)>, j: &Joint, bodies: &Bodies, manifolds: &[Manifold]| -> f32 {
            match (jm, j.bearing_normal(bodies[j.indices().0].rotation)) {
                (Some((mi, sign)), Some(n)) => (manifolds[mi].normal_impulse_vec() * sign * inv_h).dot(n).max(0.0),
                _ => 0.0,
            }
        };
        // checked every substep, since a sharp blow is soaked up within the first one and would
        // look like nothing by the end of the step
        let mut overloaded = vec![false; joints.len()];
        let mut bending = Vec::new();
        let mut stressed_sleepers = Vec::new();
        let (setup, joints_solved) = (took(), joints.len() as u64);
        let shares = solver::shares(&self.manifolds, &joints, bodies);
        #[cfg(test)]
        let shares = shares.filter(|_| !self.in_batches);
        let largest = match &shares {
            Some(shares) if shares.len() == 1 => 0,
            Some(_) => self.manifolds.len() + joints.len(),
            None => contact_batches.iter().chain(&joint_batches).map(|batch| batch.len()).max().unwrap_or(0),
        };
        solver::Helpers::with(largest, |helpers| {
            for _ in 0..SUBSTEPS {
                each(&mut Substep { bodies: &mut bodies[..], seats: &seats, dt: h });
                solver::integrate_velocities(bodies, &active_indices, h);
                if let Some(shares) = &shares {
                    // every joint and contact is in one share, so whoever's solving that has it to themselves
                    let (contacts, held) = (Parted::new(&mut self.manifolds), Parted::new(&mut joints));
                    let pressing = |i: usize, j: &Joint, moving: &Bodies| match joint_manifold[i] {
                        // it's between the same two bodies, so it's in the same share
                        Some((mi, sign)) => j.bearing_normal(moving[j.indices().0].rotation).map_or(0.0, |n| (unsafe { contacts.at(mi) }.normal_impulse_vec() * sign * inv_h).dot(n).max(0.0)),
                        None => 0.0,
                    };
                    let moving = Bodies::new(bodies);
                    helpers.share(shares.len(), &|k| {
                        let Share { contacts: on, joints } = &shares[k];
                        joints.iter().for_each(|&i| unsafe { held.at(i as usize) }.1.warm_start(&moving));
                        on.iter().for_each(|&i| unsafe { contacts.at(i as usize) }.warm_start(&moving));
                        for pass in 0..bias_passes {
                            for &i in joints {
                                let j = &mut *unsafe { held.at(i as usize) }.1;
                                let cp = pressing(i as usize, j, &moving);
                                j.solve(&moving, joint_soft, bearing_soft, inv_h, true, cp);
                            }
                            for &i in on {
                                let m = unsafe { contacts.at(i as usize) };
                                if pass == 0 || !m.loose {
                                    m.solve(&moving, manifold_soft[i as usize], inv_h, true);
                                }
                            }
                        }
                    });
                    solver::integrate_positions(bodies, &active_indices, h);
                    let moving = Bodies::new(bodies);
                    helpers.share(shares.len(), &|k| {
                        let Share { contacts: on, joints } = &shares[k];
                        for &i in joints {
                            let j = &mut *unsafe { held.at(i as usize) }.1;
                            let cp = pressing(i as usize, j, &moving);
                            j.solve(&moving, joint_soft, bearing_soft, inv_h, false, cp);
                        }
                        for &i in on {
                            let m = unsafe { contacts.at(i as usize) };
                            m.solve(&moving, manifold_soft[i as usize], inv_h, false);
                            m.points.iter_mut().for_each(|p| p.total_impulse += p.normal_impulse);
                        }
                    });
                } else {
                    let moving = Bodies::new(bodies);
                    solver::solve_batches(helpers, &mut joints, &joint_batches, |_, (_, j)| j.warm_start(&moving));
                    solver::solve_batches(helpers, &mut self.manifolds, &contact_batches, |_, m| m.warm_start(&moving));
                    for pass in 0..bias_passes {
                        solver::solve_batches(helpers, &mut joints, &joint_batches, |i, (_, j)| {
                            let cp = contact_pressing(joint_manifold[i], j, &moving, &self.manifolds);
                            j.solve(&moving, joint_soft, bearing_soft, inv_h, true, cp);
                        });
                        // rubble lying on rubble is most of the contacts there are and can do with one pass
                        solver::solve_batches(helpers, &mut self.manifolds, &contact_batches, |i, m| {
                            if pass == 0 || !m.loose {
                                m.solve(&moving, manifold_soft[i], inv_h, true);
                            }
                        });
                    }
                    solver::integrate_positions(bodies, &active_indices, h);
                    let moving = Bodies::new(bodies);
                    solver::solve_batches(helpers, &mut joints, &joint_batches, |i, (_, j)| {
                        let cp = contact_pressing(joint_manifold[i], j, &moving, &self.manifolds);
                        j.solve(&moving, joint_soft, bearing_soft, inv_h, false, cp);
                    });
                    solver::solve_batches(helpers, &mut self.manifolds, &contact_batches, |i, m| {
                        m.solve(&moving, manifold_soft[i], inv_h, false);
                        for p in m.points.iter_mut() {
                            p.total_impulse += p.normal_impulse;
                        }
                    });
                }
                let moving = Bodies::new(bodies);
                for (((_, j), over), &jm) in joints.iter_mut().zip(&mut overloaded).zip(&joint_manifold) {
                    let (a, b) = (&moving[j.indices().0], &moving[j.indices().1]);
                    let cp = contact_pressing(jm, j, &moving, &self.manifolds);
                    let ratio = j.load_ratio(inv_h, a, b, cp);
                    // Wake sleeping neighbors carrying heavy stress so structures yield gradually
                    // rather than tearing cleanly along the sleeping boundary.
                    if ratio > 0.85 && a.moves != b.moves {
                        stressed_sleepers.push(if a.moves { (j.b, j.a) } else { (j.a, j.b) });
                    }
                    if j.age > SETTLE_TIME {
                        j.crush(inv_h, a, b);
                        let bent = j.bent;
                        *over |= j.gives_way(ratio, h) || j.yield_plastic(inv_h, a, b);
                        if j.bent > bent {
                            bending.extend([j.a, j.b]);
                        }
                    }
                }
            }
        });
        let solve = took();
        for m in &mut self.manifolds {
            m.apply_restitution(&Bodies::new(bodies));
        }

        for (_, j) in &mut joints {
            for (side, h) in [j.a, j.b].into_iter().enumerate() {
                if let Some(seat) = seats.get(&(h.index() as u32)) {
                    j.seat(side, &seat.back());
                }
            }
        }
        let snapped: Vec<JointHandle> = joints.iter().zip(&overloaded).filter(|(_, &over)| over).map(|((h, _), _)| *h).collect();
        drop(joints);
        self.age_settling_joints(dt);
        for h in snapped {
            if let Some(joint) = self.remove_joint(h) {
                // a sleeping neighbor has just lost what held it, unless it's a unit of a building, which the rest of the
                // building holds (see `held_in_place`)
                for side in [joint.a, joint.b] {
                    if self.held_in_place(side) {
                        continue;
                    }
                    if let Some(b) = self.bodies.get_mut(side) {
                        b.wake();
                    }
                }
                self.broken.push(joint.broken(h));
            }
        }

        let crushed = self.spread_groups(&merged, &seats, dt);
        self.write_back(&active, dt);
        for group in crushed {
            self.unbind(group);
        }
        for (h, by) in stressed_sleepers {
            // bonded masonry is solved as one stiff piece, so waking a unit of it lets nothing yield and only wakes the
            // whole building: the joint is worked against it as it stands, and gives way if it has to
            if self.bodies.get(h).zip(self.bodies.get(by)).is_some_and(|(b, other)| b.sleeping && !self.disturbs(h, b, other)) {
                continue;
            }
            if let Some(b) = self.bodies.get_mut(h) {
                if b.is_dynamic() {
                    b.wake();
                    b.sleep_time = 0.0;
                }
            }
        }
        // a weld giving way slowly can look like rest, but it has to keep being solved
        for h in bending {
            if let Some(b) = self.bodies.get_mut(h) {
                b.sleep_time = 0.0;
            }
        }
        self.sleep_islands(&active);
        self.bind_settled(&active);
        for &h in &active {
            let asleep = self.bodies.get(h).is_none_or(|b| b.sleeping);
            self.solved_mass[h.index()] = if asleep { f32::INFINITY } else { Self::solved_as(&self.bodies, &self.solver_buf, &seats, h) };
        }
        collect_events(&self.bodies, &self.solver_buf, &self.manifolds, self.event_threshold, dt, &mut self.events);
        if !self.soft_bodies.is_empty() {
            let share = self.group_share();
            let mut softs: Vec<&mut SoftBody> = self.soft_bodies.iter_mut().map(|(_, soft)| soft).collect();
            soft::step(&mut softs, dt, self.gravity, &mut self.bodies, &share);
        }
        self.awake = self.sync_resting();
        self.active_bvh = Bvh::build(self.awake.iter().filter_map(|&h| self.bodies.get(h).map(|b| (h, b.aabb()))));
        self.moved_bodies.clear();
        self.stirred.clear();
        self.times.setup += setup;
        self.times.solve += solve;
        self.times.joints += joints_solved;
        self.times.after += took();
    }

    /// Quadratic air drag, ½ρ·Cd·A·v², on everything awake and moving fast enough to feel it. A
    /// hull's area facing the airflow is half the sum of its face areas times how squarely they
    /// face it, which is exact for a convex shape, so a shard falling flat catches far more air
    /// than one slicing edge-on. Drag acts at the middle of the faces taking the air, which makes
    /// plates and slates tumble and flutter the way they do. A hull turning fast enough to feel it
    /// is slowed by the air its faces sweep through as well (see `spin_drag`).
    fn apply_air_drag(&mut self, active: &[BodyHandle], dt: f32) {
        if self.air_density <= 0.0 {
            return;
        }
        // Each body's drag comes from it alone, so it can be worked out on every core and given after: what a hull shows
        // the air goes round all its faces, and after a blast there are a thousand pieces flying. What isn't pushed on
        // through a point is taken off whole.
        enum Drag {
            At(Vec3, Vec3),
            Off(Vec3),
        }
        let this = &*self;
        let drag_of = |&h: &BodyHandle| {
            let body = this.bodies.get(h)?;
            // a group is streamlined as a whole, which its parts don't know about
            if !body.is_dynamic() || body.sleeping || this.group_of.contains_key(&(h.index() as u32)) {
                return None;
            }
            let turning = (body.angular_velocity.length() * body.reach() >= 0.5).then(|| spin_drag(body, this.air_density, dt));
            let speed = body.linear_velocity.length();
            if speed < 0.5 {
                return Some((h, turning, None));
            }
            let flow = body.linear_velocity / speed;
            let pressure = 0.5 * this.air_density * speed * speed;
            let drag = match &body.shape {
                // a smooth sphere's drag coefficient is about 0.47
                Shape::Sphere { radius } => Some(Drag::Off(flow * pressure * 0.47 * std::f32::consts::PI * radius * radius)),
                Shape::Hull(_) => {
                    let (area, center) = body.area_facing(flow);
                    // blunt, flat-faced pieces sit around 1.1
                    (area > 0.0).then(|| Drag::At(-flow * pressure * 1.1 * area, body.to_world(center)))
                }
                Shape::Plane => None,
            };
            Some((h, turning, drag))
        };
        // a body's drag is about half a microsecond, so a thousand take less than waiting for the last of several cores does, which
        // on a busy PC was 5 ms of a frame after a blast
        let drags: Vec<(BodyHandle, Option<Vec3>, Option<Drag>)> = if active.len() < 1024 {
            active.iter().filter_map(drag_of).collect()
        } else {
            active.par_iter().with_min_len(64).filter_map(drag_of).collect()
        };
        for (h, turning, drag) in drags {
            let body = self.bodies.get_mut(h).unwrap();
            if let Some(torque) = turning {
                body.apply_torque(torque);
            }
            match drag {
                Some(Drag::At(force, at)) => body.apply_force_at(force, at),
                Some(Drag::Off(force)) => body.force -= force,
                None => {}
            }
        }
    }

    /// Each body slot's group of dynamic bodies held together by joints, as the group's root slot.
    /// Static bodies don't link groups, or everything fixed to the same footing would be one.
    /// `through_mortar` says whether bearing joints count.
    fn joint_islands(&self, through_mortar: bool) -> Vec<usize> {
        let mut group: Vec<usize> = (0..self.bodies.slot_count()).collect();
        let dynamic = |h| self.bodies.get(h).is_some_and(|b: &Body| b.is_dynamic());
        for (_, j) in self.joints.iter() {
            if dynamic(j.a) && dynamic(j.b) && (through_mortar || !j.has_bearing()) {
                let (a, b) = (root(&mut group, j.a.index()), root(&mut group, j.b.index()));
                group[a] = b;
            }
        }
        (0..group.len()).map(|i| root(&mut group, i)).collect()
    }

    /// A jointed body, like a ragdoll, wakes as a whole as soon as any part of it is moving.
    /// Masonry doesn't: a sleeping stone stays put and holds its moving neighbors like solid
    /// rock, until something reaches it or the mortar holding it gives way. That keeps walls
    /// still, and means the solver only ever works on the part of a building that's been hit.
    /// Whether `other`, moving against sleeping `body` or pulling at it through a joint, could shift it or knock
    /// anything off it. Bonded masonry and framing is one stiff piece of many tonnes: somebody walking into a wall,
    /// a door swung on its frame or a chip bouncing off it leaves the building asleep. It takes the momentum to get
    /// the whole of it moving at the speed things rest under, or a blow that can cut a unit loose (see `unbind_struck`):
    /// at a blow's speed, with more than a blow's energy. Anything less leaves every bond whole and the building put.
    /// One standing on its footing isn't moved whole by anything: a blow on it cuts out what it can and wakes only
    /// that, and the rest stays asleep (see `unbind_struck`).
    fn disturbs(&self, handle: BodyHandle, body: &Body, other: &Body) -> bool {
        let Some(group) = self.group_of(handle).and_then(|g| self.groups.get(g)).filter(|g| g.bonded) else { return true };
        if !other.is_dynamic() {
            return true;
        }
        if group.anchored {
            return false;
        }
        let speed = (other.linear_velocity - body.linear_velocity).length();
        other.mass() * speed > group.mass * SLEEP_SPEED || speed > BLOW_SPEED && 0.5 * other.mass() * speed * speed > group.blow
    }

    /// What's joined to something awake is woken, given everything that's `awake`.
    fn wake_joint_partners(&mut self, awake: &[BodyHandle]) {
        let mut queue: Vec<BodyHandle> = awake.iter().copied().filter(|&h| self.bodies.get(h).is_some_and(|b| b.is_dynamic() && !b.sleeping)).collect();
        if queue.is_empty() {
            return;
        }
        let mut to_wake = Vec::new();
        let mut seen: HashSet<BodyHandle> = queue.iter().copied().collect();
        while let Some(u) = queue.pop() {
            let Some(list) = self.adj.get(u.index()) else { continue };
            for &jh in list {
                let Some(j) = self.joints.get(jh) else { continue };
                if j.has_bearing() {
                    continue;
                }
                let v = if j.a == u { j.b } else { j.a };
                if !seen.insert(v) {
                    continue;
                }
                if let Some(bv) = self.bodies.get(v) {
                    if bv.is_dynamic() {
                        if bv.sleeping {
                            if !self.bodies.get(u).is_some_and(|bu| self.disturbs(v, bv, bu)) {
                                continue;
                            }
                            to_wake.push(v);
                        }
                        queue.push(v);
                    }
                }
            }
        }
        if !to_wake.is_empty() {
            for h in to_wake {
                if let Some(b) = self.bodies.get_mut(h) {
                    b.wake();
                }
            }
        }
    }

    /// A sleeping body holds still like rock, so a piece of wall that has lost every joint tying it,
    /// however indirectly, to something fixed would hang in the air. Once that happens the whole
    /// piece wakes and falls, and any sleeping masonry stacked above a lost support wakes to carry
    /// its true weight.
    fn drop_cut_loose(&mut self) {
        if self.loosened.is_empty() && self.undermined.is_empty() {
            return;
        }
        if !self.loosened.is_empty() {
            // what's joined to each body a joint let go of is followed out only until something fixed is found holding
            // it, which in a building is soon, rather than working out what's joined to what over the whole town: after
            // a blow that was most of a step, and every joint that goes starts it again
            let mut held: HashSet<BodyHandle> = HashSet::default();
            let mut cut: HashSet<BodyHandle> = HashSet::default();
            for start in std::mem::take(&mut self.loosened) {
                if held.contains(&start) || cut.contains(&start) || !self.bodies.get(start).is_some_and(|b| b.is_dynamic()) {
                    continue;
                }
                let (mut island, mut next, mut fixed) = (vec![start], 0, false);
                let mut seen: HashSet<BodyHandle> = HashSet::from_iter([start]);
                'out: while next < island.len() {
                    let u = island[next];
                    next += 1;
                    for &jh in self.adj.get(u.index()).map_or(&[][..], |l| l) {
                        let Some(j) = self.joints.get(jh) else { continue };
                        let other = if j.a == u { j.b } else { j.a };
                        let Some(body) = self.bodies.get(other) else { continue };
                        if !body.is_dynamic() || held.contains(&other) {
                            fixed = true;
                            break 'out;
                        }
                        if seen.insert(other) {
                            island.push(other);
                        }
                    }
                }
                if fixed {
                    held.extend(island);
                } else {
                    cut.extend(island);
                }
            }
            for h in cut {
                if let Some(b) = self.bodies.get_mut(h).filter(|b| b.sleeping) {
                    b.wake();
                    b.sleep_time = 0.0;
                }
            }
        }
        if !self.undermined.is_empty() {
            let lost = std::mem::take(&mut self.undermined);
            self.drop_unbedded(lost.iter().filter_map(|h| h.bed.as_ref()).collect());
            // what was put there after a support went was never stood on it: a building that takes the place of its
            // stand-in isn't to be shaken awake by the stand-in going
            let since = lost.iter().map(|h| h.at).min().unwrap_or(u64::MAX);
            let holes: Vec<_> = lost.into_iter().map(|h| h.bounds).collect();
            let within = |p: Vec3, (lo, hi): (Vec3, Vec3)| p.y > hi.y - 0.01 && p.x >= lo.x - 0.02 && p.x <= hi.x + 0.02 && p.z >= lo.z - 0.02 && p.z <= hi.z + 0.02;
            let stands_on = |(lo, hi): (Vec3, Vec3), (under_lo, under_hi): (Vec3, Vec3)| {
                (lo.y - under_hi.y).abs() < BEDDED
                    && lo.x < under_hi.x
                    && hi.x > under_lo.x
                    && lo.z < under_hi.z
                    && hi.z > under_lo.z
            };
            // what stands on a hole, and on that, is found by its box however many holes there are: going through every
            // body in the town and then every hole for each took 80 ms when 1,400 bits of grit were cleared at once.
            // What's been moved since the trees were built, or made since, isn't where they have it, if it's in them at
            // all: its boxes as they are now are worked out once, not for every support, as a blow that breaks a few
            // hundred pieces off leaves a few hundred supports and a few hundred pieces
            let fresh = [std::mem::take(&mut self.bvh.unindexed), std::mem::take(&mut self.active_bvh.unindexed)];
            let loose: Vec<(BodyHandle, (Vec3, Vec3))> =
                self.moved_bodies.iter().chain(fresh.iter().flatten()).filter_map(|&h| Some((h, self.bodies.get(h)?.aabb()))).collect();
            let mut above = Vec::new();
            let mut supports = holes.clone();
            let mut seen = HashSet::default();
            while let Some(support @ (lo, hi)) = supports.pop() {
                let mut gather = |h| {
                    if seen.contains(&h) {
                        return;
                    }
                    let Some(b) = self.bodies.get(h).filter(|b| b.is_dynamic() && self.born_at[h.index()] <= since) else { return };
                    let bounds = b.aabb();
                    if stands_on(bounds, support) {
                        seen.insert(h);
                        above.push((h, b.position, bounds));
                        supports.push(bounds);
                    }
                };
                let (min, max) = (Vec3::new(lo.x, hi.y - BEDDED, lo.z), hi + Vec3::Y * BEDDED);
                self.query_aabb(min, max, &mut gather);
                // anything standing on the support reaches into the slab over it
                loose.iter().filter(|(_, (low, high))| low.cmple(max).all() && high.cmpge(min).all()).for_each(|&(h, _)| gather(h));
            }
            [self.bvh.unindexed, self.active_bvh.unindexed] = fresh;
            above.sort_unstable_by(|a, b| a.2.0.y.total_cmp(&b.2.0.y).then_with(|| a.0.index().cmp(&b.0.index())));
            // up from each hole through whatever stands on it, awake or not: only what was held up by what's gone, not
            // a house's floors because a rug went from under them. Mortared stone bridges a gap, so of that
            // it's only the column over the hole; what's nailed or just stands there all comes into it
            let mut gone: Vec<((Vec3, Vec3), usize, Option<BodyHandle>)> = holes.iter().zip(0..).map(|(&hole, i)| (hole, i, None)).collect();
            for (h, at, (lo, hi)) in above {
                let stood_on = gone.iter().find(|&&((under_lo, under_hi), hole, under)| {
                    let mortared = || {
                        let list = self.adj.get(h.index()).map_or(&[][..], |l| l);
                        under.is_some_and(|u| list.iter().filter_map(|&j| self.joints.get(j)).any(|j| (j.a == u || j.b == u) && j.break_gap.is_finite()))
                    };
                    stands_on((lo, hi), (under_lo, under_hi)) && (within(at, holes[hole]) || !mortared())
                });
                if let Some(&(_, hole, _)) = stood_on {
                    gone.push(((lo, hi), hole, Some(h)));
                    if self.held_in_place(h) {
                        continue;
                    }
                    if let Some(b) = self.bodies.get_mut(h).filter(|b| b.sleeping) {
                        b.wake();
                    }
                }
            }
        }
    }

    fn drop_unbedded(&mut self, mut beds: Vec<&LostBed>) {
        if self.gravity.y >= 0.0 {
            return;
        }
        let mut falling = HashSet::default();
        while let Some(bed) = beds.pop() {
            let mut opening = vec![bed];
            let mut next = 0;
            while next < opening.len() {
                let (lo, hi) = opening[next].bounds;
                let mut i = 0;
                while i < beds.len() {
                    let (min, max) = beds[i].bounds;
                    let same_wall = bed.turn.dot(beds[i].turn).abs() > 0.9999
                        && lo.z < max.z - 0.001 && hi.z > min.z + 0.001;
                    if same_wall && lo.cmple(max + Vec3::splat(BEDDED)).all() && hi.cmpge(min - Vec3::splat(BEDDED)).all() {
                        opening.push(beds.swap_remove(i));
                    } else {
                        i += 1;
                    }
                }
                next += 1;
            }

            let lip = opening.iter().map(|b| b.bounds.1.y).fold(f32::MIN, f32::max);
            let (lo, hi) = opening.iter().filter(|b| b.bounds.1.y > lip - BEDDED)
                .fold((Vec3::MAX, Vec3::MIN), |(lo, hi), b| (lo.min(b.bounds.0), hi.max(b.bounds.1)));
            let groups: HashSet<_> = opening.iter().flat_map(|b| &b.neighbors).filter_map(|&h| self.group_of(h)).collect();
            // the building of them: a frame bonded in with it hangs on its nails and ties, and stands or falls by them
            let masonry: Vec<BodyHandle> = groups.iter().filter_map(|&g| self.groups.get(g)).flat_map(Group::bodies)
                .filter(|&h| self.bodies.get(h).is_some_and(|b| !b.framing)).collect();
            let units: Vec<_> = masonry.iter().copied()
                .filter_map(|h| {
                    let b = self.bodies.get(h)?;
                    let (min, max) = Self::bed_bounds(b, bed.turn)?;
                    let at = bed.turn * b.position;
                    (min.z < hi.z - 0.001 && max.z > lo.z + 0.001).then_some((h, b, at, min, max))
                }).collect();
            let abutment = |edge: f32, side: f32| {
                let mut down: Vec<_> = units.iter().filter_map(|&(h, _, at, min, max)| {
                    let face = if side < 0.0 { max.x } else { min.x };
                    ((at.x - edge) * side > 0.0 && (face - edge) * side < BEDDED && min.y < lip - BEDDED && max.y >= lip - BEDDED).then_some(h)
                }).collect();
                let mut seen = HashSet::default();
                while let Some(h) = down.pop() {
                    if !seen.insert(h) {
                        continue;
                    }
                    let upper = self.bodies.get(h).unwrap();
                    for &jh in &self.adj[h.index()] {
                        let Some(j) = self.joints.get(jh).filter(|j| j.has_bearing()) else { continue };
                        let other = if j.a == h { j.b } else { j.a };
                        let lower = self.bodies.get(other).unwrap();
                        if lower.framing {
                            continue;
                        }
                        let a = self.bodies.get(j.a).unwrap();
                        let n = if j.a == h { -1.0 } else { 1.0 };
                        if !j.bearing_normal(a.rotation).is_some_and(|normal| normal.y * n > 0.9) {
                            continue;
                        }
                        if !lower.is_dynamic() {
                            return true;
                        }
                        if lower.position.y < upper.position.y && ((bed.turn * lower.position).x - edge) * side >= -0.0001 {
                            down.push(other);
                        }
                    }
                    let (min, max) = upper.aabb();
                    let mut fixed_below = false;
                    self.query_aabb(min - Vec3::Y * 0.004, max, |other| {
                        let b = self.bodies.get(other).unwrap();
                        if !b.is_dynamic() && collide(b, upper, 0.004).is_some_and(|hit| hit.normal.y > 0.9) {
                            fixed_below = true;
                        }
                    });
                    if fixed_below {
                        return true;
                    }
                }
                false
            };
            let (left, right) = (abutment(lo.x, -1.0), abutment(hi.x, 1.0));
            // With its whole footing gone, an unattached panel can fall intact until it hits something.
            let whole = !left && !right
                && units.len() == masonry.len()
                && units.iter().all(|&(h, _, at, min, _)| {
                    min.y >= lip - BEDDED && (lo.x - 0.0001..=hi.x + 0.0001).contains(&at.x)
                        && self.adj[h.index()].iter().filter_map(|&j| self.joints.get(j)).all(|j| {
                            let other = if j.a == h { j.b } else { j.a };
                            self.bodies.get(other).is_some_and(Body::is_dynamic)
                        })
                });
            if whole {
                continue;
            }
            // Compression can rake back into both sides of an opening at 45 degrees. At a free
            // edge only the bed's flexural bond can hold the weight outside the supported column.
            let overhang: Vec<_> = units.iter().filter(|&&(_, _, at, min, _)| {
                let rake = if left && right { (at.y - lip).max(0.0) } else { 0.0 };
                min.y >= lip - BEDDED && at.y > lip && at.x >= lo.x + rake - 0.0001 && at.x <= hi.x - rake + 0.0001
            }).collect();
            if left != right {
                let (edge, side) = if left { (lo.x, 1.0) } else { (hi.x, -1.0) };
                let (mut moment, mut modulus) = (0.0, 0.0);
                for &&(h, body, _, min, max) in &overhang {
                    let reach = ((if left { max.x } else { min.x }) - edge) * side;
                    let width = max.x - min.x;
                    let out = reach.min(width).max(0.0);
                    moment += body.mass() * -self.gravity.y * (out / width) * (reach - out * 0.5);
                    if min.y > lip + BEDDED {
                        continue;
                    }
                    for &jh in &self.adj[h.index()] {
                        let Some(j) = self.joints.get(jh).filter(|j| j.break_gap.is_finite()) else { continue };
                        let other = if j.a == h { j.b } else { j.a };
                        let a = self.bodies.get(j.a).unwrap();
                        if !j.bearing_normal(a.rotation).is_some_and(|n| n.y.abs() > 0.9) {
                            continue;
                        }
                        let Some((under_min, under_max)) = self.bodies.get(other).and_then(|b| Self::bed_bounds(b, bed.turn)) else { continue };
                        if (under_max.y - min.y).abs() >= BEDDED {
                            continue;
                        }
                        let (mut from, mut to) = (min.x.max(under_min.x), max.x.min(under_max.x));
                        if left { to = to.min(edge); } else { from = from.max(edge); }
                        let width = (to - from).max(0.0);
                        let depth = (max.z.min(under_max.z) - min.z.max(under_min.z)).max(0.0);
                        modulus += depth * width * width / 6.0;
                    }
                }
                if moment <= MORTAR_BENDING * modulus {
                    continue;
                }
            }
            falling.extend(overhang.into_iter().map(|&(h, _, _, _, _)| h));
        }

        let mut groups: HashMap<GroupHandle, Vec<BodyHandle>> = HashMap::default();
        let mut falling: Vec<_> = falling.into_iter().collect();
        falling.sort_unstable();
        for h in falling {
            if let Some(group) = self.group_of(h) {
                groups.entry(group).or_default().push(h);
            }
            for j in self.adj[h.index()].clone() {
                if let Some(joint) = self.remove_joint(j) {
                    self.broken.push(joint.broken(j));
                }
            }
            self.lose_mortar(h);
            self.bodies.get_mut(h).unwrap().wake();
        }
        let mut groups: Vec<_> = groups.into_iter().collect();
        groups.sort_unstable_by_key(|&(g, _)| g);
        for (group, free) in groups {
            self.free_members(group, &free);
        }
    }

    /// Per body slot, its mass over the mass of everything jointed to it, or zero if any of that
    /// is jointed to something fixed. What flesh pulling on a bone has to move.
    fn group_share(&self) -> Vec<f32> {
        let islands = self.joint_islands(true);
        let mut mass = vec![0.0; islands.len()];
        let mut anchored = vec![false; islands.len()];
        for (h, b) in self.bodies.iter() {
            if b.is_dynamic() {
                mass[islands[h.index()]] += b.mass();
            }
        }
        let fixed = |h| self.bodies.get(h).is_some_and(|b: &Body| !b.is_dynamic());
        for (_, j) in self.joints.iter() {
            if fixed(j.a) {
                anchored[islands[j.b.index()]] = true;
            }
            if fixed(j.b) {
                anchored[islands[j.a.index()]] = true;
            }
        }
        let mut share = vec![0.0; islands.len()];
        for (h, b) in self.bodies.iter() {
            let island = islands[h.index()];
            if b.is_dynamic() && !anchored[island] {
                share[h.index()] = b.mass() / mass[island];
            }
        }
        share
    }

    /// Bodies held together by joints only go to sleep together, once every one of them has been
    /// resting long enough. Otherwise the first to doze off is woken straight back up by the rest,
    /// and a building never settles. A bonded building rests by itself: the tonnes of it standing on
    /// its footing aren't shifted by a cracked stone or a door hanging on it, and asleep it holds them
    /// as the rock it is. What hangs on one rests only once it does.
    fn sleep_islands(&mut self, active: &[BodyHandle]) {
        let bonded = |h: BodyHandle| self.group_of(h).filter(|&g| self.groups.get(g).is_some_and(|g| g.bonded));
        let mut settled: HashMap<GroupHandle, bool> = HashMap::default();
        let mut seen = HashSet::default();
        let mut to_sleep = Vec::new();
        for &start in active {
            if !seen.insert(start) {
                continue;
            }
            let Some(b0) = self.bodies.get(start) else { continue };
            if !b0.is_dynamic() || b0.sleeping {
                continue;
            }
            let home = bonded(start);
            let mut stack = vec![start];
            // a building sleeps whole, as `merge_groups` wakes it, however its joints run until it's next tied up
            if let Some(group) = home {
                stack.extend(self.groups.get(group).unwrap().bodies().filter(|&h| h != start));
                seen.extend(stack.iter().copied());
            }
            let mut comp = Vec::new();
            let mut ready = true;
            while let Some(u) = stack.pop() {
                let Some(bu) = self.bodies.get(u) else { continue };
                if !bu.is_dynamic() || bu.sleeping {
                    continue;
                }
                if bu.sleep_time <= TIME_TO_SLEEP {
                    ready = false;
                }
                comp.push(u);
                if home.is_some() {
                    continue;
                }
                for &jh in self.adj.get(u.index()).map_or(&[][..], |l| l) {
                    let Some(j) = self.joints.get(jh) else { continue };
                    let v = if j.a == u { j.b } else { j.a };
                    if let Some(group) = bonded(v) {
                        ready &= *settled.entry(group).or_insert_with(|| {
                            self.groups.get(group).unwrap().bodies().filter_map(|h| self.bodies.get(h)).all(|b| b.sleeping || b.sleep_time > TIME_TO_SLEEP)
                        });
                    } else if seen.insert(v) {
                        stack.push(v);
                    }
                }
            }
            if ready && !comp.is_empty() {
                to_sleep.extend(comp);
            }
        }
        if !to_sleep.is_empty() {
            for h in to_sleep {
                if let Some(b) = self.bodies.get_mut(h) {
                    b.sleeping = true;
                    b.linear_velocity = Vec3::ZERO;
                    b.angular_velocity = Vec3::ZERO;
                }
            }
        }
    }

    /// Debris held together by joints, a crate's boards or a cracked stone's pieces, is made one stiff thing again
    /// once the whole of it has slowed to a walk, as a building is while it stands and a car is once it's still (see
    /// `bind`). Light pieces welded to heavy ones, and boards pressed together by the joints holding them, rattle on
    /// their joints for seconds otherwise, at up to a meter a second without going anywhere, and keep everything
    /// joined to them awake. The rattle is let go of with the joints: unless its parts move against each other with
    /// more than it takes to break the weakest of them, as a blow that could break it lets it go again (see
    /// `merge_groups`, `unbind_struck`). Only what's free of everything else, and held together by what a pull can
    /// break: a tool's tang, which bends or snaps but doesn't pull out, is a made thing. People, whose flesh gives,
    /// and what a collision group keeps apart, a car's parts and what's held, are left to their own code.
    fn bind_settled(&mut self, active: &[BodyHandle]) {
        let mut seen: HashSet<BodyHandle> = HashSet::default();
        let mut settled = Vec::new();
        for &start in active {
            if !self.has_joints(start) || !seen.insert(start) {
                continue;
            }
            let (mut island, mut next, mut free, mut weakest) = (vec![start], 0, true, f32::INFINITY);
            while next < island.len() {
                let u = island[next];
                next += 1;
                let Some(body) = self.bodies.get(u) else { continue };
                free &= body.give == 0.0 && body.collision_group == 0 && self.group_of(u).is_none();
                for &jh in &self.adj[u.index()] {
                    let Some(joint) = self.joints.get(jh) else { continue };
                    // what it takes to pull the joint through its breaking gap, as a blow on a wall is reckoned
                    let gap = if joint.break_gap.is_finite() { joint.break_gap } else { 0.01 };
                    weakest = weakest.min(0.5 * joint.break_force * gap);
                    free &= joint.break_force.is_finite();
                    let other = if joint.a == u { joint.b } else { joint.a };
                    if !self.bodies.get(other).is_some_and(|b| b.is_dynamic() && !b.sleeping) {
                        free = false;
                    } else if seen.insert(other) {
                        island.push(other);
                    }
                }
            }
            if !free {
                continue;
            }
            let first = self.bodies.get(island[0]).unwrap();
            let (to_first, turn) = (first.position, first.rotation.inverse());
            let members: Vec<(&Body, Vec3, Quat)> = island.iter().map(|&h| {
                let body = self.bodies.get(h).unwrap();
                (body, turn * (body.position - to_first), (turn * body.rotation).normalize())
            }).collect();
            let (whole, places, against) = group::merge(&members, self.gravity);
            let reach = members.iter().zip(&places).map(|(m, place)| place.0.length() + m.0.reach()).fold(0.0, f32::max);
            if whole.v.length() < WAKE_SPEED && whole.w.length() * reach < WAKE_SPEED && against <= weakest {
                settled.push((island, weakest));
            }
        }
        for (island, weakest) in settled {
            self.bind(&island, weakest, f32::INFINITY);
        }
    }

    /// Puts every body of a group where the group has taken it, and lets go of those pressed too hard.
    fn spread_groups(&mut self, merged: &[Merged], seats: &HashMap<u32, Seat>, dt: f32) -> Vec<GroupHandle> {
        if merged.is_empty() {
            return Vec::new();
        }
        let mut pressed: HashMap<u32, f32> = HashMap::default();
        for m in &mut self.manifolds {
            let force = m.points.iter().map(|p| p.total_impulse).sum::<f32>() / dt;
            for (side, h) in [m.a, m.b].into_iter().enumerate() {
                if let Some(seat) = seats.get(&(h.index() as u32)) {
                    *pressed.entry(seat.slot).or_default() += force;
                    m.seat(side, &seat.back());
                }
            }
        }
        let mut crushed = Vec::new();
        for m in merged {
            let slot = m.seats[0].1.slot;
            let whole = self.solver_buf[slot as usize];
            for &(index, seat) in &m.seats {
                let r = whole.rotation * seat.offset;
                self.solver_buf[index as usize] = SolverBody {
                    v: whole.v + whole.w.cross(r),
                    position: whole.position + r,
                    rotation: (whole.rotation * seat.turn).normalize(),
                    ..whole
                };
            }
            let force = pressed.get(&slot).copied().unwrap_or(0.0);
            if self.groups.get_mut(m.group).is_some_and(|g| !g.bears(force, dt)) {
                crushed.push(m.group);
            }
        }
        crushed
    }

    /// The mass `h` is solved as this step: its own, or its whole group's.
    fn solved_as(bodies: &Arena<Body>, solver: &[SolverBody], seats: &HashMap<u32, Seat>, h: BodyHandle) -> f32 {
        match seats.get(&(h.index() as u32)) {
            Some(seat) if solver[seat.slot as usize].inv_mass > 0.0 => 1.0 / solver[seat.slot as usize].inv_mass,
            _ => bodies.get(h).map_or(0.0, Body::mass),
        }
    }

    fn write_back(&mut self, active: &[BodyHandle], dt: f32) {
        // Whatever's touched by something that's still going somewhere, or by a hand, a foot or what's held in one, isn't left to
        // lie: asleep it's as good as rock, and a gun raised against a packet on a shelf stayed against it.
        let (mut pressed, mut stirred): (HashSet<BodyHandle>, HashSet<BodyHandle>) = Default::default();
        for m in self.manifolds.iter().filter(|m| !m.points.is_empty()) {
            for (h, by) in [(m.a, m.b), (m.b, m.a)] {
                let Some(b) = self.bodies.get(by).filter(|b| b.is_dynamic() && !b.sleeping) else { continue };
                // one creeping on its neighbours as a heap settles isn't going anywhere, or each keeps the next awake
                let going = !b.has_lain() && b.linear_velocity.length_squared() > CREEPS * CREEPS;
                if going {
                    stirred.insert(h);
                }
                if going || self.has_joints(by) {
                    pressed.insert(h);
                }
            }
        }
        for &h in active {
            let Some(body) = self.bodies.get_mut(h) else { continue };
            body.force = Vec3::ZERO;
            body.torque = Vec3::ZERO;
            let s = &self.solver_buf[h.index()];
            if !s.moves {
                continue;
            }
            body.position = s.position;
            body.rotation = s.rotation;
            if body.kind != BodyKind::Dynamic {
                continue;
            }
            body.linear_velocity = s.v;
            body.angular_velocity = s.w;

            // small loose debris is let off lightly: nobody watches a chip for the last of its rocking, and
            // there can be thousands of them
            let free = self.adj.get(h.index()).is_none_or(|joints| joints.is_empty());
            let patience = if free && body.mass() < LOOSE_MASS { 3.0 } else { 1.0 };
            // What lies in a heap trembles on what's under it, thin things most, at about the speed that counts as moving: a
            // window's worth of shards on a floor was at it for as long as anybody watched, all of it being solved. So it's
            // asleep as well once it's gone nowhere for a while. What's joined to something waits for the rest of it, and only
            // the dead do it: a body across a shelf's worth of packets trembled on them, and was solved whole, for good.
            let lies = body.lies(dt) && if free { !pressed.contains(&h) } else { body.give > 0.0 && body.lain > FLESH_LIES && !stirred.contains(&h) };
            let slow = if body.litter && free && !pressed.contains(&h) { LITTER_SPEED } else { SLEEP_SPEED };
            body.sleep_time = if resting(s.v, s.w, body.reach(), slow) { body.sleep_time + dt * patience } else if lies { body.sleep_time.max(TIME_TO_SLEEP + dt) } else { 0.0 };
        }
    }

    fn should_collide(&self, ha: Handle, a: &Body, hb: Handle, b: &Body) -> bool {
        if a.untouched || b.untouched || a.passes_fixed && !b.is_dynamic() || b.passes_fixed && !a.is_dynamic() {
            return false;
        }
        if a.group_motion.is_some_and(|m| m.skip_contacts) || b.group_motion.is_some_and(|m| m.skip_contacts) {
            return false;
        }
        if !a.is_dynamic() && !b.is_dynamic() {
            return false;
        }
        // a group is solved as one body, and a contact between two of its parts would only push it on itself
        if !self.group_of.is_empty() && self.group_of.get(&(ha.index() as u32)).is_some_and(|g| self.group_of.get(&(hb.index() as u32)) == Some(g)) {
            return false;
        }
        if !Self::is_active(a) && !Self::is_active(b) {
            return false;
        }
        if a.collision_group != 0 && a.collision_group == b.collision_group && !(a.collides_in_group && b.collides_in_group) {
            return false;
        }
        // grit doesn't stack in a way anyone would see, and a heap of it is thousands of contacts
        let grit = |body: &Body| body.is_dynamic() && (body.litter || body.mass() < GRIT_MASS);
        if grit(a) && grit(b) {
            return false;
        }
        !self.no_collide.contains_key(&pair_key(ha, hb))
    }

    fn update_contacts(&mut self, dt: f32, active: &mut Vec<BodyHandle>) {
        let mut active_proxies: Vec<(Handle, Vec3, Vec3)> = active
            .iter()
            .filter_map(|&h| {
                let b = self.bodies.get(h)?;
                let (min, max) = b.aabb();
                let sweep = b.linear_velocity * dt;
                Some((h, min.min(min + sweep) - MARGIN, max.max(max + sweep) + MARGIN))
            })
            .collect();
        active_proxies.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));

        // Keep manifolds ordered by proxy min.x so Gauss-Seidel passes stay consistent column-to-column.
        // Every body looks for its own neighbors, on whichever core; sorting puts them back in one order
        let this = &*self;
        let near = |i: usize| {
            let (ha, min_a, max_a) = active_proxies[i];
            let mut near = Vec::new();
            let Some(ba) = this.bodies.get(ha) else { return near.into_iter() };
            this.bvh.query_box(min_a - MARGIN, max_a + MARGIN, |hb| {
                let Some(bb) = this.bodies.get(hb).filter(|bb| !Self::is_active(bb)) else { return };
                let (pa, pb) = pair_key(ha, hb);
                let (a_body, b_body) = if pa == ha { (ba, bb) } else { (bb, ba) };
                if this.should_collide(pa, a_body, pb, b_body) {
                    let min_b_x = bb.aabb().0.x - MARGIN;
                    near.push((min_a.x.min(min_b_x), min_a.x.max(min_b_x), pa, pb));
                }
            });
            for &(hj, min_j, max_j) in &active_proxies[i + 1..] {
                if min_j.x > max_a.x {
                    break;
                }
                if min_j.y > max_a.y || min_a.y > max_j.y || min_j.z > max_a.z || min_a.z > max_j.z {
                    continue;
                }
                let (pa, pb) = pair_key(ha, hj);
                if this.should_collide(pa, this.bodies.get(pa).unwrap(), pb, this.bodies.get(pb).unwrap()) {
                    near.push((min_a.x, min_j.x, pa, pb));
                }
            }
            near.into_iter()
        };
        let count = active_proxies.len();
        let mut pairs_keyed: Vec<(f32, f32, Handle, Handle)> = if count < FEW_BODIES { (0..count).flat_map(near).collect() } else { (0..count).into_par_iter().with_min_len(16).flat_map_iter(near).collect() };
        pairs_keyed.par_sort_unstable_by(|a, b| {
            a.0.total_cmp(&b.0)
                .then_with(|| a.1.total_cmp(&b.1))
                .then_with(|| a.2.cmp(&b.2))
                .then_with(|| a.3.cmp(&b.3))
        });
        pairs_keyed.dedup_by(|a, b| a.2 == b.2 && a.3 == b.3);
        let pairs: Vec<(Handle, Handle)> = pairs_keyed.into_iter().map(|(_, _, a, b)| (a, b)).collect();

        // narrowphase is the expensive part and every pair is independent
        let bodies = &self.bodies;
        let met = std::mem::take(&mut self.met);
        let look = |&(ha, hb): &(Handle, Handle)| {
            let (a, b) = (bodies.get(ha).unwrap(), bodies.get(hb).unwrap());
            if let Some(last) = met.get(&(ha, hb)).filter(|m| m.still_holds(a, b)) {
                return (*last, Found::Same);
            }
            // something quick enough to get well inside a thing, or right through it, before the
            // next step is met before it arrives; the solver lets it close the gap and no further
            let closing = (a.linear_velocity - b.linear_velocity).length() * dt;
            let quick = closing > a.reach().min(b.reach()) * 0.4;
            // Two things that give meet only once they overlap by both their gives, and with no
            // margin ahead of that: limbs lie that close to each other all the time, and looking
            // closely at every such pair each step costs more than the rest of a person does.
            let give = if a.give > 0.0 && b.give > 0.0 { a.give + b.give } else { 0.0 };
            let margin = if quick { closing + MARGIN } else { MARGIN };
            let margin = if give > 0.0 { margin - MARGIN - give } else { margin };
            let hit = self.cut_normals(ha, hb).and_then(|(n_a, n_b)| collide_cut(a, b, n_a, n_b, margin))
                .unwrap_or_else(|| collide(a, b, margin)).filter(|hit| {
                // Ignore speculative hits against the internal sides of a tiled surface.
                a.top_contact_normal.is_none_or(|n| hit.normal.dot(a.rotation * n) > 0.9999)
                    && b.top_contact_normal.is_none_or(|n| -hit.normal.dot(b.rotation * n) > 0.9999)
            });
            let hit = hit.map(|mut hit| {
                hit.points.iter_mut().for_each(|p| p.separation += give);
                hit
            });
            (Met::new(a, b, hit.is_some(), quick), Found::New(hit))
        };
        let mut found: Vec<(Met, Found)> = if pairs.len() < FEW_PAIRS { pairs.iter().map(look).collect() } else { pairs.par_iter().with_min_len(32).map(look).collect() };

        let last = std::mem::take(&mut self.manifolds);
        let old: HashMap<(Handle, Handle), u32> = last.iter().enumerate().map(|(i, m)| ((m.a, m.b), i as u32)).collect();
        // what's met for the first time already well inside something, standing still, and as it was
        // built, was built that way (see `BUILT_INTO`)
        let mut built = Vec::new();
        for (i, (met, found)) in found.iter_mut().enumerate() {
            let Found::New(Some(hit)) = found else { continue };
            if old.contains_key(&pairs[i]) {
                continue;
            }
            let (a, b) = (bodies.get(pairs[i].0).unwrap(), bodies.get(pairs[i].1).unwrap());
            // a panel thinner than that is built in once it's half its thickness inside
            let thinnest = [a, b].iter().filter(|body| body.is_dynamic()).map(|body| { let (lo, hi) = body.aabb(); (hi - lo).min_element() }).fold(f32::MAX, f32::min);
            if hit.points.iter().all(|p| p.separation > -BUILT_INTO.min(thinnest * 0.5)) {
                continue;
            }
            let as_built = [(pairs[i].0, a), (pairs[i].1, b)].iter().any(|(h, body)| body.is_dynamic() && !self.looked_at[h.index()]);
            let still = [a, b].iter().all(|body| body.linear_velocity.length() < WAKE_SPEED && body.angular_velocity.length() * body.reach() < WAKE_SPEED);
            if as_built && still {
                *found = Found::New(None);
                met.touching = false;
                built.push(pairs[i]);
            }
        }
        let before = |pair: &(Handle, Handle)| old.get(pair).map(|&i| &last[i as usize]);
        // each manifold is built once, where it's to stay, in what held the ones before last: they're big
        // enough that copying them about costs more than working them out
        let touching: Vec<u32> = (0..pairs.len() as u32)
            .filter(|&i| {
                let (met, found) = &found[i as usize];
                met.touching && (matches!(found, Found::New(Some(_))) || (matches!(found, Found::Same) && old.contains_key(&pairs[i as usize])))
            })
            .collect();
        let mut fresh = std::mem::take(&mut self.spare);
        let make = |&i: &u32| {
            let (ha, hb) = pairs[i as usize];
            let (a, b) = (bodies.get(ha).unwrap(), bodies.get(hb).unwrap());
            let (met, found) = &found[i as usize];
            let previous = before(&(ha, hb));
            let round = [a, b].map(|body| matches!(body.shape, Shape::Sphere { .. }));
            let tangents = |n: Vec3| {
                if self.cut_normals(ha, hb).is_some() {
                    // Gravity acts along one tangent so the two friction limits cannot add up down the cut.
                    let down = self.gravity - n * self.gravity.dot(n);
                    if let Some(t) = down.try_normalize() {
                        return [t, n.cross(t)];
                    }
                }
                solver::tangent_basis(n)
            };
            let Found::New(Some(collision)) = found else {
                // the points are kept in each body's own space, so they've moved with them
                let normal = a.rotation * met.normal;
                let slots = [ha.index() as u32, hb.index() as u32];
                return Manifold { slots, round, normal, tangents: tangents(normal), ..*previous.unwrap() };
            };
            let loose = |h: Handle, body: &Body| body.is_dynamic() && !self.has_joints(h);
            let points = collision
                .points
                .iter()
                .map(|c| {
                    let local_a = a.to_local(c.point);
                    let mut point = ManifoldPoint { local_a, local_b: b.to_local(c.point), separation: c.separation, ..Default::default() };
                    let matched = previous.and_then(|m| m.points.iter().find(|p| p.local_a.distance_squared(local_a) < 0.05 * 0.05));
                    if let Some(p) = matched {
                        point.normal_impulse = p.normal_impulse;
                        point.tangent_impulse = p.tangent_impulse;
                    }
                    point
                })
                .collect();
            Manifold {
                a: ha,
                b: hb,
                slots: [ha.index() as u32, hb.index() as u32],
                round,
                normal: collision.normal,
                tangents: tangents(collision.normal),
                friction: (a.friction * b.friction).sqrt(),
                restitution: a.restitution.max(b.restitution),
                points,
                loose: loose(ha, a) && loose(hb, b),
            }
        };
        if touching.len() < FEW_CONTACTS {
            fresh.clear();
            fresh.extend(touching.iter().map(make));
        } else {
            touching.par_iter().with_min_len(64).map(make).collect_into_vec(&mut fresh);
        }

        let up = -self.gravity.normalize_or_zero();
        let fast = |body: &Body| body.linear_velocity.length_squared() > WAKE_SPEED * WAKE_SPEED;
        // a sleeping body holds still like rock, so one resting on a support that drifts off
        // slowly would be left in the air. Mortared ones are left to their joints, or a stone
        // creeping under load would wake the one above it and so on up the whole wall.
        let shifting = |body: &Body| body.kind != BodyKind::Static && !resting(body.linear_velocity, body.angular_velocity, body.reach(), SLEEP_SPEED);
        let mut wake = Vec::new();
        let mut now: Vec<Met> = found.into_iter().map(|f| f.0).collect();
        for (&i, m) in touching.iter().zip(&fresh) {
            let (a, b) = (self.bodies.get(m.a).unwrap(), self.bodies.get(m.b).unwrap());
            now[i as usize].normal = a.rotation.inverse() * m.normal;
            // positive when b sits on a
            let on_top = m.normal.dot(up);
            if a.sleeping && ((fast(b) && self.disturbs(m.a, a, b)) || (!self.has_joints(m.a) && on_top < -0.5 && shifting(b))) {
                wake.push(m.a);
            }
            if b.sleeping && ((fast(a) && self.disturbs(m.b, b, a)) || (!self.has_joints(m.b) && on_top > 0.5 && shifting(a))) {
                wake.push(m.b);
            }
        }
        for &h in active.iter() {
            self.looked_at[h.index()] = true;
        }
        for (a, b) in built {
            *self.no_collide.entry(pair_key(a, b)).or_default() += 1;
            self.built_into.entry(a).or_default().push(b);
            self.built_into.entry(b).or_default().push(a);
        }
        self.met = std::mem::replace(&mut self.met_before, met);
        self.met.clear();
        self.met.extend(pairs.into_iter().zip(now));
        self.spare = last;

        if !wake.is_empty() {
            for h in wake {
                if let Some(b) = self.bodies.get_mut(h) {
                    b.wake();
                }
            }
            *active = self.sync_resting();
        }
        self.manifolds = fresh;
    }
}

fn collect_events(bodies: &Arena<Body>, solver: &[SolverBody], manifolds: &[Manifold], threshold: f32, dt: f32, out: &mut Vec<ContactEvent>) {
    for m in manifolds {
        if m.points.is_empty() {
            continue;
        }
        let (Some(ba), Some(bb)) = (bodies.get(m.a), bodies.get(m.b)) else { continue };
        let impulse: f32 = m.points.iter().map(|p| p.total_impulse).sum();
        let speed = m.points.iter().map(|p| -p.relative_velocity).fold(0.0, f32::max);
        let lighter_mass = [ba, bb].into_iter().filter(|b| b.is_dynamic()).map(Body::mass).fold(f32::MAX, f32::min);
        let light_hit = speed >= 2.0 && lighter_mass < 0.5 && impulse >= lighter_mass * 1.2;
        if impulse < threshold && !light_hit {
            continue;
        }
        let inv_n = 1.0 / m.points.len() as f32;
        let ra = m.points.iter().map(|p| p.ra).sum::<Vec3>() * inv_n;
        let rb = m.points.iter().map(|p| p.rb).sum::<Vec3>() * inv_n;
        // a part of a group is solved as the whole of it, which would make every touch a crushing one
        let impact = solver::effective_mass(&solver[m.indices().0], &solver[m.indices().1], ra, rb, m.normal).min(lighter_mass) * speed;
        let relative = solver[m.indices().1].v + solver[m.indices().1].w.cross(rb) - solver[m.indices().0].v - solver[m.indices().0].w.cross(ra);
        let sliding_speed = (relative - m.normal * relative.dot(m.normal)).length();
        let force = m.points.iter().map(|p| p.tangent_impulse[0].powi(2) + p.tangent_impulse[1].powi(2)).sum::<f32>().sqrt() / dt;
        let local = m.points.iter().map(|p| p.local_a).sum::<Vec3>() * inv_n;
        out.push(ContactEvent { a: m.a, b: m.b, point: ba.to_world(local), normal: m.normal, impulse, impact, speed, points: m.points.len(), sliding_speed, force });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::Shape;

    /// A splintered stud flung tumbling end over end at 120 rad/s, as a cannonball throws one, and a brick turning at
    /// 30 rad/s, in still air with nothing else in the way. The stud's long faces sweep the air and it loses most of
    /// its turning in a second, where it used to keep 95% of it; the brick loses hardly more than that.
    #[test]
    fn the_air_slows_a_stud_tumbling_and_hardly_a_brick() {
        let mut world = World::new();
        world.gravity = Vec3::ZERO;
        // 2.4 m of 89 by 38 mm pine turning about its 38 mm side, the steady way for it to tumble
        let stud = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(1.2, 0.0445, 0.019)), 500.0));
        let brick = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(0.1075, 0.0325, 0.05125)), 1900.0).with_position(Vec3::X * 5.0));
        world.body_mut(stud).unwrap().angular_velocity = Vec3::Z * 120.0;
        world.body_mut(brick).unwrap().angular_velocity = Vec3::Y * 30.0;
        for _ in 0..60 {
            world.step(1.0 / 60.0);
        }
        let (stud_turning, brick_turning) = (world.body(stud).unwrap().angular_velocity.length(), world.body(brick).unwrap().angular_velocity.length());
        println!("a second later the stud turns at {stud_turning:.0} rad/s and the brick at {brick_turning:.1}");
        assert!(stud_turning < 60.0, "the stud still turns at {stud_turning:.0} rad/s");
        assert!(brick_turning > 27.0, "the brick slowed to {brick_turning:.1} rad/s");
    }

    #[test]
    fn a_knocked_heap_of_carrots_comes_to_rest() {
        // a tray of a hundred and twenty, 16 cm long, 4 cm thick at the top and 90 g each, stirred up as a burst of fire does it
        let mut world = World::new();
        for (at, half) in [(Vec3::new(0.0, -0.02, 0.0), Vec3::new(0.4, 0.02, 0.3)), (Vec3::new(0.0, 0.1, -0.31), Vec3::new(0.4, 0.12, 0.01)), (Vec3::new(0.0, 0.1, 0.31), Vec3::new(0.4, 0.12, 0.01)), (Vec3::new(-0.41, 0.1, 0.0), Vec3::new(0.01, 0.12, 0.3)), (Vec3::new(0.41, 0.1, 0.0), Vec3::new(0.01, 0.12, 0.3))] {
            world.add_body(Body::new_static(Shape::cuboid(half)).with_position(at));
        }
        let around = |k: usize| (k as f32 / 12.0 * std::f32::consts::TAU).sin_cos();
        let points: Vec<Vec3> = (0..24).map(|k| (around(k % 12), if k < 12 { 1.0 } else { -1.0 })).map(|((x, z), end)| Vec3::new(x * 0.0152, end * 0.073, z * 0.0152)).collect();
        let hull = crate::Hull::from_points(&points).unwrap();
        let density = 0.09 / hull.volume();
        let carrot = Shape::Hull(Arc::new(hull));
        let mut rng = crate::Rng::new(7);
        let heap: Vec<BodyHandle> = (0..120)
            .map(|k| {
                let at = Vec3::new(-0.3 + 0.2 * (k % 4) as f32, 0.03 + 0.045 * (k / 20) as f32, -0.24 + 0.11 * (k / 4 % 5) as f32);
                let mut one = Body::new_dynamic(carrot.clone(), density).with_position(at).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2));
                (one.linear_damping, one.angular_damping) = (0.05, 0.6);
                (one.linear_velocity, one.angular_velocity) = (rng.unit_vector() * rng.range(0.2, 1.2), rng.unit_vector() * rng.range(0.0, 8.0));
                world.add_body(one)
            })
            .collect();
        for _ in 0..240 {
            world.step(1.0 / 60.0);
        }
        let up = heap.iter().filter_map(|&h| world.body(h)).filter(|b| !b.is_sleeping()).count();
        assert_eq!(up, 0, "{up} of 120 still awake after 4 s");
    }

    #[test]
    fn what_moved_is_shown_part_way_and_put_back_exactly() {
        let mut world = World::new();
        let ball = world.add_body(Body::new_dynamic(Shape::sphere(0.1), 1000.0).with_position(Vec3::Y * 9.0).with_velocity(Vec3::X * 6.0));
        world.body_mut(ball).unwrap().angular_velocity = Vec3::Z * 5.0;
        let other = world.add_body(Body::new_dynamic(Shape::sphere(0.1), 1000.0).with_position(Vec3::Y * 4.0).with_velocity(Vec3::X * 6.0));
        let place = |world: &World, h| world.body(h).map(|b| (b.position, b.rotation)).unwrap();
        world.step(1.0 / 60.0);
        let was = place(&world, ball);
        world.step(1.0 / 60.0);
        let is = place(&world, ball);
        for share in [0.0, 0.25, 0.7] {
            // asked for again before it's put back, it goes by where they are and not where they were shown
            world.show_part_way(share);
            assert!(place(&world, ball).0.distance(was.0.lerp(is.0, share)) < 1e-6);
        }
        world.body_mut(other).unwrap().position = Vec3::X * 20.0;
        world.show_as_it_is();
        assert_eq!(place(&world, ball), is);
        assert_eq!(place(&world, other).0, Vec3::X * 20.0, "somewhere it was put meanwhile is where it stays");
    }

    #[test]
    fn a_rolling_ball_neither_hops_nor_speeds_up() {
        let mut world = World::new();
        world.air_density = 0.0;
        world.add_body(Body::new_static(Shape::Plane));
        let ball = Body::new_dynamic(Shape::sphere(0.3), 150.0).with_position(Vec3::Y * 0.3).with_friction(1.0);
        let ball = world.add_body(ball.with_velocity(Vec3::Z * 14.0));
        let body = world.body_mut(ball).unwrap();
        body.angular_velocity = Vec3::X * (14.0 / 0.3);
        (body.linear_damping, body.angular_damping) = (0.0, 0.0);
        for _ in 0..240 {
            world.step(1.0 / 60.0);
            let height = world.body(ball).unwrap().position.y;
            assert!((height - 0.3).abs() < 0.003, "{height} m up");
        }
        let speed = world.body(ball).unwrap().linear_velocity.z;
        assert!((speed - 14.0).abs() < 0.1, "{speed} m/s");
    }

    #[test]
    fn twist_limit_stops_a_spinning_limb() {
        let mut world = World::new();
        let shoulder = world.add_body(Body::new_static(Shape::cuboid(Vec3::splat(0.1))));
        let arm = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(0.04, 0.15, 0.04)), 1000.0).with_position(Vec3::Y * -0.25));
        let joint = JointDesc::ball(Vec3::Y * -0.1).cone(Vec3::NEG_Y, 0.5).twist(-0.4, 0.4);
        world.add_joint(shoulder, arm, joint);
        world.body_mut(arm).unwrap().angular_velocity = Vec3::Y * 20.0;
        for _ in 0..60 {
            world.step(1.0 / 60.0);
        }
        let turn = world.body(arm).unwrap().rotation;
        let twist = 2.0 * turn.y.atan2(turn.w).abs();
        assert!(twist < 0.5, "twisted {twist} rad");
    }

    #[test]
    fn damping_slows_a_swinging_limb() {
        let swing = |damping: f32| {
            let mut world = World::new();
            let hip = world.add_body(Body::new_static(Shape::cuboid(Vec3::splat(0.1))));
            let leg = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(0.06, 0.2, 0.06)), 1000.0).with_position(Vec3::Y * -0.3));
            world.add_joint(hip, leg, JointDesc::ball(Vec3::Y * -0.1).damping(damping));
            world.body_mut(leg).unwrap().angular_velocity = Vec3::X * 6.0;
            for _ in 0..30 {
                world.step(1.0 / 60.0);
            }
            world.body(leg).unwrap().angular_velocity.length()
        };
        assert!(swing(2.0) < swing(0.0) * 0.6);
    }

    #[test]
    fn box_settles_on_ground() {
        let mut world = World::new();
        world.add_body(Body::new_static(Shape::Plane));
        let cube = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::splat(0.5)), 1000.0).with_position(Vec3::Y * 3.0));
        for _ in 0..240 {
            world.step(1.0 / 60.0);
        }
        let b = world.body(cube).unwrap();
        assert!((b.position.y - 0.5).abs() < 0.03, "y = {}", b.position.y);
        assert!(b.linear_velocity.length() < 0.05);
    }

    #[test]
    fn stack_stays_up() {
        let mut world = World::new();
        world.add_body(Body::new_static(Shape::Plane));
        let mut top = None;
        for i in 0..6 {
            let y = 0.5 + i as f32 * 1.0;
            top = Some(world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::splat(0.5)), 500.0).with_position(Vec3::Y * y)));
        }
        for _ in 0..600 {
            world.step(1.0 / 60.0);
        }
        let b = world.body(top.unwrap()).unwrap();
        assert!((b.position.y - 5.5).abs() < 0.1, "top y = {}", b.position.y);
        assert!(b.position.x.abs() < 0.05 && b.position.z.abs() < 0.05);
    }

    fn hinge_angle(world: &World, a: BodyHandle, b: BodyHandle) -> f32 {
        let (ra, rb) = (world.body(a).unwrap().rotation, world.body(b).unwrap().rotation);
        let rel = ra.inverse() * rb;
        let (axis, angle) = rel.to_axis_angle();
        angle * axis.x.signum()
    }

    #[test]
    fn hinge_respects_limits() {
        // a knee: thigh pinned, shank hanging, gravity tries to swing it past both stops
        let mut world = World::new();
        world.gravity = Vec3::new(0.0, 0.0, -9.81);
        let thigh = world.add_body(Body::new_static(Shape::cuboid(Vec3::new(0.05, 0.2, 0.05))).with_position(Vec3::Y * 0.6));
        let shank = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(0.05, 0.2, 0.05)), 1000.0).with_position(Vec3::Y * 0.2));
        world.add_joint(thigh, shank, JointDesc::hinge(Vec3::Y * 0.4, Vec3::X).limits(0.0, 1.0));
        for _ in 0..240 {
            world.step(1.0 / 60.0);
        }
        let angle = hinge_angle(&world, thigh, shank);
        assert!(angle > -0.05 && angle < 1.05, "knee at {angle}");
        // stays a hinge: no twist off the X axis
        let rel = world.body(shank).unwrap().rotation;
        assert!(rel.to_axis_angle().0.x.abs() > 0.99 || rel.to_axis_angle().1.abs() < 0.01);
    }

    #[test]
    fn weld_holds_cantilever() {
        let mut world = World::new();
        let wall = world.add_body(Body::new_static(Shape::cuboid(Vec3::splat(0.5))));
        let beam = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(1.0, 0.1, 0.1)), 500.0).with_position(Vec3::new(1.5, 0.0, 0.0)));
        world.add_joint(wall, beam, JointDesc::weld(Vec3::new(0.5, 0.0, 0.0)));
        for _ in 0..120 {
            world.step(1.0 / 60.0);
        }
        let b = world.body(beam).unwrap();
        assert!(b.position.y > -0.02, "beam sagged to {}", b.position.y);
        assert!(b.rotation.to_axis_angle().1 < 0.02);
    }

    /// A 2 m beam of 40 kg stuck out from a wall by a weld with the given yield torque and tear
    /// rotation, struck at the tip by a blow of 60 N·s (swinging it at about 2 rad/s, with 130 J to
    /// give up). No gravity, so the only load is the blow.
    fn struck_cantilever(yield_torque: f32, tear_rotation: f32) -> (World, BodyHandle) {
        let mut world = World::new();
        world.gravity = Vec3::ZERO;
        let wall = world.add_body(Body::new_static(Shape::cuboid(Vec3::splat(0.5))));
        let beam = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(1.0, 0.1, 0.1)), 500.0).with_position(Vec3::new(1.5, 0.0, 0.0)));
        world.add_joint(wall, beam, JointDesc::weld(Vec3::new(0.5, 0.0, 0.0)).plastic(yield_torque, tear_rotation));
        for _ in 0..30 {
            world.step(1.0 / 60.0);
        }
        world.apply_impulse(beam, Vec3::Y * 60.0, Vec3::new(2.5, 0.0, 0.0));
        (world, beam)
    }

    #[test]
    fn plastic_weld_bends_and_stays_bent() {
        let (mut world, beam) = struck_cantilever(300.0, 3.0);
        for _ in 0..120 {
            world.step(1.0 / 60.0);
        }
        // an elastic weld would have rung back to level by now
        assert!(world.take_broken_joints().is_empty(), "bent weld broke");
        let b = world.body(beam).unwrap();
        let bend = b.rotation.to_axis_angle().1;
        assert!(bend > 0.1 && bend < 1.0, "bent {bend} rad");
        assert!(b.angular_velocity.length() < 0.05);
    }

    #[test]
    fn plastic_weld_tears_after_bending_through_its_limit() {
        let (mut world, _) = struck_cantilever(300.0, 0.05);
        for _ in 0..120 {
            world.step(1.0 / 60.0);
        }
        assert_eq!(world.take_broken_joints().len(), 1);
    }

    #[test]
    fn brittle_weld_snaps_without_bending() {
        let (mut world, beam) = struck_cantilever(300.0, 0.0);
        let mut most = 0.0_f32;
        for _ in 0..120 {
            world.step(1.0 / 60.0);
            if !world.take_broken_joints().is_empty() {
                assert!(most < 0.03, "bent {most} rad before it snapped");
                return;
            }
            most = most.max(world.body(beam).unwrap().rotation.to_axis_angle().1);
        }
        panic!("never snapped");
    }

    /// How far a 1 kg foot carrying a 36 kg body on a joint sinks into the ground after two seconds.
    fn foot_sinks(contact_hertz: f32) -> f32 {
        let mut world = World::new();
        world.add_body(Body::new_static(Shape::Plane));
        let half = Vec3::new(0.05, 0.03, 0.12);
        let mut foot = Body::new_dynamic(Shape::cuboid(half), 1.0 / (8.0 * half.x * half.y * half.z)).with_position(Vec3::Y * half.y);
        foot.contact_hertz = contact_hertz;
        let foot = world.add_body(foot);
        let load = Body::new_dynamic(Shape::cuboid(Vec3::splat(0.1)), 36.0 / 0.008).with_position(Vec3::Y * (half.y * 2.0 + 0.1));
        let load = world.add_body(load);
        world.add_joint(foot, load, JointDesc::ball(Vec3::Y * half.y * 2.0).muscle(500.0));
        for _ in 0..120 {
            world.step(1.0 / 60.0);
        }
        half.y - world.body(foot).unwrap().position.y
    }

    #[test]
    fn stiff_contacts_hold_a_light_body_up_under_a_heavy_one() {
        let (soft, stiff) = (foot_sinks(0.0), foot_sinks(60.0));
        assert!(stiff < soft * 0.5 && stiff < 0.006, "sank {soft} m soft, {stiff} m stiff");
    }

    #[test]
    fn muscle_holds_pose_until_limp() {
        let mut world = World::new();
        let hip = world.add_body(Body::new_static(Shape::sphere(0.05)));
        let leg = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(0.4, 0.05, 0.05)), 1000.0).with_position(Vec3::new(0.4, 0.0, 0.0)));
        let joint = world.add_joint(hip, leg, JointDesc::ball(Vec3::ZERO).muscle(200.0)).unwrap();
        for _ in 0..60 {
            world.step(1.0 / 60.0);
        }
        assert!(world.body(leg).unwrap().position.y > -0.05);
        world.set_muscle(joint, 0.0);
        let mut lowest = f32::MAX;
        for _ in 0..40 {
            world.step(1.0 / 60.0);
            lowest = lowest.min(world.body(leg).unwrap().position.y);
        }
        assert!(lowest < -0.3, "limp leg only dropped to {lowest}");
    }

    #[test]
    fn pendulum_joint_holds_and_breaks() {
        let mut world = World::new();
        let anchor = world.add_body(Body::new_static(Shape::sphere(0.1)).with_position(Vec3::Y * 5.0));
        let bob = world.add_body(Body::new_dynamic(Shape::sphere(0.25), 1000.0).with_position(Vec3::new(1.0, 5.0, 0.0)));
        world.add_joint(anchor, bob, JointDesc::ball(Vec3::Y * 5.0));
        for _ in 0..120 {
            world.step(1.0 / 60.0);
        }
        let dist = world.body(bob).unwrap().position.distance(Vec3::Y * 5.0);
        assert!((dist - 1.0).abs() < 0.03, "rope length drifted to {dist}");

        let weak = world.add_body(Body::new_dynamic(Shape::sphere(0.25), 1000.0).with_position(Vec3::new(-1.0, 5.0, 0.0)));
        world.add_joint(anchor, weak, JointDesc::ball(Vec3::Y * 5.0).breakable(10.0));
        for _ in 0..30 {
            world.step(1.0 / 60.0);
        }
        assert_eq!(world.take_broken_joints().len(), 1);
    }

    #[test]
    fn bearing_joint_takes_weight_but_not_a_pull() {
        // a 50 kg block weighs ~490 N, far more than this joint can pull or shear
        let mut world = World::new();
        let ground = world.add_body(Body::new_static(Shape::cuboid(Vec3::splat(0.25))).with_position(Vec3::Y * 0.25));
        let top = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::splat(0.25)), 400.0).with_position(Vec3::Y * 0.75));
        world.add_joint(ground, top, JointDesc::weld(Vec3::Y * 0.5).breakable(100.0).bearing(Vec3::Y, 0.5));
        for _ in 0..90 {
            world.step(1.0 / 60.0);
        }
        assert!(world.take_broken_joints().is_empty(), "weight on a bearing face broke the joint");

        // pulled upwards once settled, it lets go
        for _ in 0..10 {
            world.apply_impulse(top, Vec3::Y * 20.0, Vec3::Y * 0.75);
            world.step(1.0 / 60.0);
        }
        assert_eq!(world.take_broken_joints().len(), 1);
    }

    #[test]
    fn tall_mortared_stack_stays_straight_under_a_lateral_load() {
        let mut world = World::new();
        let mut below = world.add_body(Body::new_static(Shape::cuboid(Vec3::new(0.5, 0.1, 0.5))).with_position(Vec3::Y * -0.1));
        let mut bricks = Vec::new();
        for i in 0..36 {
            let bed = i as f32 * 0.1;
            let shape = Shape::cuboid(Vec3::new(0.30, 0.05, 0.22));
            let brick = world.add_body(Body::new_dynamic(shape, 1900.0).with_position(Vec3::Y * (bed + 0.05)));
            let mut mortar = JointDesc::ball(Vec3::Y * bed).breakable(36_000.0).bearing(Vec3::Y, 0.44).breakable_gap(0.006);
            mortar.collide_connected = true;
            world.add_joint(below, brick, mortar).unwrap();
            bricks.push(brick);
            below = brick;
        }
        for _ in 0..240 {
            world.body_mut(below).unwrap().apply_force(Vec3::X * 12.0);
            world.step(1.0 / 60.0);
            assert!(world.take_broken_joints().is_empty());
        }
        for (i, brick) in bricks.into_iter().enumerate().rev() {
            let body = world.body(brick).unwrap();
            let bow = body.position.x.hypot(body.position.z);
            assert!(bow < 0.03, "course {i} bowed {bow} m");
            assert!((body.position.y - (i as f32 * 0.1 + 0.05)).abs() < 0.06, "course {i} sank to {}", body.position.y);
        }
        assert_eq!(world.joints().count(), 36);
    }

    #[test]
    fn welded_column_falls_asleep() {
        let mut world = World::new();
        let base = world.add_body(Body::new_static(Shape::cuboid(Vec3::new(0.5, 0.1, 0.5))).with_position(Vec3::Y * -0.1));
        let mut below = base;
        let mut bricks = Vec::new();
        for i in 0..12 {
            let y = 0.1 + i as f32 * 0.2;
            let brick = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(0.2, 0.095, 0.1)), 1900.0).with_position(Vec3::Y * y));
            world.add_joint(below, brick, JointDesc::weld(Vec3::Y * (y - 0.1)).breakable(4000.0).breakable_torque(70.0).bearing(Vec3::Y, 0.2));
            bricks.push(brick);
            below = brick;
        }
        for _ in 0..240 {
            world.step(1.0 / 60.0);
        }
        let awake = bricks.iter().filter(|&&b| !world.body(b).unwrap().is_sleeping()).count();
        assert!(world.take_broken_joints().is_empty());
        assert_eq!(awake, 0, "{awake} of {} bricks still awake after 4 s", bricks.len());
    }

    /// 4 m x 1.8 m stretcher bond in UK bricks bearing on each other, pinned with cement-lime mortar
    /// at 0.18 MPa the way `Mortar::joint` does it, built asleep the way builders leave it. Returns
    /// the bricks.
    fn mortared_wall(world: &mut World) -> Vec<BodyHandle> {
        world.add_body(Body::new_static(Shape::Plane));
        let footing = world.add_body(Body::new_static(Shape::cuboid(Vec3::new(2.1, 0.1, 0.18))).with_position(Vec3::Y * -0.1));
        let (pitch, course, depth) = (0.225f32, 0.075f32, 0.1025f32);
        let joint = |anchor: Vec3, normal: Vec3, w: f32| {
            let area = w * depth;
            let mut mortar = JointDesc::ball(anchor).breakable(0.18e6 * area).bearing(normal, w.min(depth)).breakable_gap(0.004);
            mortar.collide_connected = true;
            mortar
        };
        let mut below: Vec<(f32, f32, BodyHandle)> = Vec::new();
        let mut bricks = Vec::new();
        for c in 0..24 {
            let y = course * (c as f32 + 0.5);
            let mut x = -2.025 + if c % 2 == 1 { pitch * 0.5 } else { 0.0 };
            let mut row = Vec::new();
            let mut left: Option<BodyHandle> = None;
            while x + pitch <= 2.025 + 1e-4 {
                let brick = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(pitch * 0.5, course * 0.5, depth * 0.5)), 1900.0).with_position(Vec3::new(x + pitch * 0.5, y, 0.0)).with_friction(0.8));
                if let Some(l) = left {
                    world.add_joint(l, brick, joint(Vec3::new(x, y, 0.0), Vec3::X, 0.065));
                }
                if c == 0 {
                    world.add_joint(footing, brick, joint(Vec3::new(x + pitch * 0.5, 0.0, 0.0), Vec3::Y, pitch));
                }
                for &(b0, b1, under) in &below {
                    let (lo, hi) = (x.max(b0), (x + pitch).min(b1));
                    if hi - lo > 0.02 {
                        world.add_joint(under, brick, joint(Vec3::new((lo + hi) * 0.5, y - course * 0.5, 0.0), Vec3::Y, hi - lo));
                    }
                }
                row.push((x, x + pitch, brick));
                world.body_mut(brick).unwrap().sleep();
                bricks.push(brick);
                left = Some(brick);
                x += pitch;
            }
            below = row;
        }
        bricks
    }

    /// How many of `bricks` have dropped more than 5 cm after `steps`, and how many joints broke.
    fn settle(world: &mut World, bricks: &[BodyHandle], steps: usize) -> (usize, usize) {
        world.take_broken_joints();
        let start: Vec<Option<f32>> = bricks.iter().map(|&b| world.body(b).map(|b| b.position.y)).collect();
        let mut broken = 0;
        for _ in 0..steps {
            world.step(1.0 / 60.0);
            broken += world.take_broken_joints().len();
        }
        let dropped = bricks.iter().zip(&start).filter(|(&b, y)| y.is_some_and(|y| world.body(b).unwrap().position.y < y - 0.05)).count();
        (dropped, broken)
    }

    #[test]
    fn awake_wall_carries_its_own_weight() {
        let mut world = World::new();
        let bricks = mortared_wall(&mut world);
        for &b in &bricks {
            world.body_mut(b).unwrap().wake();
        }
        let (dropped, broken) = settle(&mut world, &bricks, 600);
        assert_eq!((dropped, broken), (0, 0), "an untouched wall lost bricks and joints");
    }

    #[test]
    fn wall_holds_round_a_hole() {
        // knock a 0.9 m x 0.6 m hole low in the middle: the brickwork round it hangs on its mortar
        let mut world = World::new();
        let bricks = mortared_wall(&mut world);
        for &b in &bricks {
            let p = world.body(b).unwrap().position;
            if p.x.abs() < 0.45 && p.y > 0.3 && p.y < 0.9 {
                world.remove_body(b);
            }
        }
        let (dropped, broken) = settle(&mut world, &bricks, 300);
        assert_eq!((dropped, broken), (0, 0), "the wall round the hole came down");
    }

    #[test]
    fn awake_wall_holds_round_a_hole() {
        // the same hole with the whole wall awake, as after a blast nearby: hundreds of bricks
        // hanging off each other at once
        let mut world = World::new();
        let bricks = mortared_wall(&mut world);
        for &b in &bricks {
            world.body_mut(b).unwrap().wake();
            let p = world.body(b).unwrap().position;
            if p.x.abs() < 0.45 && p.y > 0.3 && p.y < 0.9 {
                world.remove_body(b);
            }
        }
        let (dropped, broken) = settle(&mut world, &bricks, 300);
        assert_eq!((dropped, broken), (0, 0), "the awake wall round the hole came down");
    }

    #[test]
    fn awake_stone_wall_holds_round_a_hole() {
        // two storeys of 0.5 m thick stone in weathered lime, as in a cottage, all awake at once
        // with a doorway-sized hole knocked through it
        let mut world = World::new();
        world.add_body(Body::new_static(Shape::Plane));
        let footing = world.add_body(Body::new_static(Shape::cuboid(Vec3::new(2.0, 0.1, 0.3))).with_position(Vec3::Y * -0.1));
        let (length, course, depth, bond) = (0.45f32, 0.25f32, 0.5f32, 0.08e6f32);
        let joint = |anchor: Vec3, normal: Vec3, w: f32| {
            let mut mortar = JointDesc::ball(anchor).breakable(bond * w * depth).bearing(normal, w.min(depth)).breakable_gap(0.004);
            mortar.collide_connected = true;
            mortar
        };
        let mut below: Vec<(f32, f32, BodyHandle)> = Vec::new();
        let mut stones = Vec::new();
        for c in 0..18 {
            let y = course * (c as f32 + 0.5);
            let mut x = -1.8 + if c % 2 == 1 { length * 0.5 } else { 0.0 };
            let mut row = Vec::new();
            let mut left: Option<BodyHandle> = None;
            while x + length <= 1.8 + 1e-4 {
                let p = Vec3::new(x + length * 0.5, y, 0.0);
                if p.x.abs() < 0.5 && y > 0.3 && y < 1.6 {
                    left = None;
                    x += length;
                    continue;
                }
                let stone = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(length * 0.5, course * 0.5, depth * 0.5)), 2300.0).with_position(p).with_friction(0.8));
                if let Some(l) = left {
                    world.add_joint(l, stone, joint(Vec3::new(x, y, 0.0), Vec3::X, course));
                }
                if c == 0 {
                    world.add_joint(footing, stone, joint(Vec3::new(p.x, 0.0, 0.0), Vec3::Y, length));
                }
                for &(b0, b1, under) in &below {
                    let (lo, hi) = (x.max(b0), (x + length).min(b1));
                    if hi - lo > 0.02 {
                        world.add_joint(under, stone, joint(Vec3::new((lo + hi) * 0.5, y - course * 0.5, 0.0), Vec3::Y, hi - lo));
                    }
                }
                row.push((x, x + length, stone));
                stones.push(stone);
                left = Some(stone);
                x += length;
            }
            below = row;
        }
        let (dropped, broken) = settle(&mut world, &stones, 600);
        assert_eq!((dropped, broken), (0, 0), "the stone wall round the hole came down");
    }

    #[test]
    fn masonry_cut_off_from_the_ground_falls() {
        // two sleeping blocks mortared in a row off the side of a fixed one
        let mut world = World::new();
        let fixed = world.add_body(Body::new_static(Shape::cuboid(Vec3::splat(0.1))).with_position(Vec3::Y * 2.0));
        let mortar = |x: f32| JointDesc::ball(Vec3::new(x, 2.0, 0.0)).breakable(1000.0).bearing(Vec3::X, 0.2);
        let near = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::splat(0.1)), 2000.0).with_position(Vec3::new(0.2, 2.0, 0.0)));
        let far = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::splat(0.1)), 2000.0).with_position(Vec3::new(0.4, 2.0, 0.0)));
        let anchor = world.add_joint(fixed, near, mortar(0.1)).unwrap();
        world.add_joint(near, far, mortar(0.3));
        for h in [near, far] {
            world.body_mut(h).unwrap().sleep();
        }
        world.remove_joint(anchor);
        for _ in 0..60 {
            world.step(1.0 / 60.0);
        }
        for h in [near, far] {
            let y = world.body(h).unwrap().position.y;
            assert!(y < 1.0, "a block cut loose is still hanging at {y}");
        }
    }

    #[test]
    fn blast_breaks_brickwork_up() {
        // a rocket 0.6 m in front of the wall, shoving bricks the way `Context::explode` does
        let mut world = World::new();
        let bricks = mortared_wall(&mut world);
        for _ in 0..30 {
            world.step(1.0 / 60.0);
        }
        let center = Vec3::new(0.3, 0.9, 0.6);
        for &h in &bricks {
            let b = world.body_mut(h).unwrap();
            let d = b.position.distance(center);
            let dir = (b.position - center).normalize();
            let push = 1200.0 * (1.0 - d / 3.0).max(0.0) * b.mass().powf(2.0 / 3.0) * 0.015;
            let at = b.position - dir * 0.05;
            b.apply_impulse(dir * push, at);
        }
        for _ in 0..20 {
            world.step(1.0 / 60.0);
        }
        // the largest run of bricks still mortared together and flying
        let mut group: Vec<usize> = (0..world.bodies.slot_count()).collect();
        for (_, j) in world.joints() {
            let (a, b) = (root(&mut group, j.a.index()), root(&mut group, j.b.index()));
            group[a] = b;
        }
        let mut sizes = HashMap::default();
        for &h in &bricks {
            if world.body(h).unwrap().linear_velocity.length() > 1.0 {
                *sizes.entry(root(&mut group, h.index())).or_insert(0) += 1;
            }
        }
        let largest = sizes.values().copied().max().unwrap_or(0);
        // 34-41 over nine spots when contacts were solved one at a time, 43-51 solved in batches
        assert!(largest < 60, "{largest} bricks flew off still mortared together");
    }

    #[test]
    fn brick_wall_comes_to_rest() {
        let mut world = World::new();
        let bricks = mortared_wall(&mut world);
        let mut asleep_at = None;
        for step in 0..600 {
            world.step(1.0 / 60.0);
            if asleep_at.is_none() && bricks.iter().all(|&b| world.body(b).unwrap().is_sleeping()) {
                asleep_at = Some(step);
            }
        }
        let fastest = bricks.iter().map(|&b| world.body(b).unwrap().linear_velocity.length()).fold(0.0, f32::max);
        let broken = world.take_broken_joints().len();
        assert_eq!(broken, 0, "{broken} joints broke with nothing touching the wall");
        assert!(asleep_at.is_some_and(|s| s < 240), "wall asleep at step {asleep_at:?}, fastest brick {fastest} m/s");

        // a 25 kg cannonball at 35 m/s still knocks a hole in it
        world.add_body(Body::new_dynamic(Shape::sphere(0.18), 7800.0).with_position(Vec3::new(0.0, 0.9, 3.0)).with_velocity(Vec3::new(0.0, 0.0, -35.0)));
        for _ in 0..60 {
            world.step(1.0 / 60.0);
        }
        let broken = world.take_broken_joints().len();
        assert!(broken > 20, "cannonball only broke {broken} joints");
    }

    /// A box asleep on top of `bottom`.
    fn sleeping_on(world: &mut World, bottom: Body) -> (BodyHandle, BodyHandle) {
        world.add_body(Body::new_static(Shape::Plane));
        let bottom = world.add_body(bottom.with_position(Vec3::Y * 0.5));
        let top = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::splat(0.5)), 500.0).with_position(Vec3::Y * 1.5));
        for _ in 0..120 {
            world.step(1.0 / 60.0);
        }
        assert!(world.body(top).unwrap().is_sleeping());
        (bottom, top)
    }

    #[test]
    fn sleeping_box_falls_when_its_support_is_removed() {
        let mut world = World::new();
        let (bottom, top) = sleeping_on(&mut world, Body::new_dynamic(Shape::cuboid(Vec3::splat(0.5)), 500.0));
        world.remove_body(bottom);
        for _ in 0..60 {
            world.step(1.0 / 60.0);
        }
        let y = world.body(top).unwrap().position.y;
        assert!(y < 0.6, "top box left hanging at {y}");
    }

    #[test]
    fn queries_see_new_bodies_and_skip_removed_bvh_entries() {
        let mut world = World::new();
        let shape = Shape::cuboid(Vec3::splat(0.5));
        let old = world.add_body(Body::new_static(shape.clone()));
        world.refresh_rays();
        world.remove_body(old).unwrap();
        assert!(world.resting_dirty);
        let new = world.add_body(Body::new_static(shape).with_position(Vec3::Y * -2.0));
        assert_eq!(world.raycast(Vec3::Y, Vec3::NEG_Y, 5.0).unwrap().body, new);
        let mut hits = Vec::new();
        world.query_aabb(Vec3::splat(-3.0), Vec3::ONE, |h| hits.push(h));
        assert_eq!(hits, [new]);
        world.step(1.0 / 60.0);
        assert!(!world.resting_dirty);
    }

    /// A body at rest moved by hand is where the world looks for it after the next step, and a tag moves nothing: the
    /// resting tree is rebuilt only for a body `body_mut` handed out that really moved (see `sync_resting`).
    #[test]
    fn a_body_at_rest_moved_by_hand_is_found_where_it_went() {
        let mut world = World::new();
        let (bottom, top) = sleeping_on(&mut world, Body::new_dynamic(Shape::cuboid(Vec3::splat(0.5)), 500.0));
        let found = |world: &World, at: Vec3| {
            let mut hits = Vec::new();
            world.query_aabb(at - 0.1, at + 0.1, |h| hits.push(h));
            hits.contains(&top)
        };
        world.body_mut(top).unwrap().user_data = 7;
        world.step(1.0 / 60.0);
        assert!(found(&world, Vec3::Y * 1.5) && world.body(top).unwrap().is_sleeping() && world.body(bottom).unwrap().is_sleeping());
        let away = Vec3::new(5.0, 0.5, 0.0);
        world.body_mut(top).unwrap().position = away;
        world.step(1.0 / 60.0);
        assert!(found(&world, away), "not found where it was put");
        assert!(!found(&world, Vec3::Y * 1.5), "still found where it was");
    }

    /// Which thread solves which constraints changes nothing, since no two of a batch touch the same moving body: a heap
    /// of boxes tumbling down comes out the same to the bit solved on one thread as shared between eight (see
    /// `solver::Helpers`).
    #[test]
    fn solving_on_more_threads_changes_nothing() {
        let tumble = |threads: usize| {
            let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap();
            pool.install(|| {
                let mut world = World::new();
                world.add_body(Body::new_static(Shape::Plane));
                // four layers of a hundred, every other one half a box out of line so they land on edges and tumble
                let boxes: Vec<BodyHandle> = (0..400)
                    .map(|i| {
                        let (layer, out) = (i / 100, (i / 100 % 2) as f32 * 0.15);
                        let at = Vec3::new((i % 10) as f32 * 0.31 + out, 0.2 + layer as f32 * 0.35, (i / 10 % 10) as f32 * 0.31 + out);
                        world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::splat(0.15)), 600.0).with_position(at))
                    })
                    .collect();
                for _ in 0..60 {
                    world.step(1.0 / 60.0);
                }
                boxes.iter().map(|&h| world.body(h).map(|b| (b.position, b.rotation, b.linear_velocity))).collect::<Vec<_>>()
            })
        };
        assert_eq!(tumble(1), tumble(8));
    }

    /// Piles that don't touch are solved each on its own (see `solver::shares`), and come out as they do solved all together.
    #[test]
    fn piles_solved_apart_come_out_as_they_do_together() {
        let tumble = |in_batches: bool| {
            let mut world = World::new();
            world.in_batches = in_batches;
            world.add_body(Body::new_static(Shape::Plane));
            let mut boxes = Vec::new();
            for pile in 0..30 {
                let foot = Vec3::new((pile % 6) as f32 * 3.0, 0.0, (pile / 6) as f32 * 3.0);
                for i in 0..7 {
                    let at = foot + Vec3::new((i % 2) as f32 * 0.17, 0.2 + i as f32 * 0.33, (i % 3) as f32 * 0.06);
                    boxes.push(world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::splat(0.15)), 600.0).with_position(at)));
                }
                let [.., a, b] = boxes[..] else { continue };
                world.add_joint(a, b, JointDesc::weld(world.body(b).unwrap().position));
            }
            for _ in 0..70 {
                world.step(1.0 / 60.0);
            }
            boxes.iter().map(|&h| world.body(h).map(|b| (b.position, b.rotation, b.linear_velocity))).collect::<Vec<_>>()
        };
        assert_eq!(tumble(true), tumble(false));
    }

    /// A window's worth of glass falls in a heap. Shards a few millimetres thick tremble on each other, but once they've stopped
    /// going anywhere they're asleep, and they lie where they came to rest.
    #[test]
    fn a_heap_of_shards_goes_to_sleep() {
        let mut world = World::new();
        world.add_body(Body::new_static(Shape::Plane));
        let mut random = 7u32;
        let mut next = || {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (random >> 8) as f32 / (1u32 << 24) as f32
        };
        let shards: Vec<BodyHandle> = (0..300)
            .map(|k| {
                let half = Vec3::new(0.015 + 0.06 * next(), 0.015 + 0.06 * next(), 0.003);
                let at = Vec3::new(next() * 0.7, 0.15 + k as f32 * 0.012, next() * 0.7);
                let turn = Quat::from_scaled_axis(Vec3::new(next(), next(), next()) * 3.0);
                world.add_body(Body::new_dynamic(Shape::cuboid(half), 2500.0).with_position(at).with_rotation(turn))
            })
            .collect();
        let awake = |world: &World| shards.iter().filter(|&&h| world.body(h).is_some_and(|b| !b.is_sleeping())).count();
        for _ in 0..120 {
            world.step(1.0 / 60.0);
        }
        let still = awake(&world);
        assert!(still < 15, "{still} of 300 shards still awake after two seconds");
        let lowest = shards.iter().filter_map(|&h| world.body(h)).map(|b| b.position.y).fold(f32::MAX, f32::min);
        assert!(lowest > -0.01, "one of them went through the floor, to {lowest}");
    }

    #[test]
    fn litter_goes_through_litter_and_is_asleep_within_a_second_of_landing() {
        let mut world = World::new();
        world.add_body(Body::new_static(Shape::Plane));
        let bits: Vec<BodyHandle> = (0..200)
            .map(|k| {
                let turn = Quat::from_scaled_axis(Vec3::new(k as f32, 1.0, k as f32 * 0.7));
                let at = Vec3::new(0.02 * (k % 14) as f32, 0.3 + 0.002 * k as f32, 0.02 * (k % 9) as f32);
                let bit = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(0.05, 0.03, 0.004)), 2500.0).with_position(at).with_rotation(turn));
                world.make_litter(bit);
                bit
            })
            .collect();
        for _ in 0..80 {
            world.step(1.0 / 60.0);
            assert!(world.touches().all(|(a, b, ..)| !(bits.contains(&a) && bits.contains(&b))), "one lies on another");
        }
        let awake = bits.iter().filter(|&&h| world.body(h).is_some_and(|b| !b.is_sleeping())).count();
        assert!(awake < 10, "{awake} of 200 are still awake");
    }

    #[test]
    fn a_rug_gone_wakes_what_stood_on_it_and_not_the_floor_above() {
        let mut world = World::new();
        world.add_body(Body::new_static(Shape::Plane));
        let mut resting = |half: Vec3, at: Vec3| {
            let mut body = Body::new_dynamic(Shape::cuboid(half), 500.0).with_position(at);
            body.sleep();
            world.add_body(body)
        };
        let rug = resting(Vec3::new(1.0, 0.005, 1.0), Vec3::Y * 0.005);
        let crate_on_it = resting(Vec3::splat(0.2), Vec3::Y * 0.21);
        let vase = resting(Vec3::splat(0.05), Vec3::Y * 0.46);
        resting(Vec3::new(0.1, 1.0, 0.1), Vec3::new(-1.5, 1.0, 0.0));
        resting(Vec3::new(0.1, 1.0, 0.1), Vec3::new(1.5, 1.0, 0.0));
        let beam = resting(Vec3::new(1.7, 0.1, 0.1), Vec3::Y * 2.1);
        world.remove_body(rug);
        world.step(1.0 / 60.0);
        let asleep = |h| world.body(h).unwrap().is_sleeping();
        assert!(!asleep(crate_on_it) && !asleep(vase));
        assert!(asleep(beam), "the beam isn't on the rug");
    }

    #[test]
    fn removing_a_support_wakes_the_load_on_its_overhang() {
        let mut world = World::new();
        let support = world.add_body(Body::new_static(Shape::cuboid(Vec3::splat(0.25))));
        let mut sleeping = |half: Vec3, at: Vec3| {
            let mut body = Body::new_dynamic(Shape::cuboid(half), 500.0).with_position(at);
            body.sleep();
            world.add_body(body)
        };
        let beam = sleeping(Vec3::new(0.6, 0.1, 0.2), Vec3::new(0.65, 0.35, 0.0));
        let load = sleeping(Vec3::splat(0.1), Vec3::new(3.0, 0.55, 0.0));
        world.refresh_rays();
        world.body_mut(load).unwrap().position.x = 1.0;

        world.remove_body(support).unwrap();
        world.step(1.0 / 60.0);
        assert!(!world.body(beam).unwrap().is_sleeping());
        assert!(!world.body(load).unwrap().is_sleeping());
    }

    #[test]
    fn sleeping_box_falls_when_its_support_slides_out() {
        let mut world = World::new();
        // a stop beside the top box keeps it from riding along
        world.add_body(Body::new_static(Shape::cuboid(Vec3::new(0.1, 0.4, 0.5))).with_position(Vec3::new(0.62, 1.55, 0.0)));
        let (bottom, top) = sleeping_on(&mut world, Body::new_kinematic(Shape::cuboid(Vec3::splat(0.5))));
        world.body_mut(bottom).unwrap().linear_velocity = Vec3::X * 0.3;
        for _ in 0..240 {
            world.step(1.0 / 60.0);
        }
        let y = world.body(top).unwrap().position.y;
        assert!(y < 0.6, "top box left hanging at {y}");
    }

    #[test]
    fn breaking_mortar_doesnt_fling_bricks() {
        // a free-floating course of bricks, each shoved a different way like a blast does: the
        // joints can soak up energy as they break, but never add any
        let mut world = World::new();
        world.gravity = Vec3::ZERO;
        world.air_density = 0.0;
        let mut bricks: Vec<BodyHandle> = Vec::new();
        for i in 0..8 {
            let x = i as f32 * 0.225;
            let brick = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(0.1075, 0.0325, 0.05)), 1900.0).with_position(Vec3::X * x));
            if let Some(&left) = bricks.last() {
                let area = 0.065 * 0.1;
                let mortar = JointDesc::weld(Vec3::X * (x - 0.1125)).breakable(0.18e6 * area).breakable_torque(0.18e6 * area * 0.065 / 6.0).bearing(Vec3::X, 0.065);
                world.add_joint(left, brick, mortar);
            }
            bricks.push(brick);
        }
        for _ in 0..30 {
            world.step(1.0 / 60.0);
        }
        let energy = |world: &World| -> f32 {
            bricks
                .iter()
                .map(|&h| {
                    let b = world.body(h).unwrap();
                    let w = b.angular_velocity;
                    0.5 * b.mass() * b.linear_velocity.length_squared() + 0.5 * w.dot(b.world_inv_inertia().inverse() * w)
                })
                .sum()
        };
        for (i, &brick) in bricks.iter().enumerate() {
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let at = world.body(brick).unwrap().position + Vec3::Y * 0.03;
            world.apply_impulse(brick, Vec3::new(0.0, 1.0, 0.5 * side) * (5.0 + 3.0 * i as f32), at);
        }
        let given = energy(&world);
        let mut most = 0.0f32;
        for _ in 0..60 {
            world.step(1.0 / 60.0);
            most = most.max(energy(&world));
        }
        assert!(!world.take_broken_joints().is_empty());
        assert!(most <= given * 1.02, "bricks gained energy: {given} J in, up to {most} J out");
    }

    #[test]
    fn falling_ball_reaches_terminal_velocity() {
        // 4 cm ball at 100 kg/m³: v = sqrt(2mg / (ρ·Cd·A)) comes to about 9.5 m/s
        let mut world = World::new();
        let ball = world.add_body(Body::new_dynamic(Shape::sphere(0.02), 100.0).with_position(Vec3::Y * 500.0));
        for _ in 0..360 {
            world.step(1.0 / 60.0);
        }
        let speed = world.body(ball).unwrap().linear_velocity.length();
        assert!((speed - 9.5).abs() < 0.5, "terminal speed {speed}");
    }

    #[test]
    fn speculative_ground_contact_keeps_a_glancing_group_bound() {
        let mut world = World::new();
        world.gravity = Vec3::ZERO;
        world.add_body(Body::new_static(Shape::Plane).with_top_contacts_only());
        let parts = [-0.4, 0.4].map(|x| {
            world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(0.35, 0.15, 0.75)), 1200.0)
                .with_position(Vec3::new(x, 0.39, 0.0))
                .with_velocity(Vec3::new(0.0, -1.5, 42.0)))
        });
        let group = world.bind(&parts, 30.0, 40_000.0).unwrap();
        world.step(1.0 / 60.0);
        assert!(world.group(group).is_some());
        assert!(world.body(parts[0]).unwrap().position.z > 0.60);
    }

    #[test]
    fn a_cannonball_doesnt_slip_through_a_wall() {
        // 35 m/s is 58 cm a step, further than the stone is thick
        for offset in [0.0, 0.15, 0.3, 0.45] {
            let mut world = World::new();
            world.add_body(Body::new_static(Shape::cuboid(Vec3::new(1.0, 1.0, 0.1))));
            let ball = Body::new_dynamic(Shape::sphere(0.09), 7800.0).with_position(Vec3::Z * (3.0 + offset)).with_velocity(Vec3::NEG_Z * 35.0);
            let ball = world.add_body(ball);
            for _ in 0..30 {
                world.step(1.0 / 60.0);
            }
            let z = world.body(ball).unwrap().position.z;
            assert!(z > 0.15, "started {offset} further back, it got to {z}");
        }
    }

    #[test]
    fn glass_falls_slower_flat_than_edge_on() {
        let mut world = World::new();
        let pane = |world: &mut World, x: f32, rotation: Quat| {
            let body = Body::new_dynamic(Shape::cuboid(Vec3::new(0.1, 0.003, 0.1)), 2500.0).with_position(Vec3::new(x, 500.0, 0.0)).with_rotation(rotation);
            world.add_body(body)
        };
        let flat = pane(&mut world, 0.0, Quat::IDENTITY);
        let edge_on = pane(&mut world, 5.0, Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
        // flat it tops out near 14 m/s, edge-on near 80
        for _ in 0..240 {
            world.step(1.0 / 60.0);
        }
        let fall = |h: BodyHandle| 500.0 - world.body(h).unwrap().position.y;
        assert!(fall(flat) < fall(edge_on) * 0.75, "flat fell {} m, edge-on {} m", fall(flat), fall(edge_on));
    }

    #[test]
    fn direct_hit_cleaves_brick_while_wall_holds() {
        let mut world = World::new();
        let bricks = mortared_wall(&mut world);
        for _ in 0..30 {
            world.step(1.0 / 60.0);
        }
        let hit = Vec3::new(0.0, 0.9, 0.05);
        let target = bricks
            .iter()
            .copied()
            .min_by(|&a, &b| world.body(a).unwrap().position.distance_squared(hit).total_cmp(&world.body(b).unwrap().position.distance_squared(hit)))
            .unwrap();
        let rest_start: Vec<(BodyHandle, f32)> = bricks
            .iter()
            .copied()
            .filter(|&b| b != target)
            .map(|b| (b, world.body(b).unwrap().position.y))
            .collect();

        let pieces = world.cleave(target, hit, 1, Vec3::new(1.0, 0.05, 0.05), 3);
        assert_eq!(pieces.len(), 2);
        let knocked = pieces[0].body;
        let pos = world.body(knocked).unwrap().position;
        world.apply_impulse(knocked, Vec3::NEG_Z * 220.0, pos);
        for _ in 0..120 {
            world.step(1.0 / 60.0);
        }
        assert!(world.body(knocked).unwrap().position.distance(pos) > 0.3, "struck half stayed put");
        let dropped = rest_start.iter().filter(|&&(b, y)| world.body(b).unwrap().position.y < y - 0.05).count();
        assert!(dropped < 5, "{dropped} surrounding bricks dropped");
    }

    #[test]
    fn stone_building_stands_when_breached_and_collapses_when_undermined() {
        let mut world = World::new();
        world.add_body(Body::new_static(Shape::Plane));
        let footing = world.add_body(Body::new_static(Shape::cuboid(Vec3::new(2.0, 0.1, 0.3))).with_position(Vec3::Y * -0.1));
        let (len, course, depth, bond) = (0.45f32, 0.25f32, 0.5f32, 0.08e6f32);
        let joint = |anchor: Vec3, normal: Vec3, w: f32| {
            let mut m = JointDesc::ball(anchor).breakable(bond * w * depth).bearing(normal, w.min(depth)).breakable_gap(0.004);
            m.collide_connected = true;
            m
        };

        let mut below: Vec<(f32, f32, BodyHandle)> = Vec::new();
        let mut mid_breach = Vec::new();
        let mut left_and_mid_piers = Vec::new();
        let mut left_inner_base = None;
        for c in 0..6 {
            let y = course * (c as f32 + 0.5);
            let mut row = Vec::new();
            let mut prev: Option<(f32, BodyHandle)> = None;
            for k in 0..8 {
                let x0 = -1.8 + k as f32 * len;
                let x1 = x0 + len;
                if c < 4 && (k == 2 || k == 5) {
                    continue;
                }
                let p = Vec3::new((x0 + x1) * 0.5, y, 0.0);
                let stone = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(len * 0.5, course * 0.5, depth * 0.5)), 2300.0).with_position(p).with_friction(0.8));
                if let Some((px1, l)) = prev {
                    if (x0 - px1).abs() < 1e-3 {
                        world.add_joint(l, stone, joint(Vec3::new(x0, y, 0.0), Vec3::X, course));
                    }
                }
                if c == 0 {
                    world.add_joint(footing, stone, joint(Vec3::new(p.x, 0.0, 0.0), Vec3::Y, len));
                    if k == 1 {
                        left_inner_base = Some(stone);
                    }
                }
                for &(b0, b1, under) in &below {
                    let lo = x0.max(b0);
                    let hi = x1.min(b1);
                    if hi - lo > 0.02 {
                        world.add_joint(under, stone, joint(Vec3::new((lo + hi) * 0.5, y - course * 0.5, 0.0), Vec3::Y, hi - lo));
                    }
                }
                if c > 0 && c < 4 && (k == 3 || k == 4) {
                    mid_breach.push(stone);
                }
                if c < 4 && k < 5 {
                    left_and_mid_piers.push(stone);
                }
                row.push((x0, x1, stone));
                prev = Some((x1, stone));
            }
            below = row;
        }
        let mut roof_bays = Vec::new();
        for bay in 0..4 {
            let rx0 = -1.8 + bay as f32 * 0.9;
            let rx1 = rx0 + 0.9;
            let roof = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(0.44, 0.1, 0.3)), 1000.0).with_position(Vec3::new((rx0 + rx1) * 0.5, 1.6, 0.0)).with_friction(0.8));
            for &(b0, b1, under) in &below {
                let lo = rx0.max(b0);
                let hi = rx1.min(b1);
                if hi - lo > 0.02 {
                    world.add_joint(under, roof, joint(Vec3::new((lo + hi) * 0.5, 1.5, 0.0), Vec3::Y, hi - lo));
                }
            }
            roof_bays.push(roof);
        }

        // Knock out the middle pier and crack the left pier's inner base stone.
        for b in mid_breach {
            world.remove_body(b);
        }
        let left_base = left_inner_base.unwrap();
        let cracking = crate::Cracking { pieces: 6, chip: 0.04, strength: 3.0e6, grain: Vec3::new(1.0, 4.0, 1.0) };
        let split_frags = world.split(left_base, Vec3::new(-1.125, 0.125, 0.25), cracking, 11);
        for _ in 0..300 {
            world.step(1.0 / 60.0);
        }
        for &bay in &roof_bays {
            let roof_y = world.body(bay).unwrap().position.y;
            assert!(roof_y > 1.5, "breached building collapsed to {roof_y}");
        }

        // Undermine the left and middle piers completely so the upper wall cantilevers too far.
        for b in left_and_mid_piers {
            if world.body(b).is_some() {
                world.remove_body(b);
            }
        }
        for (f, _) in split_frags {
            if world.body(f.body).is_some() {
                world.remove_body(f.body);
            }
        }
        for _ in 0..180 {
            world.step(1.0 / 60.0);
        }
        let roof_y = world.body(roof_bays[0]).unwrap().position.y;
        assert!(roof_y < 0.8, "undermined building stayed up at {roof_y}");
    }

    #[test]
    fn light_fast_shard_emits_contact_event_while_resting_does_not() {
        let mut world = World::new();
        world.add_body(Body::new_static(Shape::Plane));
        // 10 g shard falling at 5 m/s: impulse ~ 0.05 N·s < event_threshold (1.0), should emit event
        let shard = world.add_body(
            Body::new_dynamic(Shape::cuboid(Vec3::new(0.03, 0.003, 0.022)), 2500.0)
                .with_position(Vec3::new(0.0, 0.05, 0.0))
                .with_velocity(Vec3::new(0.0, -5.0, 0.0)),
        );
        let mut hit = false;
        for _ in 0..10 {
            world.step(1.0 / 60.0);
            if world.contact_events().iter().any(|e| e.a == shard || e.b == shard) {
                hit = true;
                break;
            }
        }
        assert!(hit, "light fast shard should emit ContactEvent on impact");

        // Resting 10 g shard on ground should not emit ContactEvent
        let rest = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(0.03, 0.003, 0.022)), 2500.0).with_position(Vec3::new(1.0, 0.003, 0.0)));
        world.step(1.0 / 60.0);
        assert!(!world.contact_events().iter().any(|e| e.a == rest || e.b == rest), "resting shard should not emit ContactEvent");
    }

    /// A 4 m wall `courses` high, `depth` thick, built the way the engine's `brick_wall` builds one: each
    /// brick fills its slot and is jointed as `Mortar::joint` does it with a bond of `bond` Pa.
    fn real_wall(world: &mut World, courses: usize, bond: f32, depth: f32) -> Vec<BodyHandle> {
        world.add_body(Body::new_static(Shape::Plane));
        let footing = world.add_body(Body::new_static(Shape::cuboid(Vec3::new(2.1, 0.1, 0.18))).with_position(Vec3::Y * -0.1));
        let (pitch, course) = (0.225f32, 0.075f32);
        let joint = |anchor: Vec3, normal: Vec3, w: f32| {
            let mut mortar = JointDesc::ball(anchor).breakable(bond * w * depth).bearing(normal, w.min(depth)).breakable_gap(0.012).tolerates(0.018);
            mortar.collide_connected = true;
            mortar
        };
        let half = (4.0f32 / pitch).floor() * pitch * 0.5;
        let mut below: Vec<(f32, f32, BodyHandle)> = Vec::new();
        let mut bricks = Vec::new();
        for c in 0..courses {
            let y = course * (c as f32 + 0.5);
            let mut spans = Vec::new();
            let mut x = -half;
            if c % 2 == 1 {
                spans.push((x, x + pitch * 0.5));
                x += pitch * 0.5;
            }
            while x + pitch <= half + 1e-4 {
                spans.push((x, x + pitch));
                x += pitch;
            }
            if half - x > 0.05 {
                spans.push((x, half));
            }
            let mut row = Vec::new();
            let mut left: Option<BodyHandle> = None;
            for (x0, x1) in spans {
                let brick = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new((x1 - x0) * 0.5 - GAP, course * 0.5, depth * 0.5)), 1900.0).with_position(Vec3::new((x0 + x1) * 0.5, y, 0.0)).with_friction(0.8));
                if let Some(l) = left {
                    world.add_joint(l, brick, joint(Vec3::new(x0, y, 0.0), Vec3::X, course - 0.01));
                }
                if c == 0 {
                    world.add_joint(footing, brick, joint(Vec3::new((x0 + x1) * 0.5, 0.0, 0.0), Vec3::Y, x1 - x0));
                }
                for &(b0, b1, under) in &below {
                    let (lo, hi) = (x0.max(b0), x1.min(b1));
                    if hi - lo > 0.02 {
                        world.add_joint(under, brick, joint(Vec3::new((lo + hi) * 0.5, y - course * 0.5, 0.0), Vec3::Y, hi - lo));
                    }
                }
                row.push((x0, x1, brick));
                bricks.push(brick);
                left = Some(brick);
            }
            below = row;
        }
        bricks
    }

    /// A wall 20 units long and 20 courses high, of units `depth` through the wall, with four columns of its bottom
    /// half from `first` on taken out.
    fn opening_wall(first: usize, two_sides: bool, depth: f32) {
        let mut world = World::new();
        world.add_body(Body::new_static(Shape::Plane));
        let foot = world.add_body(Body::new_static(Shape::cuboid(Vec3::new(2.5, 0.1, depth * 0.5 + 0.01))).with_position(Vec3::Y * -0.1));
        let mut bricks = Vec::new();
        let mut laid = Vec::new();
        let mut removed = Vec::new();
        let mortar = |at, normal| {
            let mut joint = JointDesc::ball(at).breakable(20_000.0).bearing(normal, 0.1).breakable_gap(0.012);
            joint.collide_connected = true;
            joint
        };
        for course in 0..20 {
            for column in 0..20 {
                let at = Vec3::new((column as f32 + 0.5) * 0.25 - 2.5, (course as f32 + 0.5) * 0.1, 0.0);
                let mut brick = Body::new_dynamic(Shape::cuboid(Vec3::new(0.125, 0.05, depth * 0.5)), 1900.0)
                    .with_position(at).with_friction(0.8);
                brick.sleep();
                let h = world.add_body(brick);
                let under = if course == 0 { foot } else { bricks[bricks.len() - 20] };
                world.add_joint(under, h, mortar(at - Vec3::Y * 0.05, Vec3::Y));
                if column > 0 {
                    world.add_joint(*bricks.last().unwrap(), h, mortar(at - Vec3::X * 0.125, Vec3::X));
                }
                if course < 10 && (first..first + 4).contains(&column) {
                    removed.push(h);
                }
                bricks.push(h);
                laid.push(at);
            }
        }
        world.bind_bonded(&bricks, BONDED_BLOW);
        world.step(1.0 / 60.0);
        for h in removed {
            world.remove_body(h);
        }
        let edge = first as f32 * 0.25 - 2.5;
        let falling = |at: Vec3| {
            let rise = at.y - 1.0;
            let rake = if two_sides { rise } else { 0.0 };
            rise > 0.0 && at.x > edge + rake && at.x < edge + 1.0 - rake
        };
        for _ in 0..180 {
            world.step(1.0 / 60.0);
            for (&h, &at) in bricks.iter().zip(&laid).filter(|&(_, &at)| !falling(at)) {
                if let Some(b) = world.body(h) {
                    assert!(b.position.distance(at) < 0.005, "standing brick moved from {at} to {}", b.position);
                }
            }
        }
        for (&h, &at) in bricks.iter().zip(&laid).filter(|&(_, &at)| falling(at)) {
            let b = world.body(h).unwrap();
            let supported = b.is_sleeping() || b.aabb().0.y < 0.005
                || world.touching(h).iter().any(|&(_, n, _, impulse)| n.y < -0.1 && impulse > 0.0);
            assert!(world.group_of(h).is_none() && b.position.y < at.y - 0.2 && supported,
                "brick from {at} has not reached the ground or rubble: {} at {} m/s", b.position, b.linear_velocity.length());
        }
    }

    #[test]
    fn a_wall_end_falls_when_its_foot_is_removed() {
        opening_wall(0, false, 0.1);
    }

    #[test]
    fn a_wall_arches_over_an_opening_between_two_feet() {
        opening_wall(8, true, 0.1);
    }

    /// Rubble walls have stones that go further into the wall than they run along it.
    #[test]
    fn a_wall_of_through_stones_arches_over_an_opening() {
        opening_wall(8, true, 0.3);
    }

    #[test]
    fn one_brick_can_corbel_out_half_its_length() {
        let mut world = World::new();
        let mut brick = |x, y| {
            let mut b = Body::new_dynamic(Shape::cuboid(Vec3::new(0.1, 0.05, 0.05)), 1900.0)
                .with_position(Vec3::new(x, y, 0.0));
            b.sleep();
            world.add_body(b)
        };
        let (left, right, top) = (brick(-0.1, 0.05), brick(0.1, 0.05), brick(0.0, 0.15));
        let foot = world.add_body(Body::new_static(Shape::Plane));
        let bed = |x, y| JointDesc::ball(Vec3::new(x, y, 0.0)).breakable(2000.0).bearing(Vec3::Y, 0.1).breakable_gap(0.012);
        world.add_joint(foot, left, bed(-0.1, 0.0));
        world.add_joint(foot, right, bed(0.1, 0.0));
        world.add_joint(left, top, bed(-0.05, 0.1));
        world.add_joint(right, top, bed(0.05, 0.1));
        world.bind_bonded(&[left, right, top], BONDED_BLOW);
        world.remove_body(left);
        for _ in 0..180 {
            world.step(1.0 / 60.0);
            assert!(world.body(top).unwrap().position.distance(Vec3::Y * 0.15) < 0.005);
        }
        assert_eq!(world.group_of(top), world.group_of(right));
        assert!(world.group_of(top).is_some());
    }

    fn bonded_wall(world: &mut World, bond: f32) -> Vec<BodyHandle> {
        let bricks = real_wall(world, 32, bond, HALF_BRICK);
        world.bind_bonded(&bricks, BONDED_BLOW);
        bricks
    }

    fn bow_of(world: &World, bricks: &[BodyHandle]) -> (f32, f32) {
        let z = |b: &BodyHandle| world.body(*b).unwrap().position.z;
        (bricks.iter().map(z).fold(0.0, |m: f32, v| m.max(v.abs())), bricks.iter().map(|b| world.body(*b).unwrap().position.y).fold(f32::MAX, f32::min))
    }

    const HALF_BRICK: f32 = 0.1025;
    /// The engine's bricks fill their slots.
    const GAP: f32 = 0.0;
    /// The engine's `Mortar::LIME` and `Mortar::CEMENT` bonds, Pa.
    const MORTARS: [(&str, f32); 2] = [("lime", 1.8e6), ("cement", 3.2e6)];
    /// What `structures::bond` lets a blow have before it cuts anything loose, J.
    const BONDED_BLOW: f32 = 500.0;

    /// Pushes with `force` along -z on the bricks within a hand's width of `at`.
    fn push_on(world: &mut World, bricks: &[BodyHandle], at: Vec3, force: f32) {
        let hands: Vec<BodyHandle> = bricks.iter().copied().filter(|&b| world.body(b).is_some_and(|b| (b.position - at).length() < 0.2)).collect();
        for &b in &hands {
            let body = world.body_mut(b).unwrap();
            body.wake();
            let p = body.position;
            body.apply_force_at(Vec3::NEG_Z * force / hands.len() as f32, p);
        }
    }

    #[test]
    fn a_brick_wall_left_alone_doesnt_bow() {
        for (name, bond) in MORTARS {
            let mut world = World::new();
            let bricks = bonded_wall(&mut world, bond);
            let mut worst = 0.0f32;
            for _ in 0..600 {
                world.step(1.0 / 60.0);
                worst = worst.max(bow_of(&world, &bricks).0);
            }
            let (_, lowest) = bow_of(&world, &bricks);
            let broke = world.take_broken_joints().len();
            println!("{name}: left alone 10 s, out of plane {:.3} mm at most, lowest brick {:.1} mm below its bed, {broke} joints broke", worst * 1000.0, (0.0375 - lowest) * 1000.0);
            assert!(worst < 0.002 && broke == 0, "{name}: bowed {worst} m, {broke} broke");
        }
    }

    #[test]
    fn a_person_leaning_on_a_brick_wall_barely_moves_it() {
        for (name, bond) in MORTARS {
            let mut world = World::new();
            let bricks = bonded_wall(&mut world, bond);
            let mut worst = 0.0f32;
            for _ in 0..300 {
                push_on(&mut world, &bricks, Vec3::new(0.0, 1.4, 0.0), 300.0);
                world.step(1.0 / 60.0);
                worst = worst.max(bow_of(&world, &bricks).0);
            }
            let broke = world.take_broken_joints().len();
            println!("{name}: 300 N at 1.4 m for 5 s, out of plane {:.3} mm at most, {broke} joints broke", worst * 1000.0);
            assert!(worst < 0.001 && broke == 0, "{name}: moved {worst} m, {broke} broke");
        }
    }

    #[test]
    fn a_loaded_brick_wall_with_returns_doesnt_bow() {
        for (name, bond) in MORTARS {
            let mut world = World::new();
            let mut bricks = real_wall(&mut world, 32, bond, HALF_BRICK);
            let half = 1.9125;
            // a floor's share of 2.8 kN/m along the top, held down by mortar
            let slab = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(half, 0.1, 0.3)), 2400.0).with_position(Vec3::new(0.0, 2.5, 0.0)).with_friction(0.8));
            let bed = |anchor: Vec3, normal: Vec3, w: f32| {
                let mut mortar = JointDesc::ball(anchor).breakable(bond * w * HALF_BRICK).bearing(normal, w.min(HALF_BRICK)).breakable_gap(0.012).tolerates(0.018);
                mortar.collide_connected = true;
                mortar
            };
            let top: Vec<BodyHandle> = bricks.iter().copied().filter(|&b| world.body(b).unwrap().position.y > 2.35).collect();
            for b in top {
                let at = world.body(b).unwrap().position;
                world.add_joint(b, slab, bed(at.with_y(2.4).with_z(0.0), Vec3::Y, 0.225));
            }
            // and a return wall at each end, which the end bricks are bonded to
            for side in [-1.0f32, 1.0] {
                let end = world.add_body(Body::new_static(Shape::cuboid(Vec3::new(0.1, 1.2, 0.5))).with_position(Vec3::new(side * (half - GAP + 0.1), 1.2, 0.4)));
                let ends: Vec<BodyHandle> = bricks.iter().copied().filter(|&b| world.body(b).is_some_and(|b| (b.position.x * side - (half - 0.05)).abs() < 0.2)).collect();
                for b in ends {
                    let at = world.body(b).unwrap().position;
                    world.add_joint(end, b, bed(Vec3::new(side * (half - GAP), at.y, 0.0), Vec3::X * side, 0.065));
                }
            }
            bricks.push(slab);
            world.bind_bonded(&bricks, BONDED_BLOW);
            let mut worst = 0.0f32;
            for _ in 0..600 {
                world.step(1.0 / 60.0);
                worst = worst.max(bow_of(&world, &bricks[..bricks.len() - 1]).0);
            }
            let broke = world.take_broken_joints().len();
            println!("{name}: floor on top and returns at the ends, 10 s: out of plane {:.3} mm at most, {broke} joints broke", worst * 1000.0);
            assert!(worst < 0.002 && broke < 6, "{name}: bowed {worst} m, {broke} broke");
        }
    }

    /// Bricks of `bricks` within 3 cm of where they were laid.
    fn in_place(world: &World, bricks: &[BodyHandle], laid: &[Vec3], within: impl Fn(Vec3) -> bool) -> (usize, usize) {
        let all: Vec<_> = bricks.iter().zip(laid).filter(|(_, &at)| within(at)).collect();
        (all.iter().filter(|(&b, &at)| world.body(b).unwrap().position.distance(at) < 0.03).count(), all.len())
    }

    #[test]
    fn a_sledgehammer_knocks_bricks_out_locally_and_the_wall_stands() {
        for (name, bond) in MORTARS {
            let mut world = World::new();
            let bricks = bonded_wall(&mut world, bond);
            let laid: Vec<Vec3> = bricks.iter().map(|&b| world.body(b).unwrap().position).collect();
            for _ in 0..30 {
                world.step(1.0 / 60.0);
            }
            // a full swing: an 8 kg head with a 6 cm face at 15 m/s, 900 J, on the middle of a brick
            world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(0.03, 0.03, 0.03)), 8.0 / 0.000216).with_position(Vec3::new(0.0, 1.2375, 0.4)).with_velocity(Vec3::NEG_Z * 15.0));
            for _ in 0..180 {
                world.step(1.0 / 60.0);
            }
            let broke = world.take_broken_joints().len();
            let (near_left, near) = in_place(&world, &bricks, &laid, |at| at.x.abs() < 0.5 && (at.y - 1.2).abs() < 0.5);
            let (far_left, far) = in_place(&world, &bricks, &laid, |at| at.x.abs() > 1.0 || (at.y - 1.2).abs() > 1.0);
            println!("{name}: sledgehammer 900 J: {broke} joints broke, {} of {near} bricks within 0.5 m of the blow moved, {} of {far} bricks further out moved", near - near_left, far - far_left);
            assert!(broke > 0, "{name}: no bond gave");
            assert!(near_left < near, "{name}: nothing came out");
            assert!(far_left == far, "{name}: the wall folded: {} bricks moved further out", far - far_left);
        }
    }

    #[test]
    fn a_cannonball_holes_a_brick_wall_with_a_ragged_edge() {
        for (name, bond) in MORTARS {
            let mut world = World::new();
            let bricks = bonded_wall(&mut world, bond);
            let laid: Vec<Vec3> = bricks.iter().map(|&b| world.body(b).unwrap().position).collect();
            for _ in 0..30 {
                world.step(1.0 / 60.0);
            }
            // 190 kg of iron at 35 m/s
            let ball = world.add_body(Body::new_dynamic(Shape::sphere(0.18), 7800.0).with_position(Vec3::new(0.0, 1.2, 0.6)).with_velocity(Vec3::NEG_Z * 35.0));
            for _ in 0..180 {
                world.step(1.0 / 60.0);
            }
            let (near_left, near) = in_place(&world, &bricks, &laid, |at| at.distance(Vec3::new(0.0, 1.2, 0.0)) < 0.4);
            let (far_left, far) = in_place(&world, &bricks, &laid, |at| at.distance(Vec3::new(0.0, 1.2, 0.0)) > 1.5);
            let (ring_left, ring) = in_place(&world, &bricks, &laid, |at| (0.4..1.0).contains(&at.distance(Vec3::new(0.0, 1.2, 0.0))));
            // what came out came out loose, not as a panel
            let slabs = bricks.iter().zip(&laid).filter(|(b, at)| world.body(**b).unwrap().position.distance(**at) > 0.03 && world.group_of(**b).and_then(|g| world.group(g)).is_some_and(|g| g.bodies().count() > 8)).count();
            println!(
                "{name}: cannonball: {} of {near} bricks within 0.4 m out, {} of {ring} from 0.4 to 1 m, {} of {far} beyond 1.5 m moved, {slabs} moved stuck together, ball at z {:.2}",
                near - near_left, ring - ring_left, far - far_left, world.body(ball).unwrap().position.z
            );
            assert!(near_left * 2 < near, "{name}: no hole");
            assert!(ring_left < ring, "{name}: the hole has a clean edge");
            assert!(far_left == far, "{name}: the wall folded");
            assert!(slabs == 0, "{name}: {slabs} bricks came out stuck together");
        }
    }

    /// How many parts of bonded groups are awake.
    fn bonded_awake(world: &World) -> usize {
        world.groups.iter().filter(|(_, g)| g.bonded).flat_map(|(_, g)| g.bodies()).filter(|&h| world.body(h).is_some_and(|b| !b.is_sleeping())).count()
    }

    /// Bricks round where a cannonball lands, cracked by earlier knocks the way `Context::chip` cracks them. The
    /// cracks went right round the middle, which on its own would be held to the rest only by the cracked bricks'
    /// welds: two stiff pieces on a ring of soft joints, which rocked on them for seconds after the blow.
    #[test]
    fn a_wall_cracked_round_where_it_is_holed_settles_like_a_sound_one() {
        for (name, bond) in MORTARS {
            let mut world = World::new();
            let bricks = bonded_wall(&mut world, bond);
            for _ in 0..60 {
                world.step(1.0 / 60.0);
            }
            let hit = Vec3::new(0.0, 1.2, 0.0);
            let ring: Vec<BodyHandle> = bricks.iter().copied().filter(|&b| (0.3..0.6).contains(&world.body(b).unwrap().position.distance(hit))).collect();
            for (seed, &b) in ring.iter().enumerate() {
                let at = world.body(b).unwrap().position + Vec3::Z * 0.05;
                world.split(b, at, crate::Cracking { pieces: 4, chip: 0.03, strength: 2.5e6, grain: Vec3::ONE }, seed as u64);
            }
            world.step(1.0 / 60.0);
            let walls = world.groups.iter().filter(|(_, g)| g.bonded).count();
            for _ in 0..60 {
                world.step(1.0 / 60.0);
            }
            let cracked_awake = bonded_awake(&world);
            world.add_body(Body::new_dynamic(Shape::sphere(0.18), 7800.0).with_position(Vec3::new(0.0, 1.2, 0.6)).with_velocity(Vec3::NEG_Z * 35.0));
            for _ in 0..90 {
                world.step(1.0 / 60.0);
            }
            let holed_awake = bonded_awake(&world);
            println!("{name}: {} bricks cracked, the wall in {walls} stiff pieces, {cracked_awake} of them awake a second later, {holed_awake} awake 1.5 s after the cannonball", ring.len());
            assert_eq!(walls, 1, "{name}: the cracks cut the wall in {walls}");
            assert_eq!(cracked_awake, 0, "{name}: cracking it left {cracked_awake} bonded bodies awake");
            assert_eq!(holed_awake, 0, "{name}: {holed_awake} bonded bodies still awake 1.5 s after the blow");
        }
    }

    /// A rifle round cracking one brick of a wall nobody has disturbed, as `Context::chip` cracks it: the pieces stay
    /// pressed and welded in its place, and the chip it knocks out flies.
    #[test]
    fn a_brick_cracked_in_a_wall_at_rest_leaves_the_wall_at_rest() {
        let mut world = World::new();
        let bricks = bonded_wall(&mut world, MORTARS[0].1);
        for _ in 0..60 {
            world.step(1.0 / 60.0);
        }
        let hit = Vec3::new(0.0, 1.2, 0.0);
        let struck = bricks.iter().copied().min_by(|&a, &b| world.body(a).unwrap().position.distance(hit).total_cmp(&world.body(b).unwrap().position.distance(hit))).unwrap();
        let at = world.body(struck).unwrap().position + Vec3::Z * 0.05;
        let pieces = world.split(struck, at, crate::Cracking { pieces: 4, chip: 0.03, strength: 2.5e6, grain: Vec3::ONE }, 1);
        world.step(1.0 / 60.0);
        let awake = bonded_awake(&world);
        let chip_flies = pieces.iter().filter(|(_, chip)| *chip).all(|(f, _)| world.body(f.body).is_some_and(|b| !b.is_sleeping()));
        println!("a brick cracked into {}: {awake} bonded bodies awake a step later", pieces.len());
        assert_eq!(awake, 0, "cracking one brick woke {awake} of the wall");
        assert!(chip_flies, "the chip was left asleep in the air");
    }

    /// A load hung from a wall on a fixing too weak for it, as a timber tied into a house's stone is when it's been
    /// knocked loose: the fixing gives way and the load falls, and the wall it hung from has lost nothing it stood on.
    #[test]
    fn a_fixing_pulled_out_of_a_wall_at_rest_leaves_the_wall_at_rest() {
        let mut world = World::new();
        let bricks = bonded_wall(&mut world, MORTARS[0].1);
        for _ in 0..60 {
            world.step(1.0 / 60.0);
        }
        let brick = bricks.iter().copied().find(|&b| world.body(b).unwrap().position.y > 1.5).unwrap();
        let at = world.body(brick).unwrap().position + Vec3::Z * HALF_BRICK * 0.5;
        // 50 kg on a fixing that holds 100 N
        let load = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(0.1, 0.1, 0.1)), 6250.0).with_position(at + Vec3::new(0.0, -0.1, 0.1)));
        world.add_joint(brick, load, JointDesc::ball(at).breakable(100.0));
        for _ in 0..30 {
            world.step(1.0 / 60.0);
        }
        let broke = world.take_broken_joints().len();
        let awake = bonded_awake(&world);
        let falling = world.body(load).unwrap().linear_velocity.y;
        println!("a 50 kg load on a 100 N fixing: {broke} joints broke, the load falls at {falling:.2} m/s, {awake} of the wall awake");
        assert_eq!(broke, 1, "the fixing held");
        assert!(falling < -1.0, "the load hung in the air");
        assert_eq!(awake, 0, "the fixing giving way woke {awake} of the wall");
    }

    /// A cannonball through a wall standing on its footing, then a knock on a brick of its top course hard enough to
    /// start it out of its place. What each cuts out of it flies, and the rest of the wall never wakes: it used to be
    /// woken whole by every blow and solved for the 0.6 s it took to fall asleep again, which was what a wrecked house
    /// cost most in.
    #[test]
    fn a_blow_on_a_wall_on_its_footing_wakes_only_what_it_cuts_out() {
        let mut world = World::new();
        let bricks = bonded_wall(&mut world, MORTARS[0].1);
        for _ in 0..60 {
            world.step(1.0 / 60.0);
        }
        world.add_body(Body::new_dynamic(Shape::sphere(0.18), 7800.0).with_position(Vec3::new(0.0, 1.2, 0.6)).with_velocity(Vec3::NEG_Z * 35.0));
        let mut most = 0;
        for _ in 0..30 {
            world.step(1.0 / 60.0);
            most = most.max(bonded_awake(&world));
        }
        let cut = bricks.iter().filter(|&&b| world.body(b).is_some_and(|b| !b.is_sleeping())).count();
        let top = bricks.iter().copied().filter(|&b| world.group_of(b).is_some()).max_by(|&a, &b| world.body(a).unwrap().position.y.total_cmp(&world.body(b).unwrap().position.y)).unwrap();
        let at = world.body(top).unwrap().position + Vec3::Z * HALF_BRICK * 0.5;
        // 5.5 J into a 3.3 kg brick, where the mortar holds one that nothing stands on with 2
        world.apply_impulse(top, Vec3::NEG_Z * 6.0, at);
        world.step(1.0 / 60.0);
        let knocked = world.body(top).is_some_and(|b| !b.is_sleeping()) && world.group_of(top).is_none();
        let awake = bonded_awake(&world);
        println!("a cannonball: {cut} bricks cut out, at most {most} of the wall awake; a knock: the brick started out {knocked}, {awake} of the wall awake");
        assert!(cut > 0, "the cannonball cut nothing out");
        assert_eq!(most, 0, "the cannonball woke {most} of the wall");
        assert!(knocked, "the knocked brick stayed in its place");
        assert_eq!(awake, 0, "the knock woke {awake} of the wall");
    }

    /// A wall standing on its footing with a band 0.6 m wide knocked out of it from top to bottom, as blows can cut
    /// a house in two. The longer part stays asleep as it stood; the end cut off from it wakes to stand or fall on
    /// its own footing, and, standing, falls asleep again. Asleep it would load nothing it's left standing on.
    #[test]
    fn what_a_blow_cuts_off_a_wall_on_its_footing_wakes_and_the_rest_does_not() {
        let mut world = World::new();
        let bricks = bonded_wall(&mut world, MORTARS[0].1);
        for _ in 0..60 {
            world.step(1.0 / 60.0);
        }
        let x = |world: &World, b: BodyHandle| world.body(b).unwrap().position.x;
        let band: Vec<BodyHandle> = bricks.iter().copied().filter(|&b| (0.3..0.9).contains(&x(&world, b))).collect();
        for &b in &band {
            let at = world.body(b).unwrap().position + Vec3::Z * HALF_BRICK * 0.5;
            // 137 J into a 3.3 kg brick, where the mortar and the 31 courses over the lowest hold it with 74
            world.apply_impulse(b, Vec3::NEG_Z * 30.0, at);
        }
        world.step(1.0 / 60.0);
        // the end right of the band, and the rest left of it, leaving out the bricks the band's edges cut through
        let awake = |world: &World, side: std::ops::Range<f32>| bricks.iter().filter(|&&b| side.contains(&x(world, b)) && !world.body(b).unwrap().is_sleeping()).count();
        let (end, rest) = (awake(&world, 0.95..2.0), awake(&world, -2.0..0.25));
        let stood: Vec<f32> = bricks.iter().map(|&b| world.body(b).unwrap().position.y).collect();
        for _ in 0..120 {
            world.step(1.0 / 60.0);
        }
        let fell = bricks.iter().zip(&stood).filter(|&(&b, &y)| !band.contains(&b) && y - world.body(b).unwrap().position.y > 0.05).count();
        let still = awake(&world, 0.95..2.0);
        println!("a band of {} bricks knocked out: {end} of the end cut off awake, {rest} of the rest; 2 s on {fell} dropped, {still} of the end awake", band.len());
        assert!(end > 0, "the end cut off from the wall was left asleep");
        assert_eq!(rest, 0, "{rest} of the rest of the wall woke");
        assert_eq!(fell, 0, "{fell} bricks of the standing ends dropped");
        assert_eq!(still, 0, "{still} of the end still awake 2 s after it stood");
    }

    /// A sign hung from a wall on a ring, left swinging when something knocked the wall.
    #[test]
    fn a_sign_swinging_on_a_wall_doesnt_keep_the_wall_awake() {
        let mut world = World::new();
        let bricks = bonded_wall(&mut world, MORTARS[0].1);
        for _ in 0..60 {
            world.step(1.0 / 60.0);
        }
        let end = bricks.iter().copied().filter(|&b| world.body(b).unwrap().position.y > 1.8).max_by(|&a, &b| world.body(a).unwrap().position.x.total_cmp(&world.body(b).unwrap().position.x)).unwrap();
        let ring = world.body(end).unwrap().position + Vec3::new(0.0, 0.0, 0.3);
        let sign = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(0.2, 0.15, 0.01)), 700.0).with_position(ring + Vec3::new(0.25, -0.25, 0.0)));
        world.add_joint(end, sign, JointDesc::ball(ring));
        world.body_mut(end).unwrap().wake();
        for _ in 0..90 {
            world.step(1.0 / 60.0);
        }
        let swinging = world.body(sign).unwrap().linear_velocity.length();
        let awake = bonded_awake(&world);
        println!("1.5 s after a knock: the sign swings at {swinging:.2} m/s, {awake} of the wall's bricks awake");
        assert!(swinging > 0.3, "the sign stopped");
        assert_eq!(awake, 0, "{awake} bricks kept awake by the sign");
    }

    #[test]
    fn a_brick_wall_with_its_bottom_knocked_out_comes_down() {
        for (name, bond) in MORTARS {
            let mut world = World::new();
            let bricks = bonded_wall(&mut world, bond);
            for _ in 0..30 {
                world.step(1.0 / 60.0);
            }
            for &b in &bricks {
                if world.body(b).unwrap().position.y < 0.15 {
                    world.remove_body(b);
                }
            }
            let left: Vec<BodyHandle> = bricks.iter().copied().filter(|&b| world.body(b).is_some()).collect();
            let top = left.iter().map(|&b| world.body(b).unwrap().position.y).fold(f32::MIN, f32::max);
            for _ in 0..60 {
                world.step(1.0 / 60.0);
            }
            let now = left.iter().map(|&b| world.body(b).unwrap().position.y).fold(f32::MIN, f32::max);
            println!("{name}: bottom two courses gone: the top fell {:.2} m in a second", top - now);
            assert!(top - now > 0.1, "{name}: the wall hung in the air");
        }
    }

    #[test]
    fn a_car_at_ten_metres_a_second_goes_through_a_brick_wall() {
        for (name, bond) in MORTARS {
            let mut world = World::new();
            let bricks = bonded_wall(&mut world, bond);
            let laid: Vec<Vec3> = bricks.iter().map(|&b| world.body(b).unwrap().position).collect();
            let car = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(0.9, 0.7, 2.1)), 1400.0 / 10.6).with_position(Vec3::new(0.0, 0.75, 4.0)).with_velocity(Vec3::NEG_Z * 10.0).with_friction(0.5));
            for _ in 0..240 {
                world.step(1.0 / 60.0);
            }
            let front = world.body(car).unwrap().position.z - 2.1;
            let broke = world.take_broken_joints().len();
            let (path_left, path) = in_place(&world, &bricks, &laid, |at| at.x.abs() < 0.8 && at.y < 1.3);
            // what's left at the ends comes away in stiff pieces, not folded
            let ends: Vec<BodyHandle> = bricks.iter().zip(&laid).filter(|(_, at)| at.x.abs() > 1.2).map(|(&b, _)| b).collect();
            let stiff = ends.iter().filter(|&&b| world.group_of(b).is_some()).count();
            println!("{name}: car at 10 m/s: its front ends {:.2} m past the wall, {broke} of {} joints broke, {} of {path} bricks in its path moved, {stiff} of {} bricks at the ends are still stiff", -front, 1599, path - path_left, ends.len());
            assert!(front < 0.0, "{name}: car stopped {front} m short");
            assert!(path_left * 10 < path, "{name}: {path_left} of {path} bricks in its path stayed");
            assert!(stiff * 10 > ends.len() * 8, "{name}: the wall folded: only {stiff} of {} bricks at the ends are still stiff", ends.len());
        }
    }

    fn paving() -> Laid {
        Laid::new((0..40).map(|k| Body::new_static(Shape::cuboid(Vec3::new(0.5, 0.1, 5.0))).with_position(Vec3::new(k as f32, -0.1, 0.0))).collect())
    }

    #[test]
    fn a_piece_of_ground_thats_laid_holds_things_up_and_goes_again() {
        let mut world = World::new();
        world.add_body(Body::new_static(Shape::Plane).with_position(Vec3::Y * -20.0));
        let (piece, slabs) = world.lay(paving(), &(0..40).collect::<Vec<u64>>());
        let ball = world.add_body(Body::new_dynamic(Shape::sphere(0.2), 1000.0).with_position(Vec3::new(7.0, 0.6, 0.0)));
        for _ in 0..90 {
            world.step(1.0 / 60.0);
        }
        assert!((world.body(ball).unwrap().position.y - 0.2).abs() < 0.02, "it went through to {}", world.body(ball).unwrap().position);
        assert_eq!(world.body(slabs[7]).unwrap().user_data, 7);
        let under = |world: &World| world.raycast(Vec3::new(20.0, 2.0, 0.0), Vec3::NEG_Y, 40.0).map(|hit| hit.body);
        assert_eq!(under(&world), Some(slabs[20]));

        // one of them broken, as many others put in and taken out as have the tree over the rest made again, and its slot used
        world.remove_body(slabs[20]);
        for k in 0..OUTSIDE_BVH + 100 {
            world.add_body(Body::new_static(Shape::sphere(0.1)).with_position(Vec3::new(k as f32, 50.0, 0.0)));
        }
        world.step(1.0 / 60.0);
        assert!(under(&world).is_some_and(|hit| !slabs.contains(&hit)), "the broken one's still there");
        assert_eq!(world.raycast(Vec3::new(21.0, 2.0, 0.0), Vec3::NEG_Y, 40.0).map(|hit| hit.body), Some(slabs[21]));

        world.remove_body(ball);
        let before = world.body_count();
        world.take_up(piece);
        world.step(1.0 / 60.0);
        assert_eq!(world.body_count(), before - 39);
        assert!(slabs.iter().all(|&slab| world.body(slab).is_none() && !world.is_laid(slab)));
        assert!(world.raycast(Vec3::new(21.0, 2.0, 0.0), Vec3::NEG_Y, 10.0).is_none());
    }

    #[test]
    fn one_of_a_laid_piece_thats_moved_is_found_where_it_went() {
        let mut world = World::new();
        let (piece, slabs) = world.lay(paving(), &[0; 40]);
        world.step(1.0 / 60.0);
        world.body_mut(slabs[3]).unwrap().position.y = 3.0;
        world.refresh_rays();
        let hit = world.raycast(Vec3::new(3.0, 5.0, 0.0), Vec3::NEG_Y, 40.0).unwrap();
        assert!(hit.body == slabs[3] && (hit.point.y - 3.1).abs() < 1e-3, "found at {}", hit.point);
        assert!(!world.is_laid(slabs[3]) && world.is_laid(slabs[4]));
        world.take_up(piece);
        // it's not the piece's any more, and whoever moved it has it
        assert!(world.body(slabs[3]).is_some() && world.body(slabs[4]).is_none());
    }
}
