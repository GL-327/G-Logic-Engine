//! What tells one face from another, and the creases and hollows everyone's has that a blend of round shapes hasn't.

use crate::face::EYE;
use glam::Vec3;
use glengine_physics::Rng;

pub(crate) fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How someone's face differs from the one everybody's is made from, m. The spreads are about those of grown men's
/// faces: 7 mm over the width of the jaw, 6 over the cheekbones, 4 in the length of the nose, 3 in its width.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Likeness {
    skull: f32,
    forehead: f32,
    brow: f32,
    cheekbones: f32,
    cheeks: f32,
    jaw: f32,
    /// Down and forward.
    chin: (f32, f32),
    /// Down and forward.
    nose: (f32, f32),
    hump: f32,
    bridge: f32,
    nostrils: f32,
    lips: f32,
    mouth: f32,
    /// How deep the lines of it are, 1 for most.
    lines: f32,
    /// How far the two sides are from matching.
    lopsided: f32,
}

impl Likeness {
    pub(crate) fn new(rng: &mut Rng) -> Likeness {
        // two throws added up come out near the middle more often than not, as faces do
        let mut about = |spread: f32| (rng.range(-1.0, 1.0) + rng.range(-1.0, 1.0)) * spread;
        Likeness {
            skull: about(0.0025),
            forehead: about(0.0035),
            brow: about(0.0018),
            cheekbones: about(0.003),
            cheeks: about(0.0036),
            jaw: about(0.0045),
            chin: (about(0.0036), about(0.003)),
            nose: (about(0.0028), about(0.0025)),
            hump: about(0.0017),
            bridge: about(0.0012),
            nostrils: about(0.0018),
            lips: about(0.0011),
            mouth: about(0.0022),
            lines: 1.0 + about(0.45),
            lopsided: about(0.0005),
        }
    }

    /// The face everybody's is made from.
    pub(crate) fn plain() -> Likeness {
        Likeness {
            skull: 0.0,
            forehead: 0.0,
            brow: 0.0,
            cheekbones: 0.0,
            cheeks: 0.0,
            jaw: 0.0,
            chin: (0.0, 0.0),
            nose: (0.0, 0.0),
            hump: 0.0,
            bridge: 0.0,
            nostrils: 0.0,
            lips: 0.0,
            mouth: 0.0,
            lines: 1.0,
            lopsided: 0.0,
        }
    }

    /// Makes the lines of it `by` times as deep.
    pub(crate) fn deepen(&mut self, by: f32) {
        self.lines *= by;
    }

    /// How far the skin of the head at `p` is from where the forms under it put it: the hollows and creases a blend of
    /// round shapes can't have, and what's this person's own.
    pub(crate) fn moves(&self, p: Vec3) -> Vec3 {
        if p.y < 1.49 {
            return Vec3::ZERO;
        }
        let side = p.x.signum();
        let q = Vec3::new(p.x.abs(), p.y, p.z);
        let mut by = Vec3::ZERO;
        // round a point, or along a line, falling off over `wide`
        let mut round = |at: (f32, f32, f32), wide: (f32, f32, f32), way: (f32, f32, f32)| {
            let off = (q - Vec3::from(at)) / Vec3::from(wide);
            by += Vec3::from(way) * (-off.length_squared()).exp();
        };
        if q.z > 0.03 {
            // nostrils, and the crease round their wings
            round((0.0062, 1.5975, 0.1), (0.0027, 0.003, 0.0046), (0.0, 0.0065, -0.0015));
            round((0.0185, 1.604, 0.0905), (0.003, 0.0062, 0.006), (-0.0006, 0.0, -0.0016));
            round((0.0125, 1.6105, 0.0995), (0.0034, 0.0032, 0.006), (-0.0009, 0.0, -0.0009));
            // the groove under the nose and the ridges either side of it, then the hollow over the chin
            round((0.0, 1.586, 0.092), (0.0028, 0.0075, 0.02), (0.0, 0.0, -0.0011));
            round((0.0044, 1.584, 0.092), (0.0018, 0.0075, 0.02), (0.0, 0.0, 0.0005));
            round((0.0, 1.554, 0.085), (0.016, 0.0042, 0.02), (0.0, 0.0, -0.0015));
            // the lips turn in where they meet
            let seam = (q.y - 1.5704 + 1.1 * q.x * q.x - 0.0006 * (q.x * 260.0).cos() * smoothstep(0.02, 0.01, q.x)) / 0.0011;
            round((0.0, 1.5704, 0.09), (0.04, 0.02, 0.02), (0.0, 0.0, -0.0022 * (-seam * seam).exp() * smoothstep(0.0255, 0.018, q.x)));
            let l = 0.001 * self.lines;
            let mut line = |a: (f32, f32, f32), b: (f32, f32, f32), wide: f32, way: (f32, f32, f32)| {
                let (a, b) = (Vec3::from(a), Vec3::from(b));
                let t = ((q - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                round((a + (b - a) * t).into(), (wide, wide, wide), way);
            };
            // from the nose round the mouth, its corners, the fold over the lid, and where the cheek starts under the eye
            line((0.0195, 1.602, 0.087), (0.0315, 1.573, 0.07), 0.0042, (-0.3 * l, 0.0, -1.2 * l));
            line((0.0245, 1.571, 0.0765), (0.027, 1.566, 0.072), 0.0032, (-0.3 * l, 0.0, -0.7 * l));
            line((0.022, 1.6484, 0.074), (0.037, 1.65, 0.073), 0.0021, (0.0, 0.0, -0.8 * l));
            line((0.0195, 1.632, 0.074), (0.031, 1.6265, 0.073), 0.004, (0.0, 0.0, -0.8 * l));
        }
        // this person's own, which leaves the rims of the eyes where the lids are
        let mut own = Vec3::ZERO;
        let mut round = |at: (f32, f32, f32), wide: (f32, f32, f32), way: (f32, f32, f32)| {
            let off = (q - Vec3::from(at)) / Vec3::from(wide);
            own += Vec3::from(way) * (-off.length_squared()).exp();
        };
        let lean = self.lopsided * side;
        round((0.075, 1.685, -0.03), (0.05, 0.06, 0.07), (self.skull, 0.0, 0.0));
        round((0.0, 1.71, 0.07), (0.06, 0.035, 0.04), (0.0, 0.0, self.forehead));
        round((0.024, 1.664, 0.075), (0.02, 0.009, 0.02), (0.0, -0.4 * self.brow + lean, self.brow));
        round((0.066, 1.621, 0.02), (0.022, 0.016, 0.04), (self.cheekbones, 0.0, 0.3 * self.cheekbones));
        round((0.045, 1.592, 0.045), (0.018, 0.018, 0.026), (self.cheeks, 0.0, 0.7 * self.cheeks));
        round((0.054, 1.568, 0.0), (0.024, 0.026, 0.045), (self.jaw + lean, -0.4 * self.jaw, 0.0));
        round((0.0, 1.534, 0.075), (0.028, 0.019, 0.03), (0.0, -self.chin.0, self.chin.1));
        round((0.0, 1.606, 0.108), (0.017, 0.013, 0.022), (lean, -self.nose.0, self.nose.1));
        round((0.0, 1.63, 0.092), (0.009, 0.01, 0.015), (0.0, 0.0, self.hump));
        round((0.007, 1.634, 0.086), (0.006, 0.016, 0.01), (self.bridge, 0.0, 0.0));
        round((0.0165, 1.603, 0.094), (0.0055, 0.008, 0.012), (self.nostrils, 0.0, 0.0));
        round((0.0, 1.577, 0.094), (0.016, 0.004, 0.01), (0.0, 0.5 * self.lips, self.lips));
        round((0.0, 1.5635, 0.092), (0.016, 0.0045, 0.01), (0.0, -0.4 * self.lips, self.lips));
        round((0.0235, 1.5705, 0.0785), (0.009, 0.009, 0.015), (self.mouth, lean, -0.3 * self.mouth));
        let eye = q.distance(EYE + Vec3::new(0.0, 0.0, 0.006));
        by += own * smoothstep(0.013, 0.026, eye);
        Vec3::new(by.x * side, by.y, by.z)
    }
}
