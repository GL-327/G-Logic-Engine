//! People nobody has touched. A full person is sixteen bodies held up by their own muscles and a skin of a hundred
//! thousand triangles, far too much for a hundred of them at once. A puppet is one of them at rest from all that: drawn in
//! poses recorded off the simulated ones (see `gait`), with a single upright shape in the world for others to walk round
//! and bump into. The moment something's about to hit them, or they've reason to do what only a body can, they become a
//! full `Human` where they are, as they are and going as they were (`Context::wake`), and once it's long over and nobody
//! is looking they can go back (`Context::rest`).

use crate::context::{Context, ObjectId};
use crate::face::Eyes;
use crate::figure::{self, Figure, BONES};
use crate::gait::{Gait, Placed, Pose, Skeleton, HIPS};
use crate::hand::Hands;
use crate::human::{self, joint_at, leg_pose, stance, Drawn, Person, Whole, ANKLE, ELBOW, HIP, KNEE, LEFT, NECK, RIGHT, SHOULDER, WRIST};
use crate::player::arm;
use crate::sound::SoundKind;
use crate::witness::Observer;
use crate::workshop::{later, Later};
use glam::{Mat3, Mat4, Quat, Vec3};
use glengine_physics::{Body, BodyHandle, BodyKind, Handle, HashMap, Hull, Rng, Shape};
use glengine_render::{DrawItem, Material, MeshData, MeshMaker};
use rayon::prelude::*;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

pub type PuppetId = Handle;

/// How fast someone gets going and stops, walking and running, m/s², and how fast they turn at most as they walk and
/// where they stand, rad/s.
const GETS_GOING: [f32; 2] = [1.6, 4.5];
const TURNS: [f32; 2] = [2.4, 3.2];
/// The slowest that's a run, m/s.
const RUNS_FROM: f32 = 2.0;

/// Where a hand is wanted: the middle of the fist, how it's turned from hanging at their side, and how closed it is, in
/// their own space: feet at the origin, facing +Z, at their own size.
#[derive(Clone, Copy, Debug)]
pub struct Hold {
    pub at: Vec3,
    pub turn: Quat,
    pub closed: f32,
}

impl Hold {
    /// A hand at `at`, the left (0) or right (1), with its fingers pointing along `fingers` and its palm facing `palm`.
    pub fn new(hand: usize, at: Vec3, fingers: Vec3, palm: Vec3, closed: f32) -> Hold {
        let fingers = fingers.normalize_or(Vec3::NEG_Y);
        let palm = palm.reject_from(fingers).normalize_or(fingers.any_orthonormal_vector());
        // hanging, the fingers point down and the palms face each other
        let across = if hand == 0 { -palm } else { palm };
        Hold { at, turn: Quat::from_mat3(&Mat3::from_cols(across, -fingers, across.cross(-fingers))), closed }
    }
}

/// How they're sitting: how high the seat is, m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat(pub f32);

/// Everything about how a puppet holds itself that changes from one moment to the next. Where each part of it is comes
/// from this alone, so it can be worked out for a step ago as well, to see how each was moving.
#[derive(Clone, Copy)]
struct State {
    /// On the ground under the hips, and which way they face, radians about up from +Z.
    at: Vec3,
    yaw: f32,
    velocity: Vec3,
    /// How fast they're turning, rad/s.
    turning: f32,
    /// How far through a cycle of two steps they are.
    phase: f32,
    /// The hands' places, how far each arm has gone to it (0 to 1), and what they were last told.
    hands: [(Hold, f32); 2],
    /// How the head's turned from the chest: across to the left and down, rad.
    gaze: (f32, f32),
    crouch: f32,
    lean: f32,
    /// How far they've gone to sitting, and the seat's height.
    sat: (f32, f32),
    /// Which leg they're standing on, from the right (-1) to the left (1).
    weight: f32,
    clock: f32,
}

impl State {
    /// `share` of the way here from how they were a step ago, `was`.
    fn since(&self, was: &State, share: f32) -> State {
        let mix = |a: f32, b: f32| a + (b - a) * share;
        let mut s = *self;
        s.at = was.at.lerp(self.at, share);
        s.yaw = was.yaw + round(self.yaw, was.yaw) * share;
        s.phase = (was.phase + ((self.phase - was.phase + 0.5).rem_euclid(1.0) - 0.5) * share).rem_euclid(1.0);
        for ((hand, there), (from, went)) in s.hands.iter_mut().zip(was.hands) {
            hand.at = from.at.lerp(hand.at, share);
            *there = mix(went, *there);
        }
        s.gaze = (mix(was.gaze.0, self.gaze.0), mix(was.gaze.1, self.gaze.1));
        (s.crouch, s.lean, s.weight, s.clock) = (mix(was.crouch, self.crouch), mix(was.lean, self.lean), mix(was.weight, self.weight), mix(was.clock, self.clock));
        s.sat.0 = mix(was.sat.0, self.sat.0);
        s
    }
}

pub struct Puppet {
    pub person: Person,
    figure: Figure,
    scale: f32,
    gait: &'static Gait,
    skeleton: &'static Skeleton,
    /// The velocity they've been told to go at over the ground, and which way to face however they go.
    pub walk: Vec3,
    pub face: Option<Vec3>,
    /// What they're looking at, in the world.
    pub look: Option<Vec3>,
    pub hands: [Option<Hold>; 2],
    /// Down on their haunches, 0 to 1, and bent forward at the waist, rad.
    pub crouch: f32,
    pub lean: f32,
    pub seat: Option<Seat>,
    now: State,
    before: State,
    /// When they next move their weight to the other leg, by `State::clock`, and the leg it's going to.
    shifts: f32,
    leg: f32,
    rng: Rng,
    eyes: Eyes,
    fingers: Hands,
    /// What of them is in the world.
    pub(crate) solid: ObjectId,
    /// How they're being moved over by somebody pushing past, m/s.
    nudged: Vec3,
    /// Steps until the ground under them is next looked for, and how long there's been none.
    looks_down: u32,
    falling: u32,
    /// Where they last had ground under them and weren't inside anything.
    stood: Vec3,
    /// Having walked into something they can't go through, which way is out of it, for how long yet they keep along it, s, and which
    /// side they go by if they were going straight at it.
    barred: Option<(Vec3, f32)>,
    side: f32,
    near: Near,
    /// Which of their figure's meshes they were last drawn with, or none for their own skin.
    level: Option<usize>,
}

/// Someone's own skin and clothes for being seen close to, and the body it's theirs on, ready for if they're wanted.
enum Near {
    Far,
    Making(Later<(Whole, human::Drawn)>),
    Made(Box<Whole>),
}

fn eased(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The angle from `from` to `to`, by the shorter way round.
pub(crate) fn round(to: f32, from: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

impl State {
    fn ahead(&self) -> Vec3 {
        Quat::from_rotation_y(self.yaw) * Vec3::Z
    }
}

impl Puppet {
    /// Whether they're standing about too far from the eye for how they do it to matter.
    fn stands_far_off(&self, eye: Vec3) -> bool {
        const FAR: f32 = 150.0;
        self.walk == Vec3::ZERO && self.now.velocity.length_squared() < 1e-4 && self.now.at.distance_squared(eye) > FAR * FAR
    }

    fn new(ctx: &mut Context, person: Person, at: Vec3, yaw: f32) -> Puppet {
        let scale = person.height / 1.75;
        // an upright shape as wide as they are at the shoulders and as deep as at the chest
        let girth = 1.0 + 0.06 * (person.build.fat as f32 - 1.0);
        let ring = |y: f32| (0..10).map(move |k| {
            let around = k as f32 / 10.0 * TAU;
            Vec3::new(0.23 * around.cos(), y, 0.16 * around.sin() * girth)
        });
        let hull = Hull::from_points(&ring(-0.84).chain(ring(0.84)).map(|p| p * scale).collect::<Vec<_>>()).expect("a prism is a solid");
        let body = Body::new_kinematic(Shape::Hull(Arc::new(hull))).with_position(at + Vec3::Y * 0.89 * scale).with_rotation(Quat::from_rotation_y(yaw));
        let solid = ctx.spawn_with_mesh(body, MeshData::default(), Material::SKIN);
        let mut rng = Rng::new(person.seed ^ 0x90D);
        let gait = Gait::of(&person.build);
        let hanging = |side: f32| Hold { at: Vec3::new(side * 0.22, 0.75, 0.05) * scale, turn: Quat::IDENTITY, closed: 0.22 };
        let now = State {
            at,
            yaw,
            velocity: Vec3::ZERO,
            turning: 0.0,
            phase: rng.f32(),
            hands: [(hanging(1.0), 0.0), (hanging(-1.0), 0.0)],
            gaze: (0.0, 0.0),
            crouch: 0.0,
            lean: 0.0,
            sat: (0.0, 0.5),
            weight: 0.0,
            clock: rng.range(0.0, 30.0),
        };
        Puppet {
            figure: person.figure(),
            scale,
            gait,
            skeleton: Skeleton::of(&person.build),
            walk: Vec3::ZERO,
            face: None,
            look: None,
            hands: [None; 2],
            crouch: 0.0,
            lean: 0.0,
            seat: None,
            now,
            before: now,
            shifts: 0.0,
            leg: 0.0,
            eyes: Eyes::new(person.seed),
            fingers: Hands::new(),
            solid,
            nudged: Vec3::ZERO,
            looks_down: rng.next_u64() as u32 % 6,
            falling: 0,
            stood: at,
            barred: None,
            side: 1.0,
            near: Near::Far,
            level: Some(figure::LEVELS - 1),
            rng,
            person,
        }
    }

    /// On the ground under them, and the way they face.
    pub fn at(&self) -> Vec3 {
        self.now.at
    }

    pub fn ahead(&self) -> Vec3 {
        self.now.ahead()
    }

    pub fn velocity(&self) -> Vec3 {
        self.now.velocity
    }

    /// How far each arm has got to where it's been told to be, 0 to 1.
    pub fn reached(&self) -> [f32; 2] {
        self.now.hands.map(|h| h.1)
    }

    /// Where their eyes are, near enough.
    pub fn eye(&self) -> Vec3 {
        let low = 0.36 * self.now.crouch + 0.45 * self.now.sat.0;
        self.now.at + (Vec3::Y * (1.66 - low) + self.ahead() * 0.08) * self.scale
    }

    /// From their own space to the world.
    pub fn to_world(&self, p: Vec3) -> Vec3 {
        self.now.at + Quat::from_rotation_y(self.now.yaw) * p
    }

    pub fn to_local(&self, p: Vec3) -> Vec3 {
        Quat::from_rotation_y(-self.now.yaw) * (p - self.now.at)
    }

    /// How long the last push somebody was given goes on for, s.
    const PUSHED: f32 = 0.12;

    /// Moves them on by `dt`.
    fn step(&mut self, dt: f32) {
        self.before = self.now;
        let s = &mut self.now;
        s.clock += dt;
        self.barred = self.barred.map(|(out, left)| (out, left - dt)).filter(|b| b.1 > 0.0);
        let mut told = self.walk.with_y(0.0);
        if let Some((out, _)) = self.barred.filter(|b| told.dot(b.0) < 0.0) {
            let along = told - out * told.dot(out);
            told = if along.length() > 0.3 * told.length() { along.normalize() } else { Vec3::Y.cross(out) * self.side } * told.length();
        }
        let towards = self.face.map(|f| f.with_y(0.0)).filter(|f| f.length_squared() > 1e-6).or((told.length() > 0.02).then_some(told));
        // they turn as they go, slower the sharper the turn, as legs only walk ahead
        let mut going = told;
        let mut wanted = 0.0;
        if let Some(towards) = towards {
            let off = round(towards.x.atan2(towards.z), s.yaw);
            let most = TURNS[(s.velocity.length() < 0.3) as usize].max(s.velocity.length() * 1.2);
            wanted = (off * 5.0).clamp(-most, most);
            if self.face.is_none() {
                going = s.ahead() * told.length() * off.cos().max(0.0);
            }
        }
        // nor into it again as they turn
        if let Some((out, _)) = self.barred {
            going -= out * going.dot(out).min(0.0);
        }
        s.turning += (wanted - s.turning) * (1.0 - (-dt * 9.0).exp());
        s.yaw = round(s.yaw + s.turning * dt, 0.0);
        let running = told.length().max(s.velocity.length()) > RUNS_FROM;
        s.velocity += (going - s.velocity).clamp_length_max(GETS_GOING[running as usize] * dt * if going.length() < s.velocity.length() { 1.5 } else { 1.0 });
        s.at += (s.velocity + self.nudged) * dt;
        self.nudged *= (-dt / Self::PUSHED).exp();
        // turning where they stand takes little steps
        let pace = s.velocity.length() / self.scale;
        let steps = pace.max(s.turning.abs() * 0.12);
        if steps > 0.02 {
            let back = if s.velocity.dot(s.ahead()) < -0.05 { -1.0 } else { 1.0 };
            s.phase = (s.phase + back * dt / self.gait.lasts(steps)).rem_euclid(1.0);
        }
        // stood still, they move their weight from one leg to the other now and then
        if s.clock > self.shifts || self.shifts > s.clock + 20.0 {
            self.shifts = s.clock + self.rng.range(4.0, 13.0);
            self.leg = if self.leg > 0.0 { -self.rng.range(0.4, 1.0) } else { self.rng.range(0.4, 1.0) };
        }
        let ease = |to: f32, from: f32, time: f32| from + (to - from) * (1.0 - (-dt / time).exp());
        s.weight = ease(if pace > 0.1 || self.seat.is_some() { 0.0 } else { self.leg }, s.weight, 0.5);
        s.crouch = ease(self.crouch, s.crouch, 0.16);
        s.lean = ease(self.lean, s.lean, 0.2);
        s.sat = (ease(self.seat.is_some() as u8 as f32, s.sat.0, 0.25), self.seat.map_or(s.sat.1, |seat| seat.0));
        for (told, (hold, there)) in self.hands.iter().zip(&mut s.hands) {
            match told {
                Some(to) => {
                    // from wherever the hand was let down to, it goes straight there; from one place to the next, it's
                    // moved over
                    let t = if *there < 0.02 { 1.0 } else { 1.0 - (-dt / 0.09).exp() };
                    *hold = Hold { at: hold.at.lerp(to.at, t), turn: hold.turn.slerp(to.turn, t), closed: hold.closed + (to.closed - hold.closed) * t };
                    *there = (*there + dt / 0.38).min(1.0);
                }
                None => *there = (*there - dt / 0.45).max(0.0),
            }
        }
        // the eyes get there first and the head follows most of the way
        let toward = self.look.map(|at| Quat::from_rotation_y(-s.yaw) * (at - (s.at + Vec3::Y * 1.62 * self.scale)));
        let (across, down) = toward.filter(|t| t.length_squared() > 0.01).map_or((0.0, 0.0), |t| (t.x.atan2(t.z), (-t.y).atan2(t.with_y(0.0).length())));
        let (across, down) = if across.abs() > 2.2 { (0.0, 0.0) } else { (across.clamp(-1.15, 1.15), down.clamp(-0.5, 0.75)) };
        s.gaze = (ease(across, s.gaze.0, 0.17), ease(down, s.gaze.1, 0.17));
        let toward = toward.map(|t| Quat::from_rotation_x(-s.gaze.1) * Quat::from_rotation_y(-s.gaze.0) * t);
        self.eyes.step(true, true, 0.0, toward, dt);
        let closed = [0, 1].map(|hand| if s.hands[hand].1 > 0.0 { 0.22 + (s.hands[hand].0.closed - 0.22) * eased(s.hands[hand].1 * 1.4 - 0.4) } else { 0.22 });
        self.fingers.step(closed, dt);
    }

    /// The pose they're in, in their own space at a height of 1.75 m.
    fn pose(&self, s: &State) -> Pose {
        let size = self.scale;
        let pace = (s.velocity.length() / size).max(s.turning.abs() * 0.12);
        let mut pose = self.gait.at(pace, s.phase);
        let still = 1.0 - eased(pace / 0.5);
        // breathing, and never quite still: the chest and hips drift about on different clocks
        let sway = Vec3::new((s.clock * 0.83).sin() + 0.6 * (s.clock * 1.71 + 1.0).sin(), 0.0, (s.clock * 0.61 + 2.0).sin() + 0.5 * (s.clock * 1.37).sin()) * 0.003 * still;
        let breath = (s.clock * TAU / 4.2).sin();
        let bowed = s.lean * 0.45 + s.crouch * 0.35;
        // walking round a bend they lean into it
        let banked = (s.turning * s.velocity.length() / 9.81).clamp(-0.2, 0.2);
        let sat = eased(s.sat.0);
        pose.hips += sway + Vec3::new(0.034 * s.weight * still, -0.006 * s.weight.abs() * still, 0.0);
        pose.hips += Vec3::new(0.0, -0.36 * s.crouch, -0.1 * s.crouch - 0.22 * s.lean * (1.0 - s.crouch * 0.5));
        pose.hips = pose.hips.lerp(Vec3::new(0.0, s.sat.1 / size + 0.095, -0.02), sat);
        pose.turn = Quat::from_rotation_z(-banked - 0.045 * s.weight * still) * Quat::from_rotation_x(bowed * 0.8 - 0.1 * sat) * pose.turn;
        let bend = |pose: &mut Pose, joint: usize, by: Quat| pose.bends[joint] = (by * pose.bends[joint]).normalize();
        bend(&mut pose, 2, Quat::from_rotation_z(0.03 * s.weight * still) * Quat::from_rotation_x(bowed * 0.55 + 0.05 * sat));
        bend(&mut pose, 1, Quat::from_rotation_z(0.025 * s.weight * still) * Quat::from_rotation_x(bowed * 0.45 - 0.006 * breath));
        // the head stays up as the back bows, and turns to what they're looking at, the shoulders a little with it
        let (across, down) = s.gaze;
        bend(&mut pose, 1, Quat::from_rotation_y(across * 0.18));
        bend(&mut pose, NECK, Quat::from_rotation_y(across * 0.82) * Quat::from_rotation_x(down * 0.85 - bowed * 0.7));
        let planted = still.max(s.crouch).max(sat);
        if planted > 0.001 {
            self.plant(s, &mut pose, planted, sat);
        }
        if s.hands[0].1 > 0.0 || s.hands[1].1 > 0.0 {
            self.reach(s, &mut pose);
        }
        pose
    }

    /// Bends the legs so their feet stay where they stand whatever the hips do over them, `share` of the way from how
    /// walking has them; or out in front of a seat, `sat` of the way to that.
    fn plant(&self, s: &State, pose: &mut Pose, share: f32, sat: f32) {
        let build = &self.person.build;
        for (k, leg) in [LEFT, RIGHT].into_iter().enumerate() {
            let side = [1.0, -1.0][k];
            let (ankle, out) = self.gait.stands[k];
            // down on their haunches the feet come a little apart, one behind the other
            let ankle = ankle + Vec3::new(side * 0.03, 0.0, side * 0.07) * s.crouch;
            let ankle = ankle.lerp(Vec3::new(side * 0.1, 0.09, 0.34), sat);
            let hip = pose.hips + pose.turn * (joint_at(build, leg + HIP) - HIPS);
            let foot = Quat::from_rotation_y(side * out.max(0.06 + 0.1 * sat));
            let [thigh, knee, _] = leg_pose(pose.turn.inverse() * (ankle - hip), 1.0);
            // the knee bends the way the toes point
            let twist = Quat::from_rotation_y(side * 0.12 * (s.crouch + sat).min(1.0));
            let thigh = twist * thigh * stance(build, if k == 0 { 4 } else { 10 }).map_or(Quat::IDENTITY, |place| Quat::from_mat4(&place).inverse());
            let flat = (pose.turn * thigh * knee).inverse() * foot;
            for (joint, bend) in [(HIP, thigh), (KNEE, knee), (ANKLE, flat)] {
                let was = pose.bends[leg + joint];
                pose.bends[leg + joint] = was.lerp(bend, share);
            }
        }
    }

    /// Bends each arm that's been told where to put its hand.
    fn reach(&self, s: &State, pose: &mut Pose) {
        let build = &self.person.build;
        let placed = self.skeleton.placed(pose.hips, pose.turn, &pose.bends, 1.0);
        let (chest, from) = placed[2];
        for (k, side) in [LEFT, RIGHT].into_iter().enumerate() {
            let (hold, there) = s.hands[k];
            if there <= 0.0 {
                continue;
            }
            let shoulder = from + chest * joint_at(build, side + SHOULDER);
            let bends = arm(chest, [1.0, -1.0][k], shoulder, hold.at / self.scale, hold.turn, 1.0);
            let t = eased(there);
            for (joint, bend) in [SHOULDER, ELBOW, WRIST].into_iter().zip(bends) {
                pose.bends[side + joint] = pose.bends[side + joint].slerp(bend, t);
            }
        }
    }

    /// Where each of their segments is in the world.
    fn placed(&self, s: &State) -> [Placed; 16] {
        let pose = self.pose(s);
        let turn = Quat::from_rotation_y(s.yaw);
        self.skeleton.placed(s.at + turn * pose.hips * self.scale, turn * pose.turn, &pose.bends, self.scale)
    }

    fn bones(&self, s: &State) -> [Mat4; BONES] {
        figure::with_hands(&self.skeleton.bones(&self.placed(s), self.scale), &self.eyes.turns(), &self.fingers)
    }
}

impl Context {
    /// Puts someone in the world as a puppet, standing at `at` and facing `facing` (radians about up from +Z).
    pub fn spawn_puppet(&mut self, person: Person, at: Vec3, facing: f32) -> PuppetId {
        let puppet = Puppet::new(self, person, at, facing);
        self.puppets.insert(puppet)
    }

    pub fn puppet(&self, id: PuppetId) -> Option<&Puppet> {
        self.puppets.get(id)
    }

    pub fn puppet_mut(&mut self, id: PuppetId) -> Option<&mut Puppet> {
        self.puppets.get_mut(id)
    }

    pub fn puppets(&self) -> impl Iterator<Item = (PuppetId, &Puppet)> {
        self.puppets.iter()
    }

    /// Makes one man and one woman to be drawn from further off before anything goes on. Till everybody has a mesh of their own the
    /// rest are drawn as these, where nobody would be seen at all for the first ten or twenty seconds.
    pub fn make_stand_ins(&mut self) {
        let mut wanted: Vec<Figure> = Vec::new();
        for (_, puppet) in self.puppets.iter() {
            if !wanted.iter().any(|figure| figure.sex() == puppet.figure.sex()) {
                wanted.push(puppet.figure.clone());
            }
        }
        self.figures.make_now(&mut self.renderer, &wanted);
    }

    /// Whose stand-in a body is, if it's a puppet's.
    pub fn puppet_of(&self, body: BodyHandle) -> Option<PuppetId> {
        let id = self.object_of(body)?;
        self.puppets.iter().find(|(_, p)| p.solid == id).map(|(puppet, _)| puppet)
    }

    /// Has what everybody's drawn as from far off made, whether or not they're in sight, and says how many of them theirs isn't
    /// yet: they're drawn as somebody like them till it is, if there's anybody.
    pub fn make_figures(&mut self) -> usize {
        for (_, puppet) in self.puppets.iter() {
            self.figures.mesh(&mut self.renderer, &puppet.figure, 0, false);
        }
        self.puppets.iter().filter(|(_, puppet)| !self.figures.has(&puppet.figure)).count()
    }

    pub fn remove_puppet(&mut self, id: PuppetId) {
        let Some(puppet) = self.puppets.remove(id) else { return };
        self.despawn(puppet.solid);
        self.put_away(puppet.near);
    }

    /// Lets go of what's kept of someone for being seen close to. There's a lot of it, in a great many pieces, so it's
    /// taken apart out of the way.
    fn put_away(&mut self, near: Near) {
        if let Near::Made(made) = near {
            for object in made.objects() {
                self.despawn(object);
            }
            later(false, move || drop(made));
        }
    }

    /// Makes a puppet a full person, where they stand, in the pose they're in and moving as they were. Returns which of
    /// `humans` they are, or none if their body's still to be made, in which case they're woken as soon as it is.
    pub fn wake(&mut self, id: PuppetId) -> Option<usize> {
        if self.can_wait() && !self.is_made(id) {
            self.wake_all(&[id]);
            return None;
        }
        self.wake_with(id, None)
    }

    /// Wakes several at once. Nobody's body has been made ready for the ones far off, which takes up to a tenth of a second
    /// each, so those are made side by side.
    ///
    /// In play a frame can't wait for them: somebody shot as the shop opened, whose clothes weren't cut yet, held one up for a
    /// second and more. They're woken as soon as they're made instead, and whatever's on its way to them can see that they
    /// aren't yet (`waking_near`).
    fn wake_all(&mut self, ids: &[PuppetId]) {
        if self.can_wait() {
            for &id in ids {
                if self.is_made(id) {
                    self.wake_with(id, None);
                    continue;
                }
                let Some(puppet) = self.puppets.get_mut(id) else { continue };
                if matches!(puppet.near, Near::Far) {
                    puppet.near = Near::Making(make(&puppet.person, self.renderer.maker(), true));
                }
                if !self.waking.contains(&id) {
                    self.waking.push(id);
                }
            }
            return;
        }
        let made: Vec<Option<Whole>> = ids
            .par_iter()
            .map(|&id| self.puppets.get(id).filter(|p| matches!(p.near, Near::Far)).map(|p| Whole::new(&p.person)))
            .collect();
        for (&id, whole) in ids.iter().zip(made) {
            self.wake_with(id, whole);
        }
    }

    fn is_made(&self, id: PuppetId) -> bool {
        self.puppets.get(id).is_some_and(|p| match &p.near {
            Near::Made(_) => true,
            Near::Making(making) => making.get().is_some(),
            Near::Far => false,
        })
    }

    /// Whether anybody there who should have been woken is still being made.
    pub(crate) fn waking_near(&self, from: Vec3, to: Vec3, aside: f32) -> bool {
        !self.waking.is_empty() && self.near_line(from, to, aside).iter().any(|id| self.waking.contains(id))
    }

    /// None if there's no room near them for a person, and they're left as they are.
    fn wake_with(&mut self, id: PuppetId, whole: Option<Whole>) -> Option<usize> {
        let puppet = self.puppets.get_mut(id)?;
        let near = std::mem::replace(&mut puppet.near, Near::Far);
        let (placed, before) = (puppet.placed(&puppet.now), puppet.placed(&puppet.before));
        let (pose, s, stood, person) = (puppet.pose(&puppet.now), puppet.now, puppet.stood, puppet.person.clone());
        // the world takes a step of its own between one and the next, however long that is
        let step = (s.clock - puppet.before.clock).max(1e-4);
        let whole = match near {
            Near::Made(made) => *made,
            Near::Making(making) => making.take().map_or_else(
                |_| Whole::new(&person),
                |(mut made, drawn)| {
                    made.show(self, drawn);
                    made
                },
            ),
            Near::Far => whole.unwrap_or_else(|| Whole::new(&person)),
        };
        // sat down, they're in what they sit on, and are meant to be
        let sits = s.sat.0 > 0.5;
        let Some(aside) = (if sits { Some(Vec3::ZERO) } else { human::room_for(self, &person, &whole, &placed, s.at, stood) }) else {
            let near = if whole.is_shown(self) { Near::Made(Box::new(whole)) } else { Near::Far };
            self.puppets.get_mut(id)?.near = near;
            return None;
        };
        let puppet = self.puppets.remove(id)?;
        self.despawn(puppet.solid);
        let [placed, before] = [placed, before].map(|placed| placed.map(|(turn, from)| (turn, from + aside)));
        let h = human::embody(self, &person, whole, s.at + aside, s.yaw);
        human::place(self, h, &placed, &before, step);
        human::catch_arms(self, h);
        let human = &mut self.humans[h];
        human.flesh.eyes = puppet.eyes;
        human.flesh.hands = puppet.fingers;
        human.carry_on(&pose, (s.velocity.length() > 0.1).then_some(s.velocity), s.phase, s.crouch, s.sat.0 > 0.5);
        self.woken.insert(id, h);
        Some(h)
    }

    /// Where each of somebody's segments is in the world, puppet or not: none if they're gone.
    pub fn limbs(&self, who: Observer) -> Vec<Vec3> {
        match who {
            Observer::Puppet(id) => self.puppets.get(id).map_or(Vec::new(), |p| p.placed(&p.now).iter().map(|placed| placed.1).collect()),
            Observer::Human(h) => (0..16).filter_map(|segment| Some(human::part(self, h, segment)?.1.position)).collect(),
        }
    }

    /// Which of `humans` a puppet that's been woken is now.
    pub fn woken(&self, id: PuppetId) -> Option<usize> {
        self.woken.get(&id).copied()
    }

    /// Wakes every puppet within `reach` of `at`, and says how many that was.
    pub fn wake_near(&mut self, at: Vec3, reach: f32) -> usize {
        self.wake_along(at, at, reach)
    }

    /// Wakes every puppet that comes within `aside` of the straight line from one point to another: anything that's
    /// about to go that way and does what it does to people's flesh has to call this first.
    pub fn wake_along(&mut self, from: Vec3, to: Vec3, aside: f32) -> usize {
        let near = self.near_line(from, to, aside);
        self.wake_all(&near);
        near.iter().filter(|&&id| self.puppets.get(id).is_none()).count()
    }

    fn near_line(&self, from: Vec3, to: Vec3, aside: f32) -> Vec<PuppetId> {
        self.puppets
            .iter()
            .filter(|(_, p)| {
                // how near two lines come: the way it goes, and theirs from the feet to the crown
                let (feet, up) = (p.now.at, Vec3::Y * p.person.height);
                let way = to - from;
                let (a, e, r) = (way.length_squared().max(1e-9), up.length_squared(), from - feet);
                let (b, c, f) = (way.dot(up), way.dot(r), up.dot(r));
                let mut s = ((b * f - c * e) / (a * e - b * b).max(1e-9)).clamp(0.0, 1.0);
                let t = ((b * s + f) / e).clamp(0.0, 1.0);
                s = ((b * t - c) / a).clamp(0.0, 1.0);
                (from + way * s).distance(feet + up * t) < aside
            })
            .map(|(id, _)| id)
            .collect()
    }

    /// Lets someone who's been woken be a puppet again, if there's nothing the matter with them and they're on their feet
    /// with nothing in their hands, going on at the pace they were. They're nobody in `humans` after it; the place is left empty.
    pub fn rest(&mut self, h: usize) -> Option<PuppetId> {
        /// Nearer than this, m, somebody watching would see them settle into another's way of standing.
        const SEEN: f32 = 5.0;
        let human = self.humans.get(h)?;
        if !human.unmarked() || !human.upright() {
            return None;
        }
        let (pose, at, yaw) = human::pose_now(self, h)?;
        // bowled over, they're on their feet only as far as they know
        if (pose.turn * Vec3::Y).y < 0.85 || pose.hips.y - at.y < 0.75 * human.flesh.scale {
            return None;
        }
        let to = at + Vec3::Y - self.camera.position;
        if self.can_wait() && to.length() < SEEN && to.dot(self.camera.forward()) > 0.0 {
            return None;
        }
        let going = human::part(self, h, 0).map_or(Vec3::ZERO, |(_, hips)| hips.linear_velocity.with_y(0.0));
        let feet = [6, 12].map(|foot| human::part(self, h, foot).map_or(at, |(_, foot)| foot.position));
        let human = &self.humans[h];
        let person = human.person.clone();
        let (eyes, hands) = (human.flesh.eyes.clone(), human.flesh.hands);
        human::retire(self, h);
        self.woken.retain(|_, woken| *woken != h);
        let mut puppet = Puppet::new(self, person, at, yaw);
        (puppet.eyes, puppet.fingers) = (eyes, hands);
        if going.length() > 0.3 {
            // at whatever point of a stride has their feet nearest where they are
            puppet.now.velocity = going;
            let off = |phase: f32| {
                let placed = puppet.placed(&State { phase, ..puppet.now });
                placed[6].1.distance_squared(feet[0]) + placed[12].1.distance_squared(feet[1])
            };
            puppet.now.phase = (0..24).map(|k| k as f32 / 24.0).min_by(|a, b| off(*a).total_cmp(&off(*b))).unwrap_or(0.0);
            puppet.walk = going;
            puppet.before = puppet.now;
        }
        Some(self.puppets.insert(puppet))
    }
}

/// Moves every puppet on a step, and wakes those that something's about to hit.
pub(crate) fn step(ctx: &mut Context, dt: f32) {
    if ctx.puppets.is_empty() {
        return;
    }
    let begun = std::time::Instant::now();
    let waking = std::mem::take(&mut ctx.waking);
    ctx.wake_all(&waking);
    let mut steps = Vec::new();
    let eye = ctx.camera.position;
    for (_, puppet) in ctx.puppets.iter_mut().filter(|(_, puppet)| !puppet.stands_far_off(eye)) {
        let phase = puppet.now.phase;
        puppet.step(dt);
        // a foot comes down at the start of a cycle and halfway through
        let now = puppet.now.phase;
        if puppet.now.velocity.length() > 0.3 && (now < phase || (phase < 0.5 && now >= 0.5)) {
            steps.push((puppet.now.at, puppet.now.velocity.length()));
        }
    }
    for (at, speed) in steps.into_iter().filter(|s| s.0.distance_squared(ctx.camera.position) < 14.0 * 14.0) {
        ctx.play_sound(SoundKind::Footstep { hard: true }, at, (0.18 + 0.12 * speed).min(1.0));
    }
    let ids: Vec<PuppetId> = ctx.puppets.iter().map(|(id, _)| id).collect();
    let mut dropped = Vec::new();
    for id in ids {
        let puppet = ctx.puppets.get(id).unwrap();
        let Some(solid) = ctx.objects.get(puppet.solid).and_then(|o| o.body) else { continue };
        if puppet.stands_far_off(eye) {
            if ctx.world.body(solid).is_some_and(|body| body.linear_velocity != Vec3::ZERO || body.angular_velocity != Vec3::ZERO) {
                if let Some(body) = ctx.world.body_mut(solid) {
                    (body.linear_velocity, body.angular_velocity) = (Vec3::ZERO, Vec3::ZERO);
                }
            }
            continue;
        }
        // what's under them now and then: a floor that's gone lets them fall, and they go up and down steps
        if puppet.looks_down == 0 {
            let from = puppet.now.at + Vec3::Y * 0.45;
            // where the ground's away they go by how high it would be, if there's nothing else under them
            let under = ctx.world.raycast_filtered(from, Vec3::NEG_Y, 0.95, |b, body| b != solid && (!body.is_dynamic() || body.mass() > 30.0)).map(|hit| hit.point.y);
            let ground = under.or_else(|| ctx.squares.level(from));
            // Nothing stops them walking into a wall or a planter but whoever's sending them, and a ray from in there meets nothing.
            // Taken for falling, they were woken where they were, and it and they burst apart. In a chair they've just got up from
            // there's a floor under them, and they go on: held back there, they stood like statues for good
            let walled_in = puppet.seat.is_none() && ctx.world.inside_fixed(from).is_some();
            // which way the side of it they came in by faces, if they came in
            let back = (puppet.stood - puppet.now.at).with_y(0.0);
            let out = back.try_normalize().filter(|_| walled_in && ground.is_none() && back.length() > 0.05).map(|back_out| {
                let side = ctx.world.raycast_filtered(from + back, -back_out, back.length(), |_, body| body.kind == BodyKind::Static);
                side.and_then(|hit| hit.normal.with_y(0.0).try_normalize()).unwrap_or(back_out)
            });
            let puppet = ctx.puppets.get_mut(id).unwrap();
            puppet.looks_down = 5;
            match ground {
                None if walled_in => {
                    puppet.falling = 0;
                    // back out of it, and along it from there; put in there to begin with, on till they're out
                    if let Some(out) = out {
                        puppet.nudged = out * back.dot(out) / Puppet::PUSHED;
                        puppet.now.velocity -= out * puppet.now.velocity.dot(out).min(0.0);
                        // come up against it anew, they try the other side
                        puppet.side *= if puppet.barred.is_some() { 1.0 } else { -1.0 };
                        puppet.barred = Some((out, 1.0));
                    }
                }
                Some(y) => {
                    puppet.falling = 0;
                    if !walled_in {
                        puppet.stood = puppet.now.at;
                    }
                    puppet.now.at.y += (y - puppet.now.at.y).clamp(-0.05, 0.05);
                }
                None => puppet.falling += 1,
            }
            if puppet.falling > 1 {
                dropped.push(id);
            }
        } else {
            ctx.puppets.get_mut(id).unwrap().looks_down -= 1;
        }
        let puppet = ctx.puppets.get(id).unwrap();
        let (to, turned) = (puppet.now.at + Vec3::Y * 0.89 * puppet.scale, Quat::from_rotation_y(puppet.now.yaw));
        if let Some(body) = ctx.world.body_mut(solid) {
            body.linear_velocity = (to - body.position) / dt;
            body.angular_velocity = Vec3::Y * round(turned.to_euler(glam::EulerRot::YXZ).0, body.rotation.to_euler(glam::EulerRot::YXZ).0) / dt;
        }
    }
    for id in dropped {
        ctx.wake(id);
    }
    wake_struck(ctx, dt);
    ctx.timings.puppets += begun.elapsed().as_secs_f32();
}

/// Wakes whoever something moving fast enough to hurt is about to run into, a couple of steps before it does, so that
/// it's their own body it meets.
fn wake_struck(ctx: &mut Context, dt: f32) {
    /// Slower than this, m/s, or with less behind it than this, J, it only bumps into them: a packet kicked along the floor or a
    /// trolley left rolling does, and a tin that's been thrown doesn't.
    const SPEED: f32 = 3.0;
    const ENERGY: f32 = 5.0;
    /// A fist or a boot going this much faster than whoever's it is was meant, m/s.
    const MEANT: f32 = 4.0;
    /// People running for a door go at up to this, m/s, and shoulder past each other.
    const RUNNING: f32 = 5.0;
    let mut struck = Vec::new();
    for &handle in ctx.world.awake() {
        let Some(body) = ctx.world.body(handle).filter(|b| b.is_dynamic()) else { continue };
        let speed = body.linear_velocity.length();
        if speed < SPEED || 0.5 * body.mass() * speed * speed < ENERGY {
            continue;
        }
        let (low, high) = body.aabb();
        let sweep = body.linear_velocity * dt * 2.5;
        let (low, high) = (low.min(low + sweep), high.max(high + sweep));
        for (id, puppet) in ctx.puppets.iter() {
            let (at, reach) = (puppet.now.at, Vec3::new(0.3, 0.0, 0.3) * puppet.scale);
            if (at - reach).cmple(high).all() && (at + reach + Vec3::Y * puppet.person.height).cmpge(low).all() {
                // someone running swings their arms and legs as fast as a blow, and means none by it
                let whose = ctx.object_of(handle).and_then(|id| ctx.human_of(id).map(|h| (id, h)));
                let blow = whose.is_none_or(|(limb, h)| {
                    let hips = human::part(ctx, h, 0).map_or(Vec3::ZERO, |(_, hips)| hips.linear_velocity);
                    let segment = ctx.humans[h].flesh.pieces.iter().find(|p| p.object == limb).map(|p| p.segment);
                    let still = match segment {
                        Some(8 | 9 | 14 | 15) => RUNNING,
                        Some(5 | 6 | 11 | 12) => 1.5,
                        _ => 0.0,
                    };
                    hips.length() > RUNNING || (hips.length() < still && (body.linear_velocity - hips).length() > MEANT)
                });
                if blow && !struck.contains(&id) {
                    struck.push(id);
                }
            }
        }
    }
    ctx.wake_all(&struck);
}

/// What the last step of the world had touch each puppet: something hard enough to hurt wakes them, and gives them the
/// push it had, and somebody brushing past moves them over.
pub(crate) fn touched(ctx: &mut Context) {
    /// A push that staggers someone, N·s: a hard shove is about 50, and a trolley run into the back of them at a walk 30.
    const STAGGERS: f32 = 40.0;
    /// The same from somebody running into them, who gives with it.
    const BUMPS: f32 = 120.0;
    if ctx.puppets.is_empty() || ctx.world.contact_events().is_empty() {
        return;
    }
    let solids: HashMap<BodyHandle, PuppetId> = ctx.puppets.iter().filter_map(|(id, p)| Some((ctx.objects.get(p.solid)?.body?, id))).collect();
    let mut struck = Vec::new();
    let mut nudged = Vec::new();
    for event in ctx.world.contact_events() {
        for (body, other, push) in [(event.a, event.b, -event.normal), (event.b, event.a, event.normal)] {
            let Some(&id) = solids.get(&body) else { continue };
            if !ctx.world.body(other).is_some_and(|b| b.is_dynamic()) {
                continue;
            }
            let soft = ctx.object_of(other).and_then(|id| ctx.objects.get(id)).is_some_and(|o| o.bleeds);
            if event.impact.max(event.impulse * 0.5) > if soft { BUMPS } else { STAGGERS } {
                struck.push((id, event.point, push * event.impact.min(200.0)));
            } else {
                nudged.push((id, push * (event.impulse * 0.05).min(0.5)));
            }
        }
    }
    for (id, push) in nudged {
        if let Some(puppet) = ctx.puppets.get_mut(id).filter(|p| p.seat.is_none()) {
            puppet.nudged = (puppet.nudged + push.with_y(0.0)).clamp_length_max(0.9);
        }
    }
    for (id, point, push) in struck {
        let Some(h) = ctx.wake(id) else { continue };
        let parts = ctx.humans[h].parts.iter().filter_map(|&p| ctx.objects.get(p)?.body);
        let nearest = parts.filter_map(|b| Some((ctx.world.body(b)?.position.distance_squared(point), b))).min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, body)) = nearest {
            ctx.world.apply_impulse(body, push, point);
        }
    }
}

/// Everyone's own skin is wanted this near, m, with a little over before it's put back; it's made ready from the first of
/// these, and thrown away past the second, for no more than this many at once.
pub(crate) const OWN_SKIN: (f32, f32) = (3.0, 3.6);
pub(crate) const READY: (f32, f32) = (9.0, 16.0);
const MOST_READY: usize = 14;
/// Fewer in sight than this are posed by one thread. Shared out, a hundred or two are done a third of a millisecond sooner, but
/// the frame waits for whichever thread's last, and with the PC busy one that had lost its core kept it waiting for 11 to 60.
const SHARED_FROM: usize = 160;

/// Works out where everyone's bones are and adds what's to be drawn of them.
pub(crate) fn draw(ctx: &mut Context) {
    let begun = std::time::Instant::now();
    let (eye, fov, ahead) = (ctx.camera.position, ctx.camera.fov_y, ctx.camera.forward());
    let wait = ctx.fixed_steps > 0;
    ready(ctx, eye, wait);
    // someone behind the camera shows only by a shadow, and that not from far
    let out_of_sight = |at: Vec3| (at - eye).dot(ahead) < -1.5 && at.distance(eye) > 12.0;
    let zoomed = (fov * 0.5).tan() / figure::VIEW;
    let share = ctx.share;
    let pose = |(id, p): (PuppetId, &Puppet)| {
        let away = (p.now.at + Vec3::Y).distance(eye) * zoomed;
        let own = matches!(p.near, Near::Made(_)) && away < if p.level.is_none() { OWN_SKIN.1 } else { OWN_SKIN.0 };
        let level = figure::level(away, p.level);
        let shown = p.now.since(&p.before, share);
        (id, (!own).then_some(level), shown.at, p.bones(&shown))
    };
    let seen: Vec<(PuppetId, &Puppet)> = ctx.puppets.iter().filter(|(_, p)| !out_of_sight(p.now.at)).collect();
    let posed: Vec<(PuppetId, Option<usize>, Vec3, [Mat4; BONES])> = if seen.len() < SHARED_FROM { seen.into_iter().map(pose).collect() } else { seen.into_par_iter().with_min_len(8).map(pose).collect() };
    for (id, level, at, bones) in posed {
        let puppet = ctx.puppets.get_mut(id).unwrap();
        puppet.level = level;
        let root = Mat4::from_translation(at);
        match (level, &puppet.near) {
            (None, Near::Made(made)) => {
                for object in made.objects() {
                    if let Some(object) = ctx.objects.get_mut(object) {
                        object.hidden = false;
                        ctx.renderer.set_bones(object.mesh, bones.to_vec());
                    }
                }
            }
            (level, near) => {
                if let Near::Made(made) = near {
                    for object in made.objects() {
                        if let Some(object) = ctx.objects.get_mut(object) {
                            object.hidden = true;
                        }
                    }
                }
                let level = level.unwrap_or(0);
                let Some(mesh) = ctx.figures.mesh(&mut ctx.renderer, &puppet.figure, level, wait) else { continue };
                let inward = root.inverse();
                let first = figure::hang(&puppet.figure.tints, bones.iter().take(if level == 0 { BONES } else { 16 }).map(|b| inward * *b), &mut ctx.bones);
                ctx.figure_items.push(DrawItem {
                    mesh,
                    transform: root,
                    detail_origin: Vec3::ZERO,
                    anatomy: None,
                    crack_front: DrawItem::NO_CRACK,
                    skin: glam::Vec4::ZERO,
                    hangs: Some(first),
                });
            }
        }
    }
    ctx.timings.puppets += begun.elapsed().as_secs_f32();
}

/// Has somebody's body, skin and clothes made in the workshop.
fn make(person: &Person, maker: MeshMaker, wanted: bool) -> Later<(Whole, Drawn)> {
    let person = person.clone();
    later(wanted, move || {
        let mut whole = Whole::new(&person);
        let drawn = whole.drawn(&maker);
        (whole, drawn)
    })
}

/// Has the skin and body of whoever's nearest made ready, and lets go of those who've gone off.
fn ready(ctx: &mut Context, eye: Vec3, wait: bool) {
    // whoever's being looked straight at may be about to be shot, however far off they are, and counts as this much nearer
    const EYED: f32 = 0.14;
    let ahead = ctx.camera.forward();
    let counts = |at: Vec3| {
        let off = at + Vec3::Y * 1.2 - eye;
        let along = off.dot(ahead);
        let aside = (off - ahead * along).length();
        off.length() * if along > 0.0 && aside < 0.8 + 0.02 * along { EYED } else { 1.0 }
    };
    let mut near: Vec<(f32, PuppetId)> = ctx.puppets.iter().map(|(id, p)| (counts(p.now.at), id)).filter(|n| n.0 < READY.1).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    // a few at a time, or a crowd running past has every core at work on people who'll be gone before they're done
    const AT_ONCE: usize = 3;
    let mut making = ctx.puppets.iter().filter(|(_, p)| matches!(p.near, Near::Making(_))).count();
    for (id, puppet) in ctx.puppets.iter().map(|(id, p)| (id, matches!(p.near, Near::Far))).collect::<Vec<_>>() {
        let place = near.iter().position(|n| n.1 == id);
        let away = place.map_or(f32::MAX, |k| near[k].0);
        if puppet && away < READY.0 && place.is_some_and(|k| k < MOST_READY) && (wait || making < AT_ONCE) {
            making += 1;
            let making = make(&ctx.puppets.get(id).unwrap().person, ctx.renderer.maker(), away < 4.5);
            if wait {
                making.wait();
            }
            ctx.puppets.get_mut(id).unwrap().near = Near::Making(making);
        } else if !puppet && place.is_none_or(|k| k >= MOST_READY + 4) && !ctx.waking.contains(&id) {
            let far = std::mem::replace(&mut ctx.puppets.get_mut(id).unwrap().near, Near::Far);
            ctx.put_away(far);
        }
    }
    for (_, id) in near {
        let puppet = ctx.puppets.get_mut(id).unwrap();
        let Near::Making(_) = puppet.near else { continue };
        let Near::Making(making) = std::mem::replace(&mut puppet.near, Near::Far) else { continue };
        match making.take() {
            Ok((mut whole, drawn)) => {
                whole.show(ctx, drawn);
                ctx.puppets.get_mut(id).unwrap().near = Near::Made(Box::new(whole));
            }
            Err(making) => puppet.near = Near::Making(making),
        }
    }
}


#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::cloth::{SHIRT, SHOES, TROUSERS};
    use crate::context::tests::with_test_context;
    use crate::injury::Harm;
    use crate::{Build, FIXED_DT};

    fn someone(build: Build, height: f32) -> Person {
        Person { clothes: vec![TROUSERS, SHIRT, SHOES], ..Person::new(build, height, 9) }
    }

    fn floor(ctx: &mut Context) {
        ctx.clear();
        ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
    }

    fn run(ctx: &mut Context, steps: usize) {
        for _ in 0..steps {
            ctx.time += FIXED_DT;
            ctx.step_physics(FIXED_DT);
        }
    }

    fn bodies(ctx: &Context, h: usize) -> Vec<Body> {
        ctx.humans[h].parts.iter().filter_map(|&p| ctx.world.body(ctx.objects.get(p)?.body?)).cloned().collect()
    }

    /// The lowest of someone's two soles, m.
    fn soles(ctx: &Context, h: usize) -> f32 {
        let flesh = &ctx.humans[h].flesh;
        [6, 12].into_iter().map(|foot| {
            let body = ctx.world.body(ctx.objects.get(flesh.pieces[foot].object).unwrap().body.unwrap()).unwrap();
            let place = body.transform() * Mat4::from_translation(-flesh.pieces[foot].origin) * Mat4::from_scale(Vec3::splat(flesh.scale));
            let side = if foot == 6 { 0.09 } else { -0.09 };
            [-0.055, 0.17].into_iter().map(|z| place.transform_point3(Vec3::new(side, 0.0, z)).y).fold(f32::MAX, f32::min)
        }).fold(f32::MAX, f32::min)
    }

    /// Woken standing, reaching, crouched and at a walk at several moments of a stride, everyone is where they were and
    /// going as they were, has no foot in the floor, is on their feet three seconds later, and nothing flings a limb.
    #[test]
    fn waking_leaves_them_as_they_were_and_on_their_feet() {
        with_test_context(|ctx| {
            let reach = Hold::new(1, Vec3::new(-0.25, 1.35, 0.5), Vec3::new(0.0, 0.2, 1.0), Vec3::NEG_Y, 0.5);
            for (build, height) in [(Build::FIT_MAN, 1.8), (Build::WOMAN, 1.6)] {
                for (what, walk, hold, crouch, steps) in [("standing", 0.0, None, 0.0, 200), ("reaching", 0.0, Some(reach), 0.0, 120), ("crouched", 0.0, None, 1.0, 120), ("walking", 1.2, None, 0.0, 131), ("walking on", 1.2, None, 0.0, 146), ("walking slowly", 0.6, None, 0.0, 160), ("running", 3.6, None, 0.0, 150)] {
                    floor(ctx);
                    let id = ctx.spawn_puppet(someone(build, height), Vec3::ZERO, 0.0);
                    let puppet = ctx.puppet_mut(id).unwrap();
                    (puppet.walk, puppet.hands[1], puppet.crouch) = (Vec3::Z * walk, hold, crouch);
                    run(ctx, steps);
                    let (now, before) = { let p = ctx.puppet(id).unwrap(); (p.placed(&p.now), p.placed(&p.before)) };
                    let h = ctx.wake(id).unwrap();
                    assert!(ctx.puppet(id).is_none() && ctx.woken(id) == Some(h));
                    let there = bodies(ctx, h);
                    let head = |bodies: &[Body]| bodies[3].position;
                    let flesh = &ctx.humans[h].flesh;
                    for (k, body) in there.iter().enumerate() {
                        let at = |placed: &[Placed; 16]| Mat4::from_rotation_translation(placed[k].0, placed[k].1).transform_point3(Skeleton::of(&build).bones(&[(Quat::IDENTITY, Vec3::ZERO); 16], 1.0)[k].transform_point3(flesh.pieces[k].origin / flesh.scale) * flesh.scale);
                        assert!(body.position.distance(at(&now)) < 1e-3, "{what}: segment {k} is {:.1} mm off", body.position.distance(at(&now)) * 1e3);
                        assert!(body.linear_velocity.distance((at(&now) - at(&before)) / FIXED_DT) < 0.05, "{what}: segment {k} goes at {}", body.linear_velocity);
                    }
                    let sunk = soles(ctx, h);
                    assert!(sunk > -0.012, "{what}: a foot is {:.1} mm in the floor", -sunk * 1e3);
                    if walk > 0.0 {
                        ctx.humans[h].walk(Some(Vec3::Z * walk));
                    }
                    let (mut lowest, mut fastest) = (f32::MAX, 0.0f32);
                    for k in 0..180 {
                        ctx.humans[h].crouch(crouch);
                        run(ctx, 1);
                        let now = bodies(ctx, h);
                        lowest = lowest.min(head(&now).y);
                        if k < 12 {
                            let hips = now[0].linear_velocity;
                            fastest = fastest.max(now.iter().enumerate().filter(|(s, _)| ![4, 5, 6, 10, 11, 12].contains(s)).map(|(_, b)| (b.linear_velocity - hips).length()).fold(0.0, f32::max));
                            assert!(soles(ctx, h) > -0.02, "{what}: a foot went {:.1} mm into the floor", -soles(ctx, h) * 1e3);
                        }
                    }
                    let up = height * if crouch > 0.0 { 0.6 } else { 0.86 };
                    assert!(lowest > up, "{:?} {what}: head down to {lowest:.2} m", build.sex);
                    assert!(fastest < if walk > 2.0 { 5.0 } else { 2.2 }, "{:?} {what}: something was flung at {fastest:.1} m/s", build.sex);
                    let went = bodies(ctx, h)[0].position.z - there[0].position.z;
                    // stood still they drift a centimetre or two
                    assert!(went > walk * 1.8 - 0.05, "{what}: went {went:.1} m on in three seconds");
                }
            }
        });
    }

    /// The same round at the same place goes through a puppet as it goes through someone who was whole all along.
    #[test]
    fn a_bullet_does_to_a_puppet_what_it_does_to_anyone() {
        with_test_context(|ctx| {
            for puppet in [false, true] {
                floor(ctx);
                ctx.seed = 5;
                let who = someone(Build::FIT_MAN, 1.75);
                let id = if puppet { Some(ctx.spawn_puppet(who, Vec3::ZERO, 0.0)) } else { None };
                let h = if puppet { None } else { Some(human::spawn_person(ctx, Vec3::ZERO, 0.0, &someone(Build::FIT_MAN, 1.75))) };
                run(ctx, 90);
                ctx.seed = 5;
                let at = Vec3::new(-0.07, 1.31, 0.0);
                ctx.fire(&crate::R9MM, at + Vec3::Z * 4.0, Vec3::NEG_Z, 1.0);
                run(ctx, 4);
                let h = h.or_else(|| ctx.woken(id.unwrap())).expect("the bullet woke them");
                let human = &ctx.humans[h];
                let mut hurt: Vec<String> = human.injuries.iter().filter(|i| i.harm == Harm::Shot).map(|i| human.structures()[i.structure].name.clone()).collect();
                hurt.sort();
                hurt.dedup();
                // which rib it passes goes by a centimetre of how they happen to stand
                for part in ["right lung", "right shoulder blade", "skin of the chest"] {
                    assert!(hurt.iter().any(|name| name == part), "puppet {puppet}: no {part} in {hurt:?}");
                }
                assert!(!human.flesh.carves.is_empty(), "puppet {puppet}: no opening");
            }
        });
    }

    #[test]
    fn a_blade_a_blast_and_a_cannonball_wake_whoever_they_reach_and_nobody_else() {
        with_test_context(|ctx| {
            for what in ["blade", "blast", "ball"] {
                floor(ctx);
                let near = ctx.spawn_puppet(someone(Build::FIT_MAN, 1.75), Vec3::ZERO, 0.0);
                let far = ctx.spawn_puppet(someone(Build::WOMAN, 1.6), Vec3::X * 12.0, 0.0);
                run(ctx, 20);
                match what {
                    "blade" => drop(ctx.slash([Vec3::new(-0.6, 1.2, 0.1), Vec3::new(-0.6, 1.2, 0.6)], [Vec3::new(0.6, 1.2, -0.3), Vec3::new(0.6, 1.2, 0.2)], 30.0)),
                    "blast" => ctx.explode(Vec3::new(0.0, 1.0, 2.5), 0.5),
                    _ => drop(ctx.spawn(Body::new_dynamic(Shape::sphere(0.06), 7200.0).with_position(Vec3::new(0.0, 1.2, 3.0)).with_velocity(Vec3::NEG_Z * 25.0), Material::STEEL)),
                }
                run(ctx, 30);
                let h = ctx.woken(near).unwrap_or_else(|| panic!("the {what} woke nobody"));
                assert!(!ctx.humans[h].injuries.is_empty(), "the {what} did nothing");
                assert!(ctx.puppet(far).is_some(), "the {what} woke someone 12 m off");
            }
        });
    }

    /// In play, where people are made beside the game, what a blast breaks doesn't wait for them, and they get theirs all the same.
    #[test]
    fn a_blast_goes_off_at_once_and_still_reaches_whoever_was_being_made() {
        with_test_context(|ctx| {
            floor(ctx);
            let id = ctx.spawn_puppet(someone(Build::FIT_MAN, 1.75), Vec3::ZERO, 0.0);
            let pane = Body::new_static(Shape::cuboid(Vec3::new(0.5, 0.5, 0.003))).with_position(Vec3::new(0.0, 1.0, 4.0));
            let pane = ctx.spawn_destructible(pane, Material::GLASS, crate::Destructible::glass());
            run(ctx, 20);
            let steps = std::mem::replace(&mut ctx.fixed_steps, 0);
            ctx.in_play = true;
            assert!(ctx.can_wait());
            ctx.begin_frame();
            ctx.queue_explosion(Vec3::new(0.0, 1.0, 2.0), 0.5);
            ctx.work_on_explosions();
            assert!(ctx.objects.get(pane).is_none(), "the window's whole a frame after a blast beside it");
            assert!(ctx.woken(id).is_none(), "they were made in the frame, and the game waited");
            let since = std::time::Instant::now();
            while ctx.woken(id).is_none_or(|h| ctx.humans[h].injuries.is_empty()) {
                assert!(since.elapsed().as_secs() < 60, "the blast never reached them");
                std::thread::sleep(std::time::Duration::from_millis(5));
                ctx.begin_frame();
                ctx.work_on_explosions();
                run(ctx, 1);
            }
            let h = ctx.woken(id).unwrap();
            let away = human::part(ctx, h, 0).unwrap().1.linear_velocity.z;
            assert!(away < -0.3, "it didn't push them: {away} m/s");
            (ctx.in_play, ctx.fixed_steps) = (false, steps);
        });
    }

    /// Everyone in a crowd that's bolted is in the middle of a stride, and was a whole person from then on.
    #[test]
    fn the_unhurt_go_back_without_breaking_their_stride() {
        with_test_context(|ctx| {
            floor(ctx);
            let id = ctx.spawn_puppet(someone(Build::FIT_MAN, 1.75), Vec3::ZERO, 0.0);
            ctx.puppet_mut(id).unwrap().walk = Vec3::Z * 1.4;
            run(ctx, 60);
            let h = ctx.wake(id).unwrap();
            for _ in 0..90 {
                ctx.humans[h].walk(Some(Vec3::Z * 1.4));
                run(ctx, 1);
            }
            let at = human::part(ctx, h, 0).unwrap().1.position;
            let id = ctx.rest(h).expect("they were only walking");
            let puppet = ctx.puppet(id).unwrap();
            assert!(puppet.at().with_y(0.0).distance(at.with_y(0.0)) < 0.05, "they were at {at} and are at {}", puppet.at());
            assert!((puppet.now.velocity.z - 1.4).abs() < 0.35, "they go on at {}", puppet.now.velocity);
            run(ctx, 20);
            assert!(ctx.puppet(id).unwrap().now.velocity.z > 1.0, "they stopped");
        });
    }

    /// Sent into a wall with no ground under it, they stop short of its middle and nobody's woken in it.
    #[cfg(windows)]
    #[test]
    fn walked_into_a_wall_they_come_to_no_harm() {
        with_test_context(|ctx| {
            ctx.clear();
            // no ground under the wall, as there's none under a building's front
            for x in [-5.0, 5.4] {
                ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(5.0, 0.5, 5.0))).with_position(Vec3::new(x, -0.5, 0.0)), Material::CONCRETE);
            }
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(0.2, 2.0, 5.0))).with_position(Vec3::new(0.2, 1.0, 0.0)), Material::CONCRETE);
            let id = ctx.spawn_puppet(Person::new(Build::MAN, 1.75, 3), Vec3::NEG_X, 0.0);
            let mut furthest = f32::MIN;
            for _ in 0..600 {
                ctx.puppet_mut(id).expect("they were woken in it").walk = Vec3::X * 1.4;
                ctx.step_physics(1.0 / 60.0);
                furthest = furthest.max(ctx.puppet(id).map_or(f32::MAX, |p| p.at().x));
            }
            assert!((0.0..0.25).contains(&furthest), "they got {furthest:.2} m into it");
        });
    }

    /// Got up from a chair, or put in a planter to begin with, they go where they're sent; sent aslant into a wall with no ground
    /// under it, they go along it; and sent straight at it they're never still for a second.
    #[cfg(windows)]
    #[test]
    fn in_something_or_up_against_it_nobody_stands_like_a_statue() {
        for (sat, walk) in [(true, Vec3::X), (false, Vec3::X), (false, Vec3::new(1.0, 0.0, 1.0)), (false, Vec3::Z)] {
            with_test_context(|ctx| {
                ctx.clear();
                // the wall's from 2 m on, over the edge of the ground
                ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(20.0, 0.5, 40.0))).with_position(Vec3::new(-18.0, -0.5, 0.0)), Material::CONCRETE);
                ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(0.3, 2.0, 40.0))).with_position(Vec3::new(2.3, 1.0, 0.0)), Material::CONCRETE);
                ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(0.25, 0.25, 0.25))).with_position(Vec3::Y * 0.25), Material::WOOD);
                let id = ctx.spawn_puppet(someone(Build::MAN, 1.75), Vec3::ZERO, 0.0);
                if sat {
                    ctx.puppet_mut(id).unwrap().seat = Some(Seat(0.46));
                    run(ctx, 60);
                    ctx.puppet_mut(id).unwrap().seat = None;
                }
                let (mut last, mut least, mut stirs) = (Vec3::ZERO, f32::MAX, f32::MAX);
                for second in 0..12 {
                    let (from, limbs, mut far, mut stirred) = (last, ctx.limbs(Observer::Puppet(id)), 0.0f32, 0.0f32);
                    for _ in 0..60 {
                        ctx.puppet_mut(id).expect("they were woken").walk = walk.normalize() * 1.4;
                        run(ctx, 1);
                        last = ctx.puppet(id).unwrap().at();
                        far = far.max(last.distance(from));
                        stirred = ctx.limbs(Observer::Puppet(id)).iter().zip(&limbs).map(|(a, b)| a.distance(*b)).fold(stirred, f32::max);
                        assert!(last.x < 2.25, "sent {walk}, they're in the wall at {last}");
                    }
                    // a second to get going in
                    if second > 0 {
                        (least, stirs) = (least.min(far), stirs.min(stirred));
                    }
                }
                // sent straight at it they turn round on the spot now and then, to try the other side
                assert!(stirs > 0.12 && (walk.z == 0.0 || least > 0.5), "sent {walk}, they got {least:.2} m in a second and stirred {stirs:.2}");
                assert!(walk.z == 0.0 || last.z > 6.0, "sent {walk}, they only got to {last}");
            });
        }
    }

    /// Woken inside a wall, they're put beside it and aren't hurt, going at it or stood in it; reaching into a shelf, they're let out
    /// of it; and in something there's no way out of, they're left a puppet.
    #[cfg(windows)]
    #[test]
    fn woken_where_there_is_no_room_nothing_throws_them() {
        const THICK: Vec3 = Vec3::new(0.3, 1.2, 4.0);
        for (half, at, reaches) in [(THICK, Vec3::ZERO, false), (THICK, Vec3::X * 0.2, false), (THICK, Vec3::X * 0.62, true), (Vec3::new(4.0, 2.0, 4.0), Vec3::ZERO, false)] {
            for walk in [Vec3::ZERO, Vec3::NEG_X * 1.4] {
                with_test_context(|ctx| {
                    floor(ctx);
                    ctx.spawn(Body::new_static(Shape::cuboid(half)).with_position(Vec3::Y * half.y), Material::CONCRETE);
                    let id = ctx.spawn_puppet(someone(Build::MAN, 1.75), at, -std::f32::consts::FRAC_PI_2);
                    let puppet = ctx.puppet_mut(id).unwrap();
                    puppet.now.velocity = walk;
                    puppet.before = puppet.now;
                    if reaches {
                        puppet.hands = [Some(Hold::new(0, Vec3::new(0.18, 1.1, 0.55), Vec3::Z, Vec3::NEG_Y, 0.2)); 2];
                        (0..90).for_each(|_| ctx.step_physics(FIXED_DT));
                    }
                    let woken = ctx.wake(id);
                    assert_eq!(woken.is_none(), half.x > 1.0, "at {at} in something {half}");
                    let Some(h) = woken else { return assert!(ctx.puppet(id).is_some()) };
                    let bodies: Vec<BodyHandle> = ctx.humans[h].parts.iter().filter_map(|&p| ctx.objects.get(p)?.body).collect();
                    let mut fastest = 0.0f32;
                    for _ in 0..60 {
                        ctx.step_physics(FIXED_DT);
                        fastest = bodies.iter().filter_map(|&b| ctx.world.body(b)).map(|b| b.linear_velocity.length()).fold(fastest, f32::max);
                    }
                    let hurt: Vec<String> = ctx.humans[h].injury_report().into_iter().filter(|i| !i.contains("bruised")).collect();
                    assert!(hurt.is_empty() && fastest < 6.0, "at {at}, going {walk}: {fastest:.1} m/s, {hurt:?}");
                    let hips = ctx.world.body(bodies[0]).unwrap().position;
                    assert!(hips.x.abs() > half.x && hips.y > 0.7, "at {at}, going {walk}: their hips are at {hips}");
                });
            }
        }
    }

    /// Someone unhurt goes back to being a puppet where they stand, and leaves nothing behind.
    #[cfg(windows)]
    #[test]
    fn the_unhurt_can_go_back() {
        with_test_context(|ctx| {
            floor(ctx);
            let (bare_objects, bare_bodies) = (ctx.objects.len(), ctx.world.body_count());
            let id = ctx.spawn_puppet(someone(Build::FIT_MAN, 1.75), Vec3::new(1.0, 0.0, 2.0), 0.6);
            run(ctx, 30);
            let h = ctx.wake(id).unwrap();
            run(ctx, 120);
            let id = ctx.rest(h).expect("there's nothing the matter with them");
            let puppet = ctx.puppet(id).unwrap();
            assert!(puppet.at().distance(Vec3::new(1.0, 0.0, 2.0)) < 0.08, "they're at {}", puppet.at());
            assert!(round(puppet.now.yaw, 0.6).abs() < 0.1);
            assert!(ctx.humans[h].gone);
            assert_eq!((ctx.objects.len(), ctx.world.body_count()), (bare_objects + 1, bare_bodies + 1));
            run(ctx, 30);
            // and the next one woken takes the place they left
            assert_eq!(ctx.wake(id), Some(h));
            ctx.humans[h].vitals.stop_heart("a test");
            run(ctx, 5);
            assert!(!ctx.humans[h].unmarked() || ctx.rest(h).is_none() || !ctx.humans[h].vitals.alive);
        });
    }
}
