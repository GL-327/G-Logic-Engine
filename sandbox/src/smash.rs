//! `--smash <dir> [<part of a name>[,<another>...]]`: the game itself, with whoever's played stood before one thing after another in
//! the shop and on the High Street, breaking each with what's to be had from the panel, six pictures of each as it goes and what the
//! frames after the first blow cost. With `GLENGINE_CLOCK=1` it goes by the clock and takes no pictures.

use crate::panel::Entry;
use crate::shop::plan::*;
use glengine::glam::{Vec2, Vec3};
use glengine::{crash_car, Context, ItemKind, MouseButton, Player, PowerMove, GADGETS, GUNS, HAND_TOOLS};
use std::path::PathBuf;
use std::time::Instant;

#[derive(Clone, Copy)]
enum With {
    /// How long the trigger's held, s.
    Gun(&'static str, f32),
    /// How many swings.
    Tool(&'static str, usize),
    /// kg of TNT, a hand's breadth off what's looked at.
    Blast(f32),
    Rocket,
    /// m/s, straight at it.
    Car(f32),
    Power(PowerMove, f32),
}
use With::*;

struct Scene {
    name: &'static str,
    eye: Vec3,
    look: Vec3,
    with: With,
}

/// Seconds from standing there to the first blow, from that to each picture, and to the end of it.
const BEGINS: f32 = 1.6;
const TAKEN: [f32; 6] = [0.05, 0.25, 0.7, 1.6, 3.2, 6.4];
const ENDS: f32 = 6.6;
const BETWEEN_SWINGS: f32 = 1.0;
const GIVES_UP: f32 = 15.0;

pub struct Smash {
    dir: PathBuf,
    scenes: Vec<Scene>,
    only: Option<String>,
    which: usize,
    /// When this one began, by the world's clock.
    since: Option<f32>,
    taken: usize,
    given: usize,
    held: bool,
    /// What the engine had spent on frames by the last one, s, and what each since the first blow took, ms.
    spent: f32,
    took: Vec<f32>,
    /// How many bodies there were at the first blow, and how long it was till there were others, s.
    bodies: usize,
    answered: Option<f32>,
    /// When the first blow was, by the clock on the wall.
    struck: Instant,
}

#[rustfmt::skip]
fn scenes(ctx: &Context) -> Vec<Scene> {
    let aisle = |k: usize| long_run_z(k) + 0.5 * RUN_PITCH;
    let post = columns().into_iter().min_by(|a, b| a.distance(Vec2::new(22.9, 0.0)).total_cmp(&b.distance(Vec2::new(22.9, 0.0)))).unwrap_or_default();
    // the road runs this way there, with a front across it on either side
    let (road, down) = (Vec2::new(160.0, 22.0), Vec2::new(20.0, 18.5).normalize());
    let on_street = |along: f32, off: f32, up: f32| {
        let at = road + down * along + Vec2::new(-down.y, down.x) * off;
        let ground = ctx.world.raycast(Vec3::new(at.x, 30.0, at.y), Vec3::NEG_Y, 60.0).map_or(0.0, |hit| hit.point.y);
        Vec3::new(at.x, if ground > 4.0 { up } else { ground + up }, at.y)
    };
    let front = |along: f32| (on_street(along, 0.0, 1.65), on_street(along + 1.0, 4.0, 1.3) - on_street(along, 0.0, 1.65));
    let shelf = |k: usize, x: f32| (Vec3::new(x + 1.4, 1.62, aisle(k) + 0.5), Vec3::new(x, 0.95, aisle(k) - 1.2));
    let far_shelf = |k: usize, x: f32| (Vec3::new(x + 3.4, 1.62, aisle(k) + 0.6), Vec3::new(x, 0.75, aisle(k) - 1.2));
    let wall = |x: f32, back: f32| (Vec3::new(x + 1.0, 1.6, NORTH - back), Vec3::new(x, 1.3, NORTH));
    let till = |k: usize| (Vec3::new(29.0, 1.62, till_z(k) + 1.5), Vec3::new(27.8, 0.95, till_z(k)));
    let column = (Vec3::new(post.x + 4.4, 1.62, post.y + 2.6), Vec3::new(post.x, 0.9, post.y));
    let mut all = Vec::new();
    let mut add = |name, (eye, look): (Vec3, Vec3), with| all.push(Scene { name, eye, look, with });
    add("rifle_shelf", shelf(8, 8.0), Gun("5.56 rifle", 1.2));
    add("rifle_wall", wall(-10.0, 5.0), Gun("5.56 rifle", 1.2));
    add("rifle_till", till(2), Gun("5.56 rifle", 1.2));
    add("shotgun_shelf", shelf(5, 12.0), Gun("pump shotgun, buckshot", 2.6));
    add("shotgun_wall", wall(-16.0, 3.5), Gun("pump shotgun, buckshot", 2.6));
    add("shotgun_till", till(4), Gun("pump shotgun, buckshot", 2.6));
    add("sledge_shelf", shelf(8, 0.0), Tool("sledgehammer", 5));
    add("sledge_wall", wall(-22.0, 1.2), Tool("sledgehammer", 5));
    add("sledge_door", (Vec3::new(-9.2, 1.6, 16.0), Vec3::new(-9.0, 1.2, BACK_WALL)), Tool("sledgehammer", 5));
    add("sledge_counter", (Vec3::new(31.4, 1.6, -26.6), Vec3::new(33.3, 0.7, -27.4)), Tool("sledgehammer", 5));
    add("axe_shelf", shelf(10, 4.0), Tool("huge battleaxe", 5));
    add("axe_wall", wall(-26.0, 1.2), Tool("huge battleaxe", 5));
    add("axe_counter", till(7), Tool("huge battleaxe", 5));
    add("grenade_aisle", far_shelf(6, 10.0), Blast(0.24));
    add("rocket_aisle", (Vec3::new(20.0, 1.62, aisle(9) + 0.3), Vec3::new(11.0, 0.8, aisle(9) - 1.2)), Rocket);
    add("tnt1_aisle", far_shelf(9, 2.0), Blast(1.0));
    add("tnt5_aisle", (Vec3::new(15.0, 1.62, aisle(7) + 0.6), Vec3::new(10.0, 0.6, aisle(7) - 1.2)), Blast(5.0));
    add("grenade_column", column, Blast(0.24));
    add("tnt1_column", column, Blast(1.0));
    add("tnt5_column", (column.0 + Vec3::new(3.0, 0.0, 2.0), column.1), Blast(5.0));
    let at = |(eye, toward): (Vec3, Vec3)| (eye, eye + toward);
    add("rifle_window", at(front(-28.0)), Gun("5.56 rifle", 1.2));
    add("shotgun_window", at(front(-18.0)), Gun("pump shotgun, buckshot", 2.6));
    add("push_front", at(front(-8.0)), Power(PowerMove::TkPush, 1.2));
    add("grenade_front", at(front(4.0)), Blast(0.24));
    add("rocket_front", at(front(16.0)), Rocket);
    add("tnt1_front", at(front(30.0)), Blast(1.0));
    add("tnt5_front", at(front(46.0)), Blast(5.0));
    add("car_front", at(front(62.0)), Car(14.0));
    add("shrine_front", at(front(76.0)), Power(PowerMove::ShrineDismantle, 0.7));
    add("push_shelf", shelf(7, -2.0), Power(PowerMove::TkPush, 1.2));
    add("shrine_shelf", shelf(3, 14.0), Power(PowerMove::ShrineDismantle, 0.7));
    add("tnt1_wall", wall(-32.0, 6.0), Blast(1.0));
    add("tnt5_wall", (Vec3::new(8.0, 1.6, NORTH - 9.0), Vec3::new(4.0, 1.0, NORTH)), Blast(5.0));
    all
}

/// What's awake, by what it's made of and how it came to be there, the most of them first.
fn awake(ctx: &Context) -> String {
    let mut kinds: Vec<(String, usize)> = Vec::new();
    for &body in ctx.world.awake() {
        let Some(object) = ctx.object_of(body).and_then(|id| ctx.objects.get(id)) else { continue };
        let glass = if object.destructible.is_some_and(|d| d.is_glass()) { " glass" } else { "" };
        let joined = if ctx.world.has_joints(body) { " joined" } else { "" };
        let kind = if object.goods.is_some() { "goods".into() } else { format!("{:?}{glass}{joined}{}", object.substance, if object.destructible.is_none() { " unbreakable" } else { "" }) };
        match kinds.iter_mut().find(|known| known.0 == kind) {
            Some(known) => known.1 += 1,
            None => kinds.push((kind, 1)),
        }
    }
    kinds.sort_by_key(|kind| std::cmp::Reverse(kind.1));
    kinds.iter().take(6).map(|(kind, count)| format!("{count} {kind}")).collect::<Vec<_>>().join(", ")
}

impl Smash {
    pub fn new(dir: PathBuf, only: Option<String>) -> Self {
        Self { dir, scenes: Vec::new(), only, which: 0, since: None, taken: 0, given: 0, held: false, spent: 0.0, took: Vec::new(), bodies: 0, answered: None, struck: Instant::now() }
    }

    /// Works the controls for a frame, and says what's to be had from the panel, if anything; none once it's over.
    pub fn play(&mut self, ctx: &mut Context, player: Option<&Player>) -> Option<Vec<Entry>> {
        if self.scenes.is_empty() {
            ctx.world.refresh_rays();
            self.scenes = scenes(ctx);
            if let Some(only) = &self.only {
                self.scenes.retain(|scene| only.split(',').any(|part| scene.name.contains(part)));
            }
        }
        let scene = self.scenes.get(self.which)?;
        let (eye, toward) = (scene.eye, (scene.look - scene.eye).normalize());
        let Some(since) = self.since else {
            self.since = Some(ctx.time);
            let hit = ctx.world.raycast(eye, toward, 60.0);
            println!("{}: {} m off", scene.name, hit.map_or("nothing, 60".into(), |hit| format!("{:.1}", hit.distance)));
            let near = hit.filter(|_| matches!(scene.with, Tool(..))).map_or(eye, |hit| (hit.point - toward.with_y(0.0).normalize() * 1.75).with_y(eye.y));
            crate::look_at(ctx, near, near + toward);
            return Some(vec![if matches!(scene.with, Blast(_) | Car(_)) { Entry::Fly } else { Entry::Body }]);
        };
        // a trolley or a shopper in the way isn't what this is about
        let ahead_of = |ctx: &Context| ctx.world.raycast_filtered(eye, toward, 60.0, |_, b| !b.is_dynamic());
        let now = ctx.time - since - BEGINS;
        let mut wanted = Vec::new();
        if player.is_some() {
            let (eye, ahead) = (ctx.camera.position, ctx.camera.forward());
            let to = (scene.look - eye).normalize();
            let right = (ahead.x * to.z - ahead.z * to.x).atan2(ahead.x * to.x + ahead.z * to.z);
            if now < 0.3 {
                ctx.input.mouse_delta += Vec2::new(right, ahead.y.asin() - to.y.asin()).clamp_length_max(0.09) / 0.0022;
            }
        } else {
            crate::look_at(ctx, eye, scene.look);
        }
        if self.given == 0 && now > -1.3 {
            self.given = 1;
            wanted.extend(match scene.with {
                Gun(name, _) => GUNS.iter().find(|g| g.name == name).map(|g| Entry::Item(ItemKind::Gun(g))),
                Rocket => GADGETS.iter().find(|g| g.name == "rocket launcher").map(|g| Entry::Item(ItemKind::Gun(g))),
                Tool(name, _) => HAND_TOOLS.iter().find(|t| t.name == name).map(|t| Entry::Item(ItemKind::Tool(t))),
                Power(power, _) => Some(Entry::Power(power)),
                Blast(_) | Car(_) => None,
            });
        }
        let down = match scene.with {
            // a pump gun fires once a pull
            Gun(name, held) if name.starts_with("pump") => now > 0.0 && now < held && now % 0.85 < 0.1,
            Gun(_, held) | Power(_, held) => now > 0.0 && now < held,
            Rocket => now > 0.0 && now < 0.1,
            Tool(_, swings) => now > 0.0 && now < BETWEEN_SWINGS * swings as f32 && now % BETWEEN_SWINGS < 0.1,
            Blast(_) | Car(_) => false,
        };
        if down != self.held {
            self.held = down;
            ctx.input.set_button(MouseButton::Left, down);
        }
        if self.given == 2 && self.answered.is_none() && ctx.world.body_count().abs_diff(self.bodies) > 12 {
            self.answered = Some(now);
        }
        if self.given == 1 && now > 0.0 {
            self.given = 2;
            (self.bodies, self.answered, self.struck) = (ctx.world.body_count(), None, Instant::now());
            match (scene.with, ahead_of(ctx)) {
                (Blast(kg), Some(hit)) => ctx.queue_explosion(hit.point + hit.normal * 0.2, kg),
                (Car(speed), Some(hit)) => {
                    let way = -hit.normal.with_y(0.0).normalize_or(-toward);
                    let from = hit.point - way * 7.0;
                    let ground = ctx.world.raycast(from + Vec3::Y * 2.0, Vec3::NEG_Y, 20.0).map_or(from, |hit| hit.point);
                    crash_car(ctx, ground, way.x.atan2(way.z), speed);
                }
                _ => {}
            }
        }
        let spent = std::mem::replace(&mut self.spent, ctx.timings.busy);
        if now > 0.0 {
            self.took.push((ctx.timings.busy - spent) * 1000.0);
        }
        if self.taken < TAKEN.len() && now >= TAKEN[self.taken] {
            self.taken += 1;
            println!("  {now:.2} s: {} awake: {}", ctx.world.awake().len(), awake(ctx));
            ctx.renderer.screenshot(self.dir.join(format!("{}_{}.bmp", scene.name, self.taken)));
        }
        // by the clock, one that brings the game to its knees is given up on
        if now > ENDS || std::env::var_os("GLENGINE_CLOCK").is_some() && now > 0.0 && self.struck.elapsed().as_secs_f32() > GIVES_UP {
            self.took.sort_by(f32::total_cmp);
            let over = |ms: f32| self.took.iter().filter(|&&t| t > ms).count();
            let steps = self.took.len();
            println!("{}: {steps} frames, middle {:.1} ms, {} over 16.7, {} over 33, worst {:.1}; answered in {:.2} s; {} bodies, {} awake", scene.name, self.took[steps / 2], over(16.7), over(33.0), self.took[steps - 1], self.answered.unwrap_or(f32::NAN), ctx.world.body_count(), ctx.world.awake().len());
            self.took.clear();
            (self.which, self.since, self.taken, self.given) = (self.which + 1, None, 0, 0);
            wanted.push(Entry::PowersOff);
        }
        Some(wanted)
    }
}
