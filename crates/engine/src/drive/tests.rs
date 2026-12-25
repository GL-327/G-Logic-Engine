use std::hint::black_box;
use std::time::Instant;

use glam::Vec3;

use super::*;

use super::validation::{acceleration, braking, coast, handling, Car, DT};

#[test]
fn validation() {
    println!(
        "model       0–100 s   100–0 m   peak brake g   top km/h   skid g   steer °/g   roll °/g   coast s   Crr@100   70–0 ft   front disc +°C"
    );
    for (name, spec) in [("hatchback", &HATCHBACK), ("roadster", &ROADSTER), ("coupe", &COUPE)] {
        let (sprint, top) = acceleration(spec);
        let (stop, decel, heat) = braking(spec, 100.0);
        let (stop70, _, _) = braking(spec, 70.0 * 1.609344);
        let (coast, rr) = coast(spec);
        let (skid, understeer, roll) = handling(spec);
        println!("{name:9}   {sprint:7.2}   {stop:7.2}   {decel:12.3}   {top:8.2}   {skid:6.3}   {understeer:9.2}   {roll:8.2}   {coast:7.1}   {rr:7.4}   {:7.1}   {heat:14.1}", stop70 / 0.3048);
        let targets = match name {
            // The hatch has no measured terminal speed in the notes. This
            // checks the 114 kW / CdA 0.65 power balance including tire drag.
            "hatchback" => [8.0..=9.0, 36.5..=40.0, 208.0..=220.0, 0.82..=0.88, 2.0..=3.0, 4.0..=6.0, 160.0..=175.0],
            // Roadster braking references come from separate tests (37.5 m
            // and 38.0 m); allow 1 m for surface and tire differences.
            "roadster" => [8.0..=8.6, 36.5..=39.0, 204.0..=209.0, 0.87..=0.93, 0.5..=1.5, 3.0..=4.5, 155.0..=161.0],
            // a 3.0 litre coupe: about 6.4 s, 250 km/h where the limiter allows, 0.85 to 0.9 g
            _ => [5.8..=7.0, 34.0..=40.5, 235.0..=265.0, 0.85..=0.96, 0.5..=2.2, 2.0..=4.0, 140.0..=165.0],
        };
        for ((metric, value), target) in [
            ("0–100 km/h (s)", sprint),
            ("100–0 km/h (m)", stop),
            ("top speed (km/h)", top),
            ("skidpad (g)", skid),
            ("understeer (°/g)", understeer),
            ("roll (°/g)", roll),
            ("70–0 mph (ft)", stop70 / 0.3048),
        ]
        .into_iter()
        .zip(targets)
        {
            assert!(target.contains(&value), "{name} {metric}: {value:.3}, expected {target:?}");
        }
        assert!((0.009..=0.011).contains(&rr), "{name} Crr at 100 km/h: {rr}");
        assert!((30.0..=70.0).contains(&heat), "{name} front disc temperature rise: {heat}");
        if name == "roadster" {
            assert!((114.0..=126.0).contains(&coast), "roadster 100–20 km/h coastdown: {coast}");
        }
    }
}

#[test]
fn aero_loads_follow_the_relative_wind() {
    let mut straight = Push::default();
    let mut fast = Push::default();
    let mut crosswind = Push::default();
    aero(&ROADSTER, Vec3::Z * 20.0, &mut straight);
    aero(&ROADSTER, Vec3::Z * 40.0, &mut fast);
    aero(&ROADSTER, Vec3::new(5.0, 0.0, 20.0), &mut crosswind);
    assert_eq!(fast.force, straight.force * 4.0);
    assert!(straight.force.y > 0.0 && straight.force.x == 0.0 && straight.force.z < 0.0);
    assert!(crosswind.force.x < 0.0 && crosswind.torque.y < 0.0);
    assert!(crosswind.force.y > straight.force.y && crosswind.force.z < straight.force.z);
}

#[test]
fn parked_on_a_twelve_percent_slope() {
    for spec in [&HATCHBACK, &ROADSTER, &COUPE] {
        let mut car = Car::new(spec, 0.0, 0.12f32.atan());
        let controls = Controls { handbrake: 1.0, ..Controls::default() };
        let initial = car.position;
        let mut settled = initial;
        let mut shake = 0.0f32;
        for i in 0..60 * 240 {
            car.step(&controls, None);
            if i == 5 * 240 {
                settled = car.position;
            }
            if i > 5 * 240 {
                shake = shake.max(car.velocity.length());
            }
        }
        println!(
            "park {:.1} mm initial shift, {:.3} mm creep, {:.3} mm/s peak settled speed",
            (settled - initial).length() * 1000.0,
            (car.position - settled).length() * 1000.0,
            shake * 1000.0
        );
        assert!((settled - initial).length() < 0.05);
        assert!((car.position - settled).length() < 0.002);
        assert!(shake < 0.002);
    }
}

#[test]
fn coast_from_300_kmh() {
    for spec in [&HATCHBACK, &ROADSTER, &COUPE] {
        let mut car = Car::new(spec, 300.0 / 3.6, 0.0);
        for _ in 0..240 * 5 {
            let push = car.step(&Controls::default(), None);
            assert!(push.force.is_finite() && push.torque.is_finite());
            assert!(car.rotation.is_finite() && car.angular.length() < 0.20 && car.velocity.x.abs() < 0.5);
            assert!(car.drive.wheels.iter().all(|w| w.spin > 0.0 && w.travel.abs() < 0.07));
        }
    }
}

#[test]
fn microseconds_per_step() {
    const STEPS: u32 = 8_000;
    for spec in [&HATCHBACK, &ROADSTER] {
        let car = Car::new(spec, 150.0 / 3.6, 0.0);
        let (mut motion, ground) = car.inputs();
        motion.velocity.x = 0.6;
        motion.angular.y = 0.08;
        let controls = Controls { steer: 0.05, ..Controls::default() };
        let mut drive = car.drive;
        let mut trials = [0.0; 3];
        for trial in &mut trials {
            let start = Instant::now();
            for _ in 0..STEPS {
                black_box(drive.step(black_box(spec), black_box(&motion), black_box(ground), black_box(&controls), DT));
            }
            *trial = start.elapsed().as_secs_f64() * 1e6 / f64::from(STEPS);
        }
        trials.sort_by(f64::total_cmp);
        println!("{} kg, release step {:.2} µs median ({:.2}–{:.2} µs)", spec.mass, trials[1], trials[0], trials[2]);
    }
}
