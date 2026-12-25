//! Gadgets for moving and joining things: the grab beam and the joiner. Both are held like a pistol and point at
//! what's in the middle of the view. What they do to a body is done with real forces and joints, so a held crate
//! still has its weight and a person held by the wrist still hangs from it.

use crate::ballistics::{Action, Gun, Substance, R762X51, R9MM};
use crate::context::{Context, ObjectId};
use crate::flesh;
use crate::items::Item;
use crate::ItemKind;
use glam::{Quat, Vec3, Vec4};
use glengine_physics::{BodyHandle, HashSet, JointDesc, JointHandle, Rng};
use glengine_render::{Particle, PointLight};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKind {
    Beam,
    Joiner,
    Saw,
    Extinguisher,
    Launcher,
    Grenade,
    Charge,
    Firebomb,
}

const fn gadget(name: &'static str, kind: ToolKind) -> Gun {
    // never fired: `magazine` 0 keeps the trigger code away from it, and the round is only there to fill the field
    Gun { name, round: &R9MM, mass: 0.9, length: 0.24, grip_to_muzzle: 0.2, action: Action::Tool(kind), magazine: 0, barrel: 0.0, stray: 0.0, stocked: false }
}

/// Weights are a held emitter's, about a kilogram; the rest of what they do is in the numbers below. The saw is held
/// as a long gun is, its front handle where a long gun's left hand goes (0.48 of the way to the muzzle, 36 cm from the
/// rear handle), with the bar's tip 76 cm from the rear handle; it weighs 5 kg with its bar and chain.
pub static GADGETS: [Gun; 9] = [
    gadget("grab beam", ToolKind::Beam),
    gadget("joiner", ToolKind::Joiner),
    // 6 kg with its charge, a can 13 cm across held by its carry handle, its hose stiff out ahead of it
    Gun { name: "fire extinguisher", round: &R9MM, mass: 6.0, length: 0.5, grip_to_muzzle: 0.42, action: Action::Tool(ToolKind::Extinguisher), magazine: 0, barrel: 0.0, stray: 0.0, stocked: true },
    // an RPG-7 launcher is 6.3 kg and its rocket 2.2: 8.5 loaded, 95 cm of tube with the grip 35 cm from the back of it
    Gun { name: "rocket launcher", round: &R9MM, mass: 8.5, length: 1.2, grip_to_muzzle: 0.75, action: Action::Tool(ToolKind::Launcher), magazine: 0, barrel: 0.0, stray: 0.0, stocked: true },
    // an M67: 400 g and 6.3 cm across
    Gun { name: "hand grenade", round: &R9MM, mass: 0.4, length: 0.09, grip_to_muzzle: 0.05, action: Action::Tool(ToolKind::Grenade), magazine: 0, barrel: 0.0, stray: 0.0, stocked: false },
    // a 750 mL wine bottle with 0.75 L of petrol in it: 0.55 kg of petrol and half a kilogram of glass
    Gun { name: "petrol bomb", round: &R9MM, mass: 1.05, length: 0.3, grip_to_muzzle: 0.2, action: Action::Tool(ToolKind::Firebomb), magazine: 0, barrel: 0.0, stray: 0.0, stocked: false },
    // a 0.57 kg M112 block, and the remote for the ones that have been stuck on
    Gun { name: "plastic explosive", round: &R9MM, mass: 0.6, length: 0.3, grip_to_muzzle: 0.17, action: Action::Tool(ToolKind::Charge), magazine: 0, barrel: 0.0, stray: 0.0, stocked: false },
    // not among the `GUNS`, which every one of them points where it's looked at by an arm with no help: this hangs from a harness.
    // An M134: 3,000 rounds a minute after about 0.8 s of spinning up, 18 kg of gun and motor, with the battery and the 300 rounds (8 kg) on the same frame, 40 kg in all
    Gun { name: "minigun", round: &R762X51, mass: 40.0, length: 0.95, grip_to_muzzle: 0.75, action: Action::Spooled(3000.0, 0.8), magazine: 300, barrel: 1.0, stray: 0.003, stocked: true },
    Gun { name: "chainsaw", round: &R9MM, mass: 5.0, length: 0.84, grip_to_muzzle: 0.76, action: Action::Tool(ToolKind::Saw), magazine: 0, barrel: 0.0, stray: 0.0, stocked: true },
];

/// The most the beam can pull with, N. A 1.2 t car weighs 11.8 kN, so this lifts it with a quarter to spare; the
/// suggested 6 kN could not have. A figure chosen for the game, not measured.
const LIFT: f32 = 15_000.0;
/// How far the beam reaches, m, and the nearest it will bring something to the holder.
const REACH: f32 = 40.0;
const NEAREST: f32 = 1.3;
/// What the wheel moves the held thing by, m a notch.
const NOTCH: f32 = 0.6;
/// The beam closes on its mark at this many times the gap a second, at most this fast, m/s, and takes up the
/// difference in speed at this rate a second, at most this hard, m/s². With these the held thing settles with
/// about 0.8 of critical damping: a spring of 70/s² and a damper of 14/s.
const CLOSE: f32 = 5.0;
const FASTEST: f32 = 14.0;
const FOLLOW: f32 = 14.0;
const HARDEST: f32 = 45.0;
/// How quickly the swing of what's held dies away, a second: about critical for a crate hanging from a corner.
const SETTLE: f32 = 4.0;
/// A held thing launched with R leaves with at most this speed, m/s, or whatever this much impulse, N·s, gives it.
const LAUNCH_SPEED: f32 = 40.0;
const LAUNCH_IMPULSE: f32 = 3_000.0;
/// The saw. It delivers 2 kW at the chain, which runs at 20 m/s (a 3/8 inch chain on a 40 cm bar at full throttle), and
/// about half of that gets to the cut, the rest going in the clutch and the chain's friction: 1 kW and a pull of 50 N on
/// the work. What a cut takes is the volume taken out times what each cubic meter costs: a kerf of 7 mm, and 20 MJ/m³
/// for softwood (chainsaw tests put it at 15 to 30), which makes a 10 cm beam a second and a half. The tissue costs
/// are those the blades use (`flesh::cut_work`, J/m²), which fit the kerf for flesh and run about a third of what
/// sawing bone really costs, so the energy a step gives the cut is cut by a half again to leave the bone slower and
/// the flesh as it was. A step's reach, m, how wide a swath of edge is cut at a time, m, and the shake of the
/// handles, m/s² (hand-arm vibration at a running chainsaw's handle is some 5 to 15). Estimates but the 2 kW and 20 m/s.
const SAW_POWER: f32 = 2000.0;
const SAW_CHAIN: f32 = 20.0;
const SAW_EFFICIENCY: f32 = 0.5;
const SAW_KERF: f32 = 0.007;
const SAW_FLESH_FIT: f32 = 1.5;
const SAW_REACH: f32 = 0.02;
const SAW_SWATH: f32 = 0.1;
const SAW_SHAKE: f32 = 10.0;
/// The momentum the chain's bite carries into a cut, N·s: enough that no bone stops it.
const SAW_FORCE: f32 = 1_000.0;
/// What sawing costs a cubic meter of, J, for what it can saw, and which of them it saws at all. Estimates.
fn saw_cost(substance: Substance) -> Option<f32> {
    match substance {
        Substance::Wood => Some(2.0e7),
        Substance::Plastic => Some(3.0e7),
        Substance::Rubber => Some(1.0e7),
        Substance::Plaster => Some(5.0e6),
        Substance::Soft => Some(1.0e6),
        _ => None,
    }
}
/// How many things can be frozen at once.
const MOST_FROZEN: usize = 16;
/// Two things are welded only if they touch or nearly do: the gap the bead can bridge, m.
const WELDABLE: f32 = 0.5;
/// What a weld holds against before it tears: a 100 mm run of 6 mm fillet at about 150 MPa of shear is 63 kN, and
/// the twisting it takes is that force at the 5 cm either side of the bead. Estimates.
const WELD_FORCE: f32 = 60_000.0;
const WELD_TORQUE: f32 = 3_000.0;
/// A rope is cut to this much longer than the gap it joins, and snaps at this tension, N: 20 mm polypropylene rope
/// breaks at about 30 kN new and rather less with a knot in it. How hard it takes up slack: it closes a stretch at
/// this share of it a step, at most this fast, m/s.
const SLACK: f32 = 1.08;
const ROPE_STRENGTH: f32 = 20_000.0;
const TAKE_UP: f32 = 0.25;
const TAKE_UP_FASTEST: f32 = 2.0;

/// What the one playing is doing with the mouse and keys this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct ToolInput {
    pub primary: bool,
    pub primary_pressed: bool,
    pub secondary_pressed: bool,
    pub reload_pressed: bool,
    /// Wheel notches, positive to push away.
    pub wheel: f32,
    /// How fast the view's turning, rad/s: what a grenade is thrown with.
    pub flick: f32,
}

#[derive(Clone, Copy, Debug)]
struct Grab {
    body: BodyHandle,
    /// Where it's gripped, in its own space.
    local: Vec3,
    distance: f32,
}

/// Held where it is by the beam until thawed.
#[derive(Clone, Copy, Debug)]
struct Frozen {
    body: BodyHandle,
    local: Vec3,
    at: Vec3,
    turn: Quat,
}

/// The first thing the joiner has been shown, and whether it's to be roped or welded to the next.
#[derive(Clone, Copy, Debug)]
struct Pick {
    body: BodyHandle,
    local: Vec3,
    rope: bool,
}

#[derive(Clone, Copy, Debug)]
struct Rope {
    a: BodyHandle,
    local_a: Vec3,
    b: BodyHandle,
    local_b: Vec3,
    length: f32,
}

/// What the joiner has made, in order, so the last can be taken back.
#[derive(Clone, Copy, Debug)]
enum Link {
    Weld(JointHandle),
    Rope(Rope),
}

#[derive(Default)]
pub struct Tools {
    grab: Option<Grab>,
    frozen: Vec<Frozen>,
    /// Where the held thing's being taken, which the camera sets each frame and the physics step pulls it to.
    target: Vec3,
    pick: Option<Pick>,
    links: Vec<Link>,
    /// Where the gadget in hand points from this frame, if one is.
    muzzle: Option<Vec3>,
    /// The saw that's running this frame and who holds it, and where it has cut to.
    saw: Option<(Item, usize)>,
    kerf: Option<Kerf>,
    /// Which gadget's in hand, for what the HUD says.
    held: Option<ToolKind>,
    /// The extinguisher that's spraying this frame and who holds it, and how much each has sprayed, kg.
    pub(crate) spray: Option<(Item, usize)>,
    pub(crate) sprayed: Vec<(ObjectId, f32)>,
    /// What's left in the one in hand, kg.
    left: Option<f32>,
    pub(crate) puffs: crate::puffs::Puffs,
    pub(crate) heavy: crate::heavy::Heavy,
    pub(crate) fire: crate::fire::Fire,
    /// The gadget in hand, for what it says on the HUD.
    hint: String,
}

/// A saw cut under way: in the body it's in, where it began and which way it goes, in that body's space, and how far
/// along that it has got. For wood, how thick the piece is that way.
#[derive(Clone, Copy, Debug)]
struct Kerf {
    body: BodyHandle,
    local: Vec3,
    way: Vec3,
    front: f32,
    thick: f32,
    /// Steps in a row in which there was nothing left to cut ahead of it.
    idle: u32,
}

impl Tools {
    pub fn clear(&mut self) {
        *self = Tools::default();
    }

    pub fn holding(&self) -> bool {
        self.grab.is_some()
    }

    pub fn frozen(&self) -> usize {
        self.frozen.len()
    }

    /// What the HUD says beside the gadget's name.
    pub fn status(&self) -> String {
        if matches!(self.held, Some(ToolKind::Launcher | ToolKind::Grenade | ToolKind::Charge | ToolKind::Firebomb)) {
            return self.hint.clone();
        }
        if let (Some(ToolKind::Extinguisher), Some(left)) = (self.held, self.left) {
            return format!("hold LMB to spray, {left:.1} kg of powder left");
        }
        if self.held == Some(ToolKind::Saw) {
            return "hold LMB to run it, lean it on what it's to cut".into();
        }
        if self.muzzle.is_some_and(|_| self.pick.is_some()) {
            return "second thing to join to it (LMB weld, RMB rope), R to cancel".into();
        }
        let hint = match (self.grab.is_some(), self.pick.is_some() || !self.links.is_empty()) {
            (true, _) => "LMB hold, wheel nearer or further, RMB freeze, R throw",
            (_, true) => "LMB or RMB: pick a thing to join, R: take back the last",
            _ => "LMB grab, RMB thaw  /  LMB weld, RMB rope",
        };
        match (self.frozen.len(), self.links.len()) {
            (0, 0) => hint.into(),
            (f, l) => format!("{hint}  ({f} frozen, {l} joined)"),
        }
    }

    /// How many pools of petrol are burning, and how many people are alight.
    pub fn fires(&self) -> (usize, usize) {
        (self.fire.pools_burning(), self.fire.alight_now())
    }

    pub fn puff_count(&self) -> usize {
        self.puffs.list.len()
    }

    pub fn links(&self) -> usize {
        self.links.len()
    }
}

/// What a person is holding that's worked with the mouse.
pub fn gadget_of(item: Option<Item>) -> Option<ToolKind> {
    match item?.kind {
        ItemKind::Gun(Gun { action: Action::Tool(kind), .. }) => Some(*kind),
        _ => None,
    }
}

/// One frame of whoever has `held`: starts, steers and ends what the gadget does, and draws it.
pub(crate) fn work(ctx: &mut Context, human: usize, held: Option<Item>, input: ToolInput) {
    let kind = gadget_of(held);
    if kind != Some(ToolKind::Beam) {
        ctx.tools.grab = None;
    }
    if kind != Some(ToolKind::Joiner) {
        ctx.tools.pick = None;
    }
    ctx.tools.muzzle = None;
    ctx.tools.saw = None;
    ctx.tools.spray = None;
    ctx.tools.held = kind;
    let (Some(kind), Some(item)) = (kind, held) else { return };
    let Some(muzzle) = ctx.objects.get(item.object).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).map(|b| b.to_world(item.tip)) else { return };
    // the holder and the gadget aren't things to pick up
    let mine: Vec<ObjectId> = ctx.humans[human].parts.iter().copied().chain([item.object]).chain(item.end).collect();
    ctx.tools.muzzle = Some(muzzle);
    match kind {
        ToolKind::Beam => beam(ctx, &mine, input),
        ToolKind::Joiner => joiner(ctx, &mine, input),
        ToolKind::Saw => ctx.tools.saw = input.primary.then_some((item, human)),
        ToolKind::Launcher | ToolKind::Grenade | ToolKind::Charge => {
            crate::heavy::work(ctx, kind, item, &mine, input);
            ctx.tools.hint = crate::heavy::status(ctx, item);
        }
        ToolKind::Firebomb => {
            crate::fire::work(ctx, item, input);
            ctx.tools.hint = crate::fire::status(ctx, item);
        }
        ToolKind::Extinguisher => {
            ctx.tools.left = Some(crate::weapons::powder_left(ctx, item));
            ctx.tools.spray = input.primary.then_some((item, human));
        }
    }
}

fn beam(ctx: &mut Context, mine: &[ObjectId], input: ToolInput) {
    let (eye, look) = (ctx.camera.position, ctx.camera.forward());
    if let Some(grab) = ctx.tools.grab {
        let live = ctx.world.body(grab.body).is_some_and(|b| b.is_dynamic());
        if !input.primary || !live {
            ctx.tools.grab = None;
        } else if input.reload_pressed {
            launch(ctx, grab.body, look);
            ctx.tools.grab = None;
        } else if input.secondary_pressed {
            freeze(ctx, grab);
            ctx.tools.grab = None;
        } else {
            let distance = (grab.distance + input.wheel * NOTCH).clamp(NEAREST, REACH);
            ctx.tools.grab = Some(Grab { distance, ..grab });
            ctx.tools.target = eye + look * distance;
        }
    } else if input.primary_pressed || input.secondary_pressed {
        let hit = ctx.world.raycast_filtered(eye, look, REACH, |body, b| b.is_dynamic() && !ctx.object_of(body).is_some_and(|id| mine.contains(&id)));
        if let Some(hit) = hit {
            let pinned = ctx.tools.frozen.iter().position(|f| f.body == hit.body);
            if let Some(i) = pinned {
                ctx.tools.frozen.swap_remove(i);
            }
            if input.primary_pressed {
                let local = ctx.world.body(hit.body).map_or(Vec3::ZERO, |b| b.to_local(hit.point));
                ctx.tools.grab = Some(Grab { body: hit.body, local, distance: hit.distance.clamp(NEAREST, REACH) });
                ctx.tools.target = eye + look * hit.distance.clamp(NEAREST, REACH);
            }
        }
    }
}

/// Click two things to weld them, or right click two for a rope. R takes back the pick, or the last thing made.
fn joiner(ctx: &mut Context, mine: &[ObjectId], input: ToolInput) {
    if input.reload_pressed {
        if ctx.tools.pick.take().is_none() {
            match ctx.tools.links.pop() {
                Some(Link::Weld(joint)) => {
                    ctx.world.remove_joint(joint);
                }
                Some(Link::Rope(_)) | None => {}
            }
        }
        return;
    }
    if !(input.primary_pressed || input.secondary_pressed) {
        return;
    }
    let (eye, look) = (ctx.camera.position, ctx.camera.forward());
    let Some(hit) = ctx.world.raycast_filtered(eye, look, REACH, |body, _| !ctx.object_of(body).is_some_and(|id| mine.contains(&id))) else { return };
    let Some(local) = ctx.world.body(hit.body).map(|b| b.to_local(hit.point)) else { return };
    let rope = input.secondary_pressed;
    let next = Pick { body: hit.body, local, rope };
    match ctx.tools.pick {
        Some(first) if first.rope == rope && first.body != hit.body => {
            ctx.tools.pick = None;
            if rope { tie(ctx, first, next) } else { weld(ctx, first, next) }
        }
        // the same thing again, or the other kind of join, starts over from here
        _ => ctx.tools.pick = Some(next),
    }
}

fn place(ctx: &Context, pick: Pick) -> Option<Vec3> {
    ctx.world.body(pick.body).map(|b| b.to_world(pick.local))
}

/// Welds two bodies as they lie, if the places picked are no more than a bead's width apart and one can move.
fn weld(ctx: &mut Context, first: Pick, second: Pick) {
    let (Some(a), Some(b)) = (place(ctx, first), place(ctx, second)) else { return };
    let movable = [first.body, second.body].iter().any(|&h| ctx.world.body(h).is_some_and(|b| b.is_dynamic()));
    if a.distance(b) > WELDABLE || !movable {
        return;
    }
    for handle in [first.body, second.body] {
        if let Some(body) = ctx.world.body_mut(handle) {
            body.wake();
        }
    }
    let desc = JointDesc::weld((a + b) * 0.5).breakable(WELD_FORCE).breakable_torque(WELD_TORQUE);
    if let Some(joint) = ctx.world.add_joint(first.body, second.body, desc) {
        ctx.tools.links.push(Link::Weld(joint));
    }
}

/// A rope a little longer than the gap between the places picked.
fn tie(ctx: &mut Context, first: Pick, second: Pick) {
    let (Some(a), Some(b)) = (place(ctx, first), place(ctx, second)) else { return };
    let rope = Rope { a: first.body, local_a: first.local, b: second.body, local_b: second.local, length: a.distance(b) * SLACK + 0.05 };
    ctx.tools.links.push(Link::Rope(rope));
}

/// Pins what's held where it is, if there's room to.
fn freeze(ctx: &mut Context, grab: Grab) {
    let Some(b) = ctx.world.body(grab.body) else { return };
    let pin = Frozen { body: grab.body, local: grab.local, at: b.to_world(grab.local), turn: b.rotation };
    if ctx.tools.frozen.len() >= MOST_FROZEN {
        ctx.tools.frozen.remove(0);
    }
    ctx.tools.frozen.push(pin);
}

/// Everything joined to `start` that moves, through joints, and how much it weighs together: what the beam is really
/// pulling on when it takes hold of a hand. A body in a rigid group comes with the group.
fn carried(ctx: &Context, start: BodyHandle) -> (Vec<BodyHandle>, f32) {
    let mut seen: HashSet<BodyHandle> = HashSet::default();
    let mut order = vec![start];
    seen.insert(start);
    let mut at = 0;
    while at < order.len() && order.len() < 400 {
        let body = order[at];
        at += 1;
        let joined = ctx.world.body_joints(body).iter().filter_map(|&j| ctx.world.joint(j)).map(|j| if j.a == body { j.b } else { j.a });
        let grouped = ctx.world.group_of(body).and_then(|g| ctx.world.group(g)).into_iter().flat_map(|g| g.bodies());
        for next in joined.chain(grouped).collect::<Vec<_>>() {
            if ctx.world.body(next).is_some_and(|b| b.is_dynamic()) && seen.insert(next) {
                order.push(next);
            }
        }
    }
    let mass = order.iter().filter_map(|&b| ctx.world.body(b)).map(|b| b.mass()).sum();
    (order, mass)
}

fn launch(ctx: &mut Context, body: BodyHandle, look: Vec3) {
    let (all, mass) = carried(ctx, body);
    let speed = LAUNCH_SPEED.min(LAUNCH_IMPULSE / mass.max(1.0));
    for part in all {
        if let Some(b) = ctx.world.body_mut(part) {
            b.wake();
            b.linear_velocity = b.linear_velocity * 0.2 + look * speed;
        }
    }
}

/// The beam's pull for one physics step: what holds things where the camera says, and what keeps frozen things where
/// they were put.
pub(crate) fn step(ctx: &mut Context, dt: f32) {
    saw(ctx, dt);
    crate::puffs::step(ctx, dt);
    crate::weapons::step(ctx, dt);
    crate::heavy::step(ctx, dt);
    crate::fire::step(ctx, dt);
    if let Some(grab) = ctx.tools.grab {
        pull(ctx, grab.body, grab.local, ctx.tools.target, None);
    }
    let pins = std::mem::take(&mut ctx.tools.frozen);
    ctx.tools.frozen = pins.into_iter().filter(|pin| ctx.world.body(pin.body).is_some()).collect();
    for pin in ctx.tools.frozen.clone() {
        pull(ctx, pin.body, pin.local, pin.at, Some(pin.turn));
    }
    // a weld that has torn, or a rope that has gone with what it was tied to, is no longer there to take back
    let links = std::mem::take(&mut ctx.tools.links);
    for link in links {
        match link {
            Link::Weld(joint) if ctx.world.joint(joint).is_none() => {}
            Link::Rope(rope) if ctx.world.body(rope.a).is_none() || ctx.world.body(rope.b).is_none() => {}
            Link::Rope(rope) => {
                if !tighten(ctx, rope, dt) {
                    continue;
                }
                ctx.tools.links.push(link);
            }
            link => ctx.tools.links.push(link),
        }
    }
}

/// A running saw for one physics step: the handles shake, and whatever the bar is pressed against is cut at the rate the
/// power gives for what it is (see `SAW_POWER`). Flesh is carved from the skin on, the kerf front going ahead of the
/// saw into them and the saw following at the speed it advances; wood is worked through and sliced when the front
/// gets to the far side; steel and stone can't be cut and throw sparks and the saw back.
fn saw(ctx: &mut Context, dt: f32) {
    let Some((item, human)) = ctx.tools.saw else {
        ctx.tools.kerf = None;
        return;
    };
    let Some(handle) = ctx.objects.get(item.object).and_then(|o| o.body) else { return };
    let mut rng = Rng::new(ctx.next_seed());
    let Some(body) = ctx.world.body(handle) else { return };
    let (rotation, mass, group) = (body.rotation, body.mass(), body.collision_group);
    let x = rotation * Vec3::X;
    let mine: Vec<ObjectId> = ctx.humans.get(human).map_or(Vec::new(), |h| h.parts.clone());
    // what it's against, hardest first: the contact that's pressing most, and where on the bar that is
    let place = ctx.world.body(handle).map(|b| b.transform());
    let against = ctx
        .world
        .touching(handle)
        .into_iter()
        .filter(|&(other, ..)| !ctx.object_of(other).is_some_and(|id| mine.contains(&id) || id == item.object || Some(id) == item.end))
        .max_by(|a, b| a.3.total_cmp(&b.3))
        .and_then(|(other, normal, _, impulse)| {
            // the nearest of the bar's points to it, found by looking from a few along its length
            let place = place?;
            let near = (0..8)
                .filter_map(|i| {
                    let from = place.transform_point3(item.grip + Vec3::new(0.0, 0.055, 0.42 + i as f32 * 0.045));
                    ctx.world.raycast_filtered(from, normal, 0.15, |b, _| b == other)
                })
                .min_by(|a, b| a.distance.total_cmp(&b.distance))?;
            Some((other, normal, near.point, impulse))
        });
    if let Some(b) = ctx.world.body_mut(handle) {
        b.wake();
        b.apply_force(rng.unit_vector() * mass * SAW_SHAKE);
    }
    let Some((other, out, point, _)) = against else {
        // nothing to cut: a kerf that's been left is let go of
        ctx.tools.kerf = ctx.tools.kerf.filter(|k| k.idle < 6).map(|k| Kerf { idle: k.idle + 1, ..k });
        return;
    };
    let energy = SAW_POWER * SAW_EFFICIENCY * dt;
    let Some(id) = ctx.object_of(other) else { return };
    let Some(vb) = ctx.world.body(other) else { return };
    // the kerf lies across what's cut: someone sawing a limb turns the saw over to cut across it, as they would with a
    // log, so for a limb the kerf's plane is square to its length and not the bar's; for anything else it's the bar's
    let across = if ctx.human_of(id).is_some() && (vb.rotation * Vec3::Y).dot(out).abs() < 0.7 { vb.rotation * Vec3::Y } else { x };
    let way = (out - across * out.dot(across)).normalize_or(out);
    let along = across.cross(way).normalize_or(rotation * Vec3::Z);
    let mut kerf = match ctx.tools.kerf {
        Some(k) if k.body == other => k,
        _ => Kerf { body: other, local: vb.to_local(point), way: vb.rotation.inverse() * way, front: 0.0, thick: ctx.world.thickness(other, point, way).unwrap_or(0.1), idle: 0 },
    };
    let (turn, cut_from) = (vb.rotation, vb.to_world(kerf.local));
    let way = turn * kerf.way;
    let center = cut_from + way * kerf.front;
    let (victim, substance) = match ctx.human_of(id) {
        Some(h) => (Some(h), Substance::Soft),
        None => (None, ctx.objects.get(id).map_or(Substance::Earth, |o| Substance::of(o, vb.density))),
    };
    let advance = if victim.is_some_and(|h| h != human) {
        // from the skin on: how far this step's share of the power takes the edge through whoever's there
        let ragged = rng.unit_vector() * 0.003;
        let half = along * (SAW_SWATH * 0.5);
        let edge = [center - half + ragged, center + half - ragged];
        let swept = edge.map(|p| p + way * SAW_REACH);
        let (met, reach, _) = flesh::blade_reach(ctx, edge, swept, energy / SAW_FLESH_FIT, Some(human));
        let advance = reach * SAW_REACH;
        if advance > 1e-5 {
            let stopped = edge.map(|p| p + way * advance);
            ctx.strike(edge, stopped, SAW_FORCE, Some(human));
            // blood and what's torn is thrown back along the chain's way, which at the bottom run is towards the engine
            let back = -(rotation * Vec3::Z);
            let count = 2 + (advance * 4000.0) as usize;
            ctx.gore.spray(center, (back + rng.unit_vector() * 0.45 + way * 0.2).normalize(), count.min(14), rng.range(3.0, 8.0), 0.5);
        }
        kerf.idle = if met >= 1.0 { kerf.idle + 1 } else { 0 };
        advance
    } else if let Some(cost) = saw_cost(substance).filter(|_| victim.is_none() && ctx.objects.get(id).is_some_and(|o| o.destructible.is_some())) {
        // wood: the front goes on at what the power lets it, and when it's through the piece comes apart
        let advance = energy / (cost * SAW_KERF * SAW_SWATH);
        let back = -(rotation * Vec3::Z);
        ctx.gore.dust(center, (back + rng.unit_vector() * 0.5).normalize(), Vec3::new(0.8, 0.65, 0.42), (advance * 600.0).min(1.0));
        if kerf.front + advance >= kerf.thick {
            ctx.slice_object(id, center, across);
            ctx.tools.kerf = None;
            return;
        }
        advance
    } else {
        // steel or stone: the chain skips over it and throws the saw back, with sparks
        ctx.gore.sparks(point, (out + rng.unit_vector() * 0.6).normalize(), 6);
        if let Some(b) = ctx.world.body_mut(handle) {
            b.apply_impulse(-out * SAW_POWER * SAW_EFFICIENCY / SAW_CHAIN * dt * 1.5 + rng.unit_vector() * 0.05, point);
        }
        ctx.tools.kerf = None;
        return;
    };
    kerf.front += advance;
    // the saw goes into the cut as fast as the cut goes in, through whoever it's in so it isn't stopped at the skin
    if kerf.front > 0.01 {
        let near: Vec<BodyHandle> = match victim {
            Some(h) => ctx.humans[h].parts.iter().filter_map(|&p| ctx.objects.get(p)?.body).filter(|&b| ctx.world.body(b).is_some_and(|b| b.position.distance(point) < 0.45)).collect(),
            None => vec![other],
        };
        ctx.pass_through(near.into_iter().chain([handle]).collect(), group, 0.1);
        if let Some(b) = ctx.world.body_mut(handle) {
            let into = b.linear_velocity.dot(way);
            b.linear_velocity += way * (advance / dt - into).clamp(-1.0, 1.0);
        }
    }
    ctx.tools.kerf = (kerf.idle < 6).then_some(kerf);
}

/// Takes up a rope's stretch, if it has any, with an impulse along it on both ends: one that opens the gap no more,
/// and pulls it shut no faster than `TAKE_UP_FASTEST`. Returns false when it takes more than the rope can give, and
/// the rope has snapped.
fn tighten(ctx: &mut Context, rope: Rope, dt: f32) -> bool {
    let (Some(a), Some(b)) = (ctx.world.body(rope.a), ctx.world.body(rope.b)) else { return false };
    let (pa, pb) = (a.to_world(rope.local_a), b.to_world(rope.local_b));
    let apart = pb - pa;
    let stretch = apart.length() - rope.length;
    if stretch <= 0.0 {
        return true;
    }
    let n = apart.normalize_or(Vec3::Y);
    let opening = (b.velocity_at(pb) - a.velocity_at(pa)).dot(n);
    let wanted = -(stretch * TAKE_UP / dt).min(TAKE_UP_FASTEST);
    if opening <= wanted {
        return true;
    }
    // what it takes to change the speed at which they part, the two bodies' weight at those points
    let weigh = |body: &glengine_physics::Body, at: Vec3| {
        let arm = (at - body.position).cross(n);
        body.inv_mass() + arm.dot(body.world_inv_inertia() * arm)
    };
    let soft = weigh(a, pa) + weigh(b, pb);
    if soft <= 0.0 {
        return true;
    }
    let pull = (opening - wanted) / soft;
    if pull / dt > ROPE_STRENGTH {
        return false;
    }
    for (handle, push, at) in [(rope.a, n * pull, pa), (rope.b, -n * pull, pb)] {
        if let Some(body) = ctx.world.body_mut(handle) {
            body.apply_impulse(push, at);
        }
    }
    true
}

/// Takes the point `local` of `body` towards `target` with a force that closes the gap and then holds it, taking
/// its own weight, at most `LIFT`, and settles the swing of the body from it.
fn pull(ctx: &mut Context, body: BodyHandle, local: Vec3, target: Vec3, keep: Option<Quat>) {
    let (all, mass) = carried(ctx, body);
    let moving = all.iter().filter_map(|&b| ctx.world.body(b)).map(|b| b.linear_velocity * b.mass()).sum::<Vec3>() / mass.max(1e-3);
    let gravity = ctx.world.gravity;
    let Some(b) = ctx.world.body_mut(body) else { return };
    b.wake();
    let at = b.to_world(local);
    let want = ((target - at) * CLOSE).clamp_length_max(FASTEST);
    let accel = ((want - moving) * FOLLOW).clamp_length_max(HARDEST);
    // its weight is carried, so that what's held hangs where it's put instead of sagging below it
    let force = ((accel - gravity) * mass).clamp_length_max(LIFT);
    b.apply_force_at(force, at);
    // a body only has the inertia of a ball its own size to settle, near enough
    let inertia = 0.4 * b.mass() * b.reach().powi(2);
    let mut torque = -b.angular_velocity * inertia * SETTLE;
    if let Some(turn) = keep {
        let (axis, angle) = (turn * b.rotation.inverse()).normalize().to_axis_angle();
        let angle = if angle > std::f32::consts::PI { angle - std::f32::consts::TAU } else { angle };
        torque += axis * angle * inertia * 40.0;
    }
    b.apply_torque(torque);
}

/// What's drawn of the gadgets this frame: a thin glowing line from the muzzle to what's held, a spark on each frozen
/// thing, the joiner's first pick, each weld's bead and each rope with the sag its slack gives it.
pub(crate) fn draw_frame(ctx: &mut Context) {
    const BLUE: Vec4 = Vec4::new(0.35, 0.95, 2.2, 0.8);
    const AMBER: Vec4 = Vec4::new(2.2, 1.2, 0.3, 0.9);
    const ROPE: Vec4 = Vec4::new(0.4, 0.29, 0.15, 1.0);
    let dot = |at: Vec3, radius: f32, color: Vec4| Particle { position: at, radius, velocity: Vec3::ZERO, softness: 0.0, color };
    let line = |out: &mut Vec<Particle>, from: Vec3, to: Vec3, radius: f32, color: Vec4, sag: f32| {
        let count = (from.distance(to) / (radius * 3.0)).ceil().clamp(2.0, 200.0) as usize;
        for i in 0..=count {
            let t = i as f32 / count as f32;
            out.push(dot(from.lerp(to, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t), radius, color));
        }
    };
    let spot = |ctx: &Context, body: BodyHandle, local: Vec3| ctx.world.body(body).map(|b| b.to_world(local));
    let mut out = Vec::new();
    let muzzle = ctx.tools.muzzle.take();
    if let (Some(muzzle), Some(grab)) = (muzzle, ctx.tools.grab) {
        if let Some(end) = spot(ctx, grab.body, grab.local) {
            line(&mut out, muzzle, end, 0.0085, BLUE, 0.0);
            out.push(Particle { softness: 1.0, ..dot(end, 0.05, Vec4::new(0.3, 0.8, 1.6, 0.5)) });
            ctx.extra_lights.push(PointLight { position: end, radius: 3.0, color: Vec3::new(0.3, 0.75, 1.0), intensity: 1.2 });
        }
    }
    if let (Some(muzzle), Some(pick)) = (muzzle, ctx.tools.pick) {
        if let Some(end) = place(ctx, pick) {
            line(&mut out, muzzle, end, 0.006, AMBER, 0.0);
            out.push(dot(end, 0.02, AMBER));
        }
    }
    for pin in &ctx.tools.frozen {
        if let Some(at) = spot(ctx, pin.body, pin.local) {
            out.push(dot(at, 0.03, AMBER));
        }
    }
    for link in &ctx.tools.links {
        match *link {
            Link::Weld(joint) => {
                if let Some((j, body)) = ctx.world.joint(joint).and_then(|j| Some((j, ctx.world.body(j.a)?))) {
                    out.push(dot(body.to_world(j.local_a), 0.012, Vec4::new(0.5, 0.5, 0.52, 1.0)));
                }
            }
            Link::Rope(rope) => {
                if let (Some(a), Some(b)) = (spot(ctx, rope.a, rope.local_a), spot(ctx, rope.b, rope.local_b)) {
                    // a hanging rope dips by about the square root of three eighths of its length times its slack
                    let slack = (rope.length - a.distance(b)).max(0.0);
                    line(&mut out, a, b, 0.014, ROPE, (0.375 * a.distance(b) * slack).sqrt());
                }
            }
        }
    }
    // the chain: flecks along both runs, drawn as the streaks they'd be in a 1/250 s exposure, and the exhaust behind
    if let Some((item, _)) = ctx.tools.saw {
        let held = ctx.objects.get(item.object).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).map(|b| (b.position, b.rotation, b.transform()));
        if let Some((_, rotation, place)) = held {
            let mut rng = Rng::new(ctx.next_seed());
            let forward = rotation * Vec3::Z;
            for k in 0..28 {
                // the top run goes out to the nose and the bottom run comes back
                let (y, way) = if k % 2 == 0 { (0.0925, 1.0) } else { (0.0175, -1.0) };
                let at = place.transform_point3(item.grip + Vec3::new(0.0, y, rng.range(0.41, 0.73)));
                out.push(Particle { position: at, radius: 0.0035, velocity: forward * way * SAW_CHAIN, softness: 0.0, color: Vec4::new(0.8, 0.82, 0.9, 0.5) });
            }
            let exhaust = place.transform_point3(item.grip + Vec3::new(0.0, 0.1, -0.1));
            ctx.gore.smoke(exhaust, -forward + Vec3::Y * 0.3, 0.2);
        }
    }
    crate::puffs::particles(ctx, &mut out);
    crate::heavy::particles(ctx, &mut out);
    ctx.extra_particles.extend(out);
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::context::tests::with_test_context;
    use glengine_physics::{Body, Shape};
    use glengine_render::Material;

    const DT: f32 = 1.0 / 60.0;

    fn ground(ctx: &mut Context) {
        ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
    }

    /// A box of `mass` kg, 2 m by 1 by 1, resting on the ground 5 m ahead of the camera.
    fn block(ctx: &mut Context, mass: f32) -> BodyHandle {
        let shape = Shape::cuboid(Vec3::new(1.0, 0.5, 0.5));
        let density = mass / 2.0;
        let id = ctx.spawn(Body::new_dynamic(shape, density).with_position(Vec3::new(0.0, 0.5, -5.0)), Material::CONCRETE);
        ctx.objects.get(id).unwrap().body.unwrap()
    }

    fn look(ctx: &mut Context, pitch: f32) {
        ctx.camera.position = Vec3::new(0.0, 0.6, 0.0);
        ctx.camera.yaw = 0.0;
        ctx.camera.pitch = pitch;
    }

    /// Holds the primary button for `seconds` after the grab and returns the grabbed point's place.
    fn hold(ctx: &mut Context, body: BodyHandle, seconds: f32) -> (Vec3, f32) {
        let on = ToolInput { primary: true, ..Default::default() };
        beam(ctx, &[], ToolInput { primary_pressed: true, ..on });
        for _ in 0..(seconds / DT) as usize {
            beam(ctx, &[], on);
            ctx.time += DT;
            ctx.step_physics(DT);
        }
        let grab = ctx.tools.grab.expect("not holding it");
        let b = ctx.world.body(body).unwrap();
        (b.to_world(grab.local), b.linear_velocity.length())
    }

    #[test]
    fn a_crate_is_lifted_to_where_the_beam_points_and_stays_there() {
        with_test_context(|ctx| {
            ground(ctx);
            let crate_ = block(ctx, 300.0);
            look(ctx, 0.0);
            beam(ctx, &[], ToolInput { primary_pressed: true, primary: true, ..Default::default() });
            let grab = ctx.tools.grab.expect("the beam found nothing to hold");
            assert_eq!(grab.body, crate_);
            // tilt the view up: the mark is now 3.5 m up and a bit nearer
            ctx.camera.pitch = 0.7;
            let (at, speed) = hold(ctx, crate_, 4.0);
            let want = ctx.tools.target;
            assert!(at.distance(want) < 0.12, "{:.2} m from the mark, which is at {want:.2}", at.distance(want));
            assert!(speed < 0.3, "still moving at {speed:.2} m/s");
        });
    }

    #[test]
    fn a_car_is_lifted_but_what_it_cannot_lift_stays_down() {
        with_test_context(|ctx| {
            ground(ctx);
            let car = block(ctx, 1200.0);
            look(ctx, 0.0);
            ctx.camera.pitch = 0.0;
            beam(ctx, &[], ToolInput { primary_pressed: true, primary: true, ..Default::default() });
            ctx.camera.pitch = 0.5;
            let (at, _) = hold(ctx, car, 5.0);
            assert!(at.distance(ctx.tools.target) < 0.2, "a 1.2 t car, {:.2} m from the mark", at.distance(ctx.tools.target));
        });
        with_test_context(|ctx| {
            ground(ctx);
            let heavy = block(ctx, 3000.0);
            look(ctx, 0.0);
            beam(ctx, &[], ToolInput { primary_pressed: true, primary: true, ..Default::default() });
            ctx.camera.pitch = 0.5;
            let (at, _) = hold(ctx, heavy, 5.0);
            assert!(at.y < ctx.tools.target.y - 1.0, "3 t was lifted to {:.2} m", at.y);
        });
    }

    #[test]
    fn let_go_while_turning_it_flies_off_and_r_launches_it_with_what_the_beam_can_give() {
        with_test_context(|ctx| {
            ground(ctx);
            let light = block(ctx, 20.0);
            look(ctx, 0.0);
            beam(ctx, &[], ToolInput { primary_pressed: true, primary: true, ..Default::default() });
            hold(ctx, light, 0.5);
            beam(ctx, &[], ToolInput { primary: true, reload_pressed: true, ..Default::default() });
            assert!(ctx.tools.grab.is_none());
            let speed = ctx.world.body(light).unwrap().linear_velocity.dot(-Vec3::Z);
            assert!((speed - LAUNCH_SPEED).abs() < 1.0, "left at {speed:.1} m/s");
        });
        with_test_context(|ctx| {
            ground(ctx);
            let heavy = block(ctx, 1200.0);
            look(ctx, 0.0);
            beam(ctx, &[], ToolInput { primary_pressed: true, primary: true, ..Default::default() });
            hold(ctx, heavy, 0.5);
            beam(ctx, &[], ToolInput { primary: true, reload_pressed: true, ..Default::default() });
            let speed = ctx.world.body(heavy).unwrap().linear_velocity.dot(-Vec3::Z);
            assert!((speed - LAUNCH_IMPULSE / 1200.0).abs() < 0.8, "1.2 t left at {speed:.1} m/s");
        });
    }

    #[test]
    fn frozen_it_stays_in_the_air_without_the_button_and_thaws_when_aimed_at() {
        with_test_context(|ctx| {
            ground(ctx);
            let crate_ = block(ctx, 100.0);
            look(ctx, 0.0);
            beam(ctx, &[], ToolInput { primary_pressed: true, primary: true, ..Default::default() });
            ctx.camera.pitch = 0.5;
            hold(ctx, crate_, 2.0);
            beam(ctx, &[], ToolInput { primary: true, secondary_pressed: true, ..Default::default() });
            assert!(ctx.tools.grab.is_none() && ctx.tools.frozen() == 1);
            let up = ctx.world.body(crate_).unwrap().position.y;
            for _ in 0..180 {
                ctx.time += DT;
                ctx.step_physics(DT);
            }
            let now = ctx.world.body(crate_).unwrap().position.y;
            assert!((now - up).abs() < 0.1, "drifted from {up:.2} to {now:.2} m up");
            // looking at it and pressing the other button lets it fall
            let at = ctx.world.body(crate_).unwrap().position;
            ctx.camera.pitch = ((at.y - 0.6) / at.distance(ctx.camera.position)).asin() * 1.0;
            beam(ctx, &[], ToolInput { secondary_pressed: true, ..Default::default() });
            assert_eq!(ctx.tools.frozen(), 0);
            for _ in 0..60 {
                ctx.time += DT;
                ctx.step_physics(DT);
            }
            assert!(ctx.world.body(crate_).unwrap().position.y < up - 0.5);
        });
    }

    #[test]
    fn a_person_held_by_the_wrist_is_lifted_whole_and_nothing_tears() {
        with_test_context(|ctx| {
            ground(ctx);
            let person = crate::human::spawn_human(ctx, Vec3::new(0.0, 0.0, -4.0), 0.0, 1.75, 60.0);
            for _ in 0..30 {
                ctx.time += DT;
                ctx.step_physics(DT);
            }
            // the left forearm, aimed at from the side it's nearest
            let forearm = ctx.humans[person].flesh.pieces.iter().find(|p| p.segment == 8).unwrap().object;
            let body = ctx.objects.get(forearm).unwrap().body.unwrap();
            let at = ctx.world.body(body).unwrap().position;
            ctx.camera.position = at + Vec3::new(0.0, 0.0, 3.0);
            ctx.camera.yaw = 0.0;
            ctx.camera.pitch = 0.0;
            beam(ctx, &[], ToolInput { primary_pressed: true, primary: true, ..Default::default() });
            let grab = ctx.tools.grab.expect("the beam missed the forearm");
            let mine = ctx.humans[person].parts.iter().filter_map(|&p| ctx.objects.get(p)?.body).collect::<Vec<_>>();
            assert!(mine.contains(&grab.body) || ctx.humans[person].parts.contains(&ctx.object_of(grab.body).unwrap()), "grabbed something else");
            ctx.camera.pitch = 0.45;
            let start = ctx.world.body(ctx.objects.get(ctx.humans[person].flesh.pieces[0].object).unwrap().body.unwrap()).unwrap().position.y;
            hold(ctx, grab.body, 3.0);
            let hips = ctx.world.body(ctx.objects.get(ctx.humans[person].flesh.pieces[0].object).unwrap().body.unwrap()).unwrap().position.y;
            assert!(hips > start + 0.4, "the hips went from {start:.2} to {hips:.2} m up");
            assert!(ctx.world.take_broken_joints().is_empty(), "something tore");
            assert!(ctx.humans[person].injury_report().is_empty(), "hurt by being held: {:?}", ctx.humans[person].injury_report());
        });
    }

    fn aim_at(ctx: &mut Context, point: Vec3) {
        let dir = (point - ctx.camera.position).normalize();
        ctx.camera.yaw = (-dir.x).atan2(-dir.z);
        ctx.camera.pitch = dir.y.asin();
    }

    fn cube(ctx: &mut Context, at: Vec3, mass: f32, dynamic: bool) -> BodyHandle {
        let shape = Shape::cuboid(Vec3::splat(0.5));
        let body = if dynamic { Body::new_dynamic(shape, mass) } else { Body::new_static(shape) };
        let id = ctx.spawn(body.with_position(at), Material::CONCRETE);
        ctx.objects.get(id).unwrap().body.unwrap()
    }

    fn click(ctx: &mut Context, at: Vec3, rope: bool) {
        aim_at(ctx, at);
        let input = if rope { ToolInput { secondary_pressed: true, ..Default::default() } } else { ToolInput { primary_pressed: true, ..Default::default() } };
        joiner(ctx, &[], input);
    }

    fn run(ctx: &mut Context, seconds: f32) {
        for _ in 0..(seconds / DT) as usize {
            ctx.time += DT;
            ctx.step_physics(DT);
        }
    }

    #[test]
    fn two_welded_boxes_go_on_as_one_until_the_weld_tears_and_r_takes_it_back() {
        with_test_context(|ctx| {
            ground(ctx);
            ctx.camera.position = Vec3::new(0.0, 0.5, 0.0);
            let (a, b) = (cube(ctx, Vec3::new(-0.5, 0.5, -4.0), 100.0, true), cube(ctx, Vec3::new(0.5, 0.5, -4.0), 100.0, true));
            click(ctx, Vec3::new(-0.1, 0.5, -3.5), false);
            assert!(ctx.tools.pick.is_some() && ctx.tools.links() == 0);
            click(ctx, Vec3::new(0.1, 0.5, -3.5), false);
            assert_eq!(ctx.tools.links(), 1, "no weld made");
            // a shove on one, which would send it clear of the other if they were free
            ctx.world.body_mut(a).unwrap().apply_impulse(Vec3::new(-400.0, 300.0, 0.0), Vec3::new(-0.5, 0.5, -4.0));
            run(ctx, 1.0);
            let (pa, pb) = (ctx.world.body(a).unwrap().position, ctx.world.body(b).unwrap().position);
            assert!((pb - pa - Vec3::X).length() < 0.03, "they came apart by {:.3} m", (pb - pa - Vec3::X).length());
            assert!(pa.x < -0.8 || pb.x < 0.0, "they didn't move");
            // R takes it back and they part company
            joiner(ctx, &[], ToolInput { reload_pressed: true, ..Default::default() });
            assert_eq!(ctx.tools.links(), 0);
            let at = ctx.world.body(a).unwrap().position;
            ctx.world.body_mut(a).unwrap().apply_impulse(Vec3::new(-300.0, 0.0, 0.0), at);
            run(ctx, 1.0);
            assert!(ctx.world.body(b).unwrap().position.distance(ctx.world.body(a).unwrap().position) > 1.5, "still stuck together");
        });
        with_test_context(|ctx| {
            ground(ctx);
            ctx.camera.position = Vec3::new(0.0, 0.5, 0.0);
            let (a, _b) = (cube(ctx, Vec3::new(-0.5, 0.5, -4.0), 100.0, true), cube(ctx, Vec3::new(0.5, 0.5, -4.0), 100.0, true));
            click(ctx, Vec3::new(-0.1, 0.5, -3.5), false);
            click(ctx, Vec3::new(0.1, 0.5, -3.5), false);
            // a new weld is let settle before it can fail
            run(ctx, 0.4);
            // 20 kN·s, far past what a weld bears
            ctx.world.body_mut(a).unwrap().apply_impulse(Vec3::new(-2.0e4, 0.0, 0.0), Vec3::new(-0.5, 0.5, -4.0));
            run(ctx, 0.5);
            assert_eq!(ctx.tools.links(), 0, "the weld held against 20 kN·s");
        });
        with_test_context(|ctx| {
            ground(ctx);
            ctx.camera.position = Vec3::new(0.0, 0.5, 0.0);
            cube(ctx, Vec3::new(-3.0, 0.5, -4.0), 100.0, true);
            cube(ctx, Vec3::new(3.0, 0.5, -4.0), 100.0, true);
            click(ctx, Vec3::new(-2.5, 0.5, -4.0), false);
            click(ctx, Vec3::new(2.5, 0.5, -4.0), false);
            assert_eq!(ctx.tools.links(), 0, "welded things 5 m apart");
        });
    }

    #[test]
    fn a_rope_stops_what_runs_out_to_its_end_without_a_bounce_and_snaps_if_asked_too_much() {
        with_test_context(|ctx| {
            ground(ctx);
            ctx.camera.position = Vec3::new(0.0, 0.5, 0.0);
            let post = cube(ctx, Vec3::new(2.0, 0.5, -4.0), 0.0, false);
            let thing = cube(ctx, Vec3::new(-1.0, 0.5, -4.0), 30.0, true);
            click(ctx, Vec3::new(1.5, 0.5, -4.0), true);
            click(ctx, Vec3::new(-0.5, 0.5, -4.0), true);
            assert_eq!(ctx.tools.links(), 1);
            let length = match ctx.tools.links[0] { Link::Rope(r) => r.length, _ => unreachable!() };
            let start = ctx.world.body(thing).unwrap().linear_velocity;
            assert_eq!(start, Vec3::ZERO);
            ctx.world.body_mut(thing).unwrap().linear_velocity = Vec3::new(-9.0, 2.0, 0.0);
            let mut furthest = 0.0f32;
            for _ in 0..180 {
                ctx.time += DT;
                ctx.step_physics(DT);
                let gap = ctx.world.body(thing).unwrap().position.distance(ctx.world.body(post).unwrap().position);
                furthest = furthest.max(gap);
            }
            // the ends are on the faces, 1 m of box between them and the rope's reckoning of the gap, so measure what the rope reached
            let reach = length + 1.0;
            assert!(furthest < reach + 0.25, "ran {furthest:.2} m out on a rope that reaches {reach:.2}");
            assert_eq!(ctx.tools.links(), 1, "the rope snapped under 270 N·s");
        });
        with_test_context(|ctx| {
            ground(ctx);
            ctx.camera.position = Vec3::new(0.0, 0.5, 0.0);
            cube(ctx, Vec3::new(2.0, 0.5, -4.0), 0.0, false);
            let thing = cube(ctx, Vec3::new(-1.0, 0.5, -4.0), 300.0, true);
            click(ctx, Vec3::new(1.5, 0.5, -4.0), true);
            click(ctx, Vec3::new(-0.5, 0.5, -4.0), true);
            ctx.world.body_mut(thing).unwrap().linear_velocity = Vec3::new(-25.0, 0.0, 0.0);
            run(ctx, 1.0);
            assert_eq!(ctx.tools.links(), 0, "a 300 kg crate at 25 m/s (7.5 kN·s) didn't snap a rope that takes 20 kN");
        });
    }

    /// The chainsaw lying on its side's flat on `across`, pressed down by its own weight, running, with its bar over the
    /// middle of it. Returns the saw's item.
    fn saw_on(ctx: &mut Context, at: Vec3) -> Item {
        let item = crate::items::spawn_item(ctx, ItemKind::Gun(GADGETS.iter().find(|g| g.name == "chainsaw").unwrap()), at, Quat::IDENTITY);
        ctx.tools.saw = Some((item, usize::MAX));
        item
    }

    /// A 10 cm square beam of pine laid across two posts, and the saw on it. How long it took to saw through, s.
    fn saw_through(beam_material: Material, destructible: bool) -> Option<f32> {
        let mut took = None;
        with_test_context(|ctx| {
            ground(ctx);
            for x in [-0.45, 0.45] {
                ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(0.05, 0.225, 0.05))).with_position(Vec3::new(x, 0.225, -2.0)), Material::CONCRETE);
            }
            let body = Body::new_dynamic(Shape::cuboid(Vec3::new(0.5, 0.05, 0.05)), 550.0).with_position(Vec3::new(0.0, 0.5, -2.0));
            let beam = if destructible { ctx.spawn_destructible(body, beam_material, crate::context::Destructible::wood()) } else { ctx.spawn(body, beam_material) };
            // the bar's bottom edge 2 mm over the beam, its middle over the beam's
            saw_on(ctx, Vec3::new(0.0, 0.55 + 0.002 - 0.02, -2.0 - 0.58));
            for step in 0..240 {
                // a pair of hands: they hold it level and lean 50 N on it
                if let Some(b) = ctx.objects.get(ctx.items[0].object).and_then(|o| o.body).and_then(|b| ctx.world.body_mut(b)) {
                    b.gravity_scale = 0.0;
                    b.angular_velocity = Vec3::ZERO;
                    b.rotation = Quat::IDENTITY;
                    b.position.x = 0.0;
                    b.position.z = -2.0 - 0.58 + 0.335;
                    b.linear_velocity.x = 0.0;
                    b.linear_velocity.z = 0.0;
                    b.apply_force(Vec3::NEG_Y * 50.0);
                }
                ctx.time += DT;
                ctx.step_physics(DT);
                if ctx.objects.get(beam).is_none() {
                    took = Some(step as f32 * DT);
                    break;
                }
            }
        });
        took
    }

    #[test]
    fn a_chainsaw_goes_through_a_10_cm_beam_in_a_second_or_two_and_cannot_cut_steel() {
        let took = saw_through(Material::WOOD, true).expect("the beam was never sawn through");
        assert!((0.7..3.0).contains(&took), "took {took:.2} s");
        assert!(saw_through(Material::STEEL, false).is_none(), "sawed through steel");
    }

    /// Someone standing still and the chainsaw held level against `limb` (one of their pieces, picked by `pick` from where
    /// each is) from the outside, its chain flat across it and pushed in at the speed it cuts. The seconds from the skin
    /// being cut to `bone` being cut, and what was hurt.
    fn saw_a_limb(pick: impl Fn(usize, Vec3) -> bool, skin: &str, bone: &str) -> (Option<f32>, Vec<String>) {
        let mut result = (None, Vec::new());
        with_test_context(|ctx| {
            ground(ctx);
            let person = crate::human::spawn_human(ctx, Vec3::new(0.0, 0.0, -2.0), 0.0, 1.75, 75.0);
            for _ in 0..30 {
                ctx.time += DT;
                ctx.step_physics(DT);
            }
            let limb = ctx.humans[person].flesh.pieces.iter().find(|p| pick(p.segment, ctx.world.body(ctx.objects.get(p.object).unwrap().body.unwrap()).unwrap().position)).unwrap().object;
            let at = ctx.world.body(ctx.objects.get(limb).unwrap().body.unwrap()).unwrap().position;
            let out = ctx.world.raycast(at + Vec3::X * 1.0, -Vec3::X, 1.0).expect("nothing at the limb").point;
            let turn = Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2);
            let item = saw_on(ctx, Vec3::ZERO);
            ctx.tools.saw = Some((item, usize::MAX));
            let handle = ctx.objects.get(item.object).unwrap().body.unwrap();
            let before = ctx.humans[person].parts.len();
            let place = Vec3::new(out.x + 0.085 + 0.004, at.y, at.z - 0.245);
            let b = ctx.world.body_mut(handle).unwrap();
            b.position = place;
            b.rotation = turn;
            b.gravity_scale = 0.0;
            for _ in 0..150 {
                // held still, as the standing person is, until the first of them comes away
                if ctx.humans[person].parts.len() == before {
                    for k in 0..before {
                        let id = ctx.humans[person].parts[k];
                        if let Some(b) = ctx.objects.get(id).and_then(|o| o.body).and_then(|b| ctx.world.body_mut(b)) {
                            b.kind = glengine_physics::BodyKind::Static;
                        }
                    }
                }
                let held = ctx.tools.kerf.is_some();
                let b = ctx.world.body_mut(handle).unwrap();
                b.angular_velocity = Vec3::ZERO;
                b.rotation = turn;
                b.position.y = place.y;
                b.position.z = place.z;
                b.linear_velocity = Vec3::new(if held { b.linear_velocity.x } else { -0.3 }, 0.0, 0.0);
                ctx.time += DT;
                ctx.step_physics(DT);
            }
            let report = ctx.humans[person].injury_report();
            let when = |what: &str| report.iter().find_map(|r| r.strip_prefix(what)?.split(" at ").nth(1)?.trim_end_matches(" s").parse::<f32>().ok());
            result = (when(&format!("{skin} cut")).zip(when(&format!("{bone} cut"))).map(|(a, b)| b - a), report);
        });
        result
    }

    /// The thigh is timed to its last muscle, the hamstrings on the far side: the femur goes within the report's tenth of a second of the skin.
    #[test]
    fn a_chainsaw_takes_a_forearm_off_in_a_fraction_of_a_second_and_a_thigh_in_a_second_or_less() {
        let (arm, hurt) = saw_a_limb(|segment, _| segment == 8, "skin of the left forearm", "left radius");
        assert!(arm.is_some_and(|t| (0.05..1.0).contains(&t)), "the forearm took {arm:?} s: {hurt:?}");
        let (leg, hurt) = saw_a_limb(|segment, at| segment != 8 && !(7..=9).contains(&segment) && at.x > 0.05 && (0.4..1.0).contains(&at.y), "skin of the left thigh", "left hamstrings");
        assert!(leg.is_some_and(|t| (0.2..2.0).contains(&t)), "the thigh took {leg:?} s: {hurt:?}");
    }
}
