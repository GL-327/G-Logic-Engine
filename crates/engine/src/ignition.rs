//! Starting a car: its locks, its key, and the wires behind the steering column for whoever hasn't got
//! one. It's the sort of car from before immobilisers, where the ignition switch does nothing but join
//! the battery to the ignition circuit and, turned further, to the starter.

use glam::Vec3;
use glengine_physics::Rng;

/// What a wire behind the column goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lead {
    /// Always live.
    Battery,
    /// Coil, fuel pump and dashboard.
    Ignition,
    Starter,
    Earth,
}

#[derive(Clone, Copy, Debug)]
pub struct Wire {
    pub lead: Lead,
    pub color: Vec3,
    pub name: &'static str,
    /// Carrying real current, it's thicker.
    pub thick: bool,
}

/// How far the key's turned.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Key {
    #[default]
    Out,
    Off,
    On,
    Start,
}

pub struct Ignition {
    pub locked: bool,
    pub key: Key,
    /// The cowl round the column's off, so the wires can be got at, and their ends are bared.
    pub cowl_off: bool,
    pub bared: bool,
    /// No two cars are wired in quite the same colors.
    pub wires: [Wire; 4],
    /// Pairs twisted together, and the pair being held together.
    pub joined: Vec<(usize, usize)>,
    pub touching: Option<(usize, usize)>,
    pub lights: bool,
    /// The bolt that stops the wheel turning with the key out, and what's been done towards breaking it.
    pub steering_locked: bool,
    strain: f32,
    /// 1 is full.
    pub battery: f32,
    pub fuse: bool,
    pub running: bool,
    /// Seconds it's been turning over, how many this start needs, and how long the starter's been ground
    /// against a running engine.
    cranked: f32,
    needs: f32,
    ground: f32,
    pub starter: bool,
}

/// What just happened, to be seen or heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Spark,
    BlewFuse,
    Caught,
    Stalled,
    StarterGone,
}

/// Holding the wheel over this many seconds shears the steering lock's bolt.
const LOCK_HOLDS: f32 = 1.6;

impl Ignition {
    pub fn new(seed: u64) -> Ignition {
        let mut rng = Rng::new(seed);
        let mut colors = [
            (Vec3::new(0.7, 0.04, 0.03), "red"),
            (Vec3::new(0.75, 0.6, 0.05), "yellow"),
            (Vec3::new(0.1, 0.35, 0.12), "green"),
            (Vec3::new(0.08, 0.16, 0.55), "blue"),
            (Vec3::new(0.3, 0.14, 0.05), "brown"),
            (Vec3::new(0.75, 0.75, 0.72), "white"),
        ];
        let mut leads = [Lead::Battery, Lead::Ignition, Lead::Starter, Lead::Earth];
        for i in (1..colors.len()).rev() {
            colors.swap(i, (rng.next_u64() % (i as u64 + 1)) as usize);
        }
        for i in (1..leads.len()).rev() {
            leads.swap(i, (rng.next_u64() % (i as u64 + 1)) as usize);
        }
        let wires = std::array::from_fn(|i| {
            // earth's black in every car there is
            let (color, name) = if leads[i] == Lead::Earth { (Vec3::splat(0.02), "black") } else { colors[i] };
            Wire { lead: leads[i], color, name, thick: matches!(leads[i], Lead::Battery | Lead::Starter) }
        });
        Ignition {
            locked: true,
            key: Key::Out,
            cowl_off: false,
            bared: false,
            wires,
            joined: Vec::new(),
            touching: None,
            lights: false,
            steering_locked: true,
            strain: 0.0,
            battery: 1.0,
            fuse: true,
            running: false,
            cranked: 0.0,
            needs: 0.0,
            ground: 0.0,
            starter: true,
        }
    }

    /// Already going, with someone's key in it.
    pub fn started(seed: u64) -> Ignition {
        Ignition { locked: false, key: Key::On, steering_locked: false, running: true, ..Ignition::new(seed) }
    }

    /// Whether the battery is joined to `lead`, by the switch or by hand.
    fn live(&self, lead: Lead) -> bool {
        match lead {
            Lead::Ignition if matches!(self.key, Key::On | Key::Start) => return true,
            Lead::Starter if self.key == Key::Start => return true,
            _ => {}
        }
        let mut reached = self.wires.map(|w| w.lead == Lead::Battery);
        for _ in 0..self.wires.len() {
            for &(a, b) in self.joined.iter().chain(&self.touching) {
                let either = reached[a] || reached[b];
                (reached[a], reached[b]) = (either, either);
            }
        }
        self.wires.iter().zip(reached).any(|(w, r)| r && w.lead == lead)
    }

    /// The dashboard's lit and the pump's running.
    pub fn powered(&self) -> bool {
        self.fuse && (self.battery > 0.05 || self.running) && self.live(Lead::Ignition)
    }

    pub fn cranking(&self) -> bool {
        self.starter && self.battery > 0.1 && self.live(Lead::Starter)
    }

    /// Twists two bared wires together, or takes them apart again.
    pub fn twist(&mut self, a: usize, b: usize) {
        let pair = (a.min(b), a.max(b));
        match self.joined.iter().position(|&p| p == pair) {
            Some(i) => {
                self.joined.remove(i);
            }
            None if a != b => self.joined.push(pair),
            None => {}
        }
    }

    /// Heaving on a locked wheel. Returns whether that broke it.
    pub fn heave(&mut self, dt: f32) -> bool {
        if !self.steering_locked {
            return false;
        }
        self.strain += dt;
        self.steering_locked = self.strain < LOCK_HOLDS;
        !self.steering_locked
    }

    /// `whole` is whether the engine has everything it needs.
    pub fn step(&mut self, whole: bool, chance: f32, dt: f32) -> Vec<Event> {
        let mut events = Vec::new();
        // the battery straight to earth: a fat blue spark, and the fuse if it's held there
        if self.live(Lead::Earth) && self.battery > 0.05 {
            events.push(Event::Spark);
            self.battery -= 0.02 * dt;
            if self.fuse && !self.joined.is_empty() {
                self.fuse = false;
                events.push(Event::BlewFuse);
            }
        } else if self.touching.is_some() && (self.cranking() || self.live(Lead::Ignition)) && chance < 8.0 * dt {
            events.push(Event::Spark);
        }
        if self.cranking() {
            self.battery -= 0.012 * dt;
            if self.running {
                // a starter left engaged is spun to pieces by the engine
                self.ground += dt;
                if self.ground > 2.5 {
                    self.starter = false;
                    events.push(Event::StarterGone);
                }
            } else {
                if self.cranked == 0.0 {
                    self.needs = 0.5 + 1.2 * chance;
                }
                self.cranked += dt;
                if self.cranked > self.needs && self.powered() && whole {
                    self.running = true;
                    events.push(Event::Caught);
                }
            }
        } else {
            (self.cranked, self.ground) = (0.0, 0.0);
        }
        if self.running && !(self.powered() && whole) {
            self.running = false;
            events.push(Event::Stalled);
        }
        // 110 W of lamps and the dashboard off a 50 Ah battery
        let charge = if self.running { 0.004 } else { self.powered() as u8 as f32 * -0.0002 - self.lights as u8 as f32 * 0.00006 };
        self.battery = (self.battery + charge * dt).clamp(0.0, 1.0);
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn run(ignition: &mut Ignition, seconds: f32) -> Vec<Event> {
        (0..(seconds / DT) as usize).flat_map(|_| ignition.step(true, 0.5, DT)).collect()
    }

    fn wire(ignition: &Ignition, lead: Lead) -> usize {
        ignition.wires.iter().position(|w| w.lead == lead).unwrap()
    }

    #[test]
    fn a_key_starts_it_and_taking_it_out_stops_it() {
        let mut car = Ignition::new(3);
        car.key = Key::Start;
        assert!(run(&mut car, 2.0).contains(&Event::Caught));
        car.key = Key::On;
        run(&mut car, 5.0);
        assert!(car.running);
        car.key = Key::Off;
        assert_eq!(run(&mut car, 0.1), vec![Event::Stalled]);
    }

    #[test]
    fn it_can_be_hotwired_in_the_right_order_only() {
        for seed in 0..20 {
            let mut car = Ignition::new(seed);
            let [battery, ignition, starter] = [Lead::Battery, Lead::Ignition, Lead::Starter].map(|l| wire(&car, l));
            // the starter alone turns it over and no more
            car.touching = Some((battery, starter));
            assert!(!run(&mut car, 3.0).contains(&Event::Caught));
            car.touching = None;
            car.twist(battery, ignition);
            assert!(car.powered() && !car.running);
            car.touching = Some((battery, starter));
            assert!(run(&mut car, 2.0).contains(&Event::Caught));
            car.touching = None;
            run(&mut car, 10.0);
            assert!(car.running && car.starter);
            // and pulling the wires apart stops it
            car.twist(ignition, battery);
            assert!(run(&mut car, 0.1).contains(&Event::Stalled));
        }
    }

    #[test]
    fn earthing_it_with_the_ignition_wired_blows_the_fuse() {
        let mut car = Ignition::new(8);
        let [battery, ignition, earth] = [Lead::Battery, Lead::Ignition, Lead::Earth].map(|l| wire(&car, l));
        car.twist(battery, ignition);
        car.touching = Some((battery, earth));
        assert!(run(&mut car, 0.1).contains(&Event::BlewFuse));
        car.touching = None;
        assert!(!car.powered());
    }

    #[test]
    fn a_starter_held_on_wrecks_itself_and_a_flat_battery_turns_nothing() {
        let mut car = Ignition::new(1);
        car.key = Key::Start;
        assert!(run(&mut car, 8.0).contains(&Event::StarterGone));
        let mut flat = Ignition { battery: 0.02, ..Ignition::new(1) };
        flat.key = Key::Start;
        assert!(!run(&mut flat, 3.0).contains(&Event::Caught));
    }

    #[test]
    fn a_heaved_wheel_breaks_its_lock() {
        let mut car = Ignition::new(1);
        assert!((0..60).all(|_| !car.heave(DT)));
        assert!((0..60).any(|_| car.heave(DT)));
        assert!(!car.steering_locked);
    }
}
