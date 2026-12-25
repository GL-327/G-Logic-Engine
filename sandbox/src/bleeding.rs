//! `--bleeding <dir>`: one person shot through the left chest, one with a steel ball into the thigh and one
//! with a smaller ball to the side of the head, then pictures straight away, at two minutes and at a quarter of
//! an hour: the normal view and each one's health view.
use crate::health::Overlay;
use glengine::glam::Vec3;
use glengine::physics::{Body, Shape};
use glengine::render::Material;
use glengine::{dress, spawn_human, Context, R556, SHIRT, SHOES, TROUSERS};
use std::path::PathBuf;

/// Seconds after the injuries the pictures are taken at.
const TIMES: [f32; 3] = [0.0, 120.0, 900.0];
/// Frames for the shot and the balls to land and the people to fall before the first pictures.
const SETTLE: usize = 120;

pub struct Bleeding {
    pub dir: PathBuf,
    frame: usize,
    step: usize,
    people: [usize; 3],
}

impl Bleeding {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir, frame: 0, step: 0, people: [0; 3] }
    }

    pub fn start(&mut self, ctx: &mut Context) {
        let _ = std::fs::create_dir_all(&self.dir);
        for (i, x) in [-2.0, 0.0, 2.0].into_iter().enumerate() {
            self.people[i] = spawn_human(ctx, Vec3::new(x, 0.0, 0.0), 0.0, 1.75, 75.0);
            // the thigh bare, so its swelling shows
            dress(ctx, self.people[i], if i == 1 { &[SHIRT, SHOES] } else { &[SHIRT, TROUSERS, SHOES] });
        }
        look_at(ctx, Vec3::new(0.0, 1.6, 5.0), Vec3::new(0.0, 0.5, 0.0));
    }

    pub fn update(&mut self, ctx: &mut Context, health: &mut Overlay) {
        if self.frame == 0 {
            if self.step == 0 {
                injure(ctx);
            } else {
                ctx.skip_time(TIMES[self.step] - TIMES[self.step - 1]);
            }
        }
        let start = if self.step == 0 { SETTLE } else { 2 };
        let at = self.frame.saturating_sub(start);
        if self.frame >= start && at % 3 == 0 {
            match at / 3 {
                0 => {
                    health.show(false, false);
                    ctx.renderer.screenshot(self.picture("normal"));
                }
                n @ 1..=3 => {
                    health.pick(self.people[n - 1]);
                    health.show(true, false);
                    ctx.renderer.screenshot(self.picture(&format!("health_{n}")));
                }
                _ => {
                    health.show(false, false);
                    self.step += 1;
                    self.frame = 0;
                    if self.step == TIMES.len() {
                        ctx.quit();
                    }
                    return;
                }
            }
        }
        self.frame += 1;
    }

    fn picture(&self, view: &str) -> PathBuf {
        self.dir.join(format!("time_{:03}_{view}", TIMES[self.step] as u32)).with_extension("bmp")
    }
}

fn injure(ctx: &mut Context) {
    // through the left lung, from in front
    let muzzle = Vec3::new(-1.93, 1.3, 3.0);
    ctx.fire(&R556, muzzle, Vec3::new(-1.93, 1.3, 0.0) - muzzle, 1.0);
    // a 7 kg ball at 14.5 m/s and a 2 kg one at 20 m/s: what a blow passes on depends on what it's shared with, so
    // these are set past what breaks a femur and a skull, the thigh's short of what smashes it
    let ball = Body::new_dynamic(Shape::sphere(0.06), 7800.0).with_position(Vec3::new(0.105, 0.72, 1.0)).with_velocity(Vec3::NEG_Z * 14.5);
    ctx.spawn(ball, Material::STEEL);
    let ball = Body::new_dynamic(Shape::sphere(0.04), 7800.0).with_position(Vec3::new(3.0, 1.69, -0.01)).with_velocity(Vec3::NEG_X * 20.0);
    ctx.spawn(ball, Material::STEEL);
}

fn look_at(ctx: &mut Context, eye: Vec3, target: Vec3) {
    let dir = (target - eye).normalize();
    ctx.camera.position = eye;
    ctx.camera.yaw = (-dir.x).atan2(-dir.z);
    ctx.camera.pitch = dir.y.asin();
}
