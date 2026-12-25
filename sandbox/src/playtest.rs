//! `--play <dir>`: someone played by a script: each weapon held, aimed and swung at a person, with
//! pictures from their eyes and from beside them, and how well they kept hold of it printed. Last, their own
//! view straight ahead, down at their feet and back over each shoulder, to see nothing of their head is drawn.
//! `--play <dir> head` does only that last part.

use crate::CLOTHES;
use glengine::glam::{Vec2, Vec3};
use glengine::*;
use std::path::PathBuf;

const START: Vec3 = Vec3::new(60.0, 0.0, 60.0);
/// Seconds each thing is held for.
const EACH: f32 = 4.0;

pub struct PlayTest {
    dir: PathBuf,
    player: Option<Player>,
    kinds: Vec<ItemKind>,
    at: usize,
    began: f32,
    taken: usize,
    fastest: f32,
    target: usize,
    /// The car they end up hotwiring, when they sat down in it and what's been done.
    car: Option<(usize, f32)>,
    done: usize,
    /// Who's turning their head, and which of `VIEWS` they're on and for how many frames they've been there.
    looking: Option<(Player, usize, usize)>,
    head_only: bool,
}

/// Where the head is turned for each picture: yaw and pitch in radians, from straight ahead.
const VIEWS: [(&str, f32, f32); 7] = [
    ("ahead", 0.0, 0.0),
    ("down", 0.0, -1.45),
    ("right", -2.1, 0.0),
    ("left", 2.1, 0.0),
    ("up", 0.0, 1.3),
    // down and round, with a shoulder and the neck in the frame
    ("shoulder_right", -0.7, -1.2),
    ("shoulder_left", 0.7, -1.2),
];

impl PlayTest {
    pub fn new(dir: PathBuf, head_only: bool) -> PlayTest {
        let gun = |name: &str| ItemKind::Gun(GUNS.iter().find(|g| g.name.contains(name)).unwrap_or(&GUNS[0]));
        let tool = |name: &str| ItemKind::Tool(HAND_TOOLS.iter().find(|t| t.name.contains(name)).unwrap_or(&HAND_TOOLS[0]));
        let kinds = vec![gun("9 mm pistol"), gun("5.56"), gun(".50"), tool("arming"), tool("longsword"), tool("battleaxe"), tool("sledge")];
        PlayTest { dir, player: None, kinds, at: 0, began: 0.0, taken: 0, fastest: 0.0, target: 0, car: None, done: 0, looking: None, head_only }
    }

    /// Into a locked car through its window, hotwired and driven off. Returns whether that's finished.
    fn motor(&mut self, ctx: &mut Context, dt: f32) -> bool {
        let at = START + Vec3::new(0.0, 0.0, -30.0);
        let (car, sat) = *self.car.get_or_insert_with(|| (spawn_car(ctx, at, 0.0, 0.0), 0.0));
        if sat == 0.0 {
            if self.done == 0 {
                self.player = Some(Player::spawn(ctx, at + Vec3::new(-1.7, 0.0, 0.3), -0.5 * std::f32::consts::PI));
                let shut = !use_door(ctx, car, 0);
                println!("the locked door stayed shut: {shut}");
                let window = ctx.cars[car].parts.iter().find(|p| p.name == "right front window").map(|p| p.object);
                if let Some(window) = window {
                    ctx.damage(window, at + Vec3::new(-0.75, 1.15, 0.3), Vec3::X, 60.0);
                }
                self.began = ctx.time;
            }
            self.done += 1;
            let t = ctx.time - self.began;
            if self.done == 30 {
                println!("reached in and opened it: {}", use_door(ctx, car, 0));
            }
            if let Some(player) = &mut self.player {
                player.update(ctx, Intent::default(), dt);
                if t > 1.8 && self.done < 10_000 {
                    self.done = 10_000;
                    crate::look_at(ctx, at + Vec3::new(-3.2, 1.6, 2.6), at + Vec3::Y * 0.7);
                    ctx.renderer.screenshot(self.dir.join("play_car_door.bmp"));
                } else if t > 2.2 {
                    player.get_in(ctx, car);
                    self.car = Some((car, ctx.time));
                    self.done = 10_000;
                }
            }
            return false;
        }
        let t = ctx.time - sat;
        let ignition = &mut ctx.cars[car].ignition;
        let wire = |lead: Lead| ignition.wires.iter().position(|w| w.lead == lead).unwrap_or(0);
        let [battery, feed, starter] = [Lead::Battery, Lead::Ignition, Lead::Starter].map(wire);
        if t < 2.0 {
            ignition.heave(dt);
        }
        if t > 1.0 && ignition.joined.is_empty() {
            (ignition.cowl_off, ignition.bared) = (true, true);
            ignition.twist(battery, feed);
        }
        ignition.touching = (t > 2.0 && t < 4.5 && !ignition.running).then_some((battery, starter));
        let running = ignition.running;
        let walk = if running && t > 3.0 { Vec2::new(if t > 6.0 { 0.5 } else { 0.0 }, 1.0) } else { Vec2::ZERO };
        let Some(player) = &mut self.player else { return true };
        player.update(ctx, Intent { walk, ..Default::default() }, dt);
        for (k, moment) in [1.6, 5.0, 8.0].into_iter().enumerate() {
            if t > moment && self.done == 10_000 + 2 * k {
                ctx.renderer.screenshot(self.dir.join(format!("play_car_{k}_eyes.bmp")));
                self.done += 1;
            } else if t > moment && self.done == 10_001 + 2 * k {
                let (here, _) = ctx.cars[car].place(ctx, Vec3::Y * 0.6).unwrap_or_default();
                crate::look_at(ctx, here + Vec3::new(-3.4, 1.3, 2.4), here);
                ctx.renderer.screenshot(self.dir.join(format!("play_car_{k}_side.bmp")));
                println!("car at {t:.1} s: running {running}, {:.1} m from where it stood; driver hurt: {:?}", here.distance(at), ctx.humans[player.human].injury_report());
                self.done += 1;
            }
        }
        t > 9.0
    }

    /// Turns the head to each of `VIEWS` as fast as a mouse can, with a picture of each. Returns whether it's finished.
    fn head(&mut self, ctx: &mut Context, dt: f32) -> bool {
        let spot = Vec3::new(0.0, 0.0, 0.0);
        if self.looking.is_none() {
            // on ground of its own, with nothing else about
            ctx.clear();
            ctx.lights.clear();
            ctx.spawn(glengine::physics::Body::new_static(glengine::physics::Shape::Plane), glengine::render::Material::CONCRETE);
            let player = Player::spawn(ctx, spot, 0.0);
            dress(ctx, player.human, &CLOTHES);
            let other = spawn_human(ctx, spot + Vec3::new(1.2, 0.0, -3.0), 0.5, 1.75, 75.0);
            dress(ctx, other, &CLOTHES);
            self.looking = Some((player, 0, 0));
        }
        let (player, view, frames) = self.looking.as_mut().unwrap();
        let Some(&(name, yaw, pitch)) = VIEWS.get(*view) else {
            // then from beside them: the head is hidden from the camera's pass wherever it's put, so this shows what's left
            player.update(ctx, Intent::default(), dt);
            *frames += 1;
            if *frames == 6 {
                crate::look_at(ctx, spot + Vec3::new(1.6, 1.9, 0.7), spot + Vec3::Y * 1.5);
                ctx.renderer.screenshot(self.dir.join("play_head_beside.bmp"));
            }
            return *frames > 8;
        };
        let way = player.look();
        let (now_yaw, now_pitch) = ((-way.x).atan2(-way.z), way.y.asin());
        let turn = |wanted: f32, now: f32| ((wanted - now + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI).clamp(-0.45, 0.45);
        let (dyaw, dpitch) = (turn(yaw, now_yaw), turn(pitch, now_pitch));
        // a positive yaw is to the left
        player.update(ctx, Intent { mouse: Vec2::new(-dyaw, dpitch), ..Default::default() }, dt);
        *frames = if dyaw.abs() < 0.01 && dpitch.abs() < 0.01 { *frames + 1 } else { 0 };
        if *frames == 20 {
            ctx.renderer.screenshot(self.dir.join(format!("play_head_{name}.bmp")));
            println!("head {name}: yaw {:.2} pitch {:.2}, eyes {:.2} m up", now_yaw, now_pitch, ctx.camera.position.y - spot.y);
            *view += 1;
            *frames = if *view == VIEWS.len() { 1 } else { 0 };
        }
        false
    }

    pub fn update(&mut self, ctx: &mut Context, dt: f32) -> bool {
        if self.head_only {
            return !self.head(ctx, dt);
        }
        if self.player.is_none() || self.at >= self.kinds.len() || ctx.time > self.began + EACH {
            if self.player.is_some() && self.at < self.kinds.len() {
                self.at += 1;
            }
            let Some(&kind) = self.kinds.get(self.at) else {
                if !self.motor(ctx, dt) {
                    return true;
                }
                if !self.head(ctx, dt) {
                    return true;
                }
                // last of all the panel, with a frame for it to be drawn in
                if self.taken < 20 {
                    self.taken = 20;
                }
                crate::panel::draw(ctx, true, true, false, None);
                self.taken += 1;
                if self.taken == 22 {
                    ctx.renderer.screenshot(self.dir.join("play_panel.bmp"));
                }
                return self.taken < 24;
            };
            let spot = START + Vec3::X * 8.0 * self.at as f32;
            let mut player = Player::spawn(ctx, spot, 0.0);
            let item = spawn_item(ctx, kind, spot + Vec3::new(0.0, 1.2, -0.5), glam::Quat::IDENTITY);
            player.take(ctx, item);
            self.target = spawn_human(ctx, spot + Vec3::NEG_Z * if matches!(kind, ItemKind::Gun(_)) { 5.0 } else { 1.15 }, 0.0, 1.75, 75.0);
            dress(ctx, self.target, &CLOTHES);
            (self.player, self.began, self.taken, self.fastest) = (Some(player), ctx.time, 0, 0.0);
        }
        let player = self.player.as_mut().unwrap();
        let t = ctx.time - self.began;
        let gun = matches!(self.kinds[self.at], ItemKind::Gun(_));
        // wound up to the right for a second, then across as fast as a hand moves a mouse
        let mouse = match t {
            t if gun || t < 1.2 => Vec2::ZERO,
            t if t < 2.0 => Vec2::new(1.3, 0.35) * dt / 0.8,
            t if t < 2.3 => Vec2::new(-2.6, -0.5) * dt / 0.3,
            _ => Vec2::ZERO,
        };
        let shots = gun && t > 2.0 && (t - 2.0) % 0.8 < dt;
        let intent = Intent { mouse, swing: !gun && (1.2..2.9).contains(&t), aim: gun && t > 1.0, pulled: shots, trigger: shots, ..Default::default() };
        player.update(ctx, intent, dt);

        let Some(item) = player.held else {
            if t > 0.2 && self.taken < 9 {
                println!("{}: let go of after {t:.1} s", self.kinds[self.at].name());
                self.taken = 9;
            }
            return true;
        };
        let body = ctx.objects.get(item.object).and_then(|o| o.body).and_then(|b| ctx.world.body(b));
        let Some((tip, way, speed)) = body.map(|b| (b.to_world(item.tip), b.rotation * Vec3::Z, (b.linear_velocity + b.angular_velocity.cross(b.rotation * item.tip)).length())) else { return true };
        self.fastest = self.fastest.max(speed);
        let person = ctx.camera.position;
        const MOMENTS: [f32; 4] = [1.0, 1.95, 2.3, 3.55];
        if self.taken / 2 < MOMENTS.len() && t > MOMENTS[self.taken / 2] {
            // from their eyes, then from beside them, with a frame to move the camera in between
            if self.taken.is_multiple_of(2) {
                ctx.renderer.screenshot(self.dir.join(format!("play_{}_{}_eyes.bmp", self.at, self.taken / 2)));
            } else {
                crate::look_at(ctx, person + Vec3::new(1.9, 0.2, 0.6), person + Vec3::new(0.0, -0.5, -0.4));
                ctx.renderer.screenshot(self.dir.join(format!("play_{}_{}_side.bmp", self.at, self.taken / 2)));
                println!("{} at {t:.1} s: tip {:.2} m up, {:.2} m ahead, {:.2} m right, points {way:.2}, eyes {:.2} m up", item.kind.name(), tip.y, person.z - tip.z, tip.x - person.x, person.y);
            }
            self.taken += 1;
        }
        if t + dt > EACH {
            println!("  fastest {:.1} m/s; the one in front: {}", self.fastest, ctx.humans[self.target].injury_report().join(", "));
        }
        true
    }
}
