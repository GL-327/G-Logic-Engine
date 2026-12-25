//! `--town <dir> [people] [scenes]`: what a frame costs, on the processor and on the card, a pass at a time, standing in the shop,
//! going from there to the High Street, standing in that, over its roofs, in a crowd and driving down it at 30 mph and faster, and all the way out to the Esso at 30 mph and on foot. `swap`
//! and `back` are for looking at: squares near and far, and somewhere wrecked, left and come back to. With
//! `GLENGINE_TOWNS=10` there are ten of the town side by side (see `shop::outside`), and `people` is how many walk up and down each
//! one's High Street, 60 if it isn't said. `scenes` has only those with one of the parts in their names, with commas between.
//! It goes a step a frame with whatever's done beside the game in play done beside it, unless `GLENGINE_CLOCK` says otherwise.
//! `tools/town.py` runs it over and over and puts what it says in a table.

use crate::panel::Entry;
use crate::shop;
use glengine::glam::{Vec2, Vec3};
use glengine::physics::Rng;
use glengine::render::Drew;
use glengine::{retire, spawn_car, Context, Folk, Ignition, KeyCode, Player, PuppetId, Timings, R556};
use std::fmt::Write;
use std::path::PathBuf;
use std::time::Instant;

/// Down the middle of the High Street, x and z.
const MIDDLE: [(f32, f32); 18] = [
    (117.0, -14.2), (131.7, -2.2), (146.4, 9.9), (160.9, 22.2), (175.0, 34.9), (189.0, 47.8), (202.6, 61.0), (215.8, 74.6), (229.1, 88.2),
    (241.5, 102.6), (254.0, 117.0), (266.5, 131.3), (279.7, 144.9), (293.0, 158.5), (306.6, 171.7), (320.3, 184.9), (335.2, 196.7), (349.7, 208.9),
];
/// From inside the shop out through the mall and the pavilion and over the square to the end of the street.
const WAY_OUT: [(f32, f32); 9] = [(44.0, -24.4), (52.0, -23.6), (58.5, -19.5), (67.7, -14.0), (71.3, -17.0), (76.5, -21.2), (90.0, -29.5), (104.0, -21.5), (111.0, -15.2)];
/// 30 mph, m/s.
const DRIVEN: f32 = 13.4;

#[derive(Clone, Copy, PartialEq)]
enum What {
    Stand,
    Walk,
    /// Seen from there with no body of their own.
    Over,
    Crowd,
    /// At the wheel, down as much of the street as has no step in it to burst a tyre on.
    Drive,
    /// The same with no car and nobody in it, down all of it, this fast, m/s.
    Ride(f32),
    /// From the shop's doors all the way to the Esso at Oldswinford: this fast without stopping, or on foot over a length of it at a time.
    Out(Option<f32>),
    /// Pictures of the same views with what's past 128 m drawn plain, and then all there.
    Swap,
    /// Somewhere's blown up and people are shot there, and it's left and come back to, with a picture before and after.
    Back,
}

struct Scene {
    name: &'static str,
    what: What,
    /// Where it's seen from and what's looked at, unless that's somewhere down the road (see `Lanes`).
    from: Vec3,
    to: Vec3,
    /// Seconds to settle, and seconds that are counted at most.
    settle: f32,
    lasts: f32,
}

#[rustfmt::skip]
const SCENES: [Scene; 12] = [
    Scene { name: "shop", what: What::Stand, from: Vec3::new(35.4, 1.65, -24.6), to: Vec3::new(8.0, 1.2, -18.0), settle: 5.0, lasts: 6.0 },
    Scene { name: "walk", what: What::Walk, from: Vec3::new(35.4, 1.65, -24.6), to: Vec3::new(46.0, 1.6, -24.4), settle: 1.0, lasts: 32.0 },
    Scene { name: "street", what: What::Stand, from: Vec3::new(110.5, 3.0, -15.6), to: Vec3::new(140.0, 4.4, 4.0), settle: 2.0, lasts: 6.0 },
    Scene { name: "over", what: What::Over, from: Vec3::new(150.0, 26.0, -26.0), to: Vec3::new(230.0, 4.0, 82.0), settle: 1.0, lasts: 4.0 },
    Scene { name: "ride", what: What::Ride(DRIVEN), from: Vec3::ZERO, to: Vec3::ZERO, settle: 1.0, lasts: 23.0 },
    Scene { name: "fast", what: What::Ride(60.0), from: Vec3::ZERO, to: Vec3::ZERO, settle: 1.0, lasts: 5.0 },
    Scene { name: "swap", what: What::Swap, from: Vec3::ZERO, to: Vec3::ZERO, settle: 0.0, lasts: 30.0 },
    Scene { name: "back", what: What::Back, from: Vec3::ZERO, to: Vec3::ZERO, settle: 0.0, lasts: 26.0 },
    Scene { name: "out", what: What::Out(Some(DRIVEN)), from: Vec3::ZERO, to: Vec3::ZERO, settle: 2.0, lasts: 110.0 },
    Scene { name: "foot", what: What::Out(None), from: Vec3::ZERO, to: Vec3::ZERO, settle: 0.0, lasts: LENGTHS as f32 * EACH_LENGTH },
    Scene { name: "crowd", what: What::Crowd, from: Vec3::ZERO, to: Vec3::ZERO, settle: 4.0, lasts: 6.0 },
    Scene { name: "drive", what: What::Drive, from: Vec3::ZERO, to: Vec3::ZERO, settle: 1.5, lasts: 9.0 },
];
/// The way from the pavilion out to the Esso: the square, the High Street, the ring road's corner and Hagley Road.
const OUT: [(f32, f32); 23] = [
    (78.0, -23.0), (92.0, -35.0), (104.0, -27.5), (119.0, -13.4), (160.0, 22.0), (200.0, 60.0), (242.0, 106.5), (300.0, 166.0), (366.0, 224.6), (380.0, 246.0), (391.0, 290.0), (396.5, 312.0),
    (410.0, 400.0), (424.0, 470.0), (462.0, 575.0), (478.0, 605.0), (532.0, 694.0), (549.0, 712.0), (598.0, 800.0), (626.0, 872.0), (642.0, 945.0), (645.4, 960.0), (654.0, 990.0),
];
/// On foot it's this many lengths of it, seconds each, the first two of them to settle. All of it would take a quarter of an hour.
const LENGTHS: usize = 8;
const EACH_LENGTH: f32 = 10.0;
const ON_FOOT: f32 = 1.6;

/// So far along that, x and z.
fn way_out(far: f32) -> Vec2 {
    let mut left = far;
    for two in OUT.windows(2) {
        let (a, b) = (Vec2::from(two[0]), Vec2::from(two[1]));
        if left < a.distance(b) {
            return a + (b - a).normalize() * left;
        }
        left -= a.distance(b);
    }
    OUT[OUT.len() - 1].into()
}

fn whole_way() -> f32 {
    OUT.windows(2).map(|two| Vec2::from(two[0]).distance(two[1].into())).sum()
}

/// How many more people there are in the crowd.
const CROWD: usize = 120;

/// They're a puppet till they're knocked into, and again once they've got over it.
enum Who {
    Puppet(PuppetId),
    Whole(Box<Folk>),
}

/// Somebody going up and down a stretch of the street, on the pavement one side of it or the other.
struct Walker {
    who: Who,
    town: Vec3,
    stretch: [f32; 2],
    side: usize,
    /// How far from the kerb, m.
    off: f32,
    /// Seconds they've been held up for.
    held: f32,
    pace: f32,
    on: f32,
    back: bool,
}

/// How far it is down the street to each of `MIDDLE`.
fn lengths() -> [f32; MIDDLE.len()] {
    let mut far = [0.0; MIDDLE.len()];
    for k in 1..MIDDLE.len() {
        far[k] = far[k - 1] + Vec2::from(MIDDLE[k]).distance(Vec2::from(MIDDLE[k - 1]));
    }
    far
}

/// So far down the street and so far aside of its middle, x and z.
fn along(far: f32, aside: f32) -> Vec3 {
    let lengths = lengths();
    let k = lengths.partition_point(|&l| l < far).clamp(1, MIDDLE.len() - 1);
    let (a, b) = (Vec2::from(MIDDLE[k - 1]), Vec2::from(MIDDLE[k]));
    let way = (b - a).normalize();
    let at = a + way * (far - lengths[k - 1]) + way.perp() * aside;
    Vec3::new(at.x, 0.0, at.y)
}

/// What there's room to go down of the street, at each metre along it: how far aside of `MIDDLE` the clear part of the road starts and
/// ends, and of each pavement.
struct Lanes {
    road: Vec<[f32; 2]>,
    pavements: [Vec<[f32; 2]>; 2],
}

impl Lanes {
    /// Felt out from above: pavements are at the lie of the land and the road a kerb's height under it, and whatever stands on either is
    /// higher.
    fn find(ctx: &mut Context) -> Lanes {
        const STEP: f32 = 0.2;
        const REACH: i32 = 40;
        let mut lanes = Lanes { road: Vec::new(), pavements: [Vec::new(), Vec::new()] };
        for far in 0..=lengths()[MIDDLE.len() - 1] as usize {
            ctx.bring(along(far as f32, 0.0), 24.0);
            let heights: Vec<f32> = (-REACH..=REACH)
                .map(|k| {
                    let at = along(far as f32, k as f32 * STEP);
                    let ground = shop::ground_height(at.x, at.z);
                    ctx.world.raycast(at.with_y(ground + 2.2), Vec3::NEG_Y, 6.0).map_or(f32::MAX, |hit| hit.point.y - ground)
                })
                .collect();
            let clear = |k: i32, over: &std::ops::Range<f32>| over.contains(&heights[(k + REACH) as usize]);
            let (road, pavement) = (-0.3..-0.04, -0.03..0.08);
            // the widest clear stretch of road, which a car parked down one side leaves on the other
            let (mut best, mut from) = ([0, 0], None);
            for k in -REACH..=REACH {
                from = if clear(k, &road) { from.or(Some(k)) } else { None };
                if let Some(from) = from.filter(|&from| k - from > best[1] - best[0]) {
                    best = [from, k];
                }
            }
            lanes.road.push(best.map(|k| k as f32 * STEP));
            // and on either side the first there is of the pavement past it, before a wall, or whatever stands on it: there are floors
            // as high behind the shops' doors
            for (side, way) in [-1, 1].into_iter().enumerate() {
                let mut k = best[side];
                while (k + way).abs() <= REACH && !clear(k, &pavement) {
                    k += way;
                }
                let first = k;
                while (k + way).abs() <= REACH && clear(k + way, &pavement) {
                    k += way;
                }
                lanes.pavements[side].push([first.min(k), first.max(k)].map(|k| k as f32 * STEP));
            }
        }
        lanes
    }

    /// The middle of what a car has to go down, a smooth way from end to end.
    fn road(&self, far: f32) -> f32 {
        const NEAR: i32 = 5;
        let last = self.road.len() as i32 - 1;
        let around = |k: i32| (k - NEAR..=k + NEAR).map(move |k| k.clamp(0, last));
        let middle = |k: i32| {
            let [from, to] = around(k).map(|k| self.road[k as usize]).fold([f32::MIN, f32::MAX], |[from, to], [a, b]| [from.max(a), to.min(b)]);
            0.5 * (from + to)
        };
        around(far as i32).map(middle).sum::<f32>() / (2 * NEAR + 1) as f32
    }

    /// Somewhere on the road, over it by `up`.
    fn over_road(&self, far: f32, up: f32) -> Vec3 {
        let at = along(far, self.road(far));
        at.with_y(shop::ground_height(at.x, at.z) + up)
    }

    /// So far from the kerb, as far as there's room.
    fn pavement(&self, side: usize, far: f32, off: f32) -> f32 {
        let [from, to] = self.pavements[side][(far.max(0.0) as usize).min(self.road.len() - 1)];
        let off = off.min(to - from - 0.35).max(0.3);
        if side == 0 { to - off } else { from + off }
    }
}

/// What was measured of one thing, a number a frame.
struct Series {
    name: &'static str,
    values: Vec<f32>,
}

pub struct Town {
    dir: PathBuf,
    people: usize,
    only: String,
    lanes: Option<Lanes>,
    walkers: Vec<Walker>,
    /// How many of those are only there for the scene.
    extra: usize,
    rng: Rng,
    scene: usize,
    frame: usize,
    /// Which of the way out's corners is next.
    corner: usize,
    car: Option<usize>,
    /// When the first of the figures was asked for, till they're all made.
    making: Option<Instant>,
    before: Timings,
    series: Vec<Series>,
    lines: String,
}

impl Town {
    pub fn new(dir: PathBuf, mut args: impl Iterator<Item = String>) -> Town {
        // in fixed steps every frame waits for what's done beside the game in play, somebody's body or a square, and says nothing of it
        if std::env::var_os("GLENGINE_CLOCK").is_none() {
            std::env::set_var("GLENGINE_CLOCK", "steady pictures");
        }
        let people = args.next().and_then(|n| n.parse().ok()).unwrap_or(60);
        Town {
            dir,
            people,
            only: args.next().unwrap_or_default(),
            lanes: None,
            walkers: Vec::new(),
            extra: 0,
            rng: Rng::new(9),
            scene: 0,
            frame: 0,
            corner: 0,
            car: None,
            making: None,
            before: Timings::default(),
            series: Vec::new(),
            lines: String::from("towns,people,scene,what,middle,99,worst\n"),
        }
    }

    /// Puts everybody in the streets.
    pub fn fill(&mut self, ctx: &mut Context) {
        self.lanes = Some(Lanes::find(ctx));
        let whole = lengths()[MIDDLE.len() - 1];
        for town in shop::towns() {
            for _ in 0..self.people {
                let from = self.rng.range(0.0, whole);
                self.walker(ctx, town, [0.0, whole], from);
            }
        }
        self.making = Some(Instant::now());
    }

    fn walker(&mut self, ctx: &mut Context, town: Vec3, stretch: [f32; 2], on: f32) {
        let (side, off) = ((self.rng.f32() < 0.5) as usize, self.rng.range(0.5, 1.5));
        let Some(lanes) = &self.lanes else { return };
        let at = along(on, lanes.pavement(side, on, off)) + town;
        let ground = ctx.world.raycast(at.with_y(shop::ground_height(at.x - town.x, at.z - town.z) + 1.5), Vec3::NEG_Y, 5.0).map_or(at.with_y(shop::ground_height(at.x - town.x, at.z - town.z)), |hit| hit.point);
        let who = Who::Puppet(ctx.spawn_puppet(shop::stranger(&mut self.rng), ground, 0.0));
        self.walkers.push(Walker { who, town, stretch, side, off, held: 0.0, pace: self.rng.range(0.9, 1.5), on, back: self.rng.f32() < 0.5 });
    }

    fn walk(&mut self, ctx: &mut Context, dt: f32) {
        let Some(lanes) = &self.lanes else { return };
        for (k, w) in self.walkers.iter_mut().enumerate() {
            if let Who::Puppet(id) = w.who {
                if let Some(h) = ctx.woken(id) {
                    w.who = Who::Whole(Box::new(Folk::new(ctx, h, k as u64)));
                }
            }
            let at = match &w.who {
                Who::Puppet(id) => ctx.puppet(*id).map(|puppet| puppet.at()),
                Who::Whole(folk) => folk.position(ctx),
            };
            let Some(at) = at else { continue };
            let to = (along(w.on, lanes.pavement(w.side, w.on, w.off)) + w.town - at).with_y(0.0);
            // whoever's held up is waited for, and turns back if it goes on
            if to.length() < 1.5 {
                w.on += w.pace * if w.back { -1.0 } else { 1.0 } * dt;
                w.held = 0.0;
            } else {
                w.held += dt;
            }
            if w.held > 3.0 {
                (w.back, w.held) = (!w.back, 0.0);
                w.on += if w.back { -3.0 } else { 3.0 };
            }
            if w.on > w.stretch[1] || w.on < w.stretch[0] {
                w.back = w.on > w.stretch[1];
                w.on = w.on.clamp(w.stretch[0], w.stretch[1]);
            }
            let walk = to.normalize_or_zero() * w.pace;
            let rested = match &mut w.who {
                Who::Puppet(id) => {
                    if let Some(puppet) = ctx.puppet_mut(*id) {
                        puppet.walk = walk;
                    }
                    None
                }
                Who::Whole(folk) => {
                    folk.update(ctx, walk, dt);
                    let h = folk.human();
                    if (self.frame + k).is_multiple_of(45) { ctx.rest(h) } else { None }
                }
            };
            if let Some(id) = rested {
                w.who = Who::Puppet(id);
            }
        }
    }

    /// Works the controls for a frame, and says what's to be had from the panel; none once it's all been seen.
    pub fn play(&mut self, ctx: &mut Context, player: &mut Option<Player>, dt: f32) -> Option<Vec<Entry>> {
        self.walk(ctx, dt);
        // nobody's drawn till what they're drawn as is made
        if let Some(began) = self.making {
            if ctx.make_figures() > 0 {
                return Some(Vec::new());
            }
            println!("everybody can be drawn {:.1} s after the start", began.elapsed().as_secs_f32());
            self.making = None;
        }
        let wanted = |scene: &Scene| self.only.split(',').any(|part| scene.name.contains(part));
        while SCENES.get(self.scene).is_some_and(|scene| !wanted(scene)) {
            self.scene += 1;
        }
        let Some(scene) = SCENES.get(self.scene) else {
            print!("{}", self.lines);
            let _ = std::fs::write(self.dir.join(format!("town_{}.csv", shop::towns().len())), &self.lines);
            return None;
        };
        let mut wanted = Vec::new();
        let lanes = self.lanes.as_ref().expect("the street's been looked over");
        let (from, to) = match scene.what {
            What::Crowd => (lanes.over_road(44.0, 1.6), lanes.over_road(74.0, 1.2)),
            What::Ride(speed) => {
                let far = 4.0 + speed * (self.frame as f32 / 60.0 - scene.settle).max(0.0);
                (lanes.over_road(far, 1.25), lanes.over_road(far + 12.0, 1.1))
            }
            What::Out(speed) => {
                let now = self.frame as f32 / 60.0 - scene.settle;
                let far = match speed {
                    Some(speed) => speed * now.max(0.0),
                    None => whole_way() * (now / EACH_LENGTH).floor() / LENGTHS as f32 + ON_FOOT * (now % EACH_LENGTH),
                };
                let eye = |at: Vec2, up: f32| Vec3::new(at.x, shop::lie(at) + up, at.y);
                let far = far.min(whole_way() - 12.5);
                (eye(way_out(far), 1.65), eye(way_out(far + 12.0), 1.5))
            }
            What::Drive => (lanes.over_road(4.0, 1.0), lanes.over_road(14.0, 1.0)),
            _ => (scene.from, scene.to),
        };
        if matches!(scene.what, What::Ride(_) | What::Out(_)) {
            crate::look_at(ctx, from, to);
        }
        if self.frame == 0 {
            if let Some(old) = player.take() {
                ctx.renderer.set_hidden_head_meshes(None, None);
                retire(ctx, old.human);
            }
            ctx.renderer.time_passes();
            crate::look_at(ctx, from, to);
            if scene.what == What::Crowd {
                // most of them ahead, and some going by
                for _ in 0..CROWD {
                    let from = self.rng.range(36.0, 76.0);
                    self.walker(ctx, Vec3::ZERO, [30.0, 82.0], from);
                }
                self.extra = CROWD;
            }
            if !matches!(scene.what, What::Over | What::Ride(_) | What::Out(_) | What::Swap | What::Back) {
                wanted.push(Entry::Body);
            }
        }
        let since = self.frame as f32 / 60.0 - scene.settle;
        if self.frame == 1 && scene.what == What::Drive {
            let way = to - from;
            let ground = ctx.world.raycast(from, Vec3::NEG_Y, 20.0).map_or(from, |hit| hit.point);
            let car = spawn_car(ctx, ground + Vec3::Y * 0.02, way.x.atan2(way.z), 6.0);
            ctx.cars[car].ignition = Ignition::started(1);
            player.as_mut()?.get_in(ctx, car);
            self.car = Some(car);
        }
        match scene.what {
            What::Swap => return self.swap(ctx).then(Vec::new).or_else(|| self.next()),
            What::Back => return self.back(ctx).then(Vec::new).or_else(|| self.next()),
            _ => {}
        }
        let mut arrived = false;
        if scene.what == What::Walk && since > 0.0 {
            arrived = self.head_out(ctx);
        }
        let settling = scene.what == What::Out(None) && since % EACH_LENGTH < 2.0;
        if since > 0.0 && !settling {
            self.measure(ctx);
        }
        self.before = ctx.timings;
        self.frame += 1;
        arrived |= matches!(scene.what, What::Out(Some(speed)) if since * speed > whole_way());
        let stopped = self.car.is_some_and(|car| since > 3.0 && ctx.cars[car].drive_readout(ctx).is_some_and(|d| d.speed.abs() < 1.0));
        if since > scene.lasts || arrived || stopped {
            if stopped || scene.what == What::Walk && !arrived {
                println!("{}: never got there, but to {}", scene.name, ctx.camera.position);
            }
            [KeyCode::KeyW, KeyCode::ShiftLeft].into_iter().for_each(|key| ctx.input.set_key(key, false));
            ctx.renderer.screenshot(self.dir.join(format!("town_{}_{}.bmp", shop::towns().len(), scene.name)));
            self.say(ctx, scene.name);
            for walker in self.walkers.drain(self.walkers.len() - std::mem::take(&mut self.extra)..) {
                match walker.who {
                    Who::Puppet(id) => ctx.remove_puppet(id),
                    Who::Whole(folk) => retire(ctx, folk.human()),
                }
            }
            (self.scene, self.frame) = (self.scene + 1, 0);
        }
        Some(wanted)
    }

    fn next(&mut self) -> Option<Vec<Entry>> {
        (self.scene, self.frame) = (self.scene + 1, 0);
        Some(Vec::new())
    }

    /// Goes on to the next view once there are both pictures of one. False once there are of them all.
    fn swap(&mut self, ctx: &mut Context) -> bool {
        const EACH: usize = 300;
        let Some(lanes) = &self.lanes else { return false };
        let views = [
            (lanes.over_road(6.0, 1.7), lanes.over_road(60.0, 1.5)),
            (lanes.over_road(120.0, 1.7), lanes.over_road(180.0, 1.5)),
            (lanes.over_road(200.0, 1.7), lanes.over_road(140.0, 1.5)),
            (lanes.over_road(40.0, 24.0), lanes.over_road(200.0, 2.0)),
            (lanes.over_road(300.0, 24.0), lanes.over_road(120.0, 2.0)),
            (Vec3::new(20.0, 30.0, 10.0), Vec3::new(150.0, 0.0, 20.0)),
        ];
        let (k, since) = (self.frame / EACH, self.frame % EACH);
        self.frame += 1;
        let Some(&(from, to)) = views.get(k) else { return false };
        // from out of reach of all of them first, so that each comes as it does to somebody getting there
        if since < 120 { crate::look_at(ctx, Vec3::new(-900.0, 40.0, -900.0), to) } else { crate::look_at(ctx, from, to) }
        match since {
            270 => ctx.renderer.screenshot(self.dir.join(format!("swap_{k}_far.bmp"))),
            // short of where they'd go again
            275 => {
                let before = ctx.squares_there();
                ctx.bring(from, 167.0);
                println!("swap {k}: from {before} squares there to {}", ctx.squares_there());
            }
            278 => ctx.renderer.screenshot(self.dir.join(format!("swap_{k}_near.bmp"))),
            _ => {}
        }
        true
    }

    /// Wrecks a place, leaves it and comes back.
    fn back(&mut self, ctx: &mut Context) -> bool {
        let Some(lanes) = &self.lanes else { return false };
        const LEFT: usize = 600;
        const AGAIN: usize = 1140;
        let (from, to) = (lanes.over_road(230.0, 1.9), lanes.over_road(246.0, 0.8));
        let front = along(243.0, lanes.pavement(1, 243.0, 3.0)).with_y(to.y + 0.4);
        let frame = self.frame;
        self.frame += 1;
        if (LEFT..AGAIN).contains(&frame) { crate::look_at(ctx, Vec3::new(20.0, 1.7, 0.0), Vec3::ZERO) } else { crate::look_at(ctx, from, to) }
        match frame {
            30 => {
                for k in 0..4 {
                    let at = lanes.over_road(240.0 + 3.0 * k as f32, 0.0) + Vec3::Y * 0.02;
                    let at = ctx.world.raycast(at + Vec3::Y, Vec3::NEG_Y, 4.0).map_or(at, |hit| hit.point);
                    ctx.spawn_puppet(shop::stranger(&mut self.rng), at, k as f32);
                }
            }
            90 | 100 | 110 | 120 => {
                let near = ctx.puppets().map(|(_, p)| p.at()).filter(|at| at.distance(to) < 14.0).min_by(|a, b| a.distance(from).total_cmp(&b.distance(from)));
                if let Some(at) = near {
                    ctx.fire(&R556, from, (at + Vec3::Y * 1.25 - from).normalize(), 1.0);
                }
            }
            180 => ctx.queue_explosion(front, 0.8),
            595 | 1500 => {
                ctx.renderer.screenshot(self.dir.join(format!("back_{}.bmp", if frame < LEFT { "before" } else { "after" })));
                let near = |at: Vec3| at.distance(to) < 40.0;
                let loose = ctx.world.bodies().filter(|(_, b)| b.is_dynamic() && near(b.position)).count();
                let lowest = ctx.world.bodies().filter(|(_, b)| b.is_dynamic() && near(b.position.with_y(to.y))).map(|(_, b)| b.position.y).fold(f32::MAX, f32::min);
                let under = ctx.world.bodies().filter(|(_, b)| b.is_dynamic() && near(b.position.with_y(to.y)) && b.position.y < shop::ground_height(b.position.x, b.position.z) - 1.2);
                let under: Vec<(f32, f32)> = under.map(|(_, b)| (b.mass(), b.position.y)).collect();
                println!("back: {} of them under the ground, {:?}", under.len(), &under[..under.len().min(6)]);
                let blood = ctx.gore.decals(&ctx.world).iter().filter(|d| near(d.transform.w_axis.truncate())).count();
                println!("back, {}: {loose} loose things within 40 m, the lowest {:.1} m under the road, {blood} marks, {} people whole, {} bodies in all, {} squares there", if frame < LEFT { "before leaving" } else { "come back" }, to.y - 0.8 - lowest, ctx.humans.len(), ctx.world.body_count(), ctx.squares_there());
            }
            1100 => println!("back, while away: {} bodies in all, {} squares there", ctx.world.body_count(), ctx.squares_there()),
            _ => {}
        }
        frame < 1510
    }

    /// Runs from corner to corner of the way out. Says once they're there.
    fn head_out(&mut self, ctx: &mut Context) -> bool {
        let at = Vec2::new(ctx.camera.position.x, ctx.camera.position.z);
        while WAY_OUT.get(self.corner).is_some_and(|&corner| at.distance(corner.into()) < 1.2) {
            self.corner += 1;
        }
        let Some(&corner) = WAY_OUT.get(self.corner) else { return true };
        let (to, ahead) = (Vec2::from(corner) - at, ctx.camera.forward());
        let right = (ahead.x * to.y - ahead.z * to.x).atan2(ahead.x * to.x + ahead.z * to.y);
        ctx.input.mouse_delta += Vec2::new(right.clamp(-0.08, 0.08), (ahead.y.asin() * 0.1).clamp(-0.05, 0.05)) / 0.0022;
        [KeyCode::KeyW, KeyCode::ShiftLeft].into_iter().for_each(|key| ctx.input.set_key(key, true));
        false
    }

    /// Has the car keep to the middle of the street at 30 mph, whatever the keys say.
    pub fn drive(&self, ctx: &mut Context) {
        let (Some(car), Some(lanes)) = (self.car, &self.lanes) else { return };
        let Some((at, turn)) = ctx.cars[car].place(ctx, Vec3::ZERO) else { return };
        let speed = ctx.cars[car].drive_readout(ctx).map_or(0.0, |d| d.speed);
        let lengths = lengths();
        let near = (0..=lengths[MIDDLE.len() - 1] as usize).min_by(|&a, &b| along(a as f32, 0.0).distance_squared(at.with_y(0.0)).total_cmp(&along(b as f32, 0.0).distance_squared(at.with_y(0.0))));
        let ahead = near.unwrap_or(0) as f32 + 8.0;
        let to = turn.inverse() * (along(ahead, lanes.road(ahead)) - at).with_y(0.0);
        let car = &mut ctx.cars[car];
        car.steer = (to.x.atan2(to.z) * 1.8).clamp(-1.0, 1.0);
        car.throttle = ((DRIVEN - speed) * 0.4).clamp(0.0, 1.0);
        car.brake = ((speed - DRIVEN - 1.0) * 0.2).clamp(0.0, 1.0);
    }

    /// Takes down what the last frame went on.
    fn measure(&mut self, ctx: &Context) {
        let (now, then) = (&ctx.timings, &self.before);
        let ms = |part: fn(&Timings) -> f32| (part(now) - part(then)) * 1000.0;
        let drew = ctx.renderer.drew();
        let parts = [
            ("frame", ms(|t| t.busy)),
            ("wait", ms(|t| t.waiting)),
            ("game", ms(|t| t.game)),
            ("people", ms(|t| t.people)),
            ("puppets", ms(|t| t.puppets)),
            ("physics", ms(|t| t.physics)),
            ("breaking", ms(|t| t.damage)),
            ("skin", ms(|t| t.skin)),
            ("gather", ms(|t| t.gather)),
            ("squares", ms(|t| t.squares)),
            ("draw", ms(|t| t.draw - t.waiting)),
            ("draw picking", drew.picking * 1000.0),
            ("draw sending", drew.sending * 1000.0),
            ("draw writing", drew.writing * 1000.0),
            ("draw handing", drew.handing * 1000.0),
            ("step waking", ms(|t| t.stepping.waking)),
            ("step contacts", ms(|t| t.stepping.contacts)),
            ("step setup", ms(|t| t.stepping.setup)),
            ("step solve", ms(|t| t.stepping.solve)),
            ("step after", ms(|t| t.stepping.after)),
        ];
        parts.iter().for_each(|&(name, value)| self.note(name, value));
        if let Some(passes) = ctx.renderer.pass_times() {
            self.note("card", passes.iter().map(|pass| pass.1).sum());
            let shadows = passes.iter().filter(|pass| pass.0.starts_with("shadow")).map(|pass| pass.1).sum();
            self.note("card shadows", shadows);
            for (name, took) in passes.iter().filter(|pass| ["gbuffer", "decals", "blood", "ao", "lighting", "glass", "particles", "post"].contains(&pass.0)) {
                self.note(name, *took);
            }
        }
        let Drew { things, commands, copies, triangles, .. } = drew;
        let counts = [
            ("things", things as f32),
            ("draws", commands[0] as f32),
            ("copies", copies[0] as f32),
            ("triangles k", triangles[0] as f32 / 1e3),
            ("shadow draws", commands[1] as f32),
            ("shadow triangles k", triangles[1] as f32 / 1e3),
            ("bodies", ctx.world.body_count() as f32),
            ("awake", ctx.world.awake().len() as f32),
            ("main memory MB", glengine::memory() as f32 / 1e6),
        ];
        counts.iter().for_each(|&(name, value)| self.note(name, value));
    }

    fn note(&mut self, name: &'static str, value: f32) {
        match self.series.iter_mut().find(|series| series.name == name) {
            Some(series) => series.values.push(value),
            None => self.series.push(Series { name, values: vec![value] }),
        }
    }

    fn say(&mut self, ctx: &Context, scene: &str) {
        let towns = shop::towns().len();
        // what the longest few of them went on, but for the parts of parts and what was only counted
        let whole = ["game", "people", "puppets", "physics", "breaking", "skin", "gather", "squares", "draw"];
        let frames = self.series.iter().find(|series| series.name == "frame").map_or(Vec::new(), |series| series.values.clone());
        let mut longest: Vec<usize> = (0..frames.len()).collect();
        longest.sort_by(|&a, &b| frames[b].total_cmp(&frames[a]));
        for &k in longest.iter().take(4) {
            let parts: Vec<String> = self.series.iter().filter(|series| whole.contains(&series.name) && series.values.get(k).is_some_and(|&v| v > 0.5)).map(|series| format!("{} {:.1}", series.name, series.values[k])).collect();
            println!("  {:.1} ms, {:.1} s in: {}", frames[k], k as f32 / 60.0, parts.join(", "));
        }
        for mut series in self.series.drain(..) {
            if series.name == "frame" {
                let over = |ms: f32| series.values.iter().filter(|&&took| took > ms).count();
                println!("{scene}: {} frames, {} over 5.5 ms, {} over 16.7, {} over 33; {} people whole, {} puppets", series.values.len(), over(5.5), over(16.7), over(33.3), ctx.humans.len(), ctx.puppets().count());
            }
            series.values.sort_by(f32::total_cmp);
            let part = |share: f32| series.values[((series.values.len() - 1) as f32 * share) as usize];
            let _ = writeln!(self.lines, "{towns},{},{scene},{},{:.3},{:.3},{:.3}", self.people, series.name, part(0.5), part(0.99), part(1.0));
        }
    }
}
