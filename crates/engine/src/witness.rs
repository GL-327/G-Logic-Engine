//! Who knows what's been done to whom. A blow, a death or a body lying about is only known to somebody who sees it or hears it, or
//! who comes across what's left of it; nobody else is told anything. What's done is kept as a `Deed`, for a game to read, and what
//! anybody comes to know is `News`, for it to act on. There are no rules here about what they do then.
//!
//! Looking costs a line through the world for each pair of eyes and thing to be seen, so only a few are looked at in a step, those
//! who are near enough and face the right way, turn and turn about: with a shop full of people everybody's been asked within a
//! tenth of a second or so.

use crate::ballistics::Action;
use crate::context::Context;
use crate::folk::AlarmKind;
use crate::human::{self, Human, Person};
use crate::items::ItemKind;
use crate::puppet::PuppetId;
use glam::Vec3;
use glengine_physics::BodyKind;
use std::collections::VecDeque;

/// Lines through the world in a step, and how many pairs of eyes are asked about at most.
const LOOKS: usize = 3;
const ASKED: usize = 24;
/// How far off somebody being hurt is made out, a body on the floor and a pool of blood, m, and how far round from where somebody
/// faces they notice things (the cosine of 75 degrees: more or less what the eye takes in without turning).
const SEES: f32 = 26.0;
const SEES_LYING: f32 = 16.0;
const SEES_BLOOD: f32 = 7.0;
const TAKES_IN: f32 = 0.26;
/// Nearer than this they notice whichever way they face, m.
const BESIDE: f32 = 1.6;
/// How long a blow can be seen for, s: whoever turns round just after it sees who's standing over them.
const LASTS: f32 = 1.2;
/// Blows on the same person closer together than this are one deed, s.
const ONE_DEED: f32 = 45.0;
/// What a wall, a shelf or a floor between takes off how far a noise carries.
const MUFFLED: f32 = 0.45;
/// Blood smaller than this is a nosebleed, m³, and pools nearer to each other than this are one, m.
const A_LOT: f32 = 6.0e-5;
const ONE_POOL: f32 = 1.5;

/// Somebody who can know something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Observer {
    Puppet(PuppetId),
    /// By their place in `Context::humans`.
    Human(usize),
}

/// Something done to somebody, and what's known of it.
#[derive(Clone, Debug)]
pub struct Deed {
    pub number: u32,
    /// Whoever it was done to, by their place in `Context::humans` and by who they are: once they're gone from the world somebody
    /// else may have their place.
    pub victim: usize,
    pub who: Person,
    /// Whoever did it, if anybody did, and what with: "kitchen knife", "5.56 rifle", "bare hands".
    pub by: Option<usize>,
    pub with: String,
    /// Where they were and when it began, s of `Context::time`.
    pub at: Vec3,
    pub when: f32,
    /// When they died of it and where, and what of.
    pub died: Option<(f32, Vec3, &'static str)>,
    /// Everybody who saw it done, and whether each saw who did it.
    pub seen: Vec<(Observer, bool)>,
    /// Who first came across them afterwards, where and when.
    pub found: Option<(Observer, Vec3, f32)>,
    /// Everybody who's seen them lying there.
    known: Vec<Observer>,
}

impl Deed {
    /// Whether anybody could say who did it.
    pub fn doer_seen(&self) -> bool {
        self.seen.iter().any(|s| s.1)
    }

    fn of(&self, victim: usize, human: &Human) -> bool {
        self.victim == victim && self.who.seed == human.person.seed
    }

    /// Whether anybody at all knows of it.
    pub fn known(&self) -> bool {
        !self.seen.is_empty() || self.found.is_some()
    }
}

/// What somebody's just come to know.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Learnt {
    /// Saw somebody hurt, by number of the deed, and whether they saw who did it.
    Saw { deed: u32, doer: bool },
    /// Heard a bang, a blow or a cry, and not what it was.
    Heard { bang: bool },
    /// Saw who was firing.
    Shooting { by: usize },
    /// Came across somebody lying dead or out cold; `first` if nobody had.
    Found { deed: u32, first: bool },
    /// Came across a good deal of blood.
    Blood { first: bool },
}

#[derive(Clone, Copy, Debug)]
pub struct News {
    pub number: u64,
    pub time: f32,
    pub who: Observer,
    pub at: Vec3,
    pub learnt: Learnt,
}

/// Something that can be noticed for a while.
#[derive(Clone, Copy)]
enum Sign {
    Act { deed: u32, by: Option<usize> },
    /// Somebody firing a gun.
    Shooting { by: usize },
    /// How far it carries, m, and who made it, who needn't be told.
    Noise { carries: f32, bang: bool, by: Option<usize> },
}

struct Notice {
    sign: Sign,
    at: Vec3,
    until: f32,
    /// Who's been asked about it.
    asked: Vec<Observer>,
}

/// A good deal of blood in one place.
struct Pool {
    at: Vec3,
    seen: Vec<Observer>,
}

#[derive(Default)]
pub(crate) struct Knowledge {
    deeds: Vec<Deed>,
    news: VecDeque<News>,
    told: u64,
    notices: Vec<Notice>,
    pools: Vec<Pool>,
    /// How much blood there was when the pools were last looked for, and when.
    spilt: f32,
    looked: f32,
    alarms: u64,
    /// Who's been seen firing a gun, and who they are.
    shooters: Vec<(usize, u64)>,
    /// Whose turn it is to look about.
    turn: usize,
}

impl Context {
    /// Everything that's been done to anybody, oldest first.
    pub fn deeds(&self) -> &[Deed] {
        &self.knowledge.deeds
    }

    /// What people have come to know since the news numbered `after`, oldest first.
    pub fn news(&self, after: u64) -> Vec<News> {
        self.knowledge.news.iter().filter(|n| n.number > after).copied().collect()
    }

    /// Whether anybody could point to `h` as having hurt somebody or fired a gun.
    pub fn suspected(&self, h: usize) -> bool {
        let Some(human) = self.humans.get(h) else { return false };
        self.knowledge.deeds.iter().any(|d| d.by == Some(h) && d.doer_seen()) || self.knowledge.shooters.contains(&(h, human.person.seed))
    }

    /// How far a noise like this carries, and lets whoever's near enough hear it.
    fn heard(&mut self, at: Vec3, carries: f32, bang: bool, by: Option<usize>) {
        self.knowledge.notices.push(Notice { sign: Sign::Noise { carries, bang, by }, at, until: self.time + LASTS, asked: Vec::new() });
    }
}

/// What somebody did it with, and how far the sound of that carries, m: a shot's across the shop, a hammer's a few aisles and a
/// knife's hardly any way. Estimates.
fn weapon(ctx: &Context, by: Option<usize>) -> (String, f32) {
    let Some(by) = by else { return ("something".into(), 8.0) };
    let held = ctx.items.iter().find(|i| i.holder(ctx) == Some(by));
    match held.map(|i| i.kind) {
        Some(ItemKind::Gun(gun)) if !matches!(gun.action, Action::Tool(_)) => (gun.name.into(), 45.0),
        Some(ItemKind::Gun(gun)) => (gun.name.into(), 14.0),
        Some(ItemKind::Tool(tool)) => (tool.name.into(), if tool.sharp() { 4.0 } else { 9.0 }),
        _ => ("bare hands".into(), 6.0),
    }
}

/// Takes in what's been done since the last step.
fn take_in(ctx: &mut Context) {
    let after = ctx.knowledge.alarms;
    let alarms: Vec<_> = ctx.alarms.iter().filter(|a| a.number > after).copied().collect();
    for alarm in alarms {
        ctx.knowledge.alarms = alarm.number;
        match alarm.kind {
            AlarmKind::Bang => {
                ctx.heard(alarm.at, 45.0, true, alarm.by);
                if let Some(by) = alarm.by {
                    let until = ctx.time + LASTS;
                    ctx.knowledge.notices.push(Notice { sign: Sign::Shooting { by }, at: alarm.at, until, asked: Vec::new() });
                }
            }
            // somebody who can cry out does, and it's heard further than what made them
            AlarmKind::Cry => ctx.heard(alarm.at, 13.0, false, alarm.by),
            AlarmKind::Blow(victim) => {
                let (with, carries) = weapon(ctx, alarm.by);
                let deed = begin(ctx, victim, alarm.by, with, alarm.at);
                let until = ctx.time + LASTS;
                ctx.knowledge.notices.push(Notice { sign: Sign::Act { deed, by: alarm.by }, at: alarm.at, until, asked: Vec::new() });
                if carries < 20.0 {
                    ctx.heard(alarm.at, carries, false, alarm.by);
                }
            }
        }
    }
    // the dead, of a wound that was given them a while ago as much as of one just now
    for h in 0..ctx.humans.len() {
        let human = &ctx.humans[h];
        if human.gone || human.vitals.alive || ctx.knowledge.deeds.iter().any(|d| d.of(h, human) && d.died.is_some()) {
            continue;
        }
        let cause = human.vitals.failing().unwrap_or("not known");
        let at = human::part(ctx, h, 0).map_or(Vec3::ZERO, |(_, hips)| hips.position);
        let deed = begin(ctx, h, None, "not known".into(), at);
        let time = ctx.time;
        if let Some(deed) = ctx.knowledge.deeds.iter_mut().find(|d| d.number == deed) {
            deed.died = Some((time, at, cause));
        }
    }
}

/// The deed a blow belongs to: a new one, unless they were at it already.
fn begin(ctx: &mut Context, victim: usize, by: Option<usize>, with: String, at: Vec3) -> u32 {
    let time = ctx.time;
    let human = &ctx.humans[victim];
    let deeds = &mut ctx.knowledge.deeds;
    if let Some(deed) = deeds.iter_mut().rev().find(|d| d.of(victim, human) && (by.is_none() || d.by == by) && (by.is_none() || time - d.when < ONE_DEED)) {
        return deed.number;
    }
    let number = deeds.last().map_or(1, |d| d.number + 1);
    // whoever did it doesn't find them
    let known = by.map(Observer::Human).into_iter().collect();
    deeds.push(Deed { number, victim, who: human.person.clone(), by, with, at, when: time, died: None, seen: Vec::new(), found: None, known });
    number
}

/// Where there's a good deal of blood, looked for again when there's more of it, and forgotten where it's been wiped up.
fn find_pools(ctx: &mut Context) {
    if ctx.time - ctx.knowledge.looked < 1.5 {
        return;
    }
    ctx.knowledge.looked = ctx.time;
    let spilt = ctx.gore.spilt();
    if (spilt - ctx.knowledge.spilt).abs() < 0.2 * A_LOT {
        return;
    }
    ctx.knowledge.spilt = spilt;
    let mut found: Vec<(Vec3, f32)> = Vec::new();
    for (at, volume) in ctx.gore.lying() {
        match found.iter_mut().find(|(p, _)| p.distance_squared(at) < ONE_POOL * ONE_POOL) {
            Some((_, sum)) => *sum += volume,
            None => found.push((at, volume)),
        }
    }
    let before = std::mem::take(&mut ctx.knowledge.pools);
    ctx.knowledge.pools = found
        .into_iter()
        .filter(|f| f.1 > A_LOT)
        .map(|(at, _)| {
            // everybody once: pools near each other take on each other's, and would again each time there's more blood
            let mut seen: Vec<Observer> = Vec::new();
            for &who in before.iter().filter(|p| p.at.distance_squared(at) < 4.0 * ONE_POOL * ONE_POOL).flat_map(|p| &p.seen) {
                if !seen.contains(&who) {
                    seen.push(who);
                }
            }
            Pool { at, seen }
        })
        .collect();
}

/// Everybody who could notice something, with their eyes and which way they face. Whoever's being played is a player's to speak for.
fn observers(ctx: &Context) -> Vec<Observer> {
    let awake = |h: &usize| {
        let human = &ctx.humans[*h];
        !human.gone && !human.limp && human.vitals.conscious && human.steadied.is_none()
    };
    ctx.puppets().map(|(id, _)| Observer::Puppet(id)).chain((0..ctx.humans.len()).filter(awake).map(Observer::Human)).collect()
}

fn eyes(ctx: &Context, who: Observer) -> Option<(Vec3, Vec3)> {
    match who {
        Observer::Puppet(id) => ctx.puppet(id).map(|p| (p.eye(), p.ahead())),
        Observer::Human(h) => human::part(ctx, h, 3).map(|(_, head)| (head.position, head.rotation * Vec3::Z)),
    }
}

/// Whether nothing that stays put is between two places. People, trolleys and glass aren't in the way.
fn clear(ctx: &Context, from: Vec3, to: Vec3) -> bool {
    let way = to - from;
    let far = way.length();
    ctx.world.raycast_filtered(from, way / far.max(1e-4), (far - 0.25).max(0.0), |body, b| {
        b.kind == BodyKind::Static && !ctx.object_of(body).and_then(|id| ctx.objects.get(id)).is_some_and(|o| o.destructible.is_some_and(|d| d.is_glass()))
    }).is_none()
}

fn tell(ctx: &mut Context, who: Observer, at: Vec3, learnt: Learnt) {
    let time = ctx.time;
    let knowledge = &mut ctx.knowledge;
    knowledge.told += 1;
    if knowledge.news.len() == 256 {
        knowledge.news.pop_front();
    }
    knowledge.news.push_back(News { number: knowledge.told, time, who, at, learnt });
}

/// One step of everybody noticing what there is to notice.
pub(crate) fn step(ctx: &mut Context) {
    take_in(ctx);
    find_pools(ctx);
    let time = ctx.time;
    ctx.knowledge.notices.retain(|n| time < n.until);
    // who's lying where they can be found
    let lying: Vec<(u32, usize, Vec3)> = ctx
        .knowledge
        .deeds
        .iter()
        .filter_map(|d| {
            let human = ctx.humans.get(d.victim).filter(|h| d.of(d.victim, h) && !h.gone && !h.stowed && (h.limp || !h.vitals.alive))?;
            let (_, chest) = human::part(ctx, d.victim, 2).filter(|_| human.parts.len() > 2)?;
            Some((d.number, d.victim, chest.position + Vec3::Y * 0.12))
        })
        .collect();
    if ctx.knowledge.notices.is_empty() && lying.is_empty() && ctx.knowledge.pools.is_empty() {
        return;
    }
    let all = observers(ctx);
    let mut looks = LOOKS;
    for _ in 0..ASKED.min(all.len()) {
        if looks == 0 {
            break;
        }
        ctx.knowledge.turn = (ctx.knowledge.turn + 1) % all.len();
        let who = all[ctx.knowledge.turn];
        let Some((eye, ahead)) = eyes(ctx, who) else { continue };
        let faces = |at: Vec3, far: f32| {
            let to = at - eye;
            let away = to.length();
            away < far && (away < BESIDE || to.dot(ahead) > TAKES_IN * away)
        };
        for k in 0..ctx.knowledge.notices.len() {
            let notice = &ctx.knowledge.notices[k];
            let (sign, at) = (notice.sign, notice.at);
            if notice.asked.contains(&who) || looks == 0 {
                continue;
            }
            match sign {
                Sign::Noise { carries, bang, by } => {
                    let away = eye.distance(at);
                    if away < carries && by.is_none_or(|by| who != Observer::Human(by)) {
                        // near enough to be heard through a wall it needn't be asked whether there is one
                        let through = away < carries * MUFFLED;
                        looks -= !through as usize;
                        if through || clear(ctx, eye, at) {
                            tell(ctx, who, at, Learnt::Heard { bang });
                        }
                    }
                }
                Sign::Shooting { by } => {
                    let Some(chest) = human::part(ctx, by, 2).map(|(_, chest)| chest.position) else { continue };
                    if who == Observer::Human(by) || !faces(chest, SEES) {
                        continue;
                    }
                    looks -= 1;
                    if !clear(ctx, eye, chest) {
                        continue;
                    }
                    let shooter = (by, ctx.humans[by].person.seed);
                    if !ctx.knowledge.shooters.contains(&shooter) {
                        ctx.knowledge.shooters.push(shooter);
                    }
                    tell(ctx, who, chest, Learnt::Shooting { by });
                }
                Sign::Act { deed, by } => {
                    let Some(victim) = ctx.knowledge.deeds.iter().find(|d| d.number == deed).map(|d| d.victim) else { continue };
                    // it isn't seen by whoever it's done to, or by whoever does it
                    if who == Observer::Human(victim) || by.is_some_and(|by| who == Observer::Human(by)) || !faces(at, SEES) {
                        continue;
                    }
                    looks -= 1;
                    if !clear(ctx, eye, at) {
                        continue;
                    }
                    let doer = by.and_then(|by| human::part(ctx, by, 2)).map(|(_, chest)| chest.position).is_some_and(|chest| {
                        looks = looks.saturating_sub(1);
                        clear(ctx, eye, chest)
                    });
                    if let Some(deed) = ctx.knowledge.deeds.iter_mut().find(|d| d.number == deed) {
                        deed.seen.push((who, doer));
                        deed.known.push(who);
                    }
                    tell(ctx, who, at, Learnt::Saw { deed, doer });
                }
            }
            ctx.knowledge.notices[k].asked.push(who);
        }
        for &(number, victim, at) in &lying {
            let known = ctx.knowledge.deeds.iter().find(|d| d.number == number).is_none_or(|d| d.known.contains(&who));
            if known || looks == 0 || who == Observer::Human(victim) || !faces(at, SEES_LYING) {
                continue;
            }
            looks -= 1;
            if !clear(ctx, eye, at) {
                continue;
            }
            let mut first = false;
            if let Some(deed) = ctx.knowledge.deeds.iter_mut().find(|d| d.number == number) {
                deed.known.push(who);
                first = deed.found.is_none() && deed.seen.is_empty();
                deed.found.get_or_insert((who, at, time));
            }
            tell(ctx, who, at, Learnt::Found { deed: number, first });
        }
        for k in 0..ctx.knowledge.pools.len() {
            let pool = &ctx.knowledge.pools[k];
            let (at, first) = (pool.at + Vec3::Y * 0.05, pool.seen.is_empty());
            if looks == 0 || pool.seen.contains(&who) || !faces(at, SEES_BLOOD) {
                continue;
            }
            looks -= 1;
            if clear(ctx, eye, at) {
                ctx.knowledge.pools[k].seen.push(who);
                tell(ctx, who, at, Learnt::Blood { first });
            }
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::build::Build;
    use glengine_physics::{Body, Shape};
    use glengine_render::Material;

    fn go_on(ctx: &mut Context, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            ctx.step_physics(1.0 / 60.0);
            ctx.time += 1.0 / 60.0;
        }
    }

    fn block(ctx: &mut Context, middle: Vec3, half: Vec3) {
        ctx.spawn(Body::new_static(Shape::cuboid(half)).with_position(middle), Material::CONCRETE);
    }

    /// Somebody at the origin, killed there by whoever stands over them.
    fn a_killing(ctx: &mut Context) -> (usize, usize) {
        block(ctx, Vec3::new(0.0, -0.5, 0.0), Vec3::new(30.0, 0.5, 30.0));
        let victim = human::spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
        let by = human::spawn_human(ctx, Vec3::new(0.0, 0.0, 1.0), 3.1, 1.8, 80.0);
        (victim, by)
    }

    fn kill(ctx: &mut Context, victim: usize, by: usize) {
        ctx.alarm(AlarmKind::Blow(victim), Some(by), Vec3::Y * 1.2);
        ctx.humans[victim].vitals.die("bled out");
    }

    fn passer_by(ctx: &mut Context, at: Vec3, facing: f32) -> PuppetId {
        ctx.spawn_puppet(Person::new(Build::MAN, 1.75, 4), at, facing)
    }

    /// Who'd seen each pool was once written down again for every pool near it, until there was no room for it all.
    #[test]
    fn whoever_sees_blood_run_together_is_remembered_once() {
        Context::with_hidden(|ctx| {
            block(ctx, Vec3::new(0.0, -0.5, 0.0), Vec3::new(30.0, 0.5, 30.0));
            passer_by(ctx, Vec3::new(0.0, 0.0, -6.0), 0.0);
            for _ in 0..12 {
                for k in 0..5 {
                    ctx.gore.spill(Vec3::new(1.7 * k as f32 - 3.4, 0.0, 0.0), 2.0e-4);
                }
                go_on(ctx, 1.6);
            }
            let seen: Vec<usize> = ctx.knowledge.pools.iter().map(|p| p.seen.len()).collect();
            assert!(seen.len() > 2 && seen.iter().any(|&n| n > 0), "nobody saw any: {seen:?}");
            assert!(seen.iter().all(|&n| n <= 1), "{seen:?}");
        });
    }

    #[test]
    fn a_death_nobody_sees_is_news_to_nobody_till_the_body_is_found() {
        Context::with_hidden(|ctx| {
            let (victim, by) = a_killing(ctx);
            // whoever did it has their back to it by the time anybody looks, and it's all behind a wall
            block(ctx, Vec3::new(0.0, 1.5, -5.0), Vec3::new(8.0, 1.5, 0.1));
            passer_by(ctx, Vec3::new(0.0, 0.0, -12.0), 0.0);
            go_on(ctx, 0.3);
            kill(ctx, victim, by);
            go_on(ctx, 3.0);
            human::retire(ctx, by);
            let deed = ctx.deeds()[0].clone();
            assert!(deed.victim == victim && deed.by == Some(by) && deed.died.is_some() && !deed.known(), "{deed:?}");
            assert!(ctx.news(0).is_empty(), "{:?}", ctx.news(0));
            assert!(!ctx.suspected(by));
            // somebody comes round the end of the wall
            let finder = passer_by(ctx, Vec3::new(1.0, 0.0, 7.0), 3.1);
            go_on(ctx, 3.0);
            let news = ctx.news(0);
            assert!(news.len() == 1 && news[0].who == Observer::Puppet(finder) && matches!(news[0].learnt, Learnt::Found { first: true, .. }), "{news:?}");
            assert!(ctx.deeds()[0].found.is_some() && !ctx.deeds()[0].doer_seen());
        });
    }

    #[test]
    fn whoever_faces_it_sees_who_did_it_and_whoever_has_their_back_to_it_hears() {
        Context::with_hidden(|ctx| {
            let (victim, by) = a_killing(ctx);
            let sees = passer_by(ctx, Vec3::new(8.0, 0.0, 0.0), -1.57);
            let hears = passer_by(ctx, Vec3::new(-4.0, 0.0, 0.0), -1.57);
            go_on(ctx, 0.3);
            kill(ctx, victim, by);
            go_on(ctx, 0.9);
            let news = ctx.news(0);
            let of = |who: PuppetId| news.iter().filter(|n| n.who == Observer::Puppet(who)).map(|n| n.learnt).collect::<Vec<_>>();
            assert!(of(sees).iter().any(|l| matches!(l, Learnt::Saw { doer: true, .. })), "{news:?}");
            assert_eq!(of(hears), vec![Learnt::Heard { bang: false }]);
            assert!(ctx.suspected(by));
        });
    }
}
