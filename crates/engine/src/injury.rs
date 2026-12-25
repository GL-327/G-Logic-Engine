//! What's been done to a person, part by part, and what it takes away from them. The functional
//! losses follow clinical findings (see RESEARCH.md): a cut sciatic nerve leaves the knee unable to
//! bend and the foot dropped, a cut cord stops everything below it, a broken femur can't take
//! weight, and so on.

use crate::anatomy::Role;
use crate::gore::Bleed;
use crate::human::{Human, ANKLE, ELBOW, HIP, KNEE, LEFT, NECK, RIGHT, SHOULDER, WRIST};
use crate::vitals::BloodSpace;
use glengine_physics::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Harm {
    /// By a blade.
    Cut,
    /// By a bullet's path, or the cavity torn open round it.
    Shot,
    /// Snapped by a blow.
    Broken,
    /// Smashed to pieces with the rest of where it was.
    Crushed,
    /// A joint out of place, its ligaments torn, still held on by everything else.
    Dislocated,
    /// A limb pulled right off at a joint.
    TornApart,
    /// The brain shaken hard enough to knock them out.
    Concussed,
    /// Bruised by a blow that broke nothing.
    Bruised,
    /// Torn by a blast wave.
    Blasted,
    /// Burst or torn inside by a blow that didn't break the skin.
    Ruptured,
    /// Burnt by flames.
    Burned,
}

impl Harm {
    pub fn describe(self) -> &'static str {
        match self {
            Harm::Cut => "cut",
            Harm::Shot => "shot through",
            Harm::Broken => "broken",
            Harm::Crushed => "crushed",
            Harm::Dislocated => "dislocated",
            Harm::TornApart => "torn apart",
            Harm::Concussed => "concussed",
            Harm::Bruised => "bruised",
            Harm::Blasted => "blast-injured",
            Harm::Ruptured => "ruptured",
            Harm::Burned => "burned",
        }
    }
}

/// A muscle group, and the joints it works with how much of each way it gives.
type Group = (&'static str, Vec<(usize, [f32; 2])>);

/// One thing done to one structure (see `structures`).
#[derive(Clone, Copy, Debug)]
pub struct Injury {
    pub structure: usize,
    pub harm: Harm,
    /// Game time it happened at, seconds.
    pub time: f32,
}

/// How long a concussion, or a broken skull, keeps someone out, seconds. Most concussions that knock
/// people out do so for seconds to a few minutes.
const CONCUSSED_FOR: f32 = 30.0;
const SKULL_BROKEN_FOR: f32 = 180.0;

fn side_of(side: f32) -> usize {
    if side > 0.0 { LEFT } else { RIGHT }
}

impl Human {
    /// Every named part of them (see `Human::injuries`).
    pub fn structures(&self) -> &[crate::anatomy::Structure] {
        &self.flesh.template.insides.structures
    }

    /// The part called `name` (see `Template::structure_named`).
    pub(crate) fn structure_named(&self, name: &str) -> usize {
        self.flesh.template.structure_named(name)
    }

    /// The skin of `segment`.
    pub(crate) fn skin_of(&self, segment: usize) -> usize {
        self.flesh.template.skin_of(segment)
    }

    /// Records harm to `structure` and takes away what it did. The same harm to the same structure
    /// twice is only taken once.
    pub(crate) fn injure(&mut self, structure: usize, harm: Harm, time: f32) {
        if self.injuries.iter().any(|i| i.structure == structure && i.harm == harm) {
            return;
        }
        self.injuries.push(Injury { structure, harm, time });
        let template = self.flesh.template.clone();
        let part = &template.insides.structures[structure];
        let role = part.role;
        if !matches!(harm, Harm::Bruised | Harm::Concussed) {
            // a hurt nose runs a few mL a minute, a mouth more, and a throat opened lets blood down into the lungs
            match part.name.as_str() {
                "nose" | "sinuses" => self.airway.nose = self.airway.nose.max(0.15),
                "mouth" | "tongue" | "jaw" | "upper jaw" => self.airway.mouth = self.airway.mouth.max(0.3),
                "throat" | "larynx" | "epiglottis" | "trachea" => self.airway.windpipe += 1.0,
                _ => {}
            }
        }
        match role {
            Role::None => {}
            // a concussion puts them out for a while; a brain wound for good
            Role::Brain if harm == Harm::Concussed => self.vitals.knock_out(CONCUSSED_FOR / self.hardy.powi(3)),
            Role::Brain => self.vitals.knock_out(f32::INFINITY),
            Role::Brainstem => self.vitals.die("brainstem destroyed"),
            Role::Heart => self.vitals.stop_heart("heart destroyed"),
            Role::GreatVessel => self.vitals.circulation_failed = true,
            // crushed shut, no air gets by; cut or shot open, it still goes in below the hole, with blood
            Role::Windpipe if matches!(harm, Harm::Crushed | Harm::TornApart) => self.vitals.breathing = 0.0,
            Role::Windpipe => self.vitals.breathing *= 0.6,
            // a punctured lung collapses and stops taking in air, and bleeds into its airways
            Role::Lung(_) => {
                self.vitals.breathing *= 0.5;
                self.airway.windpipe += 0.5;
            }
            Role::Cord(level) => self.paralyse(level),
            // the hamstrings and everything below the knee
            Role::Sciatic(s) => {
                self.weaken(side_of(s) + KNEE, [1.0, 0.0]);
                self.weaken(side_of(s) + ANKLE, [0.0, 0.0]);
            }
            Role::Femoral(s) | Role::Quadriceps(s) => self.weaken(side_of(s) + KNEE, [0.0, 1.0]),
            // foot drop: the toes can't be lifted
            Role::Peroneal(s) => self.weaken(side_of(s) + ANKLE, [0.0, 1.0]),
            // no push-off
            Role::Tibial(s) | Role::Achilles(s) => self.weaken(side_of(s) + ANKLE, [1.0, 0.0]),
            // wrist drop, and a hand that can't be held steady to grip
            Role::Radial(s) => {
                self.weaken(side_of(s) + WRIST, [0.2; 2]);
                self.grip[(s < 0.0) as usize] *= 0.5;
            }
            Role::Median(s) | Role::Ulnar(s) => self.grip[(s < 0.0) as usize] *= 0.3,
            // the deltoid does most of lifting the arm out to the side
            Role::Axillary(s) => self.weaken(side_of(s) + SHOULDER, [0.3; 2]),
            Role::Skull => {
                self.vitals.knock_out(SKULL_BROKEN_FOR);
                // the artery in the skull's lining tears with it and fills the space over minutes: awake
                // a while (the lucid interval), then out. Estimate: 0.1 mL/s, out at 90 mL after a quarter hour,
                // and about one broken skull in five tearing it.
                let torn = Rng::new(u64::from(time.to_bits()) << 16 ^ self.injuries.len() as u64).f32() < 0.2;
                if matches!(harm, Harm::Broken | Harm::Shot) && torn {
                    self.vitals.add_wound_to_space(Bleed { rate: 0.0, speed: 0.0, pulsing: true, duration: 3600.0, flow: 0.1, tone: 1.0 }, BloodSpace::Epidural);
                }
            }
            // three or more ribs broken make a flail segment that moves the wrong way as they
            // breathe; the model doesn't tell one break in a rib from two
            Role::Rib => {
                let ribs = self.injuries.iter().filter(|i| template.insides.structures[i.structure].role == Role::Rib).count();
                if ribs == 3 {
                    self.vitals.breathing *= 0.5;
                }
            }
            Role::Pelvis => {
                self.legs = [false; 2];
                self.weaken(LEFT + HIP, [0.1; 2]);
                self.weaken(RIGHT + HIP, [0.1; 2]);
            }
            Role::Femur(s) | Role::Tibia(s) => {
                self.legs[(s < 0.0) as usize] = false;
                for joint in [HIP, KNEE, ANKLE] {
                    self.weaken(side_of(s) + joint, [0.1; 2]);
                }
            }
            // can't lift or hold anything with it
            Role::Humerus(s) => {
                self.weaken(side_of(s) + SHOULDER, [0.1; 2]);
                self.weaken(side_of(s) + ELBOW, [0.1; 2]);
                self.grip[(s < 0.0) as usize] = 0.0;
            }
            Role::Forearm(s) => {
                self.weaken(side_of(s) + ELBOW, [0.3; 2]);
                self.weaken(side_of(s) + WRIST, [0.1; 2]);
                self.grip[(s < 0.0) as usize] = 0.0;
            }
            Role::Hand(s) => self.grip[(s < 0.0) as usize] *= 0.2,
            // each finger's a share of the grip, and most of what's left once one's gone is pain
            Role::Finger(s) => self.grip[(s < 0.0) as usize] *= 0.7,
        }
    }

    fn weaken(&mut self, joint: usize, left: [f32; 2]) {
        for (have, keep) in self.muscles[joint].iter_mut().zip(left) {
            *have *= keep;
        }
    }

    /// The cord cut at `level` (see `Role::Cord`): nothing below it works. The diaphragm's nerve
    /// leaves at C3 to C5, so cut above C4 they stop breathing; the arms' nerves leave from C5 to T1,
    /// the trunk's along the chest, the legs' from L1 down.
    fn paralyse(&mut self, level: u8) {
        let lost = |below: u8| if level <= below { 0.0 } else { 1.0 };
        if level <= 4 {
            self.vitals.breathing = 0.0;
        }
        for side in [LEFT, RIGHT] {
            self.weaken(side + SHOULDER, [if level == 5 { 0.5 } else { lost(4) }; 2]);
            // biceps C5 and C6, triceps C7
            self.weaken(side + ELBOW, [lost(7), lost(5)]);
            self.weaken(side + WRIST, [lost(6); 2]);
            for joint in [HIP, KNEE, ANKLE] {
                self.weaken(side + joint, [0.0; 2]);
            }
        }
        if level <= 7 {
            self.grip = [0.0; 2];
        }
        let trunk = if level <= 13 { 0.2 } else { 0.5 };
        for joint in 1..LEFT {
            self.weaken(joint, [trunk; 2]);
        }
        self.weaken(NECK, [if level <= 4 { 0.3 } else { 1.0 }; 2]);
        self.legs = [false; 2];
    }

    /// Muscle cut or torn through across `segment`, as shares of what's in front of and behind its
    /// bone: the muscle groups there are hurt with `harm` and the joints they work lose that much.
    pub(crate) fn damage_muscle(&mut self, segment: usize, front: f32, back: f32, harm: Harm, time: f32) {
        let side = if (4..10).contains(&segment) { 1.0 } else { -1.0 };
        let limb = side_of(side);
        // each group, the joints it works, and how much of each way it gives
        let (ahead, behind): (Group, Group) = match segment {
            0 => (("abdominal muscles", vec![(2, [1.0; 2])]), ("buttocks", vec![(LEFT + HIP, [1.0; 2]), (RIGHT + HIP, [1.0; 2])])),
            1 => (("abdominal muscles", vec![(1, [1.0; 2]), (2, [1.0; 2])]), ("back muscles", vec![(1, [1.0; 2]), (2, [1.0; 2])])),
            2 => (("chest muscles", vec![(LEFT + SHOULDER, [1.0; 2]), (RIGHT + SHOULDER, [1.0; 2])]), ("back muscles", vec![(1, [1.0; 2])])),
            3 => (("neck muscles", vec![(NECK, [1.0; 2])]), ("neck muscles", vec![(NECK, [1.0; 2])])),
            _ => match (segment - 4) % 6 {
                0 => (("quadriceps", vec![(limb + KNEE, [1.0, 0.0])]), ("hamstrings", vec![(limb + KNEE, [0.0, 1.0]), (limb + HIP, [0.5; 2])])),
                1 => (("shin muscles", vec![(limb + ANKLE, [1.0, 0.0])]), ("calf muscles", vec![(limb + ANKLE, [0.0, 1.0])])),
                2 => (("foot muscles", vec![(limb + ANKLE, [0.2; 2])]), ("foot muscles", vec![(limb + ANKLE, [0.2; 2])])),
                3 => (("biceps", vec![(limb + ELBOW, [0.0, 1.0])]), ("triceps", vec![(limb + ELBOW, [1.0, 0.0])])),
                4 => (("forearm flexors", vec![(limb + WRIST, [1.0; 2])]), ("forearm extensors", vec![(limb + WRIST, [1.0; 2])])),
                _ => (("hand muscles", vec![]), ("hand muscles", vec![])),
            },
        };
        for ((name, works), share) in [(ahead, front), (behind, back)] {
            if share < 0.1 {
                continue;
            }
            let named = if segment < 4 { name.to_string() } else { format!("{} {name}", if side > 0.0 { "left" } else { "right" }) };
            self.injure(self.structure_named(&named), harm, time);
            for (joint, way) in works {
                self.weaken(joint, way.map(|w| 1.0 - w * share));
            }
            // the forearm's and hand's muscles are what grip
            if segment >= 4 && matches!((segment - 4) % 6, 4 | 5) {
                self.grip[(side < 0.0) as usize] *= 1.0 - share;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hurt(human: &mut Human, name: &str, harm: Harm) {
        human.injure(human.structure_named(name), harm, 1.0);
    }

    #[test]
    fn a_cut_sciatic_nerve_drops_the_foot_and_stops_the_knee_bending() {
        let mut human = Human::unhurt();
        hurt(&mut human, "left sciatic nerve", Harm::Cut);
        assert_eq!(human.muscles[LEFT + KNEE], [1.0, 0.0]);
        assert_eq!(human.muscles[LEFT + ANKLE], [0.0, 0.0]);
        assert_eq!(human.muscles[RIGHT + KNEE], [1.0, 1.0]);
        assert!(human.vitals.conscious && human.legs == [true; 2]);
    }

    #[test]
    fn a_cord_cut_high_in_the_neck_stops_breathing_and_everything_below() {
        let mut human = Human::unhurt();
        hurt(&mut human, "spinal cord at C3", Harm::Cut);
        assert_eq!(human.vitals.breathing, 0.0);
        assert_eq!(human.legs, [false; 2]);
        for joint in [HIP, KNEE, ANKLE, SHOULDER, ELBOW, WRIST] {
            assert_eq!(human.muscles[RIGHT + joint], [0.0; 2], "joint {joint} still works");
        }

        let mut lower = Human::unhurt();
        hurt(&mut lower, "spinal cord at T10", Harm::Cut);
        assert_eq!(lower.vitals.breathing, 1.0);
        assert_eq!(lower.muscles[LEFT + KNEE], [0.0; 2]);
        assert_eq!(lower.muscles[LEFT + ELBOW], [1.0; 2]);
        assert_eq!(lower.grip, [1.0; 2]);
    }

    #[test]
    fn broken_bones_are_remembered_and_take_what_they_carried() {
        let mut human = Human::unhurt();
        hurt(&mut human, "right femur", Harm::Broken);
        hurt(&mut human, "left humerus", Harm::Broken);
        assert_eq!(human.legs, [true, false]);
        assert_eq!(human.grip, [0.0, 1.0]);
        assert!(human.is_hurt("right femur") && !human.is_hurt("left femur"));
        assert_eq!(human.injury_report(), ["right femur broken at 1.0 s", "left humerus broken at 1.0 s"]);
        // the same again changes nothing
        hurt(&mut human, "right femur", Harm::Broken);
        assert_eq!(human.injuries.len(), 2);
    }

    #[test]
    fn three_broken_ribs_make_a_flail_chest() {
        let mut human = Human::unhurt();
        for rib in ["left rib 4", "left rib 5"] {
            hurt(&mut human, rib, Harm::Broken);
        }
        assert_eq!(human.vitals.breathing, 1.0);
        hurt(&mut human, "left rib 6", Harm::Broken);
        hurt(&mut human, "left rib 7", Harm::Broken);
        assert_eq!(human.vitals.breathing, 0.5);
    }

    #[test]
    fn the_heart_brainstem_and_great_vessels_end_things() {
        let mut heart = Human::unhurt();
        hurt(&mut heart, "heart", Harm::Cut);
        assert!(!heart.vitals.heart_beating && heart.vitals.alive);
        let mut brainstem = Human::unhurt();
        hurt(&mut brainstem, "brainstem", Harm::Shot);
        assert!(!brainstem.vitals.alive);
        let mut aorta = Human::unhurt();
        hurt(&mut aorta, "aorta", Harm::Cut);
        assert!(aorta.vitals.circulation_failed);
    }
}
