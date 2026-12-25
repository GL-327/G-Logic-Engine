//! `--hurting <dir> [street]`: ten people stood round whoever's played, in the shop or on the High Street, shot and cut open one after
//! another: one, then five of them, then all ten, staying among them after each. It goes by the clock, as when it's played, but
//! who's hurt when and where is the same every time. Says how long frames took in the third of a second after somebody's first hit and in all the rest, what the long ones went on, and writes
//! every one of those down. Run it with `GLENGINE_CLOCK=pictures`, and something else keeping the PC busy.

use crate::shop;
use glengine::glam::{Vec2, Vec3};
use glengine::*;
use std::fmt::Write;
use std::path::PathBuf;

/// How many are hurt by the end of each lot, and how long is spent among them after, s: at the last till after the police are there.
const LOTS: [(usize, f32); 3] = [(1, 6.0), (5, 8.0), (10, 50.0)];
/// How long there is between one of them and the next, s.
const APART: f32 = 0.7;
/// How long after somebody's first hit a frame's counted with it, s.
const MOMENT: f32 = 0.35;
/// Where they stand from whoever's played, m: how far ahead and how far to the right.
const SPOTS: [(f32, f32); 10] = [(3.4, 0.0), (3.8, 1.5), (3.8, -1.5), (4.8, 0.6), (4.8, -0.8), (5.4, 2.2), (5.4, -2.3), (6.4, 1.0), (6.4, -1.0), (7.2, 0.0)];
const NAMES: [&str; 15] = ["game", "people", "puppets", "physics", "breaking", "blood", "skin", "gather", "draw", "window", "steps", "card", "card shadows", "card people", "Mtriangles"];

/// A frame: when, how long, how long after somebody was hurt first, how many were by then and what it went on, ms.
struct Took {
    at: f32,
    ms: f32,
    since: f32,
    hurt: usize,
    parts: [f32; NAMES.len()],
}

pub struct Hurting {
    dir: PathBuf,
    street: bool,
    player: Option<Player>,
    shop: Option<shop::Shop>,
    victims: Vec<PuppetId>,
    began: Option<f32>,
    hurt: usize,
    /// When the last of them was hurt, and frames of it still to go.
    last: f32,
    left: usize,
    lot: usize,
    reached: f32,
    before: Timings,
    frames: Vec<Took>,
    ends: Vec<usize>,
}

impl Hurting {
    pub fn new(dir: PathBuf, street: bool) -> Hurting {
        Hurting { dir, street, player: None, shop: None, victims: Vec::new(), began: None, hurt: 0, last: f32::MIN, left: 0, lot: 0, reached: 0.0, before: Timings::default(), frames: Vec::new(), ends: Vec::new() }
    }

    fn take_down(&mut self, ctx: &Context) {
        let (now, then) = (&ctx.timings, &self.before);
        let ms = |part: fn(&Timings) -> f32| (part(now) - part(then)) * 1e3;
        let passes = ctx.renderer.pass_times().unwrap_or_default();
        let card = |name: &str| passes.iter().filter(|pass| pass.0.starts_with(name)).map(|pass| pass.1).sum::<f32>();
        let drew = ctx.renderer.drew();
        let parts = [ms(|t| t.game), ms(|t| t.people), ms(|t| t.puppets), ms(|t| t.physics), ms(|t| t.damage), ms(|t| t.blood), ms(|t| t.skin), ms(|t| t.gather), ms(|t| t.draw - t.waiting), ms(|t| t.waiting), (now.steps - then.steps) as f32, card(""), card("shadow"), card("gbuffer"), (drew.triangles[0] + drew.triangles[1]) as f32 / 1e6];
        self.frames.push(Took { at: ctx.time, ms: ms(|t| t.busy), since: ctx.time - self.last, hurt: self.hurt, parts });
    }

    fn say(&self) {
        let mut lines = format!("at,ms,since,hurt,{}\n", NAMES.join(","));
        for f in self.frames.iter().filter(|f| f.ms > 16.7) {
            let _ = writeln!(lines, "{:.2},{:.1},{:.2},{},{}", f.at, f.ms, f.since.min(99.0), f.hurt, f.parts.map(|p| format!("{p:.1}")).join(","));
        }
        let _ = std::fs::write(self.dir.join("long.csv"), lines);
        let mut from = 0;
        for (&end, (count, _)) in self.ends.iter().zip(LOTS) {
            let all = &self.frames[from..end];
            from = end;
            for (name, moment) in [("as they're hit", true), ("after", false)] {
                let mut some: Vec<&Took> = all.iter().filter(|f| (f.since < MOMENT) == moment).collect();
                some.sort_by(|a, b| b.ms.total_cmp(&a.ms));
                let over = |ms: f32| some.iter().filter(|f| f.ms > ms).count();
                let Some(worst) = some.first() else { continue };
                println!("{count} {name}: {} frames, middle {:.1} ms, {} over 16.7, {} over 33, {} over 50, worst {:.1}", some.len(), some[some.len() / 2].ms, over(16.7), over(33.3), over(50.0), worst.ms);
                let middles: Vec<String> = NAMES.iter().enumerate().map(|(k, name)| {
                    let mut all: Vec<f32> = some.iter().map(|f| f.parts[k]).collect();
                    all.sort_by(f32::total_cmp);
                    format!("{name} {:.1}", all[all.len() / 2])
                }).collect();
                println!("    middles: {}", middles.join(", "));
                let long = &some[..over(16.7)];
                if !long.is_empty() {
                    let mean: Vec<String> = NAMES.iter().enumerate().map(|(k, name)| (name, long.iter().map(|f| f.parts[k]).sum::<f32>() / long.len() as f32)).filter(|m| m.1 > 0.4).map(|(name, ms)| format!("{name} {ms:.1}")).collect();
                    println!("    the long ones went on {}", mean.join(", "));
                }
            }
        }
        let over = |ms: f32| self.frames.iter().filter(|f| f.ms > ms).count();
        println!("in all: {} frames, {} over 16.7, {} over 33, {} over 50", self.frames.len(), over(16.7), over(33.3), over(50.0));
    }

    /// What's awake in the world: people, parts of cars, glass and the rest.
    fn say_awake(&self, ctx: &Context) {
        let people: Vec<ObjectId> = ctx.humans.iter().flat_map(|h| h.parts.iter().copied()).collect();
        let cars: Vec<ObjectId> = ctx.cars.iter().flat_map(|car| car.parts.iter().map(|part| part.object).chain(car.wheels)).collect();
        let mut kinds = [0; 5];
        for id in ctx.world.awake().iter().map(|&b| ctx.object_of(b)) {
            let glass = |id| ctx.objects.get(id).is_some_and(|o| o.material.surface == glengine::render::Surface::Glass);
            kinds[match id {
                Some(id) if people.contains(&id) => 0,
                Some(id) if cars.contains(&id) => 1,
                Some(id) if !glass(id) => 3,
                Some(_) => 2,
                None => 4,
            }] += 1;
        }
        let touching = ctx.world.touches().count();
        println!("{} hurt, awake: {} parts of people, {} of cars, {} of glass, {} others; {touching} pairs touching", self.hurt, kinds[0], kinds[1], kinds[2], kinds[3] + kinds[4]);
    }

    /// The middle of one of them's trunk, whoever they are by now.
    fn trunk(&self, ctx: &Context, k: usize) -> Option<Vec3> {
        let id = *self.victims.get(k)?;
        let whole = ctx.woken(id).and_then(|h| ctx.world.body(ctx.objects.get(*ctx.humans[h].parts.get(1)?)?.body?)).map(|b| b.position);
        whole.or_else(|| ctx.puppet(id).map(|p| p.at() + Vec3::Y * 1.15))
    }

    /// A frame's worth of hurting the `k`th: every other one's shot, three times, and the rest have a blade through them.
    fn go_at(&mut self, ctx: &mut Context, k: usize) {
        let Some(at) = self.trunk(ctx, k) else { return };
        let way = (at - ctx.camera.position).with_y(0.0).normalize_or(Vec3::X);
        let across = way.cross(Vec3::Y) * 0.55;
        if k.is_multiple_of(2) {
            if self.left.is_multiple_of(5) {
                let from = ctx.camera.position + way * 0.7 - Vec3::Y * 0.15;
                let to = at + [Vec3::ZERO, Vec3::Y * 0.22, Vec3::NEG_Y * 0.55 + across * 0.16][self.left / 5 % 3];
                ctx.fire(&R556, from, (to - from).normalize(), 1.0);
            }
        } else if self.left < 5 {
            let edge = |left: usize| {
                let middle = at - way * (0.36 - 0.12 * (4 - left) as f32);
                [middle - across + Vec3::Y * 0.05, middle + across]
            };
            let swept = edge(self.left).map(|p| p + way * 0.12);
            ctx.chop(edge(self.left), swept, 90.0, 400.0);
        }
    }
}

impl Game for Hurting {
    fn hidden(&self) -> bool {
        std::env::var_os("GLENGINE_SHOW").is_none()
    }

    fn start(&mut self, ctx: &mut Context) {
        ctx.repeat(1, 1);
        ctx.pretend_grabbed();
        ctx.renderer.time_passes();
        self.shop = Some(shop::build(ctx));
        let (feet, ahead) = if self.street { (Vec3::new(131.2, 0.0, -4.0), Vec3::new(-0.28, 0.0, -0.96)) } else { (Vec3::new(33.0, 0.0, -24.6), Vec3::NEG_X) };
        // the shop's floor is over a car park
        let street = self.street;
        let ground = |ctx: &Context, at: Vec3| ctx.world.raycast(at.with_y(if street { shop::ground_height(at.x, at.z) } else { 0.0 } + 1.4), Vec3::NEG_Y, 4.0).map_or(at, |hit| hit.point);
        let mut rng = glengine::physics::Rng::new(5);
        for (far, aside) in SPOTS {
            let at = ground(ctx, feet + ahead * far + ahead.cross(Vec3::Y) * aside);
            self.victims.push(ctx.spawn_puppet(shop::stranger(&mut rng), at, (-ahead.x).atan2(-ahead.z)));
        }
        let feet = ground(ctx, feet) + Vec3::Y * 0.02;
        let mut player = Player::spawn(ctx, feet, (-ahead.x).atan2(-ahead.z));
        player.train(ctx);
        let rifle = GUNS.iter().find(|g| g.name == "5.56 rifle").expect("there's a rifle");
        let item = spawn_item(ctx, ItemKind::Gun(rifle), feet + Vec3::Y * 1.3, glengine::glam::Quat::IDENTITY);
        player.take(ctx, item);
        self.player = Some(player);
    }

    fn update(&mut self, ctx: &mut Context, dt: f32) {
        let Some(mut player) = self.player.take() else { return };
        let me = player.human;
        if let Some(shop) = &mut self.shop {
            shop.update(ctx, dt, Some(me));
        }
        if self.began.is_none() && ctx.make_figures() == 0 && ctx.time > 6.0 {
            self.began = Some(ctx.time);
            println!("begun {:.1} s in", ctx.time);
        }
        let mut intent = Intent::default();
        if let Some(began) = self.began {
            if ctx.time > began + 0.1 {
                self.take_down(ctx);
            }
            let Some(&(count, stay)) = LOTS.get(self.lot) else { return ctx.quit() };
            if self.left > 0 {
                self.left -= 1;
                self.go_at(ctx, self.hurt - 1);
                self.reached = ctx.time;
            } else if self.hurt < count {
                if ctx.time > self.last + APART && ctx.time > began + 2.0 {
                    (self.hurt, self.last, self.left) = (self.hurt + 1, ctx.time, 15);
                }
            } else if ctx.time > self.reached + stay {
                self.say_awake(ctx);
                ctx.renderer.screenshot(self.dir.join(format!("hurting_{count}.bmp")));
                self.ends.push(self.frames.len());
                self.lot += 1;
                if self.lot == LOTS.len() {
                    self.say();
                }
            }
            // whoever's next, and after that from one to another of those they've been at
            let looks = if self.hurt < count { self.hurt } else { (ctx.time / 1.5) as usize % self.hurt.max(1) };
            if let Some(at) = self.trunk(ctx, looks) {
                intent.mouse = turn(ctx, at);
            }
        }
        self.before = ctx.timings;
        player.update(ctx, intent, dt);
        self.player = Some(player);
    }
}

/// How far the mouse has to go to bring what's at `at` to the middle of the view, as much of it as there's a hand for in a frame.
fn turn(ctx: &Context, at: Vec3) -> Vec2 {
    let (to, ahead) = ((at - ctx.camera.position).normalize_or(Vec3::X), ctx.camera.forward());
    let right = (ahead.x * to.z - ahead.z * to.x).atan2(ahead.x * to.x + ahead.z * to.z);
    Vec2::new(right, to.y.asin() - ahead.y.asin()).clamp_length_max(0.08)
}
