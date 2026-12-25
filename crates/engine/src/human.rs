//! People: a ragdoll of 16 rigid segments with the full anatomy inside (see `flesh`). Segment
//! masses and proportions follow de Leva (1996), joint ranges and twist follow clinical
//! range-of-motion tables (Norkin & White), passive joint damping is of the order measured for the
//! knee (about 1 N·m·s/rad, Riener & Fuhr 1998), and joint failure loads are in the range reported
//! for ligament and dislocation tests.

use crate::anatomy::{Kind, JOINTS};
use crate::build::{Build, Sex};
use crate::carve;
use crate::context::{Context, Destructible, ObjectId};
use crate::cloth::Garment;
use crate::face::{Features, Looks};
use crate::figure::Figure;
use crate::flesh::{self, Flesh};
use crate::folk::AlarmKind;
use crate::gait::{Placed, Pose, Skeleton, HIPS};
use crate::gore::{Bleed, Pulse};
use crate::grab::{self, Grab};
use crate::gut::Guts;
use crate::hair::Hat;
use crate::injury::{Harm, Injury};
use crate::mind::{self, Mind, Stance};
use crate::sound::SoundKind;
use crate::steady::{self, Asked, Steadied};
use crate::tear::{self, Link};
use crate::vitals::Vitals;
use crate::workshop::Later;
use glam::{Mat4, Quat, Vec3, Vec4};
use glengine_physics::{Body, BodyHandle, BodyKind, BrokenJoint, Hull, JointDesc, JointHandle, Rng, Shape, World};
use glengine_render::{MadeMesh, Material, MeshData, MeshMaker, Tissue};
use std::collections::VecDeque;
use std::sync::Arc;

/// Who someone is: what it takes to make them, whole or as a puppet, and the same whoever they're made as.
#[derive(Clone, Debug)]
pub struct Person {
    pub build: Build,
    /// How tall they are, m, and what they weigh, kg.
    pub height: f32,
    pub mass: f32,
    /// Years: hair goes grey and thin and lines deepen with it (see `Looks::aged`). At 25 and under none of it's begun.
    pub age: f32,
    /// What their face, hair and coloring come from.
    pub seed: u64,
    /// What they're wearing, in the order it goes on.
    pub clothes: Vec<Garment>,
    /// What's on their head, and what color it is.
    pub hat: Option<(Hat, Vec3)>,
    pub glasses: bool,
}

impl Person {
    /// Someone of `build` and `height`, weighing what that comes to, young and in nothing.
    pub fn new(build: Build, height: f32, seed: u64) -> Person {
        Person { build, height, mass: build.mass(height), age: 25.0, seed, clothes: Vec::new(), hat: None, glasses: false }
    }

    pub(crate) fn looks(&self) -> Looks {
        Looks::of(&self.build, self.age, self.seed).wearing(self.hat, self.glasses)
    }

    pub(crate) fn figure(&self) -> Figure {
        Figure::new(self.build, &self.clothes, &self.looks())
    }
}

pub struct Human {
    /// Who they are.
    pub person: Person,
    /// How they're drawn from far enough off, while there's nothing on them that wouldn't show (see `figure`).
    pub(crate) figure: Figure,
    /// Its pieces: the segments, the halves cuts leave of them, and gibs.
    pub parts: Vec<ObjectId>,
    /// By `JOINTS` order, then the false joints at broken bones.
    pub joints: Vec<JointHandle>,
    /// Muscles off: knocked out or dead.
    pub limp: bool,
    pub vitals: Vitals,
    /// Everything that has been done to them, oldest first.
    pub injuries: Vec<Injury>,
    /// What's left of the muscles at each joint, by `JOINTS` order: towards a hinge's lower limit
    /// and towards its upper, 0 to 1.
    pub muscles: [[f32; 2]; JOINT_COUNT],
    /// How strong they are with a weapon in their hands, and how quick on their feet, against anyone else their size: 1 for most
    /// people. Not how hard their joints are driven: arms twice as strong tore a rifle out of their own grip as it came up.
    pub strength: f32,
    pub agility: f32,
    /// How much harder a knock to the head it takes to put them out than anyone else, how much more pain to put them down, by its
    /// square how much sooner that fades and by its cube how much sooner they come round: 1 for most people. Whoever's played can't spend half a minute on the floor each time they run into a door.
    pub hardy: f32,
    /// How well each hand can hold on, left then right, 0 to 1.
    pub grip: [f32; 2],
    /// Whether each leg can take their weight, left then right.
    pub legs: [bool; 2],
    /// What they feel and how they're reacting (see `mind`).
    pub mind: Mind,
    pub(crate) flesh: Flesh,
    /// What's come out of their belly.
    pub(crate) guts: Option<Guts>,
    pub(crate) mass_per_cell: Vec<f32>,
    /// Where broken limbs hang by their soft tissue (see `tear`); their joints are among `joints`.
    pub(crate) links: Vec<Link>,
    drives: [Drive; JOINT_COUNT],
    balance: Balance,
    /// The head's velocity and spin last step, to feel a blow by.
    head: Option<(Vec3, Vec3)>,
    /// The chest's velocity last step.
    chest: Option<Vec3>,
    /// What each hand is holding, left then right, by the joint that holds it.
    held: [Option<JointHandle>; 2],
    /// What a shoulder, elbow and wrist are being turned to on purpose, left then right, over whatever
    /// the arm would do by itself (see `player`).
    pub(crate) arms: [Option<[Quat; 3]>; 2],
    pub(crate) kick: Option<(usize, f32)>,
    /// How the head's turned from the chest to look at something on purpose.
    pub(crate) gaze: Option<Quat>,
    /// Whether each hand's closed on something without `held`, as on a steering wheel.
    pub(crate) grasp: [bool; 2],
    /// Sat in something: not standing up, nor trying to.
    pub(crate) seated: bool,
    /// Pulled about by something other than their own legs (see `telekinesis`): the muscles are asked for these turns
    /// at this effort instead of anything they'd decide, and nothing tries to stand.
    pub(crate) seized: Option<([Quat; JOINT_COUNT], f32)>,
    /// Held up and moved along by more than their own balance, as whoever's played is (see `steady`).
    pub(crate) steadied: Option<Steadied>,
    /// What they have hold of with a bare hand, and who has hold of them (see `grab`).
    pub(crate) grab: Option<Grab>,
    pub(crate) gripped_by: Option<usize>,
    /// Those of their arms that were inside something fixed when they became a person, and go through it till they're out of it.
    caught: Vec<BodyHandle>,
    /// They're not having it, and don't go where they're pulled.
    pub(crate) resists: bool,
    /// Shut in somewhere out of sight, where nothing happens to them (see `stash`).
    pub(crate) stowed: bool,
    /// Where they've been told to walk, as a velocity over the ground (see `Human::walk`).
    pub(crate) walking: Option<Vec3>,
    /// Getting up: where the pelvis lay and the way they'll face, and how long they've been at it.
    rising: Option<((Vec3, Vec3), f32)>,
    /// How long they've been lying there, s.
    sprawled: f32,
    pub(crate) airway: Airway,
    /// Taken out of the world: there's nobody here (see `retire`).
    pub gone: bool,
    /// Drawn as a figure, being far enough off, and which of its meshes was last used; and what their face and hair are
    /// drawn from, on its way.
    pub(crate) coarse: bool,
    /// Their own skin, wounds and clothes aren't drawn, but something that stands for them: a figure, or what's in `afar`.
    pub(crate) stood_for: bool,
    pub(crate) afar: crate::afar::Afar,
    pub(crate) level: Option<usize>,
    pub(crate) features: Option<Later<Features>>,
}

/// Blood where a hurt airway shows it: what runs from the nose and from the mouth, and what's got down the
/// windpipe to be coughed up, each in mL/s. All three are estimates.
#[derive(Clone, Copy, Default)]
pub(crate) struct Airway {
    pub(crate) nose: f32,
    pub(crate) mouth: f32,
    pub(crate) windpipe: f32,
    /// How much of the nose's and the mouth's is already running.
    running: [f32; 2],
    /// Seconds until the next cough.
    cough: f32,
    /// Seconds a cough's strain has left to go.
    strain: f32,
}

impl Human {
    /// Pressure inside the belly, mmHg: 5 to 7 lying slack, 17 to 20 sat or stood up, and 66 to 108 at a cough
    /// (measured). Doubled up in pain it's taken as 40, an estimate.
    pub(crate) fn belly_pressure(&self, ctx: &Context) -> f32 {
        let upright = self.parts.first().and_then(|&p| ctx.world.body(ctx.objects.get(p)?.body?)).map_or(0.0, |pelvis| (pelvis.rotation * Vec3::Y).y.max(0.0));
        let held = if self.limp { 0.0 } else { 14.0 * upright };
        let straining = if self.limp { 0.0 } else { 34.0 * (self.mind.pain - 0.5).clamp(0.0, 1.0) * 2.0 };
        6.0 + held.max(straining).max(if self.airway.strain > 0.0 { 80.0 } else { 0.0 })
    }
}

pub const JOINT_COUNT: usize = JOINTS.len();

/// What one joint's muscles are working towards.
struct Drive {
    /// A turn from the standing pose in the standing frame, and how hard, 0 to 1.
    bend: Quat,
    effort: f32,
    /// Commands on their way to the muscle: how long until it acts on each, and the command.
    queued: VecDeque<(f32, Quat, f32)>,
    /// How far the muscle has switched on, 0 to 1.
    activation: f32,
}

/// From a command reaching a muscle to it pulling (the electromechanical delay, 20 to 40 ms), then
/// how quickly it switches fully on (10 to 20 ms) and back off.
const MUSCLE_DELAY: f32 = 0.03;
const ACTIVATION_TIME: f32 = 0.015;
const DEACTIVATION_TIME: f32 = 0.05;

/// Peak torque (N·m) each joint's muscles manage, towards a hinge's lower and upper limits, and how
/// fast (rad/s) they could turn it unloaded. Torques are the middle of measured adult male ranges;
/// the knee's speed is from Hill fits to knee extension and the others are estimated alongside it.
const MUSCLES: [([f32; 2], f32); 9] = [
    ([70.0; 2], 10.0),
    ([225.0; 2], 10.0),
    ([225.0; 2], 10.0),
    ([200.0; 2], 15.0),
    // knee: straightening, bending
    ([265.0, 135.0], 20.0),
    // ankle: toes up, toes down
    ([50.0, 185.0], 15.0),
    ([90.0; 2], 20.0),
    // elbow: straightening, bending
    ([75.0, 130.0], 20.0),
    ([30.0; 2], 25.0),
];

/// Joints by `JOINTS` order: the trunk's, then from `LEFT` and `RIGHT` on, each limb's.
pub const NECK: usize = 0;
pub const LEFT: usize = 3;
pub const RIGHT: usize = 9;
pub const HIP: usize = 0;
pub const KNEE: usize = 1;
pub const ANKLE: usize = 2;
pub const SHOULDER: usize = 3;
pub const ELBOW: usize = 4;
pub const WRIST: usize = 5;

/// Which of the trunk's joints or which joint of a limb, as `MUSCLES` lists them.
fn joint_type(joint: usize) -> usize {
    if joint < LEFT { joint } else { LEFT + (joint - LEFT) % 6 }
}

fn muscle_of(joint: usize) -> ([f32; 2], f32) {
    MUSCLES[joint_type(joint)]
}

/// Cross-section of a segment: height offset, half-width, half-depth, forward offset (meters).
type Ring = (f32, f32, f32, f32);

pub(crate) struct Segment {
    /// Fraction of total body mass.
    pub(crate) mass: f32,
    /// Where the segment's own frame sits in the standing pose, relative to the feet.
    pub(crate) origin: Vec3,
    rings: Vec<Ring>,
    extra: Vec<Vec3>,
    /// Impact (N·s) that breaks the bone inside.
    pub(crate) toughness: f32,
}

impl Segment {
    /// The segment's outline in its own frame, for a 1.75 m person.
    pub(crate) fn outline(&self) -> Vec<Vec3> {
        let mut points = ring_points(&self.rings);
        points.extend(&self.extra);
        points
    }
}

fn ring_points(rings: &[Ring]) -> Vec<Vec3> {
    let mut points = Vec::new();
    for &(y, rx, rz, dz) in rings {
        for k in 0..14 {
            let a = k as f32 / 14.0 * std::f32::consts::TAU;
            points.push(Vec3::new(rx * a.cos(), y, rz * a.sin() + dz));
        }
    }
    points
}

/// Reference proportions for a 1.75 m adult; everything is scaled by stature.
fn segments(side: f32) -> [Segment; 6] {
    let s = side;
    [
        Segment {
            mass: 0.1416,
            origin: Vec3::new(s * 0.09, 0.72, 0.0),
            rings: vec![(0.21, 0.085, 0.09, 0.0), (0.1, 0.075, 0.078, 0.005), (-0.06, 0.06, 0.062, 0.0), (-0.21, 0.05, 0.05, 0.0)],
            extra: vec![],
            toughness: 70.0,
        },
        Segment {
            mass: 0.0433,
            origin: Vec3::new(s * 0.09, 0.29, 0.0),
            rings: vec![(0.21, 0.05, 0.05, 0.0), (0.12, 0.055, 0.058, -0.012), (0.0, 0.045, 0.045, -0.005), (-0.17, 0.032, 0.032, 0.0), (-0.22, 0.03, 0.03, 0.0)],
            extra: vec![],
            toughness: 45.0,
        },
        Segment {
            mass: 0.0137,
            origin: Vec3::new(s * 0.09, 0.04, 0.0),
            rings: vec![],
            extra: [(-0.04, -0.06, 0.035), (-0.04, 0.15, 0.045), (-0.04, 0.21, 0.03), (0.035, -0.04, 0.03), (0.0, 0.15, 0.035), (-0.01, 0.21, 0.02)]
                .iter()
                .flat_map(|&(y, z, w)| [Vec3::new(-w, y, z), Vec3::new(w, y, z)])
                .collect(),
            toughness: 30.0,
        },
        Segment {
            mass: 0.0271,
            origin: Vec3::new(s * 0.2, 1.29, 0.0),
            rings: vec![(0.14, 0.05, 0.05, 0.0), (0.05, 0.045, 0.042, 0.0), (-0.14, 0.036, 0.036, 0.0)],
            extra: vec![],
            toughness: 40.0,
        },
        Segment {
            mass: 0.0162,
            origin: Vec3::new(s * 0.2, 1.015, 0.0),
            rings: vec![(0.135, 0.038, 0.038, 0.0), (0.08, 0.04, 0.035, 0.0), (-0.135, 0.025, 0.02, 0.0)],
            extra: vec![],
            toughness: 35.0,
        },
        Segment {
            mass: 0.0061,
            origin: Vec3::new(s * 0.2, 0.79, 0.0),
            rings: vec![(0.09, 0.016, 0.03, 0.0), (0.03, 0.016, 0.046, 0.0), (-0.04, 0.012, 0.042, 0.0), (-0.1, 0.006, 0.022, 0.0)],
            extra: vec![],
            toughness: 20.0,
        },
    ]
}

fn trunk() -> [Segment; 4] {
    [
        Segment {
            mass: 0.1117,
            origin: Vec3::new(0.0, 1.0, 0.0),
            rings: vec![(-0.12, 0.15, 0.09, 0.0), (-0.05, 0.165, 0.105, 0.0), (0.075, 0.14, 0.1, 0.0)],
            extra: vec![],
            toughness: 90.0,
        },
        Segment {
            mass: 0.1633,
            origin: Vec3::new(0.0, 1.18, 0.0),
            rings: vec![(-0.105, 0.14, 0.1, 0.0), (0.0, 0.135, 0.095, 0.0), (0.11, 0.14, 0.1, 0.0)],
            extra: vec![],
            toughness: 50.0,
        },
        Segment {
            mass: 0.1596,
            origin: Vec3::new(0.0, 1.36, 0.0),
            rings: vec![(-0.07, 0.14, 0.1, 0.0), (0.0, 0.16, 0.11, 0.0), (0.07, 0.16, 0.085, -0.01), (0.1, 0.07, 0.06, -0.01)],
            extra: vec![],
            toughness: 80.0,
        },
        Segment {
            mass: 0.0694,
            origin: Vec3::new(0.0, 1.63, 0.0),
            rings: vec![
                (-0.15, 0.055, 0.055, -0.01),
                (-0.1, 0.055, 0.065, 0.02),
                (-0.06, 0.07, 0.09, 0.015),
                (0.0, 0.078, 0.1, 0.0),
                (0.06, 0.07, 0.09, 0.0),
                (0.1, 0.045, 0.06, 0.0),
            ],
            extra: vec![Vec3::new(0.0, 0.12, 0.0)],
            toughness: 45.0,
        },
    ]
}

/// Starts making, in the workshop, what someone of `build` in `garments` is made from: the build's template,
/// a second or two's work, and each garment's pattern. Whoever is spawned like that later doesn't wait for it.
pub fn prepare(build: Build, garments: &[Garment]) {
    let garments = garments.to_vec();
    crate::workshop::later(false, move || crate::drape::prepare(&flesh::Template::of(&build), &garments));
}

/// Whether what `prepare` was asked to make is there, so that spawning and dressing someone like that now wouldn't hold the frame
/// up. A run that takes fixed steps waits for nothing to be ready, or it wouldn't come out the same twice.
pub fn ready(ctx: &Context, build: &Build, garments: &[Garment]) -> bool {
    !ctx.can_wait() || flesh::Template::is_made(build) && crate::drape::is_prepared(build, garments)
}

/// Puts `garments` on someone (see `cloth`), replacing what they wore.
pub fn dress(ctx: &mut Context, human: usize, garments: &[Garment]) {
    for old in std::mem::take(&mut ctx.humans[human].flesh.clothes).into_iter().filter_map(|w| w.object) {
        ctx.despawn(old);
    }
    let objects = garments.iter().map(|g| g.loose().then(|| ctx.spawn_mesh(&MeshData::default(), Mat4::IDENTITY))).collect();
    let human = &mut ctx.humans[human];
    human.flesh.dress(garments, objects);
    human.flesh.changed = true;
    human.person.clothes = garments.to_vec();
    human.figure = human.person.figure();
}

/// A hand closes on `object`, left hand 0, right 1, wherever the object is now. Skin on a wooden or
/// leather grip holds with about 0.6 of the grip force, and a man's hand grips with about 450 N, so
/// a hard enough wrench tears it free. It's dropped when the grip fails (a cut nerve or tendon, a
/// broken arm) or they pass out.
pub fn hold(ctx: &mut Context, human: usize, hand: usize, object: ObjectId) -> bool {
    const HAND_FORCE: f32 = 450.0;
    let piece = [9, 15][hand];
    let Some(palm) = ctx.humans[human].flesh.pieces.iter().position(|p| p.segment == piece).and_then(|k| ctx.objects.get(ctx.humans[human].flesh.pieces[k].object)).and_then(|o| o.body) else { return false };
    let (Some(grip), Some(at)) = (ctx.objects.get(object).and_then(|o| o.body), ctx.world.body(palm).map(|b| b.position)) else { return false };
    let strength = ctx.humans[human].grip[hand];
    // what's heavier than a rifle is carried on a sling or a harness that takes most of its weight, so the hold has more to it
    // in proportion to what it holds: up to eight times as much, for the 40 kg of a minigun (an estimate)
    let sling = ctx.world.body(grip).map_or(1.0, |b| (b.mass() / 5.0).clamp(1.0, 8.0));
    let desc = JointDesc::weld(at).breakable(HAND_FORCE * 2.0 * 0.6 * strength * sling).breakable_torque(90.0 * strength * sling).tolerates(0.08 * sling.min(2.0));
    let Some(joint) = ctx.world.add_joint(palm, grip, desc) else { return false };
    if let Some(old) = ctx.humans[human].held[hand].replace(joint) {
        ctx.world.remove_joint(old);
    }
    true
}

/// Puts someone's body where `hips`, the point between their hip joints, is at `at` with the trunk turned
/// `turn` and each joint bent as `bends` says, moving at `velocity`.
pub(crate) fn arrange(ctx: &mut Context, human: usize, at: Vec3, turn: Quat, bends: &[Quat; JOINT_COUNT], velocity: Vec3) {
    let flesh = &ctx.humans[human].flesh;
    let (scale, build) = (flesh.scale, flesh.template.build);
    let placed = Skeleton::of(&build).placed(at, turn, bends, scale);
    let pieces: Vec<(Option<BodyHandle>, usize, Vec3)> = flesh.pieces.iter().map(|p| (ctx.objects.get(p.object).and_then(|o| o.body), p.segment, p.origin)).collect();
    for (body, segment, origin) in pieces {
        let Some(body) = body.and_then(|b| ctx.world.body_mut(b)) else { continue };
        let (turn, from) = placed[segment];
        let (at, rotation) = rest_of(&build, segment, origin, scale, turn);
        (body.position, body.rotation) = (from + at, rotation);
        (body.linear_velocity, body.angular_velocity) = (velocity, Vec3::ZERO);
        body.wake();
    }
    let human = &mut ctx.humans[human];
    human.balance = Balance { face: human.balance.face, crouch: human.balance.crouch, ..Balance::default() };
    (human.head, human.chest, human.rising) = (None, None, None);
    if let Some(steadied) = &mut human.steadied {
        steadied.moved();
    }
}

/// Opens a hand, left 0, right 1.
pub fn release(ctx: &mut Context, human: usize, hand: usize) {
    if let Some(joint) = ctx.humans[human].held[hand].take() {
        ctx.world.remove_joint(joint);
    }
}

/// Whether a hand still has hold of something.
pub fn holding(ctx: &Context, human: usize, hand: usize) -> bool {
    ctx.humans[human].held[hand].is_some_and(|j| ctx.world.joint(j).is_some())
}

/// Lets go of whatever a hand can no longer hold.
fn let_go(ctx: &mut Context, h: usize) {
    for hand in 0..2 {
        let human = &ctx.humans[h];
        let Some(joint) = human.held[hand] else { continue };
        if human.limp || human.grip[hand] < 0.2 || ctx.world.joint(joint).is_none() {
            ctx.world.remove_joint(joint);
            ctx.humans[h].held[hand] = None;
        }
    }
}

/// How far the skin and fat over a limb press in against another limb, m. Skin and the fat under it
/// are 5 to 20 mm thick over most of the body and give several millimeters under a light load; the
/// thighs' shapes meet by 4 mm standing, and without this their hips and their contact fight.
const FLESH_GIVE: f32 = 0.006;

/// Friction of everything but the feet. Pedestrians thrown along a road slide at 0.6 to 0.7 (accident reconstruction).
pub(crate) const SLIDES: f32 = 0.65;

/// Each segment's share of a woman's mass in `skeleton`'s order, by de Leva (1996)'s figures for women: more of hers
/// is in her lower trunk and thighs than a man's, less in her chest and arms (RESEARCH.md, Segment parameters).
const HER_SEGMENTS: [f32; 16] = [0.1247, 0.1465, 0.1545, 0.0668, 0.1478, 0.0481, 0.0129, 0.0255, 0.0138, 0.0056, 0.1478, 0.0481, 0.0129, 0.0255, 0.0138, 0.0056];

/// Spawns a man standing on `feet`, facing `facing` radians around +Y from +Z, `height` m tall and
/// `mass` kg, with the whole anatomy inside. They hold their pose and keep their balance until
/// something stops them (see `Human`).
pub fn spawn_human(ctx: &mut Context, feet: Vec3, facing: f32, height: f32, mass: f32) -> usize {
    spawn_built(ctx, feet, facing, height, mass, Build::MAN)
}

/// Someone of `build`, `height` tall, standing at `feet` and facing `facing` (radians about up from +Z).
pub fn spawn_built(ctx: &mut Context, feet: Vec3, facing: f32, height: f32, mass: f32, build: Build) -> usize {
    let seed = ctx.next_seed().wrapping_mul(0x9E37_79B9_7F4A_7C15);
    spawn_person(ctx, feet, facing, &Person { mass, ..Person::new(build, height, seed) })
}

/// `person`, dressed, standing at `feet` and facing `facing` (radians about up from +Z).
pub fn spawn_person(ctx: &mut Context, feet: Vec3, facing: f32, person: &Person) -> usize {
    // on whatever's there to stand on, a kerb or a floor: feet put into something solid are torn off
    let up = ctx.world.raycast(feet + Vec3::Y * 0.7, Vec3::NEG_Y, 0.75).map_or(0.0, |hit| hit.point.y - feet.y);
    let feet = feet + Vec3::Y * (up.max(0.0) + flesh::HEEL_PAD * person.height / 1.75);
    embody(ctx, person, Whole::new(person), feet, facing)
}

/// Everything about someone that takes a while to make, which is anything up to a tenth of a second: so that whoever may
/// be wanted can be made ahead of time, on another thread (see `workshop`). It's in no world yet.
pub(crate) struct Whole {
    flesh: Flesh,
    /// Each segment's body, standing at the origin, and where its middle is in the standing body.
    bodies: Vec<(Body, Vec3)>,
}

impl Whole {
    pub(crate) fn new(person: &Person) -> Whole {
        let build = person.build;
        let template = flesh::Template::of(&build);
        let scale = person.height / 1.75;
        let segs = skeleton();
        let bodies: Vec<(Body, Vec3)> = template
            .hulls
            .iter()
            .enumerate()
            .map(|(i, hull)| {
                // each segment's body is the skin round it, at its full share of the body's mass
                let (hull, center) = hull.scaled(scale).centered();
                let density = share(&segs, &build, i) * person.mass / hull.volume();
                let mut body = Body::new_dynamic(Shape::Hull(Arc::new(hull)), density).with_friction(if matches!(i, 6 | 12) { 0.9 } else { SLIDES });
                body.angular_damping = 0.4;
                body.linear_damping = 0.05;
                // limbs meet each other whatever group the whole person is put in (see `Player::join`)
                (body.give, body.collides_in_group) = (FLESH_GIVE * scale, true);
                (body, center)
            })
            .collect();
        let nowhere = ObjectId::from_bits(u64::MAX);
        let pieces = bodies.iter().map(|b| (nowhere, b.1)).collect();
        let mut flesh = Flesh::new(template, nowhere, nowhere, scale, pieces, person.looks(), person.seed);
        flesh.dress(&person.clothes, person.clothes.iter().map(|g| g.loose().then_some(nowhere)).collect());
        Whole { flesh, bodies }
    }

    /// Makes how they're drawn from close to as well, whole and hanging still: their skin with whatever's drawn with it,
    /// and each of the clothes that has a mesh of its own.
    pub(crate) fn drawn(&mut self, maker: &MeshMaker) -> Drawn {
        self.flesh.face.get_or_init(|| Features::new(&self.flesh.template, &self.flesh.looks));
        let joined = whole_joints();
        let skin = self.flesh.mesh_shown(&joined).0;
        let group = self.flesh.groups(&joined);
        let clothes = self.flesh.clothes.iter_mut().map(|w| w.object.is_some().then(|| maker.make(&w.hang_still(&group)))).collect();
        Drawn { skin: maker.make(&skin), clothes }
    }

    /// Puts what's drawn of them in the world, out of sight until it's wanted.
    pub(crate) fn show(&mut self, ctx: &mut Context, drawn: Drawn) {
        let anatomy = ctx.anatomy_of(&self.flesh.template.build);
        self.flesh.mesh = ctx.spawn_made(drawn.skin);
        ctx.objects.get_mut(self.flesh.mesh).unwrap().anatomy = Some((1.0, anatomy));
        for (worn, mesh) in self.flesh.clothes.iter_mut().zip(drawn.clothes) {
            worn.object = mesh.map(|mesh| ctx.spawn_made(mesh));
        }
    }

    /// Whether that's been done.
    pub(crate) fn is_shown(&self, ctx: &Context) -> bool {
        ctx.objects.get(self.flesh.mesh).is_some()
    }

    /// What `show` made.
    pub(crate) fn objects(&self) -> impl Iterator<Item = ObjectId> + '_ {
        std::iter::once(self.flesh.mesh).chain(self.flesh.clothes.iter().filter_map(|w| w.object))
    }
}

/// Someone's skin, with what's drawn along with it, and each of the clothes that has a mesh of its own.
pub(crate) struct Drawn {
    skin: MadeMesh,
    clothes: Vec<Option<MadeMesh>>,
}

/// The pairs of segments the joints of someone in one piece hold together, in the order of their joints.
pub(crate) fn whole_joints() -> Vec<(usize, usize)> {
    joint_specs().into_iter().map(|(a, b, _)| (a, b)).collect()
}

/// Segment `i`'s share of the mass of someone of `build`.
fn share(segs: &[Segment], build: &Build, i: usize) -> f32 {
    if build.sex == Sex::Female { HER_SEGMENTS[i] } else { segs[i].mass }
}

/// Puts someone made ahead of time into the world, standing at `feet`.
pub(crate) fn embody(ctx: &mut Context, person: &Person, whole: Whole, feet: Vec3, facing: f32) -> usize {
    let Whole { mut flesh, bodies } = whole;
    let build = person.build;
    let anatomy = ctx.anatomy_of(&build);
    let (segs, scale) = (skeleton(), flesh.scale);
    let turn = Quat::from_rotation_y(facing);
    let mut parts = Vec::with_capacity(segs.len());
    for (i, (seg, (body, center))) in segs.iter().zip(bodies).enumerate() {
        let (at, rotation) = rest_of(&build, i, center, scale, turn);
        // the skin is drawn by `Flesh`, so the body draws nothing of its own
        let id = ctx.spawn_with_mesh(body.with_position(feet + at).with_rotation(rotation), MeshData::default(), Material::SKIN);
        let object = ctx.objects.get_mut(id).unwrap();
        object.destructible = Some(Destructible { toughness: seg.toughness, ..Destructible::flesh() });
        object.bleeds = true;
        // detail space is the standing body, so broken flesh shows the anatomy that was there
        object.detail_origin = center;
        object.anatomy = Some((scale, anatomy));
        parts.push(id);
        flesh.pieces[i].object = id;
    }

    let mut joints = Vec::with_capacity(segs.len());
    for (a, b, desc) in joint_specs() {
        let body = |i: usize| ctx.objects.get(parts[i]).and_then(|o| o.body).unwrap();
        let desc = rotate_desc(stood(desc, &build, b), turn, feet, scale);
        if let Some(j) = ctx.world.add_joint(body(a), body(b), desc) {
            joints.push(j);
        }
    }

    // someone who's been seen close to already has their skin, and it's shown as it is until something changes it
    if ctx.objects.get(flesh.mesh).is_some() {
        ctx.skin_as_built(flesh.mesh, whole_joints());
        for object in std::iter::once(flesh.mesh).chain(flesh.clothes.iter().filter_map(|w| w.object)) {
            ctx.objects.get_mut(object).unwrap().hidden = false;
        }
    } else {
        flesh.mesh = ctx.spawn_mesh(&MeshData::default(), Mat4::IDENTITY);
        ctx.objects.get_mut(flesh.mesh).unwrap().anatomy = Some((1.0, anatomy));
        for worn in flesh.clothes.iter_mut().filter(|w| w.object.is_some()) {
            worn.object = Some(ctx.spawn_mesh(&MeshData::default(), Mat4::IDENTITY));
        }
        flesh.changed = true;
    }
    flesh.walls_object = ctx.spawn_mesh(&MeshData::default(), Mat4::IDENTITY);
    let walls = ctx.objects.get_mut(flesh.walls_object).unwrap();
    walls.material = Material::FLESH;
    walls.anatomy = Some((1.0, anatomy));
    let mass_per_cell = flesh.template.cells.of.iter().enumerate().map(|(i, cells)| share(&segs, &build, i) * person.mass / cells.len() as f32).collect();
    let human = Human::new(person.clone(), parts, joints, flesh, mass_per_cell);
    // where someone who's gone was, if there's such a place
    match ctx.humans.iter().position(|h| h.gone) {
        Some(h) => {
            ctx.humans[h] = human;
            h
        }
        None => {
            ctx.humans.push(human);
            ctx.humans.len() - 1
        }
    }
}

/// How far from where `placed` has them somebody has to be put to have room to be a person in: with no more of them than gives inside
/// anything that stays where it is, but for their arms (see `catch_arms`), and out in the open near `stood`, where they last were clear
/// of everything. None if there's nowhere near. Made a person inside a wall, they were thrown out of it hard enough to tear them apart
/// and to burst whatever it was.
pub(crate) fn room_for(ctx: &Context, person: &Person, whole: &Whole, placed: &[Placed; 16], at: Vec3, stood: Vec3) -> Option<Vec3> {
    /// How deep a part can be in something and only be pressed out of it gently, and how deep a foot can, by a kerb it's going up, m.
    const GIVES: f32 = 0.04;
    const KERB: f32 = 0.12;
    /// How high over the ground it's looked for from, and how far up or down from there they can be put, m.
    const OVER: f32 = 1.0;
    const STEP: f32 = 0.5;
    let scale = person.height / 1.75;
    let parts: Vec<(f32, Body)> = whole.bodies.iter().enumerate().filter(|(s, _)| !ARMS.contains(s)).map(|(s, (body, center))| {
        let (turn, from) = placed[s];
        let (at, turned) = rest_of(&person.build, s, *center, scale, turn);
        (if FEET.contains(&s) { KERB } else { GIVES }, body.clone().with_position(from + at).with_rotation(turned))
    }).collect();
    let fits = |aside: Vec3| parts.iter().all(|(gives, part)| !ctx.world.is_inside(&part.clone().with_position(part.position + aside), *gives, |h, b| stays(ctx, h, b)));
    if fits(Vec3::ZERO) {
        return Some(Vec3::ZERO);
    }
    let rings = [0.15, 0.3, 0.5, 0.8, 1.1, 1.5, 2.0].into_iter().flat_map(|ring| (0..12).map(move |k| Quat::from_rotation_y(k as f32 / 12.0 * std::f32::consts::TAU) * Vec3::Z * ring));
    std::iter::once((stood - at).with_y(0.0)).chain(rings).find_map(|aside| {
        let (from, over) = (stood + Vec3::Y * OVER, at + aside + Vec3::Y * OVER);
        let way = over - from;
        // not out through the other side of what they're in
        if ctx.world.raycast_filtered(from, way.normalize_or(Vec3::Y), way.length(), |h, b| stays(ctx, h, b)).is_some() {
            return None;
        }
        let ground = ctx.world.raycast_filtered(over, Vec3::NEG_Y, OVER + STEP, |h, b| stays(ctx, h, b)).filter(|hit| hit.normal.y > 0.7 && hit.distance > OVER - STEP)?;
        let aside = aside + Vec3::Y * (ground.point.y - at.y);
        fits(aside).then_some(aside)
    })
}

/// Whether somebody pressed against it would go before it did: it's fixed, or it's heavy and at rest.
fn stays(ctx: &Context, handle: BodyHandle, body: &Body) -> bool {
    const HEAVY: f32 = 30.0;
    body.kind == BodyKind::Static || body.is_sleeping() && (body.mass() > HEAVY || ctx.world.group_of(handle).is_some())
}

/// Has their arms go through whatever's fixed that they're reaching into, a shelf mostly, till they're out of it. They were wrenched
/// off getting out.
pub(crate) fn catch_arms(ctx: &mut Context, h: usize) {
    const IN: f32 = 0.02;
    for segment in ARMS {
        let Some(handle) = body_of(ctx, h, segment) else { continue };
        if ctx.world.body(handle).is_some_and(|arm| ctx.world.is_inside(arm, IN, |_, b| b.kind == BodyKind::Static)) {
            ctx.world.body_mut(handle).unwrap().passes_fixed = true;
            ctx.humans[h].caught.push(handle);
        }
    }
}

/// Lets those that have got out touch things again.
fn free_arms(ctx: &mut Context, h: usize) {
    let mut caught = std::mem::take(&mut ctx.humans[h].caught);
    caught.retain(|&handle| {
        let Some(arm) = ctx.world.body(handle) else { return false };
        let still_in = ctx.world.is_inside(arm, 0.0, |_, b| b.kind == BodyKind::Static);
        if !still_in {
            ctx.world.body_mut(handle).unwrap().passes_fixed = false;
        }
        still_in
    });
    ctx.humans[h].caught = caught;
}

/// Puts each of someone's segments where `placed` has it, moving as it must have been to get there from `before` in `step`
/// seconds.
pub(crate) fn place(ctx: &mut Context, h: usize, placed: &[Placed; 16], before: &[Placed; 16], step: f32) {
    place_those(ctx, h, placed, before, step, |_| true);
}

/// The same for those of their pieces `which` picks.
pub(crate) fn place_those(ctx: &mut Context, h: usize, placed: &[Placed; 16], before: &[Placed; 16], step: f32, which: impl Fn(BodyHandle) -> bool) {
    let flesh = &ctx.humans[h].flesh;
    let (scale, build) = (flesh.scale, flesh.template.build);
    let pieces: Vec<(Option<BodyHandle>, usize, Vec3)> = flesh.pieces.iter().map(|p| (ctx.objects.get(p.object).and_then(|o| o.body), p.segment, p.origin)).collect();
    for (body, segment, origin) in pieces {
        let Some(body) = body.filter(|&b| which(b)).and_then(|b| ctx.world.body_mut(b)) else { continue };
        let [(at, turned), (was, from)] = [placed, before].map(|placed| {
            let (turn, from) = placed[segment];
            let (at, turned) = rest_of(&build, segment, origin, scale, turn);
            (from + at, turned)
        });
        (body.position, body.rotation) = (at, turned);
        (body.linear_velocity, body.angular_velocity) = ((at - was) / step, turn_to(from, turned) / step);
        body.wake();
    }
}

/// The pose someone in one piece is in, and where the ground's middle under their hips is and which way they face.
pub(crate) fn pose_now(ctx: &Context, h: usize) -> Option<(Pose, Vec3, f32)> {
    let flesh = &ctx.humans.get(h)?.flesh;
    let bodies: Vec<&Body> = flesh.pieces.iter().filter_map(|p| ctx.world.body(ctx.objects.get(p.object)?.body?)).collect();
    if bodies.len() != 16 {
        return None;
    }
    let pose = pose_of(&flesh.template.build, flesh.scale, |s| (bodies[s].position, bodies[s].rotation, flesh.pieces[s].origin));
    let ahead = pose.turn * Vec3::Z;
    let feet = (bodies[6].position.y.min(bodies[12].position.y) - SOLE * flesh.scale).min(pose.hips.y);
    Some((pose, pose.hips.with_y(feet), ahead.x.atan2(ahead.z)))
}

/// Takes someone out of the world, leaving nobody in their place in `Context::humans`.
pub fn retire(ctx: &mut Context, h: usize) {
    let Some(human) = ctx.humans.get_mut(h) else { return };
    human.gone = true;
    human.limp = true;
    human.vitals.conscious = false;
    human.guts = None;
    human.afar.forget(&mut ctx.renderer);
    let flesh = &mut human.flesh;
    let objects: Vec<ObjectId> = human.parts.drain(..).chain([flesh.mesh, flesh.walls_object]).chain(flesh.clothes.iter().filter_map(|w| w.object)).collect();
    flesh.pieces.clear();
    let heavy = flesh.empty();
    crate::workshop::later(false, move || drop(heavy));
    human.joints.clear();
    human.links.clear();
    let mesh = human.flesh.mesh;
    ctx.forget_skin(mesh);
    for id in objects {
        ctx.despawn(id);
    }
}

impl Human {
    fn new(person: Person, parts: Vec<ObjectId>, joints: Vec<JointHandle>, flesh: Flesh, mass_per_cell: Vec<f32>) -> Human {
        Human {
            figure: person.figure(),
            parts,
            joints,
            limp: false,
            vitals: Vitals::new(person.mass, flesh.template.clone()),
            person,
            injuries: Vec::new(),
            muscles: [[1.0; 2]; JOINT_COUNT],
            strength: 1.0,
            agility: 1.0,
            hardy: 1.0,
            grip: [1.0; 2],
            legs: [true; 2],
            mind: Mind::default(),
            flesh,
            guts: None,
            mass_per_cell,
            links: Vec::new(),
            drives: std::array::from_fn(|_| Drive { bend: Quat::IDENTITY, effort: 1.0, queued: VecDeque::new(), activation: 1.0 }),
            balance: Balance::default(),
            head: None,
            chest: None,
            held: [None; 2],
            arms: [None; 2],
            kick: None,
            gaze: None,
            grasp: [false; 2],
            seated: false,
            seized: None,
            steadied: None,
            grab: None,
            gripped_by: None,
            resists: false,
            caught: Vec::new(),
            stowed: false,
            walking: None,
            rising: None,
            sprawled: 0.0,
            airway: Airway::default(),
            gone: false,
            coarse: false,
            stood_for: false,
            afar: Default::default(),
            level: None,
            features: None,
        }
    }

    /// Whether there's nothing on their skin or their clothes that would show, and nothing wrong with them.
    pub(crate) fn unmarked(&self) -> bool {
        let flesh = &self.flesh;
        self.vitals.heart_beating && self.vitals.conscious && self.mind.pain < 0.25 && self.injuries.iter().all(|i| i.harm == Harm::Bruised) && flesh.carves.is_empty() && !flesh.has_blood && flesh.pieces.len() == 16 && self.guts.is_none()
    }

    /// Forgets how they were moving, so that being moved isn't taken for a blow.
    pub(crate) fn forget_knocks(&mut self) {
        (self.head, self.chest, self.sprawled) = (None, None, 0.0);
    }

    /// Stands them as they are, having been got to their feet by something other than their own legs.
    pub(crate) fn on_their_feet(&mut self) {
        self.rising = None;
        self.balance = Balance { face: self.balance.face, ..Balance::default() };
    }

    /// Whether they're on their feet with their hands free, stood or walking and not stepping out to catch themselves.
    pub(crate) fn upright(&self) -> bool {
        !self.limp && self.mind.stance == Stance::Up && self.rising.is_none() && self.held == [None; 2] && (self.balance.step.is_none() || self.walking.is_some())
    }

    /// Takes them up where a puppet left off: with their muscles holding `pose`, walking if they were at the velocity they
    /// were at, that far through a stride, crouched that far down, or sat.
    pub(crate) fn carry_on(&mut self, pose: &Pose, walking: Option<Vec3>, phase: f32, crouch: f32, seated: bool) {
        for (drive, bend) in self.drives.iter_mut().zip(pose.bends) {
            drive.bend = bend;
        }
        self.walking = walking;
        self.seated = seated;
        // a cycle starts with the left foot coming down
        let landed = walking.is_some().then_some((phase >= 0.5) as usize);
        self.balance = Balance { walk: walking, going: walking.unwrap_or(Vec3::ZERO), landed, planted: WALK_PLANTED, crouch, ..Balance::default() };
        // the hands stay where they were put until they've something else to do
        self.gaze = Some(pose.bends[NECK]);
        let arm = |side: usize| std::array::from_fn(|k| pose.bends[side + SHOULDER + k]);
        self.arms = [Some(arm(LEFT)), Some(arm(RIGHT))];
    }

    /// The newest command the muscles at `joint` have been given.
    #[cfg(test)]
    pub(crate) fn commanded(&self, joint: usize) -> (Quat, f32) {
        let drive = &self.drives[joint];
        drive.queued.back().map_or((drive.bend, drive.effort), |&(_, bend, effort)| (bend, effort))
    }

    /// A 75 kg person with no body in any world, to hurt in tests.
    #[cfg(test)]
    pub(crate) fn unhurt() -> Human {
        let person = Person { mass: 75.0, ..Person::new(Build::MAN, 1.75, 1) };
        let flesh = Flesh::new(flesh::man(), ObjectId::from_bits(0), ObjectId::from_bits(0), 1.0, Vec::new(), person.looks(), 1);
        Human::new(person, Vec::new(), Vec::new(), flesh, Vec::new())
    }

    /// Asks the muscles at `joint` (by `JOINTS` order) to turn the part below it by `bend` from the
    /// standing pose, `bend` taken in the standing frame (+X to their left, +Y up, +Z ahead), with
    /// `effort` from 0 (relaxed) to 1 (as hard as they can). The muscle starts acting on it after
    /// the delay a real one has, and pulls no harder than its peak torque, less what injuries have
    /// taken, and less again the faster it's already turning (see `Joint::muscle_speed`).
    pub fn pose(&mut self, joint: usize, bend: Quat, effort: f32) {
        self.drives[joint].queued.push_back((MUSCLE_DELAY, bend, effort.clamp(0.0, 1.0)));
    }

    /// Sets them walking at `velocity` (m/s over the ground; about 1.3 is an ordinary walk), or
    /// standing with `None`. They step to where it takes them and turn to face it, slower on hurt legs
    /// or in pain. Not finished: they fall after a few steps (see the README).
    pub fn walk(&mut self, velocity: Option<Vec3>) {
        self.walking = velocity;
    }

    /// Keeps them turned to `ahead`, stepping back and sideways where they'd otherwise turn round and walk.
    pub fn face(&mut self, ahead: Option<Vec3>) {
        self.balance.face = ahead.and_then(|a| a.with_y(0.0).try_normalize());
    }

    /// Which way they've been told to keep facing.
    pub(crate) fn facing(&self) -> Option<Vec3> {
        self.balance.face
    }

    /// How far down what they're taking hold of has them, 0 to 1: right down for what's on the floor, and bent to drag somebody.
    pub(crate) fn stoops(&self) -> f32 {
        self.grab.as_ref().map_or(0.0, |g| g.stoops())
    }

    /// Gets them down on their haunches, 0 to 1.
    pub fn crouch(&mut self, low: f32) {
        if self.steadied.is_some() {
            self.balance.lower_to = low.max(0.0);
            return;
        }
        let step = (low.clamp(0.0, 1.0) - self.balance.crouch).clamp(-0.06, 0.06);
        self.balance.crouch += step;
    }

    /// Bends whoever's steadied forward at the hips, rad.
    pub(crate) fn bow(&mut self, by: f32) {
        self.balance.bow_to = by;
    }

    /// How far they're bent forward so far.
    pub(crate) fn bowed(&self) -> f32 {
        self.balance.bow
    }

    /// Keeps hold of joints that have moved to a new handle: from, to.
    pub(crate) fn rejoin(&mut self, moved: &[(JointHandle, JointHandle)]) {
        let held = self.held.iter_mut().flatten();
        for joint in self.joints.iter_mut().chain(self.links.iter_mut().map(|l| &mut l.joint)).chain(held) {
            if let Some(m) = moved.iter().find(|m| m.0 == *joint) {
                *joint = m.1;
            }
        }
    }

    /// Whether a hand, left 0, right 1, is closed on something.
    pub(crate) fn grips(&self, hand: usize) -> bool {
        self.held[hand].is_some() || self.grasp[hand] || self.grab.as_ref().is_some_and(|g| g.held() && (g.hand == hand || g.both))
    }

    /// Whether a hand of theirs has hold of `body`.
    pub(crate) fn holds(&self, world: &World, body: BodyHandle) -> bool {
        self.held.iter().flatten().filter_map(|&j| world.joint(j)).any(|j| j.a == body || j.b == body)
    }

    /// Whether `name` (see `structures`) has been hurt at all.
    pub fn is_hurt(&self, name: &str) -> bool {
        let all = self.structures();
        self.injuries.iter().any(|i| all[i.structure].name == name)
    }

    /// Their injuries as text, oldest first: "left femur broken at 3.2 s".
    pub fn injury_report(&self) -> Vec<String> {
        let all = self.structures();
        self.injuries.iter().map(|i| format!("{} {} at {:.1} s", all[i.structure].name, i.harm.describe(), i.time)).collect()
    }
}

pub(crate) fn part(ctx: &Context, human: usize, segment: usize) -> Option<(usize, &Body)> {
    let flesh = &ctx.humans.get(human)?.flesh;
    flesh.pieces.iter().enumerate().filter(|(_, p)| p.segment == segment).find_map(|(k, p)| {
        Some((k, ctx.world.body(ctx.objects.get(p.object)?.body?)?))
    })
}

/// Feet by piece, left and right.
const FEET: [usize; 2] = [6, 12];
/// Thighs, shanks and feet, left and right.
const LEGS: [usize; 6] = [4, 5, 6, 10, 11, 12];
const ARMS: [usize; 6] = [7, 8, 9, 13, 14, 15];
const FOOT_CONTACT_HERTZ: f32 = 42.0;
/// Where the brain and heart are in the standing frame, to find the pieces they're in.
const BRAIN: Vec3 = Vec3::new(0.0, 1.668, -0.01);
pub(crate) const HEART: Vec3 = Vec3::new(0.03, 1.31, 0.045);
/// A blow that moves the head this much in one step (m/s), or turns it this much (rad/s), concusses.
/// 28 rad/s is Rowson's 50% risk. A bare head on a hard floor stops within a few milliseconds, so
/// 6 m/s is well over 100 g: falling over and hitting it is enough, as it is in real life.
const CONCUSSION_SPEED: f32 = 6.0;
const CONCUSSION_SPIN: f32 = 28.0;
/// The same for the trunk, m/s in one step: about a fall from a first-floor window.
const TRUNK_SPEED: f32 = 5.0;

/// Everyone's body for one step: their blood and breath, blows to the head, muscles and balance.
pub(crate) fn step(ctx: &mut Context, dt: f32) {
    let mut pressed = Vec::with_capacity(ctx.humans.len());
    for h in 0..ctx.humans.len() {
        if ctx.humans[h].gone || ctx.humans[h].stowed {
            pressed.push(None);
            continue;
        }
        steady::feel(ctx, h, dt);
        feel_blows(ctx, h);
        feel_knocks(ctx, h);
        // how they were going is only good for the step that's been
        if let Some(steadied) = &mut ctx.humans[h].steadied {
            steadied.moved();
        }
        let_go(ctx, h);
        if !ctx.humans[h].caught.is_empty() {
            free_arms(ctx, h);
        }
        check_connections(ctx, h);
        if !ctx.wounds_wait() {
            carve::part_seams(ctx, h);
            flesh::tear_between(ctx, h);
        }
        let human = &mut ctx.humans[h];
        human.vitals.step(dt);
        let (skin, mesh) = (Vec4::from_array(human.vitals.skin_values()), human.flesh.mesh);
        if let Some(object) = ctx.objects.get_mut(mesh) {
            object.skin = skin;
        }
        let covered = if ctx.humans[h].limp { None } else { mind::covered(ctx, h) };
        ctx.humans[h].vitals.press(covered.map(|c| c.0), dt);
        pressed.push(covered.map(|c| c.1));
        look_about(ctx, h, dt);
        let human = &mut ctx.humans[h];
        if !human.vitals.conscious && !human.limp {
            ctx.knock_out(h);
        }
        // coming round: on the ground, hurting, but moving again
        let human = &mut ctx.humans[h];
        if human.vitals.conscious && human.limp {
            human.limp = false;
            human.mind.stance = Stance::Down;
        }
        // someone who's tripped or been bowled over is as much down as someone who's gone down hurt, and has to know it to get up
        let lies = !ctx.humans[h].limp && !ctx.humans[h].seated && ctx.humans[h].seized.is_none() && ctx.humans[h].rising.is_none() && !steady::rising(&ctx.humans[h]) && sprawled(ctx, h);
        let human = &mut ctx.humans[h];
        human.sprawled = if lies { human.sprawled + dt } else { 0.0 };
        if human.sprawled > 0.5 && human.mind.stance == Stance::Up {
            human.mind.stance = Stance::Down;
        }
        if !ctx.humans[h].limp {
            let pain = ctx.humans[h].mind.pain;
            ctx.humans[h].mind.sore = mind::sore(ctx, h);
            ctx.humans[h].react(dt);
            if ctx.humans[h].mind.pain - pain >= 0.14 {
                if let Some((_, head)) = part(ctx, h, 3) {
                    ctx.alarm(AlarmKind::Cry, Some(h), head.position);
                }
            }
            drive_muscles(ctx, h, dt);
        }
        bleed_at_the_face(ctx, h, dt);
        grab::step(ctx, h, dt);
    }
    for human in &mut ctx.humans {
        human.vitals.beat = (human.vitals.beat + human.vitals.heart_rate(human.mind.pain) / 60.0 * dt).fract();
    }
    ctx.gore.pulses = (0..ctx.humans.len())
        .map(|h| {
            let vitals = &ctx.humans[h].vitals;
            let heart = part(ctx, h, 2).map_or(0.0, |(_, chest)| chest.position.y);
            Pulse { pressure: vitals.pressure, beating: vitals.heart_beating, phase: vitals.beat, heart, saturation: vitals.saturation }
        })
        .collect();
    crate::stash::step(ctx, dt);
    crate::witness::step(ctx);
    ctx.gore.pressed = ctx.humans.iter().zip(pressed).map(|(h, at)| at.map(|at| (at, h.vitals.held_back()))).collect();
}

/// Blood from the nose and mouth, and coughed up from a hurt lung or windpipe: a spray of fine drops with each cough
/// while they can cough, a wet breath's worth once they're out, and nothing once they've stopped breathing.
fn bleed_at_the_face(ctx: &mut Context, h: usize, dt: f32) {
    const NOSTRILS: Vec3 = Vec3::new(0.0, 1.6, 0.095);
    const LIPS: Vec3 = Vec3::new(0.0, 1.5705, 0.091);
    ctx.humans[h].airway.strain -= dt;
    let airway = ctx.humans[h].airway;
    if airway.nose + airway.mouth + airway.windpipe <= 0.0 {
        return;
    }
    let down_the_face = Vec3::new(0.0, -0.5, 1.0).normalize();
    for (i, (flow, at)) in [(airway.nose, NOSTRILS), (airway.mouth, LIPS)].into_iter().enumerate() {
        if flow > airway.running[i] {
            let bleed = Bleed::pour(flow * 12.0, 0.2, 240.0, flow - airway.running[i]);
            ctx.humans[h].vitals.add_wound(bleed, None);
            carve::bleed_from(ctx, h, at, down_the_face, 3, bleed);
            ctx.humans[h].airway.running[i] = flow;
        }
    }
    if airway.windpipe <= 0.0 {
        return;
    }
    ctx.humans[h].airway.cough -= dt;
    if ctx.humans[h].airway.cough > 0.0 {
        return;
    }
    let vitals = &ctx.humans[h].vitals;
    let (awake, breaths) = (vitals.conscious, vitals.breaths());
    // awake, they cough every few seconds; out, it only bubbles up with each breath
    let wait = if awake { 1.5 + 2.5 * Rng::new(ctx.next_seed()).f32() } else { 60.0 / breaths.max(6.0) };
    ctx.humans[h].airway.cough = wait;
    let (Some((_, head)), Some((_, chest))) = (part(ctx, h, 3), part(ctx, h, 2)) else { return };
    if breaths <= 0.0 || head.position.distance(chest.position) > 0.5 {
        return;
    }
    let (Some(lips), forward) = (carve::place(ctx, h, LIPS, 3), head.rotation * down_the_face) else { return };
    let carried = head.velocity_at(lips);
    let coughed = airway.windpipe * wait;
    let count = (coughed * 25.0).clamp(4.0, 60.0) as usize;
    // a cough drives air out at ten meters a second or more, and the blood with it as a fine spray; what doesn't
    // fly runs down the chin
    ctx.gore.cough(lips, forward, carried, count, if awake { 6.0 } else { 1.2 });
    if awake {
        ctx.humans[h].airway.strain = 0.4;
    }
    carve::bleed_from(ctx, h, LIPS, down_the_face, 3, Bleed::pour(6.0, 0.2, wait.min(3.0), airway.windpipe * 0.5));
}

/// Their eyes, on whatever hurt them, if anything did, and their fingers.
fn look_about(ctx: &mut Context, h: usize, dt: f32) {
    let human = &ctx.humans[h];
    let head = human.flesh.piece_holding(BRAIN).and_then(|p| body_of(ctx, h, p)).and_then(|b| ctx.world.body(b)).map(|b| b.rotation);
    let toward = head.zip(human.mind.threat).map(|(turn, from)| turn.inverse() * from);
    let human = &mut ctx.humans[h];
    let (alive, awake, pain) = (human.vitals.alive, human.vitals.conscious, human.mind.pain);
    human.flesh.eyes.step(alive, awake, pain, toward, dt);
    // round what they hold; half shut at rest, and clenched against pain; slack with nothing to work them
    let closed = [0, 1].map(|hand| match human.grips(hand) {
        _ if human.grip[hand] < 0.2 => 0.12,
        true => 0.82,
        _ if !awake => 0.3,
        _ => 0.22 + 0.5 * pain.min(1.0),
    });
    human.flesh.hands.step(closed, dt);
}

fn body_of(ctx: &Context, h: usize, piece: usize) -> Option<BodyHandle> {
    ctx.objects.get(ctx.humans[h].flesh.pieces.get(piece)?.object)?.body
}

/// Whether they're off their feet: their hips no higher over them than they'd be sat on the floor, and their trunk lying over.
fn sprawled(ctx: &Context, h: usize) -> bool {
    let (Some((_, hips)), Some((_, chest))) = (part(ctx, h, 0), part(ctx, h, 2)) else { return false };
    let feet = [6, 12].into_iter().filter_map(|s| part(ctx, h, s)).map(|(_, foot)| foot.position.y).fold(f32::MAX, f32::min);
    let over = hips.position.y - feet.min(hips.position.y);
    over < 0.42 * ctx.humans[h].flesh.scale && (chest.rotation * Vec3::Y).y < 0.55
}

/// A hard enough knock to the head and they're out.
fn feel_blows(ctx: &mut Context, h: usize) {
    let head = ctx.humans[h].flesh.piece_holding(BRAIN).and_then(|p| body_of(ctx, h, p)).and_then(|b| ctx.world.body(b));
    let now = head.map(|b| (b.linear_velocity, b.angular_velocity));
    let human = &mut ctx.humans[h];
    if let (Some((v, w)), Some((last_v, last_w))) = (now, human.head) {
        if human.vitals.conscious && ((v - last_v).length() > CONCUSSION_SPEED * human.hardy || (w - last_w).length() > CONCUSSION_SPIN * human.hardy) {
            let brain = human.structure_named("cerebrum");
            human.injure(brain, Harm::Concussed, ctx.time);
        }
    }
    human.head = now;
    let trunk = human.flesh.piece_holding(HEART).and_then(|p| ctx.objects.get(human.flesh.pieces[p].object)).and_then(|o| o.body);
    let Some((chest, mass)) = trunk.and_then(|b| ctx.world.body(b)).map(|b| (b.linear_velocity, b.mass())) else { return };
    let stopped = ctx.humans[h].chest.replace(chest).map_or(0.0, |last| (chest - last).length());
    // the trunk stopping dead throws what hangs inside it about, whether or not anything struck it:
    // the belly's organs tear first, then the lungs and the great artery they hang from
    if stopped > TRUNK_SPEED {
        let energy = 0.5 * mass * stopped * stopped;
        burst_inside(ctx, h, 1, Vec3::X, energy);
        burst_inside(ctx, h, 2, Vec3::X, energy);
        let time = ctx.time;
        if stopped > TRUNK_SPEED * 1.3 {
            let vertebra = ctx.humans[h].structure_named("L1 vertebra");
            ctx.humans[h].injure(vertebra, Harm::Broken, time);
        }
    }
}

/// Radius of the main artery across each joint, by `MUSCLES` order: the carotids at the neck, none to
/// speak of in the back, then femoral, popliteal, tibial, axillary, brachial and radial.
const TORN_ARTERY: [f32; 9] = [0.0035, 0.0, 0.0, 0.004, 0.003, 0.0015, 0.0045, 0.0028, 0.0015];

/// Energy (J) a blow has to bring to break the bone of each kind of segment: the pelvis, the lumbar
/// spine, the ribs, the skull, then a limb's thigh, shin, foot, upper arm, forearm and hand. Guesses,
/// not from a source: set so a hard punch, taken as about 100 J, seldom breaks a rib.
const BREAK_ENERGY: [f32; 10] = [200.0, 250.0, 120.0, 100.0, 250.0, 120.0, 60.0, 90.0, 60.0, 40.0];

/// What stoves a skull in, J: past cracking it, the blow drives the broken plates apart and the brain out between them. A
/// guess: a hard punch brings 100 or so and a sledgehammer's head at 16 m/s 280.
const STOVE_IN: f32 = 170.0;

/// Skin with no more than this (m) between it and bone splits when a blow crushes it onto the bone: over the
/// shin and the skull. Estimate, for this body: a real shin or scalp has 5 to 7 mm over the bone, but the
/// template's skin, fat and the muscle filling it out put the bone 11 to 15 mm in there, and 25 mm or more
/// elsewhere.
const THIN_COVER: f32 = 0.016;
/// The share of what breaks the bone under thin skin that splits the skin. Estimate: a fall from standing often
/// splits the scalp without breaking the skull, and a broken shin is often an open one.
const SPLIT_SKIN: f32 = 0.4;

/// A blow that broke nothing still bruises: a punch, a kick, a fall. About what a solid punch delivers.
const BRUISE_IMPACT: f32 = 8.0;

/// The way their chest faces, level.
fn human_ahead(ctx: &Context, h: usize) -> Vec3 {
    part(ctx, h, 2).map_or(Vec3::ZERO, |(_, chest)| (chest.rotation * Vec3::Z).with_y(0.0).normalize_or_zero())
}

fn feel_knocks(ctx: &mut Context, h: usize) {
    // each body hit, where, which way it was pushed, the impulse, and the other body
    let knocks: Vec<(BodyHandle, Vec3, Vec3, f32, f32, f32, BodyHandle)> = ctx
        .world
        .contact_events()
        .iter()
        .flat_map(|e| [(e.a, e.point, -e.normal, e.impact, e.sliding_speed, e.force, e.b), (e.b, e.point, e.normal, e.impact, e.sliding_speed, e.force, e.a)])
        .filter(|k| k.3 >= BRUISE_IMPACT)
        .collect();
    for (body, point, dir, impact, sliding_speed, force, other) in knocks {
        let flesh = &ctx.humans[h].flesh;
        let Some(k) = flesh.pieces.iter().position(|p| ctx.objects.get(p.object).and_then(|o| o.body) == Some(body)) else { continue };
        let object = flesh.pieces[k].object;
        let Some(b) = ctx.world.body(body) else { continue };
        let (rest, segment) = (flesh.to_rest(k, b, point), flesh.pieces[k].segment);
        // the energy the blow brings, J²/2μ over the two bodies' reduced mass, less what padding takes
        let mass = b.mass();
        let reduced = ctx.world.body(other).filter(|o| o.is_dynamic()).map_or(mass, |o| mass * o.mass() / (mass + o.mass()));
        let padding = flesh.cover(k).map_or(0.0, |f| f.padding);
        // whoever's played doesn't break their own arm on a trolley they run into
        let up = ctx.humans[h].mind.stance == Stance::Up;
        let impact = impact * ctx.humans[h].steadied.as_ref().filter(|_| up).map_or(1.0, |s| s.not_their_doing(impact / reduced, dir, ctx.time));
        if impact < BRUISE_IMPACT {
            continue;
        }
        let mut energy = impact * impact / (2.0 * reduced) * (1.0 - padding);
        // on their feet and looking at it, they get their hands up or turn a shoulder to what they run into. An estimate
        const BRACED: f32 = 0.4;
        let fixed = ctx.world.body(other).is_none_or(|o| !o.is_dynamic());
        // somebody steadied has a hand out for what they run into, and it's nothing
        const SHRUGGED: f32 = 60.0;
        let person = ctx.object_of(other).and_then(|id| ctx.objects.get(id)).is_some_and(|o| o.bleeds);
        if (fixed && impact < SHRUGGED || person) && ctx.humans[h].steadied.is_some() && ctx.humans[h].mind.stance == Stance::Up {
            continue;
        }
        let ahead = human_ahead(ctx, h).dot(dir) < -0.5;
        if segment < 4 && fixed && ahead && ctx.humans[h].vitals.conscious && ctx.humans[h].mind.stance == Stance::Up {
            energy *= BRACED;
        }
        bruise(ctx, h, k, rest, segment, impact * (1.0 - padding));
        let kind = if segment < 4 { segment } else { 4 + (segment - 4) % 6 };
        let smashes = if kind == 3 { STOVE_IN } else { BREAK_ENERGY[kind] * flesh::SMASH };
        if energy >= smashes {
            ctx.queue_smash(h, object, point, dir, energy / smashes, None);
        } else if energy >= BREAK_ENERGY[kind] {
            let twist = (sliding_speed / (impact / reduced).max(0.1)).clamp(0.0, 1.0) * (force / 2_000.0).clamp(0.0, 1.0);
            flesh::break_in_turn(ctx, h, object, point, dir, energy / BREAK_ENERGY[kind], Some(twist));
        }
        let over = energy / BREAK_ENERGY[kind];
        if energy < smashes && over >= SPLIT_SKIN && flesh::bone_within(&ctx.humans[h].flesh.template.quick, rest, THIN_COVER / ctx.humans[h].flesh.scale) {
            let on = flesh::piece_at(ctx, h, k, point);
            flesh::lacerate(ctx, h, on, point, dir, 0.006 + 0.004 * over.min(3.0));
        }
        burst_inside(ctx, h, kind, rest, energy);
        if let Some(by) = crate::items::struck_with(ctx, other).filter(|&by| by != h) {
            ctx.humans[h].mind.threat = Some(-dir);
            ctx.alarm(AlarmKind::Blow(h), Some(by), point);
        }
    }
}

fn bruise(ctx: &mut Context, human: usize, piece: usize, rest: Vec3, segment: usize, impact: f32) {
    let h = &mut ctx.humans[human];
    h.flesh.bruise(piece, rest, impact / 40.0);
    h.injure(h.skin_of(segment), Harm::Bruised, ctx.time);
    ctx.skin_stained = true;
}

pub(crate) fn land_blow(ctx: &mut Context, by: usize, hit: glengine_physics::RayHit, dir: Vec3, impact: f32) {
    let Some(id) = ctx.object_of(hit.body) else { return };
    ctx.world.apply_impulse(hit.body, dir * impact, hit.point);
    let Some(h) = ctx.human_of(id).filter(|&h| h != by) else { return };
    let flesh = &ctx.humans[h].flesh;
    let Some(k) = flesh.pieces.iter().position(|p| p.object == id) else { return };
    let Some(body) = ctx.world.body(hit.body) else { return };
    let rest = flesh.to_rest(k, body, hit.point);
    let padding = flesh.cover(k).map_or(0.0, |f| f.padding);
    bruise(ctx, h, k, rest, flesh.pieces[k].segment, impact * (1.0 - padding));
    ctx.humans[h].mind.threat = Some(-dir);
    ctx.alarm(AlarmKind::Blow(h), Some(by), hit.point);
}

/// What a blow bringing `energy` J to the belly or chest does to what's behind it: the spleen on the left,
/// the liver on the right, then the lung under it, and the aorta, which is what kills most people who
/// fall a long way. The energies are guesses, set so a fall from 5 m may and one from 10 m usually does.
fn burst_inside(ctx: &mut Context, h: usize, kind: usize, at: Vec3, energy: f32) {
    let left = at.x > 0.0;
    let (organs, tissue): (&[(f32, &str)], _) = match kind {
        1 if left => (&[(260.0, "spleen")], Tissue::Spleen),
        1 => (&[(260.0, "liver")], Tissue::Liver),
        2 if left => (&[(420.0, "left lung"), (850.0, "aorta")], Tissue::Lung),
        2 => (&[(420.0, "right lung"), (850.0, "aorta")], Tissue::Lung),
        _ => return,
    };
    let time = ctx.time;
    let human = &mut ctx.humans[h];
    for (enough, name) in organs {
        let structure = human.structure_named(name);
        if energy < *enough || human.injuries.iter().any(|i| i.structure == structure && i.harm == Harm::Ruptured) {
            continue;
        }
        human.injure(structure, Harm::Ruptured, time);
        if let Some(bleed) = flesh::organ_bleed(tissue) {
            human.vitals.add_wound(bleed, Some(structure));
        }
    }
}

/// What muscle, tendon and skin take to pull apart (N), by kind of joint: the neck, the back, then a
/// hip, knee, ankle, shoulder, elbow and wrist, in the order of `joint_type`; and how far they stretch
/// first, m. Guesses: a limb takes a great deal to pull off.
pub(crate) const SOFT_TISSUE: [f32; 9] = [9000.0, 22000.0, 22000.0, 26000.0, 18000.0, 13000.0, 15000.0, 10000.0, 7000.0];
pub(crate) const SOFT_TISSUE_ROOM: f32 = 0.045;

/// One of someone's joints has given way. The first time it's only out of place, and the limb hangs by
/// what's round it, with nothing to work it; a neck or back out of place cuts the cord. The second time
/// it's the soft tissue that's gone, and the limb with it. Returns false if it's nobody's joint.
pub(crate) fn dislocate(ctx: &mut Context, broken: BrokenJoint) -> bool {
    let Some((h, i)) = ctx.humans.iter().enumerate().find_map(|(h, p)| Some((h, p.joints.iter().take(JOINT_COUNT).position(|&j| j == broken.handle)?))) else { return false };
    let structure = ctx.humans[h].structure_named(JOINTS[i]);
    if ctx.humans[h].injuries.iter().any(|n| n.structure == structure && n.harm == Harm::Dislocated) {
        if !tear::pull_off(ctx, h, i, &broken) {
            let (parent, child, _) = joint_specs().swap_remove(i);
            ctx.humans[h].injure(structure, Harm::TornApart, ctx.time);
            carve::come_away(ctx, h, parent, child);
        }
        return true;
    }
    let (Some(a), Some(b)) = (ctx.world.body(broken.a), ctx.world.body(broken.b)) else { return false };
    let anchor = (a.to_world(broken.local_a) + b.to_world(broken.local_b)) * 0.5;
    let axis = (b.position - anchor).normalize_or(b.rotation * tear::runs(joint_specs()[i].1));
    let Some(joint) = ctx.world.add_joint(broken.a, broken.b, JointDesc::ball(anchor).cone(axis, 1.35).twist(-0.85, 0.85).damping(1.2).stretches(SOFT_TISSUE[joint_type(i)], SOFT_TISSUE_ROOM)) else { return false };
    let time = ctx.time;
    let human = &mut ctx.humans[h];
    human.joints[i] = joint;
    human.muscles[i] = [0.0; 2];
    human.injure(structure, Harm::Dislocated, time);
    match i {
        0 => human.injure(human.structure_named("spinal cord at C4"), Harm::TornApart, time),
        1 => human.injure(human.structure_named("spinal cord at T7"), Harm::TornApart, time),
        2 => human.injure(human.structure_named("spinal cord at L1"), Harm::TornApart, time),
        _ => {
            let side = (i >= RIGHT) as usize;
            match i - [LEFT, RIGHT][side] {
                HIP..=ANKLE => human.legs[side] = false,
                _ => human.grip[side] = 0.0,
            }
        }
    }
    true
}

/// The head cut off from the heart kills at once; a joint torn apart is remembered.
fn check_connections(ctx: &mut Context, h: usize) {
    let human = &ctx.humans[h];
    if !human.vitals.alive {
        return;
    }
    let brain = human.flesh.piece_holding(BRAIN).and_then(|p| body_of(ctx, h, p));
    let heart = human.flesh.piece_holding(HEART).and_then(|p| body_of(ctx, h, p));
    let joined = match (brain, heart) {
        (Some(brain), Some(heart)) => joined_to(ctx, h, heart).contains(&brain),
        _ => false,
    };
    let torn: Vec<usize> = (0..JOINT_COUNT).filter(|&i| human.joints.get(i).is_some_and(|&j| ctx.world.joint(j).is_none()) && !human.is_hurt(JOINTS[i])).collect();
    let human = &mut ctx.humans[h];
    let mut parted = Vec::new();
    for i in torn {
        human.injure(human.structure_named(JOINTS[i]), Harm::TornApart, ctx.time);
        parted.push(i);
        // the artery across it tears with it
        let artery = TORN_ARTERY[joint_type(i)];
        if artery > 0.0 {
            human.vitals.add_wound(Bleed::vessel(artery, true, true), Some(human.structure_named(JOINTS[i])));
        }
    }
    if !joined {
        human.vitals.die("head parted from the heart");
    }
    for i in parted {
        let (a, b, _) = joint_specs().swap_remove(i);
        carve::come_away(ctx, h, a, b);
    }
}

/// The bodies still joined to `start` through the person's joints, `start` included.
pub(crate) fn joined_to(ctx: &Context, h: usize, start: BodyHandle) -> Vec<BodyHandle> {
    let links: Vec<(BodyHandle, BodyHandle)> = ctx.humans[h].joints.iter().filter_map(|&j| ctx.world.joint(j)).map(|j| (j.a, j.b)).collect();
    let mut reached = vec![start];
    let mut k = 0;
    while k < reached.len() {
        let at = reached[k];
        for &(a, b) in &links {
            let other = if a == at { b } else if b == at { a } else { continue };
            if !reached.contains(&other) {
                reached.push(other);
            }
        }
        k += 1;
    }
    reached
}

/// Muscles act on what they were asked after their delay, switch on and off over their activation
/// time, and pull as hard as their peak torque, what injuries have left, and the effort allow.
/// Standing up comes on top (see `Balance`).
fn drive_muscles(ctx: &mut Context, h: usize, dt: f32) {
    // whoever's steadied doesn't take two seconds over it once they're able to get up
    let human = &ctx.humans[h];
    if human.steadied.is_some() && human.legs == [true; 2] && human.seized.is_none() && human.mind.ready_to_rise(&human.vitals, human.hardy) {
        let ahead = human.facing().unwrap_or(Vec3::Z);
        steady::get_up(ctx, h, ahead.x.atan2(ahead.z));
    }
    if steady::rise(ctx, h, dt) {
        return;
    }
    let human = &mut ctx.humans[h];
    for drive in &mut human.drives {
        for command in &mut drive.queued {
            command.0 -= dt;
        }
        while let Some(&(wait, bend, effort)) = drive.queued.front() {
            if wait > 0.0 {
                break;
            }
            (drive.bend, drive.effort) = (bend, effort);
            drive.queued.pop_front();
        }
        let time = if drive.effort > drive.activation { ACTIVATION_TIME } else { DEACTIVATION_TIME };
        drive.activation += (drive.effort - drive.activation) * (1.0 - (-dt / time).exp());
    }
    let strength: [[f32; 2]; JOINT_COUNT] = std::array::from_fn(|i| {
        let (peak, _) = muscle_of(i);
        let left = human.muscles[i];
        [peak[0] * left[0], peak[1] * left[1]].map(|t| t * human.drives[i].activation)
    });

    // only what's still joined to the trunk stands, and only on feet still joined to it
    let trunk = ctx.humans[h].flesh.piece_holding(HEART).and_then(|p| body_of(ctx, h, p));
    let bodies = trunk.map_or(Vec::new(), |t| joined_to(ctx, h, t));
    let legs = LEGS.map(|p| body_of(ctx, h, p));
    let feet = FEET.map(|p| body_of(ctx, h, p).filter(|f| bodies.contains(f)));
    let human = &mut ctx.humans[h];
    // they walk where they're told, slower on hurt legs or in pain
    let hurt = leg_hurt(human);
    let worse = hurt[0].max(hurt[1]);
    let quad_loss = [1.0 - human.muscles[LEFT + KNEE][0], 1.0 - human.muscles[RIGHT + KNEE][0]];
    let ankle_loss = [1.0 - human.muscles[LEFT + ANKLE][1], 1.0 - human.muscles[RIGHT + ANKLE][1]];
    let strength_loss = quad_loss[0].max(quad_loss[1]).max(ankle_loss[0]).max(ankle_loss[1]);
    // Estimate: a wounded leg slows pace by up to 50% (and up to 65% when major leg muscles are lost) plus pain.
    let pace = (1.0 - 0.5 * worse).min(1.0 - 0.65 * strength_loss).max(0.3) * (1.0 - 0.4 * human.mind.pain.min(1.0));
    human.balance.hurt = hurt;
    human.balance.agility = human.agility;
    human.balance.steadied = human.steadied.is_some();
    if human.balance.steadied {
        let left = human.balance.lower_to - human.balance.crouch;
        human.balance.crouch += left.clamp(-dt / CROUCHES_IN, dt / CROUCHES_IN);
        human.balance.bow += (human.balance.bow_to - human.balance.bow).clamp(-dt * BOWS_AT, dt * BOWS_AT);
    }
    human.balance.quad_loss = quad_loss;
    human.balance.broken = [!human.legs[0], !human.legs[1]];
    human.balance.walk = human.walking.map(|w| w * pace);
    // the trunk's four segments: pelvis, belly, chest and head
    let trunk = [Vec3::new(0.0, 0.95, -0.02), Vec3::new(0.0, 1.15, 0.0), HEART, BRAIN].map(|at| human.flesh.piece_holding(at));
    let trunk = trunk.map(|piece| piece.and_then(|p| ctx.objects.get(human.flesh.pieces[p].object)).and_then(|o| o.body));
    // everything that rides on the hips, the pelvis first
    let [left, right] = [0, 3].map(|i| Some([legs[i]?, legs[i + 1]?, legs[i + 2]?]).filter(|leg| bodies.contains(&leg[2])));
    let upper: Vec<BodyHandle> = trunk[0].into_iter().chain(bodies.iter().copied().filter(|&b| Some(b) != trunk[0] && !legs.contains(&Some(b)))).collect();
    let size = human.flesh.scale;
    let mut stride = None;
    let mut up = None;
    let mut footfall = None;
    if let (Some(left), Some(right), false) = (left, right, human.seated) {
        if human.legs == [true; 2] && human.mind.stance == Stance::Up && human.seized.is_none() {
            let limits = Limits {
                toes: strength[LEFT + ANKLE][1] + strength[RIGHT + ANKLE][1],
                heels: strength[LEFT + ANKLE][0] + strength[RIGHT + ANKLE][0],
                hips: strength[LEFT + HIP][1].min(strength[RIGHT + HIP][1]) * 2.0,
                pull: [LEFT + HIP, RIGHT + HIP].map(|hip| ctx.world.muscle_impulse(human.joints[hip])),
                size,
            };
            let stepping = |balance: &Balance| (balance.landed, balance.step.as_ref().map(|s| s.foot));
            let before = stepping(&human.balance);
            stride = human.balance.update(&mut ctx.world, &bodies, &upper, [left, right], limits, dt);
            if let Some(steadied) = &mut human.steadied {
                let Balance { going, hips_at, crouch, bow, face, .. } = human.balance;
                steadied.hold_up(&mut ctx.world, Asked { bodies: &bodies, upper: &upper, feet: Some([left[2], right[2]]), going, hips_at, crouching: crouch > 0.0, bows: face.unwrap_or(Vec3::ZERO) * bow, size }, dt);
            }
            // a foot coming down: the next one walking, or the one that stepped to catch a fall
            let after = stepping(&human.balance);
            let down = if after.0 != before.0 { after.0 } else { before.1.filter(|_| after.1.is_none()) };
            footfall = down.map(|foot| (foot, human.balance.going.length()));
        } else if human.legs == [true; 2] && human.seized.is_none() && (human.rising.is_some() || human.mind.ready_to_rise(&human.vitals, human.hardy)) {
            // getting up: where the pelvis lies and the way it'll face
            if let [Some(pelvis), Some(belly), Some(chest), Some(head)] = trunk {
                let (from, time) = human.rising.unwrap_or_else(|| {
                    let lies = |b: BodyHandle| ctx.world.body(b).map_or((Vec3::ZERO, Quat::IDENTITY), |b| (b.position, b.rotation));
                    let ((at, turn), (head_at, _)) = (lies(pelvis), lies(head));
                    ((at, rise_facing(turn, head_at - at)), 0.0)
                });
                let time = time + dt * human.agility.sqrt();
                rise(&mut ctx.world, [pelvis, belly, chest, head], [left, right], from, joint_at(&human.flesh.template.build, LEFT + ANKLE).x, time / RISE_TIME);
                // let go of before they're over their feet and steady, they went straight down again
                let steady = ctx.world.body(pelvis).zip(ctx.world.body(left[2])).zip(ctx.world.body(right[2])).is_some_and(|((hips, a), b)| {
                    let off = hips.position - (a.position + b.position) * 0.5;
                    off.y > 0.86 * size && off.with_y(0.0).length() < 0.1 && hips.linear_velocity.length() < 0.15
                });
                if time >= RISE_TIME && (steady || time > RISE_TIME + 1.5) {
                    human.rising = None;
                    human.mind.stand_up();
                    human.balance = Balance { face: human.balance.face, crouch: human.balance.crouch, ..Balance::default() };
                } else {
                    human.rising = Some((from, time));
                    up = Some(time / RISE_TIME);
                }
            }
        }
    }
    if human.steadied.is_some() && human.mind.willed && human.legs != [true; 2] && !human.seated && human.seized.is_none() {
        steady::prop(ctx, h, &bodies, dt);
    }
    let human = &mut ctx.humans[h];
    let upright = stride.is_some() || up.is_some() || human.steadied.is_some() && human.mind.stance == Stance::Up && !human.seated && human.seized.is_none();
    if upright {
        // Someone on their feet is never at rest the way a brick is. Put to sleep, their joints
        // keep the load they carried and their feet's contacts lose it, and they wake with a kick.
        for &b in &bodies {
            if let Some(body) = ctx.world.body_mut(b) {
                body.wake();
            }
        }
    }
    stiffen_feet(&mut ctx.world, feet, upright);
    // getting up, the legs start folded under and straighten as they rise
    let folded = up.map_or(0.0, |p| 1.0 - ((p - 0.25) / 0.75).clamp(0.0, 1.0));
    let build = human.flesh.template.build;
    for (i, &joint) in human.joints.iter().take(JOINT_COUNT).enumerate() {
        let kick = human.kick.filter(|_| stride.is_some()).and_then(|(side, out)| match i.checked_sub([LEFT, RIGHT][side]) {
            Some(HIP) => Some(-0.75 * out),
            Some(KNEE) => Some(0.55 * out),
            _ => None,
        });
        let pose = human.drives[i].bend;
        let arm = matches!(i.checked_sub(LEFT).map(|i| i % 6), Some(SHOULDER | ELBOW));
        let bend = if arm && pose != Quat::IDENTITY {
            pose
        } else {
            kick.map_or_else(|| leg_bend(i, stride.as_ref(), folded, &build), Quat::from_rotation_x) * pose
        };
        ctx.world.drive(joint, bend, strength[i].map(|t| t * tone(i, stride.as_ref(), upright)));
    }
    if let Some((foot, speed)) = footfall {
        if let Some(at) = feet[foot].and_then(|f| ctx.world.body(f)).map(|f| f.position) {
            // a guess: a walking step is quiet, a running one carries
            ctx.play_sound(SoundKind::Footstep { hard: true }, at, (0.25 + 0.12 * speed).min(1.0));
        }
    }
}

/// How badly each leg is hurt (0 to 1), left then right, from leg injuries and lost muscle.
fn leg_hurt(human: &Human) -> [f32; 2] {
    let structures = human.structures();
    let mut by_injury = [0.0f32; 2];
    for injury in &human.injuries {
        let Some(seg) = human.flesh.template.segment_of_structure(injury.structure) else { continue };
        let side = match seg {
            4..=6 => 0,
            10..=12 => 1,
            _ => continue,
        };
        // Estimate: wound weights per leg structure, from bruises up to broken bones.
        let weight = match injury.harm {
            Harm::Bruised => 0.08,
            Harm::Broken | Harm::Dislocated | Harm::TornApart | Harm::Crushed => 1.0,
            _ => match structures[injury.structure].kind {
                Kind::Skin => 0.22,
                Kind::Muscle | Kind::Tendon | Kind::Nerve | Kind::Joint => 0.35,
                Kind::Artery | Kind::Vein => 0.2,
                _ => 0.25,
            },
        };
        by_injury[side] = (by_injury[side] + weight).min(1.0);
    }
    [0, 1].map(|side| {
        if !human.legs[side] {
            return 1.0;
        }
        let limb = [LEFT, RIGHT][side];
        let muscle_loss = [HIP, KNEE, ANKLE].into_iter().flat_map(|j| human.muscles[limb + j]).map(|s| 1.0 - s).fold(0.0f32, f32::max);
        by_injury[side].max(muscle_loss).clamp(0.0, 1.0)
    })
}

/// How far out the arms hang from the shoulders standing still, rad, to leave room for the forearms beside the hips.
/// A woman's forearms turn further out at the elbow (see `stance`), which leaves her the room with her arms held out
/// far less, as in the figure the user gave.
fn arms_out(build: &Build) -> f32 {
    if build.sex == Sex::Female { 0.03 } else { 0.12 }
}

/// The turn the legs add to joint `i`'s pose for someone of `build`: the hips bending to catch a fall, the stepping
/// leg lifting through its swing, and getting up, the legs folded under and straightening.
fn leg_bend(i: usize, stride: Option<&Stride>, folded: f32, build: &Build) -> Quat {
    let limb = if i >= RIGHT { RIGHT } else { LEFT };
    if let (Some(legs), Some(joint @ HIP..=ANKLE)) = (stride.and_then(|s| s.legs), i.checked_sub(limb)) {
        let bend = legs[(limb == RIGHT) as usize][joint];
        // the legs' poses are worked out for legs straight down from the hips, and a woman's thighs lean in from hers
        // (see `stance`): undone at the hip, her feet go where they're meant to
        return match (joint, stance(build, if limb == LEFT { 4 } else { 10 })) {
            (HIP, Some(place)) => bend * Quat::from_mat4(&place).inverse(),
            _ => bend,
        };
    }
    if matches!(i, 1 | 2) {
        return stride.map_or(Quat::IDENTITY, |s| Quat::from_rotation_z(s.trunk * 0.5) * Quat::from_rotation_x(s.shift.z * 0.35));
    }
    let swing = stride.and_then(|s| s.swing).filter(|s| [LEFT, RIGHT][s.0] == limb);
    let lift = swing.map_or(0.0, |s| (std::f32::consts::PI * s.1).sin());
    let shift = stride.map_or(Vec3::ZERO, |s| s.shift);
    let ankle = stride.map_or(0.0, |s| s.ankles[(limb == RIGHT) as usize]);
    match i.checked_sub(limb) {
        Some(HIP) => Quat::from_rotation_z(shift.x) * Quat::from_rotation_x(shift.z - 0.5 * lift - folded),
        Some(KNEE) => Quat::from_rotation_x(1.1 * lift + 1.4 * folded),
        Some(ANKLE) => Quat::from_rotation_x(ankle * (1.0 - lift) - 0.25 * lift),
        Some(SHOULDER) => stride.map_or(Quat::IDENTITY, |s| {
            // Leave room for the forearms to hang beside the hips.
            let out = arms_out(build);
            let [back, ahead, _] = s.swings;
            let swung = (ahead - back) * 0.5 + (ahead + back) * 0.5 * if limb == LEFT { s.arms } else { -s.arms };
            Quat::from_rotation_z(if limb == LEFT { out } else { -out }) * Quat::from_rotation_x(-swung)
        }),
        // an elbow bends as its arm comes forward and hangs nearly straight behind
        Some(ELBOW) => stride.map_or(Quat::IDENTITY, |s| {
            let [_, _, bent] = s.swings;
            Quat::from_rotation_x(-bent * (0.65 + 0.35 * if limb == LEFT { s.arms } else { -s.arms }))
        }),
        _ => Quat::IDENTITY,
    }
}

/// Feet bearing weight get contacts as stiff as a heel pad (see `FOOT_CONTACT_HERTZ`); off them, the
/// world's softer ones are steadier.
fn stiffen_feet(world: &mut World, feet: [Option<BodyHandle>; 2], standing: bool) {
    for foot in feet.into_iter().flatten() {
        if let Some(body) = world.body_mut(foot) {
            body.contact_hertz = if standing { FOOT_CONTACT_HERTZ } else { 0.0 };
        }
    }
}

/// How much of what a joint's muscles have goes into holding the pose. Standing, the ankles' work is
/// the balance's (see `Balance`) and they only keep tone; down, nobody holds a standing pose stiffly.
fn tone(joint: usize, stride: Option<&Stride>, standing: bool) -> f32 {
    // Walking, a hip bearing weight is the balance's too, which holds the trunk over it. So is the calf's work of
    // holding the body up and pushing it on (`carry` and the stride's push): a planted foot's ankle that pushed as
    // well kept the hips up on its toes and threw the body forward at the end of every step.
    if let Some(s) = stride.filter(|s| s.legs.is_some()) {
        let leg = if joint >= RIGHT { RIGHT } else { LEFT };
        let swinging = s.swing.is_some_and(|(foot, _)| [LEFT, RIGHT][foot] == leg);
        match joint.checked_sub(leg) {
            Some(HIP) if swinging => return s.effort,
            Some(HIP) => return 0.1,
            Some(ANKLE) if !swinging && s.sound => return 0.1,
            _ => {}
        }
    }
    // A leg stepping out to catch a fall swings from the hip as hard as a walking step's does. Held as stiffly as a
    // standing hip, it stopped the foot about halfway to where it was going, and someone shoved sideways went down.
    if stride.and_then(|s| s.swing).is_some_and(|(foot, _)| joint == [LEFT, RIGHT][foot] + HIP) {
        return SWING_HIP;
    }
    match standing {
        true if joint == LEFT + ANKLE || joint == RIGHT + ANKLE => 0.3,
        true => 1.0,
        false => 0.3,
    }
}

/// What the muscles can put into keeping someone up, N·m: both ankles pushing the toes down and
/// pulling them up, and the hips bending.
struct Limits {
    toes: f32,
    heels: f32,
    hips: f32,
    /// The turning impulse each hip's muscles gave its thigh over the last step, N·m·s, left then right.
    pull: [Vec3; 2],
    /// How big they are against the 1.75 m reference.
    size: f32,
}

/// How someone keeps their feet, and walks. Standing still they sway about the ankles; pushed
/// further, they bend at the hips to throw the trunk against the fall; further still, they step.
/// Which one is decided the way Hof's extrapolated center of mass does it: where the center of mass
/// is plus how far its speed would carry it, against the base of support the feet give. Walking is
/// the same thing done on purpose: the body is let fall the way they want to go, and each step
/// catches it, foot over foot.
#[derive(Default)]
struct Balance {
    shift: Vec3,
    step: Option<Step>,
    /// Where they're trying to go, as a velocity over the ground; none to stand.
    walk: Option<Vec3>,
    /// How far down they're crouching, 0 to 1.
    crouch: f32,
    /// Which way to face whatever way they go.
    face: Option<Vec3>,
    /// The velocity they're walking at so far, on the way to that.
    going: Vec3,
    /// The foot that landed last, walking.
    landed: Option<usize>,
    /// Seconds both feet have been down since the last step.
    planted: f32,
    /// How badly each leg is hurt (0 to 1), left then right.
    hurt: [f32; 2],
    /// How much knee extension strength each leg has lost (0 to 1), left then right.
    quad_loss: [f32; 2],
    /// Whether each leg is broken and unable to carry weight, left then right.
    broken: [bool; 2],
    /// See `Human::agility`.
    agility: f32,
    /// Whether what the legs can't do is done for them (see `steady`), and how far down they're to crouch if so.
    steadied: bool,
    lower_to: f32,
    /// How far they're bent forward at the hips and how far they're to be, rad, if they're steadied.
    bow: f32,
    bow_to: f32,
    /// How high over the ground the pelvis is to ride, for a height of 1.75 m.
    hips_at: f32,
    /// Current lateral trunk lean over the good leg while the hurt one carries weight, rad.
    lean: f32,
}

/// A foot being moved, to catch a fall or to walk.
struct Step {
    /// 0 for the left foot, 1 for the right.
    foot: usize,
    from: Vec3,
    to: Vec3,
    /// How far through it is, 0 to 1, and how long it takes, seconds.
    time: f32,
    duration: f32,
    /// Walking: how far ahead a straight leg reached the ground from the hips as the foot left it, m.
    reach: f32,
}

/// What the legs are asked to do: how far to bend the hips forward, and the stepping leg (0 left,
/// 1 right) with how far through its step it is.
struct Stride {
    shift: Vec3,
    /// Standing: how each ankle is bent for its foot to lie flat under the shin as it is, rad.
    ankles: [f32; 2],
    swing: Option<(usize, f32)>,
    /// Walking: how each leg's hip, knee and ankle turn.
    legs: Option<[[Quat; 3]; 2]>,
    /// Lateral trunk roll over the good leg while the hurt one carries weight, rad.
    trunk: f32,
    /// Walking: the share of its strength the swinging leg's hip works with, and whether both legs are sound.
    effort: f32,
    sound: bool,
    /// Walking: how far the left arm is on its way from behind them (-1) to in front (1), going with the right leg, and
    /// how far each arm swings, rad: back and ahead of straight down, and bent at the elbow.
    arms: f32,
    swings: [f32; 3],
}

/// People stand with their weight a few centimeters ahead of the ankles, about 3 cm behind the middle
/// of a 27 cm foot, and the center of pressure can go most of the way from there to the toes or the
/// heel, and sideways to the outside edge of each foot.
const STANCE: f32 = 0.03;
const TOE_REACH: f32 = 0.13;
const HEEL_REACH: f32 = 0.08;
const SIDE_REACH: f32 = 0.05;
/// How much further out than that the hips can still catch the extrapolated center of mass.
const HIP_REACH: f32 = 0.06;
const HIP_BEND: f32 = 0.2;
/// A step to catch a fall takes about a third of a second and reaches at most 60 cm.
const STEP_TIME: f32 = 0.35;
const STEP_LENGTH: f32 = 0.6;
/// Walking at an ordinary 1.3 m/s, a step every half second or so: the foot swings for about 0.4 s
/// and both feet are down for a moment between steps. Feet land about 18 cm apart sideways.
const WALK_SWING: f32 = 0.4;
const WALK_PLANTED: f32 = 0.08;
const WALK_WIDTH: f32 = 0.18;
/// How far ahead of the hips a foot lands at most, and how bent the knee is that bears the weight.
const WALK_REACH: f32 = 0.4;
const STANCE_KNEE: f32 = 0.1;
/// Muscles close on the pose they're given over about this long, seconds (see `Joint::solve_muscle`),
/// so walking they're given the pose to be in by then; given the present one, they'd only hold it.
const MUSCLE_LEAD: f32 = 0.125;
/// How hard the legs push or brake within a stride to keep the body's speed even, m/s².
const STRIDE_PUSH: f32 = 9.0;
/// How far an arm swings back and ahead of straight down, and how far its elbow bends as it comes forward, rad, walking
/// at `WALK_SWINGS` m/s or faster, and flat out. The walk's are the middle of what's measured on people walking at 1.3
/// m/s (about 20 degrees back, 12 ahead and 25 at the elbow); the run's are estimates from pictures of runners.
const ARMS_WALKING: [f32; 3] = [0.34, 0.22, 0.42];
const ARMS_RUNNING: [f32; 3] = [0.75, 0.5, 1.6];
const WALK_SWINGS: f32 = 1.2;
/// How close the feet pass each other sideways, m.
const FEET_APART: f32 = 0.12;
/// How fast they turn as they walk at most, rad/s, and the sideways pull they turn against, m/s².
const TURN_SPEED: f32 = 4.0;
const TURN_PULL: f32 = 4.0;
/// A fast run, m/s. Sprinters do 10, but not round corners.
const WALK_FASTEST: f32 = 6.0;
/// Above this it's a run, with steps down to this long and the hips held this high.
const RUNS_FROM: f32 = 1.6;
const RUN_SWING: f32 = 0.27;
/// How far crouching right down takes the hips, m.
pub(crate) const CROUCH: f32 = 0.36;
/// How soon someone steadied is right down, s.
const CROUCHES_IN: f32 = 0.16;
/// How fast they bend forward and straighten up again, rad/s.
const BOWS_AT: f32 = 4.0;
const HIPS_WALKING: f32 = 0.95;
const HIPS_RUNNING: f32 = 0.92;
/// Where a standing pelvis's middle comes to rest over the ground, m.
const HIPS_STANDING: f32 = 1.0;
/// How hard people get going or stop, m/s².
const WALK_PUSH: f32 = 6.0;

/// The small turn taking rotation `from` to `to`, as a rotation vector.
pub(crate) fn turn_to(from: Quat, to: Quat) -> Vec3 {
    let q = to * from.inverse();
    let v = Vec3::new(q.x, q.y, q.z) * 2.0;
    if q.w < 0.0 { -v } else { v }
}

/// Someone of a build alone on level ground in a world of their own, 1.75 m tall and 75 kg, standing and walking with
/// the same muscles and balance as anyone: what's recorded of how they walk comes from this (see `gait`).
pub(crate) struct Rehearsal {
    build: Build,
    world: World,
    bodies: Vec<BodyHandle>,
    joints: Vec<JointHandle>,
    centers: Vec<Vec3>,
    balance: Balance,
}

impl Rehearsal {
    pub(crate) fn new(build: Build) -> Rehearsal {
        let mut world = World::new();
        world.add_body(Body::new_static(Shape::Plane));
        let template = flesh::Template::of(&build);
        let (mut bodies, mut centers) = (Vec::new(), Vec::new());
        for (i, (seg, points)) in skeleton().iter().zip(&template.hull_points).enumerate() {
            let (hull, center) = Hull::from_points(points).expect("segment skin is a solid").centered();
            let share = if build.sex == Sex::Female { HER_SEGMENTS[i] } else { seg.mass };
            let density = share * 75.0 / hull.volume();
            let (at, rotation) = rest_of(&build, i, center, 1.0, Quat::IDENTITY);
            let mut body = Body::new_dynamic(Shape::Hull(Arc::new(hull)), density).with_position(at).with_rotation(rotation).with_friction(0.9);
            body.angular_damping = 0.4;
            body.linear_damping = 0.05;
            body.give = FLESH_GIVE;
            bodies.push(world.add_body(body));
            centers.push(center);
        }
        let joints = joint_specs().into_iter().filter_map(|(a, b, desc)| world.add_joint(bodies[a], bodies[b], stood(desc, &build, b))).collect();
        Rehearsal { build, world, bodies, joints, centers, balance: Balance::default() }
    }

    /// One step of the world, with them told to walk at `walk` or to stand.
    pub(crate) fn step(&mut self, walk: Option<Vec3>) {
        let Rehearsal { build, world, bodies, joints, balance, .. } = self;
        balance.walk = walk;
        let upper: Vec<BodyHandle> = (0..16).filter(|s| !LEGS.contains(s)).map(|s| bodies[s]).collect();
        let peak = |joint: usize| muscle_of(joint).0;
        let limits = Limits {
            toes: peak(LEFT + ANKLE)[1] * 2.0,
            heels: peak(LEFT + ANKLE)[0] * 2.0,
            hips: peak(LEFT + HIP)[1] * 2.0,
            pull: [LEFT + HIP, RIGHT + HIP].map(|hip| world.muscle_impulse(joints[hip])),
            size: 1.0,
        };
        let stride = balance.update(world, bodies, &upper, [[bodies[4], bodies[5], bodies[6]], [bodies[10], bodies[11], bodies[12]]], limits, 1.0 / 60.0);
        stiffen_feet(world, [Some(bodies[6]), Some(bodies[12])], stride.is_some());
        for (i, &joint) in joints.iter().enumerate() {
            world.drive(joint, leg_bend(i, stride.as_ref(), 0.0, build), peak(i).map(|t| t * tone(i, stride.as_ref(), stride.is_some())));
        }
        world.step(1.0 / 60.0);
    }

    /// The foot that landed last, walking.
    pub(crate) fn landed(&self) -> Option<usize> {
        self.balance.landed
    }

    pub(crate) fn pose(&self) -> Pose {
        let bodies: Vec<&Body> = self.bodies.iter().filter_map(|&b| self.world.body(b)).collect();
        pose_of(&self.build, 1.0, |segment| (bodies[segment].position, bodies[segment].rotation, self.centers[segment]))
    }
}

/// The pose someone of `build`, `scale` times 1.75 m tall, is in, given where each segment's body is, how it's turned and
/// where its middle was in the standing body at their size.
pub(crate) fn pose_of(build: &Build, scale: f32, body: impl Fn(usize) -> (Vec3, Quat, Vec3)) -> Pose {
    let turns = std::array::from_fn(|s| {
        let rotation = body(s).1;
        stance(build, s).map_or(rotation, |place| rotation * Quat::from_mat4(&place).inverse())
    });
    let (at, turn, center) = body(0);
    Skeleton::of(build).pose(at + turn * (HIPS * scale - center), &turns)
}

impl Balance {
    /// Holds the figure up for one step, and walks it if it's been told to. The whole figure is taken
    /// as one inverted pendulum on its feet; a correction with a quarter-second response, damped a
    /// little past critical so it doesn't keep swaying, turns it about the ankles as a rigid whole, so
    /// no light segment gets kicked, with no more torque than the muscles have or the center of
    /// pressure staying under the feet allows. Walking, it holds the center of mass to the walking
    /// speed instead of over the feet, passing over the stance foot halfway through each step. Returns
    /// what the legs should do, or nothing if they're down.
    fn update(&mut self, world: &mut World, bodies: &[BodyHandle], upper: &[BodyHandle], legs: [[BodyHandle; 3]; 2], limits: Limits, dt: f32) -> Option<Stride> {
        if self.broken != [false; 2] {
            self.step = None;
            return None;
        }
        let feet = legs.map(|leg| leg[2]);
        const RESPONSE: f32 = 4.0;
        let [Some(left), Some(right)] = feet.map(|f| world.body(f).map(|b| (b.position, b.rotation))) else { return None };
        let parts: Vec<(f32, Vec3, Vec3)> = bodies.iter().filter_map(|&b| world.body(b)).map(|b| (b.mass(), b.position, b.linear_velocity)).collect();
        let mass: f32 = parts.iter().map(|p| p.0).sum();
        let center = parts.iter().map(|p| p.1 * p.0).sum::<Vec3>() / mass;
        let velocity = parts.iter().map(|p| p.2 * p.0).sum::<Vec3>() / mass;
        let flat = Vec3::new(1.0, 0.0, 1.0);
        let ahead = ((left.1 * Vec3::Z + right.1 * Vec3::Z) * flat).normalize_or(Vec3::Z);
        let feet_at = match &self.step {
            Some(step) => [left.0, right.0][1 - step.foot],
            None => (left.0 + right.0) * 0.5,
        };
        let stance = STANCE * limits.size;
        let pivot = feet_at - ahead * stance;
        let height = center.y - pivot.y;
        // crumpled, or off their feet: nothing to stand on
        if height < (0.6 - 0.2 * self.crouch) * limits.size {
            self.step = None;
            return None;
        }
        let across = Vec3::Y.cross(ahead);
        let lean = (center - pivot) * flat;
        let rate = velocity * flat;
        let gravity = world.gravity.length();
        let natural = (gravity / height).sqrt().max(0.1);
        let reach = lean + rate / natural;
        let width = (left.0 - right.0).dot(across).abs() * 0.5 + SIDE_REACH;
        let beyond = |p: Vec3| (p.dot(ahead) - TOE_REACH).max(-HEEL_REACH - p.dot(ahead)).max(p.dot(across).abs() - width).max(0.0);
        // getting going and stopping take a step or two, not an instant
        let worse = self.hurt[0].max(self.hurt[1]);
        // Estimate: top speed drops from 6 m/s toward 1.5 m/s with how bad the leg wound is.
        let quick = self.agility.max(1.0);
        let top_speed = WALK_FASTEST * quick.sqrt() * (1.0 - 0.75 * worse);
        let told = (self.walk.unwrap_or(Vec3::ZERO) * flat).clamp_length_max(top_speed);
        // and they stay walking, if only on the spot, until they've come to rest over both feet
        let slowest = self.going.clamp_length_max(0.1);
        self.going += (told - self.going).clamp_length_max(if self.steadied { steady::GETS_GOING } else { WALK_PUSH * quick } * dt);
        self.hips_at = HIPS_STANDING - CROUCH * self.crouch;
        if told == Vec3::ZERO && self.going.length() < 0.1 {
            self.going = slowest;
            if self.step.is_none() && rate.length() < 0.2 && beyond(reach) == 0.0 && beyond(lean) == 0.0 {
                (self.going, self.landed) = (Vec3::ZERO, None);
            }
        }
        // They've turned once their feet are round as well as their pelvis: it gets there first, twisted over them,
        // and left at that it comes back.
        let turning = self.face.zip(upper.first().and_then(|&b| world.body(b))).is_some_and(|(towards, pelvis)| {
            let hips = (pelvis.rotation * Vec3::Z * flat).normalize_or(Vec3::Z);
            hips.dot(towards) < 0.96 || ahead.dot(towards) < 0.96
        });
        if self.going != Vec3::ZERO || turning {
            return self.stride(world, upper, bodies, legs, &limits, dt);
        }
        let grounded = |at| ground_under(world, bodies, at, 0.14 * limits.size).is_some();
        if self.step.is_none() && !grounded(left.0) && !grounded(right.0) {
            return None;
        }
        let outside = beyond(reach);
        let shift = lean + rate * 0.2;
        let target = Vec3::new(-shift.dot(across) * 0.45, 0.0, shift.dot(ahead));
        self.shift += (target.clamp_length_max(HIP_BEND) - self.shift) * (1.0 - (-dt / 0.18).exp());
        if self.step.is_none() && (outside > HIP_REACH || beyond(lean) > 0.0) {
            // the foot further along the fall steps, so the new middle of the feet is where
            // the center of mass is heading
            let stance = if (left.0 - pivot).dot(reach) < (right.0 - pivot).dot(reach) { 0 } else { 1 };
            let from = [left.0, right.0][1 - stance];
            let stance_at = [left.0, right.0][stance];
            let to = stance_at + (pivot + reach * 1.1 - stance_at) * 2.0 * flat;
            let to = stance_at + (to - stance_at).clamp_length_max(STEP_LENGTH);
            self.step = Some(Step { foot: 1 - stance, from, to, time: 0.0, duration: STEP_TIME, reach: 0.0 });
        }

        let mut turn = -(lean * RESPONSE * RESPONSE + rate * 3.0 * RESPONSE) / height;
        let inertia: f32 = parts.iter().map(|p| p.0 * (p.1 - pivot).length_squared()).sum();
        let falling_forward = turn.dot(ahead) < 0.0;
        let weight = mass * gravity;
        let ankles = if falling_forward { limits.toes.min(weight * TOE_REACH) } else { limits.heels.min(weight * HEEL_REACH) };
        let cap = ankles + limits.hips * 0.25 * (self.shift.length() / HIP_BEND);
        if turn.length() * inertia > cap {
            turn *= cap / (turn.length() * inertia);
        }
        let spin = Vec3::Y.cross(turn * dt);
        let ankles = feet_at + (Vec3::Y * 0.05 - ahead * 0.06) * limits.size;
        for &handle in bodies.iter().filter(|b| !feet.contains(b)) {
            if let Some(body) = world.body_mut(handle) {
                body.linear_velocity += spin.cross(body.position - ankles);
                body.angular_velocity += spin;
            }
        }

        // the stepping foot goes up and over to where it's going, turning to face the way they walk
        // A planted foot lies flat whatever the shin over it is doing, one foot ahead of the other
        // after a step as much as side by side: held square to the shin, it rocks on its edge.
        let ankles = legs.map(|leg| {
            let up = world.body(leg[1]).map_or(Vec3::Y, |shin| shin.rotation.inverse() * Vec3::Y);
            up.z.atan2(up.y)
        });
        let mut stride = Stride { shift: self.shift, ankles, swing: None, legs: None, trunk: -self.shift.x * 0.4, effort: 1.0, sound: false, arms: 0.0, swings: [0.0; 3] };
        if let Some(step) = &mut self.step {
            step.time += dt / step.duration;
            let t = step.time.min(1.0);
            let eased = t * t * (3.0 - 2.0 * t);
            let target = step.from.lerp(step.to, eased) + Vec3::Y * 0.07 * (std::f32::consts::PI * t).sin();
            let facing = ahead;
            if let Some(foot) = world.body_mut(feet[step.foot]) {
                foot.linear_velocity = ((target - foot.position) / dt).clamp_length_max(5.0);
                let upright = Quat::from_rotation_y(facing.x.atan2(facing.z));
                foot.angular_velocity = (turn_to(foot.rotation, upright) * 8.0).clamp_length_max(8.0);
                foot.wake();
            }
            stride.swing = Some((step.foot, t));
            if step.time >= 1.0 {
                self.step = None;
                self.planted = 0.0;
            }
        }
        if self.crouch > 0.02 {
            let pelvis = world.body(*upper.first()?)?;
            let (hips, turned) = (pelvis.position, pelvis.rotation);
            let low = (HIPS_WALKING - CROUCH * self.crouch) * limits.size;
            let lift = carry(world, bodies, *upper.first()?, low, limits.size);
            // the legs fold to where the hips are to go, not where they are, or they'd never get there
            let hips = hips.with_y(hips.y.min(left.0.y.min(right.0.y) - 0.05 * limits.size + low));
            for &handle in bodies.iter().filter(|b| !feet.contains(b)) {
                if let Some(body) = world.body_mut(handle) {
                    body.linear_velocity.y += lift * dt;
                }
            }
            stride.legs = Some([(0, left), (1, right)].map(|(leg, (at, turn))| {
                let ankle = at + turn * (Vec3::new(0.0, 0.05, -0.06) * limits.size);
                let hip = hips + turned * (Vec3::new([0.09, -0.09][leg], -0.02, 0.01) * limits.size);
                leg_pose(turned.inverse() * (ankle - hip), limits.size)
            }));
        }
        Some(stride)
    }

    /// One step of walking the way they're `going`. The push that keeps the body at that speed
    /// is what the legs give it, no harder than people get going. The trunk and arms are held over
    /// the hips as one inverted pendulum, with no more torque than the hips have: turned segment by
    /// segment they only spin in place and the whole still topples. The stance leg stays near
    /// straight and the body vaults over it; the other swings through, its joints worked out from
    /// where the foot has to be (two-bone inverse kinematics), to land as far ahead of the hips as
    /// it'll be behind them when it leaves the ground, further if the body is going too fast (the
    /// foot placement in Raibert's hoppers and SIMBICON).
    fn stride(&mut self, world: &mut World, upper: &[BodyHandle], bodies: &[BodyHandle], legs: [[BodyHandle; 3]; 2], limits: &Limits, dt: f32) -> Option<Stride> {
        let feet = legs.map(|leg| leg[2]);
        const RESPONSE: f32 = 10.0;
        let flat = Vec3::new(1.0, 0.0, 1.0);
        let [Some(left), Some(right)] = feet.map(|f| world.body(f).map(|b| (b.position, b.rotation))) else { return None };
        let pelvis = world.body(*upper.first()?)?;
        let (hips, turned, spinning) = (pelvis.position, pelvis.rotation, pelvis.angular_velocity);
        if hips.y - left.0.y.min(right.0.y) < (0.6 - 0.25 * self.crouch) * limits.size {
            self.step = None;
            return None;
        }
        let moving = |handles: &[BodyHandle]| {
            let parts = handles.iter().filter_map(|&b| world.body(b));
            let (mass, at, velocity) = parts.fold((0.0, Vec3::ZERO, Vec3::ZERO), |(m, p, v), b| {
                (m + b.mass(), p + b.position * b.mass(), v + b.linear_velocity * b.mass())
            });
            (at / mass, velocity / mass)
        };
        let (over, rate) = moving(upper);
        let rate = rate * flat;
        let ahead = (turned * Vec3::Z * flat).normalize_or(Vec3::Z);
        let across = Vec3::Y.cross(ahead);
        // legs walk forward: told to go another way, they turn as they go, slower the sharper the turn
        let towards = self.face.unwrap_or(self.going);
        let off = ahead.cross(towards).y.atan2(ahead.dot(towards));
        let (dir, w) = match self.face {
            Some(_) => (self.going.normalize_or(ahead), self.going),
            None => {
                let dir = Quat::from_rotation_y(off.clamp(-0.3, 0.3)) * ahead;
                (dir, dir * self.going.length() * off.cos().max(0.4))
            }
        };
        let quick = self.agility.max(1.0);
        let push = ((w - rate) * 12.0).clamp_length_max(STRIDE_PUSH * quick);
        // from a walk to a run, quicker steps that hardly both touch the ground at once
        let running = ((self.going.length() - RUNS_FROM) / (WALK_FASTEST - RUNS_FROM)).clamp(0.0, 1.0);
        let swing_time = WALK_SWING + (RUN_SWING - WALK_SWING) * running;
        let planted_time = WALK_PLANTED * (1.0 - running);
        let worse = self.hurt[0].max(self.hurt[1]);
        // a hurt leg is spared: it's set down flat and lifted whole, with no rolling over its toes
        let sound = worse == 0.0;
        let diff = (self.hurt[0] - self.hurt[1]).abs();
        // the longer the stride, the lower the hips have to ride for a straight leg to reach the next footfall
        let stride_reach = (self.going.length() * (0.5 * swing_time + planted_time)).min(WALK_REACH + 0.2 * running);
        // eyes that go down as they set off and come up as they stop are felt more than a leg that doesn't quite reach
        let walking_height = if self.steadied { HIPS_STANDING - 0.035 } else if sound { HIPS_WALKING.min(hips_over(stride_reach)) } else { HIPS_WALKING };
        let hurt_leg = if self.hurt[0] >= self.hurt[1] { 0 } else { 1 };
        let swing_for = |foot: usize| {
            if diff <= 0.01 {
                swing_time
            } else if foot != hurt_leg {
                // The good leg lands sooner to take weight off the hurt one.
                swing_time * (1.0 - 0.65 * diff)
            } else {
                swing_time * (1.0 + 0.95 * diff)
            }
        };
        let planted_before = |foot: usize| {
            if diff <= 0.01 {
                planted_time
            } else if foot == hurt_leg {
                // Estimate: lift off the hurt leg up to 75% sooner after the good leg lands.
                planted_time * (1.0 - 0.75 * diff)
            } else {
                // Estimate: linger briefly on the good leg before stepping onto the hurt leg.
                planted_time * (1.0 + 0.5 * diff)
            }
        };

        let weight_on_hurt = match &self.step {
            Some(s) if diff > 0.01 && s.foot != hurt_leg => 1.0,
            None if diff > 0.01 && self.landed == Some(hurt_leg) => 0.85,
            _ => 0.0,
        };
        // +Z roll tilts +Y toward -X (right): lean over the good leg while the hurt one carries weight.
        let good_sign = if hurt_leg == 0 { 1.0 } else { -1.0 };
        // Estimate: pelvis rolls up to ~0.12 rad and the spine adds up to ~0.26 rad over the good leg.
        let lean_target = good_sign * 0.12 * diff * weight_on_hurt;
        self.lean += (lean_target - self.lean) * (1.0 - (-dt / 0.04).exp());
        let trunk = good_sign * 0.26 * diff * weight_on_hurt;

        let inertia: f32 = upper.iter().filter_map(|&b| world.body(b)).map(|b| b.mass() * (b.position - hips).length_squared()).sum();
        // the faster they go, the wider they turn, unless it's only which way they face that's turning
        let sharpest = if self.face.is_some() { TURN_SPEED * quick } else { TURN_SPEED.min(TURN_PULL / rate.length().max(0.1)) * quick };
        let turning = (off * 7.0).clamp(-sharpest, sharpest);
        let facing = Quat::from_rotation_y(ahead.x.atan2(ahead.z) + turning / RESPONSE) * Quat::from_rotation_x(self.bow) * Quat::from_rotation_z(self.lean);
        // The hip that swings a leg forward tips the trunk the other way twice over: by its own twist on the pelvis,
        // and by shoving the leg's weight forward from under the trunk's. The standing leg's hip holds against both
        // as well as holding the trunk upright, with what the hips have; the balance stands for it (see `tone`).
        // The shove goes in here with the righting and the twist itself is taken off the pelvis below. The shove is
        // m·d·h / I of the twist: the hip turns the leg (mass m, its middle d below the hip, I about the hip) and the
        // push that takes the leg's middle forward meets the trunk at the hip, h below the trunk's middle. With de
        // Leva's segments (d 0.32 m, I 0.035 of the body's mass in m², h 0.31 m) that is 0.57; see `SHOVE`.
        let held = self.step.as_ref().map_or(0.0, |step| limits.pull[step.foot].dot(across));
        let spin = ((turn_to(turned, facing) * RESPONSE - spinning) * (dt / 0.04).min(1.0) + across * SHOVE * held / inertia).clamp_length_max(limits.hips * dt / inertia);
        // the hips turn the trunk against the legs, so that moves the whole body nowhere
        let mass_of = |b: &BodyHandle| world.body(*b).map_or(0.0, |b| b.mass());
        let carried: f32 = bodies.iter().filter(|b| !feet.contains(b)).map(mass_of).sum();
        let hips_at = walking_height + (HIPS_RUNNING - walking_height) * running - CROUCH * self.crouch;
        self.hips_at = hips_at;
        let stance_leg = match &self.step {
            Some(s) => Some(1 - s.foot),
            None => self.landed,
        };
        let support = match (stance_leg, self.step.is_some()) {
            // Estimate: when front thigh muscles are cut past 35%, stance support drops and lets the knee buckle.
            (Some(leg), true) => (1.0 - (self.quad_loss[leg] - 0.35).max(0.0) / 0.55).clamp(0.0, 1.0),
            (Some(leg), false) => 1.0 - 0.8 * ((self.quad_loss[leg] - 0.35).max(0.0) / 0.55).clamp(0.0, 1.0),
            (None, _) => 1.0,
        };
        let lift = carry(world, bodies, *upper.first()?, hips_at * limits.size, limits.size) * support;
        let push = push * dt + Vec3::Y * lift * dt - spin.cross(over - hips) * upper.iter().map(mass_of).sum::<f32>() / carried;
        for &handle in bodies {
            if feet.contains(&handle) {
                continue;
            }
            let Some(body) = world.body_mut(handle) else { continue };
            body.linear_velocity += push;
            if upper.contains(&handle) {
                body.linear_velocity += spin.cross(body.position - hips);
                body.angular_velocity += spin;
            }
        }

        // the swinging hip's twist comes off the pelvis, where it landed, as far as one hip can hold it
        if let Some(step) = &self.step {
            if let Some(pelvis) = world.body_mut(upper[0]) {
                let held = across * limits.pull[step.foot].dot(across).clamp(-limits.hips * 0.5 * dt, limits.hips * 0.5 * dt);
                pelvis.angular_velocity += pelvis.world_inv_inertia() * held;
            }
        }
        // how far a tipped foot's toes or heel hang below where its sole would be, level
        let hang = |foot: usize| world.body(feet[foot]).filter(|_| sound).map_or(0.0, |b| (b.position.y - b.aabb().0.y - SOLE * limits.size).max(0.0));
        if self.step.is_none() {
            self.planted += dt;
            // turning on the spot, the foot that points further from the way they're to face steps round first
            let round = |turn: Quat| (turn * Vec3::X).cross(Vec3::Y).dot(towards);
            let first = if self.face.is_some() && self.going.length() < 0.2 { round(left.1) > round(right.1) } else { (left.0 - right.0).dot(dir) >= 0.0 };
            let foot = self.landed.map_or(first as usize, |last| 1 - last);
            if self.planted >= planted_before(foot) {
                let from = [left.0, right.0][foot] - Vec3::Y * hang(foot);
                let reach = leg_reach((hips.y - [right.0, left.0][foot].y) / limits.size + SOLE) * limits.size;
                self.step = Some(Step { foot, from, to: from, time: 0.0, duration: swing_for(foot), reach });
            }
        }
        // each leg's joints, from where its hip will be to where its ankle has to be by then
        let low = left.0.y.min(right.0.y) + (HIPS_WALKING - 0.05 - CROUCH * self.crouch) * limits.size;
        let hips_to = if self.crouch > 0.1 { hips.with_y(hips.y.min(low)) } else { hips };
        let hip = [0.09, -0.09].map(|x| hips_to + turned * (Vec3::new(x, -0.02, 0.01) * limits.size));
        let reach = |leg: usize, ankle: Vec3, turn: Quat| {
            // the knee bends the way the toes point, and the hips turn over the foot
            let toes = turned.inverse() * turn * Vec3::Z;
            let twist = Quat::from_rotation_y(toes.x.atan2(toes.z) - turning * MUSCLE_LEAD);
            let [thigh, knee, foot] = leg_pose(twist.inverse() * turned.inverse() * (ankle - hip[leg] - w * MUSCLE_LEAD), limits.size);
            [twist * thigh, knee, foot]
        };
        let bend = |leg: usize, at: Vec3, turn: Quat| reach(leg, at + turn * (Vec3::new(0.0, 0.05, -0.06) * limits.size), turn);
        let mut poses = [bend(0, left.0, left.1), bend(1, right.0, right.1)];
        // the stance leg's near straight unless they're going along low or its front thigh muscle is cut through
        for (leg, pose) in poses.iter_mut().enumerate().filter(|_| self.crouch < 0.1) {
            if self.quad_loss[leg] < 0.5 || stance_leg != Some(leg) {
                pose[KNEE] = Quat::from_rotation_x(STANCE_KNEE);
            }
        }
        // A foot on the ground lies flat on it however the pelvis is tipped, until the hips have left it so far behind
        // that it comes up onto its toes.
        for (leg, (at, turn)) in [left, right].into_iter().enumerate() {
            if self.step.as_ref().is_some_and(|s| s.foot == leg) || !sound {
                continue;
            }
            let hip = hips_to + turned * (Vec3::new([0.09, -0.09][leg], HIP_JOINT.0, HIP_JOINT.1) * limits.size) + w * MUSCLE_LEAD;
            // which way the foot points, however far it's tipped up on its toes
            let way = (turn * Vec3::X).cross(Vec3::Y).normalize_or(ahead);
            // the toes stay on what's under them: taken where the foot has got to, a foot that has come off the
            // ground would be followed up into the air
            let toes = at + turn * (Vec3::new(0.0, -SOLE, TOES) * limits.size);
            let toes = toes.with_y(ground_under(world, bodies, toes + Vec3::Y * 0.2, 0.5).unwrap_or(toes.y));
            let facing = Quat::from_rotation_y(way.x.atan2(way.z));
            let tipped = turned * Vec3::Y;
            let back = HIP_BACK + tipped.dot(way).atan2(tipped.y);
            let mut heel = 0.0;
            if let Some([thigh, shin, raised]) = planted(toes, way, hip, back, limits.size).filter(|_| self.crouch < 0.1) {
                poses[leg][HIP] = turned.inverse() * facing * Quat::from_rotation_x(thigh);
                poses[leg][KNEE] = Quat::from_rotation_x(shin - thigh);
                heel = raised;
            }
            poses[leg][ANKLE] = (turned * poses[leg][HIP] * poses[leg][KNEE]).inverse() * facing * Quat::from_rotation_x(heel);
        }
        // the foot lands turned the way the body will be facing by the middle of its stance
        let toes = Quat::from_rotation_y(ahead.x.atan2(ahead.z) + off.clamp(-0.3, 0.3));
        let mut swing = None;
        if let Some(step) = &mut self.step {
            step.time += dt / step.duration;
            let t = step.time.min(1.0);
            let ground = Vec3::new(hips.x, step.to.y, hips.z) + across * [0.5, -0.5][step.foot] * WALK_WIDTH;
            let other = 1 - step.foot;
            let next_stance = swing_for(other) + planted_before(step.foot) + planted_before(other);
            let reach = rate * next_stance * 0.5 + (rate - w) * 0.1;
            // Estimate: steps shorten up to 45% with wound severity.
            let max_reach = (WALK_REACH + 0.2 * running) * (1.0 - 0.45 * worse);
            // and no further than a straight leg reached the ground from where the hips were as the foot left it, walking
            let max_reach = if sound { max_reach.min(step.reach + (max_reach - step.reach) * running) } else { max_reach };
            // where it's to come down goes on with the hips until it's due there; late, it comes down where it was due
            if step.time < 1.0 {
                step.to = ground + rate * (1.0 - t) * step.duration + reach.clamp_length_max(max_reach);
                // it can't come down on the far side of the leg that's standing
                let outward = across * [1.0, -1.0][step.foot];
                let apart = (step.to - [right.0, left.0][step.foot]).dot(outward);
                step.to += outward * (FEET_APART - apart).max(0.0);
            }
            // onto whatever's there: a kerb, a stair, the far side of a threshold
            let knee = 0.45 * limits.size;
            let sole = |foot: Vec3| ground_under(world, bodies, foot + Vec3::Y * 0.1, 0.4).map(|y| foot.y - y);
            let sole = if sound { SOLE * limits.size } else { sole([right.0, left.0][step.foot]).unwrap_or(0.05).clamp(0.02, 0.12) };
            let top = Vec3::new(step.to.x, hips.y - 0.93 * limits.size + knee, step.to.z);
            // (which isn't the inside of what somebody steadied has run into)
            if let Some(y) = ground_under(world, bodies, top, 2.0 * knee).filter(|y| !self.steadied || top.y - y > 0.002) {
                step.to.y = y + sole;
            }
            let lift = 0.07 + 0.12 * running + if step.foot == hurt_leg { 0.10 * diff } else { 0.0 };
            // the knee folds enough to carry the toes clear while the foot's still tipped, less and less as it comes
            // down: at the end the heel is meant to land
            let hung = hang(step.foot) * (1.0 - t * t);
            let at = |t: f32| step.from.lerp(step.to, t * t * (3.0 - 2.0 * t)) + Vec3::Y * (lift * (std::f32::consts::PI * t).sin() + hung);
            let target = at(t);
            poses[step.foot] = bend(step.foot, at((t + MUSCLE_LEAD / step.duration).min(1.0)), toes);
            let foot = [left, right][step.foot].0;
            let quickness = (swing_time / step.duration).max(1.0);
            // walking, a foot goes as fast as its step needs: eased in and out, half as fast again at the middle as
            // over the whole
            let brisk = if sound { 1.6 * (step.to - step.from).length() / step.duration * (1.0 - running) } else { 0.0 };
            let short = ((target - foot) / dt).clamp_length_max(((5.0 + 6.0 * running) * quickness).max(brisk)) - world.body(feet[step.foot]).map_or(Vec3::ZERO, |b| b.linear_velocity);
            // the leg swings as one from the hip; a foot pulled along by itself would drag the hips after it
            let out = foot - hip[step.foot];
            let swung = out.cross(short * 0.5) / out.length_squared();
            for part in legs[step.foot] {
                let Some(body) = world.body_mut(part) else { continue };
                body.linear_velocity += swung.cross(body.position - hip[step.foot]);
                body.angular_velocity += swung;
            }
            if let Some(foot) = world.body_mut(feet[step.foot]) {
                foot.angular_velocity = (turn_to(foot.rotation, toes) * 8.0).clamp_length_max(8.0);
                foot.wake();
            }
            swing = Some((step.foot, t));
            // a step isn't over until the foot is down, or a tenth of a second late
            let down = !sound || foot.y < step.to.y + 0.015 * limits.size || step.time > 1.0 + 0.1 / step.duration;
            if step.time >= 1.0 && down {
                self.landed = Some(step.foot);
                self.step = None;
                self.planted = 0.0;
            }
        }
        let effort = if sound { SWING_HIP + (1.0 - SWING_HIP) * running } else { 1.0 };
        // each arm goes with the leg across from it, and waits with it while both feet are down
        let arms = match (swing, self.landed) {
            (Some((foot, t)), _) => (std::f32::consts::PI * t).cos() * if foot == 0 { 1.0 } else { -1.0 },
            (None, Some(foot)) => if foot == 0 { -1.0 } else { 1.0 },
            _ => 0.0,
        };
        let pace = (self.going.length() / WALK_SWINGS).min(1.0);
        let swings = std::array::from_fn(|k| ARMS_WALKING[k] * pace + (ARMS_RUNNING[k] - ARMS_WALKING[k]) * running);
        Some(Stride { shift: Vec3::ZERO, ankles: [0.0; 2], swing, legs: Some(poses), trunk, effort, sound, arms, swings })
    }
}

/// What the legs give a body to keep its hips `at` above the ground, m/s²: people bounce along on their
/// legs as on springs (Blickhan's spring-mass model), while there's ground in reach and they're upright.
fn carry(world: &World, bodies: &[BodyHandle], hips: BodyHandle, at: f32, size: f32) -> f32 {
    let Some(pelvis) = world.body(hips) else { return 0.0 };
    if (pelvis.rotation * Vec3::Y).y < 0.75 {
        return 0.0;
    }
    let ground = ground_under(world, bodies, pelvis.position, 1.1 * size);
    ground.map_or(0.0, |y| ((at - (pelvis.position.y - y)) * 130.0 - pelvis.linear_velocity.y * 16.0 + world.gravity.length()).clamp(0.0, 25.0))
}

/// A foot's middle above its sole and behind the sole's front edge, the ankle above and behind that edge, and the hip
/// joint below and ahead of the pelvis's middle, m at `size` 1 (see `joint_specs` and `flesh`'s sole).
const SOLE: f32 = 0.043;
const TOES: f32 = 0.124;
const ANKLE_JOINT: (f32, f32) = (0.086, 0.18);
const HIP_JOINT: (f32, f32) = (-0.051, 0.0165);
/// How far back of straight down the pelvis lets a thigh go, rad: a little inside the hip's 19 degrees.
const HIP_BACK: f32 = 0.3;
/// The share of the hip's strength that swings a leg forward at a walk: the hip flexors' moment peaks at about
/// 1 N·m for each kg of body (Winter's gait data), a third of what they have. A run takes all of it.
const SWING_HIP: f32 = 0.33;
/// How hard a swinging leg's hip tips the trunk by shoving the leg along, against its own twist (see `Balance::stride`).
/// The leg's own weights make it 0.57, but with that a carried rifle's barrel swings through a thigh now and then
/// (`walkers_get_round_walls_and_cars_with_their_weapons_held_sensibly`), so it is still counted as much as the twist.
const SHOVE: f32 = 1.0;

/// How far ahead of the pelvis's middle a straight leg sets a foot's middle down flat with the pelvis `high` above
/// the ground, and how high the pelvis has to be for a foot to be set down `ahead`, m at `size` 1.
fn leg_reach(high: f32) -> f32 {
    let (leg, drop) = (2.0 * 0.43 * (0.5 * STANCE_KNEE).cos(), high + HIP_JOINT.0 - ANKLE_JOINT.0);
    (leg * leg - drop * drop).max(0.0).sqrt() + HIP_JOINT.1 + ANKLE_JOINT.1 - TOES
}

fn hips_over(ahead: f32) -> f32 {
    let (leg, out) = (2.0 * 0.43 * (0.5 * STANCE_KNEE).cos(), ahead - HIP_JOINT.1 - ANKLE_JOINT.1 + TOES);
    (leg * leg - out * out).max(0.0).sqrt() + ANKLE_JOINT.0 - HIP_JOINT.0
}

/// How a leg leaves a foot planted once the hips have gone on too far for it to lie flat: how far back of straight
/// down the thigh and the shin lean and how far the heel is up, rad. `toes` is the front edge of the sole, pointing
/// `way`, and the thigh can lean `back` at most. The shin only leans so far over a flat foot before the leg runs out
/// of length. From there the heel rises and the foot turns about its toes (heel-off); once the hip is as far back as
/// it goes the knee gives too and the shin follows the foot down (pre-swing). Nothing while the foot can lie flat.
fn planted(toes: Vec3, way: Vec3, hip: Vec3, back: f32, size: f32) -> Option<[f32; 3]> {
    let bone = 0.43 * size;
    let leg = 2.0 * bone * (0.5 * STANCE_KNEE).cos();
    let (up, behind) = (ANKLE_JOINT.0 * size, ANKLE_JOINT.1 * size);
    if (toes + Vec3::Y * up - way * behind - hip).length() <= leg {
        return None;
    }
    // the ankle goes round the toes at `radius`: the law of cosines on the toes, the ankle and what it hangs from
    let (radius, flat) = (up.hypot(behind), up.atan2(behind));
    let ankle = |from: Vec3, length: f32| {
        let to = from - toes;
        let (along, high) = (to.dot(way), to.y);
        let wanted = (to.length_squared() + radius * radius - length * length) / (2.0 * radius * along.hypot(high));
        let raised = (along.atan2(high) + wanted.clamp(-1.0, 1.0).asin()).clamp(flat, flat + 1.3);
        (toes + (Vec3::Y * raised.sin() - way * raised.cos()) * radius, raised - flat)
    };
    let lean = |from: Vec3, to: Vec3| (from - to).dot(way).atan2(from.y - to.y);
    let (at, heel) = ankle(hip, leg);
    let thigh = lean(hip, at) - 0.5 * STANCE_KNEE;
    if thigh <= back {
        return Some([thigh, thigh + STANCE_KNEE, heel]);
    }
    let knee = hip - (Vec3::Y * back.cos() + way * back.sin()) * bone;
    let (at, heel) = ankle(knee, bone);
    Some([back, lean(knee, at), heel])
}

/// How high whatever's under `from` is, if it's within `reach`, not counting `bodies`.
fn ground_under(world: &World, bodies: &[BodyHandle], from: Vec3, reach: f32) -> Option<f32> {
    Some(world.raycast_filtered(from, Vec3::NEG_Y, reach, |h, _| !bodies.contains(&h))?.point.y)
}

/// How the hip, knee and ankle turn to put the ankle at `to` from the hip (in the pelvis's space)
/// with the foot level: the law of cosines on thigh and shank, 43 cm each at `size` 1.
pub(crate) fn leg_pose(to: Vec3, size: f32) -> [Quat; 3] {
    let bone = 0.43 * size;
    let reach = to.length().clamp(0.3 * size, 2.0 * bone * 0.999);
    let half = (reach / (2.0 * bone)).acos();
    let thigh = to.z.atan2(-to.y) + half;
    let out = to.x.atan2(to.y.hypot(to.z));
    [Quat::from_rotation_z(out) * Quat::from_rotation_x(-thigh), Quat::from_rotation_x(2.0 * half), Quat::from_rotation_x(thigh - 2.0 * half)]
}

/// Which way someone lying with their pelvis turned `turn`, and their head `to_head` from it, faces
/// as they get up: on their back they sit up facing their feet, on their front they push up facing
/// where their head was, and on their side, the way their front already faces.
fn rise_facing(turn: Quat, to_head: Vec3) -> Vec3 {
    let front = turn * Vec3::Z;
    let head = Vec3::new(to_head.x, 0.0, to_head.z).normalize_or(Vec3::Z);
    match Vec3::new(front.x, 0.0, front.z).try_normalize() {
        Some(side_on) if front.y.abs() < 0.7 => side_on,
        _ if front.y > 0.0 => -head,
        _ => head,
    }
}

/// How long getting up off the ground takes, seconds.
const RISE_TIME: f32 = 2.0;

/// Getting up off the ground, as far as `progress` (0 to 1) through it. The feet come in under the
/// hips first; then the trunk is brought up over them and turned upright, facing the way the body
/// lay, while the legs straighten under it. Like `Balance`, it moves the trunk as a whole rather than
/// working it through each joint, and the legs and arms follow on their joints and muscles.
/// `trunk` is the pelvis, belly, chest and head and `legs` each thigh, shin and foot; `from` is where the pelvis started, and the way it
/// will face; `apart` is how far out from the middle their ankles are standing.
fn rise(world: &mut World, trunk: [BodyHandle; 4], legs: [[BodyHandle; 3]; 2], from: (Vec3, Vec3), apart: f32, progress: f32) {
    // where each of the trunk's segments sits above the pelvis standing, and the feet beside it
    const ABOVE: [f32; 4] = [0.0, 0.18, 0.36, 0.63];
    const PELVIS: f32 = 0.97;
    let (anchor, facing) = from;
    let floor = world.raycast_filtered(anchor + Vec3::Y * 0.1, Vec3::NEG_Y, 1.5, |_, b| !b.is_dynamic()).map_or(0.0, |hit| hit.point.y);
    let upright = Quat::from_rotation_y(facing.x.atan2(facing.z));
    let side = Vec3::Y.cross(facing);
    let up = ((progress - 0.25) / 0.75).clamp(0.0, 1.0);
    let up = up * up * (3.0 - 2.0 * up);
    // a leg that's lain twisted under them is unfolded: the knee brought up in front, then straightened over the foot. Left to
    // follow, it stayed twisted, with the foot upside down in the air, and they toppled as soon as they stood on it.
    for [thigh, shin, _] in legs {
        for (part, bent) in [(thigh, -1.7), (shin, 0.35)] {
            let Some(body) = world.body_mut(part) else { continue };
            body.angular_velocity = (turn_to(body.rotation, upright * Quat::from_rotation_x(bent * (1.0 - up))) * 5.0).clamp_length_max(6.0);
            body.wake();
        }
    }
    let feet = legs.map(|leg| leg[2]);
    // and the body comes forward over the feet as it rises
    let feet_at = feet.iter().filter_map(|&f| world.body(f)).map(|b| b.position).sum::<Vec3>() / 2.0;
    let over = anchor.lerp(feet_at, up);
    for (k, &foot) in feet.iter().enumerate() {
        let Some(body) = world.body_mut(foot) else { continue };
        let target = Vec3::new(anchor.x, floor + 0.036, anchor.z) + side * if k == 0 { apart } else { -apart };
        body.linear_velocity = ((target - body.position) / 0.2).clamp_length_max(3.0);
        body.angular_velocity = (turn_to(body.rotation, upright) * 4.0).clamp_length_max(6.0);
        body.wake();
    }
    for (k, &part) in trunk.iter().enumerate() {
        let Some(body) = world.body_mut(part) else { continue };
        // sitting up first, then standing: the trunk is held upright over a rising pelvis
        let height = anchor.y + (floor + PELVIS - anchor.y) * up + ABOVE[k];
        let target = Vec3::new(over.x, height, over.z);
        body.linear_velocity = ((target - body.position) / 0.2).clamp_length_max(2.5);
        body.angular_velocity = (turn_to(body.rotation, upright) * 4.0 * up.max(0.2)).clamp_length_max(4.0);
        body.wake();
    }
}

/// Every segment: pelvis 0, abdomen 1, thorax 2, head 3, then the left (4..) and right (10..)
/// thigh, shank, foot, upper arm, forearm and hand.
pub(crate) fn skeleton() -> Vec<Segment> {
    let mut segs: Vec<Segment> = trunk().into_iter().collect();
    segs.extend(segments(1.0));
    segs.extend(segments(-1.0));
    segs
}

/// Which segments are joined and how, by index into `skeleton`, for a 1.75 m person facing +Z.
pub(crate) fn joint_specs() -> Vec<(usize, usize, JointDesc)> {
    let (pelvis, abdomen, thorax, head) = (0, 1, 2, 3);
    let (thigh, shank, foot, upper, fore, hand) = (0, 1, 2, 3, 4, 5);

    // Twist is axial rotation about the limb: the neck turns about 70° each way, the thoracic and
    // lumbar spine much less, the hip about 40-50° in and out, the shoulder 80-90°, and the forearm
    // turns the hand 80° each way. Neck limits are the crash-test Nij intercepts (6.8 kN, ~300 N·m).
    let hip_center = Vec3::new(0.0, -(0.83f32).cos(), (0.83f32).sin());
    let mut specs: Vec<(usize, usize, JointDesc)> = vec![
        (thorax, head, JointDesc::ball(Vec3::new(0.0, 1.48, -0.01)).cone(Vec3::Y, 0.75).twist(-1.2, 1.2).damping(0.5).muscle(40.0).breakable(6800.0).breakable_torque(250.0)),
        (abdomen, thorax, JointDesc::ball(Vec3::new(0.0, 1.29, -0.03)).cone(Vec3::Y, 0.3).twist(-0.3, 0.3).damping(2.0).muscle(300.0).breakable(12000.0).breakable_torque(900.0)),
        (pelvis, abdomen, JointDesc::ball(Vec3::new(0.0, 1.075, -0.03)).cone(Vec3::Y, 0.45).twist(-0.15, 0.15).damping(2.0).muscle(350.0).breakable(12000.0).breakable_torque(900.0)),
    ];
    for (side, first) in [(1.0f32, 4), (-1.0, 10)] {
        let idx = |i: usize| first + i;
        let x = |v: f32| v * side;
        specs.extend([
            (pelvis, idx(thigh), JointDesc::ball(Vec3::new(x(0.09), 0.93, 0.0)).swing(hip_center, Vec3::NEG_Y, 1.17).twist(-0.75, 0.75).damping(1.5).muscle(400.0).breakable(15000.0).breakable_torque(1500.0)),
            (idx(thigh), idx(shank), JointDesc::hinge(Vec3::new(x(0.09), 0.5, 0.0), Vec3::X).limits(-0.05, 2.65).damping(1.0).muscle(300.0).breakable(9000.0).breakable_torque(450.0)),
            (idx(shank), idx(foot), JointDesc::hinge(Vec3::new(x(0.09), 0.07, -0.01), Vec3::X).limits(-0.35, 0.87).damping(0.3).muscle(150.0).breakable(6000.0).breakable_torque(300.0)),
            (thorax, idx(upper), JointDesc::ball(Vec3::new(x(0.18), 1.43, 0.0)).swing(Vec3::new(x(0.6), -0.6, 0.55), Vec3::NEG_Y, 1.9).twist(-1.3, 1.3).damping(0.5).muscle(80.0).breakable(3500.0).breakable_torque(300.0)),
            (idx(upper), idx(fore), JointDesc::hinge(Vec3::new(x(0.2), 1.15, 0.0), Vec3::NEG_X).limits(-0.05, 2.5).damping(0.4).muscle(60.0).breakable(3500.0).breakable_torque(250.0)),
            (idx(fore), idx(hand), JointDesc::ball(Vec3::new(x(0.2), 0.88, 0.0)).cone(Vec3::NEG_Y, 1.0).twist(-1.4, 1.4).damping(0.1).muscle(15.0).breakable(2500.0).breakable_torque(120.0)),
        ]);
    }
    // the muscle values above are only tone to stand with until `drive_muscles` takes over
    for (i, (_, _, desc)) in specs.iter_mut().enumerate() {
        *desc = desc.muscle_speed(muscle_of(i).1).tolerates(0.03);
    }
    specs
}

/// How far out from the middle a woman's shoulder joints are, m: the man's 0.18 by ANSUR II's biacromial breadths
/// over stature, 0.224 for women against 0.237 for men (RESEARCH.md, Builds).
const HER_SHOULDER: f32 = 0.17;
/// How far out a woman's forearm turns from her upper arm at the elbow, rad: 8°, as the figure the user gave hangs
/// hers, with the upper arm straight down. It's her carrying angle, 15.1° against a man's 11.0° in 600 students
/// (RESEARCH.md, Builds), less of it showing with the palm turned in to the thigh. It's what keeps her hands clear of
/// her broader hips, and it leaves her wrists within 2 mm of where they were with her arm drawn on the man's.
const HER_CARRYING: f32 = 0.14;
/// How far out from the middle a woman's knees and ankles are, m: she stands with her knees and feet together, as the
/// figure the user gave does, measured off it. Each leg then leans in about 3° from the hip joint, which is where the
/// man's is: hip joints are about 17 cm apart in both sexes, which at her height is within 2 mm of his here. Her knee
/// comes in a little past the line from hip to ankle, as women's stand about 2° more knock-kneed than men's.
const HER_KNEE: f32 = 0.062;
const HER_ANKLE: f32 = 0.045;

/// How someone of `build` stands against the man the template is drawn on (see `flesh::Template`), segment by segment:
/// each moved and turned whole to where their own skeleton has it. `None` where it's where his is.
pub(crate) fn stance(build: &Build, segment: usize) -> Option<Mat4> {
    if build.sex == Sex::Male || segment < 4 {
        return None;
    }
    let side = if segment < 10 { 1.0 } else { -1.0 };
    // turned out from the middle by `angle` about `at`, whichever side it's on
    let about = |at: Vec3, angle: f32| Mat4::from_translation(at) * Mat4::from_rotation_z(side * angle) * Mat4::from_translation(-at);
    let (hip, knee, ankle) = (Vec3::new(side * 0.09, 0.93, 0.0), Vec3::new(side * 0.09, 0.5, 0.0), Vec3::new(side * 0.09, 0.07, -0.01));
    // the thigh leans in from the hip, and the shank a little less from the knee
    let (thigh_in, shank_in) = (((0.09 - HER_KNEE) / (hip.y - knee.y)).asin(), ((HER_KNEE - HER_ANKLE) / (knee.y - ankle.y)).asin());
    let thigh = about(hip, -thigh_in);
    let shank = about(thigh.transform_point3(knee), thigh_in - shank_in) * thigh;
    // the man's upper arm leans out from his shoulder to his elbow, and his forearm hangs straight down from there;
    // hers hangs straight down from her shoulder, and her forearm turns out from it at the elbow
    let arm_in = ((0.2 - 0.18) / (1.43 - 1.15f32)).atan();
    let upper = about(Vec3::new(side * HER_SHOULDER, 1.43, 0.0), -arm_in) * Mat4::from_translation(Vec3::X * side * (HER_SHOULDER - 0.18));
    Some(match (segment - 4) % 6 {
        0 => thigh,
        1 => shank,
        2 => Mat4::from_translation(shank.transform_point3(ankle) - ankle),
        3 => upper,
        _ => about(upper.transform_point3(Vec3::new(side * 0.2, 1.15, 0.0)), arm_in + HER_CARRYING) * upper,
    })
}

/// The man's joint `desc` as it is in someone of `build`, whose segment `child`, the one it moves, stands as `stance`
/// has it.
pub(crate) fn stood(desc: JointDesc, build: &Build, child: usize) -> JointDesc {
    let Some(place) = stance(build, child) else { return desc };
    let mut desc = desc.rotated(Quat::from_mat4(&place));
    desc.anchor = place.transform_point3(desc.anchor);
    desc
}

/// Where joint `i` is in someone of `build`, in the standing frame of a 1.75 m person.
pub(crate) fn joint_at(build: &Build, i: usize) -> Vec3 {
    let (_, child, desc) = joint_specs().swap_remove(i);
    stood(desc, build, child).anchor
}

/// Where the body of segment `segment` stands and how it's turned, for someone of `build`, `scale` times the template,
/// turned `turn`, whose body's middle is at `center` in the template at their size.
fn rest_of(build: &Build, segment: usize, center: Vec3, scale: f32, turn: Quat) -> (Vec3, Quat) {
    match stance(build, segment) {
        Some(place) => (turn * (place.transform_point3(center / scale) * scale), turn * Quat::from_mat4(&place)),
        None => (turn * center, turn),
    }
}

/// Joint descs above are written for a 1.75 m person facing +Z at the origin.
pub(crate) fn rotate_desc(mut desc: JointDesc, turn: Quat, feet: Vec3, scale: f32) -> JointDesc {
    desc.anchor = feet + turn * (desc.anchor * scale);
    desc.rotated(turn)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 1.75 m, 75 kg person's bodies and joints in a world of their own.
    fn standing_person() -> (World, Vec<BodyHandle>, Vec<JointHandle>) {
        standing_built(Build::MAN)
    }

    /// Someone of `build`, 1.75 m and 75 kg, in a world of their own, standing as their skeleton has them.
    fn standing_built(build: Build) -> (World, Vec<BodyHandle>, Vec<JointHandle>) {
        let mut world = World::new();
        world.add_body(Body::new_static(Shape::Plane));
        let template = flesh::Template::of(&build);
        let bodies: Vec<BodyHandle> = skeleton()
            .iter()
            .zip(&template.hull_points)
            .enumerate()
            .map(|(i, (seg, points))| {
                let (hull, center) = Hull::from_points(points).unwrap().centered();
                let share = if build.sex == Sex::Female { HER_SEGMENTS[i] } else { seg.mass };
                let density = share * 75.0 / hull.volume();
                let (at, rotation) = rest_of(&build, i, center, 1.0, Quat::IDENTITY);
                let mut body = Body::new_dynamic(Shape::Hull(Arc::new(hull)), density).with_position(at).with_rotation(rotation).with_friction(0.9);
                body.angular_damping = 0.4;
                body.linear_damping = 0.05;
                body.give = FLESH_GIVE;
                world.add_body(body)
            })
            .collect();
        let joints = joint_specs().into_iter().filter_map(|(a, b, desc)| world.add_joint(bodies[a], bodies[b], stood(desc, &build, b))).collect();
        (world, bodies, joints)
    }

    /// A woman's segments meet at every joint but her shoulders, which come in, so none is pulled apart as she's made;
    /// her feet stand level; and her shoulders are narrower, her knees and feet together and her hips where a man's are.
    #[test]
    fn a_womans_skeleton_is_her_own_and_holds_together() {
        let (man, woman) = (Build::MAN, Build::WOMAN);
        let at = |segment: usize, p: Vec3| stance(&woman, segment).map_or(p, |place| place.transform_point3(p));
        for (i, (a, b, desc)) in joint_specs().into_iter().enumerate().filter(|(i, _)| ![LEFT + SHOULDER, RIGHT + SHOULDER].contains(i)) {
            let gap = at(a, desc.anchor).distance(at(b, desc.anchor));
            assert!(gap < 1e-5, "{} is {:.1} mm apart", JOINTS[i], gap * 1e3);
        }
        for foot in FEET {
            let turn = Quat::from_mat4(&stance(&woman, foot).unwrap());
            assert!(turn.angle_between(Quat::IDENTITY) < 1e-5, "a foot is turned {turn}");
        }
        let x = |build: &Build, joint: usize| joint_at(build, joint).x;
        assert!(stance(&man, 7).is_none() && x(&man, LEFT + SHOULDER) == 0.18 && x(&man, RIGHT + KNEE) == -0.09);
        // ANSUR II's biacromial breadths over stature, 0.224 for women and 0.237 for men
        assert!((x(&woman, LEFT + SHOULDER) / x(&man, LEFT + SHOULDER) - 0.224 / 0.237).abs() < 0.01);
        for (joint, out) in [(HIP, 0.09), (KNEE, HER_KNEE), (ANKLE, HER_ANKLE)] {
            assert!((x(&woman, LEFT + joint) - out).abs() < 1e-5 && (x(&woman, RIGHT + joint) + out).abs() < 1e-5, "{} at {}", JOINTS[LEFT + joint], x(&woman, LEFT + joint));
        }
        // and her upper arm hangs straight down, her forearm turning out from the elbow
        let upper = joint_at(&woman, LEFT + ELBOW) - joint_at(&woman, LEFT + SHOULDER);
        assert!(upper.x.abs() < 1e-5, "her upper arm leans out {upper}");
        let forearm = joint_at(&woman, LEFT + WRIST) - joint_at(&woman, LEFT + ELBOW);
        assert!((forearm.x / -forearm.y - HER_CARRYING.tan()).abs() < 1e-3, "her forearm leans out {forearm}");
    }

    fn fastest(world: &World, bodies: &[BodyHandle]) -> f32 {
        bodies.iter().filter_map(|&b| world.body(b)).map(|b| b.linear_velocity.length()).fold(0.0, f32::max)
    }

    #[test]
    fn person_stands_balancing_on_their_ankles() {
        let (mut world, bodies, joints) = standing_person();
        let feet = [6, 12].map(|f| world.body(bodies[f]).unwrap().position.y);
        let head = world.body(bodies[3]).unwrap().position;
        let mut balance = Balance::default();
        for _ in 0..180 {
            stand(&mut world, &bodies, &joints, &mut balance);
        }
        // they lean in until their weight is a little ahead of the ankles, and settle a little on their joints
        let moved = world.body(bodies[3]).unwrap().position - head;
        assert!(moved.with_y(0.0).length() < 0.06 && moved.y > -0.04, "the head moved {moved}");
        // still as a whole, though a limb may sway a little
        let mass: f32 = bodies.iter().map(|&b| world.body(b).unwrap().mass()).sum();
        let drift = bodies.iter().map(|&b| world.body(b).unwrap()).map(|b| b.linear_velocity * b.mass()).sum::<Vec3>() / mass;
        let fast = fastest(&world, &bodies);
        assert!(drift.length() < 0.1 && fast < 0.4, "still moving at {fast:.3} m/s with drift {drift}");
        // stiff contacts keep a lone foot up (see the physics tests), but under a whole body the soft
        // joints above it still let it sink a little
        for (foot, at) in [6, 12].into_iter().zip(feet) {
            let sunk = at - world.body(bodies[foot]).unwrap().position.y;
            assert!(sunk < 0.03, "a foot sank {sunk} m");
        }
    }

    /// One step of a healthy person keeping their feet, muscles at full strength.
    fn stand(world: &mut World, bodies: &[BodyHandle], joints: &[JointHandle], balance: &mut Balance) -> bool {
        let upper: Vec<BodyHandle> = (0..16).filter(|s| !LEGS.contains(s)).map(|s| bodies[s]).collect();
        let limits = Limits { toes: 370.0, heels: 100.0, hips: 400.0, pull: [Vec3::ZERO; 2], size: 1.0 };
        let stride = balance.update(world, bodies, &upper, [[bodies[4], bodies[5], bodies[6]], [bodies[10], bodies[11], bodies[12]]], limits, 1.0 / 60.0);
        stiffen_feet(world, [Some(bodies[6]), Some(bodies[12])], stride.is_some());
        for (i, &joint) in joints.iter().enumerate() {
            world.drive(joint, leg_bend(i, stride.as_ref(), 0.0, &Build::MAN), muscle_of(i).0.map(|t| t * tone(i, stride.as_ref(), stride.is_some())));
        }
        world.step(1.0 / 60.0);
        balance.step.is_some()
    }

    #[test]
    fn standing_still_means_still() {
        let (mut world, bodies, joints) = standing_person();
        let mut balance = Balance::default();
        for _ in 0..240 {
            stand(&mut world, &bodies, &joints, &mut balance);
        }
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        for _ in 0..60 {
            stand(&mut world, &bodies, &joints, &mut balance);
            let hips = world.body(bodies[0]).unwrap().position.y;
            (low, high) = (low.min(hips), high.max(hips));
        }
        assert!(high - low < 0.003, "the hips bob {:.1} mm", (high - low) * 1e3);
    }

    #[test]
    fn a_weight_shift_leaves_planted_feet_to_the_solver() {
        let (mut world, bodies, _) = standing_person();
        let mut balance = Balance::default();
        world.body_mut(bodies[0]).unwrap().linear_velocity.x = 0.6;
        let upper: Vec<_> = (0..16).filter(|s| !LEGS.contains(s)).map(|s| bodies[s]).collect();
        let limits = Limits { toes: 370.0, heels: 100.0, hips: 400.0, pull: [Vec3::ZERO; 2], size: 1.0 };
        let stride = balance.update(&mut world, &bodies, &upper, [[bodies[4], bodies[5], bodies[6]], [bodies[10], bodies[11], bodies[12]]], limits, 1.0 / 60.0).unwrap();
        assert!(stride.swing.is_none() && stride.shift.x < 0.0);
        for foot in FEET {
            let body = world.body(bodies[foot]).unwrap();
            assert_eq!(body.linear_velocity, Vec3::ZERO);
            assert_eq!(body.angular_velocity, Vec3::ZERO);
        }
    }

    /// Pushes a standing person forward by `speed` m/s, lets them react for three seconds, and
    /// returns whether they stepped and how high their head ended up.
    fn push(speed: f32) -> (bool, f32) {
        let (mut world, bodies, joints) = standing_person();
        let mut balance = Balance::default();
        for _ in 0..30 {
            stand(&mut world, &bodies, &joints, &mut balance);
        }
        // shoved in the back: the trunk gets it all, the legs nothing
        for &b in &bodies[0..4] {
            world.body_mut(b).unwrap().linear_velocity += Vec3::Z * speed;
        }
        let mut stepped = false;
        for _ in 0..180 {
            stepped |= stand(&mut world, &bodies, &joints, &mut balance);
        }
        (stepped, world.body(bodies[3]).unwrap().position.y)
    }

    #[test]
    fn they_walk_where_they_are_told() {
        let (mut world, bodies, joints) = standing_person();
        let mut balance = Balance::default();
        for _ in 0..30 {
            stand(&mut world, &bodies, &joints, &mut balance);
        }
        let start = world.body(bodies[0]).unwrap().position;
        balance.walk = Some(Vec3::Z * 1.2);
        let mut steps = 0;
        let mut stepping = false;
        for _ in 0..240 {
            let now = stand(&mut world, &bodies, &joints, &mut balance);
            steps += (now && !stepping) as usize;
            stepping = now;
        }
        let moved = world.body(bodies[0]).unwrap().position - start;
        let head = world.body(bodies[3]).unwrap().position.y;
        assert!(moved.z > 2.0 && moved.x.abs() < 0.5, "walked {moved} in 4 s");
        assert!(steps >= 6, "only {steps} steps");
        assert!(head > 1.35, "fell: head at {head}");

        // and they stop when told
        balance.walk = None;
        for _ in 0..120 {
            stand(&mut world, &bodies, &joints, &mut balance);
        }
        assert!(world.body(bodies[3]).unwrap().position.y > 1.35, "fell stopping");
    }

    #[test]
    fn they_run_turn_and_stop_on_their_feet() {
        for speed in [1.5, 2.5, 4.0] {
            let (mut world, bodies, joints) = standing_person();
            let mut balance = Balance::default();
            let mut go = |world: &mut World, walk: Option<Vec3>, steps: usize| {
                balance.walk = walk;
                for _ in 0..steps {
                    stand(world, &bodies, &joints, &mut balance);
                }
                world.body(bodies[0]).unwrap().position
            };
            let from = go(&mut world, None, 30);
            let to = go(&mut world, Some(Vec3::Z * speed), 240);
            assert!((to - from).z > speed * 2.7, "at {speed} m/s went {} in 4 s", to - from);
            go(&mut world, Some(Vec3::new(0.5, 0.0, 0.87) * speed), 120);
            go(&mut world, None, 120);
            assert!(world.body(bodies[3]).unwrap().position.y > 1.35, "fell running at {speed}");
        }
    }

    #[test]
    fn they_get_going_turn_and_stop_as_quickly_as_people_do() {
        let on_the_spot = 0.12;
        for (speed, gets_going, turns, stops) in [(on_the_spot, 0.1, 1.2, 0.5), (1.5, 0.4, 1.2, 0.5), (4.0, 0.9, 1.7, 1.2), (6.0, 1.1, 2.2, 1.6)] {
            let (mut world, bodies, joints) = standing_person();
            let mut balance = Balance { face: Some(Vec3::Z), ..Balance::default() };
            let mut until = |walk: Option<Vec3>, face: Vec3| {
                (balance.walk, balance.face) = (walk, Some(face));
                let mut took = None;
                for k in 0..180 {
                    stand(&mut world, &bodies, &joints, &mut balance);
                    let off = world.body(bodies[0]).unwrap().linear_velocity.with_y(0.0).distance(walk.unwrap_or(Vec3::ZERO));
                    if off < (speed * 0.25f32).max(0.25) {
                        took = took.or(Some(k as f32 / 60.0));
                    }
                }
                assert!(world.body(bodies[3]).unwrap().position.y > 1.35, "fell at {speed} m/s");
                took.unwrap_or(f32::INFINITY)
            };
            let took = [until(Some(Vec3::Z * speed), Vec3::Z), until(Some(Vec3::NEG_Z * speed), Vec3::NEG_Z), until(None, Vec3::NEG_Z)];
            assert!(took[0] <= gets_going && took[1] <= turns && took[2] <= stops, "at {speed} m/s getting going, turning round and stopping took {took:?} s");
            let facing = world.body(bodies[0]).unwrap().rotation * Vec3::Z;
            assert!(facing.z < -0.9, "told to turn round, they face {facing}");
        }
    }

    #[test]
    fn they_go_up_a_step() {
        let (mut world, bodies, joints) = standing_person();
        world.add_body(Body::new_static(Shape::cuboid(Vec3::new(2.0, 0.085, 5.0))).with_position(Vec3::new(0.0, 0.085, 6.0)));
        let mut balance = Balance { walk: Some(Vec3::Z * 1.2), ..Balance::default() };
        for _ in 0..300 {
            stand(&mut world, &bodies, &joints, &mut balance);
        }
        let (hips, head) = (world.body(bodies[0]).unwrap().position, world.body(bodies[3]).unwrap().position);
        assert!(hips.z > 2.5 && head.y > 1.55, "got to {hips} with the head at {}", head.y);
    }

    #[test]
    fn they_crouch_and_stand_up_again() {
        let (mut world, bodies, joints) = standing_person();
        let mut balance = Balance::default();
        let mut head = |world: &mut World, crouch: f32| {
            for _ in 0..120 {
                balance.crouch += (crouch - balance.crouch).clamp(-0.06, 0.06);
                stand(world, &bodies, &joints, &mut balance);
            }
            world.body(bodies[3]).unwrap().position.y
        };
        let (up, down, again) = (head(&mut world, 0.0), head(&mut world, 1.0), head(&mut world, 0.0));
        assert!(down < up - 0.25 && down > 1.1, "crouching took the head from {up} to {down}");
        assert!(again > up - 0.06, "and only got back to {again}");
    }

    #[test]
    fn they_step_sideways_and_back_without_turning_round() {
        for way in [Vec3::new(0.0, 0.0, -1.4), Vec3::new(1.5, 0.0, 0.0), Vec3::new(-1.5, 0.0, 0.0), Vec3::new(0.0, 0.0, -0.55)] {
            let (mut world, bodies, joints) = standing_person();
            let mut balance = Balance { face: Some(Vec3::Z), ..Balance::default() };
            for _ in 0..60 {
                stand(&mut world, &bodies, &joints, &mut balance);
            }
            let from = world.body(bodies[0]).unwrap().position;
            balance.walk = Some(way);
            for _ in 0..300 {
                stand(&mut world, &bodies, &joints, &mut balance);
            }
            let hips = world.body(bodies[0]).unwrap();
            let gone = (hips.position - from).with_y(0.0);
            assert!(hips.position.y > 0.85, "fell going {way}");
            assert!(gone.dot(way.normalize()) > 1.2, "told to go {way}, went {gone}");
            assert!((hips.rotation * Vec3::Z).z > 0.8, "turned to {} going {way}", hips.rotation * Vec3::Z);
        }
    }

    #[test]
    fn they_turn_as_they_walk() {
        for turn in [1.57f32, -1.2, 3.1] {
            let (mut world, bodies, joints) = standing_person();
            let mut balance = Balance::default();
            let asked = Quat::from_rotation_y(turn) * Vec3::Z;
            for k in 0..480 {
                balance.walk = Some(if k < 120 { Vec3::Z } else { asked });
                stand(&mut world, &bodies, &joints, &mut balance);
            }
            let facing = world.body(bodies[0]).unwrap().rotation * Vec3::Z;
            assert!(facing.dot(asked) > 0.8, "turning {turn}, they ended up facing {facing}");
            let head = world.body(bodies[3]).unwrap().position.y;
            assert!(head > 1.35, "fell turning {turn}: head at {head}");
        }
    }

    #[test]
    fn they_get_up_off_the_ground() {
        let (mut world, bodies, joints) = standing_person();
        for &j in &joints {
            world.set_muscle(j, 0.0);
        }
        for _ in 0..240 {
            world.step(1.0 / 60.0);
        }
        assert!(world.body(bodies[3]).unwrap().position.y < 0.5, "never fell");
        let pelvis = world.body(bodies[0]).unwrap().position;
        let facing = rise_facing(world.body(bodies[0]).unwrap().rotation, world.body(bodies[3]).unwrap().position - pelvis);
        let frames = (RISE_TIME * 60.0) as usize;
        for k in 0..frames {
            let progress = k as f32 / frames as f32;
            rise(&mut world, [bodies[0], bodies[1], bodies[2], bodies[3]], [[bodies[4], bodies[5], bodies[6]], [bodies[10], bodies[11], bodies[12]]], (pelvis, facing), joint_at(&Build::MAN, LEFT + ANKLE).x, progress);
            let folded = 1.0 - ((progress - 0.25) / 0.75).clamp(0.0, 1.0);
            for (i, &joint) in joints.iter().enumerate() {
                world.drive(joint, leg_bend(i, None, folded, &Build::MAN), muscle_of(i).0);
            }
            world.step(1.0 / 60.0);
        }
        let mut balance = Balance::default();
        for _ in 0..90 {
            stand(&mut world, &bodies, &joints, &mut balance);
        }
        let head = world.body(bodies[3]).unwrap().position.y;
        assert!(head > 1.4, "still down: head at {head}");
    }

    #[test]
    fn a_nudge_is_taken_at_the_ankles() {
        let (stepped, head) = push(0.2);
        assert!(!stepped, "stepped for a nudge");
        assert!(head > 1.5, "fell over: head at {head}");
    }

    #[test]
    fn a_shove_makes_them_step_and_stay_up() {
        let (stepped, head) = push(1.4);
        assert!(stepped, "never stepped");
        assert!(head > 1.4, "fell over: head at {head}");
    }

    #[test]
    fn a_hard_shove_puts_them_down() {
        let (_, head) = push(3.5);
        assert!(head < 1.0, "still up: head at {head}");
    }

    #[test]
    fn cannonball_knocks_a_person_down_without_blowing_them_apart() {
        let (mut world, bodies, joints) = standing_person();
        // 25 kg of iron at 25 m/s
        let ball = Body::new_dynamic(Shape::sphere(0.0915), 7800.0).with_position(Vec3::new(0.0, 1.1, 1.0)).with_velocity(Vec3::NEG_Z * 25.0);
        world.add_body(ball);
        for j in &joints {
            world.set_muscle(*j, 0.0);
        }
        for _ in 0..180 {
            let start = std::time::Instant::now();
            world.step(1.0 / 60.0);
            assert!(start.elapsed().as_secs_f32() < 0.25, "a step took {:?}", start.elapsed());
            assert!(fastest(&world, &bodies) < 30.0, "flung about");
        }
        // knocked back and down
        let pelvis = world.body(bodies[0]).unwrap().position;
        assert!(pelvis.z < -0.2 && pelvis.y < 0.6, "pelvis ended at {pelvis}");
    }

    #[test]
    fn limp_person_crumples_and_settles() {
        let (mut world, bodies, joints) = standing_person();
        for j in &joints {
            world.set_muscle(*j, 0.0);
        }
        for _ in 0..300 {
            world.step(1.0 / 60.0);
        }
        assert!(world.body(bodies[3]).unwrap().position.y < 0.5, "never fell");
        assert!(fastest(&world, &bodies) < 0.3, "still twitching");
        assert_eq!(joints.iter().filter(|j| world.joint(**j).is_some()).count(), joints.len(), "a joint broke falling down");
    }

    #[cfg(windows)]
    fn feet_on_ground(ctx: &Context, floor: BodyHandle, feet: [BodyHandle; 2]) -> [bool; 2] {
        let mut down = [false; 2];
        for e in ctx.world.contact_events() {
            for (i, &foot) in feet.iter().enumerate() {
                if (e.a == floor && e.b == foot) || (e.b == floor && e.a == foot) {
                    down[i] = true;
                }
            }
        }
        down
    }

    #[cfg(windows)]
    fn walk_10m(wound: impl FnOnce(&mut Context, usize)) -> (f32, f32, f32, f32) {
        use glengine_render::Material;
        let mut out = (0.0, 0.0, 0.0, 0.0);
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            let floor = ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            let floor_body = ctx.objects.get(floor).unwrap().body.unwrap();
            let h = spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
            let dt = 1.0 / 60.0;
            for _ in 0..30 {
                ctx.time += dt;
                ctx.step_physics(dt);
            }
            wound(ctx, h);
            for _ in 0..45 {
                ctx.time += dt;
                ctx.step_physics(dt);
            }
            let feet = [6, 12].map(|p| ctx.objects.get(ctx.humans[h].parts[p]).unwrap().body.unwrap());
            let pelvis = ctx.objects.get(ctx.humans[h].parts[0]).unwrap().body.unwrap();
            let head = ctx.objects.get(ctx.humans[h].parts[3]).unwrap().body.unwrap();
            ctx.humans[h].walk(Some(Vec3::Z * 1.3));
            let start_z = ctx.world.body(pelvis).unwrap().position.z;
            let (mut left_time, mut right_time, mut elapsed, mut min_head) = (0.0, 0.0, 0.0, f32::MAX);
            // Each foot's time down is counted over whole strides, from one footfall of the left foot to its last:
            // cut off at 10 m, whichever foot happened to be down then had up to a stance more than the other.
            let (mut footfalls, mut left_up) = (Vec::new(), 0.0);
            let whole = |left_time: f32, right_time: f32, footfalls: &[(f32, f32)]| match footfalls {
                [first, .., last] => (last.0 - first.0, last.1 - first.1),
                _ => (left_time, right_time),
            };
            for _ in 0..1800 {
                ctx.time += dt;
                ctx.step_physics(dt);
                elapsed += dt;
                let [left_down, right_down] = feet_on_ground(ctx, floor_body, feet);
                // a foot that loses the ground for a frame or two in its stance hasn't stepped
                if left_down && left_up > 0.15 {
                    footfalls.push((left_time, right_time));
                }
                left_up = if left_down { 0.0 } else { left_up + dt };
                if left_down {
                    left_time += dt;
                }
                if right_down {
                    right_time += dt;
                }
                let head_y = ctx.world.body(head).map_or(0.0, |b| b.position.y);
                min_head = min_head.min(head_y);
                let z = ctx.world.body(pelvis).unwrap().position.z;
                if z - start_z >= 10.0 || head_y < 0.8 {
                    let (left, right) = whole(left_time, right_time, &footfalls);
                    out = (left, right, (z - start_z) / elapsed, min_head);
                    return;
                }
            }
            let z = ctx.world.body(pelvis).unwrap().position.z;
            let (left, right) = whole(left_time, right_time, &footfalls);
            out = (left, right, (z - start_z) / elapsed, min_head);
        });
        out
    }

    #[cfg(windows)]
    #[test]
    fn women_and_heavy_men_walk_without_falling() {
        use glengine_render::Material;
        let builds = [
            (Build { sex: Sex::Female, ..Build::MAN }, 1.63),
            (Build { sex: Sex::Female, fat: 0, muscle: 0, ..Build::MAN }, 1.55),
            (Build { fat: 4, ..Build::MAN }, 1.78),
            (Build { muscle: 3, ..Build::MAN }, 1.8),
        ];
        for (build, height) in builds {
            crate::context::tests::with_test_context(|ctx| {
                ctx.clear();
                ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
                let h = spawn_built(ctx, Vec3::ZERO, 0.0, height, build.mass(height), build);
                let dt = 1.0 / 60.0;
                for _ in 0..60 {
                    ctx.time += dt;
                    ctx.step_physics(dt);
                }
                let pelvis = ctx.objects.get(ctx.humans[h].parts[0]).unwrap().body.unwrap();
                let head = ctx.objects.get(ctx.humans[h].parts[3]).unwrap().body.unwrap();
                ctx.humans[h].walk(Some(Vec3::Z * 1.3));
                let (start, mut lowest) = (ctx.world.body(pelvis).unwrap().position.z, f32::MAX);
                for _ in 0..600 {
                    ctx.time += dt;
                    ctx.step_physics(dt);
                    lowest = lowest.min(ctx.world.body(head).map_or(0.0, |b| b.position.y));
                }
                let went = ctx.world.body(pelvis).unwrap().position.z - start;
                // ten seconds at what they were asked for would be 13 m; standing up the head stays above three quarters
                // of their height
                assert!(lowest > 0.75 * height, "{build:?} fell: head down to {lowest:.2} m");
                assert!(went > 8.0, "{build:?} only walked {went:.1} m in ten seconds");
            });
        }
    }

    #[cfg(windows)]
    #[test]
    fn deep_thigh_wound_causes_antalgic_limp() {
        let (u_left, u_right, u_speed, u_head) = walk_10m(|_, _| {});
        let (h_left, h_right, h_speed, h_head) = walk_10m(|ctx, _| {
            // deep slash into the outside/front of the left thigh, sparing the femur
            let edge_from = [Vec3::new(0.08, 0.72, 0.20), Vec3::new(0.20, 0.70, 0.20)];
            let edge_to = [Vec3::new(0.08, 0.70, 0.03), Vec3::new(0.20, 0.68, 0.03)];
            ctx.slash(edge_from, edge_to, 14.0);
        });
        assert!(u_head > 1.35, "unhurt fell: {u_head}");
        assert!((u_left - u_right).abs() < 0.15, "unhurt stance asymmetric: L={u_left:.3}s R={u_right:.3}s");
        assert!(h_head > 1.25, "hurt thigh fell: {h_head}");
        assert!(h_left < h_right * 0.85, "expected hurt leg stance ({h_left:.3}s) >=15% shorter than good leg ({h_right:.3}s)");
        assert!(h_speed < u_speed * 0.9, "expected hurt speed ({h_speed:.3}) < unhurt ({u_speed:.3})");
    }

    #[cfg(windows)]
    #[test]
    fn shot_calf_limps_with_shorter_stance_and_trunk_lean() {
        use glengine_render::Material;
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            let floor = ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            let floor_body = ctx.objects.get(floor).unwrap().body.unwrap();
            let h = spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
            let dt = 1.0 / 60.0;
            for _ in 0..30 {
                ctx.time += dt;
                ctx.step_physics(dt);
            }
            // shoot diagonally through the fleshy part of the left calf only (missing tibia and right leg)
            let from = Vec3::new(0.35, 0.34, -0.30);
            let to = Vec3::new(0.09, 0.34, -0.042);
            ctx.fire(&crate::R9MM, from, to - from, 1.0);
            for _ in 0..45 {
                ctx.time += dt;
                ctx.step_physics(dt);
            }
            assert!(ctx.humans[h].legs[0], "calf flesh shot shouldn't break tibia: {:?}", ctx.humans[h].injury_report());
            let feet = [6, 12].map(|p| ctx.objects.get(ctx.humans[h].parts[p]).unwrap().body.unwrap());
            let pelvis = ctx.objects.get(ctx.humans[h].parts[0]).unwrap().body.unwrap();
            let chest = ctx.objects.get(ctx.humans[h].parts[2]).unwrap().body.unwrap();
            ctx.humans[h].walk(Some(Vec3::Z * 1.3));
            let start_z = ctx.world.body(pelvis).unwrap().position.z;
            let (mut left_time, mut right_time, mut lean_on_left, mut n_left, mut lean_on_right, mut n_right) = (0.0, 0.0, 0.0, 0, 0.0, 0);
            for _ in 0..720 {
                ctx.time += dt;
                ctx.step_physics(dt);
                let [left_down, right_down] = feet_on_ground(ctx, floor_body, feet);
                if left_down { left_time += dt; }
                if right_down { right_time += dt; }
                let b = ctx.world.body(chest).unwrap();
                let up = b.rotation * Vec3::Y;
                let right = (b.rotation * Vec3::Z).cross(Vec3::Y).normalize_or(Vec3::NEG_X);
                let roll_right = up.dot(right);
                if left_down && !right_down {
                    lean_on_left += roll_right;
                    n_left += 1;
                } else if right_down && !left_down {
                    lean_on_right += roll_right;
                    n_right += 1;
                }
            }
            let z = ctx.world.body(pelvis).unwrap().position.z - start_z;
            let avg_left = lean_on_left / n_left.max(1) as f32;
            let avg_right = lean_on_right / n_right.max(1) as f32;
            assert!(z > 4.0, "only walked {z:.2}m");
            assert!(left_time < right_time * 0.85, "expected hurt leg stance ({left_time:.3}s) >=15% shorter than good ({right_time:.3}s)");
            assert!(avg_left > avg_right + 0.04, "trunk didn't lean over good right leg during hurt left stance: L={avg_left:.3} R={avg_right:.3}");
        });
    }

    #[cfg(windows)]
    #[test]
    fn cut_front_thigh_buckles_knee_when_weighted() {
        use glengine_render::Material;
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            let floor = ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            let floor_body = ctx.objects.get(floor).unwrap().body.unwrap();
            let h = spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
            let dt = 1.0 / 60.0;
            for _ in 0..30 {
                ctx.time += dt;
                ctx.step_physics(dt);
            }
            // cut completely through the front of the left thigh (quadriceps)
            ctx.humans[h].damage_muscle(4, 1.0, 0.0, Harm::Cut, ctx.time);
            let skin = ctx.humans[h].skin_of(4);
            ctx.humans[h].injure(skin, Harm::Cut, ctx.time);
            for _ in 0..45 {
                ctx.time += dt;
                ctx.step_physics(dt);
            }
            let feet = [6, 12].map(|p| ctx.objects.get(ctx.humans[h].parts[p]).unwrap().body.unwrap());
            let left_thigh = ctx.objects.get(ctx.humans[h].parts[4]).unwrap().body.unwrap();
            let left_shin = ctx.objects.get(ctx.humans[h].parts[5]).unwrap().body.unwrap();
            ctx.humans[h].walk(Some(Vec3::Z * 1.3));
            let mut max_stance_knee = 0.0f32;
            for _ in 0..300 {
                ctx.time += dt;
                ctx.step_physics(dt);
                let [left_down, right_down] = feet_on_ground(ctx, floor_body, feet);
                if left_down && !right_down {
                    let t = ctx.world.body(left_thigh).unwrap().rotation;
                    let s = ctx.world.body(left_shin).unwrap().rotation;
                    let local_y = t.inverse() * (s * Vec3::Y);
                    max_stance_knee = max_stance_knee.max(local_y.z.atan2(local_y.y));
                }
            }
            assert!(max_stance_knee > 0.35, "left knee didn't buckle under weight: {max_stance_knee:.3} rad");
        });
    }

    #[cfg(windows)]
    #[test]
    fn broken_shin_falls_instead_of_walking() {
        use glengine_render::Material;
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            let h = spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
            let dt = 1.0 / 60.0;
            for _ in 0..30 {
                ctx.time += dt;
                ctx.step_physics(dt);
            }
            let pelvis = ctx.objects.get(ctx.humans[h].parts[0]).unwrap().body.unwrap();
            let head = ctx.objects.get(ctx.humans[h].parts[3]).unwrap().body.unwrap();
            let start_z = ctx.world.body(pelvis).unwrap().position.z;
            flesh::break_at(ctx, h, 5, Vec3::new(0.09, 0.3, 0.02), Vec3::NEG_Z, 1.2);
            assert!(!ctx.humans[h].legs[0], "tibia break should disable left leg");
            ctx.humans[h].walk(Some(Vec3::Z * 1.3));
            for _ in 0..180 {
                ctx.time += dt;
                ctx.step_physics(dt);
            }
            let head_y = ctx.world.body(head).unwrap().position.y;
            let gone = ctx.world.body(pelvis).unwrap().position.z - start_z;
            assert!(head_y < 0.9 && gone < 1.0, "expected fall on broken shin, got head_y={head_y:.3}m gone={gone:.3}m");
        });
    }

    #[cfg(windows)]
    #[test]
    fn wounded_leg_shortens_steps_and_drops_top_speed() {
        use glengine_render::Material;
        let run_trial = |wounded: bool| -> (f32, f32) {
            let mut res = (0.0, 0.0);
            crate::context::tests::with_test_context(|ctx| {
                ctx.clear();
                let floor = ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
                let floor_body = ctx.objects.get(floor).unwrap().body.unwrap();
                let h = spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
                let dt = 1.0 / 60.0;
                for _ in 0..30 {
                    ctx.time += dt;
                    ctx.step_physics(dt);
                }
                if wounded {
                    ctx.humans[h].damage_muscle(5, 0.0, 0.6, Harm::Cut, ctx.time);
                    let skin = ctx.humans[h].skin_of(5);
                    ctx.humans[h].injure(skin, Harm::Cut, ctx.time);
                    for _ in 0..45 {
                        ctx.time += dt;
                        ctx.step_physics(dt);
                    }
                }
                let feet = [6, 12].map(|p| ctx.objects.get(ctx.humans[h].parts[p]).unwrap().body.unwrap());
                let pelvis = ctx.objects.get(ctx.humans[h].parts[0]).unwrap().body.unwrap();
                ctx.humans[h].walk(Some(Vec3::Z * 5.0));
                let start_z = ctx.world.body(pelvis).unwrap().position.z;
                let (mut steps, mut was) = (0usize, [true; 2]);
                for _ in 0..360 {
                    ctx.time += dt;
                    ctx.step_physics(dt);
                    let down = feet_on_ground(ctx, floor_body, feet);
                    for i in 0..2 {
                        if down[i] && !was[i] { steps += 1; }
                    }
                    was = down;
                }
                let gone = ctx.world.body(pelvis).unwrap().position.z - start_z;
                res = (gone / 6.0, gone / steps.max(1) as f32);
            });
            res
        };
        let (u_speed, u_step) = run_trial(false);
        let (w_speed, w_step) = run_trial(true);
        assert!(w_speed < u_speed * 0.65, "top speed didn't drop enough: {w_speed:.2} vs {u_speed:.2}");
        assert!(w_step < u_step * 0.85, "step length didn't shorten enough: {w_step:.2} vs {u_step:.2}");
    }

    /// A person on a plane, stepped for `seconds` at a time.
    #[cfg(windows)]
    fn on_a_plane(then: impl FnOnce(&mut Context, usize, &dyn Fn(&mut Context, f32))) {
        on_a_plane_as(Build::MAN, 1.75, 75.0, then);
    }

    /// Someone of `build`, `height` tall and `mass` heavy, on a plane, stepped for `seconds` at a time.
    #[cfg(windows)]
    fn on_a_plane_as(build: Build, height: f32, mass: f32, then: impl FnOnce(&mut Context, usize, &dyn Fn(&mut Context, f32))) {
        use glengine_render::Material;
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            let h = spawn_built(ctx, Vec3::ZERO, 0.0, height, mass, build);
            let run = |ctx: &mut Context, seconds: f32| {
                for _ in 0..(seconds * 60.0) as usize {
                    ctx.time += 1.0 / 60.0;
                    ctx.step_physics(1.0 / 60.0);
                }
            };
            run(ctx, 1.0);
            then(ctx, h, &run);
        });
    }

    #[cfg(windows)]
    fn part_bodies(ctx: &Context, h: usize) -> Vec<BodyHandle> {
        ctx.humans[h].parts.iter().filter_map(|&p| ctx.objects.get(p)?.body).collect()
    }

    /// The fastest any part goes or turns over `seconds`, m/s and rad/s.
    #[cfg(windows)]
    fn liveliest(ctx: &mut Context, h: usize, seconds: f32) -> (f32, f32) {
        let bodies = part_bodies(ctx, h);
        let (mut speed, mut spin) = (0.0f32, 0.0f32);
        for _ in 0..(seconds * 60.0) as usize {
            ctx.time += 1.0 / 60.0;
            ctx.step_physics(1.0 / 60.0);
            for body in bodies.iter().filter_map(|&b| ctx.world.body(b)) {
                speed = speed.max(body.linear_velocity.length());
                spin = spin.max(body.angular_velocity.length());
            }
        }
        (speed, spin)
    }

    #[cfg(windows)]
    #[test]
    fn left_alone_they_stand_quite_still() {
        on_a_plane(|ctx, h, run| {
            run(ctx, 3.0);
            let head = part_bodies(ctx, h)[3];
            let at = ctx.world.body(head).unwrap().position;
            let (speed, spin) = liveliest(ctx, h, 6.0);
            assert!(speed < 0.02 && spin < 0.05, "a part moved at {speed:.3} m/s, turned at {spin:.3} rad/s");
            let moved = ctx.world.body(head).unwrap().position - at;
            assert!(moved.length() < 0.005, "the head wandered {moved}");
        });
    }

    /// A woman stands as still, with her knees and feet together and her arms close to her sides.
    #[cfg(windows)]
    #[test]
    fn left_alone_a_woman_stands_still_with_her_feet_together() {
        let height = 1.63;
        on_a_plane_as(Build::WOMAN, height, Build::WOMAN.mass(height), |ctx, h, run| {
            run(ctx, 3.0);
            let bodies = part_bodies(ctx, h);
            let at = |ctx: &Context, segment: usize| ctx.world.body(bodies[segment]).unwrap().position;
            let head = at(ctx, 3);
            let (speed, spin) = liveliest(ctx, h, 6.0);
            assert!(speed < 0.02 && spin < 0.05, "a part moved at {speed:.3} m/s, turned at {spin:.3} rad/s");
            let moved = at(ctx, 3) - head;
            assert!(moved.length() < 0.005, "the head wandered {moved}");
            // at a man's height her feet are as close as she was made with them, where his are 18 cm apart, and her hands
            // hang under 50 cm apart, where his hang 54 cm apart
            let size = height / 1.75;
            let feet = (at(ctx, 6) - at(ctx, 12)).length() / size;
            assert!(feet < 0.12, "her feet are {:.0} mm apart", feet * 1e3);
            let hands = (at(ctx, 9) - at(ctx, 15)).length() / size;
            assert!(hands < 0.5, "her hands are {:.0} mm apart", hands * 1e3);
        });
    }

    /// Bowled over with nothing much the matter, they're back on their feet in a few seconds, and sooner if they're hardy.
    #[cfg(windows)]
    #[test]
    fn someone_bowled_over_gets_up_again() {
        for hardy in [1.0, 2.0] {
            crate::context::tests::with_test_context(|ctx| {
                ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
                let h = spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
                ctx.humans[h].hardy = hardy;
                let step = |ctx: &mut Context, steps: usize| (0..steps).for_each(|_| ctx.step_physics(1.0 / 60.0));
                step(ctx, 30);
                // the feet taken from under them and the trunk thrown over
                for (segment, push) in [(2, Vec3::Z * 4.0), (3, Vec3::Z * 4.0), (6, Vec3::NEG_Z * 5.0), (12, Vec3::NEG_Z * 5.0), (5, Vec3::NEG_Z * 4.0), (11, Vec3::NEG_Z * 4.0)] {
                    let body = ctx.objects.get(ctx.humans[h].parts[segment]).unwrap().body.unwrap();
                    ctx.world.body_mut(body).unwrap().linear_velocity += push;
                }
                step(ctx, 80);
                let head = |ctx: &Context| part(ctx, h, 3).unwrap().1.position.y;
                assert!(head(ctx) < 0.8, "they never went down: head at {:.2} m", head(ctx));
                step(ctx, if hardy > 1.0 { 200 } else { 480 });
                assert!(head(ctx) > 1.35, "hardy {hardy}: still down, head at {:.2} m, {:?}, conscious {}, pain {:.2}", head(ctx), ctx.humans[h].mind.stance, ctx.humans[h].vitals.conscious, ctx.humans[h].mind.pain);
            });
        }
    }

    /// Shoved sideways, someone steps out to catch themselves and stays up: a woman, whose feet are together and who has
    /// less to stand on that way, from shoves a man takes at his ankles and hips, and a man from a harder one. Left
    /// standing with their feet wide apart they don't come quite still: their hips keep drawing the legs back to how
    /// they stand, and the foot that stepped out creeps.
    #[cfg(windows)]
    #[test]
    fn shoved_sideways_they_step_out_and_stay_up() {
        let woman = (Build::WOMAN, 1.63, Build::WOMAN.mass(1.63));
        for ((build, height, mass), push, still) in [(woman, 0.6, true), (woman, -0.8, false), ((Build::MAN, 1.75, 75.0), -1.3, false)] {
            on_a_plane_as(build, height, mass, |ctx, h, run| {
                run(ctx, 2.0);
                let bodies = part_bodies(ctx, h);
                let head = |ctx: &Context| ctx.world.body(bodies[3]).unwrap().position;
                for &b in &bodies[0..4] {
                    ctx.world.body_mut(b).unwrap().linear_velocity += Vec3::X * push;
                }
                let mut lowest = f32::MAX;
                for _ in 0..240 {
                    run(ctx, 1.0 / 60.0);
                    lowest = lowest.min(head(ctx).y);
                }
                assert!(lowest > 0.85 * height, "{:?} shoved at {push} m/s: head down to {lowest:.2} m", build.sex);
                let (speed, spin) = liveliest(ctx, h, 2.0);
                assert!(!still || (speed < 0.03 && spin < 0.08), "{:?} shoved at {push} m/s: still moving at {speed:.3} m/s, {spin:.3} rad/s", build.sex);
            });
        }
    }

    #[cfg(windows)]
    #[test]
    fn shoved_they_sway_and_come_back_to_rest() {
        on_a_plane(|ctx, h, run| {
            run(ctx, 2.0);
            let bodies = part_bodies(ctx, h);
            let head = |ctx: &Context| ctx.world.body(bodies[3]).unwrap().position;
            let feet = [6, 12].map(|f| ctx.world.body(bodies[f]).unwrap().position);
            let start = head(ctx);
            for &b in &bodies[0..4] {
                ctx.world.body_mut(b).unwrap().linear_velocity += Vec3::Z * 0.8;
            }
            let mut furthest = 0.0f32;
            for _ in 0..240 {
                run(ctx, 1.0 / 60.0);
                furthest = furthest.max(head(ctx).z - start.z);
            }
            // the head goes a few centimeters with the push and the ankles bring it back
            assert!((0.03..0.2).contains(&furthest), "the head went {furthest} m");
            for (f, was) in [6, 12].into_iter().zip(feet) {
                let moved = ctx.world.body(bodies[f]).unwrap().position - was;
                assert!(moved.length() < 0.02, "a foot moved {moved}");
            }
            let (speed, spin) = liveliest(ctx, h, 2.0);
            assert!((head(ctx) - start).length() < 0.03, "ended {} from where they stood", head(ctx) - start);
            assert!(speed < 0.03 && spin < 0.08, "still moving at {speed:.3} m/s, {spin:.3} rad/s");
        });
    }

    #[cfg(windows)]
    #[test]
    fn knocked_out_they_drop_and_lie_still() {
        on_a_plane(|ctx, h, run| {
            ctx.humans[h].vitals.knock_out(60.0);
            run(ctx, 4.0);
            let bodies = part_bodies(ctx, h);
            assert!(ctx.world.body(bodies[3]).unwrap().position.y < 0.3, "still up");
            let awake = bodies.iter().filter(|&&b| !ctx.world.body(b).unwrap().is_sleeping()).count();
            assert_eq!(awake, 0, "{awake} parts still moving after four seconds on the ground");
        });
    }

    #[cfg(windows)]
    #[test]
    fn down_and_awake_they_do_not_twitch() {
        on_a_plane(|ctx, h, run| {
            ctx.humans[h].mind.stance = Stance::Down;
            ctx.humans[h].mind.pain = 0.9;
            run(ctx, 4.0);
            let bodies = part_bodies(ctx, h);
            // a part that keeps changing the way it turns is shaking, however slowly it goes
            let mut last = vec![Vec3::ZERO; bodies.len()];
            let mut flips = 0;
            for _ in 0..180 {
                run(ctx, 1.0 / 60.0);
                for (was, body) in last.iter_mut().zip(bodies.iter().filter_map(|&b| ctx.world.body(b))) {
                    if body.angular_velocity.dot(*was) < 0.0 && body.angular_velocity.length() > 0.02 {
                        flips += 1;
                    }
                    *was = body.angular_velocity;
                }
            }
            assert!(flips < 3 * bodies.len(), "parts changed the way they turned {flips} times in three seconds");
        });
    }

    /// Hurt and awake on the ground, they lie at rest for most of the time once they've curled up, and are still curled up.
    #[cfg(windows)]
    #[test]
    fn hurt_on_the_ground_they_come_to_rest() {
        on_a_plane(|ctx, h, run| {
            ctx.humans[h].mind.stance = Stance::Down;
            ctx.humans[h].mind.pain = 2.0;
            run(ctx, 8.0);
            let bodies = part_bodies(ctx, h);
            let mut woken = 0;
            for _ in 0..20 * 60 {
                run(ctx, 1.0 / 60.0);
                woken += bodies.iter().any(|&b| !ctx.world.body(b).unwrap().is_sleeping()) as usize;
            }
            assert!(ctx.humans[h].mind.stance == Stance::Down && ctx.humans[h].vitals.conscious);
            assert!(woken < 20 * 60 / 2, "being solved for {woken} steps of {}", 20 * 60);
        });
    }

    #[test]
    fn nothing_of_theirs_presses_on_anything_else_of_theirs_standing() {
        for build in [Build::MAN, Build::WOMAN] {
            let (mut world, bodies, _) = standing_built(build);
            world.gravity = Vec3::ZERO;
            for _ in 0..10 {
                world.step(1.0 / 60.0);
                let own = |b| bodies.contains(&b);
                let pressing = world.contact_events().iter().filter(|e| own(e.a) && own(e.b)).map(|e| e.impulse * 60.0).fold(0.0, f32::max);
                assert!(pressing < 1.0, "two parts of {build:?} push each other apart with {pressing:.0} N in the pose they were made in");
            }
        }
    }

    /// Cut through at thirteen heights, a person's slabs go on with the speeds their parts had and fall where
    /// they stand: nothing throws them apart.
    #[cfg(windows)]
    #[test]
    fn a_body_cut_into_slabs_falls_apart_where_it_stands() {
        crate::context::tests::with_test_context(|ctx| {
            ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            let h = spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
            let dt = 1.0 / 60.0;
            for _ in 0..30 {
                ctx.time += dt;
                ctx.step_physics(dt);
            }
            for k in 0..13 {
                let y = 0.3 + 1.35 * k as f32 / 12.0;
                let across = Vec3::Z * 0.4;
                let (a, b) = (Vec3::new(0.6, y, 0.0), Vec3::new(-0.6, y - 0.01, 0.0));
                for step in 0..5 {
                    let point = |i: usize| a.lerp(b, i as f32 / 5.0);
                    if !ctx.slash([point(step) - across, point(step) + across], [point(step + 1) - across, point(step + 1) + across], 400.0) {
                        break;
                    }
                }
            }
            let slabs = |ctx: &Context| -> Vec<(Vec3, Vec3)> {
                ctx.humans[h].parts.iter().filter_map(|&p| ctx.world.body(ctx.objects.get(p)?.body?)).map(|b| (b.position, b.linear_velocity)).collect()
            };
            let before = slabs(ctx);
            let fastest = |slabs: &[(Vec3, Vec3)]| slabs.iter().map(|s| s.1.length()).fold(0.0, f32::max);
            let mut top = fastest(&before);
            for _ in 0..90 {
                ctx.time += dt;
                ctx.step_physics(dt);
                top = top.max(fastest(&slabs(ctx)));
            }
            let after = slabs(ctx);
            let middle = before.iter().map(|s| s.0).sum::<Vec3>() / before.len() as f32;
            let spread = after.iter().map(|s| Vec3::new(s.0.x - middle.x, 0.0, s.0.z - middle.z).length()).fold(0.0, f32::max);
            // a person cut through thirteen times is sixty pieces or so, and a drop from head height is 6 m/s at most
            assert!(before.len() > 30);
            assert!(fastest(&before) < 5.0, "{:.1} m/s the moment they're cut", fastest(&before));
            assert!(top < 8.0, "{top:.1} m/s on the way down");
            assert!(spread < 3.5, "{spread:.1} m from where they stood");
        });
    }
}
