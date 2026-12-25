//! What people make of trouble, from what they saw, heard or felt. The body still answers to Player.

use crate::context::Context;
use crate::human::{self, Human};
use crate::injury::Harm;
use crate::items::{Item, ItemKind};
use crate::player::{arm_works, can_act, can_stand, can_strike, Hands, Intent, Player, Strike};
use glam::{Quat, Vec2, Vec3};
use glengine_physics::{BodyHandle, Rng};
use std::f32::consts::{PI, TAU};

const SIGHT: f32 = 25.0;
const CONE: f32 = 0.5736; // cos 55 degrees
const MEMORY: f32 = 6.0;
/// How far ahead walking looks for something in the way, and how far either side of the middle it keeps clear, m.
/// Two strides, and shoulders with a little to spare.
const LOOK: f32 = 3.0;
const CLEARANCE: f32 = 0.3;
/// How long a gun has to stay pointed at someone before they take it as aimed at them, s.
const AIMED_FOR: f32 = 0.5;
/// How fast they turn walking about their business, rad/s: a half turn in about a second and a half.
const WALKING_TURN: f32 = 2.2;
/// How fast walking and running go (m/s) at full stick, from `Player::walk`.
const WALK_SPEED: f32 = 1.8;
const RUN_SPEED: f32 = 5.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Temper {
    Bold,
    Wary,
    Timid,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mood {
    #[default]
    Routine,
    Startled,
    Fighting,
    Fleeing,
    Cowering,
    Surrendering,
    Tending,
    Unconscious,
}

#[derive(Clone, Copy)]
pub(crate) enum AlarmKind {
    Blow(usize),
    Bang,
    Cry,
}

#[derive(Clone, Copy)]
pub(crate) struct Alarm {
    pub number: u64,
    pub time: f32,
    pub kind: AlarmKind,
    pub by: Option<usize>,
    pub at: Vec3,
}

#[derive(Clone, Copy)]
struct Threat {
    by: Option<usize>,
    at: Vec3,
    seen: Option<Vec3>,
    heard_or_seen: f32,
    notice: Notice,
    armed: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Notice {
    Cry,
    Bang,
    Saw,
    Felt,
}

pub struct Folk {
    player: Player,
    pub temper: Temper,
    pub mood: Mood,
    /// Someone carrying a weapon for their own defence might leave well alone.
    pub only_if_attacked: bool,
    rng: Rng,
    reaction: f32,
    ready: f32,
    nerve: f32,
    threat: Option<Threat>,
    alarms: u64,
    injuries: usize,
    was_armed: bool,
    move_at: f32,
    stroke: Option<f32>,
    side: f32,
    aim_phase: f32,
    /// The way picked a moment ago for a heading: when, the heading and the way.
    course: Option<(f32, Vec3, Vec3)>,
    /// When they last had to go round something, so a detour keeps its side until it's done.
    detoured: f32,
    /// How far off a person who's in the way is, and how long they've stood for them.
    in_the_way: Option<f32>,
    waited: f32,
    /// Where they were and when, to know if they've been getting nowhere.
    anchor: (Vec3, f32),
    scan_at: f32,
    /// Who's had a gun on them, and since when.
    menaced: Option<(usize, f32)>,
    /// How far the weapon in hand has been lowered by their own doing (see `Player::swing`).
    carry: Vec2,
    /// Someone they hold a grudge against and know the whereabouts of.
    pub hunting: Option<usize>,
    /// When they last shouted at whoever has hold of them.
    shouted: f32,
}

impl Folk {
    pub fn new(ctx: &mut Context, human: usize, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let temper = [Temper::Bold, Temper::Wary, Temper::Timid][(rng.next_u64() % 3) as usize];
        let ahead = human::part(ctx, human, 0).map_or(Vec3::Z, |(_, body)| body.rotation * Vec3::Z);
        Self {
            player: Player::from_human(ctx, human, yaw(ahead)),
            temper,
            mood: Mood::Routine,
            only_if_attacked: false,
            reaction: reaction_time(&mut rng),
            nerve: rng.range(-0.09, 0.09),
            side: if rng.f32() < 0.5 { -1.0 } else { 1.0 },
            aim_phase: rng.range(0.0, TAU),
            rng,
            ready: 0.0,
            threat: None,
            alarms: ctx.alarms.back().map_or(0, |last| last.number),
            injuries: ctx.humans[human].injuries.len(),
            was_armed: false,
            move_at: 0.0,
            stroke: None,
            course: None,
            detoured: f32::NEG_INFINITY,
            in_the_way: None,
            waited: 0.0,
            anchor: (Vec3::ZERO, 0.0),
            scan_at: 0.0,
            menaced: None,
            carry: Vec2::ZERO,
            hunting: None,
            shouted: f32::NEG_INFINITY,
        }
    }

    pub fn human(&self) -> usize {
        self.player.human
    }

    pub fn opponent(&self) -> Option<usize> {
        self.threat?.by
    }

    pub fn last_seen(&self) -> Option<Vec3> {
        self.threat?.seen
    }

    pub fn position(&self, ctx: &Context) -> Option<Vec3> {
        Some(human::part(ctx, self.human(), 0)?.1.position)
    }

    pub fn take(&mut self, ctx: &mut Context, item: Item) {
        self.player.take(ctx, item);
        self.carry = Vec2::ZERO;
    }

    /// `business` is the direction they'd be walking in if left alone.
    pub fn update(&mut self, ctx: &mut Context, business: Vec3, dt: f32) {
        let me = self.human();
        let Some(human) = ctx.humans.get(me) else { return };
        if !can_act(human) {
            self.mood = Mood::Unconscious;
            self.threat = None;
            self.stroke = None;
            self.alarms = ctx.alarms.back().map_or(0, |last| last.number);
            self.injuries = human.injuries.len();
            self.player.act(ctx, Intent::default(), dt, false);
            return;
        }
        let (Some(at), Some(eye)) = (self.position(ctx), self.player.eye_position(ctx)) else { return };
        self.notice(ctx, eye);
        let step = dt * ctx.time_scale;
        let item = self.player.held.filter(|i| arm_works(human, 1) && i.holder(ctx) == Some(me));
        let armed = item.is_some_and(|i| match i.kind {
            ItemKind::Gun(_) => self.player.rounds > 0,
            ItemKind::Tool(_) => i.left_grip.is_none() || arm_works(human, 0),
            ItemKind::CarKey(_) => false,
        });
        let disarmed = self.was_armed && !armed;
        let threat = self.threat;
        self.mood = if let Some(burning) = crate::fire::burning_for(ctx, me) {
            // on fire, people run in a panic and then drop to the ground to put it out
            if burning < crate::fire::RUNS_FOR { Mood::Fleeing } else { Mood::Tending }
        } else if ctx.time < self.ready && threat.is_some() {
            Mood::Startled
        } else if poorly(human) {
            Mood::Tending
        } else if let Some(threat) = threat {
            let distance = (threat.at - at).with_y(0.0).length();
            if self.mood == Mood::Surrendering && distance < 5.0 {
                Mood::Surrendering
            } else {
                let choice = choose(self.temper, self.nerve, human, threat, armed, disarmed, distance);
                if choice == Mood::Fighting && self.only_if_attacked && threat.notice < Notice::Felt {
                    Mood::Fleeing
                } else {
                    choice
                }
            }
        } else {
            self.was_armed = false;
            Mood::Routine
        };
        self.was_armed |= armed;
        let mut intent = Intent::default();
        let to = threat.map_or(Vec3::ZERO, |t| t.at - eye);
        let ahead = to.with_y(0.0).normalize_or(self.player.look().with_y(0.0));
        match self.mood {
            Mood::Startled => self.turn(to, step),
            Mood::Routine => {
                if business.length_squared() > 0.001 {
                    let dir = business.with_y(0.0).normalize_or_zero();
                    let way = self.round_obstacle(ctx, at, dir);
                    // stand for someone in the way a moment, then step round them
                    if self.in_the_way.is_some_and(|gap| gap < 1.3) && self.waited < 1.2 {
                        self.waited += step;
                        self.turn(dir, step);
                    } else if way != Vec3::ZERO {
                        intent.walk = self.follow(way, step) * business.length().min(1.0);
                    }
                    self.unstick(ctx, at);
                }
            }
            Mood::Fighting => {
                if item.is_some() && !armed {
                    self.player.drop_it(ctx);
                }
                intent = self.fight(ctx, at, eye, to, item.filter(|_| armed), step);
            }
            Mood::Fleeing => {
                let way = self.round_obstacle(ctx, at, -ahead);
                if way == Vec3::ZERO {
                    self.mood = Mood::Cowering;
                    intent.crouch = true;
                    intent.hands = Hands::Cover;
                } else {
                    intent.walk = self.follow(way, step);
                    intent.run = true;
                    if (ctx.time * 1.2 + self.aim_phase).sin() > 0.45 {
                        intent.glance = Some(to.normalize_or_zero());
                    }
                }
            }
            Mood::Cowering | Mood::Surrendering => {
                if item.is_some() {
                    self.player.drop_it(ctx);
                }
                self.turn(to, step);
                intent.crouch = self.mood == Mood::Cowering;
                intent.hands = if intent.crouch { Hands::Cover } else { Hands::Up };
            }
            Mood::Tending => {
                if item.is_some() {
                    self.player.drop_it(ctx);
                }
                ctx.humans[me].mind.stance = crate::mind::Stance::Down;
                intent.crouch = true;
            }
            Mood::Unconscious => {}
        }
        if self.mood == Mood::Routine && intent.walk.y > 0.1 && item.is_some_and(|i| matches!(i.kind, ItemKind::Gun(_))) {
            // `Player::reach` only lowers a gun for a run, so run with the stick eased back to a walking pace
            intent.run = true;
            intent.walk *= WALK_SPEED / RUN_SPEED;
        }
        let one_handed = item.is_some_and(|i| matches!(i.kind, ItemKind::Tool(_)) && i.left_grip.is_none());
        if one_handed && matches!(self.mood, Mood::Routine | Mood::Startled) {
            // hung down at the right side, tip a little forward, the way it's carried walking
            let delta = (carrying() - self.carry).clamp_length_max(3.0 * dt);
            self.carry += delta;
            intent.swing = true;
            intent.mouse = delta;
        } else {
            self.carry *= (-dt / 0.2).exp();
        }
        if self.mood != Mood::Fighting {
            self.stroke = None;
            self.player.cease_striking();
            self.move_at = ctx.time;
        }
        if ctx.humans[me].gripped_by.is_some() {
            self.minds_being_held(ctx, me, eye, &mut intent);
        }
        self.player.act(ctx, intent, dt, false);
    }

    /// Taken hold of, the bold turn on whoever it is and the timid try to pull away; anybody else goes where they're led, on their
    /// feet. They all shout about it.
    fn minds_being_held(&mut self, ctx: &mut Context, me: usize, eye: Vec3, intent: &mut Intent) {
        const SHOUTS_EVERY: f32 = 1.6;
        ctx.humans[me].resists = matches!(self.mood, Mood::Fighting | Mood::Fleeing);
        match self.mood {
            // it's a tug and not a run, with somebody on their arm
            Mood::Fleeing => {
                intent.run = false;
                intent.walk *= 0.7;
            }
            Mood::Cowering | Mood::Surrendering | Mood::Startled => (intent.crouch, intent.hands) = (false, Hands::Free),
            _ => {}
        }
        if ctx.time - self.shouted > SHOUTS_EVERY {
            self.shouted = ctx.time;
            ctx.alarm(AlarmKind::Cry, Some(me), eye);
        }
    }

    fn notice(&mut self, ctx: &Context, eye: Vec3) {
        let me = self.human();
        let person = &ctx.humans[me];
        let look = human::part(ctx, me, 3).map_or(self.player.look(), |(_, head)| head.rotation * Vec3::Z);
        let see = |h| self.sight(ctx, eye, look, h);
        let now = ctx.time;
        let mut threat = self.threat.filter(|t| now - t.heard_or_seen < MEMORY);
        if let Some(old) = &mut threat {
            if let Some(by) = old.by {
                if !ctx.humans.get(by).is_some_and(can_act) {
                    threat = None;
                } else if let Some(at) = see(by) {
                    old.at = at;
                    old.seen = Some(at);
                    old.armed = armed_with(ctx, by);
                    old.heard_or_seen = now;
                }
            }
        }
        for alarm in ctx.alarms.iter().filter(|a| a.number > self.alarms && now - a.time < 1.0 && a.by != Some(me)) {
            let source = alarm.by.and_then(see);
            let (notice, at, armed) = match alarm.kind {
                AlarmKind::Blow(h) if h == me => {
                    let felt = person.mind.threat.map_or(alarm.at, |from| eye + from * 2.0);
                    let heard = threat.filter(|t| t.by == alarm.by && now - t.heard_or_seen < 1.0);
                    (Notice::Felt, source.or(heard.map(|t| t.at)).unwrap_or(felt), alarm.by.is_some_and(|by| armed_with(ctx, by)))
                }
                AlarmKind::Blow(h) if see(h).is_some() => (Notice::Saw, source.unwrap_or(alarm.at), source.is_some() && alarm.by.is_some_and(|by| armed_with(ctx, by))),
                AlarmKind::Bang if eye.distance_squared(alarm.at) < 40.0 * 40.0 => (Notice::Bang, source.unwrap_or(alarm.at), true),
                AlarmKind::Cry if eye.distance_squared(alarm.at) < 16.0 * 16.0 => (Notice::Cry, alarm.at, false),
                _ => continue,
            };
            if threat.is_some_and(|t| t.notice > notice || (t.notice == notice && t.by.is_some() && source.is_none() && alarm.by != t.by)) {
                continue;
            }
            let by = if notice == Notice::Felt || (notice > Notice::Cry && source.is_some()) { alarm.by } else { None };
            let seen = source.filter(|_| by.is_some()).or_else(|| threat.filter(|t| t.by == by).and_then(|t| t.seen));
            threat = Some(Threat { by, at, seen, heard_or_seen: alarm.time, notice, armed });
        }
        if now >= self.scan_at {
            let menace = self.armed_and_coming(ctx, eye, &see);
            self.scan_at = now + 0.15;
            // a gun swinging past isn't one aimed: it has to stay on them
            let held_on = menace.filter(|&(m, steady)| {
                let since = self.menaced.filter(|&(who, _)| Some(who) == m.by).map_or(now, |m| m.1);
                self.menaced = m.by.map(|who| (who, since));
                !steady || now - since >= AIMED_FOR
            });
            if menace.is_none() {
                self.menaced = None;
            }
            if let Some((menace, _)) = held_on.filter(|(m, _)| threat.is_none_or(|t| t.by == m.by || t.notice < Notice::Saw)) {
                threat = Some(menace);
            }
        }
        if let Some(prey) = self.hunting {
            match human::part(ctx, prey, 2).filter(|(_, chest)| ctx.humans.get(prey).is_some_and(can_act) && chest.position.distance(eye) < 40.0) {
                Some((_, chest)) => {
                    let at = chest.position;
                    threat = Some(Threat { by: Some(prey), at, seen: Some(at), heard_or_seen: now, notice: Notice::Saw, armed: armed_with(ctx, prey) });
                }
                None => self.hunting = None,
            }
        }
        if let Some((by, at)) = person.gripped_by.and_then(|by| Some((by, human::part(ctx, by, 2)?.1.position))) {
            threat = Some(Threat { by: Some(by), at, seen: Some(at), heard_or_seen: now, notice: Notice::Felt, armed: armed_with(ctx, by) });
        }
        if person.injuries[self.injuries.min(person.injuries.len())..].iter().any(|i| i.harm != Harm::Bruised) {
            if let Some(from) = person.mind.threat.filter(|_| threat.is_none_or(|t| t.notice < Notice::Felt)) {
                let to = eye + from * 2.0;
                threat = Some(Threat { by: None, at: to, seen: None, heard_or_seen: now, notice: Notice::Felt, armed: false });
            }
        }
        if self.threat.is_none_or(|old| now - old.heard_or_seen >= MEMORY) && threat.is_some() {
            self.ready = now + self.reaction;
        }
        self.threat = threat;
        self.alarms = ctx.alarms.back().map_or(0, |last| last.number);
        self.injuries = person.injuries.len();
    }

    /// Someone they can see with a gun pointed their way, or running at them with a blade, and whether that has to
    /// go on a moment before it counts.
    fn armed_and_coming(&self, ctx: &Context, eye: Vec3, see: &impl Fn(usize) -> Option<Vec3>) -> Option<(Threat, bool)> {
        let me = self.human();
        ctx.items.iter().find_map(|&item| {
            let who = item.holder(ctx).filter(|&who| who != me && ctx.humans.get(who).is_some_and(can_act))?;
            let at = see(who)?;
            let from_them = (eye - at).normalize_or_zero();
            let menacing = match item.kind {
                ItemKind::Gun(_) => {
                    let body = ctx.world.body(ctx.objects.get(item.object)?.body?)?;
                    at.distance(eye) < 15.0 && (body.rotation * Vec3::Z).dot(from_them) > 0.995
                }
                ItemKind::Tool(_) => at.distance(eye) < 6.0 && human::part(ctx, who, 0)?.1.linear_velocity.dot(from_them) > 2.2,
                ItemKind::CarKey(_) => false,
            };
            menacing.then_some((Threat { by: Some(who), at, seen: Some(at), heard_or_seen: ctx.time, notice: Notice::Saw, armed: true }, matches!(item.kind, ItemKind::Gun(_))))
        })
    }

    fn sight(&self, ctx: &Context, eye: Vec3, look: Vec3, who: usize) -> Option<Vec3> {
        let (_, chest) = human::part(ctx, who, 2)?;
        let delta = chest.position - eye;
        let distance = delta.length();
        (distance <= SIGHT && look.dot(delta) >= distance * CONE && self.clear(ctx, eye, chest.position, Some(who))).then_some(chest.position)
    }

    fn clear(&self, ctx: &Context, from: Vec3, to: Vec3, who: Option<usize>) -> bool {
        let delta = to - from;
        ctx.world.raycast_filtered(from, delta.normalize_or_zero(), delta.length(), |body, _| !self.owns(ctx, body))
            .is_none_or(|hit| who.is_some() && ctx.object_of(hit.body).and_then(|id| ctx.human_of(id)) == who)
    }

    fn owns(&self, ctx: &Context, body: BodyHandle) -> bool {
        ctx.object_of(body).is_some_and(|id| {
            ctx.humans[self.human()].parts.contains(&id)
                || self.player.held.is_some_and(|i| id == i.object || Some(id) == i.end)
        })
    }

    fn turn(&mut self, towards: Vec3, step: f32) {
        self.turn_at(towards, step, 6.0);
    }

    /// Turns the head and body round towards `towards`, at most `rate` rad/s about the vertical.
    fn turn_at(&mut self, towards: Vec3, step: f32, rate: f32) {
        let Some(way) = towards.try_normalize() else { return };
        let off = (yaw(way) - self.player.yaw + PI).rem_euclid(TAU) - PI;
        self.player.yaw += off.clamp(-rate * step, rate * step);
        let off = way.y.clamp(-1.0, 1.0).asin().clamp(-1.2, 1.2) - self.player.pitch;
        self.player.pitch += off.clamp(-4.0 * step, 4.0 * step);
    }

    fn follow(&mut self, way: Vec3, step: f32) -> Vec2 {
        if way == Vec3::ZERO {
            return Vec2::ZERO;
        }
        // walking, they swing round at about a stride's pace: faster flings what's in their hands
        self.turn_at(way, step, if self.mood == Mood::Routine { WALKING_TURN } else { 6.0 });
        if self.player.look().with_y(0.0).dot(way.normalize_or_zero()) > 0.9 { Vec2::Y } else { Vec2::ZERO }
    }

    /// How far they can go along `way` before something solid is in the way, up to `LOOK`, and whether it's a person.
    /// Little loose things don't count: they are kicked aside.
    fn room(&self, ctx: &Context, at: Vec3, way: Vec3) -> (f32, bool) {
        let across = way.cross(Vec3::Y) * CLEARANCE;
        let mut nearest: Option<(f32, BodyHandle)> = None;
        for height in [-0.5, 0.35] {
            for side in [-1.0, -0.5, 0.0, 0.5, 1.0] {
                let from = at + Vec3::Y * height + across * side;
                let hit = ctx.world.raycast_filtered(from, way, LOOK, |handle, body| {
                    (!body.is_dynamic() || body.mass() > 8.0) && !self.owns(ctx, handle)
                });
                if let Some(hit) = hit.filter(|h| nearest.is_none_or(|(d, _)| h.distance < d)) {
                    nearest = Some((hit.distance, hit.body));
                }
            }
        }
        nearest.map_or((LOOK, false), |(distance, body)| (distance, ctx.object_of(body).and_then(|id| ctx.human_of(id)).is_some()))
    }

    /// The way to go for `away`, which is straight at it if that's open, and if not round whatever's in the way: to
    /// the side that's nearer open, kept to until it's behind them. Nothing if there's no way at all.
    fn round_obstacle(&mut self, ctx: &Context, at: Vec3, away: Vec3) -> Vec3 {
        let Some(away) = away.with_y(0.0).try_normalize() else { return Vec3::ZERO };
        if let Some(&(_, _, way)) = self.course.as_ref().filter(|c| ctx.time - c.0 < 0.1 && c.1.dot(away) > 0.995) {
            return way;
        }
        let way = self.find_way(ctx, at, away);
        self.course = Some((ctx.time, away, way));
        way
    }

    fn find_way(&mut self, ctx: &Context, at: Vec3, away: Vec3) -> Vec3 {
        let (room, person) = self.room(ctx, at, away);
        self.in_the_way = person.then_some(room);
        if !person || room >= LOOK {
            self.waited = 0.0;
        }
        if room >= LOOK {
            return away;
        }
        let now = ctx.time;
        let turned = |angle: f32| Quat::from_rotation_y(angle) * away;
        let open = |this: &Self, side: f32| (1..=7).map(|step| step as f32 * 0.3).find(|&angle| this.room(ctx, at, turned(angle * side)).0 >= LOOK);
        if now - self.detoured > 3.0 {
            // the side that's open soonest, the last one chosen if neither is
            let (here, there) = (open(self, self.side), open(self, -self.side));
            if there.is_some_and(|there| here.is_none_or(|here| there < here - 0.01)) {
                self.side = -self.side;
            }
        }
        self.detoured = now;
        for side in [self.side, -self.side] {
            if let Some(angle) = open(self, side) {
                self.side = side;
                return turned(angle * side);
            }
        }
        Vec3::ZERO
    }

    /// Someone who's gone nowhere for a few seconds, wanting to, tries the other side.
    fn unstick(&mut self, ctx: &Context, at: Vec3) {
        if (at - self.anchor.0).with_y(0.0).length() > 0.6 {
            self.anchor = (at, ctx.time);
        } else if ctx.time - self.anchor.1 > 3.0 {
            self.side = -self.side;
            self.detoured = ctx.time;
            self.course = None;
            self.anchor = (at, ctx.time);
        }
    }

    fn fight(&mut self, ctx: &mut Context, at: Vec3, eye: Vec3, to: Vec3, item: Option<Item>, step: f32) -> Intent {
        let human = &ctx.humans[self.human()];
        let pain = human.mind.pain;
        let moving = human::part(ctx, self.human(), 0).map_or(0.0, |(_, hip)| hip.linear_velocity.length());
        let now = ctx.time;
        let flat = to.with_y(0.0);
        let gap = flat.length();
        let visible = self.opponent().is_some_and(|who| {
            let look = human::part(ctx, self.human(), 3).map_or(self.player.look(), |(_, head)| head.rotation * Vec3::Z);
            self.sight(ctx, eye, look, who).is_some()
        });
        let mut intent = Intent { hands: Hands::Guard, ..Default::default() };

        if item.is_none() && gap > 0.9 {
            if let Some((weapon, spot)) = self.nearby_weapon(ctx, at, eye) {
                if at.distance(spot) < 1.25 {
                    ctx.humans[self.human()].crouch(1.0);
                    self.take(ctx, weapon);
                    self.move_at = now + 0.45;
                    intent.crouch = true;
                    return intent;
                }
                let way = self.round_obstacle(ctx, at, (spot - at).with_y(0.0).normalize_or_zero());
                intent.walk = self.follow(way, step);
                return intent;
            }
        }

        let walk_local = |player: &Player, way: Vec3| -> Vec2 {
            let look_ahead = player.look().with_y(0.0).normalize_or(Vec3::Z);
            let look_right = look_ahead.cross(Vec3::Y).normalize_or(Vec3::X);
            Vec2::new(way.dot(look_right), way.dot(look_ahead))
        };

        if let Some(gun) = item.filter(|i| matches!(i.kind, ItemKind::Gun(_))) {
            let error = 0.025 + 0.003 * gap + 0.09 * pain + 0.028 * moving;
            let wave = now * 4.3 + self.aim_phase;
            let right = flat.normalize_or_zero().cross(Vec3::Y);
            let aim = to.normalize_or_zero() + (right * wave.sin() + Vec3::Y * (wave * 1.39).cos()) * error;
            self.turn(aim, step);
            if visible {
                intent.aim = true;
                intent.crouch = now + 0.15 < self.move_at && gap > 5.0;
                intent.walk = if gap < 4.5 {
                    let back = self.round_obstacle(ctx, at, -flat.normalize_or_zero());
                    if back != Vec3::ZERO { walk_local(&self.player, back) } else { Vec2::NEG_Y }
                } else if gap > 14.0 {
                    let way = self.round_obstacle(ctx, at, flat.normalize_or_zero());
                    if way != Vec3::ZERO { walk_local(&self.player, way) } else { Vec2::ZERO }
                } else {
                    Vec2::X * self.side * 0.7
                };
                let lined_up = ctx.objects.get(gun.object).and_then(|o| ctx.world.body(o.body?)).is_some_and(|body| {
                    (body.rotation * Vec3::Z).dot(self.player.look()) > 0.98
                        && self.clear(ctx, body.to_world(gun.tip), eye + to, self.opponent())
                });
                if lined_up && now >= self.move_at {
                    intent.pulled = true;
                    intent.trigger = true;
                    self.move_at = now + self.rng.range(0.53, 0.95);
                }
            } else if gap > 1.0 {
                let way = self.round_obstacle(ctx, at, flat.normalize_or_zero());
                if way != Vec3::ZERO {
                    intent.walk = self.follow(way, step);
                }
            }
            return intent;
        }

        // Fists reach a little higher from the shoulder than the eyes do from the head.
        self.turn(flat + Vec3::Y * (to.y + 0.23), step);
        let tool = item.and_then(|i| if let ItemKind::Tool(tool) = i.kind { Some(tool) } else { None });
        let punch = [0, 1].into_iter().any(|h| can_strike(human, Strike::Punch, h));
        let kick = tool.is_none() && (gap > 0.73 || !punch) && can_strike(human, Strike::Kick, 1);
        let strike = if kick { Some(Strike::Kick) } else { punch.then_some(Strike::Punch) };
        let reach = tool.map_or(if kick { 0.96 } else { 0.83 }, |t| 0.66 + t.tip * 0.75);
        let (sweet_min, sweet_max) = tool.map_or(
            (0.55, reach),
            |t| ((0.85 + t.tip * 0.35).clamp(1.12, 1.28), (0.95 + t.tip * 0.82).clamp(1.25, 1.75)),
        );
        if self.stroke.is_none() && visible && gap <= sweet_max && gap >= 0.55 && now >= self.move_at && (tool.is_some() || strike.is_some()) {
            if tool.is_some() {
                self.stroke = Some(now);
                intent.cut = true;
            } else {
                intent.strike = strike;
            }
            self.move_at = now + self.rng.range(0.8, 1.16);
        }
        if let Some(began) = self.stroke {
            let elapsed = now - began;
            if elapsed >= 0.6 {
                self.stroke = None;
            } else {
                // stood to it till it's landed: swung by the arms alone, anything light got there too slowly to do any harm
                return intent;
            }
        }
        intent.walk = if gap < sweet_min {
            let back = self.round_obstacle(ctx, at, -flat.normalize_or_zero());
            if back != Vec3::ZERO { walk_local(&self.player, back) } else { Vec2::new(self.side * 0.4, -0.85) }
        } else if now + 0.52 < self.move_at {
            Vec2::ZERO
        } else if gap > reach.min(sweet_max) {
            // they close to where the blow lands, not to the edge of where one might: they used to overrun that
            // edge by half a meter stopping, and were in reach by accident
            let way = self.round_obstacle(ctx, at, flat.normalize_or_zero());
            if way != Vec3::ZERO { walk_local(&self.player, way) } else { Vec2::ZERO }
        } else {
            Vec2::X * self.side * 0.85
        };
        intent
    }

    fn nearby_weapon(&self, ctx: &Context, at: Vec3, eye: Vec3) -> Option<(Item, Vec3)> {
        let human = &ctx.humans[self.human()];
        if !arm_works(human, 1) {
            return None;
        }
        ctx.items.iter().filter_map(|&item| {
            let useful = match item.kind {
                ItemKind::Gun(_) => item.rounds > 0 && !self.only_if_attacked,
                ItemKind::Tool(_) => item.left_grip.is_none() || arm_works(human, 0),
                ItemKind::CarKey(_) => false,
            };
            let spot = ctx.world.body(ctx.objects.get(item.object)?.body?)?.position;
            let gap = at.distance_squared(spot);
            if !useful || gap >= 3.0 * 3.0 || !item.available(ctx) {
                return None;
            }
            let delta = spot - eye;
            let clear = ctx.world.raycast_filtered(eye, delta.normalize_or_zero(), delta.length(), |body, _| {
                !self.owns(ctx, body) && ctx.object_of(body).is_none_or(|id| id != item.object && Some(id) != item.end)
            }).is_none();
            clear.then_some((gap, item, spot))
        }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, item, spot)| (item, spot))
    }
}

/// Where a one-handed weapon hangs walking, as the swing it's held at (rad, see `Player::swing`): out to the right and
/// down. Found by walking people: at -0.5 down a sword is held out level, at -0.78 it hangs straight down and its tip
/// reaches the ground; this leaves it slanting down and out, tip a third of a metre up. Two-handed ones are left in the
/// guard they come with: hung from the hands they drag.
impl Context {
    /// Whether somebody's in a state to do anything, and means to get somewhere or at somebody.
    pub fn is_up_and_about(&self, folk: &Folk) -> bool {
        self.humans.get(folk.human()).is_some_and(can_act) && matches!(folk.mood, Mood::Routine | Mood::Fighting | Mood::Fleeing)
    }
}

fn carrying() -> Vec2 {
    Vec2::new(0.7, -0.65)
}

fn yaw(way: Vec3) -> f32 {
    (-way.x).atan2(-way.z)
}

fn reaction_time(rng: &mut Rng) -> f32 {
    rng.range(0.2, 0.5)
}

fn poorly(human: &Human) -> bool {
    !can_stand(human) || human.mind.pain > 0.72 || human.vitals.pressure < 75.0 || human.vitals.brain_oxygen < 0.8
}

fn choose(temper: Temper, nerve: f32, human: &Human, threat: Threat, armed: bool, disarmed: bool, gap: f32) -> Mood {
    if !can_act(human) {
        return Mood::Unconscious;
    }
    if poorly(human) {
        return Mood::Tending;
    }
    if gap < 4.0 && (disarmed || (threat.armed && !armed && human.mind.pain > 0.38 + nerve)) {
        return Mood::Surrendering;
    }
    let courage = match temper {
        Temper::Bold => 0.82,
        Temper::Wary => 0.42,
        Temper::Timid => 0.05,
    } + nerve;
    let odds = human.mind.pain * 0.55 + if armed { -0.27 } else { 0.0 }
        + if threat.armed { 0.42 } else { 0.0 } + if threat.notice < Notice::Felt { 0.19 } else { 0.0 };
    let can_fight = armed || can_strike(human, Strike::Kick, 1) || [0, 1].into_iter().any(|h| can_strike(human, Strike::Punch, h));
    if can_fight && threat.by.is_some() && temper != Temper::Timid && courage > odds && (temper == Temper::Bold || armed) {
        Mood::Fighting
    } else if (threat.armed && gap < 2.8) || (temper == Temper::Wary && gap < 1.3) {
        Mood::Cowering
    } else {
        Mood::Fleeing
    }
}

fn armed_with(ctx: &Context, who: usize) -> bool {
    ctx.items.iter().any(|&i| !matches!(i.kind, ItemKind::CarKey(_)) && i.holder(ctx) == Some(who))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attacker() -> Threat {
        Threat { by: Some(1), at: Vec3::Z, seen: Some(Vec3::Z), heard_or_seen: 0.0, notice: Notice::Felt, armed: false }
    }

    #[cfg(windows)]
    #[test]
    fn taken_by_the_wrist_the_bold_turn_on_them_the_timid_get_away_and_the_wary_come_along() {
        use glengine_physics::{Body, Shape};
        for (temper, mood) in [(Temper::Bold, Mood::Fighting), (Temper::Timid, Mood::Fleeing), (Temper::Wary, Mood::Cowering)] {
            Context::with_hidden(|ctx| {
                ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(20.0, 0.5, 20.0))).with_position(Vec3::NEG_Y * 0.5), glengine_render::Material::CONCRETE);
                let mut player = Player::spawn(ctx, Vec3::ZERO, 0.0);
                player.train(ctx);
                let other = human::spawn_human(ctx, Vec3::NEG_Z * 0.9, 0.0, 1.75, 75.0);
                let mut folk = Folk::new(ctx, other, 7);
                (folk.temper, folk.nerve) = (temper, 0.0);
                let mut go_on = |ctx: &mut Context, folk: &mut Folk, seconds: f32, walk: Vec2| {
                    for _ in 0..(seconds * 60.0) as usize {
                        player.update(ctx, Intent { walk, ..Default::default() }, 1.0 / 60.0);
                        folk.update(ctx, Vec3::ZERO, 1.0 / 60.0);
                        ctx.step_physics(1.0 / 60.0);
                        ctx.time += 1.0 / 60.0;
                    }
                    player.grabs(ctx)
                };
                go_on(ctx, &mut folk, 0.5, Vec2::ZERO);
                let wrist = ctx.objects.get(ctx.humans[other].parts[8]).unwrap().body.unwrap();
                let at = ctx.world.body(wrist).unwrap().position;
                assert!(crate::grab::take_hold(ctx, 0, wrist, at, PI));
                go_on(ctx, &mut folk, 0.9, Vec2::ZERO);
                assert_eq!(folk.mood, mood, "{temper:?}");
                assert!(ctx.scares(0).iter().any(|s| s.by == Some(other)), "{temper:?}: not a word");
                let from = folk.position(ctx).unwrap();
                match temper {
                    Temper::Timid => assert!(!go_on(ctx, &mut folk, 5.0, Vec2::ZERO), "they never got away"),
                    Temper::Wary => {
                        assert!(go_on(ctx, &mut folk, 3.0, Vec2::NEG_Y), "they came loose");
                        let came = folk.position(ctx).unwrap();
                        assert!(came.distance(from) > 1.5 && came.y > 0.8, "they came {:.1} m and are {:.2} m up", came.distance(from), came.y);
                    }
                    Temper::Bold => {}
                }
            });
        }
    }

    #[test]
    fn the_bold_fight_the_wary_duck_and_the_timid_run() {
        let human = Human::unhurt();
        let decide = |temper| choose(temper, 0.0, &human, attacker(), false, false, 1.0);
        assert_eq!(decide(Temper::Bold), Mood::Fighting);
        assert_eq!(decide(Temper::Wary), Mood::Cowering);
        assert_eq!(decide(Temper::Timid), Mood::Fleeing);
    }

    #[test]
    fn a_disarmed_person_can_surrender() {
        let mut threat = attacker();
        threat.armed = true;
        assert_eq!(choose(Temper::Bold, 0.0, &Human::unhurt(), threat, false, true, 2.0), Mood::Surrendering);
    }

    #[test]
    fn missing_arms_cannot_punch_and_broken_legs_put_an_end_to_fighting() {
        let mut human = Human::unhurt();
        human.grip = [0.0; 2];
        assert!((0..2).all(|side| !can_strike(&human, Strike::Punch, side)));
        assert!(can_strike(&human, Strike::Kick, 1));
        human.legs[0] = false;
        assert!(!can_strike(&human, Strike::Kick, 1));
        assert_eq!(choose(Temper::Bold, 0.0, &human, attacker(), false, false, 1.0), Mood::Tending);
    }

    #[test]
    fn they_do_not_punch_with_a_cut_arm() {
        let mut human = Human::unhurt();
        human.injure(human.skin_of(13), Harm::Cut, 0.0);
        assert!(!can_strike(&human, Strike::Punch, 1));
        assert!(can_strike(&human, Strike::Punch, 0));
    }

    #[test]
    fn an_unconscious_person_cannot_choose_or_strike() {
        let mut human = Human::unhurt();
        human.vitals.conscious = false;
        assert_eq!(choose(Temper::Bold, 0.0, &human, attacker(), true, false, 1.0), Mood::Unconscious);
        assert!(!can_strike(&human, Strike::Punch, 1));
    }

    /// Level ground to walk on, and a person on it with `kind` in hand.
    #[cfg(windows)]
    fn person_with(ctx: &mut Context, at: Vec3, facing: f32, kind: Option<ItemKind>, seed: u64) -> Folk {
        let human = crate::spawn_human(ctx, at, facing, 1.75, 75.0);
        let mut folk = Folk::new(ctx, human, seed);
        if let Some(kind) = kind {
            let item = crate::items::spawn_item(ctx, kind, at + Vec3::Y * 1.1, Quat::from_rotation_y(facing));
            folk.take(ctx, item);
        }
        folk
    }

    #[cfg(windows)]
    fn level_ground(ctx: &mut Context) {
        use glengine_physics::{Body, Shape};
        ctx.clear();
        ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(80.0, 0.5, 80.0))).with_position(Vec3::NEG_Y * 0.5), glengine_render::Material::CONCRETE);
    }

    #[cfg(windows)]
    fn block(ctx: &mut Context, at: Vec3, half: Vec3) {
        use glengine_physics::{Body, Shape};
        ctx.spawn(Body::new_static(Shape::cuboid(half)).with_position(at + Vec3::Y * half.y), glengine_render::Material::CONCRETE);
    }

    /// One step of the world with each of `people` walking their `route`, back and forth.
    #[cfg(windows)]
    fn stroll(ctx: &mut Context, people: &mut [(Folk, [Vec3; 2], usize)], dt: f32) {
        for (folk, route, next) in people.iter_mut() {
            let Some(at) = folk.position(ctx) else { continue };
            if (route[*next] - at).with_y(0.0).length() < 1.2 {
                *next = 1 - *next;
            }
            folk.update(ctx, (route[*next] - at).with_y(0.0).normalize_or_zero() * 0.75, dt);
        }
        ctx.step_physics(dt);
        ctx.time += dt;
    }

    /// A minute of walking up and back past a wall or a car-sized box, six people to a scene, each with something
    /// different in hand.
    #[cfg(windows)]
    #[test]
    fn walkers_get_round_walls_and_cars_with_their_weapons_held_sensibly() {
        use crate::ballistics::GUNS;
        use crate::items::HAND_TOOLS;
        crate::context::tests::with_test_context(|ctx| {
            level_ground(ctx);
            let kinds = [None, Some(ItemKind::Tool(&HAND_TOOLS[1])), Some(ItemKind::Gun(&GUNS[4])), Some(ItemKind::Gun(&GUNS[1])), Some(ItemKind::Tool(&HAND_TOOLS[4])), Some(ItemKind::Tool(&HAND_TOOLS[2]))];
            let mut people = Vec::new();
            for (i, kind) in kinds.into_iter().enumerate() {
                let x = i as f32 * 8.0;
                block(ctx, Vec3::new(x, 0.0, 10.0), if i % 2 == 0 { Vec3::new(3.5, 1.0, 0.15) } else { Vec3::new(2.1, 0.7, 0.9) });
                people.push((person_with(ctx, Vec3::new(x, 0.0, 0.0), 0.0, kind, 7 + i as u64), [Vec3::new(x, 0.0, 0.0), Vec3::new(x, 0.0, 30.0)], 1));
            }
            let mut report = vec![(0.0f32, 0.0f32, 0.0f32, f32::MAX, 0u32, 0.0f32); people.len()];
            let mut last: Vec<_> = people.iter().map(|p| p.0.position(ctx).unwrap()).collect();
            let mut walked = vec![0.0f32; people.len()];
            let dt = 1.0 / 60.0;
            for k in 0..60 * 60 {
                stroll(ctx, &mut people, dt);
                for (i, (folk, _, _)) in people.iter().enumerate() {
                    let at = folk.position(ctx).unwrap();
                    let (furthest, down, stuck, lowest, crossings, hang) = &mut report[i];
                    *furthest = furthest.max(at.z);
                    if at.y < 0.6 {
                        *down += dt;
                    }
                    walked[i] += (at - last[i]).with_y(0.0).length();
                    last[i] = at;
                    if k % 300 == 299 {
                        if walked[i] < 0.6 {
                            *stuck += 5.0;
                        }
                        walked[i] = 0.0;
                    }
                    let Some(item) = folk.player.held else { continue };
                    assert_eq!(item.holder(ctx), Some(folk.human()), "person {i} lost their {} at {:.1} s, at {:?} mood {:?} pain {:.2}", item.kind.name(), ctx.time, folk.position(ctx), folk.mood, ctx.humans[folk.human()].mind.pain);
                    let body = ctx.objects.get(item.object).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).unwrap();
                    let (grip, tip) = (body.to_world(item.grip), body.to_world(item.tip));
                    *lowest = lowest.min(tip.y);
                    *hang += (tip.y - grip.y) * dt / 60.0;
                    let human = &ctx.humans[folk.human()];
                    let legs = [4, 5, 6, 10, 11, 12];
                    let through = ctx.world.raycast_filtered(grip, (tip - grip).normalize_or_zero(), grip.distance(tip), |b, _| {
                        ctx.object_of(b).is_some_and(|id| human.flesh.pieces.iter().any(|p| legs.contains(&p.segment) && p.object == id))
                    });
                    *crossings += through.is_some() as u32;
                }
            }
            for (i, (furthest, down, stuck, lowest, crossings, hang)) in report.into_iter().enumerate() {
                let what = kinds[i].map_or("nothing".into(), |k| k.name());
                assert!(furthest > 27.0, "{what} got to {furthest} m of 30");
                assert!(down == 0.0 && stuck == 0.0, "{what} was down {down} s, stuck {stuck} s");
                assert!(lowest > 0.08 && crossings == 0, "{what}: tip as low as {lowest}, through a leg {crossings} frames");
                // a one-handed blade hangs tip down, and a gun is never carried pointing up
                match kinds[i] {
                    Some(ItemKind::Tool(tool)) if tool.left_grip.is_none() => assert!(hang < -0.14, "{what}'s tip is {hang} m from the grip"),
                    Some(ItemKind::Gun(_)) => assert!(hang < 0.05, "{what}'s muzzle is {hang} m above the grip"),
                    _ => {}
                }
            }
        });
    }

    /// Two walkers in a lane a metre and a half wide, each going the other's way.
    #[cfg(windows)]
    #[test]
    fn people_meeting_head_on_pass_one_another() {
        crate::context::tests::with_test_context(|ctx| {
            level_ground(ctx);
            let mut people = vec![
                (person_with(ctx, Vec3::ZERO, 0.0, None, 1), [Vec3::ZERO, Vec3::new(0.0, 0.0, 20.0)], 1),
                (person_with(ctx, Vec3::new(0.0, 0.0, 20.0), std::f32::consts::PI, None, 2), [Vec3::new(0.0, 0.0, 20.0), Vec3::ZERO], 1),
            ];
            let dt = 1.0 / 60.0;
            let (mut closest, mut down) = (f32::MAX, 0.0);
            let (mut a_got_to, mut b_got_to) = (0.0f32, 20.0f32);
            for _ in 0..30 * 60 {
                stroll(ctx, &mut people, dt);
                let (a, b) = (people[0].0.position(ctx).unwrap(), people[1].0.position(ctx).unwrap());
                closest = closest.min(a.distance(b));
                down += ((a.y < 0.6) as u32 + (b.y < 0.6) as u32) as f32 * dt;
                (a_got_to, b_got_to) = (a_got_to.max(a.z), b_got_to.min(b.z));
            }
            assert!(down == 0.0 && closest > 0.4, "down {down} s, passed at {closest} m");
            assert!(a_got_to > 17.0 && b_got_to < 3.0, "got to {a_got_to} and {b_got_to}");
        });
    }

    /// A bang twelve metres off, as a shot or a blast: a moment frozen, then away from it, whichever it was.
    #[cfg(windows)]
    #[test]
    fn a_shot_or_a_blast_sends_the_timid_running() {
        for blast in [false, true] {
            crate::context::tests::with_test_context(|ctx| {
                level_ground(ctx);
                let mut folk = person_with(ctx, Vec3::ZERO, 0.0, None, 3);
                folk.temper = Temper::Timid;
                let stand = |ctx: &mut Context, folk: &mut Folk| {
                    folk.update(ctx, Vec3::ZERO, 1.0 / 60.0);
                    ctx.step_physics(1.0 / 60.0);
                    ctx.time += 1.0 / 60.0;
                };
                for _ in 0..60 {
                    stand(ctx, &mut folk);
                }
                let bang = Vec3::new(0.0, 0.3, -12.0);
                if blast {
                    ctx.explode(bang, 0.3);
                } else {
                    ctx.pull_trigger(&crate::ballistics::GUNS[1], bang, Vec3::NEG_X, Vec3::ZERO);
                }
                let mut moods = Vec::new();
                for k in 0..6 * 60 {
                    stand(ctx, &mut folk);
                    if k == 7 {
                        // 0.12 s on, before anyone can have decided anything
                        assert_eq!(folk.mood, Mood::Startled, "after the bang");
                    }
                    if moods.last() != Some(&folk.mood) {
                        moods.push(folk.mood);
                    }
                }
                let at = folk.position(ctx).unwrap();
                assert!(moods.contains(&Mood::Fleeing) && at.distance(bang) > 18.0, "{moods:?}, {at}");
            });
        }
    }

    /// Someone told to go for another with a pistol, and with a sword, three seconds' walk off.
    #[cfg(windows)]
    #[test]
    fn the_armed_and_hostile_shoot_and_cut_after_a_reaction_time() {
        use crate::items::HAND_TOOLS;
        for kind in [ItemKind::Gun(&crate::ballistics::GUNS[1]), ItemKind::Tool(&HAND_TOOLS[1])] {
            crate::context::tests::with_test_context(|ctx| {
                level_ground(ctx);
                let victim = crate::spawn_human(ctx, Vec3::new(0.0, 0.0, -6.0), 0.0, 1.75, 75.0);
                let mut hunter = person_with(ctx, Vec3::ZERO, std::f32::consts::PI, Some(kind), 5);
                hunter.temper = Temper::Bold;
                hunter.hunting = Some(victim);
                let rounds = hunter.player.rounds;
                let dt = 1.0 / 60.0;
                let (mut first, mut fired) = (None, 0);
                for k in 0..10 * 60 {
                    hunter.update(ctx, Vec3::ZERO, dt);
                    ctx.step_physics(dt);
                    ctx.time += dt;
                    let shots = rounds - hunter.player.rounds;
                    if shots > fired {
                        fired = shots;
                        first.get_or_insert(k as f32 * dt);
                    }
                }
                let hurt = ctx.humans[victim].injuries.len();
                match kind {
                    ItemKind::Gun(_) => assert!(first.is_some_and(|t| t >= 0.2) && fired >= 3, "first shot at {first:?}, {fired} fired"),
                    _ => assert!(hurt > 0, "{} never hurt them", kind.name()),
                }
            });
        }
    }

    /// Nobody who's trained as whoever's played is does it: anybody with a weapon and somebody right in front of them hits them.
    #[cfg(windows)]
    #[test]
    fn anybody_can_hit_somebody_right_in_front_of_them() {
        use crate::items::HAND_TOOLS;
        let mut missed = Vec::new();
        for name in ["crowbar", "dagger", "arming sword", "baseball bat", "machete", "hand axe"] {
            let tool = HAND_TOOLS.iter().find(|t| t.name == name).unwrap();
            for away in [0.7, 0.9, 1.1] {
                crate::context::tests::with_test_context(|ctx| {
                    level_ground(ctx);
                    let mut hunter = person_with(ctx, Vec3::ZERO, std::f32::consts::PI, Some(ItemKind::Tool(tool)), 5);
                    let victim = crate::spawn_human(ctx, Vec3::new(0.0, 0.0, -away), 0.0, 1.75, 75.0);
                    hunter.temper = Temper::Bold;
                    hunter.hunting = Some(victim);
                    let dt = 1.0 / 60.0;
                    let mut landed = false;
                    for _ in 0..4 * 60 {
                        hunter.update(ctx, Vec3::ZERO, dt);
                        ctx.step_physics(dt);
                        ctx.time += dt;
                        // walking into them bruises, so it's the weapon that has to have landed
                        landed |= if tool.sharp() { ctx.humans[victim].injuries.iter().any(|i| i.harm == crate::injury::Harm::Cut) } else { !ctx.thumped.is_empty() };
                    }
                    if !landed {
                        missed.push(format!("{name} at {away} m"));
                    }
                });
            }
        }
        assert!(missed.is_empty(), "never landed: {missed:?}");
    }

    #[test]
    fn nobody_reacts_in_less_than_two_tenths_of_a_second() {
        for seed in 0..200 {
            let delay = reaction_time(&mut Rng::new(seed));
            assert!((0.2..=0.5).contains(&delay));
        }
    }
}
