use super::{lookup, smoothstep};

#[derive(Clone, Copy, Debug)]
pub struct Disc {
    pub diameter: f32,
    pub effective_radius: f32,
    pub piston_area: f32,
    pub mass: f32,
    pub cooling_area: f32,
    pub vented: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct BrakeSpec {
    pub discs: [Disc; 2],
    pub line_pressure: f32,
    pub rear_knee: f32,
    pub rear_slope: f32,
    pub handbrake_torque: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Brake {
    pub temperature: f32,
    /// ABS pressure as a fraction of the pedal's requested pressure.
    pub abs_pressure: f32,
    pub(super) abs_load: Option<f32>,
}

impl Brake {
    pub(super) fn new(ambient: f32) -> Self {
        Self { temperature: ambient, abs_pressure: 1.0, abs_load: None }
    }

    pub(super) fn torque(&mut self, spec: &BrakeSpec, request: Request, dt: f32) -> f32 {
        let Request { axle, pedal, handbrake, abs_limit } = request;
        let disc = &spec.discs[axle];
        let parking = if axle == 1 { handbrake * spec.handbrake_torque } else { 0.0 };
        if pedal == 0.0 {
            self.abs_pressure = 1.0;
            return parking;
        }
        let mut pressure = spec.line_pressure * pedal;
        if axle == 1 {
            pressure -= (pressure - spec.rear_knee).max(0.0) * (1.0 - spec.rear_slope);
        }
        let pad = lookup(&[(20.0, 0.35), (150.0, 0.42), (300.0, 0.42), (400.0, 0.36), (500.0, 0.25), (600.0, 0.15)], self.temperature);
        // [E] Lumped fluid fade after the caliper has absorbed enough heat.
        let fluid = 1.0 - 0.55 * smoothstep(430.0, 650.0, self.temperature);
        let requested = 2.0 * pad * pressure * fluid * disc.piston_area * disc.effective_radius;
        // Dump pressure before the wheel crosses the slip target, then
        // limit reapplication. The parking brake bypasses the hydraulics.
        self.abs_pressure = abs_limit.map_or(1.0, |limit| (limit / requested).min(self.abs_pressure + 45.0 * dt).min(1.0));
        requested * self.abs_pressure + parking
    }

    pub(super) fn heat(&mut self, disc: &Disc, power: f32, speed: f32, ambient: f32, dt: f32) {
        let hot = self.temperature + 273.15;
        let air = ambient + 273.15;
        let radiator = 0.75 * 5.6703744e-8 * (hot * hot + air * air) * (hot + air);
        let h = 15.0 + if disc.vented { 4.8 } else { 2.6 } * speed.sqrt();
        let cool = (h + radiator) * disc.cooling_area * (self.temperature - ambient);
        self.temperature += (0.92 * power - cool) * dt / (disc.mass * 470.0);
    }
}

pub(super) struct Request {
    pub axle: usize,
    pub pedal: f32,
    pub handbrake: f32,
    pub abs_limit: Option<f32>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drive::ROADSTER;

    #[test]
    fn disc_heating_cooling_and_fade() {
        let spec = &ROADSTER.brakes;
        let mut brake = Brake::new(20.0);
        brake.heat(&spec.discs[0], 152_000.0, 0.0, 20.0, 1.0);
        assert!((brake.temperature - 74.1).abs() < 0.2);
        let before = brake.temperature;
        brake.heat(&spec.discs[0], 0.0, 30.0, 20.0, 10.0);
        assert!(brake.temperature < before && brake.temperature > 20.0);
        let request = || Request { axle: 0, pedal: 1.0, handbrake: 0.0, abs_limit: None };
        let warm = brake.torque(spec, request(), 0.001);
        brake.temperature = 540.0;
        assert!(brake.torque(spec, request(), 0.001) < warm * 0.55);
    }
}
