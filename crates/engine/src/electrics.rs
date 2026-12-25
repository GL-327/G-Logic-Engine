//! A house's electricity: a supply, a consumer unit with a breaker on each circuit, cables clipped
//! along the building, and what's plugged into them. Cut a cable, smash an appliance or ask for more
//! than a circuit can carry, and what goes off is what would.

use crate::context::{Context, ObjectId};
use glam::Vec3;
use glengine_physics::{BodyHandle, Rng};
use glengine_render::PointLight;

/// Mains voltage, V.
const MAINS: f32 = 230.0;
/// A cable parts once what it's clipped to has shifted this far, m.
const SLACK: f32 = 0.12;
/// A live cable that's cut shorts this often, tripping its breaker, rather than just going dead.
const SHORTS: f32 = 0.6;
/// Breakers let an overload of up to 1.45 times their rating pass for an hour; past it they go in
/// well under a minute, the sooner the worse it is.
const TOLERATED: f32 = 1.45;
const OVERLOAD_TIME: f32 = 20.0;

pub struct Electrics {
    /// Power coming in from the street.
    pub mains: bool,
    /// The consumer unit, with every breaker in it.
    unit: Clip,
    pub circuits: Vec<Circuit>,
}

pub struct Circuit {
    pub name: &'static str,
    /// What its breaker carries, A.
    pub rating: f32,
    /// The breaker's up.
    pub on: bool,
    pub appliances: Vec<Appliance>,
    /// What the cable's clipped to, from the consumer unit out.
    cable: Vec<Clip>,
    parted: Option<usize>,
    heat: f32,
}

pub struct Appliance {
    pub name: &'static str,
    pub watts: f32,
    /// Switched on; whether it's getting any power is `live`.
    pub on: bool,
    pub live: bool,
    object: ObjectId,
    /// How many of the cable's clips its power has to come past.
    past: usize,
    light: Option<PointLight>,
    broken: bool,
}

/// A point on something, and where that was when the cable was run.
#[derive(Clone, Copy)]
struct Clip {
    object: ObjectId,
    local: Vec3,
    home: Vec3,
}

impl Clip {
    fn new(ctx: &Context, object: ObjectId) -> Clip {
        let home = body(ctx, object).and_then(|b| ctx.world.body(b)).map_or(Vec3::ZERO, |b| b.position);
        Clip { object, local: Vec3::ZERO, home }
    }

    fn now(&self, ctx: &Context) -> Option<Vec3> {
        Some(ctx.world.body(body(ctx, self.object)?)?.to_world(self.local))
    }

    fn holds(&self, ctx: &Context) -> bool {
        self.now(ctx).is_some_and(|at| at.distance(self.home) < SLACK)
    }
}

fn body(ctx: &Context, object: ObjectId) -> Option<BodyHandle> {
    ctx.objects.get(object)?.body
}

impl Electrics {
    pub fn new(ctx: &Context, unit: ObjectId) -> Electrics {
        Electrics { mains: true, unit: Clip::new(ctx, unit), circuits: Vec::new() }
    }

    /// Adds a circuit whose cable runs along `clipped_to`, in order.
    pub fn circuit(&mut self, ctx: &Context, name: &'static str, rating: f32, clipped_to: &[ObjectId]) -> &mut Circuit {
        let cable = clipped_to.iter().map(|&o| Clip::new(ctx, o)).collect();
        self.circuits.push(Circuit { name, rating, on: true, appliances: Vec::new(), cable, parted: None, heat: 0.0 });
        self.circuits.last_mut().unwrap()
    }

    pub(crate) fn unit(&self) -> ObjectId {
        self.unit.object
    }

    /// Everything on the supply, what it draws, and whether it's getting it.
    pub fn report(&self) -> Vec<String> {
        let circuit = |c: &Circuit| {
            let amps: f32 = c.appliances.iter().filter(|a| a.live).map(|a| a.watts / MAINS).sum();
            let state = if !c.on { "tripped" } else if c.parted.is_some() { "cable cut" } else { "on" };
            format!("{}: {state}, {amps:.1} of {} A", c.name, c.rating)
        };
        self.circuits.iter().map(circuit).collect()
    }
}

impl Appliance {
    pub(crate) fn object(&self) -> ObjectId {
        self.object
    }
}

impl Circuit {
    /// Plugs `object` in after the first `past` of the cable's clips.
    pub fn plug_in(&mut self, name: &'static str, watts: f32, object: ObjectId, past: usize) -> &mut Circuit {
        self.appliances.push(Appliance { name, watts, on: true, live: false, object, past, light: None, broken: false });
        self
    }

    /// The same for something that lights up; `light`'s position is where it sits on the object.
    pub fn light(&mut self, name: &'static str, watts: f32, object: ObjectId, past: usize, light: PointLight) -> &mut Circuit {
        self.plug_in(name, watts, object, past);
        self.appliances.last_mut().unwrap().light = Some(light);
        self
    }

    /// Works out what's live, and trips the breaker if it should go. `now` says if each clip still
    /// holds and each appliance is still whole; `chance` decides if a newly cut cable shorts.
    fn run(&mut self, supplied: bool, clips: &[bool], whole: &[bool], chance: f32, dt: f32) -> Option<usize> {
        let mut sparks = None;
        let live = supplied && self.on;
        if self.parted.is_none() {
            self.parted = clips.iter().position(|holds| !holds);
            if let Some(at) = self.parted.filter(|_| live) {
                sparks = Some(at);
                self.on &= chance >= SHORTS;
            }
        }
        for (a, &whole) in self.appliances.iter_mut().zip(whole) {
            // smashing something that's running puts its live side to earth
            if !whole && !a.broken {
                a.broken = true;
                self.on &= !a.live;
            }
        }
        let live = supplied && self.on;
        let reach = self.parted.unwrap_or(usize::MAX);
        let mut amps = 0.0;
        for a in &mut self.appliances {
            a.live = live && a.on && !a.broken && a.past <= reach;
            amps += if a.live { a.watts / MAINS } else { 0.0 };
        }
        let over = amps / (self.rating * TOLERATED);
        self.heat = if over > 1.0 { self.heat + dt * over * over } else { (self.heat - dt).max(0.0) };
        if self.heat > OVERLOAD_TIME {
            self.on = false;
            self.heat = 0.0;
            self.appliances.iter_mut().for_each(|a| a.live = false);
        }
        sparks
    }
}

pub(crate) fn step(ctx: &mut Context, dt: f32) {
    for i in 0..ctx.electrics.len() {
        let mut house = std::mem::take(&mut ctx.electrics[i].circuits);
        let supplied = ctx.electrics[i].mains && ctx.electrics[i].unit.holds(ctx);
        for circuit in &mut house {
            let clips: Vec<bool> = circuit.cable.iter().map(|c| c.holds(ctx)).collect();
            let whole: Vec<bool> = circuit.appliances.iter().map(|a| ctx.objects.get(a.object).is_some()).collect();
            let chance = Rng::new((ctx.time * 1000.0) as u64 ^ circuit.rating.to_bits() as u64).f32();
            if let Some(at) = circuit.run(supplied, &clips, &whole, chance, dt) {
                let spot = circuit.cable[at].now(ctx).unwrap_or(circuit.cable[at].home);
                ctx.flash(spot, Vec3::new(0.6, 0.75, 1.0), 30.0, 3.0, 0.12);
            }
        }
        ctx.electrics[i].circuits = house;
    }
}

/// Every lit lamp, where it is now.
pub(crate) fn lights(ctx: &Context) -> Vec<PointLight> {
    let lit = |a: &Appliance| {
        let light = a.light.filter(|_| a.live)?;
        let body = ctx.world.body(body(ctx, a.object)?)?;
        Some(PointLight { position: body.to_world(light.position), ..light })
    };
    ctx.electrics.iter().flat_map(|e| &e.circuits).flat_map(|c| &c.appliances).filter_map(lit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kitchen() -> Circuit {
        let appliance = |name, watts, past| Appliance { name, watts, on: true, live: false, object: ObjectId::from_bits(0), past, light: None, broken: false };
        let clip = Clip { object: ObjectId::from_bits(0), local: Vec3::ZERO, home: Vec3::ZERO };
        let appliances = vec![appliance("fridge", 150.0, 1), appliance("oven", 3000.0, 2)];
        Circuit { name: "kitchen", rating: 32.0, on: true, appliances, cable: vec![clip; 3], parted: None, heat: 0.0 }
    }

    #[test]
    fn a_cut_cable_kills_whats_past_it() {
        let mut c = kitchen();
        c.run(true, &[true; 3], &[true; 2], 0.9, 0.1);
        assert!(c.appliances.iter().all(|a| a.live));
        let sparks = c.run(true, &[true, false, true], &[true; 2], 0.9, 0.1);
        assert_eq!(sparks, Some(1));
        assert!(c.appliances[0].live && !c.appliances[1].live, "the fridge is before the cut and the oven past it");
    }

    #[test]
    fn a_short_trips_the_breaker() {
        let mut c = kitchen();
        c.run(true, &[true; 3], &[true; 2], 0.9, 0.1);
        c.run(true, &[true, false, true], &[true; 2], 0.1, 0.1);
        assert!(!c.on && c.appliances.iter().all(|a| !a.live));
    }

    #[test]
    fn too_much_at_once_trips_it_after_a_while() {
        let mut c = kitchen();
        c.appliances[1].watts = 15000.0;
        c.run(true, &[true; 3], &[true; 2], 0.9, 0.1);
        assert!(c.on, "went at once");
        for _ in 0..300 {
            c.run(true, &[true; 3], &[true; 2], 0.9, 0.1);
        }
        assert!(!c.on, "still on after half a minute at twice what it can carry");
    }

    #[test]
    fn smashing_something_running_trips_it() {
        let mut c = kitchen();
        c.run(true, &[true; 3], &[true; 2], 0.9, 0.1);
        c.run(true, &[true; 3], &[true, false], 0.9, 0.1);
        assert!(!c.on);
    }
}
