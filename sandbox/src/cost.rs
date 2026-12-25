//! `--cost <gore|town|sliced>`: what a frame costs. A set scene from a set place with the same work in every frame
//! of every run (`Context::repeat`), timed by the clock over 300 frames once it's going: the average and the worst,
//! and where it went. The graphics card can't be asked for its own times on the laptop, so this is the whole
//! frame, its wait for the card included. To compare two builds, run them in turns (`tools/cost.py`).

use crate::wounds::cases;
use crate::CLOTHES;
use glengine::glam::{Quat, Vec3};
use glengine::*;
use std::time::Instant;

/// Frames before the timing starts, and frames timed.
const SETTLE: usize = 60;
const TIMED: usize = 300;
/// Six people in a row, and what's done to each, one every 20 frames once the timing has started.
const HURT: [&str; 6] = ["throat_cut", "gash_chest", "9mm_chest", "leg_off", "groin_stab", "blade_slash"];
/// Or one, dressed, cut through from side to side twelve times as the timing starts: thirteen slabs whose sixty
/// pieces all bleed.
const SLICED: [&str; 1] = ["sliced_12"];

pub struct Cost {
    scene: String,
    frame: usize,
    last: Instant,
    total: f32,
    worst: f32,
}

impl Cost {
    pub fn new(scene: Option<String>) -> Self {
        Self { scene: scene.unwrap_or_else(|| "gore".into()), frame: 0, last: Instant::now(), total: 0.0, worst: 0.0 }
    }

    /// The town is built before this is first called; the people are stood here.
    pub fn town(&self) -> bool {
        self.scene == "town"
    }

    pub fn update(&mut self, ctx: &mut Context) -> bool {
        let now = Instant::now();
        let took = (now - self.last).as_secs_f32();
        self.last = now;
        let frame = self.frame;
        self.frame += 1;
        let at = |k: usize| Vec3::X * 1.1 * k as f32;
        let hurt: &[&str] = if self.scene == "sliced" { &SLICED } else { &HURT };
        if self.town() {
            crate::look_at(ctx, Vec3::new(1.2, 2.4, 54.0), Vec3::new(1.0, 1.6, 20.0));
        } else if frame == 0 {
            crate::build_plain(ctx);
            for (k, name) in hurt.iter().enumerate() {
                let person = spawn_human(ctx, at(k), 0.0, 1.75, 75.0);
                if *name != "leg_off" {
                    dress(ctx, person, &CLOTHES);
                }
            }
            let middle = at(hurt.len() - 1) / 2.0;
            crate::look_at(ctx, middle + Vec3::new(0.0, 1.5, 3.4), middle + Vec3::new(0.0, 0.9, 0.0));
        }
        let since = frame.saturating_sub(SETTLE);
        if frame == SETTLE {
            ctx.timings = Timings::default();
        }
        if frame > SETTLE {
            self.total += took;
            self.worst = self.worst.max(took);
        }
        if !self.town() && frame >= SETTLE && since.is_multiple_of(20) {
            if let Some((_, wound, ..)) = hurt.get(since / 20).and_then(|name| cases().into_iter().find(|case| case.0 == *name)) {
                wound.apply(ctx, at(since / 20), Quat::IDENTITY, false);
            }
        }
        if since < TIMED {
            return true;
        }
        let average = self.total / TIMED as f32;
        let t = &ctx.timings;
        // keeping up with the clock takes 60 steps a second however long a frame is: with a step costing `step`
        // and the rest of a frame `rest`, a frame lasts t = rest + 60·t·step
        let step = (t.people + t.physics + t.damage) / t.steps.max(1) as f32;
        let rest = average - 2.0 * step;
        let real = if 60.0 * step < 0.9 { format!("{:.0}", (1.0 - 60.0 * step) / rest) } else { "under 1".into() };
        println!(
            "cost {} on {}: average {:.1} ms, worst {:.1} ms over {TIMED} frames of two steps; keeping up with the clock, about {real} frames a second",
            self.scene,
            ctx.renderer.adapter_name(),
            average * 1e3,
            self.worst * 1e3
        );
        println!("{}", t.report());
        false
    }
}
