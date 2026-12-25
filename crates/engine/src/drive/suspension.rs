use super::radians;

#[derive(Clone, Copy, Debug)]
pub struct Axle {
    pub track: f32,
    pub unsprung_mass: f32,
    pub wheel_inertia: f32,
    pub spring_rate: f32,
    pub motion_ratio: f32,
    pub bar_rate: f32,
    pub roll_center: f32,
    /// Wheel-level damping slopes (low, high) in N·s/m.
    pub compression: [f32; 2],
    pub rebound: [f32; 2],
    pub bump_gap: f32,
    pub bump_travel: f32,
    pub droop_travel: f32,
    /// Static alignment in radians, gains in radians/metre. Positive toe is in.
    pub toe: f32,
    pub toe_gain: f32,
    pub camber: f32,
    pub camber_gain: f32,
    /// Toe change in radians per newton of tire side force.
    pub compliance: f32,
}

impl Axle {
    pub(super) fn force(&self, travel: f32, other: f32, speed: f32, stiffness: f32, preload: f32) -> f32 {
        let wheel_rate = self.spring_rate * self.motion_ratio.powi(2) * stiffness;
        let slope = if speed < 0.0 { self.rebound } else { self.compression };
        let damping = slope[0] * speed.clamp(-0.1, 0.1) + slope[1] * (speed - speed.clamp(-0.1, 0.1));
        let bump = (travel - self.bump_gap).max(0.0);
        let droop = (-travel - self.droop_travel + 0.018).max(0.0);
        // [E] Progressive stops, with a second stage close to the hard limits.
        let stops = 750_000.0 * (bump * bump - droop * droop)
            + 180_000.0 * ((travel - self.bump_travel + 0.01).max(0.0) - (-travel - self.droop_travel + 0.006).max(0.0));
        preload * stiffness + wheel_rate * travel + damping + stops + 0.5 * self.bar_rate * (travel - other)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Steering {
    pub ratio: f32,
    pub turns: f32,
    pub ackermann: f32,
    pub caster: f32,
    pub kingpin: f32,
    pub trail: f32,
    pub scrub: f32,
}

impl Steering {
    pub fn center_angle(&self, steer: f32) -> f32 {
        radians(180.0) * self.turns / self.ratio * steer.clamp(-1.0, 1.0)
    }

    pub(crate) fn wheel_angles(&self, steer: f32, wheelbase: f32, track: f32) -> [f32; 2] {
        let center = self.center_angle(steer);
        let tan = center.tan();
        let offset = 0.5 * track * self.ackermann / wheelbase * tan;
        [(tan / (1.0 - offset)).atan(), (tan / (1.0 + offset)).atan()]
    }
}

#[cfg(test)]
mod tests {
    use crate::drive::{COUPE, HATCHBACK, ROADSTER};

    #[test]
    fn wheel_hop_and_damper_response() {
        let dt = 1.0 / 960.0;
        for spec in [&HATCHBACK, &ROADSTER, &COUPE] {
            for axle in &spec.axles {
                let mut travel = 0.010;
                let mut speed = 0.0;
                let mut crossings = Vec::new();
                for step in 0..350 {
                    let force = axle.force(travel, 0.0, speed, 1.0, 0.0) + spec.tire.vertical_rate * travel + spec.tire.vertical_damping * speed;
                    speed -= dt * force / axle.unsprung_mass;
                    let next = travel + dt * speed;
                    if travel > 0.0 && next <= 0.0 {
                        crossings.push(step as f32 * dt);
                    }
                    travel = next;
                }
                let hz = 1.0 / (crossings[1] - crossings[0]);
                assert!((10.0..=15.0).contains(&hz), "wheel hop {hz} Hz");
                assert!(travel.abs() < 0.001 && speed.abs() < 0.01);
                let extended = axle.force(0.0, 0.0, -0.52, 1.0, 0.0);
                let compressed = axle.force(0.0, 0.0, 0.52, 1.0, 0.0);
                assert!(-extended > 2.0 * compressed);
                assert!(axle.force(axle.bump_travel, 0.0, 0.0, 1.0, 0.0) > axle.force(axle.bump_gap, 0.0, 0.0, 1.0, 0.0) + 500.0);
            }
            let [inner, outer] = spec.steering.wheel_angles(1.0, spec.wheelbase, spec.axles[0].track);
            assert!(inner > outer && outer > 0.0);
            assert!((outer.tan().recip() - inner.tan().recip() - spec.axles[0].track / spec.wheelbase).abs() < 1.0e-5);
        }
    }
}
