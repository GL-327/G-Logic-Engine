//! What whoever's being played is given that nobody else is. Looked out of, a body that starts late, sways, catches its elbows on
//! the shelves and trips over what's on the floor is one that's fumbled about in. So theirs goes at the speed that's asked of it
//! straight away, slides along what it brushes against, and is held upright and at its height whatever its feet are doing; only a
//! blow that would floor anybody floors them, and they can always get up again (`Rising`).

use crate::context::Context;
use crate::flesh::HEEL_PAD;
use crate::gait::{Pose, Skeleton, HIPS};
use crate::human::{self, Human, ANKLE, ELBOW, HIP, JOINT_COUNT, KNEE, LEFT, NECK, RIGHT, SHOULDER};
use crate::mind::Stance;
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use glengine_physics::{Body, BodyHandle, JointHandle, Shape, World};
use std::f32::consts::TAU;

/// How hard they get going and stop on their feet, m/s², and how hard they can turn in the air. A sprinter's best is about 10;
/// this is what it takes for a key to feel as if it did something.
pub(crate) const GETS_GOING: f32 = 26.0;
const ALOFT: f32 = 7.0;
/// What they put into going on against something that holds them back for longer than this, s: about 600 N of shoving.
const SHOVES: f32 = 7.5;
const HELD_BACK: f32 = 0.12;
/// A blow that would take anybody off their feet changes how fast they're going by this much, m/s: 80 kg of somebody running
/// into them flat out does and one walking into them doesn't (an estimate).
const FLOORS: f32 = 3.0;
/// Blows this close together count as one, s.
const TOGETHER: f32 = 0.12;
/// How much everything but their feet drags on what it brushes against while they're up.
const BRUSHES: f32 = 0.12;

#[derive(Default)]
pub(crate) struct Steadied {
    /// How their trunk was going once this had done with it, before the world's last step.
    went: Option<Vec3>,
    /// The same as they fly, and when that was: their legs have nothing to do with it (see `telekinesis`).
    flew: Option<(Vec3, f32)>,
    /// What they've been knocked by just lately, m/s.
    knocked: Vec3,
    /// How long something's kept them from going as fast as they want, s, and how long there's been no ground under them.
    held_back: f32,
    aloft: f32,
    /// How long it is since they ran into something, s.
    ran_into: f32,
    slides: bool,
    /// What it takes to put each of their joints out, N and N m, for when they're off their feet again.
    gives_at: Vec<(JointHandle, f32, f32)>,
    /// How high their hips are to be, which their eyes go by: it's there before the body is, and without the feet in it.
    pub(crate) rides: Option<f32>,
    /// And how fast that's changing, m/s.
    rising_at: f32,
    /// How long they're still to be let off the ground for, having jumped, s.
    leaps: f32,
    /// What their legs have been pushing the trunk aside by at each step, m/s, which is taken off before it does.
    pushed: Vec3,
    pub(crate) rising: Option<Rising>,
}

impl Steadied {
    /// They've been moved by something of their own doing, which is no blow.
    pub(crate) fn moved(&mut self) {
        self.went = None;
    }

    /// The share of a blow that's whatever pushed them `push`'s way coming at them, of the speed the two met at, m/s, and not
    /// their running at it or jumping onto it. Falling any further, or thrown faster than anybody runs, it's as hard as it is
    /// for anyone.
    pub(crate) fn not_their_doing(&self, met_at: f32, push: Vec3, now: f32) -> f32 {
        const RUNS: f32 = 7.5;
        const DROPS: f32 = 4.5;
        /// How long after they were last flying they count as still going as they were, s.
        const JUST_NOW: f32 = 0.1;
        // however fast they're flying it's them that flies into things: a sign they brushed against broke their skull
        if let Some((flew, _)) = self.flew.filter(|f| now - f.1 < JUST_NOW) {
            return (1.0 + flew.dot(push) / met_at.max(0.1)).clamp(0.0, 1.0);
        }
        let ran = self.went.map_or(Vec3::ZERO, |went| went.with_y(0.0).clamp_length_max(RUNS).with_y(if went.y > -DROPS { went.y.min(0.0) } else { 0.0 }));
        (1.0 + ran.dot(push) / met_at.max(0.1)).clamp(0.0, 1.0)
    }

    /// They're flying, this fast.
    pub(crate) fn flies(&mut self, velocity: Vec3, now: f32) {
        self.moved();
        self.flew = Some((velocity, now));
    }

    /// They've jumped.
    pub(crate) fn leapt(&mut self) {
        self.moved();
        (self.leaps, self.rides) = (0.4, None);
    }
}

/// What's asked of whoever's steadied for a step.
pub(crate) struct Asked<'a> {
    pub(crate) bodies: &'a [BodyHandle],
    /// What rides on the hips, the pelvis first.
    pub(crate) upper: &'a [BodyHandle],
    /// None if they've none to stand on.
    pub(crate) feet: Option<[BodyHandle; 2]>,
    /// How they're to go over the ground, and how high their pelvis is to be over it, m.
    pub(crate) going: Vec3,
    pub(crate) hips_at: f32,
    pub(crate) crouching: bool,
    /// Which way they're bent at the hips, as long as how far, rad.
    pub(crate) bows: Vec3,
    /// How big they are against the 1.75 m reference.
    pub(crate) size: f32,
}

impl Steadied {
    /// Takes the trunk the rest of the way to the speed it's to go at, upright and as high over the ground as it should be, once
    /// the legs have done what they can.
    pub(crate) fn hold_up(&mut self, world: &mut World, asked: Asked, dt: f32) {
        let Asked { bodies, upper, feet, going, hips_at, crouching, bows, size } = asked;
        let Some(pelvis) = upper.first().and_then(|&b| world.body(b)) else { return };
        let (hips, turned, spinning, rising) = (pelvis.position, pelvis.rotation, pelvis.angular_velocity, pelvis.linear_velocity.y);
        let gravity = world.gravity.length();
        // from no higher than a step they could take, or what they're pushing along would be something to climb
        let drop = (hips_at - STEPS_UP).max(0.0) * size;
        let ground = |world: &World, from: Vec3| {
            let from = from - Vec3::Y * drop;
            // nor is something loose that they've run into the side of
            let under = |h: BodyHandle, b: &Body| !bodies.contains(&h) && (!b.is_dynamic() || b.mass() > LOOSE && b.aabb().1.y < from.y);
            // going down, the ground's still as far off as it was: not found, they'd drop as if there were none
            let deep = if crouching { HIPS.y + 0.16 } else { hips_at + 0.16 };
            world.raycast_filtered(from, Vec3::NEG_Y, deep * size - drop, under).map(|hit| hit.point.y)
        };
        // what's a step ahead as well, so that they've begun to go up it by the time they're at it
        let under = ground(world, hips);
        let ahead = ground(world, hips + going.clamp_length_max(1.0) * 0.16);
        self.leaps = (self.leaps - dt).max(0.0);
        let ground = under.filter(|_| self.leaps == 0.0).map(|y| ahead.map_or(y, |a| if a > y && a < y + 0.35 { a } else { y }));
        self.aloft = if ground.is_some() { 0.0 } else { self.aloft + dt };

        // eased into and out of, or each step of a stair would be a start and a stop
        const EASES: f32 = 16.0;
        self.rides = ground.map(|y| {
            let Some(was) = self.rides else {
                self.rising_at = rising;
                return hips.y;
            };
            self.rising_at += (EASES * EASES * (y + hips_at * size - was) - 2.0 * EASES * self.rising_at) * dt;
            was + self.rising_at * dt
        });

        // upright, turning the trunk and what's on it about the hips as one
        let up = turned * Vec3::Y;
        let across = Vec3::Y.cross(going.with_y(0.0)) * 0.012;
        let tips = up.cross(Quat::from_scaled_axis(Vec3::Y.cross(bows)) * (Vec3::Y + across.cross(Vec3::Y)).normalize());
        let spin = ((tips * 14.0 - spinning.with_y(0.0)) * 0.5).clamp_length_max(60.0 * dt);
        for &handle in upper {
            let Some(body) = world.body_mut(handle) else { continue };
            body.linear_velocity += spin.cross(body.position - hips);
            body.angular_velocity += spin;
        }

        let (mass, moving) = upper.iter().filter_map(|&b| world.body(b)).fold((0.0, Vec3::ZERO), |(m, v), b| (m + b.mass(), v + b.linear_velocity * b.mass()));
        let moving = moving / mass;
        let stood = going == Vec3::ZERO && ground.is_some();
        let wanted = match feet {
            // the hips are kept over the feet, or as far back of them as what's bent forward over them needs
            Some(feet) if stood => {
                let middle = feet.iter().filter_map(|&f| world.body(f)).map(|f| f.position).sum::<Vec3>() * 0.5;
                let (by, quick, most) = if bows == Vec3::ZERO { (0.0, 2.0, 0.2) } else { (0.3 * bows.length().sin() * size, 9.0, 1.5) };
                ((middle - bows.normalize_or_zero() * by - hips).with_y(0.0) * quick).clamp_length_max(most)
            }
            _ => going,
        };
        let short = (wanted - moving).with_y(0.0);
        // slowing down isn't being held back
        self.held_back = if ground.is_some() && short.dot(wanted) > 0.5 * wanted.length().max(0.1) { self.held_back + dt } else { (self.held_back - 2.0 * dt).max(0.0) };
        let hard = if ground.is_none() { ALOFT } else if self.held_back > HELD_BACK { SHOVES } else { GETS_GOING * 1.6 };
        self.pushed = if ground.is_some() && self.held_back == 0.0 { (self.pushed + short * 0.25).clamp_length_max(0.45) * 0.97 } else { Vec3::ZERO };
        let push = (short * 0.75 + self.pushed).clamp_length_max(hard * dt);
        // a spring stiffer than their legs', which keeps the hips from riding up on a leg as well as from sinking; stood, it's
        // the legs that hold them unless they're well off
        let lift = self.rides.map_or(0.0, |to| {
            let low = to - hips.y;
            if stood && !crouching && self.rising_at.abs() < 0.05 && (-0.012..0.03).contains(&low) {
                return 0.0;
            }
            // held down as firmly as up, or they ride up over the edge of whatever they push against
            low * 300.0 + (self.rising_at - rising) * 32.0 + gravity
        });
        let lift = lift.clamp(-60.0, 65.0);
        for &handle in bodies.iter().filter(|b| feet.is_none_or(|feet| !feet.contains(b))) {
            if let Some(body) = world.body_mut(handle) {
                body.linear_velocity += push + Vec3::Y * lift * dt;
            }
        }
        self.went = Some(moving + push + Vec3::Y * (lift - gravity) * dt);
    }

    /// While they're up, what they brush against doesn't drag on them, and their arms and shins go by what's fixed: an elbow
    /// behind the upright of a shelf held the rest of them there.
    fn slide(&mut self, ctx: &mut Context, h: usize, on: bool) {
        if self.slides == on {
            return;
        }
        self.slides = on;
        for piece in &ctx.humans[h].flesh.pieces {
            if matches!(piece.segment, 6 | 12) {
                continue;
            }
            if let Some(body) = ctx.objects.get(piece.object).and_then(|o| o.body).and_then(|b| ctx.world.body_mut(b)) {
                body.friction = if on { BRUSHES } else { human::SLIDES };
                body.passes_fixed = on && matches!(piece.segment, 5 | 7..=9 | 11 | 13..=15);
            }
        }
        // nobody puts their own hip out by running: a foot that caught on something held back a trunk that's taken along
        // whatever it weighs, and the leg between them came apart
        if on {
            for &handle in &ctx.humans[h].joints {
                let Some(joint) = ctx.world.joint_mut(handle) else { continue };
                self.gives_at.push((handle, joint.break_force, joint.break_torque));
                (joint.break_force, joint.break_torque) = (f32::INFINITY, f32::INFINITY);
            }
        } else {
            for (handle, force, torque) in self.gives_at.drain(..) {
                if let Some(joint) = ctx.world.joint_mut(handle) {
                    (joint.break_force, joint.break_torque) = (force, torque);
                }
            }
        }
    }
}

/// Lighter than this and loose, kg, something on the floor is kicked aside and not climbed.
const LOOSE: f32 = 9.0;
/// The highest they step up onto anything in one go, m.
const STEPS_UP: f32 = 0.45;

/// What's put into stopping something and throwing it back, against only stopping it.
const BOUNCES: f32 = 1.3;

/// Whether what's happened to someone steadied since the last step would have taken anybody off their feet, in which case they go.
pub(crate) fn feel(ctx: &mut Context, h: usize, dt: f32) {
    let Some(mut steadied) = ctx.humans[h].steadied.take() else { return };
    let up = on_their_feet(&ctx.humans[h]);
    steadied.slide(ctx, h, up);
    if let Some(went) = steadied.went.filter(|_| up) {
        let parts: Vec<BodyHandle> = ctx.humans[h].parts.iter().filter_map(|&p| ctx.objects.get(p)?.body).collect();
        let mass = ctx.humans[h].person.mass;
        // what each thing that touched them did to them, and what of that was its coming at them and not their going at it
        let (mut pushed, mut knocked) = (Vec3::ZERO, Vec3::ZERO);
        for event in ctx.world.contact_events() {
            let (other, from) = match (parts.contains(&event.a), parts.contains(&event.b)) {
                (true, false) => (event.b, -event.normal),
                (false, true) => (event.a, event.normal),
                _ => continue,
            };
            let push = from * event.impulse / mass;
            pushed += push.with_y(0.0);
            let Some(body) = ctx.world.body(other).filter(|b| b.is_dynamic()) else { continue };
            // two people who run into each other both give with it
            let gives = if ctx.object_of(other).and_then(|id| ctx.objects.get(id)).is_some_and(|o| o.bleeds) { 0.35 } else { 1.0 };
            // by itself it can do no more than all its weight does at the speed they met: the rest of what stops somebody who runs
            // into a full trolley is the shelf behind it
            let push = push.clamp_length_max(BOUNCES * body.mass() * event.speed / mass);
            // and what lifts them, a trolley they've got up onto, knocks nobody over
            let push = push.with_y(push.y.min(0.0));
            knocked += push * steadied.not_their_doing(event.speed, from, ctx.time) * gives;
        }
        steadied.ran_into = if pushed.length() > 0.1 { 0.0 } else { steadied.ran_into + dt };
        let trunk = (0..3).filter_map(|s| human::part(ctx, h, s)).fold((0.0, Vec3::ZERO), |(m, v), (_, b)| (m + b.mass(), v + b.linear_velocity * b.mass()));
        // a blast, or anything else that throws them without touching them. What they've just run into reaches the trunk a few
        // steps later, by way of whatever of them met it
        if trunk.0 > 0.0 && steadied.ran_into > 0.15 {
            let thrown = trunk.1 / trunk.0 - went;
            if thrown.length() > 1.5 {
                knocked += thrown;
            }
        }
        steadied.knocked = steadied.knocked * (-dt / TOGETHER).exp() + knocked;
        if steadied.knocked.length() > FLOORS {
            steadied.knocked = Vec3::ZERO;
            ctx.humans[h].mind.floor();
        }
    }
    ctx.humans[h].steadied = Some(steadied);
}

/// The nearest a body comes, seen from above, to a line straight up through `at`, going by what of it is between `low` and
/// `high`. None if none of it is, or it's round the line.
pub(crate) fn nearest_level(body: &Body, at: Vec3, low: f32, high: f32) -> Option<Vec3> {
    let hull = match &body.shape {
        Shape::Hull(hull) => hull,
        Shape::Sphere { radius } => {
            let to = (at - body.position).with_y(0.0);
            let shows = body.position.y + radius > low && body.position.y - radius < high && to.length() > *radius;
            return shows.then(|| body.position + to.normalize() * *radius);
        }
        Shape::Plane => return None,
    };
    // what of it is between the two heights, flattened: corners that are, and where edges go through either
    let corners: Vec<Vec3> = hull.vertices.iter().map(|&v| body.to_world(v)).collect();
    let mut flat: Vec<Vec2> = corners.iter().filter(|c| c.y >= low && c.y <= high).map(|c| c.xz()).collect();
    for face in &hull.faces {
        for (k, &i) in face.indices.iter().enumerate() {
            let (a, b) = (corners[i as usize], corners[face.indices[(k + 1) % face.indices.len()] as usize]);
            flat.extend([low, high].into_iter().filter(|&y| (a.y - y) * (b.y - y) < 0.0).map(|y| a.lerp(b, (y - a.y) / (b.y - a.y)).xz()));
        }
    }
    // its outline, the way round that keeps it on the left (Andrew's chain), and the nearest of that
    flat.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let mut outline: Vec<Vec2> = Vec::with_capacity(flat.len() + 1);
    for back in [false, true] {
        let from = outline.len();
        for k in 0..flat.len() {
            let p = flat[if back { flat.len() - 1 - k } else { k }];
            while outline.len() >= from + 2 && (outline[outline.len() - 1] - outline[outline.len() - 2]).perp_dot(p - outline[outline.len() - 1]) <= 0.0 {
                outline.pop();
            }
            outline.push(p);
        }
        outline.pop();
    }
    let from = at.xz();
    let mut nearest = *flat.first()?;
    let mut within = outline.len() > 2;
    for (k, &a) in outline.iter().enumerate() {
        let side = outline[(k + 1) % outline.len()] - a;
        within &= side.perp_dot(from - a) > 0.0;
        let p = a + side * ((from - a).dot(side) / side.length_squared().max(1e-12)).clamp(0.0, 1.0);
        if p.distance_squared(from) < nearest.distance_squared(from) {
            nearest = p;
        }
    }
    (!within).then_some(Vec3::new(nearest.x, at.y, nearest.y))
}

fn on_their_feet(human: &Human) -> bool {
    !human.limp && !human.seated && human.seized.is_none() && human.mind.stance == Stance::Up
}

/// How long getting up by force takes, s, and how much of that goes on getting their feet under them.
const RISES_IN: f32 = 0.5;
const GATHERS: f32 = 0.45;

/// Somebody being got to their feet whatever they're lying in: taken from how they lay, through a crouch, to standing, with
/// nothing touching them on the way.
pub(crate) struct Rising {
    from: Pose,
    /// On the ground where they'll stand, and which way they'll face, radians about up from +Z.
    spot: Vec3,
    facing: f32,
    gone: f32,
    footing: Footing,
}

/// What's left to be up on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Footing {
    Feet,
    /// One good leg, the left (0) or the right.
    Leg(usize),
    Knees,
    /// Sat on what's left of the hips, or propped on the chest with nothing below it.
    Seat,
    Chest,
}

impl Footing {
    pub(crate) fn of(ctx: &Context, h: usize) -> Footing {
        let human = &ctx.humans[h];
        if human.legs == [true; 2] {
            return Footing::Feet;
        }
        let joined = trunk_and_all(ctx, h);
        let has = |segment: usize| human::part(ctx, h, segment).and_then(|(k, _)| ctx.objects.get(human.flesh.pieces[k].object)?.body).is_some_and(|b| joined.contains(&b));
        match () {
            _ if !has(0) => Footing::Chest,
            _ if human.legs[0] && has(6) => Footing::Leg(0),
            _ if human.legs[1] && has(12) => Footing::Leg(1),
            _ if has(4) && has(10) => Footing::Knees,
            _ => Footing::Seat,
        }
    }

    /// How high the hips ride over the ground, m at a height of 1.75 m, and the fastest anyone gets about like that, m/s.
    fn rides(self) -> (f32, f32) {
        match self {
            Footing::Feet => (HIPS.y, f32::MAX),
            Footing::Leg(_) => (HIPS.y - 0.02, 1.1),
            Footing::Knees => (0.5, 0.6),
            Footing::Seat => (0.13, 0.4),
            Footing::Chest => (-0.13, 0.3),
        }
    }

    /// Bends the legs the way they are, up on that.
    fn legs(self, bends: &mut [Quat; JOINT_COUNT]) {
        for (leg, side) in [LEFT, RIGHT].into_iter().enumerate() {
            let (hip, knee, ankle) = match self {
                Footing::Feet => (0.0, 0.0, 0.0),
                Footing::Leg(good) if good == leg => (0.0, 0.0, 0.0),
                Footing::Leg(_) => (-0.25, 0.9, 0.2),
                Footing::Knees => (0.0, 1.5, 0.6),
                Footing::Seat | Footing::Chest => (-1.3, 0.3, 0.0),
            };
            for (joint, by) in [(HIP, hip), (KNEE, knee), (ANKLE, ankle)] {
                bends[side + joint] = Quat::from_rotation_x(by);
            }
        }
    }
}

/// Everything still joined to their chest.
pub(crate) fn trunk_and_all(ctx: &Context, h: usize) -> Vec<BodyHandle> {
    let flesh = &ctx.humans[h].flesh;
    let chest = flesh.piece_holding(human::HEART).and_then(|p| ctx.objects.get(flesh.pieces[p].object)?.body);
    chest.map_or(Vec::new(), |chest| human::joined_to(ctx, h, chest))
}

/// Gets someone to their feet at once and by force, facing `facing`, from wherever they lie and however much it hurts, and
/// brings them round if they're out. If their legs won't have it they get up as far as they can. False if they're dead, sat in
/// something, or up already.
pub(crate) fn get_up(ctx: &mut Context, h: usize, facing: f32) -> bool {
    let human = &ctx.humans[h];
    if !human.vitals.alive || human.seated || human.gone || !is_down(human) || human.steadied.as_ref().is_none_or(|s| s.rising.is_some()) {
        return false;
    }
    let bodies = trunk_and_all(ctx, h);
    if bodies.is_empty() {
        return false;
    }
    let from = lying(ctx, h, &bodies);
    let footing = Footing::of(ctx, h);
    let spot = room_to_stand(ctx, &bodies, from.hips, footing);
    let human = &mut ctx.humans[h];
    human.vitals.rouse();
    let (hardy, known) = (human.hardy, human.injuries.len());
    human.mind.steel(hardy, known);
    human.limp = false;
    if let Some(steadied) = &mut human.steadied {
        steadied.moved();
        (steadied.knocked, steadied.rides) = (Vec3::ZERO, None);
        steadied.rising = Some(Rising { from, spot, facing, gone: 0.0, footing });
    }
    true
}

/// Whether they're off their feet, or on their way back to them.
pub(crate) fn is_down(human: &Human) -> bool {
    human.limp || human.mind.stance == Stance::Down
}

/// How they lie: a segment that's gone counts as lying along what it hung from.
pub(crate) fn lying(ctx: &Context, h: usize, bodies: &[BodyHandle]) -> Pose {
    let flesh = &ctx.humans[h].flesh;
    let mut found: [Option<(Vec3, Quat, Vec3)>; 16] = [None; 16];
    for piece in &flesh.pieces {
        let body = ctx.objects.get(piece.object).and_then(|o| o.body).filter(|b| bodies.contains(b)).and_then(|b| ctx.world.body(b));
        if let (None, Some(body)) = (found[piece.segment], body) {
            found[piece.segment] = Some((body.position, body.rotation, piece.origin));
        }
    }
    // the hips are where the chest would have them, if they're gone
    let chest = found[2].or(found[1]).unwrap_or_default();
    let hips = found[0].unwrap_or((chest.0 + chest.1 * (HIPS * flesh.scale - chest.2), chest.1, HIPS * flesh.scale));
    let parent = |s: usize| if s < 4 { 0 } else { match (s - 4) % 6 { 0 | 3 => 0, _ => s - 1 } };
    for s in 0..16 {
        if found[s].is_none() {
            found[s] = if s == 0 { Some(hips) } else { found[parent(s)] };
        }
    }
    human::pose_of(&flesh.template.build, flesh.scale, |s| found[s].unwrap_or(hips))
}

/// Somewhere to stand as near `from` as there is: on something, with nothing fixed or heavy where they'd be, and not through a
/// wall from where they lie. Where they lie, if there's nowhere.
fn room_to_stand(ctx: &Context, bodies: &[BodyHandle], from: Vec3, footing: Footing) -> Vec3 {
    /// What they'd shoulder aside getting up, kg.
    const SHIFTS: f32 = 30.0;
    const HALF: f32 = 0.24;
    let stays = |handle: BodyHandle, b: &Body| !bodies.contains(&handle) && (!b.is_dynamic() || b.mass() > SHIFTS || ctx.in_something_built(handle));
    let ground = |at: Vec3, over: f32| ctx.world.raycast_filtered(at + Vec3::Y * over, Vec3::NEG_Y, over + 1.6, |handle, b| stays(handle, b)).filter(|hit| hit.normal.y > 0.7).map(|hit| hit.point);
    let tall = if footing == Footing::Feet { 1.75 } else { 1.0 };
    let free = |at: Vec3| {
        let mut free = true;
        ctx.world.query_aabb(at + Vec3::new(-HALF, 0.3, -HALF), at + Vec3::new(HALF, tall, HALF), |handle| {
            free &= ctx.world.body(handle).is_none_or(|b| matches!(b.shape, Shape::Plane) || !stays(handle, b));
        });
        free
    };
    let here = ground(from, 0.12);
    if let Some(at) = here.filter(|&at| free(at)) {
        return at;
    }
    let mut near: Vec<Vec3> = Vec::new();
    for ring in [0.3, 0.55, 0.8, 1.1, 1.5, 2.0] {
        for k in 0..12 {
            let way = Quat::from_rotation_y(k as f32 / 12.0 * TAU) * Vec3::Z;
            let shut = ctx.world.raycast_filtered(from + Vec3::Y * 0.1, way, ring, |handle, b| !b.is_dynamic() && stays(handle, b)).is_some();
            if !shut {
                near.extend(ground(from + way * ring, 0.6).filter(|&at| free(at)));
            }
        }
        if let Some(&at) = near.first() {
            return at;
        }
    }
    here.unwrap_or(from - Vec3::Y * 0.1)
}

/// Puts everything of theirs that's still joined up, and what's in their hands, out of reach of everything else, or back.
pub(crate) fn let_through(ctx: &mut Context, h: usize, through: bool) {
    let bodies = trunk_and_all(ctx, h);
    let held: Vec<BodyHandle> = ctx.items.iter().filter(|i| i.holder(ctx) == Some(h)).flat_map(|i| [Some(i.object), i.end]).flatten().filter_map(|id| ctx.objects.get(id)?.body).collect();
    for handle in bodies.into_iter().chain(held) {
        if let Some(body) = ctx.world.body_mut(handle) {
            body.untouched = through;
            body.wake();
        }
    }
}

/// One step of getting up. False if they aren't.
pub(crate) fn rise(ctx: &mut Context, h: usize, dt: f32) -> bool {
    let Some(mut rising) = ctx.humans[h].steadied.as_mut().and_then(|s| s.rising.take()) else { return false };
    if rising.gone == 0.0 {
        let_through(ctx, h, true);
    }
    let was = rising.gone;
    rising.gone = (rising.gone + dt).min(RISES_IN);
    let (scale, build) = (ctx.humans[h].flesh.scale, ctx.humans[h].flesh.template.build);
    let poses = [rising.gone, was].map(|t| rising.pose(t / RISES_IN, scale));
    let [now, before] = poses.map(|pose| Skeleton::of(&build).placed(pose.hips, pose.turn, &pose.bends, scale));
    let joined = trunk_and_all(ctx, h);
    human::place_those(ctx, h, &now, &before, dt, |body| joined.contains(&body));
    // the muscles hold what they're put in, so nothing springs when it's over
    for (joint, bend) in poses[0].bends.into_iter().enumerate() {
        if let Some(&joint) = ctx.humans[h].joints.get(joint) {
            ctx.world.drive(joint, bend, [60.0; 2]);
        }
    }
    let human = &mut ctx.humans[h];
    human.forget_knocks();
    if rising.gone < RISES_IN {
        if let Some(steadied) = &mut human.steadied {
            steadied.rising = Some(rising);
        }
        return true;
    }
    human.on_their_feet();
    let_through(ctx, h, false);
    for body in joined {
        if let Some(body) = ctx.world.body_mut(body) {
            (body.linear_velocity, body.angular_velocity) = (Vec3::ZERO, Vec3::ZERO);
        }
    }
    true
}

impl Rising {
    /// How they are `t` of the way through, from 0 to 1.
    fn pose(&self, t: f32, scale: f32) -> Pose {
        let eased = |t: f32| t.clamp(0.0, 1.0) * t.clamp(0.0, 1.0) * (3.0 - 2.0 * t.clamp(0.0, 1.0));
        let turn = Quat::from_rotation_y(self.facing);
        let (rides, _) = self.footing.rides();
        let over = self.spot + Vec3::Y * (HEEL_PAD * scale);
        let mut up = Pose { hips: over + Vec3::Y * rides * scale, turn, bends: [Quat::IDENTITY; JOINT_COUNT] };
        self.footing.legs(&mut up.bends);
        if t >= 1.0 {
            return up;
        }
        // down on their haunches with their weight over their feet
        let mut low = up;
        if self.footing == Footing::Feet {
            let (hips, bowed) = (Vec3::new(0.0, 0.46, -0.12), Quat::from_rotation_x(0.45));
            low.hips = over + turn * hips * scale;
            low.turn = turn * bowed;
            for (side, x) in [(LEFT, 1.0), (RIGHT, -1.0)] {
                let ankle = Vec3::new(x * 0.11, 0.09, 0.02);
                let hip = hips + bowed * Vec3::new(x * 0.09, 0.0, 0.0);
                let [thigh, knee, _] = human::leg_pose(bowed.inverse() * (ankle - hip), 1.0);
                low.bends[side + HIP] = thigh;
                low.bends[side + KNEE] = knee;
                low.bends[side + ANKLE] = (bowed * thigh * knee).inverse();
                low.bends[side + SHOULDER] = Quat::from_rotation_x(-0.7);
                low.bends[side + ELBOW] = Quat::from_rotation_x(-0.9);
            }
            low.bends[NECK] = Quat::from_rotation_x(-0.35);
        }
        if t < GATHERS { self.from.mix(&low, eased(t / GATHERS)) } else { low.mix(&up, eased((t - GATHERS) / (1.0 - GATHERS))) }
    }
}

pub(crate) fn rising(human: &Human) -> bool {
    human.steadied.as_ref().is_some_and(|s| s.rising.is_some())
}

/// Keeps someone up who's got up without two good legs to do it on, as high as what they've left goes, and takes them where
/// they want to go as fast as anyone gets there like that.
pub(crate) fn prop(ctx: &mut Context, h: usize, bodies: &[BodyHandle], dt: f32) {
    let footing = Footing::of(ctx, h);
    let (rides, fastest) = footing.rides();
    let human = &ctx.humans[h];
    let (going, facing) = (human.walking.unwrap_or(Vec3::ZERO).clamp_length_max(fastest), human.facing());
    let size = human.flesh.scale;
    let of = |segment: usize| human::part(ctx, h, segment).and_then(|(k, _)| Some((ctx.objects.get(ctx.humans[h].flesh.pieces[k].object)?.body?, ctx.humans[h].flesh.pieces[k].origin))).filter(|(b, _)| bodies.contains(b));
    // held by the lowest of the trunk there is
    let Some((root, origin)) = [0, 1, 2].into_iter().find_map(of) else { return };
    let legs: Vec<(usize, BodyHandle)> = [4, 5, 6, 10, 11, 12].into_iter().filter_map(|s| Some((s, of(s)?.0))).collect();
    let upper: Vec<BodyHandle> = std::iter::once(root).chain(bodies.iter().copied().filter(|&b| b != root && !legs.iter().any(|l| l.1 == b))).collect();
    let asked = Asked { bodies, upper: &upper, feet: None, going, hips_at: rides + origin.y / size - HIPS.y, crouching: false, bows: Vec3::ZERO, size };
    let Some(steadied) = &mut ctx.humans[h].steadied else { return };
    steadied.hold_up(&mut ctx.world, asked, dt);
    let ahead = facing.unwrap_or(Vec3::Z);
    let turn = Quat::from_rotation_y(ahead.x.atan2(ahead.z));
    let mut bends = [Quat::IDENTITY; JOINT_COUNT];
    footing.legs(&mut bends);
    if let Some(body) = ctx.world.body_mut(root) {
        let off = human::turn_to(body.rotation, turn).y;
        let round = (off * 8.0).clamp(-6.0, 6.0) - body.angular_velocity.y;
        body.angular_velocity.y += round * 0.5;
    }
    for (segment, handle) in legs {
        let side = if segment < 10 { LEFT } else { RIGHT };
        let bend = (HIP..=(segment - 4) % 6).fold(Quat::IDENTITY, |turn, joint| turn * bends[side + joint]);
        if let Some(body) = ctx.world.body_mut(handle) {
            body.angular_velocity = (human::turn_to(body.rotation, turn * bend) * 10.0).clamp_length_max(8.0);
            body.wake();
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::injury::Harm;
    use crate::player::{Intent, Player};
    use glengine_render::Material;

    const DT: f32 = 1.0 / 60.0;

    fn block(ctx: &mut Context, middle: Vec3, half: Vec3) {
        ctx.spawn(Body::new_static(Shape::cuboid(half)).with_position(middle), Material::CONCRETE);
    }

    fn go_on(ctx: &mut Context, player: &mut Player, seconds: f32, intent: Intent) {
        for _ in 0..(seconds / DT) as usize {
            player.update(ctx, intent, DT);
            ctx.step_physics(DT);
            ctx.time += DT;
        }
    }

    /// Someone who's played, lying with their hips at `at` and turned `turn`, once they've been left there a second.
    fn lying_at(ctx: &mut Context, at: Vec3, turn: Quat) -> Player {
        let mut player = Player::spawn(ctx, at.with_y(at.y - 0.3), 0.0);
        player.train(ctx);
        human::arrange(ctx, player.human, at, turn, &[Quat::IDENTITY; JOINT_COUNT], Vec3::ZERO);
        ctx.humans[player.human].vitals.knock_out(60.0);
        go_on(ctx, &mut player, 1.0, Intent::default());
        player
    }

    fn head(ctx: &Context, h: usize) -> Vec3 {
        human::part(ctx, h, 3).unwrap().1.position
    }

    /// Presses the key and says how high their head is over `floor` a second later, and the fastest anything else was sent.
    fn pressed(ctx: &mut Context, player: &mut Player) -> (f32, f32) {
        let theirs: Vec<BodyHandle> = ctx.humans[player.human].parts.iter().filter_map(|&p| ctx.objects.get(p)?.body).collect();
        assert!(player.get_up(ctx), "nothing to get up from");
        let mut flung = 0.0f32;
        for _ in 0..60 {
            go_on(ctx, player, DT, Intent::default());
            let others = ctx.world.bodies().filter(|(b, body)| body.is_dynamic() && !theirs.contains(b));
            flung = others.map(|(_, body)| body.linear_velocity.length()).fold(flung, f32::max);
        }
        (head(ctx, player.human).y, flung)
    }

    #[test]
    fn the_key_gets_them_up_from_anywhere_within_a_second() {
        use std::f32::consts::{FRAC_PI_2, PI};
        let (back, front) = (Quat::from_rotation_x(-FRAC_PI_2), Quat::from_rotation_x(FRAC_PI_2));
        let side = Quat::from_rotation_z(FRAC_PI_2);
        type Set = fn(&mut Context);
        let places: [(&str, Vec3, Quat, Set); 10] = [
            ("on their back", Vec3::Y * 0.2, back, |_| {}),
            ("on their front", Vec3::Y * 0.2, front, |_| {}),
            ("on their side", Vec3::Y * 0.3, side, |_| {}),
            ("on their head", Vec3::Y * 1.0, Quat::from_rotation_x(PI - 0.2), |_| {}),
            ("under a table", Vec3::Y * 0.2, back, |ctx| block(ctx, Vec3::Y * 0.72, Vec3::new(0.8, 0.03, 1.2))),
            ("between two walls", Vec3::Y * 0.2, back, |ctx| [-1.0, 1.0].into_iter().for_each(|x| block(ctx, Vec3::new(x * 0.5, 1.0, 0.0), Vec3::new(0.15, 1.0, 2.0)))),
            ("half under a shelf", Vec3::new(0.0, 0.2, 0.3), side, |ctx| {
                block(ctx, Vec3::new(0.0, 1.0, -0.9), Vec3::new(2.0, 1.0, 0.05));
                block(ctx, Vec3::new(0.0, 0.8, -0.5), Vec3::new(2.0, 0.02, 0.4));
            }),
            ("on a floor upstairs", Vec3::Y * 4.2, front, |ctx| block(ctx, Vec3::Y * 3.9, Vec3::new(3.0, 0.1, 3.0))),
            ("down a car park", Vec3::new(12.0, -4.1, 0.0), back, |ctx| block(ctx, Vec3::new(12.0, -4.42, 0.0), Vec3::new(3.0, 0.1, 3.0))),
            ("on some stairs", Vec3::new(0.0, 0.6, -0.3), back, |ctx| (0..5).for_each(|k| block(ctx, Vec3::new(0.0, 0.09 * (k + 1) as f32, -0.28 * k as f32), Vec3::new(1.0, 0.09 * (k + 1) as f32, 0.14)))),
        ];
        for (name, at, turn, set) in places {
            Context::with_hidden(|ctx| {
                block(ctx, Vec3::new(0.0, -0.5, 0.0), Vec3::new(8.0, 0.5, 8.0));
                set(ctx);
                let mut player = lying_at(ctx, at, turn);
                assert!(!ctx.humans[player.human].vitals.conscious);
                let (_, _) = pressed(ctx, &mut player);
                let feet = [6, 12].map(|s| human::part(ctx, player.human, s).unwrap().1.position.y);
                let up = head(ctx, player.human).y - feet[0].min(feet[1]);
                assert!(up > 1.4 && ctx.humans[player.human].vitals.conscious && !player.is_down(ctx), "{name}: their head's {up:.2} m over their feet");
                go_on(ctx, &mut player, 1.0, Intent { walk: glam::Vec2::Y, ..Default::default() });
                assert!(!player.is_down(ctx), "{name}: they went down again");
            });
        }
    }

    #[test]
    fn getting_up_from_under_things_flings_nothing() {
        Context::with_hidden(|ctx| {
            block(ctx, Vec3::new(0.0, -0.5, 0.0), Vec3::new(8.0, 0.5, 8.0));
            let mut player = lying_at(ctx, Vec3::Y * 0.2, Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));
            // somebody lying across them, and a heap of boxes
            let other = human::spawn_human(ctx, Vec3::Y * 0.6, 0.0, 1.75, 75.0);
            human::arrange(ctx, other, Vec3::new(0.0, 0.6, 0.2), Quat::from_rotation_y(1.5) * Quat::from_rotation_x(1.57), &[Quat::IDENTITY; JOINT_COUNT], Vec3::ZERO);
            ctx.knock_out(other);
            ctx.humans[other].vitals.knock_out(60.0);
            for k in 0..8 {
                let at = Vec3::new(-0.3 + 0.2 * (k % 4) as f32, 0.9 + 0.25 * (k / 4) as f32, -0.5);
                ctx.spawn(Body::new_dynamic(Shape::cuboid(Vec3::splat(0.09)), 300.0).with_position(at), Material::WOOD);
            }
            go_on(ctx, &mut player, 1.5, Intent::default());
            let (up, flung) = pressed(ctx, &mut player);
            assert!(up > 1.4, "head at {up:.2} m");
            assert!(flung < 3.5, "something went off at {flung:.1} m/s");
        });
    }

    #[test]
    fn hurt_past_bearing_they_get_up_and_without_a_leg_as_far_as_they_can_and_dead_not_at_all() {
        Context::with_hidden(|ctx| {
            block(ctx, Vec3::new(0.0, -0.5, 0.0), Vec3::new(8.0, 0.5, 8.0));
            for (broken, least) in [(&[][..], 1.4), (&["left femur"][..], 1.3), (&["left femur", "right tibia"][..], 0.85)] {
                let mut player = lying_at(ctx, Vec3::Y * 0.2, Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));
                let human = &mut ctx.humans[player.human];
                human.mind.pain = 2.0;
                human.vitals.pressure = 45.0;
                for name in broken {
                    let bone = human.structure_named(name);
                    human.injure(bone, Harm::Broken, 0.0);
                }
                let (up, _) = pressed(ctx, &mut player);
                assert!(up > least && !player.is_down(ctx), "with {broken:?} broken their head's at {up:.2} m");
                go_on(ctx, &mut player, 2.0, Intent { walk: glam::Vec2::Y, ..Default::default() });
                let still = head(ctx, player.human).y;
                assert!(still > least - 0.1, "with {broken:?} broken they went down to {still:.2} m");
                crate::human::retire(ctx, player.human);
            }
            let mut dead = lying_at(ctx, Vec3::Y * 0.2, Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));
            ctx.humans[dead.human].vitals.die("a test");
            assert!(!dead.get_up(ctx));
        });
    }

    #[test]
    fn the_nearest_of_a_thing_is_its_face_its_edge_or_nothing_if_its_over_or_under() {
        let wall = Body::new_static(Shape::cuboid(Vec3::new(1.0, 1.0, 0.1))).with_position(Vec3::new(0.0, 1.0, -1.0));
        let near = |at: Vec3, low: f32, high: f32| nearest_level(&wall, at, low, high);
        assert!(near(Vec3::new(0.3, 1.0, 0.0), 0.5, 1.7).unwrap().distance(Vec3::new(0.3, 1.0, -0.9)) < 0.01);
        assert!(near(Vec3::new(2.0, 1.0, 0.0), 0.5, 1.7).unwrap().distance(Vec3::new(1.0, 1.0, -0.9)) < 0.01);
        assert!(near(Vec3::new(0.3, 3.0, 0.0), 2.5, 3.7).is_none());
        assert!(near(Vec3::new(0.3, 1.0, -1.0), 0.5, 1.7).is_none());
    }

    /// Bumps leave whoever's played standing, and what would floor anybody floors them.
    #[test]
    fn small_knocks_never_floor_them_and_a_car_does() {
        for (mass, speed, floored) in [(21.0, 1.6, false), (41.0, 3.0, false), (4.0, 12.0, false), (1300.0, 7.0, true)] {
            Context::with_hidden(|ctx| {
                block(ctx, Vec3::new(0.0, -0.5, 0.0), Vec3::new(20.0, 0.5, 20.0));
                let mut player = Player::spawn(ctx, Vec3::ZERO, 0.0);
                player.train(ctx);
                go_on(ctx, &mut player, 0.5, Intent::default());
                let half = if mass > 100.0 { Vec3::new(0.8, 0.6, 1.8) } else { Vec3::new(0.25, 0.4, 0.4) };
                let body = Body::new_dynamic(Shape::cuboid(half), mass / (8.0 * half.x * half.y * half.z)).with_friction(0.05);
                ctx.spawn(body.with_position(Vec3::new(0.0, half.y + 0.05, half.z + 0.7)).with_velocity(Vec3::NEG_Z * speed), Material::STEEL);
                let mut down = false;
                for _ in 0..60 {
                    go_on(ctx, &mut player, DT, Intent::default());
                    down |= player.is_down(ctx);
                }
                assert_eq!(down, floored, "{mass} kg at {speed} m/s");
            });
        }
    }
}
