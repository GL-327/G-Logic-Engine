use crate::health::Overlay;
use glengine::glam::Vec3;
use glengine::{crash_car, dress, spawn_human, Context, Round, BUCKSHOT, MUSKET_BALL, R22LR, R45ACP, R50BMG, R556, R762X39, R762X51, R9MM, SHIRT, SHOES, SLUG, TROUSERS};
use std::path::PathBuf;

const SWORD_FORCE: f32 = 30.0; // Estimate: the existing one-handed sword force.
const AXE_FORCE: f32 = 90.0; // Estimate: the existing axe force.
const CAR_SPEED: f32 = 30.0 / 3.6;
/// After those, a fresh person each takes one of these through the thigh.
const ROUNDS: [&Round; 10] = [&R22LR, &R9MM, &R45ACP, &R556, &R762X39, &R762X51, &R50BMG, &BUCKSHOT, &SLUG, &MUSKET_BALL];

pub struct Xray {
    pub dir: PathBuf,
    step: usize,
    frame: usize,
    person: usize,
    second: usize,
    warmup: bool,
}

impl Xray {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir, step: 0, frame: 0, person: 0, second: 0, warmup: true }
    }

    pub fn start(&mut self, ctx: &mut Context) {
        let _ = std::fs::create_dir_all(&self.dir);
        self.person = spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
        dress(ctx, self.person, &[SHIRT, TROUSERS, SHOES]);
        self.second = spawn_human(ctx, Vec3::new(0.0, 0.0, -4.0), 0.0, 1.75, 75.0);
        dress(ctx, self.second, &[SHIRT, TROUSERS, SHOES]);
        look_at(ctx, Vec3::new(1.2, 1.2, 2.4), Vec3::new(0.0, 1.0, 0.0));
    }

    pub fn update(&mut self, ctx: &mut Context, health: &mut Overlay) -> bool {
        if self.warmup {
            if self.frame < 30 {
                self.frame += 1;
                return true;
            }
            self.warmup = false;
            self.frame = 0;
        }
        let settle = if self.step == 4 { 65 } else { 22 };
        match self.frame {
            0 => {
                self.do_step(ctx);
                health.pick(if self.step == 4 { self.second } else { self.person });
            }
            f if f == settle => {
                health.show(false, false);
                ctx.renderer.screenshot(self.picture("normal"));
            }
            f if f == settle + 2 => {
                health.show(true, false);
                ctx.renderer.screenshot(self.picture("health"));
            }
            f if f == settle + 4 => {
                health.show(true, true);
                ctx.renderer.screenshot(self.picture("paths"));
            }
            f if f >= settle + 8 => {
                self.step += 1;
                self.frame = 0;
                health.show(false, false);
                if self.step == 5 + ROUNDS.len() {
                    println!("{}", ctx.timings.report());
                    ctx.quit();
                    return false;
                }
                return true;
            }
            _ => {}
        }
        self.frame += 1;
        true
    }

    fn do_step(&mut self, ctx: &mut Context) {
        match self.step {
            0 => {
                let muzzle = Vec3::new(0.02, 1.3, 3.0);
                ctx.fire(&R556, muzzle, Vec3::new(0.0, 1.3, 0.0) - muzzle, 1.0);
                look_at(ctx, Vec3::new(0.8, 1.25, 1.2), Vec3::new(0.0, 1.25, 0.0));
            }
            1 => {
                let muzzle = Vec3::new(0.2, 0.7, 2.0);
                ctx.fire(&R9MM, muzzle, Vec3::new(0.09, 0.7, 0.0) - muzzle, 1.0);
                look_at(ctx, Vec3::new(0.75, 0.72, 0.8), Vec3::new(0.09, 0.72, 0.0));
            }
            2 => {
                let edge = [Vec3::new(0.12, 1.02, -0.28), Vec3::new(0.28, 1.02, -0.28)];
                let swept = edge.map(|p| p + Vec3::Z * 0.56);
                ctx.slash(edge, swept, SWORD_FORCE);
                look_at(ctx, Vec3::new(0.65, 1.0, 0.62), Vec3::new(0.2, 1.0, 0.0));
            }
            3 => {
                let edge = [Vec3::new(0.04, 0.3, -0.16), Vec3::new(0.14, 0.3, -0.16)];
                let swept = edge.map(|p| p + Vec3::Z * 0.5);
                ctx.slash(edge, swept, AXE_FORCE);
                look_at(ctx, Vec3::new(0.55, 0.38, 0.6), Vec3::new(0.09, 0.3, 0.0));
            }
            4 => {
                crash_car(ctx, Vec3::new(0.0, 0.0, -10.0), 0.0, CAR_SPEED);
                look_at(ctx, Vec3::new(1.6, 1.25, -6.3), Vec3::new(0.0, 0.95, -4.0));
            }
            _ => self.through_the_thigh(ctx, ROUNDS[self.step - 5]),
        }
    }

    fn through_the_thigh(&mut self, ctx: &mut Context, round: &'static Round) {
        let at = Vec3::X * (self.step - 4) as f32 * 3.0;
        self.person = spawn_human(ctx, at, 0.0, 1.75, 75.0);
        dress(ctx, self.person, &[SHIRT, TROUSERS, SHOES]);
        // Estimate: two metres keeps it close to muzzle speed with the whole thigh in view.
        let muzzle = at + Vec3::new(0.09, 0.7, 2.0);
        ctx.fire(round, muzzle, at + Vec3::new(0.09, 0.7, 0.0) - muzzle, 1.0);
        look_at(ctx, at + Vec3::new(0.75, 0.72, 0.8), at + Vec3::new(0.09, 0.72, 0.0));
    }

    fn picture(&self, view: &str) -> PathBuf {
        let round = self.step.checked_sub(5).map_or(String::new(), |i| format!("_{}", ROUNDS[i].name.replace([' ', '/', '.'], "_")));
        self.dir.join(format!("step_{:02}{round}_{view}", self.step)).with_extension("bmp")
    }
}

fn look_at(ctx: &mut Context, eye: Vec3, target: Vec3) {
    let dir = (target - eye).normalize();
    ctx.camera.position = eye;
    ctx.camera.yaw = (-dir.x).atan2(-dir.z);
    ctx.camera.pitch = dir.y.asin();
}

