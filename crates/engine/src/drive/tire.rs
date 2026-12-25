use glam::Vec2;

use super::{smoothstep, Ground};

pub(crate) const RIM_RADIUS: f32 = 0.21;

#[derive(Clone, Copy, Debug)]
pub struct TireSpec {
    pub radius: f32,
    pub nominal_load: f32,
    pub pressure_kpa: f32,
    pub vertical_rate: f32,
    pub vertical_damping: f32,
    pub grip: Vec2,
    pub cornering_scale: f32,
    pub relaxation: Vec2,
    /// [E] Extra hysteresis at low speed, fading out by 100 km/h.
    pub low_speed_rolling: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Tire {
    /// Tread, carcass and gas in °C.
    pub temperature: [f32; 3],
    /// Remaining inflation relative to a sealed tire at the same temperature.
    pub inflation: f32,
    /// Fraction of usable tread consumed.
    pub wear: f32,
    /// Flat spot depth in metres.
    pub flat_spot: f32,
    pub punctured: bool,
    pub off_rim: bool,
    /// Effective radial runout at the bent spot, m.
    pub rim_bend: f32,
    bead_work: f32,
    deflection: Vec2,
    blistering: f32,
    flat_spot_phase: f32,
}

impl Tire {
    pub(crate) fn new(ambient: f32) -> Self {
        Self {
            temperature: [ambient; 3],
            inflation: 1.0,
            wear: 0.0,
            flat_spot: 0.0,
            punctured: false,
            off_rim: false,
            rim_bend: 0.0,
            bead_work: 0.0,
            deflection: Vec2::ZERO,
            blistering: 0.0,
            flat_spot_phase: 0.0,
        }
    }

    pub fn pressure_kpa(&self, spec: &TireSpec) -> f32 {
        (((spec.pressure_kpa + 101.3) * (self.temperature[2] + 273.15) / 293.15 - 101.3) * self.inflation).max(0.0)
    }

    pub(crate) fn slip_angle(&self, spec: &TireSpec) -> f32 {
        (-self.deflection.y / spec.relaxation.y).atan()
    }

    pub(super) fn release(&mut self) {
        self.deflection = Vec2::ZERO;
    }

    pub(super) fn leak(&mut self, dt: f32) {
        if self.punctured {
            // [E] A rapid leak with its bead still on the rim.
            self.inflation = (self.inflation - self.inflation * 0.45 * dt).max(0.0);
        }
    }

    pub(crate) fn burst(&mut self) {
        self.punctured = true;
        self.inflation = self.inflation.min(0.12);
    }

    pub(crate) fn impact(&mut self, energy: f32) {
        // [E] Roughly 1 kJ is the order of the ISO rim proof impact.
        if energy > 1200.0 {
            self.burst();
            self.rim_bend = self.rim_bend.max(((energy - 1200.0) / 180_000.0).clamp(0.0, 0.018));
        }
    }

    pub(super) fn radius_loss(&self, phase: f32) -> f32 {
        let bend = self.rim_bend * phase.cos().max(0.0).powi(4);
        bend + self.flat_spot * (phase - self.flat_spot_phase).cos().max(0.0).powi(8)
    }

    pub(super) fn forces(&mut self, patch: &Patch, tread: TreadMotion, dt: f32) -> TireForce {
        let slip_speed = tread.slip();
        if self.off_rim {
            // [E] Metal has sliding friction but no pneumatic trail or tread relaxation.
            let force = -slip_speed / slip_speed.length().max(0.8) * patch.rim_friction;
            return TireForce { force, aligning: 0.0 };
        }
        let speed = tread.velocity.x.abs();
        let decay = Vec2::splat(speed * dt) / patch.relaxation;
        // Rational approximation of the exponential update. It also gives the
        // exact zero-speed limit: deflection changes by slip velocity times dt.
        let gain = dt / (Vec2::ONE + decay * (Vec2::splat(0.5) + decay / 12.0));
        self.deflection -= (slip_speed + self.deflection * speed / patch.relaxation) * gain;
        let slip = self.deflection / patch.relaxation;
        let blend = smoothstep(0.8, 2.5, speed);
        let mut result = TireForce::default();
        if blend > 0.0 {
            result = patch.curve.force(slip.x, -slip.y.atan());
            result.force *= blend;
            result.aligning *= blend;
        }
        if blend < 1.0 {
            let stiffness = patch.curve.stiffness / patch.relaxation;
            let m = stiffness * patch.patch_mass;
            let damping = Vec2::new(m.x.sqrt(), m.y.sqrt()) * 1.4;
            let linear = self.deflection * stiffness - slip_speed * damping;
            result.force += limit(linear, patch.curve.peak) * (1.0 - blend);
        }

        // Yield the stored deflection during sliding so a locked wheel can
        // regain grip as soon as the driver releases the brake.
        self.deflection = self.deflection.clamp(-patch.relaxation * 1.5, patch.relaxation * 1.5);
        if blend == 0.0 {
            let stiffness = (patch.curve.stiffness / patch.relaxation).max(Vec2::splat(1.0));
            self.deflection = limit(self.deflection, patch.curve.peak / stiffness);
        }
        result
    }

    pub(super) fn heat(&mut self, patch: &Patch, force: Vec2, motion: TreadMotion, rolling: f32, ambient: f32, dt: f32) {
        let [tread, carcass, gas] = self.temperature;
        let speed = motion.velocity.x.abs();
        let slip = motion.slip();
        // [E] Friction goes mostly to the tread; rolling hysteresis goes mostly
        // to the carcass. The road and the air are both at ambient temperature.
        let sliding = (force * slip).abs().element_sum();
        let hysteresis = rolling * speed;
        if self.punctured && !self.off_rim && self.inflation < 0.15 {
            // [E] Work in the collapsed sidewall and sliding tread eventually unseats the bead.
            self.bead_work += (0.45 * sliding + hysteresis) * dt;
            self.off_rim = self.bead_work > 55_000.0;
        }
        let into_carcass = 35.0 * (tread - carcass);
        let into_gas = 5.0 * (carcass - gas);
        let road = patch.curve.load / patch.pressure.max(60.0);
        self.temperature[0] +=
            (0.65 * sliding + 0.25 * hysteresis - into_carcass - (0.85 * road + 4.0 + 1.9 * speed.sqrt()) * (tread - ambient)) * dt / 2700.0;
        self.temperature[1] += (0.75 * hysteresis + into_carcass - into_gas - (6.0 + speed.sqrt()) * (carcass - ambient)) * dt / 9000.0;
        self.temperature[2] += into_gas * dt / 82.0;
        let hot = (tread - 110.0).max(0.0);
        self.wear = (self.wear + sliding * (1.0 + hot * 0.02) * dt * 2.0e-9).min(1.0);
        self.blistering = (self.blistering + sliding * hot * dt * 2.0e-10).min(1.0);
        if speed > 4.0 && motion.spin_speed.abs() < 0.15 * speed {
            if self.flat_spot <= 1.0e-6 {
                self.flat_spot_phase = motion.phase;
            }
            self.flat_spot = (self.flat_spot + (force.x * slip.x).abs() * dt * 8.0e-9).min(0.006);
        } else {
            self.flat_spot *= (1.0 - speed * dt * 0.0004).max(0.0);
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct TreadMotion {
    pub velocity: Vec2,
    pub spin_speed: f32,
    pub phase: f32,
}

impl TreadMotion {
    fn slip(self) -> Vec2 {
        self.velocity - Vec2::new(self.spin_speed, 0.0)
    }
}

pub(super) struct Contact {
    pub load: f32,
    pub camber: f32,
    pub side: f32,
    pub speed: f32,
    pub effective_mass: Vec2,
}

/// Inflation and temperature barely change in a 240 Hz step. Reuse their
/// factors while the patch and its normal load move at the faster rate.
pub(super) struct Condition {
    pub vertical_rate: f32,
    pub radius: f32,
    pub vertical_damping: f32,
    pressure: f32,
    pressure_delta: f32,
    grip: f32,
    stiffness: f32,
    cornering: f32,
    hydro_speed: f32,
    rolling: f32,
    pub scrub: f32,
}

impl Condition {
    pub(super) fn new(spec: &TireSpec, tire: &Tire) -> Self {
        let pressure = tire.pressure_kpa(spec);
        let ratio = pressure / spec.pressure_kpa;
        let flat = 1.0 - smoothstep(0.05, 0.65, ratio);
        let tread = tire.temperature[0];
        let temp_grip = 0.80 + 0.20 * (-((tread - 70.0) / 40.0).powi(2)).exp();
        Self {
            vertical_rate: if tire.off_rim { 1.6e6 } else { spec.vertical_rate * ratio.min(1.8).powf(0.6).max(0.30) },
            radius: if tire.off_rim { RIM_RADIUS } else { spec.radius - (1.0 - smoothstep(0.0, 0.55, ratio)) * 0.025 },
            vertical_damping: if tire.off_rim { 250.0 } else { spec.vertical_damping },
            pressure,
            // Fade away the fit's pressure correction as the carcass
            // collapses. The published fit assumes an inflated tire.
            pressure_delta: (ratio - 1.0) * (1.0 - flat),
            grip: temp_grip * (1.0 - 0.10 * tire.wear) * (1.0 - 0.20 * tire.blistering) * (1.0 - 0.45 * flat),
            stiffness: 1.0 - 0.55 * flat,
            cornering: spec.cornering_scale * (1.0 - 0.003 * (tread - 70.0).max(0.0)).max(0.35),
            hydro_speed: (6.34 / 3.6) * pressure.max(25.0).sqrt() * (1.0 - 0.22 * tire.wear),
            rolling: if tire.off_rim { 10.0 } else { ratio.max(0.05).powf(-0.403228) + 0.8 * flat },
            // [E] The folded sidewall scrubs along the pavement as well as resisting spin.
            scrub: if tire.off_rim { 0.0 } else { 0.045 * flat },
        }
    }
}

pub(super) struct Patch {
    curve: Curve,
    pressure: f32,
    relaxation: Vec2,
    patch_mass: Vec2,
    rolling: f32,
    rim_friction: f32,
}

impl Patch {
    pub(super) fn new(spec: &TireSpec, tire: &Condition, ground: &Ground, contact: Contact) -> Self {
        let Contact { load, camber, side, speed, effective_mass } = contact;
        let wet = ground.wetness.clamp(0.0, 1.0).max(smoothstep(0.0, 0.0008, ground.water_depth));
        let loose = ground.looseness.clamp(0.0, 1.0);
        // [E] Horne pressure onset, with a shallow-water and worn-tread correction.
        let water = smoothstep(0.0008, 0.0025, ground.water_depth);
        let hydro = water * smoothstep(0.70, 1.05, speed / tire.hydro_speed);
        let grip = ground.grip.max(0.0) * (1.0 - 0.22 * wet) * (1.0 - 0.30 * loose) * tire.grip;
        let scale = spec.grip * grip * Vec2::new(1.0 - 0.87 * hydro, 1.0 - 0.93 * hydro);
        let stiffness = tire.stiffness * (1.0 - 0.70 * hydro) * (1.0 - 0.35 * loose);
        Self {
            curve: Curve::new(spec, load, camber * side, side, tire.pressure_delta, scale, Vec2::new(stiffness, stiffness * tire.cornering)),
            pressure: tire.pressure,
            relaxation: spec.relaxation,
            patch_mass: effective_mass,
            rolling: tire.rolling * (1.0 + 0.2 * wet + 4.0 * loose),
            rim_friction: 0.4 * load * ground.grip.max(0.0) * (1.0 - 0.30 * wet),
        }
    }

    pub(super) fn rolling(&self, spec: &TireSpec, speed: f32) -> f32 {
        let v = speed.abs() * 0.06;
        let mu = 0.00699078 + 0.00153535 * v + 0.000085571 * v.powi(4) + spec.low_speed_rolling * (1.0 - smoothstep(12.0, 27.78, speed.abs()));
        // The published load exponent is on total force rather than on Crr.
        spec.nominal_load * (self.curve.load / spec.nominal_load).powf(0.894439) * mu * self.rolling * smoothstep(0.0, 0.5, speed.abs())
    }
}

#[derive(Default)]
pub(super) struct TireForce {
    /// Longitudinal, then lateral (left-positive).
    pub force: Vec2,
    pub aligning: f32,
}

struct Curve {
    load: f32,
    dfz: f32,
    gamma: f32,
    side: f32,
    radius: f32,
    peak: Vec2,
    stiffness: Vec2,
    shift: Vec2,
    offset: Vec2,
}

impl Curve {
    // Published MF 6.2 road set, research §1.6. Side mirrors ply steer.
    fn new(spec: &TireSpec, load: f32, camber: f32, side: f32, dp: f32, grip: Vec2, stiffness: Vec2) -> Self {
        let nominal = spec.nominal_load;
        let dfz = (load / nominal - 1.0).clamp(-1.0, 2.5);
        let gamma = camber.sin();
        let dp = dp.clamp(-0.7, 0.5);
        let mu_x = (1.02391 - 0.08424 * dfz) * (1.0 - 0.096995 * dp + 0.063227 * dp * dp);
        let mu_y = (0.878268 - 0.06446 * dfz) * (1.0 - 0.164649 * dp + 0.283194 * dp * dp);
        let kx = load * (21.3873 + 14.0007 * dfz) * (-0.405326 * dfz).exp() * (1.0 - 0.349461 * dp + 0.387840 * dp * dp);
        let ky = -15.5715
            * nominal
            * (1.0 - 0.620596 * dp)
            * (1.98177 * (load / (1.73127 * nominal * (1.0 - 0.064782 * dp))).atan()).sin()
            * (1.0 - 0.365350 * gamma.abs());
        let camber_offset = load * (-0.163544 - 0.491003 * dfz) * gamma;
        let camber_stiffness = load * (-0.884005 - 0.237260 * dfz);
        Self {
            load,
            dfz,
            gamma,
            side,
            radius: spec.radius,
            peak: load * Vec2::new(mu_x, mu_y) * grip,
            stiffness: Vec2::new(kx, -ky) * stiffness,
            shift: Vec2::new(
                0.000212599 + 0.00115951 * dfz,
                -0.00183371 + 0.00346401 * dfz + (camber_stiffness * gamma - camber_offset) / (ky - 1.0e-6),
            ),
            offset: Vec2::new(load * (1.5924e-5 + 1.0432e-4 * dfz), load * (-0.00675428 + 0.0363792 * dfz) + camber_offset) * grip,
        }
    }

    fn force(&self, kappa: f32, alpha: f32) -> TireForce {
        let alpha = alpha * self.side;
        let x = kappa + self.shift.x;
        let y = alpha + self.shift.y;
        let ex = (0.110313 + 0.313469 * self.dfz) * (1.0 - 0.001606 * x.signum());
        let ey = (-0.809777 - 0.600181 * self.dfz) * (1.0 - (0.099173 - 6.55780 * self.gamma) * y.signum());
        let fx = self.peak.x * (1.58523 * mf(self.stiffness.x * x / (1.58523 * self.peak.x + 1.0e-6), ex)).sin() + self.offset.x;
        let fy = self.peak.y * (1.343 * mf(-self.stiffness.y * y / (1.343 * self.peak.y + 1.0e-6), ey)).sin() + self.offset.y;
        let gx = combined(alpha, 0.000233272, 12.7633 / (1.0 + (9.57871 * kappa).powi(2)).sqrt(), 1.02796, -0.452025 - 0.473049 * self.dfz);
        let gy = combined(
            kappa,
            0.0118479 + 7.6365e-6 * self.dfz,
            10.7589 / (1.0 + (7.70420 * (alpha - 3.4028e-6)).powi(2)).sqrt(),
            1.06692,
            0.308245 + 7.4878e-6 * self.dfz,
        );
        let side_slip =
            self.peak.y * (0.0560024 + 7.4849e-6 * self.dfz) * (2.02759 * (15.7623 * kappa).atan()).sin() / (1.0 + (98.4047 * alpha).powi(2)).sqrt();
        let fx = gx * fx;
        let fy = gy * fy + side_slip;

        let at = alpha + 0.00148361 + 0.00202018 * self.dfz + (0.240317 - 0.210114 * self.dfz) * self.gamma;
        let eq = at.hypot(self.stiffness.x / self.stiffness.y.max(1.0) * kappa).copysign(at);
        let bt = (11.6667 - 1.30355 * self.dfz) * (1.0 + 0.177918 * self.gamma - 0.162481 * self.gamma.abs());
        let et =
            (-2.19802 + 1.01851 * self.dfz) * (1.0 + (0.278380 - 0.548415 * self.gamma) * std::f32::consts::FRAC_2_PI * (bt * 1.29027 * eq).atan());
        let trail =
            self.radius * (0.0886973 - 0.00586348 * self.dfz) * (1.0 + 0.380560 * self.gamma) * (1.29027 * mf(bt * eq, et)).cos() * alpha.cos();
        TireForce { force: Vec2::new(fx, fy * self.side), aligning: -trail * (fy - side_slip) * self.side }
    }
}

fn mf(bx: f32, e: f32) -> f32 {
    (bx - e.min(1.0) * (bx - bx.atan())).atan()
}

fn combined(slip: f32, shift: f32, b: f32, c: f32, e: f32) -> f32 {
    ((c * mf(b * (slip + shift), e)).cos() / (c * mf(b * shift, e)).cos()).max(0.0)
}

fn limit(force: Vec2, peak: Vec2) -> Vec2 {
    force / (force / peak.max(Vec2::splat(1.0e-6))).length().max(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOMINAL: f32 = 4826.0;

    fn published(load: f32, dp: f32) -> Curve {
        Curve::new(&crate::drive::HATCHBACK.tire, load, 0.0, 1.0, dp, Vec2::ONE, Vec2::ONE)
    }

    fn peaks(load: f32) -> Vec2 {
        let tire = published(load, 0.0);
        (0..=500).fold(Vec2::ZERO, |peak, i| {
            let slip = i as f32 * 0.001;
            peak.max(Vec2::new(tire.force(slip, 0.0).force.x, -tire.force(0.0, slip).force.y))
        })
    }

    #[test]
    fn published_peaks_and_combined_slip() {
        let peak = peaks(NOMINAL) / NOMINAL;
        assert!((peak.x - 1.02391).abs() < 0.0001);
        // The published vertical offset adds 0.00675 to the negative peak.
        assert!((peak.y - 0.88502).abs() < 0.0001);
        for (load, k, a, expected) in [(4826.0, 0.12, 0.10, Vec2::new(3597.71, -2638.08)), (3500.0, -0.16, 0.12, Vec2::new(-2669.26, -2039.89))] {
            let combined = published(load, 0.0).force(k, a);
            assert!((combined.force - expected).abs().max_element() < 0.10);
        }
    }

    #[test]
    fn peak_friction_is_load_sensitive() {
        let light = peaks(2500.0);
        let heavy = peaks(5000.0);
        assert!(heavy.cmpgt(light).all());
        assert!(heavy.cmplt(light * 1.94).all());
        let low = published(NOMINAL, -0.20);
        let high = published(NOMINAL, 0.20);
        assert!(low.stiffness.y > high.stiffness.y);
    }

    #[test]
    fn water_and_punctures_reduce_grip() {
        let spec = &crate::drive::ROADSTER.tire;
        let mut tire = Tire::new(20.0);
        let dry = Ground::default();
        let flooded = Ground { water_depth: 0.003, ..dry };
        let load = |condition, ground, speed| {
            Patch::new(spec, condition, ground, Contact { load: 3500.0, camber: 0.0, side: 1.0, speed, effective_mass: Vec2::ONE }).curve.peak
        };
        let healthy = Condition::new(spec, &tire);
        assert!(load(&healthy, &flooded, 32.0).cmplt(load(&healthy, &dry, 32.0) * 0.2).all());
        tire.punctured = true;
        for _ in 0..20 * 240 {
            tire.leak(1.0 / 240.0);
        }
        let flat = Condition::new(spec, &tire);
        assert!(flat.pressure < 2.0 && flat.vertical_rate < healthy.vertical_rate * 0.35);
        assert!(load(&flat, &dry, 20.0).cmplt(load(&healthy, &dry, 20.0) * 0.6).all());
    }
}
