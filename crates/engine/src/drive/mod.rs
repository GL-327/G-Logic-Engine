//! Standalone driving dynamics in SI units. Body space is +X left, +Y up, +Z forward.
//! Wheel arrays are front left, front right, rear left, rear right.

mod brakes;
mod powertrain;
mod spec;
mod suspension;
#[cfg(test)]
mod tests;
mod tire;
pub mod validation;

pub use brakes::{Brake, BrakeSpec, Disc};
pub use powertrain::{Differential, Engine, EngineDamage, Gearbox, Powertrain};
pub(crate) use powertrain::FluidLeaks;
pub use spec::{Aero, Spec, COUPE, HATCHBACK, ROADSTER};
pub use suspension::{Axle, Steering};
pub use tire::{Tire, TireSpec};

use glam::{Vec2, Vec3};

use self::spec::side;
pub(crate) use self::spec::HUB_DROP;
pub(crate) use self::tire::RIM_RADIUS;
use self::tire::{Condition, Contact, Patch, TreadMotion};

#[derive(Clone, Copy, Debug)]
pub struct Motion {
    /// Centre-of-mass velocity, m/s, and angular velocity, rad/s, in body axes.
    pub velocity: Vec3,
    pub angular: Vec3,
    /// External gravity in body axes. The caller applies this to the body.
    pub gravity: Vec3,
    pub air_velocity: Vec3,
    pub ambient: f32,
}

impl Default for Motion {
    fn default() -> Self {
        Self { velocity: Vec3::ZERO, angular: Vec3::ZERO, gravity: -9.81 * Vec3::Y, air_velocity: Vec3::ZERO, ambient: 20.0 }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Ground {
    /// Distance along -Y from the corresponding spec mount. Infinity is a miss.
    pub distance: f32,
    /// Unit normal and surface velocity in body axes.
    pub normal: Vec3,
    pub velocity: Vec3,
    /// Dry grip relative to asphalt, and wetness and looseness in 0..=1.
    pub grip: f32,
    pub wetness: f32,
    pub looseness: f32,
    /// Standing water depth in metres.
    pub water_depth: f32,
}

impl Default for Ground {
    fn default() -> Self {
        Self { distance: f32::INFINITY, normal: Vec3::Y, velocity: Vec3::ZERO, grip: 1.0, wetness: 0.0, looseness: 0.0, water_depth: 0.0 }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Controls {
    /// Pedals in 0..=1. Clutch at 1 is fully disengaged.
    pub throttle: f32,
    pub brake: f32,
    pub clutch: f32,
    /// Positive steers left, in -1..=1.
    pub steer: f32,
    pub handbrake: f32,
    /// -1 reverse, 0 neutral, 1..=6 forward. Use the clutch to shift.
    pub gear: i8,
    pub abs: bool,
    pub traction_control: bool,
    pub starter: bool,
}

impl Default for Controls {
    fn default() -> Self {
        Self { throttle: 0.0, brake: 0.0, clutch: 0.0, steer: 0.0, handbrake: 0.0, gear: 0, abs: true, traction_control: true, starter: false }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WheelDamage {
    /// Additional toe-in and camber in radians in the wheel's own alignment convention.
    pub toe: f32,
    pub camber: f32,
    /// Fraction of the spring rate and preload lost, in 0..=1.
    pub lost_stiffness: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Wheel {
    /// Positive spin rolls forward; positive travel compresses the suspension.
    pub spin: f32,
    pub travel: f32,
    pub tire: Tire,
    pub brake: Brake,
    pub damage: WheelDamage,
    pub(crate) hub_speed: f32,
    pub(crate) phase: f32,
    lateral_force: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WheelPush {
    /// Average contact force during the step, in body axes.
    pub force: Vec3,
    /// Patch position at the start of the step, relative to the body's centre.
    pub patch: Vec3,
    /// Average tire self-aligning couple (N·m), positive about the contact normal.
    pub aligning: f32,
    /// Average steering-axis torque including mechanical trail and scrub.
    pub steering: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct WheelState {
    pub touching: bool,
    pub load: f32,
    pub slip_speed: f32,
    pub friction_power: f32,
    pub friction_force: f32,
    pub grip: f32,
    pub looseness: f32,
    pub off_rim: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Push {
    /// Average external force and torque about the centre of mass, in body axes.
    /// Includes all wheel contacts and aero, so apply these once to the body.
    pub force: Vec3,
    pub torque: Vec3,
    pub wheels: [WheelPush; 4],
}

#[derive(Clone, Debug)]
pub struct Drive {
    pub wheels: [Wheel; 4],
    pub powertrain: Powertrain,
    pub(crate) service_brakes: [bool; 4],
    pub(crate) wheel_states: [WheelState; 4],
}

impl Drive {
    /// Starts at nominal ride height, with a warm idling engine in neutral.
    pub fn new(spec: &Spec, ambient: f32) -> Self {
        Self {
            wheels: [Wheel {
                spin: 0.0,
                travel: 0.0,
                tire: Tire::new(ambient),
                brake: Brake::new(ambient),
                damage: WheelDamage::default(),
                hub_speed: 0.0,
                phase: 0.0,
                lateral_force: 0.0,
            }; 4],
            powertrain: Powertrain::new(&spec.engine, ambient),
            service_brakes: [true; 4],
            wheel_states: [WheelState::default(); 4],
        }
    }

    pub(crate) fn clear_contact(&mut self) {
        for wheel in &mut self.wheels {
            wheel.tire.release();
            wheel.lateral_force = 0.0;
        }
    }

    /// Advances the car by dt seconds (normally 1/240 s). Ground is sampled
    /// at the mounts and extrapolated over the internal steps at constant motion.
    pub fn step(&mut self, spec: &Spec, body: &Motion, ground: [Ground; 4], controls: &Controls, dt: f32) -> Push {
        self.step_at(spec, body, spec.mounts(), ground, controls, dt)
    }

    pub(crate) fn step_at(&mut self, spec: &Spec, body: &Motion, mounts: [Vec3; 4], ground: [Ground; 4], controls: &Controls, dt: f32) -> Push {
        if !dt.is_finite() || dt <= 0.0 {
            return Push::default();
        }
        let steer = spec.steering.wheel_angles(controls.steer, spec.wheelbase, spec.axles[0].track);
        let speed = body.velocity.length();
        // The bristle spring near standstill needs the finer step. At highway
        // speeds the slip relaxation and the exact clutch impulse damp it.
        let frequency = if body.velocity.z.abs() < 35.0 { 960.0 } else { 480.0 };
        let count = (dt * frequency).ceil() as u32;
        let h = dt / count as f32;
        let mut push = Push::default();
        let driven = 2 * spec.gearbox.driven_axle;
        let clutch = controls.clutch.clamp(0.0, 1.0);
        let service = controls.brake.clamp(0.0, 1.0);
        let handbrake = controls.handbrake.clamp(0.0, 1.0);
        let mount_velocity = mounts.map(|m| body.velocity + body.angular.cross(m));
        let tires: [Condition; 4] = std::array::from_fn(|i| {
            self.wheels[i].tire.leak(dt);
            Condition::new(&spec.tire, &self.wheels[i].tire)
        });
        let mut brake_heat = [0.0; 4];
        for (i, result) in push.wheels.iter_mut().enumerate() {
            result.patch = mounts[i]
                - Vec3::Y * if ground[i].distance.is_finite() { ground[i].distance } else { HUB_DROP - self.wheels[i].travel + spec.tire.radius };
        }

        for sub in 0..count {
            self.wheel_states = [WheelState::default(); 4];
            self.powertrain.select(&spec.gearbox, controls.gear, clutch, 0.5 * (self.wheels[driven].spin + self.wheels[driven + 1].spin), h);
            self.powertrain.combustion(&spec.engine, controls, speed, body.ambient, h);
            let travel = self.wheels.map(|w| w.travel);
            let side_force =
                [self.wheels[0].lateral_force + self.wheels[1].lateral_force, self.wheels[2].lateral_force + self.wheels[3].lateral_force];
            let mut brake = [(0.0, 0.0); 4];
            let mut excess_slip = 0.0f32;

            for (i, (wheel, contact)) in self.wheels.iter_mut().zip(ground.iter()).enumerate() {
                let axle = &spec.axles[i / 2];
                let side = side(i);
                let tire = &spec.tire;
                let condition = &tires[i];
                let radius = condition.radius - wheel.tire.radius_loss(wheel.phase);
                let rate = condition.vertical_rate;
                let relative = mount_velocity[i] - contact.velocity;
                let normal = contact.normal;
                let mut longitudinal = 0.0;
                let mut rolling_radius = radius;
                let mut force = Vec3::ZERO;
                let mut normal_load = 0.0;
                if contact.distance.is_finite() && normal.y > 0.05 {
                    let distance = contact.distance + relative.dot(normal) / normal.y * (sub as f32 + 0.5) * h;
                    let patch = mounts[i] - Vec3::Y * distance;
                    let depth = radius - (distance - HUB_DROP + travel[i]) * normal.y;
                    if depth > 0.0 {
                        let depth_speed = -(relative + Vec3::Y * (wheel.hub_speed - mount_velocity[i].y)).dot(normal);
                        normal_load = (rate * depth + condition.vertical_damping * depth_speed + 2.0e6 * (depth - 0.055).max(0.0).powi(2)).max(0.0);
                        if !wheel.tire.off_rim && depth > 0.07 {
                            // A tall edge can pinch the tire even when the selected supporting face is level.
                            let pinch = 0.5 * tire.vertical_rate * depth * depth;
                            let strike = 0.5 * axle.unsprung_mass * depth_speed.max(0.0).powi(2);
                            wheel.tire.impact(pinch + strike);
                        }
                        rolling_radius -= (0.5 * normal_load / rate).min(0.055);
                    }
                    if normal_load > 0.0 {
                        let turn = steer.get(i).copied().unwrap_or(0.0);
                        let toe = axle.toe + axle.toe_gain * travel[i] + wheel.damage.toe;
                        let angle = turn - side * toe - wheel.lateral_force * axle.compliance;
                        let (sin, cos) = angle.sin_cos();
                        let forward = Vec3::new(sin, 0.0, cos);
                        let left = normal.cross(forward).normalize();
                        let forward = left.cross(normal);
                        let camber = -side * (axle.camber + travel[i] * axle.camber_gain + wheel.damage.camber)
                            - turn.sin() * spec.steering.caster.sin()
                            + normal.dot(Vec3::new(cos, 0.0, -sin));
                        let v = body.velocity + body.angular.cross(patch) - contact.velocity;
                        let velocity = Vec2::new(v.dot(forward), v.dot(left));
                        longitudinal = velocity.x;
                        let effective_mass = Vec2::new(axle.wheel_inertia / rolling_radius.powi(2), 0.18 * spec.mass);
                        let model = Patch::new(
                            tire,
                            condition,
                            contact,
                            Contact { load: normal_load, camber, side, speed: velocity.x.abs(), effective_mass },
                        );
                        let tread = TreadMotion { velocity, spin_speed: wheel.spin * rolling_radius, phase: wheel.phase };
                        let response = wheel.tire.forces(&model, tread, h);
                        let slip = tread.velocity - Vec2::new(tread.spin_speed, 0.0);
                        let rolling = model.rolling(tire, longitudinal);
                        let scrub = condition.scrub * normal_load * (longitudinal * 2.0).clamp(-1.0, 1.0);
                        self.wheel_states[i] = WheelState {
                            touching: true,
                            load: normal_load,
                            slip_speed: slip.length(),
                            friction_power: (response.force * slip).abs().element_sum(),
                            friction_force: response.force.length() + scrub.abs(),
                            grip: contact.grip,
                            looseness: contact.looseness,
                            off_rim: wheel.tire.off_rim,
                        };
                        wheel.tire.heat(&model, response.force, tread, rolling + scrub.abs(), body.ambient, h);
                        wheel.spin -= response.force.x * rolling_radius * h / axle.wheel_inertia;
                        wheel.spin -=
                            wheel.spin.clamp(-rolling * rolling_radius * h / axle.wheel_inertia, rolling * rolling_radius * h / axle.wheel_inertia);
                        force = normal_load * normal + (response.force.x - scrub) * forward + response.force.y * left;
                        push.torque += patch.cross(force) + response.aligning * normal;
                        push.wheels[i].aligning += response.aligning;
                        if i < 2 {
                            let mechanical = -response.force.y * spec.steering.trail - side * response.force.x * spec.steering.scrub;
                            push.wheels[i].steering += (response.aligning + mechanical) * spec.steering.caster.cos() * spec.steering.kingpin.cos();
                        }
                    }
                }
                if normal_load == 0.0 {
                    wheel.tire.release();
                }

                let spring = axle.force(
                    travel[i],
                    travel[i ^ 1],
                    wheel.hub_speed - mount_velocity[i].y,
                    1.0 - wheel.damage.lost_stiffness.clamp(0.0, 1.0),
                    spec.static_load(i / 2) - axle.unsprung_mass * 9.81,
                );
                // The roll centre shifts some load directly through the links,
                // leaving the springs to carry only the elastic part.
                let jacking = -side * side_force[i / 2] * axle.roll_center / axle.track;
                wheel.hub_speed += ((normal_load * normal.y - spring - jacking) / axle.unsprung_mass + body.gravity.y) * h;
                let next = travel[i] + (wheel.hub_speed - mount_velocity[i].y) * h;
                wheel.travel = next.clamp(-axle.droop_travel, axle.bump_travel);
                if wheel.travel != next {
                    wheel.hub_speed = mount_velocity[i].y;
                }

                if i / 2 == spec.gearbox.driven_axle && normal_load > 0.0 {
                    let tread_speed = wheel.spin * rolling_radius;
                    let ahead = if self.powertrain.gear < 0 { -1.0 } else { 1.0 };
                    excess_slip = excess_slip.max((tread_speed - longitudinal) * ahead / longitudinal.abs().max(2.5) - 0.14);
                }
                // Speculative lockup protection uses the steady tire load. Brief upward
                // load pulses during pitch recovery should not pull ABS toward more slip.
                let smooth_load = wheel.brake.abs_load.get_or_insert(normal_load);
                let load_rise = normal_load - *smooth_load;
                *smooth_load += load_rise * h / (0.17 + h);
                let pedal = if self.service_brakes[i] { service } else { 0.0 };
                let abs_limit = (controls.abs && pedal > 0.0 && longitudinal.abs() > 2.0).then(|| {
                    // [E] Load shifts the slip at peak force, and loose
                    // surfaces need more slip to build braking force.
                    let overload = (load_rise / 1000.0).clamp(0.0, 1.0);
                    let slip = 0.125 + 0.080 * (1.0 - normal_load / 3600.0).clamp(-0.35, 0.60)
                        + 0.06 * contact.looseness.clamp(0.0, 1.0) - 0.065 * overload;
                    let floor = (1.0 - slip) * longitudinal.abs() / rolling_radius;
                    (wheel.spin * longitudinal.signum() - floor).max(0.0) * axle.wheel_inertia / h
                });
                let brake_budget = wheel.brake.torque(&spec.brakes, brakes::Request { axle: i / 2, pedal, handbrake, abs_limit }, h) * h;
                let (used, work) = brake_spin(&mut wheel.spin, axle.wheel_inertia, brake_budget);
                brake[i] = (brake_budget - used, work);
                wheel.lateral_force = force.x - normal_load * normal.x;
                push.wheels[i].force += force;
                push.force += force;
            }

            if controls.traction_control && controls.throttle > 0.0 {
                let allowed = (1.0 - 1.6 * excess_slip).clamp(0.15, 1.0);
                self.powertrain.traction += (allowed - self.powertrain.traction).clamp(-20.0 * h, 14.0 * h);
            } else {
                self.powertrain.traction = 1.0;
            }
            let mut spins = [self.wheels[driven].spin, self.wheels[driven + 1].spin];
            self.powertrain.transmit(spec, clutch, &mut spins, body.ambient, h);
            self.wheels[driven].spin = spins[0];
            self.wheels[driven + 1].spin = spins[1];
            for (i, (wheel, (budget, work))) in self.wheels.iter_mut().zip(brake).enumerate() {
                let (_, added) = brake_spin(&mut wheel.spin, spec.axles[i / 2].wheel_inertia, budget);
                brake_heat[i] += work + added;
                wheel.phase += wheel.spin * h;
            }
        }
        for (i, wheel) in self.wheels.iter_mut().enumerate() {
            wheel.brake.heat(&spec.brakes.discs[i / 2], brake_heat[i] / dt, speed, body.ambient, dt);
            wheel.phase %= std::f32::consts::TAU;
        }

        let mean = 1.0 / count as f32;
        push.force *= mean;
        push.torque *= mean;
        for wheel in &mut push.wheels {
            wheel.force *= mean;
            wheel.aligning *= mean;
            wheel.steering *= mean;
        }
        aero(spec, body.velocity - body.air_velocity, &mut push);
        push
    }

    pub(crate) fn wheel_states(&self) -> [WheelState; 4] {
        self.wheel_states
    }
}

fn brake_spin(spin: &mut f32, inertia: f32, budget: f32) -> (f32, f32) {
    let old = *spin;
    let impulse = (old * inertia).clamp(-budget, budget);
    *spin -= impulse / inertia;
    (impulse.abs(), impulse * 0.5 * (old + *spin))
}

fn aero(spec: &Spec, air: Vec3, push: &mut Push) {
    let speed2 = air.x * air.x + air.z * air.z;
    if speed2 < 1.0e-6 {
        return;
    }
    let q = 0.5 * 1.225 * speed2;
    let yaw = air.x.atan2(air.z.abs()).clamp(-0.45, 0.45);
    let drag = -q * spec.aero.drag_area * (1.0 + 2.63 * yaw * yaw) * air.z / speed2.sqrt();
    let side = -q * spec.aero.side_area * yaw;
    push.force += Vec3::new(side, 0.0, drag);
    push.torque.y += spec.aero.side_center * side;
    for axle in 0..2 {
        let lift = q * spec.aero.lift_area[axle] * (1.0 + 9.85 * yaw * yaw);
        push.force.y += lift;
        push.torque.x -= spec.axle_z(axle) * lift;
    }
}

const fn radians(degrees: f32) -> f32 {
    degrees * (std::f32::consts::PI / 180.0)
}

fn smoothstep(lower: f32, upper: f32, value: f32) -> f32 {
    let x = ((value - lower) / (upper - lower)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn lookup(points: &[(f32, f32)], x: f32) -> f32 {
    let first = points[0];
    if x <= first.0 {
        return first.1;
    }
    for pair in points.windows(2) {
        let [(x0, y0), (x1, y1)] = [pair[0], pair[1]];
        if x < x1 {
            return y0 + (y1 - y0) * ((x - x0) / (x1 - x0));
        }
    }
    points[points.len() - 1].1
}
