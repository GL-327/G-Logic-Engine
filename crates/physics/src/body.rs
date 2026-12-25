use crate::hull::Hull;
use glam::{Mat3, Mat4, Quat, Vec3};
use std::sync::Arc;

pub type BodyHandle = crate::Handle;

#[derive(Clone, Debug)]
pub enum Shape {
    Sphere { radius: f32 },
    /// Hulls should be centered on their center of mass; fracture output already is.
    Hull(Arc<Hull>),
    /// Infinite plane through the body origin facing local +Y. Static bodies only.
    Plane,
}

impl Shape {
    pub fn sphere(radius: f32) -> Shape {
        Shape::Sphere { radius }
    }

    pub fn cuboid(half_extents: Vec3) -> Shape {
        Shape::Hull(Arc::new(Hull::cuboid(half_extents)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyKind {
    Dynamic,
    Static,
    /// Moved by setting velocity; pushes dynamics but isn't pushed back.
    Kinematic,
}

#[derive(Clone, Debug)]
pub struct Body {
    pub kind: BodyKind,
    pub shape: Shape,
    pub position: Vec3,
    pub rotation: Quat,
    pub linear_velocity: Vec3,
    pub angular_velocity: Vec3,
    pub friction: f32,
    pub restitution: f32,
    pub linear_damping: f32,
    pub angular_damping: f32,
    pub gravity_scale: f32,
    /// How stiff its contacts are, Hz; zero leaves it to the world. A light body that carries a heavy
    /// one through a joint, a foot under a person, needs stiffer contacts or it sinks into what it
    /// stands on, since a soft contact springs in proportion to the body's own mass.
    pub contact_hertz: f32,
    /// How far its surface gives under another body that gives too, m: the skin and fat over a
    /// limb. Two such bodies press on each other only once they overlap by both their gives, as
    /// thighs do at the crotch and an arm does lying against the ribs.
    pub give: f32,
    /// kg/m³. Kept around so fracture pieces get the right mass.
    pub density: f32,
    /// Bodies sharing a non-zero group never collide with each other, unless both say they do: a
    /// person's limbs meet each other, and what's in their hands passes through all of them.
    pub collision_group: u32,
    pub collides_in_group: bool,
    /// Nothing touches it, nor it anything: somebody being got to their feet through whatever's lying on them.
    pub untouched: bool,
    /// It goes by what can't be moved as if it weren't there: the arms of somebody walking past a shelf.
    pub passes_fixed: bool,
    /// A bit of something broken, one of hundreds: they go through each other, and lie still sooner than anything else.
    pub(crate) litter: bool,
    pub user_data: u64,
    pub(crate) top_contact_normal: Option<Vec3>,
    pub(crate) bottom_contacts_only: bool,
    /// Part of a house's frame, bonded in with the stone it's built in (see `World::bind_bonded_into`): the rules that
    /// judge what of a building stands, and where a blow on it goes, leave it out of the masonry.
    pub(crate) framing: bool,
    pub(crate) group_motion: Option<crate::group::MemberMotion>,
    pub(crate) inv_mass: f32,
    pub(crate) inv_inertia: Mat3,
    pub(crate) force: Vec3,
    pub(crate) torque: Vec3,
    pub(crate) sleeping: bool,
    pub(crate) sleep_time: f32,
    /// Where it was and how it was turned when it last got anywhere, and how long ago that is, s.
    pub(crate) lay: (Vec3, Quat),
    pub(crate) lain: f32,
}

impl Body {
    /// How long a body has to have gone nowhere to be lying still, however it trembles, s, and how far is anywhere, m.
    const LIES: f32 = 0.5;
    const ANYWHERE: f32 = 0.005;
    /// How long one that's been woken has to get somewhere, s. Falling, that's 5 cm.
    const STIRS: f32 = 0.1;

    /// Whether it's been in one place long enough to be lying there, `dt` having gone by.
    pub(crate) fn lies(&mut self, dt: f32) -> bool {
        let turned = 1.0 - self.lay.1.dot(self.rotation).powi(2);
        if self.position.distance_squared(self.lay.0) > Self::ANYWHERE.powi(2) || 4.0 * turned * self.reach().powi(2) > Self::ANYWHERE.powi(2) {
            (self.lay, self.lain) = ((self.position, self.rotation), 0.0);
        }
        self.lain += dt;
        self.has_lain()
    }

    pub(crate) fn has_lain(&self) -> bool {
        self.lain > Self::LIES
    }

    fn base(kind: BodyKind, shape: Shape, density: f32) -> Body {
        Body {
            kind,
            shape,
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            linear_velocity: Vec3::ZERO,
            angular_velocity: Vec3::ZERO,
            friction: 0.6,
            restitution: 0.0,
            linear_damping: 0.01,
            angular_damping: 0.05,
            gravity_scale: 1.0,
            contact_hertz: 0.0,
            give: 0.0,
            density,
            collision_group: 0,
            collides_in_group: false,
            untouched: false,
            passes_fixed: false,
            litter: false,
            user_data: 0,
            top_contact_normal: None,
            bottom_contacts_only: false,
            framing: false,
            group_motion: None,
            inv_mass: 0.0,
            inv_inertia: Mat3::ZERO,
            force: Vec3::ZERO,
            torque: Vec3::ZERO,
            sleeping: false,
            sleep_time: 0.0,
            lay: (Vec3::ZERO, Quat::IDENTITY),
            lain: 0.0,
        }
    }

    pub fn new_dynamic(shape: Shape, density: f32) -> Body {
        let (mass, inertia) = match &shape {
            Shape::Sphere { radius } => {
                let mass = density * 4.0 / 3.0 * std::f32::consts::PI * radius.powi(3);
                (mass, Mat3::from_diagonal(Vec3::splat(0.4 * mass * radius * radius)))
            }
            Shape::Hull(hull) => {
                let props = hull.mass_properties(density);
                (props.mass, props.inertia)
            }
            Shape::Plane => panic!("planes can only be static"),
        };
        let mass = mass.max(1e-4);
        // Fracture slivers have near-zero inertia on one axis and spin like crazy without a floor.
        let inertia = inertia + Mat3::from_diagonal(Vec3::splat(mass * 1e-3));

        let mut body = Body::base(BodyKind::Dynamic, shape, density);
        body.inv_mass = 1.0 / mass;
        body.inv_inertia = inertia.inverse();
        body
    }

    pub fn new_static(shape: Shape) -> Body {
        Body::base(BodyKind::Static, shape, 1000.0)
    }

    pub fn new_kinematic(shape: Shape) -> Body {
        Body::base(BodyKind::Kinematic, shape, 1000.0)
    }

    pub fn with_position(mut self, position: Vec3) -> Self {
        self.position = position;
        self
    }

    pub fn with_rotation(mut self, rotation: Quat) -> Self {
        self.rotation = rotation;
        self
    }

    pub fn with_velocity(mut self, velocity: Vec3) -> Self {
        self.linear_velocity = velocity;
        self
    }

    pub fn with_friction(mut self, friction: f32) -> Self {
        self.friction = friction;
        self
    }

    /// Surface tiles share internal walls. Only the upward face can support contacts.
    pub fn with_top_contacts_only(mut self) -> Self {
        assert!(!self.is_dynamic());
        self.top_contact_normal = Some(match &self.shape {
            Shape::Hull(hull) => hull.faces.iter().max_by(|a, b| a.normal.y.total_cmp(&b.normal.y)).unwrap().normal,
            Shape::Plane => Vec3::Y,
            Shape::Sphere { .. } => panic!("a sphere has no top face"),
        });
        self
    }

    pub fn with_bottom_contacts_only(mut self) -> Self {
        self.bottom_contacts_only = true;
        self
    }

    pub fn with_restitution(mut self, restitution: f32) -> Self {
        self.restitution = restitution;
        self
    }

    pub fn with_density(mut self, density: f32) -> Self {
        self.density = density;
        self
    }

    pub fn is_dynamic(&self) -> bool {
        self.kind == BodyKind::Dynamic
    }

    pub fn is_sleeping(&self) -> bool {
        self.sleeping
    }

    /// Puts a dynamic body to rest until something reaches it. Builders use it so intact
    /// masonry starts frozen instead of sagging into its load.
    pub fn sleep(&mut self) {
        self.sleeping = true;
        self.linear_velocity = Vec3::ZERO;
        self.angular_velocity = Vec3::ZERO;
    }

    pub fn wake(&mut self) {
        self.sleeping = false;
        self.sleep_time = 0.0;
        self.lain = self.lain.min(Self::LIES - Self::STIRS);
    }

    pub fn mass(&self) -> f32 {
        if self.inv_mass > 0.0 { 1.0 / self.inv_mass } else { 0.0 }
    }

    pub fn inv_mass(&self) -> f32 {
        self.inv_mass
    }

    pub fn world_inv_inertia(&self) -> Mat3 {
        let r = Mat3::from_quat(self.rotation);
        r * self.inv_inertia * r.transpose()
    }

    pub fn transform(&self) -> Mat4 {
        Mat4::from_rotation_translation(self.rotation, self.position)
    }

    pub fn to_world(&self, local: Vec3) -> Vec3 {
        self.position + self.rotation * local
    }

    pub fn to_local(&self, world: Vec3) -> Vec3 {
        self.rotation.inverse() * (world - self.position)
    }

    /// The area its faces turned towards `toward` (world) show along it, and the middle of that area in
    /// its own space: what air flowing at it, or a blast wave, pushes on. Exact for convex shapes.
    pub fn area_facing(&self, toward: Vec3) -> (f32, Vec3) {
        match &self.shape {
            Shape::Sphere { radius } => (std::f32::consts::PI * radius * radius, Vec3::ZERO),
            Shape::Hull(hull) => {
                let local = self.rotation.inverse() * toward;
                let (mut area, mut center) = (0.0, Vec3::ZERO);
                for face in &hull.faces {
                    let facing = face.normal.dot(local);
                    if facing <= 0.0 {
                        continue;
                    }
                    let (face_area, face_center) = crate::world::polygon_area(face.indices.iter().map(|&i| hull.vertices[i as usize]));
                    area += face_area * facing;
                    center += face_center * face_area * facing;
                }
                (area, if area > 0.0 { center / area } else { Vec3::ZERO })
            }
            Shape::Plane => (0.0, Vec3::ZERO),
        }
    }

    pub fn velocity_at(&self, point: Vec3) -> Vec3 {
        self.linear_velocity + self.angular_velocity.cross(point - self.position)
    }

    pub fn apply_impulse(&mut self, impulse: Vec3, point: Vec3) {
        if self.kind != BodyKind::Dynamic {
            return;
        }
        self.wake();
        self.linear_velocity += impulse * self.inv_mass;
        self.angular_velocity += self.world_inv_inertia() * (point - self.position).cross(impulse);
    }

    pub fn apply_force(&mut self, force: Vec3) {
        self.force += force;
    }

    pub fn apply_force_at(&mut self, force: Vec3, point: Vec3) {
        self.force += force;
        self.torque += (point - self.position).cross(force);
    }

    pub fn apply_torque(&mut self, torque: Vec3) {
        self.torque += torque;
    }

    pub(crate) fn plane(&self) -> (Vec3, f32) {
        let n = self.rotation * Vec3::Y;
        (n, n.dot(self.position))
    }

    /// Distance from the body's origin to its farthest point.
    pub fn reach(&self) -> f32 {
        match &self.shape {
            Shape::Sphere { radius } => *radius,
            Shape::Hull(hull) => hull.min.abs().max(hull.max.abs()).length(),
            Shape::Plane => f32::INFINITY,
        }
    }

    pub fn aabb(&self) -> (Vec3, Vec3) {
        match &self.shape {
            Shape::Sphere { radius } => (self.position - *radius, self.position + *radius),
            Shape::Hull(hull) => {
                let r = Mat3::from_quat(self.rotation);
                let abs = Mat3::from_cols(r.x_axis.abs(), r.y_axis.abs(), r.z_axis.abs());
                let center = self.position + r * ((hull.min + hull.max) * 0.5);
                let extent = abs * ((hull.max - hull.min) * 0.5);
                (center - extent, center + extent)
            }
            Shape::Plane => (Vec3::splat(f32::NEG_INFINITY), Vec3::splat(f32::INFINITY)),
        }
    }
}
