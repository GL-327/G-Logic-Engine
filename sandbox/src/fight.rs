//! `--fight <dir> [seed]`: the game as it's played, timed. In the town, someone played by a script cuts at a dressed
//! person's head with a longsword once a second for 25 s, following it down when they fall, at the game's own pace
//! and not `Context::repeat`'s, so wounds are worked out the way they are in play. Given a seed it's played the
//! same way every run instead, one step of the world a frame as at 60 frames a second, so two builds can be timed
//! against each other (`tools/cost.py`) and their pictures compared. Prints how long the frames took, second by
//! second and in all, and where it went, with pictures from their eyes as it goes and of what's left afterwards.

use crate::CLOTHES;
use glengine::glam::{Quat, Vec2, Vec3};
use glengine::*;
use std::path::PathBuf;
use std::time::Instant;

/// In the road, between the houses.
const AT: Vec3 = Vec3::new(0.5, 0.0, 44.0);
/// When the cutting starts and stops, s.
const FROM: f32 = 2.0;
const UNTIL: f32 = 27.0;

pub struct Fight {
    dir: PathBuf,
    /// What `Context::repeat` starts chance from, for a fight that plays out the same every run.
    pub seed: Option<u64>,
    player: Option<Player>,
    victim: usize,
    last: Instant,
    began: f32,
    cuts: usize,
    taken: usize,
    frames: Vec<f32>,
    /// Frames and the longest of them in the second of the game now going by, and which second that is.
    lately: (usize, f32, usize),
    after: usize,
}

impl Fight {
    pub fn new(dir: PathBuf, seed: Option<u64>) -> Self {
        Self { dir, seed, player: None, victim: 0, last: Instant::now(), began: 0.0, cuts: 0, taken: 0, frames: Vec::new(), lately: (0, 0.0, 0), after: 0 }
    }

    pub fn update(&mut self, ctx: &mut Context, dt: f32) -> bool {
        let took = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        if self.player.is_none() && self.after == 0 {
            // facing each other a sword's reach apart
            self.victim = spawn_human(ctx, AT - Vec3::Z, 0.0, 1.75, 75.0);
            dress(ctx, self.victim, &CLOTHES);
            let mut player = Player::spawn(ctx, AT, 0.0);
            let sword = ItemKind::Tool(HAND_TOOLS.iter().find(|t| t.name.contains("longsword")).unwrap_or(&HAND_TOOLS[0]));
            let item = spawn_item(ctx, sword, AT + Vec3::new(0.0, 1.2, -0.5), Quat::IDENTITY);
            player.take(ctx, item);
            self.player = Some(player);
            self.began = ctx.time;
        }
        let t = ctx.time - self.began;
        if let Some(player) = &mut self.player {
            let cut = t > FROM + self.cuts as f32 && t < UNTIL;
            self.cuts += cut as usize;
            // eyes on their head wherever it has got to, and up to it if it's out of reach
            let head = ctx.humans[self.victim].parts.get(3).and_then(|&p| ctx.objects.get(p)).and_then(|o| ctx.world.body(o.body?)).map_or(AT - Vec3::Z, |b| b.position);
            let to = head - ctx.camera.position;
            let turn = |wanted: f32, now: f32| ((wanted - now + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI).clamp(-0.2, 0.2);
            let (dyaw, dpitch) = (turn((-to.x).atan2(-to.z), ctx.camera.yaw), turn((to.y / to.length().max(1e-3)).asin(), ctx.camera.pitch));
            let walk = if to.with_y(0.0).length() > 1.2 { Vec2::Y } else { Vec2::ZERO };
            player.update(ctx, Intent { cut, walk, mouse: Vec2::new(-dyaw, dpitch), ..Default::default() }, dt);
            self.lately = (self.lately.0 + 1, self.lately.1.max(took), self.lately.2);
            if t as usize > self.lately.2 {
                println!("{:>3} s: {} frames, the longest {:.0} ms, {} pieces", self.lately.2, self.lately.0, self.lately.1 * 1e3, ctx.humans[self.victim].parts.len());
                self.lately = (0, 0.0, t as usize);
            }
            if t > FROM {
                if self.frames.is_empty() {
                    ctx.timings = Timings::default();
                }
                self.frames.push(took);
            }
            if t > FROM + 5.0 * (self.taken + 1) as f32 {
                ctx.renderer.screenshot(self.dir.join(format!("fight_eyes_{}.bmp", self.taken)));
                self.taken += 1;
            }
            if t > UNTIL + 1.0 {
                let n = self.frames.len().max(1) as f32;
                let over = |ms: f32| self.frames.iter().filter(|&&f| f * 1e3 > ms).count();
                println!(
                    "fight on {}: {} cuts, {} frames in {:.1} s, average {:.1} ms, worst {:.0} ms; over 17 ms (60 a second): {}, over 33: {}, over 50: {}, over 100: {}, over 250: {}",
                    ctx.renderer.adapter_name(),
                    self.cuts,
                    self.frames.len(),
                    self.frames.iter().sum::<f32>(),
                    self.frames.iter().sum::<f32>() / n * 1e3,
                    self.frames.iter().fold(0.0, |a: f32, &b| a.max(b)) * 1e3,
                    over(1e3 / 60.0),
                    over(33.0),
                    over(50.0),
                    over(100.0),
                    over(250.0)
                );
                println!("{}", ctx.timings.report());
                println!("{} pieces; {}", ctx.humans[self.victim].parts.len(), ctx.humans[self.victim].injury_report().join(", "));
                self.player = None;
                self.after = 1;
            }
            return true;
        }
        // what's left of them: all of it, then each of the three pieces furthest from the rest, from close above
        let places: Vec<Vec3> = ctx.humans[self.victim].parts.iter().filter_map(|&p| ctx.objects.get(p).and_then(|o| ctx.world.body(o.body?)).map(|b| b.position)).collect();
        if places.is_empty() {
            return false;
        }
        let middle = places.iter().sum::<Vec3>() / places.len() as f32;
        let mut far = places.clone();
        far.sort_by(|a, b| b.distance(middle).total_cmp(&a.distance(middle)));
        let (view, beat) = ((self.after - 1) / 4, (self.after - 1) % 4);
        self.after += 1;
        ctx.camera.fov_y = 0.7;
        match view {
            0 => crate::look_at(ctx, middle + Vec3::new(0.9, 1.4, 1.8), middle),
            1..=3 => crate::look_at(ctx, far[view - 1] + Vec3::new(0.25, 0.45, 0.3), far[view - 1]),
            _ => return false,
        }
        if beat == 3 {
            ctx.renderer.screenshot(self.dir.join(format!("fight_left_{view}.bmp")));
        }
        true
    }
}
