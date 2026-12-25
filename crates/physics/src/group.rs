//! Bodies solved as one for as long as nothing hits them hard enough to bend what holds them: a car
//! nobody has crashed. Every part keeps its own shape and is touched, shot and drawn as itself.

use crate::body::BodyHandle;
use crate::solver::SolverBody;
use crate::{Body, Handle, HashMap};
use glam::{Mat3, Quat, Vec3};

pub type GroupHandle = Handle;

/// Motion relative to the group, in its first body's axes. Restored when the member is released.
#[derive(Clone, Copy, Debug)]
pub struct MemberMotion {
    pub linear: Vec3,
    pub angular: Vec3,
    pub skip_contacts: bool,
}

/// Seconds a group's load is averaged over, so one hard step isn't taken for a lasting weight.
const LOAD_TIME: f32 = 0.05;

#[derive(Clone, Debug)]
pub struct Group {
    /// Each body with where it sits and how it's turned in the first one's space.
    pub(crate) members: Vec<(BodyHandle, Vec3, Quat)>,
    /// A blow with more energy than this, in joules, lets the bodies go before it lands.
    pub blow: f32,
    /// So does being pressed on harder than this for a while, in newtons.
    pub press: f32,
    load: f32,
    /// What all of it weighs, kg.
    pub(crate) mass: f32,
    pub(crate) damping: Option<[f32; 2]>,
    /// Brickwork or framing held together by what joins it rather than a car's frame: a blow frees only
    /// the parts it lands on and what they're pulling at, and the rest stays one stiff thing.
    pub(crate) bonded: bool,
    /// Bonded and jointed to something fixed, as a building is to its footing: a blow can cut parts out of it,
    /// but nothing moves the whole of it (see `World::held_in_place`).
    pub(crate) anchored: bool,
}

impl Group {
    pub(crate) fn new(members: Vec<(BodyHandle, Vec3, Quat)>, mass: f32, blow: f32, press: f32) -> Group {
        Group { members, blow, press, load: 0.0, mass, damping: None, bonded: false, anchored: false }
    }

    pub fn bodies(&self) -> impl Iterator<Item = BodyHandle> + '_ {
        self.members.iter().map(|m| m.0)
    }

    /// What all of it weighs, kg.
    pub fn mass(&self) -> f32 {
        self.mass
    }

    /// Whether it's held together by what joins it, as brickwork is (see `World::bind_bonded`).
    pub fn is_bonded(&self) -> bool {
        self.bonded
    }

    /// Takes in `force` pressing on it for `dt` seconds and says whether that's still bearable.
    pub(crate) fn bears(&mut self, force: f32, dt: f32) -> bool {
        self.load += (force - self.load) * (dt / LOAD_TIME).min(1.0);
        self.load <= self.press
    }
}

/// How a body sits in what it's solved as.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Seat {
    pub slot: u32,
    pub offset: Vec3,
    pub turn: Quat,
}

impl Seat {
    pub fn alone(slot: usize) -> Seat {
        Seat { slot: slot as u32, offset: Vec3::ZERO, turn: Quat::IDENTITY }
    }

    pub fn point(&self, local: Vec3) -> Vec3 {
        self.turn * local + self.offset
    }

    pub fn back(&self) -> Seat {
        let turn = self.turn.inverse();
        Seat { slot: self.slot, offset: -(turn * self.offset), turn }
    }
}

/// What a group's bodies add up to: one solver body about their common center of mass, and where each
/// sits in it. The speeds are those that keep the parts' momentum and spin, so anything that pushed on
/// a single part since the last step has pushed on all of them. Last comes the energy that loses: what
/// was moving the parts against each other, as a blast does.
pub(crate) fn merge(members: &[(&Body, Vec3, Quat)], gravity: Vec3) -> (SolverBody, Vec<(Vec3, Quat)>, f32) {
    let first = members[0].0;
    let mass: f32 = members.iter().map(|m| m.0.mass()).sum();
    let middle = members.iter().map(|m| m.1 * m.0.mass()).sum::<Vec3>() / mass;
    let position = first.position + first.rotation * middle;
    let mut all = SolverBody {
        position,
        rotation: first.rotation,
        inv_mass: 1.0 / mass,
        linear_damping: first.linear_damping,
        angular_damping: first.angular_damping,
        moves: true,
        ..SolverBody::default()
    };
    let (mut inertia, mut spin) = (Mat3::ZERO, Vec3::ZERO);
    for &(body, offset, turn) in members {
        let own = body.mass();
        let r = first.rotation * (offset - middle);
        let axes = Mat3::from_quat(first.rotation * turn);
        let about_itself = axes * body.inv_inertia.inverse() * axes.transpose();
        // parallel axes: m (r·r - r rᵀ)
        let carried = Mat3::from_cols(Vec3::X * r.length_squared() - r * r.x, Vec3::Y * r.length_squared() - r * r.y, Vec3::Z * r.length_squared() - r * r.z) * own;
        inertia += about_itself + carried;
        all.v += body.linear_velocity * (own / mass);
        spin += r.cross(body.linear_velocity) * own + about_itself * body.angular_velocity;
        all.gravity += gravity * (body.gravity_scale * own / mass);
        all.force += body.force;
        all.torque += body.torque + r.cross(body.force);
        all.contact_hertz = all.contact_hertz.max(body.contact_hertz);
    }
    all.inv_inertia = inertia.inverse();
    all.w = all.inv_inertia * spin;
    let against = members
        .iter()
        .map(|&(body, offset, _)| {
            let r = first.rotation * (offset - middle);
            0.5 * body.mass() * (body.linear_velocity - all.v - all.w.cross(r)).length_squared()
        })
        .sum();
    (all, members.iter().map(|m| (m.1 - middle, m.2)).collect(), against)
}

/// The bodies as they move within a step, for forces too quick to be worked out once a frame, such as
/// a tire's.
pub struct Substep<'a> {
    pub(crate) bodies: &'a mut [SolverBody],
    pub(crate) seats: &'a HashMap<u32, Seat>,
    /// Seconds it covers.
    pub dt: f32,
}

/// Where a body is and how it's moving.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub position: Vec3,
    pub rotation: Quat,
    pub velocity: Vec3,
    pub spin: Vec3,
}

impl Substep<'_> {
    fn seat(&self, body: BodyHandle) -> Seat {
        self.seats.get(&(body.index() as u32)).copied().unwrap_or(Seat::alone(body.index()))
    }

    /// The centre-of-mass motion of an awake group. A released or sleeping group has no solver seat.
    pub fn group_motion(&self, member: BodyHandle) -> Option<Motion> {
        let seat = self.seats.get(&(member.index() as u32))?;
        let whole = &self.bodies[seat.slot as usize];
        Some(Motion { position: whole.position, rotation: whole.rotation, velocity: whole.v, spin: whole.w })
    }

    pub fn motion(&self, body: BodyHandle) -> Motion {
        let seat = self.seat(body);
        let whole = &self.bodies[seat.slot as usize];
        let r = whole.rotation * seat.offset;
        Motion {
            position: whole.position + r,
            rotation: whole.rotation * seat.turn,
            velocity: whole.v + whole.w.cross(r),
            spin: whole.w,
        }
    }

    /// Pushes on a body at a point of the world with `force`, and turns it with `torque`, for as long as
    /// the substep lasts.
    pub fn push(&mut self, body: BodyHandle, force: Vec3, at: Vec3, torque: Vec3) {
        let slot = self.seat(body).slot as usize;
        let whole = &mut self.bodies[slot];
        whole.v += force * whole.inv_mass * self.dt;
        whole.w += whole.inv_inertia * ((at - whole.position).cross(force) + torque) * self.dt;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{JointDesc, Shape, World};

    /// A dumbbell: two boxes a meter apart, welded.
    fn dumbbell(world: &mut World, at: Vec3) -> [BodyHandle; 2] {
        let ends = [-0.5, 0.5].map(|x| {
            world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::splat(0.1)), 1000.0).with_position(at + Vec3::X * x))
        });
        world.add_joint(ends[0], ends[1], JointDesc::weld(at));
        ends
    }

    #[test]
    fn a_push_on_one_part_moves_them_all_and_keeps_momentum() {
        let mut world = World::new();
        world.gravity = Vec3::ZERO;
        world.air_density = 0.0;
        let ends = dumbbell(&mut world, Vec3::ZERO);
        for h in ends {
            let body = world.body_mut(h).unwrap();
            (body.linear_damping, body.angular_damping) = (0.0, 0.0);
        }
        world.bind(&ends, 1e9, 1e9).unwrap();
        world.apply_impulse(ends[1], Vec3::Y * 16.0, Vec3::X * 0.5);
        for _ in 0..60 {
            world.step(1.0 / 60.0);
        }
        let [a, b] = ends.map(|h| world.body(h).unwrap().clone());
        let momentum = a.linear_velocity * a.mass() + b.linear_velocity * b.mass();
        assert!((momentum - Vec3::Y * 16.0).length() < 0.02, "{momentum}");
        // 16 N·s at half a meter, over 2·8·0.5² + 2·8·(0.2²/6 + the floor's 0.001)
        let spin = 8.0 / (4.0 + 16.0 * (0.04 / 6.0 + 0.001));
        assert!((a.angular_velocity.z - spin).abs() < 0.02, "{} for {spin}", a.angular_velocity.z);
        assert!((a.position.distance(b.position) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn a_group_rests_on_the_ground_on_every_part_and_sleeps() {
        let mut world = World::new();
        world.add_body(Body::new_static(Shape::Plane));
        let ends = dumbbell(&mut world, Vec3::Y * 0.3);
        let group = world.bind(&ends, 1e9, 1e9).unwrap();
        for _ in 0..240 {
            world.step(1.0 / 60.0);
        }
        for h in ends {
            let body = world.body(h).unwrap();
            assert!((body.position.y - 0.1).abs() < 0.01 && body.is_sleeping(), "{} {}", body.position.y, body.is_sleeping());
        }
        assert!(world.group(group).is_some());
        world.apply_impulse(ends[0], Vec3::Y * 40.0, world.body(ends[0]).unwrap().position);
        world.step(1.0 / 60.0);
        assert!(!world.body(ends[1]).unwrap().is_sleeping(), "half of it slept on");
    }

    #[test]
    fn a_hard_blow_lets_the_parts_go_before_it_lands() {
        for (speed, holds) in [(0.5, true), (8.0, false)] {
            let mut world = World::new();
            world.add_body(Body::new_static(Shape::Plane));
            let ends = dumbbell(&mut world, Vec3::Y * 0.1);
            let group = world.bind(&ends, 50.0, 1e9).unwrap();
            let ball = Body::new_dynamic(Shape::sphere(0.1), 2000.0).with_position(Vec3::new(-0.9, 0.1, 0.0));
            world.add_body(ball.with_velocity(Vec3::X * speed));
            for _ in 0..40 {
                world.step(1.0 / 60.0);
            }
            assert_eq!(world.group(group).is_some(), holds, "at {speed} m/s");
            assert_eq!(world.take_let_go().is_empty(), holds);
        }
    }

    #[test]
    fn a_joint_to_a_part_holds_as_it_would_alone() {
        let mut world = World::new();
        let post = world.add_body(Body::new_static(Shape::cuboid(Vec3::splat(0.05))));
        // turned, so the spaces the joint's kept in differ
        let ends = dumbbell(&mut world, Vec3::X * 1.2);
        world.body_mut(ends[1]).unwrap().rotation = Quat::from_rotation_y(1.0);
        world.bind(&ends, 1e9, 1e9).unwrap();
        world.add_joint(post, ends[1], JointDesc::hinge(Vec3::X * 0.1, Vec3::Z));
        for _ in 0..600 {
            world.step(1.0 / 60.0);
            let end = world.body(ends[1]).unwrap();
            // 1.6 m from the pivot at all times, and only ever in the plane across the hinge
            let reach = end.position.distance(Vec3::X * 0.1);
            assert!((reach - 1.6).abs() < 0.02 && end.position.z.abs() < 0.02, "{reach} {}", end.position.z);
        }
    }

    #[test]
    fn a_blast_that_drives_the_parts_apart_lets_them_go() {
        let mut world = World::new();
        let ends = dumbbell(&mut world, Vec3::ZERO);
        let group = world.bind(&ends, 50.0, 1e9).unwrap();
        world.apply_impulse(ends[0], Vec3::NEG_X * 8.0, Vec3::X * -0.5);
        world.step(1.0 / 60.0);
        assert!(world.group(group).is_some(), "2 J parted them");
        world.apply_impulse(ends[0], Vec3::NEG_X * 80.0, world.body(ends[0]).unwrap().position);
        world.step(1.0 / 60.0);
        assert!(world.group(group).is_none());
    }

    #[test]
    fn substeps_push_and_see_the_whole() {
        let mut world = World::new();
        world.gravity = Vec3::ZERO;
        world.air_density = 0.0;
        let ends = dumbbell(&mut world, Vec3::ZERO);
        world.bind(&ends, 1e9, 1e9).unwrap();
        let mut seen = 0;
        world.step_with(1.0 / 60.0, &mut |step| {
            seen += 1;
            let at = step.motion(ends[0]).position;
            step.push(ends[0], Vec3::Y * 160.0, at, Vec3::ZERO);
        });
        let [a, b] = ends.map(|h| world.body(h).unwrap().linear_velocity);
        assert_eq!(seen, crate::solver::SUBSTEPS);
        assert!((a.y + b.y - 160.0 / 8.0 / 60.0).abs() < 0.01, "{a} {b}");
        assert!(a.y > 0.1 && b.y < a.y);
    }
}
