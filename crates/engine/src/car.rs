//! Cars: a steel shell of separate members and panels that bend, fold and tear, glass, seats, an
//! engine and everything it needs to run, on sprung wheels. Every part has a name and remembers what's
//! happened to it. The shape is a five-door hatchback 4.3 m long, about 1.2 tonnes, right-hand drive.
//! Dimensions, masses and strengths are estimates for a car like that, not one maker's figures.

mod body;
mod damage;
mod driving;
mod roadster;
#[cfg(all(test, windows))]
mod driving_tests;

use crate::context::{Context, Destructible, Failure, Grain, ObjectId};
use body::{build_pane, ribbon, Cabin, Level, Outline, COUPE, COUPE_CABIN, HATCH, HATCH_CABIN};
use roadster::{CABIN as ROADSTER_CABIN, OUTLINE as ROADSTER};
use driving::Driving;
pub use damage::DriveFaults;
pub(crate) use damage::perforate;
pub use driving::{DriveControls, DriveReadout};
pub(crate) use driving::hear_cars;
use crate::ignition::{Event, Ignition};
use crate::meshing::{rounded_box, rounded_hull, tube};
use crate::structures::freeze;
use glam::{Mat4, Quat, Vec2, Vec3};
use glengine_physics::{Body, BodyHandle, GroupHandle, Hull, JointDesc, JointHandle, JointKind, Rng, Shape, Substep, World};
use glengine_render::{Material, MeshData, PointLight, Surface};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

pub(crate) const COLLISION_GROUP: u32 = 0x8000_0000;
const SKID_SPEED: f32 = 1.0;
const SMOKE_POWER: f32 = 4500.0; // estimate: a light haze starts at roughly 4.5 kW per tire.
const SMOKE_SCALE: f32 = 25_000.0; // estimate: a hard slide makes a visible but translucent cloud.
const RIM_SPARK_POWER: f32 = 6000.0; // estimate: enough metal friction to throw a few visible sparks.
const PATCH_WIDTH: f32 = 0.15; // estimate: the visible tread contact width for these tires.
pub const CAR_PAINT: Material = Material::new(Vec3::new(0.52, 0.03, 0.025), 0.08, 0.22, Surface::Paint);
const BARE_STEEL: Material = Material::new(Vec3::new(0.42, 0.42, 0.44), 0.46, 0.92, Surface::Metal);
const CAST_IRON: Material = Material::new(Vec3::new(0.16, 0.16, 0.17), 0.7, 0.9, Surface::Metal);
const ALUMINIUM: Material = Material::new(Vec3::new(0.66, 0.67, 0.69), 0.26, 1.0, Surface::Metal);
const CHROME: Material = Material::new(Vec3::new(0.90, 0.91, 0.93), 0.05, 1.0, Surface::Plain);
const TRIM: Material = Material::new(Vec3::new(0.022, 0.022, 0.025), 0.52, 0.0, Surface::Plain);
const LEATHER: Material = Material::new(Vec3::new(0.09, 0.055, 0.035), 0.5, 0.0, Surface::Plain);
const CARPET: Material = Material::new(Vec3::new(0.06, 0.06, 0.065), 1.0, 0.0, Surface::Cloth);
const HEADLINING: Material = Material::new(Vec3::new(0.46, 0.45, 0.42), 1.0, 0.0, Surface::Cloth);
const RUBBER: Material = Material::new(Vec3::new(0.018, 0.018, 0.020), 0.88, 0.0, Surface::Plain);
const TINTED_GLASS: Material = Material::new(Vec3::new(0.06, 0.085, 0.08), 0.02, 0.0, Surface::Glass);
/// A headlamp lens. Glass here would only mirror the sky as a white block, so it is a glossy silver plastic.
const HEADLAMP: Material = Material::new(Vec3::new(0.85, 0.87, 0.9), 0.08, 0.3, Surface::Plain);
const TAIL_LAMP: Material = Material::new(Vec3::new(0.30, 0.008, 0.012), 0.10, 0.1, Surface::Plain);
const AMBER: Material = Material::new(Vec3::new(0.82, 0.38, 0.02), 0.12, 0.1, Surface::Plain);
const GLOSS_BLACK: Material = Material::new(Vec3::new(0.012, 0.012, 0.014), 0.12, 0.2, Surface::Plain);
const TAIL_CLEAR: Material = Material::new(Vec3::new(0.82, 0.84, 0.86), 0.10, 0.2, Surface::Plain);
/// The light guides and reflector bands inside a tail lamp's lens, a brighter red than the lens round them.
const TAIL_LIGHT_BAR: Material = Material::new(Vec3::new(0.66, 0.035, 0.03), 0.18, 0.1, Surface::Plain);
/// The metallised bowl behind a headlamp's clear cover, which is what a lamp looks like in daylight.
const REFLECTOR: Material = Material::new(Vec3::new(0.70, 0.71, 0.74), 0.16, 1.0, Surface::Plain);
/// A projector's lens: thick clear glass in front of a dark cup, so it reads dark with a bright highlight.
const PROJECTOR_LENS: Material = Material::new(Vec3::new(0.05, 0.06, 0.08), 0.03, 0.0, Surface::Plain);

/// What a part is made of, which decides how it looks and how it fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stuff {
    /// Painted body panels of 0.7 mm sheet: they dent, and dent easily.
    Panel,
    /// Box-section members: stiff, and what carries a crash.
    Member,
    /// The same where it shows, in the car's color.
    Shell,
    /// Laminated: cracks but holds together.
    Windscreen,
    /// Toughened side and rear glass.
    Window,
    Iron,
    Aluminium,
    /// Moulded plastic: bumpers, dashboard, trim.
    Plastic,
    /// Leather over foam on a steel frame.
    Leather,
    Carpet,
    Headlamp,
    TailLamp,
}

impl Stuff {
    fn material(self) -> Material {
        match self {
            Stuff::Panel | Stuff::Shell => CAR_PAINT,
            Stuff::Member => BARE_STEEL,
            Stuff::Windscreen | Stuff::Window => TINTED_GLASS,
            Stuff::Iron => CAST_IRON,
            Stuff::Aluminium => ALUMINIUM,
            Stuff::Plastic => TRIM,
            Stuff::Leather => LEATHER,
            Stuff::Carpet => CARPET,
            Stuff::Headlamp => HEADLAMP,
            Stuff::TailLamp => TAIL_LAMP,
        }
    }

    fn destructible(self) -> Option<Destructible> {
        let dents = |toughness, stiffness, max_depth| Destructible { toughness, failure: Failure::Dent { stiffness, max_depth }, ..Destructible::sheet_steel() };
        let brittle = |toughness| Destructible {
            inner: self.material(),
            toughness,
            failure: Failure::Crumble { pieces: 7 },
            min_volume: 0.0003,
            strength: 30e6,
            grain: Grain::None,
        };
        match self {
            Stuff::Panel => Some(dents(25.0, 2500.0, 0.25)),
            Stuff::Member | Stuff::Shell => Some(dents(250.0, 20000.0, 0.08)),
            Stuff::Windscreen => Some(Destructible::laminated_glass()),
            Stuff::Window => Some(Destructible::tempered_glass()),
            Stuff::Plastic => Some(brittle(60.0)),
            Stuff::Headlamp | Stuff::TailLamp => Some(brittle(8.0)),
            Stuff::Iron | Stuff::Aluminium | Stuff::Leather | Stuff::Carpet => None,
        }
    }
}

/// How a part is held to the one it's on, with the force (N) that pulls it off.
#[derive(Clone, Copy, Debug)]
enum Hold {
    /// Spot-welded steel: bends past `torque` N·m, and tears after turning about a radian.
    Weld { force: f32, torque: f32 },
    /// A box section that folds up lengthways at `force`, giving up to `room` m.
    Fold { force: f32, room: f32 },
    /// Bolted, clipped or bonded on: holds until it doesn't.
    Bolt { force: f32 },
    /// Perimeter glazing adhesive, represented by a single resultant load.
    Bond { force: f32 },
    /// Swings about `axis` between two angles.
    Hinge { axis: Vec3, limits: (f32, f32), force: f32 },
    /// A catch at a single point, like a door's or the bonnet's.
    Catch { force: f32 },
    /// A suspension arm, sprung about its inboard end.
    Arm,
    /// The front hubs turn to steer.
    Steer,
    Axle,
}

struct PartSpec {
    name: String,
    stuff: Stuff,
    mass: f32,
    /// Corners, in car space: the ground is y = 0 and it faces +Z, so +X is its left.
    corners: Vec<Vec3>,
    /// What it's on, how, and where.
    on: Vec<(String, Hold, Vec3)>,
}

/// The middle of the floor pan, in car space.
const FLOOR: Vec3 = Vec3::new(0.0, 0.28, -0.05);
/// Where the axles are along the car, how far out the wheels, and the size of the tyres, m.
const AXLES: [f32; 2] = [1.32, -1.317];
const TYRE: f32 = 0.316;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BodyStyle {
    Hatchback,
    Roadster,
    Coupe,
}

/// What differs between the cars besides their parts.
#[derive(Clone, Copy)]
struct Layout {
    style: BodyStyle,
    spec: &'static crate::drive::Spec,
    floor: Vec3,
    paint: Material,
    driver_seat: Vec3,
    axles: [f32; 2],
    half_track: [f32; 2],
    radius: f32,
    wheel_mass: f32,
}

const HATCH_LAYOUT: Layout = Layout {
    style: BodyStyle::Hatchback,
    spec: &crate::drive::HATCHBACK,
    floor: FLOOR,
    paint: CAR_PAINT,
    driver_seat: Vec3::new(-0.36, 0.63, -0.04),
    axles: AXLES,
    half_track: [0.770, 0.762],
    radius: crate::drive::HATCHBACK.tire.radius,
    wheel_mass: 18.0,
};

const ROADSTER_LAYOUT: Layout = Layout {
    style: BodyStyle::Roadster,
    spec: &crate::drive::ROADSTER,
    floor: Vec3::new(0.0, 0.24, 0.0),
    paint: Material::new(Vec3::new(0.03, 0.21, 0.46), 0.07, 0.22, Surface::Plain),
    driver_seat: Vec3::new(-0.36, 0.52, -0.10),
    axles: [1.155, -1.155],
    half_track: [0.752, 0.756],
    radius: crate::drive::ROADSTER.tire.radius,
    wheel_mass: 15.0,
};

const COUPE_LAYOUT: Layout = Layout {
    style: BodyStyle::Coupe,
    spec: &crate::drive::COUPE,
    floor: Vec3::new(0.0, 0.25, -0.02),
    paint: Material::new(Vec3::new(0.05, 0.16, 0.42), 0.08, 0.22, Surface::Paint),
    driver_seat: Vec3::new(-0.36, 0.56, -0.14),
    axles: [1.38, -1.35],
    half_track: [0.770, 0.775],
    radius: crate::drive::COUPE.tire.radius,
    wheel_mass: 19.0,
};

/// Where a suspension arm pivots from its hub, along the car.
const ARM: f32 = 0.34;
/// Spring rate at the wheel, N/m, for about 1.5 Hz on a quarter of the car, how far the wheel travels
/// each way, and how far the springs are squashed holding the car still.
const SPRING: f32 = 26000.0;
const TRAVEL: f32 = 0.09;
const STATIC_SAG: f32 = 0.11;
/// Damping at the wheel, N·s/m, about a third of what would stop it bouncing at all.
const DAMPER: f32 = 2200.0;

/// What tears a wheel off its suspension, N: kerbs and walls bend arms long before they part.
const MOUNT: f32 = 160_000.0;
/// What bends a suspension arm and shoves its wheel back into the arch, N.
const ARM_BENDS: f32 = 22_000.0;
/// What lets an undamaged car's parts move against each other, as a blow in joules and as a lasting push
/// in newtons. Cars start to bend at a wall at about 8 km/h, which is 3 kJ; a panel takes far less.
const BLOW: f32 = 600.0;
const PRESS: f32 = 40_000.0;
/// Drag coefficient times frontal area, m², of a small hatchback.
const DRAG: f32 = 0.66;
/// What bursts a door's catch, N.
const CATCH: f32 = 11000.0;

const SHELL: Hold = Hold::Weld { force: 300000.0, torque: 16000.0 };
const RAIL: Hold = Hold::Weld { force: 120000.0, torque: 3500.0 };
/// A crash beam bolted through to its crush cans: it has to carry what the cans fold at.
const BEAM_MOUNT: Hold = Hold::Weld { force: 250_000.0, torque: 10_000.0 };
const SKIN: Hold = Hold::Weld { force: 9000.0, torque: 250.0 };

const fn bolted(force: f32) -> Hold {
    Hold::Bolt { force }
}

fn boxed(center: Vec3, half: Vec3) -> Vec<Vec3> {
    Hull::cuboid(half).vertices.iter().map(|&v| center + v).collect()
}

/// A flat piece of sheet with these corners.
fn sheet(corners: [Vec3; 4], thickness: f32) -> Vec<Vec3> {
    let out = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize() * thickness * 0.5;
    corners.iter().flat_map(|&c| [c + out, c - out]).collect()
}

/// A straight member between two points, `wide` and `deep` its half width and half depth.
fn member(from: Vec3, to: Vec3, wide: f32, deep: f32) -> Vec<Vec3> {
    let along = (to - from).normalize();
    let side = if along.x.abs() > 0.8 { Vec3::Z } else { Vec3::X };
    let side = (side - along * side.dot(along)).normalize();
    let up = side.cross(along);
    [from, to].iter().flat_map(|&p| [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)].map(|(a, b)| p + side * a * wide + up * b * deep)).collect()
}

/// Every part of the car but its wheels.
fn parts() -> Vec<PartSpec> {
    use Stuff::*;
    let v = Vec3::new;
    let mut all: Vec<PartSpec> = Vec::new();
    let mut add = |name: &str, stuff, mass, corners, on: &[(&str, Hold, Vec3)]| {
        all.push(PartSpec { name: name.into(), stuff, mass, corners, on: on.iter().map(|&(n, hold, at)| (n.into(), hold, at)).collect() });
    };

    let pillars = |which: &str, x: f32, y: f32, z: f32| {
        let [left, right] = if which == "A" { ["left A pillar", "right A pillar"] } else { ["left C pillar", "right C pillar"] };
        [(left, SHELL, v(x, y, z)), (right, SHELL, v(-x, y, z))]
    };

    // the cell everyone sits in, which should outlast everything in front of and behind it
    add("floor pan", Member, 98.0, boxed(FLOOR, v(0.74, 0.04, 0.95)), &[]);
    add("bulkhead", Member, 26.0, boxed(v(0.0, 0.58, 0.92), v(0.74, 0.26, 0.02)), &[("floor pan", SHELL, v(0.0, 0.32, 0.9))]);
    add("scuttle", Shell, 28.0, boxed(v(0.0, 0.87, 0.90), v(0.78, 0.035, 0.07)), &[("bulkhead", SHELL, v(0.0, 0.84, 0.90))]);
    add("windscreen header", Shell, 8.0, boxed(v(0.0, 1.40, 0.10), v(0.58, 0.015, 0.03)), &pillars("A", 0.59, 1.35, 0.23));
    add("tailgate header", Shell, 8.0, boxed(v(0.0, 1.39, -1.62), v(0.56, 0.015, 0.03)), &pillars("C", 0.58, 1.34, -1.24));
    add("boot floor", Member, 25.0, boxed(v(0.0, 0.39, -1.5), v(0.62, 0.02, 0.48)), &[("floor pan", SHELL, v(0.0, 0.34, -1.0))]);
    add("rear panel", Shell, 9.0, boxed(v(0.0, 0.55, -1.98), v(0.66, 0.15, 0.02)), &[("boot floor", SHELL, v(0.0, 0.42, -1.97))]);
    for (side, x) in [("left", 1.0f32), ("right", -1.0)] {
        let n = |part: &str| format!("{side} {part}");
        add(&n("sill"), Shell, 22.0, boxed(v(0.80 * x, 0.29, -0.05), v(0.05, 0.07, 0.95)), &[("floor pan", SHELL, v(0.74 * x, 0.3, -0.05))]);
        let a = member(v(0.80 * x, 0.93, 0.80), v(0.60 * x, 1.38, 0.12), 0.025, 0.035);
        add(&n("A pillar"), Shell, 13.0, a, &[("scuttle", SHELL, v(0.77 * x, 0.88, 0.88))]);
        let b = member(v(0.79 * x, 0.36, -0.12), v(0.63 * x, 1.35, -0.14), 0.025, 0.045);
        add(&n("B pillar"), Shell, 14.0, b, &[(&n("sill"), SHELL, v(0.79 * x, 0.35, -0.12)), (&n("roof rail"), SHELL, v(0.63 * x, 1.35, -0.14))]);
        let c = member(v(0.78 * x, 0.42, -1.15), v(0.60 * x, 1.37, -1.45), 0.03, 0.05);
        add(&n("C pillar"), Shell, 16.0, c, &[("boot floor", SHELL, v(0.7 * x, 0.42, -1.1))]);
        let rail = member(v(0.60 * x, 1.40, 0.12), v(0.575 * x, 1.385, -1.58), 0.03, 0.025);
        add(&n("roof rail"), Shell, 8.0, rail, &[(&n("A pillar"), SHELL, v(0.61 * x, 1.35, 0.22)), (&n("C pillar"), SHELL, v(0.60 * x, 1.34, -1.22))]);
        // the crush cans fold up first, then the rails behind them
        let front = member(v(0.44 * x, 0.41, 0.92), v(0.48 * x, 0.41, 1.55), 0.035, 0.05);
        add(&n("front rail"), Member, 12.0, front, &[("bulkhead", Hold::Fold { force: 130000.0, room: 0.2 }, v(0.44 * x, 0.41, 0.92))]);
        let can = member(v(0.48 * x, 0.41, 1.55), v(0.43 * x, 0.41, 1.98), 0.035, 0.045);
        add(&n("crush can"), Member, 9.0, can, &[(&n("front rail"), Hold::Fold { force: 85000.0, room: 0.35 }, v(0.48 * x, 0.41, 1.55))]);
        let rear = member(v(0.45 * x, 0.37, -0.95), v(0.45 * x, 0.37, -1.95), 0.035, 0.04);
        add(&n("rear rail"), Member, 8.0, rear, &[("floor pan", RAIL, v(0.45 * x, 0.34, -0.98)), ("boot floor", RAIL, v(0.45 * x, 0.39, -1.6))]);
    }
    let cans = |hold, y, z| [("left crush can", hold, v(0.43, y, z)), ("right crush can", hold, v(-0.43, y, z))];
    // [E] The beam includes its steel backing and fasteners.
    add("front bumper beam", Member, 10.0, boxed(v(0.0, 0.42, 2.01), v(0.56, 0.05, 0.025)), &cans(RAIL, 0.41, 1.98));
    add("slam panel", Member, 8.0, boxed(v(0.0, 0.68, 1.93), v(0.40, 0.025, 0.03)), &cans(SKIN, 0.58, 1.9));

    // what it looks like from outside
    let roof = sheet([v(0.60, 1.45, 0.13), v(-0.60, 1.45, 0.13), v(-0.58, 1.39, -1.58), v(0.58, 1.39, -1.58)], 0.02);
    add("roof", Panel, 12.0, roof, &[("left roof rail", SKIN, v(0.60, 1.365, -0.5)), ("right roof rail", SKIN, v(-0.60, 1.365, -0.5))]);
    let bonnet = sheet([v(0.77, 0.89, 0.96), v(-0.77, 0.89, 0.96), v(-0.70, 0.71, 2.00), v(0.70, 0.71, 2.00)], 0.02);
    let opens_up = Hold::Hinge { axis: Vec3::X, limits: (-1.2, 0.0), force: 8000.0 };
    add("bonnet", Panel, 15.0, bonnet, &[("scuttle", opens_up, v(0.0, 0.89, 0.96)), ("slam panel", Hold::Catch { force: 5000.0 }, v(0.0, 0.71, 1.95))]);
    let bumper = sheet([v(0.84, 0.65, 2.06), v(-0.84, 0.65, 2.06), v(-0.82, 0.23, 2.08), v(0.82, 0.23, 2.08)], 0.06);
    add("front bumper", Plastic, 6.0, bumper, &[("front bumper beam", bolted(3000.0), v(0.0, 0.42, 2.04))]);
    let bumper = sheet([v(0.82, 0.60, -2.06), v(-0.82, 0.60, -2.06), v(-0.82, 0.24, -2.06), v(0.82, 0.24, -2.06)], 0.06);
    add("rear bumper", Plastic, 6.0, bumper, &[("rear panel", bolted(3000.0), v(0.0, 0.48, -2.02))]);
    let tailgate = sheet([v(0.70, 0.985, -1.94), v(-0.70, 0.985, -1.94), v(-0.70, 0.555, -2.09), v(0.70, 0.555, -2.09)], 0.03);
    let lifts = Hold::Hinge { axis: Vec3::X, limits: (0.0, 1.4), force: 8000.0 };
    add("tailgate", Panel, 18.0, tailgate, &[("tailgate header", lifts, v(0.0, 1.34, -1.24)), ("rear panel", Hold::Catch { force: 9000.0 }, v(0.0, 0.64, -2.0))]);
    let glass = sheet([v(0.485, 1.375, -1.64), v(-0.485, 1.375, -1.64), v(-0.66, 0.985, -1.92), v(0.66, 0.985, -1.92)], 0.004);
    // The glass sits in a perimeter bond. The lower lip alone would put the inertia
    // of the whole pane through a small bolt's moment limit.
    add("rear window", Window, 8.0, glass, &[("tailgate", Hold::Bond { force: 4500.0 }, v(0.0, 1.13, -1.57))]);
    let glass = sheet([v(0.745, 0.965, 0.89), v(-0.745, 0.965, 0.89), v(-0.575, 1.395, 0.12), v(0.575, 1.395, 0.12)], 0.006);
    add("windscreen", Windscreen, 13.0, glass, &[("scuttle", bolted(9000.0), v(0.0, 0.89, 0.88))]);
    for (side, x) in [("left", 1.0f32), ("right", -1.0)] {
        let n = |part: &str| format!("{side} {part}");
        let wing = sheet([v(0.81 * x, 0.88, 0.95), v(0.72 * x, 0.70, 1.98), v(0.84 * x, 0.59, 1.95), v(0.86 * x, 0.60, 0.95)], 0.02);
        add(&n("wing"), Panel, 4.0, wing, &[("scuttle", SKIN, v(0.78 * x, 0.87, 0.95)), ("slam panel", SKIN, v(0.6 * x, 0.68, 1.93))]);
        // doors hang on the pillar ahead of them and latch to the one behind
        let hinge = Hold::Hinge { axis: Vec3::Y, limits: if x > 0.0 { (-1.15, 0.0) } else { (0.0, 1.15) }, force: 14000.0 };
        let latch = Hold::Catch { force: CATCH };
        let door = |front: f32, back: f32| sheet([v(0.84 * x, 0.89, front), v(0.84 * x, 0.89, back), v(0.86 * x, 0.35, back), v(0.86 * x, 0.35, front)], 0.05);
        add(&n("front door"), Panel, 24.0, door(0.88, -0.1), &[(&n("A pillar"), hinge, v(0.82 * x, 0.68, 0.88)), (&n("B pillar"), latch, v(0.82 * x, 0.70, -0.1))]);
        add(&n("rear door"), Panel, 20.0, door(-0.14, -0.98), &[(&n("B pillar"), hinge, v(0.82 * x, 0.68, -0.14)), (&n("C pillar"), latch, v(0.82 * x, 0.70, -1.0))]);
        let quarter = sheet([v(0.83 * x, 0.90, -1.04), v(0.72 * x, 0.91, -1.89), v(0.82 * x, 0.60, -2.01), v(0.86 * x, 0.60, -1.04)], 0.02);
        add(&n("quarter panel"), Panel, 9.0, quarter, &[(&n("C pillar"), SKIN, v(0.78 * x, 0.78, -1.1)), ("rear panel", SKIN, v(0.66 * x, 0.64, -1.98))]);
        let glass = sheet([v(0.81 * x, 0.93, 0.70), v(0.81 * x, 0.945, -0.11), v(0.63 * x, 1.32, -0.11), v(0.64 * x, 1.30, 0.04)], 0.004);
        add(&n("front window"), Window, 4.0, glass, &[(&n("front door"), bolted(1500.0), v(0.82 * x, 0.89, 0.3))]);
        let glass = sheet([v(0.81 * x, 0.95, -0.21), v(0.81 * x, 1.0, -1.19), v(0.62 * x, 1.33, -0.96), v(0.63 * x, 1.33, -0.21)], 0.004);
        add(&n("rear window"), Window, 3.5, glass, &[(&n("rear door"), Hold::Bond { force: 2600.0 }, v(0.75 * x, 1.11, -0.60))]);
        add(&n("headlamp"), Headlamp, 2.5, boxed(v(0.58 * x, 0.64, 2.00), v(0.16, 0.055, 0.05)), &[("slam panel", bolted(900.0), v(0.5 * x, 0.66, 1.96))]);
        add(&n("tail lamp"), TailLamp, 1.2, boxed(v(0.63 * x, 0.81, -1.97), v(0.16, 0.055, 0.04)), &[(&n("quarter panel"), bolted(900.0), v(0.72 * x, 0.81, -1.92))]);
        add(&n("front door card"), Plastic, 3.0, boxed(v(0.79 * x, 0.62, 0.38), v(0.012, 0.24, 0.42)), &[(&n("front door"), bolted(800.0), v(0.8 * x, 0.62, 0.38))]);
        add(&n("rear door card"), Plastic, 2.6, boxed(v(0.79 * x, 0.62, -0.56), v(0.012, 0.24, 0.36)), &[(&n("rear door"), bolted(800.0), v(0.8 * x, 0.62, -0.56))]);
        add(&n("mirror"), Plastic, 1.0, boxed(v(0.94 * x, 0.93, 0.66), v(0.08, 0.05, 0.04)), &[(&n("front door"), bolted(400.0), v(0.86 * x, 0.90, 0.66))]);
    }

    // what makes it go
    let mounts = [("left front rail", bolted(22000.0), v(0.46, 0.45, 1.36)), ("right front rail", bolted(22000.0), v(-0.46, 0.45, 1.36))];
    // [E] The block carries the starter, alternator, pumps and their brackets.
    add("engine block", Iron, 116.0, boxed(v(0.02, 0.47, 1.36), v(0.23, 0.18, 0.2)), &mounts);
    add("cylinder head", Aluminium, 20.0, boxed(v(0.02, 0.70, 1.36), v(0.21, 0.06, 0.15)), &[("engine block", bolted(60000.0), v(0.02, 0.65, 1.36))]);
    add("gearbox", Aluminium, 40.0, boxed(v(0.37, 0.44, 1.34), v(0.12, 0.14, 0.15)), &[("engine block", bolted(40000.0), v(0.25, 0.44, 1.36))]);
    // [E] Radiator assembly includes 7 kg of coolant and a 6 kg condenser/fan pack.
    add("radiator", Aluminium, 20.0, boxed(v(0.0, 0.48, 1.86), v(0.33, 0.19, 0.02)), &[("slam panel", bolted(2500.0), v(0.0, 0.66, 1.9))]);
    add("battery", Plastic, 17.0, boxed(v(0.6, 0.60, 1.5), v(0.07, 0.09, 0.12)), &[("left front rail", bolted(4000.0), v(0.5, 0.48, 1.5))]);
    add("exhaust manifold", Iron, 6.0, boxed(v(0.02, 0.48, 1.1), v(0.16, 0.05, 0.05)), &[("engine block", bolted(9000.0), v(0.02, 0.48, 1.16))]);
    let pipe = member(v(-0.2, 0.2, 0.75), v(-0.3, 0.22, -1.95), 0.03, 0.03);
    add("exhaust", Member, 16.0, pipe, &[("floor pan", bolted(9000.0), v(-0.2, 0.24, 0.2)), ("boot floor", bolted(9000.0), v(-0.3, 0.36, -1.7))]);
    // [E] A 5 kg tank and fittings plus 25 L of petrol at roughly 0.75 kg/L.
    add("fuel tank", Plastic, 24.0, boxed(v(0.12, 0.26, -0.82), v(0.36, 0.08, 0.22)), &[("floor pan", bolted(14000.0), v(0.12, 0.3, -0.8))]);

    // [E] The front cradle, sump with oil, steering gear and halfshafts are separate load paths.
    add("front subframe", Member, 24.0, boxed(v(0.0, 0.29, 1.30), v(0.53, 0.04, 0.23)), &[("floor pan", bolted(120000.0), v(0.0, 0.30, 0.96)), ("bulkhead", bolted(120000.0), v(0.0, 0.31, 0.94))]);
    add("sump", Aluminium, 7.0, boxed(v(0.02, 0.28, 1.36), v(0.20, 0.035, 0.16)), &[("engine block", bolted(15000.0), v(0.02, 0.31, 1.36))]);
    add("steering rack", Member, 8.0, boxed(v(0.0, 0.36, 1.10), v(0.52, 0.035, 0.04)), &[("front subframe", bolted(18000.0), v(0.0, 0.33, 1.10))]);
    for (name, x) in [("left driveshaft", 0.46), ("right driveshaft", -0.28)] {
        let shaft = member(v(x - 0.19, 0.36, 1.32), v(x + 0.19, 0.34, 1.32), 0.018, 0.018);
        add(name, Member, 4.5, shaft, &[("gearbox", bolted(22000.0), v(x, 0.35, 1.32))]);
    }

    // [E] The lines are separate from the fluids and can break at their end fittings.
    add("fuel line", Member, 0.4, member(v(0.34, 0.24, -0.69), v(0.34, 0.25, 1.20), 0.008, 0.008), &[("floor pan", bolted(3500.0), v(0.34, 0.24, 0.0)), ("fuel tank", bolted(1500.0), v(0.34, 0.24, -0.69))]);
    for (name, x, end) in [("left brake line", 0.52, -1.16), ("right brake line", -0.52, -1.16)] {
        let hose = member(v(x, 0.26, end), v(x, 0.30, 1.29), 0.008, 0.008);
        add(name, Member, 0.3, hose, &[("floor pan", bolted(3000.0), v(x, 0.27, 0.0)), ("front subframe", bolted(1500.0), v(x, 0.30, 1.29))]);
    }
    add("spare wheel", Plastic, 13.0, boxed(v(0.0, 0.44, -1.63), v(0.26, 0.05, 0.26)), &[("boot floor", bolted(10000.0), v(0.0, 0.40, -1.63))]);

    // what's inside
    // [E] Carpet includes the floor's sound insulation. The dash includes HVAC and the
    // wiring estimate is assigned to the scuttle, where the main loom crosses the car.
    add("carpet", Carpet, 19.0, boxed(v(0.0, 0.33, -0.05), v(0.7, 0.008, 0.9)), &[("floor pan", bolted(4000.0), v(0.0, 0.32, 0.0))]);
    add("dashboard", Plastic, 29.0, boxed(v(0.0, 0.78, 0.68), v(0.68, 0.10, 0.15)), &[("bulkhead", bolted(12000.0), v(0.0, 0.78, 0.9))]);
    add("instruments", Plastic, 1.5, boxed(v(-0.36, 0.90, 0.63), v(0.17, 0.05, 0.08)), &[("dashboard", bolted(1200.0), v(-0.36, 0.87, 0.66))]);
    let column = member(v(-0.36, 0.69, 0.8), v(-0.36, 0.83, 0.45), 0.02, 0.02);
    add("steering column", Member, 6.0, column, &[("dashboard", Hold::Weld { force: 9000.0, torque: 600.0 }, v(-0.36, 0.74, 0.7))]);
    let tilt = Quat::from_rotation_x(-0.4);
    let rim = (0..10).flat_map(|i| [0.012, -0.012].map(|z| v(-0.36, 0.84, 0.43) + tilt * v((i as f32 * TAU / 10.0).cos() * 0.18, (i as f32 * TAU / 10.0).sin() * 0.18, z)));
    add("steering wheel", Leather, 2.2, rim.collect(), &[("steering column", bolted(5000.0), v(-0.36, 0.83, 0.45))]);
    add("pedals", Aluminium, 3.0, boxed(v(-0.36, 0.46, 0.82), v(0.13, 0.05, 0.02)), &[("bulkhead", bolted(3000.0), v(-0.36, 0.58, 0.9))]);
    add("gear lever", Leather, 1.0, member(v(0.0, 0.34, 0.35), v(0.0, 0.60, 0.3), 0.018, 0.018), &[("floor pan", bolted(900.0), v(0.0, 0.33, 0.35))]);
    let recline = Hold::Weld { force: 16000.0, torque: 1800.0 };
    for (whose, x) in [("passenger's", 0.36f32), ("driver's", -0.36)] {
        let n = |part: &str| format!("{whose} {part}");
        add(&n("seat"), Leather, 14.0, boxed(v(x, 0.46, 0.08), v(0.24, 0.09, 0.25)), &[("floor pan", bolted(20000.0), v(x, 0.34, 0.08))]);
        add(&n("seat back"), Leather, 11.0, member(v(x, 0.50, -0.18), v(x, 0.98, -0.32), 0.23, 0.06), &[(&n("seat"), recline, v(x, 0.52, -0.18))]);
        add(&n("headrest"), Leather, 1.4, boxed(v(x, 1.09, -0.34), v(0.12, 0.08, 0.045)), &[(&n("seat back"), bolted(1800.0), v(x, 1.00, -0.33))]);
    }
    add("rear seat", Leather, 16.0, boxed(v(0.0, 0.45, -0.72), v(0.62, 0.09, 0.24)), &[("floor pan", bolted(20000.0), v(0.0, 0.34, -0.72))]);
    add("rear seat back", Leather, 18.0, member(v(0.0, 0.48, -0.98), v(0.0, 0.94, -1.12), 0.62, 0.06), &[("boot floor", recline, v(0.0, 0.42, -1.04))]);

    // suspension: an arm to each hub, and at the front the hub turns to steer
    for (side, x) in [("left", 1.0f32), ("right", -1.0)] {
        for (end, end_i, z, pivot_at) in [("front", 0usize, AXLES[0], AXLES[0] - ARM), ("rear", 1usize, AXLES[1], AXLES[1] + ARM)] {
            let track = HATCH_LAYOUT.half_track[end_i];
            let (arm, hub) = (format!("{side} {end} arm"), format!("{side} {end} hub"));
            let (pivot, at) = (v(track * 0.8 * x, TYRE, pivot_at), v(track * 0.86 * x, TYRE, z));
            // on the floor, as if by a subframe: hung off a rail, the wheel's weight twists it over. Both are
            // broad, because the lighter a part is to turn the softer the solver's joints hold it
            // [E] Rear links and brakes carry less mass. Including the modelled share of
            // the arm, the front and rear corners are about 41 and 33 kg unsprung.
            let (mass, width, depth) = if end == "front" { (16.0, 0.13, 0.03) } else { (10.0, 0.18, 0.045) };
            add(&arm, Member, mass, member(pivot, at, width, depth), &[("floor pan", Hold::Arm, pivot)]);
            // steering about the middle of the tyre, so driving the wheel doesn't turn it
            let (hold, about) = if end == "front" { (Hold::Steer, v(track * x, TYRE, z)) } else { (bolted(30000.0), at) };
            add(&hub, Iron, if end == "front" { 18.0 } else { 12.0 }, boxed(at, v(0.05, 0.15, 0.15)), &[(&arm, hold, about)]);
        }
    }
    all
}

/// A balanced two-door rear-drive sport coupe (~4.49 m, 2.73 m wheelbase, 1.54/1.55 m track).
fn coupe_parts() -> Vec<PartSpec> {
    use Stuff::*;
    let v = Vec3::new;
    let mut all: Vec<PartSpec> = Vec::new();
    let mut add = |name: &str, stuff, mass, corners, on: &[(&str, Hold, Vec3)]| {
        all.push(PartSpec { name: name.into(), stuff, mass, corners, on: on.iter().map(|&(n, hold, at)| (n.into(), hold, at)).collect() });
    };
    let fold = |force, room| Hold::Fold { force, room };
    let shell = |at| [("floor pan", SHELL, at)];
    let opens_up = Hold::Hinge { axis: Vec3::X, limits: (-1.2, 0.0), force: 8000.0 };
    let boot_hinge = Hold::Hinge { axis: Vec3::X, limits: (0.0, 1.4), force: 8000.0 };
    let catch = |force| Hold::Catch { force };

    add("floor pan", Member, 90.0, boxed(COUPE_LAYOUT.floor, v(0.74, 0.045, 1.02)), &[]);
    add("bulkhead", Member, 40.0, boxed(v(0.0, 0.56, 0.78), v(0.74, 0.28, 0.04)), &[("floor pan", SHELL, v(0.0, 0.29, 0.78)), ("left sill", SHELL, v(0.72, 0.33, 0.78)), ("right sill", SHELL, v(-0.72, 0.33, 0.78)), ("transmission tunnel", SHELL, v(0.0, 0.38, 0.80))]);
    add("scuttle", Shell, 18.0, boxed(v(0.0, 0.87, 0.74), v(0.78, 0.04, 0.08)), &[("bulkhead", SHELL, v(0.0, 0.83, 0.76))]);
    add("rear bulkhead", Member, 14.0, boxed(v(0.0, 0.54, -0.82), v(0.72, 0.27, 0.04)), &shell(v(0.0, 0.29, -0.82)));
    add("transmission tunnel", Member, 26.0, boxed(v(0.0, 0.34, 0.0), v(0.14, 0.095, 0.92)), &shell(v(0.0, 0.28, 0.0)));
    add("windscreen header", Shell, 8.0, boxed(v(0.0, 1.35, 0.14), v(0.58, 0.015, 0.03)),
        &[("left A pillar", SHELL, v(0.59, 1.35, 0.14)), ("right A pillar", SHELL, v(-0.59, 1.35, 0.14))]);
    add("rear header", Shell, 8.0, boxed(v(0.0, 1.34, -0.88), v(0.56, 0.015, 0.03)),
        &[("left C pillar", SHELL, v(0.58, 1.34, -0.88)), ("right C pillar", SHELL, v(-0.58, 1.34, -0.88))]);
    add("boot floor", Member, 26.0, boxed(v(0.0, 0.38, -1.55), v(0.64, 0.03, 0.58)), &shell(v(0.0, 0.30, -1.00)));
    add("rear panel", Shell, 12.0, boxed(v(0.0, 0.74, -2.30), v(0.70, 0.19, 0.025)), &[("boot floor", SHELL, v(0.0, 0.42, -2.10))]);

    for (side, x) in [("left", 1.0f32), ("right", -1.0)] {
        let n = |part: &str| format!("{side} {part}");
        add(&n("sill"), Shell, 24.0, boxed(v(0.79 * x, 0.29, -0.02), v(0.06, 0.08, 1.00)), &shell(v(0.73 * x, 0.26, -0.02)));
        add(&n("A pillar"), Shell, 12.0, member(v(0.77 * x, 0.87, 0.72), v(0.60 * x, 1.35, 0.14), 0.025, 0.032),
            &[("scuttle", SHELL, v(0.77 * x, 0.87, 0.73))]);
        add(&n("B pillar"), Shell, 14.0, member(v(0.79 * x, 0.34, -0.58), v(0.62 * x, 1.34, -0.58), 0.025, 0.045),
            &[(&n("sill"), SHELL, v(0.79 * x, 0.34, -0.58)), (&n("roof rail"), SHELL, v(0.62 * x, 1.34, -0.58))]);
        add(&n("C pillar"), Shell, 18.0, member(v(0.79 * x, 0.88, -1.69), v(0.59 * x, 1.31, -1.11), 0.03, 0.05),
            &[("boot floor", SHELL, v(0.70 * x, 0.44, -1.28))]);
        add(&n("roof rail"), Shell, 8.0, member(v(0.60 * x, 1.35, 0.14), v(0.59 * x, 1.34, -0.90), 0.03, 0.025),
            &[(&n("A pillar"), SHELL, v(0.60 * x, 1.35, 0.14)), (&n("C pillar"), SHELL, v(0.59 * x, 1.34, -0.90))]);
        add(&n("front rail"), Member, 28.0, member(v(0.44 * x, 0.40, 0.78), v(0.48 * x, 0.40, 1.66), 0.038, 0.05),
            &[("bulkhead", fold(110_000.0, 0.25), v(0.44 * x, 0.40, 0.78))]);
        add(&n("crush can"), Member, 20.0, member(v(0.48 * x, 0.40, 1.66), v(0.44 * x, 0.40, 2.10), 0.036, 0.045),
            &[(&n("front rail"), fold(70_000.0, 0.40), v(0.48 * x, 0.40, 1.66))]);
        add(&n("rear rail"), Member, 11.0, member(v(0.46 * x, 0.35, -0.82), v(0.46 * x, 0.38, -2.10), 0.04, 0.05),
            &[("floor pan", RAIL, v(0.46 * x, 0.30, -0.82)), ("boot floor", SKIN, v(0.46 * x, 0.38, -1.70))]);

        let wing = sheet([v(0.80 * x, 0.87, 0.73), v(0.70 * x, 0.70, 2.13), v(0.85 * x, 0.60, 2.11), v(0.86 * x, 0.60, 0.73)], 0.02);
        add(&n("wing"), Panel, 5.0, wing, &[("scuttle", SKIN, v(0.78 * x, 0.86, 0.73)), ("slam panel", SKIN, v(0.62 * x, 0.66, 2.04))]);
        let hinge = Hold::Hinge { axis: Vec3::Y, limits: if x > 0.0 { (-1.15, 0.0) } else { (0.0, 1.15) }, force: 14000.0 };
        let door = sheet([v(0.84 * x, 0.88, 0.70), v(0.84 * x, 0.89, -0.58), v(0.86 * x, 0.34, -0.58), v(0.86 * x, 0.34, 0.70)], 0.05);
        add(&n("front door"), Panel, 29.0, door, &[(&n("A pillar"), hinge, v(0.82 * x, 0.66, 0.70)), (&n("B pillar"), catch(CATCH), v(0.82 * x, 0.68, -0.58))]);
        let glass = sheet([v(0.81 * x, 0.93, 0.39), v(0.81 * x, 0.94, -0.51), v(0.63 * x, 1.27, -0.51), v(0.64 * x, 1.245, -0.15)], 0.004);
        add(&n("front window"), Window, 5.0, glass, &[(&n("front door"), bolted(2200.0), v(0.82 * x, 0.89, 0.08))]);
        let quarter = sheet([v(0.83 * x, 0.89, -0.60), v(0.72 * x, 0.89, -2.14), v(0.83 * x, 0.59, -2.14), v(0.86 * x, 0.59, -0.60)], 0.02);
        add(&n("quarter panel"), Panel, 16.0, quarter, &[(&n("B pillar"), SKIN, v(0.81 * x, 0.84, -0.60)), ("rear panel", SKIN, v(0.70 * x, 0.64, -2.10))]);
        let qglass = sheet([v(0.81 * x, 0.94, -0.61), v(0.80 * x, 0.945, -1.17), v(0.60 * x, 1.25, -0.97), v(0.61 * x, 1.27, -0.61)], 0.004);
        add(&n("rear quarter window"), Window, 3.0, qglass, &[(&n("C pillar"), Hold::Bond { force: 2400.0 }, v(0.73 * x, 1.08, -0.90))]);
        add(&n("headlamp"), Headlamp, 2.6, boxed(v(0.58 * x, 0.64, 2.13), v(0.16, 0.055, 0.06)), &[("slam panel", bolted(900.0), v(0.52 * x, 0.65, 2.06))]);
        add(&n("tail lamp"), TailLamp, 1.4, boxed(v(0.60 * x, 0.78, -2.14), v(0.18, 0.065, 0.04)), &[(&n("quarter panel"), bolted(900.0), v(0.68 * x, 0.78, -2.10))]);
        add(&n("front door card"), Plastic, 3.5, boxed(v(0.79 * x, 0.61, 0.06), v(0.015, 0.23, 0.56)), &[(&n("front door"), bolted(800.0), v(0.80 * x, 0.61, 0.06))]);
        add(&n("mirror"), Plastic, 1.1, boxed(v(0.94 * x, 0.92, 0.52), v(0.08, 0.05, 0.04)), &[(&n("front door"), bolted(400.0), v(0.84 * x, 0.88, 0.52))]);
    }

    let cans = |hold, y| [("left crush can", hold, v(0.44, y, 2.08)), ("right crush can", hold, v(-0.44, y, 2.08))];
    add("front bumper beam", Member, 12.0, boxed(v(0.0, 0.41, 2.13), v(0.56, 0.05, 0.025)), &cans(RAIL, 0.40));
    add("slam panel", Member, 9.0, boxed(v(0.0, 0.62, 2.04), v(0.40, 0.025, 0.035)), &cans(SKIN, 0.60));
    let roof = sheet([v(0.59, 1.36, 0.14), v(-0.59, 1.36, 0.14), v(-0.58, 1.35, -0.90), v(0.58, 1.35, -0.90)], 0.02);
    add("roof", Panel, 14.0, roof, &[("left roof rail", SKIN, v(0.59, 1.35, -0.38)), ("right roof rail", SKIN, v(-0.59, 1.35, -0.38))]);
    let bonnet = sheet([v(0.78, 0.88, 0.75), v(-0.78, 0.88, 0.75), v(-0.70, 0.70, 2.14), v(0.70, 0.70, 2.14)], 0.02);
    add("bonnet", Panel, 18.0, bonnet, &[("scuttle", opens_up, v(0.0, 0.88, 0.75)), ("slam panel", catch(5000.0), v(0.0, 0.69, 2.08))]);
    let deck = sheet([v(0.71, 0.97, -1.69), v(-0.71, 0.97, -1.69), v(-0.68, 0.95, -2.28), v(0.68, 0.95, -2.28)], 0.02);
    add("boot lid", Panel, 15.0, deck, &[("rear bulkhead", boot_hinge, v(0.0, 0.86, -1.48)), ("rear panel", catch(9000.0), v(0.0, 0.80, -2.12))]);
    add("front bumper", Plastic, 7.0, boxed(v(0.0, 0.44, 2.18), v(0.84, 0.21, 0.04)), &[("front bumper beam", bolted(3000.0), v(0.0, 0.42, 2.14))]);
    add("rear bumper", Plastic, 7.0, boxed(v(0.0, 0.43, -2.18), v(0.83, 0.20, 0.04)), &[("rear panel", bolted(3000.0), v(0.0, 0.48, -2.14))]);
    let glass = sheet([v(0.72, 0.88, 0.73), v(-0.72, 0.88, 0.73), v(-0.57, 1.34, 0.15), v(0.57, 1.34, 0.15)], 0.006);
    add("windscreen", Windscreen, 13.0, glass, &[("scuttle", bolted(9000.0), v(0.0, 0.88, 0.73))]);
    let rglass = sheet([v(0.56, 1.33, -0.92), v(-0.56, 1.33, -0.92), v(-0.64, 0.90, -1.48), v(0.64, 0.90, -1.48)], 0.004);
    add("rear window", Window, 9.0, rglass, &[("rear header", Hold::Bond { force: 4500.0 }, v(0.0, 1.32, -0.93))]);

    add("front subframe", Member, 18.0, boxed(v(0.0, 0.29, 1.24), v(0.56, 0.042, 0.24)), &shell(v(0.0, 0.27, 0.96)));
    add("rear subframe", Member, 26.0, boxed(v(0.0, 0.29, -1.35), v(0.56, 0.042, 0.24)), &shell(v(0.0, 0.28, -1.04)));
    add("engine block", Iron, 128.0, boxed(v(0.0, 0.47, 1.22), v(0.24, 0.18, 0.34)), &[("front subframe", bolted(46000.0), v(0.0, 0.33, 1.22))]);
    add("cylinder head", Aluminium, 28.0, boxed(v(0.0, 0.68, 1.22), v(0.21, 0.065, 0.32)), &[("engine block", bolted(60000.0), v(0.0, 0.65, 1.22))]);
    add("sump", Aluminium, 8.0, boxed(v(0.0, 0.26, 1.22), v(0.19, 0.035, 0.26)), &[("engine block", bolted(15000.0), v(0.0, 0.30, 1.22))]);
    add("gearbox", Aluminium, 44.0, boxed(v(0.0, 0.36, 0.56), v(0.14, 0.13, 0.28)), &[("engine block", bolted(40000.0), v(0.0, 0.38, 0.86)), ("transmission tunnel", bolted(14000.0), v(0.0, 0.38, 0.40))]);
    add("propeller shaft", Member, 10.0, member(v(0.0, 0.30, 0.28), v(0.0, 0.30, -1.24), 0.032, 0.032),
        &[("gearbox", bolted(20000.0), v(0.0, 0.30, 0.28)), ("differential", bolted(20000.0), v(0.0, 0.30, -1.24))]);
    add("differential", Iron, 34.0, boxed(v(0.0, 0.35, -1.35), v(0.18, 0.12, 0.16)), &[("rear subframe", bolted(34000.0), v(0.0, 0.30, -1.35))]);
    add("radiator", Aluminium, 16.0, boxed(v(0.0, 0.46, 1.94), v(0.38, 0.19, 0.02)), &[("slam panel", bolted(2500.0), v(0.0, 0.64, 2.00))]);
    add("battery", Plastic, 18.0, boxed(v(0.48, 0.48, -1.85), v(0.12, 0.09, 0.10)), &[("boot floor", bolted(4000.0), v(0.48, 0.40, -1.85))]);
    add("steering rack", Member, 9.0, boxed(v(0.0, 0.36, 1.18), v(0.54, 0.032, 0.038)), &[("front subframe", bolted(18000.0), v(0.0, 0.32, 1.18))]);
    add("exhaust", Member, 19.0, member(v(-0.24, 0.21, 0.90), v(-0.34, 0.23, -2.14), 0.036, 0.034),
        &[("floor pan", bolted(9000.0), v(-0.26, 0.25, 0.0)), ("boot floor", bolted(9000.0), v(-0.34, 0.33, -1.85))]);
    add("fuel tank", Plastic, 28.0, boxed(v(0.0, 0.34, -1.04), v(0.50, 0.11, 0.20)), &[("floor pan", bolted(14000.0), v(0.0, 0.30, -0.96))]);
    add("fuel line", Member, 0.4, member(v(0.28, 0.24, -0.92), v(0.28, 0.25, 1.24), 0.008, 0.008),
        &[("floor pan", bolted(3500.0), v(0.28, 0.24, 0.0)), ("fuel tank", bolted(1500.0), v(0.28, 0.28, -0.92))]);

    for (side, x) in [("left", 1.0f32), ("right", -1.0)] {
        add(&format!("{side} driveshaft"), Member, 5.0, member(v(0.15 * x, 0.33, -1.35), v(0.68 * x, 0.33, -1.35), 0.020, 0.020),
            &[("differential", bolted(24000.0), v(0.15 * x, 0.33, -1.35))]);
        add(&format!("{side} brake line"), Member, 0.3, member(v(0.54 * x, 0.26, -1.30), v(0.54 * x, 0.29, 1.32), 0.008, 0.008),
            &[("floor pan", bolted(3000.0), v(0.54 * x, 0.27, 0.0)), ("front subframe", bolted(1500.0), v(0.54 * x, 0.29, 1.32))]);
        for (axle, end) in ["front", "rear"].into_iter().enumerate() {
            let z = COUPE_LAYOUT.axles[axle];
            let track = COUPE_LAYOUT.half_track[axle] * x;
            let y = COUPE_LAYOUT.radius;
            let pivot = v(0.8 * track, y, z + if axle == 0 { -ARM } else { ARM });
            let hub_at = v(0.86 * track, y, z);
            let arm = format!("{side} {end} arm");
            add(&arm, Member, if axle == 0 { 17.0 } else { 12.0 }, member(pivot, hub_at, 0.13, 0.035), &[("floor pan", Hold::Arm, pivot)]);
            let (hold, anchor) = if axle == 0 { (Hold::Steer, v(track, y, z)) } else { (bolted(32000.0), hub_at) };
            add(&format!("{side} {end} hub"), Iron, if axle == 0 { 18.0 } else { 15.0 },
                boxed(hub_at, v(0.055, 0.14, 0.14)), &[(&arm, hold, anchor)]);
        }
    }

    add("carpet", Carpet, 19.0, boxed(v(0.0, 0.30, -0.02), v(0.70, 0.008, 0.94)), &[("floor pan", bolted(4000.0), v(0.0, 0.29, 0.0))]);
    add("dashboard", Plastic, 24.0, boxed(v(0.0, 0.77, 0.56), v(0.68, 0.10, 0.14)), &[("bulkhead", bolted(12000.0), v(0.0, 0.77, 0.76))]);
    add("instruments", Plastic, 1.8, boxed(v(-0.36, 0.89, 0.50), v(0.17, 0.05, 0.07)), &[("dashboard", bolted(1200.0), v(-0.36, 0.86, 0.53))]);
    add("steering column", Member, 6.0, member(v(-0.36, 0.68, 0.68), v(-0.36, 0.83, 0.34), 0.02, 0.02),
        &[("dashboard", Hold::Weld { force: 9000.0, torque: 600.0 }, v(-0.36, 0.73, 0.58))]);
    let tilt = Quat::from_rotation_x(-0.4);
    let rim = (0..10).flat_map(|i| [0.012, -0.012].map(|z| v(-0.36, 0.84, 0.32) + tilt * v((i as f32 * TAU / 10.0).cos() * 0.18, (i as f32 * TAU / 10.0).sin() * 0.18, z)));
    add("steering wheel", Leather, 2.2, rim.collect(), &[("steering column", bolted(5000.0), v(-0.36, 0.83, 0.34))]);
    add("pedals", Aluminium, 3.2, boxed(v(-0.36, 0.45, 0.70), v(0.13, 0.05, 0.02)), &[("bulkhead", bolted(3000.0), v(-0.36, 0.56, 0.76))]);
    add("gear lever", Leather, 1.1, member(v(0.0, 0.38, 0.24), v(0.0, 0.62, 0.20), 0.018, 0.018),
        &[("transmission tunnel", bolted(900.0), v(0.0, 0.38, 0.24))]);
    let recline = Hold::Weld { force: 16000.0, torque: 1800.0 };
    for (whose, x) in [("passenger's", 0.36f32), ("driver's", -0.36)] {
        let n = |part: &str| format!("{whose} {part}");
        add(&n("seat"), Leather, 15.0, boxed(v(x, 0.43, -0.04), v(0.24, 0.09, 0.25)), &[("floor pan", bolted(20000.0), v(x, 0.30, -0.04))]);
        add(&n("seat back"), Leather, 12.0, member(v(x, 0.48, -0.29), v(x, 0.96, -0.44), 0.23, 0.06), &[(&n("seat"), recline, v(x, 0.50, -0.29))]);
        add(&n("headrest"), Leather, 1.5, boxed(v(x, 1.07, -0.46), v(0.12, 0.08, 0.045)), &[(&n("seat back"), bolted(1800.0), v(x, 0.98, -0.45))]);
    }
    add("rear seat", Leather, 18.0, boxed(v(0.0, 0.43, -0.96), v(0.60, 0.09, 0.24)), &[("floor pan", bolted(20000.0), v(0.0, 0.30, -0.94))]);
    add("rear seat back", Leather, 20.0, member(v(0.0, 0.48, -1.20), v(0.0, 0.92, -1.34), 0.60, 0.06), &[("boot floor", recline, v(0.0, 0.42, -1.24))]);
    all
}

/// A car someone can drive, or crash.
pub struct Car {
    layout: Layout,
    pub parts: Vec<CarPart>,
    /// Front left and right, then rear.
    pub wheels: [ObjectId; 4],
    /// 0 to 1, or less than 0 in reverse.
    pub throttle: f32,
    pub brake: f32,
    /// -1 to 1, left being positive.
    pub steer: f32,
    pub drive_controls: DriveControls,
    driving: Driving,
    mechanical: damage::Mechanical,
    wheel_appearance: [(u8, u8); 4],
    skids: [Option<(BodyHandle, Vec3)>; 4],
    brake_appearance: [u8; 4],
    /// Its locks, key and wiring.
    pub ignition: Ignition,
    pub doors: Vec<Door>,
    arms: [JointHandle; 4],
    steering: [JointHandle; 2],
    /// The whole car doesn't collide with itself, or with whoever's sat in it.
    pub(crate) group: u32,
    /// Seconds it's been at rest.
    still: f32,
    /// Its sound parts as one stiff body, for as long as nothing has hit it hard.
    bound: Option<GroupHandle>,
    /// Seconds since anything in it moved against the rest.
    calm: f32,
    settling: Vec<(BodyHandle, Vec3, Vec3, Quat)>,
}

/// A door on its hinge and catch.
pub struct Door {
    /// Which part it is, and its window.
    part: usize,
    window: usize,
    pub name: String,
    pub open: bool,
    /// Where the catch holds it, on the pillar and on the door, and what it takes to burst it.
    catch: (BodyHandle, Vec3, Vec3),
    /// Which way it swings out, rad.
    out: f32,
}

/// One part of a car, as built.
pub struct CarPart {
    pub name: String,
    pub stuff: Stuff,
    pub mass: f32,
    pub object: ObjectId,
    joints: Vec<JointHandle>,
}

/// What's happened to a part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Damage {
    None,
    Dented,
    Cracked,
    Loose,
    TornOff,
    Destroyed,
}

impl Car {
    /// What's happened to each part.
    pub fn damage<'a>(&'a self, ctx: &'a Context) -> impl Iterator<Item = (&'a CarPart, Damage)> + 'a {
        self.parts.iter().map(move |p| {
            let held = p.joints.iter().filter(|&&j| ctx.world.joint(j).is_some()).count();
            let damage = match ctx.objects.get(p.object) {
                None => Damage::Destroyed,
                Some(_) if held == 0 && !p.joints.is_empty() => Damage::TornOff,
                Some(_) if held < p.joints.len() => Damage::Loose,
                Some(o) if o.cracked.is_some() => Damage::Cracked,
                Some(o) if o.hardened > 0.0 => Damage::Dented,
                Some(_) => Damage::None,
            };
            (p, damage)
        })
    }

    /// Each damaged part, in words.
    pub fn damage_report(&self, ctx: &Context) -> Vec<String> {
        let words = |damage| match damage {
            Damage::None => None,
            Damage::Dented => Some("dented"),
            Damage::Cracked => Some("cracked"),
            Damage::Loose => Some("hanging loose"),
            Damage::TornOff => Some("torn off"),
            Damage::Destroyed => Some("destroyed"),
        };
        self.damage(ctx).filter_map(|(p, d)| Some(format!("{} {}", p.name, words(d)?))).collect()
    }

    /// Whether the engine can run with ignition and starter power available.
    pub fn runs(&self, ctx: &Context) -> bool {
        let faults = self.mechanical.faults(&self.parts, &ctx.world, &ctx.objects);
        faults.engine_intact && !faults.fuel_feed_cut && self.driving.engine_available()
    }
}

/// Works a car's door: unlocked, or reached through its broken window, it swings open, or shut again.
/// Returns whether it would.
pub fn use_door(ctx: &mut Context, car: usize, door: usize) -> bool {
    let built = &ctx.cars[car];
    let d = &built.doors[door];
    let part = &built.parts[d.part];
    let Some(body) = ctx.objects.get(part.object).and_then(|o| o.body) else { return false };
    let smashed = ctx.objects.get(built.parts[d.window].object).is_none();
    let Some(&hinge) = part.joints.first().filter(|&&j| ctx.world.joint(j).is_some()) else { return false };
    if !d.open && built.ignition.locked && !smashed {
        return false;
    }
    let (open, out, part) = (!d.open, d.out, d.part);
    if let Some(group) = ctx.cars[car].bound {
        ctx.world.unbind(group);
    }
    if open {
        for joint in ctx.cars[car].parts[part].joints.split_off(1) {
            ctx.world.remove_joint(joint);
        }
    }
    ctx.cars[car].doors[door].open = open;
    if let Some(b) = ctx.world.body_mut(body) {
        b.wake();
    }
    // a hand's push on a 24 kg door, and the check strap that stops it swinging back
    ctx.world.drive(hinge, Quat::from_rotation_y(if open { out } else { 0.0 }), [30.0; 2]);
    true
}

/// Doors pushed to catch again once they meet the pillar.
fn catch_doors(ctx: &mut Context, car: usize) {
    for d in 0..ctx.cars[car].doors.len() {
        let door = &ctx.cars[car].doors[d];
        let part = &ctx.cars[car].parts[door.part];
        if door.open || part.joints.len() != 1 {
            continue;
        }
        let (pillar, on_pillar, on_door) = door.catch;
        let Some(body) = ctx.objects.get(part.object).and_then(|o| o.body) else { continue };
        let (Some(p), Some(b)) = (ctx.world.body(pillar), ctx.world.body(body)) else { continue };
        let at = p.to_world(on_pillar);
        if at.distance(b.to_world(on_door)) < 0.02 {
            if let Some(joint) = ctx.world.add_joint(pillar, body, JointDesc::ball(at).breakable(CATCH)) {
                let part = ctx.cars[car].doors[d].part;
                ctx.cars[car].parts[part].joints.push(joint);
            }
        }
    }
}

/// A part's body, where its corners put it.
fn part_body(spec: &PartSpec, ground: Vec3, turn: Quat) -> Body {
    let (hull, center) = Hull::from_points(&spec.corners).unwrap_or_else(|| panic!("the {} isn't solid", spec.name)).centered();
    let density = spec.mass / hull.volume();
    let mut body = Body::new_dynamic(Shape::Hull(Arc::new(hull)), density).with_position(ground + turn * center).with_friction(0.5);
    body.angular_damping = 0.8;
    body
}

fn joint_for(hold: Hold, anchor: Vec3, turn: Quat) -> JointDesc {
    match hold {
        Hold::Weld { force, torque } => JointDesc::weld(anchor).breakable(force).plastic(torque, 1.2),
        Hold::Fold { force, room } => JointDesc::weld(anchor).crushes(force, room).breakable(force * 3.0).plastic(3500.0, 1.2),
        Hold::Bolt { force } => JointDesc::weld(anchor).breakable(force).breakable_torque(force * 0.3),
        Hold::Bond { force } => JointDesc::weld(anchor).breakable(force),
        Hold::Hinge { axis, limits, force } => JointDesc::hinge(anchor, turn * axis).limits(limits.0, limits.1).breakable(force),
        Hold::Catch { force } => JointDesc::ball(anchor).breakable(force),
        Hold::Arm => JointDesc::hinge(anchor, turn * Vec3::X).limits(-TRAVEL / ARM, TRAVEL / ARM).damping(DAMPER * ARM * ARM).crushes(ARM_BENDS, 0.3).breakable(MOUNT),
        Hold::Steer => JointDesc::hinge(anchor, turn * Vec3::Y).limits(-0.6, 0.6).breakable(MOUNT),
        Hold::Axle => JointDesc::hinge(anchor, turn * Vec3::X).breakable(MOUNT),
    }
}

/// A car put together: each part's joints, in the order of `parts`.
struct Assembly {
    joints: Vec<Vec<JointHandle>>,
    axles: [JointHandle; 4],
}

/// Joins bodies already in the world, the parts' and then four wheels', into a car rolling at `speed`.
fn assemble(world: &mut World, specs: &[PartSpec], bodies: &[BodyHandle], ground: Vec3, facing: f32, speed: f32) -> Assembly {
    let turn = Quat::from_rotation_y(facing);
    let (bodies, wheels) = bodies.split_at(specs.len());
    let wheels: [BodyHandle; 4] = wheels.try_into().expect("a car has four wheels");
    // its own parts don't collide with each other, or every shut line would be a fight
    let group = COLLISION_GROUP | bodies[0].index() as u32;
    for &handle in bodies.iter().chain(&wheels) {
        let body = world.body_mut(handle).unwrap();
        body.collision_group = group;
        body.rotation = turn;
        body.linear_velocity = turn * Vec3::Z * speed;
        if wheels.contains(&handle) {
            let Shape::Sphere { radius } = body.shape else { unreachable!() };
            body.angular_velocity = turn * Vec3::X * (speed / radius);
            body.contact_hertz = 60.0;
        }
    }
    let part = |name: &str| bodies[specs.iter().position(|s| s.name == name).unwrap_or_else(|| panic!("the car has no {name}"))];
    let joints = specs
        .iter()
        .zip(bodies)
        .map(|(spec, &body)| {
            // a part is fixed to the first thing it's on and only pinned to any other: rigid joints in
            // a closed loop fight each other and shake the car to bits where it stands
            let hold = |k: usize, hold: Hold| match hold {
                Hold::Weld { force, .. } | Hold::Bolt { force } if k > 0 => Hold::Catch { force },
                _ => hold,
            };
            let joints = spec.on.iter().enumerate().map(|(k, (on, h, at))| (part(on), joint_for(hold(k, *h), ground + turn * *at, turn)));
            joints.filter_map(|(on, desc)| world.add_joint(on, body, desc)).collect()
        })
        .collect();
    let axles = std::array::from_fn(|i| {
        let wheel = wheels[i];
        let at = world.body(wheel).unwrap().position;
        world.add_joint(part(HUBS[i]), wheel, joint_for(Hold::Axle, at, turn)).unwrap()
    });
    Assembly { joints, axles }
}

/// The four wheels' bodies. A ball rolls smoothly where a faceted cylinder would shudder; only the
/// look is a wheel's.
fn wheel_bodies_for(ground: Vec3, turn: Quat, layout: Layout) -> [Body; 4] {
    let density = layout.wheel_mass / (4.0 / 3.0 * PI * layout.radius.powi(3));
    [(1.0, 0), (-1.0, 0), (1.0, 1), (-1.0, 1)].map(|(x, end): (f32, usize)| {
        let at = ground + turn * Vec3::new(layout.half_track[end] * x, layout.radius, layout.axles[end]);
        Body::new_dynamic(Shape::sphere(layout.radius), density).with_position(at).with_friction(1.0)
    })
}

fn arm_joints(specs: &[PartSpec], joints: &[Vec<JointHandle>], names: [&str; 4]) -> [JointHandle; 4] {
    names.map(|name| joints[specs.iter().position(|s| s.name == name).unwrap()][0])
}

const ARMS: [&str; 4] = ["left front arm", "right front arm", "left rear arm", "right rear arm"];
const HUBS: [&str; 4] = ["left front hub", "right front hub", "left rear hub", "right rear hub"];

/// A car standing on `ground` (under the middle of it), rolling forward at `speed` m/s. Returns its
/// index in `Context::cars`.
pub fn spawn_car(ctx: &mut Context, ground: Vec3, facing: f32, speed: f32) -> usize {
    spawn(ctx, ground, facing, speed, parts(), HATCH_LAYOUT)
}

/// Builds a two-seat, rear-drive roadster from individual jointed parts.
pub fn spawn_roadster(ctx: &mut Context, ground: Vec3, facing: f32, speed: f32) -> usize {
    spawn(ctx, ground, facing, speed, roadster::parts(), ROADSTER_LAYOUT)
}

/// Builds a rear-drive two-door sport coupe at `origin` facing `yaw` with paint `color`.
pub fn spawn_coupe(ctx: &mut Context, origin: Vec3, yaw: f32, color: Vec3) -> usize {
    let mut layout = COUPE_LAYOUT;
    layout.paint = Material::new(color, 0.08, 0.22, Surface::Paint);
    spawn(ctx, origin, yaw, 0.0, coupe_parts(), layout)
}

/// The coupe in its standard paint, already rolling at `speed` m/s.
pub fn spawn_coupe_moving(ctx: &mut Context, ground: Vec3, facing: f32, speed: f32) -> usize {
    spawn(ctx, ground, facing, speed, coupe_parts(), COUPE_LAYOUT)
}

/// The three cars the engine builds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CarModel {
    Hatchback,
    Roadster,
    Coupe,
}

/// A car as it stands, what shows from outside merged into one mesh in `paint`, on its wheels at the origin facing +Z, for
/// scenery that never moves. It's built as a real car then taken apart again, so call it once per model and colour and share the
/// result. The panels are meant to be drawn dented-tessellated, which is far finer than a parked car needs: each part is thinned
/// to a grid of `STILL_CELL` metres, which leaves a few thousand triangles.
pub fn still_car_mesh(ctx: &mut Context, model: CarModel, paint: Vec3) -> MeshData {
    let (specs, mut layout) = match model {
        CarModel::Hatchback => (parts(), HATCH_LAYOUT),
        CarModel::Roadster => (roadster::parts(), ROADSTER_LAYOUT),
        CarModel::Coupe => (coupe_parts(), COUPE_LAYOUT),
    };
    layout.paint = Material::new(paint, layout.paint.roughness, layout.paint.metallic, layout.paint.surface);
    let car = spawn(ctx, Vec3::ZERO, 0.0, 0.0, specs, layout);
    // (object, thinning cell, whether only its outward faces show)
    let mut seen: Vec<(ObjectId, f32, bool)> = Vec::new();
    for p in &ctx.cars[car].parts {
        let shell = matches!(p.stuff, Stuff::Panel | Stuff::Shell);
        let glass = matches!(p.stuff, Stuff::Windscreen | Stuff::Window | Stuff::Headlamp | Stuff::TailLamp);
        if shell || glass || p.name.contains("mirror") || p.name == "floor pan" || (p.name.contains("bumper") && !p.name.contains("beam")) {
            seen.push((p.object, if glass { 0.06 } else if p.name == "floor pan" { 0.3 } else { STILL_CELL }, shell || p.name.contains("bumper")));
        }
    }
    let mut merged = MeshData::default();
    // a wheel is a tyre and a rim: the real one's spokes and lug nuts are lost at this size
    let rim = Material::new(Vec3::new(0.62, 0.63, 0.65), 0.35, 1.0, Surface::Metal);
    let wheels = ctx.cars[car].wheels;
    for id in wheels {
        let Some(body) = ctx.objects.get(id).and_then(|o| o.body).and_then(|b| ctx.world.body(b)) else { continue };
        let mut wheel = tube(Vec3::new(-0.095, 0.0, 0.0), Vec3::new(0.095, 0.0, 0.0), layout.radius, layout.radius, 20, RUBBER);
        let face = |x: f32| tube(Vec3::new(x * 0.09, 0.0, 0.0), Vec3::new(x * 0.1, 0.0, 0.0), 0.2, 0.2, 20, rim);
        for mesh in [face(-1.0), face(1.0)] {
            let first = wheel.vertices.len() as u32;
            wheel.vertices.extend(mesh.vertices);
            wheel.indices.extend(mesh.indices.iter().map(|i| i + first));
        }
        let turn = Mat4::from_rotation_translation(body.rotation, body.position);
        let first = merged.vertices.len() as u32;
        merged.vertices.extend(wheel.vertices.into_iter().map(|mut v| {
            v.position = turn.transform_point3(Vec3::from(v.position)).to_array();
            v.rest = v.position;
            v.normal = turn.transform_vector3(Vec3::from(v.normal)).to_array();
            v
        }));
        merged.indices.extend(wheel.indices.iter().map(|i| i + first));
    }
    for (id, cell, outward) in seen {
        let Some(object) = ctx.objects.get(id) else { continue };
        let Some(body) = object.body.and_then(|b| ctx.world.body(b)) else { continue };
        let mesh = match &object.dent {
            Some(dent) => dent.mesh.clone(),
            None => match ctx.renderer.mesh_data(object.mesh) {
                Some(mesh) => mesh,
                None => continue,
            },
        };
        let turn = Mat4::from_rotation_translation(body.rotation, body.position);
        let mut placed = mesh;
        for v in &mut placed.vertices {
            v.position = turn.transform_point3(Vec3::from(v.position)).to_array();
            v.rest = v.position;
            v.normal = turn.transform_vector3(Vec3::from(v.normal)).to_array();
        }
        if outward {
            // the inside of a panel is never seen: keep the faces that look away from the middle of the car
            let middle = Vec3::new(0.0, 0.55, 0.0);
            let faces = placed.indices.as_chunks::<3>().0.iter().filter(|t| {
                let v = |i: u32| &placed.vertices[i as usize];
                let at = (Vec3::from(v(t[0]).position) + Vec3::from(v(t[1]).position) + Vec3::from(v(t[2]).position)) / 3.0;
                Vec3::from(v(t[0]).normal).dot(at - middle) > 0.0
            });
            placed.indices = faces.flatten().copied().collect();
        }
        let thin = thinned(&placed, cell);
        let first = merged.vertices.len() as u32;
        merged.vertices.extend(thin.vertices);
        merged.indices.extend(thin.indices.iter().map(|i| i + first));
    }
    let parts: Vec<ObjectId> = ctx.cars[car].parts.iter().map(|p| p.object).chain(ctx.cars[car].wheels).collect();
    for id in parts {
        ctx.despawn(id);
    }
    ctx.cars.truncate(car);
    merged
}

/// How coarse a parked car's body panels are, m.
const STILL_CELL: f32 = 0.11;

/// A mesh with its vertices merged wherever they share a cell of `cell` metres, a facing and a colour: the triangles that
/// shrink to a point or a line go, and the one left of any that come out the same.
fn thinned(mesh: &MeshData, cell: f32) -> MeshData {
    use std::collections::{HashMap, HashSet};
    struct Sum {
        at: Vec3,
        normal: Vec3,
        count: f32,
        first: usize,
    }
    let mut cells: HashMap<(i32, i32, i32, u8, [u32; 3]), usize> = HashMap::new();
    let mut sums: Vec<Sum> = Vec::new();
    let mut to_cell = Vec::with_capacity(mesh.vertices.len());
    for (i, v) in mesh.vertices.iter().enumerate() {
        let (p, n) = (Vec3::from(v.position), Vec3::from(v.normal));
        let facing = (n.x > 0.0) as u8 | ((n.y > 0.0) as u8) << 1 | ((n.z > 0.0) as u8) << 2;
        let key = ((p.x / cell).floor() as i32, (p.y / cell).floor() as i32, (p.z / cell).floor() as i32, facing, v.color.map(f32::to_bits));
        let slot = *cells.entry(key).or_insert_with(|| {
            sums.push(Sum { at: Vec3::ZERO, normal: Vec3::ZERO, count: 0.0, first: i });
            sums.len() - 1
        });
        sums[slot].at += p;
        sums[slot].normal += n;
        sums[slot].count += 1.0;
        to_cell.push(slot as u32);
    }
    let vertices = sums
        .iter()
        .map(|s| {
            let mut v = mesh.vertices[s.first];
            v.position = (s.at / s.count).to_array();
            v.rest = v.position;
            v.normal = s.normal.normalize_or_zero().to_array();
            v
        })
        .collect();
    let mut seen = HashSet::new();
    let mut indices = Vec::new();
    for t in mesh.indices.as_chunks::<3>().0 {
        let c = [to_cell[t[0] as usize], to_cell[t[1] as usize], to_cell[t[2] as usize]];
        let mut sorted = c;
        sorted.sort_unstable();
        if c[0] != c[1] && c[1] != c[2] && c[0] != c[2] && seen.insert(sorted) {
            indices.extend(c);
        }
    }
    MeshData { vertices, indices }
}

fn spawn(ctx: &mut Context, ground: Vec3, facing: f32, speed: f32, specs: Vec<PartSpec>, layout: Layout) -> usize {
    let turn = Quat::from_rotation_y(facing);
    let mut objects: Vec<ObjectId> = specs
        .iter()
        .map(|spec| {
            let body = part_body(spec, ground, turn);
            let material = if matches!(spec.stuff, Stuff::Panel | Stuff::Shell) { layout.paint } else { spec.stuff.material() };
            match spec.stuff.destructible() {
                Some(d) => ctx.spawn_destructible(body, material, d),
                None => ctx.spawn(body, material),
            }
        })
        .collect();
    for (spec, &object) in specs.iter().zip(&objects) {
        finish(ctx, spec, object, layout);
    }
    objects.extend(wheel_bodies_for(ground, turn, layout).map(|body| ctx.spawn_with_mesh(body, wheel_mesh(layout.radius, 0.0, false, 0.0, 20.0), RUBBER)));
    let bodies: Vec<BodyHandle> = objects.iter().map(|&id| ctx.objects.get(id).unwrap().body.unwrap()).collect();
    let built = assemble(&mut ctx.world, &specs, &bodies, ground, facing, speed);
    let arms = arm_joints(&specs, &built.joints, ARMS);
    let hubs = arm_joints(&specs, &built.joints, HUBS);
    let driving = Driving::new(&ctx.world, bodies[0], arms, hubs, built.axles, layout);
    let seed = ctx.next_seed();
    let ignition = if speed > 0.0 { Ignition::started(seed) } else { Ignition::new(seed) };
    let doors = ["right front", "left front", "right rear", "left rear"]
        .iter()
        .filter_map(|which| {
            let index = |name: String| specs.iter().position(|s| s.name == name);
            let (part, window) = (index(format!("{which} door"))?, index(format!("{which} window"))?);
            let catch = ctx.world.joint(*built.joints[part].get(1)?)?;
            let out = if which.starts_with("left") { -1.05 } else { 1.05 };
            Some(Door { part, window, name: format!("{which} door"), open: false, catch: (catch.a, catch.local_a, catch.local_b), out })
        })
        .collect();
    ctx.cars.push(Car {
        layout,
        ignition,
        doors,
        group: COLLISION_GROUP | bodies[0].index() as u32,
        arms,
        steering: [hubs[0], hubs[1]],
        drive_controls: DriveControls::default(),
        driving,
        mechanical: damage::Mechanical::new(&specs),
        wheel_appearance: [(0, 0); 4],
        skids: [None; 4],
        brake_appearance: [0; 4],
        wheels: std::array::from_fn(|i| objects[specs.len() + i]),
        parts: specs.into_iter().zip(objects).zip(built.joints).map(|((s, object), joints)| CarPart { name: s.name, stuff: s.stuff, mass: s.mass, object, joints }).collect(),
        throttle: 0.0,
        brake: 0.0,
        steer: 0.0,
        still: 0.0,
        bound: None,
        calm: f32::INFINITY,
        settling: Vec::new(),
    });
    stiffen(ctx, ctx.cars.len() - 1, 0.0);
    ctx.cars.len() - 1
}

/// What's still attached to a car, its wheels included.
fn parts_of(ctx: &Context, car: usize) -> Vec<ObjectId> {
    let car = &ctx.cars[car];
    let attached = car.damage(ctx).filter(|(_, d)| !matches!(d, Damage::TornOff | Damage::Destroyed)).map(|(p, _)| p.object);
    attached.chain(car.wheels).collect()
}

/// Draws the wheels: tyre with rounded shoulder and tread grooves, 17"-18" concave twin-5-spoke rim, metallic lip, hub cap, lug nuts and ventilated brake disc.
fn wheel_mesh(radius: f32, flat: f32, bare: bool, bend: f32, disc_temperature: f32) -> MeshData {
    const TIRE_SIDES: usize = 48;
    const RIM_SIDES: usize = 40;
    let mut mesh = MeshData::default();
    let rim_r = 0.222 * (radius / 0.316).clamp(0.96, 1.04);
    let bead_r = rim_r - 0.008;
    let outer_r = (radius - flat).max(bead_r + 0.02);
    let scale_r = |r: f32| bead_r + (outer_r - bead_r) * ((r - 0.214) / (0.316 - 0.214)).clamp(0.0, 1.0);
    // (radius, axle offset, sipes), from inner bead over rounded shoulder and 4-groove tread to outer bead
    let tyre_base: [(f32, f32, bool); 23] = [
        (0.214, -0.092, false), (0.224, -0.101, false), (0.252, -0.108, false), (0.282, -0.106, false),
        (0.304, -0.095, false), (0.313, -0.080, true),  (0.315, -0.066, true),  (0.316, -0.048, true),
        (0.309, -0.045, false), (0.309, -0.039, false), (0.316, -0.036, true),  (0.316, -0.015, false),
        (0.309, -0.012, false), (0.309, -0.006, false), (0.316, -0.003, false), (0.316, 0.015, false),
        (0.309, 0.018, false),  (0.309, 0.024, false),  (0.316, 0.027, false),  (0.316, 0.048, true),
        (0.315, 0.066, true),   (0.313, 0.080, true),   (0.304, 0.095, false),
    ];
    let mut tyre: Vec<(f32, f32, bool)> = tyre_base.iter().map(|&(r, x, s)| (scale_r(r), x, s)).collect();
    for &(r, x) in &[(0.282, 0.106), (0.252, 0.108), (0.224, 0.101), (0.214, 0.092)] {
        tyre.push((scale_r(r), x, false));
    }
    let rim: [(f32, f32); 13] = [
        (rim_r - 0.008, -0.092), (rim_r, -0.096), (rim_r, -0.086), (rim_r - 0.012, -0.078),
        (rim_r - 0.024, -0.052), (rim_r - 0.036, -0.024), (rim_r - 0.036, 0.024),
        (rim_r - 0.024, 0.052), (rim_r - 0.012, 0.078), (rim_r, 0.086), (rim_r, 0.096),
        (rim_r - 0.008, 0.092), (rim_r - 0.014, 0.088),
    ];

    let lathe_smooth = |dst: &mut MeshData, profile: &[(f32, f32, bool)], sides: usize, flip: bool, sipe: f32, mat: Material| {
        let mut grid = Vec::with_capacity(profile.len());
        for &(r, x, has_sipe) in profile {
            let mut row = Vec::with_capacity(sides + 1);
            for i in 0..=sides {
                let (s, c) = ((i % sides) as f32 * TAU / sides as f32).sin_cos();
                let crimp = bend * c.max(0.0).powi(4);
                let notch = if has_sipe && (i % 2 == 1) { sipe } else { 0.0 };
                let rr = r - crimp - notch;
                row.push(Vec3::new(x, s * rr, c * rr));
            }
            grid.push(row);
        }
        stitch_grid(dst, &grid, flip, mat);
    };

    if !bare {
        lathe_smooth(&mut mesh, &tyre, TIRE_SIDES, false, 0.0028, RUBBER);
    }
    let rim_prof: Vec<(f32, f32, bool)> = rim[..12].iter().map(|&(r, x)| (r, x, false)).collect();
    lathe_smooth(&mut mesh, &rim_prof, RIM_SIDES, true, 0.0, ALUMINIUM);

    let lug_mat = Material::new(Vec3::new(0.84, 0.85, 0.87), 0.12, 1.0, Surface::Metal);
    let spoke_r_end = rim_r - 0.011;
    for side in [1.0f32, -1.0] {
        // machined bright rim lip ring
        let lip = [
            (rim_r + 0.001, 0.096 * side, false),
            (rim_r + 0.001, 0.089 * side, false),
            (rim_r - 0.011, 0.082 * side, false),
        ];
        lathe_smooth(&mut mesh, &lip, RIM_SIDES, side < 0.0, 0.0, CHROME);
        // deep concave recessed hub bowl + center cap + 5 lug nuts
        let bowl = [(0.068, 0.040 * side, false), (0.056, 0.032 * side, false), (0.032, 0.030 * side, false)];
        lathe_smooth(&mut mesh, &bowl, 24, side < 0.0, 0.0, ALUMINIUM);
        mesh.append(&tube(Vec3::X * 0.030 * side, Vec3::X * 0.044 * side, 0.032, 0.028, 16, TRIM));
        mesh.append(&tube(Vec3::X * 0.043 * side, Vec3::X * 0.047 * side, 0.024, 0.022, 16, lug_mat));
        for k in 0..5 {
            let a0 = k as f32 * TAU / 5.0;
            let (ls, lc) = (a0 + 0.314).sin_cos();
            let lug_at = Vec3::new(0.0, ls * 0.049, lc * 0.049);
            mesh.append(&tube(lug_at + Vec3::X * 0.030 * side, lug_at + Vec3::X * 0.048 * side, 0.0085, 0.0075, 6, lug_mat));
            // concave twin-5 spokes sweeping from recessed center bowl out to rim lip
            for splay in [-0.155f32, 0.155] {
                let mut spoke_grid = Vec::with_capacity(5);
                for seg in 0..=4 {
                    let t = seg as f32 / 4.0;
                    let ang = a0 + splay * (0.32 + 0.68 * t);
                    let (s, c) = ang.sin_cos();
                    let r = 0.062 + (spoke_r_end - 0.062) * t;
                    let x = (0.036 + 0.049 * t * t.sqrt() + 0.006 * (PI * t).sin()) * side;
                    let w = 0.013 - 0.0045 * t;
                    let d = 0.011 - 0.002 * t;
                    let cen = Vec3::new(x, s * r, c * r);
                    let tan = Vec3::new(0.0, c, -s);
                    let ax = Vec3::X * side;
                    spoke_grid.push(vec![
                        cen + tan * w + ax * d,
                        cen - tan * w + ax * d,
                        cen - tan * w - ax * d,
                        cen + tan * w - ax * d,
                        cen + tan * w + ax * d,
                    ]);
                }
                stitch_grid(&mut mesh, &spoke_grid, side < 0.0, ALUMINIUM);
            }
        }
    }
    // ventilated brake disc rotor + cooling vane band + dark stepped rotor hat
    let disc_r = 0.155 * (radius / 0.316).clamp(0.95, 1.05);
    let disc_mat = brake_disc(disc_temperature);
    mesh.append(&tube(Vec3::X * -0.013, Vec3::X * -0.004, disc_r, disc_r, 32, disc_mat));
    mesh.append(&tube(Vec3::X * -0.004, Vec3::X * 0.004, disc_r - 0.003, disc_r - 0.003, 32, TRIM));
    mesh.append(&tube(Vec3::X * 0.004, Vec3::X * 0.013, disc_r, disc_r, 32, disc_mat));
    mesh.append(&tube(Vec3::X * -0.026, Vec3::X * 0.026, 0.086, 0.086, 20, TRIM));
    mesh
}

fn brake_disc(temperature: f32) -> Material {
    if temperature <= 500.0 {
        return CAST_IRON;
    }
    // The colour stops are visual estimates in black-body order: red, orange, yellow, white.
    let heat = ((temperature - 500.0) / 700.0).clamp(0.0, 1.0);
    let color = if heat < 0.30 {
        Vec3::new(0.30, 0.018, 0.006).lerp(Vec3::new(0.75, 0.08, 0.01), heat / 0.30)
    } else if heat < 0.65 {
        Vec3::new(0.75, 0.08, 0.01).lerp(Vec3::new(1.0, 0.55, 0.04), (heat - 0.30) / 0.35)
    } else {
        Vec3::new(1.0, 0.55, 0.04).lerp(Vec3::splat(1.4), (heat - 0.65) / 0.35)
    };
    Material::new(color, 0.65, 0.7, Surface::Metal)
}

fn stitch_grid(mesh: &mut MeshData, rows: &[Vec<Vec3>], flip: bool, material: Material) {
    let r_count = rows.len();
    let c_count = rows.first().map_or(0, Vec::len);
    if r_count < 2 || c_count < 2 {
        return;
    }
    let mut normals = vec![Vec3::ZERO; r_count * c_count];
    let idx = |r: usize, c: usize| r * c_count + c;
    for r in 0..r_count - 1 {
        for c in 0..c_count - 1 {
            let [p00, p10, p11, p01] = [rows[r][c], rows[r + 1][c], rows[r + 1][c + 1], rows[r][c + 1]];
            let n = (p10 - p00).cross(p11 - p00) + (p11 - p00).cross(p01 - p00);
            let n = if flip { -n } else { n };
            normals[idx(r, c)] += n;
            normals[idx(r + 1, c)] += n;
            normals[idx(r + 1, c + 1)] += n;
            normals[idx(r, c + 1)] += n;
        }
    }
    let base = mesh.vertices.len() as u32;
    for r in 0..r_count {
        for c in 0..c_count {
            mesh.add_vertex(rows[r][c], normals[idx(r, c)].normalize_or(Vec3::Y), material);
        }
    }
    for r in 0..r_count - 1 {
        for c in 0..c_count - 1 {
            let [a, b, d, e] = [idx(r, c), idx(r + 1, c), idx(r + 1, c + 1), idx(r, c + 1)].map(|k| base + k as u32);
            if flip {
                mesh.indices.extend_from_slice(&[a, d, b, a, e, d]);
            } else {
                mesh.indices.extend_from_slice(&[a, b, d, a, d, e]);
            }
        }
    }
}

fn stitch_grid_toward(mesh: &mut MeshData, rows: &[Vec<Vec3>], outward: Vec3, material: Material) {
    let r_count = rows.len();
    let c_count = rows.first().map_or(0, Vec::len);
    if r_count < 2 || c_count < 2 {
        return;
    }
    let mut sum = Vec3::ZERO;
    for r in 0..r_count - 1 {
        for c in 0..c_count - 1 {
            let [p00, p10, p11, p01] = [rows[r][c], rows[r + 1][c], rows[r + 1][c + 1], rows[r][c + 1]];
            sum += (p10 - p00).cross(p11 - p00) + (p11 - p00).cross(p01 - p00);
        }
    }
    stitch_grid(mesh, rows, sum.dot(outward) < 0.0, material);
}

/// Hard-edged shut-line return flange around an open perimeter loop.
fn add_flange_strip(mesh: &mut MeshData, edge: &[Vec3], inward: Vec3, outward_hint: Vec3, material: Material) {
    if edge.len() < 2 {
        return;
    }
    let split = inward.normalize_or_zero() * 0.00025;
    let outer: Vec<Vec3> = edge.iter().map(|&p| p + split).collect();
    let inner: Vec<Vec3> = edge.iter().map(|&p| p + inward).collect();
    stitch_grid_toward(mesh, &[outer, inner], outward_hint, material);
}

/// Adds perimeter return flanges on all four edges of a surface grid.
fn add_grid_flanges(mesh: &mut MeshData, rows: &[Vec<Vec3>], inward: Vec3, center: Vec3, material: Material) {
    let r_n = rows.len();
    let c_n = rows.first().map_or(0, Vec::len);
    if r_n < 2 || c_n < 2 {
        return;
    }
    let top: Vec<Vec3> = rows[r_n - 1].clone();
    let bot: Vec<Vec3> = rows[0].clone();
    let left: Vec<Vec3> = rows.iter().map(|r| r[0]).collect();
    let right: Vec<Vec3> = rows.iter().map(|r| r[c_n - 1]).collect();
    for strip in [top, bot, left, right] {
        let mid = strip[strip.len() / 2];
        let hint = (mid - center).normalize_or(Vec3::Y);
        add_flange_strip(mesh, &strip, inward, hint, material);
    }
}

/// Adds a solid inner backing sheet offset by `inward` from `rows`.
fn add_inner_sheet(mesh: &mut MeshData, rows: &[Vec<Vec3>], inward: Vec3, outward_hint: Vec3, material: Material) {
    let back: Vec<Vec<Vec3>> = rows.iter().map(|r| r.iter().map(|&p| p + inward).collect()).collect();
    stitch_grid_toward(mesh, &back, outward_hint, material);
}

/// Hatchback body surface. The side-view stations are in `body.rs`; the rest is plan shape.
fn hatch_plan_scale(z: f32) -> f32 {
    if z > 1.38 {
        let t = ((z - 1.38) / 0.78).clamp(0.0, 1.0);
        1.0 - 0.17 * t * t
    } else if z < -1.40 {
        let t = ((-1.40 - z) / 0.70).clamp(0.0, 1.0);
        1.0 - 0.12 * t * t
    } else {
        1.0
    }
}

fn hatch_wrap_z(z: f32, frac_x: f32) -> f32 {
    let f = frac_x.clamp(0.0, 1.0).powf(2.2);
    if z > 1.52 {
        let t = ((z - 1.52) / 0.64).clamp(0.0, 1.0);
        z - 0.18 * t * f
    } else if z < -1.52 {
        let t = ((-1.52 - z) / 0.58).clamp(0.0, 1.0);
        z + 0.14 * t * f
    } else {
        z
    }
}

fn hatch_belt_y(z: f32) -> f32 {
    HATCH.belt(z)
}

/// The crease is the same 0.735 m up along the doors, and stays 4 cm under the belt where the belt dives to the nose.
fn hatch_crease_y(z: f32) -> f32 {
    (0.735 - 0.030 * ((z + 1.0) / 2.8).clamp(0.0, 1.0)).min(hatch_belt_y(z) - 0.04)
}

fn hatch_side_x(z: f32, y: f32, upper: bool) -> f32 {
    let cy = hatch_crease_y(z);
    let by = hatch_belt_y(z);
    let base = if y < 0.341 {
        let t = ((y - 0.21) / 0.131).clamp(0.0, 1.0);
        0.735 + 0.109 * t.sqrt()
    } else if y < cy || (!upper && (y - cy).abs() < 0.002) {
        let t = ((y - 0.341) / (cy - 0.341).max(0.05)).clamp(0.0, 1.0);
        0.844 + 0.024 * (PI * t).sin() + 0.016 * t
    } else if y <= by + 0.002 {
        let t = ((y - cy) / (by - cy).max(0.04)).clamp(0.0, 1.0);
        0.854 - 0.028 * t * t
    } else {
        return HATCH.glass_hw(z, y);
    };
    let haunch = if z < -0.75 {
        0.018 * (-((z + 1.32) / 0.42).powi(2)).exp() * ((y - 0.45) / 0.44).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (base + haunch) * hatch_plan_scale(z)
}

fn hatch_side_pt(side: f32, z: f32, y: f32, upper: bool) -> Vec3 {
    let w = hatch_side_x(z, y, upper);
    let max_w = 0.875 * hatch_plan_scale(z);
    let z = hatch_wrap_z(z, (w / max_w.max(0.1)).min(1.0));
    Vec3::new(side * w, y, z)
}

fn hatch_bonnet_w(z: f32) -> f32 {
    0.768 * hatch_plan_scale(z)
}

fn hatch_bonnet_pt(u: f32, z: f32) -> Vec3 {
    let y = HATCH.top(z) - 0.04 * u * u;
    Vec3::new(u * hatch_bonnet_w(z), y, hatch_wrap_z(z, u.abs() * 0.85))
}

fn hatch_roof_pt(u: f32, z: f32) -> Vec3 {
    HATCH.roof_pt(u, z)
}

/// Where the hatchback's tail is at height `y`: nearly upright under the glass.
fn hatch_tail_z(y: f32) -> f32 {
    HATCH.zf - body::through(&[(0.55, 4.255), (0.75, 4.22), (0.985, 4.10)], y)
}

/// The top of the coupe's rear bumper: it wraps the tail up to the lamps, so the body's own face is only the band
/// they sit in, and not a flat slab from the boot lid down.
const COUPE_BUMPER_TOP: f32 = 0.70;

/// Where the coupe's tail is at height `y`: just inside the bumper's top edge at the bottom, a centimetre proud
/// through the lamps, and back under the boot lid's edge at the top.
fn coupe_tail_z(y: f32) -> f32 {
    COUPE.zf - body::through(&[(0.70, 4.44), (0.80, 4.45), (0.95, 4.43)], y)
}

/// Where the rear door ends: at the quarter glass's front edge above the wheel arch, and round the arch below.
fn hatch_rear_door_back(y: f32) -> f32 {
    let dy = y - HATCH_LAYOUT.radius;
    let arch_r = HATCH_LAYOUT.radius + 0.088;
    if dy.abs() < arch_r {
        (-1.19f32).max(HATCH_LAYOUT.axles[1] + (arch_r * arch_r - dy * dy).sqrt() + 0.004)
    } else {
        -1.19
    }
}

/// Coupe body surface.
fn coupe_plan_scale(z: f32) -> f32 {
    if z > 1.48 {
        let t = ((z - 1.48) / 0.67).clamp(0.0, 1.0);
        1.0 - 0.17 * t * t
    } else if z < -1.48 {
        let t = ((-1.48 - z) / 0.86).clamp(0.0, 1.0);
        1.0 - 0.13 * t * t
    } else {
        1.0
    }
}

fn coupe_wrap_z(z: f32, frac_x: f32) -> f32 {
    let f = frac_x.clamp(0.0, 1.0).powf(2.2);
    if z > 1.62 {
        let t = ((z - 1.62) / 0.53).clamp(0.0, 1.0);
        z - 0.17 * t * f
    } else if z < -1.62 {
        let t = ((-1.62 - z) / 0.72).clamp(0.0, 1.0);
        z + 0.14 * t * f
    } else {
        z
    }
}

fn coupe_belt_y(z: f32) -> f32 {
    COUPE.belt(z)
}

fn coupe_crease_y(z: f32) -> f32 {
    (0.725 - 0.032 * ((z + 1.0) / 3.1).clamp(0.0, 1.0)).min(coupe_belt_y(z) - 0.04)
}

fn coupe_side_x(z: f32, y: f32, upper: bool) -> f32 {
    let cy = coupe_crease_y(z);
    let by = coupe_belt_y(z);
    let base = if y < 0.34 {
        let t = ((y - 0.20) / 0.14).clamp(0.0, 1.0);
        0.735 + 0.111 * t.sqrt()
    } else if y < cy || (!upper && (y - cy).abs() < 0.002) {
        let t = ((y - 0.34) / (cy - 0.34).max(0.05)).clamp(0.0, 1.0);
        0.846 + 0.034 * (PI * t).sin() + 0.014 * t
    } else if y <= by + 0.002 {
        let t = ((y - cy) / (by - cy).max(0.04)).clamp(0.0, 1.0);
        0.854 - 0.028 * t * t
    } else {
        return COUPE.glass_hw(z, y);
    };
    let blister_f = 0.012 * (-((z - 1.38) / 0.34).powi(2)).exp() * ((y - 0.36) / 0.38).clamp(0.0, 1.0);
    let blister_r = 0.012 * (-((z + 1.35) / 0.38).powi(2)).exp() * ((y - 0.36) / 0.44).clamp(0.0, 1.0);
    (base + blister_f + blister_r) * 0.985 * coupe_plan_scale(z)
}

fn coupe_side_pt(side: f32, z: f32, y: f32, upper: bool) -> Vec3 {
    let w = coupe_side_x(z, y, upper);
    let max_w = 0.882 * coupe_plan_scale(z);
    let z = coupe_wrap_z(z, (w / max_w.max(0.1)).min(1.0));
    Vec3::new(side * w, y, z)
}

fn coupe_bonnet_w(z: f32) -> f32 {
    0.762 * coupe_plan_scale(z)
}

fn coupe_bonnet_pt(u: f32, z: f32) -> Vec3 {
    let y = COUPE.top(z) - 0.036 * u * u;
    Vec3::new(u * coupe_bonnet_w(z), y, coupe_wrap_z(z, u.abs() * 0.85))
}

fn coupe_roof_pt(u: f32, z: f32) -> Vec3 {
    COUPE.roof_pt(u, z)
}

fn coupe_boot_w(z: f32) -> f32 {
    0.715 * coupe_plan_scale(z)
}

fn coupe_boot_pt(u: f32, z: f32) -> Vec3 {
    let y = COUPE.top(z) - 0.030 * u * u;
    Vec3::new(u * coupe_boot_w(z), y, coupe_wrap_z(z, u.abs() * 0.82))
}

/// Builds a wheel-arch panel (wing or quarter panel) with flared eyebrow, turned-in lip and wheelhouse liner.
#[allow(clippy::too_many_arguments)]
fn build_arch_panel(
    mesh: &mut MeshData,
    side: f32,
    axle_z: f32,
    arch_y: f32,
    r_in: f32,
    r_out: f32,
    y_bot: f32,
    y_top_fn: impl Fn(f32) -> f32,
    z_back_fn: impl Fn(f32) -> f32,
    z_front_fn: impl Fn(f32) -> f32,
    surface_pt: impl Fn(f32, f32, f32, bool) -> Vec3,
    paint: Material,
) {
    let corner_rear_bot = (z_back_fn(y_bot), y_bot);
    let corner_rear_top = (z_back_fn(y_top_fn(z_back_fn(0.7))), y_top_fn(z_back_fn(0.7)));
    let corner_front_top = (z_front_fn(y_top_fn(z_front_fn(0.7))), y_top_fn(z_front_fn(0.7)));
    let corner_front_bot = (z_front_fn(y_bot), y_bot);

    let mut outer: Vec<(f32, f32)> = Vec::new();
    let push_seg = |dst: &mut Vec<(f32, f32)>, a: (f32, f32), b: (f32, f32), n: usize, skip_first: bool| {
        for i in usize::from(skip_first)..=n {
            let t = i as f32 / n as f32;
            dst.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
        }
    };
    push_seg(&mut outer, corner_front_bot, corner_front_top, 6, false);
    for i in 1..=16 {
        let t = i as f32 / 16.0;
        let z = corner_front_top.0 + (corner_rear_top.0 - corner_front_top.0) * t;
        outer.push((z, y_top_fn(z)));
    }
    for i in 1..=6 {
        let t = i as f32 / 6.0;
        let y = corner_rear_top.1 + (corner_rear_bot.1 - corner_rear_top.1) * t;
        outer.push((z_back_fn(y), y));
    }

    let center = (axle_z, arch_y);
    let mut rings: Vec<Vec<Vec3>> = vec![Vec::new(); 5];
    let mut lip_rim: Vec<Vec3> = Vec::with_capacity(outer.len());
    let mut lip_inner: Vec<Vec3> = Vec::with_capacity(outer.len());
    let mut liner_deep: Vec<Vec3> = Vec::with_capacity(outer.len());

    for &(oz, oy) in &outer {
        let dz = oz - center.0;
        let dy = oy - center.1;
        let dist = (dz * dz + dy * dy).sqrt().max(r_in + 0.01);
        let (uz, uy) = (dz / dist, dy / dist);
        let mut inner_z = center.0 + uz * r_in;
        let mut inner_y = center.1 + uy * r_in;
        if inner_y < y_bot {
            let s = ((y_bot - center.1) / uy.min(-1e-4)).max(0.0);
            inner_z = center.0 + uz * s;
            inner_y = y_bot;
        }
        let r0 = ((inner_z - center.0).powi(2) + (inner_y - center.1).powi(2)).sqrt();
        let ts = [0.0f32, ((r_in + 0.022 - r0) / (dist - r0)).clamp(0.08, 0.35), ((r_out - r0) / (dist - r0)).clamp(0.25, 0.62), 0.78, 1.0];
        for (ri, &t) in ts.iter().enumerate() {
            let z = inner_z + (oz - inner_z) * t;
            let y = inner_y + (oy - inner_y) * t;
            let mut pt = surface_pt(side, z, y, false);
            let r = ((z - center.0).powi(2) + (y - center.1).powi(2)).sqrt();
            if r < r_out {
                let u = ((r - r_in) / (r_out - r_in)).clamp(0.0, 1.0);
                let flare = 0.015 * (1.0 - u) * (0.4 + 0.6 * (PI * u).sin());
                pt.x += side * flare;
            }
            rings[ri].push(pt);
        }
        let rim = *rings[0].last().unwrap();
        lip_rim.push(rim - Vec3::X * side * 0.00025);
        lip_inner.push(rim - Vec3::X * side * 0.024);
        liner_deep.push(rim - Vec3::X * side * 0.24 + Vec3::new(0.0, 0.012, 0.0));
    }
    let outward = Vec3::X * side;
    stitch_grid_toward(mesh, &rings, outward, paint);
    stitch_grid_toward(mesh, &[lip_rim, lip_inner.clone()], -Vec3::Y, paint);
    stitch_grid_toward(mesh, &[lip_inner, liner_deep], -outward, TRIM);
}

/// Builds a two-zone sculpted side panel (door or upper fender) with a hard crease fold and shut flanges.
#[allow(clippy::too_many_arguments)]
fn build_side_panel(
    mesh: &mut MeshData,
    side: f32,
    z_front_fn: impl Fn(f32) -> f32,
    z_back_fn: impl Fn(f32) -> f32,
    y_bot: Option<f32>,
    crease_fn: impl Fn(f32) -> f32,
    belt_fn: impl Fn(f32) -> f32,
    surface_pt: impl Fn(f32, f32, f32, bool) -> Vec3,
    solid_inner: bool,
    paint: Material,
) {
    let cols = 10;
    let mut lower = vec![Vec::new(); 5];
    let mut upper = vec![Vec::new(); 4];
    for c in 0..=cols {
        let tc = c as f32 / cols as f32;
        let z_mid = z_front_fn(0.8) + (z_back_fn(0.8) - z_front_fn(0.8)) * tc;
        let cy = crease_fn(z_mid);
        let by = belt_fn(z_mid);
        if let Some(yb) = y_bot {
            for (r, row) in lower.iter_mut().enumerate().take(5) {
                let y = yb + (cy - yb) * (r as f32 / 4.0);
                let z = z_front_fn(y) + (z_back_fn(y) - z_front_fn(y)) * tc;
                row.push(surface_pt(side, z, y, false));
            }
        }
        for (r, row) in upper.iter_mut().enumerate().take(4) {
            let y = cy + (by - cy) * (r as f32 / 3.0);
            let z = z_front_fn(y) + (z_back_fn(y) - z_front_fn(y)) * tc;
            let mut p = surface_pt(side, z, y, true);
            if r == 0 {
                p.x -= side * 0.00025;
            }
            row.push(p);
        }
    }
    let outward = Vec3::X * side;
    let inward = -outward * 0.018;
    if y_bot.is_some() {
        stitch_grid_toward(mesh, &lower, outward, paint);
        add_flange_strip(mesh, &lower[0], inward, -Vec3::Y, paint);
    }
    stitch_grid_toward(mesh, &upper, outward, paint);
    add_flange_strip(mesh, &upper[3], inward, Vec3::Y, paint);
    let front_edge: Vec<Vec3> = if y_bot.is_some() {
        lower.iter().chain(upper.iter().skip(1)).map(|r| r[0]).collect()
    } else {
        upper.iter().map(|r| r[0]).collect()
    };
    let back_edge: Vec<Vec3> = if y_bot.is_some() {
        lower.iter().chain(upper.iter().skip(1)).map(|r| r[cols]).collect()
    } else {
        upper.iter().map(|r| r[cols]).collect()
    };
    add_flange_strip(mesh, &front_edge, inward, Vec3::Z, paint);
    add_flange_strip(mesh, &back_edge, inward, Vec3::NEG_Z, paint);
    if solid_inner && y_bot.is_some() {
        let all_rows: Vec<Vec<Vec3>> = lower.into_iter().chain(upper.into_iter().skip(1)).collect();
        add_inner_sheet(mesh, &all_rows, -outward * 0.025, -outward, paint);
    }
}

/// Builds a crowned bonnet, boot lid or roof panel with perimeter return flanges and solid underside.
#[allow(clippy::too_many_arguments)]
fn build_horizontal_panel(
    mesh: &mut MeshData,
    cols: usize,
    rows: usize,
    z0: f32,
    z1: f32,
    pt_fn: impl Fn(f32, f32) -> Vec3,
    thickness: f32,
    outer_mat: Material,
    inner_mat: Material,
) {
    let mut grid = Vec::with_capacity(rows + 1);
    for r in 0..=rows {
        let z = z0 + (z1 - z0) * (r as f32 / rows as f32);
        let mut row = Vec::with_capacity(cols + 1);
        for c in 0..=cols {
            let u = -1.0 + 2.0 * (c as f32 / cols as f32);
            row.push(pt_fn(u, z));
        }
        grid.push(row);
    }
    let center = pt_fn(0.0, (z0 + z1) * 0.5);
    let inward = Vec3::NEG_Y * thickness;
    stitch_grid_toward(mesh, &grid, Vec3::Y, outer_mat);
    add_grid_flanges(mesh, &grid, inward, center, outer_mat);
    add_inner_sheet(mesh, &grid, inward, Vec3::NEG_Y, inner_mat);
}

/// Builds a wrap-around sculpted front or rear bumper shell in car space. Round its corner the face goes from the
/// arch to the tip as the cosine of the angle round to the power `corner`: 0.68 is a rounded bumper, and a smaller
/// power a squarer one, for a tail whose own plan is square where the bumper meets it.
#[allow(clippy::too_many_arguments)]
fn build_bumper_wrap(
    mesh: &mut MeshData,
    nose: f32,
    z_arch: f32,
    z_tip: f32,
    y_bot: f32,
    y_top: f32,
    side_w_fn: impl Fn(f32, f32) -> f32,
    w_tip: f32,
    corner: f32,
    paint_top: bool,
    paint: Material,
    intake: Option<(f32, f32, f32)>,
) {
    let cols = 24usize;
    let rows = 12usize;
    let mut grid = Vec::with_capacity(rows + 1);
    for r in 0..=rows {
        let v = r as f32 / rows as f32;
        let y = y_bot + (y_top - y_bot) * v;
        let lip = if v < 0.16 { -0.020 * (1.0 - v / 0.16) } else { 0.0 };
        let crown_z = 0.042 * (PI * v).sin();
        let w_arch = side_w_fn(z_arch, y);
        let mut row = Vec::with_capacity(cols + 1);
        for c in 0..=cols {
            let u = -1.0 + 2.0 * (c as f32 / cols as f32);
            let a = u * std::f32::consts::FRAC_PI_2;
            let ca = a.cos().max(0.0);
            let x = a.sin() * (w_arch + (w_tip - w_arch) * ca * 0.25);
            let z_mag = z_arch.abs() + (z_tip.abs() - z_arch.abs()) * ca.powf(corner) + crown_z + lip;
            let center_flat = if nose > 0.0 && u.abs() < 0.48 && v > 0.22 && v < 0.85 {
                -0.016 * (1.0 - (u.abs() / 0.48).powi(2))
            } else {
                0.0
            };
            row.push(Vec3::new(x, y, nose * (z_mag + center_flat)));
        }
        grid.push(row);
    }
    let outward = Vec3::Z * nose;
    let body_mat = if paint_top { paint } else { TRIM };
    if paint_top {
        stitch_grid_toward(mesh, &grid[4..], outward, body_mat);
        stitch_grid_toward(mesh, &grid[..=4], outward, TRIM);
    } else {
        stitch_grid_toward(mesh, &grid, outward, TRIM);
    }
    // an air intake: a black patch lying on the face, `half` either side of the middle between heights y0 and y1
    if let Some((half, y0, y1)) = intake {
        let at = |y: f32| (((y - y_bot) / (y_top - y_bot) * rows as f32).round() as usize).min(rows);
        let (r0, r1) = (at(y0), at(y1).max(at(y0) + 1));
        let across: Vec<usize> = (0..=cols).filter(|&c| grid[r0][c].x.abs() <= half).collect();
        let (c0, c1) = (across[0], across[across.len() - 1]);
        let patch: Vec<Vec<Vec3>> = grid[r0..=r1].iter().map(|r| r[c0..=c1].iter().map(|&p| p + outward * 0.003).collect()).collect();
        stitch_grid_toward(mesh, &patch, outward, GLOSS_BLACK);
    }
    let top_back: Vec<Vec3> = grid[rows].iter().map(|&p| p - outward * 0.075).collect();
    stitch_grid_toward(mesh, &[grid[rows].clone(), top_back], Vec3::Y, body_mat);
    for (edge_col, side_dir) in [(0, Vec3::NEG_X), (cols, Vec3::X)] {
        let outer: Vec<Vec3> = grid.iter().map(|r| r[edge_col]).collect();
        let inner: Vec<Vec3> = outer.iter().map(|&p| p - side_dir * 0.08).collect();
        stitch_grid_toward(mesh, &[outer, inner], Vec3::NEG_Z * nose, body_mat);
    }
    let backing = rounded_box(
        Vec3::new(-w_tip * 0.68, y_bot + 0.02, (z_tip.abs() - 0.08) * nose - 0.02),
        Vec3::new(w_tip * 0.68, y_top - 0.03, (z_tip.abs() - 0.08) * nose + 0.02),
        0.008,
        TRIM,
    );
    mesh.append(&backing);
    // A chin lip that follows the bumper's plan: a straight bar would stand out past its rounded corners.
    let lip = |dy: f32, out: f32| -> Vec<Vec3> { grid[0].iter().map(|&p| Vec3::new(p.x, y_bot + dy, p.z + nose * out)).collect() };
    stitch_grid_toward(mesh, &[lip(-0.012, 0.022), lip(0.016, 0.022)], outward, TRIM);
    stitch_grid_toward(mesh, &[lip(-0.012, 0.022), lip(-0.012, 0.0)], Vec3::NEG_Y, TRIM);
}

/// Flush curved/bilinear sheet-metal surface strip with subtle inward return flanges for pillars, headers and valances.
#[allow(clippy::too_many_arguments)]
fn build_pillar_mesh(
    mesh: &mut MeshData,
    cols: usize,
    rows: usize,
    eval: impl Fn(f32, f32) -> Vec3,
    outward: Vec3,
    inward: Vec3,
    outer_mat: Material,
    inner_mat: Material,
) {
    let mut grid = Vec::with_capacity(rows + 1);
    for r in 0..=rows {
        let v = r as f32 / rows as f32;
        let mut row = Vec::with_capacity(cols + 1);
        for c in 0..=cols {
            row.push(eval(c as f32 / cols as f32, v));
        }
        grid.push(row);
    }
    let center = eval(0.5, 0.5);
    stitch_grid_toward(mesh, &grid, outward, outer_mat);
    add_grid_flanges(mesh, &grid, inward, center, outer_mat);
    add_inner_sheet(mesh, &grid, inward, -outward, inner_mat);
}

fn hatch_wing_mesh(side: f32, axle_z: f32, paint: Material) -> MeshData {
    let mut mesh = MeshData::default();
    let arch_r = HATCH_LAYOUT.radius + 0.032;
    let z_front_lower = |y: f32| if y < 0.555 { 1.732 } else { HATCH.zf - 0.05 };
    build_arch_panel(
        &mut mesh, side, axle_z, HATCH_LAYOUT.radius, arch_r, arch_r + 0.050, 0.215,
        hatch_crease_y, |_| 0.884, z_front_lower, hatch_side_pt, paint,
    );
    build_side_panel(
        &mut mesh, side, z_front_lower, |_| 0.884, None, hatch_crease_y, hatch_belt_y,
        hatch_side_pt, false, paint,
    );
    let cols = 10;
    let mut ledge = vec![Vec::with_capacity(cols + 1), Vec::with_capacity(cols + 1)];
    for c in 0..=cols {
        let z = 0.884 + (HATCH.zf - 0.05 - 0.884) * (c as f32 / cols as f32);
        let outer = hatch_side_pt(side, z, hatch_belt_y(z), true);
        let inner_x = side * (hatch_bonnet_w(z) + 0.004);
        let inner_y = hatch_belt_y(z) + 0.010;
        ledge[0].push(outer - Vec3::X * side * 0.00025);
        ledge[1].push(Vec3::new(inner_x, inner_y, hatch_wrap_z(z, 0.86)));
    }
    stitch_grid_toward(&mut mesh, &ledge, Vec3::Y, paint);
    mesh
}

fn hatch_quarter_mesh(side: f32, axle_z: f32, paint: Material) -> MeshData {
    let mut mesh = MeshData::default();
    let arch_r = HATCH_LAYOUT.radius + 0.032;
    let z_back_lower = |y: f32| if y < 0.555 { -1.695 } else { hatch_tail_z(y) };
    build_arch_panel(
        &mut mesh, side, axle_z, HATCH_LAYOUT.radius, arch_r, arch_r + 0.050, 0.215,
        hatch_crease_y, z_back_lower, hatch_rear_door_back, hatch_side_pt, paint,
    );
    build_side_panel(
        &mut mesh, side, hatch_rear_door_back, z_back_lower, None, hatch_crease_y, hatch_belt_y,
        hatch_side_pt, false, paint,
    );
    mesh
}

fn build_door_handle(mesh: &mut MeshData, side: f32, x_out: f32, y: f32, z_mid: f32, paint: Material) {
    let pocket = rounded_box(
        v3((x_out - 0.008 * side).min(x_out + 0.003 * side), y - 0.018, z_mid - 0.075),
        v3((x_out - 0.008 * side).max(x_out + 0.003 * side), y + 0.018, z_mid + 0.075),
        0.004,
        TRIM,
    );
    let grip = rounded_box(
        v3((x_out + 0.002 * side).min(x_out + 0.017 * side), y - 0.010, z_mid - 0.068),
        v3((x_out + 0.002 * side).max(x_out + 0.017 * side), y + 0.010, z_mid + 0.068),
        0.005,
        paint,
    );
    let lock = rounded_box(
        v3((x_out + 0.002 * side).min(x_out + 0.018 * side), y - 0.009, z_mid - 0.068),
        v3((x_out + 0.002 * side).max(x_out + 0.018 * side), y + 0.009, z_mid - 0.048),
        0.003,
        CHROME,
    );
    mesh.append(&pocket);
    mesh.append(&grip);
    mesh.append(&lock);
}

/// Seven-segment stroke letters modelled in 3D on a number plate.
fn add_plate_letters(mesh: &mut MeshData, text: &str, center: Vec3, z_dir: f32, char_h: f32, mat: Material) {
    let char_w = char_h * 0.56;
    let t = char_h * 0.14;
    let step = char_w + char_h * 0.20;
    let total_w = (text.len().saturating_sub(1)) as f32 * step + char_w;
    let seg_mask = |ch: char| -> u16 {
        // bits: 0:top, 1:mid, 2:bot, 3:tl, 4:tr, 5:bl, 6:br, 7:center_vert, 8:diag_tl_br, 9:diag_tr_bl
        match ch {
            '0' => 0b000_0111_1101,
            '1' => 0b000_0101_0000,
            '2' => 0b000_0011_0111,
            '3' => 0b000_0101_0111,
            '4' => 0b000_0101_1010,
            '5' => 0b000_0100_1111,
            '6' => 0b000_0110_1111,
            '7' => 0b000_0101_0001,
            '8' => 0b000_0111_1111,
            '9' => 0b000_0101_1111,
            'B' => 0b000_0111_1111,
            'C' => 0b000_0010_1101,
            'E' => 0b000_0010_1111,
            'F' => 0b000_0010_1011,
            'G' => 0b000_0110_1101,
            'H' => 0b000_0111_1010,
            'J' => 0b000_0101_0100,
            'K' => 0b110_0010_1000,
            'L' => 0b000_0010_1100,
            'M' => 0b110_0111_1000,
            'N' => 0b010_0111_1000,
            'P' => 0b000_0011_1011,
            'R' => 0b010_0011_1011,
            'S' => 0b000_0100_1111,
            'V' => 0b100_0010_1000,
            'X' => 0b110_0000_0000,
            _ => 0,
        }
    };
    for (i, ch) in text.chars().enumerate() {
        let mask = seg_mask(ch);
        if mask == 0 {
            continue;
        }
        // front (+Z) reads left-to-right from -X toward +X; rear (-Z) reads from +X toward -X
        let cx = center.x + z_dir * (-total_w * 0.5 + char_w * 0.5 + i as f32 * step);
        let cy = center.y;
        let cz = center.z + z_dir * 0.002;
        let (hw, hh) = (char_w * 0.5, char_h * 0.5);
        let mut bar = |x0: f32, y0: f32, x1: f32, y1: f32| {
            let lx = cx + z_dir * x0;
            let rx = cx + z_dir * x1;
            mesh.append(&rounded_box(
                v3(lx.min(rx) - t * 0.5, cy + y0.min(y1) - t * 0.5, cz - 0.002),
                v3(lx.max(rx) + t * 0.5, cy + y0.max(y1) + t * 0.5, cz + 0.003),
                0.0005,
                mat,
            ));
        };
        if mask & (1 << 0) != 0 { bar(-hw, hh, hw, hh); }
        if mask & (1 << 1) != 0 { bar(-hw, 0.0, hw, 0.0); }
        if mask & (1 << 2) != 0 { bar(-hw, -hh, hw, -hh); }
        if mask & (1 << 3) != 0 { bar(-hw, 0.0, -hw, hh); }
        if mask & (1 << 4) != 0 { bar(hw, 0.0, hw, hh); }
        if mask & (1 << 5) != 0 { bar(-hw, -hh, -hw, 0.0); }
        if mask & (1 << 6) != 0 { bar(hw, -hh, hw, 0.0); }
        if mask & (1 << 8) != 0 {
            for k in 0..4 {
                let s = -0.8 + 0.45 * k as f32;
                bar(hw * s, -hh * s, hw * (s + 0.28), -hh * (s + 0.28));
            }
        }
        if mask & (1 << 9) != 0 {
            for k in 0..4 {
                let s = -0.8 + 0.45 * k as f32;
                bar(hw * s, hh * s, hw * (s + 0.28), hh * (s + 0.28));
            }
        }
    }
}

fn build_front_grille(mesh: &mut MeshData, style: BodyStyle) {
    let red_accent = Material::new(Vec3::new(0.66, 0.02, 0.02), 0.12, 0.15, Surface::Paint);
    match style {
        BodyStyle::Hatchback => {
            // A slim dark bar between the lamps under the bonnet's edge, on a black panel that closes the nose
            let (x_half, y_bot, y_top, z_c) = (0.24, 0.625, 0.695, HATCH.zf - 0.075);
            mesh.append(&rounded_box(v3(-x_half, 0.545, z_c - 0.040), v3(x_half, y_top, z_c - 0.006), 0.004, TRIM));
            mesh.append(&rounded_box(v3(-x_half, y_bot, z_c - 0.012), v3(x_half, y_top, z_c + 0.002), 0.004, GLOSS_BLACK));
            mesh.append(&rounded_box(v3(-x_half, y_bot - 0.006, z_c - 0.012), v3(x_half, y_bot, z_c + 0.003), 0.001, red_accent));
        }
        BodyStyle::Roadster => {}
        BodyStyle::Coupe => {
            // Twin kidney openings either side of the centre, in the nose above the bumper
            let z_c = COUPE.zf - 0.060;
            for sx in [-1.0f32, 1.0] {
                let (cx, w, y0, y1) = (sx * 0.135, 0.100, 0.550, 0.660);
                mesh.append(&rounded_box(v3(cx - w, y0, z_c - 0.030), v3(cx + w, y1, z_c - 0.002), 0.004, TRIM));
                // bright surround
                mesh.append(&rounded_box(v3(cx - w - 0.008, y1 - 0.006, z_c - 0.010), v3(cx + w + 0.008, y1 + 0.006, z_c + 0.008), 0.003, CHROME));
                mesh.append(&rounded_box(v3(cx - w - 0.008, y0 - 0.006, z_c - 0.010), v3(cx + w + 0.008, y0 + 0.006, z_c + 0.008), 0.003, CHROME));
                mesh.append(&rounded_box(v3(cx - w - 0.008, y0, z_c - 0.010), v3(cx - w + 0.006, y1, z_c + 0.008), 0.003, CHROME));
                mesh.append(&rounded_box(v3(cx + w - 0.006, y0, z_c - 0.010), v3(cx + w + 0.008, y1, z_c + 0.008), 0.003, CHROME));
                for k in 0..=5 {
                    let x = cx - w + 0.018 + k as f32 * (2.0 * w - 0.036) / 5.0;
                    mesh.append(&rounded_box(v3(x - 0.004, y0 + 0.006, z_c - 0.012), v3(x + 0.004, y1 - 0.006, z_c + 0.004), 0.002, TRIM));
                }
            }
        }
    }
}

fn build_rear_diffuser(mesh: &mut MeshData, style: BodyStyle) {
    let (z_diff, w, fin_xs) = match style {
        BodyStyle::Hatchback => (-2.080, 0.42, [-0.30f32, -0.10, 0.10, 0.30]),
        BodyStyle::Roadster => (ROADSTER.zf - 3.915 + 0.01, 0.40, [-0.26f32, -0.09, 0.09, 0.26]),
        BodyStyle::Coupe => (COUPE.zf - 4.488 + 0.01, 0.42, [-0.30f32, -0.10, 0.10, 0.30]),
    };
    mesh.append(&rounded_box(v3(-w, 0.205, z_diff - 0.018), v3(w, 0.315, z_diff + 0.065), 0.008, TRIM));
    for fx in fin_xs {
        mesh.append(&rounded_box(v3(fx - 0.008, 0.198, z_diff - 0.022), v3(fx + 0.008, 0.305, z_diff + 0.055), 0.003, TRIM));
    }
}

fn build_headlamp(side: f32, style: BodyStyle) -> MeshData {
    let mut mesh = MeshData::default();
    // Where the lamp starts and ends across the nose, how high, and how far forward its face sits there.
    let (x0, x1, y0, y1, z_base, w_ref) = match style {
        BodyStyle::Roadster => (0.34 * side, 0.68 * side, 0.490, 0.570, ROADSTER.zf - 0.100, 0.74),
        BodyStyle::Hatchback => (0.22 * side, 0.64 * side, 0.545, 0.685, HATCH.zf - 0.070, 0.77),
        BodyStyle::Coupe => (0.26 * side, 0.68 * side, 0.540, 0.660, COUPE.zf - 0.060, 0.77),
    };
    let z_at = |x: f32| {
        let f = (x.abs() / w_ref).min(1.0);
        match style {
            BodyStyle::Roadster => roadster::wrap_z(z_base, f),
            BodyStyle::Hatchback => hatch_wrap_z(z_base, f),
            BodyStyle::Coupe => coupe_wrap_z(z_base, f),
        }
    };
    let cols = 6;
    let mut back = vec![Vec::new(); 2];
    let mut lens = vec![Vec::new(); 4];
    for c in 0..=cols {
        let t = c as f32 / cols as f32;
        let x = x0 + (x1 - x0) * t;
        let zf = z_at(x);
        // the top edge follows the bonnet's edge as the nose rounds off
        let sweep = match style {
            BodyStyle::Roadster => 0.020 * t,
            BodyStyle::Hatchback => -0.030 * t,
            BodyStyle::Coupe => -0.020 * t,
        };
        back[0].push(v3(x, y0 + sweep * 0.3, zf - 0.075));
        back[1].push(v3(x, y1 + sweep, zf - 0.075));
        // a black bezel 12 mm deep along the bottom and 10 mm along the top, the reflector between
        let (bottom, top) = (y0 + sweep * 0.3, y1 + sweep);
        lens[0].push(v3(x, bottom, zf));
        lens[1].push(v3(x, bottom + 0.012, zf + 0.001));
        lens[2].push(v3(x, top - 0.010, zf + 0.003));
        lens[3].push(v3(x, top, zf + 0.004));
    }
    stitch_grid_toward(&mut mesh, &back, Vec3::Z, TRIM);
    let xm1 = x0 + (x1 - x0) * 0.26;
    let xm2 = x0 + (x1 - x0) * 0.58;
    let xm3 = x0 + (x1 - x0) * 0.85;
    let ym = (y0 + y1) * 0.5;
    match style {
        BodyStyle::Hatchback => {
            // Dual projectors, a bright DRL underline and a red accent line
            for (cx, r) in [(xm1, 0.028), (xm2, 0.033)] {
                let zc = z_at(cx);
                mesh.append(&tube(v3(cx, ym, zc - 0.068), v3(cx, ym, zc + 0.005), r * 0.45, r, 14, CHROME));
                mesh.append(&tube(v3(cx, ym, zc + 0.004), v3(cx, ym, zc + 0.009), r * 0.72, r * 0.72, 14, PROJECTOR_LENS));
                mesh.append(&rounded_box(v3(cx - 0.034, y0 + 0.010, zc + 0.004), v3(cx + 0.034, y0 + 0.018, zc + 0.009), 0.002, HEADLAMP));
            }
            let red = Material::new(Vec3::new(0.72, 0.02, 0.02), 0.12, 0.2, Surface::Paint);
            let zr = z_at(xm1);
            mesh.append(&rounded_box(v3(x0.min(xm2), y0 + 0.002, zr + 0.004), v3(x0.max(xm2), y0 + 0.007, zr + 0.008), 0.001, red));
        }
        BodyStyle::Roadster => {
            let zc = z_at(xm2);
            mesh.append(&tube(v3(xm2, ym, zc - 0.066), v3(xm2, ym, zc + 0.005), 0.016, 0.030, 14, CHROME));
            mesh.append(&tube(v3(xm2, ym, zc + 0.004), v3(xm2, ym, zc + 0.009), 0.021, 0.021, 12, PROJECTOR_LENS));
            mesh.append(&rounded_box(v3(x0.min(x1) + 0.01, y0 + 0.008, zc + 0.004), v3(x0.max(x1) - 0.01, y0 + 0.016, zc + 0.008), 0.002, HEADLAMP));
        }
        BodyStyle::Coupe => {
            // Four round lamps in a row, each in a bright ring, on one smoked cover
            for k in 0..4 {
                let cx = x0 + (x1 - x0) * (0.12 + 0.253 * k as f32);
                let r = 0.033;
                let zc = z_at(cx);
                mesh.append(&tube(v3(cx, ym, zc - 0.066), v3(cx, ym, zc + 0.006), r * 0.55, r, 14, CHROME));
                mesh.append(&tube(v3(cx, ym, zc + 0.005), v3(cx, ym, zc + 0.010), r * 0.72, r * 0.72, 14, PROJECTOR_LENS));
            }
        }
    }
    let za = z_at(xm3);
    mesh.append(&rounded_box(v3(xm3 - 0.030, ym - 0.011, za + 0.003), v3(xm3 + 0.030, ym + 0.011, za + 0.008), 0.003, AMBER));
    stitch_grid_toward(&mut mesh, &lens[..=1], Vec3::Z, GLOSS_BLACK);
    stitch_grid_toward(&mut mesh, &lens[1..=2], Vec3::Z, REFLECTOR);
    stitch_grid_toward(&mut mesh, &lens[2..], Vec3::Z, GLOSS_BLACK);
    mesh
}

fn build_tail_lamp(side: f32, style: BodyStyle) -> MeshData {
    let mut mesh = MeshData::default();
    let out = Vec3::NEG_Z + Vec3::X * side * 0.6;
    match style {
        BodyStyle::Roadster => {
            // A round lamp at the corner and a red blade inboard of it, in the tail
            let pt = |q: f32, y: f32| roadster::tail_pt(side, q, y);
            lay_lens(&mut mesh, pt, [0.36, 0.58, 0.63, 0.69], out, 1);
            let ring = roadster::tail_pt(side, 0.64, 0.66);
            mesh.append(&tube(ring + Vec3::Z * 0.002, ring - Vec3::Z * 0.010, 0.042, 0.042, 16, GLOSS_BLACK));
            mesh.append(&tube(ring + Vec3::Z * 0.004, ring - Vec3::Z * 0.014, 0.036, 0.036, 16, TAIL_LAMP));
            mesh.append(&tube(ring - Vec3::Z * 0.008, ring - Vec3::Z * 0.016, 0.029, 0.022, 16, TAIL_LIGHT_BAR));
            mesh.append(&tube(ring - Vec3::Z * 0.009, ring - Vec3::Z * 0.017, 0.016, 0.016, 12, AMBER));
        }
        BodyStyle::Hatchback => {
            // A lamp 0.32 wide and 0.21 high that wraps round the corner, with the reversing light inboard
            let pt = |q: f32, y: f32| hatch_tail_pt(side, q, y);
            lay_lens(&mut mesh, pt, [0.52, 0.84, 0.78, 0.99], out, 2);
            let on = |q0: f32, q1: f32, y0: f32, y1: f32| move |u: f32, v: f32| hatch_tail_pt(side, q0 + (q1 - q0) * u, y0 + (y1 - y0) * v);
            lay_on(&mut mesh, 3, 1, on(0.55, 0.65, 0.80, 0.84), out, 0.013, TAIL_CLEAR);
            lay_on(&mut mesh, 3, 1, on(0.70, 0.81, 0.80, 0.84), out, 0.013, AMBER);
        }
        BodyStyle::Coupe => {
            // An L: the long arm across the tail and round the corner onto the wing, the short one up the corner
            let pt = |q: f32, y: f32| coupe_tail_pt(side, q, y);
            lay_lens(&mut mesh, pt, [0.30, 0.86, 0.755, 0.85], out, 2);
            lay_lens(&mut mesh, pt, [0.70, 0.86, 0.755, 0.925], out, 3);
            let on = |q0: f32, q1: f32, y0: f32, y1: f32| move |u: f32, v: f32| coupe_tail_pt(side, q0 + (q1 - q0) * u, y0 + (y1 - y0) * v);
            lay_on(&mut mesh, 4, 1, on(0.33, 0.50, 0.775, 0.83), out, 0.013, TAIL_CLEAR);
            lay_on(&mut mesh, 2, 3, on(0.73, 0.80, 0.865, 0.915), out, 0.013, AMBER);
        }
    }
    mesh
}

/// A lamp's lens over `q0..q1` across the tail and `y0..y1` up it, where `pt(q, y)` is the point on the body: a black
/// frame, the red lens raised inside it, and `bars` brighter light bars across the lens. Laid flat in one colour a
/// lamp read as a red sticker on the paint.
fn lay_lens(mesh: &mut MeshData, pt: impl Fn(f32, f32) -> Vec3 + Copy, [q0, q1, y0, y1]: [f32; 4], out: Vec3, bars: usize) {
    let on = |a: f32, b: f32, c: f32, d: f32| move |u: f32, v: f32| pt(a + (b - a) * u, c + (d - c) * v);
    // a column every 4 cm keeps the lens on the body's curve round the corner
    let cols = ((q1 - q0) / 0.04).ceil().max(2.0) as usize;
    // the frame shows 8 mm round the lens
    let rim = 0.008;
    lay_on(mesh, cols, 2, on(q0, q1, y0, y1), out, 0.005, GLOSS_BLACK);
    lay_on(mesh, cols, 2, on(q0 + rim, q1 - rim, y0 + rim, y1 - rim), out, 0.010, TAIL_LAMP);
    for k in 0..bars {
        let y = y0 + (y1 - y0) * (k as f32 + 0.5) / bars as f32;
        lay_on(mesh, cols, 1, on(q0 + 2.0 * rim, q1 - 2.0 * rim, y - 0.006, y + 0.006), out, 0.012, TAIL_LIGHT_BAR);
    }
}

fn build_mirror_mesh(side: f32, style: BodyStyle, paint: Material) -> MeshData {
    let mut mesh = MeshData::default();
    let (base, head) = match style {
        BodyStyle::Roadster => (v3(0.80 * side, 0.785, 0.48), v3(0.925 * side, 0.835, 0.45)),
        BodyStyle::Hatchback => (v3(0.805 * side, 0.880, 0.67), v3(0.945 * side, 0.930, 0.63)),
        BodyStyle::Coupe => (v3(0.805 * side, 0.875, 0.52), v3(0.945 * side, 0.925, 0.48)),
    };
    mesh.append(&tube(base, head - Vec3::X * 0.045 * side, 0.017, 0.012, 10, TRIM));
    mesh.append(&rounded_box(
        v3(head.x - 0.064, head.y - 0.036, head.z - 0.034),
        v3(head.x + 0.064, head.y + 0.038, head.z + 0.042),
        0.024,
        paint,
    ));
    mesh.append(&rounded_box(
        v3(head.x - 0.060, head.y - 0.038, head.z - 0.035),
        v3(head.x + 0.060, head.y - 0.014, head.z + 0.035),
        0.012,
        TRIM,
    ));
    // Thin side-indicator LED strip
    mesh.append(&rounded_box(
        v3(head.x - 0.046, head.y - 0.006, head.z + 0.036),
        v3(head.x + 0.046, head.y + 0.004, head.z + 0.043),
        0.002,
        AMBER,
    ));
    mesh.append(&rounded_box(
        v3(head.x - 0.050, head.y - 0.024, head.z - 0.037),
        v3(head.x + 0.050, head.y + 0.024, head.z - 0.029),
        0.003,
        CHROME,
    ));
    mesh
}

fn add_windscreen_wipers(mesh: &mut MeshData, style: BodyStyle) {
    let (y0, z0, dy, dz) = match style {
        BodyStyle::Roadster => (0.885, 0.380, 0.030, -0.054),
        BodyStyle::Hatchback => (0.975, 0.880, 0.030, -0.054),
        BodyStyle::Coupe => (0.955, 0.670, 0.030, -0.054),
    };
    for (px, bx0, bx1) in [(-0.48f32, -0.56f32, -0.04f32), (0.04, -0.02, 0.52)] {
        let zp = z0 + 0.042 * (1.0 - (px / 0.72).powi(2)).max(0.0);
        mesh.append(&tube(v3(px, y0 - 0.01, zp + 0.01), v3(px, y0 + 0.015, zp - 0.01), 0.010, 0.008, 8, TRIM));
        let arm_end = v3((bx0 + bx1) * 0.5, y0 + dy * 0.9, zp + dz * 0.9);
        mesh.append(&tube(v3(px, y0 + 0.012, zp - 0.008), arm_end, 0.006, 0.005, 6, TRIM));
        let z_left = z0 + dz + 0.042 * (1.0 - (bx0 / 0.72).powi(2)).max(0.0);
        let z_right = z0 + dz + 0.042 * (1.0 - (bx1 / 0.72).powi(2)).max(0.0);
        mesh.append(&tube(v3(bx0, y0 + dy, z_left), v3(bx1, y0 + dy, z_right), 0.0055, 0.0055, 6, RUBBER));
    }
}

fn add_rearview_mirror(mesh: &mut MeshData, style: BodyStyle) {
    let top_mid = match style {
        BodyStyle::Roadster => v3(0.0, 1.150, -0.14),
        BodyStyle::Hatchback => v3(0.0, 1.335, 0.21),
        BodyStyle::Coupe => v3(0.0, 1.280, 0.04),
    };
    mesh.append(&tube(top_mid + v3(0.0, 0.03, 0.02), top_mid, 0.010, 0.008, 8, TRIM));
    mesh.append(&rounded_box(top_mid + v3(-0.105, -0.028, -0.018), top_mid + v3(0.105, 0.024, 0.016), 0.006, TRIM));
    mesh.append(&rounded_box(top_mid + v3(-0.095, -0.022, -0.020), top_mid + v3(0.095, 0.018, -0.014), 0.002, CHROME));
}

fn build_exhaust_mesh(style: BodyStyle) -> MeshData {
    let mut mesh = MeshData::default();
    let (y_pipe, z_front, z_sil, z_tip) = match style {
        BodyStyle::Roadster => (0.208, 0.88, -1.76, -1.965),
        BodyStyle::Hatchback => (0.212, 0.75, -1.90, -2.11),
        BodyStyle::Coupe => (0.212, 0.90, -2.12, -2.32),
    };
    let add_tip = |m: &mut MeshData, x: f32, r: f32| {
        m.append(&tube(v3(x, y_pipe, z_sil), v3(x, y_pipe, z_tip), r * 0.92, r, 16, CHROME));
        m.append(&tube(v3(x, y_pipe, z_tip + 0.04), v3(x, y_pipe, z_tip - 0.002), r * 0.78, r * 0.78, 14, TRIM));
    };
    match style {
        BodyStyle::Hatchback => {
            mesh.append(&tube(v3(-0.12, y_pipe, z_front), v3(-0.12, y_pipe, -1.52), 0.026, 0.026, 10, BARE_STEEL));
            mesh.append(&rounded_box(v3(-0.50, y_pipe - 0.045, z_sil), v3(0.50, y_pipe + 0.045, -1.58), 0.02, BARE_STEEL));
            add_tip(&mut mesh, -0.46, 0.040);
            add_tip(&mut mesh, 0.46, 0.040);
        }
        BodyStyle::Roadster => {
            mesh.append(&tube(v3(-0.24, y_pipe, z_front), v3(-0.36, y_pipe, -1.48), 0.025, 0.025, 10, BARE_STEEL));
            mesh.append(&rounded_box(v3(-0.48, y_pipe - 0.045, z_sil), v3(-0.24, y_pipe + 0.045, -1.50), 0.02, BARE_STEEL));
            add_tip(&mut mesh, -0.34, 0.032);
            add_tip(&mut mesh, -0.43, 0.032);
        }
        BodyStyle::Coupe => {
            for sx in [-1.0f32, 1.0] {
                mesh.append(&tube(v3(sx * 0.14, y_pipe, z_front), v3(sx * 0.34, y_pipe, -1.56), 0.026, 0.026, 10, BARE_STEEL));
            }
            mesh.append(&rounded_box(v3(-0.46, y_pipe - 0.048, z_sil), v3(0.46, y_pipe + 0.048, -1.62), 0.02, BARE_STEEL));
            for x in [-0.41, -0.32, 0.32, 0.41] {
                add_tip(&mut mesh, x, 0.034);
            }
        }
    }
    mesh
}

fn hatch_door_mesh(side: f32, front: bool, paint: Material) -> MeshData {
    let mut mesh = MeshData::default();
    if front {
        build_side_panel(
            &mut mesh, side, |_| 0.880, |_| -0.118, Some(0.345), hatch_crease_y, hatch_belt_y,
            hatch_side_pt, true, paint,
        );
    } else {
        build_side_panel(
            &mut mesh, side, |_| -0.122, hatch_rear_door_back, Some(0.345), hatch_crease_y, hatch_belt_y,
            hatch_side_pt, true, paint,
        );
    }
    mesh
}

/// The lower tailgate, up to the glass, and the pillars either side of the glass. Its edges are the quarter
/// panels' rear edges, so the corner has no gap.
fn hatch_tailgate_mesh(paint: Material) -> MeshData {
    let mut mesh = MeshData::default();
    let grid = tail_grid(&[0.555, 0.65, 0.75, 0.85, 0.92, 0.985], 12, |y| hatch_side_x(hatch_tail_z(y), y, true), hatch_tail_pt);
    solid_tail(&mut mesh, &grid, paint);
    for sx in [-1.0f32, 1.0] {
        ribbon(&mut mesh, &HATCH_CABIN.sail(sx), &HATCH_CABIN.back_edge(sx), Vec3::X * sx + Vec3::NEG_Z * 0.4 + Vec3::Y * 0.3, paint);
    }
    // the number plate, in a recess
    let z_plate = hatch_tail_z(0.66);
    mesh.append(&rounded_box(v3(-0.27, 0.60, z_plate - 0.004), v3(0.27, 0.72, z_plate + 0.012), 0.004, TRIM));
    let plate = Material::new(Vec3::new(0.82, 0.66, 0.10), 0.32, 0.0, Surface::Plain);
    mesh.append(&rounded_box(v3(-0.255, 0.608, z_plate - 0.014), v3(0.255, 0.712, z_plate - 0.002), 0.003, plate));
    add_plate_letters(&mut mesh, "K472 VRN", v3(0.0, 0.66, z_plate - 0.015), -1.0, 0.064, TRIM);
    mesh
}

fn roadster_wing_mesh(side: f32, axle_z: f32, paint: Material) -> MeshData {
    let mut mesh = MeshData::default();
    let z_front = |y: f32| if y < 0.50 { 1.630 } else { ROADSTER.zf - 0.05 };
    build_arch_panel(
        &mut mesh, side, axle_z, roadster::ARCH_Y, roadster::ARCH_R, roadster::ARCH_R + 0.050, 0.195,
        roadster::crease_y, |_| ROADSTER.zf - 1.55, z_front, roadster::side_pt, paint,
    );
    build_side_panel(
        &mut mesh, side, z_front, |_| ROADSTER.zf - 1.55, None, roadster::crease_y, roadster::belt_y,
        roadster::side_pt, false, paint,
    );
    let cols = 10;
    let mut ledge = vec![Vec::with_capacity(cols + 1), Vec::with_capacity(cols + 1)];
    for c in 0..=cols {
        let z = ROADSTER.zf - 1.55 + (ROADSTER.zf - 0.05 - (ROADSTER.zf - 1.55)) * (c as f32 / cols as f32);
        let outer = roadster::side_pt(side, z, roadster::belt_y(z), true);
        let inner_x = side * (roadster::bonnet_w(z) + 0.004);
        ledge[0].push(outer - Vec3::X * side * 0.00025);
        ledge[1].push(Vec3::new(inner_x, roadster::belt_y(z) + 0.004, roadster::wrap_z(z, 0.85)));
    }
    stitch_grid_toward(&mut mesh, &ledge, Vec3::Y, paint);
    mesh
}

fn roadster_quarter_mesh(side: f32, axle_z: f32, paint: Material) -> MeshData {
    let mut mesh = MeshData::default();
    let z_back = |y: f32| if y < 0.50 { -1.620 } else { roadster::tail_z(y) };
    build_arch_panel(
        &mut mesh, side, axle_z, roadster::ARCH_Y, roadster::ARCH_R, roadster::ARCH_R + 0.050, 0.195,
        roadster::crease_y, z_back, |_| -0.650, roadster::side_pt, paint,
    );
    build_side_panel(
        &mut mesh, side, |_| -0.650, z_back, None, roadster::crease_y, roadster::belt_y,
        roadster::side_pt, false, paint,
    );
    let cols = 10;
    let mut deck_ledge = vec![Vec::with_capacity(cols + 1), Vec::with_capacity(cols + 1)];
    for c in 0..=cols {
        let z = -0.650 + (roadster::tail_z(0.80) - -0.650) * (c as f32 / cols as f32);
        let outer = roadster::side_pt(side, z, roadster::belt_y(z), true);
        let inner_x = side * (roadster::boot_w(z) + 0.004);
        deck_ledge[0].push(outer - Vec3::X * side * 0.00025);
        deck_ledge[1].push(Vec3::new(inner_x, roadster::belt_y(z) + 0.004, roadster::wrap_z(z, 0.82)));
    }
    stitch_grid_toward(&mut mesh, &deck_ledge, Vec3::Y, paint);
    mesh
}

fn coupe_wing_mesh(side: f32, axle_z: f32, paint: Material) -> MeshData {
    let mut mesh = MeshData::default();
    let arch_r = COUPE_LAYOUT.radius + 0.032;
    let z_front = |y: f32| if y < 0.555 { 1.785 } else { COUPE.zf - 0.05 };
    build_arch_panel(
        &mut mesh, side, axle_z, COUPE_LAYOUT.radius, arch_r, arch_r + 0.056, 0.205,
        coupe_crease_y, |_| 0.720, z_front, coupe_side_pt, paint,
    );
    build_side_panel(
        &mut mesh, side, z_front, |_| 0.720, None, coupe_crease_y, coupe_belt_y,
        coupe_side_pt, false, paint,
    );
    let cols = 10;
    let mut ledge = vec![Vec::with_capacity(cols + 1), Vec::with_capacity(cols + 1)];
    for c in 0..=cols {
        let z = 0.720 + (COUPE.zf - 0.05 - 0.720) * (c as f32 / cols as f32);
        let outer = coupe_side_pt(side, z, coupe_belt_y(z), true);
        let inner_x = side * (coupe_bonnet_w(z) + 0.004);
        ledge[0].push(outer - Vec3::X * side * 0.00025);
        ledge[1].push(Vec3::new(inner_x, coupe_belt_y(z) + 0.005, coupe_wrap_z(z, 0.85)));
    }
    stitch_grid_toward(&mut mesh, &ledge, Vec3::Y, paint);
    // Signature side fender gill vent behind the front arch
    let x_gill = coupe_side_x(0.84, 0.71, false) * side;
    mesh.append(&rounded_box(
        v3((x_gill - 0.006 * side).min(x_gill + 0.004 * side), 0.675, 0.785),
        v3((x_gill - 0.006 * side).max(x_gill + 0.004 * side), 0.745, 0.915),
        0.003,
        TRIM,
    ));
    mesh.append(&rounded_box(
        v3((x_gill + 0.001 * side).min(x_gill + 0.007 * side), 0.706, 0.795),
        v3((x_gill + 0.001 * side).max(x_gill + 0.007 * side), 0.714, 0.905),
        0.002,
        CHROME,
    ));
    mesh
}

fn coupe_quarter_mesh(side: f32, axle_z: f32, paint: Material) -> MeshData {
    let mut mesh = MeshData::default();
    let arch_r = COUPE_LAYOUT.radius + 0.032;
    let z_back = |y: f32| if y < COUPE_BUMPER_TOP + 0.005 { -1.760 } else { coupe_tail_z(y) };
    build_arch_panel(
        &mut mesh, side, axle_z, COUPE_LAYOUT.radius, arch_r, arch_r + 0.056, 0.205,
        coupe_crease_y, z_back, |_| -0.585, coupe_side_pt, paint,
    );
    build_side_panel(
        &mut mesh, side, |_| -0.585, z_back, None, coupe_crease_y, coupe_belt_y,
        coupe_side_pt, false, paint,
    );
    let cols = 10;
    let mut deck_ledge = vec![Vec::with_capacity(cols + 1), Vec::with_capacity(cols + 1)];
    for c in 0..=cols {
        let z = COUPE.zf - 3.84 + (coupe_tail_z(0.95) - (COUPE.zf - 3.84)) * (c as f32 / cols as f32);
        let outer = coupe_side_pt(side, z, coupe_belt_y(z), true);
        let inner_x = side * (coupe_boot_w(z) + 0.004);
        deck_ledge[0].push(outer - Vec3::X * side * 0.00025);
        deck_ledge[1].push(Vec3::new(inner_x, coupe_belt_y(z) + 0.004, coupe_wrap_z(z, 0.82)));
    }
    stitch_grid_toward(&mut mesh, &deck_ledge, Vec3::Y, paint);
    mesh
}

fn build_sill_mesh(side: f32, z0: f32, z1: f32, y_bot: f32, y_top: f32, pt_fn: impl Fn(f32, f32, f32, bool) -> Vec3, paint: Material) -> MeshData {
    let mut mesh = MeshData::default();
    let cols = 10;
    let mut lower = vec![Vec::new(); 3];
    let mut upper = vec![Vec::new(); 3];
    for c in 0..=cols {
        let z = z0 + (z1 - z0) * (c as f32 / cols as f32);
        let y_split = y_bot + 0.045;
        for (r, row) in lower.iter_mut().enumerate().take(3) {
            let y = y_bot + (y_split - y_bot) * (r as f32 / 2.0);
            row.push(pt_fn(side, z, y, false));
        }
        for (r, row) in upper.iter_mut().enumerate().take(3) {
            let y = y_split + (y_top - y_split) * (r as f32 / 2.0);
            let mut p = pt_fn(side, z, y, false);
            if r == 0 {
                p.x -= side * 0.00025;
            }
            row.push(p);
        }
    }
    let outward = Vec3::X * side - Vec3::Y * 0.25;
    stitch_grid_toward(&mut mesh, &lower, outward, TRIM);
    stitch_grid_toward(&mut mesh, &upper, outward, paint);
    mesh
}

fn build_seat_cushion(half: Vec3) -> MeshData {
    let mut mesh = MeshData::default();
    mesh.append(&rounded_box(v3(-half.x * 0.65, -half.y * 0.85, -half.z), v3(half.x * 0.65, half.y * 0.65, half.z), 0.035, LEATHER));
    for sx in [-1.0f32, 1.0] {
        mesh.append(&rounded_box(
            v3((sx * half.x * 0.60).min(sx * half.x), -half.y * 0.70, -half.z * 0.92),
            v3((sx * half.x * 0.60).max(sx * half.x), half.y * 1.05, half.z * 0.95),
            0.032,
            LEATHER,
        ));
    }
    mesh
}

fn build_seat_back(spec: &PartSpec, center: Vec3) -> MeshData {
    let mut mesh = MeshData::default();
    let Some((hull, _)) = Hull::from_points(&spec.corners).map(|h| h.centered()) else { return mesh };
    let half = (hull.max - hull.min) * 0.5;
    if half.x > 0.35 {
        return rounded_hull(&hull, 0.05, LEATHER);
    }
    let _ = center;
    // Contoured sport bucket backrest with side rib bolsters
    mesh.append(&rounded_box(v3(-half.x * 0.62, -half.y * 0.95, -half.z * 0.85), v3(half.x * 0.62, half.y * 0.95, half.z * 0.75), 0.035, LEATHER));
    for sx in [-1.0f32, 1.0] {
        mesh.append(&rounded_box(
            v3((sx * half.x * 0.58).min(sx * half.x), -half.y * 0.82, -half.z * 0.65),
            v3((sx * half.x * 0.58).max(sx * half.x), half.y * 0.75, half.z * 1.15),
            0.030,
            LEATHER,
        ));
    }
    mesh
}

fn build_dashboard_mesh(hull: &Hull) -> MeshData {
    let mut mesh = rounded_hull(hull, 0.045, TRIM);
    let half = (hull.max - hull.min) * 0.5;
    // Soft upper dash pad + brushed trim accent strip
    mesh.append(&rounded_box(v3(-half.x * 0.94, half.y * 0.45, -half.z * 0.85), v3(half.x * 0.94, half.y * 0.95, half.z * 0.80), 0.025, TRIM));
    mesh.append(&rounded_box(v3(-half.x * 0.88, half.y * 0.15, -half.z * 0.98), v3(half.x * 0.88, half.y * 0.28, -half.z * 0.78), 0.006, ALUMINIUM));
    // Center infotainment screen bezel & glossy screen face
    mesh.append(&rounded_box(v3(-0.105, -0.02, -half.z - 0.015), v3(0.105, 0.115, -half.z + 0.015), 0.008, TRIM));
    let screen = Material::new(Vec3::new(0.03, 0.06, 0.09), 0.04, 0.1, Surface::Plain);
    mesh.append(&rounded_box(v3(-0.092, -0.008, -half.z - 0.018), v3(0.092, 0.102, -half.z - 0.008), 0.002, screen));
    // Air vents (left, center pair, right)
    for vx in [-0.52f32, -0.06, 0.06, 0.52] {
        let vy = if vx.abs() < 0.15 { -0.06 } else { 0.02 };
        mesh.append(&rounded_box(v3(vx - 0.042, vy - 0.024, -half.z - 0.012), v3(vx + 0.042, vy + 0.024, half.z * 0.2), 0.004, ALUMINIUM));
        mesh.append(&rounded_box(v3(vx - 0.036, vy - 0.018, -half.z - 0.015), v3(vx + 0.036, vy + 0.018, -half.z), 0.002, TRIM));
    }
    // Center console spine & handbrake lever
    mesh.append(&rounded_box(v3(-0.11, -half.y - 0.26, -0.78), v3(0.11, -half.y + 0.04, 0.0), 0.025, TRIM));
    mesh.append(&tube(v3(0.05, -half.y - 0.06, -0.58), v3(0.05, -half.y + 0.03, -0.42), 0.014, 0.012, 8, LEATHER));
    mesh
}

fn build_instruments_mesh(hull: &Hull) -> MeshData {
    let mut mesh = rounded_hull(hull, 0.025, TRIM);
    let dial_face = Material::new(Vec3::new(0.04, 0.045, 0.05), 0.1, 0.1, Surface::Plain);
    let needle = Material::new(Vec3::new(0.85, 0.10, 0.04), 0.2, 0.0, Surface::Plain);
    for dx in [-0.072f32, 0.072] {
        mesh.append(&tube(v3(dx, 0.0, -0.03), v3(dx, 0.0, -0.068), 0.048, 0.052, 18, CHROME));
        mesh.append(&tube(v3(dx, 0.0, -0.04), v3(dx, 0.0, -0.064), 0.042, 0.042, 18, dial_face));
        mesh.append(&rounded_box(v3(dx - 0.003, -0.002, -0.068), v3(dx + 0.026, 0.003, -0.062), 0.001, needle));
    }
    mesh.append(&rounded_box(v3(-0.026, -0.026, -0.064), v3(0.026, 0.028, -0.058), 0.002, Material::new(Vec3::new(0.08, 0.16, 0.24), 0.1, 0.0, Surface::Plain)));
    mesh
}

fn build_door_card_mesh(hull: &Hull, side: f32) -> MeshData {
    let mut mesh = rounded_hull(hull, 0.012, TRIM);
    let half = (hull.max - hull.min) * 0.5;
    let in_x = -side;
    // Padded leather armrest bolster
    mesh.append(&rounded_box(
        v3((in_x * 0.005).min(in_x * 0.055), -0.05, -half.z * 0.45),
        v3((in_x * 0.005).max(in_x * 0.055), 0.01, half.z * 0.55),
        0.014,
        LEATHER,
    ));
    // Speaker grille & chrome door release handle
    mesh.append(&tube(v3(0.0, -half.y * 0.50, half.z * 0.55), v3(in_x * 0.022, -half.y * 0.50, half.z * 0.55), 0.068, 0.068, 16, TRIM));
    mesh.append(&rounded_box(
        v3((in_x * 0.010).min(in_x * 0.028), half.y * 0.35, -0.08),
        v3((in_x * 0.010).max(in_x * 0.028), half.y * 0.46, 0.02),
        0.004,
        CHROME,
    ));
    mesh
}

const fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Gives a part the look of one: pressed panels, moulded plastic, padded seats. What it hits things with
/// is still the plain shape in `parts`.
/// A thin patch lying on a body surface: `at(u, v)` is a point on that surface for `u` and `v` from 0 to 1, and `out` is
/// roughly the way it faces. It stands `lift` proud of the surface, with a skirt back down to it so that it has an edge.
fn lay_on(mesh: &mut MeshData, cols: usize, rows: usize, at: impl Fn(f32, f32) -> Vec3, out: Vec3, lift: f32, material: Material) {
    let point = |c: usize, r: usize| {
        let (u, v) = (c as f32 / cols as f32, r as f32 / rows as f32);
        let e = 0.02;
        let along = at((u + e).min(1.0), v) - at((u - e).max(0.0), v);
        let up = at(u, (v + e).min(1.0)) - at(u, (v - e).max(0.0));
        let n = along.cross(up).normalize_or(out);
        (at(u, v), if n.dot(out) < 0.0 { -n } else { n })
    };
    let grid: Vec<Vec<(Vec3, Vec3)>> = (0..=rows).map(|r| (0..=cols).map(|c| point(c, r)).collect()).collect();
    let lifted: Vec<Vec<Vec3>> = grid.iter().map(|r| r.iter().map(|&(p, n)| p + n * lift).collect()).collect();
    stitch_grid_toward(mesh, &lifted, out, material);
    let centre = grid[rows / 2][cols / 2].0;
    let edges: [Vec<(Vec3, Vec3)>; 4] = [
        grid[0].clone(),
        grid[rows].clone(),
        grid.iter().map(|r| r[0]).collect(),
        grid.iter().map(|r| r[cols]).collect(),
    ];
    for edge in edges {
        let rim: Vec<Vec3> = edge.iter().map(|&(p, n)| p + n * lift).collect();
        let foot: Vec<Vec3> = edge.iter().map(|&(p, n)| p - n * 0.003).collect();
        let away = edge[edge.len() / 2].0 - centre;
        stitch_grid_toward(mesh, &[rim, foot], away, material);
    }
}

/// A point on the hatchback's tail `q` metres out from the middle and `y` up: across the tailgate, then
/// round the corner and forward along the quarter panel.
fn hatch_tail_pt(side: f32, q: f32, y: f32) -> Vec3 {
    let zc = hatch_tail_z(y);
    let w = hatch_side_x(zc, y, true);
    if q <= w {
        let frac = (q / (0.875 * hatch_plan_scale(zc))).min(1.0);
        Vec3::new(side * q, y, hatch_wrap_z(zc, frac))
    } else {
        hatch_side_pt(side, zc + (q - w), y, true)
    }
}

fn coupe_tail_pt(side: f32, q: f32, y: f32) -> Vec3 {
    let zc = coupe_tail_z(y);
    let w = coupe_side_x(zc, y, true);
    if q <= w {
        let frac = (q / (0.882 * coupe_plan_scale(zc))).min(1.0);
        Vec3::new(side * q, y, coupe_wrap_z(zc, frac))
    } else {
        coupe_side_pt(side, zc + (q - w), y, true)
    }
}

/// The tail's panel from side to side at these heights, as wide as the quarter panels' rear edges so that they meet.
fn tail_grid(rows: &[f32], cols: usize, width: impl Fn(f32) -> f32, pt: impl Fn(f32, f32, f32) -> Vec3) -> Vec<Vec<Vec3>> {
    rows.iter()
        .map(|&y| {
            let w = width(y);
            (0..=cols).map(|c| {
                let u = -1.0 + 2.0 * c as f32 / cols as f32;
                pt(if u < 0.0 { -1.0 } else { 1.0 }, u.abs() * w, y)
            }).collect()
        })
        .collect()
}

/// A panel with flanges and a solid back from a grid of points, facing rearwards.
fn solid_tail(mesh: &mut MeshData, grid: &[Vec<Vec3>], paint: Material) {
    let centre = grid[grid.len() / 2][grid[0].len() / 2];
    stitch_grid_toward(mesh, grid, Vec3::NEG_Z, paint);
    add_grid_flanges(mesh, grid, Vec3::Z * 0.02, centre + Vec3::Z * 0.2, paint);
    add_inner_sheet(mesh, grid, Vec3::Z * 0.022, Vec3::Z, paint);
}

/// A closed body's pillar between two panes, from the cabin's description.
fn pillar_look(cabin: &Cabin, side: f32, which: usize, paint: Material) -> MeshData {
    let mut mesh = MeshData::default();
    let [a, b] = &cabin.pillars(side)[which];
    ribbon(&mut mesh, a, b, Vec3::X * side + Vec3::Y * 0.4, paint);
    mesh
}

/// A band across the top of the glass, from `top(u)` (u from -1 to 1) a little way down the pane, which
/// bulges by `bulge` in the middle.
fn header_look(top: impl Fn(f32) -> Vec3, glass_top: [Vec3; 2], down: f32, bulge: Vec3, outward: Vec3, paint: Material) -> MeshData {
    let mut mesh = MeshData::default();
    let [left, right] = glass_top;
    build_pillar_mesh(
        &mut mesh, 10, 2,
        |u, v| {
            let on_glass = left.lerp(right, u) + bulge * 4.0 * u * (1.0 - u) + Vec3::NEG_Y * down;
            top(-1.0 + 2.0 * u).lerp(on_glass, v)
        },
        outward, Vec3::NEG_Y * 0.016, paint, TRIM,
    );
    mesh
}

/// Everything painted that's part of a car's body, in car space, and how far a dent tucks it in.
/// `None` for a part with no body to show.
fn panel_look(layout: Layout, spec_name: &str) -> Option<(MeshData, Vec3)> {
    let paint = layout.paint;
    let side = if spec_name.starts_with("left") { 1.0 } else { -1.0 };
    let name = spec_name.trim_start_matches("left ").trim_start_matches("right ");
    let tuck = |d: f32| Vec3::X * -side * d;
    let mut m = MeshData::default();
    match layout.style {
        BodyStyle::Hatchback => {
            let cabin = &HATCH_CABIN;
            let z_roof = (HATCH.zf - cabin.roof_x.1, HATCH.zf - cabin.roof_x.0);
            match name {
                "wing" => return Some((hatch_wing_mesh(side, layout.axles[0], paint), tuck(0.04))),
                "quarter panel" => return Some((hatch_quarter_mesh(side, layout.axles[1], paint), tuck(0.04))),
                "front door" => {
                    m = hatch_door_mesh(side, true, paint);
                    let out = hatch_side_x(0.02, hatch_crease_y(0.02), true);
                    build_door_handle(&mut m, side, out * side, hatch_crease_y(0.02) + 0.055, 0.02, paint);
                    return Some((m, tuck(0.04)));
                }
                "rear door" => {
                    m = hatch_door_mesh(side, false, paint);
                    let out = hatch_side_x(-0.88, hatch_crease_y(-0.88), true);
                    build_door_handle(&mut m, side, out * side, hatch_crease_y(-0.88) + 0.055, -0.84, paint);
                    return Some((m, tuck(0.04)));
                }
                "sill" => return Some((build_sill_mesh(side, -0.85, 0.884, 0.21, 0.341, hatch_side_pt, paint), tuck(0.03))),
                "bonnet" => {
                    build_horizontal_panel(&mut m, 12, 12, 0.968, HATCH.zf - 0.08, hatch_bonnet_pt, 0.015, paint, TRIM);
                    return Some((m, Vec3::NEG_Y * 0.025));
                }
                "roof" => {
                    build_horizontal_panel(&mut m, 12, 16, z_roof.0, z_roof.1, hatch_roof_pt, 0.016, paint, HEADLINING);
                    return Some((m, Vec3::NEG_Y * 0.025));
                }
                "tailgate" => return Some((hatch_tailgate_mesh(paint), Vec3::Z * 0.04)),
                "A pillar" => m = pillar_look(cabin, side, 0, paint),
                "B pillar" => m = pillar_look(cabin, side, 1, paint),
                "C pillar" => m = pillar_look(cabin, side, 2, paint),
                "roof rail" => {
                    let [glass, roof] = cabin.rail(side);
                    ribbon(&mut m, &glass, &roof, Vec3::X * side + Vec3::Y, paint);
                }
                "windscreen header" => {
                    let [_, _, tr, tl] = cabin.screen_corners();
                    m = header_look(|u| hatch_roof_pt(u, z_roof.1), [tl, tr], 0.05, Vec3::Z * 0.03, Vec3::Y + Vec3::Z * 0.3, paint);
                }
                "tailgate header" => {
                    let [_, _, tr, tl] = cabin.back_corners();
                    m = header_look(|u| hatch_roof_pt(u, z_roof.0), [tl, tr], 0.05, Vec3::NEG_Z * 0.03, Vec3::Y - Vec3::Z * 0.3, paint);
                }
                "scuttle" => {
                    build_pillar_mesh(
                        &mut m, 12, 2,
                        |u, v| hatch_bonnet_pt(-1.0 + 2.0 * u, 0.875 + 0.095 * v) + v3(0.0, -0.010, 0.0),
                        Vec3::Y + Vec3::Z * 0.2, Vec3::NEG_Y * 0.020, TRIM, TRIM,
                    );
                    return Some((m, Vec3::NEG_Y * 0.03));
                }
                "rear panel" => {
                    // behind the bumper, in case it comes off
                    let grid = tail_grid(&[0.40, 0.48, 0.56], 10, |y| hatch_side_x(hatch_tail_z(y) + 0.03, y, false), |side, q, y| hatch_tail_pt(side, q, y) + Vec3::Z * 0.03);
                    solid_tail(&mut m, &grid, paint);
                    return Some((m, Vec3::Z * 0.04));
                }
                _ => return None,
            }
            Some((m, if name == "roof rail" { Vec3::ZERO } else { tuck(0.03) }))
        }
        BodyStyle::Roadster => {
            let cabin = &ROADSTER_CABIN;
            match name {
                "wing" => return Some((roadster_wing_mesh(side, layout.axles[0], paint), tuck(0.04))),
                "quarter panel" => return Some((roadster_quarter_mesh(side, layout.axles[1], paint), tuck(0.04))),
                "front door" => {
                    build_side_panel(
                        &mut m, side, |_| ROADSTER.zf - 1.55, |_| -0.646, Some(0.344), roadster::crease_y, roadster::belt_y,
                        roadster::side_pt, true, paint,
                    );
                    let out = roadster::side_x(-0.20, 0.74, true);
                    build_door_handle(&mut m, side, out * side, 0.70, -0.20, CHROME);
                    return Some((m, tuck(0.04)));
                }
                "sill" => return Some((build_sill_mesh(side, -0.650, 0.654, 0.195, 0.340, roadster::side_pt, paint), tuck(0.03))),
                "bonnet" => {
                    build_horizontal_panel(&mut m, 12, 12, ROADSTER.zf - 1.55, ROADSTER.zf - 0.10, roadster::bonnet_pt, 0.015, paint, TRIM);
                    return Some((m, Vec3::NEG_Y * 0.025));
                }
                "boot lid" => {
                    build_horizontal_panel(&mut m, 12, 10, roadster::tail_z(0.82), ROADSTER.zf - 2.70, roadster::boot_pt, 0.015, paint, TRIM);
                    return Some((m, Vec3::NEG_Y * 0.025));
                }
                "A pillar" => m = pillar_look(cabin, side, 0, paint),
                "B pillar" => m = pillar_look(cabin, side, 1, paint),
                "windscreen header" => {
                    let [_, _, tr, tl] = cabin.screen_corners();
                    let bulge = Vec3::Z * 0.03;
                    m = header_look(|u| tl.lerp(tr, (u + 1.0) * 0.5) + bulge * (1.0 - u * u) + Vec3::Y * 0.014, [tl, tr], 0.045, bulge, Vec3::Y + Vec3::Z * 0.3, paint);
                }
                "roll hoop" => {
                    let cx = 0.36 * side;
                    let r = 0.145;
                    for k in 0..10 {
                        let a0 = k as f32 * PI / 10.0;
                        let a1 = (k + 1) as f32 * PI / 10.0;
                        let p0 = v3(cx + a0.cos() * r, 0.90 + a0.sin() * 0.18, -0.62);
                        let p1 = v3(cx + a1.cos() * r, 0.90 + a1.sin() * 0.18, -0.62);
                        m.append(&tube(p0, p1, 0.024, 0.024, 10, TRIM));
                    }
                    m.append(&tube(v3(cx + r, 0.74, -0.62), v3(cx + r, 0.90, -0.62), 0.024, 0.024, 10, TRIM));
                    m.append(&tube(v3(cx - r, 0.74, -0.62), v3(cx - r, 0.90, -0.62), 0.024, 0.024, 10, TRIM));
                    m.append(&rounded_box(v3(-0.20, 0.75, -0.635), v3(0.20, 0.92, -0.615), 0.004, TRIM));
                    return Some((m, Vec3::ZERO));
                }
                "scuttle" => {
                    build_pillar_mesh(
                        &mut m, 12, 2,
                        |u, v| roadster::bonnet_pt(-1.0 + 2.0 * u, ROADSTER.zf - 1.55 - 0.03 * v) + v3(0.0, -0.008, 0.0),
                        Vec3::Y + Vec3::Z * 0.2, Vec3::NEG_Y * 0.018, TRIM, TRIM,
                    );
                    return Some((m, Vec3::NEG_Y * 0.03));
                }
                "rear panel" => {
                    let grid = tail_grid(&[0.50, 0.60, 0.70, 0.82], 12, |y| roadster::side_x(roadster::tail_z(y), y, true), roadster::tail_pt);
                    solid_tail(&mut m, &grid, paint);
                    return Some((m, Vec3::Z * 0.04));
                }
                _ => return None,
            }
            Some((m, tuck(0.03)))
        }
        BodyStyle::Coupe => {
            let cabin = &COUPE_CABIN;
            let z_roof = (COUPE.zf - cabin.roof_x.1, COUPE.zf - cabin.roof_x.0);
            match name {
                "wing" => return Some((coupe_wing_mesh(side, layout.axles[0], paint), tuck(0.04))),
                "quarter panel" => return Some((coupe_quarter_mesh(side, layout.axles[1], paint), tuck(0.04))),
                "front door" => {
                    build_side_panel(
                        &mut m, side, |_| 0.715, |_| -0.580, Some(0.340), coupe_crease_y, coupe_belt_y,
                        coupe_side_pt, true, paint,
                    );
                    let out = coupe_side_x(-0.36, coupe_crease_y(-0.36), true);
                    build_door_handle(&mut m, side, out * side, coupe_crease_y(-0.36) + 0.055, -0.36, paint);
                    return Some((m, tuck(0.04)));
                }
                "sill" => return Some((build_sill_mesh(side, -0.585, 0.720, 0.205, 0.340, coupe_side_pt, paint), tuck(0.03))),
                "bonnet" => {
                    build_horizontal_panel(&mut m, 14, 12, 0.735, COUPE.zf - 0.07, coupe_bonnet_pt, 0.015, paint, TRIM);
                    return Some((m, Vec3::NEG_Y * 0.025));
                }
                "roof" => {
                    build_horizontal_panel(&mut m, 12, 10, z_roof.0, z_roof.1, coupe_roof_pt, 0.016, paint, HEADLINING);
                    return Some((m, Vec3::NEG_Y * 0.025));
                }
                "boot lid" => {
                    build_horizontal_panel(&mut m, 12, 12, COUPE.zf - 4.43, COUPE.zf - 3.84, coupe_boot_pt, 0.015, paint, TRIM);
                    return Some((m, Vec3::NEG_Y * 0.025));
                }
                "A pillar" => m = pillar_look(cabin, side, 0, paint),
                "B pillar" => m = pillar_look(cabin, side, 1, paint),
                "C pillar" => m = pillar_look(cabin, side, 2, paint),
                "roof rail" => {
                    let [glass, roof] = cabin.rail(side);
                    ribbon(&mut m, &glass, &roof, Vec3::X * side + Vec3::Y, paint);
                }
                "windscreen header" => {
                    let [_, _, tr, tl] = cabin.screen_corners();
                    m = header_look(|u| coupe_roof_pt(u, z_roof.1), [tl, tr], 0.05, Vec3::Z * 0.03, Vec3::Y + Vec3::Z * 0.3, paint);
                }
                "rear header" => {
                    let [_, _, tr, tl] = cabin.back_corners();
                    m = header_look(|u| coupe_roof_pt(u, z_roof.0), [tl, tr], 0.05, Vec3::NEG_Z * 0.03, Vec3::Y - Vec3::Z * 0.3, paint);
                }
                "scuttle" => {
                    build_pillar_mesh(
                        &mut m, 12, 2,
                        |u, v| coupe_bonnet_pt(-1.0 + 2.0 * u, 0.700 + 0.075 * v) + v3(0.0, -0.010, 0.0),
                        Vec3::Y + Vec3::Z * 0.2, Vec3::NEG_Y * 0.020, TRIM, TRIM,
                    );
                    return Some((m, Vec3::NEG_Y * 0.03));
                }
                "rear panel" => {
                    let grid = tail_grid(&[COUPE_BUMPER_TOP, 0.78, 0.86, 0.93], 12, |y| coupe_side_x(coupe_tail_z(y), y, true), coupe_tail_pt);
                    solid_tail(&mut m, &grid, paint);
                    return Some((m, Vec3::Z * 0.04));
                }
                _ => return None,
            }
            Some((m, if name == "roof rail" { Vec3::ZERO } else { tuck(0.03) }))
        }
    }
}

/// The glass of a car, in car space.
fn glass_look(layout: Layout, spec_name: &str, stuff: Stuff) -> MeshData {
    let style = layout.style;
    let side = if spec_name.starts_with("left") { 1.0 } else { -1.0 };
    let name = spec_name.trim_start_matches("left ").trim_start_matches("right ");
    let centre = spec_name == "rear window";
    let mut m = MeshData::default();
    let cabin = match style {
        BodyStyle::Hatchback => &HATCH_CABIN,
        BodyStyle::Coupe => &COUPE_CABIN,
        BodyStyle::Roadster => &ROADSTER_CABIN,
    };
    if stuff == Stuff::Windscreen {
        let [bl, br, tr, tl] = cabin.screen_corners();
        build_pane(&mut m, &[bl, tl], &[br, tr], Vec3::Z * 0.03, 0.045);
        add_windscreen_wipers(&mut m, style);
        add_rearview_mirror(&mut m, style);
    } else if centre {
        let [bl, br, tr, tl] = cabin.back_corners();
        build_pane(&mut m, &[bl, tl], &[br, tr], Vec3::NEG_Z * 0.03, 0.05);
    } else {
        let which = usize::from(name == "rear window" || name == "rear quarter window");
        let [front, rear] = cabin.window(side, which);
        build_pane(&mut m, &front, &rear, Vec3::X * side * 0.012, 0.0);
    }
    m
}

/// A bumper in car space, with its number plate where the car carries it on the bumper.
fn bumper_look(layout: Layout, front: bool) -> MeshData {
    let style = layout.style;
    let mut mesh = MeshData::default();
    let nose = if front { 1.0f32 } else { -1.0 };
    // The face is `crown` proud at mid height, so the tip is set back that far from the car's end.
    let crown = 0.042;
    match style {
        BodyStyle::Roadster if front => {
            build_bumper_wrap(&mut mesh, 1.0, 1.55, ROADSTER.zf - crown + 0.016, 0.22, 0.48, |z, y| roadster::side_x(z, y, false), 0.72, 0.68, true, layout.paint, Some((0.40, 0.26, 0.42)));
            build_front_grille(&mut mesh, style);
        }
        BodyStyle::Roadster => {
            build_bumper_wrap(&mut mesh, -1.0, -1.55, (ROADSTER.zf - 3.915) + crown, 0.22, 0.50, |z, y| roadster::side_x(z, y, false), 0.69, 0.68, true, layout.paint, None);
            build_rear_diffuser(&mut mesh, style);
        }
        BodyStyle::Hatchback if front => {
            build_bumper_wrap(&mut mesh, 1.0, 1.730, HATCH.zf - crown + 0.016, 0.20, 0.55, |z, y| hatch_side_x(z, y, false), 0.69, 0.68, true, layout.paint, Some((0.45, 0.27, 0.42)));
            build_front_grille(&mut mesh, style);
        }
        BodyStyle::Hatchback => {
            build_bumper_wrap(&mut mesh, -1.0, -1.693, (HATCH.zf - 4.255) + crown, 0.26, 0.55, |z, y| hatch_side_x(z, y, false), 0.70, 0.68, true, layout.paint, None);
            build_rear_diffuser(&mut mesh, style);
        }
        BodyStyle::Coupe if front => {
            build_bumper_wrap(&mut mesh, 1.0, 1.785, COUPE.zf - crown + 0.016, 0.20, 0.52, |z, y| coupe_side_x(z, y, false), 0.71, 0.68, true, layout.paint, Some((0.46, 0.24, 0.365)));
            build_front_grille(&mut mesh, style);
        }
        BodyStyle::Coupe => {
            build_bumper_wrap(&mut mesh, -1.0, -1.760, (COUPE.zf - 4.488) + crown, 0.22, COUPE_BUMPER_TOP, |z, y| coupe_side_x(z, y, false), 0.71, 0.3, true, layout.paint, None);
            build_rear_diffuser(&mut mesh, style);
        }
    }
    // the hatchback's rear plate sits in its tailgate
    let plate_y = match (style, front) {
        (BodyStyle::Hatchback, false) => return mesh,
        (BodyStyle::Hatchback, true) => 0.487,
        (BodyStyle::Coupe, true) => 0.455,
        (BodyStyle::Coupe, false) => 0.55,
        (BodyStyle::Roadster, _) => 0.415,
    };
    let z_end = match style {
        BodyStyle::Roadster => if front { ROADSTER.zf } else { ROADSTER.zf - 3.915 },
        BodyStyle::Hatchback => if front { HATCH.zf } else { HATCH.zf - 4.255 },
        BodyStyle::Coupe => if front { COUPE.zf } else { COUPE.zf - 4.488 },
    };
    let z_plate = z_end - nose * 0.01;
    let plate = Material::new(if front { Vec3::new(0.84, 0.84, 0.82) } else { Vec3::new(0.82, 0.66, 0.10) }, 0.32, 0.0, Surface::Plain);
    let z_plinth_a: f32 = z_plate - 0.008 * nose;
    let z_plinth_b: f32 = z_plate + 0.008 * nose;
    mesh.append(&rounded_box(v3(-0.27, plate_y - 0.06, z_plinth_a.min(z_plinth_b)), v3(0.27, plate_y + 0.06, z_plinth_a.max(z_plinth_b)), 0.004, TRIM));
    let z_face_a: f32 = z_plate - 0.002 * nose;
    let z_face_b: f32 = z_plate + 0.012 * nose;
    mesh.append(&rounded_box(v3(-0.255, plate_y - 0.052, z_face_a.min(z_face_b)), v3(0.255, plate_y + 0.052, z_face_a.max(z_face_b)), 0.003, plate));
    let text = match style {
        BodyStyle::Roadster => "R208 LMX",
        BodyStyle::Hatchback => "K472 VRN",
        BodyStyle::Coupe => "M346 EVC",
    };
    add_plate_letters(&mut mesh, text, v3(0.0, plate_y, z_plate + 0.011 * nose), nose, 0.064, TRIM);
    mesh
}

fn finish(ctx: &mut Context, spec: &PartSpec, object: ObjectId, layout: Layout) {
    let Some((hull, center)) = Hull::from_points(&spec.corners).map(|h| h.centered()) else { return };
    let moved = |mut mesh: MeshData, to: &dyn Fn(Vec3) -> Vec3| {
        for v in &mut mesh.vertices {
            v.position = to(Vec3::from(v.position)).to_array();
            v.rest = v.position;
        }
        mesh
    };
    let style = layout.style;
    let local = |p: Vec3| p - center;
    let side = if spec.name.starts_with("left") { 1.0 } else { -1.0 };
    let name = spec.name.trim_start_matches("left ").trim_start_matches("right ");

    let mut custom_panel = |mesh: MeshData, tuck: Vec3| {
        let mut lifted = moved(mesh, &local);
        for v in &mut lifted.vertices {
            v.position[1] += 100.0;
            v.rest = v.position;
        }
        let shape = |p: Vec3| if p.y > 50.0 { p - Vec3::Y * 100.0 } else { p * 0.15 + tuck };
        ctx.shape_panel(object, shape, &lifted);
    };

    match spec.stuff {
        Stuff::Panel | Stuff::Shell => match panel_look(layout, &spec.name) {
            Some((mesh, tuck)) => custom_panel(mesh, tuck),
            None => ctx.shape_panel(object, |p| p, &MeshData::default()),
        },
        Stuff::Windscreen | Stuff::Window => ctx.set_look(object, &moved(glass_look(layout, &spec.name, spec.stuff), &local)),
        Stuff::Member if name == "exhaust" => {
            ctx.set_look(object, &moved(build_exhaust_mesh(style), &local));
        }
        // the crash beam and slam panel show where the bumper and lamps have gone, as dark metal
        Stuff::Member if name == "slam panel" || name == "front bumper beam" => {
            let mut mesh = rounded_hull(&hull, 0.008, TRIM);
            // behind the bumper's skin, which sets the car's length
            let nose = match style {
                BodyStyle::Hatchback => HATCH.zf,
                BodyStyle::Roadster => ROADSTER.zf,
                BodyStyle::Coupe => COUPE.zf,
            };
            for v in &mut mesh.vertices {
                v.position[2] = v.position[2].min(nose - 0.04 - center.z);
                v.rest = v.position;
            }
            ctx.set_look(object, &mesh);
        }
        Stuff::Member | Stuff::Carpet => {}
        Stuff::Plastic if name.ends_with("bumper") => {
            ctx.set_look(object, &moved(bumper_look(layout, name.starts_with("front")), &local));
        }
        Stuff::Plastic if name == "mirror" => {
            ctx.set_look(object, &moved(build_mirror_mesh(side, style, layout.paint), &local));
        }
        Stuff::Plastic if name == "dashboard" => {
            ctx.set_look(object, &build_dashboard_mesh(&hull));
        }
        Stuff::Plastic if name == "instruments" => {
            ctx.set_look(object, &build_instruments_mesh(&hull));
        }
        Stuff::Plastic if name.ends_with("door card") => {
            ctx.set_look(object, &build_door_card_mesh(&hull, side));
        }
        Stuff::Iron if name.ends_with("hub") => {
            let mut mesh = rounded_hull(&hull, 0.015, CAST_IRON);
            let axle = usize::from(name.starts_with("rear"));
            let track = layout.half_track[axle];
            let disc_x = 0.14 * track * side;
            let z_cal = if axle == 0 { -0.132 } else { 0.128 };
            let caliper_mat = match style {
                BodyStyle::Hatchback => Material::new(Vec3::new(0.68, 0.03, 0.025), 0.22, 0.2, Surface::Plain),
                BodyStyle::Roadster => Material::new(Vec3::new(0.60, 0.04, 0.03), 0.24, 0.2, Surface::Plain),
                BodyStyle::Coupe => Material::new(Vec3::new(0.78, 0.56, 0.08), 0.22, 0.4, Surface::Plain),
            };
            mesh.append(&rounded_box(
                v3(disc_x - 0.030, -0.048, z_cal - 0.034),
                v3(disc_x + 0.032, 0.056, z_cal + 0.034),
                0.010,
                caliper_mat,
            ));
            mesh.append(&rounded_box(
                v3(disc_x - 0.020, -0.035, z_cal - 0.022),
                v3(disc_x + 0.034, 0.042, z_cal + 0.022),
                0.005,
                CAST_IRON,
            ));
            ctx.set_look(object, &mesh);
        }
        Stuff::Headlamp => {
            ctx.set_look(object, &moved(build_headlamp(side, style), &local));
        }
        Stuff::TailLamp => {
            ctx.set_look(object, &moved(build_tail_lamp(side, style), &local));
        }
        Stuff::Leather if name == "steering wheel" => {
            let tilt = Quat::from_rotation_x(-0.4);
            let rim = |i: usize| {
                let a = i as f32 * TAU / 28.0;
                // Subtle flat-bottom sport steering wheel rim
                let y = a.sin().max(-0.84) * 0.18;
                tilt * v3(a.cos() * 0.18, y, 0.0)
            };
            let mut mesh = MeshData::default();
            for i in 0..28 {
                mesh.append(&tube(rim(i), rim(i + 1), 0.015, 0.015, 8, LEATHER));
            }
            for (angle, mat) in [(-0.08f32, TRIM), (PI + 0.08, TRIM), (-0.5 * PI, ALUMINIUM)] {
                mesh.append(&tube(Vec3::ZERO, tilt * v3(angle.cos(), angle.sin(), 0.0) * 0.165, 0.018, 0.012, 8, mat));
            }
            mesh.append(&tube(tilt * Vec3::Z * 0.022, tilt * Vec3::Z * -0.026, 0.052, 0.045, 18, TRIM));
            ctx.set_look(object, &mesh);
        }
        Stuff::Leather if name.ends_with("seat") => {
            let half = (hull.max - hull.min) * 0.5;
            if half.x > 0.35 {
                ctx.set_look(object, &rounded_hull(&hull, 0.05, LEATHER));
            } else {
                ctx.set_look(object, &build_seat_cushion(half));
            }
        }
        Stuff::Leather if name.ends_with("seat back") => {
            ctx.set_look(object, &build_seat_back(spec, center));
        }
        Stuff::Leather if name == "gear lever" => {
            let mut mesh = MeshData::default();
            mesh.append(&tube(v3(0.0, -0.12, 0.02), v3(0.0, 0.01, 0.0), 0.048, 0.022, 12, LEATHER));
            mesh.append(&tube(v3(0.0, 0.01, 0.0), v3(0.0, 0.11, -0.02), 0.011, 0.011, 10, CHROME));
            mesh.append(&rounded_box(v3(-0.024, 0.10, -0.044), v3(0.024, 0.155, 0.004), 0.018, LEATHER));
            ctx.set_look(object, &mesh);
        }
        Stuff::Aluminium if name == "pedals" => {
            let mut mesh = MeshData::default();
            for px in [-0.078f32, 0.0, 0.078] {
                mesh.append(&tube(v3(px, 0.08, 0.01), v3(px, -0.02, -0.01), 0.007, 0.007, 6, TRIM));
                let w = if px > 0.04 { 0.022 } else { 0.028 };
                let h = if px > 0.04 { 0.055 } else { 0.036 };
                mesh.append(&rounded_box(v3(px - w, -0.02 - h, -0.018), v3(px + w, -0.02 + h * 0.4, -0.004), 0.004, ALUMINIUM));
            }
            ctx.set_look(object, &mesh);
        }
        _ => {
            let radius = match spec.stuff {
                Stuff::Leather => 0.045,
                Stuff::Headlamp => 0.04,
                Stuff::Plastic | Stuff::TailLamp => 0.022,
                _ => 0.012,
            };
            ctx.set_look(object, &rounded_hull(&hull, radius, spec.stuff.material()));
        }
    }
}

/// Springs, steering, engine and brakes of every car, for one step.
/// The parts that can't move against the floor, as far as `joints` says: fixed to something that can't
/// either, and by everything that should hold them. That leaves out the suspension, an open door with all
/// that's on it, and whatever's hanging off.
fn firm(world: &World, parts: &[(BodyHandle, Vec<JointHandle>)]) -> Vec<BodyHandle> {
    let mut firm: Vec<BodyHandle> = parts.iter().take(1).map(|p| p.0).collect();
    loop {
        let before = firm.len();
        for (body, joints) in parts {
            let held = !joints.is_empty()
                && joints.iter().all(|&j| world.joint(j).is_some_and(|j| firm.contains(if j.a == *body { &j.b } else { &j.a })))
                && (joints.len() > 1 || world.joint(joints[0]).is_some_and(|j| matches!(j.kind, JointKind::Weld)));
            if held && !firm.contains(body) {
                firm.push(*body);
            }
        }
        if firm.len() == before {
            return firm;
        }
    }
}

/// Binds a car into one body again once its parts have kept still against each other for a while.
fn stiffen(ctx: &mut Context, car: usize, dt: f32) {
    const CALM: f32 = 0.35;
    let built = &ctx.cars[car];
    if let Some(group) = built.bound.filter(|&g| ctx.world.group(g).is_some()) {
        if !built.driving.attachments_changed(&ctx.world) {
            return;
        }
        ctx.world.unbind(group);
    }
    if built.bound.is_some() {
        let car = &mut ctx.cars[car];
        (car.bound, car.calm) = (None, 0.0);
        car.driving.release();
        car.settling.clear();
        return;
    }
    let body_of = |p: &CarPart| ctx.objects.get(p.object).and_then(|o| o.body);
    let parts: Vec<_> = built.parts.iter().filter_map(|p| Some((body_of(p)?, p.joints.clone()))).collect();
    if built.parts.first().is_none_or(|floor| body_of(floor).is_none()) {
        return;
    }
    let mut firm = firm(&ctx.world, &parts);
    let bodies: Vec<&Body> = firm.iter().filter_map(|&h| ctx.world.body(h)).collect();
    let Some(&floor) = bodies.first() else { return };
    let car = &mut ctx.cars[car];
    let start = car.calm == 0.0 || !car.calm.is_finite();
    let relative = |b: &Body| (floor.to_local(b.position), floor.rotation.conjugate() * b.rotation);
    if start {
        car.settling.clear();
        car.settling.extend(firm.iter().zip(&bodies).map(|(&h, b)| {
            let (at, turn) = relative(b);
            (h, at, at, turn)
        }));
    }
    // Look for a change of shape across the settling interval so small joint oscillations
    // between steps don't prevent a rolling car from ever binding again.
    // [E] Jointed bodywork can flex a centimetre under load. The settled shape must stay
    // within 2 cm and about 3° for the whole third of a second before it can carry the ray tires again.
    let blend = dt / (dt + 0.10);
    let settled = firm.len() == car.settling.len()
        && firm.iter().zip(&bodies).zip(&mut car.settling).all(|((&h, b), (old, at, average, turn))| {
            let (now, facing) = relative(b);
            *average = average.lerp(now, blend);
            h == *old && average.distance(*at) < 0.020 && facing.dot(*turn).abs() > 0.99966
        });
    let settled = settled && car.driving.suspension_calm(&ctx.world, start, blend);
    let calm = if settled { car.calm + dt } else { 0.0 };
    car.calm = calm;
    if calm > CALM {
        firm.extend(car.driving.members(&ctx.world));
        car.bound = ctx.world.bind(&firm, BLOW, PRESS);
        if let Some(group) = car.bound {
            car.driving.bind(&mut ctx.world, group);
        }
    }
}

pub(crate) fn step(ctx: &mut Context, dt: f32) {
    for i in 0..ctx.cars.len() {
        let car = &mut ctx.cars[i];
        let mut faults = car.mechanical.faults(&car.parts, &ctx.world, &ctx.objects);
        faults.shaft |= !car.driving.driven_attached(&ctx.world);
        if faults.battery {
            car.ignition.battery = 0.0;
        }
        car.driving.set_faults(faults);
        let whole = faults.engine_intact && car.driving.engine_available();
        let chance = Rng::new(ctx.next_seed()).f32();
        let events = ctx.cars[i].ignition.step(whole, chance, dt);
        if faults.battery {
            ctx.cars[i].ignition.battery = 0.0;
        }
        if !events.is_empty() || ctx.cars[i].ignition.running {
            show(ctx, i, &events, chance);
        }
        catch_doors(ctx, i);
        update_wheels(ctx, i);
        stiffen(ctx, i, dt);
        let running = ctx.cars[i].ignition.running;
        let car = &mut ctx.cars[i];
        if car.driving.active() {
            car.driving.prepare(&mut ctx.world, car.steer, car.ignition.steering_locked, running, car.throttle, car.brake, car.drive_controls, dt);
            continue;
        }
        car.driving.jointed_engine(running, car.throttle.abs(), dt);
        let car = &ctx.cars[i];
        let (throttle, brake, steer, arms, steering) = (car.throttle, car.brake, car.steer, car.arms, car.steering);
        let wheels = car.wheels.map(|w| ctx.objects.get(w).and_then(|o| o.body));
        // one that's standing still is left asleep until it's driven or something hits it
        if (throttle == 0.0 || !running) && steer == 0.0 && wheels.iter().flatten().all(|&w| ctx.world.body(w).is_none_or(|b| b.is_sleeping())) {
            continue;
        }
        // so many parts so stiffly joined never quite stop trembling, so once the car as a whole has
        // stopped it's put to sleep, the way a wall is
        let floor = ctx.cars[i].parts.first().and_then(|p| ctx.objects.get(p.object)).and_then(|o| o.body).and_then(|b| ctx.world.body(b));
        let moving = running && throttle != 0.0 || floor.is_none_or(|b| b.linear_velocity.length() > 0.12 || b.angular_velocity.length() > 0.25);
        ctx.cars[i].still = if moving { 0.0 } else { ctx.cars[i].still + dt };
        if ctx.cars[i].still > 1.0 {
            ctx.cars[i].still = 0.0;
            freeze(ctx, &parts_of(ctx, i));
            continue;
        }
        // the parts' own drag is left out while they're one, so this is the whole car's
        if ctx.cars[i].bound.is_some() {
            let air = ctx.world.air_density;
            let floor = ctx.cars[i].body_of(ctx, "floor pan");
            if let Some(body) = floor.and_then(|b| ctx.world.body_mut(b)) {
                let v = body.linear_velocity;
                body.apply_force(v * (-0.5 * air * DRAG * v.length()));
            }
        }
        let broken_driveline = !faults.engine_intact || faults.gearbox || faults.shaft;
        for (k, arm) in arms.into_iter().enumerate() {
            if broken_driveline {
                passive_spring(&mut ctx.world, arm, k < 2);
            } else {
                spring(&mut ctx.world, arm, k < 2);
            }
        }
        if faults.steering {
            for hub in steering {
                ctx.world.drive(hub, Quat::IDENTITY, [0.0; 2]);
            }
        } else {
            hold_rack(&mut ctx.world, steering, if ctx.cars[i].ignition.steering_locked { 0.0 } else { steer });
        }
        let parking = ctx.cars[i].drive_controls.handbrake;
        for (k, wheel) in wheels.into_iter().enumerate() {
            let Some(body) = wheel.and_then(|w| ctx.world.body_mut(w)) else { continue };
            let driven = running && k / 2 == ctx.cars[i].layout.spec.gearbox.driven_axle && !faults.gearbox && !faults.shaft;
            let pedal = if faults.brake_circuit[(k / 2) ^ (k % 2)] { 0.0 } else { brake };
            turn_wheel(body, if driven { throttle } else { 0.0 }, if k >= 2 { pedal.max(parking) } else { pedal }, dt);
            // A dead drivetrain must leave sleeping wheels and wreckage asleep.
            if driven && throttle != 0.0 {
                body.wake();
            }
        }
    }
}

fn update_wheels(ctx: &mut Context, car: usize) {
    let car = &mut ctx.cars[car];
    let brakes = car.driving.brakes();
    for (i, tire) in car.driving.tires().into_iter().enumerate() {
        let flat = if tire.off_rim { 3 } else if tire.inflation < 0.2 { 2 } else if tire.inflation < 0.5 { 1 } else { 0 };
        let bend = (tire.rim_bend * 1000.0).round() as u8;
        let hot = ((brakes[i] - 500.0) / 5.0).clamp(0.0, 255.0) as u8;
        if car.wheel_appearance[i] == (flat, bend) && car.brake_appearance[i] == hot {
            continue;
        }
        car.wheel_appearance[i] = (flat, bend);
        car.brake_appearance[i] = hot;
        let Some(object) = ctx.objects.get(car.wheels[i]) else { continue };
        let drop = 0.0125 * f32::from(flat);
        let brake = brakes[i];
        ctx.renderer.update_mesh(object.mesh, &wheel_mesh(car.layout.radius, drop, flat == 3, f32::from(bend) * 0.001, brake));
        if let Some(body) = object.body.and_then(|h| ctx.world.body_mut(h)) {
            body.shape = Shape::sphere(if flat == 3 { crate::drive::RIM_RADIUS } else { car.layout.radius - drop });
            body.friction = if flat == 3 { 0.4 } else if flat == 2 { 0.6 } else { 1.0 };
            body.wake();
        }
    }
}

pub(crate) fn part_contact(cars: &mut [Car], id: ObjectId, energy: f32, sharp: bool) {
    for car in cars {
        if let Some(i) = car.wheels.iter().position(|&w| w == id) {
            car.driving.wheel_impact(i, energy);
            if sharp {
                car.driving.puncture(i);
            }
            break;
        }
        if energy > 130.0 {
            car.mechanical.strike(&car.parts, id, energy);
        }
    }
}

pub(crate) fn sample_ground(ctx: &mut Context, first_step: bool) {
    let sample = |car: &Car| car.driving.active() && (first_step || car.driving.needs_ground());
    if ctx.cars.iter().any(sample) {
        ctx.world.refresh_rays();
        for car in ctx.cars.iter_mut().filter(|car| sample(car)) {
            car.driving.sample(&mut ctx.world, &ctx.objects, car.group);
        }
    }
}

pub(crate) fn substep(cars: &mut [Car], step: &mut Substep) {
    for car in cars {
        car.driving.substep(step);
    }
}

pub(crate) fn finish_step(cars: &mut [Car], world: &mut World) {
    for car in cars {
        car.driving.finish_step(world);
        if car.ignition.running && !car.driving.running() {
            car.ignition.running = false;
        }
    }
}

pub(crate) fn effects(ctx: &mut Context, dt: f32) {
    for i in 0..ctx.cars.len() {
        let contacts = ctx.cars[i].driving.contacts();
        let old = ctx.cars[i].skids;
        let mut next = [None; 4];
        for (wheel, contact) in contacts.into_iter().enumerate() {
            let Some(support) = contact.support.filter(|_| contact.touching && contact.normal.y > 0.88) else { continue };
            let hard = contact.looseness < 0.30 && contact.grip > 0.80;
            let sliding = tire_sliding(contact);
            if sliding {
                if let Some((_, previous)) = old[wheel].filter(|(body, _)| *body == support) {
                    let movement = contact.at - previous;
                    let length = movement.length();
                    if (0.01..0.75).contains(&length) {
                        ctx.gore.skid(
                            (previous + contact.at) * 0.5,
                            contact.normal,
                            movement,
                            Vec2::new(PATCH_WIDTH, length),
                            ((contact.slip_speed * contact.load) / 25_000.0).clamp(0.08, 1.0),
                            !hard,
                        );
                    }
                }
                let amount = smoke_amount(contact.friction_power);
                if amount > 0.0 {
                    let velocity = ctx.world.body(support).map_or(Vec3::ZERO, |body| body.velocity_at(contact.at));
                    if hard {
                        ctx.gore.tire_smoke(contact.at + contact.normal * 0.025, velocity, amount, dt);
                    } else {
                        ctx.gore.tire_dust(contact.at + contact.normal * 0.025, velocity, amount, dt);
                    }
                }
                next[wheel] = Some((support, contact.at));
            }
            if contact.off_rim && hard && contact.slip_speed > SKID_SPEED {
                let sparks = rim_sparks(contact);
                ctx.gore.sparks(contact.at + contact.normal * 0.01, contact.normal, sparks);
            }
        }
        ctx.cars[i].skids = next;
    }
}

fn tire_sliding(contact: driving::WheelContact) -> bool {
    contact.touching && contact.slip_speed > SKID_SPEED && contact.load > 100.0
}

fn smoke_amount(power: f32) -> f32 {
    ((power - SMOKE_POWER) / SMOKE_SCALE).clamp(0.0, 1.0)
}

fn rim_sparks(contact: driving::WheelContact) -> usize {
    ((contact.friction_force * contact.slip_speed / RIM_SPARK_POWER).sqrt().ceil() as usize).min(6)
}

impl Car {
    /// The model spec, with mass and geometry measured from the assembled car.
    pub fn drive_spec(&self) -> &crate::drive::Spec {
        self.driving.spec()
    }

    pub fn drive_readout(&self, ctx: &Context) -> Option<DriveReadout> {
        self.driving.readout(&ctx.world)
    }

    pub(crate) fn seat(&self, ctx: &Context) -> Option<(Vec3, Quat)> {
        self.place(ctx, self.layout.driver_seat)
    }

    /// Where a point of the car as built is now, going by its floor, and how that's turned.
    pub fn place(&self, ctx: &Context, at: Vec3) -> Option<(Vec3, Quat)> {
        let floor = ctx.world.body(ctx.objects.get(self.parts.first()?.object)?.body?)?;
        Some((floor.to_world(at - self.layout.floor), floor.rotation))
    }

    /// The door nearest `at`, if it's within reach.
    pub fn door_near(&self, ctx: &Context, at: Vec3) -> Option<usize> {
        let off = |d: &Door| Some(ctx.world.body(ctx.objects.get(self.parts[d.part].object)?.body?)?.position.distance(at));
        (0..self.doors.len()).filter_map(|i| Some((i, off(&self.doors[i])?))).filter(|d| d.1 < 1.5).min_by(|a, b| a.1.total_cmp(&b.1)).map(|d| d.0)
    }

    pub(crate) fn body_of(&self, ctx: &Context, part: &str) -> Option<BodyHandle> {
        ctx.objects.get(self.parts.iter().find(|p| p.name == part)?.object)?.body
    }

    pub(crate) fn metal_object(&self, id: ObjectId) -> bool {
        self.wheels.contains(&id) || self.parts.iter().any(|part| part.object == id && matches!(part.stuff, Stuff::Member | Stuff::Iron | Stuff::Aluminium))
    }
}

/// Every lamp that's lit: what the headlamps throw on the road ahead, and their own glow.
pub(crate) fn lights(ctx: &Context) -> Vec<PointLight> {
    let mut all = Vec::new();
    for car in ctx.cars.iter().filter(|c| c.ignition.lights && (c.ignition.running || c.ignition.battery > 0.05)) {
        // The alternator supplies the lamps while the engine runs.
        let charge = if car.ignition.running { 1.0 } else { (car.ignition.battery * 1.6).min(1.0) };
        for part in car.parts.iter().filter(|p| matches!(p.stuff, Stuff::Headlamp | Stuff::TailLamp)) {
            let Some(body) = ctx.objects.get(part.object).and_then(|o| o.body).and_then(|b| ctx.world.body(b)) else { continue };
            let light = |ahead: f32, radius, color, intensity| PointLight { position: body.to_world(Vec3::new(0.0, 0.0, ahead)), radius, color, intensity };
            if part.stuff == Stuff::Headlamp {
                let color = Vec3::new(1.0, 0.87, 0.66).lerp(Vec3::new(1.0, 0.45, 0.12), 1.0 - charge);
                all.push(light(0.12, 1.0, color, 5.0 * charge));
                all.push(light(3.2, 8.0, color, 16.0 * charge));
            } else {
                all.push(light(-0.08, 1.1, Vec3::new(1.0, 0.05, 0.02), if car.brake > 0.0 { 6.0 } else { 1.8 } * charge));
            }
        }
    }
    for car in &ctx.cars {
        for (i, temperature) in car.driving.brakes().into_iter().enumerate() {
            if temperature <= 500.0 {
                continue;
            }
            let Some(body) = ctx.objects.get(car.wheels[i]).and_then(|o| o.body).and_then(|b| ctx.world.body(b)) else { continue };
            let heat = ((temperature - 500.0) / 700.0).clamp(0.0, 1.0);
            all.push(PointLight { position: body.position, radius: 0.35 + heat * 0.35, color: brake_disc(temperature).color, intensity: 0.8 + heat * 3.0 });
        }
    }
    all
}

/// Holds the front hubs where the steering wheel has them.
fn hold_rack(world: &mut World, hubs: [JointHandle; 2], steer: f32) {
    for hub in hubs {
        world.drive(hub, Quat::from_rotation_y(steer * 0.5), [1800.0; 2]);
    }
}

/// Drives and brakes a wheel for one step: about 70 kW through the front two, no more torque than first
/// gear gives, and less as it starts to spin, as anyone driving would lift off.
fn turn_wheel(body: &mut Body, throttle: f32, brake: f32, dt: f32) {
    let axle = body.rotation * Vec3::X;
    let spin = body.angular_velocity.dot(axle);
    let radius = match body.shape { Shape::Sphere { radius } => radius, _ => TYRE };
    let slip = (spin * radius - body.linear_velocity.dot(axle.cross(Vec3::Y))) * throttle.signum();
    let push = throttle * (35000.0 / spin.abs().max(1.0)).min(900.0) * (1.0 - slip / 2.0).clamp(0.0, 1.0);
    let inertia = 1.0 / axle.dot(body.world_inv_inertia() * axle);
    let drag = (brake * 1400.0 + 4.0) * dt / inertia;
    body.angular_velocity += axle * (push * dt / inertia - spin.signum() * drag.min(spin.abs()));
}

/// What an engine and its wiring show: sparks under the dashboard, a cough of smoke as it catches and a
/// thin haze behind it while it runs.
fn show(ctx: &mut Context, car: usize, events: &[Event], chance: f32) {
    let on = |ctx: &Context, name: &str, at: Vec3| {
        let part = ctx.cars[car].parts.iter().find(|p| p.name == name)?;
        let body = ctx.world.body(ctx.objects.get(part.object)?.body?)?;
        Some((body.to_world(at), body.rotation))
    };
    if events.contains(&Event::Spark) && chance < 0.4 {
        if let Some((at, turn)) = on(ctx, "steering column", Vec3::new(0.0, -0.06, 0.0)) {
            ctx.gore.sparks(at, turn * Vec3::new(0.0, -0.4, -1.0), 5);
            ctx.flash(at, Vec3::new(0.6, 0.75, 1.0), 6.0, 1.5, 0.04);
        }
    }
    if let Some((at, turn)) = on(ctx, "exhaust", Vec3::new(0.0, 0.0, -1.36)) {
        if events.contains(&Event::Caught) {
            ctx.gore.smoke(at, turn * Vec3::NEG_Z, 3.0);
        } else if ctx.cars[car].ignition.running && chance < 0.06 {
            ctx.gore.smoke(at, turn * Vec3::NEG_Z, 0.25);
        }
    }
}

/// A coil spring on a suspension arm, as a torque about its pivot: the arm's muscle always pushes it
/// down, the harder the more it's squashed. The damper beside it is the joint's own.
fn spring(world: &mut World, arm: JointHandle, front: bool) {
    let Some(joint) = world.joint(arm) else { return };
    let (Some(a), Some(b)) = (world.body(joint.a), world.body(joint.b)) else { return };
    let turned = a.rotation.inverse() * b.rotation * joint.rest_turn().inverse();
    // the hub drops as the arm turns nose down at the front, where it's ahead of its pivot
    let down = if front { 1.0 } else { -1.0 };
    let dropped = 2.0 * turned.x * turned.w.signum() * down * ARM;
    let torque = (SPRING * (STATIC_SAG - dropped)).max(0.0) * ARM;
    // changing a muscle wakes the car, so one that's settled is left as it is
    if (torque - joint.muscle[0]).abs() > joint.muscle[0] * 0.03 {
        world.drive(arm, Quat::from_rotation_x(down), [torque; 2]);
    }
}

/// The same spring for a wreck that can't be driven. A muscle pushing an arm against its stop keeps doing
/// work, which shook panels off the far end of a crashed car.
fn passive_spring(world: &mut World, handle: JointHandle, front: bool) {
    world.set_muscle(handle, 0.0);
    let Some(joint) = world.joint(handle) else { return };
    let (mount, arm) = (joint.a, joint.b);
    let (Some(a), Some(b)) = (world.body(mount), world.body(arm)) else { return };
    let turned = a.rotation.conjugate() * b.rotation * joint.rest_turn().conjugate();
    let angle = 2.0 * (turned.x * turned.w.signum()).atan2(turned.w.abs());
    let down = if front { 1.0 } else { -1.0 };
    let (sin, cos) = angle.sin_cos();
    let dropped = down * ARM * sin;
    let force = SPRING * (STATIC_SAG - dropped).max(0.0);
    let torque = a.rotation * Vec3::X * (down * force * ARM * cos);
    world.body_mut(mount).unwrap().apply_torque(-torque);
    world.body_mut(arm).unwrap().apply_torque(torque);
}

/// A car sent rolling, for crash tests.
pub struct CrashCar {
    pub body: ObjectId,
    pub wheels: Vec<ObjectId>,
    /// Its index in `Context::cars`.
    pub car: usize,
}

/// A car already rolling at `speed` m/s along its facing direction.
pub fn crash_car(ctx: &mut Context, ground: Vec3, facing: f32, speed: f32) -> CrashCar {
    let car = spawn_car(ctx, ground, facing, speed);
    let built = &ctx.cars[car];
    CrashCar { body: built.parts[0].object, wheels: built.wheels.to_vec(), car }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn car_at(z: f32, speed: f32) -> (World, Vec<PartSpec>, Assembly, Vec<BodyHandle>) {
        let mut world = World::new();
        world.add_body(Body::new_static(Shape::Plane));
        let specs = parts();
        let ground = Vec3::Z * z;
        let mut bodies: Vec<BodyHandle> = specs.iter().map(|s| world.add_body(part_body(s, ground, Quat::IDENTITY))).collect();
        bodies.extend(wheel_bodies_for(ground, Quat::IDENTITY, HATCH_LAYOUT).map(|b| world.add_body(b)));
        let car = assemble(&mut world, &specs, &bodies, ground, 0.0, speed);
        (world, specs, car, bodies)
    }

    fn run(world: &mut World, specs: &[PartSpec], car: &Assembly, steps: usize) {
        for _ in 0..steps {
            for (k, arm) in arm_joints(specs, &car.joints, ARMS).into_iter().enumerate() {
                spring(world, arm, k < 2);
            }
            world.step(1.0 / 60.0);
        }
    }

    #[test]
    fn a_car_weighs_what_one_does_and_every_part_is_on_something() {
        let specs = parts();
        let mass: f32 = specs.iter().map(|s| s.mass).sum::<f32>() + 4.0 * 18.0;
        assert!((1050.0..1400.0).contains(&mass), "the car weighs {mass} kg");
        for spec in specs.iter().filter(|s| s.on.is_empty()) {
            assert!(spec.name == "floor pan", "the {} isn't on anything", spec.name);
        }
    }

    #[test]
    fn it_stands_on_its_springs() {
        let (mut world, specs, car, bodies) = car_at(0.0, 0.0);
        let floor = world.body(bodies[0]).unwrap().position.y;
        run(&mut world, &specs, &car, 600);
        let settled = world.body(bodies[0]).unwrap().position;
        // tyres squash a couple of centimeters under a car, and here it's the joints that give it
        assert!((settled.y - floor).abs() < 0.08, "the floor went from {floor} to {}", settled.y);
        let named = |h| specs.iter().zip(&bodies).find(|(_, &b)| b == h).map(|(s, _)| s.name.as_str());
        let off: Vec<_> = world.take_broken_joints().iter().map(|j| (named(j.a), named(j.b))).collect();
        assert!(off.is_empty(), "came apart standing still: {off:?}");
    }

    #[test]
    fn it_pulls_away_straight_on_upright_wheels() {
        let (mut world, specs, car, bodies) = car_at(0.0, 0.0);
        run(&mut world, &specs, &car, 120);
        let [left, right, ..] = arm_joints(&specs, &car.joints, ["left front hub", "right front hub", "left rear hub", "right rear hub"]);
        for _ in 0..300 {
            for (k, &wheel) in bodies[specs.len()..].iter().enumerate() {
                turn_wheel(world.body_mut(wheel).unwrap(), if k < 2 { 1.0 } else { 0.0 }, 0.0, 1.0 / 60.0);
            }
            hold_rack(&mut world, [left, right], 0.0);
            run(&mut world, &specs, &car, 1);
        }
        let floor = world.body(bodies[0]).unwrap();
        // about 0 to 60 mph in eleven seconds
        assert!((6.0..16.0).contains(&floor.linear_velocity.z), "going {} m/s", floor.linear_velocity.z);
        assert!(floor.position.x.abs() < 3.0, "wandered {} m", floor.position.x);
        for (i, &wheel) in bodies[specs.len()..].iter().enumerate() {
            let axle = world.body(wheel).unwrap().rotation * Vec3::X;
            assert!(axle.y.abs() < 0.25, "{} wheel leans {axle}", HUBS[i]);
        }
    }

    fn bind(world: &mut World, car: &Assembly, bodies: &[BodyHandle]) -> GroupHandle {
        let parts: Vec<_> = bodies.iter().copied().zip(car.joints.iter().cloned()).collect();
        let firm = firm(world, &parts);
        world.bind(&firm, BLOW, PRESS).expect("a car binds")
    }

    #[test]
    fn a_whole_car_is_one_body_on_its_springs() {
        let (mut world, specs, car, bodies) = car_at(0.0, 0.0);
        let group = bind(&mut world, &car, &bodies);
        let bound: Vec<BodyHandle> = world.group(group).unwrap().bodies().collect();
        let loose: Vec<&str> = specs.iter().zip(&bodies).filter(|(_, b)| !bound.contains(b)).map(|(s, _)| s.name.as_str()).collect();
        assert!(loose.iter().all(|n| n.contains("arm") || n.contains("hub") || n.contains("brake") || n.contains("shaft")), "left out: {loose:?}");
        let floor = world.body(bodies[0]).unwrap().position.y;
        run(&mut world, &specs, &car, 600);
        let settled = world.body(bodies[0]).unwrap().position.y;
        assert!((settled - floor).abs() < 0.08 && world.group(group).is_some(), "the floor went from {floor} to {settled}");
    }

    #[test]
    fn a_crash_crumples_the_front_and_spares_the_cell() {
        let (mut world, specs, car, bodies) = car_at(-8.0, 14.0);
        let group = bind(&mut world, &car, &bodies);
        world.add_body(Body::new_static(Shape::cuboid(Vec3::new(3.0, 2.0, 0.5))).with_position(Vec3::new(0.0, 2.0, 0.5)));
        let place = |world: &World, name: &str| world.body(bodies[specs.iter().position(|s| s.name == name).unwrap()]).unwrap().position;
        let lengths = |world: &World| [("bulkhead", "front bumper beam"), ("bulkhead", "rear panel")].map(|(a, b)| place(world, a).distance(place(world, b)));
        let before = lengths(&world);
        // how far it crushes, not where the bumper ends up: at this speed it can tear off and bounce away
        let mut shortest = before[0];
        for _ in 0..150 {
            run(&mut world, &specs, &car, 1);
            shortest = shortest.min(lengths(&world)[0]);
        }
        let after = [shortest, lengths(&world)[1]];
        let broke = world.take_broken_joints().len();
        assert!(world.group(group).is_none(), "it stayed one stiff thing");
        assert!(before[0] - after[0] > 0.15, "the front went from {} to {} m, {broke} joints broke", before[0], after[0]);
        assert!((before[1] - after[1]).abs() < 0.25, "the cell and boot went from {} to {} m, {broke} joints broke", before[1], after[1]);
        assert!(place(&world, "floor pan").z < 0.0, "it went through the wall");
    }

    #[test]
    fn skid_marks_need_loaded_sliding_contact() {
        let contact = driving::WheelContact { touching: true, load: 3500.0, slip_speed: 4.0, ..driving::WheelContact::default() };
        assert!(tire_sliding(contact));
    }

    #[test]
    fn parked_or_gently_driven_wheels_make_no_tire_effects() {
        let parked = driving::WheelContact::default();
        let gentle = driving::WheelContact { touching: true, load: 3500.0, slip_speed: 0.4, friction_power: 500.0, ..parked };
        assert!(!tire_sliding(parked));
        assert!(!tire_sliding(gentle));
        assert_eq!(rim_sparks(parked), 0);
        assert_eq!(brake_disc(20.0).color, CAST_IRON.color);
    }

    #[test]
    fn tire_smoke_has_a_sliding_power_threshold() {
        assert_eq!(smoke_amount(SMOKE_POWER), 0.0);
        assert!(smoke_amount(SMOKE_POWER + SMOKE_SCALE * 0.5) > 0.0);
    }

    #[test]
    fn rim_sparks_need_a_sliding_off_rim() {
        let contact = driving::WheelContact { off_rim: true, slip_speed: 5.0, friction_force: 1800.0, ..driving::WheelContact::default() };
        assert!(rim_sparks(contact) > 0);
        assert_eq!(rim_sparks(driving::WheelContact::default()), 0);
    }

    #[test]
    fn brake_disc_colour_starts_dull_red_at_500_celsius() {
        assert_eq!(brake_disc(500.0).color, CAST_IRON.color);
        assert!(brake_disc(700.0).color.x > CAST_IRON.color.x);
    }

    #[test]
    fn coupe_weighs_correctly_and_every_part_is_on_something() {
        let specs = coupe_parts();
        let mass: f32 = specs.iter().map(|s| s.mass).sum::<f32>() + 4.0 * 21.0;
        assert!((1420.0..1580.0).contains(&mass), "coupe weighs {mass} kg");
        for spec in specs.iter().filter(|s| s.on.is_empty()) {
            assert!(spec.name == "floor pan", "coupe {} isn't on anything", spec.name);
        }
    }
}
