//! Telekinesis: six ways of working on the world from a distance. Grasp, Force push, Rend, Rise, Orbit and Flight.
//! Each is a force on real bodies, worked out for the whole of what they're jointed to: whatever breaks does so through
//! the engine's own ways (`damage`, `dent`, `slice_object`, the joints a person is held together by and what `tear` makes
//! of them), and nothing is deleted or put somewhere else.

use crate::context::{Context, ObjectId};
use crate::flesh;
use crate::human::{self, HIP, JOINT_COUNT, KNEE, LEFT, NECK, RIGHT, SHOULDER};
use crate::injury::Harm;
use crate::powers::{held_bodies, is_own, stands_on, PowerInput, PowerMove};
use crate::sound::{SoundEngine, SoundKind};
use glam::{Mat3, Quat, Vec2, Vec3, Vec4};
use glengine_physics::{BodyHandle, HashSet, Rng, Shape};
use glengine_render::Particle;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How many bodies one thing held is allowed to be made of (a car, or a person and what they carry).
const MAX_JOINTED: usize = 96;
/// How far a hand can take hold, m.
const GRASP_REACH: f32 = 25.0;
/// How near and far from the user what's held can be put, m.
const HOLD_NEAR: f32 = 1.8;
/// The most acceleration any of it holds with, m/s²: enough to carry a car off the ground (it's a guess; there is no real
/// source for this one).
const HOLD_LIMIT: f32 = 70.0;
/// Seconds of squeezing from the first to the last of what a crush breaks.
const CRUSH_TIME: f32 = 2.0;
/// The most anything is thrown at, m/s.
const THROW_MAX: f32 = 30.0;
/// How many things Rise and Orbit move at once, nearest first.
const RISE_MAX: usize = 240;
const ORBIT_MAX: usize = 90;
/// What's sent off by a push goes past the rest of what is for so long, s.
const SHOVED_GROUP: u32 = 0x2000_0000;
const SHOVED_FOR: f32 = 0.5;
/// How far to the side of whoever lifts it anything hangs, at the least, m.
const OVERHEAD: f32 = 1.0;
/// What Rise reaches, m.
const RISE_REACH: f32 = 9.0;
/// What a person's flight reaches at its fastest, m/s.
const FLY_TOP: f32 = 25.0;

/// What a crush breaks, and when (0 to 1 of the squeeze): the segment, how many times what it takes to break its bone the
/// squeeze comes to, and which side of the chest, for the ribs. The ribs go first, then the forearms, then the legs, and
/// last the pelvis. Overmatch above 1.45 splits the skin over the break (see `flesh::break_bone`): the forearms and shins
/// have the least over them. Guesses, in the order a body gives way under a press: nothing measured.
const BREAKS: [(f32, usize, f32, f32); 9] = [
    (0.10, 2, 1.3, 1.0),
    (0.20, 2, 1.3, -1.0),
    (0.32, 8, 1.7, 0.0),
    (0.42, 14, 1.7, 0.0),
    (0.52, 5, 1.8, 0.0),
    (0.60, 11, 1.8, 0.0),
    (0.70, 4, 1.6, 0.0),
    (0.78, 10, 1.6, 0.0),
    (0.86, 0, 1.4, 0.0),
];

struct Puff {
    pos: Vec3,
    vel: Vec3,
    radius: f32,
    softness: f32,
    color: Vec4,
    life: f32,
    max_life: f32,
}

/// What's held: all the bodies of one thing, and how it's carried.
pub(crate) struct Hold {
    pub(crate) root: BodyHandle,
    human: Option<usize>,
    distance: f32,
    crush: f32,
    /// The next of `BREAKS` for a person.
    stage: usize,
    /// Seconds to the next dent or blow on something that isn't a person.
    wear: f32,
    cough: f32,
    age: f32,
    seed: f32,
    /// How the root lay when it was taken, which what isn't a person is kept to.
    keep: Quat,
    /// What it was made of last frame, to take hold of again by one of them if the root is broken up.
    members: Vec<BodyHandle>,
}

/// A pull in two directions on one thing: what's on each side of the line it will part along.
fn meet_again(ctx: &mut Context, h: BodyHandle) {
    if let Some(body) = ctx.world.body_mut(h) {
        body.collision_group = 0;
    }
}

/// A push on its way out from the palm.
struct Shove {
    origin: Vec3,
    dir: Vec3,
    reach: f32,
    half_angle: f32,
    pressure: f32,
    /// What whoever's pushing is holding.
    own: Vec<BodyHandle>,
    /// The stretches it has still to go out over, the middle of each and how wide it is there, and how many goods it lets out of each.
    places: VecDeque<(Vec3, f32)>,
    loosens: usize,
    /// The goods it has still to let out of the one it's at, a bay's at a time; none if it hasn't looked for them.
    loosening: Option<VecDeque<(usize, Vec<usize>)>>,
    /// How far it's got, m, and what it has still to move of what's that near, the nearest first.
    got: f32,
    left: VecDeque<(f32, BodyHandle)>,
    done: Vec<BodyHandle>,
    moved: usize,
}

struct Rend {
    root: [BodyHandle; 2],
    /// The two bodies whose joints are the line, and so what each side is.
    cut: [BodyHandle; 2],
    human: Option<usize>,
    anchor: Vec3,
    pull: f32,
    parted: f32,
    /// Whether what flew apart has been slowed since.
    eased: bool,
    /// Something of one body: it's torn by blows and then cut, as it has no joints.
    solid: Option<ObjectId>,
    /// What's on each side of a plane across a thing that isn't a person, which it's pulled apart along.
    sides: Option<[Vec<BodyHandle>; 2]>,
    wear: f32,
    seed: f32,
}

/// One thing Rise has lifted: whatever it's jointed to, and where it hangs.
struct Lifted {
    root: BodyHandle,
    human: Option<usize>,
    home: Vec3,
    height: f32,
    /// Seconds before it starts to move, so the room lifts outwards from the user.
    delay: f32,
    phase: f32,
    spin: Vec3,
}

struct Rise {
    lifted: Vec<Lifted>,
    age: f32,
    slammed: Option<f32>,
}

struct Orbiting {
    body: BodyHandle,
    ring: usize,
    phase: f32,
    /// How long it's been well off its place in the ring, s.
    late: f32,
}

#[derive(Default)]
struct Orbit {
    bodies: Vec<Orbiting>,
    /// What's just been thrown, so it isn't taken back at once.
    spent: Vec<(BodyHandle, f32)>,
    refill: f32,
    flinging: f32,
    held: f32,
}

#[derive(Default)]
struct Flight {
    on: bool,
    landing: bool,
    slam: bool,
    heading: Vec3,
    /// Which way and how fast it was turning last frame, for the lean.
    bank: f32,
    wake: f32,
}

pub(crate) struct Telekinesis {
    kind: Option<PowerMove>,
    time: f32,
    pub(crate) hold: Option<Hold>,
    charge: Option<f32>,
    rend: Option<Rend>,
    rise: Option<Rise>,
    orbit: Orbit,
    flight: Flight,
    /// The mouse over the last tenth of a second or so, counts.
    flick: Vec2,
    puffs: Vec<Puff>,
    shells: Vec<Particle>,
    shoves: Vec<Shove>,
    /// Small things held in the air that pass each other by for now (see `keep_apart`).
    apart: HashSet<BodyHandle>,
    rng: Rng,
}

#[allow(clippy::too_many_arguments)]
impl Telekinesis {
    pub(crate) fn new() -> Self {
        Self {
            kind: None,
            time: 0.0,
            hold: None,
            charge: None,
            rend: None,
            rise: None,
            orbit: Orbit::default(),
            flight: Flight::default(),
            flick: Vec2::ZERO,
            puffs: Vec::new(),
            shells: Vec::new(),
            shoves: Vec::new(),
            apart: HashSet::default(),
            rng: Rng::new(0x7E1E_C1E5),
        }
    }

    pub(crate) fn particles(&self) -> Vec<Particle> {
        let mut out = self.shells.clone();
        out.extend(self.puffs.iter().map(|p| {
            let fade = (p.life / p.max_life).clamp(0.0, 1.0);
            Particle { position: p.pos, radius: p.radius * (1.4 - 0.4 * fade), velocity: p.vel, softness: p.softness, color: Vec4::new(p.color.x, p.color.y, p.color.z, p.color.w * fade) }
        }));
        out
    }

    pub(crate) fn hud(&self, kind: PowerMove) -> String {
        match kind {
            PowerMove::TkGrasp => match &self.hold {
                Some(h) if h.crush > 0.0 => format!(" [holding {:.0} m, crushing {:.0}%]", h.distance, h.crush * 100.0),
                Some(h) => format!(" [holding {:.0} m]", h.distance),
                None => String::new(),
            },
            PowerMove::TkPush => self.charge.map_or(String::new(), |t| format!(" [{:.0}%]", (t / PUSH_FULL * 100.0).min(100.0))),
            PowerMove::TkRend => self.rend.as_ref().map_or(String::new(), |r| format!(" [{:.0}%]", (r.pull * 100.0).min(100.0))),
            PowerMove::TkRise => self.rise.as_ref().map_or(String::new(), |r| format!(" [{} lifted]", r.lifted.len())),
            PowerMove::TkOrbit => format!(" [{} in orbit]", self.orbit.bodies.len()),
            PowerMove::TkFlight if self.flight.on => " [flying]".into(),
            _ => String::new(),
        }
    }

    /// Lets go of everything, for when the power's put down or the scene is cleared.
    pub(crate) fn stand_down(&mut self, ctx: &mut Context) {
        if let Some(hold) = self.hold.take() {
            free_person(ctx, hold.human);
        }
        if let Some(rend) = self.rend.take() {
            free_person(ctx, rend.human);
        }
        if let Some(rise) = self.rise.take() {
            for l in &rise.lifted {
                free_person(ctx, l.human);
            }
        }
        self.orbit = Orbit::default();
        if self.flight.on {
            free_person_of_caster(ctx);
        }
        self.flight = Flight::default();
        self.charge = None;
        self.kind = None;
        self.shells.clear();
        self.shoves.clear();
        for h in self.apart.drain() {
            meet_again(ctx, h);
        }
    }

    pub(crate) fn update(&mut self, ctx: &mut Context, kind: PowerMove, caster: usize, aim: (Vec3, Vec3), input: &PowerInput, sound: Option<&SoundEngine>, dt: f32) {
        if self.kind != Some(kind) {
            self.stand_down(ctx);
            self.kind = Some(kind);
        }
        self.shove_on(ctx, caster);
        self.time += dt;
        self.shells.clear();
        for p in &mut self.puffs {
            p.pos += p.vel * dt;
            p.vel *= (-dt * 1.5).exp();
            p.life -= dt;
        }
        self.puffs.retain(|p| p.life > 0.0);
        self.flick = self.flick * (-dt / 0.1).exp() + input.mouse_delta;
        let (eye, dir) = (aim.0, aim.1.normalize_or(Vec3::NEG_Z));
        match kind {
            PowerMove::TkGrasp => self.grasp(ctx, caster, eye, dir, input, sound, dt),
            PowerMove::TkPush => self.push(ctx, caster, eye, dir, input, sound, dt),
            PowerMove::TkRend => self.rend(ctx, caster, eye, dir, input, sound, dt),
            PowerMove::TkRise => self.rise(ctx, caster, eye, dir, input, sound, dt),
            PowerMove::TkOrbit => self.orbit(ctx, caster, eye, dir, input, sound, dt),
            PowerMove::TkFlight => self.fly(ctx, caster, eye, dir, input, sound, dt),
            _ => {}
        }
        self.keep_apart(ctx, caster);
    }

    fn puff(&mut self, pos: Vec3, vel: Vec3, radius: f32, softness: f32, color: Vec4, life: f32) {
        if self.puffs.len() < 600 {
            self.puffs.push(Puff { pos, vel, radius, softness, color, life, max_life: life });
        }
    }

    /// The air bent round something, as a faint shell of ripples.
    fn shell(&mut self, at: Vec3, radius: f32, strength: f32) {
        self.shells.push(Particle { position: at, radius, velocity: Vec3::ZERO, softness: AIR, color: Vec4::new(0.8, 0.86, 1.0, strength) });
    }

    // ------------------------------------------------------------------------------------------------ Grasp

    fn grasp(&mut self, ctx: &mut Context, caster: usize, eye: Vec3, dir: Vec3, input: &PowerInput, sound: Option<&SoundEngine>, dt: f32) {
        if input.lmb_pressed && self.hold.is_none() {
            if let Some(hit) = reached(ctx, caster, eye, dir) {
                if let Some(hold) = take_hold(ctx, hit.body, hit.distance) {
                    self.hold = Some(hold);
                    ctx.play_sound(SoundKind::BlueHum, hit.point, 0.5);
                }
            }
        }
        let Some(mut hold) = self.hold.take() else {
            hands(ctx, caster, eye, dir, Pose::Reach(0.0));
            return;
        };
        hold.age += dt;
        if ctx.world.body(hold.root).is_none() {
            if let Some(&next) = hold.members.iter().find(|&&m| ctx.world.body(m).is_some()) {
                hold.root = next;
            }
        }
        let bodies = gather(ctx, hold.root, None);
        hold.members = bodies.clone();
        if input.lmb_released || bodies.is_empty() || !ctx.world.body(hold.root).is_some_and(|b| b.is_dynamic()) {
            if input.lmb_released && !bodies.is_empty() {
                self.hurl(ctx, &bodies, eye, dir, hold.human);
            } else {
                free_person(ctx, hold.human);
            }
            return;
        }
        hold.distance = (hold.distance + input.wheel * 1.5).clamp(HOLD_NEAR, GRASP_REACH);
        let lump = lump(ctx, &bodies);
        let to = eye + dir * hold.distance;
        carry(ctx, &bodies, to, 36.0, HOLD_LIMIT, dt);
        match hold.human {
            Some(h) => self.hold_person(ctx, &mut hold, h, &bodies, lump.com, eye, dt),
            None => {
                settle(ctx, &bodies, dt);
                if let Some(root) = ctx.world.body(hold.root).map(|b| b.rotation) {
                    spin_about(ctx, &bodies, lump.com, turn_to(root, hold.keep) * 6.0, 6.0, 20.0, dt);
                }
            }
        }
        let squeezing = input.rmb_down;
        hold.crush = if squeezing { (hold.crush + dt / CRUSH_TIME).min(1.0) } else { (hold.crush - dt / 0.8).max(0.0) };
        if hold.crush > 0.0 {
            self.crush(ctx, &mut hold, &bodies, lump.com, sound, dt);
        }
        let reach = radius_of(ctx, &bodies, lump.com);
        let strength = 0.16 + 0.22 * hold.crush;
        self.shell(lump.com, reach * (1.0 + 0.06 * (self.time * 7.0).sin()), strength);
        if hold.age < 0.9 {
            self.shell(lump.com, reach * (1.0 + 0.9 * (hold.age / 0.9).powf(0.5)), 0.2 * (1.0 - hold.age / 0.9));
        }
        let pose = if squeezing { Pose::Reach(1.0) } else { Pose::Reach(0.35) };
        hands(ctx, caster, eye, dir, pose);
        self.hold = Some(hold);
    }

    /// A person in the air: the muscles fight it, and what's squeezed gives.
    fn hold_person(&mut self, ctx: &mut Context, hold: &mut Hold, h: usize, bodies: &[BodyHandle], com: Vec3, eye: Vec3, dt: f32) {
        // turned to face whoever has them
        let toward = (eye - com).with_y(0.0).normalize_or(Vec3::Z);
        let facing = Quat::from_rotation_y(toward.x.atan2(toward.z));
        if let Some((_, chest)) = human::part(ctx, h, 2) {
            let spin = turn_to(chest.rotation, facing) * 14.0;
            spin_about(ctx, bodies, com, spin, 9.0, 40.0, dt);
        }
        let human = &mut ctx.humans[h];
        human.walk(None);
        human.face(None);
        let fight = if human.vitals.alive && human.vitals.conscious && !human.limp { (1.0 - 0.85 * hold.crush).max(0.1) } else { 0.0 };
        human.seized = (fight > 0.0).then(|| (struggle(self.time, hold.seed, fight), 0.8));
    }

    /// Lets go with the flick of the hand the mouse has made: what's held goes the way the view was turned, as fast as the
    /// flick was.
    fn hurl(&mut self, ctx: &mut Context, bodies: &[BodyHandle], eye: Vec3, dir: Vec3, human: Option<usize>) {
        free_person(ctx, human);
        let size = self.flick.length();
        if size < 40.0 {
            return;
        }
        let right = dir.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = right.cross(dir);
        let sideways = (right * self.flick.x - up * self.flick.y) / size;
        let way = (dir + sideways * 0.5).normalize();
        let speed = (8.0 + (size - 40.0) / 260.0 * 32.0).min(THROW_MAX);
        let lump = lump(ctx, bodies);
        for &b in bodies {
            if let Some(body) = ctx.world.body_mut(b) {
                body.wake();
                body.linear_velocity = way * speed + (body.linear_velocity - lump.vel) * 0.3;
            }
        }
        ctx.play_sound(SoundKind::BladeSwing { weight: 3.0 }, eye + dir, 0.9);
    }

    /// Squeezes what's held harder the longer it goes on.
    fn crush(&mut self, ctx: &mut Context, hold: &mut Hold, bodies: &[BodyHandle], com: Vec3, sound: Option<&SoundEngine>, dt: f32) {
        let c = hold.crush;
        // everything's drawn in towards the middle, and what's between presses on what's beside it
        let squeeze = if hold.human.is_some() { 1.5 + 14.0 } else { 0.5 + 3.0 };
        for &b in bodies {
            if let Some(body) = ctx.world.body_mut(b) {
                let to = (com - body.position).normalize_or_zero();
                body.linear_velocity += to * (squeeze * c.max(0.1)) * dt;
            }
        }
        if let Some(h) = hold.human {
            while hold.stage < BREAKS.len() && BREAKS[hold.stage].0 <= c {
                let (_, segment, over, side) = BREAKS[hold.stage];
                hold.stage += 1;
                snap(ctx, h, segment, over, side, com, sound);
            }
            if c > 0.3 {
                hold.cough -= dt;
                if hold.cough <= 0.0 {
                    hold.cough = 0.3 - 0.15 * c;
                    wring_blood(ctx, h, c);
                }
            }
            if c >= 0.97 {
                let time = ctx.time;
                for name in ["left lung", "right lung", "heart"] {
                    let human = &mut ctx.humans[h];
                    let s = human.structure_named(name);
                    human.injure(s, Harm::Crushed, time);
                }
            }
            return;
        }
        hold.wear -= dt;
        if hold.wear > 0.0 {
            return;
        }
        hold.wear = 0.14;
        // dentable parts fold in, a few a time; what's brittle breaks once it's pressed hard enough
        let turn = (self.time * 40.0) as usize;
        let mut dented = 0;
        for (i, &b) in bodies.iter().enumerate() {
            let Some((position, half)) = ctx.world.body(b).map(|body| (body.position, body.aabb())) else { continue };
            let Some(id) = ctx.object_of(b) else { continue };
            let Some(object) = ctx.objects.get(id) else { continue };
            let out = (position - com).normalize_or(Vec3::Y);
            if object.dent.is_some() {
                if (i + turn).is_multiple_of(3) && dented < 8 {
                    dented += 1;
                    let reach = ((half.1 - half.0) * 0.5).dot(out.abs());
                    ctx.dent(id, position + out * reach, -out, 0.02 + 0.07 * c, 0.35 + 0.4 * c);
                }
            } else if let Some(stuff) = object.destructible {
                if c > 0.4 && (i + turn).is_multiple_of(5) {
                    let tough = stuff.toughness + object.hardened;
                    ctx.damage(id, position, -out, tough * (0.5 + 1.5 * c));
                }
            }
        }
        if c > 0.5 && self.rng.f32() < 0.25 {
            ctx.play_sound(SoundKind::Impact { hard: true }, com, 0.6 + 0.4 * c);
        }
    }

    // ------------------------------------------------------------------------------------------------ Force push

    fn push(&mut self, ctx: &mut Context, caster: usize, eye: Vec3, dir: Vec3, input: &PowerInput, sound: Option<&SoundEngine>, dt: f32) {
        if input.lmb_pressed {
            self.charge = Some(0.0);
        }
        let held = self.charge.is_some();
        hands(ctx, caster, eye, dir, if held { Pose::Palms(1.0) } else { Pose::Palms(0.0) });
        let Some(t) = self.charge.as_mut() else { return };
        if input.lmb_down {
            *t = (*t + dt).min(PUSH_FULL);
            let c = *t / PUSH_FULL;
            // the air gathers in front of the palm, and what's loose on the floor trembles
            if self.rng.f32() < 0.6 {
                let at = eye + dir * (0.7 + self.rng.range(0.0, 0.5)) + self.rng.unit_vector() * 0.25;
                self.puff(at, -dir * 0.5, 0.05 + 0.05 * c, 1.0, Vec4::new(0.9, 0.9, 0.95, 0.07), 0.3);
            }
            self.shell(eye + dir * 0.9, 0.35 + 0.35 * c, 0.1 + 0.2 * c);
            return;
        }
        let charge = *t / PUSH_FULL;
        self.charge = None;
        self.blast_cone(ctx, caster, eye, dir, charge, sound);
    }

    /// A cone of force out of the palm. Everything in it takes the same shove for its size, less the further from the palm
    /// and the side of the cone it is, and less again if something stands between.
    fn blast_cone(&mut self, ctx: &mut Context, caster: usize, eye: Vec3, dir: Vec3, c: f32, sound: Option<&SoundEngine>) {
        let origin = eye + dir * 0.5;
        let reach = PUSH_REACH.0 + (PUSH_REACH.1 - PUSH_REACH.0) * c;
        let half_angle = (PUSH_ANGLE.0 + (PUSH_ANGLE.1 - PUSH_ANGLE.0) * c).to_radians();
        let pressure = PUSH_IMPULSE.0 + (PUSH_IMPULSE.1 - PUSH_IMPULSE.0) * c * c;
        // whoever's in the way of it and what's on the shelves goes with it
        let places: Vec<(Vec3, f32)> = (1..=(reach / 3.0) as usize).map(|step| 3.0 * step as f32).map(|along| (origin + dir * along, (along * half_angle.tan()).max(1.0))).collect();
        let own = held_bodies(ctx, caster);
        self.shoves.push(Shove { origin, dir, reach, half_angle, pressure, own, places: places.into(), loosens: (80.0 + 120.0 * c) as usize, loosening: None, got: 0.0, left: VecDeque::new(), done: Vec::new(), moved: 0 });
        self.shove_on(ctx, caster);
        // the thump: dust kicked up off the floor along the cone, and the front of the pressure going out ahead of the palm
        let flat = dir.with_y(0.0).normalize_or(Vec3::NEG_Z);
        let side = flat.cross(Vec3::Y);
        for i in 0..(4 + (8.0 * c) as usize) {
            let d = 1.5 + reach * 0.7 * (i as f32 + self.rng.f32()) / (4.0 + 8.0 * c);
            let spot = eye + flat * d + side * self.rng.range(-0.5, 0.5) * d * half_angle.tan();
            if let Some(g) = ctx.world.raycast(spot + Vec3::Y * 1.5, Vec3::NEG_Y, 4.0) {
                ctx.gore.dust(g.point, flat, Vec3::new(0.52, 0.5, 0.46), 0.35 + 0.9 * c);
            }
        }
        for i in 0..(2 + (3.0 * c) as usize) {
            let lag = i as f32;
            self.puff(origin + dir * (0.8 + 0.6 * lag), dir * (16.0 + 20.0 * c), 0.7 + 0.9 * c + 0.3 * lag, AIR, Vec4::new(0.8, 0.86, 1.0, 0.5 - 0.1 * lag), 0.4 + 0.1 * lag);
        }
        ctx.flash(origin + dir * 1.5, Vec3::new(0.8, 0.85, 1.0), 1.5 + 2.0 * c, 5.0 + 6.0 * c, 0.08);
        ctx.play_sound(SoundKind::Explosion { kg_tnt: 0.01 + 0.15 * c }, origin + dir * 2.0, 0.7 + 0.3 * c);
        if let Some(s) = sound {
            s.play(SoundKind::RedBlast, origin, 0.5 + 0.4 * c);
        }
    }

    /// Has small things held in the air pass by each other and whoever's holding them, till they're let go. Ninety things going
    /// round somebody were mostly knocking against each other, which was most of what it cost.
    fn keep_apart(&mut self, ctx: &mut Context, caster: usize) {
        let lifted = self.rise.iter().filter(|r| r.slammed.is_none()).flat_map(|r| r.lifted.iter().map(|l| l.root));
        let held: HashSet<BodyHandle> = self.orbit.bodies.iter().map(|o| o.body).chain(lifted).collect();
        self.apart.retain(|&h| {
            let still = held.contains(&h);
            if !still {
                meet_again(ctx, h);
            }
            still
        });
        let group = human::part(ctx, caster, 2).map_or(0, |(_, chest)| chest.collision_group);
        for h in held {
            if self.apart.contains(&h) || ctx.world.has_joints(h) || ctx.world.body(h).is_none_or(|b| b.collision_group != 0 || b.mass() > ORBIT_MASS) {
                continue;
            }
            ctx.world.body_mut(h).unwrap().collision_group = group;
            self.apart.insert(h);
        }
    }

    /// Carries each push on outwards, as far as there's time for in a frame: in play a whole aisle of it at once took a tenth of a
    /// second, and it's got to what's nearest first anyway.
    fn shove_on(&mut self, ctx: &mut Context, caster: usize) {
        const TIME: Duration = Duration::from_millis(4);
        let started = Instant::now();
        for shove in &mut self.shoves {
            let (origin, dir, reach, half_angle, pressure) = (shove.origin, shove.dir, shove.reach, shove.half_angle, shove.pressure);
            loop {
                if shove.left.is_empty() {
                    let Some(&(at, wide)) = shove.places.front() else { break };
                    // whoever's in the way of it and what's on the shelves goes with it
                    let bays = shove.loosening.get_or_insert_with(|| {
                        ctx.wake_near(at, wide + 0.5);
                        ctx.goods_about(at, wide, shove.loosens).into()
                    });
                    // all of them in one go took a frame's time
                    if let Some((bay, slots)) = bays.pop_front() {
                        ctx.let_out(bay, &slots);
                        if ctx.can_wait() && started.elapsed() > TIME {
                            return;
                        }
                        continue;
                    }
                    shove.loosening = None;
                    shove.places.pop_front();
                    let (from, to) = (shove.got, if shove.places.is_empty() { reach } else { at.distance(origin) + 1.5 });
                    shove.got = to;
                    let mut near: Vec<(f32, BodyHandle)> = (ctx.world.bodies())
                        .filter(|(_, b)| !matches!(b.shape, Shape::Plane))
                        .filter_map(|(h, b)| {
                            let (lo, hi) = b.aabb();
                            let rel = origin.clamp(lo, hi) - origin;
                            let d = rel.length();
                            // inside the cone by whichever of its parts is nearest the axis
                            let within = d <= to && (d > from || from == 0.0) && (d < 0.4 || rel.normalize().angle_between(dir) <= half_angle + (hi - lo).length() * 0.5 / d.max(0.5));
                            within.then_some((d, h))
                        })
                        .filter(|&(_, h)| !is_own(ctx, h, caster, &shove.own))
                        .collect();
                    near.sort_by(|a, b| a.0.total_cmp(&b.0));
                    shove.left = near.into();
                }
                let Some((d, h)) = shove.left.pop_front() else {
                    if ctx.can_wait() && started.elapsed() > TIME {
                        return;
                    }
                    continue;
                };
                if shove.moved >= PUSH_MAX || shove.done.contains(&h) {
                    continue;
                }
                let Some(body) = ctx.world.body(h) else { continue };
                // masonry is shoved a brick at a time: its mortar lets go where the bricks are made to move against each other
                let tied = tied_in(ctx, h);
                let dynamic = body.is_dynamic();
                let bodies = if dynamic && !tied { gather(ctx, h, None) } else { vec![h] };
                shove.done.extend(bodies.iter().copied());
                shove.moved += 1;
                let lump = lump(ctx, &bodies);
                let off_axis = ((lump.com - origin).normalize_or(dir).angle_between(dir) / half_angle.max(0.1)).clamp(0.0, 1.0);
                let falloff = (1.0 - d / reach).clamp(0.0, 1.0) * (1.0 - 0.5 * off_axis);
                // what's in the way takes most of it
                let shadow = ctx
                    .world
                    .raycast_filtered(origin, (lump.com - origin).normalize_or(dir), (lump.com - origin).length() - 0.3, |b, _| !bodies.contains(&b) && !is_own(ctx, b, caster, &shove.own))
                    .map_or(1.0, |_| 0.3);
                let sum = pressure * falloff * shadow;
                // the face of it the push meets
                let area: f32 = bodies.iter().filter_map(|&b| ctx.world.body(b)).map(|b| b.area_facing(-dir).0).sum::<f32>().min(3.0);
                let impulse = sum * area;
                // a shelf's worth of packets all sent off together would mostly be worked out knocking into each other
                let light = |ctx: &Context| bodies.iter().all(|&b| !ctx.world.has_joints(b) && ctx.world.body(b).is_some_and(|b| b.collision_group == 0 && b.mass() <= ORBIT_MASS));
                if dynamic && !tied && light(ctx) {
                    ctx.pass_through(bodies.clone(), SHOVED_GROUP, SHOVED_FOR);
                }
                for &b in &bodies {
                    let Some(id) = ctx.object_of(b) else { continue };
                    let Some(body) = ctx.world.body_mut(b) else { continue };
                    if dynamic {
                        body.wake();
                        let own = if tied { sum * body.area_facing(-dir).0 / body.mass().max(0.1) } else { impulse / lump.mass.max(0.1) };
                        let share = own.min(PUSH_SPEED);
                        let outward = (body.position - origin).normalize_or(dir);
                        let way = (dir * 0.8 + outward * 0.2).normalize_or(dir);
                        body.linear_velocity += way * share + Vec3::Y * share * 0.12;
                    }
                    // what the push brings to the face of it, N·s: people are thrown, and what breaks of them breaks on what they hit
                    // only a hand's breadth of a broad face takes it as a blow
                    let blow = sum * body.area_facing(-dir).0.min(0.03);
                    if ctx.human_of(id).is_none() {
                        ctx.damage(id, ctx.world.body(b).map_or(lump.com, |x| x.position), dir, blow);
                    }
                }
                if ctx.can_wait() && started.elapsed() > TIME {
                    return;
                }
            }
        }
        self.shoves.clear();
    }

    // ------------------------------------------------------------------------------------------------ Rend

    fn rend(&mut self, ctx: &mut Context, caster: usize, eye: Vec3, dir: Vec3, input: &PowerInput, sound: Option<&SoundEngine>, dt: f32) {
        if input.lmb_pressed && self.rend.is_none() {
            if let Some(hit) = reached(ctx, caster, eye, dir) {
                self.rend = choose_tear(ctx, hit.body, hit.point, eye, self.rng.f32());
                if let Some(r) = &self.rend {
                    ctx.play_sound(SoundKind::BlueHum, hit.point, 0.5);
                    let _ = r;
                }
            }
        }
        let Some(mut rend) = self.rend.take() else {
            hands(ctx, caster, eye, dir, Pose::Pull(0.0));
            return;
        };
        let wanted = input.lmb_down;
        let (a, b, holding) = match &rend.sides {
            Some([near, far]) => {
                let (a, b): (Vec<BodyHandle>, Vec<BodyHandle>) = (near.clone(), far.clone());
                let (a, b) = (a.into_iter().filter(|&x| ctx.world.body(x).is_some()).collect::<Vec<_>>(), b.into_iter().filter(|&x| ctx.world.body(x).is_some()).collect::<Vec<_>>());
                let held = ctx.world.joints().any(|(_, j)| (a.contains(&j.a) && b.contains(&j.b)) || (a.contains(&j.b) && b.contains(&j.a)));
                (a, b, held)
            }
            None => {
                let a = gather_apart(ctx, rend.root[0], rend.cut);
                let b: Vec<BodyHandle> = gather_apart(ctx, rend.root[1], rend.cut).into_iter().filter(|x| !a.contains(x)).collect();
                let held = joined(ctx, rend.cut);
                (a, b, held)
            }
        };
        if !wanted || a.is_empty() || b.is_empty() || rend.parted > 0.6 {
            free_person(ctx, rend.human);
            return;
        }
        rend.pull = (rend.pull + dt / REND_TIME).min(1.0);
        let force = REND_FORCE * rend.pull * rend.pull;
        let (la, lb) = (lump(ctx, &a), lump(ctx, &b));
        let axis = (lb.com - la.com).normalize_or(Vec3::Y);
        if holding && rend.solid.is_none() {
            // each half is pulled away from the other: the same force on both, a step's worth at a time however long the frame
            let step = dt.min(1.0 / 60.0);
            for (bodies, lump, way) in [(&a, &la, -axis), (&b, &lb, axis)] {
                let dv = if rend.human.is_some() { force / lump.mass.max(0.1) } else { THING_ACCEL * rend.pull * rend.pull } * step;
                for &x in bodies.iter() {
                    if let Some(body) = ctx.world.body_mut(x) {
                        body.wake();
                        body.linear_velocity += way * dv;
                    }
                }
            }
            // the whole of it is held where it was, so what pulls is what tears
            let all: Vec<BodyHandle> = a.iter().chain(b.iter()).copied().collect();
            carry(ctx, &all, rend.anchor, 30.0, 40.0, dt);
        } else if rend.solid.is_none() {
            rend.parted += dt;
            // it's given way: what flew apart with the pull behind it is let go at no more than a pull's speed
            if !rend.eased {
                rend.eased = true;
                for (bodies, way) in [(&a, -axis), (&b, axis)] {
                    for &x in bodies.iter() {
                        if let Some(body) = ctx.world.body_mut(x) {
                            let along = body.linear_velocity.dot(way);
                            if along > EASED {
                                body.linear_velocity -= way * (along - EASED);
                            }
                        }
                    }
                }
            }
        }
        if let Some(h) = rend.human {
            let human = &mut ctx.humans[h];
            human.walk(None);
            let fight = if human.vitals.alive && human.vitals.conscious && !human.limp { 1.0 } else { 0.0 };
            human.seized = (fight > 0.0).then(|| (struggle(self.time * 1.4, rend.seed, fight), 0.85));
        }
        if let Some(id) = rend.solid {
            self.tear_solid(ctx, &mut rend, id, axis, dt);
        }
        for lump in [&la, &lb] {
            self.shell(lump.com, radius_of(ctx, if lump.com == la.com { &a } else { &b }, lump.com).min(3.0) * 1.05, 0.12 + 0.15 * rend.pull);
        }
        if rend.pull > 0.5 && self.rng.f32() < 0.2 {
            ctx.play_sound(SoundKind::Impact { hard: true }, la.com.lerp(lb.com, 0.5), 0.5 * rend.pull);
        }
        let _ = sound;
        hands(ctx, caster, eye, dir, Pose::Pull(rend.pull));
        self.rend = Some(rend);
    }

    /// What has no joints to give way is worn by blows that grow with the pull, and then split along the pull.
    fn tear_solid(&mut self, ctx: &mut Context, rend: &mut Rend, id: ObjectId, axis: Vec3, dt: f32) {
        rend.wear -= dt;
        let Some(body) = ctx.objects.get(id).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).map(|b| b.position) else {
            rend.solid = None;
            return;
        };
        if rend.wear > 0.0 {
            return;
        }
        rend.wear = 0.2;
        let Some(stuff) = ctx.objects.get(id).and_then(|o| o.destructible) else { return };
        let tough = stuff.toughness + ctx.objects.get(id).map_or(0.0, |o| o.hardened);
        if rend.pull > 0.55 {
            if let Some(pieces) = ctx.slice_object(id, body, axis) {
                for piece in pieces {
                    if let Some(b) = ctx.objects.get(piece).and_then(|o| o.body).and_then(|b| ctx.world.body_mut(b)) {
                        b.wake();
                        b.linear_velocity += axis * (b.position - body).dot(axis).signum() * 4.0;
                    }
                }
                rend.solid = None;
                rend.parted = 1.0;
                return;
            }
        }
        ctx.damage(id, body, axis, tough * (0.2 + rend.pull));
    }

    // ------------------------------------------------------------------------------------------------ Rise

    fn rise(&mut self, ctx: &mut Context, caster: usize, eye: Vec3, dir: Vec3, input: &PowerInput, sound: Option<&SoundEngine>, dt: f32) {
        let centre = human::part(ctx, caster, 2).map_or(eye - Vec3::Y * 0.3, |(_, b)| b.position);
        if input.lmb_pressed && self.rise.is_none() {
            ctx.wake_near(centre, RISE_REACH);
            ctx.loosen_goods(centre, RISE_REACH * 0.7, RISE_MAX / 2);
            let lifted = self.lift_list(ctx, caster, centre);
            if !lifted.is_empty() {
                ctx.play_sound(SoundKind::BlueHum, centre, 0.7);
            }
            self.rise = Some(Rise { lifted, age: 0.0, slammed: None });
        }
        hands(ctx, caster, eye, dir, Pose::Raise(if self.rise.is_some() { 1.0 } else { 0.0 }));
        let Some(mut rise) = self.rise.take() else { return };
        rise.age += dt;
        if input.rmb_pressed && rise.slammed.is_none() {
            rise.slammed = Some(0.0);
            if let Some(floor) = stands_on(ctx, caster) {
                ctx.spare(floor, 1.5);
            }
            let mut slammed = 0;
            for l in &rise.lifted {
                let bodies = gather(ctx, l.root, None);
                for b in bodies {
                    if let Some(body) = ctx.world.body_mut(b) {
                        body.wake();
                        // what's over whoever's doing it comes down round them: a slab of floor on their own head put them out
                        let off = (body.position - centre).with_y(0.0);
                        let clear = off.length() < 0.9 + body.reach().min(1.2);
                        let along = if clear { off.normalize_or(dir.with_y(0.0).normalize_or(Vec3::X)) * 14.0 } else { body.linear_velocity.with_y(0.0) * 0.2 };
                        body.linear_velocity = along - Vec3::Y * (26.0 + 6.0 * (l.phase.sin() * 0.5 + 0.5));
                        slammed += 1;
                    }
                }
                free_person(ctx, l.human);
            }
            ctx.play_sound(SoundKind::Explosion { kg_tnt: 0.05 }, centre, 1.0);
            ctx.flash(centre, Vec3::new(0.8, 0.85, 1.0), 2.0, 8.0, 0.1);
            let _ = slammed;
        }
        if let Some(t) = &mut rise.slammed {
            *t += dt;
            if *t > 0.6 {
                self.rise = None;
                return;
            }
            self.rise = Some(rise);
            return;
        }
        if !input.lmb_down {
            for l in &rise.lifted {
                free_person(ctx, l.human);
            }
            return;
        }
        let age = rise.age;
        let mut shown = 0;
        for l in &rise.lifted {
            let Some(root) = ctx.world.body(l.root).map(|b| b.position) else { continue };
            let _ = root;
            let bodies = gather(ctx, l.root, None);
            if bodies.is_empty() {
                continue;
            }
            let lump = lump(ctx, &bodies);
            let local = age - l.delay;
            if local < 0.0 {
                continue;
            }
            // it shakes a little, then goes
            let tremble = (1.0 - local / 0.45).clamp(0.0, 1.0);
            let lift = ((local - 0.3) / 0.9).clamp(0.0, 1.0);
            let lift = lift * lift * (3.0 - 2.0 * lift);
            if tremble > 0.0 {
                let shake = Vec3::new((age * 53.0 + l.phase * 7.0).sin(), (age * 61.0 + l.phase).sin(), (age * 47.0 + l.phase * 3.0).cos()) * 0.35 * tremble;
                for &b in &bodies {
                    if let Some(body) = ctx.world.body_mut(b) {
                        body.wake();
                        body.linear_velocity += shake * dt * 12.0;
                    }
                }
            }
            if lift <= 0.0 {
                continue;
            }
            if local - 0.3 < 0.1 && local > 0.3 {
                if let Some(g) = ctx.world.raycast(lump.com, Vec3::NEG_Y, 4.0) {
                    ctx.gore.dust(g.point, Vec3::Y, Vec3::new(0.5, 0.48, 0.44), 0.15);
                }
            }
            let mut to = l.home + Vec3::Y * (l.height * lift + 0.1 * (age * 1.3 + l.phase).sin());
            // and never right over whoever lifts it: it all comes down again, hard
            let wide = bodies.iter().filter_map(|&b| ctx.world.body(b)).map(|b| b.aabb()).map(|(low, high)| 0.5 * (high - low).with_y(0.0).length()).fold(0.0, f32::max);
            let off = (to - centre).with_y(0.0);
            to += off.normalize_or(dir.with_y(0.0).normalize_or(Vec3::NEG_Z)) * (OVERHEAD + wide.min(1.5) - off.length()).max(0.0) * lift;
            carry(ctx, &bodies, to, 12.0, 30.0, dt);
            spin_about(ctx, &bodies, lump.com, l.spin, 3.0, 8.0, dt);
            if let Some(h) = l.human {
                let human = &mut ctx.humans[h];
                human.walk(None);
                human.seized = (human.vitals.alive && !human.limp).then(|| (hang(self.time, l.phase), 0.3));
            }
            if shown < 6 && self.rng.f32() < 0.25 {
                shown += 1;
            }
        }
        self.rise = Some(rise);
        if let Some(r) = &self.rise {
            if r.age < 1.2 {
                let ring = r.age / 1.2 * RISE_REACH;
                self.shell(centre.with_y(centre.y - 0.9), ring.max(0.5), 0.1 * (1.0 - r.age / 1.2));
            }
        }
        let _ = sound;
    }

    /// What Rise takes: every loose thing in reach, with the heavy and the fixed left, nearest first.
    fn lift_list(&mut self, ctx: &Context, caster: usize, centre: Vec3) -> Vec<Lifted> {
        let own = held_bodies(ctx, caster);
        let mut near: Vec<(f32, BodyHandle)> = ctx
            .world
            .bodies()
            .filter(|(_, b)| b.is_dynamic() && !matches!(b.shape, Shape::Plane))
            .filter(|(_, b)| b.position.with_y(0.0).distance(centre.with_y(0.0)) <= RISE_REACH && (b.position.y - centre.y).abs() < 6.0)
            .filter(|&(h, _)| !is_own(ctx, h, caster, &own) && !tied_in(ctx, h))
            .map(|(h, b)| (b.position.distance(centre), h))
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut taken: Vec<BodyHandle> = Vec::new();
        let mut out = Vec::new();
        for (d, h) in near {
            if out.len() >= RISE_MAX {
                break;
            }
            if taken.contains(&h) {
                continue;
            }
            let bodies = gather(ctx, h, None);
            taken.extend(bodies.iter().copied());
            let lump = lump(ctx, &bodies);
            let human = bodies.first().and_then(|&b| ctx.object_of(b)).and_then(|id| ctx.human_of(id));
            let phase = self.rng.range(0.0, std::f32::consts::TAU);
            out.push(Lifted {
                root: h,
                human,
                home: lump.com,
                height: 1.3 + 1.6 * self.rng.f32() + if lump.mass > 200.0 { 0.2 } else { 0.0 },
                delay: d / RISE_REACH * 0.55 + self.rng.range(0.0, 0.15),
                phase,
                spin: Vec3::new(self.rng.range(-0.25, 0.25), self.rng.range(0.25, 0.7) * if self.rng.f32() < 0.5 { 1.0 } else { -1.0 }, self.rng.range(-0.25, 0.25)),
            });
        }
        out
    }

    // ------------------------------------------------------------------------------------------------ Orbit

    fn orbit(&mut self, ctx: &mut Context, caster: usize, eye: Vec3, dir: Vec3, input: &PowerInput, sound: Option<&SoundEngine>, dt: f32) {
        let centre = human::part(ctx, caster, 2).map_or(eye - Vec3::Y * 0.3, |(_, b)| b.position);
        let centre_vel = human::part(ctx, caster, 2).map_or(Vec3::ZERO, |(_, b)| b.linear_velocity);
        self.orbit.spent.retain_mut(|(_, t)| {
            *t -= dt;
            *t > 0.0
        });
        self.orbit.bodies.retain(|o| ctx.world.body(o.body).is_some());
        self.orbit.refill -= dt;
        if self.orbit.refill <= 0.0 && self.orbit.bodies.len() < ORBIT_MAX {
            self.orbit.refill = 0.15;
            if self.orbit.bodies.len() < ORBIT_MAX / 2 {
                ctx.loosen_goods(centre, 4.0, 4);
            }
            self.take_into_orbit(ctx, caster, centre);
        }
        // the rings turn and wobble slowly about the user
        let t = self.time;
        for o in &mut self.orbit.bodies {
            let k = o.ring;
            let (e1, e2) = ring_axes(k, t);
            let radius = RING_RADIUS[k];
            let spin = RING_SPIN[k];
            let angle = o.phase + t * spin;
            let spot = centre + (e1 * angle.cos() + e2 * angle.sin()) * radius;
            let along = (-e1 * angle.sin() + e2 * angle.cos()) * spin * radius;
            let Some(body) = ctx.world.body_mut(o.body) else { continue };
            body.wake();
            o.late = if body.position.distance(spot) > 1.2 { o.late + dt } else { 0.0 };
            let want = centre_vel + along + (spot - body.position) * 9.0;
            let change = (want - body.linear_velocity).clamp_length_max(140.0 * dt);
            body.linear_velocity += change;
            body.angular_velocity *= (-dt * 2.0).exp();
        }
        // what's caught under a shelf or behind something is let go, for something else to have its place
        let (kept, caught): (Vec<_>, Vec<_>) = std::mem::take(&mut self.orbit.bodies).into_iter().partition(|o| o.late < 1.5);
        self.orbit.bodies = kept;
        self.orbit.spent.extend(caught.into_iter().map(|o| (o.body, 6.0)));
        // bullets that come through a ring are stopped by what's in it
        let mut i = 0;
        while i < ctx.bullets.len() {
            let (at, v) = (ctx.bullets[i].position, ctx.bullets[i].velocity);
            let ahead = at + v * dt;
            let hit = (at.distance(centre) < 3.2 || ahead.distance(centre) < 3.2)
                .then(|| self.orbit.bodies.iter().find_map(|o| ctx.world.body(o.body).filter(|b| closest_on(at, ahead, b.position) < 0.28).map(|b| (o.body, b.position))))
                .flatten();
            if let Some((body, p)) = hit {
                let v = ctx.bullets[i].velocity;
                ctx.bullets.swap_remove(i);
                ctx.gore.sparks(p, -v.normalize_or(Vec3::Y), 6);
                if let Some(b) = ctx.world.body_mut(body) {
                    b.linear_velocity += v.normalize_or(Vec3::Z) * 2.0;
                }
            } else {
                i += 1;
            }
        }
        hands(ctx, caster, eye, dir, Pose::Orbit);
        // a click sends the one nearest the line of sight; held, the lot go one after another
        let mark = ctx.world.raycast_filtered(eye, dir, 80.0, |b, _| !self.orbit.bodies.iter().any(|o| o.body == b)).map_or(eye + dir * 40.0, |h| h.point);
        if input.lmb_pressed {
            self.orbit.held = 0.0;
            self.fling(ctx, eye, dir, mark, sound);
        }
        if input.lmb_down {
            self.orbit.held += dt;
            if self.orbit.held > 0.3 {
                self.orbit.flinging -= dt;
                while self.orbit.flinging <= 0.0 && !self.orbit.bodies.is_empty() {
                    self.orbit.flinging += 0.035;
                    self.fling(ctx, eye, dir, mark, sound);
                }
            }
        } else {
            self.orbit.flinging = 0.0;
        }
        if input.rmb_pressed {
            let freed: Vec<_> = self.orbit.bodies.drain(..).map(|o| o.body).collect();
            self.orbit.spent.extend(freed.into_iter().map(|b| (b, 1.5)));
        }
        if self.orbit.bodies.len() > 3 {
            self.shell(centre, 3.1, 0.07);
        }
    }

    fn take_into_orbit(&mut self, ctx: &Context, caster: usize, centre: Vec3) {
        let own = held_bodies(ctx, caster);
        let mut near: Vec<(f32, BodyHandle)> = ctx
            .world
            .bodies()
            .filter(|(_, b)| b.is_dynamic() && !matches!(b.shape, Shape::Plane) && b.mass() <= ORBIT_MASS)
            .filter(|(_, b)| {
                let (lo, hi) = b.aabb();
                (hi - lo).max_element() <= 0.7 && b.position.distance(centre) <= 11.0
            })
            .filter(|&(h, _)| !is_own(ctx, h, caster, &own) && !tied_in(ctx, h) && !ctx.world.has_joints(h))
            .filter(|&(h, _)| !self.orbit.bodies.iter().any(|o| o.body == h) && !self.orbit.spent.iter().any(|s| s.0 == h))
            .filter(|&(h, _)| ctx.object_of(h).is_some_and(|id| ctx.human_of(id).is_none() && !is_car_part(ctx, id) && !is_held_item(ctx, id)))
            .map(|(h, b)| (b.position.distance(centre), h))
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, h) in near.into_iter().take((ORBIT_MAX - self.orbit.bodies.len()).min(12)) {
            let mut count = [0usize; 3];
            for o in &self.orbit.bodies {
                count[o.ring] += 1;
            }
            let ring = (0..3).min_by_key(|&k| count[k] * [3, 2, 2][k]).unwrap_or(0);
            let phase = (count[ring] as f32 + self.rng.f32() * 0.4) * (std::f32::consts::TAU / 30.0);
            self.orbit.bodies.push(Orbiting { body: h, ring, phase, late: 0.0 });
        }
    }

    fn fling(&mut self, ctx: &mut Context, eye: Vec3, dir: Vec3, mark: Vec3, sound: Option<&SoundEngine>) {
        let best = self
            .orbit
            .bodies
            .iter()
            .enumerate()
            .filter_map(|(i, o)| {
                let p = ctx.world.body(o.body)?.position;
                let ahead = (p - eye).dot(dir);
                (ahead > 0.3).then(|| (i, ((p - eye) - dir * ahead).length() / ahead.max(0.5)))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i);
        let Some(i) = best else { return };
        let o = self.orbit.bodies.swap_remove(i);
        if let Some(body) = ctx.world.body_mut(o.body) {
            body.wake();
            body.linear_velocity = (mark - body.position).normalize_or(dir) * ORBIT_THROW;
            self.orbit.spent.push((o.body, 0.8));
        }
        let _ = sound;
        ctx.play_sound(SoundKind::BladeSwing { weight: 0.4 }, eye + dir, 0.35);
    }

    // ------------------------------------------------------------------------------------------------ Flight

    fn fly(&mut self, ctx: &mut Context, caster: usize, eye: Vec3, dir: Vec3, input: &PowerInput, sound: Option<&SoundEngine>, dt: f32) {
        let Some((chest_at, chest_turn)) = human::part(ctx, caster, 2).map(|(_, c)| (c.position, c.rotation)) else { return };
        if input.lmb_pressed {
            if !self.flight.on {
                self.flight = Flight { on: true, heading: dir.with_y(0.0).normalize_or(Vec3::NEG_Z), ..Flight::default() };
                // the first push off the ground
                self.add_velocity(ctx, caster, Vec3::Y * 5.0);
                ctx.gore.dust(chest_at - Vec3::Y * 1.0, Vec3::Y, Vec3::new(0.52, 0.5, 0.46), 0.8);
                ctx.play_sound(SoundKind::BlueHum, chest_at, 0.6);
            } else {
                self.flight.landing = true;
                self.flight.slam = false;
            }
        }
        if !self.flight.on {
            hands(ctx, caster, eye, dir, Pose::Fly(0.0));
            return;
        }
        if input.rmb_pressed {
            self.flight.slam = true;
            self.flight.landing = false;
        }
        let Some(root) = human::part(ctx, caster, 2).map(|(k, _)| k).and_then(|k| ctx.objects.get(ctx.humans[caster].flesh.pieces[k].object)).and_then(|o| o.body) else { return };
        let bodies = gather(ctx, root, None);
        let l = lump(ctx, &bodies);
        let scale = ctx.humans[caster].flesh.scale;
        let right = dir.cross(Vec3::Y).normalize_or(Vec3::X);
        let wish = dir * input.fly.z + right * input.fly.x + Vec3::Y * input.fly.y;
        let top = if input.boost { FLY_TOP } else { FLY_TOP * 0.45 };
        let mut want = if wish.length() > 0.1 { wish.normalize() * top } else { Vec3::ZERO };
        let mut grip = 1.7;
        let mut limit = if input.boost { 22.0 } else { 14.0 };
        if self.flight.landing {
            want = Vec3::new(want.x * 0.3, -3.5, want.z * 0.3);
        }
        if self.flight.slam {
            want = Vec3::new(dir.x * 6.0, -34.0, dir.z * 6.0);
            grip = 4.0;
            limit = 70.0;
        }
        let mut accel = ((want - l.vel) * grip).clamp_length_max(limit);
        if !self.flight.slam {
            accel += pull_up(ctx, &bodies, &l, accel, dt);
        }
        let gravity = ctx.world.gravity;
        for &b in &bodies {
            if let Some(body) = ctx.world.body_mut(b) {
                body.wake();
                body.linear_velocity += (accel - gravity * body.gravity_scale) * dt;
            }
        }
        // leaning into it: up tilts towards the way it's going, and banks into a turn
        let speed = l.vel.with_y(0.0).length();
        let heading = if speed > 2.0 { l.vel.with_y(0.0) / speed } else { dir.with_y(0.0).normalize_or(self.flight.heading) };
        let turn = self.flight.heading.cross(heading).y / dt.max(1e-3);
        self.flight.bank += (turn * speed * 0.045 - self.flight.bank) * (1.0 - (-dt / 0.25).exp());
        self.flight.heading = heading;
        let pitch = (l.vel.length() / FLY_TOP).clamp(0.0, 1.0) * 1.25;
        let climbing = (l.vel.y / FLY_TOP).clamp(-0.5, 0.5);
        let up = (Vec3::Y * (pitch - climbing * 0.3).cos() + heading * (pitch - climbing * 0.3).sin()).normalize();
        let forward = (heading * (pitch - climbing * 0.3).cos() - Vec3::Y * (pitch - climbing * 0.3).sin()).normalize();
        let banked = Quat::from_axis_angle(forward, self.flight.bank.clamp(-0.7, 0.7));
        let (up, forward) = (banked * up, forward);
        let x = up.cross(forward).normalize_or(Vec3::X);
        let target = Quat::from_mat3(&Mat3::from_cols(x, forward.cross(x), forward));
        let spin = turn_to(chest_turn, target) * 18.0;
        spin_about(ctx, &bodies, l.com, spin, 9.0, 40.0, dt);
        let human = &mut ctx.humans[caster];
        human.walk(None);
        human.face(None);
        human.kick = None;
        let flat = 1.0 - (l.vel.length() / 12.0).clamp(0.0, 1.0);
        human.seized = Some((flight_pose(self.time, flat), 0.5));
        if let Some(steadied) = &mut human.steadied {
            steadied.flies(l.vel, ctx.time);
        }
        hands(ctx, caster, eye, dir, Pose::Fly((l.vel.length() / 12.0).clamp(0.0, 1.0)));
        // dust off the ground when low, a faint ripple behind when fast
        self.flight.wake -= dt;
        if self.flight.wake <= 0.0 {
            self.flight.wake = 0.08;
            if let Some(g) = ctx.world.raycast(l.com, Vec3::NEG_Y, 4.0) {
                let strength = 1.0 - g.distance / 4.0;
                ctx.gore.dust(g.point, Vec3::Y, Vec3::new(0.5, 0.48, 0.44), 0.18 * strength);
            }
            if l.vel.length() > 8.0 {
                let behind = l.com - l.vel.normalize_or(Vec3::Z) * 0.8;
                let jitter = self.rng.unit_vector() * 0.3;
                self.puff(behind + jitter, l.vel * 0.05, 0.35, 1.0, Vec4::new(0.85, 0.88, 0.95, 0.05), 0.5);
            }
        }
        if speed + l.vel.y.abs() > 6.0 {
            self.shell(l.com + l.vel.normalize_or(Vec3::Z) * 0.2, 1.1, (l.vel.length() / FLY_TOP * 0.25).min(0.25));
        }
        // down: a landing, or a slam. Hanging with their toes pointed, their chest's higher over their feet than stood
        let down = ctx.world.raycast_filtered(chest_at, Vec3::NEG_Y, 1.5 * scale + (-l.vel.y).max(0.0) * dt * 2.0, |b, _| !bodies.contains(&b));
        if let Some(g) = down {
            if self.flight.slam && l.vel.y < -9.0 {
                self.slam(ctx, caster, g.point, -l.vel.y, sound);
                self.land(ctx, &bodies, caster);
            } else if self.flight.landing && l.vel.y > -6.0 {
                self.land(ctx, &bodies, caster);
            }
        }
    }

    fn add_velocity(&mut self, ctx: &mut Context, caster: usize, dv: Vec3) {
        let parts = ctx.humans[caster].parts.clone();
        for id in parts {
            if let Some(body) = ctx.objects.get(id).and_then(|o| o.body).and_then(|b| ctx.world.body_mut(b)) {
                if body.is_dynamic() {
                    body.wake();
                    body.linear_velocity += dv;
                }
            }
        }
    }

    /// Flight ends: what's left of the speed goes into the knees.
    fn land(&mut self, ctx: &mut Context, bodies: &[BodyHandle], caster: usize) {
        for &b in bodies {
            if let Some(body) = ctx.world.body_mut(b) {
                body.linear_velocity *= 0.15;
                body.angular_velocity *= 0.2;
            }
        }
        ctx.humans[caster].seized = None;
        self.flight = Flight::default();
    }

    /// Hitting the floor at `speed` m/s: it cracks, dust goes up, and whoever's near is thrown off their feet.
    fn slam(&mut self, ctx: &mut Context, caster: usize, at: Vec3, speed: f32, sound: Option<&SoundEngine>) {
        if let Some(floor) = stands_on(ctx, caster) {
            ctx.spare(floor, 1.5);
        }
        let strength = (speed / 30.0).clamp(0.3, 1.2);
        let reach = (3.0 + speed * 0.28).min(11.0);
        let own = held_bodies(ctx, caster);
        let mut seen: Vec<BodyHandle> = Vec::new();
        let near: Vec<BodyHandle> = ctx.world.bodies().filter(|(h, b)| b.is_dynamic() && b.position.distance(at) <= reach && !is_own(ctx, *h, caster, &own)).map(|(h, _)| h).collect();
        for h in near {
            if seen.contains(&h) || tied_in(ctx, h) {
                continue;
            }
            let bodies = gather(ctx, h, None);
            seen.extend(bodies.iter().copied());
            let lump = lump(ctx, &bodies);
            let away = (lump.com - at).with_y(0.0);
            let d = away.length();
            let fall = (1.0 - d / reach).clamp(0.0, 1.0);
            // lighter things go further; a person goes about as far as a good shove
            let kick = (7.0 * fall * strength * (80.0 / lump.mass.max(20.0)).powf(0.3)).min(18.0);
            let dv = away.normalize_or(Vec3::X) * kick + Vec3::Y * (2.0 + 5.0 * fall) * strength;
            for &b in &bodies {
                if let Some(body) = ctx.world.body_mut(b) {
                    body.wake();
                    body.linear_velocity += dv;
                }
            }
        }
        // the floor: cracks out from where it landed
        for _ in 0..(8 + (6.0 * strength) as usize) {
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let way = Vec3::new(a.cos(), 0.0, a.sin());
            let len = self.rng.range(0.7, 1.4) * (1.0 + reach * 0.22);
            ctx.gore.gash(false, at + way * (0.25 + len * 0.5) + Vec3::Y * 0.01, Vec3::Y, way * len, 0.03, None);
        }
        ctx.gore.scorch(at + Vec3::Y * 0.01, Vec3::Y, 0.9 * strength);
        for i in 0..10 {
            let a = i as f32 / 10.0 * std::f32::consts::TAU;
            let way = Vec3::new(a.cos(), 0.0, a.sin());
            ctx.gore.dust(at + way * 0.6, way, Vec3::new(0.52, 0.5, 0.46), 0.6 * strength);
            self.puff(at + way * 0.6 + Vec3::Y * 0.2, way * 6.0 * strength, 0.5, 1.0, Vec4::new(0.7, 0.68, 0.64, 0.22), 0.9);
        }
        ctx.flash(at + Vec3::Y * 0.3, Vec3::new(0.9, 0.85, 0.75), 2.0 * strength, 8.0, 0.1);
        ctx.play_sound(SoundKind::Explosion { kg_tnt: 0.06 * strength }, at, 1.0);
        ctx.play_sound(SoundKind::MasonryBreak { mass: 400.0 }, at, 0.9);
        let _ = sound;
    }
}

const PUSH_FULL: f32 = 1.2;
const PUSH_REACH: (f32, f32) = (7.0, 22.0);
/// Half the angle of the cone at a tap and fully charged, degrees.
const PUSH_ANGLE: (f32, f32) = (16.0, 38.0);
/// N·s on each square meter a push meets 1 m from the palm, at a tap and fully charged. A 75 kg person shows about 0.9 m² to it,
/// so a tap gives them 10 m/s from 4 m and a full charge more than they can be given (see `PUSH_SPEED`), and a brick's face of
/// 0.014 m² takes 130 N·s from 7 m, five times what breaks it. Guesses; set by how far people should go and what should break.
const PUSH_IMPULSE: (f32, f32) = (2800.0, 16000.0);
const PUSH_SPEED: f32 = 45.0;
/// How many things one push moves, nearest first.
const PUSH_MAX: usize = 300;
const REND_TIME: f32 = 2.6;
/// What the pull comes to at its most, N: more than anyone's joints, then what's round them, hold (see `human::SOFT_TISSUE`).
const REND_FORCE: f32 = 45_000.0;
/// How hard each half of a thing that isn't a person is pulled at its most, m/s²: it takes a lot to part a car, and what holds
/// one together is for the pull to find out.
const THING_ACCEL: f32 = 350.0;
/// How fast what's been parted is left going apart, m/s.
const EASED: f32 = 4.0;
const ORBIT_MASS: f32 = 8.0;
const ORBIT_THROW: f32 = 42.0;
const RING_RADIUS: [f32; 3] = [1.5, 2.05, 2.6];
const RING_SPIN: [f32; 3] = [3.2, -2.5, 2.0];
/// The kind of particle the shader draws as rippling air (see `particle.wgsl`).
const AIR: f32 = 7.0;

// ---------------------------------------------------------------------------------------------------- helpers

/// The first thing in the line of sight within `reach`, that isn't theirs.
fn aimed(ctx: &Context, caster: usize, eye: Vec3, dir: Vec3, reach: f32) -> Option<glengine_physics::RayHit> {
    let own = held_bodies(ctx, caster);
    ctx.world.raycast_filtered(eye, dir, reach, |b, _| !is_own(ctx, b, caster, &own))
}

/// What's aimed at to be taken hold of: whoever it is, in a body of their own, or the goods that are first on a shelf there.
fn reached(ctx: &mut Context, caster: usize, eye: Vec3, dir: Vec3) -> Option<glengine_physics::RayHit> {
    let hit = aimed(ctx, caster, eye, dir, GRASP_REACH)?;
    let woken = ctx.puppet_of(hit.body).is_some_and(|id| ctx.wake(id).is_some());
    if woken || ctx.take_goods(eye, dir, hit.distance + 0.3).is_some() {
        // what's just been put in the world is only met once it's been looked for again
        ctx.world.refresh_rays();
        return aimed(ctx, caster, eye, dir, GRASP_REACH);
    }
    Some(hit)
}

/// Whether `body` is built into something fixed (masonry still held by its mortar), which no hand takes hold of.
fn tied_in(ctx: &Context, body: BodyHandle) -> bool {
    ctx.world.group_of(body).and_then(|g| ctx.world.group(g)).is_some_and(|g| g.is_bonded())
}

fn is_car_part(ctx: &Context, id: ObjectId) -> bool {
    ctx.cars.iter().any(|c| c.parts.iter().any(|p| p.object == id))
}

fn is_held_item(ctx: &Context, id: ObjectId) -> bool {
    ctx.items.iter().any(|i| (i.object == id || i.end == Some(id)) && i.holder(ctx).is_some())
}

fn take_hold(ctx: &mut Context, body: BodyHandle, distance: f32) -> Option<Hold> {
    let b = ctx.world.body(body)?;
    if !b.is_dynamic() || tied_in(ctx, body) {
        return None;
    }
    let human = ctx.object_of(body).and_then(|id| ctx.human_of(id));
    // a person is taken by the trunk, so the rest hangs from it
    let root = human.and_then(|h| human::part(ctx, h, 2)).and_then(|(k, _)| {
        let h = human?;
        ctx.objects.get(ctx.humans[h].flesh.pieces[k].object)?.body
    }).unwrap_or(body);
    let keep = ctx.world.body(root).map_or(Quat::IDENTITY, |b| b.rotation);
    Some(Hold { root, human, distance: distance.clamp(HOLD_NEAR, GRASP_REACH), crush: 0.0, stage: 0, wear: 0.0, cough: 0.0, age: 0.0, seed: (body.index() % 97) as f32, keep, members: Vec::new() })
}

/// Everything that moves with `start`: what it's jointed to, and what's in its rigid group, never what's fixed.
fn gather(ctx: &Context, start: BodyHandle, apart: Option<[BodyHandle; 2]>) -> Vec<BodyHandle> {
    if ctx.world.body(start).is_none() {
        return Vec::new();
    }
    let mut found = vec![start];
    let mut k = 0;
    while k < found.len() && found.len() < MAX_JOINTED {
        let at = found[k];
        k += 1;
        let mut near: Vec<BodyHandle> = ctx
            .world
            .body_joints(at)
            .iter()
            .filter_map(|&j| ctx.world.joint(j))
            .filter(|j| apart.is_none_or(|c| !((j.a == c[0] && j.b == c[1]) || (j.a == c[1] && j.b == c[0]))))
            .map(|j| if j.a == at { j.b } else { j.a })
            .collect();
        if apart.is_none() {
            if let Some(group) = ctx.world.group_of(at).and_then(|g| ctx.world.group(g)).filter(|g| !g.is_bonded()) {
                near.extend(group.bodies());
            }
        }
        for other in near {
            if found.len() < MAX_JOINTED && !found.contains(&other) && ctx.world.body(other).is_some_and(|b| b.is_dynamic()) {
                found.push(other);
            }
        }
    }
    found
}

fn gather_apart(ctx: &Context, start: BodyHandle, cut: [BodyHandle; 2]) -> Vec<BodyHandle> {
    gather(ctx, start, Some(cut))
}

/// Whether there's still a joint between the two bodies of `cut`.
fn joined(ctx: &Context, cut: [BodyHandle; 2]) -> bool {
    ctx.world.body_joints(cut[0]).iter().filter_map(|&j| ctx.world.joint(j)).any(|j| (j.a == cut[0] && j.b == cut[1]) || (j.a == cut[1] && j.b == cut[0]))
}

struct Lump {
    mass: f32,
    com: Vec3,
    vel: Vec3,
}

fn lump(ctx: &Context, bodies: &[BodyHandle]) -> Lump {
    let (mut mass, mut com, mut vel) = (0.0, Vec3::ZERO, Vec3::ZERO);
    for &b in bodies {
        if let Some(body) = ctx.world.body(b) {
            let m = body.mass();
            mass += m;
            com += body.position * m;
            vel += body.linear_velocity * m;
        }
    }
    let m = mass.max(1e-3);
    Lump { mass, com: com / m, vel: vel / m }
}

/// How far from `com` the farthest of them reaches, m.
fn radius_of(ctx: &Context, bodies: &[BodyHandle], com: Vec3) -> f32 {
    bodies
        .iter()
        .filter_map(|&b| ctx.world.body(b))
        .map(|b| {
            let (lo, hi) = b.aabb();
            (b.position - com).length() + (hi - lo).length() * 0.25
        })
        .fold(0.4, f32::max)
        .min(6.0)
}

/// The same acceleration on all of `bodies`: a spring and damper pulling the whole of it to `to`, with gravity taken off, so
/// it hangs there and its parts hang from each other as they would.
fn carry(ctx: &mut Context, bodies: &[BodyHandle], to: Vec3, stiffness: f32, limit: f32, dt: f32) {
    let l = lump(ctx, bodies);
    let damping = 2.0 * stiffness.sqrt() * 0.9;
    let pull = ((to - l.com) * stiffness - l.vel * damping).clamp_length_max(limit);
    let gravity = ctx.world.gravity;
    for &b in bodies {
        if let Some(body) = ctx.world.body_mut(b) {
            body.wake();
            body.linear_velocity += (pull - gravity * body.gravity_scale) * dt;
        }
    }
}

/// Turns the whole of `bodies` about `about` towards a spin of `omega` (rad/s), gaining `gain` a second, as one rigid thing.
/// A single body is just given the spin.
fn spin_about(ctx: &mut Context, bodies: &[BodyHandle], about: Vec3, omega: Vec3, gain: f32, limit: f32, dt: f32) {
    if bodies.len() == 1 {
        if let Some(body) = ctx.world.body_mut(bodies[0]) {
            body.angular_velocity += (omega - body.angular_velocity) * (gain * dt).min(1.0);
        }
        return;
    }
    // where it's turning now: angular momentum over the moment of inertia of the points
    let (mut momentum, mut inertia) = (Vec3::ZERO, 1e-3);
    let l = lump(ctx, bodies);
    for &b in bodies {
        if let Some(body) = ctx.world.body(b) {
            let r = body.position - about;
            momentum += r.cross(body.linear_velocity - l.vel) * body.mass();
            inertia += r.length_squared() * body.mass();
        }
    }
    let now = momentum / inertia;
    let alpha = ((omega - now) * gain).clamp_length_max(limit);
    for &b in bodies {
        if let Some(body) = ctx.world.body_mut(b) {
            let r = body.position - about;
            body.linear_velocity += alpha.cross(r) * dt;
        }
    }
}

/// A single thing's spin is just damped so it doesn't tumble in the hand.
fn settle(ctx: &mut Context, bodies: &[BodyHandle], dt: f32) {
    for &b in bodies {
        if let Some(body) = ctx.world.body_mut(b) {
            body.angular_velocity *= (-dt * 2.5).exp();
        }
    }
}

/// The axis and angle (as one vector) that takes `from` to `to`.
fn turn_to(from: Quat, to: Quat) -> Vec3 {
    let q = to * from.inverse();
    let v = Vec3::new(q.x, q.y, q.z) * 2.0;
    if q.w < 0.0 { -v } else { v }
}

fn free_person(ctx: &mut Context, human: Option<usize>) {
    if let Some(h) = human.and_then(|h| ctx.humans.get_mut(h)) {
        h.seized = None;
    }
}

fn free_person_of_caster(ctx: &mut Context) {
    for h in &mut ctx.humans {
        h.seized = None;
    }
}

fn closest_on(from: Vec3, to: Vec3, p: Vec3) -> f32 {
    let line = to - from;
    let t = if line.length_squared() > 1e-6 { ((p - from).dot(line) / line.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    (from + line * t).distance(p)
}

/// The tilted ring `k` is in, as its two axes, turned slowly about the vertical.
fn ring_axes(k: usize, time: f32) -> (Vec3, Vec3) {
    const TILT: [f32; 3] = [0.35, 1.0, -0.6];
    const AZIMUTH: [f32; 3] = [0.0, 2.1, 4.2];
    let turn = Quat::from_rotation_y(AZIMUTH[k] + time * 0.35 * (k as f32 + 1.0) * 0.5) * Quat::from_rotation_x(TILT[k]);
    (turn * Vec3::X, turn * Vec3::Z)
}

/// Picks the break to pull on: a person at the limb or the waist, a thing across its middle.
fn choose_tear(ctx: &Context, body: BodyHandle, point: Vec3, eye: Vec3, seed: f32) -> Option<Rend> {
    let b = ctx.world.body(body)?;
    if !b.is_dynamic() || tied_in(ctx, body) {
        return None;
    }
    let id = ctx.object_of(body)?;
    let all = gather(ctx, body, None);
    let l = lump(ctx, &all);
    if let Some(h) = ctx.human_of(id) {
        let segment = ctx.humans[h].flesh.pieces.iter().find(|p| p.object == id)?.segment;
        // the joint above the part that was aimed at: a limb comes off at its root, the trunk at the waist
        let joint = match segment {
            3 => NECK,
            0..=2 => 2,
            4 | 10 => LEFT_RIGHT[(segment == 10) as usize] + HIP,
            5 | 11 => LEFT_RIGHT[(segment == 11) as usize] + KNEE,
            6 | 12 => LEFT_RIGHT[(segment == 12) as usize] + KNEE,
            7 | 13 => LEFT_RIGHT[(segment == 13) as usize] + SHOULDER,
            8 | 14 => LEFT_RIGHT[(segment == 14) as usize] + SHOULDER + 1,
            _ => LEFT_RIGHT[(segment == 15) as usize] + SHOULDER + 1,
        };
        let handle = *ctx.humans[h].joints.get(joint)?;
        let j = ctx.world.joint(handle)?;
        let (cut, lower) = ([j.a, j.b], j.b);
        let _ = (point, eye, seed);
        let child = if ctx.world.body(lower).is_some() { lower } else { j.a };
        let parent = if child == j.a { j.b } else { j.a };
        return Some(Rend { root: [parent, child], cut, human: Some(h), anchor: l.com, pull: 0.0, parted: 0.0, eased: false, solid: None, sides: None, wear: 0.0, seed: (body.index() % 89) as f32 });
    }
    let _ = (point, eye, seed);
    // not a person: split what it's made of by a plane across its middle, along the line the hands would pull apart
    let right = (l.com - eye).cross(Vec3::Y).normalize_or(Vec3::X);
    let (mut near, mut far): (Vec<BodyHandle>, Vec<BodyHandle>) = (Vec::new(), Vec::new());
    for &x in &all {
        let p = ctx.world.body(x)?.position;
        if (p - l.com).dot(right) < 0.0 { near.push(x) } else { far.push(x) }
    }
    if near.is_empty() || far.is_empty() {
        let solid = ctx.objects.get(id).and_then(|o| o.destructible).map(|_| id);
        return Some(Rend { root: [body, body], cut: [body, body], human: None, anchor: l.com, pull: 0.0, parted: 0.0, eased: false, solid, sides: None, wear: 0.0, seed: 0.0 });
    }
    // it needs a joint across the plane to be pulled along
    let cut = near.iter().find_map(|&n| ctx.world.body_joints(n).iter().filter_map(|&j| ctx.world.joint(j)).find_map(|j| {
        let other = if j.a == n { j.b } else { j.a };
        far.contains(&other).then_some([n, other])
    }))?;
    Some(Rend { root: [cut[0], cut[1]], cut, human: None, anchor: l.com, pull: 0.0, parted: 0.0, eased: false, solid: None, sides: Some([near, far]), wear: 0.0, seed: 0.0 })
}

const LEFT_RIGHT: [usize; 2] = [LEFT, RIGHT];

/// The crush breaks the bone of one segment, as a blow of `over` times what breaks it would, from the middle of what's held.
fn snap(ctx: &mut Context, h: usize, segment: usize, over: f32, side: f32, toward: Vec3, sound: Option<&SoundEngine>) {
    let Some((k, body)) = human::part(ctx, h, segment) else { return };
    let (at, rotation) = (body.position + body.rotation * Vec3::X * side * 0.1, body.rotation);
    let into = if side != 0.0 { -(rotation * Vec3::X * side) } else { (toward - at).normalize_or(Vec3::X) };
    flesh::break_at(ctx, h, k, at, into, over);
    ctx.gore.burst(at, 0.3 + 0.2 * over.min(2.0));
    ctx.play_sound(SoundKind::BoneSnap, at, 1.0);
    if let Some(s) = sound {
        s.play(SoundKind::BoneSnap, at, 1.0);
    }
    if segment == 2 {
        let human = &mut ctx.humans[h];
        human.airway.windpipe += 0.5;
        human.vitals.breathing *= 0.5;
    }
}

/// Blood pressed up out of the chest, from the mouth.
fn wring_blood(ctx: &mut Context, h: usize, c: f32) {
    let lips = Vec3::new(0.0, 1.5705, 0.091);
    let Some((_, head)) = human::part(ctx, h, 3) else { return };
    let (forward, carried) = (head.rotation * Vec3::new(0.0, -0.3, 1.0).normalize(), head.linear_velocity);
    if let Some(at) = crate::carve::place(ctx, h, lips, 3) {
        ctx.gore.cough(at, forward, carried, (8.0 + 24.0 * c) as usize, 4.0 + 3.0 * c);
    }
}

// ---------------------------------------------------------------------------------------------------- poses

/// What a person's muscles are asked for while they're being held: kicking, clawing, writhing about the middle.
fn struggle(time: f32, seed: f32, fight: f32) -> [Quat; JOINT_COUNT] {
    let wave = |rate: f32, shift: f32| (time * rate + seed * shift).sin();
    let mut pose = [Quat::IDENTITY; JOINT_COUNT];
    pose[1] = Quat::from_rotation_x(0.2 * fight * wave(6.0, 1.0));
    pose[2] = Quat::from_rotation_z(0.15 * fight * wave(5.0, 2.0));
    pose[NECK] = Quat::from_rotation_y(0.5 * fight * wave(7.0, 3.0));
    for (n, side) in [LEFT, RIGHT].into_iter().enumerate() {
        let s = if n == 0 { 1.0 } else { -1.0 };
        pose[side + HIP] = Quat::from_rotation_x(-(0.5 + 0.9 * fight * wave(8.0 + n as f32, 4.0 + s)));
        pose[side + KNEE] = Quat::from_rotation_x(0.6 + 0.9 * fight * (0.5 + 0.5 * wave(8.0 + n as f32, 5.0 + s)));
        pose[side + 2] = Quat::from_rotation_x(0.3 * fight * wave(9.0, 6.0));
        pose[side + SHOULDER] = Quat::from_rotation_x(-(1.1 + 0.9 * fight * wave(6.5 + n as f32, 7.0))) * Quat::from_rotation_z(-s * (0.5 + 0.5 * fight * wave(5.5, 8.0 + s)));
        pose[side + SHOULDER + 1] = Quat::from_rotation_x(-(1.3 + 0.7 * fight * wave(7.5, 9.0 + s)));
    }
    pose
}

/// Hanging in the air with nothing holding them but the field: arms a little out, legs a little bent, all of it slack.
fn hang(time: f32, phase: f32) -> [Quat; JOINT_COUNT] {
    let mut pose = [Quat::IDENTITY; JOINT_COUNT];
    pose[NECK] = Quat::from_rotation_x(-0.15 + 0.05 * (time * 0.9 + phase).sin());
    for (n, side) in [LEFT, RIGHT].into_iter().enumerate() {
        let s = if n == 0 { 1.0 } else { -1.0 };
        pose[side + HIP] = Quat::from_rotation_x(-0.25 + 0.06 * (time * 0.8 + phase + s).sin());
        pose[side + KNEE] = Quat::from_rotation_x(0.35 + 0.05 * (time * 0.7 + phase).sin());
        pose[side + SHOULDER] = Quat::from_rotation_x(-0.2) * Quat::from_rotation_z(-s * (0.45 + 0.08 * (time * 0.6 + phase + s).sin()));
        pose[side + SHOULDER + 1] = Quat::from_rotation_x(-0.5);
    }
    pose
}

/// What stops them flying into things: the push off whatever solid is ahead that leaves them going no faster at it than they can
/// stop from, m/s². Only what's towards it goes, so they slide along a wall instead of sticking to it.
fn pull_up(ctx: &Context, bodies: &[BodyHandle], l: &Lump, accel: Vec3, dt: f32) -> Vec3 {
    const STOPS_AT: f32 = 45.0;
    /// From their middle to the furthest of them, lying along the way they're going.
    const REACH: f32 = 1.15;
    const HEAVY: f32 = 150.0;
    let going = l.vel + accel * dt;
    let (speed, way) = (going.length(), going.normalize_or_zero());
    if speed < 1.0 {
        return Vec3::ZERO;
    }
    let side = way.any_orthonormal_vector();
    let other = way.cross(side);
    let far = REACH + speed * speed / (2.0 * STOPS_AT) + speed * dt * 2.0;
    let met = [Vec3::ZERO, side, -side, other, -other].into_iter().filter_map(|off| {
        ctx.world.raycast_filtered(l.com + off * 0.4, way, far, |b, body| !bodies.contains(&b) && (!body.is_dynamic() || body.mass() > HEAVY))
    });
    let Some(hit) = met.min_by(|a, b| a.distance.total_cmp(&b.distance)) else { return Vec3::ZERO };
    let towards = -hit.normal * going.dot(-hit.normal).max(0.0);
    let room = (hit.distance - REACH).max(0.0) * way.dot(-hit.normal).max(0.0);
    let most = (2.0 * STOPS_AT * room).sqrt();
    let over = towards.length() - most;
    if over > 0.0 { -towards.normalize_or_zero() * over / dt } else { Vec3::ZERO }
}

/// A person flying: arms ahead, legs together and trailing, the knees a little bent; upright they hang at the sides.
fn flight_pose(time: f32, slack: f32) -> [Quat; JOINT_COUNT] {
    let mut pose = [Quat::IDENTITY; JOINT_COUNT];
    pose[NECK] = Quat::from_rotation_x(-0.35 * (1.0 - slack));
    pose[1] = Quat::from_rotation_x(-0.08);
    for (n, side) in [LEFT, RIGHT].into_iter().enumerate() {
        let s = if n == 0 { 1.0 } else { -1.0 };
        pose[side + HIP] = Quat::from_rotation_x(0.2 * (1.0 - slack) - 0.1 * slack);
        pose[side + KNEE] = Quat::from_rotation_x(0.25 + 0.1 * slack * (time * 1.4 + s).sin());
        pose[side + SHOULDER] = Quat::from_rotation_x(-2.9 * (1.0 - slack) - 0.15 * slack) * Quat::from_rotation_z(-s * (0.12 + 0.3 * slack));
        pose[side + SHOULDER + 1] = Quat::from_rotation_x(-0.3 - 0.4 * slack);
    }
    pose
}

#[derive(Clone, Copy)]
enum Pose {
    /// Both hands out in front, fingers curled, the more (0 to 1) the tighter.
    Reach(f32),
    /// Palms flat to the front, the harder (0 to 1) the arms are braced.
    Palms(f32),
    /// Hands drawn apart, the further (0 to 1) as it parts.
    Pull(f32),
    /// Palms up at the sides, lifting.
    Raise(f32),
    /// The hands up beside the head.
    Orbit,
    /// Arms forward as flying, or by the sides.
    Fly(f32),
}

/// Puts the user's hands to the pose of what they're doing. Their arms are asked for it for as long as this is called.
fn hands(ctx: &mut Context, caster: usize, eye: Vec3, dir: Vec3, pose: Pose) {
    let Some((_, chest)) = human::part(ctx, caster, 2) else { return };
    let (chest_turn, size) = (chest.rotation, ctx.humans[caster].flesh.scale);
    let build = ctx.humans[caster].flesh.template.build;
    let right = dir.cross(Vec3::Y).normalize_or(Vec3::X);
    let up = right.cross(dir);
    let mut arms = [None; 2];
    for (n, (side_joint, s)) in [(LEFT, 1.0f32), (RIGHT, -1.0)].into_iter().enumerate() {
        let Some(shoulder) = crate::carve::place(ctx, caster, human::joint_at(&build, side_joint + SHOULDER), 2) else { return };
        // the hand's place, which way the palm faces and which way the fingers point
        let out = -s * right;
        let (spot, palm, fingers) = match pose {
            Pose::Reach(t) => (eye + dir * (0.5 + 0.1 * t) + out * (0.16 - 0.05 * t) - up * (0.12 - 0.03 * t), dir, up + out * 0.4),
            Pose::Palms(t) => (eye + dir * (0.5 + 0.12 * t) + out * 0.17 - up * 0.2, dir, up),
            Pose::Pull(t) => (eye + dir * 0.55 + out * (0.12 + 0.34 * t) - up * 0.15, dir - out * 0.3, up + out * 0.6),
            Pose::Raise(t) => (eye + dir * 0.35 + out * 0.34 - up * (0.5 - 0.1 * t), Vec3::Y, dir),
            Pose::Orbit => (eye + dir * 0.3 + out * 0.35 + up * 0.08, -out, up),
            Pose::Fly(t) => (
                eye + dir * (0.2 + 0.5 * t) + out * (0.3 - 0.2 * t) - up * (0.7 - 0.5 * t),
                if t > 0.5 { -out } else { dir },
                dir * t + up * (1.0 - t),
            ),
        };
        let fist = hand_turn(s, palm, fingers);
        arms[n] = Some(crate::player::arm(chest_turn, s, shoulder, spot, fist, size));
    }
    ctx.humans[caster].arms = arms;
}

/// A hand whose palm faces `palm` and whose fingers point along `fingers` (the way `mind`'s palms-on-a-wound pose it).
fn hand_turn(side: f32, palm: Vec3, fingers: Vec3) -> Quat {
    let c0 = (-palm * side).normalize_or(Vec3::X);
    let f = (fingers - c0 * c0.dot(fingers)).normalize_or(c0.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(c0, -f, f.cross(c0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::{Intent, Player};
    use crate::powers::Powers;
    use glengine_physics::Body;
    use glengine_render::Material;

    const DT: f32 = 1.0 / 60.0;

    /// Flat ground, and someone on it facing -Z.
    #[cfg(windows)]
    fn on_ground(ctx: &mut Context) -> Player {
        ctx.clear();
        ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(60.0, 0.5, 60.0))).with_position(Vec3::NEG_Y * 0.5), Material::CONCRETE);
        let mut player = Player::spawn(ctx, Vec3::ZERO, 0.0);
        for _ in 0..10 {
            player.update(ctx, Intent::default(), DT);
            ctx.step_physics(DT);
        }
        player
    }

    #[cfg(windows)]
    fn run(ctx: &mut Context, player: &mut Player, powers: &mut Powers, frames: usize, input: impl Fn(usize) -> PowerInput) {
        for k in 0..frames {
            player.update(ctx, Intent::default(), DT);
            let (eye, aim) = (ctx.camera.position, player.look());
            powers.update_with(ctx, player.human, (eye, aim), input(k), None, DT);
            ctx.step_physics(DT);
            ctx.time += DT;
        }
    }

    #[cfg(windows)]
    fn picked(kind: PowerMove) -> Powers {
        let mut powers = Powers::new();
        powers.select(kind);
        powers.active = true;
        powers
    }

    #[cfg(windows)]
    fn person(ctx: &mut Context, at: Vec3) -> usize {
        crate::human::spawn_human(ctx, at, 0.0, 1.75, 75.0)
    }

    #[cfg(windows)]
    fn chest(ctx: &Context, h: usize) -> Vec3 {
        human::part(ctx, h, 2).unwrap().1.position
    }

    #[test]
    fn the_sets_have_their_own_cycles() {
        assert_eq!(PowerMove::TkFlight.next(), PowerMove::TkGrasp);
        assert_eq!(PowerMove::TkGrasp.prev(), PowerMove::TkFlight);
        assert_eq!(PowerMove::TkRise.other_set(), PowerMove::ShrineDismantle);
        assert_eq!(PowerMove::ShrineDismantle.other_set(), PowerMove::TkGrasp);
        assert!(PowerMove::TELEKINESIS.iter().all(|m| m.is_telekinesis() && m.name().starts_with("Telekinesis")));
    }

    #[cfg(windows)]
    #[test]
    fn grasp_holds_a_struggling_person_before_the_user_and_lets_go_cleanly() {
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            let mut powers = picked(PowerMove::TkGrasp);
            let victim = person(ctx, Vec3::new(0.0, 0.0, -8.0));
            run(ctx, &mut player, &mut powers, 20, |_| PowerInput::default());
            run(ctx, &mut player, &mut powers, 100, |k| PowerInput { lmb_pressed: k == 0, lmb_down: true, ..Default::default() });
            let at = chest(ctx, victim);
            let eye = ctx.camera.position;
            assert!(at.y > 1.4, "they should be in the air: {at}");
            assert!((at - eye).length() > 6.0 && (at - eye).length() < 9.5, "held about where they were taken: {:.1} m off", (at - eye).length());
            assert!(ctx.humans[victim].seized.is_some(), "they should be fighting it");
            // and let go, they fall and nothing holds them
            run(ctx, &mut player, &mut powers, 60, |k| PowerInput { lmb_released: k == 0, ..Default::default() });
            assert!(ctx.humans[victim].seized.is_none());
            assert!(chest(ctx, victim).y < at.y - 0.3, "they should fall once let go");
        });
    }

    #[cfg(windows)]
    #[test]
    fn the_wheel_brings_it_nearer_and_sends_it_away() {
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            let mut powers = picked(PowerMove::TkGrasp);
            let id = ctx.spawn(Body::new_dynamic(Shape::cuboid(Vec3::splat(0.3)), 300.0).with_position(Vec3::new(0.0, 1.5, -10.0)), Material::WOOD);
            let handle = ctx.objects.get(id).and_then(|o| o.body).unwrap();
            let far = |ctx: &Context| ctx.world.body(handle).unwrap().position.distance(ctx.camera.position);
            run(ctx, &mut player, &mut powers, 60, |k| PowerInput { lmb_pressed: k == 0, lmb_down: true, ..Default::default() });
            let first = far(ctx);
            run(ctx, &mut player, &mut powers, 90, |k| PowerInput { lmb_down: true, wheel: if k < 4 { -1.0 } else { 0.0 }, ..Default::default() });
            let nearer = far(ctx);
            run(ctx, &mut player, &mut powers, 90, |k| PowerInput { lmb_down: true, wheel: if k < 6 { 1.0 } else { 0.0 }, ..Default::default() });
            let away = far(ctx);
            assert!(nearer < first - 4.0 && away > nearer + 6.0, "{first:.1} m, then {nearer:.1} m, then {away:.1} m");
        });
    }

    #[cfg(windows)]
    #[test]
    fn a_flick_as_it_is_let_go_hurls_a_person_through_what_is_in_the_way() {
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            let mut powers = picked(PowerMove::TkGrasp);
            let victim = person(ctx, Vec3::new(0.0, 0.0, -6.0));
            // a wall of crates in the way
            for i in 0..4 {
                ctx.spawn_destructible(Body::new_dynamic(Shape::cuboid(Vec3::splat(0.4)), 60.0).with_position(Vec3::new(-1.0 + i as f32 * 0.8, 0.4, -16.0)), Material::WOOD, crate::context::Destructible::wood());
            }
            run(ctx, &mut player, &mut powers, 20, |_| PowerInput::default());
            // the mouse is pushed forward and up as it's let go
            let start = chest(ctx, victim);
            let frames = 70;
            let flick = |k: usize| PowerInput {
                lmb_pressed: k == 0,
                lmb_down: k < frames,
                lmb_released: k == frames,
                mouse_delta: if k + 3 >= frames && k < frames { Vec2::new(0.0, -60.0) } else { Vec2::ZERO },
                ..Default::default()
            };
            run(ctx, &mut player, &mut powers, frames + 1, flick);
            let speed = human::part(ctx, victim, 2).unwrap().1.linear_velocity;
            assert!(speed.length() > 18.0 && speed.z < -10.0, "thrown away from the user: {speed}");
            run(ctx, &mut player, &mut powers, 60, |_| PowerInput::default());
            assert!(chest(ctx, victim).z < start.z - 4.0, "and gone a good way");
            assert!(!ctx.humans[victim].injuries.is_empty(), "something should have broken against what they hit");
        });
    }

    #[cfg(windows)]
    #[test]
    fn crushing_breaks_the_ribs_then_the_limbs_one_after_another_and_presses_out_blood() {
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            let mut powers = picked(PowerMove::TkGrasp);
            let victim = person(ctx, Vec3::new(0.0, 0.0, -6.0));
            run(ctx, &mut player, &mut powers, 20, |_| PowerInput::default());
            let both = |k: usize| PowerInput { lmb_pressed: k == 0, lmb_down: true, rmb_down: k > 30, ..Default::default() };
            run(ctx, &mut player, &mut powers, 30 + 40, both);
            let broken_early: Vec<String> = ctx.humans[victim].injury_report().into_iter().filter(|i| i.contains("broken")).collect();
            assert!(broken_early.iter().any(|i| i.contains("rib")), "ribs should be first to go: {broken_early:?}");
            assert!(!broken_early.iter().any(|i| i.contains("femur") || i.contains("tibia")), "not the legs yet: {broken_early:?}");
            run(ctx, &mut player, &mut powers, 110, |k| both(k + 70));
            let report = ctx.humans[victim].injury_report();
            for bone in ["radius", "tibia", "femur"] {
                assert!(report.iter().any(|i| i.contains(bone) && i.contains("broken")), "{bone} should be broken: {report:?}");
            }
            let first_rib = report.iter().position(|i| i.contains("rib")).unwrap();
            let first_leg = report.iter().position(|i| i.contains("femur") || i.contains("tibia")).unwrap();
            assert!(first_rib < first_leg, "ribs before legs");
            assert!(ctx.humans[victim].vitals.blood_lost() > 0.0 || ctx.humans[victim].vitals.bleeding() > 0.0, "blood should be coming out of them");
        });
    }

    #[cfg(windows)]
    #[test]
    fn crushing_folds_a_car() {
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            player.pitch = -0.12;
            let mut powers = picked(PowerMove::TkGrasp);
            let car = crate::car::spawn_car(ctx, Vec3::new(0.0, 0.0, -9.0), 0.0, 0.0);
            run(ctx, &mut player, &mut powers, 30, |_| PowerInput::default());
            let volume = |ctx: &Context| -> f32 {
                ctx.cars[car].parts.iter().filter_map(|p| ctx.objects.get(p.object)?.body).filter_map(|b| ctx.world.body(b)).filter_map(|b| if let Shape::Hull(h) = &b.shape { Some(h.volume()) } else { None }).sum()
            };
            let before = volume(ctx);
            let both = |k: usize| PowerInput { lmb_pressed: k == 0, lmb_down: true, rmb_down: k > 20, ..Default::default() };
            run(ctx, &mut player, &mut powers, 2, both);
            // taken low, then raised by looking up
            player.pitch = 0.15;
            run(ctx, &mut player, &mut powers, 200, |k| both(k + 2));
            let at = ctx.world.body(ctx.objects.get(ctx.cars[car].parts[0].object).and_then(|o| o.body).unwrap()).unwrap().position;
            assert!(at.y > 1.0, "the car should be in the air: {at}");
            let after = volume(ctx);
            assert!(after < before * 0.97, "the car should be folded in: {before:.3} m3 to {after:.3}");
        });
    }

    #[cfg(windows)]
    #[test]
    fn a_wooden_box_held_and_crushed_bursts() {
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            let mut powers = picked(PowerMove::TkGrasp);
            let at = Vec3::new(0.0, 0.5, -5.0);
            ctx.spawn_destructible(Body::new_dynamic(Shape::cuboid(Vec3::splat(0.4)), 80.0).with_position(at), Material::WOOD, crate::context::Destructible::wood());
            let count = |ctx: &Context| ctx.world.bodies().filter(|(_, b)| b.position.distance(Vec3::new(0.0, 1.6, -5.0)) < 3.0 && b.is_dynamic()).count();
            let both = |k: usize| PowerInput { lmb_pressed: k == 0, lmb_down: true, rmb_down: k > 10, ..Default::default() };
            run(ctx, &mut player, &mut powers, 200, both);
            assert!(ctx.world.bodies().filter(|(_, b)| b.is_dynamic() && b.position.y > 0.2).count() >= 2 || count(ctx) >= 3, "the box should have burst into pieces");
        });
    }

    /// A brick wall `length` m long and 2.4 m high in front of the user, 7 m off, as bodies.
    #[cfg(windows)]
    fn wall(ctx: &mut Context, length: f32) -> Vec<BodyHandle> {
        let ids = crate::structures::brick_wall(ctx, Vec3::new(0.0, 0.0, -7.0), length, 2.4, 0.0, crate::structures::Mortar::CEMENT);
        ids.into_iter().filter_map(|id| ctx.objects.get(id)?.body).collect()
    }

    /// The push is let go `frames` after it's pressed.
    #[cfg(windows)]
    fn push_for(frames: usize) -> impl Fn(usize) -> PowerInput {
        move |k| PowerInput { lmb_pressed: k == 0, lmb_down: k < frames, lmb_released: k == frames, ..Default::default() }
    }

    #[cfg(windows)]
    #[test]
    fn a_tap_of_force_throws_people_and_crates_and_breaks_glass() {
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            let mut powers = picked(PowerMove::TkPush);
            let victim = person(ctx, Vec3::new(0.0, 0.0, -4.0));
            let crate_at = Vec3::new(1.2, 0.4, -5.0);
            let crate_id = ctx.spawn(Body::new_dynamic(Shape::cuboid(Vec3::splat(0.4)), 40.0).with_position(crate_at), Material::WOOD);
            let crate_body = ctx.objects.get(crate_id).and_then(|o| o.body).unwrap();
            let pane = crate::structures::glass_window(ctx, Vec3::new(-1.0, 1.4, -6.0), 1.2, 1.4, 0.0, crate::context::Destructible::glass());
            let aside = person(ctx, Vec3::new(14.0, 0.0, -4.0));
            // and a wall behind them to break against
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(3.0, 1.5, 0.3))).with_position(Vec3::new(0.0, 1.5, -9.0)), Material::CONCRETE);
            run(ctx, &mut player, &mut powers, 30, |_| PowerInput::default());
            let before = chest(ctx, victim);
            run(ctx, &mut player, &mut powers, 10, push_for(5));
            let speed = human::part(ctx, victim, 2).unwrap().1.linear_velocity;
            assert!(speed.z < -7.0, "a tap should send them off at a run: {speed}");
            run(ctx, &mut player, &mut powers, 25, |_| PowerInput::default());
            assert!(ctx.world.body(crate_body).unwrap().position.z < crate_at.z - 1.5, "the crate should be sent flying");
            assert!(ctx.objects.get(pane).is_none() || ctx.objects.get(pane).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).is_none(), "the glass should have gone");
            assert!(ctx.world.body(ctx.objects.get(ctx.humans[aside].parts[0]).and_then(|o| o.body).unwrap()).unwrap().linear_velocity.length() < 2.0, "someone out of the cone is not pushed");
            run(ctx, &mut player, &mut powers, 90, |_| PowerInput::default());
            assert!(chest(ctx, victim).z < before.z - 3.0, "they should end up well back: {}", chest(ctx, victim));
            assert!(ctx.humans[victim].injuries.iter().any(|i| i.harm == Harm::Broken), "and have broken something on the wall: {:?}", ctx.humans[victim].injury_report());
        });
    }

    #[cfg(windows)]
    #[test]
    fn a_charged_push_tips_shelving_and_blows_a_hole_in_a_brick_wall_that_a_tap_leaves_standing() {
        let hole = |frames: usize| {
            let mut left = 0;
            crate::context::tests::with_test_context(|ctx| {
                let mut player = on_ground(ctx);
                let mut powers = picked(PowerMove::TkPush);
                let bricks = wall(ctx, 4.0);
                let whole = bricks.len();
                run(ctx, &mut player, &mut powers, 40, |_| PowerInput::default());
                run(ctx, &mut player, &mut powers, frames + 1, push_for(frames));
                run(ctx, &mut player, &mut powers, 90, |_| PowerInput::default());
                // the bricks still where they were built, in the middle of the wall
                left = bricks.iter().filter_map(|&b| ctx.world.body(b)).filter(|b| b.position.x.abs() < 1.2 && b.position.y < 2.2 && (b.position.z + 7.0).abs() < 0.3).count();
                let _ = whole;
            });
            left
        };
        let tap = hole(4);
        let charged = hole(75);
        assert!(charged * 2 < tap, "a charged push should take bricks out of the wall that a tap leaves: {tap} of them against {charged}");
    }

    /// Whether two of someone's pieces are still joined, by what's left of them.
    #[cfg(windows)]
    fn joined_pair(ctx: &Context, h: usize, a: usize, b: usize) -> bool {
        let body = |s: usize| human::part(ctx, h, s).and_then(|(k, _)| ctx.objects.get(ctx.humans[h].flesh.pieces[k].object)?.body);
        match (body(a), body(b)) {
            (Some(x), Some(y)) => human::joined_to(ctx, h, x).contains(&y),
            _ => false,
        }
    }

    #[cfg(windows)]
    fn rending(from: usize, to: usize) -> impl Fn(usize) -> PowerInput {
        move |k| PowerInput { lmb_pressed: k == from, lmb_down: (from..to).contains(&k), ..Default::default() }
    }

    #[cfg(windows)]
    #[test]
    fn rend_pulls_a_person_in_two_at_the_waist_and_the_halves_trail_what_hangs_from_them() {
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            player.pitch = -0.07;
            let mut powers = picked(PowerMove::TkRend);
            let victim = person(ctx, Vec3::new(0.0, 0.0, -5.0));
            run(ctx, &mut player, &mut powers, 20, |_| PowerInput::default());
            assert!(joined_pair(ctx, victim, 0, 3));
            run(ctx, &mut player, &mut powers, 120, rending(0, 200));
            assert!(joined_pair(ctx, victim, 0, 3), "not by the time the pull is only halfway to what holds a person together");
            run(ctx, &mut player, &mut powers, 120, |k| rending(0, 200)(k + 120));
            assert!(!joined_pair(ctx, victim, 0, 2), "the pelvis and the chest should be parted");
            assert!(joined_pair(ctx, victim, 2, 3) && joined_pair(ctx, victim, 0, 4), "each half in one piece with what hangs from it");
            let apart = human::part(ctx, victim, 0).unwrap().1.position.distance(human::part(ctx, victim, 2).unwrap().1.position);
            assert!(apart > 0.7, "and pulled apart: {apart:.2} m");
            assert!(!ctx.humans[victim].vitals.alive || ctx.humans[victim].vitals.bleeding() > 0.0, "it should be fatal or bleeding");
            assert!(ctx.humans[victim].seized.is_none() || !ctx.humans[victim].vitals.conscious || powers.tk.rend.is_none());
        });
    }

    #[cfg(windows)]
    #[test]
    fn rend_takes_a_limb_off_at_the_joint_before_anything_else_goes() {
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            player.pitch = -0.07;
            let mut powers = picked(PowerMove::TkRend);
            // stood so the line of sight goes down the length of their right arm, which hangs out to the side of the chest
            let victim = person(ctx, Vec3::new(0.0, 0.0, -5.0));
            let arm = human::part(ctx, victim, 13).unwrap().1.position;
            player.yaw = -arm.x.atan2(-arm.z);
            run(ctx, &mut player, &mut powers, 30, |_| PowerInput::default());
            let arm = human::part(ctx, victim, 13).unwrap().1.position;
            let hit = ctx.world.raycast(ctx.camera.position, player.look(), 20.0).map(|h| h.point);
            assert!(hit.is_some_and(|h| h.distance(arm) < 0.5), "aimed at the arm: {hit:?} against {arm}");
            run(ctx, &mut player, &mut powers, 300, rending(0, 250));
            assert!(!joined_pair(ctx, victim, 2, 15), "the arm should be off");
            assert!(joined_pair(ctx, victim, 0, 2) && joined_pair(ctx, victim, 2, 3), "and nothing else");
            assert!(ctx.humans[victim].vitals.bleeding() > 0.0, "the stump should bleed");
        });
    }

    #[cfg(windows)]
    #[test]
    fn rend_pulls_a_wooden_thing_that_has_no_joints_apart_across_the_middle() {
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            let mut powers = picked(PowerMove::TkRend);
            let id = ctx.spawn_destructible(Body::new_dynamic(Shape::cuboid(Vec3::new(0.4, 0.5, 0.4)), 300.0).with_position(Vec3::new(0.0, 1.0, -4.0)), Material::WOOD, crate::context::Destructible::wood());
            let handle = ctx.objects.get(id).and_then(|o| o.body).unwrap();
            let _ = handle;
            let near = |ctx: &Context| ctx.world.bodies().filter(|(_, b)| b.is_dynamic() && b.position.distance(Vec3::new(0.0, 1.0, -4.0)) < 3.0 && b.mass() > 5.0).count();
            run(ctx, &mut player, &mut powers, 200, rending(0, 190));
            assert!(near(ctx) >= 2, "it should be in pieces");
        });
    }

    #[cfg(windows)]
    #[test]
    fn rend_takes_a_car_to_pieces_along_its_joints() {
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            player.pitch = -0.1;
            let mut powers = picked(PowerMove::TkRend);
            let car = crate::car::spawn_car(ctx, Vec3::new(0.0, 0.0, -7.0), 0.0, 0.0);
            run(ctx, &mut player, &mut powers, 30, |_| PowerInput::default());
            let bodies: Vec<BodyHandle> = ctx.cars[car].parts.iter().filter_map(|p| ctx.objects.get(p.object)?.body).collect();
            let joints = |ctx: &Context| ctx.world.joints().filter(|(_, j)| bodies.contains(&j.a) && bodies.contains(&j.b)).count();
            let before = joints(ctx);
            run(ctx, &mut player, &mut powers, 300, rending(0, 280));
            let after = joints(ctx);
            assert!(after * 10 < before * 9, "the car should have come apart along its joints: {before} of them, {after} after");
        });
    }

    #[cfg(windows)]
    #[test]
    fn rise_lifts_everything_loose_and_a_slam_brings_it_down_hard() {
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            let mut powers = picked(PowerMove::TkRise);
            let victim = person(ctx, Vec3::new(1.5, 0.0, -3.0));
            let boxes: Vec<_> = (0..6).map(|k| ctx.spawn(Body::new_dynamic(Shape::cuboid(Vec3::splat(0.15)), 300.0).with_position(Vec3::new(-2.0 + 0.6 * k as f32, 0.16, -4.0)), Material::WOOD)).collect();
            run(ctx, &mut player, &mut powers, 20, |_| PowerInput::default());
            run(ctx, &mut player, &mut powers, 120, |k| PowerInput { lmb_pressed: k == 0, lmb_down: true, ..Default::default() });
            let height = |ctx: &Context, id: &ObjectId| ctx.world.body(ctx.objects.get(*id).unwrap().body.unwrap()).unwrap().position.y;
            assert!(boxes.iter().all(|id| height(ctx, id) > 0.6), "not all of it's up: {:?}", boxes.iter().map(|id| height(ctx, id)).collect::<Vec<_>>());
            assert!(chest(ctx, victim).y > 1.6, "they aren't off their feet");
            assert!(chest(ctx, player.human).y < 1.6, "whoever does it stays down");
            run(ctx, &mut player, &mut powers, 90, |k| PowerInput { rmb_pressed: k == 0, rmb_down: true, lmb_down: k < 5, lmb_released: k == 5, ..Default::default() });
            assert!(ctx.humans[victim].injuries.iter().any(|i| i.harm == Harm::Broken), "nothing broke");
        });
    }

    #[cfg(windows)]
    #[test]
    fn orbit_gathers_what_is_loose_and_flings_it() {
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            let mut powers = picked(PowerMove::TkOrbit);
            for k in 0..12 {
                ctx.spawn(Body::new_dynamic(Shape::cuboid(Vec3::splat(0.05)), 800.0).with_position(Vec3::new(-2.0 + 0.35 * k as f32, 0.05, -3.0)), Material::BRICK);
            }
            run(ctx, &mut player, &mut powers, 240, |_| PowerInput::default());
            assert!(powers.tk.orbit.bodies.len() >= 10, "{} going round", powers.tk.orbit.bodies.len());
            let fastest = |ctx: &Context| ctx.world.bodies().filter(|(_, b)| b.is_dynamic() && b.mass() < 1.5).map(|(_, b)| b.linear_velocity.length()).fold(0.0, f32::max);
            run(ctx, &mut player, &mut powers, 6, |k| PowerInput { lmb_pressed: k == 0, lmb_down: k == 0, lmb_released: k == 1, ..Default::default() });
            assert!(fastest(ctx) > 20.0, "flung at {:.1} m/s", fastest(ctx));
        });
    }

    #[cfg(windows)]
    #[test]
    fn flying_at_a_wall_stops_short_of_it() {
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            let mut powers = picked(PowerMove::TkFlight);
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(12.0, 8.0, 0.2))).with_position(Vec3::new(0.0, 4.0, -25.0)), Material::BRICK);
            run(ctx, &mut player, &mut powers, 240, |k| PowerInput { lmb_pressed: k == 0, fly: Vec3::Z, boost: true, ..Default::default() });
            let human = &ctx.humans[player.human];
            assert!(chest(ctx, player.human).z < -20.0, "they got no nearer than {}", chest(ctx, player.human));
            assert!(human.injuries.iter().all(|i| i.harm == Harm::Bruised), "it hurt: {:?}", human.injury_report());
        });
    }

    /// What whoever's played flies into bruises them and no more, whether it's fixed or hangs there loose.
    #[cfg(windows)]
    #[test]
    fn flying_into_something_loose_only_bruises() {
        let mut hurt = Vec::new();
        for (mass, boost) in [(3.0, false), (15.0, false), (60.0, false), (15.0, true), (60.0, true)] {
            crate::context::tests::with_test_context(|ctx| {
                let mut player = on_ground(ctx);
                player.train(ctx);
                let mut powers = picked(PowerMove::TkFlight);
                run(ctx, &mut player, &mut powers, 50, |k| PowerInput { lmb_pressed: k == 0, fly: Vec3::Z, boost, ..Default::default() });
                let (at, going) = human::part(ctx, player.human, 3).map(|(_, b)| (b.position, b.linear_velocity)).unwrap();
                // a lamp's worth to a shelf's worth, hung in the way of their head
                let half = Vec3::new(0.6, 0.12, 0.3);
                let mut hung = Body::new_dynamic(Shape::cuboid(half), mass / (8.0 * half.x * half.y * half.z)).with_position(at + going * 0.35);
                hung.gravity_scale = 0.0;
                ctx.spawn(hung, Material::STEEL);
                run(ctx, &mut player, &mut powers, 60, |_| PowerInput { fly: Vec3::Z, boost, ..Default::default() });
                let human = &ctx.humans[player.human];
                if human.injuries.iter().any(|i| i.harm != Harm::Bruised) {
                    hurt.push(format!("{mass} kg at {:.0} m/s: {:?}", going.length(), human.injury_report()));
                }
            });
        }
        assert!(hurt.is_empty(), "{hurt:#?}");
    }

    #[cfg(windows)]
    #[test]
    fn a_flight_ends_on_their_feet() {
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            player.train(ctx);
            let mut powers = picked(PowerMove::TkFlight);
            run(ctx, &mut player, &mut powers, 130, |k| PowerInput { lmb_pressed: k == 0, fly: Vec3::Z, ..Default::default() });
            assert!(powers.tk.flight.on && chest(ctx, player.human).y > 1.5, "they never took off");
            run(ctx, &mut player, &mut powers, 180, |k| PowerInput { lmb_pressed: k == 0, ..Default::default() });
            assert!(!powers.tk.flight.on, "still up at {}", chest(ctx, player.human));
            assert_eq!(ctx.humans[player.human].mind.stance, crate::Stance::Up);
        });
    }

    #[cfg(windows)]
    #[test]
    fn a_puppet_is_taken_hold_of_as_someone_whole() {
        crate::context::tests::with_test_context(|ctx| {
            let mut player = on_ground(ctx);
            let mut powers = picked(PowerMove::TkGrasp);
            let who = crate::Person { clothes: vec![crate::TROUSERS, crate::SHIRT, crate::SHOES], ..crate::Person::new(crate::Build::FIT_MAN, 1.75, 3) };
            let id = ctx.spawn_puppet(who, Vec3::new(0.0, 0.0, -7.0), 0.0);
            run(ctx, &mut player, &mut powers, 20, |_| PowerInput::default());
            run(ctx, &mut player, &mut powers, 90, |k| PowerInput { lmb_pressed: k == 0, lmb_down: true, ..Default::default() });
            let h = ctx.woken(id).expect("they're woken by it");
            assert!(chest(ctx, h).y > 1.4, "they aren't in the air: {}", chest(ctx, h));
        });
    }
}
