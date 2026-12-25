use glam::{Vec2, Vec3};

use super::{radians, Axle, BrakeSpec, Differential, Disc, Engine, Gearbox, Steering, TireSpec};

#[derive(Clone, Copy, Debug)]
pub struct Aero {
    /// Drag and axle lift areas (CdA and ClA, in m²). Positive lift is upward.
    pub drag_area: f32,
    pub lift_area: [f32; 2],
    /// Side-force area per radian and its longitudinal centre relative to the CG.
    pub side_area: f32,
    pub side_center: f32,
}

/// Fixed SI parameters of the complete vehicle, including unsprung mass.
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub mass: f32,
    /// Pitch, yaw, roll, about the body axes +X, +Y, +Z.
    pub inertia: Vec3,
    pub cg_height: f32,
    pub wheelbase: f32,
    pub front_weight: f32,
    pub axles: [Axle; 2],
    pub steering: Steering,
    pub tire: TireSpec,
    pub engine: Engine,
    pub gearbox: Gearbox,
    pub brakes: BrakeSpec,
    pub aero: Aero,
}

impl Spec {
    /// Wheel order throughout the model is front left, front right, rear left, rear right.
    /// Mounts and patch offsets are measured from the centre of mass.
    pub fn mounts(&self) -> [Vec3; 4] {
        std::array::from_fn(|i| {
            let x = 0.5 * self.axles[i / 2].track * side(i);
            let y = self.tire.radius + HUB_DROP - self.static_load(i / 2) / self.tire.vertical_rate - self.cg_height;
            Vec3::new(x, y, self.axle_z(i / 2))
        })
    }

    pub(super) fn static_load(&self, axle: usize) -> f32 {
        let fraction = if axle == 0 { self.front_weight } else { 1.0 - self.front_weight };
        0.5 * self.mass * 9.81 * fraction
    }

    pub(super) fn axle_z(&self, axle: usize) -> f32 {
        self.wheelbase * (1.0 - self.front_weight - axle as f32)
    }
}

pub(crate) const HUB_DROP: f32 = 0.16;

pub(super) fn side(i: usize) -> f32 {
    1.0 - 2.0 * (i % 2) as f32
}

// [E] Unsprung masses, wheel inertia, damping, travel and alignment. Spring
// rates derive from the ride frequencies; roadster rates and bars are published.
const HATCH_FRONT: Axle = Axle {
    track: 1.540,
    unsprung_mass: 41.0,
    wheel_inertia: 1.05,
    spring_rate: 24_900.0,
    motion_ratio: 0.93,
    bar_rate: 29_000.0,
    roll_center: 0.10,
    compression: [1550.0, 680.0],
    rebound: [3800.0, 1950.0],
    bump_gap: 0.045,
    bump_travel: 0.090,
    droop_travel: 0.080,
    toe: 0.0,
    toe_gain: radians(-4.0),
    camber: radians(-0.7),
    camber_gain: radians(-35.0),
    compliance: radians(0.31) / 1000.0,
};

const HATCH_REAR: Axle = Axle {
    track: 1.524,
    unsprung_mass: 33.0,
    wheel_inertia: 1.0,
    spring_rate: 33_400.0,
    motion_ratio: 0.75,
    bar_rate: 15_500.0,
    roll_center: 0.12,
    compression: [1200.0, 550.0],
    rebound: [3050.0, 1450.0],
    bump_gap: 0.040,
    bump_travel: 0.085,
    droop_travel: 0.085,
    toe: radians(0.1),
    toe_gain: radians(8.0),
    camber: radians(-1.3),
    camber_gain: radians(-30.0),
    compliance: radians(0.04) / 1000.0,
};

const ROAD_FRONT: Axle = Axle {
    track: 1.504,
    unsprung_mass: 31.0,
    wheel_inertia: 0.91,
    spring_rate: 27_000.0,
    motion_ratio: 0.85,
    bar_rate: 16_500.0,
    roll_center: 0.085,
    compression: [1250.0, 520.0],
    rebound: [3000.0, 1350.0],
    bump_gap: 0.055,
    bump_travel: 0.075,
    droop_travel: 0.070,
    toe: 0.0,
    toe_gain: radians(-5.0),
    camber: radians(-1.0),
    camber_gain: radians(-40.0),
    compliance: radians(0.01) / 1000.0,
};

const ROAD_REAR: Axle = Axle {
    track: 1.512,
    unsprung_mass: 30.0,
    wheel_inertia: 0.91,
    spring_rate: 14_000.0,
    motion_ratio: 1.17,
    bar_rate: 10_500.0,
    roll_center: 0.125,
    compression: [1250.0, 520.0],
    rebound: [3000.0, 1350.0],
    bump_gap: 0.060,
    bump_travel: 0.080,
    droop_travel: 0.075,
    toe: radians(0.15),
    toe_gain: radians(6.0),
    camber: radians(-1.5),
    camber_gain: radians(-30.0),
    compliance: radians(0.03) / 1000.0,
};

const COUPE_FRONT: Axle = Axle {
    track: 1.540,
    unsprung_mass: 39.0,
    wheel_inertia: 1.12,
    spring_rate: 38_000.0,
    motion_ratio: 0.94,
    bar_rate: 22_000.0,
    roll_center: 0.08,
    compression: [1650.0, 720.0],
    rebound: [4200.0, 2100.0],
    bump_gap: 0.040,
    bump_travel: 0.080,
    droop_travel: 0.075,
    toe: 0.0,
    toe_gain: radians(-4.5),
    camber: radians(-1.1),
    camber_gain: radians(-38.0),
    compliance: radians(0.08) / 1000.0,
};

const COUPE_REAR: Axle = Axle {
    track: 1.550,
    unsprung_mass: 37.0,
    wheel_inertia: 1.15,
    spring_rate: 44_000.0,
    motion_ratio: 0.85,
    bar_rate: 15_000.0,
    roll_center: 0.12,
    compression: [1550.0, 680.0],
    rebound: [3900.0, 1900.0],
    bump_gap: 0.042,
    bump_travel: 0.080,
    droop_travel: 0.075,
    toe: radians(0.15),
    toe_gain: radians(7.0),
    camber: radians(-1.6),
    camber_gain: radians(-32.0),
    compliance: radians(0.04) / 1000.0,
};

const ROAD_TIRE: TireSpec = TireSpec {
    radius: 0.316,
    nominal_load: 4826.0,
    // [E] Pressure, vertical response and scaling of the published tire fit.
    pressure_kpa: 220.0,
    vertical_rate: 220_000.0,
    vertical_damping: 500.0,
    grip: Vec2::new(1.15, 1.15),
    cornering_scale: 1.34,
    relaxation: Vec2::new(0.14, 0.16),
    low_speed_rolling: 0.0,
};

// [E] Between measured torque and power anchors.
const HATCH_CURVE: &[(f32, f32)] = &[
    (1000.0, 120.0),
    (1500.0, 140.0),
    (2000.0, 165.0),
    (2500.0, 180.0),
    (3000.0, 190.0),
    (3500.0, 197.0),
    (4000.0, 200.0),
    (4500.0, 199.0),
    (5000.0, 195.0),
    (5500.0, 188.0),
    (6000.0, 181.44),
    (6500.0, 165.0),
];
const ROAD_CURVE: &[(f32, f32)] = &[
    (1000.0, 98.0),
    (1500.0, 112.0),
    (2000.0, 122.0),
    (2500.0, 130.0),
    (3000.0, 137.0),
    (3500.0, 142.0),
    (4000.0, 146.0),
    (4500.0, 149.0),
    (4800.0, 150.0),
    (5500.0, 148.0),
    (6000.0, 143.0),
    (6500.0, 137.0),
    (7000.0, 130.96),
    (7500.0, 118.0),
];
// [E] A 3.0 litre straight six: 300 N·m from 3500 to 4500 rpm and 170 kW at 5900, the published peaks,
// with the rest filled in to pass through them.
const COUPE_CURVE: &[(f32, f32)] = &[
    (1000.0, 200.0),
    (1500.0, 230.0),
    (2000.0, 260.0),
    (2500.0, 282.0),
    (3000.0, 295.0),
    (3500.0, 300.0),
    (4000.0, 300.0),
    (4500.0, 298.0),
    (5000.0, 291.0),
    (5500.0, 282.0),
    (5900.0, 275.0),
    (6500.0, 252.0),
    (6800.0, 225.0),
];

// [E] Piston areas, pad centres, disc heat capacity, booster and proportioning.
const ROAD_BRAKES: BrakeSpec = BrakeSpec {
    discs: [
        Disc { diameter: 0.258, effective_radius: 0.100, piston_area: 0.00255, mass: 5.5, cooling_area: 0.14, vented: true },
        Disc { diameter: 0.255, effective_radius: 0.097, piston_area: 0.00165, mass: 3.0, cooling_area: 0.10, vented: false },
    ],
    line_pressure: 8.0e6,
    rear_knee: 3.5e6,
    rear_slope: 0.48,
    handbrake_torque: 400.0,
};

pub const HATCHBACK: Spec = Spec {
    mass: 1300.0,
    inertia: Vec3::new(2350.0, 2500.0, 555.0),
    cg_height: 0.54,
    wheelbase: 2.637,
    front_weight: 0.60,
    axles: [HATCH_FRONT, HATCH_REAR],
    steering: Steering { ratio: 14.5, turns: 2.7, ackermann: 1.0, caster: radians(5.5), kingpin: radians(12.0), trail: 0.022, scrub: 0.005 },
    tire: TireSpec { grip: Vec2::new(1.174, 1.145), cornering_scale: 1.52, relaxation: Vec2::new(0.10, 0.12), ..ROAD_TIRE },
    engine: Engine {
        displacement: 0.001998,
        torque_curve: HATCH_CURVE,
        inertia: 0.18,
        idle_rpm: 750.0,
        redline: 6500.0,
        radiator: 1550.0,
        fuel_litres: 50.0,
    },
    // [E] Six-speed ratios and final drive for the research's composite hatch.
    gearbox: Gearbox {
        ratios: [3.55, 1.77, 1.30, 1.03, 0.84, 0.70],
        reverse: 3.46,
        final_drive: 4.10,
        efficiency: 0.93,
        shift_time: 0.22,
        clutch_capacity: 290.0,
        driven_axle: 0,
        differential: Differential::Open,
    },
    brakes: BrakeSpec {
        discs: [
            Disc { diameter: 0.288, effective_radius: 0.114, mass: 6.5, ..ROAD_BRAKES.discs[0] },
            Disc { diameter: 0.255, ..ROAD_BRAKES.discs[1] },
        ],
        ..ROAD_BRAKES
    },
    aero: Aero { drag_area: 0.65, lift_area: [0.14, 0.24], side_area: 3.8, side_center: 0.24 },
};

pub const ROADSTER: Spec = Spec {
    mass: 1050.0,
    inertia: Vec3::new(1400.0, 1450.0, 400.0),
    cg_height: 0.47,
    wheelbase: 2.310,
    front_weight: 0.50,
    axles: [ROAD_FRONT, ROAD_REAR],
    steering: Steering { ratio: 15.5, turns: 2.7, ackermann: 1.0, caster: radians(6.0), kingpin: radians(10.0), trail: 0.025, scrub: 0.012 },
    tire: TireSpec { radius: 0.3057, grip: Vec2::new(1.16, 1.155), cornering_scale: 1.40, relaxation: Vec2::new(0.09, 0.10), low_speed_rolling: 0.002, ..ROAD_TIRE },
    engine: Engine {
        displacement: 0.001496,
        torque_curve: ROAD_CURVE,
        inertia: 0.145,
        idle_rpm: 700.0,
        redline: 7500.0,
        radiator: 1300.0,
        fuel_litres: 45.0,
    },
    gearbox: Gearbox {
        ratios: [5.087, 2.991, 2.035, 1.594, 1.286, 1.000],
        reverse: 4.696,
        final_drive: 2.866,
        efficiency: 0.91,
        shift_time: 0.37,
        clutch_capacity: 230.0,
        driven_axle: 1,
        differential: Differential::LimitedSlip { preload: 30.0, drive_bias: 2.0, coast_bias: 1.35 },
    },
    brakes: ROAD_BRAKES,
    // [E] Drag area from dimensions and estimated Cd; lift and side force estimates.
    aero: Aero { drag_area: 0.62, lift_area: [0.14, 0.25], side_area: 3.3, side_center: 0.30 },
};

pub const COUPE: Spec = Spec {
    mass: 1495.0,
    inertia: Vec3::new(2550.0, 2750.0, 560.0),
    cg_height: 0.49,
    wheelbase: 2.730,
    front_weight: 0.505,
    axles: [COUPE_FRONT, COUPE_REAR],
    steering: Steering { ratio: 14.5, turns: 2.8, ackermann: 1.0, caster: radians(6.5), kingpin: radians(11.5), trail: 0.026, scrub: 0.008 },
    tire: TireSpec {
        radius: 0.324,
        grip: Vec2::new(1.17, 1.17),
        cornering_scale: 1.40,
        relaxation: Vec2::new(0.13, 0.16),
        ..ROAD_TIRE
    },
    engine: Engine {
        displacement: 0.002979,
        torque_curve: COUPE_CURVE,
        inertia: 0.19,
        idle_rpm: 750.0,
        redline: 6500.0,
        radiator: 3800.0,
        fuel_litres: 63.0,
    },
    gearbox: Gearbox {
        ratios: [4.23, 2.53, 1.67, 1.23, 1.00, 0.83],
        reverse: 3.75,
        final_drive: 3.15,
        efficiency: 0.92,
        shift_time: 0.20,
        clutch_capacity: 490.0,
        driven_axle: 1,
        differential: Differential::LimitedSlip { preload: 45.0, drive_bias: 2.5, coast_bias: 1.5 },
    },
    brakes: BrakeSpec {
        discs: [
            Disc { diameter: 0.325, effective_radius: 0.130, piston_area: 0.00290, mass: 8.5, cooling_area: 0.17, vented: true },
            Disc { diameter: 0.328, effective_radius: 0.130, piston_area: 0.00190, mass: 6.2, cooling_area: 0.14, vented: true },
        ],
        line_pressure: 9.0e6,
        rear_knee: 4.0e6,
        rear_slope: 0.50,
        handbrake_torque: 450.0,
    },
    aero: Aero { drag_area: 0.62, lift_area: [0.08, 0.14], side_area: 3.9, side_center: 0.22 },
};
