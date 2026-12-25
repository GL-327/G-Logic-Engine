//! `--bodies <dir>`: what the builds make, stood unclothed in a row for each sex and photographed front and back. Each
//! row is the middle build without and with genitals, then every step of fat, then every step of muscle. One more of
//! each sex, as they are until chosen otherwise (`Build::FIT_MAN`, `Build::WOMAN`), stands apart for the side and
//! the close-ups of face, chest and pelvis.

use glengine::glam::Vec3;
use glengine::*;
use std::path::PathBuf;

const START: Vec3 = Vec3::new(60.0, 0.0, 60.0);
/// Between people in a row, m.
const APART: f32 = 0.9;
/// ANSUR II's mean stature for men and for women (RESEARCH.md, Builds).
const HEIGHT: [f32; 2] = [1.756, 1.629];

pub struct Bodies {
    pub dir: PathBuf,
    pub frame: usize,
}

/// One sex's row, left to right as seen from in front.
fn row(sex: Sex) -> Vec<Build> {
    let at = |fat: u8, muscle: u8, genitals: bool| Build { sex, genitals, fat, muscle };
    let mut all = vec![at(1, 1, false), at(1, 1, true)];
    all.extend((0..Build::FAT_STEPS).filter(|&f| f != 1).map(|f| at(f, 1, true)));
    all.extend((0..Build::MUSCLE_STEPS).filter(|&m| m != 1).map(|m| at(1, m, true)));
    all
}

/// Where the `i`th of `sex`'s row stands: the women's row carries on from the men's.
fn place(sex: Sex, i: usize) -> Vec3 {
    let first = if sex == Sex::Male { 0 } else { row(Sex::Male).len() + 1 };
    START + Vec3::X * APART * (first + i) as f32
}

/// Where the one of `sex` stood apart for close-ups is, clear of the rows to either side.
fn apart(sex: Sex) -> Vec3 {
    START - Vec3::X * if sex == Sex::Male { 3.5 } else { 7.0 }
}

impl Bodies {
    pub fn update(&mut self, ctx: &mut Context) -> bool {
        if self.frame == 0 {
            self.frame = 1;
            for (n, sex) in [Sex::Male, Sex::Female].into_iter().enumerate() {
                for (i, build) in row(sex).into_iter().enumerate() {
                    spawn_built(ctx, place(sex, i), 0.0, HEIGHT[n], build.mass(HEIGHT[n]), build);
                }
                // the one apart is who someone of that sex is until chosen otherwise
                let build = if sex == Sex::Male { Build::FIT_MAN } else { Build::WOMAN };
                spawn_built(ctx, apart(sex), 0.0, HEIGHT[n], build.mass(HEIGHT[n]), build);
            }
        }
        if ctx.time < 1.6 {
            return true;
        }
        let (shot, beat) = ((self.frame - 1) / 4, (self.frame - 1) % 4);
        let (sex, n) = if shot < 9 { (Sex::Male, 0) } else { (Sex::Female, 1) };
        let height = HEIGHT[n];
        let count = row(sex).len();
        let middle = (place(sex, 0) + place(sex, count - 1)) * 0.5;
        let one = apart(sex);
        let up = |share: f32| Vec3::Y * height * share;
        ctx.camera.fov_y = if shot % 9 < 3 || shot % 9 > 6 { 0.9 } else { 0.5 };
        let (eye, look, name) = match shot % 9 {
            0 => (middle + up(0.55) + Vec3::Z * 6.0, middle + up(0.5), "front"),
            1 => (middle + up(0.55) - Vec3::Z * 6.0, middle + up(0.5), "back"),
            2 => (one + up(0.55) + Vec3::X * 2.6, one + up(0.5), "side"),
            3 => (one + up(0.935) + Vec3::new(0.12, 0.0, 0.55), one + up(0.935), "face"),
            4 => (one + up(0.72) + Vec3::new(0.15, 0.05, 0.85), one + up(0.72), "chest"),
            5 => (one + up(0.5) + Vec3::new(0.1, 0.0, 0.75), one + up(0.5), "pelvis"),
            6 => (one + up(0.5) + Vec3::new(0.7, 0.0, 0.25), one + up(0.5), "pelvis_side"),
            7 => (one + up(0.5) + Vec3::Z * 2.4, one + up(0.5), "whole_front"),
            _ => (one + up(0.5) - Vec3::Z * 2.4, one + up(0.5), "whole_back"),
        };
        if shot >= 18 {
            return false;
        }
        if beat == 0 {
            crate::look_at(ctx, eye, look);
        } else if beat == 3 {
            let who = if sex == Sex::Male { "men" } else { "women" };
            ctx.renderer.screenshot(self.dir.join(format!("bodies_{shot:02}_{who}_{name}.bmp")));
        }
        self.frame += 1;
        true
    }
}
