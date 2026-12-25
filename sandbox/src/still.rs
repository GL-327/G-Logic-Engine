//! `--still <dir> [street] [again] [long] [busy]`: counts whoever ought to be walking, running or fighting and has stood like a statue for
//! over a second, in the shop and out in the town: as the day goes on, as a few people near whoever's played are shot, as the rest get
//! away, and once the police are there. `again` starts again after half a minute, twice, first; `long` goes on for ten minutes, with
//! somebody shot every so often; and `busy` keeps every core at work meanwhile. Run it with `GLENGINE_CLOCK=pictures`: bodies are made
//! beside the game only then.

use crate::shop;
use glengine::glam::Vec3;
use glengine::*;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// How long nobody should be still for, s, how far some part of them has to get in it, and how far they have to, m.
const STILL: f32 = 1.0;
const STIRS: f32 = 0.04;
const GETS: f32 = 0.12;
/// What goes on, and till when after it's begun, s.
const PARTS: [(&str, f32); 5] = [("as the day goes on", 25.0), ("as people are shot", 32.0), ("as they get away", 60.0), ("till the police are there", 125.0), ("with the police there", 160.0)];
const LONG: f32 = 600.0;
/// How often somebody's shot after that, s.
const EVERY: f32 = 45.0;

/// Where somebody was when they last got anywhere, and when; the same for any part of them.
struct Seen {
    who: Observer,
    at: Vec3,
    since: f32,
    limbs: Vec<Vec3>,
    stirred: f32,
    told: bool,
}

/// How many were still at once at most, by what they should have been doing, for how long at most, and who.
#[derive(Default)]
struct Tally {
    most: usize,
    longest: f32,
    who: Vec<usize>,
}

pub struct Still {
    dir: PathBuf,
    street: bool,
    long: bool,
    again: usize,
    player: Option<Player>,
    shop: Option<shop::Shop>,
    began: Option<f32>,
    part: usize,
    shot: f32,
    seen: BTreeMap<usize, Seen>,
    /// Statues and those getting nowhere, by the part of the run and what they were at.
    tallies: BTreeMap<(usize, &'static str, String), Tally>,
    pictured: bool,
    ran: usize,
}

impl Still {
    pub fn new(dir: PathBuf, args: impl Iterator<Item = String>) -> Still {
        let args: Vec<String> = args.collect();
        let said = |what: &str| args.iter().any(|a| a == what);
        if said("busy") {
            let cores = std::thread::available_parallelism().map_or(8, |n| n.get());
            for k in 0..cores as u64 {
                std::thread::spawn(move || {
                    let mut x = k;
                    loop {
                        x = std::hint::black_box(x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1));
                    }
                });
            }
        }
        let again = if said("again") { 2 } else { 0 };
        Still { dir, street: said("street"), long: said("long"), again, player: None, shop: None, began: None, part: 0, shot: 0.0, seen: BTreeMap::new(), tallies: BTreeMap::new(), pictured: false, ran: 0 }
    }

    fn open(&mut self, ctx: &mut Context) {
        self.player = None;
        self.shop = None;
        ctx.clear();
        ctx.lights.clear();
        self.shop = Some(shop::build(ctx));
        let (feet, ahead) = if self.street { (Vec3::new(131.2, 0.0, -4.0), Vec3::new(0.76, 0.0, 0.65)) } else { (Vec3::new(33.0, 0.0, -24.6), Vec3::NEG_X) };
        let floor = if self.street { shop::ground_height(feet.x, feet.z) } else { 0.0 };
        let feet = ctx.world.raycast(feet.with_y(floor + 1.4), Vec3::NEG_Y, 4.0).map_or(feet, |hit| hit.point) + Vec3::Y * 0.02;
        let player = Player::spawn(ctx, feet, (-ahead.x).atan2(-ahead.z));
        player.train(ctx);
        self.player = Some(player);
        self.began = None;
        self.seen.clear();
    }

    /// Looks at everybody who ought to be moving, and counts those who aren't.
    fn look(&mut self, ctx: &Context) {
        let Some(shop) = &self.shop else { return };
        let now = ctx.time;
        let busy = shop.busy(ctx);
        self.seen.retain(|k, _| busy.iter().any(|b| b.0 == *k));
        let mut still: BTreeMap<(&'static str, String), usize> = BTreeMap::new();
        for (k, who, what) in busy {
            let limbs = ctx.limbs(who);
            let Some(&at) = limbs.first() else { continue };
            let seen = self.seen.entry(k).or_insert_with(|| Seen { who, at, since: now, limbs: limbs.clone(), stirred: now, told: false });
            if (at - seen.at).with_y(0.0).length() > GETS || seen.who != who {
                (seen.at, seen.since, seen.who, seen.told) = (at, now, who, false);
            }
            if seen.limbs.len() != limbs.len() || seen.limbs.iter().zip(&limbs).any(|(a, b)| a.distance(*b) > STIRS) {
                (seen.limbs, seen.stirred) = (limbs, now);
            }
            for (kind, since) in [("a statue", seen.stirred), ("getting nowhere", seen.since)] {
                if now - since < STILL {
                    continue;
                }
                *still.entry((kind, what.clone())).or_default() += 1;
                let tally = self.tallies.entry((self.part, kind, what.clone())).or_default();
                tally.longest = tally.longest.max(now - since);
                if !tally.who.contains(&k) {
                    tally.who.push(k);
                }
                if !seen.told && now - since > 3.0 {
                    seen.told = true;
                    let feet = match who {
                        Observer::Puppet(id) => ctx.puppet(id).map_or(at, |p| p.at()),
                        Observer::Human(_) => at - Vec3::Y * 0.9,
                    };
                    let inside = if ctx.world.inside_fixed(feet + Vec3::Y * 0.45).is_some() { ", inside something" } else { "" };
                    println!("  {now:.1} s: {k}, {what}, {kind} for 3 s at {feet:.1}{inside}");
                }
            }
        }
        for ((kind, what), count) in still {
            let tally = self.tallies.get_mut(&(self.part, kind, what)).unwrap();
            tally.most = tally.most.max(count);
        }
    }

    /// Shoots whoever's nearest and in plain sight.
    fn shoot(&mut self, ctx: &mut Context) {
        let eye = ctx.camera.position;
        let clear = |at: Vec3| ctx.world.raycast_filtered(eye, (at - eye).normalize(), at.distance(eye), |_, b| b.kind == glengine::physics::BodyKind::Static).is_none();
        let nearest = ctx.puppets().map(|(_, p)| p.at() + Vec3::Y * 1.15).filter(|&at| at.distance(eye) > 1.0 && at.distance(eye) < 60.0 && clear(at)).min_by(|a, b| a.distance(eye).total_cmp(&b.distance(eye)));
        let Some(at) = nearest else { return println!("  {:.1} s: nobody in sight to shoot", ctx.time) };
        let way = (at - eye).normalize();
        ctx.fire(&R556, eye + way * 0.7, way, 1.0);
    }

    fn say(&self) {
        let until = |part: usize| PARTS.get(part).map_or("after that", |p| p.0);
        println!("still for over {STILL} s who ought not to be:");
        for ((part, kind, what), tally) in &self.tallies {
            println!("  {}: {} {what}, {kind}, {} at once at most, up to {:.1} s: {:?}", until(*part), tally.who.len(), tally.most, tally.longest, &tally.who[..tally.who.len().min(12)]);
        }
        println!("in all: {} statues", self.statues());
    }

    fn statues(&self) -> usize {
        self.tallies.iter().filter(|(k, _)| k.1 == "a statue").map(|(_, t)| t.who.len()).sum()
    }
}

impl Game for Still {
    fn hidden(&self) -> bool {
        std::env::var_os("GLENGINE_SHOW").is_none()
    }

    fn start(&mut self, ctx: &mut Context) {
        ctx.repeat(1, 1);
        ctx.pretend_grabbed();
        self.open(ctx);
    }

    fn update(&mut self, ctx: &mut Context, dt: f32) {
        let Some(mut player) = self.player.take() else { return };
        let me = player.human;
        if let Some(shop) = &mut self.shop {
            shop.update(ctx, dt, Some(me));
        }
        player.update(ctx, Intent::default(), dt);
        self.player = Some(player);
        let began = *self.began.get_or_insert(ctx.time);
        let at = ctx.time - began;
        self.look(ctx);
        let part = PARTS.iter().position(|p| at < p.1).unwrap_or(PARTS.len());
        if part != self.part {
            self.part = part;
            println!("{at:.0} s: {}", self.shop.as_ref().unwrap().people.report(ctx));
        }
        if part == 1 && at > PARTS[0].1 + self.shot * 0.8 && self.shot < 6.0 || part == PARTS.len() && at > PARTS[4].1 + EVERY * (self.shot - 5.0) {
            self.shot += 1.0;
            self.shoot(ctx);
        }
        if at > 40.0 && !self.pictured {
            self.pictured = true;
            ctx.renderer.screenshot(self.dir.join("still.bmp"));
        }
        if self.ran < self.again && at > 35.0 {
            self.ran += 1;
            self.say();
            println!("start again");
            (self.part, self.shot) = (0, 0.0);
            self.tallies.clear();
            return self.open(ctx);
        }
        if at > if self.long { LONG } else { PARTS[PARTS.len() - 1].1 } {
            self.say();
            println!("{}", ctx.timings.report().lines().next().unwrap_or_default());
            ctx.quit();
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// In the shop, its cafe and the High Street, with shots fired halfway through.
    #[test]
    fn nobody_who_ought_to_move_stands_like_a_statue() {
        Context::with_hidden(|ctx| {
            let mut run = Still::new(PathBuf::new(), std::iter::empty());
            run.open(ctx);
            ctx.camera.position = Vec3::new(33.0, 1.65, -24.6);
            for frame in 0..40 * 60 {
                ctx.time += 1.0 / 60.0;
                run.shop.as_mut().unwrap().update(ctx, 1.0 / 60.0, None);
                ctx.step_physics(1.0 / 60.0);
                run.look(ctx);
                if (900..1100).contains(&frame) && frame % 40 == 0 {
                    run.part = 1;
                    run.shoot(ctx);
                }
            }
            run.say();
            assert!(run.tallies.keys().any(|k| k.0 == 1 && k.2.contains("running")) || run.shop.as_ref().unwrap().people.report(ctx).contains("away"));
            assert_eq!(run.statues(), 0);
        });
    }
}
