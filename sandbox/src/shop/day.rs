//! `--day <dir>`: the shop open, with nobody playing: who's doing what every few seconds and what it costs, then somebody opens
//! fire in the middle of it. Pictures all along. `--day <dir> clock` goes by the clock, as the game does, with no pictures: it's for
//! how long frames are in play, where what can wait for the next one does.

use super::Shop;
use glengine::glam::Vec3;
use glengine::{Context, Game, Timings, R556};
use std::path::PathBuf;
use std::time::Instant;

/// Seconds in, and what's looked at from where.
const VIEWS: [(f32, &str, Vec3, Vec3); 13] = [
    (3.0, "a_way_in", Vec3::new(34.0, 1.7, -16.0), Vec3::new(24.0, 1.2, -13.0)),
    (3.5, "a_aisle", Vec3::new(21.5, 1.65, -8.5), Vec3::new(10.0, 1.0, -8.6)),
    (20.0, "b_aisle", Vec3::new(21.5, 1.65, -1.6), Vec3::new(10.0, 1.0, -1.7)),
    (40.0, "c_tills", Vec3::new(34.2, 2.3, 4.0), Vec3::new(27.0, 0.8, 11.0)),
    (40.5, "c_till_near", Vec3::new(30.8, 1.6, 8.6), Vec3::new(28.0, 0.9, 6.8)),
    (41.0, "c_shelf", Vec3::new(8.0, 1.6, 1.9), Vec3::new(4.0, 1.0, 1.7)),
    (55.0, "d_over", Vec3::new(30.0, 5.6, -14.0), Vec3::new(16.0, 0.0, 2.0)),
    (55.5, "d_mall", Vec3::new(48.0, 1.7, -12.0), Vec3::new(38.0, 1.2, -16.0)),
    (FIRE + 0.7, "e_fired", Vec3::new(30.0, 5.6, -14.0), Vec3::new(16.0, 0.0, 2.0)),
    (FIRE + 2.2, "e_run", Vec3::new(30.0, 5.6, -14.0), Vec3::new(16.0, 0.0, 2.0)),
    (FIRE + 4.0, "e_run_near", Vec3::new(24.6, 1.7, -4.0), Vec3::new(22.0, 1.0, -14.0)),
    (FIRE + 7.0, "e_doors", Vec3::new(30.0, 2.2, -14.0), Vec3::new(37.0, 1.0, -16.0)),
    (FIRE + 12.0, "f_left", Vec3::new(30.0, 5.6, -14.0), Vec3::new(16.0, 0.0, 2.0)),
];
const FIRE: f32 = 11.0;
const END: f32 = FIRE + 20.0;

pub struct Day {
    dir: PathBuf,
    by_clock: bool,
    began: Instant,
    shop: Option<Shop>,
    frame: usize,
    next: usize,
    said: usize,
    shot: usize,
    took: Vec<f32>,
    last: Instant,
}

impl Day {
    pub fn new(dir: PathBuf, by_clock: bool) -> Day {
        Day { dir, by_clock, began: Instant::now(), shop: None, frame: 0, next: 0, said: 0, shot: 0, took: Vec::new(), last: Instant::now() }
    }

    fn say(&mut self, ctx: &mut Context, at: f32) {
        self.took.sort_by(f32::total_cmp);
        let part = |share: f32| self.took[((self.took.len() - 1) as f32 * share) as usize];
        let (middle, most, worst) = (part(0.5), part(0.99), part(1.0));
        println!("{at:.0} s: {}\n      {} frames, the middle one {middle:.1} ms, 99 in 100 under {most:.1}, worst {worst:.1}; {}", self.shop.as_ref().unwrap().people.report(ctx), self.took.len(), ctx.timings.report().lines().next().unwrap_or_default());
        self.took.clear();
        ctx.timings = Timings::default();
    }
}

impl Game for Day {
    fn hidden(&self) -> bool {
        std::env::var_os("GLENGINE_SHOW").is_none()
    }

    fn start(&mut self, ctx: &mut Context) {
        if !self.by_clock {
            ctx.repeat(1, 1);
        }
        self.shop = Some(super::build(ctx));
        self.last = Instant::now();
        self.began = self.last;
    }

    fn update(&mut self, ctx: &mut Context, dt: f32) {
        let now = Instant::now();
        self.took.push((now - self.last).as_secs_f32() * 1e3);
        self.last = now;
        let at = if self.by_clock { self.began.elapsed().as_secs_f32() } else { self.frame as f32 / 60.0 };
        self.frame += 1;
        self.shop.as_mut().unwrap().update(ctx, dt, None);
        if at as usize / 4 > self.said {
            self.said = at as usize / 4;
            self.say(ctx, at);
        }
        let (_, name, eye, target) = VIEWS[self.next.min(VIEWS.len() - 1)];
        crate::look_at(ctx, eye, target);
        if self.next < VIEWS.len() && at >= VIEWS[self.next].0 {
            if !self.by_clock {
                ctx.renderer.screenshot(self.dir.join(format!("{name}.bmp")));
            }
            self.next += 1;
        }
        // ten rounds, one at a time, each at whoever's nearest and still up
        if at > FIRE + 0.1 * self.shot as f32 && self.shot < 10 {
            self.shot += 1;
            let from = Vec3::new(22.6, 1.5, -8.6);
            let nearest = ctx.puppets().map(|(_, p)| p.at() + Vec3::Y * 1.3).min_by(|a, b| a.distance(from).total_cmp(&b.distance(from)));
            if let Some(chest) = nearest {
                let from = chest + (from - chest).clamp_length_max(6.0);
                ctx.fire(&R556, from, (chest - from).normalize(), 1.0);
            }
        }
        if at > END {
            ctx.quit();
        }
    }
}
