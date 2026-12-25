//! `--crowd <dir> [real] [how many]`: people walking up and down side by side on open ground, as puppets, and what they
//! cost a frame; `real` has them all full people from the start. `--crowd <dir> look`: the same few people from close to
//! and further and further off, and `--crowd <dir> gait`: a full person and a puppet side by side at a walk and a run, a
//! picture every tenth of a second. `--crowd <dir> through [how many]` goes in among them at a walk by the clock, as the
//! game does, and says how long the frames were.

use glengine::glam::Vec3;
use glengine::*;
use std::f32::consts::FRAC_PI_2;
use std::path::PathBuf;
use std::time::Instant;

/// Frames before the timing starts, and frames timed.
const SETTLE: usize = 120;
const TIMED: usize = 300;
/// How far they walk each way, and how far apart their lanes are, m.
const LENGTH: f32 = 9.0;
const LANE: f32 = 1.1;
/// How many lanes there are one behind the other.
const DEEP: usize = 10;

enum Walker {
    Real(Box<Folk>),
    Puppet(PuppetId),
}

enum What {
    Walk,
    Look,
    Gait,
    Through(Vec<f32>),
}

pub struct Crowd {
    dir: PathBuf,
    what: What,
    real: bool,
    count: usize,
    frame: usize,
    people: Vec<(Walker, f32)>,
    last: Instant,
    total: f32,
    worst: f32,
}

/// Where the `k`th one's lane starts: `DEEP` lanes deep, then the next lot beyond the end of those.
fn lane(k: usize) -> Vec3 {
    Vec3::new((k / DEEP) as f32 * (LENGTH + 1.5), 0.0, -((k % DEEP) as f32) * LANE)
}

pub(crate) fn someone(k: usize) -> Person {
    let dye = |n: usize| [Vec3::new(0.05, 0.07, 0.18), Vec3::new(0.5, 0.06, 0.05), Vec3::new(0.12, 0.28, 0.12), Vec3::new(0.32, 0.32, 0.33), Vec3::new(0.25, 0.14, 0.07)][(k * 3 + n) % 5];
    let white = Vec3::new(0.85, 0.85, 0.82);
    let (build, height, clothes) = if k % 2 == 1 {
        (Build::WOMAN, 1.63, vec![Garment::new(Cut::Bra, white, Fit::Close), Garment::new(Cut::Trousers, dye(1), Fit::Fitted), Garment::new(Cut::Blouse, dye(0), Fit::Fitted), Garment::new(Cut::Shoes, dye(4), Fit::Close)])
    } else {
        (Build::FIT_MAN, 1.76, vec![Garment::new(Cut::TShirt, white, Fit::Close), Garment::new(Cut::Trousers, dye(0), Fit::Fitted), Garment::new(Cut::Shirt, dye(1), Fit::Fitted), Garment::new(Cut::Shoes, dye(4), Fit::Close)])
    };
    Person { clothes, ..Person::new(build, height + 0.015 * (k % 5) as f32, 77 + k as u64) }
}

impl Crowd {
    pub fn new(dir: PathBuf, args: impl Iterator<Item = String>) -> Crowd {
        let args: Vec<String> = args.collect();
        let has = |name: &str| args.iter().any(|a| a == name);
        let what = if has("look") { What::Look } else if has("gait") { What::Gait } else if has("through") { What::Through(Vec::new()) } else { What::Walk };
        let count = args.iter().filter_map(|a| a.parse().ok()).next().unwrap_or(18);
        Crowd { dir, what, real: has("real"), count, frame: 0, people: Vec::new(), last: Instant::now(), total: 0.0, worst: 0.0 }
    }

    fn walk(&mut self, ctx: &mut Context, dt: f32) {
        let now = Instant::now();
        let took = (now - self.last).as_secs_f32();
        self.last = now;
        for (k, (walker, way)) in self.people.iter_mut().enumerate() {
            let at = match walker {
                Walker::Real(folk) => folk.position(ctx),
                Walker::Puppet(id) => ctx.puppet(*id).map(|p| p.at()),
            };
            let along = at.map_or(0.0, |at| at.x - lane(k).x);
            if along > LENGTH {
                *way = -1.0;
            } else if along < 0.0 {
                *way = 1.0;
            }
            match walker {
                Walker::Real(folk) => folk.update(ctx, Vec3::X * *way * 0.7, dt),
                Walker::Puppet(id) => {
                    if let Some(puppet) = ctx.puppet_mut(*id) {
                        puppet.walk = Vec3::X * *way * (0.9 + 0.08 * (k % 7) as f32);
                    }
                }
            }
        }
        if let What::Through(frames) = &mut self.what {
            let since = ctx.time - 4.0;
            crate::look_at(ctx, Vec3::new(5.0 + 0.1 * since, 1.65, 6.0 - 1.4 * since.max(0.0)), Vec3::new(6.0 + since, 1.3, -5.0 - 1.4 * since.max(0.0)));
            if since > 0.0 {
                frames.push(took);
            }
            if since > 14.0 {
                frames.sort_by(f32::total_cmp);
                let at = |share: f32| frames[((frames.len() - 1) as f32 * share) as usize] * 1e3;
                println!("{} frames: half under {:.1} ms, 99 in 100 under {:.1}, the longest {:.1}, {:.1} and {:.1}", frames.len(), at(0.5), at(0.99), at(1.0), frames[frames.len() - 2] * 1e3, frames[frames.len() - 3] * 1e3);
                println!("{}", ctx.timings.report());
                ctx.quit();
            }
            return;
        }
        match self.frame {
            SETTLE => ctx.timings = Timings::default(),
            n if n > SETTLE => {
                self.total += took;
                self.worst = self.worst.max(took);
            }
            _ => {}
        }
        if self.frame == SETTLE + TIMED {
            ctx.renderer.screenshot(self.dir.join(format!("crowd_{}{}.bmp", self.count, if self.real { "_real" } else { "" })));
        } else if self.frame > SETTLE + TIMED + 1 {
            println!("{} people on {}: {:.1} ms a frame of one step, worst {:.1} ms", self.count, ctx.renderer.adapter_name(), self.total * 1e3 / (self.frame - SETTLE) as f32, self.worst * 1e3);
            println!("{}", ctx.timings.report());
            ctx.quit();
        }
    }

    /// Six people two meters apart, seen from each of these far off, through a narrower view the further.
    fn look(&mut self, ctx: &mut Context) {
        const FROM: [f32; 5] = [1.6, 2.6, 4.5, 11.0, 26.0];
        const EACH: usize = 14;
        let shot = self.frame.saturating_sub(60) / EACH;
        let Some(&away) = FROM.get(shot % FROM.len()).filter(|_| shot < FROM.len() * 2) else { return ctx.quit() };
        let back = shot >= FROM.len();
        let middle = Vec3::new(if away < 4.0 { 0.9 } else { 2.0 }, 0.95, 0.0);
        let side = if back { -1.0 } else { 1.0 };
        ctx.camera.fov_y = 70f32.to_radians();
        crate::look_at(ctx, middle + Vec3::new(0.3 * away * 0.3, 0.45, away) * Vec3::new(1.0, 1.0, side), middle + Vec3::Y * if away < 2.0 { 0.35 } else { 0.0 });
        if self.frame >= 60 && self.frame % EACH == (60 + EACH - 1) % EACH {
            ctx.renderer.screenshot(self.dir.join(format!("look_{}{away:04.1}m.bmp", if back { "back_" } else { "" })));
        }
    }

    /// A full person and a puppet going the same way at the same speed, seen from the side as they go by.
    fn gait(&mut self, ctx: &mut Context, dt: f32) {
        const SPEEDS: [f32; 3] = [0.8, 1.3, 3.8];
        const EACH: usize = 260;
        let (k, since) = (self.frame / EACH, self.frame % EACH);
        let Some(&speed) = SPEEDS.get(k) else { return ctx.quit() };
        if since == 0 {
            for (walker, _) in self.people.drain(..) {
                match walker {
                    Walker::Real(folk) => retire(ctx, folk.human()),
                    Walker::Puppet(id) => ctx.remove_puppet(id),
                }
            }
            let who = someone(2 * k);
            let human = spawn_person(ctx, Vec3::ZERO, FRAC_PI_2, &who);
            self.people.push((Walker::Real(Box::new(Folk::new(ctx, human, 1))), 0.0));
            self.people.push((Walker::Puppet(ctx.spawn_puppet(who, Vec3::X * 1.5, FRAC_PI_2)), 0.0));
        }
        let _ = dt;
        let mut middle = Vec3::ZERO;
        for (walker, _) in &self.people {
            match walker {
                Walker::Real(folk) => {
                    ctx.humans[folk.human()].walk((since > 40).then_some(Vec3::X * speed));
                    middle += folk.position(ctx).unwrap_or_default().with_y(0.0) * 0.5;
                }
                Walker::Puppet(id) => {
                    let puppet = ctx.puppet_mut(*id).unwrap();
                    puppet.walk = if since > 40 { Vec3::X * speed } else { Vec3::ZERO };
                    middle += puppet.at() * 0.5;
                }
            }
        }
        crate::look_at(ctx, middle + Vec3::new(0.0, 1.2, 2.6), middle + Vec3::new(0.0, 0.85, 0.0));
        if since >= 170 && (since - 170) % 6 == 0 && since < 230 {
            ctx.renderer.screenshot(self.dir.join(format!("gait_{speed:.1}_{:02}.bmp", (since - 170) / 6)));
        }
    }
}

impl Game for Crowd {
    fn hidden(&self) -> bool {
        std::env::var_os("GLENGINE_SHOW").is_none()
    }

    fn start(&mut self, ctx: &mut Context) {
        if !matches!(self.what, What::Through(_)) {
            ctx.repeat(1, 1);
        }
        crate::build_plain(ctx);
        let begun = Instant::now();
        match self.what {
            What::Walk | What::Through(_) => {
                for k in 0..self.count {
                    let at = lane(k) + Vec3::X * (k % 7) as f32;
                    let walker = if self.real {
                        let human = spawn_person(ctx, at, FRAC_PI_2, &someone(k));
                        Walker::Real(Box::new(Folk::new(ctx, human, k as u64)))
                    } else {
                        Walker::Puppet(ctx.spawn_puppet(someone(k), at, FRAC_PI_2))
                    };
                    self.people.push((walker, 1.0));
                }
                let deep = self.count.min(DEEP) as f32 * LANE;
                let wide = self.count.div_ceil(DEEP) as f32 * (LENGTH + 1.5);
                crate::look_at(ctx, Vec3::new(wide * 0.5, 2.6, 4.5), Vec3::new(wide * 0.5, 0.8, -deep * 0.5));
            }
            What::Look => {
                for k in 0..6 {
                    let id = ctx.spawn_puppet(someone(k), Vec3::X * 0.8 * k as f32, 0.0);
                    self.people.push((Walker::Puppet(id), 1.0));
                }
            }
            What::Gait => {}
        }
        println!("{} people made in {:.0} ms", self.people.len(), begun.elapsed().as_secs_f32() * 1e3);
    }

    fn update(&mut self, ctx: &mut Context, dt: f32) {
        match self.what {
            What::Walk | What::Through(_) => {
                self.frame += 1;
                self.walk(ctx, dt);
            }
            What::Look => {
                self.look(ctx);
                self.frame += 1;
            }
            What::Gait => {
                self.gait(ctx, dt);
                self.frame += 1;
            }
        }
    }
}
