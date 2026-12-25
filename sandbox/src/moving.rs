//! `--move <dir>`: how moving feels, as numbers. The player is driven through a fixed script (stand, walk, stop,
//! turn, sidestep, run, aim, swing), then six people walk round a square. Every frame is exactly one step
//! (`Context::repeat`), so each sample is 1/60 s after the last and a run is the same every time. The numbers are
//! printed and every sample is written to `<dir>/move.csv`. To compare two builds, see `tools/move.py`.

use crate::CLOTHES;
use glengine::glam::{Quat, Vec2, Vec3};
use glengine::physics::{Body, Shape};
use glengine::render::Material;
use glengine::*;
use std::f32::consts::FRAC_PI_2;
use std::ops::Range;
use std::path::PathBuf;

const HZ: usize = 60;
const fn s(seconds: usize) -> usize {
    seconds * HZ
}

/// The player's script, in frames: stand 2 s, walk 4 s, release 2 s, walk 5 s and turn the view 90 degrees after 2 of
/// them, stop 1 s, sidestep left 2 s, run 3 s, stop 2 s, take a sword and wait 2 s, turn the view 30 degrees and
/// wait 3 s, one cut and wait 2 s.
const WALK: usize = s(2);
const RELEASE: usize = s(6);
const WALK_AGAIN: usize = s(8);
const TURN_WALKING: usize = s(10);
const STOP: usize = s(13);
const SIDESTEP: usize = s(14);
const RUN: usize = s(16);
const HALT: usize = s(19);
const SWORD: usize = s(21);
const TURN_AIM: usize = s(23);
const CLICK: usize = s(26);
const PLAYER_END: usize = s(28);

/// Frames the walkers get to settle, unmeasured, and frames they're measured for.
const SETTLE: usize = s(1);
const WALKED: usize = s(30);
/// Walkers on a square this far from side to side, a post at each corner, each given a pace.
const SQUARE: f32 = 8.0;
const PACES: [f32; 6] = [0.6, 0.68, 0.76, 0.84, 0.92, 1.0];

#[derive(Clone, Copy, Default)]
struct Sample {
    pelvis: Vec3,
    velocity: Vec3,
    head: Vec3,
    feet: [Vec3; 2],
    rise: [f32; 2],
    eye: Vec3,
    yaw: f32,
    pitch: f32,
    /// Which way the right hand and the held thing point, and how fast the held thing's tip goes.
    hand: Vec3,
    held: Vec3,
    tip: f32,
}

struct Walker {
    folk: Folk,
    next: usize,
    pace: f32,
    samples: Vec<Sample>,
}

pub struct Moving {
    dir: PathBuf,
    frame: usize,
    player: Option<Player>,
    samples: Vec<Sample>,
    walkers: Vec<Walker>,
    csv: String,
}

/// The corners of the square, which is where the posts stand.
fn corner(k: usize) -> Vec3 {
    let (x, z) = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][k % 4];
    Vec3::new(x, 0.0, z) * SQUARE / 2.0
}

fn segment(ctx: &Context, human: usize, segment: usize) -> Option<&Body> {
    ctx.world.body(ctx.objects.get(*ctx.humans[human].parts.get(segment)?)?.body?)
}

fn take(ctx: &Context, human: usize, held: Option<Item>) -> Sample {
    let at = |k| segment(ctx, human, k).map_or(Vec3::ZERO, |b| b.position);
    let pelvis = segment(ctx, human, 0);
    let foot = |k| segment(ctx, human, k).map_or(0.0, |b| b.linear_velocity.y);
    let thing = held.and_then(|item| Some((item, ctx.world.body(ctx.objects.get(item.object)?.body?)?)));
    Sample {
        pelvis: at(0),
        velocity: pelvis.map_or(Vec3::ZERO, |b| b.linear_velocity),
        head: at(3),
        feet: [at(6), at(12)],
        rise: [foot(6), foot(12)],
        eye: ctx.camera.position,
        yaw: ctx.camera.yaw,
        pitch: ctx.camera.pitch,
        hand: segment(ctx, human, 15).map_or(Vec3::ZERO, |b| b.rotation * Vec3::Y),
        held: thing.map_or(Vec3::ZERO, |(_, b)| b.rotation * Vec3::Z),
        tip: thing.map_or(0.0, |(item, b)| (b.linear_velocity + b.angular_velocity.cross(b.rotation * item.tip)).length()),
    }
}

fn intent(frame: usize) -> Intent {
    let mut intent = Intent::default();
    if (WALK..RELEASE).contains(&frame) || (WALK_AGAIN..STOP).contains(&frame) {
        intent.walk = Vec2::Y;
    }
    if (SIDESTEP..RUN).contains(&frame) {
        intent.walk = Vec2::NEG_X;
    }
    if (RUN..HALT).contains(&frame) {
        intent.walk = Vec2::Y;
        intent.run = true;
    }
    // a positive yaw is to the left
    if frame == TURN_WALKING {
        intent.mouse.x = -FRAC_PI_2;
    }
    if frame == TURN_AIM {
        intent.mouse.x = -30f32.to_radians();
    }
    intent.cut = frame == CLICK;
    intent
}

fn speed(sample: &Sample) -> f32 {
    sample.velocity.with_y(0.0).length()
}

fn seconds(frames: usize) -> f32 {
    frames as f32 / HZ as f32
}

fn mean(values: impl Iterator<Item = f32>) -> f32 {
    let (sum, count) = values.fold((0.0, 0), |(sum, count), v| (sum + v, count + 1));
    sum / count.max(1) as f32
}

fn rms(values: impl Iterator<Item = f32>) -> f32 {
    mean(values.map(|v| v * v)).sqrt()
}

fn percentile(values: &mut [f32], share: f32) -> f32 {
    values.sort_by(|a, b| a.total_cmp(b));
    values.get(((values.len().max(1) - 1) as f32 * share).round() as usize).copied().unwrap_or(0.0)
}

/// The first frame from `from` on, from which `ok` holds for `calm` frames running.
fn settles(samples: &[Sample], from: usize, calm: usize, ok: impl Fn(&Sample) -> bool) -> Option<usize> {
    (from..samples.len().saturating_sub(calm)).find(|&k| samples[k..k + calm].iter().all(&ok))
}

/// RMS of the third difference of a position over 1/60 s steps, m/s^3.
fn jerk(points: &[Vec3]) -> f32 {
    rms(points.windows(4).map(|w| ((w[3] - w[2] * 3.0 + w[1] * 3.0 - w[0]) * (HZ * HZ * HZ) as f32).length()))
}

/// RMS of the camera's turning acceleration, deg/s^2.
fn view_acceleration(samples: &[Sample]) -> f32 {
    let second = |a: f32, b: f32, c: f32| (c - 2.0 * b + a) * (HZ * HZ) as f32;
    rms(samples.windows(3).map(|w| second(w[0].yaw, w[1].yaw, w[2].yaw).hypot(second(w[0].pitch, w[1].pitch, w[2].pitch)).to_degrees()))
}

fn swing_of(samples: &[Sample], range: Range<usize>, get: impl Fn(&Sample) -> f32) -> f32 {
    let values: Vec<f32> = samples[range].iter().map(get).collect();
    values.iter().copied().fold(f32::MIN, f32::max) - values.iter().copied().fold(f32::MAX, f32::min)
}

/// How far each stretch a foot is planted for (within 2 cm of its lowest, rising under 0.1 m/s) moves over the ground,
/// m, among the frames of `range` that `gate` lets through. A stretch under three frames is a graze, not a step.
fn slips(samples: &[Sample], range: Range<usize>, gate: impl Fn(&Sample) -> bool) -> Vec<f32> {
    let mut found = Vec::new();
    for foot in 0..2 {
        let lowest = samples.iter().map(|s| s.feet[foot].y).fold(f32::MAX, f32::min);
        let mut stretch: Option<(usize, Vec3, f32)> = None;
        for k in range.clone().chain(range.end..range.end + 1) {
            let planted = k < range.end && samples[k].feet[foot].y - lowest < 0.02 && samples[k].rise[foot].abs() < 0.1 && gate(&samples[k]);
            match (&mut stretch, planted) {
                (Some((_, from, far)), true) => *far = far.max((samples[k].feet[foot] - *from).with_y(0.0).length()),
                (Some((length, _, far)), false) => {
                    if *length >= 3 {
                        found.push(*far);
                    }
                    stretch = None;
                }
                (None, true) => stretch = Some((0, samples[k].feet[foot], 0.0)),
                (None, false) => {}
            }
            if let Some((length, ..)) = &mut stretch {
                *length += 1;
            }
        }
    }
    found
}

fn slip_rows(out: &mut Vec<String>, name: &str, found: Vec<f32>) {
    if found.is_empty() {
        out.push(format!("{name} foot slip, mean (cm): no planted stretch"));
        return;
    }
    let worst = found.iter().copied().fold(0.0, f32::max);
    out.push(format!("{name} foot slip, mean (cm): {:.2}", mean(found.iter().copied()) * 100.0));
    out.push(format!("{name} foot slip, worst (cm): {:.2}", worst * 100.0));
    out.push(format!("{name} planted stretches: {}", found.len()));
}

fn player_rows(samples: &[Sample]) -> Vec<String> {
    let mut out = Vec::new();
    let mut row = |label: &str, value: String| out.push(format!("{label}: {value}"));
    let still = samples[s(1)..WALK].iter().map(speed).fold(0.0, f32::max);
    row("standing speed noise, worst (m/s)", format!("{still:.3}"));

    let steady = mean(samples[RELEASE - HZ..RELEASE].iter().map(speed));
    let first = |from: usize, reached: f32| (from..samples.len()).find(|&k| speed(&samples[k]) > reached).map(|k| seconds(k - from));
    let said = |found: Option<f32>| found.map_or("not reached".into(), |t| format!("{t:.3}"));
    row("steady walking speed (m/s)", format!("{steady:.3}"));
    row("start delay to 0.1 m/s (s)", said(first(WALK, 0.1)));
    row("start delay to 90% of walking speed (s)", said(first(WALK, 0.9 * steady)));

    for (name, from, to) in [("walking", RELEASE, RELEASE + s(2)), ("running", HALT, SWORD)] {
        let stopped = settles(&samples[..to], from, HZ / 2, |s| speed(s) < 0.1);
        row(&format!("stop from {name}, time (s)"), said(stopped.map(|k| seconds(k - from))));
        row(&format!("stop from {name}, speed 2 s after release (m/s)"), format!("{:.3}", speed(&samples[to - 1])));
        row(&format!("stop from {name}, distance (m)"),stopped.map_or("not reached".into(), |k| format!("{:.3}", (samples[k].pelvis - samples[from].pelvis).with_y(0.0).length())));
    }

    let turned = settles(&samples[..STOP], TURN_WALKING, HZ / 4, |s| {
        let ahead = Quat::from_rotation_y(s.yaw) * Vec3::NEG_Z;
        speed(s) > 0.3 && s.velocity.with_y(0.0).angle_between(ahead).to_degrees() < 10.0
    });
    row("turn, view change to travelling within 10 degrees (s)", said(turned.map(|k| seconds(k - TURN_WALKING))));

    let walk = RELEASE - s(3)..RELEASE;
    let run = HALT - s(2)..HALT;
    slip_rows(&mut out, "walking", slips(samples, walk.clone(), |_| true));
    slip_rows(&mut out, "running", slips(samples, run.clone(), |_| true));
    let mut row = |label: &str, value: String| out.push(format!("{label}: {value}"));
    for (name, range) in [("walking", walk), ("running", run)] {
        let steady = &samples[range.clone()];
        let heads: Vec<Vec3> = steady.iter().map(|s| s.head).collect();
        row(&format!("pelvis speed {name}, fastest less slowest (m/s)"), format!("{:.2}", swing_of(samples, range.clone(), speed)));
        row(&format!("head bob {name}, peak to peak (cm)"), format!("{:.2}", swing_of(samples, range.clone(), |s| s.head.y) * 100.0));
        row(&format!("head jerk {name}, RMS (m/s^3)"), format!("{:.1}", jerk(&heads)));
        row(&format!("view acceleration {name}, RMS (deg/s^2)"), format!("{:.1}", view_acceleration(steady)));
        row(&format!("view height swing {name} (cm)"), format!("{:.2}", swing_of(samples, range, |s| s.eye.y) * 100.0));
    }

    let angle = |a: Vec3, b: Vec3| a.angle_between(b).to_degrees();
    let aim = TURN_AIM..CLICK;
    for (name, way) in [("held sword", (|s: &Sample| s.held) as fn(&Sample) -> Vec3), ("right hand", |s| s.hand)] {
        let ends = way(&samples[CLICK - 1]);
        let last = aim.clone().rev().find(|&k| angle(way(&samples[k]), ends) > 2.0);
        row(&format!("aim, view change to {name} within 2 degrees of where it ends (s)"), format!("{:.3}", last.map_or(0.0, |k| seconds(k + 1 - TURN_AIM))));
    }

    let fast = (CLICK..PLAYER_END).find(|&k| samples[k].tip > 2.0).map(|k| seconds(k - CLICK));
    row("swing, click to blade tip over 2 m/s (s)", said(fast));
    row("swing, fastest blade tip (m/s)", format!("{:.2}", samples[CLICK..].iter().map(|s| s.tip).fold(0.0, f32::max)));
    out
}

fn walker_rows(walkers: &[Walker]) -> Vec<String> {
    let mut out = Vec::new();
    let all = || walkers.iter().flat_map(|w| w.samples.iter());
    out.push(format!("walkers down (pelvis under 0.5 m): {}", walkers.iter().filter(|w| w.samples.iter().any(|s| s.pelvis.y < 0.5)).count()));
    out.push(format!("mean speed (m/s): {:.3}", mean(all().map(speed))));
    let mut turns = Vec::new();
    for w in walkers {
        let long = HZ / 2;
        for k in 2 * long..w.samples.len() {
            let (now, before) = ((w.samples[k].pelvis - w.samples[k - long].pelvis).with_y(0.0), (w.samples[k - long].pelvis - w.samples[k - 2 * long].pelvis).with_y(0.0));
            if now.length() > 0.15 && before.length() > 0.15 {
                turns.push(now.angle_between(before).to_degrees() / seconds(long));
            }
        }
    }
    out.push(format!("heading change, worst (deg/s): {:.1}", turns.iter().copied().fold(0.0, f32::max)));
    out.push(format!("heading change, 95th percentile (deg/s): {:.1}", percentile(&mut turns, 0.95)));
    out.push(format!("share of time under 0.1 m/s with somewhere to go (%): {:.2}", 100.0 * all().filter(|s| speed(s) < 0.1).count() as f32 / all().count() as f32));
    let pelvis_jerk = walkers.iter().map(|w| (jerk(&w.samples.iter().map(|s| s.pelvis).collect::<Vec<_>>()), w.samples.len().saturating_sub(3))).fold((0.0, 0), |(sum, count), (j, n)| (sum + j * j * n as f32, count + n));
    out.push(format!("pelvis jerk, RMS (m/s^3): {:.1}", (pelvis_jerk.0 / pelvis_jerk.1.max(1) as f32).sqrt()));
    let mut found = Vec::new();
    for w in walkers {
        found.extend(slips(&w.samples, 0..w.samples.len(), |s| speed(s) > 0.5));
    }
    slip_rows(&mut out, "walkers'", found);
    let mut near = 0;
    for (i, a) in walkers.iter().enumerate() {
        for b in &walkers[i + 1..] {
            let close = |k: usize| (a.samples[k].pelvis - b.samples[k].pelvis).with_y(0.0).length() < 0.3;
            near += (1..a.samples.len()).filter(|&k| close(k) && !close(k - 1)).count();
        }
    }
    out.push(format!("times two came within 0.3 m of each other: {near}"));
    out
}

impl Moving {
    pub fn new(dir: PathBuf) -> Self {
        Moving { dir, frame: 0, player: None, samples: Vec::new(), walkers: Vec::new(), csv: String::from("time,part,pelvis x,pelvis y,pelvis z,head x,head y,head z,left foot x,left foot y,left foot z,right foot x,right foot y,right foot z,camera yaw,camera pitch,held x,held y,held z,tip speed\n") }
    }

    fn record(&mut self, part: &str, sample: &Sample, frame: usize) {
        let [p, h, l, r] = [sample.pelvis, sample.head, sample.feet[0], sample.feet[1]];
        self.csv.push_str(&format!(
            "{:.4},{part},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.5},{:.5},{:.4},{:.4},{:.4},{:.2}\n",
            seconds(frame), p.x, p.y, p.z, h.x, h.y, h.z, l.x, l.y, l.z, r.x, r.y, r.z, sample.yaw, sample.pitch, sample.held.x, sample.held.y, sample.held.z, sample.tip
        ));
    }

    fn player_frame(&mut self, ctx: &mut Context, dt: f32, frame: usize) {
        if frame == 0 {
            crate::build_plain(ctx);
            let player = Player::spawn(ctx, Vec3::ZERO, 0.0);
            player.train(ctx);
            dress(ctx, player.human, &CLOTHES);
            self.player = Some(player);
        }
        let player = self.player.as_mut().unwrap();
        if frame == SWORD {
            let sword = HAND_TOOLS.iter().find(|t| t.name.contains("longsword")).unwrap_or(&HAND_TOOLS[0]);
            let item = spawn_item(ctx, ItemKind::Tool(sword), ctx.camera.position + ctx.camera.forward() * 0.6, Quat::IDENTITY);
            player.take(ctx, item);
        }
        player.update(ctx, intent(frame), dt);
        let sample = take(ctx, player.human, player.held);
        self.samples.push(sample);
        self.record("player", &sample, frame);
    }

    fn walkers_begin(&mut self, ctx: &mut Context) {
        self.player = None;
        ctx.clear();
        crate::build_plain(ctx);
        for k in 0..4 {
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(0.15, 0.5, 0.15))).with_position(corner(k) + Vec3::Y * 0.5), Material::CONCRETE);
        }
        for (k, pace) in PACES.into_iter().enumerate() {
            let along = 0.9 + k as f32 * 4.0 * SQUARE / PACES.len() as f32;
            let side = (along / SQUARE) as usize;
            let start = corner(side).lerp(corner(side + 1), along % SQUARE / SQUARE);
            let ahead = corner(side + 1) - corner(side);
            let human = spawn_human(ctx, start, ahead.x.atan2(ahead.z), 1.74, 74.0);
            dress(ctx, human, &CLOTHES);
            let folk = Folk::new(ctx, human, 43 + k as u64);
            self.walkers.push(Walker { folk, next: (side + 1) % 4, pace, samples: Vec::new() });
        }
        crate::look_at(ctx, Vec3::new(0.0, 12.0, 10.0), Vec3::ZERO);
    }

    fn walkers_frame(&mut self, ctx: &mut Context, dt: f32, frame: usize, step: usize) {
        for k in 0..self.walkers.len() {
            let walker = &mut self.walkers[k];
            let Some(at) = walker.folk.position(ctx) else { continue };
            let mut delta = (corner(walker.next) - at).with_y(0.0);
            if delta.length_squared() < 1.44 {
                walker.next = (walker.next + 1) % 4;
                delta = (corner(walker.next) - at).with_y(0.0);
            }
            walker.folk.update(ctx, delta.normalize_or_zero() * walker.pace, dt);
            if step >= SETTLE {
                let sample = take(ctx, walker.folk.human(), None);
                walker.samples.push(sample);
                self.record(&format!("walker{k}"), &sample, frame);
            }
        }
    }

    pub fn update(&mut self, ctx: &mut Context, dt: f32) -> bool {
        let frame = self.frame;
        self.frame += 1;
        if frame < PLAYER_END {
            self.player_frame(ctx, dt, frame);
            return true;
        }
        if frame == PLAYER_END {
            self.walkers_begin(ctx);
            return true;
        }
        let step = frame - PLAYER_END - 1;
        if step < SETTLE + WALKED {
            self.walkers_frame(ctx, dt, frame, step);
            return true;
        }
        println!("move, the player ({} frames at {HZ} Hz)", self.samples.len());
        player_rows(&self.samples).iter().for_each(|row| println!("{row}"));
        println!("move, six walkers round a square {SQUARE} m a side for {} s", WALKED / HZ);
        walker_rows(&self.walkers).iter().for_each(|row| println!("{row}"));
        std::fs::create_dir_all(&self.dir).expect("cannot make the folder for move.csv");
        std::fs::write(self.dir.join("move.csv"), &self.csv).expect("cannot write move.csv");
        false
    }
}
