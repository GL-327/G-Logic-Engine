//! `--tracks <dir>`: blood carried about, on a shop's pale floor. One walks through a pool in shoes and one barefoot, one lies
//! in a pool and is dragged out of it by the ankle.

use crate::wounds::vinyl;
use crate::CLOTHES;
use glengine::glam::Vec3;
use glengine::physics::{Body, BodyHandle, Shape};
use glengine::*;
use std::path::PathBuf;

/// Frames at two steps each: a pool first, then they set off.
const OFF: usize = 130;
const SHOTS: [(usize, &str); 3] = [(60, "2s"), (150, "5s"), (240, "8s")];

pub struct Tracks {
    pub dir: PathBuf,
    pub frame: usize,
    pub dragged: Option<BodyHandle>,
}

fn body_of(ctx: &Context, human: usize, part: usize) -> Option<BodyHandle> {
    ctx.objects.get(*ctx.humans[human].parts.get(part)?)?.body
}

impl Tracks {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir, frame: 0, dragged: None }
    }

    pub fn update(&mut self, ctx: &mut Context) -> bool {
        let frame = self.frame;
        self.frame += 1;
        if frame == 0 {
            crate::build_plain(ctx);
            vinyl(ctx, Vec3::ZERO);
            for (x, z, seconds) in [(-1.5, 0.0, 6.0), (0.0, 0.0, 6.0), (1.6, 0.0, 7.0)] {
                let tap = ctx.world.add_body(Body::new_static(Shape::sphere(0.005)).with_position(Vec3::new(x, 0.12, z)));
                ctx.gore.attach_body_bleeder(tap, Vec3::ZERO, Vec3::NEG_Y, Bleed::pour(60.0, 0.3, seconds, 70.0));
            }
            for (x, shod) in [(-1.5, true), (0.0, false)] {
                let person = spawn_human(ctx, Vec3::new(x, 0.01, -1.6), 0.0, 1.75, 75.0);
                dress(ctx, person, if shod { &CLOTHES } else { &CLOTHES[..2] });
            }
        }
        if frame == 10 {
            // laid down in the third pool, out cold
            let person = spawn_human(ctx, Vec3::new(1.6, 0.01, 0.7), 0.0, 1.75, 75.0);
            dress(ctx, person, &CLOTHES);
            // too little left to come round on
            ctx.humans[person].vitals.blood *= 0.45;
            ctx.knock_out(person);
            self.dragged = body_of(ctx, person, 6);
        }
        if frame >= OFF {
            ctx.humans[0].walk(Some(Vec3::Z * 1.2));
            ctx.humans[1].walk(Some(Vec3::Z * 1.2));
            if let Some(body) = self.dragged.and_then(|b| ctx.world.body_mut(b)) {
                body.wake();
                body.apply_impulse(Vec3::new(0.15, 0.35, 1.0).normalize() * (40.0 - 40.0 * body.linear_velocity.z).clamp(0.0, 40.0), body.position);
            }
        }
        let after = frame.saturating_sub(OFF);
        let views = [("walked", Vec3::new(-0.7, 2.3, 4.6), Vec3::new(-0.7, 0.0, 1.3)), ("near", Vec3::new(-0.6, 1.3, 1.9), Vec3::new(-0.75, 0.0, 0.9)), ("dragged", Vec3::new(3.6, 2.2, 4.0), Vec3::new(1.6, 0.0, 1.8))];
        crate::look_at(ctx, views[0].1, views[0].2);
        for (at, when) in SHOTS {
            if let Some((name, eye, target)) = after.checked_sub(at).and_then(|k| views.get(k)) {
                crate::look_at(ctx, *eye, *target);
                ctx.renderer.screenshot(self.dir.join(format!("{name}_{when}.bmp")));
            }
        }
        after < SHOTS[SHOTS.len() - 1].0 + views.len()
    }
}
