//! `--shoot`: looks for stone that's flung. In the town, the same every run, a 5.56 mm round is fired from the
//! road at a house front every sixth frame, working along both sides of the street and up each wall, and how
//! many bodies are awake is printed every two seconds. Anything of 20 kg
//! or more that goes from under 2 m/s to over 20 in one frame of two steps is printed with where it was: nothing a rifle
//! round carries can do that to it, so each line is the world going wrong. It stops half a second after the first,
//! since flung stone wakes and breaks everything it lands on and the rest is that spreading.

use glengine::glam::Vec3;
use glengine::physics::BodyHandle;
use glengine::*;
use std::collections::HashMap;

/// Frames to let the town settle, rounds fired, frames between them, and frames watched after the last.
const SETTLE: usize = 60;
const ROUNDS: usize = 300;
const EVERY: usize = 6;
const AFTER: usize = 300;

#[derive(Default)]
pub struct Shooting {
    frame: usize,
    was: HashMap<BodyHandle, f32>,
    flung: usize,
    /// The frame the first was flung in.
    first: Option<usize>,
}

impl Shooting {
    pub fn update(&mut self, ctx: &mut Context) -> bool {
        let frame = self.frame;
        self.frame += 1;
        crate::look_at(ctx, Vec3::new(1.2, 2.4, 54.0), Vec3::new(1.0, 1.6, 20.0));
        if let Some(k) = frame.checked_sub(SETTLE).filter(|k| k.is_multiple_of(EVERY)).map(|k| k / EVERY).filter(|&k| k < ROUNDS) {
            let side = if k.is_multiple_of(2) { -1.0 } else { 1.0 };
            let z = 20.0 + (k / 2 % 16) as f32 * 4.0;
            let muzzle = Vec3::new(0.0, 1.5, z);
            let at = Vec3::new(side * 8.0, 0.6 + (k / 32 % 6) as f32 * 0.6, z + (k * 7 % 5) as f32 * 0.3 - 0.6);
            ctx.fire(&R556, muzzle, at - muzzle, 1.0);
        }
        for (handle, body) in ctx.world.bodies().filter(|(_, b)| b.is_dynamic() && b.mass() >= 20.0) {
            let speed = body.linear_velocity.length();
            if self.was.insert(handle, speed).is_some_and(|was| was < 2.0) && speed > 20.0 {
                let p = body.position;
                println!("{:.2} s: {:.0} kg at ({:.1}, {:.1}, {:.1}) flung to {speed:.0} m/s", ctx.time, body.mass(), p.x, p.y, p.z);
                self.flung += 1;
                self.first.get_or_insert(frame);
            }
        }
        let awake = ctx.world.bodies().filter(|(_, b)| b.is_dynamic() && !b.is_sleeping()).count();
        if frame.is_multiple_of(60) {
            println!("{:.1} s: {} bodies, {awake} awake", ctx.time, ctx.world.body_count());
        }
        if frame < SETTLE + ROUNDS * EVERY + AFTER && self.first.is_none_or(|first| frame < first + 15) {
            return true;
        }
        println!("shoot: {ROUNDS} rounds, {} heavy things flung, {} bodies, {awake} awake", self.flung, ctx.world.body_count());
        false
    }
}
