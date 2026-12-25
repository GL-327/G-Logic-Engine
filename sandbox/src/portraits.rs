//! `--portraits <dir>`: six people stood in a row, with pictures of their faces, hands and all of them.

use crate::CLOTHES;
use glengine::glam::Vec3;
use glengine::*;
use std::path::PathBuf;

const START: Vec3 = Vec3::new(60.0, 0.0, 60.0);

pub struct Portraits {
    pub dir: PathBuf,
    pub frame: usize,
}

impl Portraits {
    pub fn update(&mut self, ctx: &mut Context) -> bool {
        let at = |i: usize| START + Vec3::X * 1.1 * i as f32;
        if self.frame == 0 {
            self.frame = 1;
            for i in 0..6 {
                let person = spawn_human(ctx, at(i), 0.0, 1.62 + 0.04 * i as f32, 62.0 + 6.0 * i as f32);
                if i != 2 {
                    dress(ctx, person, &CLOTHES);
                }
            }
        }
        if ctx.time < 1.6 {
            return true;
        }
        ctx.camera.fov_y = if self.frame < 5 { 0.9 } else { 0.5 };
        let (shot, beat) = ((self.frame - 1) / 4, (self.frame - 1) % 4);
        let (eye, look, name) = match shot {
            0 => (at(0) + Vec3::new(2.75, 1.3, 3.7), at(0) + Vec3::new(2.75, 0.9, 0.0), "all".to_string()),
            1..=6 => {
                let face = at(shot - 1) + Vec3::Y * (1.62 + 0.04 * (shot - 1) as f32) * 0.935;
                (face + Vec3::new(0.14, 0.0, 0.52), face + Vec3::Z * 0.05, format!("face_{shot}"))
            }
            7 => {
                let face = at(1) + Vec3::Y * 1.56;
                (face + Vec3::new(0.5, 0.08, -0.15), face, "side".into())
            }
            8 => (at(2) + Vec3::new(0.55, 0.86, 0.35), at(2) + Vec3::new(0.2, 0.78, 0.0), "hand".into()),
            9 => {
                let face = at(3) + Vec3::Y * 1.63;
                (face + Vec3::new(0.1, -0.01, 0.36), face + Vec3::new(0.0, -0.01, 0.05), "eyes".into())
            }
            10 => (at(2) + Vec3::new(0.3, 0.6, 1.1), at(2) + Vec3::new(0.0, 0.45, 0.0), "legs".into()),
            11 => (at(2) + Vec3::new(0.3, 1.2, 1.2), at(2) + Vec3::new(0.0, 1.15, 0.0), "trunk".into()),
            12 => (at(2) + Vec3::new(0.4, 1.2, -1.3), at(2) + Vec3::new(0.0, 1.1, 0.0), "back".into()),
            13 => (at(3) + Vec3::new(0.3, 1.2, 1.3), at(3) + Vec3::new(0.0, 1.1, 0.0), "shirt".into()),
            14 => (at(3) + Vec3::new(0.4, 0.5, 0.9), at(3) + Vec3::new(0.0, 0.2, 0.0), "shoes".into()),
            15 => (at(2) + Vec3::new(0.25, 1.72, 0.5), at(2) + Vec3::new(0.06, 1.44, 0.0), "collar".into()),
            16 => (at(2) + Vec3::new(0.3, 1.75, -0.55), at(2) + Vec3::new(0.0, 1.42, -0.03), "nape".into()),
            17 => (at(1) + Vec3::new(0.3, 1.75, 0.65), at(1) + Vec3::new(0.0, 1.42, -0.03), "neckline".into()),
            _ => return false,
        };
        if beat == 0 {
            crate::look_at(ctx, eye, look);
        } else if beat == 3 {
            ctx.renderer.screenshot(self.dir.join(format!("portrait_{shot:02}_{name}.bmp")));
        }
        self.frame += 1;
        true
    }
}
