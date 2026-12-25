use super::{lookup, smoothstep, Controls, Spec};

const RPM: f32 = std::f32::consts::TAU / 60.0;

#[derive(Clone, Copy, Debug)]
pub enum Differential {
    Open,
    /// Clutch pack preload (N·m), plus drive and coast torque bias ratios.
    LimitedSlip {
        preload: f32,
        drive_bias: f32,
        coast_bias: f32,
    },
}

impl Differential {
    fn lock(&self, input: f32) -> f32 {
        match *self {
            Self::Open => 0.0,
            Self::LimitedSlip { preload, drive_bias, coast_bias } => {
                let bias = if input >= 0.0 { drive_bias } else { coast_bias };
                0.5 * (preload + input.abs() * (bias - 1.0) / (bias + 1.0))
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Engine {
    pub displacement: f32,
    pub torque_curve: &'static [(f32, f32)],
    pub inertia: f32,
    pub idle_rpm: f32,
    pub redline: f32,
    pub radiator: f32,
    pub fuel_litres: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Gearbox {
    pub ratios: [f32; 6],
    /// Magnitude of the reverse ratio.
    pub reverse: f32,
    pub final_drive: f32,
    pub efficiency: f32,
    pub shift_time: f32,
    pub clutch_capacity: f32,
    pub driven_axle: usize,
    pub differential: Differential,
}

impl Gearbox {
    pub fn ratio(&self, gear: i8) -> f32 {
        (match gear {
            -1 => -self.reverse,
            1..=6 => self.ratios[gear as usize - 1],
            _ => 0.0,
        }) * self.final_drive
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct EngineDamage {
    pub no_water: bool,
    pub no_oil: bool,
    pub no_fuel: bool,
    pub no_drive: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FluidLeaks {
    pub coolant: f32,
    pub oil: f32,
    pub fuel: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Powertrain {
    /// Crankshaft speed in rad/s.
    pub speed: f32,
    pub gear: i8,
    pub running: bool,
    pub fuel_litres: f64,
    pub temperature: f32,
    pub oil_temperature: f32,
    pub coolant_litres: f32,
    pub oil_litres: f32,
    pub(crate) leaks: FluidLeaks,
    pub clutch_temperature: f32,
    pub clutch_slip: f32,
    pub clutch_torque: f32,
    pub damage: EngineDamage,
    /// Fraction of throttle retained by traction control.
    pub traction: f32,
    pub seized: bool,
    limiter: bool,
    pending_gear: i8,
    shift_left: f32,
    idle_integral: f32,
    bearing_wear: f32,
}

impl Powertrain {
    pub(super) fn new(engine: &Engine, ambient: f32) -> Self {
        Self {
            speed: engine.idle_rpm * RPM,
            gear: 0,
            running: true,
            fuel_litres: f64::from(engine.fuel_litres),
            temperature: 85.0,
            oil_temperature: 75.0,
            coolant_litres: 7.0,
            oil_litres: 4.5,
            leaks: FluidLeaks::default(),
            clutch_temperature: ambient,
            clutch_slip: 0.0,
            clutch_torque: 0.0,
            damage: EngineDamage::default(),
            traction: 1.0,
            seized: false,
            limiter: false,
            pending_gear: 0,
            shift_left: 0.0,
            idle_integral: 0.0,
            bearing_wear: 0.0,
        }
    }

    pub fn rpm(&self) -> f32 {
        self.speed / RPM
    }

    pub(super) fn select(&mut self, spec: &Gearbox, request: i8, pedal: f32, wheel_speed: f32, dt: f32) {
        let request = request.clamp(-1, 6);
        if request != self.pending_gear {
            let synchronous = (self.speed - wheel_speed * spec.ratio(request)).abs() < 55.0;
            if request == 0 || pedal >= 0.60 || synchronous {
                self.pending_gear = request;
                self.gear = 0;
                self.shift_left = if request == 0 { 0.0 } else { spec.shift_time };
            }
        }
        self.shift_left = (self.shift_left - dt).max(0.0);
        if self.shift_left == 0.0 {
            self.gear = self.pending_gear;
        }
    }

    pub(crate) fn combustion(&mut self, spec: &Engine, controls: &Controls, speed: f32, ambient: f32, dt: f32) {
        let rpm = self.rpm();
        if rpm >= spec.redline || rpm < spec.redline - 150.0 {
            self.limiter = rpm >= spec.redline;
        }
        let fueled = !self.damage.no_fuel && self.fuel_litres > 0.0;
        if self.seized || !fueled {
            self.running = false;
        }
        if controls.starter && fueled && !self.seized && rpm >= 350.0 {
            self.running = true;
        }
        let requested = controls.throttle.clamp(0.0, 1.0) * self.traction;
        // [E] Friction MEP and pumping loss. The measured anchors are net
        // crank torque, so full throttle adds back the friction subtracted here.
        let n = rpm * 0.001;
        let pressure = 1.0e5 * spec.displacement / (4.0 * std::f32::consts::PI);
        let friction = (0.97 + 0.15 * n + 0.05 * n * n) * pressure;
        let brake = friction + 0.75 * pressure;
        let full = lookup(spec.torque_curve, rpm);
        let idle_error = spec.idle_rpm - rpm;
        self.idle_integral = (self.idle_integral + idle_error * 0.10 * dt).clamp(-8.0, 10.0);
        let idle = (brake + 0.075 * idle_error + self.idle_integral).clamp(0.0, brake + 25.0);
        let derate = 1.0 - 0.8 * smoothstep(105.0, 135.0, self.temperature.max(self.oil_temperature - 35.0));
        let gross = if self.running && !self.limiter { (requested * (full + brake)).max(idle) * derate } else { 0.0 };
        let starter = if controls.starter && !self.running && !self.seized { (1.0 - rpm / 480.0).max(0.0) * 125.0 } else { 0.0 };
        let starved = self.damage.no_oil || self.oil_litres < 0.8;
        let drag = if self.seized { brake + 450.0 } else { brake + if starved { 12.0 } else { 0.0 } };
        let power = gross * self.speed;
        self.speed = (self.speed + (gross + starter - drag) * dt / spec.inertia).max(0.0);
        // [E] Gross fuel energy, lumped heat capacity and thermostat opening.
        let fuel_power = power / 0.36;
        self.fuel_litres = (self.fuel_litres - f64::from((fuel_power / 32.0e6 + self.leaks.fuel) * dt)).max(0.0);
        // [E] Orifice flow scales with the square root of pressure. Near boiling, a full
        // system loses about 3.5 L/min through the reference hole. A cold system dribbles.
        if self.leaks.coolant > 0.0 {
            let pressure = (0.015 + 0.985 * smoothstep(55.0, 100.0, self.temperature)) * (self.coolant_litres / 7.0);
            self.coolant_litres = (self.coolant_litres - self.leaks.coolant * pressure.sqrt() * dt).max(0.0);
        }
        self.oil_litres = (self.oil_litres - self.leaks.oil * (self.oil_litres / 4.5).sqrt() * dt).max(0.0);
        let ram_air = 0.18 + 0.82 * (speed / 27.78).max(0.0).sqrt();
        let pump = if self.damage.no_water { 0.0 } else { smoothstep(0.35, 0.82, self.coolant_litres / 7.0) };
        let cooling = 13.0 + pump * (10.0 + spec.radiator * ram_air * smoothstep(83.0, 97.0, self.temperature));
        self.temperature += (0.25 * fuel_power - cooling * (self.temperature - ambient)) * dt / 30_000.0;
        // [E] Oil exchanges heat with the block/cooler and loses heat through the sump.
        let oil_cooler = 480.0 * (spec.radiator / 1550.0).max(1.0);
        let oil_heat = 0.055 * fuel_power - oil_cooler * (self.oil_temperature - self.temperature)
            - (25.0 + 15.0 * ram_air) * (self.oil_temperature - ambient);
        self.oil_temperature += oil_heat * dt / (6500.0 + 1200.0 * self.oil_litres);
        if starved {
            self.bearing_wear += dt * (self.speed * 0.0001 + power * 2.5e-7);
        }
        self.seized |= self.bearing_wear >= 1.0 || self.temperature > 145.0 || self.oil_temperature > 165.0;
    }

    pub(super) fn transmit(&mut self, spec: &Spec, pedal: f32, wheels: &mut [f32; 2], ambient: f32, dt: f32) {
        let engine = &spec.engine;
        let gearbox = &spec.gearbox;
        let inertia = spec.axles[gearbox.driven_axle].wheel_inertia;
        let ratio = if self.damage.no_drive { 0.0 } else { gearbox.ratio(self.gear) };
        let fade = 1.0 - 0.65 * smoothstep(275.0, 430.0, self.clutch_temperature);
        let capacity = gearbox.clutch_capacity * fade * (1.0 - smoothstep(0.10, 0.80, pedal));
        let slip = self.speed - 0.5 * (wheels[0] + wheels[1]) * ratio;
        let mut impulse = 0.0;
        if ratio != 0.0 {
            let efficiency = if slip * ratio * (wheels[0] + wheels[1]) < 0.0 { gearbox.efficiency.recip() } else { gearbox.efficiency };
            let output = ratio * efficiency;
            // A clutch impulse either matches both speeds or spends its torque
            // budget slipping. Reflected wheel inertia prevents lock chatter.
            impulse = clutch_impulse(slip, engine.inertia.recip() + 0.5 * ratio * output / inertia, capacity * dt);
            impulse = impulse.min(self.speed * engine.inertia);
            self.speed -= impulse / engine.inertia;
            let drive = impulse * output;
            let lock = gearbox.differential.lock(drive * ratio.signum() / dt) * dt;
            let transfer = (0.5 * inertia * (wheels[0] - wheels[1])).clamp(-lock, lock);
            wheels[0] += (0.5 * drive - transfer) / inertia;
            wheels[1] += (0.5 * drive + transfer) / inertia;
        }
        self.clutch_torque = impulse / dt;
        self.clutch_slip = if ratio == 0.0 { 0.0 } else { self.speed - 0.5 * (wheels[0] + wheels[1]) * ratio };
        let energy = (impulse * 0.5 * (slip + self.clutch_slip)).max(0.0);
        self.clutch_temperature += (energy - 15.0 * (self.clutch_temperature - ambient) * dt) / 5000.0;
        if self.rpm() < 350.0 || self.seized {
            self.running = false;
        }
    }
}

fn clutch_impulse(slip: f32, inverse_inertia: f32, limit: f32) -> f32 {
    (slip / inverse_inertia).clamp(-limit, limit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drive::ROADSTER;

    #[test]
    fn clutch_locks_slips_and_heats() {
        let spec = &ROADSTER;
        let gearbox = &spec.gearbox;
        let dt = 1.0 / 960.0;
        let mut drive = Powertrain::new(&spec.engine, 20.0);
        drive.gear = 1;
        drive.speed = 400.0;
        let mut wheels = [0.0; 2];
        drive.transmit(spec, 1.0, &mut wheels, 20.0, dt);
        assert_eq!(drive.speed, 400.0);
        assert_eq!(wheels, [0.0; 2]);
        drive.transmit(spec, 0.0, &mut wheels, 20.0, dt);
        assert!((drive.clutch_torque - gearbox.clutch_capacity).abs() < 0.001);
        assert!(drive.clutch_slip > 300.0 && drive.clutch_temperature > 20.01);
        for _ in 0..50 {
            drive.transmit(spec, 0.0, &mut wheels, 20.0, dt);
        }
        assert!(drive.clutch_slip.abs() < 0.001);
        let old = drive.speed;
        drive.damage.no_drive = true;
        drive.transmit(spec, 0.0, &mut [0.0; 2], 20.0, dt);
        assert_eq!(drive.speed, old);
    }

    #[test]
    fn differential_conserves_drive_torque_and_resists_speed_difference() {
        let engine = &ROADSTER.engine;
        let mut open = ROADSTER;
        open.gearbox.differential = Differential::Open;
        let mut powertrain = Powertrain::new(engine, 20.0);
        powertrain.gear = 1;
        powertrain.speed = 500.0;
        let mut lsd = powertrain;
        let mut open_wheels = [30.0, 10.0];
        let mut lsd_wheels = open_wheels;
        powertrain.transmit(&open, 0.0, &mut open_wheels, 20.0, 0.001);
        lsd.transmit(&ROADSTER, 0.0, &mut lsd_wheels, 20.0, 0.001);
        assert!((open_wheels[0] - open_wheels[1] - 20.0).abs() < 1e-5);
        let expected = 2.0 * open_wheels[1] + 20.0;
        assert!((lsd_wheels.iter().sum::<f32>() - expected).abs() < 1e-5);
        assert!(lsd_wheels[0] < open_wheels[0] && lsd_wheels[1] > open_wheels[1]);
    }

    #[test]
    fn stalled_engine_restarts_and_fuel_loss_stops_it() {
        let engine = &ROADSTER.engine;
        let mut state = Powertrain::new(engine, 20.0);
        state.gear = 1;
        let dt = 1.0 / 960.0;
        for _ in 0..960 {
            state.transmit(&ROADSTER, 0.0, &mut [0.0; 2], 20.0, dt);
        }
        assert!(!state.running && state.rpm() < 350.0);
        state.gear = 0;
        let starter = Controls { starter: true, ..Controls::default() };
        for _ in 0..960 {
            state.combustion(engine, &starter, 0.0, 20.0, dt);
        }
        assert!(state.running && state.rpm() > 600.0);
        state.damage.no_fuel = true;
        state.combustion(engine, &starter, 0.0, 20.0, dt);
        assert!(!state.running);
    }
}
