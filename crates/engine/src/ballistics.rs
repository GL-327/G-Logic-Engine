//! Rounds, guns, and what a bullet does to whatever it meets: how far in it gets, what it looks like
//! afterwards, whether it glances off or comes out the other side, and a record of every shot from the
//! muzzle to where it stopped.
//!
//! Round and gun figures are the usual catalogue ones, written down from general knowledge rather than
//! looked up, and the materials' strengths are estimates set so common rounds go about as deep as
//! they're generally said to.

use crate::racks;
use crate::context::{longest_axis, Context, Failure, Grain, Object, ObjectId};
use crate::flesh;
use crate::folk::AlarmKind;
use crate::gore::Mark;
use crate::gut;
use crate::holes::Hole;
use crate::sound::SoundKind;
use glam::{Quat, Vec3};
use glengine_physics::{BodyHandle, JointDesc, RayHit, Rng, Shape};
use glengine_render::{Material, Surface, Tissue};
use std::f32::consts::{PI, TAU};

/// A cartridge, or a shotgun shell.
#[derive(Debug)]
pub struct Round {
    pub name: &'static str,
    /// Bullet (or pellet) diameter, m, and mass, kg.
    pub caliber: f32,
    pub mass: f32,
    /// From an ordinary barrel, m/s.
    pub speed: f32,
    /// How many times as long as it's wide.
    pub length: f32,
    /// Drag coefficient in flight.
    pub drag: f32,
    /// Pressure, Pa, it takes before it starts to spread: soft lead least, a steel core most.
    pub hardness: f32,
    /// How far a long round goes point first before it yaws, m. None stays nose or ball first.
    pub yaw_depth: Option<f32>,
    /// What comes off once this round is side-on, if anything.
    pub breakup: Option<Breakup>,
    /// Soft lead flattens instead of fragmenting when it meets bone.
    pub flatten_on_bone: bool,
    /// How many pellets one shell throws, and how wide they spread, radians.
    pub pellets: usize,
    pub spread: f32,
    /// The case left behind: diameter and length, m, and what it's made of. None for a musket.
    pub case: Option<(f32, f32, CaseMetal)>,
    /// Momentum of the powder gas, as a share of the bullet's, which adds to the kick.
    pub gas: f32,
    /// A nail: goes in point first and stays, and pins what it went through to what it stopped in (see `Context::pin`).
    pub pins: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Breakup {
    /// Minimum speed for the jacket or cannelure to let go, m/s.
    pub speed: f32,
    /// Share of the round's mass carried by the front fragments.
    pub front_mass: f32,
    /// Maximum number of front fragments.
    pub count: usize,
    /// How far a fragment can travel from the main track, m.
    pub range: f32,
    /// Half-angle of the fragment cone, radians.
    pub spread: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaseMetal {
    Brass,
    Steel,
    /// A shotgun shell's red plastic over a brass head.
    Plastic,
}

const JACKETED: f32 = 4.0e8;
const LEAD: f32 = 1.2e8;

#[allow(clippy::too_many_arguments)]
const fn rifle(name: &'static str, caliber: f32, grams: f32, speed: f32, length: f32, hardness: f32, yaw_depth: Option<f32>, breakup: Option<Breakup>, flatten_on_bone: bool, case: (f32, f32, CaseMetal), gas: f32) -> Round {
    Round { name, caliber, mass: grams * 0.001, speed, length, drag: 0.3, hardness, yaw_depth, breakup, flatten_on_bone, pellets: 1, spread: 0.0, case: Some(case), gas, pins: false }
}

pub static R22LR: Round = rifle(".22 LR", 0.0057, 2.6, 330.0, 2.0, LEAD, None, None, true, (0.0057, 0.0155, CaseMetal::Brass), 0.2);
pub static R9MM: Round = rifle("9x19 mm", 0.00902, 8.0, 360.0, 1.6, JACKETED, None, None, false, (0.0098, 0.0192, CaseMetal::Brass), 0.25);
pub static R45ACP: Round = rifle(".45 ACP", 0.0115, 14.9, 260.0, 1.5, JACKETED, None, None, false, (0.012, 0.0228, CaseMetal::Brass), 0.2);
// From Fackler's gelatin wound profiles: 5.56 mm ball yaws from about 12 cm and breaks at its cannelure once side-on
// if it struck faster than about 820 m/s; 7.62x39 mm yaws from about 26 cm and stays whole; 7.62x51 mm yaws from
// about 16 cm. Estimates: the 7.62x51 breakup speed, the .50's yaw depth, and every front-mass share, fragment
// count, range and cone angle.
pub static R556: Round = rifle("5.56x45 mm", 0.0057, 4.0, 940.0, 3.3, JACKETED, Some(0.12), Some(Breakup { speed: 820.0, front_mass: 0.35, count: 10, range: 0.06, spread: 0.75 }), false, (0.0095, 0.0447, CaseMetal::Brass), 0.6);
pub static R762X39: Round = rifle("7.62x39 mm", 0.0079, 7.9, 715.0, 3.3, 9.0e8, Some(0.26), None, false, (0.0112, 0.0387, CaseMetal::Steel), 0.4);
pub static R762X51: Round = rifle("7.62x51 mm", 0.0078, 9.5, 850.0, 3.7, JACKETED, Some(0.16), Some(Breakup { speed: 760.0, front_mass: 0.30, count: 8, range: 0.06, spread: 0.65 }), false, (0.0119, 0.0512, CaseMetal::Brass), 0.5);
pub static R50BMG: Round = rifle(".50 BMG", 0.013, 42.0, 890.0, 4.4, 3.0e9, Some(0.20), None, false, (0.0203, 0.0991, CaseMetal::Brass), 0.6);
/// A .44 Magnum from a 6 inch barrel: a 240 grain (15.6 g) bullet at 1,470 ft/s (450 m/s) from the maker's figures, taken
/// a little under for a catalogue speed, in a case 1.285 inches long.
pub static R44MAG: Round = rifle(".44 Magnum", 0.01092, 15.6, 440.0, 1.5, JACKETED, None, None, false, (0.0122, 0.0325, CaseMetal::Brass), 0.3);
pub static BUCKSHOT: Round = Round {
    name: "12 gauge 00 buckshot",
    caliber: 0.0084,
    mass: 0.0035,
    speed: 400.0,
    length: 1.0,
    drag: 0.8,
    hardness: LEAD,
    yaw_depth: None,
    breakup: None,
    flatten_on_bone: true,
    pellets: 9,
    spread: 0.018,
    case: Some((0.0203, 0.07, CaseMetal::Plastic)),
    gas: 0.25,
    pins: false,
};
/// The same shell out of 30 cm of barrel with no choke: a little slower, and the pellets spread twice as wide (about 40 cm
/// at 10 m).
pub static BUCKSHOT_SAWN: Round = Round { name: "12 gauge 00 buckshot, sawn-off", speed: 380.0, spread: 0.04, ..BUCKSHOT };
pub static SLUG: Round = Round { name: "12 gauge slug", caliber: 0.0185, mass: 0.028, speed: 475.0, length: 1.2, drag: 0.6, pellets: 1, spread: 0.0, ..BUCKSHOT };
/// A piece of a burst steel casing. Estimates: a gram and a half, a lump about 7 mm across, tumbling, so it has
/// a blunt body's drag.
pub static FRAGMENT: Round = Round {
    name: "casing fragment",
    caliber: 0.007,
    mass: 0.0015,
    speed: 1800.0,
    length: 1.0,
    drag: 1.0,
    hardness: 9.0e8,
    yaw_depth: None,
    breakup: None,
    flatten_on_bone: false,
    pellets: 1,
    spread: 0.0,
    case: None,
    gas: 0.0,
    pins: false,
};
/// A 90 mm by 3.1 mm steel nail from a framing nailer: 90 mm * pi/4 * (3.1 mm)^2 * 7850 kg/m^3 is 5.3 g; 100 m/s is the
/// speed asked for (a pneumatic nailer's piston drives it a few cm in about a millisecond, which a 70 J piston gives this).
/// The gas share stands for the piston's recoil, an estimate.
pub static NAIL: Round = Round {
    name: "90 mm nail",
    caliber: 0.0031,
    mass: 0.0053,
    speed: 100.0,
    length: 29.0,
    drag: 0.8,
    hardness: 1.0e9,
    yaw_depth: None,
    breakup: None,
    flatten_on_bone: false,
    pellets: 1,
    spread: 0.0,
    case: None,
    gas: 3.0,
    pins: true,
};
/// A crossbow bolt: 16 in (0.4 m) of 8.5 mm carbon or aluminium shaft with a steel field point, 400 grain (26 g), at 350 ft/s
/// (107 m/s) out of a 150 lb hunting crossbow. It pins as a nail does (see `Context::pin`) and stays where it stops.
pub static BOLT: Round = Round {
    name: "crossbow bolt",
    caliber: 0.0085,
    mass: 0.026,
    speed: 107.0,
    length: 47.0,
    drag: 0.5,
    hardness: 1.0e9,
    yaw_depth: None,
    breakup: None,
    flatten_on_bone: false,
    pellets: 1,
    spread: 0.0,
    case: None,
    gas: 0.0,
    pins: true,
};
pub static MUSKET_BALL: Round = Round {
    name: ".75 musket ball",
    caliber: 0.0175,
    mass: 0.032,
    speed: 320.0,
    length: 1.0,
    drag: 0.8,
    hardness: LEAD,
    yaw_depth: None,
    breakup: None,
    flatten_on_bone: true,
    pellets: 1,
    spread: 0.012,
    case: None,
    gas: 0.5,
    pins: false,
};

/// What the trigger does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// One shot a pull.
    Semi,
    /// This many rounds a minute while it's held.
    Auto(f32),
    /// Worked by hand between shots, taking this many seconds.
    Manual(f32),
    /// This many rounds a minute once its barrels are up to speed, which takes this many seconds from the first pull of the
    /// trigger: a rotary gun.
    Spooled(f32, f32),
    /// Not fired at all: worked with the mouse by `tools`.
    Tool(crate::tools::ToolKind),
}

#[derive(Debug)]
pub struct Gun {
    pub name: &'static str,
    pub round: &'static Round,
    /// Loaded, kg.
    pub mass: f32,
    /// Overall, m, and how far the grip is from the muzzle.
    pub length: f32,
    pub grip_to_muzzle: f32,
    pub action: Action,
    pub magazine: usize,
    /// Share of the round's catalogue speed this barrel gets out of it.
    pub barrel: f32,
    /// How far a shot strays from where it's pointed, radians.
    pub stray: f32,
    /// Held to the shoulder rather than in the hands alone.
    pub stocked: bool,
}

pub static GUNS: [Gun; 15] = [
    Gun { name: ".22 rifle", round: &R22LR, mass: 2.4, length: 1.0, grip_to_muzzle: 0.68, action: Action::Semi, magazine: 10, barrel: 1.05, stray: 0.0006, stocked: true },
    Gun { name: "9 mm pistol", round: &R9MM, mass: 0.95, length: 0.2, grip_to_muzzle: 0.14, action: Action::Semi, magazine: 17, barrel: 1.0, stray: 0.002, stocked: false },
    Gun { name: ".45 pistol", round: &R45ACP, mass: 1.3, length: 0.22, grip_to_muzzle: 0.15, action: Action::Semi, magazine: 7, barrel: 1.0, stray: 0.002, stocked: false },
    Gun { name: "9 mm submachine gun", round: &R9MM, mass: 3.1, length: 0.68, grip_to_muzzle: 0.32, action: Action::Auto(800.0), magazine: 30, barrel: 1.1, stray: 0.0015, stocked: true },
    Gun { name: "5.56 rifle", round: &R556, mass: 3.6, length: 0.99, grip_to_muzzle: 0.6, action: Action::Auto(800.0), magazine: 30, barrel: 1.0, stray: 0.0006, stocked: true },
    Gun { name: "7.62x39 rifle", round: &R762X39, mass: 4.3, length: 0.88, grip_to_muzzle: 0.56, action: Action::Auto(600.0), magazine: 30, barrel: 1.0, stray: 0.001, stocked: true },
    Gun { name: "7.62x51 bolt rifle", round: &R762X51, mass: 5.4, length: 1.12, grip_to_muzzle: 0.72, action: Action::Manual(1.1), magazine: 5, barrel: 1.0, stray: 0.0002, stocked: true },
    Gun { name: "pump shotgun, buckshot", round: &BUCKSHOT, mass: 3.6, length: 1.0, grip_to_muzzle: 0.66, action: Action::Manual(0.7), magazine: 7, barrel: 1.0, stray: 0.001, stocked: true },
    Gun { name: "pump shotgun, slugs", round: &SLUG, mass: 3.6, length: 1.0, grip_to_muzzle: 0.66, action: Action::Manual(0.7), magazine: 7, barrel: 1.0, stray: 0.0015, stocked: true },
    Gun { name: ".50 anti-materiel rifle", round: &R50BMG, mass: 14.0, length: 1.45, grip_to_muzzle: 0.95, action: Action::Semi, magazine: 10, barrel: 1.0, stray: 0.0003, stocked: true },
    Gun { name: "flintlock musket", round: &MUSKET_BALL, mass: 4.6, length: 1.5, grip_to_muzzle: 1.1, action: Action::Manual(18.0), magazine: 1, barrel: 1.0, stray: 0.006, stocked: true },
    // a framing nailer weighs 3.4 to 4 kg and cycles at about 7 nails a second when its trigger is held against the nose
    Gun { name: ".44 revolver", round: &R44MAG, mass: 1.45, length: 0.32, grip_to_muzzle: 0.25, action: Action::Semi, magazine: 6, barrel: 1.0, stray: 0.0015, stocked: false },
    // 12 gauge, two barrels side by side cut to 30 cm and the stock to a grip, 2.3 kg
    Gun { name: "sawn-off shotgun", round: &BUCKSHOT_SAWN, mass: 2.3, length: 0.5, grip_to_muzzle: 0.4, action: Action::Semi, magazine: 2, barrel: 0.95, stray: 0.004, stocked: false },
    Gun { name: "crossbow", round: &BOLT, mass: 3.4, length: 0.8, grip_to_muzzle: 0.55, action: Action::Manual(5.0), magazine: 1, barrel: 1.0, stray: 0.001, stocked: true },
    Gun { name: "nail gun", round: &NAIL, mass: 3.5, length: 0.34, grip_to_muzzle: 0.27, action: Action::Auto(420.0), magazine: 60, barrel: 1.0, stray: 0.004, stocked: false },
];

impl Gun {
    /// What one shot kicks back with, N·s: the bullets' momentum and the gas's.
    pub fn kick(&self) -> f32 {
        self.round.mass * self.round.pellets as f32 * self.round.speed * self.barrel * (1.0 + self.round.gas)
    }
}

/// What something is made of, as far as a bullet's concerned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Substance {
    Brick,
    Stone,
    Concrete,
    Plaster,
    Wood,
    Steel,
    Iron,
    Aluminium,
    Glass,
    Plastic,
    Rubber,
    /// Cushions, mattresses, carpet, cloth.
    Soft,
    Earth,
}

/// How a substance takes a bullet.
struct Resists {
    density: f32,
    /// Pressure it pushes back with even on something slow, Pa.
    strength: f32,
    /// Energy to crush a cubic meter of it out of the way, J.
    crush: f32,
    /// A bullet striking flatter than this, radians off the surface, skips off it.
    skips: f32,
}

impl Substance {
    fn resists(self) -> Resists {
        let r = |density, strength, crush, skips| Resists { density, strength, crush, skips };
        match self {
            Substance::Brick => r(1900.0, 1.2e8, 9.0e7, 0.22),
            Substance::Stone => r(2300.0, 1.8e8, 1.3e8, 0.28),
            Substance::Concrete => r(2400.0, 2.2e8, 1.5e8, 0.28),
            Substance::Plaster => r(700.0, 6.0e6, 8.0e6, 0.03),
            Substance::Wood => r(550.0, 3.0e7, 3.0e7, 0.08),
            Substance::Steel => r(7850.0, 1.4e9, 4.0e9, 0.35),
            Substance::Iron => r(7200.0, 1.7e9, 3.0e9, 0.35),
            Substance::Aluminium => r(2700.0, 6.0e8, 1.5e9, 0.3),
            Substance::Glass => r(2500.0, 2.0e8, 2.0e8, 0.12),
            Substance::Plastic => r(1050.0, 6.0e7, 1.0e8, 0.06),
            Substance::Rubber => r(1150.0, 1.5e7, 4.0e7, 0.05),
            Substance::Soft => r(120.0, 1.0e6, 5.0e6, 0.0),
            Substance::Earth => r(1600.0, 1.0e7, 1.0e7, 0.2),
        }
    }

    /// What an object's made of, going by how it looks, how it breaks and how heavy it is, unless it
    /// says (`Object::substance`).
    pub(crate) fn of(object: &Object, density: f32) -> Substance {
        if let Some(said) = object.substance {
            return said;
        }
        let wooden = object.destructible.is_some_and(|d| d.grain == Grain::Long);
        match object.material.surface {
            _ if object.destructible.is_some_and(|d| d.is_glass()) => Substance::Glass,
            _ if wooden => Substance::Wood,
            Surface::Wood => Substance::Wood,
            Surface::Glass => Substance::Glass,
            Surface::Metal if (1500.0..3500.0).contains(&density) => Substance::Aluminium,
            Surface::Metal => Substance::Steel,
            Surface::Brick => Substance::Brick,
            Surface::Stone | Surface::Slate | Surface::Broken if density < 1000.0 => Substance::Plaster,
            Surface::Stone | Surface::Slate | Surface::Broken => Substance::Stone,
            Surface::Cloth | Surface::Quilted => Substance::Soft,
            _ if density < 250.0 => Substance::Soft,
            _ if density < 900.0 => Substance::Wood,
            _ => Substance::Plastic,
        }
    }
}

/// One stretch of a shot's path: through something, or into it.
#[derive(Clone, Debug)]
pub struct Leg {
    pub through: Substance,
    /// The person hit, by index in `Context::humans`, if it was one.
    pub person: Option<usize>,
    pub object: Option<ObjectId>,
    /// Where it went in and, unless it stopped or glanced off, came out (world space, at the time).
    pub entry: Vec3,
    pub exit: Option<Vec3>,
    /// How far in it got, m, and how fast it was going before and after, m/s.
    pub depth: f32,
    pub speed_in: f32,
    pub speed_out: f32,
    pub glanced: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct ChannelPoint {
    /// In the person's standing template frame: `Context::on_body` says where it is now.
    pub rest: Vec3,
    pub tissue: Tissue,
    pub permanent: f32,
    pub temporary: f32,
    /// 0 point first, 1 side on.
    pub yaw: f32,
    /// The narrow wound neck at this point, m.
    pub neck: f32,
}

#[derive(Clone, Debug)]
pub struct ShotChannel {
    pub human: usize,
    pub segment: usize,
    pub tissue: Tissue,
    pub path: Vec<ChannelPoint>,
}

/// Everything a shot did, from the muzzle to where it ended up.
#[derive(Clone, Debug)]
pub struct ShotRecord {
    pub round: &'static str,
    pub fired: f32,
    pub muzzle: Vec3,
    pub legs: Vec<Leg>,
    /// Where it came to rest, once it has, and how much wider than it started (1 if it's still its own shape).
    pub rest: Option<Vec3>,
    pub spread: f32,
    /// Its wound channels through people, a stretch per tissue.
    pub channels: Vec<ShotChannel>,
}

impl ShotRecord {
    /// The shot in words, a line for each thing it met.
    pub fn report(&self) -> Vec<String> {
        let mut lines = vec![format!("{} fired at {:.1} s", self.round, self.fired)];
        for leg in &self.legs {
            let what = match leg.person {
                Some(p) => format!("person {p}"),
                None => format!("{:?}", leg.through).to_lowercase(),
            };
            lines.push(match leg.exit {
                _ if leg.glanced => format!("  glanced off {what}, {:.0} to {:.0} m/s", leg.speed_in, leg.speed_out),
                Some(_) => format!("  through {:.0} mm of {what}, {:.0} to {:.0} m/s", leg.depth * 1e3, leg.speed_in, leg.speed_out),
                None => format!("  stopped {:.0} mm into {what}, hit at {:.0} m/s", leg.depth * 1e3, leg.speed_in),
            });
        }
        if self.rest.is_some() {
            lines.push(format!("  ended up {:.1} times as wide as it started", self.spread));
        }
        lines
    }
}

/// A bullet in flight. It's moved every physics step instead of hitting instantly, so slow motion
/// shows it travel.
pub(crate) struct Bullet {
    pub round: &'static Round,
    pub position: Vec3,
    pub velocity: Vec3,
    mass: f32,
    /// How much wider it's become.
    spread: f32,
    /// Going sideways: 0 point first, 1 side on.
    yaw: f32,
    travelled: f32,
    record: usize,
    shooter: Option<usize>,
    /// What it's just come out of, so it doesn't hit it again on the way.
    left: Option<BodyHandle>,
    /// What a nail has just gone through, to be pinned to whatever it stops in.
    pinning: Option<BodyHandle>,
    /// How long it's stood waiting for somebody to be made for it to meet, s.
    waited: f32,
    /// It's glanced off something, and may be on its way back to whoever fired it.
    glanced: bool,
}

const RANGE: f32 = 2000.0;
/// How far a nail must be in what it stops in to hold anything, m: about a centimeter and a half, below which it
/// just bends or stands proud.
const NAIL_GRIP: f32 = 0.015;
/// Records kept of past shots.
const REMEMBERED: usize = 400;
/// The share of nose pressure that goes as speed squared (½ρv², a bit under for a pointed nose).
const NOSE: f32 = 0.5;
/// A push this much weaker than what it takes to shift something against its mortar is soaked up by it.
const SOAKED: f32 = 12.0;

/// How fast something of `mass` kg and `area` m² going `speed` comes out of `length` m of a
/// substance, or how far in it stops: Poncelet's equation, in which a target pushes back with its
/// strength plus a drag that goes as the square of the speed, so the speed's known exactly.
fn penetrate(target: &Resists, mass: f32, area: f32, speed: f32, length: f32) -> Result<f32, f32> {
    let drag = NOSE * target.density;
    let left = (speed * speed + target.strength / drag) * (-2.0 * drag * area * length / mass).exp() - target.strength / drag;
    if left > 25.0 {
        Ok(left.sqrt())
    } else {
        Err((mass / (2.0 * drag * area) * (1.0 + drag * speed * speed / target.strength).ln()).min(length))
    }
}

/// How near the middle of someone a round has to pass for it to be in reach of their arms held out, m.
const NEARLY_HIT: f32 = 0.8;

impl Bullet {
    fn area(&self) -> f32 {
        let wide = self.round.caliber * self.spread;
        let front = PI * 0.25 * wide * wide;
        let side = self.round.caliber * self.round.caliber * self.round.length;
        front + (side - front).max(0.0) * self.yaw
    }

    /// Spreads it against something that presses on it with `pressure` Pa, and breaks bits off it if
    /// that's far more than it can take. Pointed jacketed bullets also turn over once they're in.
    fn upset(&mut self, target: &Resists, speed: f32, length: f32) {
        // what's hard enough to stop one in a hand's width grips it too tightly to turn over in
        let deep = if target.strength < 1.0e8 { length.min(0.3) } else { 0.0 };
        self.deform(NOSE * target.density * speed * speed + target.strength, deep);
    }

    fn deform(&mut self, pressure: f32, deep: f32) {
        let over = pressure / self.round.hardness;
        self.spread = self.spread.max(1.0 + (0.45 * (over - 1.0)).clamp(0.0, 1.2));
        if over > 5.0 {
            self.mass = self.mass.min(self.round.mass * 0.65);
        }
        // a nail goes in straight: what's holding it keeps it so
        if self.round.length > 2.5 && !self.round.pins {
            self.yaw = self.yaw.max((deep / 0.15).min(1.0));
        }
    }
}

impl Context {
    /// The `case` kg of steel round `charge` kg of TNT bursting into fragments at `center`. They leave at the Gurney
    /// speed for a cylinder, √(2E)/√(M/C + ½) with √(2E) = 2440 m/s for TNT (a published figure). A casing breaks into
    /// thousands of pieces, too many to fly each, so everyone near takes as many as would come their way: the share of
    /// the sphere their body covers, drawn as a Poisson count, each flown from the burst at a random part of them so
    /// whatever's in between still stops it. A few more fly anywhere, to pit what's round about.
    pub fn burst_casing(&mut self, center: Vec3, charge: f32, case: f32) {
        // Estimates: a casing breaks into pieces of about FRAGMENT's mass; a person stood up covers 0.6 m². Each
        // wound is carved like a bullet's, at a tenth of a second or so, so past three a person the world would wait
        // seconds for what barely shows.
        const BODY: f32 = 0.6;
        const MOST_PER_PERSON: usize = 3;
        const STRAYS: usize = 16;
        let speed = 2440.0 / (case / charge.max(1e-3) + 0.5).sqrt() / FRAGMENT.speed;
        let pieces = case / FRAGMENT.mass;
        let mut rng = Rng::new(self.next_seed());
        let mut aims = Vec::new();
        // as far off as one in seven or so would be hit
        self.wake_near(center, (pieces * BODY / (4.0 * PI * 0.15)).sqrt());
        for human in &self.humans {
            let parts: Vec<Vec3> = human.parts.iter().filter_map(|&p| self.objects.get(p)?.body).filter_map(|b| self.world.body(b)).map(|b| b.position).collect();
            let Some(&first) = parts.first() else { continue };
            let middle = parts.iter().sum::<Vec3>() / parts.len() as f32;
            let away = middle.distance(center).max(0.3);
            let expected = pieces * BODY / (4.0 * PI * away * away);
            // Poisson, by Knuth's method, which is fine for the few that land on anyone
            let (limit, mut product, mut count) = ((-expected).exp(), rng.f32(), 0);
            while product > limit && count < MOST_PER_PERSON {
                count += 1;
                product *= rng.f32();
            }
            for _ in 0..count {
                let at = parts.get((rng.f32() * parts.len() as f32) as usize).copied().unwrap_or(first);
                aims.push(at + rng.unit_vector() * 0.05 - center);
            }
        }
        aims.extend((0..STRAYS).map(|_| rng.unit_vector()));
        for dir in aims {
            self.fire(&FRAGMENT, center, dir, speed);
        }
    }

    /// Fires `round` from `muzzle` along `dir` at `speed` times its catalogue speed. Returns the index of
    /// its record in `Context::shots` (a shell's first pellet's).
    pub fn fire(&mut self, round: &'static Round, muzzle: Vec3, dir: Vec3, speed: f32) -> usize {
        self.fire_from(round, muzzle, dir, speed, None)
    }

    fn fire_from(&mut self, round: &'static Round, muzzle: Vec3, dir: Vec3, speed: f32, shooter: Option<usize>) -> usize {
        self.alarm(AlarmKind::Bang, shooter, muzzle);
        let mut rng = Rng::new(self.next_seed());
        if self.shots.len() + round.pellets > REMEMBERED && self.bullets.is_empty() {
            self.shots.drain(..self.shots.len() / 2);
        }
        let first = self.shots.len();
        for _ in 0..round.pellets {
            let way = if round.spread > 0.0 { rng.cone(dir.normalize(), round.spread) } else { dir.normalize() };
            self.bullets.push(Bullet {
                round,
                position: muzzle,
                velocity: way * round.speed * speed * rng.range(0.99, 1.01),
                mass: round.mass,
                spread: 1.0,
                yaw: 0.0,
                travelled: 0.0,
                record: self.shots.len(),
                shooter,
                left: None,
                pinning: None,
                waited: 0.0,
                glanced: false,
            });
            self.shots.push(ShotRecord {
                round: round.name,
                fired: self.time,
                muzzle,
                legs: Vec::new(),
                rest: None,
                spread: 1.0,
                channels: Vec::new(),
            });
        }
        first
    }

    /// Fires `gun` with its muzzle at `muzzle` pointing along `dir`: the shot, the flash, and the case
    /// thrown out to the right of it.
    pub fn pull_trigger(&mut self, gun: &'static Gun, muzzle: Vec3, dir: Vec3, carried: Vec3) -> usize {
        self.pull_trigger_from(gun, muzzle, dir, carried, None)
    }

    pub(crate) fn pull_trigger_from(&mut self, gun: &'static Gun, muzzle: Vec3, dir: Vec3, carried: Vec3, shooter: Option<usize>) -> usize {
        let mut rng = Rng::new(self.next_seed());
        let dir = rng.cone(dir.normalize(), gun.stray);
        let shot = self.fire_from(gun.round, muzzle, dir, gun.barrel, shooter);
        let bang = (gun.kick() / 6.0).clamp(0.3, 3.0);
        // a nailer is compressed air: no flash, no smoke, no case
        if !gun.round.pins {
            self.flash(muzzle + dir * 0.1, Vec3::new(1.0, 0.72, 0.38), 45.0 * bang, 4.0 + 2.0 * bang, 0.04);
            self.gore.smoke(muzzle + dir * 0.1, dir, if gun.round.case.is_none() { 8.0 } else { bang * 0.5 });
            self.gore.muzzle_flash(muzzle, dir, bang);
        }
        // loudness follows the muzzle energy: about 1 for a 9 mm pistol's 500 J, 2.3 for a .50 rifle's 18 kJ
        let energy = 0.5 * gun.round.mass * (gun.round.speed * gun.barrel).powi(2) * gun.round.pellets as f32;
        self.play_sound(SoundKind::Gunshot { caliber: gun.round.caliber }, muzzle, (energy / 500.0).powf(0.25).clamp(0.5, 3.0));
        if let Some((width, length, metal)) = gun.round.case {
            let right = dir.cross(Vec3::Y).normalize_or(Vec3::X);
            let at = muzzle - dir * (gun.grip_to_muzzle - 0.04).max(0.05) + right * 0.03 + Vec3::Y * 0.03;
            let thrown = carried + right * rng.range(1.6, 3.0) + Vec3::Y * rng.range(0.8, 2.2) - dir * rng.range(-0.4, 0.8);
            self.rubble.drop_case(&mut self.renderer, gun.round.name, width, length, metal, at, thrown, Quat::from_rotation_arc(Vec3::Z, dir));
        }
        shot
    }

    pub(crate) fn step_bullets(&mut self, dt: f32) {
        /// How long a bullet waits for somebody to be made for it to meet, s.
        const WAITS: f32 = 1.0;
        let gravity = self.world.gravity;
        let mut bullets = std::mem::take(&mut self.bullets);
        bullets.retain_mut(|b| {
            let drag = 0.5 * self.world.air_density * (b.round.drag + 0.6 * b.yaw) * b.area() / b.mass;
            b.velocity += gravity * dt;
            b.velocity *= 1.0 - (drag * b.velocity.length() * dt).min(1.0);
            let mut time = dt;
            // a round skipping about between hard things runs out of bounces before time
            for _ in 0..24 {
                let speed = b.velocity.length();
                if speed < 8.0 || b.travelled > RANGE {
                    self.come_to_rest(b);
                    return false;
                }
                let dir = b.velocity / speed;
                let just_left = b.left.take();
                // people by their flesh, everything else by its shape
                let ahead = |ctx: &Context| ctx.world.raycast_filtered(b.position, dir, speed * time, |h, _| Some(h) != just_left && ctx.object_of(h).is_none_or(|id| ctx.human_of(id).is_none()));
                let mut solid = ahead(self);
                // whoever it may go through has to have flesh for it to meet by the time it gets there
                let reach = solid.as_ref().map_or(speed * time, |hit| hit.distance + 0.4);
                if self.wake_along(b.position, b.position + dir * reach, NEARLY_HIT) > 0 {
                    solid = ahead(self);
                }
                // it's quicker than a frame can show, so nobody sees it stop short of somebody for one, and somebody who's
                // to be a while yet isn't waited for
                if b.waited < WAITS && self.waking_near(b.position, b.position + dir * reach, NEARLY_HIT) {
                    b.left = just_left;
                    b.waited += dt;
                    return true;
                }
                // held up in the air for somebody's wounds to be seen to, it was still there when whoever fired it stepped
                // forward, and went through their own head
                let flesh = flesh::struck(self, b.position, dir, solid.as_ref().map_or(speed * time, |hit| hit.distance), b.shooter.filter(|_| !b.glanced));
                if flesh.is_some() && self.wounds_wait() {
                    b.left = just_left;
                    return true;
                }
                let hit = match flesh {
                    Some((_, body, distance)) => Some(RayHit { body, point: b.position + dir * distance, normal: -dir, distance }),
                    None => solid,
                };
                gut::shoot(self, b.position, b.position + dir * hit.as_ref().map_or(speed * time, |hit| hit.distance), b.round.caliber * b.spread);
                let Some(hit) = hit else {
                    b.position += dir * speed * time;
                    b.travelled += speed * time;
                    return true;
                };
                time -= hit.distance / speed;
                b.travelled += hit.distance;
                b.position = hit.point;
                if !self.meet(b, hit, dir, speed) {
                    return false;
                }
            }
            true
        });
        bullets.append(&mut self.bullets);
        self.bullets = bullets;
        self.show_holes();
    }

    /// A bullet meets something: glances off it, goes through or stops in it. Returns whether it's
    /// still going.
    fn meet(&mut self, b: &mut Bullet, hit: RayHit, dir: Vec3, speed: f32) -> bool {
        let id = self.object_of(hit.body);
        if let Some(human) = id.and_then(|id| self.human_of(id)) {
            return self.meet_person(b, human, hit, dir, speed);
        }
        if let Some(rack) = id.and_then(|id| self.objects.get(id)?.rack) {
            if racks::shot_at(self, rack as usize, hit.point, dir, b.round.caliber) {
                b.position = hit.point - dir * 0.002;
                return true;
            }
        }
        let Some(body) = self.world.body(hit.body) else { return false };
        let object = id.and_then(|id| self.objects.get(id));
        let substance = object.map_or(Substance::Earth, |o| Substance::of(o, body.density));
        let target = substance.resists();
        let (anchored, mass, held) = (!body.is_dynamic(), body.mass(), self.world.has_joints(hit.body));
        // things drawn solid but really hollow, like a car door, only have as much in them as they weigh
        let solid = if anchored { 1.0 } else { (body.density / target.density).min(1.0) };
        let length = self.world.thickness(hit.body, hit.point, dir).unwrap_or(10.0);
        let moving = body.velocity_at(hit.point);

        // struck flat enough it skips off, unless it's hit hard enough to dig in anyway
        let square = -hit.normal.dot(dir);
        let digs = NOSE * target.density * (speed * square).powi(2) / target.strength;
        if square > 0.0 && square.asin() < target.skips && digs < 1.0 {
            let mut rng = Rng::new(self.next_seed());
            b.deform(target.strength * 0.5 * square, 0.0);
            let left = speed * rng.range(0.55, 0.85);
            let away = (dir - hit.normal * dir.dot(hit.normal) * rng.range(1.2, 1.7)).normalize_or(hit.normal);
            b.velocity = rng.cone(away, 0.06) * left;
            b.yaw = 1.0;
            b.glanced = true;
            b.position = hit.point + hit.normal * 0.003;
            self.mark(hit.body, substance, hit.point, hit.normal, b.round.caliber * 1.5, true);
            self.play_sound(SoundKind::Ricochet, hit.point, (0.5 * b.mass * speed * speed / 400.0).powf(0.25).clamp(0.3, 1.2));
            if matches!(target.density as i32, 2300..) {
                self.gore.sparks(hit.point, away, 8);
            }
            self.note(b, Leg { through: substance, person: None, object: id, entry: hit.point, exit: None, depth: 0.0, speed_in: speed, speed_out: left, glanced: true });
            return true;
        }

        b.upset(&target, speed, length * solid);
        let outcome = penetrate(&target, b.mass, b.area(), speed, length * solid);
        let (left, depth) = match outcome {
            Ok(left) => (left, length),
            Err(depth) => (0.0, depth / solid.max(0.05)),
        };
        let lost = 0.5 * b.mass * (speed * speed - left * left);
        let momentum = b.mass * (speed - left);
        let exit = (left > 0.0).then_some(hit.point + dir * length);
        self.note(b, Leg { through: substance, person: None, object: id, entry: hit.point, exit, depth, speed_in: speed, speed_out: left, glanced: false });

        self.play_sound(SoundKind::BulletImpact { hard: rings(substance) }, hit.point, (lost / 400.0).powf(0.3).clamp(0.25, 1.5));
        // it only gives what it really carries, and mortar soaks that up where the thing's bedded in
        if !anchored && !(held && momentum < SOAKED && mass > 1.0) {
            self.world.apply_impulse(hit.body, dir * momentum, hit.point);
        }
        if let Some(id) = id {
            if depth > 0.003 {
                crate::car::perforate(self, id);
            }
            self.hole(b, id, hit, dir, substance, lost, depth, exit, speed, momentum);
            crate::weapons::shot(self, id, hit.point, dir, depth);
            // more than it takes to go through card
            if lost > 15.0 {
                racks::burst(self, id, exit.unwrap_or(hit.point), dir);
            }
        } else {
            self.mark(hit.body, substance, hit.point, hit.normal, b.round.caliber * 2.0, false);
            self.gore.dust(hit.point, hit.normal, Vec3::new(0.35, 0.3, 0.24), (lost / 4000.0).min(1.0));
        }
        match exit {
            Some(at) => {
                let mut rng = Rng::new(self.next_seed());
                b.velocity = rng.cone(dir, 0.015 * (1.0 + b.yaw * 4.0)) * left;
                // a nail comes out into a board it's lying against, so it's put back a hair inside what it's leaving:
                // started inside the next thing it would pass through that
                b.position = at + dir * if b.round.pins { -0.0005 } else { 0.002 };
                b.left = Some(hit.body);
                b.pinning = b.round.pins.then_some(hit.body);
                true
            }
            None => {
                b.position = hit.point + dir * depth.min(length);
                b.velocity = moving;
                // a nail that hardly gets in has nothing to hold by
                if b.round.pins && depth >= NAIL_GRIP {
                    self.pin(b.pinning, hit.body, b.position, b.round.caliber);
                    crate::heavy::stick_bolt(self, b.round, hit.body, b.position, dir);
                }
                // one that's hardly got in drops out again
                if depth < b.round.caliber * 1.5 {
                    self.rubble.drop_bullet(&mut self.renderer, b.round.caliber, b.spread, b.round.length, hit.point + hit.normal * 0.01, hit.normal * 2.0 - dir * 1.0);
                }
                self.come_to_rest(b);
                false
            }
        }
    }

    fn meet_person(&mut self, b: &mut Bullet, human: usize, hit: RayHit, dir: Vec3, speed: f32) -> bool {
        let id = self.object_of(hit.body);
        self.wounds_done += 1;
        let before = self.humans[human].injuries.len();
        let wound = flesh::shoot(self, human, hit.point, dir, speed, b.round, b.round.caliber * b.spread, b.mass);
        // a fast bullet turns what it hits to a fine mist as well as drops: 100 J gives a puff, a rifle's kilojoule a cloud
        let given = 0.5 * b.mass * speed * speed;
        if speed > 150.0 {
            self.gore.mist(hit.point, dir, (given / 100.0).clamp(1.0, 24.0) as usize);
        }
        self.play_sound(SoundKind::FleshHit, hit.point, (given / 300.0).powf(0.3).clamp(0.2, 1.3));
        if self.humans[human].injuries.len() > before {
            self.alarm(AlarmKind::Blow(human), b.shooter, hit.point);
        }
        let (out, channels) = wound.map_or((None, Vec::new()), |w| (w.exit, w.channels));
        let left = out.map_or(0.0, |o| o.1);
        self.world.apply_impulse(hit.body, dir * b.mass * (speed - left), hit.point);
        let depth = out.map_or(0.0, |o| o.0.distance(hit.point));
        self.note(b, Leg { through: Substance::Soft, person: Some(human), object: id, entry: hit.point, exit: out.map(|o| o.0), depth, speed_in: speed, speed_out: left, glanced: false });
        if let Some(record) = self.shots.get_mut(b.record) {
            record.channels.extend(channels);
        }
        let Some((exit, left)) = out else {
            if b.round.pins {
                self.pin(b.pinning, hit.body, hit.point, b.round.caliber);
                crate::heavy::stick_bolt(self, b.round, hit.body, hit.point, dir);
            }
            self.come_to_rest(b);
            return false;
        };
        b.pinning = b.round.pins.then_some(hit.body);
        // it's tumbling by now, and soft lead has spread
        b.deform(if b.round.hardness <= LEAD { b.round.hardness * 2.5 } else { b.round.hardness }, depth);
        b.velocity = dir * left;
        b.position = exit + dir * 0.02;
        true
    }

    /// A nail that has gone through `through` and stopped in `into` at `at` holds them together there, as a pin: it turns
    /// about the nail and tears out at about what a 90 mm nail holds in softwood, which is mostly its withdrawal
    /// resistance, 20 N a centimeter of grip or so, and a hundred newtons more in shear. An estimate.
    fn pin(&mut self, through: Option<BodyHandle>, into: BodyHandle, at: Vec3, caliber: f32) {
        // what a 3.1 mm nail holds, and more for a thicker one in proportion to its width
        let holds: f32 = 400.0 * caliber / NAIL.caliber;
        let Some(through) = through.filter(|&t| t != into) else { return };
        let movable = [through, into].iter().any(|&h| self.world.body(h).is_some_and(|b| b.is_dynamic()));
        if movable {
            self.world.add_joint(through, into, JointDesc::ball(at).breakable(holds).damping(0.2));
        }
    }

    fn note(&mut self, b: &Bullet, leg: Leg) {
        if let Some(record) = self.shots.get_mut(b.record) {
            record.legs.push(leg);
            record.spread = b.spread;
        }
    }

    fn come_to_rest(&mut self, b: &Bullet) {
        if let Some(record) = self.shots.get_mut(b.record) {
            (record.rest, record.spread) = (Some(b.position), b.spread);
        }
    }

    /// What a bullet that's lost `lost` J in an object leaves behind: the hole it went in by, the wider
    /// one it came out of, and whatever it crushed out of the way.
    #[allow(clippy::too_many_arguments)]
    fn hole(&mut self, b: &Bullet, id: ObjectId, hit: RayHit, dir: Vec3, substance: Substance, lost: f32, depth: f32, exit: Option<Vec3>, speed: f32, momentum: f32) {
        let Some(object) = self.objects.get(id) else { return };
        let (bleeds, destructible, material) = (object.bleeds, object.destructible, object.material);
        if substance == Substance::Glass {
            if destructible.is_some() {
                self.break_glass(id, hit.point, dir, momentum, Some(speed), b.round.caliber);
            }
            return;
        }
        if bleeds {
            self.gore.wound(hit.point, hit.normal, dir);
            return;
        }
        // a hole isn't cut out of a pack: splitting its film round one never came to an end where the bag's pinched shut
        if object.goods.is_some() {
            self.mark(hit.body, substance, hit.point, hit.normal, b.round.caliber, false);
            return;
        }
        let target = substance.resists();
        // a crater's about a hemisphere: brittle things lose far more than the bullet's own width
        let crushed = lost / target.crush;
        let brittle = matches!(substance, Substance::Brick | Substance::Stone | Substance::Concrete | Substance::Plaster | Substance::Earth);
        let bore = b.round.caliber * 0.5 * b.spread;
        let crater = if brittle { (crushed * 3.0 / TAU).cbrt().clamp(bore, 0.12) } else { bore * 1.1 };
        let length = exit.map_or(depth, |at| at.distance(hit.point));
        let turn = self.world.body(hit.body).map_or(Quat::IDENTITY, |b| b.rotation);
        let metal = matches!(substance, Substance::Steel | Substance::Iron | Substance::Aluminium);
        let inner = match destructible {
            _ if metal => Material { color: Vec3::splat(0.22), ..Material::STEEL },
            Some(d) => d.inner,
            None => Material { color: material.color * 0.7, ..material.broken() },
        };
        let wood = substance == Substance::Wood;
        let grain = match self.world.body(hit.body).map(|b| &b.shape) {
            Some(Shape::Hull(hull)) if wood => turn * longest_axis(hull),
            _ => Vec3::Y,
        };
        // how wide it's broken or bent round the hole, how far in, and how far what's torn stands up
        let (wide, sunk, torn) = match substance {
            _ if brittle => (crater, crater * 0.55, 0.0),
            _ if metal && exit.is_some() => (bore * 2.6, bore * 0.8, bore * 0.25),
            _ if metal => (bore * 3.0, depth.clamp(bore * 0.3, bore * 1.5), 0.0),
            Substance::Wood => (bore * 1.5, bore * 0.5, bore * 0.6),
            _ => (bore * 1.6, bore * 0.5, bore * 0.4),
        };
        // a hole in something with room inside, like a car door, is black
        let entry = Hole {
            at: hit.point,
            dir,
            bore: bore * if wood { 0.85 } else { 1.0 },
            narrows: 1.0,
            // what doesn't get through metal is stopped in the dent it's made
            deep: if metal && exit.is_none() { 0.0 } else { length },
            open: exit.is_some(),
            crater: wide,
            sunk: sunk.min(length * 0.45),
            torn,
            substance,
            inner,
            grain: (grain, if wood { 1.7 } else { 1.0 }),
        };
        if !self.pierce(id, entry) {
            self.mark(hit.body, substance, hit.point, hit.normal, crater, false);
        }
        if let Some(at) = exit {
            let blown = if brittle { crater * 1.5 } else { bore * (1.4 + b.yaw) };
            let (wide, sunk, torn) = match substance {
                _ if brittle => (blown, (blown * 0.6).min(length * 0.45), 0.0),
                _ if metal => (blown * 2.2, -blown * 0.8, blown * 1.1),
                Substance::Wood => (blown * 1.8, (blown * 0.9).min(length * 0.4), blown * 2.2),
                _ => (blown * 1.6, -blown * 0.4, blown),
            };
            let out = if brittle { bore * 1.4 } else { blown };
            let left = Hole {
                at,
                dir: -dir,
                bore: out,
                narrows: bore / out,
                deep: (sunk.max(0.0) + out * 2.0).min(length * 0.6),
                open: true,
                crater: wide,
                sunk,
                torn,
                substance,
                inner,
                grain: (grain, if wood { 2.6 } else { 1.0 }),
            };
            if !self.pierce(id, left) {
                let side = self.world.normal_at(hit.body, at).unwrap_or(dir);
                self.mark(hit.body, substance, at, side, blown, false);
            }
        }
        let dust = destructible.map_or(Vec3::splat(0.5), |d| d.inner.color);
        match substance {
            Substance::Steel | Substance::Iron | Substance::Aluminium => self.gore.sparks(hit.point, hit.normal, (lost / 60.0).clamp(3.0, 30.0) as usize),
            Substance::Soft | Substance::Rubber => {}
            Substance::Wood => {
                self.gore.splinters(hit.point, hit.normal, dust, (crushed / 4e-5).clamp(0.2, 2.0));
                self.gore.dust(hit.point, hit.normal, dust, (crushed / 6e-5).clamp(0.05, 0.4));
            }
            _ => self.gore.dust(hit.point, hit.normal, dust, (crushed / 6e-5).clamp(0.05, 1.5)),
        }
        let Some(d) = destructible.filter(|d| matches!(d.failure, Failure::Crumble { .. }) && d.strength > 0.0) else { return };
        let Some(body) = self.world.body(hit.body).cloned() else { return };
        // something anchored has no mass to go by
        let Shape::Hull(hull) = &body.shape else { return };
        let volume = hull.volume();
        let half = if exit.is_some() { 0.5 } else { 1.0 };
        self.spall(&body, d, hit.point, hit.normal, (crushed * half).min(volume * 0.2));
        if let Some(at) = exit {
            self.spall(&body, d, at - dir * 0.004, dir, (crushed * 0.5).min(volume * 0.2));
        }
        // A bullet can chip a masonry unit, but it does not have the impulse to burst it to bits.
        let Some(object) = self.objects.get_mut(id) else { return };
        let before = object.worn;
        object.worn += crushed;
        let opens_crack = if brittle {
            before < volume * MASONRY_CRACK && object.worn >= volume * MASONRY_CRACK
        } else {
            before < volume * SHOT_TO_BITS && object.worn >= volume * SHOT_TO_BITS
        };
        if opens_crack {
            if brittle {
                self.chip(id, hit.point, dir, d.toughness * 0.65);
            } else {
                self.damage(id, hit.point, dir, d.toughness * 4.0);
            }
        }
    }

    fn mark(&mut self, body: BodyHandle, substance: Substance, point: Vec3, normal: Vec3, radius: f32, scrape: bool) {
        let mark = match substance {
            Substance::Steel | Substance::Iron | Substance::Aluminium => Mark::Metal,
            Substance::Wood => Mark::Wood,
            Substance::Glass => return,
            Substance::Soft | Substance::Rubber | Substance::Plastic | Substance::Earth => Mark::Hole,
            _ => Mark::Crater,
        };
        let on = self.world.body(body).filter(|b| b.is_dynamic()).map(|b| (body, b.transform().inverse()));
        self.gore.bullet_mark(mark, point, normal, if scrape { radius * 0.7 } else { radius }, on);
    }
}

/// Whether a blow on it rings, as metal, stone and glass do, or thuds.
fn rings(substance: Substance) -> bool {
    matches!(substance, Substance::Brick | Substance::Stone | Substance::Concrete | Substance::Steel | Substance::Iron | Substance::Aluminium | Substance::Glass)
}

/// The share of something that has to be shot out of it before the rest can't hold together.
const SHOT_TO_BITS: f32 = 0.3;
/// Estimated share of a masonry unit's volume a repeated rifle hit removes before a visible crack opens.
const MASONRY_CRACK: f32 = 0.1;

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn a_bursting_casing_wounds_whoever_is_close() {
        use glengine_physics::Body;
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            let h = crate::human::spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
            for _ in 0..10 {
                ctx.time += 1.0 / 60.0;
                ctx.step_physics(1.0 / 60.0);
            }
            ctx.burst_casing(Vec3::new(0.0, 0.5, 1.5), 0.8, 1.0);
            for _ in 0..20 {
                ctx.time += 1.0 / 60.0;
                ctx.step_physics(1.0 / 60.0);
            }
            let shot = ctx.humans[h].injuries.iter().filter(|i| i.harm == crate::injury::Harm::Shot).count();
            assert!(shot > 0, "nothing hit them a metre and a half from it");
        });
    }

    #[cfg(windows)]
    #[test]
    fn shots_are_heard_and_seen_at_the_muzzle_and_where_they_land() {
        use glengine_physics::Body;
        crate::context::tests::with_test_context(|ctx| {
            ctx.sound = Some(std::sync::Arc::new(crate::sound::SoundEngine::silent()));
            ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            let wall = Body::new_static(Shape::cuboid(Vec3::new(2.0, 2.0, 0.1))).with_position(Vec3::new(0.0, 2.0, -6.0)).with_density(1900.0);
            ctx.spawn_destructible(wall, Material::BRICK, crate::context::Destructible::brick());
            let gun = GUNS.iter().find(|g| g.name == "5.56 rifle").unwrap();
            ctx.pull_trigger(gun, Vec3::new(0.0, 1.5, 0.0), Vec3::NEG_Z, Vec3::ZERO);
            let heard = ctx.sound.as_ref().unwrap().heard();
            assert_eq!(heard, ["Gunshot"]);
            let bright = |ctx: &crate::context::Context| ctx.gore.particles().iter().filter(|p| p.softness >= 2.5 && p.softness < 3.5).count();
            assert!(bright(ctx) > 0, "no muzzle flash");
            for _ in 0..30 {
                ctx.time += 1.0 / 60.0;
                ctx.step_physics(1.0 / 60.0);
            }
            let heard = ctx.sound.as_ref().unwrap().heard();
            assert!(heard.iter().any(|h| h == "BulletImpact"), "{heard:?}");
            ctx.sound = None;
        });
    }

    #[cfg(windows)]
    #[test]
    fn a_blast_is_heard_and_makes_fire_smoke_and_a_ring() {
        crate::context::tests::with_test_context(|ctx| {
            ctx.sound = Some(std::sync::Arc::new(crate::sound::SoundEngine::silent()));
            ctx.explode(Vec3::new(0.0, 1.0, 0.0), 2.0);
            assert_eq!(ctx.sound.as_ref().unwrap().heard(), ["Explosion"]);
            let particles = ctx.gore.particles();
            let ring = particles.iter().filter(|p| (1.5..2.5).contains(&p.softness)).count();
            let hot = particles.iter().filter(|p| p.softness == 1.0 && p.color.x > 1.0).count();
            assert!(ring == 1 && hot > 10, "ring {ring}, fire {hot}");
            ctx.sound = None;
        });
    }

    #[test]
    fn effects_stay_inside_their_cap_however_many_blasts() {
        let mut gore = crate::gore::Gore::default();
        for _ in 0..50 {
            gore.fireball(Vec3::ZERO, Some(Vec3::ZERO), 100.0);
        }
        assert!(gore.particles().len() <= 330, "{}", gore.particles().len());
    }

    /// How far a fresh round gets into plenty of something, m.
    fn depth(round: &'static Round, into: Substance) -> f32 {
        let mut b = Bullet { round, position: Vec3::ZERO, velocity: Vec3::ZERO, mass: round.mass, spread: 1.0, yaw: 0.0, travelled: 0.0, record: 0, shooter: None, left: None, pinning: None, waited: 0.0, glanced: false };
        let target = into.resists();
        b.upset(&target, round.speed, 0.1);
        penetrate(&target, b.mass, b.area(), round.speed, 10.0).unwrap_err()
    }

    #[test]
    fn rounds_go_about_as_deep_as_they_should() {
        // rough brackets, from what these rounds are generally said to do
        let cases = [
            (&R9MM, Substance::Steel, 0.0005, 0.004),
            (&R556, Substance::Steel, 0.003, 0.012),
            (&R50BMG, Substance::Steel, 0.012, 0.035),
            (&R9MM, Substance::Wood, 0.08, 0.4),
            (&R556, Substance::Brick, 0.02, 0.12),
            (&R762X51, Substance::Brick, 0.04, 0.2),
            (&R50BMG, Substance::Brick, 0.15, 0.6),
            (&R22LR, Substance::Brick, 0.002, 0.03),
            (&MUSKET_BALL, Substance::Wood, 0.06, 0.4),
        ];
        for (round, into, least, most) in cases {
            let got = depth(round, into);
            assert!((least..most).contains(&got), "{} went {:.1} mm into {into:?}", round.name, got * 1e3);
        }
    }

    #[test]
    fn a_wall_soaks_up_what_a_thin_board_lets_through() {
        let plaster = Substance::Plaster.resists();
        let area = PI * 0.25 * R9MM.caliber * R9MM.caliber;
        assert!(penetrate(&plaster, R9MM.mass, area, R9MM.speed, 0.0125).is_ok_and(|v| v > 300.0));
        assert!(penetrate(&Substance::Stone.resists(), R9MM.mass, area, R9MM.speed, 0.5).is_err());
    }

    #[test]
    fn guns_kick_like_they_should() {
        // free recoil speed of the gun, m/s
        let recoil = |name: &str| GUNS.iter().find(|g| g.name == name).map(|g| g.kick() / g.mass).unwrap();
        assert!((1.2..2.2).contains(&recoil("5.56 rifle")), "{}", recoil("5.56 rifle"));
        assert!((2.5..5.5).contains(&recoil("9 mm pistol")), "{}", recoil("9 mm pistol"));
        assert!(recoil(".50 anti-materiel rifle") > recoil("5.56 rifle") * 2.0);
    }

    /// A nail through a thin board and into the timber behind it hangs the board there, and tears out under a hard pull.
    #[cfg(windows)]
    #[test]
    fn a_nail_through_a_board_into_a_stud_pins_it_until_pulled_hard() {
        use crate::context::tests::with_test_context;
        use glengine_physics::Body;
        with_test_context(|ctx| {
            let timber = Material::new(Vec3::new(0.6, 0.45, 0.25), 0.7, 0.0, Surface::Wood);
            ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            // a stud wall 10 cm thick, and a board hung against its face with nothing under it
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(1.0, 1.5, 0.05))).with_position(Vec3::new(0.0, 1.5, -5.0)), timber);
            let id = ctx.spawn(Body::new_dynamic(Shape::cuboid(Vec3::new(0.15, 0.15, 0.01)), 600.0).with_position(Vec3::new(0.0, 1.5, -4.94)), timber);
            let board = ctx.objects.get(id).unwrap().body.unwrap();
            let nailer = GUNS.iter().find(|g| g.name == "nail gun").unwrap();
            let joints = ctx.world.joints().count();
            ctx.pull_trigger(nailer, Vec3::new(0.0, 1.5, -1.0), -Vec3::Z, Vec3::ZERO);
            for _ in 0..60 {
                ctx.time += 1.0 / 60.0;
                ctx.step_physics(1.0 / 60.0);
            }
            assert_eq!(ctx.world.joints().count(), joints + 1, "the nail pinned nothing");
            let at = ctx.world.body(board).unwrap().position;
            assert!(at.y > 1.2, "the board came down to {:.2} m", at.y);
            // pulled off hard: 5 kg at 15 m/s is far more than 400 N for a step
            let b = ctx.world.body_mut(board).unwrap();
            b.linear_velocity = Vec3::new(0.0, 0.0, 15.0);
            for _ in 0..60 {
                ctx.time += 1.0 / 60.0;
                ctx.step_physics(1.0 / 60.0);
            }
            assert_eq!(ctx.world.joints().count(), joints, "it didn't tear out");
        });
    }

    #[cfg(windows)]
    #[test]
    fn what_a_hit_doesnt_need_at_once_comes_a_little_later_and_is_the_same() {
        use glengine_physics::Body;
        crate::context::tests::with_test_context(|ctx| {
            let mut left = Vec::new();
            for played in [false, true] {
                ctx.clear();
                ctx.repeat(7, 1);
                ctx.spawn(Body::new_static(Shape::Plane), glengine_render::Material::CONCRETE);
                let h = crate::spawn_person(ctx, Vec3::ZERO, 0.0, &crate::Person::new(crate::Build::MAN, 1.75, 3));
                (0..3).for_each(|_| ctx.step_physics(1.0 / 60.0));
                (ctx.in_play, ctx.fixed_steps) = (played, if played { 0 } else { ctx.fixed_steps });
                ctx.begin_frame();
                // through the belly, clear of any bone
                ctx.fire(&R762X39, Vec3::new(0.05, 1.08, 1.2), Vec3::NEG_Z, 1.0);
                ctx.step_physics(1.0 / 60.0);
                assert!(!ctx.humans[h].injuries.is_empty(), "nothing's felt of it at once");
                assert_eq!(ctx.shots_waiting.is_empty(), !played);
                for _ in 0..200 {
                    if ctx.shots_waiting.is_empty() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(5));
                    ctx.begin_frame();
                    ctx.cut_those_waiting();
                }
                ctx.in_play = false;
                let human = &ctx.humans[h];
                let named = |i: &crate::injury::Injury| human.structures()[i.structure].name.to_string();
                let hurt: Vec<String> = human.injuries.iter().map(named).collect();
                left.push((hurt, human.flesh.held.iter().flatten().flat_map(|held| &held.gone).filter(|&&gone| gone).count()));
            }
            // nobody stands the same to the hair twice over, so one of them may be grazed and the other not
            let one_way = |a: &[String], b: &[String]| a.iter().filter(|name| !b.contains(name)).count();
            assert!(one_way(&left[0].0, &left[1].0) + one_way(&left[1].0, &left[0].0) <= 1, "{:?} at once and {:?} as it's played", left[0].0, left[1].0);
            // and how ragged a hole is goes by the dice
            assert!(left[0].1 > 20 && left[0].1.abs_diff(left[1].1) * 5 < left[0].1, "{} cells went at once and {} as it's played", left[0].1, left[1].1);
        });
    }
}
