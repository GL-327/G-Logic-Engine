//! `--feel <dir> [name part]`: how it feels to be someone in the shop, as numbers. The game's own controls are worked by a script nobody
//! sees, one step a frame, through one stretch after another: starting and stopping, turning, along a shelf, into a trolley and into
//! people, up steps, and a minute of rushing about. Each prints what it came to, and `<dir>/feel.csv` has every frame.

use crate::panel::Entry;
use crate::shop::plan::long_run_z;
use crate::shop::trolley::Trolley;
use glengine::glam::{Quat, Vec2, Vec3};
use glengine::physics::{Body, BodyKind, Rng, Shape};
use glengine::render::Material;
use glengine::*;
use std::fmt::Write;
use std::ops::Range;
use std::path::PathBuf;
use KeyCode::{KeyA, KeyC, KeyD, KeyS, KeyW, KeyZ, ShiftLeft};

const HZ: f32 = 60.0;
/// They're stood there this long before the first key, s.
const SETTLE: f32 = 1.0;

/// On a bare deck over the roof, for what's measured on open ground: wherever that was found in the mall, something was built there
/// sooner or later, and somebody walking into a wall comes out very steady.
const OPEN: Vec3 = Vec3::new(0.0, 40.0, 0.0);

fn deck(ctx: &mut Context) {
    let half = Vec3::new(45.0, 0.25, 30.0);
    ctx.spawn(Body::new_static(Shape::cuboid(half)).with_position(OPEN - Vec3::new(15.0, half.y, 0.0)), Material::CONCRETE);
}

/// One stretch: where they stand and face (degrees round from north, to the left), what's put there first, which keys are down from
/// when to when, how the view's turned (degrees to the right, from when to when), and how long it all lasts.
struct Stretch {
    name: &'static str,
    at: Vec3,
    facing: f32,
    set: fn(&mut Context, Vec3),
    keys: &'static [(f32, f32, KeyCode)],
    looks: &'static [(f32, f32, f32)],
    lasts: f32,
}

fn nothing(_: &mut Context, _: Vec3) {}

fn a_trolley(ctx: &mut Context, at: Vec3) {
    // left across the way, as they are
    Trolley::new(ctx, at + Vec3::new(-2.2, 0.0, 0.0), 0.4, 2).let_go(ctx);
}

fn someone(ctx: &mut Context, at: Vec3) {
    for (k, off) in [Vec3::new(-2.2, 0.0, 0.1), Vec3::new(-4.6, 0.0, -0.25)].into_iter().enumerate() {
        let who = Person { clothes: crate::CLOTHES.to_vec(), ..Person::new(Build::FIT_MAN, 1.78, 9 + k as u64) };
        ctx.spawn_puppet(who, at + off, 0.6);
    }
}

fn steps(ctx: &mut Context, at: Vec3) {
    // a kerb, then three steps of the car park's stairs up to a landing
    let mut block = |from: f32, to: f32, high: f32| {
        let half = Vec3::new(0.5 * (to - from), 0.5 * high, 1.0);
        ctx.spawn(Body::new_static(Shape::cuboid(half)).with_position(at + Vec3::new(-0.5 * (from + to), 0.5 * high, 0.0)), Material::CONCRETE);
    };
    block(2.0, 3.6, 0.14);
    for k in 0..4 {
        block(5.0 + 0.28 * k as f32, if k == 3 { 8.5 } else { 5.28 + 0.28 * k as f32 }, 0.18 * (k + 1) as f32);
    }
}

fn stretches() -> Vec<Stretch> {
    let shelf = |off: f32| Vec3::new(19.0, 0.0, long_run_z(8) + 0.55 + off);
    vec![
        Stretch { name: "walk", at: OPEN, facing: 90.0, set: nothing, keys: &[(0.0, 2.0, KeyW)], looks: &[], lasts: 4.0 },
        Stretch { name: "run", at: OPEN, facing: 90.0, set: nothing, keys: &[(0.0, 2.0, KeyW), (0.0, 2.0, ShiftLeft)], looks: &[], lasts: 4.5 },
        Stretch { name: "sideways", at: OPEN, facing: 0.0, set: nothing, keys: &[(0.0, 1.5, KeyA), (1.5, 3.0, KeyD)], looks: &[], lasts: 4.5 },
        Stretch { name: "backwards", at: OPEN, facing: 0.0, set: nothing, keys: &[(0.0, 1.5, KeyS)], looks: &[], lasts: 3.0 },
        Stretch { name: "turn", at: OPEN, facing: 90.0, set: nothing, keys: &[], looks: &[(0.0, 0.15, 90.0), (2.0, 2.15, -170.0)], lasts: 4.0 },
        Stretch { name: "turn walking", at: OPEN, facing: 90.0, set: nothing, keys: &[(0.0, 3.0, KeyW)], looks: &[(1.5, 1.65, 90.0)], lasts: 3.0 },
        Stretch { name: "turn running", at: OPEN, facing: 90.0, set: nothing, keys: &[(0.0, 3.0, KeyW), (0.0, 3.0, ShiftLeft)], looks: &[(1.5, 1.65, 120.0)], lasts: 3.0 },
        Stretch { name: "crouch", at: OPEN, facing: 90.0, set: nothing, keys: &[(0.0, 1.5, KeyC)], looks: &[], lasts: 3.0 },
        Stretch { name: "jump", at: OPEN, facing: 90.0, set: nothing, keys: &[(0.0, 0.1, KeyZ)], looks: &[], lasts: 2.0 },
        Stretch { name: "jump running", at: OPEN, facing: 90.0, set: nothing, keys: &[(0.0, 2.6, KeyW), (0.0, 2.6, ShiftLeft), (1.0, 1.1, KeyZ)], looks: &[], lasts: 3.5 },
        Stretch { name: "along a shelf, 12 degrees into it", at: shelf(0.4), facing: 78.0, set: nothing, keys: &[(0.0, 4.0, KeyW)], looks: &[], lasts: 4.0 },
        Stretch { name: "along a shelf, 35 degrees into it", at: shelf(0.4), facing: 55.0, set: nothing, keys: &[(0.0, 4.0, KeyW)], looks: &[], lasts: 4.0 },
        Stretch { name: "running along a shelf, 12 degrees into it", at: shelf(0.4), facing: 78.0, set: nothing, keys: &[(0.0, 3.0, KeyW), (0.0, 3.0, ShiftLeft)], looks: &[], lasts: 3.0 },
        Stretch { name: "sideways along a shelf, facing it", at: shelf(0.45), facing: 0.0, set: nothing, keys: &[(0.0, 4.0, KeyA), (0.0, 4.0, KeyW)], looks: &[], lasts: 4.0 },
        Stretch { name: "at a trolley", at: OPEN, facing: 90.0, set: a_trolley, keys: &[(0.0, 4.0, KeyW)], looks: &[], lasts: 4.0 },
        Stretch { name: "running at a trolley", at: OPEN, facing: 90.0, set: a_trolley, keys: &[(0.0, 2.0, KeyW), (0.0, 2.0, ShiftLeft)], looks: &[], lasts: 4.0 },
        Stretch { name: "through people", at: OPEN, facing: 90.0, set: someone, keys: &[(0.0, 5.0, KeyW)], looks: &[], lasts: 5.0 },
        Stretch { name: "running through people", at: OPEN, facing: 90.0, set: someone, keys: &[(0.0, 2.0, KeyW), (0.0, 2.0, ShiftLeft)], looks: &[], lasts: 4.0 },
        Stretch { name: "up steps", at: OPEN, facing: 90.0, set: steps, keys: &[(0.0, 5.0, KeyW)], looks: &[], lasts: 5.0 },
        Stretch { name: "running up steps", at: OPEN, facing: 90.0, set: steps, keys: &[(0.0, 2.5, KeyW), (0.0, 2.5, ShiftLeft)], looks: &[], lasts: 3.5 },
        Stretch { name: "about the shop", at: Vec3::new(23.6, 0.0, -8.5), facing: 90.0, set: nothing, keys: &[], looks: &[], lasts: 60.0 },
    ]
}

/// Round the aisles, cutting corners close, there and back, for the last of them.
const ROUND: [Vec2; 13] = [
    Vec2::new(21.9, -5.1),
    Vec2::new(-5.9, -5.1),
    Vec2::new(-7.0, -8.5),
    Vec2::new(-5.9, -12.0),
    Vec2::new(21.9, -12.0),
    Vec2::new(22.3, -15.4),
    Vec2::new(-5.9, -15.4),
    Vec2::new(-7.0, -8.5),
    Vec2::new(21.9, -8.5),
    Vec2::new(24.4, -12.0),
    Vec2::new(33.5, -12.6),
    Vec2::new(26.6, -12.0),
    Vec2::new(24.4, -5.6),
];

#[derive(Clone, Copy, Default)]
struct Sample {
    at: Vec3,
    velocity: Vec3,
    /// Which way the hips face, level.
    hips: Vec3,
    head: Vec3,
    eye: Vec3,
    ahead: Vec3,
    /// Off their feet.
    down: bool,
    /// How many hands and forearms are in the picture.
    seen: u32,
    /// The left hand and the right, from the hips and as they face.
    hands: [Vec3; 2],
}

pub struct Feel {
    dir: PathBuf,
    stretches: Vec<Stretch>,
    which: usize,
    frame: usize,
    samples: Vec<Sample>,
    held: Vec<KeyCode>,
    rng: Rng,
    heading: usize,
    decked: bool,
    out: String,
    csv: String,
}

fn segment(ctx: &Context, human: usize, segment: usize) -> Option<&Body> {
    ctx.world.body(ctx.objects.get(*ctx.humans[human].parts.get(segment)?)?.body?)
}

fn level(v: Vec3) -> Vec3 {
    v.with_y(0.0)
}

impl Feel {
    /// `only` keeps to the stretches with that in their names.
    pub fn new(dir: PathBuf, only: Option<String>) -> Feel {
        let only = only.unwrap_or_default();
        std::fs::create_dir_all(&dir).expect("cannot make the folder for feel.csv");
        let stretches = stretches().into_iter().filter(|s| s.name.contains(&only)).collect();
        Feel { dir, stretches, which: 0, frame: 0, samples: Vec::new(), held: Vec::new(), rng: Rng::new(5), heading: 0, decked: false, out: String::new(), csv: "stretch,frame,x,y,z,vx,vy,vz,eye x,eye y,eye z,head y,down,seen\n".into() }
    }

    fn hold(&mut self, ctx: &mut Context, keys: Vec<KeyCode>) {
        for &key in self.held.iter().filter(|k| !keys.contains(k)) {
            ctx.input.set_key(key, false);
        }
        keys.iter().for_each(|&key| ctx.input.set_key(key, true));
        self.held = keys;
    }

    /// Works the controls for a frame, and says what's to be had from the panel; none once it's over.
    pub fn play(&mut self, ctx: &mut Context, player: Option<usize>) -> Option<Vec<Entry>> {
        let settle = (SETTLE * HZ) as usize;
        if self.frame > 1 {
            if let Some(human) = player {
                self.samples.push(take(ctx, human));
            }
        }
        let Some(stretch) = self.stretches.get(self.which) else {
            println!("{}", self.out);
            std::fs::write(self.dir.join("feel.csv"), &self.csv).expect("cannot write feel.csv");
            return None;
        };
        let (at, lasts) = (stretch.at, stretch.lasts);
        let frame = self.frame;
        self.frame += 1;
        if frame == 0 {
            // a body of their own to begin with, whatever became of the last
            if let Some(human) = player {
                retire(ctx, human);
            }
            if at == OPEN && !std::mem::replace(&mut self.decked, true) {
                deck(ctx);
                // it's only there to be stood on once the world's gone on a moment
                ctx.step_physics(1e-3);
            }
            clear(ctx, at);
            (stretch.set)(ctx, at);
            ctx.camera.yaw = stretch.facing.to_radians();
            ctx.camera.pitch = 0.0;
            ctx.camera.position = at + Vec3::Y * 1.7 - level(ctx.camera.forward()) * 0.5;
            return Some(vec![Entry::Body]);
        }
        if !stretch.name.contains("people") && !stretch.name.contains("trolley") && lasts < 30.0 {
            clear(ctx, at);
        }
        let now = (frame as f32 - settle as f32) / HZ;
        // a look at each of them on the way, and at the last of them every five seconds
        if now > 0.0 && (frame - settle) % 300 == 60 {
            let name = stretch.name.replace([' ', ','], "_");
            ctx.renderer.screenshot(self.dir.join(format!("{:02}_{name}_{:02}.bmp", self.which, now as u32)));
        }
        if now >= lasts {
            self.finish();
            self.hold(ctx, Vec::new());
            (self.which, self.frame) = (self.which + 1, 0);
            self.samples.clear();
            return Some(Vec::new());
        }
        if lasts >= 30.0 {
            self.rush(ctx, now);
        } else if now >= 0.0 {
            let keys = stretch.keys.iter().filter(|k| now >= k.0 && now < k.1).map(|k| k.2).collect();
            for &(from, to, degrees) in stretch.looks.iter().filter(|l| now >= l.0 && now < l.1) {
                ctx.input.mouse_delta.x += degrees.to_radians() / ((to - from) * HZ).round() / 0.0022;
            }
            self.hold(ctx, keys);
        }
        Some(Vec::new())
    }

    /// Hurries from one corner of the round to the next as somebody at the keys would, running mostly, looking about, going
    /// sideways round things and stopping short.
    fn rush(&mut self, ctx: &mut Context, now: f32) {
        if now < 0.0 {
            return;
        }
        let eye = ctx.camera.position;
        let mut to = ROUND[self.heading % ROUND.len()] - Vec2::new(eye.x, eye.z);
        if to.length() < 0.9 {
            self.heading += 1;
            to = ROUND[self.heading % ROUND.len()] - Vec2::new(eye.x, eye.z);
        }
        let ahead = ctx.camera.forward();
        let right = (ahead.x * to.y - ahead.z * to.x).atan2(ahead.x * to.x + ahead.z * to.y);
        let beat = (now * 0.8) as u32;
        // now and then they look round at a shelf as they go, or turn right about and back
        let glance = match beat % 11 {
            4 => 0.9,
            8 => -1.3,
            _ => 0.0,
        };
        let turn = right + glance;
        ctx.input.mouse_delta.x += turn.clamp(-0.16, 0.16) / 0.0022 + self.rng.range(-2.0, 2.0);
        let mut keys = Vec::new();
        // the keys that go most nearly where they're going, whichever way they face
        if right.cos() > 0.4 {
            keys.push(KeyW);
        } else if right.cos() < -0.4 {
            keys.push(KeyS);
        }
        if right.sin().abs() > 0.55 {
            keys.push(if right > 0.0 { KeyD } else { KeyA });
        }
        if beat % 5 != 3 {
            keys.push(ShiftLeft);
        }
        if beat % 13 == 12 {
            keys.clear();
        }
        self.hold(ctx, keys);
    }

    fn finish(&mut self) {
        let stretch = &self.stretches[self.which];
        // the first sample is of the frame after they were put there
        let begun = (SETTLE * HZ) as usize - 1;
        let samples = &self.samples[..];
        for (k, s) in samples.iter().enumerate() {
            let _ = writeln!(self.csv, "{},{},{:.4},{:.4},{:.4},{:.3},{:.3},{:.3},{:.4},{:.4},{:.4},{:.4},{},{}", stretch.name, k as i32 - begun as i32, s.at.x, s.at.y, s.at.z, s.velocity.x, s.velocity.y, s.velocity.z, s.eye.x, s.eye.y, s.eye.z, s.head.y, s.down as u8, s.seen);
        }
        let frame = |t: f32| (begun + (t * HZ) as usize).min(samples.len());
        let going = |s: &Sample| level(s.velocity).length();
        // stopped is when the picture is
        let stops = |from: f32| (frame(from)..samples.len().saturating_sub(12)).find(|&k| samples[k..k + 12].windows(2).all(|w| level(w[1].eye - w[0].eye).length() * HZ < 0.15)).map(|k| (k - frame(from)) as f32 / HZ);
        let mean = |range: Range<usize>, f: &dyn Fn(&Sample) -> f32| samples[range.clone()].iter().map(f).sum::<f32>() / range.len().max(1) as f32;
        let spread = |range: Range<usize>, f: &dyn Fn(&Sample) -> f32| {
            let (low, high) = samples[range].iter().map(f).fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)));
            high - low
        };
        let after = |from: f32, ok: &dyn Fn(&Sample) -> bool| (frame(from)..samples.len()).find(|&k| ok(&samples[k])).map(|k| (k - frame(from)) as f32 / HZ);
        let stays = |from: f32, ok: &dyn Fn(&Sample) -> bool| (frame(from)..samples.len().saturating_sub(12)).find(|&k| samples[k..k + 12].iter().all(ok)).map(|k| (k - frame(from)) as f32 / HZ);
        let said = |t: Option<f32>| t.map_or("never".into(), |t| format!("{t:.2} s"));
        let mut rows: Vec<String> = Vec::new();
        let mut row = |what: &str, value: String| rows.push(format!("  {what}: {value}"));
        // the eye's own shaking: how fast its speed changes from one frame to the next, m/s²
        let shaken = |range: Range<usize>| {
            let eyes: Vec<Vec3> = samples[range].iter().map(|s| s.eye).collect();
            let jolts: Vec<f32> = eyes.windows(3).map(|w| ((w[2] - w[1] * 2.0 + w[0]) * HZ * HZ).length_squared()).collect();
            (jolts.iter().sum::<f32>() / jolts.len().max(1) as f32).sqrt()
        };
        match stretch.name {
            "walk" | "run" => {
                let steady = frame(1.2)..frame(2.0);
                let full = mean(steady.clone(), &going);
                row("speed", format!("{full:.2} m/s, {:.2} between its fastest and slowest", spread(steady.clone(), &going)));
                row("key to 90% of it", said(after(0.0, &|s| going(s) > 0.9 * full)));
                row("let go to under 0.15 m/s", said(stops(2.0)));
                let stopped = samples[frame(2.0) - 1].at;
                row("and how far on", format!("{:.2} m", level(samples[samples.len() - 1].at - stopped).length()));
                row("eye up and down", format!("{:.1} cm", 100.0 * spread(steady.clone(), &|s| s.eye.y)));
                let across = Vec3::Z;
                row("eye side to side", format!("{:.1} cm", 100.0 * spread(steady.clone(), &|s| s.eye.dot(across))));
                row("eye shaken", format!("{:.1} m/s²", shaken(steady.clone())));
                row("hands in the picture", format!("{:.0}% of it", 100.0 * mean(steady, &|s| s.seen.min(1) as f32)));
                let still = 0..begun;
                let wander: f32 = samples[still.clone()].windows(2).map(|w| w[0].hands[1].distance(w[1].hands[1])).sum::<f32>() / SETTLE;
                row("a hand's wandering, stood", format!("{:.1} cm/s", wander * 100.0));
            }
            "sideways" => {
                let full = mean(frame(1.0)..frame(1.5), &going);
                row("speed", format!("{full:.2} m/s"));
                row("key to 90% of it", said(after(0.0, &|s| going(s) > 0.9 * full)));
                row("other key to as fast the other way", said(after(1.5, &|s| s.velocity.x > 0.9 * full)));
                row("off the line it should keep", format!("{:.2} m", spread(frame(0.0)..frame(3.0), &|s| s.at.z)));
                row("let go to under 0.15 m/s", said(stops(3.0)));
            }
            "backwards" => {
                row("speed", format!("{:.2} m/s", mean(frame(1.0)..frame(1.5), &going)));
                row("let go to under 0.15 m/s", said(stops(1.5)));
            }
            "turn" => {
                let round = |s: &Sample| s.hips.angle_between(level(s.ahead)).to_degrees() < 12.0;
                row("a quarter turn, view to hips within 12 degrees", said(stays(0.0, &round)));
                row("nearly about, the same", said(stays(2.0, &round)));
                row("carried off the spot", format!("{:.2} m", level(samples[samples.len() - 1].at - samples[frame(0.0)].at).length()));
            }
            "turn walking" | "turn running" => {
                let along = |s: &Sample| going(s) > 0.7 && level(s.velocity).angle_between(level(s.ahead)).to_degrees() < 10.0;
                row("view to going that way within 10 degrees", said(stays(1.65, &along)));
                row("slowest in the turn", format!("{:.2} m/s", samples[frame(1.5)..frame(2.6)].iter().map(going).fold(f32::MAX, f32::min)));
            }
            "crouch" => {
                let (up, low) = (samples[begun - 1].eye.y, samples[frame(1.45)].eye.y);
                row("how far down", format!("{:.2} m", up - low));
                row("key to 90% of the way", said(after(0.0, &|s| s.eye.y < low + 0.1 * (up - low))));
                row("let go to 90% of the way up", said(after(1.5, &|s| s.eye.y > up - 0.1 * (up - low))));
            }
            "jump" | "jump running" => {
                let from = if stretch.name == "jump" { 0.0 } else { 1.0 };
                let hips = samples[frame(from) - 2].at.y;
                row("key to rising at 1 m/s", said(after(from, &|s| s.velocity.y > 1.0)));
                row("how high", format!("{:.2} m", samples[frame(from)..].iter().map(|s| s.at.y).fold(0.0, f32::max) - hips));
                row("back on their feet and steady", said(stays(from + 0.5, &|s| (s.at.y - hips).abs() < 0.06 && s.velocity.y.abs() < 0.2)));
            }
            "about the shop" => {
                let long: f32 = samples[begun..].windows(2).map(|w| level(w[1].at - w[0].at).length()).sum();
                row("went", format!("{long:.0} m"));
                row("slower than 0.4 m/s", format!("{:.0}% of the time", 100.0 * mean(begun..samples.len(), &|s| (going(s) < 0.4) as u8 as f32)));
                row("eye shaken", format!("{:.1} m/s²", shaken(begun..samples.len())));
                row("hands in the picture", format!("{:.0}% of the time", 100.0 * mean(begun..samples.len(), &|s| s.seen.min(1) as f32)));
            }
            _ => {
                let from = samples[frame(0.3)].at;
                let ends = stretch.keys.iter().map(|k| k.1).fold(0.0, f32::max);
                let to = samples[frame(ends) - 1].at;
                row("got", format!("{:.2} m along in {:.1} s", (from.x - to.x).abs(), ends - 0.3));
                row("slower than 0.4 m/s", format!("{:.0}% of it", 100.0 * mean(frame(0.3)..frame(ends), &|s| (going(s) < 0.4) as u8 as f32)));
                row("eye shaken", format!("{:.1} m/s²", shaken(frame(0.3)..frame(ends))));
            }
        }
        let falls = samples.windows(2).filter(|w| w[1].down && !w[0].down).count();
        let floored = samples.iter().filter(|s| s.down).count() as f32 / HZ;
        if falls > 0 || stretch.lasts >= 30.0 {
            row("FALLS", format!("{falls}, {floored:.1} s on the floor"));
        }
        let _ = writeln!(self.out, "{}", stretch.name);
        rows.iter().for_each(|r| self.out.push_str(&format!("{r}\n")));
    }
}

/// Takes whoever's about, and the trolleys they've left, out of the way of a stretch.
pub fn clear(ctx: &mut Context, at: Vec3) {
    let near = |p: Vec3| (p.x < at.x + 3.0 && p.x > at.x - 26.0) && (p.z - at.z).abs() < 2.6;
    let people: Vec<PuppetId> = ctx.puppets().filter(|(_, p)| near(p.at())).map(|(id, _)| id).collect();
    people.into_iter().for_each(|id| ctx.remove_puppet(id));
    let wheeled: Vec<ObjectId> = ctx.world.bodies().filter(|(_, b)| b.kind == BodyKind::Kinematic && near(b.position) && b.position.y < 0.3).filter_map(|(h, _)| ctx.object_of(h)).collect();
    wheeled.into_iter().for_each(|id| ctx.despawn(id));
}

fn take(ctx: &Context, human: usize) -> Sample {
    let at = |k| segment(ctx, human, k).map_or(Vec3::ZERO, |b| b.position);
    let Some(hips) = segment(ctx, human, 0) else { return Sample::default() };
    let camera = &ctx.camera;
    let up = (camera.fov_y * 0.5).tan();
    let seen = |p: Vec3| {
        let to = p - camera.position;
        let deep = to.dot(camera.forward());
        let (across, high) = (to.dot(camera.right()), to.dot(camera.right().cross(camera.forward())));
        deep > 0.05 && across.abs() < deep * up * 16.0 / 9.0 && high.abs() < deep * up
    };
    let facing = Quat::from_rotation_y({ let f = hips.rotation * Vec3::Z; f.x.atan2(f.z) });
    Sample {
        at: hips.position,
        velocity: hips.linear_velocity,
        hips: level(hips.rotation * Vec3::Z),
        head: at(3),
        eye: camera.position,
        ahead: camera.forward(),
        down: ctx.humans[human].limp || ctx.humans[human].mind.stance == Stance::Down,
        seen: [8, 9, 14, 15].into_iter().filter(|&k| seen(at(k))).count() as u32,
        hands: [9, 15].map(|k| facing.inverse() * (at(k) - hips.position)),
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::shop;

    /// Plays somebody in the shop as it's open, from `at` and by the game's own controls, which `work` has its hands on.
    fn played(at: Vec3, facing: f32, seconds: f32, mut work: impl FnMut(&mut Context, f32)) -> Vec<Sample> {
        let mut samples: Vec<Sample> = Vec::new();
        Context::with_hidden(|ctx| {
            let mut shop = shop::build(ctx);
            ctx.pretend_grabbed();
            let mut player = Player::spawn_as(ctx, at, facing.to_radians(), 1.78, 80.0, Build::FIT_MAN);
            dress(ctx, player.human, &crate::CLOTHES);
            player.train(ctx);
            let (mut chase, mut powers) = (false, Powers::new());
            let dt = 1.0 / HZ;
            for k in 0..(seconds * HZ) as usize {
                ctx.input.mouse_delta = Vec2::ZERO;
                work(ctx, k as f32 / HZ);
                shop.update(ctx, dt, Some(player.human));
                crate::work_controls(ctx, &mut player, dt, &mut chase, false, &mut powers);
                ctx.step_physics(dt);
                ctx.time += dt;
                let sample = take(ctx, player.human);
                if sample.down && samples.last().is_some_and(|s| !s.down) {
                    let who = &ctx.humans[player.human];
                    println!("down at {:.2} s, {}: pain {:.2}, last hurt {:?}", k as f32 / HZ, sample.at, who.mind.pain, who.injuries.last());
                }
                samples.push(sample);
            }
            for key in [KeyA, KeyD, KeyS, KeyW, ShiftLeft] {
                ctx.input.set_key(key, false);
            }
        });
        samples
    }

    #[test]
    fn a_minute_of_rushing_about_the_shop_without_a_fall() {
        let mut feel = Feel::new(std::env::temp_dir(), Some("about the shop".into()));
        let samples = played(Vec3::new(23.6, 0.0, -8.5), 90.0, 60.0, |ctx, now| feel.rush(ctx, now));
        let far: f32 = samples.windows(2).map(|w| level(w[1].at - w[0].at).length()).sum();
        assert!(samples.iter().all(|s| !s.down), "they fell at {:.1} s", samples.iter().position(|s| s.down).unwrap_or(0) as f32 / HZ);
        assert!(far > 150.0, "they only got {far:.0} m");
    }

    #[test]
    fn walking_along_a_shelf_doesnt_stick() {
        for degrees in [78.0, 55.0] {
            let at = Vec3::new(19.0, 0.0, long_run_z(8) + 0.55 + 0.6);
            let samples = played(at, degrees, 5.0, |ctx, now| {
                clear(ctx, at);
                ctx.input.set_key(KeyW, now > 0.5);
            });
            let got = samples[30].at.x - samples.last().unwrap().at.x;
            assert!(got > 4.0, "{degrees} degrees round, they got {got:.1} m along in 4.5 s");
        }
    }
}
