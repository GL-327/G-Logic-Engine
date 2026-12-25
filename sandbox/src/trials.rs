//! `--trials`: people dropped, run over, shot and blown up, each by themselves, and what it did to
//! them printed: how much of them came off, what broke, how they are. For checking against what really
//! happens to people.

use glengine::glam::Vec3;
use glengine::physics::{Body, Shape};
use glengine::render::Material;
use glengine::*;

const START: Vec3 = Vec3::new(60.0, 0.0, -60.0);
const APART: f32 = 9.0;
/// Seconds each has to land, bleed and settle.
const TIME: f32 = 7.0;

enum Trial {
    Stand,
    Drop(f32),
    Car(f32),
    Shot(&'static Gun),
    Blast(f32, f32),
    Ball(f32),
    /// Rounds from a gun at a point on them, one after another.
    ShotAt(&'static Gun, Vec3, usize),
    /// Swings of a blade through a point on them, with this much behind each.
    Chopped(Vec3, f32, usize),
    /// A 5 kg iron ball at a point on them.
    Cannon(Vec3, f32),
}

fn trials() -> Vec<(String, Trial)> {
    let mut all = vec![("left standing".to_string(), Trial::Stand)];
    all.extend([2.0, 5.0, 10.0].map(|h| (format!("dropped {h} m"), Trial::Drop(h))));
    all.extend([5.0, 9.0, 14.0, 22.0].map(|v| (format!("hit by a car at {:.0} km/h", v * 3.6), Trial::Car(v))));
    all.extend(GUNS.iter().step_by(3).map(|g| (format!("shot in the belly, {}", g.name), Trial::Shot(g))));
    all.extend([(0.2, 2.0), (0.2, 0.6), (1.0, 3.0), (1.0, 1.0)].map(|(kg, d)| (format!("{kg} kg of TNT at {d} m"), Trial::Blast(kg, d))));
    all.push(("a 4 kg ball in the chest at 15 m/s".into(), Trial::Ball(15.0)));
    let (shin, thigh, forearm) = (Vec3::new(0.09, 0.3, 0.0), Vec3::new(-0.09, 0.72, 0.0), Vec3::new(0.2, 1.02, 0.0));
    let gun = |name: &str| GUNS.iter().find(|g| g.name.contains(name)).unwrap_or(&GUNS[0]);
    all.extend([
        ("an axe through the shin".into(), Trial::Chopped(shin, 90.0, 1)),
        ("a sword at the thigh, five times".into(), Trial::Chopped(thigh, 26.0, 5)),
        ("a sword at the forearm, twice".into(), Trial::Chopped(forearm, 22.0, 2)),
        (".50 in the forearm, twice".into(), Trial::ShotAt(gun(".50"), forearm, 2)),
        ("a shotgun at the shin, three times".into(), Trial::ShotAt(gun("12"), shin, 3)),
        ("5.56 in the thigh, ten times".into(), Trial::ShotAt(gun("5.56"), thigh, 10)),
        ("a cannonball in the thigh".into(), Trial::Cannon(thigh, 150.0)),
        ("a cannonball in the belly".into(), Trial::Cannon(Vec3::new(0.0, 1.15, 0.0), 180.0)),
        ("0.5 kg of TNT by the feet".into(), Trial::Blast(0.5, 0.35)),
    ]);
    all
}

#[derive(Default)]
pub struct Trials {
    people: Vec<usize>,
    started: bool,
    cars: Vec<usize>,
    /// Swings and rounds still to come, by person.
    due: Vec<(f32, usize, Vec3)>,
    /// Where to put a picture of each that came apart, and how many have been taken.
    dir: Option<std::path::PathBuf>,
    pictures: usize,
    overlay: crate::health::Overlay,
}

impl Trials {
    pub fn new(dir: Option<std::path::PathBuf>) -> Trials {
        Trials { dir, ..Default::default() }
    }

    /// Returns whether there's more to do.
    pub fn update(&mut self, ctx: &mut Context) -> bool {
        let spot = |i: usize| START + Vec3::new(APART * i as f32, 0.0, 0.0);
        if self.people.is_empty() {
            crate::look_at(ctx, spot(4) + Vec3::new(0.0, 6.0, 26.0), spot(4));
            for (i, (_, trial)) in trials().into_iter().enumerate() {
                let up = if let Trial::Drop(height) = trial { Vec3::Y * height } else { Vec3::ZERO };
                self.people.push(spawn_human(ctx, spot(i) + up, 0.0, 1.75, 75.0));
            }
            return true;
        }
        if !self.started && ctx.time > 0.6 {
            self.started = true;
            for (i, (_, trial)) in trials().into_iter().enumerate() {
                let at = spot(i);
                match trial {
                    Trial::Stand | Trial::Drop(_) => {}
                    Trial::Car(speed) => self.cars.push(spawn_car(ctx, at + Vec3::Z * 6.0, std::f32::consts::PI, speed)),
                    Trial::Shot(gun) => {
                        ctx.pull_trigger(gun, at + Vec3::new(0.02, 1.12, 5.0), Vec3::NEG_Z, Vec3::ZERO);
                    }
                    Trial::Blast(charge, distance) => ctx.explode(at + Vec3::new(0.0, 0.6, distance), charge),
                    Trial::Ball(speed) => {
                        let ball = Body::new_dynamic(Shape::sphere(0.05), 7640.0).with_position(at + Vec3::new(0.0, 1.3, 1.5)).with_velocity(Vec3::NEG_Z * speed);
                        ctx.spawn(ball, Material::STEEL);
                    }
                    Trial::Cannon(point, speed) => {
                        let ball = Body::new_dynamic(Shape::sphere(0.055), 7200.0).with_position(at + point + Vec3::Z * 2.0).with_velocity(Vec3::NEG_Z * speed);
                        ctx.spawn(ball, Material::STEEL);
                    }
                    Trial::ShotAt(_, point, count) | Trial::Chopped(point, _, count) => {
                        self.due.extend((0..count).map(|k| (ctx.time + k as f32 * 0.15, i, point)));
                    }
                }
            }
        }
        let now = ctx.time;
        for (_, i, point) in self.due.extract_if(.., |d| d.0 <= now) {
            let at = spot(i) + point;
            match trials()[i].1 {
                Trial::ShotAt(gun, ..) => {
                    ctx.pull_trigger(gun, at + Vec3::Z * 5.0, Vec3::NEG_Z, Vec3::ZERO);
                }
                Trial::Chopped(_, force, _) => {
                    let edge = [at + Vec3::new(0.07, 0.03, 0.3), at + Vec3::new(0.07, 0.03, -0.3)];
                    // from outside in, only as wide as the limb
                    let out = Vec3::X * point.x.signum();
                    ctx.slash(edge.map(|p| p + out * 0.2 - Vec3::X * 0.07), edge.map(|p| p - out * 0.085 - Vec3::X * 0.07 - Vec3::Y * 0.05), force);
                }
                _ => {}
            }
        }
        if ctx.time < TIME {
            return true;
        }
        if let Some(dir) = &self.dir {
            let first = trials().iter().position(|t| matches!(t.1, Trial::Chopped(..))).unwrap_or(0);
            let person = first + self.pictures / 12;
            if person < self.people.len() {
                let human = &ctx.humans[self.people[person]];
                let place = |id: &ObjectId| ctx.objects.get(*id).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).filter(|b| b.mass() > 0.7).map(|b| (b.position, b.rotation * Vec3::Y));
                let (at, up) = human.parts.iter().rev().find_map(place).unwrap_or((spot(person), Vec3::Y));
                let kind = self.pictures % 12 / 4;
                if self.pictures.is_multiple_of(4) {
                    // from a few steps off, close up into the top end of what came off, then with the overlay on
                    let (eye, look) = match kind {
                        0 => (at + Vec3::new(0.3, 1.5, 1.6), at),
                        1 => (at + up * 0.42 + Vec3::Y * 0.16, at + up * 0.12),
                        _ => (at + Vec3::new(0.0, 1.3, 2.1), at + Vec3::Y * 0.1),
                    };
                    crate::look_at(ctx, eye, look);
                }
                self.overlay.on = kind == 2;
                self.overlay.draw(ctx, None);
                if self.pictures % 4 == 3 {
                    ctx.renderer.screenshot(dir.join(format!("trial_{person:02}_{}.bmp", ["far", "near", "health"][kind])));
                }
                self.pictures += 1;
                return true;
            }
        }
        for (&person, (name, _)) in self.people.iter().zip(trials()) {
            let human = &ctx.humans[person];
            let told = human.injury_report();
            let count = |word: &str| told.iter().filter(|l| l.contains(word)).count();
            let v = &human.vitals;
            let state = if !v.alive { "dead" } else if !v.conscious { "unconscious" } else { "conscious" };
            let off = ctx.came_off(person);
            println!("{name}: {state}, {:.0}% blood lost, dislocated {}, broken {}, {} injuries, {} pieces off", v.blood_lost() * 100.0, count("dislocated"), count("broken"), told.len(), off.len());
            for (what, mass) in off.iter().take(6) {
                println!("    off: {what}, {mass:.2} kg");
            }
            for line in told.iter().filter(|l| l.contains("torn") || l.contains("dislocated")) {
                println!("    {line}");
            }
        }
        false
    }
}
