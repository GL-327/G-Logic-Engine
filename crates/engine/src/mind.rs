//! What a conscious person does about what's happening to them. A blow or a wound brings a startle
//! flinch about a tenth of a second later (the startle reflex is 50-100 ms), then a hand goes to the
//! wound at a normal reaction time (180-250 ms) and the head turns to where it came from. Pain,
//! a leg that won't take weight, or shock from blood loss bring them down, bending at the hips and
//! knees rather than toppling stiff; on the ground they curl round the wound and writhe, weaker as
//! their blood pressure fails, until they faint.

use crate::anatomy::Kind;
use crate::carve::way_out;
use crate::context::Context;
use crate::human::{joint_at, part, Human, ANKLE, ELBOW, HIP, JOINT_COUNT, KNEE, LEFT, NECK, RIGHT, SHOULDER, WRIST};
use crate::injury::Harm;
use crate::player::arm;
use crate::vitals::Vitals;
use glam::{Mat3, Quat, Vec3};

/// Startle reflex, then voluntary reaction time, then how long the flinch lasts, seconds.
const REFLEX: f32 = 0.1;
const REACTION: f32 = 0.25;
const FLINCH: f32 = 0.35;
/// Past this much pain people go down, whether or not anything stops them standing.
const UNBEARABLE: f32 = 0.9;
/// Pain fades over a couple of minutes once the blow is past.
const PAIN_FADE: f32 = 120.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    Up,
    Down,
}

#[derive(Clone, Debug)]
pub struct Mind {
    /// How much it hurts: about 0.5 for a broken bone, 0.2 for a cut through muscle, adding up.
    pub pain: f32,
    pub stance: Stance,
    /// Which way, in the world, the last thing that hurt them came from.
    pub threat: Option<Vec3>,
    /// Injuries already felt.
    felt: usize,
    /// Seconds since the last new hurt, and the segment it was in, if known.
    since_hurt: f32,
    wound: Option<usize>,
    /// Where they bleed most, there if it bleeds at all: the segment, the spot and which way is out of them, the last
    /// two in the standing body's frame, with them standing the way the chest is.
    pub(crate) sore: Option<(usize, Vec3, Vec3)>,
    clock: f32,
    /// Seconds they've been down.
    down_for: f32,
    curl: f32,
    /// Up in spite of it all (see `steady::get_up`): no pain, shock or lost leg puts them down till they're badly hurt again.
    pub(crate) willed: bool,
}

impl Default for Mind {
    fn default() -> Mind {
        Mind { pain: 0.0, stance: Stance::Up, threat: None, felt: 0, since_hurt: f32::INFINITY, wound: None, sore: None, clock: 0.0, down_for: 0.0, curl: 0.0, willed: false }
    }
}

impl Mind {
    /// Whether, down, they're able to get up and will: conscious, the pain eased, blood pressure
    /// holding, after a few seconds on the ground, fewer the hardier they are.
    pub(crate) fn ready_to_rise(&self, vitals: &Vitals, hardy: f32) -> bool {
        self.stance == Stance::Down && self.down_for > 3.0 / (hardy * hardy * hardy) && self.pain < 0.6 * hardy && vitals.conscious && vitals.pressure > 75.0
    }

    /// Knocked off their feet.
    pub(crate) fn floor(&mut self) {
        (self.stance, self.down_for, self.willed) = (Stance::Down, 0.0, false);
    }

    /// Shuts out what hurts, all `known` injuries of it so far, as far as leaves room for something else to.
    pub(crate) fn steel(&mut self, hardy: f32, known: usize) {
        self.stand_up();
        // whatever was done to them while they were out is only felt as they come round, and isn't anything new
        self.felt = known;
        self.pain = self.pain.min(0.6 * UNBEARABLE * hardy);
        self.willed = true;
    }

    pub(crate) fn stand_up(&mut self) {
        self.stance = Stance::Up;
        self.down_for = 0.0;
        self.curl = 0.0;
    }
}

/// How much harm to one structure of `kind` hurts.
fn hurts(kind: Kind, harm: Harm) -> f32 {
    match (harm, kind) {
        (Harm::Concussed, _) => 0.0,
        (Harm::Bruised, _) => 0.05,
        (Harm::Blasted, _) => 0.4,
        // a burn hurts more than a cut of the same skin: the nerves are left bare
        (Harm::Burned, _) => 0.35,
        (Harm::TornApart, _) => 0.8,
        (Harm::Dislocated, _) => 0.5,
        (_, Kind::Bone | Kind::Joint) => 0.5,
        (_, Kind::Nerve | Kind::Tendon | Kind::Organ | Kind::Airway) => 0.3,
        (_, Kind::Muscle | Kind::Cartilage) => 0.2,
        (_, Kind::Skin) => 0.15,
        (_, Kind::Artery | Kind::Vein | Kind::Other) => 0.05,
    }
}

/// See `Mind::sore`.
pub(crate) fn sore(ctx: &Context, h: usize) -> Option<(usize, Vec3, Vec3)> {
    let flesh = &ctx.humans[h].flesh;
    let hurt = ctx.humans[h].mind.wound;
    let wells = flesh.wells.iter().filter_map(|w| Some((w, flesh.pieces.get(w.piece as usize)?)));
    let (well, piece) = wells.max_by(|(a, p), (b, q)| {
        let there = |segment| Some(segment) == hurt;
        there(p.segment).cmp(&there(q.segment)).then(a.flow.total_cmp(&b.flow))
    })?;
    let body = ctx.world.body(ctx.objects.get(piece.object)?.body?)?;
    let (k, chest) = part(ctx, h, 2)?;
    let at = chest.to_local(body.to_world(well.at * flesh.scale - piece.origin)) + flesh.pieces[k].origin;
    let out = chest.rotation.inverse() * body.rotation * way_out(&flesh.template.quick, well.at);
    Some((piece.segment, at / flesh.scale, out))
}

/// Where they're sore, in the world, if one of their hands really is on it: within a palm's reach of the middle of it.
pub(crate) fn covered(ctx: &Context, h: usize) -> Option<(usize, Vec3)> {
    const PALM: f32 = 0.085;
    let human = &ctx.humans[h];
    let (segment, spot, _) = human.mind.sore?;
    let (k, chest) = part(ctx, h, 2)?;
    let at = chest.to_world(spot * human.flesh.scale - human.flesh.pieces[k].origin);
    let on = [9, 15].into_iter().filter(|&hand| hand != segment).any(|hand| part(ctx, h, hand).is_some_and(|(_, hand)| hand.position.distance(at) < PALM));
    on.then_some((segment, at))
}

/// Turns in the standing frame of the part above the joint: bending forward at the neck, trunk,
/// hips and shoulders, the knee and elbow bending, an arm across the body.
fn forward(angle: f32) -> Quat {
    Quat::from_rotation_x(angle)
}

fn swing_forward(angle: f32) -> Quat {
    Quat::from_rotation_x(-angle)
}

fn across(side: usize, angle: f32) -> Quat {
    Quat::from_rotation_z(if side == LEFT { -angle } else { angle })
}

/// The left leg's joints, sat in a car seat.
pub(crate) const SITTING: [(usize, f32); 3] = [(LEFT + HIP, -1.35), (LEFT + KNEE, 1.1), (LEFT + ANKLE, -0.1)];

impl Human {
    /// Decides what the muscles are asked to do this step (see `Human::pose`).
    pub(crate) fn react(&mut self, dt: f32) {
        let structures = &self.flesh.template.insides.structures;
        let mind = &mut self.mind;
        mind.clock += dt;
        mind.since_hurt += dt;
        mind.pain -= mind.pain * dt / PAIN_FADE * self.hardy * self.hardy;
        let mut sharpest = 0.0;
        for injury in &self.injuries[mind.felt..] {
            let hurt = hurts(structures[injury.structure].kind, injury.harm);
            mind.pain = (mind.pain + hurt).min(2.0);
            if hurt > sharpest {
                sharpest = hurt;
                mind.wound = self.flesh.template.segment_of_structure(injury.structure).or(mind.wound);
            }
        }
        mind.felt = self.injuries.len();
        if sharpest > 0.0 {
            mind.since_hurt = 0.0;
        }
        mind.willed &= sharpest < 0.3;

        let shocked = self.vitals.pressure < 70.0 || self.vitals.brain_oxygen < 0.7;
        if !mind.willed && (mind.pain > UNBEARABLE * self.hardy || self.legs != [true; 2] || shocked) {
            mind.stance = Stance::Down;
        }
        if mind.stance == Stance::Down {
            mind.down_for += dt;
        }
        let (pain, stance, wound, since, clock) = (mind.pain, mind.stance, mind.wound, mind.since_hurt, mind.clock);
        // what's left in them: shock takes the strength out before it takes consciousness
        let vigor = (self.vitals.pressure / 80.0).clamp(0.2, 1.0);

        let mut pose = [Quat::IDENTITY; JOINT_COUNT];
        let mut effort = [vigor; JOINT_COUNT];
        if stance == Stance::Down {
            let settle = (-mind.down_for / 10.0).exp();
            let target = vigor * (2.4 * pain).min(1.0) * (0.25 + 0.75 * settle);
            mind.curl += (target - mind.curl) * (1.0 - (-dt / 0.34).exp());
            let curl = mind.curl * (0.96 + 0.04 * settle * (mind.down_for * 0.9).sin());
            pose[1] = forward(0.3 * curl);
            pose[2] = forward(0.2 * curl);
            pose[NECK] = forward(0.4 * curl);
            for side in [LEFT, RIGHT] {
                pose[side + HIP] = swing_forward(curl);
                pose[side + KNEE] = forward(1.4 * curl);
                pose[side + SHOULDER] = swing_forward(0.8 * curl) * across(side, 0.3 * curl);
                pose[side + ELBOW] = swing_forward(1.8 * curl);
            }
            effort = effort.map(|e| e * 0.3 * curl);
        } else if !self.seated {
            pose[1] = forward((clock * 1.5).sin() * 0.0015);
        }
        if self.seated && stance == Stance::Up {
            for (joint, bend) in SITTING {
                pose[joint] = forward(bend);
                pose[joint + RIGHT - LEFT] = forward(bend);
            }
        }
        let flinching = since > REFLEX && since < REFLEX + FLINCH && stance == Stance::Up;
        if flinching {
            // the startle: head down, shoulders up and in, arms to the chest, knees giving
            pose[NECK] = forward(0.35);
            pose[1] = forward(0.2);
            pose[2] = forward(0.1);
            for side in [LEFT, RIGHT] {
                pose[side + SHOULDER] = swing_forward(0.6) * across(side, 0.3);
                pose[side + ELBOW] = swing_forward(1.7);
                pose[side + HIP] = swing_forward(0.3);
                pose[side + KNEE] = forward(0.35);
                pose[side + ANKLE] = forward(-0.15);
            }
        }
        // whoever's played has hands wanted for other things, and what only smarts doesn't take them, nor does a sore head: there's
        // nothing to be seen past a palm
        let minds = match self.steadied {
            Some(_) if wound == Some(3) => f32::MAX,
            Some(_) => 0.35,
            None => 0.1,
        };
        if since > REACTION && pain > minds && !flinching {
            if stance == Stance::Up {
                self.guard(wound, &mut pose);
            } else {
                let mut guard = pose;
                self.guard(wound, &mut guard);
                for side in [LEFT, RIGHT] {
                    for joint in side + SHOULDER..=side + WRIST {
                        pose[joint] = pose[joint].slerp(guard[joint], self.mind.curl);
                    }
                }
            }
        }
        if stance == Stance::Up && !flinching {
            for (side, arm) in [LEFT, RIGHT].into_iter().zip(self.arms) {
                if let Some(turns) = arm {
                    pose[side + SHOULDER..=side + WRIST].copy_from_slice(&turns);
                }
            }
            pose[NECK] = self.gaze.unwrap_or(pose[NECK]);
        }
        // look towards whatever did it, as far as the neck turns
        if let Some(from) = self.mind.threat.filter(|_| since > REACTION && stance == Stance::Up && self.gaze.is_none()) {
            let turn = Vec3::new(from.x, 0.0, from.z).normalize_or_zero();
            let yaw = turn.x.atan2(turn.z).clamp(-1.0, 1.0);
            pose[NECK] = Quat::from_rotation_y(yaw) * pose[NECK];
        }
        if let Some((bends, hard)) = self.seized {
            pose = bends;
            effort = [hard * vigor; JOINT_COUNT];
        }
        for (joint, (bend, effort)) in pose.into_iter().zip(effort).enumerate() {
            self.pose(joint, bend, effort);
        }
    }

    /// The palms pressed to where they bleed, one over the other, with whichever arms work and reach. False if
    /// neither does.
    fn press(&self, works: [bool; 2], pose: &mut [Quat; JOINT_COUNT]) -> bool {
        let Some((segment, spot, out)) = self.mind.sore else { return false };
        let mut pressed = false;
        for (works, side, x, own) in [(works[0], LEFT, 1.0, 7..=9), (works[1], RIGHT, -1.0, 13..=15)] {
            let near = spot.x * x > 0.0;
            let grip = spot + out * if near { 0.05 } else { 0.015 };
            let shoulder = joint_at(&self.flesh.template.build, side + SHOULDER);
            let behind = out.z < -0.3 && segment != 3;
            if !works || own.contains(&segment) || behind || grip.distance(shoulder) > 0.6 {
                continue;
            }
            // the fingers carry on from the forearm, as flat as the skin there lets them
            let along = grip - (shoulder + Vec3::new(x * 0.12, -0.28, 0.05));
            let fingers = (along - out * along.dot(out)).normalize_or(out.any_orthonormal_vector());
            let palm = out * x;
            let fist = Quat::from_mat3(&Mat3::from_cols(palm, -fingers, fingers.cross(palm)));
            pose[side + SHOULDER..=side + WRIST].copy_from_slice(&arm(Quat::IDENTITY, x, shoulder, grip, fist, 1.0));
            pressed = true;
        }
        pressed
    }

    /// A hand, or both, to the wound in `segment`, with whichever arms still work.
    fn guard(&self, segment: Option<usize>, pose: &mut [Quat; JOINT_COUNT]) {
        let works = [LEFT, RIGHT].map(|side| self.muscles[side + SHOULDER][1] > 0.3 && self.muscles[side + ELBOW][1] > 0.3);
        if self.press(works, pose) {
            return;
        }
        let mut reach = |side: usize, lift: f32, inward: f32, bend: f32| {
            if works[(side == RIGHT) as usize] {
                pose[side + SHOULDER] = swing_forward(lift) * across(side, inward);
                pose[side + ELBOW] = swing_forward(bend);
            }
        };
        match segment {
            // the neck or face: both hands up to it
            Some(3) => {
                reach(LEFT, 1.1, 0.35, 2.2);
                reach(RIGHT, 1.1, 0.35, 2.2);
            }
            // the chest
            Some(2) => {
                reach(RIGHT, 0.7, 0.45, 2.0);
                reach(LEFT, 0.5, 0.3, 1.6);
            }
            // the belly or hips
            Some(0 | 1) => {
                reach(RIGHT, 0.35, 0.4, 1.7);
                reach(LEFT, 0.3, 0.3, 1.5);
            }
            // one arm: the other hand clamps it
            Some(s @ 7..=9) => reach(RIGHT, 0.6, 0.7, 1.4 + 0.1 * (s - 7) as f32),
            Some(s @ 13..=15) => reach(LEFT, 0.6, 0.7, 1.4 + 0.1 * (s - 13) as f32),
            // a leg: reach down to it once on the ground
            Some(4..=6 | 10..=12) if self.mind.stance == Stance::Down => {
                reach(LEFT, 0.9, 0.0, 0.4);
                reach(RIGHT, 0.9, 0.0, 0.4);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flesh;

    fn hurt(human: &mut Human, name: &str, harm: Harm) {
        human.injure(human.structure_named(name), harm, 0.0);
    }

    /// Lets them react for `seconds`.
    fn react_for(human: &mut Human, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            human.react(1.0 / 60.0);
        }
    }

    #[test]
    fn a_flesh_wound_makes_them_flinch_and_stay_up() {
        let mut human = Human::unhurt();
        hurt(&mut human, "skin of the left thigh", Harm::Shot);
        hurt(&mut human, "left quadriceps", Harm::Shot);
        react_for(&mut human, 0.2);
        assert_eq!(human.mind.stance, Stance::Up);
        assert!((human.mind.pain - 0.35).abs() < 0.01, "pain {}", human.mind.pain);
        let (knee, _) = human.commanded(LEFT + KNEE);
        assert!(knee.angle_between(Quat::IDENTITY) > 0.3, "the knees didn't give in the flinch");
        // and it passes
        react_for(&mut human, 1.0);
        assert!(human.commanded(LEFT + KNEE).0.angle_between(Quat::IDENTITY) < 0.01);
    }

    #[test]
    fn a_hand_goes_to_a_chest_wound() {
        let mut human = Human::unhurt();
        hurt(&mut human, "left lung", Harm::Shot);
        react_for(&mut human, 1.0);
        assert!(human.commanded(RIGHT + ELBOW).0.angle_between(Quat::IDENTITY) > 1.5, "the right elbow didn't bend");
        assert_eq!(human.mind.stance, Stance::Up);
    }

    #[cfg(windows)]
    #[test]
    fn both_palms_press_on_a_bleeding_belly() {
        use glengine_physics::{Body, Shape};
        use glengine_render::Material;
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(10.0, 0.5, 10.0))).with_position(Vec3::NEG_Y * 0.5), Material::CONCRETE);
            let h = crate::human::spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
            let spot = Vec3::new(0.04, 1.1, 0.12);
            ctx.humans[h].flesh.wells.push(flesh::Well { at: spot, piece: 1, flow: 1.0, lasts: 60.0, gathered: 0.0 });
            hurt(&mut ctx.humans[h], "skin of the belly", Harm::Cut);
            for _ in 0..90 {
                ctx.step_physics(1.0 / 60.0);
            }
            let there = crate::carve::place(ctx, h, spot, 1).unwrap();
            for (hand, side) in [(9, 1.0), (15, -1.0)] {
                let palm = crate::carve::place(ctx, h, Vec3::new(side * 0.172, 0.805, 0.008), hand).unwrap();
                assert!(palm.distance(there) < 0.1, "hand {hand} is {:.3} m off it", palm.distance(there));
            }
        });
    }

    #[test]
    fn a_broken_leg_unbearable_pain_or_shock_puts_them_down() {
        let mut leg = Human::unhurt();
        hurt(&mut leg, "right tibia", Harm::Broken);
        react_for(&mut leg, 0.1);
        assert_eq!(leg.mind.stance, Stance::Down);

        let mut pain = Human::unhurt();
        for name in ["left rib 6", "left rib 7", "spleen"] {
            hurt(&mut pain, name, Harm::Shot);
        }
        react_for(&mut pain, 0.1);
        assert_eq!(pain.mind.stance, Stance::Down);

        let mut shock = Human::unhurt();
        shock.vitals.pressure = 60.0;
        react_for(&mut shock, 0.1);
        assert_eq!(shock.mind.stance, Stance::Down);
    }

    #[test]
    fn they_curl_up_on_the_ground_and_weaken_with_their_blood_pressure() {
        let mut human = Human::unhurt();
        hurt(&mut human, "left femur", Harm::Broken);
        react_for(&mut human, 0.5);
        let (hip, strong) = human.commanded(LEFT + HIP);
        assert!(hip.angle_between(Quat::IDENTITY) > 0.6, "not curled up");
        human.vitals.pressure = 30.0;
        react_for(&mut human, 0.1);
        assert!(human.commanded(LEFT + HIP).1 < strong * 0.5, "no weaker in shock");
    }
}
