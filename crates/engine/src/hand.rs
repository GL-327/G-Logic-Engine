//! Fingers. A hand is one solid piece to the physics; its fingers are skin on bones of their own that
//! curl round whatever it holds, hang half curled at rest, and go slack when what works them is cut.

use glam::{Mat4, Quat, Vec3};
use glengine_render::Form;

/// A finger as the hand hangs straight: where its knuckle is (template frame, left hand), how long it is
/// and how thick at the knuckle and the tip, m. From the first to the little one.
pub(crate) struct Finger {
    pub(crate) knuckle: Vec3,
    pub(crate) length: f32,
    pub(crate) thick: (f32, f32),
    /// How far its tip leans out along z.
    pub(crate) lean: f32,
}

pub(crate) const FINGERS: [Finger; 4] = [
    Finger { knuckle: Vec3::new(0.2, 0.783, 0.0335), length: 0.07, thick: (0.0086, 0.0066), lean: 0.006 },
    Finger { knuckle: Vec3::new(0.2, 0.781, 0.0115), length: 0.078, thick: (0.0088, 0.0068), lean: 0.002 },
    Finger { knuckle: Vec3::new(0.2, 0.784, -0.0105), length: 0.072, thick: (0.0084, 0.0065), lean: -0.003 },
    Finger { knuckle: Vec3::new(0.2, 0.791, -0.031), length: 0.057, thick: (0.0074, 0.0058), lean: -0.009 },
];
/// The thumb's base, middle joint and tip.
pub(crate) const THUMB: [Vec3; 3] = [Vec3::new(0.196, 0.858, 0.033), Vec3::new(0.19, 0.812, 0.052), Vec3::new(0.184, 0.772, 0.06)];

/// Where each toe leaves the foot (template frame, left foot), its tip, and how thick it is at each, m. From
/// the big one out.
pub(crate) const TOES: [(Vec3, Vec3, (f32, f32)); 5] = [
    (Vec3::new(0.066, 0.02, 0.142), Vec3::new(0.0665, 0.013, 0.184), (0.0125, 0.0108)),
    (Vec3::new(0.0855, 0.019, 0.146), Vec3::new(0.0865, 0.0095, 0.183), (0.0085, 0.0078)),
    (Vec3::new(0.1, 0.018, 0.14), Vec3::new(0.1025, 0.009, 0.174), (0.008, 0.0073)),
    (Vec3::new(0.1135, 0.0165, 0.13), Vec3::new(0.1175, 0.0085, 0.161), (0.0078, 0.007)),
    (Vec3::new(0.1255, 0.015, 0.116), Vec3::new(0.131, 0.008, 0.145), (0.0075, 0.0066)),
];

/// Which bone of a hand's fingers, from 1, or of a foot's toes (odd numbers, so two to each as a finger has), a
/// point of `segment` is on; 0 for the palm, the sole and everywhere else.
pub(crate) fn digit(segment: usize, p: Vec3) -> u8 {
    let q = Vec3::new(p.x.abs(), p.y, p.z);
    match segment {
        9 | 15 => hangs_from(p).map_or(0, |grip| {
            let on = grip.bones[(grip.weight > 0.5) as usize];
            if on == HAND { 0 } else { on % EACH as u8 + 1 }
        }),
        6 | 12 => (0..5)
            .map(|t| (t, Form::capsule(TOES[t].0, TOES[t].1, 0.0).distance(q)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|&(t, _)| (q - TOES[t].0).dot(TOES[t].1 - TOES[t].0) > 0.0)
            .map_or(0, |(t, _)| t as u8 * 2 + 1),
        _ => 0,
    }
}

impl Finger {
    pub(crate) fn tip(&self) -> Vec3 {
        self.knuckle + Vec3::new(0.0, -self.length, self.lean)
    }

    /// The joint halfway along.
    pub(crate) fn middle(&self) -> Vec3 {
        self.knuckle.lerp(self.tip(), 0.47)
    }
}

/// Bones for each hand: two to a finger, two for the thumb.
pub(crate) const EACH: usize = 10;
pub(crate) const BONES: usize = EACH * 2;
/// Stands for the hand itself in `Grip::bones`.
pub(crate) const HAND: u8 = u8::MAX;

/// A point of the hand finger bone `bone` is sure to be on (template frame).
pub(crate) fn root(bone: usize) -> Vec3 {
    let (hand, k) = (bone / EACH, bone % EACH);
    let at = if k < 8 {
        let finger = &FINGERS[k / 2];
        if k % 2 == 0 { finger.knuckle.lerp(finger.middle(), 0.5) } else { finger.middle().lerp(finger.tip(), 0.5) }
    } else if k % 2 == 0 {
        THUMB[0].lerp(THUMB[1], 0.5)
    } else {
        THUMB[1].lerp(THUMB[2], 0.5)
    };
    if hand == 0 { at } else { at * Vec3::new(-1.0, 1.0, 1.0) }
}

/// Which finger bones a point of skin goes with, and how much with the second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Grip {
    pub(crate) bones: [u8; 2],
    pub(crate) weight: f32,
}

/// The finger bones the skin of a hand at `p` hangs from, if it's on a finger.
pub(crate) fn hangs_from(p: Vec3) -> Option<Grip> {
    /// How far either side of a joint the skin bends with both bones.
    const BEND: f32 = 0.008;
    let left = p.x > 0.0;
    let first = if left { 0 } else { EACH as u8 };
    let q = Vec3::new(p.x.abs(), p.y, p.z);
    let along = |a: Vec3, b: Vec3| {
        let way = b - a;
        let t = ((q - a).dot(way) / way.length_squared()).clamp(0.0, 1.0);
        (q.distance(a + way * t), (q - a).dot(way) / way.length())
    };
    let thumb = along(THUMB[0], THUMB[2]);
    let (k, finger) = FINGERS.iter().map(|f| along(f.knuckle, f.tip())).enumerate().min_by(|a, b| a.1 .0.total_cmp(&b.1 .0))?;
    // the bones down it, the distance along it, and where its joints are
    let (bones, at, joints) = if thumb.0 < finger.0 && q.z > 0.036 {
        ([8, 9], thumb.1, [0.006, THUMB[0].distance(THUMB[1])])
    } else {
        ([k as u8 * 2, k as u8 * 2 + 1], finger.1, [0.0, FINGERS[k].length * 0.47])
    };
    let past = |joint: f32| ((at - joint) / BEND * 0.5 + 0.5).clamp(0.0, 1.0);
    let bones = bones.map(|b| first + b);
    match (past(joints[0]), past(joints[1])) {
        (0.0, _) => None,
        (one, 0.0) => Some(Grip { bones: [HAND, bones[0]], weight: one }),
        (_, two) => Some(Grip { bones, weight: two }),
    }
}

/// How closed each hand is, 0 flat to 1 a fist, and what it's on its way to.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hands {
    closed: [f32; 2],
    /// For each finger, the left hand's first, how closed the hand was when its first and second bones came off,
    /// which is how they stay.
    off: [[[Option<f32>; 2]; 5]; 2],
}

impl Hands {
    pub(crate) fn new() -> Hands {
        Hands { closed: [0.22; 2], off: [[[None; 2]; 5]; 2] }
    }

    /// `to` is how closed each is to be. It takes a tenth of a second or so to shut a hand.
    pub(crate) fn step(&mut self, to: [f32; 2], dt: f32) {
        for (closed, to) in self.closed.iter_mut().zip(to) {
            *closed += (to - *closed) * (1.0 - (-dt / 0.06).exp());
        }
    }

    /// `finger` (0 to 4, the thumb last) of a hand comes off at its first bone or its second. Returns how it's
    /// turned from the hand, for whatever it's on now.
    pub(crate) fn lose(&mut self, hand: usize, finger: usize, bone: usize) -> Mat4 {
        let turn = self.turns()[hand * EACH + finger * 2 + bone];
        self.off[hand][finger][bone].get_or_insert(self.closed[hand]);
        turn
    }

    /// Each bone's turn in the template's frame, the left hand's first. One that's come off is turned by its own
    /// body.
    pub(crate) fn turns(&self) -> [Mat4; BONES] {
        let mut turns = self.bent();
        for (hand, off) in self.off.iter().enumerate() {
            for (finger, off) in off.iter().enumerate() {
                let first = hand * EACH + finger * 2;
                if let Some(closed) = off[0] {
                    let still = Hands { closed: [closed; 2], ..Hands::new() }.bent();
                    turns[first + 1] = still[first].inverse() * still[first + 1];
                    turns[first] = Mat4::IDENTITY;
                }
                if off[1].is_some() {
                    turns[first + 1] = Mat4::IDENTITY;
                }
            }
        }
        turns
    }

    fn bent(&self) -> [Mat4; BONES] {
        let mut turns = [Mat4::IDENTITY; BONES];
        for (hand, side) in [1.0f32, -1.0].into_iter().enumerate() {
            let closed = self.closed[hand];
            let place = |p: Vec3| Vec3::new(p.x * side, p.y, p.z);
            let about = |p: Vec3, turn: Quat| Mat4::from_translation(place(p)) * Mat4::from_quat(turn) * Mat4::from_translation(-place(p));
            // towards the palm, which faces the thigh
            let curl = |angle: f32| Quat::from_rotation_z(-side * angle);
            for (k, finger) in FINGERS.iter().enumerate() {
                // the little finger always closes further than the first
                let shut = (closed * (1.0 + 0.08 * k as f32)).min(1.08);
                let first = about(finger.knuckle, curl(1.25 * shut));
                turns[hand * EACH + k * 2] = first;
                turns[hand * EACH + k * 2 + 1] = first * about(finger.middle(), curl(1.75 * shut));
            }
            // the thumb comes across and over the fingers
            let across = Quat::from_rotation_y(-side * 0.75 * closed) * curl(0.55 * closed);
            let first = about(THUMB[0], across);
            turns[hand * EACH + 8] = first;
            turns[hand * EACH + 9] = first * about(THUMB[1], curl(0.8 * closed));
        }
        turns
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fist_brings_the_fingertips_back_to_the_palm() {
        let mut hands = Hands::new();
        for _ in 0..60 {
            hands.step([1.0, 0.0], 1.0 / 60.0);
        }
        let turns = hands.turns();
        for (k, finger) in FINGERS.iter().enumerate() {
            let tip = turns[k * 2 + 1].transform_point3(finger.tip());
            assert!(tip.x < 0.19 && tip.y > 0.755, "finger {k}'s tip is at {tip}");
            let straight = turns[EACH + k * 2 + 1].transform_point3(finger.tip() * Vec3::new(-1.0, 1.0, 1.0));
            assert!((straight.y - finger.tip().y).abs() < 1e-3);
        }
    }

    #[test]
    fn skin_goes_with_its_own_finger() {
        let finger = &FINGERS[2];
        assert_eq!(hangs_from(finger.tip()).unwrap().bones, [4, 5]);
        let near = hangs_from(finger.knuckle - Vec3::Y * 0.012).unwrap();
        assert!(near.bones[1] == 4 && near.weight == 1.0, "{near:?}");
        assert_eq!(hangs_from(Vec3::new(0.2, 0.83, 0.0)), None);
        assert_eq!(hangs_from(THUMB[2] * Vec3::new(-1.0, 1.0, 1.0)).unwrap().bones, [18, 19]);
    }
}
