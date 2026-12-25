//! `--break <dir>`: the building itself hit with each kind of thing there is to hit it with, a stretch of outside wall apiece, then
//! each kind of thing there is in it hit with something that should break it, with a picture before and after each; and a list
//! of what in the whole place still can't be broken. `--break <dir> list` only makes the list, and `--break <dir>
//! <part of a name>[,<another>...]` only hits what has one of those in its name.

use super::plan::*;
use super::Shop;
use glengine::glam::{Quat, Vec2, Vec3};
use glengine::physics::{Body, BodyKind, Shape};
use glengine::render::Material;
use glengine::{crash_car, Context, Game, R50BMG};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Frames each is given, the last of them a picture of what it's done.
const EACH: usize = 150;

#[derive(Clone, Copy, PartialEq)]
enum With {
    Bullets,
    Blade,
    /// A 5 kg head at what a strong man swings it at, six times in one place.
    Sledge,
    Cannonball,
    /// kg of TNT
    Charge(f32),
    Car,
}

/// Something to hit: its name, where, which way the blow comes from there, where it's seen from, and what with.
type Target = (&'static str, Vec3, Vec3, Vec3, With);

pub struct Breaking {
    dir: PathBuf,
    only: Option<String>,
    frame: usize,
    shop: Option<Shop>,
    targets: Vec<Target>,
}

impl Breaking {
    pub fn new(dir: PathBuf, only: Option<String>) -> Self {
        Self { dir, only, frame: 0, shop: None, targets: Vec::new() }
    }

    fn targets(ctx: &Context) -> Vec<Target> {
        let mut all: Vec<Target> = Vec::new();
        let walls = [("wall_bullet", With::Bullets), ("wall_blade", With::Blade), ("wall_sledge", With::Sledge), ("wall_ball", With::Cannonball), ("wall_blast", With::Charge(1.0)), ("wall_car", With::Car)];
        for (k, (name, with)) in walls.into_iter().enumerate() {
            let from = Vec3::new(-14.0 + 5.0 * k as f32, 1.4, NORTH - 9.0);
            let at = ctx.world.raycast(from, Vec3::Z, 20.0).map_or(from, |hit| hit.point);
            all.push((name, at, Vec3::NEG_Z, at + Vec3::new(1.8, 0.6, -3.4), with));
        }
        // from an eye, whatever's met that way
        let mut toward = |name, eye: Vec3, look: Vec3, with| {
            let dir = (look - eye).normalize();
            let at = ctx.world.raycast(eye, dir, 30.0).map_or(look, |hit| hit.point);
            all.push((name, at, -dir, eye, with));
        };
        toward("floor_ball", Vec3::new(23.5, 2.2, -0.5), Vec3::new(21.9, 0.0, -2.0), With::Cannonball);
        toward("floor_blast", Vec3::new(24.6, 2.6, 6.0), Vec3::new(23.0, 0.0, 3.4), With::Charge(1.0));
        toward("ceiling", Vec3::new(-14.0, 1.7, long_run_z(5) + 0.5 * RUN_PITCH), Vec3::new(-16.0, LOW_CEILING, long_run_z(5) + 0.4 * RUN_PITCH), With::Cannonball);
        toward("lamp_indoors", Vec3::new(24.0, 1.7, 10.0), Vec3::new(23.0, LAMPS, 12.0), With::Charge(0.5));
        toward("roof", Vec3::new(14.0, 1.7, -2.0), Vec3::new(12.0, deck(12.0), 1.0), With::Charge(2.0));
        let post = columns().into_iter().min_by(|a, b| a.distance(Vec2::new(22.9, 0.0)).total_cmp(&b.distance(Vec2::new(22.9, 0.0)))).unwrap_or_default();
        toward("column", Vec3::new(post.x + 2.2, 1.7, post.y + 1.3), Vec3::new(post.x, 1.1, post.y), With::Charge(1.5));
        toward("till_sledge", Vec3::new(28.6, 1.7, till_z(2) + 1.3), Vec3::new(27.6, 0.95, till_z(2)), With::Sledge);
        toward("till_blast", Vec3::new(29.4, 1.8, till_z(6) + 1.6), Vec3::new(28.0, 0.95, till_z(6)), With::Charge(0.5));
        toward("self_checkout", Vec3::new(28.6, 1.6, -2.4), Vec3::new(28.0, 0.8, -4.4), With::Cannonball);
        toward("desk", Vec3::new(31.4, 1.6, -26.6), Vec3::new(33.3, 0.7, -27.4), With::Cannonball);
        toward("shutter", Vec3::new(34.9, 1.7, -29.2), Vec3::new(36.4, 1.5, -30.2), With::Sledge);
        let aisle = long_run_z(8) + 0.5 * RUN_PITCH;
        toward("shelf_ball", Vec3::new(8.0, 1.6, aisle + 0.4), Vec3::new(7.0, 1.0, aisle - 1.2), With::Cannonball);
        toward("shelf_blast", Vec3::new(14.5, 1.7, aisle + 0.3), Vec3::new(12.4, 0.7, aisle - 1.2), With::Charge(1.0));
        toward("travelator", Vec3::new(22.6, 2.4, -31.6), Vec3::new(20.5, 1.2, -34.8), With::Charge(1.0));
        toward("lift", Vec3::new(3.9, 1.6, -32.6), Vec3::new(3.3, 1.2, -35.2), With::Cannonball);
        toward("sign", Vec3::new(24.4, 1.7, long_run_z(9) + 1.0), Vec3::new(20.1, 3.2, long_run_z(9) + 0.5 * RUN_PITCH), With::Bullets);
        toward("mezzanine", Vec3::new(-4.0, MEZZANINE + 1.7, -12.0), Vec3::new(-6.2, MEZZANINE, -14.4), With::Charge(1.5));
        toward("mezzanine_under", Vec3::new(-6.4, 1.7, 0.5 * RUN_PITCH + long_run_z(5)), Vec3::new(-7.6, LOW_CEILING, 0.5 * RUN_PITCH + long_run_z(5)), With::Charge(1.5));
        toward("clothes", Vec3::new(-16.8, MEZZANINE + 1.6, -25.6), Vec3::new(-17.6, MEZZANINE + 0.95, -28.0), With::Cannonball);
        toward("sliding_door", Vec3::new(41.4, 1.6, WAY_OUT.z - 1.4), Vec3::new(36.5, 1.2, WAY_OUT.z + 0.5), With::Cannonball);
        toward("staff_door", Vec3::new(-9.2, 1.6, 22.0), Vec3::new(-10.1, 1.1, 18.9), With::Sledge);
        toward("pallet", Vec3::new(26.0, 1.6, -13.0), Vec3::new(24.3, 0.6, -10.4), With::Cannonball);
        toward("mall_column", Vec3::new(52.6, 1.7, -2.0), Vec3::new(50.0, 1.2, -5.0), With::Charge(2.0));
        toward("ground", Vec3::new(-8.0, 1.2, -46.6), Vec3::new(-6.0, -4.0, -49.0), With::Charge(2.0));
        let lamp = ctx.world.raycast(Vec3::new(-2.0, 1.0, -50.0), Vec3::Z, 20.0).map_or(Vec3::new(-2.0, 0.0, -41.5), |hit| hit.point);
        all.push(("lamp", lamp, Vec3::NEG_Z, lamp + Vec3::new(3.4, 1.2, -5.2), With::Car));
        all
    }
}

/// How many of the fixed things in the world break, and what those that don't are, by how big.
fn count(ctx: &Context) {
    let (mut breaks, mut not) = (0, BTreeMap::<String, (usize, f32)>::new());
    for (_, object) in ctx.objects.iter() {
        let Some(body) = object.body.and_then(|b| ctx.world.body(b)).filter(|b| b.kind == BodyKind::Static) else { continue };
        if object.destructible.is_some() {
            breaks += 1;
            continue;
        }
        let (low, high) = body.aabb();
        let size = (high - low).min(Vec3::splat(999.0));
        let of = not.entry(format!("{:?}, {}", object.substance, if size.element_product() > 20.0 { "over 20 m³" } else { "smaller" })).or_default();
        (of.0, of.1) = (of.0 + 1, of.1 + size.element_product());
    }
    println!("{breaks} fixed things break, and {} don't:", not.values().map(|n| n.0).sum::<usize>());
    not.iter().for_each(|(what, (count, volume))| println!("  {count} of {what}, {volume:.0} m³ of them"));
}

impl Game for Breaking {
    fn hidden(&self) -> bool {
        std::env::var_os("GLENGINE_SHOW").is_none()
    }

    fn start(&mut self, ctx: &mut Context) {
        ctx.repeat(1, 1);
        self.shop = Some(super::build(ctx));
        count(ctx);
        ctx.world.refresh_rays();
        self.targets = Self::targets(ctx);
        if let Some(only) = &self.only {
            self.targets.retain(|target| only.split(',').any(|part| target.0.contains(part)));
        }
    }

    fn update(&mut self, ctx: &mut Context, dt: f32) {
        if let Some(shop) = &mut self.shop {
            shop.update(ctx, dt, None);
        }
        let (k, since) = (self.frame / EACH, self.frame % EACH);
        self.frame += 1;
        let Some(&(name, at, out, eye, with)) = self.targets.get(k) else {
            ctx.quit();
            return;
        };
        crate::look_at(ctx, eye, at);
        let throw = |ctx: &mut Context, shape: Shape, density: f32, speed: f32| {
            let body = Body::new_dynamic(shape, density).with_position(at + out * 0.9).with_velocity(-out * speed).with_rotation(Quat::from_rotation_y(0.3));
            ctx.spawn(body, Material::STEEL);
        };
        match (with, since) {
            (_, 5) => ctx.renderer.screenshot(self.dir.join(format!("{k:02}_{name}_1.bmp"))),
            (With::Bullets, 10..=60) if since % 10 == 0 => drop(ctx.fire(&R50BMG, eye, (at + out.cross(Vec3::Y) * 0.02 * since as f32 - eye).normalize(), 1.0)),
            (With::Blade, 10) => drop(ctx.slash([at + Vec3::new(-0.6, 0.5, -0.4), at + Vec3::new(-0.6, 0.5, 0.1)], [at + Vec3::new(0.6, -0.5, -0.4), at + Vec3::new(0.6, -0.5, 0.1)], 60.0)),
            (With::Sledge, 10..=85) if since % 15 == 10 => throw(ctx, Shape::cuboid(Vec3::new(0.035, 0.035, 0.09)), 5700.0, 11.0),
            (With::Cannonball, 10) => throw(ctx, Shape::sphere(0.06), 7800.0, 60.0),
            (With::Charge(kg), 10) => ctx.queue_explosion(at + out * 0.4, kg),
            (With::Car, 1) => drop(crash_car(ctx, at.with_y(0.0) + out * 6.0, 0.0, 14.0)),
            (_, n) if n == EACH - 1 => ctx.renderer.screenshot(self.dir.join(format!("{k:02}_{name}_2.bmp"))),
            _ => {}
        }
    }
}
