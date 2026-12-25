//! Being someone: a person like any other (see `human`), who can be hurt like any other, walked and
//! looked out of. Their arms go where the mouse asks only as fast and as hard as muscles get them
//! there, with whatever they're holding weighing what it weighs: a heavy axe lags behind, carries on
//! past, and drags its head on the ground if it isn't held up.

use crate::context::Context;
use crate::build::Build;
use crate::human::{self, arrange, spawn_built, spawn_human, Human, ANKLE, ELBOW, HIP, JOINT_COUNT, KNEE, LEFT, NECK, RIGHT, SHOULDER, WRIST};
use crate::grab::{self, InReach, Way, What};
use crate::items::{End, Item, ItemKind};
use crate::injury::Harm;
use crate::ballistics::Action;
use crate::mind::{Stance, SITTING};
use crate::puppet::PuppetId;
use crate::steady;
use glam::{Mat3, Quat, Vec2, Vec3};
use glengine_physics::{Body, BodyHandle, JointDesc, JointHandle};

/// What the one playing asks for this frame. It's plain values and nothing of where they came from.
/// TODO(multiplayer): this is what somebody on another PC would send, with `Player::act` run where the world is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Intent {
    /// Sideways and ahead, -1 to 1.
    pub walk: Vec2,
    pub run: bool,
    pub crouch: bool,
    /// Mouse movement, radians.
    pub mouse: Vec2,
    /// A cut with a hand weapon through whatever's in the middle of the view, or a thrust at it.
    pub cut: bool,
    pub thrust: bool,
    /// Swinging by hand: the mouse moves the weapon, not the eyes.
    pub swing: bool,
    /// A gun up to the eye; or, with a hand weapon, held across the body to guard.
    pub aim: bool,
    /// The trigger: pulled this frame, and held.
    pub pulled: bool,
    pub trigger: bool,
    /// A blow with an empty hand or a foot.
    pub strike: Option<Strike>,
    pub hands: Hands,
    /// The key that takes hold of what's in the middle of the view with a bare hand, while it's down: a tap takes it and another
    /// lets it go, and held longer it's let go of with the key.
    pub grab: bool,
    /// Throws what's held so.
    pub throw: bool,
    /// Holds it further out or nearer, m.
    pub hold_out: f32,
    /// A look away from the direction they're stepping in.
    pub glance: Option<Vec3>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strike {
    Punch,
    Kick,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hands {
    #[default]
    Free,
    Guard,
    Cover,
    Up,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Slashing {
    #[default]
    Simple,
    Complex,
}

struct Blow {
    strike: Strike,
    side: usize,
    start: f32,
    landed: bool,
}

pub struct Player {
    pub human: usize,
    /// Small things put away: keys and little tools.
    pub pockets: Vec<ItemKind>,
    /// The car they're sat at the wheel of.
    pub driving: Option<usize>,
    /// Bare wires picked up, while hotwiring.
    pub wire: Option<usize>,
    /// Which way the car was facing last frame.
    heading: Option<f32>,
    /// What a seat belt and the seat hold them with.
    belt: Vec<JointHandle>,
    pub yaw: f32,
    pub pitch: f32,
    pub held: Option<Item>,
    pub slashing: Slashing,
    /// Where the weapon's being pointed, sideways and up from where they're looking.
    swing: Vec2,
    stroke: Option<Stroke>,
    /// How far down their shoulders have to come to strike at what's low, m.
    stoop: f32,
    /// Which way they've been looking round lately, rad: a cut goes that way.
    drift: Vec2,
    /// How it's turned in the hands from there.
    tilt: Vec2,
    /// Which way its edge faces: the way it was last swung.
    edge: Vec3,
    last_way: Vec3,
    /// The second hand, once it's on what takes two.
    second: Option<JointHandle>,
    /// The stock against the shoulder.
    butt: Option<JointHandle>,
    turning: bool,
    /// What their aim has been corrected by: the grip's place and the way it points.
    off: (Vec3, Vec3),
    /// How much too long the gun is for the room there is ahead, m.
    cramped: f32,
    /// Whether what's in the gun's way is something it goes over.
    over: bool,
    /// Where they mean the next shot to go.
    mark: Option<Vec3>,
    eye: Option<Vec3>,
    /// How fast the eye's been carried along lately, with the jolts of each footfall taken out.
    carried: Vec3,
    /// When they took hold of what they're holding.
    took: f32,
    cycling: f32,
    /// How far up to speed a rotary gun's barrels are, 0 to 1.
    pub spin: f32,
    /// How hard what they're firing has been pushing them, N, and what it's kicked with since the last frame, N·s.
    pushed: (Vec3, Vec3),
    blow: Option<Blow>,
    jump_at: f32,
    /// Whether the key to grab with was down last frame, when it went down, and whether that's what took what's held.
    grabbing: bool,
    grabbed_at: f32,
    took_it: bool,
    /// Somebody being got hold of who's a body still to be made, and where on them.
    wanted: Option<(PuppetId, Vec3)>,
    /// How far out they hold what they carry, m.
    out: f32,
    /// Where they're rubbing at something, when they last were and when they next get any of it off.
    wiping: Option<(Vec3, f32)>,
    wipes_at: f32,
    /// Rounds left in the gun they're holding.
    pub rounds: usize,
    pub last_shot: Option<usize>,
}

/// A cut or thrust on its way: drawn back to `from`, then on to `to` (see `Player::swing`).
struct Stroke {
    /// Seconds into it.
    t: f32,
    was: Vec2,
    from: Vec2,
    to: Vec2,
    thrust: bool,
    /// How long they've been closing in on whoever it's for, held back ready, s.
    closing: f32,
    /// How far over the way they're looking a cut's middle is, rad.
    level: f32,
    /// What it's for if that's down by their feet: it's brought down there and they stoop to it (see `brought_down`).
    low: Option<Vec3>,
    /// And whose, and where on that: they may be moving.
    on: Option<(BodyHandle, Vec3)>,
}

/// Somebody in the middle of the view, near enough to be stepped up to.
struct Mark {
    at: Vec3,
    /// How much too far off they are for what's in hand to reach well into them, m: less than nothing if they aren't.
    short: f32,
    /// How fast they're going away, m/s.
    pace: f32,
    /// Whether they're down by their feet, lying or what's under the waist of somebody kneeling, and what of them it is.
    low: bool,
    body: Option<BodyHandle>,
}

/// Where a gun's stock is against them, in the standing body.
const STOCK_AT: Vec3 = Vec3::new(-0.12, 1.4, 0.06);
/// How fast a thrust goes in, m/s, and the most the arm and the body behind it push with, N. Stab tests with
/// people measure about this much; these are estimates.
const THRUST: f32 = 6.0;
const THRUST_PUSH: f32 = 250.0;

impl Stroke {
    /// A thrust has the point to bring round first.
    fn drawn_back(&self) -> f32 {
        if self.thrust { DRAWN_BACK + 0.14 } else { DRAWN_BACK }
    }
}

/// How long a stroke is drawn back for and how long it then takes, s. A trained sword cut takes about 0.2 s;
/// these are estimates round that.
const DRAWN_BACK: f32 = 0.22;
const STROKE: f32 = 0.16;
/// Someone further off than they can reach is stepped up to with the weapon drawn back, from this far off at most, m, for no
/// longer than this, s, and gained on this fast, m/s. A fencer's advance and lunge covers about that in the time.
const STEPS_IN: f32 = 1.3;
const CLOSES_FOR: f32 = 0.6;
const CLOSES_AT: f32 = 3.4;
/// As fast as anyone runs, m/s, and how slow somebody can be going and still be stood where they are.
const RUNS_AT: f32 = 5.5;
const STROLLS: f32 = 0.3;
/// What's lower than this over the ground, m, is stooped to and struck from above, and all of anybody whose hips are lower than
/// that is, up to their head on their knees.
const LOW: f32 = 0.75;
const ON_KNEES: f32 = 1.35;
/// How far a weapon's tipped down as it lands on what's low, how far it's raised over that first and how far on it's meant to go, rad.
const SLANTS: f32 = 0.8;
const RAISED: f32 = 1.9;
const ON_THROUGH: f32 = 0.35;
/// And how much further than that it's sent, against the way there: sent only as far as it's to land, it's all but stopped by then.
const PAST: f32 = 1.45;
/// An arm's length from the shoulder to the middle of the fist, not quite straight, and the shoulder over the ground and over the
/// hips, m.
const ARM: f32 = 0.57;
const SHOULDERS_AT: f32 = 1.42;
const OVER_HIPS: f32 = 0.47;
/// The furthest they bend over to strike at something, rad, and how far out from the shoulder their hand is by then, m.
const BOWS: f32 = 0.6;
const HAND_OUT: f32 = 0.3;
/// How much further down than a crouch they go to get at the floor, against how far that is: on to one knee, near enough.
const KNEELS: f32 = 1.5;
/// How long they give themselves to step back from what's too near to be struck at, s.
const BACKS_FOR: f32 = 0.25;
/// And to have the point in line first, s.
const LINES_UP_FOR: f32 = 0.2;
/// How far a cut's middle is over the way they're looking with nobody there, rad.
const LEVEL: f32 = 0.4;
/// How far under the eyes the hands are as the middle of a cut goes by, m, and how much higher than it was asked to be the blade
/// is by then, rad. Both are measured off it.
const MID_CUT: (f32, f32) = (0.42, 0.11);
/// The lowest and highest it's set to go through whatever they're looking at. Lower, a cut at somebody close to goes into the
/// floor: these open up the most of 108 people of three heights from 0.7 to 1.7 m off.
const LEVELS: [f32; 2] = [0.1, 0.7];
/// A blade this long is a sword and not a dagger, hilt to tip, m.
const LONG: f32 = 0.6;
/// The arms run about 0.15 s behind what's asked of them, so it's held past the end for longer than that.
const FOLLOW: f32 = 0.28;

/// Looking down further than this, rad, their free hand's kept by their side, this far out from the shoulder, below it and behind, m.
const LOOKS_DOWN: f32 = -0.45;
const BY_SIDE: [f32; 3] = [0.2, 0.4, 0.32];
/// How long it takes to have something that's been picked up properly in hand, s.
const TAKES: f32 = 0.6;
/// Arms and what they hold don't hit their owner's body.
pub(crate) const OWN_GROUP: u32 = 0x4000;
/// Upper arm, and elbow to wrist, at 1.75 m; then the wrist to the middle of the fist.
const UPPER_ARM: f32 = 0.28;
const FOREARM: f32 = 0.27;
const FIST: f32 = 0.075;
const HEAD: usize = 3;
const CHEST: usize = 2;
pub(crate) const HANDS: [usize; 2] = [9, 15];

/// How far from the eyes what's carried is held to begin with, m, and the nearest and furthest it can be.
const CARRIED_AT: f32 = 0.72;
const CARRIED: [f32; 2] = [0.5, 0.95];
/// A press shorter than this is a tap, s.
const TAP: f32 = 0.3;

/// How far over the grip a gun's sights are, m (see `items::gun_mesh`).
const SIGHTS: f32 = 0.098;

/// How a thing sits in a fist, turned from the hand's own frame, where the fingers point down and the
/// thumb ahead: a gun or key carries on the line of the forearm, a handle slopes up out of the thumb side.
fn in_fist(kind: ItemKind) -> Quat {
    let z = match kind {
        ItemKind::Tool(_) => Vec3::new(0.0, -0.643, 0.766),
        // a rifle's grip is raked for a forearm coming up at it from below
        ItemKind::Gun(gun) if gun.stocked => Vec3::new(0.0, -0.85, -0.527),
        _ => Vec3::new(0.0, -0.98, -0.199),
    };
    let y = Vec3::X.cross(z) * -1.0;
    Quat::from_mat3(&Mat3::from_cols(Vec3::X, y, z))
}

/// Turned so +Z goes along `z` and -Y, where an edge is, faces as near `edge` as it can.
fn pointing(z: Vec3, edge: Vec3) -> Quat {
    let y = -(edge - z * edge.dot(z)).normalize_or(z.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z))
}

impl Player {
    pub fn spawn(ctx: &mut Context, feet: Vec3, yaw: f32) -> Player {
        // a camera's yaw looks down -Z, a person faces +Z
        let human = spawn_human(ctx, feet, yaw + std::f32::consts::PI, 1.78, 80.0);
        Self::from_human(ctx, human, yaw)
    }

    /// The same, in a body of `build`, `height` tall and weighing `mass`.
    pub fn spawn_as(ctx: &mut Context, feet: Vec3, yaw: f32, height: f32, mass: f32, build: Build) -> Player {
        let human = spawn_built(ctx, feet, yaw + std::f32::consts::PI, height, mass, build);
        Self::from_human(ctx, human, yaw)
    }

    pub(crate) fn from_human(ctx: &mut Context, human: usize, yaw: f32) -> Self {
        let person = Player {
            human,
            pockets: Vec::new(),
            driving: None,
            wire: None,
            heading: None,
            belt: Vec::new(),
            yaw,
            pitch: 0.0,
            held: None,
            slashing: Slashing::default(),
            swing: Vec2::ZERO,
            stroke: None,
            stoop: 0.0,
            drift: Vec2::ZERO,
            mark: None,
            cramped: 0.0,
            over: false,
            tilt: Vec2::ZERO,
            edge: Vec3::NEG_Y,
            last_way: Vec3::ZERO,
            second: None,
            butt: None,
            turning: false,
            off: (Vec3::ZERO, Vec3::ZERO),
            eye: None,
            carried: Vec3::ZERO,
            took: 0.0,
            cycling: 0.0,
            spin: 0.0,
            pushed: (Vec3::ZERO, Vec3::ZERO),
            blow: None,
            jump_at: -1.0,
            grabbing: false,
            grabbed_at: 0.0,
            took_it: false,
            wanted: None,
            out: CARRIED_AT,
            wiping: None,
            wipes_at: 0.0,
            rounds: 0,
            last_shot: None,
        };
        person.join(ctx, OWN_GROUP + human as u32);
        person
    }

    /// Makes an athlete of them, for whoever's being played: half as strong again and more as someone who trains, and quick to
    /// start, stop and turn, and steadies them (see `steady`). Everyone else is as people are.
    pub fn train(&self, ctx: &mut Context) {
        let human = &mut ctx.humans[self.human];
        (human.strength, human.agility, human.hardy) = (1.8, 1.7, 2.0);
        human.steadied.get_or_insert_default();
    }

    pub fn first_person_human(&self) -> usize {
        self.human
    }

    /// Jumps upward (~0.9 m) when grounded, or mantles onto a low ledge (<= 0.65 m) directly ahead.
    pub fn jump(&mut self, ctx: &mut Context) {
        if ctx.time < self.jump_at || self.driving.is_some() {
            return;
        }
        let human = &ctx.humans[self.human];
        if !can_act(human) || !can_stand(human) {
            return;
        }
        let parts = human.parts.clone();
        let scale = human.flesh.scale;
        let held_bodies: Vec<BodyHandle> = self
            .held
            .into_iter()
            .flat_map(|i| [Some(i.object), i.end])
            .flatten()
            .filter_map(|id| ctx.objects.get(id)?.body)
            .collect();
        let own = |b: BodyHandle| {
            held_bodies.contains(&b) || ctx.object_of(b).is_some_and(|id| parts.contains(&id))
        };

        let Some((_, pelvis)) = self.body(ctx, 0) else { return };
        let pelvis_pos = pelvis.position;
        let feet_y = [6, 12]
            .into_iter()
            .filter_map(|s| self.body(ctx, s).map(|(_, b)| b.position.y))
            .fold(f32::MAX, f32::min);
        let base_y = if feet_y < f32::MAX { feet_y } else { pelvis_pos.y - 0.92 * scale };

        let grounded = [6, 12].into_iter().any(|s| {
            self.body(ctx, s).is_some_and(|(_, b)| {
                ctx.world.raycast_filtered(b.position, Vec3::NEG_Y, 0.22 * scale, |hit_b, _| !own(hit_b)).is_some()
            })
        }) || ctx.world.raycast_filtered(pelvis_pos, Vec3::NEG_Y, 1.08 * scale, |hit_b, _| !own(hit_b)).is_some();

        if !grounded {
            return;
        }

        let ahead = (Quat::from_rotation_y(self.yaw) * Vec3::NEG_Z).with_y(0.0).normalize_or(Vec3::NEG_Z);
        let shin_hit = ctx.world.raycast_filtered(pelvis_pos.with_y(base_y + 0.2), ahead, 0.8 * scale, |hit_b, _| !own(hit_b));
        let mantle = if shin_hit.is_some() {
            let probe = pelvis_pos.with_y(base_y + 0.72) + ahead * 0.58;
            let top = ctx.world.raycast_filtered(probe, Vec3::NEG_Y, 0.60, |hit_b, _| !own(hit_b));
            let headroom = ctx.world.raycast_filtered(pelvis_pos.with_y(base_y + 0.95), ahead, 0.85, |hit_b, _| !own(hit_b)).is_none();
            top.filter(|h| (0.12..=0.65).contains(&(h.point.y - base_y)) && headroom).is_some()
        } else {
            false
        };

        let boost = if mantle { Vec3::Y * 4.8 + ahead * 2.4 } else { Vec3::Y * 4.2 };
        for (idx, id) in parts.into_iter().enumerate() {
            let Some(handle) = ctx.objects.get(id).and_then(|o| o.body) else { continue };
            let Some(body) = ctx.world.body_mut(handle) else { continue };
            if body.is_dynamic() {
                body.wake();
                let leg_tuck = if matches!(idx, 5 | 6 | 11 | 12) { 0.8 } else { 0.0 };
                body.linear_velocity.y = body.linear_velocity.y.max(0.0) + boost.y + leg_tuck;
                body.linear_velocity.x += boost.x;
                body.linear_velocity.z += boost.z;
            }
        }
        if let Some(steadied) = &mut ctx.humans[self.human].steadied {
            steadied.leapt();
        }
        self.jump_at = ctx.time + 0.38;
    }

    /// Back to their feet at once and by force, from anywhere, however much it hurts and out cold or not, as long as they're
    /// alive (see `steady::get_up`). False if there was nothing to do.
    pub fn get_up(&mut self, ctx: &mut Context) -> bool {
        self.driving.is_none() && steady::get_up(ctx, self.human, self.yaw + std::f32::consts::PI)
    }

    /// Whether they're down and could get up.
    pub fn is_down(&self, ctx: &Context) -> bool {
        let human = &ctx.humans[self.human];
        human.vitals.alive && self.driving.is_none() && steady::is_down(human)
    }

    pub fn look(&self) -> Vec3 {
        let (y, p) = (self.yaw, self.pitch);
        Vec3::new(-y.sin() * p.cos(), p.sin(), -y.cos() * p.cos())
    }

    fn body<'a>(&self, ctx: &'a Context, segment: usize) -> Option<(usize, &'a Body)> {
        human::part(ctx, self.human, segment)
    }

    /// Where a point of the standing body is now, on the piece of `segment` that's there.
    fn place(&self, ctx: &Context, segment: usize, p: Vec3) -> Option<Vec3> {
        let (k, body) = self.body(ctx, segment)?;
        let flesh = &ctx.humans[self.human].flesh;
        Some(body.to_world(p * flesh.scale - flesh.pieces[k].origin))
    }

    fn fist(&self, ctx: &Context, hand: usize) -> Option<(BodyHandle, Vec3, Quat)> {
        let side = [1.0, -1.0][hand];
        let at = self.place(ctx, HANDS[hand], Vec3::new(side * 0.172, 0.88 - FIST, 0.008))?;
        let flesh = &ctx.humans[self.human].flesh;
        let (k, body) = self.body(ctx, HANDS[hand])?;
        Some((ctx.objects.get(flesh.pieces[k].object)?.body?, at, body.rotation))
    }

    /// Takes hold of `item` in the right hand, wherever it was.
    pub fn take(&mut self, ctx: &mut Context, item: Item) {
        self.took = ctx.time;
        if !can_act(&ctx.humans[self.human]) || !arm_works(&ctx.humans[self.human], 1) || !item.available(ctx) {
            return;
        }
        self.drop_it(ctx);
        let Some((_, palm, hand)) = self.fist(ctx, 1) else { return };
        let turn = hand * in_fist(item.kind);
        let handle = |ctx: &Context, id| ctx.objects.get(id).and_then(|o| o.body);
        let Some(object) = handle(ctx, item.object) else { return };
        let Some(was) = ctx.world.body(object).map(|b| (b.position, b.rotation)) else { return };
        for body in [Some(object), item.end.and_then(|e| handle(ctx, e))].into_iter().flatten() {
            let Some(b) = ctx.world.body_mut(body) else { continue };
            let from = was.1.inverse() * (b.position - was.0);
            b.rotation = turn * was.1.inverse() * b.rotation;
            b.position = palm + turn * (from - item.grip);
            (b.linear_velocity, b.angular_velocity) = (Vec3::ZERO, Vec3::ZERO);
            b.wake();
        }
        if crate::human::hold(ctx, self.human, 1, item.object) {
            item.give_group(ctx, OWN_GROUP + self.human as u32);
            item.pass_fixed(ctx, true);
            self.held = Some(item);
            self.rounds = ctx.items.iter().find(|i| i.object == item.object).map_or(item.rounds, |i| i.rounds);
            self.cycling = 0.0;
            (self.swing, self.tilt) = (Vec2::ZERO, Vec2::ZERO);
        }
    }

    /// Opens both hands.
    pub fn drop_it(&mut self, ctx: &mut Context) {
        for joint in [self.second.take(), self.butt.take()].into_iter().flatten() {
            ctx.world.remove_joint(joint);
        }
        let Some(item) = self.held.take() else { return };
        crate::human::release(ctx, self.human, 1);
        if let Some(put_down) = ctx.items.iter_mut().find(|i| i.object == item.object) {
            put_down.rounds = self.rounds;
        }
        item.give_group(ctx, 0);
        item.pass_fixed(ctx, false);
    }

    /// What the mouse does with a gadget in hand, once the frame's `update` is done.
    pub fn work_tool(&mut self, ctx: &mut Context, input: crate::tools::ToolInput) {
        let can = can_act(&ctx.humans[self.human]) && arm_works(&ctx.humans[self.human], 1);
        crate::tools::work(ctx, self.human, self.held.filter(|_| can), input);
        // a grenade whose lever's let go of leaves the hand, overarm: along the view, a little up, and as fast as it was flicked
        if let Some((item, speed)) = ctx.tools.heavy.throw.take() {
            let carried = ctx.objects.get(item.object).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).map_or(Vec3::ZERO, |b| b.linear_velocity);
            self.drop_it(ctx);
            let way = (self.look() + Vec3::Y * 0.15).normalize();
            if let Some(body) = ctx.objects.get(item.object).and_then(|o| o.body).and_then(|b| ctx.world.body_mut(b)) {
                body.linear_velocity = carried + way * speed;
                body.angular_velocity = way.cross(Vec3::Y) * 8.0;
                body.wake();
            }
        }
    }

    pub fn set_slashing(&mut self, slashing: Slashing) {
        self.slashing = slashing;
        self.stroke = None;
    }

    pub fn toggle_slashing(&mut self) {
        self.set_slashing(match self.slashing {
            Slashing::Simple => Slashing::Complex,
            Slashing::Complex => Slashing::Simple,
        });
    }

    /// The thing within reach nearest where they're looking.
    pub fn in_reach(&self, ctx: &Context) -> Option<Item> {
        let eye = ctx.camera.position;
        let off = |item: &Item| {
            let to = ctx.objects.get(item.object)?.body.and_then(|b| ctx.world.body(b))?.position - eye;
            let aside = to.reject_from(self.look()).length();
            (to.length() < 2.4 && aside < 0.6 && item.available(ctx)).then_some(aside)
        };
        ctx.items.iter().filter_map(|i| Some((off(i)?, *i))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|i| i.1)
    }

    /// Puts what's in hand away if it's small enough to pocket, or lets go of it.
    fn pocket(&mut self, ctx: &mut Context) {
        let held = self.held;
        self.drop_it(ctx);
        if let Some(item) = held.filter(|h| h.mass < 0.5 && !matches!(h.kind, ItemKind::Gun(_))) {
            self.pockets.push(item.kind);
            ctx.items.retain(|i| i.object != item.object);
            for id in [Some(item.object), item.end].into_iter().flatten() {
                ctx.despawn(id);
            }
        }
    }

    /// Whether they have something like `this` in a pocket or in hand.
    pub fn has(&self, this: impl Fn(ItemKind) -> bool) -> bool {
        self.pockets.iter().copied().chain(self.held.map(|h| h.kind)).any(this)
    }

    /// Sits them at the wheel of `car`, belted in.
    pub fn get_in(&mut self, ctx: &mut Context, car: usize) {
        self.pocket(ctx);
        let Some((at, turn)) = ctx.cars[car].seat(ctx) else { return };
        let moving = ctx.cars[car].body_of(ctx, "floor pan").and_then(|b| ctx.world.body(b)).map_or(Vec3::ZERO, |b| b.linear_velocity);
        let mut bends = [Quat::IDENTITY; JOINT_COUNT];
        for (joint, bend) in SITTING {
            bends[joint] = Quat::from_rotation_x(bend);
            bends[joint + RIGHT - LEFT] = bends[joint];
        }
        // leaning back in the seat with the head up
        bends[NECK] = Quat::from_rotation_x(0.25);
        arrange(ctx, self.human, at, turn * Quat::from_rotation_x(-0.3), &bends, moving);
        let group = ctx.cars[car].group;
        self.join(ctx, group);
        let (seat, back) = (ctx.cars[car].body_of(ctx, "driver's seat"), ctx.cars[car].body_of(ctx, "driver's seat back"));
        for (segment, part) in [(0, seat), (CHEST, back)] {
            let body = self.body(ctx, segment).and_then(|(k, b)| Some((ctx.objects.get(ctx.humans[self.human].flesh.pieces[k].object)?.body?, b.position)));
            // a belt gives a little and lets go around 15 kN
            if let Some(((body, at), part)) = body.zip(part) {
                self.belt.extend(ctx.world.add_joint(part, body, JointDesc::ball(at).damping(6.0).breakable(15000.0)));
            }
        }
        ctx.humans[self.human].seated = true;
        ctx.humans[self.human].walk(None);
        self.driving = Some(car);
        let ahead = turn * Vec3::Z;
        (self.yaw, self.pitch, self.eye) = ((-ahead.x).atan2(-ahead.z), -0.1, None);
    }

    /// Stands them beside the car.
    pub fn get_out(&mut self, ctx: &mut Context) {
        let Some(car) = self.driving.take() else { return };
        for joint in self.belt.drain(..) {
            ctx.world.remove_joint(joint);
        }
        self.wire = None;
        let built = &mut ctx.cars[car];
        (built.throttle, built.brake, built.steer, built.ignition.touching) = (0.0, 0.0, 0.0, None);
        built.drive_controls.clutch = 0.0;
        built.drive_controls.handbrake = 0.0;
        ctx.humans[self.human].seated = false;
        self.join(ctx, OWN_GROUP + self.human as u32);
        let Some((at, turn)) = ctx.cars[car].place(ctx, Vec3::new(-1.45, 0.4, 0.2)) else { return };
        let ground = ctx.world.raycast(at + Vec3::Y, Vec3::NEG_Y, 4.0).map_or(at.y, |hit| hit.point.y);
        let size = ctx.humans[self.human].flesh.scale;
        let facing = Quat::from_rotation_y((turn * Vec3::Z).x.atan2((turn * Vec3::Z).z));
        arrange(ctx, self.human, at.with_y(ground + 0.95 * size), facing, &[Quat::IDENTITY; JOINT_COUNT], Vec3::ZERO);
        self.eye = None;
    }

    /// Their whole body in one collision group.
    fn join(&self, ctx: &mut Context, group: u32) {
        for part in ctx.humans[self.human].parts.clone() {
            if let Some(body) = ctx.objects.get(part).and_then(|o| o.body).and_then(|b| ctx.world.body_mut(b)) {
                body.collision_group = group;
            }
        }
    }

    fn drive(&mut self, ctx: &mut Context, car: usize, walk: Vec2) {
        let human = &ctx.humans[self.human];
        let able = !human.limp && human.grip[0].max(human.grip[1]) > 0.2;
        let rolling = ctx.cars[car].body_of(ctx, "floor pan").and_then(|b| ctx.world.body(b)).map_or(0.0, |b| b.linear_velocity.dot(b.rotation * Vec3::Z));
        let car = &mut ctx.cars[car];
        let walk = if able { walk } else { Vec2::ZERO };
        // stopped, the brake pedal's no use and it goes into reverse instead
        let back = car.drive_controls.gear.is_none() && walk.y < 0.0 && rolling < 0.5;
        (car.throttle, car.brake, car.steer) = if back { (walk.y * 0.4, 0.0, -walk.x) } else { (walk.y.max(0.0), (-walk.y).max(0.0), -walk.x) };
    }

    /// Everything they do this frame, and the camera behind their eyes.
    pub fn update(&mut self, ctx: &mut Context, intent: Intent, dt: f32) {
        self.act(ctx, intent, dt, true);
        self.see(ctx, dt);
    }

    /// Updates this person's controls while leaving the camera where it is.
    pub fn update_body(&mut self, ctx: &mut Context, intent: Intent, dt: f32) {
        self.act(ctx, intent, dt, false);
    }

    pub(crate) fn cease_striking(&mut self) {
        self.blow = None;
    }

    pub(crate) fn act(&mut self, ctx: &mut Context, intent: Intent, dt: f32, at_camera: bool) {
        if self.held.is_some() && (!human::holding(ctx, self.human, 1) || !arm_works(&ctx.humans[self.human], 1) || !can_act(&ctx.humans[self.human])) {
            self.drop_it(ctx);
        }
        if let Some(item) = self.held.filter(|_| ctx.time - self.took > TAKES) {
            item.pass_fixed(ctx, false);
        }
        let human = &mut ctx.humans[self.human];
        if !arm_works(human, 0) {
            if let Some(joint) = self.second.take() {
                ctx.world.remove_joint(joint);
            }
        }
        human.kick = None;
        if !can_act(human) {
            human.walk(None);
            human.arms = [None; 2];
            human.gaze = None;
            human.grasp = [false; 2];
            self.blow = None;
            if let Some(car) = self.driving {
                self.drive(ctx, car, Vec2::ZERO);
            }
            return;
        }
        let gun = self.held.and_then(|h| if let ItemKind::Gun(gun) = h.kind { Some(gun) } else { None });
        let hand_weapon = self.held.is_some() && gun.is_none();
        if hand_weapon && intent.swing {
            self.swing = (self.swing + intent.mouse).clamp(Vec2::new(-1.9, -1.2), Vec2::new(1.5, 1.7));
        } else if hand_weapon && self.slashing == Slashing::Complex && intent.aim {
            self.tilt = (self.tilt + intent.mouse).clamp(Vec2::splat(-1.4), Vec2::splat(1.4));
        } else {
            self.yaw -= intent.mouse.x;
            self.pitch = (self.pitch + intent.mouse.y).clamp(-1.45, 1.45);
        }
        self.drift = self.drift * (-dt / 0.12).exp() + intent.mouse;
        if self.slashing == Slashing::Simple {
            let guard = if hand_weapon && intent.aim { Vec2::new(-1.2, -0.2) } else { Vec2::ZERO };
            self.tilt += (guard - self.tilt) * (1.0 - (-dt / 0.05).exp());
        }
        if self.slashing == Slashing::Simple && hand_weapon && (intent.cut || intent.thrust) && self.stroke.is_none() {
            self.stroke = Some(self.stroke_from(intent.thrust));
        }
        if !hand_weapon || intent.swing {
            self.stroke = None;
        }
        let mark = self.mark_ahead(ctx);
        let level = mark.as_ref().and_then(|m| self.level_for(ctx, m.at));
        let points = self.held.and_then(|item| ctx.world.body(ctx.objects.get(item.object)?.body?).map(|b| (b.to_world(item.grip), b.rotation * Vec3::Z)));
        match &mut self.stroke {
            Some(stroke) => {
                // set to go through whatever they're looking at till it's on its way: at one height for everybody, it went over
                // the head of anyone short
                if let Some(level) = level.filter(|_| !stroke.thrust && stroke.t <= stroke.drawn_back()) {
                    let by = Vec2::Y * (level - stroke.level);
                    (stroke.from, stroke.to, stroke.level) = (stroke.from + by, stroke.to + by, level);
                }
                let on_its_way = stroke.t > stroke.drawn_back();
                // what they were looking at as they clicked: stooping to it, they're soon looking past it
                if let Some(mark) = mark.as_ref().filter(|m| m.low && !on_its_way && stroke.low.is_none()) {
                    (stroke.low, stroke.on) = (Some(mark.at), mark.body.and_then(|b| Some((b, ctx.world.body(b)?.to_local(mark.at)))));
                } else if let Some((body, on)) = stroke.on {
                    stroke.low = ctx.world.body(body).map(|b| b.to_world(on)).or(stroke.low);
                }
                stroke.t += dt * ctx.time_scale;
                // a hand's breadth out is made up for by where along it the weapon lands
                let waits = mark.is_some_and(|m| m.short > if m.low { 0.1 } else { 0.0 } && stroke.closing < CLOSES_FOR || m.low && m.short < -0.1 && stroke.closing < BACKS_FOR);
                // nor is a stab at the floor begun till the point's come round to it
                let waits = waits || stroke.thrust && stroke.closing < LINES_UP_FOR && stroke.low.zip(points).is_some_and(|(low, (grip, way))| way.angle_between(low - grip) > 0.12);
                if waits && stroke.t > stroke.drawn_back() && !on_its_way {
                    stroke.closing += stroke.t - stroke.drawn_back();
                    stroke.t = stroke.drawn_back();
                }
                let t = stroke.t;
                let eased = |t: f32| t.clamp(0.0, 1.0) * t.clamp(0.0, 1.0) * (3.0 - 2.0 * t.clamp(0.0, 1.0));
                let back = stroke.drawn_back();
                self.swing = stroke.was.lerp(stroke.from, eased(t / back)).lerp(stroke.to, ((t - back) / STROKE).clamp(0.0, 1.0));
                if t > back + STROKE + FOLLOW {
                    self.stroke = None;
                }
            }
            None if !intent.swing => self.swing *= (-dt / 0.2).exp(),
            None => {}
        }

        self.stoop = if self.stroke.as_ref().is_some_and(|s| s.low.is_some() && s.t < s.drawn_back() + STROKE + 0.5 * FOLLOW) { self.stoop } else { 0.0 };
        match self.driving {
            Some(car) => self.drive(ctx, car, intent.walk),
            None => self.walk(ctx, &intent),
        }
        let eye = if at_camera { ctx.camera.position } else { self.eye_position(ctx).unwrap_or(Vec3::ZERO) };
        let step = dt * ctx.time_scale;
        self.reach(ctx, intent, eye, if at_camera { dt } else { step });
        self.unarmed(ctx, intent);
        self.grasp(ctx, &intent, eye);

        if let Some(gun) = gun {
            self.cycling -= dt * ctx.time_scale;
            let (fires, every) = match gun.action {
                Action::Semi => (intent.pulled, 0.0),
                Action::Auto(rate) => (intent.trigger, 60.0 / rate),
                Action::Manual(time) => (intent.pulled, time),
                Action::Spooled(rate, up) => {
                    // the barrels come up to speed while the trigger's held and run down more slowly, and nothing fires below a third of full
                    let step = dt * ctx.time_scale;
                    self.spin = if intent.trigger { (self.spin + step / up).min(1.0) } else { (self.spin - step / (up * 1.5)).max(0.0) };
                    (intent.trigger && self.spin > 0.33, 60.0 / (rate * self.spin.max(0.33)))
                }
                Action::Tool(_) => (false, 0.0),
            };
            // a rotary gun fires more than once a frame if the frames are slow
            let spooled = matches!(gun.action, Action::Spooled(..));
            let mut fired = 0;
            while fires && self.cycling <= 0.0 && self.rounds > 0 && ctx.humans[self.human].mind.stance == Stance::Up && fired < 4 {
                self.cycling = if spooled { self.cycling + every } else { every };
                self.rounds -= 1;
                self.shoot(ctx);
                fired += 1;
                if !spooled {
                    break;
                }
            }
            if spooled {
                self.cycling = self.cycling.max(-every);
            }
        }
        let slung = self.sling(ctx, step);
        self.brace(ctx, slung, step);
    }

    /// What's heavier than a rifle hangs from a sling or a harness, which takes the rest of its weight to their hips: 40 kg of
    /// minigun held out in their hands alone had them over in two or three seconds. Returns the share of it that's slung.
    fn sling(&self, ctx: &mut Context, dt: f32) -> f32 {
        const IN_HAND: f32 = 5.0;
        let thing = self.held.and_then(|item| ctx.objects.get(item.object)?.body);
        let mass = thing.and_then(|body| ctx.world.body(body)).map_or(0.0, |body| body.mass());
        if mass <= IN_HAND || !can_stand(&ctx.humans[self.human]) {
            return 0.0;
        }
        let lift = -ctx.world.gravity * (mass - IN_HAND) * dt;
        let hips = ctx.humans[self.human].flesh.pieces.iter().find(|p| p.segment == 0).and_then(|p| ctx.objects.get(p.object)?.body);
        for (body, lift) in [(thing, lift), (hips, -lift)] {
            if let Some(body) = body.and_then(|body| ctx.world.body_mut(body)) {
                body.linear_velocity += lift / body.mass();
            }
        }
        1.0 - IN_HAND / mass
    }

    /// One shot's kick rocks them, but a gun that goes on firing pushes steadily, and anyone braces against that, leaning into it
    /// and keeping their chest over their feet: a minigun's 590 N put whoever fired it on their back in half of all bursts.
    fn brace(&mut self, ctx: &mut Context, slung: f32, dt: f32) {
        /// How soon they've leaned as far as they need to, s, and how much of their weight and the gun's they can put behind it,
        /// a lean of about 30°. Estimates.
        const LEANS_IN: f32 = 0.06;
        const BEHIND_IT: f32 = 0.6;
        /// The push they're braced as firmly as they can be for, N.
        const FIRMLY: f32 = 150.0;
        const FEET: [usize; 2] = [6, 12];
        if dt <= 0.0 {
            return;
        }
        let kicked = std::mem::take(&mut self.pushed.1) / dt;
        self.pushed.0 = self.pushed.0.lerp(kicked, 1.0 - (-dt / LEANS_IN).exp());
        let steady = self.pushed.0.with_y(0.0);
        let human = &ctx.humans[self.human];
        // standing under a load they brace as well; walking, it's their steps that keep them under it
        let firm = if human.walking.is_some() { 0.0 } else { (steady.length() / FIRMLY).max(slung).min(1.0) };
        if steady.length_squared() < 1.0 && firm == 0.0 || !can_stand(human) {
            return;
        }
        let at = |segment| self.body(ctx, segment).map(|(_, body)| (body.position, body.linear_velocity));
        let (Some(chest), Some(left), Some(right)) = (at(CHEST), at(FEET[0]), at(FEET[1])) else { return };
        let gun = self.held.and_then(|item| ctx.objects.get(item.object)?.body);
        let bodies = ctx.humans[self.human].parts.iter().filter_map(|&part| ctx.objects.get(part)?.body).chain(gun);
        let mass = bodies.filter_map(|body| ctx.world.body(body)).map(|body| body.mass()).sum::<f32>();
        let weight = mass * ctx.world.gravity.length();
        // twice what it takes to stop a pole as high as their chest from falling over, and enough to stop it swinging
        let stiff = 2.0 * weight / STOCK_AT.y;
        let (off, going) = (chest.0 - (left.0 + right.0) * 0.5, chest.1 - (left.1 + right.1) * 0.5);
        let steadies = (off * stiff + going * 2.0 * (stiff * mass).sqrt()) * firm;
        let braced = -(steady + steadies.with_y(0.0)).clamp_length_max(weight * BEHIND_IT);
        self.push_shoulder(ctx, braced * dt);
    }

    fn walk(&mut self, ctx: &mut Context, intent: &Intent) {
        let walk = intent.walk;
        let ahead = Quat::from_rotation_y(self.yaw) * Vec3::NEG_Z;
        let right = ahead.cross(Vec3::Y);
        let Some(facing) = self.body(ctx, 0).map(|(_, b)| b.rotation * Vec3::Z) else { return };
        let off = facing.with_y(0.0).angle_between(ahead);
        // turning on the spot takes steps too, so they only do it once their neck's had enough
        self.turning = off > if self.turning { 0.15 } else { 0.6 };
        let mark = self.mark_ahead(ctx).filter(|_| walk.y > -0.1);
        let ready = self.stroke.as_ref().is_some_and(|s| s.closing < CLOSES_FOR);
        let human = &mut ctx.humans[self.human];
        // down on their haunches as far as that goes, and the rest of the way by bending over
        let by_legs = human::CROUCH * KNEELS * human.flesh.scale;
        human.crouch((intent.crouch as u8 as f32).max(human.stoops()).max((self.stoop / by_legs).min(1.0) * KNEELS));
        human.bow((1.0 - (self.stoop - by_legs).max(0.0) / (OVER_HIPS * human.flesh.scale)).clamp(BOWS.cos(), 1.0).acos());
        if !can_stand(human) {
            human.walk(None);
            return;
        }
        if let Some(mark) = mark.as_ref().filter(|m| m.low && ready) {
            human.face(Some(ahead));
            human.walk(Some(ahead * (mark.short * 9.0).clamp(-3.0, CLOSES_AT) + right * walk.x));
            return;
        }
        if let Some(mark) = mark.as_ref().filter(|m| m.short > 0.0 && ready) {
            human.face(Some(ahead));
            human.walk(Some(ahead * (mark.pace + (mark.short * 6.0).clamp(1.2, CLOSES_AT)).min(RUNS_AT)));
            return;
        }
        if self.stroke.as_ref().is_some_and(|s| s.thrust && s.low.is_none() && s.t > s.drawn_back()) {
            human.face(Some(ahead));
            human.walk(Some(ahead * 2.5));
            return;
        }
        // whoever's walking off is kept up with while a cut comes round, or it comes round behind their back
        if let Some(mark) = mark.filter(|m| m.pace > STROLLS && !(intent.run && walk.y > 0.1)) {
            human.face(Some(ahead));
            human.walk(Some(ahead * mark.pace.min(RUNS_AT)));
            return;
        }
        let Some(way) = (ahead * walk.y + right * walk.x).try_normalize().filter(|_| walk.length() > 0.1) else {
            human.face(Some(ahead));
            human.walk(self.turning.then_some(ahead * 0.12));
            return;
        };
        // off at a slant they turn their hips that way and walk, forwards or back; only dead sideways do the
        // feet go one out and the other after it
        let (facing, speed) = match walk.y {
            y if y > 0.1 && intent.crouch => (way, 0.8),
            y if y > 0.1 => (way, if intent.run { RUNS_AT } else { 1.8 }),
            y if y < -0.1 => (-way, 1.4),
            _ => (ahead, if intent.crouch { 0.6 } else { 1.5 }),
        };
        let speed = speed * human.agility.max(1.0).sqrt() * human.grab.as_ref().map_or(1.0, |g| g.slows());
        let going = if human.steadied.is_some() {
            self.clear_way(ctx, way * speed * walk.length().min(1.0))
        } else {
            way * speed.min(self.room_to_run(ctx, way)) * walk.length().min(1.0)
        };
        let human = &mut ctx.humans[self.human];
        human.face(Some(facing));
        human.walk(Some(going));
    }

    /// How fast they can go `way` and still pull up before whatever's there: nobody looking where they're going runs flat out
    /// into a wall. Things that would be knocked aside don't slow them.
    fn room_to_run(&self, ctx: &Context, way: Vec3) -> f32 {
        const LOOK: f32 = 5.5;
        const HEAVY: f32 = 150.0;
        let Some((_, pelvis)) = self.body(ctx, 0) else { return f32::MAX };
        let (at, moving) = (pelvis.position, pelvis.linear_velocity.with_y(0.0).length());
        let parts = &ctx.humans[self.human].parts;
        let side = way.cross(Vec3::Y) * 0.24;
        // at the shin, the hip and the chest, and to either side
        let clear = [(-0.45, 0.0), (0.0, 1.0), (0.0, -1.0), (0.4, 0.0)].into_iter().fold(LOOK, |clear: f32, (up, across)| {
            let hit = ctx.world.raycast_filtered(at + Vec3::Y * up + side * across, way, LOOK, |body, b| {
                (!b.is_dynamic() || b.mass() > HEAVY || ctx.in_something_built(body)) && ctx.object_of(body).is_none_or(|id| !parts.contains(&id))
            });
            // a slope that can be walked up is no wall
            clear.min(hit.filter(|h| h.normal.y < 0.7).map_or(LOOK, |h| h.distance))
        });
        if clear >= LOOK {
            return f32::MAX;
        }
        // pulled up from there at what the legs can brake with, coming to rest a forearm off it
        const BRAKES: f32 = 5.0;
        let room = (clear - 0.42).max(0.0);
        (2.0 * BRAKES * room).sqrt().min(moving + 1.5).max(0.7)
    }

    /// `going` with what of it is into a wall, a shelf or somebody taken out: they pull up square on to one, slide along it at a
    /// slant and go round its end, and nothing they could push past or step over counts.
    fn clear_way(&self, ctx: &Context, going: Vec3) -> Vec3 {
        const HEAVY: f32 = 150.0;
        /// From the middle of them to the outside of an arm, m, and how much further off they keep from what they're looking at:
        /// any nearer and a shelf's packets fill half the picture. And how hard they pull up, m/s².
        const SIDE: f32 = 0.33;
        const LOOKS: f32 = 0.2;
        const PULLS_UP: f32 = 18.0;
        /// How fast they shoulder past somebody, m/s, and how steeply a stair can go up.
        const SHOULDERS: f32 = 1.1;
        const STAIR: f32 = 0.75;
        let Some((_, pelvis)) = self.body(ctx, 0) else { return going };
        let (at, ahead, parts) = (pelvis.position, self.look().with_y(0.0).normalize_or_zero(), &ctx.humans[self.human].parts);
        let Some(way) = going.try_normalize() else { return going };
        let speed = going.length();
        // over what they'd step up on, and under what clears their head
        let (low, high) = (at.y - 0.5, at.y + 0.7);
        let on = way * (speed * speed / (2.0 * PULLS_UP));
        let room = Vec3::new(0.7, 0.0, 0.7);
        // what's about, and whether it's a person
        let mut about: Vec<(BodyHandle, bool)> = Vec::new();
        ctx.world.query_aabb((at.min(at + on) - room).with_y(low), (at.max(at + on) + room).with_y(high), |handle| {
            let Some(body) = ctx.world.body(handle) else { return };
            let object = ctx.object_of(handle);
            if object.is_some_and(|id| parts.contains(&id)) {
                return;
            }
            let person = object.and_then(|id| ctx.objects.get(id)).is_some_and(|o| o.bleeds) || ctx.puppet_of(handle).is_some();
            if person || !body.is_dynamic() || body.mass() > HEAVY || ctx.in_something_built(handle) {
                about.push((handle, person));
            }
        });
        // whether a step to somewhere is into something
        let shut = |to: Vec3| about.iter().filter_map(|&(b, _)| ctx.world.body(b)).any(|b| steady::nearest_level(b, at, low, high).is_some() && steady::nearest_level(b, to, low, high).is_none_or(|p| p.distance(to) < 0.12));
        // how they'd get on from `at`
        let from = |at: Vec3| {
            let to = |b: BodyHandle| {
                let body = ctx.world.body(b)?;
                let to = (steady::nearest_level(body, at, low, high)? - at).with_y(0.0);
                // what's no higher than a stair would be by then is gone up and not pulled up for
                (body.aabb().1.y - low > STAIR * to.length()).then_some(to)
            };
            let mut near: Vec<(Vec3, bool)> = about.iter().filter_map(|&(b, person)| Some((to(b)?, person))).collect();
            near.sort_by(|a, b| a.0.length_squared().total_cmp(&b.0.length_squared()));
            let mut going = going;
            for _ in 0..2 {
                for &(to, person) in &near {
                    let (far, along) = (to.length(), going.normalize_or_zero());
                    let out = -to / far.max(1e-4);
                    let wide = SIDE + LOOKS * (-ahead.dot(out)).max(0.0);
                    // what they'll go by with room to spare doesn't slow them
                    if far < 1e-3 || along == Vec3::ZERO || to.reject_from_normalized(along).length() > wide + 0.015 * speed {
                        continue;
                    }
                    let gap = far - wide;
                    let into = if gap > 0.0 { (2.0 * PULLS_UP * gap).sqrt() } else { (gap * 4.0).max(-0.4) };
                    going += out * (-going.dot(out) - if person { into.max(SHOULDERS) } else { into }).max(0.0);
                }
            }
            going
        };
        let clear = from(at);
        if clear.dot(way) > 0.4 * speed {
            return clear;
        }
        // stopped by something narrow, a post or a sign on the end of a shelf, they step round it on whichever side is nearer clear
        let aside = way.cross(Vec3::Y);
        [0.22, -0.22, 0.42, -0.42, 0.66, -0.66].into_iter().map(|by| aside * by).find(|&by| !shut(at + by) && from(at + by).dot(way) > 0.45 * speed).map_or(clear, |by| {
            let round = (by.normalize() + way * 0.2) * speed.min(2.2) * 0.8;
            if clear.dot(by) < -0.1 { round } else { round + clear * 0.2 }
        })
    }

    /// Whoever's in the middle of the view while a stroke's on its way, if they're near enough to step up to.
    fn mark_ahead(&self, ctx: &Context) -> Option<Mark> {
        self.stroke.as_ref()?;
        let (item, eye) = (self.held?, self.eye_position(ctx)?);
        let ItemKind::Tool(tool) = item.kind else { return None };
        let human = &ctx.humans[self.human];
        let theirs = |id: crate::ObjectId| human.parts.contains(&id) || id == item.object || Some(id) == item.end;
        let ground = [6, 12].into_iter().filter_map(|foot| Some(self.body(ctx, foot)?.1.position.y)).fold(f32::MAX, f32::min);
        let down_at = |at: Vec3, body: Option<BodyHandle>| {
            let ahead = self.look().with_y(0.0).normalize_or_zero();
            let shoulder = self.place(ctx, CHEST, human::joint_at(&human.flesh.template.build, RIGHT + SHOULDER))?;
            let out = if self.stroke.as_ref().is_some_and(|s| s.thrust) { 0.25 + 0.72 * tool.tip } else { HAND_OUT * human.flesh.scale + tool.lands_at() * SLANTS.cos() };
            let short = (at - shoulder).dot(ahead) - out;
            (short < STEPS_IN).then_some(Mark { at, short, pace: 0.0, low: true, body })
        };
        if let Some(low) = self.stroke.as_ref().and_then(|s| s.low) {
            return down_at(low, None);
        }
        let hit = ctx.world.raycast_filtered(eye, self.look(), 3.0, |body, _| ctx.object_of(body).is_none_or(|id| !theirs(id)))?;
        let someone = |body: BodyHandle| ctx.object_of(body).is_some_and(|id| ctx.human_of(id).is_some());
        let hit = if someone(hit.body) || ctx.puppet_of(hit.body).is_some() { hit } else { self.beside(ctx, eye, hit.distance).unwrap_or(hit) };
        let part = |segment| ctx.object_of(hit.body).and_then(|id| crate::human::part(ctx, ctx.human_of(id)?, segment));
        // by their hips and not by what's in the way of the view: an arm swings to and fro
        // a sword cuts somebody on their knees across the chest, as it would if they were stood
        let level = matches!(tool.end, End::Blade(_)) && tool.tip >= LONG && !self.stroke.as_ref().is_some_and(|s| s.thrust);
        let knelt = !level && part(0).is_some_and(|(_, hips)| hips.position.y < ground + LOW);
        if hit.point.y < ground + if knelt { ON_KNEES } else { LOW } && (someone(hit.body) || self.pitch < LOOKS_DOWN) {
            return down_at(hit.point, Some(hit.body));
        }
        let going = match ctx.puppet_of(hit.body).and_then(|id| ctx.puppet(id)) {
            Some(puppet) => puppet.velocity(),
            None => part(0)?.1.linear_velocity,
        };
        // out to the fist, then along the weapon to a hand's breadth from its tip, which is what lands. A cut comes round
        // from the side with the elbow bent, so it reaches less far than a thrust, and less again with both hands on it
        let bent = if self.stroke.as_ref().is_some_and(|s| s.thrust) { 0.0 } else if item.left_grip.is_some() { 0.22 } else { 0.12 };
        let reach = 0.46 * human.flesh.scale + tool.tip - 0.1 - bent;
        // somebody steadied stops dead where anyone else would be carried on into it, so they come that much nearer first
        let reach = if human.steadied.is_some() { reach - 0.16 } else { reach };
        let off = (hit.point - eye).with_y(0.0).length() + self.lean() - reach;
        let pace = going.dot(self.look().with_y(0.0).normalize_or_zero()).max(0.0);
        (off < STEPS_IN).then_some(Mark { at: hit.point, short: off, pace, low: false, body: None })
    }

    /// Whoever they're all but looking at, with nothing nearer than `within` m: past somebody's arm at the floor is still at them.
    fn beside(&self, ctx: &Context, eye: Vec3, within: f32) -> Option<glengine_physics::RayHit> {
        /// How far off the middle of the view that is, m.
        const BESIDE: f32 = 0.22;
        let look = self.look();
        let parts = ctx.humans.iter().enumerate().filter(|&(h, human)| h != self.human && !human.gone).flat_map(|(_, human)| &human.parts);
        let near = parts.filter_map(|&part| ctx.objects.get(part)?.body).filter_map(|b| Some((b, ctx.world.body(b)?.position - eye)))
            .filter(|(_, to)| (0.2..within + 0.3).contains(&to.dot(look)))
            .map(|(b, to)| (to.reject_from_normalized(look).length(), b, to)).filter(|n| n.0 < BESIDE).min_by(|a, b| a.0.total_cmp(&b.0))?;
        ctx.world.raycast_filtered(eye, near.2.normalize(), 3.0, |body, _| body == near.1)
    }

    /// How far over the way they're looking the middle of a cut has to be to go through `at`, rad.
    fn level_for(&self, ctx: &Context, at: Vec3) -> Option<f32> {
        // only with a sword: anything shorter or blunter lands as often set as it is, or oftener
        let ItemKind::Tool(tool) = self.held?.kind else { return None };
        if !matches!(tool.end, End::Blade(_)) || tool.tip < LONG {
            return None;
        }
        let to = at - self.eye_position(ctx)?;
        let up = (to.y + MID_CUT.0 * ctx.humans[self.human].flesh.scale).atan2(to.with_y(0.0).length().max(0.15));
        // the arms only go six tenths of the way the view's tipped (see `reach`)
        Some((up - self.pitch * 0.6 - MID_CUT.1).clamp(LEVELS[0], LEVELS[1]))
    }

    /// A cut goes the way they've been looking round, or failing that from whichever side the weapon's on.
    fn stroke_from(&self, thrust: bool) -> Stroke {
        let (across, down) = (self.drift.x, -self.drift.y);
        let from = match () {
            _ if thrust => Vec2::ZERO,
            _ if down > 0.05 && down > across.abs() => Vec2::new(0.15, 1.2),
            _ if across > 0.05 || (across > -0.05 && self.swing.x < -0.2) => Vec2::new(-1.3, 0.4),
            _ => Vec2::new(1.3, 0.4),
        };
        // the hands go lower than the view, so the middle of a cut is over it
        let middle = if thrust { Vec2::ZERO } else { Vec2::new(0.0, LEVEL) };
        Stroke { t: 0.0, was: self.swing, from: middle + from, to: middle - from * 0.95, thrust, closing: 0.0, level: LEVEL, low: None, on: None }
    }

    /// How far down their shoulders have to come for a hand to get to `hand`, m.
    fn stoops_to(&self, ctx: &Context, shoulder: Vec3, hand: Vec3) -> f32 {
        let size = ctx.humans[self.human].flesh.scale;
        let ground = [6, 12].into_iter().filter_map(|foot| Some(self.body(ctx, foot)?.1.position.y)).fold(f32::MAX, f32::min) - 0.045 * size;
        let across = (hand - shoulder).with_y(0.0).length().min(0.9 * ARM * size);
        let up_to = hand.y + ((ARM * size).powi(2) - across * across).sqrt();
        (ground + SHOULDERS_AT * size - up_to).clamp(0.0, (human::CROUCH * KNEELS + OVER_HIPS * (1.0 - BOWS.cos())) * size)
    }

    /// A cut or a blow at `low`, down by their feet: where that has the right hand, which way the weapon points and which way its
    /// edge is going. It's raised over their shoulder and brought down in front of them, tipped so that what's meant to land does and
    /// the tip isn't in the ground before it.
    fn brought_down(&self, stroke: &Stroke, low: Vec3, tool: &crate::items::HandTool, shoulder: Vec3, (held, points): (Vec3, Vec3), size: f32) -> (Vec3, Vec3, Vec3, Vec3) {
        let ahead = self.look().with_y(0.0).normalize_or(Vec3::NEG_Z);
        let right = ahead.cross(Vec3::Y);
        let far = (low - shoulder).dot(ahead);
        let from = shoulder + ahead * (far - tool.lands_at() * SLANTS.cos()).clamp(-0.05 * size, 0.42 * size) - right * 0.08 * size;
        let to = (low - from).with_y(0.0);
        // further off it lands nearer the tip, and nearer it comes down steeper
        let lands = (to.length() / SLANTS.cos()).clamp(tool.lands_at(), tool.lands_at().max(tool.tip * 0.95));
        // and steeper as well for as far as their hand can't get down to it yet
        let across = (from - shoulder).with_y(0.0).length().min(0.9 * ARM * size);
        let reached = shoulder.y - ((ARM * size).powi(2) - across * across).sqrt() - low.y;
        let level = (to.length() / lands).min(SLANTS.cos()).min((1.0 - (reached / lands).clamp(0.0, 0.98).powi(2)).sqrt());
        let down = (1.0 - level * level).sqrt();
        let lands_in = to.normalize_or(ahead);
        let hand = low - lands_in * lands * level + Vec3::Y * lands * down;
        let way = lands_in * level - Vec3::Y * down;
        // a little aslant, from whichever side it was started
        // and round towards it from where the hand really is, which is never quite where it's asked to be
        let axis = Quat::from_axis_angle(way, if stroke.from.x < 0.0 { 0.12 } else { -0.12 }) * lands_in.cross(Vec3::Y);
        let astray = (low - held).with_y(0.0);
        let round_to = if astray.length() > 0.12 { Quat::from_rotation_arc(lands_in, astray.normalize()) } else { Quat::IDENTITY };
        let gone = (stroke.t - stroke.drawn_back()) / STROKE;
        let gone = gone.clamp(0.0, PAST);
        let round = RAISED + (-ON_THROUGH - RAISED) * gone;
        let raised = shoulder + (ahead * 0.16 + Vec3::Y * 0.14) * size;
        let (axis, way) = (round_to * axis, round_to * way);
        // asked for no more than a third of a turn past where it's got to, or something heavy would be brought round the other way
        let got_to = way.cross(points).dot(axis).atan2(way.dot(points));
        let round = round.max(if got_to < -1.6 { got_to + std::f32::consts::TAU } else { got_to } - 2.0);
        let point = Quat::from_axis_angle(axis, round) * way;
        // what they stoop to is what they'd want, and not the best that can be done from where they've got to
        let wanted = low + Vec3::Y * lands * SLANTS.sin();
        (raised.lerp(hand - Vec3::Y * 0.05, gone), point, point.cross(axis), wanted.with_y(wanted.y.min(hand.y)) - lands_in * lands * level)
    }

    /// Works out where each hand has to be and asks the arms for it.
    fn reach(&mut self, ctx: &mut Context, intent: Intent, eye: Vec3, dt: f32) {
        let (Some((_, chest)), Some(head)) = (self.body(ctx, CHEST), self.body(ctx, HEAD).map(|b| b.1.position)) else { return };
        let (chest, chest_moving) = (chest.rotation, chest.linear_velocity.reject_from(self.look()));
        let size = ctx.humans[self.human].flesh.scale;
        let build = ctx.humans[self.human].flesh.template.build;
        let shoulders = [LEFT, RIGHT].map(|side| self.place(ctx, CHEST, human::joint_at(&build, side + SHOULDER)).unwrap_or(head));
        let look = self.look();
        let right = look.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = right.cross(look);
        // the head goes where they look, as far as a neck turns
        let seen = chest.inverse() * intent.glance.unwrap_or(look);
        let (across, above) = (seen.x.atan2(seen.z).clamp(-1.2, 1.2), seen.y.clamp(-1.0, 1.0).asin().clamp(-0.7, 0.6));
        ctx.humans[self.human].gaze = Some(Quat::from_rotation_y(across) * Quat::from_rotation_x(-above * 0.8));
        ctx.humans[self.human].grasp = [self.second.is_some() || (self.held.is_none() && self.driving.is_some()), self.held.is_none() && self.driving.is_some()];
        let Some(item) = self.held else {
            // at the wheel, at ten to two and turning with it
            let wheel = self.driving.and_then(|car| ctx.cars[car].place(ctx, Vec3::new(-0.36, 0.87, 0.42)));
            ctx.humans[self.human].arms = match wheel {
                Some((at, turned)) => [1.0, -1.0].map(|side: f32| {
                    let across = turned * Quat::from_rotation_x(-0.4) * Quat::from_rotation_z(intent.walk.x * 0.8) * Vec3::new(side * 0.17, 0.05, 0.0);
                    let fist = turned * Quat::from_rotation_x(-1.2);
                    Some(arm(chest, side, shoulders[(side < 0.0) as usize], at + across, fist, size))
                }),
                None => [None, None],
            };
            return;
        };
        let human_grip = ctx.humans[self.human].grip[1];
        let (grip, turn) = match item.kind {
            ItemKind::Gun(gun) => {
                if intent.run && intent.walk.y > 0.1 && !intent.aim {
                    self.mark = None;
                    self.off = (Vec3::ZERO, Vec3::ZERO);
                    let low = Quat::from_axis_angle(right, -0.6) * look;
                    let ahead = look.with_y(0.0).normalize_or(look);
                    let at = match ctx.humans[self.human].steadied {
                        Some(_) => eye + (ahead * 0.38 + right * 0.15 - Vec3::Y * 0.36) * size,
                        None => shoulders[1] + ahead * 0.28 - Vec3::Y * 0.2,
                    };
                    (at, pointing(low, -up))
                } else {
                    // the sights between the eye and the mark, or from the hip at whatever's in the middle of the
                    // view, and what the hand's off by worked out of it, as anyone does who can see where it's pointing
                    // (a pistol nearer than arm's length needs more bend of the wrist than there is, and points over the mark)
                    let out = if gun.stocked { 0.24 } else { 0.44 };
                    let parts = &ctx.humans[self.human].parts;
                    let hit = ctx.world.raycast_filtered(eye, look, 300.0, |body, _| ctx.object_of(body).is_none_or(|id| id != item.object && !parts.contains(&id)));
                    let mark = eye + look * hit.map_or(300.0, |h| h.distance.max(1.5));
                    self.mark = Some(mark);
                    let (grip, look) = if intent.aim {
                        (eye + look * out * size - up * if gun.stocked { SIGHTS + 0.018 } else { 0.092 }, look)
                    } else {
                        // a long gun comes forward/out slightly so the stock clears the ribcage
                        let stock = gun.length - gun.grip_to_muzzle;
                        let base_out = item.left_grip.map_or(0.28, |left| (0.5 - left.distance(item.grip)).clamp(0.18, 0.30));
                        let out = if gun.stocked { base_out.max((stock + 0.04).min(0.38)) } else { base_out };
                        let side_off = if gun.stocked { right * 0.07 } else { Vec3::ZERO };
                        let grip = match ctx.humans[self.human].steadied {
                            // up where they can see it and both hands, whichever way they're looking
                            Some(_) => eye + (look * if gun.stocked { 0.37 } else { 0.46 } + right * 0.13 - up * 0.22) * size,
                            None => shoulders[1] + look.with_y(0.0).normalize_or(look) * out + side_off - Vec3::Y * 0.2 + look * Vec3::Y * 0.2,
                        };
                        (grip, (mark - up * SIGHTS * 0.5 - grip).normalize_or(look))
                    };
                    let (grip, look) = if ctx.humans[self.human].steadied.is_some() { self.drawn_in(ctx, &item, gun, shoulders[1], grip, look) } else { (grip, look) };
                    let (follow_tau, ang_gain, ang_rate, lin_gain, lin_force) = if intent.aim {
                        (0.075, 22.0, 42.0, 16.0, 65.0)
                    } else {
                        (0.11, 18.0, 34.0, 12.0, 50.0)
                    };
                    if let Some(body) = ctx.objects.get(item.object).and_then(|o| o.body).and_then(|b| ctx.world.body(b)) {
                        let (aside, turned) = (grip - body.to_world(item.grip), look - body.rotation * Vec3::Z);
                        // not while it's still kicking, or they'd chase every jolt
                        let follow = if body.angular_velocity.length() < 1.2 { 1.0 - (-dt / follow_tau).exp() } else { 0.0 };
                        self.off.0 = (self.off.0 + aside * follow).clamp_length_max(0.07);
                        self.off.1 = (self.off.1 + turned * follow).clamp_length_max(0.25);
                    }
                    // the fingers and wrists trim what the arms leave, quicker the lighter it is
                    let steady = (3.0 / gun.mass).min(1.0) * human_grip;
                    if let Some(body) = ctx.objects.get(item.object).and_then(|o| o.body).and_then(|b| ctx.world.body_mut(b)).filter(|b| b.angular_velocity.length() < 12.0) {
                        let (way, top) = (body.rotation * Vec3::Z, body.rotation * Vec3::Y);
                        let wanted = (way.cross(look) + look * top.cross(up).dot(look)) * ang_gain;
                        body.angular_velocity += (wanted - body.angular_velocity) * (dt * ang_rate * steady).min(0.8);
                        // and the hands nudge it into line
                        let aside = (grip - body.to_world(item.grip)).reject_from(look);
                        let carried = chest_moving + aside * lin_gain - body.linear_velocity.reject_from(look);
                        body.linear_velocity += carried.clamp_length_max(lin_force / gun.mass * dt) * steady;
                    }
                    (grip + self.off.0, pointing((look + self.off.1).normalize(), -up))
                }
            }
            ItemKind::CarKey(_) => (shoulders[1] + look * 0.42 - Vec3::Y * 0.12, pointing(look, -up)),
            ItemKind::Tool(tool) => {
                let turned = |across: f32, above: f32| {
                    let flat = Quat::from_rotation_y(self.yaw - across) * Vec3::NEG_Z;
                    let pitch = (self.pitch * 0.6 + above).clamp(-1.4, 1.9);
                    flat * pitch.cos() + Vec3::Y * pitch.sin()
                };
                let two = item.left_grip.is_some();
                let way = turned(self.swing.x + 0.15, self.swing.y - 0.45);
                // at rest the point's up and ahead; swung, it follows the arms round
                let swung = (self.swing.length() * 1.5).min(1.0);
                let guard = turned(self.tilt.x, self.tilt.y + if two { 0.95 } else { 0.75 });
                let point = guard.lerp(turned(self.swing.x + self.tilt.x, self.swing.y + self.tilt.y), swung).normalize_or(guard);
                let moved = way - self.last_way;
                self.last_way = way;
                if let Some(stroke) = self.stroke.as_ref().filter(|s| !s.thrust) {
                    // the edge is set to the cut before it starts, as anyone who's practised does
                    let cut = turned(stroke.to.x, stroke.to.y) - turned(stroke.from.x, stroke.from.y);
                    self.edge = self.edge.lerp(cut.normalize_or(self.edge), 1.0 - (-dt / 0.04).exp()).normalize_or(self.edge);
                } else if intent.swing && moved.length() > 0.004 && dt > 0.0 {
                    self.edge = self.edge.lerp(moved.normalize(), 0.35).normalize_or(self.edge);
                } else if swung < 0.2 {
                    self.edge = self.edge.lerp(look - Vec3::Y * 0.5, 0.05).normalize_or(self.edge);
                }
                let from = if two { (shoulders[0] + shoulders[1] * 2.0) / 3.0 } else { shoulders[1] };
                if let Some(stroke) = self.stroke.as_ref().filter(|s| s.thrust) {
                    // the wrists keep the point on the mark, as with a gun
                    let whole = ctx.objects.get(item.object).and_then(|o| o.body).and_then(|b| ctx.world.body(b));
                    let (held, points, turning) = whole.map_or((from, look, Vec3::ZERO), |b| (b.to_world(item.grip), b.rotation * Vec3::Z, b.angular_velocity));
                    let to = match stroke.low {
                        // from wherever the hand's got to, till the point's all but there
                        Some(low) if held.distance(low) > tool.tip * 0.9 => (low - held).normalize_or(look),
                        Some(_) => points,
                        None => (eye + look * 1.2 - from).normalize_or(look),
                    };
                    let spin = (points.cross(to) * 14.0 - turning) * (dt * 30.0).min(0.7);
                    for object in [Some(item.object), item.end].into_iter().flatten() {
                        let Some(body) = ctx.objects.get(object).and_then(|o| o.body).and_then(|b| ctx.world.body_mut(b)) else { continue };
                        body.linear_velocity += spin.cross(body.position - held);
                        body.angular_velocity += spin;
                    }
                    // drawn back to the hip with the forearm level, further if there's no room for the point, then
                    // out as far as the arm goes
                    let parts = &ctx.humans[self.human].parts;
                    let room = ctx.world.raycast_filtered(from, to, 1.5, |body, _| ctx.object_of(body).is_some_and(|id| id != item.object && Some(id) != item.end && !parts.contains(&id)));
                    let back = room.map_or(0.1, |hit| hit.distance - tool.tip - 0.08).clamp(-0.32, 0.1);
                    // and at somebody down by their feet it's drawn up along the line it'll go down
                    let down = stroke.low.map(|low| {
                        let line = (low - from - look.with_y(0.0).normalize_or(look) * 0.15).normalize_or(to);
                        ((low - line * (tool.tip + 0.25) - from).clamp_length_max(0.4 * size) / size, low - line * (tool.tip - 0.14))
                    });
                    if let Some((_, hand)) = down {
                        self.stoop = self.stoops_to(ctx, from, hand);
                    }
                    let hip = down.map_or(look.with_y(0.0).normalize_or(look) * back - Vec3::Y * 0.27 + right * 0.05, |d| d.0);
                    let hand = if stroke.t < stroke.drawn_back() { hip } else { down.map_or(to * 0.6, |d| (d.1 - from) / size) };
                    // the arm brings it back and then the body's weight goes into it
                    // and across onto the line from the shoulder to the mark as it goes: left to follow the hand
                    // out from the hip, the point arrived a hand's breadth to that side of where they were looking
                    let point = ctx.objects.get(item.object).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).map_or(from, |b| b.to_world(item.tip));
                    let off = (point - stroke.low.unwrap_or(from)).reject_from(to);
                    let going = if stroke.t < stroke.drawn_back() { ((from + hip * size - held) * 12.0).clamp_length_max(4.0) } else if down.is_some() { to * THRUST - (off * 20.0).clamp_length_max(4.0) } else { to * THRUST - (off * 10.0).clamp_length_max(2.0) };
                    if stroke.t < stroke.drawn_back() + STROKE + if down.is_some() { 0.08 } else { 0.0 } {
                        for object in [Some(item.object), item.end].into_iter().flatten() {
                            let Some(body) = ctx.objects.get(object).and_then(|o| o.body).and_then(|b| ctx.world.body_mut(b)) else { continue };
                            let short = going - body.linear_velocity;
                            body.linear_velocity += short.clamp_length_max(THRUST_PUSH * 0.5 / body.mass() * dt);
                        }
                    }
                    (from + hand * size, pointing(to, self.edge))
                } else {
                    let out = (if two { 0.36 } else { 0.4 } + 0.1 * swung) * size;
                    // whoever's looked out of holds it where they can see it and the hand that has it, and it goes from there
                    let rests = match ctx.humans[self.human].steadied {
                        Some(_) => eye + (look * 0.45 + right * if two { 0.1 } else { 0.17 } - up * 0.24) * size,
                        None => from + way * out,
                    };
                    let (at, turn) = match self.rubs(ctx) {
                        // a mop's head on the floor and its handle up to them
                        Some(spot) => {
                            let hands = from + look.with_y(0.0).normalize_or(look) * 0.3 * size - Vec3::Y * 0.3 * size;
                            (hands, pointing((spot - hands).normalize_or(point), self.edge))
                        }
                        None => (rests.lerp(from + way * out, swung), pointing(point, self.edge)),
                    };
                    let (at, turn, about) = match self.stroke.as_ref().and_then(|s| Some((s, s.low?))) {
                        Some((stroke, low)) => {
                            let held = ctx.objects.get(item.object).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).map_or((from, look), |b| (b.to_world(item.grip), b.rotation * Vec3::Z));
                            let (hand, way, edge, lands) = self.brought_down(stroke, low, tool, from, held, size);
                            let up = (stroke.t / stroke.drawn_back()).clamp(0.0, 1.0);
                            self.stoop = self.stoops_to(ctx, from, lands);
                            self.edge = edge;
                            (rests.lerp(hand, up), pointing(guard.lerp(way, up).normalize_or(way), edge), if up < 1.0 { Vec3::ZERO } else { way.cross(edge).normalize_or_zero() })
                        }
                        None => (at, turn, Vec3::ZERO),
                    };
                    self.wield(ctx, &item, at, turn, about, dt);
                    (at, turn)
                }
            }
        };
        self.shoulder_it(ctx, &item, intent.aim, grip);
        let right_arm = arm(chest, -1.0, shoulders[1], grip, turn * in_fist(item.kind).inverse(), size);
        // the left reaches for wherever the thing really is, then helps carry it to where it should be: kept
        // on chasing it, the two hands would push each other off into the sky
        let object = ctx.objects.get(item.object).and_then(|o| o.body);
        let at = object.and_then(|b| ctx.world.body(b)).map(|b| (b.position, b.rotation));
        // raised over something they're looking down past, a gun has their left arm all across the view, so that hand's off it till
        // there's room
        let off = matches!(item.kind, ItemKind::Gun(_)) && self.over && self.pitch < LOOKS_DOWN && self.cramped > if self.second.is_some() { 0.12 } else { 0.06 };
        // and a sword's stood on its point over somebody with the one hand: both of them on it can't get it any steeper than level
        let off = off || self.stroke.as_ref().is_some_and(|s| s.thrust && s.low.is_some());
        if off {
            if let Some(joint) = self.second.take() {
                ctx.world.remove_joint(joint);
            }
        }
        let left_arm = item.left_grip.filter(|_| !off && arm_works(&ctx.humans[self.human], 0)).zip(at).map(|(local, (at, turned))| {
            let real = at + turned * local;
            let (spot, turned) = if self.second.is_some() { (grip + turn * (local - item.grip), turn) } else { (real, turned) };
            let fist = if matches!(item.kind, ItemKind::Gun(_)) { turned * Quat::from_rotation_z(0.9) } else { turned } * in_fist(item.kind).inverse();
            (real, arm(chest, 1.0, shoulders[0], spot, fist, size))
        });
        // with nothing for it to do and them looking down past it, it's kept by their side: swung as they run it went across the view
        let aside = (left_arm.is_none() && ctx.humans[self.human].steadied.is_some() && self.pitch < LOOKS_DOWN).then(|| {
            let ahead = Quat::from_rotation_y(self.yaw) * Vec3::NEG_Z;
            let [out, down, back] = BY_SIDE;
            arm(chest, 1.0, shoulders[0], shoulders[0] - (right * out + Vec3::Y * down + ahead * back) * size, chest, size)
        });
        let human = &mut ctx.humans[self.human];
        human.arms = [left_arm.map(|l| l.1).or(aside), Some(right_arm)];
        if self.second.is_some_and(|j| ctx.world.joint(j).is_none()) {
            self.second = None;
        }
        if let (None, Some((spot, _)), Some((palm, at, _)), Some(object)) = (self.second, left_arm, self.fist(ctx, 0), object) {
            let grip = ctx.humans[self.human].grip[0];
            if at.distance(spot) < 0.07 && grip > 0.2 {
                self.second = ctx.world.add_joint(palm, object, JointDesc::ball(spot).damping(0.5).breakable(540.0 * grip * (ctx.world.body(object).map_or(1.0, |b| (b.mass() / 8.0).clamp(1.0, 4.0)))).tolerates(0.08));
            }
        }
    }

    /// Where a gun's held and points when there's no room for the length of it: brought back to their side, with the stock under
    /// their arm and the barrel still on the mark, and past that dipped, so it doesn't sweep a shelf or push whoever's in front of
    /// it out of the way. Over a counter it's raised instead.
    fn drawn_in(&mut self, ctx: &Context, item: &Item, gun: &crate::ballistics::Gun, shoulder: Vec3, grip: Vec3, look: Vec3) -> (Vec3, Vec3) {
        const BACK: f32 = 0.07;
        const DIPS: f32 = 1.15;
        /// A grip held at the side: how far out from the shoulder it is, below it and behind it, m.
        const SIDE: [f32; 3] = [0.06, 0.3, 0.04];
        let human = &ctx.humans[self.human];
        let from = shoulder.lerp(grip, 0.3);
        let long = (grip - from).dot(look) + gun.grip_to_muzzle + 0.06;
        let ahead = |way: Vec3| ctx.world.raycast_filtered(from, way, long, |body, b| {
            (!b.is_dynamic() || b.mass() > 1.0) && ctx.object_of(body).is_none_or(|id| id != item.object && Some(id) != item.end && !human.parts.contains(&id))
        });
        let hit = ahead(look);
        let short = hit.map_or(0.0, |hit| long - hit.distance);
        self.cramped += (short - self.cramped) * 0.25;
        if let Some(hit) = hit {
            // a wall they're looking down at is no counter: raised, the barrel went into it and the gun was knocked out of their hand
            self.over = hit.point.y < from.y - 0.25 && ahead(look.with_y(0.0).normalize_or(look)).is_none();
        }
        let right = look.cross(Vec3::Y).normalize_or(Vec3::X);
        // the rest of what it's too long by comes off by tipping it
        let tipped = |back: f32| ((gun.grip_to_muzzle - (self.cramped - back)) / gun.grip_to_muzzle).clamp(0.0, 1.0).acos().min(DIPS);
        if self.over {
            let back = self.cramped.min(BACK);
            return (grip - look * back, Quat::from_axis_angle(right, tipped(back) * 0.6) * look);
        }
        // dipped where it was, up by their eyes, the stock came up across them as the muzzle went down
        let side = shoulder + (right * SIDE[0] - Vec3::Y * SIDE[1] - look.with_y(0.0).normalize_or(look) * SIDE[2]) * human.flesh.scale;
        let most = (grip - side).dot(look).max(0.05);
        let back = self.cramped.min(most);
        let there = (back / most).sqrt();
        let grip = grip - look * back + (side - grip).reject_from(look) * there;
        let to = self.mark.map_or(look, |mark| (mark - grip).normalize_or(look));
        (grip, Quat::from_axis_angle(right, -tipped(back)) * look.lerp(to, there).normalize_or(look))
    }

    /// The wrists and fingers bring a hand weapon the rest of the way to where it's wanted: the arms alone get it there late and
    /// swing past. What they can do to it is bounded by what a hand can put into a thing that heavy. If it's being brought round
    /// `about` a line, that has what's left once it's in line with what it's for.
    fn wield(&self, ctx: &mut Context, item: &Item, at: Vec3, turn: Quat, about: Vec3, dt: f32) {
        // N and N·m for an ordinary person with both arms behind it; estimates, set so a longsword's tip comes round at the 15
        // to 20 m/s that's been measured of people cutting with one
        const PUSH: f32 = 160.0;
        const TWIST: f32 = 26.0;
        /// How much more of it both wrists have for keeping a blow in line than for swinging it.
        const INTO_LINE: f32 = 2.0;
        let human = &ctx.humans[self.human];
        // and not in the moment of picking it up, or it would come round through whoever's standing there
        let ready = ((ctx.time - self.took) / TAKES).clamp(0.0, 1.0);
        let able = ready * human.strength * human.grip[1] * human.muscles[RIGHT + WRIST][0].min(human.muscles[RIGHT + ELBOW][0]);
        let chest = self.body(ctx, CHEST).map_or(Vec3::ZERO, |(_, b)| b.linear_velocity);
        let Some(handle) = ctx.objects.get(item.object).and_then(|o| o.body) else { return };
        let end = item.end.and_then(|end| ctx.objects.get(end)?.body);
        let mass = [Some(handle), end].into_iter().flatten().filter_map(|b| ctx.world.body(b)).map(|b| b.mass()).sum::<f32>().max(0.1);
        // only someone trained does but for the time a blow takes: other people's arms are left to do what they can
        if human.strength <= 1.0 && self.stroke.is_none() {
            return;
        }
        // and what hangs from a sling or a harness that takes most of the weight needs less of them, as good as up to four times
        // as strong for it (the same as in `human::hold`; an estimate)
        let able = able * (mass / 8.0).clamp(1.0, 4.0);
        let Some(body) = ctx.world.body(handle) else { return };
        let grip = body.to_world(item.grip);
        // about its middle it turns as a rod as long as it is
        let long = item.tip.distance(item.grip).max(0.2);
        let inertia = mass * long * long / 3.0;
        let mut off = turn * body.rotation.inverse();
        if off.w < 0.0 {
            off = -off;
        }
        // hard while it's well off, easing as it comes in: the arm's own muscles act on where it was 30 ms ago, and the two
        // would shake it between them if both held it to the last degree
        let (off, away) = (off.to_scaled_axis(), at - grip);
        let firm = |by: f32, full: f32| (by / full).min(1.0);
        let (hard, near) = (firm(off.length(), 0.25), firm(away.length(), 0.12));
        let (spin, most) = ((off * (7.0 + 15.0 * hard) - body.angular_velocity) * (0.16 + 0.34 * hard), TWIST * able / inertia * dt);
        let into_line = spin.reject_from_normalized(about).clamp_length_max(most * if about == Vec3::ZERO { 1.0 } else { INTO_LINE });
        let spin = if about == Vec3::ZERO { spin.clamp_length_max(most) } else { into_line + spin.project_onto_normalized(about).clamp_length_max((most * most - into_line.length_squared()).max(0.0).sqrt()) };
        let going = chest + (away * (6.0 + 12.0 * near)).clamp_length_max(9.0);
        let shove = ((going - body.velocity_at(grip)) * (0.14 + 0.36 * near)).clamp_length_max(PUSH * able / mass * dt);
        for handle in [Some(handle), end].into_iter().flatten() {
            if let Some(body) = ctx.world.body_mut(handle) {
                body.linear_velocity += shove + spin.cross(body.position - grip);
                body.angular_velocity += spin;
            }
        }
    }

    /// What's in the middle of the view that a bare hand could take hold of.
    pub fn grabbable(&self, ctx: &Context) -> Option<InReach> {
        let human = &ctx.humans[self.human];
        let free = (0..2).any(|hand| !human.grips(hand) && arm_works(human, hand)) && human.grab.is_none();
        if !free || self.driving.is_some() || !can_act(human) || !can_stand(human) {
            return None;
        }
        grab::in_reach(ctx, self.human, ctx.camera.position, self.look())
    }

    /// Whether what's in both hands is a mop.
    pub fn has_mop(&self) -> bool {
        matches!(self.held.map(|h| h.kind), Some(ItemKind::Tool(tool)) if tool.name == "mop")
    }

    /// Rubs at whatever's in the middle of the view with what's in hand, a mop or something that soaks things up, and gets blood off
    /// it a bit at a time. True if there was any.
    pub fn wipe(&mut self, ctx: &mut Context) -> bool {
        const EVERY: f32 = 0.12;
        let mop = self.has_mop();
        let human = &ctx.humans[self.human];
        if !can_act(human) || !can_stand(human) || !mop && human.grab.is_none() {
            return false;
        }
        let held: Vec<BodyHandle> = human.grab.as_ref().map(|g| g.body).into_iter().collect();
        let hit = ctx.world.raycast_filtered(ctx.camera.position, self.look(), if mop { 3.0 } else { 2.3 }, |body, b| {
            !held.contains(&body) && (!b.is_dynamic() || b.mass() > 8.0) && ctx.object_of(body).is_none_or(|id| !human.parts.contains(&id) && self.held.is_none_or(|i| i.object != id && i.end != Some(id)))
        });
        let Some(hit) = hit else { return false };
        self.wiping = Some((hit.point, ctx.time));
        if ctx.time < self.wipes_at {
            return true;
        }
        self.wipes_at = ctx.time + EVERY;
        ctx.gore.wipe(hit.point, if mop { 0.42 } else { 0.22 }, 0.4)
    }

    /// Where the hands go rubbing, round and round, if they are.
    fn rubs(&self, ctx: &Context) -> Option<Vec3> {
        let (at, when) = self.wiping.filter(|w| ctx.time - w.1 < 0.2)?;
        let round = ctx.time * 9.0;
        Some(at + Vec3::new(round.cos(), 0.0, round.sin()) * if self.has_mop() { 0.14 } else { 0.08 } + Vec3::Y * 0.03 * (when > 0.0) as u8 as f32)
    }

    /// Whether a bare hand has hold of something.
    pub fn grabs(&self, ctx: &Context) -> bool {
        ctx.humans[self.human].grab.is_some()
    }

    /// Takes hold of things, lets them go, throws them and keeps them where they're wanted, and puts the hands on them.
    fn grasp(&mut self, ctx: &mut Context, intent: &Intent, eye: Vec3) {
        let facing = self.yaw + std::f32::consts::PI;
        let was = std::mem::replace(&mut self.grabbing, intent.grab);
        let pressed = intent.grab && !was;
        let has = self.grabs(ctx);
        if pressed {
            (self.grabbed_at, self.took_it) = (ctx.time, !has);
            if has {
                grab::let_go(ctx, self.human, None);
            } else if let Some(thing) = self.grabbable(ctx) {
                self.out = CARRIED_AT;
                match thing.what {
                    What::Loose(body) => {
                        grab::take_hold(ctx, self.human, body, thing.at, facing);
                    }
                    What::Shelved => {
                        let body = ctx.take_goods(thing.at - self.look() * 0.05, self.look(), 0.6).and_then(|id| ctx.objects.get(id)?.body);
                        if let Some((body, at)) = body.and_then(|b| Some((b, ctx.world.body(b)?.position))) {
                            if grab::take_hold(ctx, self.human, body, at, facing) {
                                grab::ease_out(ctx, self.human);
                            }
                        }
                    }
                    What::Puppet(id) => self.wanted = Some((id, thing.at)),
                }
            }
        }
        // somebody nobody's touched yet has to be made a body first, which may take a few frames
        if let Some((id, at)) = self.wanted.filter(|_| ctx.time - self.grabbed_at < 0.8 && !self.grabs(ctx)) {
            if let Some(h) = ctx.woken(id).or_else(|| ctx.wake(id)) {
                self.wanted = None;
                let nearest = ctx.humans[h].parts.iter().filter_map(|&p| ctx.objects.get(p)?.body).filter_map(|b| Some((b, ctx.world.body(b)?.position))).min_by(|a, b| a.1.distance_squared(at).total_cmp(&b.1.distance_squared(at)));
                if let Some((body, middle)) = nearest {
                    grab::take_hold(ctx, self.human, body, middle.lerp(at, 0.5), facing);
                }
            }
        } else {
            self.wanted = None;
        }
        if !self.grabs(ctx) {
            return;
        }
        if intent.throw {
            return grab::let_go(ctx, self.human, Some((self.look() + Vec3::Y * 0.12).normalize()));
        }
        if !intent.grab && self.took_it && ctx.time - self.grabbed_at > TAP {
            // held for as long as the key was
            self.took_it = false;
            return grab::let_go(ctx, self.human, None);
        }
        if !intent.grab {
            self.took_it = false;
        }
        self.out = (self.out + intent.hold_out).clamp(CARRIED[0], CARRIED[1]);
        grab::aim(ctx, self.human, eye, self.look(), self.out, facing);
        if let Some(at) = self.rubs(ctx) {
            grab::rub(ctx, self.human, at);
        }
        self.hands_on(ctx);
    }

    /// The arms go to what they have hold of.
    fn hands_on(&self, ctx: &mut Context) {
        let Some((_, chest)) = self.body(ctx, CHEST) else { return };
        let chest = chest.rotation;
        let human = &ctx.humans[self.human];
        let Some((grab, at)) = human.grab.as_ref().and_then(|g| Some((g, g.hand_goes(ctx)?))) else { return };
        let (hand, both, size, build, way) = (grab.hand, grab.both, human.flesh.scale, human.flesh.template.build, grab.way());
        let look = self.look();
        let across = look.cross(Vec3::Y).normalize_or(Vec3::X);
        for (k, side) in [1.0, -1.0].into_iter().enumerate().filter(|&(k, _)| k == hand || both) {
            let Some(shoulder) = self.place(ctx, CHEST, human::joint_at(&build, [LEFT, RIGHT][k] + SHOULDER)) else { continue };
            // the other hand takes it beside the first, or a carried thing by its other side
            let beside = if k == hand { 0.0 } else if way == Way::Carried { 0.2 } else { 0.1 };
            let to = at - across * side * beside;
            let along = (to - shoulder).normalize_or(look);
            let fist = pointing((Vec3::Y - along * along.y).normalize_or(look.with_y(0.0).normalize_or(Vec3::Z)), along);
            ctx.humans[self.human].arms[k] = Some(arm(chest, side, shoulder, to, fist, size));
        }
    }

    fn unarmed(&mut self, ctx: &mut Context, intent: Intent) {
        let human = &ctx.humans[self.human];
        if self.held.is_some() || human.grab.is_some() || !can_stand(human) || self.driving.is_some() {
            self.blow = None;
            return;
        }
        let now = ctx.time;
        if self.blow.as_ref().is_some_and(|b| now - b.start >= 0.65 || !can_strike(human, b.strike, b.side)) {
            self.blow = None;
        }
        if self.blow.is_none() {
            if let Some(strike) = intent.strike {
                self.blow = [1, 0].into_iter().find(|&side| can_strike(human, strike, side))
                    .map(|side| Blow { strike, side, start: now, landed: false });
            }
        }
        if intent.hands == Hands::Free && self.blow.is_none() {
            return;
        }
        let (Some((_, chest)), Some((_, head))) = (self.body(ctx, CHEST), self.body(ctx, HEAD)) else { return };
        let (chest, head) = (chest.rotation, head.position);
        let size = human.flesh.scale;
        let front = self.look().with_y(0.0).normalize_or(Vec3::Z);
        let across = front.cross(Vec3::Y);
        let mut arms = human.arms;
        let mut closed = [false; 2];
        for (hand, side) in [1.0, -1.0].into_iter().enumerate() {
            if !arm_works(human, hand) {
                continue;
            }
            let shoulder = self.place(ctx, CHEST, human::joint_at(&ctx.humans[self.human].flesh.template.build, [LEFT, RIGHT][hand] + SHOULDER)).unwrap_or(head);
            let fist = pointing(-Vec3::Y, -front);
            let spot = match intent.hands {
                Hands::Free => None,
                Hands::Guard => Some(head + (front * 0.24 + across * side * -0.13 - Vec3::Y * 0.19) * size),
                Hands::Cover => Some(head + (across * side * -0.09 + Vec3::Y * 0.04) * size),
                Hands::Up => Some(shoulder + (front * 0.13 + across * side * -0.16 + Vec3::Y * 0.35) * size),
            };
            let punch = self.blow.as_ref().filter(|b| b.side == hand && b.strike == Strike::Punch && now - b.start < 0.38);
            if let Some(blow) = punch {
                let out = if now - blow.start < 0.13 { 0.19 } else { 0.55 };
                let to = shoulder + (self.look() * out + across * side * -0.04) * size;
                arms[hand] = Some(arm(chest, side, shoulder, to, pointing(self.look(), Vec3::Y), size));
            } else if let Some(spot) = spot {
                arms[hand] = Some(arm(chest, side, shoulder, spot, fist, size));
            }
            closed[hand] = punch.is_some() || intent.hands == Hands::Guard;
        }
        let human = &mut ctx.humans[self.human];
        human.arms = arms;
        human.grasp = closed;
        let Some(blow) = &mut self.blow else { return };
        let elapsed = now - blow.start;
        if blow.strike == Strike::Kick && elapsed < 0.38 {
            human.kick = Some((blow.side, if elapsed < 0.16 { 0.5 } else { 1.0 }));
        }
        if blow.landed || elapsed < if blow.strike == Strike::Punch { 0.20 } else { 0.23 } {
            return;
        }
        blow.landed = true;
        let (strike, side) = (blow.strike, [1.0, -1.0][blow.side]);
        let (segment, origin, way, reach, impact) = match strike {
            Strike::Punch => (CHEST, Vec3::new(side * 0.12, 1.43, 0.06), self.look(), 0.68, 12.0),
            Strike::Kick => (0, Vec3::new(side * 0.08, 0.93, 0.06), (front - Vec3::Y * 0.35).normalize(), 0.92, 20.0),
        };
        let Some(from) = self.place(ctx, segment, origin) else { return };
        ctx.wake_along(from, from + way * reach * size, 0.45);
        let person = &ctx.humans[self.human];
        if let Some(hit) = ctx.world.raycast_filtered(from, way, reach * size, |body, _| {
            ctx.object_of(body).is_none_or(|id| !person.parts.contains(&id))
        }) {
            human::land_blow(ctx, self.human, hit, way, impact);
        }
    }

    /// A stock against the shoulder stays there while they aim, and takes the kick through it.
    fn shoulder_it(&mut self, ctx: &mut Context, item: &Item, aiming: bool, grip: Vec3) {
        let gun = match item.kind {
            ItemKind::Gun(gun) if gun.stocked => gun,
            _ => return,
        };
        if self.butt.is_some_and(|j| ctx.world.joint(j).is_none()) {
            self.butt = None;
        }
        // nor with it drawn back to their side for want of room
        if !aiming || self.cramped > 0.1 {
            if let Some(joint) = self.butt.take() {
                ctx.world.remove_joint(joint);
            }
            return;
        }
        let part = |id| ctx.objects.get(id).and_then(|o| o.body);
        let chest = ctx.humans[self.human].flesh.pieces.iter().find(|p| p.segment == CHEST).and_then(|p| part(p.object));
        let (Some(chest), Some(object), None) = (chest, part(item.object), self.butt) else { return };
        let Some(body) = ctx.world.body(object) else { return };
        // once it's up where it's meant to be: held there from the hip on, it tipped up about its butt as the grip came to the eye
        let up = body.to_world(item.grip).distance(grip) < 0.05;
        if up && (body.rotation * Vec3::Z).angle_between(self.look()) < 0.06 && body.angular_velocity.length() < 0.6 {
            let butt = body.to_world(item.grip + Vec3::new(0.0, 0.0, gun.grip_to_muzzle - gun.length));
            let sling = ctx.world.body(object).map_or(1.0, |b| (b.mass() / 8.0).clamp(1.0, 4.0));
            self.butt = ctx.world.add_joint(chest, object, JointDesc::ball(butt).damping(1.0).breakable(900.0 * sling).tolerates(0.05));
        }
    }

    /// Which way a shot goes from a gun pointing `way`: they bring it most of the way back on to the mark as they
    /// squeeze, if it was nearly there. How much is an estimate. Whoever's played always does: with somebody at their feet or a
    /// long burst the barrel can be anywhere, and nobody watching their own hands would let it go off there.
    fn squeezed(&self, ctx: &Context, muzzle: Vec3, way: Vec3) -> Vec3 {
        let to = self.mark.map_or(way, |mark| (mark - muzzle).normalize_or(way));
        if way.angle_between(to) < if ctx.humans[self.human].steadied.is_some() { 1.4 } else { 0.2 } { way.lerp(to, 0.85).normalize() } else { way }
    }

    fn shoot(&mut self, ctx: &mut Context) {
        let Some(item) = self.held else { return };
        let ItemKind::Gun(gun) = item.kind else { return };
        let Some(handle) = ctx.objects.get(item.object).and_then(|o| o.body) else { return };
        let Some(body) = ctx.world.body(handle) else { return };
        let (muzzle, carried) = (body.to_world(item.tip), body.linear_velocity);
        let dir = self.squeezed(ctx, muzzle, body.rotation * Vec3::Z);
        let (muzzle, dir) = self.held_against(ctx, item, muzzle).unwrap_or((muzzle, dir));
        self.last_shot = Some(ctx.pull_trigger_from(gun, muzzle + dir * 0.03, dir, carried, Some(self.human)));
        // the kick, most of it into the shoulder if there's a stock there to take it
        let kick = -dir * gun.kick();
        self.pushed.1 += kick;
        let shoulder = if gun.stocked { 0.75 } else { 0.0 };
        if let Some(body) = ctx.world.body_mut(handle) {
            body.apply_impulse(kick * (1.0 - shoulder), muzzle);
        }
        self.push_shoulder(ctx, kick * shoulder);
    }

    /// Pushes them where a gun's stock is against them, N·s.
    fn push_shoulder(&self, ctx: &mut Context, impulse: Vec3) {
        let chest = ctx.humans[self.human].flesh.pieces.iter().find(|p| p.segment == CHEST).and_then(|p| ctx.objects.get(p.object)?.body);
        let at = self.place(ctx, CHEST, STOCK_AT);
        if let (Some(chest), Some(at)) = (chest.and_then(|body| ctx.world.body_mut(body)), at) {
            chest.apply_impulse(impulse, at);
        }
    }

    /// Where the muzzle is and points when what they're looking at is nearer than the end of the barrel: anyone draws the gun back
    /// and puts it against them, and a shot from where it's drawn started out on their far side.
    fn held_against(&self, ctx: &Context, item: Item, muzzle: Vec3) -> Option<(Vec3, Vec3)> {
        let (eye, look) = (self.eye_position(ctx)?, self.look());
        let parts = &ctx.humans[self.human].parts;
        // dipped for want of room, it's brought up as they fire
        let reach = (muzzle - eye).dot(look).max(if self.cramped > 0.05 { 1.4 } else { 0.0 });
        let hit = ctx.world.raycast_filtered(eye, look, reach + 0.05, |body, _| {
            ctx.object_of(body).is_none_or(|id| id != item.object && Some(id) != item.end && !parts.contains(&id))
        })?;
        Some((hit.point - look * 0.05, look))
    }

    pub(crate) fn eye_position(&self, ctx: &Context) -> Option<Vec3> {
        // looking down, the neck brings the head forward over the chest; the ragdoll's hardly bends, and their own collar filled the view
        let ahead = Quat::from_rotation_y(self.yaw) * Vec3::NEG_Z;
        let human = &ctx.humans[self.human];
        let eyes = self.place(ctx, HEAD, Vec3::new(0.0, 1.668, 0.065))?;
        if !can_act(human) {
            return Some(eyes);
        }
        // a steadied trunk carries them more evenly than the head on the end of its neck
        let eyes = match self.body(ctx, 0).filter(|_| human.steadied.is_some() && can_stand(human) && !steady::rising(human)) {
            Some((_, hips)) => {
                let at = hips.position.with_y(human.steadied.as_ref().and_then(|s| s.rides).unwrap_or(hips.position.y));
                // which it only does upright: flying, they'd be looking out of their own back
                let bent = Quat::from_scaled_axis(Vec3::Y.cross(human.facing().unwrap_or(ahead)) * human.bowed());
                let upright = (((hips.rotation * Vec3::Y).dot(bent * Vec3::Y) - 0.75) / 0.2).clamp(0.0, 1.0);
                eyes.lerp(at + bent * (Vec3::Y * 0.69 + ahead * 0.065) * human.flesh.scale, 0.85 * upright)
            }
            None => eyes,
        };
        // and they look past their own chest
        Some(self.out_of_things(ctx, eyes + ahead * self.lean() * if human.steadied.is_some() { 1.6 } else { 1.0 }))
    }

    /// `eyes`, or as far on the way there from the middle of their head as doesn't put them in whatever's in front of their face:
    /// it's the head that keeps out of things, and the eyes were leant out of it into the chest of anybody stood close.
    ///
    /// Nor in anybody they're pressed up against: the eyes go by the hips more than the head, and somebody knelt in front of them had
    /// them inside their skull, looking out through their face.
    fn out_of_things(&self, ctx: &Context, eyes: Vec3) -> Vec3 {
        let out = ctx.world.clear_of(self.short_of_things(ctx, eyes), Self::CLEAR, |body, _| {
            ctx.object_of(body).is_some_and(|id| !ctx.humans[self.human].parts.contains(&id) && ctx.objects.get(id).is_some_and(|o| o.bleeds))
        });
        eyes + (out - eyes).clamp_length_max(0.4)
    }

    /// How far off the corners of the nearest that's drawn are, m (see `Camera::near`).
    const CLEAR: f32 = 0.1;

    fn short_of_things(&self, ctx: &Context, eyes: Vec3) -> Vec3 {
        let Some(middle) = self.place(ctx, HEAD, Vec3::new(0.0, 1.668, 0.0)) else { return eyes };
        let Some(way) = (eyes - middle).try_normalize() else { return eyes };
        let (far, beside) = (eyes.distance(middle), way.cross(Vec3::Y).normalize_or_zero() * 0.06);
        let own = &ctx.humans[self.human].parts;
        let theirs = |id| own.contains(&id) || self.held.is_some_and(|i| i.object == id || i.end == Some(id));
        let room = [-beside, Vec3::ZERO, beside].into_iter()
            .filter_map(|off| ctx.world.raycast_filtered(middle + off, way, far + Self::CLEAR, |body, _| ctx.object_of(body).is_none_or(|id| !theirs(id))))
            .map(|hit| hit.distance - Self::CLEAR)
            .fold(far, f32::min);
        middle + way * room.max(0.0)
    }

    /// How far forward of where they'd be looking level the eyes are, m.
    fn lean(&self) -> f32 {
        0.16 * (-self.pitch).clamp(0.0, 1.3).sin()
    }

    /// Looks out of their eyes: wherever the head is, and wherever it's lying once they can't hold it up.
    fn see(&mut self, ctx: &mut Context, dt: f32) {
        // where the head was drawn, or the eyes would go by the world's steps and not with what's seen of the rest of them
        ctx.world.show_part_way(ctx.share);
        self.see_from_there(ctx, dt);
        ctx.world.show_as_it_is();
    }

    fn see_from_there(&mut self, ctx: &mut Context, dt: f32) {
        let Some((_, head)) = self.body(ctx, HEAD) else { return };
        let (turn, moving) = (head.rotation, head.linear_velocity);
        // sat in a car, the eyes come round with it
        if let Some((_, way)) = self.driving.and_then(|car| ctx.cars[car].place(ctx, Vec3::ZERO)) {
            let ahead = way * Vec3::Z;
            let heading = (-ahead.x).atan2(-ahead.z);
            let came = self.heading.replace(heading).map_or(0.0, |last| heading - last);
            self.yaw += (came + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        } else {
            self.heading = None;
        }
        let Some(eyes) = self.eye_position(ctx) else { return };
        let human = &ctx.humans[self.human];
        // A head rides out most of what the feet do, and the eyes the rest: they go along at the speed the head's been going
        // and are drawn back to it over a few hundredths of a second, never further off it than they could be and still be in it
        let step = dt * ctx.time_scale;
        self.carried = if human.limp || self.driving.is_some() { moving } else { self.carried.lerp(moving, 1.0 - (-step / 0.09).exp()) };
        let eye = match self.eye {
            Some(last) => {
                let on = last + self.carried * step;
                let on = on.lerp(eyes, 1.0 - (-step / if human.limp { 0.008 } else { 0.05 }).exp());
                eyes + (on - eyes).clamp_length_max(0.045)
            }
            None => eyes,
        };
        self.eye = Some(eye);
        ctx.camera.position = eye;
        // the head's somewhere else by the time the picture's drawn, so the camera rides on it
        if self.driving.is_some() || ctx.can_wait() {
            let from = if self.driving.is_some() { eyes } else { eye };
            let on = self.body(ctx, HEAD).and_then(|(k, b)| Some((ctx.objects.get(ctx.humans[self.human].flesh.pieces[k].object)?.body?, b.to_local(from))));
            ctx.eyes = on;
        }
        if human.limp {
            // out cold, the head looks where it lies
            let way = turn * Vec3::Z;
            let (yaw, pitch) = ((-way.x).atan2(-way.z), way.y.clamp(-0.99, 0.99).asin());
            let t = 1.0 - (-dt / 0.15).exp();
            self.yaw += ((yaw - self.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI) * t;
            self.pitch += (pitch - self.pitch) * t;
        }
        (ctx.camera.yaw, ctx.camera.pitch) = (self.yaw, self.pitch);
        // the eyes are inside the head: its skin, scalp, eyes and wound walls aren't drawn to this camera, only to the shadows
        let flesh = &ctx.humans[self.human].flesh;
        let mesh = |object| ctx.objects.get(object).map(|o| o.mesh);
        let (skin, walls) = (mesh(flesh.mesh), mesh(flesh.walls_object));
        ctx.renderer.set_hidden_head_meshes(skin, walls);
        // a gun's seen whole: its receiver was sliced open where it comes nearest, and the hand showed inside it
        let held = self.held.filter(|item| !matches!(item.kind, ItemKind::Gun(_))).into_iter().flat_map(|item| [Some(item.object), item.end]);
        let own = flesh.clothes.iter().map(|worn| worn.object).chain(held).flatten().filter_map(mesh);
        ctx.renderer.set_own_meshes(own.chain(skin).chain(walls).collect::<Vec<_>>());
    }
}

pub(crate) fn can_act(human: &Human) -> bool {
    human.vitals.conscious && !human.limp
}

pub(crate) fn can_stand(human: &Human) -> bool {
    human.mind.stance == Stance::Up && (human.legs == [true; 2] || human.mind.willed) && !human.seated
}

pub(crate) fn arm_works(human: &Human, hand: usize) -> bool {
    let side = [LEFT, RIGHT][hand];
    human.grip[hand] > 0.35 && [SHOULDER, ELBOW, WRIST].into_iter()
        .all(|joint| human.muscles[side + joint].into_iter().all(|strength| strength > 0.45))
}

pub(crate) fn can_strike(human: &Human, strike: Strike, side: usize) -> bool {
    can_act(human) && can_stand(human) && match strike {
        Strike::Punch => {
            let arm = [7..=9, 13..=15][side].clone();
            arm_works(human, side) && !human.injuries.iter().any(|injury| {
                matches!(injury.harm, Harm::Cut | Harm::Shot | Harm::Broken | Harm::Crushed | Harm::TornApart)
                    && human.flesh.template.segment_of_structure(injury.structure).is_some_and(|segment| arm.contains(&segment))
            })
        }
        Strike::Kick => [LEFT, RIGHT].into_iter().all(|leg| [HIP, KNEE, ANKLE].into_iter()
            .all(|joint| human.muscles[leg + joint].into_iter().all(|strength| strength > 0.45))),
    }
}

/// The turns of a shoulder, elbow and wrist that put a fist at `grip`, turned `fist`: the law of cosines
/// on the upper arm and forearm, with the elbow hanging down and a little out. `side` is 1 for the left.
pub(crate) fn arm(chest: Quat, side: f32, shoulder: Vec3, grip: Vec3, fist: Quat, size: f32) -> [Quat; 3] {
    let (upper, fore) = (UPPER_ARM * size, FOREARM * size);
    let wrist = grip + fist * Vec3::Y * FIST * size;
    let to = wrist - shoulder;
    let reach = to.length().clamp(0.1 * size, (upper + fore) * 0.995);
    let way = to.normalize_or(chest * Vec3::Z);
    let along = (upper * upper + reach * reach - fore * fore) / (2.0 * reach);
    let out = (upper * upper - along * along).max(0.0).sqrt();
    let hang = chest * Vec3::new(side * 0.8, -0.65, -0.2);
    let bent = (hang - way * hang.dot(way)).normalize_or(way.any_orthonormal_vector());
    let elbow = shoulder + way * along + bent * out;
    let u = (elbow - shoulder).normalize_or(way);
    let f = (shoulder + way * reach - elbow).normalize_or(way);
    // an elbow bends the forearm towards the upper arm's front, so that's where its front has to be
    let front = (f - u * f.dot(u)).normalize_or(chest * Vec3::Z);
    let upper_turn = Quat::from_mat3(&Mat3::from_cols(-u.cross(front), -u, front));
    let bend = Quat::from_rotation_x(-u.angle_between(f));
    let fore_turn = upper_turn * bend;
    [chest.inverse() * upper_turn, bend, fore_turn.inverse() * fist]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arm_gets_the_fist_where_its_wanted() {
        let shoulder = Vec3::new(-0.18, 1.43, 0.0);
        for (grip, fist) in [(Vec3::new(-0.1, 1.3, 0.4), Quat::from_rotation_x(-1.5)), (Vec3::new(-0.35, 1.5, 0.3), Quat::from_rotation_x(-1.2)), (Vec3::new(0.05, 1.1, 0.35), Quat::from_rotation_x(-0.9))] {
            let [s, e, w] = arm(Quat::IDENTITY, -1.0, shoulder, grip, fist, 1.0);
            // forwards down the arm again
            let elbow = shoulder + s * Vec3::NEG_Y * UPPER_ARM;
            let wrist = elbow + s * e * Vec3::NEG_Y * FOREARM;
            let hand = s * e * w;
            let got = wrist + hand * Vec3::NEG_Y * FIST;
            assert!(got.distance(grip) < 1e-3, "wanted {grip}, got {got}");
            assert!(hand.angle_between(fist) < 1e-2);
        }
    }

    #[test]
    fn a_fist_holds_a_gun_forward_and_a_handle_up() {
        let raised = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        let gun = raised * in_fist(ItemKind::Gun(&crate::ballistics::GUNS[1]));
        assert!((gun * Vec3::Z).z > 0.97 && (gun * Vec3::Y).y > 0.97, "{} {}", gun * Vec3::Z, gun * Vec3::Y);
        let sword = raised * in_fist(ItemKind::Tool(&crate::items::HAND_TOOLS[1]));
        let (point, edge) = (sword * Vec3::Z, sword * Vec3::NEG_Y);
        assert!(point.y > 0.5 && point.z > 0.5, "points {point}");
        assert!(edge.z > 0.5 && edge.y < 0.0, "its edge faces {edge}");
    }

    /// Someone with `kind` in hand doing as `intent` says for `seconds`, with someone else `away` m in front.
    #[cfg(windows)]
    fn armed(kind: ItemKind, away: f32, seconds: f32, intent: impl Fn(f32) -> Intent, then: impl Fn(&Context, &Player, usize)) {
        armed_as(false, kind, away, seconds, intent, then)
    }

    fn armed_as(trained: bool, kind: ItemKind, away: f32, seconds: f32, intent: impl Fn(f32) -> Intent, then: impl Fn(&Context, &Player, usize)) {
        use glengine_physics::Shape;
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(20.0, 0.5, 20.0))).with_position(Vec3::NEG_Y * 0.5), glengine_render::Material::CONCRETE);
            let mut player = Player::spawn(ctx, Vec3::ZERO, 0.0);
            if trained {
                player.train(ctx);
            }
            let item = crate::items::spawn_item(ctx, kind, Vec3::new(0.0, 1.2, -0.5), Quat::IDENTITY);
            player.take(ctx, item);
            let other = spawn_human(ctx, Vec3::NEG_Z * away, 0.0, 1.75, 75.0);
            let dt = 1.0 / 60.0;
            for k in 0..(seconds * 60.0) as usize {
                player.update(ctx, intent(k as f32 * dt), dt);
                ctx.step_physics(dt);
                ctx.time += dt;
            }
            then(ctx, &player, other);
        });
    }

    #[cfg(windows)]
    #[test]
    fn a_click_cuts_whoever_is_in_front() {
        let sword = ItemKind::Tool(&crate::items::HAND_TOOLS[1]);
        // looking at their chest
        let click = |thrust: bool| move |t: f32| {
            let now = (1.0..1.02).contains(&t);
            Intent { mouse: Vec2::new(0.0, if t < 0.5 { -0.35 / 30.0 } else { 0.0 }), cut: !thrust && now, thrust: thrust && now, ..Default::default() }
        };
        for (trained, thrust, away) in [false, true].into_iter().flat_map(|trained| [(false, 0.9), (false, 1.0), (false, 1.2), (true, 1.1), (true, 1.3)].map(|(thrust, away)| (trained, thrust, away))) {
            armed_as(trained, sword, away, 1.9, click(thrust), |ctx, _, other| {
                let injuries = &ctx.humans[other].injuries;
                let deeper = injuries.iter().filter(|i| i.time >= 1.0 && i.harm == Harm::Cut && !ctx.humans[other].structures()[i.structure].name.starts_with("skin")).count();
                assert!(deeper > 0, "trained {trained}, thrust {thrust} at {away} m: {:?}", ctx.humans[other].injury_report());
            });
        }
    }

    /// A cut goes through what's looked at, short people and tall: set at one height for everybody, it went over the heads of some.
    #[cfg(windows)]
    #[test]
    fn a_cut_at_their_chest_lands_however_tall_they_are() {
        use glengine_physics::Shape;
        let sword = crate::items::HAND_TOOLS.iter().find(|t| t.name == "longsword").unwrap();
        let from = |sides: [f32; 3]| sides.into_iter().flat_map(|side| [1.4, 1.7].map(|away| (side, away)));
        for (height, (side, away)) in [1.52, 1.65, 1.8].into_iter().flat_map(|height| from([-1.0, 0.0, 1.0]).map(move |at| (height, at))) {
            crate::context::tests::with_test_context(|ctx| {
                ctx.clear();
                ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(30.0, 0.5, 30.0))).with_position(Vec3::NEG_Y * 0.5), glengine_render::Material::CONCRETE);
                let mut player = Player::spawn(ctx, Vec3::ZERO, 0.0);
                player.train(ctx);
                let item = crate::items::spawn_item(ctx, ItemKind::Tool(sword), Vec3::new(0.0, 1.2, -0.5), Quat::IDENTITY);
                player.take(ctx, item);
                let dt = 1.0 / 60.0;
                let go_on = |ctx: &mut Context, player: &mut Player, intent: Intent| {
                    player.update(ctx, intent, dt);
                    ctx.step_physics(dt);
                    ctx.time += dt;
                };
                (0..60).for_each(|_| go_on(ctx, &mut player, Intent::default()));
                // whoever it is comes once it's in hand, or taking it up would knock them over
                ctx.spawn_puppet(crate::Person::new(crate::Build::MAN, height, 4), Vec3::NEG_Z * away, 0.0);
                for k in 0..150 {
                    let eye = ctx.camera.position;
                    let chest = ((0.72 * height - eye.y) / (away + eye.z - 0.1)).atan();
                    // looking at their chest, and a flick to one side to pick which way it goes
                    let down = if k < 54 { ((chest - player.pitch) * 0.2).clamp(-0.05, 0.05) } else { 0.0 };
                    let flick = if (57..60).contains(&k) { side * 0.03 } else { 0.0 };
                    go_on(ctx, &mut player, Intent { mouse: Vec2::new(flick, down), cut: k == 60, ..Default::default() });
                }
                let hurts: Vec<String> = ctx.humans.iter().enumerate().filter(|(h, _)| *h != player.human).flat_map(|(_, h)| h.injury_report()).collect();
                assert!(hurts.iter().any(|h| h.contains(" cut at") && !h.starts_with("skin")), "{height} m tall, {away} m off, from {side}: {hurts:?}");
            });
        }
    }

    /// A blade brought down on a counter over and over is stopped by it and stays in the hand.
    #[cfg(windows)]
    #[test]
    fn a_sword_that_hits_a_counter_isnt_lost() {
        use glengine_physics::Shape;
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(30.0, 0.5, 30.0))).with_position(Vec3::NEG_Y * 0.5), glengine_render::Material::CONCRETE);
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(1.5, 0.5, 0.35))).with_position(Vec3::new(0.0, 0.5, -0.85)), glengine_render::Material::WOOD);
            let mut player = Player::spawn(ctx, Vec3::ZERO, 0.0);
            player.train(ctx);
            let sword = crate::items::HAND_TOOLS.iter().find(|t| t.name == "longsword").unwrap();
            let item = crate::items::spawn_item(ctx, ItemKind::Tool(sword), Vec3::new(0.0, 1.4, -0.5), Quat::IDENTITY);
            player.take(ctx, item);
            let dt = 1.0 / 60.0;
            for k in 0..480 {
                // looking down at it, and drawing the view down as they click brings it straight down
                let mouse = Vec2::new(0.0, if k < 40 { -0.6 / 40.0 } else if k % 80 > 70 { -0.02 } else if k % 80 < 10 { 0.02 } else { 0.0 });
                player.update(ctx, Intent { mouse, cut: k > 60 && k % 80 == 0, ..Default::default() }, dt);
                ctx.step_physics(dt);
                ctx.time += dt;
            }
            let held = player.held.expect("they let go of it");
            let grip = ctx.world.body(ctx.objects.get(held.object).unwrap().body.unwrap()).unwrap().to_world(held.grip);
            let fist = player.fist(ctx, 1).unwrap().1;
            assert!(grip.distance(fist) < 0.12, "it's {} m from the hand", grip.distance(fist));
        });
    }

    /// A blade and its handle are one piece in every picture there is of them, those between two steps of the world as well: held
    /// still, walked about with, swung at nothing, at somebody and at a wall.
    #[cfg(windows)]
    #[test]
    fn a_blade_never_bends() {
        use glengine_physics::Shape;
        let mut bent = Vec::new();
        for name in ["kitchen knife", "machete", "longsword", "dagger", "meat cleaver", "crowbar", "hand axe", "baseball bat", "sledgehammer"] {
            crate::context::tests::with_test_context(|ctx| {
                ctx.clear();
                ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(30.0, 0.5, 30.0))).with_position(Vec3::NEG_Y * 0.5), glengine_render::Material::CONCRETE);
                ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(0.1, 1.5, 2.0))).with_position(Vec3::new(1.2, 1.5, -1.5)), glengine_render::Material::CONCRETE);
                let mut player = Player::spawn(ctx, Vec3::ZERO, 0.0);
                player.train(ctx);
                let tool = crate::items::HAND_TOOLS.iter().find(|t| t.name == name).unwrap();
                let item = crate::items::spawn_item(ctx, ItemKind::Tool(tool), Vec3::new(0.0, 1.2, -0.5), Quat::IDENTITY);
                player.take(ctx, item);
                spawn_human(ctx, Vec3::NEG_Z * 1.6, 0.0, 1.75, 75.0);
                let [hilt, end] = [Some(item.object), item.end].map(|id| ctx.objects.get(id.unwrap()).unwrap().body.unwrap());
                let place = |ctx: &Context| {
                    let [hilt, end] = [hilt, end].map(|b| ctx.world.body(b).unwrap());
                    let middle = hilt.rotation.inverse() * (end.position - hilt.position);
                    (middle, (hilt.rotation.inverse() * end.rotation).to_scaled_axis().length())
                };
                let made = place(ctx).0;
                let dt = 1.0 / 60.0;
                // the most its middle's been out of its place in any picture, m, and the most it's been turned, rad
                let mut most = [("still", 0.0f32, 0.0f32), ("walking", 0.0, 0.0), ("cutting", 0.0, 0.0), ("thrusting", 0.0, 0.0), ("at a wall", 0.0, 0.0)];
                for k in 0..420 {
                    let phase = [60, 120, 210, 270, 420].iter().position(|&end| k < end).unwrap();
                    let mouse = if phase == 4 && k < 290 { Vec2::new(0.08, 0.0) } else if (118..120).contains(&k) { Vec2::new(0.06, 0.0) } else { Vec2::ZERO };
                    let walk = if phase == 1 { Vec2::new(0.0, if k < 90 { -1.0 } else { 1.0 }) } else { Vec2::ZERO };
                    let cut = phase == 2 && k % 45 == 0 || phase == 4 && k % 50 == 0;
                    player.update(ctx, Intent { mouse, walk, cut, thrust: phase == 3 && k % 60 == 30, ..Default::default() }, dt);
                    ctx.step_physics(dt);
                    ctx.time += dt;
                    for share in [0.0, 0.2, 0.5, 0.8, 1.0] {
                        ctx.world.show_part_way(share);
                        let (middle, turned) = place(ctx);
                        ctx.world.show_as_it_is();
                        most[phase].1 = most[phase].1.max(middle.distance(made));
                        most[phase].2 = most[phase].2.max(turned);
                    }
                }
                for (doing, off, turned) in most {
                    if off > 2.0e-4 || turned > 0.002 {
                        bent.push(format!("{name} {doing}: {:.2} mm and {:.2} degrees out of true", off * 1000.0, turned.to_degrees()));
                    }
                }
            });
        }
        assert!(bent.is_empty(), "{bent:#?}");
    }

    /// How somebody's down, for being swung at.
    #[cfg(windows)]
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Lies {
        Back,
        Front,
        Side,
        Curled,
        Knees,
    }

    /// One click with `name` by whoever's played at `segment` of somebody who's down, looked at from `off` m away from it, `round`
    /// rad round from their left: what it did to them, by segment, and how long after the click, s, and which of them was in the
    /// middle of the view.
    #[cfg(windows)]
    fn swing_at_somebody_down(name: &str, thrust: bool, lies: Lies, segment: usize, off: f32, round: f32) -> (Vec<(usize, f32)>, usize) {
        use glengine_physics::{BodyKind, Shape};
        let (mut hurt, mut seen) = (Vec::new(), segment);
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(30.0, 0.5, 30.0))).with_position(Vec3::NEG_Y * 0.5), glengine_render::Material::CONCRETE);
            let other = spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
            let mut bends = [Quat::IDENTITY; JOINT_COUNT];
            let (at, turn) = match lies {
                Lies::Back => (0.2, Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
                Lies::Front => (0.2, Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
                Lies::Side | Lies::Curled => (0.25, Quat::from_rotation_z(std::f32::consts::FRAC_PI_2) * Quat::from_rotation_y(0.0)),
                Lies::Knees => (0.5, Quat::IDENTITY),
            };
            for side in [LEFT, RIGHT] {
                let (hip, knee) = match lies {
                    Lies::Curled => (-1.3, 1.6),
                    Lies::Knees => (0.0, 1.5),
                    _ => (0.0, 0.1),
                };
                (bends[side + HIP], bends[side + KNEE]) = (Quat::from_rotation_x(hip), Quat::from_rotation_x(knee));
            }
            arrange(ctx, other, Vec3::Y * at, turn, &bends, Vec3::ZERO);
            let hold = |ctx: &mut Context, kind| {
                for part in ctx.humans[other].parts.clone() {
                    ctx.objects.get(part).and_then(|o| o.body).and_then(|b| ctx.world.body_mut(b)).unwrap().kind = kind;
                }
            };
            if lies == Lies::Knees { hold(ctx, BodyKind::Static) } else { ctx.knock_out(other) }
            let dt = 1.0 / 60.0;
            for _ in 0..50 {
                ctx.step_physics(dt);
                ctx.time += dt;
            }
            let place = |ctx: &Context| crate::human::part(ctx, other, segment).map(|(_, b)| b.position);
            let away = Quat::from_rotation_y(round) * Vec3::X;
            let feet = place(ctx).unwrap().with_y(0.0) + away * off;
            let mut player = Player::spawn(ctx, feet, away.x.atan2(away.z));
            player.train(ctx);
            let tool = crate::items::HAND_TOOLS.iter().find(|t| t.name == name).unwrap();
            let item = crate::items::spawn_item(ctx, ItemKind::Tool(tool), feet + Vec3::Y * 1.2, Quat::from_rotation_x(-1.5));
            player.take(ctx, item);
            let end = item.end.and_then(|e| ctx.objects.get(e)?.body).unwrap();
            let (mut clicked, mut thumps) = (0.0, Vec::new());
            for k in 0..170 {
                if k == 70 {
                    clicked = ctx.time;
                    let human = &ctx.humans[other];
                    let hit = ctx.world.raycast_filtered(ctx.camera.position, player.look(), 3.0, |body, _| ctx.object_of(body).is_some_and(|id| human.parts.contains(&id)));
                    seen = hit.and_then(|h| ctx.object_of(h.body)).and_then(|id| human.parts.iter().position(|&p| p == id)).unwrap_or(segment);
                    // let go of, somebody on their knees is up again before anything lands
                    if lies != Lies::Knees {
                        hold(ctx, BodyKind::Dynamic);
                    }
                }
                let Some(to) = place(ctx).map(|p| (p - ctx.camera.position).normalize()) else { break };
                let ahead = player.look();
                let right = (ahead.x * to.z - ahead.z * to.x).atan2(ahead.x * to.x + ahead.z * to.z);
                let mouse = if k < 5 { Vec2::ZERO } else { Vec2::new(right, to.y.asin() - ahead.y.asin()).clamp_length_max(0.09) };
                player.update(ctx, Intent { mouse, cut: k == 70 && !thrust, thrust: k == 70 && thrust, ..Default::default() }, dt);
                let before = ctx.thumped.iter().any(|t| t.0 == end);
                ctx.step_physics(dt);
                if k >= 70 && !before && ctx.thumped.iter().any(|t| t.0 == end) {
                    // on whatever of them the end of it's nearest
                    let at = ctx.world.body(end).unwrap().position;
                    let gap = |s: usize| crate::human::part(ctx, other, s).map_or(f32::MAX, |(_, b)| b.position.distance(at));
                    thumps.push(((0..16).min_by(|&a, &b| gap(a).total_cmp(&gap(b))).unwrap(), ctx.time - clicked));
                }
                ctx.time += dt;
            }
            let human = &ctx.humans[other];
            // whoever's lying there bruises by lying there: only a cut, or the end of something blunt landing, is the weapon's
            hurt = if !tool.sharp() { thumps } else { human.injuries.iter().filter(|i| i.time >= clicked && i.harm == Harm::Cut).filter_map(|i| Some((human.flesh.template.segment_of_structure(i.structure)?, i.time - clicked))).collect() };
        });
        (hurt, seen)
    }

    /// Fifty clicks at people on the floor and on their knees, lying every way, looked at from every side, from right over them and
    /// from a pace off, with all sorts.
    #[cfg(windows)]
    #[test]
    fn a_click_lands_on_whoever_is_down() {
        const WITH: [(&str, bool); 10] = [("longsword", false), ("machete", false), ("longsword", true), ("kitchen knife", true), ("hand axe", false), ("baseball bat", false), ("kitchen knife", false), ("arming sword", false), ("sledgehammer", false), ("crowbar", false)];
        const PARTS: [usize; 5] = [2, 0, 3, 4, 1];
        let (mut landed, mut where_looked, mut missed) = (0, 0, Vec::new());
        for k in 0..50 {
            let (name, thrust) = WITH[k % 10];
            let lies = [Lies::Back, Lies::Front, Lies::Side, Lies::Curled, Lies::Knees][(k + k / 10) % 5];
            let segment = PARTS[(k * 2 + k / 5) % 5];
            let near = (k + k / 10) % 2 == 0;
            // from right over them there's only room to stand at their sides
            let round = if near { (k / 2 % 2) as f32 * std::f32::consts::PI + (k as f32).sin() * 0.4 } else { k as f32 * 2.4 };
            let (hurt, segment) = swing_at_somebody_down(name, thrust, lies, segment, if near { 0.45 } else { 1.1 }, round);
            let there = hurt.iter().any(|h| h.0 == segment);
            landed += !hurt.is_empty() as usize;
            where_looked += there as usize;
            if hurt.is_empty() {
                missed.push(format!("{name} {lies:?} at {segment} from {}", if near { "over them" } else { "a pace off" }));
            }
        }
        assert!(landed >= 44 && where_looked >= 28, "{landed} of 50 landed, {where_looked} where they were looking: {missed:?}");
    }

    /// Someone walking on is caught up with and cut, and not cut at behind their back.
    #[cfg(windows)]
    #[test]
    fn a_click_lands_on_someone_walking_away() {
        use glengine_physics::Shape;
        for (name, pace, away) in [("longsword", 1.7, 2.1), ("machete", 1.4, 1.8), ("dagger", 1.4, 1.6)] {
            crate::context::tests::with_test_context(|ctx| {
                ctx.clear();
                ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(30.0, 0.5, 30.0))).with_position(Vec3::NEG_Y * 0.5), glengine_render::Material::CONCRETE);
                let mut player = Player::spawn(ctx, Vec3::ZERO, 0.0);
                player.train(ctx);
                let tool = crate::items::HAND_TOOLS.iter().find(|t| t.name == name).unwrap();
                let item = crate::items::spawn_item(ctx, ItemKind::Tool(tool), Vec3::new(0.0, 1.2, -0.5), Quat::IDENTITY);
                player.take(ctx, item);
                let other = ctx.spawn_puppet(crate::Person::new(crate::Build::MAN, 1.75, 4), Vec3::NEG_Z * away, std::f32::consts::PI);
                let dt = 1.0 / 60.0;
                for k in 0..150 {
                    let t = k as f32 * dt;
                    // walking after them at their pace, then a click, and the legs left to see to it
                    if let Some(puppet) = ctx.puppet_mut(other) {
                        puppet.walk = Vec3::NEG_Z * pace;
                    }
                    let intent = Intent { walk: if t < 1.0 { Vec2::Y * (pace / 1.8).min(1.0) } else { Vec2::ZERO }, mouse: Vec2::new(0.0, if t < 0.5 { -0.3 / 30.0 } else { 0.0 }), cut: (1.0..1.02).contains(&t), ..Default::default() };
                    player.update(ctx, intent, dt);
                    ctx.step_physics(dt);
                    ctx.time += dt;
                }
                let cut = ctx.humans.iter().enumerate().any(|(h, human)| h != player.human && human.injuries.iter().any(|i| i.harm == Harm::Cut));
                assert!(cut, "a {name} went round behind someone walking off at {pace} m/s");
            });
        }
    }

    /// Whoever's played steps up to someone a pace too far off, and what they've got in their hands does what it would: out of
    /// reach and too weak to count, all but the swords did nothing at all.
    #[cfg(windows)]
    #[test]
    fn a_click_lands_whatever_theyre_holding() {
        let click = |t: f32| Intent { mouse: Vec2::new(0.0, if t < 0.5 { -0.25 / 30.0 } else { 0.0 }), cut: (1.0..1.02).contains(&t), ..Default::default() };
        for name in ["dagger", "hand axe", "kitchen knife", "mace", "sledgehammer", "crowbar", "baseball bat", "war hammer", "frying pan", "machete", "cricket bat", "garden spade"] {
            let tool = crate::items::HAND_TOOLS.iter().find(|t| t.name == name).unwrap();
            armed_as(true, ItemKind::Tool(tool), 1.4, 2.4, click, |ctx, _, other| {
                assert!(ctx.humans[other].injuries.iter().any(|i| i.time >= 1.0), "a {name} did nothing");
            });
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_mop_gets_blood_off_the_floor_and_only_where_its_rubbed() {
        use glengine_physics::Shape;
        crate::context::tests::with_test_context(|ctx| {
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(20.0, 0.5, 20.0))).with_position(Vec3::NEG_Y * 0.5), glengine_render::Material::CONCRETE);
            let mut player = Player::spawn(ctx, Vec3::ZERO, 0.0);
            player.train(ctx);
            let mop = crate::items::HAND_TOOLS.iter().find(|t| t.name == "mop").unwrap();
            let item = crate::items::spawn_item(ctx, ItemKind::Tool(mop), Vec3::new(0.0, 1.2, -0.5), Quat::IDENTITY);
            player.take(ctx, item);
            let dt = 1.0 / 60.0;
            let mut go_on = |ctx: &mut Context, seconds: f32, rubs: bool, down: f32| {
                for k in 0..(seconds / dt) as usize {
                    if rubs {
                        player.wipe(ctx);
                    }
                    player.update(ctx, Intent { mouse: Vec2::new(0.0, if k < 30 { -down / 30.0 } else { 0.0 }), ..Default::default() }, dt);
                    ctx.step_physics(dt);
                    ctx.time += dt;
                }
            };
            go_on(ctx, 1.0, false, 0.75);
            let spot = ctx.world.raycast_filtered(ctx.camera.position, ctx.camera.forward(), 4.0, |_, b| !b.is_dynamic()).unwrap().point;
            for off in [Vec3::ZERO, Vec3::X * 0.2, Vec3::NEG_Z * 0.25, Vec3::X * 1.5] {
                ctx.gore.splat(spot + off, Vec3::Y, 0.1, Vec3::ZERO);
            }
            go_on(ctx, 1.0, true, 0.0);
            let left: Vec<f32> = ctx.gore.lying().map(|(at, _)| at.distance(spot)).collect();
            assert!(left.len() == 1 && left[0] > 1.4, "marks left {left:?} m from where it was rubbed");
        });
    }

    /// Running flat out at a wall, whoever's played pulls up or bumps it, and is on their feet afterwards.
    #[cfg(windows)]
    #[test]
    fn running_at_a_wall_doesnt_put_them_on_the_floor() {
        use glengine_physics::Shape;
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(30.0, 0.5, 30.0))).with_position(Vec3::NEG_Y * 0.5), glengine_render::Material::CONCRETE);
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(5.0, 1.5, 0.2))).with_position(Vec3::new(0.0, 1.5, -12.0)), glengine_render::Material::BRICK);
            let mut player = Player::spawn(ctx, Vec3::ZERO, 0.0);
            player.train(ctx);
            let dt = 1.0 / 60.0;
            for _ in 0..300 {
                player.update(ctx, Intent { walk: Vec2::Y, run: true, ..Default::default() }, dt);
                ctx.step_physics(dt);
                ctx.time += dt;
            }
            let human = &ctx.humans[player.human];
            let chest = crate::human::part(ctx, player.human, 2).unwrap().1.position;
            assert!(chest.z < -9.0 && chest.y > 1.1, "they're at {chest}");
            assert!(human.injuries.iter().all(|i| i.harm == Harm::Bruised), "it hurt: {:?}", human.injury_report());
        });
    }

    /// How much of the view what they're holding takes up, 0 to 1, going by the box that's round it.
    #[cfg(windows)]
    fn view_taken(ctx: &Context, player: &Player) -> f32 {
        view_taken_by(ctx, &[player.held.and_then(|i| ctx.objects.get(i.object)?.body)])
    }

    /// The same of any bodies.
    #[cfg(windows)]
    fn view_taken_by(ctx: &Context, bodies: &[Option<BodyHandle>]) -> f32 {
        const ACROSS: usize = 48;
        const DOWN: usize = 27;
        let camera = &ctx.camera;
        let (ahead, right) = (camera.forward(), camera.forward().cross(Vec3::Y).normalize());
        let tall = (0.5 * camera.fov_y).tan();
        let seen = (0..ACROSS * DOWN).filter(|k| {
            let (x, y) = ((k % ACROSS) as f32 + 0.5, (k / ACROSS) as f32 + 0.5);
            let (x, y) = (x / ACROSS as f32 * 2.0 - 1.0, 1.0 - y / DOWN as f32 * 2.0);
            let way = (ahead + right * x * tall * 16.0 / 9.0 + right.cross(ahead) * y * tall).normalize();
            ctx.world.raycast_filtered(camera.position + way * camera.near, way, 2.0, |b, _| bodies.contains(&Some(b))).is_some()
        });
        seen.count() as f32 / (ACROSS * DOWN) as f32
    }

    /// Someone trained with `gun` in hand, looking `down` rad down and aiming from 0.9 s on for `seconds`, with somebody `away` m in
    /// front of them if there's anybody. `each` is told how things stand after every step.
    #[cfg(windows)]
    fn aiming(gun: &'static crate::Gun, down: f32, away: Option<f32>, seconds: f32, fires: bool, mut each: impl FnMut(&Context, &Player, f32)) {
        use glengine_physics::Shape;
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(20.0, 0.5, 20.0))).with_position(Vec3::NEG_Y * 0.5), glengine_render::Material::CONCRETE);
            let mut player = Player::spawn(ctx, Vec3::ZERO, 0.0);
            player.train(ctx);
            let item = crate::items::spawn_item(ctx, ItemKind::Gun(gun), Vec3::new(0.0, 1.2, -0.5), Quat::IDENTITY);
            player.take(ctx, item);
            let dt = 1.0 / 60.0;
            for k in 0..((0.9 + seconds) * 60.0) as usize {
                if let Some(away) = away.filter(|_| k == 45) {
                    spawn_human(ctx, Vec3::NEG_Z * away, 0.0, 1.75, 75.0);
                }
                let since = k as f32 * dt - 0.9;
                let trigger = fires && since > 0.4;
                let mouse = Vec2::new(0.0, if k < 30 { -down / 30.0 } else { 0.0 });
                player.update(ctx, Intent { mouse, aim: since > 0.0, trigger, pulled: trigger && k % 20 == 0, ..Default::default() }, dt);
                ctx.step_physics(dt);
                ctx.time += dt;
                each(ctx, &player, since);
            }
        });
    }

    /// Pressed up against somebody whose head's where their eyes would be, they look at them from outside.
    #[cfg(windows)]
    #[test]
    fn nobody_looks_out_of_anybody_elses_head() {
        use glengine_physics::Shape;
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(20.0, 0.5, 20.0))).with_position(Vec3::NEG_Y * 0.5), glengine_render::Material::CONCRETE);
            let player = Player::spawn(ctx, Vec3::ZERO, 0.0);
            let other = human::spawn_human(ctx, Vec3::X * 2.0, 0.0, 1.75, 75.0);
            ctx.step_physics(1.0 / 60.0);
            let eyes = player.eye_position(ctx).unwrap();
            let head = ctx.objects.get(ctx.humans[other].parts[HEAD]).unwrap().body.unwrap();
            for off in [Vec3::ZERO, Vec3::NEG_Y * 0.08, Vec3::new(0.03, -0.05, -0.1)] {
                ctx.world.body_mut(head).unwrap().position = eyes + off;
                ctx.world.refresh_rays();
                let now = player.eye_position(ctx).unwrap();
                let clear = ctx.world.clear_of(now, 0.095, |body, _| body == head);
                assert!(clear.distance(now) < 1e-3, "their head {off} from the eyes, they're {:.3} m in it", clear.distance(now));
                assert!(now.distance(eyes) < 0.3, "the eyes went {:.2} m", now.distance(eyes));
            }
        });
    }

    /// Running after somebody and looking down at them with something in one hand, the other isn't swung across the view.
    #[cfg(windows)]
    #[test]
    fn a_free_arm_keeps_out_of_the_way() {
        use glengine_physics::Shape;
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(60.0, 0.5, 60.0))).with_position(Vec3::NEG_Y * 0.5), glengine_render::Material::CONCRETE);
            let mut player = Player::spawn(ctx, Vec3::ZERO, 0.0);
            player.train(ctx);
            let machete = crate::items::HAND_TOOLS.iter().find(|t| t.name == "machete").unwrap();
            let item = crate::items::spawn_item(ctx, ItemKind::Tool(machete), Vec3::new(0.0, 1.2, -0.5), Quat::IDENTITY);
            player.take(ctx, item);
            let (dt, mut across) = (1.0 / 60.0, 0);
            for k in 0..300 {
                let mouse = Vec2::new(0.0, if k < 30 { -1.1 / 30.0 } else { 0.0 });
                player.update(ctx, Intent { mouse, walk: Vec2::Y, run: true, cut: k > 150 && k % 40 == 0, ..Default::default() }, dt);
                ctx.step_physics(dt);
                ctx.time += dt;
                let part = |segment| player.body(ctx, segment).and_then(|(piece, _)| ctx.objects.get(ctx.humans[player.human].flesh.pieces[piece].object)?.body);
                across += (k >= 100 && view_taken_by(ctx, &[part(7), part(8), part(9)]) > 0.03) as u32;
            }
            assert!(across < 50, "their left arm was across the view in {across} of 200 frames");
        });
    }

    /// Looking down past something too near for the length of a rifle: at the foot of a wall it's kept in their hands, and raised over
    /// what's only chest high it isn't held across the view by their left arm.
    #[cfg(windows)]
    #[test]
    fn a_rifle_with_no_room_is_neither_lost_nor_in_the_way() {
        use glengine_physics::Shape;
        let gun = crate::GUNS.iter().find(|g| g.name == "5.56 rifle").unwrap();
        for (wall, half, at) in [(true, Vec3::new(1.0, 1.2, 0.2), Vec3::new(0.0, 1.2, -0.75)), (false, Vec3::new(0.6, 0.65, 0.4), Vec3::new(0.0, 0.65, -0.95))] {
            for aim in [false, true] {
                crate::context::tests::with_test_context(|ctx| {
                    ctx.clear();
                    ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(20.0, 0.5, 20.0))).with_position(Vec3::NEG_Y * 0.5), glengine_render::Material::CONCRETE);
                    ctx.spawn(Body::new_static(Shape::cuboid(half)).with_position(at), glengine_render::Material::CONCRETE);
                    let mut player = Player::spawn(ctx, Vec3::ZERO, 0.0);
                    player.train(ctx);
                    let item = crate::items::spawn_item(ctx, ItemKind::Gun(gun), Vec3::new(0.0, 1.4, -0.3), Quat::IDENTITY);
                    player.take(ctx, item);
                    let dt = 1.0 / 60.0;
                    for k in 0..180 {
                        player.update(ctx, Intent { mouse: Vec2::new(0.0, if k < 30 { -0.9 / 30.0 } else { 0.0 }), aim: aim && k > 60, ..Default::default() }, dt);
                        ctx.step_physics(dt);
                        ctx.time += dt;
                    }
                    assert!(player.held.is_some(), "they lost it, aiming {aim}, at a wall {wall}");
                    let forearm = player.body(ctx, 8).unwrap().1.position - ctx.camera.position;
                    let right = player.look().cross(Vec3::Y).normalize();
                    assert!(wall || forearm.dot(right) < -0.25, "aiming {aim}, their left forearm's {:.2} m to the right of the middle of the view", forearm.dot(right));
                });
            }
        }
    }

    /// A bullet that's held up on its way and still there when they've stepped forward into it isn't their death.
    #[cfg(windows)]
    #[test]
    fn nobody_shoots_themselves() {
        let gun = crate::GUNS.iter().find(|g| g.name == "5.56 rifle").unwrap();
        for theirs in [true, false] {
            crate::context::tests::with_test_context(|ctx| {
                let player = Player::spawn(ctx, Vec3::ZERO, 0.0);
                let head = player.body(ctx, HEAD).unwrap().1.position;
                ctx.pull_trigger_from(gun, head + Vec3::Z * 0.4, Vec3::NEG_Z, Vec3::ZERO, theirs.then_some(player.human));
                ctx.step_bullets(1.0 / 60.0);
                let shot = ctx.humans[player.human].injuries.iter().any(|i| i.harm == Harm::Shot);
                assert_eq!(shot, !theirs, "it's their own shot: {theirs}");
            });
        }
    }

    /// Aimed, a gun points where they're looking. Its stock was held to them before it was up, which tipped it 20 degrees over
    /// whatever they shot at, and a pistol was too near the eye for the wrist to level it.
    #[cfg(windows)]
    #[test]
    fn a_gun_points_where_they_look_when_they_aim() {
        for gun in &crate::ballistics::GUNS {
            for down in [0.0, 0.3] {
                aiming(gun, down, None, 1.0, false, |ctx, player, since| {
                    let body = ctx.world.body(ctx.objects.get(player.held.unwrap().object).unwrap().body.unwrap()).unwrap();
                    let off = (body.rotation * Vec3::Z).angle_between(player.look()).to_degrees();
                    assert!(since < 0.95 || off < 7.0, "looking {down} rad down, a {} points {off:.0} degrees off", gun.name);
                });
            }
        }
    }

    /// With no room for the barrel, a gun's drawn in under the arm and not dipped with its stock across their eyes.
    #[cfg(windows)]
    #[test]
    fn a_gun_doesnt_fill_the_view_with_someone_close() {
        for name in ["5.56 rifle", "pump shotgun, buckshot", "7.62x39 rifle"] {
            let gun = crate::GUNS.iter().find(|g| g.name == name).unwrap();
            for away in [0.6, 0.75, 0.9, 1.1] {
                aiming(gun, 0.3, Some(away), 1.0, true, |ctx, player, since| {
                    let taken = if since > 0.3 { view_taken(ctx, player) } else { 0.0 };
                    assert!(taken < 0.15, "a {name} takes up {taken:.2} of the view {since:.2} s into aiming at somebody {away} m off");
                });
            }
        }
    }

    /// Someone nearer than the end of the barrel is shot, not shot past.
    #[cfg(windows)]
    #[test]
    fn a_rifle_at_arms_length_hits_whoever_they_look_at() {
        let gun = crate::GUNS.iter().find(|g| g.name == "5.56 rifle").unwrap();
        let fire = |t: f32| Intent { mouse: Vec2::new(0.0, if t < 0.5 { -0.3 / 30.0 } else { 0.0 }), pulled: (1.0..1.02).contains(&t), trigger: (1.0..1.02).contains(&t), ..Default::default() };
        armed_as(true, ItemKind::Gun(gun), 0.75, 1.6, fire, |ctx, _, other| {
            assert!(ctx.humans[other].injuries.iter().any(|i| i.harm == Harm::Shot), "{:?}", ctx.humans[other].injury_report());
        });
    }

    #[cfg(windows)]
    #[test]
    fn a_gun_points_where_they_look_without_aiming() {
        for gun in &crate::ballistics::GUNS {
            armed(ItemKind::Gun(gun), 6.0, 1.5, |_| Intent::default(), |ctx, player, _| {
                let item = player.held.unwrap();
                let body = ctx.world.body(ctx.objects.get(item.object).unwrap().body.unwrap()).unwrap();
                let muzzle = body.to_world(item.tip);
                let way = player.squeezed(ctx, muzzle, body.rotation * Vec3::Z);
                let off = way.angle_between(player.mark.unwrap() - muzzle);
                assert!(off < 0.025, "{} points {off:.3} rad off", gun.name);
            });
        }
    }

    #[cfg(windows)]
    #[test]
    fn complex_mouse_swing_moves_the_arm() {
        use glengine_physics::Shape;
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(20.0, 0.5, 20.0))).with_position(Vec3::NEG_Y * 0.5), glengine_render::Material::CONCRETE);
            let mut player = Player::spawn(ctx, Vec3::ZERO, 0.0);
            let sword = crate::items::spawn_item(ctx, ItemKind::Tool(&crate::items::HAND_TOOLS[1]), Vec3::new(0.0, 1.2, -0.5), Quat::IDENTITY);
            player.take(ctx, sword);
            player.set_slashing(Slashing::Complex);
            let dt = 1.0 / 60.0;
            player.update_body(ctx, Intent::default(), dt);
            let rest = ctx.humans[player.human].arms[1].unwrap();
            player.update_body(ctx, Intent { mouse: Vec2::new(0.45, 0.25), swing: true, ..Default::default() }, dt);
            let moved = ctx.humans[player.human].arms[1].unwrap();
            assert_eq!(player.swing, Vec2::new(0.45, 0.25));
            assert!(player.yaw.abs() < 1e-6 && player.pitch.abs() < 1e-6, "the old swing input turned the view");
            assert!(rest.into_iter().zip(moved).any(|(before, after)| before.dot(after).abs() < 0.9999), "the old swing input did not move the arm");
        });
    }

    #[cfg(windows)]
    #[test]
    fn switching_slashing_keeps_the_weapon_held() {
        use glengine_physics::Shape;
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(20.0, 0.5, 20.0))).with_position(Vec3::NEG_Y * 0.5), glengine_render::Material::CONCRETE);
            let mut player = Player::spawn(ctx, Vec3::ZERO, 0.0);
            let sword = crate::items::spawn_item(ctx, ItemKind::Tool(&crate::items::HAND_TOOLS[1]), Vec3::new(0.0, 1.2, -0.5), Quat::IDENTITY);
            let object = sword.object;
            player.take(ctx, sword);
            let dt = 1.0 / 60.0;
            player.set_slashing(Slashing::Complex);
            for _ in 0..20 {
                player.update(ctx, Intent { mouse: Vec2::new(0.02, -0.01), swing: true, ..Default::default() }, dt);
                ctx.step_physics(dt);
                ctx.time += dt;
            }
            player.set_slashing(Slashing::Simple);
            player.update(ctx, Intent { cut: true, ..Default::default() }, dt);
            ctx.step_physics(dt);
            ctx.time += dt;
            player.set_slashing(Slashing::Complex);
            for _ in 0..20 {
                player.update(ctx, Intent { mouse: Vec2::new(-0.02, 0.01), swing: true, ..Default::default() }, dt);
                ctx.step_physics(dt);
                ctx.time += dt;
            }
            assert_eq!(player.held.map(|item| item.object), Some(object));
            assert!(human::holding(ctx, player.human, 1));
            assert!(ctx.humans[player.human].arms[1].is_some());
            assert_eq!(player.slashing, Slashing::Complex);
        });
    }

    #[test]
    fn pointing_puts_the_edge_where_it_should() {
        let q = pointing(Vec3::Z, Vec3::new(1.0, -1.0, 0.3).normalize());
        assert!((q * Vec3::Z).distance(Vec3::Z) < 1e-5);
        assert!((q * Vec3::NEG_Y).dot(Vec3::new(1.0, -1.0, 0.0).normalize()) > 0.999);
    }

    #[cfg(windows)]
    #[test]
    fn jump_lifts_player_off_the_ground() {
        use glengine_physics::Shape;
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(20.0, 0.5, 20.0))).with_position(Vec3::NEG_Y * 0.5), glengine_render::Material::CONCRETE);
            let mut player = Player::spawn(ctx, Vec3::ZERO, 0.0);
            assert_eq!(player.first_person_human(), player.human);
            let dt = 1.0 / 60.0;
            for _ in 0..10 {
                player.update(ctx, Intent::default(), dt);
                ctx.step_physics(dt);
                ctx.time += dt;
            }
            let start_y = player.body(ctx, 0).unwrap().1.position.y;
            player.jump(ctx);
            let mut peak_y = start_y;
            for _ in 0..25 {
                player.update(ctx, Intent::default(), dt);
                ctx.step_physics(dt);
                ctx.time += dt;
                peak_y = peak_y.max(player.body(ctx, 0).unwrap().1.position.y);
            }
            assert!(peak_y > start_y + 0.3, "expected jump rise: start={start_y:.2}, peak={peak_y:.2}");
        });
    }

    /// A rotary gun with its trigger held for two seconds: nothing for the first 0.26 s while the barrels come up to a third of
    /// their speed, then a rate that rises with them to 50 a second at 0.8 s.
    #[test]
    fn a_minigun_spins_up_before_it_fires_and_then_fires_fifty_rounds_a_second() {
        use glengine_physics::Shape;
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(20.0, 0.5, 20.0))).with_position(Vec3::NEG_Y * 0.5), glengine_render::Material::CONCRETE);
            let mut player = Player::spawn(ctx, Vec3::ZERO, 0.0);
            crate::human::dress(ctx, player.human, &[crate::cloth::SHIRT, crate::cloth::TROUSERS, crate::cloth::SHOES]);
            let gun = crate::tools::GADGETS.iter().find(|g| g.name == "minigun").unwrap();
            let item = crate::items::spawn_item(ctx, ItemKind::Gun(gun), Vec3::new(0.0, 1.2, -0.5), Quat::IDENTITY);
            player.take(ctx, item);
            player.rounds = gun.magazine;
            let dt = 1.0 / 60.0;
            for _ in 0..30 {
                player.update(ctx, Intent::default(), dt);
                ctx.time += dt;
                ctx.step_physics(dt);
            }
            let mut used = Vec::new();
            for _ in 0..120 {
                player.update(ctx, Intent { trigger: true, pulled: false, aim: true, ..Default::default() }, dt);
                ctx.time += dt;
                ctx.step_physics(dt);
                used.push(gun.magazine - player.rounds);
            }
            assert_eq!(used[14], 0, "it fired within a quarter of a second");
            let last_second = used[119] - used[59];
            assert!((44..=56).contains(&last_second), "{last_second} rounds in the last second; spin {:.2}, {used:?}", player.spin);
        });
    }

    /// 40 kg of it held up and aimed for five seconds, and then the same with the trigger held down: they're on their feet
    /// at the end and it hasn't hurt them, whichever way their first sway went.
    #[test]
    fn whoevers_played_can_aim_a_minigun_and_fire_it_without_going_over() {
        crate::context::tests::with_test_context(|ctx| {
            for (seed, fires) in [(0, true), (6, false), (22, true), (22, false)] {
                ctx.clear();
                ctx.seed = seed * 7919 + 1;
                ctx.spawn(Body::new_static(glengine_physics::Shape::cuboid(Vec3::new(20.0, 0.5, 20.0))).with_position(Vec3::NEG_Y * 0.5), glengine_render::Material::CONCRETE);
                let mut player = Player::spawn(ctx, Vec3::ZERO, 0.0);
                crate::human::dress(ctx, player.human, &[crate::cloth::SHIRT, crate::cloth::TROUSERS, crate::cloth::SHOES]);
                let gun = crate::tools::GADGETS.iter().find(|g| g.name == "minigun").unwrap();
                let item = crate::items::spawn_item(ctx, ItemKind::Gun(gun), Vec3::new(0.0, 1.2, -0.5), Quat::IDENTITY);
                player.take(ctx, item);
                player.rounds = gun.magazine;
                let dt = 1.0 / 60.0;
                for k in 0..330 {
                    let up = k >= 30;
                    player.update(ctx, Intent { trigger: up && fires, aim: up, ..Default::default() }, dt);
                    ctx.time += dt;
                    ctx.step_physics(dt);
                }
                let human = &ctx.humans[player.human];
                let head = player.eye_position(ctx).map_or(0.0, |eyes| eyes.y);
                assert!(human.mind.stance == Stance::Up && head > 1.35, "seed {seed}, firing {fires}: they went over, eyes at {head:.2} m");
                assert!(player.held.is_some(), "seed {seed}, firing {fires}: they dropped it");
                assert!(human.injuries.is_empty(), "seed {seed}, firing {fires}: it hurt them {} times", human.injuries.len());
                assert_eq!(fires, player.rounds < 80, "seed {seed}: {} rounds left", player.rounds);
            }
        });
    }

}
