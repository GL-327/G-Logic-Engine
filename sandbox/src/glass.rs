//! `--glass <dir>`: timed pictures of house and car glass breaking.

use glengine::glam::Vec3;
use glengine::physics::{Body, Shape};
use glengine::render::Material;
use glengine::{Context, Failure, ObjectId, R9MM, Stuff};
use std::path::PathBuf;

#[derive(Clone, Copy)]
struct Pane {
    at: Vec3,
    normal: Vec3,
}

pub struct Glass {
    dir: PathBuf,
    stage: usize,
    next: f32,
    house: Option<Pane>,
    side: Option<Pane>,
    windscreen: Option<Pane>,
}

impl Glass {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir, stage: 0, next: 0.5, house: None, side: None, windscreen: None }
    }

    pub fn update(&mut self, ctx: &mut Context) -> bool {
        if ctx.time < self.next {
            return true;
        }
        let wait = match self.stage {
            0 => {
                self.house = house_pane(ctx);
                if let Some(pane) = self.house {
                    view(ctx, pane, 1.0);
                    self.picture(ctx, "glass_0_before.bmp");
                }
                0.0
            }
            1 => {
                if let Some(pane) = self.house { fire(ctx, pane); }
                0.05
            }
            2 => { self.picture(ctx, "glass_1_house_005.bmp"); 0.25 }
            3 => { self.picture(ctx, "glass_2_house_03.bmp"); 1.7 }
            4 => { self.picture(ctx, "glass_3_house_2s.bmp"); 0.05 }
            5 => {
                if let Some(pane) = self.house { fire(ctx, pane); }
                0.05
            }
            6 => {
                if let Some(pane) = self.house { fire(ctx, pane); ball(ctx, pane, 12.0); }
                0.1
            }
            7 => { self.picture(ctx, "glass_4_house_ball_01.bmp"); 1.9 }
            8 => { self.picture(ctx, "glass_5_house_ball_2s.bmp"); 0.1 }
            9 => {
                if let Some(pane) = self.house {
                    let eye = pane.at + pane.normal * 1.5 + Vec3::Y * (1.6 - pane.at.y);
                    let ground = Vec3::new(pane.at.x, 0.05, pane.at.z);
                    look_at(ctx, eye, ground);
                }
                0.1
            }
            10 => { self.picture(ctx, "glass_6_ground.bmp"); 0.1 }
            11 => {
                (self.side, self.windscreen) = car_panes(ctx);
                if let Some(pane) = self.side {
                    view(ctx, pane, 0.7);
                    fire(ctx, pane);
                }
                0.05
            }
            12 => { self.picture(ctx, "glass_7_side_005.bmp"); 1.45 }
            13 => { self.picture(ctx, "glass_8_side_15s.bmp"); 0.1 }
            14 => {
                if let Some(pane) = self.windscreen {
                    view(ctx, pane, 0.7);
                    fire(ctx, pane);
                }
                0.05
            }
            15 => { self.picture(ctx, "glass_9_windscreen_005.bmp"); 1.45 }
            16 => { self.picture(ctx, "glass_10_windscreen_15s.bmp"); 0.1 }
            17 => {
                if let Some(pane) = self.windscreen { ball(ctx, pane, 10.0); }
                0.05
            }
            18 => { self.picture(ctx, "glass_11_windscreen_ball_005.bmp"); 1.45 }
            19 => {
                self.picture(ctx, "glass_12_windscreen_ball_15s.bmp");
                let shards = ctx.objects.iter().filter(|(_, object)| {
                    object.destructible.is_some_and(|d| d.is_glass())
                        && object.body.is_some_and(|id| {
                            ctx.world.body(id).is_some_and(|body| body.is_dynamic()) && !ctx.world.has_joints(id)
                        })
                }).count();
                println!("{} frames, slowest {:.0} ms, {shards} loose glass shards or clumps left", ctx.timings.frames, ctx.timings.slowest_frame * 1000.0);
                return false;
            }
            _ => return false,
        };
        self.stage += 1;
        self.next = ctx.time + wait;
        true
    }

    fn picture(&self, ctx: &mut Context, name: &str) {
        ctx.renderer.screenshot(self.dir.join(name));
    }
}

fn house_pane(ctx: &Context) -> Option<Pane> {
    ctx.objects.iter().find_map(|(_, object)| {
        let glass = object.destructible.is_some_and(|d| d.failure == Failure::Shatter);
        let body = ctx.world.body(object.body?);
        if !glass { return None; }
        let body = body?;
        Some(Pane { at: body.position, normal: (body.rotation * Vec3::Z).normalize() })
    })
}

fn car_panes(ctx: &Context) -> (Option<Pane>, Option<Pane>) {
    for car in &ctx.cars {
        let side = car.parts.iter().find(|part| part.stuff == Stuff::Window);
        let windscreen = car.parts.iter().find(|part| part.stuff == Stuff::Windscreen);
        if let (Some(side), Some(windscreen)) = (side, windscreen) {
            let pane = |id: ObjectId, normal: Vec3| {
                let body = ctx.objects.get(id)?.body.and_then(|body| ctx.world.body(body))?;
                Some(Pane { at: body.position, normal: (body.rotation * normal).normalize() })
            };
            return (pane(side.object, Vec3::X), pane(windscreen.object, Vec3::Z));
        }
    }
    (None, None)
}

fn view(ctx: &mut Context, pane: Pane, distance: f32) {
    look_at(ctx, pane.at + pane.normal * distance, pane.at);
}

fn look_at(ctx: &mut Context, eye: Vec3, target: Vec3) {
    let dir = (target - eye).normalize();
    ctx.camera.position = eye;
    ctx.camera.yaw = (-dir.x).atan2(-dir.z);
    ctx.camera.pitch = dir.y.asin();
}

fn fire(ctx: &mut Context, pane: Pane) {
    let muzzle = pane.at + pane.normal;
    ctx.fire(&R9MM, muzzle, -pane.normal, 1.0);
}

fn ball(ctx: &mut Context, pane: Pane, speed: f32) {
    let ball = Body::new_dynamic(Shape::sphere(0.18), 7800.0)
        .with_position(pane.at + pane.normal * 0.8)
        .with_velocity(-pane.normal * speed);
    ctx.spawn(ball, Material::STEEL);
}
