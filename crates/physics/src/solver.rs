//! Soft-step contact solver (substepping + soft constraints + relax), after Box2D v3.

use glam::{Mat3, Quat, Vec3};
use rayon::prelude::*;
use std::cell::UnsafeCell;
use std::marker::PhantomData;
use std::ops::{Index, Range};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::thread::Thread;

use crate::joint::{Joint, JointHandle};
use crate::HashMap;

pub(crate) const SUBSTEPS: usize = 4;
const MAX_PUSH_SPEED: f32 = 3.0;
const RESTITUTION_THRESHOLD: f32 = 1.0;
const MAX_ANGULAR_SPEED: f32 = 120.0;
/// Nothing in here goes faster than this, m/s, unless it's been pinched into it; bullets aren't bodies.
const MAX_SPEED: f32 = 250.0;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct SolverBody {
    pub v: Vec3,
    pub w: Vec3,
    pub position: Vec3,
    pub rotation: Quat,
    pub inv_mass: f32,
    pub inv_inertia: Mat3,
    pub gravity: Vec3,
    pub force: Vec3,
    pub torque: Vec3,
    pub linear_damping: f32,
    pub angular_damping: f32,
    pub contact_hertz: f32,
    /// Dynamic-and-awake or kinematic. Everything else stays put.
    pub moves: bool,
}

/// A manifold's points, four at most and kept with it: there are thousands to get through every substep.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Points {
    at: [ManifoldPoint; 4],
    count: usize,
}

impl std::ops::Deref for Points {
    type Target = [ManifoldPoint];

    fn deref(&self) -> &[ManifoldPoint] {
        &self.at[..self.count]
    }
}

impl std::ops::DerefMut for Points {
    fn deref_mut(&mut self) -> &mut [ManifoldPoint] {
        &mut self.at[..self.count]
    }
}

impl FromIterator<ManifoldPoint> for Points {
    fn from_iter<T: IntoIterator<Item = ManifoldPoint>>(points: T) -> Points {
        let mut all = Points::default();
        for (slot, point) in all.at.iter_mut().zip(points) {
            *slot = point;
            all.count += 1;
        }
        all
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Softness {
    pub bias_rate: f32,
    pub mass_scale: f32,
    pub impulse_scale: f32,
}

impl Softness {
    pub fn new(hertz: f32, damping_ratio: f32, h: f32) -> Self {
        let omega = 2.0 * std::f32::consts::PI * hertz;
        let a1 = 2.0 * damping_ratio + h * omega;
        let a2 = h * omega * a1;
        let a3 = 1.0 / (1.0 + a2);
        Self { bias_rate: omega / a1, mass_scale: a2 * a3, impulse_scale: a3 }
    }
}

/// The bodies being solved, shared between threads. Constraints are solved in batches in which
/// no two touch the same moving body, so each moving body belongs to one thread at a
/// time. Anything that can't move is only ever read.
pub(crate) struct Bodies<'a> {
    first: *mut SolverBody,
    count: usize,
    held: PhantomData<&'a mut [SolverBody]>,
}

// see above: whoever solves a batch on several threads makes sure no body is in it twice
unsafe impl Sync for Bodies<'_> {}

impl<'a> Bodies<'a> {
    pub fn new(bodies: &'a mut [SolverBody]) -> Bodies<'a> {
        Bodies { first: bodies.as_mut_ptr(), count: bodies.len(), held: PhantomData }
    }

    /// Gives body `i` an impulse through its center and an angular one.
    pub fn push(&self, i: usize, impulse: Vec3, angular: Vec3) {
        if self[i].inv_mass > 0.0 {
            // in bounds, or the line above would have panicked
            let body = unsafe { &mut *self.first.add(i) };
            body.v += impulse * body.inv_mass;
            body.w += body.inv_inertia * angular;
        }
    }
}

impl Index<usize> for Bodies<'_> {
    type Output = SolverBody;

    fn index(&self, i: usize) -> &SolverBody {
        assert!(i < self.count);
        unsafe { &*self.first.add(i) }
    }
}

/// Fewer constraints than this aren't sorted into batches, but solved one after another in the order they came: a few
/// dozen are solved in less time than sorting them takes.
pub(crate) const CONTACT_BATCH_SIZE: usize = 96;
pub(crate) const JOINT_BATCH_SIZE: usize = 64;

/// Sorts `contacts` into batches whose members can be solved at the same time, because no two of them
/// touch the same moving body: graph coloring, each taking the first color neither of its bodies has
/// yet. Returns the batches, as ranges of the sorted contacts, which `spare` gives room to sort. What
/// doesn't fit in the colors there are comes last, in batches of one.
pub(crate) fn batches(contacts: &mut Vec<Manifold>, spare: &mut Vec<Manifold>, bodies: &[SolverBody]) -> Vec<Range<usize>> {
    const COLORS: u32 = 48;
    if contacts.len() < CONTACT_BATCH_SIZE {
        // too few to be worth it: one after another, in the order they came, so in batches of one
        return (0..contacts.len()).map(|i| i..i + 1).collect();
    }
    let mut taken = vec![0u64; bodies.len()];
    let mut order: Vec<(u32, u32)> = contacts
        .iter()
        .enumerate()
        .map(|(k, contact)| {
            let (a, b) = contact.indices();
            let moving = [a, b].map(|i| bodies[i].inv_mass > 0.0);
            let used = [a, b].iter().zip(moving).filter(|m| m.1).fold(0, |used, (&i, _)| used | taken[i]);
            let color = used.trailing_ones().min(COLORS);
            if color < COLORS {
                for (i, _) in [a, b].into_iter().zip(moving).filter(|m| m.1) {
                    taken[i] |= 1 << color;
                }
            }
            (color, k as u32)
        })
        .collect();
    order.sort_unstable();
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for (i, (color, _)) in order.iter().enumerate() {
        match ranges.last_mut() {
            Some(last) if *color < COLORS && order[last.start].0 == *color => last.end = i + 1,
            _ => ranges.push(i..i + 1),
        }
    }
    order.par_iter().with_min_len(256).map(|&(_, k)| contacts[k as usize]).collect_into_vec(spare);
    std::mem::swap(contacts, spare);
    ranges
}

pub(crate) fn joint_batches(joints: &mut [(JointHandle, &mut Joint)], body_count: usize) -> Vec<Range<usize>> {
    if joints.len() < JOINT_BATCH_SIZE {
        return (0..joints.len()).map(|i| i..i + 1).collect();
    }
    let mut used = vec![0u64; body_count];
    // The handles are in arena order, and the joint slots already include any rigid-group seats.
    let mut colors = vec![0; joints.last().unwrap().0.index() + 1];
    for (handle, joint) in joints.iter() {
        let (a, b) = joint.indices();
        let color = (used[a] | used[b]).trailing_ones();
        colors[handle.index()] = color;
        if color < u64::BITS {
            used[a] |= 1 << color;
            used[b] |= 1 << color;
        }
    }
    joints.sort_unstable_by_key(|(handle, _)| (colors[handle.index()], handle.index()));
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for (i, (handle, _)) in joints.iter().enumerate() {
        let color = colors[handle.index()];
        match ranges.last_mut() {
            Some(last) if color < u64::BITS && colors[joints[last.start].0.index()] == color => last.end = i + 1,
            _ => ranges.push(i..i + 1),
        }
    }
    ranges
}

/// How many constraints of a batch a thread takes at a time: 16 contacts are about 6 µs of solving, long enough that
/// taking them (one atomic swap) costs nothing much, and short enough that the last thread still at it keeps the
/// others waiting for little.
const BLOCK: usize = 16;

/// Threads kept at hand through a step's substeps, each batch of constraints shared out among them by blocks.
/// Handing each batch to rayon instead woke threads that had gone to sleep since the batch before, which took longer
/// than solving a batch of a few hundred contacts on one core: in `--wreck` the solve took 20 ms a step on every core
/// against 15 on one. A helper waits for the next batch spinning, and takes a block of it with one atomic swap; one
/// that's waited longer than batches usually come apart goes to sleep until the next is put up.
pub(crate) struct Helpers {
    /// What's up to be solved: which batch it is in the top half, its number of blocks in the next sixteen bits and
    /// the next block to take in the bottom sixteen. They change together, so a helper slow to see a batch go can't
    /// take a block of the next one.
    claim: AtomicU64,
    /// Blocks of the batch up that are solved.
    solved: AtomicUsize,
    /// What solves a block of the batch up. It's set before the batch goes up and read only by whoever has taken a
    /// block of it, so never while it's being set again, which waits until every block is solved (see `share`).
    solve: UnsafeCell<Option<&'static (dyn Fn(usize) + Sync)>>,
    finished: AtomicBool,
    /// How many helpers are asleep, or about to be, and every helper's thread, to wake them.
    asleep: AtomicUsize,
    threads: Mutex<Vec<Thread>>,
}

// see `solve`
unsafe impl Sync for Helpers {}

impl Helpers {
    /// Runs `work`, which shares out its batches through `solve_batches`, with helpers waiting on it: as many as the
    /// largest batch, of `largest` constraints, has blocks for besides this thread's.
    pub(crate) fn with<R>(largest: usize, work: impl FnOnce(&Helpers) -> R) -> R {
        let helpers = Helpers {
            claim: AtomicU64::new(0),
            solved: AtomicUsize::new(0),
            solve: UnsafeCell::new(None),
            finished: AtomicBool::new(false),
            asleep: AtomicUsize::new(0),
            threads: Mutex::new(Vec::new()),
        };
        // None for batches too small to share, and eight threads in all at most: a batch after a house comes down is a
        // few hundred contacts, a couple of dozen blocks, and more threads would only take turns waiting at its end
        let count = if largest < 2 * BLOCK { 0 } else { rayon::current_num_threads().min(8).min(largest.div_ceil(BLOCK)) - 1 };
        rayon::in_place_scope(|scope| {
            for _ in 0..count {
                scope.spawn(|_| helpers.help());
            }
            // they're let go however `work` ends, or the scope would wait for them for ever
            struct LetGo<'a>(&'a Helpers);
            impl Drop for LetGo<'_> {
                fn drop(&mut self) {
                    self.0.finished.store(true, Ordering::SeqCst);
                    self.0.wake();
                }
            }
            let _let_go = LetGo(&helpers);
            work(&helpers)
        })
    }

    /// A helper's part: solving blocks as they go up, until it's let go.
    fn help(&self) {
        self.threads.lock().unwrap().push(std::thread::current());
        let mut idle = 0;
        while !self.finished.load(Ordering::Acquire) {
            if self.solve_one() {
                idle = 0;
            } else if idle < SPINS {
                idle += 1;
                std::hint::spin_loop();
            } else if idle < SPINS + YIELDS {
                // whatever else wants the core has it, and this thread is back for the next batch without being woken
                idle += 1;
                std::thread::yield_now();
            } else {
                // A spinning thread is one more wanting a core, and when the machine has none to spare the thread
                // solving alone is the one kept waiting. Counted asleep before looking for work one last time, so a
                // batch put up meanwhile is either seen here or wakes it (see `share`).
                self.asleep.fetch_add(1, Ordering::SeqCst);
                if !self.is_up() && !self.finished.load(Ordering::SeqCst) {
                    std::thread::park();
                }
                self.asleep.fetch_sub(1, Ordering::SeqCst);
                idle = 0;
            }
        }
    }

    /// Whether a block of the batch up is still to be taken.
    fn is_up(&self) -> bool {
        let claim = self.claim.load(Ordering::SeqCst);
        claim & 0xffff < claim >> 16 & 0xffff
    }

    /// Wakes whichever helpers are asleep.
    fn wake(&self) {
        if self.asleep.load(Ordering::SeqCst) > 0 {
            self.threads.lock().unwrap().iter().for_each(Thread::unpark);
        }
    }

    /// Takes the next block of the batch up and solves it, if there's one left.
    fn solve_one(&self) -> bool {
        let mut claim = self.claim.load(Ordering::Acquire);
        loop {
            if claim & 0xffff >= claim >> 16 & 0xffff {
                return false;
            }
            match self.claim.compare_exchange_weak(claim, claim + 1, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => break,
                Err(now) => claim = now,
            }
        }
        // set before the batch went up, and not set again until this block is counted solved
        let solve = unsafe { *self.solve.get() };
        solve.expect("a batch is up")((claim & 0xffff) as usize);
        self.solved.fetch_add(1, Ordering::Release);
        true
    }

    /// Solves blocks `0..blocks` with `solve`, on this thread and whichever helpers are waiting.
    pub(crate) fn share(&self, blocks: usize, solve: &(dyn Fn(usize) + Sync)) {
        assert!(blocks < 1 << 16, "a batch of more blocks than the claim has room for");
        // every block of the batch before is solved, so nothing is reading these
        self.solved.store(0, Ordering::Relaxed);
        // helpers call it only with a block of this batch taken, and this doesn't return until every block is solved
        let solve = unsafe { std::mem::transmute::<&(dyn Fn(usize) + Sync), &'static (dyn Fn(usize) + Sync)>(solve) };
        unsafe { *self.solve.get() = Some(solve) };
        let batch = (self.claim.load(Ordering::Relaxed) >> 32) + 1;
        self.claim.store(batch << 32 | (blocks as u64) << 16, Ordering::SeqCst);
        self.wake();
        while self.solve_one() {}
        while self.solved.load(Ordering::Acquire) < blocks {
            std::hint::spin_loop();
        }
    }
}

/// Constraints that touch no moving body any others do, in the order they'd be solved in among all of them.
#[derive(Default)]
pub(crate) struct Share {
    pub contacts: Vec<u32>,
    pub joints: Vec<u32>,
}

/// Parts the constraints of a step into shares to be solved each by one thread from beginning to end, or nothing if most of them are
/// one heap. A shop full of people, trolleys and what's off the shelves is dozens of things that don't touch, and solving it in
/// batches had every thread wait for all the others a few hundred times a step. It comes out the same to the bit: what's
/// in two shares has nothing to do with each other, and what's in one is solved in the order it was.
pub(crate) fn shares(contacts: &[Manifold], joints: &[(JointHandle, &mut Joint)], bodies: &[SolverBody]) -> Option<Vec<Share>> {
    const SHARES: usize = 16;
    /// Fewer than this are solved by one thread before another's woken.
    const FEW: usize = 160;
    /// One heap of no more than this is a share like any other.
    const HEAP: usize = 192;
    let total = contacts.len() + joints.len();
    if total < FEW {
        return Some(vec![Share { contacts: (0..contacts.len() as u32).collect(), joints: (0..joints.len() as u32).collect() }]);
    }
    let mut root: Vec<u32> = (0..bodies.len() as u32).collect();
    fn find(root: &mut [u32], mut i: u32) -> u32 {
        while root[i as usize] != i {
            root[i as usize] = root[root[i as usize] as usize];
            i = root[i as usize];
        }
        i
    }
    let pairs = || contacts.iter().map(|m| m.indices()).chain(joints.iter().map(|(_, j)| j.indices()));
    let moves = |i: usize| bodies[i].inv_mass > 0.0;
    for (a, b) in pairs().filter(|&(a, b)| moves(a) && moves(b)) {
        let (a, b) = (find(&mut root, a as u32), find(&mut root, b as u32));
        root[a.max(b) as usize] = a.min(b);
    }
    // each constraint's island, by the first of its bodies that moves
    let island: Vec<u32> = pairs().map(|(a, b)| find(&mut root, if moves(a) { a } else { b } as u32)).collect();
    let mut sizes: Vec<(u32, u32)> = Vec::new();
    let mut which = HashMap::default();
    for &i in &island {
        let k = *which.entry(i).or_insert_with(|| {
            sizes.push((0, sizes.len() as u32));
            sizes.len() - 1
        });
        sizes[k].0 += 1;
    }
    let mut order = sizes.clone();
    order.sort_unstable_by(|a, b| b.cmp(a));
    if order[0].0 as usize * 5 > total * 2 && order[0].0 as usize > HEAP {
        return None;
    }
    // the biggest first, each to whichever share has least
    let mut goes = vec![0u32; sizes.len()];
    let mut loads = [0u32; SHARES];
    for (size, k) in order {
        let least = (0..SHARES).min_by_key(|&s| loads[s]).unwrap();
        loads[least] += size;
        goes[k as usize] = least as u32;
    }
    let mut shares: Vec<Share> = (0..SHARES).map(|_| Share::default()).collect();
    for (i, on) in island.iter().enumerate() {
        let share = &mut shares[goes[which[on]] as usize];
        if i < contacts.len() {
            share.contacts.push(i as u32);
        } else {
            share.joints.push((i - contacts.len()) as u32);
        }
    }
    shares.retain(|share| !share.contacts.is_empty() || !share.joints.is_empty());
    Some(shares)
}

/// Things several threads work on at once, each on its own.
pub(crate) struct Parted<T>(*mut T, usize);

unsafe impl<T: Send> Sync for Parted<T> {}

impl<T> Parted<T> {
    pub(crate) fn new(items: &mut [T]) -> Parted<T> {
        Parted(items.as_mut_ptr(), items.len())
    }

    /// # Safety
    /// Nobody else may have the `i`th at the same time.
    #[allow(clippy::mut_from_ref)]
    pub(crate) unsafe fn at(&self, i: usize) -> &mut T {
        assert!(i < self.1);
        &mut *self.0.add(i)
    }
}

/// How long a helper waits for the next batch before it goes to sleep: a thousand spin-loop hints are about 40 µs, longer
/// than the main thread usually solves on its own between two batches, and two thousand yields about a millisecond,
/// longer than between two passes, so it isn't woken for every pass and starting late on it.
const SPINS: u32 = 1000;
const YIELDS: u32 = 2000;

/// Solves `items` a batch at a time, sharing out among `helpers` the batches big enough to be worth it. Which
/// thread solves what changes nothing, since no two of a batch touch the same moving body.
pub(crate) fn solve_batches<T: Send>(helpers: &Helpers, items: &mut [T], batches: &[Range<usize>], solve: impl Fn(usize, &mut T) + Sync) {
    for batch in batches {
        let (start, batch) = (batch.start, &mut items[batch.clone()]);
        if batch.len() < 2 * BLOCK {
            batch.iter_mut().enumerate().for_each(|(i, item)| solve(start + i, item));
            continue;
        }
        // where the batch starts, for the threads sharing it, as an address since a pointer can't be shared
        let (first, count) = (batch.as_mut_ptr() as usize, batch.len());
        helpers.share(count.div_ceil(BLOCK), &|block| {
            for i in block * BLOCK..(block * BLOCK + BLOCK).min(count) {
                // each block is solved by one thread, and `i` is in the batch
                solve(start + i, unsafe { &mut *(first as *mut T).add(i) });
            }
        });
    }
}

pub(crate) fn apply_impulse(bodies: &Bodies, a: usize, b: usize, ra: Vec3, rb: Vec3, p: Vec3) {
    bodies.push(a, -p, -ra.cross(p));
    bodies.push(b, p, rb.cross(p));
}

pub(crate) fn relative_velocity(bodies: &Bodies, a: usize, b: usize, ra: Vec3, rb: Vec3) -> Vec3 {
    let (ba, bb) = (&bodies[a], &bodies[b]);
    bb.v + bb.w.cross(rb) - ba.v - ba.w.cross(ra)
}

pub(crate) fn integrate_velocities(bodies: &mut [SolverBody], active: &[usize], h: f32) {
    for &i in active {
        let b = &mut bodies[i];
        if b.inv_mass > 0.0 {
            b.v += (b.gravity + b.force * b.inv_mass) * h;
            b.w += b.inv_inertia * b.torque * h;
            b.v *= 1.0 / (1.0 + h * b.linear_damping);
            b.w *= 1.0 / (1.0 + h * b.angular_damping);
            b.v = b.v.clamp_length_max(MAX_SPEED);
            let speed = b.w.length();
            if speed > MAX_ANGULAR_SPEED {
                b.w *= MAX_ANGULAR_SPEED / speed;
            }
        }
    }
}

pub(crate) fn integrate_positions(bodies: &mut [SolverBody], active: &[usize], h: f32) {
    for &i in active {
        let b = &mut bodies[i];
        if b.moves {
            b.position += b.v * h;
            b.rotation = (Quat::from_scaled_axis(b.w * h) * b.rotation).normalize();
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ManifoldPoint {
    pub local_a: Vec3,
    pub local_b: Vec3,
    pub separation: f32,
    pub ra: Vec3,
    pub rb: Vec3,
    pub normal_mass: f32,
    pub tangent_mass: [f32; 2],
    pub normal_impulse: f32,
    pub tangent_impulse: [f32; 2],
    pub total_impulse: f32,
    pub relative_velocity: f32,
    pub max_normal_impulse: f32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Manifold {
    pub a: crate::Handle,
    pub b: crate::Handle,
    /// What the two are solved as: themselves, unless they're in a group.
    pub slots: [u32; 2],
    /// Which of them are balls, which touch at their lowest point however fast they spin.
    pub round: [bool; 2],
    pub normal: Vec3,
    pub tangents: [Vec3; 2],
    pub friction: f32,
    pub restitution: f32,
    pub points: Points,
    /// Between two things nothing holds: rubble on rubble.
    pub loose: bool,
}

pub(crate) fn effective_mass(body_a: &SolverBody, body_b: &SolverBody, ra: Vec3, rb: Vec3, dir: Vec3) -> f32 {
    let ka = ra.cross(dir);
    let kb = rb.cross(dir);
    let k = body_a.inv_mass + body_b.inv_mass + ka.dot(body_a.inv_inertia * ka) + kb.dot(body_b.inv_inertia * kb);
    if k > 0.0 { 1.0 / k } else { 0.0 }
}

impl Manifold {
    pub fn indices(&self) -> (usize, usize) {
        (self.slots[0] as usize, self.slots[1] as usize)
    }

    /// Moves what's kept in side `side`'s own space into the space of what it sits in.
    pub fn seat(&mut self, side: usize, seat: &crate::group::Seat) {
        self.slots[side] = seat.slot;
        self.round[side] = false;
        for p in self.points.iter_mut() {
            let local = if side == 0 { &mut p.local_a } else { &mut p.local_b };
            *local = seat.point(*local);
        }
    }

    /// Total normal impulse applied onto `b` (and `-` onto `a`) in the current substep.
    pub fn normal_impulse_vec(&self) -> Vec3 {
        self.normal * self.points.iter().map(|p| p.normal_impulse).sum::<f32>()
    }

    pub fn prepare(&mut self, bodies: &Bodies) {
        let (ia, ib) = self.indices();
        let (a, b) = (&bodies[ia], &bodies[ib]);
        let n = self.normal;
        for p in self.points.iter_mut() {
            p.ra = a.rotation * p.local_a;
            p.rb = b.rotation * p.local_b;
            p.normal_mass = effective_mass(a, b, p.ra, p.rb, n);
            for k in 0..2 {
                p.tangent_mass[k] = effective_mass(a, b, p.ra, p.rb, self.tangents[k]);
            }
            p.relative_velocity = n.dot(relative_velocity(bodies, ia, ib, p.ra, p.rb));
            p.max_normal_impulse = 0.0;
            p.total_impulse = 0.0;
        }
    }

    pub fn warm_start(&self, bodies: &Bodies) {
        let (ia, ib) = self.indices();
        for p in self.points.iter() {
            let impulse =
                self.normal * p.normal_impulse + self.tangents[0] * p.tangent_impulse[0] + self.tangents[1] * p.tangent_impulse[1];
            apply_impulse(bodies, ia, ib, p.ra, p.rb, impulse);
        }
    }

    pub fn solve(&mut self, bodies: &Bodies, soft: Softness, inv_h: f32, use_bias: bool) {
        let (ia, ib) = self.indices();
        let n = self.normal;
        let hertz = bodies[ia].contact_hertz.max(bodies[ib].contact_hertz);
        // no stiffer than a quarter of the substep rate, past which it stops being stable
        let soft = if hertz > 0.0 {
            let damping = if hertz > 35.0 { 6.0 } else { 10.0 };
            Softness::new(hertz.min(0.25 * inv_h), damping, 1.0 / inv_h)
        } else {
            soft
        };

        for p in self.points.iter_mut() {
            let (a, b) = (&bodies[ia], &bodies[ib]);
            // separation tracked from the current poses so substeps see the bodies move apart
            let anchor_a = a.position + if self.round[0] { p.ra } else { a.rotation * p.local_a };
            let anchor_b = b.position + if self.round[1] { p.rb } else { b.rotation * p.local_b };
            let s = n.dot(anchor_b - anchor_a) + p.separation;

            let (bias, mass_scale, impulse_scale) = if s > 0.0 {
                (s * inv_h, 1.0, 0.0)
            } else if use_bias {
                ((soft.bias_rate * s).max(-MAX_PUSH_SPEED), soft.mass_scale, soft.impulse_scale)
            } else {
                (0.0, 1.0, 0.0)
            };

            let vn = n.dot(relative_velocity(bodies, ia, ib, p.ra, p.rb));
            let impulse = -p.normal_mass * mass_scale * (vn + bias) - impulse_scale * p.normal_impulse;
            let accumulated = (p.normal_impulse + impulse).max(0.0);
            let applied = accumulated - p.normal_impulse;
            p.normal_impulse = accumulated;
            p.max_normal_impulse = p.max_normal_impulse.max(applied);
            apply_impulse(bodies, ia, ib, p.ra, p.rb, n * applied);
        }

        for p in self.points.iter_mut() {
            let max_friction = self.friction * p.normal_impulse;
            for k in 0..2 {
                let t = self.tangents[k];
                let vt = t.dot(relative_velocity(bodies, ia, ib, p.ra, p.rb));
                let accumulated = (p.tangent_impulse[k] - p.tangent_mass[k] * vt).clamp(-max_friction, max_friction);
                let applied = accumulated - p.tangent_impulse[k];
                p.tangent_impulse[k] = accumulated;
                apply_impulse(bodies, ia, ib, p.ra, p.rb, t * applied);
            }
        }
    }

    pub fn apply_restitution(&mut self, bodies: &Bodies) {
        if self.restitution == 0.0 {
            return;
        }
        let (ia, ib) = self.indices();
        for p in self.points.iter_mut() {
            if p.relative_velocity > -RESTITUTION_THRESHOLD || p.max_normal_impulse == 0.0 {
                continue;
            }
            let vn = self.normal.dot(relative_velocity(bodies, ia, ib, p.ra, p.rb));
            let impulse = -p.normal_mass * (vn + self.restitution * p.relative_velocity);
            let accumulated = (p.normal_impulse + impulse).max(0.0);
            let applied = accumulated - p.normal_impulse;
            p.normal_impulse = accumulated;
            p.total_impulse += applied;
            apply_impulse(bodies, ia, ib, p.ra, p.rb, self.normal * applied);
        }
    }
}

pub(crate) fn tangent_basis(n: Vec3) -> [Vec3; 2] {
    let t1 = n.any_orthonormal_vector();
    [t1, n.cross(t1)]
}

pub(crate) fn skew(r: Vec3) -> Mat3 {
    Mat3::from_cols(Vec3::new(0.0, r.z, -r.y), Vec3::new(-r.z, 0.0, r.x), Vec3::new(r.y, -r.x, 0.0))
}
