//! Taking hold of things with a bare hand: goods off a shelf, boxes, trolleys, doors, furniture and people, alive or dead, by
//! wherever they're looked at. The hand goes to the thing and is joined to it there, and what moves it is no more than an arm and
//! a back can pull with: light things are carried in front, heavy ones drag along the floor, and nothing flies.

use crate::context::{Context, ObjectId};
use crate::folk::AlarmKind;
use crate::human;
use crate::mind::Stance;
use crate::player::HANDS;
use crate::puppet::PuppetId;
use glam::{Quat, Vec3};
use glengine_physics::{BodyHandle, JointDesc, JointHandle};

/// How far from their eyes something can be taken hold of, m: an arm and a lean, and stooping for what's on the floor.
const REACHES: f32 = 1.45;
const STOOPS: f32 = 2.15;
/// What a grown man can pull along with both hands walking backwards, N, and hold out in front of him with one and with two
/// (Snook's tables put a pull kept up for a minute at 200 to 300 N; these are for someone fit in a hurry).
const DRAGS: f32 = 560.0;
/// The same of somebody who's on their feet, who comes along rather than be pulled over.
const LEADS: f32 = 170.0;
/// And of somebody pulling the other way.
const HOLDS_ON: f32 = 420.0;
/// How long they have to strain at it, this far off from where they're wanted, m, before the hand slips, s. Going with them saves it.
const SLIPS_AT: f32 = 0.22;
const SLIPS_IN: f32 = 1.3;
const LIFTS: [f32; 2] = [130.0, 330.0];
/// Heavier than this takes both hands, and than this isn't lifted, kg.
const ONE_HAND: f32 = 5.0;
pub(crate) const CARRIES: f32 = 27.0;
/// How long the arm takes to get there, s, and how near the hand has to be to close on it, m.
const GETS_THERE: f32 = 0.35;
const CLOSES: f32 = 0.09;
/// Clothes on a shop's floor drag about this much.
const DRAGGED: f32 = 0.32;
/// How fast an arm throws something light, m/s, and how hard it can at most, N·s.
const THROWS: f32 = 11.0;
const HEAVES: f32 = 34.0;

/// Something in the middle of the view that could be taken hold of.
#[derive(Clone, Debug)]
pub struct InReach {
    pub at: Vec3,
    /// What to call it: "tin of beans", "their left wrist". Nothing if nobody's said.
    pub name: String,
    pub(crate) what: What,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum What {
    Loose(BodyHandle),
    /// Still on its shelf.
    Shelved,
    /// Somebody who has no body of their own yet (see `puppet`).
    Puppet(PuppetId),
}

/// What somebody has hold of.
#[derive(Debug)]
pub(crate) struct Grab {
    pub(crate) body: BodyHandle,
    /// Where on it, in its own space.
    local: Vec3,
    /// Whose limb it is.
    pub(crate) person: Option<usize>,
    /// The hand that has it, left 0 or right 1, and whether the other's on it too.
    pub(crate) hand: usize,
    pub(crate) both: bool,
    joint: Option<JointHandle>,
    /// Of everything that comes with it, kg.
    pub(crate) mass: f32,
    /// How it was turned to whoever took it, if it's carried so.
    keeps: Quat,
    /// Hung on something, like a door, or carried, or dragged.
    way: Way,
    /// Where it's wanted, and which way they face, as of this frame.
    to: Vec3,
    facing: f32,
    since: f32,
    /// It was down by their feet.
    low: bool,
    /// They're on their feet and come along on them.
    led: bool,
    /// It's being rubbed on something low.
    rubs: bool,
    /// On its way out from among what it stood with on a shelf, which it doesn't catch on.
    eased: bool,
    /// How long somebody's been straining to get out of it, s.
    strained: f32,
    /// How far it's lagging behind where it's wanted, m.
    lag: f32,
    /// What it was before: which group each of its bodies was in and how much it dragged.
    was: Vec<(BodyHandle, u32, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Way {
    Carried,
    Dragged,
    Hung,
}

impl Grab {
    pub(crate) fn way(&self) -> Way {
        self.way
    }

    /// Where the hand goes: on it.
    pub(crate) fn at(&self, ctx: &Context) -> Option<Vec3> {
        ctx.world.body(self.body).map(|b| b.to_world(self.local))
    }

    /// Where the hand should be: on it, or once it's got something it's carrying, where that's wanted. Sent to wherever a packet
    /// had got to, the arm carried it along and followed it up into the air.
    pub(crate) fn hand_goes(&self, ctx: &Context) -> Option<Vec3> {
        let at = self.at(ctx)?;
        Some(if self.way == Way::Carried && self.held() { at + (self.to - at).clamp_length_max(0.3) } else { at })
    }

    /// The hand's on it.
    pub(crate) fn held(&self) -> bool {
        self.joint.is_some()
    }

    pub(crate) fn stoops(&self) -> f32 {
        match self.way {
            _ if !self.held() && self.low || self.rubs => 1.0,
            Way::Dragged if self.person.is_some() && !self.led => 0.22,
            _ => 0.0,
        }
    }

    /// How much slower they go for it, 0 to 1.
    pub(crate) fn slows(&self) -> f32 {
        match self.way {
            Way::Carried => 1.0 - 0.35 * (self.mass / CARRIES).min(1.0),
            Way::Hung => 0.6,
            Way::Dragged => (1.0 - (self.lag - 0.12).max(0.0) / 0.4).clamp(0.12, 1.0),
        }
    }
}

/// What to call part of somebody, to whoever's looking at them.
fn limb(segment: usize) -> &'static str {
    match segment {
        0 | 1 => "belt",
        2 => "collar",
        3 => "head",
        4 => "left thigh",
        5 | 6 => "left ankle",
        7 => "left arm",
        8 | 9 => "left wrist",
        10 => "right thigh",
        11 | 12 => "right ankle",
        13 => "right arm",
        _ => "right wrist",
    }
}

/// What's in the middle of the view and near enough for a hand to get to.
pub(crate) fn in_reach(ctx: &Context, h: usize, eye: Vec3, look: Vec3) -> Option<InReach> {
    let human = &ctx.humans[h];
    let mine = |id: ObjectId| human.parts.contains(&id) || ctx.items.iter().any(|i| (i.object == id || i.end == Some(id)) && i.holder(ctx).is_some());
    let hit = ctx.world.raycast_filtered(eye, look, STOOPS, |body, _| ctx.object_of(body).is_none_or(|id| !mine(id)))?;
    let floor = human::part(ctx, h, 0).map_or(0.0, |(_, hips)| hips.position.y - human.flesh.scale);
    // lower than their knees they stoop for it
    if hit.distance > if hit.point.y < floor + 0.6 { STOOPS } else { REACHES } {
        return None;
    }
    let near = |what, name: String| Some(InReach { at: hit.point, name, what });
    if let Some(puppet) = ctx.puppet_of(hit.body) {
        return near(What::Puppet(puppet), "them".into());
    }
    let id = ctx.object_of(hit.body)?;
    let object = ctx.objects.get(id)?;
    if object.rack.is_some() {
        // on the edge of a shelf or the post between two, it's what's nearest to there they're after
        let across = look.cross(Vec3::Y).normalize_or(Vec3::X);
        let (at, which) = [(0.0, 0.0), (0.0, 0.07), (0.0, -0.07), (0.08, 0.0), (-0.08, 0.0), (0.0, 0.14), (0.0, -0.14), (0.1, 0.1), (-0.1, 0.1), (0.1, -0.1), (-0.1, -0.1)].into_iter().find_map(|(aside, up)| {
            let at = hit.point + Vec3::Y * up + across * aside;
            Some((at, ctx.goods_at(at - look * 0.05, look, 0.6)?.0))
        })?;
        return Some(InReach { at, name: ctx.goods(which)?.name.clone(), what: What::Shelved });
    }
    if !ctx.world.body(hit.body)?.is_dynamic() {
        return None;
    }
    let whose = ctx.human_of(id).map(|h| &ctx.humans[h]);
    if let Some(piece) = whose.and_then(|person| person.flesh.pieces.iter().find(|p| p.object == id)) {
        return near(What::Loose(hit.body), format!("their {}", limb(piece.segment)));
    }
    let name = match () {
        _ if object.goods.is_some() => ctx.goods(object.goods.unwrap() as usize).map(|g| g.name.clone()),
        _ if ctx.doors.iter().any(|d| d.object == id) => Some("the door".into()),
        _ => ctx.items.iter().find(|i| i.object == id || i.end == Some(id)).map(|i| i.kind.name()).or_else(|| object.name.map(Into::into)),
    };
    near(What::Loose(hit.body), name.unwrap_or_default())
}

/// Everything that comes along with a body: whoever it's part of, or what's joined to it short of anything that's fixed.
fn comes_with(ctx: &Context, body: BodyHandle, person: Option<usize>) -> (Vec<BodyHandle>, bool) {
    if let Some(h) = person {
        return (human::joined_to(ctx, h, body), false);
    }
    let mut all = vec![body];
    let mut hung = false;
    let mut k = 0;
    while k < all.len() && all.len() < 64 {
        for &joint in ctx.world.body_joints(all[k]) {
            let Some(joint) = ctx.world.joint(joint) else { continue };
            let other = if joint.a == all[k] { joint.b } else { joint.a };
            let moves = ctx.world.body(other).is_some_and(|b| b.is_dynamic() && b.mass() < 400.0);
            hung |= !moves;
            if moves && !all.contains(&other) {
                all.push(other);
            }
        }
        k += 1;
    }
    (all, hung)
}

/// Reaches for `body` at `at` with whichever hand can. False if none can, or it's more than anyone could shift.
pub(crate) fn take_hold(ctx: &mut Context, h: usize, body: BodyHandle, at: Vec3, facing: f32) -> bool {
    let free = |hand: usize| !ctx.humans[h].grips(hand) && crate::player::arm_works(&ctx.humans[h], hand);
    let Some(hand) = [1, 0].into_iter().find(|&hand| free(hand)) else { return false };
    let person = ctx.object_of(body).and_then(|id| ctx.human_of(id)).filter(|&other| other != h);
    // somebody folded up in a freezer has to be had out of it first
    if let Some(stash) = person.and_then(|p| ctx.stash_of(p)) {
        ctx.empty_stash(stash);
        return false;
    }
    let low = human::part(ctx, h, 0).is_some_and(|(_, hips)| at.y < hips.position.y - 0.45);
    let (all, hung) = comes_with(ctx, body, person);
    let mass: f32 = all.iter().filter_map(|&b| ctx.world.body(b)).map(|b| b.mass()).sum();
    let Some(thing) = ctx.world.body(body) else { return false };
    let way = if hung { Way::Hung } else if person.is_none() && mass <= CARRIES { Way::Carried } else { Way::Dragged };
    let (local, keeps) = (thing.to_local(at), Quat::from_rotation_y(-facing) * thing.rotation);
    let both = mass > ONE_HAND && way != Way::Hung && free(1 - hand);
    let mut was = Vec::new();
    // it passes through whoever has it, so it's never what trips them, and clothes slide
    let group = crate::player::OWN_GROUP + h as u32;
    for &b in all.iter().filter(|_| way != Way::Hung) {
        let Some(body) = ctx.world.body_mut(b) else { continue };
        was.push((b, body.collision_group, body.friction));
        body.collision_group = group;
        if person.is_some() {
            body.friction = DRAGGED.min(body.friction);
        }
        body.wake();
    }
    if person.is_some() {
        mingles(ctx, h, false);
    }
    ctx.humans[h].grab = Some(Grab { body, local, person, hand, both, joint: None, mass, keeps, way, to: at, facing, since: 0.0, low, led: false, rubs: false, eased: false, strained: 0.0, lag: 0.0, was });
    if let Some(person) = person {
        ctx.humans[person].gripped_by = Some(h);
        if !ctx.humans[person].limp {
            ctx.alarm(AlarmKind::Cry, Some(person), at);
        }
    }
    true
}

/// Has what's just been taken come out from between its neighbours, and from under the shelf over it, without catching on them.
pub(crate) fn ease_out(ctx: &mut Context, h: usize) {
    let Some(grab) = &mut ctx.humans[h].grab else { return };
    grab.eased = true;
    if let Some(body) = ctx.world.body_mut(grab.body) {
        body.untouched = true;
    }
}

/// Whether their own limbs meet whatever else is in the group they're in, which somebody they're dragging is for the while.
fn mingles(ctx: &mut Context, h: usize, meet: bool) {
    for part in ctx.humans[h].parts.clone() {
        if let Some(body) = ctx.objects.get(part).and_then(|o| o.body).and_then(|b| ctx.world.body_mut(b)) {
            body.collides_in_group = meet;
        }
    }
}

/// Opens the hand. What was in it stays where it is, or goes off along `thrown` as hard as they can throw something that heavy.
pub(crate) fn let_go(ctx: &mut Context, h: usize, thrown: Option<Vec3>) {
    let Some(grab) = ctx.humans[h].grab.take() else { return };
    if let Some(joint) = grab.joint {
        ctx.world.remove_joint(joint);
    }
    for &(body, group, friction) in &grab.was {
        if let Some(body) = ctx.world.body_mut(body) {
            (body.collision_group, body.friction, body.untouched) = (group, friction, false);
            body.wake();
        }
    }
    if let Some(person) = grab.person {
        mingles(ctx, h, true);
        (ctx.humans[person].gripped_by, ctx.humans[person].resists) = (None, false);
        ctx.humans[person].walk(None);
    }
    let speed = thrown.map_or(0.0, |_| THROWS.min(HEAVES / grab.mass.max(0.1)));
    if grab.way == Way::Hung || grab.joint.is_none() && thrown.is_none() {
        return;
    }
    let carried = human::part(ctx, h, 0).map_or(Vec3::ZERO, |(_, hips)| hips.linear_velocity);
    for &(body, ..) in &grab.was {
        let Some(body) = ctx.world.body_mut(body) else { continue };
        match thrown {
            Some(way) => {
                body.linear_velocity = carried + way * speed;
                body.angular_velocity = way.cross(Vec3::Y) * -3.0;
            }
            // put down, not let fly by the way it was being swung
            None => {
                body.linear_velocity = body.linear_velocity.clamp_length_max(carried.length() + 0.4);
                body.angular_velocity = body.angular_velocity.clamp_length_max(1.5);
            }
        }
    }
}

impl Context {
    /// What `h` has hold of with a bare hand, if anything, and whose limb it is if it's somebody's.
    pub fn grabbed(&self, h: usize) -> Option<(ObjectId, Option<usize>)> {
        let grab = self.humans.get(h)?.grab.as_ref()?;
        Some((self.object_of(grab.body)?, grab.person))
    }

    /// Says what to call a thing where the game names what's in reach.
    pub fn call(&mut self, id: ObjectId, name: &'static str) {
        if let Some(object) = self.objects.get_mut(id) {
            object.name = Some(name);
        }
    }
}

/// Sets where what's held is wanted: `out` from the eyes along the view if it's carried, low in front of them if it's dragged.
pub(crate) fn aim(ctx: &mut Context, h: usize, eye: Vec3, look: Vec3, out: f32, facing: f32) {
    let Some((_, hips)) = human::part(ctx, h, 0) else { return };
    let (hips, scale) = (hips.position, ctx.humans[h].flesh.scale);
    let ahead = look.with_y(0.0).normalize_or(Vec3::Z);
    // this side of whatever's there: at arm's length it'd be held in among what's on the shelf it came off
    let held: Vec<BodyHandle> = ctx.humans[h].grab.as_ref().map_or(Vec::new(), |g| g.was.iter().map(|w| w.0).collect());
    // and that's the front of the shelf, not the back of the gap it left
    const ROUND: f32 = 0.16;
    let across = look.cross(Vec3::Y).normalize_or(Vec3::X) * ROUND;
    let over = across.cross(look);
    let there = [Vec3::ZERO, across, -across, over, -over]
        .into_iter()
        .filter_map(|off| ctx.world.raycast_filtered(eye + off, look, out + 0.2, |body, b| !b.is_dynamic() && !held.contains(&body)))
        .map(|hit| hit.distance)
        .reduce(f32::min);
    let half = held.first().and_then(|&b| ctx.world.body(b)).map_or(0.0, |b| 0.5 * (b.aabb().1 - b.aabb().0).dot(look.abs()));
    let out = there.map_or(out, |far| out.min(far - half - 0.03)).max(0.28);
    let led = ctx.humans[h].grab.as_ref().and_then(|g| g.person).is_some_and(|p| ctx.humans[p].mind.stance == Stance::Up && !ctx.humans[p].limp);
    let Some(grab) = &mut ctx.humans[h].grab else { return };
    (grab.led, grab.rubs) = (led, false);
    grab.facing = facing;
    grab.to = match grab.way {
        // never below the knee or behind them, however far down they look
        Way::Carried => {
            let to = eye + look * out - Vec3::Y * 0.12;
            to.with_y(to.y.max(hips.y - 0.45 * scale))
        }
        Way::Hung => eye + look * out,
        Way::Dragged => hips + ahead * 0.52 * scale + Vec3::Y * if led { 0.1 } else if grab.person.is_some() { -0.2 } else { 0.05 } * scale,
    };
}

/// Has what's carried rubbed on something at `at` instead of being held up, stooping to it if it's low.
pub(crate) fn rub(ctx: &mut Context, h: usize, at: Vec3) {
    let low = human::part(ctx, h, 0).is_some_and(|(_, hips)| at.y < hips.position.y - 0.45);
    if let Some(grab) = &mut ctx.humans[h].grab {
        (grab.to, grab.rubs) = (at, low);
    }
}

/// One step of everyone who has hold of something.
pub(crate) fn step(ctx: &mut Context, h: usize, dt: f32) {
    let Some(mut grab) = ctx.humans[h].grab.take() else { return };
    let human = &ctx.humans[h];
    let able = !human.limp && human.vitals.conscious && human.grip[grab.hand] > 0.35 && !human.seated;
    let Some((at, thing)) = grab.at(ctx).zip(ctx.world.body(grab.body)).filter(|_| able) else {
        ctx.humans[h].grab = Some(grab);
        return let_go(ctx, h, None);
    };
    let (moving, turned, spinning) = (thing.velocity_at(at), thing.rotation, thing.angular_velocity);
    let chest = human::part(ctx, h, 2).map(|(_, chest)| (chest.position, chest.linear_velocity));
    let palm = human::part(ctx, h, HANDS[grab.hand]).and_then(|(k, hand)| Some((ctx.objects.get(ctx.humans[h].flesh.pieces[k].object)?.body?, hand.position)));
    let (Some((chest, carried)), Some((palm, palm_at))) = (chest, palm) else {
        ctx.humans[h].grab = Some(grab);
        return let_go(ctx, h, None);
    };
    grab.since += dt;
    // pulled right out of their reach, it's out of their hands
    if chest.distance(at) > if grab.held() { 1.35 } else { 2.3 } {
        ctx.humans[h].grab = Some(grab);
        return let_go(ctx, h, None);
    }
    // until the hand's there it's only reached for, and then it comes the last bit to meet it
    let there = palm_at.distance(at) < CLOSES || grab.since > GETS_THERE;
    if grab.joint.is_none() && there && palm_at.distance(at) < CLOSES * 1.6 {
        grab.joint = ctx.world.add_joint(palm, grab.body, JointDesc::ball(at).damping(0.4).breakable(900.0).tolerates(0.2).quiet());
    }
    if grab.joint.is_some_and(|j| ctx.world.joint(j).is_none()) {
        grab.joint = None;
    }
    if grab.eased && !there {
        // it waits for the hand where it stands
        if let Some(body) = ctx.world.body_mut(grab.body) {
            (body.linear_velocity, body.angular_velocity) = (Vec3::ZERO, Vec3::ZERO);
        }
    }
    if there {
        let to = grab.to - at;
        if grab.eased && (to.length() < 0.1 || grab.since > 1.2) {
            grab.eased = false;
            if let Some(body) = ctx.world.body_mut(grab.body) {
                body.untouched = false;
            }
        }
        grab.lag = if grab.way == Way::Dragged { to.with_y(0.0).length() } else { to.length() };
        let gravity = -ctx.world.gravity;
        let led = grab.person.filter(|&p| ctx.humans[p].mind.stance == Stance::Up && !ctx.humans[p].limp);
        // pulled at, anybody steps the way they're pulled before they'd go over
        if let Some(person) = led.filter(|&p| to.with_y(0.0).length() > 0.08 && !ctx.humans[p].resists) {
            ctx.humans[person].walk(Some((carried + to * 2.5).with_y(0.0).clamp_length_max(2.6)));
        }
        let strains = led.is_some_and(|p| ctx.humans[p].resists) && to.with_y(0.0).length() > SLIPS_AT;
        grab.strained = if strains { grab.strained + dt } else { (grab.strained - dt).max(0.0) };
        if grab.strained > SLIPS_IN {
            ctx.humans[h].grab = Some(grab);
            return let_go(ctx, h, None);
        }
        let (hold, up) = match grab.way {
            Way::Dragged if led.is_some() => (if led.is_some_and(|p| ctx.humans[p].resists) { HOLDS_ON } else { LEADS }, Vec3::ZERO),
            Way::Carried => (LIFTS[(grab.mass > ONE_HAND) as usize].max(grab.mass * 14.0), gravity * grab.mass),
            // a limb's held up off the floor, and the rest of them trails
            Way::Dragged => (DRAGS, if grab.person.is_some() { gravity * 9.0 } else { Vec3::ZERO }),
            Way::Hung => (LIFTS[1], Vec3::ZERO),
        };
        // the mass it's moved as is all of it, or a long thing's end would whip about
        let wanted = carried.with_y(0.0) * (grab.way != Way::Hung) as u8 as f32 + (to * 9.0).clamp_length_max(3.5);
        let share = if grab.way == Way::Hung { 0.5 } else { 1.0 };
        // with the hand and forearm that come with it
        let arm = if grab.way == Way::Carried { 2.0 } else { 0.0 };
        let push = ((wanted - moving) * (grab.mass.min(60.0) + arm) * share * 14.0 + up).clamp_length_max(hold.max(up.length() * 1.2)) * dt;
        ctx.world.apply_impulse(grab.body, push, at);
        if grab.way == Way::Carried {
            let turn = human::turn_to(turned, Quat::from_rotation_y(grab.facing) * grab.keeps) * 9.0 - spinning;
            for &(body, ..) in &grab.was {
                if let Some(body) = ctx.world.body_mut(body) {
                    body.angular_velocity += (turn * 0.35).clamp_length_max(1.2);
                }
            }
        }
        // what they pull on pulls on them
        let mass = ctx.humans[h].person.mass;
        for part in ctx.humans[h].parts.clone() {
            if let Some(body) = ctx.objects.get(part).and_then(|o| o.body).and_then(|b| ctx.world.body_mut(b)) {
                body.linear_velocity -= push.with_y(0.0) / mass;
            }
        }
    }
    ctx.humans[h].grab = Some(grab);
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::player::{Intent, Player};
    use glam::Vec2;
    use glengine_physics::{Body, Shape};
    use glengine_render::Material;

    fn go_on(ctx: &mut Context, player: &mut Player, seconds: f32, intent: Intent) {
        for _ in 0..(seconds * 60.0) as usize {
            player.update(ctx, intent, 1.0 / 60.0);
            ctx.step_physics(1.0 / 60.0);
            ctx.time += 1.0 / 60.0;
        }
    }

    fn somebody(ctx: &mut Context) -> Player {
        ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(20.0, 0.5, 20.0))).with_position(Vec3::NEG_Y * 0.5), Material::CONCRETE);
        let player = Player::spawn(ctx, Vec3::ZERO, 0.0);
        player.train(ctx);
        player
    }

    #[test]
    fn a_grabbed_body_follows_and_is_let_go() {
        Context::with_hidden(|ctx| {
            let mut player = somebody(ctx);
            let body = human::spawn_human(ctx, Vec3::new(0.0, 0.0, -1.1), 0.0, 1.75, 75.0);
            ctx.humans[body].vitals.die("a test");
            go_on(ctx, &mut player, 2.0, Intent::default());
            let foot = ctx.objects.get(ctx.humans[body].parts[6]).unwrap().body.unwrap();
            let at = ctx.world.body(foot).unwrap().position;
            assert!(take_hold(ctx, player.human, foot, at, std::f32::consts::PI));
            let chest = |ctx: &Context, h: usize| human::part(ctx, h, 2).unwrap().1.position;
            let from = chest(ctx, body);
            go_on(ctx, &mut player, 4.0, Intent { walk: Vec2::NEG_Y, ..Default::default() });
            let dragged = chest(ctx, body).distance(from);
            assert!(dragged > 2.0 && player.grabs(ctx), "it came {dragged:.1} m");
            assert!(!player.is_down(ctx), "it had them over");
            let_go(ctx, player.human, None);
            go_on(ctx, &mut player, 1.0, Intent::default());
            let left = chest(ctx, body);
            go_on(ctx, &mut player, 2.0, Intent { walk: Vec2::NEG_Y, ..Default::default() });
            assert!(chest(ctx, body).distance(left) < 0.15 && ctx.humans[body].gripped_by.is_none(), "still being pulled along");
        });
    }

    #[test]
    fn a_box_is_carried_in_front_and_a_heavy_one_isnt_lifted() {
        for (mass, lifted) in [(0.5, true), (8.0, true), (90.0, false)] {
            Context::with_hidden(|ctx| {
                let mut player = somebody(ctx);
                let side = 0.25;
                let thing = ctx.spawn(Body::new_dynamic(Shape::cuboid(Vec3::splat(side)), mass / (8.0 * side * side * side)).with_position(Vec3::new(0.0, side, -0.95)), Material::WOOD);
                go_on(ctx, &mut player, 0.5, Intent::default());
                let body = ctx.objects.get(thing).unwrap().body.unwrap();
                assert!(take_hold(ctx, player.human, body, Vec3::new(0.0, 2.0 * side, -0.8), std::f32::consts::PI));
                go_on(ctx, &mut player, 3.0, Intent::default());
                let up = ctx.world.body(body).unwrap().position.y;
                assert_eq!(up > 0.7, lifted, "{mass} kg is {up:.2} m up");
                assert!(up < 1.75, "{mass} kg has gone up into the air, {up:.2} m");
                assert!(!player.is_down(ctx));
            });
        }
    }
}
