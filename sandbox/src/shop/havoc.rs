//! `--havoc <dir>`: the shelves shot at, run into and blown up, one step a frame, with pictures and what each frame cost.

use super::plan::*;
use super::Shop;
use glengine::glam::{Quat, Vec3};
use glengine::physics::{Body, Shape};
use glengine::render::Material;
use glengine::{dress, spawn_human, Context, Game, Timings, R556, SHIRT, SHOES, TROUSERS};
use std::path::PathBuf;
use std::time::Instant;

/// What's done, and at which frame.
const SHOTS: usize = 40;
const BALL: usize = 150;
const THROWN: usize = 240;
const BLAST: usize = 420;
const END: usize = 640;
const TAKEN: [(usize, &str); 12] = [
    (44, "1_shot"),
    (70, "2_shots"),
    (148, "3_shots_after"),
    (160, "4_ball"),
    (200, "5_ball_after"),
    (252, "6_thrown"),
    (270, "7_thrown"),
    (400, "8_thrown_after"),
    (424, "9_blast"),
    (436, "a_blast"),
    (470, "b_blast"),
    (630, "c_blast_after"),
];

pub struct Havoc {
    dir: PathBuf,
    frame: usize,
    shop: Option<Shop>,
    person: usize,
    last: Instant,
    took: Vec<f32>,
}

impl Havoc {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir, frame: 0, shop: None, person: 0, last: Instant::now(), took: Vec::new() }
    }
}

impl Game for Havoc {
    fn hidden(&self) -> bool {
        std::env::var_os("GLENGINE_SHOW").is_none()
    }

    fn start(&mut self, ctx: &mut Context) {
        ctx.repeat(1, 1);
        self.shop = Some(super::build(ctx));
        let z = long_run_z(9) + 0.5 * RUN_PITCH;
        self.person = spawn_human(ctx, Vec3::new(9.0, 0.02, z), 0.0, 1.78, 80.0);
        dress(ctx, self.person, &[SHIRT, TROUSERS, SHOES]);
    }

    fn update(&mut self, ctx: &mut Context, dt: f32) {
        let now = Instant::now();
        self.took.push((now - self.last).as_secs_f32() * 1e3);
        self.last = now;
        if let Some(shop) = &mut self.shop {
            shop.update(ctx, dt, None);
            let wide = ctx.window().inner_size().width as f32;
            shop.bill.draw(ctx, wide);
        }
        let z = long_run_z(8) + 0.5 * RUN_PITCH;
        let eye = Vec3::new(16.6, 1.62, z + 0.5);
        crate::look_at(ctx, eye, Vec3::new(11.4, 1.05, z - 0.6));
        let frame = self.frame;
        self.frame += 1;
        if (SHOTS..SHOTS + 40).contains(&frame) && frame.is_multiple_of(5) {
            let at = Vec3::new(12.4 + 0.16 * ((frame - SHOTS) / 5) as f32, 0.5 + 0.17 * ((frame - SHOTS) / 5 % 6) as f32, z - 1.2);
            let muzzle = eye - Vec3::Y * 0.12;
            ctx.fire(&R556, muzzle, (at - muzzle).normalize(), 1.0);
        }
        if frame == BALL {
            let ball = Body::new_dynamic(Shape::sphere(0.06), 7800.0).with_position(eye + Vec3::new(-0.8, -0.1, 0.0)).with_velocity(Vec3::new(-9.0, 1.2, -4.6));
            ctx.spawn(ball, Material::STEEL);
        }
        if frame == THROWN {
            // across the aisle on their back at a run
            for part in ctx.humans[self.person].parts.clone() {
                let Some(body) = ctx.objects.get(part).and_then(|o| o.body) else { continue };
                if let Some(b) = ctx.world.body_mut(body) {
                    let from = b.position - Vec3::new(9.0, 0.0, long_run_z(9) + 0.5 * RUN_PITCH);
                    b.position = Vec3::new(12.6, 0.35, z + 0.55) + Quat::from_rotation_y(0.4) * from;
                    b.rotation = Quat::from_rotation_y(0.4) * b.rotation;
                    b.linear_velocity = Vec3::new(-1.0, 1.6, -7.5);
                    b.wake();
                }
            }
            ctx.knock_out(self.person);
        }
        if frame == BLAST {
            ctx.queue_explosion(Vec3::new(10.6, 0.9, z), 0.6);
        }
        for (at, name) in TAKEN {
            if at == frame {
                ctx.renderer.screenshot(self.dir.join(format!("{name}.bmp")));
            }
        }
        for (from, to, what) in [(10, SHOTS, "nothing"), (SHOTS, BALL, "shots"), (BALL, THROWN, "ball"), (THROWN, BLAST, "thrown"), (BLAST, END, "blast")] {
            if frame == to {
                let mut took = self.took[from..to].to_vec();
                took.sort_by(f32::total_cmp);
                println!("{what}: middle frame {:.1} ms, worst {:.1}; {} bodies", took[took.len() / 2], took[took.len() - 1], ctx.world.body_count());
                println!("{}", ctx.timings.report());
                ctx.timings = Timings::default();
            }
        }
        if frame == END {
            ctx.quit();
        }
    }
}
