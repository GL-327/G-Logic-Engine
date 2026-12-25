//! What keeps a person alive and awake: the blood they have left and the pressure the heart keeps
//! it at, breathing, and the oxygen both bring the brain. The numbers are an adult's at rest (see
//! RESEARCH.md): 70 mL of blood per kg, a mean arterial pressure of 93 mmHg, out within about 10 s
//! of blood no longer reaching the brain, brain death after 4 to 6 minutes without oxygen.

use crate::anatomy::Role;
use crate::flesh::Template;
use std::sync::Arc;
use crate::gore::Bleed;

/// Mean arterial pressure at rest, mmHg.
pub const RESTING_PRESSURE: f32 = 93.0;
/// How much of a wound's bleeding their own hands pressed on it hold back, an estimate: a trained helper leaning on it
/// stops most of it.
const PRESSED: f32 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BloodSpace {
    LeftChest,
    RightChest,
    Belly,
    Pericardium,
    Epidural,
    Subdural,
    LeftThigh,
    RightThigh,
}

const CLOSED_SPACES: [BloodSpace; 8] = [
    BloodSpace::LeftChest,
    BloodSpace::RightChest,
    BloodSpace::Belly,
    BloodSpace::Pericardium,
    BloodSpace::Epidural,
    BloodSpace::Subdural,
    BloodSpace::LeftThigh,
    BloodSpace::RightThigh,
];

impl BloodSpace {
    pub fn name(self) -> &'static str {
        match self {
            BloodSpace::LeftChest => "left chest",
            BloodSpace::RightChest => "right chest",
            BloodSpace::Belly => "belly",
            BloodSpace::Pericardium => "pericardium",
            BloodSpace::Epidural => "epidural space",
            BloodSpace::Subdural => "subdural space",
            BloodSpace::LeftThigh => "left thigh",
            BloodSpace::RightThigh => "right thigh",
        }
    }

    fn index(self) -> usize {
        CLOSED_SPACES.iter().position(|&space| space == self).unwrap()
    }

    fn outside(self) -> f32 {
        // Estimate: an open track into a closed space lets about a fifth escape through the skin.
        0.2
    }
}

#[derive(Clone, Debug)]
pub struct Vitals {
    /// Blood left in the body, litres.
    pub blood: f32,
    /// What they started with.
    pub full: f32,
    /// Mean arterial pressure, mmHg.
    pub pressure: f32,
    pub heart_beating: bool,
    /// How far through its beat the heart is, 0 to 1.
    pub(crate) beat: f32,
    /// How much of a normal breath reaches the blood, 0 to 1.
    pub breathing: f32,
    /// Oxygen carried by the arterial blood, 0 to 1 of normal.
    pub saturation: f32,
    /// Oxygen the brain has to work on, 0 to 1. Below half, they're out.
    pub brain_oxygen: f32,
    /// How close the brain is to dying of the lack of it, 0 to 1.
    pub brain_damage: f32,
    pub conscious: bool,
    pub alive: bool,
    /// The aorta, a vena cava or the pulmonary trunk cut: the heart beats but moves no blood.
    pub(crate) circulation_failed: bool,
    /// Seconds left of being knocked out, whatever the brain's oxygen: a concussion, or for good if
    /// the brain itself is destroyed.
    out_for: f32,
    /// Brought round by will alone (see `steady::get_up`), till something knocks them out again.
    roused: bool,
    /// Seconds of breathing the air left in the lungs is good for once breathing stops.
    lung_reserve: f32,
    wounds: Vec<Wound>,
    blood_spaces: [f32; CLOSED_SPACES.len()],
    /// The segment their hands are pressed to a wound in, and how much of its bleeding that holds back.
    pressed: (Option<usize>, f32),
    failing: Option<&'static str>,
    /// What the structures their wounds come from are, which is by their build.
    template: Arc<Template>,
}

#[derive(Clone, Debug)]
struct Wound {
    bleed: Bleed,
    time: f32,
    /// The structure it's coming out of, if that's known.
    from: Option<usize>,
    space: Option<BloodSpace>,
}

impl Vitals {
    /// A healthy adult of `mass` kg.
    pub(crate) fn new(mass: f32, template: Arc<Template>) -> Vitals {
        let blood = mass * 0.07;
        Vitals {
            blood,
            full: blood,
            pressure: RESTING_PRESSURE,
            heart_beating: true,
            beat: 0.0,
            breathing: 1.0,
            saturation: 1.0,
            brain_oxygen: 1.0,
            brain_damage: 0.0,
            conscious: true,
            alive: true,
            circulation_failed: false,
            out_for: 0.0,
            roused: false,
            lung_reserve: LUNG_RESERVE,
            wounds: Vec::new(),
            blood_spaces: [0.0; CLOSED_SPACES.len()],
            pressed: (None, 0.0),
            failing: None,
            template,
        }
    }

    /// Share of the blood they started with that's gone.
    pub fn blood_lost(&self) -> f32 {
        1.0 - self.blood / self.full
    }

    /// Blood leaving through all their wounds right now, mL/s.
    pub fn bleeding(&self) -> f32 {
        self.wounds.iter().map(|w| self.flow(w) * w.space.map_or(1.0, BloodSpace::outside)).sum()
    }

    pub(crate) fn add_wound(&mut self, bleed: Bleed, from: Option<usize>) {
        let space = from.and_then(|structure| space_for(&self.template, structure));
        self.wounds.push(Wound { bleed, time: 0.0, from, space });
    }

    pub(crate) fn add_wound_to_space(&mut self, bleed: Bleed, space: BloodSpace) {
        self.wounds.push(Wound { bleed, time: 0.0, from: None, space: Some(space) });
    }

    pub fn blood_spaces(&self) -> [(BloodSpace, f32); CLOSED_SPACES.len()] {
        std::array::from_fn(|i| (CLOSED_SPACES[i], self.blood_spaces[i]))
    }

    pub fn skin_values(&self) -> [f32; 4] {
        let pallor = (self.blood_lost() / 0.35).clamp(0.0, 1.0);
        let cyanosis = ((0.92 - self.saturation) / 0.45).clamp(0.0, 1.0);
        // Estimates: a litre visibly rounds the belly; 1.5 L is the useful upper bound for a thigh.
        let belly = (self.volume(BloodSpace::Belly) / 1.0).clamp(0.0, 1.0);
        let (left, right) = (self.volume(BloodSpace::LeftThigh), self.volume(BloodSpace::RightThigh));
        let thigh = (left.max(right) / 1.5).clamp(0.0, 1.0) * if left >= right { 1.0 } else { -1.0 };
        [pallor, cyanosis, belly, thigh]
    }

    fn volume(&self, space: BloodSpace) -> f32 {
        self.blood_spaces[space.index()]
    }

    /// Where blood's coming from (see `structures`) and how fast, mL/s, worst first. Several openings in one
    /// thing are added up.
    pub fn leaks(&self) -> Vec<(Option<usize>, f32)> {
        let mut leaks: Vec<(Option<usize>, f32)> = Vec::new();
        for wound in &self.wounds {
            let flow = self.flow(wound);
            match leaks.iter_mut().find(|l| l.0 == wound.from) {
                Some(leak) => leak.1 += flow,
                None => leaks.push((wound.from, flow)),
            }
        }
        leaks.sort_by(|a, b| b.1.total_cmp(&a.1));
        leaks
    }

    /// Beats a minute: the heart speeds up as blood goes, over 100 past 15% lost and 140 past 40% (ATLS),
    /// and with `pain` (see `Mind::pain`), then falters as the brain goes short.
    pub fn heart_rate(&self, pain: f32) -> f32 {
        if !self.heart_beating {
            return 0.0;
        }
        let lost = (self.blood_lost() / 0.4).min(1.0);
        (68.0 + 78.0 * lost.powf(0.8) + 30.0 * pain.min(1.0)) * (0.5 + self.brain_oxygen).min(1.0)
    }

    /// Breaths a minute: about 15, up past 35 as blood or air runs short, none once breathing has stopped.
    pub fn breaths(&self) -> f32 {
        if self.breathing <= 0.01 || !self.alive {
            return 0.0;
        }
        15.0 + 22.0 * (self.blood_lost() / 0.4).min(1.0).max(1.0 - self.breathing)
    }

    /// What's killing them, or did, if anything is.
    pub fn failing(&self) -> Option<&'static str> {
        self.failing
    }

    /// How hard wounds bleed now against how hard they would at resting pressure. Flow through an
    /// opening goes as the square root of the pressure behind it (Torricelli).
    pub fn bleed_scale(&self) -> f32 {
        (self.pressure / RESTING_PRESSURE).max(0.0).sqrt()
    }

    /// Hands that are on a wound in `segment`, or none that are, for another `dt`. They take about a second to close
    /// on it.
    pub(crate) fn press(&mut self, segment: Option<usize>, dt: f32) {
        let on = segment.is_some() && (self.pressed.0 == segment || self.pressed.1 < 0.05);
        self.pressed.1 += (if on { PRESSED } else { 0.0 } - self.pressed.1) * (1.0 - (-dt / 0.7).exp());
        if on {
            self.pressed.0 = segment;
        }
    }

    /// How much of what a wound would bleed the hands on it hold back.
    pub(crate) fn held_back(&self) -> f32 {
        self.pressed.1
    }

    fn flow(&self, wound: &Wound) -> f32 {
        let fade = wound.bleed.open(wound.time);
        let under = self.pressed.0.is_some() && wound.from.and_then(|structure| self.template.segment_of_structure(structure)) == self.pressed.0;
        let held = if under { self.pressed.1 } else { 0.0 };
        wound.bleed.flow * fade * self.bleed_scale() * (1.0 - held)
    }

    pub(crate) fn knock_out(&mut self, seconds: f32) {
        (self.conscious, self.roused) = (false, false);
        self.out_for = self.out_for.max(seconds);
    }

    /// Comes round at once, however short of blood or breath they are, and stays round while they live.
    pub(crate) fn rouse(&mut self) {
        (self.out_for, self.roused, self.conscious) = (0.0, self.alive, self.alive);
    }

    pub(crate) fn stop_heart(&mut self, cause: &'static str) {
        self.failing.get_or_insert(cause);
        self.heart_beating = false;
    }

    pub(crate) fn die(&mut self, cause: &'static str) {
        self.failing.get_or_insert(cause);
        self.alive = false;
        self.conscious = false;
        self.heart_beating = false;
        self.breathing = 0.0;
    }

    /// Advances by `dt` seconds. Returns whether they've just lost consciousness.
    pub(crate) fn step(&mut self, dt: f32) -> bool {
        let lost = self.wounds.iter().map(|w| self.flow(w)).sum::<f32>() * dt / 1000.0;
        self.blood = (self.blood - lost).max(0.0);
        for wound in &self.wounds {
            if let Some(space) = wound.space {
                let flow = self.flow(wound);
                self.blood_spaces[space.index()] += flow * (1.0 - space.outside()) * dt / 1000.0;
            }
        }
        for wound in &mut self.wounds {
            wound.time += dt;
        }
        self.wounds.retain(|w| w.time < w.bleed.duration);

        let chest = self.volume(BloodSpace::LeftChest).max(self.volume(BloodSpace::RightChest));
        self.breathing = self.breathing.min((1.0 - chest / 1.5).clamp(0.0, 1.0));

        // Past about half the blood gone the heart has too little to pump and stops (pulseless
        // electrical activity), as it does once the brain has died.
        if self.blood_lost() > 0.5 || self.brain_damage >= 1.0 {
            self.stop_heart(if self.blood_lost() > 0.5 { "bled out" } else { "brain starved of oxygen" });
        }
        if self.circulation_failed {
            self.failing.get_or_insert("a great vessel cut through");
        } else if self.breathing <= 0.0 {
            self.failing.get_or_insert("not breathing");
        }
        let pumping = self.heart_beating && !self.circulation_failed;
        let tamponade = (self.volume(BloodSpace::Pericardium) / 0.15).clamp(0.0, 1.0);
        let target = if pumping { pressure_after_loss(self.blood_lost()) * (1.0 - 0.85 * tamponade) } else { 0.0 };
        // stopped, the arterial pressure runs down over a few seconds as blood drains into the veins
        let settle = if tamponade > 0.0 { 0.35 } else if target < self.pressure { 4.0 } else { 2.0 };
        self.pressure += (target - self.pressure) * (1.0 - (-dt / settle).exp());

        // the lungs hold about a minute of oxygen, and half a normal breath keeps up with what the body
        // uses at rest; once it runs out the blood desaturates fast
        self.lung_reserve = (self.lung_reserve + (self.breathing * 2.0 - 1.0) * dt).clamp(0.0, LUNG_RESERVE);
        let saturation = if self.lung_reserve > 0.0 { 1.0 } else { 0.0 };
        self.saturation += (saturation - self.saturation) * (1.0 - (-dt / 40.0).exp());

        // the brain keeps its own blood flow steady down to a mean pressure of about 50 mmHg, then
        // it falls with the pressure; with no flow it's out of oxygen in about 10 s
        let intracranial = (1.0 - self.volume(BloodSpace::Epidural) / 0.18 - self.volume(BloodSpace::Subdural) / 0.25).clamp(0.0, 1.0);
        let perfusion = (self.pressure / 50.0).clamp(0.0, 1.0) * intracranial;
        let delivered = perfusion * self.saturation;
        self.brain_oxygen += (delivered - self.brain_oxygen) * (1.0 - (-dt / 14.0).exp());
        if self.brain_oxygen < 0.25 {
            self.brain_damage += dt / 300.0 * (1.0 - self.brain_oxygen / 0.25);
        }
        if self.brain_damage >= 1.0 {
            self.die("brain starved of oxygen");
        }
        let was = self.conscious;
        // out below half its oxygen; back once it's well over that again and any knock has worn off
        self.out_for -= dt;
        let threshold = if self.conscious { 0.5 } else { 0.6 };
        self.conscious = self.alive && (self.roused || self.brain_oxygen >= threshold && self.out_for <= 0.0);
        if !self.roused && (self.volume(BloodSpace::Epidural) >= 0.09 || self.volume(BloodSpace::Subdural) >= 0.12) {
            self.knock_out(10.0);
            self.conscious = false;
        }
        was && !self.conscious
    }
}

fn space_for(template: &Template, structure: usize) -> Option<BloodSpace> {
    let anatomy = &template.insides.structures[structure];
    match anatomy.role {
        Role::Lung(side) => Some(if side > 0.0 { BloodSpace::LeftChest } else { BloodSpace::RightChest }),
        Role::Heart => Some(BloodSpace::Pericardium),
        Role::Femur(side) => Some(if side > 0.0 { BloodSpace::LeftThigh } else { BloodSpace::RightThigh }),
        Role::Brain => Some(BloodSpace::Subdural),
        _ if ["liver", "spleen", "kidney", "stomach", "pancreas", "gallbladder", "gut", "colon", "bladder"]
            .iter()
            .any(|part| anatomy.name.contains(part)) => Some(BloodSpace::Belly),
        _ => None,
    }
}

const LUNG_RESERVE: f32 = 60.0;

/// Mean arterial pressure after losing `share` of the blood. Up to 15% (ATLS class I) the body
/// makes up for it; to 30% (class II) the pressure barely drops; from 30 to 40% (class III) it
/// falls and people collapse; past 40% (class IV) it's failing.
fn pressure_after_loss(share: f32) -> f32 {
    const CURVE: [(f32, f32); 6] = [(0.0, 93.0), (0.15, 90.0), (0.3, 80.0), (0.4, 58.0), (0.5, 35.0), (0.6, 15.0)];
    match CURVE.iter().position(|&(at, _)| at > share) {
        Some(0) => CURVE[0].1,
        None => CURVE[CURVE.len() - 1].1,
        Some(i) => {
            let ((x0, y0), (x1, y1)) = (CURVE[i - 1], CURVE[i]);
            y0 + (y1 - y0) * (share - x0) / (x1 - x0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flesh::man;

    /// Seconds until they're out, stepping at 60 Hz for up to `limit` s.
    fn time_to_faint(vitals: &mut Vitals, limit: f32) -> Option<f32> {
        let dt = 1.0 / 60.0;
        (0..(limit / dt) as usize).find(|_| vitals.step(dt)).map(|k| (k + 1) as f32 * dt)
    }

    #[test]
    fn a_hand_on_a_wound_slows_it() {
        let template = man();
        let thigh = template.structure_named("left femoral artery");
        let segment = template.segment_of_structure(thigh);
        let mut vitals = Vitals::new(75.0, template);
        vitals.add_wound(Bleed { rate: 1.0, speed: 1.0, pulsing: true, duration: 600.0, flow: 10.0, tone: 1.0 }, Some(thigh));
        let open = vitals.bleeding();
        for _ in 0..180 {
            vitals.press(segment, 1.0 / 60.0);
        }
        assert!(segment.is_some() && vitals.bleeding() < 0.45 * open, "{} of {open} mL/s", vitals.bleeding());
        for _ in 0..180 {
            vitals.press(None, 1.0 / 60.0);
        }
        assert!(vitals.bleeding() > 0.95 * open);
    }

    #[test]
    fn a_healthy_person_stays_up() {
        let mut vitals = Vitals::new(75.0, man());
        assert!((vitals.blood - 5.25).abs() < 1e-4);
        assert_eq!(time_to_faint(&mut vitals, 600.0), None);
        assert!((vitals.pressure - RESTING_PRESSURE).abs() < 0.5);
    }

    #[test]
    fn cardiac_arrest_knocks_out_in_ten_to_twenty_seconds_and_kills_in_minutes() {
        let mut vitals = Vitals::new(75.0, man());
        vitals.stop_heart("stopped");
        let out = time_to_faint(&mut vitals, 60.0).expect("never fainted");
        assert!((10.0..=20.0).contains(&out), "out after {out} s");
        let dt = 1.0 / 60.0;
        let mut time = out;
        while vitals.alive && time < 900.0 {
            vitals.step(dt);
            time += dt;
        }
        assert!((240.0..=420.0).contains(&time), "dead after {time} s");
    }

    #[test]
    fn a_cut_femoral_artery_takes_minutes_and_a_cut_aorta_seconds() {
        let mut femoral = Vitals::new(75.0, man());
        femoral.add_wound(Bleed::vessel(0.004, true, true), None);
        let out = time_to_faint(&mut femoral, 1200.0).expect("never fainted");
        assert!((60.0..=400.0).contains(&out), "femoral: out after {out} s");
        assert!(femoral.blood_lost() > 0.3, "out with only {:.0}% lost", femoral.blood_lost() * 100.0);

        let mut aorta = Vitals::new(75.0, man());
        aorta.add_wound(Bleed::vessel(0.012, true, false), None);
        aorta.circulation_failed = true;
        let out = time_to_faint(&mut aorta, 120.0).expect("never fainted");
        assert!(out <= 20.0, "aorta: out after {out} s");
    }

    #[test]
    fn they_come_round_from_a_concussion_but_not_a_brain_wound() {
        let dt = 1.0 / 60.0;
        let mut knocked = Vitals::new(75.0, man());
        knocked.knock_out(30.0);
        let woke = (0..3600).find(|_| {
            knocked.step(dt);
            knocked.conscious
        });
        let woke = woke.expect("never came round") as f32 * dt;
        assert!((29.0..=31.0).contains(&woke), "came round after {woke} s");

        let mut wounded = Vitals::new(75.0, man());
        wounded.knock_out(f32::INFINITY);
        for _ in 0..3600 {
            wounded.step(dt);
        }
        assert!(!wounded.conscious && wounded.alive);
    }

    #[test]
    fn without_breathing_they_last_a_minute_or_two() {
        let mut vitals = Vitals::new(75.0, man());
        vitals.breathing = 0.0;
        let out = time_to_faint(&mut vitals, 600.0).expect("never fainted");
        assert!((70.0..=180.0).contains(&out), "out after {out} s");
    }

    #[test]
    fn blood_in_a_chest_side_reduces_breathing() {
        let template = man();
        let lung = template.structure_named("left lung");
        let mut vitals = Vitals::new(75.0, template);
        vitals.add_wound(Bleed { rate: 0.0, speed: 0.0, pulsing: false, duration: 10.0, flow: 100.0, tone: 1.0 }, Some(lung));
        vitals.step(1.0);
        assert!(vitals.breathing < 1.0);
        assert!(vitals.blood_spaces()[0].1 > 0.0);
    }

    #[test]
    fn one_hundred_and_fifty_ml_of_tamponade_drops_pressure() {
        let mut vitals = Vitals::new(75.0, man());
        vitals.add_wound_to_space(Bleed { rate: 0.0, speed: 0.0, pulsing: false, duration: 1.0, flow: 187.5, tone: 1.0 }, BloodSpace::Pericardium);
        vitals.step(1.0);
        assert!(vitals.volume(BloodSpace::Pericardium) >= 0.15);
        assert!(vitals.pressure < 40.0, "pressure is {} mmHg", vitals.pressure);
    }

    #[test]
    fn an_epidural_bleed_has_a_lucid_interval_then_knocks_them_out() {
        let mut vitals = Vitals::new(75.0, man());
        vitals.add_wound_to_space(Bleed { rate: 0.0, speed: 0.0, pulsing: true, duration: 100.0, flow: 4.0, tone: 1.0 }, BloodSpace::Epidural);
        for _ in 0..10 {
            vitals.step(1.0);
        }
        assert!(vitals.conscious);
        for _ in 0..30 {
            vitals.step(1.0);
        }
        assert!(!vitals.conscious);
    }

    #[test]
    fn pallor_and_cyanosis_follow_blood_and_oxygen() {
        let mut vitals = Vitals::new(75.0, man());
        assert_eq!(vitals.skin_values()[0], 0.0);
        vitals.blood = 3.5;
        vitals.saturation = 0.4;
        let [pallor, cyanosis, _, _] = vitals.skin_values();
        assert!(pallor > 0.0 && cyanosis > 0.0);
    }

    #[test]
    fn skin_swelling_is_bounded() {
        let mut vitals = Vitals::new(75.0, man());
        vitals.add_wound_to_space(Bleed { rate: 0.0, speed: 0.0, pulsing: false, duration: 10.0, flow: 5000.0, tone: 1.0 }, BloodSpace::Belly);
        vitals.step(1.0);
        let values = vitals.skin_values();
        assert!(values[2].is_finite() && (0.0..=1.0).contains(&values[2]));
    }

    #[test]
    fn ten_bleeding_people_stay_under_the_frame_budget() {
        let mut people: Vec<Vitals> = (0..10)
            .map(|_| {
                let mut vitals = Vitals::new(75.0, man());
                vitals.add_wound_to_space(Bleed { rate: 0.0, speed: 0.0, pulsing: false, duration: 600.0, flow: 0.7, tone: 1.0 }, BloodSpace::LeftThigh);
                vitals
            })
            .collect();
        let start = std::time::Instant::now();
        for _ in 0..600 {
            for vitals in &mut people {
                vitals.step(1.0 / 60.0);
            }
        }
        std::hint::black_box(&people);
        let milliseconds = start.elapsed().as_secs_f64() * 1000.0 / 600.0;
        println!("ten bleeding people: {milliseconds:.4} ms/frame");
        assert!(milliseconds < 0.2, "new bleeding work costs {milliseconds:.4} ms/frame");
    }
}
