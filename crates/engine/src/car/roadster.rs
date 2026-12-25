//! A short, open two-seat shell. Dimensions, part masses and joint strengths are estimates.

use super::*;

pub(super) fn parts() -> Vec<PartSpec> {
    use Stuff::*;
    let v = Vec3::new;
    let mut parts = Vec::new();
    let mut add = |name: &str, stuff, mass, corners, on: &[(&str, Hold, Vec3)]| {
        parts.push(PartSpec { name: name.into(), stuff, mass, corners, on: on.iter().map(|&(n, hold, at)| (n.into(), hold, at)).collect() });
    };
    let fold = |force, room| Hold::Fold { force, room };
    let shell = |at| [("floor pan", SHELL, at)];
    let hinges = Hold::Hinge { axis: Vec3::X, limits: (-1.2, 0.0), force: 8000.0 };
    let catch = |force| Hold::Catch { force };

    add("floor pan", Member, 72.0, boxed(ROADSTER_LAYOUT.floor, v(0.71, 0.045, 0.91)), &[]);
    add("bulkhead", Member, 40.0, boxed(v(0.0, 0.53, 0.72), v(0.72, 0.27, 0.04)), &[("floor pan", SHELL, v(0.0, 0.27, 0.72)), ("left sill", SHELL, v(0.70, 0.31, 0.72)), ("right sill", SHELL, v(-0.70, 0.31, 0.72)), ("transmission tunnel", SHELL, v(0.0, 0.36, 0.74))]);
    add("scuttle", Shell, 8.0, boxed(v(0.0, 0.78, 0.42), v(0.77, 0.035, 0.095)), &[("bulkhead", SHELL, v(0.0, 0.79, 0.70))]);
    add("rear bulkhead", Member, 27.0, boxed(v(0.0, 0.52, -0.65), v(0.71, 0.27, 0.045)), &shell(v(0.0, 0.27, -0.65)));
    add("transmission tunnel", Member, 23.0, boxed(v(0.0, 0.33, 0.00), v(0.13, 0.09, 0.85)), &shell(v(0.0, 0.27, 0.0)));
    add("boot floor", Member, 28.0, boxed(v(0.0, 0.36, -1.41), v(0.65, 0.035, 0.53)), &shell(v(0.0, 0.29, -0.87)));
    add("rear panel", Shell, 13.0, boxed(v(0.0, 0.66, -1.92), v(0.73, 0.16, 0.025)), &[("boot floor", SHELL, v(0.0, 0.39, -1.92))]);

    for (side, x) in [("left", 1.0), ("right", -1.0)] {
        let n = |part: &str| format!("{side} {part}");
        add(&n("sill"), Shell, 23.0, boxed(v(0.77 * x, 0.28, 0.0), v(0.065, 0.085, 0.91)), &shell(v(0.70 * x, 0.25, 0.0)));
        add(&n("A pillar"), Shell, 8.0, member(v(0.78 * x, 0.80, 0.40), v(0.60 * x, 1.20, -0.19), 0.022, 0.025),
            &[("scuttle", SHELL, v(0.76 * x, 0.81, 0.65))]);
        add(&n("B pillar"), Shell, 10.0, member(v(0.77 * x, 0.27, -0.64), v(0.76 * x, 0.78, -0.65), 0.035, 0.05),
            &[(&n("sill"), SHELL, v(0.77 * x, 0.31, -0.64)), ("rear bulkhead", SKIN, v(0.70 * x, 0.70, -0.65))]);
        add(&n("front rail"), Member, 20.0, member(v(0.43 * x, 0.37, 0.72), v(0.46 * x, 0.37, 1.55), 0.035, 0.045),
            &[("bulkhead", fold(70_000.0, 0.35), v(0.43 * x, 0.37, 0.72))]);
        add(&n("crush can"), Member, 15.0, member(v(0.46 * x, 0.37, 1.55), v(0.45 * x, 0.37, 1.94), 0.035, 0.04),
            &[(&n("front rail"), fold(50_000.0, 0.35), v(0.46 * x, 0.37, 1.55))]);
        add(&n("rear rail"), Member, 10.0, member(v(0.46 * x, 0.33, -0.67), v(0.46 * x, 0.36, -1.94), 0.04, 0.05),
            &[("floor pan", RAIL, v(0.46 * x, 0.29, -0.67)), ("boot floor", SKIN, v(0.46 * x, 0.36, -1.60))]);
        let wing = sheet([v(0.79 * x, 0.81, 0.67), v(0.68 * x, 0.70, 1.97), v(0.86 * x, 0.64, 1.97), v(0.86 * x, 0.64, 0.67)], 0.02);
        add(&n("wing"), Panel, 4.0, wing, &[("scuttle", SKIN, v(0.78 * x, 0.81, 0.67)), ("slam panel", SKIN, v(0.66 * x, 0.65, 1.93))]);
        let hinge = Hold::Hinge { axis: Vec3::Y, limits: if x > 0.0 { (-1.15, 0.0) } else { (0.0, 1.15) }, force: 14000.0 };
        let door = sheet([v(0.83 * x, 0.82, 0.65), v(0.83 * x, 0.81, -0.64), v(0.86 * x, 0.35, -0.64), v(0.86 * x, 0.35, 0.65)], 0.05);
        add(&n("front door"), Panel, 25.0, door, &[(&n("A pillar"), hinge, v(0.81 * x, 0.63, 0.65)), (&n("B pillar"), catch(CATCH), v(0.82 * x, 0.66, -0.64))]);
        let glass = sheet([v(0.82 * x, 0.78, 0.27), v(0.82 * x, 0.78, -0.62), v(0.66 * x, 0.97, -0.62), v(0.62 * x, 1.14, -0.02)], 0.004);
        add(&n("front window"), Window, 4.0, glass, &[(&n("front door"), bolted(2400.0), v(0.81 * x, 0.82, 0.04))]);
        let quarter = sheet([v(0.82 * x, 0.81, -0.66), v(0.69 * x, 0.69, -1.96), v(0.86 * x, 0.64, -1.99), v(0.86 * x, 0.64, -0.66)], 0.02);
        add(&n("quarter panel"), Panel, 9.0, quarter, &[(&n("B pillar"), SKIN, v(0.80 * x, 0.78, -0.66)), ("rear panel", SKIN, v(0.71 * x, 0.67, -1.95))]);
        add(&n("headlamp"), Headlamp, 2.2, boxed(v(0.57 * x, 0.53, 1.89), v(0.18, 0.055, 0.07)), &[("slam panel", bolted(900.0), v(0.53 * x, 0.65, 1.90))]);
        add(&n("tail lamp"), TailLamp, 1.1, boxed(v(0.56 * x, 0.63, -1.98), v(0.13, 0.055, 0.03)), &[("rear panel", bolted(900.0), v(0.56 * x, 0.63, -1.96))]);
        add(&n("mirror"), Plastic, 1.0, boxed(v(0.92 * x, 0.86, 0.47), v(0.08, 0.045, 0.04)), &[(&n("front door"), bolted(400.0), v(0.82 * x, 0.82, 0.47))]);
        add(&n("front door card"), Plastic, 3.0, boxed(v(0.79 * x, 0.59, 0.0), v(0.018, 0.20, 0.58)), &[(&n("front door"), bolted(800.0), v(0.80 * x, 0.59, 0.0))]);
    }

    let cans = |hold, y| [("left crush can", hold, v(0.45, y, 1.92)), ("right crush can", hold, v(-0.45, y, 1.92))];
    add("front bumper beam", Member, 9.0, boxed(v(0.0, 0.38, 1.96), v(0.56, 0.05, 0.025)), &cans(BEAM_MOUNT, 0.38));
    add("slam panel", Member, 7.0, boxed(v(0.0, 0.53, 1.89), v(0.40, 0.025, 0.04)), &cans(SKIN, 0.63));
    let bonnet = sheet([v(0.78, 0.79, 0.46), v(-0.78, 0.79, 0.46), v(-0.70, 0.54, 1.85), v(0.70, 0.54, 1.85)], 0.02);
    add("bonnet", Panel, 12.0, bonnet, &[("scuttle", hinges, v(0.0, 0.82, 0.71)), ("slam panel", catch(5000.0), v(0.0, 0.69, 1.91))]);
    let deck = sheet([v(0.74, 0.80, -0.74), v(-0.74, 0.80, -0.74), v(-0.69, 0.82, -1.84), v(0.69, 0.82, -1.84)], 0.02);
    let boot_hinge = Hold::Hinge { axis: Vec3::X, limits: (0.0, 1.4), force: 8000.0 };
    add("boot lid", Panel, 12.0, deck, &[("rear bulkhead", boot_hinge, v(0.0, 0.79, -0.74)), ("rear panel", catch(9000.0), v(0.0, 0.69, -1.93))]);
    for (name, z, part) in [("front bumper", 2.015, "front bumper beam"), ("rear bumper", -2.015, "rear panel")] {
        add(name, Plastic, 5.0, boxed(v(0.0, 0.44, z), v(0.83, 0.19, 0.035)), &[(part, bolted(3000.0), v(0.0, 0.44, z))]);
    }
    let glass = sheet([v(0.78, 0.875, 0.375), v(-0.78, 0.875, 0.375), v(-0.585, 1.20, -0.225), v(0.585, 1.20, -0.225)], 0.006);
    add("windscreen", Windscreen, 10.0, glass, &[("scuttle", bolted(9000.0), v(0.0, 0.84, 0.67))]);
    add("windscreen header", Shell, 5.0, boxed(v(0.0, 1.20, -0.23), v(0.62, 0.022, 0.035)),
        &[("left A pillar", SHELL, v(0.60, 1.21, 0.16)), ("right A pillar", SKIN, v(-0.60, 1.21, 0.16))]);
    for (side, x) in [("left", 0.36), ("right", -0.36)] {
        add(&format!("{side} roll hoop"), Shell, 4.0, member(v(x, 0.74, -0.63), v(x, 1.09, -0.61), 0.16, 0.035),
            &[("rear bulkhead", SHELL, v(x, 0.75, -0.63))]);
    }

    add("front subframe", Member, 12.0, boxed(v(0.0, 0.27, 0.96), v(0.55, 0.042, 0.2)), &shell(v(0.0, 0.26, 0.80)));
    add("rear subframe", Member, 22.0, boxed(v(0.0, 0.27, -1.10), v(0.55, 0.04, 0.22)), &shell(v(0.0, 0.27, -0.89)));
    add("engine block", Aluminium, 60.0, boxed(v(0.0, 0.45, 0.91), v(0.26, 0.16, 0.27)), &[("front subframe", bolted(44000.0), v(0.0, 0.32, 0.92))]);
    add("cylinder head", Aluminium, 15.0, boxed(v(0.0, 0.63, 0.91), v(0.22, 0.065, 0.24)), &[("engine block", bolted(60000.0), v(0.0, 0.61, 0.91))]);
    add("sump", Aluminium, 6.0, boxed(v(0.0, 0.25, 0.91), v(0.19, 0.032, 0.17)), &[("engine block", bolted(15000.0), v(0.0, 0.28, 0.91))]);
    add("gearbox", Aluminium, 35.0, boxed(v(0.0, 0.34, 0.40), v(0.14, 0.12, 0.25)), &[("engine block", bolted(40000.0), v(0.0, 0.36, 0.65)), ("transmission tunnel", bolted(12000.0), v(0.0, 0.38, 0.30))]);
    add("propeller shaft", Member, 8.0, member(v(0.0, 0.28, 0.19), v(0.0, 0.28, -1.04), 0.03, 0.03),
        &[("gearbox", bolted(18000.0), v(0.0, 0.28, 0.19)), ("differential", bolted(18000.0), v(0.0, 0.28, -1.04))]);
    add("differential", Iron, 34.0, boxed(v(0.0, 0.34, -1.15), v(0.17, 0.12, 0.15)), &[("rear subframe", bolted(30000.0), v(0.0, 0.28, -1.15))]);
    add("radiator", Aluminium, 10.0, boxed(v(0.0, 0.40, 1.72), v(0.36, 0.15, 0.02)), &[("slam panel", bolted(2500.0), v(0.0, 0.61, 1.82))]);
    add("battery", Plastic, 14.0, boxed(v(0.45, 0.47, -1.65), v(0.12, 0.085, 0.09)), &[("boot floor", bolted(4000.0), v(0.45, 0.40, -1.65))]);
    add("steering rack", Member, 7.0, boxed(v(0.0, 0.35, 0.98), v(0.52, 0.03, 0.035)), &[("front subframe", bolted(18000.0), v(0.0, 0.31, 0.98))]);
    add("exhaust", Member, 14.0, member(v(-0.24, 0.19, 0.89), v(-0.34, 0.23, -1.97), 0.035, 0.032),
        &[("floor pan", bolted(9000.0), v(-0.26, 0.24, 0.0)), ("boot floor", bolted(9000.0), v(-0.34, 0.31, -1.68))]);
    add("fuel tank", Plastic, 22.0, boxed(v(0.0, 0.45, -0.87), v(0.48, 0.12, 0.17)), &[("rear bulkhead", bolted(14000.0), v(0.0, 0.43, -0.72))]);
    add("fuel line", Member, 0.4, member(v(0.27, 0.24, -0.83), v(0.27, 0.25, 1.04), 0.008, 0.008),
        &[("floor pan", bolted(3500.0), v(0.27, 0.24, 0.0)), ("fuel tank", bolted(1500.0), v(0.27, 0.31, -0.81))]);
    for (side, x) in [("left", 1.0), ("right", -1.0)] {
        add(&format!("{side} driveshaft"), Member, 4.0, member(v(0.14 * x, 0.31, -1.15), v(0.67 * x, 0.31, -1.15), 0.018, 0.018),
            &[("differential", bolted(22000.0), v(0.14 * x, 0.31, -1.15))]);
        add(&format!("{side} brake line"), Member, 0.3, member(v(0.53 * x, 0.25, -1.13), v(0.53 * x, 0.28, 1.10), 0.008, 0.008),
            &[("floor pan", bolted(3000.0), v(0.53 * x, 0.26, 0.0)), ("front subframe", bolted(1500.0), v(0.53 * x, 0.28, 1.10))]);
        for (axle, end) in ["front", "rear"].into_iter().enumerate() {
            let z = ROADSTER_LAYOUT.axles[axle];
            let track = ROADSTER_LAYOUT.half_track[axle] * x;
            let y = ROADSTER_LAYOUT.radius;
            let pivot = v(0.8 * track, y, z + if axle == 0 { -ARM } else { ARM });
            let hub_at = v(0.86 * track, y, z);
            let arm = format!("{side} {end} arm");
            add(&arm, Member, 9.0, member(pivot, hub_at, 0.1, 0.04), &[("floor pan", Hold::Arm, pivot)]);
            let (hold, anchor) = if axle == 0 { (Hold::Steer, v(track, y, z)) } else { (bolted(30000.0), hub_at) };
            add(&format!("{side} {end} hub"), Iron, if axle == 0 { 13.0 } else { 12.0 },
                boxed(hub_at, v(0.052, 0.12, 0.13)), &[(&arm, hold, anchor)]);
        }
    }

    add("carpet", Carpet, 13.0, boxed(v(0.0, 0.294, 0.0), v(0.68, 0.008, 0.65)), &[("floor pan", bolted(4000.0), v(0.0, 0.285, 0.0))]);
    add("dashboard", Plastic, 14.0, boxed(v(0.0, 0.68, 0.55), v(0.69, 0.08, 0.12)), &[("bulkhead", bolted(12000.0), v(0.0, 0.76, 0.70))]);
    add("instruments", Plastic, 1.5, boxed(v(-0.36, 0.75, 0.46), v(0.15, 0.045, 0.045)), &[("dashboard", bolted(1200.0), v(-0.36, 0.78, 0.48))]);
    add("steering column", Member, 5.0, member(v(-0.36, 0.65, 0.60), v(-0.36, 0.80, 0.33), 0.02, 0.02),
        &[("dashboard", Hold::Weld { force: 9000.0, torque: 600.0 }, v(-0.36, 0.71, 0.56))]);
    let tilt = Quat::from_rotation_x(-0.4);
    let rim = (0..10).flat_map(|i| [0.012, -0.012].map(|z| v(-0.36, 0.80, 0.33) + tilt * v((i as f32 * TAU / 10.0).cos() * 0.18, (i as f32 * TAU / 10.0).sin() * 0.18, z)));
    add("steering wheel", Leather, 2.2, rim.collect(), &[("steering column", bolted(5000.0), v(-0.36, 0.80, 0.33))]);
    add("pedals", Aluminium, 3.0, boxed(v(-0.36, 0.43, 0.66), v(0.13, 0.05, 0.02)), &[("bulkhead", bolted(3000.0), v(-0.36, 0.55, 0.70))]);
    add("gear lever", Leather, 1.0, member(v(0.0, 0.41, 0.27), v(0.0, 0.62, 0.23), 0.018, 0.018),
        &[("transmission tunnel", bolted(900.0), v(0.0, 0.41, 0.27))]);
    for (whose, x) in [("passenger's", 0.36), ("driver's", -0.36)] {
        let n = |part: &str| format!("{whose} {part}");
        add(&n("seat"), Leather, 13.0, boxed(v(x, 0.43, -0.04), v(0.24, 0.08, 0.24)), &[("floor pan", bolted(20000.0), v(x, 0.29, -0.03))]);
        add(&n("seat back"), Leather, 11.0, member(v(x, 0.48, -0.22), v(x, 0.98, -0.39), 0.23, 0.05),
            &[(&n("seat"), Hold::Weld { force: 16000.0, torque: 1800.0 }, v(x, 0.48, -0.22))]);
        add(&n("headrest"), Leather, 1.4, boxed(v(x, 1.04, -0.40), v(0.12, 0.08, 0.045)), &[(&n("seat back"), bolted(1800.0), v(x, 0.98, -0.39))]);
    }
    parts
}

pub(super) const ARCH_Y: f32 = 0.306;
pub(super) const ARCH_R: f32 = crate::drive::ROADSTER.tire.radius + 0.032;

/// Side-view stations (x back from the nose, y up), estimates for a car of these published dimensions. The
/// middle of the car is open, so `top` there is the line the windscreen frame and the seat hoops would make.
pub(super) const OUTLINE: Outline = Outline {
    zf: 1.955,
    top: &[
        (0.10, 0.550), (0.45, 0.635), (0.80, 0.720), (1.20, 0.800), (1.55, 0.880), (1.85, 1.040), (2.15, 1.200),
        (2.55, 1.030), (2.95, 0.840), (3.70, 0.840), (3.85, 0.760), (3.915, 0.500),
    ],
    belt: &[
        (0.10, 0.550), (0.45, 0.640), (0.80, 0.720), (1.20, 0.770), (1.55, 0.785), (1.90, 0.760), (2.50, 0.790),
        (2.95, 0.840), (3.11, 0.860), (3.70, 0.850), (3.85, 0.780), (3.915, 0.500),
    ],
    roof_hw: &[(1.55, 0.720), (2.15, 0.600), (3.00, 0.600)],
    skin: side_x,
};

/// The A pillar is a slim post: from the side it shows 6.5 to 8 cm, the door glass's front edge running parallel
/// to the windscreen's from the door's front edge up, and the screen's top corners sit 4 cm inboard of the door
/// glass, which is the post's depth front to back.
pub(super) const CABIN: Cabin = Cabin {
    body: &OUTLINE,
    screen: [(1.58, 0.875, 0.780), (2.18, 1.200, 0.560)],
    windows: &[[
        &[(1.55, Level::Belt), (2.22, Level::Above(0.36))],
        &[(2.58, Level::Belt), (2.58, Level::Above(0.19))],
    ]],
    roof_x: (2.17, 2.17),
    back: [(0.0, 0.0, 0.0); 2],
    sail: &[(2.70, Level::Belt), (2.70, Level::Above(0.17))],
};

/// Where the roadster's tail is at height `y`.
pub(super) fn tail_z(y: f32) -> f32 {
    OUTLINE.zf - super::body::through(&[(0.50, 3.915), (0.70, 3.89), (0.82, 3.80)], y)
}

/// A point on the tail `q` out from the middle and `y` up, going round the corner onto the quarter panel.
pub(super) fn tail_pt(side: f32, q: f32, y: f32) -> Vec3 {
    let zc = tail_z(y);
    let w = side_x(zc, y, true);
    if q <= w {
        let frac = (q / (0.88 * plan_scale(zc))).min(1.0);
        Vec3::new(side * q, y, wrap_z(zc, frac))
    } else {
        side_pt(side, zc + (q - w), y, true)
    }
}

pub(super) fn plan_scale(z: f32) -> f32 {
    if z > 1.24 {
        let t = ((z - 1.24) / 0.715).clamp(0.0, 1.0);
        1.0 - 0.18 * t * t
    } else if z < -1.24 {
        let t = ((-1.24 - z) / 0.72).clamp(0.0, 1.0);
        1.0 - 0.13 * t * t
    } else {
        1.0
    }
}

pub(super) fn wrap_z(z: f32, frac_x: f32) -> f32 {
    let f = frac_x.clamp(0.0, 1.0).powf(2.2);
    if z > 1.45 {
        let t = ((z - 1.45) / 0.505).clamp(0.0, 1.0);
        z - 0.18 * t * f
    } else if z < -1.45 {
        let t = ((-1.45 - z) / 0.51).clamp(0.0, 1.0);
        z + 0.15 * t * f
    } else {
        z
    }
}

/// The shoulder line: low at the nose, up over the front wheels, a dip along the door and up again over the rear
/// wheels.
pub(super) fn belt_y(z: f32) -> f32 {
    OUTLINE.belt(z)
}

pub(super) fn crease_y(z: f32) -> f32 {
    (0.705 - 0.015 * (z / 1.8).clamp(-1.0, 1.0)).min(belt_y(z) - 0.04)
}

pub(super) fn side_x(z: f32, y: f32, upper: bool) -> f32 {
    let cy = crease_y(z);
    let by = belt_y(z);
    let base = if y < 0.34 {
        let t = ((y - 0.195) / 0.145).clamp(0.0, 1.0);
        0.726 + 0.122 * t.sqrt()
    } else if y < cy || (!upper && (y - cy).abs() < 0.002) {
        let t = ((y - 0.34) / (cy - 0.34).max(0.05)).clamp(0.0, 1.0);
        0.848 + 0.032 * (PI * t).sin() + 0.018 * t
    } else if y <= by + 0.002 {
        let t = ((y - cy) / (by - cy).max(0.04)).clamp(0.0, 1.0);
        0.852 - 0.034 * t * t
    } else {
        return OUTLINE.glass_hw(z, y);
    };
    let waist = -0.010 * (-((z - 0.05) / 0.45).powi(2)).exp() * ((y - 0.45) / 0.35).clamp(0.0, 1.0);
    let haunch = if z < -0.62 {
        0.026 * (-((z + 1.15) / 0.42).powi(2)).exp() * ((y - 0.46) / 0.36).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (base + waist + haunch) * 0.965 * plan_scale(z)
}

pub(super) fn side_pt(side: f32, z: f32, y: f32, upper: bool) -> Vec3 {
    let w = side_x(z, y, upper);
    let max_w = 0.880 * plan_scale(z);
    let z = wrap_z(z, (w / max_w.max(0.1)).min(1.0));
    Vec3::new(side * w, y, z)
}

pub(super) fn bonnet_w(z: f32) -> f32 {
    0.745 * plan_scale(z)
}

/// The bonnet: its middle follows the table less its crown, rising towards the cowl above the wings, which
/// stay on the shoulder line.
pub(super) fn bonnet_pt(u: f32, z: f32) -> Vec3 {
    let crown = 0.028;
    let center_y = OUTLINE.top(z) - crown;
    let edge_y = belt_y(z);
    let base_y = center_y + (edge_y - center_y) * u.abs().powf(1.8);
    let y = base_y + crown * (1.0 - u * u).max(0.0);
    Vec3::new(u * bonnet_w(z), y, wrap_z(z, u.abs() * 0.85))
}

pub(super) fn boot_w(z: f32) -> f32 {
    0.700 * plan_scale(z)
}

/// The rear deck: level between the hoops and the tail, a little higher at its edges over the rear wheels.
pub(super) fn boot_pt(u: f32, z: f32) -> Vec3 {
    let x = OUTLINE.x(z);
    let deck = super::body::through(&[(2.70, 0.800), (2.95, 0.840), (3.70, 0.840), (3.85, 0.760)], x);
    Vec3::new(u * boot_w(z), deck + 0.020 * u * u, wrap_z(z, u.abs() * 0.82))
}
