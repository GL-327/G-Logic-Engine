//! Dry-road measurements using the sandbox's actual car and fixed physics step.

use std::path::PathBuf;
use std::time::Instant;

use glengine::drive::{validation, COUPE, HATCHBACK, ROADSTER};
use glengine::glam::{Quat, Vec3};
use glengine::physics::{Body, BodyHandle, Shape};
use glengine::render::Material;
use glengine::{spawn_car, spawn_coupe_moving, spawn_roadster, Car, Context, DriveReadout, Game, FIXED_DT};

const G: f32 = 9.81;
const PAD: f32 = 45.72;
const DT: f32 = FIXED_DT;

#[derive(Clone, Copy)]
enum Vehicle {
    Hatchback,
    Roadster,
    Coupe,
}

impl Vehicle {
    fn name(self) -> &'static str {
        match self { Self::Hatchback => "hatchback", Self::Roadster => "roadster", Self::Coupe => "coupe" }
    }

    fn spec(self) -> &'static glengine::drive::Spec {
        match self { Self::Hatchback => &HATCHBACK, Self::Roadster => &ROADSTER, Self::Coupe => &COUPE }
    }

    fn spawn(self, ctx: &mut Context, at: Vec3, speed: f32) -> usize {
        match self {
            Self::Hatchback => spawn_car(ctx, at, 0.0, speed),
            Self::Roadster => spawn_roadster(ctx, at, 0.0, speed),
            Self::Coupe => spawn_coupe_moving(ctx, at, 0.0, speed),
        }
    }

    /// Half the body's width without mirrors, m: 1.79 m, 1.74 m and 1.76 m wide.
    fn half_width(self) -> f32 {
        match self { Self::Hatchback => 0.895, Self::Roadster => 0.87, Self::Coupe => 0.88 }
    }
}

pub struct Validation {
    dir: PathBuf,
    picture: usize,
}

impl Validation {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir, picture: 0 }
    }
}

impl Game for Validation {
    fn hidden(&self) -> bool {
        std::env::var_os("GLENGINE_SHOW").is_none()
    }

    fn start(&mut self, ctx: &mut Context) {
        std::fs::create_dir_all(&self.dir).expect("create driving picture directory");
        for vehicle in [Vehicle::Hatchback, Vehicle::Roadster, Vehicle::Coupe] {
            report(ctx, &self.dir, vehicle);
        }
    }

    fn update(&mut self, ctx: &mut Context, _dt: f32) {
        if self.picture == 12 {
            ctx.quit();
            return;
        }
        let vehicle = [Vehicle::Hatchback, Vehicle::Roadster, Vehicle::Coupe][self.picture / 4];
        let picture = |name: &str| self.dir.join(if self.picture < 4 { name.to_owned() } else { format!("{}-{name}", vehicle.name()) });
        match self.picture % 4 {
            0 => {
                let mut run = Run::new(ctx, vehicle, 0.0);
                run.car().ignition = glengine::Ignition::started(1);
                run.car().throttle = 1.0;
                for _ in 0..180 {
                    run.step();
                }
                run.ctx.chase_car(0);
                crate::motoring::dashboard(run.ctx, 0);
                run.ctx.renderer.screenshot(picture("01-launch.bmp"));
            }
            1 => {
                let mut run = Run::new(ctx, vehicle, 8.0);
                kerb(run.ctx);
                for _ in 0..14 {
                    run.step();
                }
                let target = run.body().position;
                let wheel = run.ctx.cars[0].wheels[0];
                let wheel = run.ctx.world.body(run.ctx.objects.get(wheel).unwrap().body.unwrap()).unwrap();
                let Shape::Sphere { radius } = wheel.shape else { unreachable!() };
                let group = wheel.collision_group;
                if let Some(hit) = run.ctx.world.raycast_filtered(wheel.position, Vec3::NEG_Y, 0.6, |_, b| b.collision_group != group) {
                    let gap = wheel.position.y - hit.point.y - radius;
                    let measure = if gap < 0.0 { "compression" } else { "clearance" };
                    println!("02-kerb: left front tire {measure} {:.1} mm.", gap.abs() * 1000.0);
                }
                super::look_at(run.ctx, target + Vec3::new(3.8, 1.7, 3.1), target + Vec3::Y * 0.3);
                run.ctx.renderer.screenshot(picture("02-kerb.bmp"));
            }
            2 => {
                let mut run = Run::new(ctx, vehicle, 14.0);
                run.ctx.spawn(
                    Body::new_static(Shape::cuboid(Vec3::new(3.0, 2.0, 0.5))).with_position(Vec3::new(0.0, 2.0, 8.5)),
                    Material::CONCRETE,
                );
                for _ in 0..65 {
                    run.step();
                }
                let target = run.body().position;
                super::look_at(run.ctx, target + Vec3::new(3.8, 2.2, -1.5), target + Vec3::Y * 0.5);
                crate::motoring::dashboard(run.ctx, 0);
                run.ctx.renderer.screenshot(picture("03-crumple.bmp"));
            }
            3 => {
                let run = Run::new(ctx, vehicle, 0.0);
                let mut driver = glengine::Player::spawn(run.ctx, Vec3::new(-2.0, 0.0, 0.0), 0.0);
                driver.get_in(run.ctx, 0);
                driver.update(run.ctx, glengine::Intent::default(), DT);
                crate::motoring::dashboard(run.ctx, 0);
                run.ctx.renderer.screenshot(picture("04-drivers-eyes.bmp"));
            }
            _ => unreachable!(),
        }
        self.picture += 1;
    }
}

fn strip(ctx: &mut Context, turn: Quat) {
    let road = Material::new(Vec3::splat(0.22), 0.94, 0.0, glengine::render::Surface::Stone);
    let slab = Body::new_static(Shape::cuboid(Vec3::new(125.0, 0.12, 3500.0)))
        .with_position(turn * Vec3::new(0.0, -0.12, 3300.0))
        .with_rotation(turn);
    ctx.spawn(slab, road);
}

fn kerb(ctx: &mut Context) {
    ctx.spawn(
        Body::new_static(Shape::cuboid(Vec3::new(0.25, 0.10, 0.60))).with_position(Vec3::new(0.84, -0.06, 3.3)),
        Material::CONCRETE,
    );
}

struct Run<'a> {
    ctx: &'a mut Context,
    floor: BodyHandle,
    mass: f32,
    center: Vec3,
}

impl<'a> Run<'a> {
    fn new(ctx: &'a mut Context, vehicle: Vehicle, speed: f32) -> Self {
        Self::on(ctx, vehicle, speed, Quat::IDENTITY, Vec3::ZERO)
    }

    fn on(ctx: &'a mut Context, vehicle: Vehicle, speed: f32, turn: Quat, at: Vec3) -> Self {
        ctx.clear();
        strip(ctx, turn);
        let car = vehicle.spawn(ctx, at, speed);
        let floor = ctx.objects.get(ctx.cars[car].parts[0].object).unwrap().body.unwrap();
        let group = ctx.world.group_of(floor).unwrap();
        let (mass, center, _) = ctx.world.group_mass_properties(group).unwrap();
        let center = ctx.world.body(floor).unwrap().to_local(center);
        if turn != Quat::IDENTITY {
            let parts: Vec<_> = ctx.world.group(group).unwrap().bodies().collect();
            for handle in parts {
                let b = ctx.world.body_mut(handle).unwrap();
                b.rotation = turn * b.rotation;
                b.position = turn * b.position;
                b.linear_velocity = turn * b.linear_velocity;
            }
        }
        Self { ctx, floor, mass, center }
    }

    fn car(&mut self) -> &mut Car {
        &mut self.ctx.cars[0]
    }

    fn spec(&self) -> &glengine::drive::Spec {
        self.ctx.cars[0].drive_spec()
    }

    fn body(&self) -> &Body {
        self.ctx.world.body(self.floor).unwrap()
    }

    fn speed(&self) -> f32 {
        self.body().linear_velocity.x.hypot(self.body().linear_velocity.z)
    }

    fn read(&self) -> DriveReadout {
        self.ctx.cars[0].drive_readout(self.ctx).unwrap()
    }

    fn step(&mut self) {
        self.ctx.step_physics(DT);
    }

    fn follow_strip(&mut self) {
        let b = self.body();
        let course = b.linear_velocity.x.atan2(b.linear_velocity.z.max(1.0));
        let correction = -0.0009 * b.position.x - 0.05 * course;
        self.car().steer = correction / self.spec().steering.center_angle(1.0);
    }

    fn settle_at(&mut self, speed: f32) {
        for _ in 0..60 {
            self.hold_speed(speed);
            self.step();
        }
    }

    fn hold_speed(&mut self, speed: f32) {
        // Same straight-along-the-path servo as the model skidpad, applied at the group's centre.
        let v = self.body().linear_velocity.with_y(0.0);
        let force =
            v.normalize_or_zero() * ((speed - v.length()) * 8.0 * self.mass + 0.5 * 1.225 * self.spec().aero.drag_area * speed * speed);
        let at = self.body().to_world(self.center);
        self.ctx.world.body_mut(self.floor).unwrap().apply_force_at(force, at);
    }
}

fn acceleration(ctx: &mut Context, vehicle: Vehicle, preloaded: bool) -> (f32, f32, f32, f32) {
    let mut run = Run::new(ctx, vehicle, 0.0);
    run.car().ignition = glengine::Ignition::started(1);
    run.car().throttle = 1.0;
    if preloaded {
        run.car().brake = 1.0;
        for _ in 0..60 {
            run.step();
        }
        run.car().brake = 0.0;
    }
    let mut sprint = f32::NAN;
    let mut quarter = f32::NAN;
    let mut trap = f32::NAN;
    for i in 1..=105 * 60 {
        run.follow_strip();
        run.step();
        let speed = run.speed();
        if speed >= 100.0 / 3.6 && sprint.is_nan() {
            sprint = i as f32 * DT;
            if preloaded {
                break;
            }
        }
        if run.body().position.z >= 402.336 && quarter.is_nan() {
            quarter = i as f32 * DT;
            trap = speed * 3.6;
        }
    }
    (sprint, run.speed() * 3.6, quarter, trap)
}

fn braking(ctx: &mut Context, vehicle: Vehicle, kmh: f32) -> (f32, f32, f32) {
    let mut run = Run::new(ctx, vehicle, kmh / 3.6);
    run.settle_at(kmh / 3.6);
    run.car().brake = 1.0;
    let mut peak = 0.0f32;
    let start = run.body().to_world(run.center).z;
    for _ in 0..12 * 60 {
        let at = run.body().to_world(run.center);
        let cg = run.body().velocity_at(at);
        run.step();
        let after = run.body().velocity_at(run.body().to_world(run.center));
        let g = (cg.x.hypot(cg.z) - after.x.hypot(after.z)) / DT / G;
        peak = peak.max(g);
        if run.speed() < 0.15 {
            return (run.body().to_world(run.center).z - start, peak, run.read().front_disc_celsius - 20.0);
        }
    }
    (f32::NAN, peak, f32::NAN)
}

fn coast(ctx: &mut Context, vehicle: Vehicle) -> (f32, f32) {
    let mut run = Run::new(ctx, vehicle, 100.0 / 3.6);
    run.settle_at(100.0 / 3.6);
    let mut rr = 0.0;
    for i in 1..=200 * 60 {
        run.follow_strip();
        let before = run.speed();
        run.step();
        if i > 15 && i <= 45 {
            let drag = 0.5 * 1.225 * run.spec().aero.drag_area * before.powi(2);
            rr += ((before - run.speed()) / DT - drag / run.mass) / (30.0 * G);
        }
        if run.speed() <= 20.0 / 3.6 {
            return (i as f32 * DT, rr);
        }
    }
    (f32::NAN, rr)
}

#[derive(Default)]
struct Turn {
    rate: f32,
    steer: f32,
    roll: f32,
    sideslip: f32,
    g: f32,
}

fn corner(ctx: &mut Context, vehicle: Vehicle, g: f32) -> Turn {
    let speed = (G * g * PAD).sqrt();
    let target = speed / PAD;
    let mut run = Run::new(ctx, vehicle, speed);
    let base = (run.spec().wheelbase / PAD).atan();
    let scale = run.spec().steering.center_angle(1.0);
    let mut integral = 0.0_f32;
    let mut result = Turn::default();
    for i in 0..9 * 60 {
        let error = target - run.body().angular_velocity.y;
        integral = (integral + error * DT * 0.45).clamp(-0.04, 0.15);
        run.car().steer = (base + 0.18 * error + integral) / scale;
        run.hold_speed(speed);
        run.step();
        if i >= 8 * 60 {
            let b = run.body();
            let heading = b.rotation.conjugate() * b.linear_velocity;
            result.rate += b.angular_velocity.y * DT;
            result.steer += run.read().steering_angle * DT;
            result.roll += (b.rotation * Vec3::X).y.asin() * DT;
            result.sideslip += heading.x.atan2(heading.z).abs() * DT;
            result.g += run.speed() * b.angular_velocity.y * DT / G;
        }
    }
    result
}

fn handling(ctx: &mut Context, vehicle: Vehicle) -> (f32, f32, f32) {
    let low = corner(ctx, vehicle, 0.10);
    let high = corner(ctx, vehicle, 0.30);
    let gradient = (high.g - low.g).recip();
    let (mut lower, mut upper) = (0.65, 1.14);
    for _ in 0..8 {
        let next = 0.5 * (lower + upper);
        let turn = corner(ctx, vehicle, next);
        let rate = (G * next / PAD).sqrt();
        if (turn.rate - rate).abs() < rate * 0.025 && turn.sideslip < 0.20 {
            lower = next;
        } else {
            upper = next;
        }
    }
    (
        lower,
        (high.steer - low.steer).to_degrees() * gradient,
        (high.roll - low.roll).to_degrees() * gradient,
    )
}

fn turning_circle(ctx: &mut Context, vehicle: Vehicle) -> f32 {
    let mut run = Run::new(ctx, vehicle, 3.0);
    run.car().steer = 1.0;
    let mut diameter = 0.0;
    for i in 0..8 * 60 {
        run.hold_speed(3.0);
        run.step();
        if i >= 6 * 60 {
            let b = run.body();
            let local = b.rotation.conjugate() * b.linear_velocity;
            let center = Vec3::Y.cross(local) / b.angular_velocity.y;
            let spec = run.spec();
            let axle = run.center.z + spec.wheelbase * (1.0 - spec.front_weight);
            let outer_front = Vec3::new(-spec.axles[0].track * 0.5 - 0.10, 0.0, axle);
            diameter += center.distance(outer_front) * DT;
        }
    }
    diameter
}

fn parking(ctx: &mut Context, vehicle: Vehicle) -> (f32, f32) {
    let mut run = Run::on(ctx, vehicle, 0.0, Quat::from_rotation_x(-0.12f32.atan()), Vec3::ZERO);
    run.car().drive_controls.handbrake = 1.0;
    for _ in 0..5 * 60 {
        run.step();
    }
    let at = run.body().position;
    let mut shake = 0.0_f32;
    for _ in 0..60 * 60 {
        run.step();
        shake = shake.max(run.body().linear_velocity.length());
    }
    (run.body().position.distance(at) * 1000.0, shake * 1000.0)
}

fn kerb_travel(ctx: &mut Context, vehicle: Vehicle) -> f32 {
    let mut run = Run::new(ctx, vehicle, 8.0);
    kerb(run.ctx);
    let mut peak = 0.0_f32;
    for _ in 0..90 {
        run.step();
        let [left, right, ..] = run.read().travel;
        peak = peak.max(left - right);
    }
    peak * 1000.0
}

fn passing(ctx: &mut Context, vehicle: Vehicle, gear: i8) -> f32 {
    let mut run = Run::new(ctx, vehicle, 80.0 / 3.6);
    run.car().drive_controls.gear = Some(gear);
    run.car().drive_controls.clutch = 1.0;
    run.settle_at(80.0 / 3.6);
    run.car().drive_controls.clutch = 0.0;
    run.settle_at(80.0 / 3.6);
    run.car().throttle = 1.0;
    for i in 1..=60 * 30 {
        run.step();
        if run.speed() >= 120.0 / 3.6 {
            return i as f32 * DT;
        }
    }
    f32::NAN
}

fn fuel_at_100(ctx: &mut Context, vehicle: Vehicle) -> f32 {
    let speed = 100.0 / 3.6;
    let mut run = Run::new(ctx, vehicle, speed);
    run.car().drive_controls.gear = Some(6);
    run.car().drive_controls.clutch = 1.0;
    run.settle_at(speed);
    run.car().drive_controls.clutch = 0.0;
    let mut pedal = 0.18;
    let mut fuel = 0.0;
    let mut distance = 0.0;
    for i in 0..60 * 80 {
        run.follow_strip();
        let error = speed - run.speed();
        pedal = (pedal + error * DT * 0.025).clamp(0.0, 1.0);
        run.car().throttle = (pedal + 0.08 * error).clamp(0.0, 1.0);
        run.step();
        if i == 60 * 10 {
            fuel = run.read().fuel_litres;
            distance = run.body().position.z;
        }
    }
    (fuel - run.read().fuel_litres) * 100_000.0 / (run.body().position.z - distance)
}

fn yaw_response(ctx: &mut Context, vehicle: Vehicle, hz: f32) -> (f32, f32) {
    use glengine::glam::Vec2;
    let speed = 100.0 / 3.6;
    let mut run = Run::new(ctx, vehicle, speed);
    run.settle_at(speed);
    let mut input = Vec2::ZERO;
    let mut response = Vec2::ZERO;
    for i in 0..12 * 60 {
        let (sin, cos) = (i as f32 * DT * hz * std::f32::consts::TAU).sin_cos();
        run.car().steer = 0.01 * sin / run.spec().steering.center_angle(1.0);
        run.hold_speed(speed);
        run.step();
        if i >= 4 * 60 {
            let wave = Vec2::new(sin, cos);
            input += wave * run.read().steering_angle;
            response += wave * run.body().angular_velocity.y;
        }
    }
    let gain = response.length() / input.length();
    let lag = (response.y.atan2(response.x) - input.y.atan2(input.x)).to_degrees();
    (gain, lag)
}

fn ride(ctx: &mut Context, vehicle: Vehicle) -> (f32, f32, [f32; 2]) {
    let run = Run::new(ctx, vehicle, 0.0);
    let spec = run.spec();
    let z = [1.0 - spec.front_weight, -spec.front_weight].map(|arm| arm * spec.wheelbase);
    let unsprung = spec.axles.map(|axle| 2.0 * axle.unsprung_mass);
    let sprung = spec.mass - unsprung.iter().sum::<f32>();
    let pitch_inertia = spec.inertia.x - unsprung[0] * z[0].powi(2) - unsprung[1] * z[1].powi(2);
    let rates = spec.axles.map(|axle| axle.spring_rate * axle.motion_ratio.powi(2));
    let tire = spec.tire.vertical_rate;
    // At body-mode frequencies the tire and spring act in series. Left and right
    // move together so the anti-roll bars make no contribution to these rates.
    let [front, rear] = rates.map(|rate| 2.0 / (rate.recip() + tire.recip()));
    let heave = (front + rear) / sprung;
    let pitch = (front * z[0].powi(2) + rear * z[1].powi(2)) / pitch_inertia;
    let cross = (front * z[0] + rear * z[1]) / (sprung * pitch_inertia).sqrt();
    let spread = (0.5 * (heave - pitch)).hypot(cross);
    let mid = 0.5 * (heave + pitch);
    let hz = |omega_sq: f32| omega_sq.sqrt() / std::f32::consts::TAU;
    // The body hardly moves at wheel-hop frequencies. The tire and suspension
    // then both oppose hub motion. This is the symmetric axle mode.
    let hop = std::array::from_fn(|i| hz((tire + rates[i]) / spec.axles[i].unsprung_mass));
    (hz(mid - spread), hz(mid + spread), hop)
}

// The measured damped frequency comes from consecutive peaks after one
// excitation at rest. Avoid the rear axle crossing a second bump and avoid
// treating the initial forcing and the drift to equilibrium as an oscillation.
fn ringdown(samples: &[f32], dt: f32) -> f32 {
    for sign in [1.0, -1.0] {
        let mut peaks = samples.windows(3).enumerate().filter_map(|(i, v)| {
            let [left, peak, right] = [v[0], v[1], v[2]].map(|x| x * sign);
            (peak > 0.000_005 && peak > left && peak >= right).then(|| {
                let correction = 0.5 * (left - right) / (left - 2.0 * peak + right);
                (i as f32 + 1.0 + correction, peak)
            })
        });
        if let (Some(a), Some(b)) = (peaks.next(), peaks.next()) {
            if b.1 < 0.95 * a.1 && b.0 - a.0 >= 4.0 {
                return ((b.0 - a.0) * dt).recip();
            }
        }
    }
    f32::NAN
}

fn ride_ringdown(ctx: &mut Context, vehicle: Vehicle) -> (f32, f32) {
    let mut run = Run::new(ctx, vehicle, 0.0);
    let dt = DT * 0.25;
    for _ in 0..180 {
        run.step();
    }
    let center = |r: &Run<'_>| r.body().to_world(r.center);
    let height = center(&run).y;
    let force = Vec3::Y * run.mass * 0.23 / dt;
    let at = center(&run);
    let floor = run.ctx.world.body_mut(run.floor).unwrap();
    floor.wake();
    floor.apply_force_at(force, at);
    let mut heave = Vec::new();
    for _ in 0..900 {
        run.ctx.step_physics(dt);
        heave.push(center(&run).y - height);
    }

    let mut run = Run::new(ctx, vehicle, 0.0);
    for _ in 0..180 {
        run.step();
    }
    let hub = |r: &Run<'_>| {
        let [a, b, ..] = r.ctx.cars[0].wheels;
        [a, b].map(|id| r.ctx.world.body(r.ctx.objects.get(id).unwrap().body.unwrap()).unwrap().position).into_iter().sum::<Vec3>() * 0.5
    };
    let axle = hub(&run);
    let pad = run.ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(1.0, 0.10, 0.32)))
        .with_position(Vec3::new(axle.x, -0.095, axle.z)), Material::CONCRETE);
    for _ in 0..4 {
        run.ctx.step_physics(dt);
    }
    run.ctx.despawn(pad);
    let mut hop = Vec::new();
    for _ in 0..60 {
        run.ctx.step_physics(dt);
        hop.push(hub(&run).y - axle.y);
    }
    (ringdown(&heave, dt), ringdown(&hop, dt))
}

/// The fastest steady speed, in mph, at which the scripted driver takes the car past ten cones 30.5 m apart. The
/// driver knows the car's `understeer`, in deg/g, from the skidpad.
fn slalom(ctx: &mut Context, vehicle: Vehicle, dir: &std::path::Path, understeer: f32) -> f32 {
    use std::io::Write;

    let name = format!("{}-slalom.csv", vehicle.name());
    let mut log = std::io::BufWriter::new(std::fs::File::create(dir.join(name)).expect("create slalom telemetry"));
    writeln!(log, "speed_mps,z_m,x_m,steer_deg,yaw_deg_per_s,fl_slip_deg,fr_slip_deg,rl_slip_deg,rr_slip_deg")
        .expect("write slalom telemetry");
    let spacing = 30.5;
    let k = std::f32::consts::PI / spacing;
    // The cones stand on the centre line. The middle of the car passes each one 0.18 m further out than its body
    // needs, for the driver's tracking error, along a line whose lateral acceleration is as even as two
    // harmonics make it: a third harmonic a sixth the size of the first holds the peak to 0.88 of a sine's for
    // the same swing (an instant change of direction would need 0.81, and no car makes one), and leaves the car
    // 0.45 of each run between cones to turn from one side to the other.
    let swing = (vehicle.half_width() + 0.18) * 54.0 / 53.0;
    let offset = |phase: f32| swing * (phase.cos() - (3.0 * phase).cos() / 54.0);
    let slope = |phase: f32| -swing * k * (phase.sin() - (3.0 * phase).sin() / 18.0);
    let curvature = |phase: f32| -swing * k * k * (phase.cos() - (3.0 * phase).cos() / 6.0);
    let mut clears_course = |ctx: &mut Context, speed: f32, logging: bool| {
        let mut run = Run::on(ctx, vehicle, speed, Quat::IDENTITY, Vec3::X * offset(0.0));
        let mut gate = 1;
        let mut passed = true;
        // The steering that holds a steady turn, per unit of curvature.
        let steady = run.spec().wheelbase + understeer.to_radians() / G * speed * speed;
        for _ in 0..34 * 60 {
            let b = run.body();
            let phase = k * b.position.z;
            // [M] A car's lateral acceleration follows its wheels 0.1 to 0.2 s late, so the driver steers for the
            // line that far ahead.
            let ahead = speed * curvature(phase + k * speed * 0.15);
            let course = b.linear_velocity.x.atan2(b.linear_velocity.z);
            // A sideways error becomes the heading that would close it in a second of travel, and the heading
            // error the yaw rate that would close it in a third of a second: drivers settle on a crossover near
            // 3 rad/s whatever the car (McRuer's crossover model).
            let heading = slope(phase).atan() - course + ((offset(phase) - b.position.x) / speed).atan();
            let wanted = ahead + 3.0 * heading;
            // The driver steers by how the car turns: each step the wheel goes toward the angle that would give the
            // yaw rate wanted, as fast as hands go (`prepare`). A car that understeers more near its limit than on
            // the skidpad gets more lock, and one whose tail steps out gets opposite lock as it starts. A fixed
            // heading gain and a lock limit at the skidpad's steady steering had the near-neutral rear-drive cars
            // swinging 0.4 m wide and spinning at 60 mph, and held the hatchback's front tires short of their peak.
            let steer = run.read().steering_angle + steady / speed * (wanted - b.angular_velocity.y);
            run.car().steer = steer / run.spec().steering.center_angle(1.0);
            run.hold_speed(speed);
            run.step();
            if logging {
                let b = run.body();
                let d = run.read();
                let [fl, fr, rl, rr] = d.slip_angles.map(f32::to_degrees);
                writeln!(log, "{speed:.3},{:.4},{:.4},{:.4},{:.4},{fl:.4},{fr:.4},{rl:.4},{rr:.4}",
                    b.position.z, b.position.x, d.steering_angle.to_degrees(), b.angular_velocity.y.to_degrees())
                    .expect("write slalom telemetry");
            }
            if run.body().position.z > gate as f32 * spacing {
                // The first two gates let the driver settle into the course. The scored gates
                // require the centre of the car to clear the cones by its half-width.
                let side = if gate % 2 == 0 { 1.0 } else { -1.0 };
                if !run.read().modeled || gate > 2 && run.body().position.x * side < vehicle.half_width() {
                    passed = false;
                    if !logging {
                        return false;
                    }
                }
                if gate == 10 {
                    return passed;
                }
                gate += 1;
            }
        }
        false
    };
    clears_course(ctx, 60.0 / 2.2369363, true);
    let Some(mut low) = (16..37).rev().map(|v| v as f32).find(|&speed| clears_course(ctx, speed, false)) else {
        return f32::NAN;
    };
    let mut high = low + 1.0;
    for _ in 0..8 {
        let speed = 0.5 * (low + high);
        if clears_course(ctx, speed, false) {
            low = speed;
        } else {
            high = speed;
        }
    }
    clears_course(ctx, low, true);
    log.flush().expect("save slalom telemetry");
    low * 2.2369363
}

fn timing(ctx: &mut Context, vehicle: Vehicle) -> [f64; 3] {
    let mut times = [0.0; 3];
    for time in &mut times {
        let mut run = Run::new(ctx, vehicle, 20.0);
        for _ in 0..60 {
            run.step();
        }
        let start = Instant::now();
        for _ in 0..1200 {
            run.step();
        }
        *time = start.elapsed().as_secs_f64() * 1e6 / 1200.0;
    }
    times.sort_by(f64::total_cmp);
    times
}

/// What a 3.0 litre rear-drive coupe of this size does in magazine tests, from memory rather than from the
/// research notes, so all of it is [E].
fn coupe_reference(metric: &str) -> &'static str {
    match metric {
        "0–100 km/h (s)" => "6.2–6.6 [E]",
        "100–0 km/h (m)" => "38–40 [E]",
        "70–0 mph (ft)" => "165–175 [E]",
        "Top speed (km/h)" => "250 limited [E]",
        "Skidpad (g)" => "0.85–0.88 [E]",
        "Understeer (deg/g)" => "1–2.5 [M]",
        "Roll (deg/g)" => "3.5–5 [M]",
        "Turning circle (m)" => "10.7 [E]",
        "30.5 m slalom (mph)" => "64–68 [E]",
        "Body bounce (Hz, calc.)" | "Pitch (Hz, calc.)" => "1.2–1.7 [M]",
        "Front hop (Hz, calc.)" | "Rear hop (Hz, calc.)" => "10–15 [M]",
        _ => "—",
    }
}

fn report(ctx: &mut Context, dir: &std::path::Path, vehicle: Vehicle) {
    let model = validation::baseline(vehicle.spec());
    let run = Run::new(ctx, vehicle, 0.0);
    let spec = run.spec();
    println!(
        "
{}: {:.1} kg, {:.1}% front, CG {:.3} m above spawn, pitch/yaw/roll {:.0}/{:.0}/{:.0} kg m²",
        vehicle.name(), spec.mass, 100.0 * spec.front_weight, spec.cg_height, spec.inertia.x, spec.inertia.y, spec.inertia.z
    );
    let (sprint, top, quarter, trap) = acceleration(ctx, vehicle, false);
    let (preloaded, ..) = acceleration(ctx, vehicle, true);
    let (stop, decel, disc) = braking(ctx, vehicle, 100.0);
    let (stop70, _, _) = braking(ctx, vehicle, 70.0 * 1.609344);
    let (coast, rr) = coast(ctx, vehicle);
    let (skid, understeer, roll) = handling(ctx, vehicle);
    let (creep, shake) = parking(ctx, vehicle);
    let kerb = kerb_travel(ctx, vehicle);
    let circle = turning_circle(ctx, vehicle);
    let pass4 = passing(ctx, vehicle, 4);
    let pass5 = passing(ctx, vehicle, 5);
    let fuel = fuel_at_100(ctx, vehicle);
    let (bounce, pitch, [front_hop, rear_hop]) = ride(ctx, vehicle);
    let (heave_ringdown, hop_ringdown) = ride_ringdown(ctx, vehicle);
    let slalom = slalom(ctx, vehicle, dir, understeer);
    let (yaw_gain, _) = yaw_response(ctx, vehicle, 0.25);
    let (yaw_at_one, phase) = yaw_response(ctx, vehicle, 1.0);
    let (yaw_at_two, _) = yaw_response(ctx, vehicle, 2.0);
    let na = f32::NAN;
    let rows = [
        ("0–100 km/h (s)", sprint, model.sprint, "8–9 [E]", "8.3 [F]"),
        ("100–0 km/h (m)", stop, model.stop, "37–41 [E]", "37.5–38.0 [F/D]"),
        ("Peak brake at CG (g)", decel, model.decel, "1.00–1.05 [D]", "—"),
        ("Distance-equiv. brake (g)", (100.0_f32 / 3.6).powi(2) / (2.0 * G * stop),
            (100.0_f32 / 3.6).powi(2) / (2.0 * G * model.stop), "0.96–1.06 [E]", "1.04 [D]"),
        ("70–0 mph (ft)", stop70 / 0.3048, model.stop70_ft, "165–175 [E]", "158 [F]"),
        ("Top speed (km/h)", top, model.top, "—", "204–209 [F]"),
        ("Skidpad (g)", skid, model.skid, "0.82–0.88 [E]", "0.90 [F]"),
        ("Understeer (deg/g)", understeer, model.understeer, "2–3 [M]", "0.5–1.5 [M]"),
        ("Roll (deg/g)", roll, model.roll, "4–6 [M]", "3–4.5 [M]"),
        ("100–20 coast (s)", coast, model.coast, "—", "~120 [E]"),
        ("Rolling Crr ×1000", rr * 1000.0, model.rolling * 1000.0, "~10 [D]", "8–10 [F]"),
        ("Front disc rise (°C)", disc, model.disc_rise, "—", "—"),
        ("Quarter mile (s)", quarter, na, "—", "16.2–16.5 [E]"),
        ("Quarter mile trap (km/h)", trap, na, "—", "~135 [E]"),
        ("Turning circle (m)", circle, na, "10.9 [F]", "10.4 [F]"),
        ("80–120 in 4th (s)", pass4, na, "—", "7.8 [F]"),
        ("80–120 in 5th (s)", pass5, na, "—", "10.2 [F]"),
        ("Fuel at 100 (L/100 km)", fuel, na, "—", "—"),
        ("Body bounce (Hz, calc.)", bounce, na, "1.0–1.5 [M]", "1.2–1.6 [M]"),
        ("Pitch (Hz, calc.)", pitch, na, "1.0–1.5 [M]", "1.2–1.6 [M]"),
        ("Front hop (Hz, calc.)", front_hop, na, "10–15 [M]", "10–15 [M]"),
        ("Rear hop (Hz, calc.)", rear_hop, na, "10–15 [M]", "10–15 [M]"),
        ("Heave ringdown (Hz)", heave_ringdown, na, "—", "—"),
        ("Front hop ringdown (Hz)", hop_ringdown, na, "—", "—"),
        ("30.5 m slalom (mph)", slalom, na, "60–64 [E]", "66–70 [E]"),
        ("Yaw gain at 100 (1/s)", yaw_gain, na, "4.6 [D]", "—"),
        ("Yaw phase at 1 Hz (deg)", phase, na, "−45 [M]", "—"),
        ("Yaw gain at 1 Hz (dB)", 20.0 * (yaw_at_one / yaw_gain).log10(), na, "—", "—"),
        ("Yaw gain at 2 Hz (dB)", 20.0 * (yaw_at_two / yaw_gain).log10(), na, "—", "—"),
    ];
    println!("{:25} {:>10} {:>10} {:>16}", "Metric", "Game", "Model", "Reference");
    let measure = |x: f32| if x.is_finite() { format!("{x:.2}") } else { "—".into() };
    for (name, game, model, hatch, roadster) in rows {
        let reference = match vehicle { Vehicle::Hatchback => hatch, Vehicle::Roadster => roadster, Vehicle::Coupe => coupe_reference(name) };
        println!("{name:25} {:>10} {:>10} {reference:>16}", measure(game), measure(model));
    }
    println!("[F] found, [D] derived, [E] estimated, [M] textbook or typical range (RESEARCH-CARS.md).");
    println!("The game sprint starts from idle. Brake-preloaded automatic 0–100: {preloaded:.2} s. The standalone model starts pre-revved.");
    println!("The quoted braking g is derived from stopping distance. The instantaneous CG peak includes the pitching car's transient tire loads.");
    println!("Slalom spacing is 30.5 m. At 60 mph and 0.85 m clearance, the minimum lateral acceleration falls from 1.49 g at 18.3 m to 0.54 g at 30.5 m. The spacing was worked out from the required acceleration and was not found in a source.");
    println!("Ride figures are undamped estimates from the assembled mass, pitch inertia, wheel rates, tire rate and unsprung masses. The separate one-pulse ringdowns measure damped heave and hub motion at rest. The 40 mm kerb check measures wheel travel.");
    println!("12% grade: {creep:.3} mm creep in 60 s after settling, {shake:.3} mm/s peak settled speed.");
    println!("40 mm kerb at 8 m/s: {kerb:.1} mm peak left/right travel difference.");
    let times = timing(ctx, vehicle);
    println!(
        "One car, complete 1/60 s game physics step: {:.1} µs median ({:.1}–{:.1} µs, three runs).",
        times[1], times[0], times[2]
    );
}
