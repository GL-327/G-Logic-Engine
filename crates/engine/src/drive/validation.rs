use glam::{Quat, Vec3};

use super::*;

pub(super) const DT: f32 = 1.0 / 240.0;
const G: f32 = 9.81;
const PAD: f32 = 45.72;

pub(super) struct Car<'a> {
    spec: &'a Spec,
    pub(super) drive: Drive,
    pub(super) position: Vec3,
    pub(super) rotation: Quat,
    pub(super) velocity: Vec3,
    pub(super) angular: Vec3,
    road: Vec3,
}

impl<'a> Car<'a> {
    pub(super) fn new(spec: &'a Spec, speed: f32, slope: f32) -> Self {
        let rotation = Quat::from_rotation_x(slope);
        let drive = Drive::new(spec, 20.0);
        let mut car = Self {
            spec,
            drive,
            position: spec.cg_height * (rotation * Vec3::Y),
            rotation,
            velocity: rotation * Vec3::Z * speed,
            angular: Vec3::ZERO,
            road: rotation * Vec3::Y,
        };
        for (i, wheel) in car.drive.wheels.iter_mut().enumerate() {
            let radius = spec.tire.radius - 0.5 * spec.static_load(i / 2) / spec.tire.vertical_rate;
            wheel.spin = speed / radius;
        }
        car
    }

    pub(super) fn inputs(&self) -> (Motion, [Ground; 4]) {
        let local = self.rotation.conjugate();
        let motion = Motion {
            velocity: local * self.velocity,
            angular: self.angular,
            gravity: local * -Vec3::Y * G,
            ..Motion::default()
        };
        let normal = local * self.road;
        let ground = self.spec.mounts().map(|p| Ground {
            distance: if normal.y > 0.05 {
                (self.road.dot(self.position) + normal.dot(p)) / normal.y
            } else {
                f32::INFINITY
            },
            normal,
            ..Ground::default()
        });
        (motion, ground)
    }

    pub(super) fn step(&mut self, controls: &Controls, target_speed: Option<f32>) -> Push {
        let (motion, ground) = self.inputs();
        let push = self.drive.step(self.spec, &motion, ground, controls, DT);
        let mut acceleration = self.rotation * push.force / self.spec.mass - G * Vec3::Y;
        if let Some(speed) = target_speed {
            // Speed servo along the path for steady-state tire/suspension tests.
            // It applies no moment and does not steer or constrain the body.
            let flat = self.velocity - self.velocity.dot(self.road) * self.road;
            acceleration += flat.normalize_or_zero()
                * ((speed - flat.length()) * 8.0 + 0.5 * 1.225 * self.spec.aero.drag_area * speed * speed / self.spec.mass);
        }
        self.velocity += acceleration * DT;
        self.position += self.velocity * DT;
        let momentum = self.spec.inertia * self.angular;
        self.angular += (push.torque - self.angular.cross(momentum)) / self.spec.inertia * DT;
        self.rotation = (self.rotation * Quat::from_scaled_axis(self.angular * DT)).normalize();
        push
    }

    pub(super) fn speed(&self) -> f32 {
        self.velocity.x.hypot(self.velocity.z)
    }
}

#[derive(Default)]
struct Driver {
    gear: i8,
    clutch_time: f32,
}

impl Driver {
    fn launch(&mut self, car: &mut Car<'_>, rpm: f32) {
        let mut controls = Controls {
            gear: 1,
            clutch: 1.0,
            brake: 1.0,
            ..Controls::default()
        };
        self.gear = 1;
        for _ in 0..240 {
            controls.throttle = (0.18 + (rpm - car.drive.powertrain.rpm()) * 0.002).clamp(0.0, 1.0);
            car.step(&controls, None);
        }
    }

    fn accelerate(&mut self, car: &mut Car<'_>) {
        if self.gear < 6 && car.drive.powertrain.gear == self.gear && car.drive.powertrain.rpm() > car.spec.engine.redline - 50.0 {
            self.gear += 1;
            self.clutch_time = car.spec.gearbox.shift_time;
        }
        let shifting = self.clutch_time > 0.0;
        self.clutch_time -= DT;
        let mut controls = Controls {
            throttle: if shifting { 0.10 } else { 1.0 },
            clutch: if shifting { 1.0 } else { 0.0 },
            gear: self.gear,
            ..Controls::default()
        };
        if self.gear == 1 && car.speed() < 8.5 {
            let goal = if car.spec.gearbox.driven_axle == 0 { 3300.0 } else { 4200.0 };
            controls.clutch = (0.45 + (goal - car.drive.powertrain.rpm()) * 0.0004).clamp(0.0, 0.78);
        }
        car.step(&controls, None);
    }
}

pub(super) fn acceleration(spec: &Spec) -> (f32, f32) {
    let mut car = Car::new(spec, 0.0, 0.0);
    let mut driver = Driver::default();
    driver.launch(&mut car, 3400.0);
    let mut sprint = f32::INFINITY;
    let mut before = 0.0;
    for i in 1..=240 * 105 {
        driver.accelerate(&mut car);
        if car.speed() >= 100.0 / 3.6 && !sprint.is_finite() {
            sprint = i as f32 * DT;
        }
        if i == 240 * 100 {
            before = car.speed();
        }
    }
    assert!(car.velocity.x.abs() < 1.0);
    assert!((car.speed() - before).abs() < 0.15, "terminal speed is still changing");
    (sprint, 3.6 * car.speed())
}

pub(super) fn braking(spec: &Spec, kmh: f32) -> (f32, f32, f32) {
    let mut car = Car::new(spec, kmh / 3.6, 0.0);
    let controls = Controls {
        brake: 1.0,
        ..Controls::default()
    };
    let mut peak = 0.0f32;
    for _ in 0..240 * 12 {
        let old = car.speed();
        car.step(&controls, None);
        peak = peak.max((old - car.speed()) / DT / G);
        if car.speed() < 0.15 {
            return (car.position.z, peak, car.drive.wheels[0].brake.temperature - 20.0);
        }
    }
    (f32::INFINITY, peak, 0.0)
}

pub(super) fn coast(spec: &Spec) -> (f32, f32) {
    let mut car = Car::new(spec, 100.0 / 3.6, 0.0);
    let controls = Controls::default();
    let mut rr = 0.0;
    for i in 1..=240 * 200 {
        let push = car.step(&controls, None);
        if i > 60 && i <= 180 {
            let drag = 0.5 * 1.225 * spec.aero.drag_area * car.speed().powi(2);
            rr += (-push.force.z - drag) / (spec.mass * G * 120.0);
        }
        if car.speed() <= 20.0 / 3.6 {
            return (i as f32 * DT, rr);
        }
    }
    (f32::INFINITY, rr)
}

struct Turn {
    rate: f32,
    steer: f32,
    roll: f32,
    sideslip: f32,
    acceleration: f32,
}

fn corner(spec: &Spec, g: f32) -> Turn {
    let speed = (G * g * PAD).sqrt();
    let target = speed / PAD;
    let mut car = Car::new(spec, speed, 0.0);
    let mut controls = Controls::default();
    let base = (spec.wheelbase / PAD).atan();
    let scale = spec.steering.center_angle(1.0);
    let mut integral = 0.0f32;
    let mut result = Turn {
        rate: 0.0,
        steer: 0.0,
        roll: 0.0,
        sideslip: 0.0,
        acceleration: 0.0,
    };
    for i in 0..240 * 9 {
        let yaw = (car.rotation * car.angular).y;
        let error = target - yaw;
        integral = (integral + error * DT * 0.45).clamp(-0.04, 0.15);
        controls.steer = (base + 0.18 * error + integral) / scale;
        car.step(&controls, Some(speed));
        if i >= 240 * 8 {
            let heading = car.rotation.conjugate() * car.velocity;
            result.rate += yaw * DT;
            result.steer += spec.steering.center_angle(controls.steer) * DT;
            result.roll += (car.rotation * Vec3::X).y.asin() * DT;
            result.sideslip += heading.x.atan2(heading.z).abs() * DT;
            result.acceleration += car.speed() * yaw * DT / G;
        }
    }
    result
}

pub(super) fn handling(spec: &Spec) -> (f32, f32, f32) {
    let low = corner(spec, 0.10);
    let high = corner(spec, 0.30);
    let deg_g = (high.acceleration - low.acceleration).recip();
    let mut lower = 0.65;
    let mut upper = 1.14;
    for _ in 0..8 {
        let next = 0.5 * (lower + upper);
        let turn = corner(spec, next);
        let rate = (G * next / PAD).sqrt();
        if (turn.rate - rate).abs() < rate * 0.025 && turn.sideslip < 0.20 {
            lower = next;
        } else {
            upper = next;
        }
    }
    (
        lower,
        (high.steer - low.steer).to_degrees() * deg_g,
        (high.roll - low.roll).to_degrees() * deg_g,
    )
}

/// Results from the stand-alone model on a dry, flat surface.
#[derive(Clone, Copy, Debug)]
pub struct Baseline {
    pub sprint: f32,
    pub stop: f32,
    pub decel: f32,
    pub top: f32,
    pub skid: f32,
    pub understeer: f32,
    pub roll: f32,
    pub coast: f32,
    pub rolling: f32,
    pub stop70_ft: f32,
    pub disc_rise: f32,
}

pub fn baseline(spec: &Spec) -> Baseline {
    let (sprint, top) = acceleration(spec);
    let (stop, decel, disc_rise) = braking(spec, 100.0);
    let (stop70, _, _) = braking(spec, 70.0 * 1.609344);
    let (coast, rolling) = coast(spec);
    let (skid, understeer, roll) = handling(spec);
    Baseline {
        sprint,
        stop,
        decel,
        top,
        skid,
        understeer,
        roll,
        coast,
        rolling,
        stop70_ft: stop70 / 0.3048,
        disc_rise,
    }
}
