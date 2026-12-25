use crate::body::BodyHandle;
use crate::solver::{Bodies, apply_impulse, relative_velocity, skew, Softness, SolverBody};
use glam::{Mat3, Quat, Vec3};

pub type JointHandle = crate::Handle;

/// Friction coefficient of a mortar bed, for the shear strength a bearing joint gains from the load
/// on it.
const BED_FRICTION: f32 = 0.7;

#[derive(Clone, Copy, Debug)]
enum DescKind {
    Ball,
    Hinge(Vec3),
    Weld,
}

/// World-space description of a joint, converted to body-local data when added to the world.
#[derive(Clone, Copy, Debug)]
pub struct JointDesc {
    pub anchor: Vec3,
    kind: DescKind,
    swing: Option<(Vec3, Vec3, f32)>,
    limits: Option<(f32, f32)>,
    pub break_force: f32,
    pub break_torque: f32,
    pub break_gap: f32,
    pub collide_connected: bool,
    pub muscle: f32,
    pub muscle_speed: f32,
    bearing: Option<(Vec3, f32)>,
    yield_torque: f32,
    tear_rotation: f32,
    crush_force: f32,
    crush_room: f32,
    parts: bool,
    tolerance: f32,
    quiet: bool,
    pub damping: f32,
}

impl JointDesc {
    fn new(anchor: Vec3, kind: DescKind) -> Self {
        Self {
            anchor,
            kind,
            swing: None,
            limits: None,
            break_force: f32::INFINITY,
            break_torque: f32::INFINITY,
            break_gap: f32::INFINITY,
            collide_connected: false,
            muscle: 0.0,
            muscle_speed: f32::INFINITY,
            bearing: None,
            yield_torque: f32::INFINITY,
            tear_rotation: f32::INFINITY,
            crush_force: f32::INFINITY,
            crush_room: 0.0,
            parts: false,
            tolerance: 0.0,
            quiet: false,
            damping: 0.0,
        }
    }

    pub fn ball(anchor: Vec3) -> Self {
        Self::new(anchor, DescKind::Ball)
    }

    /// Rotates freely about `axis` only. Angles are measured from the starting pose.
    pub fn hinge(anchor: Vec3, axis: Vec3) -> Self {
        Self::new(anchor, DescKind::Hinge(axis.normalize()))
    }

    /// Glues two bodies together. Mortar, welds, rivets.
    pub fn weld(anchor: Vec3) -> Self {
        Self::new(anchor, DescKind::Weld)
    }

    /// Symmetric swing limit around `axis`.
    pub fn cone(self, axis: Vec3, max_angle: f32) -> Self {
        self.swing(axis, axis, max_angle)
    }

    /// Asymmetric swing range: `center` is the middle of the allowed range as the first body sees it,
    /// `limb` is the second body's axis. A hip with `center` tilted forward allows more flexion than extension.
    pub fn swing(mut self, center: Vec3, limb: Vec3, max_angle: f32) -> Self {
        self.swing = Some((center.normalize(), limb.normalize(), max_angle));
        self
    }

    /// Hinge angle range in radians, positive by the right-hand rule around the hinge axis.
    pub fn limits(mut self, lower: f32, upper: f32) -> Self {
        self.limits = Some((lower, upper));
        self
    }

    /// How far a ball joint with a swing limit lets the second body twist about its limb axis, in
    /// radians from the starting pose. Without it an upper arm could spin round like a drill.
    pub fn twist(mut self, lower: f32, upper: f32) -> Self {
        self.limits = Some((lower, upper));
        self
    }

    /// Passive resistance to turning, N·m·s/rad: the ligaments, capsule and soft tissue round a
    /// joint, which keep a limp limb from swinging on like a pendulum.
    pub fn damping(mut self, damping: f32) -> Self {
        self.damping = damping;
        self
    }

    /// Snaps when the constraint force (N) goes over `force`.
    pub fn breakable(mut self, force: f32) -> Self {
        self.break_force = force;
        self
    }

    /// Snaps when the constraint torque (N·m) goes over `torque`.
    pub fn breakable_torque(mut self, torque: f32) -> Self {
        self.break_torque = torque;
        self
    }

    /// Snaps once it has opened `gap` meters, at the anchor or at the edge of its bearing face,
    /// whatever the forces say.
    /// For brittle bonds like mortar: the solver's joints are soft springs, and a run of them can
    /// stretch a long way under a blast without reporting a breaking force.
    pub fn breakable_gap(mut self, gap: f32) -> Self {
        self.break_gap = gap;
        self
    }

    /// The joint sits on a bearing face, like a mortar bed, `width` across at its narrowest, with
    /// `normal` pointing from the first body to the second. Pressing the bodies together across it
    /// never breaks the joint, and that load also props the face against rocking open, the way a
    /// wall's own weight keeps it standing.
    pub fn bearing(mut self, normal: Vec3, width: f32) -> Self {
        self.bearing = Some((normal.normalize(), width));
        self
    }

    /// A weld that bends instead of holding rigid: it carries no more than `yield_torque` (N·m),
    /// turns under any more, and the bend stays when the load goes. It tears once it has bent
    /// `tear_rotation` radians in all. Zero makes it brittle, snapping the moment it yields.
    pub fn plastic(mut self, yield_torque: f32, tear_rotation: f32) -> Self {
        self.yield_torque = yield_torque;
        self.tear_rotation = tear_rotation;
        self
    }

    /// Gives instead of holding when pushed or pulled harder than `force` (N), and stays where it's
    /// been pushed to, the way a folding box section does in a crash. After giving `room` meters in
    /// all it's crushed solid and holds again.
    pub fn crushes(mut self, force: f32, room: f32) -> Self {
        self.crush_force = force;
        self.crush_room = room;
        self
    }

    /// Soft tissue: past `force` (N) it stretches, and once it has stretched `room` meters in all it parts.
    pub fn stretches(mut self, force: f32, room: f32) -> Self {
        self.parts = true;
        self.crushes(force, room)
    }

    /// Only breaks once it's been overloaded for this long (s), or several times over: for joints in a
    /// body, which a jolt loads far past what it takes to pull them apart without having time to.
    pub fn tolerates(mut self, time: f32) -> Self {
        self.tolerance = time;
        self
    }

    /// Moving one end of it doesn't wake the other, which holds it as if it were rock: a door swinging
    /// isn't a knock to the house it's hung in.
    pub fn quiet(mut self) -> Self {
        self.quiet = true;
        self
    }

    /// Same joint with its axes turned by `rotation`. The anchor is left alone.
    pub fn rotated(mut self, rotation: Quat) -> Self {
        if let DescKind::Hinge(axis) = self.kind {
            self.kind = DescKind::Hinge(rotation * axis);
        }
        self.swing = self.swing.map(|(center, limb, angle)| (rotation * center, rotation * limb, angle));
        self.bearing = self.bearing.map(|(normal, width)| (rotation * normal, width));
        self
    }

    /// Pulls back towards the starting pose with at most `max_torque` N·m, like muscle tone.
    pub fn muscle(mut self, max_torque: f32) -> Self {
        self.muscle = max_torque;
        self
    }

    /// How fast (rad/s) the muscle could turn the joint with nothing to move. It pulls weaker the
    /// faster the joint turns its way, as muscle does (see `Joint::solve_muscle`).
    pub fn muscle_speed(mut self, speed: f32) -> Self {
        self.muscle_speed = speed;
        self
    }
}

#[derive(Clone, Copy, Debug)]
pub enum JointKind {
    Ball,
    Hinge { axis_a: Vec3, axis_b: Vec3, ref_a: Vec3, ref_b: Vec3 },
    Weld,
}

#[derive(Clone, Copy, Debug)]
pub struct SwingLimit {
    pub axis_a: Vec3,
    pub axis_b: Vec3,
    pub max_angle: f32,
}

#[derive(Clone, Debug)]
pub struct Joint {
    pub a: BodyHandle,
    pub b: BodyHandle,
    /// What the two are solved as, as for a contact.
    pub(crate) slots: [u32; 2],
    pub local_a: Vec3,
    pub local_b: Vec3,
    pub kind: JointKind,
    pub swing: Option<SwingLimit>,
    pub limits: Option<(f32, f32)>,
    pub break_force: f32,
    pub break_torque: f32,
    pub break_gap: f32,
    pub collide_connected: bool,
    /// Max torque pulling towards `target`: for a hinge, towards its lower limit and towards its
    /// upper; any other joint uses the second. Zero makes it limp.
    pub muscle: [f32; 2],
    /// The pose the muscle pulls towards, kept as `rest` is: the second body's rotation in the
    /// first's space.
    pub(crate) target: Quat,
    /// Bearing face normal in the first body's space, and its width (see `JointDesc::bearing`).
    bearing: Option<(Vec3, f32)>,
    pub(crate) rest: Quat,
    yield_torque: f32,
    tear_rotation: f32,
    /// Rotation the rest pose has been bent through so far (see `yield_plastic`).
    pub(crate) bent: f32,
    /// Seconds it's been overloaded (see `JointDesc::tolerates`).
    strained: f32,
    /// Meters it has left to crush.
    pub(crate) crush_left: f32,
    pub(crate) impulse: Vec3,
    angular_impulse: Vec3,
    limit_impulse: f32,
    limit_axis: Vec3,
    swing_impulse: f32,
    swing_axis: Vec3,
    pub(crate) muscle_impulse: Vec3,
    /// Seconds of simulation this joint has been carrying load (see `SETTLE_TIME`).
    pub(crate) age: f32,
    /// What it was made from, so it can be moved to another body (see `World::split`).
    pub(crate) desc: JointDesc,
}

/// Reported when a joint snaps or loses one of its bodies.
#[derive(Clone, Copy, Debug)]
pub struct BrokenJoint {
    pub handle: JointHandle,
    pub a: BodyHandle,
    pub b: BodyHandle,
    pub local_a: Vec3,
    pub local_b: Vec3,
}

/// Bias, mass scale and impulse scale for one row, following the soft-step recipe.
fn row_softness(c: f32, soft: Softness, inv_h: f32, use_bias: bool, speculative: bool) -> (f32, f32, f32) {
    if speculative && c > 0.0 {
        (c * inv_h, 1.0, 0.0)
    } else if use_bias {
        (soft.bias_rate * c, soft.mass_scale, soft.impulse_scale)
    } else {
        (0.0, 1.0, 0.0)
    }
}

fn apply_angular(bodies: &Bodies, ia: usize, ib: usize, impulse: Vec3) {
    bodies.push(ia, Vec3::ZERO, -impulse);
    bodies.push(ib, Vec3::ZERO, impulse);
}

/// Small rotation vector taking `from` to `to`.
fn rotation_error(to: Quat, from: Quat) -> Vec3 {
    let q = to * from.inverse();
    let v = Vec3::new(q.x, q.y, q.z) * 2.0;
    if q.w < 0.0 { -v } else { v }
}

impl Joint {
    pub(crate) fn from_desc(a: BodyHandle, b: BodyHandle, ba: &crate::Body, bb: &crate::Body, desc: &JointDesc) -> Joint {
        let to_a = ba.rotation.inverse();
        let to_b = bb.rotation.inverse();
        let kind = match desc.kind {
            DescKind::Ball => JointKind::Ball,
            DescKind::Weld => JointKind::Weld,
            DescKind::Hinge(axis) => {
                let reference = axis.any_orthonormal_vector();
                JointKind::Hinge { axis_a: to_a * axis, axis_b: to_b * axis, ref_a: to_a * reference, ref_b: to_b * reference }
            }
        };
        Joint {
            a,
            b,
            slots: [a.index() as u32, b.index() as u32],
            local_a: ba.to_local(desc.anchor),
            local_b: bb.to_local(desc.anchor),
            kind,
            swing: desc.swing.map(|(center, limb, max_angle)| SwingLimit { axis_a: to_a * center, axis_b: to_b * limb, max_angle }),
            limits: desc.limits,
            break_force: desc.break_force,
            break_torque: desc.break_torque,
            break_gap: desc.break_gap,
            collide_connected: desc.collide_connected,
            muscle: [desc.muscle; 2],
            bearing: desc.bearing.map(|(normal, width)| (to_a * normal, width)),
            rest: to_a * bb.rotation,
            target: to_a * bb.rotation,
            yield_torque: desc.yield_torque,
            tear_rotation: desc.tear_rotation,
            bent: 0.0,
            crush_left: desc.crush_room,
            strained: 0.0,
            impulse: Vec3::ZERO,
            angular_impulse: Vec3::ZERO,
            limit_impulse: 0.0,
            limit_axis: Vec3::ZERO,
            swing_impulse: 0.0,
            swing_axis: Vec3::ZERO,
            muscle_impulse: Vec3::ZERO,
            age: 0.0,
            desc: *desc,
        }
    }

    pub(crate) fn broken(&self, handle: JointHandle) -> BrokenJoint {
        BrokenJoint { handle, a: self.a, b: self.b, local_a: self.local_a, local_b: self.local_b }
    }

    /// Stress ratio (`> 1.0` when overloaded): tension cut-off, Mohr-Coulomb shear, rocking
    /// moment, and edge-opening gap. Compressive settling never triggers tension or gap limits.
    pub(crate) fn load_ratio(&self, inv_h: f32, a: &SolverBody, b: &SolverBody, contact_pressing: f32) -> f32 {
        let gap_ratio = if self.break_gap.is_finite() {
            let gap = (b.position + b.rotation * self.local_b) - (a.position + a.rotation * self.local_a);
            if let Some((normal_local, width)) = self.bearing {
                let n = a.rotation * normal_local;
                let dn = gap.dot(n);
                let slip_lin = (gap - n * dn).length();
                let rot = rotation_error(b.rotation, a.rotation * self.rest);
                let twist = rot.dot(n).abs();
                let tilt = (rot - n * rot.dot(n)).length();
                let half_w = width * 0.5;
                let opening = (dn + tilt * half_w).max(0.0);
                let sliding = slip_lin + (twist * half_w + dn.min(0.0)).max(0.0);
                opening.max(sliding) / self.break_gap
            } else {
                gap.length() / self.break_gap
            }
        } else {
            0.0
        };
        let angular = self.angular_impulse + self.limit_axis * self.limit_impulse + self.swing_axis * self.swing_impulse;
        let Some((normal_local, width)) = self.bearing else {
            let f_ratio = if self.break_force.is_finite() { (self.impulse.length() * inv_h) / self.break_force } else { 0.0 };
            let t_ratio = if self.break_torque.is_finite() { (angular.length() * inv_h) / self.break_torque } else { 0.0 };
            return gap_ratio.max(f_ratio).max(t_ratio);
        };
        let n = a.rotation * normal_local;
        let force = self.impulse * inv_h;
        let fn_val = force.dot(n);
        let pressing = fn_val.max(0.0) + contact_pressing.max(0.0);
        let tension = (-fn_val).max(0.0);
        let shear = (force - n * fn_val).length();
        let bending = (angular.length() * inv_h - pressing * width * 0.5).max(0.0);
        let rocks = matches!(self.kind, JointKind::Ball) && width > 0.0;
        let f_ratio = if self.break_force.is_finite() {
            let shear_cap = self.break_force + BED_FRICTION * pressing;
            // Bending and direct tension draw on the same bond at the opening edge.
            let flexure = if rocks { 0.35 * bending / (self.break_force * width * 0.25) } else { 0.0 };
            ((tension / self.break_force + flexure).powi(2) + (shear / shear_cap).powi(2)).sqrt()
        } else {
            0.0
        };
        let t_ratio = if self.break_torque.is_finite() {
            bending / self.break_torque
        } else {
            0.0
        };
        // A partly opened bed has less bonded area left to carry force.
        let combined = gap_ratio.max(f_ratio) + if rocks { 0.4 * gap_ratio.min(f_ratio) } else { 0.0 };
        combined.max(t_ratio)
    }

    #[allow(dead_code)]
    pub(crate) fn overloaded(&self, inv_h: f32, a: &SolverBody, b: &SolverBody, contact_pressing: f32) -> bool {
        self.load_ratio(inv_h, a, b, contact_pressing) > 1.0
    }

    pub(crate) fn bearing_normal(&self, a_rot: Quat) -> Option<Vec3> {
        self.bearing.map(|(n, _)| a_rot * n)
    }

    pub(crate) fn bearing(&self) -> Option<(Vec3, f32)> {
        self.bearing
    }

    /// Moves a plastic weld that is holding its yield torque to where it has got to, and says if
    /// that tears it.
    ///
    /// A plastic hinge: the weld can carry no more than the yield torque (see `solve_orientation`), so
    /// whatever the load asks beyond that turns the joint, and the rest pose follows the turn so
    /// the bend stays when the load goes. A weld that has bent `tear_rotation` radians in all
    /// has necked through.
    pub(crate) fn yield_plastic(&mut self, inv_h: f32, a: &SolverBody, b: &SolverBody) -> bool {
        if self.angular_impulse.length() * inv_h < self.yield_torque * 0.999 {
            return false;
        }
        let turn = rotation_error(b.rotation, a.rotation * self.rest);
        self.bent += turn.length();
        if self.bent >= self.tear_rotation {
            return true;
        }
        self.rest = (a.rotation.inverse() * Quat::from_scaled_axis(turn) * a.rotation * self.rest).normalize();
        false
    }

    /// Soft tissue that's been cut or shot through stretches and parts at less (see `JointDesc::stretches`).
    pub fn weaken(&mut self, force: f32) {
        self.desc.crush_force = self.desc.crush_force.min(force);
    }

    /// The second body's rotation in the first's space when the joint was made.
    pub fn rest_turn(&self) -> Quat {
        self.rest
    }

    /// Whether carrying `ratio` times what it can for another `h` seconds breaks it, or it's stretched
    /// as far as it goes.
    pub(crate) fn gives_way(&mut self, ratio: f32, h: f32) -> bool {
        const FAR_TOO_MUCH: f32 = 12.0;
        self.strained = if ratio > 1.0 { self.strained + h } else { 0.0 };
        (self.desc.parts && self.crush_left <= 0.0) || ratio > FAR_TOO_MUCH || (ratio > 1.0 && self.strained > self.desc.tolerance)
    }

    /// Moves a crushing joint that's at its crush force to where it has got to.
    pub(crate) fn crush(&mut self, inv_h: f32, a: &SolverBody, b: &SolverBody) {
        if self.crush_left <= 0.0 || self.impulse.length() * inv_h < self.desc.crush_force * 0.999 {
            return;
        }
        let given = a.rotation.inverse() * ((b.position + b.rotation * self.local_b) - (a.position + a.rotation * self.local_a));
        self.local_a += given;
        self.crush_left -= given.length();
    }

    pub(crate) fn has_bearing(&self) -> bool {
        self.bearing.is_some() || self.desc.quiet
    }

    pub(crate) fn indices(&self) -> (usize, usize) {
        (self.slots[0] as usize, self.slots[1] as usize)
    }

    /// Moves what's kept in the first body's space (`side` 0) or the second's into the space of what
    /// that body sits in, so the rows below needn't know about groups.
    pub(crate) fn seat(&mut self, side: usize, seat: &crate::group::Seat) {
        self.slots[side] = seat.slot;
        let turn = seat.turn;
        if side == 0 {
            self.local_a = seat.point(self.local_a);
            self.rest = (turn * self.rest).normalize();
            self.target = (turn * self.target).normalize();
            if let Some((normal, _)) = &mut self.bearing {
                *normal = turn * *normal;
            }
        } else {
            self.local_b = seat.point(self.local_b);
            self.rest = (self.rest * turn.inverse()).normalize();
            self.target = (self.target * turn.inverse()).normalize();
        }
        if let JointKind::Hinge { axis_a, axis_b, ref_a, ref_b } = &mut self.kind {
            for v in if side == 0 { [axis_a, ref_a] } else { [axis_b, ref_b] } {
                *v = turn * *v;
            }
        }
        if let Some(swing) = &mut self.swing {
            let axis = if side == 0 { &mut swing.axis_a } else { &mut swing.axis_b };
            *axis = turn * *axis;
        }
    }

    pub(crate) fn warm_start(&self, bodies: &Bodies) {
        let (ia, ib) = self.indices();
        let ra = bodies[ia].rotation * self.local_a;
        let rb = bodies[ib].rotation * self.local_b;
        apply_impulse(bodies, ia, ib, ra, rb, self.impulse);
        let angular = self.angular_impulse
            + self.limit_axis * self.limit_impulse
            + self.swing_axis * self.swing_impulse
            + self.muscle_impulse;
        apply_angular(bodies, ia, ib, angular);
    }

    pub(crate) fn solve(&mut self, bodies: &Bodies, soft: Softness, bearing_soft: Softness, inv_h: f32, use_bias: bool, contact_pressing: f32) {
        if self.desc.damping > 0.0 && !matches!(self.kind, JointKind::Weld) {
            self.solve_damping(bodies, inv_h);
        }
        if self.muscle != [0.0; 2] && !matches!(self.kind, JointKind::Weld) {
            self.solve_muscle(bodies, 1.0 / inv_h, use_bias);
        }
        match self.kind {
            JointKind::Weld => {
                self.solve_orientation(bodies, soft, inv_h, use_bias, self.yield_torque);
            }
            JointKind::Hinge { axis_a, axis_b, ref_a, ref_b } => {
                self.solve_hinge_axis(bodies, axis_a, axis_b, soft, use_bias);
                if let Some((lower, upper)) = self.limits {
                    self.solve_hinge_limit(bodies, axis_a, ref_a, ref_b, lower, upper, soft, inv_h, use_bias);
                }
            }
            JointKind::Ball => {}
        }
        if let Some(swing) = self.swing {
            self.solve_swing(bodies, swing, soft, inv_h, use_bias);
            if let (JointKind::Ball, Some((lower, upper))) = (self.kind, self.limits) {
                self.solve_twist_limit(bodies, swing.axis_b, lower, upper, soft, inv_h, use_bias);
            }
        }
        self.solve_point(bodies, soft, inv_h, use_bias, contact_pressing);
        if let (JointKind::Ball, Some((normal, width))) = (self.kind, self.bearing) {
            if width > 0.0 {
                let n = bodies[self.indices().0].rotation * normal;
                let pressing = self.impulse.dot(n).max(0.0) * inv_h + contact_pressing.max(0.0);
                let max_moment = self.break_force * width * 0.25 + pressing * width * 0.45;
                self.solve_orientation(bodies, bearing_soft, inv_h, use_bias, max_moment);
            }
        }
    }

    fn solve_point(&mut self, bodies: &Bodies, soft: Softness, inv_h: f32, use_bias: bool, contact_pressing: f32) {
        let (ia, ib) = self.indices();
        let (a, b) = (bodies[ia], bodies[ib]);
        let ra = a.rotation * self.local_a;
        let rb = b.rotation * self.local_b;
        let k = Mat3::from_diagonal(Vec3::splat(a.inv_mass + b.inv_mass))
            + skew(ra).transpose() * a.inv_inertia * skew(ra)
            + skew(rb).transpose() * b.inv_inertia * skew(rb);
        if k.determinant().abs() < 1e-12 {
            return;
        }
        let error = (b.position + rb) - (a.position + ra);
        let mut bias = if use_bias { error * soft.bias_rate } else { Vec3::ZERO };
        if let (true, JointKind::Ball, Some((normal, width))) = (use_bias, self.kind, self.bearing) {
            if width > 0.0 {
                let n = a.rotation * normal;
                bias += n * bias.dot(n).min(0.0) * 0.35;
            }
        }
        let (mass_scale, impulse_scale) = if use_bias || matches!(self.kind, JointKind::Weld) {
            (soft.mass_scale, soft.impulse_scale)
        } else {
            (1.0, 0.0)
        };
        let cdot = relative_velocity(bodies, ia, ib, ra, rb);
        let impulse = -(k.inverse() * (cdot + bias)) * mass_scale - self.impulse * impulse_scale;
        let mut next = self.impulse + impulse;
        if self.age > crate::world::SETTLE_TIME && self.break_force.is_finite() {
            if let Some((normal_local, _)) = self.bearing {
                let n = a.rotation * normal_local;
                let fn_imp = next.dot(n);
                let tangent = next - n * fn_imp;
                let pressing = fn_imp.max(0.0) * inv_h + contact_pressing.max(0.0);
                let max_t = (self.break_force / inv_h) * 2.2;
                let max_s = ((self.break_force + BED_FRICTION * pressing) / inv_h) * 2.2;
                let clamped_n = fn_imp.max(-max_t);
                let clamped_s = tangent.clamp_length_max(max_s);
                next = n * clamped_n + clamped_s;
            } else {
                next = next.clamp_length_max((self.break_force / inv_h) * 2.2);
            }
        }
        if self.crush_left > 0.0 {
            next = next.clamp_length_max(self.desc.crush_force / inv_h);
        }
        let applied = next - self.impulse;
        self.impulse = next;
        apply_impulse(bodies, ia, ib, ra, rb, applied);
    }

    fn solve_orientation(&mut self, bodies: &Bodies, soft: Softness, inv_h: f32, use_bias: bool, max_moment: f32) {
        let (ia, ib) = self.indices();
        let (a, b) = (bodies[ia], bodies[ib]);
        let k = a.inv_inertia + b.inv_inertia;
        if k.determinant().abs() < 1e-12 {
            return;
        }
        let error = rotation_error(b.rotation, a.rotation * self.rest);
        // Angular rows closing a loop can disagree on how to share a load; rigid relaxation lets
        // their forces drift apart without limit.
        let bias = if use_bias { error * soft.bias_rate } else { Vec3::ZERO };
        let (mass_scale, impulse_scale) = (soft.mass_scale, soft.impulse_scale);
        let mut impulse = -(k.inverse() * (b.w - a.w + bias)) * mass_scale - self.angular_impulse * impulse_scale;
        let wanted = self.angular_impulse + impulse;
        if max_moment.is_finite() {
            let held = wanted.clamp_length_max(max_moment / inv_h);
            impulse = held - self.angular_impulse;
        }
        self.angular_impulse += impulse;
        apply_angular(bodies, ia, ib, impulse);
    }

    fn solve_hinge_axis(&mut self, bodies: &Bodies, axis_a: Vec3, axis_b: Vec3, soft: Softness, use_bias: bool) {
        let (ia, ib) = self.indices();
        let (a, b) = (bodies[ia], bodies[ib]);
        let hinge_a = a.rotation * axis_a;
        let hinge_b = b.rotation * axis_b;
        let p = hinge_a.any_orthonormal_vector();
        let q = hinge_a.cross(p);

        // 2x2 block on the two directions perpendicular to the hinge
        let k = a.inv_inertia + b.inv_inertia;
        let (kp, kq) = (k * p, k * q);
        let (k11, k12, k22) = (p.dot(kp), p.dot(kq), q.dot(kq));
        let det = k11 * k22 - k12 * k12;
        if det.abs() < 1e-12 {
            return;
        }

        let error = hinge_a.cross(hinge_b);
        let (rate, mass_scale, impulse_scale) =
            if use_bias { (soft.bias_rate, soft.mass_scale, soft.impulse_scale) } else { (0.0, 1.0, 0.0) };
        let rhs = b.w - a.w + error * rate;
        let (r1, r2) = (p.dot(rhs), q.dot(rhs));
        let l1 = -(k22 * r1 - k12 * r2) / det * mass_scale - impulse_scale * p.dot(self.angular_impulse);
        let l2 = -(k11 * r2 - k12 * r1) / det * mass_scale - impulse_scale * q.dot(self.angular_impulse);
        let impulse = p * l1 + q * l2;
        self.angular_impulse += impulse;
        apply_angular(bodies, ia, ib, impulse);
    }

    #[allow(clippy::too_many_arguments)]
    fn solve_hinge_limit(
        &mut self,
        bodies: &Bodies,
        axis_a: Vec3,
        ref_a: Vec3,
        ref_b: Vec3,
        lower: f32,
        upper: f32,
        soft: Softness,
        inv_h: f32,
        use_bias: bool,
    ) {
        let (ia, ib) = self.indices();
        let hinge = bodies[ia].rotation * axis_a;
        let ra = bodies[ia].rotation * ref_a;
        let rb = bodies[ib].rotation * ref_b;
        let angle = hinge.dot(ra.cross(rb)).atan2(ra.dot(rb));

        let (axis, c) = if angle - lower < upper - angle { (hinge, angle - lower) } else { (-hinge, upper - angle) };
        if c > 0.15 {
            self.limit_impulse = 0.0;
            return;
        }
        self.limit_axis = axis;
        let mut acc = self.limit_impulse;
        solve_one_sided(bodies, ia, ib, axis, c, &mut acc, soft, inv_h, use_bias);
        self.limit_impulse = acc;
    }

    fn solve_swing(&mut self, bodies: &Bodies, swing: SwingLimit, soft: Softness, inv_h: f32, use_bias: bool) {
        let (ia, ib) = self.indices();
        let axis_a = bodies[ia].rotation * swing.axis_a;
        let axis_b = bodies[ib].rotation * swing.axis_b;
        let cross = axis_a.cross(axis_b);
        let sin = cross.length();
        let c = swing.max_angle - sin.atan2(axis_a.dot(axis_b));
        if sin < 1e-6 || c > 0.15 {
            self.swing_impulse = 0.0;
            return;
        }
        // rotating B about -cross closes the angle back up
        let axis = -cross / sin;
        self.swing_axis = axis;
        let mut acc = self.swing_impulse;
        solve_one_sided(bodies, ia, ib, axis, c, &mut acc, soft, inv_h, use_bias);
        self.swing_impulse = acc;
    }

    /// Keeps the second body's twist about its limb axis `axis_b` (its own space) within range. The
    /// twist is the part of its turn from the rest pose that is about that axis (swing-twist split).
    #[allow(clippy::too_many_arguments)]
    fn solve_twist_limit(&mut self, bodies: &Bodies, axis_b: Vec3, lower: f32, upper: f32, soft: Softness, inv_h: f32, use_bias: bool) {
        let (ia, ib) = self.indices();
        let (a, b) = (bodies[ia], bodies[ib]);
        let mut turn = (a.rotation * self.rest).inverse() * b.rotation;
        if turn.w < 0.0 {
            turn = -turn;
        }
        let angle = 2.0 * Vec3::new(turn.x, turn.y, turn.z).dot(axis_b).atan2(turn.w);
        // turning the second body about its limb axis turns the twist the same way
        let limb = b.rotation * axis_b;
        let (axis, c) = if angle - lower < upper - angle { (limb, angle - lower) } else { (-limb, upper - angle) };
        if c > 0.15 {
            self.limit_impulse = 0.0;
            return;
        }
        self.limit_axis = axis;
        let mut acc = self.limit_impulse;
        solve_one_sided(bodies, ia, ib, axis, c, &mut acc, soft, inv_h, use_bias);
        self.limit_impulse = acc;
    }

    /// Viscous drag on the bodies' relative spin, taken implicitly so a stiff joint can't overshoot.
    fn solve_damping(&mut self, bodies: &Bodies, inv_h: f32) {
        let (ia, ib) = self.indices();
        let (a, b) = (bodies[ia], bodies[ib]);
        let give = Mat3::from_diagonal(Vec3::splat(inv_h / self.desc.damping)) + a.inv_inertia + b.inv_inertia;
        if give.determinant().abs() < 1e-12 {
            return;
        }
        apply_angular(bodies, ia, ib, -(give.inverse() * (b.w - a.w)));
    }

    fn solve_muscle(&mut self, bodies: &Bodies, h: f32, use_bias: bool) {
        if !use_bias {
            return;
        }
        let (ia, ib) = self.indices();
        let (a, b) = (bodies[ia], bodies[ib]);
        let k = a.inv_inertia + b.inv_inertia;
        if k.determinant().abs() < 1e-12 {
            return;
        }
        let error = rotation_error(a.rotation * self.target, b.rotation);
        let ramp = (error.length() / 0.008).min(1.0);
        let gain = 8.0_f32.min(0.2 / h) * ramp * ramp * (3.0 - 2.0 * ramp);
        let spin = b.w - a.w;
        let impulse = k.inverse() * (error * gain - spin);
        let wanted = self.muscle_impulse + impulse;
        let strength = match self.kind {
            JointKind::Hinge { axis_a, .. } if wanted.dot(a.rotation * axis_a) < 0.0 => self.muscle[0],
            _ => self.muscle[1],
        };
        let along = spin.dot(wanted.normalize_or_zero()) / self.desc.muscle_speed;
        let hill = if along >= 0.0 {
            ((1.0 - along) / (1.0 + 3.0 * along)).max(0.0)
        } else {
            // Match the shortening slope at zero and flatten out at the eccentric limit.
            let t = (-4.0 * along).min(1.0);
            1.0 + t * (1.0 - 0.5 * t)
        };
        let accumulated = wanted.clamp_length_max(strength * hill * h);
        let applied = accumulated - self.muscle_impulse;
        self.muscle_impulse = accumulated;
        apply_angular(bodies, ia, ib, applied);
    }
}

/// Angular inequality row: keeps `c >= 0`, where rotating B about `axis` increases `c`.
#[allow(clippy::too_many_arguments)]
fn solve_one_sided(
    bodies: &Bodies,
    ia: usize,
    ib: usize,
    axis: Vec3,
    c: f32,
    accumulated: &mut f32,
    soft: Softness,
    inv_h: f32,
    use_bias: bool,
) {
    let (a, b) = (&bodies[ia], &bodies[ib]);
    let k = axis.dot((a.inv_inertia + b.inv_inertia) * axis);
    if k < 1e-9 {
        return;
    }
    let (bias, mass_scale, impulse_scale) = row_softness(c, soft, inv_h, use_bias, true);
    let cdot = axis.dot(b.w - a.w);
    let lambda = -(cdot + bias) / k * mass_scale - impulse_scale * *accumulated;
    let new = (*accumulated + lambda).max(0.0);
    let applied = new - *accumulated;
    *accumulated = new;
    apply_angular(bodies, ia, ib, axis * applied);
}
