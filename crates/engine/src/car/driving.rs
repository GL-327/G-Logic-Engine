//! The ray tires carry a bound car. Its arms, hubs and balls keep their joints for the solver to
//! take over when the shell lets go.

use super::{DriveFaults, Layout, ARM};
use crate::drive::{Controls, Drive, FluidLeaks, Ground, Motion, Spec, WheelDamage, HUB_DROP};
use crate::context::{is_sharp_glass, Context, Object, ObjectId};
use glam::{Mat3, Quat, Vec3};
use glengine_physics::{Arena, BodyHandle, GroupHandle, JointHandle, MemberMotion, Substep, World};

/// Feeds every running engine to the sound mixer, which lets one that isn't fed fade out.
pub(crate) fn hear_cars(ctx: &Context) {
    let Some(sound) = &ctx.sound else { return };
    for (id, car) in ctx.cars.iter().enumerate() {
        if !car.ignition.running || !car.driving.running() {
            continue;
        }
        let Some(floor) = ctx.world.body(car.driving.floor) else { continue };
        // too far to hear over the rest, and the mixer only has room for a few
        if floor.position.distance_squared(ctx.camera.position) > 150.0 * 150.0 {
            continue;
        }
        // squeal starts at a quarter of this, about where a tire's slip speed starts to leave rubber
        let slip = car.driving.contacts().iter().filter(|c| c.touching).map(|c| c.slip_speed).fold(0.0, f32::max) / 8.0;
        sound.update_car(id, floor.position, car.driving.model.powertrain.rpm(), car.throttle.abs(), slip, floor.linear_velocity.length());
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DriveControls {
    pub clutch: f32,
    pub handbrake: f32,
    /// None is automatic. Manual gears run from -1 (reverse) to 6.
    pub gear: Option<i8>,
    pub abs: bool,
    pub traction_control: bool,
}

impl Default for DriveControls {
    fn default() -> Self {
        Self {
            clutch: 0.0,
            handbrake: 0.0,
            gear: None,
            abs: true,
            traction_control: true,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DriveReadout {
    pub speed: f32,
    pub rpm: f32,
    pub gear: i8,
    pub tread_celsius: [f32; 4],
    pub front_disc_celsius: f32,
    pub fuel_litres: f32,
    pub travel: [f32; 4],
    pub steering_angle: f32,
    pub slip_angles: [f32; 4],
    pub alignment: [WheelDamage; 4],
    pub wheel_missing: [bool; 4],
    pub tire_punctured: [bool; 4],
    pub tire_off_rim: [bool; 4],
    pub bent_rim: [bool; 4],
    pub water_celsius: f32,
    pub oil_celsius: f32,
    pub oil_pressure_low: bool,
    pub engine_seized: bool,
    pub faults: DriveFaults,
    pub modeled: bool,
}

#[derive(Clone, Copy, Default)]
struct Pose {
    at: Vec3,
    turn: Quat,
}

#[derive(Clone, Copy)]
struct Corner {
    parts: [BodyHandle; 3],
    joints: [JointHandle; 3],
    pivot: Vec3,
    built_pivot: Vec3,
    built_center: Vec3,
    base: [Pose; 3],
    travel: f32,
    steer: f32,
}

#[derive(Clone, Copy)]
struct Plane {
    support: BodyHandle,
    point: Vec3,
    normal: Vec3,
    offset: Vec3,
    sag: f32,
    sharp: bool,
    grip: f32,
    looseness: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct WheelContact {
    pub at: Vec3,
    pub normal: Vec3,
    pub support: Option<BodyHandle>,
    pub touching: bool,
    pub load: f32,
    pub slip_speed: f32,
    pub friction_power: f32,
    pub friction_force: f32,
    pub grip: f32,
    pub looseness: f32,
    pub off_rim: bool,
}

pub(super) struct Driving {
    floor: BodyHandle,
    corners: [Corner; 4],
    attached: [bool; 4],
    faults: DriveFaults,
    bound: Option<GroupHandle>,
    spec: Spec,
    layout: Layout,
    model: Drive,
    mounts: [Vec3; 4],
    rays: [[Option<Plane>; 6]; 4],
    needs_ground: bool,
    controls: Controls,
    steer: f32,
    turn_speed: f32,
    gravity: Vec3,
    auto_gear: i8,
    shifting: f32,
    launch_press: f32,
    calm_heights: [f32; 4],
    average_heights: [f32; 4],
    rack_trim: f32,
    contacts: [WheelContact; 4],
}

impl Driving {
    pub(super) fn new(world: &World, floor: BodyHandle, arms: [JointHandle; 4], hubs: [JointHandle; 4], axles: [JointHandle; 4], layout: Layout) -> Self {
        let corners = std::array::from_fn(|i| {
            let joints = [arms[i], hubs[i], axles[i]];
            let parts = joints.map(|j| world.joint(j).unwrap().b);
            let pivot = world.joint(arms[i]).unwrap().local_a;
            Corner {
                parts,
                joints,
                pivot,
                built_pivot: pivot,
                built_center: world.body(floor).unwrap().to_local(world.body(parts[2]).unwrap().position),
                base: [Pose::default(); 3],
                travel: 0.0,
                steer: 0.0,
            }
        });
        let mut model = Drive::new(layout.spec, 20.0);
        model.powertrain.fuel_litres = f64::from(0.5 * layout.spec.engine.fuel_litres);
        model.powertrain.running = false;
        model.powertrain.speed = 0.0;
        Self {
            floor,
            corners,
            attached: [true; 4],
            faults: DriveFaults { engine_intact: true, ..DriveFaults::default() },
            bound: None,
            spec: *layout.spec,
            layout,
            model,
            mounts: [Vec3::ZERO; 4],
            rays: [[None; 6]; 4],
            needs_ground: true,
            controls: Controls::default(),
            steer: 0.0,
            turn_speed: 0.0,
            gravity: world.gravity,
            auto_gear: 0,
            shifting: 0.0,
            launch_press: 0.0,
            calm_heights: [0.0; 4],
            average_heights: [0.0; 4],
            rack_trim: 0.0,
            contacts: [WheelContact::default(); 4],
        }
    }

    fn connections(&self, world: &World) -> [bool; 4] {
        self.corners.map(|c| {
            let parents = [self.floor, c.parts[0], c.parts[1]];
            c.joints.iter().zip(parents).zip(c.parts).all(|((&j, parent), part)| {
                world.joint(j).is_some_and(|joint| joint.a == parent && joint.b == part)
            })
                && c.parts.iter().all(|&h| world.body(h).is_some_and(|b| b.is_dynamic()))
        })
    }

    pub(super) fn attachments_changed(&self, world: &World) -> bool {
        self.connections(world) != self.attached
    }

    pub(super) fn spec(&self) -> &Spec {
        &self.spec
    }

    pub(super) fn driven_attached(&self, world: &World) -> bool {
        let i = 2 * self.spec.gearbox.driven_axle;
        let attached = self.connections(world);
        attached[i] && attached[i + 1]
    }

    pub(super) fn set_faults(&mut self, faults: DriveFaults) {
        self.faults = faults;
        let power = &mut self.model.powertrain;
        power.damage.no_drive = faults.gearbox || faults.shaft;
        power.damage.no_water = power.coolant_litres < 2.45;
        power.damage.no_oil = power.oil_litres < 0.8;
        power.damage.no_fuel = faults.fuel_feed_cut || power.fuel_litres <= 0.0;
        // [E] Warm leakage in L/s. A single hydraulic fault drains only its diagonal.
        power.leaks = FluidLeaks {
            coolant: if faults.coolant_leak { 3.5 / 60.0 } else { 0.0 },
            oil: if faults.oil_leak { 0.07 } else { 0.0 },
            fuel: if faults.fuel_leak { 0.12 } else { 0.0 },
        };
        self.model.service_brakes = std::array::from_fn(|i| !faults.brake_circuit[(i / 2) ^ (i % 2)]);
    }

    pub(super) fn engine_available(&self) -> bool {
        !self.model.powertrain.seized && !self.faults.fuel_feed_cut && self.model.powertrain.fuel_litres > 0.0
    }

    pub(super) fn jointed_engine(&mut self, running: bool, throttle: f32, dt: f32) {
        self.set_running(running);
        let controls = Controls { throttle, ..Controls::default() };
        self.model.powertrain.combustion(&self.spec.engine, &controls, 0.0, 20.0, dt);
    }

    pub(super) fn puncture(&mut self, corner: usize) {
        self.model.wheels[corner].tire.burst();
    }

    pub(super) fn wheel_impact(&mut self, corner: usize, energy: f32) {
        self.model.wheels[corner].tire.impact(energy);
    }

    pub(super) fn tires(&self) -> [crate::drive::Tire; 4] {
        self.model.wheels.map(|w| w.tire)
    }

    pub(super) fn contacts(&self) -> [WheelContact; 4] {
        self.contacts
    }

    pub(super) fn brakes(&self) -> [f32; 4] {
        self.model.wheels.map(|wheel| wheel.brake.temperature)
    }

    pub(super) fn suspension_calm(&mut self, world: &World, start: bool, blend: f32) -> bool {
        let floor = world.body(self.floor).unwrap();
        let attached = self.connections(world);
        let heights = std::array::from_fn(|i| {
            if attached[i] { floor.to_local(world.body(self.corners[i].parts[2]).unwrap().position).y } else { 0.0 }
        });
        if start {
            self.calm_heights = heights;
            self.average_heights = heights;
        }
        // Ball contacts can oscillate at the solver frequency. Check that the suspension stays
        // in the same part of its travel over the settling interval.
        for (average, height) in self.average_heights.iter_mut().zip(heights) {
            *average += blend * (height - *average);
        }
        self.average_heights
            .into_iter()
            .zip(self.calm_heights)
            .all(|(a, b)| (a - b).abs() < 0.020)
    }

    pub(super) fn members(&self, world: &World) -> impl Iterator<Item = BodyHandle> + '_ {
        let attached = self.connections(world);
        self.corners.iter().zip(attached).filter(|(_, attached)| *attached).flat_map(|(corner, _)| corner.parts)
    }

    pub(super) fn active(&self) -> bool {
        self.bound.is_some()
    }

    pub(super) fn needs_ground(&self) -> bool {
        self.needs_ground
    }

    pub(super) fn running(&self) -> bool {
        self.model.powertrain.running
    }

    pub(super) fn release(&mut self) {
        self.bound = None;
        self.rays = [[None; 6]; 4];
        self.model.clear_contact();
        self.rack_trim = 0.0;
    }

    pub(super) fn bind(&mut self, world: &mut World, group: GroupHandle) {
        let floor = world.body(self.floor).unwrap().clone();
        let local = floor.rotation.conjugate();
        let (mass, center, inertia) = world.group_mass_properties(group).unwrap();
        let center = floor.to_local(center);
        let axes = Mat3::from_quat(local);
        let inertia = axes * inertia * axes.transpose();
        self.spec.mass = mass;
        self.spec.cg_height = center.y + self.layout.floor.y;
        self.spec.inertia = Vec3::new(inertia.x_axis.x, inertia.y_axis.y, inertia.z_axis.z);
        self.spec.front_weight = (center.z + self.layout.floor.z - self.layout.axles[1]) / (self.layout.axles[0] - self.layout.axles[1]);
        self.spec.wheelbase = self.layout.axles[0] - self.layout.axles[1];
        self.spec.tire.radius = self.layout.radius;
        self.attached = self.connections(world);
        for axle in 0..2 {
            let corners = &self.corners[2 * axle..2 * axle + 2];
            let widths = [corners[0], corners[1]].map(|c| {
                world.body(c.parts[2]).map_or(c.built_center.x, |b| floor.to_local(b.position).x)
            });
            self.spec.axles[axle].track = if self.attached[2 * axle] && self.attached[2 * axle + 1] {
                (widths[0] - widths[1]).abs().max(self.layout.half_track[axle])
            } else {
                2.0 * self.layout.half_track[axle]
            };
            // The arm pivots at one end, so only part of its mass moves with the hub.
            let masses: Vec<_> = corners.iter().zip(&self.attached[2 * axle..2 * axle + 2]).filter_map(|(c, &attached)| {
                if !attached {
                    return None;
                }
                let [arm, hub, wheel] = c.parts.map(|h| world.body(h).unwrap().mass());
                Some(wheel + hub + arm / 3.0)
            }).collect();
            if !masses.is_empty() {
                self.spec.axles[axle].unsprung_mass = masses.iter().sum::<f32>() / masses.len() as f32;
            }
            // Keep the model's tire/rim polar inertia. The fallback sphere's solid-ball inertia
            // is sized for impacts and does not represent the distribution of mass in a wheel.
        }
        world.set_group_damping(group, 0.0, 0.0);
        self.bound = Some(group);
        let mut front_steer = 0.0;
        let mut front_count = 0.0_f32;
        for (i, corner) in self.corners.iter_mut().enumerate() {
            let wheel = &mut self.model.wheels[i];
            if !self.attached[i] {
                self.mounts[i] = corner.built_center + Vec3::Y * HUB_DROP;
                wheel.damage.lost_stiffness = 1.0;
                continue;
            }
            corner.pivot = world.joint(corner.joints[0]).unwrap().local_a;
            corner.base = corner.parts.map(|h| {
                let b = world.body(h).unwrap();
                Pose {
                    at: floor.to_local(b.position),
                    turn: (local * b.rotation).normalize(),
                }
            });
            let tire = world.body(corner.parts[2]).unwrap();
            let axle = tire.rotation * Vec3::X;
            let axle_local = local * axle;
            corner.steer = (-axle_local.z).atan2(axle_local.x);
            let [arm, hub, tire_pose] = corner.base;
            let twist = |turn: Quat, axis: Vec3| 2.0 * (axis.dot(Vec3::new(turn.x, turn.y, turn.z)) * turn.w.signum()).atan2(turn.w.abs());
            let rack = if i < 2 { twist(arm.turn.conjugate() * hub.turn, Vec3::Y) } else { 0.0 };
            if i < 2 {
                front_steer += rack;
                front_count += 1.0;
            }
            // Strip off the two intended joint motions before interpreting the settled shape.
            let swing = Quat::from_rotation_x(twist(arm.turn, Vec3::X));
            let expected = corner.built_pivot + swing * (corner.built_center - corner.built_pivot);
            let offset = tire_pose.at - expected;
            let axis = Quat::from_axis_angle(arm.turn * Vec3::Y, -rack) * axle_local;
            let deadband = |v: f32, tolerance: f32| v.signum() * (v.abs() - tolerance).max(0.0);
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let lateral = deadband(offset.x, 0.003);
            // [E] Tie-rod lever and upright height convert mounting displacement to alignment.
            wheel.damage = WheelDamage {
                toe: (-side * (deadband((-axis.z).atan2(axis.x), 0.006) + lateral / 0.14)).clamp(-0.45, 0.45),
                camber: (-side * (deadband(axis.y.clamp(-1.0, 1.0).asin(), 0.006) + lateral / 0.30)).clamp(-0.45, 0.45),
                lost_stiffness: ((offset.length() - 0.018) / 0.14).clamp(0.0, 0.8),
            };
            wheel.spin = (tire.angular_velocity - floor.angular_velocity).dot(axle);
            wheel.hub_speed = (local * tire.linear_velocity).y;
            let spec = &self.spec.axles[i / 2];
            corner.travel = (expected.y - corner.built_center.y).clamp(-spec.droop_travel, spec.bump_travel);
            wheel.travel = corner.travel;
            corner.base[2].turn *= Quat::from_rotation_x(-wheel.phase);
            self.mounts[i] = corner.base[2].at + Vec3::Y * (HUB_DROP - corner.travel);
            for (j, &part) in corner.parts.iter().enumerate() {
                let b = world.body(part).unwrap();
                let motion = MemberMotion {
                    linear: local * (b.linear_velocity - floor.velocity_at(b.position)),
                    angular: local * (b.angular_velocity - floor.angular_velocity),
                    skip_contacts: j == 2,
                };
                world.place_group_member(
                    part,
                    corner.base[j].at,
                    if j == 2 {
                        corner.base[j].turn * Quat::from_rotation_x(wheel.phase)
                    } else {
                        corner.base[j].turn
                    },
                    motion,
                );
            }
        }
        self.steer = (front_steer / (front_count.max(1.0) * self.spec.steering.center_angle(1.0))).clamp(-1.0, 1.0);
        self.turn_speed = 0.0;
        self.needs_ground = true;
        self.rays = [[None; 6]; 4];
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepare(
        &mut self,
        world: &mut World,
        steer: f32,
        locked: bool,
        running: bool,
        throttle: f32,
        brake: f32,
        inputs: DriveControls,
        dt: f32,
    ) {
        self.set_running(running);
        let Some(floor) = world.body(self.floor) else { return };
        let speed = floor.linear_velocity.dot(floor.rotation * Vec3::Z);
        self.gravity = world.gravity;
        // [E] Brisk hand-over-hand steering rate in emergency/slalom manoeuvres.
        let target = if self.faults.steering { self.steer } else if locked { 0.0 } else { steer.clamp(-1.0, 1.0) };
        let old = self.steer;
        let rate = 5.4 / self.spec.steering.turns;
        self.steer += (target - self.steer).clamp(-rate * dt, rate * dt);
        self.turn_speed = self.spec.steering.center_angle((self.steer - old) / dt);

        let mut controls = Controls {
            throttle: if running { throttle.abs().min(1.0) } else { 0.0 },
            brake,
            steer: self.steer,
            handbrake: inputs.handbrake,
            clutch: inputs.clutch,
            abs: inputs.abs,
            traction_control: inputs.traction_control,
            ..Controls::default()
        };
        if let Some(gear) = inputs.gear {
            controls.gear = gear;
            self.auto_gear = self.model.powertrain.gear;
            self.shifting = 0.0;
        } else {
            self.automatic(&mut controls, speed, throttle < 0.0, dt);
        }
        if !running && controls.handbrake == 0.0 && inputs.gear.is_none() && speed.abs() < 0.1 {
            controls.handbrake = 1.0;
        }
        self.controls = controls;
        if (running || old != self.steer || brake > 0.0 || controls.handbrake != 0.0 && floor.linear_velocity.length_squared() > 0.001)
            && floor.is_sleeping()
        {
            world.body_mut(self.floor).unwrap().wake();
        }
        // A support can vanish between two steps that share this frame's samples.
        for plane in self.rays.iter_mut().flatten() {
            if plane.is_some_and(|p| world.body(p.support).is_none()) {
                *plane = None;
                world.body_mut(self.floor).unwrap().wake();
            }
        }
    }

    fn set_running(&mut self, running: bool) {
        if running && !self.model.powertrain.running {
            self.model.powertrain.speed = self.spec.engine.idle_rpm * std::f32::consts::TAU / 60.0;
        }
        self.model.powertrain.running = running;
    }

    fn automatic(&mut self, controls: &mut Controls, speed: f32, reverse: bool, dt: f32) {
        let rpm = self.model.powertrain.rpm();
        let mut gear = self.auto_gear;
        if speed.abs() < 0.7 && controls.throttle > 0.0 {
            gear = if reverse { -1 } else { 1 };
        } else if gear == 0 && controls.throttle > 0.0 {
            let gearbox = &self.spec.gearbox;
            let spin = speed / self.spec.tire.radius;
            let limit = self.spec.engine.redline * std::f32::consts::TAU / 80.0;
            gear = if speed < -0.7 {
                -1
            } else {
                (1..=6).find(|&g| spin * gearbox.ratio(g) < limit).unwrap_or(6)
            };
        } else if gear > 0 && self.model.powertrain.gear == gear {
            if gear < 6 && rpm > self.spec.engine.redline - 80.0 && controls.throttle > 0.2 {
                gear += 1;
            } else if gear > 1 && rpm < 1600.0 {
                gear -= 1;
            }
        }
        if gear != self.auto_gear {
            let from_rest = self.auto_gear == 0 && gear.abs() == 1 && speed.abs() < 0.7;
            self.auto_gear = gear;
            self.shifting = if from_rest { 0.06 } else { self.spec.gearbox.shift_time + dt };
        }
        controls.gear = gear;
        let launch_rpm = 1350.0 + (self.spec.engine.redline * 0.38) * controls.throttle;
        self.shifting = (self.shifting - dt).max(0.0);
        let at_launch = gear.abs() == 1 && speed.abs() < 0.7;
        // From rest the gearbox takes its whole shift time to put first in, so the clutch stays down and the revs
        // held until it has: let in sooner, the engine flared in neutral and the clutch bit on it.
        let engaging = self.model.powertrain.gear != gear;
        if self.shifting > 0.0 || at_launch && (engaging || controls.brake > 0.25) {
            controls.clutch = 1.0;
            // [E] Build revs during gear selection or while the driver holds the brake.
            let limit = if at_launch {
                (0.20 + (launch_rpm - rpm) / 600.0).clamp(0.0, 1.0)
            } else {
                0.15
            };
            controls.throttle = controls.throttle.min(limit);
            self.launch_press = 0.0;
        } else if gear.abs() == 1 && speed.abs() < 8.5 {
            let pedal = if controls.throttle == 0.0 && (speed.abs() < 4.0 || controls.brake > 0.0) {
                self.launch_press = 0.0;
                1.0
            } else {
                self.ease_launch(speed, dt);
                // While the clutch slips, what it carries is all the driven wheels get, and the throttle only
                // sets the revs: so the throttle holds them at the launch speed, and cutting it to stop wheelspin
                // would only bog the engine. Within 100 rpm of locking the throttle is the driver's again.
                if self.model.powertrain.clutch_slip > 10.0 {
                    controls.throttle = controls.throttle.min((0.20 + (launch_rpm - rpm) / 600.0).clamp(0.0, 1.0));
                }
                // Begin biting early from idle while slipping smoothly up to launch rpm.
                ((0.26 + (launch_rpm - rpm) * 0.00022).clamp(0.0, 0.66) + self.launch_press).min(0.8)
            };
            controls.clutch = controls.clutch.max(pedal);
        } else {
            self.launch_press = 0.0;
        }
    }

    /// Eases the clutch out while the driven tires spin past the slip their grip peaks at, and lets it back in
    /// below it, the way a driver feeds the clutch to the tires. The foot moves at most a working travel of the
    /// pedal in a third of a second, once the slip is 0.15 past its mark: a burst of wheelspin as the clutch bites
    /// eases it a little rather than throwing it open, which threw away half a second of the launch.
    fn ease_launch(&mut self, speed: f32, dt: f32) {
        let axle = 2 * self.spec.gearbox.driven_axle;
        let spin = self.model.wheel_states()[axle..axle + 2].iter().filter(|s| s.touching).map(|s| s.slip_speed).fold(0.0, f32::max);
        // Slip against the car's speed, but never less than 2.5 m/s, as traction control measures it. This tire's
        // force peaks near 12% slip at its load on the driven axle, and at 10% it is within 2% of that on the
        // side where more slip still gives more force.
        let slip = spin / speed.abs().max(2.5);
        self.launch_press = (self.launch_press + ((slip - 0.10) / 0.15).clamp(-1.0, 1.0) * 2.0 * dt).clamp(0.0, 0.7);
    }

    pub(super) fn sample(&mut self, world: &mut World, objects: &Arena<Object>, collision_group: u32) {
        if !self.active() {
            return;
        }
        let Some(floor) = world.body(self.floor) else { return };
        self.needs_ground = false;
        let down = floor.rotation * Vec3::NEG_Y;
        let steer = self
            .spec
            .steering
            .wheel_angles(self.steer, self.spec.wheelbase, self.spec.axles[0].track);
        let old = self.rays;
        self.rays = std::array::from_fn(|i| {
            if !self.attached[i] {
                return [None; 6];
            }
            let turn = Quat::from_rotation_y(steer.get(i).copied().unwrap_or(0.0));
            std::array::from_fn(|j| {
                // [E] Six points on the tread envelope. The shoulders see an edge missed by the
                // centre, and the leading sample meets a kerb before the axle is over it.
                let along = 0.14 * (j / 2) as f32 - 0.14;
                let across = if j % 2 == 0 { -0.075 } else { 0.075 };
                let offset = turn * Vec3::new(across, 0.0, along);
                let origin = floor.to_world(self.mounts[i] + offset);
                let hit = world.raycast_filtered(origin, down, 0.72, |_, b| b.collision_group != collision_group)?;
                let support = world.body(hit.body)?;
                let radius = self.spec.tire.radius;
                let sag = radius - (radius * radius - along * along).sqrt();
                let object = objects.get(ObjectId::from_bits(support.user_data));
                let (grip, looseness) = object.and_then(|o| o.tire_surface).unwrap_or((1.0, 0.0));
                Some(Plane {
                    support: hit.body,
                    point: support.to_local(hit.point),
                    normal: support.rotation.conjugate() * hit.normal,
                    offset,
                    sag,
                    sharp: object.is_some_and(is_sharp_glass),
                    grip,
                    looseness,
                })
            })
        });
        let changed = old.iter().flatten().zip(self.rays.iter().flatten()).any(|(a, b)| {
            a.map(|p| p.support) != b.map(|p| p.support)
                || b.and_then(|p| world.body(p.support))
                    .is_some_and(|b| b.is_dynamic() && !b.is_sleeping() || b.linear_velocity.length_squared() > 1.0e-6 || b.angular_velocity.length_squared() > 1.0e-6)
        });
        if changed && floor.is_sleeping() {
            world.body_mut(self.floor).unwrap().wake();
        }
        if world.body(self.floor).is_some_and(|b| !b.is_sleeping()) {
            for plane in self.rays.iter().flatten().flatten() {
                if world.body(plane.support).is_some_and(|b| b.is_dynamic() && b.is_sleeping()) {
                    world.body_mut(plane.support).unwrap().wake();
                }
            }
        }
    }

    pub(super) fn substep(&mut self, step: &mut Substep) {
        if !self.active() {
            return;
        }
        let Some(whole) = step.group_motion(self.floor) else { return };
        let floor = step.motion(self.floor);
        let local = floor.rotation.conjugate();
        let mounts = self.mounts.map(|p| p + local * (floor.position - whole.position));
        let mut ground = [Ground::default(); 4];
        let mut contact = [None; 4];
        for (i, rays) in self.rays.iter().enumerate() {
            let at = floor.position + floor.rotation * self.mounts[i];
            for plane in rays.iter().flatten() {
                let support = step.motion(plane.support);
                let n = support.rotation * plane.normal;
                let normal = local * n;
                if normal.y <= 0.15 {
                    continue;
                }
                let point = support.position + support.rotation * plane.point;
                let distance = n.dot(at - point) / normal.y + plane.sag / normal.y;
                if plane.sharp && (whole.velocity - support.velocity).length_squared() > 1.0
                    && distance < HUB_DROP + self.spec.tire.radius - self.model.wheels[i].travel
                {
                    self.model.wheels[i].tire.punctured = true;
                }
                let offset = plane.offset;
                let patch = at + floor.rotation * (offset - Vec3::Y * (distance - plane.sag / normal.y + normal.dot(offset) / normal.y));
                let velocity = local * (support.velocity + support.spin.cross(patch - support.position));
                if distance < ground[i].distance - 0.0001 {
                    ground[i] = Ground {
                        distance,
                        normal,
                        velocity,
                        grip: plane.grip,
                        looseness: plane.looseness,
                        ..Ground::default()
                    };
                    contact[i] = Some((plane.support, patch));
                } else if (distance - ground[i].distance).abs() < 0.0001 {
                    // Equal shoulders on a smooth plane act through the middle of the tread.
                    if let Some((_, old)) = contact[i].filter(|(body, _)| *body == plane.support) {
                        contact[i] = Some((plane.support, 0.5 * (old + patch)));
                        ground[i].velocity = 0.5 * (ground[i].velocity + velocity);
                    }
                }
            }
        }
        let motion = Motion {
            velocity: local * whole.velocity,
            angular: local * whole.spin,
            gravity: local * self.gravity,
            ..Motion::default()
        };
        let mut controls = self.controls;
        controls.steer += self.rack_trim;
        let push = self.model.step_at(&self.spec, &motion, mounts, ground, &controls, step.dt);
        let states = self.model.wheel_states();
        for (i, (hit, state)) in contact.into_iter().zip(states).enumerate() {
            let (support, at) = hit.map_or((None, Vec3::ZERO), |(body, at)| (Some(body), at));
            self.contacts[i] = WheelContact {
                at,
                normal: floor.rotation * ground[i].normal,
                support,
                touching: state.touching && support.is_some(),
                load: state.load,
                slip_speed: state.slip_speed,
                friction_power: state.friction_power,
                friction_force: state.friction_force,
                grip: state.grip,
                looseness: state.looseness,
                off_rim: state.off_rim,
            };
        }
        // [E] Rack compensation for the yaw moment of driving or braking off the centre of mass.
        // Use the effective cornering stiffness at the rack after toe compliance and relaxation.
        let cg = local * (whole.position - floor.position);
        let longitudinal = push.wheels.iter().map(|w| w.force.z).sum::<f32>();
        let trim = -cg.x * longitudinal / (mounts[0].z.max(0.5) * 52_000.0);
        self.rack_trim = (trim / self.spec.steering.center_angle(1.0)).clamp(-0.015, 0.015);
        let mut torque = floor.rotation * push.torque;
        for ((wheel, ground), hit) in push.wheels.into_iter().zip(ground).zip(contact) {
            if let Some((body, at)) = hit {
                let force = floor.rotation * wheel.force;
                torque += (at - (whole.position + floor.rotation * wheel.patch)).cross(force);
                step.push(body, -force, at, floor.rotation * ground.normal * -wheel.aligning);
            }
        }
        step.push(self.floor, floor.rotation * push.force, whole.position, torque);
    }

    pub(super) fn finish_step(&self, world: &mut World) {
        if self.bound.is_none_or(|g| world.group(g).is_none()) || world.body(self.floor).is_none_or(|b| b.is_sleeping()) {
            return;
        }
        let floor = world.body(self.floor).unwrap();
        let inverse = floor.rotation.conjugate();
        let steering = self
            .spec
            .steering
            .wheel_angles(self.steer + self.rack_trim, self.spec.wheelbase, self.spec.axles[0].track);
        let poses: [Option<[_; 3]>; 4] = std::array::from_fn(|i| {
            if !self.attached[i] {
                return None;
            }
            let (corner, wheel) = (&self.corners[i], self.model.wheels[i]);
            let sign = if i < 2 { -1.0 } else { 1.0 };
            let base = corner.base[2].at - corner.pivot;
            let arm = Quat::from_rotation_x(sign * ((wheel.travel - corner.travel) / ARM).clamp(-0.55, 0.55).asin());
            let center = corner.pivot + arm * base;
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let angle = steering.get(i).copied().unwrap_or(0.0) - side * wheel.damage.toe;
            let steer = Quat::from_rotation_y(angle - corner.steer);
            let hub_speed = wheel.hub_speed - (inverse * floor.velocity_at(floor.to_world(self.mounts[i]))).y;
            let arm_spin = Vec3::X * (sign * hub_speed / ARM);
            let hub_spin = arm_spin + Vec3::Y * if i < 2 { self.turn_speed } else { 0.0 };
            Some(std::array::from_fn(|j| {
                let handle = corner.parts[j];
                let pose = corner.base[j];
                let (mut at, mut turn) = (corner.pivot + arm * (pose.at - corner.pivot), arm * pose.turn);
                let (mut linear, mut angular) = (arm_spin.cross(at - corner.pivot), arm_spin);
                if j != 0 {
                    at = center + steer * (at - center);
                    turn = steer * turn;
                    angular = hub_spin;
                    linear += (hub_spin - arm_spin).cross(at - center);
                }
                if j == 2 {
                    angular += turn * Vec3::X * wheel.spin;
                    turn *= Quat::from_rotation_x(wheel.phase);
                }
                (
                    handle,
                    at,
                    turn.normalize(),
                    MemberMotion {
                        linear,
                        angular,
                        skip_contacts: j == 2,
                    },
                )
            }))
        });
        for (handle, at, turn, motion) in poses.into_iter().flatten().flatten() {
            world.place_group_member(handle, at, turn, motion);
        }
    }

    pub(super) fn readout(&self, world: &World) -> Option<DriveReadout> {
        let floor = world.body(self.floor)?;
        Some(DriveReadout {
            speed: floor.linear_velocity.length(),
            rpm: self.model.powertrain.rpm(),
            gear: self.model.powertrain.gear,
            tread_celsius: self.model.wheels.map(|w| w.tire.temperature[0]),
            front_disc_celsius: self.model.wheels[0].brake.temperature,
            fuel_litres: self.model.powertrain.fuel_litres as f32,
            travel: self.model.wheels.map(|w| w.travel),
            steering_angle: self.spec.steering.center_angle(self.steer + self.rack_trim),
            slip_angles: self.model.wheels.map(|w| w.tire.slip_angle(&self.spec.tire)),
            alignment: self.model.wheels.map(|w| w.damage),
            wheel_missing: self.connections(world).map(|attached| !attached),
            tire_punctured: self.model.wheels.map(|w| w.tire.punctured),
            tire_off_rim: self.model.wheels.map(|w| w.tire.off_rim),
            bent_rim: self.model.wheels.map(|w| w.tire.rim_bend > 0.0),
            water_celsius: self.model.powertrain.temperature,
            oil_celsius: self.model.powertrain.oil_temperature,
            oil_pressure_low: self.model.powertrain.oil_litres < 0.8,
            engine_seized: self.model.powertrain.seized,
            faults: self.faults,
            modeled: self.bound.is_some_and(|g| world.group(g).is_some()),
        })
    }
}
