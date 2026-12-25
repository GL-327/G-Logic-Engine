use super::*;
use crate::context::tests::with_test_context;

const DT: f32 = 1.0 / 60.0;

fn plane(ctx: &mut Context, turn: Quat) {
    ctx.spawn(Body::new_static(Shape::Plane).with_rotation(turn), Material::CONCRETE);
}

fn steps(ctx: &mut Context, seconds: u32) {
    for _ in 0..60 * seconds {
        ctx.step_physics(DT);
    }
}

fn floor(ctx: &Context, car: usize) -> &Body {
    ctx.world.body(ctx.cars[car].body_of(ctx, "floor pan").unwrap()).unwrap()
}

#[test]
fn ray_car_parks_on_ten_degrees() {
    with_test_context(|ctx| {
        let turn = Quat::from_rotation_x(-10.0f32.to_radians());
        plane(ctx, turn);
        let car = spawn_car(ctx, Vec3::ZERO, 0.0, 0.0);
        let group = ctx.cars[car].bound.unwrap();
        ctx.cars[car].drive_controls.handbrake = 1.0;
        let members: Vec<_> = ctx.world.group(group).unwrap().bodies().collect();
        ctx.world.unbind(group);
        for handle in members {
            let b = ctx.world.body_mut(handle).unwrap();
            b.position = turn * b.position;
            b.rotation = turn * b.rotation;
        }
        ctx.cars[car].bound = None;
        stiffen(ctx, car, 0.0);

        let initial = floor(ctx, car).position;
        steps(ctx, 5);
        let settled = floor(ctx, car).position;
        let mut shake = 0.0f32;
        for _ in 0..55 * 60 {
            ctx.step_physics(DT);
            shake = shake.max(floor(ctx, car).linear_velocity.length());
        }
        let creep = floor(ctx, car).position.distance(settled);
        assert!(settled.distance(initial) < 0.05, "initial shift {} m", settled.distance(initial));
        assert!(creep < 0.002, "creep {creep} m");
        assert!(shake < 0.002, "shake {shake} m/s");
        assert!(ctx.cars[car].drive_readout(ctx).unwrap().modeled);
    });
}

#[test]
fn ray_car_starts_and_stops_straight() {
    with_test_context(|ctx| {
        plane(ctx, Quat::IDENTITY);
        let car = spawn_car(ctx, Vec3::ZERO, 0.0, 0.0);
        ctx.cars[car].ignition = Ignition::started(1);
        ctx.cars[car].throttle = 1.0;
        steps(ctx, 5);
        let body = floor(ctx, car);
        let v = body.linear_velocity;
        assert!(v.z > 12.0 && v.x.abs() < 0.15, "{v}");
        ctx.cars[car].throttle = 0.0;
        ctx.cars[car].brake = 1.0;
        steps(ctx, 4);
        let body = floor(ctx, car);
        assert!(body.linear_velocity.length() < 0.05, "{}", body.linear_velocity);
        assert!(body.position.x.abs() < 0.25, "{}", body.position);
        assert!(ctx.cars[car].drive_readout(ctx).unwrap().modeled);
    });
}

#[test]
fn ray_car_crosses_a_kerb_at_eight_metres_per_second() {
    with_test_context(|ctx| {
        plane(ctx, Quat::IDENTITY);
        ctx.spawn(
            Body::new_static(Shape::cuboid(Vec3::new(0.25, 0.10, 0.60))).with_position(Vec3::new(0.84, -0.06, 1.0)),
            Material::CONCRETE,
        );
        let car = spawn_car(ctx, Vec3::NEG_Z * 3.0, 0.0, 8.0);
        let group = ctx.cars[car].bound.unwrap();
        let mut travel = 0.0f32;
        for _ in 0..90 {
            ctx.step_physics(DT);
            let [left, right, ..] = ctx.cars[car].drive_readout(ctx).unwrap().travel;
            travel = travel.max(left - right);
        }
        assert!(travel > 0.015, "kerb changed travel by {travel} m");
        assert!(floor(ctx, car).position.z > 5.0);
        assert_eq!(ctx.cars[car].bound, Some(group));
        assert!(ctx.world.group(group).is_some());
        assert!(ctx.world.take_broken_joints().is_empty());
    });
}

#[test]
fn ray_car_crash_keeps_the_existing_crumple_and_cell_limits() {
    with_test_context(|ctx| {
        plane(ctx, Quat::IDENTITY);
        let car = spawn_car(ctx, Vec3::NEG_Z * 8.0, 0.0, 14.0);
        let group = ctx.cars[car].bound.unwrap();
        ctx.spawn(
            Body::new_static(Shape::cuboid(Vec3::new(3.0, 2.0, 0.5))).with_position(Vec3::new(0.0, 2.0, 0.5)),
            Material::CONCRETE,
        );
        let handles = ["bulkhead", "front bumper beam", "rear panel"].map(|part| ctx.cars[car].body_of(ctx, part).unwrap());
        let lengths = |ctx: &Context| {
            let [bulkhead, front, rear] = handles.map(|h| ctx.world.body(h).unwrap().position);
            [bulkhead.distance(front), bulkhead.distance(rear)]
        };
        let [front, cell] = lengths(ctx);
        let mut shortest = front;
        for _ in 0..150 {
            ctx.step_physics(DT);
            shortest = shortest.min(lengths(ctx)[0]);
        }
        assert!(ctx.world.group(group).is_none());
        assert!(front - shortest > 0.15, "front crushed {} m", front - shortest);
        assert!((cell - lengths(ctx)[1]).abs() < 0.25, "cell changed {} m", cell - lengths(ctx)[1]);
        assert!(floor(ctx, car).position.z < 0.0);
        for (part, damage) in ctx.cars[car].damage(ctx) {
            if matches!(part.name.as_str(), "left quarter panel" | "right quarter panel" | "boot floor" |
                "tailgate" | "rear panel" | "rear window" | "left rear window" | "right rear window")
            {
                assert_eq!(damage, super::Damage::None, "{}", part.name);
            }
        }
    });
}

#[test]
fn modeled_tires_push_a_floating_platform_down_and_back() {
    with_test_context(|ctx| {
        ctx.world.air_density = 0.0;
        let platform = ctx.spawn(
            Body::new_dynamic(Shape::cuboid(Vec3::new(1.5, 0.10, 4.0)), 180.0).with_position(Vec3::new(0.0, 0.0, 1.0)),
            Material::CONCRETE,
        );
        let platform = ctx.objects.get(platform).unwrap().body.unwrap();
        ctx.world.body_mut(platform).unwrap().gravity_scale = 0.0;
        let car = spawn_car(ctx, Vec3::Y * 0.10, 0.0, 0.0);
        ctx.cars[car].ignition = Ignition::started(1);
        ctx.cars[car].throttle = 1.0;
        steps(ctx, 1);
        let platform = ctx.world.body(platform).unwrap();
        let v = platform.linear_velocity;
        assert!(v.y < -0.15 && v.z < -0.15, "platform velocity {v}");
        let car = floor(ctx, car);
        assert!(car.linear_velocity.z > 0.15, "car velocity {}", car.linear_velocity);
        ctx.world.air_density = 1.225;
    });
}

#[test]
fn ray_car_handoff_preserves_speed_and_wheel_pose() {
    with_test_context(|ctx| {
        plane(ctx, Quat::IDENTITY);
        let car = spawn_car(ctx, Vec3::ZERO, 0.0, 12.0);
        let wheels = ctx.cars[car].wheels.map(|id| ctx.objects.get(id).unwrap().body.unwrap());
        steps(ctx, 1);
        let group = ctx.cars[car].bound.unwrap();
        let speed = floor(ctx, car).linear_velocity.length();
        let positions = wheels.map(|h| ctx.world.body(h).unwrap().position);
        ctx.world.unbind(group);
        assert!((floor(ctx, car).linear_velocity.length() / speed - 1.0).abs() <= 0.02);
        assert_eq!(wheels.map(|h| ctx.world.body(h).unwrap().position), positions);
        assert!(wheels.iter().all(|&h| ctx.world.body(h).unwrap().angular_velocity.length() > 25.0));
        let mut before_bind = None;
        let mut longest_calm = 0.0_f32;
        for _ in 0..6 * 60 {
            let speed = floor(ctx, car).linear_velocity.length();
            ctx.step_physics(DT);
            longest_calm = longest_calm.max(ctx.cars[car].calm);
            if ctx.cars[car].drive_readout(ctx).unwrap().modeled {
                before_bind = Some(speed);
                break;
            }
        }
        let Some(before_bind) = before_bind else {
            panic!("rolling car did not bind after {longest_calm:.3} s of calm")
        };
        assert!((floor(ctx, car).linear_velocity.length() / before_bind - 1.0).abs() <= 0.02);
    });
}

#[test]
fn bent_front_arm_pulls_and_can_be_countersteered() {
    with_test_context(|ctx| {
        let trial = |ctx: &mut Context, steer: f32| {
            ctx.clear();
            plane(ctx, Quat::IDENTITY);
            let car = spawn_car(ctx, Vec3::ZERO, 0.0, 10.0);
            let group = ctx.cars[car].bound.take().unwrap();
            ctx.world.unbind(group);
            ctx.cars[car].driving.release();
            let mount = ctx.cars[car].arms[0];
            let arm = ctx.world.joint(mount).unwrap().b;
            let hub = ctx.cars[car].body_of(ctx, HUBS[0]).unwrap();
            let tire = ctx.objects.get(ctx.cars[car].wheels[0]).unwrap().body.unwrap();
            // Both ends of the surrounding suspension still hold. The inboard mount has shifted.
            let offset = Vec3::new(0.015, 0.006, 0.0);
            ctx.world.joint_mut(mount).unwrap().local_a += offset;
            for body in [arm, hub, tire] {
                ctx.world.body_mut(body).unwrap().position += offset;
            }
            ctx.cars[car].steer = steer;
            steps(ctx, 4);
            let readout = ctx.cars[car].drive_readout(ctx).unwrap();
            let b = floor(ctx, car);
            assert!(readout.modeled);
            assert!(readout.alignment[0].toe < -0.04, "{:?}", readout.alignment);
            (b.position.x, b.angular_velocity.y)
        };
        let (pull, yaw) = trial(ctx, 0.0);
        assert!(pull > 1.0 && yaw > 0.03, "pull {pull} m, yaw {yaw} rad/s");
        // Find the fixed rack angle that balances the steering error, then run with that angle held.
        let (mut low, mut high) = (-0.20f32, 0.0);
        for _ in 0..10 {
            let mid = 0.5 * (low + high);
            if trial(ctx, mid).1 > 0.0 {
                high = mid;
            } else {
                low = mid;
            }
        }
        let countersteer = 0.5 * (low + high);
        let (drift, corrected_yaw) = trial(ctx, countersteer);
        assert!(countersteer < -0.02 && corrected_yaw.abs() < 0.006, "steer {countersteer}, yaw {corrected_yaw}");
        assert!(drift.abs() < pull * 0.3, "neutral pull {pull} m, corrected drift {drift} m");
    });
}

#[test]
fn a_burst_front_tire_slows_the_car_and_pulls_to_its_side() {
    with_test_context(|ctx| {
        let trial = |ctx: &mut Context, burst| {
            ctx.clear();
            plane(ctx, Quat::IDENTITY);
            let car = spawn_car(ctx, Vec3::ZERO, 0.0, 20.0);
            if burst {
                let tire = ctx.cars[car].wheels[0];
                perforate(ctx, tire);
            }
            steps(ctx, 8);
            let readout = ctx.cars[car].drive_readout(ctx).unwrap();
            assert_eq!(readout.tire_punctured, [burst, false, false, false]);
            (readout.speed, floor(ctx, car).position.x)
        };
        let (healthy_speed, healthy_x) = trial(ctx, false);
        let (flat_speed, flat_x) = trial(ctx, true);
        assert!(healthy_speed - flat_speed > 1.0, "healthy {healthy_speed} m/s, burst {flat_speed} m/s");
        assert!(flat_x - healthy_x > 1.0, "healthy {healthy_x} m, burst {flat_x} m");
    });
}

#[test]
fn a_holed_radiator_leaks_then_overheats_and_seizes_under_load() {
    with_test_context(|ctx| {
        plane(ctx, Quat::IDENTITY);
        let car = spawn_car(ctx, Vec3::ZERO, 0.0, 27.78);
        let coolant = ctx.cars[car].parts.iter().find(|p| p.name == "radiator").unwrap().object;
        let floor_handle = ctx.cars[car].body_of(ctx, "floor pan").unwrap();
        perforate(ctx, coolant);
        ctx.cars[car].drive_controls.gear = Some(4);
        ctx.cars[car].drive_controls.clutch = 1.0;
        let mut hot = None;
        let mut seized = None;
        for i in 0..300 * 60 {
            let speed = floor(ctx, car).linear_velocity;
            let force = speed.normalize_or_zero() * (10_000.0 * (27.78 - speed.length()) - 1200.0);
            ctx.world.body_mut(floor_handle).unwrap().apply_force(force);
            if i >= 60 {
                ctx.cars[car].drive_controls.clutch = 0.0;
                ctx.cars[car].throttle = 1.0;
            }
            ctx.step_physics(DT);
            let readout = ctx.cars[car].drive_readout(ctx).unwrap();
            assert!(readout.faults.coolant_leak);
            assert!(!readout.faults.oil_leak && !readout.faults.fuel_leak);
            if readout.water_celsius >= 110.0 {
                hot.get_or_insert(i as f32 * DT);
            }
            if readout.engine_seized {
                seized = Some(i as f32 * DT);
                break;
            }
        }
        let hot = hot.expect("coolant never overheated");
        let seized = seized.expect("engine never seized");
        assert!((45.0..220.0).contains(&hot), "warning at {hot:.1} s");
        assert!(seized > hot + 10.0 && seized < 300.0, "seized at {seized:.1} s after warning at {hot:.1} s");
        assert!(!ctx.cars[car].ignition.running);
    });
}

#[test]
fn a_parted_arm_leaves_the_other_corners_supported() {
    with_test_context(|ctx| {
        plane(ctx, Quat::IDENTITY);
        let car = spawn_car(ctx, Vec3::ZERO, 0.0, 0.0);
        ctx.world.remove_joint(ctx.cars[car].arms[0]);
        steps(ctx, 4);
        let readout = ctx.cars[car].drive_readout(ctx).unwrap();
        assert!(readout.modeled);
        assert_eq!(readout.wheel_missing, [true, false, false, false]);
        assert!(readout.faults.shaft);
        assert!(floor(ctx, car).position.y < 0.23, "floor is {}", floor(ctx, car).position);
    });
}

#[test]
fn a_parking_bump_still_drives_but_a_wall_crash_does_not() {
    with_test_context(|ctx| {
        let trial = |ctx: &mut Context, speed| {
            ctx.clear();
            plane(ctx, Quat::IDENTITY);
            let car = spawn_car(ctx, Vec3::NEG_Z * 7.0, 0.0, speed);
            let wall = ctx.spawn(
                Body::new_static(Shape::cuboid(Vec3::new(3.0, 2.0, 0.5))).with_position(Vec3::new(0.0, 2.0, 0.5)),
                Material::CONCRETE,
            );
            steps(ctx, 3);
            ctx.despawn(wall);
            ctx.cars[car].brake = 1.0;
            steps(ctx, 4);
            // The brake may have failed. Start the pull-away check from rest either way,
            // keeping the settled geometry and every broken joint from the impact.
            let collision_group = ctx.cars[car].group;
            let members: Vec<_> = ctx.world.bodies().filter_map(|(h, b)| (b.collision_group == collision_group).then_some(h)).collect();
            for member in members {
                let body = ctx.world.body_mut(member).unwrap();
                body.linear_velocity = Vec3::ZERO;
                body.angular_velocity = Vec3::ZERO;
            }
            ctx.cars[car].brake = 0.0;
            ctx.cars[car].throttle = 1.0;
            let at = floor(ctx, car).position.z;
            steps(ctx, 4);
            let readout = ctx.cars[car].drive_readout(ctx).unwrap();
            let body = floor(ctx, car);
            (body.position.z - at, body.linear_velocity.z, readout)
        };
        let (distance, speed, readout) = trial(ctx, 4.0);
        assert!(distance > 9.0 && speed > 6.0, "bump: {distance} m, {readout:?}");
        let (distance, speed, readout) = trial(ctx, 14.0);
        // The crash must have interrupted propulsion independently of any brake damage.
        assert!(!readout.faults.engine_intact || readout.faults.gearbox || readout.faults.shaft);
        assert!(distance < 2.0 && speed < 1.0, "wall: {distance} m forward, {speed} m/s forward, {readout:?}");
    });
}


#[test]
fn automatic_rev_builds_with_brake_held_before_clutch_bites() {
    with_test_context(|ctx| {
        plane(ctx, Quat::IDENTITY);
        let car = spawn_car(ctx, Vec3::ZERO, 0.0, 0.0);
        ctx.cars[car].ignition = Ignition::started(1);
        ctx.cars[car].throttle = 1.0;
        ctx.cars[car].brake = 1.0;
        steps(ctx, 1);
        let staged = ctx.cars[car].drive_readout(ctx).unwrap();
        assert!(staged.speed < 0.10 && staged.rpm > 2800.0 && staged.gear == 1, "{staged:?}");
        ctx.cars[car].brake = 0.0;
        steps(ctx, 1);
        let launched = ctx.cars[car].drive_readout(ctx).unwrap();
        assert!(launched.speed > 2.0, "{launched:?}");
    });
}


#[test]
fn a_hard_kerb_bursts_the_tire_and_bends_the_rim() {
    with_test_context(|ctx| {
        plane(ctx, Quat::IDENTITY);
        ctx.spawn(
            Body::new_static(Shape::cuboid(Vec3::new(0.22, 0.12, 0.22))).with_position(Vec3::new(0.74, 0.0, 1.5)),
            Material::CONCRETE,
        );
        let car = spawn_car(ctx, Vec3::NEG_Z * 4.0, 0.0, 16.0);
        steps(ctx, 1);
        let hit = ctx.cars[car].drive_readout(ctx).unwrap();
        assert!(hit.tire_punctured[0] && hit.bent_rim[0], "{hit:?}");
        assert!(!hit.tire_punctured[1] && !hit.bent_rim[1], "{hit:?}");
    });
}

#[test]
fn hatchback_roadster_and_coupe_launch_from_idle() {
    let sprint = |ctx: &mut Context, kind: u8| -> f32 {
        ctx.clear();
        plane(ctx, Quat::IDENTITY);
        let car = match kind {
            0 => spawn_car(ctx, Vec3::ZERO, 0.0, 0.0),
            1 => spawn_roadster(ctx, Vec3::ZERO, 0.0, 0.0),
            _ => spawn_coupe(ctx, Vec3::ZERO, 0.0, CAR_PAINT.color),
        };
        ctx.cars[car].ignition = Ignition::started(1);
        ctx.cars[car].throttle = 1.0;
        for i in 1..=14 * 60 {
            let b = floor(ctx, car);
            let course = b.linear_velocity.x.atan2(b.linear_velocity.z.max(1.0));
            let scale = ctx.cars[car].drive_spec().steering.center_angle(1.0);
            ctx.cars[car].steer = (-0.0009 * b.position.x - 0.05 * course) / scale;
            ctx.step_physics(DT);
            let v = floor(ctx, car).linear_velocity;
            if v.x.hypot(v.z) >= 100.0 / 3.6 {
                return i as f32 * DT;
            }
        }
        f32::INFINITY
    };
    with_test_context(|ctx| {
        let hatch = sprint(ctx, 0);
        let road = sprint(ctx, 1);
        let coupe = sprint(ctx, 2);
        assert!((8.1..=8.95).contains(&hatch), "hatchback idle 0-100 = {hatch:.3} s");
        assert!((7.8..=9.0).contains(&road), "roadster idle 0-100 = {road:.3} s");
        assert!((6.2..=7.3).contains(&coupe), "coupe idle 0-100 = {coupe:.3} s");
    });
}

#[test]
fn coupe_spawns_drives_steers_brakes_and_crashes() {
    with_test_context(|ctx| {
        plane(ctx, Quat::IDENTITY);
        let car = spawn_coupe(ctx, Vec3::ZERO, 0.0, Vec3::new(0.14, 0.25, 0.44));
        ctx.cars[car].ignition = Ignition::started(1);
        ctx.cars[car].throttle = 1.0;
        steps(ctx, 4);
        let speed = floor(ctx, car).linear_velocity.z;
        assert!(speed > 16.0, "coupe failed to accelerate: {speed}");
        ctx.cars[car].throttle = 0.0;
        ctx.cars[car].steer = 0.4;
        steps(ctx, 1);
        assert!(floor(ctx, car).angular_velocity.y > 0.1, "coupe failed to yaw under steering");
        ctx.cars[car].steer = 0.0;
        ctx.cars[car].brake = 1.0;
        steps(ctx, 3);
        assert!(floor(ctx, car).linear_velocity.z < 1.0, "coupe failed to brake to a stop");

        ctx.clear();
        plane(ctx, Quat::IDENTITY);
        ctx.spawn(
            Body::new_static(Shape::cuboid(Vec3::new(4.0, 2.0, 0.5))).with_position(Vec3::new(0.0, 1.0, 14.0)),
            Material::CONCRETE,
        );
        let crashed = spawn_coupe(ctx, Vec3::ZERO, 0.0, Vec3::new(0.14, 0.25, 0.44));
        let floor_h = ctx.cars[crashed].body_of(ctx, "floor pan").unwrap();
        let bumper_h = ctx.cars[crashed].body_of(ctx, "front bumper beam").unwrap();
        let before = ctx.world.body(floor_h).unwrap().position.distance(ctx.world.body(bumper_h).unwrap().position);
        let mut shortest = before;
        ctx.cars[crashed].ignition = Ignition::started(1);
        ctx.cars[crashed].throttle = 1.0;
        for _ in 0..3 * 60 {
            ctx.step_physics(DT);
            let d = ctx.world.body(floor_h).unwrap().position.distance(ctx.world.body(bumper_h).unwrap().position);
            shortest = shortest.min(d);
        }
        assert!(before - shortest > 0.15, "coupe front failed to crumple: {before} -> {shortest}");
        assert!(ctx.cars[crashed].bound.is_none(), "coupe crash did not break welds");
    });
}

/// A 14 m/s hit on a wall, where real cars crush for 0.5 to 0.7 m, keep their cabins, and come back off the
/// wall at 10 to 15 percent of the impact speed. The limits here are looser than that because the parts bounce a
/// little more than a real structure does.
#[test]
fn every_car_takes_a_barrier_hit_with_its_cabin_and_little_rebound() {
    with_test_context(|ctx| {
        for (name, kind) in [("hatchback", 0), ("roadster", 1), ("coupe", 2)] {
            ctx.clear();
            plane(ctx, Quat::IDENTITY);
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(3.0, 2.0, 0.5))).with_position(Vec3::new(0.0, 2.0, 8.5)), Material::CONCRETE);
            let car = match kind {
                0 => spawn_car(ctx, Vec3::ZERO, 0.0, 14.0),
                1 => spawn_roadster(ctx, Vec3::ZERO, 0.0, 14.0),
                _ => spawn_coupe_moving(ctx, Vec3::ZERO, 0.0, 14.0),
            };
            let bulkhead = |ctx: &Context| ctx.cars[car].body_of(ctx, "bulkhead").and_then(|b| ctx.world.body(b)).map(|b| b.position.z - floor(ctx, car).position.z).unwrap();
            let before = bulkhead(ctx);
            let (mut rebound, mut deepest, mut pushed) = (0.0f32, 0.0f32, 0.0f32);
            for _ in 0..240 {
                ctx.step_physics(DT);
                let f = floor(ctx, car);
                rebound = rebound.max(-f.linear_velocity.z);
                if f.position.z > deepest {
                    deepest = f.position.z;
                    pushed = before - bulkhead(ctx);
                }
            }
            // how far the bumper's face is ahead of the floor pan's middle
            let front = [2.11, 2.05, 2.22][kind];
            let crush = deepest + front - 8.0;
            assert!((0.45..0.85).contains(&crush), "{name} crushed {crush:.2} m");
            assert!(rebound < 3.5, "{name} came back off the wall at {rebound:.1} m/s");
            assert!(pushed < 0.12, "{name}'s bulkhead went back {:.0} mm", pushed * 1000.0);
        }
    });
}
