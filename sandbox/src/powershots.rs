//! `--powers <dir> [name part]`: each power used on a few targets, with pictures from beside the user and from their eyes.
//! Only the stages with the name part in theirs, if one is given.

use crate::{build_plain, look_at, CLOTHES};
use glengine::glam::{Vec2, Vec3};
use glengine::physics::{Body, Shape};
use glengine::render::Material;
use glengine::*;
use std::path::PathBuf;

struct Stage {
    name: &'static str,
    power: PowerMove,
    /// Seconds the left button is held from the start, and how the mouse moves meanwhile.
    hold: f32,
    swipe: Vec2,
    /// Seconds after the start to take a picture at.
    shots: &'static [f32],
    seconds: f32,
    /// What the user does, second by second from the start, instead of `hold` and `swipe`: the buttons held, the mouse and wheel
    /// and the keys. When a button went down or up is worked out from that.
    script: Option<fn(f32) -> PowerInput>,
    /// Where the side pictures look from and at, from the user's feet, if not the usual.
    view: Option<(Vec3, Vec3)>,
}

const STAGES: &[Stage] = &[
    Stage { name: "dismantle", power: PowerMove::ShrineDismantle, hold: 0.4, swipe: Vec2::new(10.0, 0.0), shots: &[0.55, 0.9, 1.6], seconds: 1.8, script: None, view: None },
    Stage { name: "cleave_block", power: PowerMove::ShrineCleave, hold: 0.0, swipe: Vec2::ZERO, shots: &[0.15, 0.8], seconds: 1.0, script: None, view: None },
    Stage { name: "cleave_person", power: PowerMove::ShrineCleave, hold: 0.0, swipe: Vec2::ZERO, shots: &[0.15, 0.8], seconds: 1.0, script: None, view: None },
    Stage { name: "world_slash", power: PowerMove::ShrineWorldSlash, hold: 1.0, swipe: Vec2::new(10.0, 0.0), shots: &[1.05, 1.3, 2.4], seconds: 2.6, script: None, view: None },
    Stage { name: "shrine", power: PowerMove::MalevolentShrine, hold: 0.0, swipe: Vec2::ZERO, shots: &[0.5, 1.5, 3.0], seconds: 3.2, script: None, view: None },
    Stage { name: "infinity", power: PowerMove::LimitlessInfinity, hold: 0.0, swipe: Vec2::ZERO, shots: &[0.3, 0.7, 1.6], seconds: 1.8, script: None, view: None },
    Stage { name: "blue", power: PowerMove::LimitlessBlue, hold: 0.8, swipe: Vec2::ZERO, shots: &[0.7, 1.3, 2.2], seconds: 2.4, script: None, view: None },
    Stage { name: "red", power: PowerMove::LimitlessRed, hold: 0.8, swipe: Vec2::ZERO, shots: &[0.7, 1.0, 1.5], seconds: 2.0, script: None, view: None },
    Stage { name: "purple", power: PowerMove::LimitlessPurple, hold: 0.9, swipe: Vec2::ZERO, shots: &[0.8, 1.2, 1.8], seconds: 2.4, script: None, view: None },
    Stage { name: "void", power: PowerMove::InfiniteVoid, hold: 0.0, swipe: Vec2::ZERO, shots: &[0.3, 1.0, 2.0], seconds: 2.2, script: None, view: None },
    Stage { name: "grasp_person", power: PowerMove::TkGrasp, hold: 0.0, swipe: Vec2::ZERO, shots: &[0.7, 1.9, 3.0, 3.9], seconds: 4.6, script: Some(grasp_person), view: Some((Vec3::new(2.6, 2.1, -4.4), Vec3::new(0.0, 1.9, -6.6))) },
    Stage { name: "grasp_car", power: PowerMove::TkGrasp, hold: 0.0, swipe: Vec2::ZERO, shots: &[0.9, 2.0, 3.4], seconds: 3.9, script: Some(grasp_car), view: Some((Vec3::new(7.0, 2.8, -3.0), Vec3::new(0.0, 2.6, -9.0))) },
    Stage { name: "push_tap", power: PowerMove::TkPush, hold: 0.0, swipe: Vec2::ZERO, shots: &[0.12, 0.45, 1.3], seconds: 1.6, script: Some(push_tap), view: Some((Vec3::new(9.0, 2.5, -1.0), Vec3::new(0.0, 1.2, -8.0))) },
    Stage { name: "push_charged", power: PowerMove::TkPush, hold: 0.0, swipe: Vec2::ZERO, shots: &[0.7, 1.35, 1.8, 2.8], seconds: 3.2, script: Some(push_charged), view: Some((Vec3::new(9.0, 2.5, -1.0), Vec3::new(0.0, 1.2, -8.0))) },
    Stage { name: "push_wall", power: PowerMove::TkPush, hold: 0.0, swipe: Vec2::ZERO, shots: &[1.35, 1.8, 3.0], seconds: 3.4, script: Some(push_charged), view: Some((Vec3::new(9.0, 2.5, -2.0), Vec3::new(0.0, 1.2, -10.0))) },
    Stage { name: "rend_waist", power: PowerMove::TkRend, hold: 0.0, swipe: Vec2::ZERO, shots: &[0.8, 1.8, 2.7, 3.6], seconds: 4.4, script: Some(rend_hold), view: Some((Vec3::new(2.6, 1.7, -2.4), Vec3::new(0.0, 1.2, -5.0))) },
    Stage { name: "rend_arm", power: PowerMove::TkRend, hold: 0.0, swipe: Vec2::ZERO, shots: &[0.6, 1.2, 1.8, 2.8], seconds: 3.4, script: Some(rend_hold), view: Some((Vec3::new(2.4, 1.7, -2.6), Vec3::new(0.0, 1.3, -5.0))) },
    Stage { name: "rend_car", power: PowerMove::TkRend, hold: 0.0, swipe: Vec2::ZERO, shots: &[0.9, 1.8, 2.8], seconds: 3.4, script: Some(rend_hold), view: Some((Vec3::new(6.0, 2.4, -3.0), Vec3::new(0.0, 0.9, -7.5))) },
];

fn between(t: f32, from: f32, to: f32) -> bool {
    t >= from && t < to
}

fn grasp_person(t: f32) -> PowerInput {
    PowerInput {
        lmb_down: between(t, 0.0, 3.3),
        rmb_down: between(t, 1.0, 3.2),
        wheel: if between(t, 0.5, 0.52) { -1.0 } else { 0.0 },
        mouse_delta: if between(t, 3.1, 3.3) { Vec2::new(0.0, -45.0) } else { Vec2::ZERO },
        ..Default::default()
    }
}

fn grasp_car(t: f32) -> PowerInput {
    PowerInput { lmb_down: between(t, 0.0, 3.6), rmb_down: between(t, 1.2, 3.5), ..Default::default() }
}

fn rend_hold(t: f32) -> PowerInput {
    PowerInput { lmb_down: between(t, 0.0, 4.0), ..Default::default() }
}

fn push_tap(t: f32) -> PowerInput {
    PowerInput { lmb_down: between(t, 0.0, 0.15), ..Default::default() }
}

fn push_charged(t: f32) -> PowerInput {
    PowerInput { lmb_down: between(t, 0.0, 1.2), ..Default::default() }
}

pub struct PowerShots {
    dir: PathBuf,
    only: Option<String>,
    stage: usize,
    began: f32,
    player: Option<Player>,
    powers: Powers,
    taken: usize,
    pressed: bool,
    released: bool,
    /// What the buttons were last frame, for the stages that are scripted.
    before: (bool, bool),
    /// How many solid bodies the stage began with.
    solids: usize,
}

impl PowerShots {
    pub fn new(dir: PathBuf, only: Option<String>) -> PowerShots {
        PowerShots { dir, only, stage: 0, began: 0.0, player: None, powers: Powers::new(), taken: 0, pressed: false, released: false, before: (false, false), solids: 0 }
    }

    fn set_up(&mut self, ctx: &mut Context) {
        self.powers.reset(ctx);
        ctx.clear();
        ctx.lights.clear();
        build_plain(ctx);
        let mut player = Player::spawn(ctx, Vec3::ZERO, 0.0);
        dress(ctx, player.human, &CLOTHES);
        let person = |ctx: &mut Context, at: Vec3| {
            let id = spawn_human(ctx, at, 0.0, 1.75, 75.0);
            dress(ctx, id, &CLOTHES);
        };
        let wall = |ctx: &mut Context, z: f32| {
            brick_wall(ctx, Vec3::new(0.0, 0.0, z), 4.0, 2.2, 0.0, Mortar::CEMENT);
        };
        let crate_at = |ctx: &mut Context, at: Vec3| {
            ctx.spawn_destructible(Body::new_dynamic(Shape::cuboid(Vec3::splat(0.4)), 40.0).with_position(at), Material::WOOD, Destructible::wood());
        };
        match STAGES[self.stage].name {
            "dismantle" => {
                wall(ctx, -6.0);
                person(ctx, Vec3::new(0.0, 0.0, -10.0));
            }
            "cleave_block" => {
                // tall enough to be at the height of the eyes standing on the ground
                let body = Body::new_dynamic(Shape::cuboid(Vec3::new(0.4, 0.9, 0.4)), 400.0).with_position(Vec3::new(0.0, 0.9, -2.4));
                ctx.spawn_destructible(body, Material::WOOD, Destructible::wood());
            }
            "cleave_person" => person(ctx, Vec3::new(0.0, 0.0, -1.4)),
            "world_slash" => {
                wall(ctx, -10.0);
                person(ctx, Vec3::new(2.0, 0.0, -16.0));
                crate_at(ctx, Vec3::new(-3.0, 1.6, -22.0));
            }
            "shrine" => {
                person(ctx, Vec3::new(-4.0, 0.0, -6.0));
                person(ctx, Vec3::new(4.0, 0.0, -9.0));
                wall(ctx, -14.0);
                crate_at(ctx, Vec3::new(2.0, 0.5, -4.0));
                crate_at(ctx, Vec3::new(-2.0, 0.5, -11.0));
            }
            "infinity" => {
                for (i, x) in [-0.4_f32, 0.0, 0.4].into_iter().enumerate() {
                    let ball = Body::new_dynamic(Shape::sphere(0.12), 1.5).with_position(Vec3::new(x, 1.4 + 0.1 * i as f32, -7.0)).with_velocity(Vec3::new(0.0, 1.5, 22.0));
                    ctx.spawn(ball, Material::STEEL);
                }
            }
            "blue" => {
                crate_at(ctx, Vec3::new(3.0, 0.4, -9.0));
                crate_at(ctx, Vec3::new(-3.0, 0.4, -7.0));
                person(ctx, Vec3::new(-3.0, 0.0, -9.0));
            }
            "red" => {
                wall(ctx, -8.0);
                person(ctx, Vec3::new(3.0, 0.0, -9.0));
            }
            "purple" => {
                wall(ctx, -9.0);
                person(ctx, Vec3::new(0.0, 0.0, -14.0));
            }
            "grasp_person" => {
                person(ctx, Vec3::new(0.0, 0.0, -8.0));
                wall(ctx, -16.0);
            }
            "grasp_car" => {
                player.pitch = -0.1;
                spawn_car(ctx, Vec3::new(0.0, 0.0, -9.0), 0.0, 0.0);
            }
            "push_tap" | "push_charged" => {
                person(ctx, Vec3::new(0.3, 0.0, -5.0));
                person(ctx, Vec3::new(-1.6, 0.0, -7.0));
                bookcase(ctx, Vec3::new(2.4, 0.0, -7.5), 0.0);
                wardrobe(ctx, Vec3::new(-3.5, 0.0, -10.0), 0.0);
                crate_at(ctx, Vec3::new(1.3, 0.4, -4.0));
                crate_at(ctx, Vec3::new(1.3, 1.2, -4.0));
                crate_at(ctx, Vec3::new(-0.8, 0.4, -3.5));
                glass_window(ctx, Vec3::new(0.4, 1.5, -11.0), 1.4, 1.6, 0.0, Destructible::glass());
                wall(ctx, -14.0);
            }
            "push_wall" => {
                wall(ctx, -9.0);
                person(ctx, Vec3::new(0.0, 0.0, -12.0));
            }
            "rend_waist" => {
                player.pitch = -0.07;
                person(ctx, Vec3::new(0.0, 0.0, -5.0));
            }
            "rend_arm" => {
                player.pitch = -0.08;
                person(ctx, Vec3::new(0.25, 0.0, -5.0));
            }
            "rend_car" => {
                player.pitch = -0.1;
                spawn_car(ctx, Vec3::new(0.0, 0.0, -7.0), 0.0, 0.0);
            }
            "void" => {
                person(ctx, Vec3::new(-3.0, 0.0, -6.0));
                person(ctx, Vec3::new(3.0, 0.0, -8.0));
                let ball = Body::new_dynamic(Shape::sphere(0.12), 1.5).with_position(Vec3::new(8.0, 1.5, 0.0)).with_velocity(Vec3::new(0.0, 0.0, -20.0));
                ctx.spawn(ball, Material::STEEL);
            }
            _ => {}
        }
        self.solids = ctx.world.bodies().filter(|(_, b)| !matches!(b.shape, Shape::Plane)).count();
        self.powers.select(STAGES[self.stage].power);
        self.powers.active = true;
        (self.player, self.began, self.taken, self.pressed, self.released, self.before) = (Some(player), ctx.time, 0, false, false, (false, false));
    }

    /// Returns whether there's more to do.
    pub fn update(&mut self, ctx: &mut Context, dt: f32) -> bool {
        while self.player.is_none() && STAGES.get(self.stage).is_some_and(|s| self.only.as_ref().is_some_and(|only| !s.name.contains(only.as_str()))) {
            self.stage += 1;
        }
        let Some(stage) = STAGES.get(self.stage) else { return false };
        if self.player.is_none() {
            self.set_up(ctx);
        }
        let player = self.player.as_mut().unwrap();
        // everything the stage does is timed from 0.3 s in, so the people have settled
        let t = ctx.time - self.began - 0.3;
        player.update(ctx, Intent::default(), dt);
        if stage.name == "grasp_car" {
            // taken low, then raised by looking up
            player.pitch = if t < 0.3 { -0.1 } else { 0.1 };
        }
        let holding = self.pressed && !self.released && t < stage.hold;
        let input = match stage.script {
            Some(script) => script(t),
            None => PowerInput {
                lmb_pressed: !self.pressed && t > 0.0,
                lmb_down: holding,
                lmb_released: self.pressed && !self.released && t >= stage.hold,
                mouse_delta: if holding { stage.swipe } else { Vec2::ZERO },
                ..Default::default()
            },
        };
        let input = if stage.script.is_some() {
            let now = (input.lmb_down, input.rmb_down);
            let edges = PowerInput { lmb_pressed: now.0 && !self.before.0, lmb_released: !now.0 && self.before.0, rmb_pressed: now.1 && !self.before.1, ..input };
            self.before = now;
            edges
        } else {
            input
        };
        if input.lmb_pressed {
            self.pressed = true;
        }
        if input.lmb_released || (stage.hold == 0.0 && self.pressed) {
            self.released = true;
        }
        let (eye, aim) = (ctx.camera.position, player.look());
        self.powers.update_with(ctx, player.human, (eye, aim), input, None, dt);
        ctx.extra_particles.extend(self.powers.particles());
        ctx.extra_lights.extend(self.powers.lights());
        if let Some(&moment) = stage.shots.get(self.taken / 2) {
            if t > moment {
                if self.taken.is_multiple_of(2) {
                    ctx.renderer.screenshot(self.dir.join(format!("powers_{}_{}_eyes.bmp", stage.name, self.taken / 2)));
                } else {
                    let (from, to) = stage.view.unwrap_or((Vec3::new(7.0, 2.6, -2.0), Vec3::new(0.0, 1.2, -8.0)));
                    look_at(ctx, from, to);
                    ctx.renderer.screenshot(self.dir.join(format!("powers_{}_{}_side.bmp", stage.name, self.taken / 2)));
                }
                self.taken += 1;
            }
        }
        if t > stage.seconds {
            let solids = ctx.world.bodies().filter(|(_, b)| !matches!(b.shape, Shape::Plane)).count();
            println!("{}: {} injuries on the others, {} solid bodies (was {})", stage.name, (1..ctx.humans.len()).map(|h| ctx.humans[h].injuries.len()).sum::<usize>(), solids, self.solids);
            self.stage += 1;
            self.player = None;
        }
        true
    }
}
