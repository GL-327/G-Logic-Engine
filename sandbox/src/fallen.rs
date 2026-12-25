//! `--fallen <dir> [street] [out|shot|cut] [how many, ...]`: what a step of the world costs with so many people put down at once, 1, 5,
//! 10 and 30 of them if it isn't said, one lot after the other: on open ground, or in the High Street. They're thrown off their feet,
//! or knocked out, shot or cut open where they stand, and left for 20 s. Says what a step went on as they fall, as they lie, and once
//! they've had time to come to rest or get up again, how much is still awake then and whose, and takes a picture at each. Then it goes
//! further and further off, with a picture at each distance and how many triangles were drawn there.

use crate::crowd::someone;
use crate::shop;
use glengine::glam::Vec3;
use glengine::physics::{BodyHandle, BodyKind, StepTimes};
use glengine::*;
use std::collections::HashMap;
use std::path::PathBuf;

/// Steps they're given to stand before they're put down, and which of the steps after that are counted together.
const STAND: usize = 60;
const SPANS: [(&str, usize, usize); 3] = [("falling", 0, 180), ("lying", 180, 600), ("after", 600, 1200)];
/// How far off they're seen from after that, m, each for this many steps.
const VIEWS: [f32; 5] = [4.5, 7.0, 12.0, 17.0, 30.0];
const VIEWED: usize = 75;

#[derive(Clone, Copy, PartialEq)]
enum How {
    Thrown,
    Out,
    Shot,
    Cut,
}

/// What one step went on, ms, and what there was in it.
struct Step {
    parts: [f32; 9],
    counts: [usize; 7],
}

const PARTS: [&str; 9] = ["step", "waking", "contacts", "setup", "solve", "after", "people", "puppets", "skin"];
const COUNTS: [&str; 7] = ["awake: theirs", "carried", "moved", "others", "contacts: own", "others", "joints"];

pub struct Fallen {
    dir: PathBuf,
    street: bool,
    how: How,
    lots: Vec<usize>,
    lot: usize,
    frame: usize,
    middle: Vec3,
    people: Vec<usize>,
    before: Timings,
    steps: Vec<Step>,
    shop: Option<shop::Shop>,
}

impl Fallen {
    pub fn new(dir: PathBuf, args: impl Iterator<Item = String>) -> Fallen {
        let args: Vec<String> = args.collect();
        let has = |name: &str| args.iter().any(|a| a == name);
        let how = if has("out") { How::Out } else if has("shot") { How::Shot } else if has("cut") { How::Cut } else { How::Thrown };
        let lots = args.iter().find_map(|a| a.split(',').map(|n| n.parse().ok()).collect::<Option<Vec<usize>>>()).unwrap_or(vec![1, 5, 10, 30]);
        Fallen { dir, street: has("street"), how, lots, lot: 0, frame: 0, middle: Vec3::ZERO, people: Vec::new(), before: Timings::default(), steps: Vec::new(), shop: None }
    }

    fn put_down(&self, ctx: &mut Context) {
        for (k, &h) in self.people.iter().enumerate() {
            let part = |ctx: &Context, segment: usize| ctx.objects.get(ctx.humans[h].parts[segment]).and_then(|o| o.body);
            let at = |ctx: &Context, segment: usize| part(ctx, segment).and_then(|b| ctx.world.body(b)).map_or(self.middle, |b| b.position);
            match self.how {
                // their feet taken from under them and their trunk thrown over
                How::Thrown => {
                    let way = [Vec3::Z, Vec3::NEG_Z, Vec3::X][k % 3];
                    for (segment, push) in [(2, 4.0), (3, 4.0), (6, -5.0), (12, -5.0), (5, -4.0), (11, -4.0)] {
                        if let Some(body) = part(ctx, segment).and_then(|b| ctx.world.body_mut(b)) {
                            body.linear_velocity += way * push;
                        }
                    }
                }
                How::Out => ctx.knock_out(h),
                How::Shot => {
                    for segment in [2, 1, [4, 10, 3][k % 3]] {
                        let to = at(ctx, segment);
                        let from = to + Vec3::new(0.3, 0.2, 0.7);
                        ctx.fire(&R556, from, (to - from).normalize(), 1.0);
                    }
                }
                How::Cut => {
                    let belly = at(ctx, 1);
                    let edge = |z: f32| [belly + Vec3::new(-0.35, 0.05, z), belly + Vec3::new(0.35, -0.03, z)];
                    ctx.chop(edge(0.5), edge(0.02), 260.0, 400.0);
                }
            }
        }
    }

    fn take_down(&mut self, ctx: &Context) {
        let ms = |part: fn(&Timings) -> f32| (part(&ctx.timings) - part(&self.before)) * 1e3;
        let phases: [fn(&StepTimes) -> f32; 5] = [|t| t.waking, |t| t.contacts, |t| t.setup, |t| t.solve, |t| t.after];
        let [waking, contacts, setup, solve, after] = phases.map(|part| (part(&ctx.timings.stepping) - part(&self.before.stepping)) * 1e3);
        let theirs = self.theirs(ctx);
        let whose = |b: BodyHandle| theirs.get(&b).copied();
        let mut counts = [0; 7];
        for &b in ctx.world.awake() {
            let body = ctx.world.body(b);
            let kind = match whose(b) {
                Some(_) => 0,
                None if body.is_some_and(|b| b.kind == BodyKind::Kinematic) => 2,
                None if ctx.world.has_joints(b) => 1,
                None => 3,
            };
            counts[kind] += 1;
        }
        for (a, b, ..) in ctx.world.touches() {
            counts[if whose(a).is_some() && whose(a) == whose(b) { 4 } else { 5 }] += 1;
        }
        counts[6] = (ctx.timings.stepping.joints - self.before.stepping.joints) as usize;
        self.steps.push(Step { parts: [waking + contacts + setup + solve + after, waking, contacts, setup, solve, after, ms(|t| t.people), ms(|t| t.puppets), ms(|t| t.skin)], counts });
    }

    /// Which of them each body's a part of.
    fn theirs(&self, ctx: &Context) -> HashMap<BodyHandle, usize> {
        self.people.iter().flat_map(|&h| ctx.humans[h].parts.iter().filter_map(move |&p| Some((ctx.objects.get(p)?.body?, h)))).collect()
    }

    fn say(&self, ctx: &Context, name: &str, from: usize, to: usize) {
        let steps = &self.steps[from..to.min(self.steps.len())];
        let part = |k: usize, share: f32| {
            let mut all: Vec<f32> = steps.iter().map(|s| s.parts[k]).collect();
            all.sort_by(f32::total_cmp);
            all[((all.len() - 1) as f32 * share) as usize]
        };
        let parts: Vec<String> = PARTS.iter().enumerate().map(|(k, name)| format!("{name} {:.2}/{:.2}/{:.1}", part(k, 0.5), part(k, 0.99), part(k, 1.0))).collect();
        let counts: Vec<String> = COUNTS.iter().enumerate().map(|(k, name)| format!("{name} {}", steps.iter().map(|s| s.counts[k]).sum::<usize>() / steps.len())).collect();
        println!("{} {name}: {}\n    {}", self.people.len(), parts.join(", "), counts.join(", "));
        let theirs = self.theirs(ctx);
        let up = |h: usize| ctx.humans[h].mind.stance == Stance::Up && !ctx.humans[h].limp;
        let awake = |h: usize| theirs.iter().filter(|&(&b, &of)| of == h && ctx.world.body(b).is_some_and(|b| !b.is_sleeping())).count();
        let (standing, lying): (Vec<usize>, Vec<usize>) = self.people.iter().partition(|&&h| up(h));
        let still = lying.iter().filter(|&&h| awake(h) == 0).count();
        let dead = lying.iter().filter(|&&h| !ctx.humans[h].vitals.alive).count();
        println!("    {} on their feet, {} down of whom {still} asleep and {dead} dead; {} pieces", standing.len(), lying.len(), theirs.len());
    }
}

impl Game for Fallen {
    fn hidden(&self) -> bool {
        std::env::var_os("GLENGINE_SHOW").is_none()
    }

    fn start(&mut self, ctx: &mut Context) {
        ctx.repeat(1, 1);
        if self.street {
            self.shop = Some(shop::build(ctx));
            self.middle = Vec3::new(160.9, shop::ground_height(160.9, 22.2), 22.2);
        } else {
            crate::build_plain(ctx);
        }
    }

    fn update(&mut self, ctx: &mut Context, dt: f32) {
        if let Some(shop) = &mut self.shop {
            shop.update(ctx, dt, None);
        }
        let Some(&count) = self.lots.get(self.lot) else { return ctx.quit() };
        if self.frame == 0 {
            let deep = (count as f32).sqrt().ceil() as usize;
            for k in 0..count {
                let aside = Vec3::new((k % deep) as f32 - 0.5 * (deep - 1) as f32, 0.0, (k / deep) as f32 - 0.5 * (deep - 1) as f32) * 1.3;
                let mut at = self.middle + aside;
                if self.street {
                    at.y = ctx.world.raycast(at.with_y(shop::ground_height(at.x, at.z) + 2.0), Vec3::NEG_Y, 5.0).map_or(at.y, |hit| hit.point.y);
                }
                self.people.push(spawn_person(ctx, at, k as f32, &someone(k)));
            }
            let away = 2.0 + deep as f32;
            crate::look_at(ctx, self.middle + Vec3::new(0.3 * away, 0.5 * away, away), self.middle + Vec3::Y * 0.3);
        }
        if self.frame > STAND {
            self.take_down(ctx);
        }
        self.before = ctx.timings;
        self.frame += 1;
        if self.frame == STAND {
            self.put_down(ctx);
        }
        for (name, from, to) in SPANS {
            if self.steps.len() == to {
                self.say(ctx, name, from, to);
                ctx.renderer.screenshot(self.dir.join(format!("fallen_{count}_{name}.bmp")));
            }
        }
        let since = self.steps.len().saturating_sub(SPANS[2].2);
        if let Some(&away) = VIEWS.get(since / VIEWED).filter(|_| since > 0) {
            crate::look_at(ctx, self.middle + Vec3::new(0.3, 0.45, 0.85).normalize() * away, self.middle + Vec3::Y * 0.3);
            if since % VIEWED == VIEWED - 1 {
                ctx.renderer.screenshot(self.dir.join(format!("fallen_{count}_from_{away:04.1}m.bmp")));
                println!("    from {away} m: {} thousand triangles, and {} thousand for shadows", ctx.renderer.drew().triangles[0] / 1000, ctx.renderer.drew().triangles[1] / 1000);
            }
        }
        if since > VIEWS.len() * VIEWED {
            for h in self.people.drain(..) {
                retire(ctx, h);
            }
            self.steps.clear();
            (self.lot, self.frame) = (self.lot + 1, 0);
        }
    }
}
