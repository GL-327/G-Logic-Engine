//! Things thrown into the air that are drawn as soft blobs and move on their own for a few seconds: a spilt drink,
//! the powder of an extinguisher, flames and smoke. Each is a lump of some mass at some speed, so one that lands on
//! a body gives it its momentum: a jet of powder pushes light things about and a person not at all. A bounded number
//! of them (`MOST`) live at once.

use crate::context::Context;
use glam::{Vec3, Vec4};
use glengine_physics::{BodyHandle, Rng};
use glengine_render::Particle;

/// How many there can be at once. Past this, new ones aren't made.
pub const MOST: usize = 1600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stuff {
    /// A droplet of drink: falls, and is gone where it lands.
    Drink,
    /// Powder from an extinguisher: a cloud that thins out as it goes, and pushes what it meets.
    Powder,
    /// A flame's body: hot and bright, going up, and out within a second or so.
    Flame,
    /// Smoke, which rises, and gathers and spreads under a ceiling.
    Smoke,
}

#[derive(Clone, Copy, Debug)]
pub struct Puff {
    pub stuff: Stuff,
    pub position: Vec3,
    pub velocity: Vec3,
    pub radius: f32,
    /// How fast the radius grows, m/s.
    pub grow: f32,
    pub age: f32,
    pub life: f32,
    pub color: Vec4,
    /// What it weighs, kg: its momentum is what it gives a body it lands on.
    pub mass: f32,
    /// The body it came out of and that body's collision group, which it passes through.
    pub source: Option<(BodyHandle, u32)>,
}

#[derive(Default)]
pub struct Puffs {
    pub list: Vec<Puff>,
}

impl Puffs {
    pub fn add(&mut self, puff: Puff) -> bool {
        if self.list.len() >= MOST {
            return false;
        }
        self.list.push(puff);
        true
    }

    /// Drops a number of `stuff` from `at`, flung out along `way` in a cone `spread` wide, at about `speed` (the pair of them).
    pub fn throw(&mut self, rng: &mut Rng, stuff: Stuff, at: Vec3, way: Vec3, (spread, speed): (f32, f32), count: usize) {
        for _ in 0..count {
            let velocity = rng.cone(way, spread) * speed * rng.range(0.6, 1.1);
            let puff = match stuff {
                Stuff::Drink => Puff { stuff, position: at, velocity, radius: rng.range(0.004, 0.012), grow: 0.0, age: 0.0, life: 2.0, color: Vec4::new(0.35, 0.02, 0.06, 0.95), mass: 0.001, source: None },
                Stuff::Powder => Puff { stuff, position: at, velocity, radius: rng.range(0.04, 0.09), grow: 0.45, age: 0.0, life: rng.range(1.2, 2.4), color: Vec4::new(0.93, 0.93, 0.9, 0.5), mass: 0.0004, source: None },
                Stuff::Flame => Puff { stuff, position: at, velocity, radius: rng.range(0.05, 0.1), grow: -0.05, age: 0.0, life: rng.range(0.4, 0.9), color: Vec4::new(2.4, 1.0, 0.2, 0.8), mass: 0.0, source: None },
                Stuff::Smoke => Puff { stuff, position: at, velocity, radius: rng.range(0.08, 0.15), grow: 0.12, age: 0.0, life: rng.range(4.0, 9.0), color: Vec4::new(0.12, 0.12, 0.125, 0.45), mass: 0.0, source: None },
            };
            self.add(puff);
        }
    }

    /// One flame of this size (radius, m) and life (s) rising from `at` at `lift` m/s: a rag's is a few centimeters and
    /// a tenth of a second, a pool's is a hand's breadth and most of a second.
    pub fn flame(&mut self, rng: &mut Rng, at: Vec3, radius: f32, life: f32, rise: f32) {
        let velocity = Vec3::new(rng.range(-0.2, 0.2), rise, rng.range(-0.2, 0.2));
        self.add(Puff { stuff: Stuff::Flame, position: at, velocity, radius, grow: -radius * 0.5 / life, age: 0.0, life, color: Vec4::new(2.4, 1.0, 0.2, 0.9), mass: 0.0, source: None });
    }

    /// How much powder there is round `at` (within `reach`), as the volume of it per cubic meter, which is how thick
    /// the cloud is there.
    pub fn thickness(&self, at: Vec3, reach: f32) -> f32 {
        let sum: f32 = self.list.iter().filter(|p| p.stuff == Stuff::Powder && p.position.distance(at) < reach).map(|p| p.radius.powi(3)).sum();
        sum / (reach.powi(3))
    }
}

/// One step of every puff: weight and drag and lift, and where each lands. Powder gives what it hits its momentum;
/// smoke that meets a ceiling spreads along it; the rest stop where they land.
pub(crate) fn step(ctx: &mut Context, dt: f32) {
    if ctx.tools.puffs.list.is_empty() {
        return;
    }
    let mut list = std::mem::take(&mut ctx.tools.puffs.list);
    let gravity = ctx.world.gravity;
    let mut rng = Rng::new(ctx.next_seed());
    list.retain_mut(|p| {
        p.age += dt;
        if p.age >= p.life {
            return false;
        }
        let (weight, drag, lift) = match p.stuff {
            Stuff::Drink => (1.0, 0.1, 0.0),
            Stuff::Powder => (0.15, 1.6, 0.0),
            // hot gas rises at a few meters a second
            Stuff::Flame => (0.0, 1.5, 3.5),
            Stuff::Smoke => (0.0, 0.7, 1.4),
        };
        p.velocity += (gravity * weight + Vec3::Y * lift) * dt;
        p.velocity *= (-drag * dt).exp();
        if p.stuff == Stuff::Smoke || p.stuff == Stuff::Flame {
            p.velocity += rng.unit_vector() * 0.6 * dt;
        }
        p.radius = (p.radius + p.grow * dt).max(0.004);
        let step = p.velocity * dt;
        let length = step.length();
        if length > 1e-5 {
            let source = p.source;
            let passes = |b: BodyHandle, body: &glengine_physics::Body| source.is_some_and(|(s, group)| b == s || (group != 0 && body.collision_group == group));
            if let Some(hit) = ctx.world.raycast_filtered(p.position, step / length, length + p.radius * 0.5, |b, body| !passes(b, body)) {
                match p.stuff {
                    Stuff::Drink => return false,
                    Stuff::Powder => {
                        if let Some(body) = ctx.world.body_mut(hit.body).filter(|b| b.is_dynamic()) {
                            body.wake();
                            body.apply_impulse(p.velocity * p.mass, hit.point);
                        }
                        // what's left slides off along the surface it hit
                        p.velocity = (p.velocity - hit.normal * p.velocity.dot(hit.normal) * 1.1) * 0.3;
                        p.position = hit.point + hit.normal * p.radius * 0.5;
                        return true;
                    }
                    Stuff::Smoke => {
                        // under a ceiling it goes sideways instead
                        p.velocity = (p.velocity - hit.normal * p.velocity.dot(hit.normal)) * 0.9 + rng.unit_vector() * Vec3::new(0.15, 0.0, 0.15);
                        p.position = hit.point + hit.normal * p.radius * 0.5;
                        return true;
                    }
                    Stuff::Flame => return false,
                }
            }
        }
        p.position += step;
        true
    });
    ctx.tools.puffs.list = list;
}

/// What the puffs look like this frame.
pub(crate) fn particles(ctx: &Context, out: &mut Vec<Particle>) {
    for p in &ctx.tools.puffs.list {
        let left = 1.0 - p.age / p.life;
        let (softness, fade) = match p.stuff {
            Stuff::Drink => (0.0, 1.0),
            Stuff::Powder => (1.0, (left * 1.6).min(1.0)),
            // a tongue of flame: its softness says how old it is, and it fades in over a tenth of a second and out over the rest
            Stuff::Flame => (8.0 + (p.age / p.life).min(0.999), (p.age * 10.0).min(1.0) * left),
            Stuff::Smoke => (1.0, (p.age * 1.5).min(1.0) * left.min(1.0).sqrt()),
        };
        let mut color = p.color;
        let mut velocity = Vec3::ZERO;
        if p.stuff == Stuff::Flame {
            // its colours are the shader's: it only says how bright
            color = Vec4::new(1.0, 1.0, 1.0, p.color.w);
            velocity = p.velocity;
        }
        color.w *= fade;
        out.push(Particle { position: p.position, radius: p.radius, velocity, softness, color });
    }
}
